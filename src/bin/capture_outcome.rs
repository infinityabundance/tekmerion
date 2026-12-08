//! XCII.163 / T11.30.1, T11.30.2 — a strict, typed adjudicator for capture logs.
//!
//! `tools/capture_emitted.sh` used to read the HOL exit status and then report a
//! residual count anyway, and it printed tactic exceptions without letting them
//! affect the measurement.  This binary replaces that policy with a typed
//! outcome that fails closed:
//!
//! ```text
//! Closed(CheckedTheoremId)
//! Residual(snapshot)
//! TacticFailed(reason)
//! ProcessFailed(reason)
//! Unobservable(reason)
//! ```
//!
//! The entailment rules are enforced here, not in the shell:
//!
//! * a non-zero capture exit is [`Outcome::ProcessFailed`]; it can never be a
//!   residual or a close;
//! * a tactic exception in the log is [`Outcome::TacticFailed`]; like a process
//!   failure it is never countable;
//! * an empty-goal print (`===CLOSED===`, `No subgoals`, or an empty residual
//!   block) is [`Outcome::Residual`] with zero goals, **not** a close — a close
//!   additionally needs a structured `===VERDICT=== status=checked theorem=…`
//!   line *and* a successful `adjudicate` run;
//! * a checked verdict without an admitted adjudication is
//!   [`Outcome::Unobservable`], never `Closed`;
//! * text that cannot be read as a goal stack is `Unobservable`, never zero.
//!
//! The process exit status is `0` only for [`Outcome::Closed`]; every other
//! outcome exits non-zero.  The shell wrapper therefore cannot accidentally
//! return success for a failed or unreadable capture.
//!
//! # Residual exactness (T11.31.1)
//!
//! The only goal count that is read is the one inside the unique final
//! `===RESIDUAL=== … ===END===` block.  An earlier `N subgoals` line elsewhere in
//! the transcript cannot win.  A missing, duplicated, unterminated or
//! self-contradictory residual record is `Unobservable` — the classifier never
//! guesses a count.  A theorem name in an adjudicator verdict must equal the
//! `theorem=T` field exactly; substring matches are not admission.
//!
//! # Two identities (T11.31.2, T11.31.3)
//!
//! Every record carries two digests:
//!
//! ```text
//! P = ProblemContextId = H(binary, specification, logical environment, kernel)
//! A = AttemptId        = H(P, candidate, execution environment)
//! ```
//!
//! `P` is stable across refinement attempts of the same problem (only the
//! candidate changes), so residual comparison across attempts is scoped by `P`.
//! `A` additionally binds the candidate and the execution environment (the
//! compiler, the Rust emitter executable and the linked native objects).  The
//! logical environment is hashed in **load order**; OCaml declaration order can
//! change meaning, so its hashes are never sorted.
//!
//! The encoding is canonical and unambiguous:
//!
//! ```text
//! domain  = "tekmerion.capture.problem.v1" / "tekmerion.capture.attempt.v1"
//! for each component in the fixed order above:
//!     u64be(label.len) || label || u64be(bytes.len) || bytes
//! ```
//!
//! Length prefixes on both the label and the bytes make the encoding injective:
//! moving a byte from one component to another, or between a label and its
//! payload, changes the digest.  A record that omits either identity is a usage
//! error, so no residual can be emitted without the whole context bound.
//!
//! # Observation honesty (T11.33)
//!
//! * A goal-stack extraction failure is no longer swallowed.  The driver prints
//!   `===EXTRACTION FAILURE=== <exception>` inside the residual block and the
//!   classifier returns [`Outcome::Unobservable`] with that text, never an
//!   unverified zero-goal residual (T11.33.1).
//! * A manifest records its closure status.  `manifest` hashes every expected
//!   component and writes `closure=complete` only when nothing is missing and no
//!   component is declared unhashed.  A missing expected file is recorded as
//!   `missing=<path>` with `closure=open` and exits 5; a declared-unhashed
//!   component makes the closure `open` and exits 4 (T11.33.2).
//! * [`ObligationRole`] identifies an obligation by its semantic role, read from
//!   the goal's shape and phase rather than its stack index.  A
//!   [`ResidualObservation`] binds the role, both identities, the semantic
//!   context and the symbolic residual (T11.33.3).
//!
//! # Usage
//!
//! ```text
//! capture_outcome classify --transcript <file> --exit-code <n> \
//!     --problem <hex> --attempt <hex> \
//!     [--adjudicate-exit <n>] [--adjudicator-log <file>]
//!
//! capture_outcome context-key --binary <f> --specification <f> \
//!     --candidate <f> --library <f> --kernel <f> --execution <f>
//! ```
//!
//! `context-key` prints `P=<hex>` and `A=<hex>`.

use std::fs;
use std::process::ExitCode;

use sha2::{Digest, Sha256};

use tekmerion::tools::arith_derive::SemanticContextId;
use tekmerion::tools::certificate;
use tekmerion::tools::residual::{
    parse_capture_output, ConstructionIdentity, ExactResidual, Goal, InductionRule, ObligationId,
    ObligationPhase, ResidualStatus,
};

const VERDICT_MARKER: &str = "===VERDICT===";
const EXCEPTION_MARKER: &str = "===TACTIC EXCEPTION===";
/// Emitted by the capture driver when the goal-stack extraction itself raises.
/// Before T11.33.1 the `with _ -> ()` handler swallowed this, leaving an empty
/// residual block that read as an unverified zero-goal residual.
const EXTRACTION_FAILURE_MARKER: &str = "===EXTRACTION FAILURE===";
const RESIDUAL_MARKER: &str = "===RESIDUAL===";
const CLOSED_MARKER: &str = "===CLOSED===";
const END_MARKER: &str = "===END===";

const PROBLEM_DOMAIN: &[u8] = b"tekmerion.capture.problem.v1";
const ATTEMPT_DOMAIN: &[u8] = b"tekmerion.capture.attempt.v1";

/// Exit codes of the `manifest` subcommand.  A declared-unhashed component is
/// an honestly open closure (4); a **missing expected** component is an error
/// (5), never a silent skip (T11.33.2).
const MANIFEST_COMPLETE: u8 = 0;
const MANIFEST_OPEN: u8 = 4;
const MANIFEST_MISSING: u8 = 5;

/// Printed in every manifest and in the CLI help.  Completeness is scoped to the
/// components the caller declared; it is never a claim that the whole system's
/// dependency closure is exhausted (T11.40.1.1).
const MANIFEST_COMPLETENESS_NOTE: &str = "completeness is relative to declared components, not proof of exhaustive system dependency closure";

/// The typed outcome.  Each variant is a different assertion about the capture;
/// the distinctions are what make a residual count admissible or not.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Outcome {
    /// A structured checked verdict *and* an admitted adjudication.
    Closed { theorem: String },
    /// A readable goal stack.  `subgoals` may be zero for an unadjudicated
    /// empty-goal print; that is still not a close.
    Residual {
        subgoals: usize,
        snapshot_sha256: String,
        snapshot_bytes: usize,
    },
    /// The tactic raised inside the capture.
    TacticFailed { reason: String },
    /// The capture process did not exit zero.
    ProcessFailed { reason: String },
    /// The log could not be interpreted as a residual or a close.
    Unobservable { reason: String },
}

impl Outcome {
    fn tag(&self) -> &'static str {
        match self {
            Outcome::Closed { .. } => "Closed",
            Outcome::Residual { .. } => "Residual",
            Outcome::TacticFailed { .. } => "TacticFailed",
            Outcome::ProcessFailed { .. } => "ProcessFailed",
            Outcome::Unobservable { .. } => "Unobservable",
        }
    }

    fn exit_code(&self) -> u8 {
        match self {
            Outcome::Closed { .. } => 0,
            Outcome::Residual { .. } => 20,
            Outcome::TacticFailed { .. } => 21,
            Outcome::ProcessFailed { .. } => 22,
            Outcome::Unobservable { .. } => 23,
        }
    }

    fn json(&self, problem: &str, attempt: &str) -> String {
        let mut fields = vec![
            format!("\"outcome\":\"{}\"", self.tag()),
            format!("\"problem\":\"{}\"", json_escape(problem)),
            format!("\"attempt\":\"{}\"", json_escape(attempt)),
        ];
        match self {
            Outcome::Closed { theorem } => {
                fields.push(format!("\"theorem\":\"{}\"", json_escape(theorem)));
                fields.push("\"adjudicated\":true".to_string());
            }
            Outcome::Residual {
                subgoals,
                snapshot_sha256,
                snapshot_bytes,
            } => {
                fields.push(format!("\"subgoals\":{subgoals}"));
                fields.push(format!("\"snapshot_sha256\":\"{snapshot_sha256}\""));
                fields.push(format!("\"snapshot_bytes\":{snapshot_bytes}"));
                fields.push("\"verified_close\":false".to_string());
            }
            Outcome::TacticFailed { reason }
            | Outcome::ProcessFailed { reason }
            | Outcome::Unobservable { reason } => {
                fields.push(format!("\"reason\":\"{}\"", json_escape(reason)));
            }
        }
        format!("{{{}}}", fields.join(","))
    }
}

/// The problem identity `P`, validated as a SHA-256 digest.  A record is never
/// emitted with an unvalidated identity (T11.31.2).
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ProblemContextId(String);

impl ProblemContextId {
    /// A problem identity is 64 hexadecimal characters.
    pub fn parse(digest: &str) -> Result<Self, String> {
        if is_valid_digest(digest) {
            Ok(ProblemContextId(digest.to_string()))
        } else {
            Err(format!("not a 64-character hex digest: {digest:?}"))
        }
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// The attempt identity `A`, validated as a SHA-256 digest.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct AttemptId(String);

impl AttemptId {
    /// An attempt identity is 64 hexadecimal characters.
    pub fn parse(digest: &str) -> Result<Self, String> {
        if is_valid_digest(digest) {
            Ok(AttemptId(digest.to_string()))
        } else {
            Err(format!("not a 64-character hex digest: {digest:?}"))
        }
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// The symbolic residual a tactic left, kept as bytes plus a digest so an
/// observation can be compared and re-hashed without the capture transcript.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SymbolicResidual {
    /// The number of goals the tactic left.
    pub subgoals: usize,
    /// The exact residual-block text (without the `===RESIDUAL===`/`===END===`
    /// markers).
    pub snapshot: String,
    /// `SHA-256(snapshot)`.
    pub snapshot_sha256: String,
    /// The exact mathematical residual, when the arithmetic is representable in
    /// a declared basis.  `None` when the domain is unsupported or the residual
    /// is a logical predicate: no coefficient vector is fabricated.
    pub math: Option<ExactResidual>,
}

impl SymbolicResidual {
    pub fn new(subgoals: usize, snapshot: &str) -> Self {
        let snapshot = snapshot.to_string();
        let snapshot_sha256 = sha256_hex(snapshot.as_bytes());
        SymbolicResidual {
            subgoals,
            snapshot,
            snapshot_sha256,
            math: None,
        }
    }

    /// Attach an exact mathematical residual.
    pub fn with_math(mut self, math: ExactResidual) -> Self {
        self.math = Some(math);
        self
    }

    fn math_json(&self) -> String {
        let Some(math) = &self.math else {
            return "null".to_string();
        };
        let basis = math
            .basis
            .iter()
            .map(|symbol| format!("\"{}\"", json_escape(symbol)))
            .collect::<Vec<_>>()
            .join(",");
        let coefficients = math
            .coefficients
            .iter()
            .map(|poly| {
                let coeffs = match poly.coeffs() {
                    Ok(coeffs) => coeffs
                        .iter()
                        .map(|coefficient| format!("\"{coefficient}\""))
                        .collect::<Vec<_>>()
                        .join(","),
                    Err(_) => format!(
                        "\"{}\"",
                        poly.render(tekmerion::tools::arith_derive::Base::Symbol)
                    ),
                };
                format!("[{coeffs}]")
            })
            .collect::<Vec<_>>()
            .join(",");
        let status = match &math.status {
            ResidualStatus::Comparable => "\"comparable\"".to_string(),
            ResidualStatus::Incomparable(reason) => {
                format!("\"incomparable: {}\"", json_escape(reason))
            }
        };
        format!("{{\"basis\":[{basis}],\"coefficients\":[{coefficients}],\"status\":{status}}}")
    }

    fn json(&self) -> String {
        format!(
            "{{\"subgoals\":{},\"snapshot_sha256\":\"{}\",\"snapshot_bytes\":{},\"math\":{}}}",
            self.subgoals,
            self.snapshot_sha256,
            self.snapshot.len(),
            self.math_json()
        )
    }
}

/// The semantic role of a proof obligation.  A role is a **category**: two loops
/// may share one, so it is not the obligation's identity.  The authoritative
/// role is derived from the construction record's induction rule
/// ([`ObligationRole::from_induction`]); the textual classifier is a diagnostic
/// fallback only (T11.40.2.1, T11.40.2.3).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ObligationRole {
    /// The loop-entry obligation that establishes the invariant.
    EntryEstablishesInvariant,
    /// The inductive body/back-edge obligation that preserves the invariant.
    TransitionPreservesInvariant,
    /// The inner-exit obligation composing an inner result into the outer
    /// recurrence.
    InnerResultEstablishesOuterRecurrence,
    /// The zero-trip obligation: the domain is empty, so conservation holds
    /// vacuously.
    EmptyDomainPreservesConservation,
}

impl ObligationRole {
    pub fn tag(self) -> &'static str {
        match self {
            ObligationRole::EntryEstablishesInvariant => "entry-establishes-invariant",
            ObligationRole::TransitionPreservesInvariant => "transition-preserves-invariant",
            ObligationRole::InnerResultEstablishesOuterRecurrence => {
                "inner-result-establishes-outer-recurrence"
            }
            ObligationRole::EmptyDomainPreservesConservation => {
                "empty-domain-preserves-conservation"
            }
        }
    }

    /// The role a construction's induction rule assigns to the obligation.
    /// This derives the role from the **construction record**, not the printed
    /// goal, so it is the authoritative path (T11.40.2.2).
    pub fn from_induction(rule: InductionRule) -> Self {
        match rule {
            InductionRule::Initialisation => ObligationRole::EntryEstablishesInvariant,
            InductionRule::Preservation => ObligationRole::TransitionPreservesInvariant,
            InductionRule::Exit => ObligationRole::InnerResultEstablishesOuterRecurrence,
            InductionRule::ZeroTrip => ObligationRole::EmptyDomainPreservesConservation,
        }
    }
}

/// Derive a role from the goal text **as a diagnostic only** (T11.40.2.3).
///
/// This is the demoted textual classifier.  It keys on tokens such as `j + 1`,
/// `bigdigit`/`highdigits`/`lowdigits` and `:num = 0`, so consistent bound-variable
/// renaming changes its answer.  It is a fallback for inspection and is never
/// the authoritative identity: the construction path
/// ([`ConstructionIdentity`], [`ObligationId::from_construction`]) decides.
/// `:num = 0` alone is not treated as an empty iteration domain.
pub fn diagnostic_role_from_text(goal: &Goal) -> Option<ObligationRole> {
    GoalShape::diagnostic_from_text(goal).role()
}

/// The structural signature of one goal, for **diagnostic** use only.  Every
/// field is read from the hypotheses or conclusion; there is no position
/// component.  It is never an authoritative identity (T11.40.2.3).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GoalShape {
    /// The loop phase inferred from the conclusion's shape.
    pub phase: ObligationPhase,
    /// A hypothesis asserts the loop extent is zero.
    pub empty_domain: bool,
    /// The conclusion mentions the invariant (limbs, carried words, or the
    /// source array).
    pub states_invariant: bool,
    /// The conclusion states a one-step transition (`j + 1` alongside a limb
    /// or carried word).
    pub body_transition: bool,
    /// The conclusion composes an inner result into the outer recurrence: a
    /// step that carries both the low and high digits back into memory.
    pub inner_to_outer: bool,
}

impl GoalShape {
    /// The diagnostic shape read from the printed goal text.
    pub fn diagnostic_from_text(goal: &Goal) -> Self {
        let conclusion = goal.conclusion.as_str();
        let has_bigdigit = has_ident(conclusion, "bigdigit");
        let has_highdigits = has_ident(conclusion, "highdigits");
        let has_lowdigits = has_ident(conclusion, "lowdigits");
        let has_pc = has_ident(conclusion, "PC");
        let empty_domain = goal
            .hypotheses
            .iter()
            .any(|h| is_zero_domain(&h.term, conclusion));
        let states_invariant = has_bigdigit
            || has_highdigits
            || has_lowdigits
            || conclusion.contains("bignum_from_memory");
        let body_transition =
            conclusion.contains("j + 1") && (has_bigdigit || has_highdigits || has_lowdigits);
        let inner_to_outer = body_transition
            && has_highdigits
            && has_lowdigits
            && conclusion.contains("bignum_from_memory");
        let conditional = conclusion.matches("if ").count() >= 2 && conclusion.contains('=');
        let phase = if has_pc && conditional {
            ObligationPhase::Exit
        } else if has_bigdigit {
            ObligationPhase::Back
        } else if empty_domain || states_invariant {
            ObligationPhase::Init
        } else {
            ObligationPhase::Unknown
        };
        GoalShape {
            phase,
            empty_domain,
            states_invariant,
            body_transition,
            inner_to_outer,
        }
    }

    /// The most specific role this shape supports, or `None` when the shape is
    /// not one of the four obligation roles.  `None` is deliberate: an
    /// unrecognised goal is never assigned a role by guessing.
    pub fn role(&self) -> Option<ObligationRole> {
        if self.empty_domain {
            Some(ObligationRole::EmptyDomainPreservesConservation)
        } else if self.inner_to_outer {
            Some(ObligationRole::InnerResultEstablishesOuterRecurrence)
        } else if self.body_transition
            && matches!(
                self.phase,
                ObligationPhase::Back | ObligationPhase::Inductive | ObligationPhase::Unknown
            )
        {
            Some(ObligationRole::TransitionPreservesInvariant)
        } else if self.states_invariant
            && matches!(self.phase, ObligationPhase::Init | ObligationPhase::Unknown)
        {
            Some(ObligationRole::EntryEstablishesInvariant)
        } else {
            None
        }
    }
}

/// One residual observation, identified by the obligation's semantic role and
/// the semantic context it is stated in.  It is the unit T11.33.4 aligns
/// before subtracting two residuals; two residuals with different `problem` or
/// `context` are not comparable, and two roles are different obligations even
/// if they occupied the same stack index in different attempts.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResidualObservation {
    pub problem: ProblemContextId,
    pub attempt: AttemptId,
    pub role: ObligationRole,
    /// The specific verification condition, derived at construction time.
    pub obligation: ObligationId,
    pub context: SemanticContextId,
    pub residual: SymbolicResidual,
}

impl ResidualObservation {
    pub fn new(
        problem: ProblemContextId,
        attempt: AttemptId,
        role: ObligationRole,
        obligation: ObligationId,
        context: SemanticContextId,
        residual: SymbolicResidual,
    ) -> Self {
        ResidualObservation {
            problem,
            attempt,
            role,
            obligation,
            context,
            residual,
        }
    }

    pub fn json(&self) -> String {
        format!(
            "{{\"problem\":\"{}\",\"attempt\":\"{}\",\"role\":\"{}\",\"obligation\":{{\"phase\":\"{}\",\"identity\":\"{}\"}},\"context\":\"{}\",\"residual\":{}}}",
            json_escape(self.problem.as_str()),
            json_escape(self.attempt.as_str()),
            self.role.tag(),
            self.obligation.phase.tag(),
            json_escape(&self.obligation.identity),
            json_escape(self.context.as_str()),
            self.residual.json()
        )
    }
}

/// Whether `ident` occurs in `text` as a whole identifier, so `lowdigits` does
/// not match inside a larger name.
fn has_ident(text: &str, ident: &str) -> bool {
    text.split(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
        .any(|token| token == ident)
}

/// A zero-domain hypothesis: the loop extent is asserted to be `0`.  The two
/// forms are the ones the emitted proofs use (`<extent>:num = 0` and the
/// `MIN`-shaped extent).
fn is_zero_domain(term: &str, conclusion: &str) -> bool {
    let text = term.trim();
    if text.contains("<>") {
        return false;
    }
    let asserts_zero =
        text.contains(":num = 0") || (has_ident(text, "MIN") && text.contains("= 0"));
    if !asserts_zero {
        return false;
    }
    // `:num = 0` alone does not establish an empty iteration domain.  The zeroed
    // quantity must be the extent the conclusion is stated over; otherwise the
    // hypothesis is an unrelated natural-number fact and the diagnostic refuses
    // to call the domain empty (T11.40.2.3).
    let extent = text
        .split(':')
        .next()
        .unwrap_or(text)
        .split('=')
        .next()
        .unwrap_or(text);
    extent
        .split(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
        .any(|token| !token.is_empty() && token != "num" && has_ident(conclusion, token))
}

/// The closure status of one environment manifest (T11.33.2).  A manifest that
/// hashes only a selected subset and declares nothing else is not silently
/// treated as complete: its status is `open` until every expected component is
/// hashed and no unhashed component remains.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ManifestReport {
    pub text: String,
    pub closure: &'static str,
    pub missing: Vec<String>,
}

impl ManifestReport {
    fn exit_code(&self) -> u8 {
        if !self.missing.is_empty() {
            MANIFEST_MISSING
        } else if self.closure == "open" {
            MANIFEST_OPEN
        } else {
            MANIFEST_COMPLETE
        }
    }
}

/// Build one manifest.  `hashes` are **expected** components: a missing one is
/// recorded as `missing=<path>` and reported as an error by the caller, never
/// skipped.  `unhashed` are components the manifest declares it does not cover;
/// each makes the closure `open`.
fn build_manifest(
    kind: &str,
    hashes: &[String],
    unhashed: &[String],
    notes: &[String],
) -> ManifestReport {
    let mut missing = Vec::new();
    let mut records = Vec::new();
    for path in hashes {
        match fs::read(path) {
            Ok(bytes) => records.push(format!("{}  {}", sha256_hex(&bytes), path)),
            Err(_) => missing.push(path.clone()),
        }
    }
    let open = !missing.is_empty() || !unhashed.is_empty();
    let closure = if open { "open" } else { "complete" };
    let mut text = String::new();
    text.push_str(&format!("manifest={kind} closure={closure}\n"));
    text.push_str(&format!(
        "completeness=relative; note={MANIFEST_COMPLETENESS_NOTE}\n"
    ));
    for item in unhashed {
        text.push_str(&format!("unhashed={item}\n"));
    }
    for path in &missing {
        text.push_str(&format!("missing={path}\n"));
    }
    for note in notes {
        text.push_str(&format!("note={note}\n"));
    }
    for record in &records {
        text.push_str(record);
        text.push('\n');
    }
    ManifestReport {
        text,
        closure,
        missing,
    }
}

/// A structured checked verdict: `Checked(theorem)` or a malformed verdict with
/// no theorem identifier.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Verdict {
    Absent,
    Checked(String),
    Malformed,
}

fn structured_verdict(transcript: &str) -> Verdict {
    for line in transcript.lines() {
        let line = line.trim();
        let Some(rest) = line.strip_prefix(VERDICT_MARKER) else {
            continue;
        };
        let mut checked = false;
        let mut theorem = None;
        for field in rest.split_whitespace() {
            if field == "status=checked" {
                checked = true;
            } else if let Some(name) = field.strip_prefix("theorem=") {
                if !name.is_empty() {
                    theorem = Some(name.to_string());
                }
            }
        }
        if checked {
            return match theorem {
                Some(name) => Verdict::Checked(name),
                None => Verdict::Malformed,
            };
        }
    }
    Verdict::Absent
}

/// The adjudicator admits only a `CheckedVerdict` line naming exactly the same
/// theorem and no `Rejection`.  The theorem field is compared as a whole
/// whitespace-separated field, so `theorem=T_EXTRA` never admits `T`.  The
/// adjudicator's own exit status is checked by the caller; this is the log half
/// of the requirement (T11.30.1).
fn adjudicator_admitted(log: &str, theorem: &str) -> bool {
    if log.contains("Rejection") {
        return false;
    }
    let target = format!("theorem={theorem}");
    log.lines().any(|line| {
        let mut fields = line.split_whitespace();
        fields.next() == Some("CheckedVerdict") && fields.any(|field| field == target.as_str())
    })
}

/// A residual record that cannot be read uniquely.  These are typed rejections:
/// the classifier never falls back to a guess or to an earlier line.
#[derive(Debug, Clone, PartialEq, Eq)]
enum ResidualError {
    /// There is no `===RESIDUAL===` marker at all.
    Missing,
    /// More than one residual block (or more than one terminator).
    Duplicate,
    /// The block is not closed by `===END===`.
    Unterminated,
    /// The block carries conflicting goal-count records.
    AmbiguousCount(String),
}

impl ResidualError {
    fn reason(&self) -> String {
        match self {
            ResidualError::Missing => "capture has no ===RESIDUAL=== block".to_string(),
            ResidualError::Duplicate => {
                "capture has more than one ===RESIDUAL=== or ===END=== record".to_string()
            }
            ResidualError::Unterminated => {
                "the ===RESIDUAL=== block is not terminated by ===END===".to_string()
            }
            ResidualError::AmbiguousCount(detail) => {
                format!("the residual block carries contradictory goal-count records: {detail}")
            }
        }
    }
}

/// The unique final `===RESIDUAL=== … ===END===` block, without its markers.
/// Missing, duplicated and unterminated records are typed errors (T11.31.1).
fn residual_block(transcript: &str) -> Result<&str, ResidualError> {
    let mut starts = transcript.match_indices(RESIDUAL_MARKER);
    let Some((start, _)) = starts.next() else {
        return Err(ResidualError::Missing);
    };
    if starts.next().is_some() {
        return Err(ResidualError::Duplicate);
    }
    let rest = &transcript[start + RESIDUAL_MARKER.len()..];
    let mut ends = rest.match_indices(END_MARKER);
    let Some((end, _)) = ends.next() else {
        return Err(ResidualError::Unterminated);
    };
    if ends.next().is_some() {
        return Err(ResidualError::Duplicate);
    }
    Ok(&rest[..end])
}

/// Parse one `N subgoal[s] [(N total)]` line.  `Ok(None)` means the line is not
/// a goal-count record; `Err` means it is one but contradicts itself.
fn parse_goal_count_line(line: &str) -> Result<Option<usize>, String> {
    let digits_len = line.chars().take_while(|c| c.is_ascii_digit()).count();
    if digits_len == 0 {
        return Ok(None);
    }
    let Ok(count) = line[..digits_len].parse::<usize>() else {
        return Ok(None);
    };
    let Some(rest) = line[digits_len..].strip_prefix(" subgoal") else {
        return Ok(None);
    };
    // `subgoals` is the plural spelling; `subgoal` is the singular.
    let rest = rest.strip_prefix('s').unwrap_or(rest).trim_end();
    if rest.is_empty() {
        return Ok(Some(count));
    }
    let Some(rest) = rest.strip_prefix(" (") else {
        return Ok(None);
    };
    let Some(total) = rest.strip_suffix(" total)") else {
        return Ok(None);
    };
    let Ok(total) = total.parse::<usize>() else {
        return Ok(None);
    };
    if total != count {
        return Err(format!(
            "the printed count {count} contradicts the printed total {total}"
        ));
    }
    Ok(Some(count))
}

/// The goal count printed *inside the residual block only* (T11.31.1).  An
/// earlier `N subgoals` line in the transcript cannot win, and more than one
/// count record in the block is a contradiction, not a choice.
fn printed_subgoal_count(block: &str) -> Result<Option<usize>, ResidualError> {
    let mut found = None;
    for line in block.lines() {
        let count = parse_goal_count_line(line.trim()).map_err(ResidualError::AmbiguousCount)?;
        let Some(count) = count else {
            continue;
        };
        if let Some(previous) = found {
            return Err(ResidualError::AmbiguousCount(format!(
                "more than one goal-count line ({previous} then {count})"
            )));
        }
        found = Some(count);
    }
    Ok(found)
}

fn sha256_hex(bytes: &[u8]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(bytes);
    hex(&hasher.finalize())
}

fn hex(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        out.push_str(&format!("{byte:02x}"));
    }
    out
}

fn json_escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out
}

fn is_valid_digest(digest: &str) -> bool {
    digest.len() == 64 && digest.chars().all(|c| c.is_ascii_hexdigit())
}

/// Classify a capture transcript.  `exit_code` is the capture process status,
/// `adjudicate` is the optional `(exit, log)` pair from an independent
/// adjudicator run.
fn classify(transcript: &str, exit_code: i32, adjudicate: Option<(i32, &str)>) -> Outcome {
    // 1. A non-zero process exit is the strongest fact and is never a residual.
    if exit_code != 0 {
        return Outcome::ProcessFailed {
            reason: format!("capture exited {exit_code}"),
        };
    }
    // 2. A tactic exception disqualifies any measurement.
    if transcript.contains(EXCEPTION_MARKER) {
        return Outcome::TacticFailed {
            reason: exception_reason(transcript),
        };
    }
    // 3. A goal-stack extraction failure is a capture failure, not an empty
    //    residual.  The driver used to swallow it with `with _ -> ()`, which
    //    made an unreadable stack look like a verified zero-goal residual
    //    (T11.33.1).
    if transcript.contains(EXTRACTION_FAILURE_MARKER) {
        return Outcome::Unobservable {
            reason: extraction_failure_reason(transcript),
        };
    }

    let verdict = structured_verdict(transcript);
    // Read the residual record exactly once.  Missing, duplicate, unterminated
    // and contradictory records are typed rejections, never guesses (T11.31.1).
    let block = match residual_block(transcript) {
        Ok(block) => block,
        Err(error) => {
            return Outcome::Unobservable {
                reason: error.reason(),
            }
        }
    };
    let subgoals = match printed_subgoal_count(block) {
        Ok(count) => count,
        Err(error) => {
            return Outcome::Unobservable {
                reason: error.reason(),
            }
        }
    };
    let empty_print =
        block.trim().is_empty() || block.contains(CLOSED_MARKER) || block.contains("No subgoals");
    let has_goals = match subgoals {
        Some(count) => count > 0,
        None => !empty_print,
    };

    match verdict {
        Verdict::Checked(theorem) => {
            if has_goals {
                // A claimed close alongside a live goal stack is contradictory.
                return Outcome::Unobservable {
                    reason: "checked verdict contradicts a non-empty residual block".to_string(),
                };
            }
            match adjudicate {
                Some((0, log)) if adjudicator_admitted(log, &theorem) => {
                    Outcome::Closed { theorem }
                }
                Some((code, _)) if code != 0 => Outcome::Unobservable {
                    reason: format!("checked verdict was not admitted: adjudicator exited {code}"),
                },
                Some((_, _)) => Outcome::Unobservable {
                    reason: "checked verdict was not admitted by the adjudicator".to_string(),
                },
                None => Outcome::Unobservable {
                    reason: "closed capture claim was not adjudicated".to_string(),
                },
            }
        }
        Verdict::Malformed => Outcome::Unobservable {
            reason: "===VERDICT=== line has no checked theorem identifier".to_string(),
        },
        Verdict::Absent => residual_outcome(block, subgoals),
    }
}

fn residual_outcome(block: &str, subgoals: Option<usize>) -> Outcome {
    // An empty-goal print is a residual with zero goals, not an acceptance.
    let empty_print =
        block.trim().is_empty() || block.contains(CLOSED_MARKER) || block.contains("No subgoals");
    let count = match subgoals {
        Some(n) => n,
        None if empty_print => 0,
        None => {
            return Outcome::Unobservable {
                reason: "the residual block is not an empty print and carries no goal count"
                    .to_string(),
            }
        }
    };
    // A non-empty block with an explicit zero count is contradictory, and so is
    // a positive count printed alongside an empty-goal marker.
    if count == 0 && !empty_print {
        return Outcome::Unobservable {
            reason: "the residual block reports zero goals but is not an empty print".to_string(),
        };
    }
    if count > 0 && empty_print {
        return Outcome::Unobservable {
            reason: "the residual block reports goals alongside an empty-goal print".to_string(),
        };
    }
    Outcome::Residual {
        subgoals: count,
        snapshot_sha256: sha256_hex(block.as_bytes()),
        snapshot_bytes: block.len(),
    }
}

fn exception_reason(transcript: &str) -> String {
    let Some(at) = transcript.find(EXCEPTION_MARKER) else {
        return "tactic exception".to_string();
    };
    let rest = transcript[at + EXCEPTION_MARKER.len()..].trim_start();
    let line = rest.lines().next().unwrap_or("").trim();
    if line.is_empty() {
        "tactic exception (no detail)".to_string()
    } else {
        line.to_string()
    }
}

/// The reason recorded for an extraction failure.  The exception text is
/// preserved verbatim, so the failure is auditable rather than an empty block.
fn extraction_failure_reason(transcript: &str) -> String {
    let Some(at) = transcript.find(EXTRACTION_FAILURE_MARKER) else {
        return "goal-stack extraction failed".to_string();
    };
    let rest = transcript[at + EXTRACTION_FAILURE_MARKER.len()..].trim_start();
    let line = rest.lines().next().unwrap_or("").trim();
    if line.is_empty() {
        "goal-stack extraction failed (no exception text)".to_string()
    } else {
        format!("goal-stack extraction failed: {line}")
    }
}

fn hash_component(hasher: &mut Sha256, label: &str, bytes: &[u8]) {
    hasher.update((label.len() as u64).to_be_bytes());
    hasher.update(label.as_bytes());
    hasher.update((bytes.len() as u64).to_be_bytes());
    hasher.update(bytes);
}

/// `P = H(binary, specification, logical environment, kernel)`.  Stable across
/// refinement attempts: only the candidate and the execution environment change.
fn problem_context_id(
    binary: &[u8],
    specification: &[u8],
    logical_environment: &[u8],
    kernel: &[u8],
) -> String {
    let mut hasher = Sha256::new();
    hasher.update((PROBLEM_DOMAIN.len() as u64).to_be_bytes());
    hasher.update(PROBLEM_DOMAIN);
    hash_component(&mut hasher, "binary", binary);
    hash_component(&mut hasher, "specification", specification);
    hash_component(&mut hasher, "logical_environment", logical_environment);
    hash_component(&mut hasher, "kernel", kernel);
    hex(&hasher.finalize())
}

/// `A = H(P, candidate, execution environment)`.  Binds the problem identity so
/// an attempt cannot be transplanted to another problem.
fn attempt_id(problem: &str, candidate: &[u8], execution_environment: &[u8]) -> String {
    let mut hasher = Sha256::new();
    hasher.update((ATTEMPT_DOMAIN.len() as u64).to_be_bytes());
    hasher.update(ATTEMPT_DOMAIN);
    hash_component(&mut hasher, "problem", problem.as_bytes());
    hash_component(&mut hasher, "candidate", candidate);
    hash_component(&mut hasher, "execution_environment", execution_environment);
    hex(&hasher.finalize())
}

fn usage() -> &'static str {
    "usage:\n\
     \x20 capture_outcome classify --transcript <file> --exit-code <n> \\\n\
     \x20     --problem <hex> --attempt <hex> \\\n\
     \x20     [--adjudicate-exit <n>] [--adjudicator-log <file>]\n\
     \x20 capture_outcome context-key --binary <f> --specification <f> \\\n\
     \x20     --candidate <f> --library <f> --kernel <f> --execution <f>\n\
     \x20 capture_outcome manifest --kind <library|kernel|execution> --output <f> \\\n\
     \x20     [--hash <f>]... [--unhashed <text>]... [--note <text>]...\n\
     \x20 capture_outcome role --transcript <f>   (diagnostic only)\n\
          \x20 capture_outcome list-goals --transcript <f>   (one line per residual goal)\n\
     \x20 capture_outcome observation --problem <hex> --attempt <hex> \\\n\
     \x20     --region <identity> \\\n\
     \x20     --induction <initialisation|preservation|exit|zero-trip> \\\n\
     \x20     --invariant <component> --transition <tag> \\\n\
     \x20     --subgoals <n> --snapshot <f>\n\
     \x20 note: completeness is relative to declared components, not proof of \
     exhaustive system dependency closure"
}

fn run(args: &[String]) -> Result<u8, String> {
    let mode = args.first().map(String::as_str).unwrap_or("classify");
    match mode {
        "-h" | "--help" | "help" => {
            println!("{}", usage());
            Ok(0)
        }
        "context-key" => run_context_key(&args[1..]),
        "classify" => run_classify(&args[1..]),
        "manifest" => run_manifest(&args[1..]),
        "role" => run_role(&args[1..]),
        "list-goals" | "--list-goals" => run_list_goals(&args[1..]),
        "observation" => run_observation(&args[1..]),
        other => Err(format!("unknown mode {other:?}")),
    }
}

/// Write one environment manifest and report its closure status.  `--hash`
/// components are expected: if one cannot be read the manifest records
/// `missing=<path>`, the closure is `open`, and the exit status is 5 (an error,
/// not a skip).  `--unhashed` components make the closure `open` with status 4.
fn run_manifest(args: &[String]) -> Result<u8, String> {
    let mut kind = None;
    let mut output = None;
    let mut hashes = Vec::new();
    let mut unhashed = Vec::new();
    let mut notes = Vec::new();
    let mut i = 0;
    while i < args.len() {
        let flag = args[i].as_str();
        let value = args
            .get(i + 1)
            .ok_or_else(|| format!("{flag} needs a value"))?;
        match flag {
            "--kind" => kind = Some(value.clone()),
            "--output" => output = Some(value.clone()),
            "--hash" => hashes.push(value.clone()),
            "--unhashed" => unhashed.push(value.clone()),
            "--note" => notes.push(value.clone()),
            other => return Err(format!("unknown argument {other:?}")),
        }
        i += 2;
    }
    let kind = kind.ok_or_else(|| "--kind is required".to_string())?;
    let output = output.ok_or_else(|| "--output is required".to_string())?;
    let report = build_manifest(&kind, &hashes, &unhashed, &notes);
    fs::write(&output, &report.text).map_err(|e| format!("cannot write {output}: {e}"))?;
    println!(
        "manifest={kind} closure={} hashed={} unhashed={} missing={}",
        report.closure,
        hashes.len() - report.missing.len(),
        unhashed.len(),
        report.missing.len()
    );
    println!("note: {MANIFEST_COMPLETENESS_NOTE}");
    Ok(report.exit_code())
}

/// Print the **diagnostic** role of each goal in a capture transcript.  The
/// index is printed for orientation only; the role is a text-shape fallback, so
/// the same goal at a different index prints the same role.  This is not an
/// authoritative identity (T11.40.2.3).
fn run_role(args: &[String]) -> Result<u8, String> {
    let mut transcript = None;
    let mut i = 0;
    while i < args.len() {
        let flag = args[i].as_str();
        let value = args
            .get(i + 1)
            .ok_or_else(|| format!("{flag} needs a value"))?;
        match flag {
            "--transcript" => transcript = Some(value.clone()),
            other => return Err(format!("unknown argument {other:?}")),
        }
        i += 2;
    }
    let path = transcript.ok_or_else(|| "--transcript is required".to_string())?;
    let text = fs::read_to_string(&path).map_err(|e| format!("cannot read {path}: {e}"))?;
    let stack = parse_capture_output(&text)
        .map_err(|e| format!("the residual cannot be parsed into goals: {e}"))?;
    for (index, goal) in stack.goals.iter().enumerate() {
        let role = diagnostic_role_from_text(goal)
            .map(ObligationRole::tag)
            .unwrap_or("unclassified");
        println!("GOAL index={index} role={role}");
    }
    Ok(0)
}

/// Collapse a multi-line kernel term onto one line so each residual goal can be
/// listed on its own line.  Whitespace is normalised, not reinterpreted: the
/// term is only flattened for listing, never re-parsed.
fn one_line(term: &str) -> String {
    term.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// List each residual goal on its own line with its index, its hypotheses and
/// its conclusion.  Unlike [`run_role`], this is exhaustive and is not a text
/// classifier: it prints the kernel's own terms so a receipt can enumerate the
/// premises individually (XCII.185).  The existing `classify` JSON is unchanged.
///
/// The goal splitter lives here (not in `parse_capture_output`) because the
/// kernel prints a goal as its hypotheses *followed by* its conclusion, and a
/// conclusion is a multi-line backtick term.  A new goal begins when a fresh
/// hypothesis block appears after a conclusion; that boundary is what gives one
/// printed line per residual.
fn run_list_goals(args: &[String]) -> Result<u8, String> {
    let mut transcript = None;
    let mut i = 0;
    while i < args.len() {
        let flag = args[i].as_str();
        let value = args
            .get(i + 1)
            .ok_or_else(|| format!("{flag} needs a value"))?;
        match flag {
            "--transcript" => transcript = Some(value.clone()),
            other => return Err(format!("unknown argument {other:?}")),
        }
        i += 2;
    }
    let path = transcript.ok_or_else(|| "--transcript is required".to_string())?;
    let text = fs::read_to_string(&path).map_err(|e| format!("cannot read {path}: {e}"))?;
    let goals = split_residual_goals(&text);
    println!("GOALS {}", goals.len());
    for (index, goal) in goals.iter().enumerate() {
        println!(
            "GOAL index={index} hypotheses={} conclusion={}",
            goal.hypotheses.len(),
            one_line(&goal.conclusion)
        );
        for (hyp_index, term) in &goal.hypotheses {
            println!("HYP goal={index} index={hyp_index} term={}", one_line(term));
        }
    }
    Ok(0)
}

/// One residual goal as printed by the kernel: its hypotheses (kernel ordinal
/// and verbatim term) and its verbatim conclusion.
struct ListedGoal {
    hypotheses: Vec<(usize, String)>,
    conclusion: String,
}

/// `true` for a kernel hypothesis line, which starts with an ordinal, then
/// whitespace and an opening bracket after trimming (e.g. ` 17 [\`...\`]`).
/// A conclusion-continuation line may also begin with a numeral (`2 EXP 64 …`),
/// so the bracket is required; a bare numeral is not a hypothesis.
fn is_hypothesis_line(trimmed: &str) -> bool {
    let rest = trimmed.trim_start_matches(|c: char| c.is_ascii_digit());
    if rest.len() == trimmed.len() {
        return false;
    }
    rest.trim_start().starts_with('[')
}

/// Split the final `===RESIDUAL=== … ===END===` block into individual goals.
/// The block's first line (`N subgoals (N total)`) is ignored; each goal is a
/// hypothesis run followed by a backtick-introduced, possibly multi-line
/// conclusion.  Returns an empty vector when the transcript has no residual.
fn split_residual_goals(transcript: &str) -> Vec<ListedGoal> {
    let Some(start) = transcript.rfind("===RESIDUAL===") else {
        return Vec::new();
    };
    let rest = &transcript[start + "===RESIDUAL===".len()..];
    let end = rest.find("===END===").unwrap_or(rest.len());
    let block = &rest[..end];
    let mut goals: Vec<ListedGoal> = Vec::new();
    let mut hypotheses: Vec<(usize, String)> = Vec::new();
    let mut conclusion: Option<String> = None;
    // A hypothesis term can span lines (the `ALL (nonoverlapping …)` list);
    // accumulate the raw text from its opening bracket until both backticks of
    // the `` `term` `` wrapper have been seen.
    let mut pending_hyp: Option<(usize, String)> = None;
    let finish_hyp = |pending: &mut Option<(usize, String)>,
                      hypotheses: &mut Vec<(usize, String)>| {
        // Only consume the pending term when its `` `term` `` wrapper has both
        // backticks; an incomplete (multi-line) term must stay pending.
        let span = pending
            .as_ref()
            .and_then(|(_, raw)| match (raw.find('`'), raw.rfind('`')) {
                (Some(open), Some(close)) if close > open => Some((open, close)),
                _ => None,
            });
        if let Some((open, close)) = span {
            if let Some((index, raw)) = pending.take() {
                hypotheses.push((index, raw[open + 1..close].trim().to_string()));
            }
        }
    };
    for line in block.lines() {
        let trimmed = line.trim_start();
        if trimmed.is_empty() {
            continue;
        }
        if is_hypothesis_line(trimmed) {
            // A hypothesis block after a conclusion is the start of the next
            // residual goal; flush the finished one.
            if let Some(finished) = conclusion.take() {
                goals.push(ListedGoal {
                    hypotheses: std::mem::take(&mut hypotheses),
                    conclusion: finished.trim().trim_matches('`').trim().to_string(),
                });
            }
            finish_hyp(&mut pending_hyp, &mut hypotheses);
            let digits: String = trimmed.chars().take_while(|c| c.is_ascii_digit()).collect();
            let index = digits.parse().unwrap_or(0);
            let body = trimmed[digits.len()..].trim_start();
            let raw = body.strip_prefix('[').unwrap_or(body).to_string();
            pending_hyp = Some((index, raw));
            finish_hyp(&mut pending_hyp, &mut hypotheses);
        } else if trimmed.starts_with('`') {
            // The conclusion's first line; continuation lines follow without a
            // leading backtick.
            let text = conclusion.get_or_insert_with(String::new);
            if !text.is_empty() {
                text.push(' ');
            }
            text.push_str(trimmed);
        } else if conclusion.is_some() {
            if let Some(text) = conclusion.as_mut() {
                text.push(' ');
                text.push_str(trimmed);
            }
        } else if pending_hyp.is_some() {
            if let Some((_, raw)) = pending_hyp.as_mut() {
                raw.push(' ');
                raw.push_str(trimmed);
            }
            finish_hyp(&mut pending_hyp, &mut hypotheses);
        } else if let Some(last) = hypotheses.last_mut() {
            // Continuation of a multi-line hypothesis term.
            last.1.push(' ');
            last.1.push_str(trimmed);
        }
    }
    finish_hyp(&mut pending_hyp, &mut hypotheses);
    if let Some(finished) = conclusion {
        goals.push(ListedGoal {
            hypotheses,
            conclusion: finished.trim().trim_matches('`').trim().to_string(),
        });
    }
    goals
}

/// Emit one `ResidualObservation` as JSON.
///
/// The caller supplies the **construction record** (`--region`, `--induction`,
/// `--invariant`, `--transition`), never a role.  The role, the obligation
/// identity and the semantic context are all derived from that record, and all
/// four induction rules can be minted (T11.40.2.4).  This is a prototype
/// constructor, not an authenticated history.
fn run_observation(args: &[String]) -> Result<u8, String> {
    let mut problem = None;
    let mut attempt = None;
    let mut region = None;
    let mut induction = None;
    let mut invariant = None;
    let mut transition = None;
    let mut subgoals = None;
    let mut snapshot = None;
    let mut i = 0;
    while i < args.len() {
        let flag = args[i].as_str();
        let value = args
            .get(i + 1)
            .ok_or_else(|| format!("{flag} needs a value"))?;
        match flag {
            "--problem" => problem = Some(value.clone()),
            "--attempt" => attempt = Some(value.clone()),
            "--region" => region = Some(value.clone()),
            "--induction" => induction = Some(value.clone()),
            "--invariant" => invariant = Some(value.clone()),
            "--transition" => transition = Some(value.clone()),
            "--subgoals" => {
                subgoals = Some(
                    value
                        .parse::<usize>()
                        .map_err(|_| format!("--subgoals {value:?} is not a count"))?,
                )
            }
            "--snapshot" => snapshot = Some(value.clone()),
            // There is deliberately no `--role` or `--context`: they are derived
            // from the construction record, not supplied by the caller.
            other => return Err(format!("unknown argument {other:?}")),
        }
        i += 2;
    }
    let problem =
        ProblemContextId::parse(&problem.ok_or_else(|| "--problem is required".to_string())?)
            .map_err(|e| format!("--problem {e}"))?;
    let attempt = AttemptId::parse(&attempt.ok_or_else(|| "--attempt is required".to_string())?)
        .map_err(|e| format!("--attempt {e}"))?;
    let induction_text = induction.ok_or_else(|| "--induction is required".to_string())?;
    let rule = InductionRule::parse(&induction_text).ok_or_else(|| {
        format!(
            "--induction {induction_text:?} is not an induction rule \
             (initialisation, preservation, exit, zero-trip)"
        )
    })?;
    let identity = ConstructionIdentity::new(
        region.ok_or_else(|| "--region is required".to_string())?,
        rule,
        invariant.ok_or_else(|| "--invariant is required".to_string())?,
        transition.ok_or_else(|| "--transition is required".to_string())?,
    );
    let subgoals = subgoals.ok_or_else(|| "--subgoals is required".to_string())?;
    let snapshot_path = snapshot.ok_or_else(|| "--snapshot is required".to_string())?;
    let snapshot = fs::read_to_string(&snapshot_path)
        .map_err(|e| format!("cannot read {snapshot_path}: {e}"))?;
    let role = ObligationRole::from_induction(rule);
    let obligation = ObligationId::from_construction(&identity);
    let context = semantic_context_for(rule, &identity);
    let observation = ResidualObservation::new(
        problem,
        attempt,
        role,
        obligation,
        context,
        SymbolicResidual::new(subgoals, &snapshot),
    );
    println!("{}", observation.json());
    Ok(0)
}

/// Mint the role-specific semantic context from the construction record.
fn semantic_context_for(rule: InductionRule, identity: &ConstructionIdentity) -> SemanticContextId {
    match rule {
        InductionRule::Initialisation => SemanticContextId::of_initialisation_role(identity),
        InductionRule::Preservation => SemanticContextId::of_preservation_role(identity),
        InductionRule::Exit => SemanticContextId::of_exit_role(identity),
        InductionRule::ZeroTrip => SemanticContextId::of_zero_trip_role(identity),
    }
}

fn run_context_key(args: &[String]) -> Result<u8, String> {
    let mut values: std::collections::BTreeMap<String, String> = std::collections::BTreeMap::new();
    let mut i = 0;
    while i < args.len() {
        let flag = args[i].as_str();
        i += 1;
        let value = args.get(i).ok_or_else(|| format!("{flag} needs a value"))?;
        i += 1;
        values.insert(flag.to_string(), value.clone());
    }
    // Six input components: four belong to the problem identity and two to the
    // attempt identity.  A missing component is a usage error: each identity is
    // only meaningful over its whole context.
    let order = [
        "binary",
        "specification",
        "candidate",
        "library",
        "kernel",
        "execution",
    ];
    let mut components: std::collections::BTreeMap<&str, Vec<u8>> =
        std::collections::BTreeMap::new();
    for name in order {
        let flag = format!("--{name}");
        let path = values
            .remove(&flag)
            .ok_or_else(|| format!("{flag} is required for the context key"))?;
        let bytes = fs::read(&path).map_err(|e| format!("cannot read {path}: {e}"))?;
        components.insert(name, bytes);
    }
    if let Some(extra) = values.keys().next() {
        return Err(format!("unrecognised argument {extra:?}"));
    }
    let component =
        |name: &str| -> &[u8] { components.get(name).map(Vec::as_slice).unwrap_or_default() };
    // The logical environment (`library`) is hashed in the order the caller
    // supplies it.  The caller records lemma hashes in load order and never
    // sorts them (T11.31.3).
    let problem = problem_context_id(
        component("binary"),
        component("specification"),
        component("library"),
        component("kernel"),
    );
    let attempt = attempt_id(&problem, component("candidate"), component("execution"));
    println!("P={problem}");
    println!("A={attempt}");
    Ok(0)
}

fn run_classify(args: &[String]) -> Result<u8, String> {
    let mut transcript_path = None;
    let mut exit_code = None;
    let mut problem = None;
    let mut attempt = None;
    let mut adjudicate_exit = None;
    let mut adjudicator_log = None;
    let mut ledger_in = None;
    let mut observed_out = None;
    let mut i = 0;
    while i < args.len() {
        let flag = args[i].as_str();
        let value = args.get(i + 1);
        let take = |value: Option<&String>| -> Result<String, String> {
            value
                .cloned()
                .ok_or_else(|| format!("{flag} needs a value"))
        };
        match flag {
            "--transcript" => transcript_path = Some(take(value)?),
            "--exit-code" => {
                let raw = take(value)?;
                exit_code = Some(
                    raw.parse()
                        .map_err(|_| format!("--exit-code {raw:?} is not an integer"))?,
                );
            }
            "--problem" => problem = Some(take(value)?),
            "--attempt" => attempt = Some(take(value)?),
            "--adjudicate-exit" => {
                let raw = take(value)?;
                adjudicate_exit = Some(
                    raw.parse()
                        .map_err(|_| format!("--adjudicate-exit {raw:?} is not an integer"))?,
                );
            }
            "--adjudicator-log" => adjudicator_log = Some(take(value)?),
            "--ledger-in" => ledger_in = Some(take(value)?),
            "--observed-out" => observed_out = Some(take(value)?),
            other => return Err(format!("unknown argument {other:?}")),
        }
        i += 2;
    }
    // `--exit-code` is mandatory: an omitted status must not look like zero.
    let exit_code = exit_code.ok_or_else(|| "--exit-code is required".to_string())?;
    // Both identities are mandatory: a record without the whole context bound is
    // invalid (T11.31.2).
    let problem = problem.ok_or_else(|| "--problem is required (the problem id P)".to_string())?;
    let problem = ProblemContextId::parse(&problem).map_err(|e| format!("--problem {e}"))?;
    let attempt = attempt.ok_or_else(|| "--attempt is required (the attempt id A)".to_string())?;
    let attempt = AttemptId::parse(&attempt).map_err(|e| format!("--attempt {e}"))?;
    let transcript = match transcript_path {
        Some(path) => fs::read_to_string(&path).map_err(|e| format!("cannot read {path}: {e}"))?,
        None => return Err("--transcript is required".to_string()),
    };
    let log = match &adjudicator_log {
        Some(path) => {
            Some(fs::read_to_string(path).map_err(|e| format!("cannot read {path}: {e}"))?)
        }
        None => None,
    };
    let adjudicate = match (adjudicate_exit, log.as_deref()) {
        (Some(code), Some(log)) => Some((code, log)),
        (None, Some(_)) => return Err("--adjudicator-log needs --adjudicate-exit".to_string()),
        (Some(_), None) => return Err("--adjudicate-exit needs --adjudicator-log".to_string()),
        (None, None) => None,
    };
    let outcome = classify(&transcript, exit_code, adjudicate);
    println!("{}", outcome.json(problem.as_str(), attempt.as_str()));
    // XCII.280: when a ledger is supplied, apply the observed outcome to it.
    // This never changes the capture's own semantics or exit code; a malformed
    // ledger is reported and the observed output is not written.
    match (ledger_in.as_deref(), observed_out.as_deref()) {
        (Some(ledger_path), Some(out_path)) => {
            let bytes = match fs::read(ledger_path) {
                Ok(b) => b,
                Err(e) => {
                    eprintln!("CERTIFICATE_LEDGER_INVALID cannot read {ledger_path}: {e}");
                    return Ok(2);
                }
            };
            let mut ledger = match certificate::CertificateLedger::parse(&bytes) {
                Ok(l) => l,
                Err(reason) => {
                    eprintln!("CERTIFICATE_LEDGER_INVALID {reason}");
                    return Ok(2);
                }
            };
            let observed = match &outcome {
                Outcome::Closed { .. } => certificate::Observed::Closed,
                Outcome::Residual { .. } => certificate::Observed::Residual,
                Outcome::TacticFailed { .. } => certificate::Observed::TacticFailed,
                Outcome::ProcessFailed { .. } => certificate::Observed::ProcessFailed,
                Outcome::Unobservable { .. } => certificate::Observed::Unobservable,
            };
            certificate::adjudicate_ledger(&mut ledger, observed, false);
            fs::write(out_path, ledger.render())
                .map_err(|e| format!("cannot write {out_path}: {e}"))?;
            let strict_closed = ledger
                .records
                .iter()
                .filter(|r| r.adjudication == certificate::Adjudication::StrictClosed)
                .count();
            let strict_failed = ledger
                .records
                .iter()
                .filter(|r| r.adjudication == certificate::Adjudication::StrictFailed)
                .count();
            println!(
                "CERTIFICATE_LEDGER records={} strict_closed={} strict_failed={}",
                ledger.records.len(),
                strict_closed,
                strict_failed
            );
        }
        (None, None) => {}
        _ => return Err("--ledger-in and --observed-out must be given together".to_string()),
    }
    Ok(outcome.exit_code())
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match run(&args) {
        Ok(code) => ExitCode::from(code),
        Err(message) => {
            eprintln!("capture_outcome: {message}");
            eprintln!("{}", usage());
            ExitCode::from(2)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PROBLEM: &str = "0000000000000000000000000000000000000000000000000000000000000000";
    const ATTEMPT: &str = "1111111111111111111111111111111111111111111111111111111111111111";

    fn identities(
        binary: &[u8],
        specification: &[u8],
        candidate: &[u8],
        library: &[u8],
        kernel: &[u8],
        execution: &[u8],
    ) -> (String, String) {
        let problem = problem_context_id(binary, specification, library, kernel);
        let attempt = attempt_id(&problem, candidate, execution);
        (problem, attempt)
    }

    #[test]
    fn a_nonzero_exit_is_process_failed_even_with_a_residual() {
        let transcript = "===RESIDUAL===\n2 subgoals (2 total)\n===END===\n";
        let outcome = classify(transcript, 1, None);
        assert!(matches!(outcome, Outcome::ProcessFailed { .. }));
        assert_eq!(outcome.exit_code(), 22);
    }

    #[test]
    fn a_tactic_exception_is_tactic_failed() {
        let transcript =
            "===TACTIC EXCEPTION===\nFailure(\"boom\")\n===RESIDUAL===\n1 subgoal\n===END===\n";
        let outcome = classify(transcript, 0, None);
        assert!(matches!(outcome, Outcome::TacticFailed { .. }));
    }

    #[test]
    fn an_empty_goal_print_is_a_zero_residual_not_a_close() {
        let transcript = "===RESIDUAL===\n===CLOSED===\n===END===\n";
        let outcome = classify(transcript, 0, None);
        match outcome {
            Outcome::Residual { subgoals, .. } => assert_eq!(subgoals, 0),
            other => panic!("expected Residual, got {other:?}"),
        }
    }

    #[test]
    fn a_checked_verdict_needs_an_admitted_adjudication() {
        let transcript =
            "===RESIDUAL===\n===CLOSED===\n===VERDICT=== status=checked theorem=T\n===END===\n";
        assert!(matches!(
            classify(transcript, 0, None),
            Outcome::Unobservable { .. }
        ));
        assert!(matches!(
            classify(transcript, 0, Some((1, "Rejection: bad"))),
            Outcome::Unobservable { .. }
        ));
        let admitted = classify(transcript, 0, Some((0, "CheckedVerdict theorem=T hyp=0")));
        assert!(matches!(admitted, Outcome::Closed { .. }));
        assert_eq!(admitted.exit_code(), 0);
    }

    #[test]
    fn an_earlier_goal_count_is_not_reported() {
        // The first `5 subgoals` is outside the residual block; only the final
        // block's `1 subgoal` may be reported (T11.31.1).
        let transcript = "5 subgoals (5 total)\n\
                         0 [`earlier output`]\n\
                         ===RESIDUAL===\n\
                         1 subgoal (1 total)\n\
                         0 [`final goal`]\n\
                         ===END===\n";
        match classify(transcript, 0, None) {
            Outcome::Residual { subgoals, .. } => assert_eq!(subgoals, 1),
            other => panic!("expected Residual(1), got {other:?}"),
        }
    }

    #[test]
    fn a_duplicate_residual_block_is_rejected() {
        let transcript = "===RESIDUAL===\n1 subgoal (1 total)\n===END===\n\
                         ===RESIDUAL===\n2 subgoals (2 total)\n===END===\n";
        match classify(transcript, 0, None) {
            Outcome::Unobservable { reason } => {
                assert!(reason.contains("more than one"), "reason={reason}")
            }
            other => panic!("expected Unobservable, got {other:?}"),
        }
    }

    #[test]
    fn a_contradictory_goal_count_is_rejected() {
        let transcript = "===RESIDUAL===\n1 subgoal (1 total)\n2 subgoals (2 total)\n===END===\n";
        match classify(transcript, 0, None) {
            Outcome::Unobservable { reason } => {
                assert!(reason.contains("contradictory"), "reason={reason}")
            }
            other => panic!("expected Unobservable, got {other:?}"),
        }
    }

    #[test]
    fn a_theorem_name_must_match_exactly() {
        let transcript =
            "===RESIDUAL===\n===CLOSED===\n===VERDICT=== status=checked theorem=T\n===END===\n";
        // A superstring must not be admitted by substring matching.
        assert!(matches!(
            classify(
                transcript,
                0,
                Some((0, "CheckedVerdict theorem=T_EXTRA hyp=0"))
            ),
            Outcome::Unobservable { .. }
        ));
        assert!(matches!(
            classify(transcript, 0, Some((0, "CheckedVerdict theorem=XT hyp=0"))),
            Outcome::Unobservable { .. }
        ));
        // The exact field still admits.
        assert!(matches!(
            classify(transcript, 0, Some((0, "CheckedVerdict theorem=T hyp=0"))),
            Outcome::Closed { .. }
        ));
    }

    #[test]
    fn every_residual_record_carries_both_identities() {
        let transcript = "===RESIDUAL===\n2 subgoals (2 total)\n===END===\n";
        let json = classify(transcript, 0, None).json(PROBLEM, ATTEMPT);
        assert!(json.contains(&format!("\"problem\":\"{PROBLEM}\"")));
        assert!(json.contains(&format!("\"attempt\":\"{ATTEMPT}\"")));
    }

    #[test]
    fn changing_the_candidate_changes_the_attempt_but_not_the_problem() {
        let base = identities(b"bin", b"spec", b"cand", b"lib", b"kernel", b"exec");
        let refined = identities(b"bin", b"spec", b"cand2", b"lib", b"kernel", b"exec");
        assert_eq!(
            base.0, refined.0,
            "P must be stable across refinement attempts"
        );
        assert_ne!(base.1, refined.1, "changing the candidate must change A");

        let other_binary = identities(b"bin2", b"spec", b"cand", b"lib", b"kernel", b"exec");
        assert_ne!(base.0, other_binary.0, "changing the binary must change P");
        assert_ne!(
            base.1, other_binary.1,
            "changing the binary must change A as well"
        );
    }

    #[test]
    fn reordering_two_lemma_files_changes_the_key() {
        // The logical environment is hashed in load order, never sorted.
        let ordered = identities(
            b"bin",
            b"spec",
            b"cand",
            b"lemma_a\nlemma_b\n",
            b"kernel",
            b"exec",
        );
        let reordered = identities(
            b"bin",
            b"spec",
            b"cand",
            b"lemma_b\nlemma_a\n",
            b"kernel",
            b"exec",
        );
        assert_ne!(
            ordered.0, reordered.0,
            "reordering lemma files must change P"
        );
        assert_ne!(
            ordered.1, reordered.1,
            "reordering lemma files must change A through P"
        );
    }

    #[test]
    fn the_identity_encoding_is_length_prefixed_and_order_fixed() {
        let a = problem_context_id(b"ab", b"spec", b"lib", b"kernel");
        let b = problem_context_id(b"a", b"spec", b"lib", b"kernel");
        assert_ne!(a, b);
        // Moving a byte between components changes the identity.
        let split_a = problem_context_id(b"a", b"b", b"lib", b"kernel");
        let split_b = problem_context_id(b"ab", b"", b"lib", b"kernel");
        assert_ne!(split_a, split_b);
        // The attempt binds the problem identity, so a different P changes A.
        let attempt_a = attempt_id(&a, b"cand", b"exec");
        let attempt_b = attempt_id(&b, b"cand", b"exec");
        assert_ne!(attempt_a, attempt_b);
    }

    // --- T11.33.1: extraction failure is not an empty residual -------------

    #[test]
    fn a_goal_stack_extraction_failure_is_unobservable() {
        let transcript = "===RESIDUAL===\n\
                          ===EXTRACTION FAILURE===\n\
                          Failure(\"hd: empty goal stack\")\n\
                          ===END===\n";
        match classify(transcript, 0, None) {
            Outcome::Unobservable { reason } => {
                assert!(reason.contains("extraction failed"), "reason={reason}");
                assert!(
                    reason.contains("hd: empty goal stack"),
                    "the exception text must be preserved: {reason}"
                );
            }
            other => panic!("an extraction failure must be Unobservable, got {other:?}"),
        }
    }

    #[test]
    fn an_extraction_failure_is_never_a_zero_residual() {
        let transcript =
            "===RESIDUAL===\n===EXTRACTION FAILURE===\nInvalid_argument(\"p\")\n===END===\n";
        let outcome = classify(transcript, 0, None);
        assert!(!matches!(outcome, Outcome::Residual { .. }));
        assert_eq!(outcome.exit_code(), 23);
        assert_eq!(outcome.tag(), "Unobservable");
    }

    // --- T11.33.2: manifest closure status ----------------------------------

    fn cargo_toml() -> String {
        format!("{}/Cargo.toml", env!("CARGO_MANIFEST_DIR"))
    }

    #[test]
    fn a_fully_hashed_manifest_is_complete() {
        let path = cargo_toml();
        let report = build_manifest("library", std::slice::from_ref(&path), &[], &[]);
        assert_eq!(report.closure, "complete");
        assert_eq!(report.exit_code(), MANIFEST_COMPLETE);
        assert!(report
            .text
            .starts_with("manifest=library closure=complete\n"));
        let digest = sha256_hex(&fs::read(&path).expect("read Cargo.toml"));
        assert!(report.text.contains(&format!("{digest}  {path}")));
    }

    #[test]
    fn a_missing_expected_file_is_open_with_its_path() {
        let missing = format!(
            "{}/missing-component-{}.so",
            env!("CARGO_MANIFEST_DIR"),
            std::process::id()
        );
        let report = build_manifest("kernel", std::slice::from_ref(&missing), &[], &[]);
        assert_eq!(report.closure, "open");
        assert_eq!(report.exit_code(), MANIFEST_MISSING);
        assert!(report.text.contains(&format!("missing={missing}")));
        assert!(report.text.contains("closure=open"));
        // The record is explicit; it is not silently omitted.
        assert_eq!(report.missing, vec![missing]);
    }

    #[test]
    fn a_declared_unhashed_component_makes_the_manifest_open() {
        let report = build_manifest(
            "execution",
            &[],
            &["system-libc".to_string(), "findlib-stdlib".to_string()],
            &["compiler_version=5.4.0".to_string()],
        );
        assert_eq!(report.closure, "open");
        assert_eq!(report.exit_code(), MANIFEST_OPEN);
        assert!(report.text.contains("unhashed=system-libc"));
        assert!(report.text.contains("unhashed=findlib-stdlib"));
        assert!(report.text.contains("note=compiler_version=5.4.0"));
    }

    // --- T11.33.3: obligation identity by semantic role ---------------------

    fn stack(transcript: &str) -> Vec<Goal> {
        parse_capture_output(transcript)
            .expect("the synthetic transcript parses")
            .goals
    }

    const ENTRY_GOAL: &str = "`read PC s = word pc /\\ bignum_from_memory (z,0) s = lowdigits x 0`";
    const BODY_GOAL: &str =
        "`val (read X3 s) = 0 <=> bigdigit x j = 0 /\\ highdigits x (j + 1) = 0`";
    const INNER_GOAL: &str =
        "`bignum_from_memory (z,j + 1) s = lowdigits x (j + 1) /\\ read X3 s = highdigits x (j + 1)`";
    const ZERO_GOAL: &str =
        "0 [`m + n - p:num = 0`]\n`bignum_from_memory (z,p) s = bignum_from_memory (z,p) s`";

    fn transcript_of(goals: &[&str]) -> String {
        let mut text = format!(
            "===RESIDUAL===\n{} subgoals ({} total)\n\n",
            goals.len(),
            goals.len()
        );
        for goal in goals {
            text.push_str(goal);
            text.push('\n');
        }
        text.push_str("===END===\n");
        text
    }

    fn sample_identity(rule: InductionRule) -> ConstructionIdentity {
        ConstructionIdentity::new(
            "region=0x1000..0x1040@0x1008",
            rule,
            "invariant=acc(read X6 s)",
            "transition=0x1010:add",
        )
    }

    fn sample_obligation(rule: InductionRule) -> ObligationId {
        ObligationId::from_construction(&sample_identity(rule))
    }

    #[test]
    fn a_role_does_not_depend_on_the_goal_stack_position() {
        // The same body goal at index 2 and at index 5.
        let goals = stack(&transcript_of(&[
            ENTRY_GOAL, ENTRY_GOAL, BODY_GOAL, ENTRY_GOAL, ENTRY_GOAL, BODY_GOAL,
        ]));
        assert_eq!(goals.len(), 6);
        let at_two = diagnostic_role_from_text(&goals[2]);
        let at_five = diagnostic_role_from_text(&goals[5]);
        assert_eq!(at_two, at_five, "position must not change the role");
        assert_eq!(
            at_two,
            Some(ObligationRole::TransitionPreservesInvariant),
            "the body goal must be the transition obligation"
        );
    }

    #[test]
    fn different_goal_shapes_get_different_roles() {
        // The zero-trip goal carries a hypothesis, so it is placed first: the
        // parser attaches hypotheses to the conclusion that follows them.
        let goals = stack(&transcript_of(&[
            ZERO_GOAL, ENTRY_GOAL, BODY_GOAL, INNER_GOAL,
        ]));
        let roles: Vec<_> = goals.iter().map(diagnostic_role_from_text).collect();
        assert_eq!(
            roles,
            vec![
                Some(ObligationRole::EmptyDomainPreservesConservation),
                Some(ObligationRole::EntryEstablishesInvariant),
                Some(ObligationRole::TransitionPreservesInvariant),
                Some(ObligationRole::InnerResultEstablishesOuterRecurrence),
            ]
        );
    }

    #[test]
    fn the_zero_trip_hypothesis_is_recognised_by_its_extent() {
        let transcript = "===RESIDUAL===\n1 subgoal (1 total)\n\n\
                          0 [`m + n - p:num = 0`]\n\
                          `bignum_from_memory (z,p) s = bignum_from_memory (z,p) s`\n\
                          ===END===\n";
        let goals = stack(transcript);
        assert_eq!(
            diagnostic_role_from_text(&goals[0]),
            Some(ObligationRole::EmptyDomainPreservesConservation)
        );
    }

    #[test]
    fn an_unrecognised_shape_is_unclassified_not_guessed() {
        let goals = stack(&transcript_of(&["`read X0 s = word j`"]));
        assert_eq!(diagnostic_role_from_text(&goals[0]), None);
    }

    #[test]
    fn alpha_renaming_changes_the_text_diagnostic_but_not_the_construction_identity() {
        // The same body written with `j` and with `k`.  The bound-variable name
        // is not part of the construction record, so the identity is unchanged.
        let j_goal = "`val (read X3 s) = 0 <=> bigdigit x j = 0 /\\ highdigits x (j + 1) = 0`";
        let k_goal = "`val (read X3 s) = 0 <=> bigdigit x k = 0 /\\ highdigits x (k + 1) = 0`";
        let goals = stack(&transcript_of(&[j_goal, k_goal]));
        assert_eq!(
            diagnostic_role_from_text(&goals[0]),
            Some(ObligationRole::TransitionPreservesInvariant)
        );
        assert_eq!(
            diagnostic_role_from_text(&goals[1]),
            None,
            "the text classifier is not alpha-invariant"
        );
        let construction_role = ObligationRole::from_induction(InductionRule::Preservation);
        assert_eq!(
            construction_role,
            ObligationRole::TransitionPreservesInvariant
        );
        assert_eq!(
            ObligationId::from_construction(&sample_identity(InductionRule::Preservation)),
            ObligationId::from_construction(&sample_identity(InductionRule::Preservation))
        );
        assert_ne!(
            diagnostic_role_from_text(&goals[1]),
            Some(construction_role),
            "the diagnostic must not be treated as the authoritative role"
        );
    }

    #[test]
    fn the_xcii167_accumulator_body_is_a_transition_by_construction() {
        // The real inner body is an accumulator equality over `val(read X6 s)`,
        // `nsum` and word arithmetic.  It contains neither `j + 1` nor a
        // digit-function token, so the text classifier cannot see it.
        let goal = "`val (read X6 s) = nsum (read X6 s) + word (read X5 s)`";
        let goals = stack(&transcript_of(&[goal]));
        assert_eq!(
            diagnostic_role_from_text(&goals[0]),
            None,
            "the text classifier must not be trusted for this body"
        );
        let identity = ConstructionIdentity::new(
            "region=0x1670..0x16b0@0x1678",
            InductionRule::Preservation,
            "invariant=accumulator(val(read X6 s),nsum)",
            "transition=0x1680:add",
        );
        let role = ObligationRole::from_induction(identity.rule);
        assert_eq!(role, ObligationRole::TransitionPreservesInvariant);
        let obligation = ObligationId::from_construction(&identity);
        assert_eq!(obligation.phase, ObligationPhase::Back);
        assert_eq!(obligation.identity.len(), 64);
        assert!(obligation.identity.chars().all(|c| c.is_ascii_hexdigit()));
    }

    #[test]
    fn a_num_zero_hypothesis_on_an_unrelated_quantity_is_not_an_empty_domain() {
        // `q:num = 0` is a fact about an unrelated natural number.  It does not
        // establish that the iteration domain is empty, so the diagnostic
        // refuses rather than assigning the empty-domain role.
        let transcript = "===RESIDUAL===\n1 subgoal (1 total)\n\n\
                          0 [`q:num = 0`]\n\
                          `read X0 s = word j`\n\
                          ===END===\n";
        let goals = stack(transcript);
        assert_eq!(diagnostic_role_from_text(&goals[0]), None);
    }

    #[test]
    fn the_four_construction_roles_have_distinct_identities_and_contexts() {
        let rules = [
            InductionRule::Initialisation,
            InductionRule::Preservation,
            InductionRule::Exit,
            InductionRule::ZeroTrip,
        ];
        let roles: std::collections::BTreeSet<_> = rules
            .iter()
            .map(|rule| ObligationRole::from_induction(*rule).tag())
            .collect();
        let identities: std::collections::BTreeSet<_> = rules
            .iter()
            .map(|rule| ObligationId::from_construction(&sample_identity(*rule)).identity)
            .collect();
        let contexts: std::collections::BTreeSet<_> = rules
            .iter()
            .map(|rule| {
                SemanticContextId::of_construction(&sample_identity(*rule))
                    .as_str()
                    .to_string()
            })
            .collect();
        assert_eq!(roles.len(), 4);
        assert_eq!(identities.len(), 4);
        assert_eq!(contexts.len(), 4);
    }

    // --- the observation record ---------------------------------------------

    fn observation_for(rule: InductionRule) -> ResidualObservation {
        ResidualObservation::new(
            ProblemContextId::parse(PROBLEM).unwrap(),
            AttemptId::parse(ATTEMPT).unwrap(),
            ObligationRole::from_induction(rule),
            sample_obligation(rule),
            SemanticContextId::of_construction(&sample_identity(rule)),
            SymbolicResidual::new(1, "`goal`"),
        )
    }

    #[test]
    fn an_observation_carries_the_role_the_obligation_the_context_and_both_identities() {
        let observation = observation_for(InductionRule::Initialisation);
        let json = observation.json();
        assert!(json.contains(&format!("\"problem\":\"{PROBLEM}\"")));
        assert!(json.contains(&format!("\"attempt\":\"{ATTEMPT}\"")));
        assert!(json.contains("\"role\":\"entry-establishes-invariant\""));
        assert!(json.contains("\"obligation\":{"), "json={json}");
        assert!(
            json.contains(&observation.obligation.identity),
            "json={json}"
        );
        assert!(
            json.contains("induction-rule:initialisation"),
            "json={json}"
        );
        assert!(json.contains(&format!(
            "\"snapshot_sha256\":\"{}\"",
            sha256_hex(b"`goal`")
        )));
    }

    #[test]
    fn two_observations_with_different_roles_are_not_the_same_obligation() {
        assert_ne!(
            observation_for(InductionRule::Initialisation),
            observation_for(InductionRule::Preservation)
        );
        assert_ne!(
            observation_for(InductionRule::Exit).obligation,
            observation_for(InductionRule::ZeroTrip).obligation
        );
    }

    #[test]
    fn an_exact_math_residual_is_carried_and_rendered() {
        let basis = vec!["x".to_string(), "y".to_string()];
        let math = ExactResidual::in_basis(
            &basis,
            &[
                (
                    "x".to_string(),
                    tekmerion::tools::arith_derive::BasePoly::constant(2),
                ),
                (
                    "y".to_string(),
                    tekmerion::tools::arith_derive::BasePoly::constant(-1),
                ),
            ],
        );
        let residual = SymbolicResidual::new(1, "`goal`").with_math(math);
        let json = residual.json();
        assert!(json.contains("\"math\":{"), "json={json}");
        assert!(json.contains("\"comparable\""), "json={json}");
        assert!(json.contains("\"basis\":[\"x\",\"y\"]"), "json={json}");
    }
}

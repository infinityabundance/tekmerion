//! T11.63.5 / T11.65.7 — the generic branch-resolution obligation.
//!
//! # The three surfaces
//!
//! A branch is decided across three surfaces, and each has a different
//! authority:
//!
//! 1. **The candidate** ([`BranchCandidate`]) is a *proposal*.  It names an edge,
//!    the numeric proposition that edge rests on, and the loop-bound premise it
//!    follows from.  It is caller-supplied and carries no authority: a proposal
//!    that says `cmp rax, rax; jne` is taken is simply wrong.
//! 2. **The checked branch** ([`CheckedBranch`]) is a *bound result*.  It exists
//!    only through [`check_branch`], which decodes the pair through the
//!    authoritative flag model, binds the executable and both instruction
//!    addresses, records which producer wrote each flag the branch reads, fixes
//!    the pre-branch machine state, evaluates the edge against any flags the
//!    compare makes determinate, and binds the checked theorem (name and
//!    statement digest).  A `BranchCandidate` alone is never enough: the
//!    constructor requires the checked predicate evidence ([`BranchEvidence`]).
//! 3. **The kernel** is the *authority*.  The emitted HOL tactic discharges the
//!    assumptions a [`CheckedBranch`] names; this module never claims a proof it
//!    did not check.  A refusal is therefore explicit and named, not a silent
//!    assumption.
//!
//! A conditional branch is decided from three decoded facts:
//!
//! * which flags the branch reads — [`ConditionCode`], the authoritative
//!   condition table in [`super::flags`];
//! * which flags the compare writes — [`x86_flag_model`], the authoritative
//!   effect table in the same module;
//! * a checked proposition for one edge, derived by the caller from the loop
//!   bounds and the decoded values (the numeric fact the flags reduce to).
//!
//! With a checked branch the obligation **continues on the certified edge**;
//! with no candidate it **splits into two typed paths** (the positive predicate
//! and its complement).  A compare that does not produce the branch's flags, a
//! branch whose condition is unknown, a compare that leaves a read flag
//! undefined, an edge the compare makes unreachable, or evidence that does not
//! bind the proposed predicate is **refused** rather than guessed.  Nothing here
//! names a routine, a register or a step number: the subject is the decoded
//! instruction pair.
//!
//! The flag model is verified before the condition is accepted.  That ordering
//! matters: `jbe` after `inc` is a well-formed condition over `CF`/`ZF`, but
//! `inc` leaves `CF` alone, so the branch's `CF` belongs to an earlier
//! instruction and cannot be attributed to this compare.  The obligation refuses
//! that instead of silently using the stale flag.

use super::flags::{x86_flag_model, ConditionCode, FlagEffect, FlagId};
use crate::tools::derive::{is_general_register, Step};
use crate::tools::disasm::X86_TRIM_BYTES;
use crate::tools::sha256;

/// Which edge of a conditional branch a candidate proposes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BranchEdge {
    /// The branch is taken (control transfers to the target).
    Taken,
    /// The branch falls through to the next instruction.
    NotTaken,
}

impl BranchEdge {
    /// `true` for the taken edge.
    pub fn taken(self) -> bool {
        matches!(self, BranchEdge::Taken)
    }
}

/// A proposed edge of a conditional branch — **not** a certificate.
///
/// `numeric` is the predicate the condition reduces to once the flag writes are
/// read back (for a `sub a,b; jbe` this is `val a <= val b`); `premise` is the
/// loop-bound fact it follows from (for a PADOWN inner pass, `~(extent = 0)`
/// when the edge is not taken).  The caller proposes this through the numeric
/// face; [`check_branch`] must still check the decoded compare and bind the
/// evidence before any edge is accepted.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BranchCandidate {
    pub edge: BranchEdge,
    pub numeric: String,
    pub premise: String,
}

/// Checked predicate evidence: the kernel theorem that establishes the
/// candidate's numeric proposition, and the SHA-256 of that proposition.
///
/// The statement is the canonical numeric predicate itself (it must equal the
/// candidate's `numeric`), so the digest binds the exact fact the theorem is
/// claimed to establish.  [`check_branch`] recomputes the digest from
/// `statement`; a supplied digest that does not match is refused.  Build one
/// with [`BranchEvidence::new`] so the digest is derived, never hand-typed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BranchEvidence {
    /// The kernel theorem that establishes the statement.
    pub theorem: String,
    /// The canonical numeric predicate the theorem establishes.
    pub statement: String,
    /// Lowercase SHA-256 of `statement`.
    pub statement_digest: String,
}

impl BranchEvidence {
    /// Bind a theorem name to a statement, deriving the statement digest.
    pub fn new(theorem: impl Into<String>, statement: impl Into<String>) -> BranchEvidence {
        let statement = statement.into();
        let statement_digest = sha256::hex(statement.as_bytes());
        BranchEvidence {
            theorem: theorem.into(),
            statement,
            statement_digest,
        }
    }
}

/// Where a branch sits: the executable it belongs to and the pre-branch machine
/// state its flags are read from.  Both are bound into a [`CheckedBranch`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BranchSite<'a> {
    /// The executable (the decoded object, not a routine name).
    pub executable: &'a str,
    /// The pre-branch state binder the flags are read from.
    pub state: &'a str,
}

/// One flag the branch reads, attributed to the instruction that produced it.
///
/// [`check_branch`] fills this from the decoded compare, so a checked branch
/// records *which producer wrote each flag read*, not merely that some compare
/// did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FlagDefinition {
    pub flag: FlagId,
    pub effect: FlagEffect,
    pub producer_index: usize,
    pub producer_address: i64,
}

/// A token only this module can mint; it seals [`CheckedBranch`] so the type
/// cannot be built by a struct literal anywhere else.
mod sealed {
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub(super) struct Sealed;
}

/// A branch edge that has been checked and bound.
///
/// This type is **not** constructible from a [`BranchCandidate`] alone, nor from
/// any literal outside this module: the private seal below means the only
/// constructor is [`check_branch`], which requires the checked predicate
/// evidence.  It binds the five items the trust boundary requires:
///
/// * the executable id and the instruction address of the compare and branch;
/// * the reaching flag definitions (the producer of every flag the branch reads);
/// * the pre-branch machine state (the binder/state id);
/// * the proved predicate and the selected edge;
/// * the checked theorem (name and statement digest) that establishes it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CheckedBranch {
    /// The executable the branch belongs to.
    pub executable: String,
    /// The compare's 1-based step index and address.
    pub compare_index: usize,
    pub compare_address: i64,
    /// The branch's 1-based step index and address.
    pub branch_index: usize,
    pub branch_address: i64,
    /// Every flag the branch reads, with its producer.
    pub flag_definitions: Vec<FlagDefinition>,
    /// The pre-branch state binder.
    pub state: String,
    /// The flag-level predicate (`read CF s \/ read ZF s`).
    pub flag_predicate: String,
    /// The proved numeric predicate the edge rests on.
    pub predicate: String,
    /// The loop-bound premise the predicate follows from.
    pub premise: String,
    /// The selected, checked edge.
    pub edge: BranchEdge,
    /// The theorem that establishes `predicate`.
    pub theorem: String,
    /// The SHA-256 of `predicate` (the theorem's canonical statement).
    pub statement_digest: String,
    /// Seals the type: a `CheckedBranch` exists only through [`check_branch`].
    _seal: sealed::Sealed,
}

impl CheckedBranch {
    /// The flag-level fact to assume before stepping the branch: the predicate
    /// itself for the taken edge and its negation for the not-taken edge.
    pub fn assumption(&self) -> String {
        if self.edge.taken() {
            self.flag_predicate.clone()
        } else {
            format!("~{}", self.flag_predicate)
        }
    }
}

/// The decoded subject of a branch: the compare that set the flags and the
/// branch that reads them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BranchSubject {
    pub compare_mnemonic: String,
    pub compare_operands: Vec<String>,
    pub branch_mnemonic: String,
    pub condition: ConditionCode,
}

impl BranchSubject {
    /// The flags the branch reads.
    pub fn flags_read(&self) -> &'static [FlagId] {
        self.condition.reads()
    }
}

/// The outcome of the obligation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BranchResolution {
    /// A candidate was checked and one edge is bound.
    Resolved(CheckedBranch),
    /// No candidate: the branch is split into two typed paths.
    Split {
        subject: BranchSubject,
        /// The predicate for the taken path.
        taken: String,
        /// The predicate for the not-taken path.
        not_taken: String,
    },
}

impl BranchResolution {
    /// The flag-level fact to assume before stepping the branch, when the edge is
    /// resolved: the predicate itself for the taken edge and its negation for the
    /// not-taken edge.  `None` for a split (both paths remain).
    pub fn assumption(&self) -> Option<String> {
        match self {
            BranchResolution::Resolved(checked) => Some(checked.assumption()),
            BranchResolution::Split { .. } => None,
        }
    }
}

/// Why the obligation could not be formed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BranchRefusal {
    /// The first instruction does not write any modelled flag.
    NotACompare { mnemonic: String },
    /// The second instruction is not a conditional branch.
    NotConditional { mnemonic: String },
    /// The flag model does not cover the compare.
    UnknownFlagModel { mnemonic: String },
    /// The compare does not write every flag the branch reads.
    FlagsNotProduced {
        branch: String,
        reads: Vec<FlagId>,
        compare_writes: Vec<FlagId>,
    },
    /// The compare leaves a flag the branch reads architecturally undefined.
    UndefinedComparison { branch: String, flags: Vec<FlagId> },
    /// The compare makes the proposed edge unreachable (e.g. `cmp rax, rax;
    /// jne` cannot be taken).
    UnreachableEdge {
        branch: String,
        compare: String,
        operands: Vec<String>,
        edge: BranchEdge,
        /// The truth of the branch's condition under the flags the compare fixes.
        taken_truth: bool,
    },
    /// A candidate was supplied without the checked predicate evidence.
    MissingEvidence { edge: BranchEdge },
    /// The evidence names no theorem.
    EmptyTheoremName,
    /// The evidence's statement is empty.
    EmptyEvidenceStatement { theorem: String },
    /// The evidence is about a different predicate than the candidate proposes.
    EvidenceNotAboutPredicate {
        theorem: String,
        expected: String,
        found: String,
    },
    /// The supplied statement digest does not match the statement's bytes.
    EvidenceDigestMismatch {
        theorem: String,
        supplied: String,
        computed: String,
    },
    /// No instruction before the branch writes the flags it reads.
    NoReachingProducer { branch: String, reads: Vec<FlagId> },
}

impl std::fmt::Display for BranchRefusal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            BranchRefusal::NotACompare { mnemonic } => {
                write!(f, "`{mnemonic}` writes no flag, so it is not a compare")
            }
            BranchRefusal::NotConditional { mnemonic } => {
                write!(f, "`{mnemonic}` is not a conditional branch")
            }
            BranchRefusal::UnknownFlagModel { mnemonic } => {
                write!(f, "no flag model for `{mnemonic}`")
            }
            BranchRefusal::FlagsNotProduced {
                branch,
                reads,
                compare_writes,
            } => write!(
                f,
                "`{branch}` reads {:?}, but the compare writes only {:?}",
                reads, compare_writes
            ),
            BranchRefusal::UndefinedComparison { branch, flags } => write!(
                f,
                "`{branch}` reads {:?}, which the compare leaves undefined",
                flags
            ),
            BranchRefusal::UnreachableEdge {
                branch,
                compare,
                operands,
                edge,
                taken_truth,
            } => write!(
                f,
                "`{compare} {}` fixes the flags, so `{branch}` is {}, but the {} edge was proposed",
                operands.join(", "),
                if *taken_truth { "taken" } else { "not taken" },
                edge_label(*edge)
            ),
            BranchRefusal::MissingEvidence { edge } => write!(
                f,
                "a {} edge was proposed without the checked predicate evidence",
                edge_label(*edge)
            ),
            BranchRefusal::EmptyTheoremName => {
                write!(f, "the predicate evidence names no theorem")
            }
            BranchRefusal::EmptyEvidenceStatement { theorem } => {
                write!(f, "the evidence for `{theorem}` has an empty statement")
            }
            BranchRefusal::EvidenceNotAboutPredicate {
                theorem,
                expected,
                found,
            } => write!(
                f,
                "the evidence `{theorem}` is about `{found}`, not the proposed predicate `{expected}`"
            ),
            BranchRefusal::EvidenceDigestMismatch {
                theorem,
                supplied,
                computed,
            } => write!(
                f,
                "the statement digest supplied for `{theorem}` is `{supplied}`, but the statement hashes to `{computed}`"
            ),
            BranchRefusal::NoReachingProducer { branch, reads } => write!(
                f,
                "`{branch}` reads {:?}, but no preceding instruction writes them",
                reads
            ),
        }
    }
}

impl std::error::Error for BranchRefusal {}

fn edge_label(edge: BranchEdge) -> &'static str {
    if edge.taken() {
        "taken"
    } else {
        "not-taken"
    }
}

/// Decode the branch subject, verifying the flag model of the compare.
///
/// The branch condition is accepted only when *every* flag it reads is written
/// (and defined) by the compare.  An `Undefined` write is refused: the branch
/// would be reading a value the architecture does not define.
pub fn decode_branch(compare: &Step, branch: &Step) -> Result<BranchSubject, BranchRefusal> {
    let condition = ConditionCode::from_mnemonic(&branch.mnemonic).ok_or_else(|| {
        BranchRefusal::NotConditional {
            mnemonic: branch.mnemonic.clone(),
        }
    })?;
    let model = x86_flag_model(&compare.mnemonic, &compare.operands).map_err(|error| {
        BranchRefusal::UnknownFlagModel {
            mnemonic: error_display(error),
        }
    })?;
    if !model.writes_any() {
        return Err(BranchRefusal::NotACompare {
            mnemonic: compare.mnemonic.clone(),
        });
    }
    let writes: Vec<(FlagId, FlagEffect)> = model.writes().collect();
    let compare_writes: Vec<FlagId> = writes.iter().map(|(flag, _)| *flag).collect();
    let reads = condition.reads();
    // Every read flag must be written by this compare.
    let missing: Vec<FlagId> = reads
        .iter()
        .copied()
        .filter(|flag| !writes.iter().any(|(written, _)| written == flag))
        .collect();
    if !missing.is_empty() {
        return Err(BranchRefusal::FlagsNotProduced {
            branch: branch.mnemonic.clone(),
            reads: missing,
            compare_writes,
        });
    }
    let undefined: Vec<FlagId> = reads
        .iter()
        .copied()
        .filter(|flag| {
            writes
                .iter()
                .any(|(written, effect)| written == flag && *effect == FlagEffect::Undefined)
        })
        .collect();
    if !undefined.is_empty() {
        return Err(BranchRefusal::UndefinedComparison {
            branch: branch.mnemonic.clone(),
            flags: undefined,
        });
    }
    Ok(BranchSubject {
        compare_mnemonic: compare.mnemonic.clone(),
        compare_operands: compare.operands.clone(),
        branch_mnemonic: branch.mnemonic.clone(),
        condition,
    })
}

/// The decoded compare facts a frame generator needs, exposed from the
/// authoritative flag model rather than re-derived per routine.
///
/// `flags_read` is exactly the set the branch's condition consumes; `flag_writes`
/// is what the compare defines; `operands` is the decoded operand list (the x86
/// stream decodes in Intel order, so the destination is first).  A consumer that
/// renders a frame fact must spell the operand reads in its own state
/// vocabulary; this type only carries the decoded facts, so nothing here is
/// keyed to a routine, a register or a step number.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompareFrame {
    /// The condition the branch decodes, verified against the compare's writes.
    pub condition: ConditionCode,
    /// Every flag the branch reads, in the condition's canonical order.
    pub flags_read: Vec<FlagId>,
    /// Every flag the compare writes, with its modelled effect.
    pub flag_writes: Vec<(FlagId, FlagEffect)>,
    /// The decoded operands of the compare, unmodified.
    pub operands: Vec<String>,
}

impl CompareFrame {
    /// The general-register tokens among the decoded operands, lower-cased.
    /// Both bare Intel spellings and `%`-prefixed AT&T spellings decode through
    /// the shared register table; immediates and memory operands are omitted.
    /// Nothing is assumed about which operand is the destination.
    pub fn operand_registers(&self) -> Vec<String> {
        self.operands
            .iter()
            .filter_map(|operand| {
                let token = operand.trim();
                let token = token
                    .strip_prefix('%')
                    .unwrap_or(token)
                    .to_ascii_lowercase();
                is_general_register(&token).then_some(token)
            })
            .collect()
    }
}

/// Decode the compare/branch pair into the frame facts a generated tactic
/// consumes: which flags the branch reads, which flags the compare writes, and
/// the decoded operands.  This is [`decode_branch`] plus the model's write set,
/// so it refuses exactly what the obligation refuses.
pub fn compare_frame(compare: &Step, branch: &Step) -> Result<CompareFrame, BranchRefusal> {
    let subject = decode_branch(compare, branch)?;
    let model = x86_flag_model(&compare.mnemonic, &compare.operands).map_err(|error| {
        BranchRefusal::UnknownFlagModel {
            mnemonic: error_display(error),
        }
    })?;
    Ok(CompareFrame {
        condition: subject.condition,
        flags_read: subject.condition.reads().to_vec(),
        flag_writes: model.writes().collect(),
        operands: compare.operands.clone(),
    })
}

/// The target instruction index of a decoded branch, resolved from the branch's
/// own decoded condition and the step stream — not from a caller-supplied
/// architecture name.
///
/// The x86 decoder trims the leading `ENDBR64` from every address, while objdump
/// leaves the branch operand at its pre-trim value.  The condition table decides
/// which reading to try first: a branch whose mnemonic decodes as an x86
/// condition is from a trimmed stream, so the operand needs `X86_TRIM_BYTES`
/// removed; anything else (an ARM `b.cond`) is addressed as printed.  The other
/// reading is still tried as a fallback, so a stream that never needed the trim
/// resolves too.  No routine, register, step count or architecture literal is
/// involved.
pub fn decoded_branch_target(steps: &[Step], branch: usize) -> Option<usize> {
    let step = steps.get(branch)?;
    let operand = step.operands.last()?;
    let head = operand.split_whitespace().next()?.trim();
    let body = head.strip_prefix("0x").unwrap_or(head);
    let raw = i64::from_str_radix(body, 16).ok()?;
    let trimmed = ConditionCode::from_mnemonic(&step.mnemonic).is_some();
    let candidates = if trimmed {
        [raw - X86_TRIM_BYTES, raw]
    } else {
        [raw, raw - X86_TRIM_BYTES]
    };
    candidates
        .iter()
        .find_map(|address| steps.iter().position(|s| s.address == *address))
}

fn error_display(error: super::flags::FlagModelRefusal) -> String {
    use super::flags::FlagModelRefusal::*;
    match error {
        Unsupported { mnemonic } => mnemonic,
    }
}

/// The flags a compare fixes when its two operands are the same.
///
/// `cmp a,a`, `sub a,a` and `xor a,a` all produce zero, so the status flags are
/// determined regardless of `a`: `ZF = 1` and `CF = SF = OF = 0` (and `PF = 1`).
/// This is the check that refuses `cmp rax, rax; jne` at the Rust level.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct FixedFlags {
    cf: bool,
    of: bool,
    sf: bool,
    zf: bool,
    pf: bool,
}

/// The flags a compare fixes by construction, or `None` when the operands can
/// differ.  Memory operands are skipped rather than assumed, so the check only
/// fires on the syntactic self-compare it can read.
fn fixed_compare_flags(compare: &Step) -> Option<FixedFlags> {
    let lower = compare.mnemonic.trim().to_ascii_lowercase();
    let zero_forming = |stem: &str| matches!(stem, "cmp" | "sub" | "xor");
    let recognized = zero_forming(&lower)
        || ["b", "w", "l", "q"]
            .iter()
            .filter_map(|suffix| lower.strip_suffix(suffix))
            .any(zero_forming);
    if !recognized {
        return None;
    }
    if compare.operands.len() != 2 {
        return None;
    }
    let (left, right) = (&compare.operands[0], &compare.operands[1]);
    if left != right || left.contains('[') || left.contains(']') {
        return None;
    }
    Some(FixedFlags {
        cf: false,
        of: false,
        sf: false,
        zf: true,
        pf: true,
    })
}

/// The truth of `condition` under flags the compare fixes.
fn condition_truth(condition: ConditionCode, flags: FixedFlags) -> bool {
    let FixedFlags { cf, of, sf, zf, pf } = flags;
    match condition {
        ConditionCode::Below => cf,
        ConditionCode::AboveOrEqual => !cf,
        ConditionCode::BelowOrEqual => cf || zf,
        ConditionCode::Above => !cf && !zf,
        ConditionCode::Zero => zf,
        ConditionCode::NotZero => !zf,
        ConditionCode::Sign => sf,
        ConditionCode::NotSign => !sf,
        ConditionCode::Overflow => of,
        ConditionCode::NotOverflow => !of,
        ConditionCode::Parity => pf,
        ConditionCode::NotParity => !pf,
        ConditionCode::Less => sf != of,
        ConditionCode::GreaterOrEqual => sf == of,
        ConditionCode::LessOrEqual => zf || (sf != of),
        ConditionCode::Greater => !zf && (sf == of),
    }
}

/// Check a candidate and bind a [`CheckedBranch`].
///
/// The constructor checks, in order:
///
/// 1. the decoded pair through the authoritative flag model ([`decode_branch`]);
/// 2. that the compare does not make the proposed edge unreachable — a
///    self-compare fixes the flags, and an edge that contradicts them is
///    refused (this is where `cmp rax, rax; jne` taken is refused);
/// 3. that the evidence names a theorem, is about the candidate's exact numeric
///    predicate, and carries the matching statement digest;
/// 4. that every flag the branch reads is attributed to the compare as its
///    producer.
///
/// It then binds the executable, both instruction addresses, the flag
/// definitions, the pre-branch state, the proved predicate and edge, and the
/// checked theorem.  The result cannot be produced from a candidate alone.
pub fn check_branch(
    compare: &Step,
    branch: &Step,
    site: &BranchSite<'_>,
    candidate: &BranchCandidate,
    evidence: &BranchEvidence,
) -> Result<CheckedBranch, BranchRefusal> {
    let subject = decode_branch(compare, branch)?;

    // The decoded compare fixes its flags; the proposed edge must agree.
    if let Some(fixed) = fixed_compare_flags(compare) {
        let taken_truth = condition_truth(subject.condition, fixed);
        if taken_truth != candidate.edge.taken() {
            return Err(BranchRefusal::UnreachableEdge {
                branch: subject.branch_mnemonic.clone(),
                compare: subject.compare_mnemonic.clone(),
                operands: subject.compare_operands.clone(),
                edge: candidate.edge,
                taken_truth,
            });
        }
    }

    // The evidence must name a theorem and bind the proposed predicate.
    if evidence.theorem.trim().is_empty() {
        return Err(BranchRefusal::EmptyTheoremName);
    }
    if evidence.statement.trim().is_empty() {
        return Err(BranchRefusal::EmptyEvidenceStatement {
            theorem: evidence.theorem.clone(),
        });
    }
    if evidence.statement != candidate.numeric {
        return Err(BranchRefusal::EvidenceNotAboutPredicate {
            theorem: evidence.theorem.clone(),
            expected: candidate.numeric.clone(),
            found: evidence.statement.clone(),
        });
    }
    let computed = sha256::hex(evidence.statement.as_bytes());
    if computed != evidence.statement_digest {
        return Err(BranchRefusal::EvidenceDigestMismatch {
            theorem: evidence.theorem.clone(),
            supplied: evidence.statement_digest.clone(),
            computed,
        });
    }

    // Attribute every read flag to the compare that wrote it.
    let model = x86_flag_model(&compare.mnemonic, &compare.operands).map_err(|error| {
        BranchRefusal::UnknownFlagModel {
            mnemonic: error_display(error),
        }
    })?;
    let flag_definitions = subject
        .condition
        .reads()
        .iter()
        .map(|flag| FlagDefinition {
            flag: *flag,
            effect: model.effect(*flag),
            producer_index: compare.index,
            producer_address: compare.address,
        })
        .collect();

    Ok(CheckedBranch {
        executable: site.executable.to_string(),
        compare_index: compare.index,
        compare_address: compare.address,
        branch_index: branch.index,
        branch_address: branch.address,
        flag_definitions,
        state: site.state.to_string(),
        flag_predicate: subject.condition.render(site.state),
        predicate: candidate.numeric.clone(),
        premise: candidate.premise.clone(),
        edge: candidate.edge,
        theorem: evidence.theorem.clone(),
        statement_digest: evidence.statement_digest.clone(),
        _seal: sealed::Sealed,
    })
}

/// Resolve a branch.
///
/// With a candidate and its checked evidence the obligation continues on the
/// checked edge and [`BranchResolution::assumption`] gives the flag fact to
/// assume; without a candidate it splits into the two typed paths.  A candidate
/// without evidence, or evidence that does not bind the proposed predicate, is
/// refused.
pub fn resolve_branch(
    compare: &Step,
    branch: &Step,
    site: &BranchSite<'_>,
    candidate: Option<&BranchCandidate>,
    evidence: Option<&BranchEvidence>,
) -> Result<BranchResolution, BranchRefusal> {
    match candidate {
        Some(candidate) => {
            let evidence = evidence.ok_or(BranchRefusal::MissingEvidence {
                edge: candidate.edge,
            })?;
            Ok(BranchResolution::Resolved(check_branch(
                compare, branch, site, candidate, evidence,
            )?))
        }
        None => {
            let subject = decode_branch(compare, branch)?;
            let taken = subject.condition.render(site.state);
            let not_taken = subject.condition.negate().render(site.state);
            Ok(BranchResolution::Split {
                subject,
                taken,
                not_taken,
            })
        }
    }
}

/// An architecture-neutral relation a conditional branch decides.
///
/// This is the relation the branch's flags denote once the producing compare is
/// read back: `cmp a,b; jbe` decides unsigned below-or-equal, `test a,a; jne`
/// decides inequality.  Only the six relation forms are represented; a signed,
/// parity or overflow condition has no relation here and is refused by the
/// constructor rather than guessed.  The decoded condition supplies the
/// correspondence certificate ([`BranchPredicate::x86_flag_condition`] /
/// [`BranchPredicate::arm_flag_condition`]), so the relation is keyed to the
/// instruction, not to a routine.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BranchPredicate {
    UnsignedLess,
    UnsignedLessEqual,
    UnsignedGreater,
    UnsignedGreaterEqual,
    Equal,
    NotEqual,
}

impl BranchPredicate {
    /// The relation an x86 condition code decides, when it is one of the six
    /// forms.  Signed, parity and overflow conditions yield `None`.
    pub fn from_condition(condition: ConditionCode) -> Option<BranchPredicate> {
        Some(match condition {
            ConditionCode::Below => BranchPredicate::UnsignedLess,
            ConditionCode::BelowOrEqual => BranchPredicate::UnsignedLessEqual,
            ConditionCode::Above => BranchPredicate::UnsignedGreater,
            ConditionCode::AboveOrEqual => BranchPredicate::UnsignedGreaterEqual,
            ConditionCode::Zero => BranchPredicate::Equal,
            ConditionCode::NotZero => BranchPredicate::NotEqual,
            _ => return None,
        })
    }

    /// The x86 condition code for this relation.
    pub fn x86_condition(self) -> ConditionCode {
        match self {
            BranchPredicate::UnsignedLess => ConditionCode::Below,
            BranchPredicate::UnsignedLessEqual => ConditionCode::BelowOrEqual,
            BranchPredicate::UnsignedGreater => ConditionCode::Above,
            BranchPredicate::UnsignedGreaterEqual => ConditionCode::AboveOrEqual,
            BranchPredicate::Equal => ConditionCode::Zero,
            BranchPredicate::NotEqual => ConditionCode::NotZero,
        }
    }

    /// The complementary relation (the other edge of the branch).
    pub fn negate(self) -> BranchPredicate {
        match self {
            BranchPredicate::UnsignedLess => BranchPredicate::UnsignedGreaterEqual,
            BranchPredicate::UnsignedLessEqual => BranchPredicate::UnsignedGreater,
            BranchPredicate::UnsignedGreater => BranchPredicate::UnsignedLessEqual,
            BranchPredicate::UnsignedGreaterEqual => BranchPredicate::UnsignedLess,
            BranchPredicate::Equal => BranchPredicate::NotEqual,
            BranchPredicate::NotEqual => BranchPredicate::Equal,
        }
    }

    /// The relation an AArch64 `b.cond` / `csel` condition decides, when it is
    /// one of the six forms.  The unsigned forms are `lo`,`ls`,`hi`,`hs`.
    pub fn from_arm_mnemonic(mnemonic: &str) -> Option<BranchPredicate> {
        let m = mnemonic.trim().to_ascii_lowercase();
        let stem = m.strip_prefix("b.").unwrap_or(&m);
        Some(match stem {
            "lo" | "cc" => BranchPredicate::UnsignedLess,
            "ls" => BranchPredicate::UnsignedLessEqual,
            "hi" => BranchPredicate::UnsignedGreater,
            "hs" | "cs" => BranchPredicate::UnsignedGreaterEqual,
            "eq" => BranchPredicate::Equal,
            "ne" => BranchPredicate::NotEqual,
            _ => return None,
        })
    }

    /// The x86 flag condition that certifies this relation, rendered over the
    /// caller's state.  Taken straight from the authoritative condition table.
    pub fn x86_flag_condition(self, state: &str) -> String {
        self.x86_condition().render(state)
    }

    /// The AArch64 flag condition that certifies the same relation.  x86's
    /// `CF \/ ZF` (`jbe`) and ARM's `~C \/ Z` (`b.ls`) are the same relation;
    /// only the vocabulary differs.
    pub fn arm_flag_condition(self, state: &str) -> String {
        let c = format!("read C {state}");
        let z = format!("read Z {state}");
        match self {
            BranchPredicate::UnsignedLess => format!("~{c}"),
            BranchPredicate::UnsignedLessEqual => format!("(~{c} \\/ {z})"),
            BranchPredicate::UnsignedGreater => format!("({c} /\\ ~{z})"),
            BranchPredicate::UnsignedGreaterEqual => c,
            BranchPredicate::Equal => z,
            BranchPredicate::NotEqual => format!("~{z}"),
        }
    }
}

/// The instruction that produces the flags a branch reads: its decoded index,
/// address, mnemonic, operands and modelled flag writes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FlagProducer {
    pub index: usize,
    pub address: i64,
    pub mnemonic: String,
    pub operands: Vec<String>,
    pub writes: Vec<(FlagId, FlagEffect)>,
}

/// The general decoded fact set for one conditional branch.
///
/// This is what the emitter consumes: the condition the branch tests, the
/// operands its producing compare reads, the flag writes that reach the branch
/// (one [`FlagDefinition`] per read flag, naming the producer), and the relation
/// the condition decides.  Nothing here names a routine, a register list, a task
/// id or a step count; a branch whose producing pair is not understood is a
/// named [`BranchRefusal`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BranchFact {
    /// The branch's decoded 1-based step index and address.
    pub branch_index: usize,
    pub branch_address: i64,
    pub branch_mnemonic: String,
    /// The condition the branch decodes.
    pub condition: ConditionCode,
    /// The architecture-neutral relation, when the condition is one of the six
    /// forms.
    pub predicate: Option<BranchPredicate>,
    /// Every flag the branch reads, in canonical order.
    pub flags_read: Vec<FlagId>,
    /// The instruction that wrote those flags.
    pub producer: FlagProducer,
    /// The reaching flag writes, one per read flag, attributed to the producer.
    pub reaching: Vec<FlagDefinition>,
}

impl BranchFact {
    /// The flags the branch reads and their producing instruction, as one fact.
    pub fn flag_condition(&self, state: &str) -> String {
        self.condition.render(state)
    }
}

/// One branch examined by [`derive_branch_facts`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BranchFactOutcome {
    /// The branch's position in the decoded slice (0-based).
    pub position: usize,
    /// The decoded fact, or the named refusal.
    pub fact: Result<BranchFact, BranchRefusal>,
}

/// Derive the fact set of one conditional branch by scanning backward to the
/// nearest instruction that writes the flags it reads.
///
/// The scan is the general counterpart of [`decode_branch`], which requires the
/// caller to name the compare.  It refuses by name when the nearest flag-writing
/// instruction does not produce every flag the branch reads, leaves one
/// architecturally undefined, or when no preceding instruction writes them.  An
/// instruction whose effects are not modelled is refused rather than skipped:
/// it could write the flags, so the reaching set cannot be trusted.
pub fn derive_branch_fact(steps: &[Step], branch: usize) -> Result<BranchFact, BranchRefusal> {
    let step = steps.get(branch).ok_or(BranchRefusal::NotConditional {
        mnemonic: String::new(),
    })?;
    let condition = ConditionCode::from_mnemonic(&step.mnemonic).ok_or_else(|| {
        BranchRefusal::NotConditional {
            mnemonic: step.mnemonic.clone(),
        }
    })?;
    let reads = condition.reads();
    for index in (0..branch).rev() {
        let producer = &steps[index];
        let model = x86_flag_model(&producer.mnemonic, &producer.operands).map_err(|error| {
            BranchRefusal::UnknownFlagModel {
                mnemonic: error_display(error),
            }
        })?;
        if !model.writes_any() {
            continue;
        }
        let writes: Vec<(FlagId, FlagEffect)> = model.writes().collect();
        // Only instructions that write one of the flags the branch reads can be
        // its producer; anything else is passed over, not attributed.
        if !reads
            .iter()
            .any(|flag| writes.iter().any(|(written, _)| written == flag))
        {
            continue;
        }
        let missing: Vec<FlagId> = reads
            .iter()
            .copied()
            .filter(|flag| !writes.iter().any(|(written, _)| written == flag))
            .collect();
        if !missing.is_empty() {
            return Err(BranchRefusal::FlagsNotProduced {
                branch: step.mnemonic.clone(),
                reads: missing,
                compare_writes: writes.iter().map(|(flag, _)| *flag).collect(),
            });
        }
        let undefined: Vec<FlagId> = reads
            .iter()
            .copied()
            .filter(|flag| {
                writes
                    .iter()
                    .any(|(written, effect)| written == flag && *effect == FlagEffect::Undefined)
            })
            .collect();
        if !undefined.is_empty() {
            return Err(BranchRefusal::UndefinedComparison {
                branch: step.mnemonic.clone(),
                flags: undefined,
            });
        }
        let reaching = reads
            .iter()
            .map(|flag| FlagDefinition {
                flag: *flag,
                effect: model.effect(*flag),
                producer_index: producer.index,
                producer_address: producer.address,
            })
            .collect();
        return Ok(BranchFact {
            branch_index: step.index,
            branch_address: step.address,
            branch_mnemonic: step.mnemonic.clone(),
            condition,
            predicate: BranchPredicate::from_condition(condition),
            flags_read: reads.to_vec(),
            producer: FlagProducer {
                index: producer.index,
                address: producer.address,
                mnemonic: producer.mnemonic.clone(),
                operands: producer.operands.clone(),
                writes,
            },
            reaching,
        });
    }
    Err(BranchRefusal::NoReachingProducer {
        branch: step.mnemonic.clone(),
        reads: reads.to_vec(),
    })
}

/// Derive a fact set for every x86 conditional branch in the decoded stream.
///
/// A non-conditional step (an unconditional branch, a move, a call) is not a
/// subject and is skipped.  A conditional branch whose pair is not understood is
/// returned as `Err` with the named refusal, never silently dropped, so the
/// caller can report it.
pub fn derive_branch_facts(steps: &[Step]) -> Vec<BranchFactOutcome> {
    steps
        .iter()
        .enumerate()
        .filter(|(_, step)| ConditionCode::from_mnemonic(&step.mnemonic).is_some())
        .map(|(position, _)| BranchFactOutcome {
            position,
            fact: derive_branch_fact(steps, position),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn step(mnemonic: &str, operands: &[&str]) -> Step {
        step_at(0, 0, mnemonic, operands)
    }

    fn step_at(index: usize, address: i64, mnemonic: &str, operands: &[&str]) -> Step {
        Step {
            index,
            mnemonic: mnemonic.to_string(),
            operands: operands.iter().map(|s| s.to_string()).collect(),
            raw: String::new(),
            address,
        }
    }

    fn sub_jbe() -> (Step, Step) {
        (
            step_at(6, 0x3e, "sub", &["rbx", "rax"]),
            step_at(11, 0x41, "jbe", &["0x6b"]),
        )
    }

    fn site() -> BranchSite<'static> {
        BranchSite {
            executable: "bignum_madd",
            state: "s11",
        }
    }

    fn evidence(numeric: &str) -> BranchEvidence {
        BranchEvidence::new("INNER_JBE_WORD", numeric)
    }

    #[test]
    fn taken_edge_continues_on_the_predicate() {
        let (compare, branch) = sub_jbe();
        let candidate = BranchCandidate {
            edge: BranchEdge::Taken,
            numeric: "val a <= val b".into(),
            premise: "extent = 0".into(),
        };
        let resolution = resolve_branch(
            &compare,
            &branch,
            &site(),
            Some(&candidate),
            Some(&evidence("val a <= val b")),
        )
        .expect("resolved");
        assert_eq!(
            resolution.assumption().as_deref(),
            Some("(read CF s11 \\/ read ZF s11)")
        );
        assert!(matches!(
            resolution,
            BranchResolution::Resolved(ref checked) if checked.edge == BranchEdge::Taken
        ));
    }

    #[test]
    fn not_taken_edge_continues_on_the_complement() {
        let (compare, branch) = sub_jbe();
        let candidate = BranchCandidate {
            edge: BranchEdge::NotTaken,
            numeric: "val a > val b".into(),
            premise: "~(extent = 0)".into(),
        };
        let resolution = resolve_branch(
            &compare,
            &branch,
            &site(),
            Some(&candidate),
            Some(&evidence("val a > val b")),
        )
        .expect("resolved");
        assert_eq!(
            resolution.assumption().as_deref(),
            Some("~(read CF s11 \\/ read ZF s11)")
        );
    }

    #[test]
    fn a_checked_branch_binds_the_five_items() {
        let (compare, branch) = sub_jbe();
        let candidate = BranchCandidate {
            edge: BranchEdge::NotTaken,
            numeric: "val a > val b".into(),
            premise: "~(extent = 0)".into(),
        };
        let checked = check_branch(
            &compare,
            &branch,
            &site(),
            &candidate,
            &evidence("val a > val b"),
        )
        .expect("checked");
        // 1. executable and both addresses.
        assert_eq!(checked.executable, "bignum_madd");
        assert_eq!(checked.compare_index, 6);
        assert_eq!(checked.compare_address, 0x3e);
        assert_eq!(checked.branch_index, 11);
        assert_eq!(checked.branch_address, 0x41);
        // 2. the producer of each read flag.
        assert_eq!(
            checked.flag_definitions,
            vec![
                FlagDefinition {
                    flag: FlagId::Cf,
                    effect: FlagEffect::Written,
                    producer_index: 6,
                    producer_address: 0x3e,
                },
                FlagDefinition {
                    flag: FlagId::Zf,
                    effect: FlagEffect::Written,
                    producer_index: 6,
                    producer_address: 0x3e,
                },
            ]
        );
        // 3. the pre-branch state.
        assert_eq!(checked.state, "s11");
        // 4. the proved predicate and the edge.
        assert_eq!(checked.predicate, "val a > val b");
        assert_eq!(checked.edge, BranchEdge::NotTaken);
        // 5. the checked theorem and its statement digest.
        assert_eq!(checked.theorem, "INNER_JBE_WORD");
        assert_eq!(checked.statement_digest, sha256::hex(b"val a > val b"));
    }

    #[test]
    fn no_candidate_splits_into_two_paths() {
        let (compare, branch) = sub_jbe();
        let resolution = resolve_branch(&compare, &branch, &site(), None, None).expect("split");
        match resolution {
            BranchResolution::Split {
                taken, not_taken, ..
            } => {
                assert_eq!(taken, "(read CF s11 \\/ read ZF s11)");
                assert_eq!(not_taken, "(~read CF s11 /\\ ~read ZF s11)");
            }
            other => panic!("expected a split, got {other:?}"),
        }
    }

    #[test]
    fn a_self_compare_cannot_take_the_inequality_edge() {
        // `cmp rax, rax` produces zero, so ZF is set and `jne` (ZF = 0) cannot be
        // taken.  The Rust resolver refuses the taken candidate by name.
        let compare = step_at(2, 0x10, "cmp", &["rax", "rax"]);
        let branch = step_at(3, 0x13, "jne", &["0x6b"]);
        let candidate = BranchCandidate {
            edge: BranchEdge::Taken,
            numeric: "val rax <> val rax".into(),
            premise: "true".into(),
        };
        let result = resolve_branch(
            &compare,
            &branch,
            &site(),
            Some(&candidate),
            Some(&evidence("val rax <> val rax")),
        );
        match result {
            Err(BranchRefusal::UnreachableEdge {
                branch: ref b,
                compare: ref c,
                edge,
                taken_truth,
                ..
            }) => {
                assert_eq!(b, "jne");
                assert_eq!(c, "cmp");
                assert_eq!(edge, BranchEdge::Taken);
                assert!(!taken_truth);
            }
            other => panic!("expected an unreachable-edge refusal, got {other:?}"),
        }
    }

    #[test]
    fn a_self_compare_may_fall_through_the_inequality_edge() {
        // The complement (`jne` not taken after `cmp rax, rax`) is reachable.
        let compare = step_at(2, 0x10, "cmp", &["rax", "rax"]);
        let branch = step_at(3, 0x13, "jne", &["0x6b"]);
        let candidate = BranchCandidate {
            edge: BranchEdge::NotTaken,
            numeric: "val rax = val rax".into(),
            premise: "true".into(),
        };
        assert!(check_branch(
            &compare,
            &branch,
            &site(),
            &candidate,
            &evidence("val rax = val rax"),
        )
        .is_ok());
    }

    #[test]
    fn a_candidate_without_evidence_is_refused() {
        let (compare, branch) = sub_jbe();
        let candidate = BranchCandidate {
            edge: BranchEdge::Taken,
            numeric: "val a <= val b".into(),
            premise: "extent = 0".into(),
        };
        assert_eq!(
            resolve_branch(&compare, &branch, &site(), Some(&candidate), None),
            Err(BranchRefusal::MissingEvidence {
                edge: BranchEdge::Taken
            })
        );
    }

    #[test]
    fn evidence_about_another_predicate_is_refused() {
        let (compare, branch) = sub_jbe();
        let candidate = BranchCandidate {
            edge: BranchEdge::Taken,
            numeric: "val a <= val b".into(),
            premise: "extent = 0".into(),
        };
        assert!(matches!(
            resolve_branch(
                &compare,
                &branch,
                &site(),
                Some(&candidate),
                Some(&evidence("val a < val b")),
            ),
            Err(BranchRefusal::EvidenceNotAboutPredicate { .. })
        ));
    }

    #[test]
    fn a_tampered_statement_digest_is_refused() {
        let (compare, branch) = sub_jbe();
        let candidate = BranchCandidate {
            edge: BranchEdge::Taken,
            numeric: "val a <= val b".into(),
            premise: "extent = 0".into(),
        };
        let mut tampered = evidence("val a <= val b");
        tampered.statement_digest = "0".repeat(64);
        assert!(matches!(
            resolve_branch(
                &compare,
                &branch,
                &site(),
                Some(&candidate),
                Some(&tampered),
            ),
            Err(BranchRefusal::EvidenceDigestMismatch { .. })
        ));
    }

    #[test]
    fn a_compare_that_does_not_write_the_read_flag_is_refused() {
        // `inc` writes ZF but deliberately leaves CF alone, so `jb` cannot be
        // attributed to it.
        let (compare, branch) = (step("inc", &["rbx"]), step("jb", &["0x6b"]));
        assert_eq!(
            decode_branch(&compare, &branch),
            Err(BranchRefusal::FlagsNotProduced {
                branch: "jb".into(),
                reads: vec![FlagId::Cf],
                compare_writes: vec![FlagId::Of, FlagId::Sf, FlagId::Zf, FlagId::Af, FlagId::Pf],
            })
        );
    }

    #[test]
    fn an_undefined_comparison_is_refused() {
        // `mul` defines CF/OF but leaves ZF undefined; `jbe` reads ZF.
        let (compare, branch) = (step("mul", &["rcx"]), step("jbe", &["0x6b"]));
        assert_eq!(
            decode_branch(&compare, &branch),
            Err(BranchRefusal::UndefinedComparison {
                branch: "jbe".into(),
                flags: vec![FlagId::Zf],
            })
        );
    }

    #[test]
    fn non_compare_and_non_conditional_forms_are_refused() {
        let (mov, jbe) = (step("mov", &["rbx", "rax"]), step("jbe", &["0x6b"]));
        assert_eq!(
            decode_branch(&mov, &jbe),
            Err(BranchRefusal::NotACompare {
                mnemonic: "mov".into()
            })
        );
        let (sub, jmp) = (step("sub", &["rbx", "rax"]), step("jmp", &["0x6b"]));
        assert_eq!(
            decode_branch(&sub, &jmp),
            Err(BranchRefusal::NotConditional {
                mnemonic: "jmp".into()
            })
        );
    }

    #[test]
    fn width_suffixed_mnemonics_resolve() {
        let (compare, branch) = (step("subq", &["rbx", "rax"]), step("jbe", &["0x6b"]));
        assert!(decode_branch(&compare, &branch).is_ok());
    }

    /// T11.66.3e: the target resolver reads the branch's own decoded condition,
    /// never a caller-supplied architecture name.  An x86 stream is trimmed by
    /// `ENDBR64` while the operand is not; an ARM stream is addressed as printed.
    #[test]
    fn the_branch_target_resolves_without_an_architecture_name() {
        let steps = vec![
            step_at(1, 0x3e, "sub", &["rbx", "rax"]),
            step_at(2, 0x41, "jbe", &["0x67 <innerend>"]),
            step_at(3, 0x63, "add", &["r13", "qword ptr [rsi]"]),
            step_at(4, 0x7c, "cmp", &["r10", "rdi"]),
        ];
        assert_eq!(decoded_branch_target(&steps, 1), Some(2));

        let arm = vec![
            step_at(1, 0x10, "b.ls", &["0x50 <inner>"]),
            step_at(2, 0x50, "ldr", &["x0", "[x1]"]),
        ];
        assert_eq!(decoded_branch_target(&arm, 0), Some(1));
    }

    /// T11.66.3e: the decoded compare frame carries exactly the branch's read
    /// flags, the compare's writes and its operand registers — the facts a frame
    /// generator renders, general over any flag-writing compare.
    #[test]
    fn the_compare_frame_exposes_the_flag_and_operand_facts() {
        let (sub, jbe) = sub_jbe();
        let frame = compare_frame(&sub, &jbe).expect("the sub/jbe pair decodes");
        assert_eq!(frame.condition, ConditionCode::BelowOrEqual);
        assert_eq!(frame.flags_read, vec![FlagId::Cf, FlagId::Zf]);
        assert_eq!(frame.operand_registers(), vec!["rbx", "rax"]);
        assert!(frame
            .flag_writes
            .iter()
            .any(|(flag, _)| *flag == FlagId::Cf));
        assert!(frame
            .flag_writes
            .iter()
            .any(|(flag, _)| *flag == FlagId::Zf));
    }

    #[test]
    fn the_compare_frame_refuses_a_non_conditional_branch() {
        let (sub, jmp) = (step("sub", &["rbx", "rax"]), step("jmp", &["0x6b"]));
        assert!(compare_frame(&sub, &jmp).is_err());
    }

    /// T11.71.1: the general fact set for a decoded `sub; jbe` pair — the
    /// condition, the operands the compare reads, and the reaching flag writes
    /// with their producer.  Nothing is keyed to a routine or a step number.
    #[test]
    fn a_sub_jbe_pair_yields_the_general_branch_fact() {
        let (compare, branch) = sub_jbe();
        let fact = derive_branch_fact(&[compare, branch], 1).expect("the pair decodes");
        assert_eq!(fact.condition, ConditionCode::BelowOrEqual);
        assert_eq!(fact.predicate, Some(BranchPredicate::UnsignedLessEqual));
        assert_eq!(fact.flags_read, vec![FlagId::Cf, FlagId::Zf]);
        assert_eq!(fact.producer.mnemonic, "sub");
        assert_eq!(fact.producer.operands, vec!["rbx", "rax"]);
        assert_eq!(fact.producer.index, 6);
        assert_eq!(fact.producer.address, 0x3e);
        assert_eq!(
            fact.reaching,
            vec![
                FlagDefinition {
                    flag: FlagId::Cf,
                    effect: FlagEffect::Written,
                    producer_index: 6,
                    producer_address: 0x3e,
                },
                FlagDefinition {
                    flag: FlagId::Zf,
                    effect: FlagEffect::Written,
                    producer_index: 6,
                    producer_address: 0x3e,
                },
            ]
        );
    }

    /// T11.71.1: `test a,a; jne` is the same schema — a different mnemonic, a
    /// different single flag, the same relation kind.
    #[test]
    fn a_test_jne_pair_yields_a_relation_fact() {
        let steps = [
            step_at(4, 0x20, "test", &["rax", "rax"]),
            step_at(5, 0x23, "jne", &["0x6b"]),
        ];
        let fact = derive_branch_fact(&steps, 1).expect("the test/jne pair decodes");
        assert_eq!(fact.condition, ConditionCode::NotZero);
        assert_eq!(fact.predicate, Some(BranchPredicate::NotEqual));
        assert_eq!(fact.flags_read, vec![FlagId::Zf]);
        assert_eq!(fact.producer.mnemonic, "test");
        assert_eq!(fact.producer.operands, vec!["rax", "rax"]);
    }

    /// The scan finds the compare even when flag-neutral instructions sit
    /// between it and the branch, and it never attributes a flag to them.
    #[test]
    fn the_scan_skips_flag_neutral_instructions() {
        let steps = [
            step_at(3, 0x10, "cmp", &["rbx", "rax"]),
            step_at(4, 0x13, "mov", &["rcx", "rdx"]),
            step_at(5, 0x16, "lea", &["rsi", "[rsi+0x8]"]),
            step_at(6, 0x19, "jbe", &["0x6b"]),
        ];
        let fact = derive_branch_fact(&steps, 3).expect("the compare reaches the branch");
        assert_eq!(fact.producer.index, 3);
        assert_eq!(fact.producer.mnemonic, "cmp");
    }

    /// The scan refuses a pair whose nearest flag writer does not produce every
    /// flag the branch reads: `inc` writes ZF but deliberately leaves CF alone.
    #[test]
    fn a_branch_after_inc_is_refused_by_name() {
        let steps = [
            step_at(1, 0x10, "inc", &["rbx"]),
            step_at(2, 0x13, "jbe", &["0x6b"]),
        ];
        assert_eq!(
            derive_branch_fact(&steps, 1),
            Err(BranchRefusal::FlagsNotProduced {
                branch: "jbe".into(),
                reads: vec![FlagId::Cf],
                compare_writes: vec![FlagId::Of, FlagId::Sf, FlagId::Zf, FlagId::Af, FlagId::Pf],
            })
        );
    }

    /// A conditional branch with no preceding flag writer is refused by name.
    #[test]
    fn a_branch_with_no_producer_is_refused_by_name() {
        let steps = [
            step_at(1, 0x10, "mov", &["rbx", "rax"]),
            step_at(2, 0x13, "jne", &["0x6b"]),
        ];
        assert_eq!(
            derive_branch_fact(&steps, 1),
            Err(BranchRefusal::NoReachingProducer {
                branch: "jne".into(),
                reads: vec![FlagId::Zf],
            })
        );
    }

    /// An unmodelled instruction between the branch and any writer is refused:
    /// it could write the flags, so the reaching set cannot be trusted.
    #[test]
    fn an_unmodelled_instruction_before_the_branch_is_refused_by_name() {
        let steps = [
            step_at(1, 0x10, "cmp", &["rbx", "rax"]),
            step_at(2, 0x13, "vzeroupper", &[]),
            step_at(3, 0x16, "jbe", &["0x6b"]),
        ];
        assert!(matches!(
            derive_branch_fact(&steps, 2),
            Err(BranchRefusal::UnknownFlagModel { .. })
        ));
    }

    /// Every conditional branch in the decoded stream gets an outcome; the
    /// unconditional `jmp` and the flag-neutral instructions are not subjects.
    #[test]
    fn the_stream_yields_one_outcome_per_conditional_branch() {
        let steps = [
            step_at(1, 0x10, "cmp", &["rbx", "rax"]),
            step_at(2, 0x13, "jbe", &["0x6b"]),
            step_at(3, 0x16, "mov", &["rcx", "rdx"]),
            step_at(4, 0x19, "jmp", &["0x30"]),
            step_at(5, 0x1c, "test", &["rcx", "rcx"]),
            step_at(6, 0x1f, "jne", &["0x10"]),
        ];
        let outcomes = derive_branch_facts(&steps);
        assert_eq!(outcomes.len(), 2);
        assert_eq!(outcomes[0].position, 1);
        assert_eq!(outcomes[1].position, 5);
        assert!(outcomes.iter().all(|outcome| outcome.fact.is_ok()));
    }

    /// T11.71.2: the x86 `CF \/ ZF` (`jbe`) and ARM `~C \/ Z` (`b.ls`) are the
    /// same relation; only the decoded vocabulary differs.
    #[test]
    fn the_x86_and_arm_certificates_name_the_same_relation() {
        let x86 = BranchPredicate::from_condition(ConditionCode::BelowOrEqual).unwrap();
        let arm = BranchPredicate::from_arm_mnemonic("b.ls").unwrap();
        assert_eq!(x86, arm);
        assert_eq!(x86, BranchPredicate::UnsignedLessEqual);
        assert_eq!(x86.x86_flag_condition("s"), "(read CF s \\/ read ZF s)");
        assert_eq!(arm.arm_flag_condition("s"), "(~read C s \\/ read Z s)");
        assert_eq!(
            BranchPredicate::from_arm_mnemonic("b.hi"),
            Some(BranchPredicate::UnsignedGreater)
        );
        assert_eq!(
            BranchPredicate::from_arm_mnemonic("b.eq"),
            Some(BranchPredicate::Equal)
        );
    }
}

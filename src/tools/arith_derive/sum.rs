//! Certified loop domains, symbolic summation, and telescoping bindings.

use std::collections::{BTreeMap, BTreeSet};

use sha2::{Digest, Sha256};

use crate::tools::cfg;
use crate::tools::derive::Step;
use crate::tools::emit::shape::instruction_effect::{
    describe_paths, reaching_flag_definition, reaching_flag_definition_in_cfg, ReachingDefinition,
};
use crate::tools::proof_ir::ProofObligation;
use crate::tools::verdict::CheckedVerdict;

use super::check::CertificateEquation;
use super::expr::{
    split_version, Base, BasePoly, IndexVar, IndexedExpr, LinearEquation, Quantity, RegionWrites,
    ValueTerm, LIMB_BITS,
};
use super::lift::{CheckedTheoremId, Discharge, ObligationId, ProgramPointId, StateVersionId};

// ---------------------------------------------------------------------------
// Symbolic summation over a decoded loop bound (T11.21.7)
// ---------------------------------------------------------------------------
//
// The composition layer derives the *per-iteration* recurrence of a decoded
// loop body.  A loop is not one iteration: the recurrence has to be summed over
// the loop's own bound before it can be composed with the enclosing loop.  This
// layer provides that step for the accumulator-window shape the bignum inner
// loop uses:
//
//     after = before + contribution                 (one iteration)
//     after_N = before_0 + Σ_{k<N} contribution_k   (summed)
//
// The telescope is exact.  The interior accumulator state -- the value after
// iteration `k` and before iteration `k + 1` -- cancels in `Z[B]`, so summing
// two consecutive instances leaves only the entry and exit boundaries and the
// accumulated contributions.  The bound `N` is taken from the decoded loop
// counter and its CFG cycle region, never from a literal constant.
//
// Scope.  This sums the *register-level* recurrence: the per-iteration relation
// names the accumulator window by its SSA versions and the contribution as one
// atom, and the sum is `Σ contribution`.  The schoolbook positional reading
// `P_{i,k} = Σ_{j<k} B^{i+j} a_i b_j` and the composition of that sum with the
// outer loop are *not* claimed here; `PartialSum::outer` is left `None` unless
// a caller has established the per-pass positional advance, and the outer
// composition is the next obstruction (reported, not fabricated).

/// Whether a decoded counter advances up or down each pass.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BoundDirection {
    Up,
    Down,
}

impl BoundDirection {
    pub fn token(self) -> &'static str {
        match self {
            BoundDirection::Up => "up",
            BoundDirection::Down => "down",
        }
    }
}

/// A loop bound recovered from the decoded loop counter and the CFG cycle that
/// contains its induction update (T11.21.7).  The extent is a symbolic variable
/// such as `N`, never a literal: the counter's termination test supplies the
/// bound.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LoopBound {
    /// The decoded counter register in HOL spelling (`X10`, `X13`, ...).
    pub counter: String,
    /// The direction the counter advances each pass.
    pub direction: BoundDirection,
    /// The symbolic extent `N` such that the loop body runs for `k < N`.
    pub extent: String,
    /// The number of CFG basic blocks on the loop's cycle (the decoded region).
    pub region_blocks: usize,
    /// Byte offset of the decoded induction update.
    pub update_offset: i64,
}

/// The identity of the program an obligation is stated about (T11.25.4).
///
/// A loop *shape* -- base width, counter, direction, extent and block count --
/// is shared by many binaries.  The semantic context therefore also binds the
/// binary/object digest, the verification region (span and entry), the entry
/// assumptions, the ISA model and version, the dependency identities, and the
/// state mapping (the role of each register, flag and memory region).  Two
/// programs that differ in any of these have different contexts, so evidence
/// for one cannot discharge an obligation of the other.
///
/// The fields are data, not prose: `canonical()` is the deterministic
/// serialization the [`SemanticContextId`] hashes.  Set-like fields are sorted
/// so insertion order cannot change the context.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ProgramIdentity {
    /// SHA-256 of the binary or object being verified, lowercase hex.
    pub binary_digest: String,
    /// Start byte offset of the verification region.
    pub region_start: u64,
    /// Exclusive end byte offset of the verification region.
    pub region_end: u64,
    /// Entry byte offset of the verification region.
    pub region_entry: u64,
    /// The entry assumptions (preconditions) the proof is allowed to assume.
    pub entry_assumptions: Vec<String>,
    /// The ISA model id the machine semantics were decoded under.
    pub isa_model: String,
    /// The ISA model version.
    pub isa_version: String,
    /// The dependency identities (lemma/decode ids and their digests).
    pub dependencies: Vec<String>,
    /// The register/flag/memory role map: `(role, symbol)` pairs.
    pub state_mapping: Vec<(String, String)>,
}

impl ProgramIdentity {
    /// An identity with no program bound yet.  This is the conservative
    /// placeholder used when the caller has not supplied a binary; it is
    /// explicitly named, never silently treated as a real program.
    pub fn unknown() -> ProgramIdentity {
        ProgramIdentity {
            binary_digest: "unknown".to_string(),
            ..ProgramIdentity::default()
        }
    }

    /// The identity of `binary_digest` with no other binding recorded.
    pub fn of_binary(binary_digest: impl Into<String>) -> ProgramIdentity {
        ProgramIdentity {
            binary_digest: binary_digest.into(),
            ..ProgramIdentity::default()
        }
    }

    /// The deterministic serialization that identifies the program.
    pub fn canonical(&self) -> String {
        let mut assumptions = self.entry_assumptions.clone();
        assumptions.sort();
        let mut dependencies = self.dependencies.clone();
        dependencies.sort();
        let mut mapping = self.state_mapping.clone();
        mapping.sort();
        let state = mapping
            .iter()
            .map(|(role, symbol)| format!("{role}:{symbol}"))
            .collect::<Vec<_>>()
            .join("|");
        format!(
            "binary={};region={}..{}@{};assumptions={};isa={}/{};deps={};state={}",
            self.binary_digest,
            self.region_start,
            self.region_end,
            self.region_entry,
            assumptions.join("|"),
            self.isa_model,
            self.isa_version,
            dependencies.join("|"),
            state
        )
    }
}

/// Why a decoded loop bound cannot be recovered.  The refusals are typed, not a
/// generic "no bound": an unbounded or non-monotone counter is refused rather
/// than silently treated as a constant.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BoundRefusal {
    /// The decoded slice has no loop: no backward branch lies on a cycle.
    NoLoop { counter: String },
    /// The counter is advanced by a non-unit or non-constant step, so it is not
    /// a monotone induction variable of unit stride.
    NonMonotone { counter: String, detail: String },
    /// The counter is never advanced in the decoded slice.
    CounterNotAdvanced { counter: String },
    /// The loop has no conditional exit that tests a bound (T11.22.6).
    NoConditionalExit { counter: String, detail: String },
    /// The counter is advanced in both directions (T11.22.6).
    OpposingUpdates {
        counter: String,
        up: usize,
        down: usize,
    },
    /// The conditional exit tests an unrelated register (T11.22.6).
    ExitPredicateUnrelatedToCounter { counter: String, tested: String },
    /// The loop can terminate only by wraparound (T11.22.6).
    PossibleWraparound { counter: String, detail: String },
}

impl From<LoopDomainRefusal> for BoundRefusal {
    fn from(refusal: LoopDomainRefusal) -> BoundRefusal {
        match refusal {
            LoopDomainRefusal::NoLoop { counter } => BoundRefusal::NoLoop { counter },
            LoopDomainRefusal::CounterNotAdvanced { counter } => {
                BoundRefusal::CounterNotAdvanced { counter }
            }
            LoopDomainRefusal::NonMonotone { counter, detail } => {
                BoundRefusal::NonMonotone { counter, detail }
            }
            LoopDomainRefusal::NoConditionalExit { counter, detail } => {
                BoundRefusal::NoConditionalExit { counter, detail }
            }
            LoopDomainRefusal::OpposingUpdates { counter, up, down } => {
                BoundRefusal::OpposingUpdates { counter, up, down }
            }
            LoopDomainRefusal::ExitPredicateUnrelatedToCounter { counter, tested } => {
                BoundRefusal::ExitPredicateUnrelatedToCounter { counter, tested }
            }
            LoopDomainRefusal::PossibleWraparound { counter, detail } => {
                BoundRefusal::PossibleWraparound { counter, detail }
            }
        }
    }
}

impl std::fmt::Display for BoundRefusal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            BoundRefusal::NoLoop { counter } => write!(
                f,
                "the decoded slice has no loop containing the update of counter {counter}, so it has no symbolic bound"
            ),
            BoundRefusal::NonMonotone { counter, detail } => write!(
                f,
                "the counter {counter} is not a monotone unit-stride induction variable: {detail}"
            ),
            BoundRefusal::CounterNotAdvanced { counter } => write!(
                f,
                "the counter {counter} is never advanced in the decoded slice"
            ),
            BoundRefusal::NoConditionalExit { counter, detail } => write!(
                f,
                "the loop on {counter} has no conditional exit that tests a bound: {detail}"
            ),
            BoundRefusal::OpposingUpdates { counter, up, down } => write!(
                f,
                "the counter {counter} is advanced in both directions ({up} upward update(s), {down} downward update(s))"
            ),
            BoundRefusal::ExitPredicateUnrelatedToCounter { counter, tested } => write!(
                f,
                "the exit predicate tests {tested}, not the counter {counter} (or a copy of it)"
            ),
            BoundRefusal::PossibleWraparound { counter, detail } => write!(
                f,
                "the loop on {counter} may terminate by wraparound rather than at its bound: {detail}"
            ),
        }
    }
}

/// Strip an optional immediate prefix and parse a small integer.
pub(crate) fn parse_immediate(op: &str) -> Option<i64> {
    let text = op.trim();
    let text = text
        .strip_prefix('#')
        .or_else(|| text.strip_prefix('$'))
        .unwrap_or(text);
    match text.strip_prefix("0x").or_else(|| text.strip_prefix("0X")) {
        Some(hex) => i64::from_str_radix(hex, 16).ok(),
        None => text.parse::<i64>().ok(),
    }
}

/// Recognise a counter update: `add/sub r,r,#imm`, `adds/subs r,r,#imm`, or the
/// x86 `inc`/`dec`/`add r,#imm`/`sub r,#imm`.  The third field is `true` when the
/// step is a unit stride, so the caller can distinguish a monotone induction
/// variable from an arbitrary arithmetic update of the same register.
pub(crate) fn classify_counter_update(
    step: &Step,
    arch: &str,
) -> Option<(String, BoundDirection, bool)> {
    if arch == "x86" {
        match step.mnemonic.as_str() {
            "dec" => {
                return step
                    .operands
                    .first()
                    .map(|reg| (reg.to_ascii_uppercase(), BoundDirection::Down, true))
            }
            "inc" => {
                return step
                    .operands
                    .first()
                    .map(|reg| (reg.to_ascii_uppercase(), BoundDirection::Up, true))
            }
            "add" | "addq" | "sub" | "subq" => {
                if step.operands.len() != 2 {
                    return None;
                }
                let immediate = parse_immediate(&step.operands[1])?;
                let direction = if step.mnemonic.starts_with("sub") {
                    BoundDirection::Down
                } else {
                    BoundDirection::Up
                };
                return Some((
                    step.operands[0].to_ascii_uppercase(),
                    direction,
                    immediate == 1,
                ));
            }
            _ => return None,
        }
    }
    let down = matches!(step.mnemonic.as_str(), "sub" | "subs");
    let up = matches!(step.mnemonic.as_str(), "add" | "adds");
    if !down && !up {
        return None;
    }
    if step.operands.len() != 3 || step.operands[0] != step.operands[1] {
        return None;
    }
    let immediate = parse_immediate(&step.operands[2])?;
    let direction = if down {
        BoundDirection::Down
    } else {
        BoundDirection::Up
    };
    Some((
        step.operands[0].to_ascii_uppercase(),
        direction,
        immediate == 1,
    ))
}

impl LoopBound {
    /// Recover the bound of the loop whose cycle contains the induction update of
    /// `counter`.  The region comes from [`crate::tools::cfg`]: the number of
    /// basic blocks on the loop's cycle.  A slice with no loop, or a counter that
    /// is not advanced monotonically by one per pass, is refused rather than
    /// assigned a constant.
    ///
    /// The bound is no longer established here: the loop domain is certified by
    /// [`LoopDomainCertificate::from_decoded`], which requires a conditional exit
    /// that tests the counter, a transition on every path and the absence of a
    /// provable wraparound.  The caller's `extent` is only the *name* of the
    /// symbolic bound used by the renderers; it cannot make a non-terminating
    /// loop terminate, because a loop the certificate refuses is refused here.
    pub fn from_decoded(
        steps: &[Step],
        arch: &str,
        counter: &str,
        extent: impl Into<String>,
    ) -> Result<LoopBound, BoundRefusal> {
        let certificate = LoopDomainCertificate::from_decoded(steps, arch, counter)?;
        Ok(certificate.bound_with(extent))
    }

    /// Recover the bound of the loop whose **header** is at `region_head`.
    ///
    /// A register may be reused as the induction variable of several loops in one
    /// decoded slice (the Montgomery inner loop shares its counter register with
    /// the preamble and corrective loops).  [`LoopBound::from_decoded`] refuses
    /// that ambiguity; this variant selects the loop from the decoded region's
    /// header address, which the plan already contains, and then requires exactly
    /// one unit update **inside that region**.  The selection is structural: no
    /// register name, routine name or task id is consulted.
    pub fn from_decoded_in_region(
        steps: &[Step],
        arch: &str,
        counter: &str,
        region_head: i64,
        extent: impl Into<String>,
    ) -> Result<LoopBound, BoundRefusal> {
        let certificate =
            LoopDomainCertificate::from_decoded_in_region(steps, arch, counter, region_head)?;
        Ok(certificate.bound_with(extent))
    }
}

// ---------------------------------------------------------------------------
// A certified loop domain (T11.22.6)
// ---------------------------------------------------------------------------
//
// `LoopBound` used to take the iteration count from its caller and check only
// that a unit update lay on a CFG cycle.  That accepts `sub x10,x10,#1; b loop`
// (a unit update on a cycle with no termination) and two opposing unit updates
// (the first is kept).  The certificate below establishes the domain from the
// decoded region instead:
//
//   1. the counter's initial value at region entry (a constant from the
//      preamble, or the symbolic entry value `N`);
//   2. the transition on every path (exactly one monotone unit update that
//      dominates the latch, else refuse);
//   3. the exit predicate tests the counter (or a copy of it) against a bound;
//   4. no wraparound (direction against the exit relation and the concrete
//      initial/bound when both are known);
//   5. termination: the iteration count is the distance from the initial value
//      to the exit value, symbolic only when the relation is recorded.
//
// The five conditions are recorded as pending kernel obligations in the same
// `SummationObligation` vocabulary the summation certificate derives.  No
// discharge is minted: only a kernel-checked verdict could clear one, and none
// is available here.

/// The value of the loop counter at region entry.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CounterInitial {
    /// The preamble establishes a constant entry value.
    Concrete(i64),
    /// The entry value is a free parameter of the decoded region.
    Symbolic(String),
}

impl CounterInitial {
    /// The canonical token used in the termination relation and the context.
    pub fn token(&self) -> String {
        match self {
            CounterInitial::Concrete(value) => value.to_string(),
            CounterInitial::Symbolic(name) => name.clone(),
        }
    }
}

/// The value the exit predicate tests the counter against.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ExitBound {
    /// Exit when the counter reaches zero (`cbnz`/`b.ne` on the update flags).
    Zero,
    /// Exit when the counter reaches an immediate.
    Immediate(i64),
    /// Exit when the counter reaches the value in another register.
    Register(String),
}

impl ExitBound {
    /// The canonical token used in the termination relation and the context.
    pub fn token(&self) -> String {
        match self {
            ExitBound::Zero => "0".to_string(),
            ExitBound::Immediate(value) => value.to_string(),
            ExitBound::Register(name) => name.clone(),
        }
    }
}

/// The relation the latch's conditional branch expresses, read as "continue
/// while ..." (the branch returns to the header and the fallthrough is the
/// exit).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ExitTest {
    /// Continue while the counter is nonzero (exit at zero).
    NonZero,
    /// Continue while the tested value is below the bound.
    Below,
    /// Continue while the tested value is at most the bound.
    AtMost,
    /// Continue while the tested value is above the bound.
    Above,
    /// Continue while the tested value is at least the bound.
    AtLeast,
    /// Continue while the tested value differs from the bound.
    NotEqual,
}

impl ExitTest {
    fn token(self) -> &'static str {
        match self {
            ExitTest::NonZero => "nonzero",
            ExitTest::Below => "below",
            ExitTest::AtMost => "at_most",
            ExitTest::Above => "above",
            ExitTest::AtLeast => "at_least",
            ExitTest::NotEqual => "not_equal",
        }
    }
}

/// Why a loop domain cannot be certified.  The refusals are typed: a loop with
/// no conditional exit, opposing updates, an exit on an unrelated register, or
/// a provable wraparound is refused rather than assigned a bound.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LoopDomainRefusal {
    /// No loop region contains the counter's update.
    NoLoop { counter: String },
    /// The counter is never advanced in the decoded slice.
    CounterNotAdvanced { counter: String },
    /// The counter is advanced by a non-unit step or more than once per pass.
    NonMonotone { counter: String, detail: String },
    /// The latch has no conditional exit that tests a bound.
    NoConditionalExit { counter: String, detail: String },
    /// The counter is advanced in both directions.
    OpposingUpdates {
        counter: String,
        up: usize,
        down: usize,
    },
    /// The conditional exit tests a register that is neither the counter nor a
    /// copy of it.
    ExitPredicateUnrelatedToCounter { counter: String, tested: String },
    /// The direction, initial value and bound admit a wraparound.
    PossibleWraparound { counter: String, detail: String },
}

impl std::fmt::Display for LoopDomainRefusal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            LoopDomainRefusal::NoLoop { counter } => write!(
                f,
                "no decoded loop region contains the update of counter {counter}"
            ),
            LoopDomainRefusal::CounterNotAdvanced { counter } => write!(
                f,
                "the counter {counter} is never advanced in the decoded slice"
            ),
            LoopDomainRefusal::NonMonotone { counter, detail } => write!(
                f,
                "the counter {counter} is not a single monotone unit-stride induction variable: {detail}"
            ),
            LoopDomainRefusal::NoConditionalExit { counter, detail } => write!(
                f,
                "the loop on {counter} has no conditional exit that tests a bound: {detail}"
            ),
            LoopDomainRefusal::OpposingUpdates { counter, up, down } => write!(
                f,
                "the counter {counter} is advanced in both directions ({up} upward update(s), {down} downward update(s))"
            ),
            LoopDomainRefusal::ExitPredicateUnrelatedToCounter { counter, tested } => write!(
                f,
                "the exit predicate tests {tested}, not the counter {counter} (or a copy of it)"
            ),
            LoopDomainRefusal::PossibleWraparound { counter, detail } => write!(
                f,
                "the loop on {counter} may terminate by wraparound rather than at its bound: {detail}"
            ),
        }
    }
}

/// A loop domain established from the decoded CFG region and the decoded steps
/// (T11.22.6).
///
/// This is the certified replacement for a caller-supplied extent.  It records
/// the counter's initial value, the direction and transition, the exit predicate
/// and bound, the iteration relation, and the CFG region.  The five termination
/// conditions are derived as [`SummationObligation`]s and remain pending: this
/// type mints no [`DischargedObligation`], so `is_fully_checked` is false until a
/// kernel verdict discharges each one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LoopDomainCertificate {
    /// The decoded counter register, in the casing the caller supplied.
    pub counter: String,
    /// The direction the counter moves each pass.
    pub direction: BoundDirection,
    /// The counter's value at region entry (a preamble constant or symbolic).
    pub initial: CounterInitial,
    /// The value the exit predicate tests the counter against.
    pub exit: ExitBound,
    /// The exit relation, read as "continue while ..." (the branch returns to
    /// the header and the fallthrough exits).
    pub exit_relation: String,
    /// The register the exit predicate actually tests (the counter or a copy).
    pub test_register: String,
    /// The derived iteration relation: the distance from `initial` to `exit`.
    /// Symbolic (`N`) only when the relation is recorded, never a caller value.
    pub iterations: String,
    /// The number of CFG basic blocks on the loop's cycle.
    pub region_blocks: usize,
    /// Byte offset of the decoded induction update.
    pub update_offset: i64,
    /// Byte offset of the conditional exit test.
    pub exit_offset: i64,
    /// The counter word width (64 for `x`/`r` registers, 32 for `w`/`e`).
    pub width: u32,
    /// The five termination conditions, recorded as pending obligations.  This
    /// is a producer record; the required set is recomputed from the fields.
    pub pending: Vec<SummationObligation>,
    /// Evidence that could clear a pending obligation.  Empty: no condition is
    /// discharged here, and only a kernel-checked witness could clear one.
    pub witnesses: Vec<DischargedObligation>,
}

impl LoopDomainCertificate {
    /// Establish the loop domain of `counter` from the decoded steps and the
    /// CFG region.  The extent is derived from the exit relation, never supplied.
    pub fn from_decoded(
        steps: &[Step],
        arch: &str,
        counter: &str,
    ) -> Result<LoopDomainCertificate, LoopDomainRefusal> {
        Self::from_decoded_with_region(steps, arch, counter, None)
    }

    /// Establish the domain of the loop whose header is at `region_head`.
    ///
    /// A register may be the induction variable of several loops in one decoded
    /// slice (the Montgomery inner loop shares its counter with the preamble and
    /// corrective loops).  Selecting the decoded region's header is structural and
    /// disambiguates them without consulting a register name, routine name or task
    /// id; the update scan is then restricted to that region's body.
    pub fn from_decoded_in_region(
        steps: &[Step],
        arch: &str,
        counter: &str,
        region_head: i64,
    ) -> Result<LoopDomainCertificate, LoopDomainRefusal> {
        Self::from_decoded_with_region(steps, arch, counter, Some(region_head))
    }

    fn from_decoded_with_region(
        steps: &[Step],
        arch: &str,
        counter: &str,
        region_head: Option<i64>,
    ) -> Result<LoopDomainCertificate, LoopDomainRefusal> {
        let counter_text = counter.to_string();
        let graph = cfg::build(steps, arch);

        // When a region is named, select it by its decoded header address before
        // scanning updates.  This is what makes a counter reused by several loops
        // unambiguous: only the selected region's updates count.
        let selected = match region_head {
            Some(head) => {
                let Some(loop_) = graph
                    .loops
                    .iter()
                    .find(|loop_| steps[graph.blocks[loop_.header].start].address == head)
                else {
                    return Err(LoopDomainRefusal::NoLoop {
                        counter: counter_text,
                    });
                };
                Some(loop_)
            }
            None => None,
        };

        // (2) The counter transition: exactly one monotone unit update.
        let mut updates: Vec<(usize, BoundDirection)> = Vec::new();
        for (index, step) in steps.iter().enumerate() {
            if let Some((register, direction, unit)) = classify_counter_update(step, arch) {
                if !register.eq_ignore_ascii_case(counter) {
                    continue;
                }
                if let Some(loop_) = selected {
                    let block = graph.block_of_step(index);
                    if !loop_.body.contains(&block) {
                        continue;
                    }
                }
                if !unit {
                    return Err(LoopDomainRefusal::NonMonotone {
                        counter: counter_text,
                        detail: "the counter is advanced by a non-unit or non-constant step"
                            .to_string(),
                    });
                }
                updates.push((index, direction));
            }
        }
        if updates.is_empty() {
            return Err(LoopDomainRefusal::CounterNotAdvanced {
                counter: counter_text,
            });
        }
        let up = updates
            .iter()
            .filter(|(_, direction)| *direction == BoundDirection::Up)
            .count();
        let down = updates.len() - up;
        if up > 0 && down > 0 {
            return Err(LoopDomainRefusal::OpposingUpdates {
                counter: counter_text,
                up,
                down,
            });
        }
        if updates.len() > 1 {
            return Err(LoopDomainRefusal::NonMonotone {
                counter: counter_text,
                detail: format!(
                    "the counter is updated {} times in the decoded region; one update per pass is required",
                    updates.len()
                ),
            });
        }
        let (update_step, direction) = updates[0];
        let update_block = graph.block_of_step(update_step);

        // The selected region, or the innermost CFG region that contains the
        // update when no region was named.
        let loop_ = match selected {
            Some(loop_) => loop_,
            None => {
                let Some(loop_) = graph
                    .loops
                    .iter()
                    .filter(|loop_| loop_.body.contains(&update_block))
                    .min_by_key(|loop_| loop_.body.len())
                else {
                    return Err(LoopDomainRefusal::NoLoop {
                        counter: counter_text,
                    });
                };
                loop_
            }
        };
        if loop_.latches.len() != 1 {
            return Err(LoopDomainRefusal::NonMonotone {
                counter: counter_text,
                detail: format!(
                    "the loop has {} latches; a single conditional exit is required",
                    loop_.latches.len()
                ),
            });
        }
        let latch = loop_.latches[0];
        // The update must be on every path from the header to the latch.
        if !graph.dominates_in(&loop_.body, loop_.header, update_block, latch) {
            return Err(LoopDomainRefusal::NonMonotone {
                counter: counter_text,
                detail: "the counter update is not on every path to the latch".to_string(),
            });
        }
        let latch_block = &graph.blocks[latch];
        let term = &steps[latch_block.end - 1];
        // The latch's conditional branch must return to the header, so the
        // fallthrough is the exit and the branch condition is "continue while".
        if !is_conditional_exit_branch(&term.mnemonic) {
            return Err(LoopDomainRefusal::NoConditionalExit {
                counter: counter_text,
                detail: format!(
                    "the latch terminator `{}` is not a conditional exit test",
                    term.mnemonic
                ),
            });
        }
        if !graph.edges.iter().any(|edge| {
            edge.from == latch && edge.to == loop_.header && edge.kind == cfg::EdgeKind::BackEdge
        }) {
            return Err(LoopDomainRefusal::NoConditionalExit {
                counter: counter_text,
                detail: "the latch branch does not return to the loop header".to_string(),
            });
        }

        // (3) The exit predicate tests the counter (or a copy) against a bound.
        let (test_register, exit, test) =
            exit_predicate(steps, &graph, loop_, latch, counter, arch)?;

        // (1) The counter's initial value at region entry.
        let header_address = steps[graph.blocks[loop_.header].start].address;
        let initial = initial_value(steps, arch, counter, header_address);

        // (4) No wraparound.
        if let Some(detail) = wraparound(direction, &initial, &exit, test) {
            return Err(LoopDomainRefusal::PossibleWraparound {
                counter: counter_text,
                detail,
            });
        }

        // (5) Termination: the distance from the initial value to the exit value.
        let iterations = iteration_extent(direction, &initial, &exit);
        let width = counter_width(arch, counter);
        let region_blocks = loop_.body.len();
        let update_offset = steps[update_step].address;
        let exit_offset = term.address;
        let pending =
            derived_bound_obligations(&counter_text, direction, region_blocks, width, &iterations);
        Ok(LoopDomainCertificate {
            counter: counter_text,
            direction,
            initial,
            exit,
            exit_relation: test.token().to_string(),
            test_register,
            iterations,
            region_blocks,
            update_offset,
            exit_offset,
            width,
            pending,
            witnesses: Vec::new(),
        })
    }

    /// The derived symbolic (or concrete) extent of the loop.
    pub fn extent(&self) -> &str {
        &self.iterations
    }

    /// The five conditions the rule requires, derived from the certificate's
    /// fields.  This is the same set [`SummationCertificate::required_obligations`]
    /// derives for the same loop shape.
    pub fn required_obligations(&self) -> Vec<SummationObligation> {
        derived_bound_obligations(
            &self.counter,
            self.direction,
            self.region_blocks,
            self.width,
            &self.iterations,
        )
    }

    /// The context the obligations are stated in.  A discharge must be checked
    /// in this context; it cannot move between loop domains.
    pub fn semantic_context(&self) -> SemanticContextId {
        SemanticContextId::of_loop_domain(self)
    }

    /// The required obligations with no matching discharge.  No discharge is
    /// minted here, so every required obligation is pending.
    pub fn pending_obligations(&self) -> Vec<SummationObligation> {
        let context = self.semantic_context();
        self.required_obligations()
            .into_iter()
            .filter(|obligation| {
                !self
                    .witnesses
                    .iter()
                    .any(|witness| witness.matches(obligation, &context))
            })
            .collect()
    }

    /// `true` only when every required obligation is discharged by matching
    /// kernel-checked evidence.  A freshly certified domain is never checked.
    pub fn is_fully_checked(&self) -> bool {
        self.pending_obligations().is_empty()
    }

    /// Present this certified domain as a [`LoopBound`], using `extent` only as
    /// the symbolic label the renderers print.  The relation itself is the
    /// certified `iterations`, not the label.
    pub fn bound_with(&self, extent: impl Into<String>) -> LoopBound {
        LoopBound {
            counter: self.counter.clone(),
            direction: self.direction,
            extent: extent.into(),
            region_blocks: self.region_blocks,
            update_offset: self.update_offset,
        }
    }

    /// Present this certified domain as a [`LoopBound`] whose extent is the
    /// derived iteration relation.
    pub fn derived_bound(&self) -> LoopBound {
        self.bound_with(self.iterations.clone())
    }
}

/// Whether `mnemonic` is a conditional branch with an exit value (ARM `b.<cond>`,
/// `cbz`/`cbnz`; x86 `j<cc>`).  Unconditional `b`/`jmp`, the `loop` macro and the
/// bit tests are excluded.
fn is_conditional_exit_branch(mnemonic: &str) -> bool {
    mnemonic.starts_with("b.")
        || matches!(mnemonic, "cbz" | "cbnz")
        || (mnemonic.starts_with('j') && mnemonic != "jmp")
}

/// Whether `mnemonic` is a magnitude compare (`cmp`/`cmpq`); bit tests and the
/// add-compare `cmn` are not bounds.
fn is_bound_compare(mnemonic: &str) -> bool {
    matches!(mnemonic, "cmp" | "cmpq")
}

/// The canonical register spelling: no `%` prefix, upper case.
fn register_upper(name: &str) -> String {
    name.trim().trim_start_matches('%').to_ascii_uppercase()
}

/// The exit relation a compare branch expresses, read as "continue while".
fn compare_condition(mnemonic: &str) -> Option<ExitTest> {
    let cond = if let Some(suffix) = mnemonic.strip_prefix("b.") {
        suffix
    } else if mnemonic.starts_with('j') && mnemonic.len() > 1 {
        &mnemonic[1..]
    } else {
        return None;
    };
    match cond {
        "ne" | "nz" => Some(ExitTest::NotEqual),
        "lo" | "cc" | "c" | "b" | "lt" | "nae" | "nge" => Some(ExitTest::Below),
        "ls" | "le" | "na" | "ng" => Some(ExitTest::AtMost),
        "hs" | "cs" | "ae" | "ge" | "nb" | "nc" | "nl" => Some(ExitTest::AtLeast),
        "hi" | "gt" | "nbe" | "nle" => Some(ExitTest::Above),
        _ => None,
    }
}

/// The exit relation a branch on the update's own flags expresses: only the
/// nonzero test (`b.ne`/`b.nz`) is a single bound (zero).
fn zero_condition(mnemonic: &str) -> Option<ExitTest> {
    let cond = if let Some(suffix) = mnemonic.strip_prefix("b.") {
        suffix
    } else if mnemonic.starts_with('j') && mnemonic.len() > 1 {
        &mnemonic[1..]
    } else {
        return None;
    };
    match cond {
        "ne" | "nz" => Some(ExitTest::NonZero),
        _ => None,
    }
}

/// Parse the bound operand of a compare: an immediate or a register.
fn parse_exit_bound(operand: &str) -> ExitBound {
    match parse_immediate(operand) {
        Some(value) => ExitBound::Immediate(value),
        None => ExitBound::Register(register_upper(operand)),
    }
}

/// Recognise `tested = counter - bound` (or `bound - counter`) in the latch's
/// preceding instruction.
///
/// This is the counted-loop form `sub <tested>,<counter>,<bound>; cbnz <tested>`:
/// the branch is taken while the difference is nonzero, i.e. until the counter
/// reaches the bound.  The equality is symmetric, so either operand order is
/// admitted.  The recognition is structural (mnemonic, destination and operands),
/// never keyed on a register name or a routine.
fn difference_exit_bound(step: &Step, tested: &str, counter: &str) -> Option<ExitBound> {
    if !matches!(step.mnemonic.as_str(), "sub" | "subs") || step.operands.len() != 3 {
        return None;
    }
    let destination = register_upper(&step.operands[0]);
    let tested_upper = register_upper(tested);
    let counter_upper = register_upper(counter);
    if destination != tested_upper {
        return None;
    }
    let left = register_upper(&step.operands[1]);
    let right = register_upper(&step.operands[2]);
    if left == counter_upper && right != tested_upper {
        return Some(parse_exit_bound(&step.operands[2]));
    }
    if right == counter_upper && left != tested_upper {
        return Some(parse_exit_bound(&step.operands[1]));
    }
    None
}

/// Whether `step` is the counter's own unit update, whose flags the latch branch
/// tests (the `subs x10,x10,#1; b.ne` shape).
fn is_zero_test_update(step: &Step, arch: &str, counter: &str) -> bool {
    classify_counter_update(step, arch)
        .map(|(register, _, unit)| unit && register.eq_ignore_ascii_case(counter))
        .unwrap_or(false)
}

/// Extract the tested register, exit bound and exit relation from the latch's
/// conditional branch.  The branch returns to the header, so its condition is
/// "continue while" and the fallthrough is the exit.
fn exit_predicate(
    steps: &[Step],
    graph: &cfg::Cfg,
    region: &cfg::Loop,
    latch: usize,
    counter: &str,
    arch: &str,
) -> Result<(String, ExitBound, ExitTest), LoopDomainRefusal> {
    let block = &graph.blocks[latch];
    let term_index = block.end - 1;
    let term = &steps[term_index];
    let counter_upper = register_upper(counter);

    // Registers that hold a copy of the counter inside the region.
    let mut copies: BTreeSet<String> = BTreeSet::new();
    let mut indices: Vec<usize> = Vec::new();
    for &body_block in &region.body {
        indices.extend(graph.blocks[body_block].start..graph.blocks[body_block].end);
    }
    indices.sort_unstable();
    for &index in &indices {
        let step = &steps[index];
        if step.mnemonic == "mov" && step.operands.len() >= 2 {
            let dest = register_upper(&step.operands[0]);
            let source = register_upper(&step.operands[1]);
            if source == counter_upper || copies.contains(&source) {
                copies.insert(dest);
            }
        }
    }
    let related = |register: &str| {
        let upper = register_upper(register);
        upper == counter_upper || copies.contains(&upper)
    };

    if matches!(term.mnemonic.as_str(), "cbz" | "cbnz") {
        let tested = term
            .operands
            .first()
            .ok_or_else(|| LoopDomainRefusal::NoConditionalExit {
                counter: counter.to_string(),
                detail: "the conditional branch names no tested register".to_string(),
            })?;
        if term.mnemonic == "cbz" {
            return Err(LoopDomainRefusal::NoConditionalExit {
                counter: counter.to_string(),
                detail: "a branch taken while the counter is zero has no single exit value"
                    .to_string(),
            });
        }
        if !related(tested) {
            // A difference test `sub <tested>,<counter>,<bound>; cbnz <tested>`
            // is a counted loop whose exit value is `<bound>`.  The counter is the
            // domain; the difference register is how the predicate reaches it.
            if term_index > block.start {
                let previous = &steps[term_index - 1];
                if let Some(bound) = difference_exit_bound(previous, tested, counter) {
                    return Ok((counter_upper.clone(), bound, ExitTest::NotEqual));
                }
            }
            return Err(LoopDomainRefusal::ExitPredicateUnrelatedToCounter {
                counter: counter.to_string(),
                tested: register_upper(tested),
            });
        }
        return Ok((register_upper(tested), ExitBound::Zero, ExitTest::NonZero));
    }

    // A magnitude test: the last flag-setting step before the branch names the
    // tested value and its bound.  A scheduler may move a flag-preserving
    // instruction (e.g. `mov`) between that step and the branch, and the block
    // containing the definition may not be the latch block, so the shared
    // instruction-effect model walks the CFG backwards over instructions known
    // not to write the flags.  The operands below are the tokens at the
    // comparison point, not at the branch: a flag-preserving instruction in the
    // gap may have redefined a register to a later SSA version.
    let mut found: Option<(String, ExitBound, ExitTest)> = None;
    if term_index > block.start {
        let definition = match reaching_flag_definition_in_cfg(steps, graph, term_index, arch) {
            ReachingDefinition::Unique(definition) => Some(definition),
            ReachingDefinition::PathDependent(paths) => {
                // Do not resolve a divergent definition by picking a path (or by
                // falling back to a linear scan).  Refuse with the named paths.
                return Err(LoopDomainRefusal::NoConditionalExit {
                    counter: counter.to_string(),
                    detail: format!(
                        "the flag definition on the exit path is path-dependent: {}",
                        describe_paths(&paths)
                    ),
                });
            }
            // The CFG flag model does not decode this branch condition (an ARM
            // `b.ne`, say).  Opt explicitly into the labelled non-CFG scan; the
            // `Unsupported` outcome makes that choice visible, it is not silent.
            ReachingDefinition::Unsupported => {
                reaching_flag_definition(steps, block.start, term_index, arch)
            }
            // A flag the branch reads has no reaching definition: the existing
            // "does not compare the counter" refusal below applies.
            ReachingDefinition::Undefined => None,
        };
        if let Some(definition) = definition {
            let previous = &steps[definition.index];
            if is_bound_compare(&definition.mnemonic) {
                let tested = definition.operands_at_comparison.first().ok_or_else(|| {
                    LoopDomainRefusal::NoConditionalExit {
                        counter: counter.to_string(),
                        detail: "the compare names no tested register".to_string(),
                    }
                })?;
                let Some(bound_operand) = definition.operands_at_comparison.get(1) else {
                    return Err(LoopDomainRefusal::NoConditionalExit {
                        counter: counter.to_string(),
                        detail: "the compare names no bound".to_string(),
                    });
                };
                let Some(test) = compare_condition(&term.mnemonic) else {
                    return Err(LoopDomainRefusal::NoConditionalExit {
                        counter: counter.to_string(),
                        detail: format!(
                            "the conditional `{}` is not a magnitude bound test",
                            term.mnemonic
                        ),
                    });
                };
                found = Some((
                    register_upper(tested),
                    parse_exit_bound(bound_operand),
                    test,
                ));
            } else if is_zero_test_update(previous, arch, counter) {
                let Some(test) = zero_condition(&term.mnemonic) else {
                    return Err(LoopDomainRefusal::NoConditionalExit {
                        counter: counter.to_string(),
                        detail: format!(
                            "the conditional `{}` does not test the updated counter against zero",
                            term.mnemonic
                        ),
                    });
                };
                found = Some((counter_upper.clone(), ExitBound::Zero, test));
            }
        }
    }
    let Some((tested, bound, test)) = found else {
        return Err(LoopDomainRefusal::NoConditionalExit {
            counter: counter.to_string(),
            detail: format!(
                "the conditional `{}` does not compare the counter against a bound",
                term.mnemonic
            ),
        });
    };
    if !related(&tested) {
        return Err(LoopDomainRefusal::ExitPredicateUnrelatedToCounter {
            counter: counter.to_string(),
            tested,
        });
    }
    if let ExitBound::Register(register) = &bound {
        if register.eq_ignore_ascii_case(&tested) {
            return Err(LoopDomainRefusal::NoConditionalExit {
                counter: counter.to_string(),
                detail: "the exit test compares the counter with itself".to_string(),
            });
        }
    }
    Ok((tested, bound, test))
}

/// The counter's value at region entry: the last constant assignment before the
/// header, or the symbolic entry value `N` when the preamble does not establish
/// one.  A preamble load or arithmetic is symbolic, never assumed.
fn initial_value(steps: &[Step], arch: &str, counter: &str, header_address: i64) -> CounterInitial {
    let mut value = CounterInitial::Symbolic("N".to_string());
    for step in steps.iter().filter(|step| step.address < header_address) {
        if let Some(next) = assignment_value(step, arch, counter) {
            value = next;
        }
    }
    value
}

/// A constant assignment to the counter, if `step` is one.
fn assignment_value(step: &Step, arch: &str, counter: &str) -> Option<CounterInitial> {
    let dest = step.operands.first()?;
    if !dest.eq_ignore_ascii_case(counter) {
        return None;
    }
    match step.mnemonic.as_str() {
        "mov" => {
            let source = step.operands.get(1)?;
            if source.trim().eq_ignore_ascii_case("xzr")
                || source.trim() == "0"
                || source.trim() == "0x0"
            {
                Some(CounterInitial::Concrete(0))
            } else if let Some(immediate) = parse_immediate(source) {
                Some(CounterInitial::Concrete(immediate))
            } else {
                Some(CounterInitial::Symbolic("N".to_string()))
            }
        }
        "add"
            if arch == "arm"
                && step.operands.len() == 3
                && step.operands[1].trim().eq_ignore_ascii_case("xzr") =>
        {
            Some(
                parse_immediate(&step.operands[2])
                    .map(CounterInitial::Concrete)
                    .unwrap_or(CounterInitial::Symbolic("N".to_string())),
            )
        }
        "xor"
            if arch == "x86"
                && step.operands.len() >= 2
                && step.operands[0].eq_ignore_ascii_case(&step.operands[1]) =>
        {
            Some(CounterInitial::Concrete(0))
        }
        "ldr" | "adr" => Some(CounterInitial::Symbolic("N".to_string())),
        _ => None,
    }
}

/// The iteration relation: the distance from the initial value to the exit
/// value.  Symbolic only when one endpoint is symbolic; the relation is always
/// recorded in the certificate.
fn iteration_extent(
    direction: BoundDirection,
    initial: &CounterInitial,
    exit: &ExitBound,
) -> String {
    let start = initial.token();
    match direction {
        BoundDirection::Down => match exit {
            ExitBound::Zero => start,
            bound => format!("({start} - {})", bound.token()),
        },
        BoundDirection::Up => match exit {
            ExitBound::Zero => start,
            bound => {
                let end = bound.token();
                if matches!(initial, CounterInitial::Concrete(0)) {
                    end
                } else {
                    format!("({end} - {start})")
                }
            }
        },
    }
}

/// A provable wraparound, from the direction against the exit relation and from
/// a known initial value against a known immediate bound.  A symbolic endpoint
/// is not refused here: the relation is recorded as an obligation instead.
fn wraparound(
    direction: BoundDirection,
    initial: &CounterInitial,
    exit: &ExitBound,
    test: ExitTest,
) -> Option<String> {
    match test {
        ExitTest::Below | ExitTest::AtMost if direction == BoundDirection::Down => {
            return Some(
                "the counter decreases while the test keeps it below the bound".to_string(),
            )
        }
        ExitTest::Above | ExitTest::AtLeast if direction == BoundDirection::Up => {
            return Some(
                "the counter increases while the test keeps it above the bound".to_string(),
            )
        }
        _ => {}
    }
    if direction == BoundDirection::Up && matches!(exit, ExitBound::Zero) {
        return Some("an increasing counter reaches zero only by wrapping".to_string());
    }
    match (direction, initial, exit) {
        (BoundDirection::Down, CounterInitial::Concrete(value), ExitBound::Zero) if *value < 0 => {
            Some("a negative initial counter decreases away from zero".to_string())
        }
        (BoundDirection::Down, CounterInitial::Concrete(value), ExitBound::Immediate(bound))
            if value < bound =>
        {
            Some(format!(
                "the counter starts at {value} below the exit bound {bound} and decreases"
            ))
        }
        (BoundDirection::Up, CounterInitial::Concrete(value), ExitBound::Immediate(bound))
            if value > bound =>
        {
            Some(format!(
                "the counter starts at {value} above the exit bound {bound} and increases"
            ))
        }
        _ => None,
    }
}

/// The decoded counter width: 32 for `w`/`e`-named registers, 64 otherwise.
fn counter_width(arch: &str, counter: &str) -> u32 {
    let lower = register_upper(counter).to_ascii_lowercase();
    if arch == "arm" {
        if lower.starts_with('w') {
            32
        } else {
            64
        }
    } else if lower.starts_with('e') || (lower.starts_with('r') && lower.ends_with('d')) {
        32
    } else {
        64
    }
}

/// The five obligations the loop-bound rule requires, derived from the loop's
/// shape.  Shared by [`LoopDomainCertificate`] and [`SummationCertificate`] so
/// the two cannot drift.
fn derived_bound_obligations(
    counter: &str,
    direction: BoundDirection,
    region_blocks: usize,
    width: u32,
    extent: &str,
) -> Vec<SummationObligation> {
    let counter = counter.to_string();
    vec![
        SummationObligation::BoundMonotone {
            counter: counter.clone(),
            direction,
        },
        SummationObligation::BoundBounded {
            counter: counter.clone(),
            region_blocks,
        },
        SummationObligation::CounterAdvanced {
            counter: counter.clone(),
        },
        SummationObligation::NoWraparound {
            counter: counter.clone(),
            width,
        },
        SummationObligation::TerminationAtBound {
            counter,
            extent: extent.to_string(),
        },
    ]
}

/// Why a symbolic summation cannot be formed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SummationRefusal {
    /// The relation has no accumulator front: no value with two consecutive
    /// versions of opposite coefficient.
    NoTelescopingFront,
    /// A quantity shared by consecutive iterations does not cancel.
    InteriorNotCancelled { quantity: Quantity },
    /// The relation has no contribution term to accumulate (everything either
    /// telescopes or is a boundary).
    NoContribution,
    /// The relation is not the accumulator-window shape this summation covers.
    ShapeNotCovered { detail: String },
    /// The certificate omits a required obligation: it is neither recorded as
    /// pending nor discharged by a witness.  The required set is derived from
    /// the rule and its inputs, so dropping the obligation from both recorded
    /// lists does not remove it (T11.24.2).
    MissingRequiredObligation { obligation: SummationObligation },
    /// The certificate records a pending obligation the summation rule does not
    /// require.
    UnexpectedObligation { obligation: SummationObligation },
    /// The certificate calls the sum natural although a contribution coefficient
    /// is structurally negative (T11.25.5).
    NaturalDomainWithSignedContribution { quantity: Option<Quantity> },
    /// A signed sum named the natural-number telescoping lemma (T11.25.5).
    NaturalLemmaForSignedSum { lemma: &'static str },
    /// The certificate's lemma id/digest is not the committed theorem for the
    /// rule and domain it runs (T11.25.5).
    LemmaMismatch {
        expected: &'static str,
        expected_digest: &'static str,
        found: &'static str,
        found_digest: &'static str,
    },
}

impl std::fmt::Display for SummationRefusal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            SummationRefusal::NoTelescopingFront => write!(
                f,
                "the relation has no accumulator front with two consecutive versions of opposite coefficient to sum"
            ),
            SummationRefusal::InteriorNotCancelled { quantity } => write!(
                f,
                "the interior accumulator state {} does not cancel, so the sum is not exact",
                quantity.render()
            ),
            SummationRefusal::NoContribution => write!(
                f,
                "the relation has no contribution term to accumulate over the bound"
            ),
            SummationRefusal::ShapeNotCovered { detail } => {
                write!(f, "the summation does not cover this shape: {detail}")
            }
            SummationRefusal::MissingRequiredObligation { obligation } => write!(
                f,
                "the certificate does not record the required obligation: {}",
                obligation.render()
            ),
            SummationRefusal::UnexpectedObligation { obligation } => write!(
                f,
                "the certificate records an obligation the rule does not require: {}",
                obligation.render()
            ),
            SummationRefusal::NaturalDomainWithSignedContribution { quantity } => {
                let which = quantity
                    .as_ref()
                    .map(|quantity| quantity.render())
                    .unwrap_or_else(|| "a contribution".to_string());
                write!(
                    f,
                    "the certificate calls the sum natural, but {which} has a negative coefficient; a signed sum must use the integer telescoping lemma"
                )
            }
            SummationRefusal::NaturalLemmaForSignedSum { lemma } => write!(
                f,
                "a signed sum cannot use the natural-number telescoping lemma `{lemma}`; it must use the integer-valued theorem"
            ),
            SummationRefusal::LemmaMismatch {
                expected,
                expected_digest,
                found,
                found_digest,
            } => write!(
                f,
                "the certificate names lemma `{found}` ({found_digest}), but the rule requires the committed `{expected}` ({expected_digest})"
            ),
        }
    }
}

/// A side condition the summed certificate carries.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SummationSideCondition {
    /// The positional base is `2^base_bits`.
    LimbBase { base_bits: u32 },
    /// The loop enters with its accumulator boundary present (the entry version
    /// of every front is retained in the result).
    InitialAccumulator,
    /// The counter advances monotonically by one per pass.
    BoundMonotone {
        counter: String,
        direction: BoundDirection,
    },
    /// The counter's control flow is a bounded cycle (the decoded CFG region).
    BoundBounded {
        counter: String,
        region_blocks: usize,
    },
}

/// A canonical typed formal statement of one obligation proposition
/// (T11.25.4).  The digest is the SHA-256 of [`Self::canonical_statement`],
/// never of [`Self::render`].
///
/// The serialization is a schema-versioned record whose fields are named and
/// whose set-like parts are canonically ordered.  The human sentence in
/// `render` is descriptive and is **not** hashed, so changing prose cannot
/// change a proposition identity and changing a typed field must.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FormalProposition {
    /// The counter advances monotonically by one per pass.
    BoundMonotone {
        counter: String,
        direction: BoundDirection,
    },
    /// The counter's control flow is a bounded cycle.
    BoundBounded {
        counter: String,
        region_blocks: usize,
    },
    /// The counter is advanced on every pass.
    CounterAdvanced { counter: String },
    /// The counter's arithmetic does not wrap within the word width.
    NoWraparound { counter: String, width: u32 },
    /// The loop terminates exactly at the decoded extent.
    TerminationAtBound { counter: String, extent: String },
    /// The accumulator `lhs` stays below `B^exponent` in the loop region.
    RangeWithin {
        lhs: BTreeMap<Quantity, BasePoly>,
        exponent: usize,
    },
    /// The preamble establishes the initial carry `c_0 = 0`.
    InitialCarryZero { boundary: String, state: String },
}

impl FormalProposition {
    /// The canonical, versioned serialization that is hashed.
    pub fn canonical_statement(&self) -> String {
        match self {
            FormalProposition::BoundMonotone { counter, direction } => format!(
                "ob.monotone.v1{{counter={counter},direction={}}}",
                direction.token()
            ),
            FormalProposition::BoundBounded {
                counter,
                region_blocks,
            } => format!("ob.bounded.v1{{counter={counter},blocks={region_blocks}}}"),
            FormalProposition::CounterAdvanced { counter } => {
                format!("ob.advanced.v1{{counter={counter}}}")
            }
            FormalProposition::NoWraparound { counter, width } => {
                format!("ob.no_wrap.v1{{counter={counter},width={width}}}")
            }
            FormalProposition::TerminationAtBound { counter, extent } => {
                format!("ob.terminates.v1{{counter={counter},extent={extent}}}")
            }
            FormalProposition::RangeWithin { lhs, exponent } => {
                let terms = lhs
                    .iter()
                    .map(|(quantity, coefficient)| {
                        let poly = match coefficient.coeffs() {
                            Ok(coeffs) => coeffs
                                .iter()
                                .map(ToString::to_string)
                                .collect::<Vec<_>>()
                                .join(","),
                            Err(_) => coefficient.render(Base::Symbol),
                        };
                        format!("[{}]({poly})", canonical_quantity(quantity))
                    })
                    .collect::<Vec<_>>()
                    .join(";");
                format!("ob.range.v1{{lhs={{{terms}}},exponent={exponent}}}")
            }
            FormalProposition::InitialCarryZero { boundary, state } => {
                format!("ob.init_zero.v1{{boundary={boundary},state={state}}}")
            }
        }
    }

    /// The digest of the canonical formal statement.
    pub fn proposition_digest(&self) -> PropositionDigest {
        PropositionDigest::of_statement(&self.canonical_statement())
    }

    /// The descriptive human rendering.  It is intentionally not part of the
    /// digest.
    pub fn render(&self) -> String {
        match self {
            FormalProposition::BoundMonotone { counter, direction } => format!(
                "the counter {counter} advances monotonically ({}) by one per pass",
                direction.token()
            ),
            FormalProposition::BoundBounded {
                counter,
                region_blocks,
            } => format!("the counter {counter}'s cycle is bounded ({region_blocks} CFG block(s))"),
            FormalProposition::CounterAdvanced { counter } => {
                format!("the counter {counter} is advanced by one every pass")
            }
            FormalProposition::NoWraparound { counter, width } => {
                format!("the counter {counter}'s arithmetic does not wrap in a {width}-bit word")
            }
            FormalProposition::TerminationAtBound { counter, extent } => {
                format!("the loop on {counter} terminates exactly after {extent} pass(es)")
            }
            FormalProposition::RangeWithin { lhs, exponent } => {
                let terms = lhs
                    .iter()
                    .map(|(quantity, coefficient)| {
                        let poly = match coefficient.coeffs() {
                            Ok(coeffs) => coeffs
                                .iter()
                                .map(ToString::to_string)
                                .collect::<Vec<_>>()
                                .join(","),
                            Err(_) => coefficient.render(Base::Symbol),
                        };
                        format!("{poly}*{}", canonical_quantity(quantity))
                    })
                    .collect::<Vec<_>>()
                    .join(" + ");
                format!("the range condition {terms} < B^{exponent} holds")
            }
            FormalProposition::InitialCarryZero { boundary, state } => {
                format!("at {boundary} in state {state} the initial carry is zero")
            }
        }
    }
}

/// A typed obligation that can be the proposition behind evidence.
///
/// The trait is the single bridge between an obligation's typed data and the
/// unified [`Evidence`] model: every obligation kind (initialisation, range,
/// loop bound, semantic lifting and induction) mints evidence through the same
/// proposition digest and semantic context.
pub trait PropositionSource {
    /// The canonical typed formal statement of this obligation.
    fn formal_proposition(&self) -> FormalProposition;

    /// The stable identity of the obligation.  It is derived from the typed
    /// statement, never named by a caller.
    fn obligation_id(&self) -> ObligationId {
        ObligationId(format!(
            "proposition:{}",
            self.formal_proposition().canonical_statement()
        ))
    }
}

/// The canonical serialization of a linear-system quantity.  It uses the
/// existing typed renderer, which is deterministic for a given typed value.
fn canonical_quantity(quantity: &Quantity) -> String {
    quantity.render()
}

/// The typed proposition of the preamble initialisation obligation
/// (`c_0 = 0`) (T11.25.3).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InitialisationObligation {
    /// The program point where the initial carry is established.
    pub boundary: ProgramPointId,
    /// The state version the establishment is stated at.
    pub state: StateVersionId,
}

impl InitialisationObligation {
    pub fn new(boundary: ProgramPointId, state: StateVersionId) -> InitialisationObligation {
        InitialisationObligation { boundary, state }
    }

    /// The canonical typed formal statement of the initialisation obligation.
    pub fn formal_proposition(&self) -> FormalProposition {
        FormalProposition::InitialCarryZero {
            boundary: self.boundary.as_str().to_string(),
            state: self.state.as_str().to_string(),
        }
    }

    /// The digest of the canonical formal statement.
    pub fn proposition_digest(&self) -> PropositionDigest {
        self.formal_proposition().proposition_digest()
    }
}

impl PropositionSource for InitialisationObligation {
    fn formal_proposition(&self) -> FormalProposition {
        InitialisationObligation::formal_proposition(self)
    }

    fn obligation_id(&self) -> ObligationId {
        ObligationId(ProofObligation::preamble_initialization_id().to_string())
    }
}

/// A summation side condition that structural replay cannot establish by
/// itself: that the counter advances monotonically by one, that its control
/// flow is a bounded cycle, that the counter is advanced, that its arithmetic
/// does not wrap, and that it terminates exactly at the bound (T11.22.8,
/// T11.24.2).
///
/// These are the obligations the summation *rule* requires.  They are derived
/// from the rule and its inputs by
/// [`SummationCertificate::required_obligations`], never selected by the
/// certificate: a producer records them as pending and may propose evidence,
/// but the checker recomputes the complete set and refuses an incomplete record.
/// Only an explicit [`DischargedObligation`] discharges one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SummationObligation {
    /// The counter advances monotonically by one per pass.
    BoundMonotone {
        counter: String,
        direction: BoundDirection,
    },
    /// The counter's control flow is a bounded cycle (the decoded CFG region).
    BoundBounded {
        counter: String,
        region_blocks: usize,
    },
    /// The counter is advanced at all on every pass (unit stride).
    CounterAdvanced { counter: String },
    /// The counter's arithmetic does not wrap within the window width.
    NoWraparound { counter: String, width: u32 },
    /// The loop terminates exactly at the decoded bound `extent`.
    TerminationAtBound { counter: String, extent: String },
}

impl SummationObligation {
    /// The pending obligation a side condition states, if it is structural.
    /// `LimbBase` and `InitialAccumulator` are replayed directly and are not
    /// pending.
    pub fn from_condition(condition: &SummationSideCondition) -> Option<SummationObligation> {
        match condition {
            SummationSideCondition::BoundMonotone { counter, direction } => {
                Some(SummationObligation::BoundMonotone {
                    counter: counter.clone(),
                    direction: *direction,
                })
            }
            SummationSideCondition::BoundBounded {
                counter,
                region_blocks,
            } => Some(SummationObligation::BoundBounded {
                counter: counter.clone(),
                region_blocks: *region_blocks,
            }),
            _ => None,
        }
    }

    /// The canonical formal statement of the obligation.  This is the
    /// proposition a kernel verdict must prove; its SHA-256 is the
    /// [`PropositionDigest`].  The descriptive sentence is [`Self::render`]
    /// and is not hashed.
    pub fn statement(&self) -> String {
        self.formal_proposition().canonical_statement()
    }

    /// The digest of the obligation's canonical formal statement.
    pub fn proposition_digest(&self) -> PropositionDigest {
        self.formal_proposition().proposition_digest()
    }

    /// The stable identity of the obligation.  It is derived from the typed
    /// obligation, not named by a caller, so two different obligations cannot
    /// share an id.
    pub fn obligation_id(&self) -> ObligationId {
        ObligationId(format!("summation:{}", self.statement()))
    }

    /// The descriptive human rendering, kept separate from the digest.
    pub fn render(&self) -> String {
        self.formal_proposition().render()
    }
}

impl PropositionSource for SummationObligation {
    fn formal_proposition(&self) -> FormalProposition {
        match self {
            SummationObligation::BoundMonotone { counter, direction } => {
                FormalProposition::BoundMonotone {
                    counter: counter.clone(),
                    direction: *direction,
                }
            }
            SummationObligation::BoundBounded {
                counter,
                region_blocks,
            } => FormalProposition::BoundBounded {
                counter: counter.clone(),
                region_blocks: *region_blocks,
            },
            SummationObligation::CounterAdvanced { counter } => {
                FormalProposition::CounterAdvanced {
                    counter: counter.clone(),
                }
            }
            SummationObligation::NoWraparound { counter, width } => {
                FormalProposition::NoWraparound {
                    counter: counter.clone(),
                    width: *width,
                }
            }
            SummationObligation::TerminationAtBound { counter, extent } => {
                FormalProposition::TerminationAtBound {
                    counter: counter.clone(),
                    extent: extent.clone(),
                }
            }
        }
    }

    fn obligation_id(&self) -> ObligationId {
        ObligationId(format!("summation:{}", self.statement()))
    }
}

/// The digest identity of a proposition.  It is opaque: a caller cannot assert
/// a proposition by naming a string, and the only public ways to obtain one are
/// the typed [`FormalProposition::proposition_digest`],
/// [`SummationObligation::proposition_digest`] and
/// [`RangeCondition::proposition_digest`].
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct PropositionDigest(String);

impl PropositionDigest {
    fn of_statement(statement: &str) -> PropositionDigest {
        let mut hasher = Sha256::new();
        hasher.update(statement.as_bytes());
        let digest = hasher.finalize();
        let mut out = String::with_capacity(64);
        for byte in digest {
            out.push(char::from_digit((byte >> 4) as u32, 16).unwrap_or('0'));
            out.push(char::from_digit((byte & 0xf) as u32, 16).unwrap_or('0'));
        }
        PropositionDigest(out)
    }

    /// The lowercase hex SHA-256 digest.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// The semantic context an obligation is stated in (T11.25.4): the limb base,
/// the decoded loop shape, and the identity of the program.  A verdict binds
/// this context through its source, so a theorem for the same conclusion in a
/// different context does not discharge the obligation.
///
/// The program identity is not optional: two binaries can share a base width,
/// counter, direction, extent and block count.  The context also records the
/// binary/object digest, the verification region (span and entry), the entry
/// assumptions, the ISA model and version, the dependency identities and the
/// state mapping, so evidence cannot move between distinct programs.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SemanticContextId(String);

impl SemanticContextId {
    /// The context of a summation over `bound` in a `base_bits`-bit limb base
    /// for the program described by `program`.
    pub fn of_bound(
        base_bits: u32,
        bound: &LoopBound,
        program: &ProgramIdentity,
    ) -> SemanticContextId {
        SemanticContextId(format!(
            "base={base_bits};counter={};direction={};extent={};region_blocks={};update={};{}",
            bound.counter,
            bound.direction.token(),
            bound.extent,
            bound.region_blocks,
            bound.update_offset,
            program.canonical()
        ))
    }

    /// The context of a preamble initialisation at `boundary` in `state`.  It is
    /// exactly the source convention `obligation/boundary@state`.
    pub fn of_initialisation(obligation: &InitialisationObligation) -> SemanticContextId {
        SemanticContextId(format!(
            "{}/{}@{}",
            obligation.obligation_id().as_str(),
            obligation.boundary.as_str(),
            obligation.state.as_str()
        ))
    }

    /// The context of a certified loop domain (T11.22.6).  Every field that
    /// defines the domain is serialized, so evidence for one loop cannot
    /// discharge the same-shaped obligation of another.
    pub fn of_loop_domain(certificate: &LoopDomainCertificate) -> SemanticContextId {
        SemanticContextId(format!(
            "loop-domain.v1{{counter={};direction={};initial={};exit={};exit_test={};test_register={};iterations={};region_blocks={};update={};exit_at={};width={}}}",
            certificate.counter,
            certificate.direction.token(),
            certificate.initial.token(),
            certificate.exit.token(),
            certificate.exit_relation,
            certificate.test_register,
            certificate.iterations,
            certificate.region_blocks,
            certificate.update_offset,
            certificate.exit_offset,
            certificate.width
        ))
    }

    /// The context's stable id.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// Why a [`DischargedObligation`] or [`Evidence`] could not be minted.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ObligationRefusal {
    /// The verdict's theorem does not prove the obligation's proposition.
    PropositionMismatch { expected: String, found: String },
    /// The verdict was proved in a different semantic context.
    ContextMismatch { expected: String, found: String },
}

impl std::fmt::Display for ObligationRefusal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ObligationRefusal::PropositionMismatch { expected, found } => write!(
                f,
                "the verdict proves conclusion {found:?}, not the obligation's proposition {expected:?}"
            ),
            ObligationRefusal::ContextMismatch { expected, found } => write!(
                f,
                "the verdict is stated in context {found:?}, not the obligation's context {expected:?}"
            ),
        }
    }
}

/// The single evidence model (T11.25.3): a canonical proposition digest, the
/// semantic context it was established in, and how it was established.
///
/// Initialisation, range, loop-bound, semantic-lifting and induction evidence
/// all use this record.  The fields are private and the only constructors
/// verify the proposition and the context, so a caller cannot assert a
/// discharge by naming one.
///
/// ```compile_fail
/// use tekmerion::tools::arith_derive::Evidence;
/// // The fields are private; evidence cannot be hand-constructed.
/// let _ = Evidence {
///     obligation: todo!(),
///     proposition: todo!(),
///     context: todo!(),
///     discharge: todo!(),
/// };
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Evidence {
    obligation: ObligationId,
    proposition: PropositionDigest,
    context: SemanticContextId,
    discharge: Discharge,
}

impl Evidence {
    /// Mint evidence from a kernel-checked verdict.  The verdict's conclusion
    /// digest must be exactly the obligation's canonical proposition digest and
    /// its source must bind the obligation's semantic context.
    pub fn checked<P: PropositionSource>(
        verdict: &CheckedVerdict,
        obligation: &P,
        context: SemanticContextId,
    ) -> Result<Evidence, ObligationRefusal> {
        let proposition = obligation.formal_proposition().proposition_digest();
        if verdict.conclusion_sha256() != proposition.as_str() {
            return Err(ObligationRefusal::PropositionMismatch {
                expected: proposition.as_str().to_string(),
                found: verdict.conclusion_sha256().to_string(),
            });
        }
        match verdict.source() {
            Some(source) if source == context.as_str() => {}
            other => {
                return Err(ObligationRefusal::ContextMismatch {
                    expected: context.as_str().to_string(),
                    found: other.unwrap_or("-").to_string(),
                });
            }
        }
        Ok(Evidence {
            obligation: obligation.obligation_id(),
            proposition,
            context,
            discharge: Discharge::CheckedByKernel(CheckedTheoremId::from_checked_verdict(verdict)),
        })
    }

    /// Mint evidence from an already-minted theorem identity.  The theorem's
    /// checked conclusion must be the obligation's canonical proposition digest
    /// and its source must bind the context.
    pub fn from_checked_theorem<P: PropositionSource>(
        theorem: &CheckedTheoremId,
        obligation: &P,
        context: SemanticContextId,
    ) -> Result<Evidence, ObligationRefusal> {
        let proposition = obligation.formal_proposition().proposition_digest();
        if theorem.conclusion_sha256() != proposition.as_str() {
            return Err(ObligationRefusal::PropositionMismatch {
                expected: proposition.as_str().to_string(),
                found: theorem.conclusion_sha256().to_string(),
            });
        }
        match theorem.source() {
            Some(source) if source == context.as_str() => {}
            other => {
                return Err(ObligationRefusal::ContextMismatch {
                    expected: context.as_str().to_string(),
                    found: other.unwrap_or("-").to_string(),
                });
            }
        }
        Ok(Evidence {
            obligation: obligation.obligation_id(),
            proposition,
            context,
            discharge: Discharge::CheckedByKernel(theorem.clone()),
        })
    }

    /// Record an obligation that the emitted proof carries but that has no
    /// kernel verdict yet.  This is the pending half of the same model: it is
    /// structurally distinct from checked evidence and cannot eliminate
    /// anything that requires a checked verdict.
    pub fn pending_in_proof<P: PropositionSource>(
        obligation: &P,
        proof_obligation: ObligationId,
        context: SemanticContextId,
    ) -> Evidence {
        Evidence {
            obligation: obligation.obligation_id(),
            proposition: obligation.formal_proposition().proposition_digest(),
            context,
            discharge: Discharge::PendingInProof(proof_obligation),
        }
    }

    /// The obligation identity this evidence covers.
    pub fn obligation(&self) -> &ObligationId {
        &self.obligation
    }

    /// The canonical proposition the evidence establishes.
    pub fn proposition(&self) -> &PropositionDigest {
        &self.proposition
    }

    /// The semantic context the evidence was established in.
    pub fn context(&self) -> &SemanticContextId {
        &self.context
    }

    /// How the obligation is discharged.
    pub fn discharge(&self) -> &Discharge {
        &self.discharge
    }

    /// The checked theorem, present only for [`Discharge::CheckedByKernel`].
    pub fn checked_theorem(&self) -> Option<&CheckedTheoremId> {
        match &self.discharge {
            Discharge::CheckedByKernel(id) => Some(id),
            Discharge::PendingInProof(_) => None,
        }
    }

    /// Whether the evidence is kernel-checked.
    pub fn is_checked(&self) -> bool {
        matches!(self.discharge, Discharge::CheckedByKernel(_))
    }

    /// Whether this evidence establishes exactly `obligation`'s canonical
    /// proposition in `context`.
    fn matches<P: PropositionSource>(&self, obligation: &P, context: &SemanticContextId) -> bool {
        self.obligation == obligation.obligation_id()
            && self.proposition == obligation.formal_proposition().proposition_digest()
            && &self.context == context
    }
}

/// An unforgeable, kernel-checked discharge of one obligation (T11.24.1,
/// T11.25.3).
///
/// The fields are private and there is no raw constructor: the only ways to
/// obtain one are [`DischargedObligation::from_checked_verdict`] and
/// [`DischargedObligation::from_checked_theorem`], both of which verify that the
/// evidence proves exactly the obligation's canonical proposition in the given
/// semantic context.  A caller cannot mark an obligation discharged by naming
/// it.
///
/// ```compile_fail
/// use tekmerion::tools::arith_derive::DischargedObligation;
/// // The fields are private; a discharge cannot be hand-constructed.
/// let _ = DischargedObligation {
///     evidence: todo!(),
/// };
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DischargedObligation {
    evidence: Evidence,
}

impl DischargedObligation {
    /// Mint a discharge from a kernel-checked verdict.  The verdict's conclusion
    /// digest must be exactly the obligation's canonical proposition digest, and
    /// its source must bind the obligation's semantic context.
    pub fn from_checked_verdict<P: PropositionSource>(
        verdict: &CheckedVerdict,
        obligation: &P,
        context: SemanticContextId,
    ) -> Result<DischargedObligation, ObligationRefusal> {
        let evidence = Evidence::checked(verdict, obligation, context)?;
        Ok(DischargedObligation { evidence })
    }

    /// Mint a discharge from an already-minted theorem identity.  The theorem's
    /// checked conclusion must be the obligation's canonical proposition digest
    /// and its source must bind the context.
    pub fn from_checked_theorem<P: PropositionSource>(
        theorem: &CheckedTheoremId,
        obligation: &P,
        context: SemanticContextId,
    ) -> Result<DischargedObligation, ObligationRefusal> {
        let evidence = Evidence::from_checked_theorem(theorem, obligation, context)?;
        Ok(DischargedObligation { evidence })
    }

    /// The obligation identity this discharge covers.
    pub fn obligation(&self) -> &ObligationId {
        self.evidence.obligation()
    }

    /// The canonical proposition the evidence proves.
    pub fn proposition(&self) -> &PropositionDigest {
        self.evidence.proposition()
    }

    /// The checked theorem behind the discharge.
    pub fn evidence(&self) -> &CheckedTheoremId {
        self.evidence
            .checked_theorem()
            .expect("a discharge is minted only from a checked theorem")
    }

    /// The semantic context the evidence was checked in.
    pub fn context(&self) -> &SemanticContextId {
        self.evidence.context()
    }

    /// Whether this discharge covers exactly `obligation` in `context`.
    fn matches<P: PropositionSource>(&self, obligation: &P, context: &SemanticContextId) -> bool {
        self.evidence.matches(obligation, context)
    }
}

/// The obligations still outstanding after replaying a summation certificate.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct OutstandingObligations {
    pending: Vec<SummationObligation>,
}

impl OutstandingObligations {
    pub fn pending(&self) -> &[SummationObligation] {
        &self.pending
    }

    pub fn is_empty(&self) -> bool {
        self.pending.is_empty()
    }

    pub fn len(&self) -> usize {
        self.pending.len()
    }

    /// A certificate is fully checked only when every pending obligation has an
    /// explicit witness.
    pub fn is_fully_checked(&self) -> bool {
        self.pending.is_empty()
    }
}

/// One telescoping front: a base register whose two consecutive SSA versions
/// carry opposite coefficients, so the interior state cancels when summed.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Front {
    base: String,
    before: (BasePoly, Quantity),
    after: (BasePoly, Quantity),
}

/// The split of a per-iteration relation into telescoping fronts and the
/// contribution that accumulates.
#[derive(Debug, Clone, PartialEq, Eq)]
struct FrontSplit {
    fronts: Vec<Front>,
    contribution: Vec<(BasePoly, Quantity)>,
}

/// Split a per-iteration relation into its telescoping fronts and the
/// contribution.  A front is a value base with exactly two consecutive SSA
/// versions whose coefficients are exact negatives in `Z[B]`; everything else is
/// the contribution.  This is the exact `after = before + contribution` shape.
fn split_front(relation: &LinearEquation) -> Result<FrontSplit, SummationRefusal> {
    let mut groups: BTreeMap<String, Vec<(usize, BasePoly, Quantity)>> = BTreeMap::new();
    let mut others: Vec<(BasePoly, Quantity)> = Vec::new();
    for (quantity, coefficient) in relation.quantity_terms() {
        match quantity {
            Quantity::Value(ValueTerm::Name(name)) => match split_version(name) {
                Some((base, version)) => groups.entry(base.to_string()).or_default().push((
                    version,
                    coefficient.clone(),
                    quantity.clone(),
                )),
                None => others.push((coefficient.clone(), quantity.clone())),
            },
            _ => others.push((coefficient.clone(), quantity.clone())),
        }
    }
    let mut fronts = Vec::new();
    for (base, mut entries) in groups {
        entries.sort_by_key(|(version, _, _)| *version);
        if entries.len() == 2 && entries[1].0 == entries[0].0 + 1 {
            let (_, before_coefficient, before_quantity) = entries[0].clone();
            let (_, after_coefficient, after_quantity) = entries[1].clone();
            if before_coefficient.add(&after_coefficient).is_zero() {
                fronts.push(Front {
                    base,
                    before: (before_coefficient, before_quantity),
                    after: (after_coefficient, after_quantity),
                });
                continue;
            }
        }
        for (_, coefficient, quantity) in entries {
            others.push((coefficient, quantity));
        }
    }
    if fronts.is_empty() {
        return Err(SummationRefusal::NoTelescopingFront);
    }
    if others.is_empty() {
        return Err(SummationRefusal::NoContribution);
    }
    Ok(FrontSplit {
        fronts,
        contribution: others,
    })
}

/// Build the summed relation at a given exit version: the after-front at
/// `after_version`, the before-front at `@0`, and the contribution replaced by
/// its `PartialSum` atom bounded by `sum_bound`.  The algebra stays exact: every
/// coefficient is a `BasePoly`.
/// Build the summed relation at a given exit version: the after-front at
/// `after_version`, the before-front at `@0`, and the contribution replaced by
/// its `PartialSum` atom bounded by `sum_bound`.  Each contribution term becomes
/// a typed [`IndexedExpr`] under the binder `var`, using `region` to decide which
/// state reads may stay unindexed.  The algebra stays exact: every coefficient
/// is a `BasePoly`.
fn build_summed(
    split: &FrontSplit,
    after_version: &str,
    sum_bound: &str,
    var: &IndexVar,
    region: &RegionWrites,
) -> LinearEquation {
    let mut relation = LinearEquation::zero();
    for front in &split.fronts {
        relation.add_term(
            Quantity::value(format!("{}@{after_version}", front.base)),
            front.after.0.clone(),
        );
        relation.add_term(
            Quantity::value(format!("{}@0", front.base)),
            front.before.0.clone(),
        );
    }
    for (coefficient, quantity) in &split.contribution {
        relation.add_term(
            Quantity::Value(ValueTerm::PartialSum {
                body: Box::new(IndexedExpr::of_quantity(quantity, var, region)),
                bound: sum_bound.to_string(),
                outer: None,
            }),
            coefficient.clone(),
        );
    }
    relation
}

/// Bump the SSA version of every front quantity by one, leaving the contribution
/// untouched (the operands a front reads do not advance with the accumulator).
fn bump_front_versions(relation: &LinearEquation, split: &FrontSplit) -> LinearEquation {
    let names: BTreeSet<String> = split
        .fronts
        .iter()
        .flat_map(|front| {
            [
                value_name(&front.before.1).map(str::to_string),
                value_name(&front.after.1).map(str::to_string),
            ]
        })
        .flatten()
        .collect();
    let mut out = LinearEquation::zero();
    for (quantity, coefficient) in relation.quantity_terms() {
        let bumped = match quantity {
            Quantity::Value(ValueTerm::Name(name)) if names.contains(name) => {
                match split_version(name) {
                    Some((base, version)) => Quantity::value(format!("{base}@{}", version + 1)),
                    None => quantity.clone(),
                }
            }
            _ => quantity.clone(),
        };
        out.add_term(bumped, coefficient.clone());
    }
    out
}

fn value_name(quantity: &Quantity) -> Option<&str> {
    match quantity {
        Quantity::Value(ValueTerm::Name(name)) => Some(name.as_str()),
        _ => None,
    }
}

/// The kernel theorem a summation certificate instantiates (T11.22.9).
///
/// This is not a prose assertion of the summation rule: it names the theorem
/// proved once in `tools/telescope_check.ml` and the SHA-256 of that theorem's
/// kernel statement.  The general identity is
///
/// ```text
/// TELESCOPE_STEP:
///   (!n. A (SUC n) = A n + p n) ==> (!N. A N = A 0 + nsum {k | k < N} p)
/// ```
///
/// The natural-number carrier is the benchmark's own core `nsum` over the prefix
/// set `{k | k < N}` (`iterate.ml`), not a project-only `seq_sum`, so an emitted
/// answer parses in the benchmark's HOL Light.
///
/// The certificate's recurrence is exactly the hypothesis, with `p` the signed
/// (possibly multi-term) contribution, so `TELESCOPE_STEP` is the fact this rule
/// instantiates.  `TELESCOPE_WEIGHTED` (the same identity with `p := \k. w k * p k`)
/// is a corollary of it and is recorded alongside it in
/// `research/axis-a/kernel-lemmas.json`; the certificate carries the general one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KernelLemmaBinding {
    /// The theorem id in `tools/telescope_check.ml`.
    pub id: &'static str,
    /// SHA-256 of the canonical printed statement (the project's statement digest).
    pub statement_digest: &'static str,
}

/// The general telescoping identity the summation rule instantiates.
pub const TELESCOPE_STEP_LEMMA: KernelLemmaBinding = KernelLemmaBinding {
    id: "TELESCOPE_STEP",
    statement_digest: "9812992bd17a1e56aa8785dfdaea10d2bcae2325cc76c573cdb0f1935a4de186",
};

/// The weighted corollary, recorded in the binding file for completeness.
pub const TELESCOPE_WEIGHTED_LEMMA: KernelLemmaBinding = KernelLemmaBinding {
    id: "TELESCOPE_WEIGHTED",
    statement_digest: "27c80fedde211e1e4418326f3930a3945172885e3173a0f05b7ca076c541d302",
};

/// The integer-valued telescoping identity, the committed theorem for a signed
/// sum (T11.25.5).  The statement is `forall A w p. (!n. A (SUC n) = A n + w n *
/// p n) ==> (!N. A N = A 0 + iseq_sum (\k. w k * p k) N)` over `int`.
pub const INT_TELESCOPE_WEIGHTED_LEMMA: KernelLemmaBinding = KernelLemmaBinding {
    id: "INT_TELESCOPE_WEIGHTED",
    statement_digest: "4232502923f6e843745e3e44696b2f17cdbce12c327f32cc715463320a506da0",
};

/// The unweighted integer identity `INT_TELESCOPE_STEP`, recorded so a
/// certificate or checker can name it directly.
pub const INT_TELESCOPE_STEP_LEMMA: KernelLemmaBinding = KernelLemmaBinding {
    id: "INT_TELESCOPE_STEP",
    statement_digest: "c2874b5e36f8d3cf84adca5ada475f14e64458da2a1bc564faeafef7b5b7aec1",
};

/// The carrier a summation lives on (T11.25.5).
///
/// The IR's coefficients are exact integers in `Z[B]`, so a summand may be
/// negative even though the natural-number telescoping theorem is proved over
/// `num`.  The certificate records which carrier it is summing on, and
/// [`SummationCertificate::check`] refuses a natural-number lemma for a signed
/// sum.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SumDomain {
    /// Nonnegative weights and nonnegative contributions: the natural-number
    /// identity applies.
    Natural,
    /// Signed integer weights or contributions: the integer-valued identity
    /// applies.
    Signed,
}

impl SumDomain {
    /// The domain implied by the structural signs of the summed contribution.
    ///
    /// A negative coefficient anywhere makes the sum signed.  Only an
    /// all-nonnegative contribution may be called natural; the symbolic
    /// quantities themselves are not proved nonnegative here, so the natural
    /// declaration is the producer's claim that they are.
    pub fn of_contribution(contribution: &[(BasePoly, Quantity)]) -> SumDomain {
        let nonnegative = contribution
            .iter()
            .all(|(coefficient, _)| coefficient.all_coefficients_nonnegative());
        if nonnegative {
            SumDomain::Natural
        } else {
            SumDomain::Signed
        }
    }

    pub fn token(self) -> &'static str {
        match self {
            SumDomain::Natural => "natural",
            SumDomain::Signed => "signed",
        }
    }
}

/// The committed kernel theorem a summation certificate instantiates
/// (T11.25.5).  Each variant is bound to the exact statement proved in
/// `tools/telescope_check.ml` and recorded in
/// `research/axis-a/kernel-lemmas.json`.  The binding is checked in
/// [`SummationCertificate::check`]: the id and the statement digest must be the
/// committed ones for the certificate's domain.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KernelLemma {
    /// The natural-number weighted identity `TELESCOPE_WEIGHTED` (carrier `num`).
    NatTelescope,
    /// The integer-valued weighted identity `INT_TELESCOPE_WEIGHTED` (carrier `int`).
    IntTelescope,
}

impl KernelLemma {
    /// The committed binding (id and statement digest) of this theorem.
    pub fn binding(self) -> KernelLemmaBinding {
        match self {
            KernelLemma::NatTelescope => TELESCOPE_WEIGHTED_LEMMA,
            KernelLemma::IntTelescope => INT_TELESCOPE_WEIGHTED_LEMMA,
        }
    }

    /// The theorem that is valid for a sum over `domain`.
    pub fn for_domain(domain: SumDomain) -> KernelLemma {
        match domain {
            SumDomain::Natural => KernelLemma::NatTelescope,
            SumDomain::Signed => KernelLemma::IntTelescope,
        }
    }

    pub fn id(self) -> &'static str {
        self.binding().id
    }

    pub fn statement_digest(self) -> &'static str {
        self.binding().statement_digest
    }
}

/// A checkable record of a symbolic summation: the per-iteration step, the
/// induction hypothesis at `k`, the telescoped result at the decoded bound, and
/// the side conditions (initial accumulator, bound monotonicity and boundedness).
/// The checker replays it from its own data and also telescopes two consecutive
/// concrete instances to confirm the interior state cancels exactly.  The bound
/// conditions it cannot discharge structurally are recorded as `pending`
/// obligations and are only cleared by an explicit `witnesses` entry (T11.22.8).
///
/// The summand itself is typed: `index` is the binder the contribution ranges
/// over and `region` is the SSA summary that licenses each unindexed read, so a
/// checker can rebuild the exact summand rather than trusting rendered text
/// (T11.22.7).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SummationCertificate {
    pub base_bits: u32,
    pub step: CertificateEquation,
    pub hypothesis: CertificateEquation,
    pub result: CertificateEquation,
    pub bound: LoopBound,
    /// The iteration binder of the summand (`k`).
    pub index: IndexVar,
    /// The value bases the decoded region writes: the fact that licenses an
    /// unindexed state read, and the reason every other read is indexed.
    pub region: RegionWrites,
    /// The identity of the program the recurrence was decoded from (T11.25.4).
    /// It is part of the semantic context, so evidence for an obligation of one
    /// binary does not discharge the same-shaped obligation of another.
    pub program: ProgramIdentity,
    /// The kernel theorem the summation rule instantiates (T11.22.9).
    pub lemma: KernelLemmaBinding,
    /// Whether the sum is over naturals or signed integers (T11.25.5).  The
    /// checker refuses a natural-number lemma for a signed sum.
    pub domain: SumDomain,
    pub side_conditions: Vec<SummationSideCondition>,
    /// The bound obligations the producer records as not yet discharged.  This is
    /// a proposal: the checker derives the required set itself.
    pub pending: Vec<SummationObligation>,
    /// Evidence for a subset of the required obligations.  Only a
    /// [`DischargedObligation`] clears an obligation.
    pub witnesses: Vec<DischargedObligation>,
}

impl SummationCertificate {
    /// The complete set of obligations the summation rule requires for this
    /// recurrence and decoded bound (T11.24.2).
    ///
    /// It is derived from the rule and its inputs — the recurrence must have a
    /// telescoping front and a contribution, and the bound supplies the counter,
    /// direction, extent and CFG region — never from the certificate's recorded
    /// `side_conditions` or `pending` lists.  The five obligations are: the
    /// counter advances monotonically, its control flow is bounded, it is
    /// advanced on every pass, its arithmetic does not wrap, and it terminates
    /// exactly at the bound.
    pub fn required_obligations(&self) -> Result<Vec<SummationObligation>, SummationRefusal> {
        if self.base_bits == 0 {
            return Err(SummationRefusal::ShapeNotCovered {
                detail: "the certificate records a zero limb base".to_string(),
            });
        }
        if self.bound.region_blocks == 0 {
            return Err(SummationRefusal::ShapeNotCovered {
                detail: "the decoded bound names no CFG block".to_string(),
            });
        }
        if self.bound.extent.is_empty() {
            return Err(SummationRefusal::ShapeNotCovered {
                detail: "the decoded bound has no symbolic extent".to_string(),
            });
        }
        // The rule is conditional on the recurrence having a telescoping front
        // and a contribution; an input of another shape is not summed.
        let step = self.step.to_relation();
        split_front(&step)?;
        Ok(derived_bound_obligations(
            &self.bound.counter,
            self.bound.direction,
            self.bound.region_blocks,
            self.base_bits,
            &self.bound.extent,
        ))
    }

    /// The semantic context the obligations are stated in.  A discharge must be
    /// checked in this context, not merely of the same conclusion.  The context
    /// includes the program identity, not only the loop shape (T11.25.4).
    pub fn semantic_context(&self) -> SemanticContextId {
        SemanticContextId::of_bound(self.base_bits, &self.bound, &self.program)
    }

    /// Bind the certificate to the program it was decoded from.  Consumers that
    /// hold the binary/object digest, region, entry assumptions, ISA model,
    /// dependencies and state mapping set it here; until they do, the context
    /// carries the explicit `unknown` program marker.
    pub fn with_program(mut self, program: ProgramIdentity) -> SummationCertificate {
        self.program = program;
        self
    }

    /// The obligations still outstanding: every required obligation for which no
    /// matching discharge was supplied.  This is derived from the rule, so it
    /// cannot be shrunk by deleting entries from the recorded lists.
    pub fn pending_obligations(&self) -> Vec<SummationObligation> {
        let Ok(required) = self.required_obligations() else {
            return Vec::new();
        };
        let context = self.semantic_context();
        required
            .into_iter()
            .filter(|obligation| {
                !self
                    .witnesses
                    .iter()
                    .any(|witness| witness.matches(obligation, &context))
            })
            .collect()
    }

    /// `true` only when the certificate replays and every required obligation is
    /// discharged by matching evidence.
    pub fn is_fully_checked(&self) -> bool {
        matches!(self.check(), Ok(outstanding) if outstanding.is_empty())
    }

    /// Replay the certificate: re-derive the fronts, rebuild the hypothesis and
    /// result, telescope two concrete instances to confirm the interior state
    /// cancels in `Z[B]`, derive the complete required obligation set from the
    /// rule and its inputs, and return the obligations still undischarged.  A
    /// certificate that does not even record a required obligation is refused;
    /// an `Ok` value with a non-empty outstanding set is *not* fully checked.
    pub fn check(&self) -> Result<OutstandingObligations, SummationRefusal> {
        if self.base_bits == 0 {
            return Err(SummationRefusal::ShapeNotCovered {
                detail: "the certificate records a zero limb base".to_string(),
            });
        }
        let step = self.step.to_relation();
        let split = split_front(&step)?;
        // T11.25.5: the lemma is not metadata.  The declared domain must agree
        // with the structural signs of the contribution, and the named theorem
        // must be exactly the committed one for that domain -- id and digest.
        let inferred = SumDomain::of_contribution(&split.contribution);
        if self.domain == SumDomain::Natural && inferred == SumDomain::Signed {
            let quantity = split
                .contribution
                .iter()
                .find(|(coefficient, _)| coefficient.has_negative_coefficient())
                .map(|(_, quantity)| quantity.clone());
            return Err(SummationRefusal::NaturalDomainWithSignedContribution { quantity });
        }
        if self.domain == SumDomain::Signed && self.lemma.id == KernelLemma::NatTelescope.id() {
            return Err(SummationRefusal::NaturalLemmaForSignedSum {
                lemma: self.lemma.id,
            });
        }
        let required_lemma = KernelLemma::for_domain(self.domain);
        if self.lemma.id != required_lemma.id()
            || self.lemma.statement_digest != required_lemma.statement_digest()
        {
            return Err(SummationRefusal::LemmaMismatch {
                expected: required_lemma.id(),
                expected_digest: required_lemma.statement_digest(),
                found: self.lemma.id,
                found_digest: self.lemma.statement_digest,
            });
        }
        let expected_hypothesis = build_summed(&split, "k", "k", &self.index, &self.region);
        let expected_result = build_summed(
            &split,
            &self.bound.extent,
            &self.bound.extent,
            &self.index,
            &self.region,
        );
        if !self.hypothesis.to_relation().same_as(&expected_hypothesis) {
            return Err(SummationRefusal::ShapeNotCovered {
                detail: "the recorded induction hypothesis is not the summed recurrence at k"
                    .to_string(),
            });
        }
        if !self.result.to_relation().same_as(&expected_result) {
            return Err(SummationRefusal::ShapeNotCovered {
                detail: "the recorded result is not the summed recurrence at the decoded bound"
                    .to_string(),
            });
        }
        // Two concrete consecutive instances: the after-front of the first is the
        // before-front of the second, so the interior cancels exactly.
        let instance0 = step.clone();
        let instance1 = bump_front_versions(&step, &split);
        let total = instance0.add(&instance1);
        for front in &split.fronts {
            if total.coefficient(&front.after.1).is_some() {
                return Err(SummationRefusal::InteriorNotCancelled {
                    quantity: front.after.1.clone(),
                });
            }
        }
        for condition in &self.side_conditions {
            match condition {
                SummationSideCondition::LimbBase { base_bits } => {
                    if *base_bits != self.base_bits || *base_bits == 0 {
                        return Err(SummationRefusal::ShapeNotCovered {
                            detail: "the recorded limb base disagrees with the certificate"
                                .to_string(),
                        });
                    }
                }
                SummationSideCondition::InitialAccumulator => {
                    let result = self.result.to_relation();
                    for front in &split.fronts {
                        let entry = Quantity::value(format!("{}@0", front.base));
                        if result.coefficient(&entry).is_none() {
                            return Err(SummationRefusal::ShapeNotCovered {
                                detail: format!(
                                    "the entry accumulator {} was dropped from the result",
                                    entry.render()
                                ),
                            });
                        }
                    }
                }
                SummationSideCondition::BoundMonotone { .. }
                | SummationSideCondition::BoundBounded { .. } => {
                    // Recorded as an obligation; it is not discharged by the
                    // algebraic replay.  Matching evidence clears it.
                }
            }
        }
        // T11.24.2: derive the complete required set from the rule and its
        // inputs.  The recorded `side_conditions`/`pending` lists are a proposal;
        // deleting a condition from both of them does not remove the obligation.
        let required = self.required_obligations()?;
        let context = self.semantic_context();
        for obligation in &required {
            let recorded = self
                .pending
                .iter()
                .any(|pending| pending.obligation_id() == obligation.obligation_id());
            let witnessed = self
                .witnesses
                .iter()
                .any(|witness| witness.matches(obligation, &context));
            if !recorded && !witnessed {
                return Err(SummationRefusal::MissingRequiredObligation {
                    obligation: obligation.clone(),
                });
            }
        }
        for recorded in &self.pending {
            if !required
                .iter()
                .any(|obligation| obligation.obligation_id() == recorded.obligation_id())
            {
                return Err(SummationRefusal::UnexpectedObligation {
                    obligation: recorded.clone(),
                });
            }
        }
        let pending = required
            .into_iter()
            .filter(|obligation| {
                !self
                    .witnesses
                    .iter()
                    .any(|witness| witness.matches(obligation, &context))
            })
            .collect();
        Ok(OutstandingObligations { pending })
    }
}

/// A symbolic summation: the telescoped relation, its presentation order, the
/// decoded bound, and the certificate that replays.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Summation {
    pub relation: LinearEquation,
    pub order: Vec<Quantity>,
    pub bound: LoopBound,
    pub certificate: SummationCertificate,
}

impl Summation {
    pub fn render_with(&self, base: Base) -> String {
        self.relation.render_with(base, &self.order)
    }

    /// One sentence naming exactly what was summed, for a refusal report.
    pub fn scope_note(&self) -> String {
        format!(
            "summed over the decoded counter {} ({}, {} CFG block(s)): the register-window recurrence telescopes; the schoolbook positional weight and the outer composition are not part of this sum",
            self.bound.counter,
            self.bound.direction.token(),
            self.bound.region_blocks
        )
    }
}

/// Sum a per-iteration accumulator recurrence over a decoded loop bound.  The
/// result is `after_N = before_0 + Σ_{k<N} contribution`; the interior state
/// telescopes exactly and the certificate replays.
///
/// With no SSA summary the summand indexes every state read (the conservative
/// direction: the sum always depends on `k`).  Callers that know the decoded
/// region use [`sum_over_bound_with_region`] so a genuinely loop-invariant
/// operand renders unindexed with a recorded invariance fact (T11.22.7).
pub fn sum_over_bound(
    recurrence: &LinearEquation,
    bound: &LoopBound,
) -> Result<Summation, SummationRefusal> {
    sum_over_bound_with_region(recurrence, bound, &RegionWrites::unknown())
}

/// Sum a recurrence with an explicit SSA summary of the decoded region's writes.
/// Reads of bases the region does not write are rendered unindexed, with the
/// [`InvarianceFact`] stored on each such read.
pub fn sum_over_bound_with_region(
    recurrence: &LinearEquation,
    bound: &LoopBound,
    region: &RegionWrites,
) -> Result<Summation, SummationRefusal> {
    let index = IndexVar::new("k");
    let split = split_front(recurrence)?;
    // The carrier is decided by the structural signs of the contribution: a
    // negative coefficient makes the sum signed, and a signed sum must name the
    // integer-valued theorem (T11.25.5).
    let domain = SumDomain::of_contribution(&split.contribution);
    let lemma = KernelLemma::for_domain(domain).binding();
    let result_relation = build_summed(&split, &bound.extent, &bound.extent, &index, region);
    let hypothesis = build_summed(&split, "k", "k", &index, region);
    let side_conditions = vec![
        SummationSideCondition::LimbBase {
            base_bits: LIMB_BITS,
        },
        SummationSideCondition::InitialAccumulator,
        SummationSideCondition::BoundMonotone {
            counter: bound.counter.clone(),
            direction: bound.direction,
        },
        SummationSideCondition::BoundBounded {
            counter: bound.counter.clone(),
            region_blocks: bound.region_blocks,
        },
    ];
    let mut certificate = SummationCertificate {
        base_bits: LIMB_BITS,
        step: CertificateEquation::from_relation("step", recurrence),
        hypothesis: CertificateEquation::from_relation("hypothesis", &hypothesis),
        result: CertificateEquation::from_relation("result", &result_relation),
        bound: bound.clone(),
        index,
        region: region.clone(),
        program: ProgramIdentity::unknown(),
        lemma,
        domain,
        side_conditions,
        pending: Vec::new(),
        witnesses: Vec::new(),
    };
    // The constructor records the obligations the rule derives from its inputs;
    // it does not decide which are required.  No evidence is supplied here, so
    // `check` returns the full outstanding set rather than reporting the
    // certificate as fully checked.
    certificate.pending = certificate.required_obligations()?;
    certificate.check()?;
    let order: Vec<Quantity> = result_relation
        .quantity_terms()
        .map(|(quantity, _)| quantity.clone())
        .collect();
    Ok(Summation {
        relation: result_relation,
        order,
        bound: bound.clone(),
        certificate,
    })
}

/// A finite telescoping of a list of per-iteration relations.  Summing them in
/// the exact linear system must cancel every quantity shared by two consecutive
/// iterations; a shared quantity that does not cancel is a refusal, not a
/// rounding.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Telescoped {
    pub relation: LinearEquation,
    pub cancelled: Vec<Quantity>,
    pub certificate: TelescopingCertificate,
}

/// The checkable record of a finite telescoping.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TelescopingCertificate {
    pub base_bits: u32,
    pub iterations: Vec<CertificateEquation>,
    pub interior: Vec<Quantity>,
    pub result: CertificateEquation,
}

impl TelescopingCertificate {
    pub fn check(&self) -> Result<(), SummationRefusal> {
        if self.iterations.is_empty() {
            return Err(SummationRefusal::NoContribution);
        }
        let relations: Vec<LinearEquation> = self
            .iterations
            .iter()
            .map(CertificateEquation::to_relation)
            .collect();
        let mut combined = LinearEquation::zero();
        for relation in &relations {
            combined = combined.add(relation);
        }
        if !combined.same_as(&self.result.to_relation()) {
            return Err(SummationRefusal::ShapeNotCovered {
                detail: "the summed iterations do not reproduce the recorded result".to_string(),
            });
        }
        for quantity in &self.interior {
            let appearances = relations
                .iter()
                .filter(|relation| relation.coefficient(quantity).is_some())
                .count();
            if appearances < 2 {
                return Err(SummationRefusal::InteriorNotCancelled {
                    quantity: quantity.clone(),
                });
            }
            if combined.coefficient(quantity).is_some() {
                return Err(SummationRefusal::InteriorNotCancelled {
                    quantity: quantity.clone(),
                });
            }
        }
        Ok(())
    }
}

/// Sum an explicit list of per-iteration relations exactly.
///
/// The distinction is the accumulator boundary versus a persistent contribution
/// (T11.22.10).  A quantity that appears in two or more iterations with a zero
/// total is interior accumulator state: it cancels and is reported in
/// `cancelled`.  A quantity that appears in two or more iterations with a single
/// sign is a persistent parameter/repeated contribution: it does not cancel and
/// accumulates in `relation` (so `A1 - A0 = p`, `A2 - A1 = p` yields
/// `A2 - A0 = 2p`).  Only a quantity that takes *both* signs across the
/// iterations (so it was expected to telescope) and still fails to cancel is
/// refused.
pub fn telescope_iterations(iterations: &[LinearEquation]) -> Result<Telescoped, SummationRefusal> {
    if iterations.is_empty() {
        return Err(SummationRefusal::NoContribution);
    }
    let mut total = LinearEquation::zero();
    for iteration in iterations {
        total = total.add(iteration);
    }
    let mut quantities: BTreeSet<Quantity> = BTreeSet::new();
    for iteration in iterations {
        for (quantity, _) in iteration.quantity_terms() {
            quantities.insert(quantity.clone());
        }
    }
    let mut interior = Vec::new();
    for quantity in quantities {
        let coefficients: Vec<&BasePoly> = iterations
            .iter()
            .filter_map(|iteration| iteration.coefficient(&quantity))
            .collect();
        if coefficients.len() < 2 {
            continue;
        }
        let mut sum = BasePoly::zero();
        for coefficient in &coefficients {
            sum = sum.add(coefficient);
        }
        if sum.is_zero() {
            interior.push(quantity);
            continue;
        }
        // A non-zero total is either a persistent contribution (one sign
        // throughout, so it legitimately accumulates) or a failed telescoping
        // (both signs present, so the interior state was expected to cancel).
        let mut positive = false;
        let mut negative = false;
        for coefficient in &coefficients {
            let sign = coefficient.leading_sign();
            if sign > 0 {
                positive = true;
            } else if sign < 0 {
                negative = true;
            }
        }
        if positive && negative {
            return Err(SummationRefusal::InteriorNotCancelled { quantity });
        }
    }
    let certificate = TelescopingCertificate {
        base_bits: LIMB_BITS,
        iterations: iterations
            .iter()
            .enumerate()
            .map(|(index, relation)| {
                CertificateEquation::from_relation(format!("iteration {index}"), relation)
            })
            .collect(),
        interior: interior.clone(),
        result: CertificateEquation::from_relation("result", &total),
    };
    certificate.check()?;
    Ok(Telescoped {
        relation: total,
        cancelled: interior,
        certificate,
    })
}

//! Proof-producing schedule normalisation (T11.104.7).
//!
//! The canonical relational representation must not depend on the order in
//! which a decoder happens to emit independent instructions.  This module
//! reorders a decoded [`Step`] slice into a canonical, architecture-neutral
//! order, and returns a typed [`ScheduleObligation`] for every pair whose
//! order cannot be shown irrelevant.  It never guesses:
//!
//! * the **canonical key** is the instruction's normalised mnemonic, operands,
//!   raw text, and (only as a tie-breaker for otherwise identical steps) its
//!   decoded address.  It never depends on the slice position, a routine name,
//!   a task id, or a specific register name;
//! * **all-or-nothing canonicalisation**: the pass reorders only when every
//!   pair of steps has its swap obligations discharged.  If any pair reports an
//!   obligation, the original order is returned unchanged together with the
//!   obligation(s) that blocked the canonical order;
//! * **fail closed**: an unknown mnemonic or a control-flow instruction refuses
//!   the whole slice with a typed obligation (`UnsupportedSemantics` or
//!   `ControlFlow`) rather than commuting something it does not model.
//!
//! ## Effect model
//!
//! The write set, flag-write set, memory-write bit and control-flow bit come
//! from [`crate::tools::derive::instruction_effects`], which already fails
//! closed on an unmodelled mnemonic.  The read set is deliberately
//! **conservative**: every general-register token appearing anywhere in the
//! operands (including the destination operand and registers inside a memory
//! addressing mode) is treated as read, plus a small set of documented implicit
//! reads (`mul`/`div` read `rax`/`rdx`, stack operations read `rsp`, ARM link
//! operations read `x30`).  This may report a conflict for an instruction that
//! writes a destination without reading it, which is safe: the pass refuses a
//! swap rather than performing an unsound one.
//!
//! Flag dependencies are derived from the existing decoded semantics tables
//! (`default_semantics` for ARM, `x86_semantics` for x86) plus the documented
//! flag readers (`cmov*`, `set*`, conditional branches, ARM `csel`/`cset`
//! family, rotate-with-carry).  Memory aliasing is conservative: a memory write
//! conflicts with any other memory access, while two memory reads commute.
//! Implicit stack memory (`push`/`pop`) is reported as `UnknownMemory` against
//! any other memory access because its effective address is not visible in the
//! decoded operands.  State-observing instructions (traps, fences, wait
//! primitives, landing-pad markers) are reported as
//! `IntermediateStateObservability` because moving them past another operation
//! changes which machine state is observed at that point.

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::fmt;

use crate::tools::derive::{
    default_semantics, instruction_effects, x86_semantics, InstructionEffects, Step,
    UnsupportedSemantics,
};

/// Every obligation class the schedule pass can raise or discharge.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ScheduleObligationClass {
    RegisterReadWrite,
    RegisterWriteWrite,
    FlagOrCarry,
    MemoryAliasing,
    UnknownMemory,
    ControlFlow,
    IntermediateStateObservability,
    UnsupportedSemantics,
}

impl ScheduleObligationClass {
    /// A stable token for logs and receipts.
    pub fn token(self) -> &'static str {
        match self {
            ScheduleObligationClass::RegisterReadWrite => "register-read-write",
            ScheduleObligationClass::RegisterWriteWrite => "register-write-write",
            ScheduleObligationClass::FlagOrCarry => "flag-or-carry",
            ScheduleObligationClass::MemoryAliasing => "memory-aliasing",
            ScheduleObligationClass::UnknownMemory => "unknown-memory",
            ScheduleObligationClass::ControlFlow => "control-flow",
            ScheduleObligationClass::IntermediateStateObservability => {
                "intermediate-state-observability"
            }
            ScheduleObligationClass::UnsupportedSemantics => "unsupported-semantics",
        }
    }

    /// Every class the pass checks for a pair it discharges.
    pub fn all() -> &'static [ScheduleObligationClass] {
        &[
            ScheduleObligationClass::RegisterReadWrite,
            ScheduleObligationClass::RegisterWriteWrite,
            ScheduleObligationClass::FlagOrCarry,
            ScheduleObligationClass::MemoryAliasing,
            ScheduleObligationClass::UnknownMemory,
            ScheduleObligationClass::ControlFlow,
            ScheduleObligationClass::IntermediateStateObservability,
            ScheduleObligationClass::UnsupportedSemantics,
        ]
    }
}

/// A typed proof obligation that prevents two adjacent steps from being
/// swapped, or that refuses the slice entirely.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ScheduleObligation {
    /// One step writes a register the other reads (RAW when `first_writes` is
    /// true, WAR otherwise).
    RegisterReadWriteConflict {
        register: String,
        first_mnemonic: String,
        second_mnemonic: String,
        first_writes: bool,
    },
    /// Both steps write the same register.
    RegisterWriteWriteConflict {
        register: String,
        first_mnemonic: String,
        second_mnemonic: String,
    },
    /// A flag/carry read or write depends on the other step's flag effect.
    FlagOrCarryDependency {
        first_mnemonic: String,
        second_mnemonic: String,
        detail: String,
    },
    /// One step writes memory and the other accesses memory; the addresses are
    /// not proven disjoint.
    MemoryAliasing {
        first_mnemonic: String,
        second_mnemonic: String,
        detail: String,
    },
    /// A memory access has an implicit or otherwise unmodelled location
    /// (`push`/`pop` stack traffic), so it cannot be shown disjoint.
    UnknownMemory {
        first_mnemonic: String,
        second_mnemonic: String,
        detail: String,
    },
    /// A control-flow instruction cannot be reordered past another step.
    ControlFlow { mnemonic: String },
    /// A trap, fence, wait primitive or landing-pad marker makes the
    /// intermediate machine state observable at that point.
    IntermediateStateObservability {
        first_mnemonic: String,
        second_mnemonic: String,
        detail: String,
    },
    /// The instruction's semantics are not modelled; fail closed.
    UnsupportedSemantics { mnemonic: String },
}

impl ScheduleObligation {
    /// The class of this obligation.
    pub fn class(&self) -> ScheduleObligationClass {
        match self {
            ScheduleObligation::RegisterReadWriteConflict { .. } => {
                ScheduleObligationClass::RegisterReadWrite
            }
            ScheduleObligation::RegisterWriteWriteConflict { .. } => {
                ScheduleObligationClass::RegisterWriteWrite
            }
            ScheduleObligation::FlagOrCarryDependency { .. } => {
                ScheduleObligationClass::FlagOrCarry
            }
            ScheduleObligation::MemoryAliasing { .. } => ScheduleObligationClass::MemoryAliasing,
            ScheduleObligation::UnknownMemory { .. } => ScheduleObligationClass::UnknownMemory,
            ScheduleObligation::ControlFlow { .. } => ScheduleObligationClass::ControlFlow,
            ScheduleObligation::IntermediateStateObservability { .. } => {
                ScheduleObligationClass::IntermediateStateObservability
            }
            ScheduleObligation::UnsupportedSemantics { .. } => {
                ScheduleObligationClass::UnsupportedSemantics
            }
        }
    }
}

impl fmt::Display for ScheduleObligation {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ScheduleObligation::RegisterReadWriteConflict {
                register,
                first_mnemonic,
                second_mnemonic,
                first_writes,
            } => {
                let direction = if *first_writes { "RAW" } else { "WAR" };
                write!(
                    f,
                    "register {direction} conflict on `{register}` between `{first_mnemonic}` and `{second_mnemonic}`"
                )
            }
            ScheduleObligation::RegisterWriteWriteConflict {
                register,
                first_mnemonic,
                second_mnemonic,
            } => write!(
                f,
                "register WAW conflict on `{register}` between `{first_mnemonic}` and `{second_mnemonic}`"
            ),
            ScheduleObligation::FlagOrCarryDependency {
                first_mnemonic,
                second_mnemonic,
                detail,
            } => write!(
                f,
                "flag/carry dependency between `{first_mnemonic}` and `{second_mnemonic}` ({detail})"
            ),
            ScheduleObligation::MemoryAliasing {
                first_mnemonic,
                second_mnemonic,
                detail,
            } => write!(
                f,
                "memory aliasing between `{first_mnemonic}` and `{second_mnemonic}` ({detail})"
            ),
            ScheduleObligation::UnknownMemory {
                first_mnemonic,
                second_mnemonic,
                detail,
            } => write!(
                f,
                "unknown memory dependence between `{first_mnemonic}` and `{second_mnemonic}` ({detail})"
            ),
            ScheduleObligation::ControlFlow { mnemonic } => {
                write!(f, "control flow: `{mnemonic}` cannot be reordered")
            }
            ScheduleObligation::IntermediateStateObservability {
                first_mnemonic,
                second_mnemonic,
                detail,
            } => write!(
                f,
                "intermediate state observability between `{first_mnemonic}` and `{second_mnemonic}` ({detail})"
            ),
            ScheduleObligation::UnsupportedSemantics { mnemonic } => {
                write!(f, "unsupported semantics: `{mnemonic}`")
            }
        }
    }
}

/// A refusal of the whole slice, carrying the typed obligations that caused it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScheduleRefusal {
    pub obligations: Vec<ScheduleObligation>,
}

impl fmt::Display for ScheduleRefusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.obligations.is_empty() {
            write!(f, "schedule refused")
        } else {
            let rendered: Vec<String> = self.obligations.iter().map(ToString::to_string).collect();
            write!(f, "schedule refused: {}", rendered.join("; "))
        }
    }
}

impl std::error::Error for ScheduleRefusal {}

/// A compact identity for a step in a discharged swap witness.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StepSummary {
    pub mnemonic: String,
    pub operands: Vec<String>,
}

impl StepSummary {
    fn of(step: &Step) -> StepSummary {
        StepSummary {
            mnemonic: step.mnemonic.clone(),
            operands: step.operands.clone(),
        }
    }
}

/// One adjacent swap performed while reaching the canonical order, with the
/// obligation classes that were checked and discharged for that pair.
///
/// `earlier` is the step that moved to the lower position and `later` the step
/// that moved to the higher position (their canonical order).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DischargedSwap {
    pub earlier: StepSummary,
    pub later: StepSummary,
    pub checked: Vec<ScheduleObligationClass>,
}

/// The result of normalising a schedule.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NormalisedSchedule {
    /// The canonical sequence, or the original sequence when an obligation
    /// blocked canonicalisation.
    pub steps: Vec<Step>,
    /// Adjacent swaps whose obligations were discharged (empty when the input
    /// was already canonical or when canonicalisation was blocked).
    pub discharged: Vec<DischargedSwap>,
    /// Obligations that blocked a swap; non-empty means `steps` is the
    /// original order.
    pub obligations: Vec<ScheduleObligation>,
    /// Whether `steps` differs from the input order.
    pub reordered: bool,
}

/// Why a proposed reordering failed validation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ScheduleValidationError {
    /// The proposed sequence is not a permutation of the original.
    MultisetMismatch,
    /// A step has unmodelled semantics.
    UnsupportedSemantics { obligation: ScheduleObligation },
    /// A dependency edge from the original order was inverted or an obligation
    /// was violated.
    ObligationViolated { obligation: ScheduleObligation },
}

impl fmt::Display for ScheduleValidationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ScheduleValidationError::MultisetMismatch => {
                write!(
                    f,
                    "the proposed schedule is not a permutation of the original"
                )
            }
            ScheduleValidationError::UnsupportedSemantics { obligation } => {
                write!(
                    f,
                    "unsupported semantics in proposed schedule: {obligation}"
                )
            }
            ScheduleValidationError::ObligationViolated { obligation } => {
                write!(f, "dependency obligation violated: {obligation}")
            }
        }
    }
}

impl std::error::Error for ScheduleValidationError {}

/// The obligations that prevent swapping `first` followed by `second`.
///
/// Returns an obligation when a step's semantics are unmodelled, when either
/// step is control flow or state-observing, when a flag/carry dependence
/// exists, when memory may alias, or when registers conflict.
pub fn swap_obligations(arch: &str, first: &Step, second: &Step) -> Vec<ScheduleObligation> {
    let arch = normalise_arch(arch);
    let mut obligations = Vec::new();
    let first_profile = match classify(arch, first) {
        Ok(profile) => Some(profile),
        Err(obligation) => {
            obligations.push(obligation);
            None
        }
    };
    let second_profile = match classify(arch, second) {
        Ok(profile) => Some(profile),
        Err(obligation) => {
            obligations.push(obligation);
            None
        }
    };
    if let (Some(first_profile), Some(second_profile)) = (first_profile, second_profile) {
        obligations.extend(pair_obligations(&first_profile, &second_profile));
    }
    obligations
}

/// Normalise a decoded instruction slice into a canonical order.
///
/// The pass is deterministic and architecture-neutral in its core logic.  It
/// reorders only when every pair of steps has no [`ScheduleObligation`]; if any
/// pair reports an obligation, the original order is returned unchanged with
/// the obligation(s) listed in [`NormalisedSchedule::obligations`].  An
/// unmodelled mnemonic or a control-flow instruction refuses the whole slice
/// with [`ScheduleRefusal`].
pub fn normalise_schedule(
    arch: &str,
    steps: &[Step],
) -> Result<NormalisedSchedule, ScheduleRefusal> {
    let arch = normalise_arch(arch);

    // Fail closed before considering any reordering.
    let mut refusal = Vec::new();
    for step in steps {
        match classify(arch, step) {
            Err(obligation) => refusal.push(obligation),
            Ok(profile) => {
                if profile.control_flow {
                    refusal.push(ScheduleObligation::ControlFlow {
                        mnemonic: profile.mnemonic.clone(),
                    });
                }
            }
        }
    }
    if !refusal.is_empty() {
        deduplicate(&mut refusal);
        return Err(ScheduleRefusal {
            obligations: refusal,
        });
    }

    let profiles: Vec<StepProfile> = steps
        .iter()
        .map(|step| classify(arch, step).expect("the fail-closed pre-scan classified every step"))
        .collect();

    let mut obligations = Vec::new();
    for i in 0..steps.len() {
        for j in (i + 1)..steps.len() {
            obligations.extend(pair_obligations(&profiles[i], &profiles[j]));
        }
    }
    if !obligations.is_empty() {
        deduplicate(&mut obligations);
        return Ok(NormalisedSchedule {
            steps: steps.to_vec(),
            discharged: Vec::new(),
            obligations,
            reordered: false,
        });
    }

    // Every pair is independent: sort into the canonical key order and record
    // the adjacent swaps as discharged witnesses.
    let mut target_indices: Vec<usize> = (0..steps.len()).collect();
    target_indices
        .sort_by(|&left, &right| canonical_key(&steps[left]).cmp(&canonical_key(&steps[right])));

    let mut order: Vec<usize> = (0..steps.len()).collect();
    let mut canonical_steps = steps.to_vec();
    let mut discharged = Vec::new();
    for (target_position, &wanted) in target_indices.iter().enumerate() {
        let mut position = order
            .iter()
            .position(|&index| index == wanted)
            .expect("the target permutation contains every step exactly once");
        while position > target_position {
            let left = order[position - 1];
            let right = order[position];
            debug_assert!(pair_obligations(&profiles[left], &profiles[right]).is_empty());
            order.swap(position - 1, position);
            canonical_steps.swap(position - 1, position);
            discharged.push(DischargedSwap {
                earlier: StepSummary::of(&steps[right]),
                later: StepSummary::of(&steps[left]),
                checked: ScheduleObligationClass::all().to_vec(),
            });
            position -= 1;
        }
    }

    let reordered = canonical_steps != steps;
    Ok(NormalisedSchedule {
        steps: canonical_steps,
        discharged,
        obligations: Vec::new(),
        reordered,
    })
}

/// Validate a proposed reordering against the original sequence.
///
/// Checks, in order:
///
/// 1. the proposed sequence has the same multiset of steps (every `Step` field
///    is matched, including duplicates);
/// 2. every step has modelled semantics;
/// 3. every pair that raised a [`ScheduleObligation`] in the original order
///    still appears in the same relative order in the proposed sequence (the
///    dependency-edge / topological-order check), so no obligation is violated.
pub fn validate_reordering(
    arch: &str,
    original: &[Step],
    proposed: &[Step],
) -> Result<(), ScheduleValidationError> {
    let arch = normalise_arch(arch);

    if original.len() != proposed.len() {
        return Err(ScheduleValidationError::MultisetMismatch);
    }

    let mut remaining: BTreeMap<StepIdentity, VecDeque<usize>> = BTreeMap::new();
    for (position, step) in original.iter().enumerate() {
        remaining
            .entry(StepIdentity::of(step))
            .or_default()
            .push_back(position);
    }
    let mut original_at_proposed = vec![0usize; proposed.len()];
    for (position, step) in proposed.iter().enumerate() {
        let identity = StepIdentity::of(step);
        let Some(queue) = remaining.get_mut(&identity) else {
            return Err(ScheduleValidationError::MultisetMismatch);
        };
        let Some(original_position) = queue.pop_front() else {
            return Err(ScheduleValidationError::MultisetMismatch);
        };
        original_at_proposed[position] = original_position;
    }
    if remaining.values().any(|queue| !queue.is_empty()) {
        return Err(ScheduleValidationError::MultisetMismatch);
    }

    let original_profiles: Vec<StepProfile> = original
        .iter()
        .map(|step| match classify(arch, step) {
            Ok(profile) => Ok(profile),
            Err(obligation) => Err(ScheduleValidationError::UnsupportedSemantics { obligation }),
        })
        .collect::<Result<_, _>>()?;
    for step in proposed {
        if let Err(obligation) = classify(arch, step) {
            return Err(ScheduleValidationError::UnsupportedSemantics { obligation });
        }
    }

    // Map the original position to its proposed position.
    let mut proposed_at_original = vec![0usize; original.len()];
    for (proposed_position, &original_position) in original_at_proposed.iter().enumerate() {
        proposed_at_original[original_position] = proposed_position;
    }

    for i in 0..original.len() {
        for j in (i + 1)..original.len() {
            let obligations = pair_obligations(&original_profiles[i], &original_profiles[j]);
            if obligations.is_empty() {
                continue;
            }
            if proposed_at_original[i] > proposed_at_original[j] {
                return Err(ScheduleValidationError::ObligationViolated {
                    obligation: obligations[0].clone(),
                });
            }
        }
    }
    Ok(())
}

fn deduplicate(obligations: &mut Vec<ScheduleObligation>) {
    let mut unique = Vec::new();
    for obligation in obligations.drain(..) {
        if !unique.contains(&obligation) {
            unique.push(obligation);
        }
    }
    *obligations = unique;
}

fn normalise_arch(arch: &str) -> &str {
    if matches!(arch, "x86" | "x86_64" | "x86-64") {
        "x86"
    } else {
        "arm"
    }
}

/// The identity used for multiset and stable-order matching in validation.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
struct StepIdentity {
    index: usize,
    mnemonic: String,
    operands: Vec<String>,
    raw: String,
    address: i64,
}

impl StepIdentity {
    fn of(step: &Step) -> StepIdentity {
        StepIdentity {
            index: step.index,
            mnemonic: step.mnemonic.clone(),
            operands: step.operands.clone(),
            raw: step.raw.clone(),
            address: step.address,
        }
    }
}

/// The canonical ordering key.  Position and program order are excluded so two
/// permutations of the same steps yield the same canonical order; the address
/// is only a last-resort tie-breaker for otherwise identical instructions.
fn canonical_key(step: &Step) -> (String, Vec<String>, String, i64) {
    (
        step.mnemonic.trim().to_ascii_lowercase(),
        step.operands
            .iter()
            .map(|operand| operand.trim().to_ascii_lowercase())
            .collect(),
        step.raw.trim().to_ascii_lowercase(),
        step.address,
    )
}

/// A conservative per-step effect summary derived from the shared semantics.
#[derive(Debug, Clone)]
struct StepProfile {
    mnemonic: String,
    reads: BTreeSet<String>,
    writes: BTreeSet<String>,
    reads_flags: bool,
    writes_flags: bool,
    reads_memory: bool,
    writes_memory: bool,
    implicit_memory: bool,
    control_flow: bool,
    state_observer: bool,
}

impl StepProfile {
    fn touches_memory(&self) -> bool {
        self.reads_memory || self.writes_memory || self.implicit_memory
    }
}

fn classify(arch: &str, step: &Step) -> Result<StepProfile, ScheduleObligation> {
    let effects: InstructionEffects = match instruction_effects(step, arch) {
        Ok(effects) => effects,
        Err(UnsupportedSemantics::Mnemonic(mnemonic)) => {
            return Err(ScheduleObligation::UnsupportedSemantics { mnemonic });
        }
    };
    let mnemonic = canonical_mnemonic(&step.mnemonic, arch);
    let is_lea = mnemonic == "lea";
    let has_explicit_memory = step
        .operands
        .iter()
        .any(|operand| operand_is_memory(operand, arch));
    let writes_memory = effects.writes_memory;
    let reads_memory = !is_lea && has_explicit_memory;
    let implicit_memory = !is_lea && (reads_memory || writes_memory) && !has_explicit_memory;

    let mut reads = BTreeSet::new();
    for operand in &step.operands {
        collect_registers(operand, arch, &mut reads);
    }
    for register in implicit_read_registers(arch, &mnemonic, step) {
        reads.insert(register);
    }

    let writes: BTreeSet<String> = effects.registers.iter().cloned().collect();
    let semantics = if arch == "x86" {
        x86_semantics()
    } else {
        default_semantics()
    };
    let semantic = semantics.get(mnemonic.as_str());
    let writes_flags =
        effects.writes_flags || semantic.map(|entry| entry.writes_carry).unwrap_or(false);
    let reads_flags = reads_flags_for(arch, &mnemonic, semantic);
    let state_observer = is_state_observer(arch, &mnemonic);

    Ok(StepProfile {
        mnemonic,
        reads,
        writes,
        reads_flags,
        writes_flags,
        reads_memory,
        writes_memory,
        implicit_memory,
        control_flow: effects.control_flow,
        state_observer,
    })
}

fn pair_obligations(first: &StepProfile, second: &StepProfile) -> Vec<ScheduleObligation> {
    let mut obligations = Vec::new();
    let first_mnemonic = first.mnemonic.clone();
    let second_mnemonic = second.mnemonic.clone();

    if first.control_flow {
        obligations.push(ScheduleObligation::ControlFlow {
            mnemonic: first_mnemonic.clone(),
        });
    }
    if second.control_flow {
        obligations.push(ScheduleObligation::ControlFlow {
            mnemonic: second_mnemonic.clone(),
        });
    }

    if first.state_observer || second.state_observer {
        obligations.push(ScheduleObligation::IntermediateStateObservability {
            first_mnemonic: first_mnemonic.clone(),
            second_mnemonic: second_mnemonic.clone(),
            detail: format!(
                "state-observing instruction: first={}, second={}",
                first.state_observer, second.state_observer
            ),
        });
    }

    if first.implicit_memory || second.implicit_memory {
        if first.touches_memory() && second.touches_memory() {
            obligations.push(ScheduleObligation::UnknownMemory {
                first_mnemonic: first_mnemonic.clone(),
                second_mnemonic: second_mnemonic.clone(),
                detail: "implicit stack/unknown memory access".to_string(),
            });
        }
    } else if (first.writes_memory && second.touches_memory())
        || (second.writes_memory && first.touches_memory())
    {
        obligations.push(ScheduleObligation::MemoryAliasing {
            first_mnemonic: first_mnemonic.clone(),
            second_mnemonic: second_mnemonic.clone(),
            detail: format!(
                "first writes_memory={}, second writes_memory={}",
                first.writes_memory, second.writes_memory
            ),
        });
    }

    for register in first.writes.intersection(&second.writes) {
        obligations.push(ScheduleObligation::RegisterWriteWriteConflict {
            register: register.clone(),
            first_mnemonic: first_mnemonic.clone(),
            second_mnemonic: second_mnemonic.clone(),
        });
    }
    for register in &first.writes {
        if second.reads.contains(register) {
            obligations.push(ScheduleObligation::RegisterReadWriteConflict {
                register: register.clone(),
                first_mnemonic: first_mnemonic.clone(),
                second_mnemonic: second_mnemonic.clone(),
                first_writes: true,
            });
        }
    }
    for register in &second.writes {
        if first.reads.contains(register) {
            obligations.push(ScheduleObligation::RegisterReadWriteConflict {
                register: register.clone(),
                first_mnemonic: first_mnemonic.clone(),
                second_mnemonic: second_mnemonic.clone(),
                first_writes: false,
            });
        }
    }

    let flag_dependency = (first.writes_flags && (second.reads_flags || second.writes_flags))
        || (second.writes_flags && (first.reads_flags || first.writes_flags));
    if flag_dependency {
        obligations.push(ScheduleObligation::FlagOrCarryDependency {
            first_mnemonic,
            second_mnemonic,
            detail: format!(
                "first reads_flags={} writes_flags={}; second reads_flags={} writes_flags={}",
                first.reads_flags, first.writes_flags, second.reads_flags, second.writes_flags
            ),
        });
    }

    obligations
}

fn operand_is_memory(operand: &str, arch: &str) -> bool {
    let operand = operand.trim();
    if arch == "x86" {
        operand.contains('[') || operand.contains('(')
    } else {
        operand.contains('[')
    }
}

fn collect_registers(operand: &str, arch: &str, out: &mut BTreeSet<String>) {
    let mut token = String::new();
    for character in operand.chars() {
        if character.is_ascii_alphanumeric() || character == '_' {
            token.push(character);
        } else {
            flush_register_token(&mut token, arch, out);
        }
    }
    flush_register_token(&mut token, arch, out);
}

fn flush_register_token(token: &mut String, arch: &str, out: &mut BTreeSet<String>) {
    if token.is_empty() {
        return;
    }
    if let Some(register) = canonical_register(token, arch) {
        out.insert(register);
    }
    token.clear();
}

fn canonical_register(token: &str, arch: &str) -> Option<String> {
    let token = token.trim().trim_start_matches('%').to_ascii_lowercase();
    if arch == "x86" {
        canonical_x86_register(&token)
    } else {
        canonical_arm_register(&token)
    }
}

fn canonical_arm_register(token: &str) -> Option<String> {
    if matches!(token, "sp" | "wsp") {
        return Some("sp".to_string());
    }
    if matches!(token, "xzr" | "wzr") {
        return None;
    }
    let digits = token
        .strip_prefix('x')
        .or_else(|| token.strip_prefix('w'))?;
    if digits.is_empty() || !digits.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    let number: u32 = digits.parse().ok()?;
    (number <= 30).then(|| format!("x{number}"))
}

fn canonical_x86_register(token: &str) -> Option<String> {
    let canonical = match token {
        "rax" | "eax" | "ax" | "al" | "ah" => "rax",
        "rbx" | "ebx" | "bx" | "bl" | "bh" => "rbx",
        "rcx" | "ecx" | "cx" | "cl" | "ch" => "rcx",
        "rdx" | "edx" | "dx" | "dl" | "dh" => "rdx",
        "rsi" | "esi" | "si" | "sil" => "rsi",
        "rdi" | "edi" | "di" | "dil" => "rdi",
        "rbp" | "ebp" | "bp" | "bpl" => "rbp",
        "rsp" | "esp" | "sp" | "spl" => "rsp",
        _ => {
            let rest = token.strip_prefix('r')?;
            let digits: String = rest.chars().take_while(|ch| ch.is_ascii_digit()).collect();
            if digits.is_empty() {
                return None;
            }
            let suffix = rest.get(digits.len()..)?;
            let number: u32 = digits.parse().ok()?;
            if !(8..=15).contains(&number) || !matches!(suffix, "" | "d" | "w" | "b") {
                return None;
            }
            return Some(format!("r{number}"));
        }
    };
    Some(canonical.to_string())
}

fn implicit_read_registers(arch: &str, mnemonic: &str, step: &Step) -> Vec<String> {
    if arch == "x86" {
        match mnemonic {
            "mul" | "div" | "idiv" => vec!["rax".to_string(), "rdx".to_string()],
            "imul" if step.operands.len() <= 1 => vec!["rax".to_string(), "rdx".to_string()],
            "cqo" | "cdq" | "cwd" | "cdqe" | "cwde" | "cbw" => vec!["rax".to_string()],
            "push" | "pop" | "call" | "ret" => vec!["rsp".to_string()],
            _ => Vec::new(),
        }
    } else {
        match mnemonic {
            "bl" | "blr" | "ret" => vec!["x30".to_string()],
            _ => Vec::new(),
        }
    }
}

fn reads_flags_for(
    arch: &str,
    mnemonic: &str,
    semantic: Option<&crate::tools::derive::InstructionSemantics>,
) -> bool {
    if let Some(entry) = semantic {
        if entry.reads_carry || entry.reads_flags {
            return true;
        }
    }
    if arch == "x86" {
        mnemonic.starts_with("cmov")
            || (mnemonic.starts_with("set") && mnemonic.len() > 3)
            || (mnemonic.starts_with('j') && mnemonic != "jmp")
            || matches!(mnemonic, "rcl" | "rcr" | "loop" | "loope" | "loopne")
    } else {
        matches!(
            mnemonic,
            "csel" | "csinc" | "csinv" | "csneg" | "cset" | "csetm" | "cinc" | "cinv" | "cneg"
        ) || mnemonic.starts_with("b.")
    }
}

fn is_state_observer(arch: &str, mnemonic: &str) -> bool {
    if arch == "x86" {
        matches!(
            mnemonic,
            "hlt"
                | "ud2"
                | "pause"
                | "lfence"
                | "sfence"
                | "mfence"
                | "syscall"
                | "sysenter"
                | "sysexit"
                | "sysret"
                | "int"
                | "int3"
                | "into"
                | "iret"
                | "iretq"
                | "rdtsc"
                | "rdtscp"
                | "cpuid"
                | "monitor"
                | "mwait"
                | "endbr32"
                | "endbr64"
        )
    } else {
        matches!(
            mnemonic,
            "yield"
                | "wfe"
                | "wfi"
                | "sev"
                | "dmb"
                | "dsb"
                | "isb"
                | "hint"
                | "brk"
                | "hlt"
                | "svc"
                | "hvc"
                | "smc"
                | "eret"
                | "udf"
        )
    }
}

/// The same width-suffix normalisation as `crate::tools::derive`, duplicated
/// here because the helper there is private.  Only known stems are stripped so
/// an unrecognised spelling cannot be reinterpreted as another instruction.
fn canonical_mnemonic(mnemonic: &str, arch: &str) -> String {
    let mnemonic = mnemonic.trim().to_ascii_lowercase();
    if arch != "x86" {
        return mnemonic;
    }
    let semantics = x86_semantics();
    if semantics.contains_key(mnemonic.as_str()) {
        return mnemonic;
    }
    const WIDTH_SUFFIXED: &[&str] = &[
        "add", "adc", "sub", "sbb", "cmp", "neg", "inc", "dec", "not", "test", "xor", "and", "or",
        "shl", "shr", "sal", "sar", "rol", "ror", "mov", "movzx", "movsx", "movsxd", "lea", "mul",
        "imul", "div", "idiv", "mulx", "push", "pop", "call", "ret", "jmp", "nop", "syscall",
    ];
    for suffix in ['b', 'w', 'l', 'q'] {
        if let Some(stem) = mnemonic.strip_suffix(suffix) {
            if semantics.contains_key(stem) || WIDTH_SUFFIXED.contains(&stem) {
                return stem.to_string();
            }
        }
    }
    mnemonic
}

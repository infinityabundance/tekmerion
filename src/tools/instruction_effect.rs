//! The instruction-effect model shared by the structure classifier and the
//! arithmetic derivation (T11.89.16).
//!
//! Two copies of a conservative `preserves_flags` predicate lived in
//! `emit::shape` and `arith_derive::sum`.  They named the same x86-64
//! instructions that never write the condition flags.  This module is the one
//! implementation: a typed [`InstructionEffect`] for the recognised mnemonics,
//! the [`preserves_flags`] predicate built on it, and [`reaching_flag_definition`],
//! which finds the last flag definition before a conditional branch.
//!
//! The model is deliberately *conservative*.  It recognises only mnemonics that
//! never write the flags on x86-64.  An unknown mnemonic has no effect entry and
//! therefore does not preserve the flags, so a backward scan stops there and the
//! caller keeps its existing refusal.  The recognised set is fixed: `mov`,
//! `movabs`, `movzx`, `movsx`, `movsxd`, `lea`, `nop`, `endbr64`, `push`, `pop`,
//! `pushq`, `popq`, and every `cmov*`.  It is not keyed on a register, a routine
//! or a schema.
//!
//! Non-x86 instruction sets are not modelled: [`effect`] returns `None` for any
//! other `arch`, so [`preserves_flags`] is `false` there.  The ARM callers never
//! consult this predicate; they read an explicit `cbz`/`cbnz` operand instead.
//!
//! [`reaching_flag_definitions`] is the CFG-aware form of the same question:
//! it walks the decoded control-flow graph backwards from a branch and returns,
//! for each flag the branch condition reads, the instruction(s) that define it.
//! It does not assume the definition is adjacent to the branch.  The per-flag
//! write test uses the authoritative x86 flag model in
//! [`crate::tools::arith_derive`]; an instruction outside that model is a
//! possible writer of every flag, so an unknown instruction still stops the
//! scan.

use crate::tools::arith_derive::{x86_flag_model, ConditionCode, FlagId};
use crate::tools::cfg::Cfg;
use crate::tools::derive::Step;
use std::collections::BTreeSet;

/// The effect of one recognised instruction on the condition flags, memory and
/// registers.
///
/// The memory fields describe the operand form (a decoded operand that names a
/// memory reference).  `writes_register` excludes the stack-pointer side effect
/// of `push`/`pop`, which is reported as a memory write/read here.  Only
/// `writes_flags` decides [`preserves_flags`]; the other fields complete the
/// typed description of the instruction.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) struct InstructionEffect {
    pub reads_flags: bool,
    pub writes_flags: bool,
    pub reads_memory: bool,
    pub writes_memory: bool,
    pub writes_register: bool,
}

impl InstructionEffect {
    /// Whether the instruction leaves the condition flags unchanged.
    pub(crate) fn preserves_flags(self) -> bool {
        !self.writes_flags
    }
}

/// The effect of `step` on x86-64, or `None` when the mnemonic is not in the
/// conservative set.  `None` means "not modelled", which the backward scan
/// treats as a possible flag writer: unknown instructions stop the scan.
pub(crate) fn effect(step: &Step, arch: &str) -> Option<InstructionEffect> {
    if arch != "x86" {
        return None;
    }
    let mnemonic = step.mnemonic.as_str();
    // x86 operands keep their brackets, so memory traffic is visible in the
    // decoded operand tokens (`qword ptr [rsi+r8*8]`).
    let dest_memory = step
        .operands
        .first()
        .map(|operand| operand.contains('['))
        .unwrap_or(false);
    let source_memory = step
        .operands
        .iter()
        .skip(1)
        .any(|operand| operand.contains('['));
    let any_memory = dest_memory || source_memory;

    if mnemonic.starts_with("cmov") {
        return Some(InstructionEffect {
            reads_flags: true,
            writes_flags: false,
            reads_memory: source_memory,
            writes_memory: false,
            writes_register: !dest_memory,
        });
    }
    match mnemonic {
        "mov" | "movabs" => Some(InstructionEffect {
            reads_flags: false,
            writes_flags: false,
            reads_memory: source_memory,
            writes_memory: dest_memory,
            writes_register: !dest_memory,
        }),
        "movzx" | "movsx" | "movsxd" => Some(InstructionEffect {
            reads_flags: false,
            writes_flags: false,
            reads_memory: source_memory,
            writes_memory: false,
            writes_register: true,
        }),
        // `lea [base + index*scale + disp]` computes an address: no memory
        // access, no flags, writes the destination register.
        "lea" => Some(InstructionEffect {
            reads_flags: false,
            writes_flags: false,
            reads_memory: false,
            writes_memory: false,
            writes_register: true,
        }),
        "nop" | "endbr64" => Some(InstructionEffect::default()),
        "push" | "pushq" => Some(InstructionEffect {
            reads_flags: false,
            writes_flags: false,
            reads_memory: any_memory,
            writes_memory: true,
            writes_register: false,
        }),
        "pop" | "popq" => Some(InstructionEffect {
            reads_flags: false,
            writes_flags: false,
            reads_memory: true,
            writes_memory: dest_memory,
            writes_register: !dest_memory,
        }),
        _ => None,
    }
}

/// Whether `step` is known **not** to write the condition flags, so a
/// conditional branch after it still tests the last flag-setting instruction.
///
/// The list is deliberately conservative: only instructions that never write
/// the flags are recognised, so an unknown mnemonic (no [`effect`] entry) stops
/// the backward scan.  A scheduler may move such an instruction between a `cmp`
/// and its branch; the branch still belongs to the `cmp`.
pub(crate) fn preserves_flags(step: &Step, arch: &str) -> bool {
    effect(step, arch)
        .map(InstructionEffect::preserves_flags)
        .unwrap_or(false)
}

/// The index of the last instruction before `tail` that may write the condition
/// flags, scanning back over [`preserves_flags`] instructions.
///
/// The scan covers `head..tail`, excluding the branch at `tail`.  Any
/// instruction not known to preserve the flags ends the scan, *including* an
/// instruction the model does not recognise: an unknown mnemonic is never
/// assumed to leave the flags intact, so the caller's conservative refusal is
/// preserved.
pub(crate) fn reaching_flag_writer(
    steps: &[Step],
    head: usize,
    tail: usize,
    arch: &str,
) -> Option<usize> {
    (head..tail)
        .rev()
        .find(|&index| !preserves_flags(&steps[index], arch))
}

/// Whether `mnemonic` writes no general register through its first operand
/// (a compare, test, store, branch, call or return).
fn first_operand_is_read_only(mnemonic: &str) -> bool {
    let mnemonic = mnemonic.trim().to_ascii_lowercase();
    mnemonic.starts_with("cmp")
        || mnemonic.starts_with("test")
        || matches!(
            mnemonic.as_str(),
            "cmn"
                | "tst"
                | "push"
                | "pushq"
                | "ret"
                | "retq"
                | "call"
                | "jmp"
                | "b"
                | "loop"
                | "cbz"
                | "cbnz"
                | "tbz"
                | "tbnz"
        )
        || mnemonic.starts_with("b.")
        || (mnemonic.starts_with('j') && mnemonic != "jmp")
}

/// The destination register token of `step`, if its first operand is one.
fn destination_token(step: &Step) -> Option<&str> {
    if first_operand_is_read_only(&step.mnemonic) {
        return None;
    }
    let dest = step.operands.first()?.trim();
    // A memory reference (`mov [rsi],rax`) is not a register destination.
    if dest.contains('[') {
        return None;
    }
    Some(dest.trim_start_matches('%'))
}

/// The SSA/state version of one operand token at a definition point: the
/// number of earlier instructions that write the same token as their
/// destination.  A register token therefore names the value the definition
/// consumed, not a later value written between the definition and the branch.
fn operand_version(steps: &[Step], index: usize, operand: &str) -> usize {
    let operand = operand.trim().trim_start_matches('%');
    steps[..index]
        .iter()
        .filter(|prior| {
            destination_token(prior)
                .map(|dest| dest.eq_ignore_ascii_case(operand))
                .unwrap_or(false)
        })
        .count()
}

/// The flag definition a conditional branch reads.
///
/// `index` is the step that last wrote (or may have written) the flags before
/// the branch.  `operands_at_comparison` are the operand tokens as decoded on
/// that step -- the *definition* point -- and `operand_versions` names their
/// SSA/state version there.
///
/// **These are not the operand tokens at the branch.**  A flag-preserving
/// instruction between the definition and the branch (for example
/// `mov r10,rbx`) can overwrite a register, so reading that register at the
/// branch would yield a later SSA version than the one the flags were computed
/// from.  The branch predicate must use `operands_at_comparison` and
/// `operand_versions`, which are resolved at `index`, not at the branch.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ReachingFlagDefinition {
    /// Index in `steps` of the flag-writing (or unmodelled) instruction.
    pub index: usize,
    /// The mnemonic of that instruction.
    pub mnemonic: String,
    /// The operand tokens as decoded at the comparison, i.e. at `index`.
    pub operands_at_comparison: Vec<String>,
    /// The SSA/state version of each operand in `operands_at_comparison`,
    /// counted at `index` (see [`operand_version`]).
    pub operand_versions: Vec<usize>,
}

/// The definition record for the instruction at `index`.
fn definition_at(steps: &[Step], index: usize) -> ReachingFlagDefinition {
    let step = &steps[index];
    ReachingFlagDefinition {
        index,
        mnemonic: step.mnemonic.clone(),
        operands_at_comparison: step.operands.clone(),
        operand_versions: step
            .operands
            .iter()
            .map(|operand| operand_version(steps, index, operand))
            .collect(),
    }
}

/// Locate the flag definition a branch at `tail` reads, together with the
/// operand tokens at the comparison point (see [`ReachingFlagDefinition`] for
/// why those tokens, not branch-time values, are the ones to use).
///
/// This is the straight-line scan.  [`reaching_flag_definition_in_cfg`] adds
/// the CFG-aware walk and falls back to this scan when the graph cannot name a
/// single definition.
pub(crate) fn reaching_flag_definition(
    steps: &[Step],
    head: usize,
    tail: usize,
    arch: &str,
) -> Option<ReachingFlagDefinition> {
    let index = reaching_flag_writer(steps, head, tail, arch)?;
    Some(definition_at(steps, index))
}

/// Whether `step` writes `flag`, conservatively.
///
/// An instruction the conservative model already knows preserves the flags (the
/// [`effect`] set) writes nothing.  Otherwise the authoritative x86 flag model
/// decides per flag; an instruction outside that model is a possible writer of
/// every flag, which keeps the "unknown instructions stop the scan" refusal.
/// Non-x86 sets are not modelled, so every non-preserving instruction there is
/// a possible writer of every flag.
fn writes_flag(step: &Step, flag: FlagId, arch: &str) -> bool {
    if preserves_flags(step, arch) {
        return false;
    }
    if arch == "x86" {
        match x86_flag_model(&step.mnemonic, &step.operands) {
            Ok(model) => model.effect(flag).is_written(),
            Err(_) => true,
        }
    } else {
        true
    }
}

/// The step indices that define `flag` on some backward CFG path from
/// `branch`, scanning each block from its terminator to its leader and then
/// following every predecessor edge.
fn reaching_writers_for_flag(
    steps: &[Step],
    cfg: &Cfg,
    branch: usize,
    flag: FlagId,
    arch: &str,
) -> Vec<usize> {
    let mut writers: BTreeSet<usize> = BTreeSet::new();
    let mut seen: BTreeSet<(usize, usize)> = BTreeSet::new();
    // Each work item is `(block, exclusive upper bound)`.  The branch's own
    // block is scanned only up to the branch; a predecessor block is scanned
    // in full, because its terminator executes before the edge is taken.
    let mut work = vec![(cfg.block_of_step(branch), branch)];
    while let Some((block_id, upper)) = work.pop() {
        if !seen.insert((block_id, upper)) {
            continue;
        }
        let block = &cfg.blocks[block_id];
        let mut found = false;
        let mut index = upper.min(block.end);
        while index > block.start {
            index -= 1;
            if writes_flag(&steps[index], flag, arch) {
                writers.insert(index);
                found = true;
                break;
            }
        }
        if found {
            continue;
        }
        for &pred in &block.preds {
            work.push((pred, cfg.blocks[pred].end));
        }
    }
    writers.into_iter().collect()
}

/// One flag read by a branch and the instruction indices that define it on the
/// backward CFG paths.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct FlagReachingDefinition {
    /// The flag the branch condition reads.
    pub flag: FlagId,
    /// Every step index that writes `flag` on some path to the branch, sorted.
    /// More than one index means the paths disagree; the definition is not
    /// single-valued.
    pub indices: Vec<usize>,
}

/// The definitions of every flag a conditional branch reads, found by walking
/// the decoded CFG backwards.  Unlike [`reaching_flag_definition`], this does
/// not assume the definition is adjacent: it crosses block boundaries along
/// predecessor edges.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ReachingFlagDefinitions {
    /// One entry per flag in the branch condition's read set.
    pub flags: Vec<FlagReachingDefinition>,
}

impl ReachingFlagDefinitions {
    /// The single instruction that defines every flag the branch reads.
    ///
    /// `None` when a flag has no found writer or when the paths resolve to
    /// different instructions: in that case the caller's conservative fallback
    /// applies, never a guessed definition.
    pub(crate) fn unique_definition(&self, steps: &[Step]) -> Option<ReachingFlagDefinition> {
        let mut chosen: Option<usize> = None;
        for flag in &self.flags {
            let index = match flag.indices.as_slice() {
                [only] => *only,
                _ => return None,
            };
            match chosen {
                None => chosen = Some(index),
                Some(previous) if previous == index => {}
                Some(_) => return None,
            }
        }
        Some(definition_at(steps, chosen?))
    }
}

/// The flag definitions a conditional branch at `branch` reads, walking the
/// decoded control-flow graph backwards through the intervening blocks.
///
/// Returns `None` when `branch` is not a conditional branch the flag model
/// recognises, or when it is out of range.
pub(crate) fn reaching_flag_definitions(
    steps: &[Step],
    cfg: &Cfg,
    branch: usize,
    arch: &str,
) -> Option<ReachingFlagDefinitions> {
    let condition = ConditionCode::from_mnemonic(&steps.get(branch)?.mnemonic)?;
    let flags = condition
        .reads()
        .iter()
        .map(|&flag| FlagReachingDefinition {
            flag,
            indices: reaching_writers_for_flag(steps, cfg, branch, flag, arch),
        })
        .collect();
    Some(ReachingFlagDefinitions { flags })
}

/// The single flag definition a branch at `branch` reads, using the CFG-aware
/// walk and falling back to the straight-line scan over `head..branch` when the
/// graph does not name exactly one definition.
///
/// The fallback preserves the callers' existing conservative behaviour: it can
/// only ever report a step the backward scan reaches, and an unknown
/// instruction still stops it.
pub(crate) fn reaching_flag_definition_in_cfg(
    steps: &[Step],
    cfg: &Cfg,
    branch: usize,
    head: usize,
    arch: &str,
) -> Option<ReachingFlagDefinition> {
    reaching_flag_definitions(steps, cfg, branch, arch)
        .and_then(|definitions| definitions.unique_definition(steps))
        .or_else(|| reaching_flag_definition(steps, head, branch, arch))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn step(mnemonic: &str, operands: &[&str]) -> Step {
        Step::new(
            1,
            mnemonic,
            operands.iter().map(|operand| operand.to_string()).collect(),
        )
    }

    #[test]
    fn the_conservative_x86_set_preserves_flags_and_unknowns_do_not() {
        for mnemonic in [
            "mov", "movabs", "movzx", "movsx", "movsxd", "lea", "nop", "endbr64", "push", "pop",
            "pushq", "popq", "cmove", "cmovne",
        ] {
            assert!(
                preserves_flags(&step(mnemonic, &[]), "x86"),
                "{mnemonic} preserves the flags"
            );
        }
        for mnemonic in ["add", "sub", "cmp", "test", "xor", "inc", "adc", "mystery"] {
            assert!(
                !preserves_flags(&step(mnemonic, &[]), "x86"),
                "{mnemonic} must not be treated as flag-preserving"
            );
        }
        // The model is x86-64 only; ARM instructions are not assumed to preserve
        // or write the flags here (the ARM callers never consult this).
        assert!(!preserves_flags(&step("mov", &["x0", "x1"]), "arm"));
    }

    #[test]
    fn an_unknown_mnemonic_stops_the_scan() {
        let steps = vec![
            step("cmp", &["r10", "rdi"]),
            step("mystery", &[]),
            step("jb", &["0x0"]),
        ];
        assert_eq!(
            reaching_flag_writer(&steps, 0, 2, "x86"),
            Some(1),
            "the unknown instruction, not the cmp, is the last possible writer"
        );
        let definition = reaching_flag_definition(&steps, 0, 2, "x86").expect("a writer is found");
        assert_eq!(definition.mnemonic, "mystery");
    }

    #[test]
    fn a_reordered_mov_between_compare_and_branch_finds_the_compare() {
        let steps = vec![
            step("cmp", &["r10", "rdi"]),
            step("mov", &["r14", "r15"]),
            step("jb", &["0x0"]),
        ];
        let definition =
            reaching_flag_definition(&steps, 0, 2, "x86").expect("the cmp is found past the mov");
        assert_eq!(definition.index, 0);
        assert_eq!(definition.mnemonic, "cmp");
        assert_eq!(definition.operands_at_comparison, ["r10", "rdi"]);
    }

    #[test]
    fn a_flag_writing_add_is_not_skipped() {
        let steps = vec![
            step("cmp", &["r10", "rdi"]),
            step("add", &["r10", "0x8"]),
            step("jb", &["0x0"]),
        ];
        let definition = reaching_flag_definition(&steps, 0, 2, "x86").expect("a writer is found");
        assert_eq!(
            definition.index, 1,
            "the add writes the flags and must not be skipped"
        );
        assert_eq!(definition.mnemonic, "add");
        assert_eq!(definition.operands_at_comparison, ["r10", "0x8"]);
        assert!(!preserves_flags(&steps[1], "x86"));
    }

    #[test]
    fn a_lea_between_compare_and_branch_finds_the_compare() {
        let steps = vec![
            step("cmp", &["r10", "rdi"]),
            step("lea", &["r12", "[rcx+rax*8]"]),
            step("jb", &["0x0"]),
        ];
        let definition =
            reaching_flag_definition(&steps, 0, 2, "x86").expect("the cmp is found past the lea");
        assert_eq!(definition.index, 0);
        assert_eq!(definition.mnemonic, "cmp");
        assert_eq!(definition.operands_at_comparison, ["r10", "rdi"]);
    }

    #[test]
    fn operands_are_the_comparison_values_not_the_branch_values() {
        // `mov r10,rbx` redefines `r10` between the compare and the branch, so
        // `r10` at the branch is a later SSA version than the one the flags were
        // computed from.  The definition's operand tokens are the compare's, at
        // the comparison point.
        let steps = vec![
            step("cmp", &["r10", "rdi"]),
            step("mov", &["r10", "rbx"]),
            step("jb", &["0x0"]),
        ];
        let definition = reaching_flag_definition(&steps, 0, 2, "x86").expect("the cmp is found");
        assert_eq!(definition.index, 0);
        assert_eq!(definition.mnemonic, "cmp");
        assert_eq!(
            definition.operands_at_comparison,
            ["r10", "rdi"],
            "the branch tests the compare's operands, not the post-mov values"
        );
        // The same register token `r10` names a different SSA version at the
        // branch because the `mov` rewrites it in the gap.
        assert_eq!(steps[0].operands[0], "r10");
        assert_eq!(steps[1].operands[0], "r10");
        assert_eq!(steps[1].mnemonic, "mov");
        assert!(preserves_flags(&steps[1], "x86"));
    }

    /// A step at an explicit address, so the CFG builder can resolve branch
    /// targets (x86 raw targets are trimmed by `X86_TRIM_BYTES = 4`).
    fn addressed(index: usize, address: i64, mnemonic: &str, operands: &[&str]) -> Step {
        let mut step = Step::new(
            index,
            mnemonic,
            operands.iter().map(|operand| operand.to_string()).collect(),
        );
        step.address = address;
        step
    }

    #[test]
    fn the_cfg_scan_agrees_with_the_straight_line_scan_on_existing_shapes() {
        // (a) Consolidation is behaviour-preserving: on the straight-line shapes
        // the callers already handled, the CFG-aware lookup names the same
        // definition as the old scan.
        let shapes: [&[(&str, &[&str])]; 5] = [
            &[
                ("cmp", &["r10", "rdi"]),
                ("mov", &["r14", "r15"]),
                ("jb", &["0x4"]),
            ],
            &[
                ("cmp", &["r10", "rdi"]),
                ("lea", &["r12", "[rcx+rax*8]"]),
                ("jb", &["0x4"]),
            ],
            &[
                ("cmp", &["r10", "rdi"]),
                ("add", &["r10", "0x8"]),
                ("jb", &["0x4"]),
            ],
            &[("cmp", &["r10", "rdi"]), ("mystery", &[]), ("jb", &["0x4"])],
            &[("dec", &["rdi"]), ("jne", &["0x4"])],
        ];
        for shape in shapes {
            let steps: Vec<Step> = shape
                .iter()
                .enumerate()
                .map(|(i, (mnemonic, operands))| addressed(i, (i as i64) * 4, mnemonic, operands))
                .collect();
            let cfg = crate::tools::cfg::build(&steps, "x86");
            let branch = steps.len() - 1;
            let linear = reaching_flag_definition(&steps, 0, branch, "x86");
            let with_cfg = reaching_flag_definition_in_cfg(&steps, &cfg, branch, 0, "x86");
            assert_eq!(with_cfg, linear, "shape {shape:?}");
        }
    }

    #[test]
    fn a_flag_preserving_instruction_in_an_intervening_block_finds_the_compare() {
        // (b) Positive control with the compare and the branch in different
        // blocks: `cmp; jmp L; mov; L: jb`.  The `mov` block is between the
        // compare block and the branch block.
        let steps = vec![
            addressed(0, 0, "cmp", &["r10", "rdi"]),
            addressed(1, 4, "jmp", &["0x10"]),
            addressed(2, 8, "mov", &["r14", "r15"]),
            addressed(3, 12, "jb", &["0x4"]),
        ];
        let cfg = crate::tools::cfg::build(&steps, "x86");
        let definitions =
            reaching_flag_definitions(&steps, &cfg, 3, "x86").expect("jb is a known condition");
        assert_eq!(definitions.flags.len(), 1);
        assert_eq!(definitions.flags[0].flag, FlagId::Cf);
        assert_eq!(
            definitions.flags[0].indices,
            [0],
            "the compare remains the CF definition across the intervening block"
        );
        let definition = reaching_flag_definition_in_cfg(&steps, &cfg, 3, 0, "x86")
            .expect("a definition is found");
        assert_eq!(definition.index, 0);
        assert_eq!(definition.mnemonic, "cmp");
        assert_eq!(definition.operands_at_comparison, ["r10", "rdi"]);
    }

    #[test]
    fn a_flag_clobber_in_an_intervening_block_stops_the_scan() {
        // (c) Negative control: `cmp; jmp L; add; L: jb`.  The two backward
        // paths disagree, so no single definition is named and the conservative
        // fallback stops at the `add` rather than reaching the `cmp`.
        let steps = vec![
            addressed(0, 0, "cmp", &["r10", "rdi"]),
            addressed(1, 4, "jmp", &["0x10"]),
            addressed(2, 8, "add", &["r10", "0x8"]),
            addressed(3, 12, "jb", &["0x4"]),
        ];
        let cfg = crate::tools::cfg::build(&steps, "x86");
        let definitions =
            reaching_flag_definitions(&steps, &cfg, 3, "x86").expect("jb is a known condition");
        assert_eq!(
            definitions.flags[0].indices,
            [0, 2],
            "both backward paths contribute a CF definition"
        );
        assert!(
            definitions.unique_definition(&steps).is_none(),
            "the paths disagree, so there is no single definition"
        );
        let definition = reaching_flag_definition_in_cfg(&steps, &cfg, 3, 0, "x86")
            .expect("the fallback stops at the add");
        assert_eq!(definition.index, 2);
        assert_eq!(definition.mnemonic, "add");
    }

    #[test]
    fn a_redefined_operand_keeps_the_comparison_version_not_the_branch_version() {
        // (d) Reordered flag dependency: the compare's operands are modified in
        // an intervening block after the compare.  The definition must name the
        // versions at the comparison, not at the branch.
        let steps = vec![
            addressed(0, 0, "cmp", &["r10", "rdi"]),
            addressed(1, 4, "jmp", &["0x10"]),
            addressed(2, 8, "mov", &["r10", "rbx"]),
            addressed(3, 12, "jb", &["0x4"]),
        ];
        let cfg = crate::tools::cfg::build(&steps, "x86");
        let definition = reaching_flag_definition_in_cfg(&steps, &cfg, 3, 0, "x86")
            .expect("the compare is found");
        assert_eq!(definition.index, 0);
        assert_eq!(definition.mnemonic, "cmp");
        assert_eq!(definition.operands_at_comparison, ["r10", "rdi"]);
        assert_eq!(
            definition.operand_versions,
            [0, 0],
            "r10/rdi at the comparison are their entry versions"
        );
        // At the branch, `r10` has been rewritten once, so its branch-time
        // version is 1.  The branch predicate must use version 0.
        assert_eq!(operand_version(&steps, 3, "r10"), 1);
        assert_ne!(
            definition.operand_versions[0],
            operand_version(&steps, 3, "r10")
        );
    }

    #[test]
    fn per_flag_definitions_follow_the_branch_condition() {
        // A `jb` reads only CF, which `inc` leaves alone; a `jne` reads ZF,
        // which `inc` writes.  The CFG walk names the compare for `jb` and the
        // `inc` for `jne`.
        let with = |branch: &str| {
            let steps = vec![
                addressed(0, 0, "cmp", &["r10", "rdi"]),
                addressed(1, 4, "inc", &["r10"]),
                addressed(2, 8, branch, &["0x4"]),
            ];
            let cfg = crate::tools::cfg::build(&steps, "x86");
            let definitions = reaching_flag_definitions(&steps, &cfg, 2, "x86")
                .expect("a known conditional branch");
            definitions
                .flags
                .iter()
                .map(|flag| (flag.flag, flag.indices.clone()))
                .collect::<Vec<_>>()
        };
        assert_eq!(with("jb"), vec![(FlagId::Cf, vec![0])]);
        assert_eq!(with("jne"), vec![(FlagId::Zf, vec![1])]);
    }

    #[test]
    fn the_typed_effect_names_flags_memory_and_register() {
        let load =
            effect(&step("mov", &["rax", "qword ptr [rsi]"]), "x86").expect("mov is modelled");
        assert!(load.reads_memory && !load.writes_memory);
        assert!(load.writes_register && !load.writes_flags && !load.reads_flags);

        let store =
            effect(&step("mov", &["qword ptr [rsi]", "rax"]), "x86").expect("mov is modelled");
        assert!(store.writes_memory && !store.writes_register);

        let cmov = effect(&step("cmovne", &["rax", "rbx"]), "x86").expect("cmov is modelled");
        assert!(cmov.reads_flags && !cmov.writes_flags && cmov.writes_register);

        let push = effect(&step("push", &["rbx"]), "x86").expect("push is modelled");
        assert!(push.writes_memory && !push.writes_register);

        let pop = effect(&step("pop", &["rbx"]), "x86").expect("pop is modelled");
        assert!(pop.reads_memory && pop.writes_register);

        let nop = effect(&step("nop", &[]), "x86").expect("nop is modelled");
        assert_eq!(nop, InstructionEffect::default());

        assert!(effect(&step("cmp", &["r10", "rdi"]), "x86").is_none());
        assert!(effect(&step("mov", &["x0", "x1"]), "arm").is_none());
    }
}

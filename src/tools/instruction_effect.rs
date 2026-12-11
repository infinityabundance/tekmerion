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

use crate::tools::derive::Step;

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

/// The flag definition a conditional branch reads.
///
/// `index` is the step that last wrote (or may have written) the flags before
/// the branch.  `operands_at_comparison` are the operand tokens as decoded on
/// that step -- the *definition* point.
///
/// **These are not the operand tokens at the branch.**  A flag-preserving
/// instruction between the definition and the branch (for example
/// `mov r10,rbx`) can overwrite a register, so reading that register at the
/// branch would yield a later SSA version than the one the flags were computed
/// from.  The branch predicate must use `operands_at_comparison`, and must
/// resolve any SSA version at `index`, not at the branch.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ReachingFlagDefinition {
    /// Index in `steps` of the flag-writing (or unmodelled) instruction.
    pub index: usize,
    /// The mnemonic of that instruction.
    pub mnemonic: String,
    /// The operand tokens as decoded at the comparison, i.e. at `index`.
    pub operands_at_comparison: Vec<String>,
}

/// Locate the flag definition a branch at `tail` reads, together with the
/// operand tokens at the comparison point (see [`ReachingFlagDefinition`] for
/// why those tokens, not branch-time values, are the ones to use).
pub(crate) fn reaching_flag_definition(
    steps: &[Step],
    head: usize,
    tail: usize,
    arch: &str,
) -> Option<ReachingFlagDefinition> {
    let index = reaching_flag_writer(steps, head, tail, arch)?;
    let step = &steps[index];
    Some(ReachingFlagDefinition {
        index,
        mnemonic: step.mnemonic.clone(),
        operands_at_comparison: step.operands.clone(),
    })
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

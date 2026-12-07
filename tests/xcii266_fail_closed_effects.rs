//! XCII.266 (T11.50.1) — typed instruction effects and fail-closed semantics.
//!
//! `instruction_effects` returns a typed [`InstructionEffects`] for a modelled
//! mnemonic and [`UnsupportedSemantics::Mnemonic`] for an unmodelled one.  An
//! unknown instruction is therefore never confused with an instruction that
//! provably writes nothing.
//!
//! These tests pin the helper directly on constructed steps.  Register names are
//! canonical: AArch64 `wN` -> `xN`, x86 32/16/8-bit aliases -> their 64-bit
//! register.

use tekmerion::tools::derive::{
    instruction_effects, written_registers, InstructionEffects, Step, UnsupportedSemantics,
};

fn step(mnemonic: &str, operands: &[&str]) -> Step {
    Step::new(
        1,
        mnemonic,
        operands.iter().map(|operand| operand.to_string()).collect(),
    )
}

fn effects(mnemonic: &str, operands: &[&str], arch: &str) -> InstructionEffects {
    instruction_effects(&step(mnemonic, operands), arch).expect("mnemonic is modelled")
}

#[test]
fn unknown_mnemonic_is_an_error_not_an_empty_effect() {
    let error = instruction_effects(&step("frobnicate", &["x0", "x1"]), "arm")
        .expect_err("an unmodelled mnemonic must not produce an empty effect");
    match error {
        UnsupportedSemantics::Mnemonic(mnemonic) => assert_eq!(mnemonic, "frobnicate"),
    }
    // The thin wrapper propagates the same failure.
    assert!(written_registers(&step("frobnicate", &[]), "arm").is_err());
}

#[test]
fn known_instruction_with_no_effects_is_ok_empty() {
    let effects = effects("nop", &[], "arm");
    assert_eq!(effects, InstructionEffects::default());
}

#[test]
fn x86_pop_writes_the_register_and_rsp() {
    let effects = effects("popq", &["%rbx"], "x86");
    assert_eq!(effects.registers, vec!["rbx", "rsp"]);
    assert!(effects.writes_memory, "pop reads the stack");
}

#[test]
fn x86_push_and_ret_write_only_rsp() {
    let push = effects("pushq", &["%rax"], "x86");
    assert_eq!(push.registers, vec!["rsp"]);
    assert!(push.writes_memory);

    let ret = effects("ret", &[], "x86");
    assert_eq!(ret.registers, vec!["rsp"]);
    assert!(ret.control_flow);
}

#[test]
fn x86_conditional_branch_is_control_flow_without_registers() {
    let effects = effects("je", &["0x10"], "x86");
    assert!(effects.control_flow);
    assert!(effects.registers.is_empty());
}

#[test]
fn arm_load_with_post_index_writeback_names_destination_and_base() {
    let effects = effects("ldr", &["x0", "[x1]", "#8"], "arm");
    assert_eq!(effects.registers, vec!["x0", "x1"]);
    assert!(!effects.writes_memory);
}

#[test]
fn arm_load_with_pre_index_writeback_names_destination_and_base() {
    let effects = effects("ldr", &["x0", "[x1, #8]!"], "arm");
    assert_eq!(effects.registers, vec!["x0", "x1"]);
}

#[test]
fn arm_pair_store_is_memory_with_writeback_base() {
    // We model writeback for `stp`, so the base register is reported as an
    // architectural register write; the data registers are not.
    let effects = effects("stp", &["x0", "x1", "[x2]", "#16"], "arm");
    assert_eq!(effects.registers, vec!["x2"]);
    assert!(effects.writes_memory);
}

#[test]
fn arm_plain_store_is_memory_with_no_register() {
    let effects = effects("str", &["x6", "[x1, x9, lsl #3]"], "arm");
    assert!(effects.registers.is_empty());
    assert!(effects.writes_memory);
}

#[test]
fn arm_pair_load_writes_both_destinations() {
    let effects = effects("ldp", &["x8", "x9", "[x1]"], "arm");
    assert_eq!(effects.registers, vec!["x8", "x9"]);
}

#[test]
fn arm_register_aliases_canonicalise_to_x_names() {
    let effects = effects("mov", &["w3", "w4"], "arm");
    assert_eq!(effects.registers, vec!["x3"]);
}

#[test]
fn x86_register_aliases_canonicalise_to_64_bit_names() {
    let effects = effects("movl", &["%ecx", "%eax"], "x86");
    assert_eq!(effects.registers, vec!["rax"]);
}

#[test]
fn arm_flag_only_forms_write_flags_and_no_register() {
    let cmp = effects("cmp", &["x11", "x2"], "arm");
    assert!(cmp.writes_flags);
    assert!(cmp.registers.is_empty());
}

#[test]
fn arm_adds_writes_destination_and_flags() {
    let effects = effects("adds", &["x19", "x19", "x21"], "arm");
    assert_eq!(effects.registers, vec!["x19"]);
    assert!(effects.writes_flags);
}

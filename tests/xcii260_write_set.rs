//! XCII.260 (T11.44.8.2) — the write set comes from the typed semantics.
//!
//! `first_write` used to decide "does this step write the accumulator word?"
//! by comparing `step.operands.first()` to the token.  That is the ARM shape,
//! where the destination is operand 0.  It is wrong for x86 AT&T (destination
//! last), for two-destination loads (`ldp`/`ldnp`), for implicit writes
//! (`mul`/`div` -> RDX:RAX, `push`/`pop` -> RSP) and for stores (which write
//! memory, not a register).
//!
//! These tests pin [`written_registers`] directly on constructed steps, so the
//! helper — not the emitter — is what is measured.  Register names are returned
//! lower-cased and canonical; the caller compares them case-insensitively.  The
//! helper now returns a [`Result`](std::result::Result): an unmodelled mnemonic
//! is an error, never an empty write set (XCII.266).

use tekmerion::tools::derive::{written_registers, Step};

fn step(mnemonic: &str, operands: &[&str]) -> Step {
    Step::new(
        1,
        mnemonic,
        operands.iter().map(|operand| operand.to_string()).collect(),
    )
}

fn written(mnemonic: &str, operands: &[&str], arch: &str) -> Vec<String> {
    written_registers(&step(mnemonic, operands), arch).expect("mnemonic is modelled")
}

#[test]
fn arm_adds_writes_the_destination_operand() {
    assert_eq!(written("adds", &["x19", "x19", "x21"], "arm"), vec!["x19"]);
}

#[test]
fn arm_load_writes_its_destination() {
    assert_eq!(
        written("ldr", &["x8", "[x1, x9, lsl #3]"], "arm"),
        vec!["x8"]
    );
}

#[test]
fn arm_pair_load_writes_both_destinations() {
    assert_eq!(
        written("ldp", &["x8", "x9", "[x1]"], "arm"),
        vec!["x8", "x9"]
    );
}

#[test]
fn arm_store_writes_no_general_register() {
    assert!(written("str", &["x6", "[x1, x9, lsl #3]"], "arm").is_empty());
}

#[test]
fn arm_flag_only_operations_write_no_general_register() {
    assert!(written("cmp", &["x11", "x2"], "arm").is_empty());
    assert!(written("cmn", &["x11", "x2"], "arm").is_empty());
    assert!(written("tst", &["x11", "x2"], "arm").is_empty());
}

#[test]
fn x86_att_add_writes_the_last_operand_not_the_first() {
    let writes = written("addq", &["%r13", "%r14"], "x86");
    assert_eq!(writes, vec!["r14"]);
    assert!(
        !writes.iter().any(|register| register == "r13"),
        "the source r13 must not be reported as written: {writes:?}"
    );
}

#[test]
fn x86_att_memory_read_modify_write_writes_no_register() {
    assert!(written("addq", &["%r13", "(%rsi)"], "x86").is_empty());
}

#[test]
fn x86_implicit_mul_writes_rax_and_rdx() {
    assert_eq!(written("mulq", &["%rcx"], "x86"), vec!["rax", "rdx"]);
}

#[test]
fn x86_att_mov_writes_the_last_operand() {
    assert_eq!(written("movq", &["%r14", "%r13"], "x86"), vec!["r13"]);
}

#[test]
fn x86_att_load_mov_writes_the_register_destination() {
    assert_eq!(written("movq", &["(%rsi)", "%r13"], "x86"), vec!["r13"]);
}

#[test]
fn x86_stack_operations_write_rsp() {
    assert_eq!(written("pushq", &["%rbx"], "x86"), vec!["rsp"]);
    // `pop %rbx` writes RBX as well as RSP (XCII.266 fix 2).
    assert_eq!(written("popq", &["%rbx"], "x86"), vec!["rbx", "rsp"]);
}

//! XCII.364 (T11.61.6 follow-up) — the `p = 0` zero-trip simulation length.
//!
//! The `p = 0` base case of the emitted `madd` candidate simulates the decoded
//! early return and then closes the residue.  XCII.364 established that the
//! close was *not* the blocker: the emitted `[1]` under-simulated x86, leaving
//! the false residual
//!
//! ```text
//! word (pc + 0xd) = word (pc + 0x84)
//! ```
//!
//! after one step, and `ASM_METIS_TAC` then exhausted the 12 GiB cap searching
//! for a proof that does not exist.  The early-return path is
//! `mov`/`xor`/`test`/`je` on x86 (four steps) but a single `cbz` on ARM (one
//! step), because ARM's statement entry *is* the branch.  [`zero_trip_steps`]
//! derives the length from the decoded stream so that ARM keeps emitting `[1]`
//! byte-for-byte while x86 simulates the whole path.
//!
//! These tests pin the derivation on a hand-built slice and on the committed
//! objects; the object tests skip when the s2n-bignum tree is absent.

use std::path::PathBuf;

use tekmerion::tools::derive::Step;
use tekmerion::tools::emit::zero_trip_steps;

fn step(index: usize, address: i64, mnemonic: &str, operands: &[&str]) -> Step {
    Step {
        index,
        mnemonic: mnemonic.to_string(),
        operands: operands.iter().map(|s| s.to_string()).collect(),
        raw: String::new(),
        address,
    }
}

/// `bignum_madd` trimmed (`ENDBR64` dropped): six pushes, then the four-step
/// entry prologue `mov rbp,rdx; xor rax,rax; test rdi,rdi; je Lend`.
fn x86_slice() -> Vec<Step> {
    let mut steps = Vec::new();
    let mut push = |i: usize, addr: i64, reg: &str| {
        steps.push(step(i, addr, "push", &[reg]));
    };
    push(0, 0x0, "rbx");
    push(1, 0x1, "rbp");
    push(2, 0x2, "r12");
    push(3, 0x4, "r13");
    push(4, 0x6, "r14");
    push(5, 0x8, "r15");
    steps.push(step(6, 0xa, "mov", &["rbp", "rdx"]));
    steps.push(step(7, 0xd, "xor", &["rax", "rax"]));
    steps.push(step(8, 0x10, "test", &["rdi", "rdi"]));
    steps.push(step(9, 0x13, "je", &["0x88"]));
    // Loop body (never on the zero-trip path); `jne` would be a *second* branch.
    steps.push(step(10, 0x15, "xor", &["r14", "r14"]));
    steps.push(step(11, 0x18, "xor", &["r13", "r13"]));
    steps.push(step(12, 0x1b, "xor", &["r10", "r10"]));
    steps.push(step(13, 0x1e, "xor", &["r15", "r15"]));
    steps.push(step(14, 0x50, "jne", &["0x50"]));
    steps
}

/// The ARM entry is `cbz p, Lend` at the symbol, so the path is one step.
fn arm_slice() -> Vec<Step> {
    vec![
        step(0, 0x0, "cbz", &["x0", "0x90"]),
        step(1, 0x4, "mov", &["x6", "xzr"]),
        step(2, 0x8, "mov", &["x7", "xzr"]),
        step(3, 0xc, "mov", &["x9", "xzr"]),
        step(4, 0x10, "ldr", &["x8", "[x1, x9, lsl #3]"]),
        step(5, 0x70, "b.ne", &["0x50"]),
    ]
}

/// The exact exposed x86 statement spelling: entry `pc + 0xa`, exit `pc + 0x84`.
const X86_QUERY: &str = "`!p m n z x y a b c pc.\n\
 read RIP s = word(pc + 0xa) /\\\n\
 bignum_from_memory(x,val m) s = a\n\
 ensures x86 (\\s. read RIP s = word (pc + 0x84)) (\\s. T) (MAYCHANGE [])`";

/// ARM statements enter at the symbol (`word pc`), with no `pc +` offset.
const ARM_QUERY: &str = "`!s. ensures arm (\\s. read PC s = word pc) (\\s. T) (MAYCHANGE [])`";

#[test]
fn x86_zero_trip_simulates_the_four_step_early_return() {
    assert_eq!(
        zero_trip_steps("x86", X86_QUERY, &x86_slice()),
        4,
        "x86 enters before `mov`/`xor`/`test`/`je`"
    );
}

#[test]
fn arm_zero_trip_stays_one_step() {
    assert_eq!(
        zero_trip_steps("arm", ARM_QUERY, &arm_slice()),
        1,
        "ARM enters at the `cbz`, so `[1]` is correct and unchanged"
    );
}

/// The derivation stops at the *first* conditional branch: a later `jne`/`b.ne`
/// does not lengthen the zero-trip path.
#[test]
fn the_first_conditional_branch_bounds_the_path() {
    let x86 = x86_slice();
    let first_branch_index = x86.iter().position(|s| s.mnemonic == "je").unwrap();
    assert_eq!(first_branch_index, 9, "the fixture's `je` is step 9");
    assert_eq!(zero_trip_steps("x86", X86_QUERY, &x86), 4);
}

/// A stream with no conditional branch falls back to one step (the previous
/// behaviour) rather than guessing a longer path.
#[test]
fn no_branch_falls_back_to_one() {
    let steps = vec![step(0, 0x0, "mov", &["rax", "rbx"])];
    assert_eq!(zero_trip_steps("x86", X86_QUERY, &steps), 1);
}

fn repo() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

/// The committed x86 object really yields four steps from the statement entry
/// (`0xa`) to the `je` (`0x13`); the ARM object yields one (`cbz` at `0x0`).
#[test]
fn the_committed_objects_agree() {
    let s2n = repo().join(".bench/s2n-bignum");
    let x86_object = s2n.join("x86/generic/bignum_madd.o");
    if !x86_object.is_file() {
        eprintln!("skipping: {} is not present", x86_object.display());
        return;
    }
    let x86 = tekmerion::tools::disasm::disassemble(&x86_object, None, Some("x86"))
        .expect("x86 madd disassembly");
    assert_eq!(zero_trip_steps("x86", X86_QUERY, &x86), 4);

    let arm_object = s2n.join("arm/generic/bignum_madd.o");
    if !arm_object.is_file() {
        eprintln!("skipping: {} is not present", arm_object.display());
        return;
    }
    let arm = tekmerion::tools::disasm::disassemble(&arm_object, None, Some("arm"))
        .expect("arm madd disassembly");
    assert_eq!(zero_trip_steps("arm", ARM_QUERY, &arm), 1);
}

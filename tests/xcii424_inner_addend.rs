//! XCII.424 (T11.71.1b) — the inner accumulator addend is derived from the
//! decoded code shape, not from an ISA name.
//!
//! The `madd` family has two destination-limb shapes:
//!
//! * AArch64 loads the destination limb into an accumulator in the pass
//!   prologue (`ldr x8, [x1, x9, lsl #3]`), so the accumulator relation carries
//!   a memory-read addend;
//! * x86 accumulates only into registers and adds the destination limb at the
//!   store (`add qword ptr [rsi], r13`), so the pass accumulator has no addend.
//!
//! [`derive_inner_addend`] classifies the committed objects from their decoded
//! instruction effects.  These tests pin both shapes; they skip when the
//! s2n-bignum tree is absent.

use std::path::PathBuf;

use tekmerion::tools::arith_derive::{derive_inner_addend, InnerAccumulatorAddend, MemoryFrames};
use tekmerion::tools::derive::Step;
use tekmerion::tools::disasm;

fn repo() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn s2n() -> PathBuf {
    repo().join(".bench/s2n-bignum")
}

/// A whole-stream range: the classification depends on whether any step loads
/// the destination into an accumulator, and whether any step emits the
/// accumulator into the destination limb.  Scanning the whole decoded routine
/// sees exactly those steps.
fn scan(
    steps: &[Step],
    accumulator: &[&str],
    frames: &MemoryFrames,
    arch: &str,
) -> InnerAccumulatorAddend {
    let accumulator: Vec<String> = accumulator.iter().map(|r| r.to_string()).collect();
    derive_inner_addend(
        steps,
        (1, steps.len()),
        (1, 1),
        (1, 1),
        &accumulator,
        frames,
        arch,
    )
    .expect("the decoded shape is recognised")
}

#[test]
fn the_committed_x86_body_accumulates_in_registers_and_stores_at_the_end() {
    let object = s2n().join("x86/generic/bignum_madd.o");
    if !object.is_file() {
        eprintln!("skipping: {} is not present", object.display());
        return;
    }
    let steps = disasm::disassemble(&object, None, Some("x86")).expect("x86 madd disassembly");
    let frames = MemoryFrames::with_destination("rsi")
        .with_source("rcx")
        .with_source("r9");
    assert_eq!(
        scan(&steps, &["r13", "r14", "r15"], &frames, "x86"),
        InnerAccumulatorAddend::StoresAtEnd
    );
    // The decoded evidence: no accumulator register is loaded from memory, and
    // the destination limb is added at the inner-end RMW store.
    for step in &steps {
        let dest = step.operands.first().map(String::as_str).unwrap_or("");
        assert!(
            !(dest == "r13" || dest == "r14" || dest == "r15")
                || !step.operands.iter().any(|o| o.contains('[')),
            "an accumulator is loaded from memory at {step:?}"
        );
    }
    let store = steps
        .iter()
        .find(|step| step.address == 0x67)
        .expect("the destination write at raw 0x6b is trimmed 0x67");
    assert_eq!(store.mnemonic, "add", "{store:?}");
    assert!(
        store.operands.iter().any(|o| o.contains("[rsi]"))
            && store.operands.iter().any(|o| o == "r13"),
        "the store adds the low accumulator into the destination limb: {:?}",
        store.operands
    );
}

#[test]
fn the_committed_arm_body_loads_the_destination_into_the_accumulator() {
    let object = s2n().join("arm/generic/bignum_madd.o");
    if !object.is_file() {
        eprintln!("skipping: {} is not present", object.display());
        return;
    }
    let steps = disasm::disassemble(&object, None, Some("arm")).expect("arm madd disassembly");
    let frames = MemoryFrames::with_destination("x1")
        .with_source("x3")
        .with_source("x5");
    assert_eq!(
        scan(&steps, &["x6", "x7", "x8"], &frames, "arm"),
        InnerAccumulatorAddend::LoadsDestination
    );
    // The decoded evidence: the prologue loads the destination limb into `x8`.
    let loads = steps.iter().any(|step| {
        step.mnemonic == "ldr"
            && step.operands.first().map(String::as_str) == Some("x8")
            && step.operands.iter().any(|o| o.contains('['))
    });
    assert!(loads, "the ARM prologue loads the destination limb into x8");
}

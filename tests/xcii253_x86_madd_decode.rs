//! XCII.253: the x86 `bignum_madd` destination-write shape (decode only).
//!
//! The ARM zero-trip store-conservation close needs a destination store indexed
//! by the outer counter (`str x6, [x1, x9, lsl #3]`).  This test pins the decoded
//! x86 counterpart directly from the committed object: a base-only read-modify-
//! write `add qword ptr [rsi], r13`, whose pointer is advanced by a separate
//! `add rsi, 0x8`, with the outer counter `r10` never indexing memory.
//!
//! Pure decode: no proof, no emitter, no evaluator.  See
//! `research/receipts/xcii253-x86-madd-transfer.md` for the raw `llvm-objdump`
//! excerpts and the verdict.
//!
//! `disasm::disassemble` already drops the four-byte `ENDBR64` on x86 and shifts
//! every address by `-4`, so an object offset `0x6b` is `0x67` here.

use std::path::PathBuf;

use tekmerion::tools::derive::Step;
use tekmerion::tools::disasm;

fn repo() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn s2n() -> PathBuf {
    repo().join(".bench/s2n-bignum")
}

fn memory_operands(step: &Step) -> impl Iterator<Item = &str> {
    step.operands
        .iter()
        .map(String::as_str)
        .filter(|operand| operand.contains('['))
}

#[test]
fn x86_destination_store_is_base_only_and_the_outer_counter_never_indexes_memory() {
    let object = s2n().join("x86/generic/bignum_madd.o");
    if !object.is_file() {
        eprintln!("skipping: {} is not present", object.display());
        return;
    }
    let steps = disasm::disassemble(&object, None, None).expect("x86 madd disassembly");

    // Raw object offset 0x6b (`add QWORD PTR [rsi],r13`); trimmed by ENDBR64 to 0x67.
    let store = steps
        .iter()
        .find(|step| step.address == 0x67)
        .expect("the destination write at raw 0x6b is trimmed 0x67");
    assert_eq!(
        store.mnemonic, "add",
        "the destination write is a read-modify-write add: {store:?}"
    );
    assert!(
        store.operands.iter().any(|o| o.contains("[rsi]")),
        "the memory operand is base-only (no index): {:?}",
        store.operands
    );
    assert!(
        store.operands.iter().any(|o| o == "r13"),
        "the low accumulator is the added source: {:?}",
        store.operands
    );

    // The destination position is carried by the pointer induction `add rsi,0x8`
    // (raw 0x7c, trimmed 0x78), not by an index register in the store.
    let advance = steps
        .iter()
        .find(|step| step.address == 0x78)
        .expect("the pointer advance at raw 0x7c is trimmed 0x78");
    assert_eq!(advance.mnemonic, "add", "{advance:?}");
    assert_eq!(
        advance.operands,
        vec!["rsi".to_string(), "0x8".to_string()],
        "the destination pointer advances by one limb per outer pass"
    );

    // The outer counter advances by one at the loop header (`inc r10`, raw 0x25).
    let counter = steps
        .iter()
        .find(|step| step.address == 0x21)
        .expect("the counter increment at raw 0x25 is trimmed 0x21");
    assert_eq!(counter.mnemonic, "inc", "{counter:?}");
    assert_eq!(counter.operands, vec!["r10".to_string()], "{counter:?}");

    // No instruction's memory operand names r10: the outer counter never indexes
    // memory, so x86 has no destination store indexed by the outer counter.
    for step in &steps {
        for operand in memory_operands(step) {
            assert!(
                !operand.contains("r10"),
                "outer counter r10 indexes memory at {step:?}: {operand}"
            );
        }
    }
}

#[test]
fn arm_destination_store_is_scaled_by_the_outer_counter() {
    let object = s2n().join("arm/generic/bignum_madd.o");
    if !object.is_file() {
        eprintln!("skipping: {} is not present", object.display());
        return;
    }
    let steps = disasm::disassemble(&object, None, None).expect("arm madd disassembly");
    let store = steps
        .iter()
        .find(|step| step.address == 0x74)
        .expect("the ARM destination store is at 0x74");
    assert_eq!(store.mnemonic, "str", "{store:?}");
    let memory = store
        .operands
        .iter()
        .find(|o| o.contains('['))
        .expect("the store has a memory operand");
    assert!(
        memory.contains("x1") && memory.contains("x9") && memory.contains("lsl #3"),
        "the destination is indexed by the outer counter x9 and scaled: {memory}"
    );
}

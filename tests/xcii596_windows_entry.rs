//! XCII.596: the `_windows` `mod` entry offset lives in the Windows object's
//! trimmed frame.
//!
//! The eight `_WINDOWS_CORRECT` `mod` rows declare a `_windows_tmc` execution
//! constant built from the `<stem>.obj` sibling (Windows ABI). Their entry
//! offset (`read RIP = word(pc + N)`) is an instruction boundary in that
//! object's trimmed frame, but the System V `<stem>.o` has a shorter prologue,
//! so the same offset lands inside an instruction there. These tests pin the
//! frame contract: `enter_at` accepts an exact boundary, refuses an offset
//! inside an instruction (it never rounds), trimming preserves the offset
//! mapping, and each real Windows object enters exactly at its `cmp` head.
//!
//! They skip themselves when the benchmark tree is absent.

use std::path::PathBuf;

use tekmerion::tools::derive::Step;
use tekmerion::tools::{disasm, emit};

fn repo() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn step_at(index: usize, address: i64, mnemonic: &str) -> Step {
    Step {
        index,
        mnemonic: mnemonic.to_string(),
        operands: Vec::new(),
        raw: String::new(),
        address,
    }
}

#[test]
fn enter_at_accepts_an_exact_boundary_and_renumbers() {
    // Instructions at 0 (len 4), 4 (len 4), 8 (len 4).
    let steps = vec![
        step_at(1, 0, "mov"),
        step_at(2, 4, "add"),
        step_at(3, 8, "ret"),
    ];
    let kept = disasm::enter_at(steps, 4).expect("entry 4 is exactly a boundary");
    assert_eq!(kept.len(), 2);
    assert_eq!(kept[0].address, 4);
    assert_eq!(kept[0].index, 1, "kept steps are renumbered from 1");
    assert_eq!(kept[1].index, 2);
}

#[test]
fn enter_at_refuses_an_entry_inside_an_instruction_without_rounding() {
    // Entry 6 is inside the instruction at 4 (bytes 4..8); the next boundary is
    // 8. Refusing is the only sound answer: rounding to 8 would silently skip
    // the entry instruction.
    let steps = vec![
        step_at(1, 0, "mov"),
        step_at(2, 4, "add"),
        step_at(3, 8, "ret"),
    ];
    let err = disasm::enter_at(steps, 6).expect_err("entry inside an instruction");
    assert!(err.contains("not an instruction boundary"), "{err}");
    assert!(err.contains("first kept instruction is at 8"), "{err}");
}

#[test]
fn trim_preserves_the_offset_mapping() {
    // Raw object: endbr64 at 0, then mov@4, add@8, ret@12. `define_trimmed`
    // drops the 4-byte prefix, so the query's trimmed offset 4 is `add`.
    let raw = vec![
        step_at(1, 0, "endbr64"),
        step_at(2, 4, "mov"),
        step_at(3, 8, "add"),
        step_at(4, 12, "ret"),
    ];
    let trimmed = disasm::trim_x86_prefix(raw, "synthetic").expect("endbr64 prefix");
    assert_eq!(
        trimmed.iter().map(|s| s.address).collect::<Vec<_>>(),
        vec![0, 4, 8]
    );
    let kept = disasm::enter_at(trimmed, 4).expect("trimmed entry 4");
    assert_eq!(kept[0].mnemonic, "add");
    assert_eq!(kept[0].address, 4);
}

/// The eight Windows `mod` rows, with the `.obj` its `_windows_tmc` constant is
/// built from. The entry offset is read from the benchmark query, never typed.
const TASKS: &[(&str, &str)] = &[
    (
        "x86.bignum_mod_n256.BIGNUM_MOD_N256_WINDOWS_CORRECT",
        "x86/p256/bignum_mod_n256.obj",
    ),
    (
        "x86.bignum_mod_n256_alt.BIGNUM_MOD_N256_ALT_WINDOWS_CORRECT",
        "x86/p256/bignum_mod_n256_alt.obj",
    ),
    (
        "x86.bignum_mod_n384.BIGNUM_MOD_N384_WINDOWS_CORRECT",
        "x86/p384/bignum_mod_n384.obj",
    ),
    (
        "x86.bignum_mod_n384_alt.BIGNUM_MOD_N384_ALT_WINDOWS_CORRECT",
        "x86/p384/bignum_mod_n384_alt.obj",
    ),
    (
        "x86.bignum_mod_p256.BIGNUM_MOD_P256_WINDOWS_CORRECT",
        "x86/p256/bignum_mod_p256.obj",
    ),
    (
        "x86.bignum_mod_p256_alt.BIGNUM_MOD_P256_ALT_WINDOWS_CORRECT",
        "x86/p256/bignum_mod_p256_alt.obj",
    ),
    (
        "x86.bignum_mod_p384.BIGNUM_MOD_P384_WINDOWS_CORRECT",
        "x86/p384/bignum_mod_p384.obj",
    ),
    (
        "x86.bignum_mod_p384_alt.BIGNUM_MOD_P384_ALT_WINDOWS_CORRECT",
        "x86/p384/bignum_mod_p384_alt.obj",
    ),
];

#[test]
fn each_windows_mod_entry_is_the_cmp_boundary_in_its_obj() {
    let problems_path = repo().join(".bench/problems.json");
    let s2n = repo().join(".bench/s2n-bignum");
    if !problems_path.is_file() || !s2n.is_dir() {
        eprintln!("skipping: benchmark tree absent");
        return;
    }
    let problems =
        tekmerion::tools::json::parse(&std::fs::read(&problems_path).expect("read problems.json"))
            .expect("parse problems.json");
    for (task, rel) in TASKS {
        let query = problems
            .get(task)
            .and_then(|entry| entry.get("query"))
            .and_then(|q| q.as_str())
            .unwrap_or_else(|| panic!("no query for {task}"));
        let (entry, _end) = emit::entry_and_end(query).expect("two read RIP clauses");
        let obj = s2n.join(rel);
        if !obj.is_file() {
            eprintln!("skipping {task}: {} absent", obj.display());
            continue;
        }
        let full = disasm::disassemble(&obj, None, Some("x86")).expect("disassembly");
        let kept = disasm::enter_at(full.clone(), entry)
            .unwrap_or_else(|e| panic!("{task}: entry {entry}: {e}"));
        assert_eq!(
            kept[0].mnemonic, "cmp",
            "{task}: entry {entry} should be the cmp head, got {:#?}",
            kept[0]
        );
        assert_eq!(kept[0].address, entry);
        // One byte past the entry is inside the `cmp` (4 bytes on x86-64) and
        // must be refused, never rounded forward to the next instruction.
        assert!(
            disasm::enter_at(full, entry + 1).is_err(),
            "{task}: entry {} falls inside an instruction and must be refused",
            entry + 1
        );
    }
}

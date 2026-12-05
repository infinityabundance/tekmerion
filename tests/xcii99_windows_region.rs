//! T9.3.2: the Windows x64 verification region is a declared, derived value.
//!
//! These tests use the real s2n-bignum objects and skip themselves when the
//! benchmark tree is absent.  They pin the six region facts for the generic
//! `bignum_add`/`bignum_sub` Windows variants: the entry predicate (argument
//! map + stack slots), the permitted exits, the frame, the preserved registers,
//! the exact instruction span and the epilogue that follows each exit.

use std::path::PathBuf;

use tekmerion::tools::derive::Step;
use tekmerion::tools::{disasm, emit};

fn repo() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn s2n() -> PathBuf {
    repo().join(".bench/s2n-bignum")
}

fn arg_vars() -> Vec<String> {
    ["p", "z", "m", "x", "n", "y"]
        .iter()
        .map(|s| (*s).to_string())
        .collect()
}

/// The trimmed steps entered at `entry`, paired with the pre-entry slice.
fn decoded(op: &str, windows: bool) -> Option<(Vec<Step>, Vec<Step>)> {
    let ext = if windows { "obj" } else { "o" };
    let obj = s2n().join(format!("x86/generic/bignum_{op}.{ext}"));
    if !obj.is_file() {
        eprintln!("skipping: {} is absent", obj.display());
        return None;
    }
    let full = disasm::disassemble(&obj, None, Some("x86")).expect("disassembly");
    let step = if windows {
        disasm::enter_at(full.clone(), 0x18).expect("entry at 0x18")
    } else {
        full.clone()
    };
    Some((full, step))
}

#[test]
fn windows_add_region_declares_the_six_facts() {
    let Some((full, region_steps)) = decoded("add", true) else {
        return;
    };
    let plan = emit::shape::analyze_loop(&region_steps, "x86")
        .expect("loop analysis")
        .expect("a loop");
    let region = emit::shape::verify_region(
        emit::shape::CallingConvention::Win64,
        0x18,
        &full,
        &region_steps,
        &plan,
        &arg_vars(),
    )
    .expect("region");

    // Entry predicate: the prologue maps the Windows argument registers onto
    // the System V roles the shared close renders; n/y are read from the stack.
    assert_eq!(region.entry, 0x18);
    assert_eq!(region.arguments["p"], "RDI");
    assert_eq!(region.arguments["z"], "RSI");
    assert_eq!(region.arguments["m"], "RDX");
    assert_eq!(region.arguments["x"], "RCX");
    assert_eq!(region.arguments["n"], "R8");
    assert_eq!(region.arguments["y"], "R9");
    assert_eq!(
        region.stack_arguments,
        vec![("n".into(), 0x38), ("y".into(), 0x40)]
    );

    // Permitted exits are the epilogue entries, not the `ret`s.
    let exits: Vec<i64> = region.exits.iter().map(|e| e.offset).collect();
    assert_eq!(exits, vec![0x74, 0xb8, 0xd0]);

    // Frame: the region never writes rsp; the prologue pushes cancel against
    // the epilogue pops.
    assert!(region.rsp_constant);
    assert_eq!(region.preserved, vec!["RDI", "RSI"]);

    // ABI: the epilogue restores the two pushed registers in reverse order.
    for exit in &region.exits {
        assert_eq!(exit.epilogue.len(), 3, "pop rsi; pop rdi; ret");
    }

    // Exact instruction region.
    assert_eq!(region.span, (0x18, 0xd0));
}

#[test]
fn windows_sub_region_declares_the_six_facts() {
    let Some((full, region_steps)) = decoded("sub", true) else {
        return;
    };
    let plan = emit::shape::analyze_loop(&region_steps, "x86")
        .expect("loop analysis")
        .expect("a loop");
    let region = emit::shape::verify_region(
        emit::shape::CallingConvention::Win64,
        0x18,
        &full,
        &region_steps,
        &plan,
        &arg_vars(),
    )
    .expect("region");

    assert_eq!(region.entry, 0x18);
    assert_eq!(region.arguments["p"], "RDI");
    assert_eq!(region.arguments["y"], "R9");
    assert_eq!(
        region.stack_arguments,
        vec![("n".into(), 0x38), ("y".into(), 0x40)]
    );

    let exits: Vec<i64> = region.exits.iter().map(|e| e.offset).collect();
    assert_eq!(exits, vec![0x7d, 0xbf]);
    assert!(region.rsp_constant);
    assert_eq!(region.preserved, vec!["RDI", "RSI"]);
    for exit in &region.exits {
        assert_eq!(exit.epilogue.len(), 3, "pop rsi; pop rdi; ret");
    }
    assert_eq!(region.span, (0x18, 0xbf));
}

#[test]
fn systemv_region_ends_at_the_return() {
    let Some((full, region_steps)) = decoded("add", false) else {
        return;
    };
    let plan = emit::shape::analyze_loop(&region_steps, "x86")
        .expect("loop analysis")
        .expect("a loop");
    let region = emit::shape::verify_region(
        emit::shape::CallingConvention::SysV,
        0,
        &full,
        &region_steps,
        &plan,
        &arg_vars(),
    )
    .expect("region");
    assert_eq!(region.entry, 0);
    assert!(region.preserved.is_empty());
    assert!(region.stack_arguments.is_empty());
    assert!(region.exits.iter().all(|e| e.epilogue.is_empty()));
    assert!(region.rsp_constant);
    // Every System V exit is a `ret` in the decoded slice.
    for exit in &region.exits {
        assert_eq!(region_steps[exit.ret_step].mnemonic, "ret");
        assert_eq!(region_steps[exit.ret_step].address, exit.offset);
    }
}

#[test]
fn windows_region_refuses_an_entry_without_a_prologue() {
    let Some((full, region_steps)) = decoded("add", true) else {
        return;
    };
    let plan = emit::shape::analyze_loop(&region_steps, "x86")
        .expect("loop analysis")
        .expect("a loop");
    // A Windows convention at `pc` has no prologue to derive the map from.
    assert!(emit::shape::verify_region(
        emit::shape::CallingConvention::Win64,
        0,
        &full,
        &region_steps,
        &plan,
        &arg_vars(),
    )
    .is_err());
}

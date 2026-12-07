//! XCII.286 — bind the emitted accumulator lemma to the standalone theorem.
//!
//! `tools/accum_closure_check.ml` proves `MADD_ACC_FOLD_STATEFREE` once on the
//! stamped kernel (`hyps=0`, mask `[1;2;3]`).  The emitter carries its own copy
//! of the same statement (twice: the prologue helper block and the zero-trip
//! helper block) because the answer is a self-contained `let … in` scope with
//! no new library root.  This test is the provenance binding: the emitted
//! statement must be the standalone statement, not a look-alike.
//!
//! The application is `MATCH_MP_TAC (ISPECL [ … ] MADD_ACC_FOLD) THEN
//! ASM_REWRITE_TAC[…]`: `ISPECL` instantiates the seven universally quantified
//! variables and `MATCH_MP_TAC` consumes the implication, leaving the seven
//! named hypotheses (already `ASSUME_TAC`-ed) to the rewrite.  It is *not* the
//! XCII.239 defect (seven `EXISTS_TAC` after the match).
//!
//! This is a source-level binding, not a kernel check.  The kernel result is
//! recorded by `tools/accum_closure_check.ml` (`===ACCUM_CLOSURE_OK===`).

use std::fs;
use std::path::Path;

/// Extract the whole-statement literal that follows `name` and begins with a
/// backtick-`!`, normalised to single spaces.  Panics with a descriptive
/// message if the marker is absent, so a rename cannot silently pass.
fn statement_after(text: &str, name: &str) -> String {
    let at = text
        .find(name)
        .unwrap_or_else(|| panic!("missing marker {name:?}"));
    let rest = &text[at..];
    let open = rest
        .find("`!")
        .unwrap_or_else(|| panic!("no statement after {name:?}"));
    let body = &rest[open + 1..];
    let close = body
        .find('`')
        .unwrap_or_else(|| panic!("unterminated statement after {name:?}"));
    body[..close]
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

fn nth_statement_after(text: &str, name: &str, n: usize) -> String {
    let mut from = 0usize;
    for _ in 0..n {
        let at = text[from..]
            .find(name)
            .unwrap_or_else(|| panic!("fewer than {} occurrences of {name:?}", n + 1));
        from += at + name.len();
    }
    statement_after(&text[from - name.len()..], name)
}

#[test]
fn emitted_prologue_lemma_is_the_standalone_theorem() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let emit = fs::read_to_string(root.join("src/tools/emit.rs")).expect("emit.rs");
    let check =
        fs::read_to_string(root.join("tools/accum_closure_check.ml")).expect("check script");
    let emitted = statement_after(&emit, "let MADD_ACC_FOLD = prove");
    let standalone = statement_after(&check, "let MADD_ACC_FOLD_STATEFREE = prove");
    assert_eq!(
        emitted, standalone,
        "the emitted prologue lemma is not the standalone MADD_ACC_FOLD_STATEFREE"
    );
}

#[test]
fn emitted_zero_trip_lemma_is_the_standalone_theorem() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let emit = fs::read_to_string(root.join("src/tools/emit.rs")).expect("emit.rs");
    let check =
        fs::read_to_string(root.join("tools/accum_closure_check.ml")).expect("check script");
    let second = nth_statement_after(&emit, "let MADD_ACC_FOLD = prove", 1);
    let standalone = statement_after(&check, "let MADD_ACC_FOLD_STATEFREE = prove");
    assert_eq!(
        second, standalone,
        "the emitted zero-trip lemma is not the standalone MADD_ACC_FOLD_STATEFREE"
    );
}

#[test]
fn the_fold_is_applied_by_matching_the_standalone_theorem() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let emit = fs::read_to_string(root.join("src/tools/emit.rs")).expect("emit.rs");
    // The prologue close's `fold_proof` block instantiates the theorem and
    // matches its conclusion.  Locate that block, not the first `ISPECL` in the
    // file (there are many unrelated ones).
    let start = emit
        .find("let fold_proof = format!(")
        .expect("the prologue fold block is missing");
    let end = emit[start..]
        .find("\n    );\n")
        .map(|k| start + k)
        .expect("the prologue fold block is unterminated");
    let block = &emit[start..end];
    assert!(
        block.contains("MATCH_MP_TAC (ISPECL"),
        "the accumulator fold is not applied by MATCH_MP_TAC (ISPECL …)"
    );
    assert!(
        block.contains("] MADD_ACC_FOLD)"),
        "the fold block does not name MADD_ACC_FOLD"
    );
    // The XCII.239 defect was seven EXISTS_TAC after the match; the fold block
    // instantiates by ISPECL, so it must not introduce them.
    assert!(
        !block.contains("EXISTS_TAC"),
        "the accumulator fold block reintroduced the XCII.239 EXISTS_TAC defect"
    );
}

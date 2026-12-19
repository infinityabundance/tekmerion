//! T11.64.10 — the receipt-state lint refuses hand-typed repository-state claims.
//!
//! `tools/receipt_lint.py` scans `research/receipts/*.md` for a repository-state
//! claim that the repository contradicts (a hand-typed `head=`/`worktree=` line,
//! a stale "No commit or push" beside commit evidence, or a path called
//! untracked that `git ls-files` tracks). The canonical `tools/receipt_state.sh`
//! line, quoted command output, historical descriptions and appended corrections
//! are exempt.
//!
//! These tests drive the shipped script on synthetic ledgers, so a regression in
//! the lint fails `cargo test`:
//!
//! * `self_test_passes` — the script's own known-wrong/known-right cases.
//! * `hand_typed_no_commit_claim_is_refused` — a receipt that says "No commit or
//!   push" while it also names a commit is refused (non-zero, `REFUSED`).
//! * `canonical_state_line_is_accepted` — the generated four-field `base=` line is
//!   not a hand-typed claim.
//! * `self_referential_head_line_is_refused` — the old `head=` four-field form is
//!   refused: a file cannot contain the hash of the commit that adds it.
//! * `fenced_quoted_output_is_accepted` — quoted command output is exempt.
//! * `committed_ledger_is_clean` — the real ledger carries no unresolved claim.
//! * `count_mismatch_is_refused` / `count_match_is_accepted` — T11.118.17 count
//!   arithmetic: an explicit breakdown that does not sum to its stated total is
//!   refused, while a matching breakdown passes.
//! * `undefined_acronym_is_refused` / `defined_acronym_is_accepted` /
//!   `acronym_erratum_marker_is_accepted` — T11.118.17 acronym expansion:
//!   DSFB must be expanded on first prose use unless an erratum marker is present.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn repo() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn lint_script() -> PathBuf {
    repo().join("tools/receipt_lint.py")
}

fn run_on(dir: &Path, extra: &[&str]) -> Output {
    let mut command = Command::new("python3");
    command.arg(lint_script()).arg(dir).args(extra);
    command.current_dir(repo()).output().unwrap_or_else(|e| {
        panic!(
            "running python3 {} {}: {e}",
            lint_script().display(),
            dir.display()
        )
    })
}

fn combined(out: &Output) -> String {
    format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    )
}

/// A fresh temporary directory for one test.
fn scratch(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "tekmerion-receipt-lint-{}-{tag}",
        std::process::id()
    ));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap_or_else(|e| panic!("{}: {e}", dir.display()));
    dir
}

fn write(dir: &Path, name: &str, body: &str) -> PathBuf {
    let path = dir.join(name);
    fs::write(&path, body).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    path
}

#[test]
fn self_test_passes() {
    let out = Command::new("python3")
        .arg(lint_script())
        .arg("--self-test")
        .current_dir(repo())
        .output()
        .unwrap_or_else(|e| panic!("running python3 {}: {e}", lint_script().display()));
    let text = combined(&out);
    assert!(out.status.success(), "self-test failed:\n{text}");
    assert!(
        text.contains("self-test ok"),
        "self-test did not report ok:\n{text}"
    );
}

#[test]
fn hand_typed_no_commit_claim_is_refused() {
    let dir = scratch("offender");
    write(
        &dir,
        "bad.md",
        "No commit or push was made.\nSee commit fedcba9876543210.\n",
    );
    let out = run_on(&dir, &[]);
    let text = combined(&out);
    assert!(!out.status.success(), "offender was accepted:\n{text}");
    assert!(text.contains("REFUSED"), "no REFUSED marker:\n{text}");
    assert!(
        text.contains("no-commit-claim"),
        "offender kind not reported:\n{text}"
    );
}

#[test]
fn canonical_state_line_is_accepted() {
    let dir = scratch("canonical");
    write(
        &dir,
        "ok.md",
        "state:\n```\nbase=abcdef1234567890 branch=staging remote=abcdef1234567890 worktree=clean\n```\n",
    );
    let out = run_on(&dir, &[]);
    let text = combined(&out);
    assert!(out.status.success(), "canonical line was refused:\n{text}");
    assert!(
        text.contains("0 offender(s)"),
        "unexpected summary:\n{text}"
    );
}

#[test]
fn self_referential_head_line_is_refused() {
    // The old convention printed `head=`, which cannot be true of the commit
    // that adds the receipt.  It is now refused by name.
    let dir = scratch("self-referential");
    write(
        &dir,
        "old.md",
        "head=abcdef1234567890 branch=staging remote=abcdef1234567890 worktree=clean\n\
         commit fedcba9876543210\n",
    );
    let out = run_on(&dir, &[]);
    let text = combined(&out);
    assert!(
        !out.status.success(),
        "old head= line was accepted:\n{text}"
    );
    assert!(text.contains("REFUSED"), "no REFUSED marker:\n{text}");
    assert!(
        text.contains("state-line"),
        "offender kind not reported:\n{text}"
    );
}

#[test]
fn fenced_quoted_output_is_accepted() {
    let dir = scratch("fenced");
    write(
        &dir,
        "ok.md",
        "```\nNo commit or push was made.\n```\nSee commit fedcba9876543210.\n",
    );
    let out = run_on(&dir, &[]);
    let text = combined(&out);
    assert!(out.status.success(), "fenced output was refused:\n{text}");
}

#[test]
fn count_match_is_accepted() {
    let dir = scratch("count-ok");
    write(
        &dir,
        "ok.md",
        "15 typed candidates: 5 required, 4 refused, 6 irrelevant.\n",
    );
    let out = run_on(&dir, &[]);
    let text = combined(&out);
    assert!(out.status.success(), "matching count was refused:\n{text}");
}

#[test]
fn count_mismatch_is_refused() {
    let dir = scratch("count-bad");
    write(
        &dir,
        "bad.md",
        "15 typed candidates: 5 required, 4 refused, 5 irrelevant.\n",
    );
    let out = run_on(&dir, &[]);
    let text = combined(&out);
    assert!(
        !out.status.success(),
        "mismatched count was accepted:\n{text}"
    );
    assert!(text.contains("REFUSED"), "no REFUSED marker:\n{text}");
    assert!(
        text.contains("count-sum:15!=14"),
        "count mismatch not reported:\n{text}"
    );
}

#[test]
fn defined_acronym_is_accepted() {
    let dir = scratch("acronym-ok");
    write(
        &dir,
        "ok.md",
        "residual-directed discovery (DSFB) is used here.\n",
    );
    let out = run_on(&dir, &[]);
    let text = combined(&out);
    assert!(out.status.success(), "defined acronym was refused:\n{text}");
}

#[test]
fn undefined_acronym_is_refused() {
    let dir = scratch("acronym-bad");
    write(&dir, "bad.md", "DSFB is used here.\n");
    let out = run_on(&dir, &[]);
    let text = combined(&out);
    assert!(
        !out.status.success(),
        "undefined acronym was accepted:\n{text}"
    );
    assert!(text.contains("REFUSED"), "no REFUSED marker:\n{text}");
    assert!(
        text.contains("acronym-undefined:DSFB"),
        "acronym offence not reported:\n{text}"
    );
}

#[test]
fn acronym_erratum_marker_is_accepted() {
    let dir = scratch("acronym-erratum");
    write(
        &dir,
        "ok.md",
        "DSFB is used here.\n<!-- receipt-quality-lint: corrected -->\n",
    );
    let out = run_on(&dir, &[]);
    let text = combined(&out);
    assert!(out.status.success(), "erratum marker was refused:\n{text}");
}

#[test]
fn committed_ledger_is_clean() {
    let receipts = repo().join("research/receipts");
    let out = run_on(&receipts, &[]);
    let text = combined(&out);
    assert!(
        out.status.success(),
        "the committed ledger still has an unresolved repository-state claim:\n{text}"
    );
}

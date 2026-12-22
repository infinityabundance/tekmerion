//! Ported `dev/todo_tracker/test_tracker.py` (T11.131.8e) lint controls.
//!
//! The Python file's `LintTest` class is exercised through the native
//! `todo_tracker` CLI; the re-exported `TrackerTest` suite is ported in
//! `todo_tracker.rs`. No Python runtime, no network.

use std::fs;
use std::path::PathBuf;

use tekmerion::tools::py_json::J;

use crate::support::*;

struct LintSetup {
    _tmp: TempDir,
    root: PathBuf,
    todo: PathBuf,
    db: PathBuf,
}

impl LintSetup {
    fn new() -> LintSetup {
        let tmp = TempDir::new("todo-lint");
        let root = tmp.path().to_path_buf();
        let todo = root.join("TODO.md");
        let db = root.join("state.sqlite3");
        LintSetup {
            todo,
            db,
            root,
            _tmp: tmp,
        }
    }

    fn write(&self, checkbox: &str, note: &str) {
        fs::write(
            &self.todo,
            format!(
                "# Lint control\n\n- [{checkbox}] **L1. A lint control item.**\n  {note}\n"
            ),
        )
        .unwrap();
    }

    fn write_raw(&self, text: &str) {
        fs::write(&self.todo, text).unwrap();
    }

    fn run(&self, args: &[&str]) -> Run {
        let mut full: Vec<String> = args.iter().map(|s| s.to_string()).collect();
        full.extend([
            "--repo".to_string(),
            self.root.to_string_lossy().into_owned(),
            "--todo".to_string(),
            self.todo.to_string_lossy().into_owned(),
            "--db".to_string(),
            self.db.to_string_lossy().into_owned(),
            "--out-dir".to_string(),
            self.root.to_string_lossy().into_owned(),
        ]);
        run_bin_in("todo_tracker", &full, &self.root, &[])
    }

    fn lint_json(&self) -> (Run, J) {
        let run = self.run(&["lint", "--json"]);
        let payload = if run.stdout.trim().is_empty() {
            J::Null
        } else {
            parse_j(&run.stdout)
        };
        (run, payload)
    }
}

fn violation_reasons(payload: &J) -> Vec<String> {
    payload
        .get("violations")
        .and_then(J::as_arr)
        .map(|items| {
            items
                .iter()
                .filter_map(|item| {
                    item.get("reason")
                        .and_then(J::as_str)
                        .map(str::to_string)
                })
                .collect()
        })
        .unwrap_or_default()
}

fn violation_field<'a>(payload: &'a J, reason: &str, field: &str) -> Option<&'a str> {
    payload
        .get("violations")
        .and_then(J::as_arr)
        .and_then(|items| {
            items.iter().find(|item| {
                item.get("reason").and_then(J::as_str) == Some(reason)
            })
        })
        .and_then(|item| item.get(field))
        .and_then(J::as_str)
}

#[test]
fn ticked_partial_is_flagged() {
    let s = LintSetup::new();
    s.write("x", "**Partial** — outstanding.");
    let (run, payload) = s.lint_json();
    assert_eq!(run.code, 1);
    assert!(violation_reasons(&payload).contains(&"ticked-partial".to_string()));
}

#[test]
fn in_progress_partial_is_not_flagged() {
    let s = LintSetup::new();
    s.write("~", "**Partial** — outstanding.");
    let (run, payload) = s.lint_json();
    assert_eq!(run.code, 0, "{}", run.stderr);
    assert!(violation_reasons(&payload).is_empty());
}

#[test]
fn ticked_without_verdict_is_flagged() {
    let s = LintSetup::new();
    s.write("x", "Nothing here says it was checked.");
    let (run, payload) = s.lint_json();
    assert_eq!(run.code, 1);
    assert!(violation_reasons(&payload).contains(&"ticked-without-verdict".to_string()));
}

#[test]
fn partial_substring_is_not_a_marker() {
    let s = LintSetup::new();
    s.write_raw(
        "# Precision\n\n\
         - [x] **P1. Reads a file named partial-order.md.**\n\
         \x20 The method is only partially routine-specific.\n\
         \x20 *Acceptance:* checked by the acceptance criterion.\n",
    );
    let (run, payload) = s.lint_json();
    assert_eq!(run.code, 0, "{}", run.stderr);
    assert!(violation_reasons(&payload).is_empty());
}

#[test]
fn open_with_done_marker_is_flagged() {
    let s = LintSetup::new();
    s.write(" ", "**Done (2026-12-13).** evidence.");
    let (run, payload) = s.lint_json();
    assert_eq!(run.code, 1);
    assert!(violation_reasons(&payload).contains(&"open-with-done".to_string()));
}

#[test]
fn ticked_with_done_marker_is_not_the_open_rule() {
    let s = LintSetup::new();
    s.write(
        "x",
        "**Done (2026-12-13).** evidence.\n  *Acceptance:* checked.",
    );
    let (_run, payload) = s.lint_json();
    assert!(!violation_reasons(&payload).contains(&"open-with-done".to_string()));
}

#[test]
fn remaining_count_disagreement_is_flagged() {
    let s = LintSetup::new();
    s.write(
        " ",
        "Finish the remaining 35 frozen checks of XCII.548 \
         (substitution 30, register 50 unrun) or record the run.",
    );
    let (run, payload) = s.lint_json();
    assert_eq!(run.code, 1);
    let mismatches: Vec<&J> = payload
        .get("violations")
        .and_then(J::as_arr)
        .map(|items| {
            items
                .iter()
                .filter(|item| {
                    item.get("reason").and_then(J::as_str) == Some("count-disagreement")
                })
                .collect()
        })
        .unwrap_or_default();
    assert_eq!(mismatches.len(), 1);
    assert!(
        violation_field(&payload, "count-disagreement", "detail")
            .unwrap_or("")
            .contains("30 + 50 = 80")
    );
}

#[test]
fn remaining_count_agreement_is_not_flagged() {
    let s = LintSetup::new();
    s.write(
        " ",
        "Finish the remaining 80 frozen checks (substitution 30, register 50).",
    );
    let (_run, payload) = s.lint_json();
    assert!(!violation_reasons(&payload).contains(&"count-disagreement".to_string()));
}

#[test]
fn cli_and_strict_scan() {
    let s = LintSetup::new();
    s.write("x", "**Partial:** still outstanding.");
    let run = s.run(&["lint"]);
    assert_eq!(run.code, 1);
    assert!(run.stdout.contains("L1 ticked-partial"), "{}", run.stdout);
    let (run, payload) = s.lint_json();
    assert_eq!(run.code, 1);
    assert!(violation_reasons(&payload).contains(&"ticked-partial".to_string()));
    let run = s.run(&["scan"]);
    assert_eq!(run.code, 0, "{}", run.stderr);
    assert!(run.stdout.contains("lint:"), "{}", run.stdout);
    let run = s.run(&["scan", "--strict"]);
    assert_eq!(run.code, 1, "{}", run.stderr);
}

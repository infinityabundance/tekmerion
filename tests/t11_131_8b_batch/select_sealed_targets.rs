//! Ported `test_select_sealed_targets` (T11.131.8b).
//!
//! Exercises the native parameterised sealed-target selector: default frozen
//! manifest parity, recheck, proof-access status and fresh selection with a
//! fixed bounded receipt fixture. No Python runtime.

use std::collections::BTreeSet;
use std::fs;
use std::path::Path;

use tekmerion::tools::py_json::J;

use crate::support::*;

const FROZEN_SHA256: &str = "4437f90f50a3da63f2cbb14eda5271525b4227666126eb151303b62ed0908605";
const FIXTURE_RECEIPT: &str = "fixture-receipt-naming-add.md";

fn frozen_path() -> std::path::PathBuf {
    repo_root().join("research/sealed/targets.json")
}

fn exposure_log_text() -> String {
    fs::read_to_string(repo_root().join("research/axis-a/proof-consultations.jsonl"))
        .unwrap_or_default()
}

fn run_selector(args: &[String]) -> Run {
    run_bin("select_sealed_targets", args)
}

fn exposed() -> (Vec<String>, BTreeSet<String>) {
    let document = parse_j_file(&frozen_path());
    let targets = document
        .get("targets")
        .and_then(J::as_arr)
        .expect("frozen targets array");
    let mut tasks = Vec::new();
    let mut ops = BTreeSet::new();
    for target in targets {
        tasks.push(
            target
                .get("task")
                .and_then(J::as_str)
                .expect("target task")
                .to_string(),
        );
        ops.insert(
            target
                .get("op")
                .and_then(J::as_str)
                .expect("target op")
                .to_string(),
        );
    }
    (tasks, ops)
}

fn fixture_receipts(tmp: &Path) -> std::path::PathBuf {
    let receipts = tmp.join("receipts");
    fs::create_dir_all(&receipts).unwrap();
    fs::write(
        receipts.join(FIXTURE_RECEIPT),
        "# fixture\n\nThe op `add` was exercised here.\n",
    )
    .unwrap();
    receipts
}

fn run_fresh(tmp: &Path, per_arch: usize) -> std::path::PathBuf {
    let receipts = fixture_receipts(tmp);
    let (tasks, _ops) = exposed();
    let n = fs::read_dir(tmp).unwrap().count();
    let out = tmp.join(format!("fresh-{per_arch}-{n}.json"));
    let mut args = vec![
        "--live-touched".to_string(),
        "--allow-partial".to_string(),
        "--receipts".to_string(),
        receipts.to_string_lossy().into_owned(),
        "--per-arch".to_string(),
        per_arch.to_string(),
        "--out".to_string(),
        out.to_string_lossy().into_owned(),
    ];
    for task in tasks {
        args.push("--exclude-task".to_string());
        args.push(task);
    }
    let completed = run_selector(&args);
    assert_eq!(
        completed.code, 0,
        "selector failed:\n{}\n{}",
        completed.stdout, completed.stderr
    );
    out
}

fn j_i64(value: &J, path: &[&str]) -> i64 {
    j_path(value, path)
        .as_i64()
        .unwrap_or_else(|| panic!("json path {} is not an integer", path.join(".")))
}

#[test]
fn test_select_sealed_targets_default_run_reproduces_the_frozen_manifest() {
    let log_before = exposure_log_text();
    let tmp = TempDir::new("select-default");
    let first = tmp.path().join("first.json");
    let second = tmp.path().join("second.json");
    for out in [&first, &second] {
        let completed = run_selector(&["--out".to_string(), out.to_string_lossy().into_owned()]);
        assert_eq!(
            completed.code, 0,
            "selector failed:\n{}\n{}",
            completed.stdout, completed.stderr
        );
    }
    assert_eq!(exposure_log_text(), log_before, "no exposure record");
    let status = run_bin("proof_access", &["status".to_string()]);
    assert_eq!(status.code, 0, "{}", status.combined());
    let status_doc = parse_j(&status.stdout);
    assert_eq!(
        status_doc.get("locked").and_then(J::as_bool),
        Some(true),
        "proof roots must remain locked"
    );
    assert_eq!(sha256_file(&first), FROZEN_SHA256);
    assert_eq!(sha256_file(&second), FROZEN_SHA256);
    let first_bytes = fs::read(&first).unwrap();
    let second_bytes = fs::read(&second).unwrap();
    let frozen_bytes = fs::read(frozen_path()).unwrap();
    assert_eq!(first_bytes, second_bytes, "two runs differ");
    assert_eq!(first_bytes, frozen_bytes, "frozen manifest changed");
}

#[test]
fn test_select_sealed_targets_recheck_passes_on_the_frozen_manifest() {
    let completed = run_selector(&[
        "--recheck".to_string(),
        "--manifest".to_string(),
        frozen_path().to_string_lossy().into_owned(),
    ]);
    assert_eq!(
        completed.code, 0,
        "recheck failed:\n{}\n{}",
        completed.stdout, completed.stderr
    );
}

#[test]
fn test_select_sealed_targets_parameterised_run_excludes_exposed_and_is_deterministic() {
    let (tasks, ops) = exposed();
    let tmp = TempDir::new("select-fresh-25");
    let first = run_fresh(tmp.path(), 25);
    let second = run_fresh(tmp.path(), 25);
    assert_eq!(
        fs::read(&first).unwrap(),
        fs::read(&second).unwrap(),
        "two parameterised runs differ"
    );
    let document = parse_j_file(&first);
    let selected = document
        .get("targets")
        .and_then(J::as_arr)
        .expect("targets array");
    let selected_tasks: BTreeSet<String> = selected
        .iter()
        .map(|t| t.get("task").and_then(J::as_str).unwrap().to_string())
        .collect();
    let selected_ops: BTreeSet<String> = selected
        .iter()
        .map(|t| t.get("op").and_then(J::as_str).unwrap().to_string())
        .collect();
    let exposed_tasks: BTreeSet<String> = tasks.iter().cloned().collect();
    assert!(
        selected_tasks.is_disjoint(&exposed_tasks),
        "an exposed task was selected"
    );
    assert!(selected_ops.is_disjoint(&ops), "an exposed op was selected");
    let touched: BTreeSet<String> = document
        .get("touched_ops")
        .and_then(J::as_arr)
        .expect("touched_ops")
        .iter()
        .map(|v| v.as_str().unwrap_or("").to_string())
        .collect();
    assert!(touched.contains("add"));
    assert!(!selected_ops.contains("add"));
    let mut expected_excluded_tasks = tasks.clone();
    expected_excluded_tasks.sort();
    let excluded_tasks: Vec<String> = document
        .get("excluded_tasks")
        .and_then(J::as_arr)
        .expect("excluded_tasks")
        .iter()
        .map(|v| v.as_str().unwrap_or("").to_string())
        .collect();
    assert_eq!(excluded_tasks, expected_excluded_tasks);
    let excluded_ops: Vec<String> = document
        .get("excluded_ops")
        .and_then(J::as_arr)
        .expect("excluded_ops")
        .iter()
        .map(|v| v.as_str().unwrap_or("").to_string())
        .collect();
    assert_eq!(excluded_ops, ops.iter().cloned().collect::<Vec<_>>());
    assert_eq!(j_i64(&document, &["selection_rule", "per_arch", "arm"]), 25);
    assert_eq!(j_i64(&document, &["selection_rule", "per_arch", "x86"]), 25);
    assert_eq!(
        document.get("touched_source").and_then(J::as_str),
        Some("live-receipts")
    );
    assert!(selected.len() <= 50);
    let arm = selected
        .iter()
        .filter(|t| t.get("arch").and_then(J::as_str) == Some("arm"))
        .count();
    let x86 = selected
        .iter()
        .filter(|t| t.get("arch").and_then(J::as_str) == Some("x86"))
        .count();
    assert!(arm <= 25);
    assert!(x86 <= 25);
    let pairs: BTreeSet<(String, String)> = selected
        .iter()
        .map(|t| {
            (
                t.get("op").and_then(J::as_str).unwrap().to_string(),
                t.get("family").and_then(J::as_str).unwrap().to_string(),
            )
        })
        .collect();
    assert_eq!(pairs.len(), selected.len(), "a (op, family) pair repeats");
}

#[test]
fn test_select_sealed_targets_fresh_pool_is_deterministic_at_a_second_count() {
    let (_tasks, ops) = exposed();
    let tmp = TempDir::new("select-fresh-17");
    let first = run_fresh(tmp.path(), 17);
    let second = run_fresh(tmp.path(), 17);
    assert_eq!(
        fs::read(&first).unwrap(),
        fs::read(&second).unwrap(),
        "two runs differ at 17+17"
    );
    let document = parse_j_file(&first);
    let selected = document
        .get("targets")
        .and_then(J::as_arr)
        .expect("targets array");
    let selected_ops: BTreeSet<String> = selected
        .iter()
        .map(|t| t.get("op").and_then(J::as_str).unwrap().to_string())
        .collect();
    assert!(selected_ops.is_disjoint(&ops));
    assert!(selected.len() <= 34);
    let arm = selected
        .iter()
        .filter(|t| t.get("arch").and_then(J::as_str) == Some("arm"))
        .count();
    let x86 = selected
        .iter()
        .filter(|t| t.get("arch").and_then(J::as_str) == Some("x86"))
        .count();
    assert!(arm <= 17);
    assert!(x86 <= 17);
}

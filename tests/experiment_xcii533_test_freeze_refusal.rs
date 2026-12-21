//! Port of `research/experiments/xcii533/test_freeze_refusal.py` (T11.131.7f).

#[path = "t11_131_7f_support/mod.rs"]
mod support;

use std::fs;
use std::path::Path;

use support::*;
use tekmerion::tools::py_json::{self, ParseOptions, J};
use tekmerion::tools::xcii533_freeze;

fn parse_fixture(rel: &str) -> J {
    py_json::parse(&fixture_text(rel), ParseOptions::relaxed()).unwrap()
}

fn build_blended_manifest(freeze: &J) -> J {
    let phases = freeze.get("phases").and_then(J::as_arr).unwrap();
    let mut rows: Vec<J> = Vec::new();
    for phase in phases {
        let experiment_id = phase.get("experiment_id").cloned().unwrap();
        let failed_total = phase
            .get("counts")
            .and_then(|c| c.get("failed"))
            .and_then(J::as_i64)
            .unwrap_or(0) as usize;
        let mut phase_rows: Vec<(String, i64)> = Vec::new();
        if let Some(ranges) = phase.get("ranges").and_then(J::as_obj) {
            for (op, bounds) in ranges {
                let arr = bounds.as_arr().unwrap();
                let lo = arr[0].as_i64().unwrap();
                let hi = arr[1].as_i64().unwrap();
                for index in lo..=hi {
                    phase_rows.push((op.clone(), index));
                }
            }
        }
        for (pos, (operator, index)) in phase_rows.into_iter().enumerate() {
            let remaining = phase_rows_len(phase) - pos;
            let status = if remaining <= failed_total {
                "tactic-failed"
            } else {
                "checked"
            };
            rows.push(J::obj(vec![
                ("operator", J::str(operator)),
                ("index", J::int(index)),
                ("experiment_id", experiment_id.clone()),
                ("kernel_status", J::str(status)),
            ]));
        }
    }
    let phase_counts = J::obj(
        phases
            .iter()
            .map(|phase| {
                (
                    format!(
                        "phase{}",
                        phase.get("phase").map(J::py_str).unwrap_or_default()
                    ),
                    phase.get("counts").cloned().unwrap_or(J::Null),
                )
            })
            .collect::<Vec<_>>(),
    );
    J::obj(vec![
        ("blended", J::bool(true)),
        (
            "experiment_ids",
            freeze.get("experiment_ids").cloned().unwrap_or(J::Null),
        ),
        ("phase_counts", phase_counts),
        ("variants", J::arr(rows)),
    ])
}

fn phase_rows_len(phase: &J) -> usize {
    let mut total = 0usize;
    if let Some(ranges) = phase.get("ranges").and_then(J::as_obj) {
        for (_, bounds) in ranges {
            let arr = bounds.as_arr().unwrap();
            let lo = arr[0].as_i64().unwrap();
            let hi = arr[1].as_i64().unwrap();
            total += (hi - lo + 1) as usize;
        }
    }
    total
}

#[test]
fn write_check_and_blended_record_match_python_fixtures() {
    let root = temp_dir("533-freeze");
    materialize_freeze_repo(&root);
    let write = run_bin("experiment_xcii533_freeze_run", &["--write"], &root, &[]);
    assert_eq!(rc(&write), 0, "{}", stderr(&write));
    assert_eq!(
        stdout(&write),
        fixture_text("freeze_expected/py_533_write.out")
    );
    let freeze_path = root.join("research/experiments/xcii533/sweep-freeze.json");
    assert_eq!(
        fs::read(&freeze_path).unwrap(),
        fixture_bytes("freeze_expected/533_freeze.json")
    );
    let check = run_bin("experiment_xcii533_freeze_run", &["--check"], &root, &[]);
    assert_eq!(rc(&check), 0, "{}", stderr(&check));
    assert_eq!(
        stdout(&check),
        fixture_text("freeze_expected/533_check.out")
    );

    let blended = run_bin(
        "experiment_xcii533_freeze_run",
        &["--write-blended"],
        &root,
        &[],
    );
    assert_eq!(rc(&blended), 0, "{}", stderr(&blended));
    assert_eq!(
        stdout(&blended),
        fixture_text("freeze_expected/533_blended_write.out")
    );
    assert_eq!(
        fs::read(&freeze_path).unwrap(),
        fixture_bytes("freeze_expected/533_blended_freeze.json")
    );
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn blended_phases_reconcile_and_refuse_mismatches() {
    let freeze = parse_fixture("freeze_expected/533_blended_freeze.json");
    xcii533_freeze::validate_phases(&freeze).unwrap();
    let manifest = build_blended_manifest(&freeze);
    let counts = xcii533_freeze::check_manifest(&freeze, &manifest).unwrap();
    let keys = counts.as_int_key_obj().unwrap();
    let phase = |n: i64| {
        keys.iter()
            .find(|(k, _)| *k == n)
            .map(|(_, v)| v.clone())
            .unwrap()
    };
    assert_eq!(phase(1).get("attempted").and_then(J::as_i64), Some(87));
    assert_eq!(phase(1).get("checked").and_then(J::as_i64), Some(77));
    assert_eq!(phase(1).get("failed").and_then(J::as_i64), Some(10));
    assert_eq!(phase(2).get("attempted").and_then(J::as_i64), Some(63));
    assert_eq!(phase(2).get("checked").and_then(J::as_i64), Some(48));
    assert_eq!(phase(2).get("failed").and_then(J::as_i64), Some(15));

    // Wrong phase id on a phase-1 row.
    let mut bad = manifest.clone();
    if let Some(rows) = bad.get_mut("variants").and_then(J::as_arr_mut) {
        let phase2 = freeze
            .get("experiment_ids")
            .and_then(|ids| ids.get("phase2"))
            .cloned()
            .unwrap();
        let row = rows
            .iter_mut()
            .find(|r| r.get("operator").and_then(J::as_str) == Some("register_permutation"))
            .unwrap();
        row.insert("experiment_id", phase2);
    }
    let err = xcii533_freeze::check_manifest(&freeze, &bad).unwrap_err();
    assert!(err.contains("register_permutation"), "{err}");
    assert!(err.contains("phase 1"), "{err}");

    // A row outside every range.
    let mut bad = manifest.clone();
    let phase2_id = freeze
        .get("experiment_ids")
        .and_then(|ids| ids.get("phase2"))
        .cloned()
        .unwrap();
    bad.get_mut("variants")
        .unwrap()
        .as_arr_mut()
        .unwrap()
        .push(J::obj(vec![
            ("operator", J::str("schedule_reordering")),
            ("index", J::int(99)),
            ("kernel_status", J::str("checked")),
            ("experiment_id", phase2_id),
        ]));
    let err = xcii533_freeze::check_manifest(&freeze, &bad).unwrap_err();
    assert!(err.contains("outside every phase range"), "{err}");

    // Declared phase counts mismatch.
    let mut bad_freeze = freeze.clone();
    let phases = bad_freeze.get_mut("phases").unwrap().as_arr_mut().unwrap();
    phases[0]
        .get_mut("counts")
        .unwrap()
        .insert("checked", J::int(78));
    phases[0]
        .get_mut("counts")
        .unwrap()
        .insert("failed", J::int(9));
    let err = xcii533_freeze::check_manifest(&bad_freeze, &manifest).unwrap_err();
    assert!(err.contains("phase_counts"), "{err}");

    // Missing / wrong phase identity.
    let mut bad_freeze = freeze.clone();
    bad_freeze.get_mut("phases").unwrap().as_arr_mut().unwrap()[0]
        .insert("experiment_id", J::str("0".repeat(64)));
    let err = xcii533_freeze::check_manifest(&bad_freeze, &manifest).unwrap_err();
    assert!(err.contains("does not hash its identity"), "{err}");

    // Unknown reconstructed component.
    let mut bad_freeze = freeze.clone();
    bad_freeze.get_mut("phases").unwrap().as_arr_mut().unwrap()[0]
        .get_mut("reconstructed")
        .unwrap()
        .insert("not_a_component", J::bool(true));
    let err = xcii533_freeze::check_manifest(&bad_freeze, &manifest).unwrap_err();
    assert!(err.contains("unknown components reconstructed"), "{err}");
}

#[test]
fn sweep_main_refuses_missing_and_blended_freeze() {
    let root = temp_dir("533-sweep-refusal");
    materialize_freeze_repo(&root);
    let missing_arg = "/tmp/tekmerion_t11_131_7f_absent.json";
    let output = run_bin(
        "experiment_xcii533_run_sweep",
        &[
            "--deadline-epoch",
            "9999999999",
            "--freeze-file",
            missing_arg,
        ],
        &root,
        &[],
    );
    assert_eq!(rc(&output), 2);
    assert_eq!(
        stdout(&output),
        fixture_text("sweep/expected/533_missing.out")
    );
    assert_eq!(
        stderr(&output),
        fixture_text("sweep/expected/533_missing.err")
    );

    copy_fixture_file(
        "freeze_expected/533_blended_freeze.json",
        &root.join("research/experiments/xcii533/sweep-freeze.json"),
    );
    let output = run_bin(
        "experiment_xcii533_run_sweep",
        &["--deadline-epoch", "9999999999"],
        &root,
        &[],
    );
    assert_eq!(rc(&output), 2);
    assert_eq!(
        stdout(&output),
        fixture_text("sweep/expected/533_blended.out")
    );
    assert_eq!(
        stderr(&output),
        fixture_text("sweep/expected/533_blended.err")
    );
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn missing_blended_freeze_is_refused_by_validate_phases() {
    let freeze = J::obj(vec![("blended", J::bool(true))]);
    let err = xcii533_freeze::validate_phases(&freeze).unwrap_err();
    assert!(err.contains("blended freeze has no phases"), "{err}");
    let _ = Path::new(".");
}

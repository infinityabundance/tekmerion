//! Port of `research/experiments/xcii534/test_freeze_refusal.py` (T11.131.7f).

#[path = "t11_131_7f_support/mod.rs"]
mod support;

use std::fs;

use support::*;
use tekmerion::tools::py_json::{self, ParseOptions, J};

#[test]
fn freeze_write_check_migrate_and_stamp_match_python() {
    let root = temp_dir("534-freeze");
    materialize_freeze_repo(&root);
    let write = run_bin("experiment_xcii534_freeze_run", &["--write"], &root, &[]);
    assert_eq!(rc(&write), 0, "{}", stderr(&write));
    assert_eq!(
        stdout(&write),
        fixture_text("freeze_expected/py_534_write.out")
    );
    let freeze_path = root.join("research/experiments/xcii534/sweep-freeze.json");
    assert_eq!(
        fs::read(&freeze_path).unwrap(),
        fixture_bytes("freeze_expected/534_freeze.json")
    );
    let check = run_bin("experiment_xcii534_freeze_run", &["--check"], &root, &[]);
    assert_eq!(rc(&check), 0, "{}", stderr(&check));
    assert_eq!(
        stdout(&check),
        fixture_text("freeze_expected/534_check.out")
    );

    // migrate from a legacy digest-only freeze using the same recorded values
    let freeze_value = py_json::parse(
        &fixture_text("freeze_expected/534_freeze.json"),
        ParseOptions::relaxed(),
    )
    .unwrap();
    let id = freeze_value.get("identity").unwrap();
    let legacy = J::obj(vec![
        ("emitter_sha256", id.get("emitter_sha256").cloned().unwrap()),
        (
            "pass_close_sha256",
            id.get("pass_close_sha256").cloned().unwrap(),
        ),
        ("git_revision", id.get("git_revision").cloned().unwrap()),
        ("seeds", id.get("seeds").cloned().unwrap()),
        (
            "population_manifest_sha256",
            id.get("population_manifest_sha256").cloned().unwrap(),
        ),
    ]);
    fs::write(
        root.join("legacy.json"),
        format!("{}\n", legacy.dumps_pretty(2, false, true)),
    )
    .unwrap();
    let migrate = run_bin(
        "experiment_xcii534_freeze_run",
        &["--migrate", "legacy.json", "--file", "migrated.json"],
        &root,
        &[],
    );
    assert_eq!(rc(&migrate), 0, "{}", stderr(&migrate));
    assert_eq!(
        fs::read(root.join("migrated.json")).unwrap(),
        fixture_bytes("freeze_expected/534_freeze.json")
    );

    // a legacy freeze with a mismatched population digest is refused
    copy_fixture_file(
        "freeze_expected/548_legacy.input.json",
        &root.join("legacy_bad.json"),
    );
    let bad = run_bin(
        "experiment_xcii534_freeze_run",
        &[
            "--migrate",
            "legacy_bad.json",
            "--file",
            "migrated_bad.json",
        ],
        &root,
        &[],
    );
    assert_eq!(rc(&bad), 1);
    assert!(stderr(&bad).contains("legacy population_manifest_sha256 does not match the live file"));

    // stamp-manifest
    copy_fixture_file(
        "freeze_expected/stamp_manifest.input.json",
        &root.join("stamp_in.json"),
    );
    let stamp = run_bin(
        "experiment_xcii534_freeze_run",
        &["--stamp-manifest", "stamp_in.json"],
        &root,
        &[],
    );
    assert_eq!(rc(&stamp), 0, "{}", stderr(&stamp));
    assert_eq!(
        stdout(&stamp),
        fixture_text("freeze_expected/534_stamp.out")
    );
    assert_eq!(
        fs::read(root.join("stamp_in.json")).unwrap(),
        fixture_bytes("freeze_expected/534_stamp_manifest.json")
    );
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn tampered_and_missing_freezes_are_refused() {
    let root = temp_dir("534-refusal");
    materialize_freeze_repo(&root);
    let write = run_bin("experiment_xcii534_freeze_run", &["--write"], &root, &[]);
    assert_eq!(rc(&write), 0, "{}", stderr(&write));

    // tamper identity budget and experiment_id
    let freeze_path = root.join("research/experiments/xcii534/sweep-freeze.json");
    let mut freeze = py_json::parse(
        &fs::read_to_string(&freeze_path).unwrap(),
        ParseOptions::relaxed(),
    )
    .unwrap();
    freeze
        .get_mut("identity")
        .unwrap()
        .get_mut("budgets")
        .unwrap()
        .insert("cap", J::str("999G"));
    freeze.insert("experiment_id", J::str("0".repeat(64)));
    let tampered = root.join("tamper.json");
    fs::write(
        &tampered,
        format!("{}\n", freeze.dumps_pretty(2, false, true)),
    )
    .unwrap();
    let output = run_bin(
        "experiment_xcii534_freeze_run",
        &["--check", "--file", "tamper.json"],
        &root,
        &[],
    );
    assert_eq!(rc(&output), 1);
    assert_eq!(
        stdout(&output),
        fixture_text("freeze_expected/534_tamper.out")
    );
    assert_eq!(
        stderr(&output),
        fixture_text("freeze_expected/534_tamper.err")
    );

    let missing_arg = "/tmp/tekmerion_t11_131_7f_absent.json";
    let output = run_bin(
        "experiment_xcii534_freeze_run",
        &["--check", "--file", missing_arg],
        &root,
        &[],
    );
    assert_eq!(rc(&output), 1);
    assert_eq!(
        stdout(&output),
        fixture_text("freeze_expected/534_missing.out")
    );
    assert_eq!(
        stderr(&output),
        fixture_text("freeze_expected/534_missing.err")
    );
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn sweep_main_refuses_missing_freeze() {
    let root = temp_dir("534-sweep-refusal");
    materialize_freeze_repo(&root);
    let missing_arg = "/tmp/tekmerion_t11_131_7f_absent.json";
    let output = run_bin(
        "experiment_xcii534_run_sweep",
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
        fixture_text("sweep/expected/534_missing.out")
    );
    assert_eq!(
        stderr(&output),
        fixture_text("sweep/expected/534_missing.err")
    );
    let _ = fs::remove_dir_all(&root);
}

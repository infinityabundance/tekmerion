//! Port of `research/experiments/test_experiment_identity.py` to native Rust
//! tests (T11.131.7f). Fixtures were recorded from the Python prototype; no
//! Python is invoked by these tests.

#[path = "t11_131_7f_support/mod.rs"]
mod support;

use std::fs;
use std::path::Path;
use std::process::Command;

use support::*;
use tekmerion::tools::experiment_identity::{self as identity, DECLARED_ENV};
use tekmerion::tools::py_json::{self, ParseOptions, J};

const MIRRORS: &[&str] = &[
    "emitter_sha256",
    "pass_close_sha256",
    "git_revision",
    "src_tree_sha256",
    "src_clean",
    "seeds",
    "population_manifest_sha256",
];

fn parse_fixture(rel: &str) -> J {
    py_json::parse(&fixture_text(rel), ParseOptions::relaxed()).unwrap()
}

fn write_pretty(path: &Path, value: &J) {
    fs::write(path, format!("{}\n", value.dumps_pretty(2, false, true))).unwrap();
}

fn git_output(root: &Path, args: &[&str]) -> String {
    let output = Command::new("git")
        .arg("--no-optional-locks")
        .args(args)
        .current_dir(root)
        .output()
        .unwrap();
    assert!(output.status.success());
    String::from_utf8_lossy(&output.stdout).trim().to_string()
}

#[test]
fn declared_env_matches_python_prototype_fixture() {
    let recorded = parse_fixture("identity/declared_env.json");
    let names: Vec<String> = recorded
        .as_arr()
        .unwrap()
        .iter()
        .map(|v| v.as_str().unwrap().to_string())
        .collect();
    let actual: Vec<String> = DECLARED_ENV.iter().map(|s| (*s).to_string()).collect();
    assert_eq!(actual, names);
}

#[test]
fn recorded_freeze_experiment_ids_hash_their_identities() {
    for rel in [
        "freeze_expected/533_single_freeze.json",
        "freeze_expected/534_freeze.json",
        "freeze_expected/548_freeze.json",
        "freeze_expected/555_freeze.json",
    ] {
        let freeze = parse_fixture(rel);
        let identity_value = freeze.get("identity").unwrap();
        let expected = identity::experiment_id(identity_value).unwrap();
        assert_eq!(
            freeze.get("experiment_id").unwrap().as_str(),
            Some(expected.as_str())
        );
    }
}

#[test]
fn live_identity_binds_the_head_src_tree_and_written_freeze_records_it() {
    let root = temp_dir("identity-src-binding");
    materialize_freeze_repo(&root);
    let output = run_bin("experiment_xcii534_freeze_run", &["--write"], &root, &[]);
    assert_eq!(rc(&output), 0, "{}", stderr(&output));
    assert_eq!(
        stdout(&output),
        fixture_text("freeze_expected/py_534_write.out")
    );
    let written =
        fs::read_to_string(root.join("research/experiments/xcii534/sweep-freeze.json")).unwrap();
    assert_eq!(
        written.as_bytes(),
        fixture_bytes("freeze_expected/534_freeze.json").as_slice()
    );

    let freeze = py_json::parse(&written, ParseOptions::relaxed()).unwrap();
    let head = git_output(&root, &["rev-parse", "HEAD"]);
    let tree = git_output(&root, &["rev-parse", "HEAD:src"]);
    let identity_value = freeze.get("identity").unwrap();
    assert_eq!(
        identity_value.get("git_revision").unwrap().as_str(),
        Some(head.as_str())
    );
    assert_eq!(
        identity_value.get("src_tree_sha256").unwrap().as_str(),
        Some(tree.as_str())
    );
    assert_eq!(
        identity_value.get("src_clean").unwrap().as_bool(),
        Some(true)
    );
    assert_eq!(
        freeze.get("schema").unwrap().as_str(),
        Some("tekmerion-sweep-freeze/2")
    );

    let check = run_bin("experiment_xcii534_freeze_run", &["--check"], &root, &[]);
    assert_eq!(rc(&check), 0, "{}", stderr(&check));
    assert_eq!(
        stdout(&check),
        fixture_text("freeze_expected/534_check.out")
    );
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn dirty_src_is_refused_for_freeze_check() {
    let root = temp_dir("identity-dirty-src");
    materialize_freeze_repo(&root);
    let write = run_bin("experiment_xcii534_freeze_run", &["--write"], &root, &[]);
    assert_eq!(rc(&write), 0, "{}", stderr(&write));
    fs::write(root.join("src/dirty.rs"), "// uncommitted\n").unwrap();
    let check = run_bin("experiment_xcii534_freeze_run", &["--check"], &root, &[]);
    assert_eq!(rc(&check), 1);
    assert!(
        stderr(&check).contains("working tree is dirty under src/"),
        "stderr: {}",
        stderr(&check)
    );
    let _ = fs::remove_dir_all(&root);
}

fn check_with_identity(root: &Path, base: &J, identity_value: J, needle: &str) {
    let mut record = base.clone();
    record.insert("identity", identity_value.clone());
    record.insert(
        "experiment_id",
        J::str(identity::experiment_id(&identity_value).unwrap()),
    );
    for key in MIRRORS {
        let value = identity_value.get(key).cloned().unwrap_or(J::Null);
        record.insert(key, value);
    }
    let path = root.join("candidate.json");
    write_pretty(&path, &record);
    let err = tekmerion::tools::xcii534_freeze::check_freeze(&path, root, None)
        .expect_err("mutated identity must be refused");
    assert!(err.contains(needle), "expected {needle:?} in {err:?}");
}

#[test]
fn every_changed_identity_dimension_is_refused_with_its_key() {
    let root = temp_dir("identity-dimensions");
    materialize_freeze_repo(&root);
    let write = run_bin("experiment_xcii534_freeze_run", &["--write"], &root, &[]);
    assert_eq!(rc(&write), 0, "{}", stderr(&write));
    let base = parse_fixture("freeze_expected/534_freeze.json");

    let mut identity_value = base.get("identity").cloned().unwrap();
    identity_value.insert("src_tree_sha256", J::str("0".repeat(40)));
    check_with_identity(&root, &base, identity_value, "src_tree_sha256");

    let mut identity_value = base.get("identity").cloned().unwrap();
    identity_value.insert(
        "src_clean",
        J::bool(!identity_value.get("src_clean").unwrap().as_bool().unwrap()),
    );
    check_with_identity(&root, &base, identity_value, "src_clean");

    let mut identity_value = base.get("identity").cloned().unwrap();
    let seeds = identity_value.get_mut("seeds").unwrap();
    let old = seeds
        .get("schedule_reordering")
        .and_then(J::as_i64)
        .unwrap();
    seeds.insert("schedule_reordering", J::int(old + 1));
    check_with_identity(&root, &base, identity_value, "seeds.schedule_reordering");

    let mut identity_value = base.get("identity").cloned().unwrap();
    identity_value.insert("population_manifest_sha256", J::str("0".repeat(64)));
    check_with_identity(&root, &base, identity_value, "population_manifest_sha256");

    let mut identity_value = base.get("identity").cloned().unwrap();
    if let Some(hol) = identity_value
        .get_mut("kernel")
        .and_then(|k| k.get_mut("hol_entry"))
    {
        if let Some((_, value)) = hol.as_obj_mut().and_then(|members| members.first_mut()) {
            *value = J::str("0".repeat(64));
        }
    }
    check_with_identity(&root, &base, identity_value, "kernel.hol_entry");

    let mut identity_value = base.get("identity").cloned().unwrap();
    if let Some(lib) = identity_value
        .get_mut("kernel")
        .and_then(|k| k.get_mut("library_digests"))
    {
        if let Some((_, value)) = lib.as_obj_mut().and_then(|members| members.first_mut()) {
            *value = J::str("0".repeat(64));
        }
    }
    check_with_identity(&root, &base, identity_value, "kernel.library_digests");

    let mut identity_value = base.get("identity").cloned().unwrap();
    if let Some(config) = identity_value.get_mut("configuration") {
        if let Some((_, value)) = config.as_obj_mut().and_then(|members| members.first_mut()) {
            *value = J::str("tampered");
        }
    }
    check_with_identity(
        &root,
        &base,
        identity_value,
        "configuration.TEKMERION_ALG_CLOSE",
    );

    let mut identity_value = base.get("identity").cloned().unwrap();
    identity_value
        .get_mut("budgets")
        .unwrap()
        .insert("cap", J::str("999G"));
    check_with_identity(&root, &base, identity_value, "budgets.cap");

    let mut identity_value = base.get("identity").cloned().unwrap();
    identity_value
        .get_mut("budgets")
        .unwrap()
        .insert("timeout", J::str("1"));
    check_with_identity(&root, &base, identity_value, "budgets.timeout");

    // experiment_id that does not hash its identity
    let mut record = base.clone();
    record.insert("experiment_id", J::str("f".repeat(64)));
    let path = root.join("bad_id.json");
    write_pretty(&path, &record);
    let err = tekmerion::tools::xcii534_freeze::check_freeze(&path, &root, None)
        .expect_err("bad experiment_id must be refused");
    assert!(err.contains("experiment_id"), "{err}");

    // missing freeze
    let missing = root.join("absent.json");
    let err = tekmerion::tools::xcii534_freeze::check_freeze(&missing, &root, None)
        .expect_err("missing freeze must be refused");
    assert!(err.contains("freeze file missing"), "{err}");
    let _ = fs::remove_dir_all(&root);
}

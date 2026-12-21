//! T11.131.7f integration tests: native ports of the first
//! `research/experiments` Python batch. Fixtures under `tests/fixtures/t11_131_7f`
//! were recorded from the Python prototypes; no Python is invoked by these
//! tests and no protected path or real experiment artifact is written.

#[path = "t11_131_7f_support/mod.rs"]
mod support;

use std::fs;
use std::path::{Path, PathBuf};

use support::*;
use tekmerion::tools::experiment_identity as identity;
use tekmerion::tools::py_json::{self, ParseOptions, J};
use tekmerion::tools::xcii548_validate_manifest as validate;

fn parse_json_text(text: &str) -> J {
    py_json::parse(text, ParseOptions::relaxed()).unwrap()
}

#[test]
fn freeze_548_and_555_match_python_fixtures() {
    let root = temp_dir("freeze-548-555");
    materialize_freeze_repo(&root);
    for (short, bin_name) in [
        ("548", "experiment_xcii548_freeze_run"),
        ("555", "experiment_xcii555_freeze_run"),
    ] {
        let write = run_bin(bin_name, &["--write"], &root, &[]);
        assert_eq!(rc(&write), 0, "{}", stderr(&write));
        assert_eq!(
            stdout(&write),
            fixture_text(&format!("freeze_expected/py_{short}_write.out"))
        );
        let freeze_path = root.join(format!(
            "research/experiments/xcii{short}/sweep-freeze.json"
        ));
        assert_eq!(
            fs::read(&freeze_path).unwrap(),
            fixture_bytes(&format!("freeze_expected/{short}_freeze.json"))
        );
        let check = run_bin(bin_name, &["--check"], &root, &[]);
        assert_eq!(rc(&check), 0, "{}", stderr(&check));
        assert_eq!(
            stdout(&check),
            fixture_text(&format!("freeze_expected/{short}_check.out"))
        );
    }
    // 548 legacy migration
    copy_fixture_file(
        "freeze_expected/548_legacy.input.json",
        &root.join("legacy.json"),
    );
    let migrate = run_bin(
        "experiment_xcii548_freeze_run",
        &["--migrate", "legacy.json", "--file", "migrated.json"],
        &root,
        &[],
    );
    assert_eq!(rc(&migrate), 0, "{}", stderr(&migrate));
    assert_eq!(
        stdout(&migrate),
        fixture_text("freeze_expected/548_migrate.out")
    );
    assert_eq!(
        fs::read(root.join("migrated.json")).unwrap(),
        fixture_bytes("freeze_expected/548_migrated_freeze.json")
    );
    let _ = fs::remove_dir_all(&root);
}

fn write_freezes(root: &Path) {
    for (short, bin_name) in [
        ("533", "experiment_xcii533_freeze_run"),
        ("534", "experiment_xcii534_freeze_run"),
        ("548", "experiment_xcii548_freeze_run"),
    ] {
        let output = run_bin(bin_name, &["--write"], root, &[]);
        assert_eq!(rc(&output), 0, "freeze {}: {}", short, stderr(&output));
    }
}

#[test]
fn sweep_max0_and_finalize_match_python_fixtures() {
    let root = temp_dir("sweep-max0");
    materialize_freeze_repo(&root);
    write_freezes(&root);
    fs::create_dir_all(root.join(".bench")).unwrap();
    for short in ["533", "534", "548"] {
        fs::copy(
            fixtures().join(format!("sweep/generator_alt_{short}.json")),
            root.join(format!(".bench/gen_alt_{short}.json")),
        )
        .unwrap();
        let output = run_bin(
            &format!("experiment_xcii{short}_run_sweep"),
            &[
                "--deadline-epoch",
                "9999999999",
                "--max",
                "0",
                "--generator-manifest",
                &format!(".bench/gen_alt_{short}.json"),
                "--results",
                &format!(".bench/results_{short}.jsonl"),
                "--write-manifest",
                &format!(".bench/manifest_{short}_max0.json"),
            ],
            &root,
            &[],
        );
        assert_eq!(rc(&output), 0, "{short}: {}", stderr(&output));
        assert_eq!(
            stderr(&output),
            fixture_text(&format!("sweep/expected/{short}_max0.err"))
        );
        assert_eq!(
            normalize_deadline(&stdout(&output)),
            fixture_text(&format!("sweep/expected/{short}_max0.out")),
            "{short} stdout"
        );
        assert_eq!(
            fs::read(root.join(format!(".bench/manifest_{short}_max0.json"))).unwrap(),
            fixture_bytes(&format!("sweep/expected/manifest_{short}_max0.json")),
            "{short} manifest"
        );
    }
    let _ = fs::remove_dir_all(&root);

    // Finalize 533 / 534
    let root = temp_dir("sweep-finalize");
    materialize_freeze_repo(&root);
    write_freezes(&root);
    copy_fixture_file(
        "sweep/finalize_generator_533.json",
        &root.join(".bench/xcii533/generator-manifest.json"),
    );
    copy_fixture_file(
        "sweep/results_533.jsonl",
        &root.join(".bench/xcii533/results.jsonl"),
    );
    fs::write(
        root.join("research/experiments/xcii533/variant-manifest.json"),
        "{\"stop\":\"custom stop 533\",\"variants\":[]}\n",
    )
    .unwrap();
    let out = run_bin("experiment_xcii533_finalize_sweep", &[], &root, &[]);
    assert_eq!(rc(&out), 0, "{}", stderr(&out));
    assert_eq!(
        stdout(&out),
        fixture_text("sweep/expected/533_finalize.out")
    );
    assert_eq!(
        stderr(&out),
        fixture_text("sweep/expected/533_finalize.err")
    );
    assert_eq!(
        fs::read(root.join("research/experiments/xcii533/variant-manifest.json")).unwrap(),
        fixture_bytes("sweep/expected/manifest_533_finalize.json")
    );

    copy_fixture_file(
        "sweep/finalize_generator_534.json",
        &root.join("research/experiments/xcii534/generator-manifest.json"),
    );
    fs::create_dir_all(root.join(".bench/xcii534")).unwrap();
    copy_fixture_file(
        "sweep/results_534.jsonl",
        &root.join(".bench/xcii534/results.jsonl"),
    );
    fs::write(
        root.join("research/experiments/xcii534/variant-manifest.json"),
        "{\"stop\":\"custom stop 534\",\"variants\":[]}\n",
    )
    .unwrap();
    let out = run_bin("experiment_xcii534_finalize_manifest", &[], &root, &[]);
    assert_eq!(rc(&out), 0, "{}", stderr(&out));
    assert_eq!(
        stdout(&out),
        fixture_text("sweep/expected/534_finalize.out")
    );
    assert_eq!(
        stderr(&out),
        fixture_text("sweep/expected/534_finalize.err")
    );
    assert_eq!(
        fs::read(root.join("research/experiments/xcii534/variant-manifest.json")).unwrap(),
        fixture_bytes("sweep/expected/manifest_534_finalize.json")
    );
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn sweep_refuses_missing_and_blended_freezes() {
    let root = temp_dir("sweep-refusals");
    materialize_freeze_repo(&root);
    for short in ["548"] {
        let output = run_bin(
            &format!("experiment_xcii{short}_run_sweep"),
            &[
                "--deadline-epoch",
                "9999999999",
                "--freeze-file",
                "/tmp/tekmerion_t11_131_7f_absent.json",
            ],
            &root,
            &[],
        );
        assert_eq!(rc(&output), 2);
        assert_eq!(
            stdout(&output),
            fixture_text(&format!("sweep/expected/{short}_missing.out"))
        );
        assert_eq!(
            stderr(&output),
            fixture_text(&format!("sweep/expected/{short}_missing.err"))
        );
    }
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
fn receipt_append_write_and_s9_match_python_fixtures() {
    let root = temp_dir("receipts");
    fs::create_dir_all(root.join("research/experiments/xcii533")).unwrap();
    fs::create_dir_all(root.join("research/receipts")).unwrap();
    copy_fixture_file(
        "receipts/manifest.json",
        &root.join("research/experiments/xcii533/variant-manifest.json"),
    );
    write_receipt_bench(&root, ".bench/xcii533");
    let initial = fixtures().join("receipts/initial_receipt.md");
    let receipt = root.join("research/receipts/xcii533-heldout-seed.md");
    fs::copy(&initial, &receipt).unwrap();
    let append = run_bin("experiment_xcii533_append_receipt", &[], &root, &[]);
    assert_eq!(rc(&append), 0, "{}", stderr(&append));
    assert_eq!(
        stdout(&append),
        fixture_text("receipts/expected/append.out")
    );
    assert_eq!(
        fs::read(&receipt).unwrap(),
        fixture_bytes("receipts/expected/append_receipt.md")
    );

    fs::copy(&initial, &receipt).unwrap();
    let write = run_bin("experiment_xcii533_write_receipt", &[], &root, &[]);
    assert_eq!(rc(&write), 0, "{}", stderr(&write));
    assert_eq!(stdout(&write), fixture_text("receipts/expected/write.out"));
    assert_eq!(
        fs::read(&receipt).unwrap(),
        fixture_bytes("receipts/expected/write_receipt.md")
    );
    let _ = fs::remove_dir_all(&root);

    // s9 uses the deterministic freeze template.
    let root = temp_dir("receipts-s9");
    materialize_freeze_repo(&root);
    // Match the prototype tree's untracked entries that the Python recording
    // captured in the §9 git-status block (scratch placeholders in the temp repo).
    fs::create_dir_all(root.join("research/experiments/__pycache__")).unwrap();
    fs::write(
        root.join("research/experiments/__pycache__/placeholder.pyc"),
        "x\n",
    )
    .unwrap();
    fs::write(
        root.join("research/experiments/experiment_identity.py"),
        "# scratch placeholder\n",
    )
    .unwrap();
    fs::create_dir_all(root.join("research/receipts")).unwrap();
    copy_fixture_file(
        "receipts/manifest_s9.json",
        &root.join("research/experiments/xcii533/variant-manifest.json"),
    );
    copy_fixture_file(
        "freeze_expected/533_single_freeze.json",
        &root.join("research/experiments/xcii533/sweep-freeze.json"),
    );
    copy_fixture_file(
        "receipts/bench/resource_before_t1192.txt",
        &root.join(".bench/xcii533/resource_before_t1192.txt"),
    );
    let receipt = root.join("research/receipts/xcii533-heldout-seed.md");
    fs::copy(fixtures().join("receipts/initial_receipt.md"), &receipt).unwrap();
    let s9 = run_bin("experiment_xcii533_append_receipt_s9", &[], &root, &[]);
    assert_eq!(rc(&s9), 0, "{}", stderr(&s9));
    assert_eq!(stdout(&s9), fixture_text("receipts/expected/s9.out"));
    assert_eq!(stderr(&s9), fixture_text("receipts/expected/s9.err"));
    assert_eq!(
        fs::read(&receipt).unwrap(),
        fixture_bytes("receipts/expected/s9_receipt.md")
    );
    let duplicate = run_bin("experiment_xcii533_append_receipt_s9", &[], &root, &[]);
    assert_eq!(rc(&duplicate), 5);
    assert_eq!(
        stdout(&duplicate),
        fixture_text("receipts/expected/s9_dup.out")
    );
    assert_eq!(
        stderr(&duplicate),
        fixture_text("receipts/expected/s9_dup.err")
    );
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn verify_rerun_matches_python_fixtures() {
    let root = temp_dir("verify-rerun");
    fs::create_dir_all(root.join("research/experiments/xcii464")).unwrap();
    fs::create_dir_all(root.join(".bench/xcii533")).unwrap();
    copy_fixture_file(
        "rerun/committed.json",
        &root.join("research/experiments/xcii464/manifest.json"),
    );
    copy_fixture_file(
        "rerun/rerun_ok.json",
        &root.join(".bench/xcii533/repro_default_manifest.json"),
    );
    let ok = run_bin("experiment_xcii533_verify_rerun", &[], &root, &[]);
    assert_eq!(rc(&ok), 0, "{}", stderr(&ok));
    assert_eq!(
        normalize_root(&stdout(&ok), &root),
        fixture_text("rerun/expected/ok.out")
    );
    assert_eq!(stderr(&ok), fixture_text("rerun/expected/ok.err"));

    copy_fixture_file(
        "rerun/rerun_bad.json",
        &root.join(".bench/xcii533/repro_default_manifest.json"),
    );
    let bad = run_bin("experiment_xcii533_verify_rerun", &[], &root, &[]);
    assert_eq!(rc(&bad), 1);
    assert_eq!(stdout(&bad), fixture_text("rerun/expected/bad.out"));
    assert_eq!(stderr(&bad), fixture_text("rerun/expected/bad.err"));
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn xcii555_make_permuted_and_verify_perm_match_python() {
    let root = temp_dir("xcii555");
    fs::create_dir_all(root.join(".bench/s2n-bignum/arm/p256")).unwrap();
    copy_fixture_file(
        "xcii555/make_permuted/source.txt",
        &root.join(".bench/s2n-bignum/arm/p256/bignum_demont_p256.S"),
    );
    let stdout_run = run_bin(
        "experiment_xcii555_make_permuted",
        &["--stdout"],
        &root,
        &[],
    );
    assert_eq!(rc(&stdout_run), 0, "{}", stderr(&stdout_run));
    assert_eq!(
        stdout(&stdout_run).as_bytes(),
        fixture_bytes("xcii555/make_permuted/expected_output.txt").as_slice()
    );
    let write = run_bin("experiment_xcii555_make_permuted", &[], &root, &[]);
    assert_eq!(rc(&write), 0, "{}", stderr(&write));
    assert_eq!(
        normalize_root(&stdout(&write), &root),
        fixture_text("xcii555/make_permuted/write.out")
    );
    assert_eq!(
        fs::read(root.join(".bench/xcii555/demont_p256_perm.S")).unwrap(),
        fixture_bytes("xcii555/make_permuted/expected_output.txt")
    );
    copy_fixture_file(
        "xcii555/make_permuted/bad_source.txt",
        &root.join(".bench/s2n-bignum/arm/p256/bignum_demont_p256.S"),
    );
    let bad = run_bin(
        "experiment_xcii555_make_permuted",
        &["--stdout"],
        &root,
        &[],
    );
    assert_eq!(rc(&bad), 1);
    assert_eq!(stdout(&bad), "");
    assert_eq!(
        normalize_root(&stderr(&bad), &root),
        fixture_text("xcii555/make_permuted/bad.err")
    );
    let _ = fs::remove_dir_all(&root);

    // verify_perm with the committed fake llvm-objdump
    let root = temp_dir("xcii555-verify");
    let bench = root.join(".bench/xcii555");
    fs::create_dir_all(&bench).unwrap();
    fs::write(bench.join("reasm_baseline.o"), "x\n").unwrap();
    fs::write(bench.join("demont_p256_perm.o"), "x\n").unwrap();
    copy_fixture_file(
        "xcii555/verify_perm/reasm_baseline.dis",
        &bench.join("reasm_baseline.o.dis"),
    );
    copy_fixture_file(
        "xcii555/verify_perm/perm.dis",
        &bench.join("demont_p256_perm.o.dis"),
    );
    let fakebin = fixtures().join("xcii555/verify_perm/fakebin");
    let ok = run_bin_with_path(
        "experiment_xcii555_evidence_verify_perm",
        &[],
        &root,
        &[],
        Some(&fakebin),
    );
    assert_eq!(rc(&ok), 0, "{}", stderr(&ok));
    assert_eq!(
        stdout(&ok),
        fixture_text("xcii555/verify_perm/expected/ok_recorded.out")
    );
    copy_fixture_file(
        "xcii555/verify_perm/perm_mismatch.dis",
        &bench.join("demont_p256_perm.o.dis"),
    );
    let fail = run_bin_with_path(
        "experiment_xcii555_evidence_verify_perm",
        &[],
        &root,
        &[],
        Some(&fakebin),
    );
    assert_eq!(rc(&fail), 1);
    assert_eq!(
        stdout(&fail),
        fixture_text("xcii555/verify_perm/expected/fail.out")
    );
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn run_generation_missing_input_refusals_match_python() {
    let root = temp_dir("run-generation-missing");
    for (short, bin_name) in [
        ("534", "experiment_xcii534_run_generation"),
        ("548", "experiment_xcii548_run_generation"),
    ] {
        let output = run_bin(bin_name, &[], &root, &[]);
        assert_eq!(rc(&output), 2, "{short}: {}", stderr(&output));
        assert_eq!(stdout(&output), "");
        assert_eq!(
            normalize_root(&stderr(&output), &root),
            fixture_text(&format!("rungen/{short}_missing.err")),
            "{short} stderr"
        );
    }
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn generate_variants_missing_input_refusal_matches_python() {
    let root = temp_dir("generate-missing");
    copy_tree(
        &fixtures().join("generate/missing_repo/research"),
        &root.join("research"),
    );
    // strip .fixture suffixes
    for dir in [
        "research/experiments/xcii464/generate_variants.py",
        "research/experiments/xcii464/asm_mutations.py",
    ] {
        let target = root.join(dir);
        let source = PathBuf::from(format!("{}.fixture", target.display()));
        fs::rename(source, target).unwrap();
    }
    let output = run_bin("experiment_xcii464_generate_variants", &[], &root, &[]);
    assert_eq!(rc(&output), 2);
    assert_eq!(stdout(&output), "");
    assert_eq!(
        normalize_root(&stderr(&output), &root),
        fixture_text("generate/missing_inputs.err")
    );
    let _ = fs::remove_dir_all(&root);
}

fn build_valid_548_manifest() -> J {
    let mut rows: Vec<J> = Vec::new();
    let mut add_row = |phase: &str, operator: &str, index: i64, status: &str| {
        rows.push(J::obj(vec![
            ("phase", J::str(phase)),
            ("operator", J::str(operator)),
            ("index", J::int(index)),
            ("kernel_status", J::str(status)),
            ("drift_reason", J::str("fixture")),
        ]));
    };
    for i in 0..29 {
        add_row("pre-drift", "schedule_reordering", i, "checked");
    }
    for i in 29..50 {
        add_row("pre-drift", "schedule_reordering", i, "tactic-failed");
    }
    for i in 0..18 {
        add_row("pre-drift", "instruction_substitution", i, "checked");
    }
    for i in 0..30 {
        add_row("post-drift", "instruction_substitution", i, "checked");
    }
    for i in 0..21 {
        add_row("post-drift", "register_permutation", i, "checked");
    }
    for i in 21..50 {
        add_row("post-drift", "register_permutation", i, "not-run");
    }
    let counter = |total: i64, checked: i64, failed: i64, not_run: i64| {
        J::obj(vec![
            ("total", J::int(total)),
            ("checked", J::int(checked)),
            ("failed", J::int(failed)),
            ("not_run", J::int(not_run)),
            ("crashed", J::int(0)),
        ])
    };
    J::obj(vec![
        (
            "pre_drift_counts",
            J::obj(vec![
                ("schedule_reordering", counter(50, 29, 21, 0)),
                ("instruction_substitution", counter(18, 18, 0, 0)),
            ]),
        ),
        (
            "post_drift_counts",
            J::obj(vec![
                ("instruction_substitution", counter(30, 30, 0, 0)),
                ("register_permutation", counter(50, 21, 0, 29)),
            ]),
        ),
        ("variants", J::arr(rows)),
    ])
}

#[test]
fn validate_manifest_accepts_reconciled_and_refuses_tampering() {
    let root = temp_dir("validate-548");
    let valid = build_valid_548_manifest();
    assert!(validate::validate(&valid).is_empty());
    let path = root.join("variant-manifest.json");
    fs::write(&path, format!("{}\n", valid.dumps_pretty(2, false, true))).unwrap();
    let output = run_bin(
        "experiment_xcii548_validate_manifest",
        &["variant-manifest.json"],
        &root,
        &[],
    );
    assert_eq!(rc(&output), 0, "{}", stderr(&output));
    assert_eq!(
        stdout(&output),
        "validate_manifest: OK variant-manifest.json (pre-drift + post-drift counts reconcile with the receipt)\n"
    );

    let mut tampered = valid.clone();
    if let Some(rows) = tampered.get_mut("variants").and_then(J::as_arr_mut) {
        rows[0].insert("phase", J::str("post-drift"));
    }
    let problems = validate::validate(&tampered);
    assert!(!problems.is_empty());
    assert!(problems
        .iter()
        .any(|p| p.contains("pre_drift_counts") || p.contains("post_drift_counts")));
    let bad_path = root.join("bad.json");
    fs::write(
        &bad_path,
        format!("{}\n", tampered.dumps_pretty(2, false, true)),
    )
    .unwrap();
    let output = run_bin(
        "experiment_xcii548_validate_manifest",
        &["bad.json"],
        &root,
        &[],
    );
    assert_eq!(rc(&output), 1);
    assert!(stderr(&output).starts_with("validate_manifest: REFUSED bad.json"));
    let _ = fs::remove_dir_all(&root);
    let _ = identity::canonical_json(&J::Null).unwrap();
    let _ = parse_json_text("{}");
}

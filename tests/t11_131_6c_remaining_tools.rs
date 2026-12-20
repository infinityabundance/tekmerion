//! T11.131.6c integration tests: native Rust ports of the remaining
//! attempt-ledger, reserve-v4-metadata, clean-provenance-status and variant
//! manifest tooling.
//!
//! Fixtures under `tests/fixtures/t11_131_6c/` were recorded from the Python
//! prototypes before the port; these tests invoke only native Rust binaries
//! and run without a Python runtime. All write-mode tests operate on temporary
//! copies of compact fixtures; no real sealed evidence, protected path,
//! network or proof action is touched.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::atomic::{AtomicU64, Ordering};

use tekmerion::tools::sha256;

static COUNTER: AtomicU64 = AtomicU64::new(0);

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn fixtures() -> PathBuf {
    repo_root().join("tests/fixtures/t11_131_6c")
}

fn temp_dir(tag: &str) -> PathBuf {
    let path = std::env::temp_dir().join(format!(
        "tekmerion-t11-131-6c-{tag}-{}-{}",
        std::process::id(),
        COUNTER.fetch_add(1, Ordering::SeqCst)
    ));
    let _ = fs::remove_dir_all(&path);
    fs::create_dir_all(&path).unwrap();
    path
}

fn copy_dir(source: &Path, destination: &Path) {
    fs::create_dir_all(destination).unwrap();
    for entry in fs::read_dir(source).unwrap_or_else(|e| panic!("read {}: {e}", source.display())) {
        let entry = entry.unwrap();
        let target = destination.join(entry.file_name());
        if entry.path().is_dir() {
            copy_dir(&entry.path(), &target);
        } else {
            fs::copy(entry.path(), &target).unwrap();
        }
    }
}

fn fixture_copy(test: &str, root_name: &str) -> PathBuf {
    let tmp = temp_dir(&format!("{test}-{root_name}"));
    copy_dir(&fixtures().join(test).join(root_name), &tmp);
    tmp
}

fn stdout(output: &Output) -> String {
    String::from_utf8_lossy(&output.stdout).into_owned()
}

fn stderr(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

fn fixture_text(rel: &str) -> String {
    let path = fixtures().join(rel);
    fs::read_to_string(&path).unwrap_or_else(|e| panic!("fixture {}: {e}", path.display()))
}

fn run_in(bin: &str, args: &[&str], cwd: &Path, envs: &[(&str, &str)]) -> Output {
    let mut command = Command::new(bin);
    command.args(args).current_dir(cwd);
    for (key, value) in envs {
        command.env(key, value);
    }
    command
        .output()
        .unwrap_or_else(|error| panic!("running {bin}: {error}"))
}

fn assert_file_eq(actual: &Path, expected: &Path) {
    let got = fs::read(actual).unwrap_or_else(|e| panic!("read {}: {e}", actual.display()));
    let want = fs::read(expected).unwrap_or_else(|e| panic!("read {}: {e}", expected.display()));
    assert_eq!(
        sha256::hex(&got),
        sha256::hex(&want),
        "file bytes differ: {} vs {}",
        actual.display(),
        expected.display()
    );
    assert_eq!(got, want, "{} != {}", actual.display(), expected.display());
}

// ---------------------------------------------------------------------------
// attempt_ledger
// ---------------------------------------------------------------------------

#[test]
fn attempt_ledger_parity_and_refusals() {
    let bin = env!("CARGO_BIN_EXE_attempt_ledger");
    let fix = fixtures().join("attempt_ledger");
    let root = fixture_copy("attempt_ledger", "root");
    let ok_text = "checking...\n===VERDICT=== status=checked theorem=DEMO_CORRECT conclusion_sha256=0000000000000000000000000000000000000000000000000000000000000000 hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=1111111111111111111111111111111111111111111111111111111111111111\n";

    let a = [
        "--task",
        "demo.task.DEMO_CORRECT",
        "--arch",
        "x86",
        "--default-constructor",
        "X86_MK_EXEC_RULE",
    ];
    let mut args = vec![
        "init",
        "--ledger",
        "ledger_ok.json",
        "--attempt-budget",
        "2",
    ];
    args.extend(a);
    let out = run_in(bin, &args, &root, &[]);
    assert_eq!(out.status.code(), Some(0), "{}", stderr(&out));
    assert_eq!(stdout(&out), fixture_text("attempt_ledger/init_stdout.txt"));

    let mut args = vec![
        "record",
        "--ledger",
        "ledger_ok.json",
        "--constructor",
        "X86_MK_EXEC_RULE",
        "--kernel-rc",
        "1",
        "--transcript",
        "transcripts/fail_x86.txt",
    ];
    args.extend(a);
    let out = run_in(bin, &args, &root, &[]);
    assert_eq!(out.status.code(), Some(0), "{}", stderr(&out));
    assert_eq!(
        stdout(&out),
        fixture_text("attempt_ledger/record1_stdout.txt")
    );
    assert_file_eq(
        &root.join("ledger_ok.json"),
        &fix.join("ledger_after_record1.json"),
    );

    let mut args = vec![
        "record",
        "--ledger",
        "ledger_ok.json",
        "--constructor",
        "X86_MK_CORE_EXEC_RULE",
        "--switch-kind",
        "automatic_retry",
        "--kernel-rc",
        "0",
        "--transcript",
        "transcripts/ok.txt",
    ];
    args.extend(a);
    let out = run_in(bin, &args, &root, &[]);
    assert_eq!(out.status.code(), Some(0), "{}", stderr(&out));
    assert_eq!(
        stdout(&out),
        fixture_text("attempt_ledger/record2_stdout.txt")
    );
    assert_file_eq(
        &root.join("ledger_ok.json"),
        &fix.join("ledger_after_record2.json"),
    );

    let out = run_in(
        bin,
        &[
            "finalize",
            "--ledger",
            "ledger_ok.json",
            "--outcome",
            "checked",
        ],
        &root,
        &[],
    );
    assert_eq!(out.status.code(), Some(0), "{}", stderr(&out));
    assert_eq!(
        stdout(&out),
        fixture_text("attempt_ledger/finalize_stdout.txt")
    );
    assert_eq!(
        stderr(&out),
        fixture_text("attempt_ledger/finalize_stderr.txt")
    );
    assert_file_eq(
        &root.join("ledger_ok.json"),
        &fix.join("ledger_final_ok.json"),
    );

    let out = run_in(
        bin,
        &[
            "validate",
            "--ledger",
            "ledger_ok.json",
            "--expect-outcome",
            "checked",
        ],
        &root,
        &[],
    );
    assert_eq!(out.status.code(), Some(0), "{}", stderr(&out));
    assert_eq!(
        stdout(&out),
        fixture_text("attempt_ledger/validate_ok_stdout.txt")
    );
    let out = run_in(bin, &["summary", "--ledger", "ledger_ok.json"], &root, &[]);
    assert_eq!(out.status.code(), Some(0), "{}", stderr(&out));
    assert_eq!(
        stdout(&out),
        fixture_text("attempt_ledger/summary_ok_stdout.txt")
    );

    // Manual switch path (explicit constructor with hand-choice accounting).
    let m = [
        "--task",
        "demo.manual.M",
        "--arch",
        "x86",
        "--default-constructor",
        "X86_MK_EXEC_RULE",
    ];
    let mut args = vec!["init", "--ledger", "ledger_manual.json"];
    args.extend(m);
    let out = run_in(bin, &args, &root, &[]);
    assert_eq!(out.status.code(), Some(0), "{}", stderr(&out));
    let mut args = vec![
        "record",
        "--ledger",
        "ledger_manual.json",
        "--constructor",
        "X86_MK_CORE_EXEC_RULE",
        "--explicit-constructor",
        "--kernel-rc",
        "1",
        "--transcript",
        "transcripts/tactic_fail.txt",
        "--adjudicator-rc",
        "2",
    ];
    args.extend(m);
    let out = run_in(bin, &args, &root, &[]);
    assert_eq!(out.status.code(), Some(0), "{}", stderr(&out));
    assert_eq!(
        stdout(&out),
        fixture_text("attempt_ledger/manual_record_stdout.txt")
    );
    let out = run_in(
        bin,
        &[
            "finalize",
            "--ledger",
            "ledger_manual.json",
            "--outcome",
            "refused",
        ],
        &root,
        &[],
    );
    assert_eq!(out.status.code(), Some(0), "{}", stderr(&out));
    assert_eq!(
        stdout(&out),
        fixture_text("attempt_ledger/manual_finalize_stdout.txt")
    );
    assert_eq!(
        stderr(&out),
        fixture_text("attempt_ledger/manual_finalize_stderr.txt")
    );
    assert_file_eq(
        &root.join("ledger_manual.json"),
        &fix.join("ledger_manual_final.json"),
    );
    let out = run_in(
        bin,
        &[
            "validate",
            "--ledger",
            "ledger_manual.json",
            "--expect-outcome",
            "refused",
            "--require-failure-information",
        ],
        &root,
        &[],
    );
    assert_eq!(out.status.code(), Some(0), "{}", stderr(&out));
    assert_eq!(
        stdout(&out),
        fixture_text("attempt_ledger/manual_validate_stdout.txt")
    );

    // Bounded long failure message.
    let l = [
        "--task",
        "long",
        "--arch",
        "arm",
        "--default-constructor",
        "ARM_MK_EXEC_RULE",
    ];
    let mut args = vec!["init", "--ledger", "ledger_long.json"];
    args.extend(l);
    let out = run_in(bin, &args, &root, &[]);
    assert_eq!(out.status.code(), Some(0), "{}", stderr(&out));
    let mut args = vec![
        "record",
        "--ledger",
        "ledger_long.json",
        "--constructor",
        "ARM_MK_EXEC_RULE",
        "--kernel-rc",
        "1",
        "--transcript",
        "transcripts/long.txt",
    ];
    args.extend(l);
    let out = run_in(bin, &args, &root, &[]);
    assert_eq!(out.status.code(), Some(0), "{}", stderr(&out));
    assert_eq!(
        stdout(&out),
        fixture_text("attempt_ledger/long_record_stdout.txt")
    );
    assert_file_eq(
        &root.join("ledger_long.json"),
        &fix.join("ledger_long.json"),
    );

    // Refusals.
    let mut args = vec!["init", "--ledger", "ledger_ok.json"];
    args.extend(a);
    let out = run_in(bin, &args, &root, &[]);
    assert_eq!(out.status.code(), Some(1));
    assert_eq!(
        stderr(&out),
        fixture_text("attempt_ledger/refuse_existing_ledger_stderr.txt")
    );
    let out = run_in(
        bin,
        &[
            "record",
            "--ledger",
            "ledger_missing.json",
            "--task",
            "t",
            "--arch",
            "x86",
            "--default-constructor",
            "X86_MK_EXEC_RULE",
            "--constructor",
            "X86_MK_EXEC_RULE",
            "--kernel-rc",
            "1",
            "--transcript",
            "transcripts/nope.txt",
        ],
        &root,
        &[],
    );
    assert_eq!(out.status.code(), Some(1));
    assert_eq!(
        stderr(&out),
        fixture_text("attempt_ledger/refuse_missing_transcript_stderr.txt")
    );
    let out = run_in(
        bin,
        &[
            "record",
            "--ledger",
            "ledger_badswitch.json",
            "--task",
            "t",
            "--arch",
            "x86",
            "--default-constructor",
            "X86_MK_EXEC_RULE",
            "--constructor",
            "X86_MK_CORE_EXEC_RULE",
            "--kernel-rc",
            "1",
            "--transcript",
            "transcripts/ok.txt",
        ],
        &root,
        &[],
    );
    assert_eq!(out.status.code(), Some(1));
    assert_eq!(
        stderr(&out),
        fixture_text("attempt_ledger/refuse_manual_not_explicit_stderr.txt")
    );

    // Tampered transcript is refused by validation.
    fs::copy(
        fix.join("ledger_final_ok.json"),
        root.join("ledger_tamper.json"),
    )
    .unwrap();
    fs::write(root.join("transcripts/ok.txt"), b"tampered\n").unwrap();
    let out = run_in(
        bin,
        &[
            "validate",
            "--ledger",
            "ledger_tamper.json",
            "--expect-outcome",
            "checked",
        ],
        &root,
        &[],
    );
    assert_eq!(out.status.code(), Some(1));
    assert_eq!(
        stderr(&out),
        fixture_text("attempt_ledger/validate_tampered_stderr.txt")
    );
    assert_eq!(
        stdout(&out),
        fixture_text("attempt_ledger/validate_tampered_stdout.txt")
    );
    fs::write(root.join("transcripts/ok.txt"), ok_text).unwrap();

    let out = run_in(
        bin,
        &["validate", "--ledger", "ledger_nope.json"],
        &root,
        &[],
    );
    assert_eq!(out.status.code(), Some(1));
    assert_eq!(
        stderr(&out),
        fixture_text("attempt_ledger/validate_missing_stderr.txt")
    );
    let out = run_in(
        bin,
        &["summary", "--ledger", "ledger_nope.json"],
        &root,
        &[],
    );
    assert_eq!(out.status.code(), Some(1));
    assert!(stderr(&out).starts_with("attempt_ledger: REFUSED:"));
    let _ = fs::remove_dir_all(&root);
}

// ---------------------------------------------------------------------------
// reserve_v4_metadata
// ---------------------------------------------------------------------------

#[test]
fn reserve_v4_metadata_parity_and_refusals() {
    let bin = env!("CARGO_BIN_EXE_reserve_v4_metadata");
    let fix = fixtures().join("reserve_v4_metadata");
    let root = fixture_copy("reserve_v4_metadata", "root");
    let root_s = root.to_string_lossy().into_owned();
    let out = run_in(
        bin,
        &["--root", &root_s, "--write-contracts", "--write-witnesses"],
        &root,
        &[],
    );
    assert_eq!(out.status.code(), Some(0), "{}", stderr(&out));
    assert_eq!(
        stdout(&out),
        fixture_text("reserve_v4_metadata/write_stdout.txt")
    );
    assert_eq!(
        stderr(&out),
        fixture_text("reserve_v4_metadata/write_stderr.txt")
    );
    assert_file_eq(
        &root.join("research/axis-a/reserve-target-contracts-v4.json"),
        &fix.join("expected_contracts.json"),
    );
    assert_file_eq(
        &root.join("research/axis-a/reserve-shape-witnesses.json"),
        &fix.join("expected_witnesses.json"),
    );
    let out = run_in(bin, &["--root", &root_s, "--check"], &root, &[]);
    assert_eq!(out.status.code(), Some(0), "{}", stderr(&out));
    assert_eq!(
        stdout(&out),
        fixture_text("reserve_v4_metadata/check_stdout.txt")
    );

    let drift_root = fixture_copy("reserve_v4_metadata", "root_drift");
    let drift_s = drift_root.to_string_lossy().into_owned();
    let out = run_in(bin, &["--root", &drift_s, "--check"], &drift_root, &[]);
    assert_eq!(out.status.code(), Some(1));
    assert_eq!(
        stderr(&out),
        fixture_text("reserve_v4_metadata/drift_stderr.txt")
    );

    let unsorted_root = fixture_copy("reserve_v4_metadata", "root_unsorted");
    let unsorted_s = unsorted_root.to_string_lossy().into_owned();
    let out = run_in(
        bin,
        &["--root", &unsorted_s, "--write-contracts"],
        &unsorted_root,
        &[],
    );
    assert_eq!(out.status.code(), Some(1));
    assert_eq!(
        stderr(&out),
        fixture_text("reserve_v4_metadata/unsorted_stderr.txt")
    );

    let missing_root = fixture_copy("reserve_v4_metadata", "root_missing");
    let missing_s = missing_root.to_string_lossy().into_owned();
    let out = run_in(
        bin,
        &["--root", &missing_s, "--write-contracts"],
        &missing_root,
        &[],
    );
    assert_eq!(out.status.code(), Some(1));
    assert!(stderr(&out).starts_with("reserve_v4_metadata: input missing: "));
    assert!(stderr(&out).ends_with("/.bench/problems.json\n"));
    let _ = fs::remove_dir_all(&root);
    let _ = fs::remove_dir_all(&drift_root);
    let _ = fs::remove_dir_all(&unsorted_root);
    let _ = fs::remove_dir_all(&missing_root);
}

// ---------------------------------------------------------------------------
// clean_provenance_status
// ---------------------------------------------------------------------------

#[test]
fn clean_provenance_status_parity_and_refusals() {
    let bin = env!("CARGO_BIN_EXE_clean_provenance_status");
    let fix = fixtures().join("clean_provenance_status");
    let root = fixture_copy("clean_provenance_status", "root");
    let root_s = root.to_string_lossy().into_owned();
    fs::remove_file(root.join("research/axis-a/clean-provenance-status.json")).unwrap();
    fs::remove_file(root.join("research/axis-a/clean-provenance-status.md")).unwrap();

    let out = run_in(bin, &["--root", &root_s], &root, &[]);
    assert_eq!(out.status.code(), Some(0), "{}", stderr(&out));
    assert_eq!(
        stdout(&out),
        fixture_text("clean_provenance_status/summary_stdout.txt")
    );
    let out = run_in(bin, &["--root", &root_s, "--write"], &root, &[]);
    assert_eq!(out.status.code(), Some(0), "{}", stderr(&out));
    assert_eq!(
        stdout(&out),
        fixture_text("clean_provenance_status/write_stdout.txt")
    );
    assert_file_eq(
        &root.join("research/axis-a/clean-provenance-status.json"),
        &fix.join("expected_status.json"),
    );
    assert_file_eq(
        &root.join("research/axis-a/clean-provenance-status.md"),
        &fix.join("expected_status.md"),
    );
    let out = run_in(bin, &["--root", &root_s, "--check"], &root, &[]);
    assert_eq!(out.status.code(), Some(0), "{}", stderr(&out));
    assert_eq!(
        stdout(&out),
        fixture_text("clean_provenance_status/check_stdout.txt")
    );

    let drift_root = fixture_copy("clean_provenance_status", "root_drift");
    let drift_s = drift_root.to_string_lossy().into_owned();
    let out = run_in(bin, &["--root", &drift_s, "--check"], &drift_root, &[]);
    assert_eq!(out.status.code(), Some(1));
    assert_eq!(
        stderr(&out),
        fixture_text("clean_provenance_status/drift_stderr.txt")
    );

    let missing_root = fixture_copy("clean_provenance_status", "root_missing");
    let missing_s = missing_root.to_string_lossy().into_owned();
    let out = run_in(bin, &["--root", &missing_s, "--check"], &missing_root, &[]);
    assert_eq!(out.status.code(), Some(1));
    assert_eq!(
        stderr(&out),
        fixture_text("clean_provenance_status/missing_stderr.txt")
    );

    let refuse_root = fixture_copy("clean_provenance_status", "root_refuse");
    let refuse_s = refuse_root.to_string_lossy().into_owned();
    let out = run_in(bin, &["--root", &refuse_s], &refuse_root, &[]);
    assert_eq!(out.status.code(), Some(2));
    assert_eq!(
        stderr(&out),
        fixture_text("clean_provenance_status/refuse_stderr.txt")
    );
    let _ = fs::remove_dir_all(&root);
    let _ = fs::remove_dir_all(&drift_root);
    let _ = fs::remove_dir_all(&missing_root);
    let _ = fs::remove_dir_all(&refuse_root);
}

// ---------------------------------------------------------------------------
// variant_manifest
// ---------------------------------------------------------------------------

#[test]
fn variant_manifest_parity_and_refusals() {
    let bin = env!("CARGO_BIN_EXE_variant_manifest");
    let fix = fixtures().join("variant_manifest");
    let root = fixture_copy("variant_manifest", "root");
    let root_s = root.to_string_lossy().into_owned();
    let envs = [("TEKMERION_REPO_ROOT", root_s.as_str())];
    let out = run_in(bin, &[], &root, &envs);
    assert_eq!(out.status.code(), Some(0), "{}", stderr(&out));
    assert_eq!(
        stdout(&out),
        fixture_text("variant_manifest/expected_stdout.txt")
    );
    assert_file_eq(
        &root.join("research/experiments/xcii464/variant-manifest.json"),
        &fix.join("expected_variant_manifest.json"),
    );
    assert_file_eq(
        &root.join("research/experiments/xcii464/variant-manifest.md"),
        &fix.join("expected_variant_manifest.md"),
    );

    let digest_root = fixture_copy("variant_manifest", "root_digest_mismatch");
    let digest_s = digest_root.to_string_lossy().into_owned();
    let out = run_in(
        bin,
        &[],
        &digest_root,
        &[("TEKMERION_REPO_ROOT", &digest_s)],
    );
    assert_eq!(out.status.code(), Some(1));
    assert_eq!(
        stderr(&out),
        fixture_text("variant_manifest/digest_mismatch_stderr.txt")
    );

    let missing_root = fixture_copy("variant_manifest", "root_missing_verdict");
    let missing_s = missing_root.to_string_lossy().into_owned();
    let out = run_in(
        bin,
        &[],
        &missing_root,
        &[("TEKMERION_REPO_ROOT", &missing_s)],
    );
    assert_eq!(out.status.code(), Some(1));
    assert_eq!(
        stderr(&out),
        fixture_text("variant_manifest/missing_verdict_stderr.txt")
    );

    let wrong_root = fixture_copy("variant_manifest", "root_wrong_object");
    let wrong_s = wrong_root.to_string_lossy().into_owned();
    let out = run_in(bin, &[], &wrong_root, &[("TEKMERION_REPO_ROOT", &wrong_s)]);
    assert_eq!(out.status.code(), Some(1));
    let normalized = stderr(&out).replace(&wrong_s, "@ROOT@");
    assert_eq!(
        normalized,
        fixture_text("variant_manifest/wrong_object_stderr.txt")
    );
    let _ = fs::remove_dir_all(&root);
    let _ = fs::remove_dir_all(&digest_root);
    let _ = fs::remove_dir_all(&missing_root);
    let _ = fs::remove_dir_all(&wrong_root);
}

// ---------------------------------------------------------------------------
// variant_target_manifest
// ---------------------------------------------------------------------------

#[test]
fn variant_target_manifest_parity_and_refusals() {
    let bin = env!("CARGO_BIN_EXE_variant_target_manifest");
    let fix = fixtures().join("variant_target_manifest");
    let root = fixture_copy("variant_target_manifest", "root");
    let root_s = root.to_string_lossy().into_owned();
    fs::remove_file(root.join("research/experiments/xcii464/variant-target-manifests.json"))
        .unwrap();
    fs::remove_file(root.join("research/experiments/xcii533/variant-target-manifests.json"))
        .unwrap();
    let out = run_in(bin, &["--root", &root_s], &root, &[]);
    assert_eq!(out.status.code(), Some(0), "{}", stderr(&out));
    assert_eq!(
        stdout(&out),
        fixture_text("variant_target_manifest/gen_stdout.txt")
    );
    assert_file_eq(
        &root.join("research/experiments/xcii464/variant-target-manifests.json"),
        &fix.join("expected_xcii464.json"),
    );
    assert_file_eq(
        &root.join("research/experiments/xcii533/variant-target-manifests.json"),
        &fix.join("expected_xcii533.json"),
    );
    let out = run_in(bin, &["--root", &root_s, "--check"], &root, &[]);
    assert_eq!(out.status.code(), Some(0), "{}", stderr(&out));
    assert_eq!(
        stdout(&out),
        fixture_text("variant_target_manifest/check_stdout.txt")
    );
    let out = run_in(
        bin,
        &["--root", &root_s, "--check", "--experiment", "xcii464"],
        &root,
        &[],
    );
    assert_eq!(out.status.code(), Some(0), "{}", stderr(&out));
    assert_eq!(
        stdout(&out),
        fixture_text("variant_target_manifest/check464_stdout.txt")
    );
    let out = run_in(
        bin,
        &["--root", &root_s, "--experiment", "nope"],
        &root,
        &[],
    );
    assert_eq!(out.status.code(), Some(2));
    assert_eq!(
        stderr(&out),
        fixture_text("variant_target_manifest/unknown_stderr.txt")
    );

    let drift_root = fixture_copy("variant_target_manifest", "root_drift");
    let drift_s = drift_root.to_string_lossy().into_owned();
    let out = run_in(
        bin,
        &["--root", &drift_s, "--check", "--experiment", "xcii464"],
        &drift_root,
        &[],
    );
    assert_eq!(out.status.code(), Some(1));
    assert_eq!(
        stderr(&out),
        fixture_text("variant_target_manifest/drift_stderr.txt")
    );

    let gen_refuse_root = fixture_copy("variant_target_manifest", "root_gen_refuse");
    let gen_refuse_s = gen_refuse_root.to_string_lossy().into_owned();
    let out = run_in(
        bin,
        &["--root", &gen_refuse_s, "--experiment", "xcii464"],
        &gen_refuse_root,
        &[],
    );
    assert_eq!(out.status.code(), Some(1));
    assert_eq!(
        stderr(&out),
        fixture_text("variant_target_manifest/gen_refuse_stderr.txt")
    );
    let _ = fs::remove_dir_all(&root);
    let _ = fs::remove_dir_all(&drift_root);
    let _ = fs::remove_dir_all(&gen_refuse_root);
}

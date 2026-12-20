//! T11.131.7a integration tests: native Rust ports of the first batch of
//! arithmetic/proof/experiment Python tools.
//!
//! Fixtures under `tests/fixtures/t11_131_7a/` were recorded from the Python
//! prototypes before the port; these tests invoke only native Rust binaries
//! and run without a Python runtime. No proof/kernel/HOL build, network,
//! protected path or real repo write is performed (write-mode tests operate on
//! temporary copies only).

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
    repo_root().join("tests/fixtures/t11_131_7a")
}

fn temp_dir(tag: &str) -> PathBuf {
    let path = std::env::temp_dir().join(format!(
        "tekmerion-t11-131-7a-{tag}-{}-{}",
        std::process::id(),
        COUNTER.fetch_add(1, Ordering::SeqCst)
    ));
    let _ = fs::remove_dir_all(&path);
    fs::create_dir_all(&path).unwrap();
    fs::canonicalize(&path).unwrap_or(path)
}

fn copy_dir(source: &Path, destination: &Path) {
    fs::create_dir_all(destination).unwrap();
    for entry in
        fs::read_dir(source).unwrap_or_else(|error| panic!("read {}: {error}", source.display()))
    {
        let entry = entry.unwrap();
        let target = destination.join(entry.file_name());
        if entry.path().is_dir() {
            copy_dir(&entry.path(), &target);
        } else {
            fs::copy(entry.path(), &target).unwrap();
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                let mode = fs::metadata(&target).unwrap().permissions().mode();
                if mode & 0o111 != 0 {
                    let mut permissions = fs::metadata(&target).unwrap().permissions();
                    permissions.set_mode(mode | 0o755);
                    fs::set_permissions(&target, permissions).unwrap();
                }
            }
        }
    }
}

fn fixture_text(rel: &str) -> String {
    let path = fixtures().join(rel);
    fs::read_to_string(&path).unwrap_or_else(|error| panic!("fixture {}: {error}", path.display()))
}

fn fixture_bytes(rel: &str) -> Vec<u8> {
    let path = fixtures().join(rel);
    fs::read(&path).unwrap_or_else(|error| panic!("fixture {}: {error}", path.display()))
}

fn run_bin(bin: &str, args: &[&str], cwd: &Path, env_root: Option<&Path>) -> Output {
    let mut command = Command::new(bin);
    command.args(args).current_dir(cwd);
    if let Some(root) = env_root {
        command.env("TEKMERION_REPO_ROOT", root);
    } else {
        command.env_remove("TEKMERION_REPO_ROOT");
    }
    command
        .output()
        .unwrap_or_else(|error| panic!("running {bin}: {error}"))
}

fn stdout(output: &Output) -> String {
    String::from_utf8_lossy(&output.stdout).into_owned()
}

fn stderr(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

fn replace_placeholder(text: &str, placeholder: &str, value: &str) -> String {
    text.replace(placeholder, value)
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
    assert_eq!(got, want);
}

// ---------------------------------------------------------------------------
// carry_mask_replay / n25519_reduce_replay
// ---------------------------------------------------------------------------

#[test]
fn carry_mask_and_n25519_replay_parity() {
    for (bin, dir) in [
        (env!("CARGO_BIN_EXE_carry_mask_replay"), "carry_mask_replay"),
        (
            env!("CARGO_BIN_EXE_n25519_reduce_replay"),
            "n25519_reduce_replay",
        ),
    ] {
        let output = run_bin(bin, &[], &repo_root(), None);
        assert_eq!(
            output.status.code(),
            Some(
                fixture_text(&format!("{dir}/rc.txt"))
                    .trim()
                    .parse()
                    .unwrap()
            ),
            "{}",
            stderr(&output)
        );
        assert_eq!(stdout(&output), fixture_text(&format!("{dir}/stdout.txt")));
        assert_eq!(stderr(&output), fixture_text(&format!("{dir}/stderr.txt")));
    }
}

// ---------------------------------------------------------------------------
// go_addmulvvw_dims_check
// ---------------------------------------------------------------------------

#[test]
fn go_addmulvvw_dims_check_parity_and_refusals() {
    let bin = env!("CARGO_BIN_EXE_go_addmulvvw_dims_check");
    let output = run_bin(bin, &[], &repo_root(), None);
    assert_eq!(
        output.status.code(),
        Some(
            fixture_text("go_addmulvvw_dims_check/rc.txt")
                .trim()
                .parse()
                .unwrap()
        ),
        "{}",
        stderr(&output)
    );
    assert_eq!(
        stdout(&output),
        fixture_text("go_addmulvvw_dims_check/stdout.txt")
    );
    assert_eq!(
        stderr(&output),
        fixture_text("go_addmulvvw_dims_check/stderr.txt")
    );

    // Missing specification inputs fail closed with a typed refusal.
    let temp = temp_dir("dims-missing");
    fs::create_dir_all(temp.join("research/specs")).unwrap();
    let missing = run_bin(bin, &[], &temp, Some(&temp));
    assert_eq!(missing.status.code(), Some(1));
    assert!(stdout(&missing).is_empty());
    assert!(stderr(&missing).starts_with("FAIL: cannot read"));
    let _ = fs::remove_dir_all(&temp);
}

// ---------------------------------------------------------------------------
// go_addmulvvw_freeze_gate
// ---------------------------------------------------------------------------

#[test]
fn go_addmulvvw_freeze_gate_parity_and_refusals() {
    let bin = env!("CARGO_BIN_EXE_go_addmulvvw_freeze_gate");
    let temp = temp_dir("freeze-gate");
    copy_dir(&fixtures().join("go_addmulvvw_freeze_gate/root"), &temp);
    let root_text = temp.display().to_string();

    for (name, arg) in [
        ("pass", "pass.txt"),
        ("fail", "fail.txt"),
        ("missing", "nope.txt"),
    ] {
        let output = run_bin(bin, &["--statement", arg], &temp, Some(&temp));
        assert_eq!(
            output.status.code(),
            Some(
                fixture_text(&format!("go_addmulvvw_freeze_gate/{name}_rc.txt"))
                    .trim()
                    .parse()
                    .unwrap()
            ),
            "{name}: {}",
            stderr(&output)
        );
        assert_eq!(
            stdout(&output),
            replace_placeholder(
                &fixture_text(&format!("go_addmulvvw_freeze_gate/{name}_stdout.txt")),
                "<ROOT>",
                &root_text
            ),
            "{name}"
        );
        assert_eq!(
            stderr(&output),
            replace_placeholder(
                &fixture_text(&format!("go_addmulvvw_freeze_gate/{name}_stderr.txt")),
                "<ROOT>",
                &root_text
            ),
            "{name}"
        );
    }

    let usage = run_bin(bin, &[], &temp, Some(&temp));
    assert_eq!(
        usage.status.code(),
        Some(
            fixture_text("go_addmulvvw_freeze_gate/usage_rc.txt")
                .trim()
                .parse()
                .unwrap()
        )
    );
    assert!(stderr(&usage).contains("--statement"));
    let help = run_bin(bin, &["--help"], &temp, Some(&temp));
    assert_eq!(help.status.code(), Some(0));
    assert!(stdout(&help).contains("--statement"));
    let _ = fs::remove_dir_all(&temp);
}

// ---------------------------------------------------------------------------
// proof_dag_build
// ---------------------------------------------------------------------------

#[test]
fn proof_dag_build_parity_and_refusals() {
    let bin = env!("CARGO_BIN_EXE_proof_dag_build");
    let temp = temp_dir("proof-dag-build");
    copy_dir(&fixtures().join("proof_dag_build/root"), &temp);
    let root_text = temp.display().to_string();

    for (mode, args, expected_file, out_prefix) in [
        (
            "human",
            vec!["human", "x86", "demo", "DEMO_CORRECT", "out_human.ml"],
            "expected_human.ml",
            "human",
        ),
        (
            "gen",
            vec![
                "gen",
                "x86",
                "demo",
                "DEMO_CORRECT",
                "answer.txt",
                "out_gen.ml",
            ],
            "expected_gen.ml",
            "gen",
        ),
    ] {
        let output = run_bin(bin, &args, &temp, Some(&temp));
        assert_eq!(
            output.status.code(),
            Some(
                fixture_text(&format!("proof_dag_build/{out_prefix}_rc.txt"))
                    .trim()
                    .parse()
                    .unwrap()
            ),
            "{mode}: {}",
            stderr(&output)
        );
        assert_eq!(
            stdout(&output),
            fixture_text(&format!("proof_dag_build/{out_prefix}_stdout.txt")),
            "{mode}"
        );
        assert_eq!(
            stderr(&output),
            fixture_text(&format!("proof_dag_build/{out_prefix}_stderr.txt")),
            "{mode}"
        );
        let produced = temp.join(args[args.len() - 1]);
        assert_file_eq(
            &produced,
            &fixtures().join("proof_dag_build").join(expected_file),
        );
        fs::remove_file(produced).unwrap();
    }

    // Already-instrumented refusal.
    let instrumented = temp.join(".bench/dropin/x86/proofs/inst.ml");
    let demo = fs::read_to_string(temp.join(".bench/dropin/x86/proofs/demo.ml")).unwrap();
    fs::write(
        &instrumented,
        demo.replace(
            "let DEMO_CORRECT",
            "let proof_export = x;;\nlet DEMO_CORRECT",
        ),
    )
    .unwrap();
    let output = run_bin(
        bin,
        &["human", "x86", "inst", "DEMO_CORRECT", "out_inst.ml"],
        &temp,
        Some(&temp),
    );
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(
        stderr(&output),
        replace_placeholder(
            &fixture_text("proof_dag_build/instrumented_stderr.txt"),
            "<ROOT>",
            &root_text
        )
    );
    fs::remove_file(instrumented).unwrap();

    // Missing theorem and bad usage fail with exit 1.
    let missing = run_bin(
        bin,
        &["human", "x86", "demo", "MISSING", "out_missing.ml"],
        &temp,
        Some(&temp),
    );
    assert_eq!(missing.status.code(), Some(1));
    assert_eq!(
        stderr(&missing),
        fixture_text("proof_dag_build/missing_stderr.txt")
    );
    let usage = run_bin(bin, &["human", "x86"], &temp, Some(&temp));
    assert_eq!(usage.status.code(), Some(1));
    assert!(stderr(&usage).contains("expected 4"));
    let _ = fs::remove_dir_all(&temp);
}

// ---------------------------------------------------------------------------
// conservation_digests
// ---------------------------------------------------------------------------

#[test]
fn conservation_digests_parity_and_refusals() {
    let bin = env!("CARGO_BIN_EXE_conservation_digests");
    let temp = temp_dir("conservation");
    copy_dir(&fixtures().join("conservation_digests"), &temp);
    let temp_text = temp.display().to_string();

    let generated = temp.join("generated.json");
    let output = run_bin(
        bin,
        &[
            "--log",
            &temp.join("log.txt").display().to_string(),
            "--out",
            &generated.display().to_string(),
        ],
        &temp,
        None,
    );
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    assert_eq!(
        stdout(&output),
        replace_placeholder(
            &fixture_text("conservation_digests/write_stdout.txt"),
            "<FIX>",
            &temp_text
        )
    );
    assert_file_eq(&generated, &temp.join("expected.json"));

    let check = run_bin(
        bin,
        &[
            "--log",
            &temp.join("log.txt").display().to_string(),
            "--out",
            &temp.join("expected.json").display().to_string(),
            "--check",
        ],
        &temp,
        None,
    );
    assert_eq!(check.status.code(), Some(0), "{}", stderr(&check));
    assert_eq!(
        stdout(&check),
        replace_placeholder(
            &fixture_text("conservation_digests/check_stdout.txt"),
            "<FIX>",
            &temp_text
        )
    );
    assert_eq!(
        stderr(&check),
        fixture_text("conservation_digests/check_stderr.txt")
    );

    let drift = run_bin(
        bin,
        &[
            "--log",
            &temp.join("log.txt").display().to_string(),
            "--out",
            &temp.join("drift.json").display().to_string(),
            "--check",
        ],
        &temp,
        None,
    );
    assert_eq!(drift.status.code(), Some(1));
    assert_eq!(
        stdout(&drift),
        fixture_text("conservation_digests/drift_stdout.txt")
    );
    assert_eq!(
        stderr(&drift),
        replace_placeholder(
            &fixture_text("conservation_digests/drift_stderr.txt"),
            "<FIX>",
            &temp_text
        )
    );

    let missing = run_bin(
        bin,
        &[
            "--log",
            &temp.join("absent.log").display().to_string(),
            "--out",
            &temp.join("expected.json").display().to_string(),
            "--check",
        ],
        &temp,
        None,
    );
    assert_eq!(missing.status.code(), Some(2));
    assert_eq!(
        stdout(&missing),
        fixture_text("conservation_digests/missing_stdout.txt")
    );
    assert_eq!(
        stderr(&missing),
        replace_placeholder(
            &fixture_text("conservation_digests/missing_stderr.txt"),
            "<FIX>",
            &temp_text
        )
    );

    // Missing lemma and bad report/status checks refuse cleanly.
    let broken_log = temp.join("broken.log");
    fs::write(
        &broken_log,
        fs::read_to_string(temp.join("log.txt"))
            .unwrap()
            .replace("RADIX_FOLD", "OTHER_LEMMA"),
    )
    .unwrap();
    let broken = run_bin(
        bin,
        &[
            "--log",
            &broken_log.display().to_string(),
            "--out",
            &temp.join("expected.json").display().to_string(),
            "--check",
        ],
        &temp,
        None,
    );
    assert_eq!(broken.status.code(), Some(1));
    assert!(stderr(&broken).contains("RADIX_FOLD is missing from the theorem list"));
    let _ = fs::remove_dir_all(&temp);
}

// ---------------------------------------------------------------------------
// scalar_calculus_metrics / mont_calculus_metrics
// ---------------------------------------------------------------------------

#[test]
fn calculus_metrics_parity_and_refusals() {
    for (bin, dir) in [
        (
            env!("CARGO_BIN_EXE_scalar_calculus_metrics"),
            "scalar_calculus_metrics",
        ),
        (
            env!("CARGO_BIN_EXE_mont_calculus_metrics"),
            "mont_calculus_metrics",
        ),
    ] {
        let base = fixture_text(&format!("{dir}/base_ref.txt"));
        let after = fixture_text(&format!("{dir}/after_ref.txt"));
        let base = base.trim();
        let after = after.trim();
        let output = run_bin(
            bin,
            &["--base-ref", base, "--after-ref", after],
            &repo_root(),
            None,
        );
        assert_eq!(output.status.code(), Some(0), "{dir}: {}", stderr(&output));
        assert_eq!(stdout(&output), fixture_text(&format!("{dir}/stdout.json")));
        assert_eq!(stderr(&output), fixture_text(&format!("{dir}/stderr.txt")));

        let temp = temp_dir(dir);
        let out = run_bin(
            bin,
            &[
                "--base-ref",
                base,
                "--after-ref",
                after,
                "--out",
                "out.json",
            ],
            &temp,
            None,
        );
        assert_eq!(out.status.code(), Some(0), "{dir}: {}", stderr(&out));
        assert_eq!(stdout(&out), fixture_text(&format!("{dir}/out_stdout.txt")));
        assert_eq!(
            fs::read(temp.join("out.json")).unwrap(),
            fixture_bytes(&format!("{dir}/out_expected.json"))
        );

        let bad = run_bin(
            bin,
            &["--base-ref", "no-such-ref-xyz", "--after-ref", after],
            &repo_root(),
            None,
        );
        assert_eq!(bad.status.code(), Some(1));
        assert!(stdout(&bad).is_empty());
        assert_eq!(
            stderr(&bad),
            fixture_text(&format!("{dir}/bad_ref_stderr.txt"))
        );
        let _ = fs::remove_dir_all(&temp);
    }
}

// ---------------------------------------------------------------------------
// session_budget
// ---------------------------------------------------------------------------

#[test]
fn session_budget_parity_updates_and_refusals() {
    let bin = env!("CARGO_BIN_EXE_session_budget");
    for name in [
        "ledger.jsonl",
        "ledger.tsv",
        "ledger_kv.txt",
        "ledger_bad.txt",
        "ledger_missing.txt",
    ] {
        let ledger = fixtures().join("session_budget").join(name);
        let output = run_bin(
            bin,
            &["--ledger", &ledger.display().to_string()],
            &repo_root(),
            None,
        );
        assert_eq!(
            output.status.code(),
            Some(
                fixture_text(&format!("session_budget/{name}.rc.txt"))
                    .trim()
                    .parse()
                    .unwrap()
            ),
            "{name}: {}",
            stderr(&output)
        );
        assert_eq!(
            stdout(&output),
            fixture_text(&format!("session_budget/{name}.stdout.txt")),
            "{name}"
        );
        assert_eq!(
            stderr(&output),
            fixture_text(&format!("session_budget/{name}.stderr.txt")),
            "{name}"
        );
    }
    // Malformed JSON reports the same prefix and exit code; the decoder detail
    // is the native Rust parser's message (documented in the receipt).
    let bad_json = run_bin(
        bin,
        &[
            "--ledger",
            &fixtures()
                .join("session_budget/ledger_badjson.txt")
                .display()
                .to_string(),
        ],
        &repo_root(),
        None,
    );
    assert_eq!(bad_json.status.code(), Some(2));
    assert!(stdout(&bad_json).is_empty());
    assert!(stderr(&bad_json).starts_with("session_budget: line 1: invalid JSON:"));

    let temp = temp_dir("session-budget");
    let ledger = fixtures().join("session_budget/ledger.jsonl");
    // Update a receipt without markers.
    fs::copy(
        fixtures().join("session_budget/receipt_absent.md"),
        temp.join("work_absent.md"),
    )
    .unwrap();
    let update = run_bin(
        bin,
        &[
            "--ledger",
            &ledger.display().to_string(),
            "--receipt",
            "work_absent.md",
        ],
        &temp,
        None,
    );
    assert_eq!(update.status.code(), Some(0), "{}", stderr(&update));
    assert_eq!(
        stdout(&update),
        fixture_text("session_budget/update_absent_stdout.txt")
    );
    assert_eq!(
        stderr(&update),
        fixture_text("session_budget/update_absent_stderr.txt")
    );
    assert_file_eq(
        &temp.join("work_absent.md"),
        &fixtures().join("session_budget/expected_absent.md"),
    );

    // Update a receipt with existing markers and check it.
    fs::copy(
        fixtures().join("session_budget/receipt_markers.md"),
        temp.join("work_markers.md"),
    )
    .unwrap();
    let update = run_bin(
        bin,
        &[
            "--ledger",
            &ledger.display().to_string(),
            "--receipt",
            "work_markers.md",
        ],
        &temp,
        None,
    );
    assert_eq!(update.status.code(), Some(0), "{}", stderr(&update));
    assert_eq!(
        stdout(&update),
        fixture_text("session_budget/update_markers_stdout.txt")
    );
    assert_eq!(
        stderr(&update),
        fixture_text("session_budget/update_markers_stderr.txt")
    );
    assert_file_eq(
        &temp.join("work_markers.md"),
        &fixtures().join("session_budget/expected_markers.md"),
    );
    let check = run_bin(
        bin,
        &[
            "--ledger",
            &ledger.display().to_string(),
            "--receipt",
            "work_markers.md",
            "--check",
        ],
        &temp,
        None,
    );
    assert_eq!(check.status.code(), Some(0), "{}", stderr(&check));
    assert_eq!(
        stdout(&check),
        fixture_text("session_budget/check_ok_stdout.txt")
    );
    assert_eq!(
        stderr(&check),
        fixture_text("session_budget/check_ok_stderr.txt")
    );

    for (file, prefix) in [
        ("receipt_mismatch.md", "check_mismatch"),
        ("receipt_nomarkers.md", "check_absent_markers"),
    ] {
        let receipt = fixtures().join("session_budget").join(file);
        let out = run_bin(
            bin,
            &[
                "--ledger",
                &ledger.display().to_string(),
                "--receipt",
                &receipt.display().to_string(),
                "--check",
            ],
            &temp,
            None,
        );
        assert_eq!(
            out.status.code(),
            Some(
                fixture_text(&format!("session_budget/{prefix}_rc.txt"))
                    .trim()
                    .parse()
                    .unwrap()
            )
        );
        assert_eq!(
            stdout(&out),
            fixture_text(&format!("session_budget/{prefix}_stdout.txt"))
        );
        assert_eq!(
            stderr(&out),
            fixture_text(&format!("session_budget/{prefix}_stderr.txt"))
        );
    }

    // Reversed markers are refused without being rewritten.
    fs::write(
        temp.join("work_reversed.md"),
        "<!-- END TEKMERION_HARNESS_SESSIONS -->\n<!-- TEKMERION_HARNESS_SESSIONS -->\n",
    )
    .unwrap();
    let reversed = run_bin(
        bin,
        &[
            "--ledger",
            &ledger.display().to_string(),
            "--receipt",
            "work_reversed.md",
        ],
        &temp,
        None,
    );
    assert_eq!(reversed.status.code(), Some(1));
    assert!(stderr(&reversed).contains("end marker appears before start marker"));

    // Duplicate markers are refused.
    fs::copy(
        fixtures().join("session_budget/receipt_dup.md"),
        temp.join("work_dup.md"),
    )
    .unwrap();
    let dup = run_bin(
        bin,
        &[
            "--ledger",
            &ledger.display().to_string(),
            "--receipt",
            "work_dup.md",
        ],
        &temp,
        None,
    );
    assert_eq!(dup.status.code(), Some(1));
    assert_eq!(stdout(&dup), fixture_text("session_budget/dup_stdout.txt"));
    assert_eq!(stderr(&dup), fixture_text("session_budget/dup_stderr.txt"));

    let usage = run_bin(bin, &[], &temp, None);
    assert_eq!(usage.status.code(), Some(2));
    assert!(stderr(&usage).contains("--ledger"));
    let _ = fs::remove_dir_all(&temp);
}

// ---------------------------------------------------------------------------
// hand_choices
// ---------------------------------------------------------------------------

#[test]
fn hand_choices_parity_recompute_and_refusals() {
    let bin = env!("CARGO_BIN_EXE_hand_choices");
    let temp = temp_dir("hand-choices");
    copy_dir(
        &fixtures().join("hand_choices/records"),
        &temp.join("records"),
    );
    copy_dir(
        &fixtures().join("hand_choices/bad_records"),
        &temp.join("bad_records"),
    );

    let total = run_bin(bin, &["--records", "records"], &temp, Some(&temp));
    assert_eq!(total.status.code(), Some(0), "{}", stderr(&total));
    assert_eq!(
        stdout(&total),
        fixture_text("hand_choices/total_stdout.txt")
    );
    assert_eq!(
        stderr(&total),
        fixture_text("hand_choices/total_stderr.txt")
    );

    let bad = run_bin(bin, &["--records", "bad_records"], &temp, Some(&temp));
    assert_eq!(bad.status.code(), Some(1));
    assert_eq!(stdout(&bad), fixture_text("hand_choices/bad_stdout.txt"));
    assert_eq!(stderr(&bad), fixture_text("hand_choices/bad_stderr.txt"));

    let missing = run_bin(bin, &["--records", "absent"], &temp, Some(&temp));
    assert_eq!(missing.status.code(), Some(2));
    assert_eq!(
        stdout(&missing),
        fixture_text("hand_choices/missing_dir_stdout.txt")
    );
    assert_eq!(
        stderr(&missing),
        fixture_text("hand_choices/missing_dir_stderr.txt")
    );

    // Malformed record JSON is reported per record and fails closed.
    fs::create_dir_all(temp.join("bad_json")).unwrap();
    fs::write(temp.join("bad_json/bad.json"), "{\n").unwrap();
    let malformed = run_bin(bin, &["--records", "bad_json"], &temp, Some(&temp));
    assert_eq!(malformed.status.code(), Some(1));
    assert!(stderr(&malformed).contains("hand_choices: FAIL: bad.json:"));
    assert!(stderr(&malformed).contains("record(s) without a usable count"));

    fs::copy(
        fixtures().join("hand_choices/recompute_before.json"),
        temp.join("work_recompute.json"),
    )
    .unwrap();
    let recompute = run_bin(
        bin,
        &["--recompute", "work_recompute.json"],
        &temp,
        Some(&temp),
    );
    assert_eq!(recompute.status.code(), Some(0), "{}", stderr(&recompute));
    assert_eq!(
        stdout(&recompute),
        fixture_text("hand_choices/recompute_stdout.txt")
    );
    assert_eq!(
        stderr(&recompute),
        fixture_text("hand_choices/recompute_stderr.txt")
    );
    assert_file_eq(
        &temp.join("work_recompute.json"),
        &fixtures().join("hand_choices/recompute_expected.json"),
    );
    let unchanged = run_bin(
        bin,
        &["--recompute", "work_recompute.json"],
        &temp,
        Some(&temp),
    );
    assert_eq!(unchanged.status.code(), Some(0));
    assert_eq!(
        stdout(&unchanged),
        fixture_text("hand_choices/recompute_unchanged_stdout.txt")
    );

    fs::write(
        temp.join("work_noitems.json"),
        "{\n  \"task\": \"arm.bignum_square.BIGNUM_SQUARE_CORRECT\",\n  \"hand_choices\": {\n    \"premises\": [],\n    \"terminal_stitch_facts\": [],\n    \"count\": 0\n  }\n}\n",
    )
    .unwrap();
    let noitems = run_bin(
        bin,
        &["--recompute", "work_noitems.json"],
        &temp,
        Some(&temp),
    );
    assert_eq!(noitems.status.code(), Some(1));
    assert_eq!(
        stdout(&noitems),
        fixture_text("hand_choices/recompute_noitems_stdout.txt")
    );
    assert_eq!(
        stderr(&noitems),
        fixture_text("hand_choices/recompute_noitems_stderr.txt")
    );
    let _ = fs::remove_dir_all(&temp);
}

// ---------------------------------------------------------------------------
// product_lattice_fixtures
// ---------------------------------------------------------------------------

#[test]
fn product_lattice_fixtures_parity_and_staleness() {
    let bin = env!("CARGO_BIN_EXE_product_lattice_fixtures");
    let check = run_bin(bin, &["--check"], &repo_root(), None);
    assert_eq!(check.status.code(), Some(0), "{}", stderr(&check));
    assert_eq!(
        stdout(&check),
        fixture_text("product_lattice_fixtures/check_stdout.txt")
    );
    assert_eq!(
        stderr(&check),
        fixture_text("product_lattice_fixtures/check_stderr.txt")
    );

    let temp = temp_dir("product-lattice");
    let write = run_bin(
        bin,
        &[
            "--root",
            &temp.display().to_string(),
            "--out-dir",
            "research/dev-corpus/product-lattice",
        ],
        &repo_root(),
        None,
    );
    assert_eq!(write.status.code(), Some(0), "{}", stderr(&write));
    assert_eq!(
        stdout(&write),
        fixture_text("product_lattice_fixtures/write_stdout.txt")
    );
    assert_eq!(
        stderr(&write),
        fixture_text("product_lattice_fixtures/write_stderr.txt")
    );

    let manifest = fixture_text("product_lattice_fixtures/expected_manifest.txt");
    let mut count = 0usize;
    for line in manifest.lines() {
        let (digest, rel) = line.split_once("  ").unwrap();
        let path = temp.join("research/dev-corpus/product-lattice").join(rel);
        assert_eq!(
            sha256::hex_file(&path).unwrap(),
            digest,
            "digest mismatch for {rel}"
        );
        count += 1;
    }
    assert_eq!(count, 23);

    let check_temp = run_bin(
        bin,
        &[
            "--root",
            &temp.display().to_string(),
            "--out-dir",
            "research/dev-corpus/product-lattice",
            "--check",
        ],
        &repo_root(),
        None,
    );
    assert_eq!(check_temp.status.code(), Some(0), "{}", stderr(&check_temp));
    assert_eq!(
        stdout(&check_temp),
        fixture_text("product_lattice_fixtures/check_temp_stdout.txt")
    );

    let out_dir = temp.join("research/dev-corpus/product-lattice");
    fs::write(out_dir.join("schoolbook_arm_n3.S"), "stale\n").unwrap();
    fs::remove_file(out_dir.join("comba_arm_n3.S")).unwrap();
    let stale = run_bin(
        bin,
        &[
            "--root",
            &temp.display().to_string(),
            "--out-dir",
            "research/dev-corpus/product-lattice",
            "--check",
        ],
        &repo_root(),
        None,
    );
    assert_eq!(stale.status.code(), Some(1));
    assert!(stdout(&stale).is_empty());
    assert_eq!(
        stderr(&stale),
        fixture_text("product_lattice_fixtures/stale_stderr.txt")
    );
    let _ = fs::remove_dir_all(&temp);
}

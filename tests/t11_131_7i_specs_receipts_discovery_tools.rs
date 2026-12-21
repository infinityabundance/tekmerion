//! T11.131.7i integration tests: native Rust ports of the final non-test
//! T11.131.7 Python tools (`go_addmulvvw_oracle.py`, `godiff/compare.py`,
//! `check53leaves.py`, `dfs53.py`, `tekmerion-discovery-001/build_manifest.py`).
//!
//! Fixtures under `tests/fixtures/t11_131_7i/` were recorded from the Python
//! prototypes before the port. These tests invoke only native Rust binaries
//! and run without a Python runtime. Write-mode tests use temporary copies
//! only; no proof/kernel/HOL build, network, protected path or real-repo write
//! is performed.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::atomic::{AtomicU64, Ordering};

use tekmerion::tools::py_json::{self, ParseOptions, J};

static COUNTER: AtomicU64 = AtomicU64::new(0);

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn fixtures() -> PathBuf {
    repo_root().join("tests/fixtures/t11_131_7i")
}

fn fixture_text(rel: &str) -> String {
    let path = fixtures().join(rel);
    fs::read_to_string(&path).unwrap_or_else(|error| panic!("fixture {}: {error}", path.display()))
}

fn parse_json(text: &str) -> J {
    py_json::parse(text, ParseOptions::relaxed()).unwrap()
}

fn temp_dir(tag: &str) -> PathBuf {
    let path = std::env::temp_dir().join(format!(
        "tekmerion-t11-131-7i-{tag}-{}-{}",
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
        }
    }
}

fn run_bin(bin: &str, args: &[&str], cwd: &Path, envs: &[(&str, &str)]) -> Output {
    let mut command = Command::new(bin);
    command.args(args).current_dir(cwd);
    command.env_remove("TEKMERION_REPO_ROOT");
    for (key, value) in envs {
        command.env(key, value);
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

fn rc(output: &Output) -> i32 {
    output.status.code().unwrap_or(-1)
}

fn normalize_dfs_times(text: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some(pos) = rest.find("time ") {
        // Only replace the numeric token that follows "time ".
        out.push_str(&rest[..pos]);
        out.push_str("time ");
        let after = &rest[pos + 5..];
        let end = after
            .find(|ch: char| !(ch.is_ascii_digit() || ch == '.'))
            .unwrap_or(after.len());
        out.push_str("<T>");
        rest = &after[end..];
    }
    out.push_str(rest);
    out
}

fn normalize_generated_utc(text: &str) -> String {
    let mut lines: Vec<String> = Vec::new();
    for line in text.lines() {
        if line.trim_start().starts_with("\"generated_utc\":") {
            lines.push("  \"generated_utc\": \"<TS>\",".to_string());
        } else {
            lines.push(line.to_string());
        }
    }
    let mut out = lines.join("\n");
    if text.ends_with('\n') {
        out.push('\n');
    }
    out
}

fn write_temp_file(root: &Path, rel: &str, content: &str) {
    let path = root.join(rel);
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).unwrap();
    }
    fs::write(path, content).unwrap();
}

// ---------------------------------------------------------------------------
// go_addmulvvw_oracle
// ---------------------------------------------------------------------------

#[test]
fn go_addmulvvw_oracle_matches_recorded_python_outputs() {
    for (args, fixture) in [
        (vec!["--trials", "3"], "oracle_trials3.txt"),
        (
            vec!["--trials", "2", "--seed", "7"],
            "oracle_trials2_seed7.txt",
        ),
    ] {
        let output = run_bin(
            env!("CARGO_BIN_EXE_spec_go_addmulvvw_oracle"),
            &args,
            &repo_root(),
            &[],
        );
        assert_eq!(rc(&output), 0, "stderr={}", stderr(&output));
        assert_eq!(stdout(&output), fixture_text(fixture), "args={args:?}");
    }

    // Refusal classes from argparse-compatible parsing.
    let bad = run_bin(
        env!("CARGO_BIN_EXE_spec_go_addmulvvw_oracle"),
        &["--trials", "abc"],
        &repo_root(),
        &[],
    );
    assert_eq!(rc(&bad), 2);
    assert!(stderr(&bad).contains("invalid int value"));
    let unknown = run_bin(
        env!("CARGO_BIN_EXE_spec_go_addmulvvw_oracle"),
        &["--bogus"],
        &repo_root(),
        &[],
    );
    assert_eq!(rc(&unknown), 2);
    assert!(stderr(&unknown).contains("unrecognized arguments"));
    let help = run_bin(
        env!("CARGO_BIN_EXE_spec_go_addmulvvw_oracle"),
        &["--help"],
        &repo_root(),
        &[],
    );
    assert_eq!(rc(&help), 0);
    assert!(stdout(&help).contains("--seed"));
}

// ---------------------------------------------------------------------------
// godiff/compare
// ---------------------------------------------------------------------------

#[test]
fn godiff_compare_matches_recorded_python_outputs() {
    let cases = fixtures().join("godiff/cases.jsonl");
    let cases = cases.to_string_lossy().into_owned();
    let ok = fixtures().join("godiff/results_ok.jsonl");
    let bad = fixtures().join("godiff/results_bad.jsonl");
    let short = fixtures().join("godiff/short.jsonl");
    let unknown_cases = fixtures().join("godiff/unknown_cases.jsonl");
    let unknown_results = fixtures().join("godiff/unknown_results.jsonl");
    let bin = env!("CARGO_BIN_EXE_spec_godiff_compare");

    let output = run_bin(bin, &[&cases, &ok.to_string_lossy()], &repo_root(), &[]);
    assert_eq!(rc(&output), 0, "stderr={}", stderr(&output));
    assert_eq!(stdout(&output), fixture_text("godiff/expected_ok.txt"));

    let output = run_bin(bin, &[&cases, &bad.to_string_lossy()], &repo_root(), &[]);
    assert_eq!(rc(&output), 1);
    assert_eq!(stdout(&output), fixture_text("godiff/expected_bad.txt"));

    let output = run_bin(bin, &[&cases, &short.to_string_lossy()], &repo_root(), &[]);
    assert_eq!(rc(&output), 1);
    assert_eq!(
        stderr(&output),
        fixture_text("godiff/expected_length.err.txt")
    );

    let output = run_bin(
        bin,
        &[
            &unknown_cases.to_string_lossy(),
            &unknown_results.to_string_lossy(),
        ],
        &repo_root(),
        &[],
    );
    assert_eq!(rc(&output), 1);
    assert_eq!(
        stderr(&output),
        fixture_text("godiff/expected_unknown.err.txt")
    );

    let output = run_bin(bin, &[], &repo_root(), &[]);
    assert_eq!(rc(&output), 1);
    assert_eq!(
        stderr(&output),
        fixture_text("godiff/expected_usage.err.txt")
    );

    // Path safety: forbidden proof/ml paths are refused before any open.
    let forbidden = tekmerion::tools::godiff_compare::compare_files(
        Path::new("/tmp/nonexistent/.bench/ml_files/cases.jsonl"),
        Path::new("/tmp/nonexistent/results.jsonl"),
    );
    let message = forbidden.unwrap_err();
    assert!(message.contains("refusing forbidden path"), "{message}");
}

// ---------------------------------------------------------------------------
// receipts check53leaves / dfs53
// ---------------------------------------------------------------------------

#[test]
fn receipts_dfs53_matches_recorded_python_output() {
    let dump = fixtures().join("run11_dump.txt");
    let output = run_bin(
        env!("CARGO_BIN_EXE_receipts_dfs53"),
        &[&dump.to_string_lossy()],
        &repo_root(),
        &[],
    );
    assert_eq!(rc(&output), 0, "stderr={}", stderr(&output));
    assert_eq!(
        normalize_dfs_times(&stdout(&output)),
        normalize_dfs_times(&fixture_text("dfs53_expected.txt"))
    );

    // Default dump path resolves relative to cwd (`.bench/t11_126_11/run11_dump.txt`).
    let cwd = temp_dir("dfs53-default");
    fs::create_dir_all(cwd.join(".bench/t11_126_11")).unwrap();
    fs::copy(&dump, cwd.join(".bench/t11_126_11/run11_dump.txt")).unwrap();
    let output = run_bin(env!("CARGO_BIN_EXE_receipts_dfs53"), &[], &cwd, &[]);
    assert_eq!(rc(&output), 0, "stderr={}", stderr(&output));
    assert_eq!(
        normalize_dfs_times(&stdout(&output)),
        normalize_dfs_times(&fixture_text("dfs53_expected.txt"))
    );
    let _ = fs::remove_dir_all(&cwd);

    // Refusals: extra argument and forbidden path.
    let output = run_bin(
        env!("CARGO_BIN_EXE_receipts_dfs53"),
        &["a", "b"],
        &repo_root(),
        &[],
    );
    assert_eq!(rc(&output), 2);
    let output = run_bin(
        env!("CARGO_BIN_EXE_receipts_dfs53"),
        &["/tmp/.bench/ml_files/run11_dump.txt"],
        &repo_root(),
        &[],
    );
    assert_eq!(rc(&output), 1);
    assert!(stderr(&output).contains("refusing forbidden path"));
}

#[test]
fn receipts_check53leaves_matches_recorded_python_output() {
    let dump = fixtures().join("run7_dump.txt");
    let output = run_bin(
        env!("CARGO_BIN_EXE_receipts_check53leaves"),
        &[&dump.to_string_lossy()],
        &repo_root(),
        &[],
    );
    assert_eq!(rc(&output), 0, "stderr={}", stderr(&output));
    assert_eq!(stdout(&output), fixture_text("check53_expected.txt"));

    let missing = run_bin(
        env!("CARGO_BIN_EXE_receipts_check53leaves"),
        &["/tmp/tekmerion-missing-dump-t11-131-7i.txt"],
        &repo_root(),
        &[],
    );
    assert_eq!(rc(&missing), 1);
    let extra = run_bin(
        env!("CARGO_BIN_EXE_receipts_check53leaves"),
        &["a", "b"],
        &repo_root(),
        &[],
    );
    assert_eq!(rc(&extra), 2);
}

// ---------------------------------------------------------------------------
// discovery build_manifest
// ---------------------------------------------------------------------------

fn scenario<'a>(expected: &'a J, name: &str) -> &'a J {
    expected
        .get(name)
        .unwrap_or_else(|| panic!("missing scenario {name}"))
}

fn assert_scenario_output(name: &str, output: &Output, expected: &J) {
    let want_rc = expected.get("rc").and_then(J::as_i64).unwrap();
    let want_stdout = expected.get("stdout").and_then(J::as_str).unwrap();
    let want_stderr = expected.get("stderr").and_then(J::as_str).unwrap();
    assert_eq!(rc(output), want_rc as i32, "{name}: rc");
    assert_eq!(stdout(output), want_stdout, "{name}: stdout");
    assert_eq!(stderr(output), want_stderr, "{name}: stderr");
}

fn assert_manifest_and_inputs(name: &str, root: &Path, expected: &J) {
    if let Some(want_inputs) = expected.get("inputs_json").and_then(J::as_str) {
        let got = fs::read_to_string(root.join("inputs/inputs.json")).unwrap();
        assert_eq!(got, want_inputs, "{name}: inputs.json");
    }
    if let Some(want_manifest) = expected.get("manifest_normalized").and_then(J::as_str) {
        let got = fs::read_to_string(root.join("manifest.json")).unwrap();
        assert_eq!(
            normalize_generated_utc(&got),
            want_manifest,
            "{name}: manifest.json"
        );
    }
}

fn run_discovery(repo: &Path, args: &[&str]) -> Output {
    run_bin(
        env!("CARGO_BIN_EXE_discovery_build_manifest"),
        args,
        repo,
        &[("TEKMERION_REPO_ROOT", &repo.to_string_lossy())],
    )
}

fn discovery_repo_copy(tag: &str) -> PathBuf {
    let repo = temp_dir(tag);
    copy_dir(&fixtures().join("discovery/repo"), &repo);
    repo
}

#[test]
fn discovery_build_manifest_matches_recorded_python_outputs() {
    let expected = parse_json(&fixture_text("discovery/expected.json"));
    let bin = env!("CARGO_BIN_EXE_discovery_build_manifest");

    // Build with emitted tactic file present, then verify.
    let repo = discovery_repo_copy("discovery-present");
    let root = repo.join("tekmerion-discovery-001");
    let output = run_discovery(&repo, &[]);
    let want = scenario(&expected, "build_present");
    assert_scenario_output("build_present", &output, want);
    assert_manifest_and_inputs("build_present", &root, want);
    let output = run_discovery(&repo, &["--verify"]);
    assert_scenario_output(
        "verify_present",
        &output,
        scenario(&expected, "verify_present"),
    );
    let output = run_discovery(&repo, &["-v"]);
    assert_scenario_output("verify_v", &output, scenario(&expected, "verify_v"));
    // Extra argument after a non-verify flag falls through to build like Python.
    let _ = fs::remove_dir_all(&repo);

    // Absent emitted tactic: hash/size parsed from the recorded tactic line.
    let repo = discovery_repo_copy("discovery-absent-tactic");
    fs::remove_file(repo.join(".bench/xcii185/final/emitted.tactic")).unwrap();
    let root = repo.join("tekmerion-discovery-001");
    let output = run_discovery(&repo, &[]);
    let want = scenario(&expected, "build_absent_tactic");
    assert_scenario_output("build_absent_tactic", &output, want);
    assert_manifest_and_inputs("build_absent_tactic", &root, want);
    let output = run_discovery(&repo, &["--verify"]);
    assert_scenario_output(
        "verify_absent_tactic",
        &output,
        scenario(&expected, "verify_absent_tactic"),
    );
    let _ = fs::remove_dir_all(&repo);

    // Capture fallback to the receipt.
    let repo = discovery_repo_copy("discovery-fallback");
    fs::remove_file(repo.join(".bench/xcii185/final/capture.log")).unwrap();
    let root = repo.join("tekmerion-discovery-001");
    let output = run_discovery(&repo, &[]);
    let want = scenario(&expected, "build_receipt_fallback");
    assert_scenario_output("build_receipt_fallback", &output, want);
    assert_manifest_and_inputs("build_receipt_fallback", &root, want);
    let _ = fs::remove_dir_all(&repo);

    // Refusals.
    let repo = discovery_repo_copy("discovery-missing-capture");
    fs::remove_file(repo.join(".bench/xcii185/final/capture.log")).unwrap();
    fs::remove_file(repo.join("research/receipts/xcii185-inner-premises.md")).unwrap();
    let output = run_discovery(&repo, &[]);
    assert_scenario_output(
        "refuse_missing_capture",
        &output,
        scenario(&expected, "refuse_missing_capture"),
    );
    let _ = fs::remove_dir_all(&repo);

    let repo = discovery_repo_copy("discovery-bad-capture");
    write_temp_file(
        &repo,
        ".bench/xcii185/final/capture.log",
        "CAPTURE_OUTCOME=not json\n",
    );
    let output = run_discovery(&repo, &[]);
    assert_scenario_output(
        "refuse_bad_capture_json",
        &output,
        scenario(&expected, "refuse_bad_capture_json"),
    );
    let _ = fs::remove_dir_all(&repo);

    // Verify failures: tampered artefact, missing artefact, changed input,
    // tampered sealed tactic, absent input recorded during build.
    let mutations: [(&str, &str, fn(&Path)); 4] = [
        ("verify-mismatch", "verify_mismatch", |repo: &Path| {
            fs::write(
                repo.join("tekmerion-discovery-001/README.md"),
                "# mutated\n",
            )
            .unwrap()
        }),
        ("verify-missing", "verify_missing", |repo: &Path| {
            fs::remove_file(repo.join("tekmerion-discovery-001/notes/a.txt")).unwrap();
        }),
        ("verify-input", "verify_input_mismatch", |repo: &Path| {
            fs::write(
                repo.join(".bench/s2n-bignum/arm/generic/bignum_madd.o"),
                b"different",
            )
            .unwrap();
        }),
        ("verify-sealed", "verify_sealed_mismatch", |repo: &Path| {
            fs::write(
                repo.join(".bench/xcii185/final/emitted.tactic"),
                "mutated tactic\n",
            )
            .unwrap();
        }),
    ];
    for (tag, name, mutate) in mutations {
        let repo = discovery_repo_copy(tag);
        let build = run_discovery(&repo, &[]);
        assert_eq!(rc(&build), 0, "{tag}: build stderr={}", stderr(&build));
        mutate(&repo);
        let output = run_discovery(&repo, &["--verify"]);
        assert_scenario_output(name, &output, scenario(&expected, name));
        let _ = fs::remove_dir_all(&repo);
    }

    let repo = discovery_repo_copy("verify-absent-input");
    fs::remove_file(repo.join(".bench/s2n-bignum/arm/generic/bignum_madd.o")).unwrap();
    let root = repo.join("tekmerion-discovery-001");
    let build = run_discovery(&repo, &[]);
    assert_eq!(rc(&build), 0, "build stderr={}", stderr(&build));
    let output = run_discovery(&repo, &["--verify"]);
    let want = scenario(&expected, "build_absent_input_verify");
    assert_scenario_output("build_absent_input_verify", &output, want);
    assert_manifest_and_inputs("build_absent_input_verify", &root, want);
    let _ = fs::remove_dir_all(&repo);

    let repo = discovery_repo_copy("verify-sealed-absent");
    let build = run_discovery(&repo, &[]);
    assert_eq!(rc(&build), 0, "build stderr={}", stderr(&build));
    fs::remove_file(repo.join(".bench/xcii185/final/emitted.tactic")).unwrap();
    let output = run_discovery(&repo, &["--verify"]);
    assert_scenario_output(
        "verify_sealed_absent_after_build",
        &output,
        scenario(&expected, "verify_sealed_absent_after_build"),
    );
    let _ = fs::remove_dir_all(&repo);

    // Path-safety hardening: a manifest artefact path escaping the root is
    // refused rather than read.
    let repo = discovery_repo_copy("verify-unsafe-path");
    let build = run_discovery(&repo, &[]);
    assert_eq!(rc(&build), 0, "build stderr={}", stderr(&build));
    let manifest_path = repo.join("tekmerion-discovery-001/manifest.json");
    let manifest = fs::read_to_string(&manifest_path).unwrap();
    fs::write(
        &manifest_path,
        manifest.replace("\"path\": \"README.md\"", "\"path\": \"../README.md\""),
    )
    .unwrap();
    let output = run_discovery(&repo, &["--verify"]);
    assert_eq!(rc(&output), 1);
    assert!(
        stderr(&output).contains("unsafe path"),
        "{}",
        stderr(&output)
    );
    let _ = fs::remove_dir_all(&repo);

    // Missing manifest refusal.
    let temp = temp_dir("discovery-missing-manifest");
    let repo = temp.join("repo");
    fs::create_dir_all(repo.join("tekmerion-discovery-001")).unwrap();
    let output = run_bin(
        bin,
        &["--verify"],
        &repo,
        &[("TEKMERION_REPO_ROOT", &repo.to_string_lossy())],
    );
    assert_eq!(rc(&output), 1);
    let _ = fs::remove_dir_all(&temp);
}

//! T11.131.7b integration tests: native Rust ports of the arithmetic/cache/
//! benchmark/report batch.
//!
//! Fixtures under `tests/fixtures/t11_131_7b/` were recorded from the Python
//! prototypes before the port; these tests invoke only native Rust binaries and
//! run without a Python runtime. All write-mode tests operate on temporary
//! copies; no proof/kernel/HOL build, network or protected path is touched.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::atomic::{AtomicU64, Ordering};

static COUNTER: AtomicU64 = AtomicU64::new(0);

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn fixtures() -> PathBuf {
    repo_root().join("tests/fixtures/t11_131_7b")
}

fn temp_dir(tag: &str) -> PathBuf {
    let path = std::env::temp_dir().join(format!(
        "tekmerion-t11-131-7b-{tag}-{}-{}",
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

fn run_bin(bin: &str, args: &[&str], cwd: &Path, envs: &[(&str, String)]) -> Output {
    let mut command = Command::new(bin);
    command.args(args).current_dir(cwd);
    for (key, value) in envs {
        command.env(key, value);
    }
    command
        .output()
        .unwrap_or_else(|error| panic!("running {bin}: {error}"))
}

fn run_bin_clean_env(bin: &str, args: &[&str], cwd: &Path, root: Option<&Path>) -> Output {
    let mut command = Command::new(bin);
    command.args(args).current_dir(cwd);
    command.env_remove("TEKMERION_REPO_ROOT");
    if let Some(root) = root {
        command.env("TEKMERION_REPO_ROOT", root);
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

fn rc_text(rel: &str) -> i32 {
    fixture_text(rel).trim().parse().unwrap()
}

fn assert_file_eq(actual: &Path, expected: &Path) {
    let got = fs::read(actual).unwrap_or_else(|e| panic!("read {}: {e}", actual.display()));
    let want = fs::read(expected).unwrap_or_else(|e| panic!("read {}: {e}", expected.display()));
    assert_eq!(
        got,
        want,
        "file bytes differ: {} vs {}",
        actual.display(),
        expected.display()
    );
}

// ---------------------------------------------------------------------------
// rate_stats
// ---------------------------------------------------------------------------

#[test]
fn rate_stats_cli_parity_and_refusals() {
    let bin = env!("CARGO_BIN_EXE_rate_stats");
    let dir = fixtures().join("rate_stats");
    let cases: &[(&str, &[&str])] = &[
        ("wilson_91_100", &["wilson", "91", "100"]),
        ("wilson_0_10", &["wilson", "0", "10"]),
        ("wilson_10_10", &["wilson", "10", "10"]),
        ("wilson_0_0", &["wilson", "0", "0"]),
        ("wilson_pretty", &["wilson", "5", "10", "--pretty"]),
        (
            "wilson_z",
            &["wilson", "5", "10", "--z", "1.959963984540054"],
        ),
        ("wilson_invalid_k", &["wilson", "11", "10"]),
        ("wilson_invalid_z", &["wilson", "1", "2", "--z", "-1"]),
        (
            "wilson_invalid_conf",
            &["wilson", "1", "2", "--confidence", "1.0"],
        ),
        (
            "evaluate_empty",
            &[
                "evaluate",
                "--rule",
                "rule.json",
                "--observations",
                "obs_empty.json",
            ],
        ),
        (
            "evaluate_continue",
            &[
                "evaluate",
                "--rule",
                "rule.json",
                "--observations",
                "obs_continue.json",
            ],
        ),
        (
            "evaluate_stop_success",
            &[
                "evaluate",
                "--rule",
                "rule.json",
                "--observations",
                "obs_stop_success.json",
            ],
        ),
        (
            "evaluate_stop_refusal",
            &[
                "evaluate",
                "--rule",
                "rule.json",
                "--observations",
                "obs_stop_refusal.json",
            ],
        ),
        (
            "evaluate_continued",
            &[
                "evaluate",
                "--rule",
                "rule.json",
                "--observations",
                "obs_continued_after_stop.json",
            ],
        ),
        (
            "evaluate_reorder",
            &[
                "evaluate",
                "--rule",
                "rule.json",
                "--observations",
                "obs_reorder.json",
            ],
        ),
        (
            "evaluate_attempt_exceeded",
            &[
                "evaluate",
                "--rule",
                "rule.json",
                "--observations",
                "obs_attempt_exceeded.json",
            ],
        ),
        (
            "evaluate_requested_ok",
            &[
                "evaluate",
                "--rule",
                "rule.json",
                "--observations",
                "obs_stop_success.json",
                "--requested-stop",
                "2",
            ],
        ),
        (
            "evaluate_requested_unmet",
            &[
                "evaluate",
                "--rule",
                "rule.json",
                "--observations",
                "obs_continue.json",
                "--requested-stop",
                "2",
            ],
        ),
        (
            "checkpoint_pretty",
            &[
                "checkpoint",
                "--rule",
                "rule.json",
                "--checkpoint",
                "2",
                "--k",
                "1",
                "--n",
                "2",
                "--pretty",
            ],
        ),
        (
            "checkpoint_undefined",
            &[
                "checkpoint",
                "--rule",
                "rule.json",
                "--checkpoint",
                "2",
                "--k",
                "0",
                "--n",
                "0",
            ],
        ),
        (
            "validate_protocol",
            &["validate-protocol", "--protocol", "protocol.json"],
        ),
        (
            "validate_protocol_bad",
            &["validate-protocol", "--protocol", "protocol_bad.json"],
        ),
    ];
    for (name, args) in cases {
        let output = run_bin_clean_env(bin, args, &dir, None);
        assert_eq!(
            output.status.code(),
            Some(rc_text(&format!("rate_stats/{name}.rc"))),
            "{name}: {}",
            stderr(&output)
        );
        assert_eq!(
            stdout(&output),
            fixture_text(&format!("rate_stats/{name}.stdout")),
            "{name} stdout differs"
        );
        assert_eq!(stderr(&output), "", "{name} unexpected stderr");
    }
    // Usage refusal: no command exits nonzero with a stderr diagnostic.
    let output = run_bin_clean_env(bin, &[], &dir, None);
    assert_eq!(output.status.code(), Some(2));
    assert!(!stderr(&output).is_empty());
}

// ---------------------------------------------------------------------------
// failure_memory
// ---------------------------------------------------------------------------

#[test]
fn failure_memory_committed_and_synthetic_parity() {
    let bin = env!("CARGO_BIN_EXE_failure_memory");
    let root = repo_root();
    let fix = fixtures().join("failure_memory");

    let output = run_bin_clean_env(bin, &["check"], &root, None);
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    assert_eq!(
        stdout(&output),
        fixture_text("failure_memory/committed_check_stdout.txt")
    );
    assert_eq!(stderr(&output), "");

    let output = run_bin_clean_env(bin, &["query", "--kind", "semantic_gap"], &root, None);
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    assert_eq!(
        stdout(&output),
        fixture_text("failure_memory/committed_query_semantic_gap_stdout.json")
    );

    let output = run_bin_clean_env(bin, &["prompt", "--task", "cmadd"], &root, None);
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    assert_eq!(
        stdout(&output),
        fixture_text("failure_memory/committed_prompt_task_cmadd_stdout.txt")
    );

    let synthetic = fix.join("root");
    let synthetic_str = synthetic.to_string_lossy().into_owned();
    let output = run_bin_clean_env(bin, &["--repo", &synthetic_str, "export"], &root, None);
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    assert_eq!(
        stdout(&output),
        fixture_text("failure_memory/synthetic_export_stdout.json")
    );
    // Leakage filter must drop protected-target and prohibited-term records.
    let export_text = stdout(&output);
    assert!(!export_text
        .to_lowercase()
        .contains("arm.protected.secret.correct"));
    assert!(!export_text.to_lowercase().contains("mont_help"));

    let output = run_bin_clean_env(bin, &["--repo", &synthetic_str, "prompt"], &root, None);
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    assert_eq!(
        stdout(&output),
        fixture_text("failure_memory/synthetic_prompt_stdout.txt")
    );

    let output = run_bin_clean_env(
        bin,
        &["--repo", &synthetic_str, "query", "--kind", "semantic_gap"],
        &root,
        None,
    );
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    assert_eq!(
        stdout(&output),
        fixture_text("failure_memory/synthetic_query_semantic_gap_stdout.json")
    );

    // Write mode + check mode + tamper refusal on a temporary directory.
    let temp = temp_dir("failure-memory");
    let out_dir = temp.join("out");
    let out_str = out_dir.to_string_lossy().into_owned();
    let output = run_bin_clean_env(
        bin,
        &["--repo", &synthetic_str, "export", "--out", &out_str],
        &root,
        None,
    );
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    assert_file_eq(
        &out_dir.join("export.json"),
        &fix.join("synthetic_export_stdout.json"),
    );
    assert_file_eq(
        &out_dir.join("prompt.txt"),
        &fix.join("synthetic_prompt_stdout.txt"),
    );
    let output = run_bin_clean_env(
        bin,
        &["--repo", &synthetic_str, "check", "--dir", &out_str],
        &root,
        None,
    );
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    assert!(stdout(&output).contains("check=ok dead_ends=1 events=1"));
    fs::write(out_dir.join("prompt.txt"), "tampered\n").unwrap();
    let output = run_bin_clean_env(
        bin,
        &["--repo", &synthetic_str, "check", "--dir", &out_str],
        &root,
        None,
    );
    assert_eq!(output.status.code(), Some(1));
    assert!(stdout(&output).contains("check=FAIL"));
    assert!(stdout(&output).contains("drift"));

    // Missing store root is refused with exit 2 and a stderr diagnostic.
    let missing = temp.join("no-store");
    let missing_str = missing.to_string_lossy().into_owned();
    let output = run_bin_clean_env(
        bin,
        &[
            "--repo",
            &synthetic_str,
            "--store-root",
            &missing_str,
            "export",
        ],
        &root,
        None,
    );
    assert_eq!(output.status.code(), Some(2));
    assert!(stderr(&output).contains("failure_memory: refused:"));
    let _ = fs::remove_dir_all(temp);
}

// ---------------------------------------------------------------------------
// rate_confidence_report
// ---------------------------------------------------------------------------

#[test]
fn rate_confidence_report_parity_write_and_refusals() {
    let bin = env!("CARGO_BIN_EXE_rate_confidence_report");
    let root = repo_root();
    let fix = fixtures().join("rate_confidence_report");

    let output = run_bin_clean_env(bin, &["--check"], &root, None);
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    assert_eq!(
        stdout(&output),
        fixture_text("rate_confidence_report/committed_check_stdout.txt")
    );
    assert_eq!(stderr(&output), "");

    let output = run_bin_clean_env(bin, &[], &root, None);
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    assert_eq!(
        stdout(&output),
        fixture_text("rate_confidence_report/committed_default_stdout.txt")
    );

    let temp = temp_dir("rate-confidence");
    let temp_root = temp.join("root");
    copy_dir(&fix.join("root"), &temp_root);
    let output = run_bin_clean_env(bin, &["--check"], &root, Some(&temp_root));
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    assert_eq!(
        stdout(&output),
        fixture_text("rate_confidence_report/root_check_stdout.txt")
    );

    // Tamper a copied output: check must fail.
    let md_path = temp_root.join("research/axis-a/rate-confidence-intervals.md");
    fs::write(&md_path, "tampered\n").unwrap();
    let output = run_bin_clean_env(bin, &["--check"], &root, Some(&temp_root));
    assert_eq!(output.status.code(), Some(1));
    assert!(stdout(&output).contains("check=FAILED mismatch="));

    // Write regenerates both output files byte-identically.
    let output = run_bin_clean_env(bin, &["--write"], &root, Some(&temp_root));
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    assert_file_eq(
        &temp_root.join("research/axis-a/rate-confidence-intervals.json"),
        &fix.join("root/research/axis-a/rate-confidence-intervals.json"),
    );
    assert_file_eq(
        &temp_root.join("research/axis-a/rate-confidence-intervals.md"),
        &fix.join("root/research/axis-a/rate-confidence-intervals.md"),
    );
    let output = run_bin_clean_env(bin, &["--check"], &root, Some(&temp_root));
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));

    // Missing input is a data error (exit 1, no write).
    fs::remove_file(temp_root.join("research/experiments/xcii747/fast-results.json")).unwrap();
    let output = run_bin_clean_env(bin, &["--write"], &root, Some(&temp_root));
    assert_eq!(output.status.code(), Some(1));
    assert!(stderr(&output).contains("rate_confidence_report: error:"));

    // Mutually exclusive flags are refused with exit 2.
    let output = run_bin_clean_env(bin, &["--write", "--check"], &root, Some(&temp_root));
    assert_eq!(output.status.code(), Some(2));
    let _ = fs::remove_dir_all(temp);
}

// ---------------------------------------------------------------------------
// incremental_dsfb_bench
// ---------------------------------------------------------------------------

#[test]
fn incremental_dsfb_bench_structural_parity_and_refusals() {
    let bin = env!("CARGO_BIN_EXE_incremental_dsfb_bench");
    let root = repo_root();
    let fix = fixtures().join("incremental_dsfb_bench");
    let temp = temp_dir("incremental-bench");
    let bin_dir = temp.join("bin");
    copy_dir(&fix.join("bin"), &bin_dir);
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        for entry in fs::read_dir(&bin_dir).unwrap() {
            let entry = entry.unwrap();
            let path = entry.path();
            if path.is_file() {
                let mut permissions = fs::metadata(&path).unwrap().permissions();
                permissions.set_mode(0o755);
                fs::set_permissions(&path, permissions).unwrap();
            }
        }
    }
    let old_path = std::env::var("PATH").unwrap_or_default();
    let path_value = format!("{}:{old_path}", bin_dir.display());
    let out_path = temp.join("report.json");
    let out_str = out_path.to_string_lossy().into_owned();
    let mut command = Command::new(bin);
    command
        .args(["--out", &out_str, "--iterations", "2", "--warmup", "0"])
        .current_dir(&root)
        .env("PATH", &path_value)
        .env_remove("TEKMERION_REPO_ROOT");
    let output = command.output().unwrap();
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    assert_eq!(
        fs::read(&out_path).unwrap(),
        fixture_bytes("incremental_dsfb_bench/expected_report.json")
    );
    let expected_size = fixture_bytes("incremental_dsfb_bench/expected_report.json").len();
    assert_eq!(
        stdout(&output),
        format!("wrote {out_str} ({expected_size} bytes)\n")
    );
    assert_eq!(stderr(&output), "");

    // Missing rustc on PATH: refused with exit 1.
    let empty = temp.join("empty-path");
    fs::create_dir_all(&empty).unwrap();
    let missing_out = temp.join("missing.json");
    let output = run_bin(
        bin,
        &["--out", &missing_out.to_string_lossy(), "--iterations", "1"],
        &root,
        &[("PATH", empty.to_string_lossy().into_owned())],
    );
    assert_eq!(output.status.code(), Some(1));
    assert!(stderr(&output).contains("rustc not available"));
    assert!(!missing_out.exists());

    // Bad CLI argument exits 2.
    let output = run_bin(
        bin,
        &["--iterations", "not-an-int"],
        &root,
        &[("PATH", path_value.clone())],
    );
    assert_eq!(output.status.code(), Some(2));
    let _ = fs::remove_dir_all(temp);
}

// ---------------------------------------------------------------------------
// Fixture hygiene
// ---------------------------------------------------------------------------

#[test]
fn fixtures_are_compact_and_contain_no_python() {
    fn walk(dir: &Path, files: &mut Vec<PathBuf>) {
        for entry in fs::read_dir(dir).unwrap() {
            let entry = entry.unwrap();
            if entry.path().is_dir() {
                walk(&entry.path(), files);
            } else {
                files.push(entry.path());
            }
        }
    }
    let mut files = Vec::new();
    walk(&fixtures(), &mut files);
    assert!(!files.is_empty());
    for path in files {
        let name = path.file_name().unwrap().to_string_lossy();
        assert!(!name.ends_with(".py") && !name.ends_with(".pyc"));
        let size = fs::metadata(&path).unwrap().len();
        assert!(
            size < 8 * 1024 * 1024,
            "{} is {size} bytes (limit 8 MiB)",
            path.display()
        );
    }
}

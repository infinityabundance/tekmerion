//! T11.131.7d integration tests: native Rust ports of the cache, prediction,
//! counterexample, snapshot, evidence, repair-ledger and sealed-report tools.
//!
//! Fixtures under `tests/fixtures/t11_131_7d/` were recorded from the Python
//! prototypes before the port; these tests invoke only native Rust binaries or
//! library APIs and run without a Python runtime. Write-mode tests operate on
//! temporary copies; no proof/kernel/HOL build, network or protected path is
//! touched. Volatile timing fields are normalised explicitly where the Python
//! prototype measured wall-clock time.

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::atomic::{AtomicU64, Ordering};

use tekmerion::tools::math_state_snapshot as mss;
use tekmerion::tools::pending_repair_ledger as prl;
use tekmerion::tools::py_json::{self, ParseOptions, J};
use tekmerion::tools::sha256;

static COUNTER: AtomicU64 = AtomicU64::new(0);

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn fixtures() -> PathBuf {
    repo_root().join("tests/fixtures/t11_131_7d")
}

fn temp_dir(tag: &str) -> PathBuf {
    let path = std::env::temp_dir().join(format!(
        "tekmerion-t11-131-7d-{tag}-{}-{}",
        std::process::id(),
        COUNTER.fetch_add(1, Ordering::SeqCst)
    ));
    let _ = fs::remove_dir_all(&path);
    fs::create_dir_all(&path).unwrap();
    path
}

fn bin_path(name: &str) -> &'static str {
    match name {
        "sealed_report" => env!("CARGO_BIN_EXE_sealed_report"),
        "engine_prediction" => env!("CARGO_BIN_EXE_engine_prediction"),
        "concrete_counterexample" => env!("CARGO_BIN_EXE_concrete_counterexample"),
        "instruction_sim_cache" => env!("CARGO_BIN_EXE_instruction_sim_cache"),
        "lemma_cache" => env!("CARGO_BIN_EXE_lemma_cache"),
        "current_evidence" => env!("CARGO_BIN_EXE_current_evidence"),
        "math_state_snapshot" => env!("CARGO_BIN_EXE_math_state_snapshot"),
        "pending_repair_ledger" => env!("CARGO_BIN_EXE_pending_repair_ledger"),
        other => panic!("unknown binary {other}"),
    }
}

fn run_bin(name: &str, args: &[&str], cwd: &Path) -> Output {
    let mut command = Command::new(bin_path(name));
    command.args(args).current_dir(cwd);
    command.env_remove("TEKMERION_REPO_ROOT");
    command
        .output()
        .unwrap_or_else(|error| panic!("running {name}: {error}"))
}

fn fixture_text(rel: &str) -> String {
    let path = fixtures().join(rel);
    fs::read_to_string(&path).unwrap_or_else(|error| panic!("fixture {}: {error}", path.display()))
}

fn fixture_bytes(rel: &str) -> Vec<u8> {
    let path = fixtures().join(rel);
    fs::read(&path).unwrap_or_else(|error| panic!("fixture {}: {error}", path.display()))
}

fn rc_file(rel: &str) -> i32 {
    fixture_text(rel)
        .trim()
        .parse()
        .unwrap_or_else(|_| panic!("bad rc fixture {rel}"))
}

fn stdout(output: &Output) -> String {
    String::from_utf8_lossy(&output.stdout).into_owned()
}

fn stderr(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

fn parse_j(text: &str) -> J {
    py_json::parse(text, ParseOptions::relaxed())
        .unwrap_or_else(|error| panic!("JSON parse failed: {error:?}\n{text}"))
}

fn canonical_equal(a: &J, b: &J) -> bool {
    a.dumps_canonical(true) == b.dumps_canonical(true)
}

fn normalize_keys(value: &J, keys: &[&str]) -> J {
    match value {
        J::Obj(members) => J::Obj(
            members
                .iter()
                .map(|(key, item)| {
                    let normalized = if keys.contains(&key.as_str()) {
                        match item {
                            J::Null => J::Null,
                            _ => J::Float(0.0),
                        }
                    } else {
                        normalize_keys(item, keys)
                    };
                    (key.clone(), normalized)
                })
                .collect(),
        ),
        J::Arr(items) => J::Arr(
            items
                .iter()
                .map(|item| normalize_keys(item, keys))
                .collect(),
        ),
        other => other.clone(),
    }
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

fn copy_file_to(source: &Path, target: &Path) {
    if let Some(parent) = target.parent() {
        fs::create_dir_all(parent).unwrap();
    }
    fs::copy(source, target).unwrap();
}

fn copy_visible_ml(source: &Path, target: &Path) {
    let Ok(entries) = fs::read_dir(source) else {
        return;
    };
    for entry in entries.flatten() {
        let name = entry.file_name();
        let name_text = name.to_string_lossy();
        if name_text.starts_with('.') {
            continue;
        }
        let path = entry.path();
        let target_path = target.join(&name);
        if path.is_dir() {
            copy_visible_ml(&path, &target_path);
        } else if path.is_file() && path.extension().and_then(|e| e.to_str()) == Some("ml") {
            copy_file_to(&path, &target_path);
        }
    }
}

fn j_obj(pairs: Vec<(&str, J)>) -> J {
    J::obj(pairs)
}

fn j_str(text: &str) -> J {
    J::str(text)
}

// ---------------------------------------------------------------------------
// Fixture discipline
// ---------------------------------------------------------------------------

fn walk_fixture_files(directory: &Path, out: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(directory).unwrap() {
        let entry = entry.unwrap();
        let path = entry.path();
        if path.is_dir() {
            walk_fixture_files(&path, out);
        } else {
            out.push(path);
        }
    }
}

#[test]
fn fixtures_are_compact_and_contain_no_python() {
    let root = fixtures();
    let mut files = Vec::new();
    walk_fixture_files(&root, &mut files);
    assert!(!files.is_empty());
    let mut max_size = 0u64;
    for path in &files {
        let metadata = fs::metadata(path).unwrap();
        max_size = max_size.max(metadata.len());
        assert!(
            metadata.len() < 8_388_608,
            "fixture blob over 8 MiB: {} ({})",
            path.display(),
            metadata.len()
        );
        let extension = path
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        assert!(
            !matches!(extension.as_str(), "py" | "pyc" | "pyo"),
            "python file in fixtures: {}",
            path.display()
        );
        let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
        assert!(
            name != "answer.fed" && name != "statement.txt",
            "answer/query text must not be committed as a fixture: {}",
            path.display()
        );
    }
    assert!(max_size < 8_388_608);
}

// ---------------------------------------------------------------------------
// sealed_report
// ---------------------------------------------------------------------------

#[test]
fn sealed_report_parity_and_data_error() {
    let out_dir = temp_dir("sealed_report_write");
    let json_out = out_dir.join("report.json");
    let md_out = out_dir.join("report.md");
    let root_arg = "tests/fixtures/t11_131_7d/sealed_report_repo";
    let output = run_bin(
        "sealed_report",
        &[
            "--root",
            root_arg,
            "--json-out",
            json_out.to_str().unwrap(),
            "--md-out",
            md_out.to_str().unwrap(),
        ],
        &repo_root(),
    );
    assert_eq!(output.status.code(), Some(rc_file("sealed_report.rc")));
    assert_eq!(stderr(&output), fixture_text("sealed_report.stderr"));
    let expected_stdout = fixture_text("sealed_report.stdout");
    let actual_stdout = stdout(&output);
    let actual_lines: Vec<&str> = actual_stdout.lines().collect();
    let expected_lines: Vec<&str> = expected_stdout.lines().collect();
    assert_eq!(actual_lines.len(), expected_lines.len());
    for (actual, expected) in actual_lines.iter().zip(expected_lines.iter()) {
        if actual.starts_with("sealed_report: wrote ") {
            assert!(expected.starts_with("sealed_report: wrote "));
        } else {
            assert_eq!(actual, expected);
        }
    }
    assert_eq!(
        fs::read(&json_out).unwrap(),
        fixture_bytes("sealed_report_expected.json")
    );
    assert_eq!(
        fs::read(&md_out).unwrap(),
        fixture_bytes("sealed_report_expected.md")
    );

    // Mutated DATA_ERROR input: no outputs written, refusal exit 2.
    let mutated_root = temp_dir("sealed_report_mut");
    copy_dir(&fixtures().join("sealed_report_repo"), &mutated_root);
    let results_path = mutated_root.join("research/axis-a/sealed-results.csv");
    let text = fs::read_to_string(&results_path).unwrap();
    let mutated = text.replacen(
        ",valid,proved,refused,false,",
        ",valid,proved,emitted,true,",
        1,
    );
    assert_ne!(mutated, text);
    fs::write(&results_path, mutated).unwrap();
    let bad_json = mutated_root.join("out-report.json");
    let bad_md = mutated_root.join("out-report.md");
    let bad = run_bin(
        "sealed_report",
        &[
            "--root",
            mutated_root.to_str().unwrap(),
            "--json-out",
            bad_json.to_str().unwrap(),
            "--md-out",
            bad_md.to_str().unwrap(),
        ],
        &repo_root(),
    );
    assert_eq!(bad.status.code(), Some(rc_file("sealed_report_refuse.rc")));
    assert_eq!(stdout(&bad), fixture_text("sealed_report_refuse.stdout"));
    assert_eq!(stderr(&bad), fixture_text("sealed_report_refuse.stderr"));
    assert!(!bad_json.exists());
    assert!(!bad_md.exists());
    let _ = fs::remove_dir_all(&out_dir);
    let _ = fs::remove_dir_all(&mutated_root);
}

// ---------------------------------------------------------------------------
// engine_prediction
// ---------------------------------------------------------------------------

fn ep_predict_args<'a>(root: &'a str, log_rel: &'a str, extra: &[&'a str]) -> Vec<&'a str> {
    let mut args: Vec<&str> = vec!["--root", root, "predict", "--log", log_rel];
    args.extend_from_slice(extra);
    args
}

#[test]
fn engine_prediction_cli_parity_and_refusals() {
    let base = "engine_prediction";
    let root_rel = "tests/fixtures/t11_131_7d/engine_prediction";
    let output = run_bin(
        "engine_prediction",
        &["--root", root_rel, "validate", "--log", "log.json"],
        &repo_root(),
    );
    assert_eq!(
        output.status.code(),
        Some(rc_file(&format!("{base}/validate.rc")))
    );
    assert_eq!(
        stdout(&output),
        fixture_text(&format!("{base}/validate.out"))
    );
    assert_eq!(
        stderr(&output),
        fixture_text(&format!("{base}/validate.err"))
    );

    let write_root = temp_dir("ep_write");
    copy_file_to(
        &fixtures().join("engine_prediction/log.json"),
        &write_root.join("log.json"),
    );
    copy_dir(
        &fixtures().join("engine_prediction/evidence"),
        &write_root.join("evidence"),
    );
    let write_root_text = write_root.to_str().unwrap().to_string();
    let output = run_bin(
        "engine_prediction",
        &[
            "--root",
            &write_root_text,
            "report",
            "--log",
            "log.json",
            "--write",
            "--out-json",
            "calibration.json",
            "--out-md",
            "calibration.md",
        ],
        &repo_root(),
    );
    assert_eq!(
        output.status.code(),
        Some(rc_file(&format!("{base}/report_write.rc")))
    );
    assert_eq!(
        stdout(&output),
        fixture_text(&format!("{base}/report_write.out"))
    );
    assert_eq!(
        stderr(&output),
        fixture_text(&format!("{base}/report_write.err"))
    );
    assert_eq!(
        fs::read(write_root.join("calibration.json")).unwrap(),
        fixture_bytes("engine_prediction/expected_calibration.json")
    );
    assert_eq!(
        fs::read(write_root.join("calibration.md")).unwrap(),
        fixture_bytes("engine_prediction/expected_calibration.md")
    );

    let output = run_bin(
        "engine_prediction",
        &["--root", root_rel, "report", "--log", "log.json"],
        &repo_root(),
    );
    assert_eq!(
        output.status.code(),
        Some(rc_file(&format!("{base}/report_stdout.rc")))
    );
    assert_eq!(
        output.stdout,
        fixture_bytes(&format!("{base}/report_stdout.out"))
    );
    assert_eq!(
        stderr(&output),
        fixture_text(&format!("{base}/report_stdout.err"))
    );

    let output = run_bin(
        "engine_prediction",
        &[
            "--root",
            root_rel,
            "report",
            "--log",
            "log.json",
            "--check",
            "--out-json",
            "expected_calibration.json",
            "--out-md",
            "expected_calibration.md",
        ],
        &repo_root(),
    );
    assert_eq!(
        output.status.code(),
        Some(rc_file(&format!("{base}/report_check.rc")))
    );
    assert_eq!(
        stdout(&output),
        fixture_text(&format!("{base}/report_check.out"))
    );
    assert_eq!(
        stderr(&output),
        fixture_text(&format!("{base}/report_check.err"))
    );

    // Fresh predict + outcome CLI flow matches Python log bytes and outputs.
    let fresh_root = temp_dir("ep_fresh");
    copy_dir(
        &fixtures().join("engine_prediction/evidence"),
        &fresh_root.join("evidence"),
    );
    let fresh_root_text = fresh_root.to_str().unwrap().to_string();
    let predict_args: Vec<&str> = vec![
        "--root",
        &fresh_root_text,
        "predict",
        "--log",
        "log.json",
        "--prediction-id",
        "f1",
        "--target",
        "target-x",
        "--scope",
        "scope-y",
        "--created-utc",
        "2026-12-19T11:00:00Z",
        "--expected-outcome",
        "close",
        "--probability",
        "0.5",
        "--rationale",
        "fresh fixture",
        "--author",
        "tester",
        "--model",
        "unit-test",
        "--mode",
        "prospective",
    ];
    let output = run_bin("engine_prediction", &predict_args, &repo_root());
    assert_eq!(
        output.status.code(),
        Some(rc_file(&format!("{base}/fresh_predict.rc")))
    );
    assert_eq!(
        stdout(&output),
        fixture_text(&format!("{base}/fresh_predict.stdout"))
    );
    assert_eq!(
        stderr(&output),
        fixture_text(&format!("{base}/fresh_predict.stderr"))
    );
    let outcome_args: Vec<&str> = vec![
        "--root",
        &fresh_root_text,
        "outcome",
        "--log",
        "log.json",
        "--prediction-id",
        "f1",
        "--observed-utc",
        "2026-12-19T11:01:00Z",
        "--actual-outcome",
        "close",
        "--evidence",
        "evidence/out.txt",
    ];
    let output = run_bin("engine_prediction", &outcome_args, &repo_root());
    assert_eq!(
        output.status.code(),
        Some(rc_file(&format!("{base}/fresh_outcome.rc")))
    );
    assert_eq!(
        stdout(&output),
        fixture_text(&format!("{base}/fresh_outcome.stdout"))
    );
    assert_eq!(
        stderr(&output),
        fixture_text(&format!("{base}/fresh_outcome.stderr"))
    );
    assert_eq!(
        fs::read(fresh_root.join("log.json")).unwrap(),
        fixture_bytes("engine_prediction/fresh_log_expected.json")
    );

    // Refusal fixtures via mutate-free CLI commands on temporary roots.
    let dup_root = temp_dir("ep_dup");
    copy_file_to(
        &fixtures().join("engine_prediction/log.json"),
        &dup_root.join("log.json"),
    );
    copy_dir(
        &fixtures().join("engine_prediction/evidence"),
        &dup_root.join("evidence"),
    );
    let dup_root_text = dup_root.to_str().unwrap().to_string();
    let output = run_bin(
        "engine_prediction",
        &ep_predict_args(
            &dup_root_text,
            "log.json",
            &[
                "--prediction-id",
                "p1",
                "--target",
                "t",
                "--scope",
                "s",
                "--created-utc",
                "2026-12-19T10:01:00Z",
                "--expected-outcome",
                "close",
                "--rationale",
                "fixture rationale",
                "--author",
                "tester",
                "--model",
                "unit-test",
                "--mode",
                "prospective",
            ],
        ),
        &repo_root(),
    );
    assert_eq!(
        output.status.code(),
        Some(rc_file(&format!("{base}/refuse_duplicate.rc")))
    );
    assert_eq!(
        output.stdout,
        fixture_bytes(&format!("{base}/refuse_duplicate.out"))
    );
    assert_eq!(
        stderr(&output),
        fixture_text(&format!("{base}/refuse_duplicate.err"))
    );

    let ts_root = temp_dir("ep_ts");
    let ts_root_text = ts_root.to_str().unwrap().to_string();
    let output = run_bin(
        "engine_prediction",
        &ep_predict_args(
            &ts_root_text,
            "log.json",
            &[
                "--prediction-id",
                "p1",
                "--target",
                "t",
                "--scope",
                "s",
                "--created-utc",
                "2026-12-19T10:00:00",
                "--expected-outcome",
                "close",
                "--rationale",
                "fixture rationale",
                "--author",
                "tester",
                "--model",
                "unit-test",
                "--mode",
                "prospective",
            ],
        ),
        &repo_root(),
    );
    assert_eq!(
        output.status.code(),
        Some(rc_file(&format!("{base}/refuse_timestamp.rc")))
    );
    assert_eq!(
        output.stdout,
        fixture_bytes(&format!("{base}/refuse_timestamp.out"))
    );
    assert_eq!(
        stderr(&output),
        fixture_text(&format!("{base}/refuse_timestamp.err"))
    );

    let sec_root = temp_dir("ep_sec");
    let sec_root_text = sec_root.to_str().unwrap().to_string();
    let output = run_bin(
        "engine_prediction",
        &ep_predict_args(
            &sec_root_text,
            "log.json",
            &[
                "--prediction-id",
                "p1",
                "--target",
                "t",
                "--scope",
                "s",
                "--created-utc",
                "2026-12-19T10:00:00Z",
                "--expected-outcome",
                "close",
                "--rationale",
                "secret: fixturevalue",
                "--author",
                "tester",
                "--model",
                "unit-test",
                "--mode",
                "prospective",
            ],
        ),
        &repo_root(),
    );
    assert_eq!(
        output.status.code(),
        Some(rc_file(&format!("{base}/refuse_secret.rc")))
    );
    assert_eq!(
        output.stdout,
        fixture_bytes(&format!("{base}/refuse_secret.out"))
    );
    assert_eq!(
        stderr(&output),
        fixture_text(&format!("{base}/refuse_secret.err"))
    );

    let ev_root = temp_dir("ep_ev");
    copy_file_to(
        &fixtures().join("engine_prediction/log.json"),
        &ev_root.join("log.json"),
    );
    copy_dir(
        &fixtures().join("engine_prediction/evidence"),
        &ev_root.join("evidence"),
    );
    let ev_root_text = ev_root.to_str().unwrap().to_string();
    let output = run_bin(
        "engine_prediction",
        &[
            "--root",
            &ev_root_text,
            "outcome",
            "--log",
            "log.json",
            "--prediction-id",
            "p4",
            "--actual-outcome",
            "close",
            "--evidence",
            "missing.txt",
        ],
        &repo_root(),
    );
    assert_eq!(
        output.status.code(),
        Some(rc_file(&format!("{base}/refuse_missing_evidence.rc")))
    );
    assert_eq!(
        output.stdout,
        fixture_bytes(&format!("{base}/refuse_missing_evidence.out"))
    );
    assert_eq!(
        stderr(&output),
        fixture_text(&format!("{base}/refuse_missing_evidence.err"))
    );
    for directory in [write_root, fresh_root, dup_root, ts_root, sec_root, ev_root] {
        let _ = fs::remove_dir_all(directory);
    }
}

// ---------------------------------------------------------------------------
// concrete_counterexample
// ---------------------------------------------------------------------------

const CONCRETE_TIMING_KEYS: &[&str] = &[
    "elapsed_ms",
    "detection_ms",
    "minimization_ms",
    "total_ms",
    "min_ms",
    "median_ms",
    "mean_ms",
    "p95_ms",
    "max_ms",
];

fn assert_concrete_case(name: &str, args: &[&str]) {
    let base = format!("concrete_counterexample/{name}");
    let output = run_bin("concrete_counterexample", args, &repo_root());
    assert_eq!(
        output.status.code(),
        Some(rc_file(&format!("{base}.rc"))),
        "rc mismatch for {name}; stderr={}",
        stderr(&output)
    );
    assert_eq!(
        stderr(&output),
        fixture_text(&format!("{base}.stderr")),
        "stderr mismatch for {name}"
    );
    let expected = parse_j(&fixture_text(&format!("{base}.stdout")));
    let actual = parse_j(&stdout(&output));
    let expected_norm = normalize_keys(&expected, CONCRETE_TIMING_KEYS);
    let actual_norm = normalize_keys(&actual, CONCRETE_TIMING_KEYS);
    assert!(
        canonical_equal(&expected_norm, &actual_norm),
        "stdout mismatch for {name}"
    );
}

#[test]
fn concrete_counterexample_parity() {
    assert_concrete_case("search_correct", &["search", "--random-cases", "4"]);
    assert_concrete_case(
        "search_missing_carry",
        &[
            "search",
            "--random-cases",
            "4",
            "--variant",
            "missing_carry",
        ],
    );
    assert_concrete_case(
        "search_interleaved",
        &["search", "--random-cases", "8", "--variant", "interleaved"],
    );
    assert_concrete_case(
        "search_no_reduction",
        &[
            "search",
            "--random-cases",
            "4",
            "--reference",
            "no_reduction",
        ],
    );
    assert_concrete_case(
        "search_bad_variant",
        &["search", "--width", "1", "--variant", "missing_carry"],
    );
    assert_concrete_case("search_bad_width", &["search", "--width", "0"]);
    assert_concrete_case(
        "search_alias_modes",
        &[
            "search",
            "--random-cases",
            "2",
            "--alias-modes",
            "disjoint,forward_a",
        ],
    );
    assert_concrete_case(
        "search_max_cases",
        &["search", "--random-cases", "2", "--max-cases", "5"],
    );
    assert_concrete_case(
        "search_no_minimize",
        &[
            "search",
            "--random-cases",
            "4",
            "--variant",
            "missing_carry",
            "--no-minimize",
        ],
    );
    assert_concrete_case("demo", &["demo", "--random-cases", "4"]);
    assert_concrete_case(
        "benchmark",
        &[
            "benchmark",
            "--width",
            "2",
            "--repeats",
            "2",
            "--random-cases",
            "4",
        ],
    );
}

// ---------------------------------------------------------------------------
// instruction_sim_cache
// ---------------------------------------------------------------------------

fn normalize_repo_path(text: &str) -> String {
    text.replace(&repo_root().display().to_string(), "<REPO>")
}

#[test]
fn instruction_sim_cache_parity() {
    let base = "instruction_sim_cache";
    let repo = repo_root().display().to_string();
    let output = run_bin(
        "instruction_sim_cache",
        &["--root", &repo, "context"],
        &repo_root(),
    );
    assert_eq!(
        output.status.code(),
        Some(rc_file(&format!("{base}/context.rc")))
    );
    assert_eq!(
        stdout(&output),
        fixture_text(&format!("{base}/context.stdout"))
    );
    assert_eq!(
        stderr(&output),
        fixture_text(&format!("{base}/context.stderr"))
    );

    let dev_work = temp_dir("isc_dev");
    let dev_args = vec![
        "--root",
        &repo,
        "measure",
        "--objects",
        "tests/fixtures/bench/s2n-bignum/arm/generic/bignum_add.o",
        "tests/fixtures/bench/s2n-bignum/x86/generic/bignum_add.o",
        "--workdir",
        dev_work.to_str().unwrap(),
        "--mode",
        "development",
        "--task-id",
        "t1111165-test",
        "--passes",
        "2",
    ];
    let output = run_bin("instruction_sim_cache", &dev_args, &repo_root());
    assert_eq!(
        output.status.code(),
        Some(rc_file(&format!("{base}/measure_dev.rc")))
    );
    assert_eq!(
        stdout(&output),
        fixture_text(&format!("{base}/measure_dev.stdout"))
    );
    assert_eq!(
        stderr(&output),
        fixture_text(&format!("{base}/measure_dev.stderr"))
    );

    let sealed_work = temp_dir("isc_sealed");
    let sealed_args = vec![
        "--root",
        &repo,
        "measure",
        "--objects",
        "tests/fixtures/bench/s2n-bignum/arm/generic/bignum_add.o",
        "--workdir",
        sealed_work.to_str().unwrap(),
        "--mode",
        "sealed",
        "--task-id",
        "t1111165-sealed",
        "--passes",
        "1",
    ];
    let output = run_bin("instruction_sim_cache", &sealed_args, &repo_root());
    assert_eq!(
        output.status.code(),
        Some(rc_file(&format!("{base}/measure_sealed.rc")))
    );
    assert_eq!(
        stdout(&output),
        fixture_text(&format!("{base}/measure_sealed.stdout"))
    );
    assert_eq!(
        stderr(&output),
        fixture_text(&format!("{base}/measure_sealed.stderr"))
    );

    let missing_work = temp_dir("isc_missing");
    let missing_args = vec![
        "--root",
        &repo,
        "measure",
        "--objects",
        "tests/fixtures/bench/s2n-bignum/arm/generic/does_not_exist.o",
        "--workdir",
        missing_work.to_str().unwrap(),
    ];
    let output = run_bin("instruction_sim_cache", &missing_args, &repo_root());
    assert_eq!(
        output.status.code(),
        Some(rc_file(&format!("{base}/measure_missing_object.rc")))
    );
    assert_eq!(
        stdout(&output),
        fixture_text(&format!("{base}/measure_missing_object.stdout"))
    );
    assert_eq!(
        normalize_repo_path(&stderr(&output)),
        normalize_repo_path(&fixture_text(&format!(
            "{base}/measure_missing_object.stderr"
        )))
    );

    let bad_passes_work = temp_dir("isc_bad_passes");
    let bad_passes_args = vec![
        "--root",
        &repo,
        "measure",
        "--objects",
        "tests/fixtures/bench/s2n-bignum/arm/generic/bignum_add.o",
        "--workdir",
        bad_passes_work.to_str().unwrap(),
        "--passes",
        "0",
    ];
    let output = run_bin("instruction_sim_cache", &bad_passes_args, &repo_root());
    assert_eq!(
        output.status.code(),
        Some(rc_file(&format!("{base}/measure_bad_passes.rc")))
    );
    assert_eq!(
        stdout(&output),
        fixture_text(&format!("{base}/measure_bad_passes.stdout"))
    );
    assert_eq!(
        stderr(&output),
        fixture_text(&format!("{base}/measure_bad_passes.stderr"))
    );

    let bad_mode_work = temp_dir("isc_bad_mode");
    let bad_mode_args = vec![
        "--root",
        &repo,
        "measure",
        "--objects",
        "tests/fixtures/bench/s2n-bignum/arm/generic/bignum_add.o",
        "--workdir",
        bad_mode_work.to_str().unwrap(),
        "--mode",
        "bogus",
    ];
    let output = run_bin("instruction_sim_cache", &bad_mode_args, &repo_root());
    assert_eq!(
        output.status.code(),
        Some(rc_file(&format!("{base}/measure_bad_arch_opt.rc")))
    );
    assert_eq!(
        stdout(&output),
        fixture_text(&format!("{base}/measure_bad_arch_opt.stdout"))
    );
    // Rust CLI prints a compact argparse-style error line instead of the full
    // Python usage block; the exit code and refusal text are preserved.
    assert!(stderr(&output).contains("invalid choice"));
    for directory in [
        dev_work,
        sealed_work,
        missing_work,
        bad_passes_work,
        bad_mode_work,
    ] {
        let _ = fs::remove_dir_all(directory);
    }
}

// ---------------------------------------------------------------------------
// lemma_cache
// ---------------------------------------------------------------------------

fn assert_lemma_case(name: &str, args: &[&str]) {
    let base = format!("lemma_cache/{name}");
    let output = run_bin("lemma_cache", args, &repo_root());
    assert_eq!(
        output.status.code(),
        Some(rc_file(&format!("{base}.rc"))),
        "rc mismatch for {name}; stderr={}",
        stderr(&output)
    );
    assert_eq!(
        stderr(&output),
        fixture_text(&format!("{base}.stderr")),
        "stderr mismatch for {name}"
    );
    let expected_out = fixture_text(&format!("{base}.stdout"));
    let actual_out = stdout(&output);
    if expected_out.starts_with('{') {
        let expected = normalize_keys(&parse_j(&expected_out), &["elapsed_s"]);
        let actual = normalize_keys(&parse_j(&actual_out), &["elapsed_s"]);
        assert!(
            canonical_equal(&expected, &actual),
            "stdout JSON mismatch for {name}"
        );
    } else {
        assert_eq!(actual_out, expected_out, "stdout mismatch for {name}");
    }
}

#[test]
fn lemma_cache_parity() {
    let graph = "tests/fixtures/t11_131_7d/lemma_cache/graph.json";
    let cycle = "tests/fixtures/t11_131_7d/lemma_cache/graph_cycle.json";
    assert_lemma_case("context", &["context"]);
    let work = temp_dir("lc_seq");
    let work_text = work.to_str().unwrap().to_string();
    assert_lemma_case(
        "recheck_cold",
        &[
            "recheck",
            "--graph",
            graph,
            "--workdir",
            &work_text,
            "--task-id",
            "cli-test",
        ],
    );
    assert_lemma_case(
        "recheck_warm",
        &[
            "recheck",
            "--graph",
            graph,
            "--workdir",
            &work_text,
            "--task-id",
            "cli-test",
        ],
    );
    assert_lemma_case(
        "recheck_changed_L3",
        &[
            "recheck",
            "--graph",
            graph,
            "--workdir",
            &work_text,
            "--task-id",
            "cli-test",
            "--changed",
            "L3",
            "--admit-only",
        ],
    );
    assert_lemma_case(
        "recheck_changed_L1",
        &[
            "recheck",
            "--graph",
            graph,
            "--workdir",
            &work_text,
            "--task-id",
            "cli-test",
            "--changed",
            "L1",
        ],
    );
    let unknown_work = work.join("unknown");
    let unknown_text = unknown_work.to_str().unwrap().to_string();
    assert_lemma_case(
        "recheck_unknown_changed",
        &[
            "recheck",
            "--graph",
            graph,
            "--workdir",
            &unknown_text,
            "--task-id",
            "cli-test",
            "--changed",
            "NOPE",
        ],
    );
    let cycle_work = work.join("cycle");
    let cycle_text = cycle_work.to_str().unwrap().to_string();
    assert_lemma_case(
        "recheck_cycle",
        &[
            "recheck",
            "--graph",
            cycle,
            "--workdir",
            &cycle_text,
            "--task-id",
            "cli-test",
        ],
    );
    let demo_work = temp_dir("lc_demo");
    let demo_text = demo_work.to_str().unwrap().to_string();
    assert_lemma_case(
        "demo",
        &["demo", "--workdir", &demo_text, "--task-id", "cli-demo"],
    );
    let _ = fs::remove_dir_all(&work);
    let _ = fs::remove_dir_all(&demo_work);
}

// ---------------------------------------------------------------------------
// current_evidence
// ---------------------------------------------------------------------------

fn assert_current_evidence_case(name: &str, args: &[&str]) -> Output {
    let base = format!("current_evidence/{name}");
    let output = run_bin("current_evidence", args, &repo_root());
    assert_eq!(
        output.status.code(),
        Some(rc_file(&format!("{base}.rc"))),
        "rc mismatch for {name}; stderr={}",
        stderr(&output)
    );
    assert_eq!(
        stdout(&output),
        fixture_text(&format!("{base}.stdout")),
        "stdout mismatch for {name}"
    );
    assert_eq!(
        stderr(&output),
        fixture_text(&format!("{base}.stderr")),
        "stderr mismatch for {name}"
    );
    output
}

#[test]
fn current_evidence_parity() {
    assert_current_evidence_case("self_test", &["--self-test"]);
    assert_current_evidence_case("default", &[]);
    assert_current_evidence_case(
        "missing_task",
        &[
            "--coverage",
            "tests/fixtures/t11_131_7d/current_evidence/missing_task_coverage.csv",
        ],
    );
    assert_current_evidence_case(
        "refuse_missing_replay",
        &["--replay", "tests/fixtures/t11_131_7d/does-not-exist.json"],
    );
    assert_current_evidence_case(
        "refuse_missing_coverage",
        &[
            "--coverage",
            "tests/fixtures/t11_131_7d/no-such-coverage.csv",
        ],
    );
    let out_dir = temp_dir("ce_out");
    let out_file = out_dir.join("audit.json");
    assert_current_evidence_case("out", &["--out", out_file.to_str().unwrap()]);
    assert_eq!(
        fs::read(&out_file).unwrap(),
        fixture_bytes("current_evidence/expected_audit.json")
    );
    let _ = fs::remove_dir_all(&out_dir);
}

// ---------------------------------------------------------------------------
// math_state_snapshot
// ---------------------------------------------------------------------------

fn normalize_mss_stdout(text: &str) -> String {
    let timing_keys = [
        "restore_median_ms",
        "startup_pin_verify_median_ms",
        "cold_rebuild_median_ms",
        "speedup_multiplier",
        "restore_over_cold_ratio",
        "branch_median_ms",
        "diff_median_ms",
        "merge_median_ms",
        "replay_median_ms",
        "verify_median_ms",
    ];
    text.split_whitespace()
        .map(|token| {
            if let Some((key, _)) = token.split_once('=') {
                if timing_keys.contains(&key) {
                    return format!("{key}=<TIMING>");
                }
            }
            token.to_string()
        })
        .collect::<Vec<_>>()
        .join(" ")
}

const MSS_BENCH_TIMING_KEYS: &[&str] = &[
    "median_ms",
    "mean_ms",
    "min_ms",
    "max_ms",
    "cold_vs_restored_speedup_multiplier",
    "restore_over_cold_ratio",
];

#[test]
fn math_state_snapshot_cli_parity() {
    let base = "math_state_snapshot";
    let output = run_bin("math_state_snapshot", &["validate-policy"], &repo_root());
    assert_eq!(
        output.status.code(),
        Some(rc_file(&format!("{base}/validate_policy.rc")))
    );
    assert_eq!(
        stdout(&output),
        fixture_text(&format!("{base}/validate_policy.stdout"))
    );
    assert_eq!(
        stderr(&output),
        fixture_text(&format!("{base}/validate_policy.stderr"))
    );

    let output = run_bin(
        "math_state_snapshot",
        &[
            "bench",
            "--workdir",
            "/tmp/unused-bad-arg",
            "--iterations",
            "0",
        ],
        &repo_root(),
    );
    assert_eq!(
        output.status.code(),
        Some(rc_file(&format!("{base}/refuse_bad_argument.rc")))
    );
    assert_eq!(
        stdout(&output),
        fixture_text(&format!("{base}/refuse_bad_argument.stdout"))
    );
    assert_eq!(
        stderr(&output),
        fixture_text(&format!("{base}/refuse_bad_argument.stderr"))
    );

    let workdir = temp_dir("mss_bench");
    let bench_workdir = workdir.join("bench");
    let report_path = workdir.join("report.json");
    let bench_args = [
        "bench",
        "--workdir",
        bench_workdir.to_str().unwrap(),
        "--iterations",
        "2",
        "--entries",
        "2",
        "--out",
        report_path.to_str().unwrap(),
    ];
    let output = run_bin("math_state_snapshot", &bench_args, &repo_root());
    assert_eq!(
        output.status.code(),
        Some(rc_file(&format!("{base}/bench.rc")))
    );
    assert_eq!(
        normalize_mss_stdout(&stdout(&output)),
        normalize_mss_stdout(&fixture_text(&format!("{base}/bench.stdout")))
    );
    assert_eq!(
        stderr(&output),
        fixture_text(&format!("{base}/bench.stderr"))
    );
    let expected_report = parse_j(&fixture_text(&format!("{base}/bench_report.json")));
    let actual_report = parse_j(&fs::read_to_string(&report_path).unwrap());
    assert!(canonical_equal(
        &normalize_keys(&expected_report, MSS_BENCH_TIMING_KEYS),
        &normalize_keys(&actual_report, MSS_BENCH_TIMING_KEYS)
    ));
    assert_eq!(
        actual_report
            .get("fixture")
            .and_then(|f| f.get("snapshot_digest"))
            .cloned(),
        expected_report
            .get("fixture")
            .and_then(|f| f.get("snapshot_digest"))
            .cloned()
    );
    assert_eq!(
        actual_report
            .get("restore_verdict_summary")
            .and_then(|v| v.get("state_digest"))
            .cloned(),
        expected_report
            .get("restore_verdict_summary")
            .and_then(|v| v.get("state_digest"))
            .cloned()
    );
    assert_eq!(
        actual_report
            .get("firing_control")
            .and_then(|v| v.get("match"))
            .cloned(),
        Some(J::Bool(true))
    );

    // Non-fresh workdir refusal.
    let dirty = temp_dir("mss_dirty");
    fs::write(dirty.join("marker"), b"x").unwrap();
    let dirty_out = run_bin(
        "math_state_snapshot",
        &[
            "bench",
            "--workdir",
            dirty.to_str().unwrap(),
            "--iterations",
            "1",
        ],
        &repo_root(),
    );
    assert_eq!(dirty_out.status.code(), Some(3));
    let dirty_stderr = stderr(&dirty_out);
    assert!(dirty_stderr
        .starts_with("math_state_snapshot: REFUSED reason=bench-workdir-not-fresh detail="));
    assert!(dirty_stderr.contains(&dirty.display().to_string()));
    let _ = fs::remove_dir_all(&workdir);
    let _ = fs::remove_dir_all(&dirty);
}

fn mss_restore<'a>(
    store: &'a mss::SnapshotStore,
    snapshot_digest: Option<&'a str>,
    fingerprint: &'a J,
    context: &'a J,
    knowledge: &'a J,
    tier: &'a str,
    trusted_run_id: Option<&'a str>,
    task_id: Option<&'a str>,
    worker_id: Option<&'a str>,
    isolation: &'a J,
) -> Result<J, mss::SnapshotRefusal> {
    store.restore(mss::RestoreRequest {
        snapshot_digest,
        current_kernel_fingerprint: fingerprint,
        semantic_context: context,
        knowledge_policy: knowledge,
        tier,
        trusted_run_id,
        task_id,
        worker_id,
        isolation: Some(isolation),
        firing_control: None,
        obligation: None,
        write_verdict: None,
        cold_replay: snapshot_digest.is_none(),
    })
}

fn mss_isolation(tmp: &Path) -> J {
    j_obj(vec![
        (
            "scratch_parent",
            j_str(&tmp.join("scratch").display().to_string()),
        ),
        ("env", J::obj(Vec::<(String, J)>::new())),
        (
            "inherited_fds",
            J::Arr(vec![J::Int(0), J::Int(1), J::Int(2)]),
        ),
    ])
}

#[test]
fn math_state_snapshot_library_lifecycle_and_refusals() {
    let tmp = temp_dir("mss_lib");
    let store_root = tmp.join("store");
    let repo = repo_root();
    let store = mss::SnapshotStore::new(&store_root, None, Some(&repo)).unwrap();
    let (witness, layers) = mss::make_demo_fixture(&store, "arm", 2).unwrap();
    let (assumptions, dependencies) = mss::demo_assumptions_and_dependencies();
    let context = mss::demo_semantic_context();
    let knowledge = mss::demo_knowledge_policy_development();
    let tier_scope = j_obj(vec![
        ("tier", j_str("development")),
        ("trusted_run_id", j_str("bench-run-1")),
        ("store_scope", j_str("persisted")),
        ("task_id", j_str("t1111810-bench")),
        ("worker_id", j_str("worker-1")),
    ]);
    let created = store
        .create_snapshot(
            &layers,
            &witness,
            &context,
            &knowledge,
            &tier_scope,
            &assumptions,
            &dependencies,
        )
        .unwrap();
    let digest = created
        .get("snapshot_digest")
        .and_then(J::as_str)
        .unwrap()
        .to_string();
    let verified = store.verify_snapshot(&digest).unwrap();
    assert_eq!(verified.get("chain_length").and_then(J::as_i64), Some(1));
    let replay = store.deterministic_replay(&digest).unwrap();
    assert_eq!(
        replay
            .get("replayed_snapshots")
            .and_then(J::as_arr)
            .map(|items| items.len()),
        Some(1)
    );
    let fingerprint = witness.get("kernel_fingerprint").cloned().unwrap();
    let isolation = mss_isolation(&tmp);
    let verdict_path = tmp.join("verdict.json");
    let mut obligation_called = false;
    let mut obligation = |verdict: &J| {
        assert_eq!(verdict.get("obligation_started"), Some(&J::Bool(true)));
        assert_eq!(
            verdict.get("kernel_fingerprint_verified_before_obligation"),
            Some(&J::Bool(true))
        );
        obligation_called = true;
    };
    let verdict = store
        .restore(mss::RestoreRequest {
            snapshot_digest: Some(&digest),
            current_kernel_fingerprint: &fingerprint,
            semantic_context: &context,
            knowledge_policy: &knowledge,
            tier: "development",
            trusted_run_id: Some("bench-run-1"),
            task_id: Some("t1111810-bench"),
            worker_id: Some("worker-1"),
            isolation: Some(&isolation),
            firing_control: None,
            obligation: Some(&mut obligation),
            write_verdict: Some(&verdict_path),
            cold_replay: false,
        })
        .unwrap();
    assert!(obligation_called);
    assert_eq!(verdict.get("status").and_then(J::as_str), Some("restored"));
    assert_eq!(verdict.get("parent_state_unchanged"), Some(&J::Bool(true)));
    assert_eq!(verdict.get("obligation_started"), Some(&J::Bool(true)));
    assert!(verdict_path.is_file());
    assert_eq!(
        fs::read_to_string(&verdict_path).unwrap(),
        format!("{}\n", mss::canonical_json(&verdict))
    );
    let scratch_parent = tmp.join("scratch");
    assert_eq!(fs::read_dir(&scratch_parent).unwrap().count(), 0);

    // Isolation: inherited fd outside {0,1,2} refused.
    let bad_fd_iso = j_obj(vec![
        (
            "scratch_parent",
            j_str(&scratch_parent.display().to_string()),
        ),
        ("env", J::obj(Vec::<(String, J)>::new())),
        ("inherited_fds", J::Arr(vec![J::Int(9)])),
    ]);
    let error = mss_restore(
        &store,
        Some(&digest),
        &fingerprint,
        &context,
        &knowledge,
        "development",
        Some("bench-run-1"),
        Some("t1111810-bench"),
        Some("worker-1"),
        &bad_fd_iso,
    )
    .unwrap_err();
    assert_eq!(error.reason, "inherited-fd");
    assert_eq!(error.detail, "fd=9");

    // Cross-task / cross-worker / fingerprint / context / knowledge refusals.
    let error = mss_restore(
        &store,
        Some(&digest),
        &fingerprint,
        &context,
        &knowledge,
        "development",
        Some("bench-run-1"),
        Some("other-task"),
        Some("worker-1"),
        &isolation,
    )
    .unwrap_err();
    assert_eq!(error.reason, "cross-task-restore-refused");
    let error = mss_restore(
        &store,
        Some(&digest),
        &fingerprint,
        &context,
        &knowledge,
        "development",
        Some("bench-run-1"),
        Some("t1111810-bench"),
        Some("other-worker"),
        &isolation,
    )
    .unwrap_err();
    assert_eq!(error.reason, "cross-worker-restore-refused");
    let mut wrong_fp = fingerprint.clone();
    if let J::Obj(members) = &mut wrong_fp {
        for (key, value) in members.iter_mut() {
            if key == "constants" {
                *value = J::Int(129);
            }
        }
    }
    let error = mss_restore(
        &store,
        Some(&digest),
        &wrong_fp,
        &context,
        &knowledge,
        "development",
        Some("bench-run-1"),
        Some("t1111810-bench"),
        Some("worker-1"),
        &isolation,
    )
    .unwrap_err();
    assert_eq!(error.reason, "kernel-fingerprint-mismatch");
    let wrong_context = j_obj(vec![
        ("id", j_str("other-context")),
        ("digest", j_str(&"f".repeat(64))),
    ]);
    let error = mss_restore(
        &store,
        Some(&digest),
        &fingerprint,
        &wrong_context,
        &knowledge,
        "development",
        Some("bench-run-1"),
        Some("t1111810-bench"),
        Some("worker-1"),
        &isolation,
    )
    .unwrap_err();
    assert_eq!(error.reason, "semantic-context-mismatch");
    let production_knowledge = j_obj(vec![
        ("mode", j_str("production")),
        ("policy_digest", j_str(&"e".repeat(64))),
    ]);
    let error = mss_restore(
        &store,
        Some(&digest),
        &fingerprint,
        &context,
        &production_knowledge,
        "development",
        Some("bench-run-1"),
        Some("t1111810-bench"),
        Some("worker-1"),
        &isolation,
    )
    .unwrap_err();
    assert_eq!(error.reason, "knowledge-policy-mismatch");

    // Cold replay verdict when no snapshot digest is supplied.
    let cold = store
        .cold_replay_verdict(
            "development",
            &context,
            &knowledge,
            &fingerprint,
            Some("t1111810-bench"),
            Some("worker-1"),
        )
        .unwrap();
    assert_eq!(cold.get("status").and_then(J::as_str), Some("cold_replay"));
    assert_eq!(cold.get("persisted_snapshot_used"), Some(&J::Bool(false)));
    let error = store
        .restore(mss::RestoreRequest {
            snapshot_digest: None,
            current_kernel_fingerprint: &fingerprint,
            semantic_context: &context,
            knowledge_policy: &knowledge,
            tier: "development",
            trusted_run_id: Some("bench-run-1"),
            task_id: Some("t1111810-bench"),
            worker_id: Some("worker-1"),
            isolation: Some(&isolation),
            firing_control: None,
            obligation: None,
            write_verdict: None,
            cold_replay: false,
        })
        .unwrap_err();
    assert_eq!(error.reason, "cold-replay-required");

    // Branch, diff, merge and rollback.
    let verified_layers = verified.get("layers").cloned().unwrap();
    let base_content = verified_layers.get("construction").cloned().unwrap();
    let base_entries = base_content.get("entries").cloned().unwrap();
    let base_requires = base_content.get("requires").cloned().unwrap();
    let add_entry = |key: &str, value: J| -> J {
        let mut entries = match base_entries.clone() {
            J::Obj(members) => members,
            _ => Vec::new(),
        };
        entries.push((key.to_string(), value));
        let change = j_obj(vec![
            ("entries", J::Obj(entries)),
            ("requires", base_requires.clone()),
        ]);
        j_obj(vec![("construction", change)])
    };
    let branched = store
        .branch_snapshot(
            &digest,
            &add_entry("extra", j_obj(vec![("value", j_str("left"))])),
            None,
            None,
        )
        .unwrap();
    let branched_digest = branched
        .get("snapshot_digest")
        .and_then(J::as_str)
        .unwrap()
        .to_string();
    assert_eq!(
        branched.get("changed_layers").and_then(J::as_arr),
        Some(&[J::Str("construction".to_string())][..])
    );
    let diff = store.diff(&digest, &branched_digest).unwrap();
    assert_eq!(
        diff.get("changed_layers").and_then(J::as_arr),
        Some(&[J::Str("construction".to_string())][..])
    );
    let branch_other = store
        .branch_snapshot(
            &digest,
            &add_entry("other", j_obj(vec![("value", j_str("right"))])),
            None,
            None,
        )
        .unwrap();
    let other_digest = branch_other
        .get("snapshot_digest")
        .and_then(J::as_str)
        .unwrap()
        .to_string();
    let merged = store
        .merge(&digest, &branched_digest, &other_digest)
        .unwrap();
    let merged_digest = merged
        .get("snapshot_digest")
        .and_then(J::as_str)
        .unwrap()
        .to_string();
    let merged_verified = store.verify_snapshot(&merged_digest).unwrap();
    let merged_entries = merged_verified
        .get("layers")
        .and_then(|l| l.get("construction"))
        .and_then(|c| c.get("entries"))
        .and_then(J::as_obj)
        .unwrap();
    assert!(merged_entries.iter().any(|(k, _)| k.as_str() == "extra"));
    assert!(merged_entries.iter().any(|(k, _)| k.as_str() == "other"));

    // Conflicting merge fails closed.
    let conflict_one = store
        .branch_snapshot(&digest, &add_entry("conflict_key", j_str("a")), None, None)
        .unwrap();
    let conflict_two = store
        .branch_snapshot(&digest, &add_entry("conflict_key", j_str("b")), None, None)
        .unwrap();
    let error = store
        .merge(
            &digest,
            conflict_one
                .get("snapshot_digest")
                .and_then(J::as_str)
                .unwrap(),
            conflict_two
                .get("snapshot_digest")
                .and_then(J::as_str)
                .unwrap(),
        )
        .unwrap_err();
    assert_eq!(error.reason, "merge-conflict");
    assert_eq!(error.detail, "construction.entries.conflict_key");

    let rolled = store.rollback(&branched_digest, &digest).unwrap();
    let rolled_digest = rolled
        .get("snapshot_digest")
        .and_then(J::as_str)
        .unwrap()
        .to_string();
    let rolled_verified = store.verify_snapshot(&rolled_digest).unwrap();
    assert_eq!(
        rolled_verified
            .get("manifest")
            .and_then(|m| m.get("parent"))
            .and_then(J::as_str),
        Some(branched_digest.as_str())
    );
    let error = store.rollback(&branched_digest, &other_digest).unwrap_err();
    assert_eq!(error.reason, "rollback-not-ancestor");

    // Tier policy: sealed snapshot must be ephemeral-same-run and same run.
    let sealed_knowledge = mss::demo_knowledge_policy_sealed();
    let sealed_scope = j_obj(vec![
        ("tier", j_str("sealed")),
        ("trusted_run_id", j_str("run-7")),
        ("store_scope", j_str("ephemeral-same-run")),
        ("task_id", j_str("task-9")),
        ("worker_id", j_str("worker-3")),
    ]);
    let sealed_created = store
        .create_snapshot(
            &layers,
            &witness,
            &context,
            &sealed_knowledge,
            &sealed_scope,
            &assumptions,
            &dependencies,
        )
        .unwrap();
    let sealed_digest = sealed_created
        .get("snapshot_digest")
        .and_then(J::as_str)
        .unwrap()
        .to_string();
    let sealed_verdict = mss_restore(
        &store,
        Some(&sealed_digest),
        &fingerprint,
        &context,
        &sealed_knowledge,
        "sealed",
        Some("run-7"),
        Some("task-9"),
        Some("worker-3"),
        &isolation,
    )
    .unwrap();
    assert_eq!(
        sealed_verdict.get("status").and_then(J::as_str),
        Some("restored")
    );
    let error = mss_restore(
        &store,
        Some(&sealed_digest),
        &fingerprint,
        &context,
        &sealed_knowledge,
        "sealed",
        Some("run-8"),
        Some("task-9"),
        Some("worker-3"),
        &isolation,
    )
    .unwrap_err();
    assert_eq!(error.reason, "earlier-run-snapshot-refused");
    let persisted_sealed = j_obj(vec![
        ("tier", j_str("sealed")),
        ("trusted_run_id", j_str("run-7")),
        ("store_scope", j_str("persisted")),
        ("task_id", j_str("task-9")),
        ("worker_id", j_str("worker-3")),
    ]);
    let error = store
        .create_snapshot(
            &layers,
            &witness,
            &context,
            &sealed_knowledge,
            &persisted_sealed,
            &assumptions,
            &dependencies,
        )
        .unwrap_err();
    assert_eq!(error.reason, "persisted-snapshot-refused-for-tier");

    // Layer prohibited flag/token refusals.
    let mut bad_layers = layers.clone();
    if let J::Obj(members) = &mut bad_layers {
        for (name, value) in members.iter_mut() {
            if name == "construction" {
                if let Some(entries) = value.get_mut("entries") {
                    if let J::Obj(entries) = entries {
                        entries.push(("target_specific".to_string(), J::Bool(true)));
                    }
                }
            }
        }
    }
    let error = store
        .create_snapshot(
            &bad_layers,
            &witness,
            &context,
            &knowledge,
            &tier_scope,
            &assumptions,
            &dependencies,
        )
        .unwrap_err();
    assert_eq!(error.reason, "prohibited-creation-flag");
    assert!(error.detail.contains("target_specific"));
    let mut token_layers = layers.clone();
    if let J::Obj(members) = &mut token_layers {
        for (name, value) in members.iter_mut() {
            if name == "construction" {
                if let Some(entries) = value.get_mut("entries") {
                    if let J::Obj(entries) = entries {
                        entries.push((
                            "bad_token".to_string(),
                            j_obj(vec![("note", j_str("new_axiom"))]),
                        ));
                    }
                }
            }
        }
    }
    let error = store
        .create_snapshot(
            &token_layers,
            &witness,
            &context,
            &knowledge,
            &tier_scope,
            &assumptions,
            &dependencies,
        )
        .unwrap_err();
    assert_eq!(error.reason, "prohibited-token");
    assert!(error.detail.contains("new_axiom"));

    // Firing control: periodic, force and fail-closed mismatch.
    let verified_manifest = verified.get("manifest").cloned().unwrap();
    let mut firing = mss::FiringControl::new(Some(2));
    let first = firing
        .check(&store, &digest, &verified_manifest, &verified_layers, false)
        .unwrap();
    assert_eq!(first.get("fired"), Some(&J::Bool(false)));
    let second = firing
        .check(&store, &digest, &verified_manifest, &verified_layers, false)
        .unwrap();
    assert_eq!(second.get("fired"), Some(&J::Bool(true)));
    assert_eq!(second.get("match"), Some(&J::Bool(true)));
    let forced = firing
        .check(&store, &digest, &verified_manifest, &verified_layers, true)
        .unwrap();
    assert_eq!(forced.get("match"), Some(&J::Bool(true)));
    let mut failing = mss::FiringControl::with_provider(
        Some(1),
        Box::new(|_store, _digest| Ok(j_obj(vec![("bogus", J::Bool(true))]))),
    );
    let error = failing
        .check(&store, &digest, &verified_manifest, &verified_layers, true)
        .unwrap_err();
    assert_eq!(error.reason, "firing-control-mismatch");
    assert!(failing.failed_closed);
    let error = failing
        .check(&store, &digest, &verified_manifest, &verified_layers, true)
        .unwrap_err();
    assert_eq!(error.reason, "firing-control-failed-closed");

    // Scratch validation, environment and deferred loading refusals.
    let scratch_parent = tmp.join("scratch_manual");
    let scratch = mss::create_fresh_scratch(&scratch_parent, Some("w1"), &[]).unwrap();
    let error = mss::validate_scratch_dir(&scratch, Some("w1"), &[]).unwrap_err();
    assert_eq!(error.reason, "shared-temp-dir");
    mss::purge_scratch(&scratch, Some("w1"));
    let error = mss::validate_scratch_dir(&scratch, Some("w1"), &[]).unwrap_err();
    assert_eq!(error.reason, "scratch-missing");
    let frozen_parent = tmp.join("frozen").join("child");
    let error = mss::create_fresh_scratch(&frozen_parent, None, &[tmp.join("frozen")]).unwrap_err();
    assert_eq!(error.reason, "temp-inside-frozen-image");
    let non_fresh_dir = tmp.join("non_fresh");
    fs::create_dir_all(&non_fresh_dir).unwrap();
    fs::write(non_fresh_dir.join("x"), b"x").unwrap();
    fs::set_permissions(&non_fresh_dir, fs::Permissions::from_mode(0o700)).unwrap();
    let error = mss::validate_scratch_dir(&non_fresh_dir, None, &[]).unwrap_err();
    assert_eq!(error.reason, "scratch-not-fresh");
    let error = mss::check_environment(
        &[("LD_PRELOAD".to_string(), "x".to_string())],
        &["LD_PRELOAD".to_string()],
        &[],
    )
    .unwrap_err();
    assert_eq!(error.reason, "prohibited-env");
    let error = mss::check_environment(
        &[("FOO".to_string(), "new_axiom".to_string())],
        &[],
        &["new_axiom".to_string()],
    )
    .unwrap_err();
    assert_eq!(error.reason, "prohibited-env-value-token");
    let error = store.image_pins("mips").unwrap_err();
    assert_eq!(error.reason, "unsupported-arch");
    let error = mss::SnapshotStore::new(
        &tmp.join("store_missing_policy"),
        Some(&tmp.join("no-such-policy.json")),
        Some(&repo),
    )
    .err()
    .unwrap();
    assert_eq!(error.reason, "policy-missing");

    // Tampered transition sidecar is refused on load/replay.
    let tamper_root = tmp.join("store_tamper");
    copy_dir(&store_root, &tamper_root);
    let transition_path = tamper_root
        .join("transitions")
        .join(format!("{digest}.json"));
    let mut transition = parse_j(&fs::read_to_string(&transition_path).unwrap());
    transition.insert("rule", j_str("tampered/v1"));
    fs::set_permissions(&transition_path, fs::Permissions::from_mode(0o644)).unwrap();
    fs::write(&transition_path, mss::canonical_json_bytes(&transition)).unwrap();
    fs::set_permissions(&transition_path, fs::Permissions::from_mode(0o444)).unwrap();
    let tamper_store = mss::SnapshotStore::new(&tamper_root, None, Some(&repo)).unwrap();
    let error = tamper_store.verify_snapshot(&digest).unwrap_err();
    assert_eq!(error.reason, "transition-rule-mismatch");

    let _ = fs::remove_dir_all(&tmp);
}

// ---------------------------------------------------------------------------
// pending_repair_ledger
// ---------------------------------------------------------------------------

fn prepare_prl_root(tag: &str) -> PathBuf {
    let root = temp_dir(tag);
    let repo = repo_root();
    for rel in [
        "research/axis-a/coverage.csv",
        "research/axis-a/answer-self-containment.json",
        "research/axis-a/self-containment-admission-status.json",
        "research/axis-a/evidence-refusals.csv",
        "tools/answer_self_containment_allowlist.json",
        "src/tools/emit.rs",
        "src/tools/shift_ir.rs",
    ] {
        copy_file_to(&repo.join(rel), &root.join(rel));
    }
    for directory in ["tools", "research/dev-corpus", "tests"] {
        copy_visible_ml(&repo.join(directory), &root.join(directory));
    }
    let scanner_bytes =
        fs::read(repo.join("research/axis-a/answer-self-containment.json")).unwrap();
    let scanner = parse_j(std::str::from_utf8(&scanner_bytes).unwrap());
    let mut copied = 0usize;
    for row in scanner.get("rows").and_then(J::as_arr).unwrap_or(&[]) {
        if row.get("status").and_then(J::as_str) == Some("unbound") {
            for key in ["answer_path", "query_path"] {
                let rel = row.get(key).and_then(J::as_str).unwrap();
                copy_file_to(&repo.join(rel), &root.join(rel));
            }
            copied += 1;
        }
    }
    assert_eq!(copied, 33);
    root
}

fn assert_prl_cli_case(name: &str, args: &[&str]) {
    let base = format!("pending_repair/{name}");
    let output = run_bin("pending_repair_ledger", args, &repo_root());
    assert_eq!(
        output.status.code(),
        Some(rc_file(&format!("{base}.rc"))),
        "rc mismatch for {name}; stderr={}",
        stderr(&output)
    );
    assert_eq!(
        stdout(&output),
        fixture_text(&format!("{base}.stdout")),
        "stdout mismatch for {name}"
    );
    assert_eq!(
        stderr(&output),
        fixture_text(&format!("{base}.stderr")),
        "stderr mismatch for {name}"
    );
}

#[test]
fn pending_repair_ledger_cli_api_parity() {
    // Live committed report: default summary and --check.
    assert_prl_cli_case("prl_default", &[]);
    assert_prl_cli_case("check", &["--check"]);

    let clean = prepare_prl_root("prl_clean");
    let clean_text = clean.to_str().unwrap().to_string();

    // --check on a fresh copy (reports missing) is DRIFT rc 1.
    assert_prl_cli_case("drift_missing", &["--root", &clean_text, "--check"]);

    // --write creates byte-identical JSON/Markdown and reports summary.
    assert_prl_cli_case("write", &["--root", &clean_text, "--write"]);
    assert_eq!(
        fs::read(clean.join("research/axis-a/self-containment-pending-repair.json")).unwrap(),
        fixture_bytes("pending_repair/expected_report.json")
    );
    assert_eq!(
        fs::read(clean.join("research/axis-a/self-containment-pending-repair.md")).unwrap(),
        fixture_bytes("pending_repair/expected_report.md")
    );
    assert_prl_cli_case("check_temp", &["--root", &clean_text, "--check"]);

    // --write fails closed on a modified committed Markdown file (DRIFT rc 1 on check).
    let drift_md_root = temp_dir("prl_drift_md");
    copy_dir(&clean, &drift_md_root);
    let md_path = drift_md_root.join("research/axis-a/self-containment-pending-repair.md");
    let mut md = fs::read(&md_path).unwrap();
    md.push(b'x');
    fs::write(&md_path, md).unwrap();
    let drift_root_text = drift_md_root.to_str().unwrap().to_string();
    // Python fixture record was PRODUCED with `--check` (see pending_repair/refuse_check_drift_md.*).
    let base = "pending_repair/refuse_check_drift_md";
    let output = run_bin(
        "pending_repair_ledger",
        &["--root", &drift_root_text, "--check"],
        &repo_root(),
    );
    assert_eq!(output.status.code(), Some(rc_file(&format!("{base}.rc"))));
    assert_eq!(stdout(&output), fixture_text(&format!("{base}.stdout")));
    assert_eq!(stderr(&output), fixture_text(&format!("{base}.stderr")));
    let _ = fs::remove_dir_all(&drift_md_root);

    // Protected write targets refused before touching inputs.
    assert_prl_cli_case(
        "refuse_protected_json",
        &[
            "--root",
            &clean_text,
            "--json",
            "research/axis-a/coverage.csv",
        ],
    );
    assert_prl_cli_case(
        "refuse_protected_obs_md",
        &[
            "--root",
            &clean_text,
            "--md",
            "research/axis-a/observations/arm.bignum_add.BIGNUM_ADD_CORRECT/answer.fed",
        ],
    );

    // Missing coverage ledger, scanner coverage mismatch and scanner schema mismatch.
    let missing_cov_root = temp_dir("prl_missing_cov");
    copy_dir(&clean, &missing_cov_root);
    fs::remove_file(missing_cov_root.join("research/axis-a/coverage.csv")).unwrap();
    let missing_cov_text = missing_cov_root.to_str().unwrap().to_string();
    assert_prl_cli_case("refuse_missing_coverage", &["--root", &missing_cov_text]);

    let scanner_cov_root = temp_dir("prl_scanner_cov");
    copy_dir(&clean, &scanner_cov_root);
    let coverage_sha =
        sha256::hex(&fs::read(scanner_cov_root.join("research/axis-a/coverage.csv")).unwrap());
    let scanner_path = scanner_cov_root.join("research/axis-a/answer-self-containment.json");
    let scanner_text = fs::read_to_string(&scanner_path).unwrap();
    assert!(scanner_text.contains(&coverage_sha));
    fs::write(
        &scanner_path,
        scanner_text.replacen(&coverage_sha, &"0".repeat(64), 1),
    )
    .unwrap();
    let scanner_cov_text = scanner_cov_root.to_str().unwrap().to_string();
    assert_prl_cli_case(
        "refuse_scanner_coverage_mismatch",
        &["--root", &scanner_cov_text],
    );

    let scanner_schema_root = temp_dir("prl_scanner_schema");
    copy_dir(&clean, &scanner_schema_root);
    let schema_path = scanner_schema_root.join("research/axis-a/answer-self-containment.json");
    let schema_text = fs::read_to_string(&schema_path).unwrap();
    let mutated_schema = schema_text.replacen(
        "\"schema\": \"tekmerion.answer-self-containment.v1\"",
        "\"schema\": \"wrong\"",
        1,
    );
    assert_ne!(mutated_schema, schema_text);
    fs::write(&schema_path, mutated_schema).unwrap();
    let scanner_schema_text = scanner_schema_root.to_str().unwrap().to_string();
    assert_prl_cli_case("refuse_scanner_schema", &["--root", &scanner_schema_text]);

    // Library guards: refuse_raw_mutation, require_sanctioned_repair, verify_dry_run_plan.
    let error = prl::refuse_raw_mutation("research/axis-a/coverage.csv").unwrap_err();
    assert_eq!(
        error.message(),
        fixture_text("pending_repair/api/refuse_raw_mutation.txt")
    );

    let report = prl::derive_ledger(&clean).unwrap();
    let row = report.get("rows").and_then(J::as_arr).unwrap()[0].clone();
    let error = prl::require_sanctioned_repair(&row, None).unwrap_err();
    assert_eq!(
        error.message(),
        fixture_text("pending_repair/api/require_evidence_none.txt")
    );
    let empty_evidence = j_obj(vec![]);
    let error = prl::require_sanctioned_repair(&row, Some(&empty_evidence)).unwrap_err();
    assert_eq!(
        error.message(),
        fixture_text("pending_repair/api/require_evidence_empty.txt")
    );
    let mut evidence_pairs: Vec<(&str, J)> = prl::REPAIR_EVIDENCE_KEYS
        .iter()
        .map(|key| (*key, j_str("x")))
        .collect();
    for (key, value) in evidence_pairs.iter_mut() {
        match *key {
            "new_answer_sha256" => *value = j_str(&"f".repeat(64)),
            "live_scanner_status" => *value = j_str("self_contained"),
            "evaluator_verdict" => *value = j_str("OK"),
            "admission_channel" => *value = j_str("sanctioned"),
            "emission_receipt"
            | "evaluator_receipt"
            | "sealed_replay_receipt"
            | "admission_receipt" => *value = j_str("research/receipts/x.md"),
            _ => {}
        }
    }
    let evidence = j_obj(evidence_pairs.clone());
    let ok = prl::require_sanctioned_repair(&row, Some(&evidence)).unwrap();
    assert!(canonical_equal(
        &ok,
        &parse_j(&fixture_text("pending_repair/api/require_ok.json"))
    ));
    let replace_evidence = |key: &str, value: &str| -> J {
        let mut pairs = evidence_pairs.clone();
        for (k, v) in pairs.iter_mut() {
            if *k == key {
                *v = j_str(value);
            }
        }
        j_obj(pairs)
    };
    let same_digest = replace_evidence(
        "new_answer_sha256",
        row.get("answer_sha256").and_then(J::as_str).unwrap(),
    );
    let error = prl::require_sanctioned_repair(&row, Some(&same_digest)).unwrap_err();
    assert_eq!(
        error.message(),
        fixture_text("pending_repair/api/require_same_digest.txt")
    );
    let bad_eval = replace_evidence("evaluator_verdict", "FAIL");
    let error = prl::require_sanctioned_repair(&row, Some(&bad_eval)).unwrap_err();
    assert_eq!(
        error.message(),
        fixture_text("pending_repair/api/require_eval_not_ok.txt")
    );
    let bad_admission = replace_evidence("admission_channel", "raw");
    let error = prl::require_sanctioned_repair(&row, Some(&bad_admission)).unwrap_err();
    assert_eq!(
        error.message(),
        fixture_text("pending_repair/api/require_admission_raw.txt")
    );
    let bad_receipt = replace_evidence("emission_receipt", "not/a/receipt");
    let error = prl::require_sanctioned_repair(&row, Some(&bad_receipt)).unwrap_err();
    assert_eq!(
        error.message(),
        fixture_text("pending_repair/api/require_receipt_path.txt")
    );

    // Dry-run answer mutation refusal (append one byte to the first pending answer).
    let first_answer = row.get("answer_path").and_then(J::as_str).unwrap();
    let answer_path = clean.join(first_answer);
    let mut bytes = fs::read(&answer_path).unwrap();
    bytes.push(b'X');
    fs::write(&answer_path, bytes).unwrap();
    let error = prl::verify_dry_run_plan(&clean, &report).unwrap_err();
    assert_eq!(
        error.message(),
        fixture_text("pending_repair/api/dry_run_answer_changed.txt")
    );

    // Coverage mutation is checked before rows.
    let coverage_path = clean.join("research/axis-a/coverage.csv");
    let mut coverage_bytes = fs::read(&coverage_path).unwrap();
    coverage_bytes.push(b'X');
    fs::write(&coverage_path, coverage_bytes).unwrap();
    let error = prl::verify_dry_run_plan(&clean, &report).unwrap_err();
    assert_eq!(
        error.message(),
        fixture_text("pending_repair/api/dry_run_coverage_changed.txt")
    );

    // Synthetic row-not-pending refusal (coverage hash matches the current copy).
    let current_coverage_sha = sha256::hex(&fs::read(&coverage_path).unwrap());
    let synthetic = j_obj(vec![
        (
            "source_hashes",
            j_obj(vec![(prl::COVERAGE_REL, j_str(&current_coverage_sha))]),
        ),
        (
            "rows",
            J::Arr(vec![j_obj(vec![
                ("task", j_str("t")),
                ("strict_admission_eligible", J::Bool(true)),
                ("repair_status", j_str("pending_repair")),
                ("pending_repair", J::Bool(true)),
            ])]),
        ),
    ]);
    let error = prl::verify_dry_run_plan(&clean, &synthetic).unwrap_err();
    assert_eq!(
        error.message(),
        fixture_text("pending_repair/api/dry_run_row_not_pending.txt")
    );

    for directory in [
        clean,
        missing_cov_root,
        scanner_cov_root,
        scanner_schema_root,
    ] {
        let _ = fs::remove_dir_all(directory);
    }
}

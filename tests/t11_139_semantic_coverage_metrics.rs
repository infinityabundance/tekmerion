//! T11.139.22 tests: semantic coverage and capability metrics.
//!
//! Deterministic output, committed-report parity, `--write`/`--check`
//! agreement, fail-closed missing/inconsistent inputs and negative controls.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};

use tekmerion::tools::measurement_util::PValue;
use tekmerion::tools::semantic_coverage_metrics as metrics;

static COUNTER: AtomicU64 = AtomicU64::new(0);

struct TempDir {
    path: PathBuf,
}

impl TempDir {
    fn new(label: &str) -> TempDir {
        let serial = COUNTER.fetch_add(1, Ordering::SeqCst);
        let path = std::env::temp_dir().join(format!(
            "tekmerion-t11139-22-{label}-{}-{serial}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).unwrap();
        TempDir { path }
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.path);
    }
}

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn copy_file(dest_root: &Path, rel: &str) {
    let src = repo_root().join(rel);
    let dst = dest_root.join(rel);
    if let Some(parent) = dst.parent() {
        fs::create_dir_all(parent).unwrap();
    }
    fs::copy(&src, &dst).unwrap_or_else(|error| panic!("copy {rel}: {error}"));
}

fn copy_dir_files(dest_root: &Path, rel: &str) {
    let src = repo_root().join(rel);
    let dst = dest_root.join(rel);
    fs::create_dir_all(&dst).unwrap();
    for entry in fs::read_dir(&src).unwrap() {
        let entry = entry.unwrap();
        let path = entry.path();
        if path.is_file() {
            fs::copy(&path, dst.join(entry.file_name())).unwrap();
        }
    }
}

fn copy_observations(dest_root: &Path) {
    let src = repo_root().join(metrics::OBSERVATIONS_REL);
    let dst = dest_root.join(metrics::OBSERVATIONS_REL);
    fs::create_dir_all(&dst).unwrap();
    let mut dirs: Vec<PathBuf> = fs::read_dir(&src)
        .unwrap()
        .filter_map(|entry| entry.ok().map(|entry| entry.path()))
        .filter(|path| path.is_dir())
        .collect();
    dirs.sort();
    for dir in dirs {
        let observation = dir.join("observation.json");
        if !observation.is_file() {
            continue;
        }
        let target_dir = dst.join(dir.file_name().unwrap());
        fs::create_dir_all(&target_dir).unwrap();
        fs::copy(&observation, target_dir.join("observation.json")).unwrap();
    }
}

fn build_fixture_root(dest: &Path) {
    for rel in metrics::REQUIRED_INPUTS {
        copy_file(dest, rel);
    }
    copy_dir_files(dest, metrics::CONSTRUCTION_RECORDS_REL);
    copy_observations(dest);
}

fn run_bin(args: &[String], cwd: &Path) -> (i32, String, String) {
    let output = Command::new(env!("CARGO_BIN_EXE_semantic_coverage_metrics"))
        .args(args)
        .current_dir(cwd)
        .output()
        .expect("spawn semantic_coverage_metrics");
    (
        output.status.code().unwrap_or(-1),
        String::from_utf8_lossy(&output.stdout).into_owned(),
        String::from_utf8_lossy(&output.stderr).into_owned(),
    )
}

fn first_observation_path(root: &Path) -> PathBuf {
    let dir = root.join(metrics::OBSERVATIONS_REL);
    let mut names: Vec<PathBuf> = fs::read_dir(&dir)
        .unwrap()
        .filter_map(|entry| entry.ok().map(|entry| entry.path()))
        .filter(|path| path.is_dir() && path.join("observation.json").is_file())
        .collect();
    names.sort();
    names[0].join("observation.json")
}

#[test]
fn derived_metrics_have_honest_provenance_and_committed_report_matches() {
    let root = repo_root();
    let report = metrics::build_report(&root).unwrap();
    let again = metrics::build_report(&root).unwrap();
    assert_eq!(metrics::render_json(&report), metrics::render_json(&again));
    assert_eq!(
        metrics::render_markdown(&report),
        metrics::render_markdown(&again)
    );

    let auto = report.get("autonomous_construction").unwrap();
    assert_eq!(auto.get_i64("accepted"), Some(292));
    assert_eq!(auto.get_i64("coverage_rows"), Some(898));
    let kind = auto.get("accepted_by_construction_kind").unwrap();
    assert_eq!(kind.get_i64("generated"), Some(248));
    assert_eq!(kind.get_i64("transplanted"), Some(44));
    let solver = auto.get("accepted_by_solver").unwrap();
    assert_eq!(solver.get_i64("solver-free"), Some(212));
    assert_eq!(solver.get_i64("solver-assisted"), Some(80));
    let records = auto.get("construction_records").unwrap();
    assert_eq!(records.get_i64("record_count"), Some(20));
    assert_eq!(records.get("methods").unwrap().get_i64("emitter"), Some(18));
    assert_eq!(records.get_i64("emitter_reproduces_true"), Some(20));
    assert_eq!(records.get_i64("hand_choice_count_sum"), Some(3));
    assert_eq!(
        records
            .get("sealed_verdict_status")
            .unwrap()
            .get_i64("CHECKED"),
        Some(20)
    );

    let checked = report.get("checked_outcomes").unwrap();
    assert_eq!(checked.get_i64("official_accepted"), Some(292));
    assert_eq!(checked.get_i64("unsupported"), Some(606));
    assert_eq!(checked.get_i64("official_failure"), Some(0));
    assert_eq!(checked.get_i64("superseded"), Some(0));
    assert_eq!(checked.get_i64("strict_self_contained_accepted"), Some(259));
    assert_eq!(checked.get_i64("strict_pending_repair"), Some(33));
    let obs = checked.get("bound_observations").unwrap();
    assert_eq!(obs.get_i64("observation_files"), Some(259));
    assert_eq!(obs.get_i64("hyp_zero"), Some(259));
    assert_eq!(obs.get_i64("frees_zero"), Some(259));
    assert_eq!(obs.get_i64("axiom_mask_1_2_3"), Some(259));
    assert_eq!(
        obs.get("verdict_status").unwrap().get_i64("checked"),
        Some(259)
    );

    let semantic = report.get("semantic_coverage").unwrap();
    let instr = semantic.get("instructions_to_relationships").unwrap();
    assert_eq!(instr.get("routines").unwrap().as_arr().unwrap().len(), 5);
    let instr_summary = instr.get("summary").unwrap();
    assert_eq!(instr_summary.get_i64("routines_measured"), Some(5));
    assert_eq!(instr_summary.get_i64("accumulate_steps_sum"), Some(216));
    assert_eq!(instr_summary.get_i64("span_positions_sum"), Some(359));
    assert_eq!(
        instr_summary.get_str("accumulate_fraction_sum"),
        Some("0.601671")
    );
    assert_eq!(
        instr
            .get("mulx_coverage_verification")
            .unwrap()
            .get_i64("missing_mulx_count"),
        Some(0)
    );
    let fwd = semantic.get("fwd_missing_equation").unwrap();
    assert!(fwd.get("per_routine_counts").unwrap().is_null());
    assert_eq!(fwd.get_i64("transcript_token_occurrences"), Some(0));
    assert_eq!(fwd.get_i64("transcript_files_scanned"), Some(14));
    assert_eq!(fwd.get_i64("documentation_occurrences"), Some(1));
    let residual = semantic.get("residual_independent_atoms").unwrap();
    let latest = residual.get("latest_observed").unwrap().as_arr().unwrap();
    assert_eq!(latest.len(), 6);
    for item in latest {
        assert_eq!(item.get_str("status"), Some("closed"));
        assert_eq!(item.get_i64("residual_independent_atoms"), Some(0));
    }
    assert_eq!(
        residual
            .get("history_observed")
            .unwrap()
            .as_arr()
            .unwrap()
            .len(),
        8
    );

    let expenditure = report.get("computational_expenditure").unwrap();
    let aggregate = expenditure.get("aggregate_from_marginal_cost").unwrap();
    assert_eq!(
        aggregate
            .get("measured_sessions_total")
            .unwrap()
            .get_i64("kernel_sessions"),
        Some(2795)
    );
    assert_eq!(
        aggregate
            .get("measured_sessions_total")
            .unwrap()
            .get_str("elapsed_s"),
        Some("106201.075")
    );
    assert_eq!(
        aggregate.get_i64("accepted_rows_with_measured_construction_receipt"),
        Some(5)
    );
    let per_summary = expenditure.get("per_routine_summary").unwrap();
    assert_eq!(per_summary.get_i64("rows"), Some(292));
    assert_eq!(
        per_summary.get_i64("rows_with_measured_construction_receipt"),
        Some(5)
    );
    assert_eq!(
        per_summary.get_i64("rows_with_observation_peak_rss"),
        Some(259)
    );
    assert_eq!(
        expenditure
            .get("per_routine")
            .unwrap()
            .as_arr()
            .unwrap()
            .len(),
        292
    );

    let provenance = report.get("provenance").unwrap().as_arr().unwrap();
    assert!(provenance
        .iter()
        .any(|item| item.get_str("path") == Some(metrics::COVERAGE_REL)));

    let committed_json = fs::read_to_string(root.join(metrics::DEFAULT_JSON_REL)).unwrap();
    let committed_md = fs::read_to_string(root.join(metrics::DEFAULT_MD_REL)).unwrap();
    assert_eq!(committed_json, metrics::render_json(&report));
    assert_eq!(committed_md, metrics::render_markdown(&report));

    let (code, stdout, stderr) = run_bin(
        &[
            "--root".into(),
            root.to_string_lossy().into_owned(),
            "--check".into(),
        ],
        &root,
    );
    assert_eq!(code, 0, "stderr: {stderr}");
    assert!(stdout.contains("semantic_coverage_metrics: OK"), "{stdout}");
    assert!(stdout.contains("accepted=292"), "{stdout}");
    assert!(stdout.contains("strict_self_contained=259"), "{stdout}");
}

#[test]
fn missing_renamed_or_inconsistent_inputs_fail_closed() {
    let tmp = TempDir::new("fixture");
    build_fixture_root(&tmp.path);
    let report = metrics::build_report(&tmp.path).unwrap();
    assert_eq!(
        metrics::render_json(&report),
        metrics::render_json(&metrics::build_report(&repo_root()).unwrap())
    );

    // Missing required input.
    let coverage = tmp.path.join(metrics::COVERAGE_REL);
    let backup = tmp.path.join("coverage.csv.bak");
    fs::rename(&coverage, &backup).unwrap();
    let err = metrics::build_report(&tmp.path).unwrap_err();
    assert!(err.contains("missing-input"), "{err}");
    assert!(err.contains(metrics::COVERAGE_REL), "{err}");
    fs::rename(&backup, &coverage).unwrap();

    // Inconsistent coverage summary is refused rather than silently blended.
    let summary = tmp.path.join(metrics::COVERAGE_SUMMARY_REL);
    let original = fs::read_to_string(&summary).unwrap();
    let mutated = original.replace("\"official_accepted\": 292", "\"official_accepted\": 293");
    assert_ne!(original, mutated);
    fs::write(&summary, mutated).unwrap();
    let err = metrics::build_report(&tmp.path).unwrap_err();
    assert!(
        err.contains("disagree") && err.contains("coverage.csv"),
        "{err}"
    );
    fs::write(&summary, original).unwrap();

    // Inconsistent strict self-containment count.
    let clean = tmp.path.join(metrics::CLEAN_PROVENANCE_REL);
    let original = fs::read_to_string(&clean).unwrap();
    let mutated = original.replace(
        "\"strict_self_contained_accepted\": 259",
        "\"strict_self_contained_accepted\": 258",
    );
    assert_ne!(original, mutated);
    fs::write(&clean, mutated).unwrap();
    let err = metrics::build_report(&tmp.path).unwrap_err();
    assert!(err.contains("strict_self_contained"), "{err}");
    fs::write(&clean, original).unwrap();

    // Missing construction record is refused.
    let record = tmp
        .path
        .join(metrics::CONSTRUCTION_RECORDS_REL)
        .join("x86.bignum_tomont_p256.BIGNUM_TOMONT_P256_CORRECT.construction.json");
    let record_backup = tmp.path.join("record.bak");
    fs::rename(&record, &record_backup).unwrap();
    let err = metrics::build_report(&tmp.path).unwrap_err();
    assert!(err.contains("construction-records"), "{err}");
    fs::rename(&record_backup, &record).unwrap();

    // Tampered observation verdict status is refused.
    let observation = first_observation_path(&tmp.path);
    let original = fs::read_to_string(&observation).unwrap();
    let mutated = original.replace("\"status\": \"checked\"", "\"status\": \"failed\"");
    assert_ne!(original, mutated);
    fs::write(&observation, mutated).unwrap();
    let err = metrics::build_report(&tmp.path).unwrap_err();
    assert!(err.contains("verdict.status"), "{err}");
    fs::write(&observation, original).unwrap();

    // Tampered emit log loses the required accumulate list and fails closed.
    let emit_log = tmp.path.join(metrics::EMIT_LOG_P256_REL);
    let original = fs::read_to_string(&emit_log).unwrap();
    let mutated = original.replace("accumulate=[", "accumulateX=[");
    assert_ne!(original, mutated);
    fs::write(&emit_log, mutated).unwrap();
    let err = metrics::build_report(&tmp.path).unwrap_err();
    assert!(err.contains("no wrote line"), "{err}");
    fs::write(&emit_log, original).unwrap();

    // Restored fixture still matches the committed report.
    let report = metrics::build_report(&tmp.path).unwrap();
    assert_eq!(
        metrics::render_json(&report),
        metrics::render_json(&metrics::build_report(&repo_root()).unwrap())
    );
}

#[test]
fn write_and_check_parity_and_tampered_report_refusal() {
    let tmp = TempDir::new("writecheck");
    build_fixture_root(&tmp.path);
    let root_arg = tmp.path.to_string_lossy().into_owned();

    let (code, stdout, stderr) = run_bin(
        &["--root".into(), root_arg.clone(), "--write".into()],
        &tmp.path,
    );
    assert_eq!(code, 0, "stderr: {stderr}");
    assert!(
        stdout.contains("semantic_coverage_metrics: wrote"),
        "{stdout}"
    );

    let json_path = tmp.path.join(metrics::DEFAULT_JSON_REL);
    let md_path = tmp.path.join(metrics::DEFAULT_MD_REL);
    let report = metrics::build_report(&tmp.path).unwrap();
    assert_eq!(
        fs::read_to_string(&json_path).unwrap(),
        metrics::render_json(&report)
    );
    assert_eq!(
        fs::read_to_string(&md_path).unwrap(),
        metrics::render_markdown(&report)
    );

    let (code, stdout, stderr) = run_bin(
        &["--root".into(), root_arg.clone(), "--check".into()],
        &tmp.path,
    );
    assert_eq!(code, 0, "stderr: {stderr}");
    assert!(stdout.contains("semantic_coverage_metrics: OK"), "{stdout}");

    // Negative control: tampered committed report is detected, not accepted.
    let mut tampered = fs::read_to_string(&json_path).unwrap();
    tampered.push_str("tampered\n");
    fs::write(&json_path, tampered).unwrap();
    let (code, stdout, stderr) = run_bin(
        &["--root".into(), root_arg.clone(), "--check".into()],
        &tmp.path,
    );
    assert_ne!(code, 0, "stderr: {stderr}");
    assert!(stdout.contains("check=FAILED"), "{stdout}");
    assert!(stdout.contains(metrics::DEFAULT_JSON_REL), "{stdout}");

    // Mutually exclusive flags are refused with exit code 2.
    let (code, _, stderr) = run_bin(
        &[
            "--root".into(),
            root_arg,
            "--write".into(),
            "--check".into(),
        ],
        &tmp.path,
    );
    assert_eq!(code, 2, "stderr: {stderr}");
    assert!(stderr.contains("mutually exclusive"), "{stderr}");

    // `--json` emits valid deterministic JSON without writing.
    let (code, stdout, stderr) = run_bin(
        &[
            "--root".into(),
            tmp.path.to_string_lossy().into_owned(),
            "--json".into(),
        ],
        &tmp.path,
    );
    assert_eq!(code, 0, "stderr: {stderr}");
    let parsed: PValue =
        tekmerion::tools::measurement_util::read_json_str_py(&stdout).expect("parse --json output");
    assert_eq!(parsed.get_str("schema"), Some(metrics::SCHEMA));
    assert_eq!(parsed.get_str("task"), Some(metrics::TASK));
}

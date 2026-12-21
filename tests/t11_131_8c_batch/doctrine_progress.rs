//! Ported `tests/test_doctrine_progress.py` (T11.131.8c).
//!
//! Exercises the native `doctrine_progress` CLI and `doctrine_progress`
//! validation module against the real repository and bounded temporary
//! fixtures. No Python runtime, HOL Light or kernel is used.

use std::fs;
use std::path::Path;

use tekmerion::tools::doctrine_progress as dp;
use tekmerion::tools::measurement_util::{self, PValue};

use crate::support::*;

const DECISION_0029_REL: &str = "research/decisions/0029-runtime-stage-cgroup-gate.md";
const T7_RECEIPTS_REL: &str = "research/receipts/t11_126_7-measurements/stats_receipts.json";
const COVERAGE_REL: &str = "research/axis-a/coverage-summary.json";
const PROOF_LOG_REL: &str = "research/axis-a/proof-consultations.jsonl";

fn run_cli(root: &Path, extra: &[&str]) -> Run {
    let mut args = vec!["--root".to_string(), root.to_string_lossy().into_owned()];
    args.extend(extra.iter().map(|arg| arg.to_string()));
    run_bin("doctrine_progress", &args)
}

fn make_fixture(tmp: &Path) {
    let repo = repo_root();
    for rel in dp::SOURCE_PATHS {
        copy_file(&repo.join(rel), &tmp.join(rel));
    }
    let committed = measurement_util::read_json_py(&repo.join(dp::JSON_REL))
        .expect("committed doctrine-progress.json");
    for key in ["invariants", "multipliers"] {
        if let Some(items) = committed.get(key).and_then(PValue::as_arr) {
            for item in items {
                for field in ["mechanisms", "evidence"] {
                    if let Some(paths) = item.get(field).and_then(PValue::as_arr) {
                        for rel in paths {
                            let rel = rel.as_str().expect("path string");
                            if !tmp.join(rel).exists() {
                                write_text(tmp, rel, "fixture placeholder\n");
                            }
                        }
                    }
                }
            }
        }
    }
}

fn fixture_hashes(root: &Path) -> Vec<(String, String)> {
    dp::SOURCE_PATHS
        .iter()
        .map(|rel| ((*rel).to_string(), sha256_file(&root.join(rel))))
        .collect()
}

fn find_by_id<'a>(items: &'a [PValue], id: &str) -> &'a PValue {
    items
        .iter()
        .find(|item| item.get_str("id") == Some(id))
        .unwrap_or_else(|| panic!("missing item id {id}"))
}

fn assert_close(actual: f64, expected: f64, tolerance: f64) {
    assert!(
        (actual - expected).abs() < tolerance,
        "expected {expected}, got {actual}"
    );
}

#[test]
fn test_real_repo_check_is_green_and_compact() {
    let repo = repo_root();
    let run = run_cli(&repo, &["--check"]);
    assert_eq!(run.code, 0, "{}", run.combined());
    assert!(
        run.stdout.contains("doctrine_progress: OK"),
        "{}",
        run.stdout
    );
    assert!(run.stdout.contains("accepted=279/898"), "{}", run.stdout);
    assert!(run.stdout.contains("unsupported=619"), "{}", run.stdout);
    assert!(
        run.stdout.contains("ladder_any_met=False"),
        "{}",
        run.stdout
    );
    let json_path = repo.join(dp::JSON_REL);
    let md_path = repo.join(dp::MD_REL);
    assert!(json_path.is_file());
    assert!(md_path.is_file());
    assert!(fs::metadata(&json_path).unwrap().len() < 8 * 1024 * 1024);
    assert!(fs::metadata(&md_path).unwrap().len() < 8 * 1024 * 1024);
    let doc = measurement_util::read_json_py(&json_path).unwrap();
    dp::validate_document(&doc, &repo).expect("committed document validates");
    assert_eq!(pv_arr(&doc, &["invariants"]).len(), 7);
    assert_eq!(pv_arr(&doc, &["multipliers"]).len(), 9);
}

#[test]
fn test_fixture_write_values_and_read_only_inputs() {
    let tmp = TempDir::new("doctrine-write");
    make_fixture(tmp.path());
    let before = fixture_hashes(tmp.path());
    let run = run_cli(tmp.path(), &[]);
    assert_eq!(run.code, 0, "{}", run.combined());
    assert!(
        run.stdout.contains("doctrine_progress: wrote"),
        "{}",
        run.stdout
    );
    assert_eq!(before, fixture_hashes(tmp.path()));
    let mut generated: Vec<String> = fs::read_dir(tmp.path().join("research"))
        .unwrap()
        .filter_map(|entry| entry.ok())
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .filter(|name| name.starts_with("doctrine-progress."))
        .collect();
    generated.sort();
    assert_eq!(
        generated,
        vec!["doctrine-progress.json", "doctrine-progress.md"]
    );
    let doc = measurement_util::read_json_py(&tmp.path().join(dp::JSON_REL)).unwrap();
    dp::validate_document(&doc, tmp.path()).expect("fixture document validates");

    let cov = pv_path(&doc, &["coverage"]);
    assert_eq!(pv_i64(cov, &["total"]), 898);
    assert_eq!(pv_i64(cov, &["official_accepted"]), 279);
    assert_eq!(pv_i64(cov, &["unsupported"]), 619);
    assert_close(
        measurement_util::py_round(pv_f64(cov, &["accepted_fraction_percent"]), 2),
        31.07,
        1e-9,
    );
    assert_eq!(
        pv_i64(cov, &["strict_admission", "self_contained_accepted"]),
        246
    );
    assert_eq!(
        pv_i64(cov, &["strict_admission", "pending_repair_unbound"]),
        33
    );
    assert_eq!(pv_i64(cov, &["clean_provenance", "count"]), 1);
    assert_eq!(pv_i64(cov, &["proof_consultation_log_lines"]), 0);

    let mem = pv_path(&doc, &["memory_ladder"]);
    assert_eq!(pv_i64(mem, &["anchor", "peak_cgroup_bytes"]), 404275200);
    assert!(pv_bool(mem, &["anchor", "sha256_verified"]));
    assert_eq!(
        pv_i64(mem, &["best_completed_whole_capture_bytes"]),
        333594624
    );
    assert!(!pv_bool(mem, &["any_rung_met"]));
    let ladder = pv_arr(mem, &["ladder"]);
    let multiples: Vec<i64> = ladder
        .iter()
        .map(|rung| rung.get_i64("multiple").unwrap())
        .collect();
    assert_eq!(multiples, vec![5, 10, 25, 50, 100]);
    assert!(ladder
        .iter()
        .all(|rung| rung.get_bool("met") == Some(false)));
    assert!(!pv_bool(mem, &["gate_verified_pinned_reduction"]));

    let fc = pv_path(&doc, &["failed_construction"]);
    assert!(pv_bool(fc, &["gate_passed"]));
    assert_eq!(
        pv_f64(fc, &["scaling", "slope_bytes_per_failure", "slope"]),
        0.0
    );
    assert_eq!(pv_i64(fc, &["restore", "verified"]), 100);
    assert_eq!(pv_i64(fc, &["restore", "total"]), 100);
    assert_eq!(pv_i64(fc, &["restore", "max_abs_delta_bytes"]), 352);

    let tx = pv_path(&doc, &["transactions"]);
    assert_eq!(pv_f64(tx, &["failure_rollback", "live_byte_slope"]), 0.0);
    assert_eq!(pv_f64(tx, &["failure_rollback", "live_node_slope"]), 0.0);
    assert_eq!(pv_i64(tx, &["restore", "verified"]), 100);
    assert!(pv_bool(
        tx,
        &["snapshot_isolation", "snapshot_survived_rollback"]
    ));
    assert!(pv_bool(tx, &["commit_rejection", "committed_unchanged"]));
    assert_eq!(
        pv_i64(tx, &["real_report_ingest", "failure_events_represented"]),
        22321
    );
    assert_eq!(
        pv_i64(
            tx,
            &["real_report_ingest", "max_abandoned_live_delta_bytes"]
        ),
        336
    );

    let ce = pv_path(&doc, &["compact_evidence"]);
    assert_close(pv_f64(ce, &["receipts", "overall_ratio"]), 21.0078157, 1e-5);
    assert_close(pv_f64(ce, &["huge", "overall_ratio"]), 45.9429787, 1e-5);
    assert!(pv_bool(ce, &["receipts", "within_commit_limit"]));
    assert!(pv_bool(ce, &["huge", "within_commit_limit"]));

    let gates = pv_path(&doc, &["gates_and_decisions", "gates"]);
    assert_eq!(
        pv_str(
            gates,
            &["gate_old_fix_vs_current_witness_fix_overall", "overall"]
        ),
        "fail"
    );
    assert_eq!(
        pv_str(
            gates,
            &[
                "gate_old_fix_vs_current_witness_fix_runtime_stage",
                "overall"
            ]
        ),
        "pass"
    );
    assert_close(
        pv_f64(
            gates,
            &[
                "gate_old_fix_vs_current_witness_fix_runtime_stage",
                "metrics",
                "runtime_stage_cgroup_peak_bytes",
                "ratio",
            ],
        ),
        1.017844,
        1e-9,
    );
    assert_eq!(
        pv_str(gates, &["gate_pinned_vs_current_witness_fix", "overall"]),
        "not_comparable"
    );
    assert!(pv_bool(
        &doc,
        &["gates_and_decisions", "pinned_baseline", "sha256_verified"]
    ));
    let decision = pv_arr(&doc, &["gates_and_decisions", "decisions"])
        .iter()
        .find(|item| item.get_str("path") == Some(DECISION_0029_REL))
        .expect("decision 0029 entry");
    assert!(decision
        .get_str("status")
        .unwrap_or("")
        .contains("Accepted"));

    let blockers = pv_arr(&doc, &["open_blockers"]);
    let branch = find_by_id(blockers, "fwd_mont_branch_19_residual_binary_atoms");
    assert_eq!(branch.get_i64("bridge_entry"), Some(19));
    assert_eq!(branch.get_i64("bridge_done"), Some(18));
    assert_eq!(branch.get_i64("residual_binary_atoms"), Some(12));
    assert_eq!(branch.get_i64("split_limit"), Some(4));
    assert_eq!(branch.get_bool("checked"), Some(false));
    let sub = find_by_id(blockers, "sub_gigabyte_completed_proof_target");
    assert_eq!(sub.get_bool("met"), Some(false));
    assert!(
        sub.get_i64("observed_peak_cgroup_bytes").unwrap()
            > sub.get_i64("threshold_bytes").unwrap()
    );

    let invariants = pv_arr(&doc, &["invariants"]);
    let inv_ids: Vec<&str> = invariants
        .iter()
        .map(|item| item.get_str("id").unwrap())
        .collect();
    assert_eq!(inv_ids, vec!["I1", "I2", "I3", "I4", "I5", "I6", "I7"]);
    let multipliers = pv_arr(&doc, &["multipliers"]);
    let mult_ids: Vec<&str> = multipliers
        .iter()
        .map(|item| item.get_str("id").unwrap())
        .collect();
    assert_eq!(
        mult_ids,
        vec!["M1", "M2", "M3", "M4", "M5", "M6", "M7", "M8", "M9"]
    );
    let mult_names: Vec<&str> = multipliers
        .iter()
        .map(|item| item.get_str("name").unwrap())
        .collect();
    assert_eq!(
        mult_names,
        vec![
            "snapshots",
            "canonicalisation",
            "generalisation",
            "hash-consing",
            "liveness",
            "incremental computation",
            "DSFB",
            "dependency-directed invalidation",
            "memory-aware planning",
        ]
    );
    for item in invariants.iter().chain(multipliers.iter()) {
        let status = item.get_str("status").unwrap_or("");
        assert!(
            matches!(status, "implemented" | "prototype" | "open"),
            "unexpected status {status}"
        );
    }
}

#[test]
fn test_check_detects_stale_missing_and_invalid_reports() {
    let tmp = TempDir::new("doctrine-drift");
    make_fixture(tmp.path());
    assert_eq!(run_cli(tmp.path(), &[]).code, 0);
    assert_eq!(run_cli(tmp.path(), &["--check"]).code, 0);

    let stats_path = tmp.path().join(T7_RECEIPTS_REL);
    let stats_text = fs::read_to_string(&stats_path).unwrap();
    let mut stats = measurement_util::read_json_str_py(&stats_text).unwrap();
    let old = stats.get_f64("overall_ratio").unwrap();
    stats.set("overall_ratio", PValue::float(old + 1.0));
    fs::write(
        &stats_path,
        format!("{}\n", stats.dumps_pretty(2, true, false)),
    )
    .unwrap();
    let drift = run_cli(tmp.path(), &["--check"]);
    assert_eq!(drift.code, 1, "{}", drift.combined());
    assert!(
        drift.stderr.contains("DRIFT: stale report"),
        "{}",
        drift.stderr
    );

    assert_eq!(run_cli(tmp.path(), &[]).code, 0);
    fs::remove_file(tmp.path().join(dp::MD_REL)).unwrap();
    let missing = run_cli(tmp.path(), &["--check"]);
    assert_eq!(missing.code, 1, "{}", missing.combined());
    assert!(
        missing.stderr.contains("missing report"),
        "{}",
        missing.stderr
    );

    assert_eq!(run_cli(tmp.path(), &[]).code, 0);
    let json_path = tmp.path().join(dp::JSON_REL);
    let doc_text = fs::read_to_string(&json_path).unwrap();
    let mut doc = measurement_util::read_json_str_py(&doc_text).unwrap();
    if let Some(PValue::Arr(items)) = doc.get_mut("invariants") {
        items.truncate(6);
    }
    fs::write(
        &json_path,
        format!("{}\n", doc.dumps_pretty(2, true, false)),
    )
    .unwrap();
    let invalid = run_cli(tmp.path(), &["--check"]);
    assert_eq!(invalid.code, 1, "{}", invalid.combined());
    assert!(
        invalid.stderr.contains("invalid report"),
        "{}",
        invalid.stderr
    );
}

#[test]
fn test_missing_input_and_nonzero_proof_log_fail_closed() {
    let tmp = TempDir::new("doctrine-missing");
    make_fixture(tmp.path());
    fs::remove_file(tmp.path().join(COVERAGE_REL)).unwrap();
    let missing = run_cli(tmp.path(), &[]);
    assert_eq!(missing.code, 2, "{}", missing.combined());
    assert!(missing.stderr.contains("REFUSED"), "{}", missing.stderr);
    assert!(!tmp.path().join(dp::JSON_REL).exists());

    let tmp2 = TempDir::new("doctrine-log");
    make_fixture(tmp2.path());
    write_text(tmp2.path(), PROOF_LOG_REL, "consulted\n");
    let log = run_cli(tmp2.path(), &[]);
    assert_eq!(log.code, 2, "{}", log.combined());
    assert!(
        log.stderr.contains("zero-proof-consultation"),
        "{}",
        log.stderr
    );
    assert!(!tmp2.path().join(dp::JSON_REL).exists());
}

#[test]
fn test_validate_rejects_missing_fields_and_tampered_ladder() {
    let tmp = TempDir::new("doctrine-validate");
    make_fixture(tmp.path());
    assert_eq!(run_cli(tmp.path(), &[]).code, 0);
    let doc = measurement_util::read_json_py(&tmp.path().join(dp::JSON_REL)).unwrap();
    dp::validate_document(&doc, tmp.path()).expect("fixture document valid");

    let mut broken = doc.clone();
    if let PValue::Obj(members) = &mut broken {
        members.retain(|(key, _)| key != "strict_admissions");
    }
    assert!(dp::validate_document(&broken, tmp.path()).is_err());

    let mut bad_ladder = doc.clone();
    if let Some(PValue::Arr(ladder)) = bad_ladder
        .get_mut("memory_ladder")
        .and_then(|mem| mem.get_mut("ladder"))
    {
        ladder[0].set("met", PValue::Bool(true));
    }
    assert!(dp::validate_document(&bad_ladder, tmp.path()).is_err());

    let mut bad_mult = doc.clone();
    if let Some(PValue::Arr(items)) = bad_mult.get_mut("multipliers") {
        items.truncate(8);
    }
    assert!(dp::validate_document(&bad_mult, tmp.path()).is_err());
}

//! Ported `tests/test_self_containment_status.py` (T11.131.8c).
//!
//! Exercises the native strict self-containment status gate and CLI over the
//! committed coverage/scanner inputs and bounded temporary fixtures. The
//! retired prototype's live prototype-answer read is replaced by bounded
//! synthetic answer/query files so no real answer text is opened.

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use tekmerion::tools::evidence_metrics;
use tekmerion::tools::evidence_util::EvidenceContext;
use tekmerion::tools::json::{self, Json};
use tekmerion::tools::measurement_util::PValue;
use tekmerion::tools::self_containment_status as scs;

use crate::support::*;

const TASK_SELF: &str = "arm.bignum_add.BIGNUM_ADD_CORRECT";
const TASK_PENDING: &str = "arm.bignum_montmul_p384_alt.BIGNUM_MONTMUL_P384_ALT_CORRECT";

fn make_fixture(tmp: &Path) {
    let repo = repo_root();
    for rel in [
        scs::COVERAGE_REL,
        scs::SCANNER_REPORT_REL,
        scs::ALLOWLIST_REL,
    ] {
        copy_file(&repo.join(rel), &tmp.join(rel));
    }
}

fn run_tool(root: &Path, extra: &[&str]) -> Run {
    let mut args = vec!["--root".to_string(), root.to_string_lossy().into_owned()];
    args.extend(extra.iter().map(|arg| arg.to_string()));
    run_bin("self_containment_status", &args)
}

fn report() -> PValue {
    scs::derive_status(&repo_root()).expect("strict status derives")
}

fn row_by_task<'a>(report: &'a PValue, task: &str) -> &'a PValue {
    pv_arr(report, &["rows"])
        .iter()
        .find(|row| row.get_str("task") == Some(task))
        .unwrap_or_else(|| panic!("missing row {task}"))
}

fn write_forged(tmp: &Path, report: &Json) {
    let path = tmp.join(scs::STATUS_REPORT_REL);
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).unwrap();
    }
    fs::write(&path, json::encode(report)).unwrap();
}

fn forge_pending<F: FnOnce(&mut BTreeMap<String, Json>)>(base: &Json, mutate: F) -> Json {
    let mut forged = base.clone();
    let rows = forged
        .get_mut("rows")
        .and_then(Json::as_array_mut)
        .expect("rows array");
    let row = rows
        .iter_mut()
        .find(|row| row.get_str("task") == Some(TASK_PENDING))
        .expect("pending row")
        .as_obj_mut()
        .expect("row object");
    mutate(row);
    forged
}

#[test]
fn test_exact_counts_and_strict_headline() {
    let report = report();
    let summary = pv_path(&report, &["summary"]);
    assert_eq!(pv_i64(summary, &["official_accepted_rows"]), 288);
    assert_eq!(pv_i64(summary, &["self_contained_accepted"]), 255);
    assert_eq!(pv_i64(summary, &["pending_repair_unbound"]), 33);
    assert_eq!(pv_i64(summary, &["strict_admission_eligible_rows"]), 255);
    assert_eq!(pv_i64(summary, &["strict_admission_ineligible_rows"]), 33);
    assert_eq!(pv_i64(summary, &["distinct_unbound_identifiers"]), 12);
    assert_eq!(pv_i64(summary, &["unbound_identifier_occurrences"]), 37);
    assert_eq!(
        pv_str(summary, &["strict_headline"]),
        "255 self-contained accepted + 33 pending repair"
    );
    assert_eq!(
        pv_str(summary, &["official_coverage", "headline"]),
        "288/898"
    );
    assert!(pv_bool(&report, &["separate_from_official_coverage"]));
    assert!(!pv_bool(&report, &["coverage_mutated"]));
    assert_eq!(pv_arr(&report, &["rows"]).len(), 288);
    assert_eq!(
        row_by_task(&report, TASK_SELF).get_bool("strict_admission_eligible"),
        Some(true)
    );
    let pending = row_by_task(&report, TASK_PENDING);
    assert_eq!(pending.get_bool("strict_admission_eligible"), Some(false));
    let unbound: Vec<&str> = pv_arr(pending, &["unbound_identifiers"])
        .iter()
        .filter_map(PValue::as_str)
        .collect();
    assert!(unbound.contains(&"mmlemma"), "{unbound:?}");
}

#[test]
fn test_per_row_strict_eligibility() {
    let report = report();
    let rows = pv_arr(&report, &["rows"]);
    let eligible: Vec<&PValue> = rows
        .iter()
        .filter(|row| row.get_bool("strict_admission_eligible") == Some(true))
        .collect();
    let pending: Vec<&PValue> = rows
        .iter()
        .filter(|row| row.get_bool("strict_admission_eligible") != Some(true))
        .collect();
    assert_eq!(eligible.len(), 255);
    assert_eq!(pending.len(), 33);
    for row in &eligible {
        assert_eq!(
            row.get_str("classification"),
            Some(scs::CLASS_SELF_CONTAINED)
        );
        assert_eq!(row.get_str("status"), Some("self_contained"));
        assert_eq!(row.get_bool("pending_repair"), Some(false));
        assert_eq!(row.get_arr("unbound_identifiers").unwrap().len(), 0);
        assert_eq!(row.get_i64("unbound_count"), Some(0));
    }
    for row in &pending {
        assert_eq!(
            row.get_str("classification"),
            Some(scs::CLASS_PENDING_REPAIR)
        );
        assert_eq!(row.get_str("status"), Some("unbound"));
        assert_eq!(row.get_bool("pending_repair"), Some(true));
        let unbound = row.get_arr("unbound_identifiers").unwrap();
        assert!(!unbound.is_empty());
        assert_eq!(row.get_i64("unbound_count"), Some(unbound.len() as i64));
        assert_eq!(row.get_bool("strict_admission_eligible"), Some(false));
    }
    assert!(rows.iter().all(|row| {
        row.get_bool("strict_admission_eligible") != Some(true)
            || row.get_str("status") == Some("self_contained")
    }));
}

#[test]
fn test_gate_accepts_self_contained_and_refuses_pending_adversarial() {
    let repo = repo_root();
    assert_eq!(scs::strict_gate_problem(TASK_SELF, &repo), "");
    assert!(scs::strict_gate_problem(TASK_PENDING, &repo)
        .starts_with("self_containment:strict-status-refused:"));
    assert_eq!(scs::strict_gate_problem("arm.new.NEW_CORRECT", &repo), "");

    let base = parse_json_file(&repo.join(scs::STATUS_REPORT_REL));
    let tmp = TempDir::new("scs-forged");

    let forged_eligible = forge_pending(&base, |row| {
        row.insert("strict_admission_eligible".to_string(), Json::Bool(true));
    });
    write_forged(tmp.path(), &forged_eligible);
    assert!(scs::strict_gate_problem(TASK_PENDING, tmp.path())
        .starts_with("self_containment:strict-status-refused:"));

    let forged_classification = forge_pending(&base, |row| {
        row.insert(
            "classification".to_string(),
            Json::Str(scs::CLASS_SELF_CONTAINED.to_string()),
        );
    });
    write_forged(tmp.path(), &forged_classification);
    assert!(scs::strict_gate_problem(TASK_PENDING, tmp.path())
        .starts_with("self_containment:strict-status-refused:"));

    let forged_status = forge_pending(&base, |row| {
        row.insert(
            "status".to_string(),
            Json::Str("self_contained".to_string()),
        );
        row.insert("unbound_identifiers".to_string(), Json::Arr(Vec::new()));
        row.insert("unbound_count".to_string(), Json::Int(0));
    });
    write_forged(tmp.path(), &forged_status);
    assert!(scs::strict_gate_problem(TASK_PENDING, tmp.path())
        .starts_with("self_containment:strict-status-refused:"));

    let forged_pending_flag = forge_pending(&base, |row| {
        row.insert("pending_repair".to_string(), Json::Bool(false));
        row.insert("strict_admission_eligible".to_string(), Json::Bool(true));
    });
    write_forged(tmp.path(), &forged_pending_flag);
    assert!(scs::strict_gate_problem(TASK_PENDING, tmp.path())
        .starts_with("self_containment:strict-status-refused:"));
}

#[test]
fn test_mismatch_and_missing_inputs_fail_closed() {
    let tmp = TempDir::new("scs-mismatch");
    make_fixture(tmp.path());
    let scanner_path = tmp.path().join(scs::SCANNER_REPORT_REL);
    let original_text = fs::read_to_string(&scanner_path).unwrap();
    let original = parse_json_text(&original_text);

    let mut broken = original.clone();
    broken
        .get_mut("rows")
        .and_then(Json::as_array_mut)
        .unwrap()
        .remove(0);
    fs::write(&scanner_path, json::encode(&broken)).unwrap();
    assert!(scs::derive_status(tmp.path()).is_err());
    fs::write(&scanner_path, &original_text).unwrap();

    let mut broken = original.clone();
    broken.get_mut("rows").and_then(Json::as_array_mut).unwrap()[0]
        .as_obj_mut()
        .unwrap()
        .insert("status".to_string(), Json::Str("mystery".to_string()));
    fs::write(&scanner_path, json::encode(&broken)).unwrap();
    assert!(scs::derive_status(tmp.path()).is_err());
    fs::write(&scanner_path, &original_text).unwrap();

    let mut broken = original.clone();
    let rows = broken.get_mut("rows").and_then(Json::as_array_mut).unwrap();
    let row = rows
        .iter_mut()
        .find(|row| row.get_str("status") == Some("self_contained"))
        .unwrap()
        .as_obj_mut()
        .unwrap();
    row.insert("status".to_string(), Json::Str("unbound".to_string()));
    row.insert("unbound_count".to_string(), Json::Int(1));
    row.insert(
        "unbound_identifiers".to_string(),
        Json::Arr(vec![Json::object([
            ("name", Json::Str("mmlemma".to_string())),
            ("class", Json::Str("unbound-proof-local".to_string())),
            ("occurrences", Json::Int(1)),
            ("first_line", Json::Int(1)),
        ])]),
    );
    let summary = broken
        .get_mut("summary")
        .and_then(Json::as_obj_mut)
        .unwrap();
    let self_rows = summary
        .get("self_contained_rows")
        .and_then(Json::as_i64)
        .unwrap();
    summary.insert("self_contained_rows".to_string(), Json::Int(self_rows - 1));
    let unbound_rows = summary.get("unbound_rows").and_then(Json::as_i64).unwrap();
    summary.insert("unbound_rows".to_string(), Json::Int(unbound_rows + 1));
    fs::write(&scanner_path, json::encode(&broken)).unwrap();
    assert!(scs::derive_status(tmp.path()).is_err());
    fs::write(&scanner_path, &original_text).unwrap();

    let coverage_path = tmp.path().join(scs::COVERAGE_REL);
    let coverage_text = fs::read_to_string(&coverage_path).unwrap();
    let mutated = coverage_text.replacen("\"official_accepted\"", "\"unsupported\"", 1);
    assert_ne!(mutated, coverage_text);
    fs::write(&coverage_path, mutated).unwrap();
    assert!(scs::derive_status(tmp.path()).is_err());

    let tmp_missing = TempDir::new("scs-missing-scanner");
    make_fixture(tmp_missing.path());
    fs::remove_file(tmp_missing.path().join(scs::SCANNER_REPORT_REL)).unwrap();
    assert!(scs::derive_status(tmp_missing.path()).is_err());
    let check = run_tool(tmp_missing.path(), &["--check"]);
    assert_eq!(check.code, 2, "{}", check.combined());
    assert!(check.stderr.contains("REFUSED"), "{}", check.stderr);

    let tmp_allow = TempDir::new("scs-allowlist");
    make_fixture(tmp_allow.path());
    let allow_path = tmp_allow.path().join(scs::ALLOWLIST_REL);
    let allow_text = fs::read_to_string(&allow_path).unwrap();
    fs::write(&allow_path, format!("{allow_text} ")).unwrap();
    assert!(scs::derive_status(tmp_allow.path()).is_err());
}

#[test]
fn test_write_check_deterministic_and_detects_drift() {
    let tmp = TempDir::new("scs-write");
    make_fixture(tmp.path());
    let first = run_tool(tmp.path(), &["--write"]);
    assert_eq!(first.code, 0, "{}", first.combined());
    assert!(
        first
            .stdout
            .contains("255 self-contained accepted + 33 pending repair"),
        "{}",
        first.stdout
    );
    let json_path = tmp.path().join(scs::STATUS_REPORT_REL);
    let md_path = tmp.path().join(scs::STATUS_MD_REL);
    assert!(json_path.is_file());
    assert!(md_path.is_file());
    let first_json = fs::read(&json_path).unwrap();
    let first_md = fs::read(&md_path).unwrap();
    let second = run_tool(tmp.path(), &["--write"]);
    assert_eq!(second.code, 0, "{}", second.combined());
    assert_eq!(fs::read(&json_path).unwrap(), first_json);
    assert_eq!(fs::read(&md_path).unwrap(), first_md);
    let check = run_tool(tmp.path(), &["--check"]);
    assert_eq!(check.code, 0, "{}", check.combined());
    assert!(
        check.stdout.contains("self_containment_status: OK"),
        "{}",
        check.stdout
    );
    assert!(
        check
            .stdout
            .contains("255 self-contained accepted + 33 pending repair"),
        "{}",
        check.stdout
    );
    let md_text = fs::read_to_string(&md_path).unwrap();
    fs::write(&md_path, format!("{md_text}drift\n")).unwrap();
    let drift = run_tool(tmp.path(), &["--check"]);
    assert_eq!(drift.code, 1, "{}", drift.combined());
    assert!(drift.stderr.contains("DRIFT"), "{}", drift.stderr);
}

#[test]
fn test_evidence_dimensions_hook_refuses_pending_existing_row() {
    let repo = repo_root();
    assert!(scs::strict_gate_problem(TASK_PENDING, &repo)
        .starts_with("self_containment:strict-status-refused:"));
    assert_eq!(scs::strict_gate_problem(TASK_SELF, &repo), "");
    assert_eq!(scs::strict_gate_problem("arm.new.NEW_CORRECT", &repo), "");

    let tmp = TempDir::new("scs-hook");
    assert!(
        scs::strict_gate_problem(TASK_PENDING, tmp.path()).contains("status-report-unavailable")
    );
    let safe_answer = write_text(tmp.path(), "answer.fed", "(fun g -> g)\n");
    let safe_query = write_text(tmp.path(), "statement.txt", "`!x. x = x`\n");
    let ctx = EvidenceContext::new(repo.clone());
    let problems = evidence_metrics::self_containment_problems(
        &ctx,
        Some(TASK_PENDING),
        Some(&Json::Str(safe_answer.to_string_lossy().into_owned())),
        Some(&Json::Str(safe_query.to_string_lossy().into_owned())),
    );
    assert!(
        problems
            .iter()
            .any(|problem| problem.starts_with("self_containment:strict-status-refused:")),
        "{problems:?}"
    );

    // The retired prototype read the committed pending answer/query. Here the
    // same refusal classes are exercised with bounded synthetic unbound input
    // so no real answer text is opened.
    let unbound_answer = write_text(tmp.path(), "unbound.fed", "(fun g -> MATCH_MP mmlemma g)\n");
    let unbound_problems = evidence_metrics::self_containment_problems(
        &ctx,
        Some(TASK_PENDING),
        Some(&Json::Str(unbound_answer.to_string_lossy().into_owned())),
        Some(&Json::Str(safe_query.to_string_lossy().into_owned())),
    );
    assert!(
        unbound_problems
            .iter()
            .any(|problem| problem.starts_with("self_containment:unbound:")),
        "{unbound_problems:?}"
    );
    assert!(
        unbound_problems
            .iter()
            .any(|problem| problem.starts_with("self_containment:strict-status-refused:")),
        "{unbound_problems:?}"
    );
}

#[test]
fn test_dashboard_claims_and_committed_reports() {
    let repo = repo_root();
    let dash = parse_j_file(&repo.join("research/dashboard.json"));
    let strict = j_path(&dash, &["strict_self_containment"]);
    assert_eq!(j_i64(strict, &["self_contained_accepted"]), 255);
    assert_eq!(j_i64(strict, &["pending_repair_unbound"]), 33);
    assert_eq!(
        j_str(strict, &["strict_headline"]),
        "255 self-contained accepted + 33 pending repair"
    );
    let headline = "255 self-contained accepted + 33 pending repair";
    let dashboard_md = fs::read_to_string(repo.join("research/DASHBOARD.md")).unwrap();
    assert!(dashboard_md.contains(headline));
    let claims = fs::read_to_string(repo.join("research/CLAIMS.md")).unwrap();
    assert!(claims.contains(headline));
    assert!(claims.contains("288 / 898"));
    let check = run_bin("research_dashboard", &["--check".to_string()]);
    assert_eq!(check.code, 0, "{}", check.combined());
    let status_check = run_tool(&repo, &["--check"]);
    assert_eq!(status_check.code, 0, "{}", status_check.combined());
}

#[test]
fn test_no_mutation_of_coverage_or_evidence_inputs() {
    let repo = repo_root();
    let protected = [
        "research/axis-a/coverage.csv",
        "research/axis-a/coverage-summary.json",
        "research/axis-a/evidence-dimensions.csv",
        "research/axis-a/evidence-record-completeness.json",
        "research/axis-a/answer-self-containment.json",
    ];
    let before: Vec<String> = protected
        .iter()
        .map(|rel| sha256_file(&repo.join(rel)))
        .collect();
    let _ = scs::derive_status(&repo).unwrap();
    let _ = scs::strict_gate_problem(TASK_PENDING, &repo);
    let check = run_tool(&repo, &["--check"]);
    assert_eq!(check.code, 0, "{}", check.combined());
    let after: Vec<String> = protected
        .iter()
        .map(|rel| sha256_file(&repo.join(rel)))
        .collect();
    assert_eq!(before, after);
}

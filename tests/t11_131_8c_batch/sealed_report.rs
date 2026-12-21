//! Ported `tests/test_sealed_report.py` (T11.131.8c).
//!
//! Exercises the native `sealed_report` CLI and population-3 preregistration
//! validation against the committed sealed inputs in bounded temporary
//! directories. No Python runtime, proof file or network access is used.

use std::fs;
use std::path::Path;

use tekmerion::tools::csv;
use tekmerion::tools::py_json::J;
use tekmerion::tools::sealed_report as sr;
use tekmerion::tools::sha256;

use crate::support::*;

const POPULATION_RESULTS: &[(&str, &str)] = &[
    ("pilot", "research/axis-a/sealed-results.csv"),
    (
        "population2",
        "research/axis-a/sealed-results-population2-sealedguard2.csv",
    ),
];

fn run_report(root: &Path, json_out: &Path, md_out: &Path) -> Run {
    run_bin(
        "sealed_report",
        &[
            "--root".to_string(),
            root.to_string_lossy().into_owned(),
            "--json-out".to_string(),
            json_out.to_string_lossy().into_owned(),
            "--md-out".to_string(),
            md_out.to_string_lossy().into_owned(),
        ],
    )
}

fn read_tasks(rel: &str) -> Vec<String> {
    let text = fs::read_to_string(repo_root().join(rel)).unwrap();
    csv::parse_dicts(&text)
        .unwrap()
        .into_iter()
        .map(|row| row.get("task").cloned().unwrap_or_default())
        .collect()
}

fn plan() -> J {
    sr::load_population3_plan(&repo_root()).expect("population3 plan load")
}

fn csv_field(value: &str) -> String {
    if value.contains(',') || value.contains('"') || value.contains('\n') || value.contains('\r') {
        format!("\"{}\"", value.replace('"', "\"\""))
    } else {
        value.to_string()
    }
}

#[test]
fn test_legacy_proved_is_an_alias_for_emitted() {
    assert_eq!(sr::canonical_outcome("proved"), "emitted");
    assert_eq!(sr::canonical_outcome("emitted"), "emitted");
    assert_eq!(sr::canonical_outcome("refused"), "refused");
    assert_eq!(sr::canonical_outcome("crashed"), "crashed");
}

#[test]
fn test_determinism() {
    let tmp = TempDir::new("sealed-det");
    let first_json = tmp.path().join("first.json");
    let first_md = tmp.path().join("first.md");
    let second_json = tmp.path().join("second.json");
    let second_md = tmp.path().join("second.md");
    let repo = repo_root();
    let r1 = run_report(&repo, &first_json, &first_md);
    let r2 = run_report(&repo, &second_json, &second_md);
    assert_eq!(r1.code, 0, "{}", r1.stderr);
    assert_eq!(r2.code, 0, "{}", r2.stderr);
    assert_eq!(
        fs::read(&first_json).unwrap(),
        fs::read(&second_json).unwrap()
    );
    assert_eq!(fs::read(&first_md).unwrap(), fs::read(&second_md).unwrap());
    let data = parse_j_file(&first_json);
    assert_eq!(j_arr(&data, &["data_errors"]).len(), 0);
}

#[test]
fn test_emitted_without_answer_is_a_data_error() {
    let tmp = TempDir::new("sealed-data-error");
    let root = tmp.path().join("repo");
    let repo = repo_root();
    for rel in sr::SOURCES {
        copy_file(&repo.join(rel), &root.join(rel));
    }
    let pilot_path = root.join("research/axis-a/sealed-results.csv");
    let text = fs::read_to_string(&pilot_path).unwrap();
    let mut rows = csv::parse(&text).unwrap();
    let header = rows.remove(0);
    let index_of = |name: &str| {
        header
            .iter()
            .position(|column| column == name)
            .unwrap_or_else(|| panic!("missing column {name}"))
    };
    let task_idx = index_of("task");
    let observed_idx = index_of("observed_outcome");
    let correct_idx = index_of("correct");
    let answer_idx = index_of("answer_sha256");
    let target = "arm.bignum_amontredc.BIGNUM_AMONTREDC_CORRECT";
    let mut found = false;
    for row in rows.iter_mut() {
        if row.get(task_idx).map(String::as_str) == Some(target) {
            row[observed_idx] = "emitted".to_string();
            row[correct_idx] = "true".to_string();
            row[answer_idx] = String::new();
            found = true;
            break;
        }
    }
    assert!(found, "target row not found");
    let mut out = String::new();
    out.push_str(
        &header
            .iter()
            .map(|f| csv_field(f))
            .collect::<Vec<_>>()
            .join(","),
    );
    out.push_str("\r\n");
    for row in &rows {
        out.push_str(
            &row.iter()
                .map(|f| csv_field(f))
                .collect::<Vec<_>>()
                .join(","),
        );
        out.push_str("\r\n");
    }
    fs::write(&pilot_path, out).unwrap();

    let out_json = root.join("report.json");
    let out_md = root.join("report.md");
    let result = run_report(&root, &out_json, &out_md);
    assert_ne!(result.code, 0, "{}", result.combined());
    assert!(result.stderr.contains("DATA_ERROR"), "{}", result.stderr);
    assert!(result.stderr.contains(target), "{}", result.stderr);
    assert!(
        result.stderr.contains("answer_sha256 is empty"),
        "{}",
        result.stderr
    );
    assert!(!out_json.exists(), "a refused report must not be written");
    assert!(!out_md.exists(), "a refused report must not be written");
}

fn sum_reason_counts(value: &J) -> i64 {
    value
        .as_arr()
        .unwrap_or(&[])
        .iter()
        .map(|item| item.get("count").and_then(J::as_i64).unwrap_or(0))
        .sum()
}

fn sum_stage_counts(value: &J) -> i64 {
    value
        .as_obj()
        .unwrap_or(&[])
        .iter()
        .map(|(_, count)| count.as_i64().unwrap_or(0))
        .sum()
}

#[test]
fn test_totals_reconcile_with_input_csvs() {
    let tmp = TempDir::new("sealed-totals");
    let out_json = tmp.path().join("report.json");
    let out_md = tmp.path().join("report.md");
    let repo = repo_root();
    let result = run_report(&repo, &out_json, &out_md);
    assert_eq!(result.code, 0, "{}", result.stderr);
    let data = parse_j_file(&out_json);

    for (name, rel) in POPULATION_RESULTS {
        let pop = j_path(&data, &["populations", name]);
        let text = fs::read_to_string(repo.join(rel)).unwrap();
        let rows = csv::parse_dicts(&text).unwrap();
        let targets = pop.get("targets").and_then(J::as_i64).unwrap();
        assert_eq!(targets, rows.len() as i64, "{name}");
        let emitted = pop.get("emitted").and_then(J::as_i64).unwrap();
        let refused = pop.get("refused").and_then(J::as_i64).unwrap();
        let crashed = pop.get("crashed").and_then(J::as_i64).unwrap();
        assert_eq!(emitted + refused + crashed, rows.len() as i64, "{name}");
        let expectation = pop.get("expectation_correct").and_then(J::as_i64).unwrap();
        let correct_rows = rows
            .iter()
            .filter(|row| row.get("correct").map(String::as_str) == Some("true"))
            .count() as i64;
        assert_eq!(expectation, correct_rows, "{name}");
        assert_eq!(
            sum_stage_counts(pop.get("refusal_classes_by_stage").unwrap()),
            refused,
            "{name}: stage classes must sum to refused"
        );
        assert_eq!(
            sum_reason_counts(pop.get("refusal_reasons").unwrap()),
            refused,
            "{name}: verbatim reasons must sum to refused"
        );
        assert_eq!(
            sum_reason_counts(pop.get("refusal_reason_classes").unwrap()),
            refused,
            "{name}: normalised reason classes must sum to refused"
        );
        assert_eq!(
            pop.get("answer_bearing_targets").and_then(J::as_i64),
            Some(0),
            "{name}"
        );
        assert_eq!(
            pop.get("answer_bytes_total").and_then(J::as_i64),
            Some(0),
            "{name}"
        );
    }

    let total = j_path(&data, &["total"]);
    let names: Vec<&str> = POPULATION_RESULTS.iter().map(|(name, _)| *name).collect();
    for key in [
        "targets",
        "emitted",
        "refused",
        "crashed",
        "expectation_correct",
        "single_attempt_success",
        "answer_bearing_targets",
        "answer_bytes_total",
    ] {
        let sum: i64 = names
            .iter()
            .map(|name| j_path(&data, &["populations", name, key]).as_i64().unwrap())
            .sum();
        assert_eq!(total.get(key).and_then(J::as_i64), Some(sum), "total {key}");
    }
    for stage in sr::REFUSAL_STAGES {
        let sum: i64 = names
            .iter()
            .map(|name| {
                j_path(
                    &data,
                    &["populations", name, "refusal_classes_by_stage", stage],
                )
                .as_i64()
                .unwrap()
            })
            .sum();
        assert_eq!(
            j_path(&data, &["total", "refusal_classes_by_stage", stage]).as_i64(),
            Some(sum),
            "total stage {stage}"
        );
    }
    let total_refused = total.get("refused").and_then(J::as_i64).unwrap();
    assert_eq!(
        sum_stage_counts(total.get("refusal_classes_by_stage").unwrap()),
        total_refused
    );
    assert_eq!(
        sum_reason_counts(total.get("refusal_reason_classes").unwrap()),
        total_refused
    );

    for source in j_arr(&data, &["sources"]) {
        let path = source.get_str("path").unwrap();
        let actual = sha256_file(&repo.join(path));
        assert_eq!(source.get_str("sha256").unwrap(), actual, "{path}");
    }
    let mut payload = String::new();
    for source in j_arr(&data, &["sources"]) {
        payload.push_str(&format!(
            "{}:{}\n",
            source.get_str("path").unwrap(),
            source.get_str("sha256").unwrap()
        ));
    }
    assert_eq!(
        j_str(&data, &["generated_from"]),
        sha256::hex(payload.as_bytes())
    );

    for name in names {
        for field in [
            "independent_synthesis",
            "strict_blind_population",
            "checked_theorem",
            "route_selection_independence",
        ] {
            assert_eq!(
                j_path(&data, &["populations", name, "independence", field]).as_bool(),
                Some(false),
                "{name}.{field}"
            );
        }
    }
}

#[test]
fn test_published_report_is_current() {
    let repo = repo_root();
    let report_json = repo.join(sr::DEFAULT_JSON);
    let report_md = repo.join(sr::DEFAULT_MD);
    assert!(report_json.is_file());
    assert!(report_md.is_file());
    let tmp = TempDir::new("sealed-current");
    let out_json = tmp.path().join("report.json");
    let out_md = tmp.path().join("report.md");
    let result = run_report(&repo, &out_json, &out_md);
    assert_eq!(result.code, 0, "{}", result.stderr);
    assert_eq!(
        fs::read(&report_json).unwrap(),
        fs::read(&out_json).unwrap()
    );
    assert_eq!(fs::read(&report_md).unwrap(), fs::read(&out_md).unwrap());
}

#[test]
fn test_population_status_is_present_and_deterministic() {
    let tmp = TempDir::new("sealed-status");
    let first_json = tmp.path().join("first.json");
    let first_md = tmp.path().join("first.md");
    let second_json = tmp.path().join("second.json");
    let second_md = tmp.path().join("second.md");
    let repo = repo_root();
    let r1 = run_report(&repo, &first_json, &first_md);
    let r2 = run_report(&repo, &second_json, &second_md);
    assert_eq!(r1.code, 0, "{}", r1.stderr);
    assert_eq!(r2.code, 0, "{}", r2.stderr);
    let first = parse_j_file(&first_json);
    let second = parse_j_file(&second_json);
    let status_first = first.get("population_status").expect("population_status");
    let status_second = second.get("population_status").expect("population_status");
    assert_eq!(
        status_first.dumps_canonical(true),
        status_second.dumps_canonical(true)
    );
    let expected_targets: usize = POPULATION_RESULTS
        .iter()
        .map(|(_, rel)| read_tasks(rel).len())
        .sum();
    let status = j_path(&first, &["population_status"]);
    assert_eq!(
        status.get("target_count").and_then(J::as_i64),
        Some(expected_targets as i64)
    );
    assert_eq!(
        status.get("population_count").and_then(J::as_i64),
        Some(POPULATION_RESULTS.len() as i64)
    );
    for (name, rel) in POPULATION_RESULTS {
        let entry = j_path(status, &["populations", name]);
        assert_eq!(entry.get_str("status"), Some("development-fixture"));
        assert_eq!(entry.get("blind").and_then(J::as_bool), Some(false));
        assert_eq!(
            entry
                .get("counts_as_independent_synthesis")
                .and_then(J::as_bool),
            Some(false)
        );
        let tasks = read_tasks(rel).len() as i64;
        assert_eq!(entry.get("targets").and_then(J::as_i64), Some(tasks));
        assert_eq!(
            entry.get("targets").and_then(J::as_i64),
            j_path(&first, &["populations", name, "targets"]).as_i64()
        );
        let reason = entry.get_str("reason").unwrap();
        assert!(reason.contains("no longer be blind"), "{reason}");
        assert!(reason.contains(rel), "{reason}");
    }
    assert!(status
        .get_str("statement")
        .unwrap()
        .contains("independent synthesis"));
    let md_text = fs::read_to_string(&first_md).unwrap();
    assert!(md_text.contains("## Population status"));
}

#[test]
fn test_exclusions_cover_all_population_one_and_two_tasks() {
    let plan = plan();
    let pilot = read_tasks(POPULATION_RESULTS[0].1);
    let pop2 = read_tasks(POPULATION_RESULTS[1].1);
    assert_eq!(pilot.len(), 12);
    assert_eq!(pop2.len(), 35);
    let exclusions = j_path(&plan, &["exclusions"]);
    assert_eq!(j_str_array(exclusions, &["population1_pilot"]), pilot);
    assert_eq!(j_str_array(exclusions, &["population2"]), pop2);
    let mut union: Vec<String> = pilot.iter().chain(pop2.iter()).cloned().collect();
    union.sort();
    union.dedup();
    assert_eq!(j_str_array(exclusions, &["all_task_ids"]), union);
    assert_eq!(j_str_array(exclusions, &["all_task_ids"]).len(), 47);
    assert_eq!(exclusions.get("task_count").and_then(J::as_i64), Some(47));
    sr::validate_population3_plan(&plan, &[]).expect("valid unselected plan");
}

#[test]
fn test_plan_declares_the_required_selection_rules() {
    let plan = plan();
    let selection = j_path(&plan, &["selection"]);
    assert_eq!(
        selection.get_str("ledger"),
        Some("research/sealed/coverage-at-freeze.csv")
    );
    assert_eq!(selection.get_str("touched_source"), Some("freeze-epoch"));
    assert_eq!(
        selection.get_str("query_source"),
        Some("problems.json#query")
    );
    assert_eq!(
        selection.get("frozen_before_receipts").and_then(J::as_bool),
        Some(true)
    );
    assert_eq!(
        j_path(&plan, &["receipt_rule"])
            .get("written_after_run")
            .and_then(J::as_bool),
        Some(true)
    );
}

#[test]
fn test_validator_refuses_a_selected_task_that_is_excluded() {
    let plan = plan();
    let pilot = read_tasks(POPULATION_RESULTS[0].1);
    let error = sr::validate_population3_plan(&plan, &[pilot[0].clone()])
        .expect_err("selected excluded task must be refused");
    assert!(error.contains(&pilot[0]), "{error}");
}

#[test]
fn test_validator_refuses_a_duplicate_exclusion() {
    let mut broken = plan();
    let pop2 = read_tasks(POPULATION_RESULTS[1].1);
    broken
        .get_mut("exclusions")
        .unwrap()
        .get_mut("population2")
        .unwrap()
        .as_arr_mut()
        .unwrap()
        .push(J::str(pop2[0].clone()));
    assert!(sr::validate_population3_plan(&broken, &[]).is_err());
}

#[test]
fn test_validator_refuses_a_wrong_query_source() {
    let mut broken = plan();
    broken
        .get_mut("selection")
        .unwrap()
        .insert("query_source", J::str(".ml proof"));
    assert!(sr::validate_population3_plan(&broken, &[]).is_err());
}

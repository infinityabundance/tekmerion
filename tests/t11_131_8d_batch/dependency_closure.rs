//! Ported `tests/test_dependency_closure.py` (T11.131.8d).
//!
//! Exercises the native `dependency_closure` CLI/library on the committed
//! tables and bounded temporary copies. The substitution control uses the
//! native bound-observation fixture builder; the real proof tree is never
//! opened or unlocked. No Python runtime.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

use tekmerion::tools::csv;
use tekmerion::tools::dependency_closure as dc;

use crate::support::*;

const ADMITTED_TASK: &str = "arm.bignum_add.BIGNUM_ADD_CORRECT";
const UNAVAILABLE_TASK: &str = "arm.bignum_montmul_p384_alt.BIGNUM_MONTMUL_P384_ALT_CORRECT";
const BOUND_COMPONENTS: [&str; 7] = [
    "kernel",
    "engine",
    "configuration",
    "transcript",
    "proof_key",
    "construction_key",
    "observation_key",
];

fn dimensions_path() -> PathBuf {
    repo_root().join("research/axis-a/evidence-dimensions.csv")
}

fn keys_path() -> PathBuf {
    repo_root().join("research/axis-a/evidence-keys.csv")
}

fn read_table(path: &Path) -> (Vec<String>, Vec<BTreeMap<String, String>>) {
    let text = fs::read_to_string(path).unwrap_or_else(|e| panic!("read {}: {e}", path.display()));
    let parsed = csv::parse(&text).unwrap_or_else(|e| panic!("parse {}: {e}", path.display()));
    let header = parsed.first().cloned().unwrap_or_default();
    let rows = csv::parse_dicts(&text).unwrap_or_else(|e| panic!("parse dicts: {e}"));
    (header, rows)
}

fn write_table(path: &Path, header: &[String], rows: &[BTreeMap<String, String>]) {
    let mut records: Vec<Vec<String>> = Vec::with_capacity(rows.len() + 1);
    records.push(header.to_vec());
    for row in rows {
        records.push(
            header
                .iter()
                .map(|column| row.get(column).cloned().unwrap_or_default())
                .collect(),
        );
    }
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).unwrap();
    }
    fs::write(path, csv::write_records(&records)).unwrap();
}

fn run_tool(args: &[String]) -> Run {
    run_bin_in("dependency_closure", args, &repo_root(), &[])
}

fn args(items: &[&str]) -> Vec<String> {
    items.iter().map(|s| (*s).to_string()).collect()
}

fn parse_number_line(stdout: &str, prefix: &str) -> Option<i64> {
    stdout.lines().find_map(|line| {
        line.strip_prefix(prefix)
            .and_then(|rest| rest.trim().parse::<i64>().ok())
    })
}

fn assert_stats_equal(left: &dc::AuditStats, right: &dc::AuditStats) {
    assert_eq!(left.rows, right.rows);
    assert_eq!(left.components, right.components);
    assert_eq!(left.fully_closed, right.fully_closed);
    assert_eq!(left.gap_rows, right.gap_rows);
    assert_eq!(left.gaps, right.gaps);
    assert_eq!(left.csv_rows, right.csv_rows);
    assert_eq!(left.class_counts, right.class_counts);
    assert_eq!(left.gap_plan.len(), right.gap_plan.len());
    for (a, b) in left.gap_plan.iter().zip(right.gap_plan.iter()) {
        assert_eq!(a.task, b.task);
        assert_eq!(a.components.len(), b.components.len());
        assert_eq!(a.actions, b.actions);
        assert_eq!(a.schedule_batch, b.schedule_batch);
        assert_eq!(a.schedule_order, b.schedule_order);
    }
}

struct CleanupDir(PathBuf);
impl Drop for CleanupDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn audit_is_deterministic() {
    let tmp = TempDir::new("dc-det");
    let first = tmp.path().join("first.csv");
    let second = tmp.path().join("second.csv");
    let one = run_tool(&args(&[
        "--audit",
        "--out",
        first.to_string_lossy().as_ref(),
    ]));
    let two = run_tool(&args(&[
        "--audit",
        "--out",
        second.to_string_lossy().as_ref(),
    ]));
    assert_eq!(one.code, 0, "{}", one.combined());
    assert_eq!(two.code, 0, "{}", two.combined());
    for suffix in [".csv", ".md", ".json"] {
        let first_path = tmp.path().join(format!("first{suffix}"));
        let second_path = tmp.path().join(format!("second{suffix}"));
        assert_eq!(
            fs::read(&first_path).unwrap(),
            fs::read(&second_path).unwrap(),
            "{suffix} is not byte-identical across runs"
        );
    }
    let (_, dim_rows) = read_table(&dimensions_path());
    let (_, key_rows) = read_table(&keys_path());
    let (records_one, stats_one, problems_one) = dc::audit_rows(&repo_root(), &dim_rows, &key_rows);
    let (records_two, stats_two, problems_two) = dc::audit_rows(&repo_root(), &dim_rows, &key_rows);
    assert!(problems_one.is_empty());
    assert_eq!(problems_one, problems_two);
    assert_eq!(records_one, records_two);
    assert_stats_equal(&stats_one, &stats_two);
}

#[test]
fn summary_counts_reconcile_with_csv_rows() {
    let tmp = TempDir::new("dc-summary");
    let output = tmp.path().join("completeness.csv");
    let result = run_tool(&args(&[
        "--audit",
        "--out",
        output.to_string_lossy().as_ref(),
    ]));
    assert_eq!(result.code, 0, "{}", result.combined());
    let (_, rows) = read_table(&output);
    let (_, dim_rows) = read_table(&dimensions_path());
    let expected_tasks: BTreeSet<String> = dim_rows
        .iter()
        .map(|row| row.get("task").cloned().unwrap_or_default())
        .collect();
    let expected_task_count = expected_tasks.len();
    let component_count = rows
        .iter()
        .map(|row| row.get("component").cloned().unwrap_or_default())
        .collect::<BTreeSet<_>>()
        .len();
    assert_eq!(rows.len(), expected_task_count * component_count);
    let tasks: BTreeSet<String> = rows
        .iter()
        .map(|row| row.get("task").cloned().unwrap_or_default())
        .collect();
    assert_eq!(tasks.len(), expected_task_count);
    let gap_rows: Vec<&BTreeMap<String, String>> = rows
        .iter()
        .filter(|row| row.get("state").map(String::as_str) == Some("gap"))
        .collect();
    let closed_rows: Vec<&BTreeMap<String, String>> = rows
        .iter()
        .filter(|row| row.get("state").map(String::as_str) == Some("closed"))
        .collect();
    assert_eq!(gap_rows.len() + closed_rows.len(), rows.len());
    assert!(gap_rows
        .iter()
        .all(|row| row.get("present").map(String::as_str) == Some("0")));
    assert!(closed_rows
        .iter()
        .all(|row| row.get("present").map(String::as_str) == Some("1")));
    assert!(gap_rows
        .iter()
        .all(|row| !row.get("reason").cloned().unwrap_or_default().is_empty()));
    assert!(closed_rows
        .iter()
        .filter(|row| row.get("component").map(String::as_str) != Some("task"))
        .all(|row| row.get("sha256").map(|s| s.len() == 64).unwrap_or(false)));
    for row in &gap_rows {
        let classification = row.get("classification").cloned().unwrap_or_default();
        assert!(dc::CLASSES.contains(&classification.as_str()));
        assert!(!row.get("action").cloned().unwrap_or_default().is_empty());
    }
    let gap_tasks: BTreeSet<String> = gap_rows
        .iter()
        .map(|row| row.get("task").cloned().unwrap_or_default())
        .collect();
    let fully_complete = tasks.len() - gap_tasks.len();
    let expected_suffix = format!("/{expected_task_count}");
    let summary_value = result
        .stdout
        .lines()
        .find_map(|line| {
            line.strip_prefix("evidence_record_complete ")
                .and_then(|rest| rest.strip_suffix(&expected_suffix))
                .and_then(|n| n.parse::<usize>().ok())
        })
        .expect("summary line");
    let gaps_value = parse_number_line(&result.stdout, "gaps ").expect("gaps line") as usize;
    let gap_row_value =
        parse_number_line(&result.stdout, "gap_rows ").expect("gap_rows line") as usize;
    assert_eq!(summary_value, fully_complete);
    assert_eq!(gaps_value, gap_rows.len());
    assert_eq!(gap_row_value, gap_tasks.len());
    assert_eq!(fully_complete + gap_tasks.len(), expected_task_count);
    assert!(
        !result
            .stdout
            .lines()
            .any(|line| line.starts_with("dependency_closed ")),
        "{}",
        result.stdout
    );
    let mut class_counts: BTreeMap<String, usize> = dc::CLASSES
        .iter()
        .map(|name| (name.to_string(), 0))
        .collect();
    for row in &gap_rows {
        let classification = row.get("classification").cloned().unwrap_or_default();
        *class_counts.entry(classification).or_insert(0) += 1;
    }
    assert_eq!(class_counts.values().sum::<usize>(), gap_rows.len());
    for (name, count) in class_counts {
        let expected = format!("class {name} {count}");
        assert!(
            result.stdout.lines().any(|line| line == expected),
            "missing line {expected} in:\n{}",
            result.stdout
        );
    }
}

#[test]
fn gap_classification_matches_stored_bytes() {
    let (_, dim_rows) = read_table(&dimensions_path());
    let (_, key_rows) = read_table(&keys_path());
    let (records, stats, problems) = dc::audit_rows(&repo_root(), &dim_rows, &key_rows);
    assert!(problems.is_empty());
    let gap_records: Vec<&BTreeMap<String, String>> = records
        .iter()
        .filter(|record| record.get("state").map(String::as_str) == Some("gap"))
        .collect();
    assert_eq!(gap_records.len(), 246);
    assert_eq!(stats.gap_rows, 33);
    assert_eq!(
        stats.class_counts.get(dc::CLASS_RECOVERABLE).copied(),
        Some(0)
    );
    assert_eq!(
        stats.class_counts.get(dc::CLASS_PERMANENT).copied(),
        Some(231)
    );
    assert_eq!(stats.class_counts.get(dc::CLASS_POLICY).copied(), Some(15));

    let mut by_task: BTreeMap<String, Vec<&BTreeMap<String, String>>> = BTreeMap::new();
    for record in &gap_records {
        by_task
            .entry(record.get("task").cloned().unwrap_or_default())
            .or_default()
            .push(record);
    }
    let recoverable_tasks: BTreeSet<String> = gap_records
        .iter()
        .filter(|record| {
            record.get("classification").map(String::as_str) == Some(dc::CLASS_RECOVERABLE)
        })
        .map(|record| record.get("task").cloned().unwrap_or_default())
        .collect();
    assert!(
        recoverable_tasks.is_empty(),
        "the folded Montgomery reductions (including p256k1) leave no recoverable gap cell"
    );
    let observations_root = repo_root().join("research/axis-a/observations");
    for (task, records_for_task) in &by_task {
        let observation_dir = observations_root.join(task.replace('.', "__"));
        let has_observation = observation_dir.join("observation.json").is_file();
        let has_transcript = observation_dir.join("verdict.transcript.gz").is_file();
        if recoverable_tasks.contains(task) {
            assert!(has_observation);
            for record in records_for_task {
                assert_eq!(
                    record.get("classification").map(String::as_str),
                    Some(dc::CLASS_RECOVERABLE)
                );
                let source = record.get("recovery_source").cloned().unwrap_or_default();
                assert!(!source.is_empty());
                assert!(
                    repo_root().join(&source).is_file(),
                    "missing recovery source {source}"
                );
            }
        } else {
            assert!(!has_observation, "unexpected observation for {task}");
            assert!(!has_transcript, "unexpected transcript for {task}");
            for record in records_for_task {
                let component = record.get("component").cloned().unwrap_or_default();
                let classification = record.get("classification").cloned().unwrap_or_default();
                let recovery = record.get("recovery_source").cloned().unwrap_or_default();
                if component == "certificate" {
                    if classification == dc::CLASS_POLICY {
                        assert!(recovery.contains("current-emission.csv"), "{recovery}");
                    } else {
                        assert_eq!(classification, dc::CLASS_PERMANENT);
                        assert_eq!(recovery, "");
                    }
                } else {
                    assert!(
                        BOUND_COMPONENTS.contains(&component.as_str())
                            || component == "artifact"
                            || component == "statement",
                        "unexpected gap component {component}"
                    );
                    assert_eq!(classification, dc::CLASS_PERMANENT);
                    assert_eq!(recovery, "");
                }
            }
        }
    }
    let certificate_gaps: Vec<&&BTreeMap<String, String>> = gap_records
        .iter()
        .filter(|record| record.get("component").map(String::as_str) == Some("certificate"))
        .collect();
    assert_eq!(certificate_gaps.len(), 15);
    assert_eq!(
        certificate_gaps
            .iter()
            .filter(
                |record| record.get("classification").map(String::as_str) == Some(dc::CLASS_POLICY)
            )
            .count(),
        15
    );
    assert_eq!(
        certificate_gaps
            .iter()
            .filter(|record| record.get("classification").map(String::as_str)
                == Some(dc::CLASS_RECOVERABLE))
            .count(),
        0
    );
    assert_eq!(
        certificate_gaps
            .iter()
            .filter(|record| record.get("classification").map(String::as_str)
                == Some(dc::CLASS_PERMANENT))
            .count(),
        0
    );
    let plan = &stats.gap_plan;
    let plan_tasks: BTreeSet<String> = plan.iter().map(|item| item.task.clone()).collect();
    let task_set: BTreeSet<String> = by_task.keys().cloned().collect();
    assert_eq!(plan_tasks, task_set);
    let orders: Vec<i64> = plan.iter().map(|item| item.schedule_order).collect();
    assert_eq!(orders, (1..=plan.len() as i64).collect::<Vec<_>>());
    for item in plan {
        assert!(
            item.schedule_batch == 1 || item.schedule_batch == 2,
            "batch {}",
            item.schedule_batch
        );
        assert!(!item.actions.is_empty());
    }
}

#[test]
fn report_states_the_boundary() {
    let root = repo_root();
    let text = fs::read_to_string(root.join("research/axis-a/evidence-record-completeness.md"))
        .expect("committed md");
    assert!(text.contains("evidence-record completeness"));
    for phrase in dc::BOUNDARY_DOES_NOT_ESTABLISH {
        assert!(text.contains(phrase), "missing boundary phrase {phrase}");
    }
    let legacy_md =
        fs::read_to_string(root.join("research/axis-a/dependency-closure.md")).expect("legacy md");
    assert!(legacy_md.contains("Deprecated"));
    let legacy_csv = fs::read_to_string(root.join("research/axis-a/dependency-closure.csv"))
        .expect("legacy csv");
    assert!(legacy_csv.contains("evidence-record-completeness.csv"));
}

#[test]
fn audit_refuses_a_malformed_digest() {
    let tmp = TempDir::new("dc-digest");
    let (dim_header, dim_rows) = read_table(&dimensions_path());
    let (key_header, mut key_rows) = read_table(&keys_path());
    key_rows[0].insert("artifact".into(), "z".repeat(64));
    let dimensions = tmp.path().join("dimensions.csv");
    let keys = tmp.path().join("keys.csv");
    let output = tmp.path().join("completeness.csv");
    write_table(&dimensions, &dim_header, &dim_rows);
    write_table(&keys, &key_header, &key_rows);
    let result = run_tool(&args(&[
        "--audit",
        "--dimensions",
        dimensions.to_string_lossy().as_ref(),
        "--keys",
        keys.to_string_lossy().as_ref(),
        "--out",
        output.to_string_lossy().as_ref(),
    ]));
    assert_eq!(result.code, 2, "{}", result.combined());
    assert!(result.stdout.contains("refusing:"), "{}", result.stdout);
    assert!(
        result
            .stdout
            .contains("digest-neither-64-hex-nor-unknown-unavailable"),
        "{}",
        result.stdout
    );
    assert!(!output.exists());
}

#[test]
fn audit_refuses_admissible_without_certificate_or_reason() {
    let tmp = TempDir::new("dc-admissible");
    let (dim_header, mut dim_rows) = read_table(&dimensions_path());
    let (key_header, mut key_rows) = read_table(&keys_path());
    let dim_row = dim_rows
        .iter_mut()
        .find(|row| row.get("task").map(String::as_str) == Some(ADMITTED_TASK))
        .expect("admitted dim row");
    dim_row.insert("currently_reproducible".into(), "no".into());
    dim_row.insert("currently_reproducible_reason".into(), String::new());
    let key_row = key_rows
        .iter_mut()
        .find(|row| row.get("task").map(String::as_str) == Some(ADMITTED_TASK))
        .expect("admitted key row");
    key_row.insert("certificate".into(), "unknown".into());
    key_row.insert("evidence_key_reason".into(), String::new());
    let dimensions = tmp.path().join("dimensions.csv");
    let keys = tmp.path().join("keys.csv");
    let output = tmp.path().join("completeness.csv");
    write_table(&dimensions, &dim_header, &dim_rows);
    write_table(&keys, &key_header, &key_rows);
    let result = run_tool(&args(&[
        "--audit",
        "--dimensions",
        dimensions.to_string_lossy().as_ref(),
        "--keys",
        keys.to_string_lossy().as_ref(),
        "--out",
        output.to_string_lossy().as_ref(),
    ]));
    assert_eq!(result.code, 2, "{}", result.combined());
    assert!(
        result
            .stdout
            .contains("currently_admissible=yes-with-no-certificate-and-no-recorded-reason"),
        "{}",
        result.stdout
    );
    assert!(!output.exists());
}

#[test]
fn unavailable_component_is_a_named_gap_not_inferred() {
    let (_, dim_rows) = read_table(&dimensions_path());
    let (_, key_rows) = read_table(&keys_path());
    let (records, _stats, problems) = dc::audit_rows(&repo_root(), &dim_rows, &key_rows);
    assert!(problems.is_empty());
    let mut by_component: BTreeMap<String, &BTreeMap<String, String>> = BTreeMap::new();
    for record in &records {
        if record.get("task").map(String::as_str) == Some(UNAVAILABLE_TASK) {
            by_component.insert(record.get("component").cloned().unwrap_or_default(), record);
        }
    }
    let certificate = by_component
        .get("certificate")
        .expect("certificate component");
    assert_eq!(certificate.get("state").map(String::as_str), Some("gap"));
    assert_eq!(certificate.get("present").map(String::as_str), Some("0"));
    assert_eq!(certificate.get("sha256").map(String::as_str), Some(""));
    let reason = certificate.get("reason").cloned().unwrap_or_default();
    assert!(!reason.is_empty());
    assert_eq!(
        certificate.get("classification").map(String::as_str),
        Some(dc::CLASS_POLICY)
    );
    assert!(!reason.contains("currently_admissible=yes-with-no-certificate-and-no-recorded-reason"));
}

#[test]
fn self_test_passes() {
    let result = run_tool(&args(&["--self-test"]));
    assert_eq!(result.code, 0, "{}", result.combined());
    assert!(result.stdout.contains("self_test ok"), "{}", result.stdout);
    assert!(
        !result.stdout.contains("self_test failed"),
        "{}",
        result.stdout
    );
}

#[test]
fn substitution_control_is_a_required_negative_control() {
    let tmp = TempDir::new("dc-subst");
    let root = tmp.path().join("fixture");
    let obs_root = tmp.path().join("observations");
    let fixture = build_bound_fixture(&repo_root(), &root, ADMITTED_TASK, None, Some(&obs_root));
    let before = sha256_file(&fixture.record_path);
    let exposure_log = repo_root().join("research/axis-a/proof-consultations.jsonl");
    let read_log = || fs::read_to_string(&exposure_log).unwrap_or_default();
    let log_before = read_log();
    let result = run_tool(&args(&[
        "--substitution-control",
        ADMITTED_TASK,
        "--observations",
        obs_root.to_string_lossy().as_ref(),
    ]));
    let log_after = read_log();
    assert_eq!(log_after, log_before, "no exposure record may be added");
    assert!(!log_after.contains("test-suite"));
    let status = run_bin_in("proof_access", &args(&["status"]), &repo_root(), &[]);
    assert_eq!(status.code, 0, "{}", status.combined());
    let status_doc = parse_j(&status.stdout);
    assert_eq!(j_path(&status_doc, &["locked"]).as_bool(), Some(true));
    assert_eq!(result.code, 0, "{}", result.combined());
    let accepted_line = result
        .stdout
        .lines()
        .find(|line| line.starts_with("substitution_control accepted="))
        .expect("substitution_control accepted line");
    assert_eq!(accepted_line, "substitution_control accepted=false");
    assert!(
        result
            .stdout
            .contains("adjudication:answer_sha256-mismatch"),
        "{}",
        result.stdout
    );
    let refusal_lines: Vec<&str> = result
        .stdout
        .lines()
        .filter(|line| line.starts_with("  refuse "))
        .collect();
    assert!(!refusal_lines.is_empty(), "{}", result.stdout);
    assert!(
        refusal_lines
            .iter()
            .any(|line| line.contains("adjudication:answer_sha256-mismatch")),
        "{refusal_lines:?}"
    );
    let tampered_line = result
        .stdout
        .lines()
        .find_map(|line| line.strip_prefix("tampered_copy "))
        .expect("tampered_copy line");
    assert!(
        tampered_line.starts_with("/tmp/tekmerion-substitution-control/"),
        "{tampered_line}"
    );
    let tampered_path = PathBuf::from(tampered_line);
    let tampered_parent = tampered_path
        .parent()
        .expect("tampered copy parent")
        .to_path_buf();
    let _cleanup = CleanupDir(tampered_parent.clone());
    assert!(!tampered_path
        .canonicalize()
        .unwrap_or_else(|_| tampered_path.clone())
        .starts_with(repo_root().join("research/axis-a/observations")));
    assert_eq!(sha256_file(&fixture.record_path), before);
    let result_path = tampered_parent.join("result.json");
    assert!(result_path.is_file());
    let document = parse_j_file(&result_path);
    assert_eq!(j_path(&document, &["accepted"]).as_bool(), Some(false));
    let refusals = j_arr(&document, &["refusal"]);
    assert!(!refusals.is_empty());
    assert!(refusals.iter().any(|line| line
        .as_str()
        .map(|text| text.contains("adjudication:answer_sha256-mismatch"))
        .unwrap_or(false)));
}

#[test]
fn substitution_control_rejects_an_unknown_task() {
    let result = run_tool(&args(&["--substitution-control", "no.such.TASK"]));
    assert_eq!(result.code, 2, "{}", result.combined());
    assert!(result.stdout.contains("refusing:"), "{}", result.stdout);
}

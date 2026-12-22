//! Ported `dev/test_research_scheduler.py` (T11.131.8e).
//!
//! Exercises the native `dev_research_scheduler_schedule` library and CLI on
//! the committed coverage/failure data and bounded synthetic JSON fixtures.
//! No Python runtime, no network, no protected path.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use tekmerion::tools::dev_research_scheduler_schedule as rs;
use tekmerion::tools::py_json::J;

use crate::support::*;

fn repo() -> PathBuf {
    repo_root()
}

fn at<'a>(value: &'a J, path: &[&str]) -> &'a J {
    let mut current = value;
    for key in path {
        current = current
            .get(key)
            .unwrap_or_else(|| panic!("missing path {}", path.join(".")));
    }
    current
}

fn s_at(value: &J, path: &[&str]) -> String {
    at(value, path).as_str().unwrap_or("").to_string()
}

fn i_at(value: &J, path: &[&str]) -> i64 {
    at(value, path).as_i64().unwrap_or(0)
}

fn f_at(value: &J, path: &[&str]) -> f64 {
    at(value, path).as_f64().unwrap_or(0.0)
}

fn b_at(value: &J, path: &[&str]) -> bool {
    at(value, path).as_bool().unwrap_or(false)
}

fn a_at<'a>(value: &'a J, path: &[&str]) -> &'a [J] {
    at(value, path).as_arr().unwrap_or(&[])
}

fn obj_at<'a>(value: &'a J, path: &[&str]) -> &'a [(String, J)] {
    at(value, path).as_obj().unwrap_or(&[])
}

fn build_schedule_uncached() -> J {
    let root = repo();
    let coverage = root.join(rs::DEFAULT_COVERAGE);
    let summary = root.join(rs::DEFAULT_SUMMARY);
    let by_op = root.join(rs::DEFAULT_BY_OP);
    let by_family = root.join(rs::DEFAULT_BY_FAMILY);
    let failures = root.join(rs::DEFAULT_FAILURES);
    let priors = root.join(rs::DEFAULT_PRIORS);
    let capabilities = root.join(rs::DEFAULT_CAPABILITIES);
    let opts = rs::BuildOptions {
        coverage_path: &coverage,
        summary_path: &summary,
        by_op_path: &by_op,
        by_family_path: &by_family,
        failures_path: &failures,
        priors_path: &priors,
        capabilities_path: Some(capabilities.as_path()),
        command: "test",
        shortlist_size: None,
        quota_fraction: None,
    };
    rs::build_schedule(&opts).expect("schedule")
}

fn schedule() -> &'static J {
    static SCHEDULE: OnceLock<J> = OnceLock::new();
    SCHEDULE.get_or_init(build_schedule_uncached)
}

fn schedule_clusters() -> BTreeMap<String, J> {
    a_at(schedule(), &["clusters"])
        .iter()
        .map(|item| (s_at(item, &["cluster"]), item.clone()))
        .collect()
}

fn capability_clusters() -> BTreeMap<String, J> {
    a_at(schedule(), &["capability_clusters"])
        .iter()
        .map(|item| (s_at(item, &["cluster"]), item.clone()))
        .collect()
}

fn coverage_rows() -> Vec<J> {
    rs::read_coverage(&repo().join(rs::DEFAULT_COVERAGE)).expect("coverage rows")
}

fn unsupported_rows(rows: &[J]) -> Vec<J> {
    rows.iter()
        .filter(|row| row.get_str("status") == Some(rs::UNSUPPORTED))
        .cloned()
        .collect()
}

fn distinct_unsupported_ops(rows: &[J]) -> BTreeSet<String> {
    unsupported_rows(rows)
        .iter()
        .map(|row| row.get_str("op").unwrap_or("").to_string())
        .collect()
}

fn distinct_unsupported_family_subclusters(rows: &[J]) -> BTreeSet<(String, String)> {
    unsupported_rows(rows)
        .iter()
        .map(|row| {
            let family = row.get_str("family").unwrap_or("");
            let normalized = if family.is_empty() {
                rs::UNASSIGNED_FAMILY.to_string()
            } else {
                family.to_string()
            };
            (
                row.get_str("op").unwrap_or("").to_string(),
                normalized,
            )
        })
        .collect()
}

fn build_refusal_graph_with(tasks: Option<Vec<J>>) -> J {
    let root = repo();
    let rows = rs::read_coverage(&root.join(rs::DEFAULT_COVERAGE)).expect("coverage rows");
    let default_refusals = root.join(rs::DEFAULT_SEALED_REFUSALS);
    let temp: Option<TempDir>;
    let refusals_path = match tasks {
        Some(tasks) => {
            temp = Some(TempDir::new("rs-refusals"));
            let path = temp.as_ref().unwrap().path().join("sealed-refusals.json");
            fs::write(
                &path,
                J::obj(vec![("tasks", J::arr(tasks))]).dumps_canonical(false),
            )
            .unwrap();
            path
        }
        None => {
            temp = None;
            default_refusals
        }
    };
    let refusal_map = root.join(rs::DEFAULT_REFUSAL_CAPABILITIES);
    rs::build_refusal_graph(
        &refusals_path,
        &refusal_map,
        schedule(),
        &rows,
        "test",
        None,
        None,
    )
    .expect("refusal graph")
}

#[test]
fn counts_sum_to_642_and_match_summary() {
    let schedule = schedule();
    let counts = at(schedule, &["counts"]);
    let summary = parse_j_file(&repo().join(rs::DEFAULT_SUMMARY));
    // Derive every expected total from the current committed census
    // (coverage.csv and coverage-summary.json) rather than freezing a live
    // count; the Python test's 642 predates later official closes.
    let rows = coverage_rows();
    let unsupported = unsupported_rows(&rows);
    let expected_unsupported = unsupported.len() as i64;
    let expected_total = rows.len() as i64;
    let expected_arm = unsupported
        .iter()
        .filter(|row| row.get_str("arch") == Some("arm"))
        .count() as i64;
    let expected_x86 = unsupported
        .iter()
        .filter(|row| row.get_str("arch") == Some("x86"))
        .count() as i64;
    let expected_ops = distinct_unsupported_ops(&rows).len() as i64;
    let expected_subclusters = distinct_unsupported_family_subclusters(&rows).len() as i64;
    assert_eq!(expected_x86 + expected_arm, expected_unsupported);
    assert_eq!(i_at(counts, &["unsupported"]), expected_unsupported);
    assert_eq!(i_at(counts, &["coverage_rows"]), expected_total);
    assert_eq!(i_at(counts, &["cluster_task_sum"]), expected_unsupported);
    assert_eq!(
        i_at(counts, &["family_subcluster_task_sum"]),
        expected_unsupported
    );
    assert_eq!(i_at(counts, &["unsupported_by_op_clusters"]), expected_ops);
    assert_eq!(
        i_at(counts, &["unsupported_by_op_family_subclusters"]),
        expected_subclusters
    );
    assert_eq!(i_at(counts, &["unsupported"]), i_at(&summary, &["unsupported"]));
    assert_eq!(i_at(counts, &["coverage_rows"]), i_at(&summary, &["total"]));
    assert_eq!(
        i_at(counts, &["by_arch", "arm", "unsupported"]),
        expected_arm
    );
    assert_eq!(
        i_at(counts, &["by_arch", "x86", "unsupported"]),
        expected_x86
    );
    assert_eq!(
        i_at(counts, &["by_arch", "arm", "unsupported"]),
        i_at(&summary, &["by_arch", "arm", "unsupported"])
    );
    assert_eq!(
        i_at(counts, &["by_arch", "x86", "unsupported"]),
        i_at(&summary, &["by_arch", "x86", "unsupported"])
    );
    let mut task_union: Vec<String> = Vec::new();
    for item in a_at(schedule, &["clusters"]) {
        for task in a_at(item, &["tasks"]) {
            task_union.push(task.as_str().unwrap_or("").to_string());
        }
    }
    assert_eq!(task_union.len() as i64, expected_unsupported);
    assert_eq!(
        task_union.iter().cloned().collect::<BTreeSet<_>>().len() as i64,
        expected_unsupported
    );
    let sum: i64 = a_at(schedule, &["family_subclusters"])
        .iter()
        .map(|item| i_at(item, &["blocked_tasks"]))
        .sum();
    assert_eq!(sum, expected_unsupported);
}

#[test]
fn ranking_is_deterministic_across_two_runs() {
    let first = build_schedule_uncached();
    let second = build_schedule_uncached();
    assert_eq!(
        rs::canonical_json(&first),
        rs::canonical_json(&second)
    );
    let signature = |item: &J| {
        (
            i_at(item, &["rank"]),
            s_at(item, &["cluster"]),
            item.get("score").and_then(J::as_f64).unwrap_or(0.0),
            i_at(item, &["measured", "R"]),
            i_at(item, &["measured", "spread_G"]),
            b_at(item, &["rare"]),
        )
    };
    let sig_first: Vec<_> = a_at(&first, &["clusters"]).iter().map(signature).collect();
    let sig_second: Vec<_> = a_at(&second, &["clusters"])
        .iter()
        .map(signature)
        .collect();
    assert_eq!(sig_first, sig_second);
    assert_eq!(
        tekmerion::tools::sha256::hex(&rs::canonical_json(&first)),
        tekmerion::tools::sha256::hex(&rs::canonical_json(&second))
    );
}

#[test]
fn rare_cluster_quota_fires() {
    let ranking: Vec<J> = (0..10)
        .map(|index| {
            J::obj(vec![
                ("rank", J::int(index + 1)),
                ("cluster", J::str(format!("c{index:02}"))),
                ("score", J::Float((100 - index) as f64)),
                ("rare", J::Bool(index == 9)),
            ])
        })
        .collect();
    let selection = rs::select_shortlist(&ranking, 5, 0.2);
    assert_eq!(i_at(&selection, &["quota_slots"]), 1);
    assert_eq!(i_at(&selection, &["reserved_rare_slots"]), 1);
    let reserved: Vec<&J> = a_at(&selection, &["entries"])
        .iter()
        .filter(|entry| s_at(entry, &["selection_reason"]) == "exploration_quota")
        .collect();
    assert_eq!(reserved.len(), 1);
    assert_eq!(s_at(reserved[0], &["cluster"]), "c09");
    assert!(b_at(reserved[0], &["rare"]));
    assert!(b_at(&selection, &["quota_satisfied"]));

    let no_quota = rs::select_shortlist(&ranking, 5, 0.0);
    assert_eq!(i_at(&no_quota, &["quota_slots"]), 0);
    assert_eq!(i_at(&no_quota, &["reserved_rare_slots"]), 0);
    assert!(!a_at(&no_quota, &["entries"])
        .iter()
        .any(|entry| s_at(entry, &["selection_reason"]) == "exploration_quota"));

    let real = at(schedule(), &["selection"]);
    assert_eq!(i_at(real, &["quota_slots"]), 4);
    assert_eq!(i_at(real, &["reserved_rare_slots"]), 4);
    assert!(b_at(real, &["quota_satisfied"]));
}

#[test]
fn empirical_failure_does_not_exclude_a_cluster() {
    let schedule = schedule();
    assert_eq!(
        i_at(schedule, &["failure_summary", "certified_impossibilities"]),
        0
    );
    assert_eq!(
        i_at(
            schedule,
            &["failure_summary", "scheduler_inferred_impossibilities"]
        ),
        0
    );
    assert_eq!(
        a_at(schedule, &["clusters"]).len(),
        distinct_unsupported_ops(&coverage_rows()).len()
    );
    let clusters = schedule_clusters();
    let cmadd = &clusters["cmadd"];
    assert_eq!(
        s_at(cmadd, &["failure_awareness", "verdict"]),
        "established_resolution_available"
    );
    assert!(!a_at(
        cmadd,
        &["failure_awareness", "established_resolved_by"]
    )
    .is_empty());
    for entry in a_at(cmadd, &["failure_awareness", "negative_knowledge"]) {
        assert!(!b_at(entry, &["may_exclude_in_its_domain"]));
    }
    let madd = &clusters["madd"];
    assert_eq!(
        s_at(madd, &["failure_awareness", "verdict"]),
        "empirical_negative_knowledge_only"
    );
    assert!(!a_at(madd, &["failure_awareness", "events"]).is_empty());
    assert!(!a_at(madd, &["failure_awareness", "negative_knowledge"]).is_empty());
    assert!(s_at(madd, &["failure_awareness", "statement"]).contains("not an impossibility"));
    for entry in a_at(madd, &["failure_awareness", "negative_knowledge"]) {
        assert!(!b_at(entry, &["may_exclude_in_its_domain"]));
    }
    for cluster in a_at(schedule, &["clusters"]) {
        assert_eq!(
            i_at(
                cluster,
                &["failure_awareness", "scheduler_inferred_impossibilities"]
            ),
            0
        );
        assert_eq!(
            i_at(
                cluster,
                &["failure_awareness", "certified_impossibilities"]
            ),
            0
        );
    }
}

#[test]
fn missing_csv_exits_cleanly() {
    let tmp = TempDir::new("rs-missing");
    let missing = tmp.path().join("does-not-exist.csv");
    let out = tmp.path().join("schedule.json");
    let markdown = tmp.path().join("schedule.md");
    let result = run_bin(
        "research_scheduler",
        &[
            "--coverage".into(),
            missing.to_string_lossy().into_owned(),
            "--out".into(),
            out.to_string_lossy().into_owned(),
            "--markdown".into(),
            markdown.to_string_lossy().into_owned(),
        ],
    );
    assert_eq!(result.code, 2);
    assert!(result.stderr.contains("schedule: refused:"), "{}", result.stderr);
    assert!(
        result.stderr.contains("missing input file"),
        "{}",
        result.stderr
    );
    assert!(!result.stderr.contains("Traceback"));
    assert!(!out.exists());
}

#[test]
fn prior_inputs_are_labelled_uncalibrated() {
    let priors = rs::load_priors(&repo().join(rs::DEFAULT_PRIORS)).unwrap();
    assert_eq!(s_at(&priors, &["label"]), "uncalibrated_prior");
    assert!(b_at(&priors, &["uncalibrated"]));
    for name in ["P", "C", "V", "eps"] {
        assert!(b_at(&priors, &[name, "uncalibrated"]), "{name}");
        assert!(!s_at(&priors, &[name, "source"]).is_empty(), "{name}");
        assert!(!s_at(&priors, &[name, "rationale"]).is_empty(), "{name}");
    }
    for cluster in a_at(schedule(), &["clusters"]) {
        for name in ["P", "C", "V", "eps"] {
            assert!(
                s_at(cluster, &["provenance", name]).starts_with("prior:uncalibrated:"),
                "{name}"
            );
        }
        for name in ["G", "R"] {
            assert!(
                s_at(cluster, &["provenance", name]).starts_with("measured:"),
                "{name}"
            );
        }
        assert_eq!(
            s_at(cluster, &["prior_sources", "P", "label"]),
            "uncalibrated_prior"
        );
        assert_eq!(
            s_at(cluster, &["eps_source", "label"]),
            "uncalibrated_prior"
        );
        for name in ["P", "C", "V", "eps"] {
            assert_eq!(
                s_at(cluster, &["labels", name]),
                "uncalibrated_prior",
                "{name}"
            );
        }
        for name in ["G", "R"] {
            assert_eq!(s_at(cluster, &["labels", name]), "measured", "{name}");
        }
    }
}

#[test]
fn scheduler_is_advisory_only() {
    let schedule = schedule();
    assert!(b_at(schedule, &["advisory_only"]));
    assert!(!b_at(schedule, &["changes_coverage"]));
    assert!(!b_at(schedule, &["admits_proofs"]));
    assert_eq!(s_at(schedule, &["schema"]), rs::SCHEMA);
    assert_eq!(
        s_at(schedule, &["failure_summary", "statement"])
            .matches("infers zero impossibilities")
            .count(),
        1
    );
}

#[test]
fn capability_mapping_totals_reconcile() {
    let schedule = schedule();
    let capmap = at(schedule, &["capability_map"]);
    let capcounts = at(schedule, &["capability_counts"]);
    let clusters = a_at(schedule, &["capability_clusters"]);
    let rows = coverage_rows();
    let unsupported_owned = unsupported_rows(&rows);
    let unsupported: Vec<&J> = unsupported_owned.iter().collect();
    let expected_unsupported = unsupported.len() as i64;
    assert_eq!(i_at(capcounts, &["capabilities"]), clusters.len() as i64);
    assert!(b_at(capmap, &["reconciles_to_unsupported"]));

    let mapped_ops: Vec<String> = clusters
        .iter()
        .flat_map(|cluster| a_at(cluster, &["ops"]))
        .filter_map(|op| op.as_str().map(str::to_string))
        .collect();
    let unmapped_ops: Vec<String> = a_at(capmap, &["unmapped"])
        .iter()
        .map(|item| s_at(item, &["op"]))
        .collect();
    assert_eq!(
        mapped_ops.iter().cloned().collect::<BTreeSet<_>>().len(),
        mapped_ops.len()
    );
    let unsupported_ops: BTreeSet<String> = unsupported
        .iter()
        .map(|row| row.get_str("op").unwrap_or("").to_string())
        .collect();
    let unmapped_ops_derived: Vec<String> = unsupported_ops
        .difference(&mapped_ops.iter().cloned().collect::<BTreeSet<_>>())
        .cloned()
        .collect();
    assert_eq!(unmapped_ops.len(), unmapped_ops_derived.len());
    let union: BTreeSet<String> = mapped_ops
        .iter()
        .chain(unmapped_ops.iter())
        .cloned()
        .collect();
    assert_eq!(union, unsupported_ops);
    assert!(mapped_ops
        .iter()
        .all(|op| !unmapped_ops.contains(op)));
    assert_eq!(
        i_at(capmap, &["mapped_operations"]),
        mapped_ops.iter().cloned().collect::<BTreeSet<_>>().len() as i64
    );
    assert_eq!(
        i_at(capmap, &["unmapped_operations"]),
        unmapped_ops.len() as i64
    );
    let capability_tasks: Vec<String> = clusters
        .iter()
        .flat_map(|cluster| a_at(cluster, &["tasks"]))
        .filter_map(|task| task.as_str().map(str::to_string))
        .collect();
    let unmapped_tasks: Vec<String> = unsupported
        .iter()
        .filter(|row| unmapped_ops.contains(&row.get_str("op").unwrap_or("").to_string()))
        .map(|row| row.get_str("task").unwrap_or("").to_string())
        .collect();
    let mapped_task_count = capability_tasks
        .iter()
        .cloned()
        .collect::<BTreeSet<_>>()
        .len() as i64;
    assert_eq!(capability_tasks.len() as i64, mapped_task_count);
    assert_eq!(i_at(capmap, &["mapped_tasks"]), mapped_task_count);
    assert_eq!(
        i_at(capmap, &["unmapped_tasks"]),
        unmapped_tasks.len() as i64
    );
    assert_eq!(
        i_at(capmap, &["mapped_tasks"]) + i_at(capmap, &["unmapped_tasks"]),
        expected_unsupported
    );
    assert_eq!(i_at(capcounts, &["capability_task_sum"]), mapped_task_count);
    assert_eq!(
        i_at(capcounts, &["total_task_sum"]),
        expected_unsupported
    );
    assert_eq!(i_at(capcounts, &["unsupported"]), expected_unsupported);
    let unsupported_tasks: BTreeSet<String> = unsupported
        .iter()
        .map(|row| row.get_str("task").unwrap_or("").to_string())
        .collect();
    let task_union: BTreeSet<String> = capability_tasks
        .iter()
        .chain(unmapped_tasks.iter())
        .cloned()
        .collect();
    assert_eq!(task_union, unsupported_tasks);
    let measured_r_sum: i64 = clusters
        .iter()
        .map(|cluster| i_at(cluster, &["measured", "R"]))
        .sum();
    let unmapped_task_sum: i64 = a_at(capmap, &["unmapped"])
        .iter()
        .map(|item| i_at(item, &["blocked_tasks"]))
        .sum();
    assert_eq!(measured_r_sum + unmapped_task_sum, expected_unsupported);
    assert_eq!(unmapped_ops, vec!["copy".to_string()]);
    assert_eq!(a_at(capmap, &["unmapped"]).len(), unmapped_ops.len());
    for cluster in clusters {
        let measured = at(cluster, &["measured"]);
        assert_eq!(i_at(measured, &["R"]), a_at(cluster, &["tasks"]).len() as i64);
        assert_eq!(
            i_at(measured, &["distinct_ops"]),
            a_at(cluster, &["ops"]).len() as i64
        );
        assert_eq!(
            i_at(measured, &["spread_G"]),
            i_at(measured, &["distinct_ops"])
                * i_at(measured, &["family_spread"])
                * i_at(measured, &["architecture_spread"])
        );
    }
}

#[test]
fn unmapped_operations_are_explicit() {
    let schedule = schedule();
    let capmap = at(schedule, &["capability_map"]);
    let unmapped = a_at(capmap, &["unmapped"]);
    assert_eq!(
        unmapped
            .iter()
            .map(|item| s_at(item, &["op"]))
            .collect::<Vec<_>>(),
        vec!["copy".to_string()]
    );
    for item in unmapped {
        assert!(!s_at(item, &["reason"]).trim().is_empty());
        assert!(i_at(item, &["blocked_tasks"]) > 0);
    }
    assert_eq!(
        i_at(capmap, &["unmapped_operations"]),
        unmapped.len() as i64
    );
    assert_eq!(
        i_at(schedule, &["capability_counts", "unmapped_task_sum"]),
        unmapped
            .iter()
            .map(|item| i_at(item, &["blocked_tasks"]))
            .sum::<i64>()
    );
}

#[test]
fn capability_ranking_is_deterministic() {
    let first = build_schedule_uncached();
    let second = build_schedule_uncached();
    assert_eq!(rs::canonical_json(&first), rs::canonical_json(&second));
    let signature = |item: &J| {
        (
            i_at(item, &["rank"]),
            s_at(item, &["cluster"]),
            item.get("score").and_then(J::as_f64).unwrap_or(0.0),
            i_at(item, &["measured", "R"]),
            i_at(item, &["measured", "distinct_ops"]),
            i_at(item, &["measured", "spread_G"]),
            b_at(item, &["rare"]),
        )
    };
    let first_clusters = a_at(&first, &["capability_clusters"]);
    let second_clusters = a_at(&second, &["capability_clusters"]);
    assert_eq!(
        first_clusters.iter().map(signature).collect::<Vec<_>>(),
        second_clusters.iter().map(signature).collect::<Vec<_>>()
    );
    let mut ranks: Vec<i64> = first_clusters
        .iter()
        .map(|item| i_at(item, &["rank"]))
        .collect();
    ranks.sort();
    assert_eq!(ranks, (1..=first_clusters.len() as i64).collect::<Vec<_>>());
}

#[test]
fn capability_quota_fires() {
    let schedule = schedule();
    let selection = at(schedule, &["capability_selection"]);
    let rarity = at(schedule, &["capability_rarity"]);
    assert_eq!(
        selection.get("quota_fraction").and_then(J::as_f64),
        at(schedule, &["selection"]).get("quota_fraction").and_then(J::as_f64)
    );
    assert!(i_at(selection, &["quota_slots"]) > 0);
    assert!(i_at(selection, &["reserved_rare_slots"]) >= 1);
    assert!(b_at(selection, &["quota_satisfied"]));
    let reserved: Vec<&J> = a_at(selection, &["entries"])
        .iter()
        .filter(|entry| s_at(entry, &["selection_reason"]) == "exploration_quota")
        .collect();
    assert!(!reserved.is_empty());
    for entry in reserved {
        assert!(b_at(entry, &["rare"]));
    }
    assert!(!a_at(rarity, &["rare_capabilities"]).is_empty());
    for cluster in a_at(schedule, &["capability_clusters"]) {
        assert_eq!(
            b_at(cluster, &["rare"]),
            i_at(cluster, &["measured", "R"]) <= i_at(rarity, &["count_threshold"])
        );
    }
}

#[test]
fn empirical_failure_does_not_exclude_a_capability() {
    let clusters = capability_clusters();
    let bignum = &clusters["bignum-multiplication-and-squaring"];
    assert_eq!(
        s_at(bignum, &["failure_awareness", "verdict"]),
        "empirical_negative_knowledge_only"
    );
}

#[test]
fn hypergraph_declared_edges_and_transitive_closure() {
    let schedule = schedule();
    let hypergraph = at(schedule, &["capability_hypergraph"]);
    assert_eq!(s_at(hypergraph, &["schema"]), rs::HYPERGRAPH_SCHEMA);
    assert_eq!(s_at(hypergraph, &["label"]), rs::HYPERGRAPH_LABEL);
    assert!(b_at(hypergraph, &["declared_not_measured"]));
    let requires = obj_at(hypergraph, &["requires"]);
    let requires_map: BTreeMap<&str, Vec<String>> = requires
        .iter()
        .map(|(name, value)| {
            (
                name.as_str(),
                value
                    .as_arr()
                    .map(|items| {
                        items
                            .iter()
                            .filter_map(|v| v.as_str().map(str::to_string))
                            .collect()
                    })
                    .unwrap_or_default(),
            )
        })
        .collect();
    let mut expected: Vec<String> = vec![
        "fixed-modulus-reduction".into(),
        "certified-quotient-witness-synthesis".into(),
    ];
    expected.sort();
    assert_eq!(requires_map["montgomery-arithmetic"], expected);
    assert_eq!(
        requires_map["modular-inversion-and-exponentiation"],
        expected
    );
    let mut ec_expected: Vec<String> = vec![
        "prime-field-scalar-multiplication".into(),
        "fixed-modulus-reduction".into(),
    ];
    ec_expected.sort();
    assert_eq!(
        requires_map["elliptic-curve-group-operations"],
        ec_expected
    );
    assert!(requires_map["bignum-multiplication-and-squaring"].is_empty());
    assert_eq!(
        requires_map["polynomial-and-lattice-arithmetic"],
        vec!["bignum-multiplication-and-squaring".to_string()]
    );
    let closure = at(hypergraph, &["transitive_requires"]);
    for (name, requested) in obj_at(&closure, &[]) {
        let values: Vec<String> = requested
            .as_arr()
            .map(|items| items.iter().filter_map(J::as_str).map(str::to_string).collect())
            .unwrap_or_default();
        for target in [
            "fixed-modulus-reduction",
            "certified-quotient-witness-synthesis",
        ] {
            if matches!(
                name.as_str(),
                "montgomery-arithmetic" | "elliptic-curve-group-operations"
            ) {
                assert!(values.contains(&target.to_string()), "{name} -> {target}");
            }
        }
        assert!(!values.contains(name), "capability {name} requires itself");
    }
    let mut edges: BTreeSet<(String, String)> = BTreeSet::new();
    for edge in a_at(hypergraph, &["edges"]) {
        edges.insert((
            s_at(edge, &["prerequisite"]),
            s_at(edge, &["dependent"]),
        ));
    }
    assert!(edges.contains(&(
        "fixed-modulus-reduction".into(),
        "montgomery-arithmetic".into()
    )));
    assert!(edges.contains(&(
        "certified-quotient-witness-synthesis".into(),
        "montgomery-arithmetic".into()
    )));
    assert!(edges.contains(&(
        "prime-field-scalar-multiplication".into(),
        "elliptic-curve-group-operations".into()
    )));
    assert!(edges.contains(&(
        "bignum-multiplication-and-squaring".into(),
        "polynomial-and-lattice-arithmetic".into()
    )));
    assert_eq!(edges.len(), a_at(hypergraph, &["edges"]).len());
    assert_eq!(
        i_at(hypergraph, &["counts", "declared_edges"]),
        edges.len() as i64
    );
    let capability_clusters = capability_clusters();
    for (name, row) in obj_at(hypergraph, &["leverage"]) {
        let requiring: Vec<String> = a_at(row, &["requiring_capabilities"])
            .iter()
            .filter_map(J::as_str)
            .map(str::to_string)
            .collect();
        assert!(requiring.contains(name));
        let expected_tasks: i64 = requiring
            .iter()
            .map(|member| i_at(&capability_clusters[member], &["measured", "R"]))
            .sum();
        assert_eq!(i_at(row, &["shared_leverage_tasks"]), expected_tasks);
        assert!(
            i_at(row, &["shared_leverage_distinct_operation_families"])
                >= i_at(&capability_clusters[name], &["measured", "family_spread"])
        );
        assert!(
            i_at(row, &["shared_leverage_distinct_architectures"])
                >= i_at(
                    &capability_clusters[name],
                    &["measured", "architecture_spread"]
                )
        );
    }
}

#[test]
fn hypergraph_cycle_is_refused() {
    let cyclic = J::obj(vec![
        (
            "a",
            J::obj(vec![("prerequisites", J::arr(vec![J::str("b")]))]),
        ),
        (
            "b",
            J::obj(vec![("prerequisites", J::arr(vec![J::str("a")]))]),
        ),
    ]);
    assert!(rs::prerequisite_closure(&cyclic).is_err());
    let self_loop = J::obj(vec![(
        "a",
        J::obj(vec![("prerequisites", J::arr(vec![J::str("a")]))]),
    )]);
    assert!(rs::prerequisite_closure(&self_loop).is_err());
    let payload = J::obj(vec![
        ("schema", J::str(rs::CAPABILITY_SCHEMA)),
        ("label", J::str(rs::CAPABILITY_LABEL)),
        ("unmapped", J::arr(Vec::new())),
        (
            "capabilities",
            J::obj(vec![
                (
                    "a",
                    J::obj(vec![
                        ("ops", J::arr(vec![J::str("opa")])),
                        ("prerequisites", J::arr(vec![J::str("b")])),
                        ("source", J::str("test")),
                        ("rationale", J::str("test")),
                    ]),
                ),
                (
                    "b",
                    J::obj(vec![
                        ("ops", J::arr(vec![J::str("opb")])),
                        ("prerequisites", J::arr(vec![J::str("a")])),
                        ("source", J::str("test")),
                        ("rationale", J::str("test")),
                    ]),
                ),
            ]),
        ),
    ]);
    let tmp = TempDir::new("rs-cycle");
    let path = tmp.path().join("capabilities.json");
    fs::write(&path, payload.dumps_canonical(false)).unwrap();
    assert!(rs::load_capabilities(&path).is_err());
}

#[test]
fn hypergraph_capability_with_no_prerequisites() {
    let schedule = schedule();
    let hypergraph = at(schedule, &["capability_hypergraph"]);
    assert!(at(hypergraph, &["requires", "bignum-multiplication-and-squaring"])
        .as_arr()
        .unwrap_or(&[])
        .is_empty());
    let without: Vec<String> = a_at(
        hypergraph,
        &["counts", "capabilities_without_prerequisites"],
    )
    .iter()
    .filter_map(J::as_str)
    .map(str::to_string)
    .collect();
    assert!(without.contains(&"bignum-multiplication-and-squaring".to_string()));
    let bignum = at(
        hypergraph,
        &["leverage", "bignum-multiplication-and-squaring"],
    );
    assert_eq!(
        a_at(bignum, &["transitive_dependents"])
            .iter()
            .filter_map(J::as_str)
            .map(str::to_string)
            .collect::<Vec<_>>(),
        vec!["polynomial-and-lattice-arithmetic".to_string()]
    );
    let clusters = capability_clusters();
    assert_eq!(
        i_at(bignum, &["shared_leverage_tasks"]),
        i_at(
            &clusters["bignum-multiplication-and-squaring"],
            &["measured", "R"]
        ) + i_at(
            &clusters["polynomial-and-lattice-arithmetic"],
            &["measured", "R"]
        )
    );
    for (name, _) in a_at(schedule, &["capability_clusters"])
        .iter()
        .map(|cluster| (s_at(cluster, &["cluster"]), cluster))
    {
        assert!(
            obj_at(hypergraph, &["requires"])
                .iter()
                .any(|(key, _)| *key == name),
            "capability {name} absent from requires"
        );
    }
}

#[test]
fn primary_ranking_is_preserved_and_labelled() {
    let schedule = schedule();
    let hypergraph = at(schedule, &["capability_hypergraph"]);
    let mut clusters: Vec<&J> = a_at(schedule, &["capability_clusters"]).iter().collect();
    clusters.sort_by_key(|item| i_at(item, &["rank"]));
    let existing: Vec<String> = clusters
        .iter()
        .map(|cluster| s_at(cluster, &["cluster"]))
        .collect();
    let primary = at(hypergraph, &["rankings", "primary"]);
    assert_eq!(
        s_at(primary, &["label"]),
        "existing primary ranking (score S), unchanged"
    );
    let primary_entries = a_at(primary, &["entries"]);
    assert_eq!(
        primary_entries
            .iter()
            .map(|entry| s_at(entry, &["capability"]))
            .collect::<Vec<_>>(),
        existing
    );
    assert_eq!(
        primary_entries
            .iter()
            .map(|entry| i_at(entry, &["rank"]))
            .collect::<Vec<_>>(),
        (1..=existing.len() as i64).collect::<Vec<_>>()
    );
    let leverage_order: Vec<String> = a_at(
        hypergraph,
        &["rankings", "shared_leverage", "entries"],
    )
    .iter()
    .map(|entry| s_at(entry, &["capability"]))
    .collect();
    assert_ne!(leverage_order, existing);
    let mut sorted_leverage = leverage_order.clone();
    sorted_leverage.sort();
    let mut sorted_existing = existing.clone();
    sorted_existing.sort();
    assert_eq!(sorted_leverage, sorted_existing);
    let scores: Vec<f64> = clusters
        .iter()
        .map(|cluster| cluster.get("score").and_then(J::as_f64).unwrap_or(0.0))
        .collect();
    let mut sorted_scores = scores.clone();
    sorted_scores.sort_by(|a, b| b.partial_cmp(a).unwrap());
    assert_eq!(scores, sorted_scores);
    assert_eq!(
        s_at(hypergraph, &["top_shared_leverage"]),
        "certified-quotient-witness-synthesis"
    );
    assert_eq!(
        s_at(
            a_at(hypergraph, &["rankings", "primary_count", "entries"])
                .first()
                .expect("primary count entry"),
            &["capability"]
        ),
        "elliptic-curve-group-operations"
    );
}

fn refusal_records(graph: &J) -> Vec<&J> {
    a_at(graph, &["refusals"]).iter().collect()
}

#[test]
fn refusal_graph_is_deterministic() {
    let first = build_refusal_graph_with(None);
    let second = build_refusal_graph_with(None);
    assert_eq!(rs::canonical_json(&first), rs::canonical_json(&second));
    assert!(b_at(&first, &["declared_not_measured"]));
    assert!(b_at(&first, &["diagnostics_only"]));
}

#[test]
fn unknown_stage_or_reason_is_unmapped_with_reason() {
    let graph = build_refusal_graph_with(Some(vec![J::obj(vec![
        ("task", J::str("arm.unknown.TASK_CORRECT")),
        ("stage", J::str("parse")),
        ("reason", J::str("an unclassified parse refusal")),
    ])]));
    let records = refusal_records(&graph);
    assert_eq!(s_at(&records[0].clone(), &["capability"]), "unmapped");
    assert!(at(&records[0].clone(), &["reason_pattern"]).is_null());
    assert_eq!(i_at(&graph, &["counts", "unmapped_refusals"]), 1);
    let unmapped = a_at(&graph, &["unmapped_refusals"]);
    assert_eq!(unmapped.len(), 1);
    assert!(!s_at(&unmapped[0].clone(), &["why"]).trim().is_empty());
    assert_eq!(
        s_at(&unmapped[0].clone(), &["task"]),
        "arm.unknown.TASK_CORRECT"
    );
}

#[test]
fn registry_undeclared_operation_is_unmapped() {
    let task = "x86.bignum_copy_row_from_table.BIGNUM_COPY_ROW_FROM_TABLE_CORRECT";
    let graph = build_refusal_graph_with(Some(vec![J::obj(vec![
        ("task", J::str(task)),
        ("stage", J::str("registry")),
        (
            "reason",
            J::str(&format!("not a bignum add/sub task: {task}")),
        ),
    ])]));
    let records = refusal_records(&graph);
    assert_eq!(s_at(&records[0].clone(), &["capability"]), "unmapped");
    let why = s_at(&a_at(&graph, &["unmapped_refusals"])[0], &["why"]);
    assert!(why.contains("not declared"), "{why}");
    assert!(why.contains("copy"), "{why}");
}

#[test]
fn all_twelve_refusals_accounted_exactly_once() {
    let schedule = schedule();
    let _ = schedule;
    let sealed = parse_j_file(&repo().join(rs::DEFAULT_SEALED_REFUSALS));
    let sealed_tasks: Vec<String> = a_at(&sealed, &["tasks"])
        .iter()
        .map(|entry| s_at(entry, &["task"]))
        .collect();
    let graph = build_refusal_graph_with(None);
    let graph_tasks: Vec<String> = refusal_records(&graph)
        .iter()
        .map(|record| s_at(record, &["task"]))
        .collect();
    let expected = sealed_tasks.len() as i64;
    assert!(expected > 0);
    assert_eq!(graph_tasks.len() as i64, expected);
    assert_eq!(
        graph_tasks.iter().cloned().collect::<BTreeSet<_>>().len() as i64,
        expected
    );
    assert_eq!(
        graph_tasks.into_iter().collect::<BTreeSet<_>>(),
        sealed_tasks.into_iter().collect::<BTreeSet<_>>()
    );
    let counts = at(&graph, &["counts"]);
    assert_eq!(i_at(counts, &["sealed_refusals"]), expected);
    assert_eq!(i_at(counts, &["distinct_refusal_tasks"]), expected);
    assert_eq!(
        i_at(counts, &["mapped_refusals"]) + i_at(counts, &["unmapped_refusals"]),
        expected
    );
    assert!(b_at(counts, &["refusals_accounted_exactly_once"]));
}

#[test]
fn counts_reconcile_with_scheduler() {
    let schedule = schedule();
    let graph = build_refusal_graph_with(None);
    let counts = at(&graph, &["counts"]);
    let rows = coverage_rows();
    let expected_unsupported = unsupported_rows(&rows).len() as i64;
    assert_eq!(
        i_at(counts, &["scheduler_unsupported"]),
        i_at(schedule, &["counts", "unsupported"])
    );
    assert_eq!(i_at(counts, &["scheduler_unsupported"]), expected_unsupported);
    assert_eq!(
        i_at(counts, &["capability_mapped_tasks"]),
        i_at(schedule, &["capability_map", "mapped_tasks"])
    );
    assert_eq!(
        i_at(counts, &["capability_unmapped_tasks"]),
        i_at(schedule, &["capability_map", "unmapped_tasks"])
    );
    assert_eq!(
        i_at(counts, &["capability_mapped_tasks"])
            + i_at(counts, &["capability_unmapped_tasks"]),
        i_at(counts, &["scheduler_unsupported"])
    );
    assert!(b_at(counts, &["reconciles_to_scheduler_unsupported"]));
    let capability_clusters = capability_clusters();
    let leverage = at(schedule, &["capability_hypergraph", "leverage"]);
    for gap in a_at(&graph, &["capability_gaps"]) {
        let name = s_at(gap, &["capability"]);
        assert_eq!(
            i_at(gap, &["declared_unsupported_tasks_unlocked"]),
            i_at(&capability_clusters[&name], &["measured", "R"])
        );
        assert_eq!(
            i_at(gap, &["declared_shared_leverage_tasks"]),
            i_at(&leverage, &[name.as_str(), "shared_leverage_tasks"])
        );
        assert_eq!(
            i_at(gap, &["sealed_refusal_count"]),
            a_at(gap, &["sealed_refusals"]).len() as i64
        );
        assert_eq!(s_at(gap, &["label"]), "declared_not_measured");
    }
}

#[test]
fn expected_capability_assignments() {
    let graph = build_refusal_graph_with(None);
    let by_task: BTreeMap<String, &J> = refusal_records(&graph)
        .into_iter()
        .map(|record| (s_at(record, &["task"]), record))
        .collect();
    let expected: BTreeMap<&str, &str> = [
        (
            "x86.bignum_cdiv.BIGNUM_CDIV_CORRECT",
            "certified-quotient-witness-synthesis",
        ),
        (
            "x86.bignum_cmod.BIGNUM_CMOD_CORRECT",
            "certified-quotient-witness-synthesis",
        ),
        (
            "x86.bignum_cmnegadd.BIGNUM_CMNEGADD_CORRECT",
            "constant-time-conditional-arithmetic",
        ),
        (
            "x86.bignum_modexp.BIGNUM_MODEXP_CORRECT",
            "modular-inversion-and-exponentiation",
        ),
        (
            "x86.bignum_kmul_16_32.BIGNUM_KMUL_16_32_CORRECT",
            "bignum-multiplication-and-squaring",
        ),
        (
            "x86.bignum_montredc.BIGNUM_MONTREDC_CORRECT",
            "montgomery-arithmetic",
        ),
        (
            "arm.bignum_amontredc.BIGNUM_AMONTREDC_CORRECT",
            "montgomery-arithmetic",
        ),
        (
            "arm.bignum_cdiv_exact.BIGNUM_CDIV_EXACT_CORRECT",
            "certified-quotient-witness-synthesis",
        ),
        (
            "arm.bignum_divmod10.BIGNUM_DIVMOD10_CORRECT",
            "certified-quotient-witness-synthesis",
        ),
        (
            "arm.bignum_ksqr_16_32.BIGNUM_KSQR_16_32_CORRECT",
            "bignum-multiplication-and-squaring",
        ),
        (
            "arm.bignum_montifier.BIGNUM_MONTIFIER_CORRECT",
            "montgomery-arithmetic",
        ),
        (
            "arm.bignum_muladd10.BIGNUM_MULADD10_CORRECT",
            "bignum-multiplication-and-squaring",
        ),
    ]
    .into_iter()
    .collect();
    assert_eq!(
        by_task.keys().cloned().collect::<BTreeSet<_>>(),
        expected.keys().map(|k| k.to_string()).collect::<BTreeSet<_>>()
    );
    for (task, capability) in expected {
        let record = by_task[task];
        assert_eq!(s_at(record, &["capability"]), capability, "{task}");
        assert!(b_at(record, &["declared_not_measured"]), "{task}");
    }
}

#[test]
fn lifecycle_boundary_is_recorded() {
    let graph = build_refusal_graph_with(None);
    let boundary = at(&graph, &["lifecycle_boundary"]);
    assert!(b_at(boundary, &["not_a_second_admission_authority"]));
    assert!(b_at(
        boundary,
        &["must_not_be_connected_as_a_competing_source"]
    ));
    assert!(s_at(boundary, &["production_admission"]).contains("tools/evidence_dimensions.py"));
    assert!(s_at(boundary, &["role"]).contains("development model"));
}

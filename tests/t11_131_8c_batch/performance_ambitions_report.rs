//! Ported `tests/test_performance_ambitions_report.py` (T11.131.8c).
//!
//! Verifies the native performance-ambitions report reconstruction, CLI
//! check/drift behaviour, target mapping, honesty fields and provenance from
//! committed inputs only. No network, benchmark run or Python runtime.

use std::fs;

use tekmerion::tools::measurement_util::PValue;
use tekmerion::tools::performance_ambitions_report as par;

use crate::support::*;

const EXPECTED_TARGETS: &[(&str, &str, f64, f64)] = &[
    ("kernel_startup", "speedup", 10.0, 100.0),
    ("exact_certificate", "speedup", 3.0, 30.0),
    ("relationship_discovery", "speedup", 3.0, 20.0),
    ("peak_memory", "memory_reduction", 50.0, 90.0),
    ("end_to_end_sealed", "speedup", 5.0, 20.0),
    ("multi_task_throughput", "speedup", 4.0, 32.0),
];

const REQUIRED_FAMILIES: &[&str] = &[
    "Markowitz",
    "Bareiss",
    "Dixon p-adic",
    "Wiedemann",
    "LinBox / FLINT / GMP / M4RI",
    "equality saturation",
    "Verified computation",
];

const REQUIRED_PROVENANCE: &[&str] = &[
    "TODO.md",
    "research/receipts/xcii721-sealed-check-profile.json",
    "research/receipts/xcii722-sealed-clean-image-fork-server.md",
    "research/receipts/xcii723-bounded-parallel-sealed-batch.md",
    "research/receipts/xcii729-width-generic-instantiation.json",
    "research/receipts/xcii730-native-arith-certificate-check.md",
    "research/receipts/xcii733-sparse-linear-benchmark.json",
    "research/receipts/xcii734-incremental-dsfb-benchmark.json",
    "research/receipts/xcii735-sealed-performance-gate-report.json",
    "research/axis-a/proof-consultations.jsonl",
];

fn build_document() -> (PValue, String) {
    par::build_document(&repo_root()).expect("performance ambitions document builds")
}

fn find_metric<'a>(doc: &'a PValue, name: &str) -> &'a PValue {
    pv_arr(doc, &["metrics"])
        .iter()
        .find(|metric| metric.get_str("metric") == Some(name))
        .unwrap_or_else(|| panic!("missing metric {name}"))
}

fn find_obs<'a>(metric: &'a PValue, id: &str) -> &'a PValue {
    pv_arr(metric, &["observations"])
        .iter()
        .find(|obs| obs.get_str("id") == Some(id))
        .unwrap_or_else(|| panic!("missing observation {id}"))
}

fn assert_close(actual: f64, expected: f64, tolerance: f64) {
    assert!(
        (actual - expected).abs() < tolerance,
        "expected {expected}, got {actual}"
    );
}

#[test]
fn test_report_regenerates_byte_for_byte() {
    let (document, markdown) = build_document();
    let json_text = format!("{}\n", document.dumps_pretty(2, true, true));
    let committed_json = fs::read_to_string(repo_root().join(par::DEFAULT_JSON_REL)).unwrap();
    let committed_md = fs::read_to_string(repo_root().join(par::DEFAULT_MD_REL)).unwrap();
    assert_eq!(committed_json, json_text);
    assert_eq!(committed_md, markdown);
}

#[test]
fn test_check_cli_passes_on_committed_outputs() {
    let root = repo_root();
    let run = run_bin(
        "performance_ambitions_report",
        &[
            "--root".to_string(),
            root.to_string_lossy().into_owned(),
            "--check".to_string(),
        ],
    );
    assert_eq!(run.code, 0, "{}", run.combined());
    assert!(run.stdout.contains("check=ok"), "{}", run.stdout);
}

#[test]
fn test_check_cli_fails_on_drift() {
    let tmp = TempDir::new("par-drift");
    let bad_json = write_text(tmp.path(), "bad.json", "{}\n");
    let bad_md = write_text(tmp.path(), "bad.md", "drift\n");
    let root = repo_root();
    let run = run_bin(
        "performance_ambitions_report",
        &[
            "--root".to_string(),
            root.to_string_lossy().into_owned(),
            "--check".to_string(),
            "--out-json".to_string(),
            bad_json.to_string_lossy().into_owned(),
            "--out-md".to_string(),
            bad_md.to_string_lossy().into_owned(),
        ],
    );
    assert_eq!(run.code, 1, "{}", run.combined());
    assert!(run.stderr.contains("drift"), "{}", run.stderr);
}

#[test]
fn test_targets_match_todo_line() {
    let (document, _) = build_document();
    let targets = pv_path(&document, &["targets_source", "targets"]);
    let entries = targets.as_obj().expect("targets object");
    assert_eq!(entries.len(), EXPECTED_TARGETS.len());
    for (key, kind, initial, stretch) in EXPECTED_TARGETS {
        let entry = targets
            .get(key)
            .unwrap_or_else(|| panic!("missing target {key}"));
        assert_eq!(entry.get_str("kind"), Some(*kind));
        if *kind == "speedup" {
            assert_close(entry.get_f64("initial").unwrap(), *initial, 1e-12);
            assert_close(entry.get_f64("stretch").unwrap(), *stretch, 1e-12);
        } else {
            assert_close(entry.get_f64("initial_percent").unwrap(), *initial, 1e-12);
            assert_close(entry.get_f64("stretch_percent").unwrap(), *stretch, 1e-12);
            assert_close(
                entry.get_f64("initial_fraction").unwrap(),
                initial / 100.0,
                1e-12,
            );
            assert_close(
                entry.get_f64("stretch_fraction").unwrap(),
                stretch / 100.0,
                1e-12,
            );
        }
    }
}

#[test]
fn test_all_six_metrics_present_with_status_and_scope() {
    let (document, _) = build_document();
    let metrics = pv_arr(&document, &["metrics"]);
    assert_eq!(metrics.len(), EXPECTED_TARGETS.len());
    let allowed = [
        "achieved_stretch",
        "achieved_initial",
        "gap",
        "null",
        "unmeasured",
        "blocked",
    ];
    for (name, _, _, _) in EXPECTED_TARGETS {
        let metric = find_metric(&document, name);
        let observations = pv_arr(metric, &["observations"]);
        assert!(
            !observations.is_empty(),
            "metric {name} has no observations"
        );
        let summary = pv_path(metric, &["summary"]);
        for field in [
            "status_best_like_for_like",
            "status_best_any_scope",
            "initial_met_like_for_like",
            "stretch_met_like_for_like",
            "initial_met_any_scope",
            "stretch_met_any_scope",
            "status_by_workload_class",
        ] {
            assert!(
                summary.get(field).is_some(),
                "metric {name} summary missing {field}"
            );
        }
        for observation in observations {
            let status = observation.get_str("status").unwrap();
            assert!(
                allowed.contains(&status),
                "metric {name} observation status {status}"
            );
            let scope = observation.get("scope").unwrap();
            assert!(scope.get("like_for_like").is_some());
            assert!(scope.get("qualifier").is_some());
            let workload = observation.get_str("workload_class").unwrap_or("");
            assert!(!workload.is_empty());
            for side in ["baseline", "current"] {
                let point = observation.get(side).unwrap();
                if point.is_null() {
                    continue;
                }
                let source = point.get_str("source").unwrap_or("");
                assert!(!source.is_empty());
                let source_path = source.split_once('#').map(|(p, _)| p).unwrap_or(source);
                assert!(
                    repo_root().join(source_path).is_file(),
                    "missing source {source_path}"
                );
                let value = point.get("value").and_then(PValue::as_f64);
                assert!(value.is_some(), "value not numeric in {source}");
                assert!(value.unwrap() > 0.0, "value not positive in {source}");
            }
        }
    }
}

#[test]
fn test_provenance_matches_committed_files() {
    let (document, _) = build_document();
    let mut seen = Vec::new();
    for item in pv_arr(&document, &["provenance"]) {
        let rel = item.get_str("path").unwrap();
        let path = repo_root().join(rel);
        assert!(path.is_file(), "missing provenance file {rel}");
        assert_eq!(item.get_str("sha256").unwrap(), sha256_file(&path), "{rel}");
        assert_eq!(
            item.get_i64("bytes").unwrap(),
            fs::metadata(&path).unwrap().len() as i64,
            "{rel}"
        );
        seen.push(rel.to_string());
    }
    for required in REQUIRED_PROVENANCE {
        assert!(
            seen.iter().any(|path| path == required),
            "missing required provenance {required}"
        );
    }
}

#[test]
fn test_kernel_startup_honesty() {
    let (document, _) = build_document();
    let metric = find_metric(&document, "kernel_startup");
    let summary = pv_path(metric, &["summary"]);
    assert!(!pv_bool(summary, &["initial_met_like_for_like"]));
    assert!(!pv_bool(summary, &["stretch_met_any_scope"]));
    let arm = find_obs(
        metric,
        "xcii721_dev_vs_xcii722_sealed_clean_arm_parent_init",
    );
    assert!(!pv_bool(arm, &["scope", "like_for_like"]));
    assert_eq!(pv_str(arm, &["status"]), "achieved_initial");
    assert_close(
        pv_f64(arm, &["speedup_ratio"]),
        639.5797739028931 / 32.33155,
        1e-4,
    );
    let single = find_obs(metric, "xcii722_single_cold_vs_warm_capture_arm");
    assert!(pv_bool(single, &["scope", "like_for_like"]));
    assert_eq!(pv_str(single, &["status"]), "gap");
    assert!(pv_bool(single, &["extra", "honest_null_single_obligation"]));
}

#[test]
fn test_exact_certificate_scope_split() {
    let (document, _) = build_document();
    let metric = find_metric(&document, "exact_certificate");
    let summary = pv_path(metric, &["summary"]);
    assert!(pv_bool(summary, &["initial_met_like_for_like"]));
    assert!(pv_bool(summary, &["stretch_met_like_for_like"]));
    assert_eq!(
        pv_str(summary, &["status_by_workload_class", "committed_fixture"]),
        "achieved_initial"
    );
    assert_eq!(
        pv_str(summary, &["status_by_workload_class", "synthetic_stress"]),
        "achieved_stretch"
    );
    let mont = find_obs(metric, "xcii733_montmul_n4_auto_vs_legacy");
    assert_eq!(pv_str(mont, &["status"]), "achieved_initial");
    assert_close(pv_f64(mont, &["baseline", "value"]), 18.674557, 1e-6);
    assert_close(pv_f64(mont, &["current", "value"]), 1.073297, 1e-6);
    assert_close(pv_f64(mont, &["speedup_ratio"]), 18.674557 / 1.073297, 1e-4);
    let markowitz = find_obs(metric, "xcii733_fold4_markowitz_vs_legacy");
    assert_eq!(pv_str(markowitz, &["status"]), "achieved_initial");
    assert!(pv_f64(markowitz, &["speedup_ratio"]) < 30.0);
    let checker = find_obs(
        metric,
        "xcii730_native_verify_vs_existing_reconstruction_check",
    );
    assert!(!pv_bool(checker, &["scope", "like_for_like"]));
    assert_eq!(pv_str(checker, &["status"]), "gap");
    assert!(pv_f64(checker, &["speedup_ratio"]) < 1.0);
}

#[test]
fn test_relationship_discovery_gap_and_initial() {
    let (document, _) = build_document();
    let metric = find_metric(&document, "relationship_discovery");
    let summary = pv_path(metric, &["summary"]);
    assert!(pv_bool(summary, &["initial_met_like_for_like"]));
    assert!(!pv_bool(summary, &["stretch_met_like_for_like"]));
    assert_eq!(
        pv_str(
            find_obs(
                metric,
                "xcii734_fold4_missing_terminal_incremental_vs_full_recompute"
            ),
            &["status"]
        ),
        "gap"
    );
    assert_eq!(
        pv_str(
            find_obs(
                metric,
                "xcii734_montmul_n4_missing_net_top12_incremental_vs_full_recompute"
            ),
            &["status"]
        ),
        "achieved_initial"
    );
    assert_close(
        pv_f64(
            find_obs(metric, "xcii735_warm_median_incremental_vs_full_recompute"),
            &["speedup_ratio"],
        ),
        9.798035,
        1e-6,
    );
    assert_eq!(
        pv_i64(
            find_obs(metric, "xcii735_paired_fresh_process_median_speedup"),
            &["baseline", "samples"]
        ),
        11
    );
}

#[test]
fn test_peak_memory_no_target_met() {
    let (document, _) = build_document();
    let metric = find_metric(&document, "peak_memory");
    let summary = pv_path(metric, &["summary"]);
    assert!(!pv_bool(summary, &["initial_met_any_scope"]));
    assert!(!pv_bool(summary, &["stretch_met_any_scope"]));
    assert_eq!(pv_str(summary, &["status_best_like_for_like"]), "gap");
    let cold = find_obs(metric, "xcii735_cold_incremental_vs_full_recompute_rss");
    assert!(pv_bool(cold, &["scope", "like_for_like"]));
    assert_eq!(pv_str(cold, &["status"]), "gap");
    assert_close(
        pv_f64(cold, &["reduction_fraction"]),
        (4768.0 - 4292.0) / 4768.0,
        1e-6,
    );
    assert_eq!(pv_i64(cold, &["baseline", "value"]), 4768);
    assert_eq!(pv_i64(cold, &["current", "value"]), 4292);
}

#[test]
fn test_end_to_end_sealed_and_multi_task() {
    let (document, _) = build_document();
    let e2e = find_metric(&document, "end_to_end_sealed");
    assert!(!pv_bool(
        pv_path(e2e, &["summary"]),
        &["initial_met_like_for_like"]
    ));
    assert!(!pv_bool(
        pv_path(e2e, &["summary"]),
        &["stretch_met_any_scope"]
    ));
    let cross = find_obs(
        e2e,
        "xcii721_dev_outer_capture_vs_xcii722_sealed_clean_cold_capture",
    );
    assert!(!pv_bool(cross, &["scope", "like_for_like"]));
    assert_eq!(pv_str(cross, &["status"]), "achieved_initial");
    assert_close(pv_f64(cross, &["speedup_ratio"]), 656.391 / 36.044, 1e-4);
    let matched = find_obs(e2e, "xcii722_single_obligation_warm_vs_cold_total");
    assert!(pv_bool(matched, &["scope", "like_for_like"]));
    assert_eq!(pv_str(matched, &["status"]), "gap");
    assert!(pv_bool(
        matched,
        &["extra", "honest_null_single_obligation"]
    ));

    let multi = find_metric(&document, "multi_task_throughput");
    assert!(!pv_bool(
        pv_path(multi, &["summary"]),
        &["initial_met_like_for_like"]
    ));
    assert!(!pv_bool(
        pv_path(multi, &["summary"]),
        &["stretch_met_any_scope"]
    ));
    let demo = find_obs(multi, "xcii723_decode_batch_serial_vs_parallel");
    assert_eq!(pv_str(demo, &["status"]), "gap");
    assert_close(pv_f64(demo, &["speedup_ratio"]), 3.837, 1e-6);
    assert!(pv_f64(demo, &["speedup_ratio"]) < 4.0);
    assert_eq!(pv_i64(demo, &["extra", "job_count"]), 8);
    assert_eq!(pv_i64(demo, &["extra", "max_workers"]), 4);
}

#[test]
fn test_literature_baselines_never_claim_import_or_external_performance() {
    let (document, _) = build_document();
    let rows = pv_arr(&document, &["algorithm_and_literature_baselines"]);
    let families: Vec<&str> = rows
        .iter()
        .map(|row| row.get_str("family").unwrap_or(""))
        .collect();
    for required in REQUIRED_FAMILIES {
        let needle = required.to_lowercase();
        assert!(
            families
                .iter()
                .any(|family| family.to_lowercase().contains(&needle)),
            "missing family {required}"
        );
    }
    for row in rows {
        let family = row.get_str("family").unwrap_or("");
        assert_eq!(
            row.get_bool("external_code_imported"),
            Some(false),
            "{family}"
        );
        assert_eq!(
            row.get_bool("external_performance_claimed"),
            Some(false),
            "{family}"
        );
        for evidence in pv_arr(row, &["measured_evidence"]) {
            let rel = evidence.as_str().unwrap();
            assert!(repo_root().join(rel).is_file(), "missing evidence {rel}");
        }
    }
}

#[test]
fn test_no_untraceable_measurement_values() {
    let (document, _) = build_document();
    for metric in pv_arr(&document, &["metrics"]) {
        for observation in pv_arr(metric, &["observations"]) {
            for side in ["baseline", "current"] {
                let point = observation.get(side).unwrap();
                if point.is_null() {
                    continue;
                }
                let source = point.get_str("source").unwrap_or("");
                let source_path = source.split_once('#').map(|(p, _)| p).unwrap_or(source);
                assert!(
                    source_path.starts_with("research/"),
                    "source not under research/: {source}"
                );
                assert!(
                    repo_root().join(source_path).is_file(),
                    "missing source {source_path}"
                );
            }
        }
    }
    let first_limit = pv_arr(&document, &["limits"])[0].as_str().unwrap();
    assert!(first_limit.starts_with("Aggregates existing committed measurements only"));
}

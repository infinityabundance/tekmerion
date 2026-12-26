//! T11.124.13 tests: multiplier integration ledger, anchored completed-run
//! ladder, committed 898/898 tracking and missing-input refusal. Native Rust
//! only.

use std::fs;
use std::path::PathBuf;
use std::process::Command;

use tekmerion::tools::json::{self, Json};
use tekmerion::tools::memory_reduction_ledger as mrl;
use tekmerion::tools::schema_validate;

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn validate_report(report: &Json) {
    schema_validate::validate_file(
        &repo_root().join("schemas/tekmerion.memory-reduction-ledger.v1.json"),
        report,
    )
    .expect("report matches schema");
}

#[test]
fn integration_ledger_maps_all_multipliers_and_validates_referenced_paths() {
    let report = mrl::build_report(&repo_root()).expect("report");
    validate_report(&report);
    assert_eq!(report.get_str("schema"), Some(mrl::SCHEMA));
    assert!(report
        .get_str("priority_policy")
        .unwrap_or("")
        .contains("outrank standalone prototypes"));
    let mechanisms = report.get_array("mechanisms").expect("mechanisms");
    assert_eq!(mechanisms.len(), 9);
    let names: Vec<&str> = mechanisms
        .iter()
        .map(|entry| entry.get_str("mechanism").unwrap())
        .collect();
    for expected in [
        "snapshots",
        "certified_canonicalisation",
        "generalisation",
        "hash_consing",
        "liveness_analysis",
        "incremental_computation",
        "residual_directed_discovery_dsfb",
        "dependency_directed_invalidation",
        "memory_aware_planning",
    ] {
        assert!(names.contains(&expected), "missing mechanism {expected}");
    }
    for entry in mechanisms {
        assert!(!entry.get_str("status").unwrap_or("").is_empty());
        assert!(entry
            .get_array("tasks")
            .map(|v| !v.is_empty())
            .unwrap_or(false));
        let implementation = entry.get_array("implementation").unwrap();
        let evidence = entry.get_array("evidence").unwrap();
        assert!(!implementation.is_empty());
        assert!(!evidence.is_empty());
        for item in implementation.iter().chain(evidence.iter()) {
            let path = item.as_str().unwrap();
            assert!(
                repo_root().join(path).is_file(),
                "referenced path missing: {path}"
            );
        }
    }
    let snapshots = mechanisms
        .iter()
        .find(|entry| entry.get_str("mechanism") == Some("snapshots"))
        .unwrap();
    assert!(snapshots.get_str("blocker").is_some());
    let production = report.get("production_priority").unwrap();
    assert!(production
        .get_str("statement")
        .unwrap_or("")
        .contains("Production verified"));
}

#[test]
fn anchored_ladder_uses_only_completed_measured_runs_and_898_tracking_is_exact() {
    let report = mrl::build_report(&repo_root()).expect("report");
    let ladder = report.get("anchored_memory_ladder").unwrap();
    let primary = ladder.get("primary_ladder").unwrap();
    let anchor = primary.get("anchor").unwrap();
    let baseline = anchor.get_u64("baseline_bytes").unwrap();
    assert_eq!(anchor.get_str("source_path"), Some(mrl::PRIMARY_ANCHOR_REL));
    assert_eq!(baseline, 397_303_808);
    let rungs = primary.get_array("rungs").unwrap();
    let multipliers: Vec<u64> = rungs
        .iter()
        .map(|rung| rung.get_u64("multiplier").unwrap())
        .collect();
    assert_eq!(multipliers, vec![2, 5, 10, 25, 50, 100]);
    for rung in rungs {
        let multiplier = rung.get_u64("multiplier").unwrap();
        assert_eq!(rung.get_u64("bytes"), Some(baseline * multiplier));
    }
    assert_eq!(ladder.get_bool("primary_anchor_sub_gigabyte"), Some(true));

    let runs = ladder.get_array("completed_measured_runs").unwrap();
    assert_eq!(runs.len(), 9);
    for run in runs {
        assert_eq!(run.get_bool("checked"), Some(true));
        assert!(run
            .get_str("verdict_line")
            .unwrap_or("")
            .contains("status=checked"));
        assert!(run.get_u64("peak_bytes").unwrap() > 0);
        assert!(run.get_str("source_sha256").unwrap().len() == 64);
        let rel = run.get_str("source_path").unwrap();
        assert!(repo_root().join(rel).is_file());
    }

    let tracking = report.get("coverage_898_tracking").unwrap();
    let current = tracking.get("current").unwrap();
    assert_eq!(current.get_u64("total"), Some(898));
    assert_eq!(current.get_u64("accepted"), Some(283));
    assert_eq!(current.get_u64("unsupported"), Some(615));
    assert_eq!(current.get_u64("official_failure"), Some(0));
    assert_eq!(current.get_u64("superseded"), Some(0));
    assert_eq!(current.get_u64("scanned_rows"), Some(283));
    assert_eq!(current.get_u64("self_contained_rows"), Some(250));
    assert_eq!(current.get_u64("unbound_rows"), Some(33));
    assert_eq!(current.get_u64("distinct_unbound_identifiers"), Some(12));
    assert_eq!(
        current.get_u64("accepted_coverage_ppm"),
        Some(283u64 * 1_000_000 / 898)
    );
    assert_eq!(
        current.get_u64("strict_self_contained_coverage_ppm"),
        Some(250u64 * 1_000_000 / 898)
    );
    assert_eq!(current.get_bool("objective_898_of_898_met"), Some(false));
    assert_eq!(current.get_u64("remaining_unaccepted"), Some(615));
    assert_eq!(
        current.get_u64("remaining_to_strict_self_contained_898"),
        Some(648)
    );

    let first = json::encode(&report);
    let second = json::encode(&mrl::build_report(&repo_root()).expect("again"));
    assert_eq!(first, second);
}

#[test]
fn missing_inputs_and_cli_fail_closed() {
    let temp = std::env::temp_dir().join(format!(
        "tekmerion-t11-124-ledger-missing-{}",
        std::process::id()
    ));
    let _ = fs::remove_dir_all(&temp);
    fs::create_dir_all(&temp).unwrap();
    let error = mrl::build_report(&temp).unwrap_err();
    assert_eq!(error.code, "missing-input");
    let error = mrl::load_completed_runs(&temp).unwrap_err();
    assert_eq!(error.code, "missing-input");

    let bin = env!("CARGO_BIN_EXE_memory_reduction_ledger");
    let ok = Command::new(bin)
        .args(["--root", repo_root().to_str().unwrap(), "--json"])
        .output()
        .expect("run");
    assert!(
        ok.status.success(),
        "{}",
        String::from_utf8_lossy(&ok.stderr)
    );
    let parsed = json::parse(&ok.stdout).expect("parse");
    validate_report(&parsed);
    let missing = Command::new(bin)
        .args(["--root", temp.to_str().unwrap(), "--json"])
        .output()
        .expect("run missing");
    assert!(!missing.status.success());
    assert!(String::from_utf8_lossy(&missing.stderr).contains("REFUSED"));
    let _ = fs::remove_dir_all(&temp);
}

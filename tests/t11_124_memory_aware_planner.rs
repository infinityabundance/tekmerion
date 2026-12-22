//! T11.124.12 tests: information-density metrics from committed facts and the
//! exact-integer memory-aware planner with ordering, tie-break, measured vs
//! predicted provenance, assurance/missing-metric refusals and schema/CLI
//! checks. Native Rust only.

use std::fs;
use std::path::PathBuf;
use std::process::Command;

use tekmerion::tools::json::{self, Json};
use tekmerion::tools::memory_aware_planner as map;
use tekmerion::tools::schema_validate;

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn validate_report(report: &Json) {
    schema_validate::validate_file(
        &repo_root().join("schemas/tekmerion.memory-aware-planner.v1.json"),
        report,
    )
    .expect("report matches schema");
}

fn candidate(
    id: &str,
    assurance: &str,
    t: Option<u64>,
    m: Option<u64>,
    a: Option<u64>,
    s: Option<u64>,
) -> map::PlannerCandidate {
    map::PlannerCandidate {
        id: id.to_string(),
        assurance: assurance.to_string(),
        metrics: map::CandidateMetrics {
            t_intermediate_terms: t,
            m_peak_memory_bytes: m,
            a_assurance_cost: a,
            s_retained_structural_bytes: s,
        },
        provenance: map::MetricProvenanceSet::all(map::MetricProvenance::Measured),
        source: "test".to_string(),
    }
}

#[test]
fn planner_orders_by_j_and_respects_declared_weights_and_tie_break() {
    let weights = map::Weights {
        alpha: 1,
        beta: 1,
        gamma: 1,
        delta: 1,
    };
    let c1 = candidate(
        "plan_one",
        "same-assurance",
        Some(5),
        Some(100),
        Some(0),
        Some(10),
    );
    let c2 = candidate(
        "plan_two",
        "same-assurance",
        Some(4),
        Some(200),
        Some(0),
        Some(10),
    );
    let report = map::plan_candidates(&weights, &[c1.clone(), c2.clone()]).unwrap();
    assert_eq!(report.best_id(), Some("plan_one"));
    assert_eq!(report.ranking[0].score, 115);
    assert_eq!(report.ranking[1].score, 214);
    assert!(report.all_measured);
    assert!(!report.mixed_provenance);
    assert_eq!(report.ranking[0].rank, 1);
    assert_eq!(report.ranking[1].rank, 2);

    // Changing weights flips the order deterministically.
    let weighted = map::Weights {
        alpha: 200,
        beta: 1,
        gamma: 1,
        delta: 1,
    };
    let flipped = map::plan_candidates(&weighted, &[c1.clone(), c2.clone()]).unwrap();
    assert_eq!(flipped.best_id(), Some("plan_two"));
    assert_eq!(flipped.ranking[0].score, 1010);
    assert_eq!(flipped.ranking[1].score, 1110);

    // Pure tie-break with identical metrics always sorts by candidate id.
    let b = candidate("b_plan", "same", Some(1), Some(1), Some(1), Some(1));
    let a = candidate("a_plan", "same", Some(1), Some(1), Some(1), Some(1));
    let tie = map::plan_candidates(&weights, &[b, a]).unwrap();
    assert_eq!(tie.ranking[0].id, "a_plan");
    assert_eq!(tie.ranking[1].id, "b_plan");
}

#[test]
fn planner_refuses_non_identical_assurance_missing_metrics_and_bad_inputs() {
    let weights = map::Weights {
        alpha: 1,
        beta: 1,
        gamma: 1,
        delta: 1,
    };
    let good = candidate("good", "assurance-A", Some(1), Some(2), Some(3), Some(4));
    let other = candidate("other", "assurance-B", Some(1), Some(2), Some(3), Some(4));
    let error = map::plan_candidates(&weights, &[good.clone(), other]).unwrap_err();
    assert!(matches!(
        error,
        map::PlannerRefusal::NonIdenticalAssurance { .. }
    ));

    for field in ["t", "m", "a", "s"] {
        let mut missing = good.clone();
        missing.id = format!("missing_{field}");
        match field {
            "t" => missing.metrics.t_intermediate_terms = None,
            "m" => missing.metrics.m_peak_memory_bytes = None,
            "a" => missing.metrics.a_assurance_cost = None,
            "s" => missing.metrics.s_retained_structural_bytes = None,
            _ => unreachable!(),
        }
        let error = map::plan_candidates(&weights, &[good.clone(), missing]).unwrap_err();
        assert!(matches!(error, map::PlannerRefusal::MissingMetric { .. }));
    }
    assert!(matches!(
        map::plan_candidates(&weights, &[]).unwrap_err(),
        map::PlannerRefusal::EmptyCandidates
    ));
    assert!(matches!(
        map::plan_candidates(
            &weights,
            &[
                good.clone(),
                candidate("good", "assurance-A", Some(1), Some(2), Some(3), Some(4))
            ]
        )
        .unwrap_err(),
        map::PlannerRefusal::DuplicateCandidateId { .. }
    ));
    assert!(matches!(
        map::plan_candidates(
            &weights,
            &[candidate(
                "",
                "assurance-A",
                Some(1),
                Some(2),
                Some(3),
                Some(4)
            )]
        )
        .unwrap_err(),
        map::PlannerRefusal::InvalidCandidateId
    ));
    assert!(matches!(
        map::plan_candidates(
            &weights,
            &[candidate("x", "", Some(1), Some(2), Some(3), Some(4))]
        )
        .unwrap_err(),
        map::PlannerRefusal::MissingAssurance { .. }
    ));
    let huge_weight = map::Weights {
        alpha: u64::MAX,
        beta: u64::MAX,
        gamma: u64::MAX,
        delta: u64::MAX,
    };
    let huge = candidate(
        "huge",
        "assurance-A",
        Some(u64::MAX),
        Some(u64::MAX),
        Some(u64::MAX),
        Some(u64::MAX),
    );
    assert!(matches!(
        map::plan_candidates(&huge_weight, &[huge]).unwrap_err(),
        map::PlannerRefusal::ScoreOverflow { .. }
    ));
}

#[test]
fn committed_report_computes_density_and_planner_demos_from_actual_data() {
    let report = map::build_report(&repo_root()).expect("report");
    validate_report(&report);
    let density = report.get("density").unwrap();
    let workloads = density.get_array("workloads").unwrap();
    assert_eq!(workloads.len(), 5);
    let dev = workloads
        .iter()
        .find(|item| item.get_str("workload") == Some("dev_real_p384"))
        .unwrap();
    assert_eq!(dev.get_bool("checked"), Some(true));
    assert_eq!(
        dev.get_u64("peak_memory_per_completed_proof"),
        Some(105_261_768)
    );
    assert_eq!(dev.get_u64("peak_unique_nodes"), Some(42_390));
    assert_eq!(dev.get_u64("unnecessary_retained_objects"), Some(0));
    assert!(dev.get_u64("bytes_per_unique_node_ppm").unwrap() > 0);
    assert!(
        dev.get_u64("allocated_bytes_per_retained_node_ppm")
            .unwrap()
            > 0
    );
    assert!(
        dev.get_u64("memory_per_established_relationship_ppm")
            .unwrap()
            > 0
    );
    assert!(dev.get_u64("structural_sharing_ratio_ppm").unwrap() > 1_000_000);
    assert!(dev.get_u64("repeated_normalisation_work").unwrap() > 0);
    let tomont = workloads
        .iter()
        .find(|item| item.get_str("workload") == Some("tomont_p384"))
        .unwrap();
    assert_eq!(tomont.get_bool("checked"), Some(false));
    assert!(tomont
        .get("peak_memory_per_completed_proof")
        .unwrap()
        .is_null());
    assert_eq!(tomont.get_u64("repeated_normalisation_work"), Some(381));

    let ir = density.get("certificate_ir").unwrap();
    let expected_intermediate = (9u64 - 7) * 1_000_000 / 7;
    assert_eq!(
        ir.get_u64("intermediate_terms_per_final_certificate_ppm"),
        Some(expected_intermediate)
    );
    assert_eq!(ir.get_u64("nodes"), Some(9));
    assert_eq!(ir.get_u64("roots"), Some(7));
    assert_eq!(ir.get_u64("intermediate_nodes"), Some(2));
    assert!(ir.get_u64("bytes_per_unique_node_ppm").unwrap() > 0);
    assert!(ir.get_u64("allocated_bytes_per_retained_node_ppm").unwrap() > 0);

    let coverage = density.get("adjudicated_coverage").unwrap();
    assert_eq!(coverage.get_u64("total_rows"), Some(898));
    assert_eq!(coverage.get_u64("accepted_rows"), Some(279));
    assert_eq!(coverage.get_u64("self_contained_rows"), Some(246));
    assert_eq!(coverage.get_u64("unbound_rows"), Some(33));
    assert_eq!(coverage.get_u64("distinct_unbound_identifiers"), Some(12));
    assert_eq!(
        coverage.get_u64("strict_coverage_ppm"),
        Some(246u64 * 1_000_000 / 898)
    );

    let planner = report.get("planner").unwrap();
    let measured = planner.get("measured_checked_plan").unwrap();
    let ranking = measured.get_array("ranking").unwrap();
    assert_eq!(ranking.len(), 2);

    assert_eq!(
        measured.get_str("assurance"),
        Some("development-kernel-checked:P_TOMONT_REAL_P384_CORRECT")
    );
    assert_eq!(ranking[0].get_u64("rank"), Some(1));
    assert_eq!(ranking[0].get_str("id"), Some("measured:0:dev_real_p384"));
    assert_eq!(measured.get_bool("all_measured"), Some(true));
    assert_eq!(measured.get_bool("mixed_provenance"), Some(false));

    let predicted = planner
        .get("predicted_vs_measured_demo")
        .and_then(|value| value.get("plan"))
        .unwrap();
    assert_eq!(predicted.get_bool("all_measured"), Some(false));
    assert_eq!(predicted.get_bool("mixed_provenance"), Some(true));
    let predicted_ranking = predicted.get_array("ranking").unwrap();
    assert_eq!(
        predicted_ranking[0].get_str("id"),
        Some("demo_predicted_streaming_replay")
    );
    assert_eq!(
        predicted_ranking[0]
            .get("provenance")
            .and_then(|value| value.get_str("m_peak")),
        Some("predicted")
    );
    assert!(predicted_ranking[0]
        .get_str("source")
        .unwrap()
        .contains("prediction:"));

    let tie = planner.get("tie_break_demo").unwrap();
    let tie_ranking = tie.get_array("ranking").unwrap();
    assert_eq!(tie_ranking[0].get_str("id"), Some("plan_a"));
    assert_eq!(tie_ranking[1].get_str("id"), Some("plan_b"));

    let refusals = planner.get("refusal_demos").unwrap();
    assert_eq!(
        refusals
            .get("non_identical_assurance")
            .and_then(|value| value.get_str("code")),
        Some("non-identical-assurance")
    );
    assert_eq!(
        refusals
            .get("missing_metric")
            .and_then(|value| value.get_str("code")),
        Some("missing-metric")
    );
    assert_eq!(
        refusals
            .get("empty_candidates")
            .and_then(|value| value.get_str("code")),
        Some("empty-candidates")
    );

    let first = json::encode(&report);
    let second = json::encode(&map::build_report(&repo_root()).expect("again"));
    assert_eq!(first, second);
}

#[test]
fn missing_inputs_and_cli_fail_closed() {
    let temp = std::env::temp_dir().join(format!(
        "tekmerion-t11-124-planner-missing-{}",
        std::process::id()
    ));
    let _ = fs::remove_dir_all(&temp);
    fs::create_dir_all(&temp).unwrap();
    let error = map::build_report(&temp).unwrap_err();
    assert_eq!(error.code, "missing-input");
    let bin = env!("CARGO_BIN_EXE_memory_aware_planner");
    let ok = Command::new(bin)
        .args(["--root", repo_root().to_str().unwrap(), "--json"])
        .output()
        .expect("run");
    assert!(ok.status.success());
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

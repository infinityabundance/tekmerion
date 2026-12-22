//! T11.127.10/.11 tests: four-class liveness invariant, frontier formula,
//! repeated-run invariance, memory-aware schedule peak reduction, permanent
//! amplification metrics from committed data, regression gate and schemas.

use std::path::PathBuf;
use std::process::Command;

use tekmerion::tools::amplification_metrics as amp;
use tekmerion::tools::json::{self, Json};
use tekmerion::tools::memory_efficiency::liveness;
use tekmerion::tools::schema_validate;

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn validate_liveness(report: &Json) {
    schema_validate::validate_file(
        &repo_root().join("schemas/tekmerion.liveness-invariant.v1.json"),
        report,
    )
    .expect("liveness report validates");
}

fn validate_amplification(report: &Json) {
    schema_validate::validate_file(
        &repo_root().join("schemas/tekmerion.amplification-metrics.v1.json"),
        report,
    )
    .expect("amplification report validates");
}

#[test]
fn liveness_invariant_holds_across_graphs_and_repeated_runs() {
    let graphs = [
        ("chain", liveness::DepGraph::chain(8, 16).unwrap()),
        ("diamond", liveness::DepGraph::diamond(16).unwrap()),
        ("balanced", liveness::DepGraph::balanced_tree(3, 8).unwrap()),
        (
            "unbalanced",
            liveness::DepGraph::unbalanced_branch_pair(1, 8, 4, 16).unwrap(),
        ),
    ];
    for (name, graph) in graphs {
        let order = graph.declaration_order().unwrap();
        let classes = liveness::classify_structural(&graph);
        let report = liveness::check_liveness_invariants(&graph, &order, &classes)
            .unwrap_or_else(|error| panic!("{name}: {}", error.message));
        assert!(
            report.all_invariants_hold,
            "{name}: {:?}",
            report.invariant_checks
        );
        assert!(report.formula_peak_matches, "{name}");
        assert!(report.peak_step_matches, "{name}");
        assert!(report.frontier_formula_matches, "{name}");
        assert!(report.frontier_min_matches, "{name}");
        assert!(report.replay_peak_matches, "{name}");
        assert_eq!(report.formula_peak_bytes, report.peak_live_bytes);
        assert_eq!(report.speculative_retained_final, 0);
        let check_names: Vec<&str> = report
            .invariant_checks
            .iter()
            .map(|check| check.name)
            .collect();
        for expected in [
            "dependency_order_preserved",
            "live_dependency_frontier_formula",
            "replay_frontier_formula",
            "live_set_class_partition",
            "foundational_immutable_accounted",
            "speculative_state_reclaimed",
            "outputs_not_speculative",
            "replay_streaming_matches",
        ] {
            assert!(
                check_names.contains(&expected),
                "{name}: missing {expected}"
            );
        }
        let repeated = liveness::repeated_run_invariance(&graph, &order, &classes, 8).unwrap();
        assert_eq!(repeated.repeats, 8);
        assert_eq!(repeated.distinct_digests, 1);
        assert!(repeated.invariant);
    }
    // A classification that puts an output in speculative state must fail.
    let graph = liveness::DepGraph::diamond(8).unwrap();
    let order = graph.declaration_order().unwrap();
    let mut classes = liveness::classify_structural(&graph);
    for output in &graph.outputs {
        classes[*output] = liveness::StateClass::Speculative;
    }
    let report = liveness::check_liveness_invariants(&graph, &order, &classes).unwrap();
    assert!(!report.all_invariants_hold);
    assert!(!report.outputs_not_speculative);
    // Wrong class-vector length is refused.
    assert!(liveness::check_liveness_invariants(&graph, &order, &classes[..1]).is_err());
}

#[test]
fn schedule_comparison_reduces_peak_and_report_is_deterministic() {
    let report = liveness::build_liveness_invariant_report().expect("report");
    validate_liveness(&report);
    let second = liveness::build_liveness_invariant_report().expect("report again");
    assert_eq!(json::encode(&report), json::encode(&second));

    let fixture = report.get("four_class_fixture").expect("fixture");
    assert_eq!(fixture.get_u64("nodes"), Some(6));
    assert_eq!(fixture.get_u64("total_allocated_bytes"), Some(104));
    assert_eq!(
        fixture
            .get("report")
            .and_then(|report| report.get_bool("all_invariants_hold")),
        Some(true)
    );
    let class_totals = fixture.get("class_totals").unwrap();
    assert_eq!(class_totals.get_u64("foundational_immutable"), Some(8));
    assert_eq!(class_totals.get_u64("established_task"), Some(56));
    assert_eq!(class_totals.get_u64("speculative"), Some(32));
    assert_eq!(class_totals.get_u64("replay_frontier"), Some(8));
    let repeated = fixture.get("repeated").unwrap();
    assert_eq!(repeated.get_u64("repeats"), Some(8));
    assert_eq!(repeated.get_u64("distinct_digests"), Some(1));
    assert_eq!(repeated.get_bool("invariant"), Some(true));

    let schedule = report.get("schedule_comparison").expect("schedule");
    let declaration_peak = schedule.get_u64("declaration_peak_bytes").unwrap();
    let scheduled_peak = schedule.get_u64("scheduled_peak_bytes").unwrap();
    assert!(scheduled_peak <= declaration_peak);
    assert!(schedule.get_u64("reduction_ppm").unwrap_or(0) > 0);
    assert_eq!(schedule.get_bool("declaration_invariants_hold"), Some(true));
    assert_eq!(schedule.get_bool("scheduled_invariants_hold"), Some(true));
    let measurements = report.get("measurements").unwrap();
    assert_eq!(
        measurements.get_bool("repeated_invariance_holds"),
        Some(true)
    );
    assert_eq!(measurements.get_u64("fixture_distinct_digests"), Some(1));
    assert_eq!(measurements.get_u64("schedule_distinct_digests"), Some(1));

    let out = Command::new(env!("CARGO_BIN_EXE_t11_127"))
        .args(["liveness-invariant", "--json"])
        .current_dir(repo_root())
        .output()
        .expect("cli");
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let parsed = json::parse_exact(&out.stdout).expect("cli json");
    validate_liveness(&parsed);
    assert_eq!(json::encode(&report), json::encode(&parsed));
}

#[test]
fn amplification_metrics_derive_exact_boundaries_from_committed_data() {
    let report = amp::build_report(&repo_root()).expect("report");
    validate_amplification(&report);
    let second = amp::build_report(&repo_root()).expect("report again");
    assert_eq!(json::encode(&report), json::encode(&second));

    let sharing = report.get("structural_sharing").expect("sharing");
    assert_eq!(sharing.get_u64("expanded_nodes"), Some(2047));
    assert_eq!(sharing.get_u64("unique_nodes"), Some(11));
    assert_eq!(sharing.get_u64("sharing_ratio_ppm"), Some(180_374_644));
    assert!(
        sharing
            .get_u64("stored_bytes_per_expanded_bytes_ppm")
            .unwrap()
            < 20_000
    );

    let allocation = report.get("allocation_and_liveness").expect("allocation");
    assert_eq!(allocation.get_u64("total_allocated_bytes"), Some(1759));
    assert_eq!(allocation.get_u64("peak_live_bytes"), Some(322));
    assert_eq!(
        allocation.get_u64("allocation_amplification_ppm"),
        Some((1759u64 * 1_000_000) / 322)
    );
    assert_eq!(allocation.get_u64("peak_reduction_ppm"), Some(816_941));

    let representation = report
        .get("representation_amplification")
        .expect("representation");
    let declared = representation
        .get_array("declared_fixture_boundaries")
        .unwrap();
    assert_eq!(declared.len(), 3);
    assert_eq!(declared[0].get_u64("amplification_ppm"), Some(375_000));
    assert_eq!(declared[1].get_u64("amplification_ppm"), Some(1_333_333));
    assert_eq!(declared[2].get_u64("amplification_ppm"), Some(31_250));
    let committed = representation.get_array("committed_boundaries").unwrap();
    assert_eq!(committed.len(), 40);
    assert_eq!(representation.get_u64("committed_boundary_count"), Some(40));
    for boundary in committed {
        let before = boundary.get_u64("before_bytes").unwrap();
        let after = boundary.get_u64("after_bytes").unwrap();
        assert!(before > 0);
        assert_eq!(
            boundary.get_u64("amplification_ppm"),
            Some((after * 1_000_000) / before)
        );
    }
    assert!(representation.get_u64("committed_max_ppm").unwrap_or(0) > 1_000_000);

    let replay = report.get("replay_and_certificate").expect("replay");
    assert_eq!(replay.get_u64("replay_ops"), Some(128 + 64 + 56));
    assert_eq!(replay.get_u64("serialized_bytes"), Some(22333));
    assert_eq!(
        replay.get_u64("certificate_amplification_ppm"),
        Some((28160u64 * 1_000_000) / 22333)
    );
    assert!(
        replay
            .get_u64("replay_retention_amplification_ppm")
            .unwrap()
            > 1_000_000
    );

    let failure = report.get("failure_retention").unwrap();
    assert_eq!(failure.get_u64("failure_retention_bytes"), Some(0));
    assert_eq!(failure.get_u64("pre_attempt_live_bytes"), Some(100));

    let discovery = report.get("discovery").unwrap();
    assert!(discovery.get_u64("total_candidate_evaluations").unwrap() > 0);
    assert!(discovery.get_u64("total_useful_relationships").unwrap() > 0);
    assert!(discovery.get_u64("work_per_useful_ppm").unwrap() > 1_000_000);
    assert_eq!(discovery.get_array("systems").unwrap().len(), 3);

    let gate = report.get("gate").unwrap();
    assert_eq!(gate.get_bool("self_candidate_pass"), Some(true));
    assert_eq!(gate.get_bool("regression_rejected"), Some(true));

    let out = Command::new(env!("CARGO_BIN_EXE_t11_127"))
        .args(["amplification-metrics", "--root", ".", "--json"])
        .current_dir(repo_root())
        .output()
        .expect("cli");
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let parsed = json::parse_exact(&out.stdout).expect("cli json");
    validate_amplification(&parsed);
    assert_eq!(json::encode(&report), json::encode(&parsed));
}

#[test]
fn amplification_gate_rejects_regressions_and_limit_breaches() {
    let baseline = amp::AmplificationSnapshot {
        label: "baseline".to_string(),
        structural_sharing_ratio_ppm: 2_000_000,
        allocation_amplification_ppm: 5_000_000,
        peak_live_bytes: 2048,
        replay_amplification_ppm: 1_000_000,
        representation_max_amplification_ppm: 2_000_000,
        failure_retention_bytes: 0,
        discovery_work_per_useful_ppm: 3_000_000,
        certificate_amplification_ppm: 1_200_000,
    };
    let limits = amp::AmplificationGateLimits {
        structural_sharing_ratio_ppm_max: u64::MAX,
        allocation_amplification_ppm_max: 6_000_000,
        replay_amplification_ppm_max: 1_500_000,
        representation_max_amplification_ppm_max: 2_500_000,
        failure_retention_bytes_max: 0,
        discovery_work_per_useful_ppm_max: 4_000_000,
        certificate_amplification_ppm_max: 1_500_000,
    };
    let ok = amp::check_amplification_gate(&baseline, &baseline, &limits);
    assert!(ok.pass, "{:?}", ok.reasons);

    let mut regressed = baseline.clone();
    regressed.replay_amplification_ppm = 1_000_001;
    let verdict = amp::check_amplification_gate(&baseline, &regressed, &limits);
    assert!(!verdict.pass);
    assert!(verdict
        .reasons
        .iter()
        .any(|reason| reason.starts_with("regression:replay_amplification_ppm")));

    let mut over_limit = baseline.clone();
    over_limit.allocation_amplification_ppm = 6_000_001;
    let verdict = amp::check_amplification_gate(&baseline, &over_limit, &limits);
    assert!(!verdict.pass);
    assert!(verdict
        .reasons
        .iter()
        .any(|reason| reason.starts_with("limit:allocation_amplification_ppm")));

    let mut retained = baseline.clone();
    retained.failure_retention_bytes = 1;
    let verdict = amp::check_amplification_gate(&baseline, &retained, &limits);
    assert!(!verdict.pass);
    assert!(verdict
        .reasons
        .iter()
        .any(|reason| reason.starts_with("regression:failure_retention_bytes")));
}

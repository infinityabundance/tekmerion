//! T11.124.11 tests: memory regression gate, malformed/missing instrumentation
//! refusal, honest 246-row coverage, scaling summaries and near-linear
//! width/instruction/relationship tests over the existing memory_efficiency
//! corpus/builders. Native Rust only.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use tekmerion::tools::json::{self, Json};
use tekmerion::tools::memory_efficiency as me;
use tekmerion::tools::memory_regression_gate as mrg;
use tekmerion::tools::schema_validate;
use tekmerion::tools::sha256;

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn validate_report(report: &Json) {
    schema_validate::validate_file(
        &repo_root().join("schemas/tekmerion.memory-regression-gate.v1.json"),
        report,
    )
    .expect("report matches schema");
}

#[test]
fn regression_gate_passes_at_2x_and_refuses_above_2x_and_malformed_inputs() {
    let pass = mrg::check_row_gate("row", Some(1000), Some(2000), &[]).unwrap();
    assert!(pass.pass);
    assert_eq!(pass.reason, "pass");
    assert_eq!(pass.limit_bytes, Some(2000));
    assert_eq!(pass.ratio_ppm, Some(2_000_000));

    let fail = mrg::check_row_gate("row", Some(1000), Some(2001), &[]).unwrap();
    assert!(!fail.pass);
    assert_eq!(fail.reason, "peak-more-than-doubled");

    let missing_peak = mrg::check_row_gate("row", Some(1000), None, &[]).unwrap();
    assert!(!missing_peak.pass);
    assert_eq!(missing_peak.reason, "missing-current-peak");

    let zero_peak = mrg::check_row_gate("row", Some(1000), Some(0), &[]).unwrap();
    assert!(!zero_peak.pass);
    assert_eq!(zero_peak.reason, "zero-current-peak");

    let missing_baseline = mrg::check_row_gate("row", None, Some(1000), &[]).unwrap();
    assert!(!missing_baseline.pass);
    assert_eq!(missing_baseline.reason, "missing-baseline");

    let malformed = mrg::check_row_gate(
        "row",
        Some(1000),
        Some(1000),
        &["missing-instrumentation-signature".to_string()],
    )
    .unwrap();
    assert!(!malformed.pass);
    assert!(malformed.reason.starts_with("malformed-input:"));

    let error = mrg::check_row_gate("row", Some(0), Some(1000), &[]).unwrap_err();
    assert_eq!(error.code, "invalid-baseline");
}

#[test]
fn committed_report_has_exact_coverage_and_no_fabricated_peaks() {
    let report = mrg::build_report(&repo_root()).expect("report");
    validate_report(&report);
    assert_eq!(report.get_str("schema"), Some(mrg::SCHEMA));
    assert_eq!(report.get_array("rows").map(|rows| rows.len()), Some(5));
    let rows = report.get_array("rows").unwrap();
    for row in rows {
        assert_eq!(row.get_bool("ingress_ok"), Some(true), "{row:?}");
        assert!(row.get_u64("peak_live_bytes").unwrap() > 0);
        assert_eq!(row.get_bool("instrumentation_present"), Some(true));
    }
    assert_eq!(
        report
            .get("gate")
            .and_then(|gate| gate.get_bool("overall_pass")),
        Some(true)
    );
    let self_test = report.get("self_test").unwrap();
    assert_eq!(
        self_test.get_bool("all_expected_behaviours_observed"),
        Some(true)
    );
    assert_eq!(
        self_test
            .get("fail_over_2x")
            .and_then(|v| v.get_str("reason")),
        Some("peak-more-than-doubled")
    );
    let coverage = report.get("coverage").unwrap();
    assert_eq!(coverage.get_u64("coverage_total_rows"), Some(898));
    assert_eq!(coverage.get_u64("accepted_rows_reported"), Some(279));
    assert_eq!(coverage.get_u64("self_contained_rows_reported"), Some(246));
    assert_eq!(coverage.get_u64("unbound_rows_reported"), Some(33));
    assert_eq!(coverage.get_u64("self_contained_total"), Some(246));
    assert_eq!(coverage.get_u64("measured_distinct_tasks"), Some(2));
    assert_eq!(
        coverage.get_u64("self_contained_with_measurement_count"),
        Some(0)
    );
    assert_eq!(
        coverage.get_u64("self_contained_unavailable_count"),
        Some(246)
    );
    assert_eq!(coverage.get_u64("self_contained_coverage_ppm"), Some(0));
    assert_eq!(
        coverage
            .get_array("unavailable_rows")
            .map(|items| items.len()),
        Some(246)
    );
    for item in coverage.get_array("unavailable_rows").unwrap() {
        assert!(item.get_str("task").unwrap().contains('.'));
        assert!(item
            .get_str("blocker")
            .unwrap()
            .contains("no committed per-row peak"));
    }

    let scaling = report.get("scaling").unwrap();
    let series = scaling.get_array("series").unwrap();
    assert_eq!(series.len(), 3);
    let dimensions: Vec<&str> = series
        .iter()
        .map(|entry| entry.get_str("dimension").unwrap())
        .collect();
    assert!(dimensions.contains(&"limb_width"));
    assert!(dimensions.contains(&"instruction_node_count"));
    assert!(dimensions.contains(&"relationship_edge_count"));
    for entry in series {
        assert_eq!(entry.get_bool("near_linear"), Some(true), "{entry:?}");
        assert!(entry.get_u64("rows").unwrap() > 0);
        let tightness = entry.get("certificate_tightness").unwrap();
        let available = tightness.get_u64("available_rows").unwrap();
        if entry.get_str("dimension") == Some("relationship_edge_count") {
            // The committed relationship series has no space-certificate fields.
            assert_eq!(available, 0);
        } else {
            assert!(available > 0);
            assert_eq!(
                tightness.get_u64("within_2x_rows"),
                tightness.get_u64("available_rows")
            );
            assert!(tightness.get_u64("min_tightness_ppm").unwrap() > 500_000);
        }
    }
    let cert = report.get("certificate_tightness").unwrap();
    let workloads = cert.get_array("workloads").unwrap();
    assert!(workloads.len() >= 5);
    assert!(workloads
        .iter()
        .any(|item| item.get_str("name") == Some("chain_64_size512")
            && item.get_bool("within_2x") == Some(true)));

    let per_theorem = report.get_array("memory_per_theorem").unwrap();
    assert_eq!(per_theorem.len(), 2);
    assert!(per_theorem
        .iter()
        .all(|entry| entry.get_bool("in_self_contained_246") == Some(false)));

    let first = json::encode(&report);
    let second = json::encode(&mrg::build_report(&repo_root()).expect("again"));
    assert_eq!(first, second);
}

#[test]
fn malformed_instrumentation_and_digest_mismatch_fail_closed() {
    let temp = std::env::temp_dir().join(format!("tekmerion-t11-124-gate-{}", std::process::id()));
    let _ = fs::remove_dir_all(&temp);
    fs::create_dir_all(temp.join("research/axis-a")).unwrap();
    fs::create_dir_all(temp.join("research/receipts")).unwrap();
    let source = b"{\"fixture\":\"ok\"}";
    fs::write(temp.join("research/receipts/fake.json"), source).unwrap();
    let good_sha = sha256::hex(source);
    let instrument = Json::object([
        (
            "options",
            Json::object([("cap", Json::Str("8G".to_string()))]),
        ),
        (
            "patch_profile",
            Json::Arr(vec![Json::object([
                ("what", Json::Str("marker".to_string())),
                ("count", Json::UInt(1)),
            ])]),
        ),
        ("probe_source_sha256", Json::Str("a".repeat(64))),
    ]);
    let accounting = |peak: u64| {
        Json::object([
            ("peak_live_bytes", Json::UInt(peak)),
            ("peak_rss_kb", Json::UInt(10)),
            ("cgroup_peak_bytes", Json::UInt(peak)),
            ("allocated_in_run_bytes", Json::UInt(peak * 2)),
        ])
    };
    let ledger = Json::object([
        ("schema", Json::Str("synthetic".to_string())),
        (
            "workloads",
            Json::Arr(vec![
                Json::object([
                    ("workload", Json::Str("good".to_string())),
                    ("task", Json::Str("task.good".to_string())),
                    (
                        "source",
                        Json::Str("research/receipts/fake.json".to_string()),
                    ),
                    ("checked", Json::Bool(true)),
                    ("bytes_accounting", accounting(1000)),
                    ("instrumentation_signature", instrument.clone()),
                ]),
                Json::object([
                    ("workload", Json::Str("bad_instrumentation".to_string())),
                    ("task", Json::Str("task.bad".to_string())),
                    (
                        "source",
                        Json::Str("research/receipts/fake.json".to_string()),
                    ),
                    ("checked", Json::Bool(false)),
                    ("bytes_accounting", accounting(0)),
                    (
                        "instrumentation_signature",
                        Json::object([
                            ("options", Json::object(Vec::<(String, Json)>::new())),
                            ("patch_profile", Json::Arr(vec![])),
                            ("probe_source_sha256", Json::Str("not-hex".to_string())),
                        ]),
                    ),
                ]),
                Json::object([
                    ("workload", Json::Str("missing_source".to_string())),
                    ("task", Json::Str("task.missing".to_string())),
                    (
                        "source",
                        Json::Str("research/receipts/absent.json".to_string()),
                    ),
                    ("checked", Json::Bool(false)),
                    ("bytes_accounting", accounting(500)),
                    ("instrumentation_signature", instrument),
                ]),
            ]),
        ),
        (
            "provenance",
            Json::object([(
                "inputs",
                Json::Arr(vec![
                    Json::object([
                        ("path", Json::Str("research/receipts/fake.json".to_string())),
                        ("sha256", Json::Str(good_sha)),
                    ]),
                    Json::object([
                        (
                            "path",
                            Json::Str("research/receipts/absent.json".to_string()),
                        ),
                        ("sha256", Json::Str("b".repeat(64))),
                    ]),
                    Json::object([
                        (
                            "path",
                            Json::Str("research/receipts/wrongsha.json".to_string()),
                        ),
                        ("sha256", Json::Str("c".repeat(64))),
                    ]),
                ]),
            )]),
        ),
    ]);
    fs::write(
        temp.join("research/axis-a/mathematical-memory-ledger.json"),
        json::encode(&ledger),
    )
    .unwrap();
    let (rows, _) = mrg::load_ledger_rows(&temp).expect("rows");
    assert_eq!(rows.len(), 3);
    assert!(rows[0].ingress_ok(), "{:?}", rows[0].issues);
    assert!(!rows[1].ingress_ok());
    for expected in [
        "zero-peak-live-bytes",
        "missing-or-empty-instrumentation-options",
        "missing-or-empty-instrumentation-patch-profile",
        "malformed-instrumentation-probe-source-sha256",
    ] {
        assert!(
            rows[1].issues.iter().any(|issue| issue == expected),
            "missing issue {expected}: {:?}",
            rows[1].issues
        );
    }
    assert!(!rows[2].ingress_ok());
    assert!(rows[2]
        .issues
        .iter()
        .any(|issue| issue == "missing-source-file"));

    // A synthetic row with a source digest mismatch is also refused.
    let bad_sha_ledger = Json::object([
        (
            "workloads",
            Json::Arr(vec![Json::object([
                ("workload", Json::Str("digest_bad".to_string())),
                ("task", Json::Str("task.digest".to_string())),
                (
                    "source",
                    Json::Str("research/receipts/wrongsha.json".to_string()),
                ),
                ("bytes_accounting", accounting(100)),
                ("instrumentation_signature", instrument_for_test()),
            ])]),
        ),
        (
            "provenance",
            Json::object([(
                "inputs",
                Json::Arr(vec![Json::object([
                    (
                        "path",
                        Json::Str("research/receipts/wrongsha.json".to_string()),
                    ),
                    ("sha256", Json::Str("d".repeat(64))),
                ])]),
            )]),
        ),
    ]);
    fs::write(temp.join("research/receipts/wrongsha.json"), b"{}").unwrap();
    fs::write(
        temp.join("research/axis-a/mathematical-memory-ledger.json"),
        json::encode(&bad_sha_ledger),
    )
    .unwrap();
    let (rows, _) = mrg::load_ledger_rows(&temp).expect("rows bad sha");
    assert!(rows[0]
        .issues
        .iter()
        .any(|issue| issue == "source-digest-mismatch"));
    assert!(!rows[0].ingress_ok());

    // Failed gate on malformed rows: evaluate_rows refuses to pass.
    let mut baselines = BTreeMap::new();
    baselines.insert("digest_bad".to_string(), 100u64);
    let verdicts = mrg::evaluate_rows(&rows, &baselines).unwrap();
    assert!(verdicts.iter().all(|verdict| !verdict.pass));

    let missing_root = temp.join("does-not-exist");
    let error = mrg::build_report(&missing_root).unwrap_err();
    assert_eq!(error.code, "missing-input");
    let _ = fs::remove_dir_all(&temp);
}

fn instrument_for_test() -> Json {
    Json::object([
        (
            "options",
            Json::object([("cap", Json::Str("8G".to_string()))]),
        ),
        (
            "patch_profile",
            Json::Arr(vec![Json::object([
                ("what", Json::Str("marker".to_string())),
                ("count", Json::UInt(1)),
            ])]),
        ),
        ("probe_source_sha256", Json::Str("a".repeat(64))),
    ])
}

#[test]
fn near_linear_width_instruction_and_relationship_scaling_use_existing_corpus() {
    // Width scaling over the existing limb/carry corpus builder.
    let mut width_nodes = Vec::new();
    let mut width_bytes = Vec::new();
    for width in 2..=10usize {
        let (dag, root) = me::build_limb_dag(width, 64).expect("limb dag");
        let summary = me::summarize_dag(&dag, &[root]).expect("summary");
        assert_eq!(summary.accounting.unique_nodes as usize, 1 + 2 * width);
        assert!(summary.gate.pass, "constructor gate at width {width}");
        assert!(
            summary.certificate.within_2x,
            "certificate tightness at width {width}"
        );
        width_nodes.push(summary.accounting.unique_nodes as f64);
        width_bytes.push(summary.accounting.stored_bytes as f64);
    }
    let node_growth = width_nodes.last().unwrap() / width_nodes.first().unwrap();
    let x_growth = 10.0 / 2.0;
    assert!(node_growth <= x_growth * 1.05 + 1e-9);
    let bytes_growth = width_bytes.last().unwrap() / width_bytes.first().unwrap();
    assert!(
        bytes_growth <= x_growth * 3.0,
        "width bytes growth {bytes_growth} not near-linear"
    );

    // Instruction-count scaling over an existing canonical DAG instruction chain.
    let mut instruction_bytes = Vec::new();
    for n in [4usize, 8, 16, 32, 64] {
        let mut dag = me::CanonicalDag::new(1024).unwrap();
        let mut previous = dag.constant("0").unwrap();
        for index in 0..n {
            let (next, _) = dag
                .intern(
                    me::NodeKind::ProofStep,
                    "instr",
                    &format!("instr{index}"),
                    &[previous],
                )
                .unwrap();
            previous = next;
        }
        let summary = me::summarize_dag(&dag, &[previous]).unwrap();
        assert_eq!(summary.accounting.unique_nodes as usize, n + 1);
        assert!(summary.gate.pass);
        instruction_bytes.push(summary.accounting.stored_bytes as f64);
    }
    let instr_growth = instruction_bytes.last().unwrap() / instruction_bytes.first().unwrap();
    let instr_x_growth = 64.0 / 4.0;
    assert!(
        instr_growth <= instr_x_growth * 2.0,
        "instruction bytes growth {instr_growth} not near-linear"
    );

    // Relationship-count scaling over the existing sparse linear-system graph
    // corpus builder and liveness analysis.
    let mut relationship_peak = Vec::new();
    for rows in [2usize, 4, 8, 16, 32] {
        let graph = me::build_linear_system_graph(rows, rows, 2, 64).unwrap();
        assert_eq!(graph.len(), 2 * rows);
        let plan = me::schedule_order(&graph).unwrap();
        let liveness = me::analyze_liveness(&graph, &plan.order).unwrap();
        assert!(liveness.peak_live_bytes > 0);
        assert!(liveness.peak_live_bytes <= liveness.naive_retention_peak_bytes);
        relationship_peak.push(liveness.peak_live_bytes as f64);
    }
    let rel_growth = relationship_peak.last().unwrap() / relationship_peak.first().unwrap();
    let rel_x_growth = 32.0 / 2.0;
    assert!(
        rel_growth <= rel_x_growth * 2.0,
        "relationship peak growth {rel_growth} not near-linear"
    );

    // The committed memory_efficiency report's width/instruction/relationship
    // series are published with approximately_linear classification.
    let report_text =
        fs::read_to_string(repo_root().join(mrg::DEFAULT_MEMORY_EFFICIENCY_REPORT_REL)).unwrap();
    let report = json::parse(report_text.as_bytes()).unwrap();
    let series = report
        .get("scaling")
        .and_then(|value| value.get_array("series"))
        .unwrap();
    for dimension in mrg::GROWTH_SERIES_DIMENSIONS {
        let entry = series
            .iter()
            .find(|item| item.get_str("dimension") == Some(dimension))
            .unwrap_or_else(|| panic!("missing series {dimension}"));
        assert_eq!(
            entry.get_str("classification"),
            Some("approximately_linear")
        );
        assert!(entry
            .get_u64("local_slope_ratio_ppm")
            .map(|value| (500_000..=2_000_000).contains(&value))
            .unwrap_or(false));
    }
}

#[test]
fn cli_emits_gate_report_and_refuses_missing_root() {
    let bin = env!("CARGO_BIN_EXE_memory_regression_gate");
    let output = Command::new(bin)
        .args(["--root", repo_root().to_str().unwrap(), "--json"])
        .output()
        .expect("run");
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let parsed = json::parse(&output.stdout).expect("parse");
    validate_report(&parsed);
    let temp = std::env::temp_dir().join(format!(
        "tekmerion-t11-124-gate-missing-{}",
        std::process::id()
    ));
    let _ = fs::remove_dir_all(&temp);
    fs::create_dir_all(&temp).unwrap();
    let missing = Command::new(bin)
        .args(["--root", temp.to_str().unwrap(), "--json"])
        .output()
        .expect("run missing");
    assert!(!missing.status.success());
    assert!(String::from_utf8_lossy(&missing.stderr).contains("REFUSED"));
    let _ = fs::remove_dir_all(&temp);
}

#[allow(dead_code)]
fn _path(_path: &Path) {}

//! Ported `tests/test_lifecycle_perf_receipt.py` (T11.131.8e).
//!
//! Exercises the native `lifecycle_perf_receipt` library and CLI: schema
//! consistency, byte-deterministic regeneration from committed inputs, refusal
//! on missing/invalid data, honest N/A/unmeasured labels and the committed
//! capture values. No Python runtime, no network, no HOL/kernel run.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;
use std::sync::OnceLock;

use tekmerion::tools::lifecycle_perf_receipt as lpr;
use tekmerion::tools::measurement_util::{read_json_str_py, PValue};
use tekmerion::tools::sha256;

use crate::support::*;

const COMMITTED_JSON_REL: &str = "research/axis-a/lifecycle-perf-receipt.json";
const COMMITTED_MD_REL: &str = "research/axis-a/lifecycle-perf-receipt.md";
const CAPTURE_REL: &str = "research/receipts/xcii739-lifecycle-perf-capture.json";
const SCHEMA_REL: &str = "research/axis-a/lifecycle-perf-receipt.schema.json";

fn built() -> &'static (PValue, String) {
    static BUILT: OnceLock<(PValue, String)> = OnceLock::new();
    BUILT.get_or_init(|| lpr::build_document(&repo_root()).expect("build document"))
}

fn document() -> &'static PValue {
    &built().0
}

fn markdown() -> &'static str {
    &built().1
}

fn pv<'a>(value: &'a PValue, path: &[&str]) -> &'a PValue {
    pv_path(value, path)
}

fn pv_mut<'a>(value: &'a mut PValue, path: &[&str]) -> &'a mut PValue {
    let mut current = value;
    for key in path {
        current = current
            .get_mut(key)
            .unwrap_or_else(|| panic!("missing mutable PValue path {}", path.join(".")));
    }
    current
}

fn arr_mut(value: &mut PValue) -> &mut Vec<PValue> {
    match value {
        PValue::Arr(items) => items,
        _ => panic!("expected array"),
    }
}

fn truthy(value: &PValue) -> bool {
    match value {
        PValue::Null => false,
        PValue::Bool(v) => *v,
        PValue::Int(v) => *v != 0,
        PValue::UInt(v) => *v != 0,
        PValue::Float(v) => *v != 0.0,
        PValue::Str(v) => !v.is_empty(),
        PValue::Arr(v) => !v.is_empty(),
        PValue::Obj(v) => !v.is_empty(),
    }
}

fn parse_json_file_value(path: &Path) -> PValue {
    let text = fs::read_to_string(path).unwrap_or_else(|e| panic!("read {}: {e}", path.display()));
    read_json_str_py(&text).unwrap_or_else(|e| panic!("parse {}: {e}", path.display()))
}

fn runs_by_id(doc: &PValue) -> BTreeMap<String, &PValue> {
    pv_arr(doc, &["runs"])
        .iter()
        .map(|run| (pv_str(run, &["id"]).to_string(), run))
        .collect()
}

fn metrics_map(run: &PValue) -> BTreeMap<String, &PValue> {
    pv_arr(run, &["metrics"])
        .iter()
        .map(|metric| (pv_str(metric, &["metric"]).to_string(), metric))
        .collect()
}

fn stages_map(run: &PValue) -> BTreeMap<String, &PValue> {
    pv_arr(run, &["stages"])
        .iter()
        .map(|stage| (pv_str(stage, &["stage"]).to_string(), stage))
        .collect()
}

#[test]
fn schema_file_matches_tool_constants() {
    let schema = parse_json_file_value(&repo_root().join(SCHEMA_REL));
    let prefix = pv_arr(&schema, &["properties", "lifecycle_stages", "prefixItems"]);
    let schema_stages: Vec<String> = prefix
        .iter()
        .map(|item| pv_str(item, &["const"]).to_string())
        .collect();
    let tool_stages: Vec<String> = lpr::STAGES.iter().map(|s| (*s).to_string()).collect();
    assert_eq!(schema_stages, tool_stages);
    assert_eq!(lpr::STAGES.len(), 10);
    let required: BTreeSet<String> = pv_arr(
        &schema,
        &["properties", "stage_definitions", "required"],
    )
    .iter()
    .filter_map(|item| item.as_str().map(str::to_string))
    .collect();
    let expected: BTreeSet<String> = lpr::STAGES.iter().map(|s| (*s).to_string()).collect();
    assert_eq!(required, expected);
    assert_eq!(
        pv_str(&schema, &["properties", "schema", "const"]),
        lpr::SCHEMA
    );
    assert!(repo_root().join(lpr::PROBE_SOURCE_REL).is_file());
}

#[test]
fn receipt_regenerates_byte_for_byte() {
    let committed_json =
        fs::read_to_string(repo_root().join(COMMITTED_JSON_REL)).expect("committed json");
    assert_eq!(
        committed_json,
        format!("{}\n", document().dumps_pretty(2, true, true))
    );
    let committed_md =
        fs::read_to_string(repo_root().join(COMMITTED_MD_REL)).expect("committed md");
    assert_eq!(committed_md, markdown());
}

#[test]
fn determinism_repeated_builds_and_no_generation_timestamp() {
    let (again, again_md) = lpr::build_document(&repo_root()).expect("rebuild");
    assert_eq!(
        document().dumps_pretty(2, true, true),
        again.dumps_pretty(2, true, true)
    );
    assert_eq!(markdown(), again_md);
    for forbidden in ["generated_at", "timestamp", "created_at"] {
        assert!(document().get(forbidden).is_none(), "{forbidden}");
    }
}

#[test]
fn check_cli_passes_on_committed_outputs() {
    let completed = run_bin("lifecycle_perf_receipt", &["--check".to_string()]);
    assert_eq!(completed.code, 0, "{}", completed.stderr);
    assert!(completed.stdout.contains("check=ok"));
}

#[test]
fn check_cli_fails_on_drift() {
    let tmp = TempDir::new("lpr-drift");
    let bad_json = tmp.path().join("bad.json");
    let bad_md = tmp.path().join("bad.md");
    fs::write(&bad_json, "{}\n").unwrap();
    fs::write(&bad_md, "drift\n").unwrap();
    let completed = run_bin(
        "lifecycle_perf_receipt",
        &[
            "--check".to_string(),
            "--out-json".to_string(),
            bad_json.to_string_lossy().into_owned(),
            "--out-md".to_string(),
            bad_md.to_string_lossy().into_owned(),
        ],
    );
    assert_eq!(completed.code, 1);
    assert!(completed.stderr.contains("drift"));
}

#[test]
fn validate_cli_accepts_committed_and_refuses_mutated() {
    let completed = run_bin(
        "lifecycle_perf_receipt",
        &["--validate".to_string(), COMMITTED_JSON_REL.to_string()],
    );
    assert_eq!(completed.code, 0, "{}", completed.stderr);
    assert!(completed.stdout.contains("validate=ok"));

    let tmp = TempDir::new("lpr-mutated");
    let mut mutated = document().clone();
    {
        let runs = arr_mut(pv_mut(&mut mutated, &["runs"]));
        let first_stages = arr_mut(runs[0].get_mut("stages").unwrap());
        first_stages.pop();
    }
    let path = tmp.path().join("mutated.json");
    fs::write(&path, mutated.dumps_compact(false, true)).unwrap();
    let completed = run_bin(
        "lifecycle_perf_receipt",
        &[
            "--validate".to_string(),
            path.to_string_lossy().into_owned(),
        ],
    );
    assert_eq!(completed.code, 1);
    assert!(completed.stderr.contains("REFUSED"));
}

fn invalid_document_cases() -> Vec<(&'static str, PValue)> {
    let mut cases = Vec::new();
    cases.push(("missing-schema", PValue::obj(Vec::<(&str, PValue)>::new())));

    let mut doc = document().clone();
    {
        let runs = arr_mut(pv_mut(&mut doc, &["runs"]));
        if let PValue::Arr(items) = runs[0].get_mut("stages").unwrap() {
            items.pop();
        } else {
            panic!("stages array");
        }
    }
    cases.push(("missing-stage", doc));

    let mut doc = document().clone();
    {
        let stages = arr_mut(pv_mut(&mut doc, &["runs"]));
        arr_mut(stages[0].get_mut("stages").unwrap())[0].set("stage", PValue::str("unknown_stage"));
    }
    cases.push(("unknown-stage", doc));

    let mut doc = document().clone();
    {
        let runs = arr_mut(pv_mut(&mut doc, &["runs"]));
        let stage = &mut arr_mut(runs[1].get_mut("stages").unwrap())[0];
        stage.set("wall_s", PValue::Null);
    }
    cases.push(("measured-null-wall", doc));

    let mut doc = document().clone();
    {
        let runs = arr_mut(pv_mut(&mut doc, &["runs"]));
        let stage = &mut arr_mut(runs[0].get_mut("stages").unwrap())[5];
        stage.set("wall_s", PValue::Float(1.0));
    }
    cases.push(("not-applicable-numeric", doc));

    let mut doc = document().clone();
    {
        let runs = arr_mut(pv_mut(&mut doc, &["runs"]));
        let metric = &mut arr_mut(runs[1].get_mut("metrics").unwrap())[0];
        metric.set("value", PValue::Null);
    }
    cases.push(("measured-metric-null", doc));

    let mut doc = document().clone();
    {
        let runs = arr_mut(pv_mut(&mut doc, &["runs"]));
        let metrics = arr_mut(runs[1].get_mut("metrics").unwrap());
        metrics.last_mut().unwrap().set("value", PValue::Int(5));
    }
    cases.push(("unmeasured-metric-value", doc));

    let mut doc = document().clone();
    {
        let runs = arr_mut(pv_mut(&mut doc, &["runs"]));
        let metric = &mut arr_mut(runs[1].get_mut("metrics").unwrap())[0];
        metric.set("status", PValue::str("guessed"));
    }
    cases.push(("bad-metric-status", doc));

    let mut doc = document().clone();
    {
        let entries = arr_mut(pv_mut(&mut doc, &["tool_availability"]));
        entries.retain(|entry| entry.get_str("tool") != Some("perf"));
    }
    cases.push(("missing-required-tool", doc));

    let mut doc = document().clone();
    {
        let entries = arr_mut(pv_mut(&mut doc, &["tool_availability"]));
        entries[0].set("available", PValue::str("no"));
    }
    cases.push(("non-bool-availability", doc));

    let mut doc = document().clone();
    {
        let entries = arr_mut(pv_mut(&mut doc, &["tool_availability"]));
        entries[0].set("detail", PValue::str(""));
    }
    cases.push(("empty-tool-detail", doc));

    let mut doc = document().clone();
    {
        let runs = arr_mut(pv_mut(&mut doc, &["runs"]));
        arr_mut(runs[0].get_mut("stages").unwrap()).reverse();
    }
    cases.push(("stage-order", doc));

    let mut doc = document().clone();
    {
        let runs = arr_mut(pv_mut(&mut doc, &["runs"]));
        let metrics = arr_mut(runs[0].get_mut("metrics").unwrap());
        let metric_name = metrics[1].get_str("metric").unwrap().to_string();
        metrics[0].set("metric", PValue::str(metric_name));
    }
    cases.push(("duplicate-metric", doc));

    let mut doc = document().clone();
    {
        let provenance = arr_mut(pv_mut(&mut doc, &["provenance"]));
        provenance[0].set("sha256", PValue::str("not-a-sha"));
    }
    cases.push(("bad-provenance-sha", doc));

    let mut doc = document().clone();
    pv_mut(&mut doc, &["integration", "proof_exposure_log"]).set("lines", PValue::Int(-1));
    cases.push(("negative-exposure-lines", doc));

    let mut doc = document().clone();
    {
        let coverage = arr_mut(pv_mut(&mut doc, &["required_metric_coverage"]));
        coverage.retain(|item| item.get_str("metric") != Some("cache_misses"));
    }
    cases.push(("missing-coverage-entry", doc));

    cases
}

#[test]
fn validate_refuses_missing_and_invalid_documents() {
    for (name, doc) in invalid_document_cases() {
        assert!(
            lpr::validate_document(&doc).is_err(),
            "invalid document case {name} was accepted"
        );
    }
}

#[test]
fn build_refuses_missing_inputs() {
    let tmp = TempDir::new("lpr-missing");
    assert!(lpr::build_document(tmp.path()).is_err());
}

fn capture_doc() -> PValue {
    parse_json_file_value(&repo_root().join(CAPTURE_REL))
}

#[test]
fn capture_refuses_invalid_mutations() {
    let repo = repo_root();
    let capture = capture_doc();
    let mut cases: Vec<(&str, PValue)> = Vec::new();

    let mut bad = capture.clone();
    bad.set("schema", PValue::str("wrong"));
    cases.push(("schema", bad));

    let mut bad = capture.clone();
    {
        let runs = arr_mut(pv_mut(&mut bad, &["runs"]));
        runs[0].set("rc", PValue::Int(1));
    }
    cases.push(("run-rc", bad));

    let mut bad = capture.clone();
    pv_mut(&mut bad, &["tool"]).set("probe_source_sha256", PValue::str("0".repeat(64)));
    cases.push(("probe-hash", bad));

    let mut bad = capture.clone();
    arr_mut(pv_mut(&mut bad, &["runs"])).reverse();
    cases.push(("run-order", bad));

    let mut truncated_run = pv_arr(&capture, &["runs"])[0].clone();
    {
        let probe = truncated_run.get_mut("probe").unwrap();
        arr_mut(probe.get_mut("stages").unwrap()).truncate(9);
    }
    assert!(lpr::build_probe_run(&repo, lpr::DEFAULT_CAPTURE_REL, 0, &truncated_run).is_err());

    let mut bad = capture.clone();
    {
        let entries = arr_mut(pv_mut(&mut bad, &["tool_availability"]));
        entries.retain(|entry| entry.get_str("tool") != Some("heaptrack"));
    }
    cases.push(("availability", bad));

    for (name, capture) in cases {
        assert!(
            lpr::validate_capture(&repo, &capture, lpr::DEFAULT_CAPTURE_REL).is_err(),
            "invalid capture case {name} was accepted"
        );
    }
}

#[test]
fn probe_build_refuses_bad_stage_status_and_input_hash() {
    let repo = repo_root();
    let capture = capture_doc();
    let first_run = || {
        pv_arr(&capture, &["runs"])[0].clone()
    };

    let mut bad_run = first_run();
    {
        let probe = bad_run.get_mut("probe").unwrap();
        arr_mut(probe.get_mut("stages").unwrap())[0].set("status", PValue::str("invented"));
    }
    assert!(lpr::build_probe_run(&repo, lpr::DEFAULT_CAPTURE_REL, 0, &bad_run).is_err());

    let mut bad_run = first_run();
    {
        let inputs = arr_mut(bad_run.get_mut("inputs").unwrap());
        inputs[0].set("sha256", PValue::str("0".repeat(64)));
    }
    assert!(lpr::build_probe_run(&repo, lpr::DEFAULT_CAPTURE_REL, 0, &bad_run).is_err());

    let mut bad_run = first_run();
    {
        let probe = bad_run.get_mut("probe").unwrap();
        arr_mut(probe.get_mut("metrics").unwrap())[0].set("status", PValue::str("maybe"));
    }
    assert!(lpr::build_probe_run(&repo, lpr::DEFAULT_CAPTURE_REL, 0, &bad_run).is_err());
}

#[test]
fn every_run_has_all_stages_with_honest_status() {
    let allowed = ["measured", "partial", "not_applicable", "unmeasured"];
    for run in pv_arr(document(), &["runs"]) {
        let stage_names: Vec<String> = pv_arr(run, &["stages"])
            .iter()
            .map(|stage| pv_str(stage, &["stage"]).to_string())
            .collect();
        assert_eq!(
            stage_names,
            lpr::STAGES.iter().map(|s| (*s).to_string()).collect::<Vec<_>>()
        );
        for stage in pv_arr(run, &["stages"]) {
            let status = pv_str(stage, &["status"]);
            assert!(allowed.contains(&status), "status {status}");
            if status == "not_applicable" || status == "unmeasured" {
                for field in lpr::STAGE_NUMERIC_FLOATS
                    .iter()
                    .chain(lpr::STAGE_NUMERIC_INTS.iter())
                {
                    assert!(pv(stage, &[*field]).is_null(), "{status} {field}");
                }
                assert!(truthy(pv(stage, &["reason"])), "{status} reason");
            } else if status == "measured" {
                for field in lpr::STAGE_NUMERIC_FLOATS
                    .iter()
                    .chain(lpr::STAGE_NUMERIC_INTS.iter())
                {
                    assert!(!pv(stage, &[*field]).is_null(), "measured {field}");
                }
                assert!(truthy(pv(stage, &["sources"])));
            } else {
                assert!(!pv(stage, &["wall_s"]).is_null());
                let unmeasured = pv_arr(stage, &["unmeasured"]);
                assert!(!unmeasured.is_empty());
                let listed: BTreeSet<String> = unmeasured
                    .iter()
                    .filter_map(|entry| entry.get_str("field").map(str::to_string))
                    .collect();
                for field in lpr::STAGE_NUMERIC_FLOATS
                    .iter()
                    .chain(lpr::STAGE_NUMERIC_INTS.iter())
                {
                    if pv(stage, &[*field]).is_null() {
                        assert!(listed.contains(*field), "partial {field}");
                    }
                }
            }
        }
    }
}

#[test]
fn xcii721_profile_reuse_stage_mapping() {
    let runs = runs_by_id(document());
    let run = runs
        .get("xcii721_sealed_check_profile_reuse")
        .expect("xcii721 run");
    assert_eq!(pv_str(run, &["kind"]), "reused_committed_profile");
    let stages = stages_map(run);
    let environment = stages.get("environment_init").unwrap();
    assert_eq!(pv_str(environment, &["status"]), "partial");
    let wall = pv_path(environment, &["wall_s"]).as_f64().unwrap();
    assert!((wall - 639.579773903f64).abs() < 0.5e-6, "wall={wall}");
    for name in [
        "relationships_construct_canonicalise",
        "certificate_eliminate_reconstruct",
        "obstruction_discovery_search",
    ] {
        let stage = stages.get(name).unwrap_or_else(|| panic!("missing stage {name}"));
        assert_eq!(pv_str(stage, &["status"]), "not_applicable", "{name}");
        assert!(truthy(pv(stage, &["reason"])), "{name}");
    }
    let emit = stages.get("proof_emit").unwrap();
    assert_eq!(pv_str(emit, &["status"]), "partial");
    assert!(pv_path(emit, &["wall_s"]).as_f64().unwrap() > 13.0);
    let decode = stages.get("decode").unwrap();
    assert!(pv_path(decode, &["cpu_user_s"]).is_null());
}

#[test]
fn probe_runs_measured_values_match_capture_and_known_metrics() {
    let runs = runs_by_id(document());
    let sparse = runs.get("fold4_sparse_linear_cert").expect("sparse run");
    let incremental = runs
        .get("fold4_missing_terminal_incremental_dsfb")
        .expect("incremental run");
    for run in [sparse, incremental] {
        assert_eq!(pv_str(run, &["kind"]), "measured_probe_run");
        assert_eq!(pv_i64(run, &["returncode"]), 0);
        let measured: Vec<&PValue> = pv_arr(run, &["stages"])
            .iter()
            .filter(|stage| stage.get_str("status") == Some("measured"))
            .collect();
        assert!(measured.len() >= 8);
        for stage in measured {
            assert!(pv_path(stage, &["wall_s"]).as_f64().unwrap() >= 0.0);
            assert!(pv_path(stage, &["peak_rss_kb"]).as_i64().unwrap() >= 0);
            assert!(pv_path(stage, &["allocations"]).as_i64().unwrap() >= 0);
        }
        assert!(pv_path(run, &["resource", "peak_rss_kb"]).as_i64().unwrap() > 0);
        let metrics = metrics_map(run);
        let cache_misses = metrics.get("cache_misses").expect("cache_misses");
        assert!(pv_path(cache_misses, &["value"]).is_null());
        assert_eq!(pv_str(cache_misses, &["status"]), "unmeasured");
        assert!(truthy(pv_path(cache_misses, &["reason"])));
        assert_eq!(
            pv_i64(
                metrics.get("certificate_coefficient_bit_length_max").unwrap(),
                &["value"]
            ),
            449
        );
        assert_eq!(
            pv_i64(metrics.get("certificate_bytes").unwrap(), &["value"]),
            2843
        );
        assert_eq!(
            pv_str(metrics.get("certificate_digest").unwrap(), &["value"]),
            "7040e9acd55f90bff238c3233b38f137f3f1f7dcbcd34a7af7d43ed8712822a9"
        );
        assert!(pv_bool(
            metrics.get("certificate_verified").unwrap(),
            &["value"]
        ));
    }

    let sparse_metrics = metrics_map(sparse);
    assert_eq!(pv_i64(sparse_metrics.get("matrix_rows").unwrap(), &["value"]), 26);
    assert_eq!(pv_i64(sparse_metrics.get("matrix_cols").unwrap(), &["value"]), 11);
    assert_eq!(pv_i64(sparse_metrics.get("matrix_nnz").unwrap(), &["value"]), 43);
    let density = pv_path(sparse_metrics.get("matrix_density").unwrap(), &["value"])
        .as_f64()
        .unwrap();
    assert!((density - 43.0 / (26.0 * 11.0)).abs() < 1e-12);
    assert_eq!(pv_i64(sparse_metrics.get("fill_ins").unwrap(), &["value"]), 0);
    assert_eq!(
        pv_i64(sparse_metrics.get("eliminations").unwrap(), &["value"]),
        0
    );
    assert_eq!(
        pv_str(sparse_metrics.get("solver").unwrap(), &["value"]),
        "auto:markowitz"
    );
    let sparse_stages = stages_map(sparse);
    assert_eq!(
        pv_str(
            sparse_stages
                .get("obstruction_discovery_search")
                .unwrap(),
            &["status"]
        ),
        "not_applicable"
    );
    assert_eq!(
        pv_str(
            sparse_stages
                .get("certificate_eliminate_reconstruct")
                .unwrap(),
            &["status"]
        ),
        "measured"
    );

    let inc_metrics = metrics_map(incremental);
    assert_eq!(
        pv_i64(inc_metrics.get("candidates_accepted").unwrap(), &["value"]),
        1
    );
    assert_eq!(
        pv_i64(
            inc_metrics.get("candidates_rejected_irrelevant").unwrap(),
            &["value"]
        ),
        3
    );
    assert_eq!(
        pv_i64(inc_metrics.get("ops_total_terms").unwrap(), &["value"]),
        220
    );
    assert!(pv_bool(
        inc_metrics
            .get("independent_verifier_digest_match")
            .unwrap(),
        &["value"]
    ));
    assert_eq!(
        pv_i64(inc_metrics.get("evidence_json_bytes").unwrap(), &["value"]),
        2562
    );
    let inc_stages = stages_map(incremental);
    assert_eq!(
        pv_str(
            inc_stages.get("obstruction_discovery_search").unwrap(),
            &["status"]
        ),
        "measured"
    );
    assert_eq!(
        pv_str(
            inc_stages
                .get("certificate_eliminate_reconstruct")
                .unwrap(),
            &["status"]
        ),
        "not_applicable"
    );
}

#[test]
fn tool_availability_records_absence_honestly() {
    let availability: BTreeMap<String, &PValue> = pv_arr(document(), &["tool_availability"])
        .iter()
        .map(|entry| (pv_str(entry, &["tool"]).to_string(), entry))
        .collect();
    for tool in lpr::REQUIRED_TOOLS {
        let entry = availability
            .get(*tool)
            .unwrap_or_else(|| panic!("missing required tool {tool}"));
        let available = pv_bool(entry, &["available"]);
        assert!(truthy(pv(entry, &["probe"])));
        let detail = pv_str(entry, &["detail"]);
        assert!(!detail.is_empty());
        if !available {
            let lowered = detail.to_lowercase();
            assert!(
                ["absent", "failed", "error", "probe failed"]
                    .iter()
                    .any(|word| lowered.contains(word)),
                "{detail}"
            );
        }
    }
    for tool in [
        "perf",
        "flamegraph",
        "dhat",
        "heaptrack",
        "valgrind_cachegrind",
        "criterion",
        "tracing",
    ] {
        assert!(!pv_bool(availability.get(tool).unwrap(), &["available"]), "{tool}");
    }
    assert!(pv_str(
        availability.get("valgrind_cachegrind").unwrap(),
        &["detail"]
    )
    .contains("rc=132"));
    assert!(pv_bool(availability.get("rustc").unwrap(), &["available"]));
    assert!(pv_bool(availability.get("cap_sh").unwrap(), &["available"]));
}

#[test]
fn required_metric_coverage_and_unmeasured_claims() {
    let coverage: BTreeMap<String, &PValue> =
        pv_arr(document(), &["required_metric_coverage"])
            .iter()
            .map(|entry| (pv_str(entry, &["metric"]).to_string(), entry))
            .collect();
    for required in [
        "allocation_counts",
        "cache_misses",
        "coefficient_bit_lengths",
        "matrix_density",
        "elimination_fill_in",
        "certificate_sizes",
    ] {
        assert!(coverage.contains_key(required), "{required}");
    }
    assert_eq!(
        pv_str(coverage.get("cache_misses").unwrap(), &["status"]),
        "unmeasured"
    );
    for key in [
        "allocation_counts",
        "coefficient_bit_lengths",
        "matrix_density",
        "elimination_fill_in",
        "certificate_sizes",
    ] {
        assert_eq!(pv_str(coverage.get(key).unwrap(), &["status"]), "measured");
        assert!(truthy(pv(coverage.get(key).unwrap(), &["where"])));
    }
    for run in pv_arr(document(), &["runs"]) {
        for metric in pv_arr(run, &["metrics"]) {
            if pv_str(metric, &["status"]) != "measured" {
                assert!(pv(metric, &["value"]).is_null());
                assert!(truthy(pv(metric, &["reason"])));
            }
        }
    }
}

#[test]
fn provenance_matches_committed_files_and_exposure_zero() {
    let repo = repo_root();
    let mut paths: BTreeSet<String> = BTreeSet::new();
    for item in pv_arr(document(), &["provenance"]) {
        let rel = pv_str(item, &["path"]);
        let path = repo.join(rel);
        assert!(path.is_file(), "{rel}");
        let bytes = fs::read(&path).expect("read provenance file");
        assert_eq!(pv_str(item, &["sha256"]), sha256::hex(&bytes), "{rel}");
        assert_eq!(pv_i64(item, &["bytes"]), bytes.len() as i64, "{rel}");
        paths.insert(rel.to_string());
    }
    for required in [
        "TODO.md",
        "research/receipts/xcii721-sealed-check-profile.json",
        "research/receipts/xcii721-sealed-check-profiling.md",
        "research/receipts/xcii739-lifecycle-perf-capture.json",
        "research/axis-a/marginal-cost.json",
        "research/axis-a/lifecycle-perf-receipt.schema.json",
        "research/axis-a/proof-consultations.jsonl",
        "tools/lifecycle_perf_probe.rs",
        "tools/sparse_linear_cert.rs",
        "tools/incremental_dsfb.rs",
        "tools/native_arith_check.rs",
        "research/fixtures/sparse-linear/fold4.system",
        "research/fixtures/incremental-dsfb/fold4_missing_terminal.system",
        "research/fixtures/incremental-dsfb/fold4_missing_terminal.candidates",
    ] {
        assert!(paths.contains(required), "missing provenance {required}");
    }
    assert_eq!(
        pv_i64(document(), &["integration", "proof_exposure_log", "lines"]),
        0
    );
    assert!(pv_bool(
        document(),
        &["integration", "sealed_mode", "standalone_tools_only"]
    ));
}

#[test]
fn probe_capture_inputs_are_fixtures_and_no_src_modification_claim() {
    let capture = capture_doc();
    for run in pv_arr(&capture, &["runs"]) {
        assert_eq!(pv_i64(run, &["rc"]), 0);
        assert_eq!(pv_str(run, &["probe", "schema"]), lpr::PROBE_SCHEMA);
        let stage_names: Vec<String> = pv_arr(run, &["probe", "stages"])
            .iter()
            .map(|stage| pv_str(stage, &["stage"]).to_string())
            .collect();
        assert_eq!(
            stage_names,
            lpr::STAGES.iter().map(|s| (*s).to_string()).collect::<Vec<_>>()
        );
        for input in pv_arr(run, &["inputs"]) {
            assert!(pv_str(input, &["path"]).starts_with("research/fixtures/"));
        }
    }
    assert_eq!(
        pv_str(&capture, &["tool", "probe_source"]),
        "tools/lifecycle_perf_probe.rs"
    );
    let included: BTreeSet<String> = pv_arr(&capture, &["tool", "included_sources"])
        .iter()
        .map(|item| pv_str(item, &["path"]).to_string())
        .collect();
    for required in [
        "src/tools/arith_derive/exact_int.rs",
        "src/tools/arith_derive/linear_certificate.rs",
    ] {
        assert!(included.contains(required), "{required}");
    }
    let committed_json =
        fs::read_to_string(repo_root().join(COMMITTED_JSON_REL)).expect("committed json");
    assert!(!committed_json.contains("\"generated_at\""));
}

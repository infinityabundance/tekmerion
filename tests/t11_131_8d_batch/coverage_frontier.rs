//! Ported `tests/test_coverage_frontier.py` (T11.131.8d).
//!
//! Exercises the native `coverage_frontier` and metamorphic tools over the
//! committed public metadata and bounded temporary copies. No proof path is
//! opened; the native input allowlist replaces the Python audit-hook probe
//! (recorded honestly in the batch receipt).

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

use tekmerion::tools::coverage_frontier as cf;
use tekmerion::tools::coverage_frontier_metamorphic as cfm;
use tekmerion::tools::csv;
use tekmerion::tools::measurement_util::{py_float_repr, py_round, PValue};
use tekmerion::tools::sha256;

use crate::support::*;

const FORBIDDEN_PROOF_MARKERS: [&str; 4] = [
    "/proofs/",
    "/.bench/s2n-bignum/",
    "/.bench/ml_files/",
    "/.bench/toplevel-thms/",
];

const DECLARED_RULES: [&str; 9] = [
    "rule_conditional_select_ops",
    "rule_affine_ops",
    "rule_nonword_modulus",
    "rule_limb_or_lane_structure",
    "rule_nonlinear_product_ops",
    "rule_carry_chain_ops",
    "rule_quotient_reduction",
    "rule_inductive_range",
    "rule_fallback_core_bound",
];

const CAPABILITY_ORDER: [&str; 9] = [
    "semantic_decoding",
    "arithmetic_recognition",
    "relationship_discovery",
    "bound_derivation",
    "modular_reduction",
    "invariant_synthesis",
    "certificate_construction",
    "kernel_closure",
    "evidence_admission",
];

const PRIMITIVE_ORDER: [&str; 8] = [
    "affine_inequality_closure",
    "weighted_limb_bounds",
    "nonlinear_product_envelopes",
    "carry_chain_invariants",
    "quotient_error_bounds",
    "nonword_aligned_modulus_folding",
    "conditional_correction_bounds",
    "inductive_range_preservation",
];

fn parse_pv_file(path: &Path) -> PValue {
    PValue::from_json(&parse_json_file(path))
}

fn report() -> PValue {
    parse_pv_file(&repo_root().join("research/axis-a/coverage-frontier.json"))
}

/// Derive the current coverage census totals from the committed CSV so a
/// legitimate coverage change does not break this test with a stale literal.
/// Returns (total, accepted, unsupported, arm_unsupported, x86_unsupported).
fn coverage_census() -> (i64, i64, i64, i64, i64) {
    let text = fs::read_to_string(repo_root().join("research/axis-a/coverage.csv")).unwrap();
    let rows = csv::parse_dicts(&text).unwrap();
    let total = rows.len() as i64;
    let accepted = rows
        .iter()
        .filter(|r| r.get("status").map(String::as_str) == Some("official_accepted"))
        .count() as i64;
    let unsupported = rows
        .iter()
        .filter(|r| r.get("status").map(String::as_str) == Some("unsupported"))
        .count() as i64;
    let arm = rows
        .iter()
        .filter(|r| {
            r.get("status").map(String::as_str) == Some("unsupported")
                && r.get("arch").map(String::as_str) == Some("arm")
        })
        .count() as i64;
    let x86 = rows
        .iter()
        .filter(|r| {
            r.get("status").map(String::as_str) == Some("unsupported")
                && r.get("arch").map(String::as_str) == Some("x86")
        })
        .count() as i64;
    (total, accepted, unsupported, arm, x86)
}

fn graph_doc() -> PValue {
    parse_pv_file(&repo_root().join("research/axis-a/capability-dependency-graph.json"))
}

fn portfolio_doc() -> PValue {
    parse_pv_file(&repo_root().join("research/axis-a/capability-portfolio.json"))
}

fn metamorphic_doc() -> PValue {
    parse_pv_file(&repo_root().join("research/axis-a/coverage-frontier-metamorphic.json"))
}

fn obj_members(value: &PValue) -> &[(String, PValue)] {
    value
        .as_obj()
        .unwrap_or_else(|| panic!("not an object: {:?}", value))
}

fn obj_get<'a>(value: &'a PValue, key: &str) -> &'a PValue {
    value
        .get(key)
        .unwrap_or_else(|| panic!("missing key {key}"))
}

fn json_text(value: &PValue) -> String {
    value.dumps_canonical(true)
}

fn run_tool(args: &[&str], cwd: &Path) -> Run {
    let owned: Vec<String> = args.iter().map(|s| (*s).to_string()).collect();
    run_bin_in("coverage_frontier", &owned, cwd, &[])
}

fn copy_inputs(tmp: &Path) {
    let paths = cf::collect_input_paths(&repo_root()).unwrap();
    for rel in paths {
        copy_file(&repo_root().join(&rel), &tmp.join(&rel));
    }
}

fn parse_frac_token(token: &str) -> cf::Frac {
    if let Some((n, d)) = token.split_once('/') {
        cf::Frac::new(n.parse().unwrap(), d.parse().unwrap())
    } else {
        cf::Frac::parse_dec(token).unwrap()
    }
}

fn frac_from_pv(value: &PValue) -> cf::Frac {
    match value {
        PValue::Str(text) => parse_frac_token(text),
        PValue::Int(n) => cf::Frac::int(*n),
        PValue::UInt(n) => cf::Frac::int(*n as i64),
        PValue::Float(f) => cf::Frac::parse_dec(&py_float_repr(*f)).unwrap(),
        other => panic!("not a numeric value: {other:?}"),
    }
}

#[test]
fn committed_files_exist_and_check_passes() {
    for rel in [
        "research/axis-a/coverage-frontier.json",
        "research/axis-a/coverage-frontier.md",
        "research/axis-a/capability-dependency-graph.json",
        "research/axis-a/capability-portfolio.json",
        "research/axis-a/coverage-frontier-metamorphic.json",
    ] {
        assert!(repo_root().join(rel).is_file(), "{rel}");
    }
    let result = run_tool(&["--check"], &repo_root());
    assert_eq!(result.code, 0, "{}", result.combined());
    assert!(result.stdout.contains("coverage_frontier: OK"));
    assert!(result
        .stdout
        .contains(&format!("unsupported={}", coverage_census().2)));
    let metamorphic = run_bin_in(
        "coverage_frontier_metamorphic",
        &["--check".to_string()],
        &repo_root(),
        &[],
    );
    assert_eq!(metamorphic.code, 0, "{}", metamorphic.combined());
    assert!(metamorphic
        .stdout
        .contains("coverage_frontier_metamorphic: OK"));
}

#[test]
fn counts_reconcile_current_ledger() {
    let report = report();
    let c = obj_get(&report, "counts");
    let (total, accepted, unsupported, arm, x86) = coverage_census();
    assert_eq!(pv_i64(c, &["coverage_total"]), total);
    assert_eq!(pv_i64(c, &["accepted"]), accepted);
    assert_eq!(pv_i64(c, &["unsupported"]), unsupported);
    assert_eq!(pv_i64(c, &["obligations_classified"]), unsupported);
    assert_eq!(pv_i64(c, &["unclassified"]), 0);
    assert_eq!(pv_i64(c, &["by_arch", "arm"]), arm);
    assert_eq!(pv_i64(c, &["by_arch", "x86"]), x86);
    let by_arch_sum = pv_i64(c, &["by_arch", "arm"]) + pv_i64(c, &["by_arch", "x86"]);
    assert_eq!(by_arch_sum, pv_i64(c, &["unsupported"]));
    let by_op_sum: i64 = obj_members(obj_get(c, "by_op"))
        .iter()
        .map(|(_, v)| v.as_i64().unwrap())
        .sum();
    assert_eq!(by_op_sum, pv_i64(c, &["unsupported"]));
    let by_family_sum: i64 = obj_members(obj_get(c, "by_family"))
        .iter()
        .map(|(_, v)| pv_i64(v, &["obligations"]))
        .sum();
    assert_eq!(by_family_sum, pv_i64(c, &["unsupported"]));
    assert!(pv_i64(c, &["capability_membership_incidences"]) > pv_i64(c, &["unsupported"]));
}

#[test]
fn every_obligation_is_classified_once() {
    let report = report();
    let text = fs::read_to_string(repo_root().join("research/axis-a/coverage.csv")).unwrap();
    let rows = csv::parse_dicts(&text).unwrap();
    let unsupported: BTreeMap<String, BTreeMap<String, String>> = rows
        .into_iter()
        .filter(|r| r.get("status").map(String::as_str) == Some("unsupported"))
        .map(|r| (r.get("task").cloned().unwrap_or_default(), r))
        .collect();
    let obligations: BTreeMap<String, &PValue> = pv_arr(&report, &["obligations"])
        .iter()
        .map(|item| (item.get_str("task").unwrap().to_string(), item))
        .collect();
    let ob_keys: BTreeSet<String> = obligations.keys().cloned().collect();
    let uns_keys: BTreeSet<String> = unsupported.keys().cloned().collect();
    assert_eq!(ob_keys, uns_keys);
    assert_eq!(
        pv_arr(&report, &["obligations"]).len() as i64,
        unsupported.len() as i64
    );
    let vocab: BTreeSet<String> = cf::CAPABILITIES
        .iter()
        .map(|c| c.name.to_string())
        .collect();
    let order: Vec<String> = CAPABILITY_ORDER.iter().map(|s| s.to_string()).collect();
    for (task, item) in &obligations {
        let caps: Vec<String> = item
            .get("missing_capabilities")
            .and_then(PValue::as_arr)
            .unwrap()
            .iter()
            .map(|v| v.as_str().unwrap().to_string())
            .collect();
        assert!(!caps.is_empty(), "{task}");
        let mut sorted = caps.clone();
        sorted.sort_by_key(|c| order.iter().position(|x| x == c).unwrap());
        assert_eq!(caps, sorted, "{task}");
        let unique: BTreeSet<String> = caps.iter().cloned().collect();
        assert_eq!(caps.len(), unique.len(), "{task}");
        assert!(unique.is_subset(&vocab), "{task}");
        let row = &unsupported[task];
        assert_eq!(item.get_str("arch"), row.get("arch").map(String::as_str));
        assert_eq!(item.get_str("op"), row.get("op").map(String::as_str));
        assert_eq!(
            item.get_str("family"),
            row.get("family").map(String::as_str)
        );
        let expected_share = (1.0 / caps.len() as f64 * 1e6).round() / 1e6;
        let share = item.get_f64("heuristic_probability_share").unwrap();
        assert!(
            (share - expected_share).abs() < 1e-6,
            "{task}: {share} vs {expected_share}"
        );
    }
}

#[test]
fn counts_match_obligations_and_graph() {
    let report = report();
    let obligations = pv_arr(&report, &["obligations"]);
    let mut by_cap: BTreeMap<String, i64> = BTreeMap::new();
    let mut by_arch_cap: BTreeMap<(String, String), i64> = BTreeMap::new();
    let mut by_family_cap: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for item in obligations {
        for cap in item
            .get("missing_capabilities")
            .and_then(PValue::as_arr)
            .unwrap()
            .iter()
            .map(|v| v.as_str().unwrap().to_string())
        {
            *by_cap.entry(cap.clone()).or_insert(0) += 1;
            *by_arch_cap
                .entry((cap.clone(), item.get_str("arch").unwrap().to_string()))
                .or_insert(0) += 1;
            let family = item
                .get_str("family")
                .filter(|f| !f.is_empty())
                .unwrap_or("(unassigned)")
                .to_string();
            by_family_cap.entry(cap).or_default().insert(family);
        }
    }
    for cap in CAPABILITY_ORDER {
        let entry = pv_path(&report, &["counts", "by_capability", cap]);
        assert_eq!(
            pv_i64(entry, &["obligations"]),
            *by_cap.get(cap).unwrap_or(&0),
            "{cap}"
        );
        for arch in ["arm", "x86"] {
            assert_eq!(
                pv_i64(entry, &["by_arch", arch]),
                *by_arch_cap
                    .get(&(cap.to_string(), arch.to_string()))
                    .unwrap_or(&0),
                "{cap}/{arch}"
            );
        }
        assert_eq!(
            pv_i64(entry, &["distinct_families"]),
            by_family_cap.get(cap).map(|s| s.len()).unwrap_or(0) as i64,
            "{cap}"
        );
    }
    let graph = obj_get(&report, "capability_dependency_graph");
    assert_eq!(*graph, graph_doc());
    assert_eq!(graph.get_str("schema"), Some(cf::GRAPH_SCHEMA));
    let nodes = graph
        .get("capability_nodes")
        .and_then(PValue::as_arr)
        .unwrap();
    assert_eq!(nodes.len(), CAPABILITY_ORDER.len());
    let node_ids: BTreeSet<String> = nodes
        .iter()
        .map(|n| n.get_str("id").unwrap().to_string())
        .collect();
    let capability_names: BTreeSet<String> = cf::CAPABILITIES
        .iter()
        .map(|c| c.name.to_string())
        .collect();
    assert_eq!(node_ids, capability_names);
    for edge in graph.get("edges").and_then(PValue::as_arr).unwrap() {
        let from = edge.get_str("from").unwrap();
        let to = edge.get_str("to").unwrap();
        assert!(node_ids.contains(from));
        assert!(node_ids.contains(to));
        assert_eq!(edge.get_str("kind"), Some("declared_prerequisite"));
        assert_eq!(edge.get_bool("measured"), Some(false));
    }
    let mut expected_map: Vec<(String, PValue)> = Vec::new();
    for cap in CAPABILITY_ORDER {
        let mut tasks: Vec<String> = obligations
            .iter()
            .filter(|item| {
                item.get("missing_capabilities")
                    .and_then(PValue::as_arr)
                    .unwrap()
                    .iter()
                    .any(|v| v.as_str() == Some(cap))
            })
            .map(|item| item.get_str("task").unwrap().to_string())
            .collect();
        tasks.sort();
        expected_map.push((
            cap.to_string(),
            PValue::Arr(tasks.into_iter().map(PValue::Str).collect()),
        ));
    }
    assert_eq!(
        *obj_get(graph, "capability_to_obligations"),
        PValue::Obj(expected_map)
    );
    let edge_sum: i64 = obj_members(obj_get(graph, "capability_to_obligations"))
        .iter()
        .map(|(_, v)| v.as_arr().unwrap().len() as i64)
        .sum();
    assert_eq!(
        pv_i64(graph, &["counts", "capability_obligation_edges"]),
        edge_sum
    );
}

#[test]
fn leverage_recomputes_from_formula_and_labels() {
    let report = report();
    let entries: BTreeMap<String, &PValue> = pv_arr(&report, &["leverage", "entries"])
        .iter()
        .map(|e| (e.get_str("capability").unwrap().to_string(), e))
        .collect();
    let obligations = pv_arr(&report, &["obligations"]);
    for cap in CAPABILITY_ORDER {
        let entry = entries[cap];
        let reach: f64 = obligations
            .iter()
            .filter(|item| {
                item.get("missing_capabilities")
                    .and_then(PValue::as_arr)
                    .unwrap()
                    .iter()
                    .any(|v| v.as_str() == Some(cap))
            })
            .map(|item| {
                1.0 / item
                    .get("missing_capabilities")
                    .and_then(PValue::as_arr)
                    .unwrap()
                    .len() as f64
            })
            .sum();
        let weighted = entry.get_f64("weighted_reach").unwrap();
        assert!(
            (weighted - (reach * 1e6).round() / 1e6).abs() < 1e-6,
            "{cap}"
        );
        let cost = entry.get_f64("estimated_cost").unwrap();
        let score = entry.get_f64("leverage_score").unwrap();
        assert!(
            (score - ((reach / cost) * 1e6).round() / 1e6).abs() < 1e-6,
            "{cap}"
        );
        let spec = cf::cap_spec(cap).unwrap();
        assert_eq!(entry.get_i64("estimated_cost"), Some(spec.cost));
        assert_eq!(
            entry
                .get("labels")
                .and_then(|l| l.get_str("weighted_reach")),
            Some("heuristic_not_measured")
        );
        assert_eq!(
            entry
                .get("labels")
                .and_then(|l| l.get_str("leverage_score")),
            Some("heuristic_not_measured")
        );
    }
    let ranks: Vec<i64> = pv_arr(&report, &["leverage", "entries"])
        .iter()
        .map(|e| e.get_i64("rank").unwrap())
        .collect();
    assert_eq!(ranks, (1..=ranks.len() as i64).collect::<Vec<_>>());
    let scores: Vec<f64> = pv_arr(&report, &["leverage", "entries"])
        .iter()
        .map(|e| e.get_f64("leverage_score").unwrap())
        .collect();
    let mut sorted = scores.clone();
    sorted.sort_by(|a, b| b.partial_cmp(a).unwrap());
    assert_eq!(scores, sorted);
    assert!(
        json_text(obj_get(&report, "definitions")).contains("heuristic_equal_share_not_measured")
    );
    assert_eq!(
        report
            .get("leverage")
            .and_then(|l| l.get_bool("heuristic_only")),
        Some(true)
    );
    assert_eq!(
        report
            .get("leverage")
            .and_then(|l| l.get_bool("not_a_guarantee")),
        Some(true)
    );
}

#[test]
fn refusal_overlay_and_auxiliary_metadata() {
    let report = report();
    let c = obj_get(&report, "counts");
    assert_eq!(pv_i64(c, &["refusal_overlay_rows"]), 55);
    let stages = obj_get(c, "refusal_overlay_by_stage");
    assert_eq!(stages.get_i64("close"), Some(35));
    assert_eq!(stages.get_i64("parse"), Some(2));
    assert_eq!(stages.get_i64("registry"), Some(12));
    assert_eq!(stages.get_i64("structure"), Some(6));
    let overlay: Vec<&PValue> = pv_arr(&report, &["obligations"])
        .iter()
        .filter(|o| {
            o.get("refusal_overlay")
                .map(|v| !v.is_null())
                .unwrap_or(false)
        })
        .collect();
    assert_eq!(overlay.len(), 55);
    for item in &overlay {
        let overlay = item.get("refusal_overlay").unwrap();
        let stage = overlay.get_str("stage").unwrap();
        assert!(["close", "parse", "registry", "structure"].contains(&stage));
        assert!(overlay.get_str("source").unwrap().starts_with("research/"));
        assert!(!overlay
            .get("capabilities")
            .and_then(PValue::as_arr)
            .unwrap()
            .is_empty());
    }
    let aux = pv_path(&report, &["auxiliary_metadata", "auxiliary_blockers"]);
    assert_eq!(pv_i64(aux, &["evidence_refusals", "rows"]), 33);
    assert_eq!(
        pv_i64(
            aux,
            &[
                "evidence_refusals",
                "class_counts",
                "forbidden/target-local"
            ]
        ),
        33
    );
    assert_eq!(
        pv_i64(aux, &["evidence_record_completeness", "rows"]),
        coverage_census().1
    );
    assert_eq!(
        pv_i64(aux, &["evidence_record_completeness", "gap_rows"]),
        33
    );
    assert_eq!(pv_i64(aux, &["evidence_record_completeness", "gaps"]), 246);
    let aux_counts = obj_get(aux, "auxiliary_blockers_by_capability");
    assert_eq!(aux_counts.get_i64("evidence_admission"), Some(231));
    assert_eq!(aux_counts.get_i64("kernel_closure"), Some(33));
    assert_eq!(aux_counts.get_i64("certificate_construction"), Some(15));
}

#[test]
fn protected_population_is_aggregate_only() {
    let report = report();
    let protected = obj_get(&report, "protected_population_isolation");
    assert_eq!(protected.get_bool("aggregate_only"), Some(true));
    for key in [
        "used_for_capability_assignment",
        "used_for_leverage_weights_or_costs",
        "used_for_ranking_priority",
        "per_target_protected_ids_emitted_in_leverage",
    ] {
        assert_eq!(protected.get_bool(key), Some(false), "{key}");
    }
    let meta = pv_path(
        &report,
        &["auxiliary_metadata", "evidence_and_population_metadata"],
    );
    for (path, entry) in obj_members(meta) {
        let summary = entry.get("summary").cloned().unwrap_or(PValue::Null);
        if summary.as_obj().is_some() {
            assert!(summary.get("v4_eligible_ids_sorted").is_none(), "{path}");
            assert!(summary.get("tasks").is_none(), "{path}");
            assert!(
                !matches!(summary.get("rows"), Some(PValue::Arr(_))),
                "{path}"
            );
        }
    }
    assert_eq!(
        report.get_str("scope"),
        Some("public_committed_metadata_only")
    );
    let caveats = pv_arr(&report, &["caveats"]);
    assert!(caveats.iter().any(|c| c
        .as_str()
        .map(|s| s.contains("Protected targets"))
        .unwrap_or(false)));
    assert!(caveats.iter().any(|c| c
        .as_str()
        .map(|s| s.to_lowercase().contains("heuristic"))
        .unwrap_or(false)));
}

#[test]
fn proof_exposure_zero_and_no_forbidden_inputs() {
    let report = report();
    let exposure = obj_get(&report, "proof_exposure");
    assert_eq!(exposure.get_i64("human_proof_files_opened"), Some(0));
    assert_eq!(exposure.get_bool("human_proof_access"), Some(false));
    assert_eq!(exposure.get_i64("proof_consultations_log_lines"), Some(0));
    let files = obj_get(obj_get(&report, "inputs"), "files");
    for (path, _) in obj_members(files) {
        let normalized = path.replace('\\', "/");
        assert!(!normalized.ends_with(".ml"), "{path}");
        assert!(!normalized.contains("/proofs/"), "{path}");
        assert!(!normalized.contains(".bench/"), "{path}");
        for marker in FORBIDDEN_PROOF_MARKERS {
            assert!(!normalized.contains(marker), "{path}");
        }
    }
}

#[test]
fn proof_guard_fails_closed() {
    // Ported refusal behaviour: a native guard refuses `.ml` and forbidden
    // proof-marker paths before reading, and accepts ordinary public inputs.
    // The report structure/allowlist checks are retained below.
    let tmp = TempDir::new("cf-guard");
    let ml = tmp.path().join("secret.ml");
    fs::write(&ml, "let x = 1;;\n").unwrap();
    let err = cf::guarded_read_to_string(&ml).expect_err("proof .ml must be refused");
    assert!(
        err.contains("forbidden proof path open"),
        "unexpected refusal: {err}"
    );
    assert!(cf::guarded_read(&ml).is_err());
    let forbidden = tmp
        .path()
        .join(".bench")
        .join("s2n-bignum")
        .join("obj.json");
    fs::create_dir_all(forbidden.parent().unwrap()).unwrap();
    fs::write(&forbidden, "{}").unwrap();
    let err = cf::guarded_read_to_string(&forbidden)
        .expect_err("forbidden proof-marker path must be refused");
    assert!(
        err.contains("forbidden proof path open"),
        "unexpected refusal: {err}"
    );
    let allowed = tmp.path().join("public.json");
    fs::write(&allowed, "{\"ok\":true}").unwrap();
    assert_eq!(
        cf::guarded_read_to_string(&allowed).unwrap(),
        "{\"ok\":true}"
    );
    assert!(cf::check_proof_path(&allowed).is_ok());

    let report = report();
    let exposure = obj_get(&report, "proof_exposure");
    assert_eq!(exposure.get_str("guard"), Some("fail_closed_audit_hook"));
    let patterns: Vec<String> = pv_arr(exposure, &["forbidden_patterns"])
        .iter()
        .map(|v| v.as_str().unwrap().to_string())
        .collect();
    for marker in [
        "/proofs/",
        "/.bench/ml_files/",
        "/.bench/toplevel-thms/",
        "*.ml",
    ] {
        assert!(patterns.contains(&marker.to_string()), "missing {marker}");
    }
    let inputs = cf::collect_input_paths(&repo_root()).unwrap();
    assert!(!inputs.is_empty());
    for path in inputs {
        let normalized = path.replace('\\', "/");
        assert!(!normalized.ends_with(".ml"), "{path}");
        assert!(!normalized.contains("/proofs/"), "{path}");
        assert!(!normalized.contains(".bench/"), "{path}");
    }
}

#[test]
fn rebuild_is_byte_identical_on_temp_tree() {
    let tmp = TempDir::new("cf-rebuild");
    copy_inputs(tmp.path());
    let root_s = tmp.path().to_string_lossy().into_owned();
    let expected_unsupported = coverage_census().2.to_string();
    let first = run_tool(
        &[
            "--root",
            &root_s,
            "--expect-unsupported",
            &expected_unsupported,
        ],
        &repo_root(),
    );
    assert_eq!(first.code, 0, "{}", first.combined());
    let paths = [
        tmp.path().join("research/axis-a/coverage-frontier.json"),
        tmp.path().join("research/axis-a/coverage-frontier.md"),
        tmp.path()
            .join("research/axis-a/capability-dependency-graph.json"),
        tmp.path().join("research/axis-a/capability-portfolio.json"),
    ];
    let first_bytes: Vec<Vec<u8>> = paths.iter().map(|p| fs::read(p).unwrap()).collect();
    let second = run_tool(
        &[
            "--root",
            &root_s,
            "--expect-unsupported",
            &expected_unsupported,
        ],
        &repo_root(),
    );
    assert_eq!(second.code, 0, "{}", second.combined());
    let second_bytes: Vec<Vec<u8>> = paths.iter().map(|p| fs::read(p).unwrap()).collect();
    assert_eq!(first_bytes, second_bytes);
    let committed = [
        repo_root().join("research/axis-a/coverage-frontier.json"),
        repo_root().join("research/axis-a/coverage-frontier.md"),
        repo_root().join("research/axis-a/capability-dependency-graph.json"),
        repo_root().join("research/axis-a/capability-portfolio.json"),
    ];
    for (index, path) in committed.iter().enumerate() {
        assert_eq!(
            first_bytes[index],
            fs::read(path).unwrap(),
            "{}",
            path.display()
        );
    }
    let checked = run_tool(&["--root", &root_s, "--check"], &repo_root());
    assert_eq!(checked.code, 0, "{}", checked.combined());
    let mut text = fs::read_to_string(&paths[0]).unwrap();
    text.push('\n');
    fs::write(&paths[0], text).unwrap();
    let drifted = run_tool(&["--root", &root_s, "--check"], &repo_root());
    assert_eq!(drifted.code, 1, "{}", drifted.combined());
    assert!(drifted.stderr.contains("stale output"));
}

#[test]
fn mismatched_expectation_is_refused() {
    let wrong = (coverage_census().2 + 1).to_string();
    let result = run_tool(&["--expect-unsupported", &wrong], &repo_root());
    assert_eq!(result.code, 2);
    assert!(result.stderr.contains("coverage_frontier: refused:"));
}

#[test]
fn level2_diagnostic_refinement_and_provenance() {
    let report = report();
    let level2 = obj_get(&report, "level2_diagnostic_refinement");
    assert_eq!(
        level2.get_i64("obligations_with_diagnostic_evidence"),
        Some(55)
    );
    let failure_sum: i64 = obj_members(obj_get(level2, "failure_kind_counts"))
        .iter()
        .map(|(_, v)| v.as_i64().unwrap())
        .sum();
    assert_eq!(failure_sum, 55);
    assert_eq!(
        pv_i64(level2, &["sources", "observation_refusal_sources", "count"]),
        34
    );
    assert_eq!(
        pv_i64(level2, &["sources", "observation_refusal_sources", "rows"]),
        34
    );
    assert_eq!(
        pv_i64(
            level2,
            &[
                "sources",
                "observation_refusal_sources",
                "unsupported_tasks_affected"
            ]
        ),
        0
    );
    assert_eq!(
        pv_arr(level2, &["sources", "construction_record_sources"]).len(),
        21
    );
    let has_rule = pv_arr(&report, &["obligations"]).iter().any(|o| {
        pv_arr(o, &["refinement_provenance"])
            .iter()
            .any(|r| r.get_str("rule") == Some("diagnostic_signature_extraction"))
    });
    assert!(has_rule);
    let mut additions: BTreeMap<String, i64> = BTreeMap::new();
    let mut obligations_with_additions = 0i64;
    let order: Vec<String> = CAPABILITY_ORDER.iter().map(|s| s.to_string()).collect();
    for obligation in pv_arr(&report, &["obligations"]) {
        let task = obligation.get_str("task").unwrap();
        let baseline: BTreeSet<String> = obligation
            .get("missing_capabilities")
            .and_then(PValue::as_arr)
            .unwrap()
            .iter()
            .map(|v| v.as_str().unwrap().to_string())
            .collect();
        let refined_arr: Vec<String> = obligation
            .get("refined_parent_capabilities")
            .and_then(PValue::as_arr)
            .unwrap()
            .iter()
            .map(|v| v.as_str().unwrap().to_string())
            .collect();
        let refined: BTreeSet<String> = refined_arr.iter().cloned().collect();
        assert!(baseline.is_subset(&refined), "{task}");
        let mut sorted_refined = refined_arr.clone();
        sorted_refined.sort_by_key(|c| order.iter().position(|x| x == c).unwrap());
        assert_eq!(refined_arr, sorted_refined, "{task}");
        let mut added: Vec<String> = refined.difference(&baseline).cloned().collect();
        added.sort_by_key(|c| order.iter().position(|x| x == c).unwrap());
        if !added.is_empty() {
            obligations_with_additions += 1;
        }
        for cap in &added {
            *additions.entry(cap.clone()).or_insert(0) += 1;
        }
        let signature = obligation.get("diagnostic_evidence").unwrap();
        if !signature.is_null() {
            assert!(signature.get("reason").is_none(), "{task}");
            let source = obj_get(signature, "source");
            assert_eq!(
                source.get_str("path"),
                obligation
                    .get("refusal_overlay")
                    .and_then(|r| r.get_str("source"))
            );
            assert!(source.get("field").and_then(PValue::as_str).is_some());
            let line = source.get_i64("line").unwrap();
            let text =
                fs::read_to_string(repo_root().join(source.get_str("path").unwrap())).unwrap();
            assert!(1 <= line && line <= text.lines().count() as i64);
            let rendered = json_text(signature);
            assert!(!rendered.contains("head=0x"));
            assert!(!rendered.contains("counter="));
        }
        for record in pv_arr(obligation, &["refinement_provenance"]) {
            let source = obj_get(record, "source");
            assert!(source.get("path").is_some());
            assert!(source.get("field").is_some());
            let line = source.get_i64("line").unwrap();
            let text =
                fs::read_to_string(repo_root().join(source.get_str("path").unwrap())).unwrap();
            assert!(
                1 <= line && line <= text.lines().count() as i64,
                "{record:?}"
            );
        }
    }
    let expected_counts: BTreeMap<String, i64> =
        obj_members(obj_get(level2, "parent_capability_addition_counts"))
            .iter()
            .map(|(k, v)| (k.clone(), v.as_i64().unwrap()))
            .collect();
    let got_counts: BTreeMap<String, i64> = additions.into_iter().collect();
    assert_eq!(got_counts, expected_counts);
    let sum: i64 = got_counts.values().sum();
    assert_eq!(
        level2.get_i64("parent_capability_additions_total"),
        Some(sum)
    );
    assert_eq!(
        level2.get_i64("obligations_with_parent_additions"),
        Some(obligations_with_additions)
    );
}

#[test]
fn primitive_decomposition_invariants_and_rules() {
    let report = report();
    let prim = obj_get(&report, "primitive_decomposition");
    assert_eq!(prim.get_i64("baseline_parent_obligations"), Some(605));
    assert_eq!(prim.get_i64("refined_parent_obligations"), Some(605));
    assert_eq!(prim.get_i64("obligations_with_primitives"), Some(605));
    assert_eq!(
        pv_path(prim, &["rollup"])
            .get_bool("union_of_primitive_obligations_equals_refined_parent_obligations"),
        Some(true)
    );
    assert_eq!(prim.get_i64("fallback_obligations"), Some(0));
    let count_keys: BTreeSet<String> = obj_members(obj_get(prim, "counts_by_primitive"))
        .iter()
        .map(|(k, _)| k.clone())
        .collect();
    let primitive_names: BTreeSet<String> =
        cf::PRIMITIVES.iter().map(|p| p.name.to_string()).collect();
    assert_eq!(count_keys, primitive_names);
    let mut primitive_counts: BTreeMap<String, i64> = BTreeMap::new();
    let p_order: Vec<String> = PRIMITIVE_ORDER.iter().map(|s| s.to_string()).collect();
    for obligation in pv_arr(&report, &["obligations"]) {
        let task = obligation.get_str("task").unwrap();
        let has_bound = obligation
            .get("refined_parent_capabilities")
            .and_then(PValue::as_arr)
            .unwrap()
            .iter()
            .any(|v| v.as_str() == Some("bound_derivation"));
        let primitives: Vec<String> = obligation
            .get("bound_derivation_primitives")
            .and_then(PValue::as_arr)
            .unwrap()
            .iter()
            .map(|v| v.as_str().unwrap().to_string())
            .collect();
        if has_bound {
            assert!(!primitives.is_empty(), "{task}");
            let mut sorted = primitives.clone();
            sorted.sort_by_key(|p| p_order.iter().position(|x| x == p).unwrap());
            assert_eq!(primitives, sorted, "{task}");
            assert!(
                !pv_arr(obligation, &["refinement_provenance"]).is_empty(),
                "{task}"
            );
            for primitive in &primitives {
                *primitive_counts.entry(primitive.clone()).or_insert(0) += 1;
            }
        } else {
            assert!(primitives.is_empty(), "{task}");
        }
        for rule in pv_arr(obligation, &["decomposition_rules"]) {
            let rule = rule.as_str().unwrap();
            assert!(
                DECLARED_RULES.contains(&rule) || rule.starts_with("diag_"),
                "{task}: {rule}"
            );
        }
    }
    let expected_incidences: i64 = primitive_counts.values().sum();
    assert_eq!(
        prim.get_i64("primitive_membership_incidences"),
        Some(expected_incidences)
    );
    for (name, entry) in obj_members(obj_get(prim, "counts_by_primitive")) {
        assert_eq!(
            entry.get_i64("obligations"),
            primitive_counts.get(name).copied().or(Some(0)),
            "{name}"
        );
    }
    let graph = obj_get(&report, "capability_dependency_graph");
    assert_eq!(
        graph
            .get("primitive_nodes")
            .and_then(PValue::as_arr)
            .unwrap()
            .len(),
        cf::PRIMITIVES.len()
    );
    assert_eq!(
        graph
            .get("primitive_edges")
            .and_then(PValue::as_arr)
            .unwrap()
            .len(),
        cf::PRIMITIVES.len()
    );
    let mut expected_prim_map: Vec<(String, PValue)> = Vec::new();
    for primitive in PRIMITIVE_ORDER {
        let mut tasks: Vec<String> = pv_arr(&report, &["obligations"])
            .iter()
            .filter(|o| {
                o.get("bound_derivation_primitives")
                    .and_then(PValue::as_arr)
                    .unwrap()
                    .iter()
                    .any(|v| v.as_str() == Some(primitive))
            })
            .map(|o| o.get_str("task").unwrap().to_string())
            .collect();
        tasks.sort();
        expected_prim_map.push((
            primitive.to_string(),
            PValue::Arr(tasks.into_iter().map(PValue::Str).collect()),
        ));
    }
    assert_eq!(
        *obj_get(graph, "primitive_to_obligations"),
        PValue::Obj(expected_prim_map)
    );

    let bd: BTreeSet<String> = ["bound_derivation".to_string()].into_iter().collect();
    let nonword =
        cf::select_bound_primitives("mod", "p521_9", &bd, None, &["p_521".to_string()]).unwrap();
    assert!(nonword
        .primitives
        .contains(&"nonword_aligned_modulus_folding".to_string()));
    assert!(nonword
        .metadata_rules
        .iter()
        .any(|(rule, _)| rule == "rule_nonword_modulus"));
    let bd_ar: BTreeSet<String> = ["bound_derivation", "arithmetic_recognition"]
        .iter()
        .map(|s| s.to_string())
        .collect();
    let mul =
        cf::select_bound_primitives("mul", "8_16", &bd_ar, None, &["p_521".to_string()]).unwrap();
    assert!(mul
        .primitives
        .contains(&"nonlinear_product_envelopes".to_string()));
    let conditional = cf::select_bound_primitives("cmadd", "", &bd, None, &[]).unwrap();
    assert!(conditional
        .primitives
        .contains(&"conditional_correction_bounds".to_string()));
    let bd_inv: BTreeSet<String> = ["bound_derivation", "invariant_synthesis"]
        .iter()
        .map(|s| s.to_string())
        .collect();
    let inductive = cf::select_bound_primitives("word", "divstep59", &bd_inv, None, &[]).unwrap();
    assert!(inductive
        .primitives
        .contains(&"inductive_range_preservation".to_string()));
    let fallback = cf::select_bound_primitives("unrecognised_op", "", &bd, None, &[]).unwrap();
    assert!(fallback
        .metadata_rules
        .iter()
        .any(|(rule, _)| rule == "rule_fallback_core_bound"));

    let reason = "REFUSED at close: \"x\" parses as modular_square_root \
(operands: n modulo p_521 -> z (4 limbs)); no constructor is registered - needs square root witness \
(head=0x1234 counter=R1)";
    let signature = cf::extract_structural_signature(
        "close",
        "no_constructor_registered",
        reason,
        "fixture.json",
        "tasks[0].reason",
        3,
        true,
    )
    .unwrap();
    assert_eq!(
        signature.value.get_str("parsed_shape"),
        Some("modular_square_root")
    );
    let rendered = json_text(&signature.value);
    assert!(!rendered.contains("head=0x"));
    assert!(!rendered.contains("counter="));
    let additions: BTreeSet<String> = cf::diagnostic_parent_additions(Some(&signature))
        .into_iter()
        .map(|(cap, _)| cap)
        .collect();
    assert!(additions.contains("modular_reduction"));
    let bd_mod: BTreeSet<String> = ["bound_derivation", "modular_reduction"]
        .iter()
        .map(|s| s.to_string())
        .collect();
    let selected = cf::select_bound_primitives(
        "mod",
        "p521",
        &bd_mod,
        Some(&signature),
        &["p_521".to_string()],
    )
    .unwrap();
    assert!(selected
        .primitives
        .contains(&"quotient_error_bounds".to_string()));
    assert!(selected
        .primitives
        .contains(&"nonword_aligned_modulus_folding".to_string()));
    assert!(!selected.diagnostic_rules.is_empty());
}

#[test]
fn and_or_semantics_and_portfolio_optimality() {
    let report = report();
    let portfolio = obj_get(&report, "capability_portfolio");
    assert_eq!(*portfolio, portfolio_doc());
    assert_eq!(portfolio.get_str("schema"), Some(cf::PORTFOLIO_SCHEMA));
    let hypergraph = obj_get(portfolio, "hypergraph");
    let expected_unsupported = coverage_census().2;
    assert_eq!(
        pv_i64(hypergraph, &["counts", "obligations"]),
        expected_unsupported
    );
    assert_eq!(pv_i64(hypergraph, &["counts", "or_alternative_groups"]), 0);
    let groups = pv_arr(hypergraph, &["requirement_groups"]);
    let group_sum: i64 = groups
        .iter()
        .map(|g| g.get_i64("obligation_count").unwrap())
        .sum();
    assert_eq!(group_sum, expected_unsupported);
    for group in groups {
        assert_eq!(group.get_str("model"), Some("and_only"));
        let routes = pv_arr(group, &["routes"]);
        assert_eq!(routes.len(), 1);
        assert_eq!(
            *obj_get(group, "routes").as_arr().unwrap().first().unwrap(),
            *obj_get(group, "requirement_signature")
        );
    }
    let selectable: BTreeMap<String, &PValue> = pv_arr(portfolio, &["selectable_items"])
        .iter()
        .map(|item| (item.get_str("id").unwrap().to_string(), item))
        .collect();
    let mut any_overcount = false;
    for entry in pv_arr(portfolio, &["portfolios"]) {
        let budget = frac_from_pv(obj_get(entry, "budget"));
        let total = frac_from_pv(obj_get(entry, "total_cost_exact"));
        assert!(total.cmp_frac(budget) != std::cmp::Ordering::Greater);
        let selected: BTreeSet<String> = pv_arr(entry, &["selected_items"])
            .iter()
            .map(|v| v.as_str().unwrap().to_string())
            .collect();
        let mut cost = cf::Frac::int(0);
        for item in &selected {
            cost = cost.add(frac_from_pv(obj_get(selectable[item], "effective_cost")));
        }
        assert_eq!(cost, total);
        let unlocked: i64 = groups
            .iter()
            .filter(|group| {
                pv_arr(group, &["requirement_signature"])
                    .iter()
                    .all(|req| selected.contains(req.as_str().unwrap()))
            })
            .map(|group| group.get_i64("obligation_count").unwrap())
            .sum();
        assert_eq!(
            entry.get_i64("unlocked_obligations"),
            Some(unlocked),
            "budget {}",
            budget.to_string_py()
        );
        let credit = entry
            .get_f64("equal_share_single_item_credit_sum_if_ranked_independently")
            .unwrap();
        assert!(credit >= unlocked as f64);
        if credit > unlocked as f64 {
            any_overcount = true;
        }
    }
    assert!(any_overcount);
    let toy = obj_get(portfolio, "single_capability_illustration");
    assert_eq!(
        toy.get_str("label"),
        Some("illustrative_synthetic_not_measured")
    );
    assert_eq!(toy.get_i64("single_item_ranked_pair_unlocked"), Some(1));
    assert_eq!(toy.get_i64("optimal_pair_unlocked"), Some(2));

    let items: Vec<String> = ["A", "B", "C", "D"].iter().map(|s| s.to_string()).collect();
    let mut costs: BTreeMap<String, cf::Frac> = BTreeMap::new();
    costs.insert("A".into(), cf::Frac::int(1));
    costs.insert("B".into(), cf::Frac::int(1));
    costs.insert("C".into(), cf::Frac::int(2));
    costs.insert("D".into(), cf::Frac::int(1));
    let group = |routes: Vec<&[&str]>, count: i64| cf::ReqGroup {
        requirements: Vec::new(),
        routes: routes
            .into_iter()
            .map(|r| r.iter().map(|s| s.to_string()).collect())
            .collect(),
        obligation_count: count,
        by_arch: BTreeMap::new(),
        by_family: BTreeMap::new(),
    };
    let groups = vec![
        group(vec![&["A", "B"]], 3),
        group(vec![&["C"]], 2),
        group(vec![&["B", "C"], &["A", "D"]], 4),
        group(vec![&["D"]], 1),
    ];
    for budget in [0i64, 1, 2, 3, 4] {
        let result =
            cf::optimise_portfolio_for_budget(&items, &costs, &groups, cf::Frac::int(budget))
                .unwrap();
        let mut best: Option<(i64, i64, Vec<String>)> = None;
        for mask in 0usize..(1usize << items.len()) {
            let selected: Vec<String> = items
                .iter()
                .enumerate()
                .filter(|(i, _)| mask & (1 << i) != 0)
                .map(|(_, item)| item.clone())
                .collect();
            let total: i64 = selected
                .iter()
                .map(|item| match item.as_str() {
                    "C" => 2,
                    _ => 1,
                })
                .sum();
            if total > budget {
                continue;
            }
            let selected_set: BTreeSet<String> = selected.iter().cloned().collect();
            let unlocked: i64 = groups
                .iter()
                .filter(|g| {
                    g.routes
                        .iter()
                        .any(|route| route.iter().all(|req| selected_set.contains(req)))
                })
                .map(|g| g.obligation_count)
                .sum();
            let mut sorted = selected.clone();
            sorted.sort();
            let better = match &best {
                None => true,
                Some((bu, bt, bs)) => {
                    unlocked > *bu
                        || (unlocked == *bu && total < *bt)
                        || (unlocked == *bu && total == *bt && sorted < *bs)
                }
            };
            if better {
                best = Some((unlocked, total, sorted));
            }
        }
        let (bu, bt, bs) = best.unwrap();
        assert_eq!(result.get_i64("unlocked_obligations"), Some(bu));
        assert_eq!(
            frac_from_pv(obj_get(&result, "total_cost_exact")),
            cf::Frac::int(bt)
        );
        let mut got: Vec<String> = pv_arr(&result, &["selected_items"])
            .iter()
            .map(|v| v.as_str().unwrap().to_string())
            .collect();
        got.sort();
        assert_eq!(got, bs);
    }
    let or_group = || cf::ReqGroup {
        requirements: Vec::new(),
        routes: vec![vec!["A".into()], vec!["B".into()]],
        obligation_count: 1,
        by_arch: BTreeMap::new(),
        by_family: BTreeMap::new(),
    };
    let mut small_costs = BTreeMap::new();
    small_costs.insert("A".into(), cf::Frac::int(1));
    small_costs.insert("B".into(), cf::Frac::int(1));
    let res = cf::optimise_portfolio_for_budget(
        &["A".to_string(), "B".to_string()],
        &small_costs,
        &[or_group()],
        cf::Frac::int(1),
    )
    .unwrap();
    assert_eq!(res.get_i64("unlocked_obligations"), Some(1));
    let and_group = cf::ReqGroup {
        requirements: Vec::new(),
        routes: vec![vec!["A".into(), "B".into()]],
        obligation_count: 1,
        by_arch: BTreeMap::new(),
        by_family: BTreeMap::new(),
    };
    let res = cf::optimise_portfolio_for_budget(
        &["A".to_string(), "B".to_string()],
        &small_costs,
        &[and_group],
        cf::Frac::int(1),
    )
    .unwrap();
    assert_eq!(res.get_i64("unlocked_obligations"), Some(0));
}

#[test]
fn level4_calibration_provenance_and_ambiguity() {
    let report = report();
    let level4 = obj_get(&report, "level4_calibrated_costs");
    assert!(pv_i64(level4, &["sources", "measured_receipts_verified"]) >= 61);
    let calibrated: Vec<String> = pv_arr(level4, &["calibrated_capabilities"])
        .iter()
        .map(|v| v.as_str().unwrap().to_string())
        .collect();
    assert_eq!(
        calibrated,
        [
            "semantic_decoding",
            "relationship_discovery",
            "bound_derivation"
        ]
    );
    assert_eq!(pv_arr(level4, &["heuristic_only_capabilities"]).len(), 6);
    for (cap, entry) in obj_members(obj_get(level4, "capability_costs")) {
        assert_eq!(entry.get_str("capability"), Some(cap.as_str()));
        if entry.get_bool("cost_calibrated") == Some(true) {
            assert!(entry.get_i64("sample_count").unwrap() >= 5);
            assert!(entry
                .get("calibrated_cost")
                .map(|v| !v.is_null())
                .unwrap_or(false));
            let heuristic = entry.get_f64("heuristic_cost").unwrap();
            let median = pv_f64(entry, &["observed_elapsed_s", "median"]);
            let expected = py_round(0.5 * heuristic + 0.5 * (median / 600.0), 3);
            let calibrated_cost = entry.get_f64("calibrated_cost").unwrap();
            assert!((calibrated_cost - expected).abs() < 1e-3, "{cap}");
            assert_eq!(entry.get_f64("effective_cost"), Some(calibrated_cost));
            assert!(entry
                .get_str("effective_cost_label")
                .unwrap()
                .contains("blended_heuristic_and_observed"));
            assert!(!pv_arr(entry, &["observations"]).is_empty());
            for observation in pv_arr(entry, &["observations"]) {
                let receipt_path = repo_root().join(observation.get_str("receipt_path").unwrap());
                assert!(receipt_path.is_file());
                let digest = sha256::hex(&fs::read(&receipt_path).unwrap());
                assert_eq!(observation.get_str("receipt_sha256"), Some(digest.as_str()));
                let lines = fs::read_to_string(&receipt_path).unwrap().lines().count() as i64;
                let marker = observation.get_i64("marker_line").unwrap();
                assert!(1 <= marker && marker <= lines);
            }
        } else {
            assert!(entry
                .get("calibrated_cost")
                .map(|v| v.is_null())
                .unwrap_or(true));
            let heuristic = entry.get_f64("heuristic_cost").unwrap();
            assert_eq!(entry.get_f64("effective_cost"), Some(heuristic));
            assert!(entry
                .get_str("effective_cost_label")
                .unwrap()
                .contains("heuristic"));
            assert_eq!(entry.get_bool("cost_calibrated"), Some(false));
        }
    }
    for (primitive, entry) in obj_members(obj_get(level4, "primitive_cost_model")) {
        assert_eq!(
            entry.get_bool("cost_calibrated"),
            Some(false),
            "{primitive}"
        );
        assert!(entry
            .get_str("effective_cost_label")
            .unwrap()
            .contains("heuristic"));
    }
    let classification = obj_get(level4, "receipt_signature_classification");
    let mut used_receipts: BTreeSet<String> = BTreeSet::new();
    for cap in &calibrated {
        for observation in pv_arr(
            obj_get(obj_get(level4, "capability_costs"), cap),
            &["observations"],
        ) {
            used_receipts.insert(observation.get_str("receipt_path").unwrap().to_string());
        }
    }
    let zero = pv_i64(classification, &["zero_task_receipts", "count"]);
    let ambiguous = pv_i64(classification, &["ambiguous_task_receipts", "count"]);
    let excluded = pv_i64(
        classification,
        &["non_accepted_task_receipts_excluded", "count"],
    );
    assert_eq!(
        zero + ambiguous + excluded + used_receipts.len() as i64,
        pv_i64(level4, &["sources", "measured_receipts_verified"])
    );
    assert!(ambiguous >= 20);
    assert_eq!(excluded, 0);
    assert_eq!(
        pv_i64(level4, &["sources", "construction_records", "records"]),
        21
    );
    assert_eq!(
        pv_i64(level4, &["sources", "kernel_attempt_budget_table", "rows"]),
        20
    );
    assert_eq!(
        pv_i64(
            level4,
            &[
                "sources",
                "kernel_attempt_budget_table",
                "excluded_protected_outcome_rows_aggregate_only"
            ]
        ),
        1
    );
    let sealed_sum: i64 = pv_arr(level4, &["sources", "sealed_results_csv"])
        .iter()
        .map(|item| item.get_i64("rows").unwrap())
        .sum();
    assert_eq!(sealed_sum, 16);
    assert!(!pv_arr(level4, &["limitations"]).is_empty());
    assert!(!json_text(level4).contains("arm.bignum_tomont_p384"));
}

#[test]
fn metamorphic_noninterference_actual() {
    let document = cfm::build_document(&repo_root()).unwrap();
    for key in [
        "proof_checks_pass",
        "development_classifications_identical",
        "primitive_mappings_identical",
        "hypergraph_requirements_identical",
        "portfolio_selections_identical",
        "development_rankings_identical",
        "development_projection_identical",
        "protected_aggregate_changed",
    ] {
        assert_eq!(document.get_bool(key), Some(true), "{key}");
    }
    let changed: Vec<String> = pv_arr(&document, &["changed_sections"])
        .iter()
        .map(|v| v.as_str().unwrap().to_string())
        .collect();
    assert_eq!(changed, ["protected_aggregate"]);
    for (_, value) in obj_members(obj_get(&document, "privacy_checks")) {
        assert_eq!(value.as_bool(), Some(true));
    }
    assert_eq!(
        pv_str(&document, &["mutation", "kind"]),
        "protected_population_membership_metadata"
    );
    assert_eq!(pv_arr(&document, &["mutation", "mutated_files"]).len(), 3);
    assert_eq!(
        pv_path(&document, &["mutation"]).get_bool("development_inputs_held_fixed"),
        Some(true)
    );
    let committed = metamorphic_doc();
    assert_eq!(
        *obj_get(&committed, "baseline_section_hashes"),
        *obj_get(&document, "baseline_section_hashes")
    );
    assert_eq!(
        *obj_get(&committed, "mutated_section_hashes"),
        *obj_get(&document, "mutated_section_hashes")
    );
}

#[test]
fn malformed_and_missing_inputs_refused() {
    let tmp = TempDir::new("cf-malformed");
    let root_s = tmp.path().to_string_lossy().into_owned();
    // Missing referenced input file.
    copy_inputs(tmp.path());
    fs::remove_file(tmp.path().join("research/axis-a/sealed-refusals.json")).unwrap();
    let result = run_tool(&["--root", &root_s], &repo_root());
    assert_eq!(result.code, 2, "{}", result.combined());
    assert!(result.stderr.contains("coverage_frontier: refused:"));

    // Malformed refusal JSON.
    let tmp2 = TempDir::new("cf-malformed2");
    copy_inputs(tmp2.path());
    let root2 = tmp2.path().to_string_lossy().into_owned();
    fs::write(
        tmp2.path().join("research/axis-a/sealed-refusals.json"),
        "{not json",
    )
    .unwrap();
    let result = run_tool(&["--root", &root2], &repo_root());
    assert_eq!(result.code, 2, "{}", result.combined());
    assert!(result.stderr.contains("coverage_frontier: refused:"));

    // Malformed observation refusal record.
    let tmp3 = TempDir::new("cf-malformed3");
    copy_inputs(tmp3.path());
    let root3 = tmp3.path().to_string_lossy().into_owned();
    let mut observations: Vec<PathBuf> =
        fs::read_dir(tmp3.path().join("research/axis-a/observations"))
            .unwrap()
            .filter_map(|e| e.ok())
            .map(|e| e.path().join("refusal.json"))
            .filter(|p| p.is_file())
            .collect();
    observations.sort();
    fs::write(&observations[0], "{\"task\": \"x\"}").unwrap();
    let result = run_tool(&["--root", &root3], &repo_root());
    assert_eq!(result.code, 2, "{}", result.combined());
    assert!(result.stderr.contains("coverage_frontier: refused:"));

    // Malformed construction record.
    let tmp4 = TempDir::new("cf-malformed4");
    copy_inputs(tmp4.path());
    let root4 = tmp4.path().to_string_lossy().into_owned();
    let mut records: Vec<PathBuf> =
        fs::read_dir(tmp4.path().join("research/axis-a/construction-records"))
            .unwrap()
            .filter_map(|e| e.ok())
            .map(|e| e.path())
            .filter(|p| p.extension().and_then(|x| x.to_str()) == Some("json"))
            .collect();
    records.sort();
    fs::write(&records[0], "{\"schema\": \"wrong\"}").unwrap();
    let result = run_tool(&["--root", &root4], &repo_root());
    assert_eq!(result.code, 2, "{}", result.combined());
    assert!(result.stderr.contains("coverage_frontier: refused:"));

    // Tampered measured receipt SHA-256 is refused.
    let tmp5 = TempDir::new("cf-malformed5");
    copy_inputs(tmp5.path());
    let root5 = tmp5.path().to_string_lossy().into_owned();
    let marginal = parse_pv_file(&tmp5.path().join("research/axis-a/marginal-cost.json"));
    let measured = pv_arr(&marginal, &["receipts", "measured"]);
    let receipt_rel = measured
        .iter()
        .find(|entry| entry.get_str("status") == Some("measured"))
        .and_then(|entry| entry.get_str("path"))
        .expect("measured receipt");
    let receipt = tmp5.path().join(receipt_rel);
    let text = fs::read_to_string(&receipt).unwrap();
    fs::write(&receipt, format!("{text}\ntampered\n")).unwrap();
    let result = run_tool(&["--root", &root5], &repo_root());
    assert_eq!(result.code, 2, "{}", result.combined());
    assert!(result.stderr.contains("sha256 mismatch"));
}

#[test]
fn protected_target_privacy_extended() {
    let report = report();
    let protected = obj_get(&report, "protected_population_isolation");
    for key in [
        "per_target_protected_ids_emitted_in_portfolio",
        "used_for_diagnostic_refinement",
        "used_for_calibrated_costs",
    ] {
        assert_eq!(protected.get_bool(key), Some(false), "{key}");
    }
    for section in [
        obj_get(&report, "level2_diagnostic_refinement"),
        obj_get(&report, "level3_hypergraph_portfolio"),
        obj_get(&report, "level4_calibrated_costs"),
        obj_get(&report, "capability_portfolio"),
    ] {
        let text = json_text(section);
        assert!(!text.contains("v4_eligible_ids_sorted"));
        assert!(!text.contains("arm.bignum_tomont_p384"));
    }
    for rel in [
        "research/axis-a/coverage-frontier.json",
        "research/axis-a/capability-portfolio.json",
        "research/axis-a/coverage-frontier.md",
    ] {
        let text = fs::read_to_string(repo_root().join(rel)).unwrap();
        assert!(!text.contains(cfm::SENTINEL_ID), "{rel}");
    }
    for section in [
        obj_get(&report, "level3_hypergraph_portfolio"),
        obj_get(&report, "capability_portfolio"),
    ] {
        assert!(!json_text(section).contains(cfm::SENTINEL_SHAPE_CLASS));
    }
}

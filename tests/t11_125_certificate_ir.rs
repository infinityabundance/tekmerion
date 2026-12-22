//! T11.125.3 / .5 — shared certificate IR, compact DAG, canonical
//! serialization, fail-closed validation, schema conformance and streaming
//! replay with bounded live state.

use std::fs;
use std::path::PathBuf;
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};

use tekmerion::tools::certificate_ir::{
    build_demo_document, build_sharing_fixture, canonical_json_roundtrip_check, dependency_closure,
    dependent_closure, measure_sharing, memory_aware_plan, streaming_replay, validate_document,
    IrDocument, IrObject, NodeData, WeightedPremise, SCHEMA,
};
use tekmerion::tools::json::{self, Json};
use tekmerion::tools::schema_validate;

static COUNTER: AtomicU64 = AtomicU64::new(0);

fn repo() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn temp_dir(label: &str) -> PathBuf {
    let serial = COUNTER.fetch_add(1, Ordering::SeqCst);
    let path = std::env::temp_dir().join(format!(
        "tekmerion-t11125-ir-{label}-{}-{serial}",
        std::process::id()
    ));
    let _ = fs::remove_dir_all(&path);
    fs::create_dir_all(&path).unwrap();
    path
}

fn expect_error(doc: &IrDocument, code: &str) {
    let error = validate_document(doc).expect_err("document must be refused");
    assert_eq!(error.code, code, "unexpected refusal: {error}");
}

#[test]
fn demo_document_covers_every_node_variant_and_all_node_kinds_are_validated() {
    let doc = build_demo_document().expect("demo document");
    let summary = validate_document(&doc).expect("demo validates");
    assert_eq!(summary.node_count, 9);
    assert_eq!(summary.checked_nodes, 9);
    assert_eq!(summary.root_count, 7);
    let kinds: std::collections::BTreeSet<&str> =
        doc.nodes.values().map(|node| node.kind.name()).collect();
    for required in [
        "LinearCombination",
        "Inequality",
        "QuotientBound",
        "Congruence",
        "ProductIdentity",
        "RangePreservation",
        "Instantiation",
        "Composition",
    ] {
        assert!(kinds.contains(required), "missing node kind {required}");
    }
    // Shared premise/conclusion objects are referenced by compact identifiers.
    let text = doc.canonical_json();
    assert!(text.contains("\"schema\":\"tekmerion.certificate-ir/1\""));
    assert!(text.contains("\"kind\":\"Instantiation\""));
    assert!(text.contains("\"o_s_eq_xy\""));
    // Canonical serialization is deterministic and round trips.
    let parsed = IrDocument::from_canonical_json(&text).expect("round trip parse");
    assert_eq!(parsed.canonical_json(), text);
    assert_eq!(parsed.canonical_digest(), doc.canonical_digest());
    assert!(canonical_json_roundtrip_check(&doc).expect("roundtrip check"));
    assert_eq!(doc.canonicalize().canonical_json(), text);
}

#[test]
fn schema_accepts_canonical_document_and_rejects_malformed_structure() {
    let doc = build_demo_document().expect("demo");
    let schema_path = repo().join("schemas/tekmerion.certificate-ir.v1.json");
    schema_validate::validate_file(&schema_path, &doc.to_json())
        .expect("canonical demo document conforms to the schema");
    let empty = json::parse(
        br#"{"schema":"tekmerion.certificate-ir/1","objects":[],"nodes":[],"roots":[]}"#,
    )
    .expect("json");
    assert!(
        schema_validate::validate_file(&schema_path, &empty).is_err(),
        "empty nodes must fail minItems"
    );
    let extra = json::parse(
        br#"{"schema":"tekmerion.certificate-ir/1","objects":[],"nodes":[{"id":"n0","kind":"LinearCombination","deps":[],"conclusion":"o0","data":{},"extra":1}],"roots":[]}"#,
    )
    .expect("json");
    assert!(
        schema_validate::validate_file(&schema_path, &extra).is_err(),
        "additionalProperties must be refused"
    );
    let bad_kind = json::parse(
        br#"{"schema":"tekmerion.certificate-ir/1","objects":[],"nodes":[{"id":"n0","kind":"NotAKind","deps":[],"conclusion":"o0","data":{}}],"roots":[]}"#,
    )
    .expect("json");
    assert!(schema_validate::validate_file(&schema_path, &bad_kind).is_err());
}

#[test]
fn validator_refuses_tampered_conclusions_and_wrong_references_fail_closed() {
    // Tamper a linear combination coefficient.
    let mut doc = build_demo_document().expect("demo");
    if let NodeData::LinearCombination { terms } = &mut doc.nodes.get_mut("n_lc0").unwrap().data {
        terms[0].numerator = tekmerion::tools::big_math::BigInt::from_i64(2);
    }
    expect_error(&doc, "consequence-mismatch");

    // Wrong object kind in a product identity.
    let mut doc = build_demo_document().expect("demo");
    if let NodeData::ProductIdentity { left, .. } = &mut doc.nodes.get_mut("n_prod").unwrap().data {
        *left = "o_c2".to_string();
    }
    expect_error(&doc, "wrong-kind");

    // Tampered QuotientBound conclusion through a shared constant.
    let mut doc = build_demo_document().expect("demo");
    doc.objects.insert(
        "o_c159".to_string(),
        IrObject::Constant(tekmerion::tools::big_math::BigInt::from_i64(160)),
    );
    expect_error(&doc, "consequence-mismatch");

    // Congruence coefficient breaking divisibility by the modulus.
    let mut doc = build_demo_document().expect("demo");
    if let NodeData::Congruence { terms } = &mut doc.nodes.get_mut("n_cong").unwrap().data {
        terms[0].numerator = tekmerion::tools::big_math::BigInt::from_i64(2);
    }
    expect_error(&doc, "consequence-mismatch");

    // Congruence premise modulus not a multiple of the conclusion modulus.
    let mut doc = build_demo_document().expect("demo");
    if let Some(IrObject::Congruence { modulus, .. }) = doc.objects.get_mut("o_s_cong_target") {
        *modulus = "o_c3".to_string();
    }
    expect_error(&doc, "precondition-failed");

    // Negative inequality multiplier.
    let mut doc = build_demo_document().expect("demo");
    if let NodeData::Inequality { terms } = &mut doc.nodes.get_mut("n_ineq").unwrap().data {
        terms[1].numerator = tekmerion::tools::big_math::BigInt::from_i64(-1);
    }
    expect_error(&doc, "negative-inequality-multiplier");

    // Strict conclusion without a strict premise.
    let mut doc = build_demo_document().expect("demo");
    if let Some(IrObject::Inequality { strict, .. }) = doc.objects.get_mut("o_s_ineq_x3") {
        *strict = true;
    }
    expect_error(&doc, "consequence-mismatch");

    // Range conclusion does not cover the computed interval.
    let mut doc = build_demo_document().expect("demo");
    if let Some(IrObject::Range { upper, .. }) = doc.objects.get_mut("o_s_range_sum") {
        *upper = "o_c10".to_string();
    }
    expect_error(&doc, "consequence-mismatch");

    // Instantiation with a wrong substitution.
    let mut doc = build_demo_document().expect("demo");
    if let NodeData::Instantiation { substitution, .. } =
        &mut doc.nodes.get_mut("n_inst").unwrap().data
    {
        substitution[0].value = "o_f_x".to_string();
    }
    expect_error(&doc, "consequence-mismatch");

    // Instantiation with a missing substitution variable.
    let mut doc = build_demo_document().expect("demo");
    if let NodeData::Instantiation { substitution, .. } =
        &mut doc.nodes.get_mut("n_inst").unwrap().data
    {
        substitution.clear();
    }
    expect_error(&doc, "substitution-mismatch");

    // Product identity with a nonzero addend that does not match conclusion.
    let mut doc = build_demo_document().expect("demo");
    doc.objects.insert(
        "o_p_zero".to_string(),
        IrObject::Polynomial(tekmerion::tools::certificate_ir::Polynomial {
            constant: tekmerion::tools::big_math::BigInt::from_i64(2),
            terms: std::collections::BTreeMap::new(),
        }),
    );
    expect_error(&doc, "consequence-mismatch");

    // Wrong premise kind in LinearCombination.
    let mut doc = build_demo_document().expect("demo");
    if let NodeData::LinearCombination { terms } = &mut doc.nodes.get_mut("n_lc0").unwrap().data {
        terms[0].premise = "o_f_eq_xy".to_string();
    }
    expect_error(&doc, "wrong-kind");

    // Non-positive denominator.
    let mut doc = build_demo_document().expect("demo");
    if let NodeData::LinearCombination { terms } = &mut doc.nodes.get_mut("n_lc0").unwrap().data {
        terms[0].denominator = tekmerion::tools::big_math::BigInt::zero();
    }
    expect_error(&doc, "non-positive-denominator");
}

#[test]
fn missing_dependencies_unknown_references_and_cycles_are_refused() {
    // Missing object.
    let mut doc = build_demo_document().expect("demo");
    doc.objects.remove("o_f_eq_xy");
    expect_error(&doc, "unknown-object");

    // Missing node dependency.
    let mut doc = build_demo_document().expect("demo");
    doc.nodes.get_mut("n_comp").unwrap().deps.remove(0);
    expect_error(&doc, "missing-dependency");

    // Dependency referencing unknown node.
    let mut doc = build_demo_document().expect("demo");
    let node = doc.nodes.get_mut("n_comp").unwrap();
    node.deps.push("n_does_not_exist".to_string());
    node.normalize();
    expect_error(&doc, "missing-dependency");

    // Extra unused dependency.
    let mut doc = build_demo_document().expect("demo");
    doc.nodes
        .get_mut("n_ineq")
        .unwrap()
        .deps
        .push("n_lc0".to_string());
    expect_error(&doc, "unused-dependency");

    // Self dependency and cycle via Composition nodes.
    let mut cyclic = build_demo_document().expect("demo");
    cyclic.nodes.insert(
        "n_cycle_a".to_string(),
        tekmerion::tools::certificate_ir::IrNode::new(
            "n_cycle_a",
            vec!["n_cycle_b".to_string()],
            "o_s_eq_x2",
            NodeData::Composition {
                terms: vec![WeightedPremise::new(
                    "n_cycle_b",
                    tekmerion::tools::big_math::BigInt::one(),
                    tekmerion::tools::big_math::BigInt::one(),
                )],
            },
        ),
    );
    cyclic.nodes.insert(
        "n_cycle_b".to_string(),
        tekmerion::tools::certificate_ir::IrNode::new(
            "n_cycle_b",
            vec!["n_cycle_a".to_string()],
            "o_s_eq_x2",
            NodeData::Composition {
                terms: vec![WeightedPremise::new(
                    "n_cycle_a",
                    tekmerion::tools::big_math::BigInt::one(),
                    tekmerion::tools::big_math::BigInt::one(),
                )],
            },
        ),
    );
    expect_error(&cyclic, "cycle");

    let mut selfref = build_demo_document().expect("demo");
    selfref.nodes.insert(
        "n_self".to_string(),
        tekmerion::tools::certificate_ir::IrNode::new(
            "n_self",
            vec!["n_self".to_string()],
            "o_s_eq_x2",
            NodeData::Composition {
                terms: vec![WeightedPremise::new(
                    "n_self",
                    tekmerion::tools::big_math::BigInt::one(),
                    tekmerion::tools::big_math::BigInt::one(),
                )],
            },
        ),
    );
    expect_error(&selfref, "self-dependency");

    // Unknown root and non-canonical roots.
    let mut doc = build_demo_document().expect("demo");
    doc.set_roots(vec!["n_missing".to_string()]);
    expect_error(&doc, "unknown-node");
    let mut doc = build_demo_document().expect("demo");
    doc.roots = vec!["n_range".to_string(), "n_comp".to_string()];
    expect_error(&doc, "non-canonical-roots");

    // Duplicate node in JSON parsing.
    let doc = build_demo_document().expect("demo");
    let mut value = doc.to_json();
    if let Some(nodes) = value.get_mut("nodes").and_then(Json::as_array_mut) {
        let first = nodes[0].clone();
        nodes.push(first);
    }
    let error = IrDocument::from_json(&value).expect_err("duplicate node");
    assert_eq!(error.code, "duplicate-node");
}

#[test]
fn canonical_serialization_is_deterministic_and_rejects_malformed_json() {
    let doc = build_demo_document().expect("demo");
    let first = doc.canonical_json();
    let second = build_demo_document().expect("demo").canonical_json();
    assert_eq!(first, second);
    // Non-canonical decimal representation is refused.
    let bad = first.replacen("\"value\":\"0\"", "\"value\":\"00\"", 1);
    assert_ne!(bad, first);
    assert!(IrDocument::from_canonical_json(&bad).is_err());
    // Unknown top-level field is refused.
    let bad_schema = first.replace(SCHEMA, "tekmerion.certificate-ir/9");
    assert!(IrDocument::from_canonical_json(&bad_schema).is_err());
    // Schema roundtrip document still validates.
    let parsed = IrDocument::from_canonical_json(&first).expect("parse canonical");
    validate_document(&parsed).expect("validate parsed");
}

#[test]
fn structural_sharing_is_measured_against_expanded_representation() {
    let doc = build_demo_document().expect("demo");
    let sharing = measure_sharing(&doc, &doc.roots).expect("sharing");
    assert_eq!(sharing.unique_nodes, 9);
    assert_eq!(sharing.reachable_nodes, 9);
    assert_eq!(sharing.dependency_edges, 3);
    assert!(sharing.expanded_bytes > sharing.compact_bytes);
    assert!(sharing.expanded_node_occurrences > sharing.reachable_nodes);
    assert!(sharing.expanded_object_occurrences > sharing.reachable_objects);
    assert!(sharing.sharing_ratio_ppm > 0);

    let fanout = build_sharing_fixture(8).expect("fanout");
    let fanout_sharing = measure_sharing(&fanout, &fanout.roots).expect("fanout sharing");
    assert_eq!(fanout_sharing.unique_objects, 3);
    assert_eq!(fanout_sharing.unique_nodes, 8);
    assert_eq!(fanout_sharing.reachable_nodes, 8);
    assert!(fanout_sharing.expanded_bytes > fanout_sharing.compact_bytes);
    assert!(fanout_sharing.expanded_object_occurrences > fanout_sharing.reachable_objects);
    assert!(fanout_sharing.sharing_ratio_ppm > sharing.sharing_ratio_ppm);
    // Compact identifiers are used by reference, not recursive duplication.
    let compact_text = fanout.canonical_json();
    assert!(compact_text.contains("\"premise\":\"o_s_x2\""));
    assert_eq!(
        compact_text.matches("\"id\":\"o_s_x2\"").count(),
        1,
        "shared object declared once"
    );
}

#[test]
fn streaming_replay_releases_dead_nodes_and_premises_with_bounded_live_state() {
    let doc = build_demo_document().expect("demo");
    let report = streaming_replay(&doc, &doc.roots, None).expect("streaming replay");
    assert_eq!(report.reachable_nodes, 9);
    assert_eq!(report.reachable_objects, 39);
    assert_eq!(report.order.len(), 9);
    assert!(report.peak_live_bytes < report.retained_bytes);
    assert!(report.peak_live_nodes < report.reachable_nodes + 1);
    assert!(report.peak_live_nodes <= report.reachable_nodes);
    assert!(report.peak_live_objects <= report.reachable_objects);
    assert!(report.reclamation_events > 0);
    assert_eq!(report.total_allocated_bytes, report.retained_bytes);
    assert!(report.peak_reduction_ppm > 0);
    assert_eq!(report.final_retained_bytes, 0);
    // Topological order: every dependency precedes its consumer.
    let position: std::collections::BTreeMap<&str, usize> = report
        .order
        .iter()
        .enumerate()
        .map(|(index, id)| (id.as_str(), index))
        .collect();
    for (id, pos) in &position {
        for dep in &doc.nodes.get(*id).unwrap().deps {
            assert!(position[dep.as_str()] < *pos, "dep {dep} before {id}");
        }
    }
    // Bounded replay at the exact measured peak succeeds; one byte less fails
    // closed with a typed refusal.
    let bounded = streaming_replay(&doc, &doc.roots, Some(report.peak_live_bytes))
        .expect("bounded at exact peak");
    assert_eq!(bounded.peak_live_bytes, report.peak_live_bytes);
    let refused = streaming_replay(&doc, &doc.roots, Some(report.peak_live_bytes - 1))
        .expect_err("one byte below peak must refuse");
    assert_eq!(refused.code, "live-bound-exceeded");

    // Tampered document is refused before replay.
    let mut tampered = build_demo_document().expect("demo");
    if let NodeData::LinearCombination { terms } =
        &mut tampered.nodes.get_mut("n_lc0").unwrap().data
    {
        terms[0].numerator = tekmerion::tools::big_math::BigInt::from_i64(4);
    }
    let error = streaming_replay(&tampered, &tampered.roots, None).expect_err("tampered");
    assert_eq!(error.code, "consequence-mismatch");

    // Fanout replay shows the shared premise release after last use.
    let fanout = build_sharing_fixture(8).expect("fanout");
    let fanout_report = streaming_replay(&fanout, &fanout.roots, None).expect("fanout replay");
    assert!(fanout_report.peak_live_nodes <= fanout_report.reachable_nodes);
    assert!(fanout_report.peak_live_bytes <= fanout_report.retained_bytes);
    assert!(fanout_report.reclamation_events >= 8);
}

#[test]
fn foundation_hooks_support_closure_canonicalisation_and_memory_planning() {
    let doc = build_demo_document().expect("demo");
    let closure = dependency_closure(&doc, &doc.roots).expect("closure");
    assert!(closure.contains(&"n_lc0".to_string()));
    assert!(closure.contains(&"o_s_eq_xy".to_string()));
    let dependent = dependent_closure(&doc, &["o_f_eq_xy".to_string()]).expect("dependent");
    assert!(dependent.contains(&"n_lc0".to_string()));
    assert!(dependent.contains(&"n_comp".to_string()));
    assert!(dependent.contains(&"n_inst".to_string()));
    assert!(dependent.contains(&"n_ineq".to_string()));
    let unknown = dependent_closure(&doc, &["o_missing".to_string()]).expect_err("unknown");
    assert_eq!(unknown.code, "unknown-id");

    let sharing = measure_sharing(&doc, &doc.roots).expect("sharing");
    let plan = memory_aware_plan(&doc, &doc.roots).expect("memory plan");
    assert_eq!(
        plan.graph_vertices,
        sharing.reachable_objects + sharing.reachable_nodes
    );
    assert_eq!(plan.ordered_ids.len(), plan.graph_vertices);
    assert!(!plan.schedule.method.is_empty());
    assert!(plan.schedule.peak_live_bytes > 0);
    assert_eq!(plan.liveness.peak_live_bytes, plan.schedule.peak_live_bytes);
}

#[test]
fn cli_emits_deterministic_measurements_and_validates_or_refuses_documents() {
    let bin = env!("CARGO_BIN_EXE_certificate_ir");
    let first = Command::new(bin).arg("--json").output().expect("run");
    assert!(
        first.status.success(),
        "{}",
        String::from_utf8_lossy(&first.stderr)
    );
    let second = Command::new(bin).arg("--json").output().expect("run again");
    assert_eq!(first.stdout, second.stdout);
    let doc = json::parse(&first.stdout).expect("parse output");
    assert_eq!(doc.get_str("ir_schema"), Some(SCHEMA));
    assert_eq!(
        doc.get("validation").and_then(|v| v.get_bool("ok")),
        Some(true)
    );
    assert_eq!(
        doc.get("streaming_replay")
            .and_then(|v| v.get_bool("bounded_at_exact_peak_ok")),
        Some(true)
    );
    assert!(doc
        .get_str("reflective_checker")
        .unwrap_or("")
        .contains("exact blocker"));

    let dir = temp_dir("cli");
    let valid_path = dir.join("valid.json");
    let demo = build_demo_document().expect("demo");
    fs::write(&valid_path, demo.canonical_json()).unwrap();
    let ok = Command::new(bin)
        .args(["--validate", valid_path.to_str().unwrap()])
        .output()
        .expect("validate");
    assert!(
        ok.status.success(),
        "{}",
        String::from_utf8_lossy(&ok.stderr)
    );
    assert!(String::from_utf8_lossy(&ok.stdout).contains("certificate_ir: OK"));

    let mut tampered = demo.clone();
    if let NodeData::LinearCombination { terms } =
        &mut tampered.nodes.get_mut("n_lc0").unwrap().data
    {
        terms[0].numerator = tekmerion::tools::big_math::BigInt::from_i64(9);
    }
    let bad_path = dir.join("bad.json");
    fs::write(&bad_path, tampered.canonical_json()).unwrap();
    let bad = Command::new(bin)
        .args(["--validate", bad_path.to_str().unwrap()])
        .output()
        .expect("validate bad");
    assert!(!bad.status.success());
    let stderr = String::from_utf8_lossy(&bad.stderr);
    assert!(
        stderr.contains("certificate_ir: REFUSED consequence-mismatch"),
        "{stderr}"
    );
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn quotient_calculus_cli_reports_positive_measurements() {
    let bin = env!("CARGO_BIN_EXE_quotient_calculus");
    let check = Command::new(bin)
        .arg("--check")
        .output()
        .expect("run check");
    assert!(check.status.success());
    let stdout = String::from_utf8_lossy(&check.stdout);
    assert!(stdout.contains("quotient_calculus: OK"), "{stdout}");
    let json_out = Command::new(bin).arg("--json").output().expect("run json");
    assert!(json_out.status.success());
    let doc = json::parse(&json_out.stdout).expect("parse quotient measurement");
    assert_eq!(
        doc.get("barrett")
            .and_then(|b| b.get_str("quotient"))
            .map(|text| text.to_string()),
        Some("159".to_string())
    );
    assert_eq!(
        doc.get("generalisation")
            .and_then(|g| g.get("widths_checked"))
            .and_then(Json::as_array)
            .map(|array| array.len()),
        Some(8)
    );
}

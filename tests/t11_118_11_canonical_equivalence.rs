//! T11.118.11 tests: certified canonicalisation, proof-preserving equivalence
//! recognition, sealed knowledge-policy fencing and measured reuse/cost.
//!
//! Equivalence is always established by replaying a rewrite certificate, not by
//! comparing hashes.  Tampered certificates are refused.

use std::fs;
use std::path::PathBuf;

use tekmerion::tools::arith_derive::{
    BasePoly, ExactInt, Fraction, LinearForm, MontOperation, ProductAccumulator, Quantity,
    RangeBound, RangeFact, RelationalRelation, SymbolTable,
};
use tekmerion::tools::canonical_equivalence::{
    algebraic_reuse_metrics, build_report, canonicalize_algebraic, canonicalize_bound,
    canonicalize_graph, canonicalize_instructions, canonicalize_obstruction,
    canonicalize_obstruction_space, canonicalize_range_fact, canonicalize_relations,
    canonicalize_residue, emit_canonical_preflight, fenced_canonicalize_algebraic,
    fenced_canonicalize_bound, fenced_canonicalize_graph, fenced_canonicalize_instructions,
    fenced_canonicalize_relations, fenced_canonicalize_residue, measure_correspondence_checks,
    CanonicalisationRefusal, ConstructionEdge, ConstructionGraph, ConstructionNode,
    KnowledgePolicyFence, PolicyFenceRefusal, ResidueIdentityInput,
};
use tekmerion::tools::derive::Step;
use tekmerion::tools::py_json::J;
use tekmerion::tools::sha256;

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn x86_step(index: usize, mnemonic: &str, operands: &[&str], address: i64) -> Step {
    let mut step = Step::new(
        index,
        mnemonic,
        operands.iter().map(|operand| operand.to_string()).collect(),
    );
    step.raw = format!("{} {}", mnemonic, operands.join(","));
    step.address = address;
    step
}

fn product_relation(left: &str, right: &str, low: &str, high: &str) -> RelationalRelation {
    let q = |name: &str| Quantity::value(name);
    ProductAccumulator::of_product(64, q(high), q(low), q(left), q(right))
        .map(RelationalRelation::ProductAccumulator)
        .expect("valid product relation")
}

#[test]
fn report_is_deterministic_and_measures_reuse_and_correspondence_cost() {
    let root = repo_root();
    let report = build_report(&root).expect("canonical report");
    assert_eq!(
        report.get("schema").and_then(J::as_str),
        Some("tekmerion.canonical-equivalence/v1")
    );
    assert_eq!(report.get("task").and_then(J::as_str), Some("T11.118.11"));
    let fence = report.get("policy_fence").unwrap();
    assert_eq!(
        fence.get("prohibited_probe_refused").and_then(J::as_bool),
        Some(true)
    );
    assert_eq!(
        fence.get("development_policy_valid").and_then(J::as_bool),
        Some(true)
    );
    assert_eq!(
        fence.get("sealed_policy_valid").and_then(J::as_bool),
        Some(true)
    );
    let machine = report.get("machine").unwrap();
    assert_eq!(
        machine
            .get("equivalent_under_register_rename_and_commutation")
            .and_then(J::as_bool),
        Some(true)
    );
    assert_eq!(
        machine.get("a_fingerprint").and_then(J::as_str),
        machine.get("b_fingerprint").and_then(J::as_str)
    );
    assert_eq!(
        machine.get("a_fingerprint").and_then(J::as_str),
        machine.get("c_fingerprint").and_then(J::as_str)
    );
    let algebraic = report.get("algebraic").unwrap();
    assert_eq!(algebraic.get("equivalent").and_then(J::as_bool), Some(true));
    let steps = algebraic.get("rewrite_steps").and_then(J::as_i64).unwrap();
    assert!(steps > 0, "rewrite steps must be recorded");
    let reuse = algebraic.get("structural_reuse").unwrap();
    let ratio = reuse.get("sharing_ratio_ppm").and_then(J::as_i64).unwrap();
    assert!(
        ratio > 1_000_000,
        "expected structural sharing, got {ratio}"
    );
    assert!(reuse.get("intern_hits").and_then(J::as_i64).unwrap() > 0);
    assert!(
        reuse.get("unique_nodes").and_then(J::as_i64).unwrap()
            < reuse.get("expanded_nodes").and_then(J::as_i64).unwrap()
    );
    let cost = algebraic.get("correspondence_cost").unwrap();
    assert!(
        cost.get("checks").and_then(J::as_i64).unwrap() >= 2,
        "correspondence checks must be counted"
    );
    assert!(cost.get("elapsed_micros").and_then(J::as_i64).unwrap() >= 1);
    let relational = report.get("relational").unwrap();
    assert_eq!(
        relational.get("equivalent").and_then(J::as_bool),
        Some(true)
    );
    assert_eq!(
        relational
            .get("residue_direction_distinct")
            .and_then(J::as_bool),
        Some(true)
    );
    let bounds = report.get("bounds").unwrap();
    assert_eq!(
        bounds.get("const_interval_equivalent").and_then(J::as_bool),
        Some(true)
    );
    let obstruction = report.get("obstruction").unwrap();
    assert_eq!(obstruction.get("present").and_then(J::as_bool), Some(true));
    let graph = report.get("construction_graph").unwrap();
    assert_eq!(
        graph.get("isomorphic_canonical_equal").and_then(J::as_bool),
        Some(true)
    );
    assert!(!report
        .get("limitations")
        .and_then(J::as_arr)
        .unwrap()
        .is_empty());
    // The structural report is deterministic; timing measurements are real
    // wall-clock samples and therefore excluded from byte-identity.
    fn strip_timing(report: &J) -> String {
        let mut doc = report.clone();
        if let Some(cost) = doc
            .get_mut("algebraic")
            .and_then(|a| a.get_mut("correspondence_cost"))
        {
            cost.insert("checks_per_second_milli", J::int(0));
            cost.insert("elapsed_micros", J::int(0));
        }
        doc.dumps_canonical(true)
    }
    let again = build_report(&root).unwrap();
    assert_eq!(strip_timing(&report), strip_timing(&again));
}

#[test]
fn machine_canonicalisation_is_register_rename_and_commutation_invariant() {
    let steps_a = vec![
        x86_step(0, "mov", &["rax", "0"], 0x100),
        x86_step(1, "mov", &["rbx", "0"], 0x103),
    ];
    let steps_b = vec![
        x86_step(0, "mov", &["rcx", "0"], 0x200),
        x86_step(1, "mov", &["rdx", "0"], 0x203),
    ];
    let steps_c = vec![
        x86_step(0, "mov", &["rdx", "0"], 0x203),
        x86_step(1, "mov", &["rcx", "0"], 0x200),
    ];
    let a = canonicalize_instructions("x86", &steps_a).unwrap();
    let b = canonicalize_instructions("x86", &steps_b).unwrap();
    let c = canonicalize_instructions("x86", &steps_c).unwrap();
    assert_eq!(a.fingerprint, b.fingerprint);
    assert_eq!(b.fingerprint, c.fingerprint);
    assert_eq!(a.render, b.render);
    assert_eq!(b.render, c.render);
    assert!(a.validate().is_ok());
    assert!(a.validate_against("x86", &steps_b).is_ok());
    assert!(a.validate_against("x86", &steps_c).is_ok());
    assert!(c.certificate.schedule_reordered);
    for step in &a.canonical_steps {
        assert!(step.operands[0].starts_with("reg"));
        assert!(step.operands[0].ends_with("_64"));
    }
    // One extra independent instruction yields a different canonical form.
    let steps_extra = vec![
        x86_step(0, "mov", &["rax", "0"], 0x100),
        x86_step(1, "mov", &["rbx", "0"], 0x103),
        x86_step(2, "mov", &["rcx", "0"], 0x106),
    ];
    let extra = canonicalize_instructions("x86", &steps_extra).unwrap();
    assert_ne!(a.fingerprint, extra.fingerprint);
    assert!(matches!(
        a.validate_against("x86", &steps_extra),
        Err(CanonicalisationRefusal::SemanticMismatch { .. })
    ));
    // Different machine widths are never conflated by alpha-renaming.
    let widths = vec![
        x86_step(0, "mov", &["rax", "0"], 0x100),
        x86_step(1, "mov", &["eax", "0"], 0x103),
    ];
    let width_form = canonicalize_instructions("x86", &widths).unwrap();
    assert!(width_form.render.contains("_64"));
    assert!(width_form.render.contains("_32"));
    // Refusals.
    assert!(matches!(
        canonicalize_instructions("x86", &[]),
        Err(CanonicalisationRefusal::InvalidInput(_))
    ));
    assert!(matches!(
        canonicalize_instructions("riscv", &steps_a),
        Err(CanonicalisationRefusal::UnsupportedSemantics(_))
    ));
    let unsupported = vec![x86_step(0, "frobnicate", &["rax", "0"], 0x100)];
    assert!(matches!(
        canonicalize_instructions("x86", &unsupported),
        Err(CanonicalisationRefusal::Schedule(_))
    ));
    // Tampered certificates are refused.
    let mut tampered_steps = a.clone();
    tampered_steps.canonical_steps[0].operands[0] = "reg9_64".to_string();
    assert!(matches!(
        tampered_steps.validate(),
        Err(CanonicalisationRefusal::CertificateMismatch(_))
    ));
    let mut tampered_bijection = a.clone();
    tampered_bijection
        .certificate
        .register_bijection
        .insert("reg0_64".to_string(), "rdx".to_string());
    assert!(tampered_bijection.validate().is_err());
    let mut tampered_transition = a.clone();
    tampered_transition.certificate.transition_render = Some("forged".to_string());
    assert!(tampered_transition.validate().is_err());
    let mut tampered_flag = a.clone();
    tampered_flag.certificate.schedule_reordered = true;
    assert!(tampered_flag.validate().is_err());
}

#[test]
fn algebraic_canonicalisation_has_replayable_certificates_and_refuses_tampering() {
    let a = canonicalize_algebraic("(+ 0 (* x (+ y z)))").unwrap();
    let b = canonicalize_algebraic("(* (+ z y) x)").unwrap();
    assert_eq!(a.render, b.render);
    assert_eq!(a.fingerprint, b.fingerprint);
    assert_eq!(a.render, "(* (+ y z) x)");
    assert!(a.validate().is_ok());
    assert!(a.validate_against("(* (+ z y) x)").is_ok());
    // Commutativity, associativity, zero/one identities and double negation.
    assert_eq!(
        canonicalize_algebraic("(+ (+ x y) z)").unwrap().render,
        canonicalize_algebraic("(+ z (+ y x))").unwrap().render
    );
    assert_eq!(canonicalize_algebraic("(* 1 x)").unwrap().render, "x");
    assert_eq!(canonicalize_algebraic("(- (- x))").unwrap().render, "x");
    assert_eq!(canonicalize_algebraic("(+ 0 0)").unwrap().render, "0");
    // Non-equivalent expressions differ.
    assert_ne!(
        canonicalize_algebraic("(+ x y)").unwrap().fingerprint,
        canonicalize_algebraic("(* x y)").unwrap().fingerprint
    );
    assert_ne!(
        canonicalize_algebraic("(+ x 1)").unwrap().fingerprint,
        canonicalize_algebraic("(+ x 2)").unwrap().fingerprint
    );
    assert!(matches!(
        a.validate_against("(+ x 1)"),
        Err(CanonicalisationRefusal::SemanticMismatch { .. })
    ));
    // Reuse and cost measurements.
    let reuse = algebraic_reuse_metrics(&a).unwrap();
    assert!(reuse.sharing_ratio_ppm > 1_000_000);
    assert!(reuse.intern_hits > 0);
    assert!(reuse.unique_nodes < reuse.expanded_nodes);
    assert!(reuse.rewrite_steps > 0);
    let measured =
        measure_correspondence_checks("(+ 0 (* x (+ y z)))", "(* (+ z y) x)", 50).unwrap();
    assert_eq!(measured.checks, 100);
    assert!(measured.elapsed_micros >= 1);
    // Tampered certificates: output, step, permutation and replay mismatch.
    let mut tampered_output = a.clone();
    tampered_output.certificate.output = canonicalize_algebraic("x").unwrap().canonical;
    assert!(matches!(
        tampered_output.validate(),
        Err(CanonicalisationRefusal::CertificateMismatch(_))
    ));
    let mut tampered_step = a.clone();
    if let Some(step) = tampered_step.certificate.steps.last_mut() {
        step.after = canonicalize_algebraic("x").unwrap().canonical;
    }
    assert!(tampered_step.validate().is_err());
    let mut tampered_perm = canonicalize_algebraic("(+ z x)").unwrap();
    for step in &mut tampered_perm.certificate.steps {
        if step.permutation.is_some() {
            step.permutation = Some(vec![0, 0]);
        }
    }
    assert!(matches!(
        tampered_perm.validate(),
        Err(CanonicalisationRefusal::CertificateMismatch(_))
    ));
    let mut tampered_canonical = a.clone();
    tampered_canonical.canonical = canonicalize_algebraic("x").unwrap().canonical;
    assert!(tampered_canonical.validate().is_err());
    // Malformed inputs.
    for bad in ["", "(", "(? x y)", "(+ x", "(+ x) trailing", "`", "(- x y)"] {
        assert!(
            canonicalize_algebraic(bad).is_err(),
            "expected refusal for {bad:?}"
        );
    }
}

#[test]
fn relational_residue_bounds_and_obstruction_canonicalisation() {
    let relation_a = canonicalize_relations(vec![
        product_relation("a", "b", "lo", "hi"),
        product_relation("c", "d", "lo2", "hi2"),
    ])
    .unwrap();
    let relation_b = canonicalize_relations(vec![
        product_relation("c", "d", "lo2", "hi2"),
        product_relation("b", "a", "lo", "hi"),
    ])
    .unwrap();
    assert_eq!(relation_a.fingerprint(), relation_b.fingerprint());
    assert_eq!(relation_a.render(), relation_b.render());
    assert!(relation_a.validate().is_ok());
    // Duplicate removal and operand/order canonicalisation.
    let duplicate = canonicalize_relations(vec![
        product_relation("a", "b", "lo", "hi"),
        product_relation("a", "b", "lo", "hi"),
        product_relation("c", "d", "lo2", "hi2"),
    ])
    .unwrap();
    assert_eq!(duplicate.fingerprint(), relation_a.fingerprint());
    let relation_different =
        canonicalize_relations(vec![product_relation("a", "b", "lo", "hi")]).unwrap();
    assert_ne!(relation_a.fingerprint(), relation_different.fingerprint());
    assert!(canonicalize_relations(vec![]).is_err());
    let mut tampered_relation = relation_a.clone();
    tampered_relation.certificate.canonical_render = "forged".to_string();
    assert!(tampered_relation.validate().is_err());
    let mut tampered_fingerprint = relation_a.clone();
    tampered_fingerprint.certificate.canonical_fingerprint = "00".repeat(32);
    assert!(tampered_fingerprint.validate().is_err());

    // Residue identities: direction is semantically distinct.
    let residue_a = canonicalize_residue(ResidueIdentityInput {
        lhs: Quantity::value("z"),
        rhs: Quantity::value("r"),
        modulus: BasePoly::modulus(),
        quotient: Quantity::value("q"),
        remainder: None,
    })
    .unwrap();
    let residue_b = canonicalize_residue(ResidueIdentityInput {
        lhs: Quantity::value("r"),
        rhs: Quantity::value("z"),
        modulus: BasePoly::modulus(),
        quotient: Quantity::value("q"),
        remainder: None,
    })
    .unwrap();
    assert_ne!(residue_a.fingerprint, residue_b.fingerprint);
    assert!(residue_a.validate().is_ok());
    let mut tampered_residue = residue_a.clone();
    tampered_residue.fingerprint = "00".repeat(32);
    assert!(tampered_residue.validate().is_err());

    // Bounds: Const(5) and Between(5,5) canonicalise equal; invalid intervals
    // and tampered certificates refuse.
    let bound_const = canonicalize_bound(&RangeBound::Const(ExactInt::from_i64(5))).unwrap();
    let bound_interval = canonicalize_bound(&RangeBound::Between(
        ExactInt::from_i64(5),
        ExactInt::from_i64(5),
    ))
    .unwrap();
    assert!(bound_const.equivalent_to(&bound_interval).unwrap());
    assert!(!bound_const
        .equivalent_to(&canonicalize_bound(&RangeBound::Const(ExactInt::from_i64(6))).unwrap())
        .unwrap());
    let symbolic = canonicalize_bound(&RangeBound::Symbolic(7)).unwrap();
    assert_eq!(symbolic.render, "symbol#7");
    assert!(canonicalize_bound(&RangeBound::Between(
        ExactInt::from_i64(5),
        ExactInt::from_i64(3)
    ))
    .is_err());
    let mut tampered_bound = bound_const.clone();
    tampered_bound.render = "[6]".to_string();
    assert!(tampered_bound.validate().is_err());
    let symbols = SymbolTable::new();
    let fact =
        canonicalize_range_fact(&RangeFact::limb(Quantity::value("limb"), 64), &symbols).unwrap();
    assert_eq!(fact.get("quantity").and_then(J::as_str), Some("limb"));
    assert_eq!(
        fact.get("fingerprint").and_then(J::as_str),
        Some(sha256::hex(fact.get("render").and_then(J::as_str).unwrap().as_bytes()).as_str())
    );

    // Obstruction space: out-of-span yields a witness; in-span yields None.
    let facts = vec![LinearForm::zero().with_atom("x", Fraction::from_i64(1))];
    let target = LinearForm::zero().with_atom("y", Fraction::from_i64(1));
    let cert = canonicalize_obstruction_space(facts.clone(), target.clone())
        .unwrap()
        .expect("out-of-span target has an obstruction");
    assert!(cert.validate().is_ok());
    assert!(cert
        .canonical_render
        .contains("missing-machine-state-relation"));
    let in_span_target = LinearForm::zero().with_atom("x", Fraction::from_i64(2));
    assert!(
        canonicalize_obstruction_space(facts.clone(), in_span_target)
            .unwrap()
            .is_none()
    );
    let mut bad_witness = cert.witness.clone();
    bad_witness.target_dot = Fraction::from_i64(99);
    assert!(
        canonicalize_obstruction(cert.facts.clone(), cert.target.clone(), bad_witness).is_err()
    );
    let mut tampered_obstruction = cert.clone();
    tampered_obstruction.class = tekmerion::tools::arith_derive::ObstructionClass::Unclassified;
    assert!(tampered_obstruction.validate().is_err());
    let mut tampered_render = cert.clone();
    tampered_render.fingerprint = "00".repeat(32);
    assert!(tampered_render.validate().is_err());
}

#[test]
fn construction_graph_canonicalisation_is_isomorphic_and_refuses_malformed() {
    let graph_a = ConstructionGraph {
        nodes: vec![
            ConstructionNode {
                id: "root".into(),
                kind: "obligation".into(),
                label: "bignum   product".into(),
            },
            ConstructionNode {
                id: "left".into(),
                kind: "relation".into(),
                label: "carry recurrence".into(),
            },
            ConstructionNode {
                id: "right".into(),
                kind: "certificate".into(),
                label: "limb bound".into(),
            },
        ],
        edges: vec![
            ConstructionEdge {
                from: "root".into(),
                to: "left".into(),
                label: "requires".into(),
            },
            ConstructionEdge {
                from: "root".into(),
                to: "right".into(),
                label: "proves".into(),
            },
        ],
    };
    let graph_b = ConstructionGraph {
        nodes: vec![
            ConstructionNode {
                id: "n-right".into(),
                kind: "certificate".into(),
                label: "limb bound".into(),
            },
            ConstructionNode {
                id: "n-root".into(),
                kind: "obligation".into(),
                label: "bignum product".into(),
            },
            ConstructionNode {
                id: "n-left".into(),
                kind: "relation".into(),
                label: "carry recurrence".into(),
            },
        ],
        edges: vec![
            ConstructionEdge {
                from: "n-root".into(),
                to: "n-right".into(),
                label: "proves".into(),
            },
            ConstructionEdge {
                from: "n-root".into(),
                to: "n-left".into(),
                label: "requires".into(),
            },
        ],
    };
    let a = canonicalize_graph(&graph_a).unwrap();
    let b = canonicalize_graph(&graph_b).unwrap();
    assert_eq!(a.fingerprint, b.fingerprint);
    assert_eq!(a.render, b.render);
    assert!(a.validate(&graph_a).is_ok());
    assert_eq!(a.mapping.len(), 3);
    // Different labels / edges are not equivalent.
    let mut graph_diff = graph_b.clone();
    graph_diff.edges[0].label = "different".to_string();
    let diff = canonicalize_graph(&graph_diff).unwrap();
    assert_ne!(a.fingerprint, diff.fingerprint);
    // Malformed graphs refuse.
    let empty = ConstructionGraph {
        nodes: vec![],
        edges: vec![],
    };
    assert!(canonicalize_graph(&empty).is_err());
    let mut duplicate = graph_a.clone();
    duplicate.nodes[1].id = duplicate.nodes[0].id.clone();
    assert!(canonicalize_graph(&duplicate).is_err());
    let mut unknown_edge = graph_a.clone();
    unknown_edge.edges[0].to = "nowhere".into();
    assert!(canonicalize_graph(&unknown_edge).is_err());
    // Tampered mapping/render refuses validation.
    let mut tampered = a.clone();
    tampered.mapping.insert("root".into(), "n99".into());
    assert!(tampered.validate(&graph_a).is_err());
    let mut tampered_render = a.clone();
    tampered_render.render.push_str("forged\n");
    assert!(tampered_render.validate(&graph_a).is_err());
}

#[test]
fn knowledge_policy_fence_refuses_unknown_invalid_and_prohibited_inputs() {
    let root = repo_root();
    let fence = KnowledgePolicyFence::load(&root).expect("committed policy loads");
    let development = fence.policy_object_for_mode("development").unwrap();
    let production = fence.policy_object_for_mode("production").unwrap();
    let sealed = fence.policy_object_for_mode("sealed").unwrap();
    for policy in [&development, &production, &sealed] {
        assert!(fence.validate_knowledge_policy(policy).is_ok());
    }
    assert!(matches!(
        fence.policy_object_for_mode("unknown"),
        Err(PolicyFenceRefusal::UnknownMode(_))
    ));
    assert!(matches!(
        fence.validate_knowledge_policy(&J::obj([
            ("mode", J::str("unknown")),
            ("policy_digest", J::str("00".repeat(32)))
        ])),
        Err(PolicyFenceRefusal::UnknownMode(_))
    ));
    assert!(matches!(
        fence.validate_knowledge_policy(&J::obj([
            ("mode", J::str("sealed")),
            ("policy_digest", J::str("short"))
        ])),
        Err(PolicyFenceRefusal::InvalidDigest(_))
    ));
    assert!(matches!(
        fence.validate_knowledge_policy(&J::obj([
            ("mode", J::str("sealed")),
            ("policy_digest", J::str("00".repeat(32))),
            ("extra", J::Bool(true))
        ])),
        Err(PolicyFenceRefusal::InvalidPolicy(_))
    ));
    // Prohibited target-knowledge tokens and prohibited-creation flags refuse.
    assert!(matches!(
        fence.check_text("Mont_help preloaded lemma", "test", false),
        Err(PolicyFenceRefusal::Prohibited { .. })
    ));
    assert!(fence.check_text("lattice x y", "test", false).is_ok());
    assert!(matches!(
        fence.check_input(
            &J::obj([("prohibited_knowledge_included", J::Bool(true))]),
            "test"
        ),
        Err(PolicyFenceRefusal::Prohibited { .. })
    ));
    // Missing policy refuses.
    let temp = std::env::temp_dir().join(format!("tekmerion-t11118-policy-{}", std::process::id()));
    let _ = fs::remove_dir_all(&temp);
    fs::create_dir_all(&temp).unwrap();
    assert!(matches!(
        KnowledgePolicyFence::load(&temp),
        Err(PolicyFenceRefusal::MissingPolicy(_))
    ));
    let _ = fs::remove_dir_all(&temp);

    // Fenced canonicalisation entries refuse prohibited input and invalid
    // policy before performing any rewrite.
    let ordinary_steps = vec![x86_step(0, "mov", &["rax", "0"], 0x100)];
    assert!(fenced_canonicalize_instructions(&fence, &development, "x86", &ordinary_steps).is_ok());
    assert!(matches!(
        fenced_canonicalize_algebraic(&fence, &development, "(+ x Mont_help)"),
        Err(CanonicalisationRefusal::Policy(
            PolicyFenceRefusal::Prohibited { .. }
        ))
    ));
    assert!(matches!(
        fenced_canonicalize_algebraic(
            &fence,
            &J::obj([("mode", J::str("sealed")), ("policy_digest", J::str("bad"))]),
            "(+ x y)"
        ),
        Err(CanonicalisationRefusal::Policy(
            PolicyFenceRefusal::InvalidDigest(_)
        ))
    ));
    assert!(fenced_canonicalize_relations(
        &fence,
        &development,
        vec![product_relation("a", "b", "lo", "hi")]
    )
    .is_ok());
    assert!(fenced_canonicalize_residue(
        &fence,
        &development,
        ResidueIdentityInput {
            lhs: Quantity::value("z"),
            rhs: Quantity::value("r"),
            modulus: BasePoly::modulus(),
            quotient: Quantity::value("q"),
            remainder: None,
        }
    )
    .is_ok());
    assert!(fenced_canonicalize_bound(
        &fence,
        &development,
        &RangeBound::Const(ExactInt::from_i64(5))
    )
    .is_ok());
    let graph = ConstructionGraph {
        nodes: vec![ConstructionNode {
            id: "root".into(),
            kind: "obligation".into(),
            label: "Mont_help".into(),
        }],
        edges: vec![],
    };
    assert!(matches!(
        fenced_canonicalize_graph(&fence, &development, &graph),
        Err(CanonicalisationRefusal::Policy(
            PolicyFenceRefusal::Prohibited { .. }
        ))
    ));
}

#[test]
fn emit_canonical_preflight_is_additive_and_policy_fenced() {
    let root = repo_root();
    let query_path = root.join("research/dev-corpus/tomont/query_tomont_dev_n6.txt");
    let query = fs::read_to_string(&query_path).unwrap();
    let tactic = "preloaded tactic body".to_string();
    let report = emit_canonical_preflight("arm", &query, &tactic, "sealed", &root)
        .expect("preflight succeeds on a committed private query");
    assert_eq!(report.get("arch").and_then(J::as_str), Some("arm"));
    assert_eq!(
        report.get("knowledge_mode").and_then(J::as_str),
        Some("sealed")
    );
    assert_eq!(
        report.get("query_sha256").and_then(J::as_str),
        Some(sha256::hex(query.as_bytes()).as_str())
    );
    assert_eq!(
        report.get("tactic_sha256").and_then(J::as_str),
        Some(sha256::hex(tactic.as_bytes()).as_str())
    );
    let policy = report.get("knowledge_policy").unwrap();
    assert_eq!(policy.get("mode").and_then(J::as_str), Some("sealed"));
    assert_eq!(
        policy
            .get("policy_digest")
            .and_then(J::as_str)
            .map(str::len),
        Some(64)
    );
    let status = report
        .get("algebraic_postcondition")
        .unwrap()
        .get("status")
        .and_then(J::as_str)
        .unwrap();
    assert!(matches!(
        status,
        "canonicalised" | "not_algebraic" | "not_parsed"
    ));
    // Unknown policy mode and prohibited query/tactic text refuse.
    assert!(matches!(
        emit_canonical_preflight("arm", &query, &tactic, "unknown", &root),
        Err(CanonicalisationRefusal::Policy(
            PolicyFenceRefusal::UnknownMode(_)
        ))
    ));
    assert!(matches!(
        emit_canonical_preflight("arm", &query, "Mont_help", "development", &root),
        Err(CanonicalisationRefusal::Policy(
            PolicyFenceRefusal::Prohibited { .. }
        ))
    ));
    let prohibited_query = format!("{query}\nMont_help");
    assert!(matches!(
        emit_canonical_preflight("arm", &prohibited_query, &tactic, "sealed", &root),
        Err(CanonicalisationRefusal::Policy(
            PolicyFenceRefusal::Prohibited { .. }
        ))
    ));
    // Preflight writes nothing: the query file is unchanged.
    assert_eq!(fs::read_to_string(&query_path).unwrap(), query);
    let _ = std::path::Path::new("");
    let _ = MontOperation::MontMul;
}

#[test]
fn emit_canonical_preflight_cli_flag_is_additive_and_preserves_route_output() {
    use std::process::Command;
    let root = repo_root();
    let query = root.join("tests/fixtures/tomont/query_tomont_devfam.txt");
    let object = root.join("tests/fixtures/tomont/bignum_tomont_devfam.o");
    let tmp = std::env::temp_dir().join(format!(
        "tekmerion-t11118-emit-preflight-{}",
        std::process::id()
    ));
    let _ = fs::remove_dir_all(&tmp);
    fs::create_dir_all(&tmp).unwrap();
    let out_path = tmp.join("plan.answer");
    let task = "arm.bignum_tomont_devfam.BIGNUM_TOMONT_DEVFAM_CORRECT";
    let theorem = "BIGNUM_TOMONT_DEVFAM_CORRECT";
    let run = |preflight: bool| {
        let mut command = Command::new(env!("CARGO_BIN_EXE_emit"));
        command.current_dir(&root);
        command.env_remove("TEKMERION_PROBLEMS");
        command.args([
            "--task",
            task,
            "--query",
            query.to_str().unwrap(),
            "--object",
            object.to_str().unwrap(),
            "--theorem",
            theorem,
            "--dev-object-root",
            "tests/fixtures/tomont",
            "--plan-only",
            "--out",
            out_path.to_str().unwrap(),
        ]);
        if preflight {
            command.arg("--canonical-preflight");
        }
        command.output().expect("run emit")
    };
    let base = run(false);
    assert!(
        base.status.success(),
        "baseline emit failed: {}",
        String::from_utf8_lossy(&base.stderr)
    );
    let with_flag = run(true);
    assert!(
        with_flag.status.success(),
        "preflight emit failed: {}",
        String::from_utf8_lossy(&with_flag.stderr)
    );
    let base_stdout = String::from_utf8_lossy(&base.stdout);
    let flag_stdout = String::from_utf8_lossy(&with_flag.stdout);
    let stripped: Vec<&str> = flag_stdout
        .lines()
        .filter(|line| !line.starts_with("CANONICAL_PREFLIGHT "))
        .collect();
    let base_lines: Vec<&str> = base_stdout.lines().collect();
    assert_eq!(
        stripped, base_lines,
        "--canonical-preflight must not change any route/plan output byte"
    );
    let preflight_line = flag_stdout
        .lines()
        .find(|line| line.starts_with("CANONICAL_PREFLIGHT "))
        .expect("preflight line present");
    assert!(preflight_line.contains("arch=arm"));
    assert!(preflight_line.contains("mode=development"));
    assert!(preflight_line.contains("query_sha256="));
    assert!(preflight_line.contains("tactic_sha256="));
    assert!(!out_path.exists(), "plan-only must not write an answer");
    let _ = fs::remove_dir_all(&tmp);
}

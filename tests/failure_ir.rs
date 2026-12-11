//! T11.81.1–.3: the typed failure IR, the failure graph, and the
//! negative-knowledge authority split.
//!
//! Every fact in these tests is synthetic and typed. There is no kernel call, no
//! HOL invocation, no solver, and no production path. The tests are the receipt
//! for the exploration-plane module `tekmerion::tools::failure`.

use std::collections::BTreeSet;

use tekmerion::tools::failure::{
    validate_refutation, Authority, BackendId, Candidate, CandidateClass, Confidence, Cost,
    Dependency, Diagnosis, DiagnosisRelation, Domain, EdgeStatus, EventId, Evidence,
    EvidenceAuthority, EvidenceSource, ExclusionScope, FailureEdge, FailureEdgeKind, FailureEvent,
    FailureGraph, FailureId, FailureKind, FailureLedger, FailureOutcome, KnowledgeDecision,
    KnowledgeId, NegativeKnowledge, NegativeKnowledgeRegistry, ObligationId, Operation,
    ProofStateId, Provenance, ResidualId, ResourceKind, ResourceLimit, Retention, RetentionTier,
    SemanticContextId, WitnessValidation,
};
use tekmerion::tools::json::{encode, parse};

fn event(id: &str, outcome: FailureOutcome) -> FailureEvent {
    FailureEvent::new(id, "attempt-1", outcome)
        .with_parent(EventId::new("event-0"))
        .with_obligation(ObligationId::new("exit@0x68"))
        .with_context(SemanticContextId::new("base=64;region=exit"))
        .with_backend(BackendId::new("hol-light"))
        .with_before(ProofStateId::new("goal-stack-7"))
        .with_operation(Operation::with_detail("refine", "select conjunct"))
        .with_dependencies(vec![Dependency::new(
            ObligationId::new("back@0x40"),
            "carry premise",
        )])
        .with_cost(Cost {
            wall_millis: 12,
            memory_bytes: 4096,
            steps: Some(3),
        })
        .with_provenance(Provenance {
            source: "synthetic-fixture".to_string(),
            receipt: None,
            note: "typed fixture, no kernel call".to_string(),
        })
        .with_retention(Retention {
            tier: RetentionTier::Diagnostic,
            artifact: Some("fixture:1".to_string()),
        })
}

fn round_trip_event(event: &FailureEvent) -> FailureEvent {
    let encoded = encode(&event.to_json());
    let reparsed = parse(encoded.as_bytes()).expect("event JSON parses");
    FailureEvent::from_json(&reparsed).expect("event JSON round-trips")
}

#[test]
fn each_outcome_round_trips_and_classifies() {
    let cases = vec![
        (
            FailureOutcome::Residual(ResidualId::new("res-1")),
            FailureKind::MathematicalResidual,
        ),
        (
            FailureOutcome::MissingPremise {
                theorem: "accumulator_preserved".to_string(),
                required: vec!["carry_in_zero".to_string(), "range_bound".to_string()],
            },
            FailureKind::MissingPremise,
        ),
        (
            FailureOutcome::Counterexample {
                proposition: "the accumulator equals the product".to_string(),
                witness: "countermodel at n=1".to_string(),
                validation: WitnessValidation::checked("synthetic-checker", "n=1..64"),
            },
            FailureKind::VerifiedCounterexample,
        ),
        (
            FailureOutcome::RepresentationMismatch {
                expected: "base-2 digit vector".to_string(),
                actual: "little-endian byte string".to_string(),
            },
            FailureKind::RepresentationMismatch,
        ),
        (
            FailureOutcome::UnsupportedSemantics {
                operation: "nsum over a bound variable".to_string(),
            },
            FailureKind::SemanticGap,
        ),
        (
            FailureOutcome::ResourceExhausted {
                limit: ResourceLimit::new(ResourceKind::Memory, "12G"),
            },
            FailureKind::ResourceExhaustion,
        ),
        (
            FailureOutcome::BackendException {
                diagnostic: "uncaught Match_failure in rewrite".to_string(),
            },
            FailureKind::ImplementationDefect,
        ),
        (
            FailureOutcome::PolicyRefusal {
                violation: "certificate does not bind the shipped object".to_string(),
            },
            FailureKind::AssuranceRefusal,
        ),
    ];

    for (index, (outcome, expected_kind)) in cases.iter().enumerate() {
        let event = event(&format!("f-{index}"), outcome.clone());

        let back = round_trip_event(&event);
        assert_eq!(back, event, "the event must round-trip exactly");

        let outcome_back = FailureOutcome::from_json(
            &parse(encode(&outcome.to_json()).as_bytes()).expect("outcome JSON parses"),
        )
        .expect("outcome JSON round-trips");
        assert_eq!(
            outcome_back, *outcome,
            "the outcome must round-trip exactly"
        );

        let classification = event.classify();
        assert_eq!(
            classification.kind, *expected_kind,
            "unexpected classification for {outcome:?}"
        );
        assert!(
            !classification.evidence.is_empty(),
            "a classification without evidence is not allowed"
        );
    }
}

#[test]
fn the_cause_taxonomy_has_thirteen_documented_classes() {
    assert_eq!(FailureKind::ALL.len(), 13);
    let mut tags = BTreeSet::new();
    for kind in FailureKind::ALL {
        assert!(tags.insert(kind.as_str()), "duplicate taxonomy tag");
        assert_eq!(FailureKind::parse(kind.as_str()), Some(kind));
    }
    assert!(
        !tags.iter().any(|tag| *tag == "regression"),
        "regression is modelled as a relation, not as a cause"
    );
}

#[test]
fn a_corrected_diagnosis_preserves_the_original_observation() {
    let original = event("f-1", FailureOutcome::Residual(ResidualId::new("res-1")));
    let mut ledger = FailureLedger::new();
    ledger
        .record(original.clone())
        .expect("the observation is recorded");

    let first = Diagnosis::new(
        "d-1",
        "f-1",
        FailureKind::MathematicalResidual,
        Confidence::Medium,
        DiagnosisRelation::Confirms,
    )
    .with_evidence(vec![Evidence::new(
        EvidenceSource::Residual,
        "residual res-1",
    )])
    .with_rationale("first reading");
    ledger
        .diagnose(first)
        .expect("the first diagnosis is appended");

    let corrected = Diagnosis::new(
        "d-2",
        "f-1",
        FailureKind::MissingRangeBound,
        Confidence::High,
        DiagnosisRelation::Corrects,
    )
    .with_evidence(vec![Evidence::new(
        EvidenceSource::SyntheticFixture,
        "synthetic range-bound witness",
    )])
    .with_supersedes("d-1")
    .with_rationale("the residual is a missing range bound, not an unspecified residual");
    ledger
        .diagnose(corrected.clone())
        .expect("the corrected diagnosis is appended");

    let stored = ledger
        .event(&FailureId::new("f-1"))
        .expect("the event is still present");
    assert_eq!(
        stored, &original,
        "the observation must never be mutated by a diagnosis"
    );
    assert_eq!(
        stored.classify().kind,
        FailureKind::MathematicalResidual,
        "the observation still classifies from its own record"
    );

    let diagnoses = ledger.diagnoses_for(&FailureId::new("f-1"));
    assert_eq!(diagnoses.len(), 2);
    assert_eq!(diagnoses[0].id.as_str(), "d-1");
    assert_eq!(
        diagnoses[1].supersedes.as_ref().map(|id| id.as_str()),
        Some("d-1")
    );
    assert_eq!(
        ledger
            .latest_diagnosis(&FailureId::new("f-1"))
            .expect("a latest diagnosis exists")
            .id,
        corrected.id
    );

    let orphan = Diagnosis::new(
        "d-orphan",
        "f-1",
        FailureKind::MissingPremise,
        Confidence::Low,
        DiagnosisRelation::Corrects,
    )
    .with_evidence(vec![Evidence::new(
        EvidenceSource::SyntheticFixture,
        "synthetic",
    )])
    .with_rationale("names no earlier diagnosis");
    assert!(
        ledger.diagnose(orphan).is_err(),
        "a correction must name the earlier diagnosis it corrects"
    );
}

#[test]
fn edges_are_hypotheses_until_independently_established() {
    let a = FailureId::new("f-a");
    let origin = FailureId::new("f-origin");
    let mut graph = FailureGraph::new();

    graph
        .add_hypothesis(
            a.clone(),
            origin.clone(),
            FailureEdgeKind::CausedBy,
            vec![Evidence::new(
                EvidenceSource::SyntheticFixture,
                "proposed cause",
            )],
        )
        .expect("a hypothesis is accepted");
    assert_eq!(
        graph.status(&a, &origin, FailureEdgeKind::CausedBy),
        Some(EdgeStatus::Hypothesis)
    );
    assert!(
        graph.causes(&a).is_empty(),
        "a hypothesis must not be read as a cause"
    );

    let promotion_attempt = FailureEdge {
        from: a.clone(),
        to: origin.clone(),
        kind: FailureEdgeKind::CausedBy,
        status: EdgeStatus::Established,
        evidence: vec![Evidence::new(
            EvidenceSource::SyntheticFixture,
            "silent promotion",
        )],
    };
    assert!(
        graph.add_edge(promotion_attempt).is_err(),
        "add_edge must not silently promote an existing hypothesis"
    );
    assert_eq!(
        graph.status(&a, &origin, FailureEdgeKind::CausedBy),
        Some(EdgeStatus::Hypothesis)
    );

    graph
        .establish(
            &a,
            &origin,
            FailureEdgeKind::CausedBy,
            vec![Evidence::validated(
                EvidenceSource::SyntheticFixture,
                "checked synthetic arithmetic origin",
            )],
        )
        .expect("explicit establishment with validated evidence succeeds");
    assert_eq!(graph.causes(&a), vec![origin]);
}

fn build_cluster(reverse: bool) -> FailureGraph {
    let left = FailureId::new("f-left");
    let origin = FailureId::new("f-origin");
    let right = FailureId::new("f-right");
    let mut edges = vec![
        (left.clone(), origin.clone(), FailureEdgeKind::CausedBy),
        (right.clone(), origin.clone(), FailureEdgeKind::CausedBy),
        (left.clone(), right.clone(), FailureEdgeKind::DependsOn),
    ];
    if reverse {
        edges.reverse();
    }
    let mut graph = FailureGraph::new();
    for (from, to, kind) in edges {
        graph
            .add_hypothesis(from.clone(), to.clone(), kind, Vec::new())
            .expect("hypothesis");
        graph
            .establish(
                &from,
                &to,
                kind,
                vec![Evidence::validated(
                    EvidenceSource::SyntheticFixture,
                    "synthetic checked arithmetic origin",
                )],
            )
            .expect("established");
    }
    graph
}

#[test]
fn a_cluster_shares_a_checked_origin_independent_of_insertion_order() {
    let left = FailureId::new("f-left");
    let origin = FailureId::new("f-origin");
    let right = FailureId::new("f-right");
    let expected = vec![left.clone(), origin.clone(), right.clone()];

    let forward = build_cluster(false);
    let reverse = build_cluster(true);
    assert_eq!(forward.cluster(&left), expected);
    assert_eq!(reverse.cluster(&left), expected);

    assert_eq!(forward.causes(&left), vec![origin.clone()]);
    assert_eq!(forward.causes(&right), vec![origin.clone()]);

    // A later hypothesis does not add a cause.
    let mut with_hypothesis = forward;
    with_hypothesis
        .add_hypothesis(
            left.clone(),
            FailureId::new("f-unestablished"),
            FailureEdgeKind::CausedBy,
            Vec::new(),
        )
        .expect("hypothesis");
    assert_eq!(
        with_hypothesis.causes(&left),
        vec![origin],
        "causes reads established CausedBy edges only"
    );
}

#[test]
fn a_directed_cycle_is_reported_and_topological_order_refused() {
    let a = FailureId::new("f-a");
    let b = FailureId::new("f-b");
    let mut graph = FailureGraph::new();
    for (from, to) in [(a.clone(), b.clone()), (b.clone(), a.clone())] {
        graph
            .add_hypothesis(
                from.clone(),
                to.clone(),
                FailureEdgeKind::DependsOn,
                Vec::new(),
            )
            .expect("hypothesis");
        graph
            .establish(
                &from,
                &to,
                FailureEdgeKind::DependsOn,
                vec![Evidence::validated(
                    EvidenceSource::SyntheticFixture,
                    "synthetic dependency",
                )],
            )
            .expect("established");
    }

    let cycle = graph.cycle().expect("the cycle is explicitly reported");
    assert!(cycle.members.contains(&a));
    assert!(cycle.members.contains(&b));
    assert!(graph.topological_order().is_err(), "a cycle is refused");
    assert_eq!(
        graph.cluster(&a),
        vec![a, b],
        "cluster traversal terminates on a cycle"
    );
}

#[test]
fn negative_knowledge_authority_split_is_enforced() {
    let invariant_domain = Domain::new("exit@0x68:invariant");
    let tactic_domain = Domain::new("body@0x40:linear-arith");
    let mut registry = NegativeKnowledgeRegistry::new();

    registry
        .add(
            NegativeKnowledge::certified(
                "k-inv",
                FailureKind::IncorrectInvariant,
                "invariant I is refuted by a checked countermodel",
                invariant_domain.clone(),
            )
            .with_scope(ExclusionScope::for_candidate("invariant-I"))
            .with_evidence(vec![Evidence::new(
                EvidenceSource::SyntheticFixture,
                "synthetic checked countermodel for I",
            )]),
        )
        .expect("a certified impossibility with evidence and a scope is accepted");

    registry
        .add(NegativeKnowledge::empirical(
            "k-tactic",
            FailureKind::TacticFailure,
            "tactic T failed three times",
            tactic_domain.clone(),
            3,
        ))
        .expect("an empirical strategy failure is accepted");

    let invariant_candidate = Candidate::new("invariant-I", invariant_domain.clone());
    assert!(registry.may_exclude(&invariant_candidate, &invariant_domain));
    assert_eq!(
        registry.decision(&invariant_candidate, &invariant_domain),
        KnowledgeDecision::Exclude {
            knowledge: KnowledgeId::new("k-inv")
        }
    );

    let tactic_candidate = Candidate::new("tactic-T", tactic_domain.clone());
    assert!(
        !registry.may_exclude(&tactic_candidate, &tactic_domain),
        "three failures are not a certified impossibility"
    );
    assert_eq!(registry.scheduling_weight(&tactic_domain), 3);
    assert_eq!(
        registry.decision(&tactic_candidate, &tactic_domain),
        KnowledgeDecision::Schedule { weight: 3 }
    );

    let elsewhere = Domain::new("exit@0x90:invariant");
    assert!(
        !registry.may_exclude(
            &Candidate::new("invariant-J", elsewhere.clone()),
            &elsewhere
        ),
        "a certified impossibility does not leak across domains"
    );

    assert!(
        registry
            .add(NegativeKnowledge::empirical(
                "k-zero",
                FailureKind::TacticFailure,
                "no attempts",
                Domain::new("d-zero"),
                0,
            ))
            .is_err(),
        "an empirical failure needs at least one attempt"
    );
    assert!(
        registry
            .add(NegativeKnowledge::certified(
                "k-bare",
                FailureKind::IncorrectInvariant,
                "bare claim",
                Domain::new("d-bare"),
            ))
            .is_err(),
        "a certified impossibility without evidence is refused"
    );
    assert_eq!(registry.len(), 2);
    assert!(!registry.is_empty());
    assert_eq!(
        Authority::parse(Authority::CertifiedImpossibility.as_str()),
        Some(Authority::CertifiedImpossibility)
    );
}

#[test]
fn resource_exhaustion_and_invalid_certificates_are_not_false_theorems() {
    let exhausted = event(
        "f-res",
        FailureOutcome::ResourceExhausted {
            limit: ResourceLimit::new(ResourceKind::Memory, "12G"),
        },
    );
    let classification = exhausted.classify();
    assert_eq!(classification.kind, FailureKind::ResourceExhaustion);
    assert!(!classification.is_verified_refutation());
    assert_ne!(classification.kind, FailureKind::VerifiedCounterexample);
    assert!(
        classification
            .caveat
            .as_deref()
            .unwrap_or_default()
            .contains("neither refutes"),
        "the caveat must deny that a timeout refutes the proposition"
    );

    let rejected = event(
        "f-rejected",
        FailureOutcome::Counterexample {
            proposition: "the accumulator equals the product".to_string(),
            witness: "candidate witness".to_string(),
            validation: WitnessValidation::rejected("checker found a type error"),
        },
    );
    let rejected_classification = rejected.classify();
    assert_eq!(rejected_classification.kind, FailureKind::MissingWitness);
    assert!(!rejected_classification.is_verified_refutation());

    let unvalidated = event(
        "f-unvalidated",
        FailureOutcome::Counterexample {
            proposition: "the accumulator equals the product".to_string(),
            witness: "candidate witness".to_string(),
            validation: WitnessValidation::Unvalidated,
        },
    );
    let unvalidated_classification = unvalidated.classify();
    assert_eq!(unvalidated_classification.kind, FailureKind::MissingWitness);
    assert!(!unvalidated_classification.is_verified_refutation());

    let labelled_without_checker = event(
        "f-bare-check",
        FailureOutcome::Counterexample {
            proposition: "P".to_string(),
            witness: "w".to_string(),
            validation: WitnessValidation::checked("", ""),
        },
    );
    assert_eq!(
        labelled_without_checker.classify().kind,
        FailureKind::MissingWitness,
        "a 'checked' label without a checker and domain is not validation"
    );
}

#[test]
fn observed_evidence_cannot_establish_an_edge() {
    let from = FailureId::new("f-obs-from");
    let to = FailureId::new("f-obs-to");
    let mut graph = FailureGraph::new();
    graph
        .add_hypothesis(
            from.clone(),
            to.clone(),
            FailureEdgeKind::CausedBy,
            Vec::new(),
        )
        .expect("a hypothesis is accepted");

    let observed = Evidence::new(EvidenceSource::SyntheticFixture, "merely observed");
    assert_eq!(
        observed.authority(),
        EvidenceAuthority::Observed,
        "Evidence::new defaults to observation"
    );

    let error = graph
        .establish(&from, &to, FailureEdgeKind::CausedBy, vec![observed])
        .expect_err("observed-only evidence must not establish an edge");
    assert!(
        error.contains("Validated or CertifiedExclusion"),
        "the refusal names the required authority: {error}"
    );
    assert_eq!(
        graph.status(&from, &to, FailureEdgeKind::CausedBy),
        Some(EdgeStatus::Hypothesis),
        "a refused establishment leaves the edge a hypothesis"
    );
    assert!(
        graph.causes(&from).is_empty(),
        "a hypothesis is not read as a cause"
    );

    let error = graph
        .establish(&from, &to, FailureEdgeKind::CausedBy, Vec::new())
        .expect_err("empty evidence must not establish an edge");
    assert!(
        error.contains("requires evidence"),
        "the refusal names the missing evidence: {error}"
    );
    assert_eq!(
        graph.status(&from, &to, FailureEdgeKind::CausedBy),
        Some(EdgeStatus::Hypothesis),
        "the edge stays a hypothesis after an empty-evidence refusal"
    );
}

#[test]
fn validated_evidence_establishes_an_edge() {
    let from = FailureId::new("f-val-from");
    let to = FailureId::new("f-val-to");
    let mut graph = FailureGraph::new();
    graph
        .add_hypothesis(
            from.clone(),
            to.clone(),
            FailureEdgeKind::CausedBy,
            Vec::new(),
        )
        .expect("a hypothesis is accepted");

    let from_with_method =
        Evidence::new(EvidenceSource::Validation, "observed once").with_validated_authority();
    assert_eq!(
        from_with_method.authority(),
        EvidenceAuthority::Validated,
        "with_validated_authority promotes an item to validated"
    );

    graph
        .establish(
            &from,
            &to,
            FailureEdgeKind::CausedBy,
            vec![
                Evidence::validated(EvidenceSource::Validation, "independently checked cause"),
                from_with_method,
            ],
        )
        .expect("validated evidence establishes the edge");

    assert_eq!(
        graph.status(&from, &to, FailureEdgeKind::CausedBy),
        Some(EdgeStatus::Established)
    );
    assert_eq!(graph.causes(&from), vec![to]);
}

#[test]
fn same_domain_different_candidate_is_not_excluded() {
    let domain = Domain::new("exit@0x68:invariant");
    let refutation = validate_refutation("aabbccdd", "00112233").expect("valid refutation");
    let mut registry = NegativeKnowledgeRegistry::new();
    registry
        .add(
            NegativeKnowledge::certified(
                "k-A",
                FailureKind::IncorrectInvariant,
                "proposition A is impossible",
                domain.clone(),
            )
            .with_scope(ExclusionScope::for_candidate("candidate-A"))
            .with_evidence(vec![Evidence::certified_exclusion(
                EvidenceSource::Validation,
                &refutation,
                "checked countermodel for A",
            )]),
        )
        .expect("a certified impossibility with evidence and a scope is accepted");

    let candidate_a = Candidate::new("candidate-A", domain.clone());
    let candidate_b = Candidate::new("candidate-B", domain.clone());

    assert!(
        registry.may_exclude(&candidate_a, &domain),
        "the scoped candidate is excluded"
    );
    assert_eq!(
        registry.decision(&candidate_a, &domain),
        KnowledgeDecision::Exclude {
            knowledge: KnowledgeId::new("k-A")
        }
    );

    assert!(
        !registry.may_exclude(&candidate_b, &domain),
        "a different candidate in the same domain is not excluded"
    );
    assert_eq!(
        registry.decision(&candidate_b, &domain),
        KnowledgeDecision::Permit,
        "another proposition in the same domain is permitted, not excluded"
    );

    // A proposition-scoped exclusion covers only the matching digest.
    let prop_domain = Domain::new("exit@0x90:invariant");
    let prop_refutation = validate_refutation("ffee", "ddcc").expect("valid refutation");
    let mut prop_registry = NegativeKnowledgeRegistry::new();
    prop_registry
        .add(
            NegativeKnowledge::certified(
                "k-P",
                FailureKind::IncorrectInvariant,
                "proposition P is impossible",
                prop_domain.clone(),
            )
            .with_scope(ExclusionScope::for_proposition("ddcc"))
            .with_evidence(vec![Evidence::certified_exclusion(
                EvidenceSource::Validation,
                &prop_refutation,
                "checked countermodel for P",
            )]),
        )
        .expect("a proposition-scoped certified impossibility is accepted");
    let p = Candidate::new("candidate-P", prop_domain.clone()).with_proposition_digest("ddcc");
    let other =
        Candidate::new("candidate-other", prop_domain.clone()).with_proposition_digest("9999");
    assert!(prop_registry.may_exclude(&p, &prop_domain));
    assert!(
        !prop_registry.may_exclude(&other, &prop_domain),
        "a different proposition digest in the same domain is not excluded"
    );

    // A class-scoped exclusion covers declared members only.
    let class_domain = Domain::new("exit@0xa0:invariant");
    let class = CandidateClass::new("additive-invariant", "class-key-7");
    let class_refutation = validate_refutation("1234", "5678").expect("valid refutation");
    let mut class_registry = NegativeKnowledgeRegistry::new();
    class_registry
        .add(
            NegativeKnowledge::certified(
                "k-C",
                FailureKind::IncorrectInvariant,
                "the class is impossible",
                class_domain.clone(),
            )
            .with_scope(ExclusionScope::for_class(class.clone()))
            .with_evidence(vec![Evidence::certified_exclusion(
                EvidenceSource::Validation,
                &class_refutation,
                "checked class refutation",
            )]),
        )
        .expect("a class-scoped certified impossibility is accepted");
    let member = Candidate::new("member-1", class_domain.clone()).with_class(class.clone());
    let outsider = Candidate::new("outsider", class_domain.clone());
    assert!(class_registry.may_exclude(&member, &class_domain));
    assert!(
        !class_registry.may_exclude(&outsider, &class_domain),
        "a candidate outside the named class is not excluded"
    );
}

#[test]
fn certified_exclusion_requires_the_validation_authority() {
    // `validate_refutation` is the only documented path to a CertifiedRefutation
    // (and therefore to CertifiedExclusion evidence); it refuses malformed input.
    assert!(
        validate_refutation("", "ab").is_err(),
        "an empty certificate digest is refused"
    );
    assert!(
        validate_refutation("ab", "").is_err(),
        "an empty proposition digest is refused"
    );
    assert!(
        validate_refutation("not-hex", "ab").is_err(),
        "a non-hex certificate digest is refused"
    );
    assert!(
        validate_refutation("abc", "ab").is_err(),
        "an odd-length certificate digest is refused"
    );

    let token = validate_refutation("deadbeef", "cafef00d")
        .expect("a well-formed certificate and proposition are accepted");
    assert_eq!(token.certificate_digest(), "deadbeef");
    assert_eq!(token.proposition_digest(), "cafef00d");

    let evidence = Evidence::certified_exclusion(
        EvidenceSource::Validation,
        &token,
        "the checker refuted the proposition",
    );
    assert_eq!(
        evidence.authority(),
        EvidenceAuthority::CertifiedExclusion,
        "only the validated-refutation path yields certified exclusion"
    );
    assert!(evidence.establishes_edge());

    // A certified impossibility still needs an exact scope, even with evidence.
    let mut registry = NegativeKnowledgeRegistry::new();
    assert!(
        registry
            .add(
                NegativeKnowledge::certified(
                    "k-unscoped",
                    FailureKind::IncorrectInvariant,
                    "a claim with no exact scope",
                    Domain::new("d-unscoped"),
                )
                .with_evidence(vec![evidence]),
            )
            .is_err(),
        "a certified impossibility without an exact scope is refused"
    );
}

#[test]
fn empirical_failures_never_exclude() {
    let domain = Domain::new("body@0x40:linear-arith");
    let mut registry = NegativeKnowledgeRegistry::new();
    registry
        .add(NegativeKnowledge::empirical(
            "k-emp",
            FailureKind::TacticFailure,
            "tactic T failed repeatedly",
            domain.clone(),
            4,
        ))
        .expect("an empirical strategy failure is accepted");

    let candidate = Candidate::new("tactic-T", domain.clone());
    assert!(
        !registry.may_exclude(&candidate, &domain),
        "repeated empirical failure is not a certified impossibility"
    );
    assert_eq!(
        registry.decision(&candidate, &domain),
        KnowledgeDecision::Schedule { weight: 4 },
        "empirical failure schedules, it never excludes"
    );
}

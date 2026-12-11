//! T11.81.1–.3: the typed failure IR, the failure graph, and the
//! negative-knowledge authority split.
//!
//! Every fact in these tests is synthetic and typed. There is no kernel call, no
//! HOL invocation, no solver, and no production path. The tests are the receipt
//! for the exploration-plane module `tekmerion::tools::failure`.

use std::collections::BTreeSet;

use tekmerion::tools::failure::{
    certify_refutation, validate_refutation, Authority, BackendId, Candidate, CandidateClass,
    CheckedEvidence, CheckedRefutation, CheckedVerdictRecord, Confidence, Cost, Dependency,
    Diagnosis, DiagnosisRelation, Domain, EdgeStatus, EventId, Evidence, EvidenceAuthority,
    EvidenceSource, ExclusionScope, FailureEdge, FailureEdgeKind, FailureEvent, FailureGraph,
    FailureId, FailureKind, FailureLedger, FailureOutcome, KnowledgeDecision, KnowledgeId,
    NegativeKnowledge, NegativeKnowledgeRegistry, ObligationId, Operation, ProofStateId,
    Provenance, Refusal, RefutationStatus, ResidualId, ResourceKind, ResourceLimit, Retention,
    RetentionTier, SemanticContext, SemanticContextId, WitnessValidation,
};
use tekmerion::tools::json::{encode, parse};

/// A deterministic 64-character lowercase hex digest.
fn digest(byte: u8) -> String {
    format!("{byte:02x}").repeat(32)
}

/// A fully checked verdict record. Only the token path - `CheckedEvidence` or
/// `CheckedRefutation` - may raise authority; the raw record is data.
fn checked_record() -> CheckedVerdictRecord {
    CheckedVerdictRecord {
        status: RefutationStatus::Checked,
        axiom_mask: vec![1, 2, 3],
        hyp: 0,
        frees: 0,
        certificate_digest: digest(0xaa),
        proposition_digest: digest(0xbb),
        semantics_digest: digest(0xcc),
        artifact_digest: digest(0xdd),
    }
}

/// The validated-authority token used by graph tests.
fn checked_evidence() -> CheckedEvidence {
    CheckedEvidence::from_record(&checked_record()).expect("a fully checked record mints evidence")
}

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
    let cases = [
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
            vec![Evidence::validated_by(
                &checked_evidence(),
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
                vec![Evidence::validated_by(
                    &checked_evidence(),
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
                vec![Evidence::validated_by(
                    &checked_evidence(),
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

    let record = checked_record();
    let checked =
        CheckedRefutation::from_record(&record).expect("a fully checked record is a refutation");
    let context = SemanticContext::new(record.semantics_digest.clone());
    let scope = ExclusionScope::for_candidate("invariant-I");
    let certified =
        certify_refutation(&checked, &scope, &context).expect("the token binds an exact scope");

    registry
        .add(
            NegativeKnowledge::certified(
                "k-inv",
                FailureKind::IncorrectInvariant,
                "invariant I is refuted by a checked countermodel",
                invariant_domain.clone(),
            )
            .with_scope(scope)
            .with_evidence(vec![
                Evidence::new(
                    EvidenceSource::SyntheticFixture,
                    "synthetic checked countermodel for I",
                ),
                Evidence::certified_exclusion(
                    EvidenceSource::Validation,
                    &certified,
                    "checked countermodel for I",
                ),
            ]),
        )
        .expect("a certified impossibility with a certified token and a scope is accepted");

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

    let token = checked_evidence();
    let from_with_method =
        Evidence::validated_by(&token, EvidenceSource::Validation, "observed once");
    assert_eq!(
        from_with_method.authority(),
        EvidenceAuthority::Validated,
        "a checked token promotes an item to validated"
    );

    graph
        .establish(
            &from,
            &to,
            FailureEdgeKind::CausedBy,
            vec![
                Evidence::validated_by(
                    &token,
                    EvidenceSource::Validation,
                    "independently checked cause",
                ),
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
    let record = checked_record();
    let checked = CheckedRefutation::from_record(&record).expect("a checked record");
    let context = SemanticContext::new(record.semantics_digest.clone());
    let scope = ExclusionScope::for_candidate("candidate-A");
    let certified =
        certify_refutation(&checked, &scope, &context).expect("the token binds a candidate scope");
    let mut registry = NegativeKnowledgeRegistry::new();
    registry
        .add(
            NegativeKnowledge::certified(
                "k-A",
                FailureKind::IncorrectInvariant,
                "proposition A is impossible",
                domain.clone(),
            )
            .with_scope(scope)
            .with_evidence(vec![Evidence::certified_exclusion(
                EvidenceSource::Validation,
                &certified,
                "checked countermodel for A",
            )]),
        )
        .expect("a certified impossibility with a certified token and a scope is accepted");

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
    let prop_digest = digest(0x41);
    let prop_record = CheckedVerdictRecord {
        proposition_digest: prop_digest.clone(),
        certificate_digest: digest(0x42),
        ..checked_record()
    };
    let prop_checked = CheckedRefutation::from_record(&prop_record).expect("a checked record");
    let prop_context = SemanticContext::new(prop_record.semantics_digest.clone());
    let prop_scope = ExclusionScope::for_proposition(prop_digest.clone());
    let prop_certified = certify_refutation(&prop_checked, &prop_scope, &prop_context)
        .expect("the token binds a proposition scope");
    let mut prop_registry = NegativeKnowledgeRegistry::new();
    prop_registry
        .add(
            NegativeKnowledge::certified(
                "k-P",
                FailureKind::IncorrectInvariant,
                "proposition P is impossible",
                prop_domain.clone(),
            )
            .with_scope(prop_scope)
            .with_evidence(vec![Evidence::certified_exclusion(
                EvidenceSource::Validation,
                &prop_certified,
                "checked countermodel for P",
            )]),
        )
        .expect("a proposition-scoped certified impossibility is accepted");
    let p = Candidate::new("candidate-P", prop_domain.clone()).with_proposition_digest(prop_digest);
    let other = Candidate::new("candidate-other", prop_domain.clone())
        .with_proposition_digest(digest(0x43));
    assert!(prop_registry.may_exclude(&p, &prop_domain));
    assert!(
        !prop_registry.may_exclude(&other, &prop_domain),
        "a different proposition digest in the same domain is not excluded"
    );

    // A class-scoped exclusion covers declared, evidenced members only.
    let class_domain = Domain::new("exit@0xa0:invariant");
    let class_a = CandidateClass::new("additive-invariant", digest(0x51));
    let class_record = CheckedVerdictRecord {
        proposition_digest: class_a.member_key.clone(),
        certificate_digest: digest(0x52),
        semantics_digest: digest(0x53),
        artifact_digest: digest(0x54),
        ..checked_record()
    };
    let class_checked = CheckedRefutation::from_record(&class_record).expect("a checked record");
    let class_context = SemanticContext::new(class_record.semantics_digest.clone());
    let class_scope = ExclusionScope::for_class(class_a.clone());
    let class_certified = certify_refutation(&class_checked, &class_scope, &class_context)
        .expect("the class key is the refuted proposition");
    let mut class_registry = NegativeKnowledgeRegistry::new();
    class_registry
        .add(
            NegativeKnowledge::certified(
                "k-C",
                FailureKind::IncorrectInvariant,
                "the class is impossible",
                class_domain.clone(),
            )
            .with_scope(class_scope)
            .with_evidence(vec![Evidence::certified_exclusion(
                EvidenceSource::Validation,
                &class_certified,
                "checked class refutation",
            )]),
        )
        .expect("a class-scoped certified impossibility is accepted");
    let member = Candidate::new("member-1", class_domain.clone())
        .with_class(class_a.with_membership_evidence(digest(0x61)));
    let class_b = CandidateClass::new("multiplicative-invariant", digest(0x55));
    let other_class_member = Candidate::new("member-b", class_domain.clone())
        .with_class(class_b.with_membership_evidence(digest(0x62)));
    let outsider = Candidate::new("outsider", class_domain.clone());
    assert!(class_registry.may_exclude(&member, &class_domain));
    assert!(
        !class_registry.may_exclude(&other_class_member, &class_domain),
        "a same-domain candidate in a different class is not excluded"
    );
    assert!(
        !class_registry.may_exclude(&outsider, &class_domain),
        "a candidate outside the named class is not excluded"
    );
}

#[test]
fn same_domain_different_class_is_not_excluded() {
    let domain = Domain::new("exit@0xc0:invariant");
    let refuted_class = CandidateClass::new("additive-invariant", digest(0x81));
    let record = CheckedVerdictRecord {
        proposition_digest: refuted_class.member_key.clone(),
        certificate_digest: digest(0x82),
        semantics_digest: digest(0x83),
        artifact_digest: digest(0x84),
        ..checked_record()
    };
    let checked = CheckedRefutation::from_record(&record).expect("a checked record");
    let context = SemanticContext::new(record.semantics_digest.clone());
    let scope = ExclusionScope::for_class(refuted_class.clone());
    let certified =
        certify_refutation(&checked, &scope, &context).expect("the class key binds the refutation");
    let mut registry = NegativeKnowledgeRegistry::new();
    registry
        .add(
            NegativeKnowledge::certified(
                "k-class-A",
                FailureKind::IncorrectInvariant,
                "class A is impossible",
                domain.clone(),
            )
            .with_scope(scope)
            .with_evidence(vec![Evidence::certified_exclusion(
                EvidenceSource::Validation,
                &certified,
                "checked refutation of class A",
            )]),
        )
        .expect("a class-scoped certified impossibility is accepted");

    let class_a_member = Candidate::new("a-member", domain.clone())
        .with_class(refuted_class.with_membership_evidence(digest(0x85)));
    let class_b = CandidateClass::new("multiplicative-invariant", digest(0x86));
    let class_b_member = Candidate::new("b-member", domain.clone())
        .with_class(class_b.with_membership_evidence(digest(0x87)));

    assert!(registry.may_exclude(&class_a_member, &domain));
    assert!(
        !registry.may_exclude(&class_b_member, &domain),
        "a same-domain candidate in a different class is not excluded"
    );
}

#[test]
fn forged_hex_pair_cannot_certify_a_refutation() {
    // The old pair path still records an observation, but it is not authority.
    let observed = validate_refutation("aa", "bb").expect("the compatibility path records a claim");
    assert_eq!(observed.certificate_digest(), "aa");
    assert_eq!(observed.proposition_digest(), "bb");
    assert_eq!(
        observed.authority(),
        EvidenceAuthority::Observed,
        "a bare hex pair is observed, never certified"
    );

    // There is no conversion from an observed pair to a checked refutation. A
    // record that merely echoes the forged pair is not a 64-hex checked record.
    let mut forged = checked_record();
    forged.certificate_digest = "aa".to_string();
    forged.proposition_digest = "bb".to_string();
    assert!(
        matches!(
            CheckedRefutation::from_record(&forged),
            Err(Refusal::MalformedDigest {
                field: "certificate_digest",
                ..
            })
        ),
        "a bare pair cannot become a checked refutation"
    );
}

#[test]
fn a_refused_verdict_cannot_certify() {
    for status in [
        RefutationStatus::Refused,
        RefutationStatus::Timeout,
        RefutationStatus::Capped,
    ] {
        let mut record = checked_record();
        record.status = status;
        assert_eq!(
            CheckedRefutation::from_record(&record).expect_err("a non-checked status is refused"),
            Refusal::StatusNotChecked(status.as_str().to_string())
        );
    }
}

#[test]
fn a_checked_verdict_with_wrong_mask_is_refused() {
    let mut wrong_mask = checked_record();
    wrong_mask.axiom_mask = vec![1, 2];
    assert_eq!(
        CheckedRefutation::from_record(&wrong_mask)
            .expect_err("a non-foundational mask is refused"),
        Refusal::NonFoundationalAxiomMask(vec![1, 2])
    );

    let mut hypotheses = checked_record();
    hypotheses.hyp = 1;
    assert_eq!(
        CheckedRefutation::from_record(&hypotheses)
            .expect_err("an undischarged hypothesis is refused"),
        Refusal::UndischargedHypotheses(1)
    );

    let mut free = checked_record();
    free.frees = 2;
    assert_eq!(
        CheckedRefutation::from_record(&free).expect_err("a free variable is refused"),
        Refusal::FreeVariables(2)
    );
}

#[test]
fn digest_mismatch_between_record_fields_is_refused() {
    let record = checked_record();
    let checked = CheckedRefutation::from_record(&record).expect("a checked record");
    let context = SemanticContext::new(record.semantics_digest.clone());

    // The scope names a proposition the record did not refute.
    let wrong_proposition = ExclusionScope::for_proposition(digest(0xee));
    assert_eq!(
        certify_refutation(&checked, &wrong_proposition, &context)
            .expect_err("a mismatched proposition is refused"),
        Refusal::DigestMismatch {
            field: "proposition_digest",
            expected: record.proposition_digest.clone(),
            found: digest(0xee),
        }
    );

    // The context digest disagrees with the record's semantic-context digest.
    let wrong_context = SemanticContext::new(digest(0xef));
    let proposition_scope = ExclusionScope::for_proposition(record.proposition_digest.clone());
    assert_eq!(
        certify_refutation(&checked, &proposition_scope, &wrong_context)
            .expect_err("a mismatched context is refused"),
        Refusal::DigestMismatch {
            field: "semantics_digest",
            expected: record.semantics_digest.clone(),
            found: digest(0xef),
        }
    );

    // A class key that is not the refuted proposition is refused.
    let class_scope = ExclusionScope::for_class(CandidateClass::new("other-class", digest(0x11)));
    assert!(
        matches!(
            certify_refutation(&checked, &class_scope, &context),
            Err(Refusal::ClassKeyMismatch { .. })
        ),
        "a class key must bind the refuted proposition"
    );
}

#[test]
fn class_membership_is_required() {
    let domain = Domain::new("exit@0xb0:invariant");
    let class = CandidateClass::new("additive-invariant", digest(0x71));
    let record = CheckedVerdictRecord {
        proposition_digest: class.member_key.clone(),
        certificate_digest: digest(0x72),
        semantics_digest: digest(0x73),
        artifact_digest: digest(0x74),
        ..checked_record()
    };
    let checked = CheckedRefutation::from_record(&record).expect("a checked record");
    let context = SemanticContext::new(record.semantics_digest.clone());
    let scope = ExclusionScope::for_class(class.clone());
    let certified =
        certify_refutation(&checked, &scope, &context).expect("the class key binds the refutation");
    let mut registry = NegativeKnowledgeRegistry::new();
    registry
        .add(
            NegativeKnowledge::certified(
                "k-membership",
                FailureKind::IncorrectInvariant,
                "the class is impossible",
                domain.clone(),
            )
            .with_scope(scope)
            .with_evidence(vec![Evidence::certified_exclusion(
                EvidenceSource::Validation,
                &certified,
                "checked class refutation",
            )]),
        )
        .expect("a class-scoped certified impossibility is accepted");

    let bare_claim = Candidate::new("member-bare", domain.clone()).with_class(class.clone());
    assert!(
        !registry.may_exclude(&bare_claim, &domain),
        "a class key without membership evidence never excludes"
    );

    let evidenced = Candidate::new("member-evidenced", domain.clone())
        .with_class(class.with_membership_evidence(digest(0x75)));
    assert!(
        registry.may_exclude(&evidenced, &domain),
        "a declared member with membership evidence is excluded"
    );
}

#[test]
fn certified_exclusion_requires_the_validation_authority() {
    // The compatibility path only observes; it refuses malformed input and a
    // well-formed pair still carries observation authority only.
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

    let observed = validate_refutation("deadbeef", "cafef00d")
        .expect("a well-formed observed pair is recorded");
    assert_eq!(observed.certificate_digest(), "deadbeef");
    assert_eq!(observed.proposition_digest(), "cafef00d");
    assert_eq!(
        observed.authority(),
        EvidenceAuthority::Observed,
        "the pair path never carries exclusion authority"
    );

    // Only a checked record bound to an exact scope can certify.
    let record = checked_record();
    let checked = CheckedRefutation::from_record(&record).expect("a checked record");
    let context = SemanticContext::new(record.semantics_digest.clone());
    let scope = ExclusionScope::for_proposition(record.proposition_digest.clone());
    let certified = certify_refutation(&checked, &scope, &context)
        .expect("a checked record and an exact scope certify");
    assert_eq!(certified.certificate_digest(), record.certificate_digest);

    let evidence = Evidence::certified_exclusion(
        EvidenceSource::Validation,
        &certified,
        "the checker refuted the proposition",
    );
    assert_eq!(
        evidence.authority(),
        EvidenceAuthority::CertifiedExclusion,
        "only the certified-exclusion token yields certified exclusion"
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
                .with_evidence(vec![evidence.clone()]),
            )
            .is_err(),
        "a certified impossibility without an exact scope is refused"
    );

    // Observed evidence with a non-empty scope is still not a certification.
    assert!(
        registry
            .add(
                NegativeKnowledge::certified(
                    "k-observed",
                    FailureKind::IncorrectInvariant,
                    "observed evidence cannot exclude",
                    Domain::new("d-observed"),
                )
                .with_scope(ExclusionScope::for_candidate("c-observed"))
                .with_evidence(vec![Evidence::new(
                    EvidenceSource::SyntheticFixture,
                    "merely observed",
                )]),
            )
            .is_err(),
        "observed evidence cannot certify an impossibility"
    );

    // The token's own scope must be the entry's declared scope.
    assert!(
        registry
            .add(
                NegativeKnowledge::certified(
                    "k-mismatched",
                    FailureKind::IncorrectInvariant,
                    "a token for another scope",
                    Domain::new("d-mismatched"),
                )
                .with_scope(ExclusionScope::for_candidate("c-different"))
                .with_evidence(vec![evidence]),
            )
            .is_err(),
        "a token bound to another scope cannot certify this scope"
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

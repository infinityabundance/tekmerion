//! T11.111.2 (XCII.687) — typed obstruction-directed relationship discovery.
//!
//! These tests exercise equality, affine conservation, bounds, congruence,
//! product decomposition, inductive recurrence and the historical unit class,
//! together with exact verification against supplied machine semantics,
//! obstruction-directed ranking (`r^T v != 0`), typed refusals, determinism,
//! minimality and non-regression of the existing unit discovery API.

use tekmerion::tools::arith_derive::{
    discover_relationships, discover_relationships_with_budgets,
    discover_relationships_with_verifier, find_certificate, required_relationships, Budgets,
    CandidateOutcome, CandidateStatus, DiscoveredRelationships, ExactInt, Fraction, LinearForm,
    MachineSemantics, ObstructionContext, ObstructionRefusal, RecurrenceStep,
    RelationshipCandidate, RelationshipClass, RelationshipRefusal, RelationshipVerifier,
    VerificationEvidence, VerificationOutcome,
};
use tekmerion::tools::sha256;

fn rat(value: i64) -> Fraction {
    Fraction::from_i64(value)
}

fn linear(terms: &[(&str, Fraction)], constant: i64) -> LinearForm {
    let mut form = LinearForm::zero();
    for (atom, coefficient) in terms {
        form.atom(atom, coefficient.clone());
    }
    if constant != 0 {
        form = form.with_constant(rat(constant));
    }
    form
}

fn render_form(form: &LinearForm) -> String {
    let mut parts: Vec<String> = form
        .atoms()
        .map(|atom| format!("{}*{atom}", render_fraction(&form.coefficient(atom))))
        .collect();
    if !form.constant().is_zero() {
        parts.push(format!("const={}", render_fraction(form.constant())));
    }
    if parts.is_empty() {
        "0".to_string()
    } else {
        parts.join("+")
    }
}

fn render_fraction(value: &Fraction) -> String {
    if value.is_integer() {
        format!("{}", value.numerator())
    } else {
        format!("{}/{}", value.numerator(), value.denominator())
    }
}

fn assert_forms_equal(left: &LinearForm, right: &LinearForm) {
    let mut atoms: Vec<String> = left.atoms().cloned().collect();
    atoms.extend(right.atoms().cloned());
    atoms.sort();
    atoms.dedup();
    for atom in atoms {
        assert_eq!(
            left.coefficient(&atom),
            right.coefficient(&atom),
            "coefficient of `{atom}`"
        );
    }
    assert_eq!(left.constant(), right.constant(), "constant coefficient");
}

fn assert_exact_linear_verification(
    verification: &VerificationEvidence,
    semantics: &MachineSemantics,
    relation: &LinearForm,
) {
    match verification {
        VerificationEvidence::ExactLinearSpan {
            semantics_facts,
            rank_facts,
            rank_with_relation,
            lambda,
            denominator,
            mu,
        } => {
            assert_eq!(*semantics_facts, semantics.facts.len());
            assert_eq!(rank_facts, rank_with_relation);
            assert_eq!(lambda.len(), semantics.facts.len());
            assert_eq!(mu.len(), semantics.facts.len());
            let mut reconstructed = LinearForm::zero();
            for (coefficient, fact) in lambda.iter().zip(semantics.facts.iter()) {
                let negated = fact.scale(&coefficient.neg());
                reconstructed = reconstructed.sub(&negated);
            }
            assert_forms_equal(&reconstructed, relation);
            let mut scaled = LinearForm::zero();
            for (coefficient, fact) in mu.iter().zip(semantics.facts.iter()) {
                let coeff = Fraction::from_exact_int(coefficient.clone());
                let negated = fact.scale(&coeff.neg());
                scaled = scaled.sub(&negated);
            }
            let expected = relation.scale(&Fraction::from_exact_int(denominator.clone()));
            assert_forms_equal(&scaled, &expected);
        }
        other => panic!("expected exact linear span verification, got {other:?}"),
    }
}

fn augmented_in_span(
    facts: &[LinearForm],
    discovered: &DiscoveredRelationships,
    target: &LinearForm,
) -> bool {
    let mut augmented = facts.to_vec();
    augmented.extend(discovered.relations().cloned());
    find_certificate(&augmented, target).in_span()
}

fn assert_closed_minimal(
    facts: &[LinearForm],
    target: &LinearForm,
    discovered: &DiscoveredRelationships,
) {
    assert!(discovered.is_closed(), "target must be closed");
    assert!(discovered.is_minimal, "relationship set must be minimal");
    assert!(
        augmented_in_span(facts, discovered, target),
        "augmented facts must derive the target"
    );
    for removal in 0..discovered.relationships.len() {
        let mut without = facts.to_vec();
        for (other, relationship) in discovered.relationships.iter().enumerate() {
            if other != removal {
                without.push(relationship.relation.clone());
            }
        }
        assert!(
            !find_certificate(&without, target).in_span(),
            "removing relationship {removal} must leave the target out of span"
        );
    }
}

#[test]
fn unit_candidate_is_adopted_and_closes_exactly() {
    let facts = vec![linear(&[("x", rat(1)), ("z", rat(1))], 0)];
    let target = linear(&[("x", rat(1)), ("z", rat(1)), ("u", rat(1))], 0);
    let semantics = MachineSemantics::new(vec![linear(&[("u", rat(1))], 0)]);
    let candidates = vec![RelationshipCandidate::Unit {
        atom: Some("u".to_string()),
    }];

    let discovered = discover_relationships(&facts, &target, &candidates, &semantics)
        .expect("no budget stop")
        .expect("target is out of span");
    assert_closed_minimal(&facts, &target, &discovered);
    assert_eq!(discovered.relationships.len(), 1);
    let relationship = &discovered.relationships[0];
    assert_eq!(relationship.class, RelationshipClass::Unit);
    assert_eq!(relationship.candidate.render(), "u = 0");
    assert_forms_equal(&relationship.relation, &linear(&[("u", rat(1))], 0));
    assert!(!relationship.obstruction_dot.is_zero());
    assert_exact_linear_verification(
        &relationship.verification,
        &semantics,
        &relationship.relation,
    );

    let terminal = &discovered.candidate_dispositions[0].status;
    assert_eq!(
        terminal,
        &CandidateStatus::Adopted {
            relationship_index: 0
        }
    );
}

#[test]
fn equality_candidate_is_adopted_and_closes_exactly() {
    let facts = vec![linear(&[("x", rat(1)), ("z", rat(-1))], 0)];
    let target = linear(&[("y", rat(1)), ("z", rat(-1))], 0);
    let semantics = MachineSemantics::new(vec![linear(&[("x", rat(1)), ("y", rat(-1))], 0)]);
    let candidates = vec![RelationshipCandidate::Equality {
        left: "x".to_string(),
        right: "y".to_string(),
    }];

    let discovered = discover_relationships(&facts, &target, &candidates, &semantics)
        .expect("no budget stop")
        .expect("target is out of span");
    assert_closed_minimal(&facts, &target, &discovered);
    assert_eq!(discovered.relationships.len(), 1);
    let relationship = &discovered.relationships[0];
    assert_eq!(relationship.class, RelationshipClass::Equality);
    assert_eq!(relationship.candidate.render(), "x = y");
    assert_forms_equal(
        &relationship.relation,
        &linear(&[("x", rat(1)), ("y", rat(-1))], 0),
    );
    assert!(!relationship.obstruction_dot.is_zero());
    assert_exact_linear_verification(
        &relationship.verification,
        &semantics,
        &relationship.relation,
    );
}

#[test]
fn affine_conservation_candidate_is_adopted_and_closes_exactly() {
    let facts = vec![linear(&[("x", rat(1)), ("z", rat(-1))], 0)];
    let target = linear(&[("z", rat(2)), ("y", rat(3))], -7);
    let affine_relation = linear(&[("x", rat(2)), ("y", rat(3))], -7);
    let semantics = MachineSemantics::new(vec![affine_relation.clone()]);
    let candidates = vec![RelationshipCandidate::AffineConservation {
        x: "x".to_string(),
        a: rat(2),
        y: "y".to_string(),
        b: rat(3),
        c: rat(7),
    }];

    let discovered = discover_relationships(&facts, &target, &candidates, &semantics)
        .expect("no budget stop")
        .expect("target is out of span");
    assert_closed_minimal(&facts, &target, &discovered);
    assert_eq!(discovered.relationships.len(), 1);
    let relationship = &discovered.relationships[0];
    assert_eq!(relationship.class, RelationshipClass::AffineConservation);
    assert_eq!(relationship.candidate.render(), "2*x + 3*y = 7");
    assert_forms_equal(&relationship.relation, &affine_relation);
    assert!(!relationship.obstruction_dot.is_zero());
    assert_exact_linear_verification(
        &relationship.verification,
        &semantics,
        &relationship.relation,
    );
}

#[test]
fn bounds_candidate_is_refused_by_name_without_linearisation() {
    let facts = vec![linear(&[("x", rat(1)), ("z", rat(1))], 0)];
    let target = linear(&[("y", rat(1))], 0);
    let semantics = MachineSemantics::new(vec![]);
    let candidate = RelationshipCandidate::Bounds {
        atom: "y".to_string(),
        lower: rat(0),
        upper: rat(255),
    };
    assert!(matches!(
        candidate.linear_relation(),
        Err(RelationshipRefusal::NeedsNonnegativityWitness {
            atom,
            lower,
            upper,
        }) if atom == "y" && *lower == rat(0) && *upper == rat(255)
    ));
    let direct = semantics
        .verify_candidate(&candidate, &Budgets::default())
        .expect("no budget stop");
    assert!(matches!(
        direct,
        VerificationOutcome::Refused(RelationshipRefusal::NeedsNonnegativityWitness { .. })
    ));

    let discovered = discover_relationships(&facts, &target, &[candidate], &semantics)
        .expect("no budget stop")
        .expect("target is out of span");
    assert!(discovered.relationships.is_empty());
    assert!(!discovered.is_closed());
    assert!(!discovered.is_minimal);
    assert!(discovered.residual_obstruction.is_some());
    assert!(matches!(
        &discovered.candidate_dispositions[0].status,
        CandidateStatus::Refused(RelationshipRefusal::NeedsNonnegativityWitness { atom, .. })
            if atom == "y"
    ));
    assert!(discovered.trace[0].selected.is_none());
    assert!(discovered.trace[0].evaluations[0].obstruction_dot.is_none());

    let inverted = RelationshipCandidate::Bounds {
        atom: "y".to_string(),
        lower: rat(9),
        upper: rat(1),
    };
    assert!(matches!(
        inverted.linear_relation(),
        Err(RelationshipRefusal::InvalidCandidate { .. })
    ));
}

#[test]
fn congruence_requires_an_explicit_quotient_witness_and_verifies_exactly() {
    let facts = vec![linear(&[("x", rat(1)), ("y", rat(-1))], -8)];
    let target = linear(&[("q", rat(1))], -2);
    let congruence_relation = linear(&[("x", rat(1)), ("y", rat(-1)), ("q", rat(-4))], 0);
    let semantics = MachineSemantics::new(vec![facts[0].clone(), congruence_relation.clone()]);

    let missing_witness = RelationshipCandidate::Congruence {
        x: "x".to_string(),
        y: "y".to_string(),
        modulus: rat(4),
        quotient_atom: None,
    };
    assert!(matches!(
        missing_witness.linear_relation(),
        Err(RelationshipRefusal::NeedsQuotientWitness { .. })
    ));
    let refused = discover_relationships(&facts, &target, &[missing_witness], &semantics)
        .expect("no budget stop")
        .expect("target is out of span");
    assert!(refused.relationships.is_empty());
    assert!(!refused.is_closed());
    assert!(matches!(
        &refused.candidate_dispositions[0].status,
        CandidateStatus::Refused(RelationshipRefusal::NeedsQuotientWitness {
            x,
            y,
            ..
        }) if x == "x" && y == "y"
    ));

    let with_witness = RelationshipCandidate::Congruence {
        x: "x".to_string(),
        y: "y".to_string(),
        modulus: rat(4),
        quotient_atom: Some("q".to_string()),
    };
    let discovered = discover_relationships(
        &facts,
        &target,
        std::slice::from_ref(&with_witness),
        &semantics,
    )
    .expect("no budget stop")
    .expect("target is out of span");
    assert_closed_minimal(&facts, &target, &discovered);
    assert_eq!(discovered.relationships.len(), 1);
    let relationship = &discovered.relationships[0];
    assert_eq!(relationship.class, RelationshipClass::Congruence);
    assert_forms_equal(&relationship.relation, &congruence_relation);
    assert!(!relationship.obstruction_dot.is_zero());
    assert_exact_linear_verification(
        &relationship.verification,
        &semantics,
        &relationship.relation,
    );

    let zero_modulus = RelationshipCandidate::Congruence {
        x: "x".to_string(),
        y: "y".to_string(),
        modulus: rat(0),
        quotient_atom: Some("q".to_string()),
    };
    assert!(matches!(
        zero_modulus.linear_relation(),
        Err(RelationshipRefusal::InvalidCandidate { .. })
    ));
}

#[test]
fn product_decomposition_is_refused_as_a_nonlinear_term() {
    let facts = vec![linear(&[("x", rat(1)), ("z", rat(1))], 0)];
    let target = linear(&[("y", rat(1))], 0);
    let base = Fraction::from_exact_int(ExactInt::from_u128(1u128 << 64));
    let semantics = MachineSemantics::new(vec![]);
    let candidate = RelationshipCandidate::ProductDecomposition {
        x: "qh".to_string(),
        y: "cur".to_string(),
        low: "qlo".to_string(),
        base,
        high: "qprod".to_string(),
    };
    assert!(matches!(
        candidate.linear_relation(),
        Err(RelationshipRefusal::NonlinearTerm { class, term })
            if class == RelationshipClass::ProductDecomposition && term == "qh * cur"
    ));
    let discovered = discover_relationships(&facts, &target, &[candidate], &semantics)
        .expect("no budget stop")
        .expect("target is out of span");
    assert!(discovered.relationships.is_empty());
    assert!(!discovered.is_closed());
    assert!(matches!(
        &discovered.candidate_dispositions[0].status,
        CandidateStatus::Refused(RelationshipRefusal::NonlinearTerm {
            class: RelationshipClass::ProductDecomposition,
            term,
        }) if term == "qh * cur"
    ));
    assert!(discovered.trace[0].evaluations[0].obstruction_dot.is_none());
}

#[test]
fn affine_recurrence_is_adopted_and_opaque_recurrence_is_refused() {
    let facts = vec![linear(&[("s", rat(1)), ("x", rat(-1))], 0)];
    let target = linear(&[("s_next", rat(1)), ("x", rat(-1)), ("d", rat(-1))], 0);
    let recurrence_relation = linear(&[("s_next", rat(1)), ("s", rat(-1)), ("d", rat(-1))], 0);
    let semantics = MachineSemantics::new(vec![recurrence_relation.clone()]);
    let affine = RelationshipCandidate::InductiveRecurrence {
        state: "s".to_string(),
        next_state: "s_next".to_string(),
        driver: "d".to_string(),
        step: RecurrenceStep::Affine {
            state_coefficient: rat(1),
            driver_coefficient: rat(1),
            constant: rat(0),
        },
    };

    let discovered =
        discover_relationships(&facts, &target, std::slice::from_ref(&affine), &semantics)
            .expect("no budget stop")
            .expect("target is out of span");
    assert_closed_minimal(&facts, &target, &discovered);
    assert_eq!(discovered.relationships.len(), 1);
    let relationship = &discovered.relationships[0];
    assert_eq!(relationship.class, RelationshipClass::InductiveRecurrence);
    assert_eq!(relationship.candidate.render(), "s_next = 1*s + 1*d + 0");
    assert_forms_equal(&relationship.relation, &recurrence_relation);
    assert!(!relationship.obstruction_dot.is_zero());
    assert_exact_linear_verification(
        &relationship.verification,
        &semantics,
        &relationship.relation,
    );

    let opaque = RelationshipCandidate::InductiveRecurrence {
        state: "s".to_string(),
        next_state: "s_next".to_string(),
        driver: "d".to_string(),
        step: RecurrenceStep::opaque("F(s, d) is not affine"),
    };
    assert!(matches!(
        opaque.linear_relation(),
        Err(RelationshipRefusal::UncertifiedRecurrence { .. })
    ));
    let refused = discover_relationships(&facts, &target, &[opaque], &semantics)
        .expect("no budget stop")
        .expect("target is out of span");
    assert!(refused.relationships.is_empty());
    assert!(!refused.is_closed());
    assert!(matches!(
        &refused.candidate_dispositions[0].status,
        CandidateStatus::Refused(RelationshipRefusal::UncertifiedRecurrence { .. })
    ));
}

#[test]
fn false_candidate_with_nonzero_obstruction_effect_is_rejected_by_name() {
    let facts = vec![linear(&[("x", rat(1)), ("y", rat(-1))], -1)];
    let target = linear(&[("x", rat(1)), ("y", rat(-1))], 0);
    let semantics = MachineSemantics::new(vec![facts[0].clone()]);
    let candidate = RelationshipCandidate::Equality {
        left: "x".to_string(),
        right: "y".to_string(),
    };

    let direct = semantics
        .verify_candidate(&candidate, &Budgets::default())
        .expect("no budget stop");
    match direct {
        VerificationOutcome::Refused(RelationshipRefusal::FalseUnderFacts {
            class,
            relation,
            ..
        }) => {
            assert_eq!(class, RelationshipClass::Equality);
            assert_eq!(relation, "x = y");
        }
        other => panic!("expected FalseUnderFacts, got {other:?}"),
    }

    let discovered = discover_relationships(&facts, &target, &[candidate], &semantics)
        .expect("no budget stop")
        .expect("target is out of span");
    assert!(discovered.relationships.is_empty());
    assert!(!discovered.is_closed());
    assert!(discovered.residual_obstruction.is_some());
    let evaluation = &discovered.trace[0].evaluations[0];
    assert!(evaluation
        .obstruction_dot
        .as_ref()
        .is_some_and(|dot| !dot.is_zero()));
    assert!(matches!(
        &evaluation.outcome,
        CandidateOutcome::Refused(RelationshipRefusal::FalseUnderFacts { .. })
    ));
    assert!(matches!(
        &discovered.candidate_dispositions[0].status,
        CandidateStatus::Refused(RelationshipRefusal::FalseUnderFacts { .. })
    ));
}

#[test]
fn unentailed_candidate_fails_closed_without_a_refutation() {
    let facts = vec![linear(&[("x", rat(1)), ("z", rat(1))], 0)];
    let target = linear(&[("y", rat(1))], 0);
    let semantics = MachineSemantics::new(vec![]);
    let candidate = RelationshipCandidate::Equality {
        left: "x".to_string(),
        right: "y".to_string(),
    };
    let direct = semantics
        .verify_candidate(&candidate, &Budgets::default())
        .expect("no budget stop");
    assert!(matches!(
        direct,
        VerificationOutcome::Refused(RelationshipRefusal::NotEntailed { .. })
    ));
    let discovered = discover_relationships(&facts, &target, &[candidate], &semantics)
        .expect("no budget stop")
        .expect("target is out of span");
    assert!(discovered.relationships.is_empty());
    assert!(!discovered.is_closed());
    assert!(matches!(
        &discovered.candidate_dispositions[0].status,
        CandidateStatus::Refused(RelationshipRefusal::NotEntailed { .. })
    ));
}

#[test]
fn obstruction_ranking_selects_nonzero_dot_and_records_zero_effect_as_not_selected() {
    let facts = vec![linear(&[("x", rat(1)), ("z", rat(-1))], 0)];
    let target = linear(&[("y", rat(1)), ("z", rat(-1))], 0);
    let semantics = MachineSemantics::new(vec![
        linear(&[("x", rat(1)), ("z", rat(-1))], 0),
        linear(&[("x", rat(1)), ("y", rat(-1))], 0),
    ]);
    let candidates = vec![
        RelationshipCandidate::Equality {
            left: "x".to_string(),
            right: "z".to_string(),
        },
        RelationshipCandidate::Equality {
            left: "x".to_string(),
            right: "y".to_string(),
        },
    ];

    let discovered = discover_relationships(&facts, &target, &candidates, &semantics)
        .expect("no budget stop")
        .expect("target is out of span");
    assert_closed_minimal(&facts, &target, &discovered);
    assert_eq!(discovered.relationships.len(), 1);
    assert_eq!(discovered.relationships[0].candidate_index, 1);
    assert_eq!(discovered.relationships[0].candidate.render(), "x = y");

    let evaluations = &discovered.trace[0].evaluations;
    assert_eq!(evaluations.len(), 2);
    assert_eq!(evaluations[0].candidate_index, 0);
    assert_eq!(evaluations[0].obstruction_dot, Some(Fraction::zero()));
    assert!(matches!(
        evaluations[0].outcome,
        CandidateOutcome::NotSelected { .. }
    ));
    assert_eq!(evaluations[1].candidate_index, 1);
    assert!(evaluations[1]
        .obstruction_dot
        .as_ref()
        .is_some_and(|dot| !dot.is_zero()));
    assert!(matches!(
        evaluations[1].outcome,
        CandidateOutcome::Adopted { .. }
    ));

    assert!(matches!(
        &discovered.candidate_dispositions[0].status,
        CandidateStatus::NotSelected { obstruction_dot } if obstruction_dot.is_zero()
    ));
    assert_eq!(
        discovered.candidate_dispositions[1].status,
        CandidateStatus::Adopted {
            relationship_index: 0
        }
    );
}

struct RefuseAllVerifier;

impl RelationshipVerifier for RefuseAllVerifier {
    fn verify_candidate(
        &self,
        candidate: &RelationshipCandidate,
        _budgets: &Budgets,
    ) -> Result<VerificationOutcome, ObstructionRefusal> {
        Ok(VerificationOutcome::Refused(
            RelationshipRefusal::UnsupportedClass {
                class: candidate.class(),
            },
        ))
    }
}

#[test]
fn explicit_verifier_interface_fails_closed_with_typed_unsupported_class() {
    let facts = vec![linear(&[("x", rat(1)), ("z", rat(1))], 0)];
    let target = linear(&[("y", rat(1))], 0);
    let candidates = vec![RelationshipCandidate::Equality {
        left: "x".to_string(),
        right: "y".to_string(),
    }];
    let discovered = discover_relationships_with_verifier(
        &facts,
        &target,
        &candidates,
        &RefuseAllVerifier,
        &ObstructionContext::default(),
        &Budgets::default(),
    )
    .expect("no budget stop")
    .expect("target is out of span");
    assert!(discovered.relationships.is_empty());
    assert!(!discovered.is_closed());
    assert!(matches!(
        &discovered.candidate_dispositions[0].status,
        CandidateStatus::Refused(RelationshipRefusal::UnsupportedClass {
            class: RelationshipClass::Equality,
        })
    ));
}

#[test]
fn new_budget_stop_propagates_as_a_typed_obstruction_refusal() {
    let facts = vec![linear(&[("x", rat(1)), ("z", rat(1))], 0)];
    let target = linear(&[("y", rat(1))], 0);
    let semantics = MachineSemantics::new(vec![linear(&[("y", rat(1))], 0)]);
    let candidates = vec![RelationshipCandidate::Unit {
        atom: Some("y".to_string()),
    }];
    let tight = Budgets {
        max_atoms: 1,
        ..Budgets::unlimited()
    };
    match discover_relationships_with_budgets(&facts, &target, &candidates, &semantics, &tight) {
        Err(ObstructionRefusal::Budget(err)) => {
            assert_eq!(
                err.kind,
                tekmerion::tools::arith_derive::BudgetKind::MaxAtoms
            );
            assert_eq!(err.limit, 1);
            assert_eq!(err.observed, 3);
        }
        other => panic!("expected MaxAtoms budget refusal, got {other:?}"),
    }
}

fn montmul_derived_demo_fixture() -> (
    Vec<LinearForm>,
    LinearForm,
    MachineSemantics,
    Vec<RelationshipCandidate>,
) {
    let base = Fraction::from_exact_int(ExactInt::from_u128(1u128 << 64));
    let product_split = linear(
        &[("qprod", rat(1)), ("qh", base.neg()), ("qlo", rat(-1))],
        0,
    );
    let facts = vec![product_split.clone()];
    let target = linear(
        &[("qprod", rat(1)), ("qh", base.neg()), ("cur", rat(-1))],
        0,
    );
    let qlo_pin = linear(&[("qlo", rat(1)), ("cur", rat(-1))], 0);
    let semantics = MachineSemantics::new(vec![product_split, qlo_pin]);
    let candidates = vec![
        RelationshipCandidate::Equality {
            left: "qlo".to_string(),
            right: "cur".to_string(),
        },
        RelationshipCandidate::Bounds {
            atom: "qlo".to_string(),
            lower: Fraction::zero(),
            upper: Fraction::from_exact_int(ExactInt::from_u128((1u128 << 64) - 1)),
        },
        RelationshipCandidate::ProductDecomposition {
            x: "qh".to_string(),
            y: "cur".to_string(),
            low: "qlo".to_string(),
            base,
            high: "qprod".to_string(),
        },
        RelationshipCandidate::InductiveRecurrence {
            state: "s".to_string(),
            next_state: "s_next".to_string(),
            driver: "d".to_string(),
            step: RecurrenceStep::opaque("F(s, d) is not affine"),
        },
        RelationshipCandidate::Congruence {
            x: "qlo".to_string(),
            y: "cur".to_string(),
            modulus: rat(2),
            quotient_atom: None,
        },
    ];
    (facts, target, semantics, candidates)
}

fn render_verification(verification: &VerificationEvidence) -> String {
    match verification {
        VerificationEvidence::ExactLinearSpan {
            semantics_facts,
            rank_facts,
            rank_with_relation,
            lambda,
            denominator,
            mu,
        } => format!(
            "ExactLinearSpan(semantics_facts={semantics_facts},rank={rank_facts}/{rank_with_relation},lambda=[{}],D={denominator},mu=[{}])",
            lambda
                .iter()
                .map(render_fraction)
                .collect::<Vec<_>>()
                .join(","),
            mu.iter()
                .map(|value| value.to_string())
                .collect::<Vec<_>>()
                .join(",")
        ),
        VerificationEvidence::SuppliedExactWitness { detail } => {
            format!("SuppliedExactWitness({detail})")
        }
        VerificationEvidence::CertifiedMaskMeaning(certificate) => format!(
            "CertifiedMaskMeaning({}; rows={})",
            certificate.meaning.render(),
            certificate.and_rows.len()
        ),
        VerificationEvidence::CertifiedSignedProduct(certificate) => format!(
            "CertifiedSignedProduct({}; relations={})",
            certificate.form.render(),
            certificate.relations.len()
        ),
        VerificationEvidence::CertifiedCarryBound(certificate) => format!(
            "CertifiedCarryBound(atom={},upper={},residue={},witness={}@{},semantics_facts={},rank={}/{},lambda=[{}],D={},mu=[{}])",
            certificate.atom,
            render_fraction(&certificate.upper),
            certificate.residue_atom,
            certificate.witness.source,
            render_fraction(&certificate.witness.lower),
            certificate.semantics_facts,
            certificate.rank_facts,
            certificate.rank_with_relation,
            certificate
                .lambda
                .iter()
                .map(render_fraction)
                .collect::<Vec<_>>()
                .join(","),
            certificate.denominator,
            certificate
                .mu
                .iter()
                .map(|value| value.to_string())
                .collect::<Vec<_>>()
                .join(",")
        ),
    }
}

fn render_demo(
    facts: &[LinearForm],
    target: &LinearForm,
    semantics: &MachineSemantics,
    discovered: &DiscoveredRelationships,
) -> String {
    let mut out = String::new();
    out.push_str("fixture=montmul-derived-product-split\n");
    out.push_str(&format!(
        "facts=[{}]\n",
        facts.iter().map(render_form).collect::<Vec<_>>().join(", ")
    ));
    out.push_str(&format!("target={}\n", render_form(target)));
    out.push_str(&format!(
        "semantics=[{}]\n",
        semantics
            .facts
            .iter()
            .map(render_form)
            .collect::<Vec<_>>()
            .join(", ")
    ));
    out.push_str(&format!(
        "obstruction class={:?} rule={} witness={}\n",
        discovered.obstruction.class,
        discovered.obstruction.rule,
        discovered.obstruction.witness.render()
    ));
    out.push_str(&format!(
        "closed={} minimal={} relationships={}\n",
        discovered.is_closed(),
        discovered.is_minimal,
        discovered.relationships.len()
    ));
    for relationship in &discovered.relationships {
        out.push_str(&format!(
            "adopted class={} candidate={} relation={} dot={} verification={}\n",
            relationship.class,
            relationship.candidate.render(),
            render_form(&relationship.relation),
            render_fraction(&relationship.obstruction_dot),
            render_verification(&relationship.verification)
        ));
    }
    for step in &discovered.trace {
        let selected = step
            .selected
            .as_ref()
            .map(|relationship| relationship.class.to_string())
            .unwrap_or_else(|| "none".to_string());
        out.push_str(&format!(
            "trace step={} witness={} selected={} facts_after={} retained={}\n",
            step.step,
            step.witness.render(),
            selected,
            step.facts_after,
            step.retained_after_minimisation
        ));
        for evaluation in &step.evaluations {
            let outcome = match &evaluation.outcome {
                CandidateOutcome::Adopted { .. } => "adopted".to_string(),
                CandidateOutcome::NotSelected { .. } => "not_selected".to_string(),
                CandidateOutcome::Refused(refusal) => format!("refused({refusal})"),
            };
            out.push_str(&format!(
                "  eval candidate={} class={} render={} dot={} outcome={}\n",
                evaluation.candidate_index,
                evaluation.class,
                evaluation.candidate.render(),
                evaluation
                    .obstruction_dot
                    .as_ref()
                    .map(render_fraction)
                    .unwrap_or_else(|| "none".to_string()),
                outcome
            ));
        }
    }
    for disposition in &discovered.candidate_dispositions {
        let status = match &disposition.status {
            CandidateStatus::Adopted { relationship_index } => {
                format!("adopted({relationship_index})")
            }
            CandidateStatus::AdoptedRemovedByMinimisation { step } => {
                format!("adopted_removed_by_minimisation({step})")
            }
            CandidateStatus::NotSelected { obstruction_dot } => {
                format!("not_selected(dot={})", render_fraction(obstruction_dot))
            }
            CandidateStatus::Refused(refusal) => format!("refused({refusal})"),
        };
        out.push_str(&format!(
            "disposition candidate={} class={} status={}\n",
            disposition.candidate_index, disposition.class, status
        ));
    }
    out
}

#[test]
fn montmul_derived_development_corpus_demo_closes_and_records_typed_refusals() {
    let (facts, target, semantics, candidates) = montmul_derived_demo_fixture();
    let discovered = discover_relationships(&facts, &target, &candidates, &semantics)
        .expect("no budget stop")
        .expect("target is out of span");

    assert_closed_minimal(&facts, &target, &discovered);
    assert_eq!(discovered.relationships.len(), 1);
    let relationship = &discovered.relationships[0];
    assert_eq!(relationship.class, RelationshipClass::Equality);
    assert_eq!(relationship.candidate.render(), "qlo = cur");
    assert!(!relationship.obstruction_dot.is_zero());
    assert_exact_linear_verification(
        &relationship.verification,
        &semantics,
        &relationship.relation,
    );

    let expected = [
        CandidateStatus::Adopted {
            relationship_index: 0,
        },
        CandidateStatus::Refused(RelationshipRefusal::NeedsNonnegativityWitness {
            atom: "qlo".to_string(),
            lower: Box::new(Fraction::zero()),
            upper: Box::new(Fraction::from_exact_int(ExactInt::from_u128(
                (1u128 << 64) - 1,
            ))),
        }),
        CandidateStatus::Refused(RelationshipRefusal::NonlinearTerm {
            class: RelationshipClass::ProductDecomposition,
            term: "qh * cur".to_string(),
        }),
        CandidateStatus::Refused(RelationshipRefusal::UncertifiedRecurrence {
            state: "s".to_string(),
            next_state: "s_next".to_string(),
            detail: "F(s, d) is not affine".to_string(),
        }),
        CandidateStatus::Refused(RelationshipRefusal::NeedsQuotientWitness {
            x: "qlo".to_string(),
            y: "cur".to_string(),
            modulus: Box::new(rat(2)),
        }),
    ];
    assert_eq!(discovered.candidate_dispositions.len(), expected.len());
    for (disposition, status) in discovered
        .candidate_dispositions
        .iter()
        .zip(expected.iter())
    {
        assert_eq!(&disposition.status, status);
    }

    let canonical = render_demo(&facts, &target, &semantics, &discovered);
    let digest = sha256::hex(canonical.as_bytes());
    println!("{canonical}");
    println!("demo canonical sha256={digest}");
    assert_eq!(
        digest,
        "8482f5c5f07935aa95e778f54655fb1c7ab46a78289b1cf28c63c5eba256e99f"
    );

    let again = discover_relationships(&facts, &target, &candidates, &semantics)
        .expect("no budget stop")
        .expect("target is out of span");
    assert_eq!(discovered, again);
    assert_eq!(
        sha256::hex(render_demo(&facts, &target, &semantics, &again).as_bytes()),
        digest
    );
}

#[test]
fn existing_required_relationships_unit_behaviour_is_unchanged() {
    let facts = vec![linear(&[("x", rat(1)), ("z", rat(1))], 0)];
    let target = linear(&[("y", rat(1))], 0);
    let required = required_relationships(&facts, &target)
        .expect("no budget stop")
        .expect("y is not in the span of x + z");
    assert_eq!(required.relationships.len(), 1);
    assert_eq!(required.relationships[0].render(), "y = 0");
    assert!(required.is_minimal);
    assert_eq!(required.trace.len(), 1);
    assert_eq!(required.trace[0].chosen_atom.as_deref(), Some("y"));
    assert_eq!(
        required.obstruction.rule,
        "structural:atom-absent-from-facts:y"
    );

    // The new API with the same unit candidate closes the same obstruction
    // without changing the historical API's answer.
    let semantics = MachineSemantics::new(vec![linear(&[("y", rat(1))], 0)]);
    let candidates = vec![RelationshipCandidate::Unit {
        atom: Some("y".to_string()),
    }];
    let discovered = discover_relationships(&facts, &target, &candidates, &semantics)
        .expect("no budget stop")
        .expect("y is not in the span of x + z");
    assert_closed_minimal(&facts, &target, &discovered);
    assert_eq!(discovered.relationships.len(), 1);
    assert_forms_equal(
        &discovered.relationships[0].relation,
        &required.relationships[0].relation,
    );
}

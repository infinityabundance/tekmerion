//! T11.139.19 — counterexample-directed conjecture refinement.
//!
//! Positive refinements cover the three weakening axes (word-width congruence,
//! carry-difference with a bounded carry atom, conditional/guarded).  Negative
//! controls cover an unweakenable relation, unsupported conjecture shape, an
//! out-of-domain or non-refuting counterexample, simulation pointwise
//! satisfaction that must never certify, conjecture-not-refused and refusal
//! mismatch, determinism/repeatability, the bounded candidate budget, and the
//! discovery/decision adapter wiring.

use std::collections::BTreeMap;

use tekmerion::tools::arith_derive::{
    discover_relationships, refine_failed_candidate, refine_refused_decision, Budgets,
    CandidateDecisionRecord, CandidateOutcome, CandidateStatus, CounterexampleWitness, ExactInt,
    Fraction, LinearForm, MachineSemantics, RefinementAttemptOutcome, RefinementAxis,
    RefinementBudget, RefinementCandidate, RefinementRefusal, RefinementTrigger,
    RelationshipCandidate, RelationshipClass, RelationshipRefusal, SuppliedNonnegativityWitness,
    VerificationEvidence, VerificationOutcome,
};

fn rat(value: i64) -> Fraction {
    Fraction::from_i64(value)
}

fn linear(terms: &[(&str, Fraction)], constant: Fraction) -> LinearForm {
    let mut form = LinearForm::zero();
    for (atom, coefficient) in terms {
        form.atom(atom, coefficient.clone());
    }
    if !constant.is_zero() {
        form = form.with_constant(constant);
    }
    form
}

fn small(terms: &[(&str, i64)], constant: i64) -> LinearForm {
    let converted: Vec<(&str, Fraction)> = terms
        .iter()
        .map(|(atom, coefficient)| (*atom, rat(*coefficient)))
        .collect();
    linear(&converted, rat(constant))
}

fn two_pow(bits: u32) -> ExactInt {
    ExactInt::one().shl(bits as u64)
}

fn exact(value: u128) -> ExactInt {
    ExactInt::from_u128(value)
}

fn witness(source: &str, max_abs_bits: u32, pairs: &[(&str, ExactInt)]) -> CounterexampleWitness {
    let mut values: BTreeMap<String, ExactInt> = BTreeMap::new();
    for (atom, value) in pairs {
        values.insert((*atom).to_string(), value.clone());
    }
    CounterexampleWitness::new(source, max_abs_bits, values)
}

fn failed_refusal(
    semantics: &MachineSemantics,
    candidate: &RelationshipCandidate,
) -> RelationshipRefusal {
    match semantics
        .verify_candidate(candidate, &Budgets::default())
        .expect("verification does not budget-stop")
    {
        VerificationOutcome::Refused(refusal) => refusal,
        other => panic!("expected the conjecture to be refused, got {other:?}"),
    }
}

fn equality_x_y() -> RelationshipCandidate {
    RelationshipCandidate::Equality {
        left: "x".to_string(),
        right: "y".to_string(),
    }
}

fn congruence_semantics() -> (MachineSemantics, CounterexampleWitness) {
    let modulus = Fraction::from_exact_int(two_pow(64));
    let semantics = MachineSemantics::new(vec![
        linear(
            &[("x", rat(1)), ("y", rat(-1)), ("q", modulus.neg())],
            rat(0),
        ),
        small(&[("q", 1)], -1),
    ]);
    let big = two_pow(64).add(&exact(3));
    let counterexample = witness(
        "synthetic-congruence-sim",
        128,
        &[("x", big), ("y", exact(3)), ("q", exact(1))],
    );
    (semantics, counterexample)
}

#[test]
fn word_congruence_refinement_is_certified_mod_2_64() {
    let (semantics, counterexample) = congruence_semantics();
    let failed = equality_x_y();
    let refusal = failed_refusal(&semantics, &failed);
    let record = semantics
        .refine_failed_candidate(
            &failed,
            &refusal,
            &counterexample,
            &Budgets::default(),
            &RefinementBudget::default(),
        )
        .expect("the mod 2^64 congruence is entailed and certified");

    let accepted = &record.accepted;
    assert_eq!(accepted.axis, RefinementAxis::WordCongruence);
    assert_eq!(
        accepted.candidate,
        RefinementCandidate::WordCongruence {
            x: "x".to_string(),
            y: "y".to_string(),
            word_bits: 64,
            quotient_atom: "q".to_string(),
        }
    );
    assert_eq!(accepted.candidate.render(), "x = y (mod 2^64) [quotient q]");
    assert_eq!(
        accepted.relation,
        linear(
            &[
                ("x", rat(1)),
                ("y", rat(-1)),
                ("q", Fraction::from_exact_int(two_pow(64)).neg()),
            ],
            rat(0),
        )
    );
    match &accepted.verification {
        VerificationEvidence::ExactLinearSpan {
            semantics_facts, ..
        } => assert_eq!(*semantics_facts, 2),
        other => panic!("expected an exact linear span certificate, got {other:?}"),
    }
    assert!(accepted.carry_bound.is_none());
    assert!(accepted.guard.is_none());
    assert_eq!(accepted.candidate_index, 0);
    assert_eq!(record.attempts.len(), 1);
    assert!(matches!(
        record.attempts[0].outcome,
        RefinementAttemptOutcome::Certified { .. }
    ));
    assert_eq!(record.counterexample.source, "synthetic-congruence-sim");
    assert_eq!(record.trigger, RefinementTrigger::Direct { refusal });
    assert_eq!(record.failed_candidate, failed);
    // The accepted candidate is independently certified by the exact verifier.
    assert!(matches!(
        semantics
            .verify_candidate(
                &RelationshipCandidate::Congruence {
                    x: "x".to_string(),
                    y: "y".to_string(),
                    modulus: Fraction::from_exact_int(two_pow(64)),
                    quotient_atom: Some("q".to_string()),
                },
                &Budgets::default()
            )
            .expect("no budget stop"),
        VerificationOutcome::Certified { .. }
    ));
}

#[test]
fn word_width_congruence_uses_the_ordered_word_bits() {
    let modulus = Fraction::from_exact_int(two_pow(32));
    let semantics = MachineSemantics::new(vec![
        linear(
            &[("x", rat(1)), ("y", rat(-1)), ("q", modulus.neg())],
            rat(0),
        ),
        small(&[("q", 1)], -1),
    ]);
    let counterexample = witness(
        "synthetic-word32-sim",
        128,
        &[
            ("x", two_pow(32).add(&exact(3))),
            ("y", exact(3)),
            ("q", exact(1)),
        ],
    );
    let failed = equality_x_y();
    let refusal = failed_refusal(&semantics, &failed);
    let record = refine_failed_candidate(
        &failed,
        &refusal,
        &counterexample,
        &semantics,
        &Budgets::default(),
        &RefinementBudget::default(),
    )
    .expect("the 32-bit congruence is certified after the 64-bit attempts refuse");
    assert_eq!(record.accepted.axis, RefinementAxis::WordCongruence);
    assert_eq!(
        record.accepted.candidate,
        RefinementCandidate::WordCongruence {
            x: "x".to_string(),
            y: "y".to_string(),
            word_bits: 32,
            quotient_atom: "q".to_string(),
        }
    );
    // The 64-bit width was tried first for both orientations and refused.
    assert_eq!(record.attempts.len(), 3);
    assert_eq!(record.accepted.candidate_index, 2);
    assert!(matches!(
        record.attempts[0].candidate,
        RefinementCandidate::WordCongruence { word_bits: 64, .. }
    ));
    assert!(matches!(
        record.attempts[1].candidate,
        RefinementCandidate::WordCongruence { word_bits: 64, .. }
    ));
    assert!(matches!(
        record.attempts[2].outcome,
        RefinementAttemptOutcome::Certified { .. }
    ));
}

#[test]
fn carry_difference_refinement_is_certified_with_bounded_carry() {
    let modulus = Fraction::from_exact_int(two_pow(64));
    let semantics = MachineSemantics::new(vec![
        linear(
            &[("x", rat(1)), ("y", rat(-1)), ("c", modulus.neg())],
            rat(0),
        ),
        small(&[("c", 1), ("r", 1)], -1),
    ])
    .with_nonnegativity(SuppliedNonnegativityWitness::new(
        "r",
        "synthetic complement witness for the bounded carry",
    ));
    let counterexample = witness(
        "synthetic-carry-sim",
        128,
        &[
            ("x", two_pow(64).add(&exact(5))),
            ("y", exact(5)),
            ("c", exact(1)),
            ("r", exact(0)),
        ],
    );
    let failed = equality_x_y();
    let refusal = failed_refusal(&semantics, &failed);
    assert!(matches!(refusal, RelationshipRefusal::NotEntailed { .. }));
    let record = semantics
        .refine_failed_candidate(
            &failed,
            &refusal,
            &counterexample,
            &Budgets::default(),
            &RefinementBudget::default(),
        )
        .expect("the bounded carry difference is certified");

    let accepted = &record.accepted;
    assert_eq!(accepted.axis, RefinementAxis::CarryDifference);
    assert_eq!(
        accepted.candidate,
        RefinementCandidate::CarryDifference {
            x: "x".to_string(),
            y: "y".to_string(),
            word_bits: 64,
            carry_atom: "c".to_string(),
            upper: rat(1),
            residue_atom: "r".to_string(),
        }
    );
    assert_eq!(
        accepted.candidate.render(),
        "x - y = 2^64 * c, 0 <= c <= 1 [residue r >= 0]"
    );
    assert_eq!(
        accepted.relation,
        linear(
            &[("x", rat(1)), ("y", rat(-1)), ("c", modulus.neg())],
            rat(0),
        )
    );
    match &accepted.verification {
        VerificationEvidence::ExactLinearSpan {
            semantics_facts, ..
        } => assert_eq!(*semantics_facts, 2),
        other => panic!("expected an exact linear span certificate, got {other:?}"),
    }
    let carry_bound = accepted
        .carry_bound
        .as_ref()
        .expect("the bounded carry certificate is preserved");
    assert_eq!(carry_bound.atom, "c");
    assert_eq!(carry_bound.upper, rat(1));
    assert_eq!(carry_bound.residue_atom, "r");
    assert_eq!(carry_bound.witness.atom, "r");
    assert!(accepted.guard.is_none());
    // Bounded carry atoms are handled on the carry axis, not as plain word
    // quotients: the word-congruence attempts before it refused.
    assert!(record
        .attempts
        .iter()
        .take(accepted.candidate_index)
        .all(|attempt| attempt.candidate.axis() == RefinementAxis::WordCongruence));
    assert!(matches!(
        record.attempts.last().expect("an accepted attempt").outcome,
        RefinementAttemptOutcome::Certified {
            carry_bound: Some(_),
            ..
        }
    ));
}

#[test]
fn conditional_refinement_is_certified_under_a_semantics_guard() {
    let semantics = MachineSemantics::new(vec![
        small(&[("x", 1), ("y", -1), ("g", -1)], 0),
        small(&[("g", 1), ("r", 1)], -1),
    ])
    .with_nonnegativity(SuppliedNonnegativityWitness::new(
        "r",
        "synthetic bounded-guard complement witness",
    ));
    let counterexample = witness(
        "synthetic-conditional-sim",
        8,
        &[
            ("x", exact(5)),
            ("y", exact(4)),
            ("g", exact(1)),
            ("r", exact(0)),
        ],
    );
    let failed = equality_x_y();
    let refusal = failed_refusal(&semantics, &failed);
    assert!(matches!(refusal, RelationshipRefusal::NotEntailed { .. }));
    // The conclusion is not certified by the base semantics alone.
    assert!(matches!(
        semantics
            .verify_candidate(&failed, &Budgets::default())
            .expect("no budget stop"),
        VerificationOutcome::Refused(_)
    ));
    let record = refine_failed_candidate(
        &failed,
        &refusal,
        &counterexample,
        &semantics,
        &Budgets::default(),
        &RefinementBudget::default(),
    )
    .expect("the guarded equality is certified against facts plus the guard");

    let accepted = &record.accepted;
    assert_eq!(accepted.axis, RefinementAxis::Conditional);
    assert_eq!(
        accepted.candidate,
        RefinementCandidate::Guarded {
            x: "x".to_string(),
            y: "y".to_string(),
            guard_atom: "g".to_string(),
            guard_value: rat(0),
            guard_source: "generated carry bound lower for `g` (residue `r`)".to_string(),
        }
    );
    assert_eq!(accepted.candidate.render(), "(g = 0) => x = y");
    assert_eq!(accepted.relation, small(&[("x", 1), ("y", -1)], 0));
    match &accepted.verification {
        VerificationEvidence::ExactLinearSpan {
            semantics_facts, ..
        } => assert_eq!(*semantics_facts, 3),
        other => panic!("expected an exact linear span certificate, got {other:?}"),
    }
    let guard = accepted.guard.as_ref().expect("guard provenance recorded");
    assert_eq!(guard.atom, "g");
    assert_eq!(guard.value, rat(0));
    assert_eq!(guard.relation, small(&[("g", 1)], 0));
    assert_eq!(guard.guarded_semantics_facts, 3);
    assert!(guard.source.contains("generated carry bound lower"));
    assert!(accepted.carry_bound.is_none());
    // The guard excluded the counterexample (which had g = 1), so the guard
    // selection used the witness only to filter, never to certify.
    assert_eq!(
        record
            .attempts
            .iter()
            .filter(|attempt| attempt.candidate.axis() == RefinementAxis::Conditional)
            .count(),
        1
    );
    assert!(matches!(
        record.attempts.last().expect("an accepted attempt").outcome,
        RefinementAttemptOutcome::Certified { guard: Some(_), .. }
    ));
}

#[test]
fn unweakenable_relation_is_refused_with_remaining_refusal() {
    // `z` has no registered quotient, carry bound or guard endpoint, so no
    // weakened relation is entailed by the supplied semantics.
    let semantics = MachineSemantics::new(vec![small(&[("x", 1), ("y", -1), ("z", -1)], 0)]);
    let counterexample = witness(
        "synthetic-unweakenable-sim",
        8,
        &[("x", exact(1)), ("y", exact(0)), ("z", exact(1))],
    );
    let failed = equality_x_y();
    let refusal = failed_refusal(&semantics, &failed);
    match refine_failed_candidate(
        &failed,
        &refusal,
        &counterexample,
        &semantics,
        &Budgets::default(),
        &RefinementBudget::default(),
    ) {
        Err(RefinementRefusal::NoWeakerRelationCertified {
            attempts,
            remaining,
            budget_exhausted,
        }) => {
            assert!(!budget_exhausted);
            assert!(!attempts.is_empty());
            assert!(attempts
                .iter()
                .all(|attempt| matches!(attempt.outcome, RefinementAttemptOutcome::Refused(_))));
            assert!(matches!(
                *remaining,
                RelationshipRefusal::NotEntailed { .. }
                    | RelationshipRefusal::FalseUnderFacts { .. }
            ));
        }
        other => panic!("expected a fail-closed exhaustion, got {other:?}"),
    }
}

#[test]
fn unsupported_conjecture_shape_is_refused() {
    let semantics = MachineSemantics::new(vec![]);
    let failed = RelationshipCandidate::Bounds {
        atom: "x".to_string(),
        lower: rat(0),
        upper: rat(1),
    };
    let refusal = failed_refusal(&semantics, &failed);
    let counterexample = witness("synthetic-bounds-sim", 8, &[("x", exact(1))]);
    match refine_failed_candidate(
        &failed,
        &refusal,
        &counterexample,
        &semantics,
        &Budgets::default(),
        &RefinementBudget::default(),
    ) {
        Err(RefinementRefusal::UnsupportedConjecture { class, .. }) => {
            assert_eq!(class, RelationshipClass::Bounds);
        }
        other => panic!("expected an unsupported-conjecture refusal, got {other:?}"),
    }
}

#[test]
fn counterexample_outside_the_domain_certifies_nothing() {
    let (semantics, _) = congruence_semantics();
    let failed = equality_x_y();
    let refusal = failed_refusal(&semantics, &failed);

    // Value exceeds the declared witness bound (65 bits > 64 bits).
    let oversized = witness(
        "synthetic-out-of-domain-sim",
        64,
        &[
            ("x", two_pow(64).add(&exact(3))),
            ("y", exact(3)),
            ("q", exact(1)),
        ],
    );
    match semantics.refine_failed_candidate(
        &failed,
        &refusal,
        &oversized,
        &Budgets::default(),
        &RefinementBudget::default(),
    ) {
        Err(RefinementRefusal::CounterexampleOutOfDomain { .. }) => {}
        other => panic!("expected an out-of-domain refusal, got {other:?}"),
    }

    // Missing required atom.
    let missing = witness(
        "synthetic-missing-atom-sim",
        128,
        &[("x", two_pow(64).add(&exact(3))), ("y", exact(3))],
    );
    match semantics.refine_failed_candidate(
        &failed,
        &refusal,
        &missing,
        &Budgets::default(),
        &RefinementBudget::default(),
    ) {
        Err(RefinementRefusal::CounterexampleOutOfDomain { .. }) => {}
        other => panic!("expected a missing-atom domain refusal, got {other:?}"),
    }

    // Declared bound above the refinement budget ceiling.
    let over_budget_bound = witness(
        "synthetic-over-budget-sim",
        256,
        &[
            ("x", two_pow(64).add(&exact(3))),
            ("y", exact(3)),
            ("q", exact(1)),
        ],
    );
    match semantics.refine_failed_candidate(
        &failed,
        &refusal,
        &over_budget_bound,
        &Budgets::default(),
        &RefinementBudget::default(),
    ) {
        Err(RefinementRefusal::CounterexampleOutOfDomain { .. }) => {}
        other => panic!("expected a declared-bound domain refusal, got {other:?}"),
    }

    // Satisfies the witness syntax/bounds but violates a supplied exact fact.
    let violates = witness(
        "synthetic-semantics-violation-sim",
        128,
        &[
            ("x", two_pow(64).add(&exact(3))),
            ("y", exact(4)),
            ("q", exact(1)),
        ],
    );
    match semantics.refine_failed_candidate(
        &failed,
        &refusal,
        &violates,
        &Budgets::default(),
        &RefinementBudget::default(),
    ) {
        Err(RefinementRefusal::CounterexampleViolatesSemantics { .. }) => {}
        other => panic!("expected a semantics violation, got {other:?}"),
    }

    // A witness that satisfies the semantics but does not refute the
    // conjecture is not a counterexample.
    let unconstrained = MachineSemantics::new(vec![small(&[("x", 1), ("y", -1), ("z", -1)], 0)]);
    let failed_unconstrained = RelationshipCandidate::Equality {
        left: "x".to_string(),
        right: "y".to_string(),
    };
    let refusal_unconstrained = failed_refusal(&unconstrained, &failed_unconstrained);
    let not_refuting = witness(
        "synthetic-not-refuting-sim",
        8,
        &[("x", exact(5)), ("y", exact(5)), ("z", exact(0))],
    );
    match unconstrained.refine_failed_candidate(
        &failed_unconstrained,
        &refusal_unconstrained,
        &not_refuting,
        &Budgets::default(),
        &RefinementBudget::default(),
    ) {
        Err(RefinementRefusal::CounterexampleDoesNotRefute { .. }) => {}
        other => panic!("expected a non-refuting witness refusal, got {other:?}"),
    }
}

#[test]
fn simulation_pointwise_satisfaction_never_certifies() {
    // The witness satisfies the weakened relation pointwise, but the supplied
    // semantics only fixes `q = 1`; nothing entails the congruence relation.
    let semantics = MachineSemantics::new(vec![small(&[("q", 1)], -1)]);
    let failed = equality_x_y();
    let refusal = failed_refusal(&semantics, &failed);
    let big = two_pow(64).add(&exact(4));
    let counterexample = witness(
        "synthetic-pointwise-sim",
        128,
        &[("x", big.clone()), ("y", exact(4)), ("q", exact(1))],
    );
    // The witness is indeed a concrete model of `x - y - 2^64*q = 0`.
    assert!(big.sub(&exact(4)).sub(&two_pow(64)).is_zero());
    match semantics.refine_failed_candidate(
        &failed,
        &refusal,
        &counterexample,
        &Budgets::default(),
        &RefinementBudget::default(),
    ) {
        Err(RefinementRefusal::NoWeakerRelationCertified {
            attempts,
            remaining,
            ..
        }) => {
            assert!(!attempts.is_empty());
            assert!(attempts
                .iter()
                .all(|attempt| matches!(attempt.outcome, RefinementAttemptOutcome::Refused(_))));
            assert!(matches!(
                *remaining,
                RelationshipRefusal::NotEntailed { .. }
            ));
        }
        other => panic!("simulation pointwise satisfaction must not certify: {other:?}"),
    }
}

#[test]
fn conjecture_not_refused_and_refusal_mismatch_fail_closed() {
    let counterexample = witness(
        "synthetic-not-refused-sim",
        8,
        &[("x", exact(1)), ("y", exact(0))],
    );
    // Conjecture already certified by the semantics.
    let certified_semantics = MachineSemantics::new(vec![small(&[("x", 1), ("y", -1)], 0)]);
    let failed = equality_x_y();
    let dummy = RelationshipRefusal::NotEntailed {
        class: RelationshipClass::Equality,
        relation: failed.render(),
        detail: "not the actual verifier outcome".to_string(),
    };
    match refine_failed_candidate(
        &failed,
        &dummy,
        &counterexample,
        &certified_semantics,
        &Budgets::default(),
        &RefinementBudget::default(),
    ) {
        Err(RefinementRefusal::ConjectureNotRefused { .. }) => {}
        other => panic!("expected a conjecture-not-refused refusal, got {other:?}"),
    }

    // Refused conjecture, but the caller-supplied refusal does not match the
    // exact verifier's current refusal.
    let semantics = MachineSemantics::new(vec![small(&[("x", 1), ("y", -1), ("z", -1)], 0)]);
    let actual = failed_refusal(&semantics, &failed);
    let wrong = RelationshipRefusal::FalseUnderFacts {
        class: RelationshipClass::Equality,
        relation: failed.render(),
        detail: "stale refusal".to_string(),
    };
    assert_ne!(wrong, actual);
    let matching_witness = witness(
        "synthetic-mismatch-sim",
        8,
        &[("x", exact(1)), ("y", exact(0)), ("z", exact(1))],
    );
    match refine_failed_candidate(
        &failed,
        &wrong,
        &matching_witness,
        &semantics,
        &Budgets::default(),
        &RefinementBudget::default(),
    ) {
        Err(RefinementRefusal::ConjectureRefusalMismatch {
            supplied,
            actual: got,
        }) => {
            assert_eq!(supplied, wrong);
            assert_eq!(got, actual);
        }
        other => panic!("expected a refusal mismatch, got {other:?}"),
    }
}

#[test]
fn refinement_is_deterministic_and_repeatable() {
    let semantics = MachineSemantics::new(vec![
        small(&[("x", 1), ("y", -1), ("g", -1)], 0),
        small(&[("g", 1), ("r", 1)], -1),
    ])
    .with_nonnegativity(SuppliedNonnegativityWitness::new(
        "r",
        "synthetic bounded-guard complement witness",
    ));
    let counterexample = witness(
        "synthetic-determinism-sim",
        8,
        &[
            ("x", exact(5)),
            ("y", exact(4)),
            ("g", exact(1)),
            ("r", exact(0)),
        ],
    );
    let failed = equality_x_y();
    let refusal = failed_refusal(&semantics, &failed);
    let first = semantics
        .refine_failed_candidate(
            &failed,
            &refusal,
            &counterexample,
            &Budgets::default(),
            &RefinementBudget::default(),
        )
        .expect("first refinement succeeds");
    let second = semantics
        .refine_failed_candidate(
            &failed,
            &refusal,
            &counterexample,
            &Budgets::default(),
            &RefinementBudget::default(),
        )
        .expect("second refinement succeeds");
    assert_eq!(first, second);
    let first_renders: Vec<String> = first
        .attempts
        .iter()
        .map(|attempt| attempt.candidate.render())
        .collect();
    let second_renders: Vec<String> = second
        .attempts
        .iter()
        .map(|attempt| attempt.candidate.render())
        .collect();
    assert_eq!(first_renders, second_renders);
    // A different valid counterexample for the same semantics yields the same
    // accepted relation and guard (the witness is guidance, not a premise).
    let other_witness = witness(
        "synthetic-determinism-sim-2",
        8,
        &[
            ("x", exact(9)),
            ("y", exact(8)),
            ("g", exact(1)),
            ("r", exact(0)),
        ],
    );
    let third = semantics
        .refine_failed_candidate(
            &failed,
            &refusal,
            &other_witness,
            &Budgets::default(),
            &RefinementBudget::default(),
        )
        .expect("third refinement succeeds");
    assert_eq!(third.accepted.candidate, first.accepted.candidate);
    assert_eq!(third.accepted.relation, first.accepted.relation);
    assert_eq!(third.accepted.guard, first.accepted.guard);
}

#[test]
fn candidate_budget_is_bounded_and_fail_closed() {
    let modulus = Fraction::from_exact_int(two_pow(32));
    let semantics = MachineSemantics::new(vec![
        linear(
            &[("x", rat(1)), ("y", rat(-1)), ("q", modulus.neg())],
            rat(0),
        ),
        small(&[("q", 1)], -1),
    ]);
    let counterexample = witness(
        "synthetic-budget-sim",
        128,
        &[
            ("x", two_pow(32).add(&exact(3))),
            ("y", exact(3)),
            ("q", exact(1)),
        ],
    );
    let failed = equality_x_y();
    let refusal = failed_refusal(&semantics, &failed);
    let tight = RefinementBudget::default().with_max_candidates(1);
    match semantics.refine_failed_candidate(
        &failed,
        &refusal,
        &counterexample,
        &Budgets::default(),
        &tight,
    ) {
        Err(RefinementRefusal::NoWeakerRelationCertified {
            attempts,
            remaining,
            budget_exhausted,
        }) => {
            assert_eq!(attempts.len(), 1);
            assert!(budget_exhausted);
            assert!(matches!(
                *remaining,
                RelationshipRefusal::NotEntailed { .. }
                    | RelationshipRefusal::FalseUnderFacts { .. }
            ));
        }
        other => panic!("expected the tight budget to fail closed, got {other:?}"),
    }
    // An invalid budget is refused before any work.
    let invalid = RefinementBudget {
        word_bits: vec![0],
        ..RefinementBudget::default()
    };
    match refine_failed_candidate(
        &failed,
        &refusal,
        &counterexample,
        &semantics,
        &Budgets::default(),
        &invalid,
    ) {
        Err(RefinementRefusal::InvalidBudget { .. }) => {}
        other => panic!("expected an invalid-budget refusal, got {other:?}"),
    }
}

#[test]
fn discovery_and_decision_adapters_refine_refused_candidates() {
    let (semantics, counterexample) = congruence_semantics();
    let facts = semantics.facts.clone();
    let target = small(&[("x", 1), ("y", -1)], 0);
    let failed = equality_x_y();
    let discovered =
        discover_relationships(&facts, &target, std::slice::from_ref(&failed), &semantics)
            .expect("discovery does not budget-stop")
            .expect("the target is obstructed");
    assert!(matches!(
        discovered.candidate_dispositions[0].status,
        CandidateStatus::Refused(_)
    ));
    let record = discovered
        .refine_refused_candidate(
            0,
            &counterexample,
            &semantics,
            &Budgets::default(),
            &RefinementBudget::default(),
        )
        .expect("the refused discovery candidate is refined");
    assert_eq!(record.accepted.axis, RefinementAxis::WordCongruence);
    assert!(matches!(
        record.trigger,
        RefinementTrigger::CandidateDisposition {
            candidate_index: 0,
            ..
        }
    ));

    // The same adapter is exposed on a discovery-step decision record.
    let decision: &CandidateDecisionRecord = &discovered.trace[0].evaluations[0];
    assert!(matches!(decision.outcome, CandidateOutcome::Refused(_)));
    let decision_record = refine_refused_decision(
        decision,
        &counterexample,
        &semantics,
        &Budgets::default(),
        &RefinementBudget::default(),
    )
    .expect("the refused decision record is refined");
    assert_eq!(decision_record.accepted.relation, record.accepted.relation);
    assert!(matches!(
        decision_record.trigger,
        RefinementTrigger::CandidateDecision {
            candidate_index: 0,
            ..
        }
    ));

    // A non-refused decision record is not refined.
    let adopted_semantics = MachineSemantics::new(vec![small(&[("x", 1), ("y", -1)], 0)]);
    let target2 = small(&[("x", 1), ("y", -1), ("z", -1)], 0);
    let discovered2 = discover_relationships(
        &adopted_semantics.facts,
        &target2,
        std::slice::from_ref(&failed),
        &adopted_semantics,
    )
    .expect("discovery does not budget-stop")
    .expect("the target is obstructed");
    let decision2 = &discovered2.trace[0].evaluations[0];
    match decision2.refine_refused(
        &counterexample,
        &adopted_semantics,
        &Budgets::default(),
        &RefinementBudget::default(),
    ) {
        Err(RefinementRefusal::DecisionNotRefused { candidate_index }) => {
            assert_eq!(candidate_index, 0);
        }
        other => panic!("expected a not-refused decision refusal, got {other:?}"),
    }
}

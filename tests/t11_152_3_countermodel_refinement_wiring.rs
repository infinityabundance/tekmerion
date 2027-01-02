//! T11.152.3 — validated exact countermodel wiring into production conjecture
//! refinement with causal controls.
//!
//! Covers: countermodel synthesis and independent validation against every
//! supplied fact, nonnegativity witness and the failed relation; refusal of
//! out-of-domain / non-refuting / unsupported / budget-exhausted synthesis and
//! witnesses (never certifying); positive exact-verified refinement on the
//! three weakening axes and fail-closed refusal; production-path structured
//! records emitted through the discovery adapter and the `countermodel_refinement`
//! binary; deterministic causal-control comparison of witness-guided versus
//! unguided refinement.

use std::collections::BTreeMap;
use std::process::Command;

use tekmerion::tools::arith_derive::{
    countermodel_refinement_causal_control, discover_relationships,
    refine_failed_candidate_controlled, refine_refused_decision_controlled,
    refine_refused_dispositions_with_countermodels, run_countermodel_refinement_workload,
    synthesize_exact_countermodel, Budgets, CandidateOutcome, CounterexampleGuidance,
    CounterexampleWitness, CountermodelRefinementWorkload, CountermodelSearchBudget,
    CountermodelStatus, ExactInt, Fraction, LinearForm, MachineSemantics, RefinementAxis,
    RefinementBudget, RefinementRefusal, RefinementStatus, RelationshipCandidate,
    RelationshipClass, RelationshipRefusal, SuppliedNonnegativityWitness, VerificationEvidence,
    VerificationOutcome,
};
use tekmerion::tools::json;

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

fn equality(left: &str, right: &str) -> RelationshipCandidate {
    RelationshipCandidate::Equality {
        left: left.to_string(),
        right: right.to_string(),
    }
}

fn fails_verification(
    semantics: &MachineSemantics,
    candidate: &RelationshipCandidate,
) -> RelationshipRefusal {
    match semantics
        .verify_candidate(candidate, &Budgets::default())
        .expect("verification does not budget-stop")
    {
        VerificationOutcome::Refused(refusal) => refusal,
        other => panic!("expected refusal, got {other:?}"),
    }
}

fn congruence_semantics() -> (MachineSemantics, LinearForm) {
    let modulus = Fraction::from_exact_int(two_pow(64));
    let semantics = MachineSemantics::new(vec![
        linear(
            &[("x", rat(1)), ("y", rat(-1)), ("q", modulus.neg())],
            rat(0),
        ),
        small(&[("q", 1)], -1),
    ]);
    let target = small(&[("x", 1), ("y", -1)], 0);
    (semantics, target)
}

fn carry_semantics() -> (MachineSemantics, LinearForm) {
    let modulus = Fraction::from_exact_int(two_pow(64));
    let semantics = MachineSemantics::new(vec![
        linear(&[("x", rat(1)), ("y", rat(-1)), ("c", modulus)], rat(0)),
        small(&[("c", 1), ("r", 1)], -1),
    ])
    .with_nonnegativity(SuppliedNonnegativityWitness::new(
        "r",
        "generic bounded carry complement witness",
    ));
    let target = small(&[("x", 1), ("y", -1)], 0);
    (semantics, target)
}

fn conditional_semantics() -> (MachineSemantics, LinearForm) {
    let semantics = MachineSemantics::new(vec![small(&[("x", 1), ("y", -1), ("b", -1)], 0)])
        .with_nonnegativity(SuppliedNonnegativityWitness::new(
            "a",
            "generic unconstrained nonnegativity witness",
        ))
        .with_nonnegativity(SuppliedNonnegativityWitness::new(
            "b",
            "generic conditional guard nonnegativity witness",
        ));
    let target = small(&[("x", 1), ("y", -1)], 0);
    (semantics, target)
}

fn unweakenable_semantics() -> (MachineSemantics, LinearForm) {
    let semantics = MachineSemantics::new(vec![small(&[("x", 1), ("y", -1), ("z", -1)], 0)]);
    let target = small(&[("x", 1), ("y", -1)], 0);
    (semantics, target)
}

fn workloads() -> Vec<CountermodelRefinementWorkload> {
    let (congruence, congruence_target) = congruence_semantics();
    let (carry, carry_target) = carry_semantics();
    let (conditional, conditional_target) = conditional_semantics();
    let (unweakenable, unweakenable_target) = unweakenable_semantics();
    let unsupported = MachineSemantics::new(vec![small(&[("y", 1)], -1)]);
    vec![
        CountermodelRefinementWorkload {
            label: "congruence".to_string(),
            semantics: congruence,
            target: congruence_target,
            candidates: vec![equality("x", "y")],
        },
        CountermodelRefinementWorkload {
            label: "carry_orientation".to_string(),
            semantics: carry,
            target: carry_target,
            candidates: vec![equality("x", "y")],
        },
        CountermodelRefinementWorkload {
            label: "conditional_guard_prune".to_string(),
            semantics: conditional,
            target: conditional_target,
            candidates: vec![equality("x", "y")],
        },
        CountermodelRefinementWorkload {
            label: "unweakenable_fail_closed".to_string(),
            semantics: unweakenable,
            target: unweakenable_target,
            candidates: vec![equality("x", "y")],
        },
        CountermodelRefinementWorkload {
            label: "unsupported_bounds_refused".to_string(),
            semantics: unsupported,
            target: small(&[("x", 1)], 0),
            candidates: vec![RelationshipCandidate::Bounds {
                atom: "x".to_string(),
                lower: rat(0),
                upper: rat(1),
            }],
        },
    ]
}

#[test]
fn exact_countermodel_is_synthesized_and_independently_validated() {
    let (semantics, _) = congruence_semantics();
    let failed = equality("x", "y");
    let model = synthesize_exact_countermodel(
        &failed,
        &semantics,
        &Budgets::default(),
        &RefinementBudget::default(),
        &CountermodelSearchBudget::default(),
    )
    .expect("the congruence semantics admits a concrete countermodel");
    assert!(model
        .witness
        .source
        .starts_with("exact-countermodel-synthesis"));
    assert_eq!(model.facts_validated, 2);
    assert_eq!(model.nonnegativity_validated, 0);
    assert_eq!(model.required_atoms, 3);
    assert!(!model.failed_relation_residual.is_zero());
    let x = model.witness.value("x").expect("x assigned");
    let y = model.witness.value("y").expect("y assigned");
    let q = model.witness.value("q").expect("q assigned");
    // Every supplied fact holds at the witness.
    assert!(x.sub(y).sub(&two_pow(64).mul(q)).is_zero());
    assert!(q.sub(&exact(1)).is_zero());
    // The failed relation is violated exactly.
    assert!(!x.sub(y).is_zero());
    assert_eq!(
        model.failed_relation_residual,
        Fraction::from_exact_int(x.sub(y))
    );
    for value in model.witness.values.values() {
        assert!(value.abs().bit_length() <= model.witness.max_abs_bits as u64);
    }

    // Carry semantics validates the supplied nonnegativity witness too.
    let (carry, _) = carry_semantics();
    let model = synthesize_exact_countermodel(
        &failed,
        &carry,
        &Budgets::default(),
        &RefinementBudget::default(),
        &CountermodelSearchBudget::default(),
    )
    .expect("carry semantics countermodel");
    assert_eq!(model.facts_validated, 2);
    assert_eq!(model.nonnegativity_validated, 1);
    let x = model.witness.value("x").expect("x");
    let y = model.witness.value("y").expect("y");
    let c = model.witness.value("c").expect("c");
    let r = model.witness.value("r").expect("r");
    let modulus = two_pow(64);
    assert!(x.sub(y).add(&modulus.mul(c)).is_zero());
    assert!(c.add(r).sub(&exact(1)).is_zero());
    assert!(r.sign() >= 0);
    assert!(!x.sub(y).is_zero());
}

#[test]
fn invalid_out_of_domain_and_non_refuting_synthesis_fail_closed() {
    let (semantics, _) = congruence_semantics();
    let failed = equality("x", "y");

    // Certified candidate: no countermodel exists.
    let certified_semantics = MachineSemantics::new(vec![small(&[("x", 1), ("y", -1)], 0)]);
    match synthesize_exact_countermodel(
        &failed,
        &certified_semantics,
        &Budgets::default(),
        &RefinementBudget::default(),
        &CountermodelSearchBudget::default(),
    ) {
        Err(RefinementRefusal::ConjectureNotRefused { .. }) => {}
        other => panic!("expected ConjectureNotRefused, got {other:?}"),
    }

    // Unsupported nonlinear/inequality candidate class.
    let bounds = RelationshipCandidate::Bounds {
        atom: "x".to_string(),
        lower: rat(0),
        upper: rat(1),
    };
    match synthesize_exact_countermodel(
        &bounds,
        &semantics,
        &Budgets::default(),
        &RefinementBudget::default(),
        &CountermodelSearchBudget::default(),
    ) {
        Err(RefinementRefusal::UnsupportedConjecture { class, .. }) => {
            assert_eq!(class, RelationshipClass::Bounds);
        }
        other => panic!("expected UnsupportedConjecture, got {other:?}"),
    }

    // Expert witness needs more than 2 bits; budget refuses all trials.
    let tight = RefinementBudget {
        max_witness_bits: 2,
        ..RefinementBudget::default()
    };
    match synthesize_exact_countermodel(
        &failed,
        &semantics,
        &Budgets::default(),
        &tight,
        &CountermodelSearchBudget::default(),
    ) {
        Err(RefinementRefusal::CountermodelNotFound { .. }) => {}
        other => panic!("expected CountermodelNotFound for out-of-domain bound, got {other:?}"),
    }

    // Deterministic search budget too small (free parameter needs -1).
    let (conditional, _) = conditional_semantics();
    let zero_search = CountermodelSearchBudget::default().with_max_free_abs(0);
    match synthesize_exact_countermodel(
        &failed,
        &conditional,
        &Budgets::default(),
        &RefinementBudget::default(),
        &zero_search,
    ) {
        Err(RefinementRefusal::CountermodelNotFound { .. }) => {}
        other => panic!("expected CountermodelNotFound for zero search radius, got {other:?}"),
    }
    let invalid = CountermodelSearchBudget::default().with_max_trials(0);
    match synthesize_exact_countermodel(
        &failed,
        &semantics,
        &Budgets::default(),
        &RefinementBudget::default(),
        &invalid,
    ) {
        Err(RefinementRefusal::InvalidBudget { .. }) => {}
        other => panic!("expected InvalidBudget, got {other:?}"),
    }
}

#[test]
fn forged_or_non_refuting_witness_never_certifies() {
    let (semantics, _) = congruence_semantics();
    let failed = equality("x", "y");
    let refusal = fails_verification(&semantics, &failed);

    // Not refuting: assign the true solution x = 2^64, y = 0? That does refute
    // x = y.  Use x = y = 3 with q = 0, which violates q = 1 as a semantics
    // fact, and test a separate non-refuting model of the facts: impossible
    // here, so instead use the unconstrained semantics below.
    let violates = CounterexampleWitness::new(
        "forged",
        128,
        [
            ("x".to_string(), two_pow(64).add(&exact(3))),
            ("y".to_string(), exact(4)),
            ("q".to_string(), exact(1)),
        ]
        .into_iter()
        .collect::<BTreeMap<_, _>>(),
    );
    let (result, diagnostics) = refine_failed_candidate_controlled(
        &failed,
        &refusal,
        &violates,
        &semantics,
        &Budgets::default(),
        &RefinementBudget::default(),
        CounterexampleGuidance::Guided,
    );
    assert!(matches!(
        result,
        Err(RefinementRefusal::CounterexampleViolatesSemantics { .. })
    ));
    assert_eq!(diagnostics.candidates_attempted, 0);
    assert_eq!(diagnostics.exact_verifier_calls, 1);

    // Out-of-domain: declared bound above the refinement budget.
    let out_of_domain = CounterexampleWitness::new(
        "forged-bound",
        256,
        [
            ("x".to_string(), two_pow(64).add(&exact(3))),
            ("y".to_string(), exact(3)),
            ("q".to_string(), exact(1)),
        ]
        .into_iter()
        .collect::<BTreeMap<_, _>>(),
    );
    let (result, _) = refine_failed_candidate_controlled(
        &failed,
        &refusal,
        &out_of_domain,
        &semantics,
        &Budgets::default(),
        &RefinementBudget::default(),
        CounterexampleGuidance::Guided,
    );
    assert!(matches!(
        result,
        Err(RefinementRefusal::CounterexampleOutOfDomain { .. })
    ));

    // Non-refuting witness: satisfies the facts but not the conjectured
    // relation is violated?  Use x = 1, y = 1 with z = 0 under x - y - z = 0.
    let unconstrained = MachineSemantics::new(vec![small(&[("x", 1), ("y", -1), ("z", -1)], 0)]);
    let unconstrained_refusal = fails_verification(&unconstrained, &failed);
    let not_refuting = CounterexampleWitness::new(
        "not-refuting",
        8,
        [
            ("x".to_string(), exact(5)),
            ("y".to_string(), exact(5)),
            ("z".to_string(), exact(0)),
        ]
        .into_iter()
        .collect::<BTreeMap<_, _>>(),
    );
    let (result, _) = refine_failed_candidate_controlled(
        &failed,
        &unconstrained_refusal,
        &not_refuting,
        &unconstrained,
        &Budgets::default(),
        &RefinementBudget::default(),
        CounterexampleGuidance::Guided,
    );
    assert!(matches!(
        result,
        Err(RefinementRefusal::CounterexampleDoesNotRefute { .. })
    ));
}

#[test]
fn synthesized_countermodels_yield_exact_verified_refinement_and_fail_closed_negative() {
    // Congruence axis (positive).
    let (semantics, target) = congruence_semantics();
    let failed = equality("x", "y");
    let discovered = discover_relationships(
        &semantics.facts,
        &target,
        std::slice::from_ref(&failed),
        &semantics,
    )
    .expect("no budget stop")
    .expect("target obstructed");
    let records = refine_refused_dispositions_with_countermodels(
        "congruence",
        &discovered,
        &semantics,
        &Budgets::default(),
        &RefinementBudget::default(),
        &CountermodelSearchBudget::default(),
        CounterexampleGuidance::Guided,
    );
    assert_eq!(records.len(), 1);
    let record = &records[0];
    assert!(matches!(
        record.countermodel,
        CountermodelStatus::Validated(_)
    ));
    match &record.refinement {
        RefinementStatus::Accepted(accepted) => {
            assert_eq!(accepted.accepted.axis, RefinementAxis::WordCongruence);
            assert!(matches!(
                accepted.accepted.verification,
                VerificationEvidence::ExactLinearSpan {
                    semantics_facts: 2,
                    ..
                }
            ));
            assert_eq!(record.diagnostics.candidates_attempted, 1);
            assert!(record.diagnostics.exact_verifier_calls >= 2);
        }
        other => panic!("expected accepted congruence refinement, got {other:?}"),
    }

    // Carry axis (positive with CertifiedCarryBound preservation).
    let (carry, carry_target) = carry_semantics();
    let discovered = discover_relationships(
        &carry.facts,
        &carry_target,
        std::slice::from_ref(&failed),
        &carry,
    )
    .expect("no budget stop")
    .expect("target obstructed");
    let records = refine_refused_dispositions_with_countermodels(
        "carry",
        &discovered,
        &carry,
        &Budgets::default(),
        &RefinementBudget::default(),
        &CountermodelSearchBudget::default(),
        CounterexampleGuidance::Guided,
    );
    match &records[0].refinement {
        RefinementStatus::Accepted(accepted) => {
            assert_eq!(accepted.accepted.axis, RefinementAxis::CarryDifference);
            assert!(accepted.accepted.carry_bound.is_some());
            assert!(matches!(
                accepted.accepted.verification,
                VerificationEvidence::ExactLinearSpan { .. }
            ));
        }
        other => panic!("expected accepted carry refinement, got {other:?}"),
    }

    // Conditional axis (positive).
    let (conditional, conditional_target) = conditional_semantics();
    let discovered = discover_relationships(
        &conditional.facts,
        &conditional_target,
        std::slice::from_ref(&failed),
        &conditional,
    )
    .expect("no budget stop")
    .expect("target obstructed");
    let records = refine_refused_dispositions_with_countermodels(
        "conditional",
        &discovered,
        &conditional,
        &Budgets::default(),
        &RefinementBudget::default(),
        &CountermodelSearchBudget::default(),
        CounterexampleGuidance::Guided,
    );
    match &records[0].refinement {
        RefinementStatus::Accepted(accepted) => {
            assert_eq!(accepted.accepted.axis, RefinementAxis::Conditional);
            assert!(accepted.accepted.guard.is_some());
            assert!(matches!(
                accepted.accepted.verification,
                VerificationEvidence::ExactLinearSpan { .. }
            ));
        }
        other => panic!("expected accepted conditional refinement, got {other:?}"),
    }

    // Negative: unweakenable relation fails closed with no accepted result.
    let (unweakenable, unweakenable_target) = unweakenable_semantics();
    let discovered = discover_relationships(
        &unweakenable.facts,
        &unweakenable_target,
        std::slice::from_ref(&failed),
        &unweakenable,
    )
    .expect("no budget stop")
    .expect("target obstructed");
    let records = refine_refused_dispositions_with_countermodels(
        "unweakenable",
        &discovered,
        &unweakenable,
        &Budgets::default(),
        &RefinementBudget::default(),
        &CountermodelSearchBudget::default(),
        CounterexampleGuidance::Guided,
    );
    assert!(matches!(
        records[0].countermodel,
        CountermodelStatus::Validated(_)
    ));
    match &records[0].refinement {
        RefinementStatus::Refused(RefinementRefusal::NoWeakerRelationCertified { .. }) => {}
        other => panic!("expected fail-closed refusal, got {other:?}"),
    }
}

#[test]
fn discovery_decision_adapter_accepts_validated_countermodel() {
    let (semantics, target) = congruence_semantics();
    let failed = equality("x", "y");
    let discovered = discover_relationships(
        &semantics.facts,
        &target,
        std::slice::from_ref(&failed),
        &semantics,
    )
    .expect("no budget stop")
    .expect("target obstructed");
    let decision = &discovered.trace[0].evaluations[0];
    assert!(matches!(decision.outcome, CandidateOutcome::Refused(_)));
    let model = synthesize_exact_countermodel(
        &failed,
        &semantics,
        &Budgets::default(),
        &RefinementBudget::default(),
        &CountermodelSearchBudget::default(),
    )
    .expect("countermodel synthesized");
    let (result, diagnostics) = refine_refused_decision_controlled(
        decision,
        &model.witness,
        &semantics,
        &Budgets::default(),
        &RefinementBudget::default(),
        CounterexampleGuidance::Guided,
    );
    let record = result.expect("the valid countermodel guides refinement");
    assert_eq!(record.accepted.axis, RefinementAxis::WordCongruence);
    assert!(matches!(
        record.accepted.verification,
        VerificationEvidence::ExactLinearSpan { .. }
    ));
    assert!(diagnostics.exact_verifier_calls >= 2);
    assert_eq!(diagnostics.candidates_attempted, record.attempts.len());
}

#[test]
fn causal_control_is_deterministic_and_attributes_witness_effect() {
    let workloads = workloads();
    let first = countermodel_refinement_causal_control(
        &workloads,
        &Budgets::default(),
        &RefinementBudget::default(),
        &CountermodelSearchBudget::default(),
    )
    .expect("causal control runs");
    let second = countermodel_refinement_causal_control(
        &workloads,
        &Budgets::default(),
        &RefinementBudget::default(),
        &CountermodelSearchBudget::default(),
    )
    .expect("causal control reruns");
    assert_eq!(first, second, "causal control must be deterministic");
    assert_eq!(first.workload_count, workloads.len());
    assert_eq!(first.guided_records.len(), first.unguided_records.len());
    assert_eq!(first.guided_records.len(), first.per_candidate_axes.len());

    // Same exact verifier acceptance sets: guidance changes ordering/pruning,
    // never what the exact verifier certifies.
    assert_eq!(
        first.guided.accepted_refinements,
        first.unguided.accepted_refinements
    );
    assert_eq!(
        first.guided.fail_closed_refusals,
        first.unguided.fail_closed_refusals
    );
    assert_eq!(
        first.guided.countermodels_validated,
        first.unguided.countermodels_validated
    );
    assert_eq!(
        first.guided.accepted_word_congruence,
        first.unguided.accepted_word_congruence
    );
    assert_eq!(
        first.guided.accepted_carry_difference,
        first.unguided.accepted_carry_difference
    );
    assert_eq!(
        first.guided.accepted_conditional,
        first.unguided.accepted_conditional
    );
    assert_eq!(first.guided.countermodels_validated, 4);
    assert_eq!(first.guided.countermodel_synthesis_refusals, 1);
    assert_eq!(first.guided.accepted_refinements, 3);
    assert_eq!(first.guided.fail_closed_refusals, 1);

    // Causal attribution: the witness excludes holding guards and orders the
    // carry orientation, reducing attempted candidates and verifier calls.
    assert_eq!(first.unguided.guard_candidates_excluded_by_witness, 0);
    assert!(first.guided.guard_candidates_excluded_by_witness > 0);
    assert_eq!(
        first.guided.guard_candidates_total,
        first.unguided.guard_candidates_total
    );
    assert!(first.guided.candidates_attempted < first.unguided.candidates_attempted);
    assert!(first.guided.exact_verifier_calls < first.unguided.exact_verifier_calls);
    assert!(first.guided.exact_certificate_searches < first.unguided.exact_certificate_searches);
    assert_eq!(
        first.delta.candidates_attempted,
        first.guided.candidates_attempted as i64 - first.unguided.candidates_attempted as i64
    );
    assert_eq!(
        first.delta.exact_verifier_calls,
        first.guided.exact_verifier_calls as i64 - first.unguided.exact_verifier_calls as i64
    );
    assert_eq!(
        first.delta.guard_candidates_excluded_by_witness,
        first.guided.guard_candidates_excluded_by_witness as i64
    );

    // Null-effect candidate (congruence) reported honestly: same axis and no
    // guard pruning there.
    let congruence = first
        .per_candidate_axes
        .iter()
        .find(|axis| axis.workload == "congruence")
        .expect("congruence workload compared");
    assert_eq!(congruence.guided_axis.as_deref(), Some("word_congruence"));
    assert_eq!(congruence.unguided_axis.as_deref(), Some("word_congruence"));
}

#[test]
fn production_workload_records_are_emitted_by_library_and_binary() {
    let workloads = workloads();
    // Library production path.
    let mut total = 0usize;
    for workload in &workloads {
        let records = run_countermodel_refinement_workload(
            workload,
            &Budgets::default(),
            &RefinementBudget::default(),
            &CountermodelSearchBudget::default(),
            CounterexampleGuidance::Guided,
        )
        .expect("workload runs");
        total += records.len();
        for record in &records {
            assert_eq!(record.workload, workload.label);
            assert!(!record.candidate_rendered.is_empty());
            assert!(!record.refusal.to_string().is_empty());
        }
    }
    assert_eq!(total, 5);

    // Production binary path emits structured JSON records.
    let output = Command::new(env!("CARGO_BIN_EXE_countermodel_refinement"))
        .output()
        .expect("run countermodel_refinement binary");
    assert!(
        output.status.success(),
        "binary failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let stdout = String::from_utf8_lossy(&output.stdout);
    let document = json::parse_exact(stdout.trim().as_bytes()).expect("valid JSON output");
    assert_eq!(
        document.get("schema").and_then(|value| value.as_str()),
        Some("tekmerion.countermodel-refinement/v1")
    );
    let guided_records = document
        .get("guided_records")
        .and_then(|value| value.as_array())
        .expect("guided records array");
    assert_eq!(guided_records.len(), 5);
    let statuses: Vec<&str> = guided_records
        .iter()
        .map(|record| {
            record
                .get("countermodel")
                .and_then(|countermodel| countermodel.get("status"))
                .and_then(|value| value.as_str())
                .expect("countermodel status")
        })
        .collect();
    assert_eq!(statuses.iter().filter(|s| **s == "validated").count(), 4);
    assert_eq!(statuses.iter().filter(|s| **s == "refused").count(), 1);
    let validations: Vec<&str> = guided_records
        .iter()
        .filter_map(|record| {
            record
                .get("refinement")
                .and_then(|refinement| refinement.get("verification"))
                .and_then(|verification| verification.get("kind"))
                .and_then(|value| value.as_str())
        })
        .collect();
    assert_eq!(validations.len(), 3);
    assert!(validations
        .iter()
        .all(|kind| *kind == "exact_linear_span" || *kind == "certified_carry_bound"));
    let causal = document
        .get("causal_control")
        .expect("causal control object");
    let guided = causal.get("guided").expect("guided metrics");
    let unguided = causal.get("unguided").expect("unguided metrics");
    assert_eq!(
        guided.get("accepted_refinements").and_then(|v| v.as_i64()),
        unguided
            .get("accepted_refinements")
            .and_then(|v| v.as_i64())
    );
    assert!(
        guided
            .get("guard_candidates_excluded_by_witness")
            .and_then(|v| v.as_i64())
            .unwrap_or(0)
            > 0
    );
    assert_eq!(
        unguided
            .get("guard_candidates_excluded_by_witness")
            .and_then(|v| v.as_i64()),
        Some(0)
    );
    assert!(
        guided.get("candidates_attempted").and_then(|v| v.as_i64())
            < unguided
                .get("candidates_attempted")
                .and_then(|v| v.as_i64())
    );
}

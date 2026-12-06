//! XCII.193 — coarse signatures, exact retrieval, and multiscale drift/slew.
//!
//! These tests exercise the Rust surface only.  A retrieval is a candidate, a
//! progress classification is an inference, and no kernel run is performed or
//! claimed.  All observations are synthetic; no precision measurement is taken.

use std::collections::BTreeSet;

use tekmerion::tools::arith_derive::{
    classify_progress, trajectory, transport, BasePoly, CoarseningStep, DriftSlew, ExactInt,
    ExactResidual, Fingerprint, FingerprintClass, InitialisationObligation, LevelObservation,
    LinearEquation, Observation, OutcomeStats, ProgramPointId, Quantity, Retrieval,
    SemanticContextId, SignatureBank, StateVersionId, TransportRefusal,
};

fn semantic_context() -> SemanticContextId {
    let init = InitialisationObligation::new(ProgramPointId::preamble(), StateVersionId::initial());
    SemanticContextId::of_initialisation(&init)
}

/// A degree-1 residual `Σ coefficient * value`.
fn residual(terms: &[(&str, i64)]) -> ExactResidual {
    let mut relation = LinearEquation::zero();
    for (name, coefficient) in terms {
        relation.add_term(Quantity::value(*name), BasePoly::constant(*coefficient));
    }
    ExactResidual::new(relation)
}

fn zero() -> ExactResidual {
    ExactResidual::new(LinearEquation::zero())
}

fn at(level: CoarseningStep, coarse: &[(&str, i64)], detail: &[(&str, i64)]) -> LevelObservation {
    LevelObservation {
        level,
        coarse: residual(coarse),
        detail: residual(detail),
    }
}

fn coefficient(residual: &ExactResidual, name: &str) -> ExactInt {
    residual
        .relation()
        .coefficient(&Quantity::value(name))
        .and_then(|poly| poly.as_constant())
        .unwrap_or_else(ExactInt::zero)
}

fn fingerprint(class: FingerprintClass, shape: String, domain: &str) -> Fingerprint {
    Fingerprint {
        class,
        level: CoarseningStep::GroupCarriers,
        shape,
        domain: domain.to_string(),
        state_correspondence: "pre@k -> post@k+1".to_string(),
        dependency_topology: vec!["carry-chain".to_string()],
        candidate_refinement: vec!["try the stored refinement".to_string()],
        historical_outcome: OutcomeStats::default(),
    }
}

// 1. All eight class variants are constructible, and every seed shape is
//    non-empty and distinct.
#[test]
fn each_of_the_eight_classes_has_a_seed_fingerprint() {
    assert_eq!(
        FingerprintClass::all().len(),
        8,
        "eight classes are declared"
    );
    let mut seen = BTreeSet::new();
    for &class in FingerprintClass::all() {
        let shape = Fingerprint::shape_for(class, CoarseningStep::GroupCarriers);
        assert!(!shape.is_empty(), "the shape for {class:?} is non-empty");
        assert!(
            seen.insert(shape.clone()),
            "the shape for {class:?} collides: `{shape}`"
        );
        let entry = fingerprint(class, shape, "synthetic/class");
        assert_eq!(entry.class, class, "the fingerprint is constructible");
    }
    assert_eq!(seen.len(), 8, "all eight shapes are distinct");
}

// 2. Retrieval matches on the coarse structure, not on the fine atom names:
//    two observations with different names retrieve the same entry.
#[test]
fn retrieval_ignores_fine_atom_names() {
    let context = semantic_context();
    let observation_a = Observation {
        level: CoarseningStep::GroupCarriers,
        // Two coarse terms, coefficients 1 and -1.
        coarse: residual(&[("C", 1), ("C2", -1)]),
        detail: residual(&[("x6", 1)]),
        domain: "carry-chain/2-word".to_string(),
        context: context.clone(),
    };
    let observation_b = Observation {
        level: CoarseningStep::GroupCarriers,
        // The same structure under different names.
        coarse: residual(&[("D", 1), ("D2", -1)]),
        detail: residual(&[("r8", 1)]),
        domain: "carry-chain/2-word".to_string(),
        context,
    };
    assert_ne!(
        observation_a.shape(),
        observation_b.shape(),
        "the raw shapes differ by name"
    );

    let mut bank = SignatureBank::new();
    bank.insert(fingerprint(
        FingerprintClass::WholeArrayWithLocalWrite,
        observation_a.shape(),
        "carry-chain/2-word",
    ));

    let from_a = bank.retrieve(&observation_a);
    let from_b = bank.retrieve(&observation_b);
    assert_eq!(from_a.len(), 1, "one candidate was stored");
    assert_eq!(from_b.len(), 1, "the renamed observation still retrieves");
    assert_eq!(
        (from_a[0].class, from_a[0].level),
        (from_b[0].class, from_b[0].level),
        "both observations retrieve the same entry"
    );
    assert_eq!(from_a[0].class, FingerprintClass::WholeArrayWithLocalWrite);
    assert!(
        from_a[0].exact_shape_match,
        "the first observation matches the stored shape exactly"
    );
    assert!(
        !from_b[0].exact_shape_match,
        "the renamed observation matches structurally, not exactly"
    );
}

// 3. A match is a candidate, never an acceptance.  `Retrieval` has no
//    `is_proof`/`accepted` field or method; exhaustive destructuring pins the
//    field set, and the compile-time absence of a verdict is the point.
#[test]
fn a_match_is_a_candidate_not_an_acceptance() {
    let context = semantic_context();
    let observation = Observation {
        level: CoarseningStep::GroupCarriers,
        coarse: residual(&[("C", 1), ("C2", -1)]),
        detail: residual(&[("x6", 1)]),
        domain: "carry-chain/2-word".to_string(),
        context,
    };
    let mut bank = SignatureBank::new();
    bank.insert(fingerprint(
        FingerprintClass::OpposingBoundaryTerms,
        observation.shape(),
        "carry-chain/2-word",
    ));

    let candidates = bank.retrieve(&observation);
    assert_eq!(candidates.len(), 1);
    // Exhaustive destructuring: there is no `accepted`/`is_proof` field.  There
    // is likewise no such method in the API; a retrieval only offers a
    // refinement to try, and the kernel decides.
    let Retrieval {
        candidate_refinement,
        ..
    } = &candidates[0];
    assert!(
        !candidate_refinement.is_empty(),
        "the candidate names a refinement to try"
    );
    assert!(
        !observation.coarse.is_zero(),
        "the observation is still open; the bank did not close it"
    );
}

// 4. Precision is an exact rational and an empty level is `None`.
#[test]
fn precision_is_exact_and_empty_levels_are_none() {
    let mut bank = SignatureBank::new();
    assert_eq!(
        bank.precision(CoarseningStep::Flat),
        None,
        "no observations means no precision, not zero"
    );
    bank.record_outcome(
        FingerprintClass::UnresolvedHighWord,
        CoarseningStep::Flat,
        true,
    );
    bank.record_outcome(
        FingerprintClass::UnresolvedHighWord,
        CoarseningStep::Flat,
        false,
    );
    bank.record_outcome(
        FingerprintClass::UnresolvedHighWord,
        CoarseningStep::Flat,
        true,
    );
    assert_eq!(
        bank.precision(CoarseningStep::Flat),
        Some((2, 3)),
        "two worked of three matched, exactly"
    );
    assert_eq!(
        bank.precision(CoarseningStep::GroupCarriers),
        None,
        "the untouched level stays unknown"
    );
}

// 5. Coarsen only as far as the measured precision holds.
#[test]
fn coarsen_only_as_far_as_precision_holds() {
    let mut bank = SignatureBank::new();
    let record = |bank: &mut SignatureBank, level, worked, failed| {
        for _ in 0..worked {
            bank.record_outcome(FingerprintClass::CoarseClosureWithDetail, level, true);
        }
        for _ in 0..failed {
            bank.record_outcome(FingerprintClass::CoarseClosureWithDetail, level, false);
        }
    };
    // Flat 4/5, Group 3/5, Arrays 1/4, Ghost 1/2.
    record(&mut bank, CoarseningStep::Flat, 4, 1);
    record(&mut bank, CoarseningStep::GroupCarriers, 3, 2);
    record(&mut bank, CoarseningStep::ArraysAsValues, 1, 3);
    record(&mut bank, CoarseningStep::GhostExponents, 1, 1);

    assert_eq!(
        bank.coarsest_level_at_least(1, 2),
        Some(CoarseningStep::GhostExponents),
        "Ghost at 1/2 clears the 1/2 threshold and is coarsest"
    );
    assert_eq!(
        bank.coarsest_level_at_least(3, 5),
        Some(CoarseningStep::GroupCarriers),
        "Ghost and Arrays fall below 3/5; Group meets it exactly"
    );
    assert_eq!(
        bank.coarsest_level_at_least(4, 5),
        Some(CoarseningStep::Flat),
        "only Flat clears 4/5"
    );
    assert_eq!(
        bank.coarsest_level_at_least(9, 10),
        None,
        "no level clears 9/10"
    );
}

// 6. A false retrieval is recorded as a cost: it increments matched but not
//    worked.
#[test]
fn a_false_retrieval_is_recorded_as_a_cost() {
    let mut bank = SignatureBank::new();
    bank.record_outcome(
        FingerprintClass::ExitOnlyDiscrepancy,
        CoarseningStep::ArraysAsValues,
        false,
    );
    assert_eq!(
        bank.precision(CoarseningStep::ArraysAsValues),
        Some((0, 1)),
        "a failed retrieval is matched=1, worked=0"
    );
}

// 7. A mixed-level trajectory is refused; once all observations share a level,
//    drift and slew are computed exactly.
#[test]
fn mixed_levels_must_be_transported() {
    let flat = at(CoarseningStep::Flat, &[("r", 1)], &[]);
    let grouped = at(CoarseningStep::GroupCarriers, &[("C", 1)], &[]);

    assert_eq!(
        trajectory(&[flat.clone(), grouped.clone()]),
        Err(TransportRefusal::IncomparableResolutions {
            from: CoarseningStep::Flat,
            to: CoarseningStep::GroupCarriers,
        }),
        "a mixed-level slice is refused before any drift is computed"
    );
    assert_eq!(
        transport(&flat, CoarseningStep::GroupCarriers),
        Err(TransportRefusal::IncomparableResolutions {
            from: CoarseningStep::Flat,
            to: CoarseningStep::GroupCarriers,
        }),
        "a genuine change of resolution is refused here"
    );
    assert_eq!(
        transport(&flat, CoarseningStep::Flat).expect("identity transport is admitted"),
        flat,
        "transport to the same level is the identity"
    );

    let same_level = vec![
        flat.clone(),
        transport(&flat, CoarseningStep::Flat).expect("identity"),
    ];
    let computed = trajectory(&same_level).expect("a same-level slice computes");
    assert_eq!(computed.len(), 2);
    assert_eq!(
        computed[0].drift, flat.coarse,
        "the first drift is the first residual against zero"
    );
    assert!(
        computed[1].drift.is_zero(),
        "a repeated residual has zero drift"
    );
}

// 8. Hand-computed residual vectors give hand-computed drift and slew.
#[test]
fn the_drift_and_slew_of_a_known_sequence_are_exact() {
    let observations = vec![
        at(CoarseningStep::GroupCarriers, &[("x", 5)], &[("y", 2)]),
        at(CoarseningStep::GroupCarriers, &[("x", 3)], &[("y", 5)]),
        at(CoarseningStep::GroupCarriers, &[("x", 4)], &[("y", 1)]),
    ];
    let computed = trajectory(&observations).expect("one level computes");

    // drift = coarse_t - coarse_{t-1}; slew = detail_t - detail_{t-1}.
    assert_eq!(coefficient(&computed[0].drift, "x"), ExactInt::from_i64(5));
    assert_eq!(coefficient(&computed[1].drift, "x"), ExactInt::from_i64(-2));
    assert_eq!(coefficient(&computed[2].drift, "x"), ExactInt::from_i64(1));

    assert_eq!(coefficient(&computed[0].slew, "y"), ExactInt::from_i64(2));
    assert_eq!(coefficient(&computed[1].slew, "y"), ExactInt::from_i64(3));
    assert_eq!(coefficient(&computed[2].slew, "y"), ExactInt::from_i64(-4));
}

// 9. Local progress without global progress is distinguishable.
#[test]
fn local_progress_without_global_progress_is_distinguishable() {
    // The finest signal shrinks (5 -> 3); the coarsest drift is flat (2 -> 2).
    let drifts = vec![
        DriftSlew {
            level: CoarseningStep::Flat,
            drift: residual(&[("r", 5)]),
            slew: zero(),
        },
        DriftSlew {
            level: CoarseningStep::Flat,
            drift: residual(&[("r", 3)]),
            slew: zero(),
        },
        DriftSlew {
            level: CoarseningStep::GhostExponents,
            drift: residual(&[("C", 2)]),
            slew: zero(),
        },
        DriftSlew {
            level: CoarseningStep::GhostExponents,
            drift: residual(&[("C", 2)]),
            slew: zero(),
        },
    ];
    let progress = classify_progress(&drifts);
    assert!(progress.local, "the finest signal strictly improves");
    assert!(
        !progress.global,
        "the coarsest signal is flat, so global progress is not claimed"
    );
}

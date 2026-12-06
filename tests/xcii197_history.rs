//! XCII.197 — the aligned `madd` residual history and the D-versus-E test.
//!
//! These tests run the **real** decoded ARM `bignum_madd` chain. `r0` is the
//! naive residual `D_T(Z - S)`, `r1` is `D_T(I)` after the discovered
//! correction, and `r2` is the certificate residual after the per-pass fact
//! closes it. All three live at one resolution (`GroupCarriers`), so the
//! multiscale machinery has a real aligned trajectory for the first time.
//!
//! Every outcome is a candidate or an inference. Nothing here runs the kernel,
//! and nothing here accepts anything.

use tekmerion::tools::arith_derive::{
    classify_progress, coarsen, compare_d_and_e, compose_body, compose_outer,
    disqualify_on_coarse_zero, madd_coarsening, madd_flat_residual, madd_history,
    run_madd_experiment, sum_over_bound, trajectory, transport_with, Arch, Base, BasePoly,
    BodyComposition, CoarseningStep, Configuration, ConfigurationOutcome, ConfigurationResult,
    ExactResidual, HistoryRun, LevelObservation, LinearEquation, LoopBound, OuterComposition,
    OuterLoopContract, Quantity, SearchBudget, Summation, MADD_HISTORY_BUDGET,
};
use tekmerion::tools::derive::Step;
use tekmerion::tools::disasm::parse_disassembly;

/// The real decoded ARM `bignum_madd` (s2n-bignum, `arm/generic/bignum_madd.S`),
/// the same fixture the arithmetic tests use.
fn madd_slice() -> Vec<Step> {
    let text = "\
0000000000000000 <bignum_madd>:\n\
   0: cbz x0, 0x90 <Lbignum_madd_end>\n\
   4: mov x6, xzr\n\
   8: mov x7, xzr\n\
   c: mov x9, xzr\n\
  10: ldr x8, [x1, x9, lsl #3]\n\
  14: adds x6, x6, x8\n\
  18: adcs x7, x7, xzr\n\
  1c: adc x8, xzr, xzr\n\
  20: add x11, x9, #0x1\n\
  24: cmp x11, x2\n\
  28: csel x12, x11, x2, lo\n\
  2c: subs x11, x11, x4\n\
  30: csel x11, x11, xzr, hs\n\
  34: subs x10, x12, x11\n\
  38: b.ls 0x74 <Lbignum_madd_innerend>\n\
  3c: lsl x14, x11, #3\n\
  40: add x14, x14, x3\n\
  44: sub x15, x9, x12\n\
  48: lsl x15, x15, #3\n\
  4c: add x15, x15, x5\n\
  50: ldr x11, [x14], #0x8\n\
  54: ldr x12, [x15, x10, lsl #3]\n\
  58: mul x13, x11, x12\n\
  5c: umulh x11, x11, x12\n\
  60: adds x6, x6, x13\n\
  64: adcs x7, x7, x11\n\
  68: adc x8, x8, xzr\n\
  6c: subs x10, x10, #0x1\n\
  70: b.ne 0x50 <Lbignum_madd_innerloop>\n\
  74: str x6, [x1, x9, lsl #3]\n\
  78: mov x6, x7\n\
  7c: mov x7, x8\n\
  80: add x9, x9, #0x1\n\
  84: cmp x9, x0\n\
  88: b.lo 0x10 <Lbignum_madd_outerloop>\n\
  8c: mov x0, x6\n\
  90: ret\n";
    parse_disassembly(text)
}

fn decoded_chain() -> (Summation, OuterComposition) {
    let steps = madd_slice();
    let inner: Vec<Step> = steps
        .iter()
        .filter(|step| (0x50..0x6c).contains(&step.address))
        .cloned()
        .collect();
    let composed = match compose_body(Arch::Arm, &inner) {
        BodyComposition::Composed(composed) => composed,
        BodyComposition::Missing(missing) => panic!("the madd inner body must compose: {missing}"),
    };
    let bound = LoopBound::from_decoded(&steps, "arm", "x10", "N")
        .expect("the decoded inner counter bounds the inner loop");
    let summation = sum_over_bound(&composed.relation, &bound).expect("the inner recurrence sums");
    let contract = OuterLoopContract::from_decoded(&steps, "arm", "x9", "x10", "P", "N")
        .expect("the outer contract is decoded from the CFG");
    let outer = compose_outer(&summation, &contract).expect("the inner summary composes");
    (summation, outer)
}

fn history() -> (OuterComposition, Summation, HistoryRun) {
    let (inner, outer) = decoded_chain();
    let run = madd_history(&outer, &inner).expect("the real madd chain has an aligned history");
    (outer, inner, run)
}

fn zero_residual() -> ExactResidual {
    ExactResidual::new(LinearEquation::zero())
}

fn residual(terms: &[(&str, i64)]) -> ExactResidual {
    let mut relation = LinearEquation::zero();
    for (name, coefficient) in terms {
        relation.add_term(Quantity::value(*name), BasePoly::constant(*coefficient));
    }
    ExactResidual::new(relation)
}

fn subtract(left: &ExactResidual, right: &ExactResidual) -> ExactResidual {
    ExactResidual::new(
        left.relation()
            .add(&right.relation().scale(&BasePoly::constant(-1))),
    )
}

// 1. The real history has three aligned steps at one resolution.  r0 is the
//    naive residual; r1 and r2 are zero because the discovery succeeds.
#[test]
fn the_real_history_has_three_aligned_steps_at_one_level() {
    let (_, _, run) = history();

    for step in &run.steps {
        println!(
            "r{} at {:?} = {}",
            step.attempt,
            step.level,
            step.residual.render(Base::Symbol)
        );
    }

    assert_eq!(run.steps.len(), 3, "the history is r0, r1, r2");
    assert_eq!(
        run.steps
            .iter()
            .map(|step| step.attempt)
            .collect::<Vec<_>>(),
        vec![0, 1, 2],
        "the attempts are recorded in order"
    );
    let level = run.steps[0].level;
    assert!(
        run.steps.iter().all(|step| step.level == level),
        "all three residuals are at the same resolution"
    );
    assert_eq!(
        level,
        CoarseningStep::GroupCarriers,
        "the aligned sequence lives at the grouped resolution"
    );

    assert!(
        !run.steps[0].residual.is_zero(),
        "r0 is the non-zero naive residual, got `{}`",
        run.steps[0].residual.render(Base::Symbol)
    );
    assert!(
        run.steps[1].residual.is_zero(),
        "r1 = D_T(I) must vanish after the discovered correction, got `{}`",
        run.steps[1].residual.render(Base::Symbol)
    );
    assert!(
        run.steps[2].residual.is_zero(),
        "r2 must vanish after the certificate, got `{}`",
        run.steps[2].residual.render(Base::Symbol)
    );

    // The naive residual is the weighted boundary `W*C - B*W*C'` up to atom
    // spelling; two monomials, and the multiscale trajectory is aligned.
    assert_eq!(
        run.steps[0].residual.relation().terms().len(),
        2,
        "the grouped residual has two monomials"
    );
    assert_eq!(
        run.drift.len(),
        3,
        "three aligned points yield three entries"
    );
}

// 2. d1 = r1 - r0 and d2 = r2 - r1, computed exactly and compared exactly.
#[test]
fn the_drift_is_exact() {
    let (_, _, run) = history();
    let r0 = &run.steps[0].residual;
    let r1 = &run.steps[1].residual;
    let r2 = &run.steps[2].residual;

    let d1 = subtract(r1, r0);
    let d2 = subtract(r2, r1);

    println!("d1 = {}", d1.render(Base::Symbol));
    println!("d2 = {}", d2.render(Base::Symbol));

    // The first entry is against the zero previous observation.
    assert_eq!(run.drift[0].drift, r0.clone());
    assert_eq!(
        run.drift[1].drift, d1,
        "d1 is exactly r1 - r0, not a rounded value"
    );
    assert_eq!(
        run.drift[2].drift, d2,
        "d2 is exactly r2 - r1, not a rounded value"
    );

    // With r1 = r2 = 0 the differences are exactly `-r0` and `0`, and every
    // coefficient is the exact integer negation of r0's.
    assert_eq!(d1, subtract(&zero_residual(), r0));
    assert!(d2.is_zero(), "d2 must be exactly zero");
    assert_eq!(
        d1.relation().terms().len(),
        r0.relation().terms().len(),
        "d1 has r0's support"
    );
    for ((monomial, coefficient), (original, original_coefficient)) in d1
        .relation()
        .terms()
        .iter()
        .zip(r0.relation().terms().iter())
    {
        assert_eq!(monomial, original, "the monomial is unchanged");
        assert_eq!(
            coefficient,
            &original_coefficient.neg(),
            "the coefficient is the exact integer negation"
        );
    }
}

// 3. The slew is exact; two points give one transition and three are required
//    to record the full r0 -> r1 -> r2 sequence.
#[test]
fn the_slew_is_exact_and_three_points_are_required() {
    let (_, _, run) = history();

    // The stored history has three aligned points. With zero detail on every
    // point, each interior slew is exactly `detail_t - detail_{t-1} = 0`.
    assert_eq!(run.drift.len(), 3, "three points are recorded");
    for (index, entry) in run.drift.iter().enumerate() {
        let expected = subtract(&zero_residual(), &zero_residual());
        assert_eq!(
            entry.slew, expected,
            "slew_{index} is exactly the difference of the (zero) detail"
        );
        assert!(entry.slew.is_zero(), "slew_{index} vanishes exactly");
    }

    // Synthetic control: with non-zero detail the slew is the exact difference.
    let first = residual(&[("d", 1)]);
    let second = residual(&[("d", 3)]);
    let two_points = [
        LevelObservation {
            level: CoarseningStep::Flat,
            coarse: zero_residual(),
            detail: first.clone(),
        },
        LevelObservation {
            level: CoarseningStep::Flat,
            coarse: zero_residual(),
            detail: second.clone(),
        },
    ];
    let two = trajectory(&two_points).expect("two aligned points form a trajectory");
    assert_eq!(two.len(), 2, "two points, two entries");
    assert_eq!(
        two[1].slew,
        subtract(&second, &first),
        "the interior slew is exact"
    );
    assert!(
        two.get(2).is_none(),
        "two points cannot produce a third slew; three are required for the sequence"
    );

    // The real three-point history can classify progress; the two-point slice
    // is only a prefix.
    let progress = classify_progress(&run.drift);
    println!("progress = {progress:?}");
}

// 4. Transporting the flat residual to `GroupCarriers` preserves
//    `lift(coarse) + detail == original` exactly.
#[test]
fn the_grouped_level_trajectory_replays_exactly() {
    let (inner, outer) = decoded_chain();
    let flat = madd_flat_residual(&outer, &inner).expect("the flat madd residual is constructed");
    let (plan, context) = madd_coarsening(&outer, &inner).expect("the carry pair is grouped");
    let result = coarsen(flat.relation(), &plan, &context).expect("the flat residual coarsens");
    result
        .check()
        .expect("lift(coarse) + detail replays the original exactly");

    let recomposed = result.lift().add(&result.detail);
    assert!(
        recomposed.same_as(flat.relation()),
        "lift(coarse) + detail == original; got `{}` vs `{}`",
        ExactResidual::new(recomposed).render(Base::Symbol),
        flat.render(Base::Symbol)
    );

    let flat_point = LevelObservation {
        level: CoarseningStep::Flat,
        coarse: flat.clone(),
        detail: zero_residual(),
    };
    let transported = transport_with(&flat_point, CoarseningStep::GroupCarriers, &plan, &context)
        .expect("the exact level change is admitted");
    assert!(
        transported.detail.is_zero(),
        "the carry grouping leaves no detail"
    );
    assert_eq!(
        transported.coarse,
        ExactResidual::new(result.coarse.clone()),
        "transport_with returns the same coarse component as coarsen"
    );

    // The transported point is the same residual the history records as r0.
    let run = madd_history(&outer, &inner).expect("the history is built");
    assert_eq!(
        transported.coarse, run.steps[0].residual,
        "the transported flat point is r0"
    );
    assert!(
        !result.is_evidence_of_closure(),
        "a replayed coarsening is never evidence of closure"
    );
}

// 5. D and E on the real history.  If they retrieve the same candidate, record
//    that drift/slew added no information; if not, record the difference.
#[test]
fn d_and_e_retrieve_the_same_candidate_on_madd() {
    let (_, _, run) = history();
    let comparison = compare_d_and_e(&run);

    println!("D candidate = {:?}", comparison.d_candidate);
    println!("E candidate = {:?}", comparison.e_candidate);
    println!("same_candidate = {}", comparison.same_candidate);
    println!(
        "drift_slew_added_information = {}",
        comparison.drift_slew_added_information
    );
    println!("justification: {}", comparison.justification);

    assert!(
        !run.retrieved.is_empty(),
        "the seeded bank retrieves on the real coarse shape"
    );
    assert!(
        !comparison.justification.is_empty(),
        "the comparison always carries a justification"
    );

    if comparison.same_candidate {
        assert_eq!(
            comparison.d_candidate, comparison.e_candidate,
            "`same_candidate` means the rendered refinements are identical"
        );
        assert!(
            !comparison.drift_slew_added_information,
            "identical candidates mean the drift/slew representation added no information"
        );
    } else {
        // Do not force equality: the actual difference is the result.
        assert_ne!(
            comparison.d_candidate, comparison.e_candidate,
            "`same_candidate` is false exactly when the candidates differ"
        );
        assert_eq!(
            comparison.drift_slew_added_information,
            comparison.e_candidate.is_some(),
            "a difference is recorded as information only when E retrieved something"
        );
    }

    // The retrieval is a candidate, never an acceptance: the type has no
    // acceptance field and the progress classification is an inference.
    assert_eq!(run.steps.len(), 3);
    assert_eq!(run.drift.len(), run.steps.len());
}

// 6. No step is accepted and a coarse zero never counts.
#[test]
fn no_step_is_accepted_and_no_coarse_zero_counts() {
    let (inner, outer) = decoded_chain();
    let flat = madd_flat_residual(&outer, &inner).expect("the flat residual is built");
    let (plan, context) = madd_coarsening(&outer, &inner).expect("the carry pair is grouped");
    let result = coarsen(flat.relation(), &plan, &context).expect("the residual coarsens");

    // The coarsening result refuses to be closure evidence, everywhere.
    assert!(
        !result.is_evidence_of_closure(),
        "a coarsening result is never evidence of closure"
    );
    assert!(
        !result.coarse_is_zero(),
        "the real coarse residual is `W*C - B*W*C'`, not zero"
    );
    assert!(
        result.detail.is_zero(),
        "the exact grouping leaves no detail, so this is not the dangerous shape"
    );

    // `disqualify_on_coarse_zero` is unaffected: the empty set is fine and the
    // real five-configuration run is fine.
    disqualify_on_coarse_zero(&[]).expect("no candidates means no coarse-zero disqualification");
    let results = run_madd_experiment(&outer, &inner, &SearchBudget::new(MADD_HISTORY_BUDGET));
    disqualify_on_coarse_zero(&results)
        .expect("the real five-configuration run contains no coarse-zero candidate");

    // A candidate over a coarse-zero residual with surviving detail is still
    // rejected, unchanged by this cycle.
    let mut detail = LinearEquation::zero();
    detail.add_term(Quantity::value("witness"), BasePoly::constant(1));
    let bad = ConfigurationResult {
        configuration: Configuration::AFlat,
        outcome: ConfigurationOutcome::Candidate {
            description: "injected: coarse zero with surviving detail".to_string(),
        },
        budget: 1,
        atoms: 0,
        providers: 0,
        monomials: 0,
        human_interventions: 0,
        peak_memory_kb: None,
        coarse: ExactResidual::new(LinearEquation::zero()),
        detail: ExactResidual::new(detail),
    };
    assert!(
        disqualify_on_coarse_zero(&[bad]).is_err(),
        "a candidate over a coarse-zero residual with non-zero detail is disqualified"
    );
}

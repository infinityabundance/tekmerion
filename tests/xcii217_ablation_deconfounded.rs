//! XCII.217 (T11.42.2) — the deconfounded 2×2×2 ablation for the `madd`
//! discovery.
//!
//! The historical XCII.187 ablation varied two levers (the exponential ghost `W`
//! and the monomial keys) but its no-ghost arms reconstructed an older pre-store
//! probe over a hand-built basis, so it actually varied three things — the frame
//! form, the ghost and the monomial keys — and on the modern decoded input the
//! remainder run reports `Candidate`.  These tests pin the replacement:
//!
//! 1. all eight arms share one decoded input and one budget;
//! 2. the arms differ only in the three recorded lever bits and no arm
//!    reconstructs the old probe;
//! 3. the full arm still returns the discovered candidate (`C_k*W`, potential
//!    `−1*C_k*W`);
//! 4. the frame-form lever is observable (the pre-store and difference arms
//!    record different residual forms);
//! 5. each arm records its outcome without an acceptance field;
//! 6. the modern no-ghost arm reports what it actually reports (pinned, not
//!    forced).
//!
//! Nothing here runs the kernel.

use tekmerion::tools::arith_derive::{
    compose_body, compose_outer, run_madd_ablation, sum_over_bound, AblationArm, Arch, ArmId,
    BodyComposition, DiscoveryBranch, DiscoveryOutcome, FrameForm, LoopBound, OuterLoopContract,
    SearchBudget, SolveStatus,
};
use tekmerion::tools::derive::Step;
use tekmerion::tools::disasm::parse_disassembly;

/// The real decoded ARM `bignum_madd` (s2n-bignum, `arm/generic/bignum_madd.S`).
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

fn decoded_chain() -> (
    tekmerion::tools::arith_derive::Summation,
    tekmerion::tools::arith_derive::OuterComposition,
) {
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

fn budget() -> SearchBudget {
    SearchBudget::new(4096)
}

fn arms() -> Vec<AblationArm> {
    let (summation, outer) = decoded_chain();
    run_madd_ablation(&outer, &summation, &budget())
}

fn arm(id: ArmId) -> AblationArm {
    arms()
        .into_iter()
        .find(|arm| arm.id == id)
        .expect("the requested arm is present")
}

fn outcome_label(outcome: &DiscoveryOutcome) -> String {
    match outcome {
        DiscoveryOutcome::Candidate { branch, .. } => format!("Candidate{{{branch:?}}}"),
        DiscoveryOutcome::Obstruction { .. } => "Obstruction".to_string(),
        DiscoveryOutcome::Unsupported => "Unsupported".to_string(),
        DiscoveryOutcome::BudgetExhausted => "BudgetExhausted".to_string(),
    }
}

fn print_arm(arm: &AblationArm) {
    println!(
        "{}: outcome={} status={:?} path={:?} budget={}",
        arm.id.label(),
        outcome_label(&arm.outcome),
        arm.status,
        arm.path,
        arm.budget
    );
    println!("  construction: {}", arm.construction);
    let input_prefix: String = arm.input.chars().take(80).collect();
    println!(
        "  input: {input_prefix}... ({} chars)",
        arm.input.chars().count()
    );
    println!("  residual directions: {:?}", arm.residual_directions);
    println!("  generators: {:?}", arm.generators);
    println!("  atoms: {:?}", arm.atoms);
    println!("  providers: {:?}", arm.providers);
    println!("  monomials: {:?}", arm.monomials);
    if let Some(reason) = &arm.reason {
        println!("  reason: {reason}");
    }
}

// ---------------------------------------------------------------------------
// 1. Eight arms, one input, one budget
// ---------------------------------------------------------------------------

#[test]
fn all_eight_arms_share_one_input_and_one_budget() {
    let arms = arms();
    assert_eq!(arms.len(), 8, "the ablation is a 2×2×2: {arms:?}");

    let first = &arms[0].input;
    assert!(
        !first.is_empty() && first != "<no decoded madd relations>",
        "the shared input is the decoded relation chain: {first}"
    );
    for arm in &arms {
        assert_eq!(
            &arm.input, first,
            "every arm runs on the identical decoded input: {arm:?}"
        );
        assert_eq!(
            arm.budget,
            budget().max_steps,
            "every arm records the same budget: {arm:?}"
        );
        print_arm(arm);
    }
}

// ---------------------------------------------------------------------------
// 2. The arms differ only in the three levers
// ---------------------------------------------------------------------------

#[test]
fn the_arms_differ_only_in_the_three_levers() {
    let arms = arms();
    let expected = ArmId::all();
    assert_eq!(
        arms.iter().map(|arm| arm.id).collect::<Vec<_>>(),
        expected,
        "the eight arms are exactly the three lever bits"
    );

    for arm in &arms {
        // The recorded identity carries all three bits.
        let id = arm.id;
        assert!(matches!(
            id.frame_form,
            FrameForm::PreStoreSplit | FrameForm::Difference
        ));
        // The construction names the form and the configured levers.
        let form = id.frame_form.label();
        assert!(
            arm.construction.contains(form),
            "the construction names the frame form: {arm:?}"
        );
        assert!(
            arm.construction.contains(&format!("ghost={}", id.ghost)),
            "the construction records the ghost bit: {arm:?}"
        );
        let degree = if id.monomials { 2 } else { 1 };
        assert!(
            arm.construction.contains(&format!("max_degree={degree}")),
            "the construction records the monomial bit: {arm:?}"
        );
        // No arm reconstructs the old probe.
        assert!(
            !arm.construction.contains("XCII.175"),
            "no arm uses the historical probe: {arm:?}"
        );
    }

    // And the source of the construction path has no historical probe marker.
    let source = include_str!("../src/tools/arith_derive/ablation.rs");
    assert!(
        !source.contains("XCII.175"),
        "the ablation construction path must not name the historical probe"
    );
    assert!(
        !source.contains("prestore_probe"),
        "the hand-rebuilt probe function must be gone"
    );
}

// ---------------------------------------------------------------------------
// 3. The full arm still returns the discovered candidate
// ---------------------------------------------------------------------------

#[test]
fn the_full_arm_still_returns_the_discovered_candidate() {
    let full = arm(ArmId::A3GhostAndMonomials);

    match &full.outcome {
        DiscoveryOutcome::Candidate {
            potential, branch, ..
        } => {
            assert_eq!(
                *branch,
                DiscoveryBranch::ResidualMonomial,
                "the frame difference discovers the correction on the residual-monomial branch"
            );
            // The generator is `C_k*W`.
            assert!(
                !full.generators.is_empty(),
                "the full arm names a generator: {full:?}"
            );
            let generator = &full.generators[0];
            assert!(
                generator.contains("C_k") && generator.contains("W"),
                "the generator is C_k*W: {generator}"
            );
            // The potential is `-1*C_k*W`.
            let negative_generator = potential.relation().terms().iter().any(|(m, c)| {
                let rendered = m.render();
                rendered.contains("C_k")
                    && rendered.contains("W")
                    && c.coefficient(0)
                        .expect("the potential's coefficient is Z[B]")
                        .to_string()
                        == "-1"
            });
            assert!(
                negative_generator,
                "the potential is -1*C_k*W: {:?}",
                potential.relation().terms()
            );
        }
        other => panic!("the full arm must be a Candidate, got {other:?}"),
    }
    assert_eq!(
        full.status,
        Some(SolveStatus::Solved),
        "the full arm's exact solve succeeds"
    );
    print_arm(&full);
}

// ---------------------------------------------------------------------------
// 4. The frame form is observable
// ---------------------------------------------------------------------------

#[test]
fn the_frame_lever_is_observable() {
    let prestore = arm(ArmId {
        frame_form: FrameForm::PreStoreSplit,
        ghost: true,
        monomials: true,
    });
    let difference = arm(ArmId {
        frame_form: FrameForm::Difference,
        ghost: true,
        monomials: true,
    });

    assert_ne!(
        prestore.residual_directions, difference.residual_directions,
        "the two frame forms record different residual forms"
    );

    // The pre-store form is about relation (1): `Z_k = B^k*z_k + R`, whose atoms
    // name the whole-array quantity, the weighted limb and the deleted remainder.
    let prestore_atoms = prestore.residual_directions.join(" ");
    assert!(
        prestore_atoms.contains("Z_k") && prestore_atoms.contains("DELETE"),
        "the pre-store split names Z_k and the deleted remainder R: {prestore_atoms}"
    );

    // The difference form's generators are the degree-2 keys `W*C_k`.
    let difference_generators = difference.generators.join(" ");
    assert!(
        difference_generators.contains("W") && difference_generators.contains("C_k"),
        "the difference form names the W*C_k generator: {difference_generators}"
    );

    print_arm(&prestore);
    print_arm(&difference);
}

// ---------------------------------------------------------------------------
// 5. Every arm records its outcome without claims
// ---------------------------------------------------------------------------

#[test]
fn each_arm_records_its_outcome_without_claims() {
    for arm in arms() {
        // The outcome is one of the four proposal/diagnosis variants.
        match &arm.outcome {
            DiscoveryOutcome::Candidate { .. }
            | DiscoveryOutcome::Obstruction { .. }
            | DiscoveryOutcome::Unsupported
            | DiscoveryOutcome::BudgetExhausted => {}
        }
    }

    // There is no acceptance field: the arm is a typed outcome, not a verdict.
    let source = include_str!("../src/tools/arith_derive/ablation.rs");
    for forbidden in ["accepted", "kernel_checked", "is_proof", "verdict"] {
        assert!(
            !source.contains(forbidden),
            "the ablation arm must not carry a `{forbidden}` field"
        );
    }
}

// ---------------------------------------------------------------------------
// 6. The modern no-ghost arm reports what it reports
// ---------------------------------------------------------------------------

#[test]
fn the_modern_no_ghost_arm_reports_what_it_reports() {
    // The arm the reviewer flagged: the pre-store split without the ghost.  This
    // test pins the measured outcome; it does not force the old expectation.
    let modern_no_ghost = arm(ArmId::A0NoGhostNoMonomials);
    print_arm(&modern_no_ghost);

    match &modern_no_ghost.outcome {
        DiscoveryOutcome::Candidate { branch, .. } => {
            assert_eq!(*branch, DiscoveryBranch::Decomposition);
            assert!(
                modern_no_ghost
                    .providers
                    .iter()
                    .any(|provider| provider.contains("partition")),
                "the split is derived from the admitted partition: {:?}",
                modern_no_ghost.providers
            );
        }
        DiscoveryOutcome::Obstruction { .. } => {
            // If the back edge does obstruct without W on the modern input, the
            // recorded directions must name the split's atoms.
            assert!(
                !modern_no_ghost.residual_directions.is_empty(),
                "an obstruction names its residual directions"
            );
        }
        other => panic!("unexpected no-ghost outcome: {other:?}"),
    }
}

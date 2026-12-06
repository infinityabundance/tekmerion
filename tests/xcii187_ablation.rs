//! XCII.187 — the equal-budget ablation for the residual-directed `madd`
//! discovery (T11.40.9.3), and one ghost per memory-index expression
//! (T11.40.10.1).
//!
//! XCII.217 (T11.42.2) deconfounded the ablation into a 2×2×2: the arms now
//! vary the frame form, the exponential ghost `W` and the monomial keys, all on
//! the same modern decoded input.  Two assertions below that pinned the old,
//! confounded no-ghost arms are updated to the measured modern result (the
//! pre-store split is derived, not obstructed); the rest of the suite is
//! unchanged and still passes.  See `research/receipts/xcii217-ablation.md`.
//!
//! These tests run the **real** decoded ARM `bignum_madd` chain.  The ablation
//! flips the three representation levers independently at one shared
//! [`SearchBudget`], and records each arm's outcome, solver status/path,
//! residual directions and generators.  Nothing is hand-supplied: the outcome
//! comes from the engine, and the test prints what it actually got.

use tekmerion::tools::arith_derive::{
    compose_body, compose_outer, madd_frame, plan_memory_index_ghosts, run_madd_ablation,
    sum_over_bound, Arch, ArmId, BodyComposition, DiscoveryBranch, DiscoveryConfig,
    DiscoveryOutcome, LoopBound, OuterLoopContract, SearchBudget,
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

fn print_arm(arm: &tekmerion::tools::arith_derive::AblationArm) {
    println!(
        "{:?}: outcome={:?} status={:?} path={:?} budget={}",
        arm.id, arm.outcome, arm.status, arm.path, arm.budget
    );
    println!("  residual directions: {:?}", arm.residual_directions);
    println!("  generators: {:?}", arm.generators);
    if let Some(reason) = &arm.reason {
        println!("  reason: {reason}");
    }
}

// ---------------------------------------------------------------------------
// 1. Eight arms, one shared budget
// ---------------------------------------------------------------------------

#[test]
fn the_ablation_has_eight_arms_at_equal_budget() {
    let (summation, outer) = decoded_chain();
    let budget = budget();
    let arms = run_madd_ablation(&outer, &summation, &budget);

    assert_eq!(arms.len(), 8, "the ablation is a 2×2×2: {arms:?}");
    assert_eq!(
        arms.iter().map(|arm| arm.id).collect::<Vec<_>>(),
        ArmId::all(),
        "the arms are the eight three-bit combinations in pre-registered order"
    );
    for arm in &arms {
        assert_eq!(
            arm.budget, budget.max_steps,
            "every arm records the same budget: {arm:?}"
        );
    }
    for arm in &arms {
        print_arm(arm);
    }
}

// ---------------------------------------------------------------------------
// 2. The full configuration finds the candidate
// ---------------------------------------------------------------------------

#[test]
fn the_full_configuration_finds_the_candidate() {
    let (summation, outer) = decoded_chain();
    let arms = run_madd_ablation(&outer, &summation, &budget());
    let a3 = arms
        .iter()
        .find(|arm| arm.id == ArmId::A3GhostAndMonomials)
        .expect("A3 is present");

    match &a3.outcome {
        DiscoveryOutcome::Candidate { branch, .. } => {
            assert_eq!(
                *branch,
                DiscoveryBranch::ResidualMonomial,
                "the frame difference discovers the correction on the residual-monomial branch"
            );
        }
        other => panic!("A3 (ghost + monomials) must be a Candidate, got {other:?}"),
    }
    assert_eq!(
        a3.status,
        Some(tekmerion::tools::arith_derive::SolveStatus::Solved),
        "A3's exact solve succeeds"
    );
    assert!(!a3.generators.is_empty(), "A3 names a generator: {a3:?}");
    print_arm(a3);
}

// ---------------------------------------------------------------------------
// 3. The modern no-ghost pre-store split is derived, not obstructed
// ---------------------------------------------------------------------------

#[test]
fn the_modern_no_ghost_pre_store_split_is_derived() {
    let (summation, outer) = decoded_chain();
    let arms = run_madd_ablation(&outer, &summation, &budget());
    let a0 = arms
        .iter()
        .find(|arm| arm.id == ArmId::A0NoGhostNoMonomials)
        .expect("A0 is present");

    // XCII.217: on the modern decoded input the pre-store split `Z_k = B^k*z_k +
    // R` is *derived* from the admitted partition and decode, even without `W`.
    // The old XCII.175 probe obstructed only because it withheld those facts.
    match &a0.outcome {
        DiscoveryOutcome::Candidate { branch, .. } => {
            assert_eq!(
                *branch,
                DiscoveryBranch::Decomposition,
                "the split is a decomposition, not a correction"
            );
            assert!(
                a0.providers.iter().any(|p| p.contains("partition")),
                "the split is derived from the admitted partition: {:?}",
                a0.providers
            );
        }
        other => panic!("the modern no-ghost pre-store split must be derived, got {other:?}"),
    }

    // The split still names the same three atoms; they are now supplied rather
    // than missing.
    let directions = &a0.residual_directions;
    assert!(
        directions.iter().any(|direction| direction == "Z_k"),
        "the split names Z_k: {directions:?}"
    );
    assert!(
        directions
            .iter()
            .any(|direction| direction.contains("2 EXP (64 * x9)") && direction.contains("x1[x9]")),
        "the split names the weighted atom B^k*z_k: {directions:?}"
    );
    assert!(
        directions
            .iter()
            .any(|direction| direction.contains("DELETE")),
        "the split names the complement R (the deleted positional sum): {directions:?}"
    );
    print_arm(a0);
}

// ---------------------------------------------------------------------------
// 4. Degree one admits no degree-two monomial
// ---------------------------------------------------------------------------

#[test]
fn degree_one_admits_no_degree_two_monomial() {
    let (summation, outer) = decoded_chain();
    let (system, target) = madd_frame(&outer, &summation).expect("the madd frame is built");

    let full = system.discover_with(&target, &budget(), DiscoveryConfig::full());
    assert!(
        matches!(full.outcome, DiscoveryOutcome::Candidate { .. }),
        "the degree-2 configuration finds a candidate: {:?}",
        full.outcome
    );

    let degree_one = DiscoveryConfig {
        exponential_ghost: true,
        max_degree: 1,
    };
    let restricted = system.discover_with(&target, &budget(), degree_one);
    match &restricted.outcome {
        DiscoveryOutcome::Unsupported => {}
        other => panic!("max_degree = 1 must be Unsupported, not projected, got {other:?}"),
    }
    let reason = restricted
        .reason
        .as_deref()
        .expect("the degree refusal records its reason");
    assert!(
        reason.contains("max_degree = 1") && reason.contains("degree-2"),
        "the reason names the restriction and the offending degree: {reason}"
    );
    let directions: Vec<String> = restricted
        .residual
        .terms()
        .iter()
        .map(|(monomial, _)| monomial.render())
        .collect();
    println!(
        "max_degree = 1: outcome={:?} reason={reason} residual directions={directions:?}",
        restricted.outcome
    );
}

// ---------------------------------------------------------------------------
// 5. One ghost per memory-index expression, not per loop counter
// ---------------------------------------------------------------------------

#[test]
fn one_ghost_per_memory_index_expression() {
    let plan = plan_memory_index_ghosts(&["i+j".to_string()], "i");

    assert_eq!(
        plan.len(),
        1,
        "z[i+j] yields exactly one ghost, not one per counter: {plan:?}"
    );
    assert_eq!(plan[0].index_expression, "i+j");
    assert_eq!(plan[0].ghost.index(), "i+j");
    assert!(
        plan[0].resets_at_outer_step,
        "the i+j ghost resets at each outer step, holding degree 2"
    );
    assert!(
        !plan.iter().any(|ghost| ghost.index_expression == "i")
            && !plan.iter().any(|ghost| ghost.index_expression == "j"),
        "the expression is not split into i and j"
    );

    // Duplicate expressions stay one ghost; the pure outer counter is carried.
    let deduped = plan_memory_index_ghosts(
        &["i+j".to_string(), "i+j".to_string(), "i".to_string()],
        "i",
    );
    assert_eq!(deduped.len(), 2, "distinct expressions: i+j, i");
    let outer = deduped
        .iter()
        .find(|ghost| ghost.index_expression == "i")
        .expect("the outer-counter ghost is planned");
    assert!(
        !outer.resets_at_outer_step,
        "the pure outer-counter ghost carries across outer steps"
    );
    println!("memory-index plan: {plan:?}");
}

// ---------------------------------------------------------------------------
// 6. The default behaviour is unchanged
// ---------------------------------------------------------------------------

#[test]
fn the_default_behaviour_is_unchanged() {
    let (summation, outer) = decoded_chain();
    let (system, target) = madd_frame(&outer, &summation).expect("the madd frame is built");

    let default = system.discover(&target, &budget());
    let explicit = system.discover_with(&target, &budget(), DiscoveryConfig::full());
    assert_eq!(
        default, explicit,
        "discover is exactly discover_with(full); the default is unchanged"
    );
    assert!(
        matches!(default.outcome, DiscoveryOutcome::Candidate { .. }),
        "the madd input still yields the candidate"
    );
}

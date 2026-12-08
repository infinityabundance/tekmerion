//! XCII.231 (T11.43.2) — the target-aligned ablation.
//!
//! XCII.217 deconfounded the 2×2×2 but left the arms answering different
//! relations: the four pre-store arms answered the remainder split
//! `Z_k = B^k*z_k + R` and the full difference arm answered the carry potential
//! `C_k*W`.  These tests pin the aligned experiment: **all eight arms are asked
//! the same outer back-edge conservation relation**, and each reports whether it
//! yields a certificate for *that* relation.
//!
//! 1. all eight arms record the identical target (`same_as`);
//! 2. the target is the conservation shape (`Z_k − S_k`), not the remainder split;
//! 3. each arm reports its stance and whether it yields a certificate;
//! 4. the full arm yields a certificate (the actual branch is recorded);
//! 5. an arm whose natural outcome is a remainder-split decomposition is reported
//!    as *not the target*, never counted as a certificate;
//! 6. the table is deterministic.
//!
//! Nothing here runs the kernel; a `Candidate` is a proposal.

use tekmerion::tools::arith_derive::{
    back_edge_conservation, back_edge_conservation_rendering, compose_body, compose_outer,
    run_madd_ablation, run_madd_ablation_aligned, sum_over_bound, AblationArm, Arch,
    BodyComposition, DiscoveryBranch, DiscoveryOutcome, LoopBound, OuterLoopContract, SearchBudget,
    TargetStance,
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

fn aligned() -> Vec<AblationArm> {
    let (summation, outer) = decoded_chain();
    run_madd_ablation_aligned(&outer, &summation, &budget())
}

fn natural() -> Vec<AblationArm> {
    let (summation, outer) = decoded_chain();
    run_madd_ablation(&outer, &summation, &budget())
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
        "{}: outcome={} stance={} yields_certificate={} status={:?} path={:?} budget={}",
        arm.id.label(),
        outcome_label(&arm.outcome),
        arm.stance.label(),
        arm.yields_certificate,
        arm.status,
        arm.path,
        arm.budget
    );
    println!("  target: {}", arm.target_rendered);
    println!("  residual directions: {:?}", arm.residual_directions);
    println!("  generators: {:?}", arm.generators);
    println!("  atoms: {:?}", arm.atoms);
    println!("  providers: {:?}", arm.providers);
    println!("  monomials: {:?}", arm.monomials);
    println!(
        "  counts: atoms={} providers={} monomials={}",
        arm.atom_count(),
        arm.provider_count(),
        arm.monomial_count()
    );
    if let Some(certificate) = &arm.certificate {
        println!(
            "  certificate (invariant): {:?}",
            certificate
                .terms()
                .iter()
                .map(|(monomial, coefficient)| (
                    monomial.render(),
                    coefficient
                        .coefficient(0)
                        .expect("the certificate coefficient is Z[B]")
                        .to_string()
                ))
                .collect::<Vec<_>>()
        );
    }
    if let Some(reason) = &arm.reason {
        println!("  reason: {reason}");
    }
}

fn arm(arms: &[AblationArm], id: tekmerion::tools::arith_derive::ArmId) -> AblationArm {
    arms.iter()
        .find(|arm| arm.id == id)
        .cloned()
        .expect("the requested arm is present")
}

// ---------------------------------------------------------------------------
// 1. All eight arms share the target
// ---------------------------------------------------------------------------

#[test]
fn all_eight_arms_share_the_target() {
    let arms = aligned();
    assert_eq!(arms.len(), 8, "the ablation is a 2×2×2");

    let shared = back_edge_conservation();
    for arm in &arms {
        assert!(
            arm.target.same_as(&shared),
            "every arm records the identical target: {} says {}",
            arm.id.label(),
            arm.target_rendered
        );
        assert_eq!(
            arm.target_rendered,
            tekmerion::tools::arith_derive::render_relation(&shared, &[]),
            "the recorded rendering is the canonical rendering"
        );
    }
    // The natural runner records the same target on every arm too.
    for arm in natural() {
        assert!(
            arm.target.same_as(&shared),
            "the natural runner also records the shared target: {}",
            arm.id.label()
        );
    }
}

// ---------------------------------------------------------------------------
// 2. The target is the back-edge conservation, not the remainder split
// ---------------------------------------------------------------------------

#[test]
fn the_target_is_the_back_edge_conservation() {
    let target = back_edge_conservation();
    let rendered: Vec<String> = target
        .terms()
        .iter()
        .map(|(monomial, _)| monomial.render())
        .collect();

    // The conservation shape names the whole-array quantity and the weighted sum.
    assert!(
        rendered.iter().any(|atom| atom == "Z_k"),
        "the target names the whole-array quantity: {rendered:?}"
    );
    assert!(
        rendered.iter().any(|atom| atom == "S_k"),
        "the target names the weighted sum: {rendered:?}"
    );

    // It is not relation (1): no positional weighted atom, no deleted complement.
    let joined = rendered.join(" ");
    assert!(
        !joined.contains("2 EXP"),
        "the target must not name the positional weighted atom B^k*z_k: {joined}"
    );
    assert!(
        !joined.contains("DELETE"),
        "the target must not name the deleted complement R: {joined}"
    );

    // The post-state form the experiment states explicitly.
    assert_eq!(
        back_edge_conservation_rendering(),
        "Z' + B^(i+1)*C' = c + S'"
    );

    // The remainder split really is a different support, so the check is sharp.
    let remainder_split: Vec<String> = aligned()
        .into_iter()
        .find(|arm| matches!(arm.outcome, DiscoveryOutcome::Obstruction { .. }))
        .map(|arm| arm.residual_directions)
        .unwrap_or_default();
    assert!(
        !remainder_split.is_empty(),
        "at least one aligned arm records its residual"
    );
    println!("conservation target: {rendered:?}");
}

// ---------------------------------------------------------------------------
// 3. Each arm reports whether it yields a certificate for the target
// ---------------------------------------------------------------------------

#[test]
fn each_arm_reports_whether_it_yields_a_certificate_for_the_target() {
    let arms = aligned();
    assert_eq!(arms.len(), 8);
    for arm in &arms {
        // The stance and the boolean agree, and are one of the three outcomes.
        match arm.stance {
            TargetStance::CertificateOfTarget => {
                assert!(
                    arm.yields_certificate,
                    "a certificate stance must say so: {arm:?}"
                );
                assert!(
                    arm.certificate.is_some(),
                    "a certificate stance records the invariant: {arm:?}"
                );
            }
            TargetStance::NoCertificate | TargetStance::NotTheTarget => {
                assert!(
                    !arm.yields_certificate,
                    "a non-certificate stance must say so: {arm:?}"
                );
            }
        }
        // The target identity is always present.
        assert!(arm.target.same_as(&back_edge_conservation()));
        print_arm(arm);
    }
}

// ---------------------------------------------------------------------------
// 4. The full arm yields a certificate (the actual branch is recorded)
// ---------------------------------------------------------------------------

#[test]
fn the_full_arm_yields_a_certificate() {
    let arms = aligned();
    let full = arm(
        &arms,
        tekmerion::tools::arith_derive::ArmId::A3GhostAndMonomials,
    );

    assert!(
        full.yields_certificate,
        "the full arm (difference + ghost + degree 2) yields a certificate for the target"
    );
    assert_eq!(full.stance, TargetStance::CertificateOfTarget);

    // Record the actual branch, not an expectation.
    match &full.outcome {
        DiscoveryOutcome::Candidate { branch, .. } => {
            println!("full arm branch: {branch:?}");
            assert_eq!(
                *branch,
                DiscoveryBranch::ResidualMonomial,
                "the frame difference discovers the correction on the residual-monomial branch"
            );
        }
        other => panic!("the full arm must be a Candidate, got {other:?}"),
    }

    // The certificate is the invariant `Z + W*C - S`, with `D_T I = 0`.
    let certificate = full
        .certificate
        .as_ref()
        .expect("the full arm records its certificate");
    let terms: Vec<(String, String)> = certificate
        .terms()
        .iter()
        .map(|(monomial, coefficient)| {
            (
                monomial.render(),
                coefficient
                    .coefficient(0)
                    .expect("the certificate coefficient is Z[B]")
                    .to_string(),
            )
        })
        .collect();
    println!("full arm certificate terms: {terms:?}");
    assert!(
        terms
            .iter()
            .any(|(monomial, coefficient)| { monomial == "Z_k" && coefficient == "1" }),
        "the invariant contains +Z_k: {terms:?}"
    );
    assert!(
        terms
            .iter()
            .any(|(monomial, coefficient)| { monomial == "S_k" && coefficient == "-1" }),
        "the invariant contains -S_k: {terms:?}"
    );
    assert!(
        terms.iter().any(|(monomial, coefficient)| {
            monomial.contains("C_k") && monomial.contains("W") && coefficient == "1"
        }),
        "the invariant contains +C_k*W: {terms:?}"
    );
}

// ---------------------------------------------------------------------------
// 5. No arm answers a different question
// ---------------------------------------------------------------------------

#[test]
fn no_arm_answers_a_different_question() {
    // The pre-store representation's natural outcome is the remainder split.  It
    // is recorded, but flagged as not the target and never counted.
    let natural_arms = natural();
    let mut saw_remainder_split = false;
    for arm in &natural_arms {
        if let DiscoveryOutcome::Candidate { branch, .. } = &arm.outcome {
            if *branch == DiscoveryBranch::Decomposition {
                saw_remainder_split = true;
                assert_eq!(
                    arm.stance,
                    TargetStance::NotTheTarget,
                    "a remainder-split decomposition is not an answer to the target: {}",
                    arm.id.label()
                );
                assert!(
                    !arm.yields_certificate,
                    "a remainder split is never counted as a certificate: {}",
                    arm.id.label()
                );
                // It names the split's atoms, not the conservation `S_k`.
                let atoms = arm.residual_directions.join(" ");
                assert!(
                    atoms.contains("DELETE") && atoms.contains("Z_k"),
                    "the different question is the remainder split: {atoms}"
                );
            }
        }
    }
    assert!(
        saw_remainder_split,
        "the pre-store arms record the remainder split they would answer instead"
    );

    // In the aligned run, no arm's outcome is a remainder-split decomposition;
    // every arm either yields a certificate or reports that it has none.
    for arm in aligned() {
        if let DiscoveryOutcome::Candidate { branch, .. } = &arm.outcome {
            assert_ne!(
                *branch,
                DiscoveryBranch::Decomposition,
                "the aligned run does not answer the remainder split as the target: {}",
                arm.id.label()
            );
        }
        assert_ne!(
            arm.stance,
            TargetStance::NotTheTarget,
            "the aligned arms are all asked the target: {}",
            arm.id.label()
        );
    }
}

// ---------------------------------------------------------------------------
// 6. The table is deterministic
// ---------------------------------------------------------------------------

#[test]
fn the_table_is_deterministic() {
    let first = aligned();
    let second = aligned();
    assert_eq!(first, second, "the aligned table is deterministic");

    for pair in first.iter().zip(&second) {
        println!(
            "{}: {} yields_certificate={}",
            pair.0.id.label(),
            outcome_label(&pair.0.outcome),
            pair.0.yields_certificate
        );
    }
}

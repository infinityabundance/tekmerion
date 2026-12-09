//! T11.62.1 — the certified range-aware arithmetic composition engine.
//!
//! These tests exercise the four focused cases the task names:
//!
//! 1. a decoded digit bound (`x < B` from a one-limb operand width);
//! 2. a carry bound derived from a conservation identity (`c <= y`);
//! 3. a bound that is not implied by the facts (refused with its exact goal);
//! 4. the Go generic `c <= y` example together with `c < B`;
//!
//! and the four blocked instantiations: Go generic, Go ADX, x86 `madd` and
//! Montgomery.

use tekmerion::tools::arith_derive::{
    derive_range_bound, go_adx_bounds, go_adx_bounds_without_conservation, go_generic_bounds,
    montgomery_top_carry, x86_madd_bounds, CertificateState, ConservationIdentity,
    EngineBound as RangeBound, EngineRangeObligation as RangeObligation, EngineRefusal, ExactInt,
    Poly, Quantity, RangeAnswer, RangeCertificate, RangeEngine, RangeSubject, RefusalKind,
};

fn subject(executable: &str, region: &str, state: &str) -> RangeSubject {
    RangeSubject::new(executable, region, state)
}

fn close_twice(engine: &mut RangeEngine, obligation: &RangeObligation) -> RangeAnswer {
    let mut obligation = obligation.clone();
    engine.close(&mut obligation)
}

#[test]
fn a_decoded_one_limb_operand_is_below_the_base() {
    let mut engine = RangeEngine::new(64);
    let x = engine.declare_width("x", 1);
    let mut obligation = RangeObligation::decoded_width(
        subject("test:engine", "block", "entry"),
        Quantity::value("x"),
        x,
        1,
        RangeBound::LessThanBasePower(1),
    );

    match engine.close(&mut obligation) {
        RangeAnswer::Certified(RangeCertificate::Arith { derived, goal, .. }) => {
            assert_eq!(
                derived.constant_value(),
                Some(engine.base().sub(&ExactInt::one())),
                "the decoded width supplies the B-1 bound"
            );
            assert!(
                goal.contains('<'),
                "the goal names the strict bound: {goal}"
            );
        }
        other => panic!("a decoded one-limb width must close: {other:?}"),
    }
    assert!(matches!(
        obligation.certificate,
        CertificateState::Closed(RangeCertificate::Arith { .. })
    ));
}

#[test]
fn a_decoded_two_limb_operand_is_below_b_squared() {
    let mut engine = RangeEngine::new(64);
    let x = engine.declare_width("x", 2);
    let obligation = RangeObligation::decoded_width(
        subject("test:engine", "block", "entry"),
        Quantity::value("x"),
        x,
        2,
        RangeBound::LessThanBasePower(2),
    );
    let answer = derive_range_bound(&engine, &obligation);
    assert!(
        matches!(
            answer,
            RangeAnswer::Certified(RangeCertificate::Arith { .. })
        ),
        "a two-limb width is < B^2: {answer:?}"
    );
}

#[test]
fn the_go_generic_carry_is_at_most_the_multiplier() {
    let mut go = go_generic_bounds(64);
    let answer = close_twice(&mut go.engine, &go.carry_at_most_y);

    match answer {
        RangeAnswer::Certified(RangeCertificate::KernelLemma {
            lemma,
            derived,
            goal,
            ..
        }) => {
            assert_eq!(lemma, "GO_GENERIC_CARRY_BOUND");
            assert_eq!(derived, Poly::symbol(go.symbols.y));
            assert!(
                goal.contains("r_i") && goal.contains("c_i"),
                "the goal names the decoded conservation: {goal}"
            );
        }
        other => panic!("the Go carry bound must close: {other:?}"),
    }
}

#[test]
fn the_go_generic_sum_stays_inside_two_limbs() {
    let mut go = go_generic_bounds(64);
    let sum = close_twice(&mut go.engine, &go.sum);
    let within = close_twice(&mut go.engine, &go.within_two_limbs);
    let carry = close_twice(&mut go.engine, &go.carry_below_base);

    match sum {
        RangeAnswer::Certified(RangeCertificate::KernelLemma { lemma, derived, .. }) => {
            assert_eq!(lemma, "GO_GENERIC_LIMB_BOUND");
            // B*(y+1)-1 = B*y + (B-1), with `y` kept symbolic.
            let expected = Poly::constant(go.engine.base().sub(&ExactInt::one()))
                .add(&Poly::symbol(go.symbols.y).scale(&go.engine.base()));
            assert_eq!(derived, expected);
        }
        other => panic!("the Go per-limb sum must close: {other:?}"),
    }
    assert!(
        matches!(within, RangeAnswer::Certified(_)),
        "the Go sum fits B^2: {within:?}"
    );
    assert!(
        matches!(
            carry,
            RangeAnswer::Certified(RangeCertificate::KernelLemma { .. })
        ),
        "no third limb: {carry:?}"
    );
}

#[test]
fn the_x86_madd_top_carry_is_zero() {
    let mut madd = x86_madd_bounds(64);
    let base = madd.engine.base();
    let two = base.mul(&base);
    // B^3 - 2*B^2 + 4*B - 3.
    let expected = two
        .mul(&base)
        .sub(&two.mul(&ExactInt::from_i64(2)))
        .add(&base.mul(&ExactInt::from_i64(4)))
        .sub(&ExactInt::from_i64(3));
    assert_eq!(madd.accumulator_bound.constant_value(), Some(expected));

    let answer = close_twice(&mut madd.engine, &madd.c4_zero);
    match answer {
        RangeAnswer::Certified(RangeCertificate::RadixFold { derived, .. }) => {
            assert_eq!(derived.constant_value(), Some(ExactInt::zero()));
        }
        other => panic!("c4 must be zero: {other:?}"),
    }
}

/// The exact goal and certificate the range engine reports for the per-step
/// `c4 = 0` conjunct, so a kernel script can cite it verbatim.  Run with
/// `--nocapture` to print the goal.
#[test]
fn the_x86_madd_top_carry_reports_its_exact_goal() {
    let mut madd = x86_madd_bounds(64);
    let answer = close_twice(&mut madd.engine, &madd.c4_zero);
    match answer {
        RangeAnswer::Certified(RangeCertificate::RadixFold {
            corollary,
            derived,
            goal,
            ..
        }) => {
            println!("X86_MADD_C4_COROLLARY={corollary}");
            println!("X86_MADD_C4_DERIVED={:?}", derived.constant_value());
            println!("X86_MADD_C4_GOAL={goal}");
            assert_eq!(corollary, "RADIX_FOLD_BOUNDED");
            assert!(goal.contains("c4 <= 0"), "goal names c4 <= 0: {goal}");
            assert!(
                goal.contains("c4") && goal.contains("low_three_words"),
                "goal states the conservation identity: {goal}"
            );
        }
        other => panic!("c4 must be zero: {other:?}"),
    }
}

#[test]
fn the_adx_carry_is_derived_from_the_adx_conservation() {
    let mut adx = go_adx_bounds(64);
    let answer = close_twice(&mut adx.engine, &adx.carry_at_most_y);
    match answer {
        RangeAnswer::Certified(RangeCertificate::RadixFold { derived, goal, .. }) => {
            println!("ADX_CARRY_DERIVED={:?}", derived);
            println!("ADX_CARRY_GOAL={goal}");
            assert_eq!(
                derived,
                Poly::symbol(adx.symbols.multiplier),
                "the ADX carry is at most the multiplier"
            );
            assert!(
                goal.contains("ADX execution") && goal.contains("c_16"),
                "the goal names the ADX-based conservation: {goal}"
            );
        }
        other => panic!("c_16 <= y must close from the ADX conservation: {other:?}"),
    }
    let below = close_twice(&mut adx.engine, &adx.carry_below_base);
    assert!(
        matches!(
            below,
            RangeAnswer::Certified(RangeCertificate::RadixFold { .. })
        ),
        "c_16 < B follows from the same conservation: {below:?}"
    );
}

#[test]
fn the_go_adx_final_flags_are_zero_from_the_adx_conservation() {
    let mut adx = go_adx_bounds(64);
    let cf = close_twice(&mut adx.engine, &adx.cf_zero);
    let of = close_twice(&mut adx.engine, &adx.of_zero);
    assert!(
        matches!(
            cf,
            RangeAnswer::Certified(RangeCertificate::RadixFold { .. })
        ),
        "CF@19 = 0 must close from the ADX-derived c_16 < B: {cf:?}"
    );
    assert!(
        matches!(
            of,
            RangeAnswer::Certified(RangeCertificate::RadixFold { .. })
        ),
        "OF@19 = 0 must close from the ADX-derived c_16 < B: {of:?}"
    );
}

#[test]
fn removing_the_adx_conservation_refuses_the_carry_and_flags() {
    // The negative control: the ADX execution's own conservation is gone.  No
    // generic per-limb `c < B` fact exists for `c_16` to borrow, so the carry
    // bound is refused and both flags refuse.
    let mut adx = go_adx_bounds_without_conservation(64);
    match close_twice(&mut adx.engine, &adx.carry_at_most_y) {
        RangeAnswer::Refused(refusal) => {
            assert_eq!(refusal.kind, RefusalKind::MissingConservationPremise);
            assert!(
                refusal.detail.contains("ADX execution"),
                "the refusal names the missing ADX premise: {refusal:?}"
            );
        }
        other => panic!("without the ADX conservation c_16 <= y is not derivable: {other:?}"),
    }
    assert!(
        matches!(
            close_twice(&mut adx.engine, &adx.cf_zero),
            RangeAnswer::Refused(_)
        ),
        "CF@19 must be refused without the ADX conservation"
    );
    assert!(
        matches!(
            close_twice(&mut adx.engine, &adx.of_zero),
            RangeAnswer::Refused(_)
        ),
        "OF@19 must be refused without the ADX conservation"
    );
}

#[test]
fn a_certificate_for_one_subject_is_not_reused_for_another() {
    let mut engine = RangeEngine::new(64);
    let x = engine.declare_width("x", 1);

    let mut obligation_a = RangeObligation::decoded_width(
        subject("exe:a", "block", "entry"),
        Quantity::value("x"),
        x,
        1,
        RangeBound::LessThanBasePower(1),
    );
    let mut obligation_b = RangeObligation::decoded_width(
        subject("exe:b", "block", "entry"),
        Quantity::value("x"),
        x,
        1,
        RangeBound::LessThanBasePower(1),
    );

    // Same quantity and bound, different executable: distinct subjects.
    println!("SUBJECT_A_DIGEST={}", obligation_a.subject_digest());
    println!("SUBJECT_B_DIGEST={}", obligation_b.subject_digest());
    assert_ne!(
        obligation_a.subject_digest(),
        obligation_b.subject_digest(),
        "different executables are different subjects"
    );

    let certificate = match engine.close(&mut obligation_a) {
        RangeAnswer::Certified(certificate) => certificate,
        other => panic!("subject A must close: {other:?}"),
    };
    assert!(obligation_a.certificate_matches_subject());

    // Reusing subject A's certificate for subject B must be refused.
    match obligation_b.adopt_certificate(&engine, certificate.clone()) {
        Err(refusal) => assert!(
            matches!(refusal.kind, RefusalKind::SubjectMismatch { .. }),
            "the reuse is refused as a subject mismatch: {refusal:?}"
        ),
        Ok(()) => panic!("a certificate for subject A must not certify subject B"),
    }
    assert!(
        obligation_b.answer().is_none(),
        "subject B stays open after the refused reuse"
    );

    // The same certificate is accepted by the subject that minted it.
    obligation_a
        .adopt_certificate(&engine, certificate)
        .expect("a certificate is accepted by its own subject");
}

#[test]
fn the_premise_is_part_of_the_subject_digest() {
    let mut engine = RangeEngine::new(64);
    let x = engine.declare_width("x", 1);
    let mut by_first_premise = RangeObligation::arithmetic(
        subject("exe:a", "block", "entry"),
        Quantity::value("x"),
        Poly::symbol(x),
        RangeBound::LessThanBasePower(1),
        "premise one",
    );
    let by_second_premise = RangeObligation::arithmetic(
        subject("exe:a", "block", "entry"),
        Quantity::value("x"),
        Poly::symbol(x),
        RangeBound::LessThanBasePower(1),
        "premise two",
    );
    assert_ne!(
        by_first_premise.subject_digest(),
        by_second_premise.subject_digest(),
        "the premise is part of the subject/context digest"
    );

    let certificate = match engine.close(&mut by_first_premise) {
        RangeAnswer::Certified(certificate) => certificate,
        other => panic!("the bound must close: {other:?}"),
    };
    let mut by_second_premise = by_second_premise;
    assert!(
        matches!(
            by_second_premise.adopt_certificate(&engine, certificate),
            Err(EngineRefusal {
                kind: RefusalKind::SubjectMismatch { .. },
                ..
            })
        ),
        "a certificate minted under one premise must not certify another"
    );
}

#[test]
fn the_montgomery_top_carry_is_refused_with_its_exact_goal() {
    let mut mont = montgomery_top_carry(64);
    assert!(!mont.depends_on_inverse_precondition);
    let mut obligation = mont.top_carry.clone();
    let answer = mont.engine.close(&mut obligation);
    match answer {
        RangeAnswer::Refused(refusal) => {
            assert_eq!(refusal.kind, RefusalKind::MissingConservationPremise);
            assert!(
                refusal.exact_goal.contains("B*R*x14@2") && refusal.exact_goal.contains("x13@0"),
                "the exact top-carry goal is recorded: {refusal:?}"
            );
            assert!(
                refusal
                    .detail
                    .contains("destination-array loop-carried frame"),
                "the missing premise is named: {refusal:?}"
            );
        }
        other => panic!("the Montgomery top carry is not closed: {other:?}"),
    }
    assert!(matches!(
        obligation.certificate,
        CertificateState::Refused(EngineRefusal { .. })
    ));
}

#[test]
fn an_aggregate_conservation_carry_is_below_the_base() {
    // The task's form: `Z + X*y < B^(N+1) => c < B`, with `N = 2`.
    let mut engine = RangeEngine::new(64);
    let z = engine.declare_width("Z", 2);
    let x = engine.declare_width("X", 2);
    let y = engine.declare_width("y", 1);
    let c = engine.declare("c");
    let r = engine.declare_width("R", 2);
    let total = Poly::symbol(z).add(&Poly::symbol(x).mul(&Poly::symbol(y)));
    let identity = ConservationIdentity {
        statement: "R + B^2*c = Z + X*y".to_string(),
        window: 2,
        total,
        carry: Poly::symbol(c),
        residue: Poly::symbol(r),
        residue_nonnegative: true,
        total_upper: None,
        missing_premise: None,
        depends_on_inverse_precondition: false,
        lemma: None,
    };
    let obligation = RangeObligation::conservation(
        subject("test:engine", "loop", "carry"),
        Quantity::value("c"),
        identity,
        RangeBound::LessThanBasePower(1),
    );
    match engine.derive(&obligation) {
        RangeAnswer::Certified(RangeCertificate::RadixFold { derived, .. }) => {
            assert_eq!(
                derived.constant_value(),
                Some(engine.base().sub(&ExactInt::one())),
                "the aggregate carry is at most B-1"
            );
        }
        other => panic!("Z + X*y < B^3 must give c < B: {other:?}"),
    }
}

#[test]
fn a_product_outside_the_requested_bound_is_refused_with_its_goal() {
    let mut engine = RangeEngine::new(64);
    let x = engine.declare_width("x", 1);
    let y = engine.declare_width("y", 1);
    let expression = Poly::symbol(x).mul(&Poly::symbol(y));
    let obligation = RangeObligation::arithmetic(
        subject("test:engine", "product", "expression"),
        Quantity::value("x*y"),
        expression,
        RangeBound::AtMost(Poly::from_u128(64)),
        "x < B and y < B",
    );

    match derive_range_bound(&engine, &obligation) {
        RangeAnswer::Refused(refusal) => {
            assert_eq!(refusal.kind, RefusalKind::NotDerivable);
            assert!(
                refusal.exact_goal.contains("x*y")
                    && refusal.exact_goal.contains("derived upper bound"),
                "the refusal carries the exact goal: {refusal:?}"
            );
        }
        other => panic!("(B-1)^2 is not at most 64: {other:?}"),
    }
}

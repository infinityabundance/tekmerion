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
    derive_range_bound, go_adx_bounds, go_generic_bounds, montgomery_top_carry, x86_madd_bounds,
    CertificateState, ConservationIdentity, EngineBound as RangeBound,
    EngineRangeObligation as RangeObligation, EngineRefusal, ExactInt, Poly, Quantity, RangeAnswer,
    RangeCertificate, RangeEngine, RefusalKind,
};

fn close_twice(engine: &mut RangeEngine, obligation: &RangeObligation) -> RangeAnswer {
    let mut obligation = obligation.clone();
    engine.close(&mut obligation)
}

#[test]
fn a_decoded_one_limb_operand_is_below_the_base() {
    let mut engine = RangeEngine::new(64);
    let x = engine.declare_width("x", 1);
    let mut obligation = RangeObligation::decoded_width(
        Quantity::value("x"),
        x,
        1,
        RangeBound::LessThanBasePower(1),
    );

    match engine.close(&mut obligation) {
        RangeAnswer::Certified(RangeCertificate::Arith { derived, goal }) => {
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
fn the_go_adx_final_flags_are_zero_under_the_limb_bound() {
    let mut adx = go_adx_bounds(64);
    let cf = close_twice(&mut adx.engine, &adx.cf_zero);
    let of = close_twice(&mut adx.engine, &adx.of_zero);
    assert!(
        matches!(
            cf,
            RangeAnswer::Certified(RangeCertificate::RadixFold { .. })
        ),
        "CF@19 = 0: {cf:?}"
    );
    assert!(
        matches!(
            of,
            RangeAnswer::Certified(RangeCertificate::RadixFold { .. })
        ),
        "OF@19 = 0: {of:?}"
    );
}

#[test]
fn the_adx_flags_do_not_close_without_the_limb_bound_on_the_closing_carry() {
    let mut adx = go_adx_bounds(64);
    // Remove the exact premise: let the closing carry be as large as the
    // per-operand bounds alone permit (hi <= B-1, CF + OF <= 2 => B+1).
    let base = adx.engine.base();
    adx.engine.assume_upper(
        adx.symbols.closing_carry,
        Poly::constant(base.add(&ExactInt::one())),
    );
    let answer = close_twice(&mut adx.engine, &adx.cf_zero);
    match answer {
        RangeAnswer::Refused(refusal) => {
            assert_eq!(refusal.kind, RefusalKind::NotDerivable);
            assert!(
                refusal.exact_goal.contains("CF@19"),
                "the refusal names the exact goal: {refusal:?}"
            );
        }
        other => panic!("without c_16 < B the flags are not zero: {other:?}"),
    }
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

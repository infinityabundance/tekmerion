//! T11.116.20 — shared scalar-arithmetic calculus reuse across arithmetic
//! families.
//!
//! These tests instantiate the typed local limb-product/carry relation,
//! weighted reconstruction, carry telescope, quotient/remainder and conditional
//! correction primitives for several arithmetic families using generic decoded
//! role names only (no task id, modulus literal or register name), and verify
//! equivalence with the existing relational-IR, weighted-sum and Montgomery
//! constructors that now consume them.

use tekmerion::tools::arith_derive::{
    carry_recurrence, BasePoly, CarryTelescope, ConditionalCorrection, CorrectionBranch,
    EntryCancellation, InversePrecondition, LimbSplit, LocalLimbProductCarry, ModularCongruence,
    PositionalLimbSum, ProductAccumulator, ProductOperands, Quantity, QuotientRemainder,
    RelationalRelation, ScalarRefusal, ScalarWidth, SymbolicWeight, TelescopedStep,
    WeightedLimbReconstruction, WeightedLimbTerm, WeightedSumGhost,
};

fn q(name: &str) -> Quantity {
    Quantity::value(name)
}

fn width(bits: u32) -> ScalarWidth {
    ScalarWidth::new(bits).expect("valid scalar width")
}

/// Build the local limb relation for a family using generic decoded roles.
/// `cmul` has no separate addend; `cmadd`/`madd`/`tomont`/`montmul` have an
/// addend; `montsqr` additionally uses the same operand twice (squaring).
fn family_step(family: &str, width: ScalarWidth, step: usize) -> LocalLimbProductCarry {
    let left = q(&format!("A{step}"));
    let right = if family == "montsqr" {
        left.clone()
    } else {
        q(&format!("B{step}"))
    };
    let addend = if family == "cmul" {
        None
    } else {
        Some(q(&format!("S{step}")))
    };
    let carry_in = Some(q(&format!("K{step}")));
    let result = q(&format!("R{step}"));
    let carry_out = q(&format!("K{}", step + 1));
    LocalLimbProductCarry::new(width, left, right, addend, carry_in, result, carry_out)
        .expect("a valid family local step")
}

fn family_chain(family: &str, width: ScalarWidth, steps: usize) -> CarryTelescope {
    let locals = (0..steps)
        .map(|index| family_step(family, width, index))
        .collect();
    CarryTelescope::from_chain(width, locals).expect("a linked family chain")
}

#[test]
fn shared_relation_is_reused_across_six_families_and_widths() {
    for family in ["cmul", "cmadd", "madd", "tomont", "montmul", "montsqr"] {
        for bits in [32u32, 64] {
            let width = width(bits);
            let chain = family_chain(family, width, 3);
            assert!(chain.check(), "{family} width {bits} telescope replays");

            let weighted = chain.weighted_local_sum().expect("weighted local sum");
            let telescoped = chain.telescoped_equation().expect("telescoped");
            assert!(
                telescoped.same_as(&weighted),
                "{family} width {bits}: telescoped equation equals weighted local sum"
            );
            // The linked carries cancel; only the boundary carries remain.
            assert!(telescoped.coefficient(&q("K1")).is_none());
            assert!(telescoped.coefficient(&q("K2")).is_none());
            assert_eq!(
                telescoped.coefficient(&q("K0")),
                Some(&BasePoly::constant(1))
            );
            assert_eq!(
                telescoped.coefficient(&q("K3")),
                Some(&BasePoly::base_pow(3).neg())
            );

            // Each local step lowers to exactly the canonical ProductAccumulator
            // derivation, and the same primitive works for every family.
            for step in &chain.steps {
                let local = &step.local;
                let mut addends = Vec::new();
                if let Some(addend) = &local.addend {
                    addends.push(addend.clone());
                }
                if let Some(carry_in) = &local.carry_in {
                    addends.push(carry_in.clone());
                }
                let existing = ProductAccumulator::new(
                    bits,
                    local.carry_out.clone(),
                    local.result.clone(),
                    vec![ProductOperands::new(
                        local.left.clone(),
                        local.right.clone(),
                    )],
                    addends,
                )
                .expect("existing product accumulator");
                assert_eq!(
                    local.to_relational_relation().expect("relation"),
                    RelationalRelation::ProductAccumulator(existing),
                    "{family} width {bits} step {} lowers identically",
                    step.exponent
                );
                // Exact evaluation across widths.
                let base_bits = bits;
                let max = (1u128 << base_bits) - 1;
                let sample_left = max.min(13);
                let sample_right = max.min(7);
                let sample_addend = max.min(5);
                let sample_carry = max.min(3);
                let outcome = local
                    .evaluate(sample_left, sample_right, sample_addend, sample_carry)
                    .expect("exact local evaluation");
                local
                    .check_instance(
                        sample_left,
                        sample_right,
                        sample_addend,
                        sample_carry,
                        outcome.result,
                        outcome.carry_out,
                    )
                    .expect("instance check");
            }

            // The result limbs reconstruct as a weighted sum of the written limbs.
            let reconstruction = chain.result_reconstruction(q("R_total")).expect("result");
            let expected = WeightedLimbReconstruction::new(
                width,
                q("R_total"),
                vec![
                    WeightedLimbTerm::new(0, q("R0")),
                    WeightedLimbTerm::new(1, q("R1")),
                    WeightedLimbTerm::new(2, q("R2")),
                ],
            )
            .expect("expected reconstruction");
            assert_eq!(reconstruction, expected);
        }
    }
}

#[test]
fn existing_weighted_sum_constructor_consumes_shared_positional_sum() {
    for ghost in [
        WeightedSumGhost::for_decoded("j", "K", q("d")).expect("ghost"),
        WeightedSumGhost::with_initial_index("j", "K", 3, q("d")).expect("shifted ghost"),
    ] {
        let shared = PositionalLimbSum::new(
            ScalarWidth::limb64(),
            ghost.quantity(),
            ghost.atom().clone(),
            ghost.index(),
            ghost.bound(),
            SymbolicWeight::symbolic(ghost.index()),
            ghost.initial_index() as usize,
        )
        .expect("shared positional sum");
        assert_eq!(ghost.definition_ir(), shared.relational_relation());
        assert_eq!(
            ghost.definition(),
            shared.to_linear_equation().expect("shared equation")
        );
        assert_eq!(shared.width().bits(), 64);
    }
}

#[test]
fn existing_montgomery_constructor_consumes_shared_primitives() {
    let pre = InversePrecondition::admit(q("n0"), q("w"));
    let cancellation = EntryCancellation::derive(
        &pre,
        q("z0"),
        q("q"),
        q("u"),
        q("low"),
        q("high"),
        q("t_entry"),
    );
    let limb = ScalarWidth::limb64();

    let truncation = LocalLimbProductCarry::new(limb, q("z0"), q("w"), None, None, q("q"), q("u"))
        .expect("truncation local relation");
    assert!(cancellation
        .truncation
        .same_as(&truncation.to_linear_equation().expect("equation")));

    let product_split =
        LocalLimbProductCarry::new(limb, q("q"), q("n0"), None, None, q("low"), q("high"))
            .expect("product split local relation");
    assert_eq!(
        cancellation.product_split_ir(),
        product_split.to_relational_relation().expect("relation")
    );
    assert!(cancellation
        .product_split
        .same_as(&product_split.to_linear_equation().expect("equation")));

    let low_word = carry_recurrence(
        limb,
        Some(q("z0")),
        vec![q("low")],
        q("t_entry"),
        false,
        Vec::new(),
        None,
    )
    .expect("low word recurrence");
    assert_eq!(cancellation.low_word_ir(), low_word);
    assert!(cancellation
        .low_word
        .same_as(&low_word.to_linear_equation().expect("equation")));

    let composition =
        cancellation.first_limb_composition(q("Z"), q("Y"), q("n"), q("Z_hi"), q("n_hi"));
    let accumulator_split = LimbSplit::new(limb, q("Z"), q("z0"), q("Z_hi")).expect("split");
    let modulus_split = LimbSplit::new(limb, q("n"), q("n0"), q("n_hi")).expect("split");
    assert_eq!(
        composition.accumulator_split_ir(),
        accumulator_split
            .to_relational_relation()
            .expect("relation")
    );
    assert!(composition
        .accumulator_split
        .same_as(&accumulator_split.to_linear_equation().expect("equation")));
    assert_eq!(
        composition.modulus_split_ir(),
        modulus_split.to_relational_relation().expect("relation")
    );
    assert!(composition
        .modulus_split
        .same_as(&modulus_split.to_linear_equation().expect("equation")));
}

#[test]
fn quotient_and_correction_obligations_align_with_existing_ir() {
    let limb = ScalarWidth::limb64();
    let quotient = QuotientRemainder::new(
        limb,
        q("value"),
        BasePoly::modulus(),
        q("quotient"),
        q("remainder"),
    )
    .expect("quotient/remainder");
    let existing = ModularCongruence::new(
        q("value"),
        q("remainder"),
        BasePoly::modulus(),
        q("quotient"),
        None,
    )
    .expect("existing congruence");
    assert_eq!(
        quotient.to_relational_relation().expect("relation"),
        RelationalRelation::Congruence(existing.clone())
    );
    assert!(quotient
        .to_linear_equation()
        .expect("equation")
        .same_as(&existing.to_linear_equation().expect("equation")));
    quotient.check_instance(81, 11, 7, 4).expect("instance");
    assert_eq!(
        quotient.check_instance(81, 11, 7, 12),
        Err(ScalarRefusal::RemainderOutOfRange {
            remainder: 12,
            modulus: 11
        })
    );

    let correction =
        ConditionalCorrection::new(limb, q("raw"), q("corrected"), q("modulus"), q("borrow"))
            .expect("correction");
    let cases = correction.cases().expect("cases");
    let relation = correction.to_linear_equation().expect("relation");
    assert_eq!(
        relation.coefficient(&q("raw")),
        Some(&BasePoly::constant(1))
    );
    assert_eq!(
        relation.coefficient(&q("corrected")),
        Some(&BasePoly::constant(-1))
    );
    assert_eq!(
        relation.coefficient_of(&tekmerion::tools::arith_derive::Monomial::product(
            &q("modulus"),
            &q("borrow"),
        )),
        Some(&BasePoly::constant(-1))
    );
    assert!(cases.keep.coefficient(&q("modulus")).is_none());
    assert_eq!(
        cases.subtract.coefficient(&q("modulus")),
        Some(&BasePoly::constant(-1))
    );
    assert_eq!(
        correction.check_instance(3, 11, 3),
        Ok(CorrectionBranch::Keep)
    );
    assert_eq!(
        correction.check_instance(21, 11, 10),
        Ok(CorrectionBranch::Subtract)
    );
    assert_eq!(
        correction.check_instance(22, 11, 11),
        Err(ScalarRefusal::CorrectionOutOfRange {
            raw: 22,
            modulus: 11
        })
    );
}

#[test]
fn invalid_mismatched_and_overflow_inputs_are_refused() {
    assert_eq!(ScalarWidth::new(0), Err(ScalarRefusal::ZeroWidth));
    assert!(matches!(
        ScalarWidth::new(65),
        Err(ScalarRefusal::WidthTooLarge { .. })
    ));
    let width8 = width(8);
    let local = LocalLimbProductCarry::new(
        width8,
        q("A"),
        q("B"),
        Some(q("S")),
        Some(q("K")),
        q("R"),
        q("K_next"),
    )
    .expect("local");
    assert_eq!(
        local.evaluate(256, 1, 0, 0),
        Err(ScalarRefusal::OperandOutOfRange {
            role: "left",
            value: 256,
            width: 8
        })
    );
    assert_eq!(
        local.evaluate(255, 255, u128::MAX, 0),
        Err(ScalarRefusal::ArithmeticOverflow {
            operation: "local addend sum"
        })
    );
    assert!(matches!(
        LocalLimbProductCarry::new(
            width8,
            q("A"),
            q("B"),
            Some(q("K")),
            Some(q("K")),
            q("R"),
            q("K_next"),
        ),
        Err(ScalarRefusal::DuplicateRole { .. })
    ));

    let chain = family_chain("cmadd", width8, 2);
    let mut bad_steps = chain.steps.clone();
    bad_steps[1] = TelescopedStep {
        exponent: 1,
        local: LocalLimbProductCarry::new(
            width8,
            q("X"),
            q("Y"),
            None,
            Some(q("unlinked")),
            q("Z"),
            q("W"),
        )
        .expect("bad link"),
    };
    assert!(matches!(
        CarryTelescope::new(width8, bad_steps),
        Err(ScalarRefusal::MismatchedLink { step: 1, .. })
    ));

    let mut gap_steps = chain.steps.clone();
    gap_steps[1].exponent = 2;
    assert_eq!(
        CarryTelescope::new(width8, gap_steps),
        Err(ScalarRefusal::NonConsecutiveExponent {
            step: 1,
            expected: 1,
            found: 2
        })
    );
    assert_eq!(
        QuotientRemainder::evaluate(1, 0, 0),
        Err(ScalarRefusal::ModulusZero)
    );
    assert!(matches!(
        QuotientRemainder::evaluate(u128::MAX, 2, 0),
        Err(ScalarRefusal::ArithmeticOverflow { .. })
    ));
    assert_eq!(
        ConditionalCorrection::expected_branch(1, 0),
        Err(ScalarRefusal::ModulusZero)
    );
}

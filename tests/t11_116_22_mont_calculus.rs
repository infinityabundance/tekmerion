//! T11.116.22 — unified Montgomery calculus and operation/output-contract
//! separation.
//!
//! These tests instantiate the shared typed construction core for all seven
//! Montgomery operators (`montmul`, `amontmul`, `montsqr`, `amontsqr`,
//! `tomont`, `demont`, `deamont`) at two widths using decoded role names only.
//! They verify that the arithmetic operation and the output obligation are
//! independent typed inputs, that the core lowers through the existing
//! `scalar_calculus`, `mont_unguarded_primitives` and `montgomery` primitives
//! identically, and that the committed dev-corpus queries classify into the
//! matching operation/contract pairs.

use tekmerion::tools::arith_derive::{
    BasePoly, ConditionalCorrection, CorrectionBranch, EntryCancellation, InversePrecondition,
    LocalLimbProductCarry, ModularCongruence, MontArithmeticKind, MontBounds, MontConstruction,
    MontConstructionCore, MontCoreRoles, MontCorrection, MontCorrectionRoles, MontEqualityForm,
    MontGuard, MontOperation, MontOutputContract, MontOutputObligation, MontProductRoles,
    MontReductionRoles, MontUnguardedRecipe, Quantity, QuotientRemainder, RelationalRelation,
    ScalarWidth, MONT_UNGUARDED_CONDITIONAL_TACTIC, MONT_UNGUARDED_MASK_TACTIC,
};
use tekmerion::tools::emit::{parse_spec, Conclusion, ConstructiveShape};

fn q(name: &str) -> Quantity {
    Quantity::value(name)
}

fn width(bits: u32) -> ScalarWidth {
    ScalarWidth::new(bits).expect("valid scalar width")
}

fn role_set(operation: MontOperation, bits: u32) -> MontCoreRoles {
    let arithmetic = operation.arithmetic();
    let mut roles = MontCoreRoles::new(
        width(bits),
        MontReductionRoles::new(
            q("value"),
            BasePoly::modulus(),
            q("quotient"),
            q("remainder"),
        ),
    );
    if arithmetic.kind() == MontArithmeticKind::Product {
        roles = roles.with_product(MontProductRoles::new(
            q("left"),
            Some(q("right")),
            Some(q("addend")),
            Some(q("carry_in")),
            q("result"),
            q("carry_out"),
        ));
    } else if arithmetic.kind() == MontArithmeticKind::Square {
        roles = roles.with_product(MontProductRoles::unary(
            q("left"),
            Some(q("addend")),
            Some(q("carry_in")),
            q("result"),
            q("carry_out"),
        ));
    }
    roles.with_correction(MontCorrectionRoles::new(
        q("raw"),
        q("corrected"),
        q("modulus_quantity"),
        q("borrow"),
    ))
}

fn build(operation: MontOperation, bits: u32) -> MontConstruction {
    MontConstructionCore::build(
        operation,
        operation.preset_contract(),
        &role_set(operation, bits),
    )
    .unwrap_or_else(|error| panic!("{} width {bits}: {error}", operation.token()))
}

#[test]
fn shared_core_lowers_all_seven_operations_through_existing_primitives() {
    for operation in MontOperation::ALL {
        for bits in [32u32, 64] {
            let construction = build(*operation, bits);
            let arithmetic = operation.arithmetic();
            assert_eq!(construction.arithmetic, arithmetic);
            assert_eq!(construction.contract, operation.preset_contract());
            assert_eq!(
                construction.obligations,
                operation.preset_contract().obligations()
            );
            assert_eq!(
                construction
                    .obligations
                    .contains(&MontOutputObligation::Correction),
                construction.contract.has_correction()
            );

            // The quotient/remainder relation is shared by every operation and
            // lowers identically to the existing scalar primitive and IR.
            let expected_quotient = QuotientRemainder::new(
                width(bits),
                q("value"),
                BasePoly::modulus(),
                q("quotient"),
                q("remainder"),
            )
            .expect("direct quotient relation");
            assert_eq!(construction.quotient_relation, expected_quotient);
            let expected_congruence = ModularCongruence::new(
                q("value"),
                q("remainder"),
                BasePoly::modulus(),
                q("quotient"),
                None,
            )
            .expect("existing congruence");
            assert_eq!(
                construction.quotient_congruence().expect("congruence"),
                expected_congruence
            );
            assert_eq!(
                construction.quotient_ir().expect("quotient relation"),
                RelationalRelation::Congruence(expected_congruence)
            );
            construction
                .quotient_relation
                .check_instance(81, 11, 7, 4)
                .expect("concrete quotient/remainder instance");

            // The product/square arithmetic stage lowers through the existing
            // local limb-product/carry primitive; unary operations have none.
            match arithmetic.kind() {
                MontArithmeticKind::Product | MontArithmeticKind::Square => {
                    let local = construction.local_relation.as_ref().expect("local");
                    assert_eq!(local.width.bits(), bits);
                    let right = if arithmetic.kind() == MontArithmeticKind::Square {
                        q("left")
                    } else {
                        q("right")
                    };
                    let direct = LocalLimbProductCarry::new(
                        width(bits),
                        q("left"),
                        right,
                        Some(q("addend")),
                        Some(q("carry_in")),
                        q("result"),
                        q("carry_out"),
                    )
                    .expect("direct local relation");
                    assert_eq!(local, &direct);
                    assert_eq!(
                        construction.local_ir().expect("local IR").expect("present"),
                        direct.to_relational_relation().expect("direct IR")
                    );
                    let max = (1u128 << bits) - 1;
                    let outcome = local
                        .evaluate(max.min(13), max.min(7), max.min(5), 3)
                        .expect("local evaluation");
                    local
                        .check_instance(
                            max.min(13),
                            max.min(7),
                            max.min(5),
                            3,
                            outcome.result,
                            outcome.carry_out,
                        )
                        .expect("local instance");
                }
                MontArithmeticKind::ForwardConversion | MontArithmeticKind::Reduction => {
                    assert!(construction.local_relation.is_none());
                    assert!(construction.local_ir().expect("local IR absent").is_none());
                }
            }

            // The correction obligation, when present, is the shared primitive.
            if construction.contract.has_correction() {
                let correction = construction
                    .correction_relation
                    .as_ref()
                    .expect("correction relation");
                let direct = ConditionalCorrection::new(
                    width(bits),
                    q("raw"),
                    q("corrected"),
                    q("modulus_quantity"),
                    q("borrow"),
                )
                .expect("direct correction");
                assert_eq!(correction, &direct);
                assert_eq!(
                    construction
                        .correction_cases()
                        .expect("cases")
                        .expect("present"),
                    direct.cases().expect("direct cases")
                );
                assert_eq!(
                    correction.check_instance(3, 11, 3).expect("keep branch"),
                    CorrectionBranch::Keep
                );
                assert_eq!(
                    correction
                        .check_instance(21, 11, 10)
                        .expect("subtract branch"),
                    CorrectionBranch::Subtract
                );
            } else {
                assert!(construction.correction_relation.is_none());
                assert!(construction.correction_cases().expect("cases").is_none());
            }
        }
    }
}

#[test]
fn operation_and_output_contract_are_independent_typed_values() {
    assert_eq!(MontOperation::ALL.len(), 7);
    for operation in MontOperation::ALL {
        assert_eq!(
            MontOperation::from_token(operation.token()),
            Some(*operation)
        );
        let arithmetic = operation.arithmetic();
        let contract = operation.preset_contract();
        contract.validate().expect("preset contract");
        assert_eq!(operation.validate_contract(contract), Ok(()));
        assert!(arithmetic.arity() >= 1);
        assert_eq!(
            arithmetic.requires_product_roles(),
            matches!(
                arithmetic.kind(),
                MontArithmeticKind::Product | MontArithmeticKind::Square
            )
        );
    }

    // Paired operations share arithmetic and differ only in output contract.
    assert_eq!(
        MontOperation::MontMul.arithmetic(),
        MontOperation::AMontMul.arithmetic()
    );
    assert_eq!(
        MontOperation::MontSqr.arithmetic(),
        MontOperation::AMontSqr.arithmetic()
    );
    assert_eq!(
        MontOperation::DeMont.arithmetic(),
        MontOperation::DeAMont.arithmetic()
    );
    assert_eq!(MontOperation::ToMont.arithmetic().factor().token(), "radix");
    assert_eq!(
        MontOperation::DeMont.arithmetic().factor().token(),
        "inverse-radix"
    );

    let canonical = MontOutputContract::new(
        MontGuard::Guarded,
        MontEqualityForm::Canonical,
        MontBounds::new(true, Some(2), true),
        MontCorrection::ConditionalSubtract,
    );
    let congruence = MontOutputContract::new(
        MontGuard::Unguarded,
        MontEqualityForm::Congruence,
        MontBounds::new(false, None, false),
        MontCorrection::ConditionalSelect,
    );
    assert!(canonical.is_canonical());
    assert!(congruence.is_congruence());
    assert!(canonical
        .obligations()
        .contains(&MontOutputObligation::Guarded));
    assert!(canonical
        .obligations()
        .contains(&MontOutputObligation::Canonical));
    assert!(canonical
        .obligations()
        .contains(&MontOutputObligation::Bounds));
    assert!(canonical
        .obligations()
        .contains(&MontOutputObligation::Correction));
    assert!(congruence
        .obligations()
        .contains(&MontOutputObligation::Unguarded));
    assert!(congruence
        .obligations()
        .contains(&MontOutputObligation::Congruence));
    assert!(!congruence
        .obligations()
        .contains(&MontOutputObligation::Bounds));

    // The same operation accepts either valid contract and keeps the same
    // shared arithmetic/quotient relation.
    let roles = role_set(MontOperation::MontMul, 64);
    let guarded_build =
        MontConstructionCore::build(MontOperation::MontMul, canonical, &roles).expect("guarded");
    let congruence_build = MontConstructionCore::build(MontOperation::MontMul, congruence, &roles)
        .expect("congruence");
    assert_eq!(guarded_build.arithmetic, congruence_build.arithmetic);
    assert_eq!(
        guarded_build.quotient_relation,
        congruence_build.quotient_relation
    );
    assert_ne!(guarded_build.contract, congruence_build.contract);
    assert_ne!(guarded_build.obligations, congruence_build.obligations);

    // Inconsistent contracts are refused by name.
    assert!(MontOutputContract::new(
        MontGuard::Guarded,
        MontEqualityForm::Canonical,
        MontBounds::new(false, Some(2), true),
        MontCorrection::ConditionalSubtract,
    )
    .validate()
    .is_err());
    assert!(MontOutputContract::new(
        MontGuard::Guarded,
        MontEqualityForm::Canonical,
        MontBounds::new(true, Some(2), false),
        MontCorrection::ConditionalSubtract,
    )
    .validate()
    .is_err());
}

#[test]
fn unguarded_recipe_selection_reuses_the_pinned_primitive_recipes() {
    assert_eq!(
        MontUnguardedRecipe::mask_carry().render_template(),
        MONT_UNGUARDED_MASK_TACTIC
    );
    assert_eq!(
        MontUnguardedRecipe::conditional_select().render_template(),
        MONT_UNGUARDED_CONDITIONAL_TACTIC
    );

    let bindings =
        tekmerion::tools::arith_derive::MontUnguardedBindings::from_decoded("p_generic", 256, "a");
    let select = build(MontOperation::DeAMont, 64);
    // DeAMont preset uses conditional-subtract (mask/carry); override with a
    // select contract to prove selection is contract-driven.
    let select_contract = MontOutputContract::new(
        MontGuard::Unguarded,
        MontEqualityForm::Canonical,
        MontBounds::new(false, Some(2), true),
        MontCorrection::ConditionalSelect,
    );
    let select_construction = MontConstructionCore::build(
        MontOperation::DeAMont,
        select_contract,
        &role_set(MontOperation::DeAMont, 64),
    )
    .expect("select construction");
    assert_eq!(
        select_construction
            .unguarded_recipe()
            .expect("select recipe"),
        MontUnguardedRecipe::conditional_select()
    );
    assert_eq!(
        select_construction
            .render_unguarded(&bindings)
            .expect("rendered select"),
        MontUnguardedRecipe::conditional_select().render(&bindings)
    );
    assert_eq!(
        select.unguarded_recipe().expect("preset recipe"),
        MontUnguardedRecipe::mask_carry()
    );
    assert_eq!(
        select.render_unguarded(&bindings).expect("rendered preset"),
        MontUnguardedRecipe::mask_carry().render(&bindings)
    );

    // A guarded contract has no unguarded recipe; an unguarded contract with
    // no correction obligation has none either.
    let guarded = MontOperation::MontMul.preset_contract();
    assert!(MontConstructionCore::recipe_for_contract(MontOperation::MontMul, guarded).is_err());
    let no_correction = MontOutputContract::new(
        MontGuard::Unguarded,
        MontEqualityForm::Canonical,
        MontBounds::new(false, None, true),
        MontCorrection::None,
    );
    assert!(
        MontConstructionCore::recipe_for_contract(MontOperation::DeAMont, no_correction).is_err()
    );
}

#[test]
fn existing_montgomery_constructors_consume_the_shared_product_primitive() {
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
    let arithmetic = MontOperation::MontMul.arithmetic();
    let direct_truncation = arithmetic
        .local_limb_relation(
            ScalarWidth::limb64(),
            &q("z0"),
            &q("w"),
            None,
            None,
            &q("q"),
            &q("u"),
        )
        .expect("shared truncation relation");
    assert!(cancellation
        .truncation
        .same_as(&direct_truncation.to_linear_equation().expect("equation")));
    let direct_split = arithmetic
        .local_limb_relation(
            ScalarWidth::limb64(),
            &q("q"),
            &q("n0"),
            None,
            None,
            &q("low"),
            &q("high"),
        )
        .expect("shared product split");
    assert_eq!(
        cancellation.product_split_ir(),
        direct_split
            .to_relational_relation()
            .expect("product-split IR")
    );
    assert!(cancellation
        .product_split
        .same_as(&direct_split.to_linear_equation().expect("equation")));
    assert!(cancellation.check());
    // The shared arithmetic exposes the same local relation for a product at
    // both widths.
    for bits in [32u32, 64] {
        let relation = MontOperation::MontMul
            .arithmetic()
            .local_limb_relation(width(bits), &q("A"), &q("B"), None, None, &q("R"), &q("K"))
            .expect("shared product relation");
        assert_eq!(relation.width.bits(), bits);
        assert_eq!(
            relation.to_product_accumulator().expect("IR").base_bits,
            bits
        );
    }
}

#[test]
fn committed_dev_corpus_queries_classify_into_operation_and_contract() {
    // Montgomery product query (guarded canonical reduced equality).
    let montmul = parse_spec(include_str!(
        "../research/dev-corpus/mont/query_montmul_n4.txt"
    ))
    .expect("montmul corpus query");
    assert!(matches!(montmul.conclusion, Conclusion::NatMontMul { .. }));
    assert!(!montmul.guard.is_empty());
    let montmul_contract = MontOutputContract::new(
        if montmul.guard.is_empty() {
            MontGuard::Unguarded
        } else {
            MontGuard::Guarded
        },
        MontEqualityForm::Canonical,
        MontBounds::new(!montmul.guard.is_empty(), Some(2), true),
        MontCorrection::ConditionalSubtract,
    );
    montmul_contract.validate().expect("montmul contract");
    assert_eq!(MontOperation::MontMul.preset_contract(), montmul_contract);
    assert_eq!(
        MontOperation::MontMul.arithmetic().kind(),
        MontArithmeticKind::Product
    );

    // Plain de-Montgomery reduction (guarded canonical reduced equality).
    let demont = parse_spec(include_str!("../research/dev-corpus/mont/query_dev_n4.txt"))
        .expect("demont corpus query");
    assert!(!demont.guard.is_empty());
    match &demont.conclusion {
        Conclusion::Constructive(ConstructiveShape::MontgomeryReduction {
            modulus,
            operand,
            factor,
        }) => {
            assert!(!modulus.is_empty());
            assert!(!operand.is_empty());
            assert!(factor.starts_with("2 EXP "));
        }
        other => panic!("unexpected demont conclusion: {other:?}"),
    }
    let demont_contract = MontOutputContract::new(
        MontGuard::Guarded,
        MontEqualityForm::Canonical,
        MontBounds::new(true, None, true),
        MontCorrection::None,
    );
    demont_contract.validate().expect("demont contract");
    assert_eq!(MontOperation::DeMont.preset_contract(), demont_contract);

    // Forward Montgomery conversion queries (unguarded canonical equality) on
    // both architectures and the private real-modulus corpus.
    for (label, query) in [
        (
            "arm tomont",
            include_str!("../research/dev-corpus/tomont/query_tomont_dev_n6.txt"),
        ),
        (
            "x86 tomont",
            include_str!("../research/dev-corpus/tomont/query_x86_tomont_n6.txt"),
        ),
        (
            "tomont-real",
            include_str!("../research/dev-corpus/tomont-real/query_bignum_tomont_real_p384.txt"),
        ),
    ] {
        let spec = parse_spec(query).unwrap_or_else(|error| panic!("{label}: {error}"));
        assert!(matches!(spec.conclusion, Conclusion::NatForwardMont { .. }));
        assert!(spec.guard.is_empty(), "{label} must be unguarded");
        let contract = MontOutputContract::new(
            MontGuard::Unguarded,
            MontEqualityForm::Canonical,
            MontBounds::new(false, None, true),
            MontCorrection::None,
        );
        contract.validate().expect("tomont contract");
        assert_eq!(MontOperation::ToMont.preset_contract(), contract);
        assert_eq!(MontOperation::ToMont.arithmetic().factor().token(), "radix");
    }
}

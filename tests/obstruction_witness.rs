//! T11.105.4 — residual/defect bridge for obstruction witnesses.
//!
//! These tests exercise the public bridge from the defect module's typed
//! `LinearEquation`/`AlgebraicResidual` representation to the exact QQ
//! obstruction API in `linear_certificate`.

use tekmerion::tools::arith_derive::{
    linear_form_of_relation, obstruction_for_fact_set, obstruction_for_linear_equations,
    reduce_residual, BasePoly, BudgetKind, Budgets, CertifiedFact, CertifiedFactSet, FactOrigin,
    Fraction, LinearEquation, Monomial, ObstructionClass, ObstructionContext, ObstructionRefusal,
    Quantity, TwoStateExpression,
};

fn equation(terms: &[(&str, i64)]) -> LinearEquation {
    let mut relation = LinearEquation::zero();
    for (name, coefficient) in terms {
        relation.add_term(Quantity::value(*name), BasePoly::constant(*coefficient));
    }
    relation
}

fn certified_fact(relation: LinearEquation, defines: Option<Quantity>) -> CertifiedFact {
    CertifiedFact {
        origin: FactOrigin::Derived,
        relation,
        defines,
    }
}

#[test]
fn a_constant_coefficient_relation_converts_to_a_linear_form_exactly() {
    let relation = equation(&[("x", 2), ("y", -3)]);
    let form = linear_form_of_relation(&relation).expect("constant coefficients convert");
    assert_eq!(form.coefficient("x"), Fraction::from_i64(2));
    assert_eq!(form.coefficient("y"), Fraction::from_i64(-3));
    assert!(form.constant().is_zero());
}

#[test]
fn a_b_dependent_coefficient_is_refused_as_outside_the_linear_fragment() {
    let mut relation = LinearEquation::zero();
    relation.add_term(Quantity::value("c1"), BasePoly::base_pow(1));
    relation.add_term(Quantity::value("x"), BasePoly::constant(-1));
    let refusal =
        linear_form_of_relation(&relation).expect_err("B-dependent coefficient is outside QQ");
    assert!(matches!(
        refusal,
        ObstructionRefusal::OutsideLinearFragment { .. }
    ));
    assert_eq!(
        refusal.class(),
        Some(ObstructionClass::NonlinearOrOutsideFragment)
    );
}

#[test]
fn a_degree_two_monomial_is_refused_as_outside_the_linear_fragment() {
    let mut relation = LinearEquation::zero();
    relation.add_monomial(
        Monomial::product(&Quantity::value("W"), &Quantity::value("x")),
        BasePoly::constant(1),
    );
    let refusal = linear_form_of_relation(&relation).expect_err("degree-2 monomial is outside QQ");
    assert!(matches!(
        refusal,
        ObstructionRefusal::OutsideLinearFragment { .. }
    ));
    assert_eq!(
        refusal.class(),
        Some(ObstructionClass::NonlinearOrOutsideFragment)
    );
}

#[test]
fn the_residual_bridge_returns_an_exact_witness_for_an_out_of_span_residual() {
    let facts = CertifiedFactSet::new(vec![certified_fact(
        equation(&[("x", 1), ("z", 1)]),
        Some(Quantity::value("x")),
    )])
    .expect("unit pivot");
    let target = equation(&[("y", 1)]);
    let difference = TwoStateExpression::from_relation(target.clone());
    let residual = reduce_residual(&difference, &facts);
    assert!(!residual.is_zero());

    let obstruction = residual
        .obstruction(&facts, &ObstructionContext::default(), &Budgets::default())
        .expect("no budget stop")
        .expect("y is not in the span of x + z");
    let fact_forms: Vec<_> = facts
        .facts()
        .iter()
        .map(|fact| linear_form_of_relation(&fact.relation).expect("converts"))
        .collect();
    let residual_form = linear_form_of_relation(residual.relation()).expect("converts");
    assert!(obstruction.witness.satisfies(&fact_forms, &residual_form));
    assert!(!obstruction.witness.target_dot.is_zero());
    assert_eq!(
        obstruction.class,
        ObstructionClass::MissingMachineStateRelation
    );
    assert_eq!(obstruction.rule, "structural:atom-absent-from-facts:y");
}

#[test]
fn the_raw_equation_bridge_agrees_on_in_span_and_budget_refusal() {
    let fact_relation = equation(&[("x", 1), ("z", 1)]);
    let target_in_span = equation(&[("x", 1), ("z", 1)]);
    let in_span = obstruction_for_linear_equations(
        std::slice::from_ref(&fact_relation),
        &target_in_span,
        &ObstructionContext::default(),
        &Budgets::default(),
    )
    .expect("no budget stop");
    assert!(in_span.is_none(), "in-span target has no obstruction");

    let target_out = equation(&[("y", 1)]);
    let tight = Budgets {
        max_atoms: 1,
        ..Budgets::unlimited()
    };
    match obstruction_for_linear_equations(
        std::slice::from_ref(&fact_relation),
        &target_out,
        &ObstructionContext::default(),
        &tight,
    ) {
        Err(ObstructionRefusal::Budget(err)) => {
            assert_eq!(err.kind, BudgetKind::MaxAtoms);
            assert_eq!(err.limit, 1);
            assert_eq!(err.observed, 3);
        }
        other => panic!("expected MaxAtoms budget refusal, got {other:?}"),
    }
}

#[test]
fn a_polynomial_fact_set_is_refused_by_the_bridge_into_the_nonlinear_class() {
    let mut relation = LinearEquation::zero();
    relation.add_term(Quantity::value("c1"), BasePoly::base_pow(1));
    relation.add_term(Quantity::value("x@1"), BasePoly::constant(1));
    relation.add_term(Quantity::value("x@0"), BasePoly::constant(-1));
    let facts = CertifiedFactSet::new(vec![certified_fact(relation, Some(Quantity::value("x@1")))])
        .expect("unit pivot");
    let target = equation(&[("y", 1)]);
    let refusal = obstruction_for_fact_set(
        &facts,
        &target,
        &ObstructionContext::default(),
        &Budgets::default(),
    )
    .expect_err("B-dependent fact cannot be converted to QQ");
    assert!(matches!(
        refusal,
        ObstructionRefusal::OutsideLinearFragment { .. }
    ));
    assert_eq!(
        refusal.class(),
        Some(ObstructionClass::NonlinearOrOutsideFragment)
    );
}

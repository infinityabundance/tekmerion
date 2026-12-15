//! T11.102.8 / T11.101.13 — residual-driven required-relationship discovery.
//!
//! These tests exercise the public linear API and the defect-module residual
//! bridge that turn an out-of-span residual into a deterministic,
//! inclusion-minimal set of new certified relationships whose addition makes
//! the target derivable.

use tekmerion::tools::arith_derive::{
    find_certificate, linear_form_of_relation, reduce_residual, required_relationships,
    required_relationships_with_budgets, BasePoly, BudgetKind, Budgets, CertifiedFact,
    CertifiedFactSet, FactOrigin, Fraction, LinearEquation, LinearForm, ObstructionClass,
    ObstructionContext, ObstructionRefusal, Quantity, TwoStateExpression,
};

fn form(terms: &[(&str, i64)]) -> LinearForm {
    let mut relation = LinearForm::zero();
    for (atom, coefficient) in terms {
        relation.atom(atom, Fraction::from_i64(*coefficient));
    }
    relation
}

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

fn print_required(label: &str, required: &tekmerion::tools::arith_derive::RequiredRelationships) {
    println!(
        "{label}: required count={} class={:?} rule={} is_minimal={}",
        required.relationships.len(),
        required.obstruction.class,
        required.obstruction.rule,
        required.is_minimal,
    );
    println!(
        "{label}: initial witness={}",
        required.obstruction.witness.render()
    );
    println!(
        "{label}: relationships={:?}",
        required
            .relationships
            .iter()
            .map(|relationship| relationship.render())
            .collect::<Vec<_>>()
    );
    for step in &required.trace {
        println!(
            "{label}: trace step={} support={:?} chosen={:?} relation={} facts_after={} retained={} witness={}",
            step.step,
            step.witness.support(),
            step.chosen_atom,
            step.relationship.render(),
            step.facts_after,
            step.retained_after_minimisation,
            step.witness.render(),
        );
    }
}

fn assert_minimal_and_augments(
    label: &str,
    facts: &[LinearForm],
    target: &LinearForm,
    required: &tekmerion::tools::arith_derive::RequiredRelationships,
) {
    assert!(!required.relationships.is_empty(), "{label}: nonempty set");
    assert!(required.is_minimal, "{label}: reported minimal");

    let mut augmented = facts.to_vec();
    augmented.extend(required.relations().cloned());
    let augmented_cert = find_certificate(&augmented, target);
    println!("{label}: augmented in_span={}", augmented_cert.in_span());
    assert!(
        augmented_cert.in_span(),
        "{label}: adding the required relationships must derive the target"
    );

    for (removal, relationship) in required.relationships.iter().enumerate() {
        let mut without = facts.to_vec();
        for (other, kept) in required.relationships.iter().enumerate() {
            if other != removal {
                without.push(kept.relation.clone());
            }
        }
        let cert = find_certificate(&without, target);
        println!(
            "{label}: removal index={removal} relation={} in_span={}",
            relationship.render(),
            cert.in_span(),
        );
        assert!(
            !cert.in_span(),
            "{label}: removing {} must leave the target out of span",
            relationship.render()
        );
    }
    println!("{label}: all single removals out of span=yes");
}

#[test]
fn a_tiny_out_of_span_residual_names_its_minimal_required_relationship() {
    let facts = vec![form(&[("x", 1), ("z", 1)])];
    let target = form(&[("y", 1)]);
    let required = required_relationships(&facts, &target)
        .expect("no budget stop")
        .expect("y is not in the span of x + z");
    print_required("synthetic", &required);

    assert_eq!(required.relationships.len(), 1);
    let relationship = &required.relationships[0];
    assert_eq!(relationship.render(), "y = 0");
    assert_eq!(relationship.atom(), Some("y"));
    assert_eq!(
        relationship.relation.coefficient("y"),
        Fraction::from_i64(1)
    );
    assert!(relationship.relation.constant().is_zero());
    assert_eq!(relationship.relation.atoms().count(), 1);
    assert_eq!(
        required.obstruction.class,
        ObstructionClass::MissingMachineStateRelation
    );
    assert_eq!(
        required.obstruction.rule,
        "structural:atom-absent-from-facts:y"
    );
    assert_eq!(required.trace.len(), 1);

    assert_minimal_and_augments("synthetic", &facts, &target, &required);
}

#[test]
fn an_in_span_target_returns_none_without_relationships() {
    let facts = vec![form(&[("x", 1), ("z", 1)])];
    let target = form(&[("x", 2), ("z", 2)]);
    let in_span = required_relationships(&facts, &target).expect("no budget stop");
    assert!(in_span.is_none(), "scaled fact is already in span");

    let zero = LinearForm::zero();
    assert!(
        required_relationships(&[], &zero)
            .expect("no budget stop")
            .is_none(),
        "the zero target is always in span"
    );
}

#[test]
fn empty_facts_and_nonzero_target_requests_a_unit_relationship() {
    let target = form(&[("y", 1)]);
    let required = required_relationships(&[], &target)
        .expect("no budget stop")
        .expect("empty facts do not span y");
    print_required("empty-facts", &required);
    assert_eq!(required.relationships.len(), 1);
    assert_eq!(required.relationships[0].render(), "y = 0");
    assert!(required.is_minimal);
    assert_minimal_and_augments("empty-facts", &[], &target, &required);
}

#[test]
fn a_budget_stop_propagates_as_a_typed_obstruction_refusal() {
    let facts = vec![form(&[("x", 1), ("z", 1)])];
    let target = form(&[("y", 1)]);
    let tight = Budgets {
        max_atoms: 1,
        ..Budgets::unlimited()
    };
    match required_relationships_with_budgets(&facts, &target, &tight) {
        Err(ObstructionRefusal::Budget(err)) => {
            assert_eq!(err.kind, BudgetKind::MaxAtoms);
            assert_eq!(err.limit, 1);
            assert_eq!(err.observed, 3);
        }
        other => panic!("expected MaxAtoms budget refusal, got {other:?}"),
    }
}

#[test]
fn the_defect_residual_bridge_calls_the_new_api_and_records_relationships() {
    let facts = CertifiedFactSet::new(vec![certified_fact(
        equation(&[("x", 1), ("z", 1)]),
        Some(Quantity::value("x")),
    )])
    .expect("unit pivot");
    let target = equation(&[("y", 1)]);
    let difference = TwoStateExpression::from_relation(target.clone());
    let residual = reduce_residual(&difference, &facts);
    assert!(!residual.is_zero());

    let required = residual
        .required_relationships(&facts, &ObstructionContext::default(), &Budgets::default())
        .expect("no budget stop")
        .expect("y is not in the span of x + z");
    print_required("defect-bridge", &required);

    assert_eq!(required.relationships.len(), 1);
    assert_eq!(required.relationships[0].render(), "y = 0");
    assert_eq!(
        required.obstruction.class,
        ObstructionClass::MissingMachineStateRelation
    );
    assert_eq!(
        required.obstruction.rule,
        "structural:atom-absent-from-facts:y"
    );
    assert!(required.is_minimal);

    let mut fact_forms: Vec<LinearForm> = facts
        .facts()
        .iter()
        .map(|fact| linear_form_of_relation(&fact.relation).expect("converts"))
        .collect();
    let residual_form = linear_form_of_relation(residual.relation()).expect("converts");
    assert!(!find_certificate(&fact_forms, &residual_form).in_span());
    fact_forms.extend(required.relations().cloned());
    assert!(find_certificate(&fact_forms, &residual_form).in_span());

    for removal in 0..required.relationships.len() {
        let mut without: Vec<LinearForm> = facts
            .facts()
            .iter()
            .map(|fact| linear_form_of_relation(&fact.relation).expect("converts"))
            .collect();
        for (other, kept) in required.relationships.iter().enumerate() {
            if other != removal {
                without.push(kept.relation.clone());
            }
        }
        let cert = find_certificate(&without, &residual_form);
        println!(
            "defect-bridge: removal index={removal} relation={} in_span={}",
            required.relationships[removal].render(),
            cert.in_span(),
        );
        assert!(!cert.in_span());
    }
    println!("defect-bridge: all single removals out of span=yes");
}

#[test]
fn the_defect_residual_bridge_refuses_relations_outside_the_linear_fragment() {
    let mut relation = LinearEquation::zero();
    relation.add_term(Quantity::value("c1"), BasePoly::base_pow(1));
    relation.add_term(Quantity::value("x"), BasePoly::constant(-1));
    let facts =
        CertifiedFactSet::new(vec![certified_fact(relation, None)]).expect("no pivot check");
    let residual = reduce_residual(
        &TwoStateExpression::from_relation(equation(&[("y", 1)])),
        &facts,
    );
    let refusal = residual
        .required_relationships(&facts, &ObstructionContext::default(), &Budgets::default())
        .expect_err("B-dependent fact is outside the QQ linear fragment");
    assert!(matches!(
        refusal,
        ObstructionRefusal::OutsideLinearFragment { .. }
    ));
    assert_eq!(
        refusal.class(),
        Some(ObstructionClass::NonlinearOrOutsideFragment)
    );
}

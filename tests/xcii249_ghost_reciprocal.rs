//! XCII.249 — the exponential-ghost rule accepts a negative unit step.
//!
//! A top-down division loop has the ghost transition `W' = B^{-1} * W`, which is
//! not a polynomial in `B`.  The rule admits it as the same fact in the
//! reciprocal orientation `W = B * W'`: a unit coefficient on the pre-state `W`.
//!
//! These tests pin the *rule*, not a division frame.  The ghost is constructed
//! from the obstruction direction exactly as in `xcii179`/`xcii180`; a positive
//! arm is checked unchanged, and `for_index_expression` keeps its non-negative
//! requirement.

use tekmerion::tools::arith_derive::{
    Base, BasePoly, ExponentialGhost, LinearEquation, Monomial, Quantity, SymbolicWeight,
};

fn q(name: &str) -> Quantity {
    Quantity::value(name)
}

/// The obstruction direction `B^{x9} * x1[x9]`, read from a symbolic index.
fn weighted_direction() -> Monomial {
    Monomial::of(q("x1[x9]").weighted(SymbolicWeight::symbolic("x9")))
}

fn order_of(relation: &LinearEquation) -> Vec<Monomial> {
    relation
        .terms()
        .iter()
        .map(|(monomial, _)| monomial.clone())
        .collect()
}

fn render(relation: &LinearEquation) -> String {
    relation.render_monomials_with(Base::Symbol, &order_of(relation))
}

// A negative unit step is admitted, and the relation is the reciprocal
// orientation `W - B*W' = 0` with a unit pivot on the pre-state W.
#[test]
fn a_negative_unit_step_is_admitted_in_the_reciprocal_orientation() {
    let direction = weighted_direction();
    let ghost = ExponentialGhost::from_obstruction(&direction, -1)
        .expect("a negative step is admitted from a symbolic weighted atom");

    assert_eq!(ghost.step(), -1, "the step is the decoded -1");
    assert_eq!(
        ghost.index(),
        "x9",
        "the index is still read from the weight"
    );
    assert_eq!(
        ghost.defines_quantity(),
        ghost.quantity(),
        "the unit pivot is the pre-state W"
    );
    assert_ne!(
        ghost.defines_quantity(),
        ghost.next_quantity(),
        "the reciprocal relation does not pin W'"
    );

    let relation = ghost.step_relation();
    assert_eq!(
        relation.coefficient(&ghost.quantity()),
        Some(&BasePoly::constant(1)),
        "W has unit coefficient: {}",
        render(&relation)
    );
    assert_eq!(
        relation.coefficient(&ghost.next_quantity()),
        Some(&BasePoly::base_pow(1).neg()),
        "W - B*W' = 0: the coefficient on W' is -B: {}",
        render(&relation)
    );
    assert!(
        relation.same_as(&{
            let mut expected = LinearEquation::zero();
            expected.add_term(ghost.quantity(), BasePoly::constant(1));
            expected.add_term(ghost.next_quantity(), BasePoly::base_pow(1).neg());
            expected
        }),
        "the reciprocal step is exactly W = B*W': {}",
        render(&relation)
    );
    assert_eq!(
        relation.terms().len(),
        2,
        "the reciprocal relation has two terms: {}",
        render(&relation)
    );
    println!("reciprocal ghost step: {}", render(&relation));
}

// The positive arm is byte-for-byte what it was: `W' - B*W = 0`, pivot W'.
#[test]
fn the_positive_arm_is_unchanged() {
    let direction = weighted_direction();
    let ghost = ExponentialGhost::from_obstruction(&direction, 1)
        .expect("a symbolic weighted atom admits a positive step");

    assert_eq!(ghost.step(), 1);
    assert_eq!(
        ghost.defines_quantity(),
        ghost.next_quantity(),
        "the unit pivot is the post-state W'"
    );
    assert_ne!(
        ghost.defines_quantity(),
        ghost.quantity(),
        "the forward relation does not pin W"
    );

    let relation = ghost.step_relation();
    assert_eq!(
        relation.coefficient(&ghost.next_quantity()),
        Some(&BasePoly::constant(1)),
        "W' has unit coefficient: {}",
        render(&relation)
    );
    assert_eq!(
        relation.coefficient(&ghost.quantity()),
        Some(&BasePoly::base_pow(1).neg()),
        "W' - B*W = 0: the coefficient on W is -B: {}",
        render(&relation)
    );
    assert!(
        relation.same_as(&{
            let mut expected = LinearEquation::zero();
            expected.add_term(ghost.next_quantity(), BasePoly::constant(1));
            expected.add_term(ghost.quantity(), BasePoly::base_pow(1).neg());
            expected
        }),
        "the forward step is exactly W' = B*W: {}",
        render(&relation)
    );
    println!("forward ghost step: {}", render(&relation));
}

// A memory-index expression keeps the non-negative requirement: it has no
// decoded pre/post state pair for the reciprocal relation to pivot on.
#[test]
fn an_index_expression_still_rejects_a_negative_step() {
    assert!(
        ExponentialGhost::for_index_expression("x9", -1).is_none(),
        "a memory-index expression keeps requiring a non-negative step"
    );
    assert!(
        ExponentialGhost::for_index_expression("x9", 1).is_some(),
        "the non-negative expression case is unchanged"
    );
}

// Same direction, different step: the ghosts and their relations are distinct,
// and the reciprocal one is not merely the positive one relabelled.
#[test]
fn a_reciprocal_and_a_forward_ghost_are_not_equal() {
    let direction = weighted_direction();
    let reciprocal = ExponentialGhost::from_obstruction(&direction, -1).expect("admitted");
    let forward = ExponentialGhost::from_obstruction(&direction, 1).expect("admitted");

    assert_ne!(
        reciprocal, forward,
        "the ghosts differ in their step, so they are not equal"
    );
    assert_eq!(reciprocal.index(), forward.index(), "same direction atom");

    let reciprocal_relation = reciprocal.step_relation();
    let forward_relation = forward.step_relation();
    assert!(
        !reciprocal_relation.same_as(&forward_relation),
        "the relations differ: reciprocal `{}` vs forward `{}`",
        render(&reciprocal_relation),
        render(&forward_relation)
    );
    assert_eq!(
        reciprocal_relation.coefficient(&reciprocal.quantity()),
        Some(&BasePoly::constant(1)),
        "the reciprocal pins W with a unit coefficient"
    );
    assert_eq!(
        forward_relation.coefficient(&forward.next_quantity()),
        Some(&BasePoly::constant(1)),
        "the forward pins W' with a unit coefficient"
    );
}

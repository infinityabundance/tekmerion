//! XCII.196 — the exact e-graph, class-keyed fingerprints, and real transport.
//!
//! These tests exercise the Rust surface only.  The e-graph performs only
//! definitional unions (no general congruence closure), a class-keyed retrieval
//! is a candidate index, and a transported observation's decomposition replays
//! exactly.  No kernel run is performed and no closure is claimed.

use tekmerion::tools::arith_derive::{
    group_carriers, render_shape, trajectory, transport_with, BasePoly, ClassBank,
    CoarseDefinition, CoarseningContext, CoarseningPlan, CoarseningResult, CoarseningStep, EGraph,
    ExactInt, ExactResidual, ExprKey, FingerprintClass, InitialisationObligation, LevelObservation,
    LinearEquation, Monomial, ProgramPointId, Quantity, SemanticContextId, SemanticTransition,
    StateVersionId, TransportRefusal,
};

fn q(name: &str) -> Quantity {
    Quantity::value(name)
}

fn semantic_context() -> SemanticContextId {
    let init = InitialisationObligation::new(ProgramPointId::preamble(), StateVersionId::initial());
    SemanticContextId::of_initialisation(&init)
}

/// The exact expansion `X6 + B*X7` that a definition of `C` unfolds to.
fn carry_expansion() -> LinearEquation {
    let mut expansion = LinearEquation::zero();
    expansion.add_term(q("X6"), BasePoly::constant(1));
    expansion.add_term(q("X7"), BasePoly::base_pow(1));
    expansion
}

/// A transition whose two outputs (the carried words, in accumulator order) are
/// `lo` then `hi`.
fn carry_transition(lo: &str, hi: &str) -> SemanticTransition {
    let mut relation = LinearEquation::zero();
    relation.add_term(q(lo), BasePoly::constant(1));
    relation.add_term(q(hi), BasePoly::constant(1));
    SemanticTransition::new(relation, vec![q(lo), q(hi)])
        .expect("the two carried words occur in the relation")
}

/// The flat residual `coarse_multiple*(X6 + B*X7) + leftover_multiple*X7*W`.
///
/// Grouping the carriers rewrites the first part into `coarse_multiple*C`; the
/// `X7*W` term references an eliminated fine word, so it survives as the detail.
fn flat_residual(coarse_multiple: i64, leftover_multiple: i64) -> LinearEquation {
    let mut relation = LinearEquation::zero();
    relation.add_term(q("X6"), BasePoly::constant(coarse_multiple));
    relation.add_term(q("X7"), BasePoly::base_pow(1).scale(coarse_multiple));
    relation.add_monomial(
        Monomial::product(&q("X7"), &q("W")),
        BasePoly::constant(leftover_multiple),
    );
    relation
}

fn at(level: CoarseningStep, coarse: LinearEquation, detail: LinearEquation) -> LevelObservation {
    LevelObservation {
        level,
        coarse: ExactResidual::new(coarse),
        detail: ExactResidual::new(detail),
    }
}

fn zero_relation() -> LinearEquation {
    LinearEquation::zero()
}

fn coefficient(residual: &ExactResidual, name: &str) -> ExactInt {
    residual
        .relation()
        .coefficient(&q(name))
        .and_then(|poly| poly.as_constant())
        .unwrap_or_else(ExactInt::zero)
}

fn monomial_coefficient(residual: &ExactResidual, left: &str, right: &str) -> ExactInt {
    residual
        .relation()
        .coefficient_of(&Monomial::product(&q(left), &q(right)))
        .and_then(|poly| poly.as_constant())
        .unwrap_or_else(ExactInt::zero)
}

// 1. Defining `C := X6 + B*X7` puts the atom and the equal relation in one class.
#[test]
fn a_definition_puts_the_atom_and_its_expansion_in_one_class() {
    let mut graph = EGraph::new();
    let definition = CoarseDefinition::new(q("C"), carry_expansion());
    let defined = graph.define(&definition);

    let atom_class = graph.class_of(&ExprKey::Atom(q("C")));
    let relation_class = graph.class_of(&ExprKey::Relation(carry_expansion()));
    println!(
        "egraph: Atom(C) -> {atom_class:?}, Relation(X6 + B*X7 = 0) -> {relation_class:?}, define -> {defined:?}"
    );

    assert_eq!(
        atom_class, relation_class,
        "C and the relation X6 + B*X7 = 0 share a class"
    );
    assert_eq!(defined, atom_class, "define returns that class");
    assert_eq!(
        graph.class_of(&ExprKey::Relation(carry_expansion())),
        relation_class,
        "a fresh copy of the same relation resolves to the same class"
    );
}

// 2. Union is exact and idempotent; interning and retrieval are deterministic.
#[test]
fn union_find_is_deterministic_and_idempotent() {
    let mut graph = EGraph::new();
    let a = graph.key(ExprKey::Atom(q("A")));
    let b = graph.key(ExprKey::Atom(q("B")));
    let c = graph.key(ExprKey::Atom(q("C")));

    let first = graph.union(a, b);
    assert_eq!(
        graph.union(a, b),
        first,
        "a repeated union returns the same root"
    );
    assert_eq!(graph.union(b, a), first, "union is symmetric in its root");
    assert_eq!(graph.union(first, first), first, "self-union is idempotent");

    let merged = graph.union(first, c);
    assert_eq!(graph.find(a), merged);
    assert_eq!(graph.find(b), merged);
    assert_eq!(graph.find(c), merged);
    for _ in 0..8 {
        assert_eq!(graph.find(a), merged, "repeated queries stay stable");
        assert_eq!(graph.find(c), merged, "repeated queries stay stable");
    }
    assert_eq!(
        graph.key(ExprKey::Atom(q("A"))),
        merged,
        "interning an existing key returns its canonical root"
    );

    // Retrieval is sorted and deduplicated, independent of insertion order.
    let mut bank = ClassBank::new();
    bank.insert(merged, FingerprintClass::OpposingBoundaryTerms);
    bank.insert(merged, FingerprintClass::UnresolvedHighWord);
    bank.insert(merged, FingerprintClass::UnresolvedHighWord);
    assert_eq!(
        bank.retrieve(merged),
        vec![
            FingerprintClass::UnresolvedHighWord,
            FingerprintClass::OpposingBoundaryTerms,
        ],
        "the output order is the class order, not the insertion order"
    );
}

// 3. A fingerprint inserted at the `C` class is retrieved through the expansion's
//    class.
#[test]
fn a_class_keyed_fingerprint_is_retrieved_by_the_expansion() {
    let mut graph = EGraph::new();
    graph.define(&CoarseDefinition::new(q("C"), carry_expansion()));

    let atom_class = graph.class_of(&ExprKey::Atom(q("C")));
    let expansion_class = graph.class_of(&ExprKey::Relation(carry_expansion()));

    let mut bank = ClassBank::new();
    bank.insert(atom_class, FingerprintClass::UnresolvedHighWord);

    assert_eq!(
        bank.retrieve(expansion_class),
        vec![FingerprintClass::UnresolvedHighWord],
        "keying on the C class is found through the relation's class"
    );
}

// 4. Definitions that share no atom or form stay in different classes.
#[test]
fn different_definitions_are_different_classes() {
    let mut graph = EGraph::new();
    let first = CoarseDefinition::new(q("C"), carry_expansion());
    let mut other_expansion = LinearEquation::zero();
    other_expansion.add_term(q("X8"), BasePoly::constant(1));
    other_expansion.add_term(q("X9"), BasePoly::base_pow(1));
    let second = CoarseDefinition::new(q("D"), other_expansion.clone());

    let c_class = graph.define(&first);
    let d_class = graph.define(&second);

    assert_ne!(
        c_class, d_class,
        "two unrelated definitions are not over-merged"
    );
    assert_ne!(
        graph.class_of(&ExprKey::Relation(carry_expansion())),
        graph.class_of(&ExprKey::Relation(other_expansion)),
        "different expansions are different classes"
    );
    assert_ne!(
        graph.class_of(&ExprKey::Atom(q("C"))),
        graph.class_of(&ExprKey::Atom(q("D"))),
        "different atoms are different classes"
    );
}

// 5. Transporting a Flat observation to GroupCarriers coarsens it and preserves
//    the residual exactly: lift(coarse) + detail == original.
#[test]
fn transport_with_coarsens_and_preserves_the_residual() {
    let context =
        CoarseningContext::new(semantic_context()).with_transition(carry_transition("X6", "X7"));
    let plan = CoarseningPlan::through(CoarseningStep::GroupCarriers);
    let original = flat_residual(1, 1);
    let observation = at(CoarseningStep::Flat, original.clone(), zero_relation());

    let moved = transport_with(&observation, CoarseningStep::GroupCarriers, &plan, &context)
        .expect("the carriers group");

    assert_eq!(moved.level, CoarseningStep::GroupCarriers);
    println!(
        "transport Flat -> GroupCarriers: coarse=`{}`, detail=`{}`",
        render_shape(&moved.coarse),
        render_shape(&moved.detail),
    );
    assert_eq!(
        moved.coarse.relation().terms().len(),
        1,
        "the coarse form is a single carry atom"
    );
    assert_eq!(
        coefficient(&moved.coarse, "C"),
        ExactInt::from_i64(1),
        "the coarse form is exactly C"
    );
    assert_eq!(
        monomial_coefficient(&moved.detail, "X7", "W"),
        ExactInt::from_i64(1),
        "the leftover X7*W is carried as the detail"
    );
    assert!(
        !moved.detail.is_zero(),
        "the detail is not silently dropped"
    );

    // Replay the decomposition independently: lift(coarse) + detail == original.
    let definition = group_carriers(&carry_transition("X6", "X7")).expect("the pair groups");
    let replay = CoarseningResult {
        original: original.clone(),
        coarse: moved.coarse.relation().clone(),
        detail: moved.detail.relation().clone(),
        definitions: vec![definition],
    };
    replay
        .check()
        .expect("lift(coarse) + detail reconstructs the original exactly");
    assert!(
        replay.lift().add(&replay.detail).same_as(&original),
        "the replays relation equals the original"
    );
}

// 6. A target finer than the observation is refused, never invented.
#[test]
fn transport_with_refuses_a_finer_target() {
    let context =
        CoarseningContext::new(semantic_context()).with_transition(carry_transition("X6", "X7"));
    let plan = CoarseningPlan::through(CoarseningStep::GroupCarriers);
    let observation = at(
        CoarseningStep::GroupCarriers,
        {
            let mut coarse = LinearEquation::zero();
            coarse.add_term(q("C"), BasePoly::constant(1));
            coarse
        },
        zero_relation(),
    );

    assert_eq!(
        transport_with(&observation, CoarseningStep::Flat, &plan, &context),
        Err(TransportRefusal::IncomparableResolutions {
            from: CoarseningStep::GroupCarriers,
            to: CoarseningStep::Flat,
        }),
        "refining to a finer level is refused"
    );
}

// 7. A coarsening the operator refuses surfaces as `CoarseningFailed`, not as a
//    silent pass.  The transition carries one word, so the two-word pair the
//    GroupCarriers step needs is missing.
#[test]
fn transport_with_refuses_when_coarsening_refuses() {
    let mut one_word_relation = LinearEquation::zero();
    one_word_relation.add_term(q("X6"), BasePoly::constant(1));
    let one_word = SemanticTransition::new(one_word_relation, vec![q("X6")])
        .expect("the single carried word occurs");
    let context = CoarseningContext::new(semantic_context()).with_transition(one_word);
    let plan = CoarseningPlan::through(CoarseningStep::GroupCarriers);
    let observation = at(CoarseningStep::Flat, flat_residual(1, 1), zero_relation());

    match transport_with(&observation, CoarseningStep::GroupCarriers, &plan, &context) {
        Err(TransportRefusal::CoarseningFailed(reason)) => {
            assert!(!reason.is_empty(), "the refusal carries a reason");
            assert!(
                reason.contains("carried pair"),
                "the reason names the missing pair: {reason}"
            );
        }
        other => panic!("a refused coarsening must not pass silently, got {other:?}"),
    }
}

// 8. Two observations transported to the same level give exact drift and slew.
#[test]
fn the_drift_is_then_computable_across_transported_observations() {
    let context =
        CoarseningContext::new(semantic_context()).with_transition(carry_transition("X6", "X7"));
    let plan = CoarseningPlan::through(CoarseningStep::GroupCarriers);

    let first_flat = at(CoarseningStep::Flat, flat_residual(1, 1), zero_relation());
    let second_flat = at(CoarseningStep::Flat, flat_residual(2, 4), zero_relation());

    let first = transport_with(&first_flat, CoarseningStep::GroupCarriers, &plan, &context)
        .expect("the first observation transports");
    let second = transport_with(&second_flat, CoarseningStep::GroupCarriers, &plan, &context)
        .expect("the second observation transports");

    assert_eq!(first.level, CoarseningStep::GroupCarriers);
    assert_eq!(second.level, CoarseningStep::GroupCarriers);

    let drift_slew = trajectory(&[first, second]).expect("one level computes");
    assert_eq!(drift_slew.len(), 2);
    println!(
        "transported drift/slew: [0] drift=`{}` slew=`{}`; [1] drift=`{}` slew=`{}`",
        render_shape(&drift_slew[0].drift),
        render_shape(&drift_slew[0].slew),
        render_shape(&drift_slew[1].drift),
        render_shape(&drift_slew[1].slew),
    );

    // first: coarse C, detail X7*W against zero.
    assert_eq!(
        coefficient(&drift_slew[0].drift, "C"),
        ExactInt::from_i64(1)
    );
    assert_eq!(
        monomial_coefficient(&drift_slew[0].slew, "X7", "W"),
        ExactInt::from_i64(1)
    );

    // second: coarse 2C - C = C, detail 4*X7*W - X7*W = 3*X7*W.
    assert_eq!(
        coefficient(&drift_slew[1].drift, "C"),
        ExactInt::from_i64(1)
    );
    assert_eq!(
        monomial_coefficient(&drift_slew[1].slew, "X7", "W"),
        ExactInt::from_i64(3)
    );
}

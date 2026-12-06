//! XCII.192 — exact coarsening of the arithmetic residual (TODO T11.41.0–T11.41.5).
//!
//! These tests exercise the Rust surface only.  A `CoarseningResult` is a
//! proposal; a `CoarseGraph` is a candidate.  No kernel run is performed here and
//! none is claimed.

use tekmerion::tools::arith_derive::{
    array_as_value, assess, coarsen, ghost_exponent, group_carriers, BasePoly, CoarseDefinition,
    CoarseGraph, CoarseNode, CoarseningContext, CoarseningPlan, CoarseningRefusal,
    CoarseningResult, CoarseningStep, CoarseningVerdict, ExactInt, ExponentialGhost,
    InitialisationObligation, LinearEquation, MathematicalStructure, MemoryPartition, Monomial,
    NodeId, ProgramPointId, Quantity, SemanticContextId, SemanticInterface, SemanticTransition,
    StateVersionId,
};

fn quantity(name: &str) -> Quantity {
    Quantity::value(name)
}

fn single(name: &str, coefficient: BasePoly) -> LinearEquation {
    let mut equation = LinearEquation::zero();
    equation.add_term(quantity(name), coefficient);
    equation
}

/// A semantic context bound to the preamble initialisation; every test shares
/// the same program, so the same context id is correct.
fn semantic_context() -> SemanticContextId {
    let init = InitialisationObligation::new(ProgramPointId::preamble(), StateVersionId::initial());
    SemanticContextId::of_initialisation(&init)
}

/// A transition whose two outputs (the carried words, in accumulator order) are
/// `lo` then `hi`.  Its relation only has to mention both outputs; the grouping
/// is read from the output order, never from the names.
fn carry_transition(lo: &str, hi: &str) -> SemanticTransition {
    let mut relation = LinearEquation::zero();
    relation.add_term(quantity(lo), BasePoly::constant(1));
    relation.add_term(quantity(hi), BasePoly::constant(1));
    SemanticTransition::new(relation, vec![quantity(lo), quantity(hi)])
        .expect("the two carried words occur in the relation")
}

/// The flat `madd` residual `W*X6 + B*W*X7 - B*W*X6' - B^2*W*X7'`.
fn madd_flat_residual() -> LinearEquation {
    let mut relation = LinearEquation::zero();
    relation.add_monomial(
        Monomial::product(&quantity("W"), &quantity("X6")),
        BasePoly::constant(1),
    );
    relation.add_monomial(
        Monomial::product(&quantity("W"), &quantity("X7")),
        BasePoly::base_pow(1),
    );
    relation.add_monomial(
        Monomial::product(&quantity("W"), &quantity("X6'")),
        BasePoly::base_pow(1).neg(),
    );
    relation.add_monomial(
        Monomial::product(&quantity("W"), &quantity("X7'")),
        BasePoly::base_pow(2).neg(),
    );
    relation
}

// 1. T11.41.2: the decomposition replays exactly.
#[test]
fn the_decomposition_replays_exactly() {
    let residual = madd_flat_residual();
    let context =
        CoarseningContext::new(semantic_context()).with_transition(carry_transition("X6", "X7"));
    let plan = CoarseningPlan::through(CoarseningStep::GroupCarriers);
    let result = coarsen(&residual, &plan, &context).expect("the carriers group");

    result
        .check()
        .expect("lift(coarse) + detail reconstructs the original exactly");

    // Independently reconstruct the original: coarse plus detail.
    let recomposed = result.lift().add(&result.detail);
    assert!(
        recomposed.same_as(&result.original),
        "coarse plus detail must reconstruct the original exactly"
    );
    assert!(result.detail.is_zero(), "the carriers cancel the detail");
}

// 2. T11.41.5: the (q, -q) / C = [1 1] counterexample.  The coarse row sums the
//    two components to zero while the detail keeps the residual; a coarse zero
//    is never evidence of closure.
#[test]
fn a_coarse_zero_with_nonzero_detail_is_not_evidence() {
    // r = (q, -q) with C = [1 1]: the coarse component is C·r = q + (-q) = 0,
    // and the detail (I - P C) r = r is not zero.  Recorded as the exact
    // decomposition coarse = 0, detail = r.
    let r = single("q", BasePoly::constant(1));
    let vanished = CoarseningResult {
        original: r.clone(),
        coarse: LinearEquation::zero(),
        detail: r,
        definitions: Vec::new(),
    };
    vanished
        .check()
        .expect("the trivial decomposition replays exactly");
    assert!(vanished.coarse_is_zero(), "the coarse component vanished");
    assert!(!vanished.detail.is_zero(), "the detail did not vanish");
    assert!(
        !vanished.is_evidence_of_closure(),
        "a coarse zero is never acceptance"
    );
    assert_eq!(
        assess(&vanished),
        CoarseningVerdict::CoarseZeroWithDetail,
        "the coarse zero with a nonzero detail must be reported, never dismissed"
    );

    // The same danger from the real coarsening machinery: a residual with no
    // coarse component.  Grouping the pair (lo, hi) empties the coarse form
    // while the detail survives.
    let context =
        CoarseningContext::new(semantic_context()).with_transition(carry_transition("lo", "hi"));
    let mut residual = LinearEquation::zero();
    residual.add_monomial(
        Monomial::product(&quantity("lo"), &quantity("hi")),
        BasePoly::constant(2),
    );
    let result = coarsen(
        &residual,
        &CoarseningPlan::through(CoarseningStep::GroupCarriers),
        &context,
    )
    .expect("grouping applies");
    result
        .check()
        .expect("the machinery's decomposition replays");
    assert!(result.coarse_is_zero(), "the coarse component vanished");
    assert!(!result.detail.is_zero(), "the detail survives");
    assert_eq!(
        assess(&result),
        CoarseningVerdict::CoarseZeroWithDetail,
        "the machinery reproduces the cancellation danger"
    );
    assert!(!result.is_evidence_of_closure());
}

// 3. T11.41.3: the carry pair is grouped by structure (accumulator order), not
//    by name, and a one-word carry is refused.
#[test]
fn the_carry_pair_is_grouped_by_structure_not_name() {
    let arm = group_carriers(&carry_transition("X6", "X7")).expect("the arm pair groups");
    let riscv = group_carriers(&carry_transition("r8", "r9")).expect("the riscv pair groups");

    // Both group to the same positional atom `C`.
    assert_eq!(arm.atom.render(), "C");
    assert_eq!(riscv.atom.render(), "C");

    // The structure is `lo + B*hi` in accumulator order for both, with the
    // low word coefficient 1 and the high word coefficient B.
    let b = BasePoly::base_pow(1);
    assert_eq!(
        arm.expansion.coefficient(&quantity("X6")).cloned(),
        Some(BasePoly::constant(1)),
        "the first carried word is the low word"
    );
    assert_eq!(
        arm.expansion.coefficient(&quantity("X7")).cloned(),
        Some(b.clone()),
        "the second carried word is weighted by B"
    );
    assert_eq!(
        riscv.expansion.coefficient(&quantity("r8")).cloned(),
        Some(BasePoly::constant(1)),
        "a different name, the same low-word position"
    );
    assert_eq!(
        riscv.expansion.coefficient(&quantity("r9")).cloned(),
        Some(b),
        "a different name, the same high-word position"
    );

    // A one-word carry is refused.
    let one_word =
        SemanticTransition::new(single("X6", BasePoly::constant(1)), vec![quantity("X6")])
            .expect("the single output occurs in the relation");
    match group_carriers(&one_word) {
        Err(CoarseningRefusal::NoCarriedPair { .. }) => {}
        other => panic!("a one-word carry must be refused, got {other:?}"),
    }
}

// 4. T11.41.3: the destination array is one atom, and the decomposition replays.
#[test]
fn the_array_is_one_atom() {
    let partition = MemoryPartition::new("z", "P", "i");
    let definition = array_as_value(&partition);
    assert_eq!(
        definition.atom,
        partition.whole(false),
        "the atom is the whole positional sum"
    );

    // The flat form of the partition: the positional term plus the complement.
    let mut original = LinearEquation::zero();
    original.add_term(partition.term(false), BasePoly::constant(1));
    original.add_term(partition.complement(false), BasePoly::constant(1));

    let context = CoarseningContext::new(semantic_context()).with_partition(partition);
    let plan = CoarseningPlan {
        steps: vec![CoarseningStep::ArraysAsValues],
    };
    let result = coarsen(&original, &plan, &context).expect("the array coarsens to one atom");

    result
        .check()
        .expect("the array decomposition replays exactly");
    assert_eq!(
        result.coarse.terms().len(),
        1,
        "the whole array is a single atom"
    );
    assert_eq!(
        result
            .coarse
            .coefficient(&result.definitions[0].atom)
            .cloned(),
        Some(BasePoly::constant(1)),
        "the coarse form is exactly the whole-array atom"
    );
}

// 5. T11.41.3: a ghost needs a register-dependent exponent.
#[test]
fn a_ghost_needs_a_register_dependent_exponent() {
    let register_ghost = ExponentialGhost::for_index_expression("x9", 1).expect("a ghost for x9");
    let definition =
        ghost_exponent(&register_ghost).expect("a register-dependent exponent is accepted");
    assert_eq!(
        definition.atom,
        register_ghost.quantity(),
        "the atom is the ghost W"
    );
    let rendered = definition.expansion.terms()[0].0.render();
    assert!(
        rendered.contains("2 EXP (64 * x9)"),
        "the definition unfolds W to the exponential, got `{rendered}`"
    );

    let constant_ghost =
        ExponentialGhost::for_index_expression("7", 1).expect("a ghost can name a constant");
    match ghost_exponent(&constant_ghost) {
        Err(CoarseningRefusal::NoRegisterDependentExponent { .. }) => {}
        other => panic!("a constant exponent must be refused, got {other:?}"),
    }
}

// 6. T11.41.3: the flat madd residual coarsens to one monomial per carry.
#[test]
fn the_flat_residual_coarsens_to_one_monomial_per_carry() {
    let residual = madd_flat_residual();
    let context =
        CoarseningContext::new(semantic_context()).with_transition(carry_transition("X6", "X7"));
    let result = coarsen(
        &residual,
        &CoarseningPlan::through(CoarseningStep::GroupCarriers),
        &context,
    )
    .expect("the carriers group");

    result.check().expect("the coarsening replays exactly");
    assert_eq!(
        result.coarse.terms().len(),
        2,
        "two monomials (one per carry), not four"
    );

    let mut expected = LinearEquation::zero();
    expected.add_monomial(
        Monomial::product(&quantity("W"), &quantity("C")),
        BasePoly::constant(1),
    );
    expected.add_monomial(
        Monomial::product(&quantity("W"), &quantity("C'")),
        BasePoly::base_pow(1).neg(),
    );
    assert!(
        result.coarse.same_as(&expected),
        "the coarse form is W*C - B*W*C'"
    );
}

// 7. T11.41.6.1: the coarse graph is a DAG and shares identical nodes.
#[test]
fn the_graph_is_a_dag_and_shares_nodes() {
    let mut graph = CoarseGraph::new();
    let interface = SemanticInterface {
        affected: vec!["Z".to_string()],
        ..SemanticInterface::empty()
    };
    let node =
        CoarseNode::new(MathematicalStructure::WeightedSum).with_interface(interface.clone());

    let first = graph.add(node.clone());
    let second = graph.add(node);
    assert_eq!(first, second, "adding the same node twice shares one id");
    assert_eq!(graph.len(), 1, "the duplicate was not inserted");

    let child = graph.add(CoarseNode::new(MathematicalStructure::CarryChain));
    let parent_id = graph.add(
        CoarseNode::new(MathematicalStructure::Composition)
            .with_children(vec![child])
            .with_interface(interface),
    );
    assert_eq!(
        graph.children(parent_id),
        Some([child].as_slice()),
        "the parent names its shared child"
    );
    assert!(graph.is_acyclic(), "the graph is a DAG");

    // A self-edge is a cycle and must be detected.
    let mut cyclic = CoarseGraph::new();
    let looping =
        CoarseNode::new(MathematicalStructure::Composition).with_children(vec![NodeId(0)]);
    let id = cyclic.add(looping);
    assert_eq!(id, NodeId(0));
    assert!(!cyclic.is_acyclic(), "a self-edge is a cycle, not a DAG");
}

// 8. T11.41.2: no lossy abstraction reaches a definition.
//
// A `CoarseDefinition` has exactly two fields and its only payload is a
// `LinearEquation`: there is no field or constructor that accepts a rounded
// number, a truncated form, or an opaque approximation.  The type is the
// compile-time guarantee; the test demonstrates the exactness it buys by
// lifting a coefficient above `i64::MAX` without loss.
#[test]
fn no_lossy_abstraction_reaches_a_definition() {
    let two_to_128 = ExactInt::from_u128(1u128 << 64).mul(&ExactInt::from_u128(1u128 << 64));
    let exact = BasePoly::from_exact_coeffs(vec![two_to_128]);

    let atom = quantity("C");
    let mut expansion = LinearEquation::zero();
    expansion.add_term(quantity("x"), exact.clone());
    let definition = CoarseDefinition::new(atom.clone(), expansion);

    let mut coarse = LinearEquation::zero();
    coarse.add_term(atom, BasePoly::constant(1));
    let lifted = definition.lift_term(&coarse);

    assert_eq!(
        lifted.coefficient(&quantity("x")).cloned(),
        Some(exact),
        "the exact coefficient round-trips through the definition"
    );
    assert!(!lifted.terms().is_empty(), "no term was dropped");
    // The construction above is the only way to build one: the expansion is a
    // `LinearEquation`, so a lossy abstraction cannot be attached at all.
}

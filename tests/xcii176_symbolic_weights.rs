//! T11.38.4 — symbolic exponent weights and memory-sum partition identities.
//!
//! XCII.175 obstructed the `madd` remainder split `Z_k = B^k*z_k + R` because
//! `B^i` (a *symbolic* exponent) is not a coefficient in `Z[B]`, and the split is
//! a memory-sum partition identity rather than a decoded linear transition.
//! These tests exercise the two representations that resolve it:
//!
//!  * [`SymbolicWeight`] — `B^i` is a first-class weighted atom with syntactic
//!    identity, not a [`BasePoly`] coefficient;
//!  * [`MemoryPartition`] — the partition `Σ_{j<p} B^j z_j = B^i z_i +
//!    Σ_{j<p, j≠i} B^j z_j`, admitted as a basis fact and usable by the
//!    telescope.
//!
//! No decomposition is hand-supplied: the coefficients and outcomes come from
//! `discover` over the real decoded `madd` chain.

use tekmerion::tools::arith_derive::{
    compose_body, compose_outer, discover_madd_remainder, is_deleted_sum, is_weighted_atom,
    render_relation, sum_over_bound, ArithmeticRelation, Base, BasePoly, DiscoveryOutcome,
    ExactInverseTelescoper, IndexVar, IntermediateRelation, InverseTelescoper, LinearEquation,
    LocalEquation, LoopBound, MemoryPartition, OuterLoopContract, Quantity, RemainderGhost,
    SearchBudget, SemanticTransition, Summation, SymbolicWeight, ValueTerm,
};
use tekmerion::tools::derive::Step;
use tekmerion::tools::disasm::parse_disassembly;

// ---------------------------------------------------------------------------
// The real decoded ARM `bignum_madd` chain
// ---------------------------------------------------------------------------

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

fn decoded_chain() -> (Summation, tekmerion::tools::arith_derive::OuterComposition) {
    let steps = madd_slice();
    let inner: Vec<Step> = steps
        .iter()
        .filter(|step| (0x50..0x6c).contains(&step.address))
        .cloned()
        .collect();
    let composed = match compose_body(tekmerion::tools::arith_derive::Arch::Arm, &inner) {
        tekmerion::tools::arith_derive::BodyComposition::Composed(composed) => composed,
        tekmerion::tools::arith_derive::BodyComposition::Missing(missing) => {
            panic!("the madd inner body must compose: {missing}")
        }
    };
    let bound = LoopBound::from_decoded(&steps, "arm", "x10", "N")
        .expect("the decoded inner counter bounds the inner loop");
    let summation = sum_over_bound(&composed.relation, &bound).expect("the inner recurrence sums");
    let contract = OuterLoopContract::from_decoded(&steps, "arm", "x9", "x10", "P", "N")
        .expect("the outer contract is decoded from the CFG");
    let outer = compose_outer(&summation, &contract).expect("the inner summary composes");
    (summation, outer)
}

fn replay(terms: &[IntermediateRelation]) -> LinearEquation {
    let mut relation = LinearEquation::zero();
    for term in terms {
        relation = relation.add(&term.equation.scale(&term.coefficient));
    }
    relation
}

fn weighted_atom(index: &str) -> Quantity {
    Quantity::Value(ValueTerm::WeightedAtom {
        weight: SymbolicWeight::symbolic(index),
        atom: Box::new(ValueTerm::MemoryElement {
            array: "z".to_string(),
            index: IndexVar::new(index),
            fresh: false,
        }),
    })
}

// ---------------------------------------------------------------------------
// 1. `B^i` is a weight, not a coefficient in Z[B]
// ---------------------------------------------------------------------------

#[test]
fn a_symbolic_exponent_is_a_weight_not_a_coefficient() {
    let weight = SymbolicWeight::symbolic("i");
    assert_eq!(weight.index(), Some("i"));
    assert!(
        weight.fixed_exponent().is_none(),
        "a symbolic exponent is not a concrete `B^c` and cannot be a Z[B] monomial"
    );
    assert_eq!(weight.render(Base::Exp64), "2 EXP (64 * i)");
    assert_eq!(
        weight.render(Base::Symbol),
        "B^i",
        "the symbolic weight prints as a symbolic exponent"
    );
    assert_eq!(SymbolicWeight::fixed(2).render(Base::Symbol), "B^2");
    assert!(SymbolicWeight::fixed(0).is_unit());
    assert_ne!(
        SymbolicWeight::symbolic("i"),
        SymbolicWeight::fixed(1),
        "`B^i` and `B^1` are different weights"
    );

    // Equality is syntactic on the index text.
    assert!(SymbolicWeight::symbolic("i").same_weight(&SymbolicWeight::symbolic("i")));
    assert!(!SymbolicWeight::symbolic("i").same_weight(&SymbolicWeight::symbolic("j")));

    // The weight lives on the atom; the coefficient stays a *constant* polynomial.
    let mut equation = LinearEquation::zero();
    equation.add_term(weighted_atom("i"), BasePoly::constant(1));
    equation.add_term(weighted_atom("i"), BasePoly::constant(1));
    assert_eq!(
        equation.terms().len(),
        1,
        "terms with the same weight add to one atom"
    );
    assert_eq!(
        equation.coefficient(&weighted_atom("i")),
        Some(&BasePoly::constant(2)),
        "the coefficient is a Z[B] constant; the `B^i` weight is the atom, not the coefficient"
    );

    // A different weight stays a separate term (no fabricated polynomial).
    equation.add_term(weighted_atom("j"), BasePoly::constant(1));
    assert_eq!(
        equation.terms().len(),
        2,
        "`B^i` and `B^j` do not merge into a Z[B] coefficient"
    );

    // And the typed atom round-trips through the value-term domain.
    assert_eq!(
        weighted_atom("i").render(),
        "2 EXP (64 * i) * z[i]",
        "the weighted atom renders with the symbolic exponent"
    );
    match &weighted_atom("i") {
        Quantity::Value(term) => assert!(is_weighted_atom(term)),
        other => panic!("a weighted atom is a value term, got {other:?}"),
    }
}

// ---------------------------------------------------------------------------
// 2. The partition identity is available to the telescope
// ---------------------------------------------------------------------------

#[test]
fn the_partition_identity_is_available_to_the_telescoper() {
    let partition = MemoryPartition::new("z", "p", "i");
    let identity = partition.identity(false);

    // The three atoms of `Σ_{j<p} B^j z_j = B^i z_i + Σ_{j<p, j≠i} B^j z_j`.
    let whole = partition.whole(false);
    let term = partition.term(false);
    let complement = partition.complement(false);
    assert_eq!(identity.coefficient(&whole), Some(&BasePoly::constant(1)));
    assert_eq!(identity.coefficient(&term), Some(&BasePoly::constant(-1)));
    assert_eq!(
        identity.coefficient(&complement),
        Some(&BasePoly::constant(-1))
    );

    // Factoring `B^i` out of the sum reproduces the two pieces.
    let (factored, rest) = partition.factor(false);
    assert_eq!(factored, term, "the factored term is `B^i z_i`");
    assert_eq!(rest, complement, "the rest is the deleted positional sum");
    match &term {
        Quantity::Value(value) => assert!(is_weighted_atom(value)),
        _ => panic!("the term is a weighted atom"),
    }
    assert_eq!(term.render(), "2 EXP (64 * i) * z[i]");
    match &complement {
        Quantity::Value(value) => assert!(is_deleted_sum(value)),
        _ => panic!("the complement is a deleted sum"),
    }
    assert_eq!(
        complement.render(),
        "nsum ({j | j < p} DELETE i) (\\j. 2 EXP (64 * j) * z[j])"
    );

    // `whole − term − complement` is exactly the identity.
    let mut rebuilt = LinearEquation::zero();
    rebuilt.add_term(whole.clone(), BasePoly::constant(1));
    rebuilt.add_term(term.clone(), BasePoly::constant(-1));
    rebuilt.add_term(complement.clone(), BasePoly::constant(-1));
    assert!(rebuilt.same_as(&identity));

    // Actually feed it to the telescope as a basis fact: the target is the
    // identity itself, and the solver returns it with coefficient 1.
    let mut transition_relation = LinearEquation::zero();
    transition_relation.add_term(Quantity::value("x@1"), BasePoly::constant(1));
    transition_relation.add_term(Quantity::value("x@0"), BasePoly::constant(-1));
    let transition = SemanticTransition::new(transition_relation, vec![Quantity::value("x@1")])
        .expect("a unit-output transition");
    let target = ArithmeticRelation::new(
        identity.clone(),
        vec![LocalEquation::new(
            "memory-sum partition",
            partition.identity(false),
        )],
    );
    let outcome = ExactInverseTelescoper::new().discover(
        &transition,
        &target,
        &tekmerion::tools::arith_derive::AdmissibleBasis::empty(),
        &SearchBudget::default(),
    );
    match outcome {
        DiscoveryOutcome::Candidate { decomposition, .. } => {
            assert_eq!(decomposition.len(), 1);
            assert_eq!(decomposition[0].coefficient, BasePoly::constant(1));
            assert_eq!(decomposition[0].label, "memory-sum partition");
        }
        other => panic!("the telescope must use the partition, got {other:?}"),
    }
}

// ---------------------------------------------------------------------------
// 3. The remainder is derived when the basis contains the partition
// ---------------------------------------------------------------------------

#[test]
fn the_remainder_is_derived_when_the_basis_contains_the_partition() {
    let (summation, outer) = decoded_chain();
    let discovery = discover_madd_remainder(&outer, &summation, &SearchBudget::default())
        .expect("the discovery runs on the decoded madd chain");

    // Both remainder splits (1)/(4) are now derived, not obstructed.
    for (label, outcome, relation) in [
        (
            "Z_k = B^k*z_k + R",
            &discovery.remainder,
            &discovery.relations.remainder_in,
        ),
        (
            "Z_{k+1} = B^k*z'_k + R",
            &discovery.remainder_out,
            &discovery.relations.remainder_out,
        ),
    ] {
        let decomposition = match outcome {
            DiscoveryOutcome::Candidate { decomposition, .. } => decomposition,
            other => panic!("{label} must be derived, got {other:?}"),
        };
        // The decomposition replays the target exactly.
        let combined = replay(decomposition);
        assert!(
            combined.same_as(relation),
            "{label}: the discovered decomposition replays: {} vs {}",
            render_relation(&combined, &[]),
            render_relation(relation, &[])
        );
        // It uses the admitted partition (coefficient 1) and the decode (1).
        let partition = decomposition
            .iter()
            .find(|term| term.label.contains("partition"))
            .expect("the partition is a used term");
        assert_eq!(
            partition.coefficient,
            BasePoly::constant(1),
            "{label}: the partition has coefficient 1"
        );
        let decode = decomposition
            .iter()
            .find(|term| term.label.contains("decode"))
            .expect("the decode is a used term");
        assert_eq!(decode.coefficient, BasePoly::constant(1));
        println!(
            "{label} discovered from: {}",
            decomposition
                .iter()
                .map(|term| format!(
                    "({})*[{}]",
                    term.coefficient.render(Base::Symbol),
                    term.label
                ))
                .collect::<Vec<_>>()
                .join(" + ")
        );
    }

    // The discovered split is a genuine memory-sum partition.
    let split = discovery
        .remainder_term()
        .expect("the pre-store split is derived");
    assert!(split.is_memory_partition(), "{}", split.rendered());
    assert!(split.term_is_weighted_atom());
    assert_eq!(split.exponent, discovery.relations.outer_index);
    assert!(discovery.remainder_out_term().is_some());

    // XCII.177: with the partial-sum extension (`NSUM_APPEND_ONE`) admitted as a
    // *justified* basis fact, the weighted recurrence (5) is now derived too.  It
    // remains a definitional consequence of the running-sum definition rather
    // than of the per-pass step, which is why it is admitted by the append law.
    match &discovery.weighted {
        DiscoveryOutcome::Candidate { decomposition, .. } => {
            let replay = replay(decomposition);
            assert!(
                replay.same_as(&discovery.relations.weighted),
                "relation (5) replays: {} vs {}",
                render_relation(&replay, &[]),
                render_relation(&discovery.relations.weighted, &[])
            );
            assert!(
                decomposition
                    .iter()
                    .any(|term| term.label.contains("partial-sum extension")),
                "the append law is a used term: {decomposition:?}"
            );
            println!(
                "weighted recurrence discovered from: {}",
                decomposition
                    .iter()
                    .map(|term| format!(
                        "({})*[{}]",
                        term.coefficient.render(Base::Symbol),
                        term.label
                    ))
                    .collect::<Vec<_>>()
                    .join(" + ")
            );
        }
        other => panic!("relation (5) must now be derived, got {other:?}"),
    }
}

// ---------------------------------------------------------------------------
// 4. The canonical complement is not used when the derivation succeeds
// ---------------------------------------------------------------------------

#[test]
fn the_canonical_complement_is_not_used_when_the_derivation_succeeds() {
    let (summation, outer) = decoded_chain();
    let discovery = discover_madd_remainder(&outer, &summation, &SearchBudget::default())
        .expect("the discovery runs");
    let split = discovery
        .remainder_term()
        .expect("the remainder split is derived");

    // The emitter's derivation path instantiates the discovered split.
    let derived = RemainderGhost::from_discovered(&split, "z", "i", "p", "s1");
    assert!(
        derived.is_derived(),
        "the ghost is derived, not the canonical fallback"
    );
    assert_eq!(
        derived.expression(),
        RemainderGhost::from_decoded("z", "i", "p", "s1").expression(),
        "on this chain the derived complement coincides with the canonical text"
    );

    // `emit.rs` takes the discovered branch on the `Some` arm and only falls back
    // to the canonical complement on the obstruction arm.
    let emit_source = include_str!("../src/tools/emit.rs");
    assert!(
        emit_source.contains("run.remainder_term()"),
        "the emitter asks the discovery module"
    );
    assert!(
        emit_source.contains("RemainderGhost::from_discovered"),
        "the derivation path instantiates the discovered split"
    );
    assert!(
        emit_source.contains("RemainderGhost::from_decoded"),
        "the fallback remains for the obstruction path"
    );
    // The derived constructor appears before the fallback, on the `Some` arm.
    let derived_pos = emit_source
        .find("RemainderGhost::from_discovered")
        .expect("from_discovered appears");
    let fallback_pos = emit_source
        .find("RemainderGhost::from_decoded")
        .expect("from_decoded appears");
    assert!(
        derived_pos < fallback_pos,
        "the derivation path precedes the fallback in emit.rs"
    );
}

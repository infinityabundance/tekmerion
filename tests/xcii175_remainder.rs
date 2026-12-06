//! T11.38.8 — the `madd` remainder, discovered from the decoded transitions.
//!
//! These tests run the inverse telescoper ([`discover_madd_remainder`]) over the
//! **real** decoded ARM `bignum_madd` chain — the inner summary and the outer
//! per-pass step, composed through [`compose_outer`] — and record exactly what
//! the exact solver derives and what it obstructs.  No decomposition is
//! hand-supplied: the coefficients and the outcome come from `discover`.

use tekmerion::tools::arith_derive::{
    compose_body, compose_outer, discover_madd_remainder, remainder_abbreviation, render_relation,
    sum_over_bound, Arch, Base, BodyComposition, DiscoveryOutcome, LinearEquation, LoopBound,
    OuterLoopContract, RemainderGhost, SearchBudget, Summation,
};
use tekmerion::tools::derive::Step;
use tekmerion::tools::disasm::parse_disassembly;

/// The real decoded ARM `bignum_madd` (s2n-bignum, `arm/generic/bignum_madd.S`).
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

/// The decoded inner summary `C3@N = C3@0 + P_k` and outer composition.
fn decoded_chain() -> (Summation, tekmerion::tools::arith_derive::OuterComposition) {
    let steps = madd_slice();
    let inner: Vec<Step> = steps
        .iter()
        .filter(|step| (0x50..0x6c).contains(&step.address))
        .cloned()
        .collect();
    let composed = match compose_body(Arch::Arm, &inner) {
        BodyComposition::Composed(composed) => composed,
        BodyComposition::Missing(missing) => panic!("the madd inner body must compose: {missing}"),
    };
    let bound = LoopBound::from_decoded(&steps, "arm", "x10", "N")
        .expect("the decoded inner counter bounds the inner loop");
    let summation = sum_over_bound(&composed.relation, &bound).expect("the inner recurrence sums");
    let contract = OuterLoopContract::from_decoded(&steps, "arm", "x9", "x10", "P", "N")
        .expect("the outer contract is decoded from the CFG");
    let outer = compose_outer(&summation, &contract).expect("the inner summary composes");
    (summation, outer)
}

fn replay(terms: &[tekmerion::tools::arith_derive::IntermediateRelation]) -> LinearEquation {
    let mut relation = LinearEquation::zero();
    for term in terms {
        relation = relation.add(&term.equation.scale(&term.coefficient));
    }
    relation
}

// T11.38.8/T11.38.4: the engine derives the intermediate carrier decomposition
// (relation (3) from relation (2) and the decoded per-pass step).  With the
// symbolic-weight domain, the admitted memory-sum partition, and the *justified*
// partial-sum extension (XCII.177), it derives all five relations: (1)/(4) from
// the partition + decode, (2)/(3) from the decoded step, and (5) from the append
// law `NSUM_APPEND_ONE`.
#[test]
fn the_remainder_and_the_weighted_recurrence_are_derived() {
    let (summation, outer) = decoded_chain();
    let discovery = discover_madd_remainder(&outer, &summation, &SearchBudget::default())
        .expect("the discovery runs on the decoded madd chain");

    // The inputs are the real decoded transitions.
    let decoded_step = render_relation(&discovery.relations.decoded_step, &[]);
    let decoded_inner = render_relation(&discovery.relations.decoded_inner, &[]);
    println!("decoded per-pass step: {decoded_step}");
    println!("decoded inner summary: {decoded_inner}");
    assert!(
        decoded_step.contains("x6@1") && decoded_step.contains("x7@1"),
        "the per-pass step is the decoded one: {decoded_step}"
    );
    assert!(
        decoded_inner.contains("x6@N") && decoded_inner.contains("x8@N"),
        "the inner summary is the decoded one: {decoded_inner}"
    );

    // The per-pass intermediate decomposition is derived.
    assert!(
        matches!(discovery.per_pass, DiscoveryOutcome::Candidate { .. }),
        "relations (2)/(3) are derivable, got {:?}",
        discovery.per_pass
    );

    // The remainder splits (1)/(4) are now derived from the admitted memory-sum
    // partition (`Z = B^i*z_i + R`) and the whole-array decode, not obstructed.
    for (label, outcome) in [
        ("Z_k = B^k*z_k + R", &discovery.remainder),
        ("Z_{k+1} = B^k*z'_k + R", &discovery.remainder_out),
    ] {
        match outcome {
            DiscoveryOutcome::Candidate { decomposition, .. } => {
                println!(
                    "{label} derived from: {}",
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
                assert!(
                    decomposition
                        .iter()
                        .any(|term| term.label.contains("partition")),
                    "the partition identity is a used term: {decomposition:?}"
                );
            }
            other => panic!("{label} must be derived, got {other:?}"),
        }
    }

    // XCII.177: the weighted recurrence (5) is now derived from the justified
    // partial-sum extension, which cites the registered kernel lemma
    // `NSUM_APPEND_ONE`.
    match &discovery.weighted {
        DiscoveryOutcome::Candidate { decomposition, .. } => {
            println!(
                "weighted recurrence (5) derived from: {}",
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
            assert!(
                decomposition
                    .iter()
                    .any(|term| term.label.contains("partial-sum extension")),
                "relation (5) uses the append law: {decomposition:?}"
            );
        }
        other => panic!("relation (5) must now be derived, got {other:?}"),
    }

    // The supplied basis holds the quantities actually available, and never the
    // remainder itself.
    for expected in [
        "accumulator word 1",
        "carried entry low",
        "destination limb (old)",
        "partial sum",
        "memory-array quantity",
    ] {
        assert!(
            discovery.basis_labels.iter().any(|label| label == expected),
            "the basis supplies `{expected}`: {:?}",
            discovery.basis_labels
        );
    }
    assert!(
        !discovery
            .basis_labels
            .iter()
            .any(|label| label == "remainder"),
        "the remainder is not supplied to the solver"
    );
    println!("obstruction: {:?}", discovery.obstruction_summary());
}

// T11.38.8: the discovered decomposition replays exactly — the coefficients come
// from `discover`, and the labelled combination reproduces the target relation.
#[test]
fn the_discovered_decomposition_replays_exactly() {
    let (summation, outer) = decoded_chain();
    let discovery = discover_madd_remainder(&outer, &summation, &SearchBudget::default())
        .expect("the discovery runs");
    let terms = discovery
        .per_pass_terms()
        .expect("the per-pass intermediate decomposition is discovered");

    // Two labelled relations, with the exact coefficients the solver found.
    assert_eq!(terms.len(), 2, "the decomposition has two terms: {terms:?}");
    let incoming = terms
        .iter()
        .find(|term| term.label == "A = C_k + z_k + P_k")
        .expect("the incoming carrier relation is a term");
    let step = terms
        .iter()
        .find(|term| term.label == "decoded per-pass step")
        .expect("the decoded step is the other term");
    assert_eq!(
        incoming.coefficient,
        tekmerion::tools::arith_derive::BasePoly::constant(1),
        "the incoming carrier has coefficient +1"
    );
    assert_eq!(
        step.coefficient,
        tekmerion::tools::arith_derive::BasePoly::constant(-1),
        "the decoded step has the discovered coefficient -1"
    );

    // The combination reproduces the target relation exactly.
    let combined = replay(terms);
    assert!(
        combined.same_as(&discovery.relations.carrier_out),
        "the discovered decomposition replays: {} vs {}",
        render_relation(&combined, &[]),
        render_relation(&discovery.relations.carrier_out, &[])
    );
    println!(
        "discovered decomposition: {}",
        terms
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

// T11.38.8/T11.38.4: the `emit` path no longer contains the hand-written
// `Rghost` literal.  It asks the discovery module; the remainder split is now
// *derived*, so the emitted complement is instantiated from the discovered
// split (`from_discovered`), not the canonical fallback (`from_decoded`).
#[test]
fn the_hand_written_ghost_is_no_longer_used_on_the_madd_path() {
    // The literal that used to live in `emit.rs` is gone.
    let emit_source = include_str!("../src/tools/emit.rs");
    assert!(
        !emit_source.contains("ABBREV_TAC `Rghost = nsum"),
        "the hand-written ghost literal must not appear in emit.rs"
    );
    assert!(
        emit_source.contains("discover_madd_remainder"),
        "the madd path must ask the discovery module"
    );
    assert!(
        emit_source.contains("RemainderGhost::from_decoded"),
        "the fallback ghost is built by the discovery module from decoded quantities"
    );

    // The module builds exactly the canonical complement the emitter needs.
    let ghost = RemainderGhost::from_decoded("z", "i", "p", "s1");
    let expected = "nsum ({j:num | j < p} DELETE i) (\\j. 2 EXP (64 * j) * val \
(read (memory :> bytes64 (word_add (word z) (word (8 * j)))) (s1:armstate)))";
    assert_eq!(ghost.expression(), expected, "the canonical complement");
    assert_eq!(
        remainder_abbreviation(&ghost),
        format!("TRY (ABBREV_TAC `Rghost = {expected}`) THEN "),
        "the spliced abbreviation is the module's construction"
    );

    // On the real decoded chain the remainder split is now derived, so the
    // emitter instantiates the discovered complement rather than falling back.
    let (summation, outer) = decoded_chain();
    let discovery = discover_madd_remainder(&outer, &summation, &SearchBudget::default())
        .expect("the discovery runs");
    let split = discovery
        .remainder_term()
        .expect("the remainder split is derived");
    assert!(
        split.is_memory_partition(),
        "the discovered split is a memory-sum partition: {}",
        split.rendered()
    );
    let derived = RemainderGhost::from_discovered(&split, "z", "i", "p", "s1");
    assert!(derived.is_derived(), "the ghost is derived, not a fallback");
    assert_eq!(
        derived.expression(),
        RemainderGhost::from_decoded("z", "i", "p", "s1").expression(),
        "the derived complement coincides with the canonical one on this chain"
    );
}

//! T11.34.1 / T11.31.6 — the emitted exit consumes the derived decomposition.
//!
//! XCII.176–177 derive all five `madd` relations (with justifications and no
//! obstruction) but `emit.rs` did not change, so the derivation was computed and
//! then ignored.  These tests pin the missing step: the exit tactic is generated
//! from the solved facts, the lemma is selected by the justification, and the
//! decomposition's own coefficients reach the emitted text.  An unjustified fact
//! is refused before any tactic is produced.
//!
//! These are Rust-level tests: they build the tactic string the emitter would
//! splice in.  Nothing here runs the kernel or claims a proof; the kernel capture
//! is reported in `research/receipts/xcii178-apply-decomposition.md`.

use tekmerion::tools::arith_derive::{
    compose_body, compose_outer, derived_exit_facts, discover_madd_remainder, sum_over_bound, Arch,
    BasePoly, BodyComposition, ExitFact, ExitTacticRefusal, IntermediateRelation, Justification,
    LinearEquation, LoopBound, OuterLoopContract, SearchBudget, Summation,
};
use tekmerion::tools::derive::Step;
use tekmerion::tools::disasm::parse_disassembly;
use tekmerion::tools::emit::render_derived_exit_tactic;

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

fn exit_facts() -> Vec<ExitFact> {
    let (summation, outer) = decoded_chain();
    let discovery = discover_madd_remainder(&outer, &summation, &SearchBudget::default())
        .expect("the discovery runs on the real decoded madd chain");
    derived_exit_facts(&discovery).expect("all five relations are derived and justified")
}

// ---------------------------------------------------------------------------
// 1. The tactic is generated from the derivation, not hand-written
// ---------------------------------------------------------------------------

#[test]
fn the_exit_tactic_is_generated_from_the_derived_decomposition() {
    let facts = exit_facts();

    // All five relations are present, in the order the exit applies them.
    let relations: Vec<&str> = facts.iter().map(|fact| fact.relation).collect();
    for expected in ["(1)", "(2)", "(3)", "(4)", "(5)"] {
        assert!(
            relations.contains(&expected),
            "relation {expected} is emitted: {relations:?}"
        );
    }

    // The lemma is selected by the fact's justification, not by relation number.
    let frame = facts
        .iter()
        .find(|fact| {
            fact.application
                .contains("BIGNUM_FROM_MEMORY_POINTWISE_FRAME")
        })
        .expect("the store frame cites the registered pointwise-frame lemma");
    assert_eq!(frame.relation, "(4)");
    assert_eq!(frame.justification, "kernel-lemma");

    let append = facts
        .iter()
        .find(|fact| fact.application.contains("NSUM_APPEND_ONE"))
        .expect("the weighted recurrence cites the append law");
    assert_eq!(append.relation, "(5)");
    assert_eq!(append.justification, "kernel-lemma");

    // A definitional fact emits its recorded expansion.
    let partition = facts
        .iter()
        .find(|fact| fact.relation == "(1)" && fact.justification == "definitional")
        .expect("the pre-store partition is definitional");
    assert!(
        partition
            .expansion
            .as_deref()
            .is_some_and(|expansion| expansion.contains("WeightedPartialSum")),
        "the recorded expansion is carried: {:?}",
        partition.expansion
    );

    // Rendering the facts produces the exit tactic, and the emitter consumes it.
    let tactic = render_derived_exit_tactic(&facts, "z", "i", "p", "s1", "s5", "X6");
    assert!(tactic.contains("BIGNUM_FROM_MEMORY_POINTWISE_FRAME"));
    assert!(tactic.contains("NSUM_APPEND_ONE"));
    assert!(tactic.contains("NESTED_CONSERVATION"));

    let emit_source = include_str!("../src/tools/emit.rs");
    assert!(
        emit_source.contains("derived_exit_facts"),
        "the madd path asks the derivation"
    );
    assert!(
        emit_source.contains("render_derived_exit_tactic"),
        "the madd path renders the solved facts"
    );
    assert!(
        !emit_source.contains("XCII.173: pointwise frame and nested conservation residual"),
        "the hand-written XCII.173 sequence no longer drives the madd path"
    );
}

// ---------------------------------------------------------------------------
// 2. The decomposition's coefficients reach the emitted tactic
// ---------------------------------------------------------------------------

#[test]
fn the_decomposition_coefficients_appear_in_the_emitted_tactic() {
    let (summation, outer) = decoded_chain();
    let discovery = discover_madd_remainder(&outer, &summation, &SearchBudget::default())
        .expect("the discovery runs");
    let facts = derived_exit_facts(&discovery).expect("all relations are justified");

    // The per-pass decomposition derives (3) from (2) with the decoded step
    // entering at coefficient -1; both coefficients must survive into the text.
    let step = facts
        .iter()
        .find(|fact| fact.relation == "(3)")
        .expect("the decoded per-pass step is relation (3)");
    assert_eq!(step.coefficient, "-1", "the step is subtracted");
    assert!(
        facts.iter().any(|fact| fact.coefficient == "1"),
        "the positive coefficients survive too"
    );

    assert!(
        discovery.relations.weighted_exponent().is_some(),
        "relation (5) carries a symbolic exponent"
    );

    let tactic = render_derived_exit_tactic(&facts, "z", "i", "p", "s1", "s5", "X6");
    assert!(
        tactic.contains("coefficient 1"),
        "the +1 coefficient is emitted"
    );
    assert!(
        tactic.contains("coefficient -1"),
        "the -1 coefficient is emitted"
    );
    // The nested-conservation weight is derived from the symbolic exponent.
    assert!(
        tactic.contains("2 EXP (64 * i)"),
        "the derived weight B^i is emitted: {tactic}"
    );
    assert!(
        tactic.contains("B = 2 EXP 64"),
        "the derived limb base is emitted"
    );
}

// ---------------------------------------------------------------------------
// 3. An unjustified fact cannot be emitted
// ---------------------------------------------------------------------------

#[test]
fn a_missing_justification_cannot_be_emitted() {
    let term = IntermediateRelation {
        label: "assumed remainder".to_string(),
        equation: LinearEquation::zero(),
        coefficient: BasePoly::constant(1),
        justification: Justification::Unjustified,
    };
    assert_eq!(
        ExitFact::from_relation("(1)", &term),
        Err(ExitTacticRefusal::UnjustifiedFact {
            label: "assumed remainder".to_string()
        }),
        "an unjustified fact is refused before a tactic is produced"
    );

    // The emitter only renders what `derived_exit_facts` returns, so the refusal
    // is upstream of every rendered step.
    let emit_source = include_str!("../src/tools/emit.rs");
    assert!(
        emit_source.contains("derived_exit_facts(run).ok()"),
        "the emitter gates rendering on the justified-fact construction"
    );
}

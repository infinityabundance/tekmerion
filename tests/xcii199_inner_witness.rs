//! XCII.199 — the inner `NESTED_CONSERVATION` witnesses are not guessed.
//!
//! The live `madd` capture leaves goal 0 as
//! `exists A C Zi. A = C + Zi + D /\ A = B*C' + znew /\
//!  B^i*C + (B^i*Zi + Rghost) = c + S`.
//! Two candidate instantiations were tested against the sealed kernel (the
//! transcript is in `research/receipts/xcii199-inner-witness.md`):
//!
//!  1. `C = 2 EXP 64 * h0 + l0`;
//!  2. `C = 2 EXP 64 * val (read X7 s0) + val (read X6 s0)`.
//!
//! Neither closed the goal.  The first attempt reverted under the surrounding
//! `TRY`; the second discharged `A`/`P2` but left the P1 and P3 premises
//! (`GOAL index=1` and `GOAL index=0` in the transcript) with the post-store
//! states `s2`/`s3`/`s5` on one side and the pre-store `s0`/`s1` hypotheses on
//! the other.  The state indices are per-instruction step counts and cannot be
//! derived from the decoded plan (`kernel`, `roles`, `body`, `steps`, `outer`,
//! `summation`) that the emitter has.
//!
//! These tests therefore pin the negative result: the rendered exit still ends
//! in the uninstantiated `MATCH_MP_TAC ... NESTED_CONSERVATION`, with no
//! `EXISTS_TAC` witness and no routine literal.  If a later change ever derives
//! the witnesses, this test must be replaced by one that asserts the derived
//! instantiation instead.

use tekmerion::tools::arith_derive::{
    compose_body, compose_outer, derived_exit_facts, discover_madd_remainder, sum_over_bound, Arch,
    BodyComposition, LoopBound, OuterLoopContract, SearchBudget, Summation,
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

fn exit_facts() -> Vec<tekmerion::tools::arith_derive::ExitFact> {
    let (summation, outer) = decoded_chain();
    let discovery = discover_madd_remainder(&outer, &summation, &SearchBudget::default())
        .expect("the discovery runs on the real decoded madd chain");
    derived_exit_facts(&discovery).expect("all five relations are derived and justified")
}

#[test]
fn the_conservation_step_is_left_uninstantiated() {
    let facts = exit_facts();
    let tactic = render_derived_exit_tactic(&facts, "z", "i", "p", "s1", "s5", "X6");

    // The conclusion is still reached through the kernel lemma, so the residual
    // is the same three-premise obligation the capture reports.
    assert!(
        tactic.contains("TRY (MATCH_MP_TAC (REWRITE_RULE[GSYM ADD1] NESTED_CONSERVATION))"),
        "the exit ends in the uninstantiated nested-conservation match: {tactic}"
    );

    // No existential witness was guessed for A, C or Zi.
    assert!(
        !tactic.contains("EXISTS_TAC"),
        "no witness is emitted for the undetermined existentials: {tactic}"
    );
    assert!(
        !tactic.contains("MAP_EVERY EXISTS_TAC"),
        "no multi-witness instantiation is emitted: {tactic}"
    );

    // The register reads that would have to name the post-store states are not
    // hard-coded: the emitter only knows the low register (`X6`) and the two
    // simulation states, not the per-instruction states `s2`/`s3` the witnesses
    // need.
    assert!(
        !tactic.contains("X7") && !tactic.contains("X8"),
        "the carry registers above the low word are not guessed: {tactic}"
    );
    assert!(
        !tactic.contains("h0") && !tactic.contains("l0"),
        "no literal incoming carry is hard-coded: {tactic}"
    );
}

#[test]
fn the_emitter_keeps_the_default_and_adds_the_derived_witness() {
    let source = include_str!("../src/tools/emit.rs");
    // The seven-argument form still defaults to the uninstantiated match; that
    // is the form `the_conservation_step_is_left_uninstantiated` renders.
    assert!(
        source.contains("\"TRY (MATCH_MP_TAC (REWRITE_RULE[GSYM ADD1] NESTED_CONSERVATION))\""),
        "the source keeps the uninstantiated default carrier"
    );
    // XCII.203 added the carrier-aware variant, which derives the `A` witness
    // from the role map (the register names and step states are format
    // arguments, not a guessed `madd` sequence).
    assert!(
        source.contains("2 EXP 64 * (2 EXP 64 * val (read {high} s{high_state})"),
        "the derived `A` witness is not wired into the emitter"
    );
}

//! XCII.200 — the inner `madd` exit stability block is not emitted.
//!
//! XCII.199 left the `madd` inner-exit residual with two premises the 120
//! residual hypotheses cannot bridge: P1 compares the accumulator at `s1` with
//! the goal's `read X8 s3` / `read X7 s2` / reads at `s5`, and P3 compares the
//! conservation at `s1` with the goal's `nsum` reads at `s5`.  The missing facts
//! were expected to be register/array stability across the exit steps:
//!
//!  * `read X7 s2 = read X7 s1`   (the store does not touch the middle word);
//!  * `read X8 s3 = read X8 s1`   (the store and `mov l,h` do not touch the top
//!    word);
//!  * `read (memory :> bytes (word x,8 * m)) s5 = … s1` and the same for `y`
//!    (the preserved source regions do not change).
//!
//! XCII.200 emitted those four facts as labelled cut subgoals before the
//! carrier instantiation and captured one sealed run.  The transcript is in
//! `research/receipts/xcii200-stability.md`; the outcome is:
//!
//!  * the two **source-region** facts proved (`ASM_REWRITE_TAC[]` closes each
//!    because both sides are hypothesis-equal to `a`/`b`);
//!  * the two **register** facts did **not** prove (they are the residual
//!    `GOAL index=3` `read X8 s3 = read X8 s1` and `GOAL index=4`
//!    `read X7 s2 = read X7 s1`).  The residual 120 hypotheses contain only the
//!    written-register facts (`read X6 s3 = read X7 s2`, `read X7 s4 =
//!    read X8 s3`, …) and one *whole-exit* `MAYCHANGE … s0 s5`; there is no
//!    per-step `MAYCHANGE`/state equation and no `MATCH_MP_TAC`-able
//!    `MAYCHANGE ==> read` frame lemma in the prelude.  The facts are
//!    unobtainable from the residual context, and the capture that assumed them
//!    (as cuts) still left P1/P3 open because the `nsum` at `s5` is not rewritten
//!    by the region equality alone.
//!
//! Because the experiment is negative, `src/tools/emit.rs` was restored to its
//! pre-experiment state and this test pins that: the stability block is absent
//! and the carrier step still ends in the uninstantiated
//! `MATCH_MP_TAC … NESTED_CONSERVATION`.  If a later change derives the register
//! facts (e.g. by preserving the per-step transition equations), this test must
//! be replaced by one that asserts the derived instantiation instead.

use tekmerion::tools::arith_derive::{
    compose_body, compose_outer, sum_over_bound, Arch, ArrayRole, BodyComposition,
    BodyDecomposition, KernelPlan, LoopBound, OuterLoopContract, RegisterRole, StateRoleMap,
};
use tekmerion::tools::derive::Step;
use tekmerion::tools::disasm::parse_disassembly;
use tekmerion::tools::emit::inner_padown_close;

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

fn decoded_chain() -> (
    tekmerion::tools::arith_derive::Summation,
    tekmerion::tools::arith_derive::OuterComposition,
) {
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

fn kernel() -> KernelPlan {
    KernelPlan {
        exec: "BIGNUM_MADD_EXEC".to_string(),
        state: "s".to_string(),
        outer_index: "k".to_string(),
        body_index: "i".to_string(),
        outer_extent: "p".to_string(),
        outer_head: "pc + 0x10".to_string(),
        outer_test: "pc + 0x84".to_string(),
        inner_head: "pc + 0x50".to_string(),
        inner_test: "pc + 0x70".to_string(),
        result: "z".to_string(),
        operand_a: "a".to_string(),
        operand_b: "b".to_string(),
        operand_c: "c".to_string(),
        len_m: "m".to_string(),
        len_n: "n".to_string(),
        len_p: "p".to_string(),
    }
}

fn body() -> BodyDecomposition {
    BodyDecomposition {
        prologue: (5, 20),
        inner: (21, 29),
        epilogue: (30, 34),
        accumulate: vec![20, 22, 23, 24],
    }
}

fn roles() -> StateRoleMap {
    StateRoleMap::new("s", "s0")
        .with_rename("P", "p")
        .with_array(
            "x1",
            ArrayRole::limb("x1", "word z")
                .with_count("p")
                .with_original("c"),
        )
        .with_array(
            "x3",
            ArrayRole::limb("x3", "word x")
                .with_count("m")
                .with_source_value("a"),
        )
        .with_array(
            "x5",
            ArrayRole::limb("x5", "word y")
                .with_count("n")
                .with_source_value("b"),
        )
        .with_register(
            "x9",
            RegisterRole::Counter {
                register: "X9".to_string(),
            },
        )
        .with_register(
            "x6",
            RegisterRole::Word {
                register: "X6".to_string(),
            },
        )
        .with_register(
            "x7",
            RegisterRole::Word {
                register: "X7".to_string(),
            },
        )
        .with_register(
            "x8",
            RegisterRole::Word {
                register: "X8".to_string(),
            },
        )
        .with_entry_ghost("x6", "l0")
        .with_entry_ghost("x7", "h0")
        .with_entry_ghost("x8", "c0")
}

fn render() -> String {
    let steps = madd_slice();
    let (summation, outer) = decoded_chain();
    let inner = "ENSURES_WHILE_PADOWN_TAC `N:num` `0` `pc + 0x50` `pc + 0x70` \
                `\\p1:num s. T`";
    inner_padown_close(
        "BIGNUM_MADD_EXEC",
        &kernel(),
        &body(),
        inner,
        &steps,
        &roles(),
        &outer,
        &summation,
    )
}

#[test]
fn the_stability_block_is_not_emitted() {
    let tactic = render();
    // The XCII.200 experiment was reverted: none of its four facts is emitted.
    assert!(
        !tactic.contains("component=stability"),
        "the XCII.200 experimental stability identity is present:\n{tactic}"
    );
    assert!(
        !tactic.contains("read X7 s2 = read X7 s1"),
        "the unprovable middle-word stability fact is emitted:\n{tactic}"
    );
    assert!(
        !tactic.contains("read X8 s3 = read X8 s1"),
        "the unprovable top-word stability fact is emitted:\n{tactic}"
    );
    assert!(
        !tactic.contains("read (memory :> bytes (word x,8 * m)) s5"),
        "the source-region stability fact is emitted:\n{tactic}"
    );
    assert!(
        !tactic.contains("read (memory :> bytes (word y,8 * n)) s5"),
        "the source-region stability fact is emitted:\n{tactic}"
    );
}

#[test]
fn the_carrier_step_still_ends_uninstantiated() {
    let tactic = render();
    assert!(
        tactic.contains("TRY (MATCH_MP_TAC (REWRITE_RULE[GSYM ADD1] NESTED_CONSERVATION))"),
        "the exit still ends in the uninstantiated nested-conservation match:\n{tactic}"
    );
    // No carrier witness was guessed for the undetermined existentials.  (The
    // earlier store-containment step legitimately uses `MAP_EVERY EXISTS_TAC`
    // for the containing region, so match the carrier witness shape, not the
    // tactic name.)
    assert!(
        !tactic.contains("MAP_EVERY EXISTS_TAC [`2 EXP 64 * (2 EXP 64 * val (read X8 s3)"),
        "no carrier existential witness is emitted:\n{tactic}"
    );
    assert!(
        !tactic.contains("`2 EXP 64 * h0 + l0`"),
        "no guessed incoming-carry witness is emitted:\n{tactic}"
    );
    assert!(
        !tactic.contains("2 EXP 64 * (2 EXP 64 * val (read X8 s3)"),
        "the XCII.200 experimental witness is not left in the emitter:\n{tactic}"
    );
}

#[test]
fn the_emitter_source_keeps_the_pre_experiment_step() {
    let source = include_str!("../src/tools/emit.rs");
    assert!(
        source.contains(
            "TRY (MATCH_MP_TAC (REWRITE_RULE[GSYM ADD1] NESTED_CONSERVATION)) ] ] THEN ALL_TAC"
        ),
        "the source keeps the uninstantiated conservation step"
    );
    assert!(
        !source.contains("component=stability"),
        "the XCII.200 experimental stability block is not left in the emitter"
    );
    assert!(
        !source.contains("2 EXP 64 * h0 + l0`"),
        "the XCII.200 experimental carrier witness is not left in the emitter"
    );
}

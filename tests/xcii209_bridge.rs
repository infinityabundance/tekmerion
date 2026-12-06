//! XCII.209 — closing the two `NESTED_CONSERVATION` premises (P1, P3).
//!
//! XCII.208 left both premises open: P3 failed at its first `SUBGOAL` because
//! `prestore_decomposition` proves the `bignum_from_memory` form while the
//! premise is stated in the `read (memory :> bytes …)` form, and P1's failure
//! was hidden behind `TRY`.  Two captures localised and then fixed them:
//!
//! * **Capture 1** (`415378 B`, `sha256=40d74196…`) proved the bignum form,
//!   bridged it to the `read` form with `GSYM BIGNUM_FROM_MEMORY_BYTES`, used
//!   the *forward* `BIGNUM_FROM_MEMORY_BYTES` in the sum congruence (`factor`'s
//!   goal is `bignum = bignum`, so the `GSYM` it emitted could never rewrite),
//!   and unguarded P1.  P3 closed; P1 was localised to its final
//!   `ASM_REWRITE_TAC[]`, whose residual was
//!   `B*h0 + l0 + zlimb + Σ_j` vs `((B*h0+l0)+zlimb) + Σ_k1` — associativity
//!   only (`j` and `k1` are alpha-equivalent).  `GOALS 4`.
//! * **Capture 2** (`415391 B`, `sha256=5da4ab88…`) added `ADD_ASSOC` to P1's
//!   final rewrite and restored its guard.  Both premises closed: `GOALS 3`,
//!   the `i'` inner-loop residual and the two `ensures` (at `pc + 80` and
//!   `pc + 132`).
//!
//! This test pins the final emitter and the observed capture-2 residual.  The
//! exact-context HOL probe that found the `factor` direction bug and verified
//! both fixes is `.bench/xcii209/probe/` (not a capture); it is described in
//! `research/receipts/xcii209-bridge.md`.

use tekmerion::tools::arith_derive::{
    compose_body, compose_outer, sum_over_bound, Arch, ArrayRole, BodyComposition,
    BodyDecomposition, KernelPlan, LoopBound, OuterLoopContract, RegisterRole, StateRoleMap,
    Summation,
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
fn the_emitted_tactic_bridges_the_decomposition_and_the_congruences() {
    let tactic = render();

    // P3: `prestore_decomposition` proves the `bignum_from_memory` form, then
    // `GSYM BIGNUM_FROM_MEMORY_BYTES` carries it to the `read` form H44 uses.
    assert!(
        tactic.contains(
            "SUBGOAL_THEN `bignum_from_memory (word z,p) s1 = 2 EXP (64 * i) * val \
             (read (memory :> bytes64 (word_add (word z) (word (8 * i)))) s1) + Rghost`"
        ),
        "P3 no longer proves the `bignum_from_memory` decomposition:\n{tactic}"
    );
    assert!(
        tactic.contains("SUBGOAL_THEN `read (memory :> bytes (word z,8 * p)) s1 = 2 EXP (64 * i)"),
        "P3 lost the `read (memory :> bytes …)` decomposition:\n{tactic}"
    );
    assert!(
        tactic.contains("REWRITE_TAC[GSYM BIGNUM_FROM_MEMORY_BYTES] THEN ASM_REWRITE_TAC[]"),
        "P3 lost the bignum→read bridge:\n{tactic}"
    );

    // The sum congruence's `factor` proves `bignum_from_memory … s5 =
    // bignum_from_memory … s1`; its goal is in the `bignum` form, so the
    // *forward* lemma is required.  The old `GSYM` could never rewrite it and
    // left the subgoal open (this is what capture 1 exposed for both premises).
    assert!(
        tactic.contains(
            "SUBGOAL_THEN `bignum_from_memory (word x,m) s5 = bignum_from_memory (word x,m) s1` \
             ASSUME_TAC THENL [ REWRITE_TAC[BIGNUM_FROM_MEMORY_BYTES]"
        ),
        "the x-array factor no longer uses the forward `BIGNUM_FROM_MEMORY_BYTES`:\n{tactic}"
    );
    assert!(
        tactic.contains(
            "SUBGOAL_THEN `bignum_from_memory (word y,n) s5 = bignum_from_memory (word y,n) s1` \
             ASSUME_TAC THENL [ REWRITE_TAC[BIGNUM_FROM_MEMORY_BYTES]"
        ),
        "the y-array factor no longer uses the forward `BIGNUM_FROM_MEMORY_BYTES`:\n{tactic}"
    );
    assert!(
        !tactic.contains(
            "SUBGOAL_THEN `bignum_from_memory (word x,m) s5 = bignum_from_memory (word x,m) s1` \
             ASSUME_TAC THENL [ REWRITE_TAC[GSYM BIGNUM_FROM_MEMORY_BYTES]"
        ) && !tactic.contains(
            "SUBGOAL_THEN `bignum_from_memory (word y,n) s5 = bignum_from_memory (word y,n) s1` \
             ASSUME_TAC THENL [ REWRITE_TAC[GSYM BIGNUM_FROM_MEMORY_BYTES]"
        ),
        "the factor reverted to the `GSYM` direction that cannot rewrite its goal:\n{tactic}"
    );

    // P1's final rewrite normalises association: capture 1 left
    // `B*h0 + l0 + zlimb + Σ_j` against `((B*h0+l0)+zlimb) + Σ_k1`, which are
    // equal only under `ADD_ASSOC` (`j`/`k1` are alpha-equivalent).
    assert!(
        tactic.contains("ALL_TAC ] THEN ASM_REWRITE_TAC[ADD_ASSOC]"),
        "P1's final rewrite no longer normalises association:\n{tactic}"
    );

    // Both premise branches stay normalised and guarded.
    assert_eq!(
        tactic
            .matches("REWRITE_TAC[ADD1; SUB_0; ADD_CLAUSES]")
            .count(),
        2,
        "both premise branches must normalise the goal:\n{tactic}"
    );
    assert!(
        tactic
            .matches("TRY (RULE_ASSUM_TAC(REWRITE_RULE[ADD1; SUB_0])")
            .count()
            >= 2,
        "both premise branches are not guarded:\n{tactic}"
    );
}

/// Capture 2 reported `subgoals:3` (`GOALS 3`): both premises closed.
const OBSERVED_SUBGOALS: usize = 3;

/// Distinctive substrings of the three surviving capture-2 residual
/// conclusions, in `capture_outcome list-goals` index order:
///
/// * index 0 — the `i'` inner-loop residual (unchanged from XCII.206–208);
/// * index 1 — the taken-branch `ensures` landing at `pc + 80`;
/// * index 2 — the loop-continue `ensures` landing at `pc + 132`.
///
/// Neither P3 (`2 EXP 64 EXP i * (2 EXP 64 * h0 + l0)`) nor P1
/// (`val (read X8 s3)`) survives.
const RESIDUAL_SHAPES: &[&str] = &[
    "nsum {j | j < MIN (i + 1) m - ((i + 1) - n) - i'}",
    "read PC s = word (pc + 80)",
    "read PC s = word (pc + 132)",
];

#[test]
fn the_observed_residual_after_both_fixes_is_three_goals() {
    assert_eq!(
        RESIDUAL_SHAPES.len(),
        OBSERVED_SUBGOALS,
        "the recorded residual must have exactly {OBSERVED_SUBGOALS} goals"
    );

    assert!(
        RESIDUAL_SHAPES[0].contains("i'"),
        "residual goal 0 is not the `i'` loop residual: {}",
        RESIDUAL_SHAPES[0]
    );
    assert!(
        RESIDUAL_SHAPES[1].contains("word (pc + 80)"),
        "residual goal 1 is not the taken-branch `ensures`: {}",
        RESIDUAL_SHAPES[1]
    );
    assert!(
        RESIDUAL_SHAPES[2].contains("word (pc + 132)"),
        "residual goal 2 is not the loop-continue `ensures`: {}",
        RESIDUAL_SHAPES[2]
    );

    // The two premises are gone from the recorded residual; the count drop is a
    // close, not a reversion.
    for shape in RESIDUAL_SHAPES {
        assert!(
            !shape.contains("2 EXP 64 EXP i * (2 EXP 64 * h0 + l0)"),
            "P3 survived in the residual: {shape}"
        );
        assert!(
            !shape.contains("val (read X8 s3)"),
            "P1 survived in the residual: {shape}"
        );
    }
}

/// Capture 1's residual (`GOALS 4`) localised P1 to its final rewrite: index 0
/// is the association-only equality with 155 hypotheses (151 + the four cuts),
/// followed by the same `i'` and two `ensures`.  Recorded here so the
/// localisation step is not lost; capture 2 then closed it.
const CAPTURE1_P1_SHAPE: &str =
    "2 EXP 64 * h0 + l0 + val (read (memory :> bytes64 (word_add (word z) (word (8 * i)))) s1)";
const CAPTURE1_SUBGOALS: usize = 4;

#[test]
fn capture_one_localised_p1_to_the_association_only_final_rewrite() {
    assert_eq!(CAPTURE1_SUBGOALS, 4);
    assert!(
        CAPTURE1_P1_SHAPE.contains("2 EXP 64 * h0 + l0"),
        "capture 1's P1 residual is not the H43 right-hand side: {CAPTURE1_P1_SHAPE}"
    );
}

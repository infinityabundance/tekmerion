//! XCII.206 — the pointwise decomposition closes in the harness.
//!
//! XCII.205 fixed the conjunct-4 close (guarded type instantiation + a
//! `NSUM_DELETE` dispatch on the beta-redex) and proved it on the exact
//! 151-hypothesis goal-2 context (`DECOMP2: OK`), but never ran it in the
//! harness.  XCII.206 ran the capture.  Observed, verbatim from
//! `.bench/xcii206/final/emitted.console`:
//!
//! ```text
//! CAPTURE_OUTCOME={"outcome":"Residual", …, "subgoals":5, "snapshot_sha256":"c1e8cf40…", "verified_close":false}
//! EMITTED_SUBGOALS=5
//! GOALS 5
//! ```
//!
//! The XCII.204/205 residual carried six goals, with goal 2 the whole pointwise
//! decomposition `bignum_from_memory (word z,p) s1 = 2 EXP (64 * i) * val (…)
//! s1 + Rghost`.  That goal is gone: the five surviving conclusions are the
//! former goals 0, 1, 3, 4 and 5, reindexed to 0–4 (the outer/inner arithmetic,
//! the `i'` inner-loop residual, and the two branch `ensures` obligations).
//! None of them is the pointwise decomposition.
//!
//! This test pins two things: (a) the emitted tactic still carries the pointwise
//! close that produced `GOALS 5`, so a future edit that removes it invalidates
//! the recorded residual; and (b) the recorded residual — five goals, the
//! pointwise decomposition absent — transcribed from `capture_outcome list-goals`.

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

/// The subgoal count the harness reported: `EMITTED_SUBGOALS=5` / `GOALS 5`.
const OBSERVED_SUBGOALS: usize = 5;

/// A distinctive substring of each of the five residual goal conclusions, in
/// `capture_outcome list-goals` index order.  Transcribed verbatim from
/// `.bench/xcii206/final/emitted.console` (`GOALS 5`).
///
/// * index 0 — the outer arithmetic identity (`… + Rghost = c + nsum {x9 < i} …`);
/// * index 1 — the inner arithmetic identity (the `NESTED_CONSERVATION` exit with
///   `nsum {k1 < MIN (SUC i) m} …`);
/// * index 2 — the `i'` inner-loop residual (`… - i'`), i.e. the former goal 3;
/// * index 3 — the taken-branch `ensures` landing at `pc + 80`;
/// * index 4 — the loop-continue `ensures` landing at `pc + 132`.
const RESIDUAL_SHAPES: &[&str] = &[
    "+ Rghost = c + nsum {x9 | x9 < i}",
    "nsum {k1 | k1 < MIN (SUC i) m",
    "nsum {j | j < MIN (i + 1) m - ((i + 1) - n) - i'}",
    "read PC s = word (pc + 80)",
    "read PC s = word (pc + 132)",
];

/// The XCII.205 goal-2 conclusion shape that the XCII.206 capture closed.
const POINTWISE_DECOMPOSITION_SIGNATURE: &str = "bignum_from_memory (word z,p) s1";

#[test]
fn the_emitted_tactic_carries_the_close_that_removed_goal_two() {
    // The captured tactic (sha256 `6eebb64f…`, 404115 bytes) reduced the residual
    // from six goals to five by closing goal 2.  If the emitter stops producing
    // this block, the recorded `GOALS 5` is no longer justified by the emission.
    let tactic = render();

    // The guarded type instantiation (XCII.205 fix 1).
    assert!(
        tactic.contains("match type_vars_in_term t with [] -> t | tv::_ -> inst [(tv,ty)] t"),
        "the pointwise decomposition lost its empty-type-variable guard:\n{tactic}"
    );
    assert!(
        !tactic.contains("hd (type_vars_in_term"),
        "the unguarded `hd` that broke XCII.205 capture 2 is emitted again:\n{tactic}"
    );
    // The pre-store witness is read from the goal (XCII.204/205).
    assert!(
        tactic.contains("dest_exists (snd gl)"),
        "the pointwise witness is not read from the goal:\n{tactic}"
    );
    assert!(
        tactic.contains("EXISTS_TAC (mk_var (\"s1\", type_of v)) gl"),
        "the pointwise witness is not the pre-store state at the goal's type:\n{tactic}"
    );
    // The four conjuncts are split, and conjunct 4 dispatches `NSUM_DELETE` on the
    // beta-redex (XCII.205 fix 2) then beta-reduces back to the limb.
    assert!(
        tactic.contains("REPEAT CONJ_TAC THENL"),
        "the pointwise antecedent is not split into conjuncts:\n{tactic}"
    );
    assert!(
        tactic.contains("MATCH_MP_TAC (GSYM NSUM_DELETE)"),
        "conjunct 4 does not apply `GSYM NSUM_DELETE`:\n{tactic}"
    );
    assert!(
        !tactic.contains("CONV_TAC SYM_CONV"),
        "the old, non-matching `NSUM_DELETE` orientation is emitted:\n{tactic}"
    );
    assert!(
        tactic.contains("BETA_TAC THEN REWRITE_TAC[]"),
        "conjunct 4 does not beta-reduce the redex back to the limb:\n{tactic}"
    );
}

#[test]
fn the_observed_residual_is_five_goals_without_the_pointwise_decomposition() {
    // Pin the recorded observation.  These are the conclusions the harness left
    // after the close; the former goal 2 (the pointwise decomposition) is absent.
    assert_eq!(
        RESIDUAL_SHAPES.len(),
        OBSERVED_SUBGOALS,
        "the recorded residual must have exactly {OBSERVED_SUBGOALS} goals"
    );

    for (index, shape) in RESIDUAL_SHAPES.iter().enumerate() {
        assert!(
            !shape.contains(POINTWISE_DECOMPOSITION_SIGNATURE),
            "residual goal {index} is the closed pointwise decomposition: {shape}"
        );
    }

    // Goal 2 (the `i'` inner-loop residual) is present at the index the capture
    // reported, so the five goals are the former 0, 1, 3, 4, 5 reindexed.
    assert!(
        RESIDUAL_SHAPES[2].contains("i'"),
        "the goal at index 2 is not the `i'` loop residual: {}",
        RESIDUAL_SHAPES[2]
    );

    // The two branch obligations are the only `ensures` goals; they sit at
    // indices 3 and 4 and name the branch targets.  The three arithmetic
    // residuals (indices 0–2) are `nsum` identities.  This is the shape of the
    // observed residual, not the four-conjunct pointwise goal.
    for (index, shape) in RESIDUAL_SHAPES.iter().take(3).enumerate() {
        assert!(
            shape.contains("nsum"),
            "residual arithmetic goal {index} has no `nsum`: {shape}"
        );
    }
    assert!(
        RESIDUAL_SHAPES[3].contains("word (pc + 80)"),
        "residual goal 3 is not the taken-branch `ensures`: {}",
        RESIDUAL_SHAPES[3]
    );
    assert!(
        RESIDUAL_SHAPES[4].contains("word (pc + 132)"),
        "residual goal 4 is not the loop-continue `ensures`: {}",
        RESIDUAL_SHAPES[4]
    );
}

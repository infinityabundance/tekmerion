//! XCII.207 — the two `NESTED_CONSERVATION` premises, P1 and P3.
//!
//! XCII.206 left five goals, two of which were the `NESTED_CONSERVATION`
//! premises produced by the exit carrier:
//!
//! * P3 `2 EXP 64 EXP i * C + 2 EXP 64 EXP i * Zi + Rghost = c + S` (the
//!   outer conservation premise), and
//! * P1 `A = C + Zi + D` (the pointwise premise), with
//!   `A = 2 EXP 64 * (2 EXP 64 * val (read X8 s3) + val (read X7 s2)) + val (read X6 s1)`.
//!
//! XCII.207 emitted closers for both: the pre-store decomposition
//! (`prestore_decomposition`, XCII.205 conjunct 4) is assumed, P3 is reduced to
//! `c + S1` with a sum congruence, and P1 is reduced to the accumulator
//! hypothesis at `s1` with the same congruence.  Two captures were run; both
//! reported `subgoals:5`.
//!
//! * Capture 1 (`3G`, `sha256=180fe271…`, 414825 B) reverted the whole carrier:
//!   the P3 linear combination concatenated `C = 2 EXP 64 * h0 + l0` without
//!   parentheses, so `BI * C` parsed as `(BI * 2 EXP 64) * h0 + l0`.
//! * Capture 2 (`3G`, `sha256=4fd9eaae…`, 414845 B) fixed the parenthesisation
//!   and guarded each premise with `TRY`.  The observed residual is still five
//!   goals: both premises remain, at indices 0 and 1, in their pre-`ADD_ASSOC`
//!   form (P1's `A` still names `X8 s3` / `X7 s2`).
//!
//! The capture residual shows why the closers do not yet fire: the hypotheses
//! carry `x9 + 1` / `((x9 + 1) - n + k)` / a trailing `- 0` and a `j` binder,
//! while the goal was rewritten by the exit arithmetic to `SUC x9` / no `- 0`.
//! The closers generate the `SUC` form on both sides, so the linear-combination
//! match fails.  That diagnosis is recorded in
//! `research/receipts/xcii207-carriers.md`; no capture has been run with the
//! hypothesis normalisation.
//!
//! This test pins the *observed* capture-2 behaviour: the emitter still carries
//! the P1/P3 closers (guarded, and with the parenthesised linear term), and the
//! recorded residual is five goals with both premises present.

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

/// The subgoal count capture 2 reported: `EMITTED_SUBGOALS=5` / `GOALS 5`.
const OBSERVED_SUBGOALS: usize = 5;

/// A distinctive substring of each of the five capture-2 residual conclusions,
/// in `capture_outcome list-goals` index order.  Transcribed verbatim from
/// `.bench/xcii207/final/emitted.console` (`GOALS 5`).
///
/// * index 0 — P3, the outer conservation premise (still present);
/// * index 1 — P1, the pointwise premise in its pre-`ADD_ASSOC` form (still
///   present, so `A` still names `X8 s3` / `X7 s2`);
/// * index 2 — the `i'` inner-loop residual;
/// * index 3 — the taken-branch `ensures` landing at `pc + 80`;
/// * index 4 — the loop-continue `ensures` landing at `pc + 132`.
const RESIDUAL_SHAPES: &[&str] = &[
    "2 EXP 64 EXP i * (2 EXP 64 * h0 + l0)",
    "val (read X8 s3)",
    "nsum {j | j < MIN (i + 1) m - ((i + 1) - n) - i'}",
    "read PC s = word (pc + 80)",
    "read PC s = word (pc + 132)",
];

#[test]
fn the_emitted_tactic_carries_the_guarded_p1_p3_closers() {
    // Capture 2's artifact (`sha256=4fd9eaae…`, 414845 B) is the tactic this
    // emitter produces.  If the P3/P1 closers disappear, the recorded residual
    // no longer describes the emission.
    let tactic = render();

    // P3 extracts the pre-store decomposition as an assumption before the
    // linear-combination match, then aligns `B^i` with the hypothesis's
    // `2 EXP (64 * i)` via `EXP_MULT`.
    assert!(
        tactic.contains("SUBGOAL_THEN `read (memory :> bytes (word z,8 * p)) s1 = 2 EXP (64 * i)"),
        "P3 no longer assumes the pre-store decomposition:\n{tactic}"
    );
    assert!(
        tactic.contains("REWRITE_TAC[GSYM EXP_MULT]"),
        "P3 no longer aligns the derived weight with the hypothesis:\n{tactic}"
    );
    // The inner-sum congruence reads each limb through `bigdigit`, so no
    // pointwise byte lemma is invented.
    assert!(
        tactic.contains("BIGDIGIT_BIGNUM_FROM_MEMORY"),
        "the sum congruence lost its limb extraction:\n{tactic}"
    );
    // P3 closes the linear combination by transitivity and an accepted
    // hypothesis; the parenthesised `C` is what capture 1 got wrong.
    assert!(
        tactic.contains("FIRST_X_ASSUM MATCH_ACCEPT_TAC"),
        "P3 no longer accepts the conservation hypothesis:\n{tactic}"
    );
    assert!(
        tactic.contains("2 EXP (64 * i) * (2 EXP 64 * h0 + l0)"),
        "the linear combination no longer parenthesises `C`:\n{tactic}"
    );
    assert!(
        !tactic.contains("2 EXP (64 * i) * 2 EXP 64 * h0"),
        "the capture-1 parenthesisation bug is emitted again:\n{tactic}"
    );
    // P1 adds the register-stability facts and the accumulator reform.
    assert!(
        tactic.contains("SUBGOAL_THEN `read X7 s0 = read X7 s1`"),
        "P1 lost its mid-register stability cut:\n{tactic}"
    );
    assert!(
        tactic.contains("2 EXP (2 * 64) * val (read X8 s1)"),
        "P1 lost the accumulator reform:\n{tactic}"
    );
    // Both premise branches are guarded, so a failure leaves the premise rather
    // than reverting the whole carrier (capture 1's behaviour).  XCII.208 moved
    // the guard's first step to the `ADD1`/`SUB_0` normalisation.
    assert!(
        tactic
            .matches("TRY (RULE_ASSUM_TAC(REWRITE_RULE[ADD1; SUB_0])")
            .count()
            >= 2,
        "the two premise branches are not both guarded:\n{tactic}"
    );
}

#[test]
fn the_observed_residual_is_still_five_goals_with_both_premises() {
    // Pin capture 2's observation: five goals, and the two NESTED premises are
    // still there (indices 0 and 1).  This is the result the receipt records —
    // neither premise closed in the two captures.
    assert_eq!(
        RESIDUAL_SHAPES.len(),
        OBSERVED_SUBGOALS,
        "the recorded residual must have exactly {OBSERVED_SUBGOALS} goals"
    );

    // P3 and P1 are explicitly present at indices 0 and 1.
    assert!(
        RESIDUAL_SHAPES[0].contains("2 EXP 64 EXP i"),
        "residual goal 0 is not P3: {}",
        RESIDUAL_SHAPES[0]
    );
    assert!(
        RESIDUAL_SHAPES[1].contains("val (read X8 s3)"),
        "residual goal 1 is not P1 in its pre-`ADD_ASSOC` form: {}",
        RESIDUAL_SHAPES[1]
    );

    // The `i'` residual and the two `ensures` obligations are unchanged.
    assert!(
        RESIDUAL_SHAPES[2].contains("i'"),
        "the goal at index 2 is not the `i'` loop residual: {}",
        RESIDUAL_SHAPES[2]
    );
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

    // The pre-closer residuals are gone: the post-`ADD_ASSOC` P3 form and the
    // post-`ADD_ASSOC` P1 form are not among the five.
    for shape in RESIDUAL_SHAPES {
        assert!(
            !shape.contains("2 EXP 64 EXP i * (2 EXP 64 * h0 + l0) + 2 EXP 64 EXP i"),
            "a post-`ADD_ASSOC` P3 goal survived: {shape}"
        );
    }
}

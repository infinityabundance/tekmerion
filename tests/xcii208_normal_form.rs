//! XCII.208 — normalising the `NESTED_CONSERVATION` premises before matching.
//!
//! XCII.207 emitted closers for the two exit-carrier premises (P1 `A = C + Zi +
//! D` and P3 `B^i*C + (B^i*Zi + rest) = c + S`) but neither fired: the exit
//! arithmetic leaves the premise goal in the `SUC` form (`MIN (SUC x9) m`,
//! `SUC x9 - n + k1`), while the carrier hypotheses are stated in the `x + 1`
//! form, and H43 additionally carries a trailing `- 0`:
//!
//! * H44 (conservation): `nsum {x9 | x9 < i} (… MIN (x9 + 1) m - ((x9 + 1) - n)
//!   … (x9 + 1) - n + k …)`;
//! * H43 (accumulator): `… nsum {j | j < MIN (i + 1) m - ((i + 1) - n) - 0} …`.
//!
//! The XCII.207 diagnosis is in `research/receipts/xcii207-carriers.md`.  XCII.208
//! normalises the premise *goal and hypotheses* into the `x + 1` form
//! (`RULE_ASSUM_TAC(REWRITE_RULE[ADD1; SUB_0])` then
//! `REWRITE_TAC[ADD1; SUB_0; ADD_CLAUSES]`) and emits every generated index in
//! that same form before the closers match.
//!
//! This test pins the emitted normal form.  The observed residual of the XCII.208
//! captures is pinned separately below: both captures reported `subgoals:5`, and
//! the residual snapshot was byte-identical to XCII.207's.  Neither premise
//! closed.  Capture 1 also exposed a precedence bug in the first normal-form
//! attempt: with HOL's `+` (16, right) / `-` (18, left) fixities, the emitted
//! `x9 + 1 - n + k1` parsed as `x9 + ((1 - n) + k1)`.  Capture 2 parenthesises
//! every `+ 1` (`(x9 + 1) - n + k1`) but the residual did not change, so the
//! branches fail before the corrected indices are used.  The next-step diagnosis
//! is in `research/receipts/xcii208-normal-form.md`.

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
fn the_carrier_normalises_the_goal_and_hypotheses_before_matching() {
    let tactic = render();

    // XCII.208: both premise branches normalise the hypotheses (`ADD1` turns
    // `SUC x` into `x + 1`; `SUB_0` removes H43's trailing `- 0`) and the goal.
    assert!(
        tactic.contains("RULE_ASSUM_TAC(REWRITE_RULE[ADD1; SUB_0])"),
        "the carrier no longer normalises the hypotheses:\n{tactic}"
    );
    assert_eq!(
        tactic
            .matches("REWRITE_TAC[ADD1; SUB_0; ADD_CLAUSES]")
            .count(),
        2,
        "both premise branches must normalise the goal:\n{tactic}"
    );

    // The generated indices are in the hypotheses' `x + 1` form.  The `(x + 1)`
    // parentheses are load-bearing: `+` binds looser than `-`, so
    // `x + 1 - n + k1` would parse as `x + ((1 - n) + k1)`.
    assert!(
        tactic.contains("MIN (x9 + 1) m - ((x9 + 1) - n)"),
        "P3's outer sum is not in the `x + 1` normal form:\n{tactic}"
    );
    assert!(
        tactic.contains("(x9 + 1) - n + k1"),
        "P3's inner index is not in the `x + 1` normal form:\n{tactic}"
    );
    assert!(
        tactic.contains("MIN (i + 1) m - ((i + 1) - n)"),
        "P1's per-pass sum is not in the `x + 1` normal form:\n{tactic}"
    );
    assert!(
        tactic.contains("(i + 1) - n + k1"),
        "P1's per-pass index is not in the `x + 1` normal form:\n{tactic}"
    );

    // A bare `x9 + 1 - n` would parse as `x9 + (1 - n)` under HOL's
    // `+` (16, right) / `-` (18, left) fixities; the emitted index must be the
    // parenthesised `(x9 + 1) - n`.
    assert!(
        !tactic.contains("x9 + 1 - n + k1") && !tactic.contains("m - (x9 + 1 - n)"),
        "an unparenthesised `+ 1` index is emitted:\n{tactic}"
    );

    // The old `SUC` form is no longer emitted for these sums.  The strings are
    // specific to the carrier, so the inlined prelude lemmas cannot produce
    // them.
    for stale in [
        "MIN (SUC x9)",
        "MIN (SUC i)",
        "SUC x9 - n + k1",
        "SUC i - n + k1",
    ] {
        assert!(
            !tactic.contains(stale),
            "stale `SUC` normal form `{stale}` is still emitted:\n{tactic}"
        );
    }

    // The closers themselves are unchanged: P3 still accepts the conservation
    // hypothesis, and P1 still relates the goal's `A` to H43's accumulator.
    assert!(
        tactic.contains("FIRST_X_ASSUM MATCH_ACCEPT_TAC"),
        "P3 no longer accepts the conservation hypothesis:\n{tactic}"
    );
    assert!(
        tactic.contains("SUBGOAL_THEN `read X7 s0 = read X7 s1`"),
        "P1 lost its mid-register stability cut:\n{tactic}"
    );

    // Both branches stay guarded, so a failure leaves the premise instead of
    // reverting the whole carrier.
    assert!(
        tactic
            .matches("TRY (RULE_ASSUM_TAC(REWRITE_RULE[ADD1; SUB_0])")
            .count()
            >= 2,
        "both premise branches are not normalised and guarded:\n{tactic}"
    );
}

/// The subgoal count both XCII.208 captures reported: `EMITTED_SUBGOALS=5` /
/// `GOALS 5`.
const OBSERVED_SUBGOALS: usize = 5;

/// Distinctive substrings of the surviving residual conclusions, in
/// `capture_outcome list-goals` index order.  Capture 2's residual snapshot
/// (`sha256=77ff9b08…`, 28909 B) is byte-identical to XCII.207 capture 2's: the
/// normal form did not remove either premise.
///
/// * index 0 — P3, the outer conservation premise, still in `SUC` form;
/// * index 1 — P1, the pointwise premise, still naming `X8 s3` / `X7 s2`;
/// * index 2 — the `i'` inner-loop residual;
/// * index 3 — the taken-branch `ensures` at `pc + 80`;
/// * index 4 — the loop-continue `ensures` at `pc + 132`.
const RESIDUAL_SHAPES: &[&str] = &[
    "2 EXP 64 EXP i * (2 EXP 64 * h0 + l0)",
    "val (read X8 s3)",
    "nsum {j | j < MIN (i + 1) m - ((i + 1) - n) - i'}",
    "read PC s = word (pc + 80)",
    "read PC s = word (pc + 132)",
];

#[test]
fn the_observed_residual_after_normal_form_is_still_five_goals() {
    // Both captures closed neither premise.  The count is not a close: the two
    // `TRY` branches reverted, leaving the premises exactly as they were.
    assert_eq!(
        RESIDUAL_SHAPES.len(),
        OBSERVED_SUBGOALS,
        "the recorded residual must have exactly {OBSERVED_SUBGOALS} goals"
    );

    // P3 and P1 are both still present (indices 0 and 1 in the reversed print
    // order `capture_outcome` reports).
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

    // The count is five both before and after the XCII.208 normalisation, so
    // the change did not reduce the obligations; it only fixed the emitted
    // index normal form.
    assert_eq!(
        OBSERVED_SUBGOALS, 5,
        "the observed count is not a reduction"
    );
}

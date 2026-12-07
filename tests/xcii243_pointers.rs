//! XCII.243 (T11.45.2) — the `madd` prologue's three pointer/index equalities.
//!
//! XCII.242 left goal 0 as exactly three word identities (the `X14`, `X15` and
//! `X10` facts of the inner invariant).  A raw `CONV_TAC WORD_RULE` cannot decide
//! them: the operands still carry the decoded `csel` `if` forms and `MIN`, and
//! `word_sub`/`word_shl` need their natural-value bridges.  This module pins the
//! close that was added to the prologue split:
//!
//! * [`MADD_VAL_CSEL_MIN`]/[`MADD_VAL_CSEL_SUB`] relate each `if` to `MIN`/`sub`;
//! * `word_sub (word i) (word MN)` is read as `word (i + (2^64 - MN))` through
//!   `VAL_WORD_SUB`/`VAL_WORD_EQ`;
//! * `word_shl` through `WORD_SHL_WORD`, the single modular offset `+7*2^64`
//!   through `MOD_EQ`, and the rest through `WORD_RULE`.
//!
//! The recorded capture is `Residual` at **one** subgoal: goal 0 (the three
//! equalities) closes and only goal 1 (the zero-trip conservation) remains,
//! snapshot `4ab45cda…` / 52805 B.  The evaluator is not run because the
//! capture is not `Closed`.

use std::sync::Mutex;

use tekmerion::tools::arith_derive::{
    compose_body, compose_outer, sum_over_bound, Arch, ArrayRole, BodyComposition,
    BodyDecomposition, KernelPlan, LoopBound, OuterLoopContract, RegisterRole, StateRoleMap,
    Summation,
};
use tekmerion::tools::derive::Step;
use tekmerion::tools::disasm::parse_disassembly;
use tekmerion::tools::emit::{inner_padown_close_checked, MADD_PROLOGUE_UNGUARDED_ENV};

/// Serialise the renders because the diagnostic mode reads the process
/// environment.
static ENV_LOCK: Mutex<()> = Mutex::new(());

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
  68: adc x8, xzr, xzr\n\
  6c: subs x10, x10, #1\n\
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
        accumulate: vec![6, 7, 8, 22, 23, 24],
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
    let inner = "ENSURES_WHILE_PADOWN_TAC `N:num` `0` `pc + 0x50` `pc + 0x70` \\p1:num s. T";
    inner_padown_close_checked(
        "BIGNUM_MADD_EXEC",
        &kernel(),
        &body(),
        inner,
        &steps,
        &roles(),
        &outer,
        &summation,
    )
    .expect("the non-strict construction must succeed")
}

/// The committed prologue closes the three pointer equalities with the inline
/// `csel` bridges, `VAL_WORD_SUB`, `WORD_SHL_WORD`, `MOD_EQ` and `WORD_RULE`,
/// appended after the guarded accumulator/bound split.
#[test]
fn the_pointer_equalities_close_with_the_csel_and_word_bridges() {
    let _g = ENV_LOCK.lock().unwrap();
    std::env::remove_var(MADD_PROLOGUE_UNGUARDED_ENV);
    let tactic = render();

    // The inline `csel` lemmas already drive the branch decision; the pointer
    // close reuses them for the three if-forms.
    assert!(
        tactic.contains("MADD_VAL_CSEL_MIN") && tactic.contains("MADD_VAL_CSEL_SUB"),
        "the csel bridges are not in scope for the pointer close"
    );
    // The `word_sub (word i) (word MN)` natural-value bridge.
    assert!(
        tactic.contains(
            "[ REWRITE_TAC[GSYM VAL_EQ; VAL_WORD_SUB] THEN ASM_SIMP_TAC[VAL_WORD_EQ; DIMINDEX_64]"
        ),
        "the right pointer does not bridge `word_sub` through `VAL_WORD_SUB`"
    );
    // The single modular offset is dropped with `MOD_EQ`.
    assert!(
        tactic.contains(
            "MATCH_MP_TAC (ISPECL [`8 * ((i + 1) - MIN (i + 1) m) + 2 EXP 64 - 8 + 7 * 2 EXP 64`"
        ),
        "the right pointer does not drop its `7*2^64` offset with `MOD_EQ`"
    );
    // The scalar `lsl` is expanded to multiplication before the ring proof.
    assert!(
        tactic.contains("REWRITE_TAC[WORD_SHL_WORD]"),
        "the pointer close does not expand `word_shl` with `WORD_SHL_WORD`"
    );
    // The accumulator/bound split stays guarded; the pointer close is appended
    // after it, not wrapped in the same `TRY`.
    assert!(
        tactic.contains("THEN TRY ( CONJ_TAC"),
        "the accumulator/bound split is not guarded"
    );
    // The bounded arithmetic (only specific hypotheses) replaced the
    // all-hypothesis `ASM_ARITH_TAC` that aborted the 6 G capture.
    assert!(
        !tactic.contains("REWRITE_TAC[MIN] THEN COND_CASES_TAC THEN ASM_ARITH_TAC"),
        "the pointer close still discharges every hypothesis through ASM_ARITH_TAC"
    );
    assert!(
        tactic.contains("UNDISCH_TAC `MIN (i + 1) m <= i + 1`"),
        "the right pointer does not use the bounded `MIN <= i+1` fact"
    );
}

/// In diagnostic mode each pointer branch names itself, so a failed close is an
/// observable residual step rather than a silent revert.
#[test]
fn the_diagnostic_pointer_close_is_step_tagged() {
    let _g = ENV_LOCK.lock().unwrap();
    std::env::set_var(MADD_PROLOGUE_UNGUARDED_ENV, "1");
    let tactic = render();
    std::env::remove_var(MADD_PROLOGUE_UNGUARDED_ENV);

    for step in ["pointer_x14", "pointer_x15", "pointer_x10"] {
        assert!(
            tactic.contains(&format!("XCII242 FAIL step={step}")),
            "the diagnostic pointer close does not tag step {step}"
        );
    }
    assert!(
        !tactic.contains("THEN TRY ( CONJ_TAC"),
        "the diagnostic pointer close is still guarded"
    );
}

/// The recorded capture is `Residual` at **one** subgoal: goal 0 (the three
/// pointer/index equalities) closes, only goal 1 (zero-trip conservation) stays.
#[test]
fn the_recorded_capture_pins_the_reduced_count() {
    let receipt = std::fs::read_to_string("research/receipts/xcii243-pointers.md")
        .expect("the receipt exists");
    assert!(receipt.contains("\"outcome\":\"Residual\""));
    assert!(receipt.contains("\"subgoals\":1"));
    assert!(
        receipt.contains("4ab45cda0b33852d94cea1ee1d90917554f8c41eadf03d36a871d16c73b8ee4b"),
        "the recorded snapshot is not the XCII.243 capture"
    );
    assert!(receipt.contains("\"snapshot_bytes\":52805"));
    assert!(receipt.contains("EMITTED_SUBGOALS=1"));
    // Goal 0 is gone; only goal 1 (591 hypotheses) remains.
    assert!(receipt.contains("GOALS 1"));
    assert!(receipt.contains("The evaluator is `not run`") || receipt.contains("not run"));
}

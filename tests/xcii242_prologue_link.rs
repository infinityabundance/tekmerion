//! XCII.242 (T11.45.1) — the prologue accumulator link.
//!
//! XCII.239 emitted a guarded close that reverted: the residual was byte-identical
//! to XCII.238.  Instrumenting the close unguarded showed the exact failing step:
//! the `n2` claim `2 EXP 64 * bitval carry_s2 + val sum_s2 = val (read X6 s0) + z`
//! printed with `sum_s2 : ?word` (an invented type variable), so it could never
//! match the `int64` retained equation.  The fix pins the word types with
//! `(sum_s2:int64)`/`(sum_s3:int64)`, rewrites the goal with the `s16 -> s0`
//! transport instead of only assuming it, and applies the fold through a fully
//! instantiated `ISPECL` (with `VAL_WORD_BITVAL`) rather than `MATCH_MP_TAC` +
//! `EXISTS_TAC`, which cannot instantiate the premise-only `b2`.
//!
//! With the fix the guarded capture is `Residual` at **two** subgoals, but the
//! snapshot changes from XCII.238's `035e110c…` / 117402 B to
//! `42a2ce9b…` / 117063 B: goal 0 is reduced to the three pointer/index
//! equalities (the accumulator and both entry bounds close).  Goal 1 is
//! untouched.  The evaluator is not run because the capture is not `Closed`.
//!
//! A diagnostic mode (`TEKMERION_MADD_PROLOGUE_UNGUARDED`) emits the close
//! unguarded and tags each step with a `FAIL_TAC`, printing a marker before each
//! step, so the capture names the failing step instead of reverting.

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
    let inner = "ENSURES_WHILE_PADOWN_TAC `N:num` `0` `pc + 0x50` `pc + 0x70` \
                `\\p1:num s. T`";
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

/// The guarded close now pins the word types, rewrites the `s16 -> s0` transport
/// into the goal, and instantiates the fold through `ISPECL`.
#[test]
fn the_accumulator_close_pins_types_and_instantiates_the_fold() {
    let _g = ENV_LOCK.lock().unwrap();
    std::env::remove_var(MADD_PROLOGUE_UNGUARDED_ENV);
    let tactic = render();

    assert!(
        tactic.contains("val (sum_s2:int64)"),
        "the n2/m2 claims do not pin sum_s2 to int64"
    );
    assert!(
        tactic.contains("val (sum_s3:int64)"),
        "the n3/m3 claims do not pin sum_s3 to int64"
    );
    // The transport must rewrite the goal, not merely be assumed.
    assert!(
        tactic.contains(
            "SUBGOAL_THEN `val (read (memory :> bytes64 (word_add (word z) (word (8 * i)))) s16) = \
             val (read (memory :> bytes64 (word_add (word z) (word (8 * i)))) s0)` \
             (fun th -> REWRITE_TAC[th])"
        ),
        "the zpost step does not rewrite the goal with the s16 -> s0 transport"
    );
    // The fold is fully instantiated, so the premise-only `b2` is supplied too.
    assert!(
        tactic.contains("MATCH_MP_TAC (ISPECL [`val (read X7 s0)`; `val (read X6 s0)`;"),
        "the fold is not applied through a fully instantiated ISPECL"
    );
    assert!(
        tactic.contains("MADD_ACC_FOLD) THEN ASM_REWRITE_TAC[VAL_BOUND_64; VAL_WORD_BITVAL]"),
        "the fold does not discharge the b3 premise with VAL_WORD_BITVAL"
    );
    assert!(
        !tactic.contains("MADD_ACC_FOLD THEN MAP_EVERY EXISTS_TAC"),
        "the broken MATCH_MP_TAC + EXISTS_TAC fold idiom is still emitted"
    );
    // The committed path keeps the all-or-revert guard.
    assert!(
        tactic.contains("THEN TRY ( CONJ_TAC"),
        "the committed close is not guarded"
    );
}

/// The diagnostic mode drops the guard and tags each step so a capture names the
/// failing step instead of reverting.
#[test]
fn the_diagnostic_mode_is_unguarded_and_step_tagged() {
    let _g = ENV_LOCK.lock().unwrap();
    std::env::set_var(MADD_PROLOGUE_UNGUARDED_ENV, "1");
    let tactic = render();
    std::env::remove_var(MADD_PROLOGUE_UNGUARDED_ENV);

    for step in [
        "zpost",
        "h0",
        "l0",
        "n2",
        "n3",
        "m2",
        "m3",
        "word_fact",
        "fold",
    ] {
        assert!(
            tactic.contains(&format!("XCII242 FAIL step={step}")),
            "the diagnostic close does not tag step {step}"
        );
        assert!(
            tactic.contains(&format!("===XCII242 MARK {step}===")),
            "the diagnostic close does not mark step {step}"
        );
    }
    assert!(
        !tactic.contains("THEN TRY ( CONJ_TAC"),
        "the diagnostic close is still guarded"
    );
}

/// The recorded capture is `Residual` at two subgoals, but the snapshot is
/// reduced from XCII.238's full prologue conjunction to goal 0's three
/// pointer/index equalities.
#[test]
fn the_recorded_capture_reduces_goal_zero() {
    let receipt = std::fs::read_to_string("research/receipts/xcii242-prologue-link.md")
        .expect("the receipt exists");
    assert!(receipt.contains("\"outcome\":\"Residual\""));
    assert!(receipt.contains("\"subgoals\":2"));
    assert!(receipt.contains("42a2ce9bad18658fa478e3c5ab7d4157d05cf1d415c0577106847d06fffcc8f9"));
    assert!(receipt.contains("\"snapshot_bytes\":117063"));
    assert!(receipt.contains("EMITTED_SUBGOALS=2"));
    assert!(receipt.contains("XCII242 FAIL step=n2"));
    assert!(receipt.contains("The evaluator is `not run`"));
}

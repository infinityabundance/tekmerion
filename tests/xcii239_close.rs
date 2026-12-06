//! XCII.239 (T11.44.6) — the prologue accumulator close.
//!
//! The XCII.238 residual was blocked because `ACCUMULATE_ARITH_TAC` keeps the
//! real carry equation but drops the boolean link to the literal comparison.
//! This change emits a guarded close that recovers the link (`MADD_ADC_CARRY`),
//! folds the two equations at their literal `bitval` spelling
//! (`MADD_ACC_FOLD`) and discharges the accumulator conjunct and the two entry
//! bounds.  Each branch either closes or `THEN NO_TAC` aborts the split, so a
//! partial close reverts to the previous conjunction rather than growing the
//! residual.
//!
//! The recorded capture (`research/receipts/xcii239-close.md`) is `Residual` at
//! **two** subgoals with a snapshot byte-identical to XCII.238
//! (`035e110c…`): the close is emitted but reverts, and the zero-trip ghost was
//! not landed.  No evaluator is run.

use std::sync::Mutex;

use tekmerion::tools::arith_derive::{
    compose_body, compose_outer, sum_over_bound, Arch, ArrayRole, BodyComposition,
    BodyDecomposition, KernelPlan, LoopBound, OuterLoopContract, RegisterRole, StateRoleMap,
    Summation,
};
use tekmerion::tools::derive::Step;
use tekmerion::tools::disasm::parse_disassembly;
use tekmerion::tools::emit::inner_padown_close_checked;

/// Serialise the render tests because the strict experiment reads the process
/// environment (the checked form consults it).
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

/// The prologue accumulator close is emitted, with the two recovery lemmas and
/// the all-or-revert `THEN NO_TAC` guard.
#[test]
fn the_prologue_accumulator_close_is_emitted_and_guarded() {
    let _g = ENV_LOCK.lock().unwrap();
    let tactic = render();
    assert!(
        tactic.contains("XCII.239 prologue accumulator"),
        "the prologue accumulator close is not emitted"
    );
    assert!(
        tactic.contains("let MADD_ADC_CARRY = prove"),
        "the carry-link lemma is missing"
    );
    assert!(
        tactic.contains("let MADD_ACC_FOLD = prove"),
        "the fold lemma is missing"
    );
    assert!(
        tactic.contains("THEN TRY ( CONJ_TAC"),
        "the close is not guarded by an all-or-revert TRY"
    );
    assert!(
        tactic.contains("THEN NO_TAC"),
        "the close does not abort a partial split"
    );
    // The close is keyed to the decoded adds/adcs pair, not a routine name.
    assert!(
        tactic.contains("carry_s2") && tactic.contains("carry_s3"),
        "the close does not name the retained carry chain"
    );
}

/// The recorded capture is `Residual` at two subgoals with the XCII.238
/// snapshot, and no evaluator was run.
#[test]
fn the_recorded_capture_is_residual_at_two() {
    let receipt =
        std::fs::read_to_string("research/receipts/xcii239-close.md").expect("the receipt exists");
    assert!(receipt.contains("\"outcome\":\"Residual\""));
    assert!(receipt.contains("\"subgoals\":2"));
    assert!(receipt.contains("035e110c91a72b6b43dd352085d597795e57ddda139c7abb5821a2ee85e58b94"));
    assert!(receipt.contains("EMITTED_SUBGOALS=2"));
    assert!(receipt.contains("verified_close\":false"));
    assert!(receipt.contains("The evaluator is `not run`"));
}

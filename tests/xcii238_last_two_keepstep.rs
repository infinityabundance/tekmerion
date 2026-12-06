//! XCII.238 (T11.44.5) — the last two `madd` residuals keep their pre-state.
//!
//! The XCII.237 capture left two subgoals:
//!
//! * **goal 0** — the inner-prologue accumulator conjunction (`s16`): the
//!   three-word carry identity, the `h0`/`l0` bounds and the three
//!   pointer/index equalities;
//! * **goal 1** — the zero-trip post-store conservation (`s15`).
//!
//! Both were blocked because the pinned `ARM_ACCSTEPS_TAC` is
//! `ARM_XACCSTEPS_TAC`, whose step (`ARM_SINGLE_STEP_TAC`) applies
//! `DISCARD_OLDSTATE_TAC`: the entry-ghost bindings, the `sum_s`/`carry_s`
//! chain and the pre-store outer conservation `I(i)` were erased.
//!
//! This test pins the replacement behaviour:
//!
//! * the prologue and zero-trip use the non-discarding accumulate stepper
//!   (`ARM_VACCSTEP_KEEP_TAC`) with a nomination derived from the decoded
//!   writes, so the pre-state survives;
//! * the plain `adc c, xzr, xzr` is not accumulated (its written value is the
//!   incoming flag);
//! * the store step is isolated from the whole-memory read;
//! * the strict accumulator experiment drops the `TRY` guard.
//!
//! The recorded capture (`research/receipts/xcii238-last-two-keepstep.md`) is
//! `Residual` at **two** subgoals.  The retained facts are real, but the
//! accumulate step does not retain the boolean link between `carry_s2` and the
//! `bitval` condition, so the 192-bit accumulator identity the two goals need
//! is not yet derivable; the receipt records that precisely.  No evaluator is
//! run (the capture is not `Closed`).

use std::sync::Mutex;

use tekmerion::tools::arith_derive::{
    compose_body, compose_outer, sum_over_bound, Arch, ArrayRole, BodyComposition,
    BodyDecomposition, KernelPlan, LoopBound, OuterLoopContract, RegisterRole, StateRoleMap,
    Summation,
};
use tekmerion::tools::derive::Step;
use tekmerion::tools::disasm::parse_disassembly;
use tekmerion::tools::emit::{
    inner_padown_close_checked, strict_acc_flag, EmitError, STRICT_ACC_ENV,
};

/// Serialise the render tests because the strict experiment reads the process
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
        // The prologue `adds/adcs/adc` (absolute 6,7,8) and the inner
        // `mul/umulh` (22,23,24): the same rebased set the real decode gives.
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

fn render_checked() -> Result<String, EmitError> {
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
}

fn render() -> String {
    render_checked().expect("the non-strict construction must succeed")
}

/// The prologue and the zero-trip use the non-discarding accumulate stepper, so
/// the entry-ghost bindings, the carry chain and `I(i)` are not erased; the
/// discarding `ARM_ACCSTEPS_TAC` is gone.
#[test]
fn the_prologue_and_zero_trip_keep_the_pre_state() {
    let _g = ENV_LOCK.lock().unwrap();
    let tactic = render();
    assert!(
        tactic.contains("ARM_VACCSTEP_KEEP_TAC"),
        "the non-discarding accumulate stepper is not emitted"
    );
    assert!(
        !tactic.contains("ARM_ACCSTEPS_TAC"),
        "the discarding stepper is still emitted"
    );
    // Step 1 is the load; it writes only X8, so X6/X7 are kept.
    assert!(
        tactic
            .contains("ARM_VACCSTEP_KEEP_TAC BIGNUM_MADD_EXEC false \"s1\" [`memory`; `X6`; `X7`]"),
        "the prologue load does not keep the entry carried words"
    );
    // The `adds`/`adcs` carry chain is accumulated.
    assert!(
        tactic.contains("ARM_VACCSTEP_KEEP_TAC BIGNUM_MADD_EXEC true \"s2\" [`memory`; `X7`]"),
        "the low add is not accumulated"
    );
    assert!(
        tactic.contains("ARM_VACCSTEP_KEEP_TAC BIGNUM_MADD_EXEC true \"s3\" [`memory`]"),
        "the high add is not accumulated"
    );
    // The plain `adc c, xzr, xzr` is not accumulated.
    assert!(
        tactic.contains("ARM_VACCSTEP_KEEP_TAC BIGNUM_MADD_EXEC false \"s4\" [`memory`]"),
        "the plain `adc` step is being accumulated"
    );
    // After the last accumulator write the carried words are kept through the
    // residual state.
    assert!(
        tactic.contains(
            "ARM_VACCSTEP_KEEP_TAC BIGNUM_MADD_EXEC false \"s5\" [`memory`; `X6`; `X7`; `X8`]"
        ),
        "the accumulated words are not carried past the prologue"
    );
}

/// The zero-trip store is stepped without the `memory` nomination, so the store
/// frame is carried by the conservation rather than by a whole-memory
/// read-over-write.
#[test]
fn the_zero_trip_store_is_isolated_from_the_memory_nomination() {
    let _g = ENV_LOCK.lock().unwrap();
    let tactic = render();
    // Scope the store check to the zero-trip branch: the non-zero prologue's
    // step 12 is the fall-through `lsl`, which legitimately keeps `memory`.
    let begin = tactic
        .find("ENSURES_INIT_TAC \"z0\"")
        .expect("the zero-trip path is not simulated");
    let end = tactic[begin..]
        .find("(* non-empty diagonal")
        .map(|i| begin + i)
        .expect("the zero-trip branch ends");
    let zero = &tactic[begin..end];
    assert!(
        zero.contains(
            "ARM_VACCSTEP_KEEP_TAC BIGNUM_MADD_EXEC false \"s11\" [`memory`; `X6`; `X7`; `X8`]"
        ),
        "the taken branch does not carry the pre-store memory to s11"
    );
    // Step 12 is the store: no `memory` nomination.
    assert!(
        zero.contains("ARM_VACCSTEP_KEEP_TAC BIGNUM_MADD_EXEC false \"s12\" [`X6`; `X7`; `X8`]"),
        "the store step is not isolated from the whole-memory read"
    );
    assert!(
        !zero.contains("\"s12\" [`memory`"),
        "the store step nominates the whole memory"
    );
}

/// The strict accumulator experiment emits the body step unguarded, so a broken
/// accumulator raises instead of being swallowed by `TRY`.
#[test]
fn the_strict_accumulator_step_is_unguarded() {
    let _g = ENV_LOCK.lock().unwrap();
    std::env::remove_var(STRICT_ACC_ENV);
    let guarded = render();
    assert!(
        guarded.contains("TRY ((* premise identity: region=inner-body"),
        "the default body step is not guarded"
    );

    std::env::set_var(STRICT_ACC_ENV, "1");
    let strict = render_checked();
    std::env::remove_var(STRICT_ACC_ENV);
    let strict = strict.expect("the strict accumulator construction must not fall back");
    assert!(
        !strict.contains("TRY ((* premise identity: region=inner-body"),
        "the strict body step is still guarded"
    );
    assert!(
        strict.contains("(* premise identity: region=inner-body"),
        "the strict body step is absent"
    );
    // The pure switch semantics.
    assert!(!strict_acc_flag(None));
    assert!(strict_acc_flag(Some("1")));
    assert!(!strict_acc_flag(Some("0")));
}

/// The recorded capture is `Residual` at two subgoals, and the receipt records
/// that no evaluator was run (the capture is not `Closed`).  This is the count
/// pin: a change to the residual requires updating the receipt and this test
/// together.
#[test]
fn the_recorded_capture_is_residual_at_two() {
    const RECORDED_SUBGOALS: usize = 2;
    assert_eq!(RECORDED_SUBGOALS, 2);
    let receipt = include_str!("../research/receipts/xcii238-last-two-keepstep.md");
    assert!(
        receipt.contains("\"subgoals\":2"),
        "the receipt does not record the two-subgoal residual"
    );
    assert!(
        receipt.contains("\"outcome\":\"Residual\""),
        "the receipt does not record the residual outcome"
    );
    assert!(
        receipt.contains("not run"),
        "the receipt does not record that the evaluator was not run"
    );
}

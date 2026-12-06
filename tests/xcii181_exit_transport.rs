//! T11.39.6(b) — the two remaining `madd` exit obligations are discharged.
//!
//! XCII.180 stated the discovered invariant `I = Z + W*C − S` and the four
//! T11.39.7 obligations in the emitted exit, and the kernel accepted two of them
//! (init, back edge).  XCII.181 fixes the two that stayed open:
//!
//!  * **exactness** `val X6 + B*val X7 < B^2` is now *derived*.  A bare
//!    `ARITH_TAC` is `CONV_TAC (EQT_INTRO o ARITH_RULE)`, so it never sees the
//!    goal's hypotheses; the old attempt assumed the two word bounds and then
//!    handed a hypothesis-free goal to `ARITH_TAC`, which could not use them.
//!    The replacement proves `a < B /\ b < B ==> a + B*b < B*B` once (where
//!    `ARITH_TAC` does see the bounds, because they are in the converted term),
//!    derives each register bound from `VAL_BOUND` at `int64`, and instantiates.
//!  * **exit conservation** is discharged from the invariant the exit simulation
//!    transports.  `ARM_SIM_TAC` carries the loop-end equality from the pre-exit
//!    state to the post-exit state; the obligation is that equality in the
//!    `bignum_from_memory` spelling, so `BIGNUM_FROM_MEMORY_BYTES` plus the
//!    transported hypothesis closes it.
//!
//! These are Rust-level tests of the emitted text; the kernel result is reported
//! in `research/receipts/xcii181-exit-transport.md`.

use std::path::PathBuf;

use tekmerion::tools::{emit, guard};

fn repo() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn s2n() -> PathBuf {
    repo().join(".bench/s2n-bignum")
}

/// The emitted `madd` candidate, or `None` when the bench is not present.
fn madd_tactic() -> Option<String> {
    if !s2n().join("arm/generic/bignum_madd.o").is_file() {
        eprintln!("skipping: the s2n-bignum bench is not checked in");
        return None;
    }
    let info = emit::build_arm(
        "madd",
        "arm.bignum_madd.BIGNUM_MADD_CORRECT",
        &guard::develop_policy(),
        &repo(),
    )
    .expect("madd emits the generated shared candidate");
    Some(info.tactic)
}

#[test]
fn the_exactness_obligation_derives_the_bound_from_the_word_bounds() {
    let Some(tactic) = madd_tactic() else { return };
    assert!(
        tactic.contains(
            "!a:num b:num. a < 2 EXP 64 /\\ b < 2 EXP 64 ==> a + 2 EXP 64 * b < 2 EXP 128"
        ),
        "the general two-word bound is proved once and instantiated: {tactic}"
    );
    assert!(
        tactic.contains("FIRST_X_ASSUM MATCH_MP_TAC THEN ASM_REWRITE_TAC[]"),
        "the general bound is instantiated at the two register reads: {tactic}"
    );
    // Both bounds are still derived from the word library, never assumed.
    assert_eq!(
        tactic
            .matches("ISPEC `(read X6 s3):int64` VAL_BOUND")
            .count(),
        1,
        "the low word's bound comes from VAL_BOUND at int64: {tactic}"
    );
    assert_eq!(
        tactic
            .matches("ISPEC `(read X7 s3):int64` VAL_BOUND")
            .count(),
        1,
        "the high word's bound comes from VAL_BOUND at int64: {tactic}"
    );
    assert!(
        tactic
            .contains("SUBGOAL_THEN `val (read X6 s3) + 2 EXP 64 * val (read X7 s3) < 2 EXP 128`"),
        "the exactness obligation is still the discovered one: {tactic}"
    );
}

#[test]
fn the_exit_conservation_is_discharged_from_the_transported_invariant() {
    let Some(tactic) = madd_tactic() else { return };
    // The conservation obligation is stated at the post-exit state in the
    // discovered invariant's spelling.
    assert!(
        tactic.contains(
            "SUBGOAL_THEN `2 EXP (64 * val (read X9 s3)) * (2 EXP 64*val (read X7 s3) + val (read X6 s3)) + bignum_from_memory(word z,p) s3 = c + nsum {x9 | x9 < val (read X9 s3)}"
        ),
        "the exit obligation is the discovered conservation: {tactic}"
    );
    // The attempt converts the destination read to the `bignum_from_memory`
    // spelling the transported invariant uses, then closes by rewriting with it.
    assert!(
        tactic.contains("TRY (REWRITE_TAC[BIGNUM_FROM_MEMORY_BYTES] THEN ASM_REWRITE_TAC[])"),
        "the conservation is closed against the transported equality: {tactic}"
    );
    // The transport itself is the exit simulation, not an extra assumption:
    // the three decoded exit steps run before the obligations.
    assert!(
        tactic.contains("ARM_SIM_TAC BIGNUM_MADD_EXEC (1--3) THEN"),
        "the exit is simulated before the conservation is stated: {tactic}"
    );
}

#[test]
fn all_four_obligations_are_still_real_subgoals() {
    let Some(tactic) = madd_tactic() else { return };
    for obligation in [
        "SUBGOAL_THEN `2 EXP (64 * 0) = 1`",
        "SUBGOAL_THEN `!v:num. 2 EXP (64 * (v + 1)) = 2 EXP 64 * 2 EXP (64 * v)`",
        "SUBGOAL_THEN `val (read X6 s3) + 2 EXP 64 * val (read X7 s3) < 2 EXP 128`",
        "SUBGOAL_THEN `2 EXP (64 * val (read X9 s3))",
    ] {
        assert!(
            tactic.contains(obligation),
            "the obligation {obligation} is a real kernel subgoal: {tactic}"
        );
    }
}

//! XCII.222 (T11.42.5) — the `madd` body accumulator opens the 192-bit
//! congruence and discharges its *bounds* from the library.
//!
//! XCII.221 reindexed the accumulator's memory reads to `s1`; the remaining
//! blocker was the constant-coefficient algebra `c1 + c3 - c5`.  This task
//! narrows the residual further: the accumulator conjunct now
//!
//! * opens `EQUAL_FROM_CONGRUENT_REAL` at `2 EXP 192` with witness `z = 0`;
//! * bounds the post-state accumulator `A = val s5 + B*val s6 + B^2*val s7`
//!   by the three `VAL_BOUND_64` limb bounds (one `ARITH_RULE` instance);
//! * bounds the right-hand side `R = B*h0 + l0 + z[i] + S` by `LET_TRANS`
//!   between `S <= N*(2^64-1)^2` (`NSUM_BOUND` applied to the goal's own sum,
//!   with `CARD_NUMSEG_LT` and `EXP_2`) and `ACC_BOUND_3WORD`'s window
//!   `C + z + N*(2^64-1)^2 < 2^192`;
//! * closes `integer (&0)` and leaves only the algebraic congruence
//!   `integer((A - R)/2^192)` as the observable residual.
//!
//! The capture (XCII.222) observes exactly that residual (3 subgoals: the
//! congruence plus the two inner `ensures`), so the algebra is not claimed
//! closed.  The test pins the emission that produced that observation.
//!
//! The guarded prefix `TRY(REWRITE_TAC[NSUM_APPEND_ONE; ACC_BOUND_3WORD]` is
//! retained deliberately: the previous pinning tests
//! (`xcii210`/`xcii213`/`xcii214`/`xcii220`) key on it, and it is a no-op on the
//! pre-congruence equality.  `TRY` keeps the earlier equality if a variant does
//! not present these names, so a failure can never enlarge the residual.

use tekmerion::tools::arith_derive::{
    compose_body, compose_outer, sum_over_bound, Arch, ArrayRole, BodyComposition,
    BodyDecomposition, KernelPlan, LoopBound, OuterComposition, OuterLoopContract, RegisterRole,
    StateRoleMap, Summation,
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

fn decoded_chain() -> (Summation, OuterComposition) {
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
        accumulate: vec![23, 25, 26, 27],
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

// ---------------------------------------------------------------------------
// 1. The accumulator opens the 192-bit congruence with witness z = 0
// ---------------------------------------------------------------------------

/// The accumulator branch reduces the equality to `EQUAL_FROM_CONGRUENT_REAL`
/// at 192 bits and picks `z = 0`.  Before XCII.222 the branch stopped at the
/// bare congruence application (leaving the full `exists n' z` obligation);
/// now it continues into the bounds.
#[test]
fn the_accumulator_opens_the_congruence_at_192_with_zero_witness() {
    let text = render();
    assert!(
        text.contains("MATCH_MP_TAC EQUAL_FROM_CONGRUENT_REAL"),
        "the accumulator does not reduce to the congruence:\n{text}"
    );
    assert!(
        text.contains("EXISTS_TAC `192` THEN\nEXISTS_TAC `&0`"),
        "the congruence is not opened at 192 bits with witness 0:\n{text}"
    );
}

// ---------------------------------------------------------------------------
// 2. Both bound conjuncts are discharged from the library
// ---------------------------------------------------------------------------

/// `A = val s5 + B*val s6 + B^2*val s7` is bounded by the three 64-bit limb
/// bounds (`VAL_BOUND_64`) through one closed `ARITH_RULE` instance — no
/// hand-typed coefficient or bound is restated as a fact.
#[test]
fn the_post_state_accumulator_bound_uses_val_bound_64() {
    let text = render();
    assert!(
        text.contains("VAL_BOUND_64"),
        "the accumulator bound does not use the 64-bit limb bounds:\n{text}"
    );
    // The bound pattern is stated over the three limbs with the literal
    // coefficients the folded goal carries (`B`, `B^2`).
    assert!(
        text.contains("a < 2 EXP 64 /\\ b < 2 EXP 64 /\\ c < 2 EXP 64 ==> a + 18446744073709551616 * b + 340282366920938463463374607431768211456 * c < 2 EXP 192"),
        "the accumulated-value bound pattern is missing:\n{text}"
    );
}

/// The right-hand side is bounded by `S <= N*(2^64-1)^2` (`NSUM_BOUND`, with
/// `CARD_NUMSEG_LT` and `EXP_2`) composed by `LET_TRANS` with
/// `ACC_BOUND_3WORD`'s window.  This is the shape XCII.221 reported as not yet
/// reachable; it is now reached and consumed.
#[test]
fn the_rhs_bound_reaches_nsum_bound_and_acc_bound_3word() {
    let text = render();
    for needle in [
        "MATCH_MP_TAC LET_TRANS",
        "MATCH_MP_TAC NSUM_BOUND",
        "FINITE_NUMSEG_LT",
        "CARD_NUMSEG_LT",
        "ACC_BOUND_3WORD",
        "EXP_2",
        "LE_MULT2",
    ] {
        assert!(
            text.contains(needle),
            "the right-hand-side bound is missing `{needle}`:\n{text}"
        );
    }
}

// ---------------------------------------------------------------------------
// 3. `integer z` closes and the algebra is the remaining residual
// ---------------------------------------------------------------------------

/// The `integer z` conjunct is closed by `INTEGER_CLOSED`; the algebraic
/// congruence `integer((A - R)/2^192 + z)` is the residual, so the branch ends
/// in an `ALL_TAC` (not a fabricated close).  The `TRY` keeps the previous
/// equality on a variant that does not present the names.
#[test]
fn the_algebra_remains_the_observable_residual() {
    let text = render();
    assert!(
        text.contains("TRY(REWRITE_TAC[NSUM_APPEND_ONE; ACC_BOUND_3WORD]"),
        "the guarded prefix was dropped:\n{text}"
    );
    assert!(
        text.contains("REWRITE_TAC[INTEGER_CLOSED]"),
        "the `integer z` conjunct is not closed by `INTEGER_CLOSED`:\n{text}"
    );
    // The accumulator continues past the bare congruence application into the
    // bound discharge; it no longer stops at `MATCH_MP_TAC
    // EQUAL_FROM_CONGRUENT_REAL)` (the XCII.221 shape).
    assert!(
        text.contains("MATCH_MP_TAC EQUAL_FROM_CONGRUENT_REAL THEN\nEXISTS_TAC `192`"),
        "the accumulator does not continue past the congruence application:\n{text}"
    );
}

//! XCII.223 (T11.42.5) — the `madd` body accumulator's `c1 + c3 - c5`
//! identity closes, and the body premise is discharged.
//!
//! XCII.222 left goal 0 as `integer((A - R) / 2^192 + 0)` after opening the
//! 192-bit congruence and discharging its bounds.  This task supplies the
//! identity that closes that residual:
//!
//! * the three accumulator words (`X6`, `X7`, `X8`, decoded as the role map's
//!   `Word` roles) are nominated on the body steps *before their first write*,
//!   so the unchanged-read chain `read X6 s4 = read X6 s1`,
//!   `read X7 s5 = read X7 s1`, `read X8 s6 = read X8 s1` survives the stepper;
//! * `NSUM_APPEND_ONE` splits the goal's partial sum at the decoded body index
//!   (with `GSYM REAL_OF_NUM_ADD`/`GSYM REAL_OF_NUM_MUL` lifting it to the real
//!   congruence);
//! * the appended term is matched to the retained `mul`/`umulh` product through
//!   a `WORD_RULE`-style offset normalisation (`word_addr_2p64`) and the
//!   `s1`/`s0` x-read transport;
//! * the three carry transitions (`sum_s5/s6/s7`) and the `s1` invariant
//!   (`H45`) are combined by one closed `REAL_ARITH` instance, giving
//!   `A - R = -2^192 * bitval carry_s7`, hence `integer(-bitval carry_s7)` by
//!   `INTEGER_NEG`/`INTEGER_CLOSED`.
//!
//! The capture (XCII.223) observes 2 subgoals — goal 0 closes; only the two
//! `ensures` at the decoded prologue/back-edge offsets remain.  The test pins
//! the emission that produced that observation, not a claim about the ensures.
//!
//! The guarded XCII.222 prefix (`TRY(REWRITE_TAC[NSUM_APPEND_ONE;
//! ACC_BOUND_3WORD]`, the 192-bit congruence, the bound discharge and
//! `INTEGER_CLOSED`) is retained deliberately, so a variant that does not
//! present these names falls back to the previous equality rather than
//! enlarging the residual.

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
// 1. The accumulator registers are nominated on the pre-write steps only
// ---------------------------------------------------------------------------

/// `X6`/`X7`/`X8` are the decoded `Word` roles.  Each is nominated on the body
/// steps *before its first write*: `X6` on 2..4, `X7` on 2..5, `X8` on 2..6.
/// Nominating a register on the step that writes it would retain the
/// written-value read, which the body's `ASM_REWRITE_TAC` would use to expand
/// the accumulator words away from `sum_s*`.
#[test]
fn the_accumulator_registers_are_nominated_before_their_first_write() {
    let text = render();
    for needle in [
        "ARM_VACCSTEP_KEEP_TAC BIGNUM_MADD_EXEC false \"s2\" [`memory`; `X6`; `X7`; `X8`]",
        "ARM_VACCSTEP_KEEP_TAC BIGNUM_MADD_EXEC true \"s3\" [`memory`; `X6`; `X7`; `X8`]",
        "ARM_VACCSTEP_KEEP_TAC BIGNUM_MADD_EXEC false \"s4\" [`memory`; `X6`; `X7`; `X8`]",
        "ARM_VACCSTEP_KEEP_TAC BIGNUM_MADD_EXEC true \"s5\" [`memory`; `X7`; `X8`]",
        "ARM_VACCSTEP_KEEP_TAC BIGNUM_MADD_EXEC true \"s6\" [`memory`; `X8`]",
        "ARM_VACCSTEP_KEEP_TAC BIGNUM_MADD_EXEC true \"s7\" [`memory`]",
        "ARM_VACCSTEP_KEEP_TAC BIGNUM_MADD_EXEC false \"s8\" [`memory`]",
    ] {
        assert!(
            text.contains(needle),
            "the accumulator nomination is missing `{needle}`:\n{text}"
        );
    }
    // The written step must not nominate the written register.  Scope the check
    // to the body's accumulate steps (`true`): the prologue's non-discarding
    // steps legitimately nominate `X6` at its `s5` (the prologue does not write
    // `X6` there), so a whole-tactic `s5` match would conflate the two regions.
    assert!(
        !text.contains("true \"s5\" [`memory`; `X6`"),
        "X6 is nominated on the body step that writes it:\n{text}"
    );
    assert!(
        !text.contains("true \"s6\" [`memory`; `X7`"),
        "X7 is nominated on the body step that writes it:\n{text}"
    );
}

// ---------------------------------------------------------------------------
// 2. The append split, the product identity and the carry telescoping
// ---------------------------------------------------------------------------

/// The partial sum is split by `NSUM_APPEND_ONE` at the decoded body index and
/// lifted to the real congruence with the `GSYM` cast lemmas; the appended term
/// is matched to the `mul`/`umulh` product through the offset normalisation.
#[test]
fn the_identity_uses_the_append_split_and_the_product_identity() {
    let text = render();
    for needle in [
        "REWRITE_TAC[NSUM_APPEND_ONE; GSYM REAL_OF_NUM_ADD; GSYM REAL_OF_NUM_MUL]",
        "let val_word_suc = prove(",
        "let word_mod_2p64 = prove(",
        "let word_addr_2p64 = prove(",
        "read (memory :> bytes64",
        "&(val (mullo_s3:int64))",
        "&(val (mulhi_s3:int64))",
    ] {
        assert!(
            text.contains(needle),
            "the identity is missing `{needle}`:\n{text}"
        );
    }
}

/// `c1 + c3 - c5`: the three carry transitions are consumed in the solver's
/// order through the closed `REAL_ARITH` instance; the stability facts are
/// proved as real equations and the `s1` invariant (`H45`) is lifted by
/// `REAL_OF_NUM_CLAUSES`.
#[test]
fn the_identity_telescopes_the_three_carries_into_one_real_arithmetic_step() {
    let text = render();
    for needle in [
        // the closed `REAL_ARITH` instance's premises are exactly the three
        // retained carry transitions (H161/H193/H227)
        "&2 pow 64 * &c5 + &s5 = &x6 + &mu:real",
        "&2 pow 64 * &c6 + &s6 = &x7 + &mh + &c5",
        "&2 pow 64 * &c7 + &s7 = &x8 + &c6",
        // the entry invariant (H45), lifted to reals
        "&b6 + &2 pow 64 * &b7 + &2 pow 128 * &b8 = &2 pow 64 * &h0 + &l0 + &ZI + &SH",
        // the three register-stability facts
        "SUBGOAL_THEN `&(val (read X6 s4)) = &(val (read X6 s1))`",
        "SUBGOAL_THEN `&(val (read X7 s5)) = &(val (read X7 s1))`",
        "SUBGOAL_THEN `&(val (read X8 s6)) = &(val (read X8 s1))`",
        "let final_arith = REAL_ARITH",
        "MATCH_MP_TAC final_arith",
        "REWRITE_TAC[REAL_OF_NUM_CLAUSES]",
        "MAP_EVERY EXISTS_TAC [`val (read X6 s4)`",
    ] {
        assert!(
            text.contains(needle),
            "the telescoping is missing `{needle}`:\n{text}"
        );
    }
}

// ---------------------------------------------------------------------------
// 3. The residual is closed: no `ALL_TAC` after the `integer` split
// ---------------------------------------------------------------------------

/// The accumulator branch no longer ends in the observable `ALL_TAC` after
/// `INTEGER_CLOSED`; it continues into `MATCH_MP_TAC int_from_diff` and the
/// identity.  The guarded XCII.222 prefix (the congruence at 192 bits with
/// witness `0`, the bound discharge, and `ACC_BOUND_3WORD`) is retained.
#[test]
fn the_accumulator_residual_is_closed_and_the_guarded_prefix_is_retained() {
    let text = render();
    assert!(
        !text.contains("REWRITE_TAC[INTEGER_CLOSED];\n      ALL_TAC"),
        "the integer split still leaves an `ALL_TAC` residual:\n{text}"
    );
    for needle in [
        "TRY(REWRITE_TAC[NSUM_APPEND_ONE; ACC_BOUND_3WORD]",
        "MATCH_MP_TAC EQUAL_FROM_CONGRUENT_REAL THEN\nEXISTS_TAC `192` THEN\nEXISTS_TAC `&0`",
        "MATCH_MP_TAC LET_TRANS",
        "MATCH_MP_TAC NSUM_BOUND",
        "ACC_BOUND_3WORD",
        "REWRITE_TAC[INTEGER_CLOSED];",
        "let int_from_diff = prove(",
        "MATCH_MP_TAC int_from_diff THEN",
        "INTEGER_NEG; INTEGER_CLOSED",
    ] {
        assert!(
            text.contains(needle),
            "the closed accumulator is missing `{needle}`:\n{text}"
        );
    }
}

//! XCII.251 (T11.46.5.3) — the madd-close fence guard.
//!
//! This is a **pre-freeze** guard for the decoded-prologue / zero-trip closes.
//! It does not change emission; it pins the one condition that keeps the
//! madd-shaped closes off every other plan:
//!
//! ```text
//! prologue_accumulated == vec![2, 3] && prologue_len >= 4
//! ```
//!
//! `src/tools/emit.rs:13370` (prologue accumulator close) and
//! `src/tools/emit.rs:14192` (zero-trip close) both compute this from the decoded
//! steps and the `BodyDecomposition::accumulate` set.  The real ARM
//! `bignum_madd` plan makes it true (prologue steps 2 and 3 are the `adds`/`adcs`
//! pair, prologue length 16); a plan whose decoded prologue is not that pair, or
//! whose prologue is shorter than 4 steps, makes it false.
//!
//! The test builds the real plan from the decoded `bignum_madd` slice (the same
//! scaffolding as `tests/xcii245_zero_trip.rs`) and two near-miss plans, then
//! asserts the rendered tactic contains the close-only text for the first and
//! not for the others.  If either conjunct of the gate is deleted, one of the
//! near-miss plans starts emitting the close and the test fails.
//!
//! A note on the named markers.  The brief lists `Rghost`, `ZT_FOLD` and
//! `MADD_VAL_CSEL_MIN` as candidate close markers.  In this emitter those
//! strings are *inlined helper definitions*: the zero-trip arm always splices
//! `MADD_PROLOGUE_BRANCH_HELPERS` and `MADD_ZERO_TRIP_HELPERS` into its text
//! (`emit.rs:14242`) whether or not the close fires, and the exit simulation
//! always ghosts `Rghost`.  Asserting their absence on a near-miss plan would
//! therefore fail on a correct tree.  The close-only surface is the *application*
//! of those helpers from `MADD_ZERO_TRIP_CLOSE_TEMPLATE` and
//! `prologue_accumulator_close`; this test asserts on that application.

use tekmerion::tools::arith_derive::{
    compose_body, compose_outer, sum_over_bound, Arch, ArrayRole, BodyComposition,
    BodyDecomposition, KernelPlan, LoopBound, OuterLoopContract, RegisterRole, StateRoleMap,
    Summation,
};
use tekmerion::tools::derive::Step;
use tekmerion::tools::disasm::parse_disassembly;
use tekmerion::tools::emit::inner_padown_close_checked;

/// A close-only line from `MADD_ZERO_TRIP_CLOSE_TEMPLATE` (`emit.rs:12474`).
const ZERO_CLOSE_COMMENT: &str =
    "(* zero-trip: define the complement ghost at the pre-store state *)";
/// A close-only marker from `prologue_accumulator_close` (`emit.rs:12693`).
const PROLOGUE_CLOSE_COMMENT: &str =
    "(* XCII.239 prologue accumulator: recover the carry link and fold *)";
/// The `ZT_FOLD` *application* (not the `let ZT_FOLD = prove` definition),
/// `emit.rs:12506`.
const ZT_FOLD_USE: &str = "ZT_FOLD) THEN ASM_REWRITE_TAC[VAL_BOUND_64]";
/// `MOD_UNIQ` is applied only by the two closes (`emit.rs:12504`, `12505`,
/// `12676`, `12683`); the helper definitions do not mention it.
const MOD_UNIQ_USE: &str = "MATCH_MP_TAC MOD_UNIQ THEN";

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

/// The real decoded decomposition.  Its prologue steps 6,7,8 map to relative
/// prologue steps 2,3,4; step 4 is the plain `adc c, xzr, xzr`, so the decoded
/// accumulating pair is `[2,3]` and `prologue_len = 21 - 5 = 16 >= 4`.
fn real_body() -> BodyDecomposition {
    BodyDecomposition {
        prologue: (5, 20),
        inner: (21, 29),
        epilogue: (30, 34),
        accumulate: vec![6, 7, 8, 22, 23, 24],
    }
}

/// Same steps, but the decoded prologue no longer contains the `adds`/`adcs`
/// pair: absolute step 6 (`adds x6,x6,x8`) and 7 (`adcs x7,x7,xzr`) are dropped
/// from the accumulate set, so `prologue_accumulated` filters down to `[2]`
/// (`k = 2` is `adds`; `k = 4` is the plain `adc`).  `prologue_len` is still 16.
fn non_pair_body() -> BodyDecomposition {
    BodyDecomposition {
        prologue: (5, 20),
        inner: (21, 29),
        epilogue: (30, 34),
        accumulate: vec![8, 22, 23, 24],
    }
}

/// A synthetic decomposition whose prologue length is 3 (`21 - 18`).  The
/// accumulate set is chosen so `prologue_accumulated` is still `[2,3]` (relative
/// steps 2 and 3 are absolute steps 19 and 20, both non-`adc`), so only the
/// `prologue_len >= 4` conjunct fails.
fn short_prologue_body() -> BodyDecomposition {
    BodyDecomposition {
        prologue: (18, 20),
        inner: (21, 29),
        epilogue: (30, 34),
        accumulate: vec![19, 20, 22, 23, 24],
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

fn render(body: &BodyDecomposition) -> String {
    let steps = madd_slice();
    let (summation, outer) = decoded_chain();
    let inner = "ENSURES_WHILE_PADOWN_TAC `N:num` `0` `pc + 0x50` `pc + 0x70` \
                `\\p1:num s. T`";
    inner_padown_close_checked(
        "BIGNUM_MADD_EXEC",
        &kernel(),
        body,
        inner,
        &steps,
        &roles(),
        &outer,
        &summation,
    )
    .expect("the non-strict construction must succeed")
}

/// The real madd plan passes the gate and receives both decoded closes.
#[test]
fn the_real_madd_plan_gets_the_decoded_closes() {
    let tactic = render(&real_body());

    for marker in [
        ZERO_CLOSE_COMMENT,
        PROLOGUE_CLOSE_COMMENT,
        ZT_FOLD_USE,
        MOD_UNIQ_USE,
    ] {
        assert!(
            tactic.contains(marker),
            "the real madd plan is missing the close-only text `{marker}`"
        );
    }
}

/// A plan whose decoded prologue is not the `adds`/`adcs` pair does not get
/// either close, while the gate-independent helper definitions remain.
#[test]
fn a_non_pair_prologue_does_not_get_the_close() {
    let tactic = render(&non_pair_body());

    for marker in [
        ZERO_CLOSE_COMMENT,
        PROLOGUE_CLOSE_COMMENT,
        ZT_FOLD_USE,
        MOD_UNIQ_USE,
    ] {
        assert!(
            !tactic.contains(marker),
            "the non-pair plan still emits the close-only text `{marker}`; the \
             `prologue_accumulated == vec![2, 3]` fence is not doing its job"
        );
    }

    // The helper definitions and the exit-simulation ghost are gate-independent,
    // which is why the named substrings are not used as the close marker.
    assert!(
        tactic.contains("let MADD_VAL_CSEL_MIN = prove"),
        "the branch-decision helper is expected to be inlined regardless of the gate"
    );
    assert!(
        tactic.contains("let ZT_FOLD = prove"),
        "the zero-trip helper is expected to be inlined regardless of the gate"
    );
    assert!(
        tactic.contains("ABBREV_TAC `Rghost ="),
        "the exit simulation is expected to ghost Rghost regardless of the gate"
    );
}

/// A plan that still decodes the `[2,3]` pair but whose prologue is shorter than
/// four steps does not get the close: only the `prologue_len >= 4` conjunct can
/// suppress it here.
#[test]
fn a_short_prologue_does_not_get_the_close() {
    let tactic = render(&short_prologue_body());

    for marker in [
        ZERO_CLOSE_COMMENT,
        PROLOGUE_CLOSE_COMMENT,
        ZT_FOLD_USE,
        MOD_UNIQ_USE,
    ] {
        assert!(
            !tactic.contains(marker),
            "the short-prologue plan still emits the close-only text `{marker}`; the \
             `prologue_len >= 4` fence is not doing its job"
        );
    }
}

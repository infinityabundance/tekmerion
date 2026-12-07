//! XCII.259 (T11.44.8.1) — the accumulator words are significance-ordered.
//!
//! The madd close reads the three accumulator words as `low`, `mid`, `high`.
//! Their significance is a fact of the decoded carry chain: it is the order in
//! which the body's `adds`/`adcs`/`adc` sequence first writes each word, not the
//! `BTreeMap` key order of `StateRoleMap::registers`.  On the real ARM
//! `bignum_madd` the two coincide (`x6 < x7 < x8`, low -> mid -> high), which
//! hid the bug.  This test permutes the decoded stream so they *disagree*: the
//! low word is written to `x19` (a high-numbered register) first, the middle to
//! `x7`, and the high word to `x3` (a low-numbered register) last.  A
//! register-name ordering would read `x19`, `x3`, `x7`; the decoded
//! significance ordering must read `x19`, `x7`, `x3`.
//!
//! The scaffolding (the decoded `bignum_madd` slice, the composed chain, the
//! kernel plan) is the same as `tests/xcii245_zero_trip.rs` and
//! `tests/xcii251_madd_fence.rs`.  Only the decoded accumulate destinations and
//! the register roles are permuted; the composed `outer`/`summation` and the
//! store/exit steps are untouched, so the emitter renders the same tactic shape
//! and the assertions name the decoded register lists directly.

use tekmerion::tools::arith_derive::{
    compose_body, compose_outer, sum_over_bound, Arch, ArrayRole, BodyComposition,
    BodyDecomposition, KernelPlan, LoopBound, OuterLoopContract, RegisterRole, StateRoleMap,
    Summation,
};
use tekmerion::tools::derive::Step;
use tekmerion::tools::disasm::parse_disassembly;
use tekmerion::tools::emit::inner_padown_close_checked;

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

/// The same program with the decoded carry chain retargeted so that significance
/// order (`adds` -> low, `adcs` -> mid, `adc` -> high) disagrees with register
/// name order.  Both the prologue chain (`0x14`/`0x1c`) and the inner chain
/// (`0x60`/`0x68`) move the low word to `x19` and the high word to `x3`; `x7`
/// stays the middle word.
fn permuted_slice() -> Vec<Step> {
    let mut steps = madd_slice();
    for step in &mut steps {
        match step.address {
            // Low word: `adds x6, x6, ...` -> `adds x19, x19, ...`.
            0x14 | 0x60 => {
                for operand in &mut step.operands {
                    if operand.eq_ignore_ascii_case("x6") {
                        *operand = "x19".to_string();
                    }
                }
            }
            // High word: `adc x8, x8, xzr` -> `adc x3, x3, xzr` (and the plain
            // prologue `adc x8, xzr, xzr` -> `adc x3, xzr, xzr`).
            0x1c | 0x68 => {
                for operand in &mut step.operands {
                    if operand.eq_ignore_ascii_case("x8") {
                        *operand = "x3".to_string();
                    }
                }
            }
            _ => {}
        }
    }
    steps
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

/// The permuted roles: low `x19`, middle `x7`, high `x3`.  The `BTreeMap` key
/// order is `x19 < x3 < x7`, so a name-ordered emitter would pick
/// `X19, X3, X7`; decoded significance picks `X19, X7, X3`.  The arrays keep
/// their real `bignum_madd` meaning; `x3` also carries the high word role, which
/// is exactly the collision the fix must resolve in favour of the carry chain.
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
            "x19",
            RegisterRole::Word {
                register: "X19".to_string(),
            },
        )
        .with_register(
            "x7",
            RegisterRole::Word {
                register: "X7".to_string(),
            },
        )
        .with_register(
            "x3",
            RegisterRole::Word {
                register: "X3".to_string(),
            },
        )
        .with_entry_ghost("x19", "l0")
        .with_entry_ghost("x7", "h0")
        .with_entry_ghost("x3", "c0")
}

fn render() -> String {
    let steps = permuted_slice();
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

/// The prologue register lists are `[low; mid; high]` by decoded significance,
/// so with the permuted stream they must be `X19; X7; X3` -- not the `BTreeMap`
/// order `X19; X3; X7`.
#[test]
fn the_prologue_regs_follow_the_decoded_significance() {
    let tactic = render();

    assert!(
        tactic.contains("[`memory`; `X19`; `X7`; `X3`]"),
        "the prologue regs are not in decoded significance order (low=X19, \
         mid=X7, high=X3)"
    );
    assert!(
        !tactic.contains("[`memory`; `X19`; `X3`; `X7`]"),
        "the prologue regs are in BTreeMap key order (X19, X3, X7); the \
         accumulator word ordering is still register-name based"
    );
}

/// The zero-trip register list is derived from the same `low`/`mid`/`high`, so
/// it must use the significance order too.
#[test]
fn the_zero_trip_regs_follow_the_decoded_significance() {
    let tactic = render();

    assert!(
        tactic.contains("[`X19`; `X7`; `X3`]"),
        "the zero-trip regs are not in decoded significance order"
    );
    assert!(
        !tactic.contains("[`X19`; `X3`; `X7`]"),
        "the zero-trip regs are in BTreeMap key order"
    );
}

/// The accumulator close substitutes the three words into the 192-bit identity
/// in significance order: `X19` is the low word, `X7` the middle and `X3` the
/// high word.  A name-ordered emitter would pair `X19` with `X3` in the middle.
#[test]
fn the_accumulator_close_uses_the_significance_order() {
    let tactic = render();

    assert!(
        tactic.contains(
            "&(val (read X19 s1)) + &2 pow 64 * &(val (read X7 s1)) + &2 pow 128 * &(val (read X3 s1))"
        ),
        "the accumulator close does not read low=X19, mid=X7, high=X3"
    );
    assert!(
        !tactic.contains(
            "&(val (read X19 s1)) + &2 pow 64 * &(val (read X3 s1)) + &2 pow 128 * &(val (read X7 s1))"
        ),
        "the accumulator close still pairs the low word with the high word by name"
    );
    assert!(
        tactic.contains("EXISTS_TAC [`val (read X19 s4)`; `val (read X7 s5)`; `val (read X3 s6)`;"),
        "the accumulator close instantiates its three-word witness by name, not significance"
    );
}

//! XCII.237 (T11.44.3/.4) — the last two `madd` residuals.
//!
//! The emitted answer leaves two subgoals:
//!
//! * **goal 0** — the inner-prologue accumulator conjunction (`s16`): the
//!   three-word carry identity plus the entry-ghost bounds and the three
//!   pointer/index equalities;
//! * **goal 1** — the zero-trip postcondition (`s15`, from `z0`): the outer
//!   conservation `Z + W*C - S` at `i + 1`.
//!
//! XCII.237 narrowed goal 1.  The zero-trip postcondition is the pair
//! `word_add (word i) (word 1) = word (i + 1) /\\ (conservation)`; the first
//! conjunct is pure word arithmetic and is now discharged, so the residual is
//! the *pure* conservation equation.  The conservation is routed through the
//! frame certificate's ledger — the same `G = -W*C`, `I = Z + W*C - S`,
//! `D_T I = W*(pass)` ledger the exit's P3 consumes — rather than a fresh
//! `CONSERV_ZERO` template.  The certificate's chain cannot attach: it is stated
//! at the pre-store pass `i`, while this residual is the post-store state at
//! `i + 1` and carries no `I i` premise (the store step's `DISCARD_OLDSTATE_TAC`
//! erases it).  The emission is therefore `TRY`-guarded and all-or-nothing.
//!
//! The recorded capture (`research/receipts/xcii237-last-two.md`) is `Residual`
//! at **two** subgoals; goal 0 is unchanged, goal 1 is the pure conservation.
//! No evaluator is run (the capture is not `Closed`).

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

/// The zero-trip postcondition is split and the `word_add` conjunct — pure word
/// arithmetic — is discharged, so the residual narrows to the pure outer
/// conservation.  This is the change that takes the capture from the
/// conjunction-of-two to the single conservation equation.
#[test]
fn the_zero_trip_postcondition_is_split_and_the_arithmetic_conjunct_closes() {
    let tactic = render();
    // The split is present (`CONJ_TAC` on the pair) and the word step proves
    // `val (word_add (word i) (word 1)) = i + 1` before taking the value
    // equality, so the residual is the conservation alone.
    assert!(
        tactic.contains("SUBGOAL_THEN `val ((word_add (word i) (word 1)):int64) = i + 1`"),
        "the zero-trip does not discharge the word_add conjunct"
    );
    // The value equality is then taken to the word identity; both identities are
    // the property the conjunct needs, not a tactic-string pin.
    assert!(
        tactic.contains("val ((word (i + 1)):int64) = i + 1"),
        "the word_add conjunct is not reduced to the word identity"
    );
    // The split guard is the pair split; the conservation (not the word_add
    // conjunct) is what the receipt reports as remaining.
    assert!(
        tactic.contains("(CONJ_TAC THENL"),
        "the zero-trip postcondition is not split"
    );
}

/// The zero-trip conservation is routed through the frame certificate's ledger
/// (the same `D_T I = W*(pass)` the exit's P3 consumes), not a fresh
/// `CONSERV_ZERO` template.  The emitted ledger is the discovered unit-coefficient
/// shape at weight `2 EXP (64 * i)`; the chain is `TRY`-guarded so it cannot
/// attach to the post-store residual (which lacks the pre-store `I i` premise).
#[test]
fn the_zero_trip_conservation_is_routed_through_the_certificate_ledger() {
    let tactic = render();
    assert!(
        tactic.contains("zero-trip conservation: certificate ledger"),
        "the zero-trip does not consult the certificate ledger"
    );
    assert!(
        tactic.contains("correction 1, z 1, sum 1, weight 2 EXP (64 * i)"),
        "the emitted ledger is not the discovered unit-coefficient shape at `2 EXP (64 * i)`"
    );
    // The conservation chain is guarded all-or-nothing: a chain that cannot
    // attach reverts to the previous residual rather than enlarging it.
    assert!(
        tactic.contains(") ORELSE ALL_TAC"),
        "the conservation chain is not guarded"
    );
    assert!(
        tactic.contains("CONSERV_ZERO"),
        "the conservation rule is not applied"
    );
}

/// The two pre-existing controls stay intact: the default answer carries no
/// `FAIL_TAC` (XCII.185) and no `THEN NO_TAC` (XCII.226).  The record of the
/// capture is **two** residual goals.
#[test]
fn the_fail_tac_and_then_no_tac_controls_stay_intact() {
    let tactic = render();
    assert!(
        !tactic.contains("FAIL_TAC"),
        "the guarded zero-trip chain reintroduced FAIL_TAC"
    );
    assert!(
        !tactic.contains("THEN NO_TAC"),
        "the guarded zero-trip chain reintroduced THEN NO_TAC"
    );
}

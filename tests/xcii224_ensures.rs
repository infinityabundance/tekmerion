//! XCII.224 (T11.34.3) — the decoded prologue `b.ls` is split and decided.
//!
//! XCII.223 left two `ensures` residuals: the inner prologue
//! (`pc+0x10 -> pc+0x50`) and the zero-trip outer body (`pc+0x10 -> pc+0x84`).
//! The obstruction in both was the decoded `b.ls` at `pc+0x38`: the raw
//! simulator reached the conditional branch with the operands still spelled as
//! `csel`/`subs` conditionals, so `ARM_CONV` could not reduce the PC.
//!
//! XCII.224 splits each simulation at the decoded branch, asserts the exact
//! expanded machine condition (`ARM_CONV` builds
//! `~(val B <= val A /\ ~(val (word_sub A B) = 0))`), and resumes after it.
//! The operands are the decoded `csel` minimum `A = min(i+1,m)` and the clamped
//! subtraction `B = max(0,(i+1)-n)`; the extent dichotomy the residual already
//! carries decides the branch through the pure bridge `MADD_LS_PURE`.
//!
//! This test pins that emission behaviourally: the split distance is decoded
//! from the `steps` (not a literal), the branch is asserted in its expanded
//! machine form, the zero-trip path is simulated, and the prologue/zero-trip
//! use the non-discarding accumulate stepper so the pre-state survives.  It does
//! not claim either residual closed: the capture leaves the accumulator
//! (`val sum_s2 + ...`) for the prologue and the outer conservation for the
//! zero-trip, which the receipt records verbatim.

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
        // The prologue's `adds/adcs/adc` (absolute 6,7,8) and the inner
        // `mul/umulh` (22,23,24).  This is the same rebased set the real decode
        // produces (`prologue [2;3;4]`), so the emission tests exercise the
        // accumulate path rather than an empty set.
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

fn is_branch(mnemonic: &str) -> bool {
    mnemonic == "b" || mnemonic.starts_with("b.")
}

/// The three inline lemmas the branch decision needs are emitted, and the pure
/// bridge is the exact identity `ARM_CONV`'s expanded condition uses.  This is
/// a behavioural property of the decoded branch, not a pin on a tactic name.
#[test]
fn the_branch_decision_helpers_are_inlined() {
    let tactic = render();
    // The bridge is the identity the expanded machine condition reduces through.
    assert!(
        tactic.contains("(~(val l <= val u) \\/ val (word_sub u l) = 0) <=> val u <= val l"),
        "the machine-semantic bridge is not emitted"
    );
    // The decoded operands are related to `MIN` and the clamped subtraction.
    assert!(
        tactic.contains("MIN (val ((word_add (word i) (word 1)):int64)) m"),
        "the `csel` minimum is not related to MIN"
    );
    assert!(
        tactic.contains("= (val ((word_add (word i) (word 1)):int64)) - n"),
        "the clamped subtraction is not related to the natural difference"
    );
}

/// The prologue is split at the position the decoded `steps` give, not at a
/// literal offset: the number of non-discarding steps before the asserted
/// branch condition equals the decoded branch distance, and the first step after
/// the branch is `s{pre+1}`.
#[test]
fn the_prologue_split_offset_is_derived_from_the_decoded_steps() {
    let tactic = render();
    let steps = madd_slice();
    let start = steps
        .iter()
        .position(|s| s.address == 0x10)
        .expect("the outer head is decoded");
    let branch = steps
        .iter()
        .enumerate()
        .take_while(|(_, s)| s.address < 0x50)
        .filter(|(_, s)| is_branch(&s.mnemonic))
        .map(|(i, _)| i)
        .last()
        .expect("the prologue branch is decoded");
    let pre = branch - start;
    assert!(pre > 0 && pre < 16, "the decoded split is in range");

    // Isolate the prologue initial block and the asserted branch condition.
    let begin = tactic
        .find("(3.1) inner initial:")
        .expect("the prologue initial block is emitted");
    let end = tactic[begin..]
        .find("ORELSE (ARM_ACCSIM_TAC")
        .map(|i| begin + i)
        .expect("the prologue initial block ends");
    let block = &tactic[begin..end];
    // Skip the inlined helper lemmas: their `SUBGOAL_THEN \`val (...)` proofs
    // precede the simulation.  The split count is taken from the simulation
    // proper.
    let init = block
        .find("ENSURES_INIT_TAC \"s0\"")
        .expect("the prologue simulation is emitted");
    let condition = block[init..]
        .find("SUBGOAL_THEN `val (")
        .map(|i| init + i)
        .expect("the branch condition is asserted");
    let before = &block[init..condition];
    assert_eq!(
        before.matches("ARM_VACCSTEP_KEEP_TAC").count(),
        pre,
        "the split must run exactly the decoded number of steps before the branch"
    );
    assert!(
        before.contains(&format!("\"s{pre}\"")),
        "the step before the branch must be s{pre}"
    );
    assert!(
        !before.contains(&format!("\"s{}\"", pre + 1)),
        "the step after the branch must not run before it"
    );
}

/// The prologue and the zero-trip keep the pre-state: they use the
/// non-discarding accumulate stepper, not the discarding `ARM_ACCSTEPS_TAC`,
/// and the nomination follows the decoded writes.
#[test]
fn the_prologue_and_zero_trip_keep_the_pre_state() {
    let tactic = render();
    assert!(
        tactic.contains("ARM_VACCSTEP_KEEP_TAC"),
        "the non-discarding stepper is not emitted"
    );
    assert!(
        !tactic.contains("ARM_ACCSTEPS_TAC"),
        "the discarding stepper is still emitted"
    );
    // XCII.221's requirement survives: the *discarding verbose* stepper is not
    // used either; its non-discarding analogue is.
    assert!(
        !tactic.contains("ARM_VACCSTEPS_TAC BIGNUM_MADD_EXEC"),
        "the discarding verbose stepper is emitted"
    );
    // XCII.210's guard survives: the monolithic simulator is still available as
    // the `ORELSE` fallback, but it is not the sole path.
    assert!(
        tactic.contains("ORELSE (ARM_ACCSIM_TAC BIGNUM_MADD_EXEC"),
        "the monolithic prologue is not retained as a guarded fallback"
    );
    // The load step keeps the carried words (it writes only `X8`).
    assert!(
        tactic
            .contains("ARM_VACCSTEP_KEEP_TAC BIGNUM_MADD_EXEC false \"s1\" [`memory`; `X6`; `X7`]"),
        "the prologue does not keep the entry carried words"
    );
    // The plain `adc c, xzr, xzr` (step 4) is not accumulated: its written value
    // is the incoming flag, and accumulating it matched a computed component.
    assert!(
        tactic.contains("ARM_VACCSTEP_KEEP_TAC BIGNUM_MADD_EXEC false \"s4\" [`memory`]"),
        "the plain `adc` step is being accumulated"
    );
    // The carried words are nominated after the last accumulator write so the
    // post-state chain reaches the residual state.
    assert!(
        tactic.contains(
            "ARM_VACCSTEP_KEEP_TAC BIGNUM_MADD_EXEC false \"s5\" [`memory`; `X6`; `X7`; `X8`]"
        ),
        "the accumulated words are not carried past the prologue"
    );
}

/// The zero-trip branch is split, decides the taken `b.ls` in its expanded form,
/// establishes the store sub-block non-overlap, and steps the store without the
/// `memory` nomination so the frame is carried by the conservation.
#[test]
fn the_zero_trip_is_split_and_the_store_is_isolated() {
    let tactic = render();
    assert!(
        tactic.contains("ENSURES_INIT_TAC \"z0\""),
        "the zero-trip path is not simulated"
    );
    assert!(
        tactic.contains("REGION_SUBBLOCK_CONTAINED"),
        "the zero-trip store containment is not established"
    );
    assert!(
        tactic.contains("SUBBLOCK_NONOVERLAPPING"),
        "the zero-trip store non-overlap transfer is not established"
    );
    // The taken-branch assertion is the negated machine condition.
    assert!(
        tactic.contains("~(val (if n <= val ((word_add (word i) (word 1)):int64)"),
        "the taken-branch condition is not asserted"
    );
    // Step 12 is the store; it is stepped without `memory`.
    assert!(
        tactic.contains("ARM_VACCSTEP_KEEP_TAC BIGNUM_MADD_EXEC false \"s12\" [`X6`; `X7`; `X8`]"),
        "the store step is not isolated from the whole-memory read"
    );
}

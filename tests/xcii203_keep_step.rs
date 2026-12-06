//! XCII.203 — the inner `madd` exit keeps its step equations and derives the
//! register-stability facts.
//!
//! XCII.199/XCII.200 left the exit with two premises (`read X7 s2 = read X7 s1`
//! and `read X8 s3 = read X8 s1`) that the residual could not bridge: the verbose
//! stepper `ARM_VSTEPS_TAC` calls `ARM_STEP_TAC ... (K STRIP_TAC)`, and
//! `strip_component_tac` keeps only the written-component facts, discarding the
//! step equation `write ... = s'`.
//!
//! This test pins the fix. `inner_padown_close` emits an *inline* keep-step
//! wrapper (so the answer needs no extra prelude file) that assumes the step
//! equation and, for the nominated carry registers, the read-stability fact
//! `read r s' = read r s` (or the written value) obtained with
//! `COMPONENT_READ_OVER_WRITE_CONV`. It then emits the two stability cuts the
//! postcondition needs. The register and state names are *derived*: the carry
//! registers come from the role map's `Word` entries (decode order) and the
//! states come from the decoded `mov` positions (`s2`/`s3` for the real
//! `bignum_madd`), not hard-coded.

use tekmerion::tools::arith_derive::{
    compose_body, compose_outer, sum_over_bound, Arch, ArrayRole, BodyComposition,
    BodyDecomposition, KernelPlan, LoopBound, OuterLoopContract, RegisterRole, StateRoleMap,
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

fn decoded_chain() -> (
    tekmerion::tools::arith_derive::Summation,
    tekmerion::tools::arith_derive::OuterComposition,
) {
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

/// The role map with the three carry words realised as `low`, `mid`, `high`.
/// The entry ghosts are keyed by the decoded tokens (`x6`, `x7`, `x8`).
fn roles_with(low: &str, mid: &str, high: &str) -> StateRoleMap {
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
                register: low.to_string(),
            },
        )
        .with_register(
            "x7",
            RegisterRole::Word {
                register: mid.to_string(),
            },
        )
        .with_register(
            "x8",
            RegisterRole::Word {
                register: high.to_string(),
            },
        )
        .with_entry_ghost("x6", "l0")
        .with_entry_ghost("x7", "h0")
        .with_entry_ghost("x8", "c0")
}

fn roles() -> StateRoleMap {
    roles_with("X6", "X7", "X8")
}

fn render_with(roles: &StateRoleMap) -> String {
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
        roles,
        &outer,
        &summation,
    )
}

fn render() -> String {
    render_with(&roles())
}

#[test]
fn the_keep_step_wrapper_is_emitted_inline() {
    let tactic = render();
    // The wrapper is defined inline (a `let … in` inside the padown tactic), so
    // the answer is self-contained: no extra prelude file is referenced.
    assert!(
        tactic.contains("let ARM_STEP_KEEP_TAC = fun th sname regs ->"),
        "the inline keep-step wrapper is missing:\n{tactic}"
    );
    assert!(
        tactic.contains("let ARM_VSTEPS_KEEP_TAC = fun th regs snums ->"),
        "the inline keep-step stepper is missing:\n{tactic}"
    );
    assert!(
        tactic.contains("ARM_STEP_TAC th [] sname None"),
        "the wrapper no longer delegates to ARM_STEP_TAC with the found argument order:\n{tactic}"
    );
    assert!(
        tactic.contains("COMPONENT_READ_OVER_WRITE_CONV"),
        "the wrapper no longer reduces the orthogonal read:\n{tactic}"
    );
    // The scope wraps the whole padown tactic and is closed again.
    assert!(
        tactic.starts_with("(let ARM_STEP_KEEP_TAC"),
        "the inline scope is not opened (rendered text):\n{tactic}"
    );
    // XCII.221 adds the accumulate keep-step helper after `ARM_VSTEPS_KEEP_TAC`;
    // the scope still closes before the premises (its last line ends in `in`).
    assert!(
        tactic.contains("let ARM_VACCSTEP_KEEP_TAC = fun th aflag s regs ->"),
        "the accumulate keep-step helper is missing:\n{tactic}"
    );
    assert!(
        tactic.contains("else ALL_TAC) in\n(* XCII.185 premises:"),
        "the rendered helper is not scoped before the premises:\n{tactic}"
    );
    assert!(
        tactic.trim_end().ends_with("] ])"),
        "the inline scope is not closed after the padown tactic:\n{tactic}"
    );
}

#[test]
fn the_exit_simulation_uses_the_keep_step_stepper() {
    let tactic = render();
    assert!(
        tactic.contains("ARM_VSTEPS_KEEP_TAC BIGNUM_MADD_EXEC [`X7`; `X8`] (1--1)"),
        "the pre-store split still uses the discarding stepper:\n{tactic}"
    );
    assert!(
        tactic.contains("ARM_VSTEPS_KEEP_TAC BIGNUM_MADD_EXEC [`X7`; `X8`] (2--5)"),
        "the post-store steps still use the discarding stepper:\n{tactic}"
    );
    // No discarding stepper is left in the (five-step) exit branch.
    assert!(
        !tactic.contains("ARM_VSTEPS_TAC BIGNUM_MADD_EXEC (1--1) THEN"),
        "the discarding stepper is still emitted:\n{tactic}"
    );
}

#[test]
fn the_two_register_stability_cuts_are_emitted() {
    let tactic = render();
    // The middle word is read before the first `mov`, the top word before the
    // second; both are pulled back to the pre-store state `s1`.
    assert!(
        tactic.contains("SUBGOAL_THEN `read X7 s2 = read X7 s1` ASSUME_TAC"),
        "the middle-word stability cut is missing:\n{tactic}"
    );
    assert!(
        tactic.contains("SUBGOAL_THEN `read X8 s3 = read X8 s1` ASSUME_TAC"),
        "the top-word stability cut is missing:\n{tactic}"
    );
    assert!(
        tactic.contains("component=stability"),
        "the stability premise identity is missing:\n{tactic}"
    );
}

#[test]
fn the_register_names_are_derived_from_the_role_map() {
    // Rename the three carry words; the emitted facts and carrier witness must
    // follow the role map, never the literal `X7`/`X8`.
    let renamed = roles_with("X4", "X5", "X6");
    let tactic = render_with(&renamed);
    assert!(
        tactic.contains("ARM_VSTEPS_KEEP_TAC BIGNUM_MADD_EXEC [`X5`; `X6`] (1--1)"),
        "the keep-step register list is not derived from the role map:\n{tactic}"
    );
    assert!(
        tactic.contains("SUBGOAL_THEN `read X5 s2 = read X5 s1` ASSUME_TAC"),
        "the middle-word cut does not follow the renamed role:\n{tactic}"
    );
    assert!(
        tactic.contains("SUBGOAL_THEN `read X6 s3 = read X6 s1` ASSUME_TAC"),
        "the top-word cut does not follow the renamed role:\n{tactic}"
    );
    assert!(
        tactic.contains(
            "MAP_EVERY EXISTS_TAC [`2 EXP 64 * (2 EXP 64 * val (read X6 s3) + val (read X5 s2)) + val (read X4 s1)`"
        ),
        "the carrier witness does not follow the renamed roles:\n{tactic}"
    );
    // The low word is the first role in decode order.
    assert!(
        tactic.contains("+ val (read X4 s1)`"),
        "the low word is not taken from the first Word role:\n{tactic}"
    );
    assert!(
        !tactic.contains("read X7 s"),
        "a hard-coded `X7` read survived the role rename:\n{tactic}"
    );
    assert!(
        !tactic.contains("read X8 s"),
        "a hard-coded `X8` read survived the role rename:\n{tactic}"
    );
}

#[test]
fn the_carrier_witnesses_are_derived_from_the_plan() {
    let tactic = render();
    // `A` reads the top word before the second `mov` (`s3`), the middle word
    // before the first (`s2`), and the low word at `s1`.
    assert!(
        tactic.contains(
            "MAP_EVERY EXISTS_TAC [`2 EXP 64 * (2 EXP 64 * val (read X8 s3) + val (read X7 s2)) + val (read X6 s1)`"
        ),
        "the `A` witness is not the decoded register decomposition:\n{tactic}"
    );
    // `C` is the two entry ghosts of the low and middle words.
    assert!(
        tactic.contains("`2 EXP 64 * h0 + l0`"),
        "the `C` witness is not the low/middle entry ghosts:\n{tactic}"
    );
    // `Zi` is the pre-store destination limb the store frame names.
    assert!(
        tactic.contains("`val (read (memory :> bytes64 (word_add (word z) (word (8 * i)))) s1)`"),
        "the `Zi` witness is not the pre-store destination limb:\n{tactic}"
    );
}

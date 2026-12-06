//! XCII.221 (T11.42.5) — the `madd` body's per-step state equations survive, so
//! the accumulator's `s8` memory reads transport to the pre-state.
//!
//! XCII.220 left the inner-body accumulator open because the memory
//! preservation/reindexing from `s1` to `s8` had no bridge: `ASM_SIMP_TAC` could
//! not transport the pointwise `read (memory :> bytes64 addr) s8` reads, and
//! `GSYM BIGDIGIT_BIGNUM_FROM_MEMORY` did not rewrite them.  The exit solved the
//! analogous problem in XCII.203 by keeping the per-step state equations with
//! `ARM_STEP_KEEP_TAC`.  The body used the *discarding* `ARM_VACCSTEPS_TAC`,
//! whose continuation drops the step equation (`write ... = s'`).
//!
//! This test pins the XCII.221 emission:
//!
//! * the body uses `ARM_VACCSTEP_KEEP_TAC` (the accumulate analogue of
//!   `ARM_STEP_KEEP_TAC`) once per step, nominating `memory`, with the same
//!   accumulate set the discarding stepper used;
//! * immediately after the stepper it proves the two memory-preservation facts
//!   `read memory s8 = read memory s1` and the general
//!   `!addr. read (memory :> bytes64 addr) s8 = read (memory :> bytes64 addr) s1`;
//! * the old discarding stepper is no longer the body's stepper.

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

/// The decoded inner body carries eight steps; the accumulated steps are the
/// multiply (`3`), the three limb adds (`5`,`6`,`7`).  The absolute indices are
/// chosen so `inner_padown_close` renders exactly `[3;5;6;7]`, the set the
/// XCII.220/221 capture reports.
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
// 1. The body's per-step state equations survive (keep-step accumulate stepper)
// ---------------------------------------------------------------------------

/// The body must step through the decoded instructions with
/// `ARM_VACCSTEP_KEEP_TAC`, nominating `memory` at every step, so the step
/// equation `write ... = s'` is retained.  The accumulate flag is the decoded
/// `[3;5;6;7]` set, exactly as the discarding stepper had.
#[test]
fn the_body_uses_the_keep_step_accumulate_stepper() {
    let tactic = render();

    assert!(
        tactic.contains("let ARM_VACCSTEP_KEEP_TAC = fun th aflag s regs ->"),
        "the keep-step accumulate helper is not emitted:\n{tactic}"
    );

    // Eight steps; steps 3/5/6/7 accumulate (`mul`, `adds`, `adcs`, `adc`),
    // the other four (the two loads, `umulh`, `subs`) do not.
    for (k, flag) in [
        (1, "false"),
        (2, "false"),
        (3, "true"),
        (4, "false"),
        (5, "true"),
        (6, "true"),
        (7, "true"),
        (8, "false"),
    ] {
        let needle = format!("ARM_VACCSTEP_KEEP_TAC BIGNUM_MADD_EXEC {flag} \"s{k}\" [`memory`]");
        assert!(
            tactic.contains(&needle),
            "missing keep-step call `{needle}`:\n{tactic}"
        );
    }

    // The discarding stepper is gone: it drops the step equation.
    assert!(
        !tactic.contains("ARM_VACCSTEPS_TAC BIGNUM_MADD_EXEC"),
        "the discarding accumulate stepper is still emitted:\n{tactic}"
    );
}

// ---------------------------------------------------------------------------
// 2. The memory-preservation facts the accumulator needs are emitted
// ---------------------------------------------------------------------------

/// The accumulator at `s8` reads the source arrays and the destination limb.
/// The body never writes memory, so the kept step equations prove that those
/// pointwise reads are unchanged from `s1`.  Both facts are established between
/// the stepper and the final-state simplification, which is what reindexes the
/// accumulator from `s8` to `s1`.
#[test]
fn the_body_proves_memory_preservation_from_s8_to_s1() {
    let tactic = render();

    // The whole-memory component chain.
    assert!(
        tactic.contains("read memory s8 = read memory s1"),
        "the memory-chain preservation fact is not emitted:\n{tactic}"
    );
    // The general bytes64 transport, the form the `nsum` and destination reads
    // need.  `READ_COMPONENT_COMPOSE` + associativity reduce it to the chain.
    assert!(
        tactic.contains(
            "!addr:int64. read (memory :> bytes64 addr) s8 = read (memory :> bytes64 addr) s1"
        ),
        "the general bytes64 preservation fact is not emitted:\n{tactic}"
    );
    assert!(
        tactic.contains("REWRITE_TAC[bytes64; READ_COMPONENT_COMPOSE; COMPONENT_COMPOSE_ASSOC]"),
        "the bytes64 composition bridge is not emitted:\n{tactic}"
    );

    // The facts are established immediately after the last keep-step call and
    // before the body's final-state simplification, so the post-step
    // `ASM_SIMP_TAC` can transport the accumulator's reads.
    assert!(
        tactic.contains(
            "ARM_VACCSTEP_KEEP_TAC BIGNUM_MADD_EXEC false \"s8\" [`memory`] THEN TRY(SUBGOAL_THEN `read memory s8 = read memory s1`"
        ),
        "the memory facts must follow the last keep-step and precede the final state:\n{tactic}"
    );
}

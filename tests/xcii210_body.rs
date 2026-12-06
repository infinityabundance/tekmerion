//! XCII.210 — the `madd` inner-body premise (`goal 0`, 46 hypotheses).
//!
//! The residual was `Residual` at 3 subgoals after XCII.209.  This experiment
//! tried to close the body premise with two captures (the receipt carries the
//! verbatim output):
//!
//! * **Capture 1** removed the `TRY` around `body_step` and added
//!   `PRINT_GOAL_TAC` at the pre-simulation and post-simulation points.  The
//!   remaining count was **3** and the snapshot was byte-identical
//!   (`e9ac81a6…`), so `body_step` does *not* raise: `ARM_ACCSIM_TAC` succeeds
//!   and the existing arithmetic tail leaves the whole post-state conjunction.
//!   The printed post-simulation assumption list showed that
//!   `ARM_ACCSIM_TAC`'s discarding stepper drops the pre-state accumulator
//!   (the hypothesis at progress `i' + 1`) and every temporary-register fact
//!   (for example `read X13 s3`), so no accumulator chain survives.
//! * **Capture 2** attempted to split the four surviving conjuncts.  The
//!   capture process aborted under the 3 GB cap (`ProcessFailed`, rc=134) with
//!   `allocation failure during minor GC`.  An off-capture probe over the exact
//!   residual context also showed the split raises
//!   `Failure("seqapply: Length mismatch")`: the postcondition conjunction is
//!   left-associated (`((summary /\ domain) /\ counter) /\ flag`), so
//!   `REPEAT CONJ_TAC THENL [...]` does not line up.  The guard was restored
//!   and the emitter reverted; it reproduces the sealed XCII.209 artifact
//!   `5da4ab88…` (415391 B) exactly.
//!
//! The decisive finding is structural, not tactical: the generated inner
//! invariant carries the counter (`read X10 s = word i`) and the accumulator
//! summary, but **not** the `x14`/`x15` pointer components.  The accumulator
//! conjunct therefore cannot identify the loaded product with the new summand
//! at index `N - i' - 1`, so the body premise is unprovable from its own
//! hypotheses.  The s2n-bignum reference invariant carries those facts
//! (`.bench/s2n-bignum/arm/proofs/bignum_madd.ml:367-370`); the omission is in
//! `arith_derive/positional.rs`, outside this experiment's writable set.

use tekmerion::tools::arith_derive::{
    compose_body, compose_outer, derive_pointer_components, entry_words_zeroed, sum_over_bound,
    Arch, ArrayRole, BodyComposition, BodyDecomposition, KernelPlan, LoopBound, OuterLoopContract,
    PositionalRelation, RegisterRole, StateRoleMap, Summation,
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

/// The typed positional relation the real emitter uses, with the entry boundary
/// zeroed from the decoded preamble (see `assemble_madd_candidate`).
fn relation() -> PositionalRelation {
    let steps = madd_slice();
    let (_, outer) = decoded_chain();
    let rel = PositionalRelation::from_outer(&outer).expect("the composed relation is positional");
    let words = rel.entry_words();
    let zero = !words.is_empty() && entry_words_zeroed(&steps, &words);
    rel.with_zero_entry(zero).with_destination_name("z")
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

/// The body branch stays `TRY`-guarded and keeps the XCII.209 arithmetic tail.
/// Capture 1 showed the guard hides nothing (removing it left the same residual
/// and snapshot); capture 2's split attempt was reverted, so the emitted text
/// must not contain it.
#[test]
fn the_body_step_stays_guarded_with_the_xcii209_tail() {
    let tactic = render();

    assert!(
        tactic.contains("TRY ((* premise identity: region=inner-body rule=Preservation"),
        "the inner-body branch is no longer guarded:\n{tactic}"
    );
    assert!(
        tactic.contains("ARM_ACCSIM_TAC BIGNUM_MADD_EXEC ["),
        "the inner body no longer simulates with `ARM_ACCSIM_TAC`:\n{tactic}"
    );
    assert!(
        tactic.contains(
            "THEN ASM_REWRITE_TAC[GSYM ACCUMULATE_ADC; GSYM ACCUMULATE_MUL; \
             NSUM_CLAUSES_NUMSEG_LT; SUB_REFL; ADD_CLAUSES; MULT_CLAUSES] THEN \
             ASM_SIMP_TAC[WORD_SUB; VAL_WORD; VAL_WORD_1; ARITH]"
        ),
        "the inner body lost the XCII.209 arithmetic tail:\n{tactic}"
    );

    // XCII.210's failed capture-2 split (`ASM_ARITH_TAC` in the body branch) was
    // reverted.  XCII.213 emits a different, verified six-conjunct split: the
    // five word/pointer conjuncts close and the accumulator is left (guarded).
    // Keep the guard/tail checks above and pin that the *failed* split is gone
    // while the XCII.213 split is present.
    let body_start = tactic
        .find("premise identity: region=inner-body")
        .expect("the body branch is present");
    let body_end = tactic
        .find("premise identity: region=inner-back")
        .expect("the back-edge branch follows the body");
    let body_branch = &tactic[body_start..body_end];
    assert!(
        !body_branch.contains("ASM_ARITH_TAC"),
        "the failed XCII.210 capture-2 split is still emitted in the body branch:\n{body_branch}"
    );
    assert!(
        body_branch.contains("REPEAT CONJ_TAC THENL [ TRY(REWRITE_TAC[NSUM_APPEND_ONE; ACC_BOUND_3WORD]"),
        "the XCII.213 six-conjunct split is missing from the body branch:\n{body_branch}"
    );
}

/// XCII.211: the generated inner invariant now carries the decoded operand
/// pointers.  They are derived from the `lsl`/`add`/`sub` pointer setup and the
/// `ldr` address modes (`derive_pointer_components`), not copied from the
/// reference proof: moving the decoded base register moves the fact, and with
/// no derived component the renderer emits none.  The reference invariant's
/// `read X14`/`read X15` lines are a confirmation of the derived shape.
#[test]
fn the_generated_inner_invariant_carries_the_derived_pointer_components() {
    let steps = madd_slice();
    let plan = kernel();
    // The emitter's role map records the decoded `m`/`n` bound registers; the
    // local one in this file does not, so add them here (the derivation reads
    // them, it does not spell them).
    let base_roles = roles()
        .with_register(
            "x0",
            RegisterRole::Bound {
                register: "X0".to_string(),
                value: "word p".to_string(),
            },
        )
        .with_register(
            "x2",
            RegisterRole::Bound {
                register: "X2".to_string(),
                value: "word m".to_string(),
            },
        )
        .with_register(
            "x4",
            RegisterRole::Bound {
                register: "X4".to_string(),
                value: "word n".to_string(),
            },
        );
    let components = derive_pointer_components(&steps, &plan, &base_roles, "x10")
        .expect("the decoded madd addresses determine the operand pointers");
    assert_eq!(components.len(), 2, "one component per product operand");

    let invariant = relation()
        .inner_recursion_lowered(&plan, &base_roles.clone().with_pointers(components))
        .expect("the inner recursion lowers for the decoded madd");

    // The counter and the accumulator summary are still there.
    assert!(
        invariant.contains("read X10 s = word"),
        "the inner invariant no longer carries the counter:\n{invariant}"
    );
    assert!(
        invariant.contains("nsum {j | j <"),
        "the inner invariant no longer carries the accumulator summary:\n{invariant}"
    );

    // The derived pointer components: the left operand pointer is the `x`
    // array advanced by the diagonal stop less the remaining count, and the
    // right one is the `y` array at the counter-less-stop offset (stated in
    // word arithmetic because it can be one limb below the base).
    assert!(
        invariant.contains("read X14 s = word_add (word x)"),
        "the left operand pointer is missing:\n{invariant}"
    );
    assert!(
        invariant.contains("read X15 s = word_add (word y)"),
        "the right operand pointer is missing:\n{invariant}"
    );
    assert!(
        invariant.contains("(2 EXP 64 - 8)"),
        "the right pointer is not stated in the word-safe successor form:\n{invariant}"
    );

    // Derived, not copied: move the decoded base register and the fact follows.
    let mut moved = madd_slice();
    for step in &mut moved {
        if step.mnemonic == "add"
            && step.operands.len() == 3
            && step.operands[0] == "x14"
            && step.operands[2] == "x3"
        {
            step.operands[2] = "x5".to_string();
        }
    }
    let moved_components = derive_pointer_components(&moved, &plan, &base_roles, "x10")
        .expect("the moved base is still a decoded address expression");
    assert_eq!(moved_components[0].base, "x5");
    let moved_invariant = relation()
        .inner_recursion_lowered(&plan, &base_roles.with_pointers(moved_components))
        .expect("the moved pointers still lower");
    assert!(
        moved_invariant.contains("read X14 s = word_add (word y)"),
        "the pointer fact is not derived from the decoded base:\n{moved_invariant}"
    );
}

/// The two captures' observed outcome, recorded so the negative result is not
/// lost.
///
/// * Capture 1: count **3**, snapshot `e9ac81a6…` — byte-identical to the
///   sealed XCII.209 residual.  Removing the body guard therefore does not
///   change the state: `body_step` succeeds and its arithmetic tail leaves the
///   four-conjunct post-state goal.
/// * Capture 2: `ProcessFailed` (rc=134, `allocation failure during minor GC`)
///   under the 3 GB cap; no residual was produced and the guard was restored.
const OBSERVED_SUBGOALS: usize = 3;

/// The four conjuncts of the body residual, in `capture_outcome list-goals`
/// order, verbatim from `.bench/xcii209/goals_c2.txt` (unchanged by capture 1).
/// The first is the accumulator equality that the invariant cannot discharge.
const BODY_RESIDUAL_FRAGMENTS: &[&str] = &[
    "nsum {j | j < MIN (i + 1) m - ((i + 1) - n) - i'}",
    "i' <= MIN (i + 1) m - ((i + 1) - n)",
    "word_sub (word (i' + 1)) (word 1) = word i'",
    "MOD 2 EXP dimindex (:64) = 1 <=> i' = 0",
];

#[test]
fn capture_one_left_the_body_conjunction_and_the_snapshot_unchanged() {
    assert_eq!(OBSERVED_SUBGOALS, 3);
    assert_eq!(
        BODY_RESIDUAL_FRAGMENTS.len(),
        4,
        "the body residual is the four-conjunct post-state goal"
    );
    assert!(
        BODY_RESIDUAL_FRAGMENTS[0].contains("nsum"),
        "the first conjunct is the accumulator summary"
    );
    // The two remaining capture-1 goals are the `ensures` at pc + 80 and
    // pc + 132; they are pinned by `tests/xcii209_bridge.rs`, and the body
    // conjunction above is the third.
}

//! XCII.213 — the `madd` inner-body conjunction (XCII.214 supersedes the split).
//!
//! XCII.212's inner invariant carries the derived operand pointers, so the
//! inner-body preservation goal is a conjunction of (1) the accumulator
//! equality, (2) the progress bound, (3)+(4) the two decoded pointer
//! successors, (5) the `word_sub` counter step and (6) the modulo flag.
//!
//! XCII.213 split those six conjuncts with the discarding `ARM_ACCSIM_TAC` and
//! closed conjuncts 2–6 from the emitted hypotheses, leaving conjunct 1 reduced
//! by `EQUAL_FROM_CONGRUENT_REAL` but not closed: `ARM_ACCSIM_TAC`'s
//! `DISCARD_OLDSTATE_TAC` drops the pre-state accumulator and the load
//! provenance (see `research/receipts/xcii213-body-conjuncts.md`).
//!
//! XCII.214 replaces the body simulation with the **verbose** accumulate
//! stepper (`ARM_VACCSTEPS_TAC`), which retains the pre-state (s0..s7)
//! assumptions and the load-provenance component facts.  A retained pointer
//! equality lets the post-step `ASM_SIMP_TAC` absorb one of the two pointer
//! successors, so the conclusion simplifies to **five** conjuncts (accumulator,
//! bound, the surviving pointer successor, the counter step, the flag); the
//! surviving pointer successor is a closed word identity decided by
//! `WORD_RULE`.  These tests pin that five-branch verbose split.
//!
//! These tests pin:
//!
//! * the emitted body step is the verbose accumulate run over the decoded set,
//!   not the discarding aggregate simulator;
//! * the body conclusion is split into the five verbose-form conjuncts, with the
//!   surviving pointer and counter branches closed by `WORD_RULE`;
//! * the accumulator attempt is guarded and named;
//! * the assembly restores the `TRY` guard around the (possibly residual) body
//!   premise.

use tekmerion::tools::arith_derive::{
    compose_body, compose_outer, derive_pointer_components, inner_operand_indices, sum_over_bound,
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

/// The runtime role map `emit.rs` builds for the `madd` inner invariant.
fn base_roles() -> StateRoleMap {
    let (_, outer) = decoded_chain();
    let (left, right) = inner_operand_indices(&outer.certificate.contract.index, "n")
        .expect("the decoded addresses determine the operand indices");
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
        .with_register(
            "x11",
            RegisterRole::Limb {
                register: "X11".to_string(),
                array: "x3".to_string(),
                index: Some(left),
            },
        )
        .with_register(
            "x12",
            RegisterRole::Limb {
                register: "X12".to_string(),
                array: "x5".to_string(),
                index: Some(right),
            },
        )
        .with_entry_ghost("x6", "l0")
        .with_entry_ghost("x7", "h0")
        .with_entry_ghost("x8", "c0")
}

fn wired_roles() -> StateRoleMap {
    let steps = madd_slice();
    let plan = kernel();
    let roles = base_roles();
    let components = derive_pointer_components(&steps, &plan, &roles, "X10")
        .expect("the decoded madd addresses determine the operand pointers");
    roles.with_pointers(components)
}

fn relation() -> PositionalRelation {
    let (_, outer) = decoded_chain();
    let rel = PositionalRelation::from_outer(&outer).expect("the composed relation is positional");
    let words = rel.entry_words();
    let zero = !words.is_empty()
        && tekmerion::tools::arith_derive::entry_words_zeroed(&madd_slice(), &words);
    rel.with_zero_entry(zero).with_destination_name("z")
}

/// The real decomposition of the decoded slice: the inner body is the eight
/// decoded steps `0x50..0x6c` (Vec indices 20..28) and the accumulated set is
/// the decoded `mul/adds/adcs/adc` (indices 22/24/25/26), which `relative`
/// renders as `3;5;6;7` — exactly the `[3;5;6;7]` the emitter passes to
/// `ARM_ACCSIM_TAC`.
fn body_decomposition() -> BodyDecomposition {
    BodyDecomposition {
        prologue: (4, 20),
        inner: (20, 28),
        epilogue: (28, 34),
        accumulate: vec![22, 24, 25, 26],
    }
}

/// Render the emitted inner recovery for the real decoded slice.
fn padown_text() -> String {
    let steps = madd_slice();
    let plan = kernel();
    let roles = wired_roles();
    let (summation, outer) = decoded_chain();
    let inner = relation()
        .inner_recursion_lowered(&plan, &roles)
        .expect("the inner recursion lowers with the derived pointers");
    let body = body_decomposition();
    inner_padown_close(
        "BIGNUM_MADD_EXEC",
        &plan,
        &body,
        &inner,
        &steps,
        &roles,
        &outer,
        &summation,
    )
}

/// The body premise is the verbose accumulate run over the decoded eight-step
/// slice, and its conclusion is split into the five verbose-form conjuncts.
#[test]
fn the_body_step_splits_the_verbose_five_conjuncts() {
    let text = padown_text();

    assert!(
        text.contains("REWRITE_TAC(!simulation_precanon_thms) THEN ENSURES_INIT_TAC \"s0\""),
        "the body does not start the verbose simulation flow:\n{text}"
    );
    // XCII.221: the keep-step accumulate stepper carries the decoded set as the
    // per-step accumulate flag (`true` on 3/5/6/7: mul, adds, adcs, adc).
    for k in [3, 5, 6, 7] {
        let needle = format!("ARM_VACCSTEP_KEEP_TAC BIGNUM_MADD_EXEC true \"s{k}\" [`memory`]");
        assert!(
            text.contains(&needle),
            "the body simulation is not the keep-step eight-step accumulator run over the decoded set (`{needle}`):\n{text}"
        );
    }
    assert!(
        !text.contains("ARM_ACCSIM_TAC BIGNUM_MADD_EXEC [3;5;6;7]"),
        "the body must not use the discarding aggregate simulator:\n{text}"
    );
    assert!(
        text.contains("THEN REPEAT CONJ_TAC THENL [ "),
        "the body conclusion is not split into conjuncts:\n{text}"
    );

    // The four non-accumulator conjunct tactics (the surviving pointer successor
    // and the counter step are both closed by `WORD_RULE`).
    let branches = [
        // progress bound
        "MATCH_MP_TAC(ARITH_RULE `(b:num) + 1 <= c ==> b <= c`) THEN ASM_REWRITE_TAC[]",
        // surviving pointer successor – a closed word identity
        "CONV_TAC WORD_RULE",
        // modulo flag
        "(i' + 1) MOD 2 EXP dimindex (:64) = i' + 1",
    ];
    for branch in branches {
        assert!(
            text.contains(branch),
            "the five-branch split is missing a closing conjunct tactic `{branch}`:\n{text}"
        );
    }
}

/// The accumulator conjunct is attempted with the named accumulator/bound
/// lemmas, guarded so a non-closing attempt leaves the residual (XCII.213
/// found it is not derivable: the simulation drops the pre-state accumulator
/// and the load provenance).
#[test]
fn the_accumulator_attempt_is_guarded_and_named() {
    let text = padown_text();
    assert!(
        text.contains("TRY(REWRITE_TAC[NSUM_APPEND_ONE; ACC_BOUND_3WORD]"),
        "the accumulator attempt does not use the accumulator/bound lemmas:\n{text}"
    );
    assert!(
        text.contains("MATCH_MP_TAC EQUAL_FROM_CONGRUENT_REAL"),
        "the accumulator attempt does not identify the two sides via congruence:\n{text}"
    );
}

/// The verbose stepper names the decoded accumulate set (`[3;5;6;7]`) and the
/// body no longer leans on the `sum_sN`/`carry_sN` successor spellings: the
/// retained pre-state lets `ASM_SIMP_TAC` absorb them, so the surviving pointer
/// successor is a plain word identity.
#[test]
fn the_verbose_stepper_names_the_decoded_accumulate_set() {
    let text = padown_text();
    assert!(
        text.contains("ARM_VACCSTEP_KEEP_TAC BIGNUM_MADD_EXEC true \"s3\" [`memory`]")
            && text.contains("ARM_VACCSTEP_KEEP_TAC BIGNUM_MADD_EXEC false \"s8\" [`memory`]"),
        "the keep-step stepper does not name the decoded accumulate set:\n{text}"
    );
    for token in ["carry_s3", "sum_s3", "carry_s5", "sum_s5"] {
        assert!(
            !text.contains(token),
            "the verbose-form split should not name the absorbed `{token}`:\n{text}"
        );
    }
}

/// The assembly keeps the body premise guarded: a body split that cannot close
/// (the accumulator remains open) must leave the residual, never raise.
#[test]
fn the_body_premise_stays_guarded() {
    let source = include_str!("../src/tools/emit.rs");
    assert!(
        source.contains("TRY ({body_step});"),
        "the emitted inner body premise is not guarded"
    );
    assert!(
        !source.contains("\n             {body_step}; \\"),
        "an unguarded body premise would raise instead of leaving a residual"
    );
}

//! XCII.268 (T11.49.2.3 / T11.49.2.4) — the two remaining §5.2 fences.
//!
//! Fence 1 (T11.49.2.4): the accumulator close refuses unless the decoded role
//! map exposes three ordered `RegisterRole::Word` entries, instead of falling
//! back to `X6`/`X7`/`X8`.
//!
//! Fence 2 (T11.49.2.3): `prologue_branch_decision` (the `csel`/`b.ls` extent
//! assertion, and the `MADD_VAL_CSEL_MIN`/`MADD_VAL_CSEL_SUB`/`MADD_LS_PURE`
//! applications it carries) is emitted only when [`decoded_padown_idiom`] sees
//! the decoded `cmp; csel lo; subs; csel hs; subs; b.ls` clamp-and-skip idiom
//! immediately ahead of the inner head.  For a non-matching preamble the emitter
//! omits the split/zero arms, so no `madd`-shaped branch decision is emitted
//! under `TRY`.
//!
//! The real `bignum_madd` decode makes both predicates true, so its emitted
//! bytes are unchanged (`arm.bignum_madd` anchor `9b72b5a0…`, 470313 B).

use tekmerion::tools::arith_derive::{
    compose_body, compose_outer, sum_over_bound, Arch, ArrayRole, BodyComposition,
    BodyDecomposition, KernelPlan, LoopBound, OuterLoopContract, RegisterRole, StateRoleMap,
    Summation,
};
use tekmerion::tools::derive::Step;
use tekmerion::tools::disasm::parse_disassembly;
use tekmerion::tools::emit::{decoded_padown_idiom, inner_padown_close_checked, EmitError};

/// A branch-decision application that appears only inside
/// `prologue_branch_decision` (`emit.rs`), never in the inlined helper
/// definitions (which say `let MADD_LS_PURE = prove`).
const LS_PURE_USE: &str = "REWRITE_TAC[MADD_LS_PURE]";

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
  68: adc x8, xzr, xzr\n\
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

fn real_body() -> BodyDecomposition {
    BodyDecomposition {
        prologue: (5, 20),
        inner: (21, 29),
        epilogue: (30, 34),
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

/// The same roles, but the high accumulator word role is missing: only two
/// `RegisterRole::Word` entries remain.
fn roles_two_words() -> StateRoleMap {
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
        .with_entry_ghost("x6", "l0")
        .with_entry_ghost("x7", "h0")
        .with_entry_ghost("x8", "c0")
}

fn inner_text() -> &'static str {
    "ENSURES_WHILE_PADOWN_TAC `N:num` `0` `pc + 0x50` `pc + 0x70` \
     `\\p1:num s. T`"
}

fn render_with(
    steps: &[Step],
    body: &BodyDecomposition,
    roles: &StateRoleMap,
) -> Result<String, EmitError> {
    let (summation, outer) = decoded_chain();
    inner_padown_close_checked(
        "BIGNUM_MADD_EXEC",
        &kernel(),
        body,
        inner_text(),
        steps,
        roles,
        &outer,
        &summation,
    )
}

/// Mutate one decoded step in place and return the whole slice.
fn sliced_with(mutate: impl FnOnce(&mut [Step])) -> Vec<Step> {
    let mut steps = madd_slice();
    mutate(&mut steps);
    steps
}

/// Locate the step at a given byte address in the decoded slice.
fn step_at_mut(steps: &mut [Step], address: i64) -> &mut Step {
    steps
        .iter_mut()
        .find(|step| step.address == address)
        .unwrap_or_else(|| panic!("no decoded step at 0x{address:x}"))
}

/// The real decoded `madd` preamble is the clamp-and-skip idiom.
#[test]
fn the_real_madd_preamble_is_the_padown_idiom() {
    let steps = madd_slice();
    assert!(
        decoded_padown_idiom(&steps, &real_body()),
        "the real madd preamble must be recognised as the cmp/csel-lo/subs/csel-hs/subs/b.ls idiom"
    );
}

/// Removing any element of the idiom makes the predicate false.  Each mutation
/// keeps a control branch before the inner head, so only the shape check can
/// reject it.
#[test]
fn a_preamble_missing_an_idiom_element_is_rejected() {
    let body = real_body();

    // No `cmp`: the first element is `cmn`.
    let no_cmp = sliced_with(|steps| {
        step_at_mut(steps, 0x24).mnemonic = "cmn".to_string();
    });
    assert!(
        !decoded_padown_idiom(&no_cmp, &body),
        "a preamble without the `cmp` must be rejected"
    );

    // No `csel lo`: the min clamp uses condition `ne`.
    let no_csel_lo = sliced_with(|steps| {
        let step = step_at_mut(steps, 0x28);
        *step.operands.last_mut().expect("csel has a condition") = "ne".to_string();
    });
    assert!(
        !decoded_padown_idiom(&no_csel_lo, &body),
        "a preamble without the `csel lo` must be rejected"
    );

    // No `csel hs`: the clamped difference uses condition `ne`.
    let no_csel_hs = sliced_with(|steps| {
        let step = step_at_mut(steps, 0x30);
        *step.operands.last_mut().expect("csel has a condition") = "ne".to_string();
    });
    assert!(
        !decoded_padown_idiom(&no_csel_hs, &body),
        "a preamble without the `csel hs` must be rejected"
    );

    // No `b.ls`: the guard is a `b.ne` (still a control branch).
    let no_bls = sliced_with(|steps| {
        step_at_mut(steps, 0x38).mnemonic = "b.ne".to_string();
    });
    assert!(
        !decoded_padown_idiom(&no_bls, &body),
        "a preamble whose guard is not `b.ls` must be rejected"
    );
}

/// The real madd plan emits the branch-decision application; a plan whose
/// preamble lacks the idiom does not (the split/zero arms are omitted).
#[test]
fn the_branch_decision_is_emitted_only_for_the_idiom() {
    let real = render_with(&madd_slice(), &real_body(), &roles())
        .expect("the real madd construction must succeed");
    assert!(
        real.contains(LS_PURE_USE),
        "the real madd plan is missing the b.ls branch decision"
    );

    let no_bls = sliced_with(|steps| {
        step_at_mut(steps, 0x38).mnemonic = "b.ne".to_string();
    });
    let non_idiom = render_with(&no_bls, &real_body(), &roles())
        .expect("a non-idiom plan must still render (the arms are omitted, not errored)");
    assert!(
        !non_idiom.contains(LS_PURE_USE),
        "a non-idiom plan still emitted the madd-shaped b.ls branch decision"
    );
}

/// Fewer than three decoded word roles is a typed refusal, not a silent
/// fallback to `X6`/`X7`/`X8`.
#[test]
fn fewer_than_three_word_roles_refuses_the_close() {
    let error = render_with(&madd_slice(), &real_body(), &roles_two_words())
        .expect_err("the close must refuse when only two word roles are decoded");
    match error {
        EmitError::Other(message) => assert_eq!(
            message, "the accumulator close needs three word roles; decoded 2",
            "the refusal must name the decoded word-role count"
        ),
        other => panic!("expected EmitError::Other, got {other:?}"),
    }
}

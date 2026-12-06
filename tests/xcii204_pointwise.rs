//! XCII.204 — the pointwise destination frame is instantiated with the
//! pre-store state.
//!
//! `BIGNUM_FROM_MEMORY_POINTWISE_FRAME` does not determine its pre-store state
//! `s` from its conclusion, so `MATCH_MP_TAC` leaves the antecedent as an
//! existential `?s. …` (HOL's `MATCH_MP_TAC` uses `SIMPLE_CHOOSE` on the
//! antecedent-only variables).  The emit-side close therefore has to choose the
//! witness; the derived choice is the pre-store state the exit arithmetic
//! already names (`s1`), and the four conjuncts must be split so each is
//! separately observable.
//!
//! This test pins the *emission*, not a kernel close: the two captures in
//! `research/receipts/xcii204-pointwise.md` are reported verbatim and did not
//! reach the split (the first was a malformed `val (…) s1` term, the second hit
//! `EXISTS_TAC`'s exact-type check on a type-polymorphic bare `s1`, which the
//! outer `TRY` swallowed).  The emitter now derives the witness from the goal's
//! bound-variable type via `mk_var (pre_state, type_of v)`, so the witness keeps
//! the emitter's state name *and* the goal's type without a hard-coded
//! architecture type.

use tekmerion::tools::arith_derive::{
    compose_body, compose_outer, derived_exit_facts, discover_madd_remainder, sum_over_bound, Arch,
    ArrayRole, BodyComposition, BodyDecomposition, KernelPlan, LoopBound, OuterLoopContract,
    RegisterRole, SearchBudget, StateRoleMap, Summation,
};
use tekmerion::tools::derive::Step;
use tekmerion::tools::disasm::parse_disassembly;
use tekmerion::tools::emit::{
    inner_padown_close, render_derived_exit_tactic, render_derived_exit_tactic_with_carrier,
};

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

fn body() -> BodyDecomposition {
    BodyDecomposition {
        prologue: (5, 20),
        inner: (21, 29),
        epilogue: (30, 34),
        accumulate: vec![20, 22, 23, 24],
    }
}

/// The role map with the three carry words realised as `low`, `mid`, `high`.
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

fn facts() -> Vec<tekmerion::tools::arith_derive::ExitFact> {
    let (summation, outer) = decoded_chain();
    let discovery = discover_madd_remainder(&outer, &summation, &SearchBudget::default())
        .expect("the discovery runs on the real decoded madd chain");
    derived_exit_facts(&discovery).expect("all five relations are derived and justified")
}

#[test]
fn the_pointwise_frame_is_instantiated_with_a_type_safe_derived_witness() {
    let tactic = render();

    // `MATCH_MP_TAC` leaves the antecedent-only state existentially quantified;
    // the close reads that bound variable to give the witness the goal's own
    // type (a bare `s1` would parse type-polymorphic and fail `EXISTS_TAC`'s
    // exact-type check).
    assert!(
        tactic.contains("dest_exists (snd gl)"),
        "the witness is not read from the goal's existential:\n{tactic}"
    );
    assert!(
        tactic.contains("EXISTS_TAC (mk_var (\"s1\", type_of v)) gl"),
        "the witness is not the pre-store state with the goal's type:\n{tactic}"
    );
    // No bare, type-polymorphic witness is emitted (this is the XCII.204
    // capture-2 defect).
    assert!(
        !tactic.contains("EXISTS_TAC `s1`"),
        "a bare `EXISTS_TAC s1` would fail the exact-type check:\n{tactic}"
    );

    // The four conjuncts are split so each is separately observable.
    assert!(
        tactic.contains("REPEAT CONJ_TAC THENL"),
        "the pointwise antecedent is not split:\n{tactic}"
    );

    // Conjunct 1: the `VAL_BOUND` word bound; conjunct 2: `WORD_VAL`.
    assert!(
        tactic.contains("(ISPEC `(read X6 s1):int64` VAL_BOUND)"),
        "the `VAL_BOUND` bound for the low word is missing:\n{tactic}"
    );
    assert!(
        tactic.contains("(ISPEC `(read X6 s1):int64` WORD_VAL)"),
        "the `VAL`/`WORD` inverse is missing:\n{tactic}"
    );

    // Conjunct 3: the no-wrap bound and the intra-array non-overlap, then the
    // orthogonal read over the kept step equations.
    assert!(
        tactic.contains("NONOVERLAPPING_IMP_SMALL_2"),
        "the no-wrap bound is not derived from the specification:\n{tactic}"
    );
    assert!(
        tactic.contains("WITHIN_ARRAY_POINTWISE"),
        "the intra-array non-overlap is not used:\n{tactic}"
    );
    assert!(
        tactic.contains("READ_OVER_WRITE_ORTHOGONAL_TAC"),
        "the orthogonality is not applied to the rewound reads:\n{tactic}"
    );

    // Conjunct 4: the definitional pre-store decomposition at the witness.
    assert!(
        tactic.contains("BIGNUM_FROM_MEMORY"),
        "the pre-store decomposition does not unfold `bignum_from_memory`:\n{tactic}"
    );
    assert!(
        tactic.contains("NSUM_DELETE"),
        "the pre-store decomposition does not split at the stored limb:\n{tactic}"
    );
    assert!(
        tactic.contains("val (read (memory :> bytes64 (word_add (word z) (word (8 * i)))) s1)"),
        "the decomposition does not name the pre-store limb at the witness:\n{tactic}"
    );
}

#[test]
fn the_witness_follows_the_pre_store_state_name() {
    // The witness must be derived from the emitter's own state numbering, not
    // hard-coded.  Render the same facts with a different pre-store name.
    let tactic = render_derived_exit_tactic_with_carrier(
        &facts(),
        "z",
        "i",
        "p",
        "s7",
        "s9",
        "X6",
        "TRY (MATCH_MP_TAC (REWRITE_RULE[GSYM ADD1] NESTED_CONSERVATION))",
        true,
    );
    assert!(
        tactic.contains("EXISTS_TAC (mk_var (\"s7\", type_of v)) gl"),
        "the witness does not follow the pre-store state name:\n{tactic}"
    );
    assert!(
        tactic.contains("val (read (memory :> bytes64 (word_add (word z) (word (8 * i)))) s7)"),
        "the pre-store decomposition does not use the pre-store state:\n{tactic}"
    );
}

#[test]
fn the_uninstantiated_renderer_remains_uninstantiated() {
    // The XCII.199 negative pin: the 7-argument renderer is the *uninstantiated*
    // path and must not guess a pointwise witness.
    let tactic = render_derived_exit_tactic(&facts(), "z", "i", "p", "s1", "s5", "X6");
    assert!(
        !tactic.contains("mk_var"),
        "the uninstantiated renderer emitted a witness:\n{tactic}"
    );
    assert!(
        !tactic.contains("dest_exists"),
        "the uninstantiated renderer emitted the pointwise close:\n{tactic}"
    );
    assert!(
        !tactic.contains("EXISTS_TAC"),
        "the uninstantiated renderer emitted a witness:\n{tactic}"
    );
}

//! XCII.205 — the pointwise destination-frame close, as actually run.
//!
//! XCII.204 instantiated goal 2 with the pre-store witness and split its four
//! conjuncts, but the split was never executed (both captures were spent on
//! encoding defects).  XCII.205 ran it:
//!
//! * capture 1 (block unchanged from XCII.204): conjuncts 1 (`VAL_BOUND`),
//!   2 (`WORD_VAL`) and 3 (`forall j`, the destination-limb equality) **closed**.
//!   Only conjunct 4 (the pre-store decomposition) remained, as goal 2:
//!   `bignum_from_memory (word z,p) s1 = 2 EXP (64 * i) * … + Rghost`.
//! * capture 2 (a first decomposition fix) left a byte-identical residual,
//!   because the closing tactic's `hd (type_vars_in_term …)` raised: the
//!   quotation `read (memory :> …) s1` already fixes the state type, so the
//!   type-variable list is empty.  The `TRY` swallowed the `Failure "hd"`.
//! * the corrected guard instantiates only when a type variable remains, and a
//!   local HOL replay on the **exact** 151-hypothesis goal-2 context closed it.
//!
//! This test pins the corrected emission: the guarded instantiation, the
//! `NSUM_DELETE` dispatch on the beta-redex, and the three direct conjuncts that
//! capture 1 observed close.

use tekmerion::tools::arith_derive::{
    compose_body, compose_outer, derived_exit_facts, discover_madd_remainder, sum_over_bound, Arch,
    ArrayRole, BodyComposition, BodyDecomposition, KernelPlan, LoopBound, OuterLoopContract,
    RegisterRole, SearchBudget, StateRoleMap, Summation,
};
use tekmerion::tools::derive::Step;
use tekmerion::tools::disasm::parse_disassembly;
use tekmerion::tools::emit::{inner_padown_close, render_derived_exit_tactic_with_carrier};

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

fn facts() -> Vec<tekmerion::tools::arith_derive::ExitFact> {
    let (summation, outer) = decoded_chain();
    let discovery = discover_madd_remainder(&outer, &summation, &SearchBudget::default())
        .expect("the discovery runs on the real decoded madd chain");
    derived_exit_facts(&discovery).expect("all five relations are derived and justified")
}

#[test]
fn the_decomposition_instantiates_only_remaining_type_variables() {
    let tactic = render();

    // The XCII.205 capture-2 defect: `hd (type_vars_in_term …)` raised because
    // `read (memory :> …) s1` already fixes the state type, so the list is
    // empty and the outer `TRY` swallowed the `Failure "hd"`.
    assert!(
        tactic.contains("match type_vars_in_term t with [] -> t | tv::_ -> inst [(tv,ty)] t"),
        "the decomposition does not guard the type instantiation:\n{tactic}"
    );
    assert!(
        !tactic.contains("hd (type_vars_in_term"),
        "the unguarded `hd` that broke capture 2 is still emitted:\n{tactic}"
    );
    // The pre-store variable is still located by name in the goal.
    assert!(
        tactic.contains("find (fun v -> fst (dest_var v) = \"s1\") (frees w)"),
        "the decomposition does not read the pre-store variable from the goal:\n{tactic}"
    );
}

#[test]
fn the_decomposition_dispatches_nsum_delete_on_the_beta_redex() {
    let tactic = render();

    // `NSUM_DELETE` is `f a + nsum (s DELETE a) f = nsum s f`.  Matching its
    // conclusion needs the `f a` beta-redex, not the pre-reduced limb; capture 1
    // left conjunct 4 open because the old `CONV_TAC SYM_CONV THEN
    // MATCH_MP_TAC NSUM_DELETE` reported `No match`.
    assert!(
        tactic.contains("MATCH_MP_TAC (GSYM NSUM_DELETE)"),
        "the decomposition does not apply `GSYM NSUM_DELETE`:\n{tactic}"
    );
    assert!(
        !tactic.contains("CONV_TAC SYM_CONV"),
        "the old, non-matching orientation is still emitted:\n{tactic}"
    );
    assert!(
        tactic.contains("BETA_TAC THEN REWRITE_TAC[]"),
        "the decomposition does not beta-reduce the redex back to the limb:\n{tactic}"
    );
    // The beta-redex `(\j:num. …) i` that `NSUM_DELETE` can match.
    assert!(
        tactic.contains(
            "(\\j:num. 2 EXP (64 * j) * val (read (memory :> bytes64 (word_add (word z) (word (8 * j)))) s1)) i"
        ),
        "the decomposition does not state the limb as a beta-redex:\n{tactic}"
    );
}

#[test]
fn the_three_direct_conjuncts_remain_emitted() {
    // Capture 1 observed conjuncts 1, 2 and 3 close; the emission for them is
    // unchanged by the conjunct-4 fix.
    let tactic = render();

    assert!(
        tactic.contains("(ISPEC `(read X6 s1):int64` VAL_BOUND)"),
        "conjunct 1 (`VAL_BOUND`) is missing:\n{tactic}"
    );
    assert!(
        tactic.contains("(ISPEC `(read X6 s1):int64` WORD_VAL)"),
        "conjunct 2 (`WORD_VAL`) is missing:\n{tactic}"
    );
    assert!(
        tactic.contains("NONOVERLAPPING_IMP_SMALL_2"),
        "conjunct 3's no-wrap bound is missing:\n{tactic}"
    );
    assert!(
        tactic.contains("WITHIN_ARRAY_POINTWISE"),
        "conjunct 3's intra-array non-overlap is missing:\n{tactic}"
    );
    assert!(
        tactic.contains("READ_OVER_WRITE_ORTHOGONAL_TAC"),
        "conjunct 3's orthogonal read is missing:\n{tactic}"
    );
}

#[test]
fn the_outer_witness_remains_goal_derived() {
    let tactic = render();
    assert!(
        tactic.contains("dest_exists (snd gl)"),
        "the witness is not read from the goal's existential:\n{tactic}"
    );
    assert!(
        tactic.contains("EXISTS_TAC (mk_var (\"s1\", type_of v)) gl"),
        "the witness is not the pre-store state with the goal's type:\n{tactic}"
    );
}

#[test]
fn the_pre_store_limb_literal_survives_the_guard() {
    let tactic = render();
    // The outer decomposition witness keeps the pre-reduced limb literal; only
    // the inner dispatch uses the beta-redex.
    assert!(
        tactic.contains("val (read (memory :> bytes64 (word_add (word z) (word (8 * i)))) s1)"),
        "the decomposition does not name the pre-store limb at the witness:\n{tactic}"
    );

    // The guard and literal follow the emitter's pre-store state name.
    let renamed = render_derived_exit_tactic_with_carrier(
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
        renamed.contains("find (fun v -> fst (dest_var v) = \"s7\") (frees w)"),
        "the decomposition does not follow the pre-store name:\n{renamed}"
    );
    assert!(
        renamed.contains("val (read (memory :> bytes64 (word_add (word z) (word (8 * i)))) s7)"),
        "the decomposition literal does not follow the pre-store name:\n{renamed}"
    );
}

//! XCII.220 (T11.42.5) — the `madd` inner-body accumulator, and the body-revert fix.
//!
//! Two facts are pinned here.
//!
//! 1. **The body no longer reverts.**  XCII.214's final tree replaced the pointer
//!    successor arithmetic with a bare `CONV_TAC WORD_RULE`.  That cannot decide
//!    the nat subtraction `8*(MIN-i')` against `8*(MIN-(i'+1))+8`, so the pointer
//!    branch raised and the outer `TRY` reverted the whole body: the XCII.216
//!    residual was the raw body premise (snapshot `088d74c9`), *not* the
//!    accumulator.  The emitter now restores the successor arithmetic and then
//!    decides the resulting closed word identity with `WORD_RULE`.
//!
//! 2. **The accumulator identity has a constant-coefficient certificate.**  The
//!    conservation
//!
//!    ```text
//!    A' = C + Z + S'            (post-state accumulator)
//!    ```
//!
//!    is the linear combination `c1 + c3 - c5` of the three retained structures
//!    (pre-state accumulator `c1`, the weighted carry transition `c3`, and the
//!    partial-sum extension `c5`).  The complete solver returns exactly those
//!    constant coefficients, which selects the fact order the assembled proof
//!    must use: pre-state, transition, split.  This is a model of the algebraic
//!    shape; it does not by itself discharge the HOL memory/reindexing step.

use tekmerion::tools::arith_derive::{
    compose_body, compose_outer, solve_complete, sum_over_bound, Arch, ArrayRole, BasePoly,
    BodyComposition, BodyDecomposition, KernelPlan, LinearEquation, LoopBound, OuterComposition,
    OuterLoopContract, Quantity, RegisterRole, SearchBudget, SolvePath, SolveStatus, StateRoleMap,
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

// ---------------------------------------------------------------------------
// 1. The body's pointer successor is the arithmetic rewrite, then WORD_RULE
// ---------------------------------------------------------------------------

/// XCII.216 regressed to the raw body premise because the pointer branch was a
/// bare `CONV_TAC WORD_RULE` on the un-reduced nat identity.  The emitted body
/// must first rewrite `8*(MIN-i')` to `8*(MIN-(i'+1))+8` (a hypothesis-driven
/// arithmetic step) and *then* close the resulting word identity with
/// `WORD_RULE`.  Both must appear, and the split must have the accumulator plus
/// four closing branches.
#[test]
fn the_body_pointer_branch_restores_the_successor_arithmetic() {
    let tactic = render();

    // The successor rewrite that the bare WORD_RULE could not perform.
    assert!(
        tactic.contains("8 * (MIN (i + 1) m - i') = 8 * (MIN (i + 1) m - (i' + 1)) + 8"),
        "the pointer successor arithmetic is not emitted:\n{tactic}"
    );
    // It is followed by the closed-identity decision, not by a bare CONV.
    assert!(
        tactic.contains("REWRITE_TAC[WORD_ADD_ASSOC; GSYM WORD_ADD] THEN CONV_TAC WORD_RULE"),
        "the pointer branch does not finish with WORD_RULE on the closed identity:\n{tactic}"
    );
    // The verbose stepper and the five-branch split are still in place; XCII.221
    // replaced the discarding accumulate stepper with the keep-step form so the
    // body's state equations (and the memory-preservation facts they imply) survive.
    assert!(
        tactic.contains("ARM_VACCSTEP_KEEP_TAC BIGNUM_MADD_EXEC"),
        "the keep-step verbose accumulate stepper is not used:\n{tactic}"
    );
    assert!(
        tactic
            .contains("REPEAT CONJ_TAC THENL [ TRY(REWRITE_TAC[NSUM_APPEND_ONE; ACC_BOUND_3WORD]"),
        "the five-branch split with the guarded accumulator is not emitted:\n{tactic}"
    );
}

// ---------------------------------------------------------------------------
// 2. The accumulator identity is the constant combination c1 + c3 - c5
// ---------------------------------------------------------------------------

fn q(name: &str) -> Quantity {
    Quantity::value(name)
}

fn equation(terms: &[(&str, i64)]) -> LinearEquation {
    let mut form = LinearEquation::zero();
    for (name, coefficient) in terms {
        form.add_term(q(name), BasePoly::constant(*coefficient));
    }
    form
}

fn replay(columns: &[LinearEquation], coefficients: &[BasePoly]) -> LinearEquation {
    let mut combined = LinearEquation::zero();
    for (column, coefficient) in columns.iter().zip(coefficients) {
        combined = combined.add(&column.scale(coefficient));
    }
    combined
}

/// The three retained structures over the accumulator's monomials:
///
/// * `c1` pre-state conservation `A = C + Z + S_pre`;
/// * `c3` weighted carry transition `A' = A + P` (the `B^3` carry is zero after
///   range elimination, `ACC_BOUND_3WORD`);
/// * `c5` partial-sum extension `S' = S_pre + P` (`NSUM_APPEND_ONE`, the appended
///   term is the product `P = mullo + B*mulhi`).
///
/// The target `A' = C + Z + S'` is `c1 + c3 - c5`, i.e. constant coefficients.
#[test]
fn the_accumulator_identity_has_constant_coefficients() {
    let pre_state = equation(&[("A", 1), ("C", -1), ("Z", -1), ("S_pre", -1)]);
    let transition = equation(&[("A_post", 1), ("A", -1), ("P", -1)]);
    let extension = equation(&[("S_post", 1), ("S_pre", -1), ("P", -1)]);
    let columns = vec![pre_state, transition, extension];
    let target = equation(&[("A_post", 1), ("C", -1), ("Z", -1), ("S_post", -1)]);

    let report = solve_complete(&target, &columns, &SearchBudget::unlimited());
    assert_eq!(
        report.status,
        SolveStatus::Solved,
        "the accumulator identity is a constant-coefficient combination: {report:?}"
    );

    // The certificate is exact: replaying the coefficients reproduces the target.
    let combined = replay(&columns, &report.coefficients);
    assert!(
        combined.same_as(&target),
        "the solver's combination must be exactly the target: {combined:?}"
    );

    // The selected order is pre-state, transition, split, with signs (+,+,−).
    assert_eq!(
        report.coefficients,
        vec![
            BasePoly::constant(1),
            BasePoly::constant(1),
            BasePoly::constant(-1)
        ],
        "λ = (1, 1, -1) over (c1, c3, c5): {report:?}"
    );
    // The greedy fast path suffices for a triangular constant system; either path
    // is acceptable, but the outcome must be a genuine solve, not a refusal.
    assert!(
        matches!(
            report.path,
            SolvePath::Greedy | SolvePath::GreedyThenBareiss | SolvePath::LinearCertificate
        ),
        "unexpected solve path: {report:?}"
    );
}

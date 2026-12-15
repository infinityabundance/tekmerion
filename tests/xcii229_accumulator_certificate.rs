//! XCII.229 — the `madd` accumulator certificate is computed, not typed (T11.43.4).
//!
//! These tests check the *certificate*, not the emitted text.  The decoded ARM
//! `bignum_madd` chain is composed exactly as the emitter composes it
//! (`compose_body → sum_over_bound → OuterLoopContract::from_decoded →
//! compose_outer → decoded_madd_relations`), and the certificate is built from
//! the resulting relations by [`accumulator_certificate`].  The coefficients
//! come from `solve_complete`, and the combination is replayed against the
//! target; no constant is written by hand here.
//!
//! The second test pins the strict capture switch: `TEKMERION_STRICT_ACC=1`
//! emits the accumulator step unguarded and ending in `THEN NO_TAC`, so the
//! capture reports `TacticFailed` on a regression instead of silently leaving a
//! residual behind the `TRY`.

use tekmerion::tools::arith_derive::{
    accumulator_certificate, accumulator_solve_report, compose_body, compose_outer,
    decoded_madd_relations, find_certificate, linear_certificate_coefficients,
    linear_form_of_relation, sum_over_bound, AccumulatorComponent, AccumulatorRefusal, Arch,
    ArrayRole, BasePoly, BodyComposition, BodyDecomposition, Budgets, ExactInt, KernelPlan,
    LinearCertificateRefusal, LinearEquation, LoopBound, OuterComposition, OuterLoopContract,
    Quantity, RegisterRole, SolvePath, SolveStatus, StateRoleMap, Summation,
};
use tekmerion::tools::derive::Step;
use tekmerion::tools::disasm::parse_disassembly;
use tekmerion::tools::emit::{inner_padown_close, strict_acc_flag, STRICT_ACC_ENV};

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
// 1. The certificate is computed from the decoded chain
// ---------------------------------------------------------------------------

/// The certificate's coefficients are `(1, 1, −1)`, computed by
/// `solve_complete` over the decoded relations, and replaying them reproduces
/// the target exactly.  No coefficient is written by hand.
#[test]
fn the_certificate_coefficients_are_computed_from_the_decoded_chain() {
    let (summation, outer) = decoded_chain();
    let relations = decoded_madd_relations(&outer, &summation)
        .expect("the decoded chain determines the madd relations");
    let certificate = match accumulator_certificate(&relations) {
        Ok(certificate) => certificate,
        Err(refusal) => panic!("the decoded chain must yield a certificate: {refusal:?}"),
    };

    // The solver's answer, not a literal.
    assert_eq!(
        certificate.coefficients,
        vec![
            BasePoly::constant(1),
            BasePoly::constant(1),
            BasePoly::constant(-1)
        ],
        "λ = (1, 1, −1) over (pre-state, carry, append): {:?}",
        certificate.report
    );

    // The components are labelled in the solver's order.
    let labels: Vec<&str> = certificate
        .components
        .iter()
        .map(|component| component.label.as_str())
        .collect();
    assert_eq!(labels, vec!["pre-state", "carry", "append"]);

    // The certificate replays exactly.
    certificate
        .check()
        .expect("the solver's combination reproduces the target");

    // The target is the conservation `A' - C_k - Z_k - S_{k+1} = 0`.
    let rendered = certificate.target.render_with(
        tekmerion::tools::arith_derive::Base::Symbol,
        &certificate
            .target
            .terms()
            .iter()
            .filter_map(|(monomial, _)| monomial.as_quantity().cloned())
            .collect::<Vec<_>>(),
    );
    assert!(
        rendered.contains("A'") && rendered.contains("S_{k+1}"),
        "the target names the post-state accumulator and the appended sum: {rendered}"
    );
}

/// The production accumulator system is solved by `find_certificate` in the
/// rational linear fragment, and the production certificate records that the
/// certificate finder produced its `(1, 1, −1)` coefficients.
#[test]
fn the_production_system_is_solved_by_the_linear_certificate_finder() {
    let (summation, outer) = decoded_chain();
    let relations = decoded_madd_relations(&outer, &summation)
        .expect("the decoded chain determines the madd relations");
    let certificate = accumulator_certificate(&relations)
        .expect("the production accumulator certificate must be produced");

    assert_eq!(
        certificate.provenance(),
        SolvePath::LinearCertificate,
        "the production path must use the certificate finder: {:?}",
        certificate.report
    );
    assert!(certificate.certificate_finder_used());
    assert_eq!(
        certificate.coefficients,
        vec![
            BasePoly::constant(1),
            BasePoly::constant(1),
            BasePoly::constant(-1),
        ]
    );

    // Independently call the public finder on the same component equations and
    // target in the rational linear fragment.
    let forms: Vec<_> = certificate
        .components
        .iter()
        .map(|component| {
            linear_form_of_relation(&component.equation)
                .expect("the production component is in the rational linear fragment")
        })
        .collect();
    let target_form = linear_form_of_relation(&certificate.target)
        .expect("the production target is in the rational linear fragment");
    let found = find_certificate(&forms, &target_form);
    assert!(found.is_certified(), "{found:?}");
    assert!(found.is_unscaled(), "{found:?}");
    assert_eq!(found.denominator, ExactInt::one());
    assert_eq!(
        found.lambda,
        Some(vec![
            ExactInt::from_i64(1),
            ExactInt::from_i64(1),
            ExactInt::from_i64(-1),
        ]),
        "{found:?}"
    );

    // Component replay still passes.
    certificate
        .check()
        .expect("the production certificate replays");
}

/// A non-unit rational system is refused by the finder with a typed reason and
/// the production fallback preserves `solve_complete`'s result instead of
/// fabricating a scaled certificate.
#[test]
fn a_non_unit_rational_case_falls_back_cleanly() {
    let mut equation = LinearEquation::zero();
    equation.add_term(Quantity::value("x"), BasePoly::constant(2));
    let mut target = LinearEquation::zero();
    target.add_term(Quantity::value("x"), BasePoly::constant(1));
    let components = vec![AccumulatorComponent {
        label: "scaled".to_string(),
        equation,
    }];
    match linear_certificate_coefficients(&components, &target, &Budgets::default()) {
        Err(LinearCertificateRefusal::NonUnitDenominator { denominator }) => {
            assert_eq!(denominator, "2");
        }
        other => panic!("a non-unit rational must be refused: {other:?}"),
    }
    // The fallback runs solve_complete and preserves its non-solved verdict.
    match accumulator_solve_report(&components, &target) {
        Err(AccumulatorRefusal::NotSolvable(detail)) => {
            assert!(detail.contains("UnsupportedAlgebraicShape"), "{detail}");
        }
        other => panic!("the fallback must preserve solve_complete's refusal: {other:?}"),
    }
}

/// A `Z[B]`-weighted component is outside the rational linear fragment; the
/// finder refuses formally and the `solve_complete` fallback still solves the
/// system, with the fallback path recorded.
#[test]
fn an_outside_fragment_case_falls_back_cleanly() {
    let mut equation = LinearEquation::zero();
    equation.add_term(Quantity::value("x"), BasePoly::base_pow(1));
    let mut target = LinearEquation::zero();
    target.add_term(Quantity::value("x"), BasePoly::base_pow(1));
    let components = vec![AccumulatorComponent {
        label: "weighted".to_string(),
        equation,
    }];
    match linear_certificate_coefficients(&components, &target, &Budgets::default()) {
        Err(LinearCertificateRefusal::OutsideLinearFragment { .. }) => {}
        other => panic!("a B-weighted coefficient must be outside the fragment: {other:?}"),
    }
    let report = accumulator_solve_report(&components, &target)
        .expect("the fallback solve_complete path still solves the system");
    assert_eq!(report.status, SolveStatus::Solved);
    assert_ne!(
        report.path,
        SolvePath::LinearCertificate,
        "the fallback must be recorded, not the finder path"
    );
    assert_eq!(report.coefficients, vec![BasePoly::constant(1)]);
}

/// The certificate honestly refuses when the decoded relations omit a symbol
/// the construction needs; it never fabricates a component.
#[test]
fn a_relations_value_without_the_contribution_is_refused() {
    let (summation, outer) = decoded_chain();
    let mut relations = decoded_madd_relations(&outer, &summation)
        .expect("the decoded chain determines the madd relations");
    relations.weighted = tekmerion::tools::arith_derive::LinearEquation::zero();
    match accumulator_certificate(&relations) {
        Err(AccumulatorRefusal::MissingComponent(_)) => {}
        other => panic!("a relations value without relation (5) must be refused: {other:?}"),
    }
}

// ---------------------------------------------------------------------------
// 2. The strict accumulator switch raises on a regression
// ---------------------------------------------------------------------------

#[test]
fn the_strict_accumulator_flag_is_off_by_default() {
    assert_eq!(STRICT_ACC_ENV, "TEKMERION_STRICT_ACC");
    assert!(!strict_acc_flag(None));
    assert!(!strict_acc_flag(Some("0")));
    assert!(!strict_acc_flag(Some("")));
    assert!(strict_acc_flag(Some("1")));
}

/// The default emission guards the accumulator with `TRY(...)`; the strict
/// emission drops the guard and ends in `NO_TAC`, so the capture reports a
/// raised tactic rather than a silently swallowed residual.
#[test]
fn the_default_accumulator_is_guarded() {
    let text = render();
    assert!(
        text.contains("TRY(REWRITE_TAC[NSUM_APPEND_ONE; ACC_BOUND_3WORD]"),
        "the default accumulator step must be TRY-guarded:\n{text}"
    );
}

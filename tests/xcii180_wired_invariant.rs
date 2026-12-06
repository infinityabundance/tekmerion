//! T11.39.6(b)/(c) — the discovered invariant reaches the emitted exit.
//!
//! XCII.179 discovered `I = Z + W*C − S` on the residual-monomial branch but
//! `emit` did not read it, so the artifact was byte-identical.  XCII.180 wires
//! the correction into the exit: the invariant is rendered in register terms
//! (`W = 2 EXP (64*val X9)`, `C = val X6 + B*val X7`) and the T11.39.7
//! obligations are emitted as real kernel subgoals.
//!
//! These tests pin the *input* to that rendering on the real decoded `madd`
//! chain: the correction must be a `Candidate` on `ResidualMonomial`, its
//! invariant must be `Z_k + C_k*W − S_k`, `D_T I` must reduce to zero, and the
//! ghost's index must be the outer counter `x9` (so `W` is a function of the
//! real register read, never a literal).  The kernel result of the emitted
//! artifact is reported in `research/receipts/xcii180-wired-invariant.md`.

use tekmerion::tools::arith_derive::{
    compose_body, compose_outer, discover_madd_correction, madd_frame, sum_over_bound, Arch, Base,
    BodyComposition, DiscoveryBranch, DiscoveryOutcome, ExponentialGhost, LoopBound,
    OuterLoopContract,
};
use tekmerion::tools::derive::Step;
use tekmerion::tools::disasm::parse_disassembly;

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

fn correction() -> tekmerion::tools::arith_derive::FrameDiscoveryResult {
    let (summation, outer) = decoded_chain();
    discover_madd_correction(&outer, &summation, &Default::default())
        .expect("the frame discovery runs on the real decoded madd chain")
}

// ---------------------------------------------------------------------------
// 1. The wiring gate: the exit only consumes a `Candidate`
// ---------------------------------------------------------------------------

#[test]
fn the_wired_correction_is_a_residual_monomial_candidate() {
    let correction = correction();
    match &correction.outcome {
        DiscoveryOutcome::Candidate { branch, .. } => {
            assert_eq!(*branch, DiscoveryBranch::ResidualMonomial);
        }
        other => {
            panic!("the correction must be a Candidate on the residual-monomial branch: {other:?}")
        }
    }
}

// ---------------------------------------------------------------------------
// 2. The wired invariant is exactly `Z_k + C_k*W = S_k`
// ---------------------------------------------------------------------------

#[test]
fn the_wired_invariant_is_z_plus_w_times_c_minus_s() {
    let correction = correction();
    let order = |relation: &tekmerion::tools::arith_derive::LinearEquation| {
        relation
            .terms()
            .iter()
            .map(|(monomial, _)| monomial.clone())
            .collect::<Vec<_>>()
    };
    let rendered = correction
        .invariant
        .render_monomials_with(Base::Symbol, &order(&correction.invariant));
    // The discovered correction is `G = -W*C`, so `I = F - G = Z + W*C - S`.
    assert!(
        rendered.contains("C_k*W"),
        "I names the ghost-weighted carry: {rendered}"
    );
    assert!(
        rendered.contains("Z_k"),
        "I names the destination: {rendered}"
    );
    assert!(
        rendered.contains("S_k"),
        "I names the running sum: {rendered}"
    );
}

// ---------------------------------------------------------------------------
// 3. `D_T I = 0`, with the certificate view `W*(per-pass)`
// ---------------------------------------------------------------------------

#[test]
fn the_wired_derivative_is_zero_with_the_w_certificate() {
    let correction = correction();
    assert!(
        correction.invariant_residual.is_zero(),
        "D_T I must reduce to zero on the discovered invariant"
    );
    let order = |relation: &tekmerion::tools::arith_derive::LinearEquation| {
        relation
            .terms()
            .iter()
            .map(|(monomial, _)| monomial.clone())
            .collect::<Vec<_>>()
    };
    let certificate = correction
        .certificate_residual
        .render_monomials_with(Base::Symbol, &order(&correction.certificate_residual));
    assert!(
        certificate.contains('W'),
        "the certificate is the ghost weight times the per-pass left-hand side: {certificate}"
    );
}

// ---------------------------------------------------------------------------
// 4. `W` is a function of the real outer counter, so the emitter renders it as
//    `2 EXP (64*val X9)` and never a literal.
// ---------------------------------------------------------------------------

#[test]
fn the_wired_weight_is_built_from_the_outer_counter_register() {
    let (summation, outer) = decoded_chain();
    let (system, _) = madd_frame(&outer, &summation).expect("the madd frame is built");
    let ghost: &ExponentialGhost = &system.ghost;
    assert_eq!(
        ghost.index(),
        "x9",
        "W is defined from the real X9 register"
    );
    assert_eq!(ghost.base_bits(), 64);
    assert_eq!(ghost.step(), 1, "X9 steps by one, so W' = B*W");
    assert_eq!(ghost.initial_value().ghost, "W");
}

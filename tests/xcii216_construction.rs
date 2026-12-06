//! XCII.216 (T11.42.1) — build the exit carrier's P3 from the frame discovery.
//!
//! P3 is the outer conservation premise
//! `B^i*C + (B^i*Zi + rest) = c + S`.  The frame discovery
//! ([`discover_madd_correction`]) solves the invariant `I = Z + W*C - S` with the
//! certificate `D_T I = W*(per-pass)`; this test pins that the carrier's P3 is
//! generated from that certificate's ledger (its chosen generator, coefficients
//! and weight), not from a literal list in the emitter, and that a certificate
//! without the covered shape is refused to the template path.
//!
//! The emitted text is otherwise byte-identical to the XCII.209 template,
//! because the `madd` ledger is the same object the template spelled by hand;
//! the markers below record which path built each premise, and the negative
//! controls show the path genuinely depends on the certificate.

use tekmerion::tools::arith_derive::{
    compose_body, compose_outer, discover_madd_correction, discover_madd_remainder, sum_over_bound,
    Arch, ArrayRole, BasePoly, BodyComposition, BodyDecomposition, KernelPlan, LinearEquation,
    LoopBound, OuterComposition, OuterLoopContract, RegisterRole, SearchBudget, StateRoleMap,
    Summation,
};
use tekmerion::tools::derive::Step;
use tekmerion::tools::disasm::parse_disassembly;
use tekmerion::tools::emit::{
    carrier_ledger_from_certificate, inner_padown_close, CarrierConstruction,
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

/// The real `madd` correction (`discover_madd_correction`), as the remainder
/// discovery carries it.
fn correction() -> tekmerion::tools::arith_derive::FrameDiscoveryResult {
    let (summation, outer) = decoded_chain();
    discover_madd_correction(&outer, &summation, &SearchBudget::default())
        .expect("the frame discovery runs on the real decoded madd chain")
}

fn weighted_exponent(
    discovery: &tekmerion::tools::arith_derive::MaddRemainderDiscovery,
) -> Option<&str> {
    discovery.relations.weighted_exponent()
}

// ---------------------------------------------------------------------------
// 1. The ledger is the discovered invariant, not a literal
// ---------------------------------------------------------------------------

#[test]
fn the_carrier_ledger_is_the_discovered_invariant() {
    let (summation, outer) = decoded_chain();
    let discovery = discover_madd_remainder(&outer, &summation, &SearchBudget::default())
        .expect("the remainder discovery runs");
    let correction = discovery
        .correction
        .as_ref()
        .expect("the frame correction is carried by the discovery");

    let ledger =
        carrier_ledger_from_certificate(correction, weighted_exponent(&discovery), &kernel())
            .expect("the madd certificate has the covered unit-coefficient shape");

    // `I = Z + W*C - S`, so `G = -W*C` and P3's right-hand side carries `+S`.
    assert_eq!(ledger.correction_coefficient, "1");
    assert_eq!(ledger.z_coefficient, "1");
    assert_eq!(ledger.sum_coefficient, "1");
    // `W = B^i`, lowered to the plan's pass variable.
    assert_eq!(ledger.weight, "2 EXP (64 * i)");
}

// ---------------------------------------------------------------------------
// 2. The emitted carrier records the discovered P3 (and the template P1)
// ---------------------------------------------------------------------------

#[test]
fn the_emitted_carrier_records_the_discovered_p3() {
    let tactic = render();

    assert!(
        tactic.contains("(* carrier construction: discovered via D_T I = W*(pass) *)"),
        "the P3 construction marker is not emitted:\n{tactic}"
    );
    assert!(
        tactic.contains(
            "(* carrier construction: P1=template (pointwise premise; not covered by the \
             conservation certificate) *)"
        ),
        "the P1 construction marker is not emitted:\n{tactic}"
    );

    // The P3 chain uses the discovered correction term `W*C` and the
    // decomposition `Z = W*Zi + rest` from the recognised ledger.
    assert!(
        tactic.contains(
            "SUBGOAL_THEN `2 EXP (64 * i) * (2 EXP 64 * h0 + l0) + (2 EXP (64 * i) * val \
             (read (memory :> bytes64 (word_add (word z) (word (8 * i)))) s1) + Rghost) = c +"
        ),
        "P3 is not the certificate's `W*C + (W*Zi + rest) = c + S`:\n{tactic}"
    );

    // The enum names the provenance the marker records.
    assert!(CarrierConstruction::Discovered
        .marker(None)
        .contains("discovered via D_T I = W*(pass)"));
    assert!(CarrierConstruction::Template
        .marker(Some("a reason"))
        .contains("template (a reason)"));
}

// ---------------------------------------------------------------------------
// 3. Negative controls: the path genuinely depends on the certificate
// ---------------------------------------------------------------------------

#[test]
fn a_wrong_signed_generator_is_refused_to_the_template() {
    let correction = correction();
    let mut mutated = correction.clone();
    // Flip the chosen generator's coefficient: `G = +W*C` is not the discovered
    // `-W*C`, so the ledger's correction coefficient is `-1` and the chain the
    // emitter realises cannot be P3.
    mutated.chosen[0].1 = BasePoly::constant(1);
    assert!(
        carrier_ledger_from_certificate(&mutated, Some("x9"), &kernel()).is_err(),
        "a generator with the wrong sign must not be labelled discovered"
    );
}

#[test]
fn a_zero_certificate_is_refused_to_the_template() {
    let correction = correction();
    let mut mutated = correction.clone();
    mutated.certificate_residual = LinearEquation::zero();
    let error = carrier_ledger_from_certificate(&mutated, Some("x9"), &kernel())
        .expect_err("a zero certificate cannot select P3");
    assert!(
        error.contains("zero"),
        "the refusal names the zero certificate: {error}"
    );
}

#[test]
fn a_certificate_without_a_symbolic_weight_is_refused_to_the_template() {
    let correction = correction();
    let error = carrier_ledger_from_certificate(&correction, None, &kernel())
        .expect_err("without relation (5)'s weight the ledger is incomplete");
    assert!(
        error.contains("symbolic weight"),
        "the refusal names the missing weight: {error}"
    );
}

//! XCII.226 (T11.43.1) — the strict-P3 experiment.
//!
//! The default carrier wraps P3 in `TRY (...)`: the residual alone cannot tell
//! "P3 closed" from "P3 was swallowed", because `TRY` accepts a chain that
//! leaves goals.  The strict experiment selects `{p3} THEN NO_TAC` with the
//! enclosing `TRY` guards removed, so the tactic raises exactly when P3 does not
//! close.  This pins the flag's presence, its default (off), and the emitted
//! difference between the two modes.
//!
//! The rendered text is the real ARM `bignum_madd` carrier, decoded as in
//! `xcii216_construction.rs`.  No proof is copied from the reference answer.

use tekmerion::tools::arith_derive::{
    compose_body, compose_outer, sum_over_bound, Arch, ArrayRole, BodyComposition,
    BodyDecomposition, KernelPlan, LoopBound, OuterComposition, OuterLoopContract, RegisterRole,
    StateRoleMap, Summation,
};
use tekmerion::tools::derive::Step;
use tekmerion::tools::disasm::parse_disassembly;
use tekmerion::tools::emit::{
    carrier_p3_obligation, inner_padown_close, strict_p3_flag, STRICT_P3_ENV,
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

/// Render the real carrier (reads the strict flag from the environment).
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

const P3_DISCOVERED_TRANSITION: &str =
    "ASM_REWRITE_TAC[ADD_ASSOC]; TRY (RULE_ASSUM_TAC(REWRITE_RULE[ADD1; SUB_0])";
const P3_STRICT_TRANSITION: &str =
    "ASM_REWRITE_TAC[ADD_ASSOC]; RULE_ASSUM_TAC(REWRITE_RULE[ADD1; SUB_0])";

// ---------------------------------------------------------------------------
// 1. The flag is present and defaults off
// ---------------------------------------------------------------------------

#[test]
fn the_strict_flag_is_present_and_defaults_off() {
    // The variable name is the one the emitter reads.
    assert_eq!(STRICT_P3_ENV, "TEKMERION_STRICT_P3");
    // Only the explicit `1` enables it.
    assert!(strict_p3_flag(Some("1")));
    // Unset, empty, and every other value default off.
    assert!(!strict_p3_flag(None));
    assert!(!strict_p3_flag(Some("")));
    assert!(!strict_p3_flag(Some("0")));
    assert!(!strict_p3_flag(Some("true")));
    assert!(!strict_p3_flag(Some("1 ")));
}

// ---------------------------------------------------------------------------
// 2. The obligation wrapper is TRY by default and `THEN NO_TAC` when strict
// ---------------------------------------------------------------------------

#[test]
fn the_p3_obligation_defaults_to_a_try_and_is_no_tac_when_strict() {
    assert_eq!(carrier_p3_obligation("CHAIN", false), "TRY (CHAIN)");
    assert_eq!(carrier_p3_obligation("CHAIN", true), "CHAIN THEN NO_TAC");
}

// ---------------------------------------------------------------------------
// 3. The emitter wires the flag: strict removes the three `TRY` guards on the
//    P3 path and appends `NO_TAC`
// ---------------------------------------------------------------------------

#[test]
fn the_emitter_wires_the_strict_flag_to_the_carrier() {
    // Default: the carrier and P3 are `TRY`-guarded, and no `NO_TAC` appears.
    std::env::remove_var(STRICT_P3_ENV);
    let default = render();
    assert!(
        default.contains("(* carrier construction: discovered via D_T I = W*(pass) *)"),
        "the default carrier is not the discovered one"
    );
    assert!(
        default.contains(P3_DISCOVERED_TRANSITION),
        "the default P3 obligation is not `TRY`-guarded"
    );
    assert_eq!(
        default.matches("THEN NO_TAC").count(),
        0,
        "the default must not assert the close"
    );
    let default_tries = default.matches("TRY (").count();

    // Strict: the three `TRY` guards on the P3 path are gone and P3 ends in
    // `NO_TAC`.  Only the explicit flag changes this.
    std::env::set_var(STRICT_P3_ENV, "1");
    let strict = render();
    std::env::remove_var(STRICT_P3_ENV);

    assert!(
        strict.contains("(* carrier construction: discovered via D_T I = W*(pass) *)"),
        "strict mode must keep the discovered construction marker"
    );
    assert!(
        strict.contains(P3_STRICT_TRANSITION),
        "strict mode must emit P3 without the enclosing `TRY`"
    );
    assert!(
        !strict.contains(P3_DISCOVERED_TRANSITION),
        "strict mode must not leave the `TRY`-guarded P3"
    );
    assert!(
        strict.contains("ASM_REWRITE_TAC[] THEN NO_TAC"),
        "strict mode must assert the P3 close with `THEN NO_TAC`"
    );
    assert_eq!(
        strict.matches("THEN NO_TAC").count(),
        1,
        "exactly one obligation is asserted strictly"
    );
    // Carrier guard, P3 guard and exit-arithmetic guard are the only removals.
    assert_eq!(
        default_tries - strict.matches("TRY (").count(),
        3,
        "strict mode must remove exactly the three P3-path `TRY` guards"
    );
}

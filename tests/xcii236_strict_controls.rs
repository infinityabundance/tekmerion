//! XCII.236 (T11.44.1/T11.44.2) — strict-mode positive controls and the
//! strict-refusal contract.
//!
//! XCII.226/XCII.229 observed `Residual` in strict mode and inferred "closed"
//! from "no exception seen".  This suite pins the two missing pieces:
//!
//! * a **deliberate break** (`TEKMERION_BREAK_P3` / `TEKMERION_BREAK_ACC`) so the
//!   strict capture can be shown to report `TacticFailed` when the chain cannot
//!   close — the positive control that earns the "observed" claim; and
//! * the four-case strict/certificate decision: strict plus a missing
//!   certificate is a typed refusal, never a silent fallback to the guarded
//!   template.
//!
//! The rendered text is the real decoded ARM `bignum_madd` chain, composed
//! exactly as the emitter composes it (no proof copied from the reference).

use std::path::Path;
use std::sync::Mutex;

use tekmerion::tools::arith_derive::{
    compose_body, compose_outer, sum_over_bound, Arch, ArrayRole, BodyComposition,
    BodyDecomposition, KernelPlan, LoopBound, OuterComposition, OuterLoopContract, RegisterRole,
    StateRoleMap, Summation,
};
use tekmerion::tools::config::{ALL_ENV_VARS, ENV_VARS};
use tekmerion::tools::derive::Step;
use tekmerion::tools::disasm::parse_disassembly;
use tekmerion::tools::emit::{
    break_mode, inner_padown_close_checked, strict_construction_decision, BreakMode,
    ConstructionMode, EmitError, BREAK_ACC_ENV, BREAK_P3_ENV, STRICT_ACC_ENV, STRICT_P3_ENV,
};

/// Environment variables are process-global; serialise the tests that mutate
/// them so a parallel test cannot observe another test's break flag.
static ENV_LOCK: Mutex<()> = Mutex::new(());

fn clear_flags() {
    for name in [STRICT_P3_ENV, STRICT_ACC_ENV, BREAK_P3_ENV, BREAK_ACC_ENV] {
        std::env::remove_var(name);
    }
}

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

fn render_checked() -> std::result::Result<String, EmitError> {
    let steps = madd_slice();
    let (summation, outer) = decoded_chain();
    let inner = "ENSURES_WHILE_PADOWN_TAC `N:num` `0` `pc + 0x50` `pc + 0x70` \
                `\\p1:num s. T`";
    inner_padown_close_checked(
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

fn render() -> String {
    render_checked().expect("the certificate is available, so the render succeeds")
}

// ---------------------------------------------------------------------------
// 1. The break flags are declared in the config and default off
// ---------------------------------------------------------------------------

#[test]
fn the_break_flags_are_declared_and_default_off() {
    assert_eq!(BREAK_P3_ENV, "TEKMERION_BREAK_P3");
    assert_eq!(BREAK_ACC_ENV, "TEKMERION_BREAK_ACC");

    // The env-contract guard requires every read variable to be declared.
    for name in [BREAK_P3_ENV, BREAK_ACC_ENV] {
        assert!(ENV_VARS.contains(&name), "{name} is not in ENV_VARS");
        assert!(
            ALL_ENV_VARS.contains(&name),
            "{name} is not in ALL_ENV_VARS"
        );
    }

    // Only the two explicit control values are recognised.
    assert_eq!(break_mode(None), BreakMode::Off);
    assert_eq!(break_mode(Some("")), BreakMode::Off);
    assert_eq!(break_mode(Some("0")), BreakMode::Off);
    assert_eq!(break_mode(Some("true")), BreakMode::Off);
    assert_eq!(break_mode(Some("negate")), BreakMode::Negate);
    assert_eq!(break_mode(Some("noop")), BreakMode::Noop);
    assert_eq!(break_mode(Some("absent")), BreakMode::Absent);
}

// ---------------------------------------------------------------------------
// 2. Strict + missing certificate is a typed refusal (screens 3 and 4 of the
//    four-case table, for both obligations)
// ---------------------------------------------------------------------------

#[test]
fn strict_plus_missing_certificate_is_a_typed_refusal() {
    let _guard = ENV_LOCK.lock().unwrap();
    for obligation in ["P3", "accumulator"] {
        match strict_construction_decision(obligation, true, false) {
            Err(EmitError::StrictUnavailable {
                obligation: got,
                reason,
            }) => {
                assert_eq!(got, obligation);
                assert!(
                    reason.contains("refusing"),
                    "the refusal must say it refuses: {reason}"
                );
            }
            other => panic!("strict + missing certificate must refuse, got {other:?}"),
        }
    }

    // The emitter carries the refusal, not a fallback: with the ledger forced
    // absent, a strict P3 render returns the typed error.
    clear_flags();
    std::env::set_var(STRICT_P3_ENV, "1");
    std::env::set_var(BREAK_P3_ENV, "absent");
    let p3 = render_checked();
    clear_flags();
    match p3 {
        Err(EmitError::StrictUnavailable {
            obligation: "P3", ..
        }) => {}
        other => panic!("strict P3 with an absent ledger must refuse, got {other:?}"),
    }

    // The same for the accumulator: strict + absent is a refusal, and it no
    // longer falls through to `strict_acc && certified == false` → guarded.
    clear_flags();
    std::env::set_var(STRICT_ACC_ENV, "1");
    std::env::set_var(BREAK_ACC_ENV, "absent");
    let acc = render_checked();
    clear_flags();
    match acc {
        Err(EmitError::StrictUnavailable {
            obligation: "accumulator",
            ..
        }) => {}
        other => panic!("strict accumulator with an absent certificate must refuse, got {other:?}"),
    }
}

// ---------------------------------------------------------------------------
// 3. Non-strict + missing certificate keeps the explicit template fallback
// ---------------------------------------------------------------------------

#[test]
fn non_strict_plus_missing_certificate_falls_back() {
    assert_eq!(
        strict_construction_decision("P3", false, false).ok(),
        Some(ConstructionMode::TemplateFallback)
    );
    assert_eq!(
        strict_construction_decision("accumulator", false, false).ok(),
        Some(ConstructionMode::TemplateFallback)
    );
    assert_eq!(
        strict_construction_decision("P3", false, true).ok(),
        Some(ConstructionMode::Certificate)
    );
    assert_eq!(
        strict_construction_decision("P3", true, true).ok(),
        Some(ConstructionMode::StrictCertificate)
    );

    let _guard = ENV_LOCK.lock().unwrap();
    clear_flags();
    std::env::set_var(BREAK_P3_ENV, "absent");
    std::env::set_var(BREAK_ACC_ENV, "absent");
    let text = render_checked().expect("non-strict keeps the template fallback");
    clear_flags();

    assert!(
        text.contains("(* carrier construction: template ("),
        "non-strict P3 must fall back to the marked template"
    );
    assert!(
        !text.contains("(* carrier construction: discovered via D_T I = W*(pass) *)"),
        "the absent ledger must not be presented as discovered"
    );
    assert!(
        text.contains("(* accumulator: template (no certificate) *)"),
        "non-strict accumulator must fall back to the marked template"
    );
    assert!(
        text.contains("TRY(REWRITE_TAC[NSUM_APPEND_ONE; ACC_BOUND_3WORD]"),
        "the non-strict fallback stays guarded"
    );
}

// ---------------------------------------------------------------------------
// 4. The break variant changes the emitted tactic
// ---------------------------------------------------------------------------

#[test]
fn the_break_variant_changes_the_emitted_tactic() {
    let _guard = ENV_LOCK.lock().unwrap();
    clear_flags();
    let default = render();

    // P3 `negate`: the certificate's destination coefficient is negated, so
    // the emitted `EQ_TRANS` chain reads `- (W * Zi)` instead of `W * Zi`.
    std::env::set_var(BREAK_P3_ENV, "negate");
    let p3_broken = render();
    std::env::remove_var(BREAK_P3_ENV);

    let chain_default = "s1 = 2 EXP (64 * i) * val (read (memory :> bytes64 (word_add (word z)";
    let chain_broken = "s1 = - (2 EXP (64 * i) * val (read (memory :> bytes64 (word_add (word z)";
    assert!(
        default.contains(chain_default),
        "the default P3 chain must carry the unit destination coefficient"
    );
    assert!(
        p3_broken.contains(chain_broken),
        "the break must negate the emitted destination coefficient"
    );
    assert_ne!(default, p3_broken, "the P3 break must change the tactic");

    // ACC `negate`: the certified strict step's terminal discharge is replaced
    // by `ALL_TAC`, so the strict `THEN NO_TAC` has an open goal to raise on.
    std::env::set_var(STRICT_ACC_ENV, "1");
    let acc_strict = render();
    std::env::set_var(BREAK_ACC_ENV, "negate");
    let acc_broken = render();
    clear_flags();

    assert!(
        acc_strict.contains("REPEAT CONJ_TAC THEN ASM_REWRITE_TAC[]"),
        "the strict accumulator must keep its terminal discharge"
    );
    assert!(
        acc_broken.contains("REPEAT CONJ_TAC THEN ALL_TAC"),
        "the break must leave the accumulator's final conjuncts open"
    );
    assert!(acc_broken.contains("THEN NO_TAC"));
    assert_ne!(
        acc_strict, acc_broken,
        "the ACC break must change the tactic"
    );
}

// ---------------------------------------------------------------------------
// 4b. The `noop` break removes the closing step (the NO_TAC-exercising control)
// ---------------------------------------------------------------------------

/// Unlike `negate` (which corrupts a coefficient and can fail at parse time),
/// `noop` replaces the construction's *final closing step* with `ALL_TAC`, so
/// the strict `THEN NO_TAC` has a leftover goal to raise on.  This is the mode
/// the positive-control receipt uses.
#[test]
fn the_noop_break_replaces_the_closing_step() {
    let _guard = ENV_LOCK.lock().unwrap();
    clear_flags();

    // P3 clean strict: the discovered chain closes and ends in the closing
    // rewrite followed by the strict `THEN NO_TAC`.
    std::env::set_var(STRICT_P3_ENV, "1");
    let p3_clean = render();
    std::env::set_var(BREAK_P3_ENV, "noop");
    let p3_noop = render();
    clear_flags();

    assert!(
        p3_clean.contains("ASM_REWRITE_TAC[] THEN NO_TAC"),
        "the clean strict P3 chain must end in its closing rewrite before NO_TAC"
    );
    assert!(
        !p3_noop.contains("ASM_REWRITE_TAC[] THEN NO_TAC"),
        "the P3 noop break must remove the chain's final closing rewrite"
    );
    assert!(
        p3_noop.contains("ALL_TAC THEN NO_TAC"),
        "the P3 noop break must leave ALL_TAC where the closing rewrite was"
    );
    assert!(
        p3_noop.contains("THEN NO_TAC"),
        "the strict obligation must remain for the broken chain to raise on"
    );
    assert_ne!(
        p3_clean, p3_noop,
        "the P3 noop break must change the tactic"
    );

    // ACC clean strict: the certified step ends in the terminal discharge
    // followed by the strict `THEN NO_TAC`.
    std::env::set_var(STRICT_ACC_ENV, "1");
    let acc_clean = render();
    std::env::set_var(BREAK_ACC_ENV, "noop");
    let acc_noop = render();
    clear_flags();

    assert!(
        acc_clean.contains("REPEAT CONJ_TAC THEN ASM_REWRITE_TAC[]"),
        "the clean strict accumulator must keep its terminal discharge"
    );
    assert!(
        !acc_noop.contains("REPEAT CONJ_TAC THEN ASM_REWRITE_TAC[]"),
        "the ACC noop break must remove the terminal discharge"
    );
    assert!(
        acc_noop.contains("REPEAT CONJ_TAC THEN ALL_TAC"),
        "the ACC noop break must replace the discharge with ALL_TAC"
    );
    assert!(
        acc_noop.contains("THEN NO_TAC"),
        "the strict obligation must remain for the broken accumulator to raise on"
    );
    assert_ne!(
        acc_clean, acc_noop,
        "the ACC noop break must change the tactic"
    );
    assert_ne!(
        acc_clean, acc_noop,
        "the ACC noop break must change the tactic"
    );
}

// ---------------------------------------------------------------------------
// 5. The positive-control expectation is pinned from the receipt
// ---------------------------------------------------------------------------

/// The receipt is the evidence: it pins the observed outcome of both positive
/// controls, including the case where the control **falsifies** the strict
/// claim, so neither result can be read as a silent pass.
#[test]
fn the_positive_control_expectation_is_recorded() {
    let path =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("research/receipts/xcii236-strict-controls.md");
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));

    // Positive control 1 (P3): the broken strict chain is surfaced by the
    // harness as TacticFailed (rc=21), with the exception preserved.
    assert!(
        text.contains("CAPTURE_OUTCOME={\"outcome\":\"TacticFailed\""),
        "the receipt must record the observed P3 TacticFailed control"
    );
    assert!(
        text.contains("Failure(\"term after binary operator expected\")"),
        "the receipt must preserve the P3 tactic exception"
    );
    assert!(
        text.contains("rc=21"),
        "the receipt must record the P3 TacticFailed exit code 21"
    );

    // Positive control 2 (ACC): the broken strict accumulator is swallowed by
    // the enclosing `TRY(body_step)` and reported as Residual at 3 subgoals.
    // Pinning this is what makes the falsification traceable.
    assert!(
        text.contains("CAPTURE_OUTCOME={\"outcome\":\"Residual\""),
        "the receipt must record the observed ACC Residual control"
    );
    assert!(
        text.contains("\"subgoals\":3"),
        "the receipt must record the ACC residual count"
    );
    assert!(
        text.contains("falsifies the strict-ACC claim"),
        "the receipt must state the falsification plainly"
    );

    // Follow-up (XCII.236 resumed): the `noop` controls exercise the `NO_TAC`
    // branch instead of a parse-time type error, and the clean strict captures
    // remain `Residual` at 2.  Pin all four follow-up outcomes.
    assert!(
        text.contains("TEKMERION_BREAK_P3=noop"),
        "the receipt must record the P3 noop control command"
    );
    assert!(
        text.contains("TEKMERION_BREAK_ACC=noop"),
        "the receipt must record the ACC noop control command"
    );
    assert!(
        text.contains("Failure(\"NO_TAC\")"),
        "the receipt must record the observed NO_TAC exceptions"
    );
    assert!(
        text.matches("EMITTED_SUBGOALS=2").count() >= 2,
        "the receipt must record both clean strict residual counts of 2"
    );
    assert!(
        text.matches("\"subgoals\":2").count() >= 2,
        "the receipt must record both clean strict outcomes as Residual at 2"
    );
    assert!(
        text.contains("controls produce `TacticFailed`"),
        "the receipt must pin the follow-up result"
    );
}

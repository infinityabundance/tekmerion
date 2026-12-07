//! XCII.245 (T11.46.1) — the goal-1 zero-trip conservation.
//!
//! XCII.243 closed goal 0, leaving the ARM `bignum_madd` capture `Residual` at
//! **one** subgoal: the zero-trip conservation at the inner store.
//!
//! ```text
//! 2 EXP (64 * (i + 1)) * (2 EXP 64 * val (word (bitval …)) + val (word_or (word 0) sum_s3))
//!   + read (memory :> bytes (word z, 8 * p)) s15
//! = c + nsum {x9 | x9 < i + 1} (…)
//! ```
//!
//! The close ghots the complement sum `Rghost` at the pre-store state (`s11`),
//! carries the destination limb across the store with
//! `BIGNUM_FROM_MEMORY_POINTWISE_FRAME`, splits the outer sum with
//! `NSUM_APPEND_I`, folds the accumulated carry with `ZT_FOLD`, and finishes
//! with `CONSERV_ZERO`.  Every identifier in the emitted text comes from the
//! decoded `KernelPlan`, the decoded simulation states and the register roles;
//! the template carries `@…@` placeholders and no routine name.
//!
//! `TEKMERION_STRICT_ZT=1` emits the whole zero-trip arm unguarded and ends the
//! close with `THEN NO_TAC`, so a close that leaves a goal raises.  The
//! `TEKMERION_BREAK_ZT=noop` control replaces the close's final rewrite with
//! `ALL_TAC`; the observed capture is `TacticFailed` with `Failure("NO_TAC")`.
//! The clean strict capture is `EMITTED_SUBGOALS=0` and the official evaluator
//! returns judge `OK` / `PROFILE … OK`.

use std::sync::Mutex;

use tekmerion::tools::arith_derive::{
    compose_body, compose_outer, sum_over_bound, Arch, ArrayRole, BodyComposition,
    BodyDecomposition, KernelPlan, LoopBound, OuterLoopContract, RegisterRole, StateRoleMap,
    Summation,
};
use tekmerion::tools::derive::Step;
use tekmerion::tools::disasm::parse_disassembly;
use tekmerion::tools::emit::{
    inner_padown_close_checked, strict_zt_flag, BreakMode, BREAK_ZT_ENV, STRICT_ZT_ENV,
};

/// Serialise the renders because the flags are read from the process
/// environment.
static ENV_LOCK: Mutex<()> = Mutex::new(());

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

fn body() -> BodyDecomposition {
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

fn render() -> String {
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
    .expect("the non-strict construction must succeed")
}

/// The flag predicates are total and default off.
#[test]
fn the_strict_and_break_flags_default_off() {
    assert!(!strict_zt_flag(None));
    assert!(!strict_zt_flag(Some("0")));
    assert!(strict_zt_flag(Some("1")));
    assert_eq!(tekmerion::tools::emit::break_mode(None), BreakMode::Off);
    assert_eq!(
        tekmerion::tools::emit::break_mode(Some("noop")),
        BreakMode::Noop
    );
    assert_eq!(STRICT_ZT_ENV, "TEKMERION_STRICT_ZT");
    assert_eq!(BREAK_ZT_ENV, "TEKMERION_BREAK_ZT");
}

/// The committed close is the ghosted frame + `ZT_FOLD` + `CONSERV_ZERO`
/// assembly, guarded, and names only decoded identities.
#[test]
fn the_zero_trip_close_is_ghosted_and_guarded() {
    let _g = ENV_LOCK.lock().unwrap();
    std::env::remove_var(STRICT_ZT_ENV);
    std::env::remove_var(BREAK_ZT_ENV);
    let tactic = render();

    // The ghosted complement sum at the pre-store state.
    assert!(
        tactic.contains("ABBREV_TAC `Rghost = nsum ({j:num | j < p} DELETE i)"),
        "the zero-trip close does not ghost the complement sum"
    );
    // The pointwise store frame carries the destination across the store.
    assert!(
        tactic.contains("MATCH_MP_TAC BIGNUM_FROM_MEMORY_POINTWISE_FRAME"),
        "the zero-trip close does not use the pointwise store frame"
    );
    // The accumulator fold and the final conservation.
    assert!(
        tactic.contains("ZT_FOLD"),
        "the zero-trip close does not fold the accumulator"
    );
    assert!(
        tactic.contains("CONSERV_ZERO"),
        "the zero-trip close does not finish with CONSERV_ZERO"
    );
    assert!(
        tactic.contains("REWRITE_TAC[ADD_AC]"),
        "the A = C + Zi associativity step is not discharged"
    );
    // The close is guarded on the committed path (the entry-bound close
    // elsewhere in the arm legitimately ends in `THEN NO_TAC`; only the
    // zero-trip tail is under test here).
    assert!(
        tactic.contains("THEN ASM_REWRITE_TAC[] THEN TRY ("),
        "the committed zero-trip close is not guarded"
    );
    // Decoded states/roles, not literals: the fixture's decoded values appear,
    // and no template placeholder survives.
    for expected in ["s11", "s15", "word z", "word x", "word y", "X6", "X7"] {
        assert!(
            tactic.contains(expected),
            "the zero-trip close does not name the decoded {expected}"
        );
    }
    for placeholder in [
        "@ZP@", "@XP@", "@YP@", "@P@", "@M@", "@N@", "@I@", "@C@", "@LOW@", "@MID@", "@PRE@",
        "@POST@", "@ENTRY@", "@GHOST@",
    ] {
        assert!(
            !tactic.contains(placeholder),
            "the zero-trip close leaked the template placeholder {placeholder}"
        );
    }
}

/// The strict mode drops the guard and ends the close with `THEN NO_TAC`.
#[test]
fn strict_zero_trip_is_unguarded() {
    let _g = ENV_LOCK.lock().unwrap();
    std::env::set_var(STRICT_ZT_ENV, "1");
    std::env::remove_var(BREAK_ZT_ENV);
    let tactic = render();
    std::env::remove_var(STRICT_ZT_ENV);
    // The template is multiline; flatten newlines for the adjacency checks.
    let flat = tactic.replace('\n', "");

    assert!(
        flat.contains("THEN NO_TAC"),
        "the strict zero-trip close does not end with THEN NO_TAC"
    );
    assert!(
        !tactic.contains("TRY ((* premise identity: region=inner-zero"),
        "the strict zero-trip arm is still guarded"
    );
    assert!(
        flat.contains("] THEN ASM_REWRITE_TAC[]) THEN NO_TAC"),
        "the strict close's final rewrite is not followed by NO_TAC"
    );
}

/// The `noop` control replaces the close's final rewrite with `ALL_TAC`, so the
/// strict `THEN NO_TAC` raises `Failure("NO_TAC")`.
#[test]
fn the_noop_control_breaks_the_final_step() {
    let _g = ENV_LOCK.lock().unwrap();
    std::env::set_var(STRICT_ZT_ENV, "1");
    std::env::set_var(BREAK_ZT_ENV, "noop");
    let tactic = render();
    std::env::remove_var(STRICT_ZT_ENV);
    std::env::remove_var(BREAK_ZT_ENV);
    let flat = tactic.replace('\n', "");

    assert_eq!(break_mode_of("noop"), BreakMode::Noop);
    assert!(
        flat.contains("] THEN ALL_TAC) THEN NO_TAC"),
        "the noop control does not leave the last CONSERV_ZERO premise open"
    );
    assert!(
        !flat.contains("] THEN ASM_REWRITE_TAC[]) THEN NO_TAC"),
        "the noop control still closes the final step"
    );
}

fn break_mode_of(value: &str) -> BreakMode {
    tekmerion::tools::emit::break_mode(Some(value))
}

/// The recorded capture and evaluator are the ones this change produced:
/// the broken control raises, the clean run closes (0 subgoals), and the
/// official judge is exactly `OK`.
#[test]
fn the_recorded_capture_closes_and_the_evaluator_admits_it() {
    let receipt = std::fs::read_to_string("research/receipts/xcii245-zero-trip.md")
        .expect("the receipt exists");
    // Broken control.
    assert!(receipt.contains("\"outcome\":\"TacticFailed\""));
    assert!(receipt.contains("Failure(\\\"NO_TAC\\\")"));
    assert!(receipt.contains("EMITTED_SUBGOALS=unknown"));
    // Clean strict run: 0 subgoals, the console closed.
    assert!(receipt.contains("EMITTED_SUBGOALS=0"));
    assert!(receipt.contains("\"subgoals\":0"));
    assert!(receipt.contains("===CLOSED==="));
    assert!(receipt.contains("GOALS 0"));
    // Evaluator.
    assert!(receipt.contains("arm.bignum_madd.BIGNUM_MADD_CORRECT.judge.txt"));
    assert!(receipt.contains("PROFILE arm.bignum_madd.BIGNUM_MADD_CORRECT 4.763 OK"));
    // The capture identities.
    assert!(receipt.contains("9b72b5a0d89dcb6ae3fdaf7f3811eaa166ff7da48d6a63a915600c4d56c5f2d0"));
    assert!(receipt.contains("03c39ed7c637dca0bce6acfc616e88c79f1b36280e06efa5a761057b98bfeb3d"));
}

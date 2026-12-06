//! XCII.185 / T11.40.7 — the five inner `madd` premises are observable.
//!
//! Before this change `inner_padown_close` guarded every attempt with `TRY` and
//! ended the obstructed fallback with `FAIL_TAC`, so an unproved inner
//! obligation was a raised tactic exception rather than a residual.  It also had
//! no construction-time identity for the premises it emits.  These tests pin the
//! fix on the emitted tactic itself:
//!
//!  * every premise label is present, so a receipt can name the obligation from
//!    the artifact rather than from a post-hoc text classifier;
//!  * no `FAIL_TAC` remains in the madd inner path;
//!  * `capture_outcome list-goals` prints each residual goal on its own line so
//!    the five premises can be enumerated individually.
//!
//! The tactic is built from the **real decoded** ARM `bignum_madd` chain (the
//! same fixture the arithmetic tests use), so this runs in a bench-free checkout
//! and does not depend on `.bench/`.

use std::fs;
use std::path::PathBuf;
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

use tekmerion::tools::arith_derive::{
    compose_body, compose_outer, sum_over_bound, Arch, ArrayRole, BodyComposition,
    BodyDecomposition, KernelPlan, LoopBound, OuterLoopContract, RegisterRole, StateRoleMap,
};
use tekmerion::tools::derive::Step;
use tekmerion::tools::disasm::parse_disassembly;
use tekmerion::tools::emit::inner_padown_close;

/// The construction-time identities rendered at each premise's site.  These are
/// the exact strings in `inner_padown_close`; a change to either side fails this
/// test.
const PREMISE_LABELS: [&str; 7] = [
    "region=inner-initial rule=Initialisation component=accumulator transition=prologue",
    "region=inner-body rule=Preservation component=accumulator transition=body",
    "region=inner-back rule=Preservation component=counter transition=back-edge",
    "region=inner-exit rule=Exit component=store-frame transition=store",
    "region=inner-exit rule=Exit component=simulation transition=store",
    "region=inner-exit rule=Exit component=carriers transition=store",
    "region=inner-zero rule=ZeroTrip component=conservation transition=skip",
];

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

/// The decoded body ranges the emitter reads: prologue `pc+0x10 -> pc+0x50`,
/// inner `pc+0x50 -> pc+0x70`, epilogue `pc+0x70 -> pc+0x84`.
fn body() -> BodyDecomposition {
    BodyDecomposition {
        prologue: (5, 20),
        inner: (21, 29),
        epilogue: (30, 34),
        accumulate: vec![20, 22, 23, 24],
    }
}

/// The role map production builds: three arrays, the outer counter, and exactly
/// three `Word` carry registers so the exit arithmetic branch is exercised.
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

#[test]
fn every_inner_premise_label_is_in_the_emitted_tactic() {
    let steps = madd_slice();
    let (summation, outer) = decoded_chain();
    let inner = "ENSURES_WHILE_PADOWN_TAC `N:num` `0` `pc + 0x50` `pc + 0x70` \
                `\\p1:num s. T`";
    let tactic = inner_padown_close(
        "BIGNUM_MADD_EXEC",
        &kernel(),
        &body(),
        inner,
        &steps,
        &roles(),
        &outer,
        &summation,
    );

    // The artifact records the premise set explicitly.
    assert!(
        tactic.contains("XCII.185 premises:"),
        "the emitted tactic must carry the XCII.185 premise list:\n{tactic}"
    );
    for label in PREMISE_LABELS {
        assert!(
            tactic.contains(label),
            "the emitted tactic is missing premise identity {label:?}:\n{tactic}"
        );
    }
}

#[test]
fn no_fail_tac_remains_in_the_madd_inner_path() {
    let steps = madd_slice();
    let (summation, outer) = decoded_chain();
    let inner = "ENSURES_WHILE_PADOWN_TAC `N:num` `0` `pc + 0x50` `pc + 0x70` \
                `\\p1:num s. T`";
    let tactic = inner_padown_close(
        "BIGNUM_MADD_EXEC",
        &kernel(),
        &body(),
        inner,
        &steps,
        &roles(),
        &outer,
        &summation,
    );
    // An unproved obligation must be an observable residual, never a raised
    // tactic exception (T11.40.7).
    assert!(
        !tactic.contains("FAIL_TAC"),
        "the madd inner path still raises FAIL_TAC:\n{tactic}"
    );
}

fn scratch(tag: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("clock")
        .as_nanos();
    let dir = std::env::temp_dir().join(format!("tekmerion-xcii185-{tag}-{nanos}"));
    fs::create_dir_all(&dir).expect("create scratch dir");
    dir
}

#[test]
fn list_goals_prints_each_residual_goal_on_its_own_line() {
    let dir = scratch("list-goals");
    let transcript = dir.join("residual.txt");
    fs::write(
        &transcript,
        "===RESIDUAL===\n2 subgoals (2 total)\n\n  0 [`first = first`]\n\n`exists A. A = A`\n\n  0 [`second = second`]\n\n`exists B. B = B`\n\n===END===\n",
    )
    .expect("write transcript");

    let output = Command::new(env!("CARGO_BIN_EXE_capture_outcome"))
        .arg("list-goals")
        .arg("--transcript")
        .arg(&transcript)
        .output()
        .expect("run capture_outcome list-goals");
    assert!(output.status.success(), "list-goals exited non-zero");
    let stdout = String::from_utf8_lossy(&output.stdout);

    assert!(
        stdout.contains("GOALS 2"),
        "expected two residual goals:\n{stdout}"
    );
    let goal_lines: Vec<&str> = stdout
        .lines()
        .filter(|line| line.starts_with("GOAL index="))
        .collect();
    assert_eq!(goal_lines.len(), 2, "one line per goal:\n{stdout}");
    assert!(goal_lines[0].starts_with("GOAL index=0"), "{stdout}");
    assert!(goal_lines[1].starts_with("GOAL index=1"), "{stdout}");
    // The hypotheses travel with their goal, so a receipt can list each premise
    // individually.
    assert!(
        stdout.contains("HYP goal=0 index=0 term=first = first"),
        "{stdout}"
    );
    assert!(
        stdout.contains("HYP goal=1 index=0 term=second = second"),
        "{stdout}"
    );
    assert!(stdout.contains("conclusion=exists A. A = A"), "{stdout}");
    assert!(stdout.contains("conclusion=exists B. B = B"), "{stdout}");

    let _ = fs::remove_dir_all(&dir);
}

//! Tests for proof-producing schedule normalisation (T11.104.7).

use tekmerion::tools::arith_derive::{
    normalise_schedule, swap_obligations, validate_reordering, ScheduleObligation,
    ScheduleValidationError,
};
use tekmerion::tools::derive::Step;

fn step(mnemonic: &str, operands: &[&str]) -> Step {
    Step::new(
        1,
        mnemonic,
        operands.iter().map(|operand| operand.to_string()).collect(),
    )
}

fn x86_independent() -> (Step, Step) {
    (step("mov", &["r8", "[rsi]"]), step("mov", &["r9", "[rdi]"]))
}

fn arm_independent() -> (Step, Step) {
    (step("ldr", &["x8", "[x1]"]), step("ldr", &["x9", "[x2]"]))
}

#[test]
fn independent_x86_value_operations_share_one_normal_form() {
    let (first, second) = x86_independent();
    let forward = normalise_schedule("x86", &[first.clone(), second.clone()])
        .expect("independent loads can be normalised");
    let backward = normalise_schedule("x86", &[second.clone(), first.clone()])
        .expect("independent loads can be normalised");

    assert_eq!(
        forward.steps, backward.steps,
        "both permutations share a normal form"
    );
    assert_eq!(
        forward.steps[0].operands,
        vec!["r8".to_string(), "[rsi]".to_string()],
        "the canonical order is determined by the instruction content"
    );
    assert!(forward.obligations.is_empty());
    assert!(backward.obligations.is_empty());
    assert!(
        !forward.reordered,
        "the forward input was already canonical"
    );
    assert!(backward.reordered, "the reversed input was reordered");
    assert_eq!(backward.discharged.len(), 1);
    assert!(!backward.discharged[0].checked.is_empty());

    validate_reordering("x86", &[first, second], &backward.steps)
        .expect("the canonical normal form is a valid reordering");
}

#[test]
fn independent_arm_loads_share_one_normal_form() {
    let (first, second) = arm_independent();
    let forward = normalise_schedule("arm", &[first.clone(), second.clone()])
        .expect("independent loads can be normalised");
    let backward =
        normalise_schedule("arm", &[second, first]).expect("independent loads can be normalised");

    assert_eq!(forward.steps, backward.steps);
    assert_eq!(
        forward.steps[0].operands,
        vec!["x8".to_string(), "[x1]".to_string()]
    );
    assert!(forward.obligations.is_empty());
    assert!(backward.obligations.is_empty());
}

#[test]
fn a_carry_chain_is_not_reordered_and_reports_the_flag_obligation() {
    let adds = step("adds", &["x6", "x6", "x8"]);
    let adcs = step("adcs", &["x7", "x7", "xzr"]);
    let result = normalise_schedule("arm", &[adds.clone(), adcs.clone()])
        .expect("a blocked pair returns its obligations rather than refusing");
    assert_eq!(result.steps, vec![adds, adcs]);
    assert!(!result.reordered);
    assert!(result.discharged.is_empty());
    assert!(
        result.obligations.iter().any(|obligation| matches!(
            obligation,
            ScheduleObligation::FlagOrCarryDependency { .. }
        )),
        "the carry dependency is named: {:?}",
        result.obligations
    );

    // The same semantics on x86: add writes flags, adc reads and writes them.
    let add = step("add", &["rax", "rbx"]);
    let adc = step("adc", &["rcx", "rdx"]);
    let result = normalise_schedule("x86", &[add.clone(), adc.clone()])
        .expect("a blocked pair returns its obligations rather than refusing");
    assert_eq!(result.steps, vec![add, adc]);
    assert!(result
        .obligations
        .iter()
        .any(|obligation| matches!(obligation, ScheduleObligation::FlagOrCarryDependency { .. })));
}

#[test]
fn a_register_raw_conflict_is_not_reordered_and_reports_the_register_obligation() {
    let mov = step("mov", &["r8", "r9"]);
    let add = step("add", &["r10", "r8"]);
    let result = normalise_schedule("x86", &[mov.clone(), add.clone()])
        .expect("a blocked pair returns its obligations rather than refusing");
    assert_eq!(result.steps, vec![mov.clone(), add.clone()]);
    assert!(!result.reordered);
    assert!(
        result.obligations.iter().any(|obligation| matches!(
            obligation,
            ScheduleObligation::RegisterReadWriteConflict {
                first_writes: true,
                ..
            }
        )),
        "the RAW dependency is named: {:?}",
        result.obligations
    );

    let swapped = [add, mov];
    assert!(matches!(
        validate_reordering("x86", &result.steps, &swapped),
        Err(ScheduleValidationError::ObligationViolated {
            obligation: ScheduleObligation::RegisterReadWriteConflict { .. }
        })
    ));
}

#[test]
fn a_memory_write_read_pair_is_not_reordered() {
    let store = step("mov", &["[rdi]", "r8"]);
    let load = step("mov", &["r9", "[rsi]"]);
    let result = normalise_schedule("x86", &[store.clone(), load.clone()])
        .expect("a blocked pair returns its obligations rather than refusing");
    assert_eq!(result.steps, vec![store, load]);
    assert!(!result.reordered);
    assert!(
        result.obligations.iter().any(|obligation| matches!(
            obligation,
            ScheduleObligation::MemoryAliasing { .. } | ScheduleObligation::UnknownMemory { .. }
        )),
        "the memory dependence is named: {:?}",
        result.obligations
    );

    let str_step = step("str", &["x8", "[x1]"]);
    let ldr_step = step("ldr", &["x9", "[x2]"]);
    let result = normalise_schedule("arm", &[str_step.clone(), ldr_step.clone()])
        .expect("a blocked pair returns its obligations rather than refusing");
    assert_eq!(result.steps, vec![str_step, ldr_step]);
    assert!(result
        .obligations
        .iter()
        .any(|obligation| matches!(obligation, ScheduleObligation::MemoryAliasing { .. })));
}

#[test]
fn a_control_flow_instruction_is_refused_with_the_named_obligation() {
    let branch = step("b", &["target"]);
    let mov = step("mov", &["x0", "x1"]);
    let refusal = normalise_schedule("arm", &[branch, mov]).expect_err("control flow refuses");
    assert!(
        refusal
            .obligations
            .iter()
            .any(|obligation| matches!(obligation, ScheduleObligation::ControlFlow { .. })),
        "control flow is named: {:?}",
        refusal.obligations
    );
}

#[test]
fn an_unsupported_mnemonic_is_refused_with_the_named_obligation() {
    let unknown = step("frobnicate", &["x0", "x1"]);
    let mov = step("mov", &["x2", "x3"]);
    let refusal = normalise_schedule("arm", &[unknown, mov]).expect_err("unsupported refuses");
    assert!(
        refusal.obligations.iter().any(|obligation| matches!(
            obligation,
            ScheduleObligation::UnsupportedSemantics { mnemonic } if mnemonic == "frobnicate"
        )),
        "the unknown mnemonic is named: {:?}",
        refusal.obligations
    );
}

#[test]
fn state_observing_and_unknown_memory_pairs_report_their_obligations() {
    let mov = step("mov", &["r8", "r9"]);
    let hlt = step("hlt", &[]);
    let result = normalise_schedule("x86", &[mov, hlt])
        .expect("an observing instruction blocks a swap without refusing the slice");
    assert!(result.obligations.iter().any(|obligation| matches!(
        obligation,
        ScheduleObligation::IntermediateStateObservability { .. }
    )));

    let push = step("push", &["r8"]);
    let load = step("mov", &["r9", "[rsi]"]);
    let result = normalise_schedule("x86", &[push, load])
        .expect("implicit stack memory blocks a swap without refusing");
    assert!(result
        .obligations
        .iter()
        .any(|obligation| matches!(obligation, ScheduleObligation::UnknownMemory { .. })));
}

#[test]
fn normalisation_is_idempotent() {
    let (first, second) = x86_independent();
    let once = normalise_schedule("x86", &[second.clone(), first.clone()])
        .expect("independent loads normalise");
    assert_eq!(once.steps, vec![first.clone(), second]);
    let twice = normalise_schedule("x86", &once.steps).expect("the normal form normalises");
    assert_eq!(twice.steps, once.steps);
    assert!(twice.obligations.is_empty());
    assert!(!twice.reordered);
    assert!(twice.discharged.is_empty());

    // A blocked sequence is also a fixed point.
    let adds = step("adds", &["x6", "x6", "x8"]);
    let adcs = step("adcs", &["x7", "x7", "xzr"]);
    let blocked = normalise_schedule("arm", &[adds, adcs]).expect("blocked pairs still return");
    let again = normalise_schedule("arm", &blocked.steps).expect("blocked normal form returns");
    assert_eq!(again.steps, blocked.steps);
    assert_eq!(again.obligations, blocked.obligations);
}

#[test]
fn validation_rejects_non_permutations_and_accepts_safe_swaps() {
    let (first, second) = x86_independent();
    validate_reordering(
        "x86",
        &[first.clone(), second.clone()],
        &[second.clone(), first.clone()],
    )
    .expect("independent steps may swap");

    assert_eq!(
        validate_reordering(
            "x86",
            &[first.clone(), second.clone()],
            std::slice::from_ref(&first)
        ),
        Err(ScheduleValidationError::MultisetMismatch)
    );
    assert_eq!(
        swap_obligations("x86", &first, &second),
        Vec::new(),
        "independent loads have no swap obligation"
    );
}

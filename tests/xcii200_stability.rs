//! XCII.200 — superseded by XCII.203.
//!
//! XCII.200 recorded a **negative** result: without the per-step state
//! equations the two register-stability facts
//! (`read X7 s2 = read X7 s1`, `read X8 s3 = read X8 s1`) were unobtainable from
//! the residual, because `ARM_VSTEPS_TAC` discards the step equation and
//! `STATE_UPDATE_NEW_RULE` only asserts facts for written components.
//!
//! XCII.203 keeps the step equations (an inline `ARM_STEP_KEEP_TAC` wrapper,
//! emitted inside the answer so no prelude file is added) and derives each
//! register-stability fact with `COMPONENT_READ_OVER_WRITE_CONV`.  The positive
//! pin lives in `tests/xcii203_keep_step.rs`.  This file only records that the
//! obsolete XCII.200 negative is no longer the emitter's behaviour.

#[test]
fn the_xcii200_negative_is_superseded() {
    let source = include_str!("../src/tools/emit.rs");
    assert!(
        source.contains("ARM_STEP_KEEP_TAC"),
        "XCII.203's keep-step wrapper is not wired into the emitter"
    );
    assert!(
        source.contains("ARM_VSTEPS_KEEP_TAC"),
        "XCII.203's keep-step stepper is not wired into the emitter"
    );
    assert!(
        source.contains("component=stability"),
        "XCII.203's stability cut is not wired into the emitter"
    );
}

#[test]
fn the_emitter_no_longer_uses_the_discarding_exit_stepper() {
    let source = include_str!("../src/tools/emit.rs");
    // The madd exit branch must not step with the discarding `ARM_VSTEPS_TAC`
    // any more; the zero-trip branch is untouched and still may.
    assert!(
        !source.contains("ARM_VSTEPS_TAC {exec} (1--1) THEN {ghost}"),
        "the five-step exit still uses the discarding stepper"
    );
    assert!(
        !source.contains("ARM_VSTEPS_TAC {exec} (2--{exit_len})"),
        "the post-store exit steps still use the discarding stepper"
    );
}

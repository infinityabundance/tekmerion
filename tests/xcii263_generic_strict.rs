//! XCII.263 — generic strict certification at the arithmetic-close boundary.
//!
//! The pilot's primary endpoint counts strict-certified invariant subproofs, but
//! the three route-local strict flags (`TEKMERION_STRICT_P3/ACC/ZT`) are read
//! only inside `inner_padown_close_checked`, so a non-madd loop emits
//! byte-identically with and without them and its strict count is zero by
//! construction. `TEKMERION_STRICT_CERT=1` adds the same strict contract at the
//! general arithmetic-close emission boundary: the returned tactic is
//! parenthesised and followed by `THEN NO_TAC`, so it raises `Failure "NO_TAC"`
//! unless the close leaves no subgoal. `TEKMERION_BREAK_CERT=noop` is the
//! negative control: it substitutes `ALL_TAC` so the strict `NO_TAC` must raise.
//!
//! This file pins three things:
//! * the wrapper's three cases and the two flag parsers;
//! * the default emission is byte-identical (the `arm.bignum_add` anchor);
//! * the wrapper is applied to a real emitted non-madd tactic only when the flag
//!   is set.
//!
//! The flags are read from the process environment, so every test that touches
//! them (or renders an answer that could) serialises on [`ENV_LOCK`].

use std::sync::Mutex;

use sha2::{Digest, Sha256};
use tekmerion::tools::emit::{
    break_mode, strict_cert_flag, strict_cert_wrap, strict_cert_wrap_with, BreakMode,
    BREAK_CERT_ENV, STRICT_CERT_ENV,
};
use tekmerion::tools::{emit, guard};

/// The anchor answer digest for `arm.bignum_add` at this tree.
// Re-recorded at T11.131.9 after the intentional T11.126.14 bounded-cache
// comment/code change in tools/bridge.ml (sha256 a24ac4c6...), and re-recorded
// again after the T11.139.29 certificate-substitution change to tools/bridge.ml
// (sha256 d361e6a4...) and tools/bridge_cmul.ml.  Re-recorded again after the
// T11.141.1 mathematically equivalent zero-skipping change to tools/bridge.ml
// (sha256 b3f01a77...): no top-level phrase or `prove` was added, so the
// emitted tactic is unchanged and only the inlined bridge library text moved.
// Re-recorded again after the T11.143.1 LP timing instrumentation added seven
// top-level phrases to tools/bridge.ml (sha256 c5724d0e...): the emitted tactic
// is unchanged and only the inlined bridge library text moved.
const ARM_ADD_ANCHOR_SHA: &str = "8e05d2a46adf543be724969074d98a49b222b36772cca11e9c21d9a1390260ff";
const ARM_ADD_ANCHOR_BYTES: usize = 414124;

/// Serialise every read or write of the process environment in this binary.
static ENV_LOCK: Mutex<()> = Mutex::new(());

fn env_lock() -> std::sync::MutexGuard<'static, ()> {
    ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner())
}

/// Clear both generic-certification flags on construction and on drop, so a
/// failing assertion cannot leak a flag into another test.
struct CertFlagsCleared;

impl CertFlagsCleared {
    fn new() -> CertFlagsCleared {
        std::env::remove_var(STRICT_CERT_ENV);
        std::env::remove_var(BREAK_CERT_ENV);
        CertFlagsCleared
    }
}

impl Drop for CertFlagsCleared {
    fn drop(&mut self) {
        std::env::remove_var(STRICT_CERT_ENV);
        std::env::remove_var(BREAK_CERT_ENV);
    }
}

fn sha256_hex(bytes: &[u8]) -> String {
    let mut h = Sha256::new();
    h.update(bytes);
    format!("{:x}", h.finalize())
}

fn repo() -> std::path::PathBuf {
    std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

/// Render `arm.bignum_add`'s emitted tactic through the public emitter API.
fn arm_add_tactic() -> String {
    let task = "arm.bignum_add.BIGNUM_ADD_CORRECT";
    let policy = guard::develop_policy();
    let info =
        emit::build_arm("add", task, &policy, &repo()).unwrap_or_else(|e| panic!("{task}: {e}"));
    info.tactic
}

/// The two variable names are the declared ones.
#[test]
fn the_flag_names_are_the_declared_ones() {
    assert_eq!(STRICT_CERT_ENV, "TEKMERION_STRICT_CERT");
    assert_eq!(BREAK_CERT_ENV, "TEKMERION_BREAK_CERT");
}

/// The strict flag is total and defaults off; `1` is the only enabling value.
#[test]
fn the_strict_cert_flag_defaults_off() {
    assert!(!strict_cert_flag(None));
    assert!(!strict_cert_flag(Some("")));
    assert!(!strict_cert_flag(Some("0")));
    assert!(!strict_cert_flag(Some("true")));
    assert!(!strict_cert_flag(Some("1 ")));
    assert!(strict_cert_flag(Some("1")));
}

/// The break flag accepts exactly the documented modes; anything else is off.
#[test]
fn the_break_cert_mode_parses_only_documented_values() {
    assert_eq!(break_mode(None), BreakMode::Off);
    assert_eq!(break_mode(Some("")), BreakMode::Off);
    assert_eq!(break_mode(Some("0")), BreakMode::Off);
    assert_eq!(break_mode(Some("noop")), BreakMode::Noop);
    assert_eq!(break_mode(Some("negate")), BreakMode::Negate);
    assert_eq!(break_mode(Some("absent")), BreakMode::Absent);
}

/// Case 1: default off returns the tactic unchanged, even with a break value.
#[test]
fn the_default_wrapper_returns_the_tactic_unchanged() {
    let tactic = "let k = 0 in (ARM_SIM_TAC e [1] THEN ASM_REWRITE_TAC[])";
    assert_eq!(strict_cert_wrap_with(tactic, false, BreakMode::Off), tactic);
    assert_eq!(
        strict_cert_wrap_with(tactic, false, BreakMode::Noop),
        tactic,
        "a break control is inert when strict certification is off"
    );
}

/// Case 2: strict parenthesises and ends in `THEN NO_TAC`, so a `let … in`
/// tactic cannot absorb the wrapper's combinator.
#[test]
fn strict_wraps_the_tactic_and_ends_in_no_tac() {
    let tactic = "let k = 0 in FOO_TAC k";
    let wrapped = strict_cert_wrap_with(tactic, true, BreakMode::Off);
    assert_eq!(wrapped, format!("({tactic}) THEN NO_TAC"));
    assert!(wrapped.starts_with('('), "the tactic is not parenthesised");
    assert!(
        wrapped.ends_with(") THEN NO_TAC"),
        "the wrapper does not close with `) THEN NO_TAC`: {wrapped}"
    );
    // Non-`noop` break modes do not alter the strict wrapper.
    assert_eq!(
        strict_cert_wrap_with(tactic, true, BreakMode::Negate),
        wrapped
    );
    assert_eq!(
        strict_cert_wrap_with(tactic, true, BreakMode::Absent),
        wrapped
    );
}

/// Case 3: the negative control replaces the inner close with `ALL_TAC` while
/// keeping the strict tail, so the open goal raises `Failure "NO_TAC"`.
#[test]
fn the_break_control_yields_all_tac() {
    let wrapped = strict_cert_wrap_with("any tactic", true, BreakMode::Noop);
    assert_eq!(wrapped, "(ALL_TAC) THEN NO_TAC");
    assert!(
        wrapped.starts_with("(ALL_TAC)"),
        "the inner close is not exactly ALL_TAC: {wrapped}"
    );
    assert!(
        wrapped.ends_with("THEN NO_TAC"),
        "the strict tail is missing, so the control cannot raise: {wrapped}"
    );
}

/// The environment-driven wrapper agrees with the pure form for all three
/// cases, and the break control only matters when strict is on.
#[test]
fn the_environment_selects_the_three_cases() {
    let _g = env_lock();
    let _cleared = CertFlagsCleared::new();

    assert_eq!(strict_cert_wrap("T"), "T");

    std::env::set_var(STRICT_CERT_ENV, "1");
    assert_eq!(strict_cert_wrap("T"), "(T) THEN NO_TAC");

    std::env::set_var(BREAK_CERT_ENV, "noop");
    assert_eq!(strict_cert_wrap("T"), "(ALL_TAC) THEN NO_TAC");

    // The break value without strict is inert.
    std::env::remove_var(STRICT_CERT_ENV);
    assert_eq!(strict_cert_wrap("T"), "T");
}

/// The generic wrapper is applied to a real non-madd emitted tactic only when
/// the flag is set, and the default is exactly the unwrapped tactic.
#[test]
fn the_emitted_arm_add_tactic_is_wrapped_only_when_flagged() {
    let _g = env_lock();
    let _cleared = CertFlagsCleared::new();

    let default = arm_add_tactic();
    assert!(
        !default.trim_end().ends_with("THEN NO_TAC"),
        "the default arm.bignum_add tactic already ends in `THEN NO_TAC`"
    );

    std::env::set_var(STRICT_CERT_ENV, "1");
    let strict = arm_add_tactic();
    assert_eq!(
        strict,
        format!("({default}) THEN NO_TAC"),
        "strict emission is not exactly the parenthesised default"
    );
}

/// The default `arm.bignum_add` answer still has its anchor digest and byte
/// length when rendered through the public answer API.
#[test]
fn the_default_arm_add_answer_keeps_its_anchor() {
    let _g = env_lock();
    let _cleared = CertFlagsCleared::new();

    let task = "arm.bignum_add.BIGNUM_ADD_CORRECT";
    let policy = guard::develop_policy();
    let info =
        emit::build_arm("add", task, &policy, &repo()).unwrap_or_else(|e| panic!("{task}: {e}"));
    let answer = emit::inlined_answer(&info.tactic, &repo()).expect("answer");

    assert_eq!(
        answer.len(),
        ARM_ADD_ANCHOR_BYTES,
        "the default arm.bignum_add answer length drifted"
    );
    assert_eq!(
        sha256_hex(answer.as_bytes()),
        ARM_ADD_ANCHOR_SHA,
        "the default arm.bignum_add answer digest drifted"
    );
}

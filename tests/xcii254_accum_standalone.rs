//! XCII.254 — the standalone, kernel-checked state-free accumulator theorem and
//! the general addition-carry lemma.
//!
//! The kernel evidence is `research/receipts/xcii254-accum-standalone.md`, whose
//! report lines come from `tools/accum_closure_check.ml` run on the stamped
//! image. The general lemma is proved stand­alone and held in that check script;
//! folding it into `tools/bridge.ml` is deferred (see the receipt) because
//! `bridge.ml` is inlined into every shipped answer, so a library change is a
//! deliberate re-record + identity-rebinding + re-freeze event. The frozen
//! emitter (`src/tools/emit.rs`) is not touched.
//!
//! These tests check the receipt and the check source only. They do not run HOL.

/// The receipt records both theorems with `hyps=0`, the standard axiom mask, and
/// the success marker.
#[test]
fn the_standalone_check_records_two_clean_theorems() {
    let receipt = std::fs::read_to_string("research/receipts/xcii254-accum-standalone.md")
        .expect("the XCII.254 receipt exists");

    // The general addition-carry lemma: no hypotheses, standard mask.
    assert!(
        receipt.contains("ADD_CARRY_BITVAL hyps=0 stamp=[1; 2; 3]"),
        "the receipt does not record ADD_CARRY_BITVAL with hyps=0 and stamp [1; 2; 3]"
    );
    // The state-free accumulator identity: no hypotheses, standard mask.
    assert!(
        receipt.contains("MADD_ACC_FOLD_STATEFREE hyps=0 stamp=[1; 2; 3]"),
        "the receipt does not record MADD_ACC_FOLD_STATEFREE with hyps=0 and stamp [1; 2; 3]"
    );
    // The check itself succeeded.
    assert!(
        receipt.contains("===ACCUM_CLOSURE_OK==="),
        "the receipt does not record ===ACCUM_CLOSURE_OK==="
    );
    // Both statements are stated, not merely named.
    assert!(
        receipt.contains("s2 + 2 EXP 64 * s3 + 2 EXP (2 * 64) * b3"),
        "the receipt does not state the state-free accumulator identity"
    );
    assert!(
        receipt.contains("(b <=> B <= x + y)"),
        "the receipt does not state the general addition-carry characterisation"
    );
}

/// The general lemma is held in the standalone check under the requested name,
/// over an arbitrary modulus `B`, and the receipt records why folding it into
/// `bridge.ml` is deferred rather than slipped into the frozen engine.
#[test]
fn the_general_lemma_is_standalone_and_the_bridge_fold_is_deferred() {
    let check = std::fs::read_to_string("tools/accum_closure_check.ml")
        .expect("tools/accum_closure_check.ml exists");
    // The statement is the general one: an arbitrary modulus B, not 2 EXP 64
    // and not a madd-specific numeral.
    assert!(
        check.contains("let ADD_CARRY_BITVAL = prove"),
        "the check does not define ADD_CARRY_BITVAL"
    );
    assert!(
        check.contains("!B (b:bool) s x y:num."),
        "ADD_CARRY_BITVAL is not stated over an arbitrary B"
    );
    assert!(
        check.contains("0 < B /\\ s < B /\\ B * bitval b + s = x + y"),
        "ADD_CARRY_BITVAL does not carry the general addition-carry hypotheses"
    );
    assert!(
        check.contains("(b <=> B <= x + y)"),
        "ADD_CARRY_BITVAL does not conclude the comparison"
    );

    // The deferral is explicit, not silent.
    let receipt = std::fs::read_to_string("research/receipts/xcii254-accum-standalone.md")
        .expect("the XCII.254 receipt exists");
    assert!(
        receipt.contains("deferred"),
        "the receipt does not record the bridge.ml fold-in as deferred"
    );
    assert!(
        receipt.contains("bridge.ml") && receipt.contains("inlined"),
        "the receipt does not give the reason (bridge.ml is inlined into answers)"
    );

    // bridge.ml was NOT edited: the frozen inlined answers and their identity
    // bindings must not move as a side effect of an unused lemma.
    let bridge = std::fs::read_to_string("tools/bridge.ml").expect("tools/bridge.ml exists");
    assert!(
        !bridge.contains("ADD_CARRY_BITVAL"),
        "bridge.ml must not gain ADD_CARRY_BITVAL outside a recorded library-change event"
    );
}

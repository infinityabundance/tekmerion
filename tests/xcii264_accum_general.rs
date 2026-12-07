//! XCII.264 — the standalone accumulator identity generalised to an arbitrary radix
//! and to an arbitrary number of limbs.
//!
//! The kernel evidence is `research/receipts/xcii264-accum-general.md`, whose report
//! lines come from `tools/accum_closure_general_check.ml` run on the stamped image.
//! Both the arbitrary-radix statement (`ACC_FOLD_RADIX`) and the arbitrary-limb
//! statement (`ACC_FOLD_N`) landed, so the receipt must record the success marker.
//!
//! These tests check the receipt and the check source only. They do not run HOL.

/// The receipt records both generalisations with `hyps=0`, the standard axiom mask, and
/// the success marker.
#[test]
fn the_general_check_records_clean_theorems() {
    let receipt = std::fs::read_to_string("research/receipts/xcii264-accum-general.md")
        .expect("the XCII.264 receipt exists");

    // Arbitrary radix, two limbs: no hypotheses, standard mask.
    assert!(
        receipt.contains("ACC_FOLD_RADIX hyps=0 stamp=[1; 2; 3]"),
        "the receipt does not record ACC_FOLD_RADIX with hyps=0 and stamp [1; 2; 3]"
    );
    // Arbitrary number of limbs: no hypotheses, standard mask. (Part 2 landed, so this
    // is asserted rather than treated as an open attempt.)
    assert!(
        receipt.contains("ACC_FOLD_N hyps=0 stamp=[1; 2; 3]"),
        "the receipt does not record ACC_FOLD_N with hyps=0 and stamp [1; 2; 3]"
    );
    // The check itself succeeded.
    assert!(
        receipt.contains("===ACCUM_CLOSURE_GENERAL_OK==="),
        "the receipt does not record ===ACCUM_CLOSURE_GENERAL_OK==="
    );
    // The statements are stated, not merely named.
    assert!(
        receipt.contains("s2 + B * s3 + B EXP 2 * b3 = B * h0 + l0 + Z"),
        "the receipt does not state the arbitrary-radix two-limb identity"
    );
    assert!(
        receipt.contains("nsum {k | k < n} (\\k. B EXP k * s k) + B EXP n * c n"),
        "the receipt does not state the arbitrary-limb fold"
    );
}

/// The general check lives in its own script and proves both statements; the existing
/// XCII.254 script and the frozen engine are untouched.
#[test]
fn the_general_check_is_standalone() {
    let check = std::fs::read_to_string("tools/accum_closure_general_check.ml")
        .expect("tools/accum_closure_general_check.ml exists");
    assert!(
        check.contains("let ACC_FOLD_RADIX = prove"),
        "the check does not define ACC_FOLD_RADIX"
    );
    assert!(
        check.contains("let ACC_FOLD_N = prove"),
        "the check does not define ACC_FOLD_N"
    );
    // Arbitrary radix: the two-limb statement is parametric in B, not pinned to 64 bits.
    assert!(
        check.contains("s2 + B * s3 + B EXP 2 * b3 = B * h0 + l0 + Z"),
        "ACC_FOLD_RADIX is not stated over an arbitrary radix B"
    );
    // Arbitrary limb count: the fold is over `n` limbs.
    assert!(
        check.contains("nsum {k | k < n}"),
        "ACC_FOLD_N is not stated over an arbitrary limb count"
    );
    // The standalone script must not pull in the frozen bridge.
    assert!(
        !check.contains("loadt \"tools/bridge.ml\""),
        "the general check must not load tools/bridge.ml"
    );

    // tools/bridge.ml was NOT edited: the frozen inlined answers and their identity
    // bindings must not move as a side effect.
    let bridge = std::fs::read_to_string("tools/bridge.ml").expect("tools/bridge.ml exists");
    assert!(
        !bridge.contains("ACC_FOLD_RADIX") && !bridge.contains("ACC_FOLD_N"),
        "bridge.ml must not gain ACC_FOLD_RADIX/ACC_FOLD_N outside a recorded library-change event"
    );
}

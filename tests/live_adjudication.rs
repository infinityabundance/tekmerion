//! XCII.105 / T11.2.2 — replay a **real** stamped capture through the strict
//! adjudicator.
//!
//! This is not a synthetic transcript: `tools/residual_capture.sh` emits the
//! answer with `emit`, loads the genuine XCII.34 prelude into the stamp3 kernel,
//! runs the candidate, and prints the structured verdict from the proved
//! theorem.  The test reads that capture and requires `CheckedVerdict` with
//! `axiom_mask = [1,2,3]`, `hyp = 0`, `frees = 0`, and the expected object
//! digest.
//!
//! It is `#[ignore]` because it needs live artefacts; run it explicitly:
//!
//! ```text
//! TEKMERION_LIVE_CAPTURE=.bench/xcii105/iszero.capture \
//! TEKMERION_LIVE_ANSWER=.bench/xcii105/iszero.answer \
//! TEKMERION_LIVE_EXIT=0 \
//! TEKMERION_LIVE_THEOREM=BIGNUM_ISZERO_CORRECT \
//! TEKMERION_LIVE_CONCLUSION=<verdict conclusion_sha256> \
//! TEKMERION_LIVE_OBJECT=ce3b7bcf... \
//! cargo test --offline --test live_adjudication -- --ignored --nocapture
//! ```

use std::fs;

use tekmerion::tools::verdict::{adjudicate, ExpectedTheorem};

fn env(name: &str) -> String {
    std::env::var(name).unwrap_or_else(|_| panic!("missing environment variable {name}"))
}

#[test]
#[ignore = "needs a live capture produced by tools/residual_capture.sh"]
fn a_live_stamped_capture_reaches_a_checked_verdict() {
    let transcript = fs::read_to_string(env("TEKMERION_LIVE_CAPTURE")).expect("read capture");
    let answer = fs::read(env("TEKMERION_LIVE_ANSWER")).expect("read answer");
    let exit: i32 = env("TEKMERION_LIVE_EXIT")
        .parse()
        .expect("TEKMERION_LIVE_EXIT must be an integer");
    let expected = ExpectedTheorem::new(
        env("TEKMERION_LIVE_THEOREM"),
        env("TEKMERION_LIVE_CONCLUSION"),
        env("TEKMERION_LIVE_OBJECT"),
    );

    let verdict = adjudicate(Some(exit), exit == 0, &transcript, &expected, &answer)
        .unwrap_or_else(|rejection| panic!("live capture was not accepted: {rejection:?}"));

    println!(
        "CheckedVerdict theorem={} conclusion_sha256={} answer_sha256={} \
         object_sha256={} hyp={} frees={} mask={:?}",
        verdict.theorem(),
        verdict.conclusion_sha256(),
        verdict.answer_sha256(),
        verdict.object_sha256(),
        verdict.hypothesis_count(),
        verdict.free_variable_count(),
        verdict.axiom_mask()
    );

    assert_eq!(verdict.axiom_mask(), &[1, 2, 3]);
    assert_eq!(verdict.hypothesis_count(), 0);
    assert_eq!(verdict.free_variable_count(), 0);
    assert_eq!(verdict.object_sha256(), expected.object_sha256);
}

//! EPI.06 tests: the sealed expected-lever contract.
//!
//! The fixture events use the grammar the tactics actually print (see
//! `tools/bridge.ml` and `tests/ix89/lever_report.sh`). The counts and reasons
//! are the ones the measured `sub_p25519` report records; the events themselves
//! are a synthetic reconstruction, not a re-run.

use std::path::PathBuf;

use tekmerion::episteme::lever::{
    check_contract, parse_events, LeverContract, LeverExpectation, LeverViolation,
};
use tekmerion::tools::json::{encode, parse};

fn sealed_contract() -> LeverContract {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("research/protocols/lever-contract-sub-p25519.json");
    let bytes = std::fs::read(&path).expect("the sealed contract exists");
    let json = parse(&bytes).expect("the sealed contract is JSON");
    LeverContract::from_json(&json).expect("the sealed contract is valid")
}

/// The events implied by `xl-borrow-certificate-shipped.md` §3: borrow fires,
/// and there is **no** modular-projection event.
fn xl_events() -> String {
    let mut log = String::new();
    log.push_str("LEVER liveness on=1 instructions=19 first_store=3\n");
    for step in 1..=10 {
        log.push_str(&format!("LEVER supersede step={step} dropped=1 delta=0\n"));
    }
    log.push_str("LEVER supersede fired=10\n");
    for step in 1..=17 {
        log.push_str(&format!("LEVER frame step={step} components=3\n"));
    }
    log.push_str("LEVER aggregate-cache result=replaced-by-residue reason=modular-projection\n");
    log.push_str("LEVER carry-certificate result=replaced-by-residue reason=modular-projection\n");
    log.push_str("LEVER hoist result=replaced-by-residue reason=modular-projection\n");
    log.push_str("LEVER selector-fold result=not-used reason=not-instrumented\n");
    log.push_str("LEVER borrow chain=5 limbs=4 result=checked\n");
    log
}

#[test]
fn the_sealed_contract_round_trips() {
    let contract = sealed_contract();
    let decoded =
        LeverContract::from_json(&parse(encode(&contract.to_json()).as_bytes()).unwrap()).unwrap();
    assert_eq!(contract, decoded);
    assert_eq!(
        contract.task,
        "arm.bignum_sub_p25519.BIGNUM_SUB_P25519_CORRECT"
    );
    let borrow = contract
        .expectations
        .iter()
        .find(|expectation| expectation.lever == "borrow")
        .unwrap();
    assert_eq!((borrow.min_fires, borrow.max_fires), (1, Some(1)));
    let projection = contract
        .expectations
        .iter()
        .find(|expectation| expectation.lever == "modular-projection")
        .unwrap();
    assert_eq!((projection.min_fires, projection.max_fires), (1, Some(1)));
}

#[test]
fn the_measured_report_is_missing_modular_projection() {
    let report = parse_events(&xl_events());
    assert_eq!(report.tally("borrow").unwrap().fires, 1);
    assert!(report.tally("modular-projection").is_none());
    // The summary supersedes the per-step events it summarises.
    assert_eq!(report.tally("supersede").unwrap().fires, 10);
    assert_eq!(report.tally("frame").unwrap().fires, 17);

    let violations = check_contract(&sealed_contract(), &xl_events())
        .expect_err("a missing required lever must fail");
    assert_eq!(
        violations,
        vec![LeverViolation::Missing {
            lever: "modular-projection".into()
        }]
    );
}

#[test]
fn a_complete_log_passes() {
    let mut log = xl_events();
    log.push_str("LEVER modular-projection limbs=5 k=255 mask_bits=63 result=checked\n");
    let report = check_contract(&sealed_contract(), &log).expect("the complete log passes");
    assert_eq!(report.tally("modular-projection").unwrap().fires, 1);
}

#[test]
fn an_unrecognised_result_is_an_undeclared_skip() {
    let mut log = xl_events();
    log.push_str("LEVER modular-projection limbs=5 k=255 mask_bits=63 result=checked\n");
    log.push_str("LEVER carry-certificate result=some-new-outcome\n");
    let violations = check_contract(&sealed_contract(), &log).expect_err("must fail");
    assert!(violations.contains(&LeverViolation::UndeclaredSkip {
        lever: "carry-certificate".into(),
        reason: "some-new-outcome".into(),
    }));
}

#[test]
fn a_skip_with_no_reason_fails_even_if_the_lever_is_optional() {
    let mut log = xl_events();
    log.push_str("LEVER modular-projection limbs=5 k=255 mask_bits=63 result=checked\n");
    log.push_str("LEVER hoist result=skipped\n");
    let violations = check_contract(&sealed_contract(), &log).expect_err("must fail");
    assert!(violations.contains(&LeverViolation::EmptyReason {
        lever: "hoist".into(),
        line: "LEVER hoist".into(),
    }));
}

#[test]
fn firing_twice_violates_an_exactly_once_contract() {
    let mut log = xl_events();
    log.push_str("LEVER modular-projection limbs=5 k=255 mask_bits=63 result=checked\n");
    log.push_str("LEVER borrow chain=5 limbs=4 result=checked\n");
    let violations = check_contract(&sealed_contract(), &log).expect_err("must fail");
    assert!(violations.contains(&LeverViolation::AboveMaximum {
        lever: "borrow".into(),
        expected: 1,
        found: 2,
    }));
}

#[test]
fn a_rendered_report_line_is_not_evidence() {
    // This is the report format, not an event. It must not satisfy a requirement.
    let log = "LEVER borrow fired=1 skipped=0 reasons=none\n";
    let report = parse_events(log);
    assert!(report.tally("borrow").is_none());
    let contract = LeverContract::new(
        "task/borrow-only",
        "test",
        vec![LeverExpectation::new("borrow", 1, Some(1), Vec::new()).unwrap()],
    )
    .unwrap();
    let violations = check_contract(&contract, log).expect_err("must fail");
    assert_eq!(
        violations,
        vec![LeverViolation::Missing {
            lever: "borrow".into()
        }]
    );
}

#[test]
fn a_contract_with_a_max_below_its_min_is_refused() {
    assert!(LeverExpectation::new("borrow", 2, Some(1), Vec::new()).is_err());
    assert!(LeverExpectation::new("", 1, None, Vec::new()).is_err());
    assert!(LeverExpectation::new("borrow", 1, None, vec![String::new()]).is_err());
}

#[test]
fn an_on_zero_without_a_reason_has_no_reason_to_accept() {
    let log = "LEVER liveness on=0\n";
    let report = parse_events(log);
    assert_eq!(
        report.tally("liveness").unwrap().skip_reasons,
        vec![String::new()]
    );
    let violations = check_contract(&sealed_contract(), log).expect_err("must fail");
    assert!(violations
        .iter()
        .any(|violation| matches!(violation, LeverViolation::EmptyReason { .. })));
}

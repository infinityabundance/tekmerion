//! EPI.04 tests: retrieval that returns the negatives as well as the wins.

use std::path::PathBuf;

use tekmerion::episteme::{import_historical, BenchmarkId, EnvironmentId, EvidenceStore};

fn store() -> EvidenceStore {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let mut store = EvidenceStore::new();
    import_historical(&root, &mut store).expect("import");
    store
}

#[test]
fn comparable_records_include_the_negative_experiments() {
    let store = store();
    let benchmark = BenchmarkId::new("benchmark/arm.bignum_sub_p25519").unwrap();
    let records = store.comparable(&benchmark);
    assert_eq!(records.len(), 6);
    let ids: Vec<String> = records.iter().map(|r| r.id.to_string()).collect();
    assert!(ids.contains(&"exp/sub/early-borrow-alone".to_string()));
    assert!(ids.contains(&"exp/sub/borrow-certificate-shipped".to_string()));
    // Append order, not success order.
    assert_eq!(ids[0], "exp/sub/early-borrow-alone");
    assert!(records.iter().any(|record| record.verdict.is_negative()));
}

#[test]
fn the_add_design_can_be_retrieved_before_it_is_run() {
    let store = store();
    let benchmark = BenchmarkId::new("benchmark/arm.bignum_add_p25519").unwrap();
    let records = store.comparable(&benchmark);
    assert_eq!(records.len(), 2);
    let ids: Vec<String> = records.iter().map(|r| r.id.to_string()).collect();
    assert!(ids.contains(&"exp/add/human-per-call".to_string()));
    assert!(ids.contains(&"exp/liveness/trailing-ret".to_string()));
    let profile = records
        .iter()
        .find(|record| record.id.as_str() == "exp/add/human-per-call")
        .expect("the add profile is retrievable");
    assert!(profile
        .observations
        .iter()
        .any(|observation| observation.id.as_str() == "obs/add/human/decarry-total"));
}

#[test]
fn negatives_are_six_and_every_verdict_is_negative() {
    let store = store();
    let negatives = store.negatives();
    assert_eq!(negatives.len(), 6);
    assert!(negatives.iter().all(|record| record.verdict.is_negative()));
}

#[test]
fn the_latest_query_returns_one_record_per_hypothesis() {
    let store = store();
    let latest = store.latest_by_hypothesis();
    let mut hypotheses: Vec<String> = latest
        .iter()
        .map(|(hypothesis, _)| hypothesis.to_string())
        .collect();
    let before = hypotheses.len();
    hypotheses.sort();
    hypotheses.dedup();
    assert_eq!(before, hypotheses.len());
    assert_eq!(hypotheses.len(), 9);
    // `hyp/two-sided-borrow-certificate` has two records; the latest is the
    // shipped one, not the probe.
    let (_, record) = latest
        .iter()
        .find(|(hypothesis, _)| hypothesis.as_str() == "hyp/two-sided-borrow-certificate")
        .expect("the hypothesis is present");
    assert_eq!(record.id.to_string(), "exp/sub/borrow-certificate-shipped");
}

#[test]
fn every_record_is_filed_under_the_pinned_environment() {
    let store = store();
    let environment = EnvironmentId::new("env/hol-light-d30e823+s2n-bignum-5e0fc782").unwrap();
    assert_eq!(store.find_by_environment(&environment).len(), store.len());
    assert_eq!(store.mechanisms().count(), 2);
}

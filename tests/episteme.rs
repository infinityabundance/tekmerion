//! EPI.00 tests: the typed evidence schema, its invariants, the append-only
//! store, and JSON round-trips.
//!
//! The fixture is the **subtraction history**, using only numbers that appear in
//! tracked receipts:
//!
//! * `research/receipts/xxxv-sub-breakdown.md` — close 832,726; 24 leaves (8/8/4/4)
//! * `research/receipts/xxxvi-sub1-early-borrow.md` — −167,922; characterisation 258,897
//! * `research/receipts/xxxvii-direct-residue.md` — task-only 938,444
//! * `research/receipts/xxxix-borrow-certificate.md` — 258,897 → 4,050
//! * `research/receipts/xl-borrow-certificate-shipped.md` — task-only 683,597

use std::path::Path;

use tekmerion::episteme::{
    Accounting, Applicability, ArtifactDigest, BenchmarkId, EnvironmentId, EvidenceKind,
    EvidenceStore, ExperimentId, ExperimentRecord, ExperimentVerdict, Hypothesis, HypothesisId,
    HypothesisStatus, Mechanism, Observation, ObservationValue, Prediction, SchemaError,
    SnapshotId, StoreError,
};
use tekmerion::tools::json::{encode, parse, Json};

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

fn experiment_id(text: &str) -> ExperimentId {
    ExperimentId::new(text).unwrap()
}

fn hypothesis_id(text: &str) -> HypothesisId {
    HypothesisId::new(text).unwrap()
}

fn snapshot_id(text: &str) -> SnapshotId {
    SnapshotId::new(text).unwrap()
}

fn benchmark_id(text: &str) -> BenchmarkId {
    BenchmarkId::new(text).unwrap()
}

fn environment_id(text: &str) -> EnvironmentId {
    EnvironmentId::new(text).unwrap()
}

fn quantity(value: f64) -> ObservationValue {
    ObservationValue::quantity(value).unwrap()
}

fn receipt(name: &str) -> ArtifactDigest {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("research/receipts")
        .join(name);
    let bytes = std::fs::read(&path)
        .unwrap_or_else(|error| panic!("failed to read receipt {}: {error}", path.display()));
    ArtifactDigest::of_bytes(&bytes)
}

fn receipt_source(name: &str, anchor: &str) -> String {
    format!("research/receipts/{name}#{anchor}")
}

fn direct(value: f64) -> Observation {
    Observation::new(
        EvidenceKind::DirectMeasurement,
        receipt_source("xxxv-sub-breakdown.md", "fixture"),
        quantity(value),
        None,
        None,
    )
    .unwrap()
}

fn minimal_record(
    id: ExperimentId,
    observations: Vec<Observation>,
    verdict: ExperimentVerdict,
    supersedes: Option<ExperimentId>,
) -> ExperimentRecord {
    ExperimentRecord {
        id,
        hypothesis: hypothesis_id("h-test"),
        parent: None,
        baseline: snapshot_id("baseline"),
        candidate: snapshot_id("candidate"),
        environment: environment_id("test-environment"),
        benchmark: benchmark_id("test-benchmark"),
        prediction: Prediction::new("the candidate is observed").unwrap(),
        observations,
        verdict,
        artifacts: Vec::new(),
        supersedes,
    }
}

fn assert_round_trip<T, F, G>(value: &T, to_json: F, from_json: G)
where
    T: std::fmt::Debug + PartialEq,
    F: Fn(&T) -> Json,
    G: Fn(&Json) -> Result<T, SchemaError>,
{
    let encoded = to_json(value);
    let text = encode(&encoded);
    let reparsed = parse(text.as_bytes()).expect("encoder output must be valid JSON");
    let decoded = from_json(&reparsed).expect("decode must succeed");
    assert_eq!(&decoded, value);
}

// ---------------------------------------------------------------------------
// Fixture: the subtraction history, with receipted numbers only
// ---------------------------------------------------------------------------

struct Fixture {
    store: EvidenceStore,
    h1: Hypothesis,
    h2: Hypothesis,
    sub0: ExperimentId,
    sub1: ExperimentId,
    sub3: ExperimentId,
    sub4: ExperimentId,
}

fn fixture() -> Fixture {
    let h1_id = hypothesis_id("h-early-borrow-alone");
    let h2_id = hypothesis_id("h-direct-residue-or-borrow");

    let h1 = Hypothesis::new(
        h1_id.clone(),
        "Early borrow characterisation alone realises the SUB.0 structural lower bound.",
        "SUB.0 measured 449,653 of structural buckets with no counterpart in the human proof.",
        "arm.bignum_sub_p25519, generated route, bridge unchanged.",
        HypothesisStatus::Disconfirmed,
    )
    .unwrap();

    let h2 = Hypothesis::new(
        h2_id.clone(),
        "Replacing the general path with a direct residue close or a borrow certificate beats the human proof.",
        "SUB.1 showed the close is reachable but the general path must be replaced, not bypassed.",
        "arm.bignum_sub_p25519, matched session, L7 measured separately.",
        HypothesisStatus::Supported,
    )
    .unwrap();

    let environment = environment_id("matched-session L7=1496597");
    let benchmark = benchmark_id("arm.bignum_sub_p25519.BIGNUM_SUB_P25519_CORRECT");

    let sub0_id = experiment_id("sub0-breakdown");
    let sub0 = ExperimentRecord {
        id: sub0_id.clone(),
        hypothesis: h1_id.clone(),
        parent: None,
        baseline: snapshot_id("human-task-only-1283174"),
        candidate: snapshot_id("generated-task-only-2641937"),
        environment: environment.clone(),
        benchmark: benchmark.clone(),
        prediction: Prediction::with_threshold(
            "Arithmetic accounts for more than 60% of the task-only gap.",
            0.60,
        )
        .unwrap(),
        observations: vec![
            Observation::new(
                EvidenceKind::DirectMeasurement,
                receipt_source("xxxv-sub-breakdown.md", "2 bucket 14 per-leaf close"),
                quantity(832726.0),
                Some(Accounting::Strict),
                Some(receipt("xxxv-sub-breakdown.md")),
            )
            .unwrap(),
            Observation::new(
                EvidenceKind::DirectMeasurement,
                receipt_source("xxxv-sub-breakdown.md", "4 24 oracle leaves 8/8/4/4"),
                quantity(24.0),
                Some(Accounting::Strict),
                Some(receipt("xxxv-sub-breakdown.md")),
            )
            .unwrap(),
        ],
        verdict: ExperimentVerdict::Accepted,
        artifacts: vec![receipt("xxxv-sub-breakdown.md")],
        supersedes: None,
    };

    let sub1_id = experiment_id("sub1-early-borrow-alone");
    let sub1 = ExperimentRecord {
        id: sub1_id.clone(),
        hypothesis: h1_id,
        parent: Some(sub0_id.clone()),
        baseline: snapshot_id("generated-strict-4138534"),
        candidate: snapshot_id("generated-strict-3970612"),
        environment: environment.clone(),
        benchmark: benchmark.clone(),
        prediction: Prediction::with_threshold(
            "Early borrow characterisation alone removes at least 449,653 task-only inferences.",
            449653.0,
        )
        .unwrap(),
        observations: vec![
            Observation::derived(
                receipt_source("xxxvi-sub1-early-borrow.md", "2 measured"),
                "strict 4,138,534 (xxxv-sub-breakdown.md) minus strict 3,970,612 (xxxvi-sub1-early-borrow.md) = 167,922",
                quantity(167922.0),
                Some(Accounting::Strict),
                Some(receipt("xxxvi-sub1-early-borrow.md")),
            )
            .unwrap(),
            Observation::new(
                EvidenceKind::DirectMeasurement,
                receipt_source("xxxvi-sub1-early-borrow.md", "3 borrow characterisation cost"),
                quantity(258897.0),
                Some(Accounting::Strict),
                Some(receipt("xxxvi-sub1-early-borrow.md")),
            )
            .unwrap(),
            Observation::new(
                EvidenceKind::DirectMeasurement,
                receipt_source("xxxvi-sub1-early-borrow.md", "2 task-only after SUB.1"),
                quantity(2474015.0),
                Some(Accounting::MatchedSession),
                Some(receipt("xxxvi-sub1-early-borrow.md")),
            )
            .unwrap(),
        ],
        verdict: ExperimentVerdict::HypothesisDisconfirmed,
        artifacts: vec![receipt("xxxvi-sub1-early-borrow.md")],
        supersedes: None,
    };

    let sub3_id = experiment_id("sub1b-direct-residue");
    let sub3 = ExperimentRecord {
        id: sub3_id.clone(),
        hypothesis: h2_id.clone(),
        parent: Some(sub1_id.clone()),
        baseline: snapshot_id("human-task-only-1283174"),
        candidate: snapshot_id("generated-task-only-938444"),
        environment: environment.clone(),
        benchmark: benchmark.clone(),
        prediction: Prediction::with_threshold(
            "A generic direct-residue close brings task-only below the human proof's 1,283,174.",
            1283174.0,
        )
        .unwrap(),
        observations: vec![Observation::new(
            EvidenceKind::DirectMeasurement,
            receipt_source("xxxvii-direct-residue.md", "2.1 MATCHED_RESULT task=938444"),
            quantity(938444.0),
            Some(Accounting::MatchedSession),
            Some(receipt("xxxvii-direct-residue.md")),
        )
        .unwrap()],
        verdict: ExperimentVerdict::Accepted,
        artifacts: vec![receipt("xxxvii-direct-residue.md")],
        supersedes: None,
    };

    let sub4_id = experiment_id("borrow-cert-shipped");
    let sub4 = ExperimentRecord {
        id: sub4_id.clone(),
        hypothesis: h2_id,
        parent: Some(sub3_id.clone()),
        baseline: snapshot_id("generated-task-only-938444"),
        candidate: snapshot_id("generated-task-only-683597"),
        environment,
        benchmark,
        prediction: Prediction::with_threshold(
            "The two-sided borrow certificate shrinks the characterisation block from 258,897 to at most 4,050.",
            4050.0,
        )
        .unwrap(),
        observations: vec![
            Observation::new(
                EvidenceKind::DirectMeasurement,
                receipt_source("xl-borrow-certificate-shipped.md", "2 block 07 bridge to 08 play"),
                quantity(4050.0),
                Some(Accounting::Strict),
                Some(receipt("xl-borrow-certificate-shipped.md")),
            )
            .unwrap(),
            Observation::new(
                EvidenceKind::DirectMeasurement,
                receipt_source("xxxix-borrow-certificate.md", "1 baseline characterisation block"),
                quantity(258897.0),
                Some(Accounting::Strict),
                Some(receipt("xxxix-borrow-certificate.md")),
            )
            .unwrap(),
            Observation::new(
                EvidenceKind::DirectMeasurement,
                receipt_source("xl-borrow-certificate-shipped.md", "2 MATCHED_RESULT task=683597"),
                quantity(683597.0),
                Some(Accounting::MatchedSession),
                Some(receipt("xl-borrow-certificate-shipped.md")),
            )
            .unwrap(),
        ],
        verdict: ExperimentVerdict::Accepted,
        artifacts: vec![receipt("xl-borrow-certificate-shipped.md")],
        supersedes: Some(sub3_id.clone()),
    };

    let mut store = EvidenceStore::new();
    store.append(sub0).unwrap();
    store.append(sub1).unwrap();
    store.append(sub3).unwrap();
    store.supersede(&sub3_id, sub4).unwrap();

    Fixture {
        store,
        h1,
        h2,
        sub0: sub0_id,
        sub1: sub1_id,
        sub3: sub3_id,
        sub4: sub4_id,
    }
}

// ---------------------------------------------------------------------------
// Schema invariants
// ---------------------------------------------------------------------------

#[test]
fn an_observation_must_name_a_source() {
    let error = Observation::new(
        EvidenceKind::DirectMeasurement,
        "   ",
        quantity(1.0),
        None,
        None,
    )
    .unwrap_err();
    assert_eq!(error, SchemaError::EmptySource);
}

#[test]
fn derived_and_counterfactual_observations_must_name_a_basis() {
    let error = Observation::new(
        EvidenceKind::DerivedMeasurement,
        "research/receipts/xxxv-sub-breakdown.md",
        quantity(1.0),
        None,
        None,
    )
    .unwrap_err();
    assert_eq!(
        error,
        SchemaError::MissingBasis {
            kind: EvidenceKind::DerivedMeasurement
        }
    );

    let error = Observation::new(
        EvidenceKind::Counterfactual,
        "research/receipts/xxxv-sub-breakdown.md",
        quantity(1.0),
        None,
        None,
    )
    .unwrap_err();
    assert_eq!(
        error,
        SchemaError::MissingBasis {
            kind: EvidenceKind::Counterfactual
        }
    );

    let derived = Observation::derived(
        "research/receipts/xxxvi-sub1-early-borrow.md",
        "4,138,534 - 3,970,612 = 167,922",
        quantity(167922.0),
        Some(Accounting::Strict),
        None,
    )
    .unwrap();
    assert!(derived.source.contains("basis:"));

    let counterfactual = Observation::counterfactual(
        "research/receipts/xxxv-sub-breakdown.md",
        "50 cache hits x measured mean build cost 9,419",
        quantity(470950.0),
        None,
        None,
    )
    .unwrap();
    assert!(counterfactual.source.contains("basis:"));
}

#[test]
fn a_record_without_observations_is_refused() {
    let record = minimal_record(
        experiment_id("no-observations"),
        Vec::new(),
        ExperimentVerdict::Accepted,
        None,
    );
    assert_eq!(
        record.validate().unwrap_err(),
        SchemaError::EmptyObservationList
    );

    let mut store = EvidenceStore::new();
    let error = store.append(record).unwrap_err();
    assert_eq!(error, StoreError::Schema(SchemaError::EmptyObservationList));
    assert!(store.is_empty());
}

#[test]
fn a_negative_verdict_may_not_omit_its_evidence() {
    let record = minimal_record(
        experiment_id("timeout-without-evidence"),
        Vec::new(),
        ExperimentVerdict::Timeout,
        None,
    );
    assert_eq!(
        record.validate().unwrap_err(),
        SchemaError::NegativeVerdictWithoutEvidence { verdict: "Timeout" }
    );

    let mut store = EvidenceStore::new();
    assert_eq!(
        store.append(record).unwrap_err(),
        StoreError::Schema(SchemaError::NegativeVerdictWithoutEvidence { verdict: "Timeout" })
    );
    assert!(store.is_empty());
}

#[test]
fn an_empty_premise_list_needs_an_explicit_unconditional_declaration() {
    assert_eq!(
        Applicability::new(Vec::new(), Vec::new()).unwrap_err(),
        SchemaError::EmptyPremises
    );

    let literal = Applicability {
        premises: Vec::new(),
        limitations: Vec::new(),
        unconditional: false,
    };
    assert_eq!(literal.validate().unwrap_err(), SchemaError::EmptyPremises);

    let unconditional =
        Applicability::unconditional(vec!["only one routine was measured".to_string()]);
    unconditional.validate().unwrap();
    assert_round_trip(
        &unconditional,
        |value| value.to_json(),
        Applicability::from_json,
    );

    let contradictory = Applicability {
        premises: vec!["a premise".to_string()],
        limitations: Vec::new(),
        unconditional: true,
    };
    assert_eq!(
        contradictory.validate().unwrap_err(),
        SchemaError::UnconditionalWithPremises
    );
}

#[test]
fn a_mechanism_always_names_its_applicability() {
    let applicability = Applicability::new(
        vec![
            "connected subtraction-with-borrow chain".to_string(),
            "known limb weights".to_string(),
        ],
        vec!["in-sample on one routine".to_string()],
    )
    .unwrap();
    let mechanism = Mechanism::new("two-sided borrow certificate", applicability).unwrap();
    assert!(Mechanism::new("  ", mechanism.applicability.clone()).is_err());
    assert_round_trip(&mechanism, |value| value.to_json(), Mechanism::from_json);
}

// ---------------------------------------------------------------------------
// Append-only store and supersession
// ---------------------------------------------------------------------------

#[test]
fn supersede_retains_the_old_record_and_latest_returns_the_new_one() {
    let fixture = fixture();
    assert_eq!(fixture.store.len(), 4);

    let old = fixture.store.get(&fixture.sub3).unwrap();
    assert_eq!(old.candidate.as_str(), "generated-task-only-938444");
    assert!(old
        .observations
        .iter()
        .any(|observation| observation.value == quantity(938444.0)));

    let latest = fixture.store.latest(&fixture.sub3).unwrap();
    assert_eq!(latest.id, fixture.sub4);
    assert_eq!(latest.verdict, ExperimentVerdict::Accepted);
    assert!(latest
        .observations
        .iter()
        .any(|observation| observation.value == quantity(683597.0)));

    // Neither record was mutated or removed.
    assert!(fixture.store.get(&fixture.sub3).is_some());
    assert!(fixture.store.get(&fixture.sub4).is_some());
    assert_eq!(
        fixture
            .store
            .find_by_hypothesis(&fixture.h2.id)
            .iter()
            .map(|record| record.id.clone())
            .collect::<Vec<_>>(),
        vec![fixture.sub3.clone(), fixture.sub4.clone()]
    );

    // The content addresses differ because the records differ.
    assert_ne!(
        fixture.store.content_address(&fixture.sub3),
        fixture.store.content_address(&fixture.sub4)
    );
}

#[test]
fn duplicate_ids_are_refused() {
    let fixture = fixture();
    let mut store = fixture.store.clone();
    let duplicate = store.get(&fixture.sub3).unwrap().clone();
    assert_eq!(
        store.append(duplicate).unwrap_err(),
        StoreError::DuplicateId(fixture.sub3.to_string())
    );
    assert_eq!(store.len(), 4);
}

#[test]
fn cycles_and_invalid_links_are_refused() {
    let fixture = fixture();
    let mut store = fixture.store.clone();

    // A self-supersede is a cycle and is refused before it enters the store.
    let self_cycle = minimal_record(
        experiment_id("self-cycle"),
        vec![direct(1.0)],
        ExperimentVerdict::Inconclusive,
        Some(experiment_id("self-cycle")),
    );
    assert_eq!(
        store.append(self_cycle).unwrap_err(),
        StoreError::Schema(SchemaError::SupersedesSelf("self-cycle".to_string()))
    );

    // A supersede of an unknown record is refused.
    let unknown = minimal_record(
        experiment_id("unknown-target"),
        vec![direct(1.0)],
        ExperimentVerdict::Inconclusive,
        Some(experiment_id("does-not-exist")),
    );
    assert_eq!(
        store.append(unknown).unwrap_err(),
        StoreError::SupersedesUnknown("does-not-exist".to_string())
    );

    // A second successor would fork the history; histories stay linear.
    let fork = minimal_record(
        experiment_id("fork"),
        vec![direct(1.0)],
        ExperimentVerdict::Inconclusive,
        Some(fixture.sub3.clone()),
    );
    assert_eq!(
        store.append(fork).unwrap_err(),
        StoreError::AlreadySuperseded(fixture.sub3.to_string())
    );

    // `supersede` refuses a record that names a different target.
    let mismatch = minimal_record(
        experiment_id("mismatch"),
        vec![direct(1.0)],
        ExperimentVerdict::Inconclusive,
        None,
    );
    assert_eq!(
        store.supersede(&fixture.sub3, mismatch).unwrap_err(),
        StoreError::SupersedesMismatch {
            expected: fixture.sub3.to_string(),
            found: None,
        }
    );

    assert_eq!(store.len(), 4);
}

#[test]
fn negative_verdicts_keep_their_evidence() {
    let mut store = EvidenceStore::new();
    let record = minimal_record(
        experiment_id("timeout-with-evidence"),
        vec![direct(0.0)],
        ExperimentVerdict::Timeout,
        None,
    );
    record.validate().unwrap();
    store.append(record).unwrap();

    let found = store.find_by_verdict(ExperimentVerdict::Timeout);
    assert_eq!(found.len(), 1);
    assert!(found[0].verdict.is_negative());
    assert_eq!(found[0].observations.len(), 1);
    assert_eq!(found[0].observations[0].value, quantity(0.0));

    // Every non-`Accepted` verdict is negative.
    assert!(!ExperimentVerdict::Accepted.is_negative());
    for verdict in [
        ExperimentVerdict::CorrectButSlower,
        ExperimentVerdict::UnsupportedShape,
        ExperimentVerdict::HypothesisDisconfirmed,
        ExperimentVerdict::Regression,
        ExperimentVerdict::Timeout,
        ExperimentVerdict::ResourceExhaustion,
        ExperimentVerdict::InvalidCertificate,
        ExperimentVerdict::EnvironmentMismatch,
        ExperimentVerdict::Inconclusive,
    ] {
        assert!(verdict.is_negative(), "{verdict:?} must be negative");
    }
}

#[test]
fn content_addresses_are_stable_and_content_derived() {
    let record = minimal_record(
        experiment_id("addressable"),
        vec![direct(832726.0)],
        ExperimentVerdict::Accepted,
        None,
    );

    let expected = ArtifactDigest::of_bytes(encode(&record.to_json()).as_bytes());

    let mut first = EvidenceStore::new();
    let digest = first.append(record.clone()).unwrap();
    assert_eq!(digest, expected);
    assert_eq!(
        first.content_address(&experiment_id("addressable")),
        Some(&expected)
    );

    let mut second = EvidenceStore::new();
    assert_eq!(second.append(record.clone()).unwrap(), expected);

    let mut different = record;
    different.verdict = ExperimentVerdict::Inconclusive;
    let mut third = EvidenceStore::new();
    assert_ne!(third.append(different).unwrap(), expected);
}

// ---------------------------------------------------------------------------
// The subtraction history as a queryable shape
// ---------------------------------------------------------------------------

#[test]
fn subtraction_history_is_queryable_without_rewriting_the_original() {
    let fixture = fixture();

    // Observation: SUB.0 measured the close bucket and the leaf count.
    let observation_record = fixture.store.get(&fixture.sub0).unwrap();
    assert_eq!(observation_record.hypothesis, fixture.h1.id);
    assert!(observation_record
        .observations
        .iter()
        .any(|observation| observation.value == quantity(832726.0)));
    assert!(observation_record
        .observations
        .iter()
        .any(|observation| observation.value == quantity(24.0)));

    // Hypothesis: the first hypothesis is recorded as disconfirmed.
    assert_eq!(fixture.h1.status, HypothesisStatus::Disconfirmed);
    assert_eq!(fixture.h2.status, HypothesisStatus::Supported);

    // Disconfirmed: SUB.1 preserved next to the observation.
    let disconfirmed = fixture
        .store
        .find_by_verdict(ExperimentVerdict::HypothesisDisconfirmed);
    assert_eq!(disconfirmed.len(), 1);
    assert_eq!(disconfirmed[0].id, fixture.sub1);
    assert_eq!(disconfirmed[0].hypothesis, fixture.h1.id);
    assert!(disconfirmed[0]
        .observations
        .iter()
        .any(|observation| observation.value == quantity(167922.0)));

    // New intervention: the direct-residue result, then the borrow certificate.
    let accepted = fixture.store.find_by_hypothesis(&fixture.h2.id);
    assert_eq!(accepted.len(), 2);
    assert_eq!(accepted[0].id, fixture.sub3);
    assert_eq!(accepted[1].id, fixture.sub4);
    assert!(accepted
        .iter()
        .all(|record| record.verdict == ExperimentVerdict::Accepted));

    // The characterisation cost 258,897 and fell to 4,050.
    let certificate = fixture.store.get(&fixture.sub4).unwrap();
    assert!(certificate
        .observations
        .iter()
        .any(|observation| observation.value == quantity(258897.0)));
    assert!(certificate
        .observations
        .iter()
        .any(|observation| observation.value == quantity(4050.0)));
    assert!(certificate
        .observations
        .iter()
        .any(|observation| observation.value == quantity(683597.0)));

    // The latest record for the superseded intervention is the certificate.
    assert_eq!(
        fixture.store.latest(&fixture.sub3).unwrap().id,
        fixture.sub4
    );

    // Nothing was rewritten: the original direct-residue record still says 938,444.
    let original = fixture.store.get(&fixture.sub3).unwrap();
    assert_eq!(original.verdict, ExperimentVerdict::Accepted);
    assert_eq!(original.candidate.as_str(), "generated-task-only-938444");
    assert!(original
        .observations
        .iter()
        .any(|observation| observation.value == quantity(938444.0)));

    // Every observation names a tracked receipt.
    for record in fixture.store.records() {
        for observation in &record.observations {
            assert!(
                observation.source.starts_with("research/receipts/"),
                "unreceipted observation: {}",
                observation.source
            );
        }
    }

    // Artifact queries reach both records that carry the receipt.
    let residue = receipt("xxxvii-direct-residue.md");
    assert_eq!(fixture.store.find_by_artifact(&residue).len(), 1);
    assert_eq!(fixture.store.find_by_artifact(&residue)[0].id, fixture.sub3);

    assert_eq!(fixture.store.len(), 4);
}

// ---------------------------------------------------------------------------
// JSON round-trips
// ---------------------------------------------------------------------------

#[test]
fn every_evidence_kind_round_trips() {
    for kind in [
        EvidenceKind::DirectMeasurement,
        EvidenceKind::DerivedMeasurement,
        EvidenceKind::Counterfactual,
        EvidenceKind::MathematicalTheorem,
        EvidenceKind::DiagnosticHypothesis,
        EvidenceKind::ExternalLiterature,
    ] {
        assert_round_trip(&kind, |value| value.to_json(), EvidenceKind::from_json);
    }
}

#[test]
fn every_accounting_kind_round_trips() {
    for accounting in [
        Accounting::Strict,
        Accounting::MatchedSession,
        Accounting::SameEngine,
        Accounting::TransitiveClosure,
        Accounting::AmortisedSession,
        Accounting::IndependentReplay,
    ] {
        assert_round_trip(&accounting, |value| value.to_json(), Accounting::from_json);
    }
}

#[test]
fn every_verdict_round_trips() {
    for verdict in [
        ExperimentVerdict::Accepted,
        ExperimentVerdict::CorrectButSlower,
        ExperimentVerdict::UnsupportedShape,
        ExperimentVerdict::HypothesisDisconfirmed,
        ExperimentVerdict::Regression,
        ExperimentVerdict::Timeout,
        ExperimentVerdict::ResourceExhaustion,
        ExperimentVerdict::InvalidCertificate,
        ExperimentVerdict::EnvironmentMismatch,
        ExperimentVerdict::Inconclusive,
    ] {
        assert_round_trip(
            &verdict,
            |value| value.to_json(),
            ExperimentVerdict::from_json,
        );
    }
}

#[test]
fn every_hypothesis_status_round_trips() {
    for status in [
        HypothesisStatus::Open,
        HypothesisStatus::Supported,
        HypothesisStatus::Disconfirmed,
        HypothesisStatus::Superseded,
    ] {
        assert_round_trip(
            &status,
            |value| value.to_json(),
            HypothesisStatus::from_json,
        );
    }
}

#[test]
fn identifiers_and_digests_round_trip() {
    let id = experiment_id("sub0-breakdown");
    assert_round_trip(&id, |value| value.to_json(), ExperimentId::from_json);

    let digest = receipt("xxxv-sub-breakdown.md");
    assert_round_trip(&digest, |value| value.to_json(), ArtifactDigest::from_json);
}

#[test]
fn observation_and_prediction_round_trip() {
    let observation = Observation::derived(
        receipt_source("xxxvi-sub1-early-borrow.md", "2 measured"),
        "4,138,534 - 3,970,612 = 167,922",
        quantity(167922.0),
        Some(Accounting::Strict),
        Some(receipt("xxxvi-sub1-early-borrow.md")),
    )
    .unwrap();
    assert_round_trip(
        &observation,
        |value| value.to_json(),
        Observation::from_json,
    );

    let text_observation = Observation::new(
        EvidenceKind::MathematicalTheorem,
        "tools/bridge.ml section 9d: SUB_CHAIN_FLAG",
        ObservationValue::text("A + E*bitval cf = B + S, S < E => cf <=> A < B").unwrap(),
        None,
        None,
    )
    .unwrap();
    assert_round_trip(
        &text_observation,
        |value| value.to_json(),
        Observation::from_json,
    );

    let prediction = Prediction::with_threshold("task-only < 1,283,174", 1283174.0).unwrap();
    assert_round_trip(&prediction, |value| value.to_json(), Prediction::from_json);

    let bare = Prediction::new("the candidate beats the baseline").unwrap();
    assert_round_trip(&bare, |value| value.to_json(), Prediction::from_json);
}

#[test]
fn hypotheses_and_applicability_round_trip() {
    let hypothesis = Hypothesis::new(
        hypothesis_id("h-round-trip"),
        "a falsifiable statement",
        "a reason to test it",
        "one benchmark and environment",
        HypothesisStatus::Open,
    )
    .unwrap();
    assert_round_trip(&hypothesis, |value| value.to_json(), Hypothesis::from_json);

    let conditional = Applicability::new(
        vec!["connected borrow chain".to_string()],
        vec!["one routine".to_string()],
    )
    .unwrap();
    assert_round_trip(
        &conditional,
        |value| value.to_json(),
        Applicability::from_json,
    );
}

#[test]
fn records_and_the_store_round_trip() {
    let fixture = fixture();

    let record = fixture.store.get(&fixture.sub4).unwrap();
    assert_round_trip(record, |value| value.to_json(), ExperimentRecord::from_json);

    let text = encode(&fixture.store.to_json());
    let reparsed = parse(text.as_bytes()).unwrap();
    let decoded = EvidenceStore::from_json(&reparsed).unwrap();
    assert_eq!(decoded, fixture.store);

    // The round-trip preserved the supersession and the original record.
    assert_eq!(decoded.latest(&fixture.sub3).unwrap().id, fixture.sub4);
    assert!(decoded.get(&fixture.sub3).is_some());
}

#[test]
fn decoding_refuses_an_invalid_observation() {
    // A derived measurement whose source has no `basis:` must be refused on the
    // way in as well as on the way out.
    let json = parse(
        br#"{
            "kind": "DerivedMeasurement",
            "source": "research/receipts/xxxv-sub-breakdown.md",
            "value": 167922.0,
            "accounting": "Strict",
            "artifact": null
        }"#,
    )
    .unwrap();
    assert_eq!(
        Observation::from_json(&json).unwrap_err(),
        SchemaError::MissingBasis {
            kind: EvidenceKind::DerivedMeasurement
        }
    );

    let json = parse(
        br#"{
            "kind": "DirectMeasurement",
            "source": "",
            "value": 1.0,
            "accounting": null,
            "artifact": null
        }"#,
    )
    .unwrap();
    assert_eq!(
        Observation::from_json(&json).unwrap_err(),
        SchemaError::EmptySource
    );
}

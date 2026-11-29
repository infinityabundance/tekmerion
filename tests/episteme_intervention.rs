//! EPI.03b tests: the intervention precondition.
//!
//! The rule from the first prospective Episteme miss: a proposed replacement
//! needs a measured target expenditure greater than zero.

use std::path::PathBuf;

use tekmerion::episteme::{
    import_historical, Accounting, BenchmarkId, Chronology, EnvironmentId, EvidenceKind,
    EvidenceStore, ExperimentId, ExperimentRecord, ExperimentVerdict, HypothesisId, Intervention,
    InterventionId, Observation, ObservationId, ObservationValue, Prediction, Quantity, SnapshotId,
    StoreError,
};

fn observation(id: &str, value: u64) -> Observation {
    Observation::new(
        ObservationId::new(id).unwrap(),
        EvidenceKind::DirectMeasurement,
        "test:fixture",
        ObservationValue::quantity(Quantity::count(value)).unwrap(),
        Accounting::strict(),
        None,
    )
    .unwrap()
}

fn text_observation(id: &str) -> Observation {
    Observation::new(
        ObservationId::new(id).unwrap(),
        EvidenceKind::DiagnosticHypothesis,
        "test:fixture",
        ObservationValue::text("a diagnosis, not a cost").unwrap(),
        Accounting::strict(),
        None,
    )
    .unwrap()
}

fn store_with(observations: Vec<Observation>) -> EvidenceStore {
    let record = ExperimentRecord {
        id: ExperimentId::new("exp/test/targets").unwrap(),
        hypothesis: HypothesisId::new("hyp/test").unwrap(),
        parent: None,
        baseline: SnapshotId::new("snapshot/a").unwrap(),
        candidate: SnapshotId::new("snapshot/b").unwrap(),
        environment: EnvironmentId::new("env/test").unwrap(),
        benchmark: BenchmarkId::new("benchmark/test").unwrap(),
        prediction: Prediction::new("a fixture, not a claim").unwrap(),
        observations,
        verdict: ExperimentVerdict::Accepted,
        artifacts: Vec::new(),
        chronology: Chronology::Retrospective,
        supersedes: None,
    };
    let mut store = EvidenceStore::new();
    store.append(record).unwrap();
    store
}

fn intervention(id: &str, target: &str, saving: u64) -> Intervention {
    Intervention::new(
        InterventionId::new(id).unwrap(),
        "replace a measured block",
        ObservationId::new(target).unwrap(),
        "an explicit certificate",
        Quantity::count(saving),
        vec!["the replacement applies to the same shape".to_string()],
    )
    .unwrap()
}

#[test]
fn a_zero_cost_target_is_refused() {
    // This is the shape of the addition mistake: the target block costs 0.
    let mut store = store_with(vec![observation("obs/test/zero", 0)]);
    match store.append_intervention(intervention("int/test", "obs/test/zero", 1)) {
        Err(StoreError::InterventionTargetZero(id)) => assert_eq!(id, "obs/test/zero"),
        other => panic!("expected a zero-target refusal, found {other:?}"),
    }
    assert_eq!(store.interventions().count(), 0);
}

#[test]
fn an_unmeasured_target_is_refused() {
    let mut store = store_with(vec![observation("obs/test/cost", 100)]);
    match store.append_intervention(intervention("int/test", "obs/test/absent", 10)) {
        Err(StoreError::InterventionTargetUnknown(id)) => assert_eq!(id, "obs/test/absent"),
        other => panic!("expected an unknown-target refusal, found {other:?}"),
    }
}

#[test]
fn a_textual_target_is_refused() {
    let mut store = store_with(vec![text_observation("obs/test/text")]);
    match store.append_intervention(intervention("int/test", "obs/test/text", 1)) {
        Err(StoreError::InterventionTargetNotQuantity(id)) => assert_eq!(id, "obs/test/text"),
        other => panic!("expected a not-a-quantity refusal, found {other:?}"),
    }
}

#[test]
fn a_saving_larger_than_the_measured_cost_is_refused() {
    let mut store = store_with(vec![observation("obs/test/cost", 100)]);
    match store.append_intervention(intervention("int/test", "obs/test/cost", 101)) {
        Err(StoreError::InterventionSavingExceedsCost { .. }) => {}
        other => panic!("expected a saving-exceeds-cost refusal, found {other:?}"),
    }
}

#[test]
fn a_valid_intervention_is_stored_and_round_trips() {
    let mut store = store_with(vec![observation("obs/test/cost", 100)]);
    let digest = store
        .append_intervention(intervention("int/test", "obs/test/cost", 100))
        .expect("a full-cost saving is admissible");
    assert_ne!(digest.to_string(), "");
    let head = store.journal_head();
    assert_eq!(store.interventions().count(), 1);
    assert_eq!(
        store
            .intervention(&InterventionId::new("int/test").unwrap())
            .expect("stored")
            .operation,
        "replace a measured block"
    );

    let decoded = EvidenceStore::from_json(&store.to_json()).expect("archive decodes");
    assert_eq!(decoded.journal_head(), store.journal_head());
    assert_eq!(decoded.interventions().count(), 1);

    match store.append_intervention(intervention("int/test", "obs/test/cost", 50)) {
        Err(StoreError::DuplicateIntervention(id)) => assert_eq!(id, "int/test"),
        other => panic!("expected a duplicate refusal, found {other:?}"),
    }
    // The duplicate refusal left the archive untouched.
    assert_eq!(store.journal_head(), head);
}

#[test]
fn a_real_imported_cost_can_carry_an_intervention() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let mut store = EvidenceStore::new();
    import_historical(&root, &mut store).expect("import");
    // The human add DECARRY characterisation, imported and recomputed as 427,124.
    let digest = store
        .append_intervention(intervention(
            "int/add/decarry",
            "obs/add/human/decarry-characterisation",
            100_000,
        ))
        .expect("a measured 427,124 target admits a 100,000 saving");
    assert_ne!(digest.to_string(), "");
    assert_eq!(store.interventions().count(), 1);

    // And the intervention survives the archive round trip with its target intact.
    let decoded = EvidenceStore::from_json(&store.to_json()).expect("decodes");
    let stored = decoded
        .intervention(&InterventionId::new("int/add/decarry").unwrap())
        .expect("stored");
    assert_eq!(
        stored.target.as_str(),
        "obs/add/human/decarry-characterisation"
    );
}

#[test]
fn an_empty_premise_or_a_zero_saving_is_refused_at_construction() {
    assert!(Intervention::new(
        InterventionId::new("int/x").unwrap(),
        "op",
        ObservationId::new("obs/x").unwrap(),
        "replacement",
        Quantity::count(1),
        vec![String::new()],
    )
    .is_err());
    assert!(Intervention::new(
        InterventionId::new("int/x").unwrap(),
        "op",
        ObservationId::new("obs/x").unwrap(),
        "replacement",
        Quantity::count(0),
        vec![],
    )
    .is_err());
}

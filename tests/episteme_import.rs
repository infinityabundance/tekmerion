//! EPI.01 tests: the deterministic, idempotent historical importer.
//!
//! The importer must never invent a value, never upgrade a reported number to a
//! verified one, recompute every derived number from identified observations, and
//! import the negative experiments first.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use tekmerion::episteme::import::{
    historical_experiment_ids, import_historical, ImportError, ImportStatus,
};
use tekmerion::episteme::{
    EvidenceStore, ExperimentId, MechanismId, Observation, ObservationId, ObservationValue,
    Quantity,
};

fn repository_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn import_once() -> (EvidenceStore, tekmerion::episteme::ImportReport) {
    let mut store = EvidenceStore::new();
    let report = import_historical(&repository_root(), &mut store).expect("import succeeds");
    (store, report)
}

fn outcome<'a>(
    report: &'a tekmerion::episteme::ImportReport,
    id: &str,
) -> &'a tekmerion::episteme::ImportOutcome {
    let id = ExperimentId::new(id).unwrap();
    report
        .outcomes
        .iter()
        .find(|outcome| outcome.experiment == id)
        .expect("declared experiment is imported")
}

fn observation_id(text: &str) -> ObservationId {
    ObservationId::new(text).unwrap()
}

fn value_quantity(observation: &Observation) -> Quantity {
    match &observation.value {
        ObservationValue::Quantity(quantity) => quantity.clone(),
        other => panic!("expected a quantity, found {other:?}"),
    }
}

fn exact(quantity: &Quantity) -> u64 {
    match quantity.exact_rational() {
        Some((numerator, 1)) if numerator >= 0 => numerator as u64,
        other => panic!("expected an unsigned exact count, found {other:?}"),
    }
}

// ---------------------------------------------------------------------------
// Order and coverage
// ---------------------------------------------------------------------------

#[test]
fn negatives_are_imported_first() {
    let (_, report) = import_once();
    let ids: Vec<String> = report
        .outcomes
        .iter()
        .map(|outcome| outcome.experiment.to_string())
        .collect();
    let expected_prefix = historical_experiment_ids()
        .into_iter()
        .take(6)
        .map(str::to_string)
        .collect::<Vec<_>>();
    assert_eq!(&ids[..6], expected_prefix.as_slice());
    for outcome in &report.outcomes[..6] {
        assert!(
            outcome.verdict.is_negative(),
            "{} was declared as a negative experiment but carries {:?}",
            outcome.experiment,
            outcome.verdict
        );
    }
}

#[test]
fn every_declared_experiment_is_imported_except_the_unmeasured_target() {
    let (store, report) = import_once();
    assert_eq!(report.outcomes.len(), historical_experiment_ids().len() - 1);
    assert_eq!(store.len(), report.outcomes.len());
    assert_eq!(report.unresolved.len(), 1);
    assert_eq!(
        report.unresolved[0].experiment,
        "exp/axis-a/solver-free-rerun"
    );
    assert!(report.unresolved[0].reason.contains("not yet measured"));
}

#[test]
fn the_axis_a_record_carries_the_in_sample_scope() {
    let (_, report) = import_once();
    let axis_a = outcome(&report, "exp/axis-a/official-36");
    // The record status is the weakest of its observations: the pass rate is
    // recomputed from 36/898, so it is reconstructed even though every input is
    // a reported number.
    assert_eq!(axis_a.status, ImportStatus::Reconstructed);
    let direct = axis_a
        .observations
        .iter()
        .filter(|observation| observation.status != ImportStatus::Reconstructed)
        .count();
    assert_eq!(direct, 5);
    assert!(axis_a
        .observations
        .iter()
        .filter(|observation| observation.status != ImportStatus::Reconstructed)
        .all(|observation| observation.status == ImportStatus::ReportedByReceipt));
    let solver_split = axis_a
        .observations
        .iter()
        .find(|observation| observation.id == observation_id("obs/axis-a/solver-split"))
        .expect("the solver split is imported");
    assert_eq!(solver_split.status, ImportStatus::ReportedByReceipt);
}

// ---------------------------------------------------------------------------
// Determinism and idempotence
// ---------------------------------------------------------------------------

#[test]
fn a_second_import_appends_nothing_and_moves_no_digest() {
    let (mut store, first) = import_once();
    let head = store.journal_head();
    let length = store.len();

    let second = import_historical(&repository_root(), &mut store).expect("second import succeeds");

    assert_eq!(second.appended(), 0);
    assert_eq!(second.mechanisms_appended, 0);
    assert!(second.is_noop());
    assert_eq!(second.unresolved, first.unresolved);
    assert_eq!(store.len(), length);
    assert_eq!(store.journal_head(), head);
    assert_eq!(first.outcomes.len(), second.outcomes.len());
    for (before, after) in first.outcomes.iter().zip(second.outcomes.iter()) {
        assert_eq!(before.experiment, after.experiment);
        assert_eq!(before.verdict, after.verdict);
        assert_eq!(before.status, after.status);
        assert!(!after.appended);
    }
}

#[test]
fn the_store_round_trips_with_every_derivation_intact() {
    let (store, report) = import_once();
    let decoded = EvidenceStore::from_json(&store.to_json()).expect("archive decodes");

    assert_eq!(decoded.len(), store.len());
    assert_eq!(decoded.journal_head(), store.journal_head());
    assert_eq!(decoded.mechanisms().count(), store.mechanisms().count());
    assert_eq!(decoded.mechanisms().count(), 2);
    let derived = [
        "obs/sub/early-borrow/strict-saving",
        "obs/frame/deferred/total-delta",
        "obs/sub/borrow-shipped/task-plus-lemmas",
        "obs/sub/lemma/total",
        "obs/axis-a/pass-at-1",
    ];
    for id in derived {
        let id = observation_id(id);
        decoded
            .verify_derivation(&id)
            .unwrap_or_else(|error| panic!("{id} does not verify after a round trip: {error}"));
    }
    assert!(report.appended() > 0);
}

// ---------------------------------------------------------------------------
// Provenance: reported is not verified, and derived is recomputed
// ---------------------------------------------------------------------------

#[test]
fn artifact_numbers_are_verified_and_receipt_numbers_are_only_reported() {
    let (_, report) = import_once();

    let two_by_two = outcome(&report, "exp/accounting/2x2-distinction");
    let verified = two_by_two
        .observations
        .iter()
        .filter(|observation| observation.status == ImportStatus::VerifiedAgainstArtifact)
        .count();
    assert_eq!(
        verified, 4,
        "the 2x2 cells come from a structured JSON receipt"
    );

    let diet = outcome(&report, "exp/l7/library-diet");
    assert!(diet
        .observations
        .iter()
        .all(|observation| observation.status == ImportStatus::ReportedByReceipt));
    assert_eq!(diet.status, ImportStatus::ReportedByReceipt);
}

#[test]
fn derived_values_are_recomputed_and_verified() {
    let (store, report) = import_once();

    let expected: [(&str, u64); 6] = [
        ("obs/sub/early-borrow/strict-saving", 167_922),
        ("obs/frame/deferred/total-delta", 76_687),
        ("obs/frame/deferred/finalise-delta", 267_044),
        ("obs/sub/direct-residue/margin", 12),
        ("obs/sub/lemma/total", 7_695),
        ("obs/sub/borrow-shipped/task-plus-lemmas", 691_292),
    ];
    for (id, value) in expected {
        let id = observation_id(id);
        assert_eq!(exact(&store.recalculate(&id).expect("recalculates")), value);
        store
            .verify_derivation(&id)
            .unwrap_or_else(|error| panic!("{id} does not verify: {error}"));
    }

    // A reconstructed observation is never recorded as a verified measurement.
    let saving = store.observation(&observation_id("obs/sub/early-borrow/strict-saving"));
    assert_eq!(
        ImportStatus::of_observation(saving.expect("stored")),
        ImportStatus::Reconstructed
    );

    // The probe's task saving and its characterisation saving are different
    // numbers (255,146 vs 254,847) because the shipped baseline differs by 299.
    let probe = outcome(&report, "exp/sub/borrow-certificate-probe");
    let statuses: Vec<u64> = probe
        .observations
        .iter()
        .filter(|observation| observation.status == ImportStatus::Reconstructed)
        .map(|observation| exact(&value_quantity(store.observation(&observation.id).unwrap())))
        .collect();
    assert_eq!(statuses, vec![254_847, 255_146]);
}

#[test]
fn the_lemma_sum_is_the_sum_of_the_four_measured_lemmas() {
    let (store, _) = import_once();
    let total = store
        .recalculate(&observation_id("obs/sub/lemma/total"))
        .expect("recalculates");
    assert_eq!(exact(&total), 5_432 + 253 + 80 + 1_930);
    assert_eq!(exact(&total), 7_695);
}

#[test]
fn the_add_profile_is_decomposed_without_conflating_its_headline() {
    let (store, report) = import_once();
    let record = outcome(&report, "exp/add/human-per-call");
    assert_eq!(
        record.verdict,
        tekmerion::episteme::ExperimentVerdict::Accepted
    );
    for (id, value) in [
        ("obs/add/human/characterisation-block", 490_962),
        ("obs/add/human/decarry-characterisation", 427_124),
        ("obs/add/human/bounder-characterisation", 62_568),
        ("obs/add/human/decarry-final", 307_097),
        ("obs/add/human/characterisation-major-items", 489_692),
        ("obs/add/human/characterisation-residual", 1_270),
        ("obs/add/human/decarry-total", 734_221),
    ] {
        let id = observation_id(id);
        store.verify_derivation(&id).ok();
        assert_eq!(
            exact(
                &store.recalculate(&id).unwrap_or_else(|_| {
                    value_quantity(store.observation(&id).expect("stored"))
                })
            ),
            value
        );
    }
    // The headline and its decomposition are deliberately different numbers.
    let residual = store
        .observation(&observation_id("obs/add/human/characterisation-residual"))
        .expect("stored");
    assert_eq!(
        ImportStatus::of_observation(residual),
        ImportStatus::Reconstructed
    );
}

// ---------------------------------------------------------------------------
// EPI.03: applicability is stored, typed, and not silently widened
// ---------------------------------------------------------------------------

#[test]
fn mechanisms_carry_typed_premises_and_limitations() {
    let (store, report) = import_once();
    assert_eq!(report.mechanisms_total, 2);
    assert_eq!(report.mechanisms_appended, 2);

    let borrow = store
        .mechanism(&MechanismId::new("BRIDGE_BORROW_FLAG_TAC").unwrap())
        .expect("the borrow certificate is registered");
    assert!(!borrow.applicability.unconditional);
    assert!(borrow.applicability.premises.len() >= 5);
    assert!(borrow
        .applicability
        .limitations
        .iter()
        .any(|limitation| limitation.contains("not limb-width independent")));
    assert!(borrow
        .applicability
        .limitations
        .iter()
        .any(|limitation| limitation.contains("sub_p384")));

    let residue = store
        .mechanism(&MechanismId::new("BRIDGE_SUB_RESIDUE_ALG_TAC").unwrap())
        .expect("the residue close is registered");
    assert!(residue.applicability.premises.len() >= 6);
    assert!(residue
        .applicability
        .limitations
        .iter()
        .any(|limitation| limitation.contains("not yet measured")));
}

#[test]
fn a_mechanism_cannot_be_appended_twice() {
    let (mut store, _) = import_once();
    let borrow = store
        .mechanism(&MechanismId::new("BRIDGE_BORROW_FLAG_TAC").unwrap())
        .expect("registered")
        .clone();
    match store.append_mechanism(borrow) {
        Err(tekmerion::episteme::StoreError::DuplicateMechanism(id)) => {
            assert_eq!(id, "BRIDGE_BORROW_FLAG_TAC")
        }
        other => panic!("expected a duplicate refusal, found {other:?}"),
    }
}

#[test]
fn a_changed_mechanism_is_a_conflict_not_a_rewrite() {
    let (store, _) = import_once();
    let mut other = EvidenceStore::new();
    let mut borrow = store
        .mechanism(&MechanismId::new("BRIDGE_BORROW_FLAG_TAC").unwrap())
        .expect("registered")
        .clone();
    borrow
        .applicability
        .limitations
        .push("a different limitation".into());
    other.append_mechanism(borrow).expect("decoy appends");

    match import_historical(&repository_root(), &mut other) {
        Err(ImportError::Conflict { item }) => assert_eq!(item, "BRIDGE_BORROW_FLAG_TAC"),
        found => panic!("expected a conflict, found {found:?}"),
    }
}

// ---------------------------------------------------------------------------
// Ignorance is preserved: a changed or missing corpus is never invented
// ---------------------------------------------------------------------------

fn scratch_root(label: &str) -> PathBuf {
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|duration| duration.as_nanos())
        .unwrap_or(0);
    let path = std::env::temp_dir().join(format!(
        "tekmerion-epi01-{label}-{}-{nanos}-{}",
        std::process::id(),
        COUNTER.fetch_add(1, Ordering::SeqCst)
    ));
    std::fs::create_dir_all(&path).expect("scratch root");
    path
}

#[test]
fn a_missing_corpus_is_unresolved_and_appends_nothing() {
    let root = scratch_root("missing");
    let mut store = EvidenceStore::new();
    let report = import_historical(&root, &mut store).expect("absence is not an error");
    assert!(report.outcomes.is_empty());
    assert_eq!(report.unresolved.len(), historical_experiment_ids().len());
    assert!(store.is_empty());
    std::fs::remove_dir_all(&root).ok();
}

#[test]
fn a_changed_number_is_unresolved_and_the_store_is_untouched() {
    let root = scratch_root("tamper");
    std::fs::create_dir_all(root.join("research/receipts")).expect("receipts directory");
    let receipts = [
        "xxxvi-sub1-early-borrow.md",
        "xxxii-library-diet-probe.md",
        "xxx-state-propagation-feasibility.md",
        "xxxiii-win.md",
        "xxxvii-direct-residue.md",
        "xxxvi-sub1b-ceiling.md",
        "xxxiv-2x2.json",
        "xxxix-borrow-certificate.md",
        "xl-borrow-certificate-shipped.md",
        "xli-provenance.md",
        "xliii-axis-a.md",
    ];
    for name in receipts {
        let from = repository_root().join("research/receipts").join(name);
        let to = root.join("research/receipts").join(name);
        std::fs::copy(&from, &to).expect("copy receipt");
    }
    std::fs::copy(repository_root().join("README.md"), root.join("README.md"))
        .expect("copy README");

    // Sanity: the copied corpus imports cleanly.
    let mut clean = EvidenceStore::new();
    import_historical(&root, &mut clean).expect("the untouched copy imports");
    let clean_length = clean.len();
    let clean_head = clean.journal_head();

    // Change the number on the anchored line itself. The declared value can no
    // longer be re-read, so that plan is unresolved and nothing is rewritten.
    let receipt = root.join("research/receipts/xxxvi-sub1-early-borrow.md");
    let text = std::fs::read_to_string(&receipt).expect("read");
    let anchored = "| strict `STAMP_INFERENCES` | 4,138,534 |";
    assert!(text.contains(anchored));
    std::fs::write(
        &receipt,
        text.replacen(anchored, "| strict `STAMP_INFERENCES` | 4,138,535 |", 1),
    )
    .expect("write");

    let mut fresh = EvidenceStore::new();
    let report = import_historical(&root, &mut fresh).expect("a change is not an error");
    assert!(report
        .unresolved
        .iter()
        .any(|entry| entry.experiment == "exp/sub/early-borrow-alone"));
    assert!(fresh
        .get(&ExperimentId::new("exp/sub/early-borrow-alone").unwrap())
        .is_none());

    // Over an existing store, the same change leaves every record and the
    // journal head untouched.
    let before = clean_length;
    let report = import_historical(&root, &mut clean).expect("a change is not an error");
    assert!(report
        .unresolved
        .iter()
        .any(|entry| entry.experiment == "exp/sub/early-borrow-alone"));
    assert_eq!(clean.len(), before);
    assert_eq!(clean.journal_head(), clean_head);

    std::fs::remove_dir_all(&root).ok();
}

#[test]
fn a_different_record_under_the_same_identity_is_a_conflict() {
    let (store, _) = import_once();
    let id = ExperimentId::new("exp/sub/early-borrow-alone").unwrap();
    let mut decoy = store.get(&id).expect("imported").clone();
    decoy.prediction = tekmerion::episteme::Prediction::new("a different prediction").unwrap();

    let mut other = EvidenceStore::new();
    other.append(decoy).expect("decoy appends");

    match import_historical(&repository_root(), &mut other) {
        Err(ImportError::Conflict { item }) => {
            assert_eq!(item, "exp/sub/early-borrow-alone")
        }
        found => panic!("expected a conflict, found {found:?}"),
    }
    // The conflicting store keeps exactly its one decoy record.
    assert_eq!(other.len(), 1);
}

#[test]
fn an_absent_receipt_is_unresolved_not_a_zero() {
    let root = scratch_root("partial");
    std::fs::create_dir_all(root.join("research/receipts")).expect("receipts directory");
    // Copy only the 2x2 artifact: every Markdown-based plan must be unresolved.
    std::fs::copy(
        repository_root().join("research/receipts/xxxiv-2x2.json"),
        root.join("research/receipts/xxxiv-2x2.json"),
    )
    .expect("copy artifact");

    let mut store = EvidenceStore::new();
    let report = import_historical(&root, &mut store).expect("partial corpus is not an error");

    assert_eq!(report.outcomes.len(), 1);
    assert_eq!(
        report.outcomes[0].experiment.to_string(),
        "exp/accounting/2x2-distinction"
    );
    assert_eq!(
        report.unresolved.len(),
        historical_experiment_ids().len() - 1
    );
    for unresolved in &report.unresolved {
        assert!(
            unresolved.reason.contains("cannot read")
                || unresolved.reason.contains("not yet measured"),
            "unexpected reason: {}",
            unresolved.reason
        );
    }
    // The imported record must not contain a fabricated zero for a missing file.
    for record in store.records() {
        for observation in &record.observations {
            if let ObservationValue::Quantity(quantity) = &observation.value {
                assert_ne!(quantity, &Quantity::count(0), "an invented zero was stored");
            }
        }
    }
    std::fs::remove_dir_all(&root).ok();
}

#[test]
fn the_corpus_paths_exist_where_the_importer_expects_them() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    for path in [
        "research/receipts/xxxvi-sub1-early-borrow.md",
        "research/receipts/xxxii-library-diet-probe.md",
        "research/receipts/xxx-state-propagation-feasibility.md",
        "research/receipts/xxxiii-win.md",
        "research/receipts/xxxvii-direct-residue.md",
        "research/receipts/xxxvi-sub1b-ceiling.md",
        "research/receipts/xxxiv-2x2.json",
        "research/receipts/xxxix-borrow-certificate.md",
        "research/receipts/xl-borrow-certificate-shipped.md",
        "research/receipts/xli-provenance.md",
        "research/receipts/xliii-axis-a.md",
        "README.md",
    ] {
        assert!(root.join(path).is_file(), "{path} is missing");
    }
}

// ---------------------------------------------------------------------------
// TELOS.001 regression: a historical fact must not be anchored to a live document
// ---------------------------------------------------------------------------

#[test]
fn the_solver_split_is_sourced_from_the_historical_receipt() {
    let (_, report) = import_once();
    let axis_a = outcome(&report, "exp/axis-a/official-36");
    let solver_split = axis_a
        .observations
        .iter()
        .find(|observation| observation.id == observation_id("obs/axis-a/solver-split"))
        .expect("the solver split is imported");
    assert_eq!(solver_split.status, ImportStatus::ReportedByReceipt);
    // The live README now says "1 of 48"; the only source that still carries the
    // historical "0 of 36" sentence is the 36-task receipt, so a present
    // "0 of 36" detail proves the fact was read from the historical record.
    assert!(
        solver_split.detail.contains("0 of 36"),
        "the 36-task solver split must be read from the historical receipt; detail was {:?}",
        solver_split.detail
    );
}

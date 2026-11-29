//! EPI.00 tests: the typed evidence schema, its invariants, structural
//! derivation, exact quantities, archive integrity, the accounting product, the
//! append-only store, chronology and JSON round-trips.
//!
//! The fixture is the **subtraction history**, using only numbers that appear in
//! tracked receipts:
//!
//! * `research/receipts/xxxv-sub-breakdown.md` — close 832,726; 24 leaves (8/8/4/4);
//!   strict 4,138,534
//! * `research/receipts/xxxvi-sub1-early-borrow.md` — −167,922; characterisation
//!   258,897; strict 3,970,612; task-only 2,474,015
//! * `research/receipts/xxxvii-direct-residue.md` — task-only 938,444; +12 vs the
//!   SUB.1b ceiling
//! * `research/receipts/xxxvi-sub1b-ceiling.md` — ceiling task-only 938,432
//! * `research/receipts/xxxix-borrow-certificate.md` — 258,897 → 4,050
//! * `research/receipts/xl-borrow-certificate-shipped.md` — task-only 683,597;
//!   −254,847; block 4,050
//!
//! The savings 254,847 is **not** entered as a number: it is a difference of the
//! identified observations 938,444 and 683,597, and the store recomputes it.

use std::path::Path;

use tekmerion::episteme::{
    Accounting, Applicability, ArtifactDigest, BenchmarkId, Checkpoint, Chronology,
    DependencyCharging, Derivation, DerivationOp, EnvironmentId, EvaluationExposure, EvidenceKind,
    EvidenceStore, ExperimentId, ExperimentRecord, ExperimentVerdict, Hypothesis, HypothesisId,
    HypothesisStatus, JournalKind, Measurement, Mechanism, Observation, ObservationId,
    ObservationValue, PreRegistration, PreRegistrationId, Prediction, Preparation, Quantity,
    SchemaError, SimulationBackend, SnapshotId, SolverPolicy, StoreError,
    EVIDENCE_ENCODING_VERSION, EVIDENCE_SCHEMA_VERSION,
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

fn observation_id(text: &str) -> ObservationId {
    ObservationId::new(text).unwrap()
}

fn preregistration_id(text: &str) -> PreRegistrationId {
    PreRegistrationId::new(text).unwrap()
}

fn count(value: u64) -> ObservationValue {
    ObservationValue::quantity(Quantity::count(value)).unwrap()
}

fn strict() -> Accounting {
    Accounting::strict()
}

fn matched() -> Accounting {
    Accounting::matched_session()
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

fn direct_at(id: &str, value: u64, accounting: Accounting) -> Observation {
    Observation::new(
        observation_id(id),
        EvidenceKind::DirectMeasurement,
        receipt_source("xxxv-sub-breakdown.md", "fixture"),
        count(value),
        accounting,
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
        chronology: Chronology::Retrospective,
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

fn object_mut(value: &mut Json) -> &mut std::collections::BTreeMap<String, Json> {
    match value {
        Json::Obj(object) => object,
        _ => panic!("expected a JSON object"),
    }
}

fn array_mut(value: &mut Json) -> &mut Vec<Json> {
    match value {
        Json::Arr(items) => items,
        _ => panic!("expected a JSON array"),
    }
}

// ---------------------------------------------------------------------------
// Observation identity constants for the fixture
// ---------------------------------------------------------------------------

const OBS_SUB0_CLOSE: &str = "obs-sub0-close-832726";
const OBS_SUB0_LEAVES: &str = "obs-sub0-leaves-24";
const OBS_SUB0_STRICT: &str = "obs-sub0-strict-4138534";
const OBS_SUB1_STRICT: &str = "obs-sub1-strict-3970612";
const OBS_STRICT_DELTA: &str = "obs-sub1-strict-delta-167922";
const OBS_SUB1_BORROW_CHAR: &str = "obs-sub1-borrow-characterisation-258897";
const OBS_SUB1_TASK_ONLY: &str = "obs-sub1-task-only-2474015";
const OBS_DIRECT_RESIDUE: &str = "obs-direct-residue-938444";
const OBS_CERT_BLOCK: &str = "obs-borrow-cert-block-4050";
const OBS_CERT_BASELINE_BLOCK: &str = "obs-borrow-cert-baseline-block-258897";
const OBS_CERT_TASK_ONLY: &str = "obs-borrow-cert-task-only-683597";
const OBS_CERT_SAVINGS: &str = "obs-borrow-cert-savings-254847";
const OBS_CEILING: &str = "obs-sub1b-ceiling-938432";
const OBS_MARGIN: &str = "obs-residue-margin-12";
const OBS_RECONSTRUCTED: &str = "obs-residue-reconstructed-938444";

// ---------------------------------------------------------------------------
// Fixture: the subtraction history, with receipted numbers only
// ---------------------------------------------------------------------------

struct Fixture {
    store: EvidenceStore,
    h1: Hypothesis,
    h2: Hypothesis,
    prereg: PreRegistration,
    sub0: ExperimentId,
    sub1: ExperimentId,
    sub3: ExperimentId,
    sub4: ExperimentId,
    margin: ExperimentId,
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

    // The borrow certificate's target was written down before the shipped run.
    let prereg = PreRegistration::new(
        preregistration_id("pre-borrow-cert-block"),
        h2_id.clone(),
        "The two-sided borrow certificate shrinks the characterisation block from 258,897 to at most 4,050 inferences.",
        Some(Quantity::count(4050)),
        Some(receipt("xl-borrow-certificate-shipped.md")),
    )
    .unwrap();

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
            Quantity::ratio(3, 5).unwrap(),
        )
        .unwrap(),
        observations: vec![
            Observation::new(
                observation_id(OBS_SUB0_CLOSE),
                EvidenceKind::DirectMeasurement,
                receipt_source("xxxv-sub-breakdown.md", "2 bucket 14 per-leaf close"),
                count(832726),
                strict(),
                Some(receipt("xxxv-sub-breakdown.md")),
            )
            .unwrap(),
            Observation::new(
                observation_id(OBS_SUB0_LEAVES),
                EvidenceKind::DirectMeasurement,
                receipt_source("xxxv-sub-breakdown.md", "4 24 oracle leaves 8/8/4/4"),
                count(24),
                strict(),
                Some(receipt("xxxv-sub-breakdown.md")),
            )
            .unwrap(),
            Observation::new(
                observation_id(OBS_SUB0_STRICT),
                EvidenceKind::DirectMeasurement,
                receipt_source("xxxv-sub-breakdown.md", "1 STAMP_INFERENCES 4138534"),
                count(4138534),
                strict(),
                Some(receipt("xxxv-sub-breakdown.md")),
            )
            .unwrap(),
        ],
        verdict: ExperimentVerdict::Accepted,
        artifacts: vec![receipt("xxxv-sub-breakdown.md")],
        chronology: Chronology::Retrospective,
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
            Quantity::count(449653),
        )
        .unwrap(),
        observations: vec![
            Observation::derived(
                observation_id(OBS_STRICT_DELTA),
                receipt_source("xxxvi-sub1-early-borrow.md", "2 measured"),
                Derivation::new(
                    vec![
                        observation_id(OBS_SUB0_STRICT),
                        observation_id(OBS_SUB1_STRICT),
                    ],
                    DerivationOp::Difference,
                ),
                count(167922),
                strict(),
                Some(receipt("xxxvi-sub1-early-borrow.md")),
            )
            .unwrap(),
            Observation::new(
                observation_id(OBS_SUB1_STRICT),
                EvidenceKind::DirectMeasurement,
                receipt_source("xxxvi-sub1-early-borrow.md", "2 STAMP_INFERENCES 3970612"),
                count(3970612),
                strict(),
                Some(receipt("xxxvi-sub1-early-borrow.md")),
            )
            .unwrap(),
            Observation::new(
                observation_id(OBS_SUB1_BORROW_CHAR),
                EvidenceKind::DirectMeasurement,
                receipt_source(
                    "xxxvi-sub1-early-borrow.md",
                    "3 borrow characterisation cost",
                ),
                count(258897),
                strict(),
                Some(receipt("xxxvi-sub1-early-borrow.md")),
            )
            .unwrap(),
            Observation::new(
                observation_id(OBS_SUB1_TASK_ONLY),
                EvidenceKind::DirectMeasurement,
                receipt_source("xxxvi-sub1-early-borrow.md", "2 task-only after SUB.1"),
                count(2474015),
                matched(),
                Some(receipt("xxxvi-sub1-early-borrow.md")),
            )
            .unwrap(),
        ],
        verdict: ExperimentVerdict::HypothesisDisconfirmed,
        artifacts: vec![receipt("xxxvi-sub1-early-borrow.md")],
        chronology: Chronology::Retrospective,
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
            Quantity::count(1283174),
        )
        .unwrap(),
        observations: vec![Observation::new(
            observation_id(OBS_DIRECT_RESIDUE),
            EvidenceKind::DirectMeasurement,
            receipt_source("xxxvii-direct-residue.md", "2.1 MATCHED_RESULT task=938444"),
            count(938444),
            matched(),
            Some(receipt("xxxvii-direct-residue.md")),
        )
        .unwrap()],
        verdict: ExperimentVerdict::Accepted,
        artifacts: vec![receipt("xxxvii-direct-residue.md")],
        chronology: Chronology::Retrospective,
        supersedes: None,
    };

    let sub4_id = experiment_id("borrow-cert-shipped");
    let sub4 = ExperimentRecord {
        id: sub4_id.clone(),
        hypothesis: h2_id.clone(),
        parent: Some(sub3_id.clone()),
        baseline: snapshot_id("generated-task-only-938444"),
        candidate: snapshot_id("generated-task-only-683597"),
        environment: environment.clone(),
        benchmark: benchmark.clone(),
        prediction: Prediction::with_threshold(
            "The two-sided borrow certificate shrinks the characterisation block from 258,897 to at most 4,050.",
            Quantity::count(4050),
        )
        .unwrap(),
        observations: vec![
            Observation::new(
                observation_id(OBS_CERT_BLOCK),
                EvidenceKind::DirectMeasurement,
                receipt_source("xl-borrow-certificate-shipped.md", "2 block 07 bridge to 08 play"),
                count(4050),
                strict(),
                Some(receipt("xl-borrow-certificate-shipped.md")),
            )
            .unwrap(),
            Observation::new(
                observation_id(OBS_CERT_BASELINE_BLOCK),
                EvidenceKind::DirectMeasurement,
                receipt_source("xxxix-borrow-certificate.md", "1 baseline characterisation block"),
                count(258897),
                strict(),
                Some(receipt("xxxix-borrow-certificate.md")),
            )
            .unwrap(),
            Observation::new(
                observation_id(OBS_CERT_TASK_ONLY),
                EvidenceKind::DirectMeasurement,
                receipt_source("xl-borrow-certificate-shipped.md", "2 MATCHED_RESULT task=683597"),
                count(683597),
                matched(),
                Some(receipt("xl-borrow-certificate-shipped.md")),
            )
            .unwrap(),
            Observation::derived(
                observation_id(OBS_CERT_SAVINGS),
                receipt_source("xl-borrow-certificate-shipped.md", "2 task-only delta"),
                Derivation::new(
                    vec![
                        observation_id(OBS_DIRECT_RESIDUE),
                        observation_id(OBS_CERT_TASK_ONLY),
                    ],
                    DerivationOp::Difference,
                ),
                count(254847),
                matched(),
                Some(receipt("xl-borrow-certificate-shipped.md")),
            )
            .unwrap(),
        ],
        verdict: ExperimentVerdict::Accepted,
        artifacts: vec![receipt("xl-borrow-certificate-shipped.md")],
        chronology: Chronology::Preregistered(prereg.id.clone()),
        supersedes: Some(sub3_id.clone()),
    };

    // The residue +12 margin was measured against a ceiling, but the margin was
    // written down after the run. Its chronology is therefore retrospective.
    let margin_id = experiment_id("sub1b-residue-margin");
    let margin = ExperimentRecord {
        id: margin_id.clone(),
        hypothesis: h2_id,
        parent: Some(sub3_id.clone()),
        baseline: snapshot_id("sub1b-ceiling-task-only-938432"),
        candidate: snapshot_id("generated-task-only-938444"),
        environment,
        benchmark,
        prediction: Prediction::with_threshold(
            "The shipped residue close stays within +12 inferences of the SUB.1b ceiling.",
            Quantity::count(12),
        )
        .unwrap(),
        observations: vec![
            Observation::new(
                observation_id(OBS_CEILING),
                EvidenceKind::DirectMeasurement,
                receipt_source("xxxvi-sub1b-ceiling.md", "3 ceiling task-only 938432"),
                count(938432),
                matched(),
                Some(receipt("xxxvi-sub1b-ceiling.md")),
            )
            .unwrap(),
            Observation::derived(
                observation_id(OBS_MARGIN),
                receipt_source("xxxvii-direct-residue.md", "2.1 +12 vs the SUB.1b ceiling"),
                Derivation::new(
                    vec![
                        observation_id(OBS_DIRECT_RESIDUE),
                        observation_id(OBS_CEILING),
                    ],
                    DerivationOp::Difference,
                ),
                count(12),
                matched(),
                Some(receipt("xxxvi-sub1b-ceiling.md")),
            )
            .unwrap(),
            Observation::derived(
                observation_id(OBS_RECONSTRUCTED),
                receipt_source("xxxvii-direct-residue.md", "2.1 ceiling plus margin"),
                Derivation::new(
                    vec![observation_id(OBS_CEILING), observation_id(OBS_MARGIN)],
                    DerivationOp::Sum,
                ),
                count(938444),
                matched(),
                Some(receipt("xxxvi-sub1b-ceiling.md")),
            )
            .unwrap(),
        ],
        verdict: ExperimentVerdict::Accepted,
        artifacts: vec![receipt("xxxvi-sub1b-ceiling.md")],
        chronology: Chronology::Retrospective,
        supersedes: None,
    };

    let mut store = EvidenceStore::new();
    store.append_preregistration(prereg.clone()).unwrap();
    store.append(sub0).unwrap();
    store.append(sub1).unwrap();
    store.append(sub3).unwrap();
    store.supersede(&sub3_id, sub4).unwrap();
    store.append(margin).unwrap();

    Fixture {
        store,
        h1,
        h2,
        prereg,
        sub0: sub0_id,
        sub1: sub1_id,
        sub3: sub3_id,
        sub4: sub4_id,
        margin: margin_id,
    }
}

// ---------------------------------------------------------------------------
// Schema invariants
// ---------------------------------------------------------------------------

#[test]
fn an_observation_must_name_a_source() {
    let error = Observation::new(
        observation_id("obs-empty-source"),
        EvidenceKind::DirectMeasurement,
        "   ",
        count(1),
        strict(),
        None,
    )
    .unwrap_err();
    assert_eq!(error, SchemaError::EmptySource);
}

#[test]
fn derived_and_counterfactual_observations_must_carry_a_derivation() {
    let error = Observation::new(
        observation_id("obs-derived-no-derivation"),
        EvidenceKind::DerivedMeasurement,
        "research/receipts/xxxv-sub-breakdown.md",
        count(1),
        strict(),
        None,
    )
    .unwrap_err();
    assert_eq!(
        error,
        SchemaError::MissingDerivation {
            kind: EvidenceKind::DerivedMeasurement
        }
    );

    let error = Observation::new(
        observation_id("obs-counterfactual-no-derivation"),
        EvidenceKind::Counterfactual,
        "research/receipts/xxxv-sub-breakdown.md",
        count(1),
        strict(),
        None,
    )
    .unwrap_err();
    assert_eq!(
        error,
        SchemaError::MissingDerivation {
            kind: EvidenceKind::Counterfactual
        }
    );

    // A typed derivation is accepted, and the free-text `basis:` convention is
    // gone: the provenance is the input list, not a substring of the source.
    let derived = Observation::derived(
        observation_id("obs-derived-ok"),
        receipt_source("xxxvi-sub1-early-borrow.md", "2 measured"),
        Derivation::new(
            vec![
                observation_id(OBS_SUB0_STRICT),
                observation_id(OBS_SUB1_STRICT),
            ],
            DerivationOp::Difference,
        ),
        count(167922),
        strict(),
        None,
    )
    .unwrap();
    assert!(derived.derivation.is_some());
    assert!(!derived.source.contains("basis:"));

    let counterfactual = Observation::counterfactual(
        observation_id("obs-counterfactual-ok"),
        receipt_source("xxxv-sub-breakdown.md", "2 aggregate cache"),
        Derivation::new(Vec::new(), DerivationOp::External),
        count(470950),
        matched(),
        None,
    )
    .unwrap();
    assert!(counterfactual.derivation.is_some());

    // A non-derived kind may not smuggle a derivation in.
    let unexpected = Observation {
        id: observation_id("obs-direct-with-derivation"),
        kind: EvidenceKind::DirectMeasurement,
        source: receipt_source("xxxv-sub-breakdown.md", "fixture"),
        value: count(1),
        accounting: strict(),
        derivation: Some(Derivation::new(
            vec![observation_id("a"), observation_id("b")],
            DerivationOp::Difference,
        )),
        artifact: None,
    };
    assert_eq!(
        unexpected.validate().unwrap_err(),
        SchemaError::UnexpectedDerivation {
            kind: EvidenceKind::DirectMeasurement
        }
    );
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
    assert_eq!(fixture.store.len(), 5);

    let old = fixture.store.get(&fixture.sub3).unwrap();
    assert_eq!(old.candidate.as_str(), "generated-task-only-938444");
    assert!(old
        .observations
        .iter()
        .any(|observation| observation.value == count(938444)));

    let latest = fixture.store.latest(&fixture.sub3).unwrap();
    assert_eq!(latest.id, fixture.sub4);
    assert_eq!(latest.verdict, ExperimentVerdict::Accepted);
    assert!(latest
        .observations
        .iter()
        .any(|observation| observation.value == count(683597)));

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
        vec![
            fixture.sub3.clone(),
            fixture.sub4.clone(),
            fixture.margin.clone()
        ]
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
    assert_eq!(store.len(), 5);
}

#[test]
fn cycles_and_invalid_links_are_refused() {
    let fixture = fixture();
    let mut store = fixture.store.clone();

    // A self-supersede is a cycle and is refused before it enters the store.
    let self_cycle = minimal_record(
        experiment_id("self-cycle"),
        vec![direct_at("obs-self-cycle", 1, strict())],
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
        vec![direct_at("obs-unknown-target", 1, strict())],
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
        vec![direct_at("obs-fork", 1, strict())],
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
        vec![direct_at("obs-mismatch", 1, strict())],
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

    assert_eq!(store.len(), 5);
}

#[test]
fn negative_verdicts_keep_their_evidence() {
    let mut store = EvidenceStore::new();
    let record = minimal_record(
        experiment_id("timeout-with-evidence"),
        vec![direct_at("obs-timeout", 0, strict())],
        ExperimentVerdict::Timeout,
        None,
    );
    record.validate().unwrap();
    store.append(record).unwrap();

    let found = store.find_by_verdict(ExperimentVerdict::Timeout);
    assert_eq!(found.len(), 1);
    assert!(found[0].verdict.is_negative());
    assert_eq!(found[0].observations.len(), 1);
    assert_eq!(found[0].observations[0].value, count(0));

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
        vec![direct_at("obs-addressable", 832726, strict())],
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

    // Observation: SUB.0 measured the close bucket, the leaf count and the strict total.
    let observation_record = fixture.store.get(&fixture.sub0).unwrap();
    assert_eq!(observation_record.hypothesis, fixture.h1.id);
    assert!(observation_record
        .observations
        .iter()
        .any(|observation| observation.value == count(832726)));
    assert!(observation_record
        .observations
        .iter()
        .any(|observation| observation.value == count(24)));
    assert!(observation_record
        .observations
        .iter()
        .any(|observation| observation.value == count(4138534)));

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
        .any(|observation| observation.value == count(167922)));

    // New intervention: the direct-residue result, then the borrow certificate,
    // then the retrospective margin.
    let accepted = fixture.store.find_by_hypothesis(&fixture.h2.id);
    assert_eq!(accepted.len(), 3);
    assert_eq!(accepted[0].id, fixture.sub3);
    assert_eq!(accepted[1].id, fixture.sub4);
    assert_eq!(accepted[2].id, fixture.margin);
    assert!(accepted
        .iter()
        .all(|record| record.verdict == ExperimentVerdict::Accepted));

    // The characterisation cost 258,897 and fell to 4,050; savings are derived.
    let certificate = fixture.store.get(&fixture.sub4).unwrap();
    assert!(certificate
        .observations
        .iter()
        .any(|observation| observation.value == count(258897)));
    assert!(certificate
        .observations
        .iter()
        .any(|observation| observation.value == count(4050)));
    assert!(certificate
        .observations
        .iter()
        .any(|observation| observation.value == count(683597)));
    assert!(certificate
        .observations
        .iter()
        .any(|observation| observation.value == count(254847)));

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
        .any(|observation| observation.value == count(938444)));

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

    // Artifact queries reach the record that carries the receipt.
    let residue = receipt("xxxvii-direct-residue.md");
    assert_eq!(fixture.store.find_by_artifact(&residue).len(), 1);
    assert_eq!(fixture.store.find_by_artifact(&residue)[0].id, fixture.sub3);

    assert_eq!(fixture.store.len(), 5);
}

// ---------------------------------------------------------------------------
// Structural derivation and recalculation
// ---------------------------------------------------------------------------

#[test]
fn the_store_recalculates_a_derived_difference() {
    let fixture = fixture();

    // 938,444 - 683,597 = 254,847, recomputed from the identified inputs.
    let savings = observation_id(OBS_CERT_SAVINGS);
    assert_eq!(
        fixture.store.recalculate(&savings).unwrap(),
        Quantity::count(254847)
    );
    fixture.store.verify_derivation(&savings).unwrap();

    // The early-borrow delta is also structural, not a hand-entered number.
    let delta = observation_id(OBS_STRICT_DELTA);
    assert_eq!(
        fixture.store.recalculate(&delta).unwrap(),
        Quantity::count(167922)
    );
    fixture.store.verify_derivation(&delta).unwrap();

    // A wrong recorded value must fail even though it is structurally valid.
    let mut store = EvidenceStore::new();
    store
        .append(minimal_record(
            experiment_id("recalc-input-a"),
            vec![direct_at("recalc-a", 938444, matched())],
            ExperimentVerdict::Accepted,
            None,
        ))
        .unwrap();
    store
        .append(minimal_record(
            experiment_id("recalc-input-b"),
            vec![direct_at("recalc-b", 683597, matched())],
            ExperimentVerdict::Accepted,
            None,
        ))
        .unwrap();
    let wrong = Observation::derived(
        observation_id("recalc-wrong"),
        receipt_source("xl-borrow-certificate-shipped.md", "fixture"),
        Derivation::new(
            vec![observation_id("recalc-a"), observation_id("recalc-b")],
            DerivationOp::Difference,
        ),
        count(254846),
        matched(),
        None,
    )
    .unwrap();
    store
        .append(minimal_record(
            experiment_id("recalc-wrong-record"),
            vec![wrong],
            ExperimentVerdict::Accepted,
            None,
        ))
        .unwrap();
    assert!(matches!(
        store
            .verify_derivation(&observation_id("recalc-wrong"))
            .unwrap_err(),
        StoreError::DerivationMismatch { .. }
    ));

    // An approximate input is refused rather than silently rounded.
    let mut approximate = EvidenceStore::new();
    let approximate_observation = Observation::new(
        observation_id("recalc-approx"),
        EvidenceKind::DirectMeasurement,
        receipt_source("xxxv-sub-breakdown.md", "fixture"),
        ObservationValue::quantity(Quantity::approximate(1.5).unwrap()).unwrap(),
        matched(),
        None,
    )
    .unwrap();
    approximate
        .append(minimal_record(
            experiment_id("recalc-approx-a"),
            vec![approximate_observation],
            ExperimentVerdict::Accepted,
            None,
        ))
        .unwrap();
    let derived_from_approx = Observation::derived(
        observation_id("recalc-approx-difference"),
        receipt_source("xl-borrow-certificate-shipped.md", "fixture"),
        Derivation::new(
            vec![
                observation_id("recalc-approx"),
                observation_id("recalc-approx-missing"),
            ],
            DerivationOp::Difference,
        ),
        count(1),
        matched(),
        None,
    )
    .unwrap();
    approximate
        .append(minimal_record(
            experiment_id("recalc-approx-b"),
            vec![derived_from_approx],
            ExperimentVerdict::Accepted,
            None,
        ))
        .unwrap();
    assert!(matches!(
        approximate
            .recalculate(&observation_id("recalc-approx-difference"))
            .unwrap_err(),
        StoreError::ApproximateInput(_)
    ));

    // An External derivation is honestly reported as not recalculable, rather
    // than silently treated as verified.
    let mut external = EvidenceStore::new();
    let counterfactual = Observation::counterfactual(
        observation_id("recalc-external"),
        receipt_source("xxxv-sub-breakdown.md", "2 aggregate cache"),
        Derivation::new(Vec::new(), DerivationOp::External),
        count(470950),
        matched(),
        None,
    )
    .unwrap();
    external
        .append(minimal_record(
            experiment_id("recalc-external-record"),
            vec![counterfactual],
            ExperimentVerdict::Accepted,
            None,
        ))
        .unwrap();
    assert!(matches!(
        external
            .recalculate(&observation_id("recalc-external"))
            .unwrap_err(),
        StoreError::NotRecalculable("External")
    ));
}

#[test]
fn the_store_recalculates_a_derived_sum() {
    let fixture = fixture();

    // The shipped residue is the ceiling plus the +12 shape-check inferences.
    let reconstructed = observation_id(OBS_RECONSTRUCTED);
    assert_eq!(
        fixture.store.recalculate(&reconstructed).unwrap(),
        Quantity::count(938444)
    );
    fixture.store.verify_derivation(&reconstructed).unwrap();

    // The margin itself is the difference 938,444 - 938,432.
    assert_eq!(
        fixture
            .store
            .recalculate(&observation_id(OBS_MARGIN))
            .unwrap(),
        Quantity::count(12)
    );
}

// ---------------------------------------------------------------------------
// Exact quantities and the accounting product
// ---------------------------------------------------------------------------

#[test]
fn quantities_are_exact_and_round_trip() {
    let quantities = [
        Quantity::count(832726),
        Quantity::signed_count(-167922),
        Quantity::duration_ns(29_000_000_000),
        Quantity::bytes(4096),
        Quantity::ratio(3, 5).unwrap(),
        Quantity::approximate(0.5).unwrap(),
    ];
    for quantity in &quantities {
        assert_round_trip(quantity, |value| value.to_json(), Quantity::from_json);
    }

    // Ratios are exact and reduced; a zero denominator is refused.
    assert_eq!(
        Quantity::ratio(6, 10).unwrap(),
        Quantity::Ratio {
            numerator: 3,
            denominator: 5
        }
    );
    assert!(Quantity::ratio(1, 0).is_err());

    // Exactness is a property of the variant, not of the value.
    assert!(Quantity::count(5).is_exact());
    assert!(!Quantity::approximate(0.5).unwrap().is_exact());

    // The receipted subtraction difference is exact.
    assert_eq!(
        Quantity::difference(&Quantity::count(938444), &Quantity::count(683597)).unwrap(),
        Quantity::count(254847)
    );
    // A signed difference is representable.
    assert_eq!(
        Quantity::difference(&Quantity::count(3), &Quantity::count(5)).unwrap(),
        Quantity::signed_count(-2)
    );
}

#[test]
fn derivations_round_trip_and_enforce_their_arity() {
    let two = vec![observation_id("obs-a"), observation_id("obs-b")];
    let three = vec![
        observation_id("obs-a"),
        observation_id("obs-b"),
        observation_id("obs-c"),
    ];
    let derivations = [
        Derivation::new(two.clone(), DerivationOp::Difference),
        Derivation::new(two.clone(), DerivationOp::Sum),
        Derivation::new(two.clone(), DerivationOp::Product),
        Derivation::new(two, DerivationOp::Ratio),
        Derivation::new(three, DerivationOp::RatioOfDifference),
        Derivation::new(Vec::new(), DerivationOp::External),
    ];
    for derivation in &derivations {
        assert_round_trip(derivation, |value| value.to_json(), Derivation::from_json);
    }

    for operation in [
        DerivationOp::Difference,
        DerivationOp::Sum,
        DerivationOp::Product,
        DerivationOp::Ratio,
        DerivationOp::RatioOfDifference,
        DerivationOp::External,
    ] {
        assert_round_trip(&operation, |value| value.to_json(), DerivationOp::from_json);
    }

    assert!(
        Derivation::new(vec![observation_id("only-one")], DerivationOp::Difference)
            .validate()
            .is_err()
    );
    assert!(Derivation::new(
        vec![
            observation_id("a"),
            observation_id("b"),
            observation_id("c"),
            observation_id("d")
        ],
        DerivationOp::RatioOfDifference
    )
    .validate()
    .is_err());
}

#[test]
fn every_accounting_dimension_round_trips() {
    for preparation in [Preparation::Cold, Preparation::Amortised] {
        assert_round_trip(
            &preparation,
            |value| value.to_json(),
            Preparation::from_json,
        );
    }
    for backend in [SimulationBackend::Upstream, SimulationBackend::Tekmerion] {
        assert_round_trip(
            &backend,
            |value| value.to_json(),
            SimulationBackend::from_json,
        );
    }
    for charging in [
        DependencyCharging::FullClosure,
        DependencyCharging::Marginal,
    ] {
        assert_round_trip(
            &charging,
            |value| value.to_json(),
            DependencyCharging::from_json,
        );
    }
    for measurement in [Measurement::Construction, Measurement::Replay] {
        assert_round_trip(
            &measurement,
            |value| value.to_json(),
            Measurement::from_json,
        );
    }
    for exposure in [EvaluationExposure::InSample, EvaluationExposure::HeldOut] {
        assert_round_trip(
            &exposure,
            |value| value.to_json(),
            EvaluationExposure::from_json,
        );
    }
    for policy in [SolverPolicy::SolverFree, SolverPolicy::SolverAssisted] {
        assert_round_trip(&policy, |value| value.to_json(), SolverPolicy::from_json);
    }

    let products = [
        Accounting::strict(),
        Accounting::matched_session(),
        Accounting::new(
            Preparation::Cold,
            SimulationBackend::Upstream,
            DependencyCharging::Marginal,
            Measurement::Replay,
            EvaluationExposure::HeldOut,
            SolverPolicy::SolverAssisted,
        ),
    ];
    for product in &products {
        assert_round_trip(product, |value| value.to_json(), Accounting::from_json);
    }
}

// ---------------------------------------------------------------------------
// Chronology
// ---------------------------------------------------------------------------

#[test]
fn chronology_is_representable_and_checked() {
    let fixture = fixture();

    // The residue +12 margin is retrospective, and is visibly distinct.
    let margin = fixture.store.get(&fixture.margin).unwrap();
    assert_eq!(margin.chronology, Chronology::Retrospective);
    assert!(margin.chronology.is_retrospective());
    assert!(fixture
        .store
        .find_retrospective()
        .iter()
        .any(|record| record.id == fixture.margin));
    assert!(!fixture
        .store
        .find_retrospective()
        .iter()
        .any(|record| record.id == fixture.sub4));

    // The borrow certificate outcome references its pre-registration.
    let certificate = fixture.store.get(&fixture.sub4).unwrap();
    assert_eq!(
        certificate.chronology,
        Chronology::Preregistered(fixture.prereg.id.clone())
    );
    assert_eq!(
        fixture.store.find_by_preregistration(&fixture.prereg.id),
        vec![certificate]
    );
    assert_eq!(
        fixture.store.get_preregistration(&fixture.prereg.id),
        Some(&fixture.prereg)
    );

    // An outcome whose pre-registration cannot be established is refused.
    let mut store = EvidenceStore::new();
    let mut orphan = minimal_record(
        experiment_id("orphan-outcome"),
        vec![direct_at("obs-orphan", 1, strict())],
        ExperimentVerdict::Accepted,
        None,
    );
    orphan.chronology = Chronology::Preregistered(preregistration_id("pre-missing"));
    assert_eq!(
        store.append(orphan).unwrap_err(),
        StoreError::UnknownPreregistration("pre-missing".to_string())
    );
    assert!(store.is_empty());

    // Committing the pre-registration first makes the outcome admissible.
    let prereg = PreRegistration::new(
        preregistration_id("pre-orphan"),
        hypothesis_id("h-test"),
        "the outcome is at most one",
        Some(Quantity::count(1)),
        None,
    )
    .unwrap();
    store.append_preregistration(prereg.clone()).unwrap();
    let mut outcome = minimal_record(
        experiment_id("preregistered-outcome"),
        vec![direct_at("obs-preregistered", 1, strict())],
        ExperimentVerdict::Accepted,
        None,
    );
    outcome.chronology = Chronology::Preregistered(prereg.id.clone());
    store.append(outcome).unwrap();

    assert_round_trip(&prereg, |value| value.to_json(), PreRegistration::from_json);
    assert_round_trip(
        &Chronology::Retrospective,
        |value| value.to_json(),
        Chronology::from_json,
    );
    assert_round_trip(
        &Chronology::Preregistered(prereg.id),
        |value| value.to_json(),
        Chronology::from_json,
    );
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

    let observation = observation_id(OBS_CERT_SAVINGS);
    assert_round_trip(
        &observation,
        |value| value.to_json(),
        ObservationId::from_json,
    );

    let preregistration = preregistration_id("pre-borrow-cert-block");
    assert_round_trip(
        &preregistration,
        |value| value.to_json(),
        PreRegistrationId::from_json,
    );

    let digest = receipt("xxxv-sub-breakdown.md");
    assert_round_trip(&digest, |value| value.to_json(), ArtifactDigest::from_json);
}

#[test]
fn observation_and_prediction_round_trip() {
    let observation = Observation::derived(
        observation_id("obs-round-trip-difference"),
        receipt_source("xxxvi-sub1-early-borrow.md", "2 measured"),
        Derivation::new(
            vec![
                observation_id(OBS_SUB0_STRICT),
                observation_id(OBS_SUB1_STRICT),
            ],
            DerivationOp::Difference,
        ),
        count(167922),
        strict(),
        Some(receipt("xxxvi-sub1-early-borrow.md")),
    )
    .unwrap();
    assert_round_trip(
        &observation,
        |value| value.to_json(),
        Observation::from_json,
    );

    let text_observation = Observation::new(
        observation_id("obs-round-trip-theorem"),
        EvidenceKind::MathematicalTheorem,
        "tools/bridge.ml section 9d: SUB_CHAIN_FLAG",
        ObservationValue::text("A + E*bitval cf = B + S, S < E => cf <=> A < B").unwrap(),
        strict(),
        None,
    )
    .unwrap();
    assert_round_trip(
        &text_observation,
        |value| value.to_json(),
        Observation::from_json,
    );

    let prediction =
        Prediction::with_threshold("task-only < 1,283,174", Quantity::count(1283174)).unwrap();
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

    // The round-trip preserved supersession, pre-registration and the journal.
    assert_eq!(decoded.latest(&fixture.sub3).unwrap().id, fixture.sub4);
    assert!(decoded.get(&fixture.sub3).is_some());
    assert_eq!(
        decoded.get_preregistration(&fixture.prereg.id),
        Some(&fixture.prereg)
    );
    assert_eq!(decoded.journal().len(), fixture.store.journal().len());
    assert_eq!(decoded.journal_head(), fixture.store.journal_head());
    assert_eq!(decoded.checkpoint(), None);
    assert!(matches!(
        decoded.journal()[0].item,
        JournalKind::Preregistration(_)
    ));

    let checkpoint = Checkpoint::new(
        decoded.journal_head(),
        "git:test-anchor",
        receipt("xl-borrow-certificate-shipped.md"),
    )
    .unwrap();
    assert_round_trip(&checkpoint, |value| value.to_json(), Checkpoint::from_json);

    let mut sealed = decoded;
    sealed.set_checkpoint(checkpoint.clone()).unwrap();
    let sealed_text = encode(&sealed.to_json());
    let sealed_decoded = EvidenceStore::from_json(&parse(sealed_text.as_bytes()).unwrap()).unwrap();
    assert_eq!(sealed_decoded, sealed);
    assert_eq!(sealed_decoded.checkpoint(), Some(&checkpoint));
}

#[test]
fn decoding_refuses_an_invalid_observation() {
    // A derived measurement with no derivation must be refused on the way in as
    // well as on the way out.
    let json = parse(
        br#"{
            "id": "obs-invalid-derived",
            "kind": "DerivedMeasurement",
            "source": "research/receipts/xxxv-sub-breakdown.md",
            "value": {"unit": "Count", "value": "167922"},
            "accounting": {
                "preparation": "Cold",
                "simulation_backend": "Tekmerion",
                "dependency_charging": "FullClosure",
                "measurement": "Construction",
                "evaluation_exposure": "InSample",
                "solver_policy": "SolverFree"
            },
            "derivation": null,
            "artifact": null
        }"#,
    )
    .unwrap();
    assert_eq!(
        Observation::from_json(&json).unwrap_err(),
        SchemaError::MissingDerivation {
            kind: EvidenceKind::DerivedMeasurement
        }
    );

    let json = parse(
        br#"{
            "id": "obs-empty-source",
            "kind": "DirectMeasurement",
            "source": "",
            "value": {"unit": "Count", "value": "1"},
            "accounting": {
                "preparation": "Cold",
                "simulation_backend": "Tekmerion",
                "dependency_charging": "FullClosure",
                "measurement": "Construction",
                "evaluation_exposure": "InSample",
                "solver_policy": "SolverFree"
            },
            "derivation": null,
            "artifact": null
        }"#,
    )
    .unwrap();
    assert_eq!(
        Observation::from_json(&json).unwrap_err(),
        SchemaError::EmptySource
    );

    // A bare JSON number is not a quantity: accepting it would reintroduce the
    // silent float coercion the schema removed.
    let json = parse(
        br#"{
            "id": "obs-bare-number",
            "kind": "DirectMeasurement",
            "source": "research/receipts/xxxv-sub-breakdown.md",
            "value": 167922.0,
            "accounting": {
                "preparation": "Cold",
                "simulation_backend": "Tekmerion",
                "dependency_charging": "FullClosure",
                "measurement": "Construction",
                "evaluation_exposure": "InSample",
                "solver_policy": "SolverFree"
            },
            "derivation": null,
            "artifact": null
        }"#,
    )
    .unwrap();
    assert!(matches!(
        Observation::from_json(&json).unwrap_err(),
        SchemaError::BadJson(_)
    ));
}

// ---------------------------------------------------------------------------
// Archive integrity
// ---------------------------------------------------------------------------

#[test]
fn a_tampered_record_digest_is_refused_on_load() {
    let fixture = fixture();
    let mut json = fixture.store.to_json();
    {
        let records = array_mut(object_mut(&mut json).get_mut("records").unwrap());
        let first = object_mut(&mut records[0]);
        first.insert("digest".to_string(), Json::Str("0".repeat(64)));
    }
    assert!(matches!(
        EvidenceStore::from_json(&json).unwrap_err(),
        StoreError::DigestMismatch { .. }
    ));
}

#[test]
fn a_broken_journal_chain_is_refused_on_load() {
    let fixture = fixture();
    let mut json = fixture.store.to_json();
    {
        let journal = array_mut(object_mut(&mut json).get_mut("journal").unwrap());
        // Dropping the first link leaves a later entry whose `previous` no longer
        // chains from the start.
        journal.remove(0);
    }
    assert!(matches!(
        EvidenceStore::from_json(&json).unwrap_err(),
        StoreError::JournalMismatch { .. }
    ));
}

#[test]
fn a_tampered_journal_entry_digest_is_refused_on_load() {
    let fixture = fixture();
    let mut json = fixture.store.to_json();
    {
        let journal = array_mut(object_mut(&mut json).get_mut("journal").unwrap());
        let entry = object_mut(&mut journal[1]);
        entry.insert("entry_digest".to_string(), Json::Str("1".repeat(64)));
    }
    assert!(matches!(
        EvidenceStore::from_json(&json).unwrap_err(),
        StoreError::Schema(SchemaError::BadJson(_))
    ));
}

#[test]
fn a_checkpoint_must_bind_the_journal_head() {
    let fixture = fixture();

    // A checkpoint that anchors a different journal head is refused.
    let wrong = Checkpoint::new(
        ArtifactDigest::of_bytes(b"some other journal"),
        "git:wrong",
        receipt("xl-borrow-certificate-shipped.md"),
    )
    .unwrap();
    let mut store = fixture.store.clone();
    assert!(matches!(
        store.set_checkpoint(wrong).unwrap_err(),
        StoreError::CheckpointMismatch { .. }
    ));

    // The correct head is accepted.
    let checkpoint = Checkpoint::new(
        store.journal_head(),
        "git:test-anchor",
        receipt("xl-borrow-certificate-shipped.md"),
    )
    .unwrap();
    store.set_checkpoint(checkpoint.clone()).unwrap();
    assert_eq!(store.checkpoint(), Some(&checkpoint));

    // Tampering with the checkpoint's anchored digest is refused on load.
    let mut json = store.to_json();
    {
        let checkpoint_json = object_mut(object_mut(&mut json).get_mut("checkpoint").unwrap());
        checkpoint_json.insert("journal_digest".to_string(), Json::Str("2".repeat(64)));
    }
    assert!(matches!(
        EvidenceStore::from_json(&json).unwrap_err(),
        StoreError::CheckpointMismatch { .. }
    ));
}

#[test]
fn schema_and_encoding_versions_are_checked() {
    let fixture = fixture();

    let mut schema = fixture.store.to_json();
    object_mut(&mut schema).insert(
        "schema_version".to_string(),
        Json::Num(f64::from(EVIDENCE_SCHEMA_VERSION + 1)),
    );
    assert!(matches!(
        EvidenceStore::from_json(&schema).unwrap_err(),
        StoreError::UnsupportedSchemaVersion { .. }
    ));

    let mut encoding = fixture.store.to_json();
    object_mut(&mut encoding).insert(
        "encoding_version".to_string(),
        Json::Num(f64::from(EVIDENCE_ENCODING_VERSION + 1)),
    );
    assert!(matches!(
        EvidenceStore::from_json(&encoding).unwrap_err(),
        StoreError::UnsupportedEncodingVersion { .. }
    ));
}

#[test]
fn observation_ids_are_unique() {
    let mut store = EvidenceStore::new();
    store
        .append(minimal_record(
            experiment_id("duplicate-observation-a"),
            vec![direct_at("duplicate-observation", 1, strict())],
            ExperimentVerdict::Accepted,
            None,
        ))
        .unwrap();
    let second = minimal_record(
        experiment_id("duplicate-observation-b"),
        vec![direct_at("duplicate-observation", 2, strict())],
        ExperimentVerdict::Accepted,
        None,
    );
    assert_eq!(
        store.append(second).unwrap_err(),
        StoreError::DuplicateObservationId("duplicate-observation".to_string())
    );
}

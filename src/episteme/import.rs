//! EPI.01 — the deterministic historical importer.
//!
//! This turns the Markdown/JSON receipts already in `research/receipts/` into
//! typed [`ExperimentRecord`]s **without inventing anything**. It is research
//! infrastructure: it is not on the native verdict path and it may not touch the
//! kernel, the checker, the evaluator or sealed data.
//!
//! # Four import outcomes, never conflated
//!
//! Every observation records where it came from, and the prefix of that source
//! *is* the provenance class:
//!
//! | source prefix | [`ImportStatus`] | meaning |
//! |---|---|---|
//! | `artifact:` | `VerifiedAgainstArtifact` | a structured JSON receipt carries the number |
//! | `receipt:` | `ReportedByReceipt` | the Markdown receipt states it, at a checked anchor |
//! | (kind `DerivedMeasurement`) | `Reconstructed` | recomputed from identified observations |
//! | — | `Unresolved` | the anchor is missing; the record is **not** appended |
//!
//! A reported value is never upgraded to a verified one. A derived value is never
//! typed in: the importer computes it with [`Quantity::difference`],
//! [`Quantity::sum`] or [`Quantity::ratio_of`] from the identified inputs, and
//! refuses to import when the recomputation disagrees with the number the receipt
//! states. That is what catches an arithmetic slip in a receipt instead of
//! propagating it.
//!
//! # Determinism and idempotence
//!
//! Experiment and observation identities are fixed strings, and every artifact is
//! content-addressed over the *evidence* (the anchor, the pointer and the value
//! it carries), not over the whole file. Re-running the importer over an
//! unchanged corpus therefore rebuilds byte-identical records and appends
//! nothing. If a receipt's anchored number changes, the declared value can no
//! longer be re-read and that plan is reported **unresolved**: the stored record
//! is never silently rewritten. A store that already holds a *different* record
//! under the same identity is refused with [`ImportError::Conflict`], because a
//! correction must be an explicit supersession.
//!
//! # Order
//!
//! The corpus is ordered **negatives first**: the failures and disconfirmed
//! hypotheses are the most valuable initial assets, and a derived observation may
//! only reference observations that were declared before it.

use std::collections::BTreeMap;
use std::fmt;
use std::path::Path;

use crate::episteme::applicability::{Applicability, Mechanism};
use crate::episteme::chronology::Chronology;
use crate::episteme::evidence::{
    Accounting, ArtifactDigest, BenchmarkId, DependencyCharging, Derivation, DerivationOp,
    EnvironmentId, EvaluationExposure, EvidenceKind, ExperimentId, HypothesisId, Measurement,
    Observation, ObservationId, ObservationValue, Preparation, Quantity, SimulationBackend,
    SnapshotId, SolverPolicy,
};
use crate::episteme::experiment::{ExperimentRecord, ExperimentVerdict, Prediction};
use crate::episteme::provenance::{EvidenceStore, StoreError};
use crate::tools::json::{parse, Json};

/// The provenance class of one imported fact.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum ImportStatus {
    /// A structured receipt (JSON) carries the number; the importer re-read it.
    VerifiedAgainstArtifact,
    /// A Markdown receipt states the number at a checked anchor.
    ReportedByReceipt,
    /// Recomputed by the importer from identified observations.
    Reconstructed,
    /// The evidence could not be read; nothing was imported.
    Unresolved,
}

impl ImportStatus {
    /// The wire spelling.
    pub fn as_str(self) -> &'static str {
        match self {
            ImportStatus::VerifiedAgainstArtifact => "VerifiedAgainstArtifact",
            ImportStatus::ReportedByReceipt => "ReportedByReceipt",
            ImportStatus::Reconstructed => "Reconstructed",
            ImportStatus::Unresolved => "Unresolved",
        }
    }

    /// Recency rank; the record's status is the *weakest* of its observations.
    fn rank(self) -> u8 {
        match self {
            ImportStatus::VerifiedAgainstArtifact => 0,
            ImportStatus::ReportedByReceipt => 1,
            ImportStatus::Reconstructed => 2,
            ImportStatus::Unresolved => 3,
        }
    }

    /// The weaker (larger-rank) of two statuses.
    pub fn weakest(self, other: ImportStatus) -> ImportStatus {
        if self.rank() >= other.rank() {
            self
        } else {
            other
        }
    }

    /// The status implied by an observation's recorded provenance.
    pub fn of_observation(observation: &Observation) -> ImportStatus {
        if observation.kind == EvidenceKind::DerivedMeasurement {
            return ImportStatus::Reconstructed;
        }
        if observation.source.starts_with("artifact:") {
            ImportStatus::VerifiedAgainstArtifact
        } else if observation.source.starts_with("receipt:") {
            ImportStatus::ReportedByReceipt
        } else {
            // A stored observation whose provenance prefix is unknown is still a
            // recorded claim, never a measurement we made.
            ImportStatus::ReportedByReceipt
        }
    }
}

/// One observation as imported, with the status it was imported under.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ImportedObservation {
    /// The observation identity.
    pub id: ObservationId,
    /// Its provenance class.
    pub status: ImportStatus,
    /// The evidence it was read from (the verbatim receipt line, for example).
    pub detail: String,
}

/// One experiment record as imported.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ImportOutcome {
    /// The experiment identity.
    pub experiment: ExperimentId,
    /// The verdict the receipt supports.
    pub verdict: ExperimentVerdict,
    /// The record-level status: the weakest of its observations.
    pub status: ImportStatus,
    /// Every observation, in declaration order.
    pub observations: Vec<ImportedObservation>,
    /// Whether this call appended the record (false on a repeat import).
    pub appended: bool,
}

/// A record that could not be imported, and why. It is **not** in the store.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UnresolvedImport {
    /// The experiment identity the corpus declares for it.
    pub experiment: String,
    /// Why it could not be read.
    pub reason: String,
}

/// The result of one import pass.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ImportReport {
    /// Records that were built (appended, or already present and identical).
    pub outcomes: Vec<ImportOutcome>,
    /// Declared records whose evidence could not be read.
    pub unresolved: Vec<UnresolvedImport>,
    /// How many mechanisms the corpus declares.
    pub mechanisms_total: usize,
    /// How many of them this pass appended.
    pub mechanisms_appended: usize,
}

impl ImportReport {
    /// How many records this call appended.
    pub fn appended(&self) -> usize {
        self.outcomes
            .iter()
            .filter(|outcome| outcome.appended)
            .count()
    }

    /// How many outcomes carry a given status.
    pub fn count(&self, status: ImportStatus) -> usize {
        self.outcomes
            .iter()
            .filter(|outcome| outcome.status == status)
            .count()
    }

    /// Whether this pass appended nothing while still finding records. Declared
    /// experiments whose evidence is absent are reported in
    /// [`unresolved`](Self::unresolved) and are not a change to the store, so they
    /// do not make a pass non-idempotent.
    pub fn is_noop(&self) -> bool {
        self.appended() == 0 && self.mechanisms_appended == 0 && !self.outcomes.is_empty()
    }

    /// The appended outcomes, in order.
    pub fn appended_outcomes(&self) -> impl Iterator<Item = &ImportOutcome> {
        self.outcomes.iter().filter(|outcome| outcome.appended)
    }
}

/// A refusal: a changed receipt, or the store rejecting a record.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ImportError {
    /// An item with this identity is already stored, with different content.
    Conflict {
        /// The experiment or mechanism identity.
        item: String,
    },
    /// The store refused the record (schema or referential integrity).
    Store(String),
}

impl fmt::Display for ImportError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ImportError::Conflict { item } => write!(
                f,
                "{item} is already stored with different content; a correction \
                 must be a new record that supersedes it, not a silent rewrite"
            ),
            ImportError::Store(detail) => write!(f, "the store refused the import: {detail}"),
        }
    }
}

impl std::error::Error for ImportError {}

impl From<StoreError> for ImportError {
    fn from(error: StoreError) -> Self {
        ImportError::Store(error.to_string())
    }
}

// ---------------------------------------------------------------------------
// Accounting helpers (the six independent dimensions, not one enum)
// ---------------------------------------------------------------------------

fn human_baseline() -> Accounting {
    Accounting::new(
        Preparation::Cold,
        SimulationBackend::Upstream,
        DependencyCharging::Marginal,
        Measurement::Construction,
        EvaluationExposure::InSample,
        SolverPolicy::SolverFree,
    )
}

/// The official evaluator run: upstream simulator, task margin only, and part of
/// the surface closed with the benchmark's SAT solver.
fn official_run() -> Accounting {
    Accounting::new(
        Preparation::Cold,
        SimulationBackend::Upstream,
        DependencyCharging::Marginal,
        Measurement::Construction,
        EvaluationExposure::InSample,
        SolverPolicy::SolverAssisted,
    )
}

/// The human proof's own arithmetic, charged in full: the per-call segments sum
/// to the whole proof.
fn human_full() -> Accounting {
    Accounting::new(
        Preparation::Cold,
        SimulationBackend::Upstream,
        DependencyCharging::FullClosure,
        Measurement::Construction,
        EvaluationExposure::InSample,
        SolverPolicy::SolverFree,
    )
}

fn tek_matched() -> Accounting {
    Accounting::matched_session()
}

fn tek_strict() -> Accounting {
    Accounting::strict()
}

// ---------------------------------------------------------------------------
// Corpus constants
// ---------------------------------------------------------------------------

const ENVIRONMENT: &str = "env/hol-light-d30e823+s2n-bignum-5e0fc782";
const BENCH_ADD: &str = "benchmark/arm.bignum_add_p25519";
const BENCH_SUB: &str = "benchmark/arm.bignum_sub_p25519";
const BENCH_NEG: &str = "benchmark/arm.bignum_neg_p25519";
const BENCH_AXIS_A: &str = "benchmark/s2n-bignum-bench-v1.1-functional-correctness";

const R_SUB1: &str = "research/receipts/xxxvi-sub1-early-borrow.md";
const R_DIET: &str = "research/receipts/xxxii-library-diet-probe.md";
const R_STATE: &str = "research/receipts/xxx-state-propagation-feasibility.md";
const R_WIN: &str = "research/receipts/xxxiii-win.md";
const R_RESIDUE: &str = "research/receipts/xxxvii-direct-residue.md";
const R_CEILING: &str = "research/receipts/xxxvi-sub1b-ceiling.md";
const R_2X2: &str = "research/receipts/xxxiv-2x2.json";
const R_PROBE: &str = "research/receipts/xxxix-borrow-certificate.md";
const R_SHIPPED: &str = "research/receipts/xl-borrow-certificate-shipped.md";
const R_PROVENANCE: &str = "research/receipts/xli-provenance.md";
const R_AXIS_A: &str = "research/receipts/xliii-axis-a.md";

// ---------------------------------------------------------------------------
// Small helpers
// ---------------------------------------------------------------------------

type Available = BTreeMap<ObservationId, Quantity>;
type Plan = fn(&Path, &Available) -> Result<ExperimentRecord, String>;

fn msg<E: fmt::Display>(error: E) -> String {
    error.to_string()
}

fn oid(text: &str) -> Result<ObservationId, String> {
    ObservationId::new(text).map_err(msg)
}

fn count(value: u64) -> Result<ObservationValue, String> {
    ObservationValue::quantity(Quantity::count(value)).map_err(msg)
}

/// Format an integer with thousands separators, as the receipts do.
fn thousands(value: u64) -> String {
    let digits = value.to_string();
    let mut out = String::with_capacity(digits.len() + digits.len() / 3);
    for (index, character) in digits.chars().enumerate() {
        if index > 0 && (digits.len() - index) % 3 == 0 {
            out.push(',');
        }
        out.push(character);
    }
    out
}

fn read_bytes(root: &Path, relative: &str) -> Result<Vec<u8>, String> {
    let path = root.join(relative);
    std::fs::read(&path).map_err(|error| format!("cannot read {}: {error}", path.display()))
}

/// The content address of the *evidence*: the file, the anchor, and the value it
/// carries. A cosmetic edit elsewhere in the receipt does not move it; a changed
/// number does.
fn evidence_digest(relative: &str, anchor: &str, value: u64) -> ArtifactDigest {
    ArtifactDigest::of_bytes(format!("{relative}#{anchor}={value}").as_bytes())
}

/// The unique line of `relative` that contains `anchor`. Refuses ambiguity:
/// if several lines contain the anchor, the evidence is ambiguous and must not
/// be silently resolved to the first match.
fn anchor_line<'a>(text: &'a str, relative: &str, anchor: &str) -> Result<&'a str, String> {
    let mut matches = text.lines().filter(|line| line.contains(anchor));
    let first = matches
        .next()
        .ok_or_else(|| format!("anchor not found in {relative}: {anchor:?}"))?;
    if matches.next().is_some() {
        return Err(format!(
            "anchor is ambiguous in {relative} (more than one line contains it): {anchor:?}"
        ));
    }
    Ok(first)
}

fn line_states(line: &str, relative: &str, anchor: &str, expected: u64) -> Result<(), String> {
    let spaced = thousands(expected);
    if line.contains(&spaced) || line.contains(&expected.to_string()) {
        Ok(())
    } else {
        Err(format!(
            "{relative} does not state {spaced} at anchor {anchor:?}: {}",
            line.trim()
        ))
    }
}

/// Read a Markdown receipt at an anchor and record the stated number.
fn receipt_count(
    root: &Path,
    id: ObservationId,
    relative: &str,
    anchor: &str,
    expected: u64,
    accounting: Accounting,
) -> Result<Observation, String> {
    let bytes = read_bytes(root, relative)?;
    let text = String::from_utf8(bytes).map_err(|_| format!("{relative} is not UTF-8"))?;
    let line = anchor_line(&text, relative, anchor)?;
    line_states(line, relative, anchor, expected)?;
    let artifact = Some(evidence_digest(relative, anchor, expected));
    Observation::new(
        id,
        EvidenceKind::DirectMeasurement,
        format!("receipt:{relative}#{anchor}"),
        count(expected)?,
        accounting,
        artifact,
    )
    .map_err(msg)
}

/// Read a Markdown receipt at an anchor and record its text (no number).
fn receipt_text(
    root: &Path,
    id: ObservationId,
    relative: &str,
    anchor: &str,
    accounting: Accounting,
) -> Result<Observation, String> {
    let bytes = read_bytes(root, relative)?;
    let text = String::from_utf8(bytes).map_err(|_| format!("{relative} is not UTF-8"))?;
    let line = anchor_line(&text, relative, anchor)?.trim().to_string();
    let artifact = Some(ArtifactDigest::of_bytes(
        format!("{relative}#{anchor}={line}").as_bytes(),
    ));
    Observation::new(
        id,
        EvidenceKind::DiagnosticHypothesis,
        format!("receipt:{relative}#{anchor}"),
        ObservationValue::text(line).map_err(msg)?,
        accounting,
        artifact,
    )
    .map_err(msg)
}

/// Resolve a dotted pointer (`cells.neg.human_original_simulator`, `phases.0`) in
/// a JSON value.
fn select<'a>(value: &'a Json, pointer: &str) -> Option<&'a Json> {
    let mut current = value;
    for segment in pointer.split('.') {
        current = match current {
            Json::Obj(map) => map.get(segment)?,
            Json::Arr(items) => items.get(segment.parse::<usize>().ok()?)?,
            _ => return None,
        };
    }
    Some(current)
}

/// An exact non-negative integer from JSON. Refuses a fractional or too-large
/// number rather than rounding it.
fn json_u64(value: &Json) -> Option<u64> {
    match value {
        Json::Num(number)
            if number.is_finite()
                && *number >= 0.0
                && number.fract() == 0.0
                && *number <= 9_007_199_254_740_992.0 =>
        {
            Some(*number as u64)
        }
        _ => None,
    }
}

/// Read a structured artifact at a pointer and record the number it carries.
fn artifact_count(
    root: &Path,
    id: ObservationId,
    relative: &str,
    pointer: &str,
    expected: u64,
    accounting: Accounting,
) -> Result<Observation, String> {
    let bytes = read_bytes(root, relative)?;
    let value = parse(&bytes).map_err(|error| format!("{relative} is not JSON: {error}"))?;
    let node = select(&value, pointer)
        .ok_or_else(|| format!("pointer {pointer:?} is absent from {relative}"))?;
    let found = json_u64(node)
        .ok_or_else(|| format!("{relative}#{pointer} is not an exact integer: {node:?}"))?;
    if found != expected {
        return Err(format!("{relative}#{pointer} is {found}, not {expected}"));
    }
    let artifact = Some(evidence_digest(relative, pointer, expected));
    Observation::new(
        id,
        EvidenceKind::DirectMeasurement,
        format!("artifact:{relative}#{pointer}"),
        count(expected)?,
        accounting,
        artifact,
    )
    .map_err(msg)
}

fn lookup(available: &Available, id: &str) -> Result<Quantity, String> {
    let id = oid(id)?;
    available
        .get(&id)
        .cloned()
        .ok_or_else(|| format!("derivation input {id} was not imported before this record"))
}

fn remember(available: &mut Available, observation: &Observation) {
    if let ObservationValue::Quantity(quantity) = &observation.value {
        available.insert(observation.id.clone(), quantity.clone());
    }
}

fn quantity_u64(quantity: &Quantity) -> Option<u64> {
    match quantity.exact_rational() {
        Some((numerator, 1)) if numerator >= 0 && numerator <= i128::from(u64::MAX) => {
            Some(numerator as u64)
        }
        _ => None,
    }
}

fn check_recomputed(
    id: &ObservationId,
    recomputed: &Quantity,
    expected: u64,
) -> Result<(), String> {
    match quantity_u64(recomputed) {
        Some(found) if found == expected => Ok(()),
        _ => Err(format!(
            "recomputation for {id} is {recomputed:?}, but the corpus says {expected}"
        )),
    }
}

fn derived_difference(
    available: &Available,
    id: ObservationId,
    left: &str,
    right: &str,
    expected: u64,
    accounting: Accounting,
    source: String,
) -> Result<Observation, String> {
    let left_value = lookup(available, left)?;
    let right_value = lookup(available, right)?;
    let recomputed = Quantity::difference(&left_value, &right_value).map_err(msg)?;
    check_recomputed(&id, &recomputed, expected)?;
    let derivation = Derivation::new(vec![oid(left)?, oid(right)?], DerivationOp::Difference);
    Observation::derived(
        id,
        source,
        derivation,
        ObservationValue::quantity(recomputed).map_err(msg)?,
        accounting,
        None,
    )
    .map_err(msg)
}

fn derived_sum(
    available: &Available,
    id: ObservationId,
    inputs: &[&str],
    expected: u64,
    accounting: Accounting,
    source: String,
) -> Result<Observation, String> {
    let mut values = Vec::with_capacity(inputs.len());
    let mut ids = Vec::with_capacity(inputs.len());
    for input in inputs {
        values.push(lookup(available, input)?);
        ids.push(oid(input)?);
    }
    let recomputed = Quantity::sum(&values).map_err(msg)?;
    check_recomputed(&id, &recomputed, expected)?;
    Observation::derived(
        id,
        source,
        Derivation::new(ids, DerivationOp::Sum),
        ObservationValue::quantity(recomputed).map_err(msg)?,
        accounting,
        None,
    )
    .map_err(msg)
}

fn derived_ratio(
    available: &Available,
    id: ObservationId,
    numerator: &str,
    denominator: &str,
    expected: (u64, u64),
    accounting: Accounting,
    source: String,
) -> Result<Observation, String> {
    let numerator_value = lookup(available, numerator)?;
    let denominator_value = lookup(available, denominator)?;
    let recomputed = Quantity::ratio_of(&numerator_value, &denominator_value).map_err(msg)?;
    let wanted = Quantity::ratio(expected.0, expected.1).map_err(msg)?;
    if recomputed.exact_rational() != wanted.exact_rational() {
        return Err(format!(
            "recomputation for {id} is {recomputed:?}, but the corpus says {expected:?}"
        ));
    }
    Observation::derived(
        id,
        source,
        Derivation::new(
            vec![oid(numerator)?, oid(denominator)?],
            DerivationOp::Ratio,
        ),
        ObservationValue::quantity(recomputed).map_err(msg)?,
        accounting,
        None,
    )
    .map_err(msg)
}

/// An externally sourced counterfactual (a ceiling that was not a deliverable).
fn counterfactual(
    root: &Path,
    id: ObservationId,
    relative: &str,
    anchor: &str,
    expected: u64,
    accounting: Accounting,
) -> Result<Observation, String> {
    let bytes = read_bytes(root, relative)?;
    let text = String::from_utf8(bytes).map_err(|_| format!("{relative} is not UTF-8"))?;
    let line = anchor_line(&text, relative, anchor)?;
    line_states(line, relative, anchor, expected)?;
    let artifact = Some(evidence_digest(relative, anchor, expected));
    Observation::counterfactual(
        id,
        format!("receipt:{relative}#{anchor}"),
        Derivation::new(Vec::new(), DerivationOp::External),
        count(expected)?,
        accounting,
        artifact,
    )
    .map_err(msg)
}

struct Spec {
    id: &'static str,
    hypothesis: &'static str,
    prediction: &'static str,
    baseline: &'static str,
    candidate: &'static str,
    benchmark: &'static str,
    verdict: ExperimentVerdict,
}

fn record(spec: &Spec, observations: Vec<Observation>) -> Result<ExperimentRecord, String> {
    let mut artifacts: Vec<ArtifactDigest> = Vec::new();
    for observation in &observations {
        if let Some(artifact) = &observation.artifact {
            if !artifacts.contains(artifact) {
                artifacts.push(artifact.clone());
            }
        }
    }
    let record = ExperimentRecord {
        id: ExperimentId::new(spec.id).map_err(msg)?,
        hypothesis: HypothesisId::new(spec.hypothesis).map_err(msg)?,
        parent: None,
        baseline: SnapshotId::new(spec.baseline).map_err(msg)?,
        candidate: SnapshotId::new(spec.candidate).map_err(msg)?,
        environment: EnvironmentId::new(ENVIRONMENT).map_err(msg)?,
        benchmark: BenchmarkId::new(spec.benchmark).map_err(msg)?,
        prediction: Prediction::new(spec.prediction).map_err(msg)?,
        observations,
        verdict: spec.verdict,
        artifacts,
        chronology: Chronology::Retrospective,
        supersedes: None,
    };
    record.validate().map_err(msg)?;
    Ok(record)
}

// ---------------------------------------------------------------------------
// Negatives first
// ---------------------------------------------------------------------------

/// SUB.1: the early borrow fact alone. It is a genuine saving and a disconfirmed
/// hypothesis at the same time: the path still runs.
fn plan_early_borrow(root: &Path, available: &Available) -> Result<ExperimentRecord, String> {
    let mut local = available.clone();
    let anchor = "| strict `STAMP_INFERENCES` | 4,138,534";

    let before = receipt_count(
        root,
        oid("obs/sub/early-borrow/strict-before")?,
        R_SUB1,
        anchor,
        4_138_534,
        tek_strict(),
    )?;
    let after = receipt_count(
        root,
        oid("obs/sub/early-borrow/strict-after")?,
        R_SUB1,
        anchor,
        3_970_612,
        tek_strict(),
    )?;
    let task_after = receipt_count(
        root,
        oid("obs/sub/early-borrow/task-only-after")?,
        R_SUB1,
        "| task-only (strict ",
        2_474_015,
        tek_matched(),
    )?;
    remember(&mut local, &before);
    remember(&mut local, &after);
    remember(&mut local, &task_after);

    let saving_anchor = "| **total** | **4,138,534** |";
    let bytes = read_bytes(root, R_SUB1)?;
    let text = String::from_utf8(bytes).map_err(|_| format!("{R_SUB1} is not UTF-8"))?;
    let line = anchor_line(&text, R_SUB1, saving_anchor)?;
    line_states(line, R_SUB1, saving_anchor, 167_922)?;

    let saving = derived_difference(
        &local,
        oid("obs/sub/early-borrow/strict-saving")?,
        "obs/sub/early-borrow/strict-before",
        "obs/sub/early-borrow/strict-after",
        167_922,
        tek_strict(),
        format!("derivation:{R_SUB1}#reconciled"),
    )?;

    record(
        &Spec {
            id: "exp/sub/early-borrow-alone",
            hypothesis: "hyp/sub-structural-replacement",
            prediction: "replacing the general arithmetic path with an early borrow \
                         characterisation alone removes the 24 oracle leaves and saves more \
                         than 167,922 strict inferences",
            baseline: "snapshot/sub-general-0.3.0",
            candidate: "snapshot/sub1-early-borrow",
            benchmark: BENCH_SUB,
            verdict: ExperimentVerdict::HypothesisDisconfirmed,
        },
        vec![before, after, task_after, saving],
    )
}

/// XXXII: the library diet. Removing unreachable host code does not move strict
/// cost into a win, because L7 is shared and the margin is tiny.
fn plan_library_diet(root: &Path, available: &Available) -> Result<ExperimentRecord, String> {
    let mut local = available.clone();
    let add_anchor = "| add | 1,844,583 | 1,848,494 |";
    let sub_anchor = "| sub | 2,641,937 | 1,283,174 |";

    let add_task = receipt_count(
        root,
        oid("obs/l7/add/task-only")?,
        R_DIET,
        add_anchor,
        1_844_583,
        tek_matched(),
    )?;
    let add_human = receipt_count(
        root,
        oid("obs/l7/add/human")?,
        R_DIET,
        add_anchor,
        1_848_494,
        human_baseline(),
    )?;
    let sub_task = receipt_count(
        root,
        oid("obs/l7/sub/task-only")?,
        R_DIET,
        sub_anchor,
        2_641_937,
        tek_matched(),
    )?;
    let sub_human = receipt_count(
        root,
        oid("obs/l7/sub/human")?,
        R_DIET,
        sub_anchor,
        1_283_174,
        human_baseline(),
    )?;
    let sat = receipt_text(
        root,
        oid("obs/l7/sat-route")?,
        R_DIET,
        "Deleting the SAT route removes ~0",
        tek_strict(),
    )?;
    for observation in [&add_task, &add_human, &sub_task, &sub_human, &sat] {
        remember(&mut local, observation);
    }

    record(
        &Spec {
            id: "exp/l7/library-diet",
            hypothesis: "hyp/l7-closure-diet",
            prediction: "removing unreachable support-library code makes a \
                         closure-charged strict win possible for at least one measured task",
            baseline: "snapshot/full-support-library",
            candidate: "snapshot/reduced-support-library-probe",
            benchmark: BENCH_SUB,
            verdict: ExperimentVerdict::HypothesisDisconfirmed,
        },
        vec![add_task, add_human, sub_task, sub_human, sat],
    )
}

/// XXX: deferring the MAYCHANGE canonicalisation is sound and a net loss. This is
/// the canonical example of a local saving that costs more at finalisation.
fn plan_deferred_frame(root: &Path, available: &Available) -> Result<ExperimentRecord, String> {
    let mut local = available.clone();
    let total_anchor = "total **2,380,410";
    let final_anchor = "`ENSURES_FINAL_STATE_TAC` 142,511";

    let before = receipt_count(
        root,
        oid("obs/frame/deferred/total-before")?,
        R_STATE,
        total_anchor,
        2_380_410,
        tek_strict(),
    )?;
    let after = receipt_count(
        root,
        oid("obs/frame/deferred/total-after")?,
        R_STATE,
        total_anchor,
        2_457_097,
        tek_strict(),
    )?;
    let final_before = receipt_count(
        root,
        oid("obs/frame/deferred/finalise-before")?,
        R_STATE,
        final_anchor,
        142_511,
        tek_strict(),
    )?;
    let final_after = receipt_count(
        root,
        oid("obs/frame/deferred/finalise-after")?,
        R_STATE,
        final_anchor,
        409_555,
        tek_strict(),
    )?;
    for observation in [&before, &after, &final_before, &final_after] {
        remember(&mut local, observation);
    }

    let delta = derived_difference(
        &local,
        oid("obs/frame/deferred/total-delta")?,
        "obs/frame/deferred/total-after",
        "obs/frame/deferred/total-before",
        76_687,
        tek_strict(),
        format!("derivation:{R_STATE}#deferred-total"),
    )?;
    let finalisation = derived_difference(
        &local,
        oid("obs/frame/deferred/finalise-delta")?,
        "obs/frame/deferred/finalise-after",
        "obs/frame/deferred/finalise-before",
        267_044,
        tek_strict(),
        format!("derivation:{R_STATE}#deferred-finalise"),
    )?;

    record(
        &Spec {
            id: "exp/frame/deferred-merge",
            hypothesis: "hyp/frame-merge-deferral",
            prediction: "deferring MAYCHANGE canonicalisation to one final pass reduces \
                         total inference cost",
            baseline: "snapshot/per-write-frame-absorption",
            candidate: "snapshot/deferred-single-merge",
            benchmark: BENCH_NEG,
            verdict: ExperimentVerdict::Regression,
        },
        vec![
            before,
            after,
            delta,
            final_before,
            final_after,
            finalisation,
        ],
    )
}

/// XXXIII: the straight-line guard refused the trailing `ret`, so liveness was
/// silently off. A recogniser that is too strict is a regression with no error.
fn plan_trailing_ret(root: &Path, available: &Available) -> Result<ExperimentRecord, String> {
    let mut local = available.clone();
    let guard = receipt_text(
        root,
        oid("obs/liveness/trailing-ret/guard")?,
        R_WIN,
        "originally refused *any* control-flow mnemonic",
        tek_strict(),
    )?;
    let before = receipt_count(
        root,
        oid("obs/liveness/add/before")?,
        R_WIN,
        "| add | 3,749,057 | 3,476,188 |",
        3_476_188,
        tek_strict(),
    )?;
    let after = receipt_count(
        root,
        oid("obs/liveness/add/after")?,
        R_WIN,
        "| add | 3,749,057 | 3,476,188 |",
        3_341_180,
        tek_strict(),
    )?;
    for observation in [&guard, &before, &after] {
        remember(&mut local, observation);
    }
    let saving = derived_difference(
        &local,
        oid("obs/liveness/add/saving")?,
        "obs/liveness/add/before",
        "obs/liveness/add/after",
        135_008,
        tek_strict(),
        format!("derivation:{R_WIN}#liveness-restored"),
    )?;

    record(
        &Spec {
            id: "exp/liveness/trailing-ret",
            hypothesis: "hyp/liveness-static-guard",
            prediction: "the static liveness guard fires on every straight-line routine",
            baseline: "snapshot/liveness-recogniser-refusing-ret",
            candidate: "snapshot/liveness-recogniser-allowing-one-trailing-ret",
            benchmark: BENCH_ADD,
            verdict: ExperimentVerdict::Regression,
        },
        vec![guard, before, after, saving],
    )
}

/// XXXVII: the p384/p521 ALG fallback crashes are route-specific, not
/// mathematical. The official evaluator returns `OK` for both.
fn plan_fallback_crash(root: &Path, available: &Available) -> Result<ExperimentRecord, String> {
    let mut local = available.clone();
    let p384 = receipt_text(
        root,
        oid("obs/fallback/p384")?,
        R_RESIDUE,
        "| `sub_p384` | rejected |",
        tek_strict(),
    )?;
    let p521 = receipt_text(
        root,
        oid("obs/fallback/p521")?,
        R_RESIDUE,
        "| `sub_p521` | rejected |",
        tek_strict(),
    )?;
    let official = receipt_text(
        root,
        oid("obs/fallback/official-ok")?,
        R_AXIS_A,
        "**No p384/p521 crash on this route.**",
        official_run(),
    )?;
    for observation in [&p384, &p521, &official] {
        remember(&mut local, observation);
    }

    record(
        &Spec {
            id: "exp/fallback/p384-p521-crash",
            hypothesis: "hyp/fallback-crash-is-mathematical",
            prediction: "the p384/p521 failures are unprovable obligations rather than a \
                         resource failure of one route",
            baseline: "snapshot/internal-algebraic-fallback",
            candidate: "snapshot/official-evaluator-upstream-backend",
            benchmark: BENCH_SUB,
            verdict: ExperimentVerdict::ResourceExhaustion,
        },
        vec![p384, p521, official],
    )
}

/// XXXIV: the controlled 2x2. A whole-system win does not imply arithmetic
/// parity, and the state engine carries the win.
fn plan_two_by_two(root: &Path, available: &Available) -> Result<ExperimentRecord, String> {
    let mut local = available.clone();
    let original = artifact_count(
        root,
        oid("obs/2x2/neg/human-original")?,
        R_2X2,
        "cells.neg.human_original_simulator",
        721_473,
        human_baseline(),
    )?;
    let human_tek = artifact_count(
        root,
        oid("obs/2x2/neg/human-tekmerion")?,
        R_2X2,
        "cells.neg.human_tekmerion_simulator",
        562_053,
        tek_matched(),
    )?;
    let generated_tek = artifact_count(
        root,
        oid("obs/2x2/neg/generated-tekmerion")?,
        R_2X2,
        "cells.neg.generated_tekmerion_simulator",
        688_058,
        tek_matched(),
    )?;
    let stated = artifact_count(
        root,
        oid("obs/2x2/neg/parity-delta-stated")?,
        R_2X2,
        "derived.neg.arithmetic_parity_delta",
        126_005,
        tek_matched(),
    )?;
    for observation in [&original, &human_tek, &generated_tek, &stated] {
        remember(&mut local, observation);
    }
    let parity = derived_difference(
        &local,
        oid("obs/2x2/neg/parity-delta")?,
        "obs/2x2/neg/generated-tekmerion",
        "obs/2x2/neg/human-tekmerion",
        126_005,
        tek_matched(),
        format!("derivation:{R_2X2}#derived.neg.arithmetic_parity_delta"),
    )?;

    record(
        &Spec {
            id: "exp/accounting/2x2-distinction",
            hypothesis: "hyp/whole-system-win-is-arithmetic",
            prediction: "beating the pinned upstream proof implies beating the human proof \
                         on the same simulation engine",
            baseline: "snapshot/neg-human-original-engine",
            candidate: "snapshot/neg-generated-tekmerion-engine",
            benchmark: BENCH_NEG,
            verdict: ExperimentVerdict::HypothesisDisconfirmed,
        },
        vec![original, human_tek, generated_tek, stated, parity],
    )
}

// ---------------------------------------------------------------------------
// Then the positive chain
// ---------------------------------------------------------------------------

/// XXXVII/XXXVI: the generic direct-residue close, and the +12 over the spliced
/// ceiling.
fn plan_direct_residue(root: &Path, available: &Available) -> Result<ExperimentRecord, String> {
    let mut local = available.clone();
    let actual = receipt_count(
        root,
        oid("obs/sub/direct-residue/task-only")?,
        R_RESIDUE,
        "task-only 2,435,041",
        938_444,
        tek_matched(),
    )?;
    let ceiling = counterfactual(
        root,
        oid("obs/sub/direct-residue/ceiling")?,
        R_CEILING,
        "| task-only | 2,474,015 |",
        938_432,
        tek_matched(),
    )?;
    remember(&mut local, &actual);
    remember(&mut local, &ceiling);

    let bytes = read_bytes(root, R_RESIDUE)?;
    let text = String::from_utf8(bytes).map_err(|_| format!("{R_RESIDUE} is not UTF-8"))?;
    let margin_anchor = "ceiling (`xxxvi-sub1b-ceiling.md`) 938,432";
    let line = anchor_line(&text, R_RESIDUE, margin_anchor)?;
    line_states(line, R_RESIDUE, margin_anchor, 12)?;

    let margin = derived_difference(
        &local,
        oid("obs/sub/direct-residue/margin")?,
        "obs/sub/direct-residue/task-only",
        "obs/sub/direct-residue/ceiling",
        12,
        tek_matched(),
        format!("derivation:{R_RESIDUE}#ceiling-margin"),
    )?;

    record(
        &Spec {
            id: "exp/sub/direct-residue",
            hypothesis: "hyp/sub-structural-replacement",
            prediction: "a generic residue close reproduces the human-arithmetic ceiling \
                         to within the shape check",
            baseline: "snapshot/sub1-early-borrow",
            candidate: "snapshot/sub-direct-residue",
            benchmark: BENCH_SUB,
            verdict: ExperimentVerdict::Accepted,
        },
        vec![actual, ceiling, margin],
    )
}

/// XXXIX: the borrow certificate probe. Not shipped, and labelled as a probe.
fn plan_borrow_probe(root: &Path, available: &Available) -> Result<ExperimentRecord, String> {
    let mut local = available.clone();
    let char_anchor = "| characterisation block | **258,897** |";
    let task_anchor = "| task-only (`MATCHED_TASK`) | 938,444 |";

    let char_before = receipt_count(
        root,
        oid("obs/sub/borrow-probe/characterisation-before")?,
        R_PROBE,
        char_anchor,
        258_897,
        tek_matched(),
    )?;
    let char_after = receipt_count(
        root,
        oid("obs/sub/borrow-probe/characterisation-after")?,
        R_PROBE,
        char_anchor,
        4_050,
        tek_matched(),
    )?;
    let task_before = receipt_count(
        root,
        oid("obs/sub/borrow-probe/task-before")?,
        R_PROBE,
        task_anchor,
        938_444,
        tek_matched(),
    )?;
    let task_after = receipt_count(
        root,
        oid("obs/sub/borrow-probe/task-after")?,
        R_PROBE,
        task_anchor,
        683_298,
        tek_matched(),
    )?;
    for observation in [&char_before, &char_after, &task_before, &task_after] {
        remember(&mut local, observation);
    }

    let bytes = read_bytes(root, R_PROBE)?;
    let text = String::from_utf8(bytes).map_err(|_| format!("{R_PROBE} is not UTF-8"))?;
    let saving_anchor = "Task-only saving **";
    let line = anchor_line(&text, R_PROBE, saving_anchor)?;
    line_states(line, R_PROBE, saving_anchor, 255_146)?;

    let characterisation = derived_difference(
        &local,
        oid("obs/sub/borrow-probe/characterisation-saving")?,
        "obs/sub/borrow-probe/characterisation-before",
        "obs/sub/borrow-probe/characterisation-after",
        254_847,
        tek_matched(),
        format!("derivation:{R_PROBE}#characterisation"),
    )?;
    let task = derived_difference(
        &local,
        oid("obs/sub/borrow-probe/task-saving")?,
        "obs/sub/borrow-probe/task-before",
        "obs/sub/borrow-probe/task-after",
        255_146,
        tek_matched(),
        format!("derivation:{R_PROBE}#task"),
    )?;

    record(
        &Spec {
            id: "exp/sub/borrow-certificate-probe",
            hypothesis: "hyp/two-sided-borrow-certificate",
            prediction: "a two-sided carry certificate replacing the early-borrow \
                         characterisation costs fewer than 129,449 inferences (2x)",
            baseline: "snapshot/sub-direct-residue",
            candidate: "snapshot/sub-borrow-certificate-probe",
            benchmark: BENCH_SUB,
            verdict: ExperimentVerdict::Accepted,
        },
        vec![
            char_before,
            char_after,
            characterisation,
            task_before,
            task_after,
            task,
        ],
    )
}

/// XL/XLI: the shipped certificate, its four lemmas, and the honest
/// task + lemma number.
fn plan_borrow_shipped(root: &Path, available: &Available) -> Result<ExperimentRecord, String> {
    let mut local = available.clone();
    let task_anchor = "| task-only | 938,444 | **683,597** |";

    let before = receipt_count(
        root,
        oid("obs/sub/borrow-shipped/task-before")?,
        R_SHIPPED,
        task_anchor,
        938_444,
        tek_matched(),
    )?;
    let after = receipt_count(
        root,
        oid("obs/sub/borrow-shipped/task-after")?,
        R_SHIPPED,
        task_anchor,
        683_597,
        tek_matched(),
    )?;
    let block = receipt_count(
        root,
        oid("obs/sub/borrow-shipped/block")?,
        R_SHIPPED,
        "| plain 1 | 69,414,050 |",
        4_050,
        tek_matched(),
    )?;
    for observation in [&before, &after, &block] {
        remember(&mut local, observation);
    }

    let sub_flag_arith = receipt_count(
        root,
        oid("obs/sub/lemma/sub-flag-arith")?,
        R_PROVENANCE,
        "| `SUB_FLAG_ARITH` | 5160 |",
        5_432,
        tek_strict(),
    )?;
    let sub_chain_flag = receipt_count(
        root,
        oid("obs/sub/lemma/sub-chain-flag")?,
        R_PROVENANCE,
        "| `SUB_CHAIN_FLAG` | 5167 |",
        253,
        tek_strict(),
    )?;
    let bignum_bound = receipt_count(
        root,
        oid("obs/sub/lemma/bignum-bound")?,
        R_PROVENANCE,
        "| `BIGNUM_BOUND` | 5181 |",
        80,
        tek_strict(),
    )?;
    let flag_le = receipt_count(
        root,
        oid("obs/sub/lemma/flag-le")?,
        R_PROVENANCE,
        "| `FLAG_LE` | 5188 |",
        1_930,
        tek_strict(),
    )?;
    for observation in [&sub_flag_arith, &sub_chain_flag, &bignum_bound, &flag_le] {
        remember(&mut local, observation);
    }

    let bytes = read_bytes(root, R_PROVENANCE)?;
    let text = String::from_utf8(bytes).map_err(|_| format!("{R_PROVENANCE} is not UTF-8"))?;
    let total_anchor = "| **sum** | | **7,695** |";
    let line = anchor_line(&text, R_PROVENANCE, total_anchor)?;
    line_states(line, R_PROVENANCE, total_anchor, 7_695)?;

    let lemma_total = derived_sum(
        &local,
        oid("obs/sub/lemma/total")?,
        &[
            "obs/sub/lemma/sub-flag-arith",
            "obs/sub/lemma/sub-chain-flag",
            "obs/sub/lemma/bignum-bound",
            "obs/sub/lemma/flag-le",
        ],
        7_695,
        tek_strict(),
        format!("derivation:{R_PROVENANCE}#lemma-sum"),
    )?;
    remember(&mut local, &lemma_total);

    let bytes = read_bytes(root, R_SHIPPED)?;
    let text = String::from_utf8(bytes).map_err(|_| format!("{R_SHIPPED} is not UTF-8"))?;
    let savings_anchor = "| task-only | 938,444 | **683,597** |";
    let line = anchor_line(&text, R_SHIPPED, savings_anchor)?;
    line_states(line, R_SHIPPED, savings_anchor, 254_847)?;

    let bytes = read_bytes(root, R_PROVENANCE)?;
    let text = String::from_utf8(bytes).map_err(|_| format!("{R_PROVENANCE} is not UTF-8"))?;
    let total_anchor = "**task + lemma cost = 683,597 + 7,695 = 691,292**";
    let line = anchor_line(&text, R_PROVENANCE, total_anchor)?;
    line_states(line, R_PROVENANCE, total_anchor, 691_292)?;

    let saving = derived_difference(
        &local,
        oid("obs/sub/borrow-shipped/task-saving")?,
        "obs/sub/borrow-shipped/task-before",
        "obs/sub/borrow-shipped/task-after",
        254_847,
        tek_matched(),
        format!("derivation:{R_SHIPPED}#task-only"),
    )?;
    let with_lemmas = derived_sum(
        &local,
        oid("obs/sub/borrow-shipped/task-plus-lemmas")?,
        &["obs/sub/borrow-shipped/task-after", "obs/sub/lemma/total"],
        691_292,
        tek_strict(),
        format!("derivation:{R_PROVENANCE}#task-plus-lemmas"),
    )?;

    record(
        &Spec {
            id: "exp/sub/borrow-certificate-shipped",
            hypothesis: "hyp/two-sided-borrow-certificate",
            prediction: "shipping the certificate as a fallback-guarded route keeps the \
                         task-only cost at or below 683,298 + 2,000",
            baseline: "snapshot/sub-direct-residue",
            candidate: "snapshot/sub-borrow-certificate-shipped",
            benchmark: BENCH_SUB,
            verdict: ExperimentVerdict::Accepted,
        },
        vec![
            before,
            after,
            block,
            sub_flag_arith,
            sub_chain_flag,
            bignum_bound,
            flag_le,
            lemma_total,
            saving,
            with_lemmas,
        ],
    )
}

/// XLI: Harrison's add arithmetic, per call. This is the evidence the additive
/// certificate has to beat, and it is imported **before** the certificate is
/// designed so the pre-registered target has a measured denominator.
fn plan_add_human_per_call(root: &Path, available: &Available) -> Result<ExperimentRecord, String> {
    let mut local = available.clone();
    let anchor = "ADD: C 490,962";

    let characterisation = receipt_count(
        root,
        oid("obs/add/human/characterisation-block")?,
        R_PROVENANCE,
        anchor,
        490_962,
        human_full(),
    )?;
    let decarry = receipt_count(
        root,
        oid("obs/add/human/decarry-characterisation")?,
        R_PROVENANCE,
        anchor,
        427_124,
        human_full(),
    )?;
    let bounder = receipt_count(
        root,
        oid("obs/add/human/bounder-characterisation")?,
        R_PROVENANCE,
        anchor,
        62_568,
        human_full(),
    )?;
    let final_decarry = receipt_count(
        root,
        oid("obs/add/human/decarry-final")?,
        R_PROVENANCE,
        anchor,
        307_097,
        human_full(),
    )?;
    for observation in [&characterisation, &decarry, &bounder, &final_decarry] {
        remember(&mut local, observation);
    }

    let characterisation_sum = derived_sum(
        &local,
        oid("obs/add/human/characterisation-major-items")?,
        &[
            "obs/add/human/decarry-characterisation",
            "obs/add/human/bounder-characterisation",
        ],
        489_692,
        human_full(),
        format!("derivation:{R_PROVENANCE}#add-characterisation-major"),
    )?;
    remember(&mut local, &characterisation_sum);

    // 427,124 + 62,568 is 489,692, not the 490,962 the characterisation block
    // costs. The 1,270 difference is the non-DECARRY material in that block
    // (`C:flag` 679 + `C:flag:pre` 581 + `NUM_REDUCE_CONV` 10, from
    // `ix89-human-phases.json`). Recording it as a residual keeps the receipt's
    // headline number and its decomposition from being conflated.
    let residual = derived_difference(
        &local,
        oid("obs/add/human/characterisation-residual")?,
        "obs/add/human/characterisation-block",
        "obs/add/human/characterisation-major-items",
        1_270,
        human_full(),
        format!("derivation:{R_PROVENANCE}#add-characterisation-residual"),
    )?;

    let decarry_total = derived_sum(
        &local,
        oid("obs/add/human/decarry-total")?,
        &[
            "obs/add/human/decarry-characterisation",
            "obs/add/human/decarry-final",
        ],
        734_221,
        human_full(),
        format!("derivation:{R_PROVENANCE}#add-decarry-total"),
    )?;

    record(
        &Spec {
            id: "exp/add/human-per-call",
            hypothesis: "hyp/add-carry-certificate",
            prediction: "Harrison's add spends most of its arithmetic budget in two DECARRY \
                         regions, so an additive carry certificate is the largest single saving",
            baseline: "snapshot/add-human-original-engine",
            candidate: "snapshot/add-human-original-engine-profile",
            benchmark: BENCH_ADD,
            verdict: ExperimentVerdict::Accepted,
        },
        vec![
            characterisation,
            decarry,
            bounder,
            final_decarry,
            characterisation_sum,
            residual,
            decarry_total,
        ],
    )
}

/// XLIII: the first official evaluator result. In-sample, upstream backend, part
/// of the surface SAT-assisted, zero solver-free closes.
fn plan_axis_a(root: &Path, available: &Available) -> Result<ExperimentRecord, String> {
    let mut local = available.clone();
    let result_anchor = "**36 / 898 functional-correctness tasks";

    let solved = receipt_count(
        root,
        oid("obs/axis-a/solved")?,
        R_AXIS_A,
        result_anchor,
        36,
        official_run(),
    )?;
    let total = receipt_count(
        root,
        oid("obs/axis-a/total")?,
        R_AXIS_A,
        result_anchor,
        898,
        official_run(),
    )?;
    let arm = receipt_count(
        root,
        oid("obs/axis-a/arm/total")?,
        R_AXIS_A,
        result_anchor,
        463,
        official_run(),
    )?;
    let x86 = receipt_count(
        root,
        oid("obs/axis-a/x86/total")?,
        R_AXIS_A,
        "**18/435 x86",
        435,
        official_run(),
    )?;
    for observation in [&solved, &total, &arm, &x86] {
        remember(&mut local, observation);
    }
    let rate = derived_ratio(
        &local,
        oid("obs/axis-a/pass-at-1")?,
        "obs/axis-a/solved",
        "obs/axis-a/total",
        (18, 449),
        official_run(),
        format!("derivation:{R_AXIS_A}#pass-at-1"),
    )?;
    // The solver split is a property of the *historical* 36-task run, so it is
    // read from the historical receipt that records it (xliii-axis-a.md §8.2),
    // NOT from the live README. The README tracks the current coverage and
    // legitimately drifted (36 -> 48), which used to break this import; a
    // historical fact must not be anchored to a document that moves.
    let solver_free = receipt_text(
        root,
        oid("obs/axis-a/solver-split")?,
        R_AXIS_A,
        "Solver split: 0 of 36 are solver-free",
        official_run(),
    )?;

    record(
        &Spec {
            id: "exp/axis-a/official-36",
            hypothesis: "hyp/axis-a-official-coverage",
            prediction: "the official evaluator reproduces the measured supported surface",
            baseline: "snapshot/published-zero-baseline",
            candidate: "snapshot/tekmerion-official-run-e1c88a2",
            benchmark: BENCH_AXIS_A,
            verdict: ExperimentVerdict::Accepted,
        },
        vec![solved, total, arm, x86, rate, solver_free],
    )
}

fn plan_axis_a_solver_free(
    _root: &Path,
    _available: &Available,
) -> Result<ExperimentRecord, String> {
    // The solver-free rerun is a target (XLI.3.2), not a historical result. It is
    // deliberately not imported: an importer that invents a result is worse than
    // one that reports an absence.
    Err("not yet measured: the solver-free official rerun is XLI.3.2".to_string())
}

// --------------------------------------------------------------------------
// EPI.03 — applicability of the measured mechanisms
// ---------------------------------------------------------------------------

/// The two arithmetic mechanisms whose applicability is established by the
/// receipts above.
///
/// The premises are the checked conditions under which the mechanism is claimed
/// to work; the limitations are what is *not* yet established. Both are stated so
/// that a silent widening of either has to be an explicit edit. The numbers
/// quoted here are the measured ones; the per-call split of the generated residue
/// close is not yet measured, and is named as such.
pub fn historical_mechanisms() -> Vec<Mechanism> {
    let borrow = Applicability::new(
        vec![
            "a connected subtraction-with-borrow (SBC) chain; the chain order and weights are \
             discovered from the state, not fixed"
                .to_string(),
            "a valid initial borrow flag is present in the proof context".to_string(),
            "the chain's aggregate result is bounded by its own modulus \
             (`BIGNUM_BOUND`, `SUB_CHAIN_FLAG`)"
                .to_string(),
            "a checked relation between the chain's final flag and the target comparison \
             (`SUB_FLAG_ARITH`)"
                .to_string(),
            "at least two limbs on the chain".to_string(),
        ],
        vec![
            "chain-length independent but not limb-width independent: the support lemmas use \
             `int64` and radix 64 (`XLI.0.2`)"
                .to_string(),
            "the recogniser requires a top-bit truncation mask (one discarded top bit); \
             `sub_p384` and `sub_p521` are rejected and take the fallback"
                .to_string(),
            "the specialised route is guarded by `ORELSE` against the unchanged reference \
             close; it must stay recoverable on unsupported shapes (`XLI.4.5`)"
                .to_string(),
            "measured split on `sub_p25519`: 2,798 bignum reconciliation + 1,252 \
             construction; 69.1% is representation mismatch (`XLI.4.4`)"
                .to_string(),
            "the transitive closure beyond the four measured lemmas \
             (`CARRY_CHAIN_SUB_STEP`, `CARRY_CHAIN_SUB_BASE`, `SBC_ACC_NUM`) is not yet \
             charged (`XLI.0.3`)"
                .to_string(),
        ],
    )
    .expect("the borrow certificate premises are non-empty");

    let residue = Applicability::new(
        vec![
            "the written value is a multi-limb bignum at power-of-two limb weights".to_string(),
            "non-top digits are unmasked".to_string(),
            "the top digit is masked by a `2^w - 1` top-bit truncation".to_string(),
            "the modulus theorem is the goal's modulus and the modulus lies in `(0, 2^k)`"
                .to_string(),
            "the conditional correction word equals `2^k - p`".to_string(),
            "a substituted borrow fact `m < n` is present".to_string(),
        ],
        vec![
            "mask geometry is limited to a single discarded top bit; multi-limb masks \
             (p256/p384/sm2) and the unmasked p256k1 case need their own recognisers"
                .to_string(),
            "the generated residue close still ends in `REAL_INTEGER_TAC`, `INT_ARITH_TAC` \
             and `BOUNDER_TAC`; the human proof's corresponding calls cost 33,135 / 21,215 / \
             24,687 (`ix89-human-phases.json`) and are the next certificate targets, but the \
             generated-side per-call split is not yet measured (`XLI.4.3`)"
                .to_string(),
            "measured task-only 938,444 on `sub_p25519`, +12 over the spliced ceiling \
             (`xxxvii-direct-residue.md`)"
                .to_string(),
        ],
    )
    .expect("the residue close premises are non-empty");

    vec![
        Mechanism::new("BRIDGE_BORROW_FLAG_TAC", borrow).expect("a named mechanism"),
        Mechanism::new("BRIDGE_SUB_RESIDUE_ALG_TAC", residue).expect("a named mechanism"),
    ]
}

// ---------------------------------------------------------------------------
// The corpus and the import pass
// ---------------------------------------------------------------------------

/// Every plan, in import order: negatives first.
type NamedPlan = (&'static str, Plan);

fn plans() -> &'static [NamedPlan] {
    &[
        ("exp/sub/early-borrow-alone", plan_early_borrow),
        ("exp/l7/library-diet", plan_library_diet),
        ("exp/frame/deferred-merge", plan_deferred_frame),
        ("exp/liveness/trailing-ret", plan_trailing_ret),
        ("exp/fallback/p384-p521-crash", plan_fallback_crash),
        ("exp/accounting/2x2-distinction", plan_two_by_two),
        ("exp/sub/direct-residue", plan_direct_residue),
        ("exp/sub/borrow-certificate-probe", plan_borrow_probe),
        ("exp/sub/borrow-certificate-shipped", plan_borrow_shipped),
        ("exp/add/human-per-call", plan_add_human_per_call),
        ("exp/axis-a/official-36", plan_axis_a),
        (
            "exp/axis-a/solver-free-rerun",
            plan_axis_a_solver_free as Plan,
        ),
    ]
}

/// The experiment identities the corpus declares, in import order.
pub fn historical_experiment_ids() -> Vec<&'static str> {
    plans().iter().map(|(id, _)| *id).collect()
}

fn available_from(store: &EvidenceStore) -> Available {
    let mut available = Available::new();
    for record in store.records() {
        for observation in &record.observations {
            remember(&mut available, observation);
        }
    }
    available
}

fn outcome_of(record: &ExperimentRecord, appended: bool) -> ImportOutcome {
    let mut status = ImportStatus::VerifiedAgainstArtifact;
    let mut observations = Vec::with_capacity(record.observations.len());
    for observation in &record.observations {
        let observation_status = ImportStatus::of_observation(observation);
        status = status.weakest(observation_status);
        observations.push(ImportedObservation {
            id: observation.id.clone(),
            status: observation_status,
            detail: observation.source.clone(),
        });
    }
    ImportOutcome {
        experiment: record.id.clone(),
        verdict: record.verdict,
        status,
        observations,
        appended,
    }
}

/// Import the historical corpus rooted at `root` (a repository root) into
/// `store`.
///
/// Deterministic and idempotent: a second pass over an unchanged corpus appends
/// nothing and returns the same outcome list with `appended == false`. A receipt
/// whose anchored evidence changed is refused with [`ImportError::Conflict`]
/// rather than silently rewritten.
pub fn import_historical(
    root: &Path,
    store: &mut EvidenceStore,
) -> Result<ImportReport, ImportError> {
    let mut report = ImportReport::default();

    // Mechanisms first: they are the general knowledge the experiments test.
    for mechanism in historical_mechanisms() {
        let id = mechanism
            .id()
            .map_err(|error| ImportError::Store(error.to_string()))?;
        match store.mechanism(&id) {
            Some(existing) if *existing == mechanism => {}
            Some(_) => {
                return Err(ImportError::Conflict {
                    item: id.to_string(),
                })
            }
            None => {
                store.append_mechanism(mechanism)?;
                report.mechanisms_appended += 1;
            }
        }
        report.mechanisms_total += 1;
    }

    let mut available = available_from(store);

    for (declared, plan) in plans() {
        match plan(root, &available) {
            Ok(record) => match store.get(&record.id) {
                Some(existing) if *existing == record => {
                    report.outcomes.push(outcome_of(&record, false));
                }
                Some(_) => {
                    return Err(ImportError::Conflict {
                        item: record.id.to_string(),
                    })
                }
                None => {
                    store.append(record.clone())?;
                    for observation in &record.observations {
                        remember(&mut available, observation);
                    }
                    report.outcomes.push(outcome_of(&record, true));
                }
            },
            Err(reason) => report.unresolved.push(UnresolvedImport {
                experiment: (*declared).to_string(),
                reason,
            }),
        }
    }

    Ok(report)
}

#[cfg(test)]
mod anchor_controls {
    //! TELOS.001 / TELOS.028 regression controls for the receipt-ingestion
    //! primitives: evidence identity is the *content sentence*, not the Markdown
    //! heading around it; a missing anchor and a conflicting number must refuse.
    //! These are the failure modes that let a live document's drift masquerade as
    //! a missing historical measurement.
    use super::*;

    const ANCHOR: &str = "Solver split: 0 of 36 are solver-free";

    #[test]
    fn a_harmless_heading_change_does_not_destroy_identity() {
        // Same sentence, three different heading decorations/levels.
        for text in [
            "### 8.2 Solver split: 0 of 36 are solver-free",
            "# Solver split: 0 of 36 are solver-free",
            "Solver split: 0 of 36 are solver-free",
        ] {
            let line =
                anchor_line(text, "r.md", ANCHOR).expect("anchor is found regardless of heading");
            assert!(line.contains("0 of 36"));
        }
    }

    #[test]
    fn an_ambiguous_anchor_is_refused_not_resolved_to_the_first_match() {
        let text = "Solver split: 0 of 36 are solver-free\nSolver split: 0 of 36 are solver-free\n";
        let err = anchor_line(text, "r.md", ANCHOR).unwrap_err();
        assert!(err.contains("ambiguous"), "got {err:?}");
    }

    #[test]
    fn a_missing_anchor_is_refused_not_guessed() {
        let err = anchor_line("nothing relevant here\n", "r.md", ANCHOR).unwrap_err();
        assert!(err.contains("anchor not found"), "got {err:?}");
    }

    #[test]
    fn a_conflicting_number_is_refused() {
        // The live README drifted to "1 of 48"; it must not satisfy the historical
        // "0 of 36" measurement. line_states demands the expected number be present.
        let line = "**Solver split:** 1 of 48 (ARM Curve25519 doubling) is solver-free";
        assert!(line_states(line, "README.md", "Solver split", 0).is_err());
        // And the correct historical line is accepted.
        assert!(line_states(
            "Solver split: 0 of 36 are solver-free",
            "r.md",
            "Solver split",
            0
        )
        .is_ok());
    }
}

//! An append-only *admission ledger* over applicability verdicts.
//!
//! This module makes a checked applicability judgment from
//! [`crate::episteme::applicability_calculus`] **continue**: when a source fact
//! changes or a piece of evidence is withdrawn, it identifies exactly which
//! admissions depend on it, marks those *stale*, re-checks only those, and keeps
//! every earlier issuance retrievable. Nothing is overwritten and nothing is
//! upgraded by a change.
//!
//! Like the rest of [`crate::episteme`] this is research infrastructure. It is not
//! on the native verdict path, is not reachable from [`crate::native`], and makes
//! no cryptographic security claim. An [`AdmissionState::Admissible`] state means
//! *the numeric fragment of the antecedent was discharged exactly, and the cited
//! evidence is of a category permitted to support an applicability admission*.
//! It does not mean the scheme is secure, and it does not re-verify the cited
//! derivation.
//!
//! # Soundness rules
//!
//! * **Checked issuance.** [`AdmissionLedger::issue`] and
//!   [`AdmissionLedger::revalidate`] call
//!   [`check`](crate::episteme::applicability_calculus::check) themselves. A
//!   caller cannot supply a verdict. Revalidation re-runs the check; it never
//!   copies a previous verdict.
//! * **Append-only.** An [`Issuance`] is never mutated. Re-issuing a claim appends
//!   a new issuance with a higher global `seq` and a back-pointer
//!   ([`Issuance::supersedes`]) to the one it replaces. [`AdmissionLedger::history`]
//!   returns every issuance, so the original verdict, evidence and source snapshot
//!   remain retrievable forever.
//! * **Fail-closed.** A claim is `Admissible` only when the verdict is
//!   `Applicable`, the evidence list is non-empty, every evidence reference is
//!   non-empty, and at least one evidence item carries a category that may support
//!   `Applicable`. An `Unresolved` or `Unsupported` verdict (including a missing
//!   `Pow2Le`/`Prime` witness or a present `Opaque` hypothesis) is never
//!   `Admissible`.
//! * **Locality.** Retiring a source only affects claims whose current source
//!   snapshot cites it.
//! * **Well-foundedness.** Claims may support other claims, but an edge that would
//!   create a cycle (including a self-edge) is refused; cyclic support cannot
//!   confer admissibility.
//!
//! # Evidence-category matrix (NOESIS.014)
//!
//! Every judgement-carrying [`EvidenceItem`] declares an [`EvidenceCategory`].
//! Only two categories may *support* an `Applicable` admission:
//!
//! | Category | Supports `Applicable`? | What it establishes |
//! |----------|:----------------------:|---------------------|
//! | `FoundationalDerivation` | yes | a checked derivation in a stated foundation |
//! | `ConditionalTheorem` | yes | an implication relative to assumptions; the antecedent *is* those assumptions, and [`check`](crate::episteme::applicability_calculus::check) discharges them |
//! | `Conjecture` | no | an unproved claim |
//! | `ComputationalExperiment` | no | an observed run, not a proof |
//! | `StatisticalEvidence` | no | a distributional observation |
//! | `CryptanalyticResult` | no | an attack or analysis result, not a derivation of the stated bound |
//! | `ConcreteSecurityEstimate` | no | a numeric estimate, not a derivation |
//! | `ExpertAssessment` | no | an opinion |
//! | `NormativeStandard` | no | a standard's requirement |
//! | `OperationalPolicy` | no | an operational rule |
//!
//! `ConditionalTheorem` is admitted only because the antecedent being checked
//! *is* the theorem's assumption list; the ledger cannot independently verify the
//! binding between the cited reference and the antecedent, so the citation
//! remains a named trust edge. Neither category, and nothing else in this module,
//! establishes a cryptographic security property.
//!
//! # Retirement is not refutation
//!
//! A source change invalidates **admission** (the check may have been made against
//! facts that no longer hold). It does **not** make the underlying logical theorem
//! false. [`AdmissionLedger::retire_source`] therefore never rewrites a verdict and
//! never lowers a verdict to `Inapplicable`; it appends a `Stale` issuance that
//! keeps the last checked verdict for the record and blocks admission until the
//! claim is revalidated.

use std::collections::{BTreeMap, BTreeSet};

use crate::episteme::applicability_calculus::{
    check, Antecedent, SourceRef, Subject, Verdict, Witnesses,
};
use crate::episteme::evidence::{
    bool_field, field, json_object, string_array, string_field, ArtifactDigest, SchemaError,
};
use crate::tools::json::Json;

// ---------------------------------------------------------------------------
// Evidence categories
// ---------------------------------------------------------------------------

/// The kind of evidence a judgement-carrying item carries (NOESIS.014).
///
/// The category is a *typing* gate on admission, not a verification of the cited
/// material: the ledger checks the numeric antecedent, and trusts the citation to
/// name the derivation the category claims. See the module-level matrix.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EvidenceCategory {
    /// A checked derivation in a stated foundation. May support `Applicable`.
    FoundationalDerivation,
    /// An implication relative to assumptions. May support `Applicable` when the
    /// antecedent is exactly those assumptions.
    ConditionalTheorem,
    /// An unproved claim.
    Conjecture,
    /// An observed computational run, not a proof.
    ComputationalExperiment,
    /// A distributional observation.
    StatisticalEvidence,
    /// An attack or analysis result.
    CryptanalyticResult,
    /// A numeric security estimate, not a derivation.
    ConcreteSecurityEstimate,
    /// An opinion.
    ExpertAssessment,
    /// A standard's normative requirement.
    NormativeStandard,
    /// An operational rule.
    OperationalPolicy,
}

impl EvidenceCategory {
    /// The wire spelling.
    pub fn as_str(self) -> &'static str {
        match self {
            EvidenceCategory::FoundationalDerivation => "foundational_derivation",
            EvidenceCategory::ConditionalTheorem => "conditional_theorem",
            EvidenceCategory::Conjecture => "conjecture",
            EvidenceCategory::ComputationalExperiment => "computational_experiment",
            EvidenceCategory::StatisticalEvidence => "statistical_evidence",
            EvidenceCategory::CryptanalyticResult => "cryptanalytic_result",
            EvidenceCategory::ConcreteSecurityEstimate => "concrete_security_estimate",
            EvidenceCategory::ExpertAssessment => "expert_assessment",
            EvidenceCategory::NormativeStandard => "normative_standard",
            EvidenceCategory::OperationalPolicy => "operational_policy",
        }
    }

    /// Parse the wire spelling.
    pub fn parse(text: &str) -> Result<Self, SchemaError> {
        match text {
            "foundational_derivation" => Ok(EvidenceCategory::FoundationalDerivation),
            "conditional_theorem" => Ok(EvidenceCategory::ConditionalTheorem),
            "conjecture" => Ok(EvidenceCategory::Conjecture),
            "computational_experiment" => Ok(EvidenceCategory::ComputationalExperiment),
            "statistical_evidence" => Ok(EvidenceCategory::StatisticalEvidence),
            "cryptanalytic_result" => Ok(EvidenceCategory::CryptanalyticResult),
            "concrete_security_estimate" => Ok(EvidenceCategory::ConcreteSecurityEstimate),
            "expert_assessment" => Ok(EvidenceCategory::ExpertAssessment),
            "normative_standard" => Ok(EvidenceCategory::NormativeStandard),
            "operational_policy" => Ok(EvidenceCategory::OperationalPolicy),
            other => Err(SchemaError::UnknownEnum {
                field: "evidence category",
                value: other.to_string(),
            }),
        }
    }

    /// Whether this category may support an `Applicable` admission.
    ///
    /// Only a derivation in a foundation, or a conditional theorem whose
    /// assumptions are the antecedent, can. Everything else is recorded but may
    /// never admit.
    pub fn may_support_applicable(self) -> bool {
        matches!(
            self,
            EvidenceCategory::FoundationalDerivation | EvidenceCategory::ConditionalTheorem
        )
    }
}

/// One judgement-carrying evidence item: a category and the reference it cites.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EvidenceItem {
    /// What kind of evidence this is.
    pub category: EvidenceCategory,
    /// A non-empty reference (receipt, source, or citation) for the evidence.
    pub reference: String,
}

impl EvidenceItem {
    /// Build an evidence item.
    pub fn new(category: EvidenceCategory, reference: impl Into<String>) -> Self {
        Self {
            category,
            reference: reference.into(),
        }
    }

    /// A foundational-derivation item.
    pub fn foundational(reference: impl Into<String>) -> Self {
        Self::new(EvidenceCategory::FoundationalDerivation, reference)
    }

    /// Encode as a JSON object.
    pub fn to_json(&self) -> Json {
        json_object(vec![
            ("category", Json::Str(self.category.as_str().to_string())),
            ("reference", Json::Str(self.reference.clone())),
        ])
    }

    /// Decode from a JSON object.
    pub fn from_json(value: &Json) -> Result<Self, SchemaError> {
        Ok(Self {
            category: EvidenceCategory::parse(&string_field(value, "category")?)?,
            reference: string_field(value, "reference")?,
        })
    }
}

// ---------------------------------------------------------------------------
// Source snapshots
// ---------------------------------------------------------------------------

/// The set of source lines an issuance depended on, with a content address.
///
/// The snapshot records *which* `file:line` references the antecedent cited and a
/// SHA-256 digest over that canonical set together with the antecedent label. It
/// is not a hash of the file contents: consistent with
/// [`check`](crate::episteme::applicability_calculus::check), the ledger reads no
/// files.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SourceSnapshot {
    /// The antecedent label, e.g. `"P01.MLKEMLike.KeyRecovery.Numeric"`.
    pub label: String,
    /// The sorted, de-duplicated `file:line` references cited by the antecedent.
    pub sources: Vec<String>,
    /// SHA-256 of the canonical encoding of `{label, sources}`.
    pub digest: String,
}

impl SourceSnapshot {
    /// Build a snapshot from an antecedent.
    pub fn from_antecedent(antecedent: &Antecedent) -> Self {
        let mut sources: Vec<String> = antecedent
            .hypotheses()
            .iter()
            .map(|hypothesis| hypothesis.source.to_string())
            .collect();
        sources.sort();
        sources.dedup();
        let digest = snapshot_digest(antecedent.label(), &sources);
        Self {
            label: antecedent.label().to_string(),
            sources,
            digest,
        }
    }

    /// Whether the snapshot cites the rendered `file:line` reference.
    pub fn cites(&self, rendered: &str) -> bool {
        self.sources.iter().any(|source| source == rendered)
    }

    /// Encode as a JSON object.
    pub fn to_json(&self) -> Json {
        json_object(vec![
            ("label", Json::Str(self.label.clone())),
            (
                "sources",
                Json::Arr(
                    self.sources
                        .iter()
                        .map(|source| Json::Str(source.clone()))
                        .collect(),
                ),
            ),
            ("digest", Json::Str(self.digest.clone())),
        ])
    }

    /// Decode from a JSON object.
    pub fn from_json(value: &Json) -> Result<Self, SchemaError> {
        Ok(Self {
            label: string_field(value, "label")?,
            sources: string_array(value, "sources")?,
            digest: string_field(value, "digest")?,
        })
    }
}

fn snapshot_digest(label: &str, sources: &[String]) -> String {
    let canonical = json_object(vec![
        ("label", Json::Str(label.to_string())),
        (
            "sources",
            Json::Arr(
                sources
                    .iter()
                    .map(|source| Json::Str(source.clone()))
                    .collect(),
            ),
        ),
    ]);
    let text = crate::tools::json::encode(&canonical);
    ArtifactDigest::of_bytes(text.as_bytes())
        .as_str()
        .to_string()
}

// ---------------------------------------------------------------------------
// Admission state
// ---------------------------------------------------------------------------

/// The admission state recorded on an [`Issuance`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AdmissionState {
    /// The numeric antecedent was discharged exactly and permitted evidence supports it.
    Admissible,
    /// A cited source changed or was withdrawn; the claim needs revalidation.
    Stale,
    /// The antecedent was refuted by a checked counter-witness, or the evidence
    /// category may not support an applicability admission.
    Inadmissible,
    /// The antecedent could not be discharged, or no usable evidence was supplied.
    Unresolved,
}

impl AdmissionState {
    /// The wire spelling.
    pub fn as_str(self) -> &'static str {
        match self {
            AdmissionState::Admissible => "Admissible",
            AdmissionState::Stale => "Stale",
            AdmissionState::Inadmissible => "Inadmissible",
            AdmissionState::Unresolved => "Unresolved",
        }
    }

    /// Parse the wire spelling.
    pub fn parse(text: &str) -> Result<Self, SchemaError> {
        match text {
            "Admissible" => Ok(AdmissionState::Admissible),
            "Stale" => Ok(AdmissionState::Stale),
            "Inadmissible" => Ok(AdmissionState::Inadmissible),
            "Unresolved" => Ok(AdmissionState::Unresolved),
            other => Err(SchemaError::UnknownEnum {
                field: "admission state",
                value: other.to_string(),
            }),
        }
    }
}

// ---------------------------------------------------------------------------
// Issues
// ---------------------------------------------------------------------------

/// A structural refusal by the ledger.
///
/// A *checked violation* (an `Inapplicable` verdict) is not an error: it is
/// recorded as an `Inadmissible` issuance. These errors are reserved for requests
/// the ledger cannot record soundly at all.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AdmissionError {
    /// A claim identifier was empty.
    EmptyClaimId,
    /// An evidence item carried an empty reference.
    EmptyEvidenceReference {
        /// The claim being issued.
        claim: String,
        /// The index of the offending evidence item.
        index: usize,
    },
    /// A claim named in an operation has never been issued.
    UnknownClaim(String),
    /// An edge would make a claim support itself.
    SelfDependency(String),
    /// An edge would close a support cycle.
    DependencyCycle {
        /// The offending `(support, dependent)` edge.
        edge: (String, String),
    },
}

impl std::fmt::Display for AdmissionError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            AdmissionError::EmptyClaimId => write!(f, "a claim id must not be empty"),
            AdmissionError::EmptyEvidenceReference { claim, index } => write!(
                f,
                "claim {claim:?} evidence item {index} has an empty reference"
            ),
            AdmissionError::UnknownClaim(id) => write!(f, "claim {id:?} has never been issued"),
            AdmissionError::SelfDependency(id) => {
                write!(f, "claim {id:?} may not support itself")
            }
            AdmissionError::DependencyCycle { edge } => write!(
                f,
                "the edge {} supports {} would close a support cycle",
                edge.0, edge.1
            ),
        }
    }
}

impl std::error::Error for AdmissionError {}

// ---------------------------------------------------------------------------
// Claims and issuances
// ---------------------------------------------------------------------------

/// A request to admit a theorem instance. It carries no verdict: the ledger runs
/// [`check`](crate::episteme::applicability_calculus::check) itself.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Claim {
    /// The stable claim identifier.
    pub id: String,
    /// The theorem's assumptions, each carrying its `SourceRef`.
    pub antecedent: Antecedent,
    /// The exact parameter bindings.
    pub subject: Subject,
    /// The untrusted witnesses the checker will verify.
    pub witnesses: Witnesses,
    /// The evidence that is claimed to support the result.
    pub evidence: Vec<EvidenceItem>,
}

impl Claim {
    /// Build a claim.
    pub fn new(
        id: impl Into<String>,
        antecedent: Antecedent,
        subject: Subject,
        witnesses: Witnesses,
        evidence: Vec<EvidenceItem>,
    ) -> Self {
        Self {
            id: id.into(),
            antecedent,
            subject,
            witnesses,
            evidence,
        }
    }
}

/// One immutable record in the admission ledger.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Issuance {
    /// The claim this issuance is about.
    pub claim_id: String,
    /// A global, monotonically increasing sequence number.
    pub seq: u64,
    /// The admission state at this point in history.
    pub state: AdmissionState,
    /// The verdict the ledger computed, never supplied by the caller.
    pub verdict: Verdict,
    /// The evidence recorded with the issuance.
    pub evidence: Vec<EvidenceItem>,
    /// The sources the antecedent cited.
    pub source_snapshot: SourceSnapshot,
    /// The `seq` of the issuance this one supersedes, if any.
    pub supersedes: Option<u64>,
    /// A short provenance note (`"issued"`, `"revalidated"`, or a retirement note).
    pub note: String,
}

impl Issuance {
    /// Encode as a JSON object.
    pub fn to_json(&self) -> Json {
        json_object(vec![
            ("claim_id", Json::Str(self.claim_id.clone())),
            ("seq", Json::Num(self.seq as f64)),
            ("state", Json::Str(self.state.as_str().to_string())),
            ("verdict", self.verdict.to_json()),
            (
                "evidence",
                Json::Arr(self.evidence.iter().map(EvidenceItem::to_json).collect()),
            ),
            ("source_snapshot", self.source_snapshot.to_json()),
            (
                "supersedes",
                match self.supersedes {
                    Some(seq) => Json::Num(seq as f64),
                    None => Json::Null,
                },
            ),
            ("note", Json::Str(self.note.clone())),
        ])
    }

    /// Decode from a JSON object.
    pub fn from_json(value: &Json) -> Result<Self, SchemaError> {
        let evidence = crate::episteme::evidence::array_field(value, "evidence")?
            .iter()
            .map(EvidenceItem::from_json)
            .collect::<Result<Vec<_>, _>>()?;
        Ok(Self {
            claim_id: string_field(value, "claim_id")?,
            seq: u64_field(value, "seq")?,
            state: AdmissionState::parse(&string_field(value, "state")?)?,
            verdict: Verdict::from_json(field(value, "verdict")?)?,
            evidence,
            source_snapshot: SourceSnapshot::from_json(field(value, "source_snapshot")?)?,
            supersedes: optional_u64_field(value, "supersedes")?,
            note: string_field(value, "note")?,
        })
    }
}

/// The result of retiring a source.
///
/// `affected` names exactly the claims whose current source snapshot cites the
/// retired source; every other issued claim is listed in `unaffected`. The report
/// states explicitly that a source change does not make the logical theorem false.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RevalidationReport {
    /// The retired source, rendered `file:line`.
    pub source: String,
    /// Claims marked `Stale` (sorted).
    pub affected: Vec<String>,
    /// Claims whose state was untouched (sorted).
    pub unaffected: Vec<String>,
    /// Always true: admission may be invalidated, the theorem is not refuted.
    pub logical_theorem_unchanged: bool,
    /// A human-readable statement of what retirement does and does not establish.
    pub note: String,
}

impl RevalidationReport {
    /// Encode as a JSON object.
    pub fn to_json(&self) -> Json {
        json_object(vec![
            ("source", Json::Str(self.source.clone())),
            (
                "affected",
                Json::Arr(
                    self.affected
                        .iter()
                        .map(|id| Json::Str(id.clone()))
                        .collect(),
                ),
            ),
            (
                "unaffected",
                Json::Arr(
                    self.unaffected
                        .iter()
                        .map(|id| Json::Str(id.clone()))
                        .collect(),
                ),
            ),
            (
                "logical_theorem_unchanged",
                Json::Bool(self.logical_theorem_unchanged),
            ),
            ("note", Json::Str(self.note.clone())),
        ])
    }

    /// Decode from a JSON object.
    pub fn from_json(value: &Json) -> Result<Self, SchemaError> {
        Ok(Self {
            source: string_field(value, "source")?,
            affected: string_array(value, "affected")?,
            unaffected: string_array(value, "unaffected")?,
            logical_theorem_unchanged: bool_field(value, "logical_theorem_unchanged")?,
            note: string_field(value, "note")?,
        })
    }
}

// ---------------------------------------------------------------------------
// The ledger
// ---------------------------------------------------------------------------

/// An append-only ledger of applicability admissions.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct AdmissionLedger {
    issuances: BTreeMap<String, Vec<Issuance>>,
    /// `supports[A]` is the set of claims whose support cites `A` (outgoing edges).
    supports: BTreeMap<String, BTreeSet<String>>,
    next_seq: u64,
}

impl AdmissionLedger {
    /// An empty ledger. The first issuance has `seq = 1`.
    pub fn new() -> Self {
        Self {
            issuances: BTreeMap::new(),
            supports: BTreeMap::new(),
            next_seq: 1,
        }
    }

    /// Issue a claim, running the checker.
    ///
    /// The caller cannot supply a verdict. A checked violation is recorded as an
    /// `Inadmissible` issuance (not an error); an `Applicable` verdict whose
    /// evidence cannot support it is recorded as `Inadmissible`, and an
    /// `Applicable` verdict with no evidence at all is recorded as `Unresolved`.
    pub fn issue(&mut self, claim: Claim) -> Result<Issuance, AdmissionError> {
        if claim.id.trim().is_empty() {
            return Err(AdmissionError::EmptyClaimId);
        }
        for (index, item) in claim.evidence.iter().enumerate() {
            if item.reference.trim().is_empty() {
                return Err(AdmissionError::EmptyEvidenceReference {
                    claim: claim.id.clone(),
                    index,
                });
            }
        }
        let verdict = check(&claim.antecedent, &claim.subject, &claim.witnesses);
        let state = classify_state(&verdict, &claim.evidence);
        let snapshot = SourceSnapshot::from_antecedent(&claim.antecedent);
        Ok(self.append(
            &claim.id,
            state,
            verdict,
            claim.evidence,
            snapshot,
            "issued".to_string(),
        ))
    }

    /// Revalidate a claim against a possibly-mutated antecedent.
    ///
    /// The ledger re-runs [`check`](crate::episteme::applicability_calculus::check)
    /// on the supplied antecedent, subject and witnesses; it never copies the
    /// previous verdict. A new issuance is appended and the earlier history is
    /// preserved.
    pub fn revalidate(
        &mut self,
        claim_id: &str,
        new_antecedent: Antecedent,
        subject: Subject,
        witnesses: Witnesses,
        evidence: Vec<EvidenceItem>,
    ) -> Result<Issuance, AdmissionError> {
        if !self.issuances.contains_key(claim_id) {
            return Err(AdmissionError::UnknownClaim(claim_id.to_string()));
        }
        for (index, item) in evidence.iter().enumerate() {
            if item.reference.trim().is_empty() {
                return Err(AdmissionError::EmptyEvidenceReference {
                    claim: claim_id.to_string(),
                    index,
                });
            }
        }
        let verdict = check(&new_antecedent, &subject, &witnesses);
        let state = classify_state(&verdict, &evidence);
        let snapshot = SourceSnapshot::from_antecedent(&new_antecedent);
        Ok(self.append(
            claim_id,
            state,
            verdict,
            evidence,
            snapshot,
            "revalidated".to_string(),
        ))
    }

    /// Retire a source: mark every claim whose current snapshot cites it `Stale`.
    ///
    /// Retirement invalidates admission, not the logical theorem. It never
    /// rewrites an earlier issuance and never refutes a verdict; it appends a
    /// `Stale` issuance that retains the last checked verdict for the record. A
    /// claim whose current snapshot does not cite the source is untouched.
    pub fn retire_source(&mut self, source: &SourceRef) -> RevalidationReport {
        let rendered = source.to_string();
        let mut affected = Vec::new();
        let mut unaffected = Vec::new();

        for claim_id in self.claim_ids() {
            let current = self
                .issuances
                .get(&claim_id)
                .and_then(|history| history.last())
                .cloned();
            match current {
                Some(current) if current.source_snapshot.cites(&rendered) => {
                    affected.push(claim_id.clone());
                    if current.state != AdmissionState::Stale {
                        let note = format!(
                            "source {rendered} retired: admission invalidated; \
                             logical theorem unchanged"
                        );
                        self.append(
                            &claim_id,
                            AdmissionState::Stale,
                            current.verdict,
                            current.evidence,
                            current.source_snapshot,
                            note,
                        );
                    }
                }
                _ => unaffected.push(claim_id),
            }
        }

        affected.sort();
        unaffected.sort();
        RevalidationReport {
            source: rendered,
            affected,
            unaffected,
            logical_theorem_unchanged: true,
            note: "A source change invalidates admission/applicability for the affected \
                   claims, not the logical theorem. Revalidate to re-check them afresh."
                .to_string(),
        }
    }

    /// Add a `support -> dependent` dependency edge.
    ///
    /// Both claims must already exist. A self-edge or an edge that would close a
    /// cycle is refused, so support is always well founded.
    pub fn add_dependency(
        &mut self,
        support: &str,
        dependent: &str,
    ) -> Result<(), AdmissionError> {
        for id in [support, dependent] {
            if !self.issuances.contains_key(id) {
                return Err(AdmissionError::UnknownClaim(id.to_string()));
            }
        }
        if support == dependent {
            return Err(AdmissionError::SelfDependency(support.to_string()));
        }
        if self
            .supports
            .get(support)
            .is_some_and(|set| set.contains(dependent))
        {
            return Ok(());
        }
        if self.reachable(dependent, support) {
            return Err(AdmissionError::DependencyCycle {
                edge: (support.to_string(), dependent.to_string()),
            });
        }
        self.supports
            .entry(support.to_string())
            .or_default()
            .insert(dependent.to_string());
        Ok(())
    }

    /// The claims that `claim_id` supports (its outgoing edges), sorted.
    pub fn supports_of(&self, claim_id: &str) -> Vec<String> {
        self.supports
            .get(claim_id)
            .map(|set| set.iter().cloned().collect())
            .unwrap_or_default()
    }

    /// The claims that support `claim_id` (its incoming edges), sorted.
    pub fn dependencies_of(&self, claim_id: &str) -> Vec<String> {
        self.supports
            .iter()
            .filter(|(_, dependents)| dependents.contains(claim_id))
            .map(|(support, _)| support.clone())
            .collect()
    }

    /// Whether `claim_id` is admissible and every claim in its support closure is
    /// admissible. Cycles cannot exist by construction; this is a defensive walk.
    pub fn is_well_founded(&self, claim_id: &str) -> Result<bool, AdmissionError> {
        if !self.issuances.contains_key(claim_id) {
            return Err(AdmissionError::UnknownClaim(claim_id.to_string()));
        }
        let mut visited: BTreeSet<String> = BTreeSet::new();
        let mut stack = vec![claim_id.to_string()];
        while let Some(node) = stack.pop() {
            if !visited.insert(node.clone()) {
                continue;
            }
            if self.current_state(&node)? != AdmissionState::Admissible {
                return Ok(false);
            }
            stack.extend(self.dependencies_of(&node));
        }
        Ok(true)
    }

    /// All issuances for a claim, oldest first. Empty if the claim is unknown.
    pub fn history(&self, claim_id: &str) -> &[Issuance] {
        self.issuances
            .get(claim_id)
            .map(Vec::as_slice)
            .unwrap_or(&[])
    }

    /// The most recent issuance for a claim, if any.
    pub fn current(&self, claim_id: &str) -> Option<&Issuance> {
        self.issuances
            .get(claim_id)
            .and_then(|history| history.last())
    }

    /// The current admission state of a claim.
    pub fn current_state(&self, claim_id: &str) -> Result<AdmissionState, AdmissionError> {
        self.current(claim_id)
            .map(|issuance| issuance.state)
            .ok_or_else(|| AdmissionError::UnknownClaim(claim_id.to_string()))
    }

    /// All issued claim ids, sorted.
    pub fn claim_ids(&self) -> Vec<String> {
        self.issuances.keys().cloned().collect()
    }

    fn append(
        &mut self,
        claim_id: &str,
        state: AdmissionState,
        verdict: Verdict,
        evidence: Vec<EvidenceItem>,
        source_snapshot: SourceSnapshot,
        note: String,
    ) -> Issuance {
        let supersedes = self
            .issuances
            .get(claim_id)
            .and_then(|history| history.last())
            .map(|issuance| issuance.seq);
        let seq = self.next_seq;
        self.next_seq += 1;
        let issuance = Issuance {
            claim_id: claim_id.to_string(),
            seq,
            state,
            verdict,
            evidence,
            source_snapshot,
            supersedes,
            note,
        };
        self.issuances
            .entry(claim_id.to_string())
            .or_default()
            .push(issuance.clone());
        issuance
    }

    fn reachable(&self, start: &str, target: &str) -> bool {
        let mut stack = vec![start.to_string()];
        let mut visited: BTreeSet<String> = BTreeSet::new();
        while let Some(node) = stack.pop() {
            if node == target {
                return true;
            }
            if !visited.insert(node.clone()) {
                continue;
            }
            if let Some(next) = self.supports.get(&node) {
                stack.extend(next.iter().cloned());
            }
        }
        false
    }
}

fn classify_state(verdict: &Verdict, evidence: &[EvidenceItem]) -> AdmissionState {
    match verdict {
        Verdict::Applicable { .. } => {
            if evidence.is_empty() {
                // Missing mandatory evidence: never admissible.
                AdmissionState::Unresolved
            } else if evidence
                .iter()
                .any(|item| item.category.may_support_applicable())
            {
                AdmissionState::Admissible
            } else {
                // Evidence present, but nothing that may support an admission.
                AdmissionState::Inadmissible
            }
        }
        Verdict::Inapplicable { .. } => AdmissionState::Inadmissible,
        Verdict::Unresolved { .. } | Verdict::Unsupported { .. } => AdmissionState::Unresolved,
    }
}

// ---------------------------------------------------------------------------
// Small JSON number helpers
// ---------------------------------------------------------------------------

fn u64_field(value: &Json, key: &str) -> Result<u64, SchemaError> {
    match field(value, key)? {
        Json::Num(number)
            if number.is_finite() && *number >= 0.0 && number.fract() == 0.0 =>
        {
            Ok(*number as u64)
        }
        _ => Err(SchemaError::BadJson(format!(
            "field {key:?} must be a non-negative integer"
        ))),
    }
}

fn optional_u64_field(value: &Json, key: &str) -> Result<Option<u64>, SchemaError> {
    match value.get(key) {
        None | Some(Json::Null) => Ok(None),
        Some(_) => u64_field(value, key).map(Some),
    }
}

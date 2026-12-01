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
//! no cryptographic security claim. An effective
//! [`EffectiveAdmissionState::Admissible`] state means *the numeric fragment of
//! the antecedent was discharged exactly, a [`ValidatedDerivation`] capability
//! bound the statement/subject/verdict, and the whole support closure is
//! admissible*. It does not mean the scheme is secure, and it does not re-verify
//! the cited derivation.
//!
//! # Soundness rules
//!
//! * **Checked issuance.** [`AdmissionLedger::issue`] and
//!   [`AdmissionLedger::revalidate`] call
//!   [`check`](crate::episteme::applicability_calculus::check) themselves. A
//!   caller cannot supply a verdict. Revalidation re-runs the check; it never
//!   copies a previous verdict.
//! * **Authority is a capability, not a category.** An [`EvidenceItem`] is a
//!   *classification label* and confers nothing. Admission requires an opaque
//!   [`ValidatedDerivation`] token, minted only by [`validate_derivation`] after
//!   that function has itself run
//!   [`check`](crate::episteme::applicability_calculus::check) and obtained
//!   [`Verdict::Applicable`]. The token is bound to the statement identity (the
//!   antecedent label), the subject identity, the exact verdict and the checker
//!   identity/version. Its fields are private, and there is no public
//!   constructor, no `Default` and no JSON path that mints one;
//!   [`Issuance::from_json`] reconstructs a historical record, which confers no
//!   authority.
//! * **Append-only.** An [`Issuance`] is never mutated. Re-issuing a claim appends
//!   a new issuance with a higher global `seq` and a back-pointer
//!   ([`Issuance::supersedes`]) to the one it replaces. [`AdmissionLedger::history`]
//!   returns every issuance, so the original verdict, evidence and source snapshot
//!   remain retrievable forever.
//! * **Fail-closed.** A claim is `Admissible` only when the verdict is
//!   `Applicable` *and* a matching [`ValidatedDerivation`] was supplied. An
//!   `Applicable` verdict with no capability is `Unresolved`; a capability that
//!   does not bind to this statement/subject/verdict is `Inadmissible`. An
//!   `Unresolved` or `Unsupported` verdict (including a missing `Prime` witness
//!   or a present `Opaque` hypothesis) is never `Admissible`.
//! * **Effective admission, not local state.** The state recorded on the last
//!   issuance is local. [`AdmissionLedger::recorded_local_state`] returns it and
//!   is explicitly non-authoritative. [`AdmissionLedger::effective_state`]
//!   recomputes over the *whole support closure* and over retired sources, so a
//!   claim whose transitive dependency is stale is not effectively admissible.
//! * **Retirement is durable within the ledger.** [`AdmissionLedger::retire_source`]
//!   records the retired source identity. [`AdmissionLedger::revalidate`] refuses
//!   any antecedent that still cites a retired source unless
//!   [`AdmissionLedger::reauthorise_source`] has recorded an explicit, logged
//!   reauthorisation for that source. Resubmitting the same retired source does
//!   not restore `Admissible`.
//! * **Well-foundedness.** Claims may support other claims, but an edge that would
//!   create a cycle (including a self-edge) is refused; cyclic support cannot
//!   confer admissibility.
//!
//! # Evidence categories are classification, not authority (NOESIS.014)
//!
//! Every judgement-carrying [`EvidenceItem`] carries an [`EvidenceCategory`].
//! The category describes the *kind* of material the reference cites; it is a
//! label on the record. **It never confers admission.** A caller can write
//! `FoundationalDerivation` on any string; only a [`ValidatedDerivation`] token
//! minted by [`validate_derivation`] can admit a claim.
//!
//! [`EvidenceCategory::is_derivational_classification`] is provided for
//! reporting, and is true only for `FoundationalDerivation` and
//! `ConditionalTheorem`. No admission decision consults it.
//!
//! # Snapshot identity is storage identity
//!
//! [`SourceSnapshot`] hashes the canonical encoding of the antecedent AST (the
//! hypotheses and their structure, including constants), the subject and the
//! witnesses. A changed constant therefore changes the digest. The digest is a
//! *storage identity*: it detects a different recorded request, and
//!
//! [`SourceSnapshot::from_json`] recomputes it and rejects a mismatch. It is not
//! a semantic equivalence proof, and this module provides no durable or
//! tamper-evident storage: a writer who can rewrite both the canonical encoding
//! and the digest can replace the record. Legitimate change goes through
//! retirement and revalidation.
//!
//! # Retirement is not refutation, and retirement is durable
//!
//! A source change invalidates **admission** (the check may have been made against
//! facts that no longer hold). It does **not** make the underlying logical theorem
//! false. [`AdmissionLedger::retire_source`] therefore never rewrites a verdict and
//! never lowers a verdict to `Inapplicable`; it appends a `Stale` issuance that
//! keeps the last checked verdict for the record and blocks admission until the
//! claim is revalidated.
//!
//! The retired source identity is recorded in the ledger. A revalidation that
//! still cites it is refused until [`AdmissionLedger::reauthorise_source`]
//! records (and logs) an explicit reauthorisation. Retirement and reauthorisation
//! are in-memory ledger operations with no durable storage.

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
/// The category is a *classification label* on the record. It is **not**
/// authority: the ledger never admits a claim because an item carries a
/// particular category. Admission requires a [`ValidatedDerivation`]. See the
/// module-level note.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EvidenceCategory {
    /// A checked derivation in a stated foundation (classification only).
    FoundationalDerivation,
    /// An implication relative to assumptions (classification only).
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

    /// Whether this category is a derivation-shaped *classification*.
    ///
    /// This is reporting metadata only: it is true for a foundational
    /// derivation and a conditional theorem, and false for everything else. The
    /// ledger does **not** consult it when deciding admission; a caller can label
    /// any string either way.
    pub fn is_derivational_classification(self) -> bool {
        matches!(
            self,
            EvidenceCategory::FoundationalDerivation | EvidenceCategory::ConditionalTheorem
        )
    }
}

/// One evidence item: a classification label and the reference it cites.
///
/// This is **not** authority. Labelling a string `FoundationalDerivation` does not
/// make it foundational and cannot admit a claim. Admission requires a
/// [`ValidatedDerivation`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EvidenceItem {
    /// What kind of evidence this is (classification only).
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
// Capability: a validated derivation
// ---------------------------------------------------------------------------

/// The checker identity and version bound into every [`ValidatedDerivation`].
///
/// The version is the crate version, so a token minted under one checker build
/// does not bind under another.
pub const CHECKER_IDENTITY: &str = concat!(
    "episteme.applicability_calculus.check@",
    env!("CARGO_PKG_VERSION")
);

/// A historical, **non-authoritative** record of a validated derivation.
///
/// This is data written into an [`Issuance`] so the binding can be inspected
/// later. It is not a capability: no code path turns a `DerivationRecord` back
/// into a [`ValidatedDerivation`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DerivationRecord {
    /// The statement identity (the antecedent label).
    pub statement: String,
    /// SHA-256 of the canonical subject encoding.
    pub subject_digest: String,
    /// SHA-256 of the canonical antecedent encoding.
    pub antecedent_digest: String,
    /// SHA-256 of the canonical verdict encoding.
    pub verdict_digest: String,
    /// The checker identity and version used.
    pub checker: String,
}

impl DerivationRecord {
    fn to_json(&self) -> Json {
        json_object(vec![
            ("statement", Json::Str(self.statement.clone())),
            ("subject_digest", Json::Str(self.subject_digest.clone())),
            (
                "antecedent_digest",
                Json::Str(self.antecedent_digest.clone()),
            ),
            ("verdict_digest", Json::Str(self.verdict_digest.clone())),
            ("checker", Json::Str(self.checker.clone())),
        ])
    }

    fn from_json(value: &Json) -> Result<Self, SchemaError> {
        Ok(Self {
            statement: string_field(value, "statement")?,
            subject_digest: string_field(value, "subject_digest")?,
            antecedent_digest: string_field(value, "antecedent_digest")?,
            verdict_digest: string_field(value, "verdict_digest")?,
            checker: string_field(value, "checker")?,
        })
    }
}

/// An opaque capability proving that this module's checker discharged a specific
/// statement, on a specific subject, with a specific verdict.
///
/// The fields are private and there is no public constructor, no `Default` and
/// no deserialisation path. The only way to obtain one is [`validate_derivation`],
/// which runs [`check`] itself. A token for an `Inapplicable` or `Unresolved`
/// verdict cannot be minted.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ValidatedDerivation {
    statement: String,
    subject_digest: String,
    antecedent_digest: String,
    verdict_digest: String,
    checker: String,
}

impl ValidatedDerivation {
    /// Whether this token was minted for exactly this antecedent, subject and
    /// verdict under the current checker identity.
    fn binds(&self, antecedent: &Antecedent, subject: &Subject, verdict: &Verdict) -> bool {
        self.statement == antecedent.label()
            && self.antecedent_digest == antecedent_identity(antecedent)
            && self.subject_digest == subject_identity(subject)
            && self.verdict_digest == verdict_identity(verdict)
            && self.checker == CHECKER_IDENTITY
    }

    /// The statement identity the token was minted for.
    pub fn statement(&self) -> &str {
        &self.statement
    }

    /// The checker identity and version the token was minted under.
    pub fn checker(&self) -> &str {
        &self.checker
    }

    /// A non-authoritative historical record of this capability.
    pub fn record(&self) -> DerivationRecord {
        DerivationRecord {
            statement: self.statement.clone(),
            subject_digest: self.subject_digest.clone(),
            antecedent_digest: self.antecedent_digest.clone(),
            verdict_digest: self.verdict_digest.clone(),
            checker: self.checker.clone(),
        }
    }
}

/// Mint a [`ValidatedDerivation`] by running the checker.
///
/// This is the only minting path. It calls
/// [`check`](crate::episteme::applicability_calculus::check) itself and refuses
/// unless the verdict is [`Verdict::Applicable`]. The token is bound to the
/// antecedent label, the subject, the exact verdict and the checker identity.
/// An `Inapplicable` or `Unresolved` verdict yields an error, never a token.
pub fn validate_derivation(
    antecedent: &Antecedent,
    subject: &Subject,
    witnesses: &Witnesses,
) -> Result<ValidatedDerivation, AdmissionError> {
    let verdict = check(antecedent, subject, witnesses);
    if !matches!(verdict, Verdict::Applicable { .. }) {
        return Err(AdmissionError::NotApplicable {
            verdict: verdict_kind(&verdict),
        });
    }
    Ok(ValidatedDerivation {
        statement: antecedent.label().to_string(),
        subject_digest: subject_identity(subject),
        antecedent_digest: antecedent_identity(antecedent),
        verdict_digest: verdict_identity(&verdict),
        checker: CHECKER_IDENTITY.to_string(),
    })
}

fn verdict_kind(verdict: &Verdict) -> &'static str {
    match verdict {
        Verdict::Applicable { .. } => "Applicable",
        Verdict::Inapplicable { .. } => "Inapplicable",
        Verdict::Unresolved { .. } => "Unresolved",
        Verdict::Unsupported { .. } => "Unsupported",
    }
}

fn digest_of(text: &str) -> String {
    ArtifactDigest::of_bytes(text.as_bytes())
        .as_str()
        .to_string()
}

fn antecedent_identity(antecedent: &Antecedent) -> String {
    digest_of(&antecedent.canonical_encoding())
}

fn subject_identity(subject: &Subject) -> String {
    digest_of(&subject.canonical_encoding())
}

fn verdict_identity(verdict: &Verdict) -> String {
    digest_of(&crate::tools::json::encode(&verdict.to_json()))
}

// ---------------------------------------------------------------------------
// Source snapshots
// ---------------------------------------------------------------------------

/// The sources and a content address for one admission request.
///
/// `label`/`sources` record the theorem identity and the sorted `file:line` set.
/// `canonical` is the canonical encoding of the **antecedent AST** (hypotheses
/// and their structure, including constants), the **subject** and the
/// **witnesses**. `digest` is SHA-256 of `canonical`.
///
/// The digest is a *storage identity*: two requests that differ in a constant
/// (for example `n ≥ 2^29` versus `n ≥ 2^8`) have different digests. It is not a
/// hash of the source file bytes, and it does not prove semantic equivalence.
/// [`SourceSnapshot::from_json`] recomputes the digest and refuses a mismatch;
/// this is not durable or tamper-evident storage, because a writer that rewrites
/// both `canonical` and `digest` produces a different self-consistent record.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SourceSnapshot {
    /// The antecedent label, e.g. `"P01.MLKEMLike.KeyRecovery.Numeric"`.
    pub label: String,
    /// The sorted, de-duplicated `file:line` references cited by the antecedent.
    pub sources: Vec<String>,
    /// The canonical encoding of antecedent AST, subject and witnesses.
    pub canonical: String,
    /// SHA-256 of `canonical`.
    pub digest: String,
}

impl SourceSnapshot {
    /// Build a snapshot from the checkable antecedent, the subject and the
    /// witnesses.
    pub fn of(antecedent: &Antecedent, subject: &Subject, witnesses: &Witnesses) -> Self {
        let mut sources: Vec<String> = antecedent
            .hypotheses()
            .iter()
            .map(|hypothesis| hypothesis.source.to_string())
            .collect();
        sources.sort();
        sources.dedup();
        let canonical = canonical_encoding(antecedent, subject, witnesses);
        let digest = digest_of(&canonical);
        Self {
            label: antecedent.label().to_string(),
            sources,
            canonical,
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
            ("canonical", Json::Str(self.canonical.clone())),
            ("digest", Json::Str(self.digest.clone())),
        ])
    }

    /// Decode from a JSON object, **recomputing** the digest and the source set.
    ///
    /// A stored digest that does not match SHA-256 of `canonical`, or a stored
    /// label/source set that disagrees with the canonical encoding, is refused.
    /// The supplied digest is never trusted on its own.
    pub fn from_json(value: &Json) -> Result<Self, SchemaError> {
        let label = string_field(value, "label")?;
        let sources = string_array(value, "sources")?;
        let canonical = string_field(value, "canonical")?;
        let digest = string_field(value, "digest")?;
        let recomputed = digest_of(&canonical);
        if recomputed != digest {
            return Err(SchemaError::BadDigest(digest));
        }
        let (canonical_label, canonical_sources) = canonical_parts(&canonical)?;
        if canonical_label != label || canonical_sources != sources {
            return Err(SchemaError::BadJson(
                "snapshot label/sources disagree with its canonical encoding".to_string(),
            ));
        }
        Ok(Self {
            label,
            sources,
            canonical,
            digest,
        })
    }
}

/// The canonical encoding of the antecedent AST, subject and witnesses.
fn canonical_encoding(
    antecedent: &Antecedent,
    subject: &Subject,
    witnesses: &Witnesses,
) -> String {
    let value = json_object(vec![
        ("antecedent", antecedent.canonical_json()),
        ("subject", subject.canonical_json()),
        ("witnesses", witnesses.canonical_json()),
    ]);
    crate::tools::json::encode(&value)
}

/// Extract the theorem label and the sorted, de-duplicated source set from a
/// canonical snapshot encoding.
fn canonical_parts(canonical: &str) -> Result<(String, Vec<String>), SchemaError> {
    let value = crate::tools::json::parse(canonical.as_bytes())
        .map_err(|error| SchemaError::BadJson(format!("snapshot canonical encoding: {error}")))?;
    let antecedent = field(&value, "antecedent")?;
    let label = string_field(antecedent, "label")?;
    let hypotheses = field(antecedent, "hypotheses")?
        .as_array()
        .ok_or_else(|| {
            SchemaError::BadJson("antecedent.hypotheses must be an array".to_string())
        })?;
    let mut sources = Vec::with_capacity(hypotheses.len());
    for hypothesis in hypotheses {
        sources.push(string_field(hypothesis, "source")?);
    }
    sources.sort();
    sources.dedup();
    Ok((label, sources))
}

// ---------------------------------------------------------------------------
// Admission state: local record versus effective admission
// ---------------------------------------------------------------------------

/// The admission state **recorded locally** on an [`Issuance`].
///
/// This is the state the last issuance claimed for the claim alone. It is not
/// authoritative: a transitive dependency may be stale or a cited source may
/// have been retired. Consult [`AdmissionLedger::effective_state`] for admission.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RecordedLocalState {
    /// The numeric antecedent was discharged exactly and a capability was supplied.
    Admissible,
    /// A cited source changed or was withdrawn; the claim needs revalidation.
    Stale,
    /// The antecedent was refuted by a checked counter-witness, or a capability
    /// did not bind to this statement/subject/verdict.
    Inadmissible,
    /// The antecedent could not be discharged, or no capability was supplied.
    Unresolved,
}

impl RecordedLocalState {
    /// The wire spelling.
    pub fn as_str(self) -> &'static str {
        match self {
            RecordedLocalState::Admissible => "Admissible",
            RecordedLocalState::Stale => "Stale",
            RecordedLocalState::Inadmissible => "Inadmissible",
            RecordedLocalState::Unresolved => "Unresolved",
        }
    }

    /// Parse the wire spelling.
    pub fn parse(text: &str) -> Result<Self, SchemaError> {
        match text {
            "Admissible" => Ok(RecordedLocalState::Admissible),
            "Stale" => Ok(RecordedLocalState::Stale),
            "Inadmissible" => Ok(RecordedLocalState::Inadmissible),
            "Unresolved" => Ok(RecordedLocalState::Unresolved),
            other => Err(SchemaError::UnknownEnum {
                field: "admission state",
                value: other.to_string(),
            }),
        }
    }
}

/// The **effective** admission state of a claim.
///
/// This is recomputed over the whole support closure (every transitive
/// dependency) and over retired sources. A claim is effectively admissible only
/// when its local record is `Admissible`, every dependency is effectively
/// admissible, and none of the sources in its snapshot is retired without a
/// recorded reauthorisation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EffectiveAdmissionState {
    /// The claim and its whole support closure are admissible.
    Admissible,
    /// A dependency or cited source is stale.
    Stale,
    /// The claim or a dependency is inadmissible.
    Inadmissible,
    /// The claim or a dependency is unresolved.
    Unresolved,
}

impl EffectiveAdmissionState {
    /// The wire spelling.
    pub fn as_str(self) -> &'static str {
        match self {
            EffectiveAdmissionState::Admissible => "Admissible",
            EffectiveAdmissionState::Stale => "Stale",
            EffectiveAdmissionState::Inadmissible => "Inadmissible",
            EffectiveAdmissionState::Unresolved => "Unresolved",
        }
    }

    /// Whether this state is full admission.
    pub fn is_admissible(self) -> bool {
        matches!(self, EffectiveAdmissionState::Admissible)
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
    /// A capability was requested for a verdict that is not `Applicable`.
    NotApplicable {
        /// The verdict kind that was returned.
        verdict: &'static str,
    },
    /// An antecedent cites a retired source with no recorded reauthorisation.
    RetiredSource {
        /// The claim being issued or revalidated.
        claim: String,
        /// The retired source, rendered `file:line`.
        source: String,
    },
    /// A source was not retired, so it cannot be reauthorised.
    UnknownSource(String),
    /// A reauthorisation must carry a non-empty note so it is logged meaningfully.
    EmptyReauthorisationNote,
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
            AdmissionError::NotApplicable { verdict } => write!(
                f,
                "a capability cannot be minted for a {verdict} verdict; only Applicable admits"
            ),
            AdmissionError::RetiredSource { claim, source } => write!(
                f,
                "claim {claim:?} cites retired source {source:?} without a reauthorisation"
            ),
            AdmissionError::UnknownSource(source) => {
                write!(f, "source {source:?} has not been retired and cannot be reauthorised")
            }
            AdmissionError::EmptyReauthorisationNote => {
                write!(f, "a reauthorisation note must not be empty")
            }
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
    /// Classification labels for the cited material. Not authority.
    pub evidence: Vec<EvidenceItem>,
    /// The capability that authorises admission, if the caller has one.
    pub derivation: Option<ValidatedDerivation>,
}

impl Claim {
    /// Build a claim with no admission capability.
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
            derivation: None,
        }
    }

    /// Attach an admission capability (builder style).
    pub fn with_derivation(mut self, derivation: ValidatedDerivation) -> Self {
        self.derivation = Some(derivation);
        self
    }
}

/// A private bundle of the fields an [`Issuance`] is built from.
struct IssuanceDraft {
    state: RecordedLocalState,
    verdict: Verdict,
    evidence: Vec<EvidenceItem>,
    derivation: Option<DerivationRecord>,
    source_snapshot: SourceSnapshot,
    note: String,
}

/// One immutable record in the admission ledger.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Issuance {
    /// The claim this issuance is about.
    pub claim_id: String,
    /// A global, monotonically increasing sequence number.
    pub seq: u64,
    /// The admission state locally recorded at this point in history.
    ///
    /// Non-authoritative: see [`AdmissionLedger::effective_state`].
    pub state: RecordedLocalState,
    /// The verdict the ledger computed, never supplied by the caller.
    pub verdict: Verdict,
    /// The classification labels recorded with the issuance (not authority).
    pub evidence: Vec<EvidenceItem>,
    /// The non-authoritative record of the validated derivation, if one was used.
    pub derivation: Option<DerivationRecord>,
    /// The sources the antecedent cited and the canonical content address.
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
            (
                "derivation",
                match &self.derivation {
                    Some(record) => record.to_json(),
                    None => Json::Null,
                },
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
    ///
    /// This reconstructs a **historical record**. It never mints a
    /// [`ValidatedDerivation`], so a decoded issuance confers no admission; a
    /// consumer that wants admission must issue or revalidate again, which re-runs
    /// the checker.
    pub fn from_json(value: &Json) -> Result<Self, SchemaError> {
        let evidence = crate::episteme::evidence::array_field(value, "evidence")?
            .iter()
            .map(EvidenceItem::from_json)
            .collect::<Result<Vec<_>, _>>()?;
        let derivation = match value.get("derivation") {
            None | Some(Json::Null) => None,
            Some(inner) => Some(DerivationRecord::from_json(inner)?),
        };
        Ok(Self {
            claim_id: string_field(value, "claim_id")?,
            seq: u64_field(value, "seq")?,
            state: RecordedLocalState::parse(&string_field(value, "state")?)?,
            verdict: Verdict::from_json(field(value, "verdict")?)?,
            evidence,
            derivation,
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
// Reauthorisation
// ---------------------------------------------------------------------------

/// A recorded, logged reauthorisation of a retired source.
///
/// Reauthorisation is a separate, explicit operation. It does not by itself
/// restore any claim; each affected claim must still be revalidated.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Reauthorisation {
    /// The reauthorised source, rendered `file:line`.
    pub source: String,
    /// The global sequence number of the log entry.
    pub seq: u64,
    /// A non-empty note explaining the reauthorisation.
    pub note: String,
}

impl Reauthorisation {
    /// Encode as a JSON object.
    pub fn to_json(&self) -> Json {
        json_object(vec![
            ("source", Json::Str(self.source.clone())),
            ("seq", Json::Num(self.seq as f64)),
            ("note", Json::Str(self.note.clone())),
        ])
    }

    /// Decode from a JSON object.
    pub fn from_json(value: &Json) -> Result<Self, SchemaError> {
        Ok(Self {
            source: string_field(value, "source")?,
            seq: u64_field(value, "seq")?,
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
    /// Source identities retired in this ledger.
    retired_sources: BTreeSet<String>,
    /// Retired sources for which an explicit reauthorisation has been recorded.
    reauthorised_sources: BTreeSet<String>,
    /// The logged reauthorisations, oldest first.
    reauthorisations: Vec<Reauthorisation>,
    next_seq: u64,
}

impl AdmissionLedger {
    /// An empty ledger. The first issuance has `seq = 1`.
    pub fn new() -> Self {
        Self {
            issuances: BTreeMap::new(),
            supports: BTreeMap::new(),
            retired_sources: BTreeSet::new(),
            reauthorised_sources: BTreeSet::new(),
            reauthorisations: Vec::new(),
            next_seq: 1,
        }
    }

    /// Issue a claim, running the checker.
    ///
    /// The caller cannot supply a verdict. Admission requires a matching
    /// [`ValidatedDerivation`]; an `Applicable` verdict with no capability is
    /// `Unresolved`, and a capability that does not bind is `Inadmissible`. A
    /// checked violation is recorded as `Inadmissible` (not an error). An
    /// antecedent that cites a retired source without a recorded reauthorisation
    /// is refused.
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
        self.refuse_retired_sources(&claim.id, &claim.antecedent)?;
        let verdict = check(&claim.antecedent, &claim.subject, &claim.witnesses);
        let state = classify_state(
            &verdict,
            &claim.antecedent,
            &claim.subject,
            claim.derivation.as_ref(),
        );
        let snapshot = SourceSnapshot::of(&claim.antecedent, &claim.subject, &claim.witnesses);
        let derivation = claim.derivation.as_ref().map(ValidatedDerivation::record);
        Ok(self.append(
            &claim.id,
            IssuanceDraft {
                state,
                verdict,
                evidence: claim.evidence,
                derivation,
                source_snapshot: snapshot,
                note: "issued".to_string(),
            },
        ))
    }

    /// Revalidate a claim against a possibly-mutated antecedent.
    ///
    /// The ledger re-runs [`check`](crate::episteme::applicability_calculus::check)
    /// on the supplied antecedent, subject and witnesses; it never copies the
    /// previous verdict. It refuses an antecedent that still cites a retired
    /// source unless that source has been explicitly reauthorised. A new issuance
    /// is appended and the earlier history is preserved.
    pub fn revalidate(
        &mut self,
        claim_id: &str,
        new_antecedent: Antecedent,
        subject: Subject,
        witnesses: Witnesses,
        evidence: Vec<EvidenceItem>,
        derivation: Option<ValidatedDerivation>,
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
        self.refuse_retired_sources(claim_id, &new_antecedent)?;
        let verdict = check(&new_antecedent, &subject, &witnesses);
        let state = classify_state(&verdict, &new_antecedent, &subject, derivation.as_ref());
        let snapshot = SourceSnapshot::of(&new_antecedent, &subject, &witnesses);
        let record = derivation.as_ref().map(ValidatedDerivation::record);
        Ok(self.append(
            claim_id,
            IssuanceDraft {
                state,
                verdict,
                evidence,
                derivation: record,
                source_snapshot: snapshot,
                note: "revalidated".to_string(),
            },
        ))
    }

    /// Retire a source: record the identity and mark every claim whose current
    /// snapshot cites it `Stale`.
    ///
    /// Retirement invalidates admission, not the logical theorem. It never
    /// rewrites an earlier issuance and never refutes a verdict; it appends a
    /// `Stale` issuance that retains the last checked verdict for the record. A
    /// claim whose current snapshot does not cite the source is untouched. A
    /// fresh retirement also clears any earlier reauthorisation of the source.
    pub fn retire_source(&mut self, source: &SourceRef) -> RevalidationReport {
        let rendered = source.to_string();
        self.retired_sources.insert(rendered.clone());
        self.reauthorised_sources.remove(&rendered);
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
                    if current.state != RecordedLocalState::Stale {
                        let note = format!(
                            "source {rendered} retired: admission invalidated; \
                             logical theorem unchanged"
                        );
                        self.append(
                            &claim_id,
                            IssuanceDraft {
                                state: RecordedLocalState::Stale,
                                verdict: current.verdict,
                                evidence: current.evidence,
                                derivation: current.derivation,
                                source_snapshot: current.source_snapshot,
                                note,
                            },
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

    /// Record an explicit reauthorisation of a retired source.
    ///
    /// This is a separate, logged operation. It does not by itself restore any
    /// claim; the affected claims must still be revalidated. Only a source that
    /// has been retired can be reauthorised.
    pub fn reauthorise_source(
        &mut self,
        source: &SourceRef,
        note: impl Into<String>,
    ) -> Result<Reauthorisation, AdmissionError> {
        let rendered = source.to_string();
        if !self.retired_sources.contains(&rendered) {
            return Err(AdmissionError::UnknownSource(rendered));
        }
        let note = note.into();
        if note.trim().is_empty() {
            return Err(AdmissionError::EmptyReauthorisationNote);
        }
        let seq = self.next_seq;
        self.next_seq += 1;
        let reauthorisation = Reauthorisation {
            source: rendered.clone(),
            seq,
            note,
        };
        self.reauthorisations.push(reauthorisation.clone());
        self.reauthorised_sources.insert(rendered);
        Ok(reauthorisation)
    }

    /// The logged reauthorisations, oldest first.
    pub fn reauthorisations(&self) -> &[Reauthorisation] {
        &self.reauthorisations
    }

    /// Whether a source has been retired in this ledger.
    pub fn is_source_retired(&self, source: &SourceRef) -> bool {
        self.retired_sources.contains(&source.to_string())
    }

    /// The retired source identities, sorted.
    pub fn retired_sources(&self) -> Vec<String> {
        self.retired_sources.iter().cloned().collect()
    }

    /// Refuse an antecedent that cites a retired source without a recorded
    /// reauthorisation.
    fn refuse_retired_sources(
        &self,
        claim_id: &str,
        antecedent: &Antecedent,
    ) -> Result<(), AdmissionError> {
        let mut cited: Vec<String> = antecedent
            .hypotheses()
            .iter()
            .map(|hypothesis| hypothesis.source.to_string())
            .filter(|source| {
                self.retired_sources.contains(source)
                    && !self.reauthorised_sources.contains(source)
            })
            .collect();
        cited.sort();
        cited.dedup();
        if let Some(source) = cited.into_iter().next() {
            return Err(AdmissionError::RetiredSource {
                claim: claim_id.to_string(),
                source,
            });
        }
        Ok(())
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

    /// Whether `claim_id` and its whole support closure are effectively
    /// admissible.
    pub fn is_well_founded(&self, claim_id: &str) -> Result<bool, AdmissionError> {
        Ok(self.effective_state(claim_id)?.is_admissible())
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

    /// The admission state **recorded locally** on the last issuance.
    ///
    /// This is deliberately non-authoritative: it does not see a stale
    /// transitive dependency or a retired source. Use [`Self::effective_state`]
    /// for an admission decision.
    pub fn recorded_local_state(
        &self,
        claim_id: &str,
    ) -> Result<RecordedLocalState, AdmissionError> {
        self.current(claim_id)
            .map(|issuance| issuance.state)
            .ok_or_else(|| AdmissionError::UnknownClaim(claim_id.to_string()))
    }

    /// The **effective** admission state, recomputed over the whole support
    /// closure and over retired sources.
    ///
    /// A claim is effectively admissible only when its local record is
    /// `Admissible`, every transitive dependency is effectively admissible, and
    /// no source in its snapshot is retired without a recorded reauthorisation.
    /// The join is `Inadmissible > Stale > Unresolved > Admissible`.
    pub fn effective_state(
        &self,
        claim_id: &str,
    ) -> Result<EffectiveAdmissionState, AdmissionError> {
        let mut memo = BTreeMap::new();
        let mut visiting = BTreeSet::new();
        self.effective_state_with(claim_id, &mut memo, &mut visiting)
    }

    fn effective_state_with(
        &self,
        claim_id: &str,
        memo: &mut BTreeMap<String, EffectiveAdmissionState>,
        visiting: &mut BTreeSet<String>,
    ) -> Result<EffectiveAdmissionState, AdmissionError> {
        if let Some(state) = memo.get(claim_id) {
            return Ok(*state);
        }
        let current = self
            .current(claim_id)
            .ok_or_else(|| AdmissionError::UnknownClaim(claim_id.to_string()))?;
        // Cycles cannot exist by construction; fail closed if one is observed.
        if !visiting.insert(claim_id.to_string()) {
            return Ok(EffectiveAdmissionState::Inadmissible);
        }
        let mut state = self.local_effective_state(current);
        for dependency in self.dependencies_of(claim_id) {
            let dependency_state = self.effective_state_with(&dependency, memo, visiting)?;
            state = join_effective(state, dependency_state);
        }
        visiting.remove(claim_id);
        memo.insert(claim_id.to_string(), state);
        Ok(state)
    }

    fn local_effective_state(&self, issuance: &Issuance) -> EffectiveAdmissionState {
        match issuance.state {
            RecordedLocalState::Admissible => {
                let blocked = issuance.source_snapshot.sources.iter().any(|source| {
                    self.retired_sources.contains(source)
                        && !self.reauthorised_sources.contains(source)
                });
                if blocked {
                    EffectiveAdmissionState::Stale
                } else {
                    EffectiveAdmissionState::Admissible
                }
            }
            RecordedLocalState::Stale => EffectiveAdmissionState::Stale,
            RecordedLocalState::Inadmissible => EffectiveAdmissionState::Inadmissible,
            RecordedLocalState::Unresolved => EffectiveAdmissionState::Unresolved,
        }
    }

    /// All issued claim ids, sorted.
    pub fn claim_ids(&self) -> Vec<String> {
        self.issuances.keys().cloned().collect()
    }

    fn append(&mut self, claim_id: &str, draft: IssuanceDraft) -> Issuance {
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
            state: draft.state,
            verdict: draft.verdict,
            evidence: draft.evidence,
            derivation: draft.derivation,
            source_snapshot: draft.source_snapshot,
            supersedes,
            note: draft.note,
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

fn classify_state(
    verdict: &Verdict,
    antecedent: &Antecedent,
    subject: &Subject,
    derivation: Option<&ValidatedDerivation>,
) -> RecordedLocalState {
    match verdict {
        Verdict::Applicable { .. } => match derivation {
            // Admission authority is the capability, never the classification
            // labels. The capability must bind to this statement, subject and
            // verdict under the current checker identity.
            Some(token) if token.binds(antecedent, subject, verdict) => {
                RecordedLocalState::Admissible
            }
            Some(_) => RecordedLocalState::Inadmissible,
            None => RecordedLocalState::Unresolved,
        },
        Verdict::Inapplicable { .. } => RecordedLocalState::Inadmissible,
        Verdict::Unresolved { .. } | Verdict::Unsupported { .. } => {
            RecordedLocalState::Unresolved
        }
    }
}

fn join_effective(
    lhs: EffectiveAdmissionState,
    rhs: EffectiveAdmissionState,
) -> EffectiveAdmissionState {
    fn rank(state: EffectiveAdmissionState) -> u8 {
        match state {
            EffectiveAdmissionState::Admissible => 0,
            EffectiveAdmissionState::Unresolved => 1,
            EffectiveAdmissionState::Stale => 2,
            EffectiveAdmissionState::Inadmissible => 3,
        }
    }
    if rank(lhs) >= rank(rhs) {
        lhs
    } else {
        rhs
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

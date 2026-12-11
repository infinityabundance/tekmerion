//! Failure-driven mathematical discovery: typed failure records, a failure
//! graph, and a negative-knowledge registry.
//!
//! # Exploration plane only
//!
//! This module is **exploration-plane data**. It is not integrated into DSFB,
//! the emitter, the native verdict path, or any production API, and nothing here
//! is called by the trusted checker. There is no kernel call, no proof run, and
//! no certificate: a [`FailureEvent`] is an observation about an attempt, a
//! [`Diagnosis`] is a later reading of that observation, and a
//! [`NegativeKnowledge`] entry is either a domain-scoped exclusion backed by a
//! certified impossibility or a scheduling hint backed by repeated failure.
//!
//! # A failure is a research object, not a log line
//!
//! Operational events, mathematical residuals and epistemic defeaters are kept
//! distinct. A [`FailureOutcome`] records **what happened**, not **what it
//! means**. Meaning is added by [`FailureOutcome::classify`] and by separately
//! appended [`Diagnosis`] records. An observation is immutable: a later,
//! corrected reading names the diagnosis it `Corrects` or `Supersedes` and never
//! edits the event. [`FailureLedger::diagnose`] appends; it cannot mutate.
//!
//! # Classification may not claim more than the record
//!
//! [`Classification`] always carries the evidence it rests on and a confidence.
//! Two rules are enforced by the classifier and by tests:
//!
//! * Resource exhaustion is an operational limit. It is **not** a false theorem,
//!   a mathematical residual, or a refutation.
//! * A counterexample is a [`FailureKind::VerifiedCounterexample`] only when its
//!   validation names a checker **and** the domain checked. An unvalidated or
//!   rejected witness is a [`FailureKind::MissingWitness`], not a refutation.
//!
//! # The taxonomy
//!
//! The brief's phrase list names fourteen objects:
//! mathematical residual, missing premise, incorrect invariant, missing range
//! bound, missing witness, representation mismatch, semantic gap, abstraction
//! gap, verified counterexample, tactic failure, resource exhaustion,
//! implementation defect, assurance refusal, and regression. This module keeps
//! the first thirteen as [`FailureKind`] causes. `regression` is not a cause: it
//! is a temporal relation between attempts, so it is modelled by
//! [`FailureEdgeKind::RecursIn`] (a failure that recurs) together with
//! [`FailureEdgeKind::Supersedes`] / [`FailureEdgeKind::InvalidatedBy`], not as a
//! fourteenth cause.
//!
//! # Evidence authority
//!
//! Evidence is typed by [`EvidenceAuthority`] at three levels:
//!
//! * [`EvidenceAuthority::Observed`] records that something was seen. It is the
//!   default for [`Evidence::new`] and establishes nothing on its own.
//! * [`EvidenceAuthority::Validated`] records that an independent validation
//!   produced or confirmed the item. It may establish a graph edge, but it never
//!   excludes a candidate.
//! * [`EvidenceAuthority::CertifiedExclusion`] is a certified refutation of an
//!   exact proposition. It is the only authority that can support an exclusion.
//!   It cannot be built from a bare pair of hex strings: it requires a
//!   [`CertifiedExclusion`] token, which only [`certify_refutation`] mints from a
//!   trusted checked verdict and an exact [`ExclusionScope`] in a
//!   [`SemanticContext`].
//!
//! # The checked verdict is the only authority
//!
//! A [`CertifiedExclusion`] is reachable only through three steps:
//!
//! 1. A [`CheckedVerdict`](crate::tools::verdict::CheckedVerdict) is produced by
//!    the trusted verdict boundary
//!    ([`adjudicate`](crate::tools::verdict::adjudicate)). Its fields are private:
//!    ordinary calling code cannot fabricate one.
//! 2. [`CheckedRefutation::from_verdict`] consumes that verdict and verifies its
//!    axiom mask, hypothesis count and free-variable count, and binds the
//!    verdict's conclusion digest plus caller-supplied semantic-context and
//!    artifact digests.
//! 3. [`certify_refutation`] binds the checked refutation to an
//!    [`ExclusionScope`] and a [`SemanticContext`], refusing a candidate-only
//!    scope and any digest that disagrees with the verdict.
//!
//! A [`CheckedVerdictRecord`] is retained only as replay data. It has public
//! fields and can be serialised, but it cannot mint [`CheckedEvidence`] or a
//! [`CertifiedExclusion`]: [`CheckedEvidence::from_record`] always refuses.
//! [`validate_refutation`] is likewise only an *observation* path.
//!
//! This is an in-process API discipline, **not** a cryptographic boundary. It
//! stops accidental forgery and authority laundering by ordinary calling code;
//! it does not stop a determined module that fabricates a fully consistent
//! transcript, nor `unsafe` code. The only authority is the trusted checked
//! verdict.
//!
//! # Edge authority
//!
//! A [`FailureEdge`] is a [`EdgeStatus::Hypothesis`] until independently
//! established. [`FailureGraph::add_edge`] stores an edge exactly as given; it
//! never promotes a hypothesis. Promotion is the separate, explicit
//! [`FailureGraph::establish`], which requires at least one `Validated` or
//! `CertifiedExclusion` evidence item and an existing hypothesis. An
//! observation-only or empty evidence vector is refused and the edge stays a
//! hypothesis. [`FailureGraph::causes`] reads established `CausedBy` edges only.
//!
//! # Negative knowledge authority split and exact scope
//!
//! [`NegativeKnowledge`] distinguishes [`Authority::CertifiedImpossibility`],
//! which may exclude candidates its [`ExclusionScope`] covers, from
//! [`Authority::EmpiricalStrategyFailure`], which may only affect scheduling.
//! [`NegativeKnowledgeRegistry::may_exclude`] and
//! [`NegativeKnowledgeRegistry::decision`] share one `exclusion_decision` guard.
//! It returns true only for a certified impossibility whose domain matches
//! **and** whose scope identifies a proposition and covers this exact candidate:
//! the proposition digest matches, or the candidate carries a typed
//! [`MembershipProof`] for the named class. A candidate id may narrow a scope but
//! never certify one on its own. The candidate's declared semantic-context
//! digest must equal the certification's context; a candidate with no context is
//! fail-closed. A same-domain candidate in a different class is never excluded. A
//! certified impossibility of one proposition never refutes a different
//! proposition in the same domain. An empirical failure always returns false and
//! contributes a scheduling weight instead. Domain matching is exact: no
//! domain-subsumption is inferred without a proved inclusion certificate.

use std::collections::{BTreeMap, BTreeSet};

use crate::tools::json::{encode, Json};
use crate::tools::verdict::{CheckedVerdict, FOUNDATIONAL_AXIOM_MASK};

macro_rules! id_type {
    ($(#[$meta:meta])* $name:ident) => {
        $(#[$meta])*
        #[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
        pub struct $name(String);

        impl $name {
            /// Mint an identifier from any string-like value.
            pub fn new(value: impl Into<String>) -> Self {
                Self(value.into())
            }

            /// The identifier as a string slice.
            pub fn as_str(&self) -> &str {
                &self.0
            }

            /// Whether the identifier is the empty string.
            pub fn is_empty(&self) -> bool {
                self.0.is_empty()
            }
        }

        impl std::fmt::Display for $name {
            fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                f.write_str(&self.0)
            }
        }

        impl From<&str> for $name {
            fn from(value: &str) -> Self {
                Self(value.to_string())
            }
        }

        impl From<String> for $name {
            fn from(value: String) -> Self {
                Self(value)
            }
        }
    };
}

id_type!(
    /// The identity of one observation.
    FailureId
);
id_type!(
    /// The attempt that produced an observation.
    AttemptId
);
id_type!(
    /// The identity of a parent event in the attempt tree.
    EventId
);
id_type!(
    /// The obligation an observation is about.
    ObligationId
);
id_type!(
    /// The semantic context in which the observation was made.
    SemanticContextId
);
id_type!(
    /// The backend that produced the observation.
    BackendId
);
id_type!(
    /// The proof state immediately before the failed operation.
    ProofStateId
);
id_type!(
    /// An opaque handle to a typed `residual::Residual` recorded elsewhere.
    ///
    /// This module deliberately does not re-implement the residual taxonomy in
    /// [`crate::tools::residual`]; the handle names an existing residual and the
    /// failure layer never parses residual text.
    ResidualId
);
id_type!(
    /// The identity of an appended diagnosis.
    DiagnosisId
);
id_type!(
    /// The identity of one negative-knowledge entry.
    KnowledgeId
);

// ---------------------------------------------------------------------------
// Confidence and evidence
// ---------------------------------------------------------------------------

/// How strongly a classification is supported by its record.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Confidence {
    /// The record is consistent with the kind but does not establish it.
    Low,
    /// The record names the kind but some field is missing or untyped.
    Medium,
    /// The record carries the fields the kind requires.
    High,
}

impl Confidence {
    /// A stable lowercase tag for records.
    pub fn as_str(self) -> &'static str {
        match self {
            Confidence::Low => "low",
            Confidence::Medium => "medium",
            Confidence::High => "high",
        }
    }
}

/// Where one piece of evidence came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum EvidenceSource {
    /// The recorded outcome itself.
    RecordedOutcome,
    /// A witness validation record.
    Validation,
    /// The event's provenance.
    Provenance,
    /// A typed residual handle.
    Residual,
    /// A failure-graph edge.
    GraphEdge,
    /// A negative-knowledge entry.
    NegativeKnowledge,
    /// A synthetic typed fixture, explicitly not a kernel result.
    SyntheticFixture,
    /// The failed operation.
    Operation,
}

impl EvidenceSource {
    /// A stable lowercase tag for records.
    pub fn as_str(self) -> &'static str {
        match self {
            EvidenceSource::RecordedOutcome => "recorded_outcome",
            EvidenceSource::Validation => "validation",
            EvidenceSource::Provenance => "provenance",
            EvidenceSource::Residual => "residual",
            EvidenceSource::GraphEdge => "graph_edge",
            EvidenceSource::NegativeKnowledge => "negative_knowledge",
            EvidenceSource::SyntheticFixture => "synthetic_fixture",
            EvidenceSource::Operation => "operation",
        }
    }
}

/// How much authority one piece of evidence carries.
///
/// The levels are ordered from weakest to strongest. Only [`Validated`] and
/// [`CertifiedExclusion`] may establish a graph edge; only
/// [`CertifiedExclusion`] may support a candidate exclusion.
///
/// [`Validated`]: EvidenceAuthority::Validated
/// [`CertifiedExclusion`]: EvidenceAuthority::CertifiedExclusion
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub enum EvidenceAuthority {
    /// The item was merely observed; it establishes nothing.
    #[default]
    Observed,
    /// An independent validation produced or confirmed the item.
    Validated,
    /// A certified refutation of an exact proposition.
    CertifiedExclusion,
}

impl EvidenceAuthority {
    /// A stable lowercase tag for records.
    pub fn as_str(self) -> &'static str {
        match self {
            EvidenceAuthority::Observed => "observed",
            EvidenceAuthority::Validated => "validated",
            EvidenceAuthority::CertifiedExclusion => "certified_exclusion",
        }
    }

    /// Whether this authority is strong enough to establish a graph edge.
    pub fn establishes_edge(self) -> bool {
        matches!(
            self,
            EvidenceAuthority::Validated | EvidenceAuthority::CertifiedExclusion
        )
    }
}

// ---------------------------------------------------------------------------
// Checked refutations and the exclusion authority
// ---------------------------------------------------------------------------

/// The terminal status of a checker run that adjudicated a refutation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum RefutationStatus {
    /// The checker finished and accepted the certificate.
    Checked,
    /// The checker refused the certificate.
    Refused,
    /// The checker ran out of time.
    Timeout,
    /// The checker hit its resource cap.
    Capped,
}

impl RefutationStatus {
    /// A stable lowercase tag for records.
    pub fn as_str(self) -> &'static str {
        match self {
            RefutationStatus::Checked => "checked",
            RefutationStatus::Refused => "refused",
            RefutationStatus::Timeout => "timeout",
            RefutationStatus::Capped => "capped",
        }
    }

    /// Parse a tag produced by [`RefutationStatus::as_str`].
    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "checked" => Some(RefutationStatus::Checked),
            "refused" => Some(RefutationStatus::Refused),
            "timeout" => Some(RefutationStatus::Timeout),
            "capped" => Some(RefutationStatus::Capped),
            _ => None,
        }
    }
}

/// Why a record, scope, or context was refused.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Refusal {
    /// The record's terminal status was not exactly `checked`.
    StatusNotChecked(String),
    /// The axiom mask was not the foundational mask.
    NonFoundationalAxiomMask(Vec<u32>),
    /// The checked conclusion retained undischarged hypotheses.
    UndischargedHypotheses(usize),
    /// The checked conclusion retained free variables.
    FreeVariables(usize),
    /// A required digest is missing or is not 64 lowercase hex characters.
    MalformedDigest {
        /// The record field that failed.
        field: &'static str,
        /// The offending value.
        value: String,
    },
    /// Two digest-bearing fields disagree.
    DigestMismatch {
        /// The field that disagreed.
        field: &'static str,
        /// The digest the checked record carried.
        expected: String,
        /// The digest supplied by the scope or context.
        found: String,
    },
    /// The exclusion scope names no proposition, candidate, or class.
    EmptyScope,
    /// A class-scoped exclusion does not bind the class key to the refutation.
    ClassKeyMismatch {
        /// The class key declared by the scope.
        class_key: String,
        /// The proposition the checked record refuted.
        refuted: String,
    },
    /// A metadata-only [`CheckedVerdictRecord`] cannot mint checked authority.
    MetadataOnlyRecord,
    /// The scope names only a candidate id, which does not identify a
    /// proposition. Candidate ids may narrow a scope but never certify one.
    CandidateOnlyScope,
}

impl std::fmt::Display for Refusal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Refusal::StatusNotChecked(status) => {
                write!(
                    f,
                    "refutation refused: verdict status {status:?} is not \"checked\""
                )
            }
            Refusal::NonFoundationalAxiomMask(mask) => write!(
                f,
                "refutation refused: axiom mask {mask:?} is not the foundational mask"
            ),
            Refusal::UndischargedHypotheses(count) => {
                write!(f, "refutation refused: {count} undischarged hypotheses")
            }
            Refusal::FreeVariables(count) => {
                write!(f, "refutation refused: {count} free variables")
            }
            Refusal::MalformedDigest { field, value } => {
                write!(
                    f,
                    "refutation refused: {field} {value:?} is not 64 lowercase hex"
                )
            }
            Refusal::DigestMismatch {
                field,
                expected,
                found,
            } => write!(
                f,
                "refutation refused: {field} {found:?} does not match {expected:?}"
            ),
            Refusal::EmptyScope => {
                write!(f, "refutation refused: the exclusion scope is empty")
            }
            Refusal::ClassKeyMismatch { class_key, refuted } => write!(
                f,
                "refutation refused: class key {class_key:?} does not bind refuted proposition \
                 {refuted:?}"
            ),
            Refusal::MetadataOnlyRecord => write!(
                f,
                "refutation refused: a metadata-only verdict record cannot mint checked \
                 evidence; use the trusted checked verdict"
            ),
            Refusal::CandidateOnlyScope => write!(
                f,
                "refutation refused: a candidate id alone does not identify a proposition"
            ),
        }
    }
}

/// The terminal record of a checker run that adjudicated a refutation.
///
/// This type is retained for JSON and replay only. Its fields are public so a
/// caller can serialise a record it received from a checker, but possessing a
/// record is **not** authority: it cannot mint [`CheckedEvidence`] or a
/// [`CertifiedExclusion`]. The authority path starts at a trusted
/// [`CheckedVerdict`], consumed by [`CheckedRefutation::from_verdict`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CheckedVerdictRecord {
    /// The checker's terminal status.
    pub status: RefutationStatus,
    /// The theorem's own axiom stamp.
    pub axiom_mask: Vec<u32>,
    /// The number of undischarged hypotheses on the checked conclusion.
    pub hyp: usize,
    /// The number of free variables in the checked conclusion.
    pub frees: usize,
    /// SHA-256 of the checked certificate.
    pub certificate_digest: String,
    /// SHA-256 of the canonical proposition the certificate refutes.
    pub proposition_digest: String,
    /// SHA-256 of the semantic context the certificate was checked in.
    pub semantics_digest: String,
    /// SHA-256 of the object or artifact the certificate is about.
    pub artifact_digest: String,
}

/// A token proving that a trusted [`CheckedVerdict`] passed the checked-verdict
/// gate.
///
/// It can only be minted by [`CheckedEvidence::from_verdict`]. It authorises a
/// [`EvidenceAuthority::Validated`] item, which may establish a graph edge but
/// never excludes a candidate.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CheckedEvidence {
    certificate_digest: String,
    proposition_digest: String,
    semantics_digest: String,
    artifact_digest: String,
}

impl CheckedEvidence {
    /// Mint a checked-evidence token from a trusted checked verdict.
    ///
    /// The verdict must carry the foundational axiom mask and no undischarged
    /// hypotheses or free variables. `statement_digest` must equal the verdict's
    /// conclusion digest; `semantics_digest` and `artifact_digest` are additional
    /// bindings supplied by the caller and must be 64-character lowercase hex.
    pub fn from_verdict(
        verdict: &CheckedVerdict,
        semantics_digest: impl Into<String>,
        artifact_digest: impl Into<String>,
        statement_digest: impl Into<String>,
    ) -> Result<Self, Refusal> {
        let semantics_digest = semantics_digest.into();
        let artifact_digest = artifact_digest.into();
        let statement_digest = statement_digest.into();

        if verdict.axiom_mask() != FOUNDATIONAL_AXIOM_MASK {
            return Err(Refusal::NonFoundationalAxiomMask(
                verdict.axiom_mask().to_vec(),
            ));
        }
        if verdict.hypothesis_count() != 0 {
            return Err(Refusal::UndischargedHypotheses(verdict.hypothesis_count()));
        }
        if verdict.free_variable_count() != 0 {
            return Err(Refusal::FreeVariables(verdict.free_variable_count()));
        }
        for (field, value) in [
            ("statement_digest", statement_digest.as_str()),
            ("semantics_digest", semantics_digest.as_str()),
            ("artifact_digest", artifact_digest.as_str()),
            ("certificate_digest", verdict.answer_sha256()),
            ("proposition_digest", verdict.conclusion_sha256()),
        ] {
            if !is_sha256_hex(value) {
                return Err(Refusal::MalformedDigest {
                    field,
                    value: value.to_string(),
                });
            }
        }
        if statement_digest != verdict.conclusion_sha256() {
            return Err(Refusal::DigestMismatch {
                field: "statement_digest",
                expected: verdict.conclusion_sha256().to_string(),
                found: statement_digest,
            });
        }
        Ok(Self {
            certificate_digest: verdict.answer_sha256().to_string(),
            proposition_digest: verdict.conclusion_sha256().to_string(),
            semantics_digest,
            artifact_digest,
        })
    }

    /// Retained only to refuse the old metadata-only path.
    ///
    /// A [`CheckedVerdictRecord`] is replay data, not a checked verdict, so it
    /// can never mint checked evidence.
    pub fn from_record(_record: &CheckedVerdictRecord) -> Result<Self, Refusal> {
        Err(Refusal::MetadataOnlyRecord)
    }

    /// The checked certificate digest.
    pub fn certificate_digest(&self) -> &str {
        &self.certificate_digest
    }

    /// The checked proposition digest.
    pub fn proposition_digest(&self) -> &str {
        &self.proposition_digest
    }

    /// The checked semantic-context digest.
    pub fn semantics_digest(&self) -> &str {
        &self.semantics_digest
    }

    /// The checked artifact digest.
    pub fn artifact_digest(&self) -> &str {
        &self.artifact_digest
    }
}

/// A checked refutation: a trusted [`CheckedVerdict`] that passed every gate.
///
/// It can only be minted by [`CheckedRefutation::from_verdict`]. It always
/// carries the verdict's conclusion digest, the checked answer digest, and the
/// caller-supplied semantic-context and artifact digests. This is an in-process
/// API discipline, not a cryptographic boundary.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CheckedRefutation {
    evidence: CheckedEvidence,
}

impl CheckedRefutation {
    /// Validate `verdict` and mint a checked refutation.
    pub fn from_verdict(
        verdict: &CheckedVerdict,
        semantics_digest: impl Into<String>,
        artifact_digest: impl Into<String>,
        statement_digest: impl Into<String>,
    ) -> Result<Self, Refusal> {
        Ok(Self {
            evidence: CheckedEvidence::from_verdict(
                verdict,
                semantics_digest,
                artifact_digest,
                statement_digest,
            )?,
        })
    }

    /// Retained only to refuse the old metadata-only path.
    pub fn from_record(_record: &CheckedVerdictRecord) -> Result<Self, Refusal> {
        Err(Refusal::MetadataOnlyRecord)
    }

    /// The checked certificate digest, which is the digest an exclusion names.
    pub fn certificate_digest(&self) -> &str {
        self.evidence.certificate_digest()
    }

    /// The exact proposition digest the record refuted.
    pub fn proposition_digest(&self) -> &str {
        self.evidence.proposition_digest()
    }

    /// The semantic-context digest the record was checked in.
    pub fn semantics_digest(&self) -> &str {
        self.evidence.semantics_digest()
    }

    /// The artifact digest the record is about.
    pub fn artifact_digest(&self) -> &str {
        self.evidence.artifact_digest()
    }
}

/// The canonical semantic context a refutation is certified in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SemanticContext {
    digest: String,
}

impl SemanticContext {
    /// Wrap a semantic-context digest. The digest is validated by
    /// [`certify_refutation`], not here.
    pub fn new(digest: impl Into<String>) -> Self {
        Self {
            digest: digest.into(),
        }
    }

    /// The semantic-context digest.
    pub fn digest(&self) -> &str {
        &self.digest
    }
}

/// A checked refutation bound to an exact [`ExclusionScope`] and semantic
/// context.
///
/// Only [`certify_refutation`] mints one, and only this token can produce
/// [`EvidenceAuthority::CertifiedExclusion`] evidence.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CertifiedExclusion {
    certificate_digest: String,
    proposition_digest: String,
    semantics_digest: String,
    artifact_digest: String,
    scope: ExclusionScope,
}

impl CertifiedExclusion {
    /// The certificate digest the exclusion is bound to.
    pub fn certificate_digest(&self) -> &str {
        &self.certificate_digest
    }

    /// The exact proposition the exclusion refutes.
    pub fn proposition_digest(&self) -> &str {
        &self.proposition_digest
    }

    /// The semantic context the refutation was checked in.
    pub fn semantics_digest(&self) -> &str {
        &self.semantics_digest
    }

    /// The artifact the refutation is about.
    pub fn artifact_digest(&self) -> &str {
        &self.artifact_digest
    }

    /// The exact scope the exclusion covers.
    pub fn scope(&self) -> &ExclusionScope {
        &self.scope
    }
}

/// Bind a checked refutation to an exact scope and context.
///
/// Every digest the scope or context supplies must agree with the checked
/// verdict: the context digest is the refutation's semantic-context digest, a
/// proposition selector is the verdict's conclusion digest, and a class key is
/// the refuted proposition. A scope that names only a candidate id is refused:
/// candidate ids narrow a scope but never identify a proposition. An empty scope
/// is refused, so a checked verdict alone never excludes anything.
pub fn certify_refutation(
    checked: &CheckedRefutation,
    scope: &ExclusionScope,
    context: &SemanticContext,
) -> Result<CertifiedExclusion, Refusal> {
    if scope.is_empty() {
        return Err(Refusal::EmptyScope);
    }
    if !scope.identifies_proposition() {
        return Err(Refusal::CandidateOnlyScope);
    }
    if !is_sha256_hex(context.digest()) {
        return Err(Refusal::MalformedDigest {
            field: "semantics_digest",
            value: context.digest().to_string(),
        });
    }
    if context.digest() != checked.semantics_digest() {
        return Err(Refusal::DigestMismatch {
            field: "semantics_digest",
            expected: checked.semantics_digest().to_string(),
            found: context.digest().to_string(),
        });
    }
    if let Some(digest) = &scope.proposition_digest {
        if digest != checked.proposition_digest() {
            return Err(Refusal::DigestMismatch {
                field: "proposition_digest",
                expected: checked.proposition_digest().to_string(),
                found: digest.clone(),
            });
        }
    }
    if let Some(class) = &scope.candidate_class {
        if class.member_key != checked.proposition_digest() {
            return Err(Refusal::ClassKeyMismatch {
                class_key: class.member_key.clone(),
                refuted: checked.proposition_digest().to_string(),
            });
        }
    }
    Ok(CertifiedExclusion {
        certificate_digest: checked.certificate_digest().to_string(),
        proposition_digest: checked.proposition_digest().to_string(),
        semantics_digest: checked.semantics_digest().to_string(),
        artifact_digest: checked.artifact_digest().to_string(),
        scope: scope.clone(),
    })
}

/// A bare, observed pair of digests.
///
/// It is **not** a certificate and carries only observation authority: it can
/// never produce a [`CertifiedExclusion`] or
/// [`EvidenceAuthority::CertifiedExclusion`] evidence.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ObservedRefutation {
    certificate_digest: String,
    proposition_digest: String,
}

impl ObservedRefutation {
    /// The observed certificate digest.
    pub fn certificate_digest(&self) -> &str {
        &self.certificate_digest
    }

    /// The observed proposition digest.
    pub fn proposition_digest(&self) -> &str {
        &self.proposition_digest
    }

    /// Observation authority; this claim never excludes.
    pub fn authority(&self) -> EvidenceAuthority {
        EvidenceAuthority::Observed
    }
}

/// Record an observed pair of digests.
///
/// Kept for compatibility with the old refutation path. It checks only that
/// both strings are non-empty, even-length lowercase hex; that is **not**
/// validation of a certificate or a proposition, and the result carries
/// observation authority only. To certify a refutation use
/// [`CheckedRefutation::from_verdict`] and [`certify_refutation`].
pub fn validate_refutation(
    certificate_digest: impl AsRef<str>,
    proposition_digest: impl AsRef<str>,
) -> Result<ObservedRefutation, String> {
    let certificate_digest = certificate_digest.as_ref().trim();
    let proposition_digest = proposition_digest.as_ref().trim();
    if certificate_digest.is_empty() {
        return Err("observed refutation refused: certificate digest is empty".to_string());
    }
    if !is_lower_hex(certificate_digest) {
        return Err(format!(
            "observed refutation refused: certificate digest {certificate_digest:?} is not \
             even-length lowercase hex"
        ));
    }
    if proposition_digest.is_empty() {
        return Err("observed refutation refused: proposition digest is empty".to_string());
    }
    if !is_lower_hex(proposition_digest) {
        return Err(format!(
            "observed refutation refused: proposition digest {proposition_digest:?} is not \
             even-length lowercase hex"
        ));
    }
    Ok(ObservedRefutation {
        certificate_digest: certificate_digest.to_string(),
        proposition_digest: proposition_digest.to_string(),
    })
}

fn is_lower_hex(value: &str) -> bool {
    !value.is_empty()
        && value.len() % 2 == 0
        && value
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
}

fn is_sha256_hex(value: &str) -> bool {
    value.len() == 64
        && value
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
}

/// One typed evidence item: where it came from, what it says, and how much
/// authority it carries.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Evidence {
    pub source: EvidenceSource,
    pub detail: String,
    authority: EvidenceAuthority,
    certification: Option<CertifiedExclusion>,
}

impl Evidence {
    /// Construct an observed evidence item.
    ///
    /// Observation alone never establishes a graph edge and never excludes a
    /// candidate.
    pub fn new(source: EvidenceSource, detail: impl Into<String>) -> Self {
        Self {
            source,
            detail: detail.into(),
            authority: EvidenceAuthority::Observed,
            certification: None,
        }
    }

    /// Construct an independently validated evidence item from a checked token.
    ///
    /// A checked token can only be produced by [`CheckedEvidence::from_verdict`],
    /// which consumes a trusted [`CheckedVerdict`]. There is no public string
    /// constructor that raises authority.
    pub fn validated_by(
        checked: &CheckedEvidence,
        source: EvidenceSource,
        detail: impl Into<String>,
    ) -> Self {
        debug_assert!(
            !checked.certificate_digest().is_empty(),
            "a CheckedEvidence always names a certificate"
        );
        Self {
            source,
            detail: detail.into(),
            authority: EvidenceAuthority::Validated,
            certification: None,
        }
    }

    /// Construct a certified-exclusion item from a certified exclusion token.
    ///
    /// The token can only be produced by [`certify_refutation`].
    pub fn certified_exclusion(
        source: EvidenceSource,
        exclusion: &CertifiedExclusion,
        detail: impl Into<String>,
    ) -> Self {
        debug_assert!(
            !exclusion.proposition_digest().is_empty(),
            "a CertifiedExclusion always names a proposition"
        );
        Self {
            source,
            detail: detail.into(),
            authority: EvidenceAuthority::CertifiedExclusion,
            certification: Some(exclusion.clone()),
        }
    }

    /// The authority this item carries.
    pub fn authority(&self) -> EvidenceAuthority {
        self.authority
    }

    /// The certified exclusion this item carries, if any.
    pub fn certification(&self) -> Option<&CertifiedExclusion> {
        self.certification.as_ref()
    }

    /// Whether this item is strong enough to establish a graph edge.
    pub fn establishes_edge(&self) -> bool {
        self.authority.establishes_edge()
    }

    /// A deterministic JSON object for receipts.
    pub fn to_json(&self) -> Json {
        let mut entries = vec![
            ("source", string(self.source.as_str())),
            ("detail", string(self.detail.as_str())),
            ("authority", string(self.authority.as_str())),
        ];
        if let Some(certified) = &self.certification {
            entries.push(("certificate_digest", string(certified.certificate_digest())));
            entries.push(("proposition_digest", string(certified.proposition_digest())));
            entries.push(("semantics_digest", string(certified.semantics_digest())));
            entries.push(("artifact_digest", string(certified.artifact_digest())));
            entries.push(("scope", certified.scope().to_json()));
        }
        object(entries)
    }
}

/// A classification of an observation, with the evidence that supports it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Classification {
    /// The most specific kind the record supports.
    pub kind: FailureKind,
    /// How strongly the record supports that kind.
    pub confidence: Confidence,
    /// The evidence the classification rests on. Never empty.
    pub evidence: Vec<Evidence>,
    /// A hard limit on what the classification may be read to assert.
    pub caveat: Option<String>,
}

impl Classification {
    /// Whether this classification actually refutes a proposition.
    ///
    /// Only a verified counterexample at high confidence may refute, and only
    /// within the domain its validation names. Resource exhaustion, a backend
    /// exception, a missing witness or a rejected certificate never refute.
    pub fn is_verified_refutation(&self) -> bool {
        self.kind == FailureKind::VerifiedCounterexample && self.confidence == Confidence::High
    }
}

// ---------------------------------------------------------------------------
// Failure kinds
// ---------------------------------------------------------------------------

/// The thirteen cause classes this module records.
///
/// See the module documentation for why `regression` is a relation rather than a
/// cause.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum FailureKind {
    MathematicalResidual,
    MissingPremise,
    IncorrectInvariant,
    MissingRangeBound,
    MissingWitness,
    RepresentationMismatch,
    SemanticGap,
    AbstractionGap,
    VerifiedCounterexample,
    TacticFailure,
    ResourceExhaustion,
    ImplementationDefect,
    AssuranceRefusal,
}

impl FailureKind {
    /// Every cause class, in a stable order.
    pub const ALL: [FailureKind; 13] = [
        FailureKind::MathematicalResidual,
        FailureKind::MissingPremise,
        FailureKind::IncorrectInvariant,
        FailureKind::MissingRangeBound,
        FailureKind::MissingWitness,
        FailureKind::RepresentationMismatch,
        FailureKind::SemanticGap,
        FailureKind::AbstractionGap,
        FailureKind::VerifiedCounterexample,
        FailureKind::TacticFailure,
        FailureKind::ResourceExhaustion,
        FailureKind::ImplementationDefect,
        FailureKind::AssuranceRefusal,
    ];

    /// A stable lowercase tag for records.
    pub fn as_str(self) -> &'static str {
        match self {
            FailureKind::MathematicalResidual => "mathematical_residual",
            FailureKind::MissingPremise => "missing_premise",
            FailureKind::IncorrectInvariant => "incorrect_invariant",
            FailureKind::MissingRangeBound => "missing_range_bound",
            FailureKind::MissingWitness => "missing_witness",
            FailureKind::RepresentationMismatch => "representation_mismatch",
            FailureKind::SemanticGap => "semantic_gap",
            FailureKind::AbstractionGap => "abstraction_gap",
            FailureKind::VerifiedCounterexample => "verified_counterexample",
            FailureKind::TacticFailure => "tactic_failure",
            FailureKind::ResourceExhaustion => "resource_exhaustion",
            FailureKind::ImplementationDefect => "implementation_defect",
            FailureKind::AssuranceRefusal => "assurance_refusal",
        }
    }

    /// Parse a tag produced by [`FailureKind::as_str`].
    pub fn parse(value: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|kind| kind.as_str() == value)
    }
}

// ---------------------------------------------------------------------------
// Outcome IR
// ---------------------------------------------------------------------------

/// Which resource limit was hit.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ResourceKind {
    Memory,
    Time,
    Disk,
    ProofDepth,
    Steps,
    Other(String),
}

impl ResourceKind {
    /// A stable lowercase tag for records.
    pub fn as_str(&self) -> &'static str {
        match self {
            ResourceKind::Memory => "memory",
            ResourceKind::Time => "time",
            ResourceKind::Disk => "disk",
            ResourceKind::ProofDepth => "proof_depth",
            ResourceKind::Steps => "steps",
            ResourceKind::Other(_) => "other",
        }
    }
}

/// A resource limit that an attempt reached.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResourceLimit {
    pub resource: ResourceKind,
    pub limit: String,
}

impl ResourceLimit {
    /// Construct a resource limit.
    pub fn new(resource: ResourceKind, limit: impl Into<String>) -> Self {
        Self {
            resource,
            limit: limit.into(),
        }
    }
}

/// How a candidate counterexample was validated.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WitnessValidation {
    /// A witness was proposed but not checked.
    Unvalidated,
    /// An independent checker validated the witness in a named domain.
    Checked { checker: String, domain: String },
    /// A checker rejected the witness.
    Rejected { reason: String },
}

impl WitnessValidation {
    /// A checked validation requires both a checker and a domain.
    pub fn checked(checker: impl Into<String>, domain: impl Into<String>) -> Self {
        WitnessValidation::Checked {
            checker: checker.into(),
            domain: domain.into(),
        }
    }

    /// A rejected validation names the reason.
    pub fn rejected(reason: impl Into<String>) -> Self {
        WitnessValidation::Rejected {
            reason: reason.into(),
        }
    }
}

/// What an attempt observed, before any interpretation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FailureOutcome {
    /// The attempt left a typed residual.
    Residual(ResidualId),
    /// A theorem was needed but a premise was missing.
    MissingPremise {
        theorem: String,
        required: Vec<String>,
    },
    /// A candidate counterexample was produced.
    Counterexample {
        proposition: String,
        witness: String,
        validation: WitnessValidation,
    },
    /// The expected and actual representations differ.
    RepresentationMismatch { expected: String, actual: String },
    /// The backend does not implement the operation.
    UnsupportedSemantics { operation: String },
    /// The attempt hit a resource limit.
    ResourceExhausted { limit: ResourceLimit },
    /// The backend raised an exception.
    BackendException { diagnostic: String },
    /// A policy refused the attempt.
    PolicyRefusal { violation: String },
}

impl FailureOutcome {
    /// Classify the observation conservatively.
    ///
    /// The classifier never asserts more than the record carries. In particular
    /// it does not turn a timeout into a false theorem, or an unvalidated
    /// certificate into a refutation.
    pub fn classify(&self) -> Classification {
        match self {
            FailureOutcome::Residual(id) => Classification {
                kind: FailureKind::MathematicalResidual,
                confidence: Confidence::Medium,
                evidence: vec![
                    Evidence::new(
                        EvidenceSource::Residual,
                        format!("typed residual handle {:?}", id.as_str()),
                    ),
                    Evidence::new(
                        EvidenceSource::RecordedOutcome,
                        "the recorded outcome is a residual, not a verdict",
                    ),
                ],
                caveat: Some(
                    "A residual names a discrepancy; it does not by itself establish that the \
                     proposition is false."
                        .to_string(),
                ),
            },
            FailureOutcome::MissingPremise { theorem, required } => {
                let named: Vec<&str> = required
                    .iter()
                    .map(|premise| premise.trim())
                    .filter(|premise| !premise.is_empty())
                    .collect();
                let theorem = theorem.trim();
                if theorem.is_empty() {
                    Classification {
                        kind: FailureKind::MissingPremise,
                        confidence: Confidence::Low,
                        evidence: vec![Evidence::new(
                            EvidenceSource::RecordedOutcome,
                            "a missing premise was recorded without naming a theorem",
                        )],
                        caveat: Some(
                            "No theorem is named, so the record does not identify what premise \
                             is missing."
                                .to_string(),
                        ),
                    }
                } else if named.is_empty() {
                    Classification {
                        kind: FailureKind::MissingPremise,
                        confidence: Confidence::Medium,
                        evidence: vec![Evidence::new(
                            EvidenceSource::RecordedOutcome,
                            format!(
                                "missing premise for theorem {theorem:?}, but no premise is named"
                            ),
                        )],
                        caveat: Some(
                            "A gap is asserted but the required premises are not recorded."
                                .to_string(),
                        ),
                    }
                } else {
                    Classification {
                        kind: FailureKind::MissingPremise,
                        confidence: Confidence::High,
                        evidence: vec![Evidence::new(
                            EvidenceSource::RecordedOutcome,
                            format!(
                                "theorem {theorem:?} requires missing premise(s): {}",
                                named.join(", ")
                            ),
                        )],
                        caveat: None,
                    }
                }
            }
            FailureOutcome::Counterexample {
                proposition,
                witness,
                validation,
            } => match validation {
                WitnessValidation::Checked { checker, domain }
                    if !checker.trim().is_empty() && !domain.trim().is_empty() =>
                {
                    Classification {
                        kind: FailureKind::VerifiedCounterexample,
                        confidence: Confidence::High,
                        evidence: vec![
                            Evidence::new(
                                EvidenceSource::Validation,
                                format!("witness checked by {checker:?} in domain {domain:?}"),
                            ),
                            Evidence::new(
                                EvidenceSource::RecordedOutcome,
                                format!(
                                    "counterexample to {proposition:?} with witness {witness:?}"
                                ),
                            ),
                        ],
                        caveat: Some(format!(
                            "The refutation holds only in the checked domain {domain:?}; it is \
                             not a universal falsehood."
                        )),
                    }
                }
                WitnessValidation::Checked { .. } => Classification {
                    kind: FailureKind::MissingWitness,
                    confidence: Confidence::Low,
                    evidence: vec![Evidence::new(
                        EvidenceSource::Validation,
                        "a checked validation names neither a checker nor a domain",
                    )],
                    caveat: Some(
                        "A validation labelled checked without a checker and domain is not \
                         evidence; the witness is unverified."
                            .to_string(),
                    ),
                },
                WitnessValidation::Unvalidated => Classification {
                    kind: FailureKind::MissingWitness,
                    confidence: Confidence::Low,
                    evidence: vec![Evidence::new(
                        EvidenceSource::Validation,
                        format!("witness {witness:?} for {proposition:?} is unvalidated"),
                    )],
                    caveat: Some(
                        "An unvalidated witness is a candidate, not a refutation.".to_string(),
                    ),
                },
                WitnessValidation::Rejected { reason } => Classification {
                    kind: FailureKind::MissingWitness,
                    confidence: Confidence::Low,
                    evidence: vec![Evidence::new(
                        EvidenceSource::Validation,
                        format!("witness rejected: {reason}"),
                    )],
                    caveat: Some(format!(
                        "The witness was rejected ({reason}); the proposition is not refuted."
                    )),
                },
            },
            FailureOutcome::RepresentationMismatch { expected, actual } => Classification {
                kind: FailureKind::RepresentationMismatch,
                confidence: Confidence::Medium,
                evidence: vec![Evidence::new(
                    EvidenceSource::RecordedOutcome,
                    format!("expected representation {expected:?}, observed {actual:?}"),
                )],
                caveat: Some(
                    "A representation mismatch concerns form and encoding, not truth.".to_string(),
                ),
            },
            FailureOutcome::UnsupportedSemantics { operation } => Classification {
                kind: FailureKind::SemanticGap,
                confidence: Confidence::High,
                evidence: vec![Evidence::new(
                    EvidenceSource::Operation,
                    format!("backend does not implement {operation:?}"),
                )],
                caveat: Some(
                    "Unsupported semantics is a gap in the backend, not a false theorem."
                        .to_string(),
                ),
            },
            FailureOutcome::ResourceExhausted { limit } => Classification {
                kind: FailureKind::ResourceExhaustion,
                confidence: Confidence::High,
                evidence: vec![Evidence::new(
                    EvidenceSource::RecordedOutcome,
                    format!(
                        "attempt hit the {} limit {}",
                        limit.resource.as_str(),
                        limit.limit
                    ),
                )],
                caveat: Some(
                    "Resource exhaustion is an operational limit; it neither refutes nor \
                     confirms the proposition."
                        .to_string(),
                ),
            },
            FailureOutcome::BackendException { diagnostic } => Classification {
                kind: FailureKind::ImplementationDefect,
                confidence: Confidence::Medium,
                evidence: vec![Evidence::new(
                    EvidenceSource::RecordedOutcome,
                    format!("backend exception: {diagnostic}"),
                )],
                caveat: Some(
                    "A backend exception is an implementation defect, not a mathematical \
                     refutation."
                        .to_string(),
                ),
            },
            FailureOutcome::PolicyRefusal { violation } => Classification {
                kind: FailureKind::AssuranceRefusal,
                confidence: Confidence::High,
                evidence: vec![Evidence::new(
                    EvidenceSource::RecordedOutcome,
                    format!("policy violation: {violation}"),
                )],
                caveat: Some(
                    "A policy refusal withholds assurance; no mathematical claim follows."
                        .to_string(),
                ),
            },
        }
    }
}

// ---------------------------------------------------------------------------
// Failure event
// ---------------------------------------------------------------------------

/// The operation that failed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Operation {
    pub name: String,
    pub detail: String,
}

impl Operation {
    /// An operation with no detail.
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            detail: String::new(),
        }
    }

    /// An operation with a detail string.
    pub fn with_detail(name: impl Into<String>, detail: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            detail: detail.into(),
        }
    }
}

impl Default for Operation {
    fn default() -> Self {
        Self::new("")
    }
}

/// An obligation or fact the failed operation relied on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Dependency {
    pub obligation: ObligationId,
    pub description: String,
}

impl Dependency {
    /// Construct a dependency.
    pub fn new(obligation: impl Into<ObligationId>, description: impl Into<String>) -> Self {
        Self {
            obligation: obligation.into(),
            description: description.into(),
        }
    }
}

/// The measured cost of an attempt.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Cost {
    pub wall_millis: u64,
    pub memory_bytes: u64,
    pub steps: Option<u64>,
}

/// Where an observation came from.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Provenance {
    pub source: String,
    pub receipt: Option<String>,
    pub note: String,
}

/// The retention tier of an observation (T11.81.13's hierarchy).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub enum RetentionTier {
    /// Occurrence accounting only.
    #[default]
    Occurrence,
    /// A structured failure record.
    Structured,
    /// Full diagnostic evidence.
    Diagnostic,
    /// A replayable artifact.
    Replayable,
}

impl RetentionTier {
    /// A stable lowercase tag for records.
    pub fn as_str(self) -> &'static str {
        match self {
            RetentionTier::Occurrence => "occurrence",
            RetentionTier::Structured => "structured",
            RetentionTier::Diagnostic => "diagnostic",
            RetentionTier::Replayable => "replayable",
        }
    }

    /// Parse a tag produced by [`RetentionTier::as_str`].
    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "occurrence" => Some(RetentionTier::Occurrence),
            "structured" => Some(RetentionTier::Structured),
            "diagnostic" => Some(RetentionTier::Diagnostic),
            "replayable" => Some(RetentionTier::Replayable),
            _ => None,
        }
    }
}

/// How an observation is retained.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Retention {
    pub tier: RetentionTier,
    pub artifact: Option<String>,
}

/// One immutable observation about one failed attempt.
///
/// The event carries no diagnosis field. Interpretation is appended to a
/// [`FailureLedger`] as a [`Diagnosis`], so the original observation is always
/// preserved.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FailureEvent {
    pub id: FailureId,
    pub attempt: AttemptId,
    pub parent: Option<EventId>,
    pub obligation: ObligationId,
    pub context: SemanticContextId,
    pub backend: BackendId,
    pub before: ProofStateId,
    pub outcome: FailureOutcome,
    pub operation: Operation,
    pub dependencies: Vec<Dependency>,
    pub cost: Cost,
    pub provenance: Provenance,
    pub retention: Retention,
}

impl FailureEvent {
    /// Start an event with the required identity and outcome.
    ///
    /// Every other field has an empty default and is set with the `with_*`
    /// builders. Callers should fill `obligation`, `context`, `backend` and
    /// `before` before recording.
    pub fn new(
        id: impl Into<FailureId>,
        attempt: impl Into<AttemptId>,
        outcome: FailureOutcome,
    ) -> Self {
        Self {
            id: id.into(),
            attempt: attempt.into(),
            parent: None,
            obligation: ObligationId::new(""),
            context: SemanticContextId::new(""),
            backend: BackendId::new(""),
            before: ProofStateId::new(""),
            outcome,
            operation: Operation::default(),
            dependencies: Vec::new(),
            cost: Cost::default(),
            provenance: Provenance::default(),
            retention: Retention::default(),
        }
    }

    pub fn with_parent(mut self, parent: impl Into<EventId>) -> Self {
        self.parent = Some(parent.into());
        self
    }

    pub fn with_obligation(mut self, obligation: impl Into<ObligationId>) -> Self {
        self.obligation = obligation.into();
        self
    }

    pub fn with_context(mut self, context: impl Into<SemanticContextId>) -> Self {
        self.context = context.into();
        self
    }

    pub fn with_backend(mut self, backend: impl Into<BackendId>) -> Self {
        self.backend = backend.into();
        self
    }

    pub fn with_before(mut self, before: impl Into<ProofStateId>) -> Self {
        self.before = before.into();
        self
    }

    pub fn with_operation(mut self, operation: Operation) -> Self {
        self.operation = operation;
        self
    }

    pub fn with_dependencies(mut self, dependencies: Vec<Dependency>) -> Self {
        self.dependencies = dependencies;
        self
    }

    pub fn with_cost(mut self, cost: Cost) -> Self {
        self.cost = cost;
        self
    }

    pub fn with_provenance(mut self, provenance: Provenance) -> Self {
        self.provenance = provenance;
        self
    }

    pub fn with_retention(mut self, retention: Retention) -> Self {
        self.retention = retention;
        self
    }

    /// Classify this observation. See [`FailureOutcome::classify`].
    pub fn classify(&self) -> Classification {
        self.outcome.classify()
    }

    /// Deterministic JSON for receipts and tests.
    ///
    /// `Cost` counts are emitted as JSON numbers. The minimal reader represents
    /// numbers as `f64`, so exact round-tripping is guaranteed below 2^53; the
    /// exploration costs recorded here are far below that bound.
    pub fn to_json(&self) -> Json {
        object(vec![
            ("id", string(self.id.as_str())),
            ("attempt", string(self.attempt.as_str())),
            (
                "parent",
                match &self.parent {
                    Some(parent) => string(parent.as_str()),
                    None => Json::Null,
                },
            ),
            ("obligation", string(self.obligation.as_str())),
            ("context", string(self.context.as_str())),
            ("backend", string(self.backend.as_str())),
            ("before", string(self.before.as_str())),
            ("outcome", self.outcome.to_json()),
            (
                "operation",
                object(vec![
                    ("name", string(self.operation.name.as_str())),
                    ("detail", string(self.operation.detail.as_str())),
                ]),
            ),
            (
                "dependencies",
                Json::Arr(
                    self.dependencies
                        .iter()
                        .map(|dependency| {
                            object(vec![
                                ("obligation", string(dependency.obligation.as_str())),
                                ("description", string(dependency.description.as_str())),
                            ])
                        })
                        .collect(),
                ),
            ),
            (
                "cost",
                object(vec![
                    ("wall_millis", Json::Num(self.cost.wall_millis as f64)),
                    ("memory_bytes", Json::Num(self.cost.memory_bytes as f64)),
                    (
                        "steps",
                        match self.cost.steps {
                            Some(steps) => Json::Num(steps as f64),
                            None => Json::Null,
                        },
                    ),
                ]),
            ),
            (
                "provenance",
                object(vec![
                    ("source", string(self.provenance.source.as_str())),
                    (
                        "receipt",
                        match &self.provenance.receipt {
                            Some(receipt) => string(receipt.as_str()),
                            None => Json::Null,
                        },
                    ),
                    ("note", string(self.provenance.note.as_str())),
                ]),
            ),
            (
                "retention",
                object(vec![
                    ("tier", string(self.retention.tier.as_str())),
                    (
                        "artifact",
                        match &self.retention.artifact {
                            Some(artifact) => string(artifact.as_str()),
                            None => Json::Null,
                        },
                    ),
                ]),
            ),
        ])
    }

    /// Parse an event produced by [`FailureEvent::to_json`].
    pub fn from_json(value: &Json) -> Result<Self, String> {
        let parent = match field(value, "parent")? {
            Json::Null => None,
            Json::Str(parent) => Some(EventId::new(parent.clone())),
            _ => return Err("field \"parent\" must be a string or null".to_string()),
        };
        let operation_json = field(value, "operation")?;
        let cost_json = field(value, "cost")?;
        let provenance_json = field(value, "provenance")?;
        let retention_json = field(value, "retention")?;
        let dependencies = field_array(value, "dependencies")?
            .iter()
            .map(|dependency| {
                Ok(Dependency {
                    obligation: ObligationId::new(field_str(dependency, "obligation")?),
                    description: field_str(dependency, "description")?,
                })
            })
            .collect::<Result<Vec<_>, String>>()?;
        let steps = match field(cost_json, "steps")? {
            Json::Null => None,
            other => Some(json_u64(other, "cost.steps")?),
        };
        let receipt = match field(provenance_json, "receipt")? {
            Json::Null => None,
            Json::Str(receipt) => Some(receipt.clone()),
            _ => return Err("field \"provenance.receipt\" must be a string or null".to_string()),
        };
        let tier = RetentionTier::parse(&field_str(retention_json, "tier")?)
            .ok_or_else(|| "field \"retention.tier\" is not a retention tier".to_string())?;
        let artifact = match field(retention_json, "artifact")? {
            Json::Null => None,
            Json::Str(artifact) => Some(artifact.clone()),
            _ => return Err("field \"retention.artifact\" must be a string or null".to_string()),
        };
        Ok(Self {
            id: FailureId::new(field_str(value, "id")?),
            attempt: AttemptId::new(field_str(value, "attempt")?),
            parent,
            obligation: ObligationId::new(field_str(value, "obligation")?),
            context: SemanticContextId::new(field_str(value, "context")?),
            backend: BackendId::new(field_str(value, "backend")?),
            before: ProofStateId::new(field_str(value, "before")?),
            outcome: FailureOutcome::from_json(field(value, "outcome")?)?,
            operation: Operation::with_detail(
                field_str(operation_json, "name")?,
                field_str(operation_json, "detail")?,
            ),
            dependencies,
            cost: Cost {
                wall_millis: field_u64(cost_json, "wall_millis")?,
                memory_bytes: field_u64(cost_json, "memory_bytes")?,
                steps,
            },
            provenance: Provenance {
                source: field_str(provenance_json, "source")?,
                receipt,
                note: field_str(provenance_json, "note")?,
            },
            retention: Retention { tier, artifact },
        })
    }
}

impl FailureOutcome {
    /// Deterministic JSON for receipts and tests.
    pub fn to_json(&self) -> Json {
        match self {
            FailureOutcome::Residual(id) => object(vec![
                ("variant", string("residual")),
                ("residual", string(id.as_str())),
            ]),
            FailureOutcome::MissingPremise { theorem, required } => object(vec![
                ("variant", string("missing_premise")),
                ("theorem", string(theorem.as_str())),
                (
                    "required",
                    Json::Arr(
                        required
                            .iter()
                            .map(|premise| string(premise.as_str()))
                            .collect(),
                    ),
                ),
            ]),
            FailureOutcome::Counterexample {
                proposition,
                witness,
                validation,
            } => object(vec![
                ("variant", string("counterexample")),
                ("proposition", string(proposition.as_str())),
                ("witness", string(witness.as_str())),
                ("validation", validation.to_json()),
            ]),
            FailureOutcome::RepresentationMismatch { expected, actual } => object(vec![
                ("variant", string("representation_mismatch")),
                ("expected", string(expected.as_str())),
                ("actual", string(actual.as_str())),
            ]),
            FailureOutcome::UnsupportedSemantics { operation } => object(vec![
                ("variant", string("unsupported_semantics")),
                ("operation", string(operation.as_str())),
            ]),
            FailureOutcome::ResourceExhausted { limit } => object(vec![
                ("variant", string("resource_exhausted")),
                ("limit", limit.to_json()),
            ]),
            FailureOutcome::BackendException { diagnostic } => object(vec![
                ("variant", string("backend_exception")),
                ("diagnostic", string(diagnostic.as_str())),
            ]),
            FailureOutcome::PolicyRefusal { violation } => object(vec![
                ("variant", string("policy_refusal")),
                ("violation", string(violation.as_str())),
            ]),
        }
    }

    /// Parse an outcome produced by [`FailureOutcome::to_json`].
    pub fn from_json(value: &Json) -> Result<Self, String> {
        match field_str(value, "variant")?.as_str() {
            "residual" => Ok(FailureOutcome::Residual(ResidualId::new(field_str(
                value, "residual",
            )?))),
            "missing_premise" => Ok(FailureOutcome::MissingPremise {
                theorem: field_str(value, "theorem")?,
                required: field_array(value, "required")?
                    .iter()
                    .map(|premise| {
                        premise
                            .as_str()
                            .map(str::to_owned)
                            .ok_or_else(|| "field \"required[]\" must be a string".to_string())
                    })
                    .collect::<Result<Vec<_>, String>>()?,
            }),
            "counterexample" => Ok(FailureOutcome::Counterexample {
                proposition: field_str(value, "proposition")?,
                witness: field_str(value, "witness")?,
                validation: WitnessValidation::from_json(field(value, "validation")?)?,
            }),
            "representation_mismatch" => Ok(FailureOutcome::RepresentationMismatch {
                expected: field_str(value, "expected")?,
                actual: field_str(value, "actual")?,
            }),
            "unsupported_semantics" => Ok(FailureOutcome::UnsupportedSemantics {
                operation: field_str(value, "operation")?,
            }),
            "resource_exhausted" => Ok(FailureOutcome::ResourceExhausted {
                limit: ResourceLimit::from_json(field(value, "limit")?)?,
            }),
            "backend_exception" => Ok(FailureOutcome::BackendException {
                diagnostic: field_str(value, "diagnostic")?,
            }),
            "policy_refusal" => Ok(FailureOutcome::PolicyRefusal {
                violation: field_str(value, "violation")?,
            }),
            other => Err(format!("unknown failure outcome variant {other:?}")),
        }
    }
}

impl WitnessValidation {
    fn to_json(&self) -> Json {
        match self {
            WitnessValidation::Unvalidated => object(vec![("kind", string("unvalidated"))]),
            WitnessValidation::Checked { checker, domain } => object(vec![
                ("kind", string("checked")),
                ("checker", string(checker.as_str())),
                ("domain", string(domain.as_str())),
            ]),
            WitnessValidation::Rejected { reason } => object(vec![
                ("kind", string("rejected")),
                ("reason", string(reason.as_str())),
            ]),
        }
    }

    fn from_json(value: &Json) -> Result<Self, String> {
        match field_str(value, "kind")?.as_str() {
            "unvalidated" => Ok(WitnessValidation::Unvalidated),
            "checked" => Ok(WitnessValidation::Checked {
                checker: field_str(value, "checker")?,
                domain: field_str(value, "domain")?,
            }),
            "rejected" => Ok(WitnessValidation::Rejected {
                reason: field_str(value, "reason")?,
            }),
            other => Err(format!("unknown witness validation {other:?}")),
        }
    }
}

impl ResourceLimit {
    fn to_json(&self) -> Json {
        let mut entries = vec![
            ("resource", string(self.resource.as_str())),
            ("limit", string(self.limit.as_str())),
        ];
        if let ResourceKind::Other(name) = &self.resource {
            entries.push(("resource_name", string(name.as_str())));
        }
        object(entries)
    }

    fn from_json(value: &Json) -> Result<Self, String> {
        let resource = match field_str(value, "resource")?.as_str() {
            "memory" => ResourceKind::Memory,
            "time" => ResourceKind::Time,
            "disk" => ResourceKind::Disk,
            "proof_depth" => ResourceKind::ProofDepth,
            "steps" => ResourceKind::Steps,
            "other" => ResourceKind::Other(field_str(value, "resource_name")?),
            other => return Err(format!("unknown resource kind {other:?}")),
        };
        Ok(ResourceLimit {
            resource,
            limit: field_str(value, "limit")?,
        })
    }
}

// ---------------------------------------------------------------------------
// Appended diagnosis
// ---------------------------------------------------------------------------

/// How a later diagnosis relates to an earlier reading.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DiagnosisRelation {
    /// Agrees with the earlier reading.
    Confirms,
    /// Corrects the earlier reading without replacing it.
    Corrects,
    /// Supersedes the earlier reading.
    Supersedes,
}

impl DiagnosisRelation {
    /// A stable lowercase tag for records.
    pub fn as_str(self) -> &'static str {
        match self {
            DiagnosisRelation::Confirms => "confirms",
            DiagnosisRelation::Corrects => "corrects",
            DiagnosisRelation::Supersedes => "supersedes",
        }
    }

    /// Parse a tag produced by [`DiagnosisRelation::as_str`].
    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "confirms" => Some(DiagnosisRelation::Confirms),
            "corrects" => Some(DiagnosisRelation::Corrects),
            "supersedes" => Some(DiagnosisRelation::Supersedes),
            _ => None,
        }
    }
}

/// A separately linked reading of an observation.
///
/// A diagnosis is appended; it never edits the [`FailureEvent`] it is about.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Diagnosis {
    pub id: DiagnosisId,
    pub of: FailureId,
    pub kind: FailureKind,
    pub confidence: Confidence,
    pub evidence: Vec<Evidence>,
    pub relation: DiagnosisRelation,
    pub supersedes: Option<DiagnosisId>,
    pub rationale: String,
}

impl Diagnosis {
    /// Start a diagnosis of `of`.
    pub fn new(
        id: impl Into<DiagnosisId>,
        of: impl Into<FailureId>,
        kind: FailureKind,
        confidence: Confidence,
        relation: DiagnosisRelation,
    ) -> Self {
        Self {
            id: id.into(),
            of: of.into(),
            kind,
            confidence,
            evidence: Vec::new(),
            relation,
            supersedes: None,
            rationale: String::new(),
        }
    }

    pub fn with_evidence(mut self, evidence: Vec<Evidence>) -> Self {
        self.evidence = evidence;
        self
    }

    pub fn with_supersedes(mut self, supersedes: impl Into<DiagnosisId>) -> Self {
        self.supersedes = Some(supersedes.into());
        self
    }

    pub fn with_rationale(mut self, rationale: impl Into<String>) -> Self {
        self.rationale = rationale.into();
        self
    }

    /// Deterministic JSON for receipts.
    pub fn to_json(&self) -> Json {
        object(vec![
            ("id", string(self.id.as_str())),
            ("of", string(self.of.as_str())),
            ("kind", string(self.kind.as_str())),
            ("confidence", string(self.confidence.as_str())),
            (
                "evidence",
                Json::Arr(self.evidence.iter().map(Evidence::to_json).collect()),
            ),
            ("relation", string(self.relation.as_str())),
            (
                "supersedes",
                match &self.supersedes {
                    Some(id) => string(id.as_str()),
                    None => Json::Null,
                },
            ),
            ("rationale", string(self.rationale.as_str())),
        ])
    }
}

/// An append-only collection of observations and their diagnoses.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FailureLedger {
    events: BTreeMap<FailureId, FailureEvent>,
    order: Vec<FailureId>,
    diagnoses: Vec<Diagnosis>,
}

impl FailureLedger {
    /// An empty ledger.
    pub fn new() -> Self {
        Self::default()
    }

    /// Record an immutable observation. A duplicate id is refused.
    pub fn record(&mut self, event: FailureEvent) -> Result<(), String> {
        if event.id.is_empty() {
            return Err("failure event id is empty".to_string());
        }
        if self.events.contains_key(&event.id) {
            return Err(format!(
                "duplicate failure event id {:?}",
                event.id.as_str()
            ));
        }
        self.order.push(event.id.clone());
        self.events.insert(event.id.clone(), event);
        Ok(())
    }

    /// Append a diagnosis. The observation is never modified.
    ///
    /// A `Corrects` or `Supersedes` diagnosis must name an existing diagnosis of
    /// the same failure. A `Confirms` diagnosis must not name one.
    pub fn diagnose(&mut self, diagnosis: Diagnosis) -> Result<(), String> {
        if diagnosis.id.is_empty() {
            return Err("diagnosis id is empty".to_string());
        }
        if self
            .diagnoses
            .iter()
            .any(|existing| existing.id == diagnosis.id)
        {
            return Err(format!(
                "duplicate diagnosis id {:?}",
                diagnosis.id.as_str()
            ));
        }
        if !self.events.contains_key(&diagnosis.of) {
            return Err(format!(
                "diagnosis names unknown failure {:?}",
                diagnosis.of.as_str()
            ));
        }
        if diagnosis.rationale.trim().is_empty() {
            return Err("diagnosis rationale is empty".to_string());
        }
        if diagnosis.evidence.is_empty() {
            return Err("diagnosis has no evidence".to_string());
        }
        if diagnosis.kind == FailureKind::VerifiedCounterexample
            && !diagnosis
                .evidence
                .iter()
                .any(|item| item.source == EvidenceSource::Validation)
        {
            return Err(
                "a verified-counterexample diagnosis requires validation evidence".to_string(),
            );
        }
        match diagnosis.relation {
            DiagnosisRelation::Confirms => {
                if diagnosis.supersedes.is_some() {
                    return Err(
                        "a confirming diagnosis must not supersede an earlier diagnosis"
                            .to_string(),
                    );
                }
            }
            DiagnosisRelation::Corrects | DiagnosisRelation::Supersedes => {
                let Some(target) = &diagnosis.supersedes else {
                    return Err(format!(
                        "a {} diagnosis must name the earlier diagnosis it corrects",
                        diagnosis.relation.as_str()
                    ));
                };
                if target == &diagnosis.id {
                    return Err("a diagnosis cannot supersede itself".to_string());
                }
                if !self
                    .diagnoses
                    .iter()
                    .any(|existing| &existing.id == target && existing.of == diagnosis.of)
                {
                    return Err(format!(
                        "diagnosis names unknown earlier diagnosis {:?} for failure {:?}",
                        target.as_str(),
                        diagnosis.of.as_str()
                    ));
                }
            }
        }
        self.diagnoses.push(diagnosis);
        Ok(())
    }

    /// The immutable observation, exactly as recorded.
    pub fn event(&self, id: &FailureId) -> Option<&FailureEvent> {
        self.events.get(id)
    }

    /// Observations in insertion order.
    pub fn events(&self) -> Vec<&FailureEvent> {
        self.order
            .iter()
            .filter_map(|id| self.events.get(id))
            .collect()
    }

    /// All diagnoses in insertion order.
    pub fn diagnoses(&self) -> &[Diagnosis] {
        &self.diagnoses
    }

    /// Diagnoses of one failure, in insertion order.
    pub fn diagnoses_for(&self, id: &FailureId) -> Vec<&Diagnosis> {
        self.diagnoses
            .iter()
            .filter(|diagnosis| &diagnosis.of == id)
            .collect()
    }

    /// The most recently appended diagnosis of one failure, if any.
    ///
    /// This is the latest in insertion order; supersession is explicit and is
    /// never inferred by hiding earlier diagnoses.
    pub fn latest_diagnosis(&self, id: &FailureId) -> Option<&Diagnosis> {
        self.diagnoses
            .iter()
            .rev()
            .find(|diagnosis| &diagnosis.of == id)
    }

    /// Deterministic JSON for receipts.
    pub fn to_json(&self) -> Json {
        object(vec![
            ("schema", string("tekmerion.failure-ir.v1")),
            ("plane", string("exploration")),
            ("trusted_checker", Json::Bool(false)),
            (
                "note",
                string(
                    "Exploration-plane failure data, not a certificate: no record here is a \
                     theorem or a kernel verdict.",
                ),
            ),
            (
                "events",
                Json::Arr(self.events().iter().map(|event| event.to_json()).collect()),
            ),
            (
                "diagnoses",
                Json::Arr(self.diagnoses.iter().map(Diagnosis::to_json).collect()),
            ),
        ])
    }

    /// Canonical compact JSON.
    pub fn render_json(&self) -> String {
        encode(&self.to_json())
    }
}

// ---------------------------------------------------------------------------
// Failure graph
// ---------------------------------------------------------------------------

/// The typed relation between two failures.
///
/// Direction reads `from <kind> to`: a `CausedBy` edge from `a` to `b` means
/// `a` is caused by `b`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum FailureEdgeKind {
    DependsOn,
    CausedBy,
    Refines,
    Contradicts,
    ResolvedBy,
    Generalizes,
    RecursIn,
    Supersedes,
    InvalidatedBy,
}

impl FailureEdgeKind {
    /// Every edge kind, in a stable order.
    pub const ALL: [FailureEdgeKind; 9] = [
        FailureEdgeKind::DependsOn,
        FailureEdgeKind::CausedBy,
        FailureEdgeKind::Refines,
        FailureEdgeKind::Contradicts,
        FailureEdgeKind::ResolvedBy,
        FailureEdgeKind::Generalizes,
        FailureEdgeKind::RecursIn,
        FailureEdgeKind::Supersedes,
        FailureEdgeKind::InvalidatedBy,
    ];

    /// A stable lowercase tag for records.
    pub fn as_str(self) -> &'static str {
        match self {
            FailureEdgeKind::DependsOn => "depends_on",
            FailureEdgeKind::CausedBy => "caused_by",
            FailureEdgeKind::Refines => "refines",
            FailureEdgeKind::Contradicts => "contradicts",
            FailureEdgeKind::ResolvedBy => "resolved_by",
            FailureEdgeKind::Generalizes => "generalizes",
            FailureEdgeKind::RecursIn => "recurs_in",
            FailureEdgeKind::Supersedes => "supersedes",
            FailureEdgeKind::InvalidatedBy => "invalidated_by",
        }
    }

    /// Parse a tag produced by [`FailureEdgeKind::as_str`].
    pub fn parse(value: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|kind| kind.as_str() == value)
    }
}

/// Whether an edge is a hypothesis or independently established.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum EdgeStatus {
    /// Proposed, not yet established. `causes` ignores these.
    Hypothesis,
    /// Independently established, with evidence.
    Established,
}

impl EdgeStatus {
    /// A stable lowercase tag for records.
    pub fn as_str(self) -> &'static str {
        match self {
            EdgeStatus::Hypothesis => "hypothesis",
            EdgeStatus::Established => "established",
        }
    }

    /// Parse a tag produced by [`EdgeStatus::as_str`].
    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "hypothesis" => Some(EdgeStatus::Hypothesis),
            "established" => Some(EdgeStatus::Established),
            _ => None,
        }
    }
}

/// One typed edge in the failure graph.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FailureEdge {
    pub from: FailureId,
    pub to: FailureId,
    pub kind: FailureEdgeKind,
    pub status: EdgeStatus,
    pub evidence: Vec<Evidence>,
}

impl FailureEdge {
    /// An edge stated as a hypothesis.
    pub fn hypothesis(
        from: impl Into<FailureId>,
        to: impl Into<FailureId>,
        kind: FailureEdgeKind,
    ) -> Self {
        Self {
            from: from.into(),
            to: to.into(),
            kind,
            status: EdgeStatus::Hypothesis,
            evidence: Vec::new(),
        }
    }

    /// Deterministic JSON for receipts.
    pub fn to_json(&self) -> Json {
        object(vec![
            ("from", string(self.from.as_str())),
            ("to", string(self.to.as_str())),
            ("kind", string(self.kind.as_str())),
            ("status", string(self.status.as_str())),
            (
                "evidence",
                Json::Arr(self.evidence.iter().map(Evidence::to_json).collect()),
            ),
        ])
    }
}

/// An explicitly reported directed cycle.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Cycle {
    pub members: Vec<FailureId>,
}

impl std::fmt::Display for Cycle {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let names: Vec<&str> = self.members.iter().map(FailureId::as_str).collect();
        write!(f, "cycle: {}", names.join(" -> "))
    }
}

/// A collection of typed failure edges.
///
/// Queries are deterministic and independent of insertion order.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FailureGraph {
    edges: Vec<FailureEdge>,
}

impl FailureGraph {
    /// An empty graph.
    pub fn new() -> Self {
        Self::default()
    }

    /// Add an edge exactly as given.
    ///
    /// A self-edge and a duplicate `(from, to, kind)` are refused. An
    /// `Established` edge without evidence, or with only observation-level
    /// evidence, is refused. This method never promotes an existing hypothesis;
    /// use [`FailureGraph::establish`].
    pub fn add_edge(&mut self, edge: FailureEdge) -> Result<(), String> {
        if edge.from == edge.to {
            return Err(format!(
                "self-edge refused on failure {:?}",
                edge.from.as_str()
            ));
        }
        if self.find_index(&edge.from, &edge.to, edge.kind).is_some() {
            return Err(format!(
                "duplicate {} edge {} -> {}",
                edge.kind.as_str(),
                edge.from,
                edge.to
            ));
        }
        if edge.status == EdgeStatus::Established {
            if edge.evidence.is_empty() {
                return Err(
                    "an established edge requires evidence; add it as a hypothesis first"
                        .to_string(),
                );
            }
            if !edge.evidence.iter().any(Evidence::establishes_edge) {
                return Err("an established edge requires at least one Validated or \
                     CertifiedExclusion evidence item; observation-only evidence cannot \
                     establish an edge"
                    .to_string());
            }
        }
        self.edges.push(edge);
        Ok(())
    }

    /// Add a hypothesis edge. Evidence, if present, is supporting material and
    /// does not establish the edge.
    pub fn add_hypothesis(
        &mut self,
        from: impl Into<FailureId>,
        to: impl Into<FailureId>,
        kind: FailureEdgeKind,
        evidence: Vec<Evidence>,
    ) -> Result<(), String> {
        let mut edge = FailureEdge::hypothesis(from, to, kind);
        edge.evidence = evidence;
        self.add_edge(edge)
    }

    /// Promote an existing hypothesis to established.
    ///
    /// Promotion is explicit and requires at least one `Validated` or
    /// `CertifiedExclusion` evidence item. An empty or observation-only vector is
    /// refused and the edge stays a hypothesis. An edge that is not already a
    /// hypothesis is refused, so establishment always has a recorded proposal.
    pub fn establish(
        &mut self,
        from: &FailureId,
        to: &FailureId,
        kind: FailureEdgeKind,
        evidence: Vec<Evidence>,
    ) -> Result<(), String> {
        if evidence.is_empty() {
            return Err(
                "establishing an edge requires evidence; empty or observation-only evidence \
                 cannot establish an edge"
                    .to_string(),
            );
        }
        if !evidence.iter().any(Evidence::establishes_edge) {
            return Err(format!(
                "establishing the {} edge {} -> {} requires at least one Validated or \
                 CertifiedExclusion evidence item; observed evidence cannot establish an edge",
                kind.as_str(),
                from,
                to
            ));
        }
        let index = self.find_index(from, to, kind).ok_or_else(|| {
            format!(
                "no hypothesis {} edge {} -> {}; add it before establishing it",
                kind.as_str(),
                from,
                to
            )
        })?;
        let edge = &mut self.edges[index];
        edge.status = EdgeStatus::Established;
        for item in evidence {
            if !edge.evidence.contains(&item) {
                edge.evidence.push(item);
            }
        }
        Ok(())
    }

    /// All edges in insertion order.
    pub fn edges(&self) -> &[FailureEdge] {
        &self.edges
    }

    /// One edge, if present.
    pub fn edge(
        &self,
        from: &FailureId,
        to: &FailureId,
        kind: FailureEdgeKind,
    ) -> Option<&FailureEdge> {
        self.edges
            .iter()
            .find(|edge| &edge.from == from && &edge.to == to && edge.kind == kind)
    }

    /// The status of one edge, if present.
    pub fn status(
        &self,
        from: &FailureId,
        to: &FailureId,
        kind: FailureEdgeKind,
    ) -> Option<EdgeStatus> {
        self.edge(from, to, kind).map(|edge| edge.status)
    }

    /// The established `CausedBy` causes of `failure`.
    ///
    /// Only edges with `from == failure`, `kind == CausedBy` and
    /// `status == Established` contribute; hypotheses are ignored. The result is
    /// sorted and deduplicated.
    pub fn causes(&self, failure: &FailureId) -> Vec<FailureId> {
        let mut causes = BTreeSet::new();
        for edge in &self.edges {
            if edge.kind == FailureEdgeKind::CausedBy
                && edge.status == EdgeStatus::Established
                && &edge.from == failure
            {
                causes.insert(edge.to.clone());
            }
        }
        causes.into_iter().collect()
    }

    /// Every failure connected to `failure` by any edge, in either direction.
    ///
    /// The result is sorted, includes `failure` itself, and is independent of
    /// insertion order. Cycles are harmless here because traversal is guarded by
    /// a visited set.
    pub fn cluster(&self, failure: &FailureId) -> Vec<FailureId> {
        let mut adjacency: BTreeMap<FailureId, BTreeSet<FailureId>> = BTreeMap::new();
        for edge in &self.edges {
            adjacency
                .entry(edge.from.clone())
                .or_default()
                .insert(edge.to.clone());
            adjacency
                .entry(edge.to.clone())
                .or_default()
                .insert(edge.from.clone());
        }
        let mut seen = BTreeSet::new();
        let mut stack = vec![failure.clone()];
        while let Some(node) = stack.pop() {
            if !seen.insert(node.clone()) {
                continue;
            }
            if let Some(neighbours) = adjacency.get(&node) {
                for neighbour in neighbours {
                    if !seen.contains(neighbour) {
                        stack.push(neighbour.clone());
                    }
                }
            }
        }
        seen.into_iter().collect()
    }

    /// Report one directed cycle, if the graph has one.
    ///
    /// The search visits nodes and neighbours in sorted order, so the reported
    /// cycle is deterministic and independent of insertion order.
    pub fn cycle(&self) -> Option<Cycle> {
        let mut adjacency: BTreeMap<FailureId, BTreeSet<FailureId>> = BTreeMap::new();
        for edge in &self.edges {
            adjacency
                .entry(edge.from.clone())
                .or_default()
                .insert(edge.to.clone());
            adjacency.entry(edge.to.clone()).or_default();
        }
        let mut colour: BTreeMap<FailureId, u8> = BTreeMap::new();
        let mut stack: Vec<FailureId> = Vec::new();
        for node in adjacency.keys() {
            if colour.get(node).copied().unwrap_or(0) == 0 {
                if let Some(cycle) = visit_cycle(node, &adjacency, &mut colour, &mut stack) {
                    return Some(cycle);
                }
            }
        }
        None
    }

    /// A deterministic topological order over every node that appears in an
    /// edge. A directed cycle is refused and reported.
    pub fn topological_order(&self) -> Result<Vec<FailureId>, Cycle> {
        if let Some(cycle) = self.cycle() {
            return Err(cycle);
        }
        let mut nodes: BTreeSet<FailureId> = BTreeSet::new();
        let mut indegree: BTreeMap<FailureId, usize> = BTreeMap::new();
        let mut adjacency: BTreeMap<FailureId, BTreeSet<FailureId>> = BTreeMap::new();
        for edge in &self.edges {
            nodes.insert(edge.from.clone());
            nodes.insert(edge.to.clone());
            adjacency
                .entry(edge.from.clone())
                .or_default()
                .insert(edge.to.clone());
            *indegree.entry(edge.to.clone()).or_insert(0) += 1;
            indegree.entry(edge.from.clone()).or_insert(0);
        }
        let mut ready: BTreeSet<FailureId> = indegree
            .iter()
            .filter(|(_, degree)| **degree == 0)
            .map(|(node, _)| node.clone())
            .collect();
        let mut order = Vec::new();
        while let Some(node) = ready.iter().next().cloned() {
            ready.remove(&node);
            order.push(node.clone());
            if let Some(nexts) = adjacency.get(&node) {
                for next in nexts {
                    if let Some(degree) = indegree.get_mut(next) {
                        *degree -= 1;
                        if *degree == 0 {
                            ready.insert(next.clone());
                        }
                    }
                }
            }
        }
        if order.len() != nodes.len() {
            let emitted: BTreeSet<FailureId> = order.iter().cloned().collect();
            let remaining: Vec<FailureId> = nodes
                .into_iter()
                .filter(|node| !emitted.contains(node))
                .collect();
            return Err(Cycle { members: remaining });
        }
        Ok(order)
    }

    /// Deterministic JSON for receipts.
    pub fn to_json(&self) -> Json {
        object(vec![
            ("schema", string("tekmerion.failure-graph.v1")),
            ("plane", string("exploration")),
            (
                "edges",
                Json::Arr(self.edges.iter().map(FailureEdge::to_json).collect()),
            ),
        ])
    }

    /// Canonical compact JSON.
    pub fn render_json(&self) -> String {
        encode(&self.to_json())
    }

    fn find_index(&self, from: &FailureId, to: &FailureId, kind: FailureEdgeKind) -> Option<usize> {
        self.edges
            .iter()
            .position(|edge| &edge.from == from && &edge.to == to && edge.kind == kind)
    }
}

fn visit_cycle(
    node: &FailureId,
    adjacency: &BTreeMap<FailureId, BTreeSet<FailureId>>,
    colour: &mut BTreeMap<FailureId, u8>,
    stack: &mut Vec<FailureId>,
) -> Option<Cycle> {
    colour.insert(node.clone(), 1);
    stack.push(node.clone());
    if let Some(nexts) = adjacency.get(node) {
        for next in nexts {
            match colour.get(next).copied().unwrap_or(0) {
                0 => {
                    if let Some(cycle) = visit_cycle(next, adjacency, colour, stack) {
                        return Some(cycle);
                    }
                }
                1 => {
                    if let Some(start) = stack.iter().position(|item| item == next) {
                        return Some(Cycle {
                            members: stack[start..].to_vec(),
                        });
                    }
                }
                _ => {}
            }
        }
    }
    stack.pop();
    colour.insert(node.clone(), 2);
    None
}

// ---------------------------------------------------------------------------
// Negative knowledge
// ---------------------------------------------------------------------------

/// A candidate domain, e.g. one obligation and one arithmetic shape.
///
/// Matching is exact. A subsumption relation would need a proved inclusion
/// certificate, which this layer does not have.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Domain {
    pub key: String,
}

impl Domain {
    /// Construct a domain from its canonical key.
    pub fn new(key: impl Into<String>) -> Self {
        Self { key: key.into() }
    }

    /// The canonical key.
    pub fn as_str(&self) -> &str {
        &self.key
    }
}

/// A typed proof that a candidate belongs to a named class.
///
/// It binds a class key to the digest of a checked membership theorem. A bare
/// 64-hex string is not membership: the constructor requires both the class key
/// and the theorem digest, and both must be 64-character lowercase hex. This is
/// an in-process discipline, not verification of the theorem's contents.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MembershipProof {
    class_key: String,
    theorem_digest: String,
}

impl MembershipProof {
    /// Construct a membership proof from the class key and the digest of the
    /// checked membership theorem.
    pub fn new(
        class_key: impl Into<String>,
        theorem_digest: impl Into<String>,
    ) -> Result<Self, Refusal> {
        let class_key = class_key.into();
        let theorem_digest = theorem_digest.into();
        for (field, value) in [
            ("membership_class_key", class_key.as_str()),
            ("membership_theorem_digest", theorem_digest.as_str()),
        ] {
            if !is_sha256_hex(value) {
                return Err(Refusal::MalformedDigest {
                    field,
                    value: value.to_string(),
                });
            }
        }
        Ok(Self {
            class_key,
            theorem_digest,
        })
    }

    /// The class key this proof is about.
    pub fn class_key(&self) -> &str {
        &self.class_key
    }

    /// The digest of the checked membership theorem.
    pub fn theorem_digest(&self) -> &str {
        &self.theorem_digest
    }
}

/// A named candidate class and the canonical key shared by its declared members.
///
/// A candidate declares a class together with a typed [`MembershipProof`]. A
/// class-wide exclusion is refused for a candidate that declares the class but
/// carries no proof, so a same-key claim or a bare hex digest alone is never
/// enough.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CandidateClass {
    /// The class name, e.g. `"additive-invariant"`.
    pub name: String,
    /// The canonical member key, e.g. the class predicate's digest.
    pub member_key: String,
    /// Proof that a specific candidate belongs to this class. Required on a
    /// candidate's declared membership; absent on a refuted class descriptor.
    membership: Option<MembershipProof>,
}

impl CandidateClass {
    /// Declare a candidate class with no membership proof yet.
    pub fn new(name: impl Into<String>, member_key: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            member_key: member_key.into(),
            membership: None,
        }
    }

    /// Attach the typed proof of this candidate's membership in the class.
    pub fn with_membership_proof(mut self, proof: MembershipProof) -> Self {
        self.membership = Some(proof);
        self
    }

    /// The membership proof, if this descriptor carries one.
    pub fn membership_proof(&self) -> Option<&MembershipProof> {
        self.membership.as_ref()
    }

    fn to_json(&self) -> Json {
        object(vec![
            ("name", string(self.name.as_str())),
            ("member_key", string(self.member_key.as_str())),
            (
                "membership_proof",
                match &self.membership {
                    Some(proof) => object(vec![
                        ("class_key", string(proof.class_key())),
                        ("theorem_digest", string(proof.theorem_digest())),
                    ]),
                    None => Json::Null,
                },
            ),
        ])
    }
}

/// The exact proposition or candidate class a certified exclusion covers.
///
/// A scope carries at least one selector. When it carries more than one, every
/// selector must match: a scope never widens to a whole domain. An empty scope
/// covers nothing, so a certified impossibility without a scope can never
/// exclude.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ExclusionScope {
    /// The exact proposition digest the exclusion covers.
    pub proposition_digest: Option<String>,
    /// The exact candidate id the exclusion covers.
    pub candidate_id: Option<String>,
    /// The declared candidate class the exclusion covers.
    pub candidate_class: Option<CandidateClass>,
}

impl ExclusionScope {
    /// A scope covering exactly one proposition digest.
    pub fn for_proposition(digest: impl Into<String>) -> Self {
        Self {
            proposition_digest: Some(digest.into()),
            ..Self::default()
        }
    }

    /// A scope covering exactly one candidate id.
    pub fn for_candidate(id: impl Into<String>) -> Self {
        Self {
            candidate_id: Some(id.into()),
            ..Self::default()
        }
    }

    /// A scope covering the declared members of one candidate class.
    pub fn for_class(class: CandidateClass) -> Self {
        Self {
            candidate_class: Some(class),
            ..Self::default()
        }
    }

    /// Whether the scope carries no selector at all.
    pub fn is_empty(&self) -> bool {
        self.proposition_digest.is_none()
            && self.candidate_id.is_none()
            && self.candidate_class.is_none()
    }

    /// Whether the scope identifies a proposition or class.
    ///
    /// A candidate id narrows a scope but does not identify a proposition, so a
    /// candidate-id-only scope cannot certify an exclusion.
    pub fn identifies_proposition(&self) -> bool {
        self.proposition_digest.is_some() || self.candidate_class.is_some()
    }

    /// Whether the scope covers this exact candidate.
    ///
    /// Every selector the scope carries must match. A candidate that does not
    /// expose a selector (no proposition digest, no class membership) is never
    /// covered by a scope that names that selector.
    pub fn covers(&self, candidate: &Candidate) -> bool {
        if self.is_empty() {
            return false;
        }
        if let Some(digest) = &self.proposition_digest {
            if candidate.proposition_digest.as_deref() != Some(digest.as_str()) {
                return false;
            }
        }
        if let Some(id) = &self.candidate_id {
            if candidate.id != *id {
                return false;
            }
        }
        if let Some(class) = &self.candidate_class {
            let Some(membership) = &candidate.class else {
                return false;
            };
            if membership.name != class.name || membership.member_key != class.member_key {
                return false;
            }
            // A class-wide exclusion needs a typed membership proof that binds
            // this class key to a checked membership theorem. A bare class key
            // or a syntactic hex string is not enough.
            let Some(proof) = membership.membership_proof() else {
                return false;
            };
            if proof.class_key() != class.member_key || !is_sha256_hex(proof.theorem_digest()) {
                return false;
            }
            // If the scope's class descriptor carries a proof, the candidate
            // must carry the same theorem digest.
            if let Some(expected) = class.membership_proof() {
                if proof.theorem_digest() != expected.theorem_digest() {
                    return false;
                }
            }
        }
        true
    }

    /// Deterministic JSON for receipts.
    pub fn to_json(&self) -> Json {
        object(vec![
            (
                "proposition_digest",
                optional_string(self.proposition_digest.as_deref()),
            ),
            (
                "candidate_id",
                optional_string(self.candidate_id.as_deref()),
            ),
            (
                "candidate_class",
                match &self.candidate_class {
                    Some(class) => class.to_json(),
                    None => Json::Null,
                },
            ),
        ])
    }
}

/// A candidate that negative knowledge might exclude or deprioritise.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Candidate {
    pub id: String,
    pub domain: Domain,
    /// The exact proposition this candidate proposes, if known.
    pub proposition_digest: Option<String>,
    /// This candidate's declared membership in a named class, if any.
    pub class: Option<CandidateClass>,
    /// The semantic context this candidate is evaluated in, if known. A
    /// certified exclusion binds this digest; a candidate with no context is
    /// fail-closed and cannot be excluded.
    pub semantics_digest: Option<String>,
}

impl Candidate {
    /// Construct a candidate in a domain with no proposition digest or class.
    pub fn new(id: impl Into<String>, domain: Domain) -> Self {
        Self {
            id: id.into(),
            domain,
            proposition_digest: None,
            class: None,
            semantics_digest: None,
        }
    }

    /// Attach the exact proposition digest this candidate proposes.
    pub fn with_proposition_digest(mut self, digest: impl Into<String>) -> Self {
        self.proposition_digest = Some(digest.into());
        self
    }

    /// Declare this candidate a member of a named candidate class.
    pub fn with_class(mut self, class: CandidateClass) -> Self {
        self.class = Some(class);
        self
    }

    /// Declare the semantic context this candidate is evaluated in.
    pub fn with_semantics_digest(mut self, digest: impl Into<String>) -> Self {
        self.semantics_digest = Some(digest.into());
        self
    }
}

/// What a negative-knowledge entry is allowed to do.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Authority {
    /// A proved impossibility that may exclude candidates in its domain.
    CertifiedImpossibility,
    /// A repeated strategy failure that may only affect scheduling.
    EmpiricalStrategyFailure,
}

impl Authority {
    /// A stable lowercase tag for records.
    pub fn as_str(self) -> &'static str {
        match self {
            Authority::CertifiedImpossibility => "certified_impossibility",
            Authority::EmpiricalStrategyFailure => "empirical_strategy_failure",
        }
    }

    /// Parse a tag produced by [`Authority::as_str`].
    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "certified_impossibility" => Some(Authority::CertifiedImpossibility),
            "empirical_strategy_failure" => Some(Authority::EmpiricalStrategyFailure),
            _ => None,
        }
    }
}

/// One negative-knowledge entry.
///
/// `attempts` and `scheduling_weight` are meaningful for
/// [`Authority::EmpiricalStrategyFailure`]. A certified impossibility carries
/// evidence for the impossibility and an [`ExclusionScope`]; it is not a
/// scheduling hint.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NegativeKnowledge {
    pub id: KnowledgeId,
    pub kind: FailureKind,
    pub statement: String,
    pub domain: Domain,
    pub authority: Authority,
    /// The exact scope a certified impossibility covers. Empty for empirical
    /// entries and never widened to the whole domain.
    pub scope: ExclusionScope,
    pub evidence: Vec<Evidence>,
    pub attempts: u32,
    pub scheduling_weight: u32,
}

impl NegativeKnowledge {
    /// A certified impossibility in `domain`.
    ///
    /// The returned entry has an empty scope; call
    /// [`NegativeKnowledge::with_scope`] to bind it to the exact proposition,
    /// candidate, or class it covers. A certified entry without a scope is
    /// refused by [`NegativeKnowledgeRegistry::add`].
    pub fn certified(
        id: impl Into<KnowledgeId>,
        kind: FailureKind,
        statement: impl Into<String>,
        domain: Domain,
    ) -> Self {
        Self {
            id: id.into(),
            kind,
            statement: statement.into(),
            domain,
            authority: Authority::CertifiedImpossibility,
            scope: ExclusionScope::default(),
            evidence: Vec::new(),
            attempts: 0,
            scheduling_weight: 0,
        }
    }

    /// An empirical strategy failure observed `attempts` times.
    ///
    /// The scheduling weight defaults to the attempt count; it is never an
    /// exclusion.
    pub fn empirical(
        id: impl Into<KnowledgeId>,
        kind: FailureKind,
        statement: impl Into<String>,
        domain: Domain,
        attempts: u32,
    ) -> Self {
        Self {
            id: id.into(),
            kind,
            statement: statement.into(),
            domain,
            authority: Authority::EmpiricalStrategyFailure,
            scope: ExclusionScope::default(),
            evidence: Vec::new(),
            attempts,
            scheduling_weight: attempts,
        }
    }

    /// Bind this entry to the exact scope it covers.
    pub fn with_scope(mut self, scope: ExclusionScope) -> Self {
        self.scope = scope;
        self
    }

    pub fn with_evidence(mut self, evidence: Vec<Evidence>) -> Self {
        self.evidence = evidence;
        self
    }

    pub fn with_scheduling_weight(mut self, weight: u32) -> Self {
        self.scheduling_weight = weight;
        self
    }

    /// Deterministic JSON for receipts.
    pub fn to_json(&self) -> Json {
        object(vec![
            ("id", string(self.id.as_str())),
            ("kind", string(self.kind.as_str())),
            ("statement", string(self.statement.as_str())),
            ("domain", string(self.domain.as_str())),
            ("authority", string(self.authority.as_str())),
            ("scope", self.scope.to_json()),
            (
                "evidence",
                Json::Arr(self.evidence.iter().map(Evidence::to_json).collect()),
            ),
            ("attempts", Json::Num(self.attempts as f64)),
            (
                "scheduling_weight",
                Json::Num(self.scheduling_weight as f64),
            ),
        ])
    }
}

/// What the registry permits for one candidate.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum KnowledgeDecision {
    /// A certified impossibility whose scope covers this exact candidate; the
    /// candidate may be excluded.
    Exclude { knowledge: KnowledgeId },
    /// An empirical failure suggests deprioritising; the candidate is not excluded.
    Schedule { weight: u32 },
    /// Nothing known; the candidate is permitted.
    Permit,
}

/// A registry of negative knowledge with an enforced authority split.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct NegativeKnowledgeRegistry {
    entries: Vec<NegativeKnowledge>,
}

impl NegativeKnowledgeRegistry {
    /// An empty registry.
    pub fn new() -> Self {
        Self::default()
    }

    /// Add an entry.
    ///
    /// A certified impossibility must carry at least one
    /// [`EvidenceAuthority::CertifiedExclusion`] item, and that item's
    /// [`CertifiedExclusion`] token must bind exactly the entry's
    /// [`ExclusionScope`]. A non-empty scope and observed evidence alone are not
    /// enough. An empirical strategy failure must record at least one attempt.
    /// Ids are unique.
    pub fn add(&mut self, entry: NegativeKnowledge) -> Result<(), String> {
        if entry.id.is_empty() {
            return Err("negative-knowledge id is empty".to_string());
        }
        if entry.statement.trim().is_empty() {
            return Err(format!(
                "negative-knowledge {:?} has an empty statement",
                entry.id.as_str()
            ));
        }
        if self.entries.iter().any(|existing| existing.id == entry.id) {
            return Err(format!(
                "duplicate negative-knowledge id {:?}",
                entry.id.as_str()
            ));
        }
        match entry.authority {
            Authority::CertifiedImpossibility => {
                if entry.evidence.is_empty() {
                    return Err(format!(
                        "certified impossibility {:?} has no evidence",
                        entry.id.as_str()
                    ));
                }
                if entry.scope.is_empty() {
                    return Err(format!(
                        "certified impossibility {:?} has no exclusion scope; a domain alone \
                         does not identify what is impossible",
                        entry.id.as_str()
                    ));
                }
                if !entry.scope.identifies_proposition() {
                    return Err(format!(
                        "certified impossibility {:?} has a candidate-only scope; a candidate id \
                         does not identify a proposition",
                        entry.id.as_str()
                    ));
                }
                let certification = entry
                    .evidence
                    .iter()
                    .filter_map(Evidence::certification)
                    .find(|certified| *certified.scope() == entry.scope);
                if certification.is_none() {
                    return Err(format!(
                        "certified impossibility {:?} has no certified exclusion bound to its \
                         scope; observed or validated evidence cannot exclude",
                        entry.id.as_str()
                    ));
                }
            }
            Authority::EmpiricalStrategyFailure if entry.attempts == 0 => {
                return Err(format!(
                    "empirical strategy failure {:?} records zero attempts",
                    entry.id.as_str()
                ));
            }
            _ => {}
        }
        self.entries.push(entry);
        Ok(())
    }

    /// All entries in insertion order.
    pub fn entries(&self) -> &[NegativeKnowledge] {
        &self.entries
    }

    /// The number of entries.
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Whether the registry is empty.
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Whether a candidate may be excluded in `domain`.
    ///
    /// True only when [`Self::exclusion_decision`] finds an entry that passes the
    /// domain-equality guard, identifies a proposition, covers this exact
    /// candidate, carries a certified exclusion, and binds the candidate's
    /// semantic-context digest. Empirical failures never exclude.
    pub fn may_exclude(&self, candidate: &Candidate, domain: &Domain) -> bool {
        self.exclusion_decision(candidate, domain).is_some()
    }

    /// The scheduling weight contributed by empirical failures in `domain`.
    ///
    /// Certified impossibilities do not contribute. Returns 0 when nothing is
    /// known.
    pub fn scheduling_weight(&self, domain: &Domain) -> u32 {
        self.entries
            .iter()
            .filter(|entry| {
                entry.authority == Authority::EmpiricalStrategyFailure && &entry.domain == domain
            })
            .map(|entry| entry.scheduling_weight)
            .max()
            .unwrap_or(0)
    }

    /// The full decision for a candidate: exclude, schedule, or permit.
    ///
    /// This shares [`Self::exclusion_decision`] with [`Self::may_exclude`], so the
    /// domain-equality, scope, semantic-context and authority guards cannot
    /// diverge. A candidate outside `domain` is never excluded or scheduled by
    /// that domain's entries.
    pub fn decision(&self, candidate: &Candidate, domain: &Domain) -> KnowledgeDecision {
        if let Some(entry) = self.exclusion_decision(candidate, domain) {
            return KnowledgeDecision::Exclude {
                knowledge: entry.id.clone(),
            };
        }
        if &candidate.domain != domain {
            return KnowledgeDecision::Permit;
        }
        let weight = self.scheduling_weight(domain);
        if weight > 0 {
            KnowledgeDecision::Schedule { weight }
        } else {
            KnowledgeDecision::Permit
        }
    }

    /// Deterministic JSON for receipts.
    pub fn to_json(&self) -> Json {
        object(vec![
            ("schema", string("tekmerion.negative-knowledge.v1")),
            ("plane", string("exploration")),
            (
                "entries",
                Json::Arr(
                    self.entries
                        .iter()
                        .map(NegativeKnowledge::to_json)
                        .collect(),
                ),
            ),
        ])
    }

    /// Canonical compact JSON.
    pub fn render_json(&self) -> String {
        encode(&self.to_json())
    }

    /// The single exclusion guard shared by [`Self::may_exclude`] and
    /// [`Self::decision`].
    ///
    /// It enforces, in order: the candidate lies in `domain`, the entry's domain
    /// is exactly `domain`, the scope identifies a proposition and covers the
    /// candidate, the entry carries a certified exclusion bound to its scope, and
    /// the candidate's semantic-context digest equals the certification's. If no
    /// binding can be established, no exclusion is returned; negative knowledge
    /// is then scheduling-only.
    fn exclusion_decision(
        &self,
        candidate: &Candidate,
        domain: &Domain,
    ) -> Option<&NegativeKnowledge> {
        if &candidate.domain != domain {
            return None;
        }
        let candidate_semantics = candidate.semantics_digest.as_deref()?;
        if !is_sha256_hex(candidate_semantics) {
            return None;
        }
        self.entries.iter().find(|entry| {
            entry.authority == Authority::CertifiedImpossibility
                && &entry.domain == domain
                && entry.scope.identifies_proposition()
                && entry.scope.covers(candidate)
                && entry
                    .evidence
                    .iter()
                    .filter_map(Evidence::certification)
                    .any(|certified| certification_binds(entry, certified, candidate_semantics))
        })
    }
}

/// Whether a certification binds an entry's scope and the candidate's semantic
/// context.
fn certification_binds(
    entry: &NegativeKnowledge,
    certified: &CertifiedExclusion,
    candidate_semantics: &str,
) -> bool {
    if certified.scope() != &entry.scope {
        return false;
    }
    if !is_sha256_hex(certified.semantics_digest())
        || certified.semantics_digest() != candidate_semantics
    {
        return false;
    }
    if let Some(proposition) = entry.scope.proposition_digest.as_deref() {
        if certified.proposition_digest() != proposition {
            return false;
        }
    }
    if let Some(class) = entry.scope.candidate_class.as_ref() {
        if certified.proposition_digest() != class.member_key {
            return false;
        }
    }
    true
}

// ---------------------------------------------------------------------------
// JSON helpers
// ---------------------------------------------------------------------------

fn object(entries: Vec<(&str, Json)>) -> Json {
    let mut map = BTreeMap::new();
    for (key, value) in entries {
        map.insert(key.to_string(), value);
    }
    Json::Obj(map)
}

fn string(value: &str) -> Json {
    Json::Str(value.to_string())
}

fn optional_string(value: Option<&str>) -> Json {
    match value {
        Some(text) => string(text),
        None => Json::Null,
    }
}

fn field<'a>(value: &'a Json, key: &str) -> Result<&'a Json, String> {
    value
        .get(key)
        .ok_or_else(|| format!("missing field {key:?}"))
}

fn field_str(value: &Json, key: &str) -> Result<String, String> {
    field(value, key)?
        .as_str()
        .map(str::to_owned)
        .ok_or_else(|| format!("field {key:?} is not a string"))
}

fn field_array<'a>(value: &'a Json, key: &str) -> Result<&'a [Json], String> {
    field(value, key)?
        .as_array()
        .ok_or_else(|| format!("field {key:?} is not an array"))
}

fn field_u64(value: &Json, key: &str) -> Result<u64, String> {
    json_u64(field(value, key)?, key)
}

fn json_u64(value: &Json, label: &str) -> Result<u64, String> {
    match value {
        Json::Num(number)
            if number.is_finite()
                && *number >= 0.0
                && number.fract() == 0.0
                && *number <= u64::MAX as f64 =>
        {
            Ok(*number as u64)
        }
        _ => Err(format!(
            "field {label:?} is not a non-negative 64-bit integer"
        )),
    }
}

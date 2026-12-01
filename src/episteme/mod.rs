//! Episteme — the typed evidence schema for evidence-guided compiler research.
//!
//! This is **research infrastructure**, not part of the verification product. It
//! is not on the native verdict path: [`crate::native::check`] never calls it, and
//! nothing here may acquire authority over the kernel, the checker, the evaluator,
//! the axiom policy, the theorem statements, the resource limits or sealed data.
//!
//! The four kinds of knowledge are kept distinct rather than conflated:
//!
//! * an [`Observation`](evidence::Observation) is a measurement together with the
//!   receipt that carries it,
//! * a [`Hypothesis`](hypothesis::Hypothesis) is a falsifiable statement plus its
//!   current status,
//! * an [`ExperimentRecord`](experiment::ExperimentRecord) is one intervention
//!   with a baseline, a candidate, a prediction and a verdict,
//! * an [`Applicability`](applicability::Applicability) states the premises under
//!   which a mechanism is claimed to work.
//!
//! The store ([`EvidenceStore`](provenance::EvidenceStore)) is append-only and
//! content-addressed: a correction supersedes an earlier record, it never rewrites
//! it.

pub mod applicability;
pub mod applicability_calculus;
pub mod assurance_closure;
pub mod chronology;
pub mod evidence;
pub mod experiment;
pub mod hypothesis;
pub mod import;
pub mod intervention;
pub mod lever;
pub mod provenance;
pub mod query;

pub use applicability::{Applicability, Mechanism};
// The applicability calculus. `Hypothesis` is aliased because the evidence
// schema already re-exports a different `Hypothesis` at this level; the
// calculus type remains reachable as
// `episteme::applicability_calculus::Hypothesis` and as
// `episteme::ApplicabilityHypothesis`.
pub use applicability_calculus::{
    le_pow2, Antecedent, Check, Conclusion, CorrespondenceKind, CorrespondenceObligation, Expr,
    QuantifiedVariable, Quantifier, Subject, Theorem, ValidationRequirement, Verdict, Violation,
};
pub use applicability_calculus::Hypothesis as ApplicabilityHypothesis;
pub use assurance_closure::{
    validate_derivation, AdmissionError, AdmissionLedger, Claim, DerivationRecord,
    EffectiveAdmissionState, EvidenceCategory, EvidenceItem, Issuance, Reauthorisation,
    RecordedLocalState, RevalidationReport, SourceSnapshot, ValidatedDerivation,
};
pub use chronology::{Chronology, PreRegistration};
pub use evidence::{
    Accounting, ArtifactDigest, BenchmarkId, DependencyCharging, Derivation, DerivationOp,
    EnvironmentId, EvaluationExposure, EvidenceKind, ExperimentId, HypothesisId, InterventionId,
    Measurement, MechanismId, Observation, ObservationId, ObservationValue, PreRegistrationId,
    Preparation, Quantity, SchemaError, SimulationBackend, SnapshotId, SolverPolicy,
};
pub use experiment::{ExperimentRecord, ExperimentVerdict, Prediction};
pub use hypothesis::{Hypothesis, HypothesisStatus};
pub use import::{
    historical_experiment_ids, historical_mechanisms, import_historical, ImportError,
    ImportOutcome, ImportReport, ImportStatus, ImportedObservation, UnresolvedImport,
};
pub use intervention::Intervention;
pub use lever::{
    check_contract, parse_events, LeverContract, LeverExpectation, LeverReport, LeverTally,
    LeverViolation,
};
pub use provenance::{
    Checkpoint, EvidenceStore, JournalEntry, JournalKind, StoreError, EVIDENCE_ENCODING_VERSION,
    EVIDENCE_SCHEMA_VERSION,
};

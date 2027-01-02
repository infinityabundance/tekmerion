//! Counterexample-directed conjecture refinement (T11.139.19).
//!
//! A conjecture is a [`RelationshipCandidate`] that the exact
//! [`MachineSemantics`] verifier refused.  This module deterministically
//! generates a bounded, ordered family of weaker candidate relations and
//! returns the first one that the same exact verifier certifies.  When none is
//! certified the refinement fails closed with the remaining verifier refusal.
//!
//! # Trust boundary
//!
//! A [`CounterexampleWitness`] is a bounded concrete simulation/refutation
//! witness supplied by the caller.  It is **outside trust**:
//!
//! * it may refute (a witness that is a model of the supplied exact semantics
//!   and violates a relation proves that relation is not entailed);
//! * it may guide deterministic ordering and pruning of candidate guards and
//!   carry orientations;
//! * it can **never** certify anything.  Every accepted refinement carries the
//!   exact [`VerificationEvidence`] produced by [`MachineSemantics`] (the
//!   rational linear-span certificate, plus `CertifiedCarryBound` for the carry
//!   bound).  The counterexample is not a premise of any certificate.
//!
//! A witness is validated against the supplied semantics before use: every
//! required atom must be assigned, every absolute value must fit the declared
//! bound and the refinement budget, every supplied fact and nonnegativity
//! witness must hold at the witness, and the failed conjectured relation must
//! be nonzero at the witness.  An out-of-domain witness is refused and
//! certifies nothing.
//!
//! # Weakening axes
//!
//! The generated family covers three weakening axes, in this fixed order:
//!
//! 1. **Word-width congruence** (`RefinementAxis::WordCongruence`): an integer
//!    equality `x = y` is weakened to `x = y (mod 2^w)` with an explicit
//!    quotient-witness atom `q` registered in the semantics facts, certified by
//!    the exact verifier of [`RelationshipCandidate::Congruence`] (a quotient
//!    witness, never silently interpreted).  The widths are the supplied
//!    [`RefinementBudget::word_bits`] order.
//! 2. **Carry-difference** (`RefinementAxis::CarryDifference`): expose the
//!    discrepancy as `x - y = 2^w * c` with a registered bounded carry/borrow
//!    atom `c`, together with a [`RelationshipCandidate::CarryBound`]
//!    `0 <= c <= upper` and its supplied nonnegative residue witness.  Both
//!    parts are certified by the exact verifier; the bound certificate is
//!    preserved in the accepted refinement.
//! 3. **Conditional / guarded** (`RefinementAxis::Conditional`): add a bounded
//!    guard `atom = endpoint` taken from the endpoint of a supplied bounded
//!    atom (a generated carry bound or a supplied nonnegativity witness), and
//!    certify the conclusion against the exact semantics augmented with that
//!    guard fact.  Guards that are inconsistent with the supplied linear facts
//!    or contradict a supplied nonnegativity bound are rejected; guards that
//!    the base semantics already entail are rejected as unnecessary; guards
//!    that hold at the counterexample are excluded by the counterexample-guided
//!    selection (they cannot separate a refuted conclusion).
//!
//! # Determinism and bounds
//!
//! Candidate generation is deterministic and bounded by
//! [`RefinementBudget`]: `max_candidates` caps the total generated family,
//! `max_aux_atoms` caps the semantics atoms considered as quotient witnesses,
//! `max_guards` caps the guard candidates, and the budget is validated against
//! hard ceilings before any work.  There is no exhaustive or unbounded search,
//! and no target, task, register, curve or modulus literal is consulted.

use std::cmp::Ordering;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use super::exact_int::ExactInt;
use super::linear_certificate::{
    find_certificate_with_budgets, Budgets, Fraction, LinearForm, ObstructionRefusal,
};
use super::relationship_discovery::{
    discover_relationships_with_budgets, generate_candidates_from_semantics,
    CandidateDecisionRecord, CandidateOutcome, CandidateStatus, CarryBoundCertificate,
    DiscoveredRelationships, MachineSemantics, RelationshipCandidate, RelationshipClass,
    RelationshipRefusal, VerificationEvidence, VerificationOutcome,
};

/// Hard ceiling on a refinement word width in bits.
const MAX_REFINEMENT_WORD_BITS: u32 = 1024;
/// Hard ceiling on the declared counterexample value bound in bits.
const MAX_REFINEMENT_WITNESS_BITS: u32 = 4096;
/// Hard ceiling on the number of word widths in a budget.
const MAX_WORD_WIDTH_ENTRIES: usize = 64;
/// Hard ceiling on the number of auxiliary atoms considered.
const MAX_AUX_ATOMS_HARD: usize = 64;
/// Hard ceiling on the number of guard candidates considered.
const MAX_GUARDS_HARD: usize = 64;
/// Hard ceiling on the total number of generated candidates.
const MAX_CANDIDATES_HARD: usize = 4096;
/// Hard ceiling on the free-parameter magnitude tried by exact countermodel
/// synthesis.
const MAX_COUNTERMODEL_FREE_ABS_HARD: u64 = 1024;
/// Stable provenance tag for synthesized exact countermodels.
const COUNTERMODEL_SOURCE: &str = "exact-countermodel-synthesis:bounded-rational-rref";

/// A bounded concrete counterexample supplied by an untrusted simulation.
///
/// The witness is a concrete assignment of exact integers to named atoms with
/// a declared bound `max_abs_bits`.  It may refute or guide refinement
/// candidate selection, but it never certifies a relation: every acceptance is
/// produced by the exact semantics verifier.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CounterexampleWitness {
    /// Concrete atom values.
    pub values: BTreeMap<String, ExactInt>,
    /// Declared bound: every `|value|` must have bit length at most this.
    pub max_abs_bits: u32,
    /// Stable provenance description of the simulation run.
    pub source: String,
}

impl CounterexampleWitness {
    /// Construct a bounded witness with a stable source description.
    pub fn new(
        source: impl Into<String>,
        max_abs_bits: u32,
        values: BTreeMap<String, ExactInt>,
    ) -> CounterexampleWitness {
        CounterexampleWitness {
            values,
            max_abs_bits,
            source: source.into(),
        }
    }

    /// Add or replace one atom value (builder style).
    pub fn with_value(mut self, atom: impl Into<String>, value: ExactInt) -> CounterexampleWitness {
        self.values.insert(atom.into(), value);
        self
    }

    /// The assigned value of `atom`, if present.
    pub fn value(&self, atom: &str) -> Option<&ExactInt> {
        self.values.get(atom)
    }
}

/// Explicit deterministic bounds for bounded exact countermodel synthesis.
///
/// The search runs exact rational elimination over the supplied semantics
/// facts, then enumerates integer values for the free parameters within
/// `max_free_abs` in a fixed deterministic order, stopping after `max_trials`
/// assignments.  It fails closed when no bounded model is found.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CountermodelSearchBudget {
    /// Magnitude bound for each free parameter tried by the search.
    pub max_free_abs: u64,
    /// Hard cap on free-parameter assignments evaluated.
    pub max_trials: u64,
}

impl Default for CountermodelSearchBudget {
    fn default() -> Self {
        CountermodelSearchBudget {
            max_free_abs: 4,
            max_trials: 4096,
        }
    }
}

impl CountermodelSearchBudget {
    /// Replace the free-parameter magnitude bound (builder style).
    pub fn with_max_free_abs(mut self, max_free_abs: u64) -> CountermodelSearchBudget {
        self.max_free_abs = max_free_abs;
        self
    }

    /// Replace the trial cap (builder style).
    pub fn with_max_trials(mut self, max_trials: u64) -> CountermodelSearchBudget {
        self.max_trials = max_trials;
        self
    }
}

/// Whether refinement is guided by the validated counterexample witness.
///
/// `Unguided` keeps the same exact-verifier acceptance and validation rules
/// but disables the witness's ordering of carry orientations and its pruning
/// of guards that hold at the witness.  It exists as the causal-control
/// baseline.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CounterexampleGuidance {
    /// Witness-guided ordering and guard pruning enabled.
    Guided,
    /// Witness guidance disabled (canonical ordering, all guards eligible).
    Unguided,
}

impl CounterexampleGuidance {
    /// Stable lower-case identifier.
    pub fn as_str(self) -> &'static str {
        match self {
            CounterexampleGuidance::Guided => "guided",
            CounterexampleGuidance::Unguided => "unguided",
        }
    }
}

/// Exact work counters for one controlled refinement call.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RefinementDiagnostics {
    /// Calls to the exact `MachineSemantics` candidate verifier.
    pub exact_verifier_calls: usize,
    /// Direct exact linear certificate searches (guard consistency checks).
    pub exact_certificate_searches: usize,
    /// Refinement candidates evaluated by the exact verifier.
    pub candidates_attempted: usize,
    /// Deduplicated guard candidates considered by the family builder.
    pub guard_candidates_total: usize,
    /// Guard candidates excluded because they hold at the witness (guided only).
    pub guard_candidates_excluded_by_witness: usize,
}

/// An independently validated exact countermodel for a refused conjecture.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ExactCountermodel {
    /// The validated bounded concrete witness (outside trust).
    pub witness: CounterexampleWitness,
    /// Number of supplied semantics facts validated at the witness.
    pub facts_validated: usize,
    /// Number of supplied nonnegativity witnesses validated at the witness.
    pub nonnegativity_validated: usize,
    /// Number of required atoms assigned by the witness.
    pub required_atoms: usize,
    /// Exact nonzero residual of the failed relation at the witness.
    pub failed_relation_residual: Fraction,
}

/// Explicit deterministic bounds for counterexample-directed refinement.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RefinementBudget {
    /// Maximum total number of generated/attempted weaker candidates.
    pub max_candidates: usize,
    /// Maximum allowed witness value bound in bits.
    pub max_witness_bits: u32,
    /// Ordered word widths (bits) tried by the congruence and carry axes.
    pub word_bits: Vec<u32>,
    /// Maximum semantics atoms considered as auxiliary (quotient) witnesses.
    pub max_aux_atoms: usize,
    /// Maximum guard candidates taken from supplied bounded atoms.
    pub max_guards: usize,
}

impl Default for RefinementBudget {
    fn default() -> Self {
        RefinementBudget {
            max_candidates: 32,
            max_witness_bits: 128,
            word_bits: vec![64, 32, 16, 8],
            max_aux_atoms: 8,
            max_guards: 8,
        }
    }
}

impl RefinementBudget {
    /// Replace the candidate budget (builder style).
    pub fn with_max_candidates(mut self, max_candidates: usize) -> RefinementBudget {
        self.max_candidates = max_candidates;
        self
    }

    /// Replace the ordered word-width list (builder style).
    pub fn with_word_bits(mut self, word_bits: Vec<u32>) -> RefinementBudget {
        self.word_bits = word_bits;
        self
    }
}

/// The weakening axis of a refinement candidate.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum RefinementAxis {
    /// Word-width congruence `x = y (mod 2^w)` with a quotient witness.
    WordCongruence,
    /// Carry/borrow difference `x - y = 2^w * c` with a bounded carry atom.
    CarryDifference,
    /// Conditional/guarded implication `guard => x = y`.
    Conditional,
}

impl RefinementAxis {
    /// Stable lower-case identifier for deterministic renderings.
    pub fn as_str(self) -> &'static str {
        match self {
            RefinementAxis::WordCongruence => "word_congruence",
            RefinementAxis::CarryDifference => "carry_difference",
            RefinementAxis::Conditional => "conditional",
        }
    }
}

impl fmt::Display for RefinementAxis {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// A deterministic weaker candidate generated for a failed conjecture.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RefinementCandidate {
    /// `x = y (mod 2^word_bits)` with quotient-witness atom `quotient_atom`.
    WordCongruence {
        /// Left-hand atom.
        x: String,
        /// Right-hand atom.
        y: String,
        /// Word width `w` (modulus `2^w`).
        word_bits: u32,
        /// Registered quotient-witness atom.
        quotient_atom: String,
    },
    /// `x - y = 2^word_bits * carry_atom` with the bounded carry/borrow
    /// `0 <= carry_atom <= upper` witnessed by `residue_atom >= 0`.
    CarryDifference {
        /// Left-hand atom.
        x: String,
        /// Right-hand atom.
        y: String,
        /// Word width `w` (factor `2^w`).
        word_bits: u32,
        /// Registered bounded carry/borrow atom.
        carry_atom: String,
        /// Upper bound on the carry/borrow atom.
        upper: Fraction,
        /// Supplied nonnegative complement atom.
        residue_atom: String,
    },
    /// Conditional/guarded implication
    /// `(guard_atom = guard_value) => x = y`.
    Guarded {
        /// Left-hand atom.
        x: String,
        /// Right-hand atom.
        y: String,
        /// Guard atom.
        guard_atom: String,
        /// Guard endpoint value.
        guard_value: Fraction,
        /// Provenance of the guard endpoint.
        guard_source: String,
    },
}

impl RefinementCandidate {
    /// The weakening axis of this candidate.
    pub fn axis(&self) -> RefinementAxis {
        match self {
            RefinementCandidate::WordCongruence { .. } => RefinementAxis::WordCongruence,
            RefinementCandidate::CarryDifference { .. } => RefinementAxis::CarryDifference,
            RefinementCandidate::Guarded { .. } => RefinementAxis::Conditional,
        }
    }

    /// Stable deterministic rendering of the weakened candidate.
    pub fn render(&self) -> String {
        match self {
            RefinementCandidate::WordCongruence {
                x,
                y,
                word_bits,
                quotient_atom,
            } => format!(
                "{x} = {y} (mod 2^{word_bits}) [quotient {quotient_atom}]"
            ),
            RefinementCandidate::CarryDifference {
                x,
                y,
                word_bits,
                carry_atom,
                upper,
                residue_atom,
            } => format!(
                "{x} - {y} = 2^{word_bits} * {carry_atom}, 0 <= {carry_atom} <= {} [residue {residue_atom} >= 0]",
                render_fraction(upper)
            ),
            RefinementCandidate::Guarded {
                x,
                y,
                guard_atom,
                guard_value,
                ..
            } => format!(
                "({guard_atom} = {}) => {x} = {y}",
                render_fraction(guard_value)
            ),
        }
    }
}

impl fmt::Display for RefinementCandidate {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.render())
    }
}

/// Provenance of a conditional guard.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ConditionalGuard {
    /// Guard atom.
    pub atom: String,
    /// Guard endpoint value.
    pub value: Fraction,
    /// Provenance of the endpoint (which supplied bound produced it).
    pub source: String,
    /// Exact guard assumption `atom - value = 0` added to the semantics.
    pub relation: LinearForm,
    /// Number of facts in the guarded semantics (base facts + guard).
    pub guarded_semantics_facts: usize,
}

/// How a refinement candidate was settled.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RefinementAttemptOutcome {
    /// Certified by the exact semantics verifier.
    Certified {
        /// Exact linear relation certified.
        relation: LinearForm,
        /// Exact verifier evidence.
        verification: VerificationEvidence,
        /// Carry-bound certificate for the carry-difference axis.
        carry_bound: Option<CarryBoundCertificate>,
        /// Guard provenance for the conditional axis.
        guard: Option<ConditionalGuard>,
    },
    /// Refused with a typed refusal; never accepted.
    Refused(RelationshipRefusal),
}

/// One evaluated refinement candidate.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RefinementAttempt {
    /// Position in the deterministic candidate family.
    pub candidate_index: usize,
    /// The weaker candidate.
    pub candidate: RefinementCandidate,
    /// Exact outcome.
    pub outcome: RefinementAttemptOutcome,
}

/// The accepted weaker relation with its exact certification and provenance.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AcceptedRefinement {
    /// Weakening axis.
    pub axis: RefinementAxis,
    /// The accepted weaker candidate.
    pub candidate: RefinementCandidate,
    /// Position in the deterministic candidate family.
    pub candidate_index: usize,
    /// Exact linear relation certified.
    pub relation: LinearForm,
    /// Exact verifier evidence for `relation`.
    pub verification: VerificationEvidence,
    /// Exact carry-bound certificate when the accepted axis is carry-difference.
    pub carry_bound: Option<CarryBoundCertificate>,
    /// Guard provenance when the accepted axis is conditional.
    pub guard: Option<ConditionalGuard>,
}

/// What triggered a refinement.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RefinementTrigger {
    /// Direct call with the failed candidate and its refusal.
    Direct {
        /// The exact verifier refusal of the conjecture.
        refusal: RelationshipRefusal,
    },
    /// Refinement of one refused evaluation record from a discovery step.
    CandidateDecision {
        /// Candidate index in the supplied list.
        candidate_index: usize,
        /// The exact verifier refusal recorded for the decision.
        refusal: RelationshipRefusal,
    },
    /// Refinement of one refused terminal disposition of a discovery run.
    CandidateDisposition {
        /// Candidate index in the supplied list.
        candidate_index: usize,
        /// The exact verifier refusal recorded for the disposition.
        refusal: RelationshipRefusal,
    },
}

impl RefinementTrigger {
    /// Stable identifier for the trigger kind.
    pub fn as_str(&self) -> &'static str {
        match self {
            RefinementTrigger::Direct { .. } => "direct",
            RefinementTrigger::CandidateDecision { .. } => "candidate_decision",
            RefinementTrigger::CandidateDisposition { .. } => "candidate_disposition",
        }
    }
}

/// A successful counterexample-directed refinement with full provenance.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RefinementRecord {
    /// What triggered the refinement.
    pub trigger: RefinementTrigger,
    /// The failed conjecture.
    pub failed_candidate: RelationshipCandidate,
    /// The bounded concrete counterexample supplied as guidance.
    pub counterexample: CounterexampleWitness,
    /// Every attempted candidate in deterministic order, up to and including
    /// the accepted one.
    pub attempts: Vec<RefinementAttempt>,
    /// The accepted weaker relation and its certification.
    pub accepted: AcceptedRefinement,
}

/// Outcome of bounded exact countermodel synthesis for one refused candidate.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CountermodelStatus {
    /// A concrete countermodel was independently validated against every
    /// supplied fact, nonnegativity witness and the failed relation.
    Validated(ExactCountermodel),
    /// Synthesis failed closed with a typed refusal.
    Refused(RefinementRefusal),
}

/// Outcome of refining one refused candidate through the discovery adapter.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RefinementStatus {
    /// Refinement accepted with exact `VerificationEvidence`.
    Accepted(RefinementRecord),
    /// Refinement failed closed with a typed refusal.
    Refused(RefinementRefusal),
    /// Refinement was not attempted because no countermodel was validated.
    Skipped,
}

/// Structured production record for one refused candidate.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CountermodelRefinementRecord {
    /// Deterministic workload label.
    pub workload: String,
    /// Candidate index in the workload's supplied candidate list.
    pub candidate_index: usize,
    /// The refused candidate.
    pub candidate: RelationshipCandidate,
    /// Deterministic rendering of the candidate.
    pub candidate_rendered: String,
    /// Exact verifier refusal recorded by discovery.
    pub refusal: RelationshipRefusal,
    /// Countermodel synthesis outcome.
    pub countermodel: CountermodelStatus,
    /// Refinement outcome (only attempted after validated countermodel).
    pub refinement: RefinementStatus,
    /// Exact work counters from the controlled refinement call.
    pub diagnostics: RefinementDiagnostics,
    /// Guidance mode used for this record.
    pub guidance: CounterexampleGuidance,
}

/// Fixed deterministic workload of refused candidates for controlled
/// comparison.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CountermodelRefinementWorkload {
    /// Stable workload label.
    pub label: String,
    /// Exact machine semantics / invariant facts.
    pub semantics: MachineSemantics,
    /// Obstruction target relation.
    pub target: LinearForm,
    /// Supplied candidate list (refused candidates are refined).
    pub candidates: Vec<RelationshipCandidate>,
}

/// Aggregate work and outcome counters for one causal-control arm.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CausalControlMetrics {
    /// Number of refused candidates processed.
    pub workload_size: usize,
    /// Number of refused candidates observed in discovery.
    pub candidates_refused: usize,
    /// Number of exact countermodels independently validated.
    pub countermodels_validated: usize,
    /// Number of countermodel synthesis failures (fail closed).
    pub countermodel_synthesis_refusals: usize,
    /// Total refinement candidates evaluated by the exact verifier.
    pub candidates_attempted: usize,
    /// Total deduplicated guard candidates considered.
    pub guard_candidates_total: usize,
    /// Guard candidates excluded because they hold at the witness.
    pub guard_candidates_excluded_by_witness: usize,
    /// Accepted refinements across all refused candidates.
    pub accepted_refinements: usize,
    /// Accepted refinements on the word-congruence axis.
    pub accepted_word_congruence: usize,
    /// Accepted refinements on the carry-difference axis.
    pub accepted_carry_difference: usize,
    /// Accepted refinements on the conditional axis.
    pub accepted_conditional: usize,
    /// Refinements that failed closed after a validated countermodel.
    pub fail_closed_refusals: usize,
    /// Exact `MachineSemantics` verifier calls.
    pub exact_verifier_calls: usize,
    /// Direct exact linear certificate searches for guard consistency.
    pub exact_certificate_searches: usize,
}

/// Signed causal-attribution deltas (`guided - unguided`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CausalControlDelta {
    /// Difference in attempted refinement candidates.
    pub candidates_attempted: i64,
    /// Difference in deduplicated guard candidates considered.
    pub guard_candidates_total: i64,
    /// Difference in witness-excluded guard candidates.
    pub guard_candidates_excluded_by_witness: i64,
    /// Difference in accepted refinements.
    pub accepted_refinements: i64,
    /// Difference in fail-closed refinement refusals.
    pub fail_closed_refusals: i64,
    /// Difference in exact verifier calls.
    pub exact_verifier_calls: i64,
    /// Difference in exact certificate searches.
    pub exact_certificate_searches: i64,
}

/// Per-candidate axis selection under the two guidance arms.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CandidateAxisComparison {
    /// Workload label.
    pub workload: String,
    /// Candidate index.
    pub candidate_index: usize,
    /// Accepted axis under guided refinement, if any.
    pub guided_axis: Option<String>,
    /// Accepted axis under unguided refinement, if any.
    pub unguided_axis: Option<String>,
}

/// Deterministic causal-control comparison of guided vs unguided refinement
/// over one fixed workload of refused candidates.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CausalControlComparison {
    /// Number of workloads in the comparison.
    pub workload_count: usize,
    /// Indexed records under guided refinement.
    pub guided_records: Vec<CountermodelRefinementRecord>,
    /// Indexed records under unguided refinement.
    pub unguided_records: Vec<CountermodelRefinementRecord>,
    /// Aggregate metrics under guided refinement.
    pub guided: CausalControlMetrics,
    /// Aggregate metrics under unguided refinement.
    pub unguided: CausalControlMetrics,
    /// Signed deltas (`guided - unguided`).
    pub delta: CausalControlDelta,
    /// Per-candidate accepted-axis comparison.
    pub per_candidate_axes: Vec<CandidateAxisComparison>,
}

/// Why a counterexample-directed refinement failed closed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RefinementRefusal {
    /// The refinement budget violates a hard ceiling or is malformed.
    InvalidBudget {
        /// Stable diagnostic detail.
        detail: String,
    },
    /// The failed candidate is outside the binary-difference fragment this
    /// refinement engine weakens.
    UnsupportedConjecture {
        /// Candidate class.
        class: RelationshipClass,
        /// Stable diagnostic detail.
        detail: String,
    },
    /// A verification-budget stop or linear-fragment refusal from the exact
    /// verifier.
    Verification(ObstructionRefusal),
    /// The conjectured candidate is actually certified by the supplied
    /// semantics; it did not fail verification.
    ConjectureNotRefused {
        /// Deterministic rendering of the candidate.
        relation: String,
    },
    /// The supplied refusal disagrees with the exact verifier's current refusal
    /// of the failed candidate.
    ConjectureRefusalMismatch {
        /// The caller-supplied refusal.
        supplied: RelationshipRefusal,
        /// The exact verifier's current refusal.
        actual: RelationshipRefusal,
    },
    /// The concrete witness is outside its declared bounded domain or omits a
    /// required atom.
    CounterexampleOutOfDomain {
        /// Stable diagnostic detail.
        detail: String,
    },
    /// The concrete witness violates a supplied exact fact or nonnegativity
    /// witness of the semantics.
    CounterexampleViolatesSemantics {
        /// Stable diagnostic detail.
        detail: String,
    },
    /// The concrete witness does not refute the failed conjectured relation.
    CounterexampleDoesNotRefute {
        /// Stable diagnostic detail.
        detail: String,
    },
    /// The selected discovery decision was not a refusal.
    DecisionNotRefused {
        /// Candidate index.
        candidate_index: usize,
    },
    /// The selected discovery disposition index does not exist.
    UnknownCandidate {
        /// Candidate index.
        candidate_index: usize,
    },
    /// Bounded exact countermodel synthesis found no validated model satisfying
    /// the supplied semantics and refuting the conjecture.
    CountermodelNotFound {
        /// Stable diagnostic detail.
        detail: String,
    },
    /// The bounded candidate family was exhausted without an exact
    /// certification; carries the remaining refusal and the attempts made.
    NoWeakerRelationCertified {
        /// Every attempted candidate in deterministic order.
        attempts: Vec<RefinementAttempt>,
        /// The last exact verifier refusal (or the original refusal when no
        /// candidate could be generated).
        remaining: Box<RelationshipRefusal>,
        /// True when the candidate budget truncated the family.
        budget_exhausted: bool,
    },
}

impl fmt::Display for RefinementRefusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            RefinementRefusal::InvalidBudget { detail } => {
                write!(f, "invalid refinement budget: {detail}")
            }
            RefinementRefusal::UnsupportedConjecture { class, detail } => write!(
                f,
                "candidate class {class} is outside the binary-difference refinement fragment: {detail}"
            ),
            RefinementRefusal::Verification(err) => {
                write!(f, "exact verification could not decide: {err}")
            }
            RefinementRefusal::ConjectureNotRefused { relation } => write!(
                f,
                "conjecture `{relation}` is certified by the supplied semantics; it did not fail verification"
            ),
            RefinementRefusal::ConjectureRefusalMismatch { supplied, actual } => write!(
                f,
                "supplied refusal `{supplied}` disagrees with the exact verifier refusal `{actual}`"
            ),
            RefinementRefusal::CounterexampleOutOfDomain { detail } => {
                write!(f, "counterexample is outside its bounded domain: {detail}")
            }
            RefinementRefusal::CounterexampleViolatesSemantics { detail } => {
                write!(f, "counterexample violates the supplied semantics: {detail}")
            }
            RefinementRefusal::CounterexampleDoesNotRefute { detail } => {
                write!(f, "counterexample does not refute the conjecture: {detail}")
            }
            RefinementRefusal::DecisionNotRefused { candidate_index } => write!(
                f,
                "candidate decision {candidate_index} is not a refusal"
            ),
            RefinementRefusal::UnknownCandidate { candidate_index } => {
                write!(f, "no candidate disposition with index {candidate_index}")
            }
            RefinementRefusal::CountermodelNotFound { detail } => {
                write!(f, "exact countermodel synthesis failed closed: {detail}")
            }
            RefinementRefusal::NoWeakerRelationCertified {
                attempts,
                remaining,
                budget_exhausted,
            } => write!(
                f,
                "no weaker relation was certified after {} attempt(s) (budget_exhausted={budget_exhausted}); remaining refusal: {remaining}",
                attempts.len()
            ),
        }
    }
}

impl std::error::Error for RefinementRefusal {}

/// A binary difference shape `x - y = 0` extracted from the failed candidate.
struct DifferenceShape {
    x: String,
    y: String,
    relation: LinearForm,
}

/// Validate the explicit refinement budget against hard ceilings.
fn validate_budget(budget: &RefinementBudget) -> Result<(), RefinementRefusal> {
    if budget.max_candidates > MAX_CANDIDATES_HARD {
        return Err(RefinementRefusal::InvalidBudget {
            detail: format!(
                "max_candidates {} exceeds the hard ceiling {MAX_CANDIDATES_HARD}",
                budget.max_candidates
            ),
        });
    }
    if budget.max_witness_bits == 0 || budget.max_witness_bits > MAX_REFINEMENT_WITNESS_BITS {
        return Err(RefinementRefusal::InvalidBudget {
            detail: format!(
                "max_witness_bits {} is outside 1..={MAX_REFINEMENT_WITNESS_BITS}",
                budget.max_witness_bits
            ),
        });
    }
    if budget.word_bits.len() > MAX_WORD_WIDTH_ENTRIES {
        return Err(RefinementRefusal::InvalidBudget {
            detail: format!(
                "{} word widths exceed the hard ceiling {MAX_WORD_WIDTH_ENTRIES}",
                budget.word_bits.len()
            ),
        });
    }
    for width in &budget.word_bits {
        if *width == 0 || *width > MAX_REFINEMENT_WORD_BITS {
            return Err(RefinementRefusal::InvalidBudget {
                detail: format!("word width {width} is outside 1..={MAX_REFINEMENT_WORD_BITS}"),
            });
        }
    }
    if budget.max_aux_atoms > MAX_AUX_ATOMS_HARD {
        return Err(RefinementRefusal::InvalidBudget {
            detail: format!(
                "max_aux_atoms {} exceeds the hard ceiling {MAX_AUX_ATOMS_HARD}",
                budget.max_aux_atoms
            ),
        });
    }
    if budget.max_guards > MAX_GUARDS_HARD {
        return Err(RefinementRefusal::InvalidBudget {
            detail: format!(
                "max_guards {} exceeds the hard ceiling {MAX_GUARDS_HARD}",
                budget.max_guards
            ),
        });
    }
    Ok(())
}

/// Extract the binary difference `x - y = 0` of a failed candidate.
fn extract_difference_shape(
    failed: &RelationshipCandidate,
) -> Result<DifferenceShape, RefinementRefusal> {
    let relation =
        failed
            .linear_relation()
            .map_err(|refusal| RefinementRefusal::UnsupportedConjecture {
                class: failed.class(),
                detail: format!(
                    "the candidate could not be translated to a linear relation ({refusal})"
                ),
            })?;
    if !relation.constant().is_zero() {
        return Err(RefinementRefusal::UnsupportedConjecture {
            class: failed.class(),
            detail: "the candidate has a nonzero constant term and is not a binary equality"
                .to_string(),
        });
    }
    let terms: Vec<(String, Fraction)> = relation
        .atoms()
        .map(|atom| (atom.clone(), relation.coefficient(atom)))
        .collect();
    if terms.len() != 2 {
        return Err(RefinementRefusal::UnsupportedConjecture {
            class: failed.class(),
            detail: format!(
                "the linear relation mentions {} atom(s); expected exactly two for a binary difference",
                terms.len()
            ),
        });
    }
    let (first_atom, first_coeff) = &terms[0];
    let (second_atom, second_coeff) = &terms[1];
    if !first_coeff.add(second_coeff).is_zero() || first_coeff.is_zero() {
        return Err(RefinementRefusal::UnsupportedConjecture {
            class: failed.class(),
            detail: "the two coefficients are not nonzero exact opposites".to_string(),
        });
    }
    let (x, y) = if first_coeff.numerator().is_negative() {
        (second_atom.clone(), first_atom.clone())
    } else {
        (first_atom.clone(), second_atom.clone())
    };
    Ok(DifferenceShape { x, y, relation })
}

/// Evaluate an exact linear form at a concrete integer assignment.
///
/// Returns `None` when the assignment omits an atom the form mentions.
fn evaluate_form(form: &LinearForm, values: &BTreeMap<String, ExactInt>) -> Option<Fraction> {
    let mut total = form.constant().clone();
    for atom in form.atoms() {
        let value = values.get(atom)?;
        let term = form
            .coefficient(atom)
            .mul(&Fraction::from_exact_int(value.clone()));
        total = total.add(&term);
    }
    Some(total)
}

/// Validate the concrete witness against the declared bounds and the supplied
/// exact semantics, and check that it refutes the failed relation.
fn validate_counterexample(
    failed_relation: &LinearForm,
    semantics: &MachineSemantics,
    witness: &CounterexampleWitness,
    budget: &RefinementBudget,
) -> Result<(), RefinementRefusal> {
    if witness.max_abs_bits > budget.max_witness_bits {
        return Err(RefinementRefusal::CounterexampleOutOfDomain {
            detail: format!(
                "declared witness bound {} bits exceeds the refinement budget {} bits",
                witness.max_abs_bits, budget.max_witness_bits
            ),
        });
    }
    for (atom, value) in &witness.values {
        let bits = value.abs().bit_length();
        if bits > witness.max_abs_bits as u64 {
            return Err(RefinementRefusal::CounterexampleOutOfDomain {
                detail: format!(
                    "witness value for atom `{atom}` has {bits} bits, exceeding the declared bound {} bits",
                    witness.max_abs_bits
                ),
            });
        }
    }
    let mut required: BTreeSet<String> = BTreeSet::new();
    for fact in &semantics.facts {
        for atom in fact.atoms() {
            required.insert(atom.clone());
        }
    }
    for lower in &semantics.nonnegativity {
        required.insert(lower.atom.clone());
    }
    for atom in failed_relation.atoms() {
        required.insert(atom.clone());
    }
    for atom in required {
        if !witness.values.contains_key(&atom) {
            return Err(RefinementRefusal::CounterexampleOutOfDomain {
                detail: format!("witness does not assign required atom `{atom}`"),
            });
        }
    }
    for (index, fact) in semantics.facts.iter().enumerate() {
        let value = evaluate_form(fact, &witness.values).ok_or_else(|| {
            RefinementRefusal::CounterexampleOutOfDomain {
                detail: format!(
                    "witness does not assign every atom of supplied semantics fact {index}"
                ),
            }
        })?;
        if !value.is_zero() {
            return Err(RefinementRefusal::CounterexampleViolatesSemantics {
                detail: format!(
                    "witness leaves supplied semantics fact {index} at a nonzero residual"
                ),
            });
        }
    }
    for lower in &semantics.nonnegativity {
        let value = witness.values.get(&lower.atom).ok_or_else(|| {
            RefinementRefusal::CounterexampleOutOfDomain {
                detail: format!(
                    "witness does not assign nonnegativity atom `{}`",
                    lower.atom
                ),
            }
        })?;
        let value = Fraction::from_exact_int(value.clone());
        if fraction_cmp(&value, &lower.lower) == Ordering::Less {
            return Err(RefinementRefusal::CounterexampleViolatesSemantics {
                detail: format!(
                    "witness value for `{}` is below the supplied nonnegativity lower bound {}",
                    lower.atom,
                    render_fraction(&lower.lower)
                ),
            });
        }
    }
    let residual = evaluate_form(failed_relation, &witness.values).ok_or_else(|| {
        RefinementRefusal::CounterexampleOutOfDomain {
            detail: "witness does not assign every atom of the conjectured relation".to_string(),
        }
    })?;
    if residual.is_zero() {
        return Err(RefinementRefusal::CounterexampleDoesNotRefute {
            detail:
                "witness satisfies the conjectured relation exactly; it is not a counterexample"
                    .to_string(),
        });
    }
    Ok(())
}

/// Validate the bounded deterministic countermodel search budget.
fn validate_countermodel_search_budget(
    budget: &CountermodelSearchBudget,
) -> Result<(), RefinementRefusal> {
    if budget.max_trials == 0 {
        return Err(RefinementRefusal::InvalidBudget {
            detail: "countermodel max_trials must be positive".to_string(),
        });
    }
    if budget.max_free_abs > MAX_COUNTERMODEL_FREE_ABS_HARD {
        return Err(RefinementRefusal::InvalidBudget {
            detail: format!(
                "countermodel max_free_abs {} exceeds the hard ceiling {MAX_COUNTERMODEL_FREE_ABS_HARD}",
                budget.max_free_abs
            ),
        });
    }
    Ok(())
}

/// Exact rational row-reduced model space of the supplied linear facts.
struct RationalModelSpace {
    atoms: Vec<String>,
    pivot_cols: Vec<usize>,
    rows: Vec<Vec<Fraction>>,
    rhs: Vec<Fraction>,
    free_cols: Vec<usize>,
}

/// Build the exact rational RREF of `facts` over `atoms`.
///
/// Pivot selection prefers the smallest exact coefficient complexity (unit
/// coefficients first), breaking ties deterministically by atom column then
/// row, so the free-parameter basis keeps integer lattice directions where
/// possible.  Returns an error string when the facts are inconsistent.
fn build_rational_model_space(
    facts: &[LinearForm],
    atoms: &[String],
) -> Result<RationalModelSpace, String> {
    let n = atoms.len();
    let index: BTreeMap<&str, usize> = atoms
        .iter()
        .enumerate()
        .map(|(i, atom)| (atom.as_str(), i))
        .collect();
    let mut rows: Vec<Vec<Fraction>> = Vec::with_capacity(facts.len());
    let mut rhs: Vec<Fraction> = Vec::with_capacity(facts.len());
    for fact in facts {
        let mut row = vec![Fraction::zero(); n];
        for atom in fact.atoms() {
            if let Some(&column) = index.get(atom.as_str()) {
                row[column] = fact.coefficient(atom);
            }
        }
        rows.push(row);
        rhs.push(fact.constant().neg());
    }
    let m = rows.len();
    let mut used_col = vec![false; n];
    let mut pivot_cols: Vec<usize> = Vec::new();
    let mut pivot_row = 0usize;
    while pivot_row < m && pivot_row < n {
        let mut best: Option<(usize, usize, u64)> = None;
        for row in pivot_row..m {
            for col in 0..n {
                if used_col[col] {
                    continue;
                }
                let coeff = &rows[row][col];
                if coeff.is_zero() {
                    continue;
                }
                let bits =
                    coeff.numerator().abs().bit_length() + coeff.denominator().abs().bit_length();
                let better = match best {
                    None => true,
                    Some((best_row, best_col, best_bits)) => {
                        (bits, col, row) < (best_bits, best_col, best_row)
                    }
                };
                if better {
                    best = Some((row, col, bits));
                }
            }
        }
        let Some((row, col, _)) = best else {
            break;
        };
        if row != pivot_row {
            rows.swap(row, pivot_row);
            rhs.swap(row, pivot_row);
        }
        let pivot = rows[pivot_row][col].clone();
        for entry in rows[pivot_row].iter_mut() {
            *entry = entry.div(&pivot).expect("nonzero pivot");
        }
        rhs[pivot_row] = rhs[pivot_row].div(&pivot).expect("nonzero pivot");
        for other in 0..m {
            if other == pivot_row {
                continue;
            }
            let factor = rows[other][col].clone();
            if factor.is_zero() {
                continue;
            }
            for column in 0..n {
                let term = factor.mul(&rows[pivot_row][column]);
                rows[other][column] = rows[other][column].sub(&term);
            }
            let term = factor.mul(&rhs[pivot_row]);
            rhs[other] = rhs[other].sub(&term);
        }
        used_col[col] = true;
        pivot_cols.push(col);
        pivot_row += 1;
    }
    for row in pivot_row..m {
        if !rhs[row].is_zero() {
            return Err(
                "supplied semantics facts are inconsistent (a zero row has nonzero RHS)"
                    .to_string(),
            );
        }
    }
    rows.truncate(pivot_row);
    rhs.truncate(pivot_row);
    let free_cols: Vec<usize> = (0..n).filter(|col| !used_col[*col]).collect();
    Ok(RationalModelSpace {
        atoms: atoms.to_vec(),
        pivot_cols,
        rows,
        rhs,
        free_cols,
    })
}

/// Evaluate one exact integer assignment at the free parameters.
///
/// Returns the full atom assignment, the nonzero residual of the failed
/// relation and the maximum magnitude bit length, or `None` when a pivot is
/// non-integral, the witness bound is exceeded, or the relation is satisfied.
fn model_values_at_free(
    space: &RationalModelSpace,
    free_values: &[ExactInt],
    failed_relation: &LinearForm,
    max_witness_bits: u32,
) -> Option<(BTreeMap<String, ExactInt>, Fraction, u32)> {
    let n = space.atoms.len();
    let mut rational_values = vec![Fraction::zero(); n];
    for (position, &column) in space.free_cols.iter().enumerate() {
        rational_values[column] = Fraction::from_exact_int(free_values[position].clone());
    }
    for (row_index, &pivot_column) in space.pivot_cols.iter().enumerate() {
        let mut value = space.rhs[row_index].clone();
        for (position, &free_column) in space.free_cols.iter().enumerate() {
            let coeff = &space.rows[row_index][free_column];
            if !coeff.is_zero() {
                let term = coeff.mul(&Fraction::from_exact_int(free_values[position].clone()));
                value = value.sub(&term);
            }
        }
        rational_values[pivot_column] = value;
    }
    let mut values: BTreeMap<String, ExactInt> = BTreeMap::new();
    let mut max_bits = 0u32;
    for (column, atom) in space.atoms.iter().enumerate() {
        let integer = rational_values[column].to_integer()?;
        let bits = integer.abs().bit_length();
        if bits > max_witness_bits as u64 {
            return None;
        }
        if bits > max_bits as u64 {
            max_bits = bits as u32;
        }
        values.insert(atom.clone(), integer);
    }
    let residual = evaluate_form(failed_relation, &values)?;
    if residual.is_zero() {
        return None;
    }
    Some((values, residual, max_bits))
}

/// Deterministically enumerate free-parameter integer assignments up to the
/// trial cap, returning the first probe hit.
fn enumerate_free_parameters<T, F>(
    choices: &[i64],
    depth: usize,
    current: &mut Vec<ExactInt>,
    trials: &mut u64,
    max_trials: u64,
    probe: &mut F,
) -> Option<T>
where
    F: FnMut(&[ExactInt]) -> Option<T>,
{
    if *trials >= max_trials {
        return None;
    }
    if depth == 0 {
        *trials += 1;
        return probe(current);
    }
    for &choice in choices {
        current.push(ExactInt::from_i64(choice));
        let found =
            enumerate_free_parameters(choices, depth - 1, current, trials, max_trials, probe);
        current.pop();
        if found.is_some() {
            return found;
        }
        if *trials >= max_trials {
            return None;
        }
    }
    None
}

/// Synthesize and independently validate a bounded exact countermodel for a
/// refused candidate.
///
/// The model is constructed by exact rational row reduction of the supplied
/// semantics facts plus deterministic bounded enumeration of integer free
/// parameters.  Every candidate model is independently validated by
/// [`validate_counterexample`] against every supplied fact, every supplied
/// nonnegativity witness, the declared value bound and the negated failed
/// relation before it is returned.  The witness remains outside trust: it may
/// guide refinement but never certifies a relation.
pub fn synthesize_exact_countermodel(
    failed: &RelationshipCandidate,
    semantics: &MachineSemantics,
    budgets: &Budgets,
    refinement_budget: &RefinementBudget,
    search_budget: &CountermodelSearchBudget,
) -> Result<ExactCountermodel, RefinementRefusal> {
    validate_countermodel_search_budget(search_budget)?;
    validate_budget(refinement_budget)?;
    let relation =
        failed
            .linear_relation()
            .map_err(|refusal| RefinementRefusal::UnsupportedConjecture {
                class: failed.class(),
                detail: format!(
                    "the candidate could not be translated to a linear relation ({refusal})"
                ),
            })?;
    match semantics.verify_candidate(failed, budgets) {
        Err(err) => return Err(RefinementRefusal::Verification(err)),
        Ok(VerificationOutcome::Certified { .. }) => {
            return Err(RefinementRefusal::ConjectureNotRefused {
                relation: failed.render(),
            });
        }
        Ok(VerificationOutcome::Refused(_)) => {}
    }
    let mut atom_set: BTreeSet<String> = BTreeSet::new();
    for fact in &semantics.facts {
        for atom in fact.atoms() {
            atom_set.insert(atom.clone());
        }
    }
    for witness in &semantics.nonnegativity {
        atom_set.insert(witness.atom.clone());
    }
    for atom in relation.atoms() {
        atom_set.insert(atom.clone());
    }
    let atoms: Vec<String> = atom_set.into_iter().collect();
    let space = build_rational_model_space(&semantics.facts, &atoms)
        .map_err(|detail| RefinementRefusal::CountermodelNotFound { detail })?;
    let max_abs = search_budget
        .max_free_abs
        .min(MAX_COUNTERMODEL_FREE_ABS_HARD) as i64;
    let mut choices: Vec<i64> = vec![0];
    for k in 1..=max_abs {
        choices.push(k);
        choices.push(-k);
    }
    let mut current: Vec<ExactInt> = Vec::new();
    let mut trials: u64 = 0;
    let mut probe = |free_values: &[ExactInt]| -> Option<ExactCountermodel> {
        let (values, residual, max_bits) = model_values_at_free(
            &space,
            free_values,
            &relation,
            refinement_budget.max_witness_bits,
        )?;
        let declared_bits = max_bits.max(1);
        let witness = CounterexampleWitness::new(COUNTERMODEL_SOURCE, declared_bits, values);
        match validate_counterexample(&relation, semantics, &witness, refinement_budget) {
            Ok(()) => Some(ExactCountermodel {
                witness,
                facts_validated: semantics.facts.len(),
                nonnegativity_validated: semantics.nonnegativity.len(),
                required_atoms: atoms.len(),
                failed_relation_residual: residual,
            }),
            Err(_) => None,
        }
    };
    enumerate_free_parameters(
        &choices,
        space.free_cols.len(),
        &mut current,
        &mut trials,
        search_budget.max_trials,
        &mut probe,
    )
    .ok_or_else(|| RefinementRefusal::CountermodelNotFound {
        detail: format!(
            "bounded exact countermodel search ({} trial(s), max_free_abs={}, free_parameters={}) found no validated model refuting `{}`",
            trials,
            search_budget.max_free_abs,
            space.free_cols.len(),
            failed.render()
        ),
    })
}

/// Bounded candidate-family builder that records truncation deterministically.
struct FamilyBuilder {
    candidates: Vec<RefinementCandidate>,
    max_candidates: usize,
    truncated: bool,
}

impl FamilyBuilder {
    fn new(max_candidates: usize) -> FamilyBuilder {
        FamilyBuilder {
            candidates: Vec::new(),
            max_candidates,
            truncated: false,
        }
    }

    fn push(&mut self, candidate: RefinementCandidate) {
        if self.candidates.len() < self.max_candidates {
            self.candidates.push(candidate);
        } else {
            self.truncated = true;
        }
    }

    fn stop(&self) -> bool {
        self.truncated
    }
}

/// A generated bounded carry bound from the supplied semantics.
struct GeneratedCarryBound {
    atom: String,
    upper: Fraction,
    residue_atom: String,
}

/// Deterministically generate the bounded weaker candidate family.
fn build_candidate_family(
    shape: &DifferenceShape,
    semantics: &MachineSemantics,
    witness: &CounterexampleWitness,
    budget: &RefinementBudget,
    guidance: CounterexampleGuidance,
    diagnostics: &mut RefinementDiagnostics,
) -> (Vec<RefinementCandidate>, bool) {
    let mut builder = FamilyBuilder::new(budget.max_candidates);

    // Reuse the existing DSFB candidate generator: its `CarryBound` candidates
    // are exactly the registered bounded atoms with a supplied nonnegative
    // residue witness.
    let generated = generate_candidates_from_semantics(semantics);
    let mut bounded_carry_atoms: BTreeSet<String> = BTreeSet::new();
    let mut carry_bounds: Vec<GeneratedCarryBound> = Vec::new();
    for candidate in &generated {
        if let RelationshipCandidate::CarryBound {
            atom,
            upper,
            residue_atom,
        } = candidate
        {
            bounded_carry_atoms.insert(atom.clone());
            if !carry_bounds.iter().any(|existing| {
                existing.atom == *atom
                    && existing.upper == *upper
                    && existing.residue_atom == *residue_atom
            }) {
                carry_bounds.push(GeneratedCarryBound {
                    atom: atom.clone(),
                    upper: upper.clone(),
                    residue_atom: residue_atom.clone(),
                });
            }
        }
    }

    // Semantics atoms sorted deterministically; bounded carry atoms are
    // handled by the carry-difference axis, not as plain word quotients.
    let mut aux_atoms: Vec<String> = Vec::new();
    let mut seen_atoms: BTreeSet<String> = BTreeSet::new();
    for fact in &semantics.facts {
        for atom in fact.atoms() {
            if atom != &shape.x
                && atom != &shape.y
                && !bounded_carry_atoms.contains(atom)
                && seen_atoms.insert(atom.clone())
            {
                aux_atoms.push(atom.clone());
            }
        }
    }
    aux_atoms.sort();
    aux_atoms.truncate(budget.max_aux_atoms);

    // Axis 1 — word-width congruence `x = y (mod 2^w)`.
    for &width in &budget.word_bits {
        if builder.stop() {
            break;
        }
        for (pos, neg) in [
            (shape.x.clone(), shape.y.clone()),
            (shape.y.clone(), shape.x.clone()),
        ] {
            for quotient in &aux_atoms {
                builder.push(RefinementCandidate::WordCongruence {
                    x: pos.clone(),
                    y: neg.clone(),
                    word_bits: width,
                    quotient_atom: quotient.clone(),
                });
                if builder.stop() {
                    break;
                }
            }
            if builder.stop() {
                break;
            }
        }
    }

    // Axis 2 — carry-difference `x - y = 2^w * c` with a bounded carry atom.
    // The counterexample orders the two orientations (it guides order only).
    let witness_x = Fraction::from_exact_int(
        witness
            .values
            .get(&shape.x)
            .cloned()
            .unwrap_or_else(ExactInt::zero),
    );
    let witness_y = Fraction::from_exact_int(
        witness
            .values
            .get(&shape.y)
            .cloned()
            .unwrap_or_else(ExactInt::zero),
    );
    let witness_diff = witness_x.sub(&witness_y);
    let orientations = if guidance == CounterexampleGuidance::Unguided {
        [
            (shape.x.clone(), shape.y.clone()),
            (shape.y.clone(), shape.x.clone()),
        ]
    } else if witness_diff.numerator().is_negative() {
        [
            (shape.y.clone(), shape.x.clone()),
            (shape.x.clone(), shape.y.clone()),
        ]
    } else {
        [
            (shape.x.clone(), shape.y.clone()),
            (shape.y.clone(), shape.x.clone()),
        ]
    };
    for &width in &budget.word_bits {
        if builder.stop() {
            break;
        }
        for (pos, neg) in &orientations {
            for carry in &carry_bounds {
                builder.push(RefinementCandidate::CarryDifference {
                    x: pos.clone(),
                    y: neg.clone(),
                    word_bits: width,
                    carry_atom: carry.atom.clone(),
                    upper: carry.upper.clone(),
                    residue_atom: carry.residue_atom.clone(),
                });
                if builder.stop() {
                    break;
                }
            }
            if builder.stop() {
                break;
            }
        }
    }

    // Axis 3 — conditional/guarded `(atom = endpoint) => x = y`.  Endpoints
    // come from supplied bounded atoms: generated carry bounds and supplied
    // nonnegativity lower bounds.  A guard that holds at the counterexample
    // cannot separate a refuted conclusion, so the counterexample excludes it.
    let mut guard_specs: Vec<(String, Fraction, String)> = Vec::new();
    for carry in &carry_bounds {
        guard_specs.push((
            carry.atom.clone(),
            Fraction::zero(),
            format!(
                "generated carry bound lower for `{}` (residue `{}`)",
                carry.atom, carry.residue_atom
            ),
        ));
        guard_specs.push((
            carry.atom.clone(),
            carry.upper.clone(),
            format!(
                "generated carry bound upper for `{}` (residue `{}`)",
                carry.atom, carry.residue_atom
            ),
        ));
    }
    for lower in &semantics.nonnegativity {
        guard_specs.push((
            lower.atom.clone(),
            lower.lower.clone(),
            format!(
                "supplied nonnegativity lower for `{}`: {}",
                lower.atom, lower.source
            ),
        ));
    }
    guard_specs.sort_by(|left, right| {
        left.0
            .cmp(&right.0)
            .then_with(|| fraction_cmp(&left.1, &right.1))
            .then_with(|| left.2.cmp(&right.2))
    });
    let mut dedup_guards: Vec<(String, Fraction, String)> = Vec::new();
    for spec in guard_specs {
        if !dedup_guards.iter().any(|existing| {
            existing.0 == spec.0 && fraction_cmp(&existing.1, &spec.1) == Ordering::Equal
        }) {
            dedup_guards.push(spec);
        }
    }
    diagnostics.guard_candidates_total += dedup_guards.len();
    let mut eligible_guards: Vec<(String, Fraction, String)> = Vec::new();
    for spec in dedup_guards {
        let guard_form = guard_form(&spec.0, &spec.1);
        let holds_at_witness = matches!(
            evaluate_form(&guard_form, &witness.values),
            Some(residual) if residual.is_zero()
        );
        if holds_at_witness {
            if guidance == CounterexampleGuidance::Guided {
                diagnostics.guard_candidates_excluded_by_witness += 1;
                continue;
            }
        }
        eligible_guards.push(spec);
    }
    if eligible_guards.len() > budget.max_guards {
        eligible_guards.truncate(budget.max_guards);
        // Guard truncation is a bounded enumeration cap; report it as budget
        // exhaustion only if the total candidate budget did not already bind.
        builder.truncated = true;
    }
    for (atom, value, source) in eligible_guards {
        builder.push(RefinementCandidate::Guarded {
            x: shape.x.clone(),
            y: shape.y.clone(),
            guard_atom: atom,
            guard_value: value,
            guard_source: source,
        });
        if builder.stop() {
            break;
        }
    }

    (builder.candidates, builder.truncated)
}

fn guard_form(atom: &str, value: &Fraction) -> LinearForm {
    LinearForm::zero()
        .with_atom(atom, Fraction::one())
        .with_constant(value.neg())
}

/// Verify one refinement candidate with the existing exact verifier.
fn verify_refinement_candidate(
    candidate: &RefinementCandidate,
    semantics: &MachineSemantics,
    budgets: &Budgets,
    diagnostics: &mut RefinementDiagnostics,
) -> Result<RefinementAttemptOutcome, RefinementRefusal> {
    match candidate {
        RefinementCandidate::WordCongruence {
            x,
            y,
            word_bits,
            quotient_atom,
        } => {
            let modulus = power_of_two(*word_bits);
            let congruence = RelationshipCandidate::Congruence {
                x: x.clone(),
                y: y.clone(),
                modulus,
                quotient_atom: Some(quotient_atom.clone()),
            };
            match verify_exact(semantics, &congruence, budgets, diagnostics)? {
                VerificationOutcome::Certified {
                    relation,
                    verification,
                } => Ok(RefinementAttemptOutcome::Certified {
                    relation,
                    verification,
                    carry_bound: None,
                    guard: None,
                }),
                VerificationOutcome::Refused(refusal) => {
                    Ok(RefinementAttemptOutcome::Refused(refusal))
                }
            }
        }
        RefinementCandidate::CarryDifference {
            x,
            y,
            word_bits,
            carry_atom,
            upper,
            residue_atom,
        } => {
            let modulus = power_of_two(*word_bits);
            let difference = RelationshipCandidate::Congruence {
                x: x.clone(),
                y: y.clone(),
                modulus,
                quotient_atom: Some(carry_atom.clone()),
            };
            let (relation, verification) =
                match verify_exact(semantics, &difference, budgets, diagnostics)? {
                    VerificationOutcome::Certified {
                        relation,
                        verification,
                    } => (relation, verification),
                    VerificationOutcome::Refused(refusal) => {
                        return Ok(RefinementAttemptOutcome::Refused(refusal));
                    }
                };
            let bound_candidate = RelationshipCandidate::CarryBound {
                atom: carry_atom.clone(),
                upper: upper.clone(),
                residue_atom: residue_atom.clone(),
            };
            let bound_verification =
                match verify_exact(semantics, &bound_candidate, budgets, diagnostics)? {
                    VerificationOutcome::Certified { verification, .. } => verification,
                    VerificationOutcome::Refused(refusal) => {
                        return Ok(RefinementAttemptOutcome::Refused(refusal));
                    }
                };
            let carry_bound = match bound_verification {
                VerificationEvidence::CertifiedCarryBound(certificate) => *certificate,
                _ => {
                    return Ok(RefinementAttemptOutcome::Refused(
                        RelationshipRefusal::InvalidCandidate {
                            detail:
                                "carry-bound part did not produce a CertifiedCarryBound certificate"
                                    .to_string(),
                        },
                    ));
                }
            };
            Ok(RefinementAttemptOutcome::Certified {
                relation,
                verification,
                carry_bound: Some(carry_bound),
                guard: None,
            })
        }
        RefinementCandidate::Guarded {
            x,
            y,
            guard_atom,
            guard_value,
            guard_source,
        } => {
            let conclusion = RelationshipCandidate::Equality {
                left: x.clone(),
                right: y.clone(),
            };
            // A guard that is unnecessary or inconsistent must never turn into
            // a vacuous certificate.
            match verify_exact(semantics, &conclusion, budgets, diagnostics)? {
                VerificationOutcome::Certified { .. } => {
                    return Ok(RefinementAttemptOutcome::Refused(
                        RelationshipRefusal::InvalidCandidate {
                            detail: "guard is unnecessary: the conclusion already follows from the supplied semantics"
                                .to_string(),
                        },
                    ));
                }
                VerificationOutcome::Refused(_) => {}
            }
            if let Some(lower) = semantics.nonnegativity_for(guard_atom) {
                if fraction_cmp(guard_value, &lower.lower) == Ordering::Less {
                    return Ok(RefinementAttemptOutcome::Refused(
                        RelationshipRefusal::InvalidCandidate {
                            detail: format!(
                                "guard `{guard_atom} = {}` contradicts the supplied nonnegativity lower bound {}",
                                render_fraction(guard_value),
                                render_fraction(&lower.lower)
                            ),
                        },
                    ));
                }
            }
            let assumption = guard_form(guard_atom, guard_value);
            let mut guarded_facts = semantics.facts.clone();
            guarded_facts.push(assumption.clone());
            let inconsistency_target = LinearForm::zero().with_constant(Fraction::one());
            diagnostics.exact_certificate_searches += 1;
            let contradiction =
                match find_certificate_with_budgets(&guarded_facts, &inconsistency_target, budgets)
                {
                    Ok(certificate) => certificate,
                    Err(err) => {
                        return Err(RefinementRefusal::Verification(ObstructionRefusal::Budget(
                            err,
                        )));
                    }
                };
            if contradiction.in_span() {
                return Ok(RefinementAttemptOutcome::Refused(
                    RelationshipRefusal::InvalidCandidate {
                        detail: "guard makes the supplied semantics inconsistent (facts + guard derive 1 = 0)"
                            .to_string(),
                    },
                ));
            }
            let guarded_semantics = MachineSemantics {
                facts: guarded_facts,
                nonnegativity: semantics.nonnegativity.clone(),
            };
            let guarded_facts_count = guarded_semantics.facts.len();
            match verify_exact(&guarded_semantics, &conclusion, budgets, diagnostics)? {
                VerificationOutcome::Certified {
                    relation,
                    verification,
                } => Ok(RefinementAttemptOutcome::Certified {
                    relation,
                    verification,
                    carry_bound: None,
                    guard: Some(ConditionalGuard {
                        atom: guard_atom.clone(),
                        value: guard_value.clone(),
                        source: guard_source.clone(),
                        relation: assumption,
                        guarded_semantics_facts: guarded_facts_count,
                    }),
                }),
                VerificationOutcome::Refused(refusal) => {
                    Ok(RefinementAttemptOutcome::Refused(refusal))
                }
            }
        }
    }
}

fn verify_exact(
    semantics: &MachineSemantics,
    candidate: &RelationshipCandidate,
    budgets: &Budgets,
    diagnostics: &mut RefinementDiagnostics,
) -> Result<VerificationOutcome, RefinementRefusal> {
    diagnostics.exact_verifier_calls += 1;
    semantics
        .verify_candidate(candidate, budgets)
        .map_err(RefinementRefusal::Verification)
}

#[allow(clippy::too_many_arguments)]
fn refine_failed_candidate_internal(
    failed: &RelationshipCandidate,
    failed_refusal: &RelationshipRefusal,
    counterexample: &CounterexampleWitness,
    semantics: &MachineSemantics,
    budgets: &Budgets,
    refinement_budget: &RefinementBudget,
    trigger: RefinementTrigger,
    guidance: CounterexampleGuidance,
    diagnostics: &mut RefinementDiagnostics,
) -> Result<RefinementRecord, RefinementRefusal> {
    validate_budget(refinement_budget)?;
    let shape = extract_difference_shape(failed)?;
    match verify_exact(semantics, failed, budgets, diagnostics)? {
        VerificationOutcome::Certified { .. } => {
            return Err(RefinementRefusal::ConjectureNotRefused {
                relation: failed.render(),
            });
        }
        VerificationOutcome::Refused(actual) => {
            if actual != *failed_refusal {
                return Err(RefinementRefusal::ConjectureRefusalMismatch {
                    supplied: failed_refusal.clone(),
                    actual,
                });
            }
        }
    }
    validate_counterexample(
        &shape.relation,
        semantics,
        counterexample,
        refinement_budget,
    )?;
    let (candidates, budget_exhausted) = build_candidate_family(
        &shape,
        semantics,
        counterexample,
        refinement_budget,
        guidance,
        diagnostics,
    );
    let mut attempts: Vec<RefinementAttempt> = Vec::new();
    let mut last_refusal: Option<RelationshipRefusal> = None;
    for (candidate_index, candidate) in candidates.iter().enumerate() {
        diagnostics.candidates_attempted += 1;
        match verify_refinement_candidate(candidate, semantics, budgets, diagnostics)? {
            RefinementAttemptOutcome::Certified {
                relation,
                verification,
                carry_bound,
                guard,
            } => {
                let accepted = AcceptedRefinement {
                    axis: candidate.axis(),
                    candidate: candidate.clone(),
                    candidate_index,
                    relation: relation.clone(),
                    verification: verification.clone(),
                    carry_bound: carry_bound.clone(),
                    guard: guard.clone(),
                };
                attempts.push(RefinementAttempt {
                    candidate_index,
                    candidate: candidate.clone(),
                    outcome: RefinementAttemptOutcome::Certified {
                        relation,
                        verification,
                        carry_bound,
                        guard,
                    },
                });
                return Ok(RefinementRecord {
                    trigger,
                    failed_candidate: failed.clone(),
                    counterexample: counterexample.clone(),
                    attempts,
                    accepted,
                });
            }
            RefinementAttemptOutcome::Refused(refusal) => {
                last_refusal = Some(refusal.clone());
                attempts.push(RefinementAttempt {
                    candidate_index,
                    candidate: candidate.clone(),
                    outcome: RefinementAttemptOutcome::Refused(refusal),
                });
            }
        }
    }
    let remaining = last_refusal.unwrap_or_else(|| failed_refusal.clone());
    Err(RefinementRefusal::NoWeakerRelationCertified {
        attempts,
        remaining: Box::new(remaining),
        budget_exhausted,
    })
}

/// Counterexample-directed refinement of a failed relationship candidate.
///
/// Given a candidate that the exact [`MachineSemantics`] verifier refused (the
/// supplied `failed_refusal` must match the verifier's current refusal), a
/// bounded concrete [`CounterexampleWitness`] and an explicit
/// [`RefinementBudget`], this generates the bounded weaker family on the three
/// axes documented at the module level and returns the first candidate
/// certified by the same exact verifier.  If none is certified it fails closed
/// with [`RefinementRefusal::NoWeakerRelationCertified`] carrying every attempt
/// and the remaining verifier refusal.
pub fn refine_failed_candidate(
    failed: &RelationshipCandidate,
    failed_refusal: &RelationshipRefusal,
    counterexample: &CounterexampleWitness,
    semantics: &MachineSemantics,
    budgets: &Budgets,
    refinement_budget: &RefinementBudget,
) -> Result<RefinementRecord, RefinementRefusal> {
    refine_failed_candidate_controlled(
        failed,
        failed_refusal,
        counterexample,
        semantics,
        budgets,
        refinement_budget,
        CounterexampleGuidance::Guided,
    )
    .0
}

/// Counterexample-directed refinement with explicit guidance mode and exact
/// work counters.
#[allow(clippy::too_many_arguments)]
pub fn refine_failed_candidate_controlled(
    failed: &RelationshipCandidate,
    failed_refusal: &RelationshipRefusal,
    counterexample: &CounterexampleWitness,
    semantics: &MachineSemantics,
    budgets: &Budgets,
    refinement_budget: &RefinementBudget,
    guidance: CounterexampleGuidance,
) -> (
    Result<RefinementRecord, RefinementRefusal>,
    RefinementDiagnostics,
) {
    let mut diagnostics = RefinementDiagnostics::default();
    let result = refine_failed_candidate_internal(
        failed,
        failed_refusal,
        counterexample,
        semantics,
        budgets,
        refinement_budget,
        RefinementTrigger::Direct {
            refusal: failed_refusal.clone(),
        },
        guidance,
        &mut diagnostics,
    );
    (result, diagnostics)
}

impl MachineSemantics {
    /// Refine a failed candidate against this exact semantics.
    ///
    /// Convenience method delegating to [`refine_failed_candidate`].
    pub fn refine_failed_candidate(
        &self,
        failed: &RelationshipCandidate,
        failed_refusal: &RelationshipRefusal,
        counterexample: &CounterexampleWitness,
        budgets: &Budgets,
        refinement_budget: &RefinementBudget,
    ) -> Result<RefinementRecord, RefinementRefusal> {
        refine_failed_candidate(
            failed,
            failed_refusal,
            counterexample,
            self,
            budgets,
            refinement_budget,
        )
    }
}

impl CandidateDecisionRecord {
    /// Refine this record's candidate when its outcome is a typed refusal.
    pub fn refine_refused(
        &self,
        counterexample: &CounterexampleWitness,
        semantics: &MachineSemantics,
        budgets: &Budgets,
        refinement_budget: &RefinementBudget,
    ) -> Result<RefinementRecord, RefinementRefusal> {
        self.refine_refused_controlled(
            counterexample,
            semantics,
            budgets,
            refinement_budget,
            CounterexampleGuidance::Guided,
        )
        .0
    }

    /// Refine this record's candidate with explicit guidance and counters.
    pub fn refine_refused_controlled(
        &self,
        counterexample: &CounterexampleWitness,
        semantics: &MachineSemantics,
        budgets: &Budgets,
        refinement_budget: &RefinementBudget,
        guidance: CounterexampleGuidance,
    ) -> (
        Result<RefinementRecord, RefinementRefusal>,
        RefinementDiagnostics,
    ) {
        let mut diagnostics = RefinementDiagnostics::default();
        let result = match &self.outcome {
            CandidateOutcome::Refused(refusal) => refine_failed_candidate_internal(
                &self.candidate,
                refusal,
                counterexample,
                semantics,
                budgets,
                refinement_budget,
                RefinementTrigger::CandidateDecision {
                    candidate_index: self.candidate_index,
                    refusal: refusal.clone(),
                },
                guidance,
                &mut diagnostics,
            ),
            _ => Err(RefinementRefusal::DecisionNotRefused {
                candidate_index: self.candidate_index,
            }),
        };
        (result, diagnostics)
    }
}

/// Refine a refused candidate decision record (adapter used by discovery).
pub fn refine_refused_decision(
    decision: &CandidateDecisionRecord,
    counterexample: &CounterexampleWitness,
    semantics: &MachineSemantics,
    budgets: &Budgets,
    refinement_budget: &RefinementBudget,
) -> Result<RefinementRecord, RefinementRefusal> {
    decision.refine_refused(counterexample, semantics, budgets, refinement_budget)
}

/// Refine a refused decision record with explicit guidance mode and counters.
pub fn refine_refused_decision_controlled(
    decision: &CandidateDecisionRecord,
    counterexample: &CounterexampleWitness,
    semantics: &MachineSemantics,
    budgets: &Budgets,
    refinement_budget: &RefinementBudget,
    guidance: CounterexampleGuidance,
) -> (
    Result<RefinementRecord, RefinementRefusal>,
    RefinementDiagnostics,
) {
    decision.refine_refused_controlled(
        counterexample,
        semantics,
        budgets,
        refinement_budget,
        guidance,
    )
}

impl DiscoveredRelationships {
    /// Refine the refused terminal disposition of `candidate_index` using a
    /// bounded counterexample witness.
    ///
    /// This is the discovery/defect-flow adapter: a candidate refused during
    /// relationship discovery (including discovery from an `AlgebraicResidual`)
    /// can be weakened and re-verified without leaving the production layer.
    pub fn refine_refused_candidate(
        &self,
        candidate_index: usize,
        counterexample: &CounterexampleWitness,
        semantics: &MachineSemantics,
        budgets: &Budgets,
        refinement_budget: &RefinementBudget,
    ) -> Result<RefinementRecord, RefinementRefusal> {
        self.refine_refused_candidate_controlled(
            candidate_index,
            counterexample,
            semantics,
            budgets,
            refinement_budget,
            CounterexampleGuidance::Guided,
        )
        .0
    }

    /// Refine the refused terminal disposition of `candidate_index` with
    /// explicit guidance mode and exact work counters.
    pub fn refine_refused_candidate_controlled(
        &self,
        candidate_index: usize,
        counterexample: &CounterexampleWitness,
        semantics: &MachineSemantics,
        budgets: &Budgets,
        refinement_budget: &RefinementBudget,
        guidance: CounterexampleGuidance,
    ) -> (
        Result<RefinementRecord, RefinementRefusal>,
        RefinementDiagnostics,
    ) {
        let mut diagnostics = RefinementDiagnostics::default();
        let disposition = match self
            .candidate_dispositions
            .iter()
            .find(|disposition| disposition.candidate_index == candidate_index)
        {
            Some(disposition) => disposition,
            None => {
                return (
                    Err(RefinementRefusal::UnknownCandidate { candidate_index }),
                    diagnostics,
                );
            }
        };
        let result = match &disposition.status {
            CandidateStatus::Refused(refusal) => refine_failed_candidate_internal(
                &disposition.candidate,
                refusal,
                counterexample,
                semantics,
                budgets,
                refinement_budget,
                RefinementTrigger::CandidateDisposition {
                    candidate_index,
                    refusal: refusal.clone(),
                },
                guidance,
                &mut diagnostics,
            ),
            _ => Err(RefinementRefusal::DecisionNotRefused { candidate_index }),
        };
        (result, diagnostics)
    }
}

/// Production wiring: refine every refused candidate disposition of a
/// discovery run using a synthesized, independently validated exact
/// countermodel.
///
/// The countermodel is never a premise of a certificate: it is validated
/// against every supplied fact, nonnegativity witness and the failed relation,
/// then supplied only as guidance to the existing discovery/refinement
/// adapter.  Every accepted refinement carries the exact
/// [`VerificationEvidence`] produced by `MachineSemantics`.
#[allow(clippy::too_many_arguments)]
pub fn refine_refused_dispositions_with_countermodels(
    workload: &str,
    discovered: &DiscoveredRelationships,
    semantics: &MachineSemantics,
    budgets: &Budgets,
    refinement_budget: &RefinementBudget,
    search_budget: &CountermodelSearchBudget,
    guidance: CounterexampleGuidance,
) -> Vec<CountermodelRefinementRecord> {
    let mut records: Vec<CountermodelRefinementRecord> = Vec::new();
    for disposition in &discovered.candidate_dispositions {
        let refusal = match &disposition.status {
            CandidateStatus::Refused(refusal) => refusal.clone(),
            _ => continue,
        };
        let countermodel = match synthesize_exact_countermodel(
            &disposition.candidate,
            semantics,
            budgets,
            refinement_budget,
            search_budget,
        ) {
            Ok(model) => CountermodelStatus::Validated(model),
            Err(err) => CountermodelStatus::Refused(err),
        };
        let mut diagnostics = RefinementDiagnostics::default();
        let refinement = match &countermodel {
            CountermodelStatus::Validated(model) => {
                let (result, diag) = discovered.refine_refused_candidate_controlled(
                    disposition.candidate_index,
                    &model.witness,
                    semantics,
                    budgets,
                    refinement_budget,
                    guidance,
                );
                diagnostics = diag;
                match result {
                    Ok(record) => RefinementStatus::Accepted(record),
                    Err(err) => RefinementStatus::Refused(err),
                }
            }
            CountermodelStatus::Refused(_) => RefinementStatus::Skipped,
        };
        records.push(CountermodelRefinementRecord {
            workload: workload.to_string(),
            candidate_index: disposition.candidate_index,
            candidate: disposition.candidate.clone(),
            candidate_rendered: disposition.candidate.render(),
            refusal,
            countermodel,
            refinement,
            diagnostics,
            guidance,
        });
    }
    records
}

/// Run discovery and validated-countermodel refinement over one fixed workload.
pub fn run_countermodel_refinement_workload(
    workload: &CountermodelRefinementWorkload,
    budgets: &Budgets,
    refinement_budget: &RefinementBudget,
    search_budget: &CountermodelSearchBudget,
    guidance: CounterexampleGuidance,
) -> Result<Vec<CountermodelRefinementRecord>, RefinementRefusal> {
    let discovered = discover_relationships_with_budgets(
        &workload.semantics.facts,
        &workload.target,
        &workload.candidates,
        &workload.semantics,
        budgets,
    )
    .map_err(RefinementRefusal::Verification)?;
    match discovered {
        Some(discovered) => Ok(refine_refused_dispositions_with_countermodels(
            &workload.label,
            &discovered,
            &workload.semantics,
            budgets,
            refinement_budget,
            search_budget,
            guidance,
        )),
        None => Ok(Vec::new()),
    }
}

fn causal_metrics_from_records(records: &[CountermodelRefinementRecord]) -> CausalControlMetrics {
    let mut metrics = CausalControlMetrics::default();
    metrics.workload_size = records.len();
    for record in records {
        metrics.candidates_refused += 1;
        match &record.countermodel {
            CountermodelStatus::Validated(_) => metrics.countermodels_validated += 1,
            CountermodelStatus::Refused(_) => metrics.countermodel_synthesis_refusals += 1,
        }
        metrics.candidates_attempted += record.diagnostics.candidates_attempted;
        metrics.guard_candidates_total += record.diagnostics.guard_candidates_total;
        metrics.guard_candidates_excluded_by_witness +=
            record.diagnostics.guard_candidates_excluded_by_witness;
        metrics.exact_verifier_calls += record.diagnostics.exact_verifier_calls;
        metrics.exact_certificate_searches += record.diagnostics.exact_certificate_searches;
        match &record.refinement {
            RefinementStatus::Accepted(refinement) => {
                metrics.accepted_refinements += 1;
                match refinement.accepted.axis {
                    RefinementAxis::WordCongruence => metrics.accepted_word_congruence += 1,
                    RefinementAxis::CarryDifference => metrics.accepted_carry_difference += 1,
                    RefinementAxis::Conditional => metrics.accepted_conditional += 1,
                }
            }
            RefinementStatus::Refused(_) => metrics.fail_closed_refusals += 1,
            RefinementStatus::Skipped => {}
        }
    }
    metrics
}

fn signed_usize_diff(left: usize, right: usize) -> i64 {
    left as i64 - right as i64
}

/// Deterministic causal-control comparison of validated-countermodel-guided
/// refinement against the unguided baseline over a fixed workload.
///
/// Both arms run the same exact discovery, synthesis, validation and exact
/// verification; only witness-guided carry orientation ordering and guard
/// pruning differ.  The returned records and deltas are reproducible.
pub fn countermodel_refinement_causal_control(
    workloads: &[CountermodelRefinementWorkload],
    budgets: &Budgets,
    refinement_budget: &RefinementBudget,
    search_budget: &CountermodelSearchBudget,
) -> Result<CausalControlComparison, RefinementRefusal> {
    let mut guided_records: Vec<CountermodelRefinementRecord> = Vec::new();
    let mut unguided_records: Vec<CountermodelRefinementRecord> = Vec::new();
    for workload in workloads {
        guided_records.extend(run_countermodel_refinement_workload(
            workload,
            budgets,
            refinement_budget,
            search_budget,
            CounterexampleGuidance::Guided,
        )?);
        unguided_records.extend(run_countermodel_refinement_workload(
            workload,
            budgets,
            refinement_budget,
            search_budget,
            CounterexampleGuidance::Unguided,
        )?);
    }
    let guided = causal_metrics_from_records(&guided_records);
    let unguided = causal_metrics_from_records(&unguided_records);
    let delta = CausalControlDelta {
        candidates_attempted: signed_usize_diff(
            guided.candidates_attempted,
            unguided.candidates_attempted,
        ),
        guard_candidates_total: signed_usize_diff(
            guided.guard_candidates_total,
            unguided.guard_candidates_total,
        ),
        guard_candidates_excluded_by_witness: signed_usize_diff(
            guided.guard_candidates_excluded_by_witness,
            unguided.guard_candidates_excluded_by_witness,
        ),
        accepted_refinements: signed_usize_diff(
            guided.accepted_refinements,
            unguided.accepted_refinements,
        ),
        fail_closed_refusals: signed_usize_diff(
            guided.fail_closed_refusals,
            unguided.fail_closed_refusals,
        ),
        exact_verifier_calls: signed_usize_diff(
            guided.exact_verifier_calls,
            unguided.exact_verifier_calls,
        ),
        exact_certificate_searches: signed_usize_diff(
            guided.exact_certificate_searches,
            unguided.exact_certificate_searches,
        ),
    };
    let accepted_axis = |record: &CountermodelRefinementRecord| match &record.refinement {
        RefinementStatus::Accepted(refinement) => {
            Some(refinement.accepted.axis.as_str().to_string())
        }
        _ => None,
    };
    let per_candidate_axes: Vec<CandidateAxisComparison> = guided_records
        .iter()
        .zip(unguided_records.iter())
        .map(|(guided_record, unguided_record)| CandidateAxisComparison {
            workload: guided_record.workload.clone(),
            candidate_index: guided_record.candidate_index,
            guided_axis: accepted_axis(guided_record),
            unguided_axis: accepted_axis(unguided_record),
        })
        .collect();
    Ok(CausalControlComparison {
        workload_count: workloads.len(),
        guided_records,
        unguided_records,
        guided,
        unguided,
        delta,
        per_candidate_axes,
    })
}

fn power_of_two(bits: u32) -> Fraction {
    Fraction::from_exact_int(ExactInt::one().shl(bits as u64))
}

fn render_fraction(value: &Fraction) -> String {
    if value.denominator().is_one() {
        format!("{}", value.numerator())
    } else {
        format!("{}/{}", value.numerator(), value.denominator())
    }
}

fn fraction_cmp(left: &Fraction, right: &Fraction) -> Ordering {
    left.numerator()
        .mul(right.denominator())
        .cmp(&right.numerator().mul(left.denominator()))
}

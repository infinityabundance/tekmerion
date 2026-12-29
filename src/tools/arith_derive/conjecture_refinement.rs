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
    generate_candidates_from_semantics, CandidateDecisionRecord, CandidateOutcome, CandidateStatus,
    CarryBoundCertificate, DiscoveredRelationships, MachineSemantics, RelationshipCandidate,
    RelationshipClass, RelationshipRefusal, VerificationEvidence, VerificationOutcome,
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
    let orientations = if witness_diff.numerator().is_negative() {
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
    let mut eligible_guards: Vec<(String, Fraction, String)> = Vec::new();
    for spec in dedup_guards {
        let guard_form = guard_form(&spec.0, &spec.1);
        match evaluate_form(&guard_form, &witness.values) {
            Some(residual) if residual.is_zero() => continue,
            _ => eligible_guards.push(spec),
        }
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
            match verify_exact(semantics, &congruence, budgets)? {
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
            let (relation, verification) = match verify_exact(semantics, &difference, budgets)? {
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
            let bound_verification = match verify_exact(semantics, &bound_candidate, budgets)? {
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
            match verify_exact(semantics, &conclusion, budgets)? {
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
            match verify_exact(&guarded_semantics, &conclusion, budgets)? {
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
) -> Result<VerificationOutcome, RefinementRefusal> {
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
) -> Result<RefinementRecord, RefinementRefusal> {
    validate_budget(refinement_budget)?;
    let shape = extract_difference_shape(failed)?;
    match verify_exact(semantics, failed, budgets)? {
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
    let (candidates, budget_exhausted) =
        build_candidate_family(&shape, semantics, counterexample, refinement_budget);
    let mut attempts: Vec<RefinementAttempt> = Vec::new();
    let mut last_refusal: Option<RelationshipRefusal> = None;
    for (candidate_index, candidate) in candidates.iter().enumerate() {
        match verify_refinement_candidate(candidate, semantics, budgets)? {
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
    refine_failed_candidate_internal(
        failed,
        failed_refusal,
        counterexample,
        semantics,
        budgets,
        refinement_budget,
        RefinementTrigger::Direct {
            refusal: failed_refusal.clone(),
        },
    )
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
        match &self.outcome {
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
            ),
            _ => Err(RefinementRefusal::DecisionNotRefused {
                candidate_index: self.candidate_index,
            }),
        }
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
        let disposition = self
            .candidate_dispositions
            .iter()
            .find(|disposition| disposition.candidate_index == candidate_index)
            .ok_or(RefinementRefusal::UnknownCandidate { candidate_index })?;
        match &disposition.status {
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
            ),
            _ => Err(RefinementRefusal::DecisionNotRefused { candidate_index }),
        }
    }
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

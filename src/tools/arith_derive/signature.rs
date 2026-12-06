//! Signatures of coarse defect structures (XCII.193).
//!
//! The bank is a library of *defect structures and admissible transformations*,
//! not a database of past errors.  An entry records the coarse shape a defect
//! reaches, the semantic domain it lives in, and the refinement that made the
//! stored observations work.  A retrieval is a **candidate**: it names a
//! refinement to try, never an acceptance and never a proof.  The kernel remains
//! the judge, and nothing in this module can assert closure.
//!
//! # What a match is
//!
//! Retrieval compares two things only:
//!
//!  * the *coarse shape* of the residual, reduced to its degree/coefficient
//!    structure (see [`shape_key`]), so two observations that differ in their
//!    fine register names but agree after coarsening retrieve the same entry;
//!  * the semantic `domain`, so a carry-chain defect never retrieves a
//!    memory-partition refinement.
//!
//! The observation's own `detail` is deliberately ignored: a coarse signature is
//! a statement about the retained structure, not about the fine leftover.
//!
//! # Precision, not confidence
//!
//! [`SignatureBank::precision`] returns the exact rational `(worked, matched)`
//! accumulated per [`CoarseningStep`].  There is no floating point and no
//! smoothed estimate.  A level with no observations has no precision
//! (`None`), which is different from a precision of zero.

use std::collections::BTreeMap;

use super::coarsen::CoarseningStep;
use super::expr::{Base, BasePoly, LinearEquation, Monomial, Quantity};
use super::inverse::ExactResidual;
use super::sum::SemanticContextId;

/// The class of a coarse defect structure.
///
/// The variants name *why* a residual fails to close, not *what routine* produced
/// it.  A class is a hypothesis: the stored refinement may still fail on a new
/// observation, which is exactly why an outcome is recorded.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum FingerprintClass {
    /// A weighted term reaches the boundary without its carry potential.
    UnmatchedWeightedBoundary,
    /// The high word is unresolved and needs an overflow bound.
    UnresolvedHighWord,
    /// A whole array is treated as one atom while a local write remains.
    WholeArrayWithLocalWrite,
    /// Two boundary terms oppose; a telescope is the candidate.
    OpposingBoundaryTerms,
    /// The discrepancy is visible only at exit; the invariant-to-postcondition
    /// bridge is incomplete.
    ExitOnlyDiscrepancy,
    /// The coarse signal closes while the detail survives: cancellation or an
    /// insufficient abstraction.
    CoarseClosureWithDetail,
    /// The same nested discrepancy repeats; a compositional conservation law is
    /// missing.
    RepeatedNestedDiscrepancy,
    /// The mathematical mechanism is transferable across ISAs.
    CrossIsaEquivalentSignature,
}

impl FingerprintClass {
    /// Every class, in declaration order.  The seed helpers iterate this list.
    pub const ALL: [FingerprintClass; 8] = [
        FingerprintClass::UnmatchedWeightedBoundary,
        FingerprintClass::UnresolvedHighWord,
        FingerprintClass::WholeArrayWithLocalWrite,
        FingerprintClass::OpposingBoundaryTerms,
        FingerprintClass::ExitOnlyDiscrepancy,
        FingerprintClass::CoarseClosureWithDetail,
        FingerprintClass::RepeatedNestedDiscrepancy,
        FingerprintClass::CrossIsaEquivalentSignature,
    ];

    /// Every class, in declaration order.
    pub fn all() -> &'static [FingerprintClass] {
        &Self::ALL
    }
}

/// Exact historical outcomes for an entry or a level.
///
/// `matched` counts retrievals that were tried; `worked` counts the subset whose
/// stored refinement actually discharged the observation.  Both are exact
/// integers, so a precision is an exact ratio.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct OutcomeStats {
    /// Retrievals that were tried.
    pub matched: u64,
    /// Retrievals whose refinement worked.
    pub worked: u64,
}

/// A stored coarse defect structure.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Fingerprint {
    /// Why the structure fails to close.
    pub class: FingerprintClass,
    /// The coarsening step at which the shape was observed.
    pub level: CoarseningStep,
    /// The canonical coarse shape (`render_shape` of a representative residual).
    pub shape: String,
    /// The semantic domain, e.g. `carry-chain/2-word` or `memory-partition`.
    pub domain: String,
    /// How the state before and after are related, e.g. `pre@k -> post@k+1`.
    pub state_correspondence: String,
    /// The dependencies the structure touches.
    pub dependency_topology: Vec<String>,
    /// The refinements that worked historically.
    pub candidate_refinement: Vec<String>,
    /// The exact outcomes stored for this entry.
    pub historical_outcome: OutcomeStats,
}

impl Fingerprint {
    /// The canonical coarse shape of the representative residual for `class`.
    ///
    /// The shape is computed from an exact representative (never hand-typed), so
    /// two seed entries with different classes cannot accidentally acquire the
    /// same string.  The level is carried by [`Fingerprint::level`] and matched
    /// separately; the shape itself is level-independent.
    pub fn shape_for(class: FingerprintClass, level: CoarseningStep) -> String {
        let _ = level;
        render_shape(&ExactResidual::new(representative(class)))
    }
}

/// A coarse observation submitted to the bank.
///
/// `coarse` is the residual *after* coarsening; its fine atoms have already been
/// replaced by canonical coarse atoms, so two register sets that coarsen the same
/// way produce the same shape.  `detail` is carried but never consulted by
/// retrieval.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Observation {
    /// The resolution the observation was taken at.
    pub level: CoarseningStep,
    /// The coarse signal.
    pub coarse: ExactResidual,
    /// The fine leftover.
    pub detail: ExactResidual,
    /// The semantic domain.
    pub domain: String,
    /// The semantic context the observation was taken in.
    pub context: SemanticContextId,
}

impl Observation {
    /// The canonical coarse shape of this observation.
    pub fn shape(&self) -> String {
        render_shape(&self.coarse)
    }
}

/// A retrieved candidate.
///
/// This type deliberately has no `is_proof`, `accepted`, `closed` or `verdict`
/// field or method: a retrieval is a refinement to try, never a decision.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Retrieval {
    /// The class of the matched entry.
    pub class: FingerprintClass,
    /// The level at which it matched.
    pub level: CoarseningStep,
    /// The refinement that worked historically.
    pub candidate_refinement: Vec<String>,
    /// Whether the raw shape strings were identical (not merely structurally
    /// equivalent up to fine atom names).
    pub exact_shape_match: bool,
}

/// A library of coarse defect structures and their exact outcomes.
#[derive(Debug, Clone, Default)]
pub struct SignatureBank {
    entries: Vec<Fingerprint>,
    /// Exact per-level outcome counts.
    stats: BTreeMap<CoarseningStep, OutcomeStats>,
}

impl SignatureBank {
    /// An empty bank.
    pub fn new() -> SignatureBank {
        SignatureBank {
            entries: Vec::new(),
            stats: BTreeMap::new(),
        }
    }

    /// Insert an entry.  Its stored history is folded into the per-level exact
    /// counts, so a pre-populated seed's outcomes are visible to `precision`.
    pub fn insert(&mut self, fingerprint: Fingerprint) {
        let stats = self.stats.entry(fingerprint.level).or_default();
        stats.matched += fingerprint.historical_outcome.matched;
        stats.worked += fingerprint.historical_outcome.worked;
        self.entries.push(fingerprint);
    }

    /// Every entry, in insertion order.
    pub fn entries(&self) -> &[Fingerprint] {
        &self.entries
    }

    /// Retrieve candidates for `observation`.
    ///
    /// Candidates match on the structural shape key and the domain at the same
    /// level.  The result is sorted by `(class, level)` and deduplicated.  An
    /// empty result means *no known candidate*, never acceptance and never
    /// rejection: it says nothing about whether the observation closes.
    pub fn retrieve(&self, observation: &Observation) -> Vec<Retrieval> {
        let observation_shape = observation.shape();
        let observation_key = shape_key(&observation_shape);
        let mut retrievals: Vec<Retrieval> = self
            .entries
            .iter()
            .filter(|entry| {
                entry.domain == observation.domain
                    && entry.level == observation.level
                    && shape_key(&entry.shape) == observation_key
            })
            .map(|entry| Retrieval {
                class: entry.class,
                level: entry.level,
                candidate_refinement: entry.candidate_refinement.clone(),
                exact_shape_match: entry.shape == observation_shape,
            })
            .collect();
        retrievals.sort_by_key(|retrieval| (retrieval.class, retrieval.level));
        retrievals.dedup_by(|left, right| left.class == right.class && left.level == right.level);
        retrievals
    }

    /// Record one trial of `class` at `level`.
    ///
    /// A trial is recorded whether or not it worked.  A `worked == false` trial
    /// increments `matched` without incrementing `worked`, so a false retrieval
    /// is charged as a cost rather than silently dropped.
    pub fn record_outcome(&mut self, class: FingerprintClass, level: CoarseningStep, worked: bool) {
        let stats = self.stats.entry(level).or_default();
        stats.matched += 1;
        if worked {
            stats.worked += 1;
        }
        for entry in &mut self.entries {
            if entry.class == class && entry.level == level {
                entry.historical_outcome.matched += 1;
                if worked {
                    entry.historical_outcome.worked += 1;
                }
            }
        }
    }

    /// The exact precision at `level`, as `(worked, matched)`.
    ///
    /// Returns `None` when no observation has been taken at that level.  A level
    /// that was tried and never worked returns `Some((0, matched))`, which is a
    /// measured zero rather than an absence of data.
    pub fn precision(&self, level: CoarseningStep) -> Option<(u64, u64)> {
        self.stats
            .get(&level)
            .filter(|stats| stats.matched > 0)
            .map(|stats| (stats.worked, stats.matched))
    }

    /// The coarsest level whose measured precision is at least `threshold_num /
    /// threshold_den`.
    ///
    /// This is "coarsen as far as precision holds, and no further": levels are
    /// inspected from coarse to fine, and the first that meets the exact
    /// inequality is returned.  Levels with no observations are skipped.
    /// `threshold_den == 0` has no meaning and returns `None`.
    pub fn coarsest_level_at_least(
        &self,
        threshold_num: u64,
        threshold_den: u64,
    ) -> Option<CoarseningStep> {
        if threshold_den == 0 {
            return None;
        }
        for level in CoarseningStep::all().iter().rev() {
            if let Some((worked, matched)) = self.precision(*level) {
                // worked/matched >= threshold_num/threshold_den
                let left = u128::from(worked) * u128::from(threshold_den);
                let right = u128::from(threshold_num) * u128::from(matched);
                if left >= right {
                    return Some(*level);
                }
            }
        }
        None
    }
}

/// Render a residual as a canonical coarse shape: one `coefficient@monomial`
/// token per term, sorted.
///
/// The representation is exact (coefficients come from [`BasePoly::render`]) and
/// deterministic (terms are sorted), so equal residuals always produce equal
/// strings.  It is *not* name-insensitive by itself; [`shape_key`] removes the
/// names.
pub fn render_shape(residual: &ExactResidual) -> String {
    let mut parts: Vec<String> = residual
        .relation()
        .terms()
        .iter()
        .map(|(monomial, coefficient)| {
            format!("{}@{}", coefficient.render(Base::Symbol), monomial.render())
        })
        .collect();
    parts.sort();
    parts.join(" & ")
}

/// The name-independent structural key of a shape string.
///
/// Each `coefficient@monomial` token is reduced to `degree:coefficient`, where
/// `degree` is the number of factors in the monomial.  The keys are sorted, so
/// `W*C - B*W*C'` and `U*D - B*U*D'` share a key.  This is the relation the bank
/// matches on: fine atom names do not participate.
pub fn shape_key(shape: &str) -> String {
    let mut parts: Vec<String> = shape
        .split(" & ")
        .map(|term| match term.split_once('@') {
            Some((coefficient, monomial)) => {
                let degree = monomial.split('*').count();
                format!("{degree}:{coefficient}")
            }
            None => term.to_string(),
        })
        .collect();
    parts.sort();
    parts.join("|")
}

/// The exact representative residual for a class.
///
/// Each class has a distinct degree/coefficient multiset, so the eight seed
/// shapes are distinct.  Names are canonical coarse atoms; retrieval ignores them
/// through [`shape_key`] anyway.
fn representative(class: FingerprintClass) -> LinearEquation {
    let mut relation = LinearEquation::zero();
    let b = BasePoly::base_pow(1);
    let b_squared = BasePoly::base_pow(2);
    match class {
        FingerprintClass::UnmatchedWeightedBoundary => {
            product_term(&mut relation, "W", "C", BasePoly::constant(1));
            product_term(&mut relation, "W", "C'", b.neg());
        }
        FingerprintClass::UnresolvedHighWord => {
            term(&mut relation, "X", BasePoly::constant(1));
            term(&mut relation, "X'", b.neg());
        }
        FingerprintClass::WholeArrayWithLocalWrite => {
            term(&mut relation, "Z", BasePoly::constant(1));
            term(&mut relation, "z", BasePoly::constant(-1));
        }
        FingerprintClass::OpposingBoundaryTerms => {
            term(&mut relation, "L", BasePoly::constant(1));
            term(&mut relation, "R", BasePoly::constant(1));
        }
        FingerprintClass::ExitOnlyDiscrepancy => {
            term(&mut relation, "G", BasePoly::constant(1));
            term(&mut relation, "G'", b.neg());
            term(&mut relation, "E", BasePoly::constant(-1));
        }
        FingerprintClass::CoarseClosureWithDetail => {
            term(&mut relation, "D", BasePoly::constant(1));
        }
        FingerprintClass::RepeatedNestedDiscrepancy => {
            product_term(&mut relation, "W", "C", BasePoly::constant(1));
            product_term(&mut relation, "W", "C'", b.neg());
            product_term(&mut relation, "W", "C''", b_squared.neg());
        }
        FingerprintClass::CrossIsaEquivalentSignature => {
            product_term(&mut relation, "U", "D", BasePoly::constant(1));
            product_term(&mut relation, "V", "E", BasePoly::constant(1));
            product_term(&mut relation, "U", "D'", b.neg());
        }
    }
    relation
}

fn term(relation: &mut LinearEquation, name: &str, coefficient: BasePoly) {
    relation.add_term(Quantity::value(name), coefficient);
}

fn product_term(relation: &mut LinearEquation, left: &str, right: &str, coefficient: BasePoly) {
    relation.add_monomial(
        Monomial::product(&Quantity::value(left), &Quantity::value(right)),
        coefficient,
    );
}

//! The inverse telescoper (T11.38.1, T11.38.2, T11.38.3, T11.38.6).
//!
//! Invariant discovery and inverse telescoping are the same kernel/image
//! question, not two mechanisms.  The transition `T` induces the operator
//!
//! ```text
//! D_T F = F(s') - F(s)
//! ```
//!
//! on state expressions.  A conservation expression `F` is an invariant exactly
//! when `D_T F = 0`.  The inverse is a *set*:
//!
//! ```text
//! D_T^{-1} g = { F : D_T F = g }.
//! ```
//!
//! It is affine, not a function: if `F0` solves `D_T F0 = g`, then every
//! `F0 + h` with `h ∈ ker D_T` also solves it, because `D_T` is linear.  A
//! solver therefore returns *one* representative plus a certificate that its
//! representative has the requested image; it never claims uniqueness.
//!
//! # Correction by inversion (T11.38.2)
//!
//! Given a naive conservation form `F` with `D_T F = r ≠ 0`, the solver looks
//! for `G` in a supplied admissible basis with `D_T G = r`, sets `I = F - G`,
//! and certifies `D_T I = 0`.  The correction is not allowed to be vacuous:
//!
//! * `G = F` would give `I = 0`, so it is refused;
//! * a generator that merely encodes the residual (an *unconstrained* variable
//!   with no semantic anchor in the transition) is refused;
//! * a generator flagged as not contributing to the specification is refused.
//!
//! The correction must lie in a constrained, semantically meaningful basis.
//!
//! # Decomposition discovery (T11.38.3)
//!
//! The same exact linear algebra solves `Q = Σ_i λ_i E_i` over the decoded
//! local equations `E_i`.  The coefficients are exact polynomials in the limb
//! base `B` (the existing [`BasePoly`] / [`ExactInt`] domain); a division that
//! is not exact refuses the solve rather than rounding.
//!
//! # Outcomes are not impossibility proofs
//!
//! [`DiscoveryOutcome`] distinguishes four cases:
//!
//! * [`DiscoveryOutcome::Candidate`] — a correction and/or decomposition was
//!   found (a *proposal*; the kernel remains the judge);
//! * [`DiscoveryOutcome::Obstruction`] — the residual is not spanned by the
//!   supplied basis, named with the residual and the missing dependencies;
//! * [`DiscoveryOutcome::Unsupported`] — the basis or transition shape is outside
//!   what the solver admits (including every non-vacuity rejection);
//! * [`DiscoveryOutcome::BudgetExhausted`] — the search budget ran out before a
//!   conclusion.
//!
//! An obstruction is a statement about the *supplied basis*, never a claim that
//! no basis exists.  A failed heuristic is reported as `Obstruction` or
//! `BudgetExhausted`; it is never reported as mathematical impossibility.
//!
//! Nothing here runs the kernel.  It builds typed proposals and obligations.

use std::collections::BTreeSet;

use super::defect::{
    reduce_residual, transition_difference, CertifiedFact, CertifiedFactSet, FactOrigin,
    SemanticTransition, StateExpression, TwoStateExpression,
};
use super::exact_int::ExactInt;
use super::expr::{split_version, Base, BasePoly, LinearEquation, Monomial, Quantity, ValueTerm};
use super::solve::{solve_complete, SolveReport, SolveStatus};
use super::sum::KernelLemmaBinding;
use crate::tools::residual::{DependencyRole, Symbol};

pub use crate::tools::residual::SemanticDependency;

// ---------------------------------------------------------------------------
// The reduced residual and its rendering
// ---------------------------------------------------------------------------

/// The reduced residual `r = D_T F`, a linear form over the quantities the
/// transition does not determine.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExactResidual {
    relation: LinearEquation,
}

impl ExactResidual {
    pub fn new(relation: LinearEquation) -> ExactResidual {
        ExactResidual { relation }
    }

    pub fn relation(&self) -> &LinearEquation {
        &self.relation
    }

    pub fn is_zero(&self) -> bool {
        self.relation.is_zero()
    }

    /// The monomials the residual names (its support).  A residual outside the
    /// basis is reported together with these directions.
    pub fn directions(&self) -> Vec<Monomial> {
        self.relation
            .terms()
            .iter()
            .map(|(monomial, _)| monomial.clone())
            .collect()
    }

    /// Render the relation `lhs = rhs` in `base`.
    pub fn render(&self, base: Base) -> String {
        self.relation
            .render_monomials_with(base, &self.directions())
    }
}

// ---------------------------------------------------------------------------
// The justification of an admitted fact
// ---------------------------------------------------------------------------

/// Why an admitted fact may be used.  A fact with no justification is an
/// assumption, and [`ExactInverseTelescoper::discover`] refuses it with
/// [`InverseRefusal::UnjustifiedBasisFact`] rather than silently using it.
///
/// The two justifying shapes are the ones a sealed derivation can carry:
///
/// * [`Justification::Definitional`] — the fact is provably equal to the target
///   by unfolding a definition, and the expansion is recorded so a reader can
///   replay the equality; or
/// * [`Justification::KernelLemma`] — the fact is an instance of a lemma already
///   proved at `hyps=0` and recorded in `research/axis-a/kernel-lemmas.json`,
///   cited by its id and statement digest.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Justification {
    /// Not justified: an assumption the run must not use.
    Unjustified,
    /// Equal by unfolding a definition; the expansion is recorded verbatim.
    Definitional {
        /// The recorded expansion that reproduces the fact.
        expansion: String,
    },
    /// An instance of a registered kernel lemma (id + statement digest).
    KernelLemma {
        /// The committed binding from `research/axis-a/kernel-lemmas.json`.
        binding: KernelLemmaBinding,
    },
    /// A relation decoded from the transition.  This is *derived*, not an
    /// assumption: it is the instruction/loop semantics the run is about.
    Decoded,
}

impl Justification {
    /// A definitional justification with its recorded expansion.
    pub fn definitional(expansion: impl Into<String>) -> Justification {
        Justification::Definitional {
            expansion: expansion.into(),
        }
    }

    /// A kernel-lemma justification citing a registered binding.
    pub fn kernel_lemma(binding: KernelLemmaBinding) -> Justification {
        Justification::KernelLemma { binding }
    }

    /// Whether the fact may be used.  Only [`Justification::Unjustified`] is
    /// refused; every other variant names why the fact holds.
    pub fn is_justified(&self) -> bool {
        !matches!(self, Justification::Unjustified)
    }

    /// A short kind label for receipts.
    pub fn kind(&self) -> &'static str {
        match self {
            Justification::Unjustified => "unjustified",
            Justification::Definitional { .. } => "definitional",
            Justification::KernelLemma { .. } => "kernel-lemma",
            Justification::Decoded => "decoded",
        }
    }

    /// The recorded definitional expansion, when this is definitional.
    pub fn expansion(&self) -> Option<&str> {
        match self {
            Justification::Definitional { expansion } => Some(expansion.as_str()),
            _ => None,
        }
    }

    /// The cited kernel-lemma binding, when this cites one.
    pub fn kernel_binding(&self) -> Option<KernelLemmaBinding> {
        match self {
            Justification::KernelLemma { binding } => Some(*binding),
            _ => None,
        }
    }
}

/// `NSUM_APPEND_ONE` — the append form of `NSUM_CLAUSES_NUMSEG_LT`, proved at
/// `hyps=0`, mask `[1,2,3]`.  It is the partial-sum extension law the weighted
/// recurrence instantiates.
pub const NSUM_APPEND_ONE_LEMMA: KernelLemmaBinding = KernelLemmaBinding {
    id: "NSUM_APPEND_ONE",
    statement_digest: "a4233558681afb07ecef13a90e073853f688b4abf39a41fba675138d22c1da5c",
};

/// `BIGNUM_FROM_MEMORY_POINTWISE_FRAME` — the pointwise store frame (a store
/// touches only the addressed limb), proved at `hyps=0`, mask `[1,2,3]`.  It is
/// the fact that lets the pre-store complement survive the write in relation
/// (4).
pub const BIGNUM_FROM_MEMORY_POINTWISE_FRAME_LEMMA: KernelLemmaBinding = KernelLemmaBinding {
    id: "BIGNUM_FROM_MEMORY_POINTWISE_FRAME",
    statement_digest: "ea7b3244bfa8d0ab24327b01653a2ac4a38844a68fa29e1be9e6bd7edd8dd28e",
};

// ---------------------------------------------------------------------------
// The target relation and its decoded local equations
// ---------------------------------------------------------------------------

/// One decoded local equation `E_i` with a stable label and a justification.
///
/// A local equation is either *decoded* from the transition (the per-pass step,
/// the inner summary) or an *admitted basis fact* (a definitional expansion or a
/// registered kernel lemma).  [`LocalEquation::new`] marks the decoded case;
/// [`LocalEquation::basis_fact`] carries an explicit justification.  A fact built
/// with [`LocalEquation::unjustified`] is refused before use.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LocalEquation {
    pub label: String,
    pub equation: LinearEquation,
    /// Why the fact holds.  `discover` refuses an unjustified fact.
    pub justification: Justification,
}

impl LocalEquation {
    /// A relation decoded from the transition (derived, not an assumption).
    pub fn new(label: impl Into<String>, equation: LinearEquation) -> LocalEquation {
        LocalEquation {
            label: label.into(),
            equation,
            justification: Justification::Decoded,
        }
    }

    /// An admitted basis fact with an explicit justification.
    pub fn basis_fact(
        label: impl Into<String>,
        equation: LinearEquation,
        justification: Justification,
    ) -> LocalEquation {
        LocalEquation {
            label: label.into(),
            equation,
            justification,
        }
    }

    /// A definitional basis fact, recording the expansion that reproduces it.
    pub fn definitional(
        label: impl Into<String>,
        equation: LinearEquation,
        expansion: impl Into<String>,
    ) -> LocalEquation {
        LocalEquation::basis_fact(label, equation, Justification::definitional(expansion))
    }

    /// A basis fact citing a registered kernel lemma.
    pub fn kernel_lemma(
        label: impl Into<String>,
        equation: LinearEquation,
        binding: KernelLemmaBinding,
    ) -> LocalEquation {
        LocalEquation::basis_fact(label, equation, Justification::kernel_lemma(binding))
    }

    /// An *unjustified* fact: an assumption.  `discover` refuses it.
    pub fn unjustified(label: impl Into<String>, equation: LinearEquation) -> LocalEquation {
        LocalEquation::basis_fact(label, equation, Justification::Unjustified)
    }

    pub fn justification(&self) -> &Justification {
        &self.justification
    }
}

/// The target of a discovery run.
///
/// `target` is the conservation form the run is about: the naive `F` for
/// correction by inversion, or `Q` for decomposition discovery.  `local`
/// carries the decoded equations `E_i` when decomposition is requested.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArithmeticRelation {
    target: LinearEquation,
    local: Vec<LocalEquation>,
}

impl ArithmeticRelation {
    pub fn new(target: LinearEquation, local: Vec<LocalEquation>) -> ArithmeticRelation {
        ArithmeticRelation { target, local }
    }

    /// A target with no decoded local equations (correction by inversion only).
    pub fn target_only(target: LinearEquation) -> ArithmeticRelation {
        ArithmeticRelation::new(target, Vec::new())
    }

    pub fn target(&self) -> &LinearEquation {
        &self.target
    }

    pub fn local(&self) -> &[LocalEquation] {
        &self.local
    }
}

/// One term of a discovered decomposition `Q = Σ_i λ_i E_i`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IntermediateRelation {
    /// The decoded equation's label.
    pub label: String,
    /// The decoded equation `E_i`.
    pub equation: LinearEquation,
    /// The exact coefficient `λ_i`.
    pub coefficient: BasePoly,
    /// Why this equation may be used (decoded, definitional, or a kernel lemma).
    pub justification: Justification,
}

// ---------------------------------------------------------------------------
// The admissible basis
// ---------------------------------------------------------------------------

/// One admissible correction generator `G_j`.
///
/// A generator is a *residual-space* expression: `D_T G_j` is its reduced
/// representative modulo `T` (see [`ExactInverseTelescoper`]).  For the terminal
/// carry of a bignum addition this is the carry variable itself; the solver
/// supplies the positional weight.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BasisElement {
    /// A stable, semantic label (e.g. `"terminal carry"`).
    pub label: String,
    /// The generator `G_j`.
    pub generator: StateExpression,
    /// Whether the generator is anchored in the transition semantics.  An
    /// unconstrained variable that merely encodes the residual is `false`, and
    /// the solver refuses any correction that uses it.
    pub constrained: bool,
    /// Whether the generator contributes to the specification.  A correction
    /// flagged `false` is refused (T11.38.2 non-vacuity).
    pub contributes: bool,
    /// Why the generator may be used.  A used generator with
    /// [`Justification::Unjustified`] is refused.
    pub justification: Justification,
}

impl BasisElement {
    /// A constrained, contributing generator.
    pub fn semantic(label: impl Into<String>, generator: LinearEquation) -> BasisElement {
        BasisElement {
            label: label.into(),
            generator: StateExpression::new(generator),
            constrained: true,
            contributes: true,
            justification: Justification::Decoded,
        }
    }

    /// A constrained, contributing generator with an explicit justification.
    pub fn justified(
        label: impl Into<String>,
        generator: LinearEquation,
        justification: Justification,
    ) -> BasisElement {
        BasisElement {
            label: label.into(),
            generator: StateExpression::new(generator),
            constrained: true,
            contributes: true,
            justification,
        }
    }

    /// An unconstrained generator: a free variable that merely encodes the
    /// residual.  The solver refuses corrections that use it.
    pub fn unconstrained(label: impl Into<String>, generator: LinearEquation) -> BasisElement {
        BasisElement {
            label: label.into(),
            generator: StateExpression::new(generator),
            constrained: false,
            contributes: true,
            justification: Justification::Unjustified,
        }
    }

    /// A generator flagged as not contributing to the specification.
    pub fn non_contributing(label: impl Into<String>, generator: LinearEquation) -> BasisElement {
        BasisElement {
            label: label.into(),
            generator: StateExpression::new(generator),
            constrained: true,
            contributes: false,
            justification: Justification::Unjustified,
        }
    }
}

/// The supplied correction basis.  It is a set of generators, not a pre-built
/// correction: the coefficients are solved for.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct AdmissibleBasis {
    elements: Vec<BasisElement>,
}

impl AdmissibleBasis {
    pub fn new(elements: Vec<BasisElement>) -> AdmissibleBasis {
        AdmissibleBasis { elements }
    }

    pub fn empty() -> AdmissibleBasis {
        AdmissibleBasis {
            elements: Vec::new(),
        }
    }

    pub fn elements(&self) -> &[BasisElement] {
        &self.elements
    }

    pub fn is_empty(&self) -> bool {
        self.elements.is_empty()
    }

    pub fn len(&self) -> usize {
        self.elements.len()
    }
}

// ---------------------------------------------------------------------------
// The search budget
// ---------------------------------------------------------------------------

/// A bound on the exact elimination steps a discovery run may take.
///
/// `max_steps = 0` admits no elimination at all, so a nonzero residual is
/// reported as [`DiscoveryOutcome::BudgetExhausted`] before any conclusion.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SearchBudget {
    pub max_steps: usize,
}

impl SearchBudget {
    pub fn new(max_steps: usize) -> SearchBudget {
        SearchBudget { max_steps }
    }

    pub fn unlimited() -> SearchBudget {
        SearchBudget {
            max_steps: usize::MAX,
        }
    }
}

impl Default for SearchBudget {
    fn default() -> Self {
        SearchBudget::unlimited()
    }
}

// ---------------------------------------------------------------------------
// Obligations, refusals, certificates, outcomes
// ---------------------------------------------------------------------------

/// The kind of a typed proof obligation a candidate emits.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ObligationKind {
    /// `D_T I = 0`: the corrected form is conserved.
    Conservation,
    /// `Q = Σ_i λ_i E_i`: the decomposition replays.
    Decomposition,
    /// The correction is non-vacuous (`0 ≠ G ≠ F`).
    NonVacuity,
}

/// A typed proof obligation.  It names the linear statement to discharge; it
/// does not carry a tactic, and it is not a kernel verdict.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProofObligation {
    pub kind: ObligationKind,
    /// The statement to discharge (a reduced linear form that must vanish).
    pub statement: LinearEquation,
    /// A diagnostic note.
    pub detail: String,
}

impl ProofObligation {
    pub fn conservation(residual: &ExactResidual) -> ProofObligation {
        ProofObligation {
            kind: ObligationKind::Conservation,
            statement: residual.relation().clone(),
            detail: format!("D_T I = 0 (residual {})", residual.render(Base::Symbol)),
        }
    }

    pub fn decomposition(replay: &LinearEquation) -> ProofObligation {
        ProofObligation {
            kind: ObligationKind::Decomposition,
            statement: replay.clone(),
            detail: "Q = sum_i lambda_i E_i".to_string(),
        }
    }

    pub fn non_vacuity(potential: &LinearEquation) -> ProofObligation {
        ProofObligation {
            kind: ObligationKind::NonVacuity,
            statement: potential.clone(),
            detail: "the correction is neither 0 nor the target itself".to_string(),
        }
    }
}

/// Why a discovery run refused its input or found a vacuous correction.  Every
/// variant is a typed refusal; the trait maps all of them to
/// [`DiscoveryOutcome::Unsupported`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InverseRefusal {
    /// No correction generator was supplied and the residual is nonzero.
    EmptyBasis,
    /// `G = F` would give `I = 0`; the correction is vacuous.
    VacuousCorrection,
    /// A used generator is not constrained by the transition semantics.
    UnconstrainedVariable { label: String },
    /// A used generator is flagged as not contributing to the specification.
    NonContributingCorrection { label: String },
    /// A declared transition output does not have a unit coefficient, so the
    /// restricted triangular reduction does not apply.
    NonUnitTransitionOutput { quantity: Quantity },
    /// The transition could not be admitted as a certified fact set.
    InadmissibleFactSet { detail: String },
    /// A fact the run would use has no justification (it is an assumption).
    UnjustifiedBasisFact { label: String },
    /// A certificate failed to replay from its own data.
    CertificateMismatch { detail: String },
}

impl std::fmt::Display for InverseRefusal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            InverseRefusal::EmptyBasis => {
                write!(f, "the residual is nonzero but the correction basis is empty")
            }
            InverseRefusal::VacuousCorrection => {
                write!(f, "the correction equals the target, so I = F - G = 0")
            }
            InverseRefusal::UnconstrainedVariable { label } => write!(
                f,
                "the correction uses the unconstrained generator `{label}`, which merely encodes the residual"
            ),
            InverseRefusal::NonContributingCorrection { label } => write!(
                f,
                "the correction uses `{label}`, which is flagged as not contributing to the specification"
            ),
            InverseRefusal::NonUnitTransitionOutput { quantity } => write!(
                f,
                "the transition output {} does not have a unit coefficient",
                quantity.render()
            ),
            InverseRefusal::InadmissibleFactSet { detail } => {
                write!(f, "the transition is not an admissible fact set: {detail}")
            }
            InverseRefusal::UnjustifiedBasisFact { label } => write!(
                f,
                "the basis fact `{label}` is unjustified: it is an assumption, not a decoded transition, a definitional expansion, or a registered kernel lemma"
            ),
            InverseRefusal::CertificateMismatch { detail } => {
                write!(f, "the correction certificate does not replay: {detail}")
            }
        }
    }
}

/// The certificate of a correction-by-inversion run (T11.38.2): the naive
/// target `F`, the discovered potential `G`, the invariant `I = F - G`, and the
/// certificate that `D_T I = 0`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InverseCertificate {
    pub target: LinearEquation,
    pub potential: LinearEquation,
    pub invariant: LinearEquation,
    pub coefficients: Vec<BasePoly>,
    pub labels: Vec<String>,
    pub residual: ExactResidual,
}

impl InverseCertificate {
    /// Replay the certificate from its own data: `I = F - G`, `G` is exactly the
    /// solved combination of the recorded generators, and `D_T I = 0`.
    pub fn check(
        &self,
        transition: &SemanticTransition,
        basis: &AdmissibleBasis,
    ) -> Result<(), InverseRefusal> {
        if basis.len() != self.coefficients.len() {
            return Err(InverseRefusal::CertificateMismatch {
                detail: "the recorded coefficients do not match the basis length".to_string(),
            });
        }
        let mut combined = LinearEquation::zero();
        for (element, coefficient) in basis.elements().iter().zip(&self.coefficients) {
            combined = combined.add(&element.generator.relation().scale(coefficient));
        }
        if !combined.same_as(&self.potential) {
            return Err(InverseRefusal::CertificateMismatch {
                detail: "the recorded coefficients do not reproduce the potential".to_string(),
            });
        }
        let invariant = self
            .target
            .add(&self.potential.scale(&BasePoly::constant(-1)));
        if !invariant.same_as(&self.invariant) {
            return Err(InverseRefusal::CertificateMismatch {
                detail: "the recorded invariant is not F - G".to_string(),
            });
        }
        let residual = defect(transition, &StateExpression::new(self.invariant.clone()))?;
        if !residual.is_zero() {
            return Err(InverseRefusal::CertificateMismatch {
                detail: format!("D_T I is not zero: {}", residual.render(Base::Symbol)),
            });
        }
        Ok(())
    }
}

/// Which apply path produced a [`DiscoveryOutcome::Candidate`].
///
/// The branch is recorded, not inferred by the caller, so a receipt can state
/// whether the correction came from an explicit basis, from residual monomials,
/// or whether only a decomposition was found (T11.39.4).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DiscoveryBranch {
    /// Only a decomposition `Q = Σ λ_i E_i` was found; no correction was needed.
    Decomposition,
    /// A correction was found from the explicitly supplied admissible basis.
    BasisCorrection,
    /// A correction was found from the residual monomials (the frame telescope).
    ResidualMonomial,
}

/// The outcome of a discovery run.  See the module documentation for why an
/// `Obstruction` is not an impossibility proof.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DiscoveryOutcome {
    Candidate {
        potential: StateExpression,
        decomposition: Vec<IntermediateRelation>,
        obligations: Vec<ProofObligation>,
        /// Which path produced the candidate.
        branch: DiscoveryBranch,
    },
    Obstruction {
        residual: ExactResidual,
        missing: Vec<SemanticDependency>,
    },
    Unsupported,
    BudgetExhausted,
}

/// The proposed inverse telescoper (T11.38.6).  A candidate is a proposal; the
/// kernel remains the judge.
pub trait InverseTelescoper {
    fn discover(
        &self,
        transition: &SemanticTransition,
        target: &ArithmeticRelation,
        basis: &AdmissibleBasis,
        budget: &SearchBudget,
    ) -> DiscoveryOutcome;
}

// ---------------------------------------------------------------------------
// The operator D_T
// ---------------------------------------------------------------------------

/// The literal `D_T F = F(s') - F(s)` for a state expression, with both state
/// versions retained (reusing [`transition_difference`]).
pub fn literal_difference(
    transition: &SemanticTransition,
    state: &StateExpression,
) -> TwoStateExpression {
    transition_difference(state, transition)
}

/// Whether a linear form names a state version (`q@0`, `q@1`, ...).
fn mentions_state_version(relation: &LinearEquation) -> bool {
    relation.quantity_terms().any(|(quantity, _)| {
        matches!(
            quantity,
            Quantity::Value(ValueTerm::Name(name)) if split_version(name).is_some()
        )
    })
}

/// The exact certified-fact set induced by a transition: each declared output
/// is a unit-coefficient pivot of the transition relation.  Non-unit outputs are
/// outside the admitted triangular system and are refused.
fn transition_facts(transition: &SemanticTransition) -> Result<CertifiedFactSet, InverseRefusal> {
    let mut facts = Vec::new();
    for output in transition.outputs() {
        let coefficient = transition
            .relation()
            .coefficient(output)
            .cloned()
            .ok_or_else(|| InverseRefusal::InadmissibleFactSet {
                detail: format!(
                    "the output {} does not occur in the transition relation",
                    output.render()
                ),
            })?;
        if !is_unit(&coefficient) {
            return Err(InverseRefusal::NonUnitTransitionOutput {
                quantity: output.clone(),
            });
        }
        facts.push(CertifiedFact {
            origin: FactOrigin::Derived,
            relation: transition.relation().clone(),
            defines: Some(output.clone()),
        });
    }
    CertifiedFactSet::new(facts).map_err(|reason| InverseRefusal::InadmissibleFactSet {
        detail: reason.to_string(),
    })
}

/// `D_T F` reduced modulo the transition (T11.38.1).
///
/// A target stated over two state versions already is a `F(s') - F(s)` form and
/// is reduced directly; a one-state target is differenced with
/// [`transition_difference`] first.  The result is the exact residual in the
/// quotient by the transition.
pub fn defect(
    transition: &SemanticTransition,
    candidate: &StateExpression,
) -> Result<ExactResidual, InverseRefusal> {
    let facts = transition_facts(transition)?;
    defect_with_facts(&facts, transition, candidate)
}

fn defect_with_facts(
    facts: &CertifiedFactSet,
    transition: &SemanticTransition,
    candidate: &StateExpression,
) -> Result<ExactResidual, InverseRefusal> {
    let two_state = if mentions_state_version(candidate.relation()) {
        TwoStateExpression::from_relation(candidate.relation().clone())
    } else {
        transition_difference(candidate, transition)
    };
    Ok(ExactResidual::new(
        reduce_residual(&two_state, facts).relation().clone(),
    ))
}

/// The reduced representative of a residual-space generator `G_j`.
///
/// Basis generators are read in the post-state / residual space: `D_T G_j` is
/// `G_j` reduced modulo `T`, not `G_j` differenced again.  This is exactly what
/// makes a potential such as the terminal carry `B^k*c_k` a correction: its
/// reduced representative is itself, and the solver supplies the weight.
fn generator_defect(facts: &CertifiedFactSet, generator: &StateExpression) -> ExactResidual {
    ExactResidual::new(
        reduce_residual(
            &TwoStateExpression::from_relation(generator.relation().clone()),
            facts,
        )
        .relation()
        .clone(),
    )
}

fn is_unit(coefficient: &BasePoly) -> bool {
    matches!(coefficient.as_constant(), Some(value)
        if value == ExactInt::one() || value == ExactInt::from_i64(-1))
}

// ---------------------------------------------------------------------------
// The exact bounded solver
// ---------------------------------------------------------------------------

/// The result of the exact triangular elimination.
pub(super) enum SolveOutcome {
    Solved(Vec<BasePoly>),
    NoSolution,
    BudgetExhausted,
}

/// Solve `target = Σ_j λ_j column_j` exactly over `Z[B]` by triangular
/// elimination.  Every division must be exact; a non-exact division or an
/// unprovided quantity is `NoSolution`, and exhausting the budget before a
/// conclusion is `BudgetExhausted`.
pub(super) fn solve_exact_bounded(
    target: &LinearEquation,
    columns: &[LinearEquation],
    budget: &SearchBudget,
) -> SolveOutcome {
    solve_exact_bounded_with_steps(target, columns, budget).0
}

/// The same greedy triangular elimination as [`solve_exact_bounded`], also
/// reporting how many elimination steps it took.
///
/// The greedy selection is a fast path, not a completeness claim: it chooses the
/// monomial with the fewest providers and the first such provider, and it refuses
/// the run as soon as the required division is inexact.  A caller that needs
/// completeness must fall back to the fraction-free solver in [`super::solve`].
pub(super) fn solve_exact_bounded_with_steps(
    target: &LinearEquation,
    columns: &[LinearEquation],
    budget: &SearchBudget,
) -> (SolveOutcome, usize) {
    if target.is_zero() {
        return (
            SolveOutcome::Solved(vec![BasePoly::zero(); columns.len()]),
            0,
        );
    }
    if columns.is_empty() {
        return (SolveOutcome::NoSolution, 0);
    }
    let mut remaining = target.clone();
    let mut coefficients = vec![BasePoly::zero(); columns.len()];
    let mut used: BTreeSet<Monomial> = BTreeSet::new();
    let mut steps = 0usize;
    while !remaining.is_zero() {
        if steps >= budget.max_steps {
            return (SolveOutcome::BudgetExhausted, steps);
        }
        let mut best: Option<(usize, usize, Monomial)> = None;
        for (monomial, _) in remaining.terms() {
            if used.contains(monomial) {
                continue;
            }
            let providers: Vec<usize> = columns
                .iter()
                .enumerate()
                .filter(|(_, column)| {
                    column
                        .coefficient_of(monomial)
                        .map(|coefficient| !coefficient.is_zero())
                        .unwrap_or(false)
                })
                .map(|(index, _)| index)
                .collect();
            if providers.is_empty() {
                continue;
            }
            let count = providers.len();
            if best
                .as_ref()
                .map(|(fewest, _, _)| count < *fewest)
                .unwrap_or(true)
            {
                best = Some((count, providers[0], monomial.clone()));
            }
        }
        let Some((_, index, monomial)) = best else {
            return (SolveOutcome::NoSolution, steps);
        };
        let pivot = columns[index]
            .coefficient_of(&monomial)
            .cloned()
            .expect("the reported provider contains the monomial");
        let residual = remaining
            .coefficient_of(&monomial)
            .cloned()
            .unwrap_or_default();
        let Some(factor) = residual.div_exact_poly(&pivot) else {
            return (SolveOutcome::NoSolution, steps);
        };
        coefficients[index] = coefficients[index].add(&factor);
        remaining = remaining.add(&columns[index].scale(&factor.neg()));
        used.insert(monomial);
        steps += 1;
    }
    let mut combined = LinearEquation::zero();
    for (column, coefficient) in columns.iter().zip(&coefficients) {
        combined = combined.add(&column.scale(coefficient));
    }
    if combined.same_as(target) {
        (SolveOutcome::Solved(coefficients), steps)
    } else {
        (SolveOutcome::NoSolution, steps)
    }
}

// ---------------------------------------------------------------------------
// The exact inverse telescoper
// ---------------------------------------------------------------------------

/// The exact implementation of [`InverseTelescoper`]: triangular exact
/// elimination over `Z[B]` with the non-vacuity rules of T11.38.2.
#[derive(Debug, Clone, Copy, Default)]
pub struct ExactInverseTelescoper;

impl ExactInverseTelescoper {
    pub fn new() -> ExactInverseTelescoper {
        ExactInverseTelescoper
    }

    /// The detailed run.  Non-vacuity refusals are `Err` here; the trait maps
    /// them to [`DiscoveryOutcome::Unsupported`].  The solver diagnostics are
    /// discarded; use [`ExactInverseTelescoper::discover_with_report`] to keep
    /// them.
    pub fn discover_detailed(
        &self,
        transition: &SemanticTransition,
        target: &ArithmeticRelation,
        basis: &AdmissibleBasis,
        budget: &SearchBudget,
    ) -> Result<DiscoveryOutcome, InverseRefusal> {
        self.run(transition, target, basis, budget).0
    }

    /// The detailed run together with the diagnostics of the solve that produced
    /// it (T11.40.4).
    ///
    /// The report records which path ran (greedy, or greedy then fraction-free
    /// elimination) and whether the outcome is a solve, a certified
    /// inconsistency, an unsupported algebraic shape, an exhausted search, or a
    /// budget exhaustion.  [`DiscoveryOutcome`] is unchanged; the diagnostics
    /// travel alongside it.
    pub fn discover_with_report(
        &self,
        transition: &SemanticTransition,
        target: &ArithmeticRelation,
        basis: &AdmissibleBasis,
        budget: &SearchBudget,
    ) -> (DiscoveryOutcome, SolveReport) {
        let (outcome, report) = self.run(transition, target, basis, budget);
        match outcome {
            Ok(outcome) => (outcome, report),
            Err(_) => (DiscoveryOutcome::Unsupported, report),
        }
    }

    /// The shared body of [`ExactInverseTelescoper::discover_detailed`] and
    /// [`ExactInverseTelescoper::discover_with_report`].
    fn run(
        &self,
        transition: &SemanticTransition,
        target: &ArithmeticRelation,
        basis: &AdmissibleBasis,
        budget: &SearchBudget,
    ) -> (Result<DiscoveryOutcome, InverseRefusal>, SolveReport) {
        // A basis fact without a justification is an assumption.  Refuse it
        // before any solve touches it (T11.38.5).
        for local in target.local() {
            if !local.justification.is_justified() {
                return (
                    Err(InverseRefusal::UnjustifiedBasisFact {
                        label: local.label.clone(),
                    }),
                    SolveReport::not_attempted(),
                );
            }
        }
        let facts = match transition_facts(transition) {
            Ok(facts) => facts,
            Err(refusal) => return (Err(refusal), SolveReport::not_attempted()),
        };
        let target_expression = StateExpression::new(target.target().clone());
        let residual = match defect_with_facts(&facts, transition, &target_expression) {
            Ok(residual) => residual,
            Err(refusal) => return (Err(refusal), SolveReport::not_attempted()),
        };

        // --- correction by inversion (T11.38.2) --------------------------------
        let mut correction_report: Option<SolveReport> = None;
        let mut potential = LinearEquation::zero();
        if !residual.is_zero() {
            if basis.is_empty() {
                return (
                    Err(InverseRefusal::EmptyBasis),
                    SolveReport::not_attempted(),
                );
            }
            let columns: Vec<LinearEquation> = basis
                .elements()
                .iter()
                .map(|element| {
                    generator_defect(&facts, &element.generator)
                        .relation()
                        .clone()
                })
                .collect();
            let solve = solve_complete(residual.relation(), &columns, budget);
            let solve_report = solve.clone();
            correction_report = Some(solve_report.clone());
            match solve.status {
                SolveStatus::Solved => {
                    potential = combine(basis, &solve.coefficients);
                    if let Err(refusal) =
                        check_non_vacuous(target.target(), &potential, basis, &solve.coefficients)
                    {
                        return (Err(refusal), solve_report);
                    }
                }
                SolveStatus::BudgetExhausted => {
                    return (Ok(DiscoveryOutcome::BudgetExhausted), solve_report);
                }
                // The residual is not in the span of the supplied basis.  This
                // is an obstruction about the basis, not a proof that no basis
                // exists; the report carries the finer status.
                SolveStatus::ProvenInconsistent
                | SolveStatus::UnsupportedAlgebraicShape
                | SolveStatus::SearchExhausted => {
                    let missing = missing_dependencies(residual.relation());
                    return (
                        Ok(DiscoveryOutcome::Obstruction { residual, missing }),
                        solve_report,
                    );
                }
            }
        }

        // --- decomposition discovery (T11.38.3) --------------------------------
        let mut decomposition = Vec::new();
        let mut decomposition_replay = LinearEquation::zero();
        let mut decomposition_report: Option<SolveReport> = None;
        if !target.local().is_empty() {
            let columns: Vec<LinearEquation> = target
                .local()
                .iter()
                .map(|local| local.equation.clone())
                .collect();
            let solve = solve_complete(target.target(), &columns, budget);
            let solve_report = solve.clone();
            decomposition_report = Some(solve_report.clone());
            match solve.status {
                SolveStatus::Solved => {
                    for (local, coefficient) in target.local().iter().zip(&solve.coefficients) {
                        decomposition_replay =
                            decomposition_replay.add(&local.equation.scale(coefficient));
                        if !coefficient.is_zero() {
                            decomposition.push(IntermediateRelation {
                                label: local.label.clone(),
                                equation: local.equation.clone(),
                                coefficient: coefficient.clone(),
                                justification: local.justification.clone(),
                            });
                        }
                    }
                }
                SolveStatus::BudgetExhausted => {
                    return (Ok(DiscoveryOutcome::BudgetExhausted), solve_report);
                }
                SolveStatus::ProvenInconsistent
                | SolveStatus::UnsupportedAlgebraicShape
                | SolveStatus::SearchExhausted => {
                    return (
                        Ok(DiscoveryOutcome::Obstruction {
                            residual: ExactResidual::new(target.target().clone()),
                            missing: missing_for_target(target.target(), target.local()),
                        }),
                        solve_report,
                    );
                }
            }
        }

        // The report prefers the correction solve (the primary path); a
        // decomposition-only run records the decomposition solve.
        let report = correction_report
            .or(decomposition_report)
            .unwrap_or_else(SolveReport::not_attempted);

        // --- obligations and the candidate -------------------------------------
        let invariant = target
            .target()
            .add(&potential.scale(&BasePoly::constant(-1)));
        let invariant_residual =
            match defect_with_facts(&facts, transition, &StateExpression::new(invariant.clone())) {
                Ok(residual) => residual,
                Err(refusal) => return (Err(refusal), report),
            };
        if !invariant_residual.is_zero() {
            return (
                Err(InverseRefusal::CertificateMismatch {
                    detail: format!(
                        "the corrected form is not conserved: {}",
                        invariant_residual.render(Base::Symbol)
                    ),
                }),
                report,
            );
        }
        let mut obligations = vec![ProofObligation::conservation(&invariant_residual)];
        if !decomposition.is_empty() {
            obligations.push(ProofObligation::decomposition(&decomposition_replay));
        }
        if !potential.is_zero() {
            obligations.push(ProofObligation::non_vacuity(&potential));
        }
        let branch = if potential.is_zero() {
            DiscoveryBranch::Decomposition
        } else {
            DiscoveryBranch::BasisCorrection
        };
        (
            Ok(DiscoveryOutcome::Candidate {
                potential: StateExpression::new(potential),
                decomposition,
                obligations,
                branch,
            }),
            report,
        )
    }

    /// Build the correction certificate for a run that does not request a
    /// decomposition.  This is the T11.38.2 artefact: `I = F - G` and
    /// `D_T I = 0`.
    pub fn certify(
        &self,
        transition: &SemanticTransition,
        target: &ArithmeticRelation,
        basis: &AdmissibleBasis,
        budget: &SearchBudget,
    ) -> Result<InverseCertificate, InverseRefusal> {
        let no_decomposition = ArithmeticRelation::target_only(target.target().clone());
        let outcome = self.discover_detailed(transition, &no_decomposition, basis, budget)?;
        match outcome {
            DiscoveryOutcome::Candidate { potential, .. } => {
                let potential = potential.relation().clone();
                let invariant = target
                    .target()
                    .add(&potential.scale(&BasePoly::constant(-1)));
                let residual = defect(transition, &StateExpression::new(invariant.clone()))?;
                let (coefficients, labels) =
                    self.solved_coefficients(transition, target, basis, budget)?;
                let certificate = InverseCertificate {
                    target: target.target().clone(),
                    potential,
                    invariant,
                    coefficients,
                    labels,
                    residual,
                };
                certificate.check(transition, basis)?;
                Ok(certificate)
            }
            DiscoveryOutcome::Obstruction { residual, .. } => {
                Err(InverseRefusal::CertificateMismatch {
                    detail: format!(
                        "no correction within the basis: {}",
                        residual.render(Base::Symbol)
                    ),
                })
            }
            DiscoveryOutcome::BudgetExhausted => Err(InverseRefusal::CertificateMismatch {
                detail: "the search budget was exhausted".to_string(),
            }),
            DiscoveryOutcome::Unsupported => Err(InverseRefusal::CertificateMismatch {
                detail: "the run was unsupported".to_string(),
            }),
        }
    }

    fn solved_coefficients(
        &self,
        transition: &SemanticTransition,
        target: &ArithmeticRelation,
        basis: &AdmissibleBasis,
        budget: &SearchBudget,
    ) -> Result<(Vec<BasePoly>, Vec<String>), InverseRefusal> {
        let facts = transition_facts(transition)?;
        let target_expression = StateExpression::new(target.target().clone());
        let residual = defect_with_facts(&facts, transition, &target_expression)?;
        if residual.is_zero() {
            return Ok((
                vec![BasePoly::zero(); basis.len()],
                basis
                    .elements()
                    .iter()
                    .map(|element| element.label.clone())
                    .collect(),
            ));
        }
        let columns: Vec<LinearEquation> = basis
            .elements()
            .iter()
            .map(|element| {
                generator_defect(&facts, &element.generator)
                    .relation()
                    .clone()
            })
            .collect();
        let solve = solve_complete(residual.relation(), &columns, budget);
        match solve.status {
            SolveStatus::Solved => Ok((
                solve.coefficients,
                basis
                    .elements()
                    .iter()
                    .map(|element| element.label.clone())
                    .collect(),
            )),
            SolveStatus::BudgetExhausted => Err(InverseRefusal::CertificateMismatch {
                detail: "the search budget was exhausted".to_string(),
            }),
            SolveStatus::ProvenInconsistent
            | SolveStatus::UnsupportedAlgebraicShape
            | SolveStatus::SearchExhausted => Err(InverseRefusal::CertificateMismatch {
                detail: "no exact correction exists within the basis".to_string(),
            }),
        }
    }
}

impl InverseTelescoper for ExactInverseTelescoper {
    fn discover(
        &self,
        transition: &SemanticTransition,
        target: &ArithmeticRelation,
        basis: &AdmissibleBasis,
        budget: &SearchBudget,
    ) -> DiscoveryOutcome {
        match self.discover_detailed(transition, target, basis, budget) {
            Ok(outcome) => outcome,
            Err(_) => DiscoveryOutcome::Unsupported,
        }
    }
}

/// `G = Σ_j λ_j G_j`.
fn combine(basis: &AdmissibleBasis, coefficients: &[BasePoly]) -> LinearEquation {
    let mut potential = LinearEquation::zero();
    for (element, coefficient) in basis.elements().iter().zip(coefficients) {
        potential = potential.add(&element.generator.relation().scale(coefficient));
    }
    potential
}

/// Enforce T11.38.2's non-vacuity rules on a solved correction.
fn check_non_vacuous(
    target: &LinearEquation,
    potential: &LinearEquation,
    basis: &AdmissibleBasis,
    coefficients: &[BasePoly],
) -> Result<(), InverseRefusal> {
    if !target.is_zero() && potential.same_as(target) {
        return Err(InverseRefusal::VacuousCorrection);
    }
    for (element, coefficient) in basis.elements().iter().zip(coefficients) {
        if coefficient.is_zero() {
            continue;
        }
        if !element.constrained {
            return Err(InverseRefusal::UnconstrainedVariable {
                label: element.label.clone(),
            });
        }
        if !element.contributes {
            return Err(InverseRefusal::NonContributingCorrection {
                label: element.label.clone(),
            });
        }
        if !element.justification.is_justified() {
            return Err(InverseRefusal::UnjustifiedBasisFact {
                label: element.label.clone(),
            });
        }
    }
    Ok(())
}

/// The residual's directions as semantic dependencies the basis did not cover.
fn missing_dependencies(residual: &LinearEquation) -> Vec<SemanticDependency> {
    residual
        .terms()
        .iter()
        .map(|(monomial, _)| SemanticDependency {
            symbol: Symbol::unknown(&monomial.render()),
            role: DependencyRole::Unaccounted,
        })
        .collect()
}

/// The residual's directions as semantic dependencies (the missing-basis report).
pub(super) fn residual_dependencies(residual: &LinearEquation) -> Vec<SemanticDependency> {
    missing_dependencies(residual)
}

/// The target quantities not spanned by the decoded local equations.
fn missing_for_target(target: &LinearEquation, local: &[LocalEquation]) -> Vec<SemanticDependency> {
    let spanned: BTreeSet<Monomial> = local
        .iter()
        .flat_map(|local| local.equation.terms().iter().map(|(m, _)| m.clone()))
        .collect();
    target
        .terms()
        .iter()
        .filter(|(monomial, _)| !spanned.contains(monomial))
        .map(|(monomial, _)| SemanticDependency {
            symbol: Symbol::unknown(&monomial.render()),
            role: DependencyRole::Unaccounted,
        })
        .collect()
}

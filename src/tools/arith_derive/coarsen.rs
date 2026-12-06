//! Coarsening: organising a flat arithmetic residual into higher-level
//! mathematical objects (TODO T11.41.0–T11.41.6).
//!
//! Flattening created the `madd` obstruction; coarsening removes it.  Two
//! coarsenings already dissolved it — treating the whole destination array `Z`
//! as one atom (the remainder `R` cancels), and treating `B^(64*x9)` as one
//! ghost `W`.  This module makes that operation explicit and, critically, keeps
//! it **exact**: a coarse atom is a [`CoarseDefinition`], a symbol together with
//! a `LinearEquation` that unfolds it *exactly*.  There is no lossy abstraction
//! on this path and no floating point.
//!
//! # The decomposition
//!
//! Every coarsening records the projection decomposition
//!
//! ```text
//! r = P C r + (I - P C) r
//! ```
//!
//! as a [`CoarseningResult`] holding `original`, `coarse` and `detail`.
//! [`CoarseningResult::check`] replays it independently: it expands every coarse
//! atom by its definition, adds `detail`, and requires the result to be exactly
//! `same_as(original)`.
//!
//! # Coarse-zero is not acceptance
//!
//! A coarse component may vanish while the detail does not
//! ([`CoarseningVerdict::CoarseZeroWithDetail`]) — the `(q, -q)` / `C = [1 1]`
//! counterexample. [`CoarseningResult::is_evidence_of_closure`] is therefore
//! always `false`, and [`assess`] never reports acceptance.  Nothing here runs
//! the kernel; a [`CoarseGraph`] is a candidate, not a proof.

use std::collections::BTreeSet;

use super::defect::SemanticTransition;
use super::expr::{Base, BasePoly, LinearEquation, Monomial, Quantity, ValueTerm};
use super::ghost::ExponentialGhost;
use super::inverse::ExactResidual;
use super::partition::MemoryPartition;
use super::sum::SemanticContextId;

// ---------------------------------------------------------------------------
// A. Levels and the coarsening lattice (T11.41.1)
// ---------------------------------------------------------------------------

/// The six levels of the residual-inversion hierarchy.
///
/// Each level names what its objects *are*, from the machine up to the
/// specification.  Coarsening moves a residual up this hierarchy; the residual
/// is tractable exactly when the level it lives at matches the structure the
/// solver can see.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Level {
    /// L0 — the primitive contents: registers, flags, machine words and raw
    /// memory cells.
    L0Primitive,
    /// L1 — the weighted instruction equations: decoded per-step recurrences
    /// over the L0 objects, with the positional weight `B^j`.
    L1Transition,
    /// L2 — the algebraic structure: carry chains, schoolbook convolution,
    /// and the memory partitions of the destination array.
    L2Structure,
    /// L3 — the conservation laws: what is preserved across the transition
    /// (the invariant is stated here).
    L3Conservation,
    /// L4 — the algorithm: multiplication, modular reduction, inversion.
    L4Algorithm,
    /// L5 — the specification: the mathematical function the code computes.
    L5Specification,
}

/// The four-step coarsening lattice, from fine to coarse.
///
/// The lattice is the fingerprint used to compare coarsenings: two residuals
/// that reach the same [`CoarseningStep`] by the same prefix are coarsened the
/// same way.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum CoarseningStep {
    /// The flat residual: no structure recognised; the primitive terms as the
    /// decoder produced them.
    Flat,
    /// Group the carried-word pair into one positional atom `C = lo + B*hi`.
    GroupCarriers,
    /// Treat the whole destination array `Z = Σ_j B^j z_j` as one atom.
    ArraysAsValues,
    /// Treat the symbolic weight `B^(64*f)` as one ghost `W`.
    GhostExponents,
}

impl CoarseningStep {
    /// The ordered lattice, fine to coarse.  The index of a step in this array
    /// is its ordinal.
    pub const LATTICE: [CoarseningStep; 4] = [
        CoarseningStep::Flat,
        CoarseningStep::GroupCarriers,
        CoarseningStep::ArraysAsValues,
        CoarseningStep::GhostExponents,
    ];

    /// The ordered lattice as a slice, fine to coarse.
    pub fn all() -> &'static [CoarseningStep] {
        &Self::LATTICE
    }

    /// The coarse-to-fine rank of this step: `Flat` is `0`, `GhostExponents` is
    /// `3`.  This is the public spelling of the lattice position used by the
    /// signature bank's exact-ratio decisions.
    pub fn rank(self) -> usize {
        self.ordinal()
    }

    /// The position of this step in [`CoarseningStep::LATTICE`].
    fn ordinal(self) -> usize {
        match self {
            CoarseningStep::Flat => 0,
            CoarseningStep::GroupCarriers => 1,
            CoarseningStep::ArraysAsValues => 2,
            CoarseningStep::GhostExponents => 3,
        }
    }
}

/// An ordered coarsening plan, from fine to coarse.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct CoarseningPlan {
    /// The steps to apply, in order.
    pub steps: Vec<CoarseningStep>,
}

impl CoarseningPlan {
    /// The empty plan (nothing coarsened).
    pub fn new() -> CoarseningPlan {
        CoarseningPlan { steps: Vec::new() }
    }

    /// The lattice prefix from `Flat` through `step`, inclusive.
    pub fn through(step: CoarseningStep) -> CoarseningPlan {
        CoarseningPlan {
            steps: CoarseningStep::LATTICE
                .iter()
                .copied()
                .take(step.ordinal() + 1)
                .collect(),
        }
    }

    /// Whether the plan applies no step.
    pub fn is_empty(&self) -> bool {
        self.steps.is_empty()
    }

    /// The number of steps in the plan.
    pub fn len(&self) -> usize {
        self.steps.len()
    }
}

// ---------------------------------------------------------------------------
// B. Exact coarsening with an unfolding definition (T11.41.2)
// ---------------------------------------------------------------------------

/// A coarse atom together with its *exact* unfolding.
///
/// `atom := expansion` means the two denote the same object: `expansion` is a
/// [`LinearEquation`], never a rounded or truncated surrogate.  The type is the
/// guarantee — there is no variant of `expansion` other than an exact linear
/// form, so no lossy abstraction can be attached to a definition.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CoarseDefinition {
    /// The coarse symbol introduced by this definition.
    pub atom: Quantity,
    /// The exact linear form the symbol unfolds to.
    pub expansion: LinearEquation,
}

impl CoarseDefinition {
    /// Build a definition `atom := expansion`.  Both parts are exact.
    pub fn new(atom: Quantity, expansion: LinearEquation) -> CoarseDefinition {
        CoarseDefinition { atom, expansion }
    }

    /// Unfold one step of this definition inside `relation`:
    /// replace every occurrence of `atom` by `expansion`.
    pub fn lift_term(&self, relation: &LinearEquation) -> LinearEquation {
        relation.substitute(&self.atom, &self.expansion)
    }
}

/// The result of coarsening a relation: `r = lift(coarse) + detail`, exactly.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CoarseningResult {
    /// The relation before coarsening.
    pub original: LinearEquation,
    /// The coarsened relation, over the coarse atoms.
    pub coarse: LinearEquation,
    /// The residual left over: `original - lift(coarse)`.
    pub detail: LinearEquation,
    /// Every definition used, in the order it was introduced.
    pub definitions: Vec<CoarseDefinition>,
}

impl CoarseningResult {
    /// Replay the decomposition independently: expand every coarse atom by its
    /// definition, add `detail`, and require the result to be exactly
    /// `same_as(original)`.
    ///
    /// This is the exact substitution check of T11.41.2.  It uses only exact
    /// [`LinearEquation`] algebra; no floating point is involved.
    pub fn check(&self) -> Result<(), String> {
        let lifted = self.lift();
        let recomposed = lifted.add(&self.detail);
        if recomposed.same_as(&self.original) {
            Ok(())
        } else {
            Err(format!(
                "coarsening does not replay exactly: lift(coarse) + detail = `{}`, original = `{}`",
                render(&recomposed),
                render(&self.original)
            ))
        }
    }

    /// `lift(coarse)`: expand every coarse atom by its definition.
    pub fn lift(&self) -> LinearEquation {
        lift_coarse(&self.coarse, &self.definitions)
    }

    /// Whether the coarse relation vanished.
    pub fn coarse_is_zero(&self) -> bool {
        self.coarse.is_zero()
    }

    /// Always `false`.
    ///
    /// A coarse zero is not acceptance.  The detail may be nonzero
    /// ([`CoarseningVerdict::CoarseZeroWithDetail`]), and even a genuine coarse
    /// closure is only a candidate; the kernel decides.  This method is a
    /// deliberate constant so no caller can read closure out of the discovery
    /// layer.
    pub fn is_evidence_of_closure(&self) -> bool {
        false
    }
}

/// Expand every coarse atom in `coarse` by its definition.
///
/// Definitions are applied last-introduced-first: a later coarse atom may unfold
/// to an expression that still mentions an earlier atom, so the most recent
/// definition is expanded first.  The loop is bounded by the number of
/// definitions, so a cyclic definition terminates instead of diverging.
fn lift_coarse(coarse: &LinearEquation, definitions: &[CoarseDefinition]) -> LinearEquation {
    let mut out = coarse.clone();
    for _ in 0..=definitions.len() {
        let mut changed = false;
        for definition in definitions.iter().rev() {
            if out.mentions(&definition.atom) {
                out = definition.lift_term(&out);
                changed = true;
            }
        }
        if !changed {
            break;
        }
    }
    out
}

// ---------------------------------------------------------------------------
// C. Coarse atoms derived from semantics (T11.41.3)
// ---------------------------------------------------------------------------

/// Why a coarsening could not be built.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CoarseningRefusal {
    /// The transition does not carry exactly two words, so there is no pair to
    /// group (T11.41.3).
    NoCarriedPair { detail: String },
    /// The partition is not the destination-memory footprint the array-atom
    /// coarsening is defined for.
    NotTheMemoryFootprint { detail: String },
    /// The ghost's exponent is a constant, not a register-dependent expression,
    /// so there is no symbol `B^f` to treat as a ghost.
    NoRegisterDependentExponent { detail: String },
    /// The coarsening is not an exact substitution on the typed representation;
    /// refusing is preferable to fabricating a form.
    Unsupported(String),
}

impl std::fmt::Display for CoarseningRefusal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            CoarseningRefusal::NoCarriedPair { detail } => {
                write!(f, "no carried pair: {detail}")
            }
            CoarseningRefusal::NotTheMemoryFootprint { detail } => {
                write!(f, "not the memory footprint: {detail}")
            }
            CoarseningRefusal::NoRegisterDependentExponent { detail } => {
                write!(f, "no register-dependent exponent: {detail}")
            }
            CoarseningRefusal::Unsupported(reason) => {
                write!(f, "unsupported coarsening: {reason}")
            }
        }
    }
}

/// Group a transition's two carried words into the positional atom
/// `C = lo + B*hi`.
///
/// The pair is read from the transition's outputs **in accumulator order**
/// (`outputs[0]` is the low word, `outputs[1]` the high word).  The grouping is
/// therefore structural — it never inspects names such as `X6`/`X7`.  A
/// transition that does not carry exactly two distinct words is refused.
pub fn group_carriers(
    transition: &SemanticTransition,
) -> Result<CoarseDefinition, CoarseningRefusal> {
    let outputs = transition.outputs();
    if outputs.len() != 2 {
        return Err(CoarseningRefusal::NoCarriedPair {
            detail: format!(
                "the transition carries {} word(s); a carry pair needs exactly two, in accumulator order",
                outputs.len()
            ),
        });
    }
    let lo = outputs[0].clone();
    let hi = outputs[1].clone();
    if lo == hi {
        return Err(CoarseningRefusal::NoCarriedPair {
            detail: "the two carried words are the same quantity".to_string(),
        });
    }
    let mut expansion = LinearEquation::zero();
    expansion.add_term(lo, BasePoly::constant(1));
    expansion.add_term(hi, BasePoly::base_pow(1));
    Ok(CoarseDefinition {
        atom: Quantity::value("C"),
        expansion,
    })
}

/// Treat the whole destination array as one atom: `Z := Σ_j B^j z_j`.
///
/// The atom is [`MemoryPartition::whole`] (the whole positional sum); its
/// exact unfolding is the partition's `term + complement`, so
/// `whole = B^i z_i + R` by definition.  This is the coarsening under which the
/// remainder `R` cancels between the pre- and post-store forms.
pub fn array_as_value(partition: &MemoryPartition) -> CoarseDefinition {
    let mut expansion = LinearEquation::zero();
    expansion.add_term(partition.term(false), BasePoly::constant(1));
    expansion.add_term(partition.complement(false), BasePoly::constant(1));
    CoarseDefinition {
        atom: partition.whole(false),
        expansion,
    }
}

/// Treat the exponential `B^(64*f)` as one ghost `W`.
///
/// The definition is `W := 2 EXP (64 * f)`, with `f` the ghost's index.  It is
/// refused when `f` is not register-dependent: a constant exponent is not a
/// symbol to be ghosted.
pub fn ghost_exponent(ghost: &ExponentialGhost) -> Result<CoarseDefinition, CoarseningRefusal> {
    if !is_register_dependent(ghost.index()) {
        return Err(CoarseningRefusal::NoRegisterDependentExponent {
            detail: format!(
                "the ghost exponent `{}` is constant, not a register-dependent expression",
                ghost.index()
            ),
        });
    }
    // The exponential `2 EXP (64 * f)`, kept as a typed symbolic weight.  The
    // `* 1` is the multiplicative identity that makes it a linear atom without
    // fabricating a new value constructor.
    let exponential = Quantity::Value(ValueTerm::WeightedAtom {
        weight: super::expr::SymbolicWeight::symbolic(ghost.index().to_string()),
        atom: Box::new(ValueTerm::Name("1".to_string())),
    });
    let mut expansion = LinearEquation::zero();
    expansion.add_term(exponential, BasePoly::constant(1));
    Ok(CoarseDefinition {
        atom: ghost.quantity(),
        expansion,
    })
}

/// Whether an exponent text names a register-dependent expression rather than a
/// constant.  A bare integer literal (with optional sign) is constant; anything
/// else that names or combines registers/subscripts is register-dependent.
fn is_register_dependent(index: &str) -> bool {
    let trimmed = index.trim();
    if trimmed.is_empty() {
        return false;
    }
    trimmed.parse::<i128>().is_err()
}

/// The semantic inputs a coarsening plan needs.
///
/// The [`SemanticContextId`] binds the coarsening to one program and one state
/// mapping, exactly as evidence is bound elsewhere.  The transition, partition
/// and ghost are the structural inputs each [`CoarseningStep`] draws its atoms
/// from; a step whose input is absent contributes nothing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CoarseningContext {
    /// The semantic context the coarsening is stated in.
    pub semantic_context: SemanticContextId,
    /// The transition whose carried pair `GroupCarriers` groups.
    pub transition: Option<SemanticTransition>,
    /// The destination partition `ArraysAsValues` collapses.
    pub partition: Option<MemoryPartition>,
    /// The ghost `GhostExponents` names.
    pub ghost: Option<ExponentialGhost>,
}

impl CoarseningContext {
    /// A context with no structural inputs.
    pub fn new(semantic_context: SemanticContextId) -> CoarseningContext {
        CoarseningContext {
            semantic_context,
            transition: None,
            partition: None,
            ghost: None,
        }
    }

    /// Attach the transition.
    pub fn with_transition(mut self, transition: SemanticTransition) -> CoarseningContext {
        self.transition = Some(transition);
        self
    }

    /// Attach the destination partition.
    pub fn with_partition(mut self, partition: MemoryPartition) -> CoarseningContext {
        self.partition = Some(partition);
        self
    }

    /// Attach the ghost.
    pub fn with_ghost(mut self, ghost: ExponentialGhost) -> CoarseningContext {
        self.ghost = Some(ghost);
        self
    }

    /// The semantic context id.
    pub fn semantic_context(&self) -> &SemanticContextId {
        &self.semantic_context
    }
}

/// Coarsen `relation` by applying the plan's steps in order.
///
/// Each step contributes the definitions it can derive from the context and
/// rewrites the current relation into the coarse atoms, carrying the rest into
/// `detail`.  A step whose semantic input is absent is a no-op; a step that is
/// asked to act on a form it cannot substitute exactly refuses rather than
/// fabricate.
pub fn coarsen(
    relation: &LinearEquation,
    plan: &CoarseningPlan,
    context: &CoarseningContext,
) -> Result<CoarseningResult, CoarseningRefusal> {
    let mut current = relation.clone();
    let mut definitions: Vec<CoarseDefinition> = Vec::new();

    for step in &plan.steps {
        match step {
            CoarseningStep::Flat => {}
            CoarseningStep::GroupCarriers => {
                let Some(transition) = context.transition.as_ref() else {
                    continue;
                };
                let base = group_carriers(transition)?;
                let fine: Vec<Quantity> = base
                    .expansion
                    .quantity_terms()
                    .map(|(quantity, _)| quantity.clone())
                    .collect();
                if fine.len() != 2 {
                    return Err(CoarseningRefusal::Unsupported(
                        "the carry definition is not a two-term positional sum".to_string(),
                    ));
                }
                let mut step_definitions = Vec::new();
                for primed in [false, true] {
                    let (Some(lo), Some(hi), Some(atom)) = (
                        versioned(&fine[0], primed),
                        versioned(&fine[1], primed),
                        versioned(&base.atom, primed),
                    ) else {
                        continue;
                    };
                    if !current.mentions(&lo) || !current.mentions(&hi) {
                        continue;
                    }
                    let mut expansion = LinearEquation::zero();
                    expansion.add_term(lo, BasePoly::constant(1));
                    expansion.add_term(hi, BasePoly::base_pow(1));
                    step_definitions.push(CoarseDefinition { atom, expansion });
                }
                current = apply_definitions(&current, &step_definitions)?;
                definitions.extend(step_definitions);
            }
            CoarseningStep::ArraysAsValues => {
                let Some(partition) = context.partition.as_ref() else {
                    continue;
                };
                let definition = array_as_value(partition);
                if !definition_has_pivot(&current, &definition) {
                    continue;
                }
                current = apply_definitions(&current, std::slice::from_ref(&definition))?;
                definitions.push(definition);
            }
            CoarseningStep::GhostExponents => {
                let Some(ghost) = context.ghost.as_ref() else {
                    continue;
                };
                // Validate the register-dependence first; a constant exponent is
                // refused with the specific reason.
                ghost_exponent(ghost)?;
                if carries_symbolic_weight(&current, ghost.index()) {
                    return Err(CoarseningRefusal::Unsupported(format!(
                        "the relation carries the symbolic weight 2 EXP (64 * {}) inside a weighted atom; \
                         regrouping it into the ghost `{}` is not an exact substitution on the typed \
                         monomial representation (B^f * X is one weighted atom, not the product W * X)",
                        ghost.index(),
                        ghost.name()
                    )));
                }
            }
        }
    }

    let lifted = lift_coarse(&current, &definitions);
    let detail = relation.add(&lifted.scale(&BasePoly::constant(-1)));
    Ok(CoarseningResult {
        original: relation.clone(),
        coarse: current,
        detail,
        definitions,
    })
}

/// The primed (`'`) or unprimed version of a quantity.  Priming is defined only
/// for named quantities; a structured quantity cannot be versioned this way.
fn versioned(quantity: &Quantity, primed: bool) -> Option<Quantity> {
    if !primed {
        return Some(quantity.clone());
    }
    match quantity {
        Quantity::Value(ValueTerm::Name(name)) => Some(Quantity::value(format!("{name}'"))),
        _ => None,
    }
}

/// Whether the relation mentions a `WeightedAtom` whose symbolic weight has the
/// given index.
fn carries_symbolic_weight(relation: &LinearEquation, index: &str) -> bool {
    relation.terms().iter().any(|(monomial, _)| {
        monomial.factors().iter().any(|quantity| match quantity {
            Quantity::Value(ValueTerm::WeightedAtom { weight, .. }) => {
                weight.index() == Some(index)
            }
            _ => false,
        })
    })
}

/// The `+1` / `-1` sign of a unit coefficient, or `None`.
fn unit_sign(coefficient: &BasePoly) -> Option<i64> {
    match coefficient.as_constant() {
        Some(value) if value == super::exact_int::ExactInt::one() => Some(1),
        Some(value) if value == super::exact_int::ExactInt::from_i64(-1) => Some(-1),
        _ => None,
    }
}

/// The pivot quantity of a definition: the first expansion term with a unit
/// coefficient.  Coarsening solves `atom = expansion` for the pivot and
/// substitutes it, so the pivot must have an invertible (unit) coefficient.
fn pivot_of(definition: &CoarseDefinition) -> Option<Quantity> {
    for (monomial, coefficient) in definition.expansion.terms() {
        if let Some(quantity) = monomial.as_quantity() {
            if unit_sign(coefficient).is_some() {
                return Some(quantity.clone());
            }
        }
    }
    None
}

/// Whether the definition's pivot occurs in the relation.
fn definition_has_pivot(relation: &LinearEquation, definition: &CoarseDefinition) -> bool {
    match pivot_of(definition) {
        Some(pivot) => relation.mentions(&pivot),
        None => false,
    }
}

/// Solve `atom = expansion` for the pivot and substitute it into `relation`.
///
/// Returns the rewritten relation and the set of fine quantities left over (the
/// non-pivot terms of the expansion).  The rewrite is an exact identity: after
/// [`lift_coarse`] the relation is recovered.
fn substitute_pivot(
    relation: &LinearEquation,
    definition: &CoarseDefinition,
) -> Result<(LinearEquation, BTreeSet<Quantity>), CoarseningRefusal> {
    let mut terms: Vec<(Quantity, BasePoly)> = Vec::new();
    for (monomial, coefficient) in definition.expansion.terms() {
        let Some(quantity) = monomial.as_quantity() else {
            return Err(CoarseningRefusal::Unsupported(format!(
                "the expansion of `{}` is not linear",
                definition.atom.render()
            )));
        };
        terms.push((quantity.clone(), coefficient.clone()));
    }
    if terms.is_empty() {
        return Err(CoarseningRefusal::Unsupported(format!(
            "the expansion of `{}` is empty",
            definition.atom.render()
        )));
    }
    let pivot_index = terms.iter().position(|(quantity, coefficient)| {
        *quantity != definition.atom && unit_sign(coefficient).is_some()
    });
    let Some(pivot_index) = pivot_index else {
        return Err(CoarseningRefusal::Unsupported(format!(
            "the expansion of `{}` has no unit-coefficient pivot",
            definition.atom.render()
        )));
    };
    let (pivot, pivot_coefficient) = terms[pivot_index].clone();
    let inverse = unit_sign(&pivot_coefficient).unwrap_or(1);

    // `pivot = inverse*atom - inverse * Σ_{i≠pivot} c_i q_i`.
    let mut reform = LinearEquation::zero();
    reform.add_term(definition.atom.clone(), BasePoly::constant(inverse));
    let mut eliminated = BTreeSet::new();
    for (index, (quantity, coefficient)) in terms.iter().enumerate() {
        if index == pivot_index {
            continue;
        }
        reform.add_term(quantity.clone(), coefficient.scale(-inverse));
        eliminated.insert(quantity.clone());
    }
    Ok((relation.substitute(&pivot, &reform), eliminated))
}

/// Apply a batch of definitions to `relation` and keep the terms free of every
/// eliminated fine quantity.
fn apply_definitions(
    relation: &LinearEquation,
    definitions: &[CoarseDefinition],
) -> Result<LinearEquation, CoarseningRefusal> {
    let mut substituted = relation.clone();
    let mut eliminated: BTreeSet<Quantity> = BTreeSet::new();
    for definition in definitions {
        let (next, gone) = substitute_pivot(&substituted, definition)?;
        substituted = next;
        eliminated.extend(gone);
    }
    let mut coarse = LinearEquation::zero();
    for (monomial, coefficient) in substituted.terms() {
        if eliminated
            .iter()
            .any(|quantity| monomial.contains(quantity))
        {
            continue;
        }
        coarse.add_monomial(monomial.clone(), coefficient.clone());
    }
    Ok(coarse)
}

// ---------------------------------------------------------------------------
// D. The cancellation danger (T11.41.5)
// ---------------------------------------------------------------------------

/// What a coarsening tells a reader — deliberately never "closure".
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CoarseningVerdict {
    /// The coarsening is not evidence: there is no residual detail to report.
    NotEvidence,
    /// The detail is nonzero (and the coarse component is too): the residual
    /// survives at the coarse level as well.
    DetailNonZero { detail: ExactResidual },
    /// The coarse component vanished while the detail did not — the
    /// `(q, -q)` / `C = [1 1]` cancellation.  Never acceptance.
    CoarseZeroWithDetail,
}

/// Assess a coarsening result.
///
/// A coarse zero with a nonzero detail is the dangerous case: the projection
/// dropped the residual.  It is reported as [`CoarseningVerdict::CoarseZeroWithDetail`]
/// and is never treated as closure.
pub fn assess(result: &CoarseningResult) -> CoarseningVerdict {
    if result.detail.is_zero() {
        CoarseningVerdict::NotEvidence
    } else if result.coarse_is_zero() {
        CoarseningVerdict::CoarseZeroWithDetail
    } else {
        CoarseningVerdict::DetailNonZero {
            detail: ExactResidual::new(result.detail.clone()),
        }
    }
}

// ---------------------------------------------------------------------------
// E. The coarse node DAG (T11.41.6.1)
// ---------------------------------------------------------------------------

/// A node identity in a [`CoarseGraph`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct NodeId(pub u32);

/// The mathematical structure a coarse node represents.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum MathematicalStructure {
    /// A run of carry propagations.
    CarryChain,
    /// A run of borrow propagations.
    BorrowChain,
    /// A partial product of a schoolbook or schoolbook-like multiplication.
    PartialProduct,
    /// A weighted sum of contributions.
    WeightedSum,
    /// A partition of a destination array into term and complement.
    MemoryPartition,
    /// A range/bound obligation on a limb.
    RangeConstraint,
    /// A modular reduction step.
    ModularReduction,
    /// A conservation law (an invariant direction).
    ConservationLaw,
    /// A composition of finer structures.
    Composition,
}

/// The interface a coarse node exposes to its context: what it affects, what it
/// leaves alone, and the weight, obligation and update it carries.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SemanticInterface {
    /// Quantities/regions the structure writes.
    pub affected: Vec<String>,
    /// Quantities/regions the structure leaves unchanged.
    pub unaffected: Vec<String>,
    /// The positional weight it carries, if any.
    pub weight: Option<String>,
    /// The obligation it induces, if any.
    pub obligation: Option<String>,
    /// The update it performs, if any.
    pub update: Option<String>,
}

impl SemanticInterface {
    /// An empty interface.
    pub fn empty() -> SemanticInterface {
        SemanticInterface::default()
    }
}

/// The evidence status of a coarse node.  Discovery output starts
/// [`EvidenceStatus::Unchecked`]; a kernel call is out of scope here.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EvidenceStatus {
    /// Not yet checked (the discovery-layer default).
    Unchecked,
    /// True by definition (an unfolding).
    Definitional,
    /// Checked by the kernel (never produced here).
    KernelChecked,
    /// Refused, with the reason.
    Refused(String),
}

/// The residual decomposition a coarse node carries, with the semantic context
/// it is stated in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResidualDecomposition {
    /// The coarse component.
    pub coarse: ExactResidual,
    /// The residual detail.
    pub detail: ExactResidual,
    /// The context the decomposition belongs to.
    pub context: SemanticContextId,
}

/// A node in the coarse DAG.  Discovery output is a candidate; no kernel call is
/// made.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CoarseNode {
    /// The node identity.  Assigned by [`CoarseGraph::add`].
    pub id: NodeId,
    /// The mathematical structure.
    pub kind: MathematicalStructure,
    /// The child nodes, sharing sub-results by identity.
    pub children: Vec<NodeId>,
    /// The interface to the surrounding context.
    pub interface: SemanticInterface,
    /// The evidence status.
    pub evidence: EvidenceStatus,
    /// The residual decomposition, when the node has one.
    pub residual: Option<ResidualDecomposition>,
}

impl CoarseNode {
    /// A fresh, unchecked node of the given structure.  The identity is a
    /// placeholder; [`CoarseGraph::add`] assigns the real one.
    pub fn new(kind: MathematicalStructure) -> CoarseNode {
        CoarseNode {
            id: NodeId(u32::MAX),
            kind,
            children: Vec::new(),
            interface: SemanticInterface::empty(),
            evidence: EvidenceStatus::Unchecked,
            residual: None,
        }
    }

    /// Seed the child list.
    pub fn with_children(mut self, children: Vec<NodeId>) -> CoarseNode {
        self.children = children;
        self
    }

    /// Seed the interface.
    pub fn with_interface(mut self, interface: SemanticInterface) -> CoarseNode {
        self.interface = interface;
        self
    }

    /// Seed the evidence status.
    pub fn with_evidence(mut self, evidence: EvidenceStatus) -> CoarseNode {
        self.evidence = evidence;
        self
    }

    /// Seed the residual decomposition.
    pub fn with_residual(mut self, residual: ResidualDecomposition) -> CoarseNode {
        self.residual = Some(residual);
        self
    }

    /// The dedup key: everything that defines the node's content, excluding its
    /// assigned identity.
    fn same_content(&self, other: &CoarseNode) -> bool {
        self.kind == other.kind
            && self.children == other.children
            && self.interface == other.interface
            && self.evidence == other.evidence
            && self.residual == other.residual
    }
}

/// A directed acyclic graph of coarse nodes with structural sharing.
///
/// [`CoarseGraph::add`] deduplicates by content: adding a node whose kind,
/// children, interface, evidence and residual match an existing node returns the
/// existing [`NodeId`] instead of inserting a copy.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct CoarseGraph {
    nodes: Vec<CoarseNode>,
    next: u32,
}

impl CoarseGraph {
    /// An empty graph.
    pub fn new() -> CoarseGraph {
        CoarseGraph {
            nodes: Vec::new(),
            next: 0,
        }
    }

    /// Add a node, returning its identity.  An identical node (same content
    /// ignoring identity) shares the existing identity.
    pub fn add(&mut self, mut node: CoarseNode) -> NodeId {
        if let Some(existing) = self
            .nodes
            .iter()
            .find(|candidate| candidate.same_content(&node))
        {
            return existing.id;
        }
        let id = NodeId(self.next);
        self.next += 1;
        node.id = id;
        self.nodes.push(node);
        id
    }

    /// The node with the given identity, if present.
    pub fn get(&self, id: NodeId) -> Option<&CoarseNode> {
        self.nodes.iter().find(|node| node.id == id)
    }

    /// The child identities of the node, if present.
    pub fn children(&self, id: NodeId) -> Option<&[NodeId]> {
        self.get(id).map(|node| node.children.as_slice())
    }

    /// The number of distinct nodes.
    pub fn len(&self) -> usize {
        self.nodes.len()
    }

    /// Whether the graph has no nodes.
    pub fn is_empty(&self) -> bool {
        self.nodes.is_empty()
    }

    /// Whether the graph is acyclic.
    ///
    /// Edges run from a node to its children.  Dangling child identities do not
    /// create cycles; a cycle among present nodes does.
    pub fn is_acyclic(&self) -> bool {
        #[derive(Clone, Copy, PartialEq, Eq)]
        enum Mark {
            White,
            Grey,
            Black,
        }
        let mut marks = vec![Mark::White; self.nodes.len()];
        for start in 0..self.nodes.len() {
            if marks[start] != Mark::White {
                continue;
            }
            // Iterative DFS with an explicit (node, next-child) stack.
            let mut stack: Vec<(usize, usize)> = vec![(start, 0)];
            marks[start] = Mark::Grey;
            while let Some(&(node, child_index)) = stack.last() {
                let child_count = self.nodes[node].children.len();
                if child_index >= child_count {
                    marks[node] = Mark::Black;
                    stack.pop();
                    continue;
                }
                let child = self.nodes[node].children[child_index].0 as usize;
                if let Some(top) = stack.last_mut() {
                    top.1 += 1;
                }
                if child >= self.nodes.len() {
                    continue; // dangling edge: not a cycle
                }
                match marks[child] {
                    Mark::Grey => return false,
                    Mark::Black => {}
                    Mark::White => {
                        marks[child] = Mark::Grey;
                        stack.push((child, 0));
                    }
                }
            }
        }
        true
    }
}

// ---------------------------------------------------------------------------
// Rendering
// ---------------------------------------------------------------------------

/// Render a relation over its own support, for error messages and receipts.
fn render(relation: &LinearEquation) -> String {
    let order: Vec<Monomial> = relation
        .terms()
        .iter()
        .map(|(monomial, _)| monomial.clone())
        .collect();
    relation.render_monomials_with(Base::Symbol, &order)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_lattice_prefixes_are_ordered() {
        assert_eq!(
            CoarseningPlan::through(CoarseningStep::Flat).steps,
            vec![CoarseningStep::Flat]
        );
        assert_eq!(
            CoarseningPlan::through(CoarseningStep::GroupCarriers)
                .steps
                .len(),
            2
        );
        assert_eq!(
            CoarseningPlan::through(CoarseningStep::GhostExponents)
                .steps
                .len(),
            4
        );
        assert!(CoarseningPlan::new().is_empty());
        assert!(!CoarseningPlan::through(CoarseningStep::Flat).is_empty());
    }
}

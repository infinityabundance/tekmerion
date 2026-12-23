//! The defect operator: transition differences, residual reduction, and the
//! correction solver.

use std::collections::{BTreeMap, BTreeSet};

use crate::tools::verdict::CheckedVerdict;

use super::exact_int::ExactInt;
use super::expr::{
    render_weighted, split_version, Base, BasePoly, IndexVar, IndexedExpr, LinearEquation,
    OverflowChannel, Quantity, RegionWrites, ValueTerm,
};
use super::lift::{CheckedTheoremId, ObligationId};
use super::linear_certificate::{
    find_obstruction_with_budgets, required_relationships_with_context_and_budgets, Budgets,
    Fraction, LinearForm, Obstruction, ObstructionContext, ObstructionRefusal,
    RequiredRelationships,
};
use super::relationship_discovery::{
    discover_relationships_with_candidates, DiscoveredRelationships, MachineSemantics,
    RelationshipCandidate,
};
use super::sum::{
    sum_over_bound, DischargedObligation, FormalProposition, LoopBound, ObligationRefusal,
    PropositionDigest, PropositionSource, SemanticContextId, Summation, SummationRefusal,
};

// ---------------------------------------------------------------------------
// The overflow channel and the defect operator (T11.22.1, T11.23.4, T11.23.5)
// ---------------------------------------------------------------------------
//
// A three-word accumulator obeys `A' + B^3*q = A + x*y`, not `A' = A + x*y`.
// AArch64 `ADC` writes no outgoing carry, but the carry is merely unobservable;
// it is still a real degree of freedom.  The channel `q` is typed below and is
// eliminated only against a *checked* range condition `A + x*y < B^3`.
//
// The defect operator acts on the same typed linear forms:
//
//   D_T F = F(s') - F(s)
//
// For a conservation expression (a form that is meant to vanish) this is its
// **residual modulo the certified transition**.  Writing the transition as
// `R = R_out + R_in = 0`, with `R_out` the part over the post-state outputs, the
// defect of `F = F_out + F_in` is `F_in - α*R_in`, where `α` is the scalar with
// `F_out = α*R_out`.  Thus `D_T R = 0`, and the accumulator relation that drops
// the overflow (`F = R - B^3*q`) has defect `-B^3*q`: exactly the missing channel.
//
// The derivation step then solves `D_T F = Σ_j λ_j D_T G_j` exactly in `Z[B]`
// and forms `I = F - Σ_j λ_j G_j`, which has zero defect by linearity.

/// Why a defect cannot be formed or a correction cannot be solved.  Every
/// variant is a typed refusal; none is a silent zero.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DefectRefusal {
    /// The transition names no post-state output, so nothing can be substituted.
    NoOutputs,
    /// A declared output does not occur in the transition relation.
    OutputAbsent { quantity: Quantity },
    /// The candidate's output part is not a scalar multiple of the transition's
    /// output part, so `F(s') - F(s)` is not reducible to input quantities.
    NonUniformOutput { candidate: LinearEquation },
    /// The correction defects do not span the candidate defect over `Z[B]` with
    /// exact divisions only.
    NotExactlySolvable { detail: String },
    /// The corrected expression still has a nonzero defect.
    ResidualNotZero { defect: LinearEquation },
    /// A summation needed to carry the channel over the loop bound refused.
    Summation(SummationRefusal),
    /// The relation is not the accumulator-window shape this operator covers.
    UnsupportedShape { detail: String },
    /// A range condition names a different positional weight than the channel.
    OverflowWeightMismatch { expected: usize, found: usize },
    /// The range evidence does not establish the condition's canonical
    /// proposition (an unrelated checked theorem cannot eliminate overflow).
    RangeEvidenceMismatch { expected: String, found: String },
    /// The requested channel does not occur in the transition relation.
    ChannelAbsent { channel: OverflowChannel },
    /// The fact set is not the admitted triangular system (a unit pivot per fact,
    /// primitive per-instruction relations only), so it cannot be reduced.
    FactSetRefused { detail: String },
}

impl std::fmt::Display for DefectRefusal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            DefectRefusal::NoOutputs => {
                write!(f, "the transition names no post-state output to substitute")
            }
            DefectRefusal::OutputAbsent { quantity } => write!(
                f,
                "the declared output {} does not occur in the transition relation",
                quantity.render()
            ),
            DefectRefusal::NonUniformOutput { candidate } => write!(
                f,
                "the candidate's post-state part is not a scalar multiple of the transition's output part: `{}`",
                candidate.render_with(Base::Symbol, &[])
            ),
            DefectRefusal::NotExactlySolvable { detail } => {
                write!(f, "the correction system has no exact solution in Z[B]: {detail}")
            }
            DefectRefusal::ResidualNotZero { defect } => write!(
                f,
                "the corrected invariant still has the nonzero defect `{}`",
                defect.render_with(Base::Symbol, &[])
            ),
            DefectRefusal::Summation(reason) => write!(f, "the loop summation refused: {reason}"),
            DefectRefusal::UnsupportedShape { detail } => {
                write!(f, "the relation is not a covered accumulator window: {detail}")
            }
            DefectRefusal::OverflowWeightMismatch { expected, found } => write!(
                f,
                "the range condition bounds B^{found} but the overflow channel is B^{expected}"
            ),
            DefectRefusal::RangeEvidenceMismatch { expected, found } => write!(
                f,
                "the range evidence establishes proposition {found:?}, not the range condition {expected:?}"
            ),
            DefectRefusal::ChannelAbsent { channel } => write!(
                f,
                "the overflow channel `{}` does not occur in the transition relation",
                channel.label()
            ),
            DefectRefusal::FactSetRefused { detail } => {
                write!(f, "the fact set is not admissible: {detail}")
            }
        }
    }
}

/// Split a linear form into its post-state (output) part and the rest.
fn split_outputs(
    relation: &LinearEquation,
    outputs: &[Quantity],
) -> (LinearEquation, LinearEquation) {
    let mut output_part = LinearEquation::zero();
    let mut rest = LinearEquation::zero();
    for (quantity, coefficient) in relation.quantity_terms() {
        if outputs.contains(quantity) {
            output_part.add_term(quantity.clone(), coefficient.clone());
        } else {
            rest.add_term(quantity.clone(), coefficient.clone());
        }
    }
    (output_part, rest)
}

/// The exact `α` with `target = α * basis` in `Z[B]`, or `None`.
fn scalar_multiple(target: &LinearEquation, basis: &LinearEquation) -> Option<BasePoly> {
    if basis.is_zero() {
        return if target.is_zero() {
            Some(BasePoly::zero())
        } else {
            None
        };
    }
    let mut alpha: Option<BasePoly> = None;
    for (quantity, coefficient) in basis.quantity_terms() {
        if coefficient.is_zero() {
            continue;
        }
        let value = target.coefficient(quantity).cloned().unwrap_or_default();
        alpha = Some(value.div_exact_poly(coefficient)?);
        break;
    }
    let alpha = alpha?;
    let mut quantities: BTreeSet<Quantity> = BTreeSet::new();
    for (quantity, _) in target.quantity_terms() {
        quantities.insert(quantity.clone());
    }
    for (quantity, _) in basis.quantity_terms() {
        quantities.insert(quantity.clone());
    }
    for quantity in quantities {
        let value = target.coefficient(&quantity).cloned().unwrap_or_default();
        let expected = alpha.mul(&basis.coefficient(&quantity).cloned().unwrap_or_default());
        if value != expected {
            return None;
        }
    }
    Some(alpha)
}

/// Rename every `base@from` state value to `base@to`; other quantities are
/// unchanged.  This is the `F(s')` half of the literal `F(s') - F(s)`.
fn bump_state(relation: &LinearEquation, from: usize, to: usize) -> LinearEquation {
    let mut out = LinearEquation::zero();
    for (quantity, coefficient) in relation.quantity_terms() {
        let renamed = match quantity {
            Quantity::Value(ValueTerm::Name(name)) => match split_version(name) {
                Some((base, version)) if version == from => Quantity::value(format!("{base}@{to}")),
                _ => quantity.clone(),
            },
            _ => quantity.clone(),
        };
        out.add_term(renamed, coefficient.clone());
    }
    out
}

/// A certified transition (T11.23.4): the relation that holds between the
/// pre-state and the post-state, plus the post-state output quantities that the
/// defect operator substitutes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Transition {
    relation: LinearEquation,
    outputs: Vec<Quantity>,
}

impl Transition {
    /// Build a transition from its relation and its post-state outputs.
    pub fn new(
        relation: LinearEquation,
        outputs: Vec<Quantity>,
    ) -> Result<Transition, DefectRefusal> {
        if outputs.is_empty() {
            return Err(DefectRefusal::NoOutputs);
        }
        for quantity in &outputs {
            if relation.coefficient(quantity).is_none() {
                return Err(DefectRefusal::OutputAbsent {
                    quantity: quantity.clone(),
                });
            }
        }
        Ok(Transition { relation, outputs })
    }

    /// The certified relation.
    pub fn relation(&self) -> &LinearEquation {
        &self.relation
    }

    /// The post-state outputs.
    pub fn outputs(&self) -> &[Quantity] {
        &self.outputs
    }

    /// The literal `F(s') - F(s)` for a state expression, as a two-state form.
    pub fn difference(&self, state: &LinearEquation) -> LinearEquation {
        let post = bump_state(state, 0, 1);
        post.add(&state.scale(&BasePoly::constant(-1)))
    }

    /// The defect `D_T F = F(s') - F(s)` reduced modulo the transition to a
    /// form over pre-state/input quantities.
    pub fn defect(&self, candidate: &LinearEquation) -> Result<LinearEquation, DefectRefusal> {
        if self.outputs.is_empty() {
            return Err(DefectRefusal::NoOutputs);
        }
        let mut output_expr = LinearEquation::zero();
        for quantity in &self.outputs {
            let coefficient = self
                .relation
                .coefficient(quantity)
                .cloned()
                .ok_or_else(|| DefectRefusal::OutputAbsent {
                    quantity: quantity.clone(),
                })?;
            output_expr.add_term(quantity.clone(), coefficient);
        }
        // relation = output_expr + rest = 0, so output_expr = -rest.
        // `rhs` is that solved output expression.
        let rhs = output_expr.add(&self.relation.scale(&BasePoly::constant(-1)));
        let (candidate_output, candidate_rest) = split_outputs(candidate, &self.outputs);
        let alpha = scalar_multiple(&candidate_output, &output_expr).ok_or_else(|| {
            DefectRefusal::NonUniformOutput {
                candidate: candidate_output.clone(),
            }
        })?;
        // D_T F = F_in - α * R_in = F_in + α * rhs.
        Ok(rhs.scale(&alpha).add(&candidate_rest))
    }

    /// The derivation step: solve `D_T F = Σ_j λ_j D_T G_j` exactly in `Z[B]`,
    /// form `I = F - Σ_j λ_j G_j`, and certify that `D_T I = 0`.
    pub fn correct(
        &self,
        candidate: &LinearEquation,
        offered: &[Correction],
    ) -> Result<CorrectionCertificate, DefectRefusal> {
        let defect = self.defect(candidate)?;
        let columns: Vec<LinearEquation> = offered
            .iter()
            .map(|correction| correction.defect.clone())
            .collect();
        let coefficients = solve_correction(&defect, &columns)?;
        let mut correction = LinearEquation::zero();
        for (offered_j, lambda) in offered.iter().zip(&coefficients) {
            correction = correction.add(&offered_j.expression.scale(lambda));
        }
        let invariant = candidate.add(&correction.scale(&BasePoly::constant(-1)));
        let residual = self.defect(&invariant)?;
        if !residual.is_zero() {
            return Err(DefectRefusal::ResidualNotZero { defect: residual });
        }
        Ok(CorrectionCertificate {
            candidate: candidate.clone(),
            defect,
            offered: offered.to_vec(),
            coefficients,
            correction,
            invariant,
            residual,
        })
    }

    /// Drop the overflow channel only on *checked* range evidence whose
    /// proposition is the range condition's canonical proposition.  With a
    /// pending condition the channel survives and the relation is unchanged;
    /// with checked evidence the term `B^w*q` is removed.
    ///
    /// The evidence is re-checked here: a discharge for an unrelated
    /// proposition (even a valid checked theorem) is refused with
    /// [`DefectRefusal::RangeEvidenceMismatch`] (T11.25.3).
    pub fn eliminate_overflow(
        &self,
        channel: &OverflowChannel,
        evidence: RangeEvidence,
    ) -> Result<(Transition, OverflowElimination), DefectRefusal> {
        let condition = evidence.condition().clone();
        if condition.exponent != channel.weight() {
            return Err(DefectRefusal::OverflowWeightMismatch {
                expected: channel.weight(),
                found: condition.exponent,
            });
        }
        let overflow = Quantity::Overflow(channel.clone());
        if !evidence.is_checked() {
            return Ok((
                self.clone(),
                OverflowElimination::Survives {
                    channel: channel.clone(),
                    condition,
                },
            ));
        }
        let theorem = evidence.checked_discharge()?.evidence().clone();
        let coefficient = self
            .relation
            .coefficient(&overflow)
            .cloned()
            .ok_or_else(|| DefectRefusal::ChannelAbsent {
                channel: channel.clone(),
            })?;
        let mut relation = self.relation.clone();
        relation.add_term(overflow, coefficient.neg());
        let transition = Transition::new(relation, self.outputs.clone())?;
        Ok((
            transition,
            OverflowElimination::Eliminated {
                channel: channel.clone(),
                condition,
                theorem,
            },
        ))
    }
}

/// A candidate correction quantity `G_j` and its defect `D_T G_j`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Correction {
    /// Where the candidate came from (a typed label, e.g. the overflow edge).
    pub source: String,
    /// The correction expression `G_j`.
    pub expression: LinearEquation,
    /// `D_T G_j`.
    pub defect: LinearEquation,
}

impl Correction {
    /// Offer `expression` as a correction, computing its defect under `transition`.
    pub fn of(
        transition: &Transition,
        source: impl Into<String>,
        expression: LinearEquation,
    ) -> Result<Correction, DefectRefusal> {
        let defect = transition.defect(&expression)?;
        Ok(Correction {
            source: source.into(),
            expression,
            defect,
        })
    }
}

/// The certificate of a derivation step (T11.23.4): the candidate, its defect,
/// the offered corrections, the exact coefficients, and the corrected invariant.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CorrectionCertificate {
    pub candidate: LinearEquation,
    pub defect: LinearEquation,
    pub offered: Vec<Correction>,
    pub coefficients: Vec<BasePoly>,
    pub correction: LinearEquation,
    pub invariant: LinearEquation,
    pub residual: LinearEquation,
}

impl CorrectionCertificate {
    /// The corrections actually used (nonzero coefficient), with their λ.
    pub fn chosen(&self) -> Vec<(&Correction, &BasePoly)> {
        self.offered
            .iter()
            .zip(&self.coefficients)
            .filter(|(_, coefficient)| !coefficient.is_zero())
            .collect()
    }

    /// `true` when the corrected invariant has zero defect.
    pub fn is_conserved(&self) -> bool {
        self.residual.is_zero()
    }

    /// Replay the certificate from its own data.
    pub fn check(&self, transition: &Transition) -> Result<(), DefectRefusal> {
        let defect = transition.defect(&self.candidate)?;
        if !defect.same_as(&self.defect) {
            return Err(DefectRefusal::ResidualNotZero { defect });
        }
        let mut combined = LinearEquation::zero();
        for (correction, coefficient) in self.offered.iter().zip(&self.coefficients) {
            combined = combined.add(&correction.defect.scale(coefficient));
        }
        if !combined.same_as(&self.defect) {
            return Err(DefectRefusal::ResidualNotZero { defect: combined });
        }
        let mut expected = LinearEquation::zero();
        for (correction, coefficient) in self.offered.iter().zip(&self.coefficients) {
            expected = expected.add(&correction.expression.scale(coefficient));
        }
        if !expected.same_as(&self.correction) {
            return Err(DefectRefusal::ResidualNotZero { defect: expected });
        }
        let invariant = self
            .candidate
            .add(&self.correction.scale(&BasePoly::constant(-1)));
        if !invariant.same_as(&self.invariant) {
            return Err(DefectRefusal::ResidualNotZero {
                defect: self.invariant.clone(),
            });
        }
        let residual = transition.defect(&self.invariant)?;
        if !residual.is_zero() {
            return Err(DefectRefusal::ResidualNotZero { defect: residual });
        }
        Ok(())
    }
}

/// Solve `target = Σ_j λ_j column_j` exactly over `Z[B]` by triangular
/// back-substitution: each correction is used at a quantity that no other
/// unused correction touches, so every division is exact or the system is
/// refused.  The natural basis from the dependency graph (the overflow channel
/// and the product contribution) is such a triangular basis.
fn solve_correction(
    target: &LinearEquation,
    columns: &[LinearEquation],
) -> Result<Vec<BasePoly>, DefectRefusal> {
    let mut lambda = vec![BasePoly::zero(); columns.len()];
    let mut used = vec![false; columns.len()];
    let mut remaining = target.clone();
    loop {
        if remaining.is_zero() {
            break;
        }
        let mut progress = false;
        'candidate: for j in 0..columns.len() {
            if used[j] {
                continue;
            }
            for (quantity, coefficient) in columns[j].quantity_terms() {
                if coefficient.is_zero() {
                    continue;
                }
                let shared = (0..columns.len())
                    .any(|k| k != j && !used[k] && columns[k].coefficient(quantity).is_some());
                if shared {
                    continue;
                }
                let residual = remaining.coefficient(quantity).cloned().unwrap_or_default();
                if residual.is_zero() {
                    continue;
                }
                if let Some(factor) = residual.div_exact_poly(coefficient) {
                    lambda[j] = factor.clone();
                    used[j] = true;
                    remaining = remaining.add(&columns[j].scale(&factor.neg()));
                    progress = true;
                    break 'candidate;
                }
            }
        }
        if !progress {
            return Err(DefectRefusal::NotExactlySolvable {
                detail: format!(
                    "the residual `{}` has no triangular exact match among {} correction defect(s)",
                    remaining.render_with(Base::Symbol, &[]),
                    columns.len()
                ),
            });
        }
    }
    let mut combined = LinearEquation::zero();
    for (j, column) in columns.iter().enumerate() {
        combined = combined.add(&column.scale(&lambda[j]));
    }
    if !combined.same_as(target) {
        return Err(DefectRefusal::NotExactlySolvable {
            detail: "the solved coefficients do not reproduce the defect".to_string(),
        });
    }
    Ok(lambda)
}

// ---------------------------------------------------------------------------
// The split defect operator and discovery from primitive facts
// (T11.25.1, T11.25.2, T11.25.6)
// ---------------------------------------------------------------------------
//
// `Transition::defect` fuses two operations: it substitutes the post-state
// outputs (the literal two-state difference) and reduces the result modulo the
// certified facts.  They are separated here.
//
//   * `transition_difference(F, T)` is the literal `F(s') - F(s)`.  It keeps
//     both state versions and performs no reduction.
//   * `reduce_residual(D, facts)` eliminates the facts' defined quantities
//     (the post-state outputs first, then the intermediates) exactly in `Z[B]`,
//     leaving a residual over the channels the facts do not determine.
//
// The discovery path starts from *primitive per-instruction facts only* -- each
// equation is one instruction's semantic relation and carries its overflow/CF
// effect.  Reducing the naive invariant against those facts leaves the
// unresolvable channel with its positional weight; the solver then *selects*
// that channel as the correction.  No constructor inserts a corrected relation:
// the overflow quantity is a carry variable that already occurs in the primitive
// facts, not a channel supplied by the caller.

/// A state expression `F`: a linear form over typed quantities.  `F(state)`
/// substitutes the state's version; nothing here decides pre or post.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StateExpression {
    relation: LinearEquation,
}

impl StateExpression {
    pub fn new(relation: LinearEquation) -> StateExpression {
        StateExpression { relation }
    }

    pub fn relation(&self) -> &LinearEquation {
        &self.relation
    }
}

/// A semantic transition `T`: its certified relation between the pre- and the
/// post-state, plus the post-state outputs it solves for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SemanticTransition {
    relation: LinearEquation,
    outputs: Vec<Quantity>,
}

impl SemanticTransition {
    pub fn new(
        relation: LinearEquation,
        outputs: Vec<Quantity>,
    ) -> Result<SemanticTransition, DefectRefusal> {
        if outputs.is_empty() {
            return Err(DefectRefusal::NoOutputs);
        }
        for quantity in &outputs {
            if relation.coefficient(quantity).is_none() {
                return Err(DefectRefusal::OutputAbsent {
                    quantity: quantity.clone(),
                });
            }
        }
        Ok(SemanticTransition { relation, outputs })
    }

    pub fn relation(&self) -> &LinearEquation {
        &self.relation
    }

    pub fn outputs(&self) -> &[Quantity] {
        &self.outputs
    }
}

/// The literal `F(s') - F(s)`, with both state versions kept and no reduction.
///
/// `expression()` is the combined two-state form.  `post()` is `F(s')` and
/// `pre()` is `F(s)`; they are empty when the expression was stated directly in
/// two-state form with [`TwoStateExpression::from_relation`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TwoStateExpression {
    expression: LinearEquation,
    post: LinearEquation,
    pre: LinearEquation,
    outputs: Vec<Quantity>,
}

impl TwoStateExpression {
    /// Wrap a relation that is already stated over two state versions (the naive
    /// invariant `A' - A - x*y`) without inventing a substitution.
    pub fn from_relation(relation: LinearEquation) -> TwoStateExpression {
        TwoStateExpression {
            expression: relation,
            post: LinearEquation::zero(),
            pre: LinearEquation::zero(),
            outputs: Vec::new(),
        }
    }

    /// The combined two-state form.
    pub fn expression(&self) -> &LinearEquation {
        &self.expression
    }

    /// `F(s')` alone (empty for a directly stated two-state relation).
    pub fn post(&self) -> &LinearEquation {
        &self.post
    }

    /// `F(s)` alone (empty for a directly stated two-state relation).
    pub fn pre(&self) -> &LinearEquation {
        &self.pre
    }

    /// The transition outputs this expression was taken with respect to.
    pub fn outputs(&self) -> &[Quantity] {
        &self.outputs
    }

    pub fn is_zero(&self) -> bool {
        self.expression.is_zero()
    }

    /// Whether the unreduced form still names both a `@0` and a `@1` value.
    pub fn retains_state_versions(&self) -> bool {
        let mut pre = false;
        let mut post = false;
        for (quantity, _) in self.expression.quantity_terms() {
            if let Quantity::Value(ValueTerm::Name(name)) = quantity {
                match split_version(name) {
                    Some((_, 0)) => pre = true,
                    Some((_, 1)) => post = true,
                    _ => {}
                }
            }
        }
        pre && post
    }

    /// Whether any *state-valued* term (a versioned `Quantity::Value`) survives.
    pub fn mentions_state_version(&self) -> bool {
        self.expression.quantity_terms().any(|(quantity, _)| {
            matches!(
                quantity,
                Quantity::Value(ValueTerm::Name(name)) if split_version(name).is_some()
            )
        })
    }
}

/// Where a certified fact came from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FactOrigin {
    /// One instruction's semantic relation for the slice, e.g. `adc`, `sbc`, `mul`.
    Instruction { mnemonic: String },
    /// Any other certified fact (a composition, a simplified identity).
    Derived,
}

/// One certified equation `relation = 0` and, optionally, the quantity it
/// defines.  A fact with `defines = Some(pivot)` may be substituted during
/// [`reduce_residual`]; the admitted triangular systems give each pivot a unit
/// coefficient, so the substitution is exact in `Z[B]` without division.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CertifiedFact {
    pub origin: FactOrigin,
    pub relation: LinearEquation,
    pub defines: Option<Quantity>,
}

/// A set of certified facts used to reduce a two-state expression.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CertifiedFactSet {
    facts: Vec<CertifiedFact>,
}

impl CertifiedFactSet {
    /// Admit a fact set only when every pivot has a unit coefficient, which is
    /// the restricted triangular class this operator covers.
    pub fn new(facts: Vec<CertifiedFact>) -> Result<CertifiedFactSet, DefectRefusal> {
        for fact in &facts {
            if let Some(pivot) = &fact.defines {
                let coefficient = fact.relation.coefficient(pivot).ok_or_else(|| {
                    DefectRefusal::FactSetRefused {
                        detail: format!(
                            "the fact defines {} but does not mention it",
                            pivot.render()
                        ),
                    }
                })?;
                if !is_unit(coefficient) {
                    return Err(DefectRefusal::FactSetRefused {
                        detail: format!(
                            "the pivot {} does not have a unit coefficient (the admitted triangular system requires unit pivots)",
                            pivot.render()
                        ),
                    });
                }
            }
        }
        Ok(CertifiedFactSet { facts })
    }

    pub fn facts(&self) -> &[CertifiedFact] {
        &self.facts
    }

    pub fn len(&self) -> usize {
        self.facts.len()
    }

    pub fn is_empty(&self) -> bool {
        self.facts.is_empty()
    }

    /// True when every fact is one instruction's semantic relation.
    pub fn all_instruction_relations(&self) -> bool {
        self.facts
            .iter()
            .all(|fact| matches!(fact.origin, FactOrigin::Instruction { .. }))
    }

    /// The quantities the facts solve for.
    pub fn pivots(&self) -> Vec<Quantity> {
        self.facts
            .iter()
            .filter_map(|fact| fact.defines.clone())
            .collect()
    }

    /// The quantities the facts mention but do not determine: the candidate
    /// correction directions.
    pub fn undetermined_quantities(&self) -> Vec<Quantity> {
        let pivots: BTreeSet<Quantity> = self.pivots().into_iter().collect();
        let mut seen: BTreeSet<Quantity> = BTreeSet::new();
        for fact in &self.facts {
            for (quantity, coefficient) in fact.relation.quantity_terms() {
                if !coefficient.is_zero() && !pivots.contains(quantity) {
                    seen.insert(quantity.clone());
                }
            }
        }
        seen.into_iter().collect()
    }
}

/// The reduced residual `D = F` modulo the certified facts, canonical.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AlgebraicResidual {
    relation: LinearEquation,
}

impl AlgebraicResidual {
    pub fn relation(&self) -> &LinearEquation {
        &self.relation
    }

    pub fn is_zero(&self) -> bool {
        self.relation.is_zero()
    }

    /// The undetermined directions of the residual (its support).
    pub fn free_quantities(&self) -> Vec<Quantity> {
        self.relation
            .quantity_terms()
            .map(|(quantity, _)| quantity.clone())
            .collect()
    }

    /// Whether any versioned state value (`@0`/`@1`) survives in the residual.
    pub fn mentions_state_version(&self) -> bool {
        self.relation.quantity_terms().any(|(quantity, _)| {
            matches!(
                quantity,
                Quantity::Value(ValueTerm::Name(name)) if split_version(name).is_some()
            )
        })
    }

    /// Request an obstruction witness explaining why this reduced residual is
    /// not a QQ-linear consequence of `facts` (T11.105.4).
    ///
    /// This is the production residual-analysis entry point for the
    /// certificate obstruction API: it converts the fact set and residual to
    /// [`LinearForm`]s when they lie in the rational linear fragment (degree-1
    /// monomials, integer-constant coefficients) and refuses with
    /// [`ObstructionRefusal::OutsideLinearFragment`] otherwise.  `Ok(None)`
    /// means the residual is in the linear span; `Ok(Some(_))` carries the
    /// exact witness `A v = 0`, `e^T v != 0` and its deterministic class.
    pub fn obstruction(
        &self,
        facts: &CertifiedFactSet,
        context: &ObstructionContext,
        budgets: &Budgets,
    ) -> Result<Option<Obstruction>, ObstructionRefusal> {
        obstruction_for_residual(facts, self, context, budgets)
    }

    /// Discover the minimal set of new certified relationships that would make
    /// this residual a QQ-linear consequence of `facts` (T11.102.8 /
    /// T11.101.13).
    ///
    /// This is the residual-driven constraint-discovery bridge: it converts the
    /// fact set and residual to [`LinearForm`]s via
    /// [`linear_form_of_relation`] and calls the exact linear API.  Outside the
    /// rational linear fragment it refuses with
    /// [`ObstructionRefusal::OutsideLinearFragment`]; a budget stop propagates
    /// as [`ObstructionRefusal::Budget`].  `Ok(None)` means the residual is
    /// already in span; otherwise the result carries the exact obstruction and
    /// an inclusion-minimal set of unit relationships `atom = 0`.
    pub fn required_relationships(
        &self,
        facts: &CertifiedFactSet,
        context: &ObstructionContext,
        budgets: &Budgets,
    ) -> Result<Option<RequiredRelationships>, ObstructionRefusal> {
        required_relationships_for_residual(facts, self, context, budgets)
    }

    /// Discover typed relationships from `candidates` that make this residual
    /// a QQ-linear consequence of `facts`, verifying every candidate exactly
    /// against the supplied [`MachineSemantics`] before adoption (T11.111.2).
    ///
    /// Outside the rational linear fragment this refuses with
    /// [`ObstructionRefusal::OutsideLinearFragment`].  Candidate classes outside
    /// the linear fragment are recorded with typed refusals rather than being
    /// linearised.  Existing [`AlgebraicResidual::required_relationships`]
    /// behaviour is unchanged.
    pub fn discover_relationships(
        &self,
        facts: &CertifiedFactSet,
        candidates: &[RelationshipCandidate],
        semantics: &MachineSemantics,
        context: &ObstructionContext,
        budgets: &Budgets,
    ) -> Result<Option<DiscoveredRelationships>, ObstructionRefusal> {
        discover_relationships_for_residual(facts, self, candidates, semantics, context, budgets)
    }

    /// Discover typed relationships using candidates generated from the
    /// admissible semantics facts (T11.118.19).
    pub fn discover_relationships_from_semantics(
        &self,
        facts: &CertifiedFactSet,
        semantics: &MachineSemantics,
        context: &ObstructionContext,
        budgets: &Budgets,
    ) -> Result<Option<DiscoveredRelationships>, ObstructionRefusal> {
        discover_relationships_from_semantics_for_residual(facts, self, semantics, context, budgets)
    }
}

/// Convert a defect-module [`LinearEquation`] into a [`LinearForm`] over QQ.
///
/// The rational linear-certificate fragment contains only degree-1 monomials
/// with integer-constant coefficients (`Z`).  A polynomial `Z[B]` coefficient
/// (for example a carry weighted by `B`) or a degree >= 2 monomial is genuinely
/// outside that fragment; this conversion refuses with
/// [`ObstructionRefusal::OutsideLinearFragment`] instead of dropping the weight
/// or linearising silently (T11.105.4).  Distinct quantities that render to the
/// same atom name are also refused rather than merged.
pub fn linear_form_of_relation(
    relation: &LinearEquation,
) -> Result<LinearForm, ObstructionRefusal> {
    let mut form = LinearForm::zero();
    let mut seen: BTreeMap<String, Quantity> = BTreeMap::new();
    for (monomial, coefficient) in relation.terms() {
        let Some(quantity) = monomial.as_quantity() else {
            return Err(ObstructionRefusal::OutsideLinearFragment {
                detail: format!(
                    "monomial `{}` has degree {}; only degree-1 monomials are in the rational linear fragment",
                    monomial.render(),
                    monomial.degree(),
                ),
            });
        };
        let Some(constant) = coefficient.as_constant() else {
            return Err(ObstructionRefusal::OutsideLinearFragment {
                detail: format!(
                    "the coefficient of `{}` is `{}`, not an integer constant; the linear certificate fragment has rational coefficients without `B` dependence",
                    quantity.render(),
                    coefficient.render(Base::Symbol),
                ),
            });
        };
        let atom = quantity.render();
        if let Some(previous) = seen.get(&atom) {
            if previous != quantity {
                return Err(ObstructionRefusal::OutsideLinearFragment {
                    detail: format!("distinct quantities render to the same atom name `{atom}`"),
                });
            }
        } else {
            seen.insert(atom.clone(), quantity.clone());
        }
        if !constant.is_zero() {
            form.atom(&atom, Fraction::from_exact_int(constant));
        }
    }
    Ok(form)
}

/// Request a linear obstruction witness for raw [`LinearEquation`]s.
///
/// Refuses with [`ObstructionRefusal::OutsideLinearFragment`] when any fact or
/// the target is outside the QQ linear fragment (see
/// [`linear_form_of_relation`]), and with [`ObstructionRefusal::Budget`] when a
/// budget stops the search.
pub fn obstruction_for_linear_equations(
    facts: &[LinearEquation],
    target: &LinearEquation,
    context: &ObstructionContext,
    budgets: &Budgets,
) -> Result<Option<Obstruction>, ObstructionRefusal> {
    let forms: Vec<LinearForm> = facts
        .iter()
        .map(linear_form_of_relation)
        .collect::<Result<_, _>>()?;
    let target_form = linear_form_of_relation(target)?;
    find_obstruction_with_budgets(&forms, &target_form, context, budgets)
}

/// Request a linear obstruction witness for a certified fact set and a target
/// equation (the residual-analysis bridge).
pub fn obstruction_for_fact_set(
    facts: &CertifiedFactSet,
    target: &LinearEquation,
    context: &ObstructionContext,
    budgets: &Budgets,
) -> Result<Option<Obstruction>, ObstructionRefusal> {
    let forms: Vec<LinearForm> = facts
        .facts()
        .iter()
        .map(|fact| linear_form_of_relation(&fact.relation))
        .collect::<Result<_, _>>()?;
    let target_form = linear_form_of_relation(target)?;
    find_obstruction_with_budgets(&forms, &target_form, context, budgets)
}

/// Request an obstruction witness for an [`AlgebraicResidual`] against the
/// certified fact set that produced it (T11.105.4).
pub fn obstruction_for_residual(
    facts: &CertifiedFactSet,
    residual: &AlgebraicResidual,
    context: &ObstructionContext,
    budgets: &Budgets,
) -> Result<Option<Obstruction>, ObstructionRefusal> {
    obstruction_for_fact_set(facts, residual.relation(), context, budgets)
}

/// Request the minimal set of new certified relationships that would make
/// `target` a QQ-linear consequence of `facts` (T11.102.8).
///
/// Refuses with [`ObstructionRefusal::OutsideLinearFragment`] when any fact or
/// the target is outside the rational linear fragment (see
/// [`linear_form_of_relation`]), and with [`ObstructionRefusal::Budget`] when a
/// budget stops the search.
pub fn required_relationships_for_fact_set(
    facts: &CertifiedFactSet,
    target: &LinearEquation,
    context: &ObstructionContext,
    budgets: &Budgets,
) -> Result<Option<RequiredRelationships>, ObstructionRefusal> {
    let forms: Vec<LinearForm> = facts
        .facts()
        .iter()
        .map(|fact| linear_form_of_relation(&fact.relation))
        .collect::<Result<_, _>>()?;
    let target_form = linear_form_of_relation(target)?;
    required_relationships_with_context_and_budgets(&forms, &target_form, context, budgets)
}

/// Request the minimal set of new certified relationships for an
/// [`AlgebraicResidual`] against the certified fact set that produced it
/// (T11.102.8 / T11.101.13).
pub fn required_relationships_for_residual(
    facts: &CertifiedFactSet,
    residual: &AlgebraicResidual,
    context: &ObstructionContext,
    budgets: &Budgets,
) -> Result<Option<RequiredRelationships>, ObstructionRefusal> {
    required_relationships_for_fact_set(facts, residual.relation(), context, budgets)
}

/// Request typed obstruction-directed relationship discovery for a target
/// equation against a certified fact set (T11.111.2).
///
/// Refuses with [`ObstructionRefusal::OutsideLinearFragment`] when any fact or
/// the target is outside the rational linear fragment, and propagates budget
/// stops as [`ObstructionRefusal::Budget`].  Candidates are verified exactly
/// against `semantics` before adoption; non-adopted candidates carry typed
/// refusal or not-selected records.
pub fn discover_relationships_for_fact_set(
    facts: &CertifiedFactSet,
    target: &LinearEquation,
    candidates: &[RelationshipCandidate],
    semantics: &MachineSemantics,
    context: &ObstructionContext,
    budgets: &Budgets,
) -> Result<Option<DiscoveredRelationships>, ObstructionRefusal> {
    let forms: Vec<LinearForm> = facts
        .facts()
        .iter()
        .map(|fact| linear_form_of_relation(&fact.relation))
        .collect::<Result<_, _>>()?;
    let target_form = linear_form_of_relation(target)?;
    discover_relationships_with_candidates(
        &forms,
        &target_form,
        candidates,
        semantics,
        context,
        budgets,
    )
}

/// Request typed obstruction-directed relationship discovery for an
/// [`AlgebraicResidual`] against the certified fact set that produced it
/// (T11.111.2).
pub fn discover_relationships_for_residual(
    facts: &CertifiedFactSet,
    residual: &AlgebraicResidual,
    candidates: &[RelationshipCandidate],
    semantics: &MachineSemantics,
    context: &ObstructionContext,
    budgets: &Budgets,
) -> Result<Option<DiscoveredRelationships>, ObstructionRefusal> {
    discover_relationships_for_fact_set(
        facts,
        residual.relation(),
        candidates,
        semantics,
        context,
        budgets,
    )
}

/// Request typed obstruction-directed relationship discovery for a target
/// equation using candidates generated from the admissible semantics facts
/// (T11.118.19).
pub fn discover_relationships_from_semantics_for_fact_set(
    facts: &CertifiedFactSet,
    target: &LinearEquation,
    semantics: &MachineSemantics,
    context: &ObstructionContext,
    budgets: &Budgets,
) -> Result<Option<DiscoveredRelationships>, ObstructionRefusal> {
    let forms: Vec<LinearForm> = facts
        .facts()
        .iter()
        .map(|fact| linear_form_of_relation(&fact.relation))
        .collect::<Result<_, _>>()?;
    let target_form = linear_form_of_relation(target)?;
    crate::tools::arith_derive::relationship_discovery::discover_relationships_from_semantics(
        &forms,
        &target_form,
        semantics,
        context,
        budgets,
    )
}

/// Request typed obstruction-directed relationship discovery for an
/// [`AlgebraicResidual`] using candidates generated from the admissible
/// semantics facts (T11.118.19).
pub fn discover_relationships_from_semantics_for_residual(
    facts: &CertifiedFactSet,
    residual: &AlgebraicResidual,
    semantics: &MachineSemantics,
    context: &ObstructionContext,
    budgets: &Budgets,
) -> Result<Option<DiscoveredRelationships>, ObstructionRefusal> {
    discover_relationships_from_semantics_for_fact_set(
        facts,
        residual.relation(),
        semantics,
        context,
        budgets,
    )
}

/// The literal `F(s') - F(s)` of `invariant` under `transition`: rename the
/// `@0` state values to `@1`, subtract the original, keep everything else.  No
/// output substitution and no reduction happen here (T11.25.2).
pub fn transition_difference(
    invariant: &StateExpression,
    transition: &SemanticTransition,
) -> TwoStateExpression {
    let pre = invariant.relation().clone();
    let post = bump_state(invariant.relation(), 0, 1);
    let expression = post.add(&pre.scale(&BasePoly::constant(-1)));
    TwoStateExpression {
        expression,
        post,
        pre,
        outputs: transition.outputs().to_vec(),
    }
}

/// Reduce a two-state expression modulo the certified facts (T11.25.2).
///
/// Each fact `c*pivot + rest = 0` with a unit `c` is used to substitute
/// `pivot = -rest/c`; the substitution repeats to a fixed point so a pivot
/// introduced by an earlier fact is itself eliminated.  Unit pivots keep the
/// operation exact and total on the admitted triangular systems.
pub fn reduce_residual(
    expression: &TwoStateExpression,
    facts: &CertifiedFactSet,
) -> AlgebraicResidual {
    let mut residual = expression.expression().clone();
    let mut changed = true;
    let mut guard = 0usize;
    let limit = facts.len() * facts.len() + facts.len() + 1;
    while changed && guard < limit {
        changed = false;
        guard += 1;
        for fact in facts.facts() {
            let Some(pivot) = &fact.defines else { continue };
            let Some(pivot_coefficient) = fact.relation.coefficient(pivot).cloned() else {
                continue;
            };
            if !residual.mentions(pivot) {
                continue;
            }
            // fact = c*pivot + rest = 0, so pivot = -rest/c.  A unit c inverts to
            // itself, hence -1/c = -c.  The substitution distributes inside a
            // monomial, so a residual term `W*pivot` becomes `W*solution`.
            let mut rest = fact.relation.clone();
            rest.add_term(pivot.clone(), pivot_coefficient.neg());
            let solution = rest.scale(&pivot_coefficient.neg());
            let next = residual.substitute(pivot, &solution);
            if !next.same_as(&residual) {
                residual = next;
                changed = true;
            }
        }
    }
    AlgebraicResidual { relation: residual }
}

/// A correction channel `G_j` offered to the solver and its defect `D_T G_j`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CorrectionChannel {
    /// The correction expression `G_j` (for discovery, the free quantity itself).
    pub quantity: Quantity,
    /// `D_T G_j`.
    pub defect: LinearEquation,
}

/// The solver's classification of `M lambda = d` over `Z[B]` (T11.25.6).
///
/// `NoCorrection` when the defect is not in the image of `M` (including a
/// coefficient that does not divide exactly: a non-exact solution is refused,
/// never rounded).  `NonUnique` when an exact solution exists but `ker M` is not
/// `{0}`; `free` names the shared directions.  `Discovered` otherwise, with the
/// selected channels and their exact coefficients.
///
/// **Restricted completeness.**  This decides exact solvability only for the
/// admitted triangular systems: a correction basis whose defect columns each own
/// a pivot quantity in `Z[B]` with a unit coefficient.  It does *not* decide the
/// general completeness question, and it does **not** claim that every residual
/// is correctable.  A residual outside `im M` (`NoCorrection`) leaves the basis
/// to be expanded: which channels to add, and whether a finite complete basis
/// exists for the admitted transitions, is the open basis-expansion question.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CorrectionOutcome {
    NoCorrection,
    NonUnique {
        free: Vec<Quantity>,
    },
    Discovered {
        coefficients: Vec<BasePoly>,
        corrections: Vec<Quantity>,
    },
}

/// Solve `d = sum_j lambda_j * defect_j` exactly over `Z[B]` and classify the
/// result (see [`CorrectionOutcome`] for the restricted completeness claim).
pub fn solve_correction_channels(
    target: &LinearEquation,
    channels: &[CorrectionChannel],
) -> CorrectionOutcome {
    let Some(coefficients) = solve_channels_exact(target, channels) else {
        return CorrectionOutcome::NoCorrection;
    };
    let (_, stuck) = peel_columns(channels);
    if !stuck.is_empty() {
        return CorrectionOutcome::NonUnique {
            free: stuck_quantities(channels, &stuck),
        };
    }
    let mut chosen_coefficients = Vec::new();
    let mut chosen = Vec::new();
    for (channel, coefficient) in channels.iter().zip(&coefficients) {
        if !coefficient.is_zero() {
            chosen_coefficients.push(coefficient.clone());
            chosen.push(channel.quantity.clone());
        }
    }
    CorrectionOutcome::Discovered {
        coefficients: chosen_coefficients,
        corrections: chosen,
    }
}

/// A discovery run, reporting the defect the primitive facts left and the
/// solver's classification.  `invariant` and `residual` are present only when
/// the solver discovered a correction.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CorrectionDiscovery {
    pub defect: LinearEquation,
    pub outcome: CorrectionOutcome,
    pub invariant: Option<LinearEquation>,
    pub residual: Option<LinearEquation>,
}

/// Discover a correction from primitive per-instruction facts (T11.25.1).
///
/// The path takes only the naive invariant `F` and the primitive fact set: there
/// is no parameter for, and no constructor of, a pre-built corrected relation.
/// It reduces `F` modulo the facts to the defect `D_T F`, offers every fact-set
/// quantity the facts do not determine as a correction channel, and lets the
/// solver select the one that matches.  For the `madd` slice this is the top
/// carry `q` with coefficient `-B^3`; the corrected invariant has zero residual.
pub fn discover_primitive_correction(
    naive: &StateExpression,
    facts: &CertifiedFactSet,
) -> Result<CorrectionDiscovery, DefectRefusal> {
    if !facts.all_instruction_relations() {
        return Err(DefectRefusal::FactSetRefused {
            detail: "the discovery path starts from primitive per-instruction facts; \
                     the fact set carries a derived relation"
                .to_string(),
        });
    }
    let defect = reduce_residual(
        &TwoStateExpression::from_relation(naive.relation().clone()),
        facts,
    )
    .relation()
    .clone();
    let channels: Vec<CorrectionChannel> = facts
        .undetermined_quantities()
        .into_iter()
        .map(|quantity| {
            let mut term = LinearEquation::zero();
            term.add_term(quantity.clone(), BasePoly::constant(1));
            let defect = reduce_residual(&TwoStateExpression::from_relation(term), facts)
                .relation()
                .clone();
            CorrectionChannel { quantity, defect }
        })
        .collect();
    let outcome = solve_correction_channels(&defect, &channels);
    match &outcome {
        CorrectionOutcome::Discovered {
            coefficients,
            corrections,
        } => {
            let mut correction = LinearEquation::zero();
            for (quantity, coefficient) in corrections.iter().zip(coefficients) {
                let mut term = LinearEquation::zero();
                term.add_term(quantity.clone(), BasePoly::constant(1));
                correction = correction.add(&term.scale(coefficient));
            }
            let invariant = naive
                .relation()
                .add(&correction.scale(&BasePoly::constant(-1)));
            let residual =
                reduce_residual(&TwoStateExpression::from_relation(invariant.clone()), facts)
                    .relation()
                    .clone();
            Ok(CorrectionDiscovery {
                defect,
                outcome,
                invariant: Some(invariant),
                residual: Some(residual),
            })
        }
        _ => Ok(CorrectionDiscovery {
            defect,
            outcome,
            invariant: None,
            residual: None,
        }),
    }
}

/// A pivot coefficient is a unit when it is the constant `+1` or `-1`.
fn is_unit(coefficient: &BasePoly) -> bool {
    matches!(coefficient.as_constant(), Some(value)
        if value == ExactInt::one() || value == ExactInt::from_i64(-1))
}

/// Exact triangular solve over `Z[B]`: pick the quantity with the fewest provider
/// columns, divide exactly, and subtract.  Returns `None` on a non-exact division
/// or when a residual quantity has no provider.
fn solve_channels_exact(
    target: &LinearEquation,
    channels: &[CorrectionChannel],
) -> Option<Vec<BasePoly>> {
    let mut remaining = target.clone();
    let mut coefficients = vec![BasePoly::zero(); channels.len()];
    let mut used: BTreeSet<Quantity> = BTreeSet::new();
    let mut guard = 0usize;
    let limit = target.terms().len()
        + channels
            .iter()
            .map(|channel| channel.defect.terms().len())
            .sum::<usize>()
        + channels.len()
        + 1;
    while !remaining.is_zero() {
        guard += 1;
        if guard > limit {
            return None;
        }
        let mut best: Option<(usize, usize, Quantity)> = None;
        for (quantity, _) in remaining.quantity_terms() {
            if used.contains(quantity) {
                continue;
            }
            let providers: Vec<usize> = channels
                .iter()
                .enumerate()
                .filter(|(_, channel)| {
                    channel
                        .defect
                        .coefficient(quantity)
                        .map(|coefficient| !coefficient.is_zero())
                        .unwrap_or(false)
                })
                .map(|(index, _)| index)
                .collect();
            if providers.is_empty() {
                continue;
            }
            let count = providers.len();
            let index = providers[0];
            if best
                .as_ref()
                .map(|(fewest, _, _)| count < *fewest)
                .unwrap_or(true)
            {
                best = Some((count, index, quantity.clone()));
            }
        }
        let (_, index, quantity) = best?;
        let pivot = channels[index]
            .defect
            .coefficient(&quantity)
            .cloned()
            .expect("the provider contains the quantity");
        let residual = remaining
            .coefficient(&quantity)
            .cloned()
            .unwrap_or_default();
        let factor = residual.div_exact_poly(&pivot)?;
        coefficients[index] = coefficients[index].add(&factor);
        remaining = remaining.add(&channels[index].defect.scale(&factor.neg()));
        used.insert(quantity);
    }
    let mut combined = LinearEquation::zero();
    for (channel, coefficient) in channels.iter().zip(&coefficients) {
        combined = combined.add(&channel.defect.scale(coefficient));
    }
    if combined.same_as(target) {
        Some(coefficients)
    } else {
        None
    }
}

/// Peel columns that own a quantity unique among the remaining columns.  Returns
/// the peel order and the columns that stayed stuck (the candidate kernel
/// directions).  Success (empty `stuck`) certifies full column rank for the
/// admitted triangular systems.
fn peel_columns(channels: &[CorrectionChannel]) -> (Vec<(usize, Quantity)>, Vec<usize>) {
    let mut remaining: BTreeSet<usize> = (0..channels.len()).collect();
    let mut order = Vec::new();
    loop {
        let mut provider_counts: BTreeMap<Quantity, Vec<usize>> = BTreeMap::new();
        for &index in &remaining {
            for (quantity, coefficient) in channels[index].defect.quantity_terms() {
                if coefficient.is_zero() {
                    continue;
                }
                provider_counts
                    .entry(quantity.clone())
                    .or_default()
                    .push(index);
            }
        }
        let found = provider_counts
            .into_iter()
            .find(|(_, providers)| providers.len() == 1)
            .map(|(quantity, providers)| (providers[0], quantity));
        let Some((index, quantity)) = found else {
            break;
        };
        order.push((index, quantity));
        remaining.remove(&index);
    }
    (order, remaining.into_iter().collect())
}

/// The shared quantities of a set of stuck columns, reported as free directions.
fn stuck_quantities(channels: &[CorrectionChannel], stuck: &[usize]) -> Vec<Quantity> {
    let mut free: BTreeSet<Quantity> = BTreeSet::new();
    for &index in stuck {
        for (quantity, coefficient) in channels[index].defect.quantity_terms() {
            if !coefficient.is_zero() {
                free.insert(quantity.clone());
            }
        }
    }
    free.into_iter().collect()
}

/// A positional accumulator window: the entry and exit words with their `B`
/// weights, the per-step contribution, and the overflow channel past the top
/// word.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AccumulatorWindow {
    pub post: Vec<(BasePoly, Quantity)>,
    pub pre: Vec<(BasePoly, Quantity)>,
    pub contribution: Quantity,
    pub overflow: OverflowChannel,
}

impl AccumulatorWindow {
    /// Recover the window from a per-iteration recurrence of the shape
    /// `A' - A - contribution = 0` (`@0` entry, `@1` exit, contiguous positional
    /// weights `B^0..B^d`).  Anything else is refused, not guessed.
    pub fn from_recurrence(relation: &LinearEquation) -> Result<AccumulatorWindow, DefectRefusal> {
        let mut groups: BTreeMap<String, Vec<(usize, BasePoly, Quantity)>> = BTreeMap::new();
        let mut others: Vec<(BasePoly, Quantity)> = Vec::new();
        for (quantity, coefficient) in relation.quantity_terms() {
            match quantity {
                Quantity::Value(ValueTerm::Name(name)) => match split_version(name) {
                    Some((base, version)) => groups.entry(base.to_string()).or_default().push((
                        version,
                        coefficient.clone(),
                        quantity.clone(),
                    )),
                    None => others.push((coefficient.clone(), quantity.clone())),
                },
                _ => others.push((coefficient.clone(), quantity.clone())),
            }
        }
        let mut post: Vec<(BasePoly, Quantity)> = Vec::new();
        let mut pre: Vec<(BasePoly, Quantity)> = Vec::new();
        for (base, mut entries) in groups {
            entries.sort_by_key(|(version, _, _)| *version);
            if entries.len() != 2 || entries[0].0 != 0 || entries[1].0 != 1 {
                return Err(DefectRefusal::UnsupportedShape {
                    detail: format!("`{base}` is not a single `@0`/`@1` front"),
                });
            }
            let before = entries[0].1.clone();
            let after = entries[1].1.clone();
            if !before.add(&after).is_zero() {
                return Err(DefectRefusal::UnsupportedShape {
                    detail: format!("the front `{base}` does not have opposite coefficients"),
                });
            }
            post.push((after, entries[1].2.clone()));
            pre.push((before, entries[0].2.clone()));
        }
        if post.is_empty() {
            return Err(DefectRefusal::UnsupportedShape {
                detail: "the recurrence has no accumulator front".to_string(),
            });
        }
        // The exit weights must be exactly B^0, B^1, ..., B^d.
        let mut degrees: Vec<usize> = Vec::new();
        for (weight, quantity) in &post {
            let Ok(coeffs) = weight.coeffs() else {
                return Err(DefectRefusal::UnsupportedShape {
                    detail: format!(
                        "the weight of {} carries a coefficient parameter",
                        quantity.render()
                    ),
                });
            };
            let nonzero: Vec<usize> = coeffs
                .iter()
                .enumerate()
                .filter(|(_, coefficient)| !coefficient.is_zero())
                .map(|(degree, _)| degree)
                .collect();
            let [degree] = nonzero.as_slice() else {
                return Err(DefectRefusal::UnsupportedShape {
                    detail: format!(
                        "the weight of {} is not a single positional monomial",
                        quantity.render()
                    ),
                });
            };
            if !weight
                .coefficient(*degree)
                .expect("a parameter-free weight has Z[B] coefficients")
                .is_one()
            {
                return Err(DefectRefusal::UnsupportedShape {
                    detail: format!(
                        "the weight of {} is not a unit positional monomial",
                        quantity.render()
                    ),
                });
            }
            degrees.push(*degree);
        }
        degrees.sort_unstable();
        for (index, degree) in degrees.iter().enumerate() {
            if *degree != index {
                return Err(DefectRefusal::UnsupportedShape {
                    detail: "the positional weights are not contiguous from B^0".to_string(),
                });
            }
        }
        let top = *degrees.last().expect("a nonempty window");
        // The top word's carry out.  The x86 `adc r15, 0x0` writes the carry
        // flag, so the composed relation names it explicitly as
        // `B^(top+1) * c_out`.  That is the window's overflow channel, not a
        // contribution: move exactly one such positive carry term out before the
        // single-contribution check.  (The ARM top `adc` does not write the
        // carry, so its relation has no such term.)  The check itself is not
        // relaxed: after removing the declared overflow the relation must still
        // have exactly one negative contribution and no other positives.
        let overflow_degree = top + 1;
        let mut declared_overflow: Option<(BasePoly, Quantity)> = None;
        others.retain(|(coefficient, quantity)| {
            let carry_out = matches!(quantity, Quantity::Carry(_) | Quantity::CarryLabel(_));
            let was_declared = declared_overflow.is_some();
            if !was_declared && carry_out && *coefficient == BasePoly::base_pow(overflow_degree) {
                declared_overflow = Some((coefficient.clone(), quantity.clone()));
                false
            } else {
                true
            }
        });
        // Exactly one contribution, with coefficient -1.
        let contributions: Vec<&(BasePoly, Quantity)> = others
            .iter()
            .filter(|(coefficient, _)| coefficient.leading_sign() < 0)
            .collect();
        let positives: Vec<&(BasePoly, Quantity)> = others
            .iter()
            .filter(|(coefficient, _)| coefficient.leading_sign() > 0)
            .collect();
        if contributions.len() != 1 || !positives.is_empty() {
            return Err(DefectRefusal::UnsupportedShape {
                detail: "the recurrence must have exactly one negative contribution".to_string(),
            });
        }
        let (coefficient, contribution) = contributions[0];
        if !matches!(coefficient.as_constant(), Some(value) if value == ExactInt::from_i64(-1)) {
            return Err(DefectRefusal::UnsupportedShape {
                detail: "the contribution's coefficient is not -1".to_string(),
            });
        }
        let window = AccumulatorWindow {
            post,
            pre,
            contribution: contribution.clone(),
            overflow: OverflowChannel::new("q", overflow_degree),
        };
        // The window must reconstruct the input exactly, allowing only the one
        // declared overflow term to be absent from `naive_relation`.
        let mut named = relation.clone();
        if let Some((coefficient, quantity)) = &declared_overflow {
            named.add_term(quantity.clone(), coefficient.neg());
        }
        if !window.naive_relation().same_as(&named) {
            return Err(DefectRefusal::UnsupportedShape {
                detail: "the recurrence carries terms the window does not name".to_string(),
            });
        }
        Ok(window)
    }

    /// `A' = A + contribution` (the relation that drops the overflow).
    pub fn naive_relation(&self) -> LinearEquation {
        let mut relation = LinearEquation::zero();
        for (weight, quantity) in &self.post {
            relation.add_term(quantity.clone(), weight.clone());
        }
        for (weight, quantity) in &self.pre {
            relation.add_term(quantity.clone(), weight.clone());
        }
        relation.add_term(self.contribution.clone(), BasePoly::constant(-1));
        relation
    }

    /// `A' + B^w*q = A + contribution` (the exact relation).
    pub fn true_relation(&self) -> LinearEquation {
        let mut relation = self.naive_relation();
        relation.add_term(
            Quantity::Overflow(self.overflow.clone()),
            BasePoly::base_pow(self.overflow.weight()),
        );
        relation
    }

    /// The certified transition with the exit words as post-state outputs.
    pub fn transition(&self) -> Result<Transition, DefectRefusal> {
        Transition::new(
            self.true_relation(),
            self.post
                .iter()
                .map(|(_, quantity)| quantity.clone())
                .collect(),
        )
    }

    /// The range obligation that would eliminate the overflow channel:
    /// `A + contribution < B^w`.
    pub fn range_condition(&self) -> RangeCondition {
        let mut lhs = LinearEquation::zero();
        for (weight, quantity) in &self.pre {
            lhs.add_term(quantity.clone(), weight.neg());
        }
        lhs.add_term(self.contribution.clone(), BasePoly::constant(1));
        RangeCondition {
            lhs,
            exponent: self.overflow.weight(),
        }
    }

    /// Render the accumulator `A = Σ_k B^k * word_k` in the exit state.
    pub fn render_accumulator(&self, base: Base) -> String {
        self.post
            .iter()
            .map(|(weight, quantity)| render_weighted(weight, quantity, base))
            .collect::<Vec<_>>()
            .join(" + ")
    }
}

/// A range condition `lhs < B^exponent` that would let an overflow channel be
/// eliminated.  It is a *statement*; whether it is discharged is carried by
/// [`RangeEvidence`], not by this struct.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RangeCondition {
    pub lhs: LinearEquation,
    pub exponent: usize,
}

impl RangeCondition {
    pub fn render_with(&self, base: Base) -> String {
        let lhs = self
            .lhs
            .quantity_terms()
            .map(|(quantity, coefficient)| render_weighted(coefficient, quantity, base))
            .collect::<Vec<_>>()
            .join(" + ");
        format!("{lhs} < {}", BasePoly::base_pow(self.exponent).render(base))
    }

    /// The canonical typed formal statement of the range proposition.  It is
    /// the normal form of `lhs < B^exponent`: the left-hand side is reduced to
    /// a typed map and the terms are ordered by [`Quantity`]'s total order, so
    /// insertion order cannot change the proposition.
    pub fn formal_proposition(&self) -> FormalProposition {
        FormalProposition::RangeWithin {
            lhs: self.lhs.canonical(),
            exponent: self.exponent,
        }
    }

    /// The digest of the canonical formal statement.
    pub fn proposition_digest(&self) -> PropositionDigest {
        self.formal_proposition().proposition_digest()
    }

    /// Whether this condition names the same positional weight as `channel`.
    pub fn is_well_formed_for(&self, channel: &OverflowChannel) -> bool {
        self.exponent == channel.weight() && !self.lhs.is_zero()
    }
}

impl PropositionSource for RangeCondition {
    fn formal_proposition(&self) -> FormalProposition {
        RangeCondition::formal_proposition(self)
    }

    fn obligation_id(&self) -> ObligationId {
        ObligationId(format!(
            "range:{}",
            self.formal_proposition().canonical_statement()
        ))
    }
}

/// Evidence for a [`RangeCondition`], using the unified evidence model.
///
/// `Pending` records only the stated condition; `Checked` holds a
/// [`DischargedObligation`] minted over the condition's canonical proposition.
/// Only `Checked` may eliminate an overflow channel, and only when the
/// discharge's proposition digest is exactly the condition's.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RangeEvidence {
    condition: RangeCondition,
    discharge: Option<DischargedObligation>,
}

impl RangeEvidence {
    pub fn pending(condition: RangeCondition) -> RangeEvidence {
        RangeEvidence {
            condition,
            discharge: None,
        }
    }

    /// Discharge the condition with a kernel-checked verdict.  The verdict's
    /// conclusion must be the condition's canonical proposition digest and its
    /// source must bind `context`; otherwise the evidence is refused.
    pub fn checked(
        condition: RangeCondition,
        verdict: &CheckedVerdict,
        context: SemanticContextId,
    ) -> Result<RangeEvidence, ObligationRefusal> {
        let discharge = DischargedObligation::from_checked_verdict(verdict, &condition, context)?;
        Ok(RangeEvidence {
            condition,
            discharge: Some(discharge),
        })
    }

    /// Attach an already-minted discharge, rejecting one whose proposition is
    /// not the condition's.  This is the only way to combine a separately minted
    /// discharge with a condition, and it re-checks the proposition digest.
    pub fn from_discharge(
        condition: RangeCondition,
        discharge: DischargedObligation,
    ) -> Result<RangeEvidence, ObligationRefusal> {
        let expected = condition.proposition_digest();
        if discharge.proposition() != &expected
            || discharge.obligation() != &condition.obligation_id()
        {
            return Err(ObligationRefusal::PropositionMismatch {
                expected: expected.as_str().to_string(),
                found: discharge.proposition().as_str().to_string(),
            });
        }
        Ok(RangeEvidence {
            condition,
            discharge: Some(discharge),
        })
    }

    pub fn condition(&self) -> &RangeCondition {
        &self.condition
    }

    pub fn is_checked(&self) -> bool {
        self.discharge.is_some()
    }

    /// The checked discharge, when present.
    pub fn discharge(&self) -> Option<&DischargedObligation> {
        self.discharge.as_ref()
    }

    /// The checked discharge, refusing evidence whose proposition is not the
    /// condition's canonical proposition.
    fn checked_discharge(&self) -> Result<&DischargedObligation, DefectRefusal> {
        let discharge = self
            .discharge
            .as_ref()
            .ok_or(DefectRefusal::RangeEvidenceMismatch {
                expected: self.condition.proposition_digest().as_str().to_string(),
                found: "pending".to_string(),
            })?;
        let expected = self.condition.proposition_digest();
        if discharge.proposition() != &expected
            || discharge.obligation() != &self.condition.obligation_id()
        {
            return Err(DefectRefusal::RangeEvidenceMismatch {
                expected: expected.as_str().to_string(),
                found: discharge.proposition().as_str().to_string(),
            });
        }
        Ok(discharge)
    }
}

/// What happened to an overflow channel under the available range evidence.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OverflowElimination {
    /// No checked range evidence: the channel survives into the relation.
    Survives {
        channel: OverflowChannel,
        condition: RangeCondition,
    },
    /// The range condition is checked, so `q = 0` and the term is dropped.
    Eliminated {
        channel: OverflowChannel,
        condition: RangeCondition,
        theorem: CheckedTheoremId,
    },
}

impl OverflowElimination {
    pub fn channel(&self) -> &OverflowChannel {
        match self {
            OverflowElimination::Survives { channel, .. }
            | OverflowElimination::Eliminated { channel, .. } => channel,
        }
    }

    pub fn is_eliminated(&self) -> bool {
        matches!(self, OverflowElimination::Eliminated { .. })
    }

    pub fn condition(&self) -> &RangeCondition {
        match self {
            OverflowElimination::Survives { condition, .. }
            | OverflowElimination::Eliminated { condition, .. } => condition,
        }
    }
}

/// The full derivation for a loop accumulator: the per-step window, the naive
/// and exact recurrences, both summations over the decoded bound, the transition,
/// the correction certificate, and the range obligation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OverflowDerivation {
    pub window: AccumulatorWindow,
    pub step_naive: LinearEquation,
    pub step_true: LinearEquation,
    pub summed_naive: Summation,
    pub summed_true: Summation,
    pub transition: Transition,
    pub certificate: CorrectionCertificate,
    pub range: RangeCondition,
}

impl OverflowDerivation {
    /// The defect of the composed (overflow-dropping) relation.
    pub fn defect(&self) -> &LinearEquation {
        &self.certificate.defect
    }

    /// The corrected invariant `I`, with zero defect.
    pub fn invariant(&self) -> &LinearEquation {
        &self.certificate.invariant
    }

    /// The corrections actually used, with their exact coefficients.
    pub fn chosen(&self) -> Vec<(&Correction, &BasePoly)> {
        self.certificate.chosen()
    }

    /// Replay the derivation's correction certificate.
    pub fn check(&self) -> Result<(), DefectRefusal> {
        self.certificate.check(&self.transition)
    }
}

/// Run the defect operator on a per-iteration accumulator recurrence and sum the
/// result over the decoded loop bound (T11.23.4/T11.23.5).
///
/// The naive recurrence `A' = A + contribution` has defect `-B^w*q` under the
/// exact transition; the correction solver selects the overflow channel and
/// forms the exact invariant.  The returned range obligation is *stated*, not
/// proved: callers must supply checked evidence to drop the channel.
pub fn derive_overflow_correction(
    step_exact: &LinearEquation,
    bound: &LoopBound,
) -> Result<OverflowDerivation, DefectRefusal> {
    let window = AccumulatorWindow::from_recurrence(step_exact)?;
    // `from_recurrence` accepts either the naive recurrence or the exact one
    // that additionally names the top carry out.  The summation is taken over
    // the window's naive relation, so the overflow is supplied by the operator
    // rather than already present in the summed step.
    let step_naive = window.naive_relation();
    let step_true = window.true_relation();
    let summed_naive = sum_over_bound(&step_naive, bound).map_err(DefectRefusal::Summation)?;
    let summed_true = sum_over_bound(&step_true, bound).map_err(DefectRefusal::Summation)?;
    let outputs: Vec<Quantity> = window
        .post
        .iter()
        .map(|(_, quantity)| match quantity {
            Quantity::Value(ValueTerm::Name(name)) => match split_version(name) {
                Some((base, _)) => Quantity::value(format!("{base}@{}", bound.extent)),
                None => quantity.clone(),
            },
            _ => quantity.clone(),
        })
        .collect();
    let transition = Transition::new(summed_true.relation.clone(), outputs)?;
    let index = IndexVar::new("k");
    // The summed relations used the conservative region (every read indexed);
    // the offered correction atoms must name exactly the same typed summands.
    let region = RegionWrites::unknown();
    let mut offered = Vec::new();
    for (source, contribution) in [
        ("overflow", Quantity::Overflow(window.overflow.clone())),
        ("contribution", window.contribution.clone()),
    ] {
        let quantity = Quantity::Value(ValueTerm::PartialSum {
            body: Box::new(IndexedExpr::of_quantity(&contribution, &index, &region)),
            bound: bound.extent.clone(),
            outer: None,
        });
        let mut expression = LinearEquation::zero();
        expression.add_term(quantity, BasePoly::constant(1));
        offered.push(Correction::of(&transition, source, expression)?);
    }
    let certificate = transition.correct(&summed_naive.relation, &offered)?;
    certificate.check(&transition)?;
    let range = window.range_condition();
    Ok(OverflowDerivation {
        window,
        step_naive: step_naive.clone(),
        step_true,
        summed_naive,
        summed_true,
        transition,
        certificate,
        range,
    })
}

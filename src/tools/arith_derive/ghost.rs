//! Exponential ghosts and the difference frame (T11.39.1–T11.39.3, T11.39.5).
//!
//! XCII.175's obstruction was a modelling gap, not a missing lemma.  The
//! coefficients of the decoded `madd` relations are constants in `Z[B]`, but the
//! positional weight `B^val X9` has a *symbolic* exponent, and the remainder
//! split `Z = B^i z_i + R` needs a whole-array partition.  This module implements
//! the agreed representation:
//!
//!  * an **exponential ghost** `W = 2 EXP (64 * f(s))` for a coefficient
//!    `B^{f(s)}` whose step `f(s') - f(s) = c` is constant.  For `madd`,
//!    `f = val X9` and `X9' = X9 + 1`, so `W' = B*W`.  The ghost is a function of
//!    a real register, has initial value `1` (at `f = 0`), and contributes to the
//!    invariant — the three T11.36.4 admission facts are recorded, not assumed;
//!  * the destination update as a **difference** `Z' = Z + W*z_new - W*z_old`
//!    over the whole array.  The remainder `R` cancels between the pre- and
//!    post-store forms, so it is never discovered, hand-defined, or needed;
//!  * the **correction generator** rule: a residual monomial `W*q` with `q` a
//!    state atom proposes the generator `W*q`.  The generator is not supplied in
//!    advance; it is read off the residual.
//!
//! The engine is the same exact solver the inverse telescoper uses
//! ([`super::inverse::solve_exact_bounded`]) and the same fixed-point reduction
//! ([`super::defect::reduce_residual`]).  Because [`super::expr::LinearEquation`]
//! keys are monomials, substituting a pivot inside `W*pivot` is exact, which is
//! what makes `D_T (W*C) = B*W*C' - W*C` computable at all.  Nothing here runs
//! the kernel; a `Candidate` is a proposal.

use std::collections::{BTreeMap, BTreeSet};

use super::defect::{reduce_residual, CertifiedFactSet, StateExpression, TwoStateExpression};
use super::expr::{BasePoly, LinearEquation, Monomial, Quantity, ValueTerm};
use super::inverse::{
    solve_exact_bounded, DiscoveryOutcome, ExactResidual, ProofObligation, SearchBudget,
    SolveOutcome,
};

// ---------------------------------------------------------------------------
// The exponential ghost W_f
// ---------------------------------------------------------------------------

/// The three T11.36.4 admission facts a ghost must record.
///
/// A ghost may be introduced only when all three hold: it is *defined from a
/// real register*, it has a *known initial value*, and it *contributes to the
/// invariant*.  Recording them here makes the admission checkable rather than
/// asserted.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GhostAdmission {
    /// The decoded register/array expression the ghost is a function of, e.g.
    /// `x1[x9]` or `val X9 s`.  Empty never occurs: [`ExponentialGhost`] refuses
    /// an obstruction direction with no real atom.
    pub defined_from: String,
    /// The value at `f = 0`, in `Z[B]`.
    pub initial_value: BasePoly,
    /// Whether the ghost contributes to the invariant (it does: it is the weight
    /// of the carried entry).
    pub contributes: bool,
    /// The constant step `c` with `W' = B^c * W`.
    pub step: i64,
}

/// The ghost's initial value at the base case `f(s) = 0`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GhostInitialValue {
    /// The ghost's rendered name.
    pub ghost: String,
    /// The index atom `f` (e.g. `x9`).
    pub index: String,
    /// `2 EXP (64 * 0) = 1`, as an exact polynomial.
    pub value: BasePoly,
}

/// The ghost's contribution to the invariant.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GhostContribution {
    /// The ghost's rendered name.
    pub ghost: String,
    /// Whether it contributes to the specification.
    pub contributes: bool,
    /// Why: it is the positional weight of the carried entry in `W*C`.
    pub reason: String,
}

/// An exponential ghost `W = 2 EXP (64 * f(s))` for a coefficient `B^{f(s)}`.
///
/// It is introduced from an obstruction direction, never from a routine name or a
/// literal: [`ExponentialGhost::from_obstruction`] reads the symbolic index and
/// the real atom out of the missing weighted term.
///
/// The step `c` with `W' = B^c * W` may be negative.  A top-down division loop has
/// the transition `W' = B^{-1} * W`; that is not a polynomial in `B`, but it is the
/// same fact as `W = B * W'`, which is representable in `Z[B]` with a unit
/// coefficient on `W` (see [`ExponentialGhost::step_relation`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExponentialGhost {
    name: String,
    index: String,
    base_bits: u32,
    step: i64,
    defined_from: String,
}

impl ExponentialGhost {
    /// Introduce the ghost for the obstruction direction
    /// `B^{f(s)} * atom` (`2 EXP (64 * f(s)) * atom`), whose index steps by
    /// `step` under the transition.
    ///
    /// Returns `None` when the direction is not a symbolic weighted atom, or when
    /// that atom is empty.
    ///
    /// A negative `step` is admitted: `W' = B^step * W` is not a polynomial in
    /// `B`, but the reciprocal orientation `W = B^{-step} * W'` is, and
    /// [`step_relation`](ExponentialGhost::step_relation) emits that form with a
    /// unit coefficient on `W`.  A top-down division loop needs exactly
    /// `c = -1`, i.e. `W = B * W'`.
    pub fn from_obstruction(direction: &Monomial, step: i64) -> Option<ExponentialGhost> {
        let quantity = direction.as_quantity()?;
        let (index, atom) = match quantity {
            Quantity::Value(ValueTerm::WeightedAtom { weight, atom }) => {
                let atom = Quantity::Value(atom.as_ref().clone()).render();
                (weight.index()?.to_string(), atom)
            }
            _ => return None,
        };
        if atom.is_empty() {
            return None;
        }
        Some(ExponentialGhost {
            name: "W".to_string(),
            index,
            base_bits: super::expr::LIMB_BITS,
            step,
            defined_from: atom,
        })
    }

    /// Introduce a ghost for a memory-index **expression** (`i+j`) rather than a
    /// single loop counter (T11.40.10.1).
    ///
    /// `step` is the constant exponent increment under the inner transition
    /// (`1` for `z[i+j]` as `j` advances).  It must be non-negative so that
    /// `W' = B^step * W` stays in the polynomial `Z[B]` class; a negative step or
    /// an empty expression yields `None`.
    ///
    /// This differs from [`from_obstruction`](ExponentialGhost::from_obstruction),
    /// which admits a negative step in the reciprocal orientation.  A
    /// memory-index *expression* has no decoded two-state pre/post pair to pivot
    /// on: there is no `i+j` state variable whose unit-coefficient update the
    /// reciprocal relation could pin.  Only a counter's decoded unit step gives
    /// that pre/post structure, so an expression keeps the non-negative
    /// requirement.
    pub fn for_index_expression(
        index_expression: impl Into<String>,
        step: i64,
    ) -> Option<ExponentialGhost> {
        if step < 0 {
            return None;
        }
        let index = index_expression.into();
        if index.is_empty() {
            return None;
        }
        Some(ExponentialGhost {
            name: "W".to_string(),
            defined_from: index.clone(),
            index,
            base_bits: super::expr::LIMB_BITS,
            step,
        })
    }

    /// The ghost's rendered name (`W`).
    pub fn name(&self) -> &str {
        &self.name
    }

    /// The index atom `f(s)` (`x9`).
    pub fn index(&self) -> &str {
        &self.index
    }

    /// The limb base exponent (64).
    pub fn base_bits(&self) -> u32 {
        self.base_bits
    }

    /// The constant step `c` with `W' = B^c * W`.
    pub fn step(&self) -> i64 {
        self.step
    }

    /// The ghost quantity `W` in the pre-state.
    pub fn quantity(&self) -> Quantity {
        Quantity::value(self.name.clone())
    }

    /// The ghost quantity `W'` in the post-state.
    pub fn next_quantity(&self) -> Quantity {
        Quantity::value(format!("{}'", self.name))
    }

    /// The variable the step relation pins with a unit coefficient.
    ///
    /// For `step >= 0` the relation `W' - B^step * W = 0` pins the next-state
    /// `W'`; for `step < 0` the reciprocal relation `W - B^{-step} * W' = 0` pins
    /// the pre-state `W`.  The pivot is the quantity that can be defined from the
    /// relation, and its coefficient is `1` in both orientations.
    pub fn defines_quantity(&self) -> Quantity {
        if self.step >= 0 {
            self.next_quantity()
        } else {
            self.quantity()
        }
    }

    /// The ghost step as a linear fact.
    ///
    /// For `step >= 0` this is `W' - B^step * W = 0`.  For `madd` (`c = 1`) that
    /// is `W' = B*W`.
    ///
    /// For `step < 0` it is the reciprocal orientation `W - B^{-step} * W' = 0`,
    /// with a unit coefficient on `W`; for `c = -1` this is `W = B*W'`.  It is
    /// the same fact as `W' = B^c * W`, written so both coefficients stay in
    /// `Z[B]`.
    pub fn step_relation(&self) -> LinearEquation {
        let mut relation = LinearEquation::zero();
        if self.step >= 0 {
            relation.add_term(self.next_quantity(), BasePoly::constant(1));
            relation.add_term(
                self.quantity(),
                BasePoly::base_pow(self.step as usize).neg(),
            );
        } else {
            // Reciprocal orientation: unit pivot on W, -B^{-step} on W'.
            relation.add_term(self.quantity(), BasePoly::constant(1));
            relation.add_term(
                self.next_quantity(),
                BasePoly::base_pow((-self.step) as usize).neg(),
            );
        }
        relation
    }

    /// The T11.36.4 admission evidence: defined from a real register, initial
    /// value `1` (at `f = 0`), contributing.
    pub fn admission(&self) -> GhostAdmission {
        GhostAdmission {
            defined_from: self.defined_from.clone(),
            initial_value: self.initial_value().value,
            contributes: self.contribution().contributes,
            step: self.step,
        }
    }

    /// The initial value at `f(s) = 0`.
    pub fn initial_value(&self) -> GhostInitialValue {
        GhostInitialValue {
            ghost: self.name.clone(),
            index: self.index.clone(),
            value: BasePoly::constant(1),
        }
    }

    /// The contribution fact.
    pub fn contribution(&self) -> GhostContribution {
        GhostContribution {
            ghost: self.name.clone(),
            contributes: true,
            reason: format!(
                "{} is the positional weight 2 EXP (64 * {}) of the carried entry; it occurs in the invariant",
                self.name, self.index
            ),
        }
    }

    /// The recorded definition of the ghost, for the generator justification.
    pub fn expansion(&self) -> String {
        format!(
            "{name} := 2 EXP (64 * val(read {index}))  (a function of the real register {index}; \
             initial value 1 at {index} = 0; {name}' = B^{step} * {name})",
            name = self.name,
            index = self.index,
            step = self.step,
        )
    }
}

// ---------------------------------------------------------------------------
// Which levers the discovery may use (T11.40.9.3)
// ---------------------------------------------------------------------------

/// Which representation levers the residual-directed discovery may use.
///
/// The two levers are independent:
///
/// * `exponential_ghost` — introduce the ghost `W` (`W' = B*W`) and build the
///   frame difference.  When off, a [`FrameSystem`] cannot be built (the frame
///   is defined from the ghost); the no-ghost ablation arm therefore uses the
///   pre-store remainder probe instead (see [`super::ablation`]).
/// * `max_degree` — the largest number of factors a key may carry.  `2` admits
///   the products `W*q`; `1` admits only singleton keys.  A run that needs a key
///   of greater degree reports [`DiscoveryOutcome::Unsupported`]; it never
///   projects the key to a lower degree.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DiscoveryConfig {
    /// Whether the exponential ghost and its frame difference are available.
    pub exponential_ghost: bool,
    /// The maximum number of factors in a linear-equation key.
    pub max_degree: u8,
}

impl DiscoveryConfig {
    /// Both levers on, degree 2.  This is the default and reproduces the
    /// pre-ablation behaviour exactly.
    pub fn full() -> DiscoveryConfig {
        DiscoveryConfig {
            exponential_ghost: true,
            max_degree: 2,
        }
    }

    /// The ablation configuration: `exponential_ghost` as given, and monomial
    /// keys on (`max_degree = 2`) or off (`max_degree = 1`).
    pub fn ablated(exponential_ghost: bool, monomials: bool) -> DiscoveryConfig {
        DiscoveryConfig {
            exponential_ghost,
            max_degree: if monomials { 2 } else { 1 },
        }
    }
}

impl Default for DiscoveryConfig {
    fn default() -> DiscoveryConfig {
        DiscoveryConfig::full()
    }
}

// ---------------------------------------------------------------------------
// One ghost per memory-index expression (T11.40.10.1)
// ---------------------------------------------------------------------------

/// A ghost planned for a distinct **memory-index expression** (`i+j`), not for
/// each loop counter separately.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MemoryIndexGhost {
    /// The index expression the ghost weights, e.g. `i+j`.
    pub index_expression: String,
    /// The ghost `W_{i+j}`.
    pub ghost: ExponentialGhost,
    /// Whether the ghost must be re-derived at each outer step (because the
    /// expression changes when the outer counter advances) instead of carried
    /// as `W' = B*W` across the outer boundary.
    pub resets_at_outer_step: bool,
}

/// Plan one ghost per distinct memory-index *expression*.
///
/// The input is the set of index expressions the loop writes (for a row-wise
/// loop `z[i+j]`, the single expression `i+j`), **not** the set of loop
/// counters.  Each distinct expression becomes exactly one ghost and is never
/// split into its component counters, so the frame degree stays 2 rather than
/// growing to 3 for `i` and `j`.
///
/// A ghost whose expression is not exactly the outer counter must reset at each
/// outer step: the outer counter advances while the inner index restarts, so the
/// exponent does not step by a constant across the outer boundary.  Only the
/// pure outer-counter ghost (`index == outer_counter`) carries across outer
/// steps as `W' = B*W`.
///
/// This is a typed plan and a unit test (T11.40.10.1); it does not assert that
/// `emit` consumes it.
pub fn plan_memory_index_ghosts(indices: &[String], outer_counter: &str) -> Vec<MemoryIndexGhost> {
    let mut seen: BTreeSet<String> = BTreeSet::new();
    let mut plan = Vec::new();
    for index in indices {
        let expression = index.trim();
        if expression.is_empty() || !seen.insert(expression.to_string()) {
            continue;
        }
        let Some(ghost) = ExponentialGhost::for_index_expression(expression, 1) else {
            continue;
        };
        plan.push(MemoryIndexGhost {
            index_expression: expression.to_string(),
            ghost,
            resets_at_outer_step: expression != outer_counter,
        });
    }
    plan
}

// ---------------------------------------------------------------------------
// The frame as a difference
// ---------------------------------------------------------------------------

/// The destination update stated as a **difference** over the whole array:
///
/// ```text
/// Z' = Z + W*z_new - W*z_old
/// ```
///
/// This is the update lemma minus its pre-store form.  The remainder `R` appears
/// on neither side, so it cancels: relation (1) `Z = B^i z_i + R` is never
/// formed, discovered, or hand-defined.  The entries are typed monomials
/// (`W*z_new`), which is why the equation keys must be monomials.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FrameDifference {
    /// The whole destination array `Z` before the store.
    pub whole: Quantity,
    /// The whole destination array `Z'` after the store.
    pub whole_next: Quantity,
    /// The exponential weight `W`.
    pub weight: Quantity,
    /// The freshly stored limb `z_new`.
    pub fresh: Quantity,
    /// The limb the store replaced `z_old`.
    pub old: Quantity,
}

impl FrameDifference {
    /// The relation `Z' - Z - W*z_new + W*z_old = 0`.
    pub fn relation(&self) -> LinearEquation {
        let mut relation = LinearEquation::zero();
        relation.add_term(self.whole_next.clone(), BasePoly::constant(1));
        relation.add_term(self.whole.clone(), BasePoly::constant(-1));
        relation.add_monomial(
            Monomial::product(&self.weight, &self.fresh),
            BasePoly::constant(-1),
        );
        relation.add_monomial(
            Monomial::product(&self.weight, &self.old),
            BasePoly::constant(1),
        );
        relation
    }

    /// Whether any remainder/complement atom survives in the frame.  It never
    /// does: the difference is `R`-free by construction.
    pub fn has_remainder_atom(&self) -> bool {
        self.relation().terms().iter().any(|(monomial, _)| {
            monomial
                .factors()
                .iter()
                .any(|quantity| matches!(quantity, Quantity::Value(ValueTerm::DeletedSum { .. })))
        })
    }

    /// The recorded expansion showing the pre-store forms subtract to the
    /// difference.
    pub fn expansion(&self) -> String {
        format!(
            "{whole}' - {whole} = (B^i*{fresh} + R) - (B^i*{old} + R) = {weight}*{fresh} - {weight}*{old}",
            whole = self.whole.render(),
            fresh = self.fresh.render(),
            old = self.old.render(),
            weight = self.weight.render(),
        )
    }
}

// ---------------------------------------------------------------------------
// The frame system and its discovery
// ---------------------------------------------------------------------------

/// The two-state transition and its facts, as the frame telescoper consumes it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FrameSystem {
    /// The pre -> post atom map (`Z -> Z'`, `W -> W'`, `C -> C'`, `S -> S'`).
    pub versions: BTreeMap<Quantity, Quantity>,
    /// The difference facts (ghost step, frame, recurrence, per-pass step), each
    /// with a unit pivot.
    pub facts: CertifiedFactSet,
    /// The exponential ghost.
    pub ghost: ExponentialGhost,
}

/// The discovered correction for the frame.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FrameDiscoveryResult {
    /// `D_T F`, reduced modulo the transition facts.
    pub residual: LinearEquation,
    /// The generator monomials proposed by the residual (`W*q`).
    pub generators: Vec<Monomial>,
    /// The generator the solver chose and its exact coefficient.
    pub chosen: Vec<(Monomial, BasePoly)>,
    /// `G = Σ λ_j G_j`.
    pub potential: LinearEquation,
    /// `I = F - G`.
    pub invariant: LinearEquation,
    /// `D_T I` after the ghost/frame/recurrence reductions but *before* the
    /// per-pass step: the certificate shape `W*(per-pass)`.  The per-pass fact
    /// then zeroes it.
    pub certificate_residual: LinearEquation,
    /// `D_T I`, fully reduced (zero on success).
    pub invariant_residual: LinearEquation,
    /// The outcome: `Candidate` with the residual-monomial discovery branch, or
    /// an obstruction naming the residual.
    pub outcome: DiscoveryOutcome,
    /// Why a run was `Unsupported` (a disabled lever, an inadmissible degree, or
    /// a frame that cannot be built).  `None` for every other outcome.
    pub reason: Option<String>,
}

impl FrameSystem {
    /// `F(s')` for a state expression: rename each atom by [`FrameSystem::versions`];
    /// atoms absent from the map are invariant (like parameters).
    fn shift(&self, relation: &LinearEquation) -> LinearEquation {
        let mut out = LinearEquation::zero();
        for (monomial, coefficient) in relation.terms() {
            let factors: Vec<Quantity> = monomial
                .factors()
                .iter()
                .map(|factor| {
                    self.versions
                        .get(factor)
                        .cloned()
                        .unwrap_or_else(|| factor.clone())
                })
                .collect();
            out.add_monomial(Monomial::from_factors(factors), coefficient.clone());
        }
        out
    }

    /// `D_T F = F(s') - F(s)`.
    pub fn difference(&self, relation: &LinearEquation) -> LinearEquation {
        self.shift(relation)
            .add(&relation.scale(&BasePoly::constant(-1)))
    }

    /// Reduce a relation modulo all the facts.
    pub fn reduce_all(&self, relation: &LinearEquation) -> LinearEquation {
        reduce_residual(
            &TwoStateExpression::from_relation(relation.clone()),
            &self.facts,
        )
        .relation()
        .clone()
    }

    /// Reduce modulo every fact except the last (the per-pass step).  This is the
    /// certificate view: the residual that the per-pass step closes.
    pub fn reduce_without_last(&self, relation: &LinearEquation) -> Option<LinearEquation> {
        let facts = self.facts.facts();
        if facts.is_empty() {
            return None;
        }
        let mut head = facts.to_vec();
        head.pop();
        let subset = CertifiedFactSet::new(head).ok()?;
        Some(
            reduce_residual(
                &TwoStateExpression::from_relation(relation.clone()),
                &subset,
            )
            .relation()
            .clone(),
        )
    }

    /// The generators the residual proposes: each degree-2 monomial `W*q` whose
    /// non-ghost factor `q` is itself versioned (it steps with the transition).
    pub fn residual_generators(&self, residual: &LinearEquation) -> Vec<Monomial> {
        let ghost = self.ghost.quantity();
        let mut generators = Vec::new();
        for (monomial, _) in residual.terms() {
            if monomial.degree() != 2 || !monomial.contains(&ghost) {
                continue;
            }
            let other = monomial
                .factors()
                .iter()
                .find(|factor| **factor != ghost)
                .expect("a degree-2 monomial has a non-ghost factor");
            if self.versions.contains_key(other) && !generators.contains(monomial) {
                generators.push(monomial.clone());
            }
        }
        generators
    }

    /// Run correction by inversion from the residual-monomial generators under
    /// the full configuration.  Behaviour is unchanged: this is
    /// [`FrameSystem::discover_with`] at [`DiscoveryConfig::full`].
    pub fn discover(&self, target: &LinearEquation, budget: &SearchBudget) -> FrameDiscoveryResult {
        self.discover_with(target, budget, DiscoveryConfig::full())
    }

    /// Run correction by inversion under an explicit [`DiscoveryConfig`].
    ///
    /// * `exponential_ghost == false` cannot build a frame (the frame is defined
    ///   from the ghost), so the run is `Unsupported`; the no-ghost ablation arm
    ///   uses the pre-store remainder probe instead (see
    ///   [`super::ablation::run_madd_ablation`]).
    /// * `max_degree < 2` refuses any key with more than one factor instead of
    ///   projecting it to a lower degree: the run is `Unsupported` and the
    ///   offending monomial is recorded in [`FrameDiscoveryResult::reason`].
    pub fn discover_with(
        &self,
        target: &LinearEquation,
        budget: &SearchBudget,
        config: DiscoveryConfig,
    ) -> FrameDiscoveryResult {
        if !config.exponential_ghost {
            return FrameSystem::unsupported(
                LinearEquation::zero(),
                Vec::new(),
                "the frame system is defined from the exponential ghost; the no-ghost arm must use the pre-store remainder probe",
            );
        }
        let residual = self.reduce_all(&self.difference(target));
        if config.max_degree < 2 {
            if let Some(offending) = first_product(target).or_else(|| first_product(&residual)) {
                return FrameSystem::unsupported(
                    residual,
                    Vec::new(),
                    format!(
                        "max_degree = {} does not admit the degree-{} monomial `{}`; the run is Unsupported rather than projecting it",
                        config.max_degree,
                        offending.degree(),
                        offending.render()
                    ),
                );
            }
        }
        let generators = self.residual_generators(&residual);
        if generators.is_empty() {
            if residual.is_zero() {
                return self.candidate(target, residual, Vec::new(), Vec::new());
            }
            return self.obstruction(residual, generators);
        }
        let mut columns = Vec::new();
        for generator in &generators {
            let mut relation = LinearEquation::zero();
            relation.add_monomial(generator.clone(), BasePoly::constant(1));
            columns.push(self.reduce_all(&self.difference(&relation)));
        }
        match solve_exact_bounded(&residual, &columns, budget) {
            SolveOutcome::Solved(coefficients) => {
                self.candidate(target, residual, generators, coefficients)
            }
            SolveOutcome::NoSolution => self.obstruction(residual, generators),
            SolveOutcome::BudgetExhausted => FrameDiscoveryResult {
                outcome: DiscoveryOutcome::BudgetExhausted,
                residual,
                generators,
                chosen: Vec::new(),
                potential: LinearEquation::zero(),
                invariant: target.clone(),
                certificate_residual: LinearEquation::zero(),
                invariant_residual: LinearEquation::zero(),
                reason: None,
            },
        }
    }

    /// An `Unsupported` result with a recorded reason.
    fn unsupported(
        residual: LinearEquation,
        generators: Vec<Monomial>,
        reason: impl Into<String>,
    ) -> FrameDiscoveryResult {
        FrameDiscoveryResult {
            outcome: DiscoveryOutcome::Unsupported,
            residual,
            generators,
            chosen: Vec::new(),
            potential: LinearEquation::zero(),
            invariant: LinearEquation::zero(),
            certificate_residual: LinearEquation::zero(),
            invariant_residual: LinearEquation::zero(),
            reason: Some(reason.into()),
        }
    }

    fn obstruction(
        &self,
        residual: LinearEquation,
        generators: Vec<Monomial>,
    ) -> FrameDiscoveryResult {
        FrameDiscoveryResult {
            outcome: DiscoveryOutcome::Obstruction {
                residual: ExactResidual::new(residual.clone()),
                missing: super::inverse::residual_dependencies(&residual),
            },
            residual,
            generators,
            chosen: Vec::new(),
            potential: LinearEquation::zero(),
            invariant: LinearEquation::zero(),
            certificate_residual: LinearEquation::zero(),
            invariant_residual: LinearEquation::zero(),
            reason: None,
        }
    }

    fn candidate(
        &self,
        target: &LinearEquation,
        residual: LinearEquation,
        generators: Vec<Monomial>,
        coefficients: Vec<BasePoly>,
    ) -> FrameDiscoveryResult {
        let mut potential = LinearEquation::zero();
        let mut chosen = Vec::new();
        for (generator, coefficient) in generators.iter().zip(&coefficients) {
            if coefficient.is_zero() {
                continue;
            }
            let mut relation = LinearEquation::zero();
            relation.add_monomial(generator.clone(), BasePoly::constant(1));
            potential = potential.add(&relation.scale(coefficient));
            chosen.push((generator.clone(), coefficient.clone()));
        }
        let invariant = target.add(&potential.scale(&BasePoly::constant(-1)));
        let invariant_residual = self.reduce_all(&self.difference(&invariant));
        let certificate_residual = self
            .reduce_without_last(&self.difference(&invariant))
            .unwrap_or_else(|| invariant_residual.clone());
        let outcome = DiscoveryOutcome::Candidate {
            potential: StateExpression::new(potential.clone()),
            decomposition: Vec::new(),
            obligations: vec![
                ProofObligation::conservation(&ExactResidual::new(invariant_residual.clone())),
                ProofObligation::non_vacuity(&potential),
            ],
            branch: super::inverse::DiscoveryBranch::ResidualMonomial,
        };
        FrameDiscoveryResult {
            residual,
            generators,
            chosen,
            potential,
            invariant,
            certificate_residual,
            invariant_residual,
            outcome,
            reason: None,
        }
    }
}

/// The first key of `relation` with more than one factor, if any.
///
/// This is the witness the `max_degree < 2` restriction uses: a degree-2 key is
/// named and refused, never projected onto a degree-1 key.
fn first_product(relation: &LinearEquation) -> Option<Monomial> {
    relation
        .terms()
        .iter()
        .map(|(monomial, _)| monomial)
        .find(|monomial| monomial.degree() > 1)
        .cloned()
}

/// Render a monomial list, for receipts.
pub fn render_monomials(monomials: &[Monomial]) -> String {
    monomials
        .iter()
        .map(Monomial::render)
        .collect::<Vec<_>>()
        .join(", ")
}

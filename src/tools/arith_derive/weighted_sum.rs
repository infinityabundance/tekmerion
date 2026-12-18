//! Weighted-sum ghosts: a first-class atom for `Q = Σ_{i<bound} B^i q_i`.
//!
//! The exponential ghost ([`super::ghost::ExponentialGhost`]) represents a single
//! positional weight `W = B^{f(s)}`; the frame telescope can multiply it by one
//! state atom (`W*q`).  It cannot, by itself, represent the *sum* of such weighted
//! atoms that a Montgomery-style forward step accumulates:
//!
//! ```text
//! Q = Σ_{i<bound} B^i q_i,      Q' = Q + W*q.
//! ```
//!
//! This module adds that atom as an ordinary [`Quantity`] named by the ghost,
//! with three recorded facts:
//!
//! * a **definition** `Q := Σ_{i<bound} B^i q_i`, kept as the typed
//!   [`ValueTerm::WeightedPartialSum`] rather than a supplied polynomial;
//! * a **step** `Q' - Q - W*q = 0` (the decoded unit step of the index, with
//!   `W` the matching exponential ghost);
//! * an **exact coarsening** (`CoarseDefinition`) that unfolds `Q` to the
//!   positional sum.  The unfolding is a `LinearEquation`, so it is replayed
//!   exactly like every other coarse atom.
//!
//! [`introduce_weighted_sum`] reads the ghost out of a residual monomial of the
//! shape `c * W * q`: the coefficient `c` (e.g. the modulus `n`) is *discovered*
//! from the residual, and the proposed correction is `c * Q`.  Nothing here is
//! keyed on a routine name or a task id; the atom `q`, the index and the bound
//! are decoded inputs, and the same rule applies to any weighted recurrence with
//! that shape.
//!
//! Nothing here runs the kernel. A [`WeightedSumGhost`] and an
//! [`WeightedSumIntroduction`] are proposals; the kernel decides.

use super::coarsen::CoarseDefinition;
use super::expr::{
    fresh_binder, BasePoly, IndexVar, IndexedExpr, LinearEquation, Monomial, Quantity,
    RegionWrites, SymbolicWeight, ValueTerm,
};
use super::fold::{LoopInvariance, RegionDefinitions};
use super::ghost::ExponentialGhost;
use super::relational_ir::RelationalRelation;
use super::scalar_calculus::{PositionalLimbSum, ScalarWidth};

/// The ghost atom `Q = Σ_{i<bound} B^i q_i`.
///
/// Three counter quantities are kept **independent**, because conflating them
/// is a real soundness bug (T11.60.5.1):
///
/// * `prefix_length` — the *iteration count*: the number of passes the sum
///   ranges over (the positional bound);
/// * `initial_index` — the counter's value at the first pass;
/// * `terminal_extent` (derived) — the counter's value *after* the last pass,
///   `initial_index + step · prefix_length`.
///
/// A unit-step counter's terminal value equals its iteration count **only when
/// the initial value is zero**. [`terminal_extent`](Self::terminal_extent) is
/// therefore not [`prefix_length`](Self::prefix_length) in general, and
/// [`new`](Self::new) admits only the zero-based unit-step counter whose plain
/// positional sum `Σ_{i<prefix_length} B^i q_i` is exact. `index` is the counter
/// that supplies the weight `W = B^index` (the same index the
/// [`ExponentialGhost`] carries); `atom` is the per-pass contribution `q_i`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WeightedSumGhost {
    name: String,
    index: String,
    prefix_length: String,
    initial_index: i64,
    step: i64,
    atom: Quantity,
    base_bits: u32,
}

/// Render the terminal counter value `initial_index + step · prefix_length`.
///
/// `prefix_length` may be symbolic (`K`, `X5`); the result is its symbolic
/// expression, simplified when a term is zero or one. This is deliberately a
/// **counter value**, not an iteration count: for a unit-step counter it equals
/// `prefix_length` only when `initial_index` is zero.
fn terminal_extent_expr(prefix_length: &str, initial_index: i64, step: i64) -> String {
    match (initial_index, step) {
        (0, 1) => prefix_length.to_string(),
        (0, s) => format!("{s}*{prefix_length}"),
        (i, 1) => format!("{prefix_length} + {i}"),
        (i, s) => format!("{i} + {s}*{prefix_length}"),
    }
}

/// A deterministic, scoped ghost name derived from the decoded index and atom.
///
/// A bare `Q` collides across recurrences; scoping the name to the index and atom
/// keeps two weighted sums distinct without a global mutable counter (which would
/// make the same recurrence compare unequal when it is introduced twice).
fn scoped_name(index: &str, atom: &Quantity) -> String {
    let sanitize = |text: &str| -> String {
        text.chars()
            .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
            .collect::<String>()
            .trim_matches('_')
            .to_string()
    };
    format!("Q_{}_{}", sanitize(index), sanitize(&atom.render()))
}

impl WeightedSumGhost {
    /// Build `Q` for the weighted recurrence over `atom` at `index`, bounded by
    /// `prefix_length` passes, whose index steps by `step` per pass and starts at
    /// zero.
    ///
    /// Only the **zero-based unit** step is representable by the plain positional
    /// sum `Q = Σ_{i<prefix_length} B^i q_i`: its increment is `B^index·q`
    /// exactly when the counter starts at zero and advances by one. A non-unit
    /// step would need `B^{step·index}` (the generic `w_{i+1} = ρ·w_i`
    /// recurrence), and a nonzero initial index needs the `B^initial` factor;
    /// both are refused here rather than silently defined by the wrong weight.
    /// (A nonzero initial index with a unit step is representable through
    /// [`with_initial_index`](Self::with_initial_index).)
    ///
    /// Returns `None` for an empty index/bound, a non-unit step, or an empty
    /// atom, rather than manufacturing an uninterpretable atom.
    pub fn new(
        index: impl Into<String>,
        prefix_length: impl Into<String>,
        atom: Quantity,
        step: i64,
    ) -> Option<WeightedSumGhost> {
        let index = index.into();
        let prefix_length = prefix_length.into();
        if index.trim().is_empty() || prefix_length.trim().is_empty() || step != 1 {
            return None;
        }
        if atom.render().trim().is_empty() {
            return None;
        }
        let name = scoped_name(&index, &atom);
        Some(WeightedSumGhost {
            name,
            index,
            prefix_length,
            initial_index: 0,
            step,
            atom,
            base_bits: super::expr::LIMB_BITS,
        })
    }

    /// Build a unit-step ghost whose counter starts at `initial_index`.
    ///
    /// With `initial_index = a` the positional sum is
    /// `Q = B^a · Σ_{i<prefix_length} B^i q_i`, which the typed definition
    /// records exactly (the `B^a` factor is an element of `Z[B]`). This is the
    /// case the plain [`new`](Self::new) refuses, and it is where
    /// [`terminal_extent`](Self::terminal_extent) stops coinciding with
    /// [`prefix_length`](Self::prefix_length). A negative initial index would
    /// need `B^{-a}`, which is not a polynomial, and is refused.
    pub fn with_initial_index(
        index: impl Into<String>,
        prefix_length: impl Into<String>,
        initial_index: i64,
        atom: Quantity,
    ) -> Option<WeightedSumGhost> {
        if initial_index < 0 {
            return None;
        }
        let index = index.into();
        let prefix_length = prefix_length.into();
        if index.trim().is_empty()
            || prefix_length.trim().is_empty()
            || atom.render().trim().is_empty()
        {
            return None;
        }
        let name = scoped_name(&index, &atom);
        Some(WeightedSumGhost {
            name,
            index,
            prefix_length,
            initial_index,
            step: 1,
            atom,
            base_bits: super::expr::LIMB_BITS,
        })
    }

    /// The common case: a decoded up-counted loop whose index advances by one.
    pub fn for_decoded(
        index: impl Into<String>,
        bound: impl Into<String>,
        atom: Quantity,
    ) -> Option<WeightedSumGhost> {
        Self::new(index, bound, atom, 1)
    }

    /// The ghost's rendered name (`Q`).
    pub fn name(&self) -> &str {
        &self.name
    }

    /// The decoded index whose unit step supplies the weight `W`.
    pub fn index(&self) -> &str {
        &self.index
    }

    /// The positional bound (`K`, `val X0`, ...) as the **iteration count**:
    /// the number of passes the positional sum ranges over.
    pub fn bound(&self) -> &str {
        &self.prefix_length
    }

    /// The number of passes (the iteration count) of the positional sum.
    ///
    /// This is **not** [`terminal_extent`](Self::terminal_extent): it is the trip
    /// count, not the counter's value after the last pass.
    pub fn prefix_length(&self) -> &str {
        &self.prefix_length
    }

    /// The counter's current iteration count in the loop body: the number of
    /// completed passes, which is the index the positional weight is keyed on.
    pub fn current_iteration(&self) -> &str {
        &self.prefix_length
    }

    /// The counter's value at the first pass.
    pub fn initial_index(&self) -> i64 {
        self.initial_index
    }

    /// The counter's value *after* the last pass: `initial_index + step ·
    /// prefix_length`, rendered as an expression.
    ///
    /// This is a **counter value**, not an iteration count. It equals
    /// [`prefix_length`](Self::prefix_length) only for a zero-based unit-step
    /// counter; see [`terminal_equals_prefix_length`](Self::terminal_equals_prefix_length).
    pub fn terminal_extent(&self) -> String {
        terminal_extent_expr(&self.prefix_length, self.initial_index, self.step)
    }

    /// Whether the terminal counter value coincides with the iteration count.
    /// True exactly for a zero-based unit-step counter.
    pub fn terminal_equals_prefix_length(&self) -> bool {
        self.initial_index == 0 && self.step == 1
    }

    /// Whether the counter starts at zero.
    pub fn is_zero_based(&self) -> bool {
        self.initial_index == 0
    }

    /// The per-pass contribution `q_i`.
    pub fn atom(&self) -> &Quantity {
        &self.atom
    }

    /// The limb base exponent (64).
    pub fn base_bits(&self) -> u32 {
        self.base_bits
    }

    /// The constant index step.
    pub fn step(&self) -> i64 {
        self.step
    }

    /// The ghost quantity `Q` in the pre-state.
    pub fn quantity(&self) -> Quantity {
        Quantity::value(self.name.clone())
    }

    /// The ghost quantity `Q'` in the post-state.
    pub fn next_quantity(&self) -> Quantity {
        Quantity::value(format!("{}'", self.name))
    }

    /// The typed positional sum `Σ_{i<prefix_length} B^i q_i` this ghost is keyed
    /// on.
    ///
    /// For a zero-based counter this *is* the ghost's value. For a nonzero
    /// initial index the ghost's value is `B^initial_index` times this inner sum;
    /// [`definition`](Self::definition) records that factor. The binder is chosen
    /// fresh against the prefix length and index so the rendered sum cannot
    /// capture either.
    pub fn sum_term(&self) -> Quantity {
        let binder = fresh_binder("i", &[&self.prefix_length, &self.index]);
        let body =
            IndexedExpr::of_quantity(&self.atom, &IndexVar::new(binder), &RegionWrites::unknown());
        Quantity::Value(ValueTerm::WeightedPartialSum {
            body: Box::new(body),
            bound: self.prefix_length.clone(),
        })
    }

    /// The definition `Q = B^initial_index · Σ_{i<bound} B^i q_i` as the
    /// canonical weighted-limb-sum relational IR (T11.104.6).
    pub fn definition_ir(&self) -> RelationalRelation {
        let width = ScalarWidth::new(self.base_bits)
            .expect("a decoded weighted-sum ghost has a valid limb width");
        PositionalLimbSum::new(
            width,
            self.quantity(),
            self.atom.clone(),
            self.index.clone(),
            self.prefix_length.clone(),
            SymbolicWeight::symbolic(self.index.clone()),
            self.initial_index as usize,
        )
        .expect("a decoded weighted-sum ghost is a valid positional limb sum")
        .relational_relation()
    }

    /// The definition `Q - B^initial_index · Σ_{i<prefix_length} B^i q_i = 0`,
    /// exactly.
    ///
    /// For a zero-based counter the `B^initial_index` factor is `1` (the plain
    /// positional sum).
    pub fn definition(&self) -> LinearEquation {
        self.definition_ir()
            .to_linear_equation()
            .expect("a decoded weighted-sum ghost is a valid weighted limb sum")
    }

    /// The step `Q' - Q - W*q = 0` for the matching exponential ghost `W`.
    ///
    /// Returns `None` when `weight` names a different index or a different step:
    /// the sum's increment is `B^index * q`, so a weight for another exponent
    /// would not be the same recurrence.
    pub fn step_relation(&self, weight: &ExponentialGhost) -> Option<LinearEquation> {
        if self.step != 1 || weight.index() != self.index || weight.step() != self.step {
            return None;
        }
        let mut relation = LinearEquation::zero();
        relation.add_term(self.next_quantity(), BasePoly::constant(1));
        relation.add_term(self.quantity(), BasePoly::constant(-1));
        relation.add_monomial(
            Monomial::product(&weight.quantity(), &self.atom),
            BasePoly::constant(-1),
        );
        Some(relation)
    }

    /// The exact coarsening `Q := B^initial_index · Σ_{i<prefix_length} B^i q_i`.
    ///
    /// The expansion is a one-term `LinearEquation` holding the typed positional
    /// sum (with the `B^initial_index` factor folded into its coefficient), so
    /// [`CoarseDefinition::lift`] is the exact inverse of the definition.
    pub fn coarse_definition(&self) -> CoarseDefinition {
        let mut expansion = LinearEquation::zero();
        expansion.add_term(
            self.sum_term(),
            BasePoly::base_pow(self.initial_index as usize),
        );
        CoarseDefinition::new(self.quantity(), expansion)
    }

    /// The recorded expansion, for receipts and diagnostics.
    pub fn expansion(&self) -> String {
        let shift = if self.initial_index == 0 {
            String::new()
        } else {
            format!("B^{}·", self.initial_index)
        };
        format!(
            "{name} := {shift}Σ_{{i<{prefix}}} B^i·{atom}  (a running weighted sum over the decoded \
             index {index}; {name}' - {name} = B^{index}·{atom}; initial index {initial}, terminal \
             extent {terminal})",
            name = self.name,
            prefix = self.prefix_length,
            atom = self.atom.render(),
            index = self.index,
            initial = self.initial_index,
            terminal = self.terminal_extent(),
        )
    }
}

/// The tri-state classification of a factor operand with respect to the loop
/// region (T11.60.5.4): only a [`LoopInvariant`](FactorClass::LoopInvariant)
/// operand may be certified as a coefficient / factored out.
///
/// This is the public name for the T11.60.4 [`LoopInvariance`] classification,
/// so callers of the weighted-sum API speak the same tri-state the region
/// definitions already compute.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FactorClass {
    /// A reaching definition exists before the region head and the region does
    /// not write the operand: constant across the loop.
    LoopInvariant,
    /// The region writes the operand (`d_{i+1} = d_i + 1`): it varies per pass.
    LoopVariant,
    /// No decoded definition before the region and no write inside it: the
    /// invariance cannot be certified.
    Unknown,
}

impl FactorClass {
    /// Only a loop-invariant operand is eligible for certified extraction.
    pub fn is_eligible(self) -> bool {
        matches!(self, FactorClass::LoopInvariant)
    }
}

impl From<LoopInvariance> for FactorClass {
    fn from(value: LoopInvariance) -> Self {
        match value {
            LoopInvariance::Invariant => FactorClass::LoopInvariant,
            LoopInvariance::Variant => FactorClass::LoopVariant,
            LoopInvariance::Undecoded => FactorClass::Unknown,
        }
    }
}

/// The base a decoded quantity is classified under: the part before `@` (a
/// versioned read like `x9@0` classifies as `x9`).
fn quantity_base(quantity: &Quantity) -> String {
    let text = quantity.render();
    text.split('@').next().unwrap_or(&text).trim().to_string()
}

/// Classify a factor operand through the T11.60.4 region definitions.
///
/// A product is invariant only when every operand is; a definitely varying
/// operand dominates an undecoded one. This is the tri-state wired into the
/// weighted-sum API so a caller cannot treat a varying operand as a certified
/// invariant coefficient.
pub fn classify_factor(region: &RegionDefinitions, quantity: &Quantity) -> FactorClass {
    if let Quantity::Product(product) = quantity {
        let left = classify_factor(region, &Quantity::value(product.left.clone()));
        let right = classify_factor(region, &Quantity::value(product.right.clone()));
        return if left == FactorClass::LoopVariant || right == FactorClass::LoopVariant {
            FactorClass::LoopVariant
        } else if left == FactorClass::LoopInvariant && right == FactorClass::LoopInvariant {
            FactorClass::LoopInvariant
        } else {
            FactorClass::Unknown
        };
    }
    FactorClass::from(region.invariance(&quantity_base(quantity)))
}

/// The coefficient classification recorded by the introduction.
///
/// Across the transition `n'Q' − nQ = n(Q'−Q) + (n'−n)Q'`. The local ghost step
/// only discharges the first term; the second, `(n'−n)Q'`, is discharged here
/// only when **every** factor of `n` is [`LoopInvariant`](FactorClass::LoopInvariant)
/// (so `n' = n`). If any factor varies or is undecoded, the term stays
/// undischarged and the introduction refuses rather than assuming `n' = n`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CoefficientInvariance {
    /// Each factor of `n` and its classification.
    pub factors: Vec<(Quantity, FactorClass)>,
    /// True when every factor is `LoopInvariant`, so `(n'−n)Q' = 0`.
    pub invariant: bool,
}

impl CoefficientInvariance {
    /// Build the certificate from a coefficient monomial and a classifier.
    pub fn certify<F>(coefficient: &Monomial, classify: F) -> CoefficientInvariance
    where
        F: Fn(&Quantity) -> FactorClass,
    {
        let factors: Vec<(Quantity, FactorClass)> = coefficient
            .factors()
            .iter()
            .map(|factor| (factor.clone(), classify(factor)))
            .collect();
        let invariant = factors.iter().all(|(_, class)| class.is_eligible());
        CoefficientInvariance { factors, invariant }
    }
}

/// The coefficient-transition identity `n'Q' − nQ = n(Q'−Q) + (n'−n)Q'`,
/// returned as the difference that is identically zero.
///
/// This certifies the split used by [`CoefficientInvariance`]: the `n(Q'−Q)`
/// part is what the ghost step supplies, and the `(n'−n)Q'` part is exactly the
/// term a varying coefficient adds. It is zero for **any** quantities, so the
/// identity is checked, not assumed.
pub fn coefficient_transition_defect(
    coefficient: &Quantity,
    next_coefficient: &Quantity,
    sum: &Quantity,
    next_sum: &Quantity,
) -> LinearEquation {
    let n_q_next = Monomial::product(coefficient, next_sum);
    let n_q = Monomial::product(coefficient, sum);
    let n_next_q_next = Monomial::product(next_coefficient, next_sum);
    let mut lhs = LinearEquation::zero();
    lhs.add_monomial(n_next_q_next.clone(), BasePoly::constant(1));
    lhs.add_monomial(n_q.clone(), BasePoly::constant(-1));
    // rhs = n(Q'−Q) + (n'−n)Q'
    //     = (n·Q' − n·Q) + (n'·Q' − n·Q')
    let mut rhs = LinearEquation::zero();
    rhs.add_monomial(n_q_next.clone(), BasePoly::constant(1));
    rhs.add_monomial(n_q, BasePoly::constant(-1));
    rhs.add_monomial(n_next_q_next, BasePoly::constant(1));
    rhs.add_monomial(n_q_next, BasePoly::constant(-1));
    lhs.add(&rhs.scale(&BasePoly::constant(-1)))
}

/// The exact cancellation of a residual term by a weighted-sum correction.
///
/// Writing `residual = k·W·q` and `delta = −k·Q` (the change added to the
/// candidate invariant), the ghost step `Q' − Q − W·q = 0` gives
/// `D(delta) = −k·(Q'−Q)`, hence `residual + D(delta) = −k·(Q'−Q−W·q)`, which is
/// exactly `−k·step`.  [`check`](Self::check) recomputes both sides and verifies
/// `residual + D(delta) + k·step = 0`, i.e. `D_T(I + ΔI) = 0` on the ghost step.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResidualCancellation {
    /// The matched residual term `k·W·q`, including its scalar.
    pub residual: LinearEquation,
    /// The correction `k·Q` before the sign is applied to the invariant.
    pub correction: LinearEquation,
    /// The ghost step `Q' − Q − W·q = 0`.
    pub step: LinearEquation,
    /// `k` without its scalar (the non-ghost, non-weight factors).
    pub coefficient: Monomial,
    /// The exact scalar of `k` in `Z[B]` (sign and radix power preserved).
    pub scalar: BasePoly,
    /// The ghost's pre-state `Q`.
    pub before: Quantity,
    /// The ghost's post-state `Q'`.
    pub after: Quantity,
}

impl ResidualCancellation {
    /// `D(k·Q) = k·(Q' − Q)`, computed by bumping the pre-state ghost.
    pub fn correction_defect(&self) -> LinearEquation {
        let mut post = LinearEquation::zero();
        post.add_term(self.after.clone(), BasePoly::constant(1));
        let bumped = self.correction.substitute(&self.before, &post);
        bumped.add(&self.correction.scale(&BasePoly::constant(-1)))
    }

    /// The exact engine check: `residual + D(ΔI) + k·step = 0`, with
    /// `ΔI = −correction`.  This is `D_T(I + ΔI) = 0` because the ghost step is
    /// zero by construction; nothing is assumed about the surrounding frame.
    pub fn check(&self) -> bool {
        if self.step.is_zero() {
            return false;
        }
        let delta = self.correction.scale(&BasePoly::constant(-1));
        let mut post = LinearEquation::zero();
        post.add_term(self.after.clone(), BasePoly::constant(1));
        let bumped = delta.substitute(&self.before, &post);
        let defect = bumped.add(&delta.scale(&BasePoly::constant(-1)));
        let mut combined = self.residual.add(&defect);
        combined = combined.add(
            &self
                .step
                .multiply_monomial(&self.coefficient)
                .scale(&self.scalar),
        );
        combined.is_zero()
    }
}

/// The result of applying the proposed correction to the residual: what was
/// refined, the correction, what is **left over**, and the exact local
/// certificate (T11.60.5.2).
///
/// Local cancellation of a single `n·W·d` term is **not** complete invariant
/// preservation. The caller must inspect [`remaining`](Self::remaining):
/// closure holds only when it vanishes under the certified transition
/// assumptions ([`is_closed`](Self::is_closed)).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResidualRefinement {
    /// The whole residual passed to the introduction, not just the matched
    /// term.
    pub original: LinearEquation,
    /// The proposed correction `c·Q` (positive orientation).
    pub correction: LinearEquation,
    /// `original + D(−correction) + c·(Q'−Q−W·d)`: the part of the residual the
    /// ghost step does not cancel. For `original = n·W·d + u` this is exactly
    /// `u`.
    pub remaining: LinearEquation,
    /// The exact local cancellation certificate for the matched term.
    pub certificate: ResidualCancellation,
}

impl ResidualRefinement {
    /// The part of the residual not cancelled by the ghost step.
    pub fn remaining(&self) -> &LinearEquation {
        &self.remaining
    }

    /// Complete invariant preservation: `remaining` vanishes. Local cancellation
    /// alone is not enough.
    pub fn is_closed(&self) -> bool {
        self.remaining.is_zero()
    }
}

/// A weighted-sum ghost read out of a residual, together with the discovered
/// coefficient, the correction it proposes, and the residual it leaves behind.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WeightedSumIntroduction {
    /// The introduced ghost `Q`.
    pub ghost: WeightedSumGhost,
    /// `c` without its scalar: the non-ghost, non-weight factors of `c·W·q`.
    pub coefficient: Monomial,
    /// The exact scalar of `c` in `Z[B]` (sign and radix power preserved).
    pub scalar: BasePoly,
    /// The monomial part of the proposed correction `c·Q` (without the scalar).
    pub generator: Monomial,
    /// The coefficient-invariance certificate: `n' = n`, so `(n'−n)Q'` is
    /// discharged (T11.60.5.3). It is always turned on for an accepted
    /// introduction.
    pub coefficient_invariance: CoefficientInvariance,
    /// The original residual, the correction, the leftover residual and the
    /// exact local certificate (T11.60.5.2).
    pub refinement: ResidualRefinement,
}

impl WeightedSumIntroduction {
    /// The proposed correction `scalar · generator`, exactly.
    pub fn correction(&self) -> LinearEquation {
        let mut correction = LinearEquation::zero();
        correction.add_monomial(self.generator.clone(), self.scalar.clone());
        correction
    }

    /// The part of the residual the local ghost step does not cancel.
    pub fn remaining(&self) -> &LinearEquation {
        &self.refinement.remaining
    }

    /// Complete invariant preservation: the leftover residual vanishes.
    pub fn is_closed(&self) -> bool {
        self.refinement.is_closed()
    }
}

/// Introduce `Q` from a residual monomial `c * W * q`.
///
/// `weight` and `atom` are the decoded weight and per-pass contribution; the
/// scalar and the non-ghost factors of `c` are read from the residual, not
/// supplied.  The residual must contain **exactly one** monomial with both `W`
/// and `q`, and no other monomial may mention either factor: a second weighted
/// contribution, or an unexplained occurrence of the atom, makes the
/// coefficient ambiguous and the introduction refuses.  The scalar magnitude,
/// sign and radix power are preserved in [`WeightedSumIntroduction::scalar`] and
/// [`WeightedSumIntroduction::correction`].
///
/// `classify` places each factor of the coefficient `n` in the
/// [`FactorClass`] tri-state; **every** factor must be
/// [`LoopInvariant`](FactorClass::LoopInvariant), otherwise the `(n'−n)Q'` term
/// is undischarged and the introduction refuses rather than assuming `n' = n`
/// (T11.60.5.3).
///
/// The returned introduction carries the [`ResidualRefinement`]: the leftover
/// residual is exposed rather than assumed zero, so the caller can see that
/// local cancellation is not complete preservation. This is the generic step
/// the frame discovery lacks for a forward accumulation: a residual term
/// `n * W * d` proposes the correction `n * Q`, where `Q` is the weighted sum of
/// the `d`s.
pub fn introduce_weighted_sum<F>(
    residual: &LinearEquation,
    weight: &ExponentialGhost,
    atom: &Quantity,
    prefix_length: impl Into<String>,
    classify: F,
) -> Option<WeightedSumIntroduction>
where
    F: Fn(&Quantity) -> FactorClass,
{
    let ghost = WeightedSumGhost::new(weight.index(), prefix_length, atom.clone(), weight.step())?;
    let w = weight.quantity();
    if w == *atom {
        return None;
    }

    // The complete residual is checked: a single monomial carries both `W` and
    // `q`, and no competing monomial mentions either factor.
    let mut matching: Option<(Monomial, BasePoly)> = None;
    for (monomial, coefficient) in residual.terms() {
        if coefficient.is_zero() {
            continue;
        }
        if monomial.contains(&ghost.quantity()) || monomial.contains(&ghost.next_quantity()) {
            // The residual already mentions this recurrence's ghost; a second
            // introduction would collide with it.
            return None;
        }
        let has_weight = monomial.contains(&w);
        let has_atom = monomial.contains(atom);
        if has_weight && has_atom {
            if matching.is_some() {
                return None;
            }
            matching = Some((monomial.clone(), coefficient.clone()));
        } else if has_weight || has_atom {
            return None;
        }
    }
    let (monomial, scalar) = matching?;
    let stripped = monomial.without(&w).without(atom);
    if stripped.contains(&w) || stripped.contains(atom) {
        return None;
    }

    // T11.60.5.3: `n'Q' − nQ = n(Q'−Q) + (n'−n)Q'`. The local ghost step only
    // supplies `n(Q'−Q)`; the `(n'−n)Q'` term is discharged only when every
    // factor of `n` is certified loop-invariant (so `n' = n`).
    let coefficient_invariance = CoefficientInvariance::certify(&stripped, &classify);
    if !coefficient_invariance.invariant {
        return None;
    }

    let step = ghost.step_relation(weight)?;
    let mut residual_term = LinearEquation::zero();
    residual_term.add_monomial(monomial, scalar.clone());
    let mut correction_factors = stripped.factors().to_vec();
    correction_factors.push(ghost.quantity());
    let generator = Monomial::from_factors(correction_factors);
    let mut correction = LinearEquation::zero();
    correction.add_monomial(generator.clone(), scalar.clone());
    let cancellation = ResidualCancellation {
        residual: residual_term,
        correction,
        step,
        coefficient: stripped.clone(),
        scalar: scalar.clone(),
        before: ghost.quantity(),
        after: ghost.next_quantity(),
    };
    if !cancellation.check() {
        return None;
    }

    // T11.60.5.2: apply the correction and reduce by the ghost step, keeping the
    // leftover residual instead of assuming it is zero. With
    // `original = n·W·d + u` this leaves exactly `u`.
    let delta = cancellation.correction.scale(&BasePoly::constant(-1));
    let mut post = LinearEquation::zero();
    post.add_term(cancellation.after.clone(), BasePoly::constant(1));
    let bumped = delta.substitute(&cancellation.before, &post);
    let defect = bumped.add(&delta.scale(&BasePoly::constant(-1)));
    let step_term = cancellation
        .step
        .multiply_monomial(&cancellation.coefficient)
        .scale(&cancellation.scalar);
    let remaining = residual.clone().add(&defect).add(&step_term);
    let refinement = ResidualRefinement {
        original: residual.clone(),
        correction: cancellation.correction.clone(),
        remaining,
        certificate: cancellation,
    };

    Some(WeightedSumIntroduction {
        ghost,
        coefficient: stripped,
        scalar,
        generator,
        coefficient_invariance,
        refinement,
    })
}

/// The proposed accumulator invariant `whole + W*carry = source + c*Q`.
///
/// `whole`, `carry`, `source`, `q` and the optional coefficient `c` are the
/// decoded atoms; the shape is parameterised, not keyed on a routine.  With
/// `coefficient = Some(n)` this is `Z + W*C = X + n*Q`; with `None` the sum is
/// added bare (`Z + W*C = X + Q`).
pub fn weighted_sum_invariant(
    whole: &Quantity,
    weight: &ExponentialGhost,
    carry: &Quantity,
    source: &Quantity,
    coefficient: Option<&Quantity>,
    sum: &WeightedSumGhost,
) -> LinearEquation {
    let mut relation = LinearEquation::zero();
    relation.add_term(whole.clone(), BasePoly::constant(1));
    relation.add_monomial(
        Monomial::product(&weight.quantity(), carry),
        BasePoly::constant(1),
    );
    relation.add_term(source.clone(), BasePoly::constant(-1));
    match coefficient {
        Some(coefficient) => relation.add_monomial(
            Monomial::product(coefficient, &sum.quantity()),
            BasePoly::constant(-1),
        ),
        None => relation.add_term(sum.quantity(), BasePoly::constant(-1)),
    }
    relation
}

/// The same parameterised invariant, but with the coefficient `c` as an element
/// of the extended coefficient ring `Z[B][N]` (T11.59.5.2).
///
/// With `coefficient = BasePoly::modulus()` this is `Z + W*C = X + N*Q`, where
/// `N*Q` is the degree-1 monomial `Q` with coefficient `N` — the correction is
/// **linear** in the weighted-sum ghost, not a ghost product.
pub fn weighted_sum_invariant_with_coefficient(
    whole: &Quantity,
    weight: &ExponentialGhost,
    carry: &Quantity,
    source: &Quantity,
    coefficient: &BasePoly,
    sum: &WeightedSumGhost,
) -> LinearEquation {
    let mut relation = LinearEquation::zero();
    relation.add_term(whole.clone(), BasePoly::constant(1));
    relation.add_monomial(
        Monomial::product(&weight.quantity(), carry),
        BasePoly::constant(1),
    );
    relation.add_term(source.clone(), BasePoly::constant(-1));
    relation.add_monomial(Monomial::of(sum.quantity()), coefficient.neg());
    relation
}

/// The outer frame shape an invariant may use.
///
/// A register-carried accumulator uses `whole + W*carry`; an accumulator carried
/// through the destination array under a shifted store uses `W*value`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BoundaryShape {
    /// `whole + W*carry` (the `madd` register frame).
    WholePlusCarry,
    /// `W*value` (the shifted destination-array frame).
    WeightedValue,
}

/// Select the outer frame shape the residual actually supports.
///
/// `WholePlusCarry` is supported when the residual mentions `W*carry`;
/// `WeightedValue` when it mentions `W*value`.  The residual decides: neither
/// shape is preferred, and `None` is returned when neither (or both, ambiguously)
/// is present.  This is the generic choice between `W*C` and `W*Z`; the caller
/// passes both candidate atoms and does not force one.
pub fn select_boundary_shape(
    residual: &LinearEquation,
    weight: &ExponentialGhost,
    carry: &Quantity,
    value: &Quantity,
) -> Option<BoundaryShape> {
    let w = weight.quantity();
    let has_weighted_carry = residual
        .coefficient_of(&Monomial::product(&w, carry))
        .is_some();
    let has_weighted_value = residual
        .coefficient_of(&Monomial::product(&w, value))
        .is_some();
    match (has_weighted_carry, has_weighted_value) {
        (true, false) => Some(BoundaryShape::WholePlusCarry),
        (false, true) => Some(BoundaryShape::WeightedValue),
        _ => None,
    }
}

/// The shift-frame invariant `W*value - c*Q = 0`: the destination-array value
/// weighted by the outer pass weight, minus the coefficient-weighted sum.
///
/// This is the `W*Z` generator that sits alongside the `W*C` generator of
/// [`weighted_sum_invariant_with_coefficient`].  Which one a discovery uses is
/// decided by [`select_boundary_shape`] from the residual, not forced here.
pub fn weighted_shift_invariant(
    value: &Quantity,
    weight: &ExponentialGhost,
    coefficient: &BasePoly,
    sum: &WeightedSumGhost,
) -> LinearEquation {
    let mut relation = LinearEquation::zero();
    relation.add_monomial(
        Monomial::product(&weight.quantity(), value),
        BasePoly::constant(1),
    );
    relation.add_monomial(Monomial::of(sum.quantity()), coefficient.neg());
    relation
}

// ---------------------------------------------------------------------------
// Direct potential assembly `I = W*Z - N*Q` with mechanical sign pinning
// (T11.61.4.1)
// ---------------------------------------------------------------------------
//
// The discovered correction `c*Q` must be oriented relative to the weighted
// value `W*Z`, and the sign is not a modelling choice: it is fixed by the
// residual the transition actually carries.  The residual states the per-pass
// drift `k * W * q` (with `k` in the coefficient ring); the change added to the
// candidate invariant that cancels it is `-k*Q`.  Hence the assembled potential
// is
//
// ```text
// I = W*value - k*Q,        D_T(I) = 0  on the ghost step,
// ```
//
// and the sign of the `Q` term is exactly `-k`.  When the residual carries
// `+N*W*d` (the contribution is on the left of the per-pass recurrence) the
// potential is the requested `W*Z - N*Q`; when it carries `-N*W*d` the potential
// is `W*Z + N*Q`.  Nothing here forces one orientation: the
// [`ResidualCancellation`] certificate read off the residual decides it, and
// [`assemble_potential_with_orientation`] refuses a claimed sign the certificate
// does not support.

/// The orientation of the `*Q` term in the assembled potential.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PotentialOrientation {
    /// `I = W*value - c*Q`; the residual carries `+c*W*q`.
    ValueMinusCorrection,
    /// `I = W*value + c*Q`; the residual carries `-c*W*q`.
    ValuePlusCorrection,
}

impl PotentialOrientation {
    /// The orientation the signed coefficient `c` selects: a positive scalar
    /// subtracts the correction, a negative scalar adds it.
    pub fn for_coefficient(coefficient: &BasePoly) -> PotentialOrientation {
        if coefficient.has_negative_coefficient() {
            PotentialOrientation::ValuePlusCorrection
        } else {
            PotentialOrientation::ValueMinusCorrection
        }
    }
}

/// A potential assembled directly from a residual, with the orientation pinned
/// by the local cancellation certificate.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PotentialAssembly {
    /// The weighted-sum ghost `Q` the correction is built from.
    pub ghost: WeightedSumGhost,
    /// The signed coefficient `c` read from the residual's `c*W*q` term.
    pub coefficient: BasePoly,
    /// The orientation of the `*Q` term, pinned by `coefficient`.
    pub orientation: PotentialOrientation,
    /// The assembled potential `W*value - c*Q = 0`.
    pub potential: LinearEquation,
    /// The full introduction (certificate, refinement, invariance).
    pub introduction: WeightedSumIntroduction,
}

impl PotentialAssembly {
    /// The exact local cancellation certificate `residual + D(-c*Q) + c*step = 0`.
    pub fn certificate(&self) -> &ResidualCancellation {
        &self.introduction.refinement.certificate
    }

    /// The part of the residual the ghost step does not cancel.
    pub fn remaining(&self) -> &LinearEquation {
        self.introduction.remaining()
    }
}

/// Why a potential could not be assembled (or a claimed sign was refused).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PotentialRefusal {
    /// The introduction found no `c*W*q` monomial, or its certificate failed.
    NoCertificate,
    /// The caller claimed an orientation the certificate does not support.
    OrientationMismatch {
        claimed: PotentialOrientation,
        mechanical: PotentialOrientation,
    },
    /// The coefficient is zero, so neither orientation is meaningful.
    ZeroCoefficient,
}

/// Assemble the potential `I = W*value - c*Q` directly from a residual, reading
/// the coefficient `c` and the orientation from the residual rather than from a
/// name.
///
/// `classify` places each factor of the coefficient monomial in the
/// [`FactorClass`] tri-state (the modulus `N` is carried in the scalar, so the
/// monomial is usually the identity and the classification vacuous).
pub fn assemble_potential<F>(
    residual: &LinearEquation,
    weight: &ExponentialGhost,
    value: &Quantity,
    atom: &Quantity,
    prefix_length: impl Into<String>,
    classify: F,
) -> Result<PotentialAssembly, PotentialRefusal>
where
    F: Fn(&Quantity) -> FactorClass,
{
    let introduction = introduce_weighted_sum(residual, weight, atom, prefix_length, classify)
        .ok_or(PotentialRefusal::NoCertificate)?;
    if introduction.scalar.is_zero() {
        return Err(PotentialRefusal::ZeroCoefficient);
    }
    // The invariant that cancels the residual `c*W*q` adds `-c*Q`, so the
    // potential is `W*value - c*Q` and the orientation is the sign of `c`.
    let orientation = PotentialOrientation::for_coefficient(&introduction.scalar);
    let potential =
        weighted_shift_invariant(value, weight, &introduction.scalar, &introduction.ghost);
    Ok(PotentialAssembly {
        ghost: introduction.ghost.clone(),
        coefficient: introduction.scalar.clone(),
        orientation,
        potential,
        introduction,
    })
}

/// Assemble the potential, refusing unless the certificate supports the claimed
/// orientation.  This is the sign check: a caller that asserts `W*Z - N*Q` while
/// the residual carries `-N*W*d` is refused rather than silently reversed.
pub fn assemble_potential_with_orientation<F>(
    residual: &LinearEquation,
    weight: &ExponentialGhost,
    value: &Quantity,
    atom: &Quantity,
    prefix_length: impl Into<String>,
    classify: F,
    claimed: PotentialOrientation,
) -> Result<PotentialAssembly, PotentialRefusal>
where
    F: Fn(&Quantity) -> FactorClass,
{
    let assembly = assemble_potential(residual, weight, value, atom, prefix_length, classify)?;
    if assembly.orientation != claimed {
        return Err(PotentialRefusal::OrientationMismatch {
            claimed,
            mechanical: assembly.orientation,
        });
    }
    Ok(assembly)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tools::arith_derive::{Base, SymbolicWeight};

    fn q(name: &str) -> Quantity {
        Quantity::value(name)
    }

    fn weight(index: &str) -> ExponentialGhost {
        let direction = q(&format!("{index}[]")).weighted(SymbolicWeight::symbolic(index));
        ExponentialGhost::from_obstruction(&Monomial::of(direction), 1)
            .expect("a symbolic index admits a ghost")
    }

    fn order_of(relation: &LinearEquation) -> Vec<Monomial> {
        relation
            .terms()
            .iter()
            .map(|(monomial, _)| monomial.clone())
            .collect()
    }

    fn render(relation: &LinearEquation) -> String {
        relation.render_monomials_with(Base::Symbol, &order_of(relation))
    }

    // A weighted-sum ghost steps by exactly one weighted contribution:
    // Q' - Q - W*q = 0, with a unit pivot on Q'.
    #[test]
    fn the_weighted_sum_ghost_steps_by_the_weighted_contribution() {
        let w = weight("j");
        let ghost = WeightedSumGhost::for_decoded("j", "K", q("d")).expect("a valid ghost");
        let step = ghost
            .step_relation(&w)
            .expect("the weight matches the ghost index and step");

        assert_eq!(
            step.coefficient(&ghost.next_quantity()),
            Some(&BasePoly::constant(1)),
            "Q' has a unit coefficient: {}",
            render(&step)
        );
        assert_eq!(
            step.coefficient(&ghost.quantity()),
            Some(&BasePoly::constant(-1)),
            "Q' - Q: {}",
            render(&step)
        );
        assert_eq!(
            step.coefficient_of(&Monomial::product(&w.quantity(), &q("d"))),
            Some(&BasePoly::constant(-1)),
            "the increment is -W*d: {}",
            render(&step)
        );
        assert_eq!(step.terms().len(), 3, "three terms: {}", render(&step));
        println!("weighted-sum ghost step: {}", render(&step));
    }

    // The ghost's definition is the typed positional sum, not a polynomial.
    #[test]
    fn the_weighted_sum_ghost_unfolds_to_the_positional_sum() {
        let ghost = WeightedSumGhost::for_decoded("j", "K", q("d")).expect("a valid ghost");
        let definition = ghost.definition();

        let sum = ghost.sum_term();
        match &sum {
            Quantity::Value(ValueTerm::WeightedPartialSum { bound, .. }) => {
                assert_eq!(bound, "K", "the sum keeps its decoded bound");
            }
            other => panic!("the ghost's sum is a WeightedPartialSum, got {other:?}"),
        }
        assert_eq!(
            definition.coefficient(&ghost.quantity()),
            Some(&BasePoly::constant(1))
        );
        assert_eq!(
            definition.coefficient(&sum),
            Some(&BasePoly::constant(-1)),
            "Q - Σ B^i q_i = 0: {}",
            render(&definition)
        );
        let text = sum.render();
        assert!(
            text.contains("2 EXP (64 *") && text.contains("* d"),
            "the positional weight and the atom are visible: {text}"
        );
        println!("weighted-sum definition: {text}");
    }

    // The coarsening is exact: expanding Q and adding the (zero) detail
    // reproduces the definition's relation.
    #[test]
    fn the_weighted_sum_coarsening_replays_exactly() {
        let ghost = WeightedSumGhost::for_decoded("j", "K", q("d")).expect("a valid ghost");
        let definition = ghost.coarse_definition();

        let coarse = ghost.definition();
        let detail = LinearEquation::zero();
        let lifted = definition.lift_term(&coarse);
        let recomposed = lifted.add(&detail);
        assert!(
            recomposed.is_zero(),
            "lifting Q - Σ unfolds to zero: {}",
            render(&recomposed)
        );
        // The exact coarsening direction: a relation over the positional sum,
        // rewritten to one over Q, lifts back to the original.
        let mut original = LinearEquation::zero();
        original.add_term(ghost.sum_term(), BasePoly::constant(1));
        let mut coarse_relation = LinearEquation::zero();
        coarse_relation.add_term(ghost.quantity(), BasePoly::constant(1));
        assert!(
            definition.lift_term(&coarse_relation).same_as(&original),
            "lift({{Q = 1}}) == {{Σ B^i q_i = 1}}"
        );
        // The unfolding is the positional sum itself.
        assert_eq!(
            definition.expansion.coefficient(&ghost.sum_term()),
            Some(&BasePoly::constant(1)),
            "the coarse definition expands Q to the positional sum"
        );
        println!("coarse definition: {}", ghost.expansion());
    }

    // Applying the step relation repeatedly produces the weighted partial sum:
    // Q_3 = q_0 + B*q_1 + B^2*q_2.
    #[test]
    fn the_ghost_telescopes_to_the_weighted_partial_sum() {
        let mut accumulated = LinearEquation::zero(); // Q_0 = 0
        for i in 0..3usize {
            // `Q_{i+1} = Q_i + B^i*d_i`; substitute the running value.
            let atom = q(&format!("d{i}"));
            let mut next = accumulated.clone();
            next.add_term(atom, BasePoly::base_pow(i));
            accumulated = next;
        }
        let mut expected = LinearEquation::zero();
        expected.add_term(q("d0"), BasePoly::constant(1));
        expected.add_term(q("d1"), BasePoly::base_pow(1));
        expected.add_term(q("d2"), BasePoly::base_pow(2));
        assert!(
            accumulated.same_as(&expected),
            "Σ_{{i<3}} B^i*d_i: {} vs {}",
            render(&accumulated),
            render(&expected)
        );
    }

    // The accumulator invariant has the proposed parameterised shape
    // Z + W*C - X - n*Q = 0.
    #[test]
    fn the_accumulator_invariant_has_the_proposed_shape() {
        let w = weight("j");
        let ghost = WeightedSumGhost::for_decoded("j", "K", q("d")).expect("a valid ghost");
        let invariant =
            weighted_sum_invariant(&q("Z"), &w, &q("C"), &q("X"), Some(&q("n")), &ghost);

        assert_eq!(invariant.coefficient(&q("Z")), Some(&BasePoly::constant(1)));
        assert_eq!(
            invariant.coefficient_of(&Monomial::product(&w.quantity(), &q("C"))),
            Some(&BasePoly::constant(1)),
            "+W*C: {}",
            render(&invariant)
        );
        assert_eq!(
            invariant.coefficient(&q("X")),
            Some(&BasePoly::constant(-1))
        );
        assert_eq!(
            invariant.coefficient_of(&Monomial::product(&q("n"), &ghost.quantity())),
            Some(&BasePoly::constant(-1)),
            "-n*Q: {}",
            render(&invariant)
        );
        println!("accumulator invariant: {}", render(&invariant));
    }

    // The introduction reads the coefficient out of `n * W * d`, and the
    // generator is `n * Q` — the missing product the degree-2 generator rule
    // cannot propose.
    #[test]
    fn the_introduction_reads_the_coefficient_from_the_residual() {
        let w = weight("j");
        let atom = q("d");
        let mut residual = LinearEquation::zero();
        residual.add_monomial(
            Monomial::from_factors(vec![q("n"), w.quantity(), atom.clone()]),
            BasePoly::constant(1),
        );

        let region = RegionDefinitions::new(0, 64).declare("n", 1, 0);
        let introduction =
            introduce_weighted_sum(&residual, &w, &atom, "K", |f| classify_factor(&region, f))
                .expect("the residual has c*W*q");
        assert_eq!(introduction.ghost.index(), "j");
        assert_eq!(introduction.ghost.atom(), &atom);
        assert_eq!(
            introduction.coefficient,
            Monomial::of(q("n")),
            "the coefficient n is read from the residual, not supplied"
        );
        assert_eq!(
            introduction.generator,
            Monomial::product(&q("n"), &introduction.ghost.quantity()),
            "the proposed correction is n*Q"
        );
        assert_eq!(introduction.ghost.bound(), "K");
        assert!(
            introduction.coefficient_invariance.invariant,
            "n is certified loop-invariant, so (n'-n)Q' is discharged"
        );
        assert!(
            introduction.is_closed(),
            "the residual is fully preserved: {}",
            render(introduction.remaining())
        );
    }

    // A residual with no weighted contribution does not propose a ghost.
    #[test]
    fn a_residual_without_the_weighted_shape_refuses() {
        let w = weight("j");
        let mut residual = LinearEquation::zero();
        residual.add_term(q("C"), BasePoly::constant(1));
        assert!(
            introduce_weighted_sum(&residual, &w, &q("d"), "K", |_| FactorClass::Unknown).is_none(),
            "no W*q monomial means no weighted-sum ghost"
        );
    }

    // The weighted-sum ghost is the unit-step recurrence; a non-unit index step
    // would need the generic `w_{i+1}=rho*w_i` weight and is refused.
    #[test]
    fn a_non_unit_index_step_is_refused() {
        assert!(
            WeightedSumGhost::new("j", "K", q("d"), 2).is_none(),
            "a step of 2 is not the B^i positional sum"
        );
        let w = ExponentialGhost::for_index_expression("j", 2)
            .expect("the exponential ghost admits step 2");
        let mut residual = LinearEquation::zero();
        residual.add_monomial(
            Monomial::from_factors(vec![q("n"), w.quantity(), q("d")]),
            BasePoly::constant(1),
        );
        assert!(
            introduce_weighted_sum(&residual, &w, &q("d"), "K", |_| FactorClass::Unknown).is_none(),
            "a non-unit weight step cannot introduce the unit-step sum"
        );
    }

    // The prefix length (number of passes) and the terminal counter value are
    // independent: they coincide only for a zero-based unit-step counter.
    #[test]
    fn a_weighted_sum_separates_prefix_length_from_terminal_extent() {
        let ghost = WeightedSumGhost::for_decoded("j", "K", q("d")).expect("a valid ghost");
        assert_eq!(ghost.prefix_length(), "K");
        assert_eq!(ghost.current_iteration(), "K");
        assert_eq!(ghost.initial_index(), 0);
        assert_eq!(ghost.terminal_extent().as_str(), "K");
        assert!(
            ghost.terminal_equals_prefix_length(),
            "a zero-based unit-step counter has terminal == iteration count"
        );
        assert_eq!(ghost.step(), 1);
        assert_ne!(ghost.name(), "Q", "the ghost name is scoped, not global");
        assert!(
            ghost.name().starts_with("Q_j"),
            "the name is scoped to the decoded index: {}",
            ghost.name()
        );
    }

    // A nonzero initial index breaks the prefix/terminal coincidence: the
    // terminal value is `initial + step*prefix`, not the iteration count. A
    // non-unit step is not representable by the plain positional sum and is
    // refused, while its terminal expression is still encoded and checked.
    #[test]
    fn a_nonzero_initial_index_and_a_non_unit_step_are_kept_apart() {
        let shifted = WeightedSumGhost::with_initial_index("j", "K", 3, q("d"))
            .expect("a unit-step ghost with a nonzero initial index");
        assert_eq!(shifted.prefix_length(), "K");
        assert_eq!(shifted.initial_index(), 3);
        assert_eq!(shifted.step(), 1);
        assert_eq!(
            shifted.terminal_extent().as_str(),
            "K + 3",
            "the terminal value is the counter value, not the iteration count"
        );
        assert!(
            !shifted.terminal_equals_prefix_length(),
            "a nonzero initial index separates the terminal value from the count"
        );
        // The definition records the `B^3` shift exactly.
        let definition = shifted.definition();
        let expected = BasePoly::base_pow(3).neg();
        assert_eq!(
            definition.coefficient(&shifted.sum_term()),
            Some(&expected),
            "Q - B^3 * sum = 0"
        );
        // The step relation is unchanged by the initial index.
        let w = weight("j");
        assert!(shifted.step_relation(&w).is_some());

        // A non-unit step is refused by the exact positional constructors...
        assert!(
            WeightedSumGhost::new("j", "K", q("d"), 2).is_none(),
            "a step of 2 is not the B^i positional sum"
        );
        // ...but the terminal expression still encodes it.
        assert_eq!(
            terminal_extent_expr("K", 0, 2),
            "2*K",
            "a step-2 counter starting at zero reaches 2*K"
        );
        assert_eq!(
            terminal_extent_expr("K", 3, 2),
            "3 + 2*K",
            "a step-2 counter starting at 3 reaches 3 + 2*K"
        );
        assert!(
            !WeightedSumGhost::with_initial_index("j", "K", -1, q("d")).is_some(),
            "a negative initial index would need B^-1 and is refused"
        );
    }

    // The residual scalar is preserved exactly: `-2*n*W*d` proposes `-2*n*Q`,
    // not `n*Q` (the old code dropped the BasePoly coefficient).
    #[test]
    fn the_introduction_preserves_the_residual_scalar() {
        let w = weight("j");
        let atom = q("d");
        let monomial = Monomial::from_factors(vec![q("n"), w.quantity(), atom.clone()]);
        let region = RegionDefinitions::new(0, 64).declare("n", 1, 0);
        for (value, expected) in [(1i64, 1i64), (-2, -2)] {
            let mut residual = LinearEquation::zero();
            residual.add_monomial(monomial.clone(), BasePoly::constant(value));
            let introduction =
                introduce_weighted_sum(&residual, &w, &atom, "K", |f| classify_factor(&region, f))
                    .expect("the residual has one c*W*d monomial");
            assert_eq!(introduction.scalar, BasePoly::constant(expected));
            assert_eq!(introduction.coefficient, Monomial::of(q("n")));
            assert_eq!(
                introduction.generator,
                Monomial::product(&q("n"), &introduction.ghost.quantity())
            );
            assert_eq!(
                introduction
                    .correction()
                    .coefficient_of(&introduction.generator),
                Some(&BasePoly::constant(expected)),
                "the correction keeps the scalar sign and magnitude"
            );
            assert!(introduction.refinement.certificate.check());
        }
    }

    // A second weighted contribution, or an unexplained occurrence of the atom,
    // makes the coefficient ambiguous; the whole residual is checked.
    #[test]
    fn competing_weighted_monomials_are_refused() {
        let w = weight("j");
        let atom = q("d");
        let mut residual = LinearEquation::zero();
        residual.add_monomial(
            Monomial::from_factors(vec![q("n"), w.quantity(), atom.clone()]),
            BasePoly::constant(1),
        );
        residual.add_monomial(
            Monomial::from_factors(vec![q("m"), w.quantity(), q("e")]),
            BasePoly::constant(1),
        );
        assert!(
            introduce_weighted_sum(&residual, &w, &atom, "K", |_| FactorClass::LoopInvariant)
                .is_none(),
            "a second weighted contribution makes the coefficient ambiguous"
        );

        let mut residual = LinearEquation::zero();
        residual.add_monomial(
            Monomial::from_factors(vec![q("n"), w.quantity(), atom.clone()]),
            BasePoly::constant(1),
        );
        residual.add_term(atom.clone(), BasePoly::constant(1));
        assert!(
            introduce_weighted_sum(&residual, &w, &atom, "K", |_| FactorClass::LoopInvariant)
                .is_none(),
            "an unexplained occurrence of the atom is competing"
        );

        // A residual that already carries this recurrence's ghost is refused.
        let ghost = WeightedSumGhost::new("j", "K", atom.clone(), 1).expect("a valid ghost");
        let mut residual = LinearEquation::zero();
        residual.add_monomial(
            Monomial::from_factors(vec![q("n"), w.quantity(), atom.clone()]),
            BasePoly::constant(1),
        );
        residual.add_term(ghost.quantity(), BasePoly::constant(1));
        assert!(
            introduce_weighted_sum(&residual, &w, &atom, "K", |_| FactorClass::LoopInvariant)
                .is_none(),
            "an existing ghost of the same recurrence is competing"
        );
    }

    // The cancellation certificate is an exact check, not a tautology: changing
    // the recorded scalar makes `D_T(I+ΔI)` non-zero.
    #[test]
    fn the_cancellation_certificate_rejects_a_changed_scalar() {
        let w = weight("j");
        let atom = q("d");
        let mut residual = LinearEquation::zero();
        residual.add_monomial(
            Monomial::from_factors(vec![q("n"), w.quantity(), atom.clone()]),
            BasePoly::constant(2),
        );
        let region = RegionDefinitions::new(0, 64).declare("n", 1, 0);
        let introduction =
            introduce_weighted_sum(&residual, &w, &atom, "K", |f| classify_factor(&region, f))
                .expect("2*n*W*d is readable");
        assert!(introduction.refinement.certificate.check());
        let mut corrupted = introduction.refinement.certificate.clone();
        corrupted.scalar = BasePoly::constant(3);
        assert!(
            !corrupted.check(),
            "the certificate verifies residual + D(delta) + k*step = 0"
        );
    }

    // Local cancellation of `n*W*d` is not complete invariant preservation: the
    // leftover residual is returned, and `R = n*W*d + u` leaves exactly `u`.
    #[test]
    fn the_refinement_exposes_the_remaining_residual() {
        let w = weight("j");
        let atom = q("d");
        let region = RegionDefinitions::new(0, 64).declare("n", 1, 0);

        let mut matched = LinearEquation::zero();
        matched.add_monomial(
            Monomial::from_factors(vec![q("n"), w.quantity(), atom.clone()]),
            BasePoly::constant(1),
        );
        let closed =
            introduce_weighted_sum(&matched, &w, &atom, "K", |f| classify_factor(&region, f))
                .expect("the residual has n*W*d");
        assert!(
            closed.is_closed(),
            "no leftover: {}",
            render(closed.remaining())
        );
        assert_eq!(closed.refinement.original, matched);

        let mut with_extra = matched.clone();
        with_extra.add_term(q("u"), BasePoly::constant(1));
        let refined =
            introduce_weighted_sum(&with_extra, &w, &atom, "K", |f| classify_factor(&region, f))
                .expect("n*W*d plus an unrelated u");
        assert!(
            !refined.is_closed(),
            "local cancellation did not preserve the residual"
        );
        let mut expected = LinearEquation::zero();
        expected.add_term(q("u"), BasePoly::constant(1));
        assert!(
            refined.remaining().same_as(&expected),
            "R = n*W*d + u leaves remaining = u: {}",
            render(refined.remaining())
        );
        assert_eq!(refined.refinement.original, with_extra);
        assert!(refined.refinement.certificate.check());
    }

    // The `(n'-n)Q'` term must be discharged: a varying coefficient is refused,
    // and the identity that splits the transition is certified.
    #[test]
    fn a_varying_coefficient_is_refused_until_discharged() {
        let w = weight("j");
        let atom = q("d");
        let mut residual = LinearEquation::zero();
        residual.add_monomial(
            Monomial::from_factors(vec![q("n"), w.quantity(), atom.clone()]),
            BasePoly::constant(1),
        );
        let varying = RegionDefinitions::new(0, 64).declare("n", 1, 1);
        assert!(
            introduce_weighted_sum(&residual, &w, &atom, "K", |f| classify_factor(&varying, f))
                .is_none(),
            "a varying coefficient leaves (n'-n)Q' undischarged"
        );
        let invariant = RegionDefinitions::new(0, 64).declare("n", 1, 0);
        let accepted = introduce_weighted_sum(&residual, &w, &atom, "K", |f| {
            classify_factor(&invariant, f)
        })
        .expect("an invariant coefficient discharges the term");
        assert!(accepted.coefficient_invariance.invariant);

        // The split itself is certified: n'Q' - nQ - [n(Q'-Q) + (n'-n)Q'] = 0.
        let defect = coefficient_transition_defect(&q("n"), &q("n1"), &q("Q"), &q("Q1"));
        assert!(
            defect.is_zero(),
            "the coefficient-transition split is an identity: {}",
            render(&defect)
        );
    }

    // Only a loop-invariant factor operand is eligible for certified extraction;
    // `d_{i+1} = d_i + 1` is variant and must refuse.
    #[test]
    fn the_factor_tri_state_gates_certified_extraction() {
        let region = RegionDefinitions::new(0, 64)
            .declare("d", 1, 1) // d_{i+1} = d_i + 1
            .declare("e", 1, 0);
        assert_eq!(classify_factor(&region, &q("d")), FactorClass::LoopVariant);
        assert_eq!(
            classify_factor(&region, &q("e")),
            FactorClass::LoopInvariant
        );
        assert_eq!(classify_factor(&region, &q("u")), FactorClass::Unknown);
        assert!(!FactorClass::LoopVariant.is_eligible());
        assert!(!FactorClass::Unknown.is_eligible());
        assert!(FactorClass::LoopInvariant.is_eligible());

        // As a coefficient, `d` is ineligible; `e` is eligible.
        let w = weight("j");
        let atom = q("x");
        let mut residual = LinearEquation::zero();
        residual.add_monomial(
            Monomial::from_factors(vec![q("d"), w.quantity(), atom.clone()]),
            BasePoly::constant(1),
        );
        assert!(
            introduce_weighted_sum(&residual, &w, &atom, "K", |f| classify_factor(&region, f))
                .is_none(),
            "the variant operand d_{{i+1}}=d_i+1 cannot be extracted as a coefficient"
        );
        let mut residual = LinearEquation::zero();
        residual.add_monomial(
            Monomial::from_factors(vec![q("e"), w.quantity(), atom.clone()]),
            BasePoly::constant(1),
        );
        let accepted =
            introduce_weighted_sum(&residual, &w, &atom, "K", |f| classify_factor(&region, f))
                .expect("the invariant operand e is eligible");
        assert!(accepted.coefficient_invariance.invariant);
    }

    // The residual decides between the `W*C` (register carry) and `W*Z` (shifted
    // destination value) generators; neither is forced.
    #[test]
    fn the_boundary_shape_is_read_from_the_residual() {
        let w = weight("j");
        let carry = q("C");
        let value = q("Z");

        let mut only_value = LinearEquation::zero();
        only_value.add_monomial(
            Monomial::product(&w.quantity(), &value),
            BasePoly::constant(1),
        );
        assert_eq!(
            select_boundary_shape(&only_value, &w, &carry, &value),
            Some(BoundaryShape::WeightedValue),
            "a residual carrying `W*Z` selects the shifted value"
        );

        let mut only_carry = LinearEquation::zero();
        only_carry.add_monomial(
            Monomial::product(&w.quantity(), &carry),
            BasePoly::constant(1),
        );
        assert_eq!(
            select_boundary_shape(&only_carry, &w, &carry, &value),
            Some(BoundaryShape::WholePlusCarry),
            "a residual carrying `W*C` selects the register carry"
        );

        // Both (or neither) is ambiguous: the selector refuses rather than guess.
        let both = only_value.add(&only_carry);
        assert_eq!(select_boundary_shape(&both, &w, &carry, &value), None);
        assert_eq!(
            select_boundary_shape(&LinearEquation::zero(), &w, &carry, &value),
            None
        );
    }

    // The shift invariant is `W*value - N*Q`, the `W*Z` generator alongside the
    // `W*C` generator of the parameterised whole-plus-carry invariant.
    #[test]
    fn the_shift_invariant_is_weighted_value_minus_n_q() {
        let w = weight("j");
        let sum = WeightedSumGhost::for_decoded("j", "K", q("d")).expect("a valid ghost");
        let value = q("Z");
        let invariant = weighted_shift_invariant(&value, &w, &BasePoly::modulus(), &sum);
        assert_eq!(
            invariant.coefficient_of(&Monomial::product(&w.quantity(), &value)),
            Some(&BasePoly::constant(1)),
            "`W*Z` has a unit coefficient: {}",
            render(&invariant)
        );
        assert_eq!(
            invariant.coefficient(&sum.quantity()),
            Some(&BasePoly::modulus().neg()),
            "`N*Q` is the degree-1 monomial `Q` with coefficient `-N`"
        );
    }

    // The potential is assembled directly as `I = W*Z - N*Q`, and the sign is
    // pinned by the cancellation certificate, not by the caller.  A residual
    // carrying `+N*W*d` (the contribution on the left of the recurrence) pins
    // `W*Z - N*Q`; the certificate recomputes `residual + D(-N*Q) + N*step = 0`.
    #[test]
    fn the_potential_sign_is_pinned_by_the_certificate() {
        let w = weight("j");
        let atom = q("d");
        let value = q("Z");
        let mut residual = LinearEquation::zero();
        residual.add_monomial(Monomial::product(&w.quantity(), &atom), BasePoly::modulus());
        let assembly = assemble_potential(&residual, &w, &value, &atom, "K", |_| {
            FactorClass::LoopInvariant
        })
        .expect("the residual carries +N*W*d");
        assert_eq!(
            assembly.coefficient,
            BasePoly::modulus(),
            "the coefficient read from the residual is +N"
        );
        assert_eq!(
            assembly.orientation,
            PotentialOrientation::ValueMinusCorrection,
            "a positive coefficient pins `W*Z - N*Q`"
        );
        assert!(assembly.certificate().check(), "the cancellation is exact");
        assert!(assembly.remaining().is_zero(), "nothing local is left over");
        // The assembled potential is exactly `W*Z - N*Q`.
        assert_eq!(
            assembly
                .potential
                .coefficient_of(&Monomial::product(&w.quantity(), &value)),
            Some(&BasePoly::constant(1)),
            "`W*Z` is present: {}",
            render(&assembly.potential)
        );
        assert_eq!(
            assembly.potential.coefficient(&assembly.ghost.quantity()),
            Some(&BasePoly::modulus().neg()),
            "`N*Q` is subtracted: {}",
            render(&assembly.potential)
        );
    }

    // A claimed sign the certificate does not support is refused.  The same
    // residual with the opposite sign (`-N*W*d`) mechanically pins
    // `W*Z + N*Q`, so a caller claiming `W*Z - N*Q` is rejected.
    #[test]
    fn a_wrongly_claimed_sign_is_refused() {
        let w = weight("j");
        let atom = q("d");
        let value = q("Z");
        let mut negative = LinearEquation::zero();
        negative.add_monomial(
            Monomial::product(&w.quantity(), &atom),
            BasePoly::modulus().neg(),
        );
        let refusal = assemble_potential_with_orientation(
            &negative,
            &w,
            &value,
            &atom,
            "K",
            |_| FactorClass::LoopInvariant,
            PotentialOrientation::ValueMinusCorrection,
        );
        assert_eq!(
            refusal,
            Err(PotentialRefusal::OrientationMismatch {
                claimed: PotentialOrientation::ValueMinusCorrection,
                mechanical: PotentialOrientation::ValuePlusCorrection,
            }),
            "a negative residual coefficient cannot support `W*Z - N*Q`"
        );
        // Claiming the orientation the certificate does support succeeds, and the
        // assembled potential is `W*Z + N*Q`.
        let assembly = assemble_potential_with_orientation(
            &negative,
            &w,
            &value,
            &atom,
            "K",
            |_| FactorClass::LoopInvariant,
            PotentialOrientation::ValuePlusCorrection,
        )
        .expect("the certificate supports the plus orientation");
        assert_eq!(
            assembly.potential.coefficient(&assembly.ghost.quantity()),
            Some(&BasePoly::modulus()),
            "the correction is added: {}",
            render(&assembly.potential)
        );
    }
}

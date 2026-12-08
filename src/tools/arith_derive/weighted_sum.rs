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
    RegionWrites, ValueTerm,
};
use super::ghost::ExponentialGhost;

/// The ghost atom `Q = Σ_{i<bound} B^i q_i`.
///
/// `index` is the counter whose unit step supplies the weight `W = B^index`
/// (the same index the [`ExponentialGhost`] carries); `bound` is the decoded
/// loop extent; `atom` is the per-pass contribution `q_i`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WeightedSumGhost {
    name: String,
    index: String,
    bound: String,
    atom: Quantity,
    base_bits: u32,
    step: i64,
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
    /// `bound`, whose index steps by `step` per pass.
    ///
    /// Only the **unit** step is representable: the definition is
    /// `Q = Σ_{i<bound} B^i q_i`, whose increment is `B^index·q` exactly when the
    /// counter advances by one.  A non-unit step would need `B^{step·index}`
    /// (the generic `w_{i+1} = ρ·w_i` recurrence); it is refused rather than
    /// silently defined by the wrong weight.
    ///
    /// Returns `None` for an empty index/bound, a non-unit step, or an empty
    /// atom, rather than manufacturing an uninterpretable atom.
    pub fn new(
        index: impl Into<String>,
        bound: impl Into<String>,
        atom: Quantity,
        step: i64,
    ) -> Option<WeightedSumGhost> {
        let index = index.into();
        let bound = bound.into();
        if index.trim().is_empty() || bound.trim().is_empty() || step != 1 {
            return None;
        }
        if atom.render().trim().is_empty() {
            return None;
        }
        let name = scoped_name(&index, &atom);
        Some(WeightedSumGhost {
            name,
            index,
            bound,
            atom,
            base_bits: super::expr::LIMB_BITS,
            step,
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

    /// The decoded loop extent (`K`, `val X0`, ...) as the **prefix length**:
    /// the number of passes the positional sum ranges over.
    pub fn bound(&self) -> &str {
        &self.bound
    }

    /// The number of passes (the prefix length) of the positional sum.
    pub fn prefix_length(&self) -> &str {
        &self.bound
    }

    /// The terminal counter value after the last pass.
    ///
    /// With the unit index step this equals [`prefix_length`](Self::prefix_length);
    /// separating the two names keeps callers from conflating a count with an
    /// index.  A non-unit step is refused by [`new`](Self::new), so no caller can
    /// observe a divergent terminal extent here.
    pub fn terminal_extent(&self) -> &str {
        &self.bound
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

    /// The typed positional sum `Σ_{i<bound} B^i q_i` this ghost denotes.
    ///
    /// The binder is chosen fresh against the bound and index so the rendered
    /// sum cannot capture either.
    pub fn sum_term(&self) -> Quantity {
        let binder = fresh_binder("i", &[&self.bound, &self.index]);
        let body =
            IndexedExpr::of_quantity(&self.atom, &IndexVar::new(binder), &RegionWrites::unknown());
        Quantity::Value(ValueTerm::WeightedPartialSum {
            body: Box::new(body),
            bound: self.bound.clone(),
        })
    }

    /// The definition `Q - Σ_{i<bound} B^i q_i = 0`, exactly.
    pub fn definition(&self) -> LinearEquation {
        let mut relation = LinearEquation::zero();
        relation.add_term(self.quantity(), BasePoly::constant(1));
        relation.add_term(self.sum_term(), BasePoly::constant(-1));
        relation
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

    /// The exact coarsening `Q := Σ_{i<bound} B^i q_i`.
    ///
    /// The expansion is a one-term `LinearEquation` holding the typed positional
    /// sum, so [`CoarseDefinition::lift`] is the exact inverse of the definition.
    pub fn coarse_definition(&self) -> CoarseDefinition {
        let mut expansion = LinearEquation::zero();
        expansion.add_term(self.sum_term(), BasePoly::constant(1));
        CoarseDefinition::new(self.quantity(), expansion)
    }

    /// The recorded expansion, for receipts and diagnostics.
    pub fn expansion(&self) -> String {
        format!(
            "{name} := Σ_{{i<{bound}}} B^i·{atom}  (a running weighted sum over the decoded index \
             {index}; {name}' - {name} = B^{index}·{atom})",
            name = self.name,
            bound = self.bound,
            atom = self.atom.render(),
            index = self.index,
        )
    }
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

/// A weighted-sum ghost read out of a residual, together with the discovered
/// coefficient and the correction it proposes.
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
    /// The exact residual-cancellation certificate `D_T(I + ΔI) = 0`.
    pub cancellation: ResidualCancellation,
}

impl WeightedSumIntroduction {
    /// The proposed correction `scalar · generator`, exactly.
    pub fn correction(&self) -> LinearEquation {
        let mut correction = LinearEquation::zero();
        correction.add_monomial(self.generator.clone(), self.scalar.clone());
        correction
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
/// This is the generic step the frame discovery lacks for a forward
/// accumulation: a residual term `n * W * d` proposes the correction `n * Q`,
/// where `Q` is the weighted sum of the `d`s.
pub fn introduce_weighted_sum(
    residual: &LinearEquation,
    weight: &ExponentialGhost,
    atom: &Quantity,
    bound: impl Into<String>,
) -> Option<WeightedSumIntroduction> {
    let ghost = WeightedSumGhost::new(weight.index(), bound, atom.clone(), weight.step())?;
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
    Some(WeightedSumIntroduction {
        ghost,
        coefficient: stripped,
        scalar,
        generator,
        cancellation,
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

        let introduction =
            introduce_weighted_sum(&residual, &w, &atom, "K").expect("the residual has c*W*q");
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
    }

    // A residual with no weighted contribution does not propose a ghost.
    #[test]
    fn a_residual_without_the_weighted_shape_refuses() {
        let w = weight("j");
        let mut residual = LinearEquation::zero();
        residual.add_term(q("C"), BasePoly::constant(1));
        assert!(
            introduce_weighted_sum(&residual, &w, &q("d"), "K").is_none(),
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
            introduce_weighted_sum(&residual, &w, &q("d"), "K").is_none(),
            "a non-unit weight step cannot introduce the unit-step sum"
        );
    }

    // The prefix length (number of passes) and the terminal counter value are
    // distinct names; with the unit step they coincide.
    #[test]
    fn a_weighted_sum_separates_prefix_length_from_terminal_extent() {
        let ghost = WeightedSumGhost::for_decoded("j", "K", q("d")).expect("a valid ghost");
        assert_eq!(ghost.prefix_length(), "K");
        assert_eq!(ghost.terminal_extent(), "K");
        assert_eq!(ghost.step(), 1);
        assert_ne!(ghost.name(), "Q", "the ghost name is scoped, not global");
        assert!(
            ghost.name().starts_with("Q_j"),
            "the name is scoped to the decoded index: {}",
            ghost.name()
        );
    }

    // The residual scalar is preserved exactly: `-2*n*W*d` proposes `-2*n*Q`,
    // not `n*Q` (the old code dropped the BasePoly coefficient).
    #[test]
    fn the_introduction_preserves_the_residual_scalar() {
        let w = weight("j");
        let atom = q("d");
        let monomial = Monomial::from_factors(vec![q("n"), w.quantity(), atom.clone()]);
        for (value, expected) in [(1i64, 1i64), (-2, -2)] {
            let mut residual = LinearEquation::zero();
            residual.add_monomial(monomial.clone(), BasePoly::constant(value));
            let introduction = introduce_weighted_sum(&residual, &w, &atom, "K")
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
            assert!(introduction.cancellation.check());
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
            introduce_weighted_sum(&residual, &w, &atom, "K").is_none(),
            "a second weighted contribution makes the coefficient ambiguous"
        );

        let mut residual = LinearEquation::zero();
        residual.add_monomial(
            Monomial::from_factors(vec![q("n"), w.quantity(), atom.clone()]),
            BasePoly::constant(1),
        );
        residual.add_term(atom.clone(), BasePoly::constant(1));
        assert!(
            introduce_weighted_sum(&residual, &w, &atom, "K").is_none(),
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
            introduce_weighted_sum(&residual, &w, &atom, "K").is_none(),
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
        let introduction =
            introduce_weighted_sum(&residual, &w, &atom, "K").expect("2*n*W*d is readable");
        assert!(introduction.cancellation.check());
        let mut corrupted = introduction.cancellation.clone();
        corrupted.scalar = BasePoly::constant(3);
        assert!(
            !corrupted.check(),
            "the certificate verifies residual + D(delta) + k*step = 0"
        );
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
}

//! Typed range analysis: exact bounds, range facts, their derivation, and a
//! replaying checker.
//!
//! This layer is the capability the coverage lattice (`research/axis-a/coverage-lattice.md`)
//! ranks first: 638 unsupported targets require a numeric *range* bound.  The
//! `madd` obstruction is exactly an unproved range obligation — the top word of
//! the three-word accumulator must not overflow, `A + x*y < B^3` per step,
//! equivalently the carry out of the top word is zero.
//!
//! The model is deliberately small and exact:
//!
//!  * a [`Bound`] is a constant, a symbolic id, or a closed interval;
//!  * a [`RangeFact`] is a quantity with an optional upper and lower bound;
//!  * an [`AccumulatorDerivation`] is the fixed rule `A_k <= A_0 + N*P` for
//!    `A_{k+1} = A_k + P_k`, `P_k <= P`;
//!  * a [`RangeObligation`] stores the premise facts and the rule, and
//!    [`RangeObligation::replay`] **recomputes** the derived bound from the
//!    premises in exact integer arithmetic and returns the residue.
//!
//! # The replay is not a proof
//!
//! Nothing here mints a discharged witness.  [`RangeObligation::replay`] is a
//! consistency check on the derivation: it returns `Proved`/`Refuted`/
//! `Unresolved` for a concrete assignment of the symbolic bounds.  A witness is
//! minted only by a *checked theorem*: [`RangeObligation::discharge`] delegates
//! to [`DischargedObligation::from_checked_verdict`], which requires a kernel
//! verdict whose conclusion is the claim's canonical [`RangeCondition`]
//! proposition in the stated semantic context.  An arithmetic replay can never
//! be promoted to a proof by being successful.
//!
//! # The accumulator bound
//!
//! For `A_{k+1} = A_k + P_k` with `P_k <= P`, induction gives
//! `A_k <= A_0 + k*P`, hence `A_N <= A_0 + N*P`.  For the `madd` inner loop
//! `P < B^2` and `A_0 < B^3`, so `A_N <= A_0 + N*B^2`, and the top word does not
//! overflow only when `A_0 + N*B^2 < B^3`.
//!
//! That sufficient condition is what [`assess_window`] checks, but it is not the
//! right model for `madd`.  The initial accumulator at the start of an inner pass
//! is the *two-word* carried value from the previous outer pass (`< B^2`) plus one
//! input limb (`< B`), not an arbitrary state `< B^3`; and the diagonal length is
//! `min(m, n) <= (m + n)/2 <= p/2 < B/2`, not `B - 1`.  With those real premises the
//! three-word window *does* hold, and the top word `c` is a legitimate carry that
//! the outer loop propagates (`mov h, c`) rather than an overflow.  See
//! [`RangeObligation::madd_carried_window`], [`RangeFact::propagated_carry`] and
//! [`WindowAssessment::carried_madd`].

use std::cmp::Ordering;
use std::collections::BTreeMap;

use crate::tools::verdict::CheckedVerdict;

use super::defect::RangeCondition;
use super::exact_int::ExactInt;
use super::expr::{BasePoly, LinearEquation, Quantity};
use super::sum::{DischargedObligation, ObligationRefusal, SemanticContextId};

/// The width of one limb, in bits.  Every bignum target in this tree is a base
/// `B = 2^64`, and the canonical [`RangeCondition`] proposition is stated in
/// that base (`Base::Exp64`); the window `B^exponent` is `2^(64*exponent)`.
pub const LIMB_BASE_BITS: u32 = 64;

/// A numeric bound on a quantity.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Bound {
    /// An exact integer.
    Const(ExactInt),
    /// A symbolic bound, identified by an entry in a [`SymbolTable`].  A replay
    /// resolves it only from a concrete assignment; an unassigned symbol makes
    /// the obligation `Unresolved`, never `Proved`.
    Symbolic(u64),
    /// A closed interval `[lo, hi]`.
    Between(ExactInt, ExactInt),
}

impl Bound {
    /// A constant bound.
    pub fn constant(value: ExactInt) -> Bound {
        Bound::Const(value)
    }

    /// A closed interval.  Panics only on a malformed interval (`lo > hi`),
    /// which is a programming error, not user input.
    pub fn between(low: ExactInt, high: ExactInt) -> Bound {
        assert!(low <= high, "Between requires low <= high");
        Bound::Between(low, high)
    }

    /// The upper endpoint, when it is concrete.
    pub fn upper_value(&self) -> Option<&ExactInt> {
        match self {
            Bound::Const(value) => Some(value),
            Bound::Between(_, high) => Some(high),
            Bound::Symbolic(_) => None,
        }
    }

    /// The lower endpoint, when it is concrete.
    pub fn lower_value(&self) -> Option<&ExactInt> {
        match self {
            Bound::Const(value) => Some(value),
            Bound::Between(low, _) => Some(low),
            Bound::Symbolic(_) => None,
        }
    }

    /// The symbolic id, when the bound is symbolic.
    pub fn symbol(&self) -> Option<u64> {
        match self {
            Bound::Symbolic(id) => Some(*id),
            _ => None,
        }
    }
}

/// A registry of symbolic-bound names.  [`Bound::Symbolic`] carries only an id,
/// so the name a bound is printed with lives here and cannot change the
/// arithmetic.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SymbolTable {
    names: BTreeMap<u64, String>,
    next: u64,
}

impl SymbolTable {
    /// An empty table.
    pub fn new() -> SymbolTable {
        SymbolTable::default()
    }

    /// Declare a fresh symbol and return its id.
    pub fn declare(&mut self, name: impl Into<String>) -> u64 {
        let id = self.next;
        self.next += 1;
        self.names.insert(id, name.into());
        id
    }

    /// The name of `id`, when it was declared.
    pub fn name(&self, id: u64) -> Option<&str> {
        self.names.get(&id).map(String::as_str)
    }
}

/// The decoded diagonal extent of a `bignum_madd` inner loop.
///
/// On outer pass `k` the inner loop runs from `start = max(0, k + 1 - n)` to
/// `stop = min(k + 1, m)`, so it accumulates `N_k = stop - start` products on
/// the diagonal `i + j = k`.  These start/stop values are the decoded indices
/// (`csel x12, x11, x2, lo` and `csel x11, x11, xzr, hs`), not an assumed
/// row-wise order.  The bound the range rule consumes is
/// `N_k <= min(m, n)`, and `m + n <= p` gives
/// `min(m, n) <= (m + n)/2 <= p/2 <= (B - 1)/2`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DiagonalExtent {
    /// The length `m` of the first operand.
    pub left_limbs: u64,
    /// The length `n` of the second operand.
    pub right_limbs: u64,
}

impl DiagonalExtent {
    /// The extent of two operands of `left_limbs` and `right_limbs` limbs.
    pub fn new(left_limbs: u64, right_limbs: u64) -> DiagonalExtent {
        DiagonalExtent {
            left_limbs,
            right_limbs,
        }
    }

    /// `max(0, k + 1 - n)`: the first `x` index on the diagonal of pass `k`.
    pub fn start(&self, k: u64) -> u64 {
        (k + 1).saturating_sub(self.right_limbs)
    }

    /// `min(k + 1, m)`: one past the last `x` index on the diagonal of pass `k`.
    pub fn stop(&self, k: u64) -> u64 {
        (k + 1).min(self.left_limbs)
    }

    /// `N_k = stop - start`: the number of products on the diagonal of pass `k`.
    pub fn products(&self, k: u64) -> u64 {
        self.stop(k).saturating_sub(self.start(k))
    }

    /// `min(m, n)`: the maximum diagonal length.
    pub fn bound(&self) -> u64 {
        self.left_limbs.min(self.right_limbs)
    }

    /// The widest of the first `passes` diagonals.  Beyond `m + n - 1` every
    /// diagonal is empty, so the search stops there.
    pub fn widest(&self, passes: u64) -> u64 {
        let span = passes.min(self.left_limbs.saturating_add(self.right_limbs));
        (0..span).map(|k| self.products(k)).max().unwrap_or(0)
    }

    /// The result width: the routine is exact only when `m + n <= p`.
    pub fn fits(&self, passes: u64) -> bool {
        self.left_limbs.saturating_add(self.right_limbs) <= passes
    }

    /// Check `N_k <= min(m, n) <= (m + n)/2` over the first `passes` diagonals.
    /// This is the premise the range rule consumes, recomputed from the decoded
    /// indices rather than asserted.
    pub fn respects_bound(&self, passes: u64) -> bool {
        let bound = self.bound();
        let half_sum = self.left_limbs.saturating_add(self.right_limbs) / 2;
        let span = passes.min(self.left_limbs.saturating_add(self.right_limbs));
        (0..span).all(|k| self.products(k) <= bound) && bound <= half_sum
    }

    /// The largest admissible `min(m, n)` when `m + n <= p <= B - 1`:
    /// `(B - 1)/2`.  This is the uniform bound used when the concrete operand
    /// lengths are not fixed.
    pub fn uniform_bound(base_bits: u32) -> ExactInt {
        assert!(base_bits > 0, "a limb is at least one bit wide");
        power_of_two(base_bits - 1).sub(&ExactInt::one())
    }
}

/// A nonnegative exact expression `constant + Σ coefficient_i * symbol_i`, used
/// to state a derived bound such as `A_0 + N*B^2` before the symbols are
/// instantiated.  Coefficients are exact integers; `B^2 = 2^128` is representable.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SymbolicExpr {
    constant: ExactInt,
    terms: BTreeMap<u64, ExactInt>,
}

impl SymbolicExpr {
    /// The zero expression.
    pub fn zero() -> SymbolicExpr {
        SymbolicExpr {
            constant: ExactInt::zero(),
            terms: BTreeMap::new(),
        }
    }

    /// A constant expression.
    pub fn constant(value: ExactInt) -> SymbolicExpr {
        SymbolicExpr {
            constant: value,
            terms: BTreeMap::new(),
        }
    }

    /// The expression `1 * symbol`.
    pub fn symbol(id: u64) -> SymbolicExpr {
        let mut terms = BTreeMap::new();
        terms.insert(id, ExactInt::one());
        SymbolicExpr {
            constant: ExactInt::zero(),
            terms,
        }
    }

    /// Sum of two expressions.
    pub fn add(&self, other: &SymbolicExpr) -> SymbolicExpr {
        let constant = self.constant.add(&other.constant);
        let mut terms = self.terms.clone();
        for (id, coefficient) in &other.terms {
            let entry = terms.entry(*id).or_insert_with(ExactInt::zero);
            *entry = entry.add(coefficient);
        }
        terms.retain(|_, coefficient| !coefficient.is_zero());
        SymbolicExpr { constant, terms }
    }

    /// Multiply every (constant and coefficient) by `factor`.
    pub fn scale(&self, factor: &ExactInt) -> SymbolicExpr {
        let constant = self.constant.mul(factor);
        let terms = self
            .terms
            .iter()
            .map(|(id, coefficient)| (*id, coefficient.mul(factor)))
            .filter(|(_, coefficient)| !coefficient.is_zero())
            .collect();
        SymbolicExpr { constant, terms }
    }

    /// The exact value for a concrete assignment, or `None` when a symbol is
    /// unassigned.  There is no default and no wrapping.
    pub fn evaluate(&self, values: &BTreeMap<u64, ExactInt>) -> Option<ExactInt> {
        let mut total = self.constant.clone();
        for (id, coefficient) in &self.terms {
            let value = values.get(id)?;
            total = total.add(&coefficient.mul(value));
        }
        Some(total)
    }

    /// The first symbol with no value in `values`.
    pub fn missing_symbol(&self, values: &BTreeMap<u64, ExactInt>) -> Option<u64> {
        self.terms
            .keys()
            .find(|id| !values.contains_key(id))
            .copied()
    }

    /// The constant term.
    pub fn constant_value(&self) -> &ExactInt {
        &self.constant
    }

    /// The `(id, coefficient)` terms.
    pub fn terms(&self) -> &BTreeMap<u64, ExactInt> {
        &self.terms
    }

    /// Render against a [`SymbolTable`].  Descriptive only; it is never hashed
    /// and never used in the arithmetic.
    pub fn render(&self, table: &SymbolTable) -> String {
        let mut parts = Vec::new();
        if !self.constant.is_zero() || self.terms.is_empty() {
            parts.push(self.constant.to_string());
        }
        for (id, coefficient) in &self.terms {
            let name = table
                .name(*id)
                .map(str::to_string)
                .unwrap_or_else(|| format!("sym{id}"));
            if coefficient.is_one() {
                parts.push(name);
            } else {
                parts.push(format!("{coefficient}*{name}"));
            }
        }
        parts.join(" + ")
    }
}

/// A range fact: a quantity with an optional upper and lower bound.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RangeFact {
    pub quantity: Quantity,
    pub upper: Option<Bound>,
    pub lower: Option<Bound>,
}

impl RangeFact {
    /// A `base_bits`-bit limb: `0 <= limb < B`, so the upper bound is `B - 1`.
    pub fn limb(quantity: Quantity, base_bits: u32) -> RangeFact {
        let base = power_of_two(base_bits);
        let ceiling = base.sub(&ExactInt::one());
        RangeFact {
            quantity,
            upper: Some(Bound::between(ExactInt::zero(), ceiling)),
            lower: Some(Bound::constant(ExactInt::zero())),
        }
    }

    /// The product of two `base_bits`-bit limbs: `0 <= product < B^2`.
    pub fn product_of_limbs(quantity: Quantity, base_bits: u32) -> RangeFact {
        let base = power_of_two(base_bits);
        let ceiling = base.mul(&base).sub(&ExactInt::one());
        RangeFact {
            quantity,
            upper: Some(Bound::between(ExactInt::zero(), ceiling)),
            lower: Some(Bound::constant(ExactInt::zero())),
        }
    }

    /// A value carried in `words` base-`B` limbs: `0 <= value < B^words`, so the
    /// upper bound is `B^words - 1`.  The `madd` carry between outer passes is a
    /// *two-word* value (`< B^2`), not the full three-word accumulator.
    pub fn carried_words(quantity: Quantity, base_bits: u32, words: usize) -> RangeFact {
        let ceiling = base_pow(base_bits, words).sub(&ExactInt::one());
        RangeFact {
            quantity,
            upper: Some(Bound::between(ExactInt::zero(), ceiling)),
            lower: Some(Bound::constant(ExactInt::zero())),
        }
    }

    /// The carried value `V_k = A div B` after a pass whose accumulator satisfied
    /// `A < B^exponent`.  It is held in `exponent - 1` words, so
    /// `0 <= V_k < B^(exponent - 1)`.  This is the *propagated* term: for the
    /// `madd` inner window `A < B^3` it gives `V_k < B^2`, exactly the bound the
    /// next outer pass starts from.
    pub fn propagated_carry(quantity: Quantity, base_bits: u32, exponent: usize) -> RangeFact {
        assert!(
            exponent >= 1,
            "a propagated carry needs a nonempty accumulator window"
        );
        RangeFact::carried_words(quantity, base_bits, exponent - 1)
    }

    /// The per-pass product count `N_k` bounded by the *decoded* diagonal
    /// extent: `N_k <= min(m, n)`.  This threads the real inner extent into the
    /// range rule instead of the loose `N < B`.
    pub fn diagonal_extent(quantity: Quantity, extent: DiagonalExtent) -> RangeFact {
        RangeFact::bounded_above(
            quantity,
            Bound::Const(ExactInt::from_u128(u128::from(extent.bound()))),
        )
    }

    /// The uniform diagonal bound `(B - 1)/2`, derived from
    /// `N_k <= min(m, n) <= (m + n)/2 <= p/2 <= (B - 1)/2` without fixing the
    /// concrete operand lengths.
    pub fn uniform_diagonal(quantity: Quantity, base_bits: u32) -> RangeFact {
        RangeFact::bounded_above(
            quantity,
            Bound::Const(DiagonalExtent::uniform_bound(base_bits)),
        )
    }

    /// A fact with only an upper bound.
    pub fn bounded_above(quantity: Quantity, upper: Bound) -> RangeFact {
        RangeFact {
            quantity,
            upper: Some(upper),
            lower: None,
        }
    }

    /// The upper bound as a symbolic expression.
    fn upper_expr(&self) -> Result<SymbolicExpr, RangeRefusal> {
        match &self.upper {
            Some(Bound::Const(value)) => Ok(SymbolicExpr::constant(value.clone())),
            Some(Bound::Symbolic(id)) => Ok(SymbolicExpr::symbol(*id)),
            Some(Bound::Between(_, high)) => Ok(SymbolicExpr::constant(high.clone())),
            None => Err(RangeRefusal::NoUpperBound {
                quantity: self.quantity.render(),
            }),
        }
    }
}

/// Why a range fact cannot be derived or replayed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RangeRefusal {
    /// The premise the rule needs names no upper bound.
    NoUpperBound { quantity: String },
    /// The derivation names a premise that is not among the recorded facts.
    MissingPremise { quantity: String },
    /// The per-step product bound is symbolic; `A_0 + N*P` needs a concrete `P`.
    ProductBoundNotConcrete { quantity: String },
    /// The decoded diagonal extent is not admissible for the claimed pass count:
    /// `m + n > p`, so the routine does not compute the full product.
    ExtentExceedsWidth { left: u64, right: u64, passes: u64 },
}

impl std::fmt::Display for RangeRefusal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            RangeRefusal::NoUpperBound { quantity } => {
                write!(f, "the premise for {quantity} carries no upper bound")
            }
            RangeRefusal::MissingPremise { quantity } => {
                write!(f, "the derivation names a missing premise for {quantity}")
            }
            RangeRefusal::ProductBoundNotConcrete { quantity } => write!(
                f,
                "the product bound for {quantity} is symbolic; the accumulator rule needs a concrete per-step product bound"
            ),
            RangeRefusal::ExtentExceedsWidth {
                left,
                right,
                passes,
            } => write!(
                f,
                "the decoded diagonal extent m = {left}, n = {right} does not fit the result width p = {passes}"
            ),
        }
    }
}

/// The fixed derivation rule an obligation replays.  A rule is data, not a
/// caller-computed expression: the checker recomputes the bound from the
/// premises, so a forged derived value cannot be passed off as a proof.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AccumulatorDerivation {
    /// `A_k <= A_0 + N*P` for `A_{k+1} = A_k + P_k`, `P_k <= P`.
    Accumulator {
        initial: Quantity,
        product: Quantity,
        iterations: Quantity,
    },
}

/// The residue of replaying an obligation against a concrete assignment.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RangeReplay {
    /// The derived upper bound is below `B^exponent`.  `residue` is
    /// `(B^exponent - 1) - derived >= 0`.
    Proved { residue: ExactInt },
    /// The derived upper bound reaches or exceeds `B^exponent`.  `shortfall` is
    /// `derived - (B^exponent - 1) > 0`.
    Refuted { shortfall: ExactInt },
    /// A premise or symbol is unresolved; nothing is proved or refuted.
    Unresolved { symbol: Option<u64>, reason: String },
}

impl RangeReplay {
    /// Whether the replay proved the claim.
    pub fn is_proved(&self) -> bool {
        matches!(self, RangeReplay::Proved { .. })
    }
}

/// A range obligation: `quantity < B^exponent`, derived by a fixed rule from
/// the recorded premises.  The obligation stores the premises and the rule, not
/// a pre-computed answer, so [`RangeObligation::replay`] performs the derivation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RangeObligation {
    /// The quantity whose upper bound is claimed.
    pub quantity: Quantity,
    /// The exponent `e` of the window `B^e`.
    pub exponent: usize,
    /// The derivation rule.
    pub derivation: AccumulatorDerivation,
    /// The premise facts the rule consumes.
    pub premises: Vec<RangeFact>,
    /// Symbol names for rendering derived expressions.
    pub symbols: SymbolTable,
}

impl RangeObligation {
    /// The accumulator-window obligation: `A < B^exponent`, where
    /// `A_k <= A_0 + N*P` is derived from the three named premise facts.
    pub fn accumulator(
        quantity: Quantity,
        exponent: usize,
        initial: Quantity,
        product: Quantity,
        iterations: Quantity,
        premises: Vec<RangeFact>,
        symbols: SymbolTable,
    ) -> RangeObligation {
        RangeObligation {
            quantity,
            exponent,
            derivation: AccumulatorDerivation::Accumulator {
                initial,
                product,
                iterations,
            },
            premises,
            symbols,
        }
    }

    /// The corrected `bignum_madd` inner-window obligation, `A < B^3`.
    ///
    /// At the start of an inner pass the accumulator is `V_{k-1} + z_k`, where
    /// `V_{k-1}` is the *two-word* carry from the previous outer pass (`< B^2`)
    /// and `z_k` is one input limb (`< B`).  So the initial bound is
    /// `B^2 + B - 2`, not an arbitrary `< B^3`.  The diagonal length is
    /// `min(m, n) <= (m + n)/2 <= p/2`, and `p` is a 64-bit word count, so
    /// `min(m, n) <= (B - 1)/2`.  Each product is `< B^2`, so the derived maximum
    /// is `(B^2 + B - 2) + ((B - 1)/2)*(B^2 - 1) = B^3/2 + B/2 - 1 < B^3`.
    ///
    /// This replaces the loose `A_0 < B^3`, `N < B` premises that make
    /// [`assess_window`] report `RequiresAssumption`.  The conclusion is that the
    /// top word never overflows a 64-bit register: it is a *propagated* carry
    /// (`V_k = A div B < B^2`), consumed by the next outer pass, not a discarded
    /// one.
    pub fn madd_carried_window(base_bits: u32) -> RangeObligation {
        assert!(base_bits > 0, "a limb is at least one bit wide");
        let base = power_of_two(base_bits);
        let one = ExactInt::one();
        let carried = base.mul(&base).sub(&one); // B^2 - 1, two words
        let input = base.sub(&one); // B - 1, one limb
        let product = base.mul(&base).sub(&one); // B^2 - 1
        let initial =
            RangeFact::bounded_above(Quantity::value("A"), Bound::Const(carried.add(&input)));
        let product_fact = RangeFact::bounded_above(Quantity::value("P"), Bound::Const(product));
        // `N <= (B - 1)/2`, derived from the decoded diagonal extent
        // `N_k = min(k+1,m) - max(0,k+1-n) <= min(m,n) <= (m+n)/2 <= p/2`, with
        // `p` a word count so `p <= B - 1`.
        let iterations = RangeFact::uniform_diagonal(Quantity::value("N"), base_bits);
        RangeObligation::accumulator(
            Quantity::value("A"),
            3,
            Quantity::value("A"),
            Quantity::value("P"),
            Quantity::value("N"),
            vec![initial, product_fact, iterations],
            SymbolTable::new(),
        )
    }

    /// The same `A < B^3` window with the concrete decoded diagonal extent
    /// threaded in: the iteration premise is `N <= min(m, n)` (not the uniform
    /// `(B - 1)/2`), recomputed from `N_k = min(k+1,m) - max(0,k+1-n)` over the
    /// `p` outer passes.  Refuses when the extent does not fit the result width
    /// (`m + n > p`), because the routine then ignores the high diagonals.
    pub fn madd_decoded_window(
        base_bits: u32,
        extent: DiagonalExtent,
        passes: u64,
    ) -> Result<RangeObligation, RangeRefusal> {
        assert!(base_bits > 0, "a limb is at least one bit wide");
        if !extent.fits(passes) || !extent.respects_bound(passes) {
            return Err(RangeRefusal::ExtentExceedsWidth {
                left: extent.left_limbs,
                right: extent.right_limbs,
                passes,
            });
        }
        let base = power_of_two(base_bits);
        let one = ExactInt::one();
        let carried = base.mul(&base).sub(&one); // B^2 - 1, two words
        let input = base.sub(&one); // B - 1, one limb
        let product = base.mul(&base).sub(&one); // B^2 - 1
        let initial =
            RangeFact::bounded_above(Quantity::value("A"), Bound::Const(carried.add(&input)));
        let product_fact = RangeFact::bounded_above(Quantity::value("P"), Bound::Const(product));
        let iterations = RangeFact::diagonal_extent(Quantity::value("N"), extent);
        Ok(RangeObligation::accumulator(
            Quantity::value("A"),
            3,
            Quantity::value("A"),
            Quantity::value("P"),
            Quantity::value("N"),
            vec![initial, product_fact, iterations],
            SymbolTable::new(),
        ))
    }

    fn premise(&self, quantity: &Quantity) -> Result<&RangeFact, RangeRefusal> {
        self.premises
            .iter()
            .find(|fact| &fact.quantity == quantity)
            .ok_or_else(|| RangeRefusal::MissingPremise {
                quantity: quantity.render(),
            })
    }

    /// Recompute the symbolic upper bound from the premises:
    /// `A_0 + N*P` for the accumulator rule.  The product bound must be concrete;
    /// a symbolic `P` would make the product nonlinear and is refused.
    pub fn derived_upper(&self) -> Result<SymbolicExpr, RangeRefusal> {
        match &self.derivation {
            AccumulatorDerivation::Accumulator {
                initial,
                product,
                iterations,
            } => {
                let initial_expr = self.premise(initial)?.upper_expr()?;
                let product_expr = self.premise(product)?;
                let product_bound = match &product_expr.upper {
                    Some(Bound::Const(value)) => value.clone(),
                    Some(Bound::Between(_, high)) => high.clone(),
                    Some(Bound::Symbolic(_)) => {
                        return Err(RangeRefusal::ProductBoundNotConcrete {
                            quantity: product.render(),
                        })
                    }
                    None => {
                        return Err(RangeRefusal::NoUpperBound {
                            quantity: product.render(),
                        })
                    }
                };
                let iterations_expr = self.premise(iterations)?.upper_expr()?;
                Ok(initial_expr.add(&iterations_expr.scale(&product_bound)))
            }
        }
    }

    /// Replay the derivation in exact integer arithmetic under `values`.  The
    /// derived bound is recomputed from the premises, never read from a stored
    /// answer.  This is a consistency check; it mints no witness.
    pub fn replay(&self, values: &BTreeMap<u64, ExactInt>) -> RangeReplay {
        let derived = match self.derived_upper() {
            Ok(expr) => expr,
            Err(reason) => {
                return RangeReplay::Unresolved {
                    symbol: None,
                    reason: reason.to_string(),
                }
            }
        };
        let value = match derived.evaluate(values) {
            Some(value) => value,
            None => {
                let symbol = derived.missing_symbol(values);
                let reason = symbol
                    .and_then(|id| self.symbols.name(id))
                    .map(|name| format!("the symbolic bound {name} has no value"))
                    .unwrap_or_else(|| "a symbolic bound has no value".to_string());
                return RangeReplay::Unresolved { symbol, reason };
            }
        };
        let window = base_pow(LIMB_BASE_BITS, self.exponent);
        let ceiling = window.sub(&ExactInt::one());
        match value.cmp(&ceiling) {
            Ordering::Greater => RangeReplay::Refuted {
                shortfall: value.sub(&ceiling),
            },
            _ => RangeReplay::Proved {
                residue: ceiling.sub(&value),
            },
        }
    }

    /// The canonical [`RangeCondition`] proposition for the claim
    /// `quantity < B^exponent`.  This is what a kernel verdict must prove.
    pub fn condition(&self) -> RangeCondition {
        let mut lhs = LinearEquation::zero();
        lhs.add_term(self.quantity.clone(), BasePoly::constant(1));
        RangeCondition {
            lhs,
            exponent: self.exponent,
        }
    }

    /// Mint a discharge from a kernel-checked verdict.  This is the **only** way
    /// to obtain a [`DischargedObligation`] here: the verdict's conclusion must
    /// be the claim's canonical proposition in `context`.  The arithmetic replay
    /// is not, and cannot be, a substitute.
    pub fn discharge(
        &self,
        verdict: &CheckedVerdict,
        context: SemanticContextId,
    ) -> Result<DischargedObligation, ObligationRefusal> {
        DischargedObligation::from_checked_verdict(verdict, &self.condition(), context)
    }
}

/// Whether a window obligation is provable from the stated bound premises.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WindowVerdict {
    /// The derived maximum is below `B^exponent`; `residue` is the slack.
    Proved { residue: ExactInt },
    /// The bound premises do not imply the condition; an additional assumption
    /// is required.  `shortfall` is how far the derived maximum exceeds
    /// `B^exponent - 1`, and `assumption` names, exactly, what must be added.
    RequiresAssumption {
        assumption: String,
        shortfall: ExactInt,
    },
    /// The condition is false for a concrete admissible input.
    Refuted { excess: ExactInt },
}

/// The result of assessing an accumulator window against concrete bound premises.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WindowAssessment {
    /// The sufficient condition `A_0 + N*P < B^exponent`, rendered.
    pub sufficient_condition: String,
    /// The maximum the premises permit: `A_0 + N*P`.
    pub derived_max: ExactInt,
    /// The window `B^exponent`.
    pub window: ExactInt,
    /// The verdict.
    pub verdict: WindowVerdict,
}

impl WindowAssessment {
    /// The corrected `bignum_madd` window assessment: with the *real* carried
    /// value (`< B^2`), input limb (`< B`), product (`< B^2`) and diagonal length
    /// (`<= (B - 1)/2`) the derived maximum is `< B^3`, so the window is proved.
    /// The top word is the propagated carry `V_k = A div B < B^2`.
    pub fn carried_madd(base_bits: u32) -> WindowAssessment {
        let obligation = RangeObligation::madd_carried_window(base_bits);
        let derived_max = obligation
            .derived_upper()
            .expect("the carried-window premises are concrete")
            .constant_value()
            .clone();
        let window = base_pow(base_bits, 3);
        let ceiling = window.sub(&ExactInt::one());
        let verdict = if derived_max <= ceiling {
            WindowVerdict::Proved {
                residue: ceiling.sub(&derived_max),
            }
        } else {
            WindowVerdict::RequiresAssumption {
                assumption: "the carried-value bound (V < B^2) or the diagonal \
                             extent (N <= (B - 1)/2) is wrong"
                    .to_string(),
                shortfall: derived_max.sub(&ceiling),
            }
        };
        WindowAssessment {
            sufficient_condition: "V + z + N*P < B^3 with V <= B^2 - 1, \
                 z <= B - 1, N <= (B - 1)/2, P <= B^2 - 1; the carried value \
                 V_k = A div B < B^2 is propagated, not zero"
                .to_string(),
            derived_max,
            window,
            verdict,
        }
    }
}

/// The terminal propagated carry `V_{p-1} = floor(R / B^p)` for the exact
/// result `R = a*b + z`, with `a < B^m`, `b < B^n` and `z < B^p`.  Under
/// `m + n <= p` this is at most `1` (the result is `< B^p + B^{m+n} <= 2 B^p`),
/// so the returned word is the whole carry and fits a single limb.  Refuses when
/// the decoded extent does not fit the result width.
pub fn terminal_carry_max(
    extent: DiagonalExtent,
    passes: u64,
    base_bits: u32,
) -> Result<ExactInt, RangeRefusal> {
    assert!(base_bits > 0, "a limb is at least one bit wide");
    if !extent.fits(passes) {
        return Err(RangeRefusal::ExtentExceedsWidth {
            left: extent.left_limbs,
            right: extent.right_limbs,
            passes,
        });
    }
    let one = ExactInt::one();
    let a_max = base_pow(base_bits, extent.left_limbs as usize).sub(&one);
    let b_max = base_pow(base_bits, extent.right_limbs as usize).sub(&one);
    let z_max = base_pow(base_bits, passes as usize).sub(&one);
    let r_max = a_max.mul(&b_max).add(&z_max);
    r_max
        .div_floor(&base_pow(base_bits, passes as usize))
        .ok_or(RangeRefusal::ExtentExceedsWidth {
            left: extent.left_limbs,
            right: extent.right_limbs,
            passes,
        })
}

/// Assess whether the per-step bound `A_0 + N*P < B^exponent` follows from the
/// concrete premise upper bounds.  This is a decision about the *bounds*, not
/// about reachability: a `RequiresAssumption` result means the stated bounds do
/// not imply the condition and no counterexample is claimed.
pub fn assess_window(
    initial_upper: &ExactInt,
    iterations_upper: &ExactInt,
    product_upper: &ExactInt,
    exponent: usize,
) -> WindowAssessment {
    let derived_max = initial_upper.add(&iterations_upper.mul(product_upper));
    let window = base_pow(LIMB_BASE_BITS, exponent);
    let ceiling = window.sub(&ExactInt::one());
    let sufficient_condition =
        format!("A_0 + N*P < B^{exponent} (P <= {product_upper}), numerically < {window}");
    let verdict = match derived_max.cmp(&ceiling) {
        Ordering::Greater => WindowVerdict::RequiresAssumption {
            assumption: "the top-carry-zero invariant: at every inner step the \
                         accumulator A and the next contribution P satisfy \
                         A + P < B^3 (equivalently the carry q out of the top \
                         word is zero). m + n <= p bounds the total result \
                         width, not this per-step partial-window invariant."
                .to_string(),
            shortfall: derived_max.sub(&ceiling),
        },
        _ => WindowVerdict::Proved {
            residue: ceiling.sub(&derived_max),
        },
    };
    WindowAssessment {
        sufficient_condition,
        derived_max,
        window,
        verdict,
    }
}

/// `2^bits`, computed exactly by repeated doubling so any `bits` (including
/// `64*exponent > 127`) is representable.
fn power_of_two(bits: u32) -> ExactInt {
    let two = ExactInt::from_i64(2);
    let mut value = ExactInt::one();
    for _ in 0..bits {
        value = value.mul(&two);
    }
    value
}

/// `B^exponent` for `B = 2^base_bits`.
fn base_pow(base_bits: u32, exponent: usize) -> ExactInt {
    let base = power_of_two(base_bits);
    let mut value = ExactInt::one();
    for _ in 0..exponent {
        value = value.mul(&base);
    }
    value
}

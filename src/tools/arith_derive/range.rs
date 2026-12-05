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

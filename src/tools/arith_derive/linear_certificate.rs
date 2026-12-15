//! Constructive linear-combination certificate finder (T11.100.1).
//!
//! The rank test over the captured accumulator equations answers *whether* a
//! target identity (a per-round Montgomery recurrence, or the telescoped
//! quotient identity) is a rational linear consequence of the equations the
//! decoded code actually computes.  This module turns a successful rank test
//! into the certificate itself: exact rational elimination over
//! [`super::exact_int::ExactInt`] finds the `lambda` vector with
//!
//! ```text
//!     target = sum_i lambda_i * fact_i
//! ```
//!
//! and, when the rational solution has a common denominator `D`, clears it to an
//! integer vector `mu = D * lambda` and returns the **scaled certificate**
//!
//! ```text
//!     D * target = sum_i mu_i * fact_i ,   mu_i in Z,   D > 0.
//! ```
//!
//! An integral solution is the fast path `D = 1`.  For `D > 1` the kernel closes
//! `D * e = 0` with `D <> 0` by `EQ_MULT_LCANCEL`, giving `e = 0` (see
//! [`conclusion_lemma`]).  Both forms render as a plain ring expression, so the
//! emitted tactic needs only one instantiation of each fact plus ring
//! normalisation — no search.
//!
//! # Sparse elimination and budgets
//!
//! Rank and solve run on sparse rows (`BTreeMap<atom-index, Fraction>`), not a
//! dense matrix, and every coefficient is checked against explicit budgets
//! (atoms, rows, elimination steps, sparse fill-in, and the bit-length of
//! intermediate numerators/denominators).  Coefficient bit-lengths are checked
//! *before* the allocating operation using a cheap upper bound.  A search that
//! would exceed a budget stops with a typed [`BudgetExceeded`] instead of
//! allocating without bound.
//!
//! # Atoms and the recipe
//!
//! A [`LinearForm`] is a linear expression over named atoms (`val sum_s9`,
//! `bitval carry_s23`, `val (word_shl x_0 32)`, …).  The decoder contributes one
//! [`LinearForm`] per equation the code computes:
//!
//!  * a 64x64 product `x*y = 2^64*hi + lo` over the decoded `umulh`/`mul` words;
//!  * a shift `u*2^32 = 2^64*(u DIV 2^32) + 2^32*(u MOD 2^32)` over the decoded
//!    `lsr`/`lsl` results.
//!
//! Nothing here knows a modulus name, a curve, or a task id: the caller supplies
//! the atom rows the decoder produced and the target it wants certified.
//!
//! # Exactness
//!
//! All arithmetic is exact.  [`Fraction`] is a reduced `ExactInt` ratio with a
//! positive denominator; there is no floating point and no width limit, so a
//! certificate cannot accept an identity that only holds modulo a word.

use std::collections::{BTreeMap, BTreeSet};

use super::exact_int::ExactInt;

/// A reduced rational `num/den` with `den > 0`, both exact integers.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Fraction {
    num: ExactInt,
    den: ExactInt,
}

impl Default for Fraction {
    fn default() -> Self {
        Fraction::zero()
    }
}

impl Fraction {
    /// Zero.
    pub fn zero() -> Fraction {
        Fraction {
            num: ExactInt::zero(),
            den: ExactInt::one(),
        }
    }

    /// One.
    pub fn one() -> Fraction {
        Fraction {
            num: ExactInt::one(),
            den: ExactInt::one(),
        }
    }

    /// The integer `v`.
    pub fn from_i64(v: i64) -> Fraction {
        Fraction {
            num: ExactInt::from_i64(v),
            den: ExactInt::one(),
        }
    }

    /// The exact integer `v` as a rational.
    pub fn from_exact_int(v: ExactInt) -> Fraction {
        Fraction {
            num: v,
            den: ExactInt::one(),
        }
    }

    /// `num/den`, reduced; `None` when `den` is zero.
    pub fn new(num: ExactInt, den: ExactInt) -> Option<Fraction> {
        if den.is_zero() {
            return None;
        }
        // Normalise the denominator sign.
        let (num, den) = if den.is_negative() {
            (num.neg(), den.neg())
        } else {
            (num, den)
        };
        if num.is_zero() {
            return Some(Fraction::zero());
        }
        let g = num.gcd(&den);
        Some(Fraction {
            num: num.div_exact(&g).unwrap_or(num),
            den: den.div_exact(&g).unwrap_or(den),
        })
    }

    pub fn is_zero(&self) -> bool {
        self.num.is_zero()
    }

    /// The numerator (the sign lives here; the denominator is positive).
    pub fn numerator(&self) -> &ExactInt {
        &self.num
    }

    /// The positive denominator of the reduced fraction.
    pub fn denominator(&self) -> &ExactInt {
        &self.den
    }

    /// Whether the rational is an exact integer.
    ///
    /// Zero is an integer: a reduced rational is integral exactly when its
    /// denominator is one, and [`Fraction::zero`] normalises to `0/1`.
    pub fn is_integer(&self) -> bool {
        self.den.is_one()
    }

    /// The integer value, or `None` when the rational is non-integral.
    pub fn to_integer(&self) -> Option<ExactInt> {
        if self.den.is_one() {
            Some(self.num.clone())
        } else {
            None
        }
    }

    /// `self * scale` as an exact integer, when `scale` is a positive common
    /// multiple of the denominator; `None` otherwise.
    pub fn to_scaled_integer(&self, scale: &ExactInt) -> Option<ExactInt> {
        let factor = scale.div_exact(&self.den)?;
        Some(self.num.mul(&factor))
    }

    pub fn neg(&self) -> Fraction {
        Fraction {
            num: self.num.neg(),
            den: self.den.clone(),
        }
    }

    pub fn add(&self, other: &Fraction) -> Fraction {
        // a/b + c/d = (a*d + c*b)/(b*d)
        let num = self.num.mul(&other.den).add(&other.num.mul(&self.den));
        let den = self.den.mul(&other.den);
        Fraction::new(num, den).expect("nonzero denominator")
    }

    pub fn sub(&self, other: &Fraction) -> Fraction {
        self.add(&other.neg())
    }

    pub fn mul(&self, other: &Fraction) -> Fraction {
        Fraction::new(self.num.mul(&other.num), self.den.mul(&other.den))
            .expect("nonzero denominator")
    }

    /// `self / other`; `None` when `other` is zero.
    pub fn div(&self, other: &Fraction) -> Option<Fraction> {
        if other.is_zero() {
            return None;
        }
        Fraction::new(self.num.mul(&other.den), self.den.mul(&other.num))
    }
}

/// A linear expression `sum_i coeff_i * atom_i + constant = 0` over named atoms.
///
/// The constant is kept on the left; a fact `lhs = rhs` is the form
/// `lhs - rhs + 0 = 0`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LinearForm {
    terms: BTreeMap<String, Fraction>,
    constant: Fraction,
}

impl LinearForm {
    pub fn zero() -> LinearForm {
        LinearForm::default()
    }

    /// Add `coeff * atom`.
    pub fn atom(&mut self, atom: &str, coeff: Fraction) {
        let e = self.terms.entry(atom.to_string()).or_default();
        *e = e.add(&coeff);
    }

    /// Add `coeff * atom` building a fresh form (builder style).
    pub fn with_atom(mut self, atom: &str, coeff: Fraction) -> LinearForm {
        self.atom(atom, coeff);
        self
    }

    /// Set the constant term.
    pub fn with_constant(mut self, constant: Fraction) -> LinearForm {
        self.constant = constant;
        self
    }

    pub fn constant(&self) -> &Fraction {
        &self.constant
    }

    pub fn coefficient(&self, atom: &str) -> Fraction {
        self.terms.get(atom).cloned().unwrap_or_default()
    }

    /// Every atom with a nonzero coefficient.
    pub fn atoms(&self) -> impl Iterator<Item = &String> {
        self.terms
            .iter()
            .filter(|(_, c)| !c.is_zero())
            .map(|(a, _)| a)
    }

    /// `self - other`.
    pub fn sub(&self, other: &LinearForm) -> LinearForm {
        let mut out = self.clone();
        for (atom, coeff) in &other.terms {
            out.atom(atom, coeff.neg());
        }
        out.constant = out.constant.sub(&other.constant);
        out
    }

    /// `scale * self`.
    pub fn scale(&self, scale: &Fraction) -> LinearForm {
        let mut out = LinearForm::zero();
        for (atom, coeff) in &self.terms {
            out.atom(atom, coeff.mul(scale));
        }
        out.constant = self.constant.mul(scale);
        out
    }

    pub fn is_zero(&self) -> bool {
        self.constant.is_zero() && self.terms.values().all(|c| c.is_zero())
    }

    /// The canonical atom order used by the rank test: sorted atom names with a
    /// reserved slot for the constant if any form carries one.
    fn ordered_atoms(forms: &[&LinearForm]) -> (Vec<String>, bool) {
        let mut atoms = Vec::new();
        let mut has_const = false;
        for form in forms {
            for atom in form.atoms() {
                atoms.push(atom.clone());
            }
            if !form.constant.is_zero() {
                has_const = true;
            }
        }
        atoms.sort();
        atoms.dedup();
        (atoms, has_const)
    }
}

/// Which explicit budget stopped a search.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BudgetKind {
    /// The number of distinct atoms.
    MaxAtoms,
    /// The number of rows (decoded facts), or the number of equations in the
    /// transposed solve system.
    MaxRows,
    /// The bit-length of an intermediate numerator or denominator.
    MaxCoefficientBits,
    /// The number of elimination update steps (one `(factor, pivot-term)`
    /// multiply-and-subtract pair in rank or solve).
    MaxEliminations,
    /// The number of new nonzero sparse-row entries created by elimination
    /// (fill-in).
    MaxFillIn,
}

/// A budget that a search exceeded.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BudgetExceeded {
    /// The budget that fired.
    pub kind: BudgetKind,
    /// The configured limit.
    pub limit: u64,
    /// The observed value that exceeded it.
    pub observed: u64,
}

/// Explicit allocation ceilings for the certificate search.
///
/// The default is generous for decoded arithmetic identities (a few hundred
/// atoms and rows, coefficients of a few hundred bits, and up to a million
/// elimination steps / fill-in entries) but finite, so a pathological input
/// stops with [`BudgetExceeded`] instead of growing without bound.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Budgets {
    /// Maximum number of distinct atoms (default: 4096).
    pub max_atoms: u64,
    /// Maximum number of rows (facts), and of equations in the transpose
    /// (default: 4096).
    pub max_rows: u64,
    /// Maximum bit-length of an intermediate numerator/denominator
    /// (default: 65_536).
    pub max_coefficient_bits: u64,
    /// Maximum number of elimination update steps: one `(factor, pivot-term)`
    /// multiply-and-subtract pair processed in rank or solve
    /// (default: 1_000_000).
    pub max_eliminations: u64,
    /// Maximum number of new nonzero entries inserted into sparse rows during
    /// elimination (fill-in) (default: 1_000_000).
    pub max_fill_in: u64,
}

impl Default for Budgets {
    fn default() -> Self {
        Budgets {
            max_atoms: 4096,
            max_rows: 4096,
            max_coefficient_bits: 65_536,
            max_eliminations: 1_000_000,
            max_fill_in: 1_000_000,
        }
    }
}

impl Budgets {
    /// Ceilings high enough that a well-formed decoded system never hits them.
    pub fn unlimited() -> Budgets {
        Budgets {
            max_atoms: u64::MAX,
            max_rows: u64::MAX,
            max_coefficient_bits: u64::MAX,
            max_eliminations: u64::MAX,
            max_fill_in: u64::MAX,
        }
    }
}

/// A sparse row: atom-slot index -> nonzero coefficient.
type SparseRow = BTreeMap<usize, Fraction>;

/// The result of a certificate search.
#[derive(Clone, Debug)]
pub struct Certificate {
    /// `rank(facts)` over QQ.
    pub rank_facts: usize,
    /// `rank([facts; target])` over QQ.
    pub rank_with_target: usize,
    /// A rational `lambda` with `target = sum_i lambda_i * fact_i`, when the
    /// target lies in the span.
    pub rational_lambda: Option<Vec<Fraction>>,
    /// The integer numerator vector `mu` of the scaled certificate
    /// `D * target = sum_i mu_i * fact_i`.  For an integral solution `D = 1`
    /// and `mu` is the exact integer `lambda`.
    pub lambda: Option<Vec<ExactInt>>,
    /// The positive scale `D` of the certificate above (`1` when unscaled).
    pub denominator: ExactInt,
    /// Elimination update steps processed by the search (zero on a budget
    /// stop, where no `Certificate` is built from the partial work).
    pub eliminations: u64,
    /// Fill-in entries created by elimination during the search (zero on a
    /// budget stop).
    pub fill_in: u64,
    /// The budget that stopped the search, when one did.
    pub budget_exceeded: Option<BudgetExceeded>,
}

impl Certificate {
    /// Whether the target is a rational linear consequence of the facts.
    pub fn in_span(&self) -> bool {
        self.budget_exceeded.is_none() && self.rank_facts == self.rank_with_target
    }

    /// Whether an integer (possibly denominator-cleared) certificate was found.
    pub fn is_certified(&self) -> bool {
        self.lambda.is_some()
    }

    /// The positive scale `D` of the certificate.
    pub fn scale(&self) -> &ExactInt {
        &self.denominator
    }

    /// Whether the certificate is already integral (`D = 1`).
    pub fn is_unscaled(&self) -> bool {
        self.denominator.is_one()
    }

    fn from_budget(err: BudgetExceeded) -> Certificate {
        Certificate {
            rank_facts: 0,
            rank_with_target: 0,
            rational_lambda: None,
            lambda: None,
            denominator: ExactInt::one(),
            eliminations: 0,
            fill_in: 0,
            budget_exceeded: Some(err),
        }
    }
}

/// The kernel lemma that closes a scaled certificate.
///
/// The scaled certificate gives `D * e = 0` with `D > 0`, i.e. `D <> 0`.
/// `EQ_MULT_LCANCEL` cancels `D` from `D * e = D * 0`, leaving `e = 0`:
///
/// ```text
///   EQ_MULT_LCANCEL  |- !x y z. (x * y = x * z) <=> (x = 0) \/ (y = z)
/// ```
///
/// Instantiated at `x = D`, `y = e`, `z = 0`, with `D <> 0`, this is exactly the
/// conclusion step.  For `D = 1` the identity is already `e = 0` and no
/// cancellation is needed.
pub fn conclusion_lemma() -> &'static str {
    "EQ_MULT_LCANCEL"
}

/// The positive least common multiple of `|a|` and `|b|`, refusing before the
/// product when its bit-length upper bound exceeds the budget.
fn lcm(a: &ExactInt, b: &ExactInt, budgets: &Budgets) -> Result<ExactInt, BudgetExceeded> {
    if a.is_zero() || b.is_zero() {
        return Ok(ExactInt::zero());
    }
    let gcd = a.gcd(b);
    let reduced = a.div_exact(&gcd).expect("gcd divides");
    let left = reduced.abs();
    let right = b.abs();
    let bound = product_bit_bound(&left, &right);
    check_bit_bound(bound, budgets)?;
    let result = left.mul(&right);
    check_int_bits(&result, budgets)?;
    Ok(result)
}

/// The positive least common multiple of every coefficient denominator.
fn common_denominator(lambda: &[Fraction], budgets: &Budgets) -> Result<ExactInt, BudgetExceeded> {
    let mut denominator = ExactInt::one();
    for coefficient in lambda {
        denominator = lcm(&denominator, coefficient.denominator(), budgets)?;
        check_int_bits(&denominator, budgets)?;
    }
    Ok(denominator)
}

/// `floor(log2 |value|) + 1`, and `0` for zero.
///
/// `ExactInt` does not expose its limbs, so the length is found by comparing
/// against exact powers of two.  The powers are built by squaring, giving
/// `O(log bits)` multiplications rather than one per bit, which keeps the budget
/// check cheap even for coefficients of many thousands of bits.
fn bit_length(value: &ExactInt) -> u64 {
    if value.is_zero() {
        return 0;
    }
    let magnitude = value.abs();
    let two = ExactInt::from_i64(2);
    if magnitude < two {
        return 1;
    }
    // `powers[i] = 2^(2^i)`.
    let mut powers = vec![two];
    loop {
        let last = powers.last().expect("at least one power");
        let squared = last.mul(last);
        if squared > magnitude {
            break;
        }
        powers.push(squared);
    }
    let top = powers.len() - 1;
    let mut exponent = 1u64 << top;
    let mut current = powers[top].clone();
    for j in (0..top).rev() {
        let candidate = current.mul(&powers[j]);
        if candidate <= magnitude {
            current = candidate;
            exponent += 1u64 << j;
        }
    }
    exponent + 1
}

fn check_bit_bound(observed: u64, budgets: &Budgets) -> Result<(), BudgetExceeded> {
    if observed > budgets.max_coefficient_bits {
        return Err(BudgetExceeded {
            kind: BudgetKind::MaxCoefficientBits,
            limit: budgets.max_coefficient_bits,
            observed,
        });
    }
    Ok(())
}

fn check_int_bits(value: &ExactInt, budgets: &Budgets) -> Result<(), BudgetExceeded> {
    check_bit_bound(bit_length(value), budgets)
}

fn check_fraction_bits(value: &Fraction, budgets: &Budgets) -> Result<(), BudgetExceeded> {
    check_int_bits(value.numerator(), budgets)?;
    check_int_bits(value.denominator(), budgets)
}

fn check_fraction_bounds(
    numerator_bound: u64,
    denominator_bound: u64,
    budgets: &Budgets,
) -> Result<(), BudgetExceeded> {
    check_bit_bound(numerator_bound.max(denominator_bound), budgets)
}

/// A cheap upper bound on `bit_length(a * b)` that never forms the product.
///
/// Multiplication by `0` is `0` (bit-length 0) and multiplication by `+/-1`
/// preserves the other operand's bit-length; otherwise
/// `bit_length(a) + bit_length(b)` is a sound bound because
/// `|a| < 2^p` and `|b| < 2^q` imply `|a*b| < 2^(p+q)`.
fn product_bit_bound(a: &ExactInt, b: &ExactInt) -> u64 {
    if a.is_zero() || b.is_zero() {
        return 0;
    }
    if a.is_one() || a.is_minus_one() {
        return bit_length(b);
    }
    if b.is_one() || b.is_minus_one() {
        return bit_length(a);
    }
    bit_length(a) + bit_length(b)
}

impl Fraction {
    /// `(numerator, denominator)` bit-length upper bounds for `self * other`.
    fn mul_bit_bounds(&self, other: &Fraction) -> (u64, u64) {
        (
            product_bit_bound(self.numerator(), other.numerator()),
            product_bit_bound(self.denominator(), other.denominator()),
        )
    }

    /// `(numerator, denominator)` bit-length upper bounds for `self +/- other`.
    fn add_bit_bounds(&self, other: &Fraction) -> (u64, u64) {
        let left = product_bit_bound(self.numerator(), other.denominator());
        let right = product_bit_bound(other.numerator(), self.denominator());
        let numerator = match (left, right) {
            (0, bound) | (bound, 0) => bound,
            (left, right) => left.max(right) + 1,
        };
        let denominator = product_bit_bound(self.denominator(), other.denominator());
        (numerator, denominator)
    }

    /// `(numerator, denominator)` bit-length upper bounds for `self / other`;
    /// `other` must be nonzero.
    fn div_bit_bounds(&self, other: &Fraction) -> (u64, u64) {
        (
            product_bit_bound(self.numerator(), other.denominator()),
            product_bit_bound(self.denominator(), other.numerator()),
        )
    }

    /// `self * other`, refusing before the product when its bit-length bound
    /// exceeds the budget.
    fn checked_mul(&self, other: &Fraction, budgets: &Budgets) -> Result<Fraction, BudgetExceeded> {
        if self.is_zero() || other.is_zero() {
            let result = Fraction::zero();
            check_fraction_bits(&result, budgets)?;
            return Ok(result);
        }
        let (numerator_bound, denominator_bound) = self.mul_bit_bounds(other);
        check_fraction_bounds(numerator_bound, denominator_bound, budgets)?;
        let result = self.mul(other);
        check_fraction_bits(&result, budgets)?;
        Ok(result)
    }

    /// `self + other`, refusing before the operation when its bit-length bound
    /// exceeds the budget.
    fn checked_add(&self, other: &Fraction, budgets: &Budgets) -> Result<Fraction, BudgetExceeded> {
        let (numerator_bound, denominator_bound) = self.add_bit_bounds(other);
        check_fraction_bounds(numerator_bound, denominator_bound, budgets)?;
        let result = self.add(other);
        check_fraction_bits(&result, budgets)?;
        Ok(result)
    }

    /// `self - other`, refusing before the operation when its bit-length bound
    /// exceeds the budget.
    fn checked_sub(&self, other: &Fraction, budgets: &Budgets) -> Result<Fraction, BudgetExceeded> {
        self.checked_add(&other.neg(), budgets)
    }

    /// `self / other`, refusing before the division when its bit-length bound
    /// exceeds the budget; `None` when `other` is zero.
    fn checked_div(
        &self,
        other: &Fraction,
        budgets: &Budgets,
    ) -> Result<Option<Fraction>, BudgetExceeded> {
        if other.is_zero() {
            return Ok(None);
        }
        if self.is_zero() {
            let result = Fraction::zero();
            check_fraction_bits(&result, budgets)?;
            return Ok(Some(result));
        }
        if self == other {
            let result = Fraction::one();
            check_fraction_bits(&result, budgets)?;
            return Ok(Some(result));
        }
        let (numerator_bound, denominator_bound) = self.div_bit_bounds(other);
        check_fraction_bounds(numerator_bound, denominator_bound, budgets)?;
        let result = self.div(other).expect("nonzero divisor");
        check_fraction_bits(&result, budgets)?;
        Ok(Some(result))
    }
}

/// Work counters shared by every elimination phase of one certificate search.
#[derive(Default)]
struct EliminationWork {
    eliminations: u64,
    fill_in: u64,
}

fn charge_elimination(work: &mut EliminationWork, budgets: &Budgets) -> Result<(), BudgetExceeded> {
    let observed = work.eliminations.saturating_add(1);
    if observed > budgets.max_eliminations {
        return Err(BudgetExceeded {
            kind: BudgetKind::MaxEliminations,
            limit: budgets.max_eliminations,
            observed,
        });
    }
    work.eliminations = observed;
    Ok(())
}

fn charge_fill_in(work: &mut EliminationWork, budgets: &Budgets) -> Result<(), BudgetExceeded> {
    let observed = work.fill_in.saturating_add(1);
    if observed > budgets.max_fill_in {
        return Err(BudgetExceeded {
            kind: BudgetKind::MaxFillIn,
            limit: budgets.max_fill_in,
            observed,
        });
    }
    work.fill_in = observed;
    Ok(())
}

/// Project a form onto the shared atom order as a sparse row.
///
/// Atom slots are `0..atom_count`; the constant, when present, is the last slot.
fn sparse_row(
    form: &LinearForm,
    atom_index: &BTreeMap<String, usize>,
    include_const: bool,
    atom_count: usize,
) -> SparseRow {
    let mut row = SparseRow::new();
    for (name, coefficient) in &form.terms {
        if coefficient.is_zero() {
            continue;
        }
        let index = *atom_index.get(name).expect("atom is indexed");
        row.insert(index, coefficient.clone());
    }
    if include_const && !form.constant.is_zero() {
        row.insert(atom_count, form.constant.clone());
    }
    row
}

/// Compute the rank of sparse `rows` over QQ, given the shared atom order.
///
/// This is Gauss-Jordan elimination restricted to the nonzero entries: a column
/// is visited once, its pivot row is normalised, and every other row with a
/// nonzero entry in that column is cleared.  Nothing is allocated for the zeros,
/// and each new coefficient is checked against the bit-length budget.
fn rank_rows_sparse(
    rows: &[SparseRow],
    width: usize,
    budgets: &Budgets,
    work: &mut EliminationWork,
) -> Result<usize, BudgetExceeded> {
    let mut a: Vec<SparseRow> = rows.to_vec();
    let nrows = a.len();
    let mut rank = 0usize;
    for col in 0..width {
        let pivot = (rank..nrows).find(|&r| a[r].get(&col).is_some_and(|v| !v.is_zero()));
        let Some(pivot) = pivot else { continue };
        a.swap(rank, pivot);
        let pivot_value = a[rank].get(&col).cloned().expect("pivot is nonzero");
        let pivot_terms: Vec<(usize, Fraction)> = a[rank]
            .iter()
            .map(|(&index, value)| (index, value.clone()))
            .collect();
        let mut normalized = SparseRow::new();
        for (index, value) in pivot_terms {
            let reduced = value
                .checked_div(&pivot_value, budgets)?
                .expect("nonzero pivot");
            if !reduced.is_zero() {
                normalized.insert(index, reduced);
            }
        }
        a[rank] = normalized;
        for r in 0..nrows {
            if r == rank {
                continue;
            }
            let Some(factor) = a[r].get(&col).cloned() else {
                continue;
            };
            if factor.is_zero() {
                continue;
            }
            let pivot_terms: Vec<(usize, Fraction)> = a[rank]
                .iter()
                .map(|(&index, value)| (index, value.clone()))
                .collect();
            for (index, value) in pivot_terms {
                charge_elimination(work, budgets)?;
                if !a[r].contains_key(&index) && !value.is_zero() {
                    // The row lacks this column and `factor * value` is nonzero,
                    // so the update inserts a new nonzero entry (fill-in).
                    charge_fill_in(work, budgets)?;
                }
                let term = factor.checked_mul(&value, budgets)?;
                let previous = a[r].get(&index).cloned().unwrap_or_default();
                let updated = previous.checked_sub(&term, budgets)?;
                if updated.is_zero() {
                    a[r].remove(&index);
                } else {
                    a[r].insert(index, updated);
                }
            }
        }
        rank += 1;
        if rank == nrows {
            break;
        }
    }
    Ok(rank)
}

/// Solve `mat * x = rhs` over QQ, returning the (free-variables-zero) solution
/// `x : len == ncols`, or `None` when the system is inconsistent.
///
/// The rows are sparse over the `ncols` variables.  The right-hand side is dense
/// in principle but has one entry per row, and every produced coefficient is
/// budget-checked.
fn solve_linear_sparse(
    mut mat: Vec<SparseRow>,
    mut rhs: Vec<Fraction>,
    ncols: usize,
    budgets: &Budgets,
    work: &mut EliminationWork,
) -> Result<Option<Vec<Fraction>>, BudgetExceeded> {
    let nrows = mat.len();
    let mut pivot_cols = Vec::new();
    let mut rank = 0usize;
    for col in 0..ncols {
        let pivot = (rank..nrows).find(|&r| mat[r].get(&col).is_some_and(|v| !v.is_zero()));
        let Some(pivot) = pivot else { continue };
        mat.swap(rank, pivot);
        rhs.swap(rank, pivot);
        let pivot_value = mat[rank].get(&col).cloned().expect("pivot is nonzero");
        let pivot_terms: Vec<(usize, Fraction)> = mat[rank]
            .iter()
            .map(|(&index, value)| (index, value.clone()))
            .collect();
        let mut normalized = SparseRow::new();
        for (index, value) in pivot_terms {
            let reduced = value
                .checked_div(&pivot_value, budgets)?
                .expect("nonzero pivot");
            if !reduced.is_zero() {
                normalized.insert(index, reduced);
            }
        }
        mat[rank] = normalized;
        rhs[rank] = rhs[rank]
            .checked_div(&pivot_value, budgets)?
            .expect("nonzero pivot");
        for r in 0..nrows {
            if r == rank {
                continue;
            }
            let Some(factor) = mat[r].get(&col).cloned() else {
                continue;
            };
            if factor.is_zero() {
                continue;
            }
            let pivot_terms: Vec<(usize, Fraction)> = mat[rank]
                .iter()
                .map(|(&index, value)| (index, value.clone()))
                .collect();
            for (index, value) in pivot_terms {
                charge_elimination(work, budgets)?;
                if !mat[r].contains_key(&index) && !value.is_zero() {
                    // The row lacks this column and `factor * value` is nonzero,
                    // so the update inserts a new nonzero entry (fill-in).
                    charge_fill_in(work, budgets)?;
                }
                let term = factor.checked_mul(&value, budgets)?;
                let previous = mat[r].get(&index).cloned().unwrap_or_default();
                let updated = previous.checked_sub(&term, budgets)?;
                if updated.is_zero() {
                    mat[r].remove(&index);
                } else {
                    mat[r].insert(index, updated);
                }
            }
            let term = factor.checked_mul(&rhs[rank], budgets)?;
            let updated = rhs[r].checked_sub(&term, budgets)?;
            rhs[r] = updated;
        }
        pivot_cols.push(col);
        rank += 1;
        if rank == nrows {
            break;
        }
    }
    // Consistency: a zero row with a nonzero right-hand side is a contradiction.
    for r in 0..nrows {
        if mat[r].is_empty() && !rhs[r].is_zero() {
            return Ok(None);
        }
    }
    let mut x = vec![Fraction::zero(); ncols];
    for (row, &col) in pivot_cols.iter().enumerate() {
        x[col] = rhs[row].clone();
    }
    Ok(Some(x))
}

/// Search for a linear-combination certificate, enforcing explicit budgets.
///
/// The facts and the target are linear forms over the same atom space (the
/// constant is an extra column).  The result records the rank pair and, when
/// the target enters the span, the exact rational `lambda` and the
/// denominator-cleared integer certificate `mu = D * lambda`.
///
/// `Err(BudgetExceeded { .. })` is returned *before* an over-budget coefficient
/// is materialised, so a pathological system cannot allocate without bound.
pub fn find_certificate_with_budgets(
    facts: &[LinearForm],
    target: &LinearForm,
    budgets: &Budgets,
) -> Result<Certificate, BudgetExceeded> {
    let mut all: Vec<&LinearForm> = facts.iter().collect();
    all.push(target);
    let (atoms, include_const) = LinearForm::ordered_atoms(&all);
    let width = atoms.len() + usize::from(include_const);
    if atoms.len() as u64 > budgets.max_atoms {
        return Err(BudgetExceeded {
            kind: BudgetKind::MaxAtoms,
            limit: budgets.max_atoms,
            observed: atoms.len() as u64,
        });
    }
    if facts.len() as u64 > budgets.max_rows {
        return Err(BudgetExceeded {
            kind: BudgetKind::MaxRows,
            limit: budgets.max_rows,
            observed: facts.len() as u64,
        });
    }
    if width as u64 > budgets.max_rows {
        return Err(BudgetExceeded {
            kind: BudgetKind::MaxRows,
            limit: budgets.max_rows,
            observed: width as u64,
        });
    }
    let atom_index: BTreeMap<String, usize> = atoms
        .iter()
        .enumerate()
        .map(|(index, atom)| (atom.clone(), index))
        .collect();
    let fact_rows: Vec<SparseRow> = facts
        .iter()
        .map(|fact| sparse_row(fact, &atom_index, include_const, atoms.len()))
        .collect();
    let mut work = EliminationWork::default();
    let rank_facts = rank_rows_sparse(&fact_rows, width, budgets, &mut work)?;

    let mut augmented = fact_rows.clone();
    augmented.push(sparse_row(target, &atom_index, include_const, atoms.len()));
    let rank_with_target = rank_rows_sparse(&augmented, width, budgets, &mut work)?;

    let mut cert = Certificate {
        rank_facts,
        rank_with_target,
        rational_lambda: None,
        lambda: None,
        denominator: ExactInt::one(),
        eliminations: work.eliminations,
        fill_in: work.fill_in,
        budget_exceeded: None,
    };
    if rank_facts != rank_with_target {
        return Ok(cert);
    }

    // Solve A^T lambda = e : for each atom (row), sum_i A[i][atom] lambda_i
    // = target[atom].  The sparse rows are indexed by fact slot.
    let nfacts = facts.len();
    let mut mat: Vec<SparseRow> = Vec::with_capacity(width);
    let mut rhs: Vec<Fraction> = Vec::with_capacity(width);
    for col in 0..width {
        let mut row = SparseRow::new();
        for (index, fact_row) in fact_rows.iter().enumerate() {
            if let Some(value) = fact_row.get(&col) {
                if !value.is_zero() {
                    row.insert(index, value.clone());
                }
            }
        }
        mat.push(row);
        rhs.push(augmented[nfacts].get(&col).cloned().unwrap_or_default());
    }
    let Some(lambda) = solve_linear_sparse(mat, rhs, nfacts, budgets, &mut work)? else {
        cert.eliminations = work.eliminations;
        cert.fill_in = work.fill_in;
        return Ok(cert);
    };

    // Clear the common denominator: D * target = sum_i (D * lambda_i) * fact_i.
    let denominator = common_denominator(&lambda, budgets)?;
    let scaled: Option<Vec<ExactInt>> = lambda
        .iter()
        .map(|coefficient| coefficient.to_scaled_integer(&denominator))
        .collect();
    if let Some(mu) = scaled {
        for value in &mu {
            check_int_bits(value, budgets)?;
        }
        cert.lambda = Some(mu);
        cert.denominator = denominator;
    }
    cert.rational_lambda = Some(lambda);
    cert.eliminations = work.eliminations;
    cert.fill_in = work.fill_in;
    Ok(cert)
}

/// Search for a linear-combination certificate with the default budgets.
///
/// A budget stop is reported on [`Certificate::budget_exceeded`] (and makes
/// [`Certificate::in_span`] false) rather than as an error, so the historical
/// `Certificate`-returning entry point keeps its shape.
pub fn find_certificate(facts: &[LinearForm], target: &LinearForm) -> Certificate {
    find_certificate_with_budgets(facts, target, &Budgets::default())
        .unwrap_or_else(Certificate::from_budget)
}

// ---------------------------------------------------------------------------
// Obstruction witnesses (T11.105.4)
// ---------------------------------------------------------------------------
//
// When the target `e` is not in the row span of the fact matrix `A`, the
// certificate search only reports `rank_with_target > rank_facts`.  The
// obstruction API turns that negative answer into an exact rational witness
// `v` in the right nullspace of `A` (`A v = 0`) with `e^T v != 0`, plus a typed
// classification derived only from evidence the data actually carries.

/// An exact rational obstruction witness `v` for an out-of-span target.
///
/// Rows are the facts (and the target) over the columns `atoms + constant`.
/// The witness holds the nonzero atom coordinates in sorted atom order and the
/// constant-column coordinate separately (zero unless a form carried a nonzero
/// constant).  It satisfies, exactly over QQ,
///
/// ```text
///     fact_i · v = 0   for every fact i,
///     target · v = target_dot != 0.
/// ```
#[derive(Clone, Debug, PartialEq, Eq)]
#[must_use]
pub struct ObstructionWitness {
    /// The nonzero atom entries of `v`, sorted by atom name.
    pub vector: Vec<(String, Fraction)>,
    /// The constant-column entry of `v` (zero unless a form had a constant).
    pub constant: Fraction,
    /// The exact nonzero inner product `e^T v`.
    pub target_dot: Fraction,
    /// Elimination update steps used to construct the witness.
    pub eliminations: u64,
    /// Fill-in entries created while constructing the witness.
    pub fill_in: u64,
}

impl ObstructionWitness {
    /// The coordinate of `atom` in `v` (zero when absent).
    pub fn coordinate(&self, atom: &str) -> Fraction {
        self.vector
            .iter()
            .find(|(name, _)| name == atom)
            .map(|(_, coefficient)| coefficient.clone())
            .unwrap_or_default()
    }

    /// The exact inner product of a linear form's row with `v`.
    pub fn dot(&self, form: &LinearForm) -> Fraction {
        let mut total = form.constant().mul(&self.constant);
        for (atom, coefficient) in &self.vector {
            total = total.add(&form.coefficient(atom).mul(coefficient));
        }
        total
    }

    /// Independently check `A v = 0` for every fact and `e^T v != 0`.
    pub fn satisfies(&self, facts: &[LinearForm], target: &LinearForm) -> bool {
        !self.target_dot.is_zero()
            && self.target_dot == self.dot(target)
            && facts.iter().all(|fact| self.dot(fact).is_zero())
    }

    /// The atom names carrying a nonzero coordinate, in sorted order.
    pub fn support(&self) -> Vec<&str> {
        self.vector.iter().map(|(atom, _)| atom.as_str()).collect()
    }

    /// A stable text rendering of the witness.
    pub fn render(&self) -> String {
        let mut parts: Vec<String> = self
            .vector
            .iter()
            .map(|(atom, coefficient)| format!("{} * {atom}", render_fraction(coefficient)))
            .collect();
        if !self.constant.is_zero() {
            parts.push(format!("{} * 1", render_fraction(&self.constant)));
        }
        if parts.is_empty() {
            parts.push("0".to_string());
        }
        format!(
            "v = {}; e^T v = {}",
            parts.join(" + "),
            render_fraction(&self.target_dot)
        )
    }
}

fn render_fraction(value: &Fraction) -> String {
    if value.denominator().is_one() {
        format!("{}", value.numerator())
    } else {
        format!("{}/{}", value.numerator(), value.denominator())
    }
}

/// The actionable class of a linear obstruction.
///
/// The linear data alone does not know routine semantics, so classification
/// uses only: a caller's explicit context, the structural fact that a witness
/// atom is absent from every fact, and documented atom-name tokens for the
/// decoded arithmetic vocabulary.  When no such evidence exists the result is
/// [`ObstructionClass::Unclassified`], never a guess.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ObstructionClass {
    /// A witness atom occurs in the target but in no fact: a machine-state
    /// relation needed to constrain it is missing from the fact matrix.
    MissingMachineStateRelation,
    /// A witness atom is a carry/borrow/bit-value atom, so the carried value is
    /// not represented linearly across the target.
    InsufficientCarryRepresentation,
    /// A witness atom is a product/accumulator/overflow word atom, so a word
    /// or accumulator bound (or the word's defining relation) is missing.
    MissingAccumulatorBound,
    /// The caller tagged a witness atom as lost at phase composition, or it
    /// carries state-version/phase markers (`@0`, `@1`, `phase`, `stage`).
    DependencyLostAtComposition,
    /// Explicitly outside the linear fragment (nonlinear/residual boundary or
    /// caller-declared), not a linear-information gap.
    NonlinearOrOutsideFragment,
    /// Linear insufficiency with no deterministic semantic evidence; the
    /// witness is still valid, but the category is not guessed.
    Unclassified,
}

/// Caller-supplied semantic context for obstruction classification.
///
/// It is intentionally explicit: nothing is inferred beyond the documented
/// rules in [`classify_obstruction`].
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ObstructionContext {
    /// True when the caller has established that the obligation is nonlinear or
    /// otherwise outside the linear fragment.
    pub nonlinear: bool,
    /// Per-atom class tags supplied by the caller.  A tag is consulted only
    /// when that atom has a nonzero coordinate in the witness vector.
    pub atom_classes: BTreeMap<String, ObstructionClass>,
}

impl ObstructionContext {
    /// Tag `atom` with an explicit class.
    pub fn with_atom_class(mut self, atom: &str, class: ObstructionClass) -> ObstructionContext {
        self.atom_classes.insert(atom.to_string(), class);
        self
    }

    /// Mark the obligation as nonlinear / outside the linear fragment.
    pub fn outside_linear_fragment(mut self) -> ObstructionContext {
        self.nonlinear = true;
        self
    }
}

/// A certified obstruction: exact witness plus its deterministic class.
#[derive(Clone, Debug, PartialEq, Eq)]
#[must_use]
pub struct Obstruction {
    /// The exact rational witness `v`.
    pub witness: ObstructionWitness,
    /// The deterministic class selected by [`classify_obstruction`].
    pub class: ObstructionClass,
    /// The rule and evidence that selected `class` (stable diagnostic text).
    pub rule: String,
}

/// Why an obstruction could not be returned.
///
/// A budget stop is NOT out-of-span: `Ok(None)` means in span, while
/// `Err(ObstructionRefusal::Budget(_))` means the search stopped without
/// deciding.  `OutsideLinearFragment` is the typed boundary for a polynomial/
/// `Z[B]` relation that cannot be represented over QQ.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ObstructionRefusal {
    /// A certificate budget stopped witness construction.
    Budget(BudgetExceeded),
    /// The source relation lies outside the rational linear-form fragment.
    OutsideLinearFragment { detail: String },
}

impl ObstructionRefusal {
    /// The obstruction class a non-budget refusal names, when it names one.
    pub fn class(&self) -> Option<ObstructionClass> {
        match self {
            ObstructionRefusal::Budget(_) => None,
            ObstructionRefusal::OutsideLinearFragment { .. } => {
                Some(ObstructionClass::NonlinearOrOutsideFragment)
            }
        }
    }
}

impl std::fmt::Display for ObstructionRefusal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ObstructionRefusal::Budget(err) => {
                write!(f, "obstruction search exceeded budget {:?}", err)
            }
            ObstructionRefusal::OutsideLinearFragment { detail } => {
                write!(f, "relation is outside the linear fragment: {detail}")
            }
        }
    }
}

/// Compute an exact rational obstruction witness with explicit budgets.
///
/// Returns `Ok(None)` when `target` is in the row span of `facts` (equivalently
/// no `v` with `A v = 0` and `e^T v != 0` exists), `Ok(Some(witness))` when it
/// is not, and `Err(ObstructionRefusal::Budget(_))` when a budget stopped the
/// count.  The system solved is `A v = 0`, `e^T v = 1`; the free-variables-zero
/// solution is an exact witness with `target_dot == 1`.
///
/// The atom, row, coefficient-bit, elimination and fill-in ceilings match
/// [`find_certificate_with_budgets`] (the atom order is the same, including the
/// constant column when any form carries a constant).
pub fn obstruction_witness_with_budgets(
    facts: &[LinearForm],
    target: &LinearForm,
    budgets: &Budgets,
) -> Result<Option<ObstructionWitness>, ObstructionRefusal> {
    let mut all: Vec<&LinearForm> = facts.iter().collect();
    all.push(target);
    let (atoms, include_const) = LinearForm::ordered_atoms(&all);
    let width = atoms.len() + usize::from(include_const);
    if atoms.len() as u64 > budgets.max_atoms {
        return Err(ObstructionRefusal::Budget(BudgetExceeded {
            kind: BudgetKind::MaxAtoms,
            limit: budgets.max_atoms,
            observed: atoms.len() as u64,
        }));
    }
    if facts.len() as u64 > budgets.max_rows {
        return Err(ObstructionRefusal::Budget(BudgetExceeded {
            kind: BudgetKind::MaxRows,
            limit: budgets.max_rows,
            observed: facts.len() as u64,
        }));
    }
    if width as u64 > budgets.max_rows {
        return Err(ObstructionRefusal::Budget(BudgetExceeded {
            kind: BudgetKind::MaxRows,
            limit: budgets.max_rows,
            observed: width as u64,
        }));
    }
    let atom_index: BTreeMap<String, usize> = atoms
        .iter()
        .enumerate()
        .map(|(index, atom)| (atom.clone(), index))
        .collect();
    let mut matrix: Vec<SparseRow> = facts
        .iter()
        .map(|fact| sparse_row(fact, &atom_index, include_const, atoms.len()))
        .collect();
    let mut rhs: Vec<Fraction> = vec![Fraction::zero(); facts.len()];
    matrix.push(sparse_row(target, &atom_index, include_const, atoms.len()));
    rhs.push(Fraction::one());
    let mut work = EliminationWork::default();
    let solution = match solve_linear_sparse(matrix, rhs, width, budgets, &mut work) {
        Ok(solution) => solution,
        Err(err) => return Err(ObstructionRefusal::Budget(err)),
    };
    let Some(solution) = solution else {
        return Ok(None);
    };
    let mut vector: Vec<(String, Fraction)> = Vec::new();
    for (index, atom) in atoms.iter().enumerate() {
        let coefficient = solution[index].clone();
        if !coefficient.is_zero() {
            vector.push((atom.clone(), coefficient));
        }
    }
    let constant = if include_const {
        solution[atoms.len()].clone()
    } else {
        Fraction::zero()
    };
    let mut target_dot = target.constant().mul(&constant);
    for (atom, coefficient) in &vector {
        target_dot = target_dot.add(&target.coefficient(atom).mul(coefficient));
    }
    if target_dot.is_zero() {
        // The exact solver cannot produce this for an inconsistent system; treat
        // a zero dot as an in-span result rather than fabricating a witness.
        return Ok(None);
    }
    let witness = ObstructionWitness {
        vector,
        constant,
        target_dot,
        eliminations: work.eliminations,
        fill_in: work.fill_in,
    };
    debug_assert!(
        witness.satisfies(facts, target),
        "obstruction witness must satisfy A v = 0 and e^T v != 0 exactly"
    );
    Ok(Some(witness))
}

fn obstruction_class_priority(class: ObstructionClass) -> u8 {
    match class {
        ObstructionClass::NonlinearOrOutsideFragment => 0,
        ObstructionClass::DependencyLostAtComposition => 1,
        ObstructionClass::MissingAccumulatorBound => 2,
        ObstructionClass::InsufficientCarryRepresentation => 3,
        ObstructionClass::MissingMachineStateRelation => 4,
        ObstructionClass::Unclassified => 5,
    }
}

fn contains_any_token(atom: &str, tokens: &[&str]) -> bool {
    let lower = atom.to_ascii_lowercase();
    tokens.iter().any(|token| lower.contains(token))
}

/// Deterministically classify an obstruction witness.
///
/// # Rules (evaluated in this order)
///
/// 0. `context.nonlinear` selects `NonlinearOrOutsideFragment`.
/// 1. Explicit per-atom tags in `context.atom_classes` for atoms in the witness
///    support.  If several tagged support atoms disagree, the class with the
///    highest fixed priority wins
///    (`NonlinearOrOutsideFragment` > `DependencyLostAtComposition` >
///    `MissingAccumulatorBound` > `InsufficientCarryRepresentation` >
///    `MissingMachineStateRelation`), then the lexicographically smallest atom.
/// 2. `MissingMachineStateRelation`: a support atom has a nonzero coefficient in
///    `target` and a zero coefficient in every fact.
/// 3. `InsufficientCarryRepresentation`: a support atom name contains `bitval`,
///    `carry`, or `borrow` (case-insensitive substring).
/// 4. `MissingAccumulatorBound`: a support atom name contains `prod`, `mul`,
///    `accum`, `acc_`, or `overflow` (case-insensitive substring).
/// 5. `DependencyLostAtComposition`: a support atom name contains `@0`, `@1`,
///    `phase`, or `stage` (case-insensitive substring).
/// 6. Otherwise `Unclassified`: linear insufficiency without semantic evidence.
///
/// The rule text returned alongside the class names the matching rule and atom
/// so a caller can audit the decision.
pub fn classify_obstruction(
    witness: &ObstructionWitness,
    facts: &[LinearForm],
    target: &LinearForm,
    context: &ObstructionContext,
) -> (ObstructionClass, String) {
    if context.nonlinear {
        return (
            ObstructionClass::NonlinearOrOutsideFragment,
            "context:outside_linear_fragment".to_string(),
        );
    }
    let mut support: Vec<&str> = witness
        .vector
        .iter()
        .map(|(atom, _)| atom.as_str())
        .collect();
    support.sort();
    support.dedup();

    // Rule 1: explicit caller tags on support atoms.
    let mut tagged: Option<(ObstructionClass, &str)> = None;
    for atom in &support {
        if let Some(class) = context.atom_classes.get(*atom) {
            let better = match tagged {
                None => true,
                Some((current, current_atom)) => {
                    obstruction_class_priority(*class) < obstruction_class_priority(current)
                        || (obstruction_class_priority(*class)
                            == obstruction_class_priority(current)
                            && *atom < current_atom)
                }
            };
            if better {
                tagged = Some((*class, atom));
            }
        }
    }
    if let Some((class, atom)) = tagged {
        return (class, format!("context:atom:{atom}"));
    }

    // Rule 2: a support atom constrained by no fact but needed by the target.
    for atom in &support {
        let in_target = !target.coefficient(atom).is_zero();
        let in_some_fact = facts.iter().any(|fact| !fact.coefficient(atom).is_zero());
        if in_target && !in_some_fact {
            return (
                ObstructionClass::MissingMachineStateRelation,
                format!("structural:atom-absent-from-facts:{atom}"),
            );
        }
    }

    // Rules 3-5: documented decoded-vocabulary tokens on the witness support.
    for (class, rule, tokens) in [
        (
            ObstructionClass::InsufficientCarryRepresentation,
            "name:carry-token",
            &["bitval", "carry", "borrow"][..],
        ),
        (
            ObstructionClass::MissingAccumulatorBound,
            "name:accumulator-token",
            &["prod", "mul", "accum", "acc_", "overflow"][..],
        ),
        (
            ObstructionClass::DependencyLostAtComposition,
            "name:composition-token",
            &["@0", "@1", "phase", "stage"][..],
        ),
    ] {
        if let Some(atom) = support.iter().find(|atom| contains_any_token(atom, tokens)) {
            return (class, format!("{rule}:{atom}"));
        }
    }

    (
        ObstructionClass::Unclassified,
        "linear-insufficiency:no-matching-support-evidence".to_string(),
    )
}

/// Find an obstruction with explicit budgets and classification context.
///
/// `Ok(None)` means the target is in span; `Ok(Some(_))` means it is out of
/// span with a certified witness and class; `Err(Budget(_))` is a typed budget
/// stop, distinct from both.
pub fn find_obstruction_with_budgets(
    facts: &[LinearForm],
    target: &LinearForm,
    context: &ObstructionContext,
    budgets: &Budgets,
) -> Result<Option<Obstruction>, ObstructionRefusal> {
    let Some(witness) = obstruction_witness_with_budgets(facts, target, budgets)? else {
        return Ok(None);
    };
    let (class, rule) = classify_obstruction(&witness, facts, target, context);
    Ok(Some(Obstruction {
        witness,
        class,
        rule,
    }))
}

/// Find an obstruction with the default budgets and classification context.
pub fn find_obstruction(
    facts: &[LinearForm],
    target: &LinearForm,
) -> Result<Option<Obstruction>, ObstructionRefusal> {
    find_obstruction_with_budgets(
        facts,
        target,
        &ObstructionContext::default(),
        &Budgets::default(),
    )
}

/// Find an obstruction with default budgets and an explicit context.
pub fn find_obstruction_with_context(
    facts: &[LinearForm],
    target: &LinearForm,
    context: &ObstructionContext,
) -> Result<Option<Obstruction>, ObstructionRefusal> {
    find_obstruction_with_budgets(facts, target, context, &Budgets::default())
}

// ---------------------------------------------------------------------------
// Residual-driven constraint discovery (T11.102.8 / T11.101.13)
// ---------------------------------------------------------------------------
//
// An out-of-span target is not just a refusal: the witness `v` names the
// directions the existing facts fail to constrain.  Adding the unit relation
// `atom = 0` for a support atom kills that witness coordinate and strictly
// raises the fact rank, so repeating from the new obstruction terminates.  A
// deterministic deletion pass then reduces the discovered set to an
// inclusion-minimal one whose addition makes the target derivable.

/// A single new certified relationship candidate proposed to close a linear
/// obstruction.  The candidate is a simple unit relation over the existing
/// atom vocabulary: `atom = 0` (or the constant-unit relation `1 = 0` when the
/// obstruction witness is constant-only).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RequiredRelationship {
    /// The atom pinned to zero, when this is an atom unit relation.
    pub atom: Option<String>,
    /// The relation itself, as the linear form `lhs - rhs = 0`.
    pub relation: LinearForm,
}

impl RequiredRelationship {
    /// The support atom pinned to zero, when this is an atom unit relation.
    pub fn atom(&self) -> Option<&str> {
        self.atom.as_deref()
    }

    /// The deterministic rendering of the candidate (`atom = 0` or `1 = 0`).
    pub fn render(&self) -> String {
        match &self.atom {
            Some(atom) => format!("{atom} = 0"),
            None => "1 = 0".to_string(),
        }
    }
}

/// One witness-driven step of required-relationship discovery.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RequiredRelationshipStep {
    /// 1-based discovery step.
    pub step: usize,
    /// The exact obstruction witness at this step (before adding the relation).
    pub witness: ObstructionWitness,
    /// The atom selected from the witness support (`None` for the constant unit).
    pub chosen_atom: Option<String>,
    /// The relationship added at this step.
    pub relationship: RequiredRelationship,
    /// Number of facts after adding the relationship at this step.
    pub facts_after: usize,
    /// Whether this discovered relationship survived inclusion-minimal
    /// reduction.
    pub retained_after_minimisation: bool,
}

/// A deterministic, inclusion-minimal set of new certified relationships whose
/// addition makes the target derivable from the facts.
#[derive(Clone, Debug, PartialEq, Eq)]
#[must_use]
pub struct RequiredRelationships {
    /// The exact obstruction of the original facts/target (witness/class/rule).
    pub obstruction: Obstruction,
    /// The inclusion-minimal new relationships, in deterministic discovery order.
    pub relationships: Vec<RequiredRelationship>,
    /// The witness-driven discovery trace (before minimisation).
    pub trace: Vec<RequiredRelationshipStep>,
    /// Verified: the augmented system derives the target and removing any
    /// single relationship leaves the target out of span.
    pub is_minimal: bool,
}

impl RequiredRelationships {
    /// The candidate relations in deterministic discovery order.
    pub fn relations(&self) -> impl Iterator<Item = &LinearForm> {
        self.relationships
            .iter()
            .map(|relationship| &relationship.relation)
    }
}

fn atom_unit_relationship(atom: &str) -> RequiredRelationship {
    let mut relation = LinearForm::zero();
    relation.atom(atom, Fraction::one());
    RequiredRelationship {
        atom: Some(atom.to_string()),
        relation,
    }
}

fn constant_unit_relationship() -> RequiredRelationship {
    RequiredRelationship {
        atom: None,
        relation: LinearForm::zero().with_constant(Fraction::one()),
    }
}

/// Exact yes/no span check used by discovery and minimality verification.
fn target_in_linear_span(
    facts: &[LinearForm],
    target: &LinearForm,
    budgets: &Budgets,
) -> Result<bool, ObstructionRefusal> {
    match find_certificate_with_budgets(facts, target, budgets) {
        Ok(certificate) => Ok(certificate.in_span()),
        Err(err) => Err(ObstructionRefusal::Budget(err)),
    }
}

/// Discover the minimal set of new certified relationships that makes
/// `target` derivable from `facts`, with explicit budgets and classification
/// context.
///
/// `Ok(None)` means the target is already in the span of `facts`.  Otherwise
/// the result carries the exact initial [`Obstruction`] and an
/// inclusion-minimal set of unit relationships `atom = 0` (chosen
/// deterministically from the sorted witness support, one per discovery step,
/// then reduced by a deterministic deletion pass).  A budget stop propagates
/// as [`ObstructionRefusal::Budget`].
pub fn required_relationships_with_context_and_budgets(
    facts: &[LinearForm],
    target: &LinearForm,
    context: &ObstructionContext,
    budgets: &Budgets,
) -> Result<Option<RequiredRelationships>, ObstructionRefusal> {
    let Some(initial_obstruction) = find_obstruction_with_budgets(facts, target, context, budgets)?
    else {
        return Ok(None);
    };

    let mut augmented_facts: Vec<LinearForm> = facts.to_vec();
    let mut relationships: Vec<RequiredRelationship> = Vec::new();
    let mut added_atoms: BTreeSet<String> = BTreeSet::new();
    let mut added_constant = false;
    let mut trace: Vec<RequiredRelationshipStep> = Vec::new();
    let mut pending_obstruction = Some(initial_obstruction.clone());
    let mut step = 0usize;

    loop {
        let obstruction = match pending_obstruction.take() {
            Some(obstruction) => obstruction,
            None => {
                match find_obstruction_with_budgets(&augmented_facts, target, context, budgets)? {
                    Some(obstruction) => obstruction,
                    None => break,
                }
            }
        };
        let mut support: Vec<String> = obstruction
            .witness
            .support()
            .into_iter()
            .map(str::to_string)
            .collect();
        support.sort();
        support.dedup();
        let next_atom = support.into_iter().find(|atom| !added_atoms.contains(atom));
        let relationship = if let Some(atom) = next_atom {
            added_atoms.insert(atom.clone());
            atom_unit_relationship(&atom)
        } else if !obstruction.witness.constant.is_zero() && !added_constant {
            added_constant = true;
            constant_unit_relationship()
        } else {
            // Unreachable for a valid obstruction witness: a nonzero witness
            // must carry either a support atom not yet added or a nonzero
            // constant coordinate.  Stop rather than loop or panic; the
            // verification below records `is_minimal = false`.
            break;
        };
        step += 1;
        augmented_facts.push(relationship.relation.clone());
        trace.push(RequiredRelationshipStep {
            step,
            witness: obstruction.witness,
            chosen_atom: relationship.atom.clone(),
            relationship: relationship.clone(),
            facts_after: augmented_facts.len(),
            retained_after_minimisation: true,
        });
        relationships.push(relationship);
    }

    // Deterministic deletion pass: remove any relation whose removal keeps the
    // target in span.  Monotonicity of the span makes one pass inclusion-minimal.
    let mut index = 0usize;
    while index < relationships.len() {
        let mut trial: Vec<LinearForm> = facts.to_vec();
        for (other, relationship) in relationships.iter().enumerate() {
            if other != index {
                trial.push(relationship.relation.clone());
            }
        }
        if target_in_linear_span(&trial, target, budgets)? {
            relationships.remove(index);
        } else {
            index += 1;
        }
    }

    // Verify minimality from scratch and record retention in the trace.
    let mut augmented: Vec<LinearForm> = facts.to_vec();
    augmented.extend(relationships.iter().map(|r| r.relation.clone()));
    let augmented_in_span = target_in_linear_span(&augmented, target, budgets)?;
    let mut is_minimal = augmented_in_span;
    if is_minimal {
        for removal in 0..relationships.len() {
            let mut without: Vec<LinearForm> = facts.to_vec();
            for (other, relationship) in relationships.iter().enumerate() {
                if other != removal {
                    without.push(relationship.relation.clone());
                }
            }
            if target_in_linear_span(&without, target, budgets)? {
                is_minimal = false;
                break;
            }
        }
    }
    for step_record in &mut trace {
        step_record.retained_after_minimisation = relationships
            .iter()
            .any(|relationship| relationship == &step_record.relationship);
    }

    Ok(Some(RequiredRelationships {
        obstruction: initial_obstruction,
        relationships,
        trace,
        is_minimal,
    }))
}

/// Discover the minimal set of new certified relationships that makes
/// `target` derivable from `facts`, with explicit budgets.
pub fn required_relationships_with_budgets(
    facts: &[LinearForm],
    target: &LinearForm,
    budgets: &Budgets,
) -> Result<Option<RequiredRelationships>, ObstructionRefusal> {
    required_relationships_with_context_and_budgets(
        facts,
        target,
        &ObstructionContext::default(),
        budgets,
    )
}

/// Discover the minimal set of new certified relationships that makes
/// `target` derivable from `facts`, with default budgets and explicit context.
pub fn required_relationships_with_context(
    facts: &[LinearForm],
    target: &LinearForm,
    context: &ObstructionContext,
) -> Result<Option<RequiredRelationships>, ObstructionRefusal> {
    required_relationships_with_context_and_budgets(facts, target, context, &Budgets::default())
}

/// Discover the minimal set of new certified relationships that makes
/// `target` derivable from `facts`, with the default budgets.
pub fn required_relationships(
    facts: &[LinearForm],
    target: &LinearForm,
) -> Result<Option<RequiredRelationships>, ObstructionRefusal> {
    required_relationships_with_budgets(facts, target, &Budgets::default())
}

/// Render `sum_i mu_i * (fact_i)` as an infix HOL ring expression.
///
/// `facts` are the HOL text of each fact's `lhs - rhs` (or any linear form).
/// The coefficients are the certificate's integer numerators `mu`, so a scaled
/// certificate renders the right-hand side of `D * e = sum_i mu_i * f_i`.
/// Negative coefficients use binary `-`, so the expression is a plain ring term
/// that `REAL_POLY_CONV` / `REAL_RING` normalise without search.
pub fn render_combination(cert: &Certificate, facts: &[String]) -> Option<String> {
    let lambda = cert.lambda.as_ref()?;
    if lambda.len() != facts.len() {
        return None;
    }
    let mut out = String::new();
    let mut first = true;
    for (coeff, fact) in lambda.iter().zip(facts.iter()) {
        if coeff.is_zero() {
            continue;
        }
        let negative = coeff.is_negative();
        let magnitude = coeff.abs();
        if first {
            if negative {
                out.push('-');
            }
            first = false;
        } else if negative {
            out.push_str(" - ");
        } else {
            out.push_str(" + ");
        }
        out.push_str(&format!("({magnitude}) * ({fact})"));
    }
    if first {
        Some("0".to_string())
    } else {
        Some(out)
    }
}

/// Render the whole scaled certificate `D * (target) = sum_i mu_i * (fact_i)`.
///
/// Both sides are plain ring terms, so the equality is closed by `REAL_RING`
/// after one instantiation of each fact.  For `D = 1` this still prints
/// `1 * (target) = ...`; [`Certificate::is_unscaled`] selects the unscaled form.
pub fn render_scaled_certificate(
    cert: &Certificate,
    target: &str,
    facts: &[String],
) -> Option<String> {
    let combination = render_combination(cert, facts)?;
    Some(format!(
        "({}) * ({target}) = {combination}",
        cert.denominator
    ))
}

/// Render the kernel conclusion that discharges a scaled certificate.
///
/// The scaled certificate supplies `D * e = 0` with `D > 0`.  For `D > 1` the
/// conclusion is `EQ_MULT_LCANCEL` (see [`conclusion_lemma`]) instantiated at
/// `x = D`, `y = e`, `z = 0`; for `D = 1` the identity is already `e = 0`.
pub fn render_conclusion_step(cert: &Certificate, target: &str) -> Option<String> {
    cert.lambda.as_ref()?;
    if cert.is_unscaled() {
        return Some(format!("{target} = 0"));
    }
    Some(format!(
        "{}: (D) * ({target}) = 0 /\\ D = {} > 0 ==> {target} = 0",
        conclusion_lemma(),
        cert.denominator
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pow2(k: u32) -> ExactInt {
        let mut acc = ExactInt::one();
        let two = ExactInt::from_i64(2);
        for _ in 0..k {
            acc = acc.mul(&two);
        }
        acc
    }

    fn rat(v: i64) -> Fraction {
        Fraction::from_i64(v)
    }

    fn big(v: ExactInt) -> Fraction {
        Fraction::from_exact_int(v)
    }

    fn fact(terms: &[(&str, Fraction)]) -> LinearForm {
        let mut f = LinearForm::zero();
        for (atom, coeff) in terms {
            f.atom(atom, coeff.clone());
        }
        f
    }

    /// `sum_i coeffs[i] * facts[i]` as a form (used for exact reconstruction).
    fn combine(facts: &[LinearForm], coeffs: &[ExactInt]) -> LinearForm {
        let mut out = LinearForm::zero();
        for (coefficient, fact) in coeffs.iter().zip(facts.iter()) {
            // out += coefficient * fact  <=>  out -= (-coefficient) * fact
            let negated = Fraction::from_exact_int(coefficient.neg());
            out = out.sub(&fact.scale(&negated));
        }
        out
    }

    /// The private-corpus multiplier fold, n = 4, as decoded:
    /// product pins `T*h_i + d_i = u_i*C` and the borrow chain.  The telescoped
    /// relation is a rational — indeed integer — linear combination of exactly
    /// these equations.
    fn fold_facts(n: usize) -> (Vec<LinearForm>, LinearForm, ExactInt, ExactInt) {
        let t = pow2(64);
        let c = ExactInt::from_u128(0x1_0000_0009);
        let p = pow2(64 * n as u32).sub(&c);
        let tpow = |k: u32| big(pow2(64 * k));
        let mut facts = Vec::new();
        // product pins
        facts.push(fact(&[
            ("h0", tpow(1)),
            ("x0", rat(1)),
            ("u0", big(c.neg())),
        ]));
        for i in 1..n {
            facts.push(fact(&[
                (&format!("h{i}"), tpow(1)),
                (&format!("d{i}"), rat(1)),
                (&format!("u{i}"), big(c.neg())),
            ]));
        }
        // borrow chain: d_i = x_i - h_{i-1} - z_{i-1} + T*z_i
        facts.push(fact(&[
            ("d1", rat(1)),
            ("x1", rat(-1)),
            ("h0", rat(1)),
            ("z1", big(t.neg())),
        ]));
        for i in 1..n - 1 {
            facts.push(fact(&[
                (&format!("d{}", i + 1), rat(1)),
                (&format!("x{}", i + 1), rat(-1)),
                (&format!("h{i}"), rat(1)),
                (&format!("z{i}"), rat(1)),
                (&format!("z{}", i + 1), big(t.neg())),
            ]));
        }
        // r_0 = u_0 - h_{n-1} - z_{n-1} + T*z_n
        facts.push(fact(&[
            ("r0", rat(1)),
            ("u0", rat(-1)),
            (&format!("h{}", n - 1), rat(1)),
            (&format!("z{}", n - 1), rat(1)),
            (&format!("z{n}"), big(t.neg())),
        ]));
        for j in 1..n {
            facts.push(fact(&[
                (&format!("r{j}"), rat(1)),
                (&format!("u{j}"), rat(-1)),
                (&format!("z{}", n + j - 1), rat(1)),
                (&format!("z{}", n + j), big(t.neg())),
            ]));
        }
        // target: T^n * poly(r) - poly(x) - p*poly(u) - T^(2n)*z_{2n-1}
        let mut target = LinearForm::zero();
        let add_poly = |target: &mut LinearForm, prefix: &str, scale: Fraction| {
            for i in 0..n {
                target.atom(
                    &format!("{prefix}{i}"),
                    big(pow2(64 * i as u32)).mul(&scale),
                );
            }
        };
        add_poly(&mut target, "r", tpow(n as u32));
        add_poly(&mut target, "x", rat(-1));
        add_poly(&mut target, "u", big(p.neg()));
        target.atom(
            &format!("z{}", 2 * n - 1),
            big(pow2(64 * n as u32 * 2).neg()),
        );
        (facts, target, t, c)
    }

    #[test]
    fn per_round_identity_of_the_special_form_fold_is_certified() {
        // T11.100.1: the decoded round-0 identity of the multiplier fold
        //     B*P1' = P0 + u0*p + B^2*z1 ,   p = B^n - C
        // with P1' = d1 + B*x2 + ... + B^{n-1}*u0, is exactly
        //     B*f4 - f0,   f0: B*h0 + x0 - u0*C = 0,  f4: d1 - x1 + h0 - B*z1 = 0,
        // so lambda = [-1, B].  The product split is not needed: the decoded
        // `umulh`/`mul` words already enter f0 linearly, and the borrow carries
        // the terminal carry z1.
        for n in 4..=7u32 {
            let t = pow2(64);
            let c = ExactInt::from_u128(0x1_0000_0000 + 1); // sf32: C = 2^32 + 1
            let p = pow2(64 * n).sub(&c);
            let tpow = |k: u32| big(pow2(64 * k));
            let f0 = fact(&[("h0", tpow(1)), ("x0", rat(1)), ("u0", big(c.neg()))]);
            let f4 = fact(&[
                ("d1", rat(1)),
                ("x1", rat(-1)),
                ("h0", rat(1)),
                ("z1", big(t.neg())),
            ]);
            let mut target = LinearForm::zero();
            // B*d1 + B^2*x2 + ... + B^{n-1}*x_{n-1} + B^n*u0
            target.atom("d1", tpow(1));
            for i in 2..n {
                target.atom(&format!("x{i}"), tpow(i));
            }
            target.atom("u0", tpow(n));
            // - P0
            for i in 0..n {
                target.atom(&format!("x{i}"), tpow(i).neg());
            }
            // - u0*p ; - B^2*z1
            target.atom("u0", big(p.neg()));
            target.atom("z1", tpow(2).neg());
            let cert = find_certificate(&[f0, f4], &target);
            assert_eq!(cert.rank_facts, 2, "n={n}: two decoded facts");
            assert!(cert.in_span(), "n={n}: round identity in span");
            assert_eq!(
                cert.lambda.expect("integer lambda"),
                vec![ExactInt::from_i64(-1), pow2(64)],
                "n={n}: lambda = [-1, B]"
            );
        }
    }

    #[test]
    fn telescoped_recurrence_has_an_integer_certificate() {
        let (facts, target, t, _c) = fold_facts(4);
        let cert = find_certificate(&facts, &target);
        assert_eq!(cert.rank_facts, 11, "four products plus seven borrows");
        assert_eq!(cert.rank_with_target, cert.rank_facts, "target in span");
        assert!(cert.in_span());
        let lambda = cert.lambda.expect("integer lambda");
        assert_eq!(lambda.len(), 11);
        // lambda = [-1, -T, -T^2, -T^3, +T, +T^2, +T^3, +T^4, +T^5, +T^6, +T^7]
        let tp = |k: u32| pow2(64 * k);
        assert_eq!(lambda[0], ExactInt::from_i64(-1));
        assert_eq!(lambda[1], tp(1).neg());
        assert_eq!(lambda[2], tp(2).neg());
        assert_eq!(lambda[3], tp(3).neg());
        assert_eq!(lambda[4], tp(1));
        assert_eq!(lambda[7], tp(4));
        assert_eq!(lambda[10], tp(7));
        let _ = t;
    }

    #[test]
    fn dropping_the_terminal_carry_atom_drops_out_of_span() {
        // Remove the terminal carry from the target: it is the computed atom
        // (the final `sbc` borrow) whose retained equation makes the identity
        // linear.  Without it the rank rises by one.
        let (facts, mut target, _t, _c) = fold_facts(4);
        target.atom("z7", big(pow2(256)));
        let cert = find_certificate(&facts, &target);
        assert_eq!(cert.rank_facts, 11);
        assert_eq!(cert.rank_with_target, 12);
        assert!(!cert.in_span());
        assert!(cert.lambda.is_none());
    }

    #[test]
    fn shift_atom_completes_a_target_that_was_out_of_span() {
        // Without the DIV/MOD shift atom the target is out of span; adding
        // `x = T*hi + lo` (the `lsr`/`lsl` results) makes it linear.
        let k = pow2(32);
        let t = pow2(64);
        // lsl fact: shl = 2^32 * lo
        let lsl = fact(&[("shl", rat(1)), ("lo", big(k.neg()))]);
        let target = fact(&[("shl", rat(1)), ("x", big(k.neg())), ("hi", big(k.mul(&t)))]);
        let before = find_certificate(std::slice::from_ref(&lsl), &target);
        assert_eq!((before.rank_facts, before.rank_with_target), (1, 2));
        assert!(!before.in_span());
        // the shift decomposition of the operand: x = T*hi + lo
        let shift = fact(&[("x", rat(1)), ("hi", big(t.neg())), ("lo", rat(-1))]);
        let after = find_certificate(&[lsl, shift], &target);
        assert!(
            after.in_span(),
            "target enters the span once the atom is added"
        );
        let lambda = after.lambda.expect("integer certificate");
        // target = lsl - 2^32 * shift
        assert_eq!(lambda[0], ExactInt::one());
        assert_eq!(lambda[1], k.neg());
    }

    #[test]
    fn zero_is_an_integer() {
        assert!(Fraction::zero().is_integer(), "0 is an integer");
        assert!(Fraction::from_i64(0).is_integer());
        assert!(Fraction::new(ExactInt::zero(), ExactInt::from_i64(5))
            .expect("nonzero denominator")
            .is_integer());
        assert!(Fraction::from_i64(-7).is_integer());
        assert_eq!(Fraction::zero().to_integer(), Some(ExactInt::zero()));
        assert!(!Fraction::new(ExactInt::one(), ExactInt::from_i64(2))
            .expect("nonzero denominator")
            .is_integer());
    }

    #[test]
    fn a_fractional_solution_is_cleared_by_its_denominator() {
        // 2 * fact = target  =>  lambda = 1/2, cleared to D = 2, mu = [1].
        let facts = vec![fact(&[("a", rat(2))])];
        let target = fact(&[("a", rat(1))]);
        let cert = find_certificate(&facts, &target);
        assert!(cert.in_span());
        assert!(cert.is_certified(), "a scaled certificate exists");
        assert_eq!(cert.denominator, ExactInt::from_i64(2));
        assert_eq!(cert.lambda.clone().expect("mu"), vec![ExactInt::one()]);
        let rational = cert.rational_lambda.clone().expect("rational lambda");
        assert_eq!(
            rational[0],
            Fraction::new(ExactInt::one(), ExactInt::from_i64(2)).unwrap()
        );
        // Exact reconstruction: D * target = sum_i mu_i * fact_i.
        let lhs = target.scale(&Fraction::from_exact_int(cert.denominator.clone()));
        let rhs = combine(&facts, cert.lambda.as_ref().unwrap());
        assert_eq!(lhs, rhs);
        assert!(!cert.is_unscaled());
    }

    #[test]
    fn the_required_two_fact_fixture_is_certified() {
        // f1 = 2x, f2 = x, e = x.  Free variables zero gives lambda = (1/2, 0),
        // which the old finder refused; clearing the denominator gives
        // D = 2, mu = (1, 0).  The integral representation (0, 1) with D = 1 is
        // equally valid, so accept either, but require exact reconstruction.
        let facts = vec![fact(&[("x", rat(2))]), fact(&[("x", rat(1))])];
        let target = fact(&[("x", rat(1))]);
        let cert = find_certificate(&facts, &target);
        assert!(cert.in_span());
        assert!(cert.is_certified());
        let mu = cert.lambda.clone().expect("integer mu");
        let scaled = cert.denominator == ExactInt::from_i64(2)
            && mu == vec![ExactInt::one(), ExactInt::zero()];
        let integral = cert.is_unscaled() && mu == vec![ExactInt::zero(), ExactInt::one()];
        assert!(
            scaled || integral,
            "expected D=2, mu=(1,0) or D=1, mu=(0,1); got D={} mu={mu:?}",
            cert.denominator
        );
        let lhs = target.scale(&Fraction::from_exact_int(cert.denominator.clone()));
        let rhs = combine(&facts, &mu);
        assert_eq!(lhs, rhs, "D * e must equal sum mu_i f_i exactly");
    }

    #[test]
    fn a_target_outside_the_span_is_refused() {
        // f1 = 2x, f2 = x cannot produce a y-term: the rank rises by one.
        let facts = vec![fact(&[("x", rat(2))]), fact(&[("x", rat(1))])];
        let target = fact(&[("y", rat(1))]);
        let cert = find_certificate(&facts, &target);
        assert!(!cert.in_span());
        assert!(cert.lambda.is_none());
        assert!(cert.rational_lambda.is_none());
        assert!(cert.budget_exceeded.is_none());
    }

    #[test]
    fn a_scaled_certificate_renders_its_form_and_conclusion() {
        let facts = vec![fact(&[("a", rat(2))])];
        let target = fact(&[("a", rat(1))]);
        let cert = find_certificate(&facts, &target);
        let facts_text = vec!["2 * a".to_string()];
        assert_eq!(
            render_combination(&cert, &facts_text).unwrap(),
            "(1) * (2 * a)"
        );
        assert_eq!(
            render_scaled_certificate(&cert, "a", &facts_text).unwrap(),
            "(2) * (a) = (1) * (2 * a)"
        );
        assert_eq!(
            render_conclusion_step(&cert, "a").unwrap(),
            "EQ_MULT_LCANCEL: (D) * (a) = 0 /\\ D = 2 > 0 ==> a = 0"
        );
        assert_eq!(conclusion_lemma(), "EQ_MULT_LCANCEL");
    }

    fn budgeted(atoms: u64, rows: u64, bits: u64) -> Budgets {
        Budgets {
            max_atoms: atoms,
            max_rows: rows,
            max_coefficient_bits: bits,
            ..Budgets::unlimited()
        }
    }

    fn budgeted_work(eliminations: u64, fill_in: u64) -> Budgets {
        Budgets {
            max_eliminations: eliminations,
            max_fill_in: fill_in,
            ..Budgets::unlimited()
        }
    }

    fn elimination_fixture() -> (Vec<LinearForm>, LinearForm) {
        // Two facts sharing `a`; clearing the second row creates fill-in in
        // `b`, and the augmented target row angles the system to rank 3.
        let facts = vec![
            fact(&[("a", rat(1)), ("b", rat(1))]),
            fact(&[("a", rat(1)), ("c", rat(1))]),
        ];
        let target = fact(&[("a", rat(1))]);
        (facts, target)
    }

    #[test]
    fn the_atom_budget_admits_at_the_limit_and_refuses_past_it() {
        let facts = vec![fact(&[("p", rat(1))]), fact(&[("q", rat(1))])];
        let target = fact(&[("p", rat(1))]);
        // atoms {p, q}: exactly 2.
        let at_limit =
            find_certificate_with_budgets(&facts, &target, &budgeted(2, u64::MAX, u64::MAX));
        assert!(at_limit.is_ok(), "2 atoms fit a 2-atom budget");
        let over = find_certificate_with_budgets(&facts, &target, &budgeted(1, u64::MAX, u64::MAX));
        assert_eq!(
            over.err(),
            Some(BudgetExceeded {
                kind: BudgetKind::MaxAtoms,
                limit: 1,
                observed: 2,
            })
        );
    }

    #[test]
    fn the_row_budget_admits_at_the_limit_and_refuses_past_it() {
        let facts = vec![fact(&[("p", rat(1))]), fact(&[("q", rat(1))])];
        let target = fact(&[("p", rat(1))]);
        // 2 facts and a width of 2.
        let at_limit =
            find_certificate_with_budgets(&facts, &target, &budgeted(u64::MAX, 2, u64::MAX));
        assert!(at_limit.is_ok(), "2 rows fit a 2-row budget");
        let over = find_certificate_with_budgets(&facts, &target, &budgeted(u64::MAX, 1, u64::MAX));
        assert_eq!(
            over.err(),
            Some(BudgetExceeded {
                kind: BudgetKind::MaxRows,
                limit: 1,
                observed: 2,
            })
        );
    }

    #[test]
    fn the_coefficient_bit_budget_admits_at_the_limit_and_refuses_past_it() {
        // The fact coefficient 256 = 2^8 has bit-length 9; the solve's
        // intermediate 1/256 has numerator 1 and denominator 256, so the
        // observed bit-length is 9.
        let facts = vec![fact(&[("a", rat(256))])];
        let target = fact(&[("a", rat(1))]);
        let at_limit =
            find_certificate_with_budgets(&facts, &target, &budgeted(u64::MAX, u64::MAX, 9))
                .expect("bit-length 9 fits a 9-bit budget");
        assert_eq!(at_limit.denominator, ExactInt::from_i64(256));
        let over = find_certificate_with_budgets(&facts, &target, &budgeted(u64::MAX, u64::MAX, 8));
        assert_eq!(
            over.err(),
            Some(BudgetExceeded {
                kind: BudgetKind::MaxCoefficientBits,
                limit: 8,
                observed: 9,
            })
        );
    }

    #[test]
    fn the_elimination_budget_admits_at_the_limit_and_refuses_past_it() {
        let (facts, target) = elimination_fixture();
        let at_limit = find_certificate_with_budgets(&facts, &target, &budgeted_work(14, u64::MAX));
        assert!(
            at_limit.is_ok(),
            "14 elimination steps fit a 14-step budget"
        );
        let over = find_certificate_with_budgets(&facts, &target, &budgeted_work(13, u64::MAX));
        assert_eq!(
            over.err(),
            Some(BudgetExceeded {
                kind: BudgetKind::MaxEliminations,
                limit: 13,
                observed: 14,
            })
        );
    }

    #[test]
    fn the_fill_in_budget_admits_at_the_limit_and_refuses_past_it() {
        let (facts, target) = elimination_fixture();
        let at_limit = find_certificate_with_budgets(&facts, &target, &budgeted_work(u64::MAX, 6));
        assert!(at_limit.is_ok(), "6 fill-in entries fit a 6-entry budget");
        let over = find_certificate_with_budgets(&facts, &target, &budgeted_work(u64::MAX, 5));
        assert_eq!(
            over.err(),
            Some(BudgetExceeded {
                kind: BudgetKind::MaxFillIn,
                limit: 5,
                observed: 6,
            })
        );
    }

    #[test]
    fn coefficient_bounds_are_checked_before_a_multiplication() {
        // Operands 2^25 and 2^10 have bit lengths 26 and 11; the cheap product
        // bound is 37 while the actual product 2^35 has bit length 36.
        let factor = big(pow2(25));
        let pivot = big(pow2(10));
        assert_eq!(factor.mul_bit_bounds(&pivot), (37, 1));

        // Pivot normalisation produces Q/P = 2^30/2^20 = 2^10; clearing the
        // second row multiplies F = 2^25 by it.  Both operands fit a 35-bit
        // budget, but the multiplication bound 37 does not, so the refusal
        // reports the bound rather than the computed coefficient.
        let facts = vec![
            fact(&[("x", big(pow2(20))), ("y", big(pow2(30)))]),
            fact(&[("x", big(pow2(25)))]),
        ];
        let target = fact(&[("y", rat(1))]);
        let refused =
            find_certificate_with_budgets(&facts, &target, &budgeted(u64::MAX, u64::MAX, 35));
        assert_eq!(
            refused.err(),
            Some(BudgetExceeded {
                kind: BudgetKind::MaxCoefficientBits,
                limit: 35,
                observed: 37,
            })
        );
    }

    #[test]
    fn bit_length_counts_the_top_bit() {
        assert_eq!(bit_length(&ExactInt::zero()), 0);
        for k in 0..=70u32 {
            assert_eq!(bit_length(&pow2(k)), u64::from(k) + 1, "2^{k}");
            if k > 0 {
                assert_eq!(
                    bit_length(&pow2(k).sub(&ExactInt::one())),
                    u64::from(k),
                    "2^{k} - 1"
                );
            }
        }
    }

    #[test]
    fn render_combination_uses_binary_minus_and_numerals() {
        let facts = vec![fact(&[("a", rat(1))]), fact(&[("b", rat(1))])];
        let target = fact(&[("a", rat(1)), ("b", rat(-1))]);
        let cert = find_certificate(&facts, &target);
        let lambda = cert.lambda.clone().expect("integer");
        assert_eq!(lambda, vec![ExactInt::one(), ExactInt::from_i64(-1)]);
        let text = render_combination(&cert, &["a".to_string(), "b".to_string()]).unwrap();
        assert_eq!(text, "(1) * (a) - (1) * (b)");
    }

    fn form(terms: Vec<(String, Fraction)>) -> LinearForm {
        let mut f = LinearForm::zero();
        for (atom, coeff) in terms {
            f.atom(&atom, coeff);
        }
        f
    }

    /// The private montmul corpus (XCII.589) as decoded.
    ///
    /// Facts: the schoolbook product rows (`prod_ij = B*hi_ij + lo_ij` and the
    /// two carried adds per term), the in-place Montgomery subtraction and
    /// addition chains (`q_i*C` split, `q_i` added at word n+i), and the net top
    /// word `sum_i (add carry_i - subtract borrow_i)`.
    ///
    /// Target: `B^n * t = a*b + p*q`, with
    /// `t = sum_{k<2n} T_k B^k + top*B^{2n}` (the low n words are zero),
    /// `a*b = sum_{i,j} prod_ij B^{i+j}`, and `q = sum_i q_i B^i`.  The
    /// `-p*q` term is `-sum_i q_i B^{n+i} + sum_i qprod_i B^i`: the second sum
    /// uses the product atom `qprod_i = q_i*C`, which is the decoded split, not
    /// a linear multiple of `q_i`.  That substitution is what makes the system
    /// linear.
    fn montmul_system(n: usize) -> (Vec<LinearForm>, LinearForm) {
        let bpow = |k: u32| big(pow2(64 * k));
        let bneg = |k: u32| big(pow2(64 * k).neg());
        let mut facts: Vec<LinearForm> = Vec::new();
        // Product buffer, initialised to zero.
        let mut pt: Vec<String> = (0..2 * n).map(|k| format!("t0_{k}")).collect();
        for name in &pt {
            facts.push(form(vec![(name.clone(), rat(1))]));
        }
        // Schoolbook product.
        for i in 0..n {
            let mut carry = format!("pcarry_{i}_0");
            facts.push(form(vec![(carry.clone(), rat(1))]));
            for j in 0..n {
                let k = i + j;
                let prod = format!("prod_{i}_{j}");
                let hi = format!("ph_{i}_{j}");
                let lo = format!("pl_{i}_{j}");
                // prod = B*hi + lo
                facts.push(form(vec![
                    (prod, rat(1)),
                    (hi.clone(), bneg(1)),
                    (lo.clone(), rat(-1)),
                ]));
                // B*ca + lo1 = lo + carry
                let lo1 = format!("plo1_{i}_{j}");
                let ca = format!("pca_{i}_{j}");
                facts.push(form(vec![
                    (ca.clone(), bpow(1)),
                    (lo1.clone(), rat(1)),
                    (lo, rat(-1)),
                    (carry.clone(), rat(-1)),
                ]));
                // B*cb + Tnew = lo1 + Told
                let cb = format!("pcb_{i}_{j}");
                let tnew = format!("pt_{i}_{j}");
                facts.push(form(vec![
                    (cb.clone(), bpow(1)),
                    (tnew.clone(), rat(1)),
                    (lo1, rat(-1)),
                    (pt[k].clone(), rat(-1)),
                ]));
                // carry_next = hi + ca + cb
                let next = format!("pcarry_{i}_{}", j + 1);
                facts.push(form(vec![
                    (next.clone(), rat(1)),
                    (hi, rat(-1)),
                    (ca, rat(-1)),
                    (cb, rat(-1)),
                ]));
                pt[k] = tnew;
                carry = next;
            }
            facts.push(form(vec![(pt[i + n].clone(), rat(1)), (carry, rat(-1))]));
        }
        // Reduction rounds.
        let mut state: Vec<Vec<String>> = Vec::with_capacity(n + 1);
        state.push(pt);
        let mut final_carries: Vec<String> = Vec::new();
        let mut final_borrows: Vec<String> = Vec::new();
        for r in 0..n {
            let i = r;
            let cur = state[r].clone();
            let q = format!("q_{i}");
            let qh = format!("qh_{i}");
            let qlo = format!("qlo_{i}");
            let qprod = format!("qprod_{i}");
            // qprod = B*qh + qlo ; pin qlo = cur_i.
            facts.push(form(vec![
                (qprod, rat(1)),
                (qh.clone(), bneg(1)),
                (qlo.clone(), rat(-1)),
            ]));
            facts.push(form(vec![(qlo.clone(), rat(1)), (cur[i].clone(), rat(-1))]));
            // Subtraction chain.
            let mut sub = cur.clone();
            let s_i = format!("sub_{i}_{i}");
            facts.push(form(vec![
                (cur[i].clone(), rat(1)),
                (qlo, rat(-1)),
                (s_i.clone(), rat(-1)),
            ]));
            sub[i] = s_i;
            let mut borrow = format!("borrow_{i}_{}", i + 1);
            let s_i1 = format!("sub_{i}_{}", i + 1);
            facts.push(form(vec![
                (cur[i + 1].clone(), rat(1)),
                (qh, rat(-1)),
                (s_i1.clone(), rat(-1)),
                (borrow.clone(), bpow(1)),
            ]));
            sub[i + 1] = s_i1;
            for k in i + 2..2 * n {
                let next = format!("borrow_{i}_{k}");
                let s = format!("sub_{i}_{k}");
                facts.push(form(vec![
                    (cur[k].clone(), rat(1)),
                    (s.clone(), rat(-1)),
                    (borrow, rat(-1)),
                    (next.clone(), bpow(1)),
                ]));
                sub[k] = s;
                borrow = next;
            }
            final_borrows.push(borrow);
            // Addition chain: q_i at word n+i.
            let mut add = sub.clone();
            let an = format!("add_{i}_{}", n + i);
            let c0 = format!("acarry_{i}_{}", n + i);
            facts.push(form(vec![
                (c0.clone(), bpow(1)),
                (an.clone(), rat(1)),
                (sub[n + i].clone(), rat(-1)),
                (q, rat(-1)),
            ]));
            add[n + i] = an;
            let mut carry = c0;
            for k in n + i + 1..2 * n {
                let an = format!("add_{i}_{k}");
                let c = format!("acarry_{i}_{k}");
                facts.push(form(vec![
                    (c.clone(), bpow(1)),
                    (an.clone(), rat(1)),
                    (sub[k].clone(), rat(-1)),
                    (carry, rat(-1)),
                ]));
                add[k] = an;
                carry = c;
            }
            final_carries.push(carry);
            state.push(add);
        }
        // Target.
        let last = state[n].clone();
        let mut target = LinearForm::zero();
        for (k, atom) in last.iter().enumerate() {
            target.atom(atom, bpow(k as u32));
        }
        for c in &final_carries {
            target.atom(c, bpow(2 * n as u32));
        }
        for b in &final_borrows {
            target.atom(b, bneg(2 * n as u32));
        }
        for i in 0..n {
            for j in 0..n {
                target.atom(&format!("prod_{i}_{j}"), bneg((i + j) as u32));
            }
        }
        for i in 0..n {
            target.atom(&format!("q_{i}"), bneg((n + i) as u32));
            target.atom(&format!("qprod_{i}"), bpow(i as u32));
        }
        (facts, target)
    }

    #[test]
    fn the_montmul_product_reduction_telescope_is_an_integer_certificate() {
        let n = 4;
        let (facts, target) = montmul_system(n);
        let cert = find_certificate(&facts, &target);
        assert_eq!(
            cert.rank_facts, cert.rank_with_target,
            "the montmul target must enter the fact span"
        );
        assert!(cert.in_span());
        let lambda = cert.lambda.clone().expect("integer lambda");
        // Reconstruct the target exactly: sum_i lambda_i * fact_i.
        let mut reconstructed = LinearForm::zero();
        for (coeff, f) in lambda.iter().zip(facts.iter()) {
            let scaled = f.scale(&Fraction::from_exact_int(coeff.clone()));
            reconstructed = reconstructed.sub(&scaled.scale(&Fraction::from_i64(-1)));
        }
        let mut atom_names: Vec<String> = reconstructed.atoms().cloned().collect();
        atom_names.extend(target.atoms().cloned());
        atom_names.sort();
        atom_names.dedup();
        for atom in &atom_names {
            assert_eq!(
                reconstructed.coefficient(atom),
                target.coefficient(atom),
                "coefficient of {atom}"
            );
        }
        assert_eq!(reconstructed.constant(), target.constant());
        // The terminal borrow/carry rows are load-bearing: dropping the net top
        // words makes the target leave the span.
        let (mut without_top, target2) = montmul_system(n);
        without_top.retain(|f| {
            f.atoms().all(|a| {
                !(a.starts_with("acarry_") && a.ends_with(&format!("_{}", 2 * n - 1)))
                    && !(a.starts_with("borrow_") && a.ends_with(&format!("_{}", 2 * n - 1)))
            })
        });
        let missing = find_certificate(&without_top, &target2);
        assert!(
            !missing.in_span(),
            "dropping the net-top rows must leave the target out of span"
        );
    }

    /// Sweep the decoded montmul systems at widths 4..=9 under the default
    /// budgets (T11.104.4, XCII.615), printing one summary line per width.
    #[test]
    fn the_montmul_system_stays_within_default_budgets_at_widths_4_to_9() {
        let mut failures: Vec<String> = Vec::new();
        for n in 4..=9usize {
            let (facts, target) = montmul_system(n);
            let mut all: Vec<&LinearForm> = facts.iter().collect();
            all.push(&target);
            let (atoms, include_const) = LinearForm::ordered_atoms(&all);
            let width = atoms.len() + usize::from(include_const);
            match find_certificate_with_budgets(&facts, &target, &Budgets::default()) {
                Ok(cert) => {
                    let in_span = cert.in_span();
                    let certified = cert.is_certified();
                    println!(
                        "width={n} facts={} atoms={} cols={} rank={}/{} in_span={} certified={} eliminations={} fill_in={} budget_exceeded=none",
                        facts.len(),
                        atoms.len(),
                        width,
                        cert.rank_facts,
                        cert.rank_with_target,
                        in_span,
                        certified,
                        cert.eliminations,
                        cert.fill_in,
                    );
                    if !in_span {
                        failures.push(format!(
                            "width {n}: target not in span (rank {}/{})",
                            cert.rank_facts, cert.rank_with_target
                        ));
                    }
                    if !certified {
                        failures.push(format!("width {n}: no integer certificate"));
                    }
                    if cert.budget_exceeded.is_some() {
                        failures.push(format!(
                            "width {n}: budget exceeded after success: {:?}",
                            cert.budget_exceeded
                        ));
                    }
                    if cert.rank_facts != facts.len() || cert.rank_with_target != facts.len() {
                        failures.push(format!(
                            "width {n}: rank {}/{} differs from XCII.589 rank {}/{}",
                            cert.rank_facts,
                            cert.rank_with_target,
                            facts.len(),
                            facts.len()
                        ));
                    }
                }
                Err(err) => {
                    println!(
                        "width={n} facts={} atoms={} cols={} rank=n/a in_span=false certified=false eliminations=n/a fill_in=n/a budget_exceeded=Some({:?}) limit={} observed={}",
                        facts.len(),
                        atoms.len(),
                        width,
                        err.kind,
                        err.limit,
                        err.observed,
                    );
                    failures.push(format!("width {n} exceeded the default budgets: {err:?}"));
                }
            }
        }
        assert!(failures.is_empty(), "{}", failures.join("; "));
    }

    #[test]
    fn certificate_reproduces_the_target_exactly() {
        // A direct algebraic check of the finder on a random-ish small system.
        let facts = vec![
            fact(&[("x", rat(3)), ("y", rat(2))]),
            fact(&[("y", rat(5)), ("z", rat(-1))]),
        ];
        // target = 3*fact0 + 4*fact1 = 9x + 6y + 20y - 4z = 9x + 26y - 4z
        let target = fact(&[("x", rat(9)), ("y", rat(26)), ("z", rat(-4))]);
        let cert = find_certificate(&facts, &target);
        assert_eq!(
            cert.lambda.expect("integer"),
            vec![ExactInt::from_i64(3), ExactInt::from_i64(4)]
        );
    }

    fn assert_exact_witness(
        witness: &ObstructionWitness,
        facts: &[LinearForm],
        target: &LinearForm,
    ) {
        assert!(
            !witness.target_dot.is_zero(),
            "target dot must be nonzero: {}",
            witness.render()
        );
        assert_eq!(
            witness.target_dot,
            witness.dot(target),
            "target dot must match the returned vector"
        );
        for (index, fact) in facts.iter().enumerate() {
            assert!(
                witness.dot(fact).is_zero(),
                "fact {index} is not orthogonal to the witness: {}",
                witness.render()
            );
        }
        assert!(witness.satisfies(facts, target));
        let mut previous: Option<&str> = None;
        for (atom, coefficient) in &witness.vector {
            assert!(!coefficient.is_zero(), "vector entries are nonzero");
            if let Some(prev) = previous {
                assert!(prev < atom.as_str(), "witness support is sorted and unique");
            }
            previous = Some(atom.as_str());
        }
    }

    #[test]
    fn an_in_span_target_yields_no_obstruction_and_keeps_the_certificate() {
        let (facts, target, _t, _c) = fold_facts(4);
        let before = find_certificate(&facts, &target);
        assert!(before.in_span());
        let obstruction = find_obstruction(&facts, &target).expect("no budget stop");
        assert!(
            obstruction.is_none(),
            "an in-span target must have no obstruction"
        );
        let after = find_certificate(&facts, &target);
        assert_eq!(after.rank_facts, before.rank_facts);
        assert_eq!(after.rank_with_target, before.rank_with_target);
        assert_eq!(after.lambda, before.lambda);
        assert_eq!(after.denominator, before.denominator);
        assert_eq!(after.eliminations, before.eliminations);
        assert_eq!(after.fill_in, before.fill_in);
        assert!(after.in_span());
        // The synthetic in-span fixture also has no obstruction.
        let facts = vec![fact(&[("x", rat(2))]), fact(&[("x", rat(1))])];
        let target = fact(&[("x", rat(1))]);
        assert!(find_obstruction(&facts, &target).unwrap().is_none());
        assert!(find_certificate(&facts, &target).in_span());
    }

    #[test]
    fn an_out_of_span_target_yields_a_missing_state_relation_witness() {
        let facts = vec![fact(&[("x", rat(2))]), fact(&[("x", rat(1))])];
        let target = fact(&[("y", rat(1))]);
        let cert = find_certificate(&facts, &target);
        assert!(!cert.in_span());
        let obstruction = find_obstruction(&facts, &target)
            .expect("no budget stop")
            .expect("out of span");
        assert_exact_witness(&obstruction.witness, &facts, &target);
        assert_eq!(obstruction.witness.coordinate("y"), rat(1));
        assert_eq!(obstruction.witness.target_dot, rat(1));
        assert_eq!(
            obstruction.class,
            ObstructionClass::MissingMachineStateRelation
        );
        assert_eq!(obstruction.rule, "structural:atom-absent-from-facts:y");
    }

    #[test]
    fn dropping_the_terminal_carry_atom_yields_an_exact_obstruction_witness() {
        let (facts, mut target, _t, _c) = fold_facts(4);
        target.atom("z7", big(pow2(256)));
        let cert = find_certificate(&facts, &target);
        assert!(!cert.in_span());
        let obstruction = find_obstruction(&facts, &target)
            .expect("no budget stop")
            .expect("out of span");
        assert_exact_witness(&obstruction.witness, &facts, &target);
        assert_eq!(obstruction.witness.target_dot, Fraction::one());
        assert!(!obstruction.witness.vector.is_empty());
        println!(
            "fold terminal-carry obstruction: class={:?} rule={} {}",
            obstruction.class,
            obstruction.rule,
            obstruction.witness.render()
        );
    }

    #[test]
    fn the_shift_fixture_before_the_shift_fact_has_an_exact_witness() {
        let k = pow2(32);
        let t = pow2(64);
        let lsl = fact(&[("shl", rat(1)), ("lo", big(k.neg()))]);
        let target = fact(&[("shl", rat(1)), ("x", big(k.neg())), ("hi", big(k.mul(&t)))]);
        assert!(!find_certificate(std::slice::from_ref(&lsl), &target).in_span());
        let obstruction = find_obstruction(std::slice::from_ref(&lsl), &target)
            .expect("no budget stop")
            .expect("out of span");
        assert_exact_witness(&obstruction.witness, &[lsl], &target);
        assert_eq!(
            obstruction.class,
            ObstructionClass::MissingMachineStateRelation
        );
    }

    #[test]
    fn a_carry_atom_witness_is_classified_as_insufficient_carry_representation() {
        let carry = "bitval carry_s23";
        let facts = vec![fact(&[(carry, rat(1)), ("s23", rat(1))])];
        let target = fact(&[(carry, rat(1)), ("s23", rat(-1))]);
        let obstruction = find_obstruction(&facts, &target)
            .expect("no budget stop")
            .expect("out of span");
        assert_exact_witness(&obstruction.witness, &facts, &target);
        assert_eq!(
            obstruction.class,
            ObstructionClass::InsufficientCarryRepresentation
        );
        assert_eq!(obstruction.rule, format!("name:carry-token:{carry}"));
        assert_eq!(
            obstruction.witness.coordinate(carry),
            Fraction::new(ExactInt::one(), ExactInt::from_i64(2)).unwrap()
        );
    }

    #[test]
    fn a_product_atom_witness_is_classified_as_a_missing_accumulator_bound() {
        let prod = "prod_0_0";
        let facts = vec![fact(&[(prod, rat(1)), ("w", rat(1))])];
        let target = fact(&[(prod, rat(1)), ("w", rat(-1))]);
        let obstruction = find_obstruction(&facts, &target)
            .expect("no budget stop")
            .expect("out of span");
        assert_exact_witness(&obstruction.witness, &facts, &target);
        assert_eq!(obstruction.class, ObstructionClass::MissingAccumulatorBound);
        assert_eq!(obstruction.rule, format!("name:accumulator-token:{prod}"));
    }

    #[test]
    fn an_obstruction_without_semantic_evidence_stays_unclassified() {
        let facts = vec![fact(&[("u", rat(1)), ("v", rat(1))])];
        let target = fact(&[("u", rat(1)), ("v", rat(-1))]);
        let obstruction = find_obstruction(&facts, &target)
            .expect("no budget stop")
            .expect("out of span");
        assert_exact_witness(&obstruction.witness, &facts, &target);
        assert_eq!(obstruction.class, ObstructionClass::Unclassified);
        assert_eq!(
            obstruction.rule,
            "linear-insufficiency:no-matching-support-evidence"
        );
    }

    #[test]
    fn explicit_context_distinguishes_composition_and_nonlinear_categories() {
        let facts = vec![fact(&[("u", rat(1)), ("v", rat(1))])];
        let target = fact(&[("u", rat(1)), ("v", rat(-1))]);
        let context = ObstructionContext::default()
            .with_atom_class("v", ObstructionClass::DependencyLostAtComposition);
        let obstruction = find_obstruction_with_context(&facts, &target, &context)
            .expect("no budget stop")
            .expect("out of span");
        assert_eq!(
            obstruction.class,
            ObstructionClass::DependencyLostAtComposition
        );
        assert_eq!(obstruction.rule, "context:atom:v");

        let nonlinear = ObstructionContext::default().outside_linear_fragment();
        let obstruction = find_obstruction_with_context(&facts, &target, &nonlinear)
            .expect("no budget stop")
            .expect("out of span");
        assert_eq!(
            obstruction.class,
            ObstructionClass::NonlinearOrOutsideFragment
        );
        assert_eq!(obstruction.rule, "context:outside_linear_fragment");

        // A tag on an atom outside the witness support is ignored.
        let irrelevant = ObstructionContext::default()
            .with_atom_class("not_in_witness", ObstructionClass::MissingAccumulatorBound);
        let obstruction = find_obstruction_with_context(&facts, &target, &irrelevant)
            .expect("no budget stop")
            .expect("out of span");
        assert_eq!(obstruction.class, ObstructionClass::Unclassified);

        // State-version markers name the composition class without a tag.
        let versioned_facts = vec![fact(&[("x@1", rat(1)), ("z", rat(1))])];
        let versioned_target = fact(&[("x@1", rat(1)), ("z", rat(-1))]);
        let obstruction = find_obstruction(&versioned_facts, &versioned_target)
            .expect("no budget stop")
            .expect("out of span");
        assert_exact_witness(&obstruction.witness, &versioned_facts, &versioned_target);
        assert_eq!(
            obstruction.class,
            ObstructionClass::DependencyLostAtComposition
        );
    }

    #[test]
    fn a_budget_stop_is_a_typed_refusal_and_not_an_in_span_none() {
        let facts = vec![fact(&[("x", rat(2))]), fact(&[("x", rat(1))])];
        let target = fact(&[("y", rat(1))]);
        let atom_budget = Budgets {
            max_atoms: 1,
            ..Budgets::unlimited()
        };
        match obstruction_witness_with_budgets(&facts, &target, &atom_budget) {
            Err(ObstructionRefusal::Budget(err)) => {
                assert_eq!(err.kind, BudgetKind::MaxAtoms);
                assert_eq!(err.limit, 1);
                assert_eq!(err.observed, 2);
            }
            other => panic!("expected MaxAtoms budget refusal, got {other:?}"),
        }
        let work_budget = Budgets {
            max_eliminations: 0,
            ..Budgets::unlimited()
        };
        match find_obstruction_with_budgets(
            &facts,
            &target,
            &ObstructionContext::default(),
            &work_budget,
        ) {
            Err(ObstructionRefusal::Budget(err)) => {
                assert_eq!(err.kind, BudgetKind::MaxEliminations)
            }
            other => panic!("expected MaxEliminations budget refusal, got {other:?}"),
        }
        assert!(find_obstruction(&facts, &target).unwrap().is_some());
    }

    #[test]
    fn the_montmul_system_without_the_net_top_rows_has_an_exact_missing_relation_witness() {
        let n = 4;
        let (facts, target) = montmul_system(n);
        let retained: Vec<LinearForm> = facts
            .into_iter()
            .filter(|f| {
                f.atoms().all(|a| {
                    !(a.starts_with("acarry_") && a.ends_with(&format!("_{}", 2 * n - 1)))
                        && !(a.starts_with("borrow_") && a.ends_with(&format!("_{}", 2 * n - 1)))
                })
            })
            .collect();
        let cert = find_certificate(&retained, &target);
        assert!(!cert.in_span());
        let obstruction = find_obstruction(&retained, &target)
            .expect("no budget stop")
            .expect("out of span");
        assert_exact_witness(&obstruction.witness, &retained, &target);
        println!(
            "montmul dropped net-top obstruction: class={:?} rule={} support={:?}",
            obstruction.class,
            obstruction.rule,
            obstruction.witness.support()
        );
        assert_eq!(
            obstruction.class,
            ObstructionClass::MissingMachineStateRelation
        );
        assert_eq!(
            obstruction.rule,
            "structural:atom-absent-from-facts:acarry_0_7"
        );

        let required = required_relationships(&retained, &target)
            .expect("no budget stop")
            .expect("the dropped net-top rows leave the target out of span");
        println!(
            "montmul required: count={} class={:?} rule={} is_minimal={}",
            required.relationships.len(),
            required.obstruction.class,
            required.obstruction.rule,
            required.is_minimal,
        );
        println!(
            "montmul initial witness: {}",
            required.obstruction.witness.render()
        );
        println!(
            "montmul required atoms: {:?}",
            required
                .relationships
                .iter()
                .map(|relationship| relationship.render())
                .collect::<Vec<_>>()
        );
        for step in &required.trace {
            println!(
                "montmul trace step={} support={:?} chosen={:?} relation={} facts_after={} retained={}",
                step.step,
                step.witness.support(),
                step.chosen_atom,
                step.relationship.render(),
                step.facts_after,
                step.retained_after_minimisation,
            );
        }
        assert!(!required.relationships.is_empty());
        assert!(required.is_minimal, "required set must be minimal");
        assert_eq!(
            required.obstruction.class,
            ObstructionClass::MissingMachineStateRelation
        );
        assert_eq!(
            required.obstruction.rule,
            "structural:atom-absent-from-facts:acarry_0_7"
        );

        let mut augmented = retained.clone();
        augmented.extend(required.relationships.iter().map(|r| r.relation.clone()));
        let augmented_cert = find_certificate(&augmented, &target);
        println!("montmul augmented in_span={}", augmented_cert.in_span());
        assert!(augmented_cert.in_span());

        for (removal, relationship) in required.relationships.iter().enumerate() {
            let mut without = retained.clone();
            for (other, kept) in required.relationships.iter().enumerate() {
                if other != removal {
                    without.push(kept.relation.clone());
                }
            }
            let cert = find_certificate(&without, &target);
            println!(
                "montmul removal index={removal} relation={} in_span={}",
                relationship.render(),
                cert.in_span(),
            );
            assert!(
                !cert.in_span(),
                "removing {} must leave the target out of span",
                relationship.render()
            );
        }
        println!("montmul all single removals out of span: yes");
    }
}

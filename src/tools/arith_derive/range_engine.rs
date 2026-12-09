//! One certified range-aware arithmetic composition engine (T11.62.1).
//!
//! The older [`super::range`] layer models one rule: an accumulator
//! `A_{k+1} = A_k + P_k` with a linear bound `A_0 + N*P`.  That rule is enough
//! for the `madd` window, but it cannot express a *digit* bound, a per-limb
//! carry recovered from a conservation identity, or a product of two bounded
//! operands.  This module is the single general engine the remaining range
//! obligations are routed through.
//!
//! # The engine
//!
//! A [`RangeObligation`] is exactly the record the task asks for:
//!
//! ```text
//! RangeObligation { subject, quantity, bound, source, certificate }
//! ```
//!
//! * `subject` is the exact semantic subject — the executable, decoded region
//!   and machine state the claim is about;
//! * `quantity` names the value whose bound is claimed;
//! * `bound` is a [`RangeBound`] (`<= P`, `< P`, or `< B^e`);
//! * `source` is a [`BoundSource`]: a **decoded operand width**, a **conservation
//!   identity**, or an **arithmetic combination**;
//! * `certificate` starts [`CertificateState::Open`] and becomes either a
//!   [`RangeCertificate`] naming the closing rule and the exact goal, or a
//!   typed [`EngineRefusal`] naming the exact goal that could not be derived.
//!
//! Every obligation computes a **subject/context digest** over its subject,
//! quantity, bound and premise.  A certificate carries that digest, so a
//! certificate minted for one subject cannot be reused for another
//! ([`RangeObligation::adopt_certificate`]).
//!
//! The engine never guesses.  It computes an upper bound from the recorded facts
//! in exact integer polynomial arithmetic, compares it with the requested
//! bound, and either emits a certificate or refuses.  A bound that is not
//! implied by the facts is refused with its exact goal; no target-specific
//! constant and no target name is consulted.
//!
//! # The two closing rules
//!
//! * [`RangeCertificate::Arith`] — the bound follows from the decoded widths and
//!   nonnegative polynomial monotonicity (`z + x*y + c <= B(y+1)-1`).
//! * [`RangeCertificate::RadixFold`] — the bound follows from a conservation
//!   identity `total = B^w * carry + residue` with `0 <= residue` and a bound on
//!   `total`: `carry <= total DIV B^w`.  This is the bounded `RADIX_FOLD`
//!   corollary, cited by name in the certificate.
//! * [`RangeCertificate::KernelLemma`] — the bound is a named theorem in
//!   `tools/conservation_check.ml` (proved with no hypotheses and the standard
//!   axiom mask).  The engine records the lemma name and the exact goal; it does
//!   not run the kernel.
//!
//! A successful [`RangeEngine::close`] is a **derivation witness**, not a kernel
//! discharge.  Only a [`super::sum::DischargedObligation`] mints a checked
//! witness, and this engine makes no such claim.
//!
//! # Derived bound
//!
//! The engine keeps each symbolic quantity's interval as a nonnegative
//! polynomial ([`Poly`]).  `upper(expr)` substitutes each symbol's recorded
//! upper bound; a polynomial with nonnegative coefficients is monotone, so every
//! substitution is sound.  Symbols named in the requested bound are kept
//! symbolic while the expression is bounded, so `z + x*y + c <= B*(y+1)-1` is
//! proved as a statement about the free variable `y`, not merely at `y = B-1`.

use std::collections::{BTreeMap, BTreeSet};

use super::certification::{digest_parts, encode_quantity, push_field};
use super::exact_int::ExactInt;
use super::expr::Quantity;
use super::range::{SymbolTable, LIMB_BASE_BITS};

// ---------------------------------------------------------------------------
// Exact nonnegative polynomials
// ---------------------------------------------------------------------------

/// A monomial: symbol id -> positive exponent.  The empty map is the constant
/// monomial.  `BTreeMap` supplies the total order the term map needs.
pub type Monomial = BTreeMap<u64, u32>;

/// An exact polynomial with nonnegative integer coefficients.
///
/// Every quantity the range engine manipulates is a natural number, so a
/// coefficient is never negative.  Addition, multiplication and scaling by a
/// constant therefore preserve the invariant, and coefficient-wise domination
/// is a sound proof of `p <= q` for every nonnegative assignment.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Poly {
    terms: BTreeMap<Monomial, ExactInt>,
}

impl Poly {
    /// The zero polynomial.
    pub fn zero() -> Poly {
        Poly::default()
    }

    /// A nonnegative constant.
    pub fn constant(value: ExactInt) -> Poly {
        assert!(
            !value.is_negative(),
            "a range polynomial has nonnegative coefficients"
        );
        if value.is_zero() {
            return Poly::zero();
        }
        let mut terms = BTreeMap::new();
        terms.insert(Monomial::new(), value);
        Poly { terms }
    }

    /// The polynomial `value`.
    pub fn from_u128(value: u128) -> Poly {
        Poly::constant(ExactInt::from_u128(value))
    }

    /// The polynomial `1`.
    pub fn one() -> Poly {
        Poly::constant(ExactInt::one())
    }

    /// The polynomial equal to symbol `id`.
    pub fn symbol(id: u64) -> Poly {
        let mut monomial = Monomial::new();
        monomial.insert(id, 1);
        let mut terms = BTreeMap::new();
        terms.insert(monomial, ExactInt::one());
        Poly { terms }
    }

    /// `self + other`.
    pub fn add(&self, other: &Poly) -> Poly {
        let mut terms = self.terms.clone();
        for (monomial, coefficient) in &other.terms {
            let entry = terms.entry(monomial.clone()).or_insert_with(ExactInt::zero);
            *entry = entry.add(coefficient);
            if entry.is_zero() {
                terms.remove(monomial);
            }
        }
        Poly { terms }
    }

    /// `self * other`.
    pub fn mul(&self, other: &Poly) -> Poly {
        if self.terms.is_empty() || other.terms.is_empty() {
            return Poly::zero();
        }
        let mut terms: BTreeMap<Monomial, ExactInt> = BTreeMap::new();
        for (left, left_coefficient) in &self.terms {
            for (right, right_coefficient) in &other.terms {
                let mut monomial = left.clone();
                for (id, exponent) in right {
                    *monomial.entry(*id).or_insert(0) += exponent;
                }
                let coefficient = left_coefficient.mul(right_coefficient);
                let entry = terms.entry(monomial).or_insert_with(ExactInt::zero);
                *entry = entry.add(&coefficient);
            }
        }
        terms.retain(|_, coefficient| !coefficient.is_zero());
        Poly { terms }
    }

    /// `self * factor`, for a nonnegative constant `factor`.
    pub fn scale(&self, factor: &ExactInt) -> Poly {
        assert!(
            !factor.is_negative(),
            "a range polynomial is scaled by a nonnegative constant"
        );
        if factor.is_zero() {
            return Poly::zero();
        }
        let mut terms = BTreeMap::new();
        for (monomial, coefficient) in &self.terms {
            let scaled = coefficient.mul(factor);
            if !scaled.is_zero() {
                terms.insert(monomial.clone(), scaled);
            }
        }
        Poly { terms }
    }

    /// `self ^ exponent`.
    pub fn pow(&self, exponent: u32) -> Poly {
        let mut result = Poly::one();
        for _ in 0..exponent {
            result = result.mul(self);
        }
        result
    }

    /// The exact value for `assignment`, or `None` when a symbol is unassigned.
    pub fn evaluate(&self, assignment: &BTreeMap<u64, ExactInt>) -> Option<ExactInt> {
        let mut total = ExactInt::zero();
        for (monomial, coefficient) in &self.terms {
            let mut term = coefficient.clone();
            for (id, exponent) in monomial {
                let value = assignment.get(id)?;
                for _ in 0..*exponent {
                    term = term.mul(value);
                }
            }
            total = total.add(&term);
        }
        Some(total)
    }

    /// Substitute every symbol in `assignment` by its polynomial value.
    pub fn substitute(&self, assignment: &BTreeMap<u64, Poly>) -> Poly {
        let mut result = Poly::zero();
        for (monomial, coefficient) in &self.terms {
            let mut term = Poly::constant(coefficient.clone());
            for (id, exponent) in monomial {
                let factor = match assignment.get(id) {
                    Some(value) => value.pow(*exponent),
                    None => Poly::symbol(*id).pow(*exponent),
                };
                term = term.mul(&factor);
            }
            result = result.add(&term);
        }
        result
    }

    /// The symbols occurring in the polynomial.
    pub fn variables(&self) -> BTreeSet<u64> {
        let mut variables = BTreeSet::new();
        for monomial in self.terms.keys() {
            variables.extend(monomial.keys().copied());
        }
        variables
    }

    /// Whether the polynomial is a constant.
    pub fn is_constant(&self) -> bool {
        self.terms.keys().all(BTreeMap::is_empty)
    }

    /// The constant value, when the polynomial is constant.
    pub fn constant_value(&self) -> Option<ExactInt> {
        if self.terms.is_empty() {
            return Some(ExactInt::zero());
        }
        if self.terms.len() == 1 {
            return self.terms.get(&Monomial::new()).cloned();
        }
        None
    }

    /// Whether every coefficient of `other` is no larger than the coefficient of
    /// the same monomial in `self`.  `self` may carry additional nonnegative
    /// monomials.  This is a sound proof of `other <= self` in every
    /// nonnegative assignment.
    pub fn dominates(&self, other: &Poly) -> bool {
        other.terms.iter().all(|(monomial, coefficient)| {
            self.terms
                .get(monomial)
                .is_some_and(|own| own >= coefficient)
        })
    }

    /// Render against a symbol table.  Descriptive only.
    pub fn render(&self, symbols: &SymbolTable) -> String {
        if self.terms.is_empty() {
            return "0".to_string();
        }
        let mut parts = Vec::new();
        for (monomial, coefficient) in &self.terms {
            let atom = render_monomial(monomial, symbols);
            if atom.is_empty() {
                parts.push(coefficient.to_string());
            } else if coefficient.is_one() {
                parts.push(atom);
            } else {
                parts.push(format!("{coefficient} * {atom}"));
            }
        }
        parts.join(" + ")
    }
}

fn render_monomial(monomial: &Monomial, symbols: &SymbolTable) -> String {
    let mut factors = Vec::new();
    for (id, exponent) in monomial {
        let name = symbols
            .name(*id)
            .map(str::to_string)
            .unwrap_or_else(|| format!("sym{id}"));
        if *exponent == 1 {
            factors.push(name);
        } else {
            factors.push(format!("{name}^{exponent}"));
        }
    }
    factors.join(" * ")
}

/// A canonical, name-independent encoding of a polynomial.
///
/// The subject digest must not depend on the symbol *table*: two engines that
/// declare the same names in a different order still describe the same
/// arithmetic, and a certificate must not be reusable merely because a rendered
/// form happens to coincide.  Encoding the raw monomial ids, exponents and
/// coefficients keeps the digest exact and stable within an engine; the
/// executable/region/state fields separate different engines.
fn encode_poly(poly: &Poly) -> String {
    let mut out = String::from("poly");
    for (monomial, coefficient) in &poly.terms {
        let mut term = String::new();
        for (id, exponent) in monomial {
            term.push_str(&format!("{id}^{exponent};"));
        }
        term.push('=');
        term.push_str(&coefficient.to_string());
        push_field(&mut out, &term);
    }
    out
}

// ---------------------------------------------------------------------------
// Facts and the engine
// ---------------------------------------------------------------------------

/// A closed interval `[lower, upper]` on a natural-valued symbol.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Interval {
    /// The lower bound.
    pub lower: Poly,
    /// The upper bound.
    pub upper: Poly,
}

/// The typed reason a request was refused.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RefusalKind {
    /// The symbol has no recorded upper bound.
    MissingFact { symbol: String },
    /// The requested bound is not implied by the recorded facts.
    NotDerivable,
    /// A conservation identity was supplied with a negative or unrecorded
    /// residue.
    ResidueNotNonnegative,
    /// A conservation source explicitly names the premise it still needs.
    MissingConservationPremise,
    /// The obligation cites a kernel lemma that has not been proved.
    PendingKernelLemma { lemma: String },
    /// The obligation depends on the Montgomery inverse precondition
    /// `n0 * m0 = -1 (mod B)`, which is not among the recorded facts.
    DependsOnInversePrecondition,
    /// A certificate minted for a different semantic subject was offered to an
    /// obligation whose subject/context digest does not match.  The certificate
    /// is not reused across quantities, bounds, premises, or
    /// executable/region/state identities.
    SubjectMismatch { expected: String, found: String },
}

/// A refused range request: the typed reason, the exact goal, and a readable
/// detail.  The exact goal is the proposition a kernel proof would have to
/// prove; it is never replaced by a hand-typed bound.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EngineRefusal {
    /// The typed reason.
    pub kind: RefusalKind,
    /// The exact goal that could not be derived.
    pub exact_goal: String,
    /// A readable explanation.
    pub detail: String,
}

/// The closing rule a certified obligation names.
///
/// Every certificate carries the `subject_digest` of the obligation it was
/// minted from.  A certificate is therefore *bound* to one exact semantic
/// subject (quantity, bound, executable/region/state and premise) and cannot be
/// silently reused for a different one (T11.63.3).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RangeCertificate {
    /// Arithmetic from the decoded widths and monotonicity.
    Arith {
        /// The derived upper bound.
        derived: Poly,
        /// The exact goal.
        goal: String,
        /// The subject/context digest this certificate is bound to.
        subject_digest: String,
    },
    /// The bounded `RADIX_FOLD` corollary, applied to a conservation identity.
    RadixFold {
        /// The corollary's name.
        corollary: &'static str,
        /// The derived upper bound.
        derived: Poly,
        /// The exact goal.
        goal: String,
        /// The subject/context digest this certificate is bound to.
        subject_digest: String,
    },
    /// A named kernel lemma proved in `tools/conservation_check.ml`.
    KernelLemma {
        /// The lemma name.
        lemma: &'static str,
        /// The derived upper bound.
        derived: Poly,
        /// The exact goal the lemma proves.
        goal: String,
        /// The subject/context digest this certificate is bound to.
        subject_digest: String,
    },
}

impl RangeCertificate {
    /// The subject/context digest this certificate was minted for.
    pub fn subject_digest(&self) -> &str {
        match self {
            RangeCertificate::Arith { subject_digest, .. }
            | RangeCertificate::RadixFold { subject_digest, .. }
            | RangeCertificate::KernelLemma { subject_digest, .. } => subject_digest,
        }
    }
}

/// The answer to a range request.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RangeAnswer {
    /// The bound follows from the recorded facts by the named rule.
    Certified(RangeCertificate),
    /// The bound does not follow; the exact goal is recorded.
    Refused(EngineRefusal),
}

/// The state of a [`RangeObligation`]'s certificate field.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CertificateState {
    /// Not yet closed.
    Open,
    /// Closed by the named rule.
    Closed(RangeCertificate),
    /// Refused with the exact goal.
    Refused(EngineRefusal),
}

/// The requested bound on a quantity.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RangeBound {
    /// `quantity <= P`.
    AtMost(Poly),
    /// `quantity < P`.
    LessThan(Poly),
    /// `quantity < B^exponent`.
    LessThanBasePower(usize),
}

impl RangeBound {
    /// The bound as a polynomial, when it is `AtMost`/`LessThan`.
    fn poly(&self) -> Option<&Poly> {
        match self {
            RangeBound::AtMost(poly) | RangeBound::LessThan(poly) => Some(poly),
            RangeBound::LessThanBasePower(_) => None,
        }
    }

    /// The symbols that must stay symbolic while deriving the bound.  A window
    /// bound has no free symbol; a polynomial bound keeps its own symbols so the
    /// derivation is a statement about those variables.
    fn keep(&self) -> BTreeSet<u64> {
        self.poly().map(Poly::variables).unwrap_or_default()
    }

    fn render(&self, base_bits: u32, symbols: &SymbolTable) -> String {
        match self {
            RangeBound::AtMost(poly) => format!("<= {}", poly.render(symbols)),
            RangeBound::LessThan(poly) => format!("< {}", poly.render(symbols)),
            RangeBound::LessThanBasePower(exponent) => {
                format!("< (2 EXP {base_bits})^{exponent}")
            }
        }
    }
}

/// A conservation identity `total = B^window * carry + residue`, with a bound on
/// `total` and a nonnegative residue.  The identity is a decoded/derived
/// premise; the engine does not recompute it, it records it and uses it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConservationIdentity {
    /// The identity as it is stated in the derivation (`total = ...`).
    pub statement: String,
    /// The power `w` of the limb base.
    pub window: usize,
    /// The total expression.
    pub total: Poly,
    /// The carry expression.
    pub carry: Poly,
    /// The residue expression.
    pub residue: Poly,
    /// Whether `0 <= residue` is established.  The engine refuses otherwise.
    pub residue_nonnegative: bool,
    /// An explicit upper bound on `total`, when the caller already derived it.
    pub total_upper: Option<Poly>,
    /// A precisely named premise the identity still needs, if any.  When set,
    /// the engine refuses with this premise rather than inventing the closure.
    pub missing_premise: Option<String>,
    /// Whether closing this identity consumes the Montgomery inverse
    /// precondition `n0 * m0 = -1 (mod B)`.
    pub depends_on_inverse_precondition: bool,
    /// The kernel lemma the carry bound is proved by, when one is needed.
    pub lemma: Option<&'static str>,
}

/// Where the bound on the quantity comes from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BoundSource {
    /// A decoded operand width: `quantity` is `limbs` base-`B` limbs.
    DecodedWidth {
        /// The symbol id of the operand.
        operand: u64,
        /// The decoded width in limbs.
        limbs: u64,
    },
    /// An arithmetic combination with a stated premise.
    Arithmetic {
        /// The expression whose upper bound is wanted.
        expression: Poly,
        /// The premise the combination uses (`x < B`, `c <= y`, ...).
        premise: String,
        /// The kernel lemma the same goal is proved by, when one is needed.
        lemma: Option<&'static str>,
    },
    /// A conservation identity.
    Conservation(ConservationIdentity),
}

/// The central range engine.  Every symbol lives in one namespace; every fact
/// has a nonnegative lower and upper polynomial.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RangeEngine {
    base_bits: u32,
    symbols: SymbolTable,
    facts: BTreeMap<u64, Interval>,
}

impl Default for RangeEngine {
    fn default() -> RangeEngine {
        RangeEngine::new(LIMB_BASE_BITS)
    }
}

impl RangeEngine {
    /// An engine for a `base_bits`-bit limb base `B = 2^base_bits`.
    pub fn new(base_bits: u32) -> RangeEngine {
        assert!(base_bits > 0, "a limb is at least one bit wide");
        RangeEngine {
            base_bits,
            symbols: SymbolTable::new(),
            facts: BTreeMap::new(),
        }
    }

    /// The limb width in bits.
    pub fn base_bits(&self) -> u32 {
        self.base_bits
    }

    /// `B = 2^base_bits`.
    pub fn base(&self) -> ExactInt {
        power_of_two(self.base_bits)
    }

    /// The symbol table.
    pub fn symbols(&self) -> &SymbolTable {
        &self.symbols
    }

    /// Declare a fresh symbol with no fact.
    pub fn declare(&mut self, name: impl Into<String>) -> u64 {
        self.symbols.declare(name)
    }

    /// Declare a width-`limbs` operand and record `0 <= operand < B^limbs`.
    pub fn declare_width(&mut self, name: impl Into<String>, limbs: u64) -> u64 {
        let id = self.declare(name);
        self.assume_width(id, limbs);
        id
    }

    /// Declare a symbol with an upper bound (and lower bound `0`).
    pub fn declare_upper(&mut self, name: impl Into<String>, upper: Poly) -> u64 {
        let id = self.declare(name);
        self.assume_upper(id, upper);
        id
    }

    /// Record `0 <= id < B^limbs`.
    pub fn assume_width(&mut self, id: u64, limbs: u64) {
        let ceiling = base_pow(
            self.base_bits,
            usize::try_from(limbs).expect("a limb count fits usize"),
        )
        .sub(&ExactInt::one());
        self.assume_between(id, Poly::zero(), Poly::constant(ceiling));
    }

    /// Record `0 <= id <= upper`.
    pub fn assume_upper(&mut self, id: u64, upper: Poly) {
        self.assume_between(id, Poly::zero(), upper);
    }

    /// Record `lower <= id <= upper`.
    pub fn assume_between(&mut self, id: u64, lower: Poly, upper: Poly) {
        self.facts.insert(id, Interval { lower, upper });
    }

    /// Adopt an existing [`super::range::Bound`] as the upper bound of `id`.
    /// This is the bridge from the older range-fact layer: a concrete
    /// `Const`/`Between` upper bound becomes a polynomial fact.  A symbolic
    /// bound must be resolved first and is refused.
    pub fn adopt_upper(
        &mut self,
        id: u64,
        bound: &super::range::Bound,
    ) -> Result<(), EngineRefusal> {
        let upper = match bound {
            super::range::Bound::Const(value) => Poly::constant(value.clone()),
            super::range::Bound::Between(_, high) => Poly::constant(high.clone()),
            super::range::Bound::Symbolic(_) => {
                return Err(EngineRefusal {
                    kind: RefusalKind::MissingFact {
                        symbol: self
                            .symbols
                            .name(id)
                            .map(str::to_string)
                            .unwrap_or_else(|| format!("sym{id}")),
                    },
                    exact_goal: self
                        .symbols
                        .name(id)
                        .map(str::to_string)
                        .unwrap_or_else(|| format!("sym{id}")),
                    detail: "a symbolic range bound must be resolved before it can be \
                             adopted by the engine"
                        .to_string(),
                })
            }
        };
        self.assume_upper(id, upper);
        Ok(())
    }

    /// The recorded interval, when the symbol has one.
    pub fn interval(&self, id: u64) -> Option<&Interval> {
        self.facts.get(&id)
    }

    /// The name of `id`, when declared.
    pub fn name(&self, id: u64) -> Option<&str> {
        self.symbols.name(id)
    }

    /// Substitute recorded upper bounds until only the `keep` symbols remain.
    ///
    /// Every substitution is sound because the fact interval is `[0, upper]` and
    /// the polynomial has nonnegative coefficients.  A cycle is refused rather
    /// than iterated forever.
    fn expand(&self, expression: &Poly, keep: &BTreeSet<u64>) -> Result<Poly, EngineRefusal> {
        let mut current = expression.clone();
        for _ in 0..64 {
            let mut substitution: BTreeMap<u64, Poly> = BTreeMap::new();
            for id in current.variables() {
                if keep.contains(&id) {
                    continue;
                }
                if let Some(interval) = self.facts.get(&id) {
                    if interval.upper != Poly::symbol(id) {
                        substitution.insert(id, interval.upper.clone());
                    }
                }
            }
            if substitution.is_empty() {
                return Ok(current);
            }
            current = current.substitute(&substitution);
        }
        Err(EngineRefusal {
            kind: RefusalKind::NotDerivable,
            exact_goal: expression.render(&self.symbols),
            detail: "the recorded upper bounds form a cycle".to_string(),
        })
    }

    /// Fully instantiate an expression: every bounded symbol is replaced by its
    /// upper bound.  Refuses when a symbol remains unbounded.
    pub fn instantiate(&self, expression: &Poly) -> Result<Poly, EngineRefusal> {
        let expanded = self.expand(expression, &BTreeSet::new())?;
        if let Some(id) = expanded.variables().into_iter().next() {
            return Err(EngineRefusal {
                kind: RefusalKind::MissingFact {
                    symbol: self
                        .symbols
                        .name(id)
                        .map(str::to_string)
                        .unwrap_or_else(|| format!("sym{id}")),
                },
                exact_goal: expanded.render(&self.symbols),
                detail: "the value has no recorded upper bound".to_string(),
            });
        }
        Ok(expanded)
    }

    /// Close a range obligation in place and return the answer.
    pub fn close(&mut self, obligation: &mut RangeObligation) -> RangeAnswer {
        let answer = self.derive(obligation);
        obligation.certificate = match &answer {
            RangeAnswer::Certified(certificate) => CertificateState::Closed(certificate.clone()),
            RangeAnswer::Refused(refusal) => CertificateState::Refused(refusal.clone()),
        };
        answer
    }

    /// Derive the requested bound.  This is the pipeline entry point: a caller
    /// requests a bound and receives either a certificate or a typed refusal.
    pub fn derive(&self, obligation: &RangeObligation) -> RangeAnswer {
        match &obligation.source {
            BoundSource::DecodedWidth { operand, limbs } => {
                self.derive_decoded_width(obligation, *operand, *limbs)
            }
            BoundSource::Arithmetic {
                expression,
                premise,
                lemma,
            } => self.derive_arithmetic(obligation, expression, premise, *lemma),
            BoundSource::Conservation(identity) => self.derive_conservation(obligation, identity),
        }
    }

    fn derive_decoded_width(
        &self,
        obligation: &RangeObligation,
        operand: u64,
        _limbs: u64,
    ) -> RangeAnswer {
        let derived = match self.facts.get(&operand) {
            Some(interval) => interval.upper.clone(),
            None => {
                return RangeAnswer::Refused(EngineRefusal {
                    kind: RefusalKind::MissingFact {
                        symbol: self
                            .symbols
                            .name(operand)
                            .map(str::to_string)
                            .unwrap_or_else(|| format!("sym{operand}")),
                    },
                    exact_goal: self.goal_text(obligation),
                    detail: "the decoded width was not recorded".to_string(),
                })
            }
        };
        match self.check_bound(obligation, &derived, &obligation.bound.keep()) {
            Ok(()) => RangeAnswer::Certified(RangeCertificate::Arith {
                derived,
                goal: self.goal_text(obligation),
                subject_digest: obligation.subject_digest(),
            }),
            Err(refusal) => RangeAnswer::Refused(refusal),
        }
    }

    fn derive_arithmetic(
        &self,
        obligation: &RangeObligation,
        expression: &Poly,
        premise: &str,
        lemma: Option<&'static str>,
    ) -> RangeAnswer {
        let keep = obligation.bound.keep();
        let derived = match self.expand(expression, &keep) {
            Ok(derived) => derived,
            Err(refusal) => return RangeAnswer::Refused(refusal),
        };
        match self.check_bound(obligation, &derived, &keep) {
            Ok(()) => {
                let goal = format!(
                    "{} ==> {} {}  [premise: {premise}]",
                    self.premise_text(),
                    expression.render(&self.symbols),
                    obligation.bound.render(self.base_bits, &self.symbols)
                );
                RangeAnswer::Certified(match lemma {
                    Some(lemma) => RangeCertificate::KernelLemma {
                        lemma,
                        derived,
                        goal,
                        subject_digest: obligation.subject_digest(),
                    },
                    None => RangeCertificate::Arith {
                        derived,
                        goal,
                        subject_digest: obligation.subject_digest(),
                    },
                })
            }
            Err(refusal) => RangeAnswer::Refused(refusal),
        }
    }

    fn derive_conservation(
        &self,
        obligation: &RangeObligation,
        identity: &ConservationIdentity,
    ) -> RangeAnswer {
        let goal = self.conservation_goal_text(obligation, identity);
        if identity.depends_on_inverse_precondition {
            return RangeAnswer::Refused(EngineRefusal {
                kind: RefusalKind::DependsOnInversePrecondition,
                exact_goal: goal,
                detail: "the bound consumes `n0 * m0 = -1 (mod B)`, which is not \
                         among the recorded facts (T11.62.4.1 admits it separately)"
                    .to_string(),
            });
        }
        if let Some(premise) = &identity.missing_premise {
            return RangeAnswer::Refused(EngineRefusal {
                kind: RefusalKind::MissingConservationPremise,
                exact_goal: goal,
                detail: format!("the conservation identity still needs: {premise}"),
            });
        }
        if !identity.residue_nonnegative {
            return RangeAnswer::Refused(EngineRefusal {
                kind: RefusalKind::ResidueNotNonnegative,
                exact_goal: goal,
                detail: "the residue of the conservation identity is not known nonnegative"
                    .to_string(),
            });
        }
        let keep = obligation.bound.keep();
        let derived_total = match self.expand(&identity.total, &keep) {
            Ok(upper) => upper,
            Err(refusal) => return RangeAnswer::Refused(refusal),
        };
        let total_upper = match &identity.total_upper {
            Some(upper) => match self.expand(upper, &keep) {
                Ok(upper) => {
                    if !upper.dominates(&derived_total) {
                        return RangeAnswer::Refused(EngineRefusal {
                            kind: RefusalKind::NotDerivable,
                            exact_goal: goal,
                            detail: format!(
                                "the supplied total upper bound {} is below the bound {}
                                 derived from the facts",
                                upper.render(&self.symbols),
                                derived_total.render(&self.symbols)
                            ),
                        });
                    }
                    upper
                }
                Err(refusal) => return RangeAnswer::Refused(refusal),
            },
            None => derived_total,
        };

        let derived = match self.derive_carry(&total_upper, identity, obligation) {
            Ok(derived) => derived,
            Err(refusal) => return RangeAnswer::Refused(refusal),
        };
        match self.check_bound(obligation, &derived, &keep) {
            Ok(()) => RangeAnswer::Certified(match identity.lemma {
                Some(lemma) => RangeCertificate::KernelLemma {
                    lemma,
                    derived,
                    goal,
                    subject_digest: obligation.subject_digest(),
                },
                None => RangeCertificate::RadixFold {
                    corollary: "RADIX_FOLD_BOUNDED",
                    derived,
                    goal,
                    subject_digest: obligation.subject_digest(),
                },
            }),
            Err(refusal) => RangeAnswer::Refused(refusal),
        }
    }

    /// From `total = B^w * carry + residue`, `0 <= residue` and
    /// `total <= total_upper`, derive `carry <= total_upper DIV B^w`.
    fn derive_carry(
        &self,
        total_upper: &Poly,
        identity: &ConservationIdentity,
        obligation: &RangeObligation,
    ) -> Result<Poly, EngineRefusal> {
        let base_power = base_pow(self.base_bits, identity.window);
        // If the goal is a strict base-power window, the sharp statement
        // `carry < B^e` follows directly from `total_upper < B^(w+e)`; no
        // quotient is needed.
        if let RangeBound::LessThanBasePower(exponent) = obligation.bound {
            let total = self.instantiate(total_upper)?;
            let total = total.constant_value().ok_or_else(|| EngineRefusal {
                kind: RefusalKind::NotDerivable,
                exact_goal: total_upper.render(&self.symbols),
                detail: "the total did not instantiate to a constant".to_string(),
            })?;
            let window = base_pow(self.base_bits, identity.window + exponent);
            if total < window {
                let ceiling = base_pow(self.base_bits, exponent).sub(&ExactInt::one());
                return Ok(Poly::constant(ceiling));
            }
            return Err(EngineRefusal {
                kind: RefusalKind::NotDerivable,
                exact_goal: format!(
                    "{} DIV (2 EXP {}) < (2 EXP {})^{exponent}",
                    total_upper.render(&self.symbols),
                    self.base_bits * identity.window as u32,
                    self.base_bits
                ),
                detail: "the total bound does not fit the requested window".to_string(),
            });
        }

        // Otherwise divide the total upper bound by `B^w` exactly when the
        // nonconstant coefficients divide, and by the instantiated constant
        // otherwise.
        if let Some(quotient) = divide_poly(total_upper, &base_power) {
            return Ok(quotient);
        }

        // `B^w` does not divide the symbolic total term by term.  When the
        // requested bound keeps a free symbol (the aggregate carry `c <= y` on
        // an ADX execution), prove it directly from the defining inequality:
        // with `total = B^w*carry + residue`, `0 <= residue` and `total <= T`,
        //
        //   carry <= Q  <=>  B^w*carry <= T  <=  B^w*(Q+1) - 1
        //              <=  B^w*(Q+1) > T  (i.e. B^w*(Q+1) dominates T+1).
        //
        // This is exact polynomial domination and keeps `Q` symbolic; it is
        // how the ADX carry `c <= y` is recovered from the ADX path's own
        // conservation rather than from the generic per-limb fact (T11.63.3).
        if let RangeBound::AtMost(bound) = &obligation.bound {
            let keep = obligation.bound.keep();
            if !keep.is_empty() {
                let bound = self.expand(bound, &keep)?;
                let ceiling = bound.add(&Poly::one()).scale(&base_power);
                if ceiling.dominates(&total_upper.add(&Poly::one())) {
                    return Ok(bound);
                }
                return Err(self.not_derivable(
                    obligation,
                    &bound,
                    "the total does not sit below B^w*(Q+1)",
                ));
            }
        }

        let total = self.instantiate(total_upper)?.constant_value();
        let total = total.ok_or_else(|| EngineRefusal {
            kind: RefusalKind::NotDerivable,
            exact_goal: total_upper.render(&self.symbols),
            detail: "the total did not instantiate to a constant".to_string(),
        })?;
        let quotient = total.div_floor(&base_power).ok_or_else(|| EngineRefusal {
            kind: RefusalKind::NotDerivable,
            exact_goal: total_upper.render(&self.symbols),
            detail: "the total bound is negative or the base is zero".to_string(),
        })?;
        // The caller asked for a symbolic bound; a constant quotient is compared
        // by `check_bound`, which refuses when the bound remains symbolic.
        Ok(Poly::constant(quotient))
    }

    /// Check a derived upper bound against the requested bound.
    fn check_bound(
        &self,
        obligation: &RangeObligation,
        derived: &Poly,
        keep: &BTreeSet<u64>,
    ) -> Result<(), EngineRefusal> {
        match &obligation.bound {
            RangeBound::AtMost(bound) => {
                let bound = self.expand(bound, keep)?;
                if bound.dominates(derived) {
                    Ok(())
                } else {
                    Err(self.not_derivable(
                        obligation,
                        derived,
                        "the derived bound exceeds the requested bound",
                    ))
                }
            }
            RangeBound::LessThan(bound) => {
                let bound = self.expand(bound, keep)?;
                // Integer strictness: `derived < bound` follows from
                // `derived + 1 <= bound`.
                let successor = derived.add(&Poly::one());
                if bound.dominates(&successor) {
                    Ok(())
                } else {
                    Err(self.not_derivable(
                        obligation,
                        derived,
                        "the derived bound does not sit strictly below the requested bound",
                    ))
                }
            }
            RangeBound::LessThanBasePower(exponent) => {
                let instantiated = self.instantiate(derived)?;
                let value = instantiated.constant_value().ok_or_else(|| {
                    self.not_derivable(obligation, derived, "the derived bound is not constant")
                })?;
                let window = base_pow(self.base_bits, *exponent);
                if value < window {
                    Ok(())
                } else {
                    Err(self.not_derivable(
                        obligation,
                        derived,
                        "the derived bound reaches the requested window",
                    ))
                }
            }
        }
    }

    fn not_derivable(
        &self,
        obligation: &RangeObligation,
        derived: &Poly,
        detail: &str,
    ) -> EngineRefusal {
        EngineRefusal {
            kind: RefusalKind::NotDerivable,
            exact_goal: format!(
                "{} {}   [derived upper bound: {}]",
                obligation.quantity.render(),
                obligation.bound.render(self.base_bits, &self.symbols),
                derived.render(&self.symbols)
            ),
            detail: detail.to_string(),
        }
    }

    fn goal_text(&self, obligation: &RangeObligation) -> String {
        format!(
            "{} {}",
            obligation.quantity.render(),
            obligation.bound.render(self.base_bits, &self.symbols)
        )
    }

    fn conservation_goal_text(
        &self,
        obligation: &RangeObligation,
        identity: &ConservationIdentity,
    ) -> String {
        format!(
            "({} /\\ 0 <= {} /\\ {} <= {}) ==> {} {}",
            identity.statement,
            identity.residue.render(&self.symbols),
            identity.total.render(&self.symbols),
            identity
                .total_upper
                .as_ref()
                .map(|upper| upper.render(&self.symbols))
                .unwrap_or_else(|| self.derived_total_upper(identity)),
            obligation.quantity.render(),
            obligation.bound.render(self.base_bits, &self.symbols),
        )
    }

    fn derived_total_upper(&self, identity: &ConservationIdentity) -> String {
        self.expand(&identity.total, &BTreeSet::new())
            .map(|upper| upper.render(&self.symbols))
            .unwrap_or_else(|_| identity.total.render(&self.symbols))
    }

    fn premise_text(&self) -> String {
        let mut parts = Vec::new();
        for (id, interval) in &self.facts {
            let name = self
                .symbols
                .name(*id)
                .map(str::to_string)
                .unwrap_or_else(|| format!("sym{id}"));
            parts.push(format!(
                "0 <= {name} <= {}",
                interval.upper.render(&self.symbols)
            ));
        }
        parts.join(" /\\ ")
    }
}

/// The exact quotient of a polynomial by a positive constant, when every
/// nonconstant coefficient divides exactly and the remaining constant
/// remainder is below the divisor.  Returns `B^w`-division's quotient.
fn divide_poly(polynomial: &Poly, divisor: &ExactInt) -> Option<Poly> {
    if divisor.is_zero() || divisor.is_negative() {
        return None;
    }
    let mut terms: BTreeMap<Monomial, ExactInt> = BTreeMap::new();
    let mut remainder = ExactInt::zero();
    for (monomial, coefficient) in &polynomial.terms {
        if monomial.is_empty() {
            let quotient = coefficient.div_floor(divisor)?;
            remainder = coefficient.sub(&quotient.mul(divisor));
            if !quotient.is_zero() {
                terms.insert(Monomial::new(), quotient);
            }
            continue;
        }
        let quotient = coefficient.div_exact(divisor)?;
        terms.insert(monomial.clone(), quotient);
    }
    // `remainder < divisor` is guaranteed by `div_floor`, but make it explicit.
    if !(remainder < divisor.clone()) {
        return None;
    }
    Some(Poly { terms })
}

// ---------------------------------------------------------------------------
// The obligation record
// ---------------------------------------------------------------------------

/// The exact semantic subject an obligation is about: the executable, the
/// decoded region within it, and the machine state the quantity is evaluated in
/// (T11.63.3).
///
/// A range certificate is meaningful only for the subject it was minted from.
/// Two obligations that share a quantity and a bound but describe different
/// code must not share a certificate, so the executable/region/state identity is
/// part of the subject/context digest.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RangeSubject {
    /// The executable (e.g. `go:addMulVVW1024`, `x86:bignum_madd`).
    pub executable: String,
    /// The decoded region within the executable (basic block, loop, path).
    pub region: String,
    /// The machine state the quantity is evaluated in (before/after iteration).
    pub state: String,
}

impl RangeSubject {
    /// A subject named by its executable, region and state.
    pub fn new(
        executable: impl Into<String>,
        region: impl Into<String>,
        state: impl Into<String>,
    ) -> RangeSubject {
        RangeSubject {
            executable: executable.into(),
            region: region.into(),
            state: state.into(),
        }
    }
}

/// A range obligation: the exact record `{ subject, quantity, bound, source,
/// certificate }` the range engine closes or refuses.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RangeObligation {
    /// The exact semantic subject (executable/region/state) the claim is about.
    pub subject: RangeSubject,
    /// The value whose bound is claimed.
    pub quantity: Quantity,
    /// The requested bound.
    pub bound: RangeBound,
    /// Where the bound comes from.
    pub source: BoundSource,
    /// The closing state.
    pub certificate: CertificateState,
}

impl RangeObligation {
    fn new(
        subject: RangeSubject,
        quantity: Quantity,
        bound: RangeBound,
        source: BoundSource,
    ) -> RangeObligation {
        RangeObligation {
            subject,
            quantity,
            bound,
            source,
            certificate: CertificateState::Open,
        }
    }

    /// A bound on a decoded operand width.
    pub fn decoded_width(
        subject: RangeSubject,
        quantity: Quantity,
        operand: u64,
        limbs: u64,
        bound: RangeBound,
    ) -> RangeObligation {
        RangeObligation::new(
            subject,
            quantity,
            bound,
            BoundSource::DecodedWidth { operand, limbs },
        )
    }

    /// A bound on an arithmetic combination.
    pub fn arithmetic(
        subject: RangeSubject,
        quantity: Quantity,
        expression: Poly,
        bound: RangeBound,
        premise: impl Into<String>,
    ) -> RangeObligation {
        RangeObligation::new(
            subject,
            quantity,
            bound,
            BoundSource::Arithmetic {
                expression,
                premise: premise.into(),
                lemma: None,
            },
        )
    }

    /// A bound on the carry of a conservation identity.
    pub fn conservation(
        subject: RangeSubject,
        quantity: Quantity,
        identity: ConservationIdentity,
        bound: RangeBound,
    ) -> RangeObligation {
        RangeObligation::new(
            subject,
            quantity,
            bound,
            BoundSource::Conservation(identity),
        )
    }

    /// The exact subject/context digest.
    ///
    /// It binds together everything that makes the claim specific: the
    /// executable/region/state identity, the quantity, the requested bound, and
    /// the premise (the arithmetic premise, the decoded width, or the full
    /// conservation identity including its statement).  A certificate carries
    /// this digest, so a certificate for one subject never authenticates
    /// another.
    pub fn subject_digest(&self) -> String {
        let mut parts = Vec::new();
        parts.push(format!("executable={}", self.subject.executable));
        parts.push(format!("region={}", self.subject.region));
        parts.push(format!("state={}", self.subject.state));
        parts.push(format!("quantity={}", encode_quantity(&self.quantity)));
        parts.push(match &self.bound {
            RangeBound::AtMost(poly) => format!("bound=at_most:{}", encode_poly(poly)),
            RangeBound::LessThan(poly) => format!("bound=less_than:{}", encode_poly(poly)),
            RangeBound::LessThanBasePower(exponent) => {
                format!("bound=lt_base_power:{exponent}")
            }
        });
        match &self.source {
            BoundSource::DecodedWidth { operand, limbs } => {
                parts.push("source=decoded_width".to_string());
                parts.push(format!("operand={operand}"));
                parts.push(format!("limbs={limbs}"));
            }
            BoundSource::Arithmetic {
                expression,
                premise,
                lemma,
            } => {
                parts.push("source=arithmetic".to_string());
                parts.push(format!("expression={}", encode_poly(expression)));
                parts.push(format!("premise={premise}"));
                parts.push(format!("lemma={}", lemma.unwrap_or("-")));
            }
            BoundSource::Conservation(identity) => {
                parts.push("source=conservation".to_string());
                parts.push(format!("statement={}", identity.statement));
                parts.push(format!("window={}", identity.window));
                parts.push(format!("total={}", encode_poly(&identity.total)));
                parts.push(format!("carry={}", encode_poly(&identity.carry)));
                parts.push(format!("residue={}", encode_poly(&identity.residue)));
                parts.push(format!(
                    "residue_nonnegative={}",
                    identity.residue_nonnegative
                ));
                parts.push(format!(
                    "total_upper={}",
                    identity
                        .total_upper
                        .as_ref()
                        .map(encode_poly)
                        .unwrap_or_else(|| "none".to_string())
                ));
                parts.push(format!(
                    "missing_premise={}",
                    identity.missing_premise.as_deref().unwrap_or("-")
                ));
                parts.push(format!(
                    "inverse={}",
                    identity.depends_on_inverse_precondition
                ));
                parts.push(format!("lemma={}", identity.lemma.unwrap_or("-")));
            }
        }
        digest_parts("tekmerion.range.subject.v1", &parts)
    }

    /// Cite the kernel lemma that proves this obligation's exact goal.
    pub fn cite_kernel_lemma(&mut self, lemma: &'static str) {
        match &mut self.source {
            BoundSource::Arithmetic { lemma: slot, .. } => *slot = Some(lemma),
            BoundSource::Conservation(identity) => identity.lemma = Some(lemma),
            BoundSource::DecodedWidth { .. } => {}
        }
    }

    /// Adopt a certificate only when it was minted for exactly this subject.
    ///
    /// A certificate for subject A is refused for subject B: the subject/context
    /// digests differ.  This is the guard against reusing a range result across a
    /// different quantity, bound, premise, executable, region or state.
    pub fn adopt_certificate(
        &mut self,
        engine: &RangeEngine,
        certificate: RangeCertificate,
    ) -> Result<(), EngineRefusal> {
        let expected = self.subject_digest();
        if certificate.subject_digest() != expected {
            return Err(EngineRefusal {
                kind: RefusalKind::SubjectMismatch {
                    expected,
                    found: certificate.subject_digest().to_string(),
                },
                exact_goal: engine.goal_text(self),
                detail: "the range certificate was minted for a different subject \
                         (quantity, bound, premise or executable/region/state); it \
                         cannot certify this obligation"
                    .to_string(),
            });
        }
        self.certificate = CertificateState::Closed(certificate);
        Ok(())
    }

    /// Whether the recorded certificate (if any) was minted for the current
    /// subject.  An open obligation has no certificate, so this is `false`.
    pub fn certificate_matches_subject(&self) -> bool {
        match &self.certificate {
            CertificateState::Closed(certificate) => {
                certificate.subject_digest() == self.subject_digest()
            }
            _ => false,
        }
    }

    /// The answer recorded in the certificate field.
    pub fn answer(&self) -> Option<RangeAnswer> {
        match &self.certificate {
            CertificateState::Open => None,
            CertificateState::Closed(certificate) => {
                Some(RangeAnswer::Certified(certificate.clone()))
            }
            CertificateState::Refused(refusal) => Some(RangeAnswer::Refused(refusal.clone())),
        }
    }
}

// ---------------------------------------------------------------------------
// Concrete instantiations
// ---------------------------------------------------------------------------

/// The symbols of the Go generic per-limb bound.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GoGenericSymbols {
    /// `x_i`, a source limb.
    pub x: u64,
    /// `z_i`, a destination limb.
    pub z: u64,
    /// `y`, the multiplier limb.
    pub y: u64,
    /// `c_i`, the incoming carry.
    pub c: u64,
    /// `c_{i+1}`, the outgoing carry.
    pub carry: u64,
    /// `r_i`, the stored low limb.
    pub residue: u64,
}

/// The four Go generic obligations and the engine that closes them.
#[derive(Debug, Clone)]
pub struct GoGenericBounds {
    /// The engine holding the decoded-width facts.
    pub engine: RangeEngine,
    /// `z_i + x_i*y + c_i <= B*(y+1)-1`.
    pub sum: RangeObligation,
    /// `z_i + x_i*y + c_i <= B^2-1`.
    pub within_two_limbs: RangeObligation,
    /// `c_{i+1} <= y`.
    pub carry_at_most_y: RangeObligation,
    /// `c_{i+1} < B` (no third-limb overflow).
    pub carry_below_base: RangeObligation,
    /// The symbols.
    pub symbols: GoGenericSymbols,
}

/// The Go generic bound (T11.62.1.3).
///
/// The premises are exactly `0 <= x_i, z_i, y < B` and `0 <= c_i <= y`.  The
/// derived maximum is
///
/// ```text
/// z + x*y + c <= (B-1) + (B-1)*y + y = B*(y+1) - 1 <= B^2 - 1,
/// ```
///
/// so `c_{i+1} = (z + x*y + c) DIV B <= y` and no third limb is needed.  The
/// bound is _not_ a target constant: `x`, `z`, `y` and `c` are the decoded
/// operands and the incoming carry.
pub fn go_generic_bounds(base_bits: u32) -> GoGenericBounds {
    let mut engine = RangeEngine::new(base_bits);
    let x = engine.declare_width("x_i", 1);
    let z = engine.declare_width("z_i", 1);
    let y = engine.declare_width("y", 1);
    let c = engine.declare("c_i");
    let carry = engine.declare("c_(i+1)");
    let residue = engine.declare_width("r_i", 1);

    let y_poly = Poly::symbol(y);
    engine.assume_upper(c, y_poly.clone());

    let base = engine.base();
    let one = ExactInt::one();
    // The exact `B*(y+1) - 1 = B*y + (B-1)`.
    let upper = Poly::constant(base.sub(&one)).add(&Poly::symbol(y).scale(&base));
    let sum_expression = Poly::symbol(z)
        .add(&Poly::symbol(x).mul(&y_poly))
        .add(&Poly::symbol(c));
    let squared_ceiling = base.mul(&base).sub(&one);

    let mut sum = RangeObligation::arithmetic(
        RangeSubject::new("go:addMulVVW1024", "generic-path", "iteration i"),
        Quantity::value("z_i + x_i*y + c_i"),
        sum_expression.clone(),
        RangeBound::AtMost(upper.clone()),
        "0 <= x_i,z_i,y < B and 0 <= c_i <= y",
    );
    sum.cite_kernel_lemma("GO_GENERIC_LIMB_BOUND");
    let mut within_two_limbs = RangeObligation::arithmetic(
        RangeSubject::new("go:addMulVVW1024", "generic-path", "iteration i"),
        Quantity::value("z_i + x_i*y + c_i"),
        sum_expression.clone(),
        RangeBound::AtMost(Poly::constant(squared_ceiling)),
        "0 <= x_i,z_i,y < B and 0 <= c_i <= y",
    );
    within_two_limbs.cite_kernel_lemma("GO_GENERIC_TWO_LIMB_BOUND");

    let identity = ConservationIdentity {
        statement: "z_i + x_i*y + c_i = B*(c_(i+1)) + r_i".to_string(),
        window: 1,
        total: sum_expression,
        carry: Poly::symbol(carry),
        residue: Poly::symbol(residue),
        residue_nonnegative: true,
        total_upper: Some(upper),
        missing_premise: None,
        depends_on_inverse_precondition: false,
        lemma: None,
    };
    let mut carry_at_most_y = RangeObligation::conservation(
        RangeSubject::new("go:addMulVVW1024", "generic-path", "iteration i"),
        Quantity::value("c_(i+1)"),
        identity.clone(),
        RangeBound::AtMost(y_poly),
    );
    carry_at_most_y.cite_kernel_lemma("GO_GENERIC_CARRY_BOUND");
    let mut carry_below_base = RangeObligation::conservation(
        RangeSubject::new("go:addMulVVW1024", "generic-path", "iteration i"),
        Quantity::value("c_(i+1)"),
        identity,
        RangeBound::LessThanBasePower(1),
    );
    carry_below_base.cite_kernel_lemma("GO_GENERIC_CARRY_BELOW_B");

    GoGenericBounds {
        engine,
        sum,
        within_two_limbs,
        carry_at_most_y,
        carry_below_base,
        symbols: GoGenericSymbols {
            x,
            z,
            y,
            c,
            carry,
            residue,
        },
    }
}

/// The number of limbs in the Go `addMulVVW1024` operand (`1024 / 64 = 16`).
pub const GO_ADX_LIMBS: usize = 16;

/// The symbols of the Go ADX carry/flag bounds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GoAdxSymbols {
    /// The aggregate destination `Z` over the ADX pass.
    pub destination: u64,
    /// The source operand `X` over the ADX pass.
    pub source: u64,
    /// The multiplier limb `y`.
    pub multiplier: u64,
    /// The updated destination `Z'` (the conservation residue).
    pub destination_next: u64,
    /// The closing carry `c_16`.
    pub closing_carry: u64,
    /// `CF_19`.
    pub cf_final: u64,
    /// `OF_19`.
    pub of_final: u64,
    /// The stored result register `rbx@2`.
    pub result: u64,
}

/// The Go ADX carry and final-flag obligations.
#[derive(Debug, Clone)]
pub struct GoAdxBounds {
    /// The engine.
    pub engine: RangeEngine,
    /// `c_16 <= y`, derived from the ADX execution's own conservation.
    pub carry_at_most_y: RangeObligation,
    /// `c_16 < B`, derived from the same conservation.
    pub carry_below_base: RangeObligation,
    /// `CF_19 = 0`, using the ADX-derived carry bound.
    pub cf_zero: RangeObligation,
    /// `OF_19 = 0`.
    pub of_zero: RangeObligation,
    /// The symbols.
    pub symbols: GoAdxSymbols,
}

/// The Go ADX carry and final flags, derived from the ADX execution's own
/// aggregate conservation (T11.63.3).
///
/// Over the ADX iteration the decoded aggregate relation is
///
/// ```text
/// Z' + B^N * c = Z + X * y,      N = 16,
/// ```
///
/// with `0 <= Z'`, `Z < B^N`, `X < B^N` and `y < B`.  Because
///
/// ```text
/// Z + X*y <= (B^N - 1) + (B^N - 1)*y = B^N*(y+1) - (y+1),
/// ```
///
/// the carry satisfies
///
/// ```text
/// c = (Z + X*y - Z') DIV B^N <= y < B.
/// ```
///
/// This is the ADX path's *own* conservation; it is **not** the generic per-limb
/// `c <= y` borrowed from another path.  The closing carry `c_16` is declared
/// with [`RangeEngine::declare`], not [`RangeEngine::declare_width`], so the only
/// way it becomes bounded is this derivation.  The final closing reconciliation
///
/// ```text
/// rbx@2 + B*(CF@19 + OF@19) = c_16
/// ```
///
/// then closes `CF@19 = 0` and `OF@19 = 0` using the ADX-derived `c_16 <= y`.
pub fn go_adx_bounds(base_bits: u32) -> GoAdxBounds {
    go_adx_bounds_with_premise(base_bits, true)
}

/// The negative-control constructor: the ADX aggregate conservation premise is
/// removed.  The carry bound is therefore not derivable and the final flags
/// cannot close; no generic per-limb fact is borrowed in its place.
pub fn go_adx_bounds_without_conservation(base_bits: u32) -> GoAdxBounds {
    go_adx_bounds_with_premise(base_bits, false)
}

fn go_adx_bounds_with_premise(base_bits: u32, adx_conservation: bool) -> GoAdxBounds {
    let mut engine = RangeEngine::new(base_bits);
    let destination = engine.declare_width("Z@adx", GO_ADX_LIMBS as u64);
    let source = engine.declare_width("X@adx", GO_ADX_LIMBS as u64);
    let multiplier = engine.declare_width("y@adx", 1);
    let destination_next = engine.declare_width("Z'@adx", GO_ADX_LIMBS as u64);
    let closing_carry = engine.declare("c_16");
    let cf_final = engine.declare("CF@19");
    let of_final = engine.declare("OF@19");
    let result = engine.declare_width("rbx@2", 1);

    let y_poly = Poly::symbol(multiplier);
    let base = engine.base();

    // The ADX execution's own aggregate conservation `Z' + B^N*c = Z + X*y`.
    let adx_identity = ConservationIdentity {
        statement: format!("Z' + B^{GO_ADX_LIMBS}*c_16 = Z + X*y  (ADX execution)"),
        window: GO_ADX_LIMBS,
        total: Poly::symbol(destination).add(&Poly::symbol(source).mul(&y_poly)),
        carry: Poly::symbol(closing_carry),
        residue: Poly::symbol(destination_next),
        residue_nonnegative: true,
        total_upper: None,
        missing_premise: if adx_conservation {
            None
        } else {
            Some("the ADX execution's aggregate conservation Z' + B^N*c = Z + X*y".to_string())
        },
        depends_on_inverse_precondition: false,
        lemma: None,
    };
    let adx_subject = || RangeSubject::new("go:addMulVVW1024", "adx-path", "closing");
    let mut carry_at_most_y = RangeObligation::conservation(
        adx_subject(),
        Quantity::value("c_16"),
        adx_identity.clone(),
        RangeBound::AtMost(y_poly.clone()),
    );
    // Derive `c_16 <= y` from the ADX conservation and, only if it closes,
    // record the bound for the closing reconciliation.  No generic fact exists
    // for `c_16`: it is declared without a width.
    if matches!(
        engine.close(&mut carry_at_most_y),
        RangeAnswer::Certified(_)
    ) {
        engine.assume_upper(closing_carry, y_poly.clone());
    }
    let mut carry_below_base = RangeObligation::conservation(
        adx_subject(),
        Quantity::value("c_16"),
        adx_identity,
        RangeBound::LessThanBasePower(1),
    );
    let _ = engine.close(&mut carry_below_base);

    let of_poly = Poly::symbol(of_final);
    let cf_poly = Poly::symbol(cf_final);
    let result_poly = Poly::symbol(result);
    let total = Poly::symbol(closing_carry);

    let cf_identity = ConservationIdentity {
        statement: "rbx@2 + B*(CF@19 + OF@19) = c_16  (ADX closing reconciliation)".to_string(),
        window: 1,
        total: total.clone(),
        carry: cf_poly.clone(),
        residue: result_poly.clone().add(&of_poly.scale(&base)),
        residue_nonnegative: true,
        total_upper: None,
        missing_premise: None,
        depends_on_inverse_precondition: false,
        lemma: None,
    };
    let cf_zero = RangeObligation::conservation(
        adx_subject(),
        Quantity::value("CF@19"),
        cf_identity,
        RangeBound::AtMost(Poly::zero()),
    );

    // Once `CF@19 = 0`, the same reconciliation bounds `OF@19`.
    engine.assume_upper(cf_final, Poly::zero());
    let of_identity = ConservationIdentity {
        statement: "rbx@2 + B*(CF@19 + OF@19) = c_16, with CF@19 = 0  (ADX closing reconciliation)"
            .to_string(),
        window: 1,
        total,
        carry: of_poly,
        residue: result_poly.add(&cf_poly.scale(&base)),
        residue_nonnegative: true,
        total_upper: None,
        missing_premise: None,
        depends_on_inverse_precondition: false,
        lemma: None,
    };
    let of_zero = RangeObligation::conservation(
        adx_subject(),
        Quantity::value("OF@19"),
        of_identity,
        RangeBound::AtMost(Poly::zero()),
    );

    GoAdxBounds {
        engine,
        carry_at_most_y,
        carry_below_base,
        cf_zero,
        of_zero,
        symbols: GoAdxSymbols {
            destination,
            source,
            multiplier,
            destination_next,
            closing_carry,
            cf_final,
            of_final,
            result,
        },
    }
}

/// The x86 `madd` top-carry obligation and the derived three-word bound.
#[derive(Debug, Clone)]
pub struct X86MaddBounds {
    /// The engine.
    pub engine: RangeEngine,
    /// The bound on the three-word accumulator, derived from the digit bounds.
    pub accumulator_bound: Poly,
    /// `c4 = 0`.
    pub c4_zero: RangeObligation,
}

/// The x86 `madd` top carry `c4 = 0` (T11.62.3.3).
///
/// The stated premise is `ACC_BOUND_3WORD` in its derived form: with
/// `C <= B^2-1`, `z <= B-1` and `N <= B-1`,
///
/// ```text
/// C + z + N*(B-1)^2 <= B^3 - 2*B^2 + 4*B - 3 < B^3.
/// ```
///
/// The engine recomputes the right-hand side from the three digit bounds (it is
/// not supplied as a constant), then closes `c4 = 0` through the conservation
/// identity `accumulator = B^3*c4 + low_three_words`.
pub fn x86_madd_bounds(base_bits: u32) -> X86MaddBounds {
    let mut engine = RangeEngine::new(base_bits);
    let base = engine.base();
    let one = ExactInt::one();
    let two_word = base.mul(&base).sub(&one);
    let limb = base.sub(&one);

    let c = engine.declare("C");
    let z = engine.declare("z");
    let n = engine.declare("N");
    engine.assume_upper(c, Poly::constant(two_word.clone()));
    engine.assume_upper(z, Poly::constant(limb.clone()));
    engine.assume_upper(n, Poly::constant(limb.clone()));

    let product = Poly::constant(limb.clone()).pow(2);
    let total = Poly::symbol(c)
        .add(&Poly::symbol(z))
        .add(&Poly::symbol(n).mul(&product));
    let accumulator_bound = engine
        .instantiate(&total)
        .expect("the three digit bounds are concrete");

    // `A` is the actual three-word accumulator.  Its recorded upper bound is the
    // `ACC_BOUND_3WORD` expression, not a constant supplied by the caller.
    let accumulator = engine.declare("A");
    engine.assume_upper(accumulator, total);

    let carry = engine.declare("c4");
    let low_words = engine.declare_width("low_three_words", 3);
    let identity = ConservationIdentity {
        statement: "A = B^3*c4 + low_three_words".to_string(),
        window: 3,
        total: Poly::symbol(accumulator),
        carry: Poly::symbol(carry),
        residue: Poly::symbol(low_words),
        residue_nonnegative: true,
        total_upper: None,
        missing_premise: None,
        depends_on_inverse_precondition: false,
        lemma: None,
    };
    let c4_zero = RangeObligation::conservation(
        RangeSubject::new("x86:bignum_madd", "inner-loop", "top-word"),
        Quantity::value("c4"),
        identity,
        RangeBound::AtMost(Poly::zero()),
    );

    X86MaddBounds {
        engine,
        accumulator_bound,
        c4_zero,
    }
}

/// The Montgomery top-carry obligation (T11.62.1.2 / T11.62.4).
#[derive(Debug, Clone)]
pub struct MontgomeryTopCarry {
    /// The engine.
    pub engine: RangeEngine,
    /// The top-carry obligation.  It is expected to be refused.
    pub top_carry: RangeObligation,
    /// The exact unclosed goal printed by the discovery pipeline.
    pub exact_goal: String,
    /// Whether the closure would consume the inverse precondition.  It does not:
    /// the entry carries do (T11.62.4.1), the top carry needs the destination
    /// loop-carried frame.
    pub depends_on_inverse_precondition: bool,
}

/// The Montgomery top carry.
///
/// The discovery pipeline leaves the named top-carry relation
///
/// ```text
/// B*R*x14@2 = R*x14@0 + R*x13@0 + c0 + x10@0
/// ```
///
/// unclosed.  The exact missing premise is the destination-array loop-carried
/// frame `Z_p' = Z_{p+1}` together with the outer boundary `Z + W*C = X`; the
/// per-pass shift frame alone (`B*Z' = Z + d*N + top-carry`) does not imply it.
/// This obligation therefore refuses with that exact goal.  The inverse
/// precondition `n0*m0 = -1 (mod B)` is **not** what closes this top carry (it
/// cancels the entry carries); it is marked `false` only after the candidate is
/// admitted with that premise spelled out.
pub fn montgomery_top_carry(base_bits: u32) -> MontgomeryTopCarry {
    let mut engine = RangeEngine::new(base_bits);
    let r = engine.declare("R");
    let x14_2 = engine.declare("x14@2");
    let x14_0 = engine.declare("x14@0");
    let x13_0 = engine.declare("x13@0");
    let c0 = engine.declare("c0");
    let x10_0 = engine.declare("x10@0");
    let carry = engine.declare("top_carry");

    let total = Poly::constant(ExactInt::from_i64(1))
        .mul(&Poly::symbol(r))
        .mul(&Poly::symbol(x14_2))
        .scale(&engine.base());
    let residue = Poly::symbol(r)
        .mul(&Poly::symbol(x14_0))
        .add(&Poly::symbol(r).mul(&Poly::symbol(x13_0)))
        .add(&Poly::symbol(c0))
        .add(&Poly::symbol(x10_0));
    let exact_goal = "B*R*x14@2 = R*x14@0 + R*x13@0 + c0 + x10@0".to_string();
    let identity = ConservationIdentity {
        statement: exact_goal.clone(),
        window: 0,
        total,
        carry: Poly::symbol(carry),
        residue: residue.clone(),
        residue_nonnegative: true,
        total_upper: None,
        missing_premise: Some(
            "the destination-array loop-carried frame Z_p' = Z_(p+1) and the \
             outer boundary Z + W*C = X (the per-pass shift frame \
             B*Z' = Z + d*N + top-carry is not sufficient)"
                .to_string(),
        ),
        depends_on_inverse_precondition: false,
        lemma: None,
    };
    let top_carry = RangeObligation::conservation(
        RangeSubject::new("montgomery:redc", "top-carry", "outer-pass"),
        Quantity::value("top_carry"),
        identity,
        RangeBound::AtMost(Poly::zero()),
    );

    MontgomeryTopCarry {
        engine,
        top_carry,
        exact_goal,
        depends_on_inverse_precondition: false,
    }
}

// ---------------------------------------------------------------------------
// Pipeline entry point
// ---------------------------------------------------------------------------

/// Request a bound from the engine without owning the obligation mutably.  This
/// is the single entry point the derivation pipeline calls.
pub fn derive_range_bound(engine: &RangeEngine, obligation: &RangeObligation) -> RangeAnswer {
    engine.derive(obligation)
}

// ---------------------------------------------------------------------------
// Arithmetic helpers
// ---------------------------------------------------------------------------

/// `2^bits`, computed exactly by repeated doubling.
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

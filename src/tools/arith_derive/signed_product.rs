//! Shared certified signed-product recovery (T11.140.3).
//!
//! This module adds the generic mathematical vocabulary for signed differences,
//! sign masks, conditional negation, signed products and Karatsuba/polynomial
//! reconstruction to the existing normal-form and exact-certificate
//! architecture.  It adds no parallel solver and no routine-specific tactic:
//! every linear relation is certified by the existing
//! [`find_certificate_with_budgets`](super::linear_certificate::find_certificate_with_budgets)
//! span finder through [`certify_form_relation`], nonnegativity is an explicit
//! supplied witness, and the structural ring identities are checked by bounded
//! exact monomial normalisation.
//!
//! The four first-class forms are:
//!
//! * [`ConditionalNegationForm`] — the sign bit `b` (with its exact complement
//!   `1 - b` and nonnegativity witnesses), the sign mask `mask = (2^width - 1)*b`,
//!   the masked operand `x & mask = b*x`, and the conditional-negation value
//!   relation `out = x - 2*(b*x)` (signed) or
//!   `out + 2^width*wrap = x + mask - 2*(b*x) + b` (word);
//! * [`SignedDifferenceForm`] — `d = x1 - x0`, `m = |d|`, sign bit `b` and the
//!   exact sign-magnitude relation `d = (-1)^b m` (`d - m + 2*(b*m) = 0` with
//!   `m >= 0`), reusing the conditional-negation form;
//! * [`SignedProductForm`] — `D = (a1 - a0)(b0 - b1)` with the exact expansion
//!   `D = a1*b0 + a0*b1 - a1*b1 - a0*b0`, the sign bit
//!   `s = s_a XOR s_b = s_a + s_b - 2*(s_a*s_b)`, and the relation
//!   `signed_magnitude_product = (-1)^s * m_a * m_b` between the computed
//!   magnitude product and its mathematically correct sign;
//! * [`KaratsubaReconstructionForm`] — `A*C = P0 + B*(P0 + P2 + D) + B^2*P2`
//!   with `A = a0 + B*a1`, `C = b0 + B*b1`, `P0 = a0*b0`, `P2 = a1*b1` and the
//!   signed `D` of the embedded signed-product form.
//!
//! Sign bits remain integer 0/1 variables (their exact complements and
//! nonnegativity witnesses are required); there is no global case split and no
//! new solver.  Nothing here names a task id, benchmark target, curve modulus,
//! machine register or atom-name literal; atom roles are supplied by the
//! caller and recovered from shared machine semantics.

use std::collections::{BTreeMap, BTreeSet};

use super::exact_int::ExactInt;
use super::linear_certificate::{Budgets, Fraction, LinearForm, ObstructionRefusal};
use super::normal_forms::{
    certify_relation, ArithmeticNormalForm, CertifiedNormalForm, NormalFormBudget,
    NormalFormRefusal, RelationRefusalReason, MAX_NORMAL_FORM_WIDTH_BITS,
};
use super::relationship_discovery::{
    MachineSemantics, RelationshipClass, RelationshipRefusal, SuppliedNonnegativityWitness,
    VerificationEvidence,
};

// ---------------------------------------------------------------------------
// Local wrappers around the shared exact certifier and normal-form vocabulary
// ---------------------------------------------------------------------------

fn ratio_i64(value: i64) -> Fraction {
    Fraction::from_i64(value)
}

fn ratio_exact(value: &ExactInt) -> Fraction {
    Fraction::from_exact_int(value.clone())
}

fn linear_form(terms: &[(&str, Fraction)], constant: Fraction) -> LinearForm {
    let mut form = LinearForm::zero();
    for (atom, coefficient) in terms {
        form.atom(atom, coefficient.clone());
    }
    if !constant.is_zero() {
        form = form.with_constant(constant);
    }
    form
}

fn render_relation(relation: &LinearForm) -> String {
    let mut parts: Vec<String> = Vec::new();
    for atom in relation.atoms() {
        let coefficient = relation.coefficient(atom);
        if coefficient.is_zero() {
            continue;
        }
        parts.push(format!("{}*{atom}", render_fraction(&coefficient)));
    }
    if !relation.constant().is_zero() {
        parts.push(format!("const={}", render_fraction(relation.constant())));
    }
    if parts.is_empty() {
        "0".to_string()
    } else {
        parts.join("+")
    }
}

fn render_fraction(value: &Fraction) -> String {
    if value.is_integer() {
        format!("{}", value.numerator())
    } else {
        format!("{}/{}", value.numerator(), value.denominator())
    }
}

fn validate_width(width: u32, budget: &NormalFormBudget) -> Result<(), NormalFormRefusal> {
    if width == 0 || width > budget.max_width_bits {
        Err(NormalFormRefusal::WidthOutOfRange {
            width,
            maximum: budget.max_width_bits,
        })
    } else {
        Ok(())
    }
}

fn require_atom(role: &'static str, atom: &str) -> Result<(), NormalFormRefusal> {
    if atom.trim().is_empty() {
        Err(NormalFormRefusal::EmptyAtom { role })
    } else {
        Ok(())
    }
}

fn check_relation_budget(
    needed: usize,
    budget: &NormalFormBudget,
) -> Result<(), NormalFormRefusal> {
    if needed > budget.max_relations_per_form {
        Err(NormalFormRefusal::StepBudgetExceeded {
            limit: budget.max_relations_per_form,
            needed,
        })
    } else {
        Ok(())
    }
}

fn certify_form_relation(
    form: &'static str,
    semantics: &MachineSemantics,
    relation: &LinearForm,
    budgets: &Budgets,
) -> Result<VerificationEvidence, NormalFormRefusal> {
    match certify_relation(semantics, relation, budgets) {
        Ok(evidence) => Ok(evidence),
        Err(NormalFormRefusal::RelationNotCertified { reason, .. }) => {
            Err(NormalFormRefusal::RelationNotCertified {
                form,
                relation: render_relation(relation),
                reason,
            })
        }
        Err(other) => Err(other),
    }
}

/// Stable schema token for the signed-product certificate family.
pub const SIGNED_PRODUCT_SCHEMA: &str = "tekmerion.shared-signed-product/1";

/// Deterministic ceiling on the number of monomials in one structural check.
pub const MAX_SIGNED_MONOMIAL_TERMS: usize = 64;

/// Deterministic ceiling on one monomial exponent in a structural check.
pub const MAX_SIGNED_MONOMIAL_EXPONENT: u32 = 8;

// ---------------------------------------------------------------------------
// Small shared helpers
// ---------------------------------------------------------------------------

fn derived_mask_constant(width_bits: u32) -> ExactInt {
    if width_bits == 0 || width_bits > MAX_NORMAL_FORM_WIDTH_BITS {
        ExactInt::zero()
    } else {
        ExactInt::one().shl(width_bits as u64).sub(&ExactInt::one())
    }
}

fn width_base(width_bits: u32) -> Result<ExactInt, NormalFormRefusal> {
    if width_bits == 0 || width_bits > MAX_NORMAL_FORM_WIDTH_BITS {
        Err(NormalFormRefusal::WidthOutOfRange {
            width: width_bits,
            maximum: MAX_NORMAL_FORM_WIDTH_BITS,
        })
    } else {
        Ok(ExactInt::one().shl(width_bits as u64))
    }
}

fn check_unique_roles(roles: &[(&'static str, &str)]) -> Result<(), NormalFormRefusal> {
    for (role, atom) in roles {
        require_atom(role, atom)?;
    }
    for (index, (role, atom)) in roles.iter().enumerate() {
        for (other_role, other_atom) in roles.iter().take(index) {
            if atom == other_atom {
                return Err(NormalFormRefusal::InvalidAtomRole {
                    role,
                    detail: format!("atom `{atom}` duplicates role `{other_role}`"),
                });
            }
        }
    }
    Ok(())
}

fn require_nonnegative_witness(
    semantics: &MachineSemantics,
    atom: &str,
    role: &'static str,
) -> Result<SuppliedNonnegativityWitness, NormalFormRefusal> {
    match semantics.nonnegativity_for(atom) {
        Some(witness) if !witness.lower.numerator().is_negative() => Ok(witness.clone()),
        Some(witness) => Err(NormalFormRefusal::NegativeNonnegativityWitness {
            atom: atom.to_string(),
            role,
            lower: witness.lower.numerator().clone(),
        }),
        None => Err(NormalFormRefusal::MissingNonnegativityWitness {
            atom: atom.to_string(),
            role,
        }),
    }
}

fn dedup_witnesses(witnesses: &mut Vec<SuppliedNonnegativityWitness>) {
    let mut seen: BTreeSet<String> = BTreeSet::new();
    witnesses.retain(|witness| seen.insert(witness.atom.clone()));
}

/// One declared product monomial `atom = left * right`.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct SignedMonomial {
    pub atom: String,
    pub left: String,
    pub right: String,
}

impl SignedMonomial {
    pub fn new(
        atom: impl Into<String>,
        left: impl Into<String>,
        right: impl Into<String>,
    ) -> SignedMonomial {
        SignedMonomial {
            atom: atom.into(),
            left: left.into(),
            right: right.into(),
        }
    }

    /// Does the declared operand pair agree with `(left, right)` up to the
    /// commutativity of multiplication?
    pub fn matches(&self, left: &str, right: &str) -> bool {
        (self.left == left && self.right == right) || (self.left == right && self.right == left)
    }

    pub fn validate(&self, role: &'static str) -> Result<(), NormalFormRefusal> {
        require_atom(role, &self.atom)?;
        require_atom(role, &self.left)?;
        require_atom(role, &self.right)?;
        if self.atom == self.left || self.atom == self.right {
            return Err(NormalFormRefusal::InvalidAtomRole {
                role,
                detail: format!(
                    "monomial atom `{}` must differ from its operand(s)",
                    self.atom
                ),
            });
        }
        Ok(())
    }

    pub fn render(&self) -> String {
        format!("{} = {}*{}", self.atom, self.left, self.right)
    }
}

// ---------------------------------------------------------------------------
// Bounded exact monomial normalisation (structural ring checks only)
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct MonomialKey(Vec<(String, u32)>);

#[derive(Clone, Debug, Default)]
struct Poly {
    terms: BTreeMap<MonomialKey, ExactInt>,
}

fn poly_constant(value: &ExactInt) -> Poly {
    let mut terms = BTreeMap::new();
    if !value.is_zero() {
        terms.insert(MonomialKey(Vec::new()), value.clone());
    }
    Poly { terms }
}

fn poly_var(name: &str) -> Poly {
    let mut terms = BTreeMap::new();
    terms.insert(MonomialKey(vec![(name.to_string(), 1)]), ExactInt::one());
    Poly { terms }
}

fn poly_bounded(terms: BTreeMap<MonomialKey, ExactInt>) -> Result<Poly, NormalFormRefusal> {
    let nonzero: BTreeMap<MonomialKey, ExactInt> = terms
        .into_iter()
        .filter(|(_, coefficient)| !coefficient.is_zero())
        .collect();
    if nonzero.len() > MAX_SIGNED_MONOMIAL_TERMS {
        return Err(NormalFormRefusal::MonomialBudgetExceeded {
            terms: nonzero.len(),
            limit: MAX_SIGNED_MONOMIAL_TERMS,
        });
    }
    Ok(Poly { terms: nonzero })
}

fn monomial_mul(left: &MonomialKey, right: &MonomialKey) -> Result<MonomialKey, NormalFormRefusal> {
    let mut exponents: BTreeMap<String, u32> = BTreeMap::new();
    for (name, exponent) in left.0.iter().chain(right.0.iter()) {
        let slot = exponents.entry(name.clone()).or_insert(0);
        *slot = slot
            .checked_add(*exponent)
            .ok_or(NormalFormRefusal::MonomialBudgetExceeded {
                terms: 1,
                limit: MAX_SIGNED_MONOMIAL_TERMS,
            })?;
        if *slot > MAX_SIGNED_MONOMIAL_EXPONENT {
            return Err(NormalFormRefusal::MonomialBudgetExceeded {
                terms: *slot as usize,
                limit: MAX_SIGNED_MONOMIAL_EXPONENT as usize,
            });
        }
    }
    let key = exponents
        .into_iter()
        .filter(|(_, exponent)| *exponent > 0)
        .collect();
    Ok(MonomialKey(key))
}

fn poly_add(left: &Poly, right: &Poly) -> Result<Poly, NormalFormRefusal> {
    let mut terms = left.terms.clone();
    for (key, coefficient) in &right.terms {
        let entry = terms.entry(key.clone()).or_insert_with(ExactInt::zero);
        *entry = entry.add(coefficient);
    }
    poly_bounded(terms)
}

fn poly_neg(value: &Poly) -> Poly {
    Poly {
        terms: value
            .terms
            .iter()
            .map(|(key, coefficient)| (key.clone(), coefficient.neg()))
            .collect(),
    }
}

fn poly_sub(left: &Poly, right: &Poly) -> Result<Poly, NormalFormRefusal> {
    poly_add(left, &poly_neg(right))
}

fn poly_scale(value: &Poly, factor: &ExactInt) -> Result<Poly, NormalFormRefusal> {
    let terms = value
        .terms
        .iter()
        .map(|(key, coefficient)| (key.clone(), coefficient.mul(factor)))
        .collect();
    poly_bounded(terms)
}

fn poly_mul(left: &Poly, right: &Poly) -> Result<Poly, NormalFormRefusal> {
    let mut terms: BTreeMap<MonomialKey, ExactInt> = BTreeMap::new();
    for (left_key, left_coefficient) in &left.terms {
        for (right_key, right_coefficient) in &right.terms {
            let key = monomial_mul(left_key, right_key)?;
            let product = left_coefficient.mul(right_coefficient);
            let entry = terms.entry(key).or_insert_with(ExactInt::zero);
            *entry = entry.add(&product);
            if terms.len() > MAX_SIGNED_MONOMIAL_TERMS.saturating_mul(4) {
                return Err(NormalFormRefusal::MonomialBudgetExceeded {
                    terms: terms.len(),
                    limit: MAX_SIGNED_MONOMIAL_TERMS,
                });
            }
        }
    }
    poly_bounded(terms)
}

fn poly_eq(left: &Poly, right: &Poly) -> Result<bool, NormalFormRefusal> {
    let difference = poly_sub(left, right)?;
    Ok(difference.terms.is_empty())
}

fn poly_of_monomial(monomial: &SignedMonomial) -> Result<Poly, NormalFormRefusal> {
    poly_mul(&poly_var(&monomial.left), &poly_var(&monomial.right))
}

// ---------------------------------------------------------------------------
// Conditional negation / sign mask
// ---------------------------------------------------------------------------

/// A certified sign mask and conditional-negation form.
///
/// `sign_bit` and `sign_complement` are integer 0/1 atoms with exact
/// nonnegativity witnesses; `mask = (2^width - 1) * sign_bit`; `masked` is the
/// declared monomial `sign_bit * input`.  With `wrap = None` the output is the
/// signed conditional negation `output = input - 2*masked`; with a `wrap` atom
/// the word relation is
/// `output + 2^width*wrap = input + mask - 2*masked + sign_bit`.  An optional
/// `range_complement` certifies the word range `0 <= output <= 2^width - 1`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConditionalNegationForm {
    pub width_bits: u32,
    pub mask_constant: ExactInt,
    pub input: String,
    pub sign_bit: String,
    pub sign_complement: String,
    pub mask: String,
    pub masked: SignedMonomial,
    pub output: String,
    pub wrap: Option<String>,
    pub range_complement: Option<String>,
}

impl ConditionalNegationForm {
    pub fn new(
        width_bits: u32,
        input: impl Into<String>,
        sign_bit: impl Into<String>,
        sign_complement: impl Into<String>,
        mask: impl Into<String>,
        masked: SignedMonomial,
        output: impl Into<String>,
    ) -> ConditionalNegationForm {
        ConditionalNegationForm {
            width_bits,
            mask_constant: derived_mask_constant(width_bits),
            input: input.into(),
            sign_bit: sign_bit.into(),
            sign_complement: sign_complement.into(),
            mask: mask.into(),
            masked,
            output: output.into(),
            wrap: None,
            range_complement: None,
        }
    }

    pub fn with_wrap(mut self, wrap: impl Into<String>) -> ConditionalNegationForm {
        self.wrap = Some(wrap.into());
        self
    }

    pub fn with_range_complement(
        mut self,
        complement: impl Into<String>,
    ) -> ConditionalNegationForm {
        self.range_complement = Some(complement.into());
        self
    }

    pub fn validate(&self, budget: &NormalFormBudget) -> Result<(), NormalFormRefusal> {
        validate_width(self.width_bits, budget)?;
        let expected = derived_mask_constant(self.width_bits);
        if self.mask_constant != expected {
            return Err(NormalFormRefusal::MalformedSignedConstant {
                role: "conditional_negation.mask_constant",
                expected,
                actual: self.mask_constant.clone(),
            });
        }
        self.masked.validate("conditional_negation.masked")?;
        if !self.masked.matches(&self.sign_bit, &self.input) {
            return Err(NormalFormRefusal::MonomialMismatch {
                role: "conditional_negation.masked",
                detail: format!(
                    "expected product of `{}` and `{}`, got `{}*{}`",
                    self.sign_bit, self.input, self.masked.left, self.masked.right
                ),
            });
        }
        let mut roles: Vec<(&'static str, &str)> = vec![
            ("conditional_negation.input", self.input.as_str()),
            ("conditional_negation.sign_bit", self.sign_bit.as_str()),
            (
                "conditional_negation.sign_complement",
                self.sign_complement.as_str(),
            ),
            ("conditional_negation.mask", self.mask.as_str()),
            ("conditional_negation.masked", self.masked.atom.as_str()),
            ("conditional_negation.output", self.output.as_str()),
        ];
        if let Some(wrap) = &self.wrap {
            roles.push(("conditional_negation.wrap", wrap.as_str()));
        }
        if let Some(complement) = &self.range_complement {
            roles.push(("conditional_negation.range_complement", complement.as_str()));
        }
        check_unique_roles(&roles)?;
        let relation_count = 3 + usize::from(self.range_complement.is_some());
        check_relation_budget(relation_count, budget)?;
        Ok(())
    }

    /// Exact linear relations with stable role labels prefixed by `prefix`.
    pub fn labeled_relations(
        &self,
        prefix: &str,
    ) -> Result<Vec<(String, LinearForm)>, NormalFormRefusal> {
        let base = width_base(self.width_bits)?;
        let bm1 = base.sub(&ExactInt::one());
        let bm1_f = ratio_exact(&bm1);
        let mut out = Vec::with_capacity(4);
        out.push((
            format!("{prefix}bit_domain"),
            linear_form(
                &[
                    (self.sign_bit.as_str(), ratio_i64(1)),
                    (self.sign_complement.as_str(), ratio_i64(1)),
                ],
                Fraction::from_i64(-1),
            ),
        ));
        out.push((
            format!("{prefix}sign_mask"),
            linear_form(
                &[
                    (self.mask.as_str(), ratio_i64(1)),
                    (self.sign_bit.as_str(), bm1_f.neg()),
                ],
                Fraction::zero(),
            ),
        ));
        let value_relation = match &self.wrap {
            Some(wrap) => linear_form(
                &[
                    (self.output.as_str(), ratio_i64(1)),
                    (wrap.as_str(), ratio_exact(&base)),
                    (self.input.as_str(), ratio_i64(-1)),
                    (self.mask.as_str(), ratio_i64(-1)),
                    (self.masked.atom.as_str(), ratio_i64(2)),
                    (self.sign_bit.as_str(), ratio_i64(-1)),
                ],
                Fraction::zero(),
            ),
            None => linear_form(
                &[
                    (self.output.as_str(), ratio_i64(1)),
                    (self.input.as_str(), ratio_i64(-1)),
                    (self.masked.atom.as_str(), ratio_i64(2)),
                ],
                Fraction::zero(),
            ),
        };
        out.push((format!("{prefix}value"), value_relation));
        if let Some(complement) = &self.range_complement {
            out.push((
                format!("{prefix}range"),
                linear_form(
                    &[
                        (self.output.as_str(), ratio_i64(1)),
                        (complement.as_str(), ratio_i64(1)),
                    ],
                    bm1_f.neg(),
                ),
            ));
        }
        Ok(out)
    }

    pub fn relations(&self) -> Result<Vec<LinearForm>, NormalFormRefusal> {
        Ok(self
            .labeled_relations("")?
            .into_iter()
            .map(|(_, relation)| relation)
            .collect())
    }

    pub fn render(&self) -> String {
        let width = self.width_bits;
        let mut out = match &self.wrap {
            Some(wrap) => format!(
                "{} + 2^{}*{} = {} + {} - 2*{} + {} [{} = (2^{}-1)*{}; {} = {}*{}]",
                self.output,
                width,
                wrap,
                self.input,
                self.mask,
                self.masked.atom,
                self.sign_bit,
                self.mask,
                width,
                self.sign_bit,
                self.masked.atom,
                self.sign_bit,
                self.input
            ),
            None => format!(
                "{} = {} - 2*{} [{} = (2^{}-1)*{}; {} = {}*{}]",
                self.output,
                self.input,
                self.masked.atom,
                self.mask,
                width,
                self.sign_bit,
                self.masked.atom,
                self.sign_bit,
                self.input
            ),
        };
        if let Some(complement) = &self.range_complement {
            out.push_str(&format!(
                "; {} + {} = 2^{}-1",
                self.output, complement, width
            ));
        }
        out
    }
}

/// One exact linear relation certified by the shared span certifier.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CertifiedSignedRelation {
    pub role: String,
    pub relation: LinearForm,
    pub evidence: VerificationEvidence,
}

/// A certified conditional-negation / sign-mask form.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CertifiedConditionalNegation {
    pub form: ConditionalNegationForm,
    pub value_relation: LinearForm,
    pub mask_relation: LinearForm,
    pub relations: Vec<CertifiedSignedRelation>,
    pub witnesses: Vec<SuppliedNonnegativityWitness>,
}

impl CertifiedConditionalNegation {
    pub fn relation(&self, role: &str) -> Option<&CertifiedSignedRelation> {
        self.relations.iter().find(|entry| entry.role == role)
    }
}

pub fn certify_conditional_negation(
    form: &ConditionalNegationForm,
    semantics: &MachineSemantics,
    budget: &NormalFormBudget,
) -> Result<CertifiedConditionalNegation, NormalFormRefusal> {
    budget.validate()?;
    form.validate(budget)?;
    let budgets = budget.linear_budgets();
    let mut relations = Vec::with_capacity(4);
    for (role, relation) in form.labeled_relations("")? {
        let evidence =
            certify_form_relation("conditional_negation", semantics, &relation, &budgets)?;
        relations.push(CertifiedSignedRelation {
            role,
            relation,
            evidence,
        });
    }
    let mut witnesses = vec![
        require_nonnegative_witness(semantics, &form.sign_bit, "conditional_negation.sign_bit")?,
        require_nonnegative_witness(
            semantics,
            &form.sign_complement,
            "conditional_negation.sign_complement",
        )?,
    ];
    if form.wrap.is_some() || form.range_complement.is_some() {
        witnesses.push(require_nonnegative_witness(
            semantics,
            &form.output,
            "conditional_negation.output",
        )?);
    }
    if let Some(wrap) = &form.wrap {
        witnesses.push(require_nonnegative_witness(
            semantics,
            wrap,
            "conditional_negation.wrap",
        )?);
    }
    if let Some(complement) = &form.range_complement {
        witnesses.push(require_nonnegative_witness(
            semantics,
            complement,
            "conditional_negation.range_complement",
        )?);
    }
    dedup_witnesses(&mut witnesses);
    let value_relation = relations
        .iter()
        .find(|entry| entry.role == "value")
        .map(|entry| entry.relation.clone())
        .ok_or_else(|| NormalFormRefusal::MissingNormalForm {
            family: "signed",
            kind: "conditional_negation.value",
            detail: "certified relations lost the value relation".to_string(),
        })?;
    let mask_relation = relations
        .iter()
        .find(|entry| entry.role == "sign_mask")
        .map(|entry| entry.relation.clone())
        .ok_or_else(|| NormalFormRefusal::MissingNormalForm {
            family: "signed",
            kind: "conditional_negation.sign_mask",
            detail: "certified relations lost the sign-mask relation".to_string(),
        })?;
    Ok(CertifiedConditionalNegation {
        form: form.clone(),
        value_relation,
        mask_relation,
        relations,
        witnesses,
    })
}

// ---------------------------------------------------------------------------
// Signed difference
// ---------------------------------------------------------------------------

/// A certified signed difference `d = x1 - x0` with magnitude `m = |d|`, sign
/// bit `b`, sign mask and masked magnitude `b*m`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SignedDifferenceForm {
    pub width_bits: u32,
    pub minuend: String,
    pub subtrahend: String,
    pub difference: String,
    pub magnitude: String,
    pub sign_bit: String,
    pub sign_complement: String,
    pub sign_mask: String,
    pub masked_magnitude: SignedMonomial,
}

impl SignedDifferenceForm {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        width_bits: u32,
        minuend: impl Into<String>,
        subtrahend: impl Into<String>,
        difference: impl Into<String>,
        magnitude: impl Into<String>,
        sign_bit: impl Into<String>,
        sign_complement: impl Into<String>,
        sign_mask: impl Into<String>,
        masked_magnitude: SignedMonomial,
    ) -> SignedDifferenceForm {
        SignedDifferenceForm {
            width_bits,
            minuend: minuend.into(),
            subtrahend: subtrahend.into(),
            difference: difference.into(),
            magnitude: magnitude.into(),
            sign_bit: sign_bit.into(),
            sign_complement: sign_complement.into(),
            sign_mask: sign_mask.into(),
            masked_magnitude,
        }
    }

    /// The conditional-negation subform representing `d = (-1)^b m`.
    pub fn conditional_negation(&self) -> ConditionalNegationForm {
        ConditionalNegationForm {
            width_bits: self.width_bits,
            mask_constant: derived_mask_constant(self.width_bits),
            input: self.magnitude.clone(),
            sign_bit: self.sign_bit.clone(),
            sign_complement: self.sign_complement.clone(),
            mask: self.sign_mask.clone(),
            masked: self.masked_magnitude.clone(),
            output: self.difference.clone(),
            wrap: None,
            range_complement: None,
        }
    }

    pub fn validate(&self, budget: &NormalFormBudget) -> Result<(), NormalFormRefusal> {
        validate_width(self.width_bits, budget)?;
        self.conditional_negation().validate(budget)?;
        self.masked_magnitude
            .validate("signed_difference.masked_magnitude")?;
        if !self
            .masked_magnitude
            .matches(&self.sign_bit, &self.magnitude)
        {
            return Err(NormalFormRefusal::MonomialMismatch {
                role: "signed_difference.masked_magnitude",
                detail: format!(
                    "expected product of `{}` and `{}`, got `{}*{}`",
                    self.sign_bit,
                    self.magnitude,
                    self.masked_magnitude.left,
                    self.masked_magnitude.right
                ),
            });
        }
        let roles: [(&'static str, &str); 8] = [
            ("signed_difference.minuend", self.minuend.as_str()),
            ("signed_difference.subtrahend", self.subtrahend.as_str()),
            ("signed_difference.difference", self.difference.as_str()),
            ("signed_difference.magnitude", self.magnitude.as_str()),
            ("signed_difference.sign_bit", self.sign_bit.as_str()),
            (
                "signed_difference.sign_complement",
                self.sign_complement.as_str(),
            ),
            ("signed_difference.sign_mask", self.sign_mask.as_str()),
            (
                "signed_difference.masked_magnitude",
                self.masked_magnitude.atom.as_str(),
            ),
        ];
        check_unique_roles(&roles)?;
        check_relation_budget(4, budget)?;
        Ok(())
    }

    pub fn labeled_relations(
        &self,
        prefix: &str,
    ) -> Result<Vec<(String, LinearForm)>, NormalFormRefusal> {
        let mut out = Vec::with_capacity(4);
        out.extend(
            self.conditional_negation()
                .labeled_relations(&format!("{prefix}conditional."))?,
        );
        out.push((
            format!("{prefix}difference"),
            linear_form(
                &[
                    (self.difference.as_str(), ratio_i64(1)),
                    (self.minuend.as_str(), ratio_i64(-1)),
                    (self.subtrahend.as_str(), ratio_i64(1)),
                ],
                Fraction::zero(),
            ),
        ));
        Ok(out)
    }

    pub fn relations(&self) -> Result<Vec<LinearForm>, NormalFormRefusal> {
        Ok(self
            .labeled_relations("")?
            .into_iter()
            .map(|(_, relation)| relation)
            .collect())
    }

    pub fn render(&self) -> String {
        format!(
            "{} = {} - {}; {} = |{}|; {} >= 0; {} = (-1)^{} * {} [{}]",
            self.difference,
            self.minuend,
            self.subtrahend,
            self.magnitude,
            self.difference,
            self.magnitude,
            self.difference,
            self.sign_bit,
            self.magnitude,
            self.conditional_negation().render()
        )
    }
}

/// A certified signed-difference form.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CertifiedSignedDifference {
    pub form: SignedDifferenceForm,
    pub difference_relation: LinearForm,
    pub sign_value_relation: LinearForm,
    pub relations: Vec<CertifiedSignedRelation>,
    pub witnesses: Vec<SuppliedNonnegativityWitness>,
}

impl CertifiedSignedDifference {
    pub fn relation(&self, role: &str) -> Option<&CertifiedSignedRelation> {
        self.relations.iter().find(|entry| entry.role == role)
    }
}

pub fn certify_signed_difference(
    form: &SignedDifferenceForm,
    semantics: &MachineSemantics,
    budget: &NormalFormBudget,
) -> Result<CertifiedSignedDifference, NormalFormRefusal> {
    budget.validate()?;
    form.validate(budget)?;
    let budgets = budget.linear_budgets();
    let mut relations = Vec::with_capacity(4);
    for (role, relation) in form.labeled_relations("")? {
        let evidence = certify_form_relation("signed_difference", semantics, &relation, &budgets)?;
        relations.push(CertifiedSignedRelation {
            role,
            relation,
            evidence,
        });
    }
    let mut witnesses = vec![
        require_nonnegative_witness(semantics, &form.magnitude, "signed_difference.magnitude")?,
        require_nonnegative_witness(semantics, &form.sign_bit, "signed_difference.sign_bit")?,
        require_nonnegative_witness(
            semantics,
            &form.sign_complement,
            "signed_difference.sign_complement",
        )?,
    ];
    dedup_witnesses(&mut witnesses);
    let difference_relation = relations
        .iter()
        .find(|entry| entry.role == "difference")
        .map(|entry| entry.relation.clone())
        .ok_or_else(|| NormalFormRefusal::MissingNormalForm {
            family: "signed",
            kind: "signed_difference.difference",
            detail: "certified relations lost the difference relation".to_string(),
        })?;
    let sign_value_relation = relations
        .iter()
        .find(|entry| entry.role == "conditional.value")
        .map(|entry| entry.relation.clone())
        .ok_or_else(|| NormalFormRefusal::MissingNormalForm {
            family: "signed",
            kind: "signed_difference.sign_value",
            detail: "certified relations lost the sign-magnitude value relation".to_string(),
        })?;
    Ok(CertifiedSignedDifference {
        form: form.clone(),
        difference_relation,
        sign_value_relation,
        relations,
        witnesses,
    })
}

// ---------------------------------------------------------------------------
// Signed product
// ---------------------------------------------------------------------------

/// The four product monomials of `(a1 - a0)(b0 - b1)`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SignedProductExpansion {
    pub a1b0: SignedMonomial,
    pub a0b1: SignedMonomial,
    pub a1b1: SignedMonomial,
    pub a0b0: SignedMonomial,
}

impl SignedProductExpansion {
    pub fn new(
        a1b0: SignedMonomial,
        a0b1: SignedMonomial,
        a1b1: SignedMonomial,
        a0b0: SignedMonomial,
    ) -> SignedProductExpansion {
        SignedProductExpansion {
            a1b0,
            a0b1,
            a1b1,
            a0b0,
        }
    }

    fn validate(&self, a0: &str, a1: &str, b0: &str, b1: &str) -> Result<(), NormalFormRefusal> {
        for (role, monomial, left, right) in [
            ("signed_product.term_a1b0", &self.a1b0, a1, b0),
            ("signed_product.term_a0b1", &self.a0b1, a0, b1),
            ("signed_product.term_a1b1", &self.a1b1, a1, b1),
            ("signed_product.term_a0b0", &self.a0b0, a0, b0),
        ] {
            monomial.validate(role)?;
            if !monomial.matches(left, right) {
                return Err(NormalFormRefusal::MonomialMismatch {
                    role,
                    detail: format!(
                        "expected product of `{left}` and `{right}`, got `{}*{}`",
                        monomial.left, monomial.right
                    ),
                });
            }
        }
        Ok(())
    }
}

/// A certified signed product `D = (a1 - a0)(b0 - b1)` with the exact
/// four-term expansion and the sign/magnitude-product relation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SignedProductForm {
    pub width_bits: u32,
    pub a0: String,
    pub a1: String,
    pub b0: String,
    pub b1: String,
    pub left: SignedDifferenceForm,
    pub right: SignedDifferenceForm,
    pub terms: SignedProductExpansion,
    pub signed_product: SignedMonomial,
    pub magnitude_product: SignedMonomial,
    pub sign_and: SignedMonomial,
    pub product_sign_bit: String,
    pub product_sign_complement: String,
    pub product_sign_mask: String,
    pub product_masked_magnitude: SignedMonomial,
    pub signed_magnitude_product: String,
}

impl SignedProductForm {
    /// The conditional-negation subform representing
    /// `signed_magnitude_product = (-1)^s * magnitude_product`.
    pub fn product_conditional_negation(&self) -> ConditionalNegationForm {
        ConditionalNegationForm {
            width_bits: self.width_bits,
            mask_constant: derived_mask_constant(self.width_bits),
            input: self.magnitude_product.atom.clone(),
            sign_bit: self.product_sign_bit.clone(),
            sign_complement: self.product_sign_complement.clone(),
            mask: self.product_sign_mask.clone(),
            masked: self.product_masked_magnitude.clone(),
            output: self.signed_magnitude_product.clone(),
            wrap: None,
            range_complement: None,
        }
    }

    /// Every atom role used by this form, in deterministic order.  Used by the
    /// Karatsuba composition to reject role collisions.
    pub fn role_atoms(&self) -> Vec<String> {
        vec![
            self.a0.clone(),
            self.a1.clone(),
            self.b0.clone(),
            self.b1.clone(),
            self.left.difference.clone(),
            self.left.magnitude.clone(),
            self.left.sign_bit.clone(),
            self.left.sign_complement.clone(),
            self.left.sign_mask.clone(),
            self.left.masked_magnitude.atom.clone(),
            self.right.difference.clone(),
            self.right.magnitude.clone(),
            self.right.sign_bit.clone(),
            self.right.sign_complement.clone(),
            self.right.sign_mask.clone(),
            self.right.masked_magnitude.atom.clone(),
            self.terms.a1b0.atom.clone(),
            self.terms.a0b1.atom.clone(),
            self.terms.a1b1.atom.clone(),
            self.terms.a0b0.atom.clone(),
            self.signed_product.atom.clone(),
            self.magnitude_product.atom.clone(),
            self.sign_and.atom.clone(),
            self.product_sign_bit.clone(),
            self.product_sign_complement.clone(),
            self.product_sign_mask.clone(),
            self.product_masked_magnitude.atom.clone(),
            self.signed_magnitude_product.clone(),
        ]
    }

    pub fn validate(&self, budget: &NormalFormBudget) -> Result<(), NormalFormRefusal> {
        validate_width(self.width_bits, budget)?;
        let roles: [(&'static str, &str); 4] = [
            ("signed_product.a0", self.a0.as_str()),
            ("signed_product.a1", self.a1.as_str()),
            ("signed_product.b0", self.b0.as_str()),
            ("signed_product.b1", self.b1.as_str()),
        ];
        check_unique_roles(&roles)?;
        if self.left.width_bits != self.width_bits {
            return Err(NormalFormRefusal::SignedFormWidthMismatch {
                role: "signed_product.left",
                expected: self.width_bits,
                actual: self.left.width_bits,
            });
        }
        if self.right.width_bits != self.width_bits {
            return Err(NormalFormRefusal::SignedFormWidthMismatch {
                role: "signed_product.right",
                expected: self.width_bits,
                actual: self.right.width_bits,
            });
        }
        self.left.validate(budget)?;
        self.right.validate(budget)?;
        if self.left.minuend != self.a1 || self.left.subtrahend != self.a0 {
            return Err(NormalFormRefusal::SignedFormMismatch {
                detail: format!(
                    "left signed difference must be {} - {}, got {} - {}",
                    self.a1, self.a0, self.left.minuend, self.left.subtrahend
                ),
            });
        }
        if self.right.minuend != self.b0 || self.right.subtrahend != self.b1 {
            return Err(NormalFormRefusal::SignedFormMismatch {
                detail: format!(
                    "right signed difference must be {} - {}, got {} - {}",
                    self.b0, self.b1, self.right.minuend, self.right.subtrahend
                ),
            });
        }
        self.terms
            .validate(&self.a0, &self.a1, &self.b0, &self.b1)?;
        self.signed_product
            .validate("signed_product.signed_product")?;
        if !self
            .signed_product
            .matches(&self.left.difference, &self.right.difference)
        {
            return Err(NormalFormRefusal::MonomialMismatch {
                role: "signed_product.signed_product",
                detail: format!(
                    "expected product of `{}` and `{}`, got `{}*{}`",
                    self.left.difference,
                    self.right.difference,
                    self.signed_product.left,
                    self.signed_product.right
                ),
            });
        }
        self.magnitude_product
            .validate("signed_product.magnitude_product")?;
        if !self
            .magnitude_product
            .matches(&self.left.magnitude, &self.right.magnitude)
        {
            return Err(NormalFormRefusal::MonomialMismatch {
                role: "signed_product.magnitude_product",
                detail: format!(
                    "expected product of `{}` and `{}`, got `{}*{}`",
                    self.left.magnitude,
                    self.right.magnitude,
                    self.magnitude_product.left,
                    self.magnitude_product.right
                ),
            });
        }
        self.sign_and.validate("signed_product.sign_and")?;
        if !self
            .sign_and
            .matches(&self.left.sign_bit, &self.right.sign_bit)
        {
            return Err(NormalFormRefusal::MonomialMismatch {
                role: "signed_product.sign_and",
                detail: format!(
                    "expected product of `{}` and `{}`, got `{}*{}`",
                    self.left.sign_bit,
                    self.right.sign_bit,
                    self.sign_and.left,
                    self.sign_and.right
                ),
            });
        }
        self.product_masked_magnitude
            .validate("signed_product.product_masked_magnitude")?;
        if !self
            .product_masked_magnitude
            .matches(&self.product_sign_bit, &self.magnitude_product.atom)
        {
            return Err(NormalFormRefusal::MonomialMismatch {
                role: "signed_product.product_masked_magnitude",
                detail: format!(
                    "expected product of `{}` and `{}`, got `{}*{}`",
                    self.product_sign_bit,
                    self.magnitude_product.atom,
                    self.product_masked_magnitude.left,
                    self.product_masked_magnitude.right
                ),
            });
        }
        self.product_conditional_negation().validate(budget)?;
        let all_roles: Vec<(&'static str, &str)> = vec![
            ("signed_product.a0", self.a0.as_str()),
            ("signed_product.a1", self.a1.as_str()),
            ("signed_product.b0", self.b0.as_str()),
            ("signed_product.b1", self.b1.as_str()),
            (
                "signed_product.left_difference",
                self.left.difference.as_str(),
            ),
            (
                "signed_product.left_magnitude",
                self.left.magnitude.as_str(),
            ),
            ("signed_product.left_sign_bit", self.left.sign_bit.as_str()),
            (
                "signed_product.left_sign_complement",
                self.left.sign_complement.as_str(),
            ),
            (
                "signed_product.left_sign_mask",
                self.left.sign_mask.as_str(),
            ),
            (
                "signed_product.left_masked_magnitude",
                self.left.masked_magnitude.atom.as_str(),
            ),
            (
                "signed_product.right_difference",
                self.right.difference.as_str(),
            ),
            (
                "signed_product.right_magnitude",
                self.right.magnitude.as_str(),
            ),
            (
                "signed_product.right_sign_bit",
                self.right.sign_bit.as_str(),
            ),
            (
                "signed_product.right_sign_complement",
                self.right.sign_complement.as_str(),
            ),
            (
                "signed_product.right_sign_mask",
                self.right.sign_mask.as_str(),
            ),
            (
                "signed_product.right_masked_magnitude",
                self.right.masked_magnitude.atom.as_str(),
            ),
            ("signed_product.term_a1b0", self.terms.a1b0.atom.as_str()),
            ("signed_product.term_a0b1", self.terms.a0b1.atom.as_str()),
            ("signed_product.term_a1b1", self.terms.a1b1.atom.as_str()),
            ("signed_product.term_a0b0", self.terms.a0b0.atom.as_str()),
            (
                "signed_product.signed_product",
                self.signed_product.atom.as_str(),
            ),
            (
                "signed_product.magnitude_product",
                self.magnitude_product.atom.as_str(),
            ),
            ("signed_product.sign_and", self.sign_and.atom.as_str()),
            (
                "signed_product.product_sign_bit",
                self.product_sign_bit.as_str(),
            ),
            (
                "signed_product.product_sign_complement",
                self.product_sign_complement.as_str(),
            ),
            (
                "signed_product.product_sign_mask",
                self.product_sign_mask.as_str(),
            ),
            (
                "signed_product.product_masked_magnitude",
                self.product_masked_magnitude.atom.as_str(),
            ),
            (
                "signed_product.signed_magnitude_product",
                self.signed_magnitude_product.as_str(),
            ),
        ];
        check_unique_roles(&all_roles)?;
        check_signed_product_polynomials(self)?;
        check_relation_budget(14, budget)?;
        Ok(())
    }

    pub fn labeled_relations(
        &self,
        prefix: &str,
    ) -> Result<Vec<(String, LinearForm)>, NormalFormRefusal> {
        let mut out = Vec::with_capacity(14);
        out.extend(self.left.labeled_relations(&format!("{prefix}left."))?);
        out.extend(self.right.labeled_relations(&format!("{prefix}right."))?);
        out.push((
            format!("{prefix}expansion"),
            linear_form(
                &[
                    (self.signed_product.atom.as_str(), ratio_i64(1)),
                    (self.terms.a1b0.atom.as_str(), ratio_i64(-1)),
                    (self.terms.a0b1.atom.as_str(), ratio_i64(-1)),
                    (self.terms.a1b1.atom.as_str(), ratio_i64(1)),
                    (self.terms.a0b0.atom.as_str(), ratio_i64(1)),
                ],
                Fraction::zero(),
            ),
        ));
        out.push((
            format!("{prefix}sign_combination"),
            linear_form(
                &[
                    (self.product_sign_bit.as_str(), ratio_i64(1)),
                    (self.left.sign_bit.as_str(), ratio_i64(-1)),
                    (self.right.sign_bit.as_str(), ratio_i64(-1)),
                    (self.sign_and.atom.as_str(), ratio_i64(2)),
                ],
                Fraction::zero(),
            ),
        ));
        out.push((
            format!("{prefix}signed_magnitude"),
            linear_form(
                &[
                    (self.signed_product.atom.as_str(), ratio_i64(1)),
                    (self.signed_magnitude_product.as_str(), ratio_i64(-1)),
                ],
                Fraction::zero(),
            ),
        ));
        out.extend(
            self.product_conditional_negation()
                .labeled_relations(&format!("{prefix}product_sign."))?,
        );
        Ok(out)
    }

    pub fn relations(&self) -> Result<Vec<LinearForm>, NormalFormRefusal> {
        Ok(self
            .labeled_relations("")?
            .into_iter()
            .map(|(_, relation)| relation)
            .collect())
    }

    pub fn render(&self) -> String {
        format!(
            "D={} = ({}-{})*({}-{}) = {}+{}-{}-{}; {}={}*{}; {}={}*{}; {}={} xor {}; {} [{}]",
            self.signed_product.atom,
            self.a1,
            self.a0,
            self.b0,
            self.b1,
            self.terms.a1b0.atom,
            self.terms.a0b1.atom,
            self.terms.a1b1.atom,
            self.terms.a0b0.atom,
            self.magnitude_product.render_atom(),
            self.left.magnitude,
            self.right.magnitude,
            self.sign_and.render_atom(),
            self.left.sign_bit,
            self.right.sign_bit,
            self.product_sign_bit,
            self.left.sign_bit,
            self.right.sign_bit,
            self.product_conditional_negation().render(),
            self.signed_product.render()
        )
    }
}

impl SignedMonomial {
    fn render_atom(&self) -> String {
        self.atom.clone()
    }
}

fn check_signed_product_polynomials(form: &SignedProductForm) -> Result<(), NormalFormRefusal> {
    let a0 = poly_var(&form.a0);
    let a1 = poly_var(&form.a1);
    let b0 = poly_var(&form.b0);
    let b1 = poly_var(&form.b1);
    let left_difference = poly_sub(&a1, &a0)?;
    let right_difference = poly_sub(&b0, &b1)?;
    let left_product = poly_mul(&left_difference, &right_difference)?;
    let p_a1b0 = poly_of_monomial(&form.terms.a1b0)?;
    let p_a0b1 = poly_of_monomial(&form.terms.a0b1)?;
    let p_a1b1 = poly_of_monomial(&form.terms.a1b1)?;
    let p_a0b0 = poly_of_monomial(&form.terms.a0b0)?;
    let mut expansion = poly_add(&p_a1b0, &p_a0b1)?;
    expansion = poly_sub(&expansion, &p_a1b1)?;
    expansion = poly_sub(&expansion, &p_a0b0)?;
    if !poly_eq(&left_product, &expansion)? {
        return Err(NormalFormRefusal::MonomialMismatch {
            role: "signed_product.expansion",
            detail: "(a1-a0)*(b0-b1) does not equal a1*b0 + a0*b1 - a1*b1 - a0*b0".to_string(),
        });
    }

    let sign_a = poly_var(&form.left.sign_bit);
    let sign_b = poly_var(&form.right.sign_bit);
    let magnitude_a = poly_var(&form.left.magnitude);
    let magnitude_b = poly_var(&form.right.magnitude);
    let sign_and = poly_of_monomial(&form.sign_and)?;
    let one = poly_constant(&ExactInt::one());
    let sign_product = poly_sub(
        &poly_add(&sign_a, &sign_b)?,
        &poly_scale(&sign_and, &ExactInt::from_i64(2))?,
    )?;
    let magnitude_product = poly_of_monomial(&form.magnitude_product)?;
    let masked_product = poly_mul(&sign_product, &magnitude_product)?;
    let signed_magnitude = poly_sub(
        &magnitude_product,
        &poly_scale(&masked_product, &ExactInt::from_i64(2))?,
    )?;
    let sign_left = poly_sub(&one, &poly_scale(&sign_a, &ExactInt::from_i64(2))?)?;
    let sign_right = poly_sub(&one, &poly_scale(&sign_b, &ExactInt::from_i64(2))?)?;
    let signs = poly_mul(&sign_left, &sign_right)?;
    let magnitude_both = poly_mul(&magnitude_a, &magnitude_b)?;
    let expected = poly_mul(&signs, &magnitude_both)?;

    if !poly_eq(&signed_magnitude, &expected)? {
        return Err(NormalFormRefusal::MonomialMismatch {
            role: "signed_product.sign_relation",
            detail: "signed magnitude product does not equal (-1)^(s_a xor s_b) * |d_a| * |d_b|"
                .to_string(),
        });
    }
    Ok(())
}

/// A certified signed-product form.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CertifiedSignedProduct {
    pub form: SignedProductForm,
    pub expansion_relation: LinearForm,
    pub sign_combination_relation: LinearForm,
    pub signed_magnitude_relation: LinearForm,
    pub relations: Vec<CertifiedSignedRelation>,
    pub witnesses: Vec<SuppliedNonnegativityWitness>,
}

impl CertifiedSignedProduct {
    pub fn relation(&self, role: &str) -> Option<&CertifiedSignedRelation> {
        self.relations.iter().find(|entry| entry.role == role)
    }
}

fn collect_signed_product_witnesses(
    form: &SignedProductForm,
    semantics: &MachineSemantics,
) -> Result<Vec<SuppliedNonnegativityWitness>, NormalFormRefusal> {
    let mut witnesses = vec![
        require_nonnegative_witness(
            semantics,
            &form.left.magnitude,
            "signed_product.left_magnitude",
        )?,
        require_nonnegative_witness(
            semantics,
            &form.left.sign_bit,
            "signed_product.left_sign_bit",
        )?,
        require_nonnegative_witness(
            semantics,
            &form.left.sign_complement,
            "signed_product.left_sign_complement",
        )?,
        require_nonnegative_witness(
            semantics,
            &form.right.magnitude,
            "signed_product.right_magnitude",
        )?,
        require_nonnegative_witness(
            semantics,
            &form.right.sign_bit,
            "signed_product.right_sign_bit",
        )?,
        require_nonnegative_witness(
            semantics,
            &form.right.sign_complement,
            "signed_product.right_sign_complement",
        )?,
        require_nonnegative_witness(
            semantics,
            &form.product_sign_bit,
            "signed_product.product_sign_bit",
        )?,
        require_nonnegative_witness(
            semantics,
            &form.product_sign_complement,
            "signed_product.product_sign_complement",
        )?,
        require_nonnegative_witness(
            semantics,
            &form.magnitude_product.atom,
            "signed_product.magnitude_product",
        )?,
    ];
    dedup_witnesses(&mut witnesses);
    Ok(witnesses)
}

pub fn certify_signed_product(
    form: &SignedProductForm,
    semantics: &MachineSemantics,
    budget: &NormalFormBudget,
) -> Result<CertifiedSignedProduct, NormalFormRefusal> {
    budget.validate()?;
    form.validate(budget)?;
    let budgets = budget.linear_budgets();
    let mut relations = Vec::with_capacity(14);
    for (role, relation) in form.labeled_relations("")? {
        let evidence = certify_form_relation("signed_product", semantics, &relation, &budgets)?;
        relations.push(CertifiedSignedRelation {
            role,
            relation,
            evidence,
        });
    }
    let witnesses = collect_signed_product_witnesses(form, semantics)?;
    let expansion_relation = relations
        .iter()
        .find(|entry| entry.role == "expansion")
        .map(|entry| entry.relation.clone())
        .ok_or_else(|| NormalFormRefusal::MissingNormalForm {
            family: "signed",
            kind: "signed_product.expansion",
            detail: "certified relations lost the expansion relation".to_string(),
        })?;
    let sign_combination_relation = relations
        .iter()
        .find(|entry| entry.role == "sign_combination")
        .map(|entry| entry.relation.clone())
        .ok_or_else(|| NormalFormRefusal::MissingNormalForm {
            family: "signed",
            kind: "signed_product.sign_combination",
            detail: "certified relations lost the sign-combination relation".to_string(),
        })?;
    let signed_magnitude_relation = relations
        .iter()
        .find(|entry| entry.role == "signed_magnitude")
        .map(|entry| entry.relation.clone())
        .ok_or_else(|| NormalFormRefusal::MissingNormalForm {
            family: "signed",
            kind: "signed_product.signed_magnitude",
            detail: "certified relations lost the signed-magnitude relation".to_string(),
        })?;
    Ok(CertifiedSignedProduct {
        form: form.clone(),
        expansion_relation,
        sign_combination_relation,
        signed_magnitude_relation,
        relations,
        witnesses,
    })
}

// ---------------------------------------------------------------------------
// Karatsuba / polynomial reconstruction
// ---------------------------------------------------------------------------

/// A certified Karatsuba/polynomial reconstruction
/// `A*C = P0 + B*(P0 + P2 + D) + B^2*P2`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KaratsubaReconstructionForm {
    pub base_bits: u32,
    pub base: ExactInt,
    pub signed_product: SignedProductForm,
    pub left_combined: String,
    pub right_combined: String,
    pub product: String,
}

impl KaratsubaReconstructionForm {
    pub fn new(
        base_bits: u32,
        base: ExactInt,
        signed_product: SignedProductForm,
        left_combined: impl Into<String>,
        right_combined: impl Into<String>,
        product: impl Into<String>,
    ) -> KaratsubaReconstructionForm {
        KaratsubaReconstructionForm {
            base_bits,
            base,
            signed_product,
            left_combined: left_combined.into(),
            right_combined: right_combined.into(),
            product: product.into(),
        }
    }

    pub fn validate(&self, budget: &NormalFormBudget) -> Result<(), NormalFormRefusal> {
        validate_width(self.base_bits, budget)?;
        let expected = width_base(self.base_bits)?;
        if self.base != expected {
            return Err(NormalFormRefusal::MalformedSignedConstant {
                role: "karatsuba.base",
                expected,
                actual: self.base.clone(),
            });
        }
        self.signed_product.validate(budget)?;
        let roles: [(&'static str, &str); 3] = [
            ("karatsuba.left_combined", self.left_combined.as_str()),
            ("karatsuba.right_combined", self.right_combined.as_str()),
            ("karatsuba.product", self.product.as_str()),
        ];
        check_unique_roles(&roles)?;
        let existing: BTreeSet<String> = self.signed_product.role_atoms().into_iter().collect();
        for (role, atom) in roles {
            if existing.contains(atom) {
                return Err(NormalFormRefusal::InvalidAtomRole {
                    role,
                    detail: format!("atom `{atom}` collides with a signed-product role atom"),
                });
            }
        }
        check_karatsuba_polynomial(self)?;
        let sub_count = self.signed_product.relations()?.len();
        check_relation_budget(sub_count + 3, budget)?;
        Ok(())
    }

    pub fn labeled_relations(
        &self,
        prefix: &str,
    ) -> Result<Vec<(String, LinearForm)>, NormalFormRefusal> {
        let mut out = Vec::with_capacity(20);
        out.extend(
            self.signed_product
                .labeled_relations(&format!("{prefix}signed_product."))?,
        );
        let base_f = ratio_exact(&self.base);
        let b1 = self.base.add(&ExactInt::one());
        let b2 = self.base.mul(&self.base);
        let b_plus_b2 = self.base.add(&b2);
        let p0 = self.signed_product.terms.a0b0.atom.as_str();
        let p2 = self.signed_product.terms.a1b1.atom.as_str();
        let d = self.signed_product.signed_product.atom.as_str();
        out.push((
            format!("{prefix}left_combined"),
            linear_form(
                &[
                    (self.left_combined.as_str(), ratio_i64(1)),
                    (self.signed_product.a0.as_str(), ratio_i64(-1)),
                    (self.signed_product.a1.as_str(), base_f.neg()),
                ],
                Fraction::zero(),
            ),
        ));
        out.push((
            format!("{prefix}right_combined"),
            linear_form(
                &[
                    (self.right_combined.as_str(), ratio_i64(1)),
                    (self.signed_product.b0.as_str(), ratio_i64(-1)),
                    (self.signed_product.b1.as_str(), base_f.neg()),
                ],
                Fraction::zero(),
            ),
        ));
        out.push((
            format!("{prefix}reconstruction"),
            linear_form(
                &[
                    (self.product.as_str(), ratio_i64(1)),
                    (p0, ratio_exact(&b1).neg()),
                    (d, base_f.neg()),
                    (p2, ratio_exact(&b_plus_b2).neg()),
                ],
                Fraction::zero(),
            ),
        ));
        Ok(out)
    }

    pub fn relations(&self) -> Result<Vec<LinearForm>, NormalFormRefusal> {
        Ok(self
            .labeled_relations("")?
            .into_iter()
            .map(|(_, relation)| relation)
            .collect())
    }

    pub fn render(&self) -> String {
        format!(
            "A={} = {} + {}*{}; C={} = {} + {}*{}; P0={}; P2={}; D={}; {} = P0 + {}*(P0+P2+D) + {}*P2",
            self.left_combined,
            self.signed_product.a0,
            self.base,
            self.signed_product.a1,
            self.right_combined,
            self.signed_product.b0,
            self.base,
            self.signed_product.b1,
            self.signed_product.terms.a0b0.atom,
            self.signed_product.terms.a1b1.atom,
            self.signed_product.signed_product.atom,
            self.product,
            self.base,
            self.base.mul(&self.base)
        )
    }
}

fn check_karatsuba_polynomial(form: &KaratsubaReconstructionForm) -> Result<(), NormalFormRefusal> {
    let base = poly_constant(&form.base);
    let a0 = poly_var(&form.signed_product.a0);
    let a1 = poly_var(&form.signed_product.a1);
    let b0 = poly_var(&form.signed_product.b0);
    let b1 = poly_var(&form.signed_product.b1);
    let left_combined = poly_add(&a0, &poly_mul(&base, &a1)?)?;
    let right_combined = poly_add(&b0, &poly_mul(&base, &b1)?)?;
    let product_poly = poly_mul(&left_combined, &right_combined)?;
    let p0 = poly_mul(&a0, &b0)?;
    let p2 = poly_mul(&a1, &b1)?;
    let d = poly_mul(&poly_sub(&a1, &a0)?, &poly_sub(&b0, &b1)?)?;
    let base2 = poly_mul(&base, &base)?;
    let middle = poly_add(&poly_add(&p0, &p2)?, &d)?;
    let mut reconstruction = poly_add(&p0, &poly_mul(&base, &middle)?)?;
    reconstruction = poly_add(&reconstruction, &poly_mul(&base2, &p2)?)?;
    if !poly_eq(&product_poly, &reconstruction)? {
        return Err(NormalFormRefusal::MonomialMismatch {
            role: "karatsuba.reconstruction",
            detail: "(a0+B*a1)*(b0+B*b1) does not equal P0 + B*(P0+P2+D) + B^2*P2".to_string(),
        });
    }
    Ok(())
}

/// A certified Karatsuba/polynomial reconstruction.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CertifiedKaratsubaReconstruction {
    pub form: KaratsubaReconstructionForm,
    pub reconstruction_relation: LinearForm,
    pub relations: Vec<CertifiedSignedRelation>,
    pub witnesses: Vec<SuppliedNonnegativityWitness>,
}

impl CertifiedKaratsubaReconstruction {
    pub fn relation(&self, role: &str) -> Option<&CertifiedSignedRelation> {
        self.relations.iter().find(|entry| entry.role == role)
    }
}

pub fn certify_karatsuba_reconstruction(
    form: &KaratsubaReconstructionForm,
    semantics: &MachineSemantics,
    budget: &NormalFormBudget,
) -> Result<CertifiedKaratsubaReconstruction, NormalFormRefusal> {
    budget.validate()?;
    form.validate(budget)?;
    let budgets = budget.linear_budgets();
    let mut relations = Vec::with_capacity(20);
    for (role, relation) in form.labeled_relations("")? {
        let evidence =
            certify_form_relation("karatsuba_reconstruction", semantics, &relation, &budgets)?;
        relations.push(CertifiedSignedRelation {
            role,
            relation,
            evidence,
        });
    }
    let witnesses = collect_signed_product_witnesses(&form.signed_product, semantics)?;
    let reconstruction_relation = relations
        .iter()
        .find(|entry| entry.role == "reconstruction")
        .map(|entry| entry.relation.clone())
        .ok_or_else(|| NormalFormRefusal::MissingNormalForm {
            family: "signed",
            kind: "karatsuba.reconstruction",
            detail: "certified relations lost the reconstruction relation".to_string(),
        })?;
    Ok(CertifiedKaratsubaReconstruction {
        form: form.clone(),
        reconstruction_relation,
        relations,
        witnesses,
    })
}

// ---------------------------------------------------------------------------
// Generic recovery helpers
// ---------------------------------------------------------------------------

/// The certified signed-product forms recovered through the one core verifier.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecoveredSignedProductForms {
    pub product: CertifiedSignedProduct,
    pub karatsuba: Option<CertifiedKaratsubaReconstruction>,
}

impl RecoveredSignedProductForms {
    pub fn recover(
        product: &SignedProductForm,
        karatsuba: Option<&KaratsubaReconstructionForm>,
        semantics: &MachineSemantics,
        budget: &NormalFormBudget,
    ) -> Result<RecoveredSignedProductForms, NormalFormRefusal> {
        if let Some(form) = karatsuba {
            if &form.signed_product != product {
                return Err(NormalFormRefusal::SignedFormMismatch {
                    detail: "Karatsuba reconstruction embeds a different signed-product form"
                        .to_string(),
                });
            }
        }
        let certified_product = certify_signed_product(product, semantics, budget)?;
        let certified_karatsuba = match karatsuba {
            Some(form) => Some(certify_karatsuba_reconstruction(form, semantics, budget)?),
            None => None,
        };
        Ok(RecoveredSignedProductForms {
            product: certified_product,
            karatsuba: certified_karatsuba,
        })
    }

    pub fn certified_forms(&self) -> Vec<CertifiedNormalForm> {
        let mut out = vec![CertifiedNormalForm::SignedProduct(self.product.clone())];
        if let Some(karatsuba) = &self.karatsuba {
            out.push(CertifiedNormalForm::KaratsubaReconstruction(
                karatsuba.clone(),
            ));
        }
        out
    }

    pub fn forms(&self) -> Vec<ArithmeticNormalForm> {
        self.certified_forms()
            .into_iter()
            .map(|certified| certified.form())
            .collect()
    }

    pub fn render(&self) -> String {
        let mut lines = vec![format!("signed_product: {}", self.product.form.render())];
        if let Some(karatsuba) = &self.karatsuba {
            lines.push(format!(
                "karatsuba_reconstruction: {}",
                karatsuba.form.render()
            ));
        }
        lines.join("\n")
    }
}

impl MachineSemantics {
    /// Certify one signed-difference form against these exact semantics.
    pub fn certify_signed_difference(
        &self,
        form: &SignedDifferenceForm,
        budget: &NormalFormBudget,
    ) -> Result<CertifiedSignedDifference, NormalFormRefusal> {
        certify_signed_difference(form, self, budget)
    }

    /// Certify one conditional-negation / sign-mask form.
    pub fn certify_conditional_negation(
        &self,
        form: &ConditionalNegationForm,
        budget: &NormalFormBudget,
    ) -> Result<CertifiedConditionalNegation, NormalFormRefusal> {
        certify_conditional_negation(form, self, budget)
    }

    /// Certify one signed-product form.
    pub fn certify_signed_product(
        &self,
        form: &SignedProductForm,
        budget: &NormalFormBudget,
    ) -> Result<CertifiedSignedProduct, NormalFormRefusal> {
        certify_signed_product(form, self, budget)
    }

    /// Certify one Karatsuba/polynomial reconstruction form.
    pub fn certify_karatsuba_reconstruction(
        &self,
        form: &KaratsubaReconstructionForm,
        budget: &NormalFormBudget,
    ) -> Result<CertifiedKaratsubaReconstruction, NormalFormRefusal> {
        certify_karatsuba_reconstruction(form, self, budget)
    }

    /// Generic recovery helper: certify the signed-product form and optional
    /// Karatsuba reconstruction against one shared semantics record.
    pub fn recover_signed_product_forms(
        &self,
        product: &SignedProductForm,
        karatsuba: Option<&KaratsubaReconstructionForm>,
        budget: &NormalFormBudget,
    ) -> Result<RecoveredSignedProductForms, NormalFormRefusal> {
        RecoveredSignedProductForms::recover(product, karatsuba, self, budget)
    }
}

// ---------------------------------------------------------------------------
// First-class relationship verification
// ---------------------------------------------------------------------------

fn signed_product_refusal_to_relationship(
    form: &SignedProductForm,
    refusal: NormalFormRefusal,
) -> RelationshipRefusal {
    match refusal {
        NormalFormRefusal::RelationNotCertified {
            relation, reason, ..
        } => match reason {
            RelationRefusalReason::NotEntailed { detail }
            | RelationRefusalReason::MissingCertificate { detail } => {
                RelationshipRefusal::NotEntailed {
                    class: RelationshipClass::SignedProduct,
                    relation,
                    detail,
                }
            }
            RelationRefusalReason::FalseUnderFacts { detail } => {
                RelationshipRefusal::FalseUnderFacts {
                    class: RelationshipClass::SignedProduct,
                    relation,
                    detail,
                }
            }
            RelationRefusalReason::Budget(err) => RelationshipRefusal::InvalidCandidate {
                detail: format!("signed-product exact certification budget stop: {err}"),
            },
        },
        other => RelationshipRefusal::InvalidCandidate {
            detail: format!("invalid signed-product form `{}`: {other}", form.render()),
        },
    }
}

/// Verify a first-class signed-product relationship through the existing exact
/// verifier path.  A budget stop is returned as `Err(ObstructionRefusal)`; an
/// uncertified form is returned as `Ok(Err(RelationshipRefusal))`; a certified
/// form is returned as `Ok(Ok(CertifiedSignedProduct))`.
pub fn verify_signed_product_candidate(
    form: &SignedProductForm,
    semantics: &MachineSemantics,
    budgets: &Budgets,
) -> Result<Result<CertifiedSignedProduct, RelationshipRefusal>, ObstructionRefusal> {
    let budget = NormalFormBudget::from_linear_budgets(budgets);
    match certify_signed_product(form, semantics, &budget) {
        Ok(certified) => Ok(Ok(certified)),
        Err(NormalFormRefusal::RelationNotCertified {
            reason: RelationRefusalReason::Budget(ObstructionRefusal::Budget(err)),
            ..
        }) => Err(ObstructionRefusal::Budget(err)),
        Err(NormalFormRefusal::RelationNotCertified {
            reason: RelationRefusalReason::Budget(err),
            ..
        }) => Err(err),
        Err(refusal) => Ok(Err(signed_product_refusal_to_relationship(form, refusal))),
    }
}

// ---------------------------------------------------------------------------
// Unit tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mask_constant_matches_the_width_power_of_two_minus_one() {
        assert_eq!(derived_mask_constant(1), ExactInt::from_i64(1));
        assert_eq!(derived_mask_constant(8), ExactInt::from_i64(255));
        assert_eq!(
            derived_mask_constant(64),
            ExactInt::one().shl(64).sub(&ExactInt::one())
        );
        assert_eq!(derived_mask_constant(0), ExactInt::zero());
    }

    #[test]
    fn signed_monomial_rendering_and_matching_are_deterministic() {
        let m = SignedMonomial::new("p", "b", "a");
        assert!(m.matches("a", "b"));
        assert!(!m.matches("a", "c"));
        assert_eq!(m.render(), "p = b*a");
    }

    #[test]
    fn polynomial_normalisation_checks_the_ring_identities() {
        let a0 = poly_var("a0");
        let a1 = poly_var("a1");
        let b0 = poly_var("b0");
        let b1 = poly_var("b1");
        let left = poly_mul(&poly_sub(&a1, &a0).unwrap(), &poly_sub(&b0, &b1).unwrap()).unwrap();
        let terms = poly_sub(
            &poly_add(&poly_mul(&a1, &b0).unwrap(), &poly_mul(&a0, &b1).unwrap()).unwrap(),
            &poly_add(&poly_mul(&a1, &b1).unwrap(), &poly_mul(&a0, &b0).unwrap()).unwrap(),
        )
        .unwrap();
        assert!(poly_eq(&left, &terms).unwrap());
        let one = poly_constant(&ExactInt::one());
        let sa = poly_var("sa");
        let sb = poly_var("sb");
        let sp = poly_sub(
            &poly_add(&sa, &sb).unwrap(),
            &poly_scale(&poly_mul(&sa, &sb).unwrap(), &ExactInt::from_i64(2)).unwrap(),
        )
        .unwrap();
        let lhs = poly_sub(&one, &poly_scale(&sp, &ExactInt::from_i64(2)).unwrap()).unwrap();
        let rhs = poly_mul(
            &poly_sub(&one, &poly_scale(&sa, &ExactInt::from_i64(2)).unwrap()).unwrap(),
            &poly_sub(&one, &poly_scale(&sb, &ExactInt::from_i64(2)).unwrap()).unwrap(),
        )
        .unwrap();
        assert!(poly_eq(&lhs, &rhs).unwrap());
    }
}

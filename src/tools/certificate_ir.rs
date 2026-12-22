//! Shared compact certificate intermediate representation and DAG (T11.125.3)
//! plus streaming replay with bounded live state (T11.125.5).
//!
//! **Not on the verdict path.** A document declares mathematical objects once
//! (exact integer constants, linear forms, polynomials and statements) and
//! nodes reference them by compact identifiers (`o0`, `n0`, ...).  A node's
//! mathematical consequence, applicability and dependency closure are checked
//! fail-closed by [`validate_document`].
//!
//! Node variants: `LinearCombination`, `Inequality`, `QuotientBound`,
//! `Congruence`, `ProductIdentity`, `RangePreservation`, `Instantiation`,
//! `Composition`.
//!
//! Canonical deterministic serialization is JSON via the strict shared JSON
//! encoder; [`IrDocument::canonical_digest`] is the SHA-256 of those bytes.
//! [`measure_sharing`] compares the compact stored representation against a
//! recursively expanded representation, and [`streaming_replay`] replays the
//! DAG while retaining only live nodes and premises, with optional byte bounds.
//!
//! The IR is a concrete algebraic checker and structural accounting model.  A
//! HOL Light reflective checker specification and soundness proof remains open
//! (see the receipt); no authoritative verdict path is changed.

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::fmt;

use crate::tools::big_math::BigInt;
use crate::tools::json::{self, Json};
use crate::tools::memory_efficiency::liveness::{
    analyze_liveness, schedule_order, LivenessReport, SchedulePlan,
};
use crate::tools::memory_efficiency::liveness::{DepGraph, DepNode};
use crate::tools::quotient_calculus::floor_division;
use crate::tools::sha256;

pub const SCHEMA: &str = "tekmerion.certificate-ir/1";
pub const OBJECT_KINDS: &[&str] = &[
    "Constant",
    "Variable",
    "LinearForm",
    "Polynomial",
    "Equation",
    "Inequality",
    "Congruence",
    "ProductEquation",
    "Range",
    "VarRange",
    "QuotientBound",
];
pub const NODE_KINDS: &[&str] = &[
    "LinearCombination",
    "Inequality",
    "QuotientBound",
    "Congruence",
    "ProductIdentity",
    "RangePreservation",
    "Instantiation",
    "Composition",
];

/// Typed fail-closed IR refusal with a stable machine-readable code.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IrError {
    pub code: &'static str,
    pub message: String,
}

impl IrError {
    pub fn new(code: &'static str, message: impl Into<String>) -> IrError {
        IrError {
            code,
            message: message.into(),
        }
    }
}

impl fmt::Display for IrError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.code, self.message)
    }
}

impl std::error::Error for IrError {}

fn err<T>(code: &'static str, message: impl Into<String>) -> Result<T, IrError> {
    Err(IrError::new(code, message))
}

fn bi(value: i64) -> BigInt {
    BigInt::from_i64(value)
}

fn one() -> BigInt {
    BigInt::one()
}

fn parse_canonical_bigint(text: &str, context: &str) -> Result<BigInt, IrError> {
    let Some(value) = BigInt::from_decimal(text) else {
        return err(
            "invalid-integer",
            format!("{context}: `{text}` is not a decimal integer"),
        );
    };
    if value.to_string() != text {
        return err(
            "non-canonical-integer",
            format!("{context}: `{text}` is not the canonical form `{value}`"),
        );
    }
    Ok(value)
}

fn valid_identifier(text: &str) -> bool {
    !text.is_empty()
        && text
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || ch == '_' || ch == '-')
}

fn object_key(obj: &Json) -> Result<&BTreeMap<String, Json>, IrError> {
    obj.as_obj()
        .ok_or_else(|| IrError::new("invalid-json", "expected an object"))
}

fn field<'a>(obj: &'a Json, name: &str, context: &str) -> Result<&'a Json, IrError> {
    obj.get(name)
        .ok_or_else(|| IrError::new("missing-field", format!("{context}: missing `{name}`")))
}

fn str_field<'a>(obj: &'a Json, name: &str, context: &str) -> Result<&'a str, IrError> {
    field(obj, name, context)?.as_str().ok_or_else(|| {
        IrError::new(
            "wrong-type",
            format!("{context}: `{name}` must be a string"),
        )
    })
}

fn bool_field(obj: &Json, name: &str, context: &str) -> Result<bool, IrError> {
    field(obj, name, context)?.as_bool().ok_or_else(|| {
        IrError::new(
            "wrong-type",
            format!("{context}: `{name}` must be a boolean"),
        )
    })
}

fn bigint_field(obj: &Json, name: &str, context: &str) -> Result<BigInt, IrError> {
    let text = str_field(obj, name, context)?;
    parse_canonical_bigint(text, &format!("{context}.{name}"))
}

// ---------------------------------------------------------------------------
// Exact linear forms and polynomials
// ---------------------------------------------------------------------------

/// Canonical exact linear form `constant + Σ coefficient*var`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct LinearForm {
    pub constant: BigInt,
    pub terms: BTreeMap<String, BigInt>,
}

impl LinearForm {
    pub fn new(constant: BigInt, mut terms: BTreeMap<String, BigInt>) -> LinearForm {
        terms.retain(|_, coefficient| !coefficient.is_zero());
        LinearForm { constant, terms }
    }

    pub fn zero() -> LinearForm {
        LinearForm::default()
    }

    pub fn constant(value: BigInt) -> LinearForm {
        LinearForm {
            constant: value,
            terms: BTreeMap::new(),
        }
    }

    pub fn variable(name: &str) -> LinearForm {
        let mut terms = BTreeMap::new();
        terms.insert(name.to_string(), one());
        LinearForm {
            constant: BigInt::zero(),
            terms,
        }
    }

    pub fn is_zero(&self) -> bool {
        self.constant.is_zero() && self.terms.is_empty()
    }

    pub fn add(&self, other: &LinearForm) -> LinearForm {
        let mut terms = self.terms.clone();
        for (var, coefficient) in &other.terms {
            add_term(&mut terms, var.clone(), coefficient.clone());
        }
        LinearForm::new(self.constant.add(&other.constant), terms)
    }

    pub fn sub(&self, other: &LinearForm) -> LinearForm {
        self.add(&other.neg())
    }

    pub fn neg(&self) -> LinearForm {
        let terms = self
            .terms
            .iter()
            .map(|(var, coefficient)| (var.clone(), coefficient.neg()))
            .collect();
        LinearForm {
            constant: self.constant.neg(),
            terms,
        }
    }

    pub fn scale(&self, factor: &BigInt) -> LinearForm {
        if factor.is_zero() {
            return LinearForm::zero();
        }
        let terms = self
            .terms
            .iter()
            .map(|(var, coefficient)| (var.clone(), coefficient.mul(factor)))
            .collect();
        LinearForm {
            constant: self.constant.mul(factor),
            terms,
        }
    }

    pub fn variables(&self) -> BTreeSet<String> {
        self.terms.keys().cloned().collect()
    }

    /// Validate canonical field shape (used by the document validator).
    pub fn validate(&self) -> Result<(), IrError> {
        for (var, coefficient) in &self.terms {
            if var.is_empty() || var.chars().any(|ch| ch.is_whitespace()) {
                return err(
                    "invalid-variable",
                    format!("linear form variable `{var}` is invalid"),
                );
            }
            if coefficient.is_zero() {
                return err(
                    "non-canonical-form",
                    format!("linear form contains a zero coefficient for `{var}`"),
                );
            }
        }
        Ok(())
    }

    pub fn to_json(&self) -> Json {
        Json::object([
            ("constant", Json::Str(self.constant.to_string())),
            (
                "terms",
                Json::Arr(
                    self.terms
                        .iter()
                        .map(|(var, coefficient)| {
                            Json::object([
                                ("var", Json::Str(var.clone())),
                                ("coefficient", Json::Str(coefficient.to_string())),
                            ])
                        })
                        .collect(),
                ),
            ),
        ])
    }

    pub fn from_json(value: &Json, context: &str) -> Result<LinearForm, IrError> {
        object_key(value)?;
        let constant = bigint_field(value, "constant", context)?;
        let terms_json = field(value, "terms", context)?.as_array().ok_or_else(|| {
            IrError::new("wrong-type", format!("{context}.terms must be an array"))
        })?;
        let mut terms = BTreeMap::new();
        let mut previous: Option<String> = None;
        for (index, term) in terms_json.iter().enumerate() {
            let term_ctx = format!("{context}.terms[{index}]");
            object_key(term)?;
            let var = str_field(term, "var", &term_ctx)?.to_string();
            if var.is_empty() || var.chars().any(|ch| ch.is_whitespace()) {
                return err(
                    "invalid-variable",
                    format!("{term_ctx}: invalid var `{var}`"),
                );
            }
            if let Some(previous) = &previous {
                if *previous >= var {
                    return err(
                        "non-canonical-form",
                        format!("{context}: linear-form terms are not sorted/unique"),
                    );
                }
            }
            previous = Some(var.clone());
            let coefficient = bigint_field(term, "coefficient", &term_ctx)?;
            if coefficient.is_zero() {
                return err(
                    "non-canonical-form",
                    format!("{term_ctx}: zero coefficient is not canonical"),
                );
            }
            terms.insert(var, coefficient);
        }
        let form = LinearForm { constant, terms };
        form.validate()?;
        Ok(form)
    }
}

fn add_term(map: &mut BTreeMap<String, BigInt>, var: String, value: BigInt) {
    if value.is_zero() {
        return;
    }
    let become_zero = match map.get_mut(&var) {
        Some(entry) => {
            *entry = entry.add(&value);
            entry.is_zero()
        }
        None => {
            map.insert(var.clone(), value);
            false
        }
    };
    if become_zero {
        map.remove(&var);
    }
}

type Monomial = Vec<(String, u32)>;

/// Canonical exact polynomial over integer variables.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Polynomial {
    pub constant: BigInt,
    pub terms: BTreeMap<Monomial, BigInt>,
}

impl Polynomial {
    pub fn zero() -> Polynomial {
        Polynomial::default()
    }

    pub fn from_linear(form: &LinearForm) -> Polynomial {
        let mut terms = BTreeMap::new();
        for (var, coefficient) in &form.terms {
            let mut monomial = Vec::new();
            monomial.push((var.clone(), 1));
            add_monomial(&mut terms, monomial, coefficient.clone());
        }
        Polynomial {
            constant: form.constant.clone(),
            terms,
        }
    }

    pub fn add(&self, other: &Polynomial) -> Polynomial {
        let mut terms = self.terms.clone();
        for (monomial, coefficient) in &other.terms {
            add_monomial(&mut terms, monomial.clone(), coefficient.clone());
        }
        Polynomial::new(self.constant.add(&other.constant), terms)
    }

    pub fn scale(&self, factor: &BigInt) -> Polynomial {
        if factor.is_zero() {
            return Polynomial::zero();
        }
        let terms = self
            .terms
            .iter()
            .map(|(monomial, coefficient)| (monomial.clone(), coefficient.mul(factor)))
            .collect();
        Polynomial {
            constant: self.constant.mul(factor),
            terms,
        }
    }

    pub fn mul(&self, other: &Polynomial) -> Polynomial {
        let mut terms = BTreeMap::new();
        for (left, left_coefficient) in &self.terms {
            for (right, right_coefficient) in &other.terms {
                let product_monomial = multiply_monomials(left, right);
                add_monomial(
                    &mut terms,
                    product_monomial,
                    left_coefficient.mul(right_coefficient),
                );
            }
        }
        for (monomial, coefficient) in &self.terms {
            add_monomial(
                &mut terms,
                monomial.clone(),
                coefficient.mul(&other.constant),
            );
        }
        for (monomial, coefficient) in &other.terms {
            add_monomial(
                &mut terms,
                monomial.clone(),
                coefficient.mul(&self.constant),
            );
        }
        Polynomial::new(self.constant.mul(&other.constant), terms)
    }

    pub fn pow_u32(&self, exponent: u32) -> Polynomial {
        let mut result = Polynomial::constant(one());
        let mut factor = self.clone();
        let mut remaining = exponent;
        while remaining > 0 {
            if remaining & 1 == 1 {
                result = result.mul(&factor);
            }
            remaining >>= 1;
            if remaining > 0 {
                factor = factor.mul(&factor);
            }
        }
        result
    }

    pub fn variables(&self) -> BTreeSet<String> {
        let mut variables = BTreeSet::new();
        for monomial in self.terms.keys() {
            for (var, _) in monomial {
                variables.insert(var.clone());
            }
        }
        variables
    }

    pub fn substitute(
        &self,
        mapping: &BTreeMap<String, Polynomial>,
    ) -> Result<Polynomial, IrError> {
        let mut total = Polynomial::constant(self.constant.clone());
        for (monomial, coefficient) in &self.terms {
            let mut term = Polynomial::constant(coefficient.clone());
            for (var, exponent) in monomial {
                let Some(value) = mapping.get(var) else {
                    return err(
                        "missing-substitution",
                        format!("polynomial substitution missing variable `{var}`"),
                    );
                };
                term = term.mul(&value.pow_u32(*exponent));
            }
            total = total.add(&term);
        }
        Ok(total)
    }

    pub fn validate(&self) -> Result<(), IrError> {
        for monomial in self.terms.keys() {
            let mut previous: Option<&str> = None;
            for (var, exponent) in monomial {
                if var.is_empty() || var.chars().any(|ch| ch.is_whitespace()) {
                    return err(
                        "invalid-variable",
                        format!("polynomial variable `{var}` is invalid"),
                    );
                }
                if *exponent == 0 {
                    return err(
                        "non-canonical-monomial",
                        format!("monomial variable `{var}` has zero exponent"),
                    );
                }
                if let Some(previous) = previous {
                    if previous >= var.as_str() {
                        return err(
                            "non-canonical-monomial",
                            "monomial variables are not sorted/unique".to_string(),
                        );
                    }
                }
                previous = Some(var.as_str());
            }
        }
        Ok(())
    }

    pub fn to_json(&self) -> Json {
        Json::object([
            ("constant", Json::Str(self.constant.to_string())),
            (
                "monomials",
                Json::Arr(
                    self.terms
                        .iter()
                        .map(|(monomial, coefficient)| {
                            Json::object([
                                (
                                    "vars",
                                    Json::Arr(
                                        monomial
                                            .iter()
                                            .map(|(var, exponent)| {
                                                Json::object([
                                                    ("name", Json::Str(var.clone())),
                                                    ("exp", Json::UInt(*exponent as u64)),
                                                ])
                                            })
                                            .collect(),
                                    ),
                                ),
                                ("coefficient", Json::Str(coefficient.to_string())),
                            ])
                        })
                        .collect(),
                ),
            ),
        ])
    }

    pub fn from_json(value: &Json, context: &str) -> Result<Polynomial, IrError> {
        object_key(value)?;
        let constant = bigint_field(value, "constant", context)?;
        let monomials_json = field(value, "monomials", context)?
            .as_array()
            .ok_or_else(|| {
                IrError::new(
                    "wrong-type",
                    format!("{context}.monomials must be an array"),
                )
            })?;
        let mut terms = BTreeMap::new();
        let mut previous: Option<Monomial> = None;
        for (index, entry) in monomials_json.iter().enumerate() {
            let entry_ctx = format!("{context}.monomials[{index}]");
            object_key(entry)?;
            let vars_json = field(entry, "vars", &entry_ctx)?
                .as_array()
                .ok_or_else(|| {
                    IrError::new("wrong-type", format!("{entry_ctx}.vars must be an array"))
                })?;
            let mut monomial = Vec::new();
            let mut previous_var: Option<String> = None;
            for (var_index, var_entry) in vars_json.iter().enumerate() {
                let var_ctx = format!("{entry_ctx}.vars[{var_index}]");
                object_key(var_entry)?;
                let name = str_field(var_entry, "name", &var_ctx)?.to_string();
                if name.is_empty() || name.chars().any(|ch| ch.is_whitespace()) {
                    return err("invalid-variable", format!("{var_ctx}: invalid name"));
                }
                let exponent = field(var_entry, "exp", &var_ctx)?.as_u64().ok_or_else(|| {
                    IrError::new(
                        "wrong-type",
                        format!("{var_ctx}.exp must be a nonnegative integer"),
                    )
                })? as u32;
                if exponent == 0 {
                    return err(
                        "non-canonical-monomial",
                        format!("{var_ctx}: zero exponent"),
                    );
                }
                if let Some(previous_var) = &previous_var {
                    if *previous_var >= name {
                        return err(
                            "non-canonical-monomial",
                            format!("{entry_ctx}: vars are not sorted/unique"),
                        );
                    }
                }
                previous_var = Some(name.clone());
                monomial.push((name, exponent));
            }
            if let Some(previous) = &previous {
                if *previous >= monomial {
                    return err(
                        "non-canonical-form",
                        format!("{context}: monomials are not sorted/unique"),
                    );
                }
            }
            previous = Some(monomial.clone());
            let coefficient = bigint_field(entry, "coefficient", &entry_ctx)?;
            if coefficient.is_zero() {
                return err(
                    "non-canonical-form",
                    format!("{entry_ctx}: zero coefficient is not canonical"),
                );
            }
            terms.insert(monomial, coefficient);
        }
        let polynomial = Polynomial { constant, terms };
        polynomial.validate()?;
        Ok(polynomial)
    }
}

impl Polynomial {
    fn new(constant: BigInt, mut terms: BTreeMap<Monomial, BigInt>) -> Polynomial {
        terms.retain(|_, coefficient| !coefficient.is_zero());
        Polynomial { constant, terms }
    }

    fn constant(value: BigInt) -> Polynomial {
        Polynomial {
            constant: value,
            terms: BTreeMap::new(),
        }
    }
}

fn add_monomial(map: &mut BTreeMap<Monomial, BigInt>, monomial: Monomial, value: BigInt) {
    if value.is_zero() {
        return;
    }
    let become_zero = match map.get_mut(&monomial) {
        Some(entry) => {
            *entry = entry.add(&value);
            entry.is_zero()
        }
        None => {
            map.insert(monomial.clone(), value);
            false
        }
    };
    if become_zero {
        map.remove(&monomial);
    }
}

fn multiply_monomials(left: &Monomial, right: &Monomial) -> Monomial {
    let mut result: BTreeMap<String, u32> = BTreeMap::new();
    for (var, exponent) in left.iter().chain(right.iter()) {
        *result.entry(var.clone()).or_insert(0) += exponent;
    }
    result.into_iter().collect()
}

// ---------------------------------------------------------------------------
// Objects and statements
// ---------------------------------------------------------------------------

/// Raw declared object before reference resolution.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum IrObject {
    Constant(BigInt),
    Variable(String),
    LinearForm(LinearForm),
    Polynomial(Polynomial),
    Equation {
        form: String,
    },
    Inequality {
        form: String,
        strict: bool,
    },
    Congruence {
        lhs: String,
        rhs: String,
        modulus: String,
    },
    ProductEquation {
        poly: String,
    },
    Range {
        form: String,
        lower: String,
        upper: String,
        strict_upper: bool,
    },
    VarRange {
        variable: String,
        lower: String,
        upper: String,
        strict_upper: bool,
    },
    QuotientBound {
        dividend: String,
        divisor: String,
        quotient: String,
        remainder: String,
        quotient_lower: String,
        quotient_upper: String,
        remainder_lower: String,
        remainder_upper: String,
        remainder_strict_upper: bool,
        exact_floor: bool,
    },
}

impl IrObject {
    pub fn kind_name(&self) -> &'static str {
        match self {
            IrObject::Constant(_) => "Constant",
            IrObject::Variable(_) => "Variable",
            IrObject::LinearForm(_) => "LinearForm",
            IrObject::Polynomial(_) => "Polynomial",
            IrObject::Equation { .. } => "Equation",
            IrObject::Inequality { .. } => "Inequality",
            IrObject::Congruence { .. } => "Congruence",
            IrObject::ProductEquation { .. } => "ProductEquation",
            IrObject::Range { .. } => "Range",
            IrObject::VarRange { .. } => "VarRange",
            IrObject::QuotientBound { .. } => "QuotientBound",
        }
    }

    fn payload_json(&self) -> Json {
        match self {
            IrObject::Constant(value) => Json::object([("value", Json::Str(value.to_string()))]),
            IrObject::Variable(name) => Json::object([("name", Json::Str(name.clone()))]),
            IrObject::LinearForm(form) => form.to_json(),
            IrObject::Polynomial(poly) => poly.to_json(),
            IrObject::Equation { form } => Json::object([("form", Json::Str(form.clone()))]),
            IrObject::Inequality { form, strict } => Json::object([
                ("form", Json::Str(form.clone())),
                ("strict", Json::Bool(*strict)),
            ]),
            IrObject::Congruence { lhs, rhs, modulus } => Json::object([
                ("lhs", Json::Str(lhs.clone())),
                ("rhs", Json::Str(rhs.clone())),
                ("modulus", Json::Str(modulus.clone())),
            ]),
            IrObject::ProductEquation { poly } => Json::object([("poly", Json::Str(poly.clone()))]),
            IrObject::Range {
                form,
                lower,
                upper,
                strict_upper,
            } => Json::object([
                ("form", Json::Str(form.clone())),
                ("lower", Json::Str(lower.clone())),
                ("upper", Json::Str(upper.clone())),
                ("strict_upper", Json::Bool(*strict_upper)),
            ]),
            IrObject::VarRange {
                variable,
                lower,
                upper,
                strict_upper,
            } => Json::object([
                ("variable", Json::Str(variable.clone())),
                ("lower", Json::Str(lower.clone())),
                ("upper", Json::Str(upper.clone())),
                ("strict_upper", Json::Bool(*strict_upper)),
            ]),
            IrObject::QuotientBound {
                dividend,
                divisor,
                quotient,
                remainder,
                quotient_lower,
                quotient_upper,
                remainder_lower,
                remainder_upper,
                remainder_strict_upper,
                exact_floor,
            } => Json::object([
                ("dividend", Json::Str(dividend.clone())),
                ("divisor", Json::Str(divisor.clone())),
                ("quotient", Json::Str(quotient.clone())),
                ("remainder", Json::Str(remainder.clone())),
                ("quotient_lower", Json::Str(quotient_lower.clone())),
                ("quotient_upper", Json::Str(quotient_upper.clone())),
                ("remainder_lower", Json::Str(remainder_lower.clone())),
                ("remainder_upper", Json::Str(remainder_upper.clone())),
                (
                    "remainder_strict_upper",
                    Json::Bool(*remainder_strict_upper),
                ),
                ("exact_floor", Json::Bool(*exact_floor)),
            ]),
        }
    }

    fn from_kind_payload(kind: &str, payload: &Json, id: &str) -> Result<IrObject, IrError> {
        let context = format!("object {id}");
        match kind {
            "Constant" => Ok(IrObject::Constant(bigint_field(
                payload, "value", &context,
            )?)),
            "Variable" => {
                let name = str_field(payload, "name", &context)?.to_string();
                if name.is_empty() || name.chars().any(|ch| ch.is_whitespace()) {
                    return err(
                        "invalid-variable",
                        format!("{context}: invalid variable name"),
                    );
                }
                Ok(IrObject::Variable(name))
            }
            "LinearForm" => Ok(IrObject::LinearForm(LinearForm::from_json(
                payload, &context,
            )?)),
            "Polynomial" => Ok(IrObject::Polynomial(Polynomial::from_json(
                payload, &context,
            )?)),
            "Equation" => Ok(IrObject::Equation {
                form: str_field(payload, "form", &context)?.to_string(),
            }),
            "Inequality" => Ok(IrObject::Inequality {
                form: str_field(payload, "form", &context)?.to_string(),
                strict: bool_field(payload, "strict", &context)?,
            }),
            "Congruence" => Ok(IrObject::Congruence {
                lhs: str_field(payload, "lhs", &context)?.to_string(),
                rhs: str_field(payload, "rhs", &context)?.to_string(),
                modulus: str_field(payload, "modulus", &context)?.to_string(),
            }),
            "ProductEquation" => Ok(IrObject::ProductEquation {
                poly: str_field(payload, "poly", &context)?.to_string(),
            }),
            "Range" => Ok(IrObject::Range {
                form: str_field(payload, "form", &context)?.to_string(),
                lower: str_field(payload, "lower", &context)?.to_string(),
                upper: str_field(payload, "upper", &context)?.to_string(),
                strict_upper: bool_field(payload, "strict_upper", &context)?,
            }),
            "VarRange" => {
                let variable = str_field(payload, "variable", &context)?.to_string();
                if variable.is_empty() || variable.chars().any(|ch| ch.is_whitespace()) {
                    return err("invalid-variable", format!("{context}: invalid variable"));
                }
                Ok(IrObject::VarRange {
                    variable,
                    lower: str_field(payload, "lower", &context)?.to_string(),
                    upper: str_field(payload, "upper", &context)?.to_string(),
                    strict_upper: bool_field(payload, "strict_upper", &context)?,
                })
            }
            "QuotientBound" => Ok(IrObject::QuotientBound {
                dividend: str_field(payload, "dividend", &context)?.to_string(),
                divisor: str_field(payload, "divisor", &context)?.to_string(),
                quotient: str_field(payload, "quotient", &context)?.to_string(),
                remainder: str_field(payload, "remainder", &context)?.to_string(),
                quotient_lower: str_field(payload, "quotient_lower", &context)?.to_string(),
                quotient_upper: str_field(payload, "quotient_upper", &context)?.to_string(),
                remainder_lower: str_field(payload, "remainder_lower", &context)?.to_string(),
                remainder_upper: str_field(payload, "remainder_upper", &context)?.to_string(),
                remainder_strict_upper: bool_field(payload, "remainder_strict_upper", &context)?,
                exact_floor: bool_field(payload, "exact_floor", &context)?,
            }),
            other => err(
                "unknown-kind",
                format!("{context}: unknown object kind `{other}`"),
            ),
        }
    }
}

/// Resolved statement kinds usable as node conclusions and premises.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum IrStatement {
    Equation(LinearForm),
    Inequality {
        form: LinearForm,
        strict: bool,
    },
    Congruence {
        lhs: LinearForm,
        rhs: LinearForm,
        modulus: BigInt,
    },
    ProductEquation(Polynomial),
    Range {
        form: LinearForm,
        lower: BigInt,
        upper: BigInt,
        strict_upper: bool,
    },
    VarRange {
        variable: String,
        lower: BigInt,
        upper: BigInt,
        strict_upper: bool,
    },
    QuotientBound {
        dividend: BigInt,
        divisor: BigInt,
        quotient: BigInt,
        remainder: BigInt,
        quotient_lower: BigInt,
        quotient_upper: BigInt,
        remainder_lower: BigInt,
        remainder_upper: BigInt,
        remainder_strict_upper: bool,
        exact_floor: bool,
    },
}

impl IrStatement {
    pub fn kind_name(&self) -> &'static str {
        match self {
            IrStatement::Equation(_) => "Equation",
            IrStatement::Inequality { .. } => "Inequality",
            IrStatement::Congruence { .. } => "Congruence",
            IrStatement::ProductEquation(_) => "ProductEquation",
            IrStatement::Range { .. } => "Range",
            IrStatement::VarRange { .. } => "VarRange",
            IrStatement::QuotientBound { .. } => "QuotientBound",
        }
    }

    pub fn free_variables(&self) -> BTreeSet<String> {
        let mut vars = BTreeSet::new();
        match self {
            IrStatement::Equation(form) => {
                vars.extend(form.variables());
            }
            IrStatement::Inequality { form, .. } => {
                vars.extend(form.variables());
            }
            IrStatement::Congruence { lhs, rhs, .. } => {
                vars.extend(lhs.variables());
                vars.extend(rhs.variables());
            }
            IrStatement::ProductEquation(poly) => {
                vars.extend(poly.variables());
            }
            IrStatement::Range { form, .. } => {
                vars.extend(form.variables());
            }
            IrStatement::VarRange { variable, .. } => {
                vars.insert(variable.clone());
            }
            IrStatement::QuotientBound { .. } => {}
        }
        vars
    }

    pub fn is_statement(&self) -> bool {
        true
    }

    pub fn to_json(&self) -> Json {
        match self {
            IrStatement::Equation(form) => Json::object([
                ("kind", Json::Str("Equation".to_string())),
                ("form", form.to_json()),
            ]),
            IrStatement::Inequality { form, strict } => Json::object([
                ("kind", Json::Str("Inequality".to_string())),
                ("form", form.to_json()),
                ("strict", Json::Bool(*strict)),
            ]),
            IrStatement::Congruence { lhs, rhs, modulus } => Json::object([
                ("kind", Json::Str("Congruence".to_string())),
                ("lhs", lhs.to_json()),
                ("rhs", rhs.to_json()),
                ("modulus", Json::Str(modulus.to_string())),
            ]),
            IrStatement::ProductEquation(poly) => Json::object([
                ("kind", Json::Str("ProductEquation".to_string())),
                ("poly", poly.to_json()),
            ]),
            IrStatement::Range {
                form,
                lower,
                upper,
                strict_upper,
            } => Json::object([
                ("kind", Json::Str("Range".to_string())),
                ("form", form.to_json()),
                ("lower", Json::Str(lower.to_string())),
                ("upper", Json::Str(upper.to_string())),
                ("strict_upper", Json::Bool(*strict_upper)),
            ]),
            IrStatement::VarRange {
                variable,
                lower,
                upper,
                strict_upper,
            } => Json::object([
                ("kind", Json::Str("VarRange".to_string())),
                ("variable", Json::Str(variable.clone())),
                ("lower", Json::Str(lower.to_string())),
                ("upper", Json::Str(upper.to_string())),
                ("strict_upper", Json::Bool(*strict_upper)),
            ]),
            IrStatement::QuotientBound {
                dividend,
                divisor,
                quotient,
                remainder,
                quotient_lower,
                quotient_upper,
                remainder_lower,
                remainder_upper,
                remainder_strict_upper,
                exact_floor,
            } => Json::object([
                ("kind", Json::Str("QuotientBound".to_string())),
                ("dividend", Json::Str(dividend.to_string())),
                ("divisor", Json::Str(divisor.to_string())),
                ("quotient", Json::Str(quotient.to_string())),
                ("remainder", Json::Str(remainder.to_string())),
                ("quotient_lower", Json::Str(quotient_lower.to_string())),
                ("quotient_upper", Json::Str(quotient_upper.to_string())),
                ("remainder_lower", Json::Str(remainder_lower.to_string())),
                ("remainder_upper", Json::Str(remainder_upper.to_string())),
                (
                    "remainder_strict_upper",
                    Json::Bool(*remainder_strict_upper),
                ),
                ("exact_floor", Json::Bool(*exact_floor)),
            ]),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum ResolvedObject {
    Constant(BigInt),
    Variable(String),
    LinearForm(LinearForm),
    Polynomial(Polynomial),
    Statement(IrStatement),
}

impl ResolvedObject {
    fn kind_name(&self) -> &'static str {
        match self {
            ResolvedObject::Constant(_) => "Constant",
            ResolvedObject::Variable(_) => "Variable",
            ResolvedObject::LinearForm(_) => "LinearForm",
            ResolvedObject::Polynomial(_) => "Polynomial",
            ResolvedObject::Statement(statement) => statement.kind_name(),
        }
    }
}

// ---------------------------------------------------------------------------
// Nodes
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum IrNodeKind {
    LinearCombination,
    Inequality,
    QuotientBound,
    Congruence,
    ProductIdentity,
    RangePreservation,
    Instantiation,
    Composition,
}

impl IrNodeKind {
    pub fn name(self) -> &'static str {
        match self {
            IrNodeKind::LinearCombination => "LinearCombination",
            IrNodeKind::Inequality => "Inequality",
            IrNodeKind::QuotientBound => "QuotientBound",
            IrNodeKind::Congruence => "Congruence",
            IrNodeKind::ProductIdentity => "ProductIdentity",
            IrNodeKind::RangePreservation => "RangePreservation",
            IrNodeKind::Instantiation => "Instantiation",
            IrNodeKind::Composition => "Composition",
        }
    }

    pub fn parse(name: &str) -> Option<IrNodeKind> {
        Some(match name {
            "LinearCombination" => IrNodeKind::LinearCombination,
            "Inequality" => IrNodeKind::Inequality,
            "QuotientBound" => IrNodeKind::QuotientBound,
            "Congruence" => IrNodeKind::Congruence,
            "ProductIdentity" => IrNodeKind::ProductIdentity,
            "RangePreservation" => IrNodeKind::RangePreservation,
            "Instantiation" => IrNodeKind::Instantiation,
            "Composition" => IrNodeKind::Composition,
            _ => return None,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct WeightedPremise {
    pub premise: String,
    pub numerator: BigInt,
    pub denominator: BigInt,
}

impl WeightedPremise {
    pub fn new(premise: impl Into<String>, numerator: BigInt, denominator: BigInt) -> Self {
        WeightedPremise {
            premise: premise.into(),
            numerator,
            denominator,
        }
    }

    fn to_json(&self) -> Json {
        Json::object([
            ("premise", Json::Str(self.premise.clone())),
            ("numerator", Json::Str(self.numerator.to_string())),
            ("denominator", Json::Str(self.denominator.to_string())),
        ])
    }

    fn from_json(value: &Json, context: &str) -> Result<WeightedPremise, IrError> {
        object_key(value)?;
        Ok(WeightedPremise {
            premise: str_field(value, "premise", context)?.to_string(),
            numerator: bigint_field(value, "numerator", context)?,
            denominator: bigint_field(value, "denominator", context)?,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct SubstitutionEntry {
    pub variable: String,
    pub value: String,
}

impl SubstitutionEntry {
    pub fn new(variable: impl Into<String>, value: impl Into<String>) -> Self {
        SubstitutionEntry {
            variable: variable.into(),
            value: value.into(),
        }
    }

    fn to_json(&self) -> Json {
        Json::object([
            ("variable", Json::Str(self.variable.clone())),
            ("value", Json::Str(self.value.clone())),
        ])
    }

    fn from_json(value: &Json, context: &str) -> Result<SubstitutionEntry, IrError> {
        object_key(value)?;
        let variable = str_field(value, "variable", context)?.to_string();
        if variable.is_empty() || variable.chars().any(|ch| ch.is_whitespace()) {
            return err("invalid-variable", format!("{context}: invalid variable"));
        }
        Ok(SubstitutionEntry {
            variable,
            value: str_field(value, "value", context)?.to_string(),
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NodeData {
    LinearCombination {
        terms: Vec<WeightedPremise>,
    },
    Inequality {
        terms: Vec<WeightedPremise>,
    },
    QuotientBound {
        dividend: String,
        divisor: String,
        quotient: String,
        remainder: String,
        quotient_lower: String,
        quotient_upper: String,
        remainder_lower: String,
        remainder_upper: String,
        remainder_strict_upper: bool,
        exact_floor: bool,
    },
    Congruence {
        terms: Vec<WeightedPremise>,
    },
    ProductIdentity {
        left: String,
        right: String,
        addend: String,
    },
    RangePreservation {
        ranges: Vec<String>,
    },
    Instantiation {
        template: String,
        substitution: Vec<SubstitutionEntry>,
    },
    Composition {
        terms: Vec<WeightedPremise>,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IrNode {
    pub id: String,
    pub kind: IrNodeKind,
    pub deps: Vec<String>,
    pub conclusion: String,
    pub data: NodeData,
}

impl IrNode {
    pub fn new(
        id: impl Into<String>,
        deps: Vec<String>,
        conclusion: impl Into<String>,
        data: NodeData,
    ) -> Self {
        let kind = match &data {
            NodeData::LinearCombination { .. } => IrNodeKind::LinearCombination,
            NodeData::Inequality { .. } => IrNodeKind::Inequality,
            NodeData::QuotientBound { .. } => IrNodeKind::QuotientBound,
            NodeData::Congruence { .. } => IrNodeKind::Congruence,
            NodeData::ProductIdentity { .. } => IrNodeKind::ProductIdentity,
            NodeData::RangePreservation { .. } => IrNodeKind::RangePreservation,
            NodeData::Instantiation { .. } => IrNodeKind::Instantiation,
            NodeData::Composition { .. } => IrNodeKind::Composition,
        };
        let mut node = IrNode {
            id: id.into(),
            kind,
            deps,
            conclusion: conclusion.into(),
            data,
        };
        node.normalize();
        node
    }

    pub fn normalize(&mut self) {
        self.deps.sort();
        self.deps.dedup();
        match &mut self.data {
            NodeData::LinearCombination { terms }
            | NodeData::Inequality { terms }
            | NodeData::Congruence { terms }
            | NodeData::Composition { terms } => {
                terms.sort_by(|a, b| a.premise.cmp(&b.premise));
            }
            NodeData::QuotientBound { .. } | NodeData::ProductIdentity { .. } => {}
            NodeData::RangePreservation { ranges } => {
                ranges.sort();
                ranges.dedup();
            }
            NodeData::Instantiation { substitution, .. } => {
                substitution.sort_by(|a, b| a.variable.cmp(&b.variable));
            }
        }
    }

    fn data_json(&self) -> Json {
        match &self.data {
            NodeData::LinearCombination { terms }
            | NodeData::Inequality { terms }
            | NodeData::Congruence { terms }
            | NodeData::Composition { terms } => Json::object([(
                "terms",
                Json::Arr(terms.iter().map(WeightedPremise::to_json).collect()),
            )]),
            NodeData::QuotientBound {
                dividend,
                divisor,
                quotient,
                remainder,
                quotient_lower,
                quotient_upper,
                remainder_lower,
                remainder_upper,
                remainder_strict_upper,
                exact_floor,
            } => Json::object([
                ("dividend", Json::Str(dividend.clone())),
                ("divisor", Json::Str(divisor.clone())),
                ("quotient", Json::Str(quotient.clone())),
                ("remainder", Json::Str(remainder.clone())),
                ("quotient_lower", Json::Str(quotient_lower.clone())),
                ("quotient_upper", Json::Str(quotient_upper.clone())),
                ("remainder_lower", Json::Str(remainder_lower.clone())),
                ("remainder_upper", Json::Str(remainder_upper.clone())),
                (
                    "remainder_strict_upper",
                    Json::Bool(*remainder_strict_upper),
                ),
                ("exact_floor", Json::Bool(*exact_floor)),
            ]),
            NodeData::ProductIdentity {
                left,
                right,
                addend,
            } => Json::object([
                ("left", Json::Str(left.clone())),
                ("right", Json::Str(right.clone())),
                ("addend", Json::Str(addend.clone())),
            ]),
            NodeData::RangePreservation { ranges } => Json::object([(
                "ranges",
                Json::Arr(ranges.iter().map(|id| Json::Str(id.clone())).collect()),
            )]),
            NodeData::Instantiation {
                template,
                substitution,
            } => Json::object([
                ("template", Json::Str(template.clone())),
                (
                    "substitution",
                    Json::Arr(
                        substitution
                            .iter()
                            .map(SubstitutionEntry::to_json)
                            .collect(),
                    ),
                ),
            ]),
        }
    }

    pub fn to_json(&self) -> Json {
        Json::object([
            ("id", Json::Str(self.id.clone())),
            ("kind", Json::Str(self.kind.name().to_string())),
            (
                "deps",
                Json::Arr(self.deps.iter().map(|id| Json::Str(id.clone())).collect()),
            ),
            ("conclusion", Json::Str(self.conclusion.clone())),
            ("data", self.data_json()),
        ])
    }

    pub fn canonical_bytes(&self) -> usize {
        json::encode(&self.to_json()).len()
    }
}

// ---------------------------------------------------------------------------
// Document
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct IrDocument {
    pub objects: BTreeMap<String, IrObject>,
    pub nodes: BTreeMap<String, IrNode>,
    pub roots: Vec<String>,
}

impl IrDocument {
    pub fn new() -> IrDocument {
        IrDocument::default()
    }

    pub fn add_object(&mut self, id: impl Into<String>, object: IrObject) -> Result<(), IrError> {
        let id = id.into();
        if !valid_identifier(&id) {
            return err("invalid-id", format!("object id `{id}` is invalid"));
        }
        if self.objects.contains_key(&id) {
            return err("duplicate-object", format!("duplicate object id `{id}`"));
        }
        self.objects.insert(id, object);
        Ok(())
    }

    pub fn add_node(
        &mut self,
        id: impl Into<String>,
        deps: Vec<String>,
        conclusion: impl Into<String>,
        data: NodeData,
    ) -> Result<(), IrError> {
        let id = id.into();
        if !valid_identifier(&id) {
            return err("invalid-id", format!("node id `{id}` is invalid"));
        }
        if self.nodes.contains_key(&id) {
            return err("duplicate-node", format!("duplicate node id `{id}`"));
        }
        let node = IrNode::new(id.clone(), deps, conclusion, data);
        self.nodes.insert(id, node);
        Ok(())
    }

    pub fn set_roots(&mut self, mut roots: Vec<String>) {
        roots.sort();
        roots.dedup();
        self.roots = roots;
    }

    fn object_entry_json(id: &str, object: &IrObject) -> Json {
        Json::object([
            ("id", Json::Str(id.to_string())),
            ("kind", Json::Str(object.kind_name().to_string())),
            ("payload", object.payload_json()),
        ])
    }

    pub fn object_entry_bytes(&self, id: &str) -> Option<usize> {
        let object = self.objects.get(id)?;
        Some(json::encode(&Self::object_entry_json(id, object)).len())
    }

    pub fn node_entry_bytes(&self, id: &str) -> Option<usize> {
        let node = self.nodes.get(id)?;
        Some(node.canonical_bytes())
    }

    pub fn to_json(&self) -> Json {
        let objects = self
            .objects
            .iter()
            .map(|(id, object)| Self::object_entry_json(id, object))
            .collect();
        let nodes = self.nodes.values().map(IrNode::to_json).collect();
        let mut roots = self.roots.clone();
        roots.sort();
        Json::object([
            ("schema", Json::Str(SCHEMA.to_string())),
            ("objects", Json::Arr(objects)),
            ("nodes", Json::Arr(nodes)),
            (
                "roots",
                Json::Arr(roots.into_iter().map(Json::Str).collect()),
            ),
        ])
    }

    pub fn canonical_json(&self) -> String {
        json::encode(&self.to_json())
    }

    pub fn canonical_digest(&self) -> String {
        sha256::hex(self.canonical_json().as_bytes())
    }

    pub fn snapshot_bytes(&self) -> Vec<u8> {
        self.canonical_json().into_bytes()
    }

    pub fn canonicalize(&self) -> IrDocument {
        let mut out = self.clone();
        for node in out.nodes.values_mut() {
            node.normalize();
        }
        out.set_roots(out.roots.clone());
        out
    }

    pub fn from_json(value: &Json) -> Result<IrDocument, IrError> {
        object_key(value)?;
        if let Some(obj) = value.as_obj() {
            for key in obj.keys() {
                if !matches!(key.as_str(), "schema" | "objects" | "nodes" | "roots") {
                    return err(
                        "unknown-field",
                        format!("unknown top-level certificate IR field `{key}`"),
                    );
                }
            }
        }
        let schema = str_field(value, "schema", "certificate-ir")?;
        if schema != SCHEMA {
            return err(
                "unsupported-schema",
                format!("expected schema `{SCHEMA}`, found `{schema}`"),
            );
        }
        let objects_json = field(value, "objects", "certificate-ir")?
            .as_array()
            .ok_or_else(|| IrError::new("wrong-type", "objects must be an array"))?;
        let mut objects = BTreeMap::new();
        for (index, entry) in objects_json.iter().enumerate() {
            let context = format!("objects[{index}]");
            object_key(entry)?;
            let id = str_field(entry, "id", &context)?.to_string();
            if !valid_identifier(&id) {
                return err("invalid-id", format!("{context}: invalid id `{id}`"));
            }
            if objects.contains_key(&id) {
                return err(
                    "duplicate-object",
                    format!("{context}: duplicate id `{id}`"),
                );
            }
            let kind = str_field(entry, "kind", &context)?;
            let payload = field(entry, "payload", &context)?;
            let object = IrObject::from_kind_payload(kind, payload, &id)?;
            objects.insert(id, object);
        }
        let nodes_json = field(value, "nodes", "certificate-ir")?
            .as_array()
            .ok_or_else(|| IrError::new("wrong-type", "nodes must be an array"))?;
        let mut nodes = BTreeMap::new();
        for (index, entry) in nodes_json.iter().enumerate() {
            let context = format!("nodes[{index}]");
            let node = parse_node(entry, &context)?;
            if nodes.contains_key(&node.id) {
                return err(
                    "duplicate-node",
                    format!("{context}: duplicate node id `{}`", node.id),
                );
            }
            nodes.insert(node.id.clone(), node);
        }
        let roots_json = field(value, "roots", "certificate-ir")?
            .as_array()
            .ok_or_else(|| IrError::new("wrong-type", "roots must be an array"))?;
        let mut roots = Vec::new();
        for (index, root) in roots_json.iter().enumerate() {
            let root = root.as_str().ok_or_else(|| {
                IrError::new("wrong-type", format!("roots[{index}] must be a string"))
            })?;
            roots.push(root.to_string());
        }
        Ok(IrDocument {
            objects,
            nodes,
            roots,
        })
    }

    pub fn from_canonical_json(text: &str) -> Result<IrDocument, IrError> {
        let value =
            json::parse(text.as_bytes()).map_err(|error| IrError::new("invalid-json", error))?;
        IrDocument::from_json(&value)
    }
}

/// Check that the document's canonical serialization parses back to the same
/// canonical bytes.
pub fn canonical_json_roundtrip_check(doc: &IrDocument) -> Result<bool, IrError> {
    let text = doc.canonical_json();
    let parsed = IrDocument::from_canonical_json(&text)?;
    Ok(parsed.canonical_json() == text)
}

fn parse_node(value: &Json, context: &str) -> Result<IrNode, IrError> {
    object_key(value)?;
    let id = str_field(value, "id", context)?.to_string();
    if !valid_identifier(&id) {
        return err("invalid-id", format!("{context}: invalid node id `{id}`"));
    }
    let kind_name = str_field(value, "kind", context)?;
    let Some(kind) = IrNodeKind::parse(kind_name) else {
        return err(
            "unknown-kind",
            format!("{context}: unknown node kind `{kind_name}`"),
        );
    };
    let deps_json = field(value, "deps", context)?
        .as_array()
        .ok_or_else(|| IrError::new("wrong-type", format!("{context}.deps must be an array")))?;
    let mut deps = Vec::new();
    for dep in deps_json {
        let dep = dep.as_str().ok_or_else(|| {
            IrError::new("wrong-type", format!("{context}.deps must contain strings"))
        })?;
        deps.push(dep.to_string());
    }
    let conclusion = str_field(value, "conclusion", context)?.to_string();
    let data_json = field(value, "data", context)?;
    object_key(data_json)?;
    let data = match kind {
        IrNodeKind::LinearCombination
        | IrNodeKind::Inequality
        | IrNodeKind::Congruence
        | IrNodeKind::Composition => {
            let terms = parse_weighted_terms(data_json, &format!("{context}.data"))?;
            match kind {
                IrNodeKind::LinearCombination => NodeData::LinearCombination { terms },
                IrNodeKind::Inequality => NodeData::Inequality { terms },
                IrNodeKind::Congruence => NodeData::Congruence { terms },
                _ => NodeData::Composition { terms },
            }
        }
        IrNodeKind::QuotientBound => {
            let context = format!("{context}.data");
            NodeData::QuotientBound {
                dividend: str_field(data_json, "dividend", &context)?.to_string(),
                divisor: str_field(data_json, "divisor", &context)?.to_string(),
                quotient: str_field(data_json, "quotient", &context)?.to_string(),
                remainder: str_field(data_json, "remainder", &context)?.to_string(),
                quotient_lower: str_field(data_json, "quotient_lower", &context)?.to_string(),
                quotient_upper: str_field(data_json, "quotient_upper", &context)?.to_string(),
                remainder_lower: str_field(data_json, "remainder_lower", &context)?.to_string(),
                remainder_upper: str_field(data_json, "remainder_upper", &context)?.to_string(),
                remainder_strict_upper: bool_field(data_json, "remainder_strict_upper", &context)?,
                exact_floor: bool_field(data_json, "exact_floor", &context)?,
            }
        }
        IrNodeKind::ProductIdentity => {
            let context = format!("{context}.data");
            NodeData::ProductIdentity {
                left: str_field(data_json, "left", &context)?.to_string(),
                right: str_field(data_json, "right", &context)?.to_string(),
                addend: str_field(data_json, "addend", &context)?.to_string(),
            }
        }
        IrNodeKind::RangePreservation => {
            let context = format!("{context}.data");
            let ranges_json = field(data_json, "ranges", &context)?
                .as_array()
                .ok_or_else(|| {
                    IrError::new("wrong-type", format!("{context}.ranges must be an array"))
                })?;
            let mut ranges = Vec::new();
            for range in ranges_json {
                let range = range.as_str().ok_or_else(|| {
                    IrError::new(
                        "wrong-type",
                        format!("{context}.ranges must contain strings"),
                    )
                })?;
                ranges.push(range.to_string());
            }
            NodeData::RangePreservation { ranges }
        }
        IrNodeKind::Instantiation => {
            let context = format!("{context}.data");
            let template = str_field(data_json, "template", &context)?.to_string();
            let substitution_json = field(data_json, "substitution", &context)?
                .as_array()
                .ok_or_else(|| {
                    IrError::new(
                        "wrong-type",
                        format!("{context}.substitution must be an array"),
                    )
                })?;
            let mut substitution = Vec::new();
            for (index, entry) in substitution_json.iter().enumerate() {
                substitution.push(SubstitutionEntry::from_json(
                    entry,
                    &format!("{context}.substitution[{index}]"),
                )?);
            }
            NodeData::Instantiation {
                template,
                substitution,
            }
        }
    };
    Ok(IrNode {
        id,
        kind,
        deps,
        conclusion,
        data,
    })
}

fn parse_weighted_terms(data_json: &Json, context: &str) -> Result<Vec<WeightedPremise>, IrError> {
    let terms_json = field(data_json, "terms", context)?
        .as_array()
        .ok_or_else(|| IrError::new("wrong-type", format!("{context}.terms must be an array")))?;
    let mut terms = Vec::new();
    for (index, entry) in terms_json.iter().enumerate() {
        terms.push(WeightedPremise::from_json(
            entry,
            &format!("{context}.terms[{index}]"),
        )?);
    }
    Ok(terms)
}

// ---------------------------------------------------------------------------
// Resolution and validation
// ---------------------------------------------------------------------------

fn add_object_refs(object: &IrObject, refs: &mut Vec<String>) {
    match object {
        IrObject::Constant(_)
        | IrObject::Variable(_)
        | IrObject::LinearForm(_)
        | IrObject::Polynomial(_) => {}
        IrObject::Equation { form } => refs.push(form.clone()),
        IrObject::Inequality { form, .. } => refs.push(form.clone()),
        IrObject::Congruence { lhs, rhs, modulus } => {
            refs.push(lhs.clone());
            refs.push(rhs.clone());
            refs.push(modulus.clone());
        }
        IrObject::ProductEquation { poly } => refs.push(poly.clone()),
        IrObject::Range {
            form, lower, upper, ..
        } => {
            refs.push(form.clone());
            refs.push(lower.clone());
            refs.push(upper.clone());
        }
        IrObject::VarRange { lower, upper, .. } => {
            refs.push(lower.clone());
            refs.push(upper.clone());
        }
        IrObject::QuotientBound {
            dividend,
            divisor,
            quotient,
            remainder,
            quotient_lower,
            quotient_upper,
            remainder_lower,
            remainder_upper,
            ..
        } => {
            refs.push(dividend.clone());
            refs.push(divisor.clone());
            refs.push(quotient.clone());
            refs.push(remainder.clone());
            refs.push(quotient_lower.clone());
            refs.push(quotient_upper.clone());
            refs.push(remainder_lower.clone());
            refs.push(remainder_upper.clone());
        }
    }
}

fn node_object_refs(node: &IrNode) -> Vec<String> {
    let mut refs = vec![node.conclusion.clone()];
    match &node.data {
        NodeData::LinearCombination { terms }
        | NodeData::Inequality { terms }
        | NodeData::Congruence { terms } => {
            for term in terms {
                refs.push(term.premise.clone());
            }
        }
        NodeData::QuotientBound {
            dividend,
            divisor,
            quotient,
            remainder,
            quotient_lower,
            quotient_upper,
            remainder_lower,
            remainder_upper,
            ..
        } => {
            refs.push(dividend.clone());
            refs.push(divisor.clone());
            refs.push(quotient.clone());
            refs.push(remainder.clone());
            refs.push(quotient_lower.clone());
            refs.push(quotient_upper.clone());
            refs.push(remainder_lower.clone());
            refs.push(remainder_upper.clone());
        }
        NodeData::ProductIdentity {
            left,
            right,
            addend,
        } => {
            refs.push(left.clone());
            refs.push(right.clone());
            refs.push(addend.clone());
        }
        NodeData::RangePreservation { ranges } => {
            refs.extend(ranges.iter().cloned());
        }
        NodeData::Instantiation { substitution, .. } => {
            for entry in substitution {
                refs.push(entry.value.clone());
            }
        }
        NodeData::Composition { .. } => {}
    }
    refs
}

fn node_referenced_node_ids(node: &IrNode) -> Vec<String> {
    match &node.data {
        NodeData::Composition { terms } => terms.iter().map(|term| term.premise.clone()).collect(),
        NodeData::Instantiation { template, .. } => vec![template.clone()],
        _ => Vec::new(),
    }
}

struct Resolver<'a> {
    raw: &'a BTreeMap<String, IrObject>,
    resolved: BTreeMap<String, ResolvedObject>,
    visiting: BTreeSet<String>,
}

impl<'a> Resolver<'a> {
    fn new(raw: &'a BTreeMap<String, IrObject>) -> Self {
        Resolver {
            raw,
            resolved: BTreeMap::new(),
            visiting: BTreeSet::new(),
        }
    }

    fn resolve_all(&mut self) -> Result<(), IrError> {
        let ids: Vec<String> = self.raw.keys().cloned().collect();
        for id in ids {
            self.resolve(&id)?;
        }
        Ok(())
    }

    fn resolve(&mut self, id: &str) -> Result<&ResolvedObject, IrError> {
        if self.resolved.contains_key(id) {
            return Ok(self.resolved.get(id).unwrap());
        }
        if !self.visiting.insert(id.to_string()) {
            return err("object-cycle", format!("object reference cycle at `{id}`"));
        }
        let Some(object) = self.raw.get(id).cloned() else {
            return err("unknown-object", format!("unknown object `{id}`"));
        };
        let resolved = match &object {
            IrObject::Constant(value) => ResolvedObject::Constant(value.clone()),
            IrObject::Variable(name) => ResolvedObject::Variable(name.clone()),
            IrObject::LinearForm(form) => {
                form.validate()?;
                ResolvedObject::LinearForm(form.clone())
            }
            IrObject::Polynomial(poly) => {
                poly.validate()?;
                ResolvedObject::Polynomial(poly.clone())
            }
            IrObject::Equation { form } => {
                let form = self.resolve_linear_form(form, id)?;
                ResolvedObject::Statement(IrStatement::Equation(form))
            }
            IrObject::Inequality { form, strict } => {
                let form = self.resolve_linear_form(form, id)?;
                ResolvedObject::Statement(IrStatement::Inequality {
                    form,
                    strict: *strict,
                })
            }
            IrObject::Congruence { lhs, rhs, modulus } => {
                let lhs = self.resolve_linear_form(lhs, id)?;
                let rhs = self.resolve_linear_form(rhs, id)?;
                let modulus = self.resolve_constant(modulus, id)?;
                ResolvedObject::Statement(IrStatement::Congruence { lhs, rhs, modulus })
            }
            IrObject::ProductEquation { poly } => {
                let poly = self.resolve_polynomial(poly, id)?;
                ResolvedObject::Statement(IrStatement::ProductEquation(poly))
            }
            IrObject::Range {
                form,
                lower,
                upper,
                strict_upper,
            } => {
                let form = self.resolve_linear_form(form, id)?;
                let lower = self.resolve_constant(lower, id)?;
                let upper = self.resolve_constant(upper, id)?;
                ResolvedObject::Statement(IrStatement::Range {
                    form,
                    lower,
                    upper,
                    strict_upper: *strict_upper,
                })
            }
            IrObject::VarRange {
                variable,
                lower,
                upper,
                strict_upper,
            } => {
                if variable.is_empty() || variable.chars().any(|ch| ch.is_whitespace()) {
                    return err(
                        "invalid-variable",
                        format!("object `{id}`: invalid variable"),
                    );
                }
                let lower = self.resolve_constant(lower, id)?;
                let upper = self.resolve_constant(upper, id)?;
                ResolvedObject::Statement(IrStatement::VarRange {
                    variable: variable.clone(),
                    lower,
                    upper,
                    strict_upper: *strict_upper,
                })
            }
            IrObject::QuotientBound {
                dividend,
                divisor,
                quotient,
                remainder,
                quotient_lower,
                quotient_upper,
                remainder_lower,
                remainder_upper,
                remainder_strict_upper,
                exact_floor,
            } => ResolvedObject::Statement(IrStatement::QuotientBound {
                dividend: self.resolve_constant(dividend, id)?,
                divisor: self.resolve_constant(divisor, id)?,
                quotient: self.resolve_constant(quotient, id)?,
                remainder: self.resolve_constant(remainder, id)?,
                quotient_lower: self.resolve_constant(quotient_lower, id)?,
                quotient_upper: self.resolve_constant(quotient_upper, id)?,
                remainder_lower: self.resolve_constant(remainder_lower, id)?,
                remainder_upper: self.resolve_constant(remainder_upper, id)?,
                remainder_strict_upper: *remainder_strict_upper,
                exact_floor: *exact_floor,
            }),
        };
        self.visiting.remove(id);
        self.resolved.insert(id.to_string(), resolved);
        Ok(self.resolved.get(id).unwrap())
    }

    fn resolve_linear_form(&mut self, id: &str, owner: &str) -> Result<LinearForm, IrError> {
        let object = self.resolve(id)?;
        match object {
            ResolvedObject::LinearForm(form) => Ok(form.clone()),
            other => err(
                "wrong-kind",
                format!(
                    "object `{owner}` references `{id}` as LinearForm, found {}",
                    other.kind_name()
                ),
            ),
        }
    }

    fn resolve_constant(&mut self, id: &str, owner: &str) -> Result<BigInt, IrError> {
        let object = self.resolve(id)?;
        match object {
            ResolvedObject::Constant(value) => Ok(value.clone()),
            other => err(
                "wrong-kind",
                format!(
                    "object `{owner}` references `{id}` as Constant, found {}",
                    other.kind_name()
                ),
            ),
        }
    }

    fn resolve_polynomial(&mut self, id: &str, owner: &str) -> Result<Polynomial, IrError> {
        let object = self.resolve(id)?;
        match object {
            ResolvedObject::Polynomial(poly) => Ok(poly.clone()),
            other => err(
                "wrong-kind",
                format!(
                    "object `{owner}` references `{id}` as Polynomial, found {}",
                    other.kind_name()
                ),
            ),
        }
    }
}

/// Summary of a successful validation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValidationSummary {
    pub object_count: usize,
    pub node_count: usize,
    pub root_count: usize,
    pub checked_nodes: usize,
    pub node_order: Vec<String>,
}

fn expect_kind(
    object: &ResolvedObject,
    expected: &str,
    node: &str,
    id: &str,
) -> Result<(), IrError> {
    if object.kind_name() == expected {
        Ok(())
    } else {
        err(
            "wrong-kind",
            format!(
                "node `{node}` expects `{id}` to be {expected}, found {}",
                object.kind_name()
            ),
        )
    }
}

fn validate_node_surface(
    node: &IrNode,
    resolved: &BTreeMap<String, ResolvedObject>,
) -> Result<(), IrError> {
    if !valid_identifier(&node.id) {
        return err("invalid-id", format!("invalid node id `{}`", node.id));
    }
    if node.deps.windows(2).any(|pair| pair[0] >= pair[1]) {
        return err(
            "non-canonical-dependencies",
            format!("node `{}` deps are not sorted/unique", node.id),
        );
    }
    for dep in &node.deps {
        if !valid_identifier(dep) {
            return err(
                "invalid-id",
                format!("node `{}` has invalid dependency id `{dep}`", node.id),
            );
        }
    }
    let conclusion = resolved.get(&node.conclusion).ok_or_else(|| {
        IrError::new(
            "unknown-object",
            format!(
                "node `{}` conclusion `{}` does not exist",
                node.id, node.conclusion
            ),
        )
    })?;
    if !matches!(conclusion, ResolvedObject::Statement(_)) {
        return err(
            "wrong-kind",
            format!(
                "node `{}` conclusion `{}` is not a statement",
                node.id, node.conclusion
            ),
        );
    }
    Ok(())
}

fn validate_premise_order(node: &IrNode, terms: &[WeightedPremise]) -> Result<(), IrError> {
    for (index, term) in terms.iter().enumerate() {
        if term.denominator.sign() <= 0 {
            return err(
                "non-positive-denominator",
                format!(
                    "node `{}` term {index} denominator must be positive",
                    node.id
                ),
            );
        }
        if term.denominator.is_zero() {
            return err(
                "zero-denominator",
                format!("node `{}` term {index} has zero denominator", node.id),
            );
        }
        if index > 0 && terms[index - 1].premise >= term.premise {
            return err(
                "non-canonical-terms",
                format!("node `{}` terms are not sorted/unique", node.id),
            );
        }
    }
    Ok(())
}

fn linear_form_sum_terms(
    resolved: &BTreeMap<String, ResolvedObject>,
    terms: &[WeightedPremise],
    node: &str,
) -> Result<LinearForm, IrError> {
    let mut common = one();
    for (index, term) in terms.iter().enumerate() {
        if term.denominator.sign() <= 0 {
            return err(
                "non-positive-denominator",
                format!("node `{node}` term {index} denominator must be positive"),
            );
        }
        common = common.mul(&term.denominator);
    }
    let mut total = LinearForm::zero();
    for term in terms {
        let premise = resolved.get(&term.premise).ok_or_else(|| {
            IrError::new(
                "unknown-object",
                format!("node `{node}` premise `{}` does not exist", term.premise),
            )
        })?;
        let ResolvedObject::Statement(IrStatement::Equation(form)) = premise else {
            return err(
                "wrong-kind",
                format!(
                    "node `{node}` expects premise `{}` to be Equation, found {}",
                    term.premise,
                    premise.kind_name()
                ),
            );
        };
        let scale = common
            .div_rem_floor(&term.denominator)
            .0
            .mul(&term.numerator);
        total = total.add(&form.scale(&scale));
    }
    Ok(total)
}

fn check_linear_combination(
    node: &IrNode,
    terms: &[WeightedPremise],
    resolved: &BTreeMap<String, ResolvedObject>,
) -> Result<(), IrError> {
    validate_premise_order(node, terms)?;
    let expected = resolved.get(&node.conclusion).unwrap();
    let ResolvedObject::Statement(IrStatement::Equation(conclusion_form)) = expected else {
        return err(
            "wrong-kind",
            format!("node `{}` expects Equation conclusion", node.id),
        );
    };
    if terms.is_empty() {
        if conclusion_form.is_zero() {
            return Ok(());
        }
        return err(
            "consequence-mismatch",
            format!("node `{}` has no premises but nonzero conclusion", node.id),
        );
    }
    let total = linear_form_sum_terms(resolved, terms, &node.id)?;
    let mut common = one();
    for term in terms {
        common = common.mul(&term.denominator);
    }
    if total != conclusion_form.scale(&common) {
        return err(
            "consequence-mismatch",
            format!(
                "node `{}` linear combination does not equal conclusion",
                node.id
            ),
        );
    }
    Ok(())
}

fn check_inequality_combination(
    node: &IrNode,
    terms: &[WeightedPremise],
    resolved: &BTreeMap<String, ResolvedObject>,
    conclusion_form: &LinearForm,
    conclusion_strict: bool,
    premises_from_nodes: Option<&BTreeMap<String, IrStatement>>,
) -> Result<(), IrError> {
    validate_premise_order(node, terms)?;
    if terms.is_empty() {
        if conclusion_form.variables().is_empty() {
            let acceptable = if conclusion_strict {
                conclusion_form.constant.sign() < 0
            } else {
                conclusion_form.constant.sign() <= 0
            };
            if acceptable {
                return Ok(());
            }
        }
        return err(
            "consequence-mismatch",
            format!(
                "node `{}` has no premises and its inequality is not a true ground fact",
                node.id
            ),
        );
    }
    let mut common = one();
    for term in terms {
        common = common.mul(&term.denominator);
    }
    let mut total = LinearForm::zero();
    let mut has_strict = false;
    for (index, term) in terms.iter().enumerate() {
        if term.denominator.sign() <= 0 {
            return err(
                "non-positive-denominator",
                format!(
                    "node `{}` term {index} denominator must be positive",
                    node.id
                ),
            );
        }
        let statement: IrStatement = if let Some(node_statements) = premises_from_nodes {
            node_statements.get(&term.premise).cloned().ok_or_else(|| {
                IrError::new(
                    "unknown-node",
                    format!(
                        "node `{}` premise node `{}` does not exist",
                        node.id, term.premise
                    ),
                )
            })?
        } else {
            let premise = resolved.get(&term.premise).ok_or_else(|| {
                IrError::new(
                    "unknown-object",
                    format!(
                        "node `{}` premise `{}` does not exist",
                        node.id, term.premise
                    ),
                )
            })?;
            match premise {
                ResolvedObject::Statement(statement) => statement.clone(),
                other => {
                    return err(
                        "wrong-kind",
                        format!(
                            "node `{}` expects statement premise `{}`, found {}",
                            node.id,
                            term.premise,
                            other.kind_name()
                        ),
                    )
                }
            }
        };
        let scale = if term.numerator.is_zero() {
            one()
        } else {
            common.div_rem_floor(&term.denominator).0
        };
        match statement {
            IrStatement::Equation(form) => {
                total = total.add(&form.scale(&scale.mul(&term.numerator)));
            }
            IrStatement::Inequality { form, strict } => {
                if term.numerator.sign() < 0 {
                    return err(
                        "negative-inequality-multiplier",
                        format!(
                            "node `{}` multiplies inequality `{}` by negative coefficient",
                            node.id, term.premise
                        ),
                    );
                }
                total = total.add(&form.scale(&scale.mul(&term.numerator)));
                if strict && term.numerator.sign() > 0 {
                    has_strict = true;
                }
            }
            other => {
                return err(
                    "wrong-kind",
                    format!(
                        "node `{}` inequality premise `{}` has kind {}",
                        node.id,
                        term.premise,
                        other.kind_name()
                    ),
                );
            }
        }
    }
    if total != conclusion_form.scale(&common) {
        return err(
            "consequence-mismatch",
            format!(
                "node `{}` inequality combination does not equal conclusion",
                node.id
            ),
        );
    }
    if conclusion_strict && !has_strict {
        return err(
            "consequence-mismatch",
            format!(
                "node `{}` has a strict conclusion but no strict premise with positive weight",
                node.id
            ),
        );
    }
    Ok(())
}

fn check_congruence_node(
    node: &IrNode,
    terms: &[WeightedPremise],
    resolved: &BTreeMap<String, ResolvedObject>,
) -> Result<(), IrError> {
    validate_premise_order(node, terms)?;
    let conclusion = resolved.get(&node.conclusion).unwrap();
    let ResolvedObject::Statement(IrStatement::Congruence { lhs, rhs, modulus }) = conclusion
    else {
        return err(
            "wrong-kind",
            format!("node `{}` expects Congruence conclusion", node.id),
        );
    };
    if modulus.sign() <= 0 {
        return err(
            "precondition-failed",
            format!("node `{}` modulus must be positive", node.id),
        );
    }
    let mut residual = lhs.sub(rhs);
    for (index, term) in terms.iter().enumerate() {
        if !term.denominator.is_one() {
            return err(
                "non-integer-coefficient",
                format!(
                    "node `{}` congruence term {index} denominator must be 1",
                    node.id
                ),
            );
        }
        let premise = resolved.get(&term.premise).ok_or_else(|| {
            IrError::new(
                "unknown-object",
                format!(
                    "node `{}` premise `{}` does not exist",
                    node.id, term.premise
                ),
            )
        })?;
        let ResolvedObject::Statement(statement) = premise else {
            return err(
                "wrong-kind",
                format!(
                    "node `{}` expects statement premise `{}`, found {}",
                    node.id,
                    term.premise,
                    premise.kind_name()
                ),
            );
        };
        let (premise_residual, premise_modulus) = match statement {
            IrStatement::Equation(form) => (form.clone(), None),
            IrStatement::Congruence {
                lhs,
                rhs,
                modulus: premise_modulus,
            } => (lhs.sub(rhs), Some(premise_modulus.clone())),
            other => {
                return err(
                    "wrong-kind",
                    format!(
                        "node `{}` congruence premise `{}` has kind {}",
                        node.id,
                        term.premise,
                        other.kind_name()
                    ),
                )
            }
        };
        if let Some(premise_modulus) = premise_modulus {
            if premise_modulus.sign() <= 0 || premise_modulus.floor_mod(modulus).is_zero() == false
            {
                return err(
                    "precondition-failed",
                    format!(
                        "node `{}` premise `{}` modulus {premise_modulus} is not a multiple of {modulus}",
                        node.id, term.premise
                    ),
                );
            }
        }
        residual = residual.sub(&premise_residual.scale(&term.numerator));
    }
    let mut forms = residual
        .terms
        .values()
        .chain(std::iter::once(&residual.constant));
    for coefficient in &mut forms {
        if !coefficient.floor_mod(modulus).is_zero() {
            return err(
                "consequence-mismatch",
                format!(
                    "node `{}` congruence residual is not divisible by modulus {modulus}",
                    node.id
                ),
            );
        }
    }
    Ok(())
}

fn check_product_identity(
    node: &IrNode,
    resolved: &BTreeMap<String, ResolvedObject>,
) -> Result<(), IrError> {
    let NodeData::ProductIdentity {
        left,
        right,
        addend,
    } = &node.data
    else {
        unreachable!()
    };
    let conclusion = resolved.get(&node.conclusion).unwrap();
    let ResolvedObject::Statement(IrStatement::ProductEquation(expected_poly)) = conclusion else {
        return err(
            "wrong-kind",
            format!("node `{}` expects ProductEquation conclusion", node.id),
        );
    };
    let left_resolved = resolved.get(left).ok_or_else(|| {
        IrError::new(
            "unknown-object",
            format!("node `{}` left `{left}` unknown", node.id),
        )
    })?;
    expect_kind(left_resolved, "LinearForm", &node.id, left)?;
    let ResolvedObject::LinearForm(left_form) = left_resolved else {
        unreachable!()
    };
    let right_resolved = resolved.get(right).ok_or_else(|| {
        IrError::new(
            "unknown-object",
            format!("node `{}` right `{right}` unknown", node.id),
        )
    })?;
    expect_kind(right_resolved, "LinearForm", &node.id, right)?;
    let ResolvedObject::LinearForm(right_form) = right_resolved else {
        unreachable!()
    };
    let addend_resolved = resolved.get(addend).ok_or_else(|| {
        IrError::new(
            "unknown-object",
            format!("node `{}` addend `{addend}` unknown", node.id),
        )
    })?;
    expect_kind(addend_resolved, "Polynomial", &node.id, addend)?;
    let ResolvedObject::Polynomial(addend_poly) = addend_resolved else {
        unreachable!()
    };
    let product = Polynomial::from_linear(left_form)
        .mul(&Polynomial::from_linear(right_form))
        .add(addend_poly);
    if product != *expected_poly {
        return err(
            "consequence-mismatch",
            format!(
                "node `{}` product identity does not equal conclusion",
                node.id
            ),
        );
    }
    Ok(())
}

fn check_range_preservation(
    node: &IrNode,
    resolved: &BTreeMap<String, ResolvedObject>,
) -> Result<(), IrError> {
    let NodeData::RangePreservation { ranges } = &node.data else {
        unreachable!()
    };
    if ranges.windows(2).any(|pair| pair[0] >= pair[1]) {
        return err(
            "non-canonical-ranges",
            format!("node `{}` ranges are not sorted/unique", node.id),
        );
    }
    let conclusion = resolved.get(&node.conclusion).unwrap();
    let ResolvedObject::Statement(IrStatement::Range {
        form,
        lower,
        upper,
        strict_upper,
    }) = conclusion
    else {
        return err(
            "wrong-kind",
            format!("node `{}` expects Range conclusion", node.id),
        );
    };
    let mut variable_ranges: BTreeMap<String, (BigInt, BigInt)> = BTreeMap::new();
    for range_id in ranges {
        let range = resolved.get(range_id).ok_or_else(|| {
            IrError::new(
                "unknown-object",
                format!("node `{}` range `{range_id}` unknown", node.id),
            )
        })?;
        let ResolvedObject::Statement(IrStatement::VarRange {
            variable,
            lower,
            upper,
            strict_upper,
        }) = range
        else {
            return err(
                "wrong-kind",
                format!("node `{}` range `{range_id}` is not a VarRange", node.id),
            );
        };
        if variable_ranges.contains_key(variable) {
            return err(
                "duplicate-range-variable",
                format!("node `{}` repeats variable range for `{variable}`", node.id),
            );
        }
        let effective_upper = if *strict_upper {
            upper.sub(&one())
        } else {
            upper.clone()
        };
        if lower > &effective_upper {
            return err(
                "precondition-failed",
                format!(
                    "node `{}` range `{range_id}` for `{variable}` is empty",
                    node.id
                ),
            );
        }
        variable_ranges.insert(variable.clone(), (lower.clone(), effective_upper));
    }
    let form_vars = form.variables();
    for var in &form_vars {
        if !variable_ranges.contains_key(var) {
            return err(
                "missing-range",
                format!(
                    "node `{}` conclusion form variable `{var}` has no range",
                    node.id
                ),
            );
        }
    }
    for var in variable_ranges.keys() {
        if !form_vars.contains(var) {
            return err(
                "unused-range",
                format!(
                    "node `{}` range variable `{var}` is not used by conclusion form",
                    node.id
                ),
            );
        }
    }
    let mut minimum = form.constant.clone();
    let mut maximum = form.constant.clone();
    for (var, coefficient) in &form.terms {
        let (var_lower, var_upper) = variable_ranges.get(var).unwrap();
        if coefficient.sign() >= 0 {
            minimum = minimum.add(&coefficient.mul(var_lower));
            maximum = maximum.add(&coefficient.mul(var_upper));
        } else {
            minimum = minimum.add(&coefficient.mul(var_upper));
            maximum = maximum.add(&coefficient.mul(var_lower));
        }
    }
    if lower > &minimum {
        return err(
            "consequence-mismatch",
            format!(
                "node `{}` conclusion lower {lower} exceeds computed minimum {minimum}",
                node.id
            ),
        );
    }
    let upper_ok = if *strict_upper {
        maximum < *upper
    } else {
        maximum <= *upper
    };
    if !upper_ok {
        return err(
            "consequence-mismatch",
            format!(
                "node `{}` computed maximum {maximum} is not within conclusion upper {upper}",
                node.id
            ),
        );
    }
    Ok(())
}

fn check_quotient_bound(
    node: &IrNode,
    resolved: &BTreeMap<String, ResolvedObject>,
) -> Result<(), IrError> {
    let NodeData::QuotientBound {
        dividend,
        divisor,
        quotient,
        remainder,
        quotient_lower,
        quotient_upper,
        remainder_lower,
        remainder_upper,
        remainder_strict_upper,
        exact_floor,
    } = &node.data
    else {
        unreachable!()
    };
    let constant = |id: &str, role: &str| -> Result<BigInt, IrError> {
        let resolved = resolved.get(id).ok_or_else(|| {
            IrError::new(
                "unknown-object",
                format!("node `{}` {role} `{id}` unknown", node.id),
            )
        })?;
        expect_kind(&resolved, "Constant", &node.id, id)?;
        let ResolvedObject::Constant(value) = resolved else {
            unreachable!()
        };
        Ok(value.clone())
    };
    let x = constant(dividend, "dividend")?;
    let p = constant(divisor, "divisor")?;
    let q = constant(quotient, "quotient")?;
    let r = constant(remainder, "remainder")?;
    let q_lower = constant(quotient_lower, "quotient_lower")?;
    let q_upper = constant(quotient_upper, "quotient_upper")?;
    let r_lower = constant(remainder_lower, "remainder_lower")?;
    let r_upper = constant(remainder_upper, "remainder_upper")?;
    let conclusion = resolved.get(&node.conclusion).unwrap();
    let ResolvedObject::Statement(IrStatement::QuotientBound {
        dividend: c_dividend,
        divisor: c_divisor,
        quotient: c_quotient,
        remainder: c_remainder,
        quotient_lower: c_q_lower,
        quotient_upper: c_q_upper,
        remainder_lower: c_r_lower,
        remainder_upper: c_r_upper,
        remainder_strict_upper: c_strict,
        exact_floor: c_exact,
    }) = conclusion
    else {
        return err(
            "wrong-kind",
            format!("node `{}` expects QuotientBound conclusion", node.id),
        );
    };
    if x != *c_dividend
        || p != *c_divisor
        || q != *c_quotient
        || r != *c_remainder
        || q_lower != *c_q_lower
        || q_upper != *c_q_upper
        || r_lower != *c_r_lower
        || r_upper != *c_r_upper
        || *remainder_strict_upper != *c_strict
        || *exact_floor != *c_exact
    {
        return err(
            "consequence-mismatch",
            format!(
                "node `{}` data does not match the QuotientBound conclusion object",
                node.id
            ),
        );
    }
    if p.sign() <= 0 {
        return err(
            "precondition-failed",
            format!("node `{}` divisor must be positive", node.id),
        );
    }
    if q_lower > q_upper || r_lower > r_upper {
        return err(
            "precondition-failed",
            format!("node `{}` has an inverted bound interval", node.id),
        );
    }
    let reconstructed = q.mul(&p).add(&r);
    if reconstructed != x {
        return err(
            "consequence-mismatch",
            format!("node `{}` x != q*p + r", node.id),
        );
    }
    if q < q_lower || q > q_upper {
        return err(
            "consequence-mismatch",
            format!(
                "node `{}` quotient {q} is outside [{q_lower}, {q_upper}]",
                node.id
            ),
        );
    }
    let remainder_ok = if *remainder_strict_upper {
        r >= r_lower && r < r_upper
    } else {
        r >= r_lower && r <= r_upper
    };
    if !remainder_ok {
        return err(
            "consequence-mismatch",
            format!(
                "node `{}` remainder {r} is outside its declared interval",
                node.id
            ),
        );
    }
    if *exact_floor {
        let (expected_q, expected_r) = floor_division(&x, &p)
            .map_err(|error| IrError::new("precondition-failed", error.to_string()))?;
        if expected_q != q || expected_r != r {
            return err(
                "consequence-mismatch",
                format!(
                    "node `{}` does not match exact floor division (expected q={expected_q}, r={expected_r})",
                    node.id
                ),
            );
        }
    }
    Ok(())
}

fn free_variables_statement(statement: &IrStatement) -> BTreeSet<String> {
    statement.free_variables()
}

fn substitute_statement(
    statement: &IrStatement,
    mapping: &BTreeMap<String, LinearForm>,
) -> Result<IrStatement, IrError> {
    let subst_form = |form: &LinearForm| -> Result<LinearForm, IrError> {
        let mut total = LinearForm::constant(form.constant.clone());
        for (var, coefficient) in &form.terms {
            let Some(value) = mapping.get(var) else {
                return err(
                    "missing-substitution",
                    format!("substitution missing variable `{var}`"),
                );
            };
            total = total.add(&value.scale(coefficient));
        }
        Ok(total)
    };
    match statement {
        IrStatement::Equation(form) => Ok(IrStatement::Equation(subst_form(form)?)),
        IrStatement::Inequality { form, strict } => Ok(IrStatement::Inequality {
            form: subst_form(form)?,
            strict: *strict,
        }),
        IrStatement::Congruence { lhs, rhs, modulus } => Ok(IrStatement::Congruence {
            lhs: subst_form(lhs)?,
            rhs: subst_form(rhs)?,
            modulus: modulus.clone(),
        }),
        IrStatement::Range {
            form,
            lower,
            upper,
            strict_upper,
        } => Ok(IrStatement::Range {
            form: subst_form(form)?,
            lower: lower.clone(),
            upper: upper.clone(),
            strict_upper: *strict_upper,
        }),
        IrStatement::VarRange {
            variable,
            lower,
            upper,
            strict_upper,
        } => {
            let Some(value) = mapping.get(variable) else {
                return err(
                    "missing-substitution",
                    format!("substitution missing range variable `{variable}`"),
                );
            };
            if value.constant.sign() != 0
                || value.terms.len() != 1
                || value.terms.values().next() != Some(&one())
            {
                return err(
                    "unsupported-substitution",
                    format!("range variable `{variable}` must map to a single variable"),
                );
            }
            let new_variable = value.terms.keys().next().unwrap().clone();
            Ok(IrStatement::VarRange {
                variable: new_variable,
                lower: lower.clone(),
                upper: upper.clone(),
                strict_upper: *strict_upper,
            })
        }
        IrStatement::ProductEquation(poly) => {
            let poly_mapping: BTreeMap<String, Polynomial> = mapping
                .iter()
                .map(|(var, form)| (var.clone(), Polynomial::from_linear(form)))
                .collect();
            Ok(IrStatement::ProductEquation(
                poly.substitute(&poly_mapping)?,
            ))
        }
        IrStatement::QuotientBound {
            dividend,
            divisor,
            quotient,
            remainder,
            quotient_lower,
            quotient_upper,
            remainder_lower,
            remainder_upper,
            remainder_strict_upper,
            exact_floor,
        } => Ok(IrStatement::QuotientBound {
            dividend: dividend.clone(),
            divisor: divisor.clone(),
            quotient: quotient.clone(),
            remainder: remainder.clone(),
            quotient_lower: quotient_lower.clone(),
            quotient_upper: quotient_upper.clone(),
            remainder_lower: remainder_lower.clone(),
            remainder_upper: remainder_upper.clone(),
            remainder_strict_upper: *remainder_strict_upper,
            exact_floor: *exact_floor,
        }),
    }
}

fn check_instantiation(
    node: &IrNode,
    resolved: &BTreeMap<String, ResolvedObject>,
    node_conclusions: &BTreeMap<String, IrStatement>,
) -> Result<(), IrError> {
    let NodeData::Instantiation {
        template,
        substitution,
    } = &node.data
    else {
        unreachable!()
    };

    for (index, entry) in substitution.iter().enumerate() {
        if !valid_identifier(&entry.variable) || entry.variable.chars().any(|ch| ch.is_whitespace())
        {
            return err(
                "invalid-variable",
                format!("node `{}` substitution {index} invalid variable", node.id),
            );
        }
        if index > 0 && substitution[index - 1].variable >= entry.variable {
            return err(
                "non-canonical-substitution",
                format!("node `{}` substitution is not sorted/unique", node.id),
            );
        }
    }
    let Some(template_statement) = node_conclusions.get(template) else {
        return err(
            "unknown-node",
            format!(
                "node `{}` template `{template}` is not a dependency node",
                node.id
            ),
        );
    };
    let mut mapping = BTreeMap::new();
    for entry in substitution {
        let value = resolved.get(&entry.value).ok_or_else(|| {
            IrError::new(
                "unknown-object",
                format!(
                    "node `{}` substitution value `{}` unknown",
                    node.id, entry.value
                ),
            )
        })?;
        let form = match value {
            ResolvedObject::Constant(value) => LinearForm::constant(value.clone()),
            ResolvedObject::Variable(name) => LinearForm::variable(name),
            ResolvedObject::LinearForm(form) => form.clone(),
            other => {
                return err(
                    "wrong-kind",
                    format!(
                        "node `{}` substitution value `{}` is {}, expected Constant/Variable/LinearForm",
                        node.id,
                        entry.value,
                        other.kind_name()
                    ),
                )
            }
        };
        if mapping.insert(entry.variable.clone(), form).is_some() {
            return err(
                "duplicate-substitution",
                format!(
                    "node `{}` repeats substitution `{}`",
                    node.id, entry.variable
                ),
            );
        }
    }
    let free = free_variables_statement(template_statement);
    let mapped: BTreeSet<String> = mapping.keys().cloned().collect();
    if free != mapped {
        return err(
            "substitution-mismatch",
            format!(
                "node `{}` substitution keys {:?} do not equal template variables {:?}",
                node.id, mapped, free
            ),
        );
    }
    let instantiated = substitute_statement(template_statement, &mapping)?;
    let conclusion = resolved.get(&node.conclusion).unwrap();
    let ResolvedObject::Statement(conclusion_statement) = conclusion else {
        unreachable!()
    };
    if instantiated != *conclusion_statement {
        return err(
            "consequence-mismatch",
            format!(
                "node `{}` instantiated template statement does not equal conclusion",
                node.id
            ),
        );
    }
    Ok(())
}

fn check_composition(
    node: &IrNode,
    terms: &[WeightedPremise],
    resolved: &BTreeMap<String, ResolvedObject>,
    node_conclusions: &BTreeMap<String, IrStatement>,
) -> Result<(), IrError> {
    validate_premise_order(node, terms)?;
    if terms.is_empty() {
        return err(
            "precondition-failed",
            format!("node `{}` composition has no premise nodes", node.id),
        );
    }
    let conclusion = resolved.get(&node.conclusion).unwrap();
    let ResolvedObject::Statement(conclusion_statement) = conclusion else {
        unreachable!()
    };
    match conclusion_statement {
        IrStatement::Equation(conclusion_form) => {
            let mut common = one();
            for term in terms {
                common = common.mul(&term.denominator);
            }
            let mut total = LinearForm::zero();
            for term in terms {
                let Some(statement) = node_conclusions.get(&term.premise) else {
                    return err(
                        "unknown-node",
                        format!("node `{}` premise `{}` unknown", node.id, term.premise),
                    );
                };
                let IrStatement::Equation(form) = statement else {
                    return err(
                        "wrong-kind",
                        format!(
                            "node `{}` expects equation premise node `{}`",
                            node.id, term.premise
                        ),
                    );
                };
                let scale = common
                    .div_rem_floor(&term.denominator)
                    .0
                    .mul(&term.numerator);
                total = total.add(&form.scale(&scale));
            }
            if total != conclusion_form.scale(&common) {
                return err(
                    "consequence-mismatch",
                    format!("node `{}` composition does not equal conclusion", node.id),
                );
            }
        }
        IrStatement::Inequality {
            form: conclusion_form,
            strict,
        } => {
            check_inequality_combination(
                node,
                terms,
                resolved,
                conclusion_form,
                *strict,
                Some(node_conclusions),
            )?;
        }
        _ => {
            return err(
                "wrong-kind",
                format!(
                    "node `{}` composition conclusion must be Equation or Inequality",
                    node.id
                ),
            )
        }
    }
    Ok(())
}

fn validate_node(
    node: &IrNode,
    resolved: &BTreeMap<String, ResolvedObject>,
    node_conclusions: &BTreeMap<String, IrStatement>,
) -> Result<(), IrError> {
    match &node.data {
        NodeData::LinearCombination { terms } => check_linear_combination(node, terms, resolved),
        NodeData::Inequality { terms } => {
            let conclusion = resolved.get(&node.conclusion).unwrap();
            let ResolvedObject::Statement(IrStatement::Inequality { form, strict }) = conclusion
            else {
                return err(
                    "wrong-kind",
                    format!("node `{}` expects Inequality conclusion", node.id),
                );
            };
            check_inequality_combination(node, terms, resolved, form, *strict, None)
        }
        NodeData::QuotientBound { .. } => check_quotient_bound(node, resolved),
        NodeData::Congruence { terms } => check_congruence_node(node, terms, resolved),
        NodeData::ProductIdentity { .. } => check_product_identity(node, resolved),
        NodeData::RangePreservation { .. } => check_range_preservation(node, resolved),
        NodeData::Instantiation { .. } => check_instantiation(node, resolved, node_conclusions),
        NodeData::Composition { terms } => {
            check_composition(node, terms, resolved, node_conclusions)
        }
    }
}

/// Validate every object reference, node consequence, applicability condition
/// and the dependency closure (missing dependencies, extra dependencies and
/// cycles are refused fail-closed).
pub fn validate_document(doc: &IrDocument) -> Result<ValidationSummary, IrError> {
    if doc.nodes.is_empty() {
        return err("empty-document", "certificate IR has no nodes");
    }
    for (id, object) in &doc.objects {
        if !valid_identifier(id) {
            return err("invalid-id", format!("invalid object id `{id}`"));
        }
        match object {
            IrObject::LinearForm(form) => form.validate()?,
            IrObject::Polynomial(poly) => poly.validate()?,
            IrObject::Variable(name) => {
                if name.is_empty() || name.chars().any(|ch| ch.is_whitespace()) {
                    return err(
                        "invalid-variable",
                        format!("object `{id}` invalid variable"),
                    );
                }
            }
            _ => {}
        }
    }
    let mut resolver = Resolver::new(&doc.objects);
    resolver.resolve_all()?;
    let resolved = resolver.resolved;

    for (id, node) in &doc.nodes {
        if *id != node.id {
            return err(
                "node-key-mismatch",
                format!("node map key `{id}` differs from node id `{}`", node.id),
            );
        }
        validate_node_surface(node, &resolved)?;
    }

    // Declared dependency closure and referenced-node agreement.
    for node in doc.nodes.values() {
        let mut referenced = node_referenced_node_ids(node);
        referenced.sort();
        referenced.dedup();
        for dep in &node.deps {
            if dep == &node.id {
                return err(
                    "self-dependency",
                    format!("node `{}` depends on itself", node.id),
                );
            }
            if !doc.nodes.contains_key(dep) {
                return err(
                    "missing-dependency",
                    format!("node `{}` missing dependency `{dep}`", node.id),
                );
            }
        }
        for dep in &referenced {
            if !doc.nodes.contains_key(dep) {
                return err(
                    "unknown-node",
                    format!("node `{}` references unknown node `{dep}`", node.id),
                );
            }
            if !node.deps.contains(dep) {
                return err(
                    "missing-dependency",
                    format!(
                        "node `{}` references node `{dep}` not declared in deps",
                        node.id
                    ),
                );
            }
        }
        for dep in &node.deps {
            if !referenced.contains(dep) {
                return err(
                    "unused-dependency",
                    format!("node `{}` declares unused dependency `{dep}`", node.id),
                );
            }
        }
    }

    // Topological order (deterministic lexicographic Kahn).
    let mut indegree: BTreeMap<String, usize> = BTreeMap::new();
    let mut consumers: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for (id, node) in &doc.nodes {
        indegree.insert(id.clone(), node.deps.len());
        for dep in &node.deps {
            consumers.entry(dep.clone()).or_default().push(id.clone());
        }
    }
    let mut ready: BTreeSet<String> = indegree
        .iter()
        .filter_map(|(id, degree)| if *degree == 0 { Some(id.clone()) } else { None })
        .collect();
    let mut order = Vec::with_capacity(doc.nodes.len());
    while let Some(id) = ready.iter().next().cloned() {
        ready.remove(&id);
        order.push(id.clone());
        if let Some(list) = consumers.get(&id) {
            for consumer in list {
                let degree = indegree.get_mut(consumer).unwrap();
                *degree -= 1;
                if *degree == 0 {
                    ready.insert(consumer.clone());
                }
            }
        }
    }
    if order.len() != doc.nodes.len() {
        let mut remaining: Vec<String> = doc
            .nodes
            .keys()
            .filter(|id| !order.contains(id))
            .cloned()
            .collect();
        remaining.sort();
        return err(
            "cycle",
            format!("dependency cycle among nodes: {}", remaining.join(", ")),
        );
    }

    // Check roots.
    let roots = doc.roots.clone();
    if roots.windows(2).any(|pair| pair[0] >= pair[1]) {
        return err("non-canonical-roots", "roots are not sorted/unique");
    }
    for root in &roots {
        if !doc.nodes.contains_key(root) {
            return err("unknown-node", format!("root `{root}` is not a node"));
        }
    }

    // Check node consequences in topological order.
    let mut node_conclusions: BTreeMap<String, IrStatement> = BTreeMap::new();
    for id in &order {
        let node = doc.nodes.get(id).unwrap();
        // Every referenced object must exist and have the required kind; the
        // object-specific checks below resolve each reference explicitly.
        for ref_id in node_object_refs(node) {
            if !resolved.contains_key(&ref_id) {
                return err(
                    "unknown-object",
                    format!("node `{id}` references unknown object `{ref_id}`"),
                );
            }
        }
        validate_node(node, &resolved, &node_conclusions)?;
        let ResolvedObject::Statement(statement) = resolved.get(&node.conclusion).unwrap() else {
            unreachable!()
        };
        node_conclusions.insert(id.clone(), statement.clone());
    }
    if roots.is_empty() {
        // An empty root list is allowed for validation; callers that replay
        // treat all nodes as roots.
    }
    Ok(ValidationSummary {
        object_count: doc.objects.len(),
        node_count: doc.nodes.len(),
        root_count: roots.len(),
        checked_nodes: order.len(),
        node_order: order,
    })
}

// ---------------------------------------------------------------------------
// Structural sharing measurement
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SharingMeasurement {
    pub unique_objects: usize,
    pub unique_nodes: usize,
    pub reachable_objects: usize,
    pub reachable_nodes: usize,
    pub dependency_edges: usize,
    pub compact_bytes: usize,
    pub expanded_bytes: usize,
    pub expanded_node_occurrences: usize,
    pub expanded_object_occurrences: usize,
    pub sharing_ratio_ppm: u64,
}

fn reachable_from_roots(
    doc: &IrDocument,
    roots: &[String],
) -> Result<(BTreeSet<String>, BTreeSet<String>), IrError> {
    let roots: Vec<String> = if roots.is_empty() {
        doc.nodes.keys().cloned().collect()
    } else {
        roots.to_vec()
    };
    let mut nodes = BTreeSet::new();
    let mut objects = BTreeSet::new();
    let mut queue: VecDeque<String> = VecDeque::new();
    for root in roots {
        if !doc.nodes.contains_key(&root) {
            return err("unknown-node", format!("root `{root}` is not a node"));
        }
        if nodes.insert(root.clone()) {
            queue.push_back(root);
        }
    }
    while let Some(node_id) = queue.pop_front() {
        let node = doc.nodes.get(&node_id).unwrap();
        for dep in &node.deps {
            if !doc.nodes.contains_key(dep) {
                return err(
                    "missing-dependency",
                    format!("node `{node_id}` missing dependency `{dep}`"),
                );
            }
            if nodes.insert(dep.clone()) {
                queue.push_back(dep.clone());
            }
        }
        let mut refs = node_object_refs(node);
        // Objects referenced by dependency conclusions are needed for checks.
        let mut stack = Vec::new();
        for ref_id in &refs {
            stack.push(ref_id.clone());
        }
        while let Some(object_id) = stack.pop() {
            if !doc.objects.contains_key(&object_id) {
                return err(
                    "unknown-object",
                    format!("node `{node_id}` references unknown object `{object_id}`"),
                );
            }
            if !objects.insert(object_id.clone()) {
                // Even when already seen, still ensure its transitive refs are
                // present in the reachable set only once.
                continue;
            }
            let mut nested = Vec::new();
            add_object_refs(&doc.objects.get(&object_id).unwrap(), &mut nested);
            for nested_id in nested {
                stack.push(nested_id);
            }
        }
        refs.clear();
    }
    Ok((nodes, objects))
}

fn expand_object_json(
    doc: &IrDocument,
    id: &str,
    object_occurrences: &mut usize,
) -> Result<Json, IrError> {
    *object_occurrences += 1;
    let object = doc
        .objects
        .get(id)
        .ok_or_else(|| IrError::new("unknown-object", format!("expanded unknown object `{id}`")))?;
    let payload = match object {
        IrObject::Constant(value) => Json::object([("value", Json::Str(value.to_string()))]),
        IrObject::Variable(name) => Json::object([("name", Json::Str(name.clone()))]),
        IrObject::LinearForm(form) => form.to_json(),
        IrObject::Polynomial(poly) => poly.to_json(),
        IrObject::Equation { form } => {
            Json::object([("form", expand_object_json(doc, form, object_occurrences)?)])
        }
        IrObject::Inequality { form, strict } => Json::object([
            ("form", expand_object_json(doc, form, object_occurrences)?),
            ("strict", Json::Bool(*strict)),
        ]),
        IrObject::Congruence { lhs, rhs, modulus } => Json::object([
            ("lhs", expand_object_json(doc, lhs, object_occurrences)?),
            ("rhs", expand_object_json(doc, rhs, object_occurrences)?),
            (
                "modulus",
                expand_object_json(doc, modulus, object_occurrences)?,
            ),
        ]),
        IrObject::ProductEquation { poly } => {
            Json::object([("poly", expand_object_json(doc, poly, object_occurrences)?)])
        }
        IrObject::Range {
            form,
            lower,
            upper,
            strict_upper,
        } => Json::object([
            ("form", expand_object_json(doc, form, object_occurrences)?),
            ("lower", expand_object_json(doc, lower, object_occurrences)?),
            ("upper", expand_object_json(doc, upper, object_occurrences)?),
            ("strict_upper", Json::Bool(*strict_upper)),
        ]),
        IrObject::VarRange {
            variable,
            lower,
            upper,
            strict_upper,
        } => Json::object([
            ("variable", Json::Str(variable.clone())),
            ("lower", expand_object_json(doc, lower, object_occurrences)?),
            ("upper", expand_object_json(doc, upper, object_occurrences)?),
            ("strict_upper", Json::Bool(*strict_upper)),
        ]),
        IrObject::QuotientBound {
            dividend,
            divisor,
            quotient,
            remainder,
            quotient_lower,
            quotient_upper,
            remainder_lower,
            remainder_upper,
            remainder_strict_upper,
            exact_floor,
        } => Json::object([
            (
                "dividend",
                expand_object_json(doc, dividend, object_occurrences)?,
            ),
            (
                "divisor",
                expand_object_json(doc, divisor, object_occurrences)?,
            ),
            (
                "quotient",
                expand_object_json(doc, quotient, object_occurrences)?,
            ),
            (
                "remainder",
                expand_object_json(doc, remainder, object_occurrences)?,
            ),
            (
                "quotient_lower",
                expand_object_json(doc, quotient_lower, object_occurrences)?,
            ),
            (
                "quotient_upper",
                expand_object_json(doc, quotient_upper, object_occurrences)?,
            ),
            (
                "remainder_lower",
                expand_object_json(doc, remainder_lower, object_occurrences)?,
            ),
            (
                "remainder_upper",
                expand_object_json(doc, remainder_upper, object_occurrences)?,
            ),
            (
                "remainder_strict_upper",
                Json::Bool(*remainder_strict_upper),
            ),
            ("exact_floor", Json::Bool(*exact_floor)),
        ]),
    };
    Ok(Json::object([
        ("id", Json::Str(id.to_string())),
        ("kind", Json::Str(object.kind_name().to_string())),
        ("payload", payload),
    ]))
}

fn expand_node_json(
    doc: &IrDocument,
    id: &str,
    object_occurrences: &mut usize,
    node_occurrences: &mut usize,
) -> Result<Json, IrError> {
    *node_occurrences += 1;
    let node = doc
        .nodes
        .get(id)
        .ok_or_else(|| IrError::new("unknown-node", format!("expanded unknown node `{id}`")))?;
    let mut pairs: Vec<(String, Json)> = Vec::new();
    pairs.push(("id".to_string(), Json::Str(id.to_string())));
    pairs.push(("kind".to_string(), Json::Str(node.kind.name().to_string())));
    pairs.push((
        "conclusion".to_string(),
        expand_object_json(doc, &node.conclusion, object_occurrences)?,
    ));
    match &node.data {
        NodeData::LinearCombination { terms }
        | NodeData::Inequality { terms }
        | NodeData::Congruence { terms } => {
            let mut expanded_terms = Vec::new();
            for term in terms {
                expanded_terms.push(Json::object([
                    (
                        "premise",
                        expand_object_json(doc, &term.premise, object_occurrences)?,
                    ),
                    ("numerator", Json::Str(term.numerator.to_string())),
                    ("denominator", Json::Str(term.denominator.to_string())),
                ]));
            }
            pairs.push(("terms".to_string(), Json::Arr(expanded_terms)));
        }
        NodeData::Composition { terms } => {
            let mut expanded_terms = Vec::new();
            for term in terms {
                expanded_terms.push(Json::object([
                    (
                        "premise",
                        expand_node_json(doc, &term.premise, object_occurrences, node_occurrences)?,
                    ),
                    ("numerator", Json::Str(term.numerator.to_string())),
                    ("denominator", Json::Str(term.denominator.to_string())),
                ]));
            }
            pairs.push(("terms".to_string(), Json::Arr(expanded_terms)));
        }
        NodeData::QuotientBound {
            dividend,
            divisor,
            quotient,
            remainder,
            quotient_lower,
            quotient_upper,
            remainder_lower,
            remainder_upper,
            remainder_strict_upper,
            exact_floor,
        } => {
            for (name, value) in [
                ("dividend", dividend),
                ("divisor", divisor),
                ("quotient", quotient),
                ("remainder", remainder),
                ("quotient_lower", quotient_lower),
                ("quotient_upper", quotient_upper),
                ("remainder_lower", remainder_lower),
                ("remainder_upper", remainder_upper),
            ] {
                pairs.push((
                    name.to_string(),
                    expand_object_json(doc, value, object_occurrences)?,
                ));
            }
            pairs.push((
                "remainder_strict_upper".to_string(),
                Json::Bool(*remainder_strict_upper),
            ));
            pairs.push(("exact_floor".to_string(), Json::Bool(*exact_floor)));
        }
        NodeData::ProductIdentity {
            left,
            right,
            addend,
        } => {
            pairs.push((
                "left".to_string(),
                expand_object_json(doc, left, object_occurrences)?,
            ));
            pairs.push((
                "right".to_string(),
                expand_object_json(doc, right, object_occurrences)?,
            ));
            pairs.push((
                "addend".to_string(),
                expand_object_json(doc, addend, object_occurrences)?,
            ));
        }
        NodeData::RangePreservation { ranges } => {
            let mut expanded = Vec::new();
            for range in ranges {
                expanded.push(expand_object_json(doc, range, object_occurrences)?);
            }
            pairs.push(("ranges".to_string(), Json::Arr(expanded)));
        }
        NodeData::Instantiation {
            template,
            substitution,
        } => {
            pairs.push((
                "template".to_string(),
                expand_node_json(doc, template, object_occurrences, node_occurrences)?,
            ));
            let mut expanded = Vec::new();
            for entry in substitution {
                expanded.push(Json::object([
                    ("variable", Json::Str(entry.variable.clone())),
                    (
                        "value",
                        expand_object_json(doc, &entry.value, object_occurrences)?,
                    ),
                ]));
            }
            pairs.push(("substitution".to_string(), Json::Arr(expanded)));
        }
    }
    Ok(Json::Obj(pairs.into_iter().collect()))
}

/// Measure structural sharing of the compact IR against fully expanded root
/// trees.  Byte counts are exact canonical JSON lengths under the declared
/// expansion model; they are not process RSS.
pub fn measure_sharing(doc: &IrDocument, roots: &[String]) -> Result<SharingMeasurement, IrError> {
    validate_document(doc)?;
    let (reachable_nodes, reachable_objects) = reachable_from_roots(doc, roots)?;
    let roots_vec: Vec<String> = if roots.is_empty() {
        doc.nodes.keys().cloned().collect()
    } else {
        roots.to_vec()
    };
    let mut compact_bytes = 0usize;
    for object_id in &reachable_objects {
        compact_bytes += doc.object_entry_bytes(object_id).unwrap_or(0);
    }
    for node_id in &reachable_nodes {
        compact_bytes += doc.node_entry_bytes(node_id).unwrap_or(0);
    }
    let mut expanded_bytes = 0usize;
    let mut expanded_node_occurrences = 0usize;
    let mut expanded_object_occurrences = 0usize;
    for root in &roots_vec {
        let mut objects = 0usize;
        let mut nodes = 0usize;
        let expanded = expand_node_json(doc, root, &mut objects, &mut nodes)?;
        expanded_bytes += json::encode(&expanded).len();
        expanded_node_occurrences += nodes;
        expanded_object_occurrences += objects;
    }
    let dependency_edges: usize = reachable_nodes
        .iter()
        .map(|id| doc.nodes.get(id).map(|node| node.deps.len()).unwrap_or(0))
        .sum();
    let sharing_ratio_ppm = if expanded_bytes == 0 {
        0
    } else {
        (expanded_bytes.saturating_sub(compact_bytes) as u64).saturating_mul(1_000_000)
            / expanded_bytes as u64
    };
    Ok(SharingMeasurement {
        unique_objects: doc.objects.len(),
        unique_nodes: doc.nodes.len(),
        reachable_objects: reachable_objects.len(),
        reachable_nodes: reachable_nodes.len(),
        dependency_edges,
        compact_bytes,
        expanded_bytes,
        expanded_node_occurrences,
        expanded_object_occurrences,
        sharing_ratio_ppm,
    })
}

// ---------------------------------------------------------------------------
// Dependency-closure and memory-aware execution hooks
// ---------------------------------------------------------------------------

/// All object and node identifiers in the dependency closure of roots.
pub fn dependency_closure(doc: &IrDocument, roots: &[String]) -> Result<Vec<String>, IrError> {
    let (nodes, objects) = reachable_from_roots(doc, roots)?;
    let mut all: Vec<String> = nodes.into_iter().chain(objects).collect();
    all.sort();
    Ok(all)
}

/// Nodes and objects transitively dependent on any changed identifier (forward
/// dependency invalidation hook).
pub fn dependent_closure(doc: &IrDocument, changed: &[String]) -> Result<Vec<String>, IrError> {
    let mut consumers: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for (node_id, node) in &doc.nodes {
        for dep in &node.deps {
            consumers
                .entry(dep.clone())
                .or_default()
                .insert(node_id.clone());
        }
        // Object references in node data and conclusion invalidate the node.
        let mut refs = node_object_refs(node);
        refs.sort();
        refs.dedup();
        for object_id in refs {
            consumers
                .entry(object_id)
                .or_default()
                .insert(node_id.clone());
        }
    }
    // Object->object forward references for statement forms/constants.
    for (object_id, object) in &doc.objects {
        let mut refs = Vec::new();
        add_object_refs(object, &mut refs);
        for ref_id in refs {
            consumers
                .entry(ref_id)
                .or_default()
                .insert(object_id.clone());
        }
    }
    let mut impacted = BTreeSet::new();
    let mut queue: VecDeque<String> = VecDeque::new();
    for item in changed {
        if !doc.nodes.contains_key(item) && !doc.objects.contains_key(item) {
            return err("unknown-id", format!("changed id `{item}` is unknown"));
        }
        queue.push_back(item.clone());
    }
    while let Some(item) = queue.pop_front() {
        if let Some(list) = consumers.get(&item) {
            for consumer in list {
                if impacted.insert(consumer.clone()) {
                    queue.push_back(consumer.clone());
                }
            }
        }
    }
    Ok(impacted.into_iter().collect())
}

/// Build a `memory_efficiency` dependency graph over the reachable objects and
/// nodes, with exact canonical-entry byte sizes.  Returns the graph and a
/// parallel list of vertex identifiers.
pub fn memory_efficiency_graph(
    doc: &IrDocument,
    roots: &[String],
) -> Result<(DepGraph, Vec<String>), IrError> {
    validate_document(doc)?;
    let (reachable_nodes, reachable_objects) = reachable_from_roots(doc, roots)?;
    let mut ids: Vec<String> = Vec::new();
    ids.extend(reachable_objects.iter().cloned());
    ids.extend(reachable_nodes.iter().cloned());
    ids.sort();
    let index_of: BTreeMap<String, usize> = ids
        .iter()
        .enumerate()
        .map(|(index, id)| (id.clone(), index))
        .collect();
    let mut nodes = Vec::with_capacity(ids.len());
    for id in &ids {
        let mut deps: Vec<usize> = Vec::new();
        let (size, refs) = if let Some(object) = doc.objects.get(id) {
            (doc.object_entry_bytes(id).unwrap_or(0) as u64, {
                let mut refs = Vec::new();
                add_object_refs(object, &mut refs);
                refs
            })
        } else {
            let node = doc.nodes.get(id).unwrap();
            let mut refs = node.deps.clone();
            refs.extend(node_object_refs(node));
            (doc.node_entry_bytes(id).unwrap_or(0) as u64, refs)
        };
        for ref_id in refs {
            if let Some(index) = index_of.get(&ref_id) {
                deps.push(*index);
            }
        }
        deps.sort_unstable();
        deps.dedup();
        nodes.push(DepNode { deps, size });
    }
    let outputs: Vec<usize> = if roots.is_empty() {
        reachable_nodes
            .iter()
            .filter_map(|id| index_of.get(id).copied())
            .collect()
    } else {
        let mut out = Vec::new();
        for root in roots {
            if let Some(index) = index_of.get(root) {
                out.push(*index);
            }
        }
        out
    };
    let graph = DepGraph::new(nodes, outputs)
        .map_err(|error| IrError::new("invalid-dependency-graph", error.message))?;
    Ok((graph, ids))
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IrMemoryPlan {
    pub graph_vertices: usize,
    pub vertex_ids: Vec<String>,
    pub schedule: SchedulePlan,
    pub ordered_ids: Vec<String>,
    pub liveness: LivenessReport,
}

/// Memory-aware execution hook using the existing T11.123 scheduler/liveness
/// machinery over the certificate IR graph.
pub fn memory_aware_plan(doc: &IrDocument, roots: &[String]) -> Result<IrMemoryPlan, IrError> {
    let (graph, ids) = memory_efficiency_graph(doc, roots)?;
    let schedule =
        schedule_order(&graph).map_err(|error| IrError::new("schedule-failed", error.message))?;
    let liveness = analyze_liveness(&graph, &schedule.order)
        .map_err(|error| IrError::new("liveness-failed", error.message))?;
    let ordered_ids = schedule
        .order
        .iter()
        .map(|index| ids[*index].clone())
        .collect();
    Ok(IrMemoryPlan {
        graph_vertices: graph.len(),
        vertex_ids: ids,
        schedule,
        ordered_ids,
        liveness,
    })
}

// ---------------------------------------------------------------------------
// Streaming replay with bounded live state (T11.125.5)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StreamingReplayReport {
    pub order: Vec<String>,
    pub reachable_nodes: usize,
    pub reachable_objects: usize,
    pub retained_bytes: usize,
    pub retained_nodes: usize,
    pub retained_objects: usize,
    pub peak_live_bytes: usize,
    pub peak_live_nodes: usize,
    pub peak_live_objects: usize,
    pub total_allocated_bytes: usize,
    pub reclamation_events: usize,
    pub final_retained_bytes: usize,
    pub peak_reduction_ppm: u64,
    pub live_bound: Option<usize>,
}

/// Replay and validate the certificate DAG in a topological streaming order,
/// retaining only live nodes and premises and releasing each after its last
/// use.  The optional `live_bound` refuses (fail-closed) if the peak live bytes
/// would exceed the declared bound.  This is a structural live-state model with
/// exact canonical-entry byte accounting, not process RSS.
pub fn streaming_replay(
    doc: &IrDocument,
    roots: &[String],
    live_bound: Option<usize>,
) -> Result<StreamingReplayReport, IrError> {
    validate_document(doc)?;
    let (reachable_nodes, reachable_objects) = reachable_from_roots(doc, roots)?;
    let mut resolver = Resolver::new(&doc.objects);
    resolver.resolve_all()?;
    let resolved_all = resolver.resolved;

    // Deterministic topological order restricted to reachable nodes.
    let mut indegree: BTreeMap<String, usize> = BTreeMap::new();
    let mut consumers: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for id in &reachable_nodes {
        let node = doc.nodes.get(id).unwrap();
        let deps: Vec<String> = node
            .deps
            .iter()
            .filter(|dep| reachable_nodes.contains(*dep))
            .cloned()
            .collect();
        indegree.insert(id.clone(), deps.len());
        for dep in deps {
            consumers.entry(dep).or_default().push(id.clone());
        }
    }
    let mut ready: BTreeSet<String> = indegree
        .iter()
        .filter_map(|(id, degree)| if *degree == 0 { Some(id.clone()) } else { None })
        .collect();
    let mut order = Vec::with_capacity(reachable_nodes.len());
    while let Some(id) = ready.iter().next().cloned() {
        ready.remove(&id);
        order.push(id.clone());
        if let Some(list) = consumers.get(&id) {
            for consumer in list {
                let degree = indegree.get_mut(consumer).unwrap();
                *degree -= 1;
                if *degree == 0 {
                    ready.insert(consumer.clone());
                }
            }
        }
    }
    if order.len() != reachable_nodes.len() {
        return err("cycle", "streaming replay found a dependency cycle");
    }
    let position: BTreeMap<String, usize> = order
        .iter()
        .enumerate()
        .map(|(index, id)| (id.clone(), index))
        .collect();
    let is_root = |id: &str| -> bool {
        if roots.is_empty() {
            true
        } else {
            roots.iter().any(|root| root == id)
        }
    };

    // Last use of each node: last consumer position, extended to the end for
    // roots.
    let mut node_last_use: BTreeMap<String, usize> =
        order.iter().map(|id| (id.clone(), position[id])).collect();
    for (consumer_id, node) in &doc.nodes {
        if !reachable_nodes.contains(consumer_id) {
            continue;
        }
        let consumer_pos = position[consumer_id];
        for dep in &node.deps {
            if let Some(last) = node_last_use.get_mut(dep) {
                if consumer_pos > *last {
                    *last = consumer_pos;
                }
            }
        }
    }
    let last_pos = order.len().saturating_sub(1);
    for id in &reachable_nodes {
        if is_root(id) {
            node_last_use.insert(id.clone(), last_pos);
        }
    }

    // Object uses per node: direct references plus dependency conclusions,
    // transitively closed through object references.
    let mut node_object_uses: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for id in &reachable_nodes {
        let node = doc.nodes.get(id).unwrap();
        let mut direct = node_object_refs(node);
        for dep in &node.deps {
            if let Some(dep_node) = doc.nodes.get(dep) {
                direct.push(dep_node.conclusion.clone());
            }
        }
        let mut uses = BTreeSet::new();
        let mut stack: Vec<String> = direct;
        while let Some(object_id) = stack.pop() {
            if !doc.objects.contains_key(&object_id) {
                continue;
            }
            if !uses.insert(object_id.clone()) {
                continue;
            }
            let mut refs = Vec::new();
            add_object_refs(doc.objects.get(&object_id).unwrap(), &mut refs);
            stack.extend(refs);
        }
        node_object_uses.insert(id.clone(), uses);
    }
    let mut object_last_use: BTreeMap<String, usize> = BTreeMap::new();
    for (step, id) in order.iter().enumerate() {
        if let Some(uses) = node_object_uses.get(id) {
            for object_id in uses {
                object_last_use
                    .entry(object_id.clone())
                    .and_modify(|last| *last = (*last).max(step))
                    .or_insert(step);
            }
        }
    }

    let retained_bytes: usize = reachable_objects
        .iter()
        .map(|id| doc.object_entry_bytes(id).unwrap_or(0))
        .sum::<usize>()
        + reachable_nodes
            .iter()
            .map(|id| doc.node_entry_bytes(id).unwrap_or(0))
            .sum::<usize>();
    let retained_objects = reachable_objects.len();
    let retained_nodes = reachable_nodes.len();

    let mut live_nodes: BTreeMap<String, usize> = BTreeMap::new();
    let mut live_objects: BTreeMap<String, usize> = BTreeMap::new();
    let mut live_bytes = 0usize;
    let mut peak_live_bytes = 0usize;
    let mut peak_live_nodes = 0usize;
    let mut peak_live_objects = 0usize;
    let mut total_allocated_bytes = 0usize;
    let mut reclamation_events = 0usize;
    let mut replayed_conclusions: BTreeMap<String, IrStatement> = BTreeMap::new();

    for (step, id) in order.iter().enumerate() {
        let node = doc.nodes.get(id).unwrap();
        for dep in &node.deps {
            if !live_nodes.contains_key(dep) {
                return err(
                    "replayed-premise-not-live",
                    format!("node `{id}` at step {step} reads dependency `{dep}` that is not live"),
                );
            }
        }
        // Load each referenced object premise on demand into the live map.
        if let Some(uses) = node_object_uses.get(id) {
            for object_id in uses {
                if live_objects.contains_key(object_id) {
                    continue;
                }
                if !resolved_all.contains_key(object_id) {
                    return err(
                        "unknown-object",
                        format!("node `{id}` references unknown object `{object_id}`"),
                    );
                }
                let size = doc.object_entry_bytes(object_id).unwrap_or(0);
                live_objects.insert(object_id.clone(), size);
                live_bytes += size;
                total_allocated_bytes += size;
            }
        }
        // Verify the node using only live objects and replayed dependency
        // conclusions.  `validate_node` resolves only references in the node;
        // the live-map check above is the bounded-state guard.
        let mut live_lookup: BTreeMap<String, ResolvedObject> = BTreeMap::new();
        for object_id in live_objects.keys() {
            if let Some(object) = resolved_all.get(object_id) {
                live_lookup.insert(object_id.clone(), object.clone());
            }
        }
        validate_node(node, &live_lookup, &replayed_conclusions)?;
        let conclusion = match resolved_all.get(&node.conclusion) {
            Some(ResolvedObject::Statement(statement)) => statement.clone(),
            _ => {
                return err(
                    "wrong-kind",
                    format!("node `{id}` conclusion is not a statement"),
                );
            }
        };
        replayed_conclusions.insert(id.clone(), conclusion);
        let size = doc.node_entry_bytes(id).unwrap_or(0);
        live_nodes.insert(id.clone(), size);
        live_bytes += size;
        total_allocated_bytes += size;
        if live_bytes > peak_live_bytes {
            peak_live_bytes = live_bytes;
            peak_live_nodes = live_nodes.len();
            peak_live_objects = live_objects.len();
        }
        if let Some(bound) = live_bound {
            if live_bytes > bound {
                return err(
                    "live-bound-exceeded",
                    format!("step {step}: live bytes {live_bytes} exceed declared bound {bound}"),
                );
            }
        }
        // Reclaim everything whose last use is this step.
        let node_release: Vec<String> = live_nodes
            .keys()
            .filter(|candidate| node_last_use.get(*candidate).copied() == Some(step))
            .cloned()
            .collect();
        for candidate in node_release {
            if let Some(size) = live_nodes.remove(&candidate) {
                live_bytes = live_bytes.saturating_sub(size);
                reclamation_events += 1;
            }
        }
        let object_release: Vec<String> = live_objects
            .keys()
            .filter(|candidate| object_last_use.get(*candidate).copied() == Some(step))
            .cloned()
            .collect();
        for candidate in object_release {
            if let Some(size) = live_objects.remove(&candidate) {
                live_bytes = live_bytes.saturating_sub(size);
                reclamation_events += 1;
            }
        }
        // Drop dependency conclusions whose node is no longer live.
        replayed_conclusions.retain(|candidate, _| live_nodes.contains_key(candidate));
    }
    let peak_reduction_ppm = if retained_bytes == 0 {
        0
    } else {
        (retained_bytes.saturating_sub(peak_live_bytes) as u64).saturating_mul(1_000_000)
            / retained_bytes as u64
    };
    Ok(StreamingReplayReport {
        order,
        reachable_nodes: retained_nodes,
        reachable_objects: retained_objects,
        retained_bytes,
        retained_nodes,
        retained_objects,
        peak_live_bytes,
        peak_live_nodes,
        peak_live_objects,
        total_allocated_bytes,
        reclamation_events,
        final_retained_bytes: live_bytes,
        peak_reduction_ppm,
        live_bound,
    })
}

// ---------------------------------------------------------------------------
// Demo / measurement fixture exercising every node type
// ---------------------------------------------------------------------------

/// Build a validated demo document that exercises all eight node variants,
/// shared objects/nodes and finite bounds for streaming replay.
pub fn build_demo_document() -> Result<IrDocument, IrError> {
    let mut doc = IrDocument::new();
    // Constants.
    for (id, value) in [
        ("o_c0", 0),
        ("o_c1", 1),
        ("o_c2", 2),
        ("o_c3", 3),
        ("o_c5", 5),
        ("o_c10", 10),
        ("o_c15", 15),
        ("o_c17", 17),
        ("o_c159", 159),
        ("o_c2703", 2703),
    ] {
        doc.add_object(id, IrObject::Constant(bi(value)))?;
    }
    // Linear forms.
    let form = |constant: i64, terms: &[(&str, i64)]| -> LinearForm {
        let mut map = BTreeMap::new();
        for (var, coeff) in terms {
            map.insert((*var).to_string(), bi(*coeff));
        }
        LinearForm::new(bi(constant), map)
    };
    let forms = [
        ("o_f_eq_xy", form(0, &[("x", 1), ("y", -1)])),
        ("o_f_eq_y2", form(-2, &[("y", 1)])),
        ("o_f_eq_x2", form(-2, &[("x", 1)])),
        ("o_f_eq_xy4", form(-4, &[("x", 1), ("y", 1)])),
        ("o_f_u", form(0, &[("u", 1)])),
        ("o_f_u2", form(-2, &[("u", 1)])),
        ("o_f_y_le_3", form(-3, &[("y", 1)])),
        ("o_f_x_le_3", form(-3, &[("x", 1)])),
        ("o_f_x", form(0, &[("x", 1)])),
        ("o_f_y", form(0, &[("y", 1)])),
        ("o_f_cong_lhs", form(5, &[("x", 3)])),
        ("o_f_cong_rhs", form(5, &[("y", 3)])),
        ("o_f_prod_left", form(1, &[("x", 1)])),
        ("o_f_prod_right", form(1, &[("y", 1)])),
        ("o_f_range_sum", form(0, &[("x", 1), ("y", 1)])),
    ];
    for (id, form) in forms {
        doc.add_object(id, IrObject::LinearForm(form))?;
    }
    // Polynomial objects.
    doc.add_object("o_p_zero", IrObject::Polynomial(Polynomial::zero()))?;
    let mut product_terms = BTreeMap::new();
    product_terms.insert(vec![("x".to_string(), 1)], bi(1));
    product_terms.insert(vec![("y".to_string(), 1)], bi(1));
    product_terms.insert(vec![("x".to_string(), 1), ("y".to_string(), 1)], bi(1));
    doc.add_object(
        "o_p_prod",
        IrObject::Polynomial(Polynomial {
            constant: bi(1),
            terms: product_terms,
        }),
    )?;
    // Statements.
    let statements = [
        (
            "o_s_eq_xy",
            IrObject::Equation {
                form: "o_f_eq_xy".to_string(),
            },
        ),
        (
            "o_s_eq_y2",
            IrObject::Equation {
                form: "o_f_eq_y2".to_string(),
            },
        ),
        (
            "o_s_eq_x2",
            IrObject::Equation {
                form: "o_f_eq_x2".to_string(),
            },
        ),
        (
            "o_s_eq_xy4",
            IrObject::Equation {
                form: "o_f_eq_xy4".to_string(),
            },
        ),
        (
            "o_s_eq_u2",
            IrObject::Equation {
                form: "o_f_u2".to_string(),
            },
        ),
        (
            "o_s_ineq_y3",
            IrObject::Inequality {
                form: "o_f_y_le_3".to_string(),
                strict: false,
            },
        ),
        (
            "o_s_ineq_x3",
            IrObject::Inequality {
                form: "o_f_x_le_3".to_string(),
                strict: false,
            },
        ),
        (
            "o_s_cong_xy",
            IrObject::Congruence {
                lhs: "o_f_x".to_string(),
                rhs: "o_f_y".to_string(),
                modulus: "o_c2".to_string(),
            },
        ),
        (
            "o_s_cong_target",
            IrObject::Congruence {
                lhs: "o_f_cong_lhs".to_string(),
                rhs: "o_f_cong_rhs".to_string(),
                modulus: "o_c2".to_string(),
            },
        ),
        (
            "o_s_prod_eq",
            IrObject::ProductEquation {
                poly: "o_p_prod".to_string(),
            },
        ),
        (
            "o_s_range_x",
            IrObject::VarRange {
                variable: "x".to_string(),
                lower: "o_c0".to_string(),
                upper: "o_c10".to_string(),
                strict_upper: false,
            },
        ),
        (
            "o_s_range_y",
            IrObject::VarRange {
                variable: "y".to_string(),
                lower: "o_c0".to_string(),
                upper: "o_c5".to_string(),
                strict_upper: false,
            },
        ),
        (
            "o_s_range_sum",
            IrObject::Range {
                form: "o_f_range_sum".to_string(),
                lower: "o_c0".to_string(),
                upper: "o_c15".to_string(),
                strict_upper: false,
            },
        ),
        (
            "o_s_quot",
            IrObject::QuotientBound {
                dividend: "o_c2703".to_string(),
                divisor: "o_c17".to_string(),
                quotient: "o_c159".to_string(),
                remainder: "o_c0".to_string(),
                quotient_lower: "o_c159".to_string(),
                quotient_upper: "o_c159".to_string(),
                remainder_lower: "o_c0".to_string(),
                remainder_upper: "o_c17".to_string(),
                remainder_strict_upper: true,
                exact_floor: true,
            },
        ),
    ];
    for (id, statement) in statements {
        doc.add_object(id, statement)?;
    }
    // Nodes.
    doc.add_node(
        "n_lc0",
        vec![],
        "o_s_eq_x2",
        NodeData::LinearCombination {
            terms: vec![
                WeightedPremise::new("o_s_eq_xy", bi(1), bi(1)),
                WeightedPremise::new("o_s_eq_y2", bi(1), bi(1)),
            ],
        },
    )?;
    doc.add_node(
        "n_lc1",
        vec![],
        "o_s_eq_y2",
        NodeData::LinearCombination {
            terms: vec![WeightedPremise::new("o_s_eq_y2", bi(1), bi(1))],
        },
    )?;
    doc.add_node(
        "n_comp",
        vec!["n_lc0".to_string(), "n_lc1".to_string()],
        "o_s_eq_xy4",
        NodeData::Composition {
            terms: vec![
                WeightedPremise::new("n_lc0", bi(1), bi(1)),
                WeightedPremise::new("n_lc1", bi(1), bi(1)),
            ],
        },
    )?;
    doc.add_node(
        "n_inst",
        vec!["n_lc0".to_string()],
        "o_s_eq_u2",
        NodeData::Instantiation {
            template: "n_lc0".to_string(),
            substitution: vec![SubstitutionEntry::new("x", "o_f_u")],
        },
    )?;
    doc.add_node(
        "n_ineq",
        vec![],
        "o_s_ineq_x3",
        NodeData::Inequality {
            terms: vec![
                WeightedPremise::new("o_s_eq_xy", bi(1), bi(1)),
                WeightedPremise::new("o_s_ineq_y3", bi(1), bi(1)),
            ],
        },
    )?;
    doc.add_node(
        "n_quot",
        vec![],
        "o_s_quot",
        NodeData::QuotientBound {
            dividend: "o_c2703".to_string(),
            divisor: "o_c17".to_string(),
            quotient: "o_c159".to_string(),
            remainder: "o_c0".to_string(),
            quotient_lower: "o_c159".to_string(),
            quotient_upper: "o_c159".to_string(),
            remainder_lower: "o_c0".to_string(),
            remainder_upper: "o_c17".to_string(),
            remainder_strict_upper: true,
            exact_floor: true,
        },
    )?;
    doc.add_node(
        "n_cong",
        vec![],
        "o_s_cong_target",
        NodeData::Congruence {
            terms: vec![WeightedPremise::new("o_s_cong_xy", bi(3), bi(1))],
        },
    )?;
    doc.add_node(
        "n_prod",
        vec![],
        "o_s_prod_eq",
        NodeData::ProductIdentity {
            left: "o_f_prod_left".to_string(),
            right: "o_f_prod_right".to_string(),
            addend: "o_p_zero".to_string(),
        },
    )?;
    doc.add_node(
        "n_range",
        vec![],
        "o_s_range_sum",
        NodeData::RangePreservation {
            ranges: vec!["o_s_range_x".to_string(), "o_s_range_y".to_string()],
        },
    )?;
    doc.set_roots(vec![
        "n_comp".to_string(),
        "n_cong".to_string(),
        "n_ineq".to_string(),
        "n_inst".to_string(),
        "n_prod".to_string(),
        "n_quot".to_string(),
        "n_range".to_string(),
    ]);
    doc.nodes.get_mut("n_lc0").unwrap().normalize();
    doc.nodes.get_mut("n_lc1").unwrap().normalize();
    Ok(doc)
}

/// Build a fanout fixture with `copies` nodes that all reference the same
/// exact linear form/statement objects, used to measure structural sharing.
pub fn build_sharing_fixture(copies: usize) -> Result<IrDocument, IrError> {
    if copies == 0 {
        return err("empty-document", "sharing fixture needs at least one node");
    }
    let mut doc = IrDocument::new();
    doc.add_object("o_c2", IrObject::Constant(bi(2)))?;
    let mut terms = BTreeMap::new();
    terms.insert("x".to_string(), one());
    let form = LinearForm::new(bi(-2), terms);
    doc.add_object("o_f_x2", IrObject::LinearForm(form))?;
    doc.add_object(
        "o_s_x2",
        IrObject::Equation {
            form: "o_f_x2".to_string(),
        },
    )?;
    let mut roots = Vec::new();
    for index in 0..copies {
        let id = format!("n{index}");
        doc.add_node(
            id.clone(),
            vec![],
            "o_s_x2",
            NodeData::LinearCombination {
                terms: vec![WeightedPremise::new("o_s_x2", bi(1), bi(1))],
            },
        )?;
        roots.push(id);
    }
    doc.set_roots(roots);
    Ok(doc)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn demo_document_validates_and_round_trips() {
        let doc = build_demo_document().expect("demo");
        let summary = validate_document(&doc).expect("validate");
        assert_eq!(summary.checked_nodes, doc.nodes.len());
        let text = doc.canonical_json();
        let parsed = IrDocument::from_canonical_json(&text).expect("parse");
        assert_eq!(parsed.canonical_json(), text);
        let sharing = measure_sharing(&doc, &doc.roots).expect("sharing");
        assert!(sharing.expanded_bytes >= sharing.compact_bytes);
        let replay = streaming_replay(&doc, &doc.roots, None).expect("replay");
        assert_eq!(replay.reachable_nodes, doc.nodes.len());
    }
}

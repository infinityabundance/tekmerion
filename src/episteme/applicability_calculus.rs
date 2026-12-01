//! A checked calculus of *applicability*.
//!
//! This module makes "theorem `T` applies to subject `S`" a **derivation**, not a
//! caller-supplied boolean. It is research infrastructure: like the rest of
//! [`crate::episteme`] it is not on the native verdict path, and nothing here is
//! reachable from [`crate::native::check`] or may acquire authority over the
//! kernel, checker, evaluator, axiom policy or theorem statements.
//!
//! # The judgment
//!
//! [`check`] takes an [`Antecedent`] (an ordered list of [`Hypothesis`], each
//! carrying the source `file:line` it came from), a [`Subject`] (named exact
//! `u128` parameter bindings) and an optional set of [`Witnesses`], and returns a
//! [`Verdict`]:
//!
//! * [`Verdict::Applicable`] — **every** antecedent hypothesis was discharged by
//!   an exact, checked computation;
//! * [`Verdict::Inapplicable`] — at least one hypothesis was refuted by a
//!   *checked counter-witness*, and the refuted hypotheses are reported;
//! * [`Verdict::Unresolved`] — nothing was refuted, but some hypotheses could
//!   not be discharged (missing witness, opaque premise, arithmetic that would
//!   exceed the fragment);
//! * [`Verdict::Unsupported`] — the fragment cannot interpret the request.
//!
//! The distinction between the last three is the point: "I could not prove it"
//! ([`Verdict::Unresolved`]) is deliberately *not* the same as "it does not
//! apply" ([`Verdict::Inapplicable`]).
//!
//! # Soundness obligation
//!
//! `Applicable` may be returned **only** when every element of the antecedent
//! was discharged by an exact check. The function never consults a caller- or
//! environment-supplied truth value, a file, the clock, or any mutable global.
//! A [`Witness`] is an *untrusted proposal*: the checker verifies it and either
//! discharges the hypothesis or leaves it pending. A witness that merely asserts
//! "true" does not exist; there is no API by which a caller can mark a
//! hypothesis discharged.
//!
//! # The numerical fragment (and what it does not cover)
//!
//! Exact arithmetic is [`u128`]/[`i128`] only, with *checked* operations. Every
//! overflow, underflow, division or missing binding turns the affected
//! hypothesis into `Pending`, never into a wrong answer and never into a panic.
//!
//! Two hypotheses are deliberately *not* expanded:
//!
//! * [`HypothesisKind::Pow2Le`] (e.g. `q ≤ 2^n`) is discharged only by a
//!   [`Witness::Pow2Bound`] `m` proving `q < 2^m` **and** `m ≤ n`. `2^n` itself
//!   is never evaluated; for `n` near `2^29` it does not fit in `u128`.
//! * [`HypothesisKind::Prime`] is discharged only by a
//!   [`Witness::PrimeTrialDivision`] whose `bound == isqrt(q)` and which proves
//!   no `d` in `2..=bound` divides `q`, for `q ≤ 2^40`.
//!
//! [`HypothesisKind::Opaque`] *always* stays pending. This is the anti-vacuity
//! rule: family membership, `∀ message`, distributional and computational-model
//! premises are not represented by the fragment, so a theorem carrying one can
//! never be `Applicable`. An `Applicable` verdict is therefore always scoped to
//! the numeric fragment, and nothing in this module establishes a cryptographic
//! security conclusion.

use std::collections::BTreeMap;
use std::fmt;

use crate::episteme::applicability::{Applicability, Mechanism};
use crate::episteme::evidence::{field, json_object, string_field, SchemaError};
use crate::tools::json::Json;

// ---------------------------------------------------------------------------
// Exact expressions
// ---------------------------------------------------------------------------

/// An exact non-negative integer expression over a [`Subject`].
///
/// Evaluation is checked. `Sub` below zero is an underflow, not a wrap, and any
/// overflow makes the enclosing hypothesis pending.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Expr {
    /// A literal.
    Const(u128),
    /// A named binding in the subject.
    Var(String),
    /// `lhs + rhs`.
    Add(Box<Expr>, Box<Expr>),
    /// `lhs - rhs` (underflow if `rhs > lhs`).
    Sub(Box<Expr>, Box<Expr>),
    /// `lhs * rhs`.
    Mul(Box<Expr>, Box<Expr>),
    /// `2^exponent`. The exponent is evaluated exactly; the power is evaluated
    /// with [`u128::checked_pow`], so an exponent whose value does not fit in
    /// `u32`, or a power that does not fit in `u128`, is an overflow.
    Pow2(Box<Expr>),
}

impl Expr {
    /// A literal.
    pub fn konst(value: u128) -> Self {
        Expr::Const(value)
    }

    /// A variable reference.
    pub fn var(name: impl Into<String>) -> Self {
        Expr::Var(name.into())
    }

    /// `lhs + rhs`.
    pub fn plus(lhs: Expr, rhs: Expr) -> Self {
        Expr::Add(Box::new(lhs), Box::new(rhs))
    }

    /// `lhs - rhs`.
    pub fn minus(lhs: Expr, rhs: Expr) -> Self {
        Expr::Sub(Box::new(lhs), Box::new(rhs))
    }

    /// `lhs * rhs`.
    pub fn times(lhs: Expr, rhs: Expr) -> Self {
        Expr::Mul(Box::new(lhs), Box::new(rhs))
    }

    /// `2^exponent`.
    pub fn pow2(exponent: Expr) -> Self {
        Expr::Pow2(Box::new(exponent))
    }

    /// A readable rendering, e.g. `(13 * n)` or `2^29`.
    pub fn render(&self) -> String {
        match self {
            Expr::Const(value) => value.to_string(),
            Expr::Var(name) => name.clone(),
            Expr::Add(lhs, rhs) => format!("({} + {})", lhs.render(), rhs.render()),
            Expr::Sub(lhs, rhs) => format!("({} - {})", lhs.render(), rhs.render()),
            Expr::Mul(lhs, rhs) => format!("{} * {}", lhs.render(), rhs.render()),
            Expr::Pow2(exponent) => format!("2^{}", exponent.render()),
        }
    }

    /// Evaluate exactly and checked against a subject.
    fn eval(&self, subject: &Subject) -> Result<u128, EvalError> {
        match self {
            Expr::Const(value) => Ok(*value),
            Expr::Var(name) => subject
                .get(name)
                .ok_or_else(|| EvalError::Missing(name.clone())),
            Expr::Add(lhs, rhs) => {
                let lhs = lhs.eval(subject)?;
                let rhs = rhs.eval(subject)?;
                lhs.checked_add(rhs).ok_or(EvalError::Overflow)
            }
            Expr::Sub(lhs, rhs) => {
                let lhs = lhs.eval(subject)?;
                let rhs = rhs.eval(subject)?;
                lhs.checked_sub(rhs).ok_or(EvalError::Underflow)
            }
            Expr::Mul(lhs, rhs) => {
                let lhs = lhs.eval(subject)?;
                let rhs = rhs.eval(subject)?;
                lhs.checked_mul(rhs).ok_or(EvalError::Overflow)
            }
            Expr::Pow2(exponent) => {
                let exponent = exponent.eval(subject)?;
                let exponent = u32::try_from(exponent).map_err(|_| EvalError::Overflow)?;
                2u128.checked_pow(exponent).ok_or(EvalError::Overflow)
            }
        }
    }
}

/// Why an expression could not be evaluated exactly.
#[derive(Clone, Debug, PartialEq, Eq)]
enum EvalError {
    /// A variable had no binding in the subject.
    Missing(String),
    /// An addition, multiplication or power exceeded `u128`.
    Overflow,
    /// A subtraction went below zero.
    Underflow,
}

impl fmt::Display for EvalError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            EvalError::Missing(name) => write!(f, "no binding for variable {name:?}"),
            EvalError::Overflow => write!(f, "arithmetic overflow"),
            EvalError::Underflow => write!(f, "arithmetic underflow (subtraction below zero)"),
        }
    }
}

// ---------------------------------------------------------------------------
// Subject: the thing a theorem is applied to
// ---------------------------------------------------------------------------

/// Named exact parameter bindings, e.g. `n = 256`, `q = 3329`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Subject {
    bindings: BTreeMap<String, u128>,
}

impl Subject {
    /// An empty subject.
    pub fn new() -> Self {
        Self::default()
    }

    /// Bind a name (builder style).
    pub fn with_binding(mut self, name: impl Into<String>, value: u128) -> Self {
        self.bind(name, value);
        self
    }

    /// Bind a name in place.
    pub fn bind(&mut self, name: impl Into<String>, value: u128) {
        self.bindings.insert(name.into(), value);
    }

    /// Read a binding.
    pub fn get(&self, name: &str) -> Option<u128> {
        self.bindings.get(name).copied()
    }
}

// ---------------------------------------------------------------------------
// Hypotheses and their source
// ---------------------------------------------------------------------------

/// A source location, rendered as `file:line`.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SourceRef {
    /// The file the hypothesis was quoted from.
    pub file: String,
    /// The 1-based line number.
    pub line: u32,
}

impl SourceRef {
    /// Build a source reference.
    pub fn at(file: impl Into<String>, line: u32) -> Self {
        Self {
            file: file.into(),
            line,
        }
    }

    /// Parse the `file:line` wire form.
    pub fn parse(text: &str) -> Result<Self, SchemaError> {
        let (file, line) = text
            .rsplit_once(':')
            .ok_or_else(|| SchemaError::BadJson(format!("source {text:?} is not file:line")))?;
        let line = line
            .parse::<u32>()
            .map_err(|_| SchemaError::BadJson(format!("source line {line:?} is not a number")))?;
        Ok(Self {
            file: file.to_string(),
            line,
        })
    }
}

impl fmt::Display for SourceRef {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}:{}", self.file, self.line)
    }
}

/// A stable discriminant for a hypothesis kind, used in verdicts and JSON.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HypKind {
    /// `lhs ≥ rhs`
    Ge,
    /// `lhs ≤ rhs`
    Le,
    /// `lhs = rhs`
    Eq,
    /// `lhs ≠ rhs`
    Ne,
    /// `expr` is a power of two
    IsPowerOfTwo,
    /// `small ≤ 2^exp`
    Pow2Le,
    /// `expr` is prime
    Prime,
    /// A premise the fragment does not represent.
    Opaque,
}

impl HypKind {
    /// The wire spelling.
    pub fn as_str(self) -> &'static str {
        match self {
            HypKind::Ge => "ge",
            HypKind::Le => "le",
            HypKind::Eq => "eq",
            HypKind::Ne => "ne",
            HypKind::IsPowerOfTwo => "is_power_of_two",
            HypKind::Pow2Le => "pow2_le",
            HypKind::Prime => "prime",
            HypKind::Opaque => "opaque",
        }
    }

    /// Parse the wire spelling.
    pub fn parse(text: &str) -> Result<Self, SchemaError> {
        match text {
            "ge" => Ok(HypKind::Ge),
            "le" => Ok(HypKind::Le),
            "eq" => Ok(HypKind::Eq),
            "ne" => Ok(HypKind::Ne),
            "is_power_of_two" => Ok(HypKind::IsPowerOfTwo),
            "pow2_le" => Ok(HypKind::Pow2Le),
            "prime" => Ok(HypKind::Prime),
            "opaque" => Ok(HypKind::Opaque),
            other => Err(SchemaError::UnknownEnum {
                field: "hypothesis kind",
                value: other.to_string(),
            }),
        }
    }
}

/// The content of a hypothesis.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum HypothesisKind {
    /// `lhs ≥ rhs`.
    Ge {
        /// Left-hand side.
        lhs: Expr,
        /// Right-hand side.
        rhs: Expr,
    },
    /// `lhs ≤ rhs`.
    Le {
        /// Left-hand side.
        lhs: Expr,
        /// Right-hand side.
        rhs: Expr,
    },
    /// `lhs = rhs`.
    Eq {
        /// Left-hand side.
        lhs: Expr,
        /// Right-hand side.
        rhs: Expr,
    },
    /// `lhs ≠ rhs`.
    Ne {
        /// Left-hand side.
        lhs: Expr,
        /// Right-hand side.
        rhs: Expr,
    },
    /// `expr` is a power of two.
    IsPowerOfTwo {
        /// The expression being tested.
        expr: Expr,
    },
    /// `small ≤ 2^exp`. The power is never expanded; see [`Witness::Pow2Bound`].
    Pow2Le {
        /// The left-hand side.
        small: Expr,
        /// The exponent expression.
        exp: Expr,
    },
    /// `expr` is prime. Discharged only by [`Witness::PrimeTrialDivision`].
    Prime {
        /// The candidate.
        expr: Expr,
    },
    /// A premise the fragment does not represent. Always pending.
    Opaque {
        /// The quoted source text.
        quoted: String,
    },
}

impl HypothesisKind {
    /// The stable discriminant.
    pub fn class(&self) -> HypKind {
        match self {
            HypothesisKind::Ge { .. } => HypKind::Ge,
            HypothesisKind::Le { .. } => HypKind::Le,
            HypothesisKind::Eq { .. } => HypKind::Eq,
            HypothesisKind::Ne { .. } => HypKind::Ne,
            HypothesisKind::IsPowerOfTwo { .. } => HypKind::IsPowerOfTwo,
            HypothesisKind::Pow2Le { .. } => HypKind::Pow2Le,
            HypothesisKind::Prime { .. } => HypKind::Prime,
            HypothesisKind::Opaque { .. } => HypKind::Opaque,
        }
    }

    /// A readable rendering of the hypothesis.
    pub fn render(&self) -> String {
        match self {
            HypothesisKind::Ge { lhs, rhs } => format!("{} ≥ {}", lhs.render(), rhs.render()),
            HypothesisKind::Le { lhs, rhs } => format!("{} ≤ {}", lhs.render(), rhs.render()),
            HypothesisKind::Eq { lhs, rhs } => format!("{} = {}", lhs.render(), rhs.render()),
            HypothesisKind::Ne { lhs, rhs } => format!("{} ≠ {}", lhs.render(), rhs.render()),
            HypothesisKind::IsPowerOfTwo { expr } => {
                format!("{} is a power of two", expr.render())
            }
            HypothesisKind::Pow2Le { small, exp } => {
                format!("{} ≤ 2^{}", small.render(), exp.render())
            }
            HypothesisKind::Prime { expr } => format!("{} is prime", expr.render()),
            HypothesisKind::Opaque { quoted } => format!("opaque: {quoted}"),
        }
    }
}

/// A hypothesis together with the source line it was quoted from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Hypothesis {
    /// The content.
    pub kind: HypothesisKind,
    /// Where it came from.
    pub source: SourceRef,
}

impl Hypothesis {
    /// Pair a hypothesis kind with its source.
    pub fn new(kind: HypothesisKind, source: SourceRef) -> Self {
        Self { kind, source }
    }

    /// `lhs ≥ rhs`.
    pub fn ge(lhs: Expr, rhs: Expr, source: SourceRef) -> Self {
        Self::new(HypothesisKind::Ge { lhs, rhs }, source)
    }

    /// `lhs ≤ rhs`.
    pub fn le(lhs: Expr, rhs: Expr, source: SourceRef) -> Self {
        Self::new(HypothesisKind::Le { lhs, rhs }, source)
    }

    /// `lhs = rhs`.
    pub fn eq(lhs: Expr, rhs: Expr, source: SourceRef) -> Self {
        Self::new(HypothesisKind::Eq { lhs, rhs }, source)
    }

    /// `lhs ≠ rhs`.
    pub fn ne(lhs: Expr, rhs: Expr, source: SourceRef) -> Self {
        Self::new(HypothesisKind::Ne { lhs, rhs }, source)
    }

    /// `expr` is a power of two.
    pub fn is_power_of_two(expr: Expr, source: SourceRef) -> Self {
        Self::new(HypothesisKind::IsPowerOfTwo { expr }, source)
    }

    /// `small ≤ 2^exp`.
    pub fn pow2_le(small: Expr, exp: Expr, source: SourceRef) -> Self {
        Self::new(HypothesisKind::Pow2Le { small, exp }, source)
    }

    /// `expr` is prime.
    pub fn prime(expr: Expr, source: SourceRef) -> Self {
        Self::new(HypothesisKind::Prime { expr }, source)
    }

    /// A premise the fragment does not represent.
    pub fn opaque(quoted: impl Into<String>, source: SourceRef) -> Self {
        Self::new(
            HypothesisKind::Opaque {
                quoted: quoted.into(),
            },
            source,
        )
    }
}

// ---------------------------------------------------------------------------
// Antecedent
// ---------------------------------------------------------------------------

/// An ordered list of hypotheses that together state when a theorem applies.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Antecedent {
    label: String,
    hypotheses: Vec<Hypothesis>,
}

impl Antecedent {
    /// Build an antecedent. An empty list is refused: there is no vacuously
    /// applicable theorem here — an unconditional result must be represented
    /// explicitly by its actual (possibly opaque) premises.
    pub fn new(
        label: impl Into<String>,
        hypotheses: Vec<Hypothesis>,
    ) -> Result<Self, SchemaError> {
        let label = label.into();
        if label.trim().is_empty() {
            return Err(SchemaError::EmptyField("antecedent label"));
        }
        if hypotheses.is_empty() {
            return Err(SchemaError::EmptyPremises);
        }
        Ok(Self { label, hypotheses })
    }

    /// The label, e.g. `"P01.KeyRecovery.Numeric"`.
    pub fn label(&self) -> &str {
        &self.label
    }

    /// The hypotheses in source order.
    pub fn hypotheses(&self) -> &[Hypothesis] {
        &self.hypotheses
    }

    /// Consume the antecedent, yielding its hypotheses (for mutation controls).
    pub fn into_hypotheses(self) -> Vec<Hypothesis> {
        self.hypotheses
    }
}

// ---------------------------------------------------------------------------
// Witnesses (untrusted proposals the checker verifies)
// ---------------------------------------------------------------------------

/// A proposal that may discharge a hypothesis after verification.
///
/// A witness is not a truth value: the checker re-derives everything it needs.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Witness {
    /// For [`HypothesisKind::Pow2Le`]: `m` such that `small < 2^m` and
    /// `m ≤ exponent`. `m` must be at most 127 so `2^m` fits in `u128`.
    Pow2Bound {
        /// The proposed bit bound.
        m: u32,
    },
    /// For [`HypothesisKind::Prime`]: `bound` must equal `isqrt(q)`, and trial
    /// division through `bound` must find no divisor.
    PrimeTrialDivision {
        /// The proposed trial-division bound.
        bound: u64,
    },
}

/// Witnesses keyed by the index of the hypothesis they target.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Witnesses {
    by_index: BTreeMap<usize, Witness>,
}

impl Witnesses {
    /// No witnesses.
    pub fn none() -> Self {
        Self::default()
    }

    /// Attach a witness to the hypothesis at `index` (builder style).
    pub fn with(mut self, index: usize, witness: Witness) -> Self {
        self.by_index.insert(index, witness);
        self
    }

    fn get(&self, index: usize) -> Option<&Witness> {
        self.by_index.get(&index)
    }
}

// ---------------------------------------------------------------------------
// Verdicts
// ---------------------------------------------------------------------------

/// One hypothesis that was checked: either discharged or pending.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Check {
    /// The source line the hypothesis came from.
    pub source: SourceRef,
    /// The hypothesis kind.
    pub kind: HypKind,
    /// The rendered hypothesis.
    pub statement: String,
    /// The exact comparison performed (discharged) or the pending reason.
    pub detail: String,
}

impl Check {
    fn to_json(&self) -> Json {
        json_object(vec![
            ("source", Json::Str(self.source.to_string())),
            ("kind", Json::Str(self.kind.as_str().to_string())),
            ("statement", Json::Str(self.statement.clone())),
            ("detail", Json::Str(self.detail.clone())),
        ])
    }

    fn from_json(value: &Json) -> Result<Self, SchemaError> {
        Ok(Self {
            source: SourceRef::parse(&string_field(value, "source")?)?,
            kind: HypKind::parse(&string_field(value, "kind")?)?,
            statement: string_field(value, "statement")?,
            detail: string_field(value, "detail")?,
        })
    }
}

/// One hypothesis refuted by a checked counter-witness.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Violation {
    /// The source line the hypothesis came from.
    pub source: SourceRef,
    /// The hypothesis kind.
    pub kind: HypKind,
    /// The rendered hypothesis.
    pub statement: String,
    /// The exact comparison that failed.
    pub detail: String,
}

impl Violation {
    fn to_json(&self) -> Json {
        json_object(vec![
            ("source", Json::Str(self.source.to_string())),
            ("kind", Json::Str(self.kind.as_str().to_string())),
            ("statement", Json::Str(self.statement.clone())),
            ("detail", Json::Str(self.detail.clone())),
        ])
    }

    fn from_json(value: &Json) -> Result<Self, SchemaError> {
        Ok(Self {
            source: SourceRef::parse(&string_field(value, "source")?)?,
            kind: HypKind::parse(&string_field(value, "kind")?)?,
            statement: string_field(value, "statement")?,
            detail: string_field(value, "detail")?,
        })
    }
}

/// The result of applying an [`Antecedent`] to a [`Subject`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Verdict {
    /// Every antecedent hypothesis was discharged by an exact check.
    Applicable {
        /// The discharged hypotheses, in source order.
        discharged: Vec<Check>,
    },
    /// At least one hypothesis was refuted by a checked counter-witness.
    ///
    /// A single checked violation is sufficient; the refuted hypotheses are
    /// reported precisely rather than summarised.
    Inapplicable {
        /// The refuted hypotheses.
        violated: Vec<Violation>,
        /// The hypotheses that were nevertheless discharged.
        discharged: Vec<Check>,
    },
    /// Nothing was refuted, but some hypotheses could not be discharged.
    Unresolved {
        /// The hypotheses that remain pending, with reasons.
        pending: Vec<Check>,
        /// The hypotheses that were discharged.
        discharged: Vec<Check>,
    },
    /// The fragment cannot interpret the request.
    Unsupported {
        /// Why.
        reason: String,
    },
}

impl Verdict {
    /// Encode as a JSON object.
    pub fn to_json(&self) -> Json {
        match self {
            Verdict::Applicable { discharged } => json_object(vec![
                ("kind", Json::Str("Applicable".to_string())),
                ("discharged", check_array(discharged)),
            ]),
            Verdict::Inapplicable {
                violated,
                discharged,
            } => json_object(vec![
                ("kind", Json::Str("Inapplicable".to_string())),
                ("violated", violation_array(violated)),
                ("discharged", check_array(discharged)),
            ]),
            Verdict::Unresolved { pending, discharged } => json_object(vec![
                ("kind", Json::Str("Unresolved".to_string())),
                ("pending", check_array(pending)),
                ("discharged", check_array(discharged)),
            ]),
            Verdict::Unsupported { reason } => json_object(vec![
                ("kind", Json::Str("Unsupported".to_string())),
                ("reason", Json::Str(reason.clone())),
            ]),
        }
    }

    /// Decode from a JSON object.
    pub fn from_json(value: &Json) -> Result<Self, SchemaError> {
        match string_field(value, "kind")?.as_str() {
            "Applicable" => Ok(Verdict::Applicable {
                discharged: check_list(field(value, "discharged")?)?,
            }),
            "Inapplicable" => Ok(Verdict::Inapplicable {
                violated: violation_list(field(value, "violated")?)?,
                discharged: check_list(field(value, "discharged")?)?,
            }),
            "Unresolved" => Ok(Verdict::Unresolved {
                pending: check_list(field(value, "pending")?)?,
                discharged: check_list(field(value, "discharged")?)?,
            }),
            "Unsupported" => Ok(Verdict::Unsupported {
                reason: string_field(value, "reason")?,
            }),
            other => Err(SchemaError::UnknownEnum {
                field: "verdict kind",
                value: other.to_string(),
            }),
        }
    }
}

fn check_array(checks: &[Check]) -> Json {
    Json::Arr(checks.iter().map(Check::to_json).collect())
}

fn violation_array(violations: &[Violation]) -> Json {
    Json::Arr(violations.iter().map(Violation::to_json).collect())
}

fn check_list(value: &Json) -> Result<Vec<Check>, SchemaError> {
    value
        .as_array()
        .ok_or_else(|| SchemaError::BadJson("expected an array of checks".into()))?
        .iter()
        .map(Check::from_json)
        .collect()
}

fn violation_list(value: &Json) -> Result<Vec<Violation>, SchemaError> {
    value
        .as_array()
        .ok_or_else(|| SchemaError::BadJson("expected an array of violations".into()))?
        .iter()
        .map(Violation::from_json)
        .collect()
}

// ---------------------------------------------------------------------------
// The checker
// ---------------------------------------------------------------------------

enum HypOutcome {
    Discharged(String),
    Pending(String),
    Violated(String),
}

#[derive(Clone, Copy)]
enum CmpOp {
    Ge,
    Le,
    Eq,
    Ne,
}

impl CmpOp {
    fn symbol(self) -> &'static str {
        match self {
            CmpOp::Ge => "≥",
            CmpOp::Le => "≤",
            CmpOp::Eq => "=",
            CmpOp::Ne => "≠",
        }
    }

    fn holds(self, lhs: u128, rhs: u128) -> bool {
        match self {
            CmpOp::Ge => lhs >= rhs,
            CmpOp::Le => lhs <= rhs,
            CmpOp::Eq => lhs == rhs,
            CmpOp::Ne => lhs != rhs,
        }
    }
}

/// Check `antecedent` against `subject`, using the supplied witnesses.
///
/// This is the whole judgment. It reads no environment, file, clock or global:
/// its inputs are the antecedent, the subject and the witnesses, and its output
/// is derived only from exact checked arithmetic.
pub fn check(antecedent: &Antecedent, subject: &Subject, witnesses: &Witnesses) -> Verdict {
    let mut discharged = Vec::new();
    let mut pending = Vec::new();
    let mut violated = Vec::new();

    for (index, hypothesis) in antecedent.hypotheses().iter().enumerate() {
        let outcome = evaluate(hypothesis, subject, witnesses.get(index));
        let kind = hypothesis.kind.class();
        let statement = hypothesis.kind.render();
        match outcome {
            HypOutcome::Discharged(detail) => discharged.push(Check {
                source: hypothesis.source.clone(),
                kind,
                statement,
                detail,
            }),
            HypOutcome::Pending(detail) => pending.push(Check {
                source: hypothesis.source.clone(),
                kind,
                statement,
                detail,
            }),
            HypOutcome::Violated(detail) => violated.push(Violation {
                source: hypothesis.source.clone(),
                kind,
                statement,
                detail,
            }),
        }
    }

    // A checked counter-witness decides the judgment: one violation is enough.
    if !violated.is_empty() {
        Verdict::Inapplicable {
            violated,
            discharged,
        }
    } else if !pending.is_empty() {
        Verdict::Unresolved { pending, discharged }
    } else {
        // The antecedent is non-empty by construction and every hypothesis was
        // discharged. `Unsupported` here is only a defensive fallback.
        if discharged.is_empty() {
            Verdict::Unsupported {
                reason: "empty antecedent".to_string(),
            }
        } else {
            Verdict::Applicable { discharged }
        }
    }
}

fn evaluate(hypothesis: &Hypothesis, subject: &Subject, witness: Option<&Witness>) -> HypOutcome {
    match &hypothesis.kind {
        HypothesisKind::Ge { lhs, rhs } => compare(lhs, rhs, subject, CmpOp::Ge),
        HypothesisKind::Le { lhs, rhs } => compare(lhs, rhs, subject, CmpOp::Le),
        HypothesisKind::Eq { lhs, rhs } => compare(lhs, rhs, subject, CmpOp::Eq),
        HypothesisKind::Ne { lhs, rhs } => compare(lhs, rhs, subject, CmpOp::Ne),
        HypothesisKind::IsPowerOfTwo { expr } => match expr.eval(subject) {
            Ok(value) => {
                let holds = value != 0 && value.is_power_of_two();
                let detail = format!(
                    "{} = {}; is_power_of_two = {}",
                    expr.render(),
                    value,
                    holds
                );
                if holds {
                    HypOutcome::Discharged(detail)
                } else {
                    HypOutcome::Violated(detail)
                }
            }
            Err(error) => HypOutcome::Pending(format!(
                "cannot evaluate {}: {}",
                expr.render(),
                error
            )),
        },
        HypothesisKind::Pow2Le { small, exp } => check_pow2_le(small, exp, subject, witness),
        HypothesisKind::Prime { expr } => check_prime(expr, subject, witness),
        HypothesisKind::Opaque { quoted } => HypOutcome::Pending(format!(
            "opaque hypothesis cannot be discharged by this fragment: {quoted}"
        )),
    }
}

fn compare(lhs: &Expr, rhs: &Expr, subject: &Subject, op: CmpOp) -> HypOutcome {
    let lhs_value = match lhs.eval(subject) {
        Ok(value) => value,
        Err(error) => {
            return HypOutcome::Pending(format!(
                "cannot evaluate {}: {}",
                lhs.render(),
                error
            ))
        }
    };
    let rhs_value = match rhs.eval(subject) {
        Ok(value) => value,
        Err(error) => {
            return HypOutcome::Pending(format!(
                "cannot evaluate {}: {}",
                rhs.render(),
                error
            ))
        }
    };
    let holds = op.holds(lhs_value, rhs_value);
    let detail = format!(
        "{} = {}; {} = {}; {} {} {} is {}",
        lhs.render(),
        lhs_value,
        rhs.render(),
        rhs_value,
        lhs.render(),
        op.symbol(),
        rhs.render(),
        holds
    );
    if holds {
        HypOutcome::Discharged(detail)
    } else {
        HypOutcome::Violated(detail)
    }
}

/// `small ≤ 2^exp`, discharged only by a verified [`Witness::Pow2Bound`].
///
/// The power `2^exp` is **never** evaluated: `exp` is an exponent (for example
/// `n = 2^29`), and `2^exp` does not fit in `u128`. The witness proves the much
/// stronger `small < 2^m` with `m ≤ exp`, which implies `small ≤ 2^exp` by
/// monotonicity of the power. A failed or absent witness is *pending*, never a
/// violation: refusing to expand the power is not a refutation.
fn check_pow2_le(
    small: &Expr,
    exp: &Expr,
    subject: &Subject,
    witness: Option<&Witness>,
) -> HypOutcome {
    let small_value = match small.eval(subject) {
        Ok(value) => value,
        Err(error) => {
            return HypOutcome::Pending(format!(
                "cannot evaluate {}: {}",
                small.render(),
                error
            ))
        }
    };
    let exp_value = match exp.eval(subject) {
        Ok(value) => value,
        Err(error) => {
            return HypOutcome::Pending(format!(
                "cannot evaluate the exponent {}: {}",
                exp.render(),
                error
            ))
        }
    };
    let m = match witness {
        Some(Witness::Pow2Bound { m }) => *m,
        Some(_) => {
            return HypOutcome::Pending(
                "a Pow2Bound witness is required for a ≤ 2^exponent hypothesis".to_string(),
            )
        }
        None => {
            return HypOutcome::Pending(format!(
                "no Pow2Bound witness supplied; 2^{} is deliberately not evaluated",
                exp.render()
            ))
        }
    };
    if m > 127 {
        return HypOutcome::Pending(format!(
            "witness m = {m} exceeds 127, so 2^m does not fit in u128"
        ));
    }
    let bound = 1u128 << m;
    if small_value >= bound {
        return HypOutcome::Pending(format!(
            "witness m = {m}: {} = {small_value} is not < 2^{m} = {bound}",
            small.render()
        ));
    }
    if u128::from(m) > exp_value {
        return HypOutcome::Pending(format!(
            "witness m = {m} exceeds the exponent {} = {exp_value}",
            exp.render()
        ));
    }
    HypOutcome::Discharged(format!(
        "witness m = {m}: {} = {small_value} < 2^{m} = {bound} and {m} ≤ {} = {exp_value}",
        small.render(),
        exp.render()
    ))
}

/// `expr` is prime, discharged only by a verified [`Witness::PrimeTrialDivision`].
///
/// The witness must give `bound == isqrt(q)`; the checker then proves that no
/// `d` in `2..=bound` divides `q`. A divisor is a checked counter-witness (the
/// number is composite); anything the fragment cannot verify is pending.
fn check_prime(expr: &Expr, subject: &Subject, witness: Option<&Witness>) -> HypOutcome {
    const LIMIT: u128 = 1u128 << 40;
    let q = match expr.eval(subject) {
        Ok(value) => value,
        Err(error) => {
            return HypOutcome::Pending(format!(
                "cannot evaluate {}: {}",
                expr.render(),
                error
            ))
        }
    };
    if q > LIMIT {
        return HypOutcome::Pending(format!(
            "{} = {q} exceeds 2^40; the trial-division fragment does not cover it",
            expr.render()
        ));
    }
    let bound = match witness {
        Some(Witness::PrimeTrialDivision { bound }) => u128::from(*bound),
        Some(_) => {
            return HypOutcome::Pending(
                "a PrimeTrialDivision witness is required for a prime hypothesis".to_string(),
            )
        }
        None => {
            return HypOutcome::Pending(format!(
                "no PrimeTrialDivision witness supplied for {} = {q}",
                expr.render()
            ))
        }
    };
    if q < 2 {
        return HypOutcome::Violated(format!("{} = {q} is less than 2", expr.render()));
    }
    let root = isqrt(q);
    if bound != root {
        return HypOutcome::Pending(format!(
            "witness bound {bound} does not equal isqrt({q}) = {root}"
        ));
    }
    let mut divisor = 2u128;
    while divisor <= bound {
        if q % divisor == 0 {
            return HypOutcome::Violated(format!(
                "{} = {q} is divisible by {divisor}",
                expr.render()
            ));
        }
        divisor += 1;
    }
    HypOutcome::Discharged(format!(
        "{} = {q}: trial division through isqrt = {root} found no divisor",
        expr.render()
    ))
}

/// Exact integer square root by Newton iteration. No floating point.
fn isqrt(n: u128) -> u128 {
    if n < 2 {
        return n;
    }
    let mut x = n;
    let mut y = (x + 1) / 2;
    while y < x {
        x = y;
        y = (x + n / x) / 2;
    }
    x
}

// ---------------------------------------------------------------------------
// Flow into the existing Episteme surface
// ---------------------------------------------------------------------------

/// Express an antecedent's human-facing premises as an Episteme [`Mechanism`].
///
/// Opaque hypotheses become *limitations* stating explicitly that they are not
/// represented, so the trust boundary survives the translation. An empty
/// antecedent is an error, not a panic.
pub fn to_mechanism(antecedent: &Antecedent) -> Result<Mechanism, SchemaError> {
    if antecedent.hypotheses().is_empty() {
        return Err(SchemaError::EmptyPremises);
    }
    let mut premises = Vec::with_capacity(antecedent.hypotheses().len());
    let mut limitations = Vec::new();
    for hypothesis in antecedent.hypotheses() {
        premises.push(format!(
            "{} [{}]",
            hypothesis.kind.render(),
            hypothesis.source
        ));
        if let HypothesisKind::Opaque { quoted } = &hypothesis.kind {
            limitations.push(format!("UNREPRESENTED (opaque): {quoted}"));
        }
    }
    let applicability = Applicability::new(premises, limitations)?;
    Mechanism::new(antecedent.label().to_string(), applicability)
}

// ---------------------------------------------------------------------------
// The first case study: the P01 lattice-family antecedents
// ---------------------------------------------------------------------------

/// Antecedents transcribed from the verified primary source.
///
/// Every hypothesis carries the exact `file:line` it was quoted from:
/// `lattices/PaperDefs/P01/Cases.lean` at revision
/// `487d55985d80f85f6b749248c513ec43eae38336`.
///
/// The fragment can represent the **numeric** hypotheses. Family membership
/// (`p ∈ parameterSets`), the scheme-semantics conclusion and `∀ message` are
/// recorded as [`HypothesisKind::Opaque`] and can never be discharged.
pub mod p01 {
    use super::{
        Antecedent, Expr, Hypothesis, SourceRef,
    };

    /// The source file for every P01 antecedent.
    pub const SOURCE_FILE: &str = "lattices/PaperDefs/P01/Cases.lean";

    /// A source reference into the P01 file.
    pub fn source_at(line: u32) -> SourceRef {
        SourceRef::at(SOURCE_FILE, line)
    }

    fn n() -> Expr {
        Expr::var("n")
    }

    fn q() -> Expr {
        Expr::var("q")
    }

    fn pow2_const(exponent: u128) -> Expr {
        Expr::pow2(Expr::konst(exponent))
    }

    /// The five numeric hypotheses of the ML-KEM-like key-recovery family with
    /// an explicit `n ≥ 2^threshold` bound (source line 513).
    ///
    /// Source: `∀ n ≥ 2 ^ 29, n.isPowerOfTwo → ∀ q ∈ Set.Icc (13 * n) (2 ^ n), q.Prime →`.
    fn mlkem_key_recovery_numeric_at(threshold: u128) -> Vec<Hypothesis> {
        let source = source_at(513);
        vec![
            Hypothesis::ge(n(), pow2_const(threshold), source.clone()),
            Hypothesis::is_power_of_two(n(), source.clone()),
            Hypothesis::le(Expr::times(Expr::konst(13), n()), q(), source.clone()),
            Hypothesis::pow2_le(q(), n(), source.clone()),
            Hypothesis::prime(q(), source),
        ]
    }

    /// `P01.MLKEMLike.KeyRecovery.Numeric`: the five numeric hypotheses only.
    pub fn mlkem_key_recovery_numeric() -> Antecedent {
        Antecedent::new(
            "P01.MLKEMLike.KeyRecovery.Numeric",
            mlkem_key_recovery_numeric_at(29),
        )
        .expect("a five-hypothesis antecedent is non-empty")
    }

    /// `P01.MLKEMLike.KeyRecovery.Full`: the numeric hypotheses plus the opaque
    /// family-membership and scheme-semantics premises.
    pub fn mlkem_key_recovery_full() -> Antecedent {
        let mut hypotheses = mlkem_key_recovery_numeric_at(29);
        hypotheses.push(Hypothesis::opaque(
            "p ∈ parameterSets = [⟨2,3,2,10,4⟩, ⟨3,2,2,10,4⟩, ⟨4,2,2,11,5⟩]",
            source_at(512),
        ));
        hypotheses.push(Hypothesis::opaque(
            "program.SolvesAllInstancesButFraction (keyRecovery p n q) \
             (time := 2 ^ (c * log2(n)^2)) (fraction := 2 ^ (-(n : ℝ) / 2^17))",
            source_at(514),
        ));
        Antecedent::new("P01.MLKEMLike.KeyRecovery.Full", hypotheses)
            .expect("a seven-hypothesis antecedent is non-empty")
    }

    /// `P01.MLKEMLike.MessageRecovery.Numeric`: the numeric hypotheses of the
    /// ML-KEM-like message-recovery family (sources 525–526).
    pub fn mlkem_message_recovery_numeric() -> Antecedent {
        let core = source_at(525);
        let extra = source_at(526);
        let hypotheses = vec![
            Hypothesis::ge(n(), pow2_const(30), core.clone()),
            Hypothesis::is_power_of_two(n(), core.clone()),
            Hypothesis::le(Expr::times(Expr::konst(13), n()), q(), core.clone()),
            Hypothesis::pow2_le(q(), n(), core.clone()),
            Hypothesis::prime(q(), core),
            Hypothesis::le(Expr::var("uBits"), n(), extra.clone()),
            Hypothesis::le(
                Expr::times(Expr::pow2(Expr::var("du")), q()),
                Expr::times(Expr::konst(3329), Expr::pow2(Expr::var("uBits"))),
                extra,
            ),
        ];
        Antecedent::new("P01.MLKEMLike.MessageRecovery.Numeric", hypotheses)
            .expect("a seven-hypothesis antecedent is non-empty")
    }

    /// `P01.MLKEMLike.MessageRecovery.Full`: numeric plus the opaque
    /// family-membership and `∀ message` premises.
    pub fn mlkem_message_recovery_full() -> Antecedent {
        let mut hypotheses = mlkem_message_recovery_numeric().into_hypotheses();
        hypotheses.push(Hypothesis::opaque(
            "p ∈ parameterSets = [⟨2,3,2,10,4⟩, ⟨3,2,2,10,4⟩, ⟨4,2,2,11,5⟩]",
            source_at(524),
        ));
        hypotheses.push(Hypothesis::opaque(
            "∀ message; program.SolvesAllInstancesButFraction (messageRecovery p n q uBits message) \
             (time := 2 ^ (c * log2(n)^2)) (fraction := 2 ^ (-(n : ℝ) / 2^19))",
            source_at(526),
        ));
        Antecedent::new("P01.MLKEMLike.MessageRecovery.Full", hypotheses)
            .expect("a nine-hypothesis antecedent is non-empty")
    }

    /// The five numeric hypotheses of the ML-DSA-like key-recovery family
    /// (source line 542).
    ///
    /// Source: `∀ n ≥ 2 ^ 30, n.isPowerOfTwo → ∀ q ∈ Set.Icc (32736 * n) (2 ^ n), q.Prime →`.
    pub fn mldsa_key_recovery_numeric() -> Antecedent {
        let source = source_at(542);
        let hypotheses = vec![
            Hypothesis::ge(n(), pow2_const(30), source.clone()),
            Hypothesis::is_power_of_two(n(), source.clone()),
            Hypothesis::le(Expr::times(Expr::konst(32736), n()), q(), source.clone()),
            Hypothesis::pow2_le(q(), n(), source.clone()),
            Hypothesis::prime(q(), source),
        ];
        Antecedent::new("P01.MLDSALike.KeyRecovery.Numeric", hypotheses)
            .expect("a five-hypothesis antecedent is non-empty")
    }

    /// `P01.MLDSALike.KeyRecovery.Full`: numeric plus the opaque premises.
    pub fn mldsa_key_recovery_full() -> Antecedent {
        let mut hypotheses = mldsa_key_recovery_numeric().into_hypotheses();
        hypotheses.push(Hypothesis::opaque(
            "p ∈ parameterSets = [⟨4,4,2⟩, ⟨6,5,4⟩, ⟨8,7,2⟩]",
            source_at(541),
        ));
        hypotheses.push(Hypothesis::opaque(
            "program.SolvesAllInstancesButFraction (keyRecovery p n q) \
             (time := 2 ^ (c * log2(n)^2)) (fraction := 2 ^ (-(n : ℝ) / 2^15))",
            source_at(543),
        ));
        Antecedent::new("P01.MLDSALike.KeyRecovery.Full", hypotheses)
            .expect("a seven-hypothesis antecedent is non-empty")
    }
}

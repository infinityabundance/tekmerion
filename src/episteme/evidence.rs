//! Core typed-evidence vocabulary: identity, exact quantities, provenance,
//! accounting and a single observation.
//!
//! Everything in this file is inert data. Nothing here reads a file, runs a
//! command or decides whether a proof is valid.
//!
//! Two distinctions are enforced here rather than left to convention:
//!
//! * a count is a [`Quantity`], never an `f64`, so an inference count cannot be
//!   silently rounded. Ratios are exact rationals. Approximate values are a
//!   distinct variant and never coerce into an exact one;
//! * a [`DerivedMeasurement`](EvidenceKind::DerivedMeasurement) or
//!   [`Counterfactual`](EvidenceKind::Counterfactual) names the observations it
//!   was computed from in a typed [`Derivation`]. A free-text `basis:` clause is
//!   not provenance and is no longer accepted.

use std::collections::BTreeMap;
use std::fmt;
use std::str::FromStr;

use sha2::{Digest as _, Sha256};

use crate::tools::json::Json;

/// A schema violation. Refusing is the only corrective action this module takes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SchemaError {
    /// A required textual field was empty or whitespace only.
    EmptyField(&'static str),
    /// An observation did not name the receipt or origin it came from.
    EmptySource,
    /// A derived measurement or counterfactual carried no typed derivation.
    MissingDerivation { kind: EvidenceKind },
    /// A kind that is not derived carried a derivation.
    UnexpectedDerivation { kind: EvidenceKind },
    /// A derivation did not have the arity its operation requires.
    BadDerivation {
        /// The operation whose arity was violated.
        operation: &'static str,
        /// Human-readable detail.
        detail: String,
    },
    /// An experiment record carried no observations.
    EmptyObservationList,
    /// A negative verdict carried no evidence for the negative result.
    NegativeVerdictWithoutEvidence { verdict: &'static str },
    /// A record tried to supersede itself.
    SupersedesSelf(String),
    /// An artifact digest was not 64 lowercase/uppercase hex characters.
    BadDigest(String),
    /// A number was not finite.
    BadNumber(String),
    /// An exact quantity was malformed (zero denominator, overflow, bad digit).
    BadQuantity(String),
    /// An enum-valued string was not one of the declared variants.
    UnknownEnum { field: &'static str, value: String },
    /// A JSON value did not have the shape the schema requires.
    BadJson(String),
    /// An applicability record had no premises but was not declared unconditional.
    EmptyPremises,
    /// An applicability record declared itself unconditional *and* listed premises.
    UnconditionalWithPremises,
}

impl fmt::Display for SchemaError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            SchemaError::EmptyField(field) => write!(f, "field {field:?} must not be empty"),
            SchemaError::EmptySource => write!(f, "an observation must name its source"),
            SchemaError::MissingDerivation { kind } => {
                write!(f, "a {:?} observation must carry a typed derivation", kind)
            }
            SchemaError::UnexpectedDerivation { kind } => {
                write!(f, "a {:?} observation may not carry a derivation", kind)
            }
            SchemaError::BadDerivation { operation, detail } => {
                write!(f, "the {operation} derivation is invalid: {detail}")
            }
            SchemaError::EmptyObservationList => {
                write!(
                    f,
                    "an experiment record must carry at least one observation"
                )
            }
            SchemaError::NegativeVerdictWithoutEvidence { verdict } => write!(
                f,
                "verdict {verdict} is negative and must carry supporting evidence"
            ),
            SchemaError::SupersedesSelf(id) => {
                write!(f, "record {id} may not supersede itself")
            }
            SchemaError::BadDigest(text) => {
                write!(f, "{text:?} is not a 64-character hexadecimal digest")
            }
            SchemaError::BadNumber(text) => write!(f, "{text:?} is not a finite number"),
            SchemaError::BadQuantity(text) => write!(f, "bad exact quantity: {text}"),
            SchemaError::UnknownEnum { field, value } => {
                write!(f, "{value:?} is not a known {field}")
            }
            SchemaError::BadJson(text) => write!(f, "bad JSON evidence value: {text}"),
            SchemaError::EmptyPremises => write!(
                f,
                "an applicability record with no premises must be declared unconditional"
            ),
            SchemaError::UnconditionalWithPremises => {
                write!(
                    f,
                    "an unconditional applicability record may not list premises"
                )
            }
        }
    }
}

impl std::error::Error for SchemaError {}

macro_rules! id_type {
    ($name:ident, $field:literal) => {
        #[doc = concat!("A stable identifier for a ", $field, ".")]
        #[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
        pub struct $name(String);

        impl $name {
            /// Build an identifier, refusing an empty one.
            pub fn new(value: impl Into<String>) -> Result<Self, SchemaError> {
                let value = value.into();
                if value.trim().is_empty() {
                    return Err(SchemaError::EmptyField($field));
                }
                Ok(Self(value))
            }

            /// The identifier text.
            pub fn as_str(&self) -> &str {
                &self.0
            }

            /// Encode as a JSON string.
            pub fn to_json(&self) -> Json {
                Json::Str(self.0.clone())
            }

            /// Decode from a JSON string.
            pub fn from_json(value: &Json) -> Result<Self, SchemaError> {
                let text = value.as_str().ok_or_else(|| {
                    SchemaError::BadJson(concat!($field, " must be a string").into())
                })?;
                Self::new(text)
            }
        }

        impl fmt::Display for $name {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str(&self.0)
            }
        }

        impl FromStr for $name {
            type Err = SchemaError;

            fn from_str(s: &str) -> Result<Self, Self::Err> {
                Self::new(s)
            }
        }
    };
}

id_type!(ExperimentId, "experiment id");
id_type!(HypothesisId, "hypothesis id");
id_type!(MechanismId, "mechanism id");
id_type!(SnapshotId, "snapshot id");
id_type!(BenchmarkId, "benchmark id");
id_type!(EnvironmentId, "environment id");
id_type!(ObservationId, "observation id");
id_type!(InterventionId, "intervention id");
id_type!(PreRegistrationId, "pre-registration id");

/// A SHA-256 digest of an artifact or a canonical encoding, kept as lowercase hex.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ArtifactDigest(String);

impl ArtifactDigest {
    /// Parse a 64-character hexadecimal digest, normalising it to lowercase.
    pub fn parse(text: &str) -> Result<Self, SchemaError> {
        if text.len() == 64 && text.bytes().all(|b| b.is_ascii_hexdigit()) {
            Ok(Self(text.to_ascii_lowercase()))
        } else {
            Err(SchemaError::BadDigest(text.to_string()))
        }
    }

    /// Compute the SHA-256 digest of `bytes`.
    pub fn of_bytes(bytes: &[u8]) -> Self {
        let mut hasher = Sha256::new();
        hasher.update(bytes);
        let digest = hasher.finalize();
        let mut out = String::with_capacity(64);
        for byte in digest {
            out.push(hex_digit(byte >> 4));
            out.push(hex_digit(byte & 0x0f));
        }
        Self(out)
    }

    /// The lowercase hexadecimal digest.
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// Encode as a JSON string.
    pub fn to_json(&self) -> Json {
        Json::Str(self.0.clone())
    }

    /// Decode from a JSON string.
    pub fn from_json(value: &Json) -> Result<Self, SchemaError> {
        let text = value
            .as_str()
            .ok_or_else(|| SchemaError::BadJson("artifact digest must be a string".into()))?;
        Self::parse(text)
    }
}

impl fmt::Display for ArtifactDigest {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl FromStr for ArtifactDigest {
    type Err = SchemaError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Self::parse(s)
    }
}

fn hex_digit(nibble: u8) -> char {
    match nibble {
        0..=9 => (b'0' + nibble) as char,
        _ => (b'a' + (nibble - 10)) as char,
    }
}

/// What kind of evidence an observation carries.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum EvidenceKind {
    /// A value read directly from a run.
    DirectMeasurement,
    /// A value computed from other observations; it must carry a derivation.
    DerivedMeasurement,
    /// A counterfactual (for example an estimated ceiling); it must carry a
    /// derivation, even when that derivation is only
    /// [`DerivationOp::External`].
    Counterfactual,
    /// A mathematical theorem.
    MathematicalTheorem,
    /// A diagnostic hypothesis, which may be wrong.
    DiagnosticHypothesis,
    /// A result taken from external literature.
    ExternalLiterature,
}

impl EvidenceKind {
    /// The wire spelling.
    pub fn as_str(self) -> &'static str {
        match self {
            EvidenceKind::DirectMeasurement => "DirectMeasurement",
            EvidenceKind::DerivedMeasurement => "DerivedMeasurement",
            EvidenceKind::Counterfactual => "Counterfactual",
            EvidenceKind::MathematicalTheorem => "MathematicalTheorem",
            EvidenceKind::DiagnosticHypothesis => "DiagnosticHypothesis",
            EvidenceKind::ExternalLiterature => "ExternalLiterature",
        }
    }

    /// Parse the wire spelling.
    pub fn parse(text: &str) -> Result<Self, SchemaError> {
        match text {
            "DirectMeasurement" => Ok(EvidenceKind::DirectMeasurement),
            "DerivedMeasurement" => Ok(EvidenceKind::DerivedMeasurement),
            "Counterfactual" => Ok(EvidenceKind::Counterfactual),
            "MathematicalTheorem" => Ok(EvidenceKind::MathematicalTheorem),
            "DiagnosticHypothesis" => Ok(EvidenceKind::DiagnosticHypothesis),
            "ExternalLiterature" => Ok(EvidenceKind::ExternalLiterature),
            _ => Err(SchemaError::UnknownEnum {
                field: "evidence kind",
                value: text.to_string(),
            }),
        }
    }

    /// Whether this kind is meaningless without a typed derivation.
    pub fn requires_derivation(self) -> bool {
        matches!(
            self,
            EvidenceKind::DerivedMeasurement | EvidenceKind::Counterfactual
        )
    }

    /// Encode as a JSON string.
    pub fn to_json(self) -> Json {
        Json::Str(self.as_str().to_string())
    }

    /// Decode from a JSON string.
    pub fn from_json(value: &Json) -> Result<Self, SchemaError> {
        let text = value
            .as_str()
            .ok_or_else(|| SchemaError::BadJson("evidence kind must be a string".into()))?;
        Self::parse(text)
    }
}

// ---------------------------------------------------------------------------
// Exact quantities
// ---------------------------------------------------------------------------

/// An exact measured quantity.
///
/// Counts, durations and byte counts are integers; ratios are exact rationals.
/// [`Quantity::Approximate`] is the only floating-point variant: it can be
/// recorded, but it is never coerced into an exact value and a derivation that
/// depends on it is refused by the store.
#[derive(Clone, Debug, PartialEq)]
pub enum Quantity {
    /// A non-negative count, for example an inference count or a leaf count.
    Count(u64),
    /// A signed count, for example a measured delta that may be negative.
    SignedCount(i64),
    /// A duration in nanoseconds.
    DurationNs(u64),
    /// A byte count.
    Bytes(u64),
    /// An exact rational.
    Ratio {
        /// The numerator.
        numerator: u64,
        /// The denominator; never zero.
        denominator: u64,
    },
    /// A value that is genuinely approximate. Distinct from every exact variant.
    Approximate(f64),
}

impl Quantity {
    /// An unsigned count.
    pub fn count(value: u64) -> Self {
        Quantity::Count(value)
    }

    /// A signed count.
    pub fn signed_count(value: i64) -> Self {
        Quantity::SignedCount(value)
    }

    /// A duration in nanoseconds.
    pub fn duration_ns(value: u64) -> Self {
        Quantity::DurationNs(value)
    }

    /// A byte count.
    pub fn bytes(value: u64) -> Self {
        Quantity::Bytes(value)
    }

    /// An exact ratio, reduced to lowest terms. Refuses a zero denominator.
    pub fn ratio(numerator: u64, denominator: u64) -> Result<Self, SchemaError> {
        if denominator == 0 {
            return Err(SchemaError::BadQuantity(
                "a ratio's denominator must not be zero".into(),
            ));
        }
        let divisor = gcd_u64(numerator, denominator);
        Ok(Quantity::Ratio {
            numerator: numerator / divisor,
            denominator: denominator / divisor,
        })
    }

    /// An explicitly approximate value.
    pub fn approximate(value: f64) -> Result<Self, SchemaError> {
        if !value.is_finite() {
            return Err(SchemaError::BadNumber(value.to_string()));
        }
        Ok(Quantity::Approximate(value))
    }

    /// Re-check the invariant after a struct literal was built.
    pub fn validate(&self) -> Result<(), SchemaError> {
        match self {
            Quantity::Ratio { denominator, .. } if *denominator == 0 => Err(
                SchemaError::BadQuantity("a ratio's denominator must not be zero".into()),
            ),
            Quantity::Approximate(value) if !value.is_finite() => {
                Err(SchemaError::BadNumber(value.to_string()))
            }
            _ => Ok(()),
        }
    }

    /// Whether this value is exact (everything except [`Quantity::Approximate`]).
    pub fn is_exact(&self) -> bool {
        self.exact_rational().is_some()
    }

    /// The exact value as a reduced rational, with a positive denominator.
    ///
    /// `None` for [`Quantity::Approximate`]. Two exact quantities are numerically
    /// equal exactly when these pairs are equal.
    pub fn exact_rational(&self) -> Option<(i128, i128)> {
        match self {
            Quantity::Count(value) | Quantity::DurationNs(value) | Quantity::Bytes(value) => {
                Some((i128::from(*value), 1))
            }
            Quantity::SignedCount(value) => Some((i128::from(*value), 1)),
            Quantity::Ratio {
                numerator,
                denominator,
            } => reduce_rational(i128::from(*numerator), i128::from(*denominator)),
            Quantity::Approximate(_) => None,
        }
    }

    /// `lhs - rhs`, exactly.
    pub fn difference(lhs: &Quantity, rhs: &Quantity) -> Result<Self, SchemaError> {
        let (ln, ld) = exact_pair(lhs, "a difference")?;
        let (rn, rd) = exact_pair(rhs, "a difference")?;
        let num = ln
            .checked_mul(rd)
            .and_then(|a| rn.checked_mul(ld).and_then(|b| a.checked_sub(b)))
            .ok_or_else(|| SchemaError::BadQuantity("a difference overflowed".into()))?;
        let den = ld
            .checked_mul(rd)
            .ok_or_else(|| SchemaError::BadQuantity("a difference overflowed".into()))?;
        quantity_from_rational(num, den)
    }

    /// The sum of at least two quantities, exactly.
    pub fn sum(parts: &[Quantity]) -> Result<Self, SchemaError> {
        if parts.len() < 2 {
            return Err(SchemaError::BadQuantity(
                "a sum needs at least two inputs".into(),
            ));
        }
        let mut total = (0i128, 1i128);
        for part in parts {
            let (num, den) = exact_pair(part, "a sum")?;
            let next_num = total
                .0
                .checked_mul(den)
                .and_then(|a| num.checked_mul(total.1).and_then(|b| a.checked_add(b)))
                .ok_or_else(|| SchemaError::BadQuantity("a sum overflowed".into()))?;
            let next_den = total
                .1
                .checked_mul(den)
                .ok_or_else(|| SchemaError::BadQuantity("a sum overflowed".into()))?;
            total = reduce_rational(next_num, next_den)
                .ok_or_else(|| SchemaError::BadQuantity("a sum overflowed".into()))?;
        }
        quantity_from_rational(total.0, total.1)
    }

    /// The product of at least two quantities, exactly.
    pub fn product(parts: &[Quantity]) -> Result<Self, SchemaError> {
        if parts.len() < 2 {
            return Err(SchemaError::BadQuantity(
                "a product needs at least two inputs".into(),
            ));
        }
        let mut total = (1i128, 1i128);
        for part in parts {
            let (num, den) = exact_pair(part, "a product")?;
            let next_num = total
                .0
                .checked_mul(num)
                .ok_or_else(|| SchemaError::BadQuantity("a product overflowed".into()))?;
            let next_den = total
                .1
                .checked_mul(den)
                .ok_or_else(|| SchemaError::BadQuantity("a product overflowed".into()))?;
            total = reduce_rational(next_num, next_den)
                .ok_or_else(|| SchemaError::BadQuantity("a product overflowed".into()))?;
        }
        quantity_from_rational(total.0, total.1)
    }

    /// `numerator / denominator`, exactly. Refuses a zero denominator.
    pub fn ratio_of(numerator: &Quantity, denominator: &Quantity) -> Result<Self, SchemaError> {
        let (nn, nd) = exact_pair(numerator, "a ratio")?;
        let (dn, dd) = exact_pair(denominator, "a ratio")?;
        if dn == 0 {
            return Err(SchemaError::BadQuantity(
                "a ratio's denominator must not be zero".into(),
            ));
        }
        let num = nn
            .checked_mul(dd)
            .ok_or_else(|| SchemaError::BadQuantity("a ratio overflowed".into()))?;
        let den = nd
            .checked_mul(dn)
            .ok_or_else(|| SchemaError::BadQuantity("a ratio overflowed".into()))?;
        quantity_from_rational(num, den)
    }

    /// `(minuend - subtrahend) / denominator`, exactly.
    pub fn ratio_of_difference(
        minuend: &Quantity,
        subtrahend: &Quantity,
        denominator: &Quantity,
    ) -> Result<Self, SchemaError> {
        let difference = Quantity::difference(minuend, subtrahend)?;
        Quantity::ratio_of(&difference, denominator)
    }

    /// Encode as a JSON object.
    ///
    /// Integer components are decimal strings, not JSON numbers, so a count
    /// above `2^53` is still exact. Only [`Quantity::Approximate`] uses a JSON
    /// number.
    pub fn to_json(&self) -> Json {
        match self {
            Quantity::Count(value) => integer_json("Count", &value.to_string()),
            Quantity::SignedCount(value) => integer_json("SignedCount", &value.to_string()),
            Quantity::DurationNs(value) => integer_json("DurationNs", &value.to_string()),
            Quantity::Bytes(value) => integer_json("Bytes", &value.to_string()),
            Quantity::Ratio {
                numerator,
                denominator,
            } => json_object(vec![
                ("unit", Json::Str("Ratio".into())),
                ("numerator", Json::Str(numerator.to_string())),
                ("denominator", Json::Str(denominator.to_string())),
            ]),
            Quantity::Approximate(value) => json_object(vec![
                ("unit", Json::Str("Approximate".into())),
                ("value", Json::Num(*value)),
            ]),
        }
    }

    /// Decode from a JSON object, re-checking the invariant.
    pub fn from_json(value: &Json) -> Result<Self, SchemaError> {
        let unit = string_field(value, "unit")?;
        match unit.as_str() {
            "Count" => Ok(Quantity::Count(parse_u64(&string_field(value, "value")?)?)),
            "SignedCount" => Ok(Quantity::SignedCount(parse_i64(&string_field(
                value, "value",
            )?)?)),
            "DurationNs" => Ok(Quantity::DurationNs(parse_u64(&string_field(
                value, "value",
            )?)?)),
            "Bytes" => Ok(Quantity::Bytes(parse_u64(&string_field(value, "value")?)?)),
            "Ratio" => {
                let numerator = parse_u64(&string_field(value, "numerator")?)?;
                let denominator = parse_u64(&string_field(value, "denominator")?)?;
                Quantity::ratio(numerator, denominator)
            }
            "Approximate" => match field(value, "value")? {
                Json::Num(number) => Quantity::approximate(*number),
                _ => Err(SchemaError::BadJson(
                    "an approximate quantity's value must be a number".into(),
                )),
            },
            other => Err(SchemaError::UnknownEnum {
                field: "quantity unit",
                value: other.to_string(),
            }),
        }
    }
}

fn integer_json(unit: &str, value: &str) -> Json {
    json_object(vec![
        ("unit", Json::Str(unit.to_string())),
        ("value", Json::Str(value.to_string())),
    ])
}

fn parse_u64(text: &str) -> Result<u64, SchemaError> {
    text.parse::<u64>()
        .map_err(|_| SchemaError::BadQuantity(format!("{text:?} is not an unsigned integer")))
}

fn parse_i64(text: &str) -> Result<i64, SchemaError> {
    text.parse::<i64>()
        .map_err(|_| SchemaError::BadQuantity(format!("{text:?} is not a signed integer")))
}

fn exact_pair(quantity: &Quantity, context: &str) -> Result<(i128, i128), SchemaError> {
    quantity.exact_rational().ok_or_else(|| {
        SchemaError::BadQuantity(format!(
            "{context} requires exact quantities, not an approximation"
        ))
    })
}

fn gcd_u64(mut a: u64, mut b: u64) -> u64 {
    while b != 0 {
        let next = a % b;
        a = b;
        b = next;
    }
    if a == 0 {
        1
    } else {
        a
    }
}

fn gcd_i128(mut a: i128, mut b: i128) -> i128 {
    a = a.abs();
    b = b.abs();
    while b != 0 {
        let next = a % b;
        a = b;
        b = next;
    }
    if a == 0 {
        1
    } else {
        a
    }
}

fn reduce_rational(numerator: i128, denominator: i128) -> Option<(i128, i128)> {
    if denominator == 0 {
        return None;
    }
    let (mut num, mut den) = (numerator, denominator);
    if den < 0 {
        num = -num;
        den = -den;
    }
    let divisor = gcd_i128(num, den);
    Some((num / divisor, den / divisor))
}

fn quantity_from_rational(numerator: i128, denominator: i128) -> Result<Quantity, SchemaError> {
    let (num, den) = reduce_rational(numerator, denominator)
        .ok_or_else(|| SchemaError::BadQuantity("a ratio's denominator must not be zero".into()))?;
    if den == 1 {
        return quantity_from_integer(num);
    }
    if num < 0 {
        return Err(SchemaError::BadQuantity(
            "a ratio with a negative numerator is not representable".into(),
        ));
    }
    if num > i128::from(u64::MAX) || den > i128::from(u64::MAX) {
        return Err(SchemaError::BadQuantity(
            "a ratio component does not fit u64".into(),
        ));
    }
    Ok(Quantity::Ratio {
        numerator: num as u64,
        denominator: den as u64,
    })
}

fn quantity_from_integer(value: i128) -> Result<Quantity, SchemaError> {
    if value >= 0 {
        if value <= i128::from(u64::MAX) {
            Ok(Quantity::Count(value as u64))
        } else {
            Err(SchemaError::BadQuantity(
                "an exact result does not fit an unsigned count".into(),
            ))
        }
    } else if value >= i128::from(i64::MIN) {
        Ok(Quantity::SignedCount(value as i64))
    } else {
        Err(SchemaError::BadQuantity(
            "an exact result does not fit a signed count".into(),
        ))
    }
}

/// A measured value. Quantities and non-numeric facts are deliberately distinct.
#[derive(Clone, Debug, PartialEq)]
pub enum ObservationValue {
    /// An exact quantity, for example an inference count or a ratio.
    Quantity(Quantity),
    /// A non-numeric measured fact.
    Text(String),
}

impl ObservationValue {
    /// Build a quantity, re-checking its invariant.
    pub fn quantity(value: Quantity) -> Result<Self, SchemaError> {
        value.validate()?;
        Ok(ObservationValue::Quantity(value))
    }

    /// Build a non-empty textual fact.
    pub fn text(value: impl Into<String>) -> Result<Self, SchemaError> {
        let value = value.into();
        if value.trim().is_empty() {
            return Err(SchemaError::EmptyField("observation value"));
        }
        Ok(ObservationValue::Text(value))
    }

    /// Re-check the invariant after a struct literal was built.
    pub fn validate(&self) -> Result<(), SchemaError> {
        match self {
            ObservationValue::Quantity(value) => value.validate(),
            ObservationValue::Text(value) if value.trim().is_empty() => {
                Err(SchemaError::EmptyField("observation value"))
            }
            ObservationValue::Text(_) => Ok(()),
        }
    }

    /// Encode as a JSON object (quantity) or string (text).
    pub fn to_json(&self) -> Json {
        match self {
            ObservationValue::Quantity(value) => value.to_json(),
            ObservationValue::Text(value) => Json::Str(value.clone()),
        }
    }

    /// Decode from a JSON object (quantity) or string (text).
    ///
    /// A bare JSON number is refused: accepting it would reintroduce the silent
    /// `f64` coercion this schema removed.
    pub fn from_json(value: &Json) -> Result<Self, SchemaError> {
        match value {
            Json::Obj(_) => Self::quantity(Quantity::from_json(value)?),
            Json::Str(text) => Self::text(text),
            _ => Err(SchemaError::BadJson(
                "an observation value must be a quantity object or a string".into(),
            )),
        }
    }
}

// ---------------------------------------------------------------------------
// Typed derivation
// ---------------------------------------------------------------------------

/// The operation that turns identified input observations into a value.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DerivationOp {
    /// `inputs[0] - inputs[1]`.
    Difference,
    /// The sum of two or more inputs.
    Sum,
    /// The product of two or more inputs.
    Product,
    /// `inputs[0] / inputs[1]`.
    Ratio,
    /// `(inputs[0] - inputs[1]) / inputs[2]`.
    RatioOfDifference,
    /// Sourced externally; named inputs may be empty. Not recalculable by the
    /// store, which says so rather than pretending to verify it.
    External,
}

impl DerivationOp {
    /// The wire spelling.
    pub fn as_str(self) -> &'static str {
        match self {
            DerivationOp::Difference => "Difference",
            DerivationOp::Sum => "Sum",
            DerivationOp::Product => "Product",
            DerivationOp::Ratio => "Ratio",
            DerivationOp::RatioOfDifference => "RatioOfDifference",
            DerivationOp::External => "External",
        }
    }

    /// Parse the wire spelling.
    pub fn parse(text: &str) -> Result<Self, SchemaError> {
        match text {
            "Difference" => Ok(DerivationOp::Difference),
            "Sum" => Ok(DerivationOp::Sum),
            "Product" => Ok(DerivationOp::Product),
            "Ratio" => Ok(DerivationOp::Ratio),
            "RatioOfDifference" => Ok(DerivationOp::RatioOfDifference),
            "External" => Ok(DerivationOp::External),
            _ => Err(SchemaError::UnknownEnum {
                field: "derivation operation",
                value: text.to_string(),
            }),
        }
    }

    /// The minimum and maximum number of inputs this operation accepts.
    pub fn arity(self) -> (usize, usize) {
        match self {
            DerivationOp::Difference | DerivationOp::Ratio => (2, 2),
            DerivationOp::RatioOfDifference => (3, 3),
            DerivationOp::Sum | DerivationOp::Product => (2, usize::MAX),
            DerivationOp::External => (0, usize::MAX),
        }
    }

    /// Whether the store can recompute this operation from identified inputs.
    pub fn is_recalculable(self) -> bool {
        !matches!(self, DerivationOp::External)
    }

    /// Encode as a JSON string.
    pub fn to_json(self) -> Json {
        Json::Str(self.as_str().to_string())
    }

    /// Decode from a JSON string.
    pub fn from_json(value: &Json) -> Result<Self, SchemaError> {
        let text = value
            .as_str()
            .ok_or_else(|| SchemaError::BadJson("derivation operation must be a string".into()))?;
        Self::parse(text)
    }
}

/// The typed provenance of a derived measurement or counterfactual.
#[derive(Clone, Debug, PartialEq)]
pub struct Derivation {
    /// The observations this value was computed from.
    pub inputs: Box<[ObservationId]>,
    /// How they were combined.
    pub operation: DerivationOp,
}

impl Derivation {
    /// Build a derivation.
    pub fn new(inputs: Vec<ObservationId>, operation: DerivationOp) -> Self {
        Self {
            inputs: inputs.into_boxed_slice(),
            operation,
        }
    }

    /// Re-check the arity invariant after construction.
    pub fn validate(&self) -> Result<(), SchemaError> {
        let (min, max) = self.operation.arity();
        if self.inputs.len() < min || self.inputs.len() > max {
            let expected = if max == usize::MAX {
                format!("at least {min}")
            } else if min == max {
                format!("exactly {min}")
            } else {
                format!("between {min} and {max}")
            };
            return Err(SchemaError::BadDerivation {
                operation: self.operation.as_str(),
                detail: format!("expected {expected} inputs, found {}", self.inputs.len()),
            });
        }
        Ok(())
    }

    /// Encode as a JSON object.
    pub fn to_json(&self) -> Json {
        json_object(vec![
            ("operation", self.operation.to_json()),
            (
                "inputs",
                Json::Arr(self.inputs.iter().map(ObservationId::to_json).collect()),
            ),
        ])
    }

    /// Decode from a JSON object, re-checking the arity invariant.
    pub fn from_json(value: &Json) -> Result<Self, SchemaError> {
        let operation = DerivationOp::from_json(field(value, "operation")?)?;
        let inputs = array_field(value, "inputs")?
            .iter()
            .map(ObservationId::from_json)
            .collect::<Result<Vec<_>, _>>()?;
        let derivation = Self::new(inputs, operation);
        derivation.validate()?;
        Ok(derivation)
    }
}

// ---------------------------------------------------------------------------
// Accounting as a product
// ---------------------------------------------------------------------------

macro_rules! dimension_enum {
    ($name:ident, $field:literal, [$($variant:ident),+ $(,)?]) => {
        #[doc = concat!("One independent dimension of an accounting product: ", $field, ".")]
        #[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
        pub enum $name {
            $( $variant, )+
        }

        impl $name {
            /// The wire spelling.
            pub fn as_str(self) -> &'static str {
                match self {
                    $( $name::$variant => stringify!($variant), )+
                }
            }

            /// Parse the wire spelling.
            pub fn parse(text: &str) -> Result<Self, SchemaError> {
                match text {
                    $( stringify!($variant) => Ok($name::$variant), )+
                    _ => Err(SchemaError::UnknownEnum {
                        field: $field,
                        value: text.to_string(),
                    }),
                }
            }

            /// Encode as a JSON string.
            pub fn to_json(self) -> Json {
                Json::Str(self.as_str().to_string())
            }

            /// Decode from a JSON string.
            pub fn from_json(value: &Json) -> Result<Self, SchemaError> {
                let text = value.as_str().ok_or_else(|| {
                    SchemaError::BadJson(concat!($field, " must be a string").into())
                })?;
                Self::parse(text)
            }
        }
    };
}

dimension_enum!(Preparation, "preparation", [Cold, Amortised]);
dimension_enum!(
    SimulationBackend,
    "simulation backend",
    [Upstream, Tekmerion]
);
dimension_enum!(
    DependencyCharging,
    "dependency charging",
    [FullClosure, Marginal]
);
dimension_enum!(Measurement, "measurement", [Construction, Replay]);
dimension_enum!(
    EvaluationExposure,
    "evaluation exposure",
    [InSample, HeldOut]
);
dimension_enum!(SolverPolicy, "solver policy", [SolverFree, SolverAssisted]);

/// The six independent dimensions under which a measurement is accounted for.
///
/// The dimensions are intentionally not collapsed into one enum: a run can be,
/// for example, cold and marginal and replay-measured at the same time. Collapsing
/// them would force one dimension to stand for another. Every observation carries
/// exactly one product.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Accounting {
    /// Whether the measurement is cold or amortised over a session.
    pub preparation: Preparation,
    /// Which simulation backend was used.
    pub simulation_backend: SimulationBackend,
    /// Whether the full dependency closure is charged or only the margin.
    pub dependency_charging: DependencyCharging,
    /// Whether the cost is construction or replay.
    pub measurement: Measurement,
    /// Whether the evaluation was in-sample or held-out.
    pub evaluation_exposure: EvaluationExposure,
    /// Whether a solver participated in producing the result.
    pub solver_policy: SolverPolicy,
}

impl Accounting {
    /// Build an accounting product from its six dimensions.
    pub fn new(
        preparation: Preparation,
        simulation_backend: SimulationBackend,
        dependency_charging: DependencyCharging,
        measurement: Measurement,
        evaluation_exposure: EvaluationExposure,
        solver_policy: SolverPolicy,
    ) -> Self {
        Self {
            preparation,
            simulation_backend,
            dependency_charging,
            measurement,
            evaluation_exposure,
            solver_policy,
        }
    }

    /// The legacy "strict" product: cold, Tekmerion-backed, full closure,
    /// construction-measured, in-sample and solver-free.
    pub fn strict() -> Self {
        Self::new(
            Preparation::Cold,
            SimulationBackend::Tekmerion,
            DependencyCharging::FullClosure,
            Measurement::Construction,
            EvaluationExposure::InSample,
            SolverPolicy::SolverFree,
        )
    }

    /// The legacy "matched session" product: an amortised session that charges
    /// only the task margin, still construction-measured and solver-free.
    pub fn matched_session() -> Self {
        Self::new(
            Preparation::Amortised,
            SimulationBackend::Tekmerion,
            DependencyCharging::Marginal,
            Measurement::Construction,
            EvaluationExposure::InSample,
            SolverPolicy::SolverFree,
        )
    }

    /// Encode as a JSON object.
    pub fn to_json(&self) -> Json {
        json_object(vec![
            ("preparation", self.preparation.to_json()),
            ("simulation_backend", self.simulation_backend.to_json()),
            ("dependency_charging", self.dependency_charging.to_json()),
            ("measurement", self.measurement.to_json()),
            ("evaluation_exposure", self.evaluation_exposure.to_json()),
            ("solver_policy", self.solver_policy.to_json()),
        ])
    }

    /// Decode from a JSON object.
    pub fn from_json(value: &Json) -> Result<Self, SchemaError> {
        Ok(Self {
            preparation: Preparation::from_json(field(value, "preparation")?)?,
            simulation_backend: SimulationBackend::from_json(field(value, "simulation_backend")?)?,
            dependency_charging: DependencyCharging::from_json(field(
                value,
                "dependency_charging",
            )?)?,
            measurement: Measurement::from_json(field(value, "measurement")?)?,
            evaluation_exposure: EvaluationExposure::from_json(field(
                value,
                "evaluation_exposure",
            )?)?,
            solver_policy: SolverPolicy::from_json(field(value, "solver_policy")?)?,
        })
    }
}

// ---------------------------------------------------------------------------
// Observation
// ---------------------------------------------------------------------------

/// One measured fact, the receipt that carries it and its typed provenance.
#[derive(Clone, Debug, PartialEq)]
pub struct Observation {
    /// This observation's stable identity. Derivations name observations by it.
    pub id: ObservationId,
    /// What kind of evidence this is.
    pub kind: EvidenceKind,
    /// Where the value comes from: a receipt path, a theorem or a bibliographic
    /// reference.
    pub source: String,
    /// The measured value.
    pub value: ObservationValue,
    /// The accounting product under which the value was obtained. Mandatory:
    /// an observation whose accounting cannot be stated is not admitted.
    pub accounting: Accounting,
    /// The typed provenance of a derived measurement or counterfactual.
    pub derivation: Option<Derivation>,
    /// The artifact the observation was read from, when one exists.
    pub artifact: Option<ArtifactDigest>,
}

impl Observation {
    /// Build a non-derived observation.
    pub fn new(
        id: ObservationId,
        kind: EvidenceKind,
        source: impl Into<String>,
        value: ObservationValue,
        accounting: Accounting,
        artifact: Option<ArtifactDigest>,
    ) -> Result<Self, SchemaError> {
        Self::build(id, kind, source, value, accounting, None, artifact)
    }

    /// Build a derived measurement, which must carry a typed derivation.
    pub fn derived(
        id: ObservationId,
        source: impl Into<String>,
        derivation: Derivation,
        value: ObservationValue,
        accounting: Accounting,
        artifact: Option<ArtifactDigest>,
    ) -> Result<Self, SchemaError> {
        Self::build(
            id,
            EvidenceKind::DerivedMeasurement,
            source,
            value,
            accounting,
            Some(derivation),
            artifact,
        )
    }

    /// Build a counterfactual, which must carry a typed derivation (possibly
    /// [`DerivationOp::External`]).
    pub fn counterfactual(
        id: ObservationId,
        source: impl Into<String>,
        derivation: Derivation,
        value: ObservationValue,
        accounting: Accounting,
        artifact: Option<ArtifactDigest>,
    ) -> Result<Self, SchemaError> {
        Self::build(
            id,
            EvidenceKind::Counterfactual,
            source,
            value,
            accounting,
            Some(derivation),
            artifact,
        )
    }

    fn build(
        id: ObservationId,
        kind: EvidenceKind,
        source: impl Into<String>,
        value: ObservationValue,
        accounting: Accounting,
        derivation: Option<Derivation>,
        artifact: Option<ArtifactDigest>,
    ) -> Result<Self, SchemaError> {
        let observation = Self {
            id,
            kind,
            source: source.into(),
            value,
            accounting,
            derivation,
            artifact,
        };
        observation.validate()?;
        Ok(observation)
    }

    /// Re-check every observation invariant after construction.
    pub fn validate(&self) -> Result<(), SchemaError> {
        if self.source.trim().is_empty() {
            return Err(SchemaError::EmptySource);
        }
        self.value.validate()?;
        match (&self.derivation, self.kind.requires_derivation()) {
            (None, true) => Err(SchemaError::MissingDerivation { kind: self.kind }),
            (Some(_), false) => Err(SchemaError::UnexpectedDerivation { kind: self.kind }),
            (Some(derivation), true) => derivation.validate(),
            (None, false) => Ok(()),
        }
    }

    /// Encode as a JSON object.
    pub fn to_json(&self) -> Json {
        json_object(vec![
            ("id", self.id.to_json()),
            ("kind", self.kind.to_json()),
            ("source", Json::Str(self.source.clone())),
            ("value", self.value.to_json()),
            ("accounting", self.accounting.to_json()),
            (
                "derivation",
                match &self.derivation {
                    Some(derivation) => derivation.to_json(),
                    None => Json::Null,
                },
            ),
            (
                "artifact",
                match &self.artifact {
                    Some(artifact) => artifact.to_json(),
                    None => Json::Null,
                },
            ),
        ])
    }

    /// Decode from a JSON object, re-checking the invariants.
    pub fn from_json(value: &Json) -> Result<Self, SchemaError> {
        let id = ObservationId::from_json(field(value, "id")?)?;
        let kind = EvidenceKind::from_json(field(value, "kind")?)?;
        let source = string_field(value, "source")?;
        let observation_value = ObservationValue::from_json(field(value, "value")?)?;
        let accounting = Accounting::from_json(field(value, "accounting")?)?;
        let derivation = match optional_field(value, "derivation") {
            Some(derivation) => Some(Derivation::from_json(derivation)?),
            None => None,
        };
        let artifact = match optional_field(value, "artifact") {
            Some(artifact) => Some(ArtifactDigest::from_json(artifact)?),
            None => None,
        };
        let observation = Self {
            id,
            kind,
            source,
            value: observation_value,
            accounting,
            derivation,
            artifact,
        };
        observation.validate()?;
        Ok(observation)
    }
}

// ---------------------------------------------------------------------------
// Small JSON-object helpers shared by the episteme types.
// ---------------------------------------------------------------------------

pub(crate) fn json_object(fields: Vec<(&str, Json)>) -> Json {
    let mut map = BTreeMap::new();
    for (key, value) in fields {
        map.insert(key.to_string(), value);
    }
    Json::Obj(map)
}

pub(crate) fn field<'a>(value: &'a Json, key: &str) -> Result<&'a Json, SchemaError> {
    value
        .get(key)
        .ok_or_else(|| SchemaError::BadJson(format!("missing field {key:?}")))
}

pub(crate) fn optional_field<'a>(value: &'a Json, key: &str) -> Option<&'a Json> {
    match value.get(key) {
        None | Some(Json::Null) => None,
        Some(item) => Some(item),
    }
}

pub(crate) fn string_field(value: &Json, key: &str) -> Result<String, SchemaError> {
    field(value, key)?
        .as_str()
        .map(ToOwned::to_owned)
        .ok_or_else(|| SchemaError::BadJson(format!("field {key:?} must be a string")))
}

pub(crate) fn optional_string_field(
    value: &Json,
    key: &str,
) -> Result<Option<String>, SchemaError> {
    match optional_field(value, key) {
        Some(item) => item
            .as_str()
            .map(|text| Some(text.to_string()))
            .ok_or_else(|| SchemaError::BadJson(format!("field {key:?} must be a string or null"))),
        None => Ok(None),
    }
}

pub(crate) fn bool_field(value: &Json, key: &str) -> Result<bool, SchemaError> {
    match field(value, key)? {
        Json::Bool(flag) => Ok(*flag),
        _ => Err(SchemaError::BadJson(format!(
            "field {key:?} must be a boolean"
        ))),
    }
}

pub(crate) fn array_field<'a>(value: &'a Json, key: &str) -> Result<&'a [Json], SchemaError> {
    field(value, key)?
        .as_array()
        .ok_or_else(|| SchemaError::BadJson(format!("field {key:?} must be an array")))
}

pub(crate) fn string_array(value: &Json, key: &str) -> Result<Vec<String>, SchemaError> {
    array_field(value, key)?
        .iter()
        .map(|item| {
            item.as_str()
                .map(ToOwned::to_owned)
                .ok_or_else(|| SchemaError::BadJson(format!("field {key:?} must hold strings")))
        })
        .collect()
}

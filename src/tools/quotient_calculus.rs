//! Shared certified quotient calculus (T11.125.1).
//!
//! **Not on the verdict path.** This module establishes, once and in exact
//! arbitrary-precision integer arithmetic ([`BigInt`] = [`ExactInt`]), the
//! division/quotient identities reused by arithmetic families:
//!
//! * floor and ceiling division identities;
//! * truncation-toward-zero error and signed remainder relationships;
//! * radix decomposition `x = high * B + low`;
//! * high-word multiplication `x * y = high * B + low` with the cross-term
//!   expansion;
//! * Barrett-style reciprocal approximation:
//!   `mu = floor(B^(2k) / m)`, `qhat = floor(x * mu / B^(2k))`, the quotient-error
//!   bound `q - k <= qhat <= q`, the remainder bound `0 <= x - qhat*m < (k+1)*m`
//!   and at most `k` conditional subtractions, all under stated preconditions;
//! * congruence witnesses and congruence preservation under scaling/addition,
//!   plus a bridge to the existing symbolic `ModularCongruence` relation;
//! * conditional correction with an exact step-by-step certificate.
//!
//! The checker structs verify **concrete supplied parameters**: they recompute
//! the exact identities and refuse forged or inconsistent fields with typed
//! [`QuotientRefusal`] errors.  They do not claim a universally quantified HOL
//! theorem; the algebraic derivations are exact algebra over `BigInt` and the
//! preconditions are checked explicitly.

use std::fmt;

use crate::tools::arith_derive::{BasePoly, ModularCongruence, Quantity};
use crate::tools::big_math::BigInt;

fn bi(value: i64) -> BigInt {
    BigInt::from_i64(value)
}

fn one() -> BigInt {
    BigInt::one()
}

fn two() -> BigInt {
    BigInt::from_i64(2)
}

/// Typed refusal from the quotient calculus.  Every failure carries a stable
/// machine-readable variant as well as a human-readable diagnosis.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum QuotientRefusal {
    /// A divisor must be strictly positive.
    NonPositiveDivisor { divisor: BigInt },
    /// A radix base must be at least two.
    InvalidBase { base: BigInt },
    /// A Barrett scale `k` must be at least one.
    InvalidScale { scale: u32 },
    /// A modulus must be strictly positive.
    InvalidModulus { modulus: BigInt },
    /// A nonnegative input was required.
    NegativeInput { role: &'static str, value: BigInt },
    /// An input fell outside a checked precondition interval.
    InputOutOfRange {
        role: &'static str,
        value: BigInt,
        minimum: BigInt,
        maximum_exclusive: BigInt,
    },
    /// A stored certificate field disagrees with the exact recomputation.
    FieldMismatch {
        identity: &'static str,
        field: &'static str,
        expected: BigInt,
        found: BigInt,
    },
    /// A stated remainder is outside `[0, modulus)`.
    RemainderRangeViolation { remainder: BigInt, modulus: BigInt },
    /// The quotient error `q - qhat` is outside the claimed bound.
    QuotientErrorBoundViolation {
        quotient: BigInt,
        q_hat: BigInt,
        lower_delta: BigInt,
        upper_delta: BigInt,
    },
    /// `0 <= x - qhat*m < (k+1)*m` failed.
    RemainderUpperBoundViolation {
        raw: BigInt,
        modulus: BigInt,
        limit_multiplier: u32,
    },
    /// A conditional correction used more than the allowed number of steps.
    CorrectionCountExceeded { count: u32, limit: u32 },
    /// A conditional correction step did not subtract exactly one modulus.
    CorrectionStepMismatch {
        step: usize,
        before: BigInt,
        expected_after: BigInt,
        found_after: BigInt,
    },
    /// A conditional correction stopped while the value was still `>= modulus`.
    CorrectionNonTermination { value: BigInt, modulus: BigInt },
    /// A conditional correction kept subtracting below what the steps claimed.
    CorrectionResultMismatch { expected: BigInt, found: BigInt },
    /// The two sides are not congruent modulo the supplied modulus.
    NotCongruent {
        lhs: BigInt,
        rhs: BigInt,
        modulus: BigInt,
        remainder: BigInt,
    },
    /// A rational linear combination carried a zero denominator.
    ZeroDenominator { index: usize },
    /// The symbolic `ModularCongruence` bridge refused the relation.
    RelationalIr(String),
}

impl fmt::Display for QuotientRefusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            QuotientRefusal::NonPositiveDivisor { divisor } => {
                write!(f, "divisor {divisor} is not strictly positive")
            }
            QuotientRefusal::InvalidBase { base } => {
                write!(f, "radix base {base} is below 2")
            }
            QuotientRefusal::InvalidScale { scale } => {
                write!(f, "Barrett scale k={scale} must be at least 1")
            }
            QuotientRefusal::InvalidModulus { modulus } => {
                write!(f, "modulus {modulus} is not strictly positive")
            }
            QuotientRefusal::NegativeInput { role, value } => {
                write!(f, "{role} must be nonnegative, found {value}")
            }
            QuotientRefusal::InputOutOfRange {
                role,
                value,
                minimum,
                maximum_exclusive,
            } => write!(
                f,
                "{role} value {value} is outside [{minimum}, {maximum_exclusive})"
            ),
            QuotientRefusal::FieldMismatch {
                identity,
                field,
                expected,
                found,
            } => write!(
                f,
                "{identity}: field `{field}` expected {expected}, found {found}"
            ),
            QuotientRefusal::RemainderRangeViolation { remainder, modulus } => write!(
                f,
                "remainder {remainder} is outside [0, {modulus})"
            ),
            QuotientRefusal::QuotientErrorBoundViolation {
                quotient,
                q_hat,
                lower_delta,
                upper_delta,
            } => write!(
                f,
                "quotient error violated: q={quotient}, qhat={q_hat}, required q-{lower_delta} <= qhat <= q-{upper_delta}"
            ),
            QuotientRefusal::RemainderUpperBoundViolation {
                raw,
                modulus,
                limit_multiplier,
            } => write!(
                f,
                "raw remainder {raw} is not in [0, {limit_multiplier}*{modulus})"
            ),
            QuotientRefusal::CorrectionCountExceeded { count, limit } => write!(
                f,
                "conditional correction used {count} steps, limit {limit}"
            ),
            QuotientRefusal::CorrectionStepMismatch {
                step,
                before,
                expected_after,
                found_after,
            } => write!(
                f,
                "correction step {step}: before {before}, expected {expected_after}, found {found_after}"
            ),
            QuotientRefusal::CorrectionNonTermination { value, modulus } => write!(
                f,
                "correction did not terminate: value {value} >= modulus {modulus}"
            ),
            QuotientRefusal::CorrectionResultMismatch { expected, found } => write!(
                f,
                "correction result expected {expected}, found {found}"
            ),
            QuotientRefusal::NotCongruent {
                lhs,
                rhs,
                modulus,
                remainder,
            } => write!(
                f,
                "{lhs} is not congruent to {rhs} modulo {modulus} (remainder {remainder})"
            ),
            QuotientRefusal::ZeroDenominator { index } => {
                write!(f, "linear combination coefficient {index} has zero denominator")
            }
            QuotientRefusal::RelationalIr(message) => {
                write!(f, "symbolic relational IR refused the congruence: {message}")
            }
        }
    }
}

impl std::error::Error for QuotientRefusal {}

/// Exact floor division with the precondition `divisor > 0`.
pub fn floor_division(
    value: &BigInt,
    divisor: &BigInt,
) -> Result<(BigInt, BigInt), QuotientRefusal> {
    if divisor.sign() <= 0 {
        return Err(QuotientRefusal::NonPositiveDivisor {
            divisor: divisor.clone(),
        });
    }
    let (q, r) = value.div_rem_floor(divisor);
    if r.sign() < 0 || r >= *divisor {
        return Err(QuotientRefusal::RemainderRangeViolation {
            remainder: r,
            modulus: divisor.clone(),
        });
    }
    Ok((q, r))
}

/// Exact ceiling division with the precondition `divisor > 0`.
pub fn ceiling_division(
    value: &BigInt,
    divisor: &BigInt,
) -> Result<(BigInt, BigInt), QuotientRefusal> {
    if divisor.sign() <= 0 {
        return Err(QuotientRefusal::NonPositiveDivisor {
            divisor: divisor.clone(),
        });
    }
    let negated = value.neg();
    let (neg_floor, _) = floor_division(&negated, divisor)?;
    let q = neg_floor.neg();
    let r = value.sub(&q.mul(divisor));
    Ok((q, r))
}

/// Exact radix power `base^exponent` for `base >= 2`.
pub fn radix_power(base: &BigInt, exponent: u64) -> Result<BigInt, QuotientRefusal> {
    if base.sign() < 0 || *base < two() {
        return Err(QuotientRefusal::InvalidBase { base: base.clone() });
    }
    Ok(base.pow_u64(exponent))
}

// ---------------------------------------------------------------------------
// Floor / ceiling identities
// ---------------------------------------------------------------------------

/// Exact floor and ceiling division identities for `x = q*p + r` with `p > 0`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DivisionCertificate {
    pub x: BigInt,
    pub divisor: BigInt,
    pub floor_quotient: BigInt,
    pub floor_remainder: BigInt,
    pub ceil_quotient: BigInt,
    pub ceil_remainder: BigInt,
}

impl DivisionCertificate {
    pub fn derive(x: &BigInt, divisor: &BigInt) -> Result<DivisionCertificate, QuotientRefusal> {
        if divisor.sign() <= 0 {
            return Err(QuotientRefusal::NonPositiveDivisor {
                divisor: divisor.clone(),
            });
        }
        let (floor_q, floor_r) = floor_division(x, divisor)?;
        let (ceil_q, ceil_r) = ceiling_division(x, divisor)?;
        let cert = DivisionCertificate {
            x: x.clone(),
            divisor: divisor.clone(),
            floor_quotient: floor_q,
            floor_remainder: floor_r,
            ceil_quotient: ceil_q,
            ceil_remainder: ceil_r,
        };
        cert.check()?;
        Ok(cert)
    }

    /// Check every identity from the supplied fields.
    pub fn check(&self) -> Result<(), QuotientRefusal> {
        if self.divisor.sign() <= 0 {
            return Err(QuotientRefusal::NonPositiveDivisor {
                divisor: self.divisor.clone(),
            });
        }
        let (floor_q, floor_r) = self.x.div_rem_floor(&self.divisor);
        if self.floor_quotient != floor_q {
            return Err(QuotientRefusal::FieldMismatch {
                identity: "floor-division",
                field: "floor_quotient",
                expected: floor_q,
                found: self.floor_quotient.clone(),
            });
        }
        if self.floor_remainder != floor_r {
            return Err(QuotientRefusal::FieldMismatch {
                identity: "floor-division",
                field: "floor_remainder",
                expected: floor_r,
                found: self.floor_remainder.clone(),
            });
        }
        if self.floor_remainder.sign() < 0 || self.floor_remainder >= self.divisor {
            return Err(QuotientRefusal::RemainderRangeViolation {
                remainder: self.floor_remainder.clone(),
                modulus: self.divisor.clone(),
            });
        }
        let reconstructed = self
            .floor_quotient
            .mul(&self.divisor)
            .add(&self.floor_remainder);
        if reconstructed != self.x {
            return Err(QuotientRefusal::FieldMismatch {
                identity: "floor-division",
                field: "x",
                expected: reconstructed,
                found: self.x.clone(),
            });
        }
        let non_zero_remainder = if self.floor_remainder.is_zero() {
            bi(0)
        } else {
            one()
        };
        let expected_ceil_q = self.floor_quotient.add(&non_zero_remainder);
        if self.ceil_quotient != expected_ceil_q {
            return Err(QuotientRefusal::FieldMismatch {
                identity: "ceiling-division",
                field: "ceil_quotient",
                expected: expected_ceil_q,
                found: self.ceil_quotient.clone(),
            });
        }
        let expected_ceil_r = if self.floor_remainder.is_zero() {
            bi(0)
        } else {
            self.floor_remainder.sub(&self.divisor)
        };
        if self.ceil_remainder != expected_ceil_r {
            return Err(QuotientRefusal::FieldMismatch {
                identity: "ceiling-division",
                field: "ceil_remainder",
                expected: expected_ceil_r,
                found: self.ceil_remainder.clone(),
            });
        }
        if self.ceil_remainder <= self.divisor.neg() || self.ceil_remainder.sign() > 0 {
            return Err(QuotientRefusal::RemainderRangeViolation {
                remainder: self.ceil_remainder.clone(),
                modulus: self.divisor.clone(),
            });
        }
        let ceil_reconstructed = self
            .ceil_quotient
            .mul(&self.divisor)
            .add(&self.ceil_remainder);
        if ceil_reconstructed != self.x {
            return Err(QuotientRefusal::FieldMismatch {
                identity: "ceiling-division",
                field: "x",
                expected: ceil_reconstructed,
                found: self.x.clone(),
            });
        }
        // ceil(x/p) = -floor(-x/p).
        let neg_floor = self.x.neg().floor_div(&self.divisor);
        let expected_neg = neg_floor.neg();
        if self.ceil_quotient != expected_neg {
            return Err(QuotientRefusal::FieldMismatch {
                identity: "ceiling-floor-negation",
                field: "ceil_quotient",
                expected: expected_neg,
                found: self.ceil_quotient.clone(),
            });
        }
        // floor(x/p) + ceil(x/p) recovers the non-integer remainder indicator.
        let quotient_sum = self.floor_quotient.add(&self.ceil_quotient);
        let expected_sum = self
            .floor_quotient
            .add(&self.floor_quotient)
            .add(&non_zero_remainder);
        if quotient_sum != expected_sum {
            return Err(QuotientRefusal::FieldMismatch {
                identity: "floor-ceil-sum",
                field: "floor_quotient+ceil_quotient",
                expected: expected_sum,
                found: quotient_sum,
            });
        }
        Ok(())
    }
}

// ---------------------------------------------------------------------------
// Truncation and signed remainder
// ---------------------------------------------------------------------------

/// Truncation-toward-zero and signed remainder relationships.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TruncationCertificate {
    pub x: BigInt,
    pub divisor: BigInt,
    pub floor_quotient: BigInt,
    pub floor_remainder: BigInt,
    pub ceil_quotient: BigInt,
    pub ceil_remainder: BigInt,
    pub trunc_quotient: BigInt,
    pub trunc_remainder: BigInt,
    /// `ceil_remainder - floor_remainder` is `0` or `-divisor`; the
    /// nonnegative difference `floor_remainder - trunc_remainder` is `0` or
    /// `divisor`.
    pub remainder_wrap: BigInt,
}

impl TruncationCertificate {
    pub fn derive(x: &BigInt, divisor: &BigInt) -> Result<TruncationCertificate, QuotientRefusal> {
        if divisor.sign() <= 0 {
            return Err(QuotientRefusal::NonPositiveDivisor {
                divisor: divisor.clone(),
            });
        }
        let floor_cert = DivisionCertificate::derive(x, divisor)?;
        let magnitude = x.abs();
        let (abs_q, abs_r) = floor_division(&magnitude, divisor)?;
        let trunc_q = if x.sign() < 0 { abs_q.neg() } else { abs_q };
        let trunc_r = if x.sign() < 0 { abs_r.neg() } else { abs_r };
        let remainder_wrap = floor_cert.floor_remainder.sub(&trunc_r);
        let cert = TruncationCertificate {
            x: x.clone(),
            divisor: divisor.clone(),
            floor_quotient: floor_cert.floor_quotient,
            floor_remainder: floor_cert.floor_remainder,
            ceil_quotient: floor_cert.ceil_quotient,
            ceil_remainder: floor_cert.ceil_remainder,
            trunc_quotient: trunc_q,
            trunc_remainder: trunc_r,
            remainder_wrap,
        };
        cert.check()?;
        Ok(cert)
    }

    pub fn check(&self) -> Result<(), QuotientRefusal> {
        if self.divisor.sign() <= 0 {
            return Err(QuotientRefusal::NonPositiveDivisor {
                divisor: self.divisor.clone(),
            });
        }
        let floor_cert = DivisionCertificate {
            x: self.x.clone(),
            divisor: self.divisor.clone(),
            floor_quotient: self.floor_quotient.clone(),
            floor_remainder: self.floor_remainder.clone(),
            ceil_quotient: self.ceil_quotient.clone(),
            ceil_remainder: self.ceil_remainder.clone(),
        };
        floor_cert.check()?;
        let reconstructed = self
            .trunc_quotient
            .mul(&self.divisor)
            .add(&self.trunc_remainder);
        if reconstructed != self.x {
            return Err(QuotientRefusal::FieldMismatch {
                identity: "truncation",
                field: "x",
                expected: reconstructed,
                found: self.x.clone(),
            });
        }
        // Truncated remainder has magnitude strictly below the divisor and is
        // zero or has the dividend's sign.
        let abs_r = self.trunc_remainder.abs();
        if abs_r >= self.divisor {
            return Err(QuotientRefusal::RemainderRangeViolation {
                remainder: self.trunc_remainder.clone(),
                modulus: self.divisor.clone(),
            });
        }
        if !self.trunc_remainder.is_zero() && self.trunc_remainder.sign() != self.x.sign() {
            return Err(QuotientRefusal::FieldMismatch {
                identity: "signed-remainder",
                field: "trunc_remainder.sign()",
                expected: bi(self.x.sign() as i64),
                found: bi(self.trunc_remainder.sign() as i64),
            });
        }
        // For nonnegative x truncation is floor division; for negative x it is
        // ceiling division.
        let (expected_q, expected_r) = if self.x.sign() < 0 {
            (&self.ceil_quotient, &self.ceil_remainder)
        } else {
            (&self.floor_quotient, &self.floor_remainder)
        };
        if self.trunc_quotient != *expected_q {
            return Err(QuotientRefusal::FieldMismatch {
                identity: "truncation-vs-floor-ceiling",
                field: "trunc_quotient",
                expected: expected_q.clone(),
                found: self.trunc_quotient.clone(),
            });
        }
        if self.trunc_remainder != *expected_r {
            return Err(QuotientRefusal::FieldMismatch {
                identity: "truncation-vs-floor-ceiling",
                field: "trunc_remainder",
                expected: expected_r.clone(),
                found: self.trunc_remainder.clone(),
            });
        }
        let expected_wrap = self.floor_remainder.sub(&self.trunc_remainder);
        if expected_wrap != bi(0) && expected_wrap != self.divisor {
            return Err(QuotientRefusal::FieldMismatch {
                identity: "remainder-wrap",
                field: "floor_remainder-trunc_remainder",
                expected: self.divisor.clone(),
                found: expected_wrap.clone(),
            });
        }
        if self.remainder_wrap != expected_wrap {
            return Err(QuotientRefusal::FieldMismatch {
                identity: "remainder-wrap",
                field: "remainder_wrap",
                expected: expected_wrap,
                found: self.remainder_wrap.clone(),
            });
        }
        let quotient_delta = self.trunc_quotient.sub(&self.floor_quotient);
        let expected_delta = if expected_wrap.is_zero() {
            bi(0)
        } else {
            one()
        };
        if quotient_delta != expected_delta {
            return Err(QuotientRefusal::FieldMismatch {
                identity: "truncation-vs-floor",
                field: "trunc_quotient-floor_quotient",
                expected: expected_delta,
                found: quotient_delta,
            });
        }
        Ok(())
    }
}

// ---------------------------------------------------------------------------
// Radix decomposition and high-word product
// ---------------------------------------------------------------------------

/// Exact radix split `value = high * base + low` with `0 <= low < base`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RadixSplitCertificate {
    pub value: BigInt,
    pub base: BigInt,
    pub high: BigInt,
    pub low: BigInt,
}

impl RadixSplitCertificate {
    pub fn derive(value: &BigInt, base: &BigInt) -> Result<RadixSplitCertificate, QuotientRefusal> {
        if base.sign() < 0 || *base < two() {
            return Err(QuotientRefusal::InvalidBase { base: base.clone() });
        }
        let (high, low) = floor_division(value, base)?;
        let cert = RadixSplitCertificate {
            value: value.clone(),
            base: base.clone(),
            high,
            low,
        };
        cert.check()?;
        Ok(cert)
    }

    pub fn check(&self) -> Result<(), QuotientRefusal> {
        if self.base.sign() < 0 || self.base < two() {
            return Err(QuotientRefusal::InvalidBase {
                base: self.base.clone(),
            });
        }
        if self.low.sign() < 0 || self.low >= self.base {
            return Err(QuotientRefusal::RemainderRangeViolation {
                remainder: self.low.clone(),
                modulus: self.base.clone(),
            });
        }
        let reconstructed = self.high.mul(&self.base).add(&self.low);
        if reconstructed != self.value {
            return Err(QuotientRefusal::FieldMismatch {
                identity: "radix-split",
                field: "value",
                expected: reconstructed,
                found: self.value.clone(),
            });
        }
        let (expected_high, expected_low) = self.value.div_rem_floor(&self.base);
        if self.high != expected_high {
            return Err(QuotientRefusal::FieldMismatch {
                identity: "radix-split",
                field: "high",
                expected: expected_high,
                found: self.high.clone(),
            });
        }
        if self.low != expected_low {
            return Err(QuotientRefusal::FieldMismatch {
                identity: "radix-split",
                field: "low",
                expected: expected_low,
                found: self.low.clone(),
            });
        }
        Ok(())
    }
}

/// High-word multiplication identity for nonnegative operands:
/// `left * right = product = high * base + low`, with the full cross-term
/// expansion `(lh*B+ll)(rh*B+rl)`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HighWordProductCertificate {
    pub left: BigInt,
    pub right: BigInt,
    pub base: BigInt,
    pub product: BigInt,
    pub high: BigInt,
    pub low: BigInt,
    pub left_high: BigInt,
    pub left_low: BigInt,
    pub right_high: BigInt,
    pub right_low: BigInt,
    pub cross_terms: BigInt,
    pub low_product: BigInt,
}

impl HighWordProductCertificate {
    pub fn derive(
        left: &BigInt,
        right: &BigInt,
        base: &BigInt,
    ) -> Result<HighWordProductCertificate, QuotientRefusal> {
        if base.sign() < 0 || *base < two() {
            return Err(QuotientRefusal::InvalidBase { base: base.clone() });
        }
        if left.sign() < 0 {
            return Err(QuotientRefusal::NegativeInput {
                role: "left",
                value: left.clone(),
            });
        }
        if right.sign() < 0 {
            return Err(QuotientRefusal::NegativeInput {
                role: "right",
                value: right.clone(),
            });
        }
        let left_split = RadixSplitCertificate::derive(left, base)?;
        let right_split = RadixSplitCertificate::derive(right, base)?;
        let product = left.mul(right);
        let product_split = RadixSplitCertificate::derive(&product, base)?;
        let cross_terms = left_split
            .high
            .mul(&right_split.low)
            .add(&left_split.low.mul(&right_split.high));
        let low_product = left_split.low.mul(&right_split.low);
        let cert = HighWordProductCertificate {
            left: left.clone(),
            right: right.clone(),
            base: base.clone(),
            product: product_split.value,
            high: product_split.high,
            low: product_split.low,
            left_high: left_split.high,
            left_low: left_split.low,
            right_high: right_split.high,
            right_low: right_split.low,
            cross_terms,
            low_product,
        };
        cert.check()?;
        Ok(cert)
    }

    pub fn check(&self) -> Result<(), QuotientRefusal> {
        if self.base.sign() < 0 || self.base < two() {
            return Err(QuotientRefusal::InvalidBase {
                base: self.base.clone(),
            });
        }
        for (role, value) in [("left", &self.left), ("right", &self.right)] {
            if value.sign() < 0 {
                return Err(QuotientRefusal::NegativeInput {
                    role,
                    value: value.clone(),
                });
            }
        }
        let product = self.left.mul(&self.right);
        if self.product != product {
            return Err(QuotientRefusal::FieldMismatch {
                identity: "high-word-product",
                field: "product",
                expected: product,
                found: self.product.clone(),
            });
        }
        let left_expected = self.left.div_rem_floor(&self.base);
        let right_expected = self.right.div_rem_floor(&self.base);
        if self.left_high != left_expected.0 || self.left_low != left_expected.1 {
            return Err(QuotientRefusal::FieldMismatch {
                identity: "high-word-product",
                field: "left_split",
                expected: left_expected.0.mul(&self.base).add(&left_expected.1),
                found: self.left_high.mul(&self.base).add(&self.left_low),
            });
        }
        if self.right_high != right_expected.0 || self.right_low != right_expected.1 {
            return Err(QuotientRefusal::FieldMismatch {
                identity: "high-word-product",
                field: "right_split",
                expected: right_expected.0.mul(&self.base).add(&right_expected.1),
                found: self.right_high.mul(&self.base).add(&self.right_low),
            });
        }
        let cross_expected = self
            .left_high
            .mul(&self.right_low)
            .add(&self.left_low.mul(&self.right_high));
        if self.cross_terms != cross_expected {
            return Err(QuotientRefusal::FieldMismatch {
                identity: "high-word-product",
                field: "cross_terms",
                expected: cross_expected,
                found: self.cross_terms.clone(),
            });
        }
        let low_product_expected = self.left_low.mul(&self.right_low);
        if self.low_product != low_product_expected {
            return Err(QuotientRefusal::FieldMismatch {
                identity: "high-word-product",
                field: "low_product",
                expected: low_product_expected,
                found: self.low_product.clone(),
            });
        }
        // Full expansion: lh*rh*B^2 + cross*B + ll*rl = product.
        let base_squared = self.base.mul(&self.base);
        let expanded = self
            .left_high
            .mul(&self.right_high)
            .mul(&base_squared)
            .add(&self.cross_terms.mul(&self.base))
            .add(&self.low_product);
        if expanded != product {
            return Err(QuotientRefusal::FieldMismatch {
                identity: "high-word-product-expansion",
                field: "product",
                expected: expanded,
                found: product,
            });
        }
        // High-word carry: high = lh*rh*B + cross + floor(ll*rl / B).
        let low_carry = self.low_product.floor_div(&self.base);
        let expected_high = self
            .left_high
            .mul(&self.right_high)
            .mul(&self.base)
            .add(&self.cross_terms)
            .add(&low_carry);
        if self.high != expected_high {
            return Err(QuotientRefusal::FieldMismatch {
                identity: "high-word-product",
                field: "high",
                expected: expected_high,
                found: self.high.clone(),
            });
        }
        let expected_low = self.low_product.floor_mod(&self.base);
        if self.low != expected_low {
            return Err(QuotientRefusal::FieldMismatch {
                identity: "high-word-product",
                field: "low",
                expected: expected_low,
                found: self.low.clone(),
            });
        }
        if self.low.sign() < 0 || self.low >= self.base {
            return Err(QuotientRefusal::RemainderRangeViolation {
                remainder: self.low.clone(),
                modulus: self.base.clone(),
            });
        }
        let split_reconstructed = self.high.mul(&self.base).add(&self.low);
        if split_reconstructed != product {
            return Err(QuotientRefusal::FieldMismatch {
                identity: "high-word-product",
                field: "high*base+low",
                expected: product,
                found: split_reconstructed,
            });
        }
        Ok(())
    }
}

// ---------------------------------------------------------------------------
// Congruence witnesses and preservation
// ---------------------------------------------------------------------------

/// A concrete congruence witness `lhs - rhs = modulus * quotient`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CongruenceCertificate {
    pub lhs: BigInt,
    pub rhs: BigInt,
    pub modulus: BigInt,
    pub quotient: BigInt,
    pub remainder: BigInt,
}

impl CongruenceCertificate {
    pub fn derive(
        lhs: &BigInt,
        rhs: &BigInt,
        modulus: &BigInt,
    ) -> Result<CongruenceCertificate, QuotientRefusal> {
        if modulus.sign() <= 0 {
            return Err(QuotientRefusal::InvalidModulus {
                modulus: modulus.clone(),
            });
        }
        let difference = lhs.sub(rhs);
        let (quotient, remainder) = difference.div_rem_floor(modulus);
        if !remainder.is_zero() {
            return Err(QuotientRefusal::NotCongruent {
                lhs: lhs.clone(),
                rhs: rhs.clone(),
                modulus: modulus.clone(),
                remainder,
            });
        }
        Ok(CongruenceCertificate {
            lhs: lhs.clone(),
            rhs: rhs.clone(),
            modulus: modulus.clone(),
            quotient,
            remainder: bi(0),
        })
    }

    pub fn check(&self) -> Result<(), QuotientRefusal> {
        if self.modulus.sign() <= 0 {
            return Err(QuotientRefusal::InvalidModulus {
                modulus: self.modulus.clone(),
            });
        }
        if !self.remainder.is_zero() {
            return Err(QuotientRefusal::FieldMismatch {
                identity: "congruence",
                field: "remainder",
                expected: bi(0),
                found: self.remainder.clone(),
            });
        }
        let difference = self.lhs.sub(&self.rhs);
        let expected = self.modulus.mul(&self.quotient);
        if difference != expected {
            return Err(QuotientRefusal::FieldMismatch {
                identity: "congruence",
                field: "lhs-rhs",
                expected,
                found: difference,
            });
        }
        let (expected_q, expected_r) = difference.div_rem_floor(&self.modulus);
        if !expected_r.is_zero() {
            return Err(QuotientRefusal::NotCongruent {
                lhs: self.lhs.clone(),
                rhs: self.rhs.clone(),
                modulus: self.modulus.clone(),
                remainder: expected_r,
            });
        }
        if self.quotient != expected_q {
            return Err(QuotientRefusal::FieldMismatch {
                identity: "congruence",
                field: "quotient",
                expected: expected_q,
                found: self.quotient.clone(),
            });
        }
        Ok(())
    }
}

/// Congruence preservation: if `source_lhs - source_rhs = m * q`, then
/// `(factor*source_lhs + addend) - (factor*source_rhs + addend) = m * (factor*q)`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CongruencePreservationCertificate {
    pub modulus: BigInt,
    pub source_lhs: BigInt,
    pub source_rhs: BigInt,
    pub source_quotient: BigInt,
    pub factor: BigInt,
    pub addend: BigInt,
    pub result_lhs: BigInt,
    pub result_rhs: BigInt,
    pub result_quotient: BigInt,
}

impl CongruencePreservationCertificate {
    pub fn derive(
        lhs: &BigInt,
        rhs: &BigInt,
        modulus: &BigInt,
        factor: &BigInt,
        addend: &BigInt,
    ) -> Result<CongruencePreservationCertificate, QuotientRefusal> {
        let source = CongruenceCertificate::derive(lhs, rhs, modulus)?;
        let result_lhs = factor.mul(lhs).add(addend);
        let result_rhs = factor.mul(rhs).add(addend);
        let result_quotient = factor.mul(&source.quotient);
        let cert = CongruencePreservationCertificate {
            modulus: modulus.clone(),
            source_lhs: lhs.clone(),
            source_rhs: rhs.clone(),
            source_quotient: source.quotient,
            factor: factor.clone(),
            addend: addend.clone(),
            result_lhs,
            result_rhs,
            result_quotient,
        };
        cert.check()?;
        Ok(cert)
    }

    pub fn check(&self) -> Result<(), QuotientRefusal> {
        let source = CongruenceCertificate {
            lhs: self.source_lhs.clone(),
            rhs: self.source_rhs.clone(),
            modulus: self.modulus.clone(),
            quotient: self.source_quotient.clone(),
            remainder: bi(0),
        };
        source.check()?;
        let expected_lhs = self.factor.mul(&self.source_lhs).add(&self.addend);
        if self.result_lhs != expected_lhs {
            return Err(QuotientRefusal::FieldMismatch {
                identity: "congruence-preservation",
                field: "result_lhs",
                expected: expected_lhs,
                found: self.result_lhs.clone(),
            });
        }
        let expected_rhs = self.factor.mul(&self.source_rhs).add(&self.addend);
        if self.result_rhs != expected_rhs {
            return Err(QuotientRefusal::FieldMismatch {
                identity: "congruence-preservation",
                field: "result_rhs",
                expected: expected_rhs,
                found: self.result_rhs.clone(),
            });
        }
        let expected_quotient = self.factor.mul(&self.source_quotient);
        if self.result_quotient != expected_quotient {
            return Err(QuotientRefusal::FieldMismatch {
                identity: "congruence-preservation",
                field: "result_quotient",
                expected: expected_quotient.clone(),
                found: self.result_quotient.clone(),
            });
        }
        let result = CongruenceCertificate {
            lhs: self.result_lhs.clone(),
            rhs: self.result_rhs.clone(),
            modulus: self.modulus.clone(),
            quotient: self.result_quotient.clone(),
            remainder: bi(0),
        };
        result.check()
    }
}

/// Reuse the existing symbolic `ModularCongruence` relation for exact
/// congruence witness names.  This checks only that the relation is well-formed
/// symbolically; the concrete exact check is [`CongruenceCertificate::check`].
pub fn symbolic_modular_congruence(
    lhs: &str,
    rhs: &str,
    quotient: &str,
    modulus: &BigInt,
) -> Result<ModularCongruence, QuotientRefusal> {
    if modulus.sign() <= 0 {
        return Err(QuotientRefusal::InvalidModulus {
            modulus: modulus.clone(),
        });
    }
    let modulus_poly = BasePoly::from_exact_coeffs(vec![modulus.clone()]);
    ModularCongruence::new(
        Quantity::value(lhs),
        Quantity::value(rhs),
        modulus_poly,
        Quantity::value(quotient),
        None,
    )
    .map_err(|error| QuotientRefusal::RelationalIr(error.to_string()))
}

// ---------------------------------------------------------------------------
// Conditional correction
// ---------------------------------------------------------------------------

/// One conditional subtraction step: `before >= modulus` and
/// `after = before - modulus`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CorrectionStep {
    pub before: BigInt,
    pub after: BigInt,
}

/// Exact conditional correction: subtract `modulus` while the value is at least
/// `modulus`, recording each step and the terminating result.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConditionalCorrectionCertificate {
    pub raw: BigInt,
    pub modulus: BigInt,
    pub steps: Vec<CorrectionStep>,
    pub result: BigInt,
}

impl ConditionalCorrectionCertificate {
    pub fn derive(raw: &BigInt, modulus: &BigInt) -> Result<Self, QuotientRefusal> {
        if modulus.sign() <= 0 {
            return Err(QuotientRefusal::InvalidModulus {
                modulus: modulus.clone(),
            });
        }
        if raw.sign() < 0 {
            return Err(QuotientRefusal::NegativeInput {
                role: "raw",
                value: raw.clone(),
            });
        }
        let mut steps = Vec::new();
        let mut current = raw.clone();
        while current >= *modulus {
            let next = current.sub(modulus);
            steps.push(CorrectionStep {
                before: current,
                after: next.clone(),
            });
            current = next;
        }
        let cert = ConditionalCorrectionCertificate {
            raw: raw.clone(),
            modulus: modulus.clone(),
            steps,
            result: current,
        };
        cert.check()?;
        Ok(cert)
    }

    pub fn count(&self) -> u32 {
        self.steps.len() as u32
    }

    pub fn check(&self) -> Result<(), QuotientRefusal> {
        if self.modulus.sign() <= 0 {
            return Err(QuotientRefusal::InvalidModulus {
                modulus: self.modulus.clone(),
            });
        }
        if self.raw.sign() < 0 {
            return Err(QuotientRefusal::NegativeInput {
                role: "raw",
                value: self.raw.clone(),
            });
        }
        let mut current = self.raw.clone();
        for (index, step) in self.steps.iter().enumerate() {
            if step.before != current {
                return Err(QuotientRefusal::CorrectionStepMismatch {
                    step: index,
                    before: current.clone(),
                    expected_after: step.before.clone(),
                    found_after: step.before.clone(),
                });
            }
            if current < self.modulus {
                return Err(QuotientRefusal::CorrectionNonTermination {
                    value: current,
                    modulus: self.modulus.clone(),
                });
            }
            let expected_after = current.sub(&self.modulus);
            if step.after != expected_after {
                return Err(QuotientRefusal::CorrectionStepMismatch {
                    step: index,
                    before: current,
                    expected_after,
                    found_after: step.after.clone(),
                });
            }
            current = step.after.clone();
        }
        if current >= self.modulus {
            return Err(QuotientRefusal::CorrectionNonTermination {
                value: current,
                modulus: self.modulus.clone(),
            });
        }
        if self.result != current {
            return Err(QuotientRefusal::CorrectionResultMismatch {
                expected: current,
                found: self.result.clone(),
            });
        }
        // Independently derive the exact number of subtractions.
        let expected_steps = self.raw.div_rem_floor(&self.modulus).0;
        if expected_steps != bi(self.steps.len() as i64) {
            return Err(QuotientRefusal::CorrectionResultMismatch {
                expected: expected_steps,
                found: bi(self.steps.len() as i64),
            });
        }
        Ok(())
    }
}

// ---------------------------------------------------------------------------
// Barrett-style reciprocal approximation
// ---------------------------------------------------------------------------

/// Exact Barrett-style reciprocal approximation certificate for supplied
/// parameters `(base, scale, modulus, x)`.
///
/// Preconditions checked by [`BarrettCertificate::check`]:
/// `base >= 2`, `scale = k >= 1`, `modulus > 0`, `0 <= x < base^(2k)`.
/// Under these preconditions exact algebra gives `q - k <= qhat <= q` and
/// `0 <= x - qhat*modulus < (k+1)*modulus`, hence at most `k` conditional
/// subtractions.  This is a concrete verification of the supplied certificate,
/// not a universally quantified theorem.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BarrettCertificate {
    pub base: BigInt,
    pub scale: u32,
    pub modulus: BigInt,
    pub x: BigInt,
    pub reciprocal: BigInt,
    pub q_hat: BigInt,
    pub true_quotient: BigInt,
    pub true_remainder: BigInt,
    pub r0: BigInt,
    pub quotient_error: BigInt,
    pub correction: ConditionalCorrectionCertificate,
}

impl BarrettCertificate {
    pub fn derive(
        base: &BigInt,
        scale: u32,
        modulus: &BigInt,
        x: &BigInt,
    ) -> Result<BarrettCertificate, QuotientRefusal> {
        if base.sign() < 0 || *base < two() {
            return Err(QuotientRefusal::InvalidBase { base: base.clone() });
        }
        if scale == 0 {
            return Err(QuotientRefusal::InvalidScale { scale });
        }
        if modulus.sign() <= 0 {
            return Err(QuotientRefusal::InvalidModulus {
                modulus: modulus.clone(),
            });
        }
        if x.sign() < 0 {
            return Err(QuotientRefusal::NegativeInput {
                role: "x",
                value: x.clone(),
            });
        }
        let power = radix_power(base, 2 * scale as u64)?;
        if *x >= power {
            return Err(QuotientRefusal::InputOutOfRange {
                role: "x",
                value: x.clone(),
                minimum: bi(0),
                maximum_exclusive: power,
            });
        }
        let (reciprocal, _) = floor_division(&power, modulus)?;
        let (q_hat, _) = floor_division(&x.mul(&reciprocal), &power)?;
        let (true_quotient, true_remainder) = floor_division(x, modulus)?;
        let quotient_error = true_quotient.sub(&q_hat);
        if quotient_error.sign() < 0 || quotient_error > bi(scale as i64) {
            return Err(QuotientRefusal::QuotientErrorBoundViolation {
                quotient: true_quotient,
                q_hat,
                lower_delta: bi(scale as i64),
                upper_delta: bi(0),
            });
        }
        let r0 = x.sub(&q_hat.mul(modulus));
        let limit = modulus.mul(&bi(scale as i64 + 1));
        if r0.sign() < 0 || r0 >= limit {
            return Err(QuotientRefusal::RemainderUpperBoundViolation {
                raw: r0,
                modulus: modulus.clone(),
                limit_multiplier: scale + 1,
            });
        }
        let correction = ConditionalCorrectionCertificate::derive(&r0, modulus)?;
        if correction.count() > scale {
            return Err(QuotientRefusal::CorrectionCountExceeded {
                count: correction.count(),
                limit: scale,
            });
        }
        let cert = BarrettCertificate {
            base: base.clone(),
            scale,
            modulus: modulus.clone(),
            x: x.clone(),
            reciprocal,
            q_hat,
            true_quotient,
            true_remainder,
            r0,
            quotient_error,
            correction,
        };
        cert.check()?;
        Ok(cert)
    }

    /// Independently verify all preconditions and identities of a supplied
    /// certificate.
    pub fn check(&self) -> Result<(), QuotientRefusal> {
        if self.base.sign() < 0 || self.base < two() {
            return Err(QuotientRefusal::InvalidBase {
                base: self.base.clone(),
            });
        }
        if self.scale == 0 {
            return Err(QuotientRefusal::InvalidScale { scale: self.scale });
        }
        if self.modulus.sign() <= 0 {
            return Err(QuotientRefusal::InvalidModulus {
                modulus: self.modulus.clone(),
            });
        }
        if self.x.sign() < 0 {
            return Err(QuotientRefusal::NegativeInput {
                role: "x",
                value: self.x.clone(),
            });
        }
        let power = radix_power(&self.base, 2 * self.scale as u64)?;
        if self.x >= power {
            return Err(QuotientRefusal::InputOutOfRange {
                role: "x",
                value: self.x.clone(),
                minimum: bi(0),
                maximum_exclusive: power.clone(),
            });
        }
        let (expected_reciprocal, _) = floor_division(&power, &self.modulus)?;
        if self.reciprocal != expected_reciprocal {
            return Err(QuotientRefusal::FieldMismatch {
                identity: "barrett-reciprocal",
                field: "mu",
                expected: expected_reciprocal,
                found: self.reciprocal.clone(),
            });
        }
        let (expected_q_hat, _) = floor_division(&self.x.mul(&self.reciprocal), &power)?;
        if self.q_hat != expected_q_hat {
            return Err(QuotientRefusal::FieldMismatch {
                identity: "barrett-estimator",
                field: "q_hat",
                expected: expected_q_hat,
                found: self.q_hat.clone(),
            });
        }
        let (expected_q, expected_r) = floor_division(&self.x, &self.modulus)?;
        if self.true_quotient != expected_q {
            return Err(QuotientRefusal::FieldMismatch {
                identity: "barrett-division",
                field: "quotient",
                expected: expected_q,
                found: self.true_quotient.clone(),
            });
        }
        if self.true_remainder != expected_r {
            return Err(QuotientRefusal::FieldMismatch {
                identity: "barrett-division",
                field: "remainder",
                expected: expected_r,
                found: self.true_remainder.clone(),
            });
        }
        if self.true_remainder.sign() < 0 || self.true_remainder >= self.modulus {
            return Err(QuotientRefusal::RemainderRangeViolation {
                remainder: self.true_remainder.clone(),
                modulus: self.modulus.clone(),
            });
        }
        let reconstructed = self
            .true_quotient
            .mul(&self.modulus)
            .add(&self.true_remainder);
        if reconstructed != self.x {
            return Err(QuotientRefusal::FieldMismatch {
                identity: "barrett-division",
                field: "x",
                expected: reconstructed,
                found: self.x.clone(),
            });
        }
        let expected_error = self.true_quotient.sub(&self.q_hat);
        if self.quotient_error != expected_error {
            return Err(QuotientRefusal::FieldMismatch {
                identity: "barrett-error",
                field: "quotient_error",
                expected: expected_error.clone(),
                found: self.quotient_error.clone(),
            });
        }
        let scale_big = bi(self.scale as i64);
        let lower_qhat = self.true_quotient.sub(&scale_big);
        if self.q_hat < lower_qhat || self.q_hat > self.true_quotient {
            return Err(QuotientRefusal::QuotientErrorBoundViolation {
                quotient: self.true_quotient.clone(),
                q_hat: self.q_hat.clone(),
                lower_delta: scale_big.clone(),
                upper_delta: bi(0),
            });
        }
        if expected_error.sign() < 0 || expected_error > scale_big {
            return Err(QuotientRefusal::QuotientErrorBoundViolation {
                quotient: self.true_quotient.clone(),
                q_hat: self.q_hat.clone(),
                lower_delta: scale_big,
                upper_delta: bi(0),
            });
        }
        let expected_r0 = self.x.sub(&self.q_hat.mul(&self.modulus));
        if self.r0 != expected_r0 {
            return Err(QuotientRefusal::FieldMismatch {
                identity: "barrett-remainder-bound",
                field: "r0",
                expected: expected_r0,
                found: self.r0.clone(),
            });
        }
        let limit = self.modulus.mul(&bi(self.scale as i64 + 1));
        if self.r0.sign() < 0 || self.r0 >= limit {
            return Err(QuotientRefusal::RemainderUpperBoundViolation {
                raw: self.r0.clone(),
                modulus: self.modulus.clone(),
                limit_multiplier: self.scale + 1,
            });
        }
        if self.correction.raw != self.r0 || self.correction.modulus != self.modulus {
            return Err(QuotientRefusal::FieldMismatch {
                identity: "barrett-correction",
                field: "raw/modulus",
                expected: self.r0.clone(),
                found: self.correction.raw.clone(),
            });
        }
        self.correction.check()?;
        if self.correction.count() > self.scale {
            return Err(QuotientRefusal::CorrectionCountExceeded {
                count: self.correction.count(),
                limit: self.scale,
            });
        }
        if self.correction.result != self.true_remainder {
            return Err(QuotientRefusal::CorrectionResultMismatch {
                expected: self.true_remainder.clone(),
                found: self.correction.result.clone(),
            });
        }
        let expected_quotient = self.q_hat.add(&bi(self.correction.count() as i64));
        if expected_quotient != self.true_quotient {
            return Err(QuotientRefusal::FieldMismatch {
                identity: "barrett-correction",
                field: "q_hat+subtractions",
                expected: expected_quotient,
                found: self.true_quotient.clone(),
            });
        }
        let corrected = self.correction.result.clone();
        let recomposed = self
            .q_hat
            .add(&bi(self.correction.count() as i64))
            .mul(&self.modulus)
            .add(&corrected);
        if recomposed != self.x {
            return Err(QuotientRefusal::FieldMismatch {
                identity: "barrett-recomposition",
                field: "x",
                expected: recomposed,
                found: self.x.clone(),
            });
        }
        Ok(())
    }
}

/// Convenience wrapper: derive a Barrett certificate and return a compact JSON
/// summary object (used by the CLI and measurements).
pub fn barrett_summary(cert: &BarrettCertificate) -> crate::tools::json::Json {
    use crate::tools::json::Json;
    let mut obj = std::collections::BTreeMap::new();
    obj.insert("base".to_string(), Json::Str(cert.base.to_string()));
    obj.insert("scale".to_string(), Json::UInt(cert.scale as u64));
    obj.insert("modulus".to_string(), Json::Str(cert.modulus.to_string()));
    obj.insert("x".to_string(), Json::Str(cert.x.to_string()));
    obj.insert("mu".to_string(), Json::Str(cert.reciprocal.to_string()));
    obj.insert("q_hat".to_string(), Json::Str(cert.q_hat.to_string()));
    obj.insert(
        "quotient".to_string(),
        Json::Str(cert.true_quotient.to_string()),
    );
    obj.insert(
        "remainder".to_string(),
        Json::Str(cert.true_remainder.to_string()),
    );
    obj.insert("r0".to_string(), Json::Str(cert.r0.to_string()));
    obj.insert(
        "quotient_error".to_string(),
        Json::Str(cert.quotient_error.to_string()),
    );
    obj.insert(
        "conditional_subtractions".to_string(),
        Json::UInt(cert.correction.count() as u64),
    );
    Json::Obj(obj)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn division_and_truncation_certificates_hold_for_signed_inputs() {
        for (x, p) in [(7, 3), (-7, 3), (-6, 3), (0, 5), (15, 4), (-15, 4)] {
            let x = bi(x);
            let p = bi(p);
            let division = DivisionCertificate::derive(&x, &p).expect("division");
            division.check().expect("division check");
            let trunc = TruncationCertificate::derive(&x, &p).expect("truncation");
            trunc.check().expect("truncation check");
        }
    }

    #[test]
    fn barrett_certificate_checks_and_refuses_tampering() {
        let base = bi(8);
        let modulus = bi(17);
        let x = bi(2703);
        let cert = BarrettCertificate::derive(&base, 2, &modulus, &x).expect("barrett");
        cert.check().expect("barrett check");
        let mut tampered = cert.clone();
        tampered.q_hat = tampered.q_hat.add(&one());
        assert!(matches!(
            tampered.check(),
            Err(QuotientRefusal::QuotientErrorBoundViolation { .. })
                | Err(QuotientRefusal::FieldMismatch { .. })
        ));
        assert_eq!(
            BarrettCertificate::derive(&base, 0, &modulus, &x),
            Err(QuotientRefusal::InvalidScale { scale: 0 })
        );
    }
}

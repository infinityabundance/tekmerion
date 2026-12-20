//! Exact arbitrary-precision integer/rational helpers shared by the
//! T11.131.7c arithmetic ports. **Not on the verdict path.**
//!
//! The integer type delegates to [`ExactInt`](crate::tools::arith_derive::exact_int::ExactInt)
//! and adds Python-compatible floor division, shifts, parsing and formatting.
//! [`BigRat`] is a normalized rational built on it.

use crate::tools::arith_derive::exact_int::ExactInt;

pub type BigInt = ExactInt;

/// Parse a decimal integer (optional `-`, no whitespace).
pub fn parse_decimal(text: &str) -> Option<BigInt> {
    BigInt::from_decimal(text)
}

/// Normalized rational number with strictly positive denominator.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BigRat {
    num: BigInt,
    den: BigInt,
}

impl BigRat {
    pub fn zero() -> BigRat {
        BigRat {
            num: BigInt::zero(),
            den: BigInt::one(),
        }
    }

    pub fn one() -> BigRat {
        BigRat {
            num: BigInt::one(),
            den: BigInt::one(),
        }
    }

    pub fn from_i64(value: i64) -> BigRat {
        BigRat::from_int(&BigInt::from_i64(value))
    }

    pub fn from_int(value: &BigInt) -> BigRat {
        BigRat {
            num: value.clone(),
            den: BigInt::one(),
        }
    }

    pub fn new(mut num: BigInt, mut den: BigInt) -> BigRat {
        assert!(!den.is_zero(), "rational with zero denominator");
        if den.sign() < 0 {
            num = num.neg();
            den = den.neg();
        }
        if num.is_zero() {
            return BigRat::zero();
        }
        let gcd = num.abs().gcd_value(&den);
        if !gcd.is_one_public() {
            num = num.div_rem_floor(&gcd).0;
            den = den.div_rem_floor(&gcd).0;
        }
        BigRat { num, den }
    }

    pub fn numerator(&self) -> &BigInt {
        &self.num
    }

    pub fn denominator(&self) -> &BigInt {
        &self.den
    }

    pub fn is_zero(&self) -> bool {
        self.num.is_zero()
    }

    pub fn is_negative(&self) -> bool {
        self.num.sign() < 0
    }

    pub fn neg(&self) -> BigRat {
        BigRat {
            num: self.num.neg(),
            den: self.den.clone(),
        }
    }

    pub fn add(&self, other: &BigRat) -> BigRat {
        let num = self.num.mul(&other.den).add(&other.num.mul(&self.den));
        let den = self.den.mul(&other.den);
        BigRat::new(num, den)
    }

    pub fn sub(&self, other: &BigRat) -> BigRat {
        self.add(&other.neg())
    }

    pub fn mul(&self, other: &BigRat) -> BigRat {
        BigRat::new(self.num.mul(&other.num), self.den.mul(&other.den))
    }

    pub fn div(&self, other: &BigRat) -> BigRat {
        assert!(!other.is_zero(), "division by zero rational");
        BigRat::new(self.num.mul(&other.den), self.den.mul(&other.num))
    }

    pub fn scale_int(&self, scalar: &BigInt) -> BigRat {
        BigRat::new(self.num.mul(scalar), self.den.clone())
    }

    /// Python `f"{numerator}/{denominator}"`.
    pub fn token(&self) -> String {
        format!("{}/{}", self.num, self.den)
    }
}

impl Ord for BigRat {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        // Denominators are positive.
        self.num.mul(&other.den).cmp(&other.num.mul(&self.den))
    }
}

impl PartialOrd for BigRat {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

impl std::fmt::Display for BigRat {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}/{}", self.num, self.den)
    }
}

trait ExactIntExt {
    fn is_one_public(&self) -> bool;
}

impl ExactIntExt for BigInt {
    fn is_one_public(&self) -> bool {
        *self == BigInt::one()
    }
}

/// Python `math.gcd` for nonnegative big integers.
pub fn gcd(a: &BigInt, b: &BigInt) -> BigInt {
    a.gcd_value(b)
}

/// Exact `(q, r)` of Python `divmod(x, p)` for p > 0.
pub fn divmod(x: &BigInt, p: &BigInt) -> (BigInt, BigInt) {
    x.div_rem_floor(p)
}

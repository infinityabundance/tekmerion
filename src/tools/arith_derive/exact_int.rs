//! Exact arbitrary-precision integers.
//!
//! This module has no dependency on any other `arith_derive` module.  It is the
//! arithmetic kernel the certificate checker and the coefficient algebra share.

use std::cmp::Ordering;

/// A signed arbitrary-precision integer, little-endian `u64` limbs.
///
/// The representation is canonical: `limbs` has no trailing zero limb and a
/// zero value has no limbs and is never negative.  Every operation is exact —
/// there is no wrapping or checked-width path — so a certificate cannot accept
/// an identity that holds only modulo `2^64`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ExactInt {
    negative: bool,
    limbs: Vec<u64>,
}

impl ExactInt {
    /// Zero.
    pub fn zero() -> ExactInt {
        ExactInt::default()
    }

    /// One.
    pub fn one() -> ExactInt {
        ExactInt::from_i64(1)
    }

    /// The exact integer equal to `value`.
    pub fn from_i64(value: i64) -> ExactInt {
        ExactInt::new(value < 0, vec![value.unsigned_abs()])
    }

    /// The exact integer equal to `value`.
    pub fn from_u128(value: u128) -> ExactInt {
        ExactInt::new(false, vec![value as u64, (value >> 64) as u64])
    }

    fn new(negative: bool, limbs: Vec<u64>) -> ExactInt {
        let limbs = normalize_limbs(limbs);
        ExactInt {
            negative: negative && !limbs.is_empty(),
            limbs,
        }
    }

    pub fn is_zero(&self) -> bool {
        self.limbs.is_empty()
    }

    /// `-1`, `0` or `1`.
    pub fn sign(&self) -> i8 {
        if self.limbs.is_empty() {
            0
        } else if self.negative {
            -1
        } else {
            1
        }
    }

    pub fn is_negative(&self) -> bool {
        self.negative
    }

    pub(crate) fn is_one(&self) -> bool {
        !self.negative && self.limbs.as_slice() == [1]
    }

    pub(crate) fn is_minus_one(&self) -> bool {
        self.negative && self.limbs.as_slice() == [1]
    }

    /// The magnitude.
    pub fn abs(&self) -> ExactInt {
        ExactInt {
            negative: false,
            limbs: self.limbs.clone(),
        }
    }

    pub fn neg(&self) -> ExactInt {
        ExactInt {
            negative: !self.negative && !self.limbs.is_empty(),
            limbs: self.limbs.clone(),
        }
    }

    pub fn add(&self, other: &ExactInt) -> ExactInt {
        if self.negative == other.negative {
            ExactInt::new(self.negative, add_mag(&self.limbs, &other.limbs))
        } else {
            match cmp_mag(&self.limbs, &other.limbs) {
                Ordering::Equal => ExactInt::zero(),
                Ordering::Greater => {
                    ExactInt::new(self.negative, sub_mag(&self.limbs, &other.limbs))
                }
                Ordering::Less => ExactInt::new(other.negative, sub_mag(&other.limbs, &self.limbs)),
            }
        }
    }

    pub fn sub(&self, other: &ExactInt) -> ExactInt {
        self.add(&other.neg())
    }

    pub fn mul(&self, other: &ExactInt) -> ExactInt {
        if self.is_zero() || other.is_zero() {
            return ExactInt::zero();
        }
        ExactInt::new(
            self.negative != other.negative,
            mul_mag(&self.limbs, &other.limbs),
        )
    }

    /// The exact quotient, or `None` when `divisor` does not divide `self`.
    pub(crate) fn div_exact(&self, divisor: &ExactInt) -> Option<ExactInt> {
        if divisor.is_zero() {
            return None;
        }
        let (quotient, remainder) = div_rem_mag(&self.limbs, &divisor.limbs);
        if !remainder.is_empty() {
            return None;
        }
        Some(ExactInt::new(self.negative != divisor.negative, quotient))
    }

    /// Floor division of two nonnegative values: `Some(self div divisor)` with the
    /// remainder discarded, or `None` for a negative operand or a zero divisor.
    /// Used to compute an exact `floor(R / B^p)` terminal carry.
    pub(crate) fn div_floor(&self, divisor: &ExactInt) -> Option<ExactInt> {
        if self.negative || divisor.negative || divisor.is_zero() {
            return None;
        }
        let (quotient, _) = div_rem_mag(&self.limbs, &divisor.limbs);
        Some(ExactInt::new(false, quotient))
    }

    /// The positive greatest common divisor (`0` when both are zero).
    pub(crate) fn gcd(&self, other: &ExactInt) -> ExactInt {
        let mut a = self.abs();
        let mut b = other.abs();
        while !b.is_zero() {
            let (_, remainder) = div_rem_mag(&a.limbs, &b.limbs);
            a = b;
            b = ExactInt::new(false, remainder);
        }
        a
    }
}

impl Ord for ExactInt {
    fn cmp(&self, other: &Self) -> Ordering {
        match (self.sign(), other.sign()) {
            (a, b) if a != b => a.cmp(&b),
            (1, 1) => cmp_mag(&self.limbs, &other.limbs),
            (-1, -1) => cmp_mag(&other.limbs, &self.limbs),
            _ => Ordering::Equal,
        }
    }
}

impl PartialOrd for ExactInt {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl std::fmt::Display for ExactInt {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        if self.limbs.is_empty() {
            return f.write_str("0");
        }
        const CHUNK: u64 = 10_000_000_000_000_000_000;
        let mut limbs = self.limbs.clone();
        let mut chunks = Vec::new();
        while !limbs.is_empty() {
            let (quotient, remainder) = div_rem_u64(&limbs, CHUNK);
            chunks.push(remainder);
            limbs = quotient;
        }
        let mut out = String::new();
        if self.negative {
            out.push('-');
        }
        if let Some((&most, rest)) = chunks.split_last() {
            out.push_str(&most.to_string());
            for chunk in rest.iter().rev() {
                out.push_str(&format!("{chunk:019}"));
            }
        }
        f.write_str(&out)
    }
}

fn stripped(limbs: &[u64]) -> &[u64] {
    let mut len = limbs.len();
    while len > 0 && limbs[len - 1] == 0 {
        len -= 1;
    }
    &limbs[..len]
}

fn normalize_limbs(mut limbs: Vec<u64>) -> Vec<u64> {
    while limbs.last() == Some(&0) {
        limbs.pop();
    }
    limbs
}

fn cmp_mag(a: &[u64], b: &[u64]) -> Ordering {
    let (a, b) = (stripped(a), stripped(b));
    if a.len() != b.len() {
        return a.len().cmp(&b.len());
    }
    for i in (0..a.len()).rev() {
        if a[i] != b[i] {
            return a[i].cmp(&b[i]);
        }
    }
    Ordering::Equal
}

fn add_mag(a: &[u64], b: &[u64]) -> Vec<u64> {
    let n = a.len().max(b.len());
    let mut out = Vec::with_capacity(n + 1);
    let mut carry = 0u128;
    for i in 0..n {
        let sum =
            a.get(i).copied().unwrap_or(0) as u128 + b.get(i).copied().unwrap_or(0) as u128 + carry;
        out.push(sum as u64);
        carry = sum >> 64;
    }
    if carry != 0 {
        out.push(carry as u64);
    }
    normalize_limbs(out)
}

/// `a - b`, requiring `a >= b`.
fn sub_mag(a: &[u64], b: &[u64]) -> Vec<u64> {
    let mut out = Vec::with_capacity(a.len());
    let mut borrow = 0i128;
    for (i, &limb) in a.iter().enumerate() {
        let difference = limb as i128 - b.get(i).copied().unwrap_or(0) as i128 - borrow;
        if difference < 0 {
            out.push((difference + (1i128 << 64)) as u64);
            borrow = 1;
        } else {
            out.push(difference as u64);
            borrow = 0;
        }
    }
    debug_assert_eq!(borrow, 0, "sub_mag requires a >= b");
    normalize_limbs(out)
}

fn mul_mag(a: &[u64], b: &[u64]) -> Vec<u64> {
    let (a, b) = (stripped(a), stripped(b));
    if a.is_empty() || b.is_empty() {
        return Vec::new();
    }
    let mut out = vec![0u64; a.len() + b.len() + 1];
    for (i, &left) in a.iter().enumerate() {
        let mut carry = 0u128;
        for (j, &right) in b.iter().enumerate() {
            let sum = out[i + j] as u128 + left as u128 * right as u128 + carry;
            out[i + j] = sum as u64;
            carry = sum >> 64;
        }
        let mut k = i + b.len();
        while carry != 0 {
            let sum = out[k] as u128 + carry;
            out[k] = sum as u64;
            carry = sum >> 64;
            k += 1;
        }
    }
    normalize_limbs(out)
}

/// Divide magnitudes, returning `(quotient, remainder)`.
fn div_rem_mag(a: &[u64], b: &[u64]) -> (Vec<u64>, Vec<u64>) {
    let a = stripped(a);
    let b = stripped(b);
    assert!(!b.is_empty(), "division by zero");
    if cmp_mag(a, b) == Ordering::Less {
        return (Vec::new(), a.to_vec());
    }
    let mut quotient = vec![0u64; a.len()];
    let mut remainder: Vec<u64> = Vec::new();
    for bit in (0..a.len() * 64).rev() {
        // remainder = 2 * remainder + bit(a, bit)
        let mut carry = 0u64;
        for limb in remainder.iter_mut() {
            let high = *limb >> 63;
            *limb = (*limb << 1) | carry;
            carry = high;
        }
        if carry != 0 {
            remainder.push(carry);
        }
        if (a[bit / 64] >> (bit % 64)) & 1 == 1 {
            if remainder.is_empty() {
                remainder.push(1);
            } else {
                remainder[0] |= 1;
            }
        }
        if cmp_mag(&remainder, b) != Ordering::Less {
            remainder = sub_mag(&remainder, b);
            quotient[bit / 64] |= 1u64 << (bit % 64);
        }
    }
    (normalize_limbs(quotient), normalize_limbs(remainder))
}

/// Divide a magnitude by a single `u64`, returning `(quotient, remainder)`.
fn div_rem_u64(limbs: &[u64], divisor: u64) -> (Vec<u64>, u64) {
    let mut quotient = vec![0u64; limbs.len()];
    let mut remainder = 0u128;
    for (i, &limb) in limbs.iter().enumerate().rev() {
        let current = (remainder << 64) | limb as u128;
        quotient[i] = (current / divisor as u128) as u64;
        remainder = current % divisor as u128;
    }
    (normalize_limbs(quotient), remainder as u64)
}

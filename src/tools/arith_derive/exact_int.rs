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

    /// Public wrapper for the positive greatest common divisor.
    pub fn gcd_value(&self, other: &ExactInt) -> ExactInt {
        self.gcd(other)
    }

    /// Python `int(text, 10)` for an optionally signed decimal string with no
    /// whitespace. Leading zeros are accepted; an empty or malformed string is
    /// refused.
    pub fn from_decimal(text: &str) -> Option<ExactInt> {
        if text.is_empty() {
            return None;
        }
        let (negative, digits) = if let Some(rest) = text.strip_prefix('-') {
            (true, rest)
        } else if let Some(rest) = text.strip_prefix('+') {
            (false, rest)
        } else {
            (false, text)
        };
        if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        let mut limbs: Vec<u64> = Vec::new();
        let bytes = digits.as_bytes();
        let mut start = 0usize;
        let first_len = if bytes.len() % 9 == 0 {
            9
        } else {
            bytes.len() % 9
        };
        let mut take = |chunk: &[u8]| {
            let mut factor = 1u64;
            let mut value = 0u64;
            for &b in chunk.iter().rev() {
                value += (b - b'0') as u64 * factor;
                factor *= 10;
            }
            mul_small_mag(&mut limbs, factor);
            add_small_mag(&mut limbs, value);
        };
        take(&bytes[start..start + first_len]);
        start += first_len;
        while start < bytes.len() {
            take(&bytes[start..start + 9]);
            start += 9;
        }
        let normalized = normalize_limbs(limbs);
        Some(ExactInt::new(negative, normalized))
    }

    /// Python `int.bit_length()` (magnitude bit length; `0` is zero).
    pub fn bit_length(&self) -> u64 {
        match self.limbs.last() {
            Some(&top) => (self.limbs.len() as u64 - 1) * 64 + (64 - top.leading_zeros() as u64),
            None => 0,
        }
    }

    pub fn is_even(&self) -> bool {
        self.limbs.first().map(|l| l & 1 == 0).unwrap_or(true)
    }

    /// Python `self & 1` (bitwise on two's complement, so `-1 & 1 == 1`).
    pub fn bit_and_one(&self) -> bool {
        if self.negative {
            // floor(-x) is odd exactly when x is odd, since two's complement
            // negation flips the low bit too: -odd is odd, -even is even.
            !self.is_even()
        } else {
            !self.is_even()
        }
    }

    pub fn shl(&self, bits: u64) -> ExactInt {
        if self.limbs.is_empty() {
            return ExactInt::zero();
        }
        let limb_shift = (bits / 64) as usize;
        let bit_shift = (bits % 64) as u32;
        let mut out = vec![0u64; limb_shift];
        let mut carry = 0u64;
        for &limb in &self.limbs {
            if bit_shift == 0 {
                out.push(limb);
            } else {
                out.push((limb << bit_shift) | carry);
                carry = limb >> (64 - bit_shift);
            }
        }
        if bit_shift != 0 && carry != 0 {
            out.push(carry);
        }
        ExactInt::new(self.negative, out)
    }

    /// Floor division truncating toward negative infinity and remainder with
    /// the divisor's sign (Python `divmod`). The divisor must be nonzero.
    pub fn div_rem_floor(&self, divisor: &ExactInt) -> (ExactInt, ExactInt) {
        assert!(!divisor.is_zero(), "division by zero");
        let (q_mag, r_mag) = div_rem_mag(&self.limbs, &divisor.limbs);
        let same_sign = self.negative == divisor.negative;
        let mut q = ExactInt::new(!same_sign, q_mag);
        let mut r = ExactInt::new(self.negative, r_mag);
        if !r.is_zero() && r.negative != divisor.negative {
            q = q.sub(&ExactInt::one());
            r = r.add(divisor);
        }
        (q, r)
    }

    pub fn floor_div(&self, divisor: &ExactInt) -> ExactInt {
        self.div_rem_floor(divisor).0
    }

    pub fn floor_mod(&self, divisor: &ExactInt) -> ExactInt {
        self.div_rem_floor(divisor).1
    }

    /// Python `self >> bits` (floor division by `2^bits`).
    pub fn shr_floor(&self, bits: u64) -> ExactInt {
        if bits == 0 {
            return self.clone();
        }
        let power = ExactInt::one().shl(bits);
        self.floor_div(&power)
    }

    pub fn to_i64(&self) -> Option<i64> {
        if self.limbs.len() > 1 {
            return None;
        }
        let magnitude = self.limbs.first().copied().unwrap_or(0);
        if self.negative {
            if magnitude == 1u64 << 63 {
                Some(i64::MIN)
            } else if magnitude <= i64::MAX as u64 {
                Some(-(magnitude as i64))
            } else {
                None
            }
        } else if magnitude <= i64::MAX as u64 {
            Some(magnitude as i64)
        } else {
            None
        }
    }

    pub fn to_u64(&self) -> Option<u64> {
        if self.negative || self.limbs.len() > 1 {
            return None;
        }
        Some(self.limbs.first().copied().unwrap_or(0))
    }

    pub fn pow_u64(&self, mut exponent: u64) -> ExactInt {
        let mut result = ExactInt::one();
        let mut factor = self.clone();
        while exponent > 0 {
            if exponent & 1 == 1 {
                result = result.mul(&factor);
            }
            exponent >>= 1;
            if exponent > 0 {
                factor = factor.mul(&factor);
            }
        }
        result
    }
}

fn mul_small_mag(limbs: &mut Vec<u64>, factor: u64) {
    let mut carry = 0u128;
    for limb in limbs.iter_mut() {
        let value = *limb as u128 * factor as u128 + carry;
        *limb = value as u64;
        carry = value >> 64;
    }
    if carry != 0 {
        limbs.push(carry as u64);
    }
}

fn add_small_mag(limbs: &mut Vec<u64>, addend: u64) {
    let mut carry = addend as u128;
    for limb in limbs.iter_mut() {
        if carry == 0 {
            break;
        }
        let value = *limb as u128 + carry;
        *limb = value as u64;
        carry = value >> 64;
    }
    if carry != 0 {
        limbs.push(carry as u64);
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

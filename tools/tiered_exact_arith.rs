//! Tiered exact arithmetic and Rust memory/layout efficiency prototype
//! (T11.116.13).
//!
//! This standalone tool compares exact integer/rational representations and
//! data layouts on committed sparse-linear / incremental-DSFB fixtures and
//! small representative systems:
//!
//! * checked native `i64`/`i128` fast paths, arbitrary precision baseline
//!   (`ExactInt` included read-only from `src/tools/arith_derive/exact_int.rs`)
//!   and a `Small(i64)/Wide(i128)/Big` tiered integer enum;
//! * normalized rationals (big and tiered) versus delayed-normalization
//!   rationals (normalize at end or in batches);
//! * arena allocation, interned expression DAGs and compact atom/coefficient
//!   IDs versus string-keyed `BTreeMap` forms;
//! * sparse AoS, SoA, CSR, CSC, dense and adaptive dense/sparse layouts;
//! * reusable scratch buffers versus per-operation allocation.
//!
//! Every result is exact and is compared against the arbitrary-precision
//! string-keyed baseline; malformed inputs are refused with typed errors.
//! No external crate or trusted code is imported.  This is an isolated
//! prototype under `tools/`; it runs no HOL Light, reads no human proof file,
//! and makes no coverage, reserve, soundness or kernel-speed claim.

#![allow(dead_code)]

#[path = "../src/tools/arith_derive/exact_int.rs"]
mod exact_int;

use exact_int::ExactInt;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fmt;
use std::time::Instant;

pub const SYSTEM_HEADER: &str = "tekmerion-sparse-system/v1";
pub const SYSTEM_CLAIM: &str = "claim=A-transpose-lambda-e";
pub const CANDIDATE_HEADER: &str = "tekmerion-incremental-candidates/v1";
pub const CANDIDATE_CLAIM: &str = "claim=obstruction-directed-relationships";
pub const MAX_ATOM_LEN: usize = 128;

// ---------------------------------------------------------------------------
// Refusals / errors
// ---------------------------------------------------------------------------

#[derive(Clone, Debug)]
pub enum Refusal {
    UnsupportedHeader {
        found: String,
    },
    UnsupportedClaim {
        found: String,
    },
    Malformed {
        line: usize,
        detail: String,
    },
    DimensionMismatch {
        expected_rows: usize,
        expected_cols: usize,
        actual_rows: usize,
        actual_cols: usize,
        detail: String,
    },
    NonCanonical {
        detail: String,
    },
    Io {
        detail: String,
    },
}

impl Refusal {
    pub fn kind(&self) -> &'static str {
        match self {
            Refusal::UnsupportedHeader { .. } => "unsupported_header",
            Refusal::UnsupportedClaim { .. } => "unsupported_claim",
            Refusal::Malformed { .. } => "malformed",
            Refusal::DimensionMismatch { .. } => "dimension_mismatch",
            Refusal::NonCanonical { .. } => "non_canonical",
            Refusal::Io { .. } => "io_error",
        }
    }
}

impl fmt::Display for Refusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Refusal::UnsupportedHeader { found } => {
                write!(f, "unsupported_header: found {found:?}")
            }
            Refusal::UnsupportedClaim { found } => {
                write!(f, "unsupported_claim: found {found:?}")
            }
            Refusal::Malformed { line, detail } => write!(f, "malformed: line {line}: {detail}"),
            Refusal::DimensionMismatch {
                expected_rows,
                expected_cols,
                actual_rows,
                actual_cols,
                detail,
            } => write!(
                f,
                "dimension_mismatch: expected {expected_rows}x{expected_cols}, actual {actual_rows}x{actual_cols}: {detail}"
            ),
            Refusal::NonCanonical { detail } => write!(f, "non_canonical: {detail}"),
            Refusal::Io { detail } => write!(f, "io_error: {detail}"),
        }
    }
}

// ---------------------------------------------------------------------------
// SHA-256 (self-contained, no external dependency)
// ---------------------------------------------------------------------------

pub fn sha256_hex(data: &[u8]) -> String {
    const K: [u32; 64] = [
        0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4,
        0xab1c5ed5, 0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe,
        0x9bdc06a7, 0xc19bf174, 0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f,
        0x4a7484aa, 0x5cb0a9dc, 0x76f988da, 0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7,
        0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967, 0x27b70a85, 0x2e1b2138, 0x4d2c6dfc,
        0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85, 0xa2bfe8a1, 0xa81a664b,
        0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070, 0x19a4c116,
        0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
        0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7,
        0xc67178f2,
    ];
    let mut h: [u32; 8] = [
        0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab,
        0x5be0cd19,
    ];
    let bit_len = (data.len() as u64).wrapping_mul(8);
    let mut msg = data.to_vec();
    msg.push(0x80);
    while msg.len() % 64 != 56 {
        msg.push(0);
    }
    msg.extend_from_slice(&bit_len.to_be_bytes());
    for chunk in msg.chunks_exact(64) {
        let mut w = [0u32; 64];
        for i in 0..16 {
            w[i] = u32::from_be_bytes([
                chunk[4 * i],
                chunk[4 * i + 1],
                chunk[4 * i + 2],
                chunk[4 * i + 3],
            ]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
        }
        let (mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut hh) =
            (h[0], h[1], h[2], h[3], h[4], h[5], h[6], h[7]);
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let temp1 = hh
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(K[i])
                .wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let temp2 = s0.wrapping_add(maj);
            hh = g;
            g = f;
            f = e;
            e = d.wrapping_add(temp1);
            d = c;
            c = b;
            b = a;
            a = temp1.wrapping_add(temp2);
        }
        h[0] = h[0].wrapping_add(a);
        h[1] = h[1].wrapping_add(b);
        h[2] = h[2].wrapping_add(c);
        h[3] = h[3].wrapping_add(d);
        h[4] = h[4].wrapping_add(e);
        h[5] = h[5].wrapping_add(f);
        h[6] = h[6].wrapping_add(g);
        h[7] = h[7].wrapping_add(hh);
    }
    let mut out = String::with_capacity(64);
    for word in h {
        out.push_str(&format!("{word:08x}"));
    }
    out
}

// ---------------------------------------------------------------------------
// Baseline arbitrary-precision normalized rational
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BigRat {
    num: ExactInt,
    den: ExactInt,
}

impl Default for BigRat {
    fn default() -> Self {
        BigRat::zero()
    }
}

impl BigRat {
    pub fn zero() -> BigRat {
        BigRat {
            num: ExactInt::zero(),
            den: ExactInt::one(),
        }
    }

    pub fn one() -> BigRat {
        BigRat {
            num: ExactInt::one(),
            den: ExactInt::one(),
        }
    }

    pub fn from_i64(value: i64) -> BigRat {
        BigRat {
            num: ExactInt::from_i64(value),
            den: ExactInt::one(),
        }
    }

    pub fn from_exact(value: ExactInt) -> BigRat {
        BigRat {
            num: value,
            den: ExactInt::one(),
        }
    }

    pub fn new(num: ExactInt, den: ExactInt) -> Option<BigRat> {
        if den.is_zero() {
            return None;
        }
        let (num, den) = if den.is_negative() {
            (num.neg(), den.neg())
        } else {
            (num, den)
        };
        if num.is_zero() {
            return Some(BigRat::zero());
        }
        if den.is_one() {
            return Some(BigRat { num, den });
        }
        let g = num.gcd(&den);
        let rnum = num.div_exact(&g)?;
        let rden = den.div_exact(&g)?;
        Some(BigRat {
            num: rnum,
            den: rden,
        })
    }

    pub fn is_zero(&self) -> bool {
        self.num.is_zero()
    }

    pub fn is_integer(&self) -> bool {
        self.den.is_one()
    }

    pub fn numerator(&self) -> &ExactInt {
        &self.num
    }

    pub fn denominator(&self) -> &ExactInt {
        &self.den
    }

    pub fn neg(&self) -> BigRat {
        BigRat {
            num: self.num.neg(),
            den: self.den.clone(),
        }
    }

    pub fn add(&self, other: &BigRat) -> BigRat {
        if self.is_zero() {
            return other.clone();
        }
        if other.is_zero() {
            return self.clone();
        }
        let num = self.num.mul(&other.den).add(&other.num.mul(&self.den));
        let den = self.den.mul(&other.den);
        BigRat::new(num, den).expect("nonzero denominator")
    }

    pub fn sub(&self, other: &BigRat) -> BigRat {
        if other.is_zero() {
            return self.clone();
        }
        self.add(&other.neg())
    }

    pub fn mul(&self, other: &BigRat) -> BigRat {
        if self.is_zero() || other.is_zero() {
            return BigRat::zero();
        }
        BigRat::new(self.num.mul(&other.num), self.den.mul(&other.den))
            .expect("nonzero denominator")
    }

    pub fn div(&self, other: &BigRat) -> Option<BigRat> {
        if other.is_zero() {
            return None;
        }
        if self.is_zero() {
            return Some(BigRat::zero());
        }
        BigRat::new(self.num.mul(&other.den), self.den.mul(&other.num))
    }

    pub fn canonical_token(&self) -> String {
        format!("{}/{}", self.num, self.den)
    }
}

// ---------------------------------------------------------------------------
// Tiered integer: Small(i64) / Wide(i128) / Big(ExactInt)
// ---------------------------------------------------------------------------

fn exact_from_i128(value: i128) -> ExactInt {
    let magnitude = ExactInt::from_u128(value.unsigned_abs());
    if value < 0 {
        magnitude.neg()
    } else {
        magnitude
    }
}

fn exact_to_i64(value: &ExactInt) -> Option<i64> {
    let min = ExactInt::from_i64(i64::MIN);
    let max = ExactInt::from_i64(i64::MAX);
    if *value < min || *value > max {
        return None;
    }
    value.to_string().parse::<i64>().ok()
}

fn exact_to_i128(value: &ExactInt) -> Option<i128> {
    let min = exact_from_i128(i128::MIN);
    let max = exact_from_i128(i128::MAX);
    if *value < min || *value > max {
        return None;
    }
    value.to_string().parse::<i128>().ok()
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TieredInt {
    Small(i64),
    Wide(i128),
    Big(ExactInt),
}

impl TieredInt {
    pub fn zero() -> TieredInt {
        TieredInt::Small(0)
    }

    pub fn one() -> TieredInt {
        TieredInt::Small(1)
    }

    pub fn from_i64(value: i64) -> TieredInt {
        TieredInt::Small(value)
    }

    pub fn from_i128(value: i128) -> TieredInt {
        if let Ok(small) = i64::try_from(value) {
            TieredInt::Small(small)
        } else {
            TieredInt::Wide(value)
        }
    }

    pub fn from_exact(value: ExactInt) -> TieredInt {
        if let Some(small) = exact_to_i64(&value) {
            return TieredInt::Small(small);
        }
        if let Some(wide) = exact_to_i128(&value) {
            return TieredInt::Wide(wide);
        }
        TieredInt::Big(value)
    }

    pub fn to_exact(&self) -> ExactInt {
        match self {
            TieredInt::Small(value) => ExactInt::from_i64(*value),
            TieredInt::Wide(value) => exact_from_i128(*value),
            TieredInt::Big(value) => value.clone(),
        }
    }

    pub fn is_zero(&self) -> bool {
        matches!(self, TieredInt::Small(0))
    }

    pub fn is_one(&self) -> bool {
        matches!(self, TieredInt::Small(1))
    }

    pub fn neg(&self) -> TieredInt {
        match self {
            TieredInt::Small(value) => match value.checked_neg() {
                Some(result) => TieredInt::Small(result),
                None => TieredInt::from_i128(-(*value as i128)),
            },
            TieredInt::Wide(value) => match value.checked_neg() {
                Some(result) => TieredInt::from_i128(result),
                None => TieredInt::from_exact(self.to_exact().neg()),
            },
            TieredInt::Big(value) => TieredInt::from_exact(value.neg()),
        }
    }

    pub fn add(&self, other: &TieredInt) -> TieredInt {
        match (self, other) {
            (TieredInt::Small(a), TieredInt::Small(b)) => match a.checked_add(*b) {
                Some(result) => TieredInt::Small(result),
                None => TieredInt::from_i128(*a as i128 + *b as i128),
            },
            (TieredInt::Small(a), TieredInt::Wide(b))
            | (TieredInt::Wide(b), TieredInt::Small(a)) => match (*a as i128).checked_add(*b) {
                Some(result) => TieredInt::from_i128(result),
                None => TieredInt::from_exact(self.to_exact().add(&other.to_exact())),
            },
            (TieredInt::Wide(a), TieredInt::Wide(b)) => match a.checked_add(*b) {
                Some(result) => TieredInt::from_i128(result),
                None => TieredInt::from_exact(self.to_exact().add(&other.to_exact())),
            },
            _ => TieredInt::from_exact(self.to_exact().add(&other.to_exact())),
        }
    }

    pub fn sub(&self, other: &TieredInt) -> TieredInt {
        match (self, other) {
            (TieredInt::Small(a), TieredInt::Small(b)) => match a.checked_sub(*b) {
                Some(result) => TieredInt::Small(result),
                None => TieredInt::from_i128(*a as i128 - *b as i128),
            },
            (TieredInt::Small(a), TieredInt::Wide(b)) => match (*a as i128).checked_sub(*b) {
                Some(result) => TieredInt::from_i128(result),
                None => TieredInt::from_exact(self.to_exact().sub(&other.to_exact())),
            },
            (TieredInt::Wide(a), TieredInt::Small(b)) => match a.checked_sub(*b as i128) {
                Some(result) => TieredInt::from_i128(result),
                None => TieredInt::from_exact(self.to_exact().sub(&other.to_exact())),
            },
            (TieredInt::Wide(a), TieredInt::Wide(b)) => match a.checked_sub(*b) {
                Some(result) => TieredInt::from_i128(result),
                None => TieredInt::from_exact(self.to_exact().sub(&other.to_exact())),
            },
            _ => TieredInt::from_exact(self.to_exact().sub(&other.to_exact())),
        }
    }

    pub fn mul(&self, other: &TieredInt) -> TieredInt {
        match (self, other) {
            (TieredInt::Small(a), TieredInt::Small(b)) => match a.checked_mul(*b) {
                Some(result) => TieredInt::Small(result),
                None => TieredInt::from_i128(*a as i128 * *b as i128),
            },
            (TieredInt::Small(a), TieredInt::Wide(b))
            | (TieredInt::Wide(b), TieredInt::Small(a)) => match (*a as i128).checked_mul(*b) {
                Some(result) => TieredInt::from_i128(result),
                None => TieredInt::from_exact(self.to_exact().mul(&other.to_exact())),
            },
            (TieredInt::Wide(a), TieredInt::Wide(b)) => match a.checked_mul(*b) {
                Some(result) => TieredInt::from_i128(result),
                None => TieredInt::from_exact(self.to_exact().mul(&other.to_exact())),
            },
            _ => TieredInt::from_exact(self.to_exact().mul(&other.to_exact())),
        }
    }

    pub fn div_exact(&self, other: &TieredInt) -> Option<TieredInt> {
        match (self, other) {
            (_, TieredInt::Small(0)) => None,
            (TieredInt::Small(a), TieredInt::Small(b)) => {
                let (a, b) = (*a as i128, *b as i128);
                if a % b != 0 {
                    return None;
                }
                Some(TieredInt::from_i128(a / b))
            }
            (TieredInt::Small(a), TieredInt::Wide(b)) => {
                let (a, b) = (*a as i128, *b);
                if a % b != 0 {
                    return None;
                }
                Some(TieredInt::from_i128(a / b))
            }
            (TieredInt::Wide(a), TieredInt::Small(b)) => {
                let (a, b) = (*a, *b as i128);
                if a % b != 0 {
                    return None;
                }
                Some(TieredInt::from_i128(a / b))
            }
            (TieredInt::Wide(a), TieredInt::Wide(b)) => {
                if *b == 0 {
                    return None;
                }
                if *a == i128::MIN && *b == -1 {
                    return Some(TieredInt::from_exact(self.to_exact().neg()));
                }
                if a % b != 0 {
                    return None;
                }
                Some(TieredInt::from_i128(a / b))
            }
            _ => self
                .to_exact()
                .div_exact(&other.to_exact())
                .map(TieredInt::from_exact),
        }
    }

    pub fn gcd(&self, other: &TieredInt) -> TieredInt {
        match (self, other) {
            (TieredInt::Small(a), TieredInt::Small(b)) => {
                fn gcd_u64(mut x: u64, mut y: u64) -> u64 {
                    while y != 0 {
                        let r = x % y;
                        x = y;
                        y = r;
                    }
                    x
                }
                let g = gcd_u64(a.unsigned_abs(), b.unsigned_abs());
                if g <= i64::MAX as u64 {
                    TieredInt::Small(g as i64)
                } else {
                    TieredInt::from_i128(g as i128)
                }
            }
            _ => TieredInt::from_exact(self.to_exact().gcd(&other.to_exact())),
        }
    }
}

// ---------------------------------------------------------------------------
// Tiered rational (normalized after every operation)
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TieredRat {
    num: TieredInt,
    den: TieredInt,
}

impl Default for TieredRat {
    fn default() -> Self {
        TieredRat::zero()
    }
}

impl TieredRat {
    pub fn zero() -> TieredRat {
        TieredRat {
            num: TieredInt::zero(),
            den: TieredInt::one(),
        }
    }

    pub fn one() -> TieredRat {
        TieredRat {
            num: TieredInt::one(),
            den: TieredInt::one(),
        }
    }

    pub fn from_i64(value: i64) -> TieredRat {
        TieredRat {
            num: TieredInt::from_i64(value),
            den: TieredInt::one(),
        }
    }

    pub fn from_big(rat: &BigRat) -> TieredRat {
        TieredRat {
            num: TieredInt::from_exact(rat.numerator().clone()),
            den: TieredInt::from_exact(rat.denominator().clone()),
        }
    }

    pub fn new(num: TieredInt, den: TieredInt) -> Option<TieredRat> {
        if den.is_zero() {
            return None;
        }
        let den_negative = match &den {
            TieredInt::Small(v) => *v < 0,
            TieredInt::Wide(v) => *v < 0,
            TieredInt::Big(v) => v.is_negative(),
        };
        let (num, den) = if den_negative {
            (num.neg(), den.neg())
        } else {
            (num, den)
        };
        if num.is_zero() {
            return Some(TieredRat::zero());
        }
        if den.is_one() {
            return Some(TieredRat { num, den });
        }
        let g = num.gcd(&den);
        let rnum = num.div_exact(&g)?;
        let rden = den.div_exact(&g)?;
        Some(TieredRat {
            num: rnum,
            den: rden,
        })
    }

    pub fn from_fraction(num: TieredInt, den: TieredInt) -> Option<TieredRat> {
        TieredRat::new(num, den)
    }

    pub fn is_zero(&self) -> bool {
        self.num.is_zero()
    }

    pub fn is_one(&self) -> bool {
        self.num.is_one() && self.den.is_one()
    }

    pub fn neg(&self) -> TieredRat {
        TieredRat {
            num: self.num.neg(),
            den: self.den.clone(),
        }
    }

    pub fn add(&self, other: &TieredRat) -> TieredRat {
        if self.is_zero() {
            return other.clone();
        }
        if other.is_zero() {
            return self.clone();
        }
        let num = self.num.mul(&other.den).add(&other.num.mul(&self.den));
        let den = self.den.mul(&other.den);
        TieredRat::new(num, den).expect("nonzero denominator")
    }

    pub fn sub(&self, other: &TieredRat) -> TieredRat {
        if other.is_zero() {
            return self.clone();
        }
        self.add(&other.neg())
    }

    pub fn mul(&self, other: &TieredRat) -> TieredRat {
        if self.is_zero() || other.is_zero() {
            return TieredRat::zero();
        }
        TieredRat::new(self.num.mul(&other.num), self.den.mul(&other.den))
            .expect("nonzero denominator")
    }

    pub fn div(&self, other: &TieredRat) -> Option<TieredRat> {
        if other.is_zero() {
            return None;
        }
        if self.is_zero() {
            return Some(TieredRat::zero());
        }
        TieredRat::new(self.num.mul(&other.den), self.den.mul(&other.num))
    }

    pub fn to_big(&self) -> BigRat {
        BigRat::new(self.num.to_exact(), self.den.to_exact()).expect("nonzero denominator")
    }

    pub fn canonical_token(&self) -> String {
        format!("{}/{}", self.num.to_exact(), self.den.to_exact())
    }
}

// ---------------------------------------------------------------------------
// Delayed-normalization rational (ExactInt limbs, unreduced until boundary)
// ---------------------------------------------------------------------------

#[derive(Clone, Debug)]
pub struct LazyRat {
    num: ExactInt,
    den: ExactInt,
}

impl LazyRat {
    pub fn zero() -> LazyRat {
        LazyRat {
            num: ExactInt::zero(),
            den: ExactInt::one(),
        }
    }

    pub fn from_i64(value: i64) -> LazyRat {
        LazyRat {
            num: ExactInt::from_i64(value),
            den: ExactInt::one(),
        }
    }

    pub fn from_big(rat: &BigRat) -> LazyRat {
        LazyRat {
            num: rat.numerator().clone(),
            den: rat.denominator().clone(),
        }
    }

    pub fn is_zero(&self) -> bool {
        self.num.is_zero()
    }

    fn fix_sign(num: ExactInt, den: ExactInt) -> LazyRat {
        if den.is_negative() {
            LazyRat {
                num: num.neg(),
                den: den.neg(),
            }
        } else {
            LazyRat { num, den }
        }
    }

    pub fn add_raw(&self, other: &LazyRat) -> LazyRat {
        if self.is_zero() {
            return other.clone();
        }
        if other.is_zero() {
            return self.clone();
        }
        let num = self.num.mul(&other.den).add(&other.num.mul(&self.den));
        let den = self.den.mul(&other.den);
        LazyRat::fix_sign(num, den)
    }

    pub fn sub_raw(&self, other: &LazyRat) -> LazyRat {
        if other.is_zero() {
            return self.clone();
        }
        let num = self.num.mul(&other.den).sub(&other.num.mul(&self.den));
        let den = self.den.mul(&other.den);
        LazyRat::fix_sign(num, den)
    }

    pub fn mul_raw(&self, other: &LazyRat) -> LazyRat {
        if self.is_zero() || other.is_zero() {
            return LazyRat::zero();
        }
        LazyRat::fix_sign(self.num.mul(&other.num), self.den.mul(&other.den))
    }

    pub fn div_raw(&self, other: &LazyRat) -> Option<LazyRat> {
        if other.is_zero() {
            return None;
        }
        if self.is_zero() {
            return Some(LazyRat::zero());
        }
        Some(LazyRat::fix_sign(
            self.num.mul(&other.den),
            self.den.mul(&other.num),
        ))
    }

    pub fn normalize(&mut self) {
        let reduced = BigRat::new(self.num.clone(), self.den.clone()).expect("nonzero denominator");
        self.num = reduced.num;
        self.den = reduced.den;
    }

    pub fn to_big(&mut self) -> BigRat {
        self.normalize();
        BigRat::new(self.num.clone(), self.den.clone()).expect("nonzero denominator")
    }
}

// ---------------------------------------------------------------------------
// Strict parsers (same canonical grammar as the committed fixtures/tools)
// ---------------------------------------------------------------------------

#[derive(Clone, Debug)]
pub struct Form {
    pub constant: BigRat,
    pub terms: BTreeMap<String, BigRat>,
}

fn parse_unsigned_decimal(token: &str, label: &str) -> Result<ExactInt, String> {
    if token.is_empty() {
        return Err(format!("{label} is empty"));
    }
    let bytes = token.as_bytes();
    if !bytes.iter().all(|b| b.is_ascii_digit()) {
        return Err(format!("{label} is not a decimal integer: {token:?}"));
    }
    if bytes.len() > 1 && bytes[0] == b'0' {
        return Err(format!("{label} has a leading zero: {token:?}"));
    }
    let ten = ExactInt::from_i64(10);
    let mut acc = ExactInt::zero();
    for byte in bytes {
        acc = acc.mul(&ten).add(&ExactInt::from_i64((byte - b'0') as i64));
    }
    Ok(acc)
}

fn parse_positive_decimal(token: &str, label: &str) -> Result<ExactInt, String> {
    let value = parse_unsigned_decimal(token, label)?;
    if value.is_zero() {
        return Err(format!("{label} must be positive"));
    }
    Ok(value)
}

fn parse_signed_decimal(token: &str) -> Result<ExactInt, String> {
    let (negative, digits) = if let Some(rest) = token.strip_prefix('-') {
        if rest == "0" {
            return Err("negative zero is not canonical".to_string());
        }
        (true, rest)
    } else {
        (false, token)
    };
    if digits.starts_with('+') {
        return Err(format!("plus sign is not canonical: {token:?}"));
    }
    let magnitude = parse_unsigned_decimal(digits, "integer")?;
    Ok(if negative { magnitude.neg() } else { magnitude })
}

fn parse_usize_canonical(token: &str, label: &str) -> Result<usize, String> {
    let value = parse_unsigned_decimal(token, label)?;
    let text = value.to_string();
    text.parse::<usize>()
        .map_err(|_| format!("{label} out of range: {text}"))
}

fn parse_u64_canonical(token: &str, label: &str) -> Result<u64, String> {
    let value = parse_unsigned_decimal(token, label)?;
    let text = value.to_string();
    text.parse::<u64>()
        .map_err(|_| format!("{label} out of range: {text}"))
}

fn parse_rational(token: &str) -> Result<BigRat, String> {
    let mut parts = token.split('/');
    let num_token = parts.next().ok_or_else(|| "empty rational".to_string())?;
    let den_token = parts
        .next()
        .ok_or_else(|| format!("rational must be num/den: {token:?}"))?;
    if parts.next().is_some() {
        return Err(format!("rational has extra '/': {token:?}"));
    }
    let num = parse_signed_decimal(num_token)?;
    let den = parse_positive_decimal(den_token, "denominator")?;
    let rational = BigRat::new(num, den).ok_or_else(|| format!("invalid rational {token:?}"))?;
    if rational.canonical_token() != token {
        return Err(format!(
            "rational is not canonical (reduced, positive denominator): {token:?}"
        ));
    }
    Ok(rational)
}

fn valid_atom(atom: &str) -> bool {
    if atom.is_empty() || atom.len() > MAX_ATOM_LEN {
        return false;
    }
    let mut bytes = atom.bytes();
    let first = bytes.next().expect("nonempty");
    if !(first.is_ascii_alphabetic() || first == b'_') {
        return false;
    }
    bytes.all(|b| b.is_ascii_alphanumeric() || b == b'_')
}

fn parse_form_tokens(tokens: &[&str], line: usize) -> Result<Form, Refusal> {
    let malformed = |detail: String| Refusal::Malformed { line, detail };
    let Some((constant_token, term_tokens)) = tokens.split_first() else {
        return Err(malformed("form has no constant token".to_string()));
    };
    let constant = parse_rational(constant_token)
        .map_err(|detail| malformed(format!("constant: {detail}")))?;
    let mut terms = BTreeMap::new();
    let mut previous: Option<&str> = None;
    for token in term_tokens {
        let mut pieces = token.split('=');
        let atom = pieces.next().unwrap_or("");
        let rat_token = pieces
            .next()
            .ok_or_else(|| malformed(format!("term is not atom=rational: {token:?}")))?;
        if pieces.next().is_some() {
            return Err(malformed(format!("term has extra '=': {token:?}")));
        }
        if !valid_atom(atom) {
            return Err(malformed(format!("invalid atom {atom:?}")));
        }
        if let Some(prev) = previous {
            if prev == atom {
                return Err(malformed(format!("duplicate atom {atom}")));
            }
            if prev > atom {
                return Err(malformed(format!(
                    "atoms are not in canonical ascending order: {prev} then {atom}"
                )));
            }
        }
        previous = Some(atom);
        let coeff = parse_rational(rat_token)
            .map_err(|detail| malformed(format!("atom {atom}: {detail}")))?;
        if coeff.is_zero() {
            return Err(malformed(format!(
                "zero coefficient for atom {atom} must be omitted"
            )));
        }
        terms.insert(atom.to_string(), coeff);
    }
    Ok(Form { constant, terms })
}

fn form_from_line(line_text: &str, prefix: &str, line: usize) -> Result<Form, Refusal> {
    let malformed = |detail: String| Refusal::Malformed { line, detail };
    if line_text.contains('\t') || line_text.contains("  ") || line_text.ends_with(' ') {
        return Err(malformed(
            "form line has non-canonical whitespace".to_string(),
        ));
    }
    let rest = line_text
        .strip_prefix(prefix)
        .ok_or_else(|| malformed(format!("expected prefix {prefix:?}")))?;
    if rest.is_empty() {
        return Err(malformed("form line has no form".to_string()));
    }
    let tokens: Vec<&str> = rest.split(' ').collect();
    parse_form_tokens(&tokens, line)
}

fn check_lf_document(text: &str, min_lines: usize) -> Result<Vec<&str>, Refusal> {
    if text.is_empty() {
        return Err(Refusal::Malformed {
            line: 1,
            detail: "empty input".to_string(),
        });
    }
    if text.contains('\r') {
        return Err(Refusal::Malformed {
            line: 1,
            detail: "carriage return is not permitted (canonical format is LF-only)".to_string(),
        });
    }
    if !text.ends_with('\n') {
        return Err(Refusal::Malformed {
            line: 1,
            detail: "missing trailing newline".to_string(),
        });
    }
    let body = &text[..text.len() - 1];
    let lines: Vec<&str> = body.split('\n').collect();
    for (index, line) in lines.iter().enumerate() {
        if line.is_empty() {
            return Err(Refusal::Malformed {
                line: index + 1,
                detail: "blank line".to_string(),
            });
        }
    }
    if lines.len() < min_lines {
        return Err(Refusal::Malformed {
            line: lines.len(),
            detail: format!("document is too short ({} lines)", lines.len()),
        });
    }
    Ok(lines)
}

#[derive(Clone, Debug)]
pub struct ParsedSystem {
    pub target: Form,
    pub facts: Vec<Form>,
    pub atoms: Vec<String>,
    pub include_constant: bool,
}

impl ParsedSystem {
    fn from_parts(
        target: Form,
        facts: Vec<Form>,
        declared_dims: Option<(usize, usize)>,
    ) -> Result<ParsedSystem, Refusal> {
        let mut atom_set: BTreeSet<String> = BTreeSet::new();
        let mut include_constant = !target.constant.is_zero();
        for (atom, coeff) in &target.terms {
            if !coeff.is_zero() {
                atom_set.insert(atom.clone());
            }
        }
        for fact in &facts {
            if !fact.constant.is_zero() {
                include_constant = true;
            }
            for (atom, coeff) in &fact.terms {
                if !coeff.is_zero() {
                    atom_set.insert(atom.clone());
                }
            }
        }
        let atoms: Vec<String> = atom_set.into_iter().collect();
        let columns = atoms.len() + usize::from(include_constant);
        if let Some((declared_rows, declared_cols)) = declared_dims {
            if declared_rows != facts.len() || declared_cols != columns {
                return Err(Refusal::DimensionMismatch {
                    expected_rows: declared_rows,
                    expected_cols: declared_cols,
                    actual_rows: facts.len(),
                    actual_cols: columns,
                    detail: format!(
                        "declared dims={}x{} but parsed facts give {}x{}",
                        declared_rows,
                        declared_cols,
                        facts.len(),
                        columns
                    ),
                });
            }
        }
        Ok(ParsedSystem {
            target,
            facts,
            atoms,
            include_constant,
        })
    }
}

pub fn parse_system(text: &str) -> Result<ParsedSystem, Refusal> {
    let lines = check_lf_document(text, 4)?;
    if lines[0] != SYSTEM_HEADER {
        return Err(Refusal::UnsupportedHeader {
            found: lines[0].to_string(),
        });
    }
    if lines[1] != SYSTEM_CLAIM {
        return Err(Refusal::UnsupportedClaim {
            found: lines[1].to_string(),
        });
    }
    let dims_token = lines[2]
        .strip_prefix("dims=")
        .ok_or_else(|| Refusal::Malformed {
            line: 3,
            detail: "expected dims=<facts>x<columns>".to_string(),
        })?;
    let mut dim_parts = dims_token.split('x');
    let rows_token = dim_parts.next().unwrap_or("");
    let cols_token = dim_parts.next().unwrap_or("");
    if dim_parts.next().is_some() {
        return Err(Refusal::Malformed {
            line: 3,
            detail: "dims has extra 'x'".to_string(),
        });
    }
    let declared_rows = parse_usize_canonical(rows_token, "dims rows")
        .map_err(|detail| Refusal::Malformed { line: 3, detail })?;
    let declared_cols = parse_usize_canonical(cols_token, "dims columns")
        .map_err(|detail| Refusal::Malformed { line: 3, detail })?;
    if !lines[3].starts_with("target ") {
        return Err(Refusal::Malformed {
            line: 4,
            detail: "expected target <form>".to_string(),
        });
    }
    let target = form_from_line(lines[3], "target ", 4)?;
    let mut facts = Vec::new();
    for (offset, line) in lines[4..].iter().enumerate() {
        let prefix = format!("fact=f{offset} ");
        let line_number = 5 + offset;
        if !line.starts_with(&prefix) {
            return Err(Refusal::Malformed {
                line: line_number,
                detail: format!("expected {prefix:?} line"),
            });
        }
        facts.push(form_from_line(line, &prefix, line_number)?);
    }
    if facts.is_empty() {
        return Err(Refusal::Malformed {
            line: 5,
            detail: "system has no fact lines".to_string(),
        });
    }
    ParsedSystem::from_parts(target, facts, Some((declared_rows, declared_cols)))
}

#[derive(Clone, Debug)]
pub struct CandidateRow {
    pub index: usize,
    pub cost: u64,
    pub form: Form,
}

pub fn parse_candidates(text: &str) -> Result<Vec<CandidateRow>, Refusal> {
    let lines = check_lf_document(text, 3)?;
    if lines[0] != CANDIDATE_HEADER {
        return Err(Refusal::UnsupportedHeader {
            found: lines[0].to_string(),
        });
    }
    if lines[1] != CANDIDATE_CLAIM {
        return Err(Refusal::UnsupportedClaim {
            found: lines[1].to_string(),
        });
    }
    let count_token = lines[2]
        .strip_prefix("count=")
        .ok_or_else(|| Refusal::Malformed {
            line: 3,
            detail: "expected count=<n>".to_string(),
        })?;
    let declared_count = parse_usize_canonical(count_token, "candidate count")
        .map_err(|detail| Refusal::Malformed { line: 3, detail })?;
    let body = &lines[3..];
    if body.len() != declared_count {
        return Err(Refusal::DimensionMismatch {
            expected_rows: declared_count,
            expected_cols: 1,
            actual_rows: body.len(),
            actual_cols: 1,
            detail: format!(
                "candidate count declares {declared_count} but file has {} candidate lines",
                body.len()
            ),
        });
    }
    let mut candidates = Vec::with_capacity(body.len());
    for (index, line) in body.iter().enumerate() {
        let line_number = 4 + index;
        let bad = |detail: String| Refusal::Malformed {
            line: line_number,
            detail,
        };
        if line.contains('\t') || line.contains("  ") || line.ends_with(' ') {
            return Err(bad(
                "candidate line has non-canonical whitespace".to_string()
            ));
        }
        let id_prefix = format!("candidate=c{index} ");
        let rest = line
            .strip_prefix(&id_prefix)
            .ok_or_else(|| bad(format!("expected candidate id c{index} in sequence")))?;
        let (cost_part, form_part) = rest
            .split_once(' ')
            .ok_or_else(|| bad("candidate line is missing form".to_string()))?;
        let cost_token = cost_part.strip_prefix("cost=").ok_or_else(|| {
            bad("expected cost=<positive integer> after candidate id".to_string())
        })?;
        let cost =
            parse_u64_canonical(cost_token, "candidate cost").map_err(|detail| bad(detail))?;
        if cost == 0 {
            return Err(bad("candidate cost must be positive".to_string()));
        }
        if form_part.is_empty() {
            return Err(bad("candidate form is empty".to_string()));
        }
        let tokens: Vec<&str> = form_part.split(' ').collect();
        let form = parse_form_tokens(&tokens, line_number)?;
        candidates.push(CandidateRow { index, cost, form });
    }
    Ok(candidates)
}

// ---------------------------------------------------------------------------
// Universe, compact IDs, coefficient arena
// ---------------------------------------------------------------------------

pub struct Universe {
    pub target: Form,
    pub rows: Vec<Form>,
    pub atoms: Vec<String>,
    pub atom_ids: BTreeMap<String, usize>,
    pub include_constant: bool,
    pub base_rows: usize,
    pub candidate_rows: usize,
}

impl Universe {
    pub fn build(system: &ParsedSystem, candidates: &[CandidateRow]) -> Universe {
        let mut atom_set: BTreeSet<String> = system.atoms.iter().cloned().collect();
        let mut include_constant = system.include_constant;
        for candidate in candidates {
            if !candidate.form.constant.is_zero() {
                include_constant = true;
            }
            for atom in candidate.form.terms.keys() {
                atom_set.insert(atom.clone());
            }
        }
        let atoms: Vec<String> = atom_set.into_iter().collect();
        let atom_ids: BTreeMap<String, usize> = atoms
            .iter()
            .enumerate()
            .map(|(i, atom)| (atom.clone(), i))
            .collect();
        let mut rows = system.facts.clone();
        for candidate in candidates {
            rows.push(candidate.form.clone());
        }
        Universe {
            target: system.target.clone(),
            rows,
            atoms,
            atom_ids,
            include_constant,
            base_rows: system.facts.len(),
            candidate_rows: candidates.len(),
        }
    }

    pub fn cols(&self) -> usize {
        self.atoms.len() + usize::from(self.include_constant)
    }

    pub fn nnz(&self) -> usize {
        self.rows
            .iter()
            .map(|form| {
                form.terms.len() + usize::from(self.include_constant && !form.constant.is_zero())
            })
            .sum()
    }
}

#[derive(Clone, Debug)]
pub struct CoeffArena {
    pub values: Vec<TieredRat>,
    pub tokens: Vec<String>,
    map: HashMap<String, u32>,
}

impl CoeffArena {
    pub fn new() -> CoeffArena {
        let mut map = HashMap::new();
        map.insert("0/1".to_string(), 0u32);
        CoeffArena {
            values: vec![TieredRat::zero()],
            tokens: vec!["0/1".to_string()],
            map,
        }
    }

    pub fn intern(&mut self, rat: &BigRat) -> u32 {
        let token = rat.canonical_token();
        if let Some(&id) = self.map.get(&token) {
            return id;
        }
        let id = self.values.len() as u32;
        self.values.push(TieredRat::from_big(rat));
        self.tokens.push(token.clone());
        self.map.insert(token, id);
        id
    }

    pub fn intern_i64(&mut self, value: i64) -> u32 {
        self.intern(&BigRat::from_i64(value))
    }

    pub fn value(&self, id: u32) -> &TieredRat {
        &self.values[id as usize]
    }

    pub fn len(&self) -> usize {
        self.values.len()
    }
}

impl Default for CoeffArena {
    fn default() -> Self {
        CoeffArena::new()
    }
}

#[derive(Clone, Debug)]
pub struct CompactForm {
    pub constant: u32,
    pub terms: Vec<(u32, u32)>,
}

pub struct CompactUniverse {
    pub atoms: Vec<String>,
    pub atom_ids: BTreeMap<String, usize>,
    pub coeffs: CoeffArena,
    pub target: CompactForm,
    pub rows: Vec<CompactForm>,
    pub include_constant: bool,
    pub base_rows: usize,
    pub candidate_rows: usize,
}

impl CompactUniverse {
    pub fn build(universe: &Universe) -> CompactUniverse {
        let mut coeffs = CoeffArena::new();
        let compact_form = |form: &Form, coeffs: &mut CoeffArena| CompactForm {
            constant: if form.constant.is_zero() {
                0
            } else {
                coeffs.intern(&form.constant)
            },
            terms: form
                .terms
                .iter()
                .map(|(atom, coeff)| (universe.atom_ids[atom] as u32, coeffs.intern(coeff)))
                .collect(),
        };
        let target = compact_form(&universe.target, &mut coeffs);
        let rows = universe
            .rows
            .iter()
            .map(|form| compact_form(form, &mut coeffs))
            .collect();
        CompactUniverse {
            atoms: universe.atoms.clone(),
            atom_ids: universe.atom_ids.clone(),
            coeffs,
            target,
            rows,
            include_constant: universe.include_constant,
            base_rows: universe.base_rows,
            candidate_rows: universe.candidate_rows,
        }
    }

    pub fn cols(&self) -> usize {
        self.atoms.len() + usize::from(self.include_constant)
    }
}

// ---------------------------------------------------------------------------
// Sparse matrix layouts
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Entry {
    row: u32,
    col: u32,
    coeff: u32,
}

fn matrix_entries(universe: &CompactUniverse) -> Vec<Entry> {
    let mut entries = Vec::new();
    let constant_col = universe.atoms.len() as u32;
    for (row, form) in universe.rows.iter().enumerate() {
        let mut row_entries = Vec::with_capacity(form.terms.len() + 1);
        for &(atom_id, coeff_id) in &form.terms {
            row_entries.push(Entry {
                row: row as u32,
                col: atom_id,
                coeff: coeff_id,
            });
        }
        if universe.include_constant && form.constant != 0 {
            row_entries.push(Entry {
                row: row as u32,
                col: constant_col,
                coeff: form.constant,
            });
        }
        row_entries.sort_by_key(|entry| entry.col);
        entries.extend(row_entries);
    }
    entries
}

#[derive(Clone, Copy, Debug)]
pub struct AosEntry {
    row: u32,
    col: u32,
    coeff: u32,
}

pub struct AosMatrix {
    rows: u32,
    cols: u32,
    entries: Vec<AosEntry>,
}

impl AosMatrix {
    fn from_entries(rows: u32, cols: u32, entries: &[Entry]) -> AosMatrix {
        AosMatrix {
            rows,
            cols,
            entries: entries
                .iter()
                .map(|e| AosEntry {
                    row: e.row,
                    col: e.col,
                    coeff: e.coeff,
                })
                .collect(),
        }
    }

    fn bytes(&self) -> usize {
        self.entries.len() * std::mem::size_of::<AosEntry>()
    }

    fn matvec_scratch(&self, arena: &CoeffArena, x: &[TieredRat], out: &mut [TieredRat]) {
        for slot in out.iter_mut() {
            *slot = TieredRat::zero();
        }
        for entry in &self.entries {
            let product = arena.value(entry.coeff).mul(&x[entry.col as usize]);
            let updated = out[entry.row as usize].add(&product);
            out[entry.row as usize] = updated;
        }
    }
}

pub struct SoaMatrix {
    rows: u32,
    cols: u32,
    row_idx: Vec<u32>,
    col_idx: Vec<u32>,
    coeffs: Vec<u32>,
}

impl SoaMatrix {
    fn from_entries(rows: u32, cols: u32, entries: &[Entry]) -> SoaMatrix {
        SoaMatrix {
            rows,
            cols,
            row_idx: entries.iter().map(|e| e.row).collect(),
            col_idx: entries.iter().map(|e| e.col).collect(),
            coeffs: entries.iter().map(|e| e.coeff).collect(),
        }
    }

    fn bytes(&self) -> usize {
        (self.row_idx.len() + self.col_idx.len() + self.coeffs.len()) * 4
    }

    fn matvec_scratch(&self, arena: &CoeffArena, x: &[TieredRat], out: &mut [TieredRat]) {
        for slot in out.iter_mut() {
            *slot = TieredRat::zero();
        }
        for index in 0..self.row_idx.len() {
            let product = arena
                .value(self.coeffs[index])
                .mul(&x[self.col_idx[index] as usize]);
            let row = self.row_idx[index] as usize;
            let updated = out[row].add(&product);
            out[row] = updated;
        }
    }
}

pub struct CsrMatrix {
    rows: u32,
    cols: u32,
    row_ptr: Vec<u32>,
    col_idx: Vec<u32>,
    coeffs: Vec<u32>,
}

impl CsrMatrix {
    fn from_entries(rows: u32, cols: u32, entries: &[Entry]) -> CsrMatrix {
        let mut row_ptr = vec![0u32; rows as usize + 1];
        for entry in entries {
            row_ptr[entry.row as usize + 1] += 1;
        }
        for i in 0..rows as usize {
            row_ptr[i + 1] += row_ptr[i];
        }
        let mut col_idx = vec![0u32; entries.len()];
        let mut coeffs = vec![0u32; entries.len()];
        let mut cursor = row_ptr.clone();
        for entry in entries {
            let pos = cursor[entry.row as usize] as usize;
            col_idx[pos] = entry.col;
            coeffs[pos] = entry.coeff;
            cursor[entry.row as usize] += 1;
        }
        CsrMatrix {
            rows,
            cols,
            row_ptr,
            col_idx,
            coeffs,
        }
    }

    fn bytes(&self) -> usize {
        (self.row_ptr.len() + self.col_idx.len() + self.coeffs.len()) * 4
    }

    fn matvec_scratch(&self, arena: &CoeffArena, x: &[TieredRat], out: &mut [TieredRat]) {
        for row in 0..self.rows as usize {
            let mut acc = TieredRat::zero();
            let start = self.row_ptr[row] as usize;
            let end = self.row_ptr[row + 1] as usize;
            for k in start..end {
                let product = arena
                    .value(self.coeffs[k])
                    .mul(&x[self.col_idx[k] as usize]);
                acc = acc.add(&product);
            }
            out[row] = acc;
        }
    }
}

pub struct CscMatrix {
    rows: u32,
    cols: u32,
    col_ptr: Vec<u32>,
    row_idx: Vec<u32>,
    coeffs: Vec<u32>,
}

impl CscMatrix {
    fn from_entries(rows: u32, cols: u32, entries: &[Entry]) -> CscMatrix {
        let mut col_ptr = vec![0u32; cols as usize + 1];
        for entry in entries {
            col_ptr[entry.col as usize + 1] += 1;
        }
        for i in 0..cols as usize {
            col_ptr[i + 1] += col_ptr[i];
        }
        let mut row_idx = vec![0u32; entries.len()];
        let mut coeffs = vec![0u32; entries.len()];
        let mut cursor = col_ptr.clone();
        for entry in entries {
            let pos = cursor[entry.col as usize] as usize;
            row_idx[pos] = entry.row;
            coeffs[pos] = entry.coeff;
            cursor[entry.col as usize] += 1;
        }
        CscMatrix {
            rows,
            cols,
            col_ptr,
            row_idx,
            coeffs,
        }
    }

    fn bytes(&self) -> usize {
        (self.col_ptr.len() + self.row_idx.len() + self.coeffs.len()) * 4
    }

    fn matvec_scratch(&self, arena: &CoeffArena, x: &[TieredRat], out: &mut [TieredRat]) {
        for slot in out.iter_mut() {
            *slot = TieredRat::zero();
        }
        for col in 0..self.cols as usize {
            let x_col = &x[col];
            if x_col.is_zero() {
                continue;
            }
            let start = self.col_ptr[col] as usize;
            let end = self.col_ptr[col + 1] as usize;
            for k in start..end {
                let product = arena.value(self.coeffs[k]).mul(x_col);
                let row = self.row_idx[k] as usize;
                let updated = out[row].add(&product);
                out[row] = updated;
            }
        }
    }
}

pub struct DenseMatrix {
    rows: u32,
    cols: u32,
    cells: Vec<u32>,
}

impl DenseMatrix {
    fn from_entries(rows: u32, cols: u32, entries: &[Entry]) -> DenseMatrix {
        let mut cells = vec![0u32; rows as usize * cols as usize];
        for entry in entries {
            cells[entry.row as usize * cols as usize + entry.col as usize] = entry.coeff;
        }
        DenseMatrix { rows, cols, cells }
    }

    fn bytes(&self) -> usize {
        self.cells.len() * 4
    }

    fn matvec_scratch(&self, arena: &CoeffArena, x: &[TieredRat], out: &mut [TieredRat]) {
        for row in 0..self.rows as usize {
            let mut acc = TieredRat::zero();
            let base = row * self.cols as usize;
            for col in 0..self.cols as usize {
                let coeff_id = self.cells[base + col];
                if coeff_id != 0 {
                    let product = arena.value(coeff_id).mul(&x[col]);
                    acc = acc.add(&product);
                }
            }
            out[row] = acc;
        }
    }
}

pub enum AdaptiveMatrix {
    Dense(DenseMatrix),
    Csc(CscMatrix),
}

impl AdaptiveMatrix {
    fn build(rows: u32, cols: u32, entries: &[Entry]) -> (AdaptiveMatrix, &'static str, u64) {
        let total = rows as u64 * cols as u64;
        let density_ppm = if total == 0 {
            0
        } else {
            entries.len() as u64 * 1_000_000 / total
        };
        // Dense when at least 25% of cells are structurally present.
        if (entries.len() as u64) * 4 >= total && total > 0 {
            (
                AdaptiveMatrix::Dense(DenseMatrix::from_entries(rows, cols, entries)),
                "dense",
                density_ppm,
            )
        } else {
            (
                AdaptiveMatrix::Csc(CscMatrix::from_entries(rows, cols, entries)),
                "csc",
                density_ppm,
            )
        }
    }

    fn matvec_scratch(&self, arena: &CoeffArena, x: &[TieredRat], out: &mut [TieredRat]) {
        match self {
            AdaptiveMatrix::Dense(m) => m.matvec_scratch(arena, x, out),
            AdaptiveMatrix::Csc(m) => m.matvec_scratch(arena, x, out),
        }
    }

    fn bytes(&self) -> usize {
        match self {
            AdaptiveMatrix::Dense(m) => m.bytes(),
            AdaptiveMatrix::Csc(m) => m.bytes(),
        }
    }
}

// ---------------------------------------------------------------------------
// Baseline operations and canonical digests
// ---------------------------------------------------------------------------

fn column_vector(cols: usize) -> Vec<BigRat> {
    (0..cols)
        .map(|j| BigRat::from_i64((j % 9) as i64 - 4))
        .collect()
}

fn column_vector_tiered(cols: usize) -> Vec<TieredRat> {
    (0..cols)
        .map(|j| TieredRat::from_i64((j % 9) as i64 - 4))
        .collect()
}

fn baseline_transpose_matvec(universe: &Universe, x: &[BigRat]) -> Vec<BigRat> {
    let mut out = vec![BigRat::zero(); universe.rows.len()];
    for (row, form) in universe.rows.iter().enumerate() {
        let mut acc = BigRat::zero();
        for (atom, coeff) in &form.terms {
            let col = universe.atom_ids[atom];
            acc = acc.add(&coeff.mul(&x[col]));
        }
        if universe.include_constant && !form.constant.is_zero() {
            let col = universe.atoms.len();
            acc = acc.add(&form.constant.mul(&x[col]));
        }
        out[row] = acc;
    }
    out
}

fn digest_bigrat_vec(values: &[BigRat]) -> String {
    let mut text = String::new();
    for value in values {
        text.push_str(&value.canonical_token());
        text.push('\n');
    }
    sha256_hex(text.as_bytes())
}

fn digest_tiered_vec(values: &[TieredRat]) -> String {
    let mut text = String::new();
    for value in values {
        text.push_str(&value.canonical_token());
        text.push('\n');
    }
    sha256_hex(text.as_bytes())
}

fn digest_form(form: &Form) -> String {
    let mut text = String::new();
    text.push_str(&form.constant.canonical_token());
    text.push('\n');
    for (atom, coeff) in &form.terms {
        text.push_str(atom);
        text.push('=');
        text.push_str(&coeff.canonical_token());
        text.push('\n');
    }
    sha256_hex(text.as_bytes())
}

fn digest_eval_form(eval: &EvalForm, atoms: &[String]) -> String {
    let mut text = String::new();
    text.push_str(&eval.constant.canonical_token());
    text.push('\n');
    for (atom_id, coeff) in &eval.terms {
        text.push_str(&atoms[*atom_id as usize]);
        text.push('=');
        text.push_str(&coeff.canonical_token());
        text.push('\n');
    }
    sha256_hex(text.as_bytes())
}

// ---------------------------------------------------------------------------
// Interned expression DAG / arena
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum DagKey {
    Zero,
    Constant(u32),
    Atom(u32),
    Term(u32, u32),
    Add(u32, u32),
    Sub(u32, u32),
    Scale(u32, u32),
}

struct DagArena {
    nodes: Vec<DagKey>,
    intern: HashMap<DagKey, u32>,
    hits: u64,
}

impl DagArena {
    fn new() -> DagArena {
        let mut arena = DagArena {
            nodes: Vec::new(),
            intern: HashMap::new(),
            hits: 0,
        };
        arena.intern(DagKey::Zero);
        arena
    }

    fn intern(&mut self, key: DagKey) -> u32 {
        if let Some(&id) = self.intern.get(&key) {
            self.hits += 1;
            return id;
        }
        let id = self.nodes.len() as u32;
        self.nodes.push(key);
        self.intern.insert(key, id);
        id
    }

    fn form_expr(&mut self, form: &CompactForm) -> u32 {
        let mut current = if form.constant == 0 {
            self.intern(DagKey::Zero)
        } else {
            self.intern(DagKey::Constant(form.constant))
        };
        for &(atom_id, coeff_id) in &form.terms {
            let term = self.intern(DagKey::Term(coeff_id, atom_id));
            current = self.intern(DagKey::Add(current, term));
        }
        current
    }

    fn evaluate(&self, root: u32, arena: &CoeffArena) -> EvalForm {
        let mut memo: Vec<Option<EvalForm>> = vec![None; self.nodes.len()];
        self.eval_node(root, arena, &mut memo)
    }

    fn eval_node(&self, id: u32, arena: &CoeffArena, memo: &mut Vec<Option<EvalForm>>) -> EvalForm {
        if let Some(value) = &memo[id as usize] {
            return value.clone();
        }
        let value = match self.nodes[id as usize] {
            DagKey::Zero => EvalForm::zero(),
            DagKey::Constant(coeff) => EvalForm {
                constant: arena.value(coeff).clone(),
                terms: BTreeMap::new(),
            },
            DagKey::Atom(atom) => {
                let mut terms = BTreeMap::new();
                terms.insert(atom, TieredRat::one());
                EvalForm {
                    constant: TieredRat::zero(),
                    terms,
                }
            }
            DagKey::Term(coeff, atom) => {
                let mut terms = BTreeMap::new();
                let value = arena.value(coeff).clone();
                if !value.is_zero() {
                    terms.insert(atom, value);
                }
                EvalForm {
                    constant: TieredRat::zero(),
                    terms,
                }
            }
            DagKey::Add(left, right) => {
                let a = self.eval_node(left, arena, memo);
                let b = self.eval_node(right, arena, memo);
                a.add(&b)
            }
            DagKey::Sub(left, right) => {
                let a = self.eval_node(left, arena, memo);
                let b = self.eval_node(right, arena, memo);
                a.sub(&b)
            }
            DagKey::Scale(coeff, expr) => {
                let value = arena.value(coeff).clone();
                let a = self.eval_node(expr, arena, memo);
                a.scale(&value)
            }
        };
        memo[id as usize] = Some(value.clone());
        value
    }
}

#[derive(Clone, Debug, Default)]
struct EvalForm {
    constant: TieredRat,
    terms: BTreeMap<u32, TieredRat>,
}

impl EvalForm {
    fn zero() -> EvalForm {
        EvalForm {
            constant: TieredRat::zero(),
            terms: BTreeMap::new(),
        }
    }

    fn add(&self, other: &EvalForm) -> EvalForm {
        let mut constant = self.constant.add(&other.constant);
        if constant.is_zero() {
            constant = TieredRat::zero();
        }
        let mut terms = self.terms.clone();
        for (atom, coeff) in &other.terms {
            let updated = match terms.get(atom) {
                Some(existing) => existing.add(coeff),
                None => coeff.clone(),
            };
            if updated.is_zero() {
                terms.remove(atom);
            } else {
                terms.insert(*atom, updated);
            }
        }
        EvalForm { constant, terms }
    }

    fn sub(&self, other: &EvalForm) -> EvalForm {
        let mut constant = self.constant.sub(&other.constant);
        if constant.is_zero() {
            constant = TieredRat::zero();
        }
        let mut terms = self.terms.clone();
        for (atom, coeff) in &other.terms {
            let neg = coeff.neg();
            let updated = match terms.get(atom) {
                Some(existing) => existing.add(&neg),
                None => neg,
            };
            if updated.is_zero() {
                terms.remove(atom);
            } else {
                terms.insert(*atom, updated);
            }
        }
        EvalForm { constant, terms }
    }

    fn scale(&self, factor: &TieredRat) -> EvalForm {
        if factor.is_zero() {
            return EvalForm::zero();
        }
        let constant = self.constant.mul(factor);
        let mut terms = BTreeMap::new();
        for (atom, coeff) in &self.terms {
            let value = coeff.mul(factor);
            if !value.is_zero() {
                terms.insert(*atom, value);
            }
        }
        EvalForm { constant, terms }
    }
}

fn baseline_combined_form(universe: &Universe) -> Form {
    let mut constant = universe.target.constant.clone();
    let mut terms = universe.target.terms.clone();
    for (index, row) in universe.rows.iter().enumerate() {
        let alpha = BigRat::from_i64(((index * 5) % 7) as i64 - 3);
        if alpha.is_zero() {
            continue;
        }
        let negative = alpha.neg();
        constant = constant.add(&row.constant.mul(&negative));
        for (atom, coeff) in &row.terms {
            let delta = coeff.mul(&negative);
            let updated = match terms.get(atom) {
                Some(existing) => existing.add(&delta),
                None => delta,
            };
            if updated.is_zero() {
                terms.remove(atom);
            } else {
                terms.insert(atom.clone(), updated);
            }
        }
    }
    if constant.is_zero() {
        constant = BigRat::zero();
    }
    Form { constant, terms }
}

fn arena_combined_form(
    compact: &CompactUniverse,
    arena: &mut CoeffArena,
) -> (TieredRat, BTreeMap<u32, TieredRat>, DagStats) {
    let mut dag = DagArena::new();
    let target_expr = dag.form_expr(&compact.target);
    let mut root = target_expr;
    for (index, row) in compact.rows.iter().enumerate() {
        let alpha_i64 = ((index * 5) % 7) as i64 - 3;
        if alpha_i64 == 0 {
            continue;
        }
        let alpha_id = arena.intern_i64(alpha_i64);
        let row_expr = dag.form_expr(row);
        let scaled = dag.intern(DagKey::Scale(alpha_id, row_expr));
        root = dag.intern(DagKey::Sub(root, scaled));
    }
    let eval = dag.evaluate(root, arena);
    let stats = DagStats {
        nodes: dag.nodes.len(),
        intern_hits: dag.hits,
        node_bytes: dag.nodes.len() * std::mem::size_of::<DagKey>(),
        intern_map_entries: dag.intern.len(),
    };
    (eval.constant, eval.terms, stats)
}

struct DagStats {
    nodes: usize,
    intern_hits: u64,
    node_bytes: usize,
    intern_map_entries: usize,
}

// ---------------------------------------------------------------------------
// Integer / rational workloads
// ---------------------------------------------------------------------------

fn collect_integer_seeds(universe: &Universe) -> Vec<ExactInt> {
    let mut seeds = Vec::new();
    let mut push_form = |form: &Form| {
        if !form.constant.is_zero() {
            seeds.push(form.constant.numerator().clone());
        }
        for coeff in form.terms.values() {
            if !coeff.is_zero() {
                seeds.push(coeff.numerator().clone());
            }
        }
    };
    push_form(&universe.target);
    for row in &universe.rows {
        push_form(row);
    }
    if seeds.is_empty() {
        seeds.push(ExactInt::one());
    }
    seeds
}

fn collect_rational_seeds(universe: &Universe) -> Vec<BigRat> {
    let mut seeds = Vec::new();
    let mut push_form = |form: &Form| {
        if !form.constant.is_zero() {
            seeds.push(form.constant.clone());
        }
        for coeff in form.terms.values() {
            if !coeff.is_zero() {
                seeds.push(coeff.clone());
            }
        }
    };
    push_form(&universe.target);
    for row in &universe.rows {
        push_form(row);
    }
    if seeds.is_empty() {
        seeds.push(BigRat::one());
    }
    seeds
}

fn int_big_digest(seeds: &[ExactInt], rounds: usize) -> String {
    let mut acc = ExactInt::zero();
    let three = ExactInt::from_i64(3);
    for round in 0..rounds {
        for (index, seed) in seeds.iter().enumerate() {
            let coeff = ((index + round * 3) % 7) as i64 - 3;
            let scaled = seed.mul(&ExactInt::from_i64(coeff));
            acc = acc.add(&scaled);
            acc = acc.sub(seed);
            let triple = seed.mul(&three);
            let quotient = triple.div_exact(&three).expect("exact division by 3");
            acc = acc.add(&quotient);
        }
    }
    sha256_hex(acc.to_string().as_bytes())
}

fn int_tiered_digest(seeds: &[ExactInt], rounds: usize) -> String {
    let tiered: Vec<TieredInt> = seeds
        .iter()
        .map(|s| TieredInt::from_exact(s.clone()))
        .collect();
    let mut acc = TieredInt::zero();
    let three = TieredInt::from_i64(3);
    for round in 0..rounds {
        for (index, seed) in tiered.iter().enumerate() {
            let coeff = ((index + round * 3) % 7) as i64 - 3;
            let scaled = seed.mul(&TieredInt::from_i64(coeff));
            acc = acc.add(&scaled);
            acc = acc.sub(seed);
            let triple = seed.mul(&three);
            let quotient = triple.div_exact(&three).expect("exact division by 3");
            acc = acc.add(&quotient);
        }
    }
    sha256_hex(acc.to_exact().to_string().as_bytes())
}

fn int_i64_digest(seeds: &[ExactInt], rounds: usize) -> Result<String, String> {
    let mut native = Vec::with_capacity(seeds.len());
    for (index, seed) in seeds.iter().enumerate() {
        let value = exact_to_i64(seed).ok_or_else(|| format!("seed {index} does not fit i64"))?;
        native.push(value);
    }
    let mut acc = 0i64;
    for round in 0..rounds {
        for (index, seed) in native.iter().enumerate() {
            let coeff = ((index + round * 3) % 7) as i64 - 3;
            let scaled = seed
                .checked_mul(coeff)
                .ok_or_else(|| format!("i64 mul overflow at round {round} seed {index}"))?;
            acc = acc
                .checked_add(scaled)
                .ok_or_else(|| format!("i64 add overflow at round {round} seed {index}"))?;
            acc = acc
                .checked_sub(*seed)
                .ok_or_else(|| format!("i64 sub overflow at round {round} seed {index}"))?;
            let triple = seed
                .checked_mul(3)
                .ok_or_else(|| format!("i64 mul3 overflow at round {round} seed {index}"))?;
            let quotient = triple / 3;
            acc = acc
                .checked_add(quotient)
                .ok_or_else(|| format!("i64 addq overflow at round {round} seed {index}"))?;
        }
    }
    Ok(sha256_hex(acc.to_string().as_bytes()))
}

fn int_i128_digest(seeds: &[ExactInt], rounds: usize) -> Result<String, String> {
    let mut native = Vec::with_capacity(seeds.len());
    for (index, seed) in seeds.iter().enumerate() {
        let value = exact_to_i128(seed).ok_or_else(|| format!("seed {index} does not fit i128"))?;
        native.push(value);
    }
    let mut acc = 0i128;
    for round in 0..rounds {
        for (index, seed) in native.iter().enumerate() {
            let coeff = ((index + round * 3) % 7) as i128 - 3;
            let scaled = seed
                .checked_mul(coeff)
                .ok_or_else(|| format!("i128 mul overflow at round {round} seed {index}"))?;
            acc = acc
                .checked_add(scaled)
                .ok_or_else(|| format!("i128 add overflow at round {round} seed {index}"))?;
            acc = acc
                .checked_sub(*seed)
                .ok_or_else(|| format!("i128 sub overflow at round {round} seed {index}"))?;
            let triple = seed
                .checked_mul(3)
                .ok_or_else(|| format!("i128 mul3 overflow at round {round} seed {index}"))?;
            let quotient = triple / 3;
            acc = acc
                .checked_add(quotient)
                .ok_or_else(|| format!("i128 addq overflow at round {round} seed {index}"))?;
        }
    }
    Ok(sha256_hex(acc.to_string().as_bytes()))
}

fn rat_big_digest(seeds: &[BigRat], rounds: usize) -> String {
    let mut total = BigRat::zero();
    for round in 0..rounds {
        let mut acc = BigRat::zero();
        for (index, seed) in seeds.iter().enumerate() {
            let denom = ((index + round) % 7 + 2) as i64;
            let mult = (((index * 3 + round) % 5) as i64) - 2;
            let term = seed
                .div(&BigRat::from_i64(denom))
                .expect("nonzero denominator");
            let scaled = term.mul(&BigRat::from_i64(mult));
            acc = acc.add(&scaled);
            if index % 11 == 0 {
                acc = acc.sub(&term);
            }
        }
        total = total.add(&acc);
    }
    sha256_hex(total.canonical_token().as_bytes())
}

fn rat_tiered_digest(seeds: &[BigRat], rounds: usize) -> String {
    let tiered: Vec<TieredRat> = seeds.iter().map(TieredRat::from_big).collect();
    let mut total = TieredRat::zero();
    for round in 0..rounds {
        let mut acc = TieredRat::zero();
        for (index, seed) in tiered.iter().enumerate() {
            let denom = ((index + round) % 7 + 2) as i64;
            let mult = (((index * 3 + round) % 5) as i64) - 2;
            let term = seed
                .div(&TieredRat::from_i64(denom))
                .expect("nonzero denominator");
            let scaled = term.mul(&TieredRat::from_i64(mult));
            acc = acc.add(&scaled);
            if index % 11 == 0 {
                acc = acc.sub(&term);
            }
        }
        total = total.add(&acc);
    }
    sha256_hex(total.canonical_token().as_bytes())
}

fn rat_lazy_digest(seeds: &[BigRat], rounds: usize, batch: usize) -> String {
    let lazy: Vec<LazyRat> = seeds.iter().map(LazyRat::from_big).collect();
    let mut total = BigRat::zero();
    for round in 0..rounds {
        let mut acc = LazyRat::zero();
        let mut since_normalize = 0usize;
        let maybe_normalize = |acc: &mut LazyRat, since: &mut usize| {
            if batch > 0 && *since >= batch {
                acc.normalize();
                *since = 0;
            }
        };
        for (index, seed) in lazy.iter().enumerate() {
            let denom = ((index + round) % 7 + 2) as i64;
            let mult = (((index * 3 + round) % 5) as i64) - 2;
            let term = seed
                .div_raw(&LazyRat::from_i64(denom))
                .expect("nonzero denominator");
            since_normalize += 1;
            maybe_normalize(&mut acc, &mut since_normalize);
            let scaled = term.mul_raw(&LazyRat::from_i64(mult));
            since_normalize += 1;
            let updated = acc.add_raw(&scaled);
            acc = updated;
            since_normalize += 1;
            maybe_normalize(&mut acc, &mut since_normalize);
            if index % 11 == 0 {
                let updated = acc.sub_raw(&term);
                acc = updated;
                since_normalize += 1;
                maybe_normalize(&mut acc, &mut since_normalize);
            }
        }
        acc.normalize();
        let round_total = acc.to_big();
        total = total.add(&round_total);
    }
    sha256_hex(total.canonical_token().as_bytes())
}

// ---------------------------------------------------------------------------
// Benchmark sampling / timing helpers
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug)]
struct Sample {
    min_ms: f64,
    median_ms: f64,
    mean_ms: f64,
    p95_ms: f64,
    max_ms: f64,
}

impl Sample {
    fn from_times(mut values: Vec<f64>) -> Sample {
        values.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
        let n = values.len();
        let min_ms = values[0];
        let max_ms = values[n - 1];
        let mean_ms = values.iter().sum::<f64>() / n as f64;
        let median_ms = if n % 2 == 1 {
            values[n / 2]
        } else {
            (values[n / 2 - 1] + values[n / 2]) / 2.0
        };
        let p95_index = ((n as f64 - 1.0) * 0.95).round() as usize;
        let p95_ms = values[p95_index.min(n - 1)];
        Sample {
            min_ms,
            median_ms,
            mean_ms,
            p95_ms,
            max_ms,
        }
    }
}

fn now_ms(start: Instant) -> f64 {
    start.elapsed().as_secs_f64() * 1000.0
}

fn measure<F: FnMut()>(iterations: usize, warmup: usize, mut run: F) -> Sample {
    for _ in 0..warmup {
        run();
    }
    let mut times = Vec::with_capacity(iterations);
    for _ in 0..iterations {
        let start = Instant::now();
        run();
        times.push(now_ms(start));
    }
    Sample::from_times(times)
}

fn peak_rss_kb() -> Option<u64> {
    let status = std::fs::read_to_string("/proc/self/status").ok()?;
    for line in status.lines() {
        if let Some(rest) = line.strip_prefix("VmHWM:") {
            let number = rest.split_whitespace().next()?;
            return number.parse::<u64>().ok();
        }
    }
    None
}

// ---------------------------------------------------------------------------
// Benchmark sections
// ---------------------------------------------------------------------------

const ALL_MODES: &[&str] = &[
    "int_big",
    "int_tiered",
    "int_i64_checked",
    "int_i128_checked",
    "rat_norm",
    "rat_tiered",
    "rat_lazy_end",
    "rat_lazy_batch8",
    "baseline_forms",
    "arena",
    "layout_aos",
    "layout_soa",
    "layout_csr",
    "layout_csc",
    "layout_dense",
    "layout_adaptive",
    "matvec_fresh",
    "matvec_scratch",
];

fn mode_timing_json(sample: &Sample, extra: &str) -> String {
    format!(
        "{{\"min_ms\":{:.6},\"median_ms\":{:.6},\"mean_ms\":{:.6},\"p95_ms\":{:.6},\"max_ms\":{:.6}{}}}",
        sample.min_ms,
        sample.median_ms,
        sample.mean_ms,
        sample.p95_ms,
        sample.max_ms,
        extra
    )
}

fn json_escape(value: &str) -> String {
    let mut out = String::new();
    for ch in value.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out
}

struct BenchResult {
    mode: String,
    json_fragment: String,
}

fn timed_digest<F: FnMut() -> String>(
    iterations: usize,
    warmup: usize,
    mut run: F,
) -> (Sample, String) {
    let mut last = String::new();
    for _ in 0..warmup {
        last = run();
    }
    let mut times = Vec::with_capacity(iterations);
    for _ in 0..iterations {
        let start = Instant::now();
        last = run();
        times.push(now_ms(start));
    }
    (Sample::from_times(times), last)
}

fn run_benches(
    universe: &Universe,
    compact: &CompactUniverse,
    iterations: usize,
    warmup: usize,
    only: Option<&str>,
) -> Vec<BenchResult> {
    let selected = |name: &str| only.map_or(true, |m| m == "all" || m == name);
    let mut results = Vec::new();
    let entries = matrix_entries(compact);
    let rows = compact.rows.len() as u32;
    let cols = compact.cols() as u32;
    let int_seeds = collect_integer_seeds(universe);
    let seed_count = int_seeds.len();
    let rat_seeds = collect_rational_seeds(universe);

    if selected("int_big") {
        let (sample, digest) = timed_digest(iterations, warmup, || int_big_digest(&int_seeds, 1));
        results.push(BenchResult {
            mode: "int_big".to_string(),
            json_fragment: format!(
                "\"int_big\":{}",
                mode_timing_json(
                    &sample,
                    &format!(
                        ",\"iterations\":{},\"warmup\":{},\"digest\":\"{}\",\"seeds\":{}",
                        iterations, warmup, digest, seed_count
                    )
                )
            ),
        });
    }

    if selected("int_tiered") {
        let (sample, digest) =
            timed_digest(iterations, warmup, || int_tiered_digest(&int_seeds, 1));
        results.push(BenchResult {
            mode: "int_tiered".to_string(),
            json_fragment: format!(
                "\"int_tiered\":{}",
                mode_timing_json(
                    &sample,
                    &format!(
                        ",\"iterations\":{},\"warmup\":{},\"digest\":\"{}\",\"seeds\":{}",
                        iterations, warmup, digest, seed_count
                    )
                )
            ),
        });
    }

    for (mode, runner) in [
        (
            "int_i64_checked",
            int_i64_digest as fn(&[ExactInt], usize) -> Result<String, String>,
        ),
        (
            "int_i128_checked",
            int_i128_digest as fn(&[ExactInt], usize) -> Result<String, String>,
        ),
    ] {
        if selected(mode) {
            match runner(&int_seeds, 1) {
                Ok(_) => {
                    let (sample, digest) = timed_digest(iterations, warmup, || {
                        runner(&int_seeds, 1).expect("already applicable")
                    });
                    results.push(BenchResult {
                        mode: mode.to_string(),
                        json_fragment: format!(
                            "\"{}\":{{\"applicable\":true,\"min_ms\":{:.6},\"median_ms\":{:.6},\"mean_ms\":{:.6},\"p95_ms\":{:.6},\"max_ms\":{:.6},\"iterations\":{},\"warmup\":{},\"digest\":\"{}\",\"seeds\":{}}}",
                            mode,
                            sample.min_ms,
                            sample.median_ms,
                            sample.mean_ms,
                            sample.p95_ms,
                            sample.max_ms,
                            iterations,
                            warmup,
                            digest,
                            seed_count
                        ),
                    });
                }
                Err(reason) => {
                    results.push(BenchResult {
                        mode: mode.to_string(),
                        json_fragment: format!(
                            "\"{}\":{{\"applicable\":false,\"reason\":\"{}\",\"digest\":null}}",
                            mode,
                            json_escape(&reason)
                        ),
                    });
                }
            }
        }
    }

    for (mode, batch) in [
        ("rat_norm", None),
        ("rat_tiered", None),
        ("rat_lazy_end", Some(0usize)),
        ("rat_lazy_batch8", Some(8usize)),
    ] {
        if !selected(mode) {
            continue;
        }
        let (sample, digest) = match batch {
            None => {
                let is_tiered = mode == "rat_tiered";
                timed_digest(iterations, warmup, || {
                    if is_tiered {
                        rat_tiered_digest(&rat_seeds, 1)
                    } else {
                        rat_big_digest(&rat_seeds, 1)
                    }
                })
            }
            Some(batch) => {
                timed_digest(iterations, warmup, || rat_lazy_digest(&rat_seeds, 1, batch))
            }
        };
        results.push(BenchResult {
            mode: mode.to_string(),
            json_fragment: format!(
                "\"{}\":{}",
                mode,
                mode_timing_json(
                    &sample,
                    &format!(
                        ",\"iterations\":{},\"warmup\":{},\"digest\":\"{}\",\"seeds\":{},\"batch\":{}",
                        iterations,
                        warmup,
                        digest,
                        rat_seeds.len(),
                        batch.map(|b| b.to_string()).unwrap_or_else(|| "null".to_string())
                    )
                )
            ),
        });
    }

    if selected("baseline_forms") {
        let (sample, digest) = timed_digest(iterations, warmup, || {
            let combined = baseline_combined_form(universe);
            digest_form(&combined)
        });
        results.push(BenchResult {
            mode: "baseline_forms".to_string(),
            json_fragment: format!(
                "\"baseline_forms\":{}",
                mode_timing_json(
                    &sample,
                    &format!(
                        ",\"iterations\":{},\"warmup\":{},\"digest\":\"{}\"",
                        iterations, warmup, digest
                    )
                )
            ),
        });
    }

    if selected("arena") {
        let (sample, digest, stats) = {
            let mut last_digest = String::new();
            let mut last_stats = None;
            let mut run = || {
                let mut arena = compact.coeffs.clone();
                let (constant, terms, stats) = arena_combined_form(compact, &mut arena);
                let eval = EvalForm { constant, terms };
                last_digest = digest_eval_form(&eval, &compact.atoms);
                last_stats = Some(stats);
                last_digest.clone()
            };
            let (sample, _) = timed_digest(iterations, warmup, &mut run);
            let stats = last_stats.expect("stats");
            (sample, last_digest, stats)
        };
        results.push(BenchResult {
            mode: "arena".to_string(),
            json_fragment: format!(
                "\"arena\":{}",
                mode_timing_json(
                    &sample,
                    &format!(
                        ",\"iterations\":{},\"warmup\":{},\"digest\":\"{}\",\"dag_nodes\":{},\"dag_intern_hits\":{},\"dag_node_bytes\":{},\"dag_intern_entries\":{}",
                        iterations,
                        warmup,
                        digest,
                        stats.nodes,
                        stats.intern_hits,
                        stats.node_bytes,
                        stats.intern_map_entries
                    )
                )
            ),
        });
    }

    let x_tiered = column_vector_tiered(cols as usize);
    let x_big = column_vector(cols as usize);
    let baseline_digest = digest_bigrat_vec(&baseline_transpose_matvec(universe, &x_big));

    if selected("layout_aos") {
        let matrix = AosMatrix::from_entries(rows, cols, &entries);
        let mut scratch = vec![TieredRat::zero(); rows as usize];
        let (sample, digest) = timed_digest(iterations, warmup, || {
            matrix.matvec_scratch(&compact.coeffs, &x_tiered, &mut scratch);
            std::hint::black_box(&scratch);
            digest_tiered_vec(&scratch)
        });
        results.push(BenchResult {
            mode: "layout_aos".to_string(),
            json_fragment: format!(
                "\"layout_aos\":{}",
                mode_timing_json(
                    &sample,
                    &format!(
                        ",\"iterations\":{},\"warmup\":{},\"digest\":\"{}\",\"storage_bytes\":{},\"baseline_digest\":\"{}\"",
                        iterations,
                        warmup,
                        digest,
                        matrix.bytes(),
                        baseline_digest
                    )
                )
            ),
        });
    }

    if selected("layout_soa") {
        let matrix = SoaMatrix::from_entries(rows, cols, &entries);
        let mut scratch = vec![TieredRat::zero(); rows as usize];
        let (sample, digest) = timed_digest(iterations, warmup, || {
            matrix.matvec_scratch(&compact.coeffs, &x_tiered, &mut scratch);
            std::hint::black_box(&scratch);
            digest_tiered_vec(&scratch)
        });
        results.push(BenchResult {
            mode: "layout_soa".to_string(),
            json_fragment: format!(
                "\"layout_soa\":{}",
                mode_timing_json(
                    &sample,
                    &format!(
                        ",\"iterations\":{},\"warmup\":{},\"digest\":\"{}\",\"storage_bytes\":{},\"baseline_digest\":\"{}\"",
                        iterations, warmup, digest, matrix.bytes(), baseline_digest
                    )
                )
            ),
        });
    }

    if selected("layout_csr") {
        let matrix = CsrMatrix::from_entries(rows, cols, &entries);
        let mut scratch = vec![TieredRat::zero(); rows as usize];
        let (sample, digest) = timed_digest(iterations, warmup, || {
            matrix.matvec_scratch(&compact.coeffs, &x_tiered, &mut scratch);
            std::hint::black_box(&scratch);
            digest_tiered_vec(&scratch)
        });
        results.push(BenchResult {
            mode: "layout_csr".to_string(),
            json_fragment: format!(
                "\"layout_csr\":{}",
                mode_timing_json(
                    &sample,
                    &format!(
                        ",\"iterations\":{},\"warmup\":{},\"digest\":\"{}\",\"storage_bytes\":{},\"baseline_digest\":\"{}\"",
                        iterations, warmup, digest, matrix.bytes(), baseline_digest
                    )
                )
            ),
        });
    }

    if selected("layout_csc") {
        let matrix = CscMatrix::from_entries(rows, cols, &entries);
        let mut scratch = vec![TieredRat::zero(); rows as usize];
        let (sample, digest) = timed_digest(iterations, warmup, || {
            matrix.matvec_scratch(&compact.coeffs, &x_tiered, &mut scratch);
            std::hint::black_box(&scratch);
            digest_tiered_vec(&scratch)
        });
        results.push(BenchResult {
            mode: "layout_csc".to_string(),
            json_fragment: format!(
                "\"layout_csc\":{}",
                mode_timing_json(
                    &sample,
                    &format!(
                        ",\"iterations\":{},\"warmup\":{},\"digest\":\"{}\",\"storage_bytes\":{},\"baseline_digest\":\"{}\"",
                        iterations, warmup, digest, matrix.bytes(), baseline_digest
                    )
                )
            ),
        });
    }

    if selected("layout_dense") {
        let matrix = DenseMatrix::from_entries(rows, cols, &entries);
        let mut scratch = vec![TieredRat::zero(); rows as usize];
        let (sample, digest) = timed_digest(iterations, warmup, || {
            matrix.matvec_scratch(&compact.coeffs, &x_tiered, &mut scratch);
            std::hint::black_box(&scratch);
            digest_tiered_vec(&scratch)
        });
        results.push(BenchResult {
            mode: "layout_dense".to_string(),
            json_fragment: format!(
                "\"layout_dense\":{}",
                mode_timing_json(
                    &sample,
                    &format!(
                        ",\"iterations\":{},\"warmup\":{},\"digest\":\"{}\",\"storage_bytes\":{},\"baseline_digest\":\"{}\"",
                        iterations, warmup, digest, matrix.bytes(), baseline_digest
                    )
                )
            ),
        });
    }

    if selected("layout_adaptive") {
        let (matrix, choice, density_ppm) = AdaptiveMatrix::build(rows, cols, &entries);
        let mut scratch = vec![TieredRat::zero(); rows as usize];
        let (sample, digest) = timed_digest(iterations, warmup, || {
            matrix.matvec_scratch(&compact.coeffs, &x_tiered, &mut scratch);
            std::hint::black_box(&scratch);
            digest_tiered_vec(&scratch)
        });
        results.push(BenchResult {
            mode: "layout_adaptive".to_string(),
            json_fragment: format!(
                "\"layout_adaptive\":{}",
                mode_timing_json(
                    &sample,
                    &format!(
                        ",\"iterations\":{},\"warmup\":{},\"digest\":\"{}\",\"storage_bytes\":{},\"choice\":\"{}\",\"density_ppm\":{},\"baseline_digest\":\"{}\"",
                        iterations,
                        warmup,
                        digest,
                        matrix.bytes(),
                        choice,
                        density_ppm,
                        baseline_digest
                    )
                )
            ),
        });
    }

    if selected("matvec_fresh") {
        let matrix = CscMatrix::from_entries(rows, cols, &entries);
        let (sample, digest) = timed_digest(iterations, warmup, || {
            let mut out = vec![TieredRat::zero(); rows as usize];
            matrix.matvec_scratch(&compact.coeffs, &x_tiered, &mut out);
            std::hint::black_box(&out);
            digest_tiered_vec(&out)
        });
        results.push(BenchResult {
            mode: "matvec_fresh".to_string(),
            json_fragment: format!(
                "\"matvec_fresh\":{}",
                mode_timing_json(
                    &sample,
                    &format!(
                        ",\"iterations\":{},\"warmup\":{},\"digest\":\"{}\",\"baseline_digest\":\"{}\"",
                        iterations, warmup, digest, baseline_digest
                    )
                )
            ),
        });
    }

    if selected("matvec_scratch") {
        let matrix = CscMatrix::from_entries(rows, cols, &entries);
        let mut scratch = vec![TieredRat::zero(); rows as usize];
        let (sample, digest) = timed_digest(iterations, warmup, || {
            matrix.matvec_scratch(&compact.coeffs, &x_tiered, &mut scratch);
            std::hint::black_box(&scratch);
            digest_tiered_vec(&scratch)
        });
        results.push(BenchResult {
            mode: "matvec_scratch".to_string(),
            json_fragment: format!(
                "\"matvec_scratch\":{}",
                mode_timing_json(
                    &sample,
                    &format!(
                        ",\"iterations\":{},\"warmup\":{},\"digest\":\"{}\",\"baseline_digest\":\"{}\"",
                        iterations, warmup, digest, baseline_digest
                    )
                )
            ),
        });
    }

    results
}

// ---------------------------------------------------------------------------
// Verification (exact equivalence across representations and layouts)
// ---------------------------------------------------------------------------

fn verify_all(universe: &Universe, compact: &CompactUniverse) -> Result<String, Refusal> {
    let entries = matrix_entries(compact);
    let rows = compact.rows.len() as u32;
    let cols = compact.cols() as u32;

    let int_seeds = collect_integer_seeds(universe);
    let rat_seeds = collect_rational_seeds(universe);
    let int_big = int_big_digest(&int_seeds, 1);
    let int_tiered = int_tiered_digest(&int_seeds, 1);
    let int_tiered_eq = int_big == int_tiered;
    let i64_result = int_i64_digest(&int_seeds, 1);
    let i128_result = int_i128_digest(&int_seeds, 1);
    let i64_applicable = i64_result.is_ok();
    let i128_applicable = i128_result.is_ok();
    let i64_eq = i64_result.as_ref().map_or(true, |d| *d == int_big);
    let i128_eq = i128_result.as_ref().map_or(true, |d| *d == int_big);

    let rat_big = rat_big_digest(&rat_seeds, 1);
    let rat_tiered = rat_tiered_digest(&rat_seeds, 1);
    let rat_lazy_end = rat_lazy_digest(&rat_seeds, 1, 0);
    let rat_lazy_batch8 = rat_lazy_digest(&rat_seeds, 1, 8);
    let rat_eq = rat_big == rat_tiered && rat_big == rat_lazy_end && rat_big == rat_lazy_batch8;

    let baseline_form = baseline_combined_form(universe);
    let baseline_form_digest = digest_form(&baseline_form);
    let mut arena_for_eval = compact.coeffs.clone();
    let (constant, terms, dag_stats) = arena_combined_form(compact, &mut arena_for_eval);
    let eval = EvalForm { constant, terms };
    let arena_digest = digest_eval_form(&eval, &compact.atoms);
    let arena_eq = baseline_form_digest == arena_digest;

    let x_big = column_vector(cols as usize);
    let x_tiered = column_vector_tiered(cols as usize);
    let baseline_vec = baseline_transpose_matvec(universe, &x_big);
    let baseline_vec_digest = digest_bigrat_vec(&baseline_vec);

    let mut layout_ok = true;
    let mut layout_digests = Vec::new();

    let aos = AosMatrix::from_entries(rows, cols, &entries);
    let mut out = vec![TieredRat::zero(); rows as usize];
    aos.matvec_scratch(&compact.coeffs, &x_tiered, &mut out);
    let aos_digest = digest_tiered_vec(&out);
    layout_ok &= aos_digest == baseline_vec_digest;
    layout_digests.push(("aos", aos_digest, aos.bytes(), "sparse".to_string()));

    let soa = SoaMatrix::from_entries(rows, cols, &entries);
    out = vec![TieredRat::zero(); rows as usize];
    soa.matvec_scratch(&compact.coeffs, &x_tiered, &mut out);
    let soa_digest = digest_tiered_vec(&out);
    layout_ok &= soa_digest == baseline_vec_digest;
    layout_digests.push(("soa", soa_digest, soa.bytes(), "sparse".to_string()));

    let csr = CsrMatrix::from_entries(rows, cols, &entries);
    out = vec![TieredRat::zero(); rows as usize];
    csr.matvec_scratch(&compact.coeffs, &x_tiered, &mut out);
    let csr_digest = digest_tiered_vec(&out);
    layout_ok &= csr_digest == baseline_vec_digest;
    layout_digests.push(("csr", csr_digest, csr.bytes(), "sparse".to_string()));

    let csc = CscMatrix::from_entries(rows, cols, &entries);
    out = vec![TieredRat::zero(); rows as usize];
    csc.matvec_scratch(&compact.coeffs, &x_tiered, &mut out);
    let csc_digest = digest_tiered_vec(&out);
    layout_ok &= csc_digest == baseline_vec_digest;
    layout_digests.push(("csc", csc_digest, csc.bytes(), "sparse".to_string()));

    let dense = DenseMatrix::from_entries(rows, cols, &entries);
    out = vec![TieredRat::zero(); rows as usize];
    dense.matvec_scratch(&compact.coeffs, &x_tiered, &mut out);
    let dense_digest = digest_tiered_vec(&out);
    layout_ok &= dense_digest == baseline_vec_digest;
    layout_digests.push(("dense", dense_digest, dense.bytes(), "dense".to_string()));

    let (adaptive, choice, density_ppm) = AdaptiveMatrix::build(rows, cols, &entries);
    out = vec![TieredRat::zero(); rows as usize];
    adaptive.matvec_scratch(&compact.coeffs, &x_tiered, &mut out);
    let adaptive_digest = digest_tiered_vec(&out);
    layout_ok &= adaptive_digest == baseline_vec_digest;
    layout_digests.push((
        "adaptive",
        adaptive_digest.clone(),
        adaptive.bytes(),
        format!("{choice}:{density_ppm}ppm"),
    ));

    // Scratch reuse must equal fresh allocation and reset cleanly.
    let mut scratch = vec![TieredRat::from_i64(12345); rows as usize];
    csc.matvec_scratch(&compact.coeffs, &x_tiered, &mut scratch);
    let reuse_digest_first = digest_tiered_vec(&scratch);
    csc.matvec_scratch(&compact.coeffs, &x_tiered, &mut scratch);
    let reuse_digest_second = digest_tiered_vec(&scratch);
    let mut fresh = vec![TieredRat::zero(); rows as usize];
    csc.matvec_scratch(&compact.coeffs, &x_tiered, &mut fresh);
    let fresh_digest = digest_tiered_vec(&fresh);
    let scratch_ok = reuse_digest_first == fresh_digest && reuse_digest_second == fresh_digest;

    let all_ok =
        int_tiered_eq && i64_eq && i128_eq && rat_eq && arena_eq && layout_ok && scratch_ok;

    let mut layout_json = String::new();
    for (index, (name, digest, bytes, kind)) in layout_digests.iter().enumerate() {
        if index > 0 {
            layout_json.push(',');
        }
        layout_json.push_str(&format!(
            "\"{}\":{{\"digest\":\"{}\",\"storage_bytes\":{},\"kind\":\"{}\"}}",
            name,
            digest,
            bytes,
            json_escape(kind)
        ));
    }
    let i64_reason = match &i64_result {
        Ok(_) => "null".to_string(),
        Err(reason) => format!("\"{}\"", json_escape(reason)),
    };
    let i128_reason = match &i128_result {
        Ok(_) => "null".to_string(),
        Err(reason) => format!("\"{}\"", json_escape(reason)),
    };
    let i64_digest_json = match &i64_result {
        Ok(digest) => format!("\"{digest}\""),
        Err(_) => "null".to_string(),
    };
    let i128_digest_json = match &i128_result {
        Ok(digest) => format!("\"{digest}\""),
        Err(_) => "null".to_string(),
    };

    Ok(format!(
        "{{\"schema\":\"tekmerion.tiered-exact-arith-verify/1\",\
         \"rows\":{},\"cols\":{},\"base_rows\":{},\"candidate_rows\":{},\"nnz\":{},\"atoms\":{},\"interned_coefficients\":{},\
         \"equivalence\":{{\"all_ok\":{},\"int_big_vs_tiered\":{},\"int_i64_checked\":{},\"int_i64_applicable\":{},\"int_i64_reason\":{},\"int_i128_checked\":{},\"int_i128_applicable\":{},\"int_i128_reason\":{},\
         \"rational_big_vs_tiered_vs_lazy\":{},\"arena_vs_baseline_forms\":{},\"layouts_vs_baseline\":{},\"scratch_reuse_vs_fresh\":{}}},\
         \"digests\":{{\"int_big\":\"{}\",\"int_tiered\":\"{}\",\"rat_big\":\"{}\",\"rat_tiered\":\"{}\",\"rat_lazy_end\":\"{}\",\"rat_lazy_batch8\":\"{}\",\
         \"baseline_forms\":\"{}\",\"arena\":\"{}\",\"matvec_baseline\":\"{}\",\"matvec_adaptive\":\"{}\",\"int_i64_checked\":{},\"int_i128_checked\":{}}},\
         \"dag\":{{\"nodes\":{},\"intern_hits\":{},\"node_bytes\":{},\"intern_entries\":{}}},\
         \"layouts\":{{{}}}}}",
        rows,
        cols,
        universe.base_rows,
        universe.candidate_rows,
        universe.nnz(),
        universe.atoms.len(),
        compact.coeffs.len(),
        all_ok,
        int_tiered_eq,
        i64_result.is_ok(),
        i64_applicable,
        i64_reason,
        i128_result.is_ok(),
        i128_applicable,
        i128_reason,
        rat_eq,
        arena_eq,
        layout_ok,
        scratch_ok,
        int_big,
        int_tiered,
        rat_big,
        rat_tiered,
        rat_lazy_end,
        rat_lazy_batch8,
        baseline_form_digest,
        arena_digest,
        baseline_vec_digest,
        adaptive_digest.clone(),
        i64_digest_json,
        i128_digest_json,
        dag_stats.nodes,
        dag_stats.intern_hits,
        dag_stats.node_bytes,
        dag_stats.intern_map_entries,
        layout_json
    ))
}

// ---------------------------------------------------------------------------
// Self-test for promotion/overflow boundaries
// ---------------------------------------------------------------------------

fn run_selftest() -> Result<String, String> {
    let mut checks = 0usize;
    let mut promotions = Vec::new();

    fn check_eq(
        label: &str,
        tiered: &TieredInt,
        expected: &ExactInt,
        checks: &mut usize,
    ) -> Result<(), String> {
        *checks += 1;
        let actual = tiered.to_exact();
        if &actual != expected {
            return Err(format!("{label}: tiered {actual} != expected {expected}"));
        }
        Ok(())
    }

    let max64 = ExactInt::from_i64(i64::MAX);
    let min64 = ExactInt::from_i64(i64::MIN);
    let onesmall = TieredInt::from_i64(1);
    let sum = TieredInt::from_i64(i64::MAX).add(&onesmall);
    check_eq(
        "i64::MAX + 1",
        &sum,
        &max64.add(&onesmall.to_exact()),
        &mut checks,
    )?;
    promotions.push((sum.clone(), "i64::MAX + 1"));
    if !matches!(sum, TieredInt::Wide(_)) {
        return Err("i64::MAX + 1 did not promote to Wide".to_string());
    }

    let difference = TieredInt::from_i64(i64::MIN).sub(&onesmall);
    check_eq(
        "i64::MIN - 1",
        &difference,
        &min64.sub(&onesmall.to_exact()),
        &mut checks,
    )?;
    if !matches!(difference, TieredInt::Wide(_)) {
        return Err("i64::MIN - 1 did not promote to Wide".to_string());
    }

    let product = TieredInt::from_i64(i64::MAX).mul(&TieredInt::from_i64(i64::MAX));
    check_eq(
        "i64::MAX * i64::MAX",
        &product,
        &max64.mul(&max64),
        &mut checks,
    )?;
    if !matches!(product, TieredInt::Wide(_)) {
        return Err("i64::MAX * i64::MAX did not promote to Wide".to_string());
    }

    let wide_max = TieredInt::from_i128(i128::MAX);
    let wide_sum = wide_max.add(&TieredInt::from_i128(1));
    let expected_wide_sum = exact_from_i128(i128::MAX).add(&ExactInt::one());
    check_eq("i128::MAX + 1", &wide_sum, &expected_wide_sum, &mut checks)?;
    if !matches!(wide_sum, TieredInt::Big(_)) {
        return Err("i128::MAX + 1 did not promote to Big".to_string());
    }
    promotions.push((wide_sum.clone(), "i128::MAX + 1"));

    let wide_min = TieredInt::from_i128(i128::MIN);
    let wide_diff = wide_min.sub(&TieredInt::from_i128(1));
    let expected_wide_diff = exact_from_i128(i128::MIN).sub(&ExactInt::one());
    check_eq(
        "i128::MIN - 1",
        &wide_diff,
        &expected_wide_diff,
        &mut checks,
    )?;
    if !matches!(wide_diff, TieredInt::Big(_)) {
        return Err("i128::MIN - 1 did not promote to Big".to_string());
    }

    let wide_prod = wide_max.mul(&TieredInt::from_i128(2));
    check_eq(
        "i128::MAX * 2",
        &wide_prod,
        &exact_from_i128(i128::MAX).mul(&ExactInt::from_i64(2)),
        &mut checks,
    )?;
    if !matches!(wide_prod, TieredInt::Big(_)) {
        return Err("i128::MAX * 2 did not promote to Big".to_string());
    }

    // Exact division at the boundary and refusal of inexact division.
    checks += 1;
    let quotient = TieredInt::from_i64(i64::MIN)
        .div_exact(&TieredInt::from_i64(-1))
        .ok_or_else(|| "i64::MIN / -1 exact division failed".to_string())?;
    check_eq("i64::MIN / -1", &quotient, &min64.neg(), &mut checks)?;
    checks += 1;
    if TieredInt::from_i64(5)
        .div_exact(&TieredInt::from_i64(2))
        .is_some()
    {
        return Err("inexact division was not refused".to_string());
    }
    checks += 1;
    if TieredInt::from_i64(7)
        .div_exact(&TieredInt::zero())
        .is_some()
    {
        return Err("division by zero was not refused".to_string());
    }

    // Tiered rational exactness and cancellation near boundaries.
    let a =
        TieredRat::new(TieredInt::from_i64(i64::MAX), TieredInt::from_i64(3)).expect("rational");
    let b = TieredRat::new(TieredInt::from_i64(2), TieredInt::from_i64(3)).expect("rational");
    let sum_rat = a.add(&b);
    let expected_rat = BigRat::new(max64.clone(), ExactInt::from_i64(3))
        .expect("rat")
        .add(&BigRat::new(ExactInt::from_i64(2), ExactInt::from_i64(3)).expect("rat"));
    checks += 1;
    if sum_rat.to_big() != expected_rat {
        return Err("tiered rational boundary addition mismatch".to_string());
    }

    // Lazy rational delayed normalization must equal normalized baseline.
    let mut lazy =
        LazyRat::from_big(&BigRat::new(max64.clone(), ExactInt::from_i64(3)).expect("rat"));
    lazy = lazy
        .div_raw(&LazyRat::from_i64(7))
        .expect("nonzero")
        .mul_raw(&LazyRat::from_i64(21))
        .add_raw(&LazyRat::from_i64(-1));
    let lazy_big = lazy.to_big();
    let baseline = BigRat::new(max64.clone(), ExactInt::from_i64(3))
        .expect("rat")
        .div(&BigRat::from_i64(7))
        .expect("nonzero")
        .mul(&BigRat::from_i64(21))
        .add(&BigRat::from_i64(-1));
    checks += 1;
    if lazy_big != baseline {
        return Err("lazy rational normalization mismatch".to_string());
    }

    // Exact no-precision-loss check on large multi-limb values.
    let big = ExactInt::from_u128(u128::MAX).add(&ExactInt::one());
    let tiered_big = TieredInt::from_exact(big.clone())
        .mul(&TieredInt::from_exact(big.clone()))
        .sub(&TieredInt::from_exact(big.mul(&big)));
    checks += 1;
    if !tiered_big.is_zero() {
        return Err("large multi-limb cancellation was not exact".to_string());
    }

    let promo_names: Vec<String> = promotions
        .iter()
        .map(|(value, label)| {
            format!(
                "{{\"label\":\"{}\",\"kind\":\"{}\"}}",
                json_escape(label),
                match value {
                    TieredInt::Small(_) => "small",
                    TieredInt::Wide(_) => "wide",
                    TieredInt::Big(_) => "big",
                }
            )
        })
        .collect();
    Ok(format!(
        "{{\"schema\":\"tekmerion.tiered-exact-arith-selftest/1\",\"ok\":true,\"checks\":{},\"promotions\":[{}]}}",
        checks,
        promo_names.join(",")
    ))
}

// ---------------------------------------------------------------------------
// CLI
// ---------------------------------------------------------------------------

fn usage() {
    eprintln!("usage:");
    eprintln!("  tiered_exact_arith verify <system> [--candidates <file>] [--json]");
    eprintln!("  tiered_exact_arith bench <system> [--candidates <file>] [--iterations N] [--warmup N] [--only MODE|all] [--json]");
    eprintln!("  tiered_exact_arith selftest [--json]");
}

fn read_text(path: &str) -> Result<String, Refusal> {
    std::fs::read_to_string(path).map_err(|error| Refusal::Io {
        detail: format!("{path}: {error}"),
    })
}

fn parse_flag_value(args: &[String], index: &mut usize, flag: &str) -> Result<String, String> {
    *index += 1;
    if *index >= args.len() {
        return Err(format!("missing value for {flag}"));
    }
    Ok(args[*index].clone())
}

fn parse_usize_arg(token: &str, label: &str) -> Result<usize, String> {
    token
        .parse::<usize>()
        .map_err(|_| format!("invalid {label}: {token}"))
}

fn prepare(
    system_path: &str,
    candidates_path: Option<&str>,
) -> Result<(Universe, CompactUniverse), Refusal> {
    let text = read_text(system_path)?;
    let system = parse_system(&text)?;
    let candidates = match candidates_path {
        Some(path) => {
            let text = read_text(path)?;
            parse_candidates(&text)?
        }
        None => Vec::new(),
    };
    let universe = Universe::build(&system, &candidates);
    let compact = CompactUniverse::build(&universe);
    Ok((universe, compact))
}

fn run_cli() -> i32 {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.is_empty() {
        usage();
        return 2;
    }
    let command = args[0].as_str();
    if command == "selftest" {
        match run_selftest() {
            Ok(json) => {
                println!("{json}");
                0
            }
            Err(detail) => {
                eprintln!("REFUSED selftest_failed: {detail}");
                1
            }
        }
    } else if command == "verify" || command == "bench" {
        if args.len() < 2 {
            usage();
            return 2;
        }
        let system_path = args[1].clone();
        let mut candidates_path: Option<String> = None;
        let mut iterations = 10usize;
        let mut warmup = 1usize;
        let mut only: Option<String> = None;
        let mut index = 2usize;
        while index < args.len() {
            match args[index].as_str() {
                "--candidates" => match parse_flag_value(&args, &mut index, "--candidates") {
                    Ok(value) => candidates_path = Some(value),
                    Err(detail) => {
                        eprintln!("REFUSED malformed: {detail}");
                        return 2;
                    }
                },
                "--iterations" => match parse_flag_value(&args, &mut index, "--iterations") {
                    Ok(value) => match parse_usize_arg(&value, "iterations") {
                        Ok(v) if v > 0 => iterations = v,
                        _ => {
                            eprintln!("REFUSED malformed: iterations must be a positive integer");
                            return 2;
                        }
                    },
                    Err(detail) => {
                        eprintln!("REFUSED malformed: {detail}");
                        return 2;
                    }
                },
                "--warmup" => match parse_flag_value(&args, &mut index, "--warmup") {
                    Ok(value) => match parse_usize_arg(&value, "warmup") {
                        Ok(v) => warmup = v,
                        Err(detail) => {
                            eprintln!("REFUSED malformed: {detail}");
                            return 2;
                        }
                    },
                    Err(detail) => {
                        eprintln!("REFUSED malformed: {detail}");
                        return 2;
                    }
                },
                "--only" => match parse_flag_value(&args, &mut index, "--only") {
                    Ok(value) => {
                        if value != "all" && !ALL_MODES.contains(&value.as_str()) {
                            eprintln!("REFUSED malformed: unknown mode {value:?}");
                            return 2;
                        }
                        only = Some(value);
                    }
                    Err(detail) => {
                        eprintln!("REFUSED malformed: {detail}");
                        return 2;
                    }
                },
                "--json" => {}
                other => {
                    eprintln!("REFUSED malformed: unknown option {other:?}");
                    return 2;
                }
            }
            index += 1;
        }
        let (universe, compact) = match prepare(&system_path, candidates_path.as_deref()) {
            Ok(prepared) => prepared,
            Err(refusal) => {
                eprintln!("REFUSED {}", refusal);
                return 2;
            }
        };
        if command == "verify" {
            match verify_all(&universe, &compact) {
                Ok(json) => {
                    println!("{json}");
                    0
                }
                Err(refusal) => {
                    eprintln!("REFUSED {}", refusal);
                    2
                }
            }
        } else {
            let results = run_benches(&universe, &compact, iterations, warmup, only.as_deref());
            let entries = matrix_entries(&compact);
            let rows = compact.rows.len() as u32;
            let cols = compact.cols() as u32;
            let (adaptive, choice, density_ppm) = AdaptiveMatrix::build(rows, cols, &entries);
            let fragments: Vec<String> = results
                .iter()
                .map(|result| result.json_fragment.clone())
                .collect();
            let rss = peak_rss_kb()
                .map(|v| v.to_string())
                .unwrap_or_else(|| "null".to_string());
            let json = format!(
                "{{\"schema\":\"tekmerion.tiered-exact-arith-bench/1\",\
                 \"rows\":{},\"cols\":{},\"base_rows\":{},\"candidate_rows\":{},\"nnz\":{},\"atoms\":{},\"interned_coefficients\":{},\
                 \"adaptive_choice\":\"{}\",\"adaptive_density_ppm\":{},\"adaptive_bytes\":{},\
                 \"iterations\":{},\"warmup\":{},\"process_peak_rss_kb\":{},\"modes\":{{{}}}}}",
                rows,
                cols,
                universe.base_rows,
                universe.candidate_rows,
                universe.nnz(),
                universe.atoms.len(),
                compact.coeffs.len(),
                choice,
                density_ppm,
                adaptive.bytes(),
                iterations,
                warmup,
                rss,
                fragments.join(",")
            );
            println!("{json}");
            0
        }
    } else {
        usage();
        2
    }
}

fn main() {
    std::process::exit(run_cli());
}

// ---------------------------------------------------------------------------
// Built-in Rust unit tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sha256_matches_known_vector() {
        assert_eq!(
            sha256_hex(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }

    #[test]
    fn big_and_tiered_rational_match_on_small_values() {
        let a = BigRat::new(ExactInt::from_i64(7), ExactInt::from_i64(9)).unwrap();
        let b = BigRat::new(ExactInt::from_i64(-5), ExactInt::from_i64(6)).unwrap();
        let big_sum = a.add(&b);
        let tiered_sum = TieredRat::from_big(&a).add(&TieredRat::from_big(&b));
        assert_eq!(big_sum.canonical_token(), tiered_sum.canonical_token());
        let big_product = a.mul(&b);
        let tiered_product = TieredRat::from_big(&a).mul(&TieredRat::from_big(&b));
        assert_eq!(
            big_product.canonical_token(),
            tiered_product.canonical_token()
        );
    }

    #[test]
    fn tiered_int_promotes_and_preserves_exactness() {
        let max64 = ExactInt::from_i64(i64::MAX);
        let sum = TieredInt::from_i64(i64::MAX).add(&TieredInt::from_i64(1));
        assert!(matches!(sum, TieredInt::Wide(_)));
        assert_eq!(sum.to_exact(), max64.add(&ExactInt::one()));
        let diff = TieredInt::from_i64(i64::MIN).sub(&TieredInt::from_i64(1));
        assert!(matches!(diff, TieredInt::Wide(_)));
        assert_eq!(
            diff.to_exact(),
            ExactInt::from_i64(i64::MIN).sub(&ExactInt::one())
        );
        let mul = TieredInt::from_i64(i64::MAX).mul(&TieredInt::from_i64(i64::MAX));
        assert!(matches!(mul, TieredInt::Wide(_)));
        assert_eq!(mul.to_exact(), max64.mul(&max64));
        let wide_max = TieredInt::from_i128(i128::MAX);
        let wide_sum = wide_max.add(&TieredInt::from_i128(1));
        assert!(matches!(wide_sum, TieredInt::Big(_)));
        assert_eq!(
            wide_sum.to_exact(),
            exact_from_i128(i128::MAX).add(&ExactInt::one())
        );
    }

    #[test]
    fn tiered_int_div_exact_and_gcd_boundaries() {
        let min = TieredInt::from_i64(i64::MIN);
        let neg_one = TieredInt::from_i64(-1);
        assert_eq!(
            min.div_exact(&neg_one).unwrap().to_exact(),
            ExactInt::from_i64(i64::MIN).neg()
        );
        assert!(TieredInt::from_i64(5)
            .div_exact(&TieredInt::from_i64(2))
            .is_none());
        assert!(TieredInt::from_i64(5)
            .div_exact(&TieredInt::zero())
            .is_none());
        assert_eq!(
            TieredInt::from_i64(-12)
                .gcd(&TieredInt::from_i64(18))
                .to_exact(),
            ExactInt::from_i64(6)
        );
        assert_eq!(
            TieredInt::from_i64(i64::MIN)
                .gcd(&TieredInt::from_i64(0))
                .to_exact(),
            ExactInt::from_i64(i64::MIN).neg()
        );
    }

    #[test]
    fn lazy_rational_matches_normalized_baseline() {
        let a = BigRat::new(ExactInt::from_i64(i64::MAX), ExactInt::from_i64(12)).unwrap();
        let b = BigRat::new(ExactInt::from_i64(-7), ExactInt::from_i64(18)).unwrap();
        let baseline = a
            .add(&b)
            .mul(&BigRat::new(ExactInt::from_i64(5), ExactInt::from_i64(3)).unwrap())
            .sub(&b)
            .div(&BigRat::new(ExactInt::from_i64(11), ExactInt::from_i64(7)).unwrap())
            .unwrap();
        let mut lazy = LazyRat::from_big(&a)
            .add_raw(&LazyRat::from_big(&b))
            .mul_raw(&LazyRat::from_i64(5).div_raw(&LazyRat::from_i64(3)).unwrap())
            .sub_raw(&LazyRat::from_big(&b))
            .div_raw(
                &LazyRat::from_i64(11)
                    .div_raw(&LazyRat::from_i64(7))
                    .unwrap(),
            )
            .unwrap();
        lazy.normalize();
        assert_eq!(lazy.to_big(), baseline);
        let mut batch = LazyRat::from_big(&a);
        batch = batch.add_raw(&LazyRat::from_big(&b));
        batch.normalize();
        batch = batch.mul_raw(&LazyRat::from_i64(5).div_raw(&LazyRat::from_i64(3)).unwrap());
        batch.normalize();
        batch = batch.sub_raw(&LazyRat::from_big(&b));
        batch.normalize();
        batch = batch
            .div_raw(
                &LazyRat::from_i64(11)
                    .div_raw(&LazyRat::from_i64(7))
                    .unwrap(),
            )
            .unwrap();
        batch.normalize();
        assert_eq!(batch.to_big(), baseline);
    }

    #[test]
    fn large_values_have_no_precision_loss() {
        let big = ExactInt::from_u128(u128::MAX)
            .mul(&ExactInt::from_u128(u128::MAX))
            .add(&ExactInt::from_i64(7));
        let tiered = TieredInt::from_exact(big.clone());
        let square = tiered.mul(&tiered);
        assert_eq!(square.to_exact(), big.mul(&big));
        assert!(!matches!(tiered, TieredInt::Small(_)));
        assert!(!matches!(tiered, TieredInt::Wide(_)));
    }

    #[test]
    fn parser_refuses_malformed_system_and_candidates() {
        let good = "tekmerion-sparse-system/v1\nclaim=A-transpose-lambda-e\ndims=1x1\ntarget 0/1 x=1/1\nfact=f0 0/1 x=1/1\n";
        assert!(parse_system(good).is_ok());
        for bad in [
            good.replace('\n', "\r\n"),
            good.replace("tekmerion-sparse-system/v1", "tekmerion-sparse-system/v2"),
            good.replace("claim=A-transpose-lambda-e", "claim=other"),
            good.replace("dims=1x1", "dims=1x2"),
            good.replace("x=1/1", "x=1/0"),
            good.replace("x=1/1", "x=0/1"),
            good.replace("x=1/1", "x=+1/1"),
            good.replace("fact=f0", "fact=f1"),
            good.replacen("fact=f0 0/1 x=1/1", "fact=f0 0/1 y=1/1 x=1/1", 1),
            good.trim_end_matches('\n').to_string(),
        ] {
            assert!(parse_system(&bad).is_err(), "accepted malformed: {bad:?}");
        }
        let good_c = "tekmerion-incremental-candidates/v1\nclaim=obstruction-directed-relationships\ncount=1\ncandidate=c0 cost=1 0/1 x=1/1\n";
        assert!(parse_candidates(good_c).is_ok());
        for bad in [
            good_c.replace("count=1", "count=2"),
            good_c.replace("cost=1", "cost=0"),
            good_c.replace("cost=1", "cost=01"),
            good_c.replace("cost=1", "cost=-1"),
            good_c.replace("candidate=c0", "candidate=c1"),
            good_c.replace("x=1/1", "x=1/0"),
            good_c.replace("cost=1 0/1", "cost=1  0/1"),
            good_c.replace("tekmerion-incremental-candidates/v1", "x"),
        ] {
            assert!(
                parse_candidates(&bad).is_err(),
                "accepted malformed: {bad:?}"
            );
        }
    }

    #[test]
    fn all_layouts_and_arena_match_baseline_on_small_system() {
        let text = "tekmerion-sparse-system/v1\nclaim=A-transpose-lambda-e\ndims=3x3\ntarget 0/1 a=1/1 b=2/1 c=3/1\nfact=f0 0/1 a=1/1 b=1/1\nfact=f1 0/1 b=1/1 c=1/1\nfact=f2 0/1 a=1/1 c=2/1\n";
        let system = parse_system(text).unwrap();
        let universe = Universe::build(&system, &[]);
        let compact = CompactUniverse::build(&universe);
        let json = verify_all(&universe, &compact).unwrap();
        assert!(json.contains("\"all_ok\":true"));
    }

    #[test]
    fn selftest_passes() {
        let json = run_selftest().unwrap();
        assert!(json.contains("\"ok\":true"));
        assert!(json.contains("i64::MAX + 1"));
        assert!(json.contains("i128::MAX + 1"));
    }
}

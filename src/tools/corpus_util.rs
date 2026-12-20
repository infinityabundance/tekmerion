//! Small shared helpers for the native development-corpus generators
//! (T11.131.6). **Not on the verdict path.**

use std::collections::BTreeMap;

const BASE: u64 = 1_000_000_000;

/// Minimal unsigned big integer in base 1e9, little-endian limbs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BigUint {
    limbs: Vec<u32>,
}

impl BigUint {
    pub fn zero() -> Self {
        BigUint { limbs: Vec::new() }
    }

    pub fn from_u64(value: u64) -> Self {
        let mut v = value;
        let mut limbs = Vec::new();
        while v > 0 {
            limbs.push((v % BASE) as u32);
            v /= BASE;
        }
        BigUint { limbs }
    }

    fn normalize(&mut self) {
        while self.limbs.last().copied() == Some(0) {
            self.limbs.pop();
        }
    }

    pub fn is_zero(&self) -> bool {
        self.limbs.is_empty()
    }

    pub fn mul_small(&mut self, factor: u64) {
        let mut carry = 0u64;
        for limb in &mut self.limbs {
            let value = *limb as u64 * factor + carry;
            *limb = (value % BASE) as u32;
            carry = value / BASE;
        }
        while carry > 0 {
            self.limbs.push((carry % BASE) as u32);
            carry /= BASE;
        }
        self.normalize();
    }

    pub fn from_pow2(exp: u32) -> Self {
        let mut value = BigUint::from_u64(1);
        for _ in 0..exp {
            value.mul_small(2);
        }
        value
    }

    pub fn sub_assign(&mut self, other: &BigUint) -> Result<(), String> {
        if self.limbs.len() < other.limbs.len() {
            return Err("negative big integer subtraction".to_string());
        }
        let mut borrow: i64 = 0;
        for i in 0..self.limbs.len() {
            let lhs = self.limbs[i] as i64;
            let rhs = other.limbs.get(i).copied().unwrap_or(0) as i64;
            let mut diff = lhs - rhs - borrow;
            if diff < 0 {
                diff += BASE as i64;
                borrow = 1;
            } else {
                borrow = 0;
            }
            self.limbs[i] = diff as u32;
        }
        if borrow != 0 {
            return Err("negative big integer subtraction".to_string());
        }
        self.normalize();
        Ok(())
    }

    pub fn to_decimal(&self) -> String {
        if self.limbs.is_empty() {
            return "0".to_string();
        }
        let mut out = self.limbs.last().unwrap().to_string();
        for limb in self.limbs.iter().rev().skip(1) {
            out.push_str(&format!("{limb:09}"));
        }
        out
    }
}

/// Decimal representation of `2^exp`.
pub fn power_of_two_decimal(exp: u32) -> String {
    BigUint::from_pow2(exp).to_decimal()
}

/// Decimal representation of `2^exp - c`.
pub fn power_of_two_minus_decimal(exp: u32, c: u64) -> String {
    let mut value = BigUint::from_pow2(exp);
    let sub = BigUint::from_u64(c);
    value.sub_assign(&sub).expect("2^exp >= c");
    value.to_decimal()
}

/// Multiplicative inverse of an odd `a` modulo 2^64.
pub fn mod_inverse_u64(a: u64) -> Result<u64, String> {
    if a % 2 == 0 {
        return Err("modulus must be odd".to_string());
    }
    let mut x: u64 = 1;
    for _ in 0..6 {
        x = x.wrapping_mul(2u64.wrapping_sub(a.wrapping_mul(x)));
    }
    if a.wrapping_mul(x) != 1 {
        return Err("modular inverse failed".to_string());
    }
    Ok(x)
}

pub fn histogram<I>(items: I) -> BTreeMap<String, i64>
where
    I: IntoIterator<Item = String>,
{
    let mut counts = BTreeMap::new();
    for item in items {
        *counts.entry(item).or_insert(0) += 1;
    }
    counts
}

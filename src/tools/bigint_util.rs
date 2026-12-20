//! Minimal arbitrary-precision unsigned integer helpers for the reserve
//! metadata/classification ports (T11.131.6b). **Not on the verdict path.**

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BigNat {
    /// Little-endian base-2^32 limbs, normalized (no trailing zero limbs).
    limbs: Vec<u32>,
}

impl BigNat {
    pub fn zero() -> Self {
        BigNat { limbs: Vec::new() }
    }

    pub fn one() -> Self {
        BigNat { limbs: vec![1] }
    }

    pub fn from_u64(mut value: u64) -> Self {
        let mut limbs = Vec::new();
        while value > 0 {
            limbs.push((value & 0xffff_ffff) as u32);
            value >>= 32;
        }
        BigNat { limbs }
    }

    fn normalize(&mut self) {
        while self.limbs.last().copied() == Some(0) {
            self.limbs.pop();
        }
    }

    pub fn is_zero(&self) -> bool {
        self.limbs.is_empty()
    }

    pub fn is_odd(&self) -> bool {
        self.limbs.first().map(|l| l & 1 == 1).unwrap_or(false)
    }

    pub fn is_power_of_two(&self) -> bool {
        let mut seen = false;
        for &limb in &self.limbs {
            if limb == 0 {
                continue;
            }
            if seen || (limb & (limb - 1)) != 0 {
                return false;
            }
            seen = true;
        }
        seen
    }

    pub fn bit_length(&self) -> u64 {
        match self.limbs.last() {
            Some(top) => (self.limbs.len() as u64 - 1) * 32 + (32 - top.leading_zeros() as u64),
            None => 0,
        }
    }

    pub fn from_decimal(text: &str) -> Result<BigNat, String> {
        if text.is_empty() || !text.chars().all(|c| c.is_ascii_digit()) {
            return Err(format!("invalid decimal integer: {text}"));
        }
        let mut value = BigNat::zero();
        for ch in text.chars() {
            let digit = (ch as u8 - b'0') as u32;
            value.mul_small(10);
            value.add_small(digit);
        }
        Ok(value)
    }

    fn mul_small(&mut self, factor: u32) {
        let mut carry = 0u64;
        for limb in &mut self.limbs {
            let value = *limb as u64 * factor as u64 + carry;
            *limb = (value & 0xffff_ffff) as u32;
            carry = value >> 32;
        }
        if carry > 0 {
            self.limbs.push(carry as u32);
        }
        self.normalize();
    }

    fn add_small(&mut self, addend: u32) {
        let mut carry = addend as u64;
        for limb in &mut self.limbs {
            let value = *limb as u64 + carry;
            *limb = (value & 0xffff_ffff) as u32;
            carry = value >> 32;
            if carry == 0 {
                break;
            }
        }
        if carry > 0 {
            self.limbs.push(carry as u32);
        }
    }

    pub fn div_rem_small(&self, divisor: u32) -> (BigNat, u32) {
        let mut quotient = vec![0u32; self.limbs.len()];
        let mut rem = 0u64;
        for index in (0..self.limbs.len()).rev() {
            let value = (rem << 32) | self.limbs[index] as u64;
            quotient[index] = (value / divisor as u64) as u32;
            rem = value % divisor as u64;
        }
        let mut q = BigNat { limbs: quotient };
        q.normalize();
        (q, rem as u32)
    }

    pub fn to_decimal(&self) -> String {
        if self.is_zero() {
            return "0".to_string();
        }
        let mut value = self.clone();
        let mut chunks: Vec<u32> = Vec::new();
        while !value.is_zero() {
            let (q, rem) = value.div_rem_small(1_000_000_000);
            chunks.push(rem);
            value = q;
        }
        let mut out = chunks.last().unwrap().to_string();
        for chunk in chunks.iter().rev().skip(1) {
            out.push_str(&format!("{chunk:09}"));
        }
        out
    }

    pub fn from_pow2(exp: u64) -> BigNat {
        let limb_index = (exp / 32) as usize;
        let bit = (exp % 32) as u32;
        let mut limbs = vec![0u32; limb_index + 1];
        limbs[limb_index] = 1u32 << bit;
        BigNat { limbs }
    }

    pub fn from_pow2_minus_one(exp: u64) -> BigNat {
        if exp == 0 {
            return BigNat::zero();
        }
        let full = (exp / 32) as usize;
        let rem = (exp % 32) as u32;
        let mut limbs = vec![u32::MAX; full];
        if rem > 0 {
            limbs.push((1u32 << rem) - 1);
        }
        BigNat { limbs }
    }

    pub fn cmp_val(&self, other: &BigNat) -> std::cmp::Ordering {
        if self.limbs.len() != other.limbs.len() {
            return self.limbs.len().cmp(&other.limbs.len());
        }
        for index in (0..self.limbs.len()).rev() {
            match self.limbs[index].cmp(&other.limbs[index]) {
                std::cmp::Ordering::Equal => {}
                order => return order,
            }
        }
        std::cmp::Ordering::Equal
    }

    pub fn sub_assign(&mut self, other: &BigNat) -> Result<(), String> {
        if self.cmp_val(other) == std::cmp::Ordering::Less {
            return Err("negative big integer subtraction".to_string());
        }
        let mut borrow = 0i64;
        for i in 0..self.limbs.len() {
            let rhs = other.limbs.get(i).copied().unwrap_or(0) as i64;
            let mut diff = self.limbs[i] as i64 - rhs - borrow;
            if diff < 0 {
                diff += 1i64 << 32;
                borrow = 1;
            } else {
                borrow = 0;
            }
            self.limbs[i] = diff as u32;
        }
        self.normalize();
        Ok(())
    }

    pub fn mul(&self, other: &BigNat) -> BigNat {
        if self.is_zero() || other.is_zero() {
            return BigNat::zero();
        }
        let mut limbs = vec![0u32; self.limbs.len() + other.limbs.len()];
        for (i, &a) in self.limbs.iter().enumerate() {
            let mut carry = 0u64;
            for (j, &b) in other.limbs.iter().enumerate() {
                let index = i + j;
                let value = limbs[index] as u64 + a as u64 * b as u64 + carry;
                limbs[index] = (value & 0xffff_ffff) as u32;
                carry = value >> 32;
            }
            let mut index = i + other.limbs.len();
            while carry > 0 {
                let value = limbs[index] as u64 + carry;
                limbs[index] = (value & 0xffff_ffff) as u32;
                carry = value >> 32;
                index += 1;
            }
        }
        let mut out = BigNat { limbs };
        out.normalize();
        out
    }

    fn shl1_add_bit(&mut self, bit: bool) {
        let mut carry = if bit { 1u32 } else { 0u32 };
        for limb in &mut self.limbs {
            let next = *limb >> 31;
            *limb = (*limb << 1) | carry;
            carry = next;
        }
        if carry != 0 {
            self.limbs.push(carry);
        }
    }

    pub fn rem(&self, modulus: &BigNat) -> Result<BigNat, String> {
        if modulus.is_zero() {
            return Err("division by zero".to_string());
        }
        if self.cmp_val(modulus) == std::cmp::Ordering::Less {
            return Ok(self.clone());
        }
        let bits = self.bit_length();
        let mut remainder = BigNat::zero();
        for bit_index in (0..bits).rev() {
            let limb = (bit_index / 32) as usize;
            let bit = (bit_index % 32) as u32;
            let set = (self.limbs[limb] >> bit) & 1 == 1;
            remainder.shl1_add_bit(set);
            if remainder.cmp_val(modulus) != std::cmp::Ordering::Less {
                remainder.sub_assign(modulus)?;
            }
        }
        Ok(remainder)
    }

    pub fn pow_mod_pow2(base: &BigNat, exp: u64, modulus: &BigNat) -> Result<BigNat, String> {
        let mut result = BigNat::one();
        let mut factor = base.rem(modulus)?;
        let mut e = exp;
        while e > 0 {
            if e & 1 == 1 {
                result = result.mul(&factor).rem(modulus)?;
            }
            e >>= 1;
            if e > 0 {
                factor = factor.mul(&factor).rem(modulus)?;
            }
        }
        Ok(result)
    }
}

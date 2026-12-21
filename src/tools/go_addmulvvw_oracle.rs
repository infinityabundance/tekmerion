//! Native port of `research/specs/go_addmulvvw_oracle.py` (T11.131.7i).
//!
//! Reference oracle for the Go addMulVVW carry-chain family. Exact integer
//! model of the four per-limb recurrences plus the deterministic exhaustive and
//! carry-boundary corpora. Includes a Python-compatible MT19937 so the seeded
//! random sweep reproduces the recorded Python output. **Not a proof and not
//! on the verdict path.**

use crate::tools::big_math::BigInt;

const SEED_DEFAULT: &str = "20261208";
const DEFAULT_TRIALS: i64 = 2000;
const RADICES: [u32; 4] = [8, 16, 32, 64];
const WIDTHS: [usize; 7] = [1, 2, 3, 4, 5, 8, 16];
const MASK64: u64 = u64::MAX;

const EXHAUSTIVE_GRID: [(u32, usize); 8] = [
    (1, 1),
    (1, 2),
    (1, 3),
    (2, 1),
    (2, 2),
    (3, 1),
    (3, 2),
    (4, 1),
];
const BOUNDARY_WIDTHS: [usize; 4] = [1, 2, 4, 16];
const LIMB_PATTERNS: [&str; 6] = [
    "zero",
    "max",
    "alt_lo_hi",
    "alt_hi_lo",
    "one_low",
    "one_high",
];

// ---------------------------------------------------------------------------
// Python-compatible Mersenne Twister (random.Random)
// ---------------------------------------------------------------------------

const MT_N: usize = 624;
const MT_M: usize = 397;

struct PyRandom {
    mt: [u32; MT_N],
    mti: usize,
}

impl PyRandom {
    fn from_seed(seed: &BigInt) -> Self {
        let mut state = [0u32; MT_N];
        let mut magnitude = seed.abs();
        let base = BigInt::from_u128(1u128 << 32);
        let mut key: Vec<u32> = Vec::new();
        if magnitude.is_zero() {
            key.push(0);
        } else {
            while !magnitude.is_zero() {
                let (quotient, remainder) = magnitude.div_rem_floor(&base);
                key.push(remainder.to_u64().unwrap_or(0) as u32);
                magnitude = quotient;
            }
        }
        // init_by_array(19650218)
        state[0] = 19650218u32;
        for i in 1..MT_N {
            state[i] = 1812433253u32
                .wrapping_mul(state[i - 1] ^ (state[i - 1] >> 30))
                .wrapping_add(i as u32);
        }
        let mut i = 1usize;
        let mut j = 0usize;
        let mut k = if MT_N > key.len() { MT_N } else { key.len() };
        while k > 0 {
            state[i] = (state[i] ^ ((state[i - 1] ^ (state[i - 1] >> 30)).wrapping_mul(1664525)))
                .wrapping_add(key[j])
                .wrapping_add(j as u32);
            i += 1;
            j += 1;
            if i >= MT_N {
                state[0] = state[MT_N - 1];
                i = 1;
            }
            if j >= key.len() {
                j = 0;
            }
            k -= 1;
        }
        let mut k = MT_N - 1;
        while k > 0 {
            state[i] = (state[i]
                ^ ((state[i - 1] ^ (state[i - 1] >> 30)).wrapping_mul(1566083941)))
            .wrapping_sub(i as u32);
            i += 1;
            if i >= MT_N {
                state[0] = state[MT_N - 1];
                i = 1;
            }
            k -= 1;
        }
        state[0] = 0x8000_0000;
        PyRandom {
            mt: state,
            mti: MT_N,
        }
    }

    fn next_u32(&mut self) -> u32 {
        if self.mti >= MT_N {
            const UPPER: u32 = 0x8000_0000;
            const LOWER: u32 = 0x7fff_ffff;
            const MATRIX_A: u32 = 0x9908_b0df;
            for kk in 0..MT_N {
                let y = (self.mt[kk] & UPPER) | (self.mt[(kk + 1) % MT_N] & LOWER);
                let mag = if y & 1 != 0 { MATRIX_A } else { 0 };
                self.mt[kk] = self.mt[(kk + MT_M) % MT_N] ^ (y >> 1) ^ mag;
            }
            self.mti = 0;
        }
        let mut y = self.mt[self.mti];
        self.mti += 1;
        y ^= y >> 11;
        y ^= (y << 7) & 0x9d2c_5680;
        y ^= (y << 15) & 0xefc6_0000;
        y ^= y >> 18;
        y
    }

    fn getrandbits(&mut self, k: u32) -> u128 {
        if k == 0 {
            return 0;
        }
        let words = ((k - 1) / 32 + 1) as usize;
        let mut result = 0u128;
        for i in 0..words {
            let mut word = self.next_u32() as u128;
            if i == words - 1 {
                let excess = (words as u32) * 32 - k;
                if excess > 0 {
                    word >>= excess;
                }
            }
            result |= word << (32 * i);
        }
        result
    }

    fn randbelow(&mut self, n: u128) -> u128 {
        if n == 0 {
            return 0;
        }
        let k = 128 - n.leading_zeros();
        loop {
            let r = self.getrandbits(k);
            if r < n {
                return r;
            }
        }
    }

    fn randrange(&mut self, bits: u32) -> u64 {
        let n = 1u128 << bits;
        self.randbelow(n) as u64
    }
}

// ---------------------------------------------------------------------------
// Per-limb recurrences and checks
// ---------------------------------------------------------------------------

fn radix_u128(bits: u32) -> u128 {
    1u128 << bits
}

fn validate_limbs(bits: u32, limbs: &[u64]) -> Result<(), String> {
    let b = radix_u128(bits);
    for &limb in limbs {
        if (limb as u128) >= b {
            return Err(format!("limb {limb} outside radix 2^{bits}"));
        }
    }
    Ok(())
}

fn validate_word(bits: u32, value: u64, name: &str) -> Result<(), String> {
    if (value as u128) >= radix_u128(bits) {
        return Err(format!("{name}={value} outside radix 2^{bits}"));
    }
    Ok(())
}

fn check_state_bound(t: u128, bits: u32) -> Result<(), String> {
    let b = radix_u128(bits);
    if let Some(bound) = b.checked_mul(b) {
        if t >= bound {
            return Err("carried state left [0, B*B)  (bound T)".to_string());
        }
    }
    Ok(())
}

pub fn addmulvvw(
    radix_bits: u32,
    n: usize,
    x_limbs: &[u64],
    y: u64,
    z_limbs: &[u64],
) -> Result<(Vec<u64>, u64), String> {
    if radix_bits == 0 || radix_bits > 64 {
        return Err(format!("unsupported radix bits {radix_bits}"));
    }
    if x_limbs.len() < n || z_limbs.len() < n {
        return Err("limb array shorter than n".to_string());
    }
    validate_limbs(radix_bits, &x_limbs[..n])?;
    validate_limbs(radix_bits, &z_limbs[..n])?;
    validate_word(radix_bits, y, "y")?;
    let b = radix_u128(radix_bits);
    let mut z = z_limbs[..n].to_vec();
    let mut carry = 0u128;
    for i in 0..n {
        let t = z[i] as u128 + (x_limbs[i] as u128) * (y as u128) + carry;
        check_state_bound(t, radix_bits)?;
        z[i] = (t % b) as u64;
        carry = t / b;
    }
    Ok((z, carry as u64))
}

pub fn addvv(radix_bits: u32, n: usize, x: &[u64], y: &[u64]) -> Result<(Vec<u64>, u64), String> {
    if radix_bits == 0 || radix_bits > 64 {
        return Err(format!("unsupported radix bits {radix_bits}"));
    }
    if x.len() < n || y.len() < n {
        return Err("limb array shorter than n".to_string());
    }
    validate_limbs(radix_bits, &x[..n])?;
    validate_limbs(radix_bits, &y[..n])?;
    let b = radix_u128(radix_bits);
    let mut z = vec![0u64; n];
    let mut carry = 0u128;
    for i in 0..n {
        let t = x[i] as u128 + y[i] as u128 + carry;
        check_state_bound(t, radix_bits)?;
        z[i] = (t % b) as u64;
        carry = t / b;
        if carry > 1 {
            return Err("addVV carry left {0, 1}".to_string());
        }
    }
    Ok((z, carry as u64))
}

pub fn muladdvww(
    radix_bits: u32,
    n: usize,
    x: &[u64],
    y: u64,
    r: u64,
) -> Result<(Vec<u64>, u64), String> {
    if radix_bits == 0 || radix_bits > 64 {
        return Err(format!("unsupported radix bits {radix_bits}"));
    }
    if x.len() < n {
        return Err("limb array shorter than n".to_string());
    }
    validate_limbs(radix_bits, &x[..n])?;
    validate_word(radix_bits, y, "y")?;
    validate_word(radix_bits, r, "r")?;
    let b = radix_u128(radix_bits);
    let mut z = vec![0u64; n];
    let mut carry = r as u128;
    for i in 0..n {
        let t = (x[i] as u128) * (y as u128) + carry;
        check_state_bound(t, radix_bits)?;
        z[i] = (t % b) as u64;
        carry = t / b;
    }
    Ok((z, carry as u64))
}

pub fn addmulvvww(
    radix_bits: u32,
    n: usize,
    x: &[u64],
    m: u64,
    y: &[u64],
    a: u64,
) -> Result<(Vec<u64>, u64), String> {
    if radix_bits == 0 || radix_bits > 64 {
        return Err(format!("unsupported radix bits {radix_bits}"));
    }
    if x.len() < n || y.len() < n {
        return Err("limb array shorter than n".to_string());
    }
    validate_limbs(radix_bits, &x[..n])?;
    validate_limbs(radix_bits, &y[..n])?;
    validate_word(radix_bits, m, "m")?;
    validate_word(radix_bits, a, "a")?;
    let b = radix_u128(radix_bits);
    let mut z = vec![0u64; n];
    let mut carry = a as u128;
    for i in 0..n {
        let t = x[i] as u128 + (m as u128) * (y[i] as u128) + carry;
        check_state_bound(t, radix_bits)?;
        z[i] = (t % b) as u64;
        carry = t / b;
    }
    Ok((z, carry as u64))
}

fn from_limbs(radix_bits: u32, limbs: &[u64]) -> BigInt {
    let mut value = BigInt::zero();
    for &limb in limbs.iter().rev() {
        value = value.shl(radix_bits as u64);
        value = value.add(&BigInt::from_u128(limb as u128));
    }
    value
}

fn radix_pow(radix_bits: u32, n: usize) -> BigInt {
    BigInt::from_u128(1).shl((radix_bits as u64) * (n as u64))
}

fn split_mod(value: &BigInt, modulus: &BigInt) -> (BigInt, BigInt) {
    value.div_rem_floor(modulus)
}

pub fn check_addmulvvw(
    radix_bits: u32,
    n: usize,
    x: &[u64],
    y: u64,
    z: &[u64],
) -> Result<(Vec<u64>, u64), String> {
    validate_limbs(radix_bits, x)?;
    validate_limbs(radix_bits, z)?;
    validate_word(radix_bits, y, "y")?;
    let (z2, c) = addmulvvw(radix_bits, n, x, y, z)?;
    let b = radix_u128(radix_bits);
    let modulus = radix_pow(radix_bits, n);
    let x_big = from_limbs(radix_bits, x);
    let z_big = from_limbs(radix_bits, z);
    let s = z_big.add(&x_big.mul(&BigInt::from_u128(y as u128)));
    let (quotient, remainder) = split_mod(&s, &modulus);
    let low = from_limbs(radix_bits, &z2);
    if low != remainder {
        return Err("low part mismatch".to_string());
    }
    if BigInt::from_u128(c as u128) != quotient {
        return Err("carry mismatch".to_string());
    }
    if c > y {
        return Err("carry bound c <= y violated (C)".to_string());
    }
    let mut carry = 0u128;
    for i in 0..n {
        let t = z[i] as u128 + (x[i] as u128) * (y as u128) + carry;
        check_state_bound(t, radix_bits)?;
        if b * (t / b) + (t % b) != t {
            return Err("(R) recurrence identity failed".to_string());
        }
        if z2[i] != (t % b) as u64 {
            return Err("low part mismatch".to_string());
        }
        carry = t / b;
    }
    let _ = n;
    Ok((z2, c))
}

pub fn check_addvv(
    radix_bits: u32,
    n: usize,
    x: &[u64],
    y: &[u64],
) -> Result<(Vec<u64>, u64), String> {
    validate_limbs(radix_bits, x)?;
    validate_limbs(radix_bits, y)?;
    let (z2, c) = addvv(radix_bits, n, x, y)?;
    let modulus = radix_pow(radix_bits, n);
    let s = from_limbs(radix_bits, x).add(&from_limbs(radix_bits, y));
    let (quotient, remainder) = split_mod(&s, &modulus);
    if from_limbs(radix_bits, &z2) != remainder {
        return Err("addVV low part mismatch".to_string());
    }
    if BigInt::from_u128(c as u128) != quotient {
        return Err("addVV carry mismatch".to_string());
    }
    if c > 1 {
        return Err("addVV carry bound c <= 1 violated".to_string());
    }
    Ok((z2, c))
}

pub fn check_muladdvww(
    radix_bits: u32,
    n: usize,
    x: &[u64],
    y: u64,
    r: u64,
) -> Result<(Vec<u64>, u64), String> {
    validate_limbs(radix_bits, x)?;
    validate_word(radix_bits, y, "y")?;
    validate_word(radix_bits, r, "r")?;
    let (z2, c) = muladdvww(radix_bits, n, x, y, r)?;
    let modulus = radix_pow(radix_bits, n);
    let s = from_limbs(radix_bits, x)
        .mul(&BigInt::from_u128(y as u128))
        .add(&BigInt::from_u128(r as u128));
    let (quotient, remainder) = split_mod(&s, &modulus);
    if from_limbs(radix_bits, &z2) != remainder {
        return Err("mulAddVWW low mismatch".to_string());
    }
    if BigInt::from_u128(c as u128) != quotient {
        return Err("mulAddVWW carry mismatch".to_string());
    }
    if c > y {
        return Err("mulAddVWW carry bound c <= y violated".to_string());
    }
    Ok((z2, c))
}

pub fn check_addmulvvww(
    radix_bits: u32,
    n: usize,
    x: &[u64],
    m: u64,
    y: &[u64],
    a: u64,
) -> Result<(Vec<u64>, u64), String> {
    validate_limbs(radix_bits, x)?;
    validate_limbs(radix_bits, y)?;
    validate_word(radix_bits, m, "m")?;
    validate_word(radix_bits, a, "a")?;
    let (z2, c) = addmulvvww(radix_bits, n, x, m, y, a)?;
    let modulus = radix_pow(radix_bits, n);
    let s = from_limbs(radix_bits, x)
        .add(&BigInt::from_u128(m as u128).mul(&from_limbs(radix_bits, y)))
        .add(&BigInt::from_u128(a as u128));
    let (quotient, remainder) = split_mod(&s, &modulus);
    if from_limbs(radix_bits, &z2) != remainder {
        return Err("addMulVVWW low mismatch".to_string());
    }
    if BigInt::from_u128(c as u128) != quotient {
        return Err("addMulVVWW carry mismatch".to_string());
    }
    let b = radix_u128(radix_bits);
    let c_max = ((m as u128) + 1).min(b - 1);
    if (c as u128) > c_max {
        return Err("addMulVVWW carry bound c <= min(m+1, B-1) violated".to_string());
    }
    if (c as u128) >= b {
        return Err("addMulVVWW carry left the radix".to_string());
    }
    Ok((z2, c))
}

fn rand_case(radix_bits: u32, n: usize, rng: &mut PyRandom) -> (Vec<u64>, u64, Vec<u64>) {
    let mut x = Vec::with_capacity(n);
    for _ in 0..n {
        x.push(rng.randrange(radix_bits));
    }
    let mut z = Vec::with_capacity(n);
    for _ in 0..n {
        z.push(rng.randrange(radix_bits));
    }
    let y = rng.randrange(radix_bits);
    (x, y, z)
}

fn limb_pattern(name: &str, n: usize, b: u128) -> Result<Vec<u64>, String> {
    let values: Vec<u128> = match name {
        "zero" => vec![0u128; n],
        "max" => vec![b - 1; n],
        "alt_lo_hi" => (0..n).map(|i| if i % 2 == 0 { 0 } else { b - 1 }).collect(),
        "alt_hi_lo" => (0..n).map(|i| if i % 2 == 0 { b - 1 } else { 0 }).collect(),
        "one_low" => {
            let mut v = vec![0u128; n];
            v[0] = 1;
            v
        }
        "one_high" => {
            let mut v = vec![0u128; n];
            v[n - 1] = 1;
            v
        }
        other => return Err(format!("unknown limb pattern {other}")),
    };
    Ok(values.into_iter().map(|v| v as u64).collect())
}

fn exhaustive_addmulvvw(bits: u32, n: usize) -> Result<u64, String> {
    let b = 1usize << bits;
    let mut count = 0u64;
    let mut x = vec![0u64; n];
    loop {
        for y in 0..b {
            let mut z = vec![0u64; n];
            loop {
                check_addmulvvw(bits, n, &x, y as u64, &z)?;
                count += 1;
                if !increment_digits(&mut z, b) {
                    break;
                }
            }
        }
        if !increment_digits(&mut x, b) {
            break;
        }
    }
    Ok(count)
}

fn exhaustive_addvv(bits: u32, n: usize) -> Result<u64, String> {
    let b = 1usize << bits;
    let mut count = 0u64;
    let mut x = vec![0u64; n];
    loop {
        let mut y = vec![0u64; n];
        loop {
            check_addvv(bits, n, &x, &y)?;
            count += 1;
            if !increment_digits(&mut y, b) {
                break;
            }
        }
        if !increment_digits(&mut x, b) {
            break;
        }
    }
    Ok(count)
}

fn exhaustive_muladdvww(bits: u32, n: usize) -> Result<u64, String> {
    let b = 1usize << bits;
    let mut count = 0u64;
    let mut x = vec![0u64; n];
    loop {
        for y in 0..b {
            for r in 0..b {
                check_muladdvww(bits, n, &x, y as u64, r as u64)?;
                count += 1;
            }
        }
        if !increment_digits(&mut x, b) {
            break;
        }
    }
    Ok(count)
}

fn exhaustive_addmulvvww(bits: u32, n: usize) -> Result<u64, String> {
    let b = 1usize << bits;
    let mut count = 0u64;
    let mut x = vec![0u64; n];
    loop {
        for m in 0..b {
            let mut y = vec![0u64; n];
            loop {
                for a in 0..b {
                    check_addmulvvww(bits, n, &x, m as u64, &y, a as u64)?;
                    count += 1;
                }
                if !increment_digits(&mut y, b) {
                    break;
                }
            }
        }
        if !increment_digits(&mut x, b) {
            break;
        }
    }
    Ok(count)
}

fn increment_digits(digits: &mut [u64], b: usize) -> bool {
    for digit in digits.iter_mut() {
        *digit += 1;
        if (*digit as usize) < b {
            return true;
        }
        *digit = 0;
    }
    false
}

fn boundary_corpus() -> Result<[u64; 4], String> {
    let b = 1u128 << 64;
    let mut counts = [0u64; 4];
    for n in BOUNDARY_WIDTHS {
        let mut pats: Vec<Vec<u64>> = Vec::new();
        for p in LIMB_PATTERNS {
            pats.push(limb_pattern(p, n, b)?);
        }
        for px in LIMB_PATTERNS {
            let pi = LIMB_PATTERNS.iter().position(|p| *p == px).unwrap();
            let x = pats[pi].clone();
            for y in [0u64, 1, (b - 2) as u64, (b - 1) as u64] {
                for pz in LIMB_PATTERNS {
                    let zi = LIMB_PATTERNS.iter().position(|p| *p == pz).unwrap();
                    check_addmulvvw(64, n, &x, y, &pats[zi])?;
                    counts[0] += 1;
                }
            }
            for py in LIMB_PATTERNS {
                let yi = LIMB_PATTERNS.iter().position(|p| *p == py).unwrap();
                check_addvv(64, n, &x, &pats[yi])?;
                counts[1] += 1;
            }
            for y in [0u64, 1, (b - 2) as u64, (b - 1) as u64] {
                for r in [0u64, 1, (b - 1) as u64] {
                    check_muladdvww(64, n, &x, y, r)?;
                    counts[2] += 1;
                }
            }
            for m in [0u64, 1, (b - 2) as u64, (b - 1) as u64] {
                for py in LIMB_PATTERNS {
                    let yi = LIMB_PATTERNS.iter().position(|p| *p == py).unwrap();
                    for a in [0u64, 1, (b - 1) as u64] {
                        check_addmulvvww(64, n, &x, m, &pats[yi], a)?;
                        counts[3] += 1;
                    }
                }
            }
        }
    }
    Ok(counts)
}

// ---------------------------------------------------------------------------
// Output formatting
// ---------------------------------------------------------------------------

fn py_list_hex(items: &[u64]) -> String {
    format!(
        "[{}]",
        items
            .iter()
            .map(|v| format!("'0x{:x}'", v))
            .collect::<Vec<_>>()
            .join(", ")
    )
}

fn py_bool(value: bool) -> &'static str {
    if value {
        "True"
    } else {
        "False"
    }
}

fn big_to_hex(value: &BigInt) -> String {
    if value.is_zero() {
        return "0x0".to_string();
    }
    let negative = value.is_negative();
    let mut current = value.abs();
    let base = BigInt::from_u128(16);
    let mut digits: Vec<char> = Vec::new();
    while !current.is_zero() {
        let (quotient, remainder) = current.div_rem_floor(&base);
        let digit = remainder.to_u64().unwrap_or(0) as u32;
        digits.push(std::char::from_digit(digit, 16).unwrap_or('0'));
        current = quotient;
    }
    digits.reverse();
    let body: String = digits.into_iter().collect();
    if negative {
        format!("-0x{body}")
    } else {
        format!("0x{body}")
    }
}

fn parse_seed(text: &str) -> Option<BigInt> {
    let cleaned = if text.contains('_') {
        if text.starts_with('_') || text.ends_with('_') || text.contains("__") {
            return None;
        }
        text.replace('_', "")
    } else {
        text.to_string()
    };
    BigInt::from_decimal(&cleaned)
}

fn usage() -> &'static str {
    "usage: go_addmulvvw_oracle.py [-h] [--seed SEED] [--trials TRIALS]"
}

fn help() {
    println!("{}", usage());
    println!();
    println!("Reference oracle for the Go addMulVVW carry-chain family.");
    println!();
    println!("options:");
    println!("  -h, --help            show this help message and exit");
    println!("  --seed SEED");
    println!("  --trials TRIALS       random cases per (radix, width) pair (default 2000)");
}

pub fn run_cli(argv: &[String]) -> i32 {
    let mut seed_text = SEED_DEFAULT.to_string();
    let mut trials: i64 = DEFAULT_TRIALS;
    let mut index = 0usize;
    while index < argv.len() {
        let arg = &argv[index];
        if arg == "-h" || arg == "--help" {
            help();
            return 0;
        }
        let (name, inline_value) = match arg.split_once('=') {
            Some((n, v)) => (n.to_string(), Some(v.to_string())),
            None => (arg.clone(), None),
        };
        match name.as_str() {
            "--seed" | "--trials" => {
                let value = match inline_value {
                    Some(v) => v,
                    None => {
                        index += 1;
                        if index >= argv.len() {
                            eprintln!("{}", usage());
                            eprintln!(
                                "go_addmulvvw_oracle.py: error: argument {name}: expected one argument"
                            );
                            return 2;
                        }
                        argv[index].clone()
                    }
                };
                if name == "--seed" {
                    if parse_seed(&value).is_none() {
                        eprintln!("{}", usage());
                        eprintln!(
                            "go_addmulvvw_oracle.py: error: argument --seed: invalid int value: '{value}'"
                        );
                        return 2;
                    }
                    seed_text = value;
                } else {
                    match value.parse::<i64>() {
                        Ok(v) => trials = v,
                        Err(_) => {
                            eprintln!("{}", usage());
                            eprintln!(
                                "go_addmulvvw_oracle.py: error: argument --trials: invalid int value: '{value}'"
                            );
                            return 2;
                        }
                    }
                }
            }
            _ => {
                eprintln!("{}", usage());
                eprintln!("go_addmulvvw_oracle.py: error: unrecognized arguments: {arg}");
                return 2;
            }
        }
        index += 1;
    }
    let seed = parse_seed(&seed_text).expect("validated seed");
    let mut rng = PyRandom::from_seed(&seed);
    let mut random_total: u64 = 0;

    // 1. Randomized cross-check of addMulVVW.
    let mut trials_done: u64 = 0;
    for bits in RADICES {
        for n in WIDTHS {
            for _ in 0..trials.max(0) {
                let (x, y, z) = rand_case(bits, n, &mut rng);
                if let Err(error) = check_addmulvvw(bits, n, &x, y, &z) {
                    eprintln!("AssertionError: {error}");
                    return 1;
                }
                trials_done += 1;
            }
        }
    }
    println!("random_trials_ok {trials_done}");
    random_total += trials_done;

    // 2. Small hand-auditable vector.
    let x = vec![0xFFFF_FFFF_FFFF_FFFFu64, 2u64];
    let y = 3u64;
    let z = vec![1u64, 0xFFFF_FFFF_FFFF_FFFEu64];
    let (z2, c) = match check_addmulvvw(64, 2, &x, y, &z) {
        Ok(v) => v,
        Err(error) => {
            eprintln!("AssertionError: {error}");
            return 1;
        }
    };
    println!("V_small_B=2^64 N=2");
    println!("  X = {}", py_list_hex(&x));
    println!("  y = 0x{:x}", y);
    println!("  Z = {}", py_list_hex(&z));
    println!("  Z' = {}", py_list_hex(&z2));
    println!("  c = 0x{:x}", c);

    // 3. 1024-bit structured case.
    let n = 16usize;
    let x = vec![MASK64; n];
    let y = MASK64;
    let z: Vec<u64> = (0..n)
        .map(|i| 0x0123_4567_89AB_CDEFu64.wrapping_mul((i + 1) as u64))
        .collect();
    let (z2, c) = match check_addmulvvw(64, n, &x, y, &z) {
        Ok(v) => v,
        Err(error) => {
            eprintln!("AssertionError: {error}");
            return 1;
        }
    };
    println!("V_1024_structured N=16");
    println!("  X = {}", py_list_hex(&x));
    println!("  y = 0x{:x}", y);
    println!("  Z = {}", py_list_hex(&z));
    println!("  Z' = {}", py_list_hex(&z2));
    println!("  c = 0x{:x}", c);
    let sum = from_limbs(64, &z).add(&from_limbs(64, &x).mul(&BigInt::from_u128(y as u128)));
    println!("  Z+X*y = {}", big_to_hex(&sum));

    // 4. 1024-bit deterministic pseudo-random case (continues the seed stream).
    let mut x = Vec::with_capacity(n);
    for _ in 0..n {
        x.push(rng.randrange(64));
    }
    let y = rng.randrange(64);
    let mut z = Vec::with_capacity(n);
    for _ in 0..n {
        z.push(rng.randrange(64));
    }
    let (z2, c) = match check_addmulvvw(64, n, &x, y, &z) {
        Ok(v) => v,
        Err(error) => {
            eprintln!("AssertionError: {error}");
            return 1;
        }
    };
    println!("V_1024_random N=16 seed={}", seed);
    println!("  X = {}", py_list_hex(&x));
    println!("  y = 0x{:x}", y);
    println!("  Z = {}", py_list_hex(&z));
    println!("  Z' = {}", py_list_hex(&z2));
    println!("  c = 0x{:x}", c);

    // 5. Edge vectors for the addMulVVW carry bound (C).
    let n = 4usize;
    let max = MASK64;
    let edge: [(&str, Vec<u64>, u64, Vec<u64>); 5] = [
        ("all_zero", vec![0; n], 0, vec![0; n]),
        ("x_max_y_max_z_max", vec![max; n], max, vec![max; n]),
        ("x_max_y_max_z_zero", vec![max; n], max, vec![0; n]),
        ("y_zero", vec![max; n], 0, vec![max; n]),
        ("y_one_z_max", vec![max; n], 1, vec![max; n]),
    ];
    for (name, x, y, z) in edge.iter() {
        let (_, c) = match check_addmulvvw(64, n, x, *y, z) {
            Ok(v) => v,
            Err(error) => {
                eprintln!("AssertionError: {error}");
                return 1;
            }
        };
        println!(
            "EDGE {} c = 0x{:x} bound c<=y: {}",
            name,
            c,
            py_bool(c <= *y)
        );
    }

    // 6. addVV.
    let mut trials_done: u64 = 0;
    for bits in RADICES {
        for n in WIDTHS {
            for _ in 0..trials.max(0) {
                let (x, _, y) = rand_case(bits, n, &mut rng);
                if let Err(error) = check_addvv(bits, n, &x, &y) {
                    eprintln!("AssertionError: {error}");
                    return 1;
                }
                trials_done += 1;
            }
        }
    }
    println!("addVV_random_trials_ok {trials_done}");
    random_total += trials_done;
    let x = vec![MASK64; 4];
    let y = vec![MASK64; 4];
    let (z2, c) = match check_addvv(64, 4, &x, &y) {
        Ok(v) => v,
        Err(error) => {
            eprintln!("AssertionError: {error}");
            return 1;
        }
    };
    println!("V_addVV_max N=4");
    println!("  Z' = {}", py_list_hex(&z2));
    println!("  c = 0x{:x}", c);

    // 7. mulAddVWW.
    let mut trials_done: u64 = 0;
    for bits in RADICES {
        for n in WIDTHS {
            for _ in 0..trials.max(0) {
                let (x, y, _) = rand_case(bits, n, &mut rng);
                let r = rng.randrange(bits);
                if let Err(error) = check_muladdvww(bits, n, &x, y, r) {
                    eprintln!("AssertionError: {error}");
                    return 1;
                }
                trials_done += 1;
            }
        }
    }
    println!("mulAddVWW_random_trials_ok {trials_done}");
    random_total += trials_done;
    let (z2, c) = match check_muladdvww(64, 4, &[MASK64; 4], MASK64, MASK64) {
        Ok(v) => v,
        Err(error) => {
            eprintln!("AssertionError: {error}");
            return 1;
        }
    };
    println!("V_mulAddVWW_max N=4");
    println!("  Z' = {}", py_list_hex(&z2));
    println!("  c = 0x{:x}", c);

    // 8. addMulVVWW.
    let mut trials_done: u64 = 0;
    for bits in RADICES {
        for n in WIDTHS {
            for _ in 0..trials.max(0) {
                let (x, m, y) = rand_case(bits, n, &mut rng);
                let a = rng.randrange(bits);
                if let Err(error) = check_addmulvvww(bits, n, &x, m, &y, a) {
                    eprintln!("AssertionError: {error}");
                    return 1;
                }
                trials_done += 1;
            }
        }
    }
    println!("addMulVVWW_random_trials_ok {trials_done}");
    random_total += trials_done;
    let (z2, c) = match check_addmulvvww(64, 4, &[MASK64; 4], MASK64, &[MASK64; 4], MASK64) {
        Ok(v) => v,
        Err(error) => {
            eprintln!("AssertionError: {error}");
            return 1;
        }
    };
    println!("V_addMulVVWW_max N=4");
    println!("  Z' = {}", py_list_hex(&z2));
    println!("  c = 0x{:x}", c);

    // 9. Exhaustive small-radix sweep.
    let mut ex = [0u64; 4];
    for (bits, n) in EXHAUSTIVE_GRID {
        ex[0] += match exhaustive_addmulvvw(bits, n) {
            Ok(v) => v,
            Err(error) => {
                eprintln!("AssertionError: {error}");
                return 1;
            }
        };
        ex[1] += match exhaustive_addvv(bits, n) {
            Ok(v) => v,
            Err(error) => {
                eprintln!("AssertionError: {error}");
                return 1;
            }
        };
        ex[2] += match exhaustive_muladdvww(bits, n) {
            Ok(v) => v,
            Err(error) => {
                eprintln!("AssertionError: {error}");
                return 1;
            }
        };
        ex[3] += match exhaustive_addmulvvww(bits, n) {
            Ok(v) => v,
            Err(error) => {
                eprintln!("AssertionError: {error}");
                return 1;
            }
        };
    }
    let names = ["addmulvvw", "addvv", "muladdvww", "addmulvvww"];
    for (idx, name) in names.iter().enumerate() {
        println!("exhaustive_trials_ok {} {}", name, ex[idx]);
    }
    let ex_total: u64 = ex.iter().sum();
    println!("exhaustive_trials_ok_total {ex_total}");

    // 10. Constructed carry-boundary corpus at radix 2^64.
    let bc = match boundary_corpus() {
        Ok(v) => v,
        Err(error) => {
            eprintln!("AssertionError: {error}");
            return 1;
        }
    };
    for (idx, name) in names.iter().enumerate() {
        println!("boundary_trials_ok {} {}", name, bc[idx]);
    }
    let bc_total: u64 = bc.iter().sum();
    println!("boundary_trials_ok_total {bc_total}");

    // 11. Capacity witnesses.
    println!("AWW_bound_witnesses B=2^64 N=4");
    let bb = 1u128 << 64;
    for m in [0u128, 1, bb - 2, bb - 1] {
        let (_, c) = match check_addmulvvww(64, 4, &[MASK64; 4], m as u64, &[MASK64; 4], MASK64) {
            Ok(v) => v,
            Err(error) => {
                eprintln!("AssertionError: {error}");
                return 1;
            }
        };
        let c_max = (m + 1).min(bb - 1);
        println!(
            "  m = 0x{:x} c = 0x{:x} c_max = min(m+1,B-1) = 0x{:x} attains m+1: {}",
            m,
            c,
            c_max,
            py_bool((c as u128) == m + 1)
        );
    }

    println!("aggregate_trials_ok {}", random_total + ex_total + bc_total);
    println!("OK");
    0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn python_rng_matches_recorded_prefix() {
        let seed = BigInt::from_i64(20261208);
        let mut rng = PyRandom::from_seed(&seed);
        let mut vals = Vec::new();
        for _ in 0..8 {
            vals.push(rng.randrange(8));
        }
        assert_eq!(vals, vec![85, 16, 186, 162, 60, 229, 119, 135]);
        let mut rng = PyRandom::from_seed(&seed);
        assert_eq!(rng.getrandbits(65), 0x1_2aca_e79f_82d3_099f);
    }

    #[test]
    fn small_addmulvvw_vector() {
        let (z, c) = check_addmulvvw(
            64,
            2,
            &[0xFFFF_FFFF_FFFF_FFFF, 2],
            3,
            &[1, 0xFFFF_FFFF_FFFF_FFFE],
        )
        .unwrap();
        assert_eq!(z, vec![0xFFFF_FFFF_FFFF_FFFE, 6]);
        assert_eq!(c, 1);
    }
}

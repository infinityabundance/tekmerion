//! Native port of the T11.126.11 receipt measurement helpers
//! `check53leaves.py` and `dfs53.py` (T11.131.7i).
//!
//! Loads a dump file into the same exact-rational row/bound model as the
//! prototype, reproduces propagation (`prop`), sparse unit elimination
//! (`unit_elim`), sparse RREF (`rref_sparse`) and the exact simplex
//! feasibility check (`lp_feasible`), and runs the leaf check / bounded DFS.
//! The scratch Python `sim51.py`/`lp.py` dependencies are replaced by native
//! Rust code. **Not on the verdict path.** No Python runtime, no writes.

use std::cmp::Ordering;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::fs;
use std::path::Path;
use std::time::Instant;

use crate::tools::big_math::BigInt;
use crate::tools::gov_util::py_repr;
use crate::tools::measurement_util::py_float_repr;
use crate::tools::py_json;

const DEFAULT_CHECK_DUMP: &str = ".bench/t11_126_11/run7_dump.txt";
const DEFAULT_DFS_DUMP: &str = ".bench/t11_126_11/run11_dump.txt";

// ---------------------------------------------------------------------------
// Exact rational with Python-Fraction-style cross cancellation
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Frac {
    num: BigInt,
    den: BigInt,
}

impl Frac {
    pub(crate) fn zero() -> Frac {
        Frac {
            num: BigInt::zero(),
            den: BigInt::one(),
        }
    }

    pub(crate) fn one() -> Frac {
        Frac {
            num: BigInt::one(),
            den: BigInt::one(),
        }
    }

    pub(crate) fn from_i64(value: i64) -> Frac {
        Frac {
            num: BigInt::from_i64(value),
            den: BigInt::one(),
        }
    }

    pub(crate) fn from_int(value: &BigInt) -> Frac {
        Frac {
            num: value.clone(),
            den: BigInt::one(),
        }
    }

    pub(crate) fn new(mut num: BigInt, mut den: BigInt) -> Frac {
        assert!(!den.is_zero(), "rational with zero denominator");
        if den.sign() < 0 {
            num = num.neg();
            den = den.neg();
        }
        if num.is_zero() {
            return Frac::zero();
        }
        if den.to_i64() == Some(1) {
            return Frac { num, den };
        }
        let gcd = num.abs().gcd_value(&den);
        if gcd.to_i64() != Some(1) {
            num = num.div_rem_floor(&gcd).0;
            den = den.div_rem_floor(&gcd).0;
        }
        Frac { num, den }
    }

    pub(crate) fn numerator(&self) -> &BigInt {
        &self.num
    }

    pub(crate) fn denominator(&self) -> &BigInt {
        &self.den
    }

    pub(crate) fn is_zero(&self) -> bool {
        self.num.is_zero()
    }

    pub(crate) fn is_negative(&self) -> bool {
        self.num.sign() < 0
    }

    pub(crate) fn neg(&self) -> Frac {
        Frac {
            num: self.num.neg(),
            den: self.den.clone(),
        }
    }

    fn den_is_one(&self) -> bool {
        self.den.to_i64() == Some(1)
    }

    fn add_signed(&self, other: &Frac, subtract: bool) -> Frac {
        if self.num.is_zero() {
            return if subtract { other.neg() } else { other.clone() };
        }
        if other.num.is_zero() {
            return self.clone();
        }
        let self_int = self.den_is_one();
        let other_int = other.den_is_one();
        if self_int && other_int {
            let num = if subtract {
                self.num.sub(&other.num)
            } else {
                self.num.add(&other.num)
            };
            return Frac::from_int(&num);
        }
        if other_int {
            let scaled = other.num.mul(&self.den);
            let num = if subtract {
                self.num.sub(&scaled)
            } else {
                self.num.add(&scaled)
            };
            if num.is_zero() {
                return Frac::zero();
            }
            return Frac {
                num,
                den: self.den.clone(),
            };
        }
        if self_int {
            let scaled = self.num.mul(&other.den);
            let num = if subtract {
                scaled.sub(&other.num)
            } else {
                scaled.add(&other.num)
            };
            if num.is_zero() {
                return Frac::zero();
            }
            return Frac {
                num,
                den: other.den.clone(),
            };
        }
        let g = self.den.gcd_value(&other.den);
        if g.to_i64() == Some(1) {
            let left = self.num.mul(&other.den);
            let right = other.num.mul(&self.den);
            let num = if subtract {
                left.sub(&right)
            } else {
                left.add(&right)
            };
            if num.is_zero() {
                return Frac::zero();
            }
            return Frac {
                num,
                den: self.den.mul(&other.den),
            };
        }
        let db_g = other.den.div_rem_floor(&g).0;
        let da_g = self.den.div_rem_floor(&g).0;
        let left = self.num.mul(&db_g);
        let right = other.num.mul(&da_g);
        let t = if subtract {
            left.sub(&right)
        } else {
            left.add(&right)
        };
        if t.is_zero() {
            return Frac::zero();
        }
        let g2 = t.abs().gcd_value(&g);
        if g2.to_i64() == Some(1) {
            Frac {
                num: t,
                den: da_g.mul(&other.den),
            }
        } else {
            let t_red = t.div_rem_floor(&g2).0;
            let db_g2 = other.den.div_rem_floor(&g2).0;
            Frac {
                num: t_red,
                den: da_g.mul(&db_g2),
            }
        }
    }

    pub(crate) fn add(&self, other: &Frac) -> Frac {
        self.add_signed(other, false)
    }

    pub(crate) fn sub(&self, other: &Frac) -> Frac {
        self.add_signed(other, true)
    }

    pub(crate) fn mul(&self, other: &Frac) -> Frac {
        if self.num.is_zero() || other.num.is_zero() {
            return Frac::zero();
        }
        if self.den_is_one() && other.den_is_one() {
            return Frac::from_int(&self.num.mul(&other.num));
        }
        if other.den_is_one() {
            if other.num.to_i64() == Some(1) {
                return self.clone();
            }
            if other.num.to_i64() == Some(-1) {
                return self.neg();
            }
            let g = other.num.abs().gcd_value(&self.den);
            if g.to_i64() == Some(1) {
                return Frac {
                    num: self.num.mul(&other.num),
                    den: self.den.clone(),
                };
            }
            return Frac {
                num: self.num.mul(&other.num.div_rem_floor(&g).0),
                den: self.den.div_rem_floor(&g).0,
            };
        }
        if self.den_is_one() {
            if self.num.to_i64() == Some(1) {
                return other.clone();
            }
            if self.num.to_i64() == Some(-1) {
                return other.neg();
            }
            let g = self.num.abs().gcd_value(&other.den);
            if g.to_i64() == Some(1) {
                return Frac {
                    num: self.num.mul(&other.num),
                    den: other.den.clone(),
                };
            }
            return Frac {
                num: self.num.div_rem_floor(&g).0.mul(&other.num),
                den: other.den.div_rem_floor(&g).0,
            };
        }
        let g1 = self.num.abs().gcd_value(&other.den);
        let g2 = other.num.abs().gcd_value(&self.den);
        let n1 = if g1.to_i64() == Some(1) {
            self.num.clone()
        } else {
            self.num.div_rem_floor(&g1).0
        };
        let d2 = if g1.to_i64() == Some(1) {
            other.den.clone()
        } else {
            other.den.div_rem_floor(&g1).0
        };
        let n2 = if g2.to_i64() == Some(1) {
            other.num.clone()
        } else {
            other.num.div_rem_floor(&g2).0
        };
        let d1 = if g2.to_i64() == Some(1) {
            self.den.clone()
        } else {
            self.den.div_rem_floor(&g2).0
        };
        Frac {
            num: n1.mul(&n2),
            den: d1.mul(&d2),
        }
    }

    pub(crate) fn div(&self, other: &Frac) -> Frac {
        assert!(!other.num.is_zero(), "division by zero rational");
        if self.num.is_zero() {
            return Frac::zero();
        }
        if other.den_is_one() {
            if other.num.to_i64() == Some(1) {
                return self.clone();
            }
            if other.num.to_i64() == Some(-1) {
                return self.neg();
            }
        }
        let g1 = self.num.abs().gcd_value(&other.num.abs());
        let g2 = other.den.gcd_value(&self.den);
        let n1 = if g1.to_i64() == Some(1) {
            self.num.clone()
        } else {
            self.num.div_rem_floor(&g1).0
        };
        let n2 = if g1.to_i64() == Some(1) {
            other.num.clone()
        } else {
            other.num.div_rem_floor(&g1).0
        };
        let d_left = if g2.to_i64() == Some(1) {
            other.den.clone()
        } else {
            other.den.div_rem_floor(&g2).0
        };
        let d_right = if g2.to_i64() == Some(1) {
            self.den.clone()
        } else {
            self.den.div_rem_floor(&g2).0
        };
        let num = n1.mul(&d_left);
        let den = d_right.mul(&n2);
        if den.sign() < 0 {
            Frac {
                num: num.neg(),
                den: den.neg(),
            }
        } else {
            Frac { num, den }
        }
    }
}

impl Ord for Frac {
    fn cmp(&self, other: &Self) -> Ordering {
        let sa = self.num.sign();
        let sb = other.num.sign();
        if sa != sb {
            return sa.cmp(&sb);
        }
        if sa == 0 {
            return Ordering::Equal;
        }
        self.num.mul(&other.den).cmp(&other.num.mul(&self.den))
    }
}

impl PartialOrd for Frac {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl std::fmt::Display for Frac {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        if self.den.to_i64() == Some(1) {
            write!(f, "{}", self.num)
        } else {
            write!(f, "{}/{}", self.num, self.den)
        }
    }
}

pub(crate) type BigRat = Frac;

// ---------------------------------------------------------------------------
// Rational helpers
// ---------------------------------------------------------------------------

fn rat_zero() -> BigRat {
    BigRat::zero()
}

fn rat_one() -> BigRat {
    BigRat::one()
}

fn rat_minus_one() -> BigRat {
    BigRat::from_i64(-1)
}

fn rat_int(value: i64) -> BigRat {
    BigRat::from_i64(value)
}

fn rat_big(value: &BigInt) -> BigRat {
    BigRat::from_int(value)
}

fn rat_is_zero(value: &BigRat) -> bool {
    value.is_zero()
}

fn rat_is_positive(value: &BigRat) -> bool {
    !value.is_zero() && !value.is_negative()
}

fn rat_is_integer(value: &BigRat) -> bool {
    value.denominator().to_i64() == Some(1)
}

fn rat_is_unit(value: &BigRat) -> bool {
    value == &rat_one() || value == &rat_minus_one()
}

fn rat_abs(value: &BigRat) -> BigRat {
    if value.is_negative() {
        value.neg()
    } else {
        value.clone()
    }
}

fn rat_floor(value: &BigRat) -> BigRat {
    let (quotient, _) = value.numerator().div_rem_floor(value.denominator());
    rat_big(&quotient)
}

fn rat_ceil(value: &BigRat) -> BigRat {
    let (quotient, remainder) = value.numerator().div_rem_floor(value.denominator());
    if remainder.is_zero() {
        rat_big(&quotient)
    } else {
        rat_big(&quotient.add(&BigInt::one()))
    }
}

fn rat_trunc_big(value: &BigRat) -> BigInt {
    let (mut quotient, remainder) = value.numerator().div_rem_floor(value.denominator());
    if !remainder.is_zero() && value.is_negative() {
        quotient = quotient.add(&BigInt::one());
    }
    quotient
}

fn rat_eq_int(value: &BigRat, other: i64) -> bool {
    value == &rat_int(other)
}

fn pow10(exponent: usize) -> BigInt {
    BigInt::from_i64(10).pow_u64(exponent as u64)
}

fn parse_int_decimal(text: &str) -> Option<BigInt> {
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

fn parse_decimal_fraction(text: &str) -> Result<BigRat, String> {
    let trimmed = text.trim();
    let (negative, rest) = if let Some(rest) = trimmed.strip_prefix('-') {
        (true, rest)
    } else if let Some(rest) = trimmed.strip_prefix('+') {
        (false, rest)
    } else {
        (false, trimmed)
    };
    let (mantissa, exponent) = match rest.find(['e', 'E']) {
        Some(pos) => {
            let exp = rest[pos + 1..]
                .parse::<i64>()
                .map_err(|_| format!("invalid fraction {text:?}"))?;
            (&rest[..pos], exp)
        }
        None => (rest, 0i64),
    };
    let mut digits = String::new();
    let mut frac_digits = 0i64;
    let mut seen_dot = false;
    for ch in mantissa.chars() {
        if ch == '.' {
            if seen_dot {
                return Err(format!("invalid fraction {text:?}"));
            }
            seen_dot = true;
        } else if ch.is_ascii_digit() {
            digits.push(ch);
            if seen_dot {
                frac_digits += 1;
            }
        } else if ch == '_' {
            continue;
        } else {
            return Err(format!("invalid fraction {text:?}"));
        }
    }
    if digits.is_empty() {
        return Err(format!("invalid fraction {text:?}"));
    }
    let mut numerator =
        parse_int_decimal(&digits).ok_or_else(|| format!("invalid fraction {text:?}"))?;
    let scale_exp = frac_digits - exponent;
    let denominator;
    if scale_exp >= 0 {
        denominator = pow10(scale_exp as usize);
    } else {
        numerator = numerator.mul(&pow10((-scale_exp) as usize));
        denominator = BigInt::one();
    }
    if negative {
        numerator = numerator.neg();
    }
    Ok(BigRat::new(numerator, denominator))
}

fn parse_fraction(text: &str) -> Result<BigRat, String> {
    let trimmed = text.trim();
    if let Some((a, b)) = trimmed.split_once('/') {
        let numerator = parse_int_decimal(a).ok_or_else(|| format!("invalid fraction {text:?}"))?;
        let denominator =
            parse_int_decimal(b).ok_or_else(|| format!("invalid fraction {text:?}"))?;
        if denominator.is_zero() {
            return Err(format!("zero denominator in fraction {text:?}"));
        }
        return Ok(BigRat::new(numerator, denominator));
    }
    if trimmed.contains('.') || trimmed.contains('e') || trimmed.contains('E') {
        return parse_decimal_fraction(trimmed);
    }
    let numerator =
        parse_int_decimal(trimmed).ok_or_else(|| format!("invalid fraction {text:?}"))?;
    Ok(BigRat::from_int(&numerator))
}

fn parse_py_float_fraction(text: &str) -> Result<BigRat, String> {
    let value = text
        .trim()
        .parse::<f64>()
        .map_err(|_| format!("invalid float {text:?}"))?;
    if !value.is_finite() {
        return Err(format!("non-finite float {text:?}"));
    }
    let bits = value.to_bits();
    let negative = (bits >> 63) != 0;
    let exponent_bits = ((bits >> 52) & 0x7ff) as i64;
    let fraction = bits & ((1u64 << 52) - 1);
    let (mantissa, exponent) = if exponent_bits == 0 {
        (fraction, -1074i64)
    } else {
        (fraction | (1u64 << 52), exponent_bits - 1075)
    };
    if mantissa == 0 {
        return Ok(rat_zero());
    }
    let numerator = BigInt::from_u128(mantissa as u128);
    let raw = if exponent >= 0 {
        BigRat::new(numerator.shl(exponent as u64), BigInt::one())
    } else {
        BigRat::new(numerator, BigInt::one().shl((-exponent) as u64))
    };
    Ok(if negative { raw.neg() } else { raw })
}

// ---------------------------------------------------------------------------
// Ordered term maps / rows / bounds
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, Default)]
pub(crate) struct Terms {
    pub(crate) items: Vec<(i64, BigRat)>,
}

impl Terms {
    pub(crate) fn new() -> Terms {
        Terms { items: Vec::new() }
    }

    pub(crate) fn from_one(key: i64, value: BigRat) -> Terms {
        Terms {
            items: vec![(key, value)],
        }
    }

    pub(crate) fn get(&self, key: i64) -> Option<&BigRat> {
        self.items.iter().find(|(k, _)| *k == key).map(|(_, v)| v)
    }

    /// Python `d[key] = value` (keeps position for existing keys).
    pub(crate) fn set_raw(&mut self, key: i64, value: BigRat) {
        if let Some((_, slot)) = self.items.iter_mut().find(|(k, _)| *k == key) {
            *slot = value;
        } else {
            self.items.push((key, value));
        }
    }

    pub(crate) fn remove(&mut self, key: i64) -> Option<BigRat> {
        if let Some(pos) = self.items.iter().position(|(k, _)| *k == key) {
            Some(self.items.remove(pos).1)
        } else {
            None
        }
    }

    pub(crate) fn len(&self) -> usize {
        self.items.len()
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    pub(crate) fn iter(&self) -> impl Iterator<Item = &(i64, BigRat)> {
        self.items.iter()
    }

    pub(crate) fn eq_content(&self, other: &Terms) -> bool {
        if self.items.len() != other.items.len() {
            return false;
        }
        self.items
            .iter()
            .all(|(k, v)| other.get(*k).map(|ov| ov == v).unwrap_or(false))
    }
}

pub(crate) type Row = (Terms, BigRat);

#[derive(Clone, Debug, Default)]
pub(crate) struct Bound {
    pub(crate) lo: Option<BigRat>,
    pub(crate) hi: Option<BigRat>,
}

#[derive(Clone, Debug, Default)]
pub(crate) struct BoundsMap {
    pub(crate) order: Vec<i64>,
    index: HashMap<i64, usize>,
    pub(crate) data: Vec<Bound>,
}

impl BoundsMap {
    fn ensure(&mut self, atom: i64) -> usize {
        if let Some(idx) = self.index.get(&atom) {
            return *idx;
        }
        let idx = self.order.len();
        self.order.push(atom);
        self.index.insert(atom, idx);
        self.data.push(Bound::default());
        idx
    }

    pub(crate) fn get(&self, atom: i64) -> Option<&Bound> {
        self.index.get(&atom).map(|idx| &self.data[*idx])
    }

    fn get_slot(&self, atom: i64, slot: usize) -> Option<&BigRat> {
        let bound = self.get(atom)?;
        if slot == 0 {
            bound.lo.as_ref()
        } else {
            bound.hi.as_ref()
        }
    }

    fn set_slot(&mut self, atom: i64, slot: usize, value: BigRat) {
        let idx = self.ensure(atom);
        if slot == 0 {
            self.data[idx].lo = Some(value);
        } else {
            self.data[idx].hi = Some(value);
        }
    }

    fn set_both(&mut self, atom: i64, value: BigRat) {
        let idx = self.ensure(atom);
        self.data[idx].lo = Some(value.clone());
        self.data[idx].hi = Some(value);
    }

    pub(crate) fn sorted_keys(&self) -> Vec<i64> {
        let mut keys = self.order.clone();
        keys.sort_unstable();
        keys
    }
}

#[derive(Clone, Debug, Default)]
struct Pins {
    items: Vec<(i64, BigInt)>,
}

impl Pins {
    fn new() -> Pins {
        Pins { items: Vec::new() }
    }

    fn set(&mut self, key: i64, value: BigInt) {
        if let Some((_, slot)) = self.items.iter_mut().find(|(k, _)| *k == key) {
            *slot = value;
        } else {
            self.items.push((key, value));
        }
    }

    fn contains(&self, key: i64) -> bool {
        self.items.iter().any(|(k, _)| *k == key)
    }

    fn iter(&self) -> impl Iterator<Item = &(i64, BigInt)> {
        self.items.iter()
    }

    fn repr(&self) -> String {
        format!(
            "{{{}}}",
            self.items
                .iter()
                .map(|(k, v)| format!("{k}: {v}"))
                .collect::<Vec<_>>()
                .join(", ")
        )
    }
}

// ---------------------------------------------------------------------------
// Dump parser
// ---------------------------------------------------------------------------

struct Dump {
    atoms: HashMap<i64, String>,
    rows: Vec<Row>,
    bounds: BoundsMap,
    forced0: Vec<(i64, BigRat)>,
    split0: Vec<i64>,
    residual: Option<Row>,
    free_set: BTreeSet<i64>,
    target: Row,
    ia: i64,
    limbs: Vec<Option<i64>>,
    p_mod: BigInt,
}

pub(crate) struct ParsedDump {
    pub(crate) atoms: HashMap<i64, String>,
    name2: HashMap<String, i64>,
    pub(crate) rows: Vec<Row>,
    pub(crate) bounds: BoundsMap,
    pub(crate) forced0: Vec<(i64, BigRat)>,
    pub(crate) split0: Vec<i64>,
    pub(crate) residual: Option<Row>,
    pub(crate) header: BTreeMap<String, String>,
    pub(crate) bad: Vec<i64>,
    pub(crate) bound_lines: usize,
}

pub(crate) fn parse_dump_text(text: &str) -> Result<ParsedDump, String> {
    let mut atoms: HashMap<i64, String> = HashMap::new();
    let mut atom_order: Vec<i64> = Vec::new();
    let mut rows: Vec<Row> = Vec::new();
    let mut bounds = BoundsMap::default();
    let mut forced0: Vec<(i64, BigRat)> = Vec::new();
    let mut split0: Vec<i64> = Vec::new();
    let mut residual: Option<Row> = None;
    let mut header: BTreeMap<String, String> = BTreeMap::new();
    let mut bad: Vec<i64> = Vec::new();
    let mut bound_lines: usize = 0;

    for line in crate::tools::gov_util::splitlines_py(text) {
        if line.starts_with("n_atoms=") {
            for token in line.split_whitespace() {
                if let Some((key, value)) = token.split_once('=') {
                    header.insert(key.to_string(), value.to_string());
                }
            }
        } else if let Some(rest) = line.strip_prefix("atom ") {
            let digits_end = rest
                .find(|ch: char| !ch.is_ascii_digit())
                .ok_or_else(|| format!("malformed atom line {line:?}"))?;
            if digits_end == 0 {
                return Err(format!("malformed atom line {line:?}"));
            }
            let id: i64 = rest[..digits_end]
                .parse()
                .map_err(|_| format!("malformed atom line {line:?}"))?;
            if rest.as_bytes().get(digits_end) != Some(&b' ') {
                return Err(format!("malformed atom line {line:?}"));
            }
            let name = rest[digits_end + 1..].to_string();
            if atoms.insert(id, name).is_none() {
                atom_order.push(id);
            }
        } else if let Some(rest) = line.strip_prefix("row ") {
            let digits_end = rest
                .find(|ch: char| !ch.is_ascii_digit())
                .ok_or_else(|| format!("malformed row line {line:?}"))?;
            if digits_end == 0 || !rest[digits_end..].starts_with(" c=") {
                return Err(format!("malformed row line {line:?}"));
            }
            let after_c = &rest[digits_end + 3..];
            let c_end = after_c.find(char::is_whitespace).unwrap_or(after_c.len());
            if c_end == 0 {
                return Err(format!("malformed row line {line:?}"));
            }
            let c = parse_fraction(&after_c[..c_end])?;
            let mut terms = Terms::new();
            for token in after_c[c_end..].split_whitespace() {
                let mut parts = token.split(':');
                let a_part = parts
                    .next()
                    .ok_or_else(|| format!("malformed row term {token:?}"))?;
                let k_part = parts
                    .next()
                    .ok_or_else(|| format!("malformed row term {token:?}"))?;
                if parts.next().is_some() {
                    return Err(format!("malformed row term {token:?}"));
                }
                let atom: i64 = a_part
                    .parse()
                    .map_err(|_| format!("malformed row atom {a_part:?}"))?;
                let coefficient = parse_fraction(k_part)?;
                terms.set_raw(atom, coefficient);
            }
            rows.push((terms, c));
        } else if let Some(rest) = line.strip_prefix("bound ") {
            bound_lines += 1;
            let tokens: Vec<&str> = rest.split_whitespace().collect();
            if tokens.len() != 3 {
                return Err(format!("malformed bound line {line:?}"));
            }
            let j: i64 = tokens[0]
                .parse()
                .map_err(|_| format!("malformed bound index {line:?}"))?;
            let atom: i64 = tokens[1]
                .parse()
                .map_err(|_| format!("malformed bound atom {line:?}"))?;
            let value = parse_fraction(tokens[2])?;
            bounds.set_slot(atom, j.rem_euclid(2) as usize, value);
        } else if let Some(rest) = line.strip_prefix("forced ") {
            let tokens: Vec<&str> = rest.split_whitespace().collect();
            if tokens.len() < 2 {
                return Err(format!("malformed forced line {line:?}"));
            }
            let atom: i64 = tokens[0]
                .parse()
                .map_err(|_| format!("malformed forced atom {line:?}"))?;
            let value = if tokens[1].contains('.') {
                parse_py_float_fraction(tokens[1])?
            } else {
                parse_fraction(tokens[1])?
            };
            forced0.push((atom, value));
        } else if let Some(rest) = line.strip_prefix("split ") {
            let token = rest
                .split_whitespace()
                .next()
                .ok_or_else(|| format!("malformed split line {line:?}"))?;
            let atom: i64 = token
                .parse()
                .map_err(|_| format!("malformed split atom {line:?}"))?;
            split0.push(atom);
        } else if let Some(rest) = line.strip_prefix("bad ") {
            let token = rest
                .split_whitespace()
                .next()
                .ok_or_else(|| format!("malformed bad line {line:?}"))?;
            let atom: i64 = token
                .parse()
                .map_err(|_| format!("malformed bad atom {line:?}"))?;
            bad.push(atom);
        } else if let Some(rest) = line.strip_prefix("residual ") {
            let rest = rest
                .strip_prefix("c=")
                .ok_or_else(|| format!("malformed residual line {line:?}"))?;
            let c_end = rest.find(char::is_whitespace).unwrap_or(rest.len());
            if c_end == 0 {
                return Err(format!("malformed residual line {line:?}"));
            }
            let c = parse_fraction(&rest[..c_end])?;
            let mut terms = Terms::new();
            for token in rest[c_end..].split_whitespace() {
                let mut parts = token.split(':');
                let a_part = parts
                    .next()
                    .ok_or_else(|| format!("malformed residual term {token:?}"))?;
                let k_part = parts
                    .next()
                    .ok_or_else(|| format!("malformed residual term {token:?}"))?;
                if parts.next().is_some() {
                    return Err(format!("malformed residual term {token:?}"));
                }
                let atom: i64 = a_part
                    .parse()
                    .map_err(|_| format!("malformed residual atom {a_part:?}"))?;
                let coefficient = parse_fraction(k_part)?;
                terms.set_raw(atom, coefficient);
            }
            residual = Some((terms, c));
        }
    }

    let mut name2 = HashMap::new();
    for id in &atom_order {
        if let Some(name) = atoms.get(id) {
            name2.insert(name.clone(), *id);
        }
    }
    Ok(ParsedDump {
        atoms,
        name2,
        rows,
        bounds,
        forced0,
        split0,
        residual,
        header,
        bad,
        bound_lines,
    })
}

fn load_dump(path: &Path) -> Result<Dump, String> {
    if let Some(reason) = py_json::guard_path_reason(path) {
        return Err(format!(
            "refusing forbidden path {} ({reason})",
            path.display()
        ));
    }
    let text = fs::read_to_string(path)
        .map_err(|error| format!("cannot read {}: {error}", path.display()))?;
    let parsed = parse_dump_text(&text)?;
    let ia = *parsed
        .name2
        .get("&a")
        .ok_or_else(|| "dump has no atom named '&a'".to_string())?;
    let limbs: Vec<Option<i64>> = [190i64, 192, 195, 196, 197, 198]
        .iter()
        .map(|s| parsed.name2.get(&format!("&(val sum_s{s})")).copied())
        .collect();

    let mut free_set: BTreeSet<i64> = BTreeSet::new();
    for (terms, _) in &parsed.rows {
        if terms.get(ia).is_some() {
            for (atom, _) in terms.iter() {
                if *atom != ia {
                    free_set.insert(*atom);
                }
            }
        }
    }

    let mut target_terms = Terms::new();
    let rnum = BigInt::from_u128(1)
        .shl(128)
        .add(&BigInt::from_u128(1).shl(96))
        .sub(&BigInt::from_u128(1).shl(32))
        .add(&BigInt::from_u128(1));
    target_terms.set_raw(ia, rat_big(&rnum));
    let b_limb = BigInt::from_u128(1).shl(64);
    for (i, atom) in limbs.iter().enumerate() {
        if let Some(atom) = atom {
            let power = b_limb.pow_u64(i as u64);
            let current = target_terms.get(*atom).cloned().unwrap_or_else(rat_zero);
            target_terms.set_raw(*atom, current.sub(&rat_big(&power)));
        }
    }
    let target = (target_terms, rat_zero());

    let p_mod = BigInt::from_u128(1)
        .shl(384)
        .sub(&BigInt::from_u128(1).shl(128))
        .sub(&BigInt::from_u128(1).shl(96))
        .add(&BigInt::from_u128(1).shl(32))
        .sub(&BigInt::from_u128(1));

    Ok(Dump {
        atoms: parsed.atoms,
        rows: parsed.rows,
        bounds: parsed.bounds,
        forced0: parsed.forced0,
        split0: parsed.split0,
        residual: parsed.residual,
        free_set,
        target,
        ia,
        limbs,
        p_mod,
    })
}

// ---------------------------------------------------------------------------
// Propagation, unit elimination, RREF
// ---------------------------------------------------------------------------

fn add_scaled(
    target: &mut Terms,
    target_const: &mut BigRat,
    rest: &Terms,
    rest_const: &BigRat,
    factor: &BigRat,
) {
    if factor.is_zero() {
        return;
    }
    for (key, value) in rest.iter() {
        let scaled = factor.mul(value);
        let new_value = match target.get(*key) {
            Some(old) => old.add(&scaled),
            None => scaled,
        };
        if new_value.is_zero() {
            target.remove(*key);
        } else {
            target.set_raw(*key, new_value);
        }
    }
    *target_const = target_const.add(&factor.mul(rest_const));
}

fn prop(rows: &[Row], bounds: &BoundsMap, pins: &Pins) -> Option<BoundsMap> {
    let mut bd = bounds.clone();
    for (atom, value) in pins.iter() {
        bd.set_both(*atom, rat_big(value));
    }
    let mut changed = true;
    let mut rounds = 0;
    while changed && rounds < 100 {
        rounds += 1;
        changed = false;
        for (xs, c) in rows.iter() {
            for (x, kx) in xs.iter() {
                if rat_is_zero(kx) {
                    continue;
                }
                let mut lsum = c.clone();
                let mut usum = c.clone();
                let mut okl = true;
                let mut oku = true;
                for (a, ka) in xs.iter() {
                    if a == x || rat_is_zero(ka) {
                        continue;
                    }
                    let (lo, hi) = match bd.get(*a) {
                        Some(b) => (b.lo.as_ref(), b.hi.as_ref()),
                        None => (None, None),
                    };
                    if rat_is_positive(ka) {
                        match lo {
                            Some(v) => lsum = lsum.add(&ka.mul(v)),
                            None => okl = false,
                        }
                        match hi {
                            Some(v) => usum = usum.add(&ka.mul(v)),
                            None => oku = false,
                        }
                    } else {
                        match hi {
                            Some(v) => lsum = lsum.add(&ka.mul(v)),
                            None => okl = false,
                        }
                        match lo {
                            Some(v) => usum = usum.add(&ka.mul(v)),
                            None => oku = false,
                        }
                    }
                }
                if okl && oku {
                    let b1 = lsum.neg().div(kx);
                    let b2 = usum.neg().div(kx);
                    let (min_b, max_b) = if b1 <= b2 { (&b1, &b2) } else { (&b2, &b1) };
                    let lo_v = rat_ceil(min_b);
                    let hi_v = rat_floor(max_b);
                    bd.ensure(*x);
                    let update_lo = match bd.get_slot(*x, 0) {
                        None => true,
                        Some(current) => lo_v > *current,
                    };
                    if update_lo {
                        bd.set_slot(*x, 0, lo_v);
                        changed = true;
                    }
                    let update_hi = match bd.get_slot(*x, 1) {
                        None => true,
                        Some(current) => hi_v < *current,
                    };
                    if update_hi {
                        bd.set_slot(*x, 1, hi_v);
                        changed = true;
                    }
                    if let (Some(lo), Some(hi)) = (bd.get_slot(*x, 0), bd.get_slot(*x, 1)) {
                        if hi < lo {
                            return None;
                        }
                    }
                }
            }
        }
    }
    Some(bd)
}

pub(crate) fn unit_elim(target: &Row, rows_in: &[Row], free: &HashSet<i64>) -> (Row, usize, usize) {
    let mut cur = target.clone();
    let mut rs: Vec<Row> = rows_in.to_vec();
    let mut pivots: Vec<i64> = Vec::new();
    let mut pivot_set: HashSet<i64> = HashSet::new();
    let mut changed = true;
    let mut steps = 0usize;
    while changed {
        steps += 1;
        if steps > 2000 {
            println!("unit_elim too many");
            break;
        }
        changed = false;
        let mut found: Option<(usize, i64)> = None;
        for (ri, row) in rs.iter().enumerate() {
            let d = &row.0;
            let cands: Vec<i64> = d
                .iter()
                .filter(|(a, k)| rat_is_unit(k) && !pivot_set.contains(a) && !free.contains(a))
                .map(|(a, _)| *a)
                .collect();
            if cands.is_empty() {
                continue;
            }
            let mut pick: Option<i64> = None;
            for a in &cands {
                if let Some(value) = cur.0.get(*a) {
                    if !value.is_zero() {
                        pick = Some(*a);
                        break;
                    }
                }
            }
            if pick.is_none() {
                'candidates: for a in &cands {
                    for (r2, other) in rs.iter().enumerate() {
                        if r2 == ri {
                            continue;
                        }
                        if let Some(value) = other.0.get(*a) {
                            if !value.is_zero() {
                                pick = Some(*a);
                                break 'candidates;
                            }
                        }
                    }
                }
            }
            if pick.is_none() {
                pick = Some(cands[0]);
            }
            found = Some((ri, pick.unwrap()));
            break;
        }
        if let Some((rindex, atom)) = found {
            let (d, c) = rs[rindex].clone();
            let Some(sign) = d.get(atom).cloned() else {
                break;
            };
            let mut rest = d.clone();
            rest.remove(atom);
            let expr_sign = sign.neg();
            if let Some(ka) = cur.0.get(atom).cloned() {
                if !ka.is_zero() {
                    cur.0.remove(atom);
                    let factor = ka.mul(&expr_sign);
                    add_scaled(&mut cur.0, &mut cur.1, &rest, &c, &factor);
                }
            }
            let mut new_rows: Vec<Row> = Vec::with_capacity(rs.len().saturating_sub(1));
            for (rj, rowj) in rs.iter().enumerate() {
                if rj == rindex {
                    continue;
                }
                let ka = rowj.0.get(atom).cloned().unwrap_or_else(rat_zero);
                if ka.is_zero() {
                    new_rows.push(rowj.clone());
                } else {
                    let mut dj = rowj.0.clone();
                    dj.remove(atom);
                    let mut cj = rowj.1.clone();
                    let factor = ka.mul(&expr_sign);
                    add_scaled(&mut dj, &mut cj, &rest, &c, &factor);
                    new_rows.push((dj, cj));
                }
            }
            rs = new_rows;
            pivots.push(atom);
            pivot_set.insert(atom);
            changed = true;
        }
    }
    (cur, pivots.len(), rs.len())
}

#[derive(Default)]
struct Basis {
    order: Vec<i64>,
    index: HashMap<i64, usize>,
    entries: Vec<(Terms, BigRat)>,
}

impl Basis {
    fn insert(&mut self, key: i64, terms: Terms, constant: BigRat) {
        if let Some(idx) = self.index.get(&key) {
            self.entries[*idx] = (terms, constant);
        } else {
            let idx = self.order.len();
            self.order.push(key);
            self.index.insert(key, idx);
            self.entries.push((terms, constant));
        }
    }

    fn get(&self, key: i64) -> Option<&(Terms, BigRat)> {
        self.index.get(&key).map(|idx| &self.entries[*idx])
    }

    fn contains(&self, key: i64) -> bool {
        self.index.contains_key(&key)
    }
}

fn rref_expand(
    x: i64,
    basis: &Basis,
    memo: &mut HashMap<i64, (Terms, BigRat)>,
) -> Result<(Terms, BigRat), String> {
    if let Some(value) = memo.get(&x) {
        return Ok(value.clone());
    }
    let Some((d, c)) = basis.get(x).cloned() else {
        return Ok((Terms::from_one(x, rat_one()), rat_zero()));
    };
    let mut acc = Terms::new();
    let mut constant = c.neg();
    for (k, v) in d.iter() {
        let (fk, ck) = rref_expand(*k, basis, memo)?;
        let neg_v = v.neg();
        for (a, av) in fk.iter() {
            let term = neg_v.mul(av);
            let new_value = match acc.get(*a) {
                Some(old) => old.add(&term),
                None => term,
            };
            if new_value.is_zero() {
                acc.remove(*a);
            } else {
                acc.set_raw(*a, new_value);
            }
        }
        constant = constant.add(&neg_v.mul(&ck));
    }
    memo.insert(x, (acc.clone(), constant.clone()));
    Ok((acc, constant))
}

fn rref_sparse(
    n: usize,
    rows: &[Row],
) -> Result<Option<(Vec<i64>, HashMap<i64, (Terms, BigRat)>)>, String> {
    let mut basis = Basis::default();
    for (d0, c0) in rows.iter() {
        let mut d = d0.clone();
        let mut c = c0.clone();
        loop {
            let mut found: Option<i64> = None;
            let mut best = 0usize;
            for (col, _) in d.iter() {
                if let Some(idx) = basis.index.get(col) {
                    let size = basis.entries[*idx].0.len();
                    if found.is_none() || size < best {
                        best = size;
                        found = Some(*col);
                    }
                }
            }
            let Some(pivot_col) = found else {
                break;
            };
            let (bd, bc) = basis.get(pivot_col).unwrap().clone();
            let coef = d.remove(pivot_col).unwrap_or_else(rat_zero);
            for (k, v) in bd.iter() {
                let subtracted = coef.mul(v);
                let new_value = match d.get(*k) {
                    Some(old) => old.sub(&subtracted),
                    None => subtracted.neg(),
                };
                if new_value.is_zero() {
                    d.remove(*k);
                } else {
                    d.set_raw(*k, new_value);
                }
            }
            c = c.sub(&coef.mul(&bc));
        }
        if d.is_empty() {
            if !c.is_zero() {
                return Ok(None);
            }
            continue;
        }
        let mut unit_cols: Vec<i64> = d
            .iter()
            .filter(|(_, v)| rat_is_unit(v))
            .map(|(k, _)| *k)
            .collect();
        let p = if !unit_cols.is_empty() {
            unit_cols.sort_unstable();
            unit_cols[0]
        } else {
            let mut best_col: Option<i64> = None;
            let mut best_abs: Option<BigRat> = None;
            for (k, v) in d.iter() {
                let abs = rat_abs(v);
                let better = match &best_abs {
                    None => true,
                    Some(current) => abs < *current,
                };
                if better {
                    best_abs = Some(abs);
                    best_col = Some(*k);
                }
            }
            best_col.ok_or_else(|| "empty row in RREF".to_string())?
        };
        let coef = d.get(p).cloned().unwrap_or_else(rat_one);
        let mut nd = Terms::new();
        for (k, v) in d.iter() {
            if *k != p {
                nd.set_raw(*k, v.div(&coef));
            }
        }
        c = c.div(&coef);
        basis.insert(p, nd, c);
    }

    let mut free: Vec<i64> = Vec::new();
    for atom in 0..(n as i64) {
        if !basis.contains(atom) {
            free.push(atom);
        }
    }
    let mut memo: HashMap<i64, (Terms, BigRat)> = HashMap::new();
    for p in basis.order.clone() {
        if !memo.contains_key(&p) {
            rref_expand(p, &basis, &mut memo)?;
        }
    }
    Ok(Some((free, memo)))
}

// ---------------------------------------------------------------------------
// Exact simplex feasibility (lp.py port)
// ---------------------------------------------------------------------------

pub(crate) fn lp_feasible(
    matrix: &[Vec<BigRat>],
    rhs: &[BigRat],
    ncols: usize,
    max_iter: usize,
) -> Result<Option<Vec<BigRat>>, String> {
    let m = matrix.len();
    if rhs.len() != m {
        return Err("mismatch".to_string());
    }
    if m == 0 {
        return Ok(Some(vec![rat_zero(); ncols]));
    }
    let total = ncols + m;
    let mut tab: Vec<Vec<BigRat>> = Vec::with_capacity(m);
    for i in 0..m {
        let mut row = vec![rat_zero(); total + 1];
        let neg = rhs[i].is_negative();
        for j in 0..ncols {
            let v = &matrix[i][j];
            row[j] = if neg { v.neg() } else { v.clone() };
        }
        row[ncols + i] = rat_one();
        row[total] = if neg { rhs[i].neg() } else { rhs[i].clone() };
        tab.push(row);
    }
    let mut basis: Vec<usize> = (0..m).map(|i| ncols + i).collect();
    let mut obj = vec![rat_zero(); total];
    for j in 0..ncols {
        let mut sum = rat_zero();
        for i in 0..m {
            sum = sum.add(&tab[i][j]);
        }
        obj[j] = sum.neg();
    }
    let mut iterations = 0usize;
    loop {
        let mut enter: Option<usize> = None;
        for j in 0..total {
            if obj[j].is_negative() {
                enter = Some(j);
                break;
            }
        }
        let Some(e) = enter else {
            break;
        };
        iterations += 1;
        if iterations > max_iter {
            return Err("iter budget".to_string());
        }
        let mut leave: Option<usize> = None;
        let mut best = rat_zero();
        for i in 0..m {
            let c = &tab[i][e];
            if rat_is_positive(c) {
                let theta = tab[i][total].div(c);
                let better = match leave {
                    None => true,
                    Some(l) => theta < best || (theta == best && basis[i] < basis[l]),
                };
                if better {
                    best = theta;
                    leave = Some(i);
                }
            }
        }
        let Some(l) = leave else {
            return Err("ratio failure".to_string());
        };
        let piv = tab[l][e].clone();
        let nonzero: Vec<usize> = (0..=total).filter(|q| !tab[l][*q].is_zero()).collect();
        if piv != rat_one() {
            for &q in &nonzero {
                tab[l][q] = tab[l][q].div(&piv);
            }
        }
        let rowl = tab[l].clone();
        let one = rat_one();
        let minus_one = rat_minus_one();
        for i in 0..m {
            if i == l {
                continue;
            }
            let fac = tab[i][e].clone();
            if fac.is_zero() {
                continue;
            }
            if fac == one {
                for &q in &nonzero {
                    tab[i][q] = tab[i][q].sub(&rowl[q]);
                }
            } else if fac == minus_one {
                for &q in &nonzero {
                    tab[i][q] = tab[i][q].add(&rowl[q]);
                }
            } else {
                for &q in &nonzero {
                    let product = fac.mul(&rowl[q]);
                    tab[i][q] = tab[i][q].sub(&product);
                }
            }
        }
        let fac = obj[e].clone();
        if !fac.is_zero() {
            if fac == one {
                for &q in &nonzero {
                    if q < total {
                        obj[q] = obj[q].sub(&rowl[q]);
                    }
                }
            } else if fac == minus_one {
                for &q in &nonzero {
                    if q < total {
                        obj[q] = obj[q].add(&rowl[q]);
                    }
                }
            } else {
                for &q in &nonzero {
                    if q < total {
                        let product = fac.mul(&rowl[q]);
                        obj[q] = obj[q].sub(&product);
                    }
                }
            }
        }
        basis[l] = e;
    }
    let mut value = rat_zero();
    for i in 0..m {
        if basis[i] >= ncols {
            value = value.add(&tab[i][total]);
        }
    }
    if !value.is_zero() {
        return Ok(None);
    }
    let mut z = vec![rat_zero(); ncols];
    for i in 0..m {
        if basis[i] < ncols {
            z[basis[i]] = tab[i][total].clone();
        }
    }
    if z.iter().any(|v| v.is_negative()) {
        return Err("negative entry".to_string());
    }
    for i in 0..m {
        let mut sum = rat_zero();
        for j in 0..ncols {
            sum = sum.add(&matrix[i][j].mul(&z[j]));
        }
        if sum != rhs[i] {
            return Err("replay mismatch".to_string());
        }
    }
    Ok(Some(z))
}

// ---------------------------------------------------------------------------
// Shared state helpers
// ---------------------------------------------------------------------------

fn dump_initial_lines(dump: &Dump) {
    let ia_repr = dump.ia.to_string();
    let limbs_repr = format!(
        "[{}]",
        dump.limbs
            .iter()
            .map(|v| v
                .map(|x| x.to_string())
                .unwrap_or_else(|| "None".to_string()))
            .collect::<Vec<_>>()
            .join(", ")
    );
    let limb_names_repr = format!(
        "[{}]",
        dump.limbs
            .iter()
            .map(|v| match v.and_then(|x| dump.atoms.get(&x)) {
                Some(name) => py_repr(name),
                None => "None".to_string(),
            })
            .collect::<Vec<_>>()
            .join(", ")
    );
    println!("ia {} limbs {} {}", ia_repr, limbs_repr, limb_names_repr);
    let ia_rows = dump
        .rows
        .iter()
        .filter(|(terms, _)| terms.get(dump.ia).is_some())
        .count();
    println!("ia rows {}", ia_rows);
    let free_repr = format!(
        "[{}]",
        dump.free_set
            .iter()
            .map(|atom| format!(
                "({}, {})",
                atom,
                dump.atoms
                    .get(atom)
                    .map(|name| py_repr(name))
                    .unwrap_or_else(|| "None".to_string())
            ))
            .collect::<Vec<_>>()
            .join(", ")
    );
    println!("free_set {} {}", dump.free_set.len(), free_repr);

    let forced_atoms: HashSet<i64> = dump.forced0.iter().map(|(a, _)| *a).collect();
    let free_for_res: HashSet<i64> = dump
        .free_set
        .iter()
        .copied()
        .filter(|a| !forced_atoms.contains(a))
        .collect();
    let (cur, _, _) = unit_elim(&dump.target, &dump.rows, &free_for_res);
    match &dump.residual {
        Some((dump_terms, dump_const)) => {
            println!(
                "reconstructed residual vs dump: {} {} terms {}",
                py_bool(cur.0.eq_content(dump_terms)),
                py_bool(&cur.1 == dump_const),
                cur.0.len()
            );
        }
        None => {
            println!(
                "reconstructed residual vs dump: None None terms {}",
                cur.0.len()
            );
        }
    }
}

fn py_bool(value: bool) -> &'static str {
    if value {
        "True"
    } else {
        "False"
    }
}

fn seen_from_rows(rows: &[Row]) -> BTreeSet<(i64, BigInt)> {
    let mut seen: BTreeSet<(i64, BigInt)> = BTreeSet::new();
    for (terms, c) in rows.iter() {
        if terms.len() == 1 {
            let (atom, coeff) = &terms.items[0];
            if coeff == &rat_one() && rat_is_integer(c) {
                let neg_c = rat_trunc_big(&c.neg());
                seen.insert((*atom, neg_c));
            }
        }
    }
    seen
}

fn append_fixed_rows(rs: &mut Vec<Row>, bounds: &BoundsMap, seen: &mut BTreeSet<(i64, BigInt)>) {
    for atom in bounds.sorted_keys() {
        let bound = match bounds.get(atom) {
            Some(b) => b,
            None => continue,
        };
        if let (Some(lo), Some(hi)) = (&bound.lo, &bound.hi) {
            if lo == hi {
                let value = rat_trunc_big(lo);
                if !seen.contains(&(atom, value.clone())) {
                    rs.push((Terms::from_one(atom, rat_one()), rat_big(&value.neg())));
                    seen.insert((atom, value));
                }
            }
        }
    }
}

fn bad_terms(cur_terms: &Terms, p_mod: &BigInt, pins: &Pins) -> Vec<(i64, BigRat)> {
    cur_terms
        .iter()
        .filter(|(atom, coeff)| {
            rat_is_integer(coeff)
                && coeff.numerator().floor_mod(p_mod).cmp(&BigInt::zero()) != Ordering::Equal
                && !pins.contains(*atom)
        })
        .map(|(atom, coeff)| (*atom, coeff.clone()))
        .collect()
}

fn const_bad(cur_const: &BigRat, p_mod: &BigInt) -> bool {
    rat_is_integer(cur_const)
        && cur_const.numerator().floor_mod(p_mod).cmp(&BigInt::zero()) != Ordering::Equal
}

fn split_bits(dump: &Dump, bad: &[(i64, BigRat)]) -> Vec<i64> {
    bad.iter()
        .filter(|(atom, _)| {
            dump.bounds
                .get(*atom)
                .map(|b| {
                    b.lo.as_ref().map(|v| rat_eq_int(v, 0)).unwrap_or(false)
                        && b.hi.as_ref().map(|v| rat_eq_int(v, 1)).unwrap_or(false)
                })
                .unwrap_or(false)
        })
        .map(|(atom, _)| *atom)
        .collect()
}

fn fixed_inputs(dump: &Dump, bounds: &BoundsMap) -> HashSet<i64> {
    dump.free_set
        .iter()
        .copied()
        .filter(|atom| match bounds.get(*atom) {
            Some(b) => match (&b.lo, &b.hi) {
                (Some(lo), Some(hi)) => lo == hi,
                _ => false,
            },
            None => false,
        })
        .collect()
}

// ---------------------------------------------------------------------------
// check53leaves
// ---------------------------------------------------------------------------

#[derive(Clone)]
struct Leaf {
    kind: &'static str,
    pins: Pins,
    depth: i64,
}

fn leaf_repr(leaf: &Leaf) -> String {
    format!(
        "({}, {}, {})",
        py_repr(leaf.kind),
        leaf.pins.repr(),
        leaf.depth
    )
}

fn leaves_repr(leaves: &[Leaf]) -> String {
    format!(
        "[{}]",
        leaves.iter().map(leaf_repr).collect::<Vec<_>>().join(", ")
    )
}

fn build_leaf(dump: &Dump, extra: &[Row], pins: &Pins) -> Option<(Vec<Row>, BoundsMap)> {
    let mut rs = dump.rows.clone();
    rs.extend_from_slice(extra);
    let bounds = prop(&rs, &dump.bounds, pins)?;
    let mut seen = seen_from_rows(&rs);
    append_fixed_rows(&mut rs, &bounds, &mut seen);
    Some((rs, bounds))
}

fn check_leaf(
    dump: &Dump,
    rs: &[Row],
    bounds: &BoundsMap,
    label: &str,
    pins: &Pins,
) -> Result<(), String> {
    let n = dump.atoms.len();
    let label_repr = format!("({}, {})", py_repr(label), pins.repr());
    let Some((free, memo)) = rref_sparse(n, rs)? else {
        println!("{} ROW INCONSISTENT", label_repr);
        return Ok(());
    };
    let fidx: HashMap<i64, usize> = free
        .iter()
        .enumerate()
        .map(|(i, atom)| (*atom, i))
        .collect();
    let free_set: HashSet<i64> = free.iter().copied().collect();
    let expr_of = |atom: i64| -> Result<(Terms, BigRat), String> {
        if let Some(v) = memo.get(&atom) {
            Ok(v.clone())
        } else if free_set.contains(&atom) {
            Ok((Terms::from_one(atom, rat_one()), rat_zero()))
        } else {
            Err(format!("KeyError: atom {atom} has no RREF expression"))
        }
    };
    let mut cons: Vec<(Vec<(usize, BigRat)>, BigRat)> = Vec::new();
    for atom in bounds.order.iter() {
        let (fs, constant) = expr_of(*atom)?;
        let bound = bounds.get(*atom).unwrap();
        if let Some(lo) = &bound.lo {
            let coeffs: Vec<(usize, BigRat)> = fs
                .iter()
                .filter(|(_, v)| !v.is_zero())
                .map(|(k, v)| {
                    fidx.get(k)
                        .map(|idx| (*idx, v.neg()))
                        .ok_or_else(|| format!("KeyError: atom {k} not a free variable"))
                })
                .collect::<Result<Vec<_>, _>>()?;
            cons.push((coeffs, constant.sub(lo)));
        }
        if let Some(hi) = &bound.hi {
            let coeffs: Vec<(usize, BigRat)> = fs
                .iter()
                .filter(|(_, v)| !v.is_zero())
                .map(|(k, v)| {
                    fidx.get(k)
                        .map(|idx| (*idx, v.clone()))
                        .ok_or_else(|| format!("KeyError: atom {k} not a free variable"))
                })
                .collect::<Result<Vec<_>, _>>()?;
            cons.push((coeffs, hi.sub(&constant)));
        }
    }
    let nf = free.len();
    let nc = cons.len();
    let m = nf + 1;
    let mut matrix = vec![vec![rat_zero(); nc]; m];
    for (j, (coeffs, rhs)) in cons.iter().enumerate() {
        for (fi, value) in coeffs {
            matrix[*fi][j] = value.clone();
        }
        matrix[nf][j] = rhs.clone();
    }
    let mut rhsvec = vec![rat_zero(); nf];
    rhsvec.push(rat_minus_one());
    let z = lp_feasible(&matrix, &rhsvec, nc, 20000)?;
    let feasible = z.is_none();
    let cert = z.is_some();
    println!(
        "{} vars {} rows {} nf {} cons {} feasible? {} cert? {}",
        label_repr,
        n,
        rs.len(),
        nf,
        nc,
        py_bool(feasible),
        py_bool(cert)
    );
    Ok(())
}

struct CheckEv {
    rs: Vec<Row>,
    bounds: BoundsMap,
    cur: Row,
    bad: Vec<(i64, BigRat)>,
    cb: bool,
}

fn check_ev(dump: &Dump, extra: &[Row], pins: &Pins) -> Option<CheckEv> {
    let (rs, bounds) = build_leaf(dump, extra, pins)?;
    let fixed = fixed_inputs(dump, &bounds);
    let free: HashSet<i64> = dump
        .free_set
        .iter()
        .copied()
        .filter(|a| !fixed.contains(a))
        .collect();
    let (cur, _, _) = unit_elim(&dump.target, &rs, &free);
    let bad = bad_terms(&cur.0, &dump.p_mod, pins);
    let cb = const_bad(&cur.1, &dump.p_mod);
    Some(CheckEv {
        rs,
        bounds,
        cur,
        bad,
        cb,
    })
}

fn check_dfs(
    dump: &Dump,
    extra: &[Row],
    pins: &Pins,
    depth: i64,
    leaves: &mut Vec<Leaf>,
) -> Result<(), String> {
    let Some(state) = check_ev(dump, extra, pins) else {
        leaves.push(Leaf {
            kind: "contra",
            pins: pins.clone(),
            depth,
        });
        return Ok(());
    };
    let _ = &state.cur;
    let bits = split_bits(dump, &state.bad);
    if state.bad.is_empty() {
        if !state.cb {
            leaves.push(Leaf {
                kind: "closed",
                pins: pins.clone(),
                depth,
            });
            return Ok(());
        }
        leaves.push(Leaf {
            kind: "constbad",
            pins: pins.clone(),
            depth,
        });
        check_leaf(dump, &state.rs, &state.bounds, "leaf-constbad", pins)?;
        return Ok(());
    }
    if bits.is_empty() || depth >= 6 {
        leaves.push(Leaf {
            kind: "stuck",
            pins: pins.clone(),
            depth,
        });
        return Ok(());
    }
    let atom = bits[0];
    for value in [0i64, 1] {
        let mut next_extra = extra.to_vec();
        let mut terms = Terms::new();
        terms.set_raw(atom, rat_one());
        next_extra.push((terms, rat_int(-value)));
        let mut next_pins = pins.clone();
        next_pins.set(atom, BigInt::from_i64(value));
        check_dfs(dump, &next_extra, &next_pins, depth + 1, leaves)?;
    }
    Ok(())
}

fn require_single_or_default(argv: &[String], default_path: &str) -> Result<String, String> {
    match argv.len() {
        0 => Ok(default_path.to_string()),
        1 => Ok(argv[0].clone()),
        _ => Err(format!("usage: {} [DUMP]", default_path)),
    }
}

pub fn run_check53(argv: &[String]) -> i32 {
    let path = match require_single_or_default(argv, DEFAULT_CHECK_DUMP) {
        Ok(path) => path,
        Err(error) => {
            eprintln!("{error}");
            return 2;
        }
    };
    let dump = match load_dump(Path::new(&path)) {
        Ok(dump) => dump,
        Err(error) => {
            eprintln!("{error}");
            return 1;
        }
    };
    dump_initial_lines(&dump);
    let mut leaves: Vec<Leaf> = Vec::new();
    if let Err(error) = check_dfs(&dump, &[], &Pins::new(), 0, &mut leaves) {
        eprintln!("{error}");
        return 1;
    }
    println!("leaves {}", leaves_repr(&leaves));
    0
}

// ---------------------------------------------------------------------------
// dfs53
// ---------------------------------------------------------------------------

#[derive(Clone)]
enum DfsResult {
    Kind(&'static str),
    Children(Vec<DfsResult>),
}

fn dfs_result_repr(result: &DfsResult) -> String {
    match result {
        DfsResult::Kind(kind) => format!("({},)", py_repr(kind)),
        DfsResult::Children(children) => format!(
            "({})",
            children
                .iter()
                .map(dfs_result_repr)
                .collect::<Vec<_>>()
                .join(", ")
        ),
    }
}

struct DfsState {
    nodes: u64,
    maxdepth: i64,
    leaves: Vec<Leaf>,
    started: Instant,
    progress: bool,
}

fn dfs_eval(
    dump: &Dump,
    extra: &[Row],
    pins: &Pins,
) -> Option<(Vec<Row>, BoundsMap, Row, Vec<(i64, BigRat)>, bool)> {
    let mut rs = dump.rows.clone();
    rs.extend_from_slice(extra);
    let bounds = prop(&rs, &dump.bounds, pins)?;
    let mut seen = seen_from_rows(&rs);
    append_fixed_rows(&mut rs, &bounds, &mut seen);
    let fixed = fixed_inputs(dump, &bounds);
    let free: HashSet<i64> = dump
        .free_set
        .iter()
        .copied()
        .filter(|a| !fixed.contains(a))
        .collect();
    let (cur, _, _) = unit_elim(&dump.target, &rs, &free);
    let bad = bad_terms(&cur.0, &dump.p_mod, pins);
    let cb = const_bad(&cur.1, &dump.p_mod);
    Some((rs, bounds, cur, bad, cb))
}

fn dfs_run(dump: &Dump, extra: &[Row], pins: &Pins, depth: i64, state: &mut DfsState) -> DfsResult {
    state.nodes += 1;
    if depth > state.maxdepth {
        state.maxdepth = depth;
    }
    if state.nodes % 100 == 0 && state.progress {
        let elapsed = state.started.elapsed().as_secs_f64();
        let rounded = (elapsed * 10.0).round() / 10.0;
        println!(
            "nodes {} depth {} time {}",
            state.nodes,
            depth,
            py_float_repr(rounded)
        );
    }
    if state.nodes > 5000 {
        return DfsResult::Kind("BUDGET");
    }
    let Some((_rs, _bounds, _cur, bad, cb)) = dfs_eval(dump, extra, pins) else {
        return DfsResult::Kind("contra");
    };
    let bits = split_bits(dump, &bad);
    if bad.is_empty() {
        if !cb {
            state.leaves.push(Leaf {
                kind: "closed",
                pins: pins.clone(),
                depth,
            });
            return DfsResult::Kind("closed");
        }
        state.leaves.push(Leaf {
            kind: "constbad",
            pins: pins.clone(),
            depth,
        });
        return DfsResult::Kind("constbad");
    }
    if bits.is_empty() {
        state.leaves.push(Leaf {
            kind: "nobits",
            pins: pins.clone(),
            depth,
        });
        return DfsResult::Kind("nobits");
    }
    if depth >= 6 {
        state.leaves.push(Leaf {
            kind: "depth",
            pins: pins.clone(),
            depth,
        });
        return DfsResult::Kind("depth");
    }
    let atom = bits[0];
    let mut outs = Vec::with_capacity(2);
    for value in [0i64, 1] {
        let mut next_extra = extra.to_vec();
        let mut terms = Terms::new();
        terms.set_raw(atom, rat_one());
        next_extra.push((terms, rat_int(-value)));
        let mut next_pins = pins.clone();
        next_pins.set(atom, BigInt::from_i64(value));
        outs.push(dfs_run(dump, &next_extra, &next_pins, depth + 1, state));
    }
    DfsResult::Children(outs)
}

fn counter_repr(leaves: &[Leaf]) -> String {
    if leaves.is_empty() {
        return "Counter()".to_string();
    }
    let mut order: Vec<&'static str> = Vec::new();
    let mut counts: HashMap<&'static str, usize> = HashMap::new();
    for leaf in leaves {
        if !counts.contains_key(leaf.kind) {
            order.push(leaf.kind);
        }
        *counts.entry(leaf.kind).or_insert(0) += 1;
    }
    let body = order
        .iter()
        .map(|kind| format!("{}: {}", py_repr(kind), counts[kind]))
        .collect::<Vec<_>>()
        .join(", ");
    format!("Counter({{{}}})", body)
}

pub fn run_dfs53(argv: &[String]) -> i32 {
    let path = match require_single_or_default(argv, DEFAULT_DFS_DUMP) {
        Ok(path) => path,
        Err(error) => {
            eprintln!("{error}");
            return 2;
        }
    };
    let dump = match load_dump(Path::new(&path)) {
        Ok(dump) => dump,
        Err(error) => {
            eprintln!("{error}");
            return 1;
        }
    };
    dump_initial_lines(&dump);

    // sim51.py's top-level `if __name__ == '__main__'` block runs when dfs53
    // execs it.
    let mut base_pins = Pins::new();
    for (atom, value) in dump.forced0.iter() {
        base_pins.set(*atom, rat_trunc_big(value));
    }
    for atom in dump.split0.iter() {
        let mut pin0 = base_pins.clone();
        pin0.set(*atom, BigInt::zero());
        let r0 = prop(&dump.rows, &dump.bounds, &pin0);
        let mut pin1 = base_pins.clone();
        pin1.set(*atom, BigInt::one());
        let r1 = prop(&dump.rows, &dump.bounds, &pin1);
        let atom_name = dump
            .atoms
            .get(atom)
            .map(|name| name.clone())
            .unwrap_or_default();
        println!(
            "bit {} {} pin0 {} pin1 {}",
            atom,
            atom_name,
            if r0.is_none() { "INFEAS" } else { "ok" },
            if r1.is_none() { "INFEAS" } else { "ok" }
        );
    }

    let started = Instant::now();
    let mut state = DfsState {
        nodes: 0,
        maxdepth: 0,
        leaves: Vec::new(),
        started,
        progress: true,
    };
    let result = dfs_run(&dump, &[], &Pins::new(), 0, &mut state);
    let elapsed = started.elapsed().as_secs_f64();
    let rounded = (elapsed * 100.0).round() / 100.0;
    println!(
        "result {} nodes {} maxdepth {} leaves {} time {}",
        dfs_result_repr(&result),
        state.nodes,
        state.maxdepth,
        state.leaves.len(),
        py_float_repr(rounded)
    );
    println!("{}", counter_repr(&state.leaves));
    for leaf in state.leaves.iter().take(20) {
        println!("{} {} {}", leaf.kind, leaf.depth, leaf.pins.repr());
    }
    0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_and_roundtrips_rationals() {
        assert_eq!(
            parse_fraction("3/6").unwrap(),
            BigRat::from_i64(1).div(&BigRat::from_i64(2))
        );
        assert_eq!(parse_fraction("-7").unwrap(), BigRat::from_i64(-7));
        assert_eq!(
            rat_ceil(&BigRat::from_i64(1).div(&BigRat::from_i64(2))),
            rat_one()
        );
        assert_eq!(
            rat_floor(&BigRat::from_i64(-1).div(&BigRat::from_i64(2))),
            rat_minus_one()
        );
    }
}

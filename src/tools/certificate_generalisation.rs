//! Certificate generalisation across four reuse levels (T11.125.2).
//!
//! **Not on the verdict path.** The module implements:
//!
//! 1. **instance** — concrete exact [`WeightedCarryTelescopeCertificate`] for
//!    supplied limb values (`c a_i + b_i + k_i = r_i + B k_{i+1}`);
//! 2. **structural** — register/symbol renaming and schedule transfer of the
//!    symbolic linear certificate, checked to preserve the telescoped target;
//! 3. **parametric** — the general weighted-carry telescoping identity
//!    `c A + D + k_0 = R + B^n k_n` established once over formal symbols and
//!    instantiated for supplied limb widths, constants and admissible moduli;
//! 4. **compositional** — composition of two independently verified telescope
//!    segments sharing a boundary carry, re-checked at the composition point.
//!
//! All arithmetic is exact ([`BigInt`]); no floating point is used.  The
//! symbolic linear rows are exact integer-coefficient certificates over formal
//! symbols, and every concrete instantiation is independently recomputed by its
//! checker.  This is a concrete/symbolic algebraic checker, not a HOL Light
//! kernel proof and not a claim of a universally quantified kernel theorem.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use crate::tools::arith_derive::{
    build_synthetic_certificate, check_certificate, CompactCertificateRefusal,
};
use crate::tools::big_math::BigInt;
use crate::tools::json::{self, Json};

fn bi(value: i64) -> BigInt {
    BigInt::from_i64(value)
}

fn one() -> BigInt {
    BigInt::one()
}

fn zero() -> BigInt {
    BigInt::zero()
}

fn two() -> BigInt {
    BigInt::from_i64(2)
}

/// Typed refusal from the generalisation checker.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GeneralisationRefusal {
    InvalidBase {
        base: BigInt,
    },
    EmptyWidth,
    LengthMismatch {
        field: &'static str,
        expected: usize,
        found: usize,
    },
    NegativeCarry {
        limb: usize,
        value: BigInt,
    },
    NonExactDivision {
        limb: usize,
        value: BigInt,
        base: BigInt,
    },
    LocalEquationMismatch {
        limb: usize,
        detail: String,
    },
    FieldMismatch {
        identity: &'static str,
        field: &'static str,
        expected: String,
        found: String,
    },
    SymbolicRowMismatch {
        row: usize,
        detail: String,
    },
    SymbolicTargetMismatch {
        detail: String,
    },
    InvalidSchedule {
        width: usize,
        detail: String,
    },
    InvalidRenaming {
        detail: String,
    },
    InvalidSymbol {
        symbol: String,
    },
    InadmissibleModulus {
        modulus: BigInt,
        policy: &'static str,
    },
    CompositionMismatch {
        detail: String,
    },
    CompactRefused(CompactCertificateRefusal),
    UnsupportedWidth {
        width: usize,
    },
}

impl fmt::Display for GeneralisationRefusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            GeneralisationRefusal::InvalidBase { base } => {
                write!(f, "limb base {base} is below 2")
            }
            GeneralisationRefusal::EmptyWidth => write!(f, "width must be at least 1"),
            GeneralisationRefusal::LengthMismatch {
                field,
                expected,
                found,
            } => write!(f, "{field} length expected {expected}, found {found}"),
            GeneralisationRefusal::NegativeCarry { limb, value } => {
                write!(f, "carry at limb {limb} is negative: {value}")
            }
            GeneralisationRefusal::NonExactDivision { limb, value, base } => write!(
                f,
                "limb {limb}: (c*a+b+k-r) = {value} is not divisible by base {base}"
            ),
            GeneralisationRefusal::LocalEquationMismatch { limb, detail } => {
                write!(
                    f,
                    "local weighted-carry equation at limb {limb} failed: {detail}"
                )
            }
            GeneralisationRefusal::FieldMismatch {
                identity,
                field,
                expected,
                found,
            } => write!(
                f,
                "{identity}: field `{field}` expected {expected}, found {found}"
            ),
            GeneralisationRefusal::SymbolicRowMismatch { row, detail } => {
                write!(f, "symbolic telescoping row {row} mismatch: {detail}")
            }
            GeneralisationRefusal::SymbolicTargetMismatch { detail } => {
                write!(f, "symbolic telescoping target mismatch: {detail}")
            }
            GeneralisationRefusal::InvalidSchedule { width, detail } => {
                write!(f, "invalid schedule for width {width}: {detail}")
            }
            GeneralisationRefusal::InvalidRenaming { detail } => {
                write!(f, "invalid structural renaming: {detail}")
            }
            GeneralisationRefusal::InvalidSymbol { symbol } => {
                write!(f, "invalid formal symbol `{symbol}`")
            }
            GeneralisationRefusal::InadmissibleModulus { modulus, policy } => {
                write!(f, "modulus {modulus} is inadmissible under policy {policy}")
            }
            GeneralisationRefusal::CompositionMismatch { detail } => {
                write!(f, "telescope composition mismatch: {detail}")
            }
            GeneralisationRefusal::CompactRefused(refusal) => {
                write!(f, "compact certificate refused: {refusal}")
            }
            GeneralisationRefusal::UnsupportedWidth { width } => {
                write!(f, "width {width} is not in the checked range")
            }
        }
    }
}

impl std::error::Error for GeneralisationRefusal {}

fn check_base(base: &BigInt) -> Result<(), GeneralisationRefusal> {
    if base.sign() < 0 || *base < two() {
        Err(GeneralisationRefusal::InvalidBase { base: base.clone() })
    } else {
        Ok(())
    }
}

// ---------------------------------------------------------------------------
// Level 1: concrete weighted-carry telescope
// ---------------------------------------------------------------------------

/// A concrete instance of the weighted-carry telescoping identity
/// `c a_i + b_i + k_i = r_i + B k_{i+1}` for `i = 0..n-1`, yielding
/// `c A + D + k_0 = R + B^n k_n` where
/// `A = Σ B^i a_i`, `D = Σ B^i b_i`, `R = Σ B^i r_i`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WeightedCarryTelescopeCertificate {
    pub base: BigInt,
    pub coefficient: BigInt,
    pub width: usize,
    pub a: Vec<BigInt>,
    pub b: Vec<BigInt>,
    pub r: Vec<BigInt>,
    /// Boundary carries `k_0..k_n`, length `width + 1`.
    pub carries: Vec<BigInt>,
    pub weighted_a: BigInt,
    pub weighted_b: BigInt,
    pub weighted_r: BigInt,
    pub lhs: BigInt,
    pub rhs: BigInt,
}

impl WeightedCarryTelescopeCertificate {
    /// Derive carries from the supplied limb data and require exact division at
    /// every limb.
    pub fn derive_from_data(
        base: &BigInt,
        coefficient: &BigInt,
        a: &[BigInt],
        b: &[BigInt],
        r: &[BigInt],
        initial_carry: &BigInt,
    ) -> Result<Self, GeneralisationRefusal> {
        check_base(base)?;
        if a.is_empty() {
            return Err(GeneralisationRefusal::EmptyWidth);
        }
        if b.len() != a.len() {
            return Err(GeneralisationRefusal::LengthMismatch {
                field: "b",
                expected: a.len(),
                found: b.len(),
            });
        }
        if r.len() != a.len() {
            return Err(GeneralisationRefusal::LengthMismatch {
                field: "r",
                expected: a.len(),
                found: r.len(),
            });
        }
        let mut carries = Vec::with_capacity(a.len() + 1);
        carries.push(initial_carry.clone());
        for limb in 0..a.len() {
            let lhs = coefficient.mul(&a[limb]).add(&b[limb]).add(&carries[limb]);
            let difference = lhs.sub(&r[limb]);
            let remainder = difference.floor_mod(base);
            if !remainder.is_zero() {
                return Err(GeneralisationRefusal::NonExactDivision {
                    limb,
                    value: difference,
                    base: base.clone(),
                });
            }
            let next = difference.floor_div(base);
            if next.sign() < 0 {
                return Err(GeneralisationRefusal::NegativeCarry {
                    limb: limb + 1,
                    value: next,
                });
            }
            carries.push(next);
        }
        let cert = Self::from_parts(base, coefficient, a, b, r, &carries)?;
        cert.check()?;
        Ok(cert)
    }

    /// Derive the result limbs from supplied carries (used for parametric
    /// instantiations and structural fixtures).
    pub fn derive_from_carries(
        base: &BigInt,
        coefficient: &BigInt,
        a: &[BigInt],
        b: &[BigInt],
        carries: &[BigInt],
    ) -> Result<Self, GeneralisationRefusal> {
        check_base(base)?;
        if a.is_empty() {
            return Err(GeneralisationRefusal::EmptyWidth);
        }
        if b.len() != a.len() {
            return Err(GeneralisationRefusal::LengthMismatch {
                field: "b",
                expected: a.len(),
                found: b.len(),
            });
        }
        if carries.len() != a.len() + 1 {
            return Err(GeneralisationRefusal::LengthMismatch {
                field: "carries",
                expected: a.len() + 1,
                found: carries.len(),
            });
        }
        let mut r = Vec::with_capacity(a.len());
        for limb in 0..a.len() {
            if carries[limb].sign() < 0 || carries[limb + 1].sign() < 0 {
                return Err(GeneralisationRefusal::NegativeCarry {
                    limb: if carries[limb].sign() < 0 {
                        limb
                    } else {
                        limb + 1
                    },
                    value: if carries[limb].sign() < 0 {
                        carries[limb].clone()
                    } else {
                        carries[limb + 1].clone()
                    },
                });
            }
            let value = coefficient
                .mul(&a[limb])
                .add(&b[limb])
                .add(&carries[limb])
                .sub(&carries[limb + 1].mul(base));
            r.push(value);
        }
        let cert = Self::from_parts(base, coefficient, a, b, &r, carries)?;
        cert.check()?;
        Ok(cert)
    }

    fn from_parts(
        base: &BigInt,
        coefficient: &BigInt,
        a: &[BigInt],
        b: &[BigInt],
        r: &[BigInt],
        carries: &[BigInt],
    ) -> Result<Self, GeneralisationRefusal> {
        let width = a.len();
        let (weighted_a, weighted_b, weighted_r, power) = weighted_sums(base, a, b, r)?;
        let initial = carries
            .first()
            .cloned()
            .ok_or(GeneralisationRefusal::EmptyWidth)?;
        let terminal = carries
            .last()
            .cloned()
            .ok_or(GeneralisationRefusal::EmptyWidth)?;
        let lhs = coefficient.mul(&weighted_a).add(&weighted_b).add(&initial);
        let rhs = weighted_r.add(&power.mul(&terminal));
        if lhs != rhs {
            return Err(GeneralisationRefusal::FieldMismatch {
                identity: "weighted-carry-telescope",
                field: "cA+D+k0 == R+B^n*kn",
                expected: lhs.to_string(),
                found: rhs.to_string(),
            });
        }
        Ok(WeightedCarryTelescopeCertificate {
            base: base.clone(),
            coefficient: coefficient.clone(),
            width,
            a: a.to_vec(),
            b: b.to_vec(),
            r: r.to_vec(),
            carries: carries.to_vec(),
            weighted_a,
            weighted_b,
            weighted_r,
            lhs,
            rhs,
        })
    }

    /// Independently recompute every local equation, weighted sum and the
    /// telescoped identity from the supplied fields.
    pub fn check(&self) -> Result<(), GeneralisationRefusal> {
        check_base(&self.base)?;
        if self.width == 0 || self.a.is_empty() {
            return Err(GeneralisationRefusal::EmptyWidth);
        }
        if self.width != self.a.len() {
            return Err(GeneralisationRefusal::LengthMismatch {
                field: "a",
                expected: self.width,
                found: self.a.len(),
            });
        }
        if self.b.len() != self.width {
            return Err(GeneralisationRefusal::LengthMismatch {
                field: "b",
                expected: self.width,
                found: self.b.len(),
            });
        }
        if self.r.len() != self.width {
            return Err(GeneralisationRefusal::LengthMismatch {
                field: "r",
                expected: self.width,
                found: self.r.len(),
            });
        }
        if self.carries.len() != self.width + 1 {
            return Err(GeneralisationRefusal::LengthMismatch {
                field: "carries",
                expected: self.width + 1,
                found: self.carries.len(),
            });
        }
        for limb in 0..self.width {
            let lhs = self
                .coefficient
                .mul(&self.a[limb])
                .add(&self.b[limb])
                .add(&self.carries[limb]);
            let rhs = self.r[limb].add(&self.carries[limb + 1].mul(&self.base));
            if lhs != rhs {
                return Err(GeneralisationRefusal::LocalEquationMismatch {
                    limb,
                    detail: format!("{lhs} != {rhs}"),
                });
            }
        }
        let (weighted_a, weighted_b, weighted_r, power) =
            weighted_sums(&self.base, &self.a, &self.b, &self.r)?;
        if self.weighted_a != weighted_a {
            return Err(GeneralisationRefusal::FieldMismatch {
                identity: "weighted-carry-telescope",
                field: "weighted_a",
                expected: weighted_a.to_string(),
                found: self.weighted_a.to_string(),
            });
        }
        if self.weighted_b != weighted_b {
            return Err(GeneralisationRefusal::FieldMismatch {
                identity: "weighted-carry-telescope",
                field: "weighted_b",
                expected: weighted_b.to_string(),
                found: self.weighted_b.to_string(),
            });
        }
        if self.weighted_r != weighted_r {
            return Err(GeneralisationRefusal::FieldMismatch {
                identity: "weighted-carry-telescope",
                field: "weighted_r",
                expected: weighted_r.to_string(),
                found: self.weighted_r.to_string(),
            });
        }
        let initial = &self.carries[0];
        let terminal = &self.carries[self.width];
        let expected_lhs = self
            .coefficient
            .mul(&weighted_a)
            .add(&weighted_b)
            .add(initial);
        if self.lhs != expected_lhs {
            return Err(GeneralisationRefusal::FieldMismatch {
                identity: "weighted-carry-telescope",
                field: "lhs",
                expected: expected_lhs.to_string(),
                found: self.lhs.to_string(),
            });
        }
        let expected_rhs = weighted_r.add(&power.mul(terminal));
        if self.rhs != expected_rhs {
            return Err(GeneralisationRefusal::FieldMismatch {
                identity: "weighted-carry-telescope",
                field: "rhs",
                expected: expected_rhs.to_string(),
                found: self.rhs.to_string(),
            });
        }
        if expected_lhs != expected_rhs {
            return Err(GeneralisationRefusal::FieldMismatch {
                identity: "weighted-carry-telescope",
                field: "cA+D+k0 vs R+B^n*kn",
                expected: expected_lhs.to_string(),
                found: expected_rhs.to_string(),
            });
        }
        Ok(())
    }

    /// Canonical deterministic JSON representation.
    pub fn to_json(&self) -> Json {
        fn big_vec(values: &[BigInt]) -> Json {
            Json::Arr(
                values
                    .iter()
                    .map(|value| Json::Str(value.to_string()))
                    .collect(),
            )
        }
        Json::object([
            ("base", Json::Str(self.base.to_string())),
            ("coefficient", Json::Str(self.coefficient.to_string())),
            ("width", Json::UInt(self.width as u64)),
            ("a", big_vec(&self.a)),
            ("b", big_vec(&self.b)),
            ("r", big_vec(&self.r)),
            ("carries", big_vec(&self.carries)),
            ("weighted_a", Json::Str(self.weighted_a.to_string())),
            ("weighted_b", Json::Str(self.weighted_b.to_string())),
            ("weighted_r", Json::Str(self.weighted_r.to_string())),
            ("lhs", Json::Str(self.lhs.to_string())),
            ("rhs", Json::Str(self.rhs.to_string())),
        ])
    }

    pub fn canonical_bytes(&self) -> usize {
        json::encode(&self.to_json()).len()
    }
}

fn weighted_sums(
    base: &BigInt,
    a: &[BigInt],
    b: &[BigInt],
    r: &[BigInt],
) -> Result<(BigInt, BigInt, BigInt, BigInt), GeneralisationRefusal> {
    if base.sign() < 0 || *base < two() {
        return Err(GeneralisationRefusal::InvalidBase { base: base.clone() });
    }
    if a.len() != b.len() || a.len() != r.len() {
        return Err(GeneralisationRefusal::LengthMismatch {
            field: "weighted_sums",
            expected: a.len(),
            found: b.len().min(r.len()),
        });
    }
    let mut weighted_a = zero();
    let mut weighted_b = zero();
    let mut weighted_r = zero();
    let mut power = one();
    for index in 0..a.len() {
        weighted_a = weighted_a.add(&power.mul(&a[index]));
        weighted_b = weighted_b.add(&power.mul(&b[index]));
        weighted_r = weighted_r.add(&power.mul(&r[index]));
        power = power.mul(base);
    }
    Ok((weighted_a, weighted_b, weighted_r, power))
}

// ---------------------------------------------------------------------------
// Symbolic linear certificate for the general telescoping identity
// ---------------------------------------------------------------------------

/// One exact integer-coefficient linear row over formal symbols.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SymbolicLinearRow {
    pub label: String,
    pub terms: BTreeMap<String, BigInt>,
}

impl SymbolicLinearRow {
    pub fn to_json(&self) -> Json {
        let mut map = BTreeMap::new();
        for (symbol, coefficient) in &self.terms {
            map.insert(symbol.clone(), Json::Str(coefficient.to_string()));
        }
        Json::object([
            ("label", Json::Str(self.label.clone())),
            ("terms", Json::Obj(map)),
        ])
    }
}

/// Exact symbolic linear certificate for the general weighted-carry telescoping
/// identity.  Local row `i` is
/// `c a_i + b_i + k_i - r_i - B k_{i+1} = 0`; weighting row `i` by `B^i` and
/// summing cancels every intermediate carry `k_1..k_{n-1}` and yields
/// `c A + D - R + k_0 - B^n k_n = 0`, i.e. `c A + D + k_0 = R + B^n k_n`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TelescopingLinearCertificate {
    pub width: usize,
    pub base: BigInt,
    pub coefficient: BigInt,
    pub rows: Vec<SymbolicLinearRow>,
    pub weights: Vec<BigInt>,
    pub target: BTreeMap<String, BigInt>,
    pub combination: BTreeMap<String, BigInt>,
    pub intermediate_carries_cancelled: usize,
}

impl TelescopingLinearCertificate {
    pub fn derive(
        base: &BigInt,
        coefficient: &BigInt,
        width: usize,
    ) -> Result<Self, GeneralisationRefusal> {
        check_base(base)?;
        if width == 0 {
            return Err(GeneralisationRefusal::EmptyWidth);
        }
        let mut weights = Vec::with_capacity(width);
        let mut power = one();
        for _ in 0..width {
            weights.push(power.clone());
            power = power.mul(base);
        }
        let mut rows = Vec::with_capacity(width);
        for index in 0..width {
            let mut terms = BTreeMap::new();
            insert_term(&mut terms, format!("a{index}"), coefficient.clone());
            insert_term(&mut terms, format!("b{index}"), one());
            insert_term(&mut terms, format!("k{index}"), one());
            insert_term(&mut terms, format!("r{index}"), bi(-1));
            insert_term(&mut terms, format!("k{}", index + 1), base.neg());
            rows.push(SymbolicLinearRow {
                label: format!("limb{index}"),
                terms,
            });
        }
        let mut target = BTreeMap::new();
        for index in 0..width {
            let weight = &weights[index];
            insert_term(&mut target, format!("a{index}"), coefficient.mul(weight));
            insert_term(&mut target, format!("b{index}"), weight.clone());
            insert_term(&mut target, format!("r{index}"), weight.neg());
        }
        insert_term(&mut target, "k0".to_string(), one());
        insert_term(&mut target, format!("k{width}"), power.neg());
        let mut combination = BTreeMap::new();
        for (row, weight) in rows.iter().zip(weights.iter()) {
            accumulate_scaled(&mut combination, &row.terms, weight);
        }
        let cert = TelescopingLinearCertificate {
            width,
            base: base.clone(),
            coefficient: coefficient.clone(),
            rows,
            weights,
            target,
            combination,
            intermediate_carries_cancelled: width.saturating_sub(1),
        };
        cert.check()?;
        Ok(cert)
    }

    /// Independently recompute the weighted row combination and verify it
    /// equals the target.  Also verifies each row and weight is the exact
    /// expected symbolic form.
    pub fn check(&self) -> Result<(), GeneralisationRefusal> {
        check_base(&self.base)?;
        if self.width == 0 {
            return Err(GeneralisationRefusal::EmptyWidth);
        }
        if self.rows.len() != self.width {
            return Err(GeneralisationRefusal::LengthMismatch {
                field: "rows",
                expected: self.width,
                found: self.rows.len(),
            });
        }
        if self.weights.len() != self.width {
            return Err(GeneralisationRefusal::LengthMismatch {
                field: "weights",
                expected: self.width,
                found: self.weights.len(),
            });
        }
        let mut expected_weight = one();
        for index in 0..self.width {
            if self.weights[index] != expected_weight {
                return Err(GeneralisationRefusal::FieldMismatch {
                    identity: "symbolic-telescope",
                    field: "weight",
                    expected: expected_weight.to_string(),
                    found: self.weights[index].to_string(),
                });
            }
            let mut expected_terms = BTreeMap::new();
            insert_term(
                &mut expected_terms,
                format!("a{index}"),
                self.coefficient.clone(),
            );
            insert_term(&mut expected_terms, format!("b{index}"), one());
            insert_term(&mut expected_terms, format!("k{index}"), one());
            insert_term(&mut expected_terms, format!("r{index}"), bi(-1));
            insert_term(
                &mut expected_terms,
                format!("k{}", index + 1),
                self.base.neg(),
            );
            if self.rows[index].terms != expected_terms {
                return Err(GeneralisationRefusal::SymbolicRowMismatch {
                    row: index,
                    detail: "row coefficient map differs from the exact local form".to_string(),
                });
            }
            expected_weight = expected_weight.mul(&self.base);
        }
        let mut combination = BTreeMap::new();
        for (row, weight) in self.rows.iter().zip(self.weights.iter()) {
            accumulate_scaled(&mut combination, &row.terms, weight);
        }
        if combination != self.target {
            return Err(GeneralisationRefusal::SymbolicTargetMismatch {
                detail: "weighted combination does not equal the declared target".to_string(),
            });
        }
        if self.combination != combination {
            return Err(GeneralisationRefusal::FieldMismatch {
                identity: "symbolic-telescope",
                field: "combination",
                expected: summary(&combination),
                found: summary(&self.combination),
            });
        }
        let expected_target = expected_target_terms(self.width, &self.base, &self.coefficient)?;
        if self.target != expected_target {
            return Err(GeneralisationRefusal::SymbolicTargetMismatch {
                detail: "declared target differs from cA+D-R+k0-B^n*kn".to_string(),
            });
        }
        // Verify feature: intermediate carries k1..k_{n-1} are absent; only k0
        // and k_n remain.
        for index in 1..self.width {
            if combination.contains_key(&format!("k{index}")) {
                return Err(GeneralisationRefusal::SymbolicTargetMismatch {
                    detail: format!("intermediate carry k{index} did not cancel"),
                });
            }
        }
        let expected_cancelled = self.width.saturating_sub(1);
        if self.intermediate_carries_cancelled != expected_cancelled {
            return Err(GeneralisationRefusal::FieldMismatch {
                identity: "symbolic-telescope",
                field: "intermediate_carries_cancelled",
                expected: expected_cancelled.to_string(),
                found: self.intermediate_carries_cancelled.to_string(),
            });
        }
        Ok(())
    }

    pub fn to_json(&self) -> Json {
        let map_to_json = |map: &BTreeMap<String, BigInt>| {
            let mut out = BTreeMap::new();
            for (key, value) in map {
                out.insert(key.clone(), Json::Str(value.to_string()));
            }
            Json::Obj(out)
        };
        Json::object([
            ("width", Json::UInt(self.width as u64)),
            ("base", Json::Str(self.base.to_string())),
            ("coefficient", Json::Str(self.coefficient.to_string())),
            (
                "rows",
                Json::Arr(self.rows.iter().map(SymbolicLinearRow::to_json).collect()),
            ),
            (
                "weights",
                Json::Arr(
                    self.weights
                        .iter()
                        .map(|value| Json::Str(value.to_string()))
                        .collect(),
                ),
            ),
            ("target", map_to_json(&self.target)),
            ("combination", map_to_json(&self.combination)),
            (
                "intermediate_carries_cancelled",
                Json::UInt(self.intermediate_carries_cancelled as u64),
            ),
        ])
    }

    pub fn canonical_bytes(&self) -> usize {
        json::encode(&self.to_json()).len()
    }
}

fn insert_term(map: &mut BTreeMap<String, BigInt>, symbol: String, value: BigInt) {
    if value.is_zero() {
        return;
    }
    let become_zero = match map.get_mut(&symbol) {
        Some(entry) => {
            *entry = entry.add(&value);
            entry.is_zero()
        }
        None => {
            map.insert(symbol.clone(), value);
            false
        }
    };
    if become_zero {
        map.remove(&symbol);
    }
}

fn accumulate_scaled(
    target: &mut BTreeMap<String, BigInt>,
    source: &BTreeMap<String, BigInt>,
    weight: &BigInt,
) {
    for (symbol, coefficient) in source {
        insert_term(target, symbol.clone(), coefficient.mul(weight));
    }
}

fn summary(map: &BTreeMap<String, BigInt>) -> String {
    let parts: Vec<String> = map
        .iter()
        .map(|(symbol, value)| format!("{symbol}={value}"))
        .collect();
    format!("{{{}}}", parts.join(","))
}

fn expected_target_terms(
    width: usize,
    base: &BigInt,
    coefficient: &BigInt,
) -> Result<BTreeMap<String, BigInt>, GeneralisationRefusal> {
    check_base(base)?;
    if width == 0 {
        return Err(GeneralisationRefusal::EmptyWidth);
    }
    let mut target = BTreeMap::new();
    let mut weight = one();
    for index in 0..width {
        insert_term(&mut target, format!("a{index}"), coefficient.mul(&weight));
        insert_term(&mut target, format!("b{index}"), weight.clone());
        insert_term(&mut target, format!("r{index}"), weight.neg());
        weight = weight.mul(base);
    }
    insert_term(&mut target, "k0".to_string(), one());
    insert_term(&mut target, format!("k{width}"), weight.neg());
    Ok(target)
}

// ---------------------------------------------------------------------------
// Level 2: structural (register / schedule) transfer
// ---------------------------------------------------------------------------

/// Structural transfer of the symbolic telescope: role symbols are renamed
/// (`a`/`b`/`r`/`k` prefixes) and local rows are evaluated in a supplied
/// schedule order.  Both transformations must preserve the telescoped target.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StructuralTransferCertificate {
    pub width: usize,
    pub base: BigInt,
    pub coefficient: BigInt,
    pub renaming: BTreeMap<String, String>,
    pub schedule: Vec<usize>,
    pub original: TelescopingLinearCertificate,
    pub transferred: TelescopingLinearCertificate,
}

impl StructuralTransferCertificate {
    pub fn derive(
        base: &BigInt,
        coefficient: &BigInt,
        width: usize,
        renaming: &BTreeMap<String, String>,
        schedule: &[usize],
    ) -> Result<Self, GeneralisationRefusal> {
        let original = TelescopingLinearCertificate::derive(base, coefficient, width)?;
        validate_renaming(renaming)?;
        validate_schedule(width, schedule)?;
        let mut transferred_rows = Vec::with_capacity(width);
        for row in &original.rows {
            let mut terms = BTreeMap::new();
            for (symbol, coefficient) in &row.terms {
                let renamed = rename_symbol(symbol, renaming)?;
                insert_term(&mut terms, renamed, coefficient.clone());
            }
            transferred_rows.push(SymbolicLinearRow {
                label: format!("{}:{}", row.label, "renamed"),
                terms,
            });
        }
        let mut transferred_target = BTreeMap::new();
        for (symbol, coefficient) in &original.target {
            let renamed = rename_symbol(symbol, renaming)?;
            insert_term(&mut transferred_target, renamed, coefficient.clone());
        }
        let transferred = TelescopingLinearCertificate {
            width,
            base: base.clone(),
            coefficient: coefficient.clone(),
            rows: transferred_rows,
            weights: original.weights.clone(),
            target: transferred_target,
            combination: BTreeMap::new(),
            intermediate_carries_cancelled: original.intermediate_carries_cancelled,
        };
        // Recompute the combination in the supplied schedule order.
        let mut combination = BTreeMap::new();
        for &position in schedule {
            let row = &transferred.rows[position];
            accumulate_scaled(&mut combination, &row.terms, &transferred.weights[position]);
        }
        if combination != transferred.target {
            return Err(GeneralisationRefusal::SymbolicTargetMismatch {
                detail: "schedule-ordered renamed combination differs from renamed target"
                    .to_string(),
            });
        }
        let cert = StructuralTransferCertificate {
            width,
            base: base.clone(),
            coefficient: coefficient.clone(),
            renaming: renaming.clone(),
            schedule: schedule.to_vec(),
            original,
            transferred: TelescopingLinearCertificate {
                combination,
                ..transferred
            },
        };
        cert.check()?;
        Ok(cert)
    }

    pub fn check(&self) -> Result<(), GeneralisationRefusal> {
        self.original.check()?;
        validate_renaming(&self.renaming)?;
        validate_schedule(self.width, &self.schedule)?;
        if self.transferred.width != self.width
            || self.transferred.base != self.base
            || self.transferred.coefficient != self.coefficient
        {
            return Err(GeneralisationRefusal::FieldMismatch {
                identity: "structural-transfer",
                field: "parameters",
                expected: format!("{}:{}:{}", self.width, self.base, self.coefficient),
                found: format!(
                    "{}:{}:{}",
                    self.transferred.width, self.transferred.base, self.transferred.coefficient
                ),
            });
        }
        let mut expected_target = BTreeMap::new();
        for (symbol, coefficient) in &self.original.target {
            let renamed = rename_symbol(symbol, &self.renaming)?;
            insert_term(&mut expected_target, renamed, coefficient.clone());
        }
        if expected_target != self.transferred.target {
            return Err(GeneralisationRefusal::SymbolicTargetMismatch {
                detail: "transferred target is not the renamed original target".to_string(),
            });
        }
        if self.transferred.weights != self.original.weights {
            return Err(GeneralisationRefusal::FieldMismatch {
                identity: "structural-transfer",
                field: "weights",
                expected: summary(&self.original.target),
                found: summary(&self.transferred.target),
            });
        }
        if self.transferred.rows.len() != self.original.rows.len() {
            return Err(GeneralisationRefusal::LengthMismatch {
                field: "transferred rows",
                expected: self.original.rows.len(),
                found: self.transferred.rows.len(),
            });
        }
        for (index, (original_row, transferred_row)) in self
            .original
            .rows
            .iter()
            .zip(self.transferred.rows.iter())
            .enumerate()
        {
            let mut expected_terms = BTreeMap::new();
            for (symbol, coefficient) in &original_row.terms {
                let renamed = rename_symbol(symbol, &self.renaming)?;
                insert_term(&mut expected_terms, renamed, coefficient.clone());
            }
            if expected_terms != transferred_row.terms {
                return Err(GeneralisationRefusal::SymbolicRowMismatch {
                    row: index,
                    detail: "transferred row is not the renamed original row".to_string(),
                });
            }
        }
        let mut combination = BTreeMap::new();
        if self.transferred.weights.len() != self.width || self.transferred.rows.len() != self.width
        {
            return Err(GeneralisationRefusal::LengthMismatch {
                field: "transferred rows/weights",
                expected: self.width,
                found: self.transferred.rows.len(),
            });
        }
        for &position in &self.schedule {
            if position >= self.width {
                return Err(GeneralisationRefusal::InvalidSchedule {
                    width: self.width,
                    detail: format!("schedule index {position} out of range"),
                });
            }
            accumulate_scaled(
                &mut combination,
                &self.transferred.rows[position].terms,
                &self.transferred.weights[position],
            );
        }
        if combination != self.transferred.target {
            return Err(GeneralisationRefusal::SymbolicTargetMismatch {
                detail: "transferred combination differs in the supplied schedule order"
                    .to_string(),
            });
        }
        Ok(())
    }
}

fn validate_renaming(renaming: &BTreeMap<String, String>) -> Result<(), GeneralisationRefusal> {
    let allowed: BTreeSet<&str> = ["a", "b", "r", "k"].into_iter().collect();
    let mut targets = BTreeSet::new();
    for (key, value) in renaming {
        if !allowed.contains(key.as_str()) {
            return Err(GeneralisationRefusal::InvalidRenaming {
                detail: format!("unknown role prefix `{key}`"),
            });
        }
        if value.is_empty()
            || !value
                .chars()
                .all(|ch| ch.is_ascii_alphanumeric() || ch == '_')
        {
            return Err(GeneralisationRefusal::InvalidRenaming {
                detail: format!("invalid replacement prefix `{value}`"),
            });
        }
        if !targets.insert(value.clone()) {
            return Err(GeneralisationRefusal::InvalidRenaming {
                detail: format!("replacement prefix `{value}` collides"),
            });
        }
    }
    Ok(())
}

fn validate_schedule(width: usize, schedule: &[usize]) -> Result<(), GeneralisationRefusal> {
    if width == 0 {
        return Err(GeneralisationRefusal::EmptyWidth);
    }
    if schedule.len() != width {
        return Err(GeneralisationRefusal::InvalidSchedule {
            width,
            detail: format!("schedule length {} != width", schedule.len()),
        });
    }
    let mut seen = vec![false; width];
    for &position in schedule {
        if position >= width {
            return Err(GeneralisationRefusal::InvalidSchedule {
                width,
                detail: format!("index {position} out of range"),
            });
        }
        if seen[position] {
            return Err(GeneralisationRefusal::InvalidSchedule {
                width,
                detail: format!("duplicate index {position}"),
            });
        }
        seen[position] = true;
    }
    Ok(())
}

fn rename_symbol(
    symbol: &str,
    renaming: &BTreeMap<String, String>,
) -> Result<String, GeneralisationRefusal> {
    let mut chars = symbol.chars();
    let Some(prefix) = chars.next() else {
        return Err(GeneralisationRefusal::InvalidSymbol {
            symbol: symbol.to_string(),
        });
    };
    if !matches!(prefix, 'a' | 'b' | 'r' | 'k') {
        return Err(GeneralisationRefusal::InvalidSymbol {
            symbol: symbol.to_string(),
        });
    }
    let rest: String = chars.collect();
    if rest.is_empty() || !rest.chars().all(|ch| ch.is_ascii_digit()) {
        return Err(GeneralisationRefusal::InvalidSymbol {
            symbol: symbol.to_string(),
        });
    }
    let key = prefix.to_string();
    match renaming.get(&key) {
        Some(replacement) => Ok(format!("{replacement}{rest}")),
        None => Ok(symbol.to_string()),
    }
}

// ---------------------------------------------------------------------------
// Level 3: parametric instantiation
// ---------------------------------------------------------------------------

/// Admissible modulus policy for parametric instantiations.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ModulusPolicy {
    AnyPositive,
    Odd,
}

impl ModulusPolicy {
    pub fn name(self) -> &'static str {
        match self {
            ModulusPolicy::AnyPositive => "positive",
            ModulusPolicy::Odd => "odd",
        }
    }

    fn check(self, modulus: &BigInt) -> Result<(), GeneralisationRefusal> {
        if modulus.sign() <= 0 {
            return Err(GeneralisationRefusal::InadmissibleModulus {
                modulus: modulus.clone(),
                policy: self.name(),
            });
        }
        if self == ModulusPolicy::Odd && modulus.is_even() {
            return Err(GeneralisationRefusal::InadmissibleModulus {
                modulus: modulus.clone(),
                policy: self.name(),
            });
        }
        Ok(())
    }
}

/// Parametric instantiation of the general telescope for a supplied limb width,
/// constant coefficient and admissible modulus.  The symbolic certificate is
/// the width-generic linear proof; the concrete certificate is an independent
/// instantiation whose fields are checked from exact data.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParametricTelescopeCertificate {
    pub width: usize,
    pub base: BigInt,
    pub coefficient: BigInt,
    pub modulus: BigInt,
    pub modulus_policy: ModulusPolicy,
    pub symbolic: TelescopingLinearCertificate,
    pub concrete: WeightedCarryTelescopeCertificate,
}

impl ParametricTelescopeCertificate {
    pub fn derive(
        base: &BigInt,
        coefficient: &BigInt,
        width: usize,
        modulus: &BigInt,
        policy: ModulusPolicy,
    ) -> Result<Self, GeneralisationRefusal> {
        check_base(base)?;
        if width == 0 {
            return Err(GeneralisationRefusal::EmptyWidth);
        }
        policy.check(modulus)?;
        let symbolic = TelescopingLinearCertificate::derive(base, coefficient, width)?;
        let mut a = Vec::with_capacity(width);
        let mut b = Vec::with_capacity(width);
        let mut carries = Vec::with_capacity(width + 1);
        for index in 0..width {
            let i = index as i64;
            a.push(bi(i + 1));
            b.push(bi(i + 2));
            carries.push(bi(i + 1));
        }
        carries.push(bi(width as i64));
        let concrete = WeightedCarryTelescopeCertificate::derive_from_carries(
            base,
            coefficient,
            &a,
            &b,
            &carries,
        )?;
        let cert = ParametricTelescopeCertificate {
            width,
            base: base.clone(),
            coefficient: coefficient.clone(),
            modulus: modulus.clone(),
            modulus_policy: policy,
            symbolic,
            concrete,
        };
        cert.check()?;
        Ok(cert)
    }

    pub fn check(&self) -> Result<(), GeneralisationRefusal> {
        check_base(&self.base)?;
        if self.width == 0 {
            return Err(GeneralisationRefusal::EmptyWidth);
        }
        self.modulus_policy.check(&self.modulus)?;
        self.symbolic.check()?;
        self.concrete.check()?;
        if self.symbolic.width != self.width
            || self.symbolic.base != self.base
            || self.symbolic.coefficient != self.coefficient
        {
            return Err(GeneralisationRefusal::FieldMismatch {
                identity: "parametric-telescope",
                field: "symbolic parameters",
                expected: format!("{}:{}:{}", self.width, self.base, self.coefficient),
                found: format!(
                    "{}:{}:{}",
                    self.symbolic.width, self.symbolic.base, self.symbolic.coefficient
                ),
            });
        }
        if self.concrete.width != self.width
            || self.concrete.base != self.base
            || self.concrete.coefficient != self.coefficient
        {
            return Err(GeneralisationRefusal::FieldMismatch {
                identity: "parametric-telescope",
                field: "concrete parameters",
                expected: format!("{}:{}:{}", self.width, self.base, self.coefficient),
                found: format!(
                    "{}:{}:{}",
                    self.concrete.width, self.concrete.base, self.concrete.coefficient
                ),
            });
        }
        Ok(())
    }
}

// ---------------------------------------------------------------------------
// Level 4: compositional instantiation
// ---------------------------------------------------------------------------

/// Composition of two independently established telescope segments sharing a
/// boundary carry.  The composed certificate is re-derived and re-checked from
/// the concatenated limb data, not merely asserted.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ComposedTelescopeCertificate {
    pub base: BigInt,
    pub coefficient: BigInt,
    pub split: usize,
    pub first: WeightedCarryTelescopeCertificate,
    pub second: WeightedCarryTelescopeCertificate,
    pub composition_power: BigInt,
    pub composed: WeightedCarryTelescopeCertificate,
}

impl ComposedTelescopeCertificate {
    pub fn compose(
        first: WeightedCarryTelescopeCertificate,
        second: WeightedCarryTelescopeCertificate,
    ) -> Result<Self, GeneralisationRefusal> {
        first.check()?;
        second.check()?;
        if first.base != second.base || first.coefficient != second.coefficient {
            return Err(GeneralisationRefusal::CompositionMismatch {
                detail: "segments disagree on base or coefficient".to_string(),
            });
        }
        let shared_first = first
            .carries
            .last()
            .cloned()
            .ok_or(GeneralisationRefusal::EmptyWidth)?;
        let shared_second = second
            .carries
            .first()
            .cloned()
            .ok_or(GeneralisationRefusal::EmptyWidth)?;
        if shared_first != shared_second {
            return Err(GeneralisationRefusal::CompositionMismatch {
                detail: format!(
                    "shared carry mismatch: first terminal {shared_first}, second initial {shared_second}"
                ),
            });
        }
        let mut a = first.a.clone();
        a.extend(second.a.iter().cloned());
        let mut b = first.b.clone();
        b.extend(second.b.iter().cloned());
        let mut r = first.r.clone();
        r.extend(second.r.iter().cloned());
        let mut carries = first.carries.clone();
        carries.extend(second.carries.iter().skip(1).cloned());
        let composed = WeightedCarryTelescopeCertificate::from_parts(
            &first.base,
            &first.coefficient,
            &a,
            &b,
            &r,
            &carries,
        )?;
        composed.check()?;
        let composition_power = first.base.pow_u64(first.width as u64);
        let cert = ComposedTelescopeCertificate {
            base: first.base.clone(),
            coefficient: first.coefficient.clone(),
            split: first.width,
            first,
            second,
            composition_power,
            composed,
        };
        cert.check()?;
        Ok(cert)
    }

    pub fn check(&self) -> Result<(), GeneralisationRefusal> {
        self.first.check()?;
        self.second.check()?;
        self.composed.check()?;
        if self.first.base != self.base
            || self.second.base != self.base
            || self.composed.base != self.base
            || self.first.coefficient != self.coefficient
            || self.second.coefficient != self.coefficient
            || self.composed.coefficient != self.coefficient
        {
            return Err(GeneralisationRefusal::CompositionMismatch {
                detail: "composed parameters disagree with segments".to_string(),
            });
        }
        if self.split != self.first.width
            || self.composed.width != self.first.width + self.second.width
        {
            return Err(GeneralisationRefusal::CompositionMismatch {
                detail: format!(
                    "split {} / width {} inconsistent with segment widths {} + {}",
                    self.split, self.composed.width, self.first.width, self.second.width
                ),
            });
        }
        let expected_power = self.base.pow_u64(self.split as u64);
        if self.composition_power != expected_power {
            return Err(GeneralisationRefusal::FieldMismatch {
                identity: "composed-telescope",
                field: "composition_power",
                expected: expected_power.to_string(),
                found: self.composition_power.to_string(),
            });
        }
        if self.first.carries.last() != self.second.carries.first() {
            return Err(GeneralisationRefusal::CompositionMismatch {
                detail: "shared carry endpoints no longer match".to_string(),
            });
        }
        // Check the composed limb data is exactly the concatenation.
        if self.composed.a.len() != self.first.width + self.second.width {
            return Err(GeneralisationRefusal::CompositionMismatch {
                detail: "composed limb count mismatch".to_string(),
            });
        }
        for index in 0..self.first.width {
            if self.composed.a[index] != self.first.a[index]
                || self.composed.b[index] != self.first.b[index]
                || self.composed.r[index] != self.first.r[index]
            {
                return Err(GeneralisationRefusal::CompositionMismatch {
                    detail: format!("first segment limb {index} differs in composition"),
                });
            }
        }
        for index in 0..self.second.width {
            let target = self.first.width + index;
            if self.composed.a[target] != self.second.a[index]
                || self.composed.b[target] != self.second.b[index]
                || self.composed.r[target] != self.second.r[index]
            {
                return Err(GeneralisationRefusal::CompositionMismatch {
                    detail: format!("second segment limb {index} differs in composition"),
                });
            }
        }
        Ok(())
    }
}

// ---------------------------------------------------------------------------
// Transfer to an existing arithmetic family: compact certificate
// ---------------------------------------------------------------------------

/// Measurement of the generic transfer of the weighted-carry telescope to the
/// existing synthetic compact arithmetic certificate family.  No target,
/// modulus or atom is special-cased; the steps are read from the committed
/// builder and checked by the existing compact checker.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompactTransferMeasurement {
    pub width: usize,
    pub chains: usize,
    pub compact_local_steps: usize,
    pub telescope_checks: usize,
    pub total_weighted_terms: usize,
    pub all_verified: bool,
}

pub fn transfer_compact_certificate(
    width: usize,
) -> Result<CompactTransferMeasurement, GeneralisationRefusal> {
    let certificate =
        build_synthetic_certificate(width).map_err(GeneralisationRefusal::CompactRefused)?;
    check_certificate(&certificate).map_err(GeneralisationRefusal::CompactRefused)?;
    let limb_base = BigInt::from_u128(1u128 << 64);
    let mut telescope_checks = 0usize;
    let mut total_weighted_terms = 0usize;
    for chain in 0..certificate.chains {
        let mut a = Vec::new();
        let mut b = Vec::new();
        let mut r = Vec::new();
        let mut carries = Vec::new();
        let mut expected_carries = Vec::new();
        let mut previous_weight: Option<usize> = None;
        let mut steps_in_chain = 0usize;
        for step in certificate.local_steps.iter() {
            if step.chain != chain {
                continue;
            }
            match previous_weight {
                None if step.before.weight_index != 0 => {
                    return Err(GeneralisationRefusal::CompositionMismatch {
                        detail: format!(
                            "chain {chain} starts at weight {}, expected 0",
                            step.before.weight_index
                        ),
                    });
                }
                Some(previous) if step.before.weight_index != previous + 1 => {
                    return Err(GeneralisationRefusal::CompositionMismatch {
                        detail: format!(
                            "chain {chain} non-consecutive weight {} -> {}",
                            previous, step.before.weight_index
                        ),
                    });
                }
                _ => {}
            }
            previous_weight = Some(step.before.weight_index);
            let left = BigInt::from_u128(step.operation.left as u128);
            let right = BigInt::from_u128(step.operation.right as u128);
            a.push(left.mul(&right));
            b.push(BigInt::from_u128(step.before.word as u128));
            r.push(BigInt::from_u128(step.after.word as u128));
            if steps_in_chain == 0 {
                carries.push(BigInt::from_u128(step.before.carry as u128));
            }
            expected_carries.push(BigInt::from_u128(step.after.carry as u128));
            steps_in_chain += 1;
        }
        if steps_in_chain != width {
            return Err(GeneralisationRefusal::CompositionMismatch {
                detail: format!("chain {chain} has {steps_in_chain} steps, expected {width}"),
            });
        }
        let derived = WeightedCarryTelescopeCertificate::derive_from_data(
            &limb_base,
            &one(),
            &a,
            &b,
            &r,
            carries.first().unwrap_or(&zero()),
        )?;
        derived.check()?;
        let derived_tail: Vec<BigInt> = derived.carries.iter().skip(1).cloned().collect();
        if derived_tail != expected_carries {
            return Err(GeneralisationRefusal::CompositionMismatch {
                detail: format!("chain {chain} derived carries differ from compact boundaries"),
            });
        }
        telescope_checks += 1;
        total_weighted_terms += 3 * width + 2;
    }
    Ok(CompactTransferMeasurement {
        width,
        chains: certificate.chains,
        compact_local_steps: certificate.local_steps.len(),
        telescope_checks,
        total_weighted_terms,
        all_verified: true,
    })
}

// ---------------------------------------------------------------------------
// Reuse-level ledger and measured report
// ---------------------------------------------------------------------------

/// The four reuse levels and their measured status for this worktree.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReuseLevelEntry {
    pub level: &'static str,
    pub implemented: bool,
    pub scope: &'static str,
    pub measured_instances: usize,
}

pub const REUSE_LEVELS: [(&str, &str); 4] = [
    (
        "instance",
        "concrete exact WeightedCarryTelescopeCertificate for supplied limb values",
    ),
    (
        "structural",
        "role/register renaming and schedule-order transfer of the symbolic linear certificate",
    ),
    (
        "parametric",
        "width/base/coefficient/modulus-policy parametric instantiation with independent concrete re-check",
    ),
    (
        "compositional",
        "composition of two independently verified telescope segments sharing a boundary carry",
    ),
];

pub fn reuse_level_ledger(measured_widths: usize) -> Vec<ReuseLevelEntry> {
    REUSE_LEVELS
        .iter()
        .map(|(level, scope)| ReuseLevelEntry {
            level,
            implemented: true,
            scope,
            measured_instances: measured_widths,
        })
        .collect()
}

pub const MEASUREMENT_WIDTHS: &[usize] = &[2, 3, 4, 5, 6, 7, 8, 9];

/// Deterministic measured report for the four reuse levels, the telescoping
/// identity at widths 2..9, sizes/intermediate counts and the compact-family
/// transfer.
pub fn build_measurement_report() -> Result<Json, GeneralisationRefusal> {
    let base = BigInt::from_i64(10);
    let coefficient = BigInt::from_i64(3);
    let modulus = BigInt::from_i64(17);
    let mut widths_json = Vec::new();
    let mut total_symbolic_bytes = 0usize;
    let mut total_concrete_bytes = 0usize;
    let mut total_transfer_steps = 0usize;
    let mut total_telescope_checks = 0usize;
    for &width in MEASUREMENT_WIDTHS {
        let symbolic = TelescopingLinearCertificate::derive(&base, &coefficient, width)?;
        symbolic.check()?;
        let mut renaming = BTreeMap::new();
        renaming.insert("a".to_string(), "u".to_string());
        renaming.insert("b".to_string(), "v".to_string());
        renaming.insert("r".to_string(), "w".to_string());
        renaming.insert("k".to_string(), "c".to_string());
        let schedule: Vec<usize> = (0..width).rev().collect();
        let structural = StructuralTransferCertificate::derive(
            &base,
            &coefficient,
            width,
            &renaming,
            &schedule,
        )?;
        structural.check()?;
        let parametric = ParametricTelescopeCertificate::derive(
            &base,
            &coefficient,
            width,
            &modulus,
            ModulusPolicy::Odd,
        )?;
        parametric.check()?;
        let split = (width / 2).max(1);
        let mut a1 = Vec::new();
        let mut b1 = Vec::new();
        let mut c1 = Vec::new();
        c1.push(bi(0));
        for i in 0..split {
            let idx = i as i64;
            a1.push(bi(idx + 1));
            b1.push(bi(idx + 2));
            c1.push(bi(idx + 1));
        }
        let first = WeightedCarryTelescopeCertificate::derive_from_carries(
            &base,
            &coefficient,
            &a1,
            &b1,
            &c1,
        )?;
        let mut a2 = Vec::new();
        let mut b2 = Vec::new();
        let mut c2 = Vec::new();
        c2.push(bi(split as i64));
        for i in 0..(width - split) {
            let idx = (split + i) as i64;
            a2.push(bi(idx + 1));
            b2.push(bi(idx + 2));
            c2.push(bi(idx + 1));
        }
        let second = WeightedCarryTelescopeCertificate::derive_from_carries(
            &base,
            &coefficient,
            &a2,
            &b2,
            &c2,
        )?;
        let composed = ComposedTelescopeCertificate::compose(first, second)?;
        composed.check()?;
        let transfer = transfer_compact_certificate(width)?;
        let concrete = &parametric.concrete;
        concrete.check()?;
        let symbolic_bytes = symbolic.canonical_bytes();
        let concrete_bytes = concrete.canonical_bytes();
        total_symbolic_bytes += symbolic_bytes;
        total_concrete_bytes += concrete_bytes;
        total_transfer_steps += transfer.compact_local_steps;
        total_telescope_checks += 1;
        widths_json.push(Json::object([
            ("width", Json::UInt(width as u64)),
            ("local_equations", Json::UInt(concrete.width as u64)),
            ("carries", Json::UInt(concrete.carries.len() as u64)),
            (
                "intermediate_carries_cancelled",
                Json::UInt(symbolic.intermediate_carries_cancelled as u64),
            ),
            ("weighted_terms", Json::UInt((3 * width + 2) as u64)),
            ("symbolic_terms", Json::UInt(symbolic.target.len() as u64)),
            (
                "symbolic_canonical_bytes",
                Json::UInt(symbolic_bytes as u64),
            ),
            (
                "concrete_canonical_bytes",
                Json::UInt(concrete_bytes as u64),
            ),
            ("instance_verified", Json::Bool(true)),
            (
                "structural_verified",
                Json::Bool(structural.check().is_ok()),
            ),
            (
                "parametric_verified",
                Json::Bool(parametric.check().is_ok()),
            ),
            (
                "compositional_verified",
                Json::Bool(composed.check().is_ok()),
            ),
            ("composition_split", Json::UInt(composed.split as u64)),
            (
                "compact_transfer_chains",
                Json::UInt(transfer.chains as u64),
            ),
            (
                "compact_transfer_local_steps",
                Json::UInt(transfer.compact_local_steps as u64),
            ),
            (
                "compact_transfer_telescope_checks",
                Json::UInt(transfer.telescope_checks as u64),
            ),
            (
                "compact_transfer_weighted_terms",
                Json::UInt(transfer.total_weighted_terms as u64),
            ),
        ]));
    }
    let ledger = reuse_level_ledger(MEASUREMENT_WIDTHS.len());
    let ledger_json = Json::Arr(
        ledger
            .iter()
            .map(|entry| {
                Json::object([
                    ("level", Json::Str(entry.level.to_string())),
                    ("implemented", Json::Bool(entry.implemented)),
                    ("scope", Json::Str(entry.scope.to_string())),
                    (
                        "measured_instances",
                        Json::UInt(entry.measured_instances as u64),
                    ),
                ])
            })
            .collect(),
    );
    Ok(Json::object([
        (
            "schema",
            Json::Str("tekmerion.t11-125-2-generalisation-measurement/1".to_string()),
        ),
        (
            "method",
            Json::Str(
                "exact BigInt arithmetic and exact integer-coefficient symbolic linear certificates; canonical JSON byte accounting over Rust values; not RSS and not a HOL kernel proof"
                    .to_string(),
            ),
        ),
        ("base", Json::Str(base.to_string())),
        ("coefficient", Json::Str(coefficient.to_string())),
        ("modulus", Json::Str(modulus.to_string())),
        (
            "width_min",
            Json::UInt(MEASUREMENT_WIDTHS[0] as u64),
        ),
        (
            "width_max",
            Json::UInt(MEASUREMENT_WIDTHS[MEASUREMENT_WIDTHS.len() - 1] as u64),
        ),
        (
            "widths_checked",
            Json::Arr(
                MEASUREMENT_WIDTHS
                    .iter()
                    .map(|w| Json::UInt(*w as u64))
                    .collect(),
            ),
        ),
        ("reuse_levels", ledger_json),
        ("results", Json::Arr(widths_json)),
        (
            "totals",
            Json::object([
                ("width_count", Json::UInt(MEASUREMENT_WIDTHS.len() as u64)),
                ("telescope_checks", Json::UInt(total_telescope_checks as u64)),
                (
                    "symbolic_canonical_bytes",
                    Json::UInt(total_symbolic_bytes as u64),
                ),
                (
                    "concrete_canonical_bytes",
                    Json::UInt(total_concrete_bytes as u64),
                ),
                (
                    "compact_transfer_local_steps",
                    Json::UInt(total_transfer_steps as u64),
                ),
            ]),
        ),
    ]))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn telescope_identity_holds_at_widths_two_to_nine() {
        for width in 2..=9 {
            let symbolic =
                TelescopingLinearCertificate::derive(&bi(10), &bi(3), width).expect("symbolic");
            symbolic.check().expect("symbolic check");
            let transfer = transfer_compact_certificate(width).expect("transfer");
            assert!(transfer.all_verified);
        }
    }

    #[test]
    fn composition_refuses_mismatched_shared_carry() {
        let base = bi(10);
        let coeff = bi(1);
        let a1 = vec![bi(1), bi(2)];
        let b1 = vec![bi(3), bi(4)];
        let c1 = vec![bi(0), bi(1), bi(2)];
        let first =
            WeightedCarryTelescopeCertificate::derive_from_carries(&base, &coeff, &a1, &b1, &c1)
                .expect("first");
        let a2 = vec![bi(5)];
        let b2 = vec![bi(6)];
        let c2 = vec![bi(7), bi(1)];
        let second =
            WeightedCarryTelescopeCertificate::derive_from_carries(&base, &coeff, &a2, &b2, &c2)
                .expect("second");
        assert!(matches!(
            ComposedTelescopeCertificate::compose(first, second),
            Err(GeneralisationRefusal::CompositionMismatch { .. })
        ));
    }
}

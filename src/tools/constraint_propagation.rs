//! Unified certified constraint-propagation engine (T11.127.9).
//!
//! **Not on the verdict path.** Native Rust prototype over domains:
//! binary, integer/divisibility, interval, affine, modular, polynomial,
//! quotient and conditional. Every derived fact carries a compact derivation
//! rule (`Asserted` for inputs; a typed rule with premise fact ids otherwise)
//! that is independently checkable by [`check_derivation`]. The engine:
//!
//! * propagates facts incrementally to a fixed point with bounded iterations;
//! * eliminates determined variables by exact affine substitution;
//! * detects contradictions as exact obstructions and classifies them through
//!   the T11.127.8 DSFB hook (`obstruction_domains::classify_evidence`);
//! * refuses uncertifiable steps fail-closed instead of silently pruning.
//!
//! It reuses exact `BigInt`, `quotient_calculus::DivisionCertificate` /
//! `floor_division`, and `certificate_ir::IrNodeKind` names for the compact
//! derivations. It is not HOL Light/production wiring and makes no kernel claim.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use crate::tools::arith_derive::{BasePoly, CarryGraph, LinearEquation, MaddRelations};
use crate::tools::big_math::BigInt;
use crate::tools::certificate_ir::IrNodeKind;
use crate::tools::construction_context::{sha256_hex, ConstructionContext};
use crate::tools::derive::Step;
use crate::tools::json::{self, Json};
use crate::tools::obstruction_domains::{self, ClassifierError, DomainClass, ObstructionEvidence};
use crate::tools::quotient_calculus::{self, DivisionCertificate};

pub const SCHEMA: &str = "tekmerion.constraint-propagation/1";
pub const TASK: &str = "T11.127.9";
const MAX_ITERATIONS: usize = 256;
const MAX_FACTS: usize = 4096;

fn bi(value: i64) -> BigInt {
    BigInt::from_i64(value)
}

fn one() -> BigInt {
    BigInt::one()
}

fn zero() -> BigInt {
    BigInt::zero()
}

/// Exact affine relation: `sum(coeff_i * x_i) + constant REL 0`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum AffineRel {
    Eq,
    Le,
    Ge,
}

impl AffineRel {
    pub fn token(self) -> &'static str {
        match self {
            AffineRel::Eq => "eq",
            AffineRel::Le => "le",
            AffineRel::Ge => "ge",
        }
    }
}

/// Exact mathematical fact in one of the eight domains.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DomainFact {
    Binary {
        var: String,
    },
    Value {
        var: String,
        value: BigInt,
    },
    Interval {
        var: String,
        lo: BigInt,
        hi: BigInt,
    },
    Divisibility {
        var: String,
        divisor: BigInt,
    },
    Affine {
        lhs: BTreeMap<String, BigInt>,
        constant: BigInt,
        relation: AffineRel,
    },
    Congruence {
        var: String,
        modulus: BigInt,
        residue: BigInt,
    },
    ProductInterval {
        x: String,
        y: String,
        z: String,
    },
    QuotientRelation {
        dividend: String,
        divisor: String,
        quotient: String,
        remainder: String,
    },
    ConditionalValue {
        flag: String,
        target: String,
        when_true: BigInt,
        when_false: BigInt,
    },
}

impl DomainFact {
    pub fn domain_token(&self) -> &'static str {
        match self {
            DomainFact::Binary { .. } => "binary",
            DomainFact::Value { .. } => "value",
            DomainFact::Interval { .. } => "interval",
            DomainFact::Divisibility { .. } => "integer_divisibility",
            DomainFact::Affine { .. } => "affine",
            DomainFact::Congruence { .. } => "modular",
            DomainFact::ProductInterval { .. } => "polynomial",
            DomainFact::QuotientRelation { .. } => "quotient",
            DomainFact::ConditionalValue { .. } => "conditional",
        }
    }

    pub fn signature(&self) -> String {
        format!("{self:?}")
    }

    pub fn to_json(&self) -> Json {
        let mut map = vec![("kind", Json::Str(self.domain_token().to_string()))];
        match self {
            DomainFact::Binary { var } => map.push(("var", Json::Str(var.clone()))),
            DomainFact::Value { var, value } => {
                map.push(("var", Json::Str(var.clone())));
                map.push(("value", Json::Str(value.to_string())));
            }
            DomainFact::Interval { var, lo, hi } => {
                map.push(("var", Json::Str(var.clone())));
                map.push(("lo", Json::Str(lo.to_string())));
                map.push(("hi", Json::Str(hi.to_string())));
            }
            DomainFact::Divisibility { var, divisor } => {
                map.push(("var", Json::Str(var.clone())));
                map.push(("divisor", Json::Str(divisor.to_string())));
            }
            DomainFact::Affine {
                lhs,
                constant,
                relation,
            } => {
                map.push((
                    "lhs",
                    Json::Obj(
                        lhs.iter()
                            .map(|(k, v)| (k.clone(), Json::Str(v.to_string())))
                            .collect(),
                    ),
                ));
                map.push(("constant", Json::Str(constant.to_string())));
                map.push(("relation", Json::Str(relation.token().to_string())));
            }
            DomainFact::Congruence {
                var,
                modulus,
                residue,
            } => {
                map.push(("var", Json::Str(var.clone())));
                map.push(("modulus", Json::Str(modulus.to_string())));
                map.push(("residue", Json::Str(residue.to_string())));
            }
            DomainFact::ProductInterval { x, y, z } => {
                map.push(("x", Json::Str(x.clone())));
                map.push(("y", Json::Str(y.clone())));
                map.push(("z", Json::Str(z.clone())));
            }
            DomainFact::QuotientRelation {
                dividend,
                divisor,
                quotient,
                remainder,
            } => {
                map.push(("dividend", Json::Str(dividend.clone())));
                map.push(("divisor", Json::Str(divisor.clone())));
                map.push(("quotient", Json::Str(quotient.clone())));
                map.push(("remainder", Json::Str(remainder.clone())));
            }
            DomainFact::ConditionalValue {
                flag,
                target,
                when_true,
                when_false,
            } => {
                map.push(("flag", Json::Str(flag.clone())));
                map.push(("target", Json::Str(target.clone())));
                map.push(("when_true", Json::Str(when_true.to_string())));
                map.push(("when_false", Json::Str(when_false.to_string())));
            }
        }
        Json::object(map)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum QuotientPart {
    Quotient,
    Remainder,
}

impl QuotientPart {
    fn token(self) -> &'static str {
        match self {
            QuotientPart::Quotient => "quotient",
            QuotientPart::Remainder => "remainder",
        }
    }
}

/// Compact independently checkable derivation rule for a fact.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DerivationRule {
    Asserted {
        label: String,
    },
    BinaryToInterval {
        binary_id: String,
    },
    ValueToInterval {
        value_id: String,
    },
    IntervalIntersection {
        interval_ids: Vec<String>,
    },
    DivisibilityInterval {
        division_id: String,
        interval_id: String,
    },
    DivisibilityCombine {
        first_id: String,
        second_id: String,
    },
    AffineValue {
        affine_id: String,
        value_ids: Vec<String>,
        var: String,
    },
    AffineInterval {
        affine_id: String,
        interval_ids: Vec<String>,
        var: String,
    },
    AffineSubstitute {
        affine_id: String,
        value_id: String,
        var: String,
    },
    CongruenceCombine {
        first_id: String,
        second_id: String,
    },
    CongruenceTightenInterval {
        congruence_id: String,
        interval_id: String,
    },
    CongruenceDeterminesValue {
        congruence_id: String,
        interval_id: String,
    },
    ProductValue {
        product_id: String,
        x_value_id: String,
        y_value_id: String,
    },
    ProductIntervalPropagation {
        product_id: String,
        x_interval_id: String,
        y_interval_id: String,
    },
    QuotientValue {
        relation_id: String,
        dividend_value_id: String,
        divisor_value_id: String,
        part: QuotientPart,
    },
    QuotientBounds {
        relation_id: String,
        dividend_interval_id: String,
        divisor_value_id: String,
        part: QuotientPart,
    },
    ConditionalBranch {
        conditional_id: String,
        flag_value_id: String,
    },
    ConditionalRange {
        conditional_id: String,
    },
    ConditionalBackward {
        conditional_id: String,
        target_value_id: String,
    },
}

impl DerivationRule {
    pub fn kind_token(&self) -> &'static str {
        match self {
            DerivationRule::Asserted { .. } => "asserted",
            DerivationRule::BinaryToInterval { .. } => "binary_to_interval",
            DerivationRule::ValueToInterval { .. } => "value_to_interval",
            DerivationRule::IntervalIntersection { .. } => "interval_intersection",
            DerivationRule::DivisibilityInterval { .. } => "divisibility_interval",
            DerivationRule::DivisibilityCombine { .. } => "divisibility_combine",
            DerivationRule::AffineValue { .. } => "affine_value",
            DerivationRule::AffineInterval { .. } => "affine_interval",
            DerivationRule::AffineSubstitute { .. } => "affine_substitute",
            DerivationRule::CongruenceCombine { .. } => "congruence_combine",
            DerivationRule::CongruenceTightenInterval { .. } => "congruence_tighten_interval",
            DerivationRule::CongruenceDeterminesValue { .. } => "congruence_determines_value",
            DerivationRule::ProductValue { .. } => "product_value",
            DerivationRule::ProductIntervalPropagation { .. } => "product_interval",
            DerivationRule::QuotientValue { .. } => "quotient_value",
            DerivationRule::QuotientBounds { .. } => "quotient_bounds",
            DerivationRule::ConditionalBranch { .. } => "conditional_branch",
            DerivationRule::ConditionalRange { .. } => "conditional_range",
            DerivationRule::ConditionalBackward { .. } => "conditional_backward",
        }
    }

    pub fn premise_ids(&self) -> Vec<String> {
        match self {
            DerivationRule::Asserted { .. } => vec![],
            DerivationRule::BinaryToInterval { binary_id } => vec![binary_id.clone()],
            DerivationRule::ValueToInterval { value_id } => vec![value_id.clone()],
            DerivationRule::IntervalIntersection { interval_ids } => interval_ids.clone(),
            DerivationRule::DivisibilityInterval {
                division_id,
                interval_id,
            } => vec![division_id.clone(), interval_id.clone()],
            DerivationRule::DivisibilityCombine {
                first_id,
                second_id,
            } => {
                vec![first_id.clone(), second_id.clone()]
            }
            DerivationRule::AffineValue {
                affine_id,
                value_ids,
                ..
            } => {
                let mut ids = vec![affine_id.clone()];
                ids.extend(value_ids.iter().cloned());
                ids
            }
            DerivationRule::AffineInterval {
                affine_id,
                interval_ids,
                ..
            } => {
                let mut ids = vec![affine_id.clone()];
                ids.extend(interval_ids.iter().cloned());
                ids
            }
            DerivationRule::AffineSubstitute {
                affine_id,
                value_id,
                ..
            } => vec![affine_id.clone(), value_id.clone()],
            DerivationRule::CongruenceCombine {
                first_id,
                second_id,
            } => {
                vec![first_id.clone(), second_id.clone()]
            }
            DerivationRule::CongruenceTightenInterval {
                congruence_id,
                interval_id,
            } => vec![congruence_id.clone(), interval_id.clone()],
            DerivationRule::CongruenceDeterminesValue {
                congruence_id,
                interval_id,
            } => vec![congruence_id.clone(), interval_id.clone()],
            DerivationRule::ProductValue {
                product_id,
                x_value_id,
                y_value_id,
            } => vec![product_id.clone(), x_value_id.clone(), y_value_id.clone()],
            DerivationRule::ProductIntervalPropagation {
                product_id,
                x_interval_id,
                y_interval_id,
            } => vec![
                product_id.clone(),
                x_interval_id.clone(),
                y_interval_id.clone(),
            ],
            DerivationRule::QuotientValue {
                relation_id,
                dividend_value_id,
                divisor_value_id,
                ..
            } => vec![
                relation_id.clone(),
                dividend_value_id.clone(),
                divisor_value_id.clone(),
            ],
            DerivationRule::QuotientBounds {
                relation_id,
                dividend_interval_id,
                divisor_value_id,
                ..
            } => vec![
                relation_id.clone(),
                dividend_interval_id.clone(),
                divisor_value_id.clone(),
            ],
            DerivationRule::ConditionalBranch {
                conditional_id,
                flag_value_id,
            } => vec![conditional_id.clone(), flag_value_id.clone()],
            DerivationRule::ConditionalRange { conditional_id } => {
                vec![conditional_id.clone()]
            }
            DerivationRule::ConditionalBackward {
                conditional_id,
                target_value_id,
            } => vec![conditional_id.clone(), target_value_id.clone()],
        }
    }

    pub fn ir_kind(&self) -> IrNodeKind {
        match self {
            DerivationRule::Asserted { .. } => IrNodeKind::Instantiation,
            DerivationRule::BinaryToInterval { .. } => IrNodeKind::RangePreservation,
            DerivationRule::ValueToInterval { .. } => IrNodeKind::RangePreservation,
            DerivationRule::IntervalIntersection { .. } => IrNodeKind::RangePreservation,
            DerivationRule::DivisibilityInterval { .. } => IrNodeKind::RangePreservation,
            DerivationRule::DivisibilityCombine { .. } => IrNodeKind::Composition,
            DerivationRule::AffineValue { .. } => IrNodeKind::LinearCombination,
            DerivationRule::AffineInterval { .. } => IrNodeKind::Inequality,
            DerivationRule::AffineSubstitute { .. } => IrNodeKind::Instantiation,
            DerivationRule::CongruenceCombine { .. } => IrNodeKind::Congruence,
            DerivationRule::CongruenceTightenInterval { .. } => IrNodeKind::Inequality,
            DerivationRule::CongruenceDeterminesValue { .. } => IrNodeKind::Congruence,
            DerivationRule::ProductValue { .. } => IrNodeKind::ProductIdentity,
            DerivationRule::ProductIntervalPropagation { .. } => IrNodeKind::RangePreservation,
            DerivationRule::QuotientValue { .. } => IrNodeKind::QuotientBound,
            DerivationRule::QuotientBounds { .. } => IrNodeKind::QuotientBound,
            DerivationRule::ConditionalBranch { .. } => IrNodeKind::Instantiation,
            DerivationRule::ConditionalRange { .. } => IrNodeKind::RangePreservation,
            DerivationRule::ConditionalBackward { .. } => IrNodeKind::Composition,
        }
    }
}

/// A fact plus its derivation.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DerivedFact {
    pub id: String,
    pub fact: DomainFact,
    pub rule: DerivationRule,
}

impl DerivedFact {
    pub fn to_json(&self) -> Json {
        Json::object([
            ("id", Json::Str(self.id.clone())),
            ("fact", self.fact.to_json()),
            ("rule", Json::Str(self.rule.kind_token().to_string())),
            (
                "ir_node_kind",
                Json::Str(self.rule.ir_kind().name().to_string()),
            ),
            (
                "premises",
                Json::Arr(self.rule.premise_ids().into_iter().map(Json::Str).collect()),
            ),
        ])
    }
}

/// Build an asserted input fact.
pub fn asserted(id: &str, fact: DomainFact) -> DerivedFact {
    DerivedFact {
        id: id.to_string(),
        fact,
        rule: DerivationRule::Asserted {
            label: id.to_string(),
        },
    }
}

/// Typed propagation refusal/error.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PropagationError {
    MalformedInput { id: String, detail: String },
    DuplicateFactId { id: String },
    DerivationMismatch { fact_id: String, detail: String },
    UncertifiableStep { fact_id: String, detail: String },
    MissingPremise { fact_id: String, premise: String },
    StepLimitExceeded { detail: String },
    DsfbHook(ClassifierError),
}

impl fmt::Display for PropagationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            PropagationError::MalformedInput { id, detail } => {
                write!(f, "malformed input fact {id:?}: {detail}")
            }
            PropagationError::DuplicateFactId { id } => write!(f, "duplicate fact id {id:?}"),
            PropagationError::DerivationMismatch { fact_id, detail } => {
                write!(f, "derivation mismatch for {fact_id:?}: {detail}")
            }
            PropagationError::UncertifiableStep { fact_id, detail } => {
                write!(f, "uncertifiable step for {fact_id:?}: {detail}")
            }
            PropagationError::MissingPremise { fact_id, premise } => {
                write!(f, "fact {fact_id:?} references missing premise {premise:?}")
            }
            PropagationError::StepLimitExceeded { detail } => {
                write!(f, "propagation step limit exceeded: {detail}")
            }
            PropagationError::DsfbHook(error) => {
                write!(f, "DSFB classification hook failed: {error}")
            }
        }
    }
}

impl std::error::Error for PropagationError {}

impl From<ClassifierError> for PropagationError {
    fn from(error: ClassifierError) -> PropagationError {
        PropagationError::DsfbHook(error)
    }
}

fn err<T>(error: PropagationError) -> Result<T, PropagationError> {
    Err(error)
}

// ---------------------------------------------------------------------------
// Exact arithmetic helpers
// ---------------------------------------------------------------------------

fn floor_div(a: &BigInt, b: &BigInt) -> BigInt {
    a.div_rem_floor(b).0
}

fn ceil_div_pos(a: &BigInt, b: &BigInt) -> BigInt {
    // b > 0; ceil(a/b) = -floor(-a/b)
    a.neg().div_rem_floor(b).0.neg()
}

fn floor_mod(a: &BigInt, b: &BigInt) -> BigInt {
    a.div_rem_floor(b).1
}

fn gcd(a: &BigInt, b: &BigInt) -> BigInt {
    a.gcd_value(b)
}

fn max_big(a: &BigInt, b: &BigInt) -> BigInt {
    if a >= b {
        a.clone()
    } else {
        b.clone()
    }
}

fn min_big(a: &BigInt, b: &BigInt) -> BigInt {
    if a <= b {
        a.clone()
    } else {
        b.clone()
    }
}

fn lcm(a: &BigInt, b: &BigInt) -> BigInt {
    if a.is_zero() || b.is_zero() {
        return zero();
    }
    let g = gcd(a, b);
    a.abs().div_rem_floor(&g).0.mul(&b.abs())
}

fn extended_gcd(a: &BigInt, b: &BigInt) -> (BigInt, BigInt, BigInt) {
    // Returns (g, x, y) with a*x + b*y = g = gcd(a,b), a,b >= 0.
    let (mut old_r, mut r) = (a.clone(), b.clone());
    let (mut old_s, mut s) = (one(), zero());
    let (mut old_t, mut t) = (zero(), one());
    while !r.is_zero() {
        let q = old_r.div_rem_floor(&r).0;
        let next_r = old_r.sub(&q.mul(&r));
        old_r = r;
        r = next_r;
        let next_s = old_s.sub(&q.mul(&s));
        old_s = s;
        s = next_s;
        let next_t = old_t.sub(&q.mul(&t));
        old_t = t;
        t = next_t;
    }
    (old_r, old_s, old_t)
}

fn mod_inverse(a: &BigInt, m: &BigInt) -> Option<BigInt> {
    if m.sign() <= 0 || m == &one() {
        return Some(zero());
    }
    let a_mod = floor_mod(a, m);
    let (g, x, _) = extended_gcd(&a_mod, m);
    if g != one() {
        return None;
    }
    Some(floor_mod(&x, m))
}

/// Generalized CRT for two congruences `x = r1 (mod m1)`, `x = r2 (mod m2)`,
/// with positive moduli. Returns `None` when incompatible.
fn combine_congruences(
    r1: &BigInt,
    m1: &BigInt,
    r2: &BigInt,
    m2: &BigInt,
) -> Option<(BigInt, BigInt)> {
    if m1.sign() <= 0 || m2.sign() <= 0 {
        return None;
    }
    let g = gcd(m1, m2);
    let diff = r2.sub(r1);
    if !floor_mod(&diff, &g).is_zero() {
        return None;
    }
    let m1g = m1.div_rem_floor(&g).0;
    let m2g = m2.div_rem_floor(&g).0;
    let diffg = diff.div_rem_floor(&g).0;
    let t = if m2g == one() {
        zero()
    } else {
        let inv = mod_inverse(&m1g, &m2g)?;
        floor_mod(&inv.mul(&diffg), &m2g)
    };
    let modulus = m1g.mul(m2);
    let residue = floor_mod(&r1.add(&m1.mul(&t)), &modulus);
    Some((modulus, residue))
}

/// Interval multiplication of two exact integer intervals.
fn interval_mul(alo: &BigInt, ahi: &BigInt, blo: &BigInt, bhi: &BigInt) -> (BigInt, BigInt) {
    let corners = [alo.mul(blo), alo.mul(bhi), ahi.mul(blo), ahi.mul(bhi)];
    let mut lo = corners[0].clone();
    let mut hi = corners[0].clone();
    for value in &corners[1..] {
        if *value < lo {
            lo = value.clone();
        }
        if *value > hi {
            hi = value.clone();
        }
    }
    (lo, hi)
}

fn scale_interval(lo: &BigInt, hi: &BigInt, coeff: &BigInt) -> (BigInt, BigInt) {
    if coeff.sign() >= 0 {
        (lo.mul(coeff), hi.mul(coeff))
    } else {
        (hi.mul(coeff), lo.mul(coeff))
    }
}

fn add_scaled_interval(
    acc_lo: &mut BigInt,
    acc_hi: &mut BigInt,
    lo: &BigInt,
    hi: &BigInt,
    coeff: &BigInt,
) {
    let (c_lo, c_hi) = scale_interval(lo, hi, coeff);
    *acc_lo = acc_lo.add(&c_lo);
    *acc_hi = acc_hi.add(&c_hi);
}

/// Compute the `x_j` interval implied by an affine fact using existing
/// intervals for all variables, intersecting with the current target interval.
fn affine_interval_bound(
    lhs: &BTreeMap<String, BigInt>,
    constant: &BigInt,
    relation: AffineRel,
    var: &str,
    intervals: &BTreeMap<String, (BigInt, BigInt)>,
) -> Option<(BigInt, BigInt)> {
    let coef = lhs.get(var)?;
    if coef.is_zero() {
        return None;
    }
    let (base_lo, base_hi) = intervals.get(var)?.clone();
    let mut rest_lo = constant.clone();
    let mut rest_hi = constant.clone();
    for (name, coefficient) in lhs {
        if name == var {
            continue;
        }
        let (lo, hi) = intervals.get(name)?;
        add_scaled_interval(&mut rest_lo, &mut rest_hi, lo, hi, coefficient);
    }
    let mut lower: Option<BigInt> = None;
    let mut upper: Option<BigInt> = None;
    let apply_le = |lower: &mut Option<BigInt>, upper: &mut Option<BigInt>| {
        // coef*x + rest <= 0
        if coef.sign() > 0 {
            let bound = floor_div(&rest_lo.neg(), coef);
            *upper = Some(match upper.take() {
                Some(existing) => min_big(&existing, &bound),
                None => bound,
            });
        } else {
            let c = coef.neg();
            let bound = ceil_div_pos(&rest_lo, &c);
            *lower = Some(match lower.take() {
                Some(existing) => max_big(&existing, &bound),
                None => bound,
            });
        }
    };
    let apply_ge = |lower: &mut Option<BigInt>, upper: &mut Option<BigInt>| {
        // coef*x + rest >= 0
        if coef.sign() > 0 {
            let bound = ceil_div_pos(&rest_hi.neg(), coef);
            *lower = Some(match lower.take() {
                Some(existing) => max_big(&existing, &bound),
                None => bound,
            });
        } else {
            let c = coef.neg();
            let bound = floor_div(&rest_hi, &c);
            *upper = Some(match upper.take() {
                Some(existing) => min_big(&existing, &bound),
                None => bound,
            });
        }
    };
    match relation {
        AffineRel::Eq => {
            // Eq gives both <=0 and >=0.
            apply_le(&mut lower, &mut upper);
            apply_ge(&mut lower, &mut upper);
        }
        AffineRel::Le => apply_le(&mut lower, &mut upper),
        AffineRel::Ge => apply_ge(&mut lower, &mut upper),
    }
    let new_lo = lower.map(|v| max_big(&v, &base_lo)).unwrap_or(base_lo);
    let new_hi = upper.map(|v| min_big(&v, &base_hi)).unwrap_or(base_hi);
    Some((new_lo, new_hi))
}

fn validate_fact(fact: &DomainFact) -> Result<(), String> {
    match fact {
        DomainFact::Binary { var } => {
            if var.trim().is_empty() {
                return Err("binary variable name is empty".to_string());
            }
        }
        DomainFact::Value { var, .. } => {
            if var.trim().is_empty() {
                return Err("value variable name is empty".to_string());
            }
        }
        DomainFact::Interval { var, lo, hi } => {
            if var.trim().is_empty() {
                return Err("interval variable name is empty".to_string());
            }
            if lo > hi {
                return Err(format!("interval [{lo}, {hi}] is empty"));
            }
        }
        DomainFact::Divisibility { var, divisor } => {
            if var.trim().is_empty() {
                return Err("divisibility variable name is empty".to_string());
            }
            if divisor.sign() <= 0 {
                return Err(format!("divisor {divisor} must be positive"));
            }
        }
        DomainFact::Affine { lhs, .. } => {
            for (name, coefficient) in lhs {
                if name.trim().is_empty() {
                    return Err("affine variable name is empty".to_string());
                }
                if coefficient.is_zero() {
                    return Err(format!("affine coefficient for {name:?} is zero"));
                }
            }
        }
        DomainFact::Congruence {
            var,
            modulus,
            residue,
        } => {
            if var.trim().is_empty() {
                return Err("congruence variable name is empty".to_string());
            }
            if modulus.sign() <= 0 {
                return Err(format!("modulus {modulus} must be positive"));
            }
            if residue.sign() < 0 || residue >= modulus {
                return Err(format!(
                    "residue {residue} is not normalised in [0, {modulus})"
                ));
            }
        }
        DomainFact::ProductInterval { x, y, z } => {
            if x.trim().is_empty() || y.trim().is_empty() || z.trim().is_empty() {
                return Err("product variable name is empty".to_string());
            }
        }
        DomainFact::QuotientRelation {
            dividend,
            divisor,
            quotient,
            remainder,
        } => {
            if dividend.trim().is_empty()
                || divisor.trim().is_empty()
                || quotient.trim().is_empty()
                || remainder.trim().is_empty()
            {
                return Err("quotient relation variable name is empty".to_string());
            }
        }
        DomainFact::ConditionalValue { flag, target, .. } => {
            if flag.trim().is_empty() || target.trim().is_empty() {
                return Err("conditional variable name is empty".to_string());
            }
        }
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// Independent derivation checker
// ---------------------------------------------------------------------------

fn fact_by_id<'a>(
    map: &BTreeMap<String, &'a DerivedFact>,
    id: &str,
    owner: &str,
) -> Result<&'a DerivedFact, PropagationError> {
    map.get(id)
        .copied()
        .ok_or_else(|| PropagationError::MissingPremise {
            fact_id: owner.to_string(),
            premise: id.to_string(),
        })
}

fn mismatch<T>(fact_id: &str, detail: impl Into<String>) -> Result<T, PropagationError> {
    err(PropagationError::DerivationMismatch {
        fact_id: fact_id.to_string(),
        detail: detail.into(),
    })
}

fn pick_interval<'a>(
    map: &BTreeMap<String, &'a DerivedFact>,
    id: &str,
    owner: &str,
) -> Result<(&'a str, &'a BigInt, &'a BigInt), PropagationError> {
    let fact = fact_by_id(map, id, owner)?;
    match &fact.fact {
        DomainFact::Interval { var, lo, hi } => Ok((var.as_str(), lo, hi)),
        other => mismatch(
            owner,
            format!(
                "premise {id} is {}, expected Interval",
                other.domain_token()
            ),
        ),
    }
}

/// Independently check one derivation against the supplied fact list.
/// Premises must exist in `facts`; `fact` itself need not be present.
pub fn check_derivation(fact: &DerivedFact, facts: &[DerivedFact]) -> Result<(), PropagationError> {
    let mut map: BTreeMap<String, &DerivedFact> = BTreeMap::new();
    for item in facts {
        map.insert(item.id.clone(), item);
    }
    validate_derivation_with_map(fact, &map)
}

fn validate_derivation_with_map(
    fact: &DerivedFact,
    map: &BTreeMap<String, &DerivedFact>,
) -> Result<(), PropagationError> {
    if let Err(detail) = validate_fact(&fact.fact) {
        return err(PropagationError::UncertifiableStep {
            fact_id: fact.id.clone(),
            detail,
        });
    }
    let owner = fact.id.as_str();
    let expected: DomainFact = match &fact.rule {
        DerivationRule::Asserted { .. } => {
            if !fact.rule.premise_ids().is_empty() {
                return mismatch(owner, "asserted fact has premises");
            }
            return Ok(());
        }
        DerivationRule::BinaryToInterval { binary_id } => {
            let premise = fact_by_id(map, binary_id, owner)?;
            match &premise.fact {
                DomainFact::Binary { var } => DomainFact::Interval {
                    var: var.clone(),
                    lo: zero(),
                    hi: one(),
                },
                other => {
                    return mismatch(
                        owner,
                        format!(
                            "premise {binary_id} is {}, expected Binary",
                            other.domain_token()
                        ),
                    )
                }
            }
        }
        DerivationRule::ValueToInterval { value_id } => {
            let premise = fact_by_id(map, value_id, owner)?;
            match &premise.fact {
                DomainFact::Value { var, value } => DomainFact::Interval {
                    var: var.clone(),
                    lo: value.clone(),
                    hi: value.clone(),
                },
                other => {
                    return mismatch(
                        owner,
                        format!(
                            "premise {value_id} is {}, expected Value",
                            other.domain_token()
                        ),
                    )
                }
            }
        }
        DerivationRule::IntervalIntersection { interval_ids } => {
            if interval_ids.is_empty() {
                return mismatch(owner, "interval intersection has no premises");
            }
            let mut var: Option<String> = None;
            let mut lo: Option<BigInt> = None;
            let mut hi: Option<BigInt> = None;
            for id in interval_ids {
                let (v, l, h) = pick_interval(map, id, owner)?;
                if let Some(existing) = &var {
                    if existing != v {
                        return mismatch(owner, "interval intersection mixes variables");
                    }
                } else {
                    var = Some(v.to_string());
                }
                lo = Some(match lo {
                    Some(existing) => max_big(&existing, l),
                    None => l.clone(),
                });
                hi = Some(match hi {
                    Some(existing) => min_big(&existing, h),
                    None => h.clone(),
                });
            }
            let (lo, hi) = (lo.unwrap(), hi.unwrap());
            if lo > hi {
                return mismatch(owner, "interval intersection is empty");
            }
            DomainFact::Interval {
                var: var.unwrap(),
                lo,
                hi,
            }
        }
        DerivationRule::DivisibilityInterval {
            division_id,
            interval_id,
        } => {
            let division = fact_by_id(map, division_id, owner)?;
            let (var, divisor) = match &division.fact {
                DomainFact::Divisibility { var, divisor } => (var.as_str(), divisor),
                other => {
                    return mismatch(
                        owner,
                        format!(
                            "premise {division_id} is {}, expected Divisibility",
                            other.domain_token()
                        ),
                    )
                }
            };
            let (int_var, lo, hi) = pick_interval(map, interval_id, owner)?;
            if int_var != var {
                return mismatch(owner, "divisibility/interval variables differ");
            }
            let lo2 = ceil_div_pos(lo, divisor).mul(divisor);
            let hi2 = floor_div(hi, divisor).mul(divisor);
            if lo2 > hi2 {
                return mismatch(owner, "no multiple of divisor in interval");
            }
            DomainFact::Interval {
                var: var.to_string(),
                lo: lo2,
                hi: hi2,
            }
        }
        DerivationRule::DivisibilityCombine {
            first_id,
            second_id,
        } => {
            let a = fact_by_id(map, first_id, owner)?;
            let b = fact_by_id(map, second_id, owner)?;
            let (var, d1) = match &a.fact {
                DomainFact::Divisibility { var, divisor } => (var.as_str(), divisor),
                other => {
                    return mismatch(
                        owner,
                        format!(
                            "premise {first_id} is {}, expected Divisibility",
                            other.domain_token()
                        ),
                    )
                }
            };
            let (var2, d2) = match &b.fact {
                DomainFact::Divisibility { var, divisor } => (var.as_str(), divisor),
                other => {
                    return mismatch(
                        owner,
                        format!(
                            "premise {second_id} is {}, expected Divisibility",
                            other.domain_token()
                        ),
                    )
                }
            };
            if var != var2 {
                return mismatch(owner, "divisibility premises have different variables");
            }
            DomainFact::Divisibility {
                var: var.to_string(),
                divisor: lcm(d1, d2),
            }
        }
        DerivationRule::AffineValue {
            affine_id,
            value_ids,
            var,
        } => {
            let affine = fact_by_id(map, affine_id, owner)?;
            let (lhs, constant, relation) = match &affine.fact {
                DomainFact::Affine {
                    lhs,
                    constant,
                    relation,
                } => (lhs, constant, *relation),
                other => {
                    return mismatch(
                        owner,
                        format!(
                            "premise {affine_id} is {}, expected Affine",
                            other.domain_token()
                        ),
                    )
                }
            };
            if relation != AffineRel::Eq {
                return mismatch(owner, "AffineValue requires an equality");
            }
            let coef = match lhs.get(var) {
                Some(c) if !c.is_zero() => c,
                _ => return mismatch(owner, "target variable has no nonzero coefficient"),
            };
            let mut values: BTreeMap<String, BigInt> = BTreeMap::new();
            for id in value_ids {
                let premise = fact_by_id(map, id, owner)?;
                match &premise.fact {
                    DomainFact::Value { var: v, value } => {
                        values.insert(v.clone(), value.clone());
                    }
                    other => {
                        return mismatch(
                            owner,
                            format!("premise {id} is {}, expected Value", other.domain_token()),
                        )
                    }
                }
            }
            let mut total = constant.clone();
            for (name, coefficient) in lhs {
                if name == var {
                    continue;
                }
                let Some(value) = values.get(name) else {
                    return mismatch(owner, format!("missing value premise for {name:?}"));
                };
                total = total.add(&coefficient.mul(value));
            }
            let numerator = total.neg();
            let (q, r) = numerator.div_rem_floor(coef);
            if !r.is_zero() {
                return mismatch(owner, "inexact integer division for affine value");
            }
            DomainFact::Value {
                var: var.clone(),
                value: q,
            }
        }
        DerivationRule::AffineInterval {
            affine_id,
            interval_ids,
            var,
        } => {
            let affine = fact_by_id(map, affine_id, owner)?;
            let (lhs, constant, relation) = match &affine.fact {
                DomainFact::Affine {
                    lhs,
                    constant,
                    relation,
                } => (lhs, constant, *relation),
                other => {
                    return mismatch(
                        owner,
                        format!(
                            "premise {affine_id} is {}, expected Affine",
                            other.domain_token()
                        ),
                    )
                }
            };
            let mut intervals: BTreeMap<String, (BigInt, BigInt)> = BTreeMap::new();
            for id in interval_ids {
                let (v, lo, hi) = pick_interval(map, id, owner)?;
                intervals.insert(v.to_string(), (lo.clone(), hi.clone()));
            }
            let Some((new_lo, new_hi)) =
                affine_interval_bound(lhs, constant, relation, var, &intervals)
            else {
                return mismatch(owner, "cannot bound target affine variable");
            };
            if new_lo > new_hi {
                return mismatch(owner, "affine interval tightening is empty");
            }
            DomainFact::Interval {
                var: var.clone(),
                lo: new_lo,
                hi: new_hi,
            }
        }
        DerivationRule::AffineSubstitute {
            affine_id,
            value_id,
            var,
        } => {
            let affine = fact_by_id(map, affine_id, owner)?;
            let value_fact = fact_by_id(map, value_id, owner)?;
            let (lhs, constant, relation) = match &affine.fact {
                DomainFact::Affine {
                    lhs,
                    constant,
                    relation,
                } => (lhs.clone(), constant.clone(), *relation),
                other => {
                    return mismatch(
                        owner,
                        format!(
                            "premise {affine_id} is {}, expected Affine",
                            other.domain_token()
                        ),
                    )
                }
            };
            let value = match &value_fact.fact {
                DomainFact::Value { var: v, value } if v == var => value.clone(),
                _ => return mismatch(owner, "value premise does not bind target variable"),
            };
            let Some(coef) = lhs.get(var).cloned() else {
                return mismatch(owner, "affine fact does not contain substituted variable");
            };
            let mut new_lhs = lhs;
            new_lhs.remove(var);
            let new_constant = constant.add(&coef.mul(&value));
            DomainFact::Affine {
                lhs: new_lhs,
                constant: new_constant,
                relation,
            }
        }
        DerivationRule::CongruenceCombine {
            first_id,
            second_id,
        } => {
            let a = fact_by_id(map, first_id, owner)?;
            let b = fact_by_id(map, second_id, owner)?;
            let (var, r1, m1) = match &a.fact {
                DomainFact::Congruence {
                    var,
                    modulus,
                    residue,
                } => (var.as_str(), residue, modulus),
                other => {
                    return mismatch(
                        owner,
                        format!(
                            "premise {first_id} is {}, expected Congruence",
                            other.domain_token()
                        ),
                    )
                }
            };
            let (var2, r2, m2) = match &b.fact {
                DomainFact::Congruence {
                    var,
                    modulus,
                    residue,
                } => (var.as_str(), residue, modulus),
                other => {
                    return mismatch(
                        owner,
                        format!(
                            "premise {second_id} is {}, expected Congruence",
                            other.domain_token()
                        ),
                    )
                }
            };
            if var != var2 {
                return mismatch(owner, "congruence premises have different variables");
            }
            let Some((modulus, residue)) = combine_congruences(r1, m1, r2, m2) else {
                return mismatch(owner, "congruences are incompatible");
            };
            DomainFact::Congruence {
                var: var.to_string(),
                modulus,
                residue,
            }
        }
        DerivationRule::CongruenceTightenInterval {
            congruence_id,
            interval_id,
        } => {
            let congruence = fact_by_id(map, congruence_id, owner)?;
            let (var, modulus, residue) = match &congruence.fact {
                DomainFact::Congruence {
                    var,
                    modulus,
                    residue,
                } => (var.as_str(), modulus, residue),
                other => {
                    return mismatch(
                        owner,
                        format!(
                            "premise {congruence_id} is {}, expected Congruence",
                            other.domain_token()
                        ),
                    )
                }
            };
            let (i_var, lo, hi) = pick_interval(map, interval_id, owner)?;
            if i_var != var {
                return mismatch(owner, "congruence/interval variables differ");
            }
            let k = ceil_div_pos(&lo.sub(residue), modulus);
            let first = residue.add(&k.mul(modulus));
            let last_k = floor_div(&hi.sub(residue), modulus);
            let last = residue.add(&last_k.mul(modulus));
            if first > last {
                return mismatch(owner, "no value in interval satisfies congruence");
            }
            if first == last {
                return mismatch(owner, "congruence determines a unique value");
            }
            DomainFact::Interval {
                var: var.to_string(),
                lo: first,
                hi: last,
            }
        }
        DerivationRule::CongruenceDeterminesValue {
            congruence_id,
            interval_id,
        } => {
            let congruence = fact_by_id(map, congruence_id, owner)?;
            let (var, modulus, residue) = match &congruence.fact {
                DomainFact::Congruence {
                    var,
                    modulus,
                    residue,
                } => (var.as_str(), modulus, residue),
                other => {
                    return mismatch(
                        owner,
                        format!(
                            "premise {congruence_id} is {}, expected Congruence",
                            other.domain_token()
                        ),
                    )
                }
            };
            let (i_var, lo, hi) = pick_interval(map, interval_id, owner)?;
            if i_var != var {
                return mismatch(owner, "congruence/interval variables differ");
            }
            let k = ceil_div_pos(&lo.sub(residue), modulus);
            let first = residue.add(&k.mul(modulus));
            let last_k = floor_div(&hi.sub(residue), modulus);
            let last = residue.add(&last_k.mul(modulus));
            if first != last {
                return mismatch(owner, "congruence/interval does not determine a value");
            }
            DomainFact::Value {
                var: var.to_string(),
                value: first,
            }
        }
        DerivationRule::ProductValue {
            product_id,
            x_value_id,
            y_value_id,
        } => {
            let product = fact_by_id(map, product_id, owner)?;
            let (x, y, z) = match &product.fact {
                DomainFact::ProductInterval { x, y, z } => (x.as_str(), y.as_str(), z.as_str()),
                other => {
                    return mismatch(
                        owner,
                        format!(
                            "premise {product_id} is {}, expected ProductInterval",
                            other.domain_token()
                        ),
                    )
                }
            };
            let xv = match &fact_by_id(map, x_value_id, owner)?.fact {
                DomainFact::Value { var, value } if var == x => value.clone(),
                _ => return mismatch(owner, "x value premise does not bind x"),
            };
            let yv = match &fact_by_id(map, y_value_id, owner)?.fact {
                DomainFact::Value { var, value } if var == y => value.clone(),
                _ => return mismatch(owner, "y value premise does not bind y"),
            };
            DomainFact::Value {
                var: z.to_string(),
                value: xv.mul(&yv),
            }
        }
        DerivationRule::ProductIntervalPropagation {
            product_id,
            x_interval_id,
            y_interval_id,
        } => {
            let product = fact_by_id(map, product_id, owner)?;
            let (x, y, z) = match &product.fact {
                DomainFact::ProductInterval { x, y, z } => (x.as_str(), y.as_str(), z.as_str()),
                other => {
                    return mismatch(
                        owner,
                        format!(
                            "premise {product_id} is {}, expected ProductInterval",
                            other.domain_token()
                        ),
                    )
                }
            };
            let (x_var, x_lo, x_hi) = pick_interval(map, x_interval_id, owner)?;
            let (y_var, y_lo, y_hi) = pick_interval(map, y_interval_id, owner)?;
            if x_var != x || y_var != y {
                return mismatch(owner, "product interval premises do not bind x/y");
            }
            let (lo, hi) = interval_mul(x_lo, x_hi, y_lo, y_hi);
            DomainFact::Interval {
                var: z.to_string(),
                lo,
                hi,
            }
        }
        DerivationRule::QuotientValue {
            relation_id,
            dividend_value_id,
            divisor_value_id,
            part,
        } => {
            let relation = fact_by_id(map, relation_id, owner)?;
            let (dividend, divisor, quotient, remainder) = match &relation.fact {
                DomainFact::QuotientRelation {
                    dividend,
                    divisor,
                    quotient,
                    remainder,
                } => (
                    dividend.as_str(),
                    divisor.as_str(),
                    quotient.as_str(),
                    remainder.as_str(),
                ),
                other => {
                    return mismatch(
                        owner,
                        format!(
                            "premise {relation_id} is {}, expected QuotientRelation",
                            other.domain_token()
                        ),
                    )
                }
            };
            let x = match &fact_by_id(map, dividend_value_id, owner)?.fact {
                DomainFact::Value { var, value } if var == dividend => value.clone(),
                _ => return mismatch(owner, "dividend value premise does not bind dividend"),
            };
            let d = match &fact_by_id(map, divisor_value_id, owner)?.fact {
                DomainFact::Value { var, value } if var == divisor => value.clone(),
                _ => return mismatch(owner, "divisor value premise does not bind divisor"),
            };
            let cert = DivisionCertificate::derive(&x, &d).map_err(|error| {
                PropagationError::UncertifiableStep {
                    fact_id: fact.id.clone(),
                    detail: format!("quotient division refused: {error}"),
                }
            })?;
            cert.check()
                .map_err(|error| PropagationError::UncertifiableStep {
                    fact_id: fact.id.clone(),
                    detail: format!("quotient division certificate failed: {error}"),
                })?;
            match part {
                QuotientPart::Quotient => DomainFact::Value {
                    var: quotient.to_string(),
                    value: cert.floor_quotient,
                },
                QuotientPart::Remainder => DomainFact::Value {
                    var: remainder.to_string(),
                    value: cert.floor_remainder,
                },
            }
        }
        DerivationRule::QuotientBounds {
            relation_id,
            dividend_interval_id,
            divisor_value_id,
            part,
        } => {
            let relation = fact_by_id(map, relation_id, owner)?;
            let (dividend, divisor, quotient, remainder) = match &relation.fact {
                DomainFact::QuotientRelation {
                    dividend,
                    divisor,
                    quotient,
                    remainder,
                } => (
                    dividend.as_str(),
                    divisor.as_str(),
                    quotient.as_str(),
                    remainder.as_str(),
                ),
                other => {
                    return mismatch(
                        owner,
                        format!(
                            "premise {relation_id} is {}, expected QuotientRelation",
                            other.domain_token()
                        ),
                    )
                }
            };
            let (x_var, x_lo, x_hi) = pick_interval(map, dividend_interval_id, owner)?;
            if x_var != dividend {
                return mismatch(owner, "dividend interval premise does not bind dividend");
            }
            let d = match &fact_by_id(map, divisor_value_id, owner)?.fact {
                DomainFact::Value { var, value } if var == divisor => value.clone(),
                _ => return mismatch(owner, "divisor value premise does not bind divisor"),
            };
            if d.sign() <= 0 {
                return mismatch(owner, "quotient divisor is not positive");
            }
            match part {
                QuotientPart::Quotient => {
                    let (qlo, _) =
                        quotient_calculus::floor_division(x_lo, &d).map_err(|error| {
                            PropagationError::UncertifiableStep {
                                fact_id: fact.id.clone(),
                                detail: format!("floor division refused: {error}"),
                            }
                        })?;
                    let (qhi, _) =
                        quotient_calculus::floor_division(x_hi, &d).map_err(|error| {
                            PropagationError::UncertifiableStep {
                                fact_id: fact.id.clone(),
                                detail: format!("floor division refused: {error}"),
                            }
                        })?;
                    DomainFact::Interval {
                        var: quotient.to_string(),
                        lo: qlo,
                        hi: qhi,
                    }
                }
                QuotientPart::Remainder => DomainFact::Interval {
                    var: remainder.to_string(),
                    lo: zero(),
                    hi: d.sub(&one()),
                },
            }
        }
        DerivationRule::ConditionalBranch {
            conditional_id,
            flag_value_id,
        } => {
            let conditional = fact_by_id(map, conditional_id, owner)?;
            let (flag, target, when_true, when_false) = match &conditional.fact {
                DomainFact::ConditionalValue {
                    flag,
                    target,
                    when_true,
                    when_false,
                } => (flag.as_str(), target.as_str(), when_true, when_false),
                other => {
                    return mismatch(
                        owner,
                        format!(
                            "premise {conditional_id} is {}, expected ConditionalValue",
                            other.domain_token()
                        ),
                    )
                }
            };
            let fv = match &fact_by_id(map, flag_value_id, owner)?.fact {
                DomainFact::Value { var, value } if var == flag => value.clone(),
                _ => return mismatch(owner, "flag value premise does not bind flag"),
            };
            if fv != zero() && fv != one() {
                return mismatch(owner, "conditional flag is not binary");
            }
            DomainFact::Value {
                var: target.to_string(),
                value: if fv == one() {
                    when_true.clone()
                } else {
                    when_false.clone()
                },
            }
        }
        DerivationRule::ConditionalRange { conditional_id } => {
            let conditional = fact_by_id(map, conditional_id, owner)?;
            let (target, when_true, when_false) = match &conditional.fact {
                DomainFact::ConditionalValue {
                    target,
                    when_true,
                    when_false,
                    ..
                } => (target.as_str(), when_true, when_false),
                other => {
                    return mismatch(
                        owner,
                        format!(
                            "premise {conditional_id} is {}, expected ConditionalValue",
                            other.domain_token()
                        ),
                    )
                }
            };
            let (lo, hi) = if when_true <= when_false {
                (when_true.clone(), when_false.clone())
            } else {
                (when_false.clone(), when_true.clone())
            };
            DomainFact::Interval {
                var: target.to_string(),
                lo,
                hi,
            }
        }
        DerivationRule::ConditionalBackward {
            conditional_id,
            target_value_id,
        } => {
            let conditional = fact_by_id(map, conditional_id, owner)?;
            let (flag, target, when_true, when_false) = match &conditional.fact {
                DomainFact::ConditionalValue {
                    flag,
                    target,
                    when_true,
                    when_false,
                } => (flag.as_str(), target.as_str(), when_true, when_false),
                other => {
                    return mismatch(
                        owner,
                        format!(
                            "premise {conditional_id} is {}, expected ConditionalValue",
                            other.domain_token()
                        ),
                    )
                }
            };
            let tv = match &fact_by_id(map, target_value_id, owner)?.fact {
                DomainFact::Value { var, value } if var == target => value.clone(),
                _ => return mismatch(owner, "target value premise does not bind target"),
            };
            if when_true == when_false {
                return mismatch(
                    owner,
                    "conditional branches are equal; flag is not determined",
                );
            }
            let flag_value = if &tv == when_true {
                one()
            } else if &tv == when_false {
                zero()
            } else {
                return mismatch(owner, "target value matches neither branch");
            };
            DomainFact::Value {
                var: flag.to_string(),
                value: flag_value,
            }
        }
    };
    if expected != fact.fact {
        return mismatch(
            owner,
            format!(
                "declared conclusion {} differs from recomputed {}",
                json::encode(&fact.fact.to_json()),
                json::encode(&expected.to_json())
            ),
        );
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// Indexing and candidate generation
// ---------------------------------------------------------------------------

#[derive(Default)]
struct FactIndex<'a> {
    binaries: BTreeMap<&'a str, &'a str>,
    values: BTreeMap<&'a str, (&'a str, &'a BigInt)>,
    intervals: BTreeMap<&'a str, Vec<(&'a str, &'a BigInt, &'a BigInt)>>,
    divisions: BTreeMap<&'a str, Vec<(&'a str, &'a BigInt)>>,
    congruences: BTreeMap<&'a str, Vec<(&'a str, &'a BigInt, &'a BigInt)>>,
    affines: Vec<(&'a str, &'a BTreeMap<String, BigInt>, &'a BigInt, AffineRel)>,
    products: Vec<(&'a str, &'a str, &'a str, &'a str)>,
    quotients: Vec<(&'a str, &'a str, &'a str, &'a str, &'a str)>,
    conditionals: Vec<(&'a str, &'a str, &'a str, &'a BigInt, &'a BigInt)>,
}

impl<'a> FactIndex<'a> {
    fn build(facts: &'a [DerivedFact]) -> FactIndex<'a> {
        let mut index = FactIndex::default();
        for fact in facts {
            let id = fact.id.as_str();
            match &fact.fact {
                DomainFact::Binary { var } => {
                    index.binaries.entry(var.as_str()).or_insert(id);
                }
                DomainFact::Value { var, value } => {
                    index.values.entry(var.as_str()).or_insert((id, value));
                }
                DomainFact::Interval { var, lo, hi } => {
                    index
                        .intervals
                        .entry(var.as_str())
                        .or_default()
                        .push((id, lo, hi));
                }
                DomainFact::Divisibility { var, divisor } => {
                    index
                        .divisions
                        .entry(var.as_str())
                        .or_default()
                        .push((id, divisor));
                }
                DomainFact::Congruence {
                    var,
                    modulus,
                    residue,
                } => {
                    index
                        .congruences
                        .entry(var.as_str())
                        .or_default()
                        .push((id, modulus, residue));
                }
                DomainFact::Affine {
                    lhs,
                    constant,
                    relation,
                } => {
                    index.affines.push((id, lhs, constant, *relation));
                }
                DomainFact::ProductInterval { x, y, z } => {
                    index.products.push((id, x, y, z));
                }
                DomainFact::QuotientRelation {
                    dividend,
                    divisor,
                    quotient,
                    remainder,
                } => {
                    index
                        .quotients
                        .push((id, dividend, divisor, quotient, remainder));
                }
                DomainFact::ConditionalValue {
                    flag,
                    target,
                    when_true,
                    when_false,
                } => {
                    index
                        .conditionals
                        .push((id, flag, target, when_true, when_false));
                }
            }
        }
        for intervals in index.intervals.values_mut() {
            intervals.sort_by(|a, b| {
                let width_a = a.2.sub(a.1);
                let width_b = b.2.sub(b.1);
                width_a.cmp(&width_b).then_with(|| a.0.cmp(b.0))
            });
        }
        for divisions in index.divisions.values_mut() {
            divisions.sort_by_key(|item| item.0);
        }
        for congruences in index.congruences.values_mut() {
            congruences.sort_by_key(|item| item.0);
        }
        index
    }

    fn narrowest_interval(&self, var: &str) -> Option<(&'a str, &'a BigInt, &'a BigInt)> {
        self.intervals
            .get(var)
            .and_then(|items| items.first().copied())
    }

    fn value(&self, var: &str) -> Option<&(&'a str, &'a BigInt)> {
        self.values.get(var)
    }
}

fn candidate(seq: &mut usize, fact: DomainFact, rule: DerivationRule) -> DerivedFact {
    let id = format!("derived:{}:{}", rule.kind_token(), *seq);
    *seq += 1;
    DerivedFact { id, fact, rule }
}

fn generate_candidates(snapshot: &[DerivedFact], out: &mut Vec<DerivedFact>, seq: &mut usize) {
    let index = FactIndex::build(snapshot);

    // Binary -> interval and Value -> interval.
    for (var, id) in &index.binaries {
        out.push(candidate(
            seq,
            DomainFact::Interval {
                var: (*var).to_string(),
                lo: zero(),
                hi: one(),
            },
            DerivationRule::BinaryToInterval {
                binary_id: (*id).to_string(),
            },
        ));
    }
    for (var, (id, value)) in &index.values {
        out.push(candidate(
            seq,
            DomainFact::Interval {
                var: (*var).to_string(),
                lo: (*value).clone(),
                hi: (*value).clone(),
            },
            DerivationRule::ValueToInterval {
                value_id: (*id).to_string(),
            },
        ));
    }

    // Pairwise interval intersection.
    for (var, items) in &index.intervals {
        for i in 0..items.len() {
            for j in (i + 1)..items.len() {
                let (id_a, lo_a, hi_a) = items[i];
                let (id_b, lo_b, hi_b) = items[j];
                let lo = max_big(lo_a, lo_b);
                let hi = min_big(hi_a, hi_b);
                if lo <= hi && (lo > *lo_a || hi < *hi_a) && (lo > *lo_b || hi < *hi_b) {
                    out.push(candidate(
                        seq,
                        DomainFact::Interval {
                            var: (*var).to_string(),
                            lo,
                            hi,
                        },
                        DerivationRule::IntervalIntersection {
                            interval_ids: vec![id_a.to_string(), id_b.to_string()],
                        },
                    ));
                }
            }
        }
    }

    // Divisibility interval tightening and combination.
    for (var, divisions) in &index.divisions {
        for (div_id, divisor) in divisions {
            for (int_id, lo, hi) in index.intervals.get(var).cloned().unwrap_or_default() {
                let lo2 = ceil_div_pos(lo, divisor).mul(divisor);
                let hi2 = floor_div(hi, divisor).mul(divisor);
                if lo2 <= hi2 && (lo2 > *lo || hi2 < *hi) {
                    out.push(candidate(
                        seq,
                        DomainFact::Interval {
                            var: (*var).to_string(),
                            lo: lo2,
                            hi: hi2,
                        },
                        DerivationRule::DivisibilityInterval {
                            division_id: (*div_id).to_string(),
                            interval_id: int_id.to_string(),
                        },
                    ));
                }
            }
        }
        for i in 0..divisions.len() {
            for j in (i + 1)..divisions.len() {
                let (id_a, d_a) = divisions[i];
                let (id_b, d_b) = divisions[j];
                let combined = lcm(d_a, d_b);
                if &combined != d_a && &combined != d_b {
                    out.push(candidate(
                        seq,
                        DomainFact::Divisibility {
                            var: (*var).to_string(),
                            divisor: combined,
                        },
                        DerivationRule::DivisibilityCombine {
                            first_id: id_a.to_string(),
                            second_id: id_b.to_string(),
                        },
                    ));
                }
            }
        }
    }

    // Affine value, interval tightening, and substitution.
    for (affine_id, lhs, constant, relation) in &index.affines {
        // AffineValue when all other variables have values.
        if *relation == AffineRel::Eq {
            for (var, coef) in lhs.iter() {
                let mut value_ids = Vec::new();
                let mut complete = true;
                let mut total = (**constant).clone();
                for (other, other_coef) in lhs.iter() {
                    if other == var {
                        continue;
                    }
                    if let Some(&(value_id, value)) = index.value(other.as_str()) {
                        value_ids.push((*value_id).to_string());
                        total = total.add(&other_coef.mul(value));
                    } else {
                        complete = false;
                        break;
                    }
                }
                if !complete {
                    continue;
                }
                let numerator = total.neg();
                let (q, r) = numerator.div_rem_floor(coef);
                if r.is_zero() {
                    out.push(candidate(
                        seq,
                        DomainFact::Value {
                            var: var.clone(),
                            value: q,
                        },
                        DerivationRule::AffineValue {
                            affine_id: (*affine_id).to_string(),
                            value_ids,
                            var: var.clone(),
                        },
                    ));
                }
            }
        }
        // AffineInterval tightening.
        for var in lhs.keys() {
            let base = index.narrowest_interval(var);
            let Some((base_id, base_lo, base_hi)) = base else {
                continue;
            };
            let mut intervals = BTreeMap::new();
            let mut interval_ids = Vec::new();
            let mut complete = true;
            for other in lhs.keys() {
                if other == var {
                    intervals.insert(other.clone(), (base_lo.clone(), base_hi.clone()));
                    interval_ids.push(base_id.to_string());
                    continue;
                }
                if let Some((id, lo, hi)) = index.narrowest_interval(other) {
                    intervals.insert(other.clone(), (lo.clone(), hi.clone()));
                    interval_ids.push(id.to_string());
                } else {
                    complete = false;
                    break;
                }
            }
            if !complete {
                continue;
            }
            if let Some((new_lo, new_hi)) =
                affine_interval_bound(lhs, constant, *relation, var, &intervals)
            {
                if new_lo <= new_hi && (new_lo > *base_lo || new_hi < *base_hi) {
                    out.push(candidate(
                        seq,
                        DomainFact::Interval {
                            var: var.clone(),
                            lo: new_lo,
                            hi: new_hi,
                        },
                        DerivationRule::AffineInterval {
                            affine_id: (*affine_id).to_string(),
                            interval_ids,
                            var: var.clone(),
                        },
                    ));
                }
            }
        }
        // Affine substitution of determined variables.
        for (var, _) in lhs.iter() {
            if let Some(&(value_id, _)) = index.value(var.as_str()) {
                if let DomainFact::Affine {
                    lhs: new_lhs,
                    constant: new_constant,
                    relation,
                } = expected_affine_substitute(
                    *affine_id,
                    *lhs,
                    *constant,
                    *relation,
                    var,
                    value_id,
                    &index.values,
                ) {
                    out.push(candidate(
                        seq,
                        DomainFact::Affine {
                            lhs: new_lhs,
                            constant: new_constant,
                            relation,
                        },
                        DerivationRule::AffineSubstitute {
                            affine_id: (*affine_id).to_string(),
                            value_id: (*value_id).to_string(),
                            var: var.clone(),
                        },
                    ));
                }
            }
        }
    }

    // Congruence combination and interval tightening.
    for (var, congruences) in &index.congruences {
        for i in 0..congruences.len() {
            for j in (i + 1)..congruences.len() {
                let (id_a, m_a, r_a) = congruences[i];
                let (id_b, m_b, r_b) = congruences[j];
                if let Some((modulus, residue)) = combine_congruences(r_a, m_a, r_b, m_b) {
                    if &modulus != m_a || &residue != r_a || &modulus != m_b || &residue != r_b {
                        out.push(candidate(
                            seq,
                            DomainFact::Congruence {
                                var: (*var).to_string(),
                                modulus,
                                residue,
                            },
                            DerivationRule::CongruenceCombine {
                                first_id: id_a.to_string(),
                                second_id: id_b.to_string(),
                            },
                        ));
                    }
                }
            }
        }
        for (cong_id, modulus, residue) in congruences {
            for (int_id, lo, hi) in index.intervals.get(var).cloned().unwrap_or_default() {
                let k = ceil_div_pos(&lo.sub(residue), modulus);
                let first = residue.add(&k.mul(modulus));
                let last_k = floor_div(&hi.sub(residue), modulus);
                let last = residue.add(&last_k.mul(modulus));
                if first > last {
                    continue;
                }
                if first == last {
                    out.push(candidate(
                        seq,
                        DomainFact::Value {
                            var: (*var).to_string(),
                            value: first.clone(),
                        },
                        DerivationRule::CongruenceDeterminesValue {
                            congruence_id: (*cong_id).to_string(),
                            interval_id: int_id.to_string(),
                        },
                    ));
                } else if first > *lo || last < *hi {
                    out.push(candidate(
                        seq,
                        DomainFact::Interval {
                            var: (*var).to_string(),
                            lo: first,
                            hi: last,
                        },
                        DerivationRule::CongruenceTightenInterval {
                            congruence_id: (*cong_id).to_string(),
                            interval_id: int_id.to_string(),
                        },
                    ));
                }
            }
        }
    }

    // Polynomial product facts.
    for (product_id, x, y, z) in &index.products {
        if let (Some(&(x_id, x_val)), Some(&(y_id, y_val))) = (index.value(*x), index.value(*y)) {
            out.push(candidate(
                seq,
                DomainFact::Value {
                    var: (*z).to_string(),
                    value: x_val.mul(y_val),
                },
                DerivationRule::ProductValue {
                    product_id: (*product_id).to_string(),
                    x_value_id: (*x_id).to_string(),
                    y_value_id: (*y_id).to_string(),
                },
            ));
        }
        if let (Some((x_id, x_lo, x_hi)), Some((y_id, y_lo, y_hi))) =
            (index.narrowest_interval(x), index.narrowest_interval(y))
        {
            let (lo, hi) = interval_mul(x_lo, x_hi, y_lo, y_hi);
            out.push(candidate(
                seq,
                DomainFact::Interval {
                    var: (*z).to_string(),
                    lo,
                    hi,
                },
                DerivationRule::ProductIntervalPropagation {
                    product_id: (*product_id).to_string(),
                    x_interval_id: x_id.to_string(),
                    y_interval_id: y_id.to_string(),
                },
            ));
        }
    }

    // Quotient relations.
    for (relation_id, dividend, divisor, quotient, remainder) in &index.quotients {
        if let (Some(&(x_id, x_val)), Some(&(d_id, d_val))) =
            (index.value(*dividend), index.value(*divisor))
        {
            if d_val.sign() > 0 {
                for part in [QuotientPart::Quotient, QuotientPart::Remainder] {
                    let var = match part {
                        QuotientPart::Quotient => quotient,
                        QuotientPart::Remainder => remainder,
                    };
                    let value = if let Ok(cert) = DivisionCertificate::derive(x_val, d_val) {
                        match part {
                            QuotientPart::Quotient => cert.floor_quotient,
                            QuotientPart::Remainder => cert.floor_remainder,
                        }
                    } else {
                        continue;
                    };
                    out.push(candidate(
                        seq,
                        DomainFact::Value {
                            var: (*var).to_string(),
                            value,
                        },
                        DerivationRule::QuotientValue {
                            relation_id: (*relation_id).to_string(),
                            dividend_value_id: (*x_id).to_string(),
                            divisor_value_id: (*d_id).to_string(),
                            part,
                        },
                    ));
                }
            }
        }
        if let (Some((x_id, x_lo, x_hi)), Some(&(d_id, d_val))) =
            (index.narrowest_interval(dividend), index.value(*divisor))
        {
            if d_val.sign() > 0 {
                for part in [QuotientPart::Quotient, QuotientPart::Remainder] {
                    let fact = match part {
                        QuotientPart::Quotient => {
                            let Ok((qlo, _)) = quotient_calculus::floor_division(x_lo, d_val)
                            else {
                                continue;
                            };
                            let Ok((qhi, _)) = quotient_calculus::floor_division(x_hi, d_val)
                            else {
                                continue;
                            };
                            DomainFact::Interval {
                                var: (*quotient).to_string(),
                                lo: qlo,
                                hi: qhi,
                            }
                        }
                        QuotientPart::Remainder => DomainFact::Interval {
                            var: (*remainder).to_string(),
                            lo: zero(),
                            hi: d_val.sub(&one()),
                        },
                    };
                    out.push(candidate(
                        seq,
                        fact,
                        DerivationRule::QuotientBounds {
                            relation_id: (*relation_id).to_string(),
                            dividend_interval_id: (*x_id).to_string(),
                            divisor_value_id: (*d_id).to_string(),
                            part,
                        },
                    ));
                }
            }
        }
    }

    // Conditional propagation.
    for (conditional_id, flag, target, when_true, when_false) in &index.conditionals {
        if let Some(&(flag_id, flag_val)) = index.value(*flag) {
            if flag_val == &zero() || flag_val == &one() {
                let value = if flag_val == &one() {
                    (*when_true).clone()
                } else {
                    (*when_false).clone()
                };
                out.push(candidate(
                    seq,
                    DomainFact::Value {
                        var: (*target).to_string(),
                        value,
                    },
                    DerivationRule::ConditionalBranch {
                        conditional_id: (*conditional_id).to_string(),
                        flag_value_id: (*flag_id).to_string(),
                    },
                ));
            }
        }
        let (lo, hi) = if when_true <= when_false {
            ((*when_true).clone(), (*when_false).clone())
        } else {
            ((*when_false).clone(), (*when_true).clone())
        };
        out.push(candidate(
            seq,
            DomainFact::Interval {
                var: (*target).to_string(),
                lo,
                hi,
            },
            DerivationRule::ConditionalRange {
                conditional_id: (*conditional_id).to_string(),
            },
        ));
        if let Some(&(target_id, target_val)) = index.value(*target) {
            if when_true != when_false && (target_val == *when_true || target_val == *when_false) {
                out.push(candidate(
                    seq,
                    DomainFact::Value {
                        var: (*flag).to_string(),
                        value: if target_val == *when_true {
                            one()
                        } else {
                            zero()
                        },
                    },
                    DerivationRule::ConditionalBackward {
                        conditional_id: (*conditional_id).to_string(),
                        target_value_id: (*target_id).to_string(),
                    },
                ));
            }
        }
    }
}

fn expected_affine_substitute(
    _affine_id: &str,
    lhs: &BTreeMap<String, BigInt>,
    constant: &BigInt,
    relation: AffineRel,
    var: &str,
    _value_id: &str,
    values: &BTreeMap<&str, (&str, &BigInt)>,
) -> DomainFact {
    let Some(&(_, value)) = values.get(var) else {
        return DomainFact::Affine {
            lhs: lhs.clone(),
            constant: constant.clone(),
            relation,
        };
    };
    let Some(coef) = lhs.get(var) else {
        return DomainFact::Affine {
            lhs: lhs.clone(),
            constant: constant.clone(),
            relation,
        };
    };
    let mut new_lhs = lhs.clone();
    new_lhs.remove(var);
    DomainFact::Affine {
        lhs: new_lhs,
        constant: constant.add(&coef.mul(value)),
        relation,
    }
}

// ---------------------------------------------------------------------------
// Obstruction detection and DSFB hook
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DsfbHookResult {
    pub evidence_id: String,
    pub class_token: String,
    pub nature: String,
    pub rule: String,
    pub candidate_resolution: String,
    pub rational_linear_witness: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ExactObstruction {
    pub kind: String,
    pub detail: String,
    pub domain_class_token: String,
    pub nature: String,
    pub witness_fact_ids: Vec<String>,
    pub witness_values: Vec<String>,
    pub candidate_resolution: String,
    pub dsfb_hook: DsfbHookResult,
}

impl ExactObstruction {
    pub fn to_json(&self) -> Json {
        Json::object([
            ("kind", Json::Str(self.kind.clone())),
            ("detail", Json::Str(self.detail.clone())),
            ("domain_class", Json::Str(self.domain_class_token.clone())),
            ("nature", Json::Str(self.nature.clone())),
            (
                "witness_fact_ids",
                Json::Arr(
                    self.witness_fact_ids
                        .iter()
                        .map(|s| Json::Str(s.clone()))
                        .collect(),
                ),
            ),
            (
                "witness_values",
                Json::Arr(
                    self.witness_values
                        .iter()
                        .map(|s| Json::Str(s.clone()))
                        .collect(),
                ),
            ),
            (
                "candidate_resolution",
                Json::Str(self.candidate_resolution.clone()),
            ),
            (
                "dsfb_hook",
                Json::object([
                    ("evidence_id", Json::Str(self.dsfb_hook.evidence_id.clone())),
                    ("class_token", Json::Str(self.dsfb_hook.class_token.clone())),
                    ("nature", Json::Str(self.dsfb_hook.nature.clone())),
                    ("rule", Json::Str(self.dsfb_hook.rule.clone())),
                    (
                        "candidate_resolution",
                        Json::Str(self.dsfb_hook.candidate_resolution.clone()),
                    ),
                    (
                        "rational_linear_witness",
                        Json::Bool(self.dsfb_hook.rational_linear_witness),
                    ),
                ]),
            ),
        ])
    }
}

fn domain_class_for_obstruction(class: DomainClass) -> Result<DsfbHookResult, PropagationError> {
    let feature = match class {
        DomainClass::LinearUnderdetermination => "linear",
        DomainClass::RangeAmbiguity => "range",
        DomainClass::BinaryAmbiguity => "binary",
        DomainClass::IntegerAmbiguity => "integer",
        DomainClass::ModularAmbiguity => "modular",
        DomainClass::QuotientAmbiguity => "quotient",
        DomainClass::NonlinearAmbiguity => "nonlinear",
        DomainClass::IterativeAmbiguity => "iterative",
        DomainClass::ConditionalAmbiguity => "conditional",
    };
    let mut features = BTreeSet::new();
    features.insert(feature.to_string());
    let evidence = ObstructionEvidence {
        id: "constraint-propagation:obstruction".to_string(),
        source: "constraint-propagation".to_string(),
        features,
        rational_linear_witness: class.is_rational(),
        summary: format!("propagation obstruction classified as {}", class.token()),
    };
    let classification = obstruction_domains::classify_evidence(&evidence)?;
    if classification.class != class {
        return err(PropagationError::UncertifiableStep {
            fact_id: "dsfb-hook".to_string(),
            detail: format!(
                "DSFB hook classified {} as {}",
                class.token(),
                classification.class.token()
            ),
        });
    }
    Ok(DsfbHookResult {
        evidence_id: evidence.id,
        class_token: classification.class.token().to_string(),
        nature: classification.nature.to_string(),
        rule: classification.rule,
        candidate_resolution: classification.candidate_resolution.to_string(),
        rational_linear_witness: classification.rational_linear_witness,
    })
}

fn make_obstruction(
    kind: &str,
    detail: String,
    class: DomainClass,
    witness_ids: Vec<String>,
    witness_values: Vec<String>,
) -> Result<ExactObstruction, PropagationError> {
    let hook = domain_class_for_obstruction(class)?;
    Ok(ExactObstruction {
        kind: kind.to_string(),
        detail,
        domain_class_token: class.token().to_string(),
        nature: class.nature().to_string(),
        witness_fact_ids: witness_ids,
        witness_values,
        candidate_resolution: class.resolution().to_string(),
        dsfb_hook: hook,
    })
}

fn detect_obstruction(facts: &[DerivedFact]) -> Result<Option<ExactObstruction>, PropagationError> {
    let index = FactIndex::build(facts);
    // Multiple conflicting values.
    let mut values_by_var: BTreeMap<&str, Vec<(&str, &BigInt)>> = BTreeMap::new();
    for fact in facts {
        if let DomainFact::Value { var, value } = &fact.fact {
            values_by_var
                .entry(var.as_str())
                .or_default()
                .push((fact.id.as_str(), value));
        }
    }
    for (var, items) in &values_by_var {
        for i in 0..items.len() {
            for j in (i + 1)..items.len() {
                if items[i].1 != items[j].1 {
                    return Ok(Some(make_obstruction(
                        "value_conflict",
                        format!(
                            "variable {var} has two exact values {} and {}",
                            items[i].1, items[j].1
                        ),
                        DomainClass::RangeAmbiguity,
                        vec![items[i].0.to_string(), items[j].0.to_string()],
                        vec![items[i].1.to_string(), items[j].1.to_string()],
                    )?));
                }
            }
        }
    }
    // Binary domain consistency.
    for (var, binary_id) in &index.binaries {
        if let Some(&(value_id, value)) = index.value(var) {
            if value != &zero() && value != &one() {
                return Ok(Some(make_obstruction(
                    "binary_value_conflict",
                    format!("binary variable {var} has non-binary value {value}"),
                    DomainClass::BinaryAmbiguity,
                    vec![(*binary_id).to_string(), (*value_id).to_string()],
                    vec![value.to_string()],
                )?));
            }
        }
        for (interval_id, lo, hi) in index.intervals.get(var).cloned().unwrap_or_default() {
            // {0,1} intersects [lo,hi] iff lo<=1 and hi>=0.
            if hi < &zero() || lo > &one() {
                return Ok(Some(make_obstruction(
                    "binary_interval_conflict",
                    format!("binary variable {var} restricted to [{lo}, {hi}]"),
                    DomainClass::BinaryAmbiguity,
                    vec![(*binary_id).to_string(), interval_id.to_string()],
                    vec![lo.to_string(), hi.to_string()],
                )?));
            }
        }
    }
    // Value vs interval consistency.
    for (var, items) in &index.values {
        for (interval_id, lo, hi) in index.intervals.get(var).cloned().unwrap_or_default() {
            if items.1 < lo || items.1 > hi {
                return Ok(Some(make_obstruction(
                    "value_interval_conflict",
                    format!(
                        "value {} for {var} is outside interval [{lo}, {hi}]",
                        items.1
                    ),
                    DomainClass::RangeAmbiguity,
                    vec![items.0.to_string(), interval_id.to_string()],
                    vec![items.1.to_string(), lo.to_string(), hi.to_string()],
                )?));
            }
        }
    }
    // Interval emptiness across pairs.
    for (var, intervals) in &index.intervals {
        for i in 0..intervals.len() {
            for j in (i + 1)..intervals.len() {
                let (id_a, lo_a, hi_a) = intervals[i];
                let (id_b, lo_b, hi_b) = intervals[j];
                let lo = max_big(lo_a, lo_b);
                let hi = min_big(hi_a, hi_b);
                if lo > hi {
                    return Ok(Some(make_obstruction(
                        "interval_empty",
                        format!("intervals for {var} are disjoint"),
                        DomainClass::RangeAmbiguity,
                        vec![id_a.to_string(), id_b.to_string()],
                        vec![
                            lo_a.to_string(),
                            hi_a.to_string(),
                            lo_b.to_string(),
                            hi_b.to_string(),
                        ],
                    )?));
                }
            }
        }
    }
    // Divisibility.
    for (var, divisions) in &index.divisions {
        for (div_id, divisor) in divisions {
            if let Some(&(value_id, value)) = index.value(var) {
                if !floor_mod(value, divisor).is_zero() {
                    return Ok(Some(make_obstruction(
                        "divisibility_conflict",
                        format!("value {value} for {var} is not divisible by {divisor}"),
                        DomainClass::IntegerAmbiguity,
                        vec![(*div_id).to_string(), (*value_id).to_string()],
                        vec![value.to_string(), divisor.to_string()],
                    )?));
                }
            }
            for (int_id, lo, hi) in index.intervals.get(var).cloned().unwrap_or_default() {
                let lo2 = ceil_div_pos(lo, divisor).mul(divisor);
                let hi2 = floor_div(hi, divisor).mul(divisor);
                if lo2 > hi2 {
                    return Ok(Some(make_obstruction(
                        "divisibility_interval_conflict",
                        format!("no multiple of {divisor} lies in interval [{lo}, {hi}] for {var}"),
                        DomainClass::IntegerAmbiguity,
                        vec![(*div_id).to_string(), int_id.to_string()],
                        vec![lo.to_string(), hi.to_string(), divisor.to_string()],
                    )?));
                }
            }
        }
    }
    // Congruence consistency and combination.
    for (var, congruences) in &index.congruences {
        for i in 0..congruences.len() {
            for j in (i + 1)..congruences.len() {
                let (id_a, m_a, r_a) = congruences[i];
                let (id_b, m_b, r_b) = congruences[j];
                if combine_congruences(r_a, m_a, r_b, m_b).is_none() {
                    return Ok(Some(make_obstruction(
                        "congruence_conflict",
                        format!(
                            "congruences {var} = {r_a} (mod {m_a}) and {var} = {r_b} (mod {m_b}) are incompatible"
                        ),
                        DomainClass::ModularAmbiguity,
                        vec![id_a.to_string(), id_b.to_string()],
                        vec![r_a.to_string(), m_a.to_string(), r_b.to_string(), m_b.to_string()],
                    )?));
                }
            }
            let (cong_id, modulus, residue) = congruences[i];
            if let Some(&(value_id, value)) = index.value(var) {
                if floor_mod(value, modulus) != *residue {
                    return Ok(Some(make_obstruction(
                        "congruence_value_conflict",
                        format!(
                            "value {value} for {var} does not satisfy congruence {residue} (mod {modulus})"
                        ),
                        DomainClass::ModularAmbiguity,
                        vec![(cong_id).to_string(), (*value_id).to_string()],
                        vec![value.to_string(), residue.to_string(), modulus.to_string()],
                    )?));
                }
            }
            for (int_id, lo, hi) in index.intervals.get(var).cloned().unwrap_or_default() {
                let k = ceil_div_pos(&lo.sub(residue), modulus);
                let first = residue.add(&k.mul(modulus));
                if first > *hi {
                    return Ok(Some(make_obstruction(
                        "congruence_interval_conflict",
                        format!(
                            "no value in [{lo}, {hi}] satisfies {var} = {residue} (mod {modulus})"
                        ),
                        DomainClass::ModularAmbiguity,
                        vec![(cong_id).to_string(), int_id.to_string()],
                        vec![
                            lo.to_string(),
                            hi.to_string(),
                            residue.to_string(),
                            modulus.to_string(),
                        ],
                    )?));
                }
            }
        }
    }
    // Affine consistency.
    for (affine_id, lhs, constant, relation) in &index.affines {
        let mut all_known = true;
        let mut total = (**constant).clone();
        for (name, coefficient) in lhs.iter() {
            if let Some(&(_, value)) = index.value(name.as_str()) {
                total = total.add(&coefficient.mul(value));
            } else {
                all_known = false;
            }
        }
        if all_known {
            let satisfied = match relation {
                AffineRel::Eq => total.is_zero(),
                AffineRel::Le => total.sign() <= 0,
                AffineRel::Ge => total.sign() >= 0,
            };
            if !satisfied {
                let class = if *relation == AffineRel::Eq {
                    DomainClass::IntegerAmbiguity
                } else {
                    DomainClass::RangeAmbiguity
                };
                return Ok(Some(make_obstruction(
                    "affine_conflict",
                    format!(
                        "affine relation {} {} 0 is violated with residual {total}",
                        lhs.len(),
                        relation.token()
                    ),
                    class,
                    vec![(*affine_id).to_string()],
                    vec![total.to_string()],
                )?));
            }
        } else if *relation == AffineRel::Eq {
            // Check exact divisibility when exactly one unknown remains.
            let unknown: Vec<&String> = lhs
                .keys()
                .filter(|name| !index.values.contains_key(name.as_str()))
                .collect();
            if unknown.len() == 1 {
                let var = unknown[0];
                let coef = &lhs[var];
                let numerator = total.neg();
                let (q, r) = numerator.div_rem_floor(coef);
                if !r.is_zero() {
                    return Ok(Some(make_obstruction(
                        "affine_inexact_division",
                        format!(
                            "solving {} for {var} requires exact division of {numerator} by {coef}",
                            relation.token()
                        ),
                        DomainClass::IntegerAmbiguity,
                        vec![(*affine_id).to_string()],
                        vec![numerator.to_string(), coef.to_string()],
                    )?));
                }
                if let Some(&(value_id, value)) = index.value(var.as_str()) {
                    if value != &q {
                        return Ok(Some(make_obstruction(
                            "affine_value_conflict",
                            format!("affine relation determines {var} = {q}, found {value}"),
                            DomainClass::IntegerAmbiguity,
                            vec![(*affine_id).to_string(), (*value_id).to_string()],
                            vec![q.to_string(), value.to_string()],
                        )?));
                    }
                }
            }
        }
    }
    // Product consistency.
    for (product_id, x, y, z) in &index.products {
        if let (Some(&(x_id, xv)), Some(&(y_id, yv)), Some(&(z_id, zv))) =
            (index.value(*x), index.value(*y), index.value(*z))
        {
            let expected = xv.mul(yv);
            if &expected != zv {
                return Ok(Some(make_obstruction(
                    "product_conflict",
                    format!("product {x}*{y} = {expected} differs from {z} = {zv}"),
                    DomainClass::NonlinearAmbiguity,
                    vec![
                        (*product_id).to_string(),
                        (*x_id).to_string(),
                        (*y_id).to_string(),
                        (*z_id).to_string(),
                    ],
                    vec![xv.to_string(), yv.to_string(), zv.to_string()],
                )?));
            }
        }
    }
    // Quotient consistency.
    for (relation_id, dividend, divisor, quotient, remainder) in &index.quotients {
        if let Some(&(d_id, dv)) = index.value(*divisor) {
            if dv.sign() <= 0 {
                return Ok(Some(make_obstruction(
                    "quotient_divisor_nonpositive",
                    format!("quotient divisor {divisor} = {dv} is not positive"),
                    DomainClass::QuotientAmbiguity,
                    vec![(*relation_id).to_string(), (*d_id).to_string()],
                    vec![dv.to_string()],
                )?));
            }
            if let (Some(&(x_id, xv)), Some(&(q_id, qv)), Some(&(r_id, rv))) = (
                index.value(*dividend),
                index.value(*quotient),
                index.value(*remainder),
            ) {
                if let Ok(cert) = DivisionCertificate::derive(xv, dv) {
                    if &cert.floor_quotient != qv || &cert.floor_remainder != rv {
                        return Ok(Some(make_obstruction(
                            "quotient_identity_conflict",
                            format!(
                                "quotient identity for {dividend}/{divisor} gives q={}, r={}; found q={qv}, r={rv}",
                                cert.floor_quotient, cert.floor_remainder
                            ),
                            DomainClass::QuotientAmbiguity,
                            vec![
                                (*relation_id).to_string(),
                                (*x_id).to_string(),
                                (*d_id).to_string(),
                                (*q_id).to_string(),
                                (*r_id).to_string(),
                            ],
                            vec![xv.to_string(), dv.to_string(), qv.to_string(), rv.to_string()],
                        )?));
                    }
                }
            }
        }
    }
    // Conditional consistency.
    for (conditional_id, flag, target, when_true, when_false) in &index.conditionals {
        if let Some(&(flag_id, flag_value)) = index.value(*flag) {
            if flag_value != &zero() && flag_value != &one() {
                return Ok(Some(make_obstruction(
                    "conditional_flag_nonbinary",
                    format!("conditional flag {flag} has non-binary value {flag_value}"),
                    DomainClass::BinaryAmbiguity,
                    vec![(*conditional_id).to_string(), (*flag_id).to_string()],
                    vec![flag_value.to_string()],
                )?));
            }
            if let Some(&(target_id, target_value)) = index.value(*target) {
                let expected = if flag_value == &one() {
                    (**when_true).clone()
                } else {
                    (**when_false).clone()
                };
                if target_value != &expected {
                    return Ok(Some(make_obstruction(
                        "conditional_branch_conflict",
                        format!(
                            "flag {flag}={flag_value} selects {target}={expected}, found {target_value}"
                        ),
                        DomainClass::ConditionalAmbiguity,
                        vec![
                            (*conditional_id).to_string(),
                            (*flag_id).to_string(),
                            (*target_id).to_string(),
                        ],
                        vec![
                            flag_value.to_string(),
                            expected.to_string(),
                            target_value.to_string(),
                        ],
                    )?));
                }
            }
        }
        if let Some(&(target_id, target_value)) = index.value(*target) {
            if when_true == when_false {
                if target_value != *when_true {
                    return Ok(Some(make_obstruction(
                        "conditional_constant_branch_conflict",
                        format!("both branches give {target}={when_true}, found {target_value}"),
                        DomainClass::ConditionalAmbiguity,
                        vec![(*conditional_id).to_string(), (*target_id).to_string()],
                        vec![when_true.to_string(), target_value.to_string()],
                    )?));
                }
            } else if target_value != *when_true && target_value != *when_false {
                return Ok(Some(make_obstruction(
                    "conditional_branch_mismatch",
                    format!(
                        "{target}={target_value} matches neither branch {when_true}/{when_false}"
                    ),
                    DomainClass::ConditionalAmbiguity,
                    vec![(*conditional_id).to_string(), (*target_id).to_string()],
                    vec![
                        target_value.to_string(),
                        when_true.to_string(),
                        when_false.to_string(),
                    ],
                )?));
            }
        }
    }
    Ok(None)
}

// ---------------------------------------------------------------------------
// Fixed-point propagation
// ---------------------------------------------------------------------------

#[derive(Debug, Clone)]
pub struct PropagationOutcome {
    pub status: String,
    pub facts: Vec<DerivedFact>,
    pub derived_count: usize,
    pub iterations: usize,
    pub eliminated_variables: Vec<String>,
    pub original_constraint_count: usize,
    pub original_affine_count: usize,
    pub remaining_affine_count: usize,
    pub obstruction: Option<ExactObstruction>,
}

impl PropagationOutcome {
    pub fn to_json(&self, include_facts: bool) -> Json {
        let mut map = vec![
            ("status", Json::Str(self.status.clone())),
            ("facts_total", Json::UInt(self.facts.len() as u64)),
            ("derived_count", Json::UInt(self.derived_count as u64)),
            ("iterations", Json::UInt(self.iterations as u64)),
            (
                "eliminated_variables",
                Json::Arr(
                    self.eliminated_variables
                        .iter()
                        .map(|v| Json::Str(v.clone()))
                        .collect(),
                ),
            ),
            (
                "original_constraint_count",
                Json::UInt(self.original_constraint_count as u64),
            ),
            (
                "original_affine_count",
                Json::UInt(self.original_affine_count as u64),
            ),
            (
                "remaining_affine_count",
                Json::UInt(self.remaining_affine_count as u64),
            ),
            (
                "obstruction",
                self.obstruction
                    .as_ref()
                    .map(ExactObstruction::to_json)
                    .unwrap_or(Json::Null),
            ),
        ];
        if include_facts {
            map.push((
                "facts",
                Json::Arr(self.facts.iter().map(DerivedFact::to_json).collect()),
            ));
        }
        Json::object(map)
    }
}

fn count_remaining_affines(facts: &[DerivedFact], eliminated: &BTreeSet<String>) -> usize {
    facts
        .iter()
        .filter(|f| match &f.fact {
            DomainFact::Affine { lhs, .. } => lhs.keys().any(|var| !eliminated.contains(var)),
            _ => false,
        })
        .count()
}

/// Run certified propagation to a fixed point or exact obstruction.
pub fn propagate(input: Vec<DerivedFact>) -> Result<PropagationOutcome, PropagationError> {
    let mut facts = input;
    let mut seen_ids: BTreeSet<String> = BTreeSet::new();
    for fact in &facts {
        if !seen_ids.insert(fact.id.clone()) {
            return err(PropagationError::DuplicateFactId {
                id: fact.id.clone(),
            });
        }
        if let Err(detail) = validate_fact(&fact.fact) {
            return err(PropagationError::MalformedInput {
                id: fact.id.clone(),
                detail,
            });
        }
        if !matches!(fact.rule, DerivationRule::Asserted { .. }) {
            return err(PropagationError::MalformedInput {
                id: fact.id.clone(),
                detail: "input facts must carry Asserted rule".to_string(),
            });
        }
    }
    let original_constraint_count = facts.len();
    let original_affine_count = facts
        .iter()
        .filter(|fact| matches!(fact.fact, DomainFact::Affine { .. }))
        .count();
    let mut signatures: BTreeMap<String, String> = BTreeMap::new();
    for fact in &facts {
        signatures.insert(fact.fact.signature(), fact.id.clone());
    }
    let mut iterations = 0usize;
    let mut derived_count = 0usize;
    let mut eliminated: BTreeSet<String> = BTreeSet::new();
    let outcome_obstruction = |facts: Vec<DerivedFact>,
                               obstruction: ExactObstruction,
                               iterations: usize,
                               derived_count: usize,
                               eliminated: &BTreeSet<String>|
     -> PropagationOutcome {
        let mut eliminated_variables: Vec<String> = eliminated.iter().cloned().collect();
        eliminated_variables.sort();
        PropagationOutcome {
            status: "obstruction".to_string(),
            remaining_affine_count: count_remaining_affines(&facts, eliminated),
            facts,
            derived_count,
            iterations,
            eliminated_variables,
            original_constraint_count,
            original_affine_count,
            obstruction: Some(obstruction),
        }
    };
    loop {
        iterations += 1;
        if iterations > MAX_ITERATIONS {
            return err(PropagationError::StepLimitExceeded {
                detail: format!("more than {MAX_ITERATIONS} propagation iterations"),
            });
        }
        if let Some(obstruction) = detect_obstruction(&facts)? {
            return Ok(outcome_obstruction(
                facts,
                obstruction,
                iterations,
                derived_count,
                &eliminated,
            ));
        }
        // Record determined variables (Value facts) for elimination accounting.
        for fact in &facts {
            if let DomainFact::Value { var, .. } = &fact.fact {
                // A variable is determined if it appears in an affine or other
                // structural fact; we count every determined variable that
                // actually participates in a constraint.
                let appears = facts.iter().any(|other| match &other.fact {
                    DomainFact::Affine { lhs, .. } => lhs.contains_key(var),
                    DomainFact::ProductInterval { x, y, z } => x == var || y == var || z == var,
                    DomainFact::QuotientRelation {
                        dividend,
                        divisor,
                        quotient,
                        remainder,
                    } => dividend == var || divisor == var || quotient == var || remainder == var,
                    DomainFact::ConditionalValue { flag, target, .. } => {
                        flag == var || target == var
                    }
                    _ => false,
                });
                if appears {
                    eliminated.insert(var.clone());
                }
            }
        }
        let snapshot = facts.clone();
        let mut candidates = Vec::new();
        let mut seq = facts.len();
        generate_candidates(&snapshot, &mut candidates, &mut seq);
        let mut added = 0usize;
        for cand in candidates {
            if facts.len() >= MAX_FACTS {
                return err(PropagationError::StepLimitExceeded {
                    detail: format!("more than {MAX_FACTS} facts"),
                });
            }
            let signature = cand.fact.signature();
            if signatures.contains_key(&signature) {
                continue;
            }
            if let Err(detail) = validate_fact(&cand.fact) {
                return err(PropagationError::UncertifiableStep {
                    fact_id: cand.id.clone(),
                    detail,
                });
            }
            check_derivation(&cand, &facts)?;
            if seen_ids.contains(&cand.id) {
                return err(PropagationError::DuplicateFactId { id: cand.id });
            }
            seen_ids.insert(cand.id.clone());
            signatures.insert(signature, cand.id.clone());
            facts.push(cand);
            added += 1;
            derived_count += 1;
        }
        if added == 0 {
            break;
        }
    }
    if let Some(obstruction) = detect_obstruction(&facts)? {
        return Ok(outcome_obstruction(
            facts,
            obstruction,
            iterations,
            derived_count,
            &eliminated,
        ));
    }
    let mut eliminated_variables: Vec<String> = eliminated.iter().cloned().collect();
    eliminated_variables.sort();
    Ok(PropagationOutcome {
        status: "fixed_point".to_string(),
        remaining_affine_count: count_remaining_affines(&facts, &eliminated),
        facts,
        derived_count,
        iterations,
        eliminated_variables,
        original_constraint_count,
        original_affine_count,
        obstruction: None,
    })
}

// ---------------------------------------------------------------------------
// Synthetic systems and deterministic report
// ---------------------------------------------------------------------------

fn affine_eq(lhs: &[(&str, i64)], constant: i64) -> DomainFact {
    let mut map = BTreeMap::new();
    for (name, coeff) in lhs {
        map.insert((*name).to_string(), bi(*coeff));
    }
    DomainFact::Affine {
        lhs: map,
        constant: bi(constant),
        relation: AffineRel::Eq,
    }
}

/// Synthetic hard system exercising all eight domains and determined-variable
/// elimination. It is a declared fixture, not a committed proof system.
pub fn synthetic_hard_system() -> Vec<DerivedFact> {
    vec![
        // Binary + conditional group.
        asserted("bin_f", DomainFact::Binary { var: "f".into() }),
        asserted("aff_f", affine_eq(&[("f", 1)], -1)), // f = 1
        asserted(
            "cond_sel",
            DomainFact::ConditionalValue {
                flag: "f".into(),
                target: "sel".into(),
                when_true: bi(7),
                when_false: bi(9),
            },
        ),
        // Affine + interval group.
        asserted(
            "int_x0",
            DomainFact::Interval {
                var: "x".into(),
                lo: bi(0),
                hi: bi(7),
            },
        ),
        asserted(
            "int_x1",
            DomainFact::Interval {
                var: "x".into(),
                lo: bi(2),
                hi: bi(10),
            },
        ),
        asserted("aff_y", affine_eq(&[("y", 1)], -4)), // y = 4
        asserted("aff_xy", affine_eq(&[("x", 2), ("y", 3)], -20)), // 2x + 3y = 20
        // Integer/divisibility group.
        asserted(
            "div_z5",
            DomainFact::Divisibility {
                var: "z".into(),
                divisor: bi(5),
            },
        ),
        asserted(
            "int_z",
            DomainFact::Interval {
                var: "z".into(),
                lo: bi(12),
                hi: bi(23),
            },
        ),
        asserted("aff_z", affine_eq(&[("z", 2)], -30)), // 2z = 30 -> z = 15
        // Modular group: m = 2 (mod 5), m = 3 (mod 7) -> 17 (mod 35); interval [10,25].
        asserted(
            "cong_m5",
            DomainFact::Congruence {
                var: "m".into(),
                modulus: bi(5),
                residue: bi(2),
            },
        ),
        asserted(
            "cong_m7",
            DomainFact::Congruence {
                var: "m".into(),
                modulus: bi(7),
                residue: bi(3),
            },
        ),
        asserted(
            "int_m",
            DomainFact::Interval {
                var: "m".into(),
                lo: bi(10),
                hi: bi(25),
            },
        ),
        // Polynomial/product group (values and interval bounds).
        asserted(
            "prod_pc",
            DomainFact::ProductInterval {
                x: "pa".into(),
                y: "pb".into(),
                z: "pc".into(),
            },
        ),
        asserted("aff_pa", affine_eq(&[("pa", 1)], -3)),
        asserted("aff_pb", affine_eq(&[("pb", 1)], -7)),
        asserted(
            "prod_qz",
            DomainFact::ProductInterval {
                x: "qx".into(),
                y: "qy".into(),
                z: "qz".into(),
            },
        ),
        asserted(
            "int_qx",
            DomainFact::Interval {
                var: "qx".into(),
                lo: bi(-2),
                hi: bi(3),
            },
        ),
        asserted(
            "int_qy",
            DomainFact::Interval {
                var: "qy".into(),
                lo: bi(4),
                hi: bi(5),
            },
        ),
        // Quotient group: n = 47, d = 5 -> q = 9, r = 2.
        asserted(
            "quot_nd",
            DomainFact::QuotientRelation {
                dividend: "n".into(),
                divisor: "d".into(),
                quotient: "qq".into(),
                remainder: "rr".into(),
            },
        ),
        asserted("aff_n", affine_eq(&[("n", 1)], -47)),
        asserted("aff_d", affine_eq(&[("d", 1)], -5)),
    ]
}

fn outcome_summary(outcome: &PropagationOutcome, include_facts: bool) -> Json {
    outcome.to_json(include_facts)
}

/// Obstruction systems for every domain, used by tests and the report.
pub fn obstruction_case_systems() -> Vec<(&'static str, Vec<DerivedFact>)> {
    vec![
        (
            "binary",
            vec![
                asserted("b0", DomainFact::Binary { var: "b".into() }),
                asserted(
                    "b1",
                    DomainFact::Value {
                        var: "b".into(),
                        value: bi(2),
                    },
                ),
            ],
        ),
        (
            "range",
            vec![
                asserted(
                    "r0",
                    DomainFact::Interval {
                        var: "x".into(),
                        lo: bi(0),
                        hi: bi(3),
                    },
                ),
                asserted(
                    "r1",
                    DomainFact::Interval {
                        var: "x".into(),
                        lo: bi(5),
                        hi: bi(8),
                    },
                ),
            ],
        ),
        (
            "integer",
            vec![
                asserted(
                    "i0",
                    DomainFact::Divisibility {
                        var: "x".into(),
                        divisor: bi(5),
                    },
                ),
                asserted(
                    "i1",
                    DomainFact::Value {
                        var: "x".into(),
                        value: bi(17),
                    },
                ),
            ],
        ),
        (
            "modular",
            vec![
                asserted(
                    "m0",
                    DomainFact::Congruence {
                        var: "x".into(),
                        modulus: bi(3),
                        residue: bi(1),
                    },
                ),
                asserted(
                    "m1",
                    DomainFact::Congruence {
                        var: "x".into(),
                        modulus: bi(3),
                        residue: bi(2),
                    },
                ),
            ],
        ),
        (
            "quotient",
            vec![
                asserted(
                    "q0",
                    DomainFact::QuotientRelation {
                        dividend: "x".into(),
                        divisor: "d".into(),
                        quotient: "q".into(),
                        remainder: "r".into(),
                    },
                ),
                asserted(
                    "q1",
                    DomainFact::Value {
                        var: "x".into(),
                        value: bi(10),
                    },
                ),
                asserted(
                    "q2",
                    DomainFact::Value {
                        var: "d".into(),
                        value: bi(0),
                    },
                ),
            ],
        ),
        (
            "polynomial",
            vec![
                asserted(
                    "p0",
                    DomainFact::ProductInterval {
                        x: "x".into(),
                        y: "y".into(),
                        z: "z".into(),
                    },
                ),
                asserted(
                    "p1",
                    DomainFact::Value {
                        var: "x".into(),
                        value: bi(3),
                    },
                ),
                asserted(
                    "p2",
                    DomainFact::Value {
                        var: "y".into(),
                        value: bi(4),
                    },
                ),
                asserted(
                    "p3",
                    DomainFact::Value {
                        var: "z".into(),
                        value: bi(11),
                    },
                ),
            ],
        ),
        (
            "conditional",
            vec![
                asserted(
                    "c0",
                    DomainFact::ConditionalValue {
                        flag: "f".into(),
                        target: "t".into(),
                        when_true: bi(1),
                        when_false: bi(2),
                    },
                ),
                asserted(
                    "c1",
                    DomainFact::Value {
                        var: "f".into(),
                        value: bi(1),
                    },
                ),
                asserted(
                    "c2",
                    DomainFact::Value {
                        var: "t".into(),
                        value: bi(2),
                    },
                ),
            ],
        ),
        (
            "affine",
            vec![
                asserted("a0", affine_eq(&[("x", 2)], -5)), // 2x = 5, inexact integer division
            ],
        ),
    ]
}

/// Build the deterministic report with measured reduction and tamper refusal.
pub fn build_report() -> Result<Json, PropagationError> {
    let main = propagate(synthetic_hard_system())?;
    let mut derived_domains: BTreeMap<String, u64> = BTreeMap::new();
    let mut derived_rules: BTreeMap<String, u64> = BTreeMap::new();
    for fact in &main.facts {
        if matches!(fact.rule, DerivationRule::Asserted { .. }) {
            continue;
        }
        *derived_domains
            .entry(fact.fact.domain_token().to_string())
            .or_insert(0) += 1;
        *derived_rules
            .entry(fact.rule.kind_token().to_string())
            .or_insert(0) += 1;
    }
    let mut obstruction_cases = Vec::new();
    for (name, system) in obstruction_case_systems() {
        let outcome = propagate(system)?;
        let obstruction =
            outcome
                .obstruction
                .clone()
                .ok_or_else(|| PropagationError::UncertifiableStep {
                    fact_id: format!("report:obstruction:{name}"),
                    detail: "obstruction case reached fixed point instead of obstruction"
                        .to_string(),
                })?;
        obstruction_cases.push(Json::object([
            ("name", Json::Str(name.to_string())),
            ("status", Json::Str(outcome.status.clone())),
            ("class", Json::Str(obstruction.domain_class_token.clone())),
            ("nature", Json::Str(obstruction.nature.clone())),
            (
                "dsfb_hook_class",
                Json::Str(obstruction.dsfb_hook.class_token.clone()),
            ),
            (
                "dsfb_hook_agrees",
                Json::Bool(obstruction.dsfb_hook.class_token == obstruction.domain_class_token),
            ),
            (
                "witness_fact_count",
                Json::UInt(obstruction.witness_fact_ids.len() as u64),
            ),
        ]));
    }
    // Tamper refusal: modify one derived fact's value/rule and require refusal.
    let mut tampered = main.facts.clone();
    let tamper_index = tampered
        .iter()
        .position(|fact| {
            !matches!(fact.rule, DerivationRule::Asserted { .. })
                && matches!(fact.fact, DomainFact::Value { .. })
        })
        .ok_or_else(|| PropagationError::UncertifiableStep {
            fact_id: "report:tamper".to_string(),
            detail: "no derived Value fact to tamper".to_string(),
        })?;
    if let DomainFact::Value { value, .. } = &mut tampered[tamper_index].fact {
        *value = value.add(&one());
    }
    let tamper_refused = check_derivation(&tampered[tamper_index], &tampered).is_err();
    let derived_examples: Vec<Json> = main
        .facts
        .iter()
        .filter(|fact| !matches!(fact.rule, DerivationRule::Asserted { .. }))
        .take(12)
        .map(DerivedFact::to_json)
        .collect();
    Ok(Json::object([
        ("schema", Json::Str(SCHEMA.to_string())),
        ("task", Json::Str(TASK.to_string())),
        (
            "authority",
            Json::Str(
                "native Rust exact certified propagation prototype over synthetic declared systems; not HOL Light/production wiring and not on the verdict path"
                    .to_string(),
            ),
        ),
        (
            "domains",
            Json::Arr(
                [
                    "binary",
                    "integer_divisibility",
                    "interval",
                    "affine",
                    "modular",
                    "polynomial",
                    "quotient",
                    "conditional",
                ]
                .iter()
                .map(|d| Json::Str((*d).to_string()))
                .collect(),
            ),
        ),
        (
            "main_system",
            Json::object([
                ("status", Json::Str(main.status.clone())),
                ("facts_total", Json::UInt(main.facts.len() as u64)),
                ("derived_count", Json::UInt(main.derived_count as u64)),
                ("iterations", Json::UInt(main.iterations as u64)),
                (
                    "eliminated_variables",
                    Json::Arr(
                        main.eliminated_variables
                            .iter()
                            .map(|v| Json::Str(v.clone()))
                            .collect(),
                    ),
                ),
                (
                    "original_constraint_count",
                    Json::UInt(main.original_constraint_count as u64),
                ),
                (
                    "original_affine_count",
                    Json::UInt(main.original_affine_count as u64),
                ),
                (
                    "remaining_affine_count",
                    Json::UInt(main.remaining_affine_count as u64),
                ),
                (
                    "derived_facts_by_domain",
                    Json::Obj(
                        derived_domains
                            .iter()
                            .map(|(k, v)| (k.clone(), Json::UInt(*v)))
                            .collect(),
                    ),
                ),
                (
                    "derived_rules_by_kind",
                    Json::Obj(
                        derived_rules
                            .iter()
                            .map(|(k, v)| (k.clone(), Json::UInt(*v)))
                            .collect(),
                    ),
                ),
                ("derived_examples", Json::Arr(derived_examples)),
            ]),
        ),
        (
            "obstruction_cases",
            Json::object([
                ("count", Json::UInt(obstruction_cases.len() as u64)),
                ("cases", Json::Arr(obstruction_cases)),
            ]),
        ),
        (
            "derivation_tamper",
            Json::object([
                ("tampered_fact_id", Json::Str(tampered[tamper_index].id.clone())),
                ("tamper_refused", Json::Bool(tamper_refused)),
            ]),
        ),
        (
            "measurement",
            Json::object([
                (
                    "declared_system_constraints",
                    Json::UInt(main.original_constraint_count as u64),
                ),
                (
                    "derived_facts",
                    Json::UInt(main.derived_count as u64),
                ),
                (
                    "eliminated_variables",
                    Json::UInt(main.eliminated_variables.len() as u64),
                ),
                (
                    "remaining_affine_constraints",
                    Json::UInt(main.remaining_affine_count as u64),
                ),
                (
                    "reduction_note",
                    Json::Str(
                        "synthetic hard system only; structural fact/graph counts, not process RSS or wall time"
                            .to_string(),
                    ),
                ),
            ]),
        ),
        (
            "limitations",
            Json::Arr(vec![
                Json::Str(
                    "Native prototype over exact BigInt facts; it is not wired into HOL Light or the production emitter."
                        .to_string(),
                ),
                Json::Str(
                    "Measurements are over a synthetic declared constraint system, not a protected or committed proof workload."
                        .to_string(),
                ),
                Json::Str(
                    "Obstruction witnesses are exact conflicting facts; they are diagnostic and do not prove the target proposition false."
                        .to_string(),
                ),
            ]),
        ),
    ]))
}

/// Convenience helper: encode a propagation outcome summary.
pub fn outcome_json(outcome: &PropagationOutcome) -> Json {
    outcome_summary(outcome, false)
}

// ---------------------------------------------------------------------------
// Production construction wiring (T11.127.9)
// ---------------------------------------------------------------------------

fn exact_to_bigint(value: &crate::tools::arith_derive::ExactInt) -> Option<BigInt> {
    BigInt::from_decimal(&value.to_string())
}

fn base_poly_value(poly: &BasePoly, base: &BigInt) -> Option<BigInt> {
    if !poly.is_parameter_free() {
        return None;
    }
    let degree = match poly.degree().ok()? {
        Some(degree) => degree,
        None => return Some(zero()),
    };
    let mut total = zero();
    let mut power = one();
    for d in 0..=degree {
        let coefficient = exact_to_bigint(&poly.coefficient(d).ok()?)?;
        if !coefficient.is_zero() {
            total = total.add(&coefficient.mul(&power));
        }
        if d < degree {
            power = power.mul(base);
        }
    }
    Some(total)
}

/// Convert a degree-1 linear equation whose coefficients are constant base
/// polynomials into an exact affine equality fact (evaluated at `base`).
/// Returns `None` for higher-degree terms, parameterised coefficients or
/// duplicate variable names with zero sum, so callers refuse fail-closed.
pub fn affine_from_linear_equation(eq: &LinearEquation, base: &BigInt) -> Option<DomainFact> {
    let mut lhs: BTreeMap<String, BigInt> = BTreeMap::new();
    for (monomial, coefficient) in eq.terms() {
        let quantity = monomial.as_quantity()?;
        let value = base_poly_value(coefficient, base)?;
        if value.is_zero() {
            continue;
        }
        let name = quantity.render();
        if name.trim().is_empty() {
            return None;
        }
        let next = match lhs.get(&name) {
            Some(old) => old.add(&value),
            None => value,
        };
        if next.is_zero() {
            lhs.remove(&name);
        } else {
            lhs.insert(name, next);
        }
    }
    if lhs.is_empty() {
        return None;
    }
    Some(DomainFact::Affine {
        lhs,
        constant: zero(),
        relation: AffineRel::Eq,
    })
}

fn push_asserted_unique(
    facts: &mut Vec<DerivedFact>,
    ids: &mut BTreeSet<String>,
    id: String,
    fact: DomainFact,
) {
    if ids.insert(fact.signature()) {
        facts.push(asserted(&id, fact));
    }
}

/// Build the production fact system for decoded madd relations: every decoded
/// relation contributes an exact affine equality, the decoded accumulator /
/// carried register words carry their 64-bit interval, and the relabelled
/// decoded symbols that originate from register or memory-word values inherit
/// that interval.
pub fn madd_relation_facts(
    relations: &MaddRelations,
) -> Result<Vec<DerivedFact>, PropagationError> {
    let base = one().shl(64);
    let max = base.sub(&one());
    let mut facts = Vec::new();
    let mut ids = BTreeSet::new();
    let equations: [(&str, &LinearEquation); 11] = [
        ("carrier_in", &relations.carrier_in),
        ("carrier_out", &relations.carrier_out),
        ("inner_summary", &relations.inner_summary),
        ("step", &relations.step),
        ("remainder_in", &relations.remainder_in),
        ("remainder_out", &relations.remainder_out),
        ("weighted", &relations.weighted),
        ("decode_in", &relations.decode_in),
        ("decode_out", &relations.decode_out),
        ("decoded_step", &relations.decoded_step),
        ("decoded_inner", &relations.decoded_inner),
    ];
    for (name, equation) in equations {
        let Some(fact) = affine_from_linear_equation(equation, &base) else {
            return err(PropagationError::MalformedInput {
                id: format!("madd:{name}"),
                detail: format!(
                    "relation {name} is not a degree-1 constant-coefficient affine equation"
                ),
            });
        };
        push_asserted_unique(&mut facts, &mut ids, format!("madd-{name}-affine"), fact);
    }
    let mut interval_names: BTreeSet<String> = BTreeSet::new();
    for quantity in &relations.accumulator {
        interval_names.insert(quantity.render());
    }
    for quantity in &relations.carried {
        interval_names.insert(quantity.render());
    }
    for name in &relations.carry_pair {
        interval_names.insert(name.clone());
    }
    for (source, target) in &relations.derivation.relabelling {
        let register_part = source.split('@').next().unwrap_or(source.as_str());
        let prefix = register_part.split('[').next().unwrap_or(register_part);
        if crate::tools::derive::is_general_register(prefix) {
            interval_names.insert(target.clone());
        }
    }
    for name in interval_names {
        if name.trim().is_empty() {
            continue;
        }
        push_asserted_unique(
            &mut facts,
            &mut ids,
            format!("madd-interval-{name}"),
            DomainFact::Interval {
                var: name,
                lo: zero(),
                hi: max.clone(),
            },
        );
    }
    Ok(facts)
}

/// Run the certified propagation engine on the decoded madd relations.
pub fn propagate_madd_relations(
    relations: &MaddRelations,
) -> Result<PropagationOutcome, PropagationError> {
    propagate(madd_relation_facts(relations)?)
}

/// Build a production fact system from an actual decoded instruction stream via
/// the architecture-neutral `CarryGraph`: word values carry their exact width
/// interval, every carry segment contributes its decoded affine equation, carry
/// flags are binary, and decoded widening products contribute their exact
/// product relation and interval. Returns `Ok(None)` when the decoded stream
/// contains an instruction the carry-graph adapter does not model (the caller
/// keeps its existing route, never inventing facts).
pub fn propagate_construction_steps(
    arch: &str,
    steps: &[Step],
) -> Result<Option<PropagationOutcome>, PropagationError> {
    let built = match arch {
        "arm" | "arm64" => CarryGraph::from_arm_steps(steps).ok(),
        "x86" | "x86_64" => CarryGraph::from_x86_steps(steps).ok(),
        _ => None,
    };
    let Some(graph) = built else {
        return Ok(None);
    };
    let mut facts = Vec::new();
    let mut ids = BTreeSet::new();
    for node in graph.values() {
        if node.width == 0 || node.width > 128 {
            continue;
        }
        let base = one().shl(node.width as u64);
        let max = base.sub(&one());
        push_asserted_unique(
            &mut facts,
            &mut ids,
            format!("value-interval-{}", node.id),
            DomainFact::Interval {
                var: node.symbol.clone(),
                lo: zero(),
                hi: max,
            },
        );
    }
    for segment in graph.segments() {
        let width = segment.width.max(1);
        let base = one().shl(width as u64);
        let equation = segment.equation.linear_over_labels();
        let Some(fact) = affine_from_linear_equation(&equation, &base) else {
            continue;
        };
        push_asserted_unique(
            &mut facts,
            &mut ids,
            format!("segment-affine-{}", segment.id),
            fact,
        );
        let mut labels = Vec::new();
        if let Some((flag, version)) = segment.flag_in {
            labels.push(format!("{}@{version}", flag.symbol()));
        }
        if let Some((flag, version)) = segment.flag_out {
            labels.push(format!("{}@{version}", flag.symbol()));
        }
        for label in labels {
            push_asserted_unique(
                &mut facts,
                &mut ids,
                format!("flag-binary-{label}"),
                DomainFact::Binary { var: label },
            );
        }
    }
    for product in graph.products() {
        let width = product.width.max(1);
        let base = one().shl(width as u64);
        let product_var = format!("product@{}", product.id);
        push_asserted_unique(
            &mut facts,
            &mut ids,
            format!("product-interval-{}", product.id),
            DomainFact::ProductInterval {
                x: product.left.clone(),
                y: product.right.clone(),
                z: product_var.clone(),
            },
        );
        let mut lhs = BTreeMap::new();
        lhs.insert(product_var, one());
        lhs.insert(product.low.clone(), zero().sub(&one()));
        lhs.insert(product.high.clone(), base.neg());
        push_asserted_unique(
            &mut facts,
            &mut ids,
            format!("product-affine-{}", product.id),
            DomainFact::Affine {
                lhs,
                constant: zero(),
                relation: AffineRel::Eq,
            },
        );
    }
    Ok(Some(propagate(facts)?))
}

/// Exact reduction of the forward-Montgomery factor obligation
/// `2^exponent = q*modulus + r` at the actual modulus. The quotient and
/// remainder values and the determined-variable elimination are measured for
/// the real target modulus.
pub fn propagate_forward_mont_obligation(
    exponent: u64,
    modulus: &BigInt,
) -> Result<PropagationOutcome, PropagationError> {
    if exponent == 0 || modulus.sign() <= 0 {
        return err(PropagationError::MalformedInput {
            id: "forward-mont".to_string(),
            detail: "exponent must be positive and modulus positive".to_string(),
        });
    }
    let two_pow = one().shl(exponent);
    let facts = vec![
        asserted(
            "fm:modulus",
            DomainFact::Value {
                var: "p".to_string(),
                value: modulus.clone(),
            },
        ),
        asserted(
            "fm:two-pow-w",
            DomainFact::Value {
                var: "two_pow_w".to_string(),
                value: two_pow,
            },
        ),
        asserted(
            "fm:factor-quotient",
            DomainFact::QuotientRelation {
                dividend: "two_pow_w".to_string(),
                divisor: "p".to_string(),
                quotient: "factor_q".to_string(),
                remainder: "factor_r".to_string(),
            },
        ),
    ];
    propagate(facts)
}

/// Record a propagation outcome in the shared construction context. All
/// derivations were checked by `propagate`; the outcome summary, counts and
/// dependency are recorded and a fixed point discharges its residual.
pub fn record_propagation_in_context(
    context: &mut ConstructionContext,
    label: &str,
    outcome: &PropagationOutcome,
) -> Result<(), crate::tools::construction_context::ContextRefusal> {
    let summary = outcome.to_json(false);
    let text = json::encode(&summary);
    let digest = sha256_hex(text.as_bytes());
    context.record_semantics(&format!("propagation:{label}:{digest}"), &text)?;
    context.record_exact_int(
        &format!("propagation.derived:{digest}"),
        outcome.derived_count as i128,
    )?;
    context.record_exact_int(
        &format!("propagation.eliminated:{digest}"),
        outcome.eliminated_variables.len() as i128,
    )?;
    let node = format!("propagation:{label}:{digest}");
    context.record_dependency(&node, "certified-constraint-propagation", &digest, &[])?;
    let residual = format!("propagation:{label}:{digest}:residual");
    context.open_residual(
        &residual,
        "certified-constraint-propagation",
        &format!("status={}", outcome.status),
    )?;
    if outcome.status == "fixed_point" {
        context.discharge_residual(&residual, "checked fixed point")?;
    } else {
        let detail = outcome
            .obstruction
            .as_ref()
            .map(|obstruction| obstruction.domain_class_token.clone())
            .unwrap_or_else(|| outcome.status.clone());
        context.mark_residual(&residual, &detail)?;
    }
    Ok(())
}

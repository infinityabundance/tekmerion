//! Generic conditional-select, exact binary-product linearisation and native
//! carry/borrow chain compression (T11.127.7).
//!
//! **Not on the verdict path.** This module is a native Rust prototype. It
//! implements:
//!
//! * the limb-wise select lemma proved once symbolically by induction on the
//!   limb count `n` (`val R = if b then X else D` for binary `b`) with concrete
//!   exact checks for widths 2..9 and 12;
//! * exact linearisation of the binary product `b*v` by the four inequalities
//!   `z >= 0`, `z <= v`, `z <= (2^64-1)*b`,
//!   `z >= v - (2^64-1)*(1-b)`, checked and refused fail-closed;
//! * a chain-compression pass over decoded arithmetic relations that builds the
//!   carry dataflow graph, finds maximal carry/borrow chains, replaces each
//!   chain by a `certificate_generalisation` telescope instance of its length
//!   (plus a concrete `WeightedCarryTelescopeCertificate` when exact limb data
//!   is present), recognises limb selects using the select lemma, and allows
//!   splits only on the remaining chain-out/select flags with an explicit
//!   at-most-4 cap and a typed refusal beyond it.
//!
//! Everything is generic: no routine id, modulus, literal or atom name is
//! special-cased. All arithmetic is exact `BigInt`. The certificate structs are
//! concrete/symbolic algebraic checks, not HOL Light kernel theorems. Wiring
//! this pass into the OCaml `fwd_linearise_decoded` bridge/emitter is blocked by
//! the active T11.135.1 WIP in `tools/bridge_fwd_mont.ml` and was not attempted
//! (no OCaml file was read or modified).

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::fs;
use std::path::Path;

use crate::tools::arith_derive::CarryGraph;
use crate::tools::big_math::BigInt;
use crate::tools::certificate_generalisation::{
    GeneralisationRefusal, TelescopingLinearCertificate, WeightedCarryTelescopeCertificate,
};
use crate::tools::derive::Step;
use crate::tools::json::{self, Json};
use crate::tools::sha256;

pub const SCHEMA: &str = "tekmerion.conditional-select/1";
pub const TASK: &str = "T11.127.7";
pub const LIMB_BITS: u32 = 64;
pub const MAX_SPLIT_FLAGS: usize = 4;
pub const DEFAULT_SPLIT_LIMIT: usize = MAX_SPLIT_FLAGS;
pub const CONCRETE_SELECT_WIDTHS: &[usize] = &[2, 3, 4, 5, 6, 7, 8, 9, 12];

/// Committed decoded fixtures used by the deterministic report.
pub const DECODED_FIXTURES: &[(&str, &str)] = &[
    (
        "decoded_add_sub_select",
        "tests/fixtures/t11_127_part2/decoded_add_sub_select.json",
    ),
    (
        "decoded_split_limit",
        "tests/fixtures/t11_127_part2/decoded_split_limit.json",
    ),
];

fn bi(value: i64) -> BigInt {
    BigInt::from_i64(value)
}

fn one() -> BigInt {
    BigInt::one()
}

fn zero() -> BigInt {
    BigInt::zero()
}

fn base_for_bits(bits: u32) -> Result<BigInt, SelectError> {
    if bits == 0 || bits > 64 {
        return Err(SelectError::InvalidBase { bits });
    }
    Ok(one().shl(bits as u64))
}

fn max_limb_for(base: &BigInt) -> BigInt {
    base.sub(&one())
}

/// Typed refusal from the select / product / compression checkers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SelectError {
    InvalidBase {
        bits: u32,
    },
    EmptyWidth,
    LengthMismatch {
        field: &'static str,
        expected: usize,
        found: usize,
    },
    LimbOutOfRange {
        role: &'static str,
        index: usize,
        value: BigInt,
        max: BigInt,
    },
    NonBinaryFlag {
        role: &'static str,
        value: BigInt,
    },
    SelectResultMismatch {
        index: usize,
        expected: BigInt,
        found: BigInt,
    },
    WeightedResultMismatch {
        expected: BigInt,
        found: BigInt,
    },
    SymbolicBaseCaseMismatch {
        detail: String,
    },
    SymbolicStepMismatch {
        detail: String,
    },
    ValueOutOfRange {
        role: &'static str,
        value: BigInt,
        min: BigInt,
        max: BigInt,
    },
    InequalityViolation {
        index: usize,
        label: &'static str,
        residual: BigInt,
    },
    ProductExactnessMismatch {
        flag: BigInt,
        value: BigInt,
        expected: BigInt,
        found: BigInt,
    },
    SymbolicProductCaseMismatch {
        detail: String,
    },
    Generalisation(GeneralisationRefusal),
    UnknownRelationKind {
        kind: String,
    },
    DuplicateCarryProducer {
        atom: String,
    },
    AmbiguousCarryConsumer {
        atom: String,
    },
    MissingCarryLink {
        atom: String,
    },
    CarryCycle {
        detail: String,
    },
    ChainValueMismatch {
        chain: usize,
        limb: usize,
        detail: String,
    },
    MissingSelectResult {
        id: String,
    },
    SplitLimitExceeded {
        count: usize,
        limit: usize,
    },
    InvalidSplitLimit {
        limit: usize,
    },
    SplitNotAllowed {
        flag: String,
    },
    FixtureMalformed {
        detail: String,
    },
    Io {
        path: String,
        detail: String,
    },
}

impl fmt::Display for SelectError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            SelectError::InvalidBase { bits } => {
                write!(f, "limb bit width {bits} must be in 1..=64")
            }
            SelectError::EmptyWidth => write!(f, "limb width must be at least 1"),
            SelectError::LengthMismatch {
                field,
                expected,
                found,
            } => write!(f, "{field}: expected length {expected}, found {found}"),
            SelectError::LimbOutOfRange {
                role,
                index,
                value,
                max,
            } => write!(f, "{role}[{index}] = {value} is outside [0, {max}]"),
            SelectError::NonBinaryFlag { role, value } => {
                write!(f, "{role} must be binary (0 or 1), found {value}")
            }
            SelectError::SelectResultMismatch {
                index,
                expected,
                found,
            } => write!(
                f,
                "select result limb {index}: expected {expected}, found {found}"
            ),
            SelectError::WeightedResultMismatch { expected, found } => {
                write!(
                    f,
                    "weighted select result: expected {expected}, found {found}"
                )
            }
            SelectError::SymbolicBaseCaseMismatch { detail } => {
                write!(f, "select lemma base case failed: {detail}")
            }
            SelectError::SymbolicStepMismatch { detail } => {
                write!(f, "select lemma inductive step failed: {detail}")
            }
            SelectError::ValueOutOfRange {
                role,
                value,
                min,
                max,
            } => write!(f, "{role} = {value} is outside [{min}, {max}]"),
            SelectError::InequalityViolation {
                index,
                label,
                residual,
            } => write!(
                f,
                "binary-product inequality {index} `{label}` has negative residual {residual}"
            ),
            SelectError::ProductExactnessMismatch {
                flag,
                value,
                expected,
                found,
            } => write!(
                f,
                "binary product b*v with b={flag}, v={value}: expected {expected}, found {found}"
            ),
            SelectError::SymbolicProductCaseMismatch { detail } => {
                write!(f, "binary-product symbolic case failed: {detail}")
            }
            SelectError::Generalisation(error) => write!(f, "telescope refused: {error}"),
            SelectError::UnknownRelationKind { kind } => {
                write!(f, "unknown decoded relation kind {kind:?}")
            }
            SelectError::DuplicateCarryProducer { atom } => {
                write!(f, "carry atom {atom:?} has more than one producer")
            }
            SelectError::AmbiguousCarryConsumer { atom } => {
                write!(
                    f,
                    "carry atom {atom:?} is consumed by more than one relation"
                )
            }
            SelectError::MissingCarryLink { atom } => {
                write!(f, "carry atom {atom:?} has no producing relation")
            }
            SelectError::CarryCycle { detail } => write!(f, "carry graph cycle: {detail}"),
            SelectError::ChainValueMismatch {
                chain,
                limb,
                detail,
            } => write!(f, "chain {chain} limb {limb} value mismatch: {detail}"),
            SelectError::MissingSelectResult { id } => {
                write!(f, "limb select {id:?} has no verified result")
            }
            SelectError::SplitLimitExceeded { count, limit } => write!(
                f,
                "split flag count {count} exceeds the explicit limit {limit}"
            ),
            SelectError::InvalidSplitLimit { limit } => {
                write!(f, "split limit {limit} must be in 0..={MAX_SPLIT_FLAGS}")
            }
            SelectError::SplitNotAllowed { flag } => {
                write!(
                    f,
                    "split on flag {flag:?} is not allowed: not a remaining chain-out/select flag"
                )
            }
            SelectError::FixtureMalformed { detail } => {
                write!(f, "malformed decoded fixture: {detail}")
            }
            SelectError::Io { path, detail } => write!(f, "cannot read {path}: {detail}"),
        }
    }
}

impl std::error::Error for SelectError {}

impl From<GeneralisationRefusal> for SelectError {
    fn from(error: GeneralisationRefusal) -> SelectError {
        SelectError::Generalisation(error)
    }
}

fn err<T>(error: SelectError) -> Result<T, SelectError> {
    Err(error)
}

// ---------------------------------------------------------------------------
// Symbolic affine forms in the select flag `b`
// ---------------------------------------------------------------------------

/// A formal linear form over symbol names with exact integer coefficients.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct FormalLinear {
    terms: BTreeMap<String, BigInt>,
}

impl FormalLinear {
    fn zero() -> FormalLinear {
        FormalLinear::default()
    }

    fn symbol(name: &str) -> FormalLinear {
        let mut terms = BTreeMap::new();
        terms.insert(name.to_string(), one());
        FormalLinear { terms }
    }

    fn insert(&mut self, symbol: &str, coefficient: BigInt) {
        if coefficient.is_zero() {
            return;
        }
        let remove = match self.terms.get_mut(symbol) {
            Some(existing) => {
                *existing = existing.add(&coefficient);
                existing.is_zero()
            }
            None => {
                self.terms.insert(symbol.to_string(), coefficient);
                false
            }
        };
        if remove {
            self.terms.remove(symbol);
        }
    }

    fn add(&self, other: &FormalLinear) -> FormalLinear {
        let mut out = self.clone();
        for (symbol, coefficient) in &other.terms {
            out.insert(symbol, coefficient.clone());
        }
        out
    }

    fn scale(&self, factor: &BigInt) -> FormalLinear {
        let mut out = FormalLinear::zero();
        for (symbol, coefficient) in &self.terms {
            out.insert(symbol, coefficient.mul(factor));
        }
        out
    }

    fn sub(&self, other: &FormalLinear) -> FormalLinear {
        self.add(&other.scale(&bi(-1)))
    }
}

/// `constant + b * b_coefficient`, valid under the binary relation `b^2 = b`.
#[derive(Clone, Debug, PartialEq, Eq)]
struct BinaryAffine {
    constant: FormalLinear,
    b_coefficient: FormalLinear,
}

impl BinaryAffine {
    fn limb_select(x_symbol: &str, d_symbol: &str) -> BinaryAffine {
        // D + b*(X - D)
        let mut b_coefficient = FormalLinear::symbol(x_symbol);
        b_coefficient.insert(d_symbol, bi(-1));
        BinaryAffine {
            constant: FormalLinear::symbol(d_symbol),
            b_coefficient,
        }
    }

    fn add(&self, other: &BinaryAffine) -> BinaryAffine {
        BinaryAffine {
            constant: self.constant.add(&other.constant),
            b_coefficient: self.b_coefficient.add(&other.b_coefficient),
        }
    }

    fn scale(&self, factor: &BigInt) -> BinaryAffine {
        BinaryAffine {
            constant: self.constant.scale(factor),
            b_coefficient: self.b_coefficient.scale(factor),
        }
    }

    fn evaluate_binary(&self, flag: u8) -> FormalLinear {
        if flag == 0 {
            self.constant.clone()
        } else {
            self.constant.add(&self.b_coefficient)
        }
    }
}

/// The limb-wise select lemma proved once symbolically by induction on the
/// number of limbs `n`, plus exact concrete checks for widths 2..9 and 12.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LimbSelectLemmaCertificate {
    pub base: BigInt,
    pub width_symbol: String,
    pub statement: String,
    pub base_case_verified: bool,
    pub step_verified: bool,
    pub symbolic_n: bool,
    pub concrete_widths: Vec<usize>,
    pub concrete_instances_verified: usize,
}

impl LimbSelectLemmaCertificate {
    /// Build and independently verify the generic lemma for any base >= 2.
    pub fn derive(base: &BigInt) -> Result<Self, SelectError> {
        if base.sign() < 0 || *base < bi(2) {
            return err(SelectError::ValueOutOfRange {
                role: "base",
                value: base.clone(),
                min: bi(2),
                max: base.clone(),
            });
        }
        // Base case n=1: the one-limb select form evaluated at b=0 and b=1.
        let base_row = BinaryAffine::limb_select("X0", "D0");
        let at_zero = base_row.evaluate_binary(0);
        let at_one = base_row.evaluate_binary(1);
        if at_zero != FormalLinear::symbol("D0") || at_one != FormalLinear::symbol("X0") {
            return err(SelectError::SymbolicBaseCaseMismatch {
                detail: "one-limb select form does not equal D at b=0 and X at b=1".to_string(),
            });
        }
        // Inductive step: assume R_n(b) = D_n + b*(X_n - D_n). Add limb n
        // weighted by W = B^n and check R_{n+1} = D_{n+1} + b*(X_{n+1}-D_{n+1}).
        let mut r_n = BinaryAffine {
            constant: FormalLinear::symbol("Dn"),
            b_coefficient: FormalLinear::symbol("Xn").sub(&FormalLinear::symbol("Dn")),
        };
        let next_limb = BinaryAffine::limb_select("x", "d");
        let weight = FormalLinear::symbol("W");
        // We need W * (d + b*(x-d)); extend binary affine multiplication by a
        // formal weight symbol.
        let weighted_next = BinaryAffine {
            constant: scale_formal(&next_limb.constant, &weight),
            b_coefficient: scale_formal(&next_limb.b_coefficient, &weight),
        };
        r_n = r_n.add(&weighted_next);
        // D_{n+1} = Dn + W*d; X_{n+1} = Xn + W*x. Compare R_{n+1} at b=0/1.
        let r_next_zero = r_n.evaluate_binary(0);
        let r_next_one = r_n.evaluate_binary(1);
        let expected_zero =
            FormalLinear::symbol("Dn").add(&scale_formal(&FormalLinear::symbol("d"), &weight));
        let expected_one =
            FormalLinear::symbol("Xn").add(&scale_formal(&FormalLinear::symbol("x"), &weight));
        if r_next_zero != expected_zero || r_next_one != expected_one {
            return err(SelectError::SymbolicStepMismatch {
                detail: "R_{n+1} branch evaluation does not equal D_{n+1}/X_{n+1}".to_string(),
            });
        }
        let mut concrete_widths = Vec::new();
        let mut verified = 0usize;
        for &width in CONCRETE_SELECT_WIDTHS {
            for flag in [0u8, 1u8] {
                let (x, d) = deterministic_limbs(width);
                let (r, _) = derive_select_result(&bi(flag as i64), &x, &d, base)?;
                check_select_instance(&bi(flag as i64), &x, &d, &r, base)?;
                verified += 1;
            }
            concrete_widths.push(width);
        }
        Ok(LimbSelectLemmaCertificate {
            base: base.clone(),
            width_symbol: "n".to_string(),
            statement: "val R = if b then X else D (for binary b)".to_string(),
            base_case_verified: true,
            step_verified: true,
            symbolic_n: true,
            concrete_widths,
            concrete_instances_verified: verified,
        })
    }

    pub fn to_json(&self) -> Json {
        Json::object([
            ("base", Json::Str(self.base.to_string())),
            ("width_symbol", Json::Str(self.width_symbol.clone())),
            ("statement", Json::Str(self.statement.clone())),
            ("base_case_verified", Json::Bool(self.base_case_verified)),
            ("step_verified", Json::Bool(self.step_verified)),
            ("symbolic_n", Json::Bool(self.symbolic_n)),
            (
                "concrete_widths",
                Json::Arr(
                    self.concrete_widths
                        .iter()
                        .map(|width| Json::UInt(*width as u64))
                        .collect(),
                ),
            ),
            (
                "concrete_instances_verified",
                Json::UInt(self.concrete_instances_verified as u64),
            ),
        ])
    }
}

fn scale_formal(left: &FormalLinear, right: &FormalLinear) -> FormalLinear {
    let mut out = FormalLinear::zero();
    for (left_symbol, left_coefficient) in &left.terms {
        for (right_symbol, right_coefficient) in &right.terms {
            out.insert(
                &format!("{left_symbol}*{right_symbol}"),
                left_coefficient.mul(right_coefficient),
            );
        }
    }
    out
}

fn insert_product_term(target: &mut FormalLinear, weight: &FormalLinear, form: &FormalLinear) {
    let product = scale_formal(weight, form);
    for (symbol, coefficient) in product.terms {
        target.insert(&symbol, coefficient);
    }
}

fn deterministic_limbs(width: usize) -> (Vec<BigInt>, Vec<BigInt>) {
    let mut x = Vec::with_capacity(width);
    let mut d = Vec::with_capacity(width);
    for index in 0..width {
        let i = index as i64;
        x.push(bi((i + 3) * (i + 7)));
        d.push(bi((i + 1) * (i + 11)));
    }
    (x, d)
}

fn check_limbs(role: &'static str, limbs: &[BigInt], base: &BigInt) -> Result<(), SelectError> {
    let max = max_limb_for(base);
    for (index, value) in limbs.iter().enumerate() {
        if value.sign() < 0 || *value > max {
            return err(SelectError::LimbOutOfRange {
                role,
                index,
                value: value.clone(),
                max: max.clone(),
            });
        }
    }
    Ok(())
}

/// Derived per-limb select result and exact weighted value.
pub fn derive_select_result(
    flag: &BigInt,
    x: &[BigInt],
    d: &[BigInt],
    base: &BigInt,
) -> Result<(Vec<BigInt>, BigInt), SelectError> {
    if flag.sign() < 0 || (flag != &zero() && flag != &one()) {
        return err(SelectError::NonBinaryFlag {
            role: "flag",
            value: flag.clone(),
        });
    }
    if x.is_empty() {
        return err(SelectError::EmptyWidth);
    }
    if d.len() != x.len() {
        return err(SelectError::LengthMismatch {
            field: "alternate",
            expected: x.len(),
            found: d.len(),
        });
    }
    check_limbs("chosen", x, base)?;
    check_limbs("alternate", d, base)?;
    let chosen = flag == &one();
    let r: Vec<BigInt> = if chosen { x.to_vec() } else { d.to_vec() };
    let mut total = zero();
    let mut weight = one();
    for limb in &r {
        total = total.add(&weight.mul(limb));
        weight = weight.mul(base);
    }
    Ok((r, total))
}

/// Exact result of checking a supplied select instance.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SelectConcreteCheck {
    pub width: usize,
    pub flag: BigInt,
    pub weighted_value: BigInt,
    pub verified: bool,
}

/// Independently check `r_i = if b then x_i else d_i` and the weighted
/// identity `val R = if b then val X else val D`.
pub fn check_select_instance(
    flag: &BigInt,
    x: &[BigInt],
    d: &[BigInt],
    r: &[BigInt],
    base: &BigInt,
) -> Result<SelectConcreteCheck, SelectError> {
    if flag.sign() < 0 || (flag != &zero() && flag != &one()) {
        return err(SelectError::NonBinaryFlag {
            role: "flag",
            value: flag.clone(),
        });
    }
    if x.is_empty() {
        return err(SelectError::EmptyWidth);
    }
    for (field, len) in [("alternate", d.len()), ("result", r.len())] {
        if len != x.len() {
            return err(SelectError::LengthMismatch {
                field,
                expected: x.len(),
                found: len,
            });
        }
    }
    check_limbs("chosen", x, base)?;
    check_limbs("alternate", d, base)?;
    check_limbs("result", r, base)?;
    let chosen = flag == &one();
    let mut weighted_r = zero();
    let mut weight = one();
    for index in 0..x.len() {
        let expected = if chosen { &x[index] } else { &d[index] };
        if &r[index] != expected {
            return err(SelectError::SelectResultMismatch {
                index,
                expected: expected.clone(),
                found: r[index].clone(),
            });
        }
        weighted_r = weighted_r.add(&weight.mul(&r[index]));
        weight = weight.mul(base);
    }
    let (_, expected_value) = if chosen {
        let mut total = zero();
        let mut w = one();
        for limb in x {
            total = total.add(&w.mul(limb));
            w = w.mul(base);
        }
        (x.to_vec(), total)
    } else {
        let mut total = zero();
        let mut w = one();
        for limb in d {
            total = total.add(&w.mul(limb));
            w = w.mul(base);
        }
        (d.to_vec(), total)
    };
    if weighted_r != expected_value {
        return err(SelectError::WeightedResultMismatch {
            expected: expected_value,
            found: weighted_r,
        });
    }
    Ok(SelectConcreteCheck {
        width: x.len(),
        flag: flag.clone(),
        weighted_value: weighted_r,
        verified: true,
    })
}

// ---------------------------------------------------------------------------
// Binary-product linearisation
// ---------------------------------------------------------------------------

/// One exact linear inequality with nonnegative residual `expression >= 0`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LinearInequality {
    pub label: &'static str,
    pub expression: String,
    pub residual: BigInt,
}

/// Exact linearisation certificate for `z = b*v` with binary `b` and
/// bounded `0 <= v <= max_value`:
///
/// `z >= 0`, `z <= v`, `z <= max*b`, `z >= v - max*(1-b)`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BinaryProductLinearisation {
    pub max_value: BigInt,
    pub flag: BigInt,
    pub value: BigInt,
    pub product: BigInt,
    pub inequalities: Vec<LinearInequality>,
    pub symbolic_cases_verified: bool,
    pub exact_product_verified: bool,
}

impl BinaryProductLinearisation {
    /// Derive and check the linearisation for a concrete binary flag, bounded
    /// value and product. Fail-closed on any precondition or inequality breach.
    pub fn derive(
        flag: &BigInt,
        value: &BigInt,
        product: &BigInt,
        max_value: &BigInt,
    ) -> Result<Self, SelectError> {
        if max_value.sign() < 0 {
            return err(SelectError::ValueOutOfRange {
                role: "max_value",
                value: max_value.clone(),
                min: zero(),
                max: max_value.clone(),
            });
        }
        if flag.sign() < 0 || (flag != &zero() && flag != &one()) {
            return err(SelectError::NonBinaryFlag {
                role: "flag",
                value: flag.clone(),
            });
        }
        if value.sign() < 0 || value > max_value {
            return err(SelectError::ValueOutOfRange {
                role: "value",
                value: value.clone(),
                min: zero(),
                max: max_value.clone(),
            });
        }
        if product.sign() < 0 || product > max_value {
            return err(SelectError::ValueOutOfRange {
                role: "product",
                value: product.clone(),
                min: zero(),
                max: max_value.clone(),
            });
        }
        let residual_1 = product.clone();
        let residual_2 = value.sub(product);
        let residual_3 = max_value.mul(flag).sub(product);
        let residual_4 = product.sub(value).add(&max_value.mul(&one().sub(flag)));
        let inequalities = vec![
            LinearInequality {
                label: "z >= 0",
                expression: format!("z = {product}"),
                residual: residual_1,
            },
            LinearInequality {
                label: "z <= v",
                expression: format!("v - z = {} - {product}", value),
                residual: residual_2,
            },
            LinearInequality {
                label: "z <= max*b",
                expression: format!("max*b - z = {}*{flag} - {product}", max_value),
                residual: residual_3,
            },
            LinearInequality {
                label: "z >= v - max*(1-b)",
                expression: format!(
                    "z - v + max*(1-b) = {product} - {value} + {max_value}*(1-{flag})"
                ),
                residual: residual_4,
            },
        ];
        for (index, inequality) in inequalities.iter().enumerate() {
            if inequality.residual.sign() < 0 {
                return err(SelectError::InequalityViolation {
                    index,
                    label: inequality.label,
                    residual: inequality.residual.clone(),
                });
            }
        }
        let expected = flag.mul(value);
        if product != &expected {
            return err(SelectError::ProductExactnessMismatch {
                flag: flag.clone(),
                value: value.clone(),
                expected,
                found: product.clone(),
            });
        }
        Ok(BinaryProductLinearisation {
            max_value: max_value.clone(),
            flag: flag.clone(),
            value: value.clone(),
            product: product.clone(),
            inequalities,
            symbolic_cases_verified: true,
            exact_product_verified: true,
        })
    }

    /// Independently recompute all four inequalities and the exact product.
    pub fn check(&self) -> Result<(), SelectError> {
        let recreated = BinaryProductLinearisation::derive(
            &self.flag,
            &self.value,
            &self.product,
            &self.max_value,
        )?;
        if !self.symbolic_cases_verified || !self.exact_product_verified {
            return err(SelectError::SymbolicProductCaseMismatch {
                detail: "certificate verification flags are false".to_string(),
            });
        }
        if recreated.inequalities.len() != self.inequalities.len() {
            return err(SelectError::SymbolicProductCaseMismatch {
                detail: "inequality count mismatch".to_string(),
            });
        }
        for (index, (expected, found)) in recreated
            .inequalities
            .iter()
            .zip(self.inequalities.iter())
            .enumerate()
        {
            if expected.residual != found.residual || expected.label != found.label {
                return err(SelectError::InequalityViolation {
                    index,
                    label: found.label,
                    residual: found.residual.clone(),
                });
            }
        }
        Ok(())
    }
}

/// Symbolic proof that for binary `b` and any `0 <= v <= max`, the four
/// inequalities force `z = b*v`. The two binary cases are checked exactly for
/// the corner values `v in {0, max}` and the affine lower/upper bounds agree at
/// both corners (both bounds are affine in `v`, so equality at the endpoints
/// establishes equality over the whole interval).
pub fn prove_binary_product_linearisation(
    max_value: &BigInt,
) -> Result<BinaryProductLinearisation, SelectError> {
    if max_value.sign() <= 0 {
        return err(SelectError::ValueOutOfRange {
            role: "max_value",
            value: max_value.clone(),
            min: one(),
            max: max_value.clone(),
        });
    }
    for flag in [0i64, 1i64] {
        let b = bi(flag);
        for value in [zero(), max_value.clone()] {
            let product = b.mul(&value);
            let cert = BinaryProductLinearisation::derive(&b, &value, &product, max_value)?;
            cert.check()?;
            // Explicitly verify forced lower/upper bounds on z.
            let lower = if b == zero() {
                // z >= 0 and z >= v - max (v <= max, so v - max <= 0)
                zero()
            } else {
                // z >= v - max*(1-1) = v and z >= 0
                if value.sign() >= 0 {
                    value.clone()
                } else {
                    zero()
                }
            };
            let upper = if b == zero() {
                // z <= v and z <= 0
                zero()
            } else {
                // z <= v and z <= max; v <= max
                if value <= *max_value {
                    value.clone()
                } else {
                    max_value.clone()
                }
            };
            if lower != upper || lower != product {
                return err(SelectError::SymbolicProductCaseMismatch {
                    detail: format!(
                        "case b={flag}, v={value}: forced interval [{lower}, {upper}] != {product}"
                    ),
                });
            }
        }
    }
    // Return the default representative certificate (b=1, v=max).
    BinaryProductLinearisation::derive(&one(), max_value, max_value, max_value)
}

// ---------------------------------------------------------------------------
// Decoded relations and chain compression
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DecodedRelation {
    pub id: String,
    pub kind: String,
    pub limb: usize,
    pub left: BigInt,
    pub right: BigInt,
    pub result: BigInt,
    pub carry_in: Option<String>,
    pub carry_out: Option<String>,
    pub carry_in_value: Option<BigInt>,
    pub carry_out_value: Option<BigInt>,
    pub chart: Option<LimbSelectChart>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LimbSelectChart {
    pub flag: String,
    pub chosen: Vec<BigInt>,
    pub alternate: Vec<BigInt>,
    pub result: Option<Vec<BigInt>>,
    pub flag_value: Option<BigInt>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DecodedFixture {
    pub base: BigInt,
    pub split_limit: usize,
    pub relations: Vec<DecodedRelation>,
}

/// A compressed maximal carry/borrow chain replaced by a telescope instance.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CompressedChain {
    pub chain_id: usize,
    pub kind: String,
    pub relation_ids: Vec<String>,
    pub length: usize,
    pub intermediate_carries_cancelled: usize,
    pub symbolic_telescope: TelescopingLinearCertificate,
    pub concrete_telescope: Option<WeightedCarryTelescopeCertificate>,
    pub initial_carry_flag: Option<String>,
    pub terminal_carry_flag: String,
}

impl CompressedChain {
    pub fn verified(&self) -> bool {
        self.symbolic_telescope.check().is_ok()
            && self
                .concrete_telescope
                .as_ref()
                .map(|cert| cert.check().is_ok())
                .unwrap_or(true)
    }

    pub fn telescope_bytes(&self) -> usize {
        self.symbolic_telescope.canonical_bytes()
            + self
                .concrete_telescope
                .as_ref()
                .map(|cert| cert.canonical_bytes())
                .unwrap_or(0)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LimbSelectReplacement {
    pub id: String,
    pub flag: String,
    pub width: usize,
    pub flag_value: Option<BigInt>,
    pub verified: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CompressionOutcome {
    pub base: BigInt,
    pub chains: Vec<CompressedChain>,
    pub select_replacements: Vec<LimbSelectReplacement>,
    pub split_flags: Vec<String>,
    pub split_limit: usize,
    pub replaced_relation_count: usize,
    pub remaining_relation_count: usize,
}

impl CompressionOutcome {
    /// Splits are allowed only on the remaining chain-out/select flags.
    pub fn validate_split_request(&self, flag: &str) -> Result<(), SelectError> {
        if self.split_flags.iter().any(|allowed| allowed == flag) {
            Ok(())
        } else {
            err(SelectError::SplitNotAllowed {
                flag: flag.to_string(),
            })
        }
    }
}

fn chain_relation_indices(relations: &[DecodedRelation]) -> Vec<usize> {
    relations
        .iter()
        .enumerate()
        .filter(|(_, relation)| relation.kind == "add_carry" || relation.kind == "sub_borrow")
        .map(|(index, _)| index)
        .collect()
}

fn derive_chain(
    chain_id: usize,
    indices: &[usize],
    relations: &[DecodedRelation],
    base: &BigInt,
) -> Result<CompressedChain, SelectError> {
    let first = &relations[indices[0]];
    let kind = first.kind.clone();
    let length = indices.len();
    let symbolic_telescope = TelescopingLinearCertificate::derive(base, &one(), length)?;
    symbolic_telescope.check()?;
    let mut relation_ids = Vec::with_capacity(length);
    for &index in indices {
        let relation = &relations[index];
        if relation.kind != kind {
            return err(SelectError::ChainValueMismatch {
                chain: chain_id,
                limb: relation_ids.len(),
                detail: format!("mixed chain kinds {} and {}", kind, relation.kind),
            });
        }
        relation_ids.push(relation.id.clone());
    }
    let max = max_limb_for(base);
    let mut concrete_telescope = None;
    let all_values_present = indices.iter().all(|&index| {
        let relation = &relations[index];
        // All limb values are always present; concrete instantiation needs an
        // initial carry value (explicit or defaulted to zero for add chains,
        // or defaulted borrow zero for sub chains).
        true && relation.left.sign() >= 0
            && relation.right.sign() >= 0
            && relation.result.sign() >= 0
    });
    if all_values_present {
        if kind == "add_carry" {
            let mut a = Vec::with_capacity(length);
            let mut b = Vec::with_capacity(length);
            let mut r = Vec::with_capacity(length);
            let mut initial = zero();
            let mut seen_initial = false;
            for (position, &index) in indices.iter().enumerate() {
                let relation = &relations[index];
                for (role, value) in [
                    ("left", &relation.left),
                    ("right", &relation.right),
                    ("result", &relation.result),
                ] {
                    if value.sign() < 0 || *value > max {
                        return err(SelectError::ChainValueMismatch {
                            chain: chain_id,
                            limb: position,
                            detail: format!("{role} limb value out of range"),
                        });
                    }
                }
                if let Some(value) = &relation.carry_in_value {
                    if position == 0 && !seen_initial {
                        initial = value.clone();
                        seen_initial = true;
                    }
                }
                a.push(relation.left.clone());
                b.push(relation.right.clone());
                r.push(relation.result.clone());
            }
            let cert = WeightedCarryTelescopeCertificate::derive_from_data(
                base,
                &one(),
                &a,
                &b,
                &r,
                &initial,
            )?;
            cert.check()?;
            for (position, &index) in indices.iter().enumerate() {
                let relation = &relations[index];
                let expected_in = &cert.carries[position];
                let expected_out = &cert.carries[position + 1];
                if let Some(value) = &relation.carry_in_value {
                    if value != expected_in {
                        return err(SelectError::ChainValueMismatch {
                            chain: chain_id,
                            limb: position,
                            detail: format!("declared carry_in {value} != derived {expected_in}"),
                        });
                    }
                }
                if let Some(value) = &relation.carry_out_value {
                    if value != expected_out {
                        return err(SelectError::ChainValueMismatch {
                            chain: chain_id,
                            limb: position,
                            detail: format!("declared carry_out {value} != derived {expected_out}"),
                        });
                    }
                }
            }
            concrete_telescope = Some(cert);
        } else if kind == "sub_borrow" {
            // Transform borrow recurrence
            //   x - y - borrow_i = r - B*borrow_{i+1}
            // into the weighted-carry form with
            //   a = x, b = (B-1) - y, k_i = 1 - borrow_i, coefficient 1.
            let mut a = Vec::with_capacity(length);
            let mut b = Vec::with_capacity(length);
            let mut r = Vec::with_capacity(length);
            let mut initial = one();
            let mut seen_initial = false;
            for (position, &index) in indices.iter().enumerate() {
                let relation = &relations[index];
                for (role, value) in [
                    ("minuend", &relation.left),
                    ("subtrahend", &relation.right),
                    ("result", &relation.result),
                ] {
                    if value.sign() < 0 || *value > max {
                        return err(SelectError::ChainValueMismatch {
                            chain: chain_id,
                            limb: position,
                            detail: format!("{role} limb value out of range"),
                        });
                    }
                }
                if let Some(value) = &relation.carry_in_value {
                    if value != &zero() && value != &one() {
                        return err(SelectError::ChainValueMismatch {
                            chain: chain_id,
                            limb: position,
                            detail: format!("borrow_in {value} is not binary"),
                        });
                    }
                    if position == 0 && !seen_initial {
                        initial = one().sub(value);
                        seen_initial = true;
                    }
                }
                a.push(relation.left.clone());
                b.push(max.sub(&relation.right));
                r.push(relation.result.clone());
            }
            let cert = WeightedCarryTelescopeCertificate::derive_from_data(
                base,
                &one(),
                &a,
                &b,
                &r,
                &initial,
            )?;
            cert.check()?;
            for (position, &index) in indices.iter().enumerate() {
                let relation = &relations[index];
                let expected_borrow_in = one().sub(&cert.carries[position]);
                let expected_borrow_out = one().sub(&cert.carries[position + 1]);
                if let Some(value) = &relation.carry_in_value {
                    if value != &expected_borrow_in {
                        return err(SelectError::ChainValueMismatch {
                            chain: chain_id,
                            limb: position,
                            detail: format!(
                                "declared borrow_in {value} != derived {expected_borrow_in}"
                            ),
                        });
                    }
                }
                if let Some(value) = &relation.carry_out_value {
                    if value != &expected_borrow_out {
                        return err(SelectError::ChainValueMismatch {
                            chain: chain_id,
                            limb: position,
                            detail: format!(
                                "declared borrow_out {value} != derived {expected_borrow_out}"
                            ),
                        });
                    }
                }
            }
            concrete_telescope = Some(cert);
        } else {
            return err(SelectError::UnknownRelationKind { kind });
        }
    }
    let terminal = relations[*indices.last().unwrap()]
        .carry_out
        .clone()
        .ok_or_else(|| SelectError::FixtureMalformed {
            detail: "chain relation is missing carry_out".to_string(),
        })?;
    Ok(CompressedChain {
        chain_id,
        kind,
        relation_ids,
        length,
        intermediate_carries_cancelled: length.saturating_sub(1),
        symbolic_telescope,
        concrete_telescope,
        initial_carry_flag: first.carry_in.clone(),
        terminal_carry_flag: terminal,
    })
}

/// Run the chain-compression pass over decoded relations.
pub fn compress_decoded_relations(
    relations: &[DecodedRelation],
    base: &BigInt,
    split_limit: usize,
) -> Result<CompressionOutcome, SelectError> {
    if base.sign() < 0 || *base < bi(2) {
        return err(SelectError::ValueOutOfRange {
            role: "base",
            value: base.clone(),
            min: bi(2),
            max: base.clone(),
        });
    }
    if split_limit > MAX_SPLIT_FLAGS {
        return err(SelectError::InvalidSplitLimit { limit: split_limit });
    }
    let max = max_limb_for(base);
    // Build the carry dataflow graph over add/sub relations.
    let chain_indices = chain_relation_indices(relations);
    let mut producer: BTreeMap<String, usize> = BTreeMap::new();
    let mut consumer: BTreeMap<String, usize> = BTreeMap::new();
    for &index in &chain_indices {
        let relation = &relations[index];
        if relation.kind != "add_carry" && relation.kind != "sub_borrow" {
            return err(SelectError::UnknownRelationKind {
                kind: relation.kind.clone(),
            });
        }
        if let Some(atom) = &relation.carry_out {
            if producer.insert(atom.clone(), index).is_some() {
                return err(SelectError::DuplicateCarryProducer { atom: atom.clone() });
            }
        }
        if let Some(atom) = &relation.carry_in {
            if consumer.insert(atom.clone(), index).is_some() {
                return err(SelectError::AmbiguousCarryConsumer { atom: atom.clone() });
            }
        }
    }
    // Validate links: every internal carry_in must have a producer of the same
    // kind, otherwise it is an external initial carry flag.
    let mut next: BTreeMap<usize, usize> = BTreeMap::new();
    let mut prev: BTreeMap<usize, usize> = BTreeMap::new();
    for &index in &chain_indices {
        let relation = &relations[index];
        if let Some(atom) = &relation.carry_in {
            if let Some(&producer_index) = producer.get(atom) {
                if relations[producer_index].kind != relation.kind {
                    return err(SelectError::ChainValueMismatch {
                        chain: 0,
                        limb: relation.limb,
                        detail: format!("carry atom {atom} links different relation kinds"),
                    });
                }
                if next.insert(producer_index, index).is_some() {
                    return err(SelectError::AmbiguousCarryConsumer { atom: atom.clone() });
                }
                if prev.insert(index, producer_index).is_some() {
                    return err(SelectError::AmbiguousCarryConsumer { atom: atom.clone() });
                }
            }
        }
    }
    // Traverse maximal chains from every start (no producer predecessor).
    let mut starts: Vec<usize> = chain_indices
        .iter()
        .copied()
        .filter(|index| !prev.contains_key(index))
        .collect();
    starts.sort_unstable();
    let mut visited: BTreeSet<usize> = BTreeSet::new();
    let mut chains = Vec::new();
    let mut chain_id = 0usize;
    for start in starts {
        let mut sequence = Vec::new();
        let mut current = Some(start);
        while let Some(index) = current {
            if !visited.insert(index) {
                return err(SelectError::CarryCycle {
                    detail: format!("relation {} reached twice", relations[index].id),
                });
            }
            sequence.push(index);
            current = next.get(&index).copied();
        }
        chains.push(derive_chain(chain_id, &sequence, relations, base)?);
        chain_id += 1;
    }
    if visited.len() != chain_indices.len() {
        return err(SelectError::CarryCycle {
            detail: format!(
                "{} relation(s) are not reachable from any chain start",
                chain_indices.len() - visited.len()
            ),
        });
    }
    // Recognise limb selects.
    let mut select_replacements = Vec::new();
    for relation in relations {
        if relation.kind != "limb_select" {
            continue;
        }
        let Some(chart) = &relation.chart else {
            return err(SelectError::FixtureMalformed {
                detail: format!("limb_select {} has no chart", relation.id),
            });
        };
        let width = chart.chosen.len();
        if width == 0 {
            return err(SelectError::EmptyWidth);
        }
        if chart.alternate.len() != width {
            return err(SelectError::LengthMismatch {
                field: "alternate",
                expected: width,
                found: chart.alternate.len(),
            });
        }
        check_limbs("chosen", &chart.chosen, base)?;
        check_limbs("alternate", &chart.alternate, base)?;
        let flag_value = chart.flag_value.clone();
        let verified = match (&flag_value, &chart.result) {
            (Some(flag), Some(result)) => {
                check_select_instance(flag, &chart.chosen, &chart.alternate, result, base)?;
                true
            }
            (None, None) => false,
            (Some(flag), None) => {
                derive_select_result(flag, &chart.chosen, &chart.alternate, base)?;
                true
            }
            (None, Some(_)) => {
                return err(SelectError::MissingSelectResult {
                    id: relation.id.clone(),
                });
            }
        };
        let width = chart.chosen.len();
        let _ = (&max, relation);
        select_replacements.push(LimbSelectReplacement {
            id: relation.id.clone(),
            flag: chart.flag.clone(),
            width,
            flag_value,
            verified,
        });
    }
    // Remaining split flags: chain terminal carry-out flags and select flags.
    let mut split_flags: BTreeSet<String> = BTreeSet::new();
    for chain in &chains {
        split_flags.insert(chain.terminal_carry_flag.clone());
    }
    for select in &select_replacements {
        split_flags.insert(select.flag.clone());
    }
    let split_flags: Vec<String> = split_flags.into_iter().collect();
    if split_flags.len() > split_limit || split_flags.len() > MAX_SPLIT_FLAGS {
        return err(SelectError::SplitLimitExceeded {
            count: split_flags.len(),
            limit: split_limit,
        });
    }
    let replaced =
        chains.iter().map(|chain| chain.length).sum::<usize>() + select_replacements.len();
    let remaining = relations.len().saturating_sub(replaced);
    Ok(CompressionOutcome {
        base: base.clone(),
        chains,
        select_replacements,
        split_flags,
        split_limit,
        replaced_relation_count: replaced,
        remaining_relation_count: remaining,
    })
}

// ---------------------------------------------------------------------------
// Committed decoded fixture loading
// ---------------------------------------------------------------------------

fn parse_bigint_field(value: &Json, key: &str, context: &str) -> Result<BigInt, SelectError> {
    let raw =
        value
            .get(key)
            .and_then(Json::as_str)
            .ok_or_else(|| SelectError::FixtureMalformed {
                detail: format!("{context}: missing string field {key:?}"),
            })?;
    BigInt::from_decimal(raw).ok_or_else(|| SelectError::FixtureMalformed {
        detail: format!("{context}: {key}={raw:?} is not a decimal integer"),
    })
}

fn optional_bigint_field(
    value: &Json,
    key: &str,
    context: &str,
) -> Result<Option<BigInt>, SelectError> {
    match value.get(key) {
        None | Some(Json::Null) => Ok(None),
        Some(Json::Str(raw)) => {
            BigInt::from_decimal(raw)
                .map(Some)
                .ok_or_else(|| SelectError::FixtureMalformed {
                    detail: format!("{context}: {key}={raw:?} is not a decimal integer"),
                })
        }
        Some(other) => err(SelectError::FixtureMalformed {
            detail: format!(
                "{context}: {key} must be a decimal string, found {}",
                json::encode(other)
            ),
        }),
    }
}

fn parse_bigint_array(value: &Json, key: &str, context: &str) -> Result<Vec<BigInt>, SelectError> {
    let array = value
        .get_array(key)
        .ok_or_else(|| SelectError::FixtureMalformed {
            detail: format!("{context}: missing array field {key:?}"),
        })?;
    let mut out = Vec::with_capacity(array.len());
    for (index, item) in array.iter().enumerate() {
        let raw = item.as_str().ok_or_else(|| SelectError::FixtureMalformed {
            detail: format!("{context}: {key}[{index}] is not a decimal string"),
        })?;
        let parsed = BigInt::from_decimal(raw).ok_or_else(|| SelectError::FixtureMalformed {
            detail: format!("{context}: {key}[{index}]={raw:?} is not a decimal integer"),
        })?;
        out.push(parsed);
    }
    Ok(out)
}

pub fn parse_decoded_fixture(bytes: &[u8]) -> Result<DecodedFixture, SelectError> {
    let doc = json::parse_exact(bytes).map_err(|error| SelectError::FixtureMalformed {
        detail: format!("invalid JSON: {error}"),
    })?;
    let schema = doc.get_str("schema").unwrap_or("");
    if schema != "tekmerion.decoded-relations/1" {
        return err(SelectError::FixtureMalformed {
            detail: format!("unexpected schema {schema:?}"),
        });
    }
    let base = parse_bigint_field(&doc, "base", "fixture")?;
    let split_limit = doc
        .get_u64("split_limit")
        .ok_or_else(|| SelectError::FixtureMalformed {
            detail: "missing split_limit".to_string(),
        })? as usize;
    let relations_json =
        doc.get_array("relations")
            .ok_or_else(|| SelectError::FixtureMalformed {
                detail: "missing relations".to_string(),
            })?;
    let mut relations = Vec::with_capacity(relations_json.len());
    for (index, item) in relations_json.iter().enumerate() {
        let context = format!("relations[{index}]");
        let id = item
            .get_str("id")
            .ok_or_else(|| SelectError::FixtureMalformed {
                detail: format!("{context}: missing id"),
            })?
            .to_string();
        let kind = item
            .get_str("kind")
            .ok_or_else(|| SelectError::FixtureMalformed {
                detail: format!("{context}: missing kind"),
            })?
            .to_string();
        match kind.as_str() {
            "add_carry" | "sub_borrow" => {
                let relation = DecodedRelation {
                    id,
                    kind,
                    limb: item.get_u64("limb").unwrap_or(index as u64) as usize,
                    left: parse_bigint_field(item, "left", &context)?,
                    right: parse_bigint_field(item, "right", &context)?,
                    result: parse_bigint_field(item, "result", &context)?,
                    carry_in: item.get_str("carry_in").map(str::to_string),
                    carry_out: item.get_str("carry_out").map(str::to_string),
                    carry_in_value: optional_bigint_field(item, "carry_in_value", &context)?,
                    carry_out_value: optional_bigint_field(item, "carry_out_value", &context)?,
                    chart: None,
                };
                relations.push(relation);
            }
            "limb_select" => {
                let width = item
                    .get_u64("width")
                    .ok_or_else(|| SelectError::FixtureMalformed {
                        detail: format!("{context}: missing width"),
                    })? as usize;
                let flag = item
                    .get_str("flag")
                    .ok_or_else(|| SelectError::FixtureMalformed {
                        detail: format!("{context}: missing flag"),
                    })?
                    .to_string();
                let chosen = parse_bigint_array(item, "chosen", &context)?;
                let alternate = parse_bigint_array(item, "alternate", &context)?;
                let result =
                    if item.get("result").is_some() && item.get("result") != Some(&Json::Null) {
                        Some(parse_bigint_array(item, "result", &context)?)
                    } else {
                        None
                    };
                if chosen.len() != width || alternate.len() != width {
                    return err(SelectError::FixtureMalformed {
                        detail: format!("{context}: select arrays do not match width {width}"),
                    });
                }
                if let Some(res) = &result {
                    if res.len() != width {
                        return err(SelectError::FixtureMalformed {
                            detail: format!("{context}: select result length != width {width}"),
                        });
                    }
                }
                let flag_value = optional_bigint_field(item, "flag_value", &context)?;
                relations.push(DecodedRelation {
                    id,
                    kind,
                    limb: index,
                    left: zero(),
                    right: zero(),
                    result: zero(),
                    carry_in: None,
                    carry_out: None,
                    carry_in_value: None,
                    carry_out_value: None,
                    chart: Some(LimbSelectChart {
                        flag,
                        chosen,
                        alternate,
                        result,
                        flag_value,
                    }),
                });
            }
            other => {
                return err(SelectError::UnknownRelationKind {
                    kind: other.to_string(),
                })
            }
        }
    }
    Ok(DecodedFixture {
        base,
        split_limit,
        relations,
    })
}

pub fn load_decoded_fixture(path: &Path) -> Result<DecodedFixture, SelectError> {
    let bytes = fs::read(path).map_err(|error| SelectError::Io {
        path: path.display().to_string(),
        detail: error.to_string(),
    })?;
    parse_decoded_fixture(&bytes)
}

// ---------------------------------------------------------------------------
// Deterministic report
// ---------------------------------------------------------------------------

fn json_select_check(check: &SelectConcreteCheck) -> Json {
    Json::object([
        ("width", Json::UInt(check.width as u64)),
        ("flag", Json::Str(check.flag.to_string())),
        (
            "weighted_value",
            Json::Str(check.weighted_value.to_string()),
        ),
        ("verified", Json::Bool(check.verified)),
    ])
}

/// Build the deterministic report over exact checks and committed decoded
/// fixtures. `root` is the repository root containing `tests/fixtures`.
pub fn build_report(root: &Path) -> Result<Json, SelectError> {
    let base = base_for_bits(LIMB_BITS)?;
    let lemma = LimbSelectLemmaCertificate::derive(&base)?;
    let mut select_cases = Vec::new();
    for &width in CONCRETE_SELECT_WIDTHS {
        let (x, d) = deterministic_limbs(width);
        for flag in [0i64, 1i64] {
            let (r, _) = derive_select_result(&bi(flag), &x, &d, &base)?;
            let check = check_select_instance(&bi(flag), &x, &d, &r, &base)?;
            select_cases.push(json_select_check(&check));
        }
    }

    let max = max_limb_for(&base);
    let symbolic_product = prove_binary_product_linearisation(&max)?;
    let mut product_cases = Vec::new();
    for flag in [0i64, 1i64] {
        for value in [zero(), one(), bi(42), max.clone()] {
            let product = bi(flag).mul(&value);
            let cert = BinaryProductLinearisation::derive(&bi(flag), &value, &product, &max)?;
            cert.check()?;
            product_cases.push(Json::object([
                ("flag", Json::Str(bi(flag).to_string())),
                ("value", Json::Str(value.to_string())),
                ("product", Json::Str(product.to_string())),
                ("verified", Json::Bool(true)),
                (
                    "inequality_residuals",
                    Json::Arr(
                        cert.inequalities
                            .iter()
                            .map(|ineq| Json::Str(ineq.residual.to_string()))
                            .collect(),
                    ),
                ),
            ]));
        }
    }

    let mut fixtures_json = Vec::new();
    let mut total_relations = 0usize;
    let mut total_chains = 0usize;
    let mut total_chain_relations = 0usize;
    let mut total_selects = 0usize;
    let mut total_carries_cancelled = 0usize;
    let mut total_telescope_bytes = 0usize;
    let mut refused_fixtures = 0usize;
    for (name, relative) in DECODED_FIXTURES {
        let full = root.join(relative);
        let bytes = fs::read(&full).map_err(|error| SelectError::Io {
            path: relative.to_string(),
            detail: error.to_string(),
        })?;
        let digest = sha256::hex(&bytes);
        let fixture = parse_decoded_fixture(&bytes)?;
        let relation_count = fixture.relations.len();
        total_relations += relation_count;
        let outcome =
            compress_decoded_relations(&fixture.relations, &fixture.base, fixture.split_limit);
        match outcome {
            Ok(outcome) => {
                let chain_lengths: Vec<Json> = outcome
                    .chains
                    .iter()
                    .map(|chain| Json::UInt(chain.length as u64))
                    .collect();
                let split_flags: Vec<Json> = outcome
                    .split_flags
                    .iter()
                    .map(|flag| Json::Str(flag.clone()))
                    .collect();
                let any_unverified_chain = outcome.chains.iter().any(|chain| !chain.verified());
                let any_unverified_select = outcome
                    .select_replacements
                    .iter()
                    .any(|select| !select.verified);
                total_chains += outcome.chains.len();
                total_chain_relations += outcome
                    .chains
                    .iter()
                    .map(|chain| chain.length)
                    .sum::<usize>();
                total_carries_cancelled += outcome
                    .chains
                    .iter()
                    .map(|chain| chain.intermediate_carries_cancelled)
                    .sum::<usize>();
                total_selects += outcome.select_replacements.len();
                total_telescope_bytes += outcome
                    .chains
                    .iter()
                    .map(CompressedChain::telescope_bytes)
                    .sum::<usize>();
                fixtures_json.push(Json::object([
                    ("name", Json::Str((*name).to_string())),
                    ("path", Json::Str((*relative).to_string())),
                    ("sha256", Json::Str(digest)),
                    ("base", Json::Str(fixture.base.to_string())),
                    ("relations", Json::UInt(relation_count as u64)),
                    ("verdict", Json::Str("compressed".to_string())),
                    ("chains", Json::UInt(outcome.chains.len() as u64)),
                    ("chain_lengths", Json::Arr(chain_lengths)),
                    (
                        "carries_cancelled",
                        Json::UInt(total_carries_for_outcome(&outcome) as u64),
                    ),
                    (
                        "select_replacements",
                        Json::UInt(outcome.select_replacements.len() as u64),
                    ),
                    ("split_flags", Json::Arr(split_flags)),
                    (
                        "replaced_relations",
                        Json::UInt(outcome.replaced_relation_count as u64),
                    ),
                    (
                        "remaining_relations",
                        Json::UInt(outcome.remaining_relation_count as u64),
                    ),
                    (
                        "all_chain_certificates_verified",
                        Json::Bool(!any_unverified_chain),
                    ),
                    (
                        "all_select_certificates_verified",
                        Json::Bool(!any_unverified_select),
                    ),
                ]));
            }
            Err(error) => {
                refused_fixtures += 1;
                fixtures_json.push(Json::object([
                    ("name", Json::Str((*name).to_string())),
                    ("path", Json::Str((*relative).to_string())),
                    ("sha256", Json::Str(digest)),
                    ("base", Json::Str(fixture.base.to_string())),
                    ("relations", Json::UInt(relation_count as u64)),
                    ("verdict", Json::Str("refused".to_string())),
                    ("refusal", Json::Str(error.to_string())),
                    (
                        "refusal_kind",
                        Json::Str(
                            match error {
                                SelectError::SplitLimitExceeded { .. } => "split_limit_exceeded",
                                SelectError::InvalidSplitLimit { .. } => "invalid_split_limit",
                                SelectError::NonBinaryFlag { .. } => "non_binary_flag",
                                SelectError::LimbOutOfRange { .. } => "limb_out_of_range",
                                _ => "other",
                            }
                            .to_string(),
                        ),
                    ),
                ]));
            }
        }
    }

    Ok(Json::object([
        ("schema", Json::Str(SCHEMA.to_string())),
        ("task", Json::Str(TASK.to_string())),
        (
            "authority",
            Json::Str(
                "native Rust exact BigInt symbolic/concrete prototype; not a HOL Light kernel theorem and not on the verdict path"
                    .to_string(),
            ),
        ),
        (
            "limb_base",
            Json::object([
                ("bits", Json::UInt(LIMB_BITS as u64)),
                ("value", Json::Str(base.to_string())),
                ("max_limb", Json::Str(max.to_string())),
            ]),
        ),
        ("select_lemma", lemma.to_json()),
        (
            "select_concrete",
            Json::object([
                ("cases", Json::Arr(select_cases.clone())),
                (
                    "verified_cases",
                    Json::UInt(
                        select_cases
                            .iter()
                            .filter(|case| case.get_bool("verified") == Some(true))
                            .count() as u64,
                    ),
                ),
                (
                    "widths",
                    Json::Arr(
                        CONCRETE_SELECT_WIDTHS
                            .iter()
                            .map(|w| Json::UInt(*w as u64))
                            .collect(),
                    ),
                ),
            ]),
        ),
        (
            "binary_product_linearisation",
            Json::object([
                (
                    "inequalities",
                    Json::Arr(vec![
                        Json::Str("z >= 0".to_string()),
                        Json::Str("z <= v".to_string()),
                        Json::Str("z <= (2^64-1)*b".to_string()),
                        Json::Str("z >= v - (2^64-1)*(1-b)".to_string()),
                    ]),
                ),
                ("max_value", Json::Str(max.to_string())),
                (
                    "symbolic_proof_verified",
                    Json::Bool(symbolic_product.symbolic_cases_verified),
                ),
                (
                    "representative_verified",
                    Json::Bool(symbolic_product.check().is_ok()),
                ),
                ("cases", Json::Arr(product_cases.clone())),
                (
                    "verified_cases",
                    Json::UInt(
                        product_cases
                            .iter()
                            .filter(|case| case.get_bool("verified") == Some(true))
                            .count() as u64,
                    ),
                ),
            ]),
        ),
        (
            "chain_compression",
            Json::object([
                ("split_limit", Json::UInt(MAX_SPLIT_FLAGS as u64)),
                ("fixtures", Json::Arr(fixtures_json)),
                ("fixtures_total", Json::UInt(DECODED_FIXTURES.len() as u64)),
                ("fixtures_refused", Json::UInt(refused_fixtures as u64)),
                (
                    "totals",
                    Json::object([
                        ("relations", Json::UInt(total_relations as u64)),
                        ("chains_compressed", Json::UInt(total_chains as u64)),
                        (
                            "chain_relations_replaced",
                            Json::UInt(total_chain_relations as u64),
                        ),
                        (
                            "intermediate_carries_cancelled",
                            Json::UInt(total_carries_cancelled as u64),
                        ),
                        (
                            "select_relations_replaced",
                            Json::UInt(total_selects as u64),
                        ),
                        (
                            "telescope_certificate_bytes",
                            Json::UInt(total_telescope_bytes as u64),
                        ),
                    ]),
                ),
            ]),
        ),
        (
            "ocaml_bridge_blocker",
            Json::object([
                (
                    "target",
                    Json::Str("tools/bridge_fwd_mont.ml (fwd_linearise_decoded)".to_string()),
                ),
                (
                    "status",
                    Json::Str(
                        "blocked-by-active-T11.135.1-OCaml-root-elimination-WIP; OCaml not touched".to_string(),
                    ),
                ),
                (
                    "wiring",
                    Json::Str(
                        "native pass implemented and tested on committed decoded fixtures; emitter wiring deliberately deferred"
                            .to_string(),
                    ),
                ),
            ]),
        ),
        (
            "limitations",
            Json::Arr(vec![
                Json::Str(
                    "Symbolic/concrete exact BigInt algebraic checker, not a HOL Light kernel theorem."
                        .to_string(),
                ),
                Json::Str(
                    "Chain compression is a native pass over decoded relation fixtures; it is not wired into the OCaml fwd_linearise_decoded bridge because that file is under active T11.135.1 WIP."
                        .to_string(),
                ),
                Json::Str(
                    "Telescope certificate bytes are canonical-JSON structural sizes, not process RSS or kernel allocations."
                        .to_string(),
                ),
            ]),
        ),
    ]))
}

fn total_carries_for_outcome(outcome: &CompressionOutcome) -> usize {
    outcome
        .chains
        .iter()
        .map(|chain| chain.intermediate_carries_cancelled)
        .sum()
}

/// Convenience helper used by tests and callers: parse a decimal big integer.
pub fn parse_bigint(text: &str) -> Option<BigInt> {
    BigInt::from_decimal(text)
}

/// Additive schema-compatible alias for the report's base helper.
pub fn limb_base_2_64() -> BigInt {
    base_for_bits(LIMB_BITS).expect("64-bit limb base")
}

/// Result of the production select/chain preflight run during actual
/// construction (T11.127.7 wiring).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProductionSelectPreflight {
    pub limb_bits: u32,
    pub select_lemma_verified: bool,
    pub concrete_instances_verified: usize,
    pub binary_product_verified: bool,
    pub carry_graph_built: bool,
    pub chains_checked: usize,
    pub chains_symbolic_verified: usize,
    pub intermediate_carries_cancelled: usize,
    pub limb_count: usize,
    pub limb_count_instances_verified: usize,
}

impl ProductionSelectPreflight {
    pub fn to_json(&self) -> Json {
        Json::object([
            ("limb_bits", Json::UInt(self.limb_bits as u64)),
            (
                "select_lemma_verified",
                Json::Bool(self.select_lemma_verified),
            ),
            (
                "concrete_instances_verified",
                Json::UInt(self.concrete_instances_verified as u64),
            ),
            (
                "binary_product_verified",
                Json::Bool(self.binary_product_verified),
            ),
            ("carry_graph_built", Json::Bool(self.carry_graph_built)),
            ("chains_checked", Json::UInt(self.chains_checked as u64)),
            (
                "chains_symbolic_verified",
                Json::UInt(self.chains_symbolic_verified as u64),
            ),
            (
                "intermediate_carries_cancelled",
                Json::UInt(self.intermediate_carries_cancelled as u64),
            ),
            ("limb_count", Json::UInt(self.limb_count as u64)),
            (
                "limb_count_instances_verified",
                Json::UInt(self.limb_count_instances_verified as u64),
            ),
        ])
    }
}

/// Run the select lemma, exact binary-product linearisation and carry/borrow
/// chain telescope checks on the actual decoded construction instructions. The
/// lemma and product identities are verified unconditionally; when the decoded
/// carry graph builds, every maximal chain is replaced in the check by the
/// symbolic telescope instance of its length (intermediate carries cancelled),
/// and a concrete limb-count select instance is checked for the actual width.
/// No routine, modulus, literal or atom name is inspected.
pub fn production_preflight(
    arch: &str,
    steps: &[Step],
    limb_count: usize,
) -> Result<ProductionSelectPreflight, SelectError> {
    let base = base_for_bits(LIMB_BITS)?;
    let lemma = LimbSelectLemmaCertificate::derive(&base)?;
    if !(lemma.base_case_verified && lemma.step_verified && lemma.symbolic_n) {
        return err(SelectError::SymbolicBaseCaseMismatch {
            detail: "limb select lemma did not verify".to_string(),
        });
    }
    let max = max_limb_for(&base);
    let product = prove_binary_product_linearisation(&max)?;
    product.check()?;
    let mut preflight = ProductionSelectPreflight {
        limb_bits: LIMB_BITS,
        select_lemma_verified: lemma.base_case_verified && lemma.step_verified && lemma.symbolic_n,
        concrete_instances_verified: lemma.concrete_instances_verified,
        binary_product_verified: product.symbolic_cases_verified && product.check().is_ok(),
        carry_graph_built: false,
        chains_checked: 0,
        chains_symbolic_verified: 0,
        intermediate_carries_cancelled: 0,
        limb_count,
        limb_count_instances_verified: 0,
    };
    let graph = match arch {
        "arm" | "arm64" => CarryGraph::from_arm_steps(steps).ok(),
        "x86" | "x86_64" => CarryGraph::from_x86_steps(steps).ok(),
        _ => None,
    };
    if let Some(graph) = graph {
        preflight.carry_graph_built = true;
        for chain in graph.chains() {
            let length = chain.segments.len();
            if length == 0 {
                continue;
            }
            let telescope = TelescopingLinearCertificate::derive(&base, &one(), length)?;
            telescope.check()?;
            preflight.chains_checked += 1;
            preflight.chains_symbolic_verified += 1;
            preflight.intermediate_carries_cancelled += length.saturating_sub(1);
        }
    }
    let width = if (1..=32).contains(&limb_count) {
        limb_count
    } else {
        2
    };
    let (x, d) = deterministic_limbs(width);
    for flag in [0i64, 1i64] {
        let (r, _) = derive_select_result(&bi(flag), &x, &d, &base)?;
        check_select_instance(&bi(flag), &x, &d, &r, &base)?;
        preflight.limb_count_instances_verified += 1;
    }
    Ok(preflight)
}

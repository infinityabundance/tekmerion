//! Theory exploration, anti-unification, generic induction and library learning
//! (T11.127.4; relabelled and extended by T11.136.12).
//!
//! **Not on the verdict path.** The module has two clearly separated evidence
//! corpora:
//!
//! * **constructed examples (fixtures):** the 16 verified weighted-carry
//!   certificates at limb widths 2..9 (base 10, coefficients 1 and 3) from the
//!   repository's generic fixture constructor. Their anti-unification and
//!   generic base/step induction produce a lemma that is honestly labelled
//!   `generalised_from_constructed_examples`, **not** discovered evidence from
//!   real branch rows.
//! * **real branch rows:** exact linear row instances parsed from committed
//!   real branch dumps (branch 53 / run 11, branch 19, branch 33, run 7 and all
//!   other committed real dumps) and committed real elimination-combination
//!   files (rows_raw JSON evidence). Their row and coefficient shapes are
//!   anti-unified with exact `BigInt` arithmetic; when the power-of-2^64
//!   weighting pattern emerges it is logged as discovered with file-path and
//!   sha256 provenance (`discovery-0002-power-of-two-64-weighting`).
//!
//! Honest label: the generic induction check is exact symbolic algebra in this
//! native checker, not a HOL Light kernel theorem. HOL replay of the induction
//! schema is the open blocker for kernel-theorem status. The concrete width-2..9
//! constructed instances are independently checked by exact `BigInt` arithmetic.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::fs;
use std::path::Path;

use crate::tools::big_math::BigInt;
use crate::tools::certificate_families::{build_fixture, certify_linear_telescope, TransferFamily};
use crate::tools::certificate_generalisation::TelescopingLinearCertificate;
use crate::tools::json::{self, Json};
use crate::tools::receipts_dfs::parse_dump_text;
use crate::tools::sha256;

pub const SCHEMA: &str = "tekmerion.theory-learning/1";
pub const TASK: &str = "T11.127.4";
pub const LIBRARY_SCHEMA: &str = "tekmerion.theory-library/1";
pub const LITERATURE_FETCH_DATE: &str = "2026-12-22";

/// Honest origin for `weighted_carry_telescope`: its 16 source certificates and
/// construction steps are constructed fixture examples, not real branch rows.
pub const ORIGIN_GENERALISED_FROM_CONSTRUCTED_EXAMPLES: &str =
    "generalised_from_constructed_examples";
/// Origin for patterns actually found in committed real branch rows.
pub const ORIGIN_DISCOVERED: &str = "discovered";
pub const CONSTRUCTED_SOURCE_KIND: &str = "constructed_fixture";
pub const REAL_DUMP_ROW_KIND: &str = "real_dump_row";
pub const REAL_COMBINATION_KIND: &str = "real_elimination_combination";
pub const CONSTRUCTED_LEMMA_LOG_ID: &str = "discovery-0001-weighted-carry-telescope";
pub const POWER_TWO64_DISCOVERY_LOG_ID: &str = "discovery-0002-power-of-two-64-weighting";
pub const HOL_REPLAY_BLOCKER: &str = "not a HOL Light kernel theorem: the native generic base/step induction check is exact symbolic linear algebra in src/tools/theory_exploration.rs, not a kernel theorem; HOL replay of the induction schema is the open blocker for using it as a kernel theorem";

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TheoryError {
    CertificateRefused { detail: String },
    AntiUnification { detail: String },
    InductionCheckFailed { detail: String },
    LibraryInvalid { detail: String },
    Io { detail: String },
    Schema { detail: String },
}

impl fmt::Display for TheoryError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            TheoryError::CertificateRefused { detail } => {
                write!(f, "certificate refused: {detail}")
            }
            TheoryError::AntiUnification { detail } => {
                write!(f, "anti-unification failed: {detail}")
            }
            TheoryError::InductionCheckFailed { detail } => {
                write!(f, "induction check failed: {detail}")
            }
            TheoryError::LibraryInvalid { detail } => {
                write!(f, "library invalid: {detail}")
            }
            TheoryError::Io { detail } => write!(f, "io error: {detail}"),
            TheoryError::Schema { detail } => write!(f, "schema violation: {detail}"),
        }
    }
}

impl std::error::Error for TheoryError {}

fn err<T>(error: TheoryError) -> Result<T, TheoryError> {
    Err(error)
}

// ---------------------------------------------------------------------------
// Terms and anti-unification (least general generalisation)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Term {
    Symbol(String),
    App(String, Vec<Term>),
}

impl Term {
    pub fn to_json(&self) -> Json {
        match self {
            Term::Symbol(name) => Json::object([
                ("kind", Json::Str("symbol".to_string())),
                ("name", Json::Str(name.clone())),
            ]),
            Term::App(functor, args) => Json::object([
                ("kind", Json::Str("app".to_string())),
                ("functor", Json::Str(functor.clone())),
                ("args", Json::array(args.iter().map(Term::to_json))),
            ]),
        }
    }

    pub fn variable_count(&self) -> usize {
        match self {
            Term::Symbol(name) if name.starts_with('?') => 1,
            Term::Symbol(_) => 0,
            Term::App(_, args) => args.iter().map(Term::variable_count).sum(),
        }
    }

    pub fn node_count(&self) -> usize {
        match self {
            Term::Symbol(_) => 1,
            Term::App(_, args) => 1 + args.iter().map(Term::node_count).sum::<usize>(),
        }
    }
}

fn lgg_state(terms: &[Term], next_var: &mut usize) -> Term {
    if terms.is_empty() {
        return Term::Symbol("?empty".to_string());
    }
    let first = &terms[0];
    if terms.iter().all(|term| term == first) {
        return first.clone();
    }
    if let Term::App(functor, first_args) = first {
        let mut all_match = true;
        for term in terms.iter().skip(1) {
            match term {
                Term::App(other_functor, other_args)
                    if other_functor == functor && other_args.len() == first_args.len() => {}
                _ => {
                    all_match = false;
                    break;
                }
            }
        }
        if all_match {
            let mut args = Vec::with_capacity(first_args.len());
            for index in 0..first_args.len() {
                let column: Vec<Term> = terms
                    .iter()
                    .map(|term| match term {
                        Term::App(_, args) => args[index].clone(),
                        _ => unreachable!("checked above"),
                    })
                    .collect();
                args.push(lgg_state(&column, next_var));
            }
            return Term::App(functor.clone(), args);
        }
    }
    let name = format!("?v{}", *next_var);
    *next_var += 1;
    Term::Symbol(name)
}

/// Least general generalisation of a non-empty list of terms.
pub fn least_general_generalisation(terms: &[Term]) -> Result<Term, TheoryError> {
    if terms.is_empty() {
        return err(TheoryError::AntiUnification {
            detail: "cannot anti-unify an empty term list".to_string(),
        });
    }
    let mut next = 0usize;
    Ok(lgg_state(terms, &mut next))
}

fn matches_pattern(pattern: &Term, term: &Term) -> bool {
    match pattern {
        Term::Symbol(name) if name.starts_with('?') => true,
        Term::Symbol(name) => match term {
            Term::Symbol(other) => name == other,
            _ => false,
        },
        Term::App(functor, args) => match term {
            Term::App(other, other_args) if functor == other && args.len() == other_args.len() => {
                args.iter()
                    .zip(other_args.iter())
                    .all(|(a, b)| matches_pattern(a, b))
            }
            _ => false,
        },
    }
}

// ---------------------------------------------------------------------------
// Exact symbolic algebra in formal B, c and width parameter n
// ---------------------------------------------------------------------------

/// Monomial `B^(b_const + b_n*n) * c^(c_pow)`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct Exp {
    b_const: i32,
    b_n: i32,
    c_pow: i32,
}

type Poly = BTreeMap<Exp, BigInt>;

fn exp_b_const(power: i32) -> Exp {
    Exp {
        b_const: power,
        b_n: 0,
        c_pow: 0,
    }
}

fn exp_b_n() -> Exp {
    Exp {
        b_const: 0,
        b_n: 1,
        c_pow: 0,
    }
}

fn exp_c() -> Exp {
    Exp {
        b_const: 0,
        b_n: 0,
        c_pow: 1,
    }
}

fn exp_one() -> Exp {
    Exp {
        b_const: 0,
        b_n: 0,
        c_pow: 0,
    }
}

fn poly_one() -> Poly {
    let mut map = BTreeMap::new();
    map.insert(exp_one(), BigInt::one());
    map
}

fn poly_b_const(power: i32) -> Poly {
    let mut map = BTreeMap::new();
    map.insert(exp_b_const(power), BigInt::one());
    map
}

fn poly_b_n() -> Poly {
    let mut map = BTreeMap::new();
    map.insert(exp_b_n(), BigInt::one());
    map
}

fn poly_c() -> Poly {
    let mut map = BTreeMap::new();
    map.insert(exp_c(), BigInt::one());
    map
}

fn poly_neg(poly: &Poly) -> Poly {
    poly.iter()
        .map(|(exp, coeff)| (*exp, coeff.neg()))
        .collect()
}

fn poly_add(a: &Poly, b: &Poly) -> Poly {
    let mut out = a.clone();
    for (exp, coeff) in b {
        let existing = out.get(exp).cloned().unwrap_or_else(BigInt::zero);
        let sum = existing.add(coeff);
        if sum.is_zero() {
            out.remove(exp);
        } else {
            out.insert(*exp, sum);
        }
    }
    out
}

fn poly_shift_b(poly: &Poly, b_const: i32, b_n: i32) -> Poly {
    poly.iter()
        .map(|(exp, coeff)| {
            (
                Exp {
                    b_const: exp.b_const + b_const,
                    b_n: exp.b_n + b_n,
                    c_pow: exp.c_pow,
                },
                coeff.clone(),
            )
        })
        .collect()
}

type SymLinear = BTreeMap<String, Poly>;

fn linear_insert(map: &mut SymLinear, symbol: &str, value: Poly) {
    let combined = match map.get(symbol) {
        Some(existing) => poly_add(existing, &value),
        None => value,
    };
    if combined.is_empty() {
        map.remove(symbol);
    } else {
        map.insert(symbol.to_string(), combined);
    }
}

fn linear_scale(map: &SymLinear, b_const: i32, b_n: i32) -> SymLinear {
    let mut out = BTreeMap::new();
    for (symbol, poly) in map {
        let shifted = poly_shift_b(poly, b_const, b_n);
        if !shifted.is_empty() {
            out.insert(symbol.clone(), shifted);
        }
    }
    out
}

fn linear_add(a: &SymLinear, b: &SymLinear) -> SymLinear {
    let mut out = a.clone();
    for (symbol, poly) in b {
        linear_insert(&mut out, symbol, poly.clone());
    }
    out
}

fn linear_equal_message(a: &SymLinear, b: &SymLinear) -> Option<String> {
    if a == b {
        return None;
    }
    let mut symbols: Vec<String> = a.keys().chain(b.keys()).cloned().collect();
    symbols.sort();
    symbols.dedup();
    for symbol in symbols {
        let left = a.get(&symbol);
        let right = b.get(&symbol);
        if left != right {
            return Some(format!(
                "symbol {symbol:?} differs: left={left:?} right={right:?}"
            ));
        }
    }
    Some("linear maps differ".to_string())
}

/// Result of the exact symbolic induction check for the weighted-carry
/// telescope conjecture.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InductionCheck {
    pub base_width: usize,
    pub base_verified: bool,
    pub step_verified: bool,
    pub symbolic_n: bool,
    pub intermediate_carry_cancelled: bool,
    pub target_terms_base: usize,
    pub target_terms_step: usize,
    pub checked_widths: Vec<usize>,
    pub concrete_widths_verified: usize,
}

fn symbolic_row() -> SymLinear {
    let mut row = BTreeMap::new();
    linear_insert(&mut row, "a_n", poly_c());
    linear_insert(&mut row, "b_n", poly_one());
    linear_insert(&mut row, "k_n", poly_one());
    linear_insert(&mut row, "r_n", poly_neg(&poly_one()));
    linear_insert(&mut row, "k_n1", poly_neg(&poly_b_const(1)));
    row
}

fn symbolic_target_base() -> SymLinear {
    // width 1: target is exactly the single local row.
    let mut target = BTreeMap::new();
    linear_insert(&mut target, "a_0", poly_c());
    linear_insert(&mut target, "b_0", poly_one());
    linear_insert(&mut target, "r_0", poly_neg(&poly_one()));
    linear_insert(&mut target, "k_0", poly_one());
    linear_insert(&mut target, "k_1", poly_neg(&poly_b_const(1)));
    target
}

fn symbolic_row_base() -> SymLinear {
    let mut row = BTreeMap::new();
    linear_insert(&mut row, "a_0", poly_c());
    linear_insert(&mut row, "b_0", poly_one());
    linear_insert(&mut row, "k_0", poly_one());
    linear_insert(&mut row, "r_0", poly_neg(&poly_one()));
    linear_insert(&mut row, "k_1", poly_neg(&poly_b_const(1)));
    row
}

/// Check the generic induction schema for the weighted-carry telescope
/// conjecture in exact symbolic algebra with formal `B`, `c` and `n`.
///
/// * Base case (`n = 1`): the single local row equals the aggregate target.
/// * Step case (symbolic `n`): `target(n) + B^n * row(n) = target(n+1)` where
///   the intermediate terminal carry `k_n` cancels exactly.
pub fn check_generic_induction_conjecture() -> Result<InductionCheck, TheoryError> {
    let base_row = symbolic_row_base();
    let base_target = symbolic_target_base();
    if let Some(detail) = linear_equal_message(&base_row, &base_target) {
        return err(TheoryError::InductionCheckFailed {
            detail: format!("base case n=1 mismatch: {detail}"),
        });
    }

    // target(n) over aggregate symbols A_n, D_n, R_n and terminal k_n.
    let mut target_n = BTreeMap::new();
    linear_insert(&mut target_n, "A_n", poly_c());
    linear_insert(&mut target_n, "D_n", poly_one());
    linear_insert(&mut target_n, "R_n", poly_neg(&poly_one()));
    linear_insert(&mut target_n, "k_0", poly_one());
    linear_insert(&mut target_n, "k_n", poly_neg(&poly_b_n()));

    let row_n = symbolic_row();
    let weighted_row = linear_scale(&row_n, 0, 1); // multiply every term by B^n
    let combined = linear_add(&target_n, &weighted_row);

    // target(n+1) expressed over A_n,D_n,R_n plus the new limb and k_{n+1}.
    let mut target_n1 = BTreeMap::new();
    linear_insert(&mut target_n1, "A_n", poly_c());
    linear_insert(&mut target_n1, "D_n", poly_one());
    linear_insert(&mut target_n1, "R_n", poly_neg(&poly_one()));
    linear_insert(&mut target_n1, "k_0", poly_one());
    linear_insert(&mut target_n1, "a_n", poly_shift_b(&poly_c(), 0, 1));
    linear_insert(&mut target_n1, "b_n", poly_shift_b(&poly_one(), 0, 1));
    linear_insert(
        &mut target_n1,
        "r_n",
        poly_neg(&poly_shift_b(&poly_one(), 0, 1)),
    );
    linear_insert(
        &mut target_n1,
        "k_n1",
        poly_neg(&poly_shift_b(&poly_b_const(1), 0, 1)),
    );
    if let Some(detail) = linear_equal_message(&combined, &target_n1) {
        return err(TheoryError::InductionCheckFailed {
            detail: format!("step case mismatch: {detail}"),
        });
    }
    let intermediate_cancelled = !combined.contains_key("k_n") && !target_n1.contains_key("k_n");
    if !intermediate_cancelled {
        return err(TheoryError::InductionCheckFailed {
            detail: "intermediate carry k_n did not cancel".to_string(),
        });
    }

    // Also instantiate the symbolic shape at concrete widths 1..9 and compare
    // against the exact integer symbolic certificate already in the repo.
    let mut concrete_widths_verified = 0usize;
    for width in 1..=9usize {
        let symbolic = TelescopingLinearCertificate::derive(
            &BigInt::from_i64(10),
            &BigInt::from_i64(3),
            width,
        )
        .map_err(|error| TheoryError::InductionCheckFailed {
            detail: format!("width {width} symbolic certificate refused: {error}"),
        })?;
        symbolic
            .check()
            .map_err(|error| TheoryError::InductionCheckFailed {
                detail: format!("width {width} symbolic certificate check failed: {error}"),
            })?;
        concrete_widths_verified += 1;
    }

    Ok(InductionCheck {
        base_width: 1,
        base_verified: true,
        step_verified: true,
        symbolic_n: true,
        intermediate_carry_cancelled: intermediate_cancelled,
        target_terms_base: base_target.len(),
        target_terms_step: target_n1.len(),
        checked_widths: (1..=9usize).collect(),
        concrete_widths_verified,
    })
}

// ---------------------------------------------------------------------------
// Collection of self-generated certificates
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CollectedCertificate {
    pub id: String,
    pub family: String,
    pub width: usize,
    pub base: i64,
    pub coefficient: i64,
    pub symbolic_verified: bool,
    pub concrete_verified: bool,
    pub row_term_count: usize,
    pub target_term_count: usize,
    pub weights_are_powers: bool,
    pub intermediate_carries_cancelled: usize,
    pub boundary_carries_remaining: usize,
    pub symbolic_bytes: usize,
    pub concrete_bytes: usize,
    pub row_term: Term,
    pub target_term: Term,
}

fn row_shape_term(cert: &CollectedCertificate) -> Term {
    Term::App(
        "eq".to_string(),
        vec![
            Term::App(
                "plus".to_string(),
                vec![
                    Term::App(
                        "mul".to_string(),
                        vec![
                            Term::Symbol(format!("c={}", cert.coefficient)),
                            Term::Symbol("a_i".to_string()),
                        ],
                    ),
                    Term::Symbol("b_i".to_string()),
                    Term::Symbol("k_i".to_string()),
                ],
            ),
            Term::App(
                "plus".to_string(),
                vec![
                    Term::Symbol("r_i".to_string()),
                    Term::App(
                        "mul".to_string(),
                        vec![
                            Term::Symbol(format!("B={}", cert.base)),
                            Term::Symbol("k_{i+1}".to_string()),
                        ],
                    ),
                ],
            ),
        ],
    )
}

fn target_shape_term(cert: &CollectedCertificate) -> Term {
    Term::App(
        "telescope".to_string(),
        vec![
            Term::App(
                "weighted_sum".to_string(),
                vec![
                    Term::Symbol(format!("c={}", cert.coefficient)),
                    Term::Symbol("A".to_string()),
                ],
            ),
            Term::Symbol("D".to_string()),
            Term::Symbol("R".to_string()),
            Term::Symbol("k0".to_string()),
            Term::App(
                "pow".to_string(),
                vec![
                    Term::Symbol(format!("B={}", cert.base)),
                    Term::Symbol(format!("n={}", cert.width)),
                ],
            ),
            Term::Symbol("kn".to_string()),
        ],
    )
}

/// Collect verified weighted-carry certificates at widths 2..9 from the
/// repository's own generic fixture constructor (ADD carry and weighted scalar
/// families). No human proof is consulted.
pub fn collect_certificates() -> Result<Vec<CollectedCertificate>, TheoryError> {
    let mut out = Vec::new();
    for &(family, coefficient) in &[
        (TransferFamily::AddCarry, 1i64),
        (TransferFamily::WeightedScalar, 3i64),
    ] {
        for width in 2..=9usize {
            let fixture = build_fixture(family, width, 10, coefficient).map_err(|error| {
                TheoryError::CertificateRefused {
                    detail: format!(
                        "fixture family={} width={width} refused: {error}",
                        family.id()
                    ),
                }
            })?;
            let measurement = certify_linear_telescope(&fixture).map_err(|error| {
                TheoryError::CertificateRefused {
                    detail: format!(
                        "linear transfer family={} width={width} refused: {error}",
                        family.id()
                    ),
                }
            })?;
            if !measurement.concrete_verified {
                return err(TheoryError::CertificateRefused {
                    detail: format!("concrete certificate not verified for width {width}"),
                });
            }
            let base = BigInt::from_i64(10);
            let coeff = BigInt::from_i64(coefficient);
            let symbolic =
                TelescopingLinearCertificate::derive(&base, &coeff, width).map_err(|error| {
                    TheoryError::CertificateRefused {
                        detail: format!("symbolic certificate width={width} refused: {error}"),
                    }
                })?;
            symbolic
                .check()
                .map_err(|error| TheoryError::CertificateRefused {
                    detail: format!("symbolic certificate width={width} check: {error}"),
                })?;
            let row_term_count = symbolic
                .rows
                .first()
                .map(|row| row.terms.len())
                .unwrap_or(0);
            let target_term_count = symbolic.target.len();
            let mut weights_are_powers = symbolic.weights.len() == width;
            let mut power = BigInt::one();
            for weight in &symbolic.weights {
                if weight != &power {
                    weights_are_powers = false;
                }
                power = power.mul(&base);
            }
            let boundary_carries_remaining = symbolic
                .target
                .keys()
                .filter(|key| key.starts_with('k'))
                .count();
            let mut cert = CollectedCertificate {
                id: format!(
                    "{}:width={width}:base=10:coefficient={coefficient}",
                    family.id()
                ),
                family: family.id().to_string(),
                width,
                base: 10,
                coefficient,
                symbolic_verified: true,
                concrete_verified: measurement.concrete_verified,
                row_term_count,
                target_term_count,
                weights_are_powers,
                intermediate_carries_cancelled: symbolic.intermediate_carries_cancelled,
                boundary_carries_remaining,
                symbolic_bytes: symbolic.canonical_bytes(),
                concrete_bytes: measurement.concrete_certificate_canonical_bytes,
                row_term: Term::Symbol(String::new()),
                target_term: Term::Symbol(String::new()),
            };
            cert.row_term = row_shape_term(&cert);
            cert.target_term = target_shape_term(&cert);
            out.push(cert);
        }
    }
    Ok(out)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AntiUnificationResult {
    pub matched_instances: usize,
    pub row_pattern: Term,
    pub target_pattern: Term,
    pub row_pattern_variables: usize,
    pub row_pattern_nodes: usize,
    pub target_pattern_variables: usize,
    pub target_pattern_nodes: usize,
    pub shared_row_term_count: usize,
    pub all_weights_are_powers: bool,
    pub all_intermediate_carries_cancelled: bool,
    pub all_boundary_carries_two: bool,
}

pub fn anti_unify_certificates(
    certificates: &[CollectedCertificate],
) -> Result<AntiUnificationResult, TheoryError> {
    if certificates.len() < 2 {
        return err(TheoryError::AntiUnification {
            detail: "at least two certificates are required for anti-unification".to_string(),
        });
    }
    let row_terms: Vec<Term> = certificates.iter().map(|c| c.row_term.clone()).collect();
    let target_terms: Vec<Term> = certificates.iter().map(|c| c.target_term.clone()).collect();
    let row_pattern = least_general_generalisation(&row_terms)?;
    let target_pattern = least_general_generalisation(&target_terms)?;
    if !certificates
        .iter()
        .all(|c| matches_pattern(&row_pattern, &c.row_term))
    {
        return err(TheoryError::AntiUnification {
            detail: "row pattern does not match every collected certificate".to_string(),
        });
    }
    if !certificates
        .iter()
        .all(|c| matches_pattern(&target_pattern, &c.target_term))
    {
        return err(TheoryError::AntiUnification {
            detail: "target pattern does not match every collected certificate".to_string(),
        });
    }
    let first_row_count = certificates[0].row_term_count;
    Ok(AntiUnificationResult {
        matched_instances: certificates.len(),
        row_pattern_variables: row_pattern.variable_count(),
        row_pattern_nodes: row_pattern.node_count(),
        target_pattern_variables: target_pattern.variable_count(),
        target_pattern_nodes: target_pattern.node_count(),
        shared_row_term_count: first_row_count,
        all_weights_are_powers: certificates.iter().all(|c| c.weights_are_powers),
        all_intermediate_carries_cancelled: certificates
            .iter()
            .all(|c| c.intermediate_carries_cancelled + 1 == c.width),
        all_boundary_carries_two: certificates
            .iter()
            .all(|c| c.boundary_carries_remaining == 2),
        row_pattern,
        target_pattern,
    })
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Conjecture {
    pub id: String,
    pub statement: String,
    pub source_instances: usize,
    pub widths: Vec<usize>,
    pub row_pattern: Term,
    pub target_pattern: Term,
    pub induction: InductionCheck,
    pub honest_label: String,
}

pub fn derive_conjecture(
    certificates: &[CollectedCertificate],
    anti: &AntiUnificationResult,
) -> Result<Conjecture, TheoryError> {
    let induction = check_generic_induction_conjecture()?;
    let mut widths: Vec<usize> = certificates.iter().map(|c| c.width).collect();
    widths.sort();
    widths.dedup();
    Ok(Conjecture {
        id: "conjecture-weighted-carry-telescope-v1".to_string(),
        statement: format!(
            "For every width n>=1, base B>=2 and coefficient c, weighting local rows c*a_i+b_i+k_i-r_i-B*k_(i+1) by B^i cancels intermediate carries k_1..k_(n-1) and yields c*A + D + k0 = R + B^n*k_n; generalised from {} constructed fixture certificates at widths {:?} (constructed examples, not discovered real branch rows).",
            anti.matched_instances, widths
        ),
        source_instances: certificates.len(),
        widths,
        row_pattern: anti.row_pattern.clone(),
        target_pattern: anti.target_pattern.clone(),
        induction,
        honest_label: "generalised_from_constructed_examples: exact symbolic native linear algebra with formal B, c and n over constructed fixture certificates; concrete widths 2..9 independently re-checked; not a HOL Light kernel theorem and HOL replay of the induction schema is the open blocker for kernel-theorem status".to_string(),
    })
}

// ---------------------------------------------------------------------------
// Lemma library with discovery logs
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiscoveryStep {
    pub step: String,
    pub primitive: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiscoveryLog {
    pub log_id: String,
    pub origin: String,
    pub origin_kind: String,
    pub source_certificates: Vec<String>,
    pub source_provenance: Vec<String>,
    pub anti_unification_pattern: String,
    pub conjecture: String,
    pub induction_base: String,
    pub induction_step: String,
    pub checker: String,
    pub evidence_receipt: String,
    pub human_proof_leakage: bool,
    pub kernel_theorem_status: String,
    pub construction_steps: Vec<DiscoveryStep>,
}

impl DiscoveryLog {
    pub fn to_json(&self) -> Json {
        Json::object([
            ("log_id", Json::Str(self.log_id.clone())),
            ("origin", Json::Str(self.origin.clone())),
            ("origin_kind", Json::Str(self.origin_kind.clone())),
            (
                "source_certificates",
                Json::array(self.source_certificates.iter().cloned().map(Json::Str)),
            ),
            (
                "source_provenance",
                Json::array(self.source_provenance.iter().cloned().map(Json::Str)),
            ),
            (
                "anti_unification_pattern",
                Json::Str(self.anti_unification_pattern.clone()),
            ),
            ("conjecture", Json::Str(self.conjecture.clone())),
            ("induction_base", Json::Str(self.induction_base.clone())),
            ("induction_step", Json::Str(self.induction_step.clone())),
            ("checker", Json::Str(self.checker.clone())),
            ("evidence_receipt", Json::Str(self.evidence_receipt.clone())),
            ("human_proof_leakage", Json::Bool(self.human_proof_leakage)),
            (
                "kernel_theorem_status",
                Json::Str(self.kernel_theorem_status.clone()),
            ),
            (
                "construction_steps",
                Json::array(self.construction_steps.iter().map(|step| {
                    Json::object([
                        ("step", Json::Str(step.step.clone())),
                        ("primitive", Json::Str(step.primitive.clone())),
                    ])
                })),
            ),
        ])
    }

    pub fn validate(&self) -> Result<(), TheoryError> {
        if self.log_id.trim().is_empty()
            || self.origin.trim().is_empty()
            || self.origin_kind.trim().is_empty()
            || self.conjecture.trim().is_empty()
            || self.anti_unification_pattern.trim().is_empty()
            || self.induction_base.trim().is_empty()
            || self.induction_step.trim().is_empty()
            || self.checker.trim().is_empty()
            || self.kernel_theorem_status.trim().is_empty()
        {
            return err(TheoryError::LibraryInvalid {
                detail: "discovery log has an empty required field".to_string(),
            });
        }
        if !matches!(
            self.origin_kind.as_str(),
            ORIGIN_GENERALISED_FROM_CONSTRUCTED_EXAMPLES | ORIGIN_DISCOVERED
        ) {
            return err(TheoryError::LibraryInvalid {
                detail: format!("unknown discovery log origin_kind {:?}", self.origin_kind),
            });
        }
        if self.human_proof_leakage {
            return err(TheoryError::LibraryInvalid {
                detail: "discovery log declares human_proof_leakage=true".to_string(),
            });
        }
        if self.source_certificates.is_empty() {
            return err(TheoryError::LibraryInvalid {
                detail: "discovery log has no source certificates".to_string(),
            });
        }
        if self.source_provenance.is_empty() {
            return err(TheoryError::LibraryInvalid {
                detail: "discovery log has no source provenance".to_string(),
            });
        }
        if self.construction_steps.is_empty() {
            return err(TheoryError::LibraryInvalid {
                detail: "discovery log has no construction steps".to_string(),
            });
        }
        if !self.evidence_receipt.starts_with("research/receipts/") {
            return err(TheoryError::LibraryInvalid {
                detail: "discovery log evidence receipt is not under research/receipts/"
                    .to_string(),
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Lemma {
    pub id: String,
    pub schema: String,
    pub statement: String,
    pub variables: Vec<String>,
    pub proof_kind: String,
    pub checker: String,
    pub discovery_log: DiscoveryLog,
}

impl Lemma {
    fn content_json(&self) -> Json {
        Json::object([
            ("id", Json::Str(self.id.clone())),
            ("schema", Json::Str(self.schema.clone())),
            ("statement", Json::Str(self.statement.clone())),
            (
                "variables",
                Json::array(self.variables.iter().cloned().map(Json::Str)),
            ),
            ("proof_kind", Json::Str(self.proof_kind.clone())),
            ("checker", Json::Str(self.checker.clone())),
            ("discovery_log", self.discovery_log.to_json()),
        ])
    }

    pub fn digest(&self) -> String {
        sha256::hex(json::encode(&self.content_json()).as_bytes())
    }

    pub fn to_json(&self) -> Json {
        let mut map = match self.content_json() {
            Json::Obj(members) => members,
            other => return other,
        };
        map.insert("digest".to_string(), Json::Str(self.digest()));
        Json::Obj(map)
    }

    pub fn validate(&self) -> Result<(), TheoryError> {
        if self.id.trim().is_empty() || self.statement.trim().is_empty() {
            return err(TheoryError::LibraryInvalid {
                detail: "lemma id and statement must be non-empty".to_string(),
            });
        }
        if self.schema != LIBRARY_SCHEMA {
            return err(TheoryError::LibraryInvalid {
                detail: format!("unexpected lemma schema {:?}", self.schema),
            });
        }
        self.discovery_log.validate()
    }
}

#[derive(Debug, Clone, Default)]
pub struct LemmaLibrary {
    lemmas: BTreeMap<String, Lemma>,
}

impl LemmaLibrary {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn insert(&mut self, lemma: Lemma) -> Result<(), TheoryError> {
        lemma.validate()?;
        if self.lemmas.contains_key(&lemma.id) {
            return err(TheoryError::LibraryInvalid {
                detail: format!("duplicate lemma id {:?}", lemma.id),
            });
        }
        self.lemmas.insert(lemma.id.clone(), lemma);
        Ok(())
    }

    pub fn get(&self, id: &str) -> Option<&Lemma> {
        self.lemmas.get(id)
    }

    pub fn len(&self) -> usize {
        self.lemmas.len()
    }

    pub fn is_empty(&self) -> bool {
        self.lemmas.is_empty()
    }

    pub fn ids(&self) -> Vec<String> {
        self.lemmas.keys().cloned().collect()
    }

    pub fn to_json(&self) -> Json {
        Json::object([
            ("schema", Json::Str(LIBRARY_SCHEMA.to_string())),
            (
                "lemmas",
                Json::array(self.lemmas.values().map(Lemma::to_json)),
            ),
        ])
    }

    pub fn from_json(value: &Json) -> Result<Self, TheoryError> {
        let schema = value.get_str("schema").unwrap_or("");
        if schema != LIBRARY_SCHEMA {
            return err(TheoryError::LibraryInvalid {
                detail: format!("library schema {:?} != {LIBRARY_SCHEMA:?}", schema),
            });
        }
        let entries = value
            .get_array("lemmas")
            .ok_or_else(|| TheoryError::LibraryInvalid {
                detail: "library has no lemmas array".to_string(),
            })?;
        let mut library = LemmaLibrary::new();
        for entry in entries {
            let lemma = lemma_from_json(entry)?;
            library.insert(lemma)?;
        }
        Ok(library)
    }
}

fn lemma_from_json(value: &Json) -> Result<Lemma, TheoryError> {
    let id = value
        .get_str("id")
        .ok_or_else(|| TheoryError::LibraryInvalid {
            detail: "lemma missing id".to_string(),
        })?
        .to_string();
    let schema = value
        .get_str("schema")
        .ok_or_else(|| TheoryError::LibraryInvalid {
            detail: "lemma missing schema".to_string(),
        })?
        .to_string();
    let statement = value
        .get_str("statement")
        .ok_or_else(|| TheoryError::LibraryInvalid {
            detail: "lemma missing statement".to_string(),
        })?
        .to_string();
    let variables = value
        .get_array("variables")
        .map(|items| {
            items
                .iter()
                .filter_map(Json::as_str)
                .map(str::to_string)
                .collect()
        })
        .unwrap_or_default();
    let proof_kind = value.get_str("proof_kind").unwrap_or("").to_string();
    let checker = value.get_str("checker").unwrap_or("").to_string();
    let log_json = value
        .get("discovery_log")
        .ok_or_else(|| TheoryError::LibraryInvalid {
            detail: "lemma missing discovery_log".to_string(),
        })?;
    let log = discovery_log_from_json(log_json)?;
    let lemma = Lemma {
        id,
        schema,
        statement,
        variables,
        proof_kind,
        checker,
        discovery_log: log,
    };
    lemma.validate()?;
    if let Some(digest) = value.get_str("digest") {
        if digest != lemma.digest() {
            return err(TheoryError::LibraryInvalid {
                detail: format!(
                    "lemma {:?} digest mismatch: declared {digest}, recomputed {}",
                    lemma.id,
                    lemma.digest()
                ),
            });
        }
    }
    Ok(lemma)
}

fn discovery_log_from_json(value: &Json) -> Result<DiscoveryLog, TheoryError> {
    let required = |field: &str| -> Result<String, TheoryError> {
        value
            .get_str(field)
            .map(str::to_string)
            .ok_or_else(|| TheoryError::LibraryInvalid {
                detail: format!("discovery_log missing {field}"),
            })
    };
    let source_certificates = value
        .get_array("source_certificates")
        .ok_or_else(|| TheoryError::LibraryInvalid {
            detail: "discovery_log missing source_certificates".to_string(),
        })?
        .iter()
        .filter_map(Json::as_str)
        .map(str::to_string)
        .collect();
    let source_provenance = value
        .get_array("source_provenance")
        .ok_or_else(|| TheoryError::LibraryInvalid {
            detail: "discovery_log missing source_provenance".to_string(),
        })?
        .iter()
        .filter_map(Json::as_str)
        .map(str::to_string)
        .collect();
    let construction_steps = value
        .get_array("construction_steps")
        .ok_or_else(|| TheoryError::LibraryInvalid {
            detail: "discovery_log missing construction_steps".to_string(),
        })?
        .iter()
        .map(|step| DiscoveryStep {
            step: step.get_str("step").unwrap_or("").to_string(),
            primitive: step.get_str("primitive").unwrap_or("").to_string(),
        })
        .collect();
    let log = DiscoveryLog {
        log_id: required("log_id")?,
        origin: required("origin")?,
        origin_kind: required("origin_kind")?,
        source_certificates,
        source_provenance,
        anti_unification_pattern: required("anti_unification_pattern")?,
        conjecture: required("conjecture")?,
        induction_base: required("induction_base")?,
        induction_step: required("induction_step")?,
        checker: required("checker")?,
        evidence_receipt: required("evidence_receipt")?,
        human_proof_leakage: value.get_bool("human_proof_leakage").unwrap_or(true),
        kernel_theorem_status: required("kernel_theorem_status")?,
        construction_steps,
    };
    log.validate()?;
    Ok(log)
}

pub const TELESCOPE_LEMMA_ID: &str = "weighted_carry_telescope";

pub fn build_telescope_lemma(
    certificates: &[CollectedCertificate],
    anti: &AntiUnificationResult,
    conjecture: &Conjecture,
) -> Result<Lemma, TheoryError> {
    let log = DiscoveryLog {
        log_id: CONSTRUCTED_LEMMA_LOG_ID.to_string(),
        origin: format!(
            "generalised from {} constructed weighted-carry fixture certificates at widths 2..9 (base 10, coefficients 1 and 3), followed by generic base/step induction; the source certificates are constructed fixtures, not real branch elimination rows",
            certificates.len()
        ),
        origin_kind: ORIGIN_GENERALISED_FROM_CONSTRUCTED_EXAMPLES.to_string(),
        source_certificates: certificates.iter().map(|c| c.id.clone()).collect(),
        source_provenance: certificates
            .iter()
            .map(|c| {
                format!(
                    "{}:{} (constructed fixture; not a real branch row)",
                    CONSTRUCTED_SOURCE_KIND, c.id
                )
            })
            .collect(),
        anti_unification_pattern: json::encode(&anti.row_pattern.to_json()),
        conjecture: conjecture.statement.clone(),
        induction_base: "n=1: local row equals aggregate target exactly".to_string(),
        induction_step: "target(n+1) = target(n) + B^n * row(n); terminal carry k_n cancels in symbolic algebra".to_string(),
        checker: "src/tools/theory_exploration.rs::check_generic_induction_conjecture".to_string(),
        evidence_receipt: "research/receipts/t11_136_12_theory_exploration_real_rows.md".to_string(),
        human_proof_leakage: false,
        kernel_theorem_status: HOL_REPLAY_BLOCKER.to_string(),
        construction_steps: vec![
            DiscoveryStep {
                step: "anti-unify the 16 constructed fixture certificate shapes into a shared row and target term".to_string(),
                primitive: "anti_unification".to_string(),
            },
            DiscoveryStep {
                step: "derive the exact weighted row combination and aggregate target for the constructed shape".to_string(),
                primitive: "exact_linear_algebra".to_string(),
            },
            DiscoveryStep {
                step: "verify symbolic base case and n -> n+1 step of the generalised statement".to_string(),
                primitive: "induction_schema".to_string(),
            },
            DiscoveryStep {
                step: "re-check concrete width-2..9 constructed instantiations by exact arithmetic".to_string(),
                primitive: "exact_arithmetic".to_string(),
            },
        ],
    };
    let lemma = Lemma {
        id: TELESCOPE_LEMMA_ID.to_string(),
        schema: LIBRARY_SCHEMA.to_string(),
        statement: conjecture.statement.clone(),
        variables: vec![
            "n".to_string(),
            "B".to_string(),
            "c".to_string(),
            "a_i".to_string(),
            "b_i".to_string(),
            "r_i".to_string(),
            "k_i".to_string(),
        ],
        proof_kind: "generic-induction-symbolic-exact".to_string(),
        checker: "src/tools/theory_exploration.rs::check_generic_induction_conjecture".to_string(),
        discovery_log: log,
    };
    lemma.validate()?;
    Ok(lemma)
}

pub fn build_library(
    certificates: &[CollectedCertificate],
    anti: &AntiUnificationResult,
    conjecture: &Conjecture,
) -> Result<LemmaLibrary, TheoryError> {
    let mut library = LemmaLibrary::new();
    library.insert(build_telescope_lemma(certificates, anti, conjecture)?)?;
    Ok(library)
}

/// A concrete application of the generalised-from-constructed-examples library
/// lemma to one instance.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LibraryApplication {
    pub instance_id: String,
    pub width: usize,
    pub lemma_id: String,
    pub verified: bool,
    pub steps_without_library: usize,
    pub steps_with_library: usize,
    pub certificate_bytes_without_library: usize,
    pub certificate_bytes_with_library: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReuseMeasurement {
    pub instances: usize,
    pub lemma_reuses: usize,
    pub steps_without_library: usize,
    pub steps_with_library: usize,
    pub steps_reduced: usize,
    pub certificate_bytes_without_library: usize,
    pub certificate_bytes_with_library: usize,
    pub certificate_bytes_reduced: usize,
    pub all_verified: bool,
    pub applications: Vec<LibraryApplication>,
}

impl ReuseMeasurement {
    pub fn to_json(&self) -> Json {
        Json::object([
            ("instances", Json::UInt(self.instances as u64)),
            ("lemma_reuses", Json::UInt(self.lemma_reuses as u64)),
            (
                "steps_without_library",
                Json::UInt(self.steps_without_library as u64),
            ),
            (
                "steps_with_library",
                Json::UInt(self.steps_with_library as u64),
            ),
            ("steps_reduced", Json::UInt(self.steps_reduced as u64)),
            (
                "certificate_bytes_without_library",
                Json::UInt(self.certificate_bytes_without_library as u64),
            ),
            (
                "certificate_bytes_with_library",
                Json::UInt(self.certificate_bytes_with_library as u64),
            ),
            (
                "certificate_bytes_reduced",
                Json::UInt(self.certificate_bytes_reduced as u64),
            ),
            ("all_verified", Json::Bool(self.all_verified)),
            (
                "applications",
                Json::array(self.applications.iter().map(|app| {
                    Json::object([
                        ("instance_id", Json::Str(app.instance_id.clone())),
                        ("width", Json::UInt(app.width as u64)),
                        ("lemma_id", Json::Str(app.lemma_id.clone())),
                        ("verified", Json::Bool(app.verified)),
                        (
                            "steps_without_library",
                            Json::UInt(app.steps_without_library as u64),
                        ),
                        (
                            "steps_with_library",
                            Json::UInt(app.steps_with_library as u64),
                        ),
                        (
                            "certificate_bytes_without_library",
                            Json::UInt(app.certificate_bytes_without_library as u64),
                        ),
                        (
                            "certificate_bytes_with_library",
                            Json::UInt(app.certificate_bytes_with_library as u64),
                        ),
                    ])
                })),
            ),
        ])
    }
}

/// Apply the generalised-from-constructed-examples library lemma to each
/// collected certificate and measure exact step and canonical-byte reductions.
/// The compact instance certificate is a canonical JSON object naming the
/// lemma digest and its parameters; its checker requires the lemma to exist
/// with a valid discovery log and the concrete certificate to verify.
pub fn measure_lemma_reuse(
    certificates: &[CollectedCertificate],
    library: &LemmaLibrary,
) -> Result<ReuseMeasurement, TheoryError> {
    let lemma = library
        .get(TELESCOPE_LEMMA_ID)
        .ok_or_else(|| TheoryError::LibraryInvalid {
            detail: "telescope lemma is not in the library".to_string(),
        })?;
    let lemma_digest = lemma.digest();
    let mut applications = Vec::new();
    let mut steps_without = 0usize;
    let mut steps_with = 0usize;
    let mut bytes_without = 0usize;
    let mut bytes_with = 0usize;
    let mut all_verified = true;
    for cert in certificates {
        let compact = Json::object([
            ("lemma_id", Json::Str(lemma.id.clone())),
            ("lemma_digest", Json::Str(lemma_digest.clone())),
            ("width", Json::UInt(cert.width as u64)),
            ("base", Json::Int(cert.base)),
            ("coefficient", Json::Int(cert.coefficient)),
            ("concrete_verified", Json::Bool(cert.concrete_verified)),
            ("symbolic_verified", Json::Bool(cert.symbolic_verified)),
        ]);
        let compact_bytes = json::encode(&compact).len();
        let verified = cert.concrete_verified
            && cert.symbolic_verified
            && lemma.validate().is_ok()
            && lemma
                .discovery_log
                .source_certificates
                .iter()
                .any(|source| source == &cert.id);
        if !verified {
            all_verified = false;
        }
        let steps_without_library = cert.width + 1; // local rows + direct elimination
        let steps_with_library = 1usize; // first-class generalised-example lemma application
        steps_without += steps_without_library;
        steps_with += steps_with_library;
        bytes_without += cert.concrete_bytes + cert.symbolic_bytes;
        bytes_with += compact_bytes;
        applications.push(LibraryApplication {
            instance_id: cert.id.clone(),
            width: cert.width,
            lemma_id: lemma.id.clone(),
            verified,
            steps_without_library,
            steps_with_library,
            certificate_bytes_without_library: cert.concrete_bytes + cert.symbolic_bytes,
            certificate_bytes_with_library: compact_bytes,
        });
    }
    if !all_verified {
        return err(TheoryError::LibraryInvalid {
            detail: "one or more library applications failed verification".to_string(),
        });
    }
    Ok(ReuseMeasurement {
        instances: certificates.len(),
        lemma_reuses: applications.len(),
        steps_without_library: steps_without,
        steps_with_library: steps_with,
        steps_reduced: steps_without.saturating_sub(steps_with),
        certificate_bytes_without_library: bytes_without,
        certificate_bytes_with_library: bytes_with,
        certificate_bytes_reduced: bytes_without.saturating_sub(bytes_with),
        all_verified,
        applications,
    })
}

// ---------------------------------------------------------------------------
// Real branch elimination rows and combinations (T11.136.12)
// ---------------------------------------------------------------------------

/// Committed real branch dump files (every `*dump.txt` real branch dump; the
/// three `free_before_*` text files matching the glob are memory snapshots and
/// are intentionally excluded). Duplicates across fixtures and receipts are
/// parsed and checked, then deduplicated by sha256 for instance counting.
pub const REAL_DUMP_SOURCES: &[(&str, &str)] = &[
    (
        "research/receipts/t11_126_11-measurements/run11_dump.txt",
        "branch53_run11",
    ),
    (
        "research/receipts/t11_126_11-measurements/branch19_dump.txt",
        "branch19",
    ),
    (
        "research/receipts/t11_135_1-measurements/branch33_dump.txt",
        "branch33",
    ),
    (
        "tests/fixtures/t11_131_7i/run7_dump.txt",
        "run7",
    ),
    (
        "research/receipts/t11_135_1-measurements/t11_136_tomont_p384_run3_default_refusal_dump.txt",
        "tomont_p384_refusal_depth_limit",
    ),
    (
        "research/receipts/t11_137_2_measurements/fwd_refusal_dump.txt",
        "tomont_p384_refusal_depth_limit",
    ),
    (
        "research/receipts/t11_137_2_root_measurements/root_dump.txt",
        "root_case_state",
    ),
    (
        "research/receipts/t11_138_measurements/baseline_tomont_refusal_dump.txt",
        "tomont_p384_refusal_depth_limit",
    ),
    (
        "research/receipts/t11_138_frozen_measurements/orphan_tomont_p384_partial_dump.txt",
        "orphan_tomont_p384_partial",
    ),
    (
        "research/receipts/t11_138_measurements/new_tomont_refusal_dump.txt",
        "new_tomont_refusal",
    ),
    (
        "research/receipts/t11_138_measurements/root_baseline_dump.txt",
        "root_case_state",
    ),
    (
        "research/receipts/t11_138_measurements/root_new_dump.txt",
        "root_new",
    ),
    (
        "research/receipts/t11_138_mulx_adcx_and_amontsqr_measurements/tomont_p256_refusal_dump.txt",
        "tomont_p256_mulx_adcx_amontsqr",
    ),
    (
        "research/receipts/t11_138_p384alt_word_congruence_measurements/p256_alt_refusal_dump.txt",
        "p256_alt_word_congruence",
    ),
    (
        "research/receipts/t11_138_p384alt_word_congruence_measurements/p384_alt_refusal_dump.txt",
        "p384_alt_word_congruence",
    ),
    (
        "research/receipts/t11_138_p384alt_word_congruence_measurements/tomont_p384_refusal_dump.txt",
        "tomont_p384_word_congruence",
    ),
    (
        "research/receipts/t11_138_paired_measurements/tomont_p384_refusal_dump.txt",
        "paired_tomont_p384_refusal",
    ),
    (
        "research/receipts/t11_138_split_conditions_measurements/tomont_final_dump.txt",
        "tomont_final_split_conditions",
    ),
    (
        "research/receipts/t11_138_timeout_measurements/tomont_timeout_dump.txt",
        "tomont_timeout",
    ),
    (
        "research/receipts/t11_138_wc_caps_lookahead_pairs_measurements/tomont_p384_full2_w_lt_p_refusal_dump.txt",
        "tomont_p384_w_lt_p_refusal",
    ),
    (
        "research/receipts/t11_138_wc_caps_lookahead_pairs_measurements/tomont_p384_w_lt_p_refusal_dump.txt",
        "tomont_p384_w_lt_p_refusal",
    ),
    (
        "tests/fixtures/t11_131_7i/run11_dump.txt",
        "branch53_run11",
    ),
    (
        "tests/fixtures/t11_137_2/fwd_refusal_dump.txt",
        "tomont_p384_refusal_depth_limit",
    ),
    (
        "tests/fixtures/t11_137_2/root_dump.txt",
        "root_case_state",
    ),
    (
        "tests/fixtures/t11_138/root_new_dump.txt",
        "root_new",
    ),
    (
        "tests/fixtures/t11_138/tomont_refusal_dump.txt",
        "paired_tomont_p384_refusal",
    ),
    (
        "tests/fixtures/t11_138/tomont_timeout_dump.txt",
        "tomont_timeout",
    ),
];

/// Committed real elimination-combination JSON files produced from those
/// branch dumps by the bounded row experiment.
pub const REAL_COMBINATION_SOURCES: &[(&str, &str)] = &[
    (
        "research/receipts/t11_134_14-measurements/stage_b/run11_rows_raw_round_zero_dump.json",
        "branch53_run11",
    ),
    (
        "research/receipts/t11_134_14-measurements/stage_b/run11_fixture_copy_rows_raw.json",
        "branch53_run11",
    ),
    (
        "research/receipts/t11_134_14-measurements/stage_b/run11_rows_raw_domain.json",
        "branch53_run11",
    ),
    (
        "research/receipts/t11_134_14-measurements/stage_b/run11_rows_raw_fixed_propagation.json",
        "branch53_run11",
    ),
    (
        "research/receipts/t11_134_14-measurements/stage_b/run11_rows_default.json",
        "branch53_run11",
    ),
    (
        "research/receipts/t11_134_14-measurements/stage_b/branch19_rows_raw.json",
        "branch19",
    ),
    (
        "research/receipts/t11_134_14-measurements/stage_b/run7_rows_raw.json",
        "run7",
    ),
    (
        "research/receipts/t11_135_1-measurements/branch33_rows.json",
        "branch33",
    ),
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RealRowTerm {
    pub atom: i64,
    pub name: String,
    pub coefficient: BigInt,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RealRowInstance {
    pub source_path: String,
    pub source_sha256: String,
    pub program: String,
    pub kind: String,
    pub locator: String,
    pub constant: BigInt,
    pub terms: Vec<RealRowTerm>,
    pub source_multipliers: Vec<BigInt>,
    pub source_row_origins: Vec<String>,
    pub row_shape: Term,
    pub combined_relation_shape: Term,
    pub has_two_to_64_coefficient: bool,
    pub all_coefficients_signed_powers_of_two_64: bool,
    pub all_source_multipliers_signed_powers_of_two_64: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RealSourceSummary {
    pub path: String,
    pub sha256: String,
    pub kind: String,
    pub program: String,
    pub duplicate_of: Option<String>,
    pub dump_rows: usize,
    pub combinations: usize,
    pub rows_with_two_to_64_coefficient: usize,
    pub combinations_with_signed_power_of_two_64_multiplier: usize,
    pub source_dump_path: Option<String>,
    pub source_dump_sha256: Option<String>,
}

impl RealSourceSummary {
    pub fn to_json(&self) -> Json {
        Json::object([
            ("path", Json::Str(self.path.clone())),
            ("sha256", Json::Str(self.sha256.clone())),
            ("kind", Json::Str(self.kind.clone())),
            ("program", Json::Str(self.program.clone())),
            (
                "duplicate_of",
                match &self.duplicate_of {
                    Some(path) => Json::Str(path.clone()),
                    None => Json::Null,
                },
            ),
            ("dump_rows", Json::UInt(self.dump_rows as u64)),
            ("combinations", Json::UInt(self.combinations as u64)),
            (
                "rows_with_two_to_64_coefficient",
                Json::UInt(self.rows_with_two_to_64_coefficient as u64),
            ),
            (
                "combinations_with_signed_power_of_two_64_multiplier",
                Json::UInt(self.combinations_with_signed_power_of_two_64_multiplier as u64),
            ),
            (
                "source_dump_path",
                match &self.source_dump_path {
                    Some(path) => Json::Str(path.clone()),
                    None => Json::Null,
                },
            ),
            (
                "source_dump_sha256",
                match &self.source_dump_sha256 {
                    Some(sha) => Json::Str(sha.clone()),
                    None => Json::Null,
                },
            ),
        ])
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RealRowCorpus {
    pub sources: Vec<RealSourceSummary>,
    pub programs: Vec<String>,
    pub distinct_dump_digests: usize,
    pub distinct_combination_digests: usize,
    pub dump_row_instances: usize,
    pub elimination_combination_instances: usize,
    pub total_real_instances: usize,
    pub constructed_fixture_instances: usize,
    pub rows_with_two_to_64_coefficient: usize,
    pub carry_row_family_instances: usize,
    pub all_terms_exact_integers: bool,
    pub example_real_rows: Vec<String>,
    pub example_real_combinations: Vec<String>,
    pub rows: Vec<RealRowInstance>,
    pub combinations: Vec<RealRowInstance>,
}

impl RealRowCorpus {
    pub fn source_provenance(&self) -> Vec<String> {
        self.sources
            .iter()
            .map(|source| {
                format!(
                    "{}:sha256={}:kind={}:program={}{}",
                    source.path,
                    source.sha256,
                    source.kind,
                    source.program,
                    match &source.duplicate_of {
                        Some(canonical) => format!(":duplicate_of={canonical}"),
                        None => String::new(),
                    }
                )
            })
            .collect()
    }

    pub fn to_json(&self) -> Json {
        Json::object([
            (
                "source_files",
                Json::array(self.sources.iter().map(RealSourceSummary::to_json)),
            ),
            (
                "programs",
                Json::array(self.programs.iter().cloned().map(Json::Str)),
            ),
            (
                "distinct_programs",
                Json::UInt(self.programs.len() as u64),
            ),
            (
                "source_files_listed",
                Json::UInt(self.sources.len() as u64),
            ),
            (
                "duplicate_source_files",
                Json::UInt(
                    self.sources
                        .iter()
                        .filter(|source| source.duplicate_of.is_some())
                        .count() as u64,
                ),
            ),
            (
                "distinct_dump_digests",
                Json::UInt(self.distinct_dump_digests as u64),
            ),
            (
                "distinct_combination_digests",
                Json::UInt(self.distinct_combination_digests as u64),
            ),
            (
                "distinct_source_digests",
                Json::UInt((self.distinct_dump_digests + self.distinct_combination_digests) as u64),
            ),
            (
                "dump_row_instances",
                Json::UInt(self.dump_row_instances as u64),
            ),
            (
                "elimination_combination_instances",
                Json::UInt(self.elimination_combination_instances as u64),
            ),
            (
                "total_real_instances",
                Json::UInt(self.total_real_instances as u64),
            ),
            (
                "constructed_fixture_instances",
                Json::UInt(self.constructed_fixture_instances as u64),
            ),
            (
                "constructed_fixture_origin_kind",
                Json::Str(ORIGIN_GENERALISED_FROM_CONSTRUCTED_EXAMPLES.to_string()),
            ),
            (
                "rows_with_two_to_64_coefficient",
                Json::UInt(self.rows_with_two_to_64_coefficient as u64),
            ),
            (
                "carry_row_family_instances",
                Json::UInt(self.carry_row_family_instances as u64),
            ),
            (
                "all_terms_exact_integers",
                Json::Bool(self.all_terms_exact_integers),
            ),
            (
                "example_real_rows",
                Json::array(self.example_real_rows.iter().cloned().map(Json::Str)),
            ),
            (
                "example_real_combinations",
                Json::array(self.example_real_combinations.iter().cloned().map(Json::Str)),
            ),
            (
                "provenance",
                Json::Str(
                    "every committed real dump/rows_raw file listed with its computed sha256; duplicate files parsed and deduplicated by digest for instance counts; no fabricated row".to_string(),
                ),
            ),
        ])
    }
}

fn base_two_to_64() -> BigInt {
    BigInt::from_u128(1u128 << 64)
}

/// Exact classification of `value` as a signed power of 2^64: returns
/// `(sign, exponent)` when `value = sign * (2^64)^exponent` with `exponent >= 0`.
fn signed_power_of_two_64(value: &BigInt) -> Option<(i8, u32)> {
    if value.is_zero() {
        return None;
    }
    let sign = if value.is_negative() { -1 } else { 1 };
    let base = base_two_to_64();
    let mut current = value.abs();
    let mut exponent = 0u32;
    while current != BigInt::one() {
        let next = current.div_exact(&base)?;
        current = next;
        exponent += 1;
        if exponent > 1024 {
            return None;
        }
    }
    Some((sign, exponent))
}

trait ExactRationalValue {
    fn numerator_ref(&self) -> &BigInt;
    fn denominator_ref(&self) -> &BigInt;
}

impl ExactRationalValue for crate::tools::receipts_dfs::Frac {
    fn numerator_ref(&self) -> &BigInt {
        self.numerator()
    }
    fn denominator_ref(&self) -> &BigInt {
        self.denominator()
    }
}

impl ExactRationalValue for crate::tools::big_math::BigRat {
    fn numerator_ref(&self) -> &BigInt {
        self.numerator()
    }
    fn denominator_ref(&self) -> &BigInt {
        self.denominator()
    }
}

fn rational_to_exact_integer<T: ExactRationalValue>(
    value: &T,
    context: &str,
) -> Result<BigInt, TheoryError> {
    if value.denominator_ref() != &BigInt::one() {
        return err(TheoryError::AntiUnification {
            detail: format!(
                "{context}: non-integer rational coefficient {}/{}",
                value.numerator_ref(),
                value.denominator_ref()
            ),
        });
    }
    Ok(value.numerator_ref().clone())
}

fn normalize_row_sign(constant: &BigInt, terms: &[RealRowTerm]) -> (BigInt, Vec<RealRowTerm>) {
    let flip = terms
        .iter()
        .find(|term| !term.coefficient.is_zero())
        .map(|term| term.coefficient.is_negative())
        .unwrap_or(false);
    if !flip {
        return (constant.clone(), terms.to_vec());
    }
    (
        constant.neg(),
        terms
            .iter()
            .map(|term| RealRowTerm {
                atom: term.atom,
                name: term.name.clone(),
                coefficient: term.coefficient.neg(),
            })
            .collect(),
    )
}

fn sorted_normalized_terms(constant: &BigInt, terms: &[RealRowTerm]) -> (BigInt, Vec<RealRowTerm>) {
    let (normalized_constant, mut normalized) = normalize_row_sign(constant, terms);
    normalized.sort_by(|a, b| {
        b.coefficient
            .cmp(&a.coefficient)
            .then_with(|| a.name.cmp(&b.name))
            .then_with(|| a.atom.cmp(&b.atom))
    });
    (normalized_constant, normalized)
}

fn real_row_shape_term(constant: &BigInt, terms: &[RealRowTerm]) -> Term {
    let (c, sorted) = sorted_normalized_terms(constant, terms);
    let row_terms = sorted
        .iter()
        .map(|term| {
            Term::App(
                "term".to_string(),
                vec![
                    Term::Symbol(format!("coefficient={}", term.coefficient)),
                    Term::Symbol(format!("atom={}", term.name)),
                ],
            )
        })
        .collect();
    Term::App(
        "linear_row".to_string(),
        vec![
            Term::Symbol(format!("constant={c}")),
            Term::App("terms".to_string(), row_terms),
        ],
    )
}

fn real_coefficient_profile_term(constant: &BigInt, terms: &[RealRowTerm]) -> Term {
    let (c, sorted) = sorted_normalized_terms(constant, terms);
    let coefficients = sorted
        .iter()
        .map(|term| Term::Symbol(format!("coefficient={}", term.coefficient)))
        .collect();
    Term::App(
        "coefficient_profile".to_string(),
        vec![
            Term::Symbol(format!("constant={c}")),
            Term::Symbol(format!("term_count={}", sorted.len())),
            Term::App("coefficients".to_string(), coefficients),
        ],
    )
}

fn power_two_64_weight_term(value: &BigInt) -> Term {
    match signed_power_of_two_64(value) {
        Some((sign, exponent)) => Term::App(
            "signed_power_of_two_64".to_string(),
            vec![
                Term::Symbol(format!("sign={sign}")),
                Term::Symbol(format!("exponent={exponent}")),
            ],
        ),
        None => Term::App(
            "other_weight".to_string(),
            vec![Term::Symbol(format!("value={value}"))],
        ),
    }
}

fn real_combination_multiplier_term(multipliers: &[BigInt]) -> Term {
    Term::App(
        "source_multipliers".to_string(),
        multipliers.iter().map(power_two_64_weight_term).collect(),
    )
}

fn real_combined_relation_term(constant: &BigInt, terms: &[RealRowTerm]) -> Term {
    let (c, sorted) = sorted_normalized_terms(constant, terms);
    let row_terms = sorted
        .iter()
        .map(|term| {
            Term::App(
                "term".to_string(),
                vec![
                    power_two_64_weight_term(&term.coefficient),
                    Term::Symbol(format!("atom={}", term.name)),
                ],
            )
        })
        .collect();
    Term::App(
        "combined_relation".to_string(),
        vec![
            Term::Symbol(format!("constant={c}")),
            Term::App("terms".to_string(), row_terms),
        ],
    )
}

fn term_contains_text(term: &Term, needle: &str) -> bool {
    match term {
        Term::Symbol(name) => name.contains(needle),
        Term::App(functor, args) => {
            functor.contains(needle) || args.iter().any(|arg| term_contains_text(arg, needle))
        }
    }
}

fn is_weighted_carry_row(instance: &RealRowInstance) -> bool {
    if instance.kind != REAL_DUMP_ROW_KIND
        || !instance.constant.is_zero()
        || instance.terms.len() != 5
    {
        return false;
    }
    let base = base_two_to_64();
    let mut base_count = 0usize;
    let mut unit_count = 0usize;
    for term in &instance.terms {
        let magnitude = term.coefficient.abs();
        if magnitude == base {
            base_count += 1;
        } else if magnitude == BigInt::one() {
            unit_count += 1;
        } else {
            return false;
        }
    }
    base_count == 1 && unit_count == 4
}

fn read_source_bytes(root: &Path, relative: &str) -> Result<(Vec<u8>, String), TheoryError> {
    let path = root.join(relative);
    let bytes = fs::read(&path).map_err(|error| TheoryError::Io {
        detail: format!("cannot read real-row source {}: {error}", path.display()),
    })?;
    let digest = sha256::hex(&bytes);
    Ok((bytes, digest))
}

/// Parse every committed real branch dump and rows_raw elimination-combination
/// file listed above into exact real row instances with sha256 provenance.
/// Duplicate files with the same digest are parsed/checked but counted once.
pub fn collect_real_row_corpus(root: &Path) -> Result<RealRowCorpus, TheoryError> {
    let mut sources: Vec<RealSourceSummary> = Vec::new();
    let mut seen_dump_digests: BTreeMap<String, String> = BTreeMap::new();
    let mut seen_combination_digests: BTreeMap<String, String> = BTreeMap::new();
    let mut rows: Vec<RealRowInstance> = Vec::new();
    let mut combinations: Vec<RealRowInstance> = Vec::new();
    let mut programs: BTreeSet<String> = BTreeSet::new();
    let mut example_rows: Vec<String> = Vec::new();
    let mut example_combinations: Vec<String> = Vec::new();
    let all_terms_exact_integers = true;

    for &(relative, program) in REAL_DUMP_SOURCES {
        let (bytes, digest) = read_source_bytes(root, relative)?;
        let text = std::str::from_utf8(&bytes).map_err(|error| TheoryError::AntiUnification {
            detail: format!("real dump {relative} is not UTF-8: {error}"),
        })?;
        let parsed = parse_dump_text(text).map_err(|detail| TheoryError::AntiUnification {
            detail: format!("real dump {relative} refused: {detail}"),
        })?;
        let duplicate_of = seen_dump_digests.get(&digest).cloned();
        let mut parsed_rows: Vec<RealRowInstance> = Vec::with_capacity(parsed.rows.len());
        let mut rows_with_two_to_64 = 0usize;
        for (row_index, (terms, constant)) in parsed.rows.iter().enumerate() {
            let constant_value = match rational_to_exact_integer(
                constant,
                &format!("{relative} row {row_index} constant"),
            ) {
                Ok(value) => value,
                Err(error) => {
                    return Err(error);
                }
            };
            let mut row_terms = Vec::with_capacity(terms.len());
            let mut all_power = true;
            let mut has_two_to_64 = !constant_value.is_zero()
                && signed_power_of_two_64(&constant_value)
                    .map(|(_, exponent)| exponent >= 1)
                    .unwrap_or(false);
            for (atom_id, coefficient) in terms.iter() {
                let value = match rational_to_exact_integer(
                    coefficient,
                    &format!("{relative} row {row_index} atom {atom_id}"),
                ) {
                    Ok(value) => value,
                    Err(error) => {
                        return Err(error);
                    }
                };
                if signed_power_of_two_64(&value).is_none() {
                    all_power = false;
                }
                if value.abs() == base_two_to_64()
                    || signed_power_of_two_64(&value)
                        .map(|(_, exponent)| exponent >= 1)
                        .unwrap_or(false)
                {
                    has_two_to_64 = true;
                }
                let name = parsed
                    .atoms
                    .get(atom_id)
                    .cloned()
                    .unwrap_or_else(|| format!("atom_{atom_id}"));
                row_terms.push(RealRowTerm {
                    atom: *atom_id,
                    name,
                    coefficient: value,
                });
            }
            let row_shape = real_row_shape_term(&constant_value, &row_terms);
            let combined_relation_shape = real_combined_relation_term(&constant_value, &row_terms);
            let instance = RealRowInstance {
                source_path: relative.to_string(),
                source_sha256: digest.clone(),
                program: program.to_string(),
                kind: REAL_DUMP_ROW_KIND.to_string(),
                locator: format!("row={row_index}"),
                constant: constant_value,
                terms: row_terms,
                source_multipliers: Vec::new(),
                source_row_origins: Vec::new(),
                row_shape,
                combined_relation_shape,
                has_two_to_64_coefficient: has_two_to_64,
                all_coefficients_signed_powers_of_two_64: all_power,
                all_source_multipliers_signed_powers_of_two_64: false,
            };
            if has_two_to_64 {
                rows_with_two_to_64 += 1;
            }
            parsed_rows.push(instance);
        }
        if duplicate_of.is_none() {
            for instance in &parsed_rows {
                if is_weighted_carry_row(instance) {
                    let (_, sorted) = sorted_normalized_terms(&instance.constant, &instance.terms);
                    let coefficients: Vec<String> = sorted
                        .iter()
                        .map(|term| term.coefficient.to_string())
                        .collect();
                    if example_rows.len() < 12 {
                        example_rows.push(format!(
                            "real-dump-row:{}#sha256={}#row={}:normalized_coefficients=[{}]",
                            instance.source_path,
                            instance.source_sha256,
                            instance.locator.trim_start_matches("row="),
                            coefficients.join(",")
                        ));
                    }
                }
            }
            seen_dump_digests.insert(digest.clone(), relative.to_string());
            programs.insert(program.to_string());
            rows.extend(parsed_rows);
        }
        sources.push(RealSourceSummary {
            path: relative.to_string(),
            sha256: digest,
            kind: REAL_DUMP_ROW_KIND.to_string(),
            program: program.to_string(),
            duplicate_of,
            dump_rows: parsed.rows.len(),
            combinations: 0,
            rows_with_two_to_64_coefficient: rows_with_two_to_64,
            combinations_with_signed_power_of_two_64_multiplier: 0,
            source_dump_path: None,
            source_dump_sha256: None,
        });
    }

    for &(relative, program) in REAL_COMBINATION_SOURCES {
        let (bytes, digest) = read_source_bytes(root, relative)?;
        let doc = json::parse_exact(&bytes).map_err(|detail| TheoryError::AntiUnification {
            detail: format!("real combination source {relative} is not JSON: {detail}"),
        })?;
        let source_dump_path = doc
            .get("source")
            .and_then(|source| source.get_str("file"))
            .map(str::to_string);
        let source_dump_sha256 = doc
            .get("source")
            .and_then(|source| source.get_str("sha256"))
            .map(str::to_string);
        let rounds = doc
            .get_array("rounds")
            .ok_or_else(|| TheoryError::AntiUnification {
                detail: format!("real combination source {relative} has no rounds array"),
            })?;
        let duplicate_of = seen_combination_digests.get(&digest).cloned();
        let mut parsed_combinations: Vec<RealRowInstance> = Vec::new();
        let mut combos_with_power_multiplier = 0usize;
        let mut total_combos = 0usize;
        for round in rounds {
            let round_number = round.get_u64("round").unwrap_or(0);
            let Some(combos) = round.get_array("combinations") else {
                continue;
            };
            for combo in combos {
                if combo.get_bool("added") != Some(true) {
                    continue;
                }
                let basis_index = combo.get_u64("basis_index").unwrap_or(0);
                let new_row_id = combo.get_u64("new_row_id");
                let multiplier_items =
                    combo
                        .get_array("source_rows")
                        .ok_or_else(|| TheoryError::AntiUnification {
                            detail: format!("combination in {relative} misses source_rows"),
                        })?;
                let mut multipliers = Vec::with_capacity(multiplier_items.len());
                let mut origins = Vec::with_capacity(multiplier_items.len());
                let mut all_power = true;
                for source_row in multiplier_items {
                    let text = source_row.get_str("multiplier").ok_or_else(|| {
                        TheoryError::AntiUnification {
                            detail: format!("combination in {relative} misses multiplier"),
                        }
                    })?;
                    let value =
                        BigInt::from_decimal(text).ok_or_else(|| TheoryError::AntiUnification {
                            detail: format!(
                                "combination in {relative} has invalid multiplier {text:?}"
                            ),
                        })?;
                    if signed_power_of_two_64(&value).is_none() {
                        all_power = false;
                    }
                    multipliers.push(value);
                    origins.push(
                        source_row
                            .get_str("origin")
                            .unwrap_or("unknown_origin")
                            .to_string(),
                    );
                }
                let constant_text = combo.get_str("combined_constant").unwrap_or("0");
                let constant = BigInt::from_decimal(constant_text).ok_or_else(|| {
                    TheoryError::AntiUnification {
                        detail: format!(
                            "combination in {relative} has invalid combined_constant {constant_text:?}"
                        ),
                    }
                })?;
                let term_items = combo.get_array("combined_terms").ok_or_else(|| {
                    TheoryError::AntiUnification {
                        detail: format!("combination in {relative} misses combined_terms"),
                    }
                })?;
                let mut terms = Vec::with_capacity(term_items.len());
                let mut terms_all_power = true;
                let mut has_two_to_64 = false;
                for term in term_items {
                    let atom = term
                        .get_u64("atom")
                        .ok_or_else(|| TheoryError::AntiUnification {
                            detail: format!("combination in {relative} misses atom id"),
                        })? as i64;
                    let coefficient_text = term.get_str("coefficient").ok_or_else(|| {
                        TheoryError::AntiUnification {
                            detail: format!("combination in {relative} misses coefficient"),
                        }
                    })?;
                    let coefficient = BigInt::from_decimal(coefficient_text).ok_or_else(|| {
                        TheoryError::AntiUnification {
                            detail: format!(
                                "combination in {relative} has invalid coefficient {coefficient_text:?}"
                            ),
                        }
                    })?;
                    if signed_power_of_two_64(&coefficient).is_none() {
                        terms_all_power = false;
                    }
                    if signed_power_of_two_64(&coefficient)
                        .map(|(_, exponent)| exponent >= 1)
                        .unwrap_or(false)
                    {
                        has_two_to_64 = true;
                    }
                    let name = term
                        .get_str("name")
                        .map(str::to_string)
                        .unwrap_or_else(|| format!("atom_{atom}"));
                    terms.push(RealRowTerm {
                        atom,
                        name,
                        coefficient,
                    });
                }
                let row_shape = real_combination_multiplier_term(&multipliers);
                let combined_relation_shape = real_combined_relation_term(&constant, &terms);
                let instance = RealRowInstance {
                    source_path: relative.to_string(),
                    source_sha256: digest.clone(),
                    program: program.to_string(),
                    kind: REAL_COMBINATION_KIND.to_string(),
                    locator: format!(
                        "round={round_number}:basis={basis_index}:new_row_id={}",
                        new_row_id
                            .map(|v| v.to_string())
                            .unwrap_or("none".to_string())
                    ),
                    constant,
                    terms,
                    source_multipliers: multipliers,
                    source_row_origins: origins,
                    row_shape,
                    combined_relation_shape,
                    has_two_to_64_coefficient: has_two_to_64,
                    all_coefficients_signed_powers_of_two_64: terms_all_power,
                    all_source_multipliers_signed_powers_of_two_64: all_power,
                };
                total_combos += 1;
                if all_power {
                    combos_with_power_multiplier += 1;
                }
                parsed_combinations.push(instance);
            }
        }
        if duplicate_of.is_none() {
            if let Some(example) = parsed_combinations.iter().find(|instance| {
                instance.source_multipliers.iter().any(|m| {
                    signed_power_of_two_64(m)
                        .map(|(_, exponent)| exponent >= 1)
                        .unwrap_or(false)
                })
            }) {
                let multipliers: Vec<String> = example
                    .source_multipliers
                    .iter()
                    .map(|value| value.to_string())
                    .collect();
                example_combinations.push(format!(
                    "real-combination:{}#sha256={}#{}:source_rows={}:multipliers=[{}]",
                    example.source_path,
                    example.source_sha256,
                    example.locator,
                    example.source_multipliers.len(),
                    multipliers.join(",")
                ));
            }
            seen_combination_digests.insert(digest.clone(), relative.to_string());
            programs.insert(program.to_string());
            combinations.extend(parsed_combinations);
        }
        sources.push(RealSourceSummary {
            path: relative.to_string(),
            sha256: digest,
            kind: REAL_COMBINATION_KIND.to_string(),
            program: program.to_string(),
            duplicate_of,
            dump_rows: 0,
            combinations: total_combos,
            rows_with_two_to_64_coefficient: 0,
            combinations_with_signed_power_of_two_64_multiplier: combos_with_power_multiplier,
            source_dump_path,
            source_dump_sha256,
        });
    }

    let carry_row_family_instances = rows
        .iter()
        .filter(|instance| is_weighted_carry_row(instance))
        .count();
    let rows_with_two_to_64_coefficient = rows
        .iter()
        .filter(|instance| instance.has_two_to_64_coefficient)
        .count();
    Ok(RealRowCorpus {
        sources,
        programs: programs.into_iter().collect(),
        distinct_dump_digests: seen_dump_digests.len(),
        distinct_combination_digests: seen_combination_digests.len(),
        dump_row_instances: rows.len(),
        elimination_combination_instances: combinations.len(),
        total_real_instances: rows.len() + combinations.len(),
        constructed_fixture_instances: 16,
        rows_with_two_to_64_coefficient,
        carry_row_family_instances,
        all_terms_exact_integers,
        example_real_rows: example_rows,
        example_real_combinations: example_combinations,
        rows,
        combinations,
    })
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PatternGroup {
    pub group: String,
    pub matched_instances: usize,
    pub pattern: Term,
    pub pattern_variables: usize,
    pub pattern_nodes: usize,
    pub all_match: bool,
}

impl PatternGroup {
    pub fn to_json(&self) -> Json {
        Json::object([
            ("group", Json::Str(self.group.clone())),
            (
                "matched_instances",
                Json::UInt(self.matched_instances as u64),
            ),
            ("pattern", self.pattern.to_json()),
            (
                "pattern_variables",
                Json::UInt(self.pattern_variables as u64),
            ),
            ("pattern_nodes", Json::UInt(self.pattern_nodes as u64)),
            ("all_match", Json::Bool(self.all_match)),
        ])
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RealRowAntiUnification {
    pub carry_row_instances: usize,
    pub carry_row_exact_profile_instances: usize,
    pub carry_row_source_files: usize,
    pub carry_row_programs: usize,
    pub carry_row_pattern: Term,
    pub carry_row_pattern_variables: usize,
    pub carry_row_pattern_nodes: usize,
    pub carry_row_pattern_contains_two_to_64: bool,
    pub carry_row_coefficient_profile_pattern: Term,
    pub carry_row_coefficient_profile_variables: usize,
    pub carry_row_coefficient_profile_nodes: usize,
    pub carry_row_all_match: bool,
    pub combination_instances: usize,
    pub combination_source_files: usize,
    pub combination_programs: usize,
    pub all_source_multipliers_signed_powers_of_two_64: bool,
    pub source_multiplier_values: BTreeMap<String, usize>,
    pub source_multiplier_min_exponent: Option<u32>,
    pub source_multiplier_max_exponent: Option<u32>,
    pub combinations_with_positive_exponent_multiplier: usize,
    pub combinations_with_two_to_64_coefficient: usize,
    pub multiplier_patterns: Vec<PatternGroup>,
    pub combined_relation_patterns: Vec<PatternGroup>,
    pub all_match: bool,
}

impl RealRowAntiUnification {
    pub fn to_json(&self) -> Json {
        let mut multiplier_values = BTreeMap::new();
        for (value, count) in &self.source_multiplier_values {
            multiplier_values.insert(value.clone(), Json::UInt(*count as u64));
        }
        Json::object([
            (
                "carry_row_family",
                Json::object([
                    (
                        "matched_instances",
                        Json::UInt(self.carry_row_instances as u64),
                    ),
                    (
                        "exact_2_64_1_m1_m1_m1_instances",
                        Json::UInt(self.carry_row_exact_profile_instances as u64),
                    ),
                    (
                        "source_files",
                        Json::UInt(self.carry_row_source_files as u64),
                    ),
                    ("programs", Json::UInt(self.carry_row_programs as u64)),
                    ("row_pattern", self.carry_row_pattern.to_json()),
                    (
                        "row_pattern_variables",
                        Json::UInt(self.carry_row_pattern_variables as u64),
                    ),
                    (
                        "row_pattern_nodes",
                        Json::UInt(self.carry_row_pattern_nodes as u64),
                    ),
                    (
                        "row_pattern_contains_two_to_64",
                        Json::Bool(self.carry_row_pattern_contains_two_to_64),
                    ),
                    (
                        "coefficient_profile_pattern",
                        self.carry_row_coefficient_profile_pattern.to_json(),
                    ),
                    (
                        "coefficient_profile_pattern_variables",
                        Json::UInt(self.carry_row_coefficient_profile_variables as u64),
                    ),
                    (
                        "coefficient_profile_pattern_nodes",
                        Json::UInt(self.carry_row_coefficient_profile_nodes as u64),
                    ),
                    ("all_match", Json::Bool(self.carry_row_all_match)),
                ]),
            ),
            (
                "elimination_combinations",
                Json::object([
                    (
                        "matched_instances",
                        Json::UInt(self.combination_instances as u64),
                    ),
                    (
                        "source_files",
                        Json::UInt(self.combination_source_files as u64),
                    ),
                    ("programs", Json::UInt(self.combination_programs as u64)),
                    (
                        "all_source_multipliers_signed_powers_of_two_64",
                        Json::Bool(self.all_source_multipliers_signed_powers_of_two_64),
                    ),
                    ("source_multiplier_values", Json::Obj(multiplier_values)),
                    (
                        "source_multiplier_min_exponent",
                        match self.source_multiplier_min_exponent {
                            Some(value) => Json::UInt(value as u64),
                            None => Json::Null,
                        },
                    ),
                    (
                        "source_multiplier_max_exponent",
                        match self.source_multiplier_max_exponent {
                            Some(value) => Json::UInt(value as u64),
                            None => Json::Null,
                        },
                    ),
                    (
                        "combinations_with_positive_exponent_multiplier",
                        Json::UInt(self.combinations_with_positive_exponent_multiplier as u64),
                    ),
                    (
                        "combinations_with_two_to_64_coefficient",
                        Json::UInt(self.combinations_with_two_to_64_coefficient as u64),
                    ),
                    (
                        "multiplier_patterns_by_source_row_count",
                        Json::array(self.multiplier_patterns.iter().map(PatternGroup::to_json)),
                    ),
                    (
                        "combined_relation_patterns_by_term_count",
                        Json::array(
                            self.combined_relation_patterns
                                .iter()
                                .map(PatternGroup::to_json),
                        ),
                    ),
                    ("all_match", Json::Bool(self.all_match)),
                ]),
            ),
        ])
    }
}

fn pattern_group(label: String, terms: &[Term]) -> Result<PatternGroup, TheoryError> {
    let pattern = least_general_generalisation(terms)?;
    let all_match = terms.iter().all(|term| matches_pattern(&pattern, term));
    Ok(PatternGroup {
        group: label,
        matched_instances: terms.len(),
        pattern_variables: pattern.variable_count(),
        pattern_nodes: pattern.node_count(),
        all_match,
        pattern,
    })
}

/// Anti-unify the row and coefficient shapes of the real branch row corpus.
/// Row shapes are grouped by structural arity so the least general
/// generalisation is meaningful; the carry-row family and the combination
/// families are reported separately.
pub fn anti_unify_real_rows(corpus: &RealRowCorpus) -> Result<RealRowAntiUnification, TheoryError> {
    let carry_rows: Vec<&RealRowInstance> = corpus
        .rows
        .iter()
        .filter(|instance| is_weighted_carry_row(instance))
        .collect();
    if carry_rows.is_empty() {
        return err(TheoryError::AntiUnification {
            detail: "real branch dumps contain no 5-term {2^64,1,1,1,1} carry-conservation rows"
                .to_string(),
        });
    }
    let carry_row_terms: Vec<Term> = carry_rows
        .iter()
        .map(|instance| real_row_shape_term(&instance.constant, &instance.terms))
        .collect();
    let carry_profiles: Vec<Term> = carry_rows
        .iter()
        .map(|instance| real_coefficient_profile_term(&instance.constant, &instance.terms))
        .collect();
    let carry_pattern = least_general_generalisation(&carry_row_terms)?;
    let carry_profile_pattern = least_general_generalisation(&carry_profiles)?;
    let carry_profile_pattern_variables = carry_profile_pattern.variable_count();
    let carry_profile_pattern_nodes = carry_profile_pattern.node_count();
    let carry_all_match = carry_row_terms
        .iter()
        .all(|term| matches_pattern(&carry_pattern, term))
        && carry_profiles
            .iter()
            .all(|term| matches_pattern(&carry_profile_pattern, term));
    let carry_sources: BTreeSet<&str> = carry_rows
        .iter()
        .map(|instance| instance.source_path.as_str())
        .collect();
    let carry_programs: BTreeSet<&str> = carry_rows
        .iter()
        .map(|instance| instance.program.as_str())
        .collect();
    let base = base_two_to_64();
    let exact_profile_instances = carry_rows
        .iter()
        .filter(|instance| {
            let (_, sorted) = sorted_normalized_terms(&instance.constant, &instance.terms);
            sorted.len() == 5
                && sorted[0].coefficient == base
                && sorted[1].coefficient == BigInt::one()
                && sorted[2].coefficient == BigInt::one().neg()
                && sorted[3].coefficient == BigInt::one().neg()
                && sorted[4].coefficient == BigInt::one().neg()
        })
        .count();
    let carry_row_exact_profile_instances = exact_profile_instances;

    if corpus.combinations.is_empty() {
        return err(TheoryError::AntiUnification {
            detail: "real elimination-combination corpus is empty".to_string(),
        });
    }
    let mut all_multipliers_power = true;
    let mut multiplier_values: BTreeMap<String, usize> = BTreeMap::new();
    let mut min_exponent: Option<u32> = None;
    let mut max_exponent: Option<u32> = None;
    let mut positive_exponent_combos = 0usize;
    let mut combos_with_two_to_64 = 0usize;
    let mut multiplier_groups: BTreeMap<usize, Vec<Term>> = BTreeMap::new();
    let mut combined_groups: BTreeMap<usize, Vec<Term>> = BTreeMap::new();
    let mut combination_sources: BTreeSet<&str> = BTreeSet::new();
    let mut combination_programs: BTreeSet<&str> = BTreeSet::new();
    for instance in &corpus.combinations {
        if !instance.all_source_multipliers_signed_powers_of_two_64 {
            all_multipliers_power = false;
        }
        let mut has_positive = false;
        for multiplier in &instance.source_multipliers {
            *multiplier_values.entry(multiplier.to_string()).or_insert(0) += 1;
            match signed_power_of_two_64(multiplier) {
                Some((_, exponent)) => {
                    min_exponent = Some(min_exponent.map_or(exponent, |m| m.min(exponent)));
                    max_exponent = Some(max_exponent.map_or(exponent, |m| m.max(exponent)));
                    if exponent >= 1 {
                        has_positive = true;
                    }
                }
                None => all_multipliers_power = false,
            }
        }
        if has_positive {
            positive_exponent_combos += 1;
        }
        if instance.has_two_to_64_coefficient {
            combos_with_two_to_64 += 1;
        }
        combination_sources.insert(instance.source_path.as_str());
        combination_programs.insert(instance.program.as_str());
        multiplier_groups
            .entry(instance.source_multipliers.len())
            .or_default()
            .push(real_combination_multiplier_term(
                &instance.source_multipliers,
            ));
        combined_groups
            .entry(instance.terms.len())
            .or_default()
            .push(real_combined_relation_term(
                &instance.constant,
                &instance.terms,
            ));
    }
    let mut multiplier_patterns = Vec::new();
    let mut combined_patterns = Vec::new();
    let mut all_match = carry_all_match;
    for (source_count, terms) in &multiplier_groups {
        let group = pattern_group(format!("source_row_count={source_count}"), terms)?;
        all_match &= group.all_match;
        multiplier_patterns.push(group);
    }
    for (term_count, terms) in &combined_groups {
        let group = pattern_group(format!("combined_term_count={term_count}"), terms)?;
        all_match &= group.all_match;
        combined_patterns.push(group);
    }

    Ok(RealRowAntiUnification {
        carry_row_instances: carry_rows.len(),
        carry_row_exact_profile_instances,
        carry_row_source_files: carry_sources.len(),
        carry_row_programs: carry_programs.len(),
        carry_row_pattern_variables: carry_pattern.variable_count(),
        carry_row_pattern_nodes: carry_pattern.node_count(),
        carry_row_pattern_contains_two_to_64: term_contains_text(
            &carry_pattern,
            "18446744073709551616",
        ) || term_contains_text(
            &carry_profile_pattern,
            "18446744073709551616",
        ),
        carry_row_coefficient_profile_pattern: carry_profile_pattern,
        carry_row_coefficient_profile_variables: carry_profile_pattern_variables,
        carry_row_coefficient_profile_nodes: carry_profile_pattern_nodes,
        carry_row_all_match: carry_all_match,
        carry_row_pattern: carry_pattern,
        combination_instances: corpus.combinations.len(),
        combination_source_files: combination_sources.len(),
        combination_programs: combination_programs.len(),
        all_source_multipliers_signed_powers_of_two_64: all_multipliers_power,
        source_multiplier_values: multiplier_values,
        source_multiplier_min_exponent: min_exponent,
        source_multiplier_max_exponent: max_exponent,
        combinations_with_positive_exponent_multiplier: positive_exponent_combos,
        combinations_with_two_to_64_coefficient: combos_with_two_to_64,
        multiplier_patterns,
        combined_relation_patterns: combined_patterns,
        all_match,
    })
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PowerOfTwo64Finding {
    pub emerged: bool,
    pub logged_as_discovered: bool,
    pub discovery_log_id: Option<String>,
    pub real_dump_rows_with_two_to_64_coefficient: usize,
    pub dump_row_instances: usize,
    pub carry_row_family_instances: usize,
    pub carry_row_pattern_contains_two_to_64: bool,
    pub all_source_multipliers_signed_powers_of_two_64: bool,
    pub combination_instances: usize,
    pub combinations_with_positive_exponent_multiplier: usize,
    pub source_multiplier_min_exponent: Option<u32>,
    pub source_multiplier_max_exponent: Option<u32>,
    pub carried_provenance: Vec<String>,
    pub conclusion: String,
}

impl PowerOfTwo64Finding {
    pub fn to_json(&self) -> Json {
        Json::object([
            ("emerged", Json::Bool(self.emerged)),
            (
                "logged_as_discovered",
                Json::Bool(self.logged_as_discovered),
            ),
            (
                "discovery_log_id",
                match &self.discovery_log_id {
                    Some(id) => Json::Str(id.clone()),
                    None => Json::Null,
                },
            ),
            ("base_value", Json::Str("18446744073709551616".to_string())),
            (
                "real_dump_rows_with_two_to_64_coefficient",
                Json::UInt(self.real_dump_rows_with_two_to_64_coefficient as u64),
            ),
            (
                "dump_row_instances",
                Json::UInt(self.dump_row_instances as u64),
            ),
            (
                "carry_row_family_instances",
                Json::UInt(self.carry_row_family_instances as u64),
            ),
            (
                "carry_row_pattern_contains_two_to_64",
                Json::Bool(self.carry_row_pattern_contains_two_to_64),
            ),
            (
                "all_source_multipliers_signed_powers_of_two_64",
                Json::Bool(self.all_source_multipliers_signed_powers_of_two_64),
            ),
            (
                "combination_instances",
                Json::UInt(self.combination_instances as u64),
            ),
            (
                "combinations_with_positive_exponent_multiplier",
                Json::UInt(self.combinations_with_positive_exponent_multiplier as u64),
            ),
            (
                "source_multiplier_min_exponent",
                match self.source_multiplier_min_exponent {
                    Some(value) => Json::UInt(value as u64),
                    None => Json::Null,
                },
            ),
            (
                "source_multiplier_max_exponent",
                match self.source_multiplier_max_exponent {
                    Some(value) => Json::UInt(value as u64),
                    None => Json::Null,
                },
            ),
            (
                "provenance",
                Json::array(self.carried_provenance.iter().cloned().map(Json::Str)),
            ),
            ("conclusion", Json::Str(self.conclusion.clone())),
        ])
    }
}

/// Decide whether power-of-2^64 weighting emerges from the real rows. The
/// decision uses only exact structural measurements over the real corpus.
pub fn analyze_power_of_two_64(
    corpus: &RealRowCorpus,
    anti: &RealRowAntiUnification,
) -> PowerOfTwo64Finding {
    let emerged = anti.carry_row_instances > 0
        && anti.carry_row_pattern_contains_two_to_64
        && anti.all_source_multipliers_signed_powers_of_two_64
        && anti.source_multiplier_max_exponent.unwrap_or(0) >= 1;
    let mut provenance = corpus.example_real_rows.clone();
    provenance.extend(corpus.example_real_combinations.clone());
    let conclusion = if emerged {
        format!(
            "discovered: {} of {} real dump rows carry an exact power-of-2^64 coefficient; {} five-term carry-conservation rows have normalized coefficient multiset {{2^64,1,1,1,1}} and the anti-unified row pattern retains literal 2^64 (exact normalized profile [2^64,1,-1,-1,-1] for {} of {}); every source-row multiplier across {} real elimination combinations in {} committed rows_raw files is a signed power (2^64)^k, k in {:?}..={:?}, and {} combinations include a positive-exponent multiplier",
            corpus.rows_with_two_to_64_coefficient,
            corpus.dump_row_instances,
            anti.carry_row_instances,
            anti.carry_row_exact_profile_instances,
            anti.carry_row_instances,
            anti.combination_instances,
            anti.combination_source_files,
            anti.source_multiplier_min_exponent,
            anti.source_multiplier_max_exponent,
            anti.combinations_with_positive_exponent_multiplier
        )
    } else {
        format!(
            "not discovered: real-row analysis did not satisfy all exact power-of-2^64 checks (carry rows={}, carry pattern contains 2^64={}, all source multipliers power of 2^64={}, max exponent={:?})",
            anti.carry_row_instances,
            anti.carry_row_pattern_contains_two_to_64,
            anti.all_source_multipliers_signed_powers_of_two_64,
            anti.source_multiplier_max_exponent
        )
    };
    PowerOfTwo64Finding {
        emerged,
        logged_as_discovered: emerged,
        discovery_log_id: if emerged {
            Some(POWER_TWO64_DISCOVERY_LOG_ID.to_string())
        } else {
            None
        },
        real_dump_rows_with_two_to_64_coefficient: corpus.rows_with_two_to_64_coefficient,
        dump_row_instances: corpus.dump_row_instances,
        carry_row_family_instances: anti.carry_row_instances,
        carry_row_pattern_contains_two_to_64: anti.carry_row_pattern_contains_two_to_64,
        all_source_multipliers_signed_powers_of_two_64: anti
            .all_source_multipliers_signed_powers_of_two_64,
        combination_instances: anti.combination_instances,
        combinations_with_positive_exponent_multiplier: anti
            .combinations_with_positive_exponent_multiplier,
        source_multiplier_min_exponent: anti.source_multiplier_min_exponent,
        source_multiplier_max_exponent: anti.source_multiplier_max_exponent,
        carried_provenance: provenance,
        conclusion,
    }
}

/// Build the discovery log for the emergent real-row power-of-2^64 weighting
/// pattern. Call only when [`analyze_power_of_two_64`] reports emergence.
pub fn build_power_of_two_64_discovery_log(
    corpus: &RealRowCorpus,
    anti: &RealRowAntiUnification,
    finding: &PowerOfTwo64Finding,
) -> Result<DiscoveryLog, TheoryError> {
    if !finding.emerged {
        return err(TheoryError::LibraryInvalid {
            detail: "refusing to build a discovered log when the real-row pattern did not emerge"
                .to_string(),
        });
    }
    let mut source_certificates = corpus.example_real_rows.clone();
    source_certificates.extend(corpus.example_real_combinations.clone());
    if source_certificates.is_empty() {
        return err(TheoryError::LibraryInvalid {
            detail: "discovered real-row log has no concrete row provenance".to_string(),
        });
    }
    let multiplier_pattern = anti
        .multiplier_patterns
        .first()
        .map(|group| json::encode(&group.pattern.to_json()))
        .unwrap_or_default();
    let log = DiscoveryLog {
        log_id: POWER_TWO64_DISCOVERY_LOG_ID.to_string(),
        origin: format!(
            "discovered from committed real branch elimination rows and combinations: {} real dump rows across {} distinct dumps and {} real elimination combinations in {} rows_raw JSON files ({} programs/branch states total); exact power-of-2^64 weighting emerges from real data, not from constructed fixtures",
            corpus.dump_row_instances,
            corpus.distinct_dump_digests,
            corpus.elimination_combination_instances,
            corpus.distinct_combination_digests,
            corpus.programs.len()
        ),
        origin_kind: ORIGIN_DISCOVERED.to_string(),
        source_certificates,
        source_provenance: corpus.source_provenance(),
        anti_unification_pattern: format!(
            "carry_row:{}; combination_multipliers:{}; base=2^64",
            json::encode(&anti.carry_row_pattern.to_json()),
            multiplier_pattern
        ),
        conjecture: format!(
            "Real branch elimination combinations weight local rows by signed powers of 2^64 ((2^64)^k, observed k in {:?}..={:?}); five-term carry-conservation rows have a coefficient of magnitude 2^64 with unit ±1 coefficients, and their anti-unified profile retains literal 2^64. This is a discovered empirical pattern over {} real row instances, not a proved general theorem.",
            anti.source_multiplier_min_exponent,
            anti.source_multiplier_max_exponent,
            corpus.total_real_instances
        ),
        induction_base: "not established: the discovered pattern is over finite committed real rows and no width-generic base case is claimed".to_string(),
        induction_step: "not established: no generic inductive proof of the real-row pattern is claimed; HOL replay of any induction schema remains the open blocker".to_string(),
        checker: "src/tools/theory_exploration.rs::anti_unify_real_rows and signed_power_of_two_64".to_string(),
        evidence_receipt: "research/receipts/t11_136_12_theory_exploration_real_rows.md".to_string(),
        human_proof_leakage: false,
        kernel_theorem_status: HOL_REPLAY_BLOCKER.to_string(),
        construction_steps: vec![
            DiscoveryStep {
                step: "parse every committed real branch dump and rows_raw combination file with exact integer arithmetic and sha256 provenance".to_string(),
                primitive: "exact_arithmetic".to_string(),
            },
            DiscoveryStep {
                step: "anti-unify the real carry-conservation row shapes and elimination-combination multiplier shapes".to_string(),
                primitive: "anti_unification".to_string(),
            },
            DiscoveryStep {
                step: "classify every recorded source multiplier and observed coefficient exactly as a signed power of 2^64".to_string(),
                primitive: "exact_arithmetic".to_string(),
            },
            DiscoveryStep {
                step: "record the discovered power-of-2^64 weighting pattern with concrete row and file provenance".to_string(),
                primitive: "exact_linear_algebra".to_string(),
            },
        ],
    };
    log.validate()?;
    Ok(log)
}

// ---------------------------------------------------------------------------
// Verified literature comparison
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LiteratureSource {
    pub name: &'static str,
    pub title: &'static str,
    pub authors: &'static str,
    pub year: u16,
    pub identifier: &'static str,
    pub url: &'static str,
    pub verified_via: &'static str,
    pub comparison: &'static str,
}

/// Sources whose titles, identifiers and authors were verified against the
/// arXiv API (`http://export.arxiv.org/api/query`) on
/// `LITERATURE_FETCH_DATE`. Failures are recorded honestly in the receipt.
pub const LITERATURE_SOURCES: &[LiteratureSource] = &[
    LiteratureSource {
        name: "QuickSpec",
        title: "Conjectures, Tests and Proofs: An Overview of Theory Exploration",
        authors: "Moa Johansson, Nicholas Smallbone",
        year: 2021,
        identifier: "arXiv:2109.03721",
        url: "https://arxiv.org/abs/2109.03721",
        verified_via: "arXiv API query all:QuickSpec on 2026-12-22",
        comparison: "QuickSpec generates candidate equations by term enumeration and random testing; our prototype collects already-certified instances, anti-unifies their symbolic linear rows into a single conjecture, and checks it by exact symbolic induction rather than random testing.",
    },
    LiteratureSource {
        name: "Hipster",
        title: "Hipster: Integrating Theory Exploration in a Proof Assistant",
        authors: "Moa Johansson, Dan Rosen, Nicholas Smallbone, Koen Claessen",
        year: 2014,
        identifier: "arXiv:1405.3426",
        url: "https://arxiv.org/abs/1405.3426",
        verified_via: "arXiv API query all:Hipster+theory+exploration on 2026-12-22",
        comparison: "Hipster explores Isabelle/HOL theories and proves discovered lemmas with induction; our prototype is narrower (weighted-carry linear telescopes), files explicit discovery logs, and does not claim Isabelle/HOL integration or general theory exploration.",
    },
    LiteratureSource {
        name: "DreamCoder",
        title: "DreamCoder: Growing generalizable, interpretable knowledge with wake-sleep Bayesian program learning",
        authors: "Kevin Ellis, Catherine Wong, Maxwell Nye, Mathias Sable-Meyer, Luc Cary, Lucas Morales, Luke Hewitt, Armando Solar-Lezama, Joshua B. Tenenbaum",
        year: 2020,
        identifier: "arXiv:2006.08381",
        url: "https://arxiv.org/abs/2006.08381",
        verified_via: "arXiv API query all:DreamCoder on 2026-12-22",
        comparison: "DreamCoder performs wake-sleep library learning over program abstractions with neural search; our library learning is deterministic anti-unification plus exact induction over symbolic linear certificates, with no neural component and no program-synthesis benchmark.",
    },
    LiteratureSource {
        name: "LEGO-Prover",
        title: "LEGO-Prover: Neural Theorem Proving with Growing Libraries",
        authors: "Haiming Wang, Huajian Xin, Chuanyang Zheng, Lin Li, Zhengying Liu, Qingxing Cao, Yinya Huang, Jing Xiong, Han Shi, Enze Xie, Jian Yin, Zhenguo Li, Heng Liao, Xiaodan Liang",
        year: 2023,
        identifier: "arXiv:2310.00656",
        url: "https://arxiv.org/abs/2310.00656",
        verified_via: "arXiv API query all:LEGO-Prover on 2026-12-22",
        comparison: "LEGO-Prover grows an LLM-proposed lemma library during neural theorem proving in Lean; our prototype is not an LLM prover and measures exact mechanical lemma reuse on its own self-generated certificate family, not miniF2F provability.",
    },
    LiteratureSource {
        name: "LLM Library Learning Fails (LEGO-Prover case study)",
        title: "LLM Library Learning Fails: A LEGO-Prover Case Study",
        authors: "Ian Berlot-Attwell, Frank Rudzicz, Xujie Si",
        year: 2025,
        identifier: "arXiv:2504.03048",
        url: "https://arxiv.org/abs/2504.03048",
        verified_via: "arXiv API query all:LEGO-Prover on 2026-12-22",
        comparison: "Reports no evidence of direct reuse of learned lemmas in LEGO-Prover; motivates our explicit reuse receipt counting exact applications rather than assuming a growing library helps.",
    },
    LiteratureSource {
        name: "Library Learning Doesn't",
        title: "Library Learning Doesn't: The Curious Case of the Single-Use \"Library\"",
        authors: "Ian Berlot-Attwell, Frank Rudzicz, Xujie Si",
        year: 2024,
        identifier: "arXiv:2410.20274",
        url: "https://arxiv.org/abs/2410.20274",
        verified_via: "arXiv API query all:LEGO-Prover on 2026-12-22",
        comparison: "Finds function reuse infrequent in LLM math library learning; our measured reuse is mechanical exact application count on a deliberately closed certificate family and is not evidence of general transfer.",
    },
];

pub fn literature_json() -> Json {
    Json::object([
        ("fetch_date", Json::Str(LITERATURE_FETCH_DATE.to_string())),
        (
            "verified_via",
            Json::Str(
                "arXiv API http://export.arxiv.org/api/query; actual fetch responses recorded in the receipt; no unverified citation is asserted"
                    .to_string(),
            ),
        ),
        (
            "sources",
            Json::array(LITERATURE_SOURCES.iter().map(|source| {
                Json::object([
                    ("name", Json::Str(source.name.to_string())),
                    ("title", Json::Str(source.title.to_string())),
                    ("authors", Json::Str(source.authors.to_string())),
                    ("year", Json::UInt(source.year as u64)),
                    ("identifier", Json::Str(source.identifier.to_string())),
                    ("url", Json::Str(source.url.to_string())),
                    ("verified_via", Json::Str(source.verified_via.to_string())),
                    ("comparison", Json::Str(source.comparison.to_string())),
                ])
            })),
        ),
    ])
}

// ---------------------------------------------------------------------------
// Report
// ---------------------------------------------------------------------------

pub fn build_report() -> Result<Json, TheoryError> {
    build_report_with_root(Path::new(env!("CARGO_MANIFEST_DIR")))
}

pub fn build_report_with_root(root: &Path) -> Result<Json, TheoryError> {
    let certificates = collect_certificates()?;
    let anti = anti_unify_certificates(&certificates)?;
    let conjecture = derive_conjecture(&certificates, &anti)?;
    let library = build_library(&certificates, &anti, &conjecture)?;
    let reuse = measure_lemma_reuse(&certificates, &library)?;
    let lemma = library
        .get(TELESCOPE_LEMMA_ID)
        .ok_or_else(|| TheoryError::LibraryInvalid {
            detail: "missing telescope lemma".to_string(),
        })?;
    let real_corpus = collect_real_row_corpus(root)?;
    let real_anti = anti_unify_real_rows(&real_corpus)?;
    let power_finding = analyze_power_of_two_64(&real_corpus, &real_anti);
    let mut discovery_logs = vec![lemma.discovery_log.to_json()];
    if power_finding.emerged {
        let log = build_power_of_two_64_discovery_log(&real_corpus, &real_anti, &power_finding)?;
        discovery_logs.push(log.to_json());
    }
    let library_json = library.to_json();
    Ok(Json::object([
        ("schema", Json::Str(SCHEMA.to_string())),
        ("task", Json::Str(TASK.to_string())),
        (
            "authority",
            Json::Str(
                "native exact symbolic/concrete checker over constructed fixture certificates plus exact real-branch row/combination parsing; not on the verdict path and not a HOL Light kernel proof"
                    .to_string(),
            ),
        ),
        (
            "origin_labelling",
            Json::object([
                (
                    "constructed_capability_id",
                    Json::Str(TELESCOPE_LEMMA_ID.to_string()),
                ),
                (
                    "constructed_origin_kind",
                    Json::Str(ORIGIN_GENERALISED_FROM_CONSTRUCTED_EXAMPLES.to_string()),
                ),
                (
                    "constructed_label",
                    Json::Str("generalised from constructed examples".to_string()),
                ),
                (
                    "constructed_source_kind",
                    Json::Str(CONSTRUCTED_SOURCE_KIND.to_string()),
                ),
                (
                    "constructed_source_certificates",
                    Json::UInt(certificates.len() as u64),
                ),
                (
                    "real_branch_instances",
                    Json::UInt(real_corpus.total_real_instances as u64),
                ),
                ("human_proof_leakage", Json::Bool(false)),
                (
                    "note",
                    Json::Str(
                        "weighted_carry_telescope is generalised from constructed fixture examples (widths 2..9, base 10, coefficients 1 and 3), not discovered from real branch rows; the separate real-row power-of-2^64 finding is logged as discovered with concrete file and sha256 provenance"
                            .to_string(),
                    ),
                ),
            ]),
        ),
        (
            "collection",
            Json::object([
                (
                    "collection_kind",
                    Json::Str("constructed_fixture_certificates".to_string()),
                ),
                (
                    "origin_kind",
                    Json::Str(ORIGIN_GENERALISED_FROM_CONSTRUCTED_EXAMPLES.to_string()),
                ),
                (
                    "constructed_source_kind",
                    Json::Str(CONSTRUCTED_SOURCE_KIND.to_string()),
                ),
                ("instances", Json::UInt(certificates.len() as u64)),
                (
                    "widths",
                    Json::array(
                        conjecture
                            .widths
                            .iter()
                            .map(|width| Json::UInt(*width as u64)),
                    ),
                ),
                (
                    "families",
                    Json::array(
                        ["add_carry_conservation", "cmul_weighted_scalar"]
                            .iter()
                            .map(|family| Json::Str((*family).to_string())),
                    ),
                ),
                (
                    "all_concrete_verified",
                    Json::Bool(certificates.iter().all(|c| c.concrete_verified)),
                ),
                (
                    "all_symbolic_verified",
                    Json::Bool(certificates.iter().all(|c| c.symbolic_verified)),
                ),
                (
                    "not_real_branch_rows",
                    Json::Bool(true),
                ),
            ]),
        ),
        (
            "anti_unification",
            Json::object([
                ("matched_instances", Json::UInt(anti.matched_instances as u64)),
                ("row_pattern", anti.row_pattern.to_json()),
                ("target_pattern", anti.target_pattern.to_json()),
                (
                    "row_pattern_variables",
                    Json::UInt(anti.row_pattern_variables as u64),
                ),
                (
                    "row_pattern_nodes",
                    Json::UInt(anti.row_pattern_nodes as u64),
                ),
                (
                    "target_pattern_variables",
                    Json::UInt(anti.target_pattern_variables as u64),
                ),
                (
                    "target_pattern_nodes",
                    Json::UInt(anti.target_pattern_nodes as u64),
                ),
                (
                    "shared_row_term_count",
                    Json::UInt(anti.shared_row_term_count as u64),
                ),
                (
                    "all_weights_are_powers",
                    Json::Bool(anti.all_weights_are_powers),
                ),
                (
                    "all_intermediate_carries_cancelled",
                    Json::Bool(anti.all_intermediate_carries_cancelled),
                ),
                (
                    "all_boundary_carries_two",
                    Json::Bool(anti.all_boundary_carries_two),
                ),
                (
                    "evidence_kind",
                    Json::Str(
                        "constructed fixture certificates only (not real branch rows)".to_string(),
                    ),
                ),
            ]),
        ),
        (
            "real_row_corpus",
            real_corpus.to_json(),
        ),
        (
            "real_row_anti_unification",
            real_anti.to_json(),
        ),
        ("power_of_two_64_finding", power_finding.to_json()),
        (
            "discovery_logs",
            Json::array(discovery_logs),
        ),
        (
            "hol_replay_blocker",
            Json::object([
                (
                    "native_check_is_hol_kernel_theorem",
                    Json::Bool(false),
                ),
                ("kernel_theorem_claimed", Json::Bool(false)),
                ("status", Json::Str("open".to_string())),
                (
                    "blocker",
                    Json::Str(
                        "HOL replay of the generic induction schema (base case and symbolic n -> n+1 step) in the HOL Light kernel is the blocker for using the native generic induction check as a kernel theorem"
                            .to_string(),
                    ),
                ),
                ("native_checker", Json::Str("src/tools/theory_exploration.rs::check_generic_induction_conjecture".to_string())),
                ("full_statement", Json::Str(HOL_REPLAY_BLOCKER.to_string())),
            ]),
        ),
        (
            "conjecture",
            Json::object([
                ("id", Json::Str(conjecture.id.clone())),
                ("statement", Json::Str(conjecture.statement.clone())),
                (
                    "source_instances",
                    Json::UInt(conjecture.source_instances as u64),
                ),
                ("source_kind", Json::Str(CONSTRUCTED_SOURCE_KIND.to_string())),
                (
                    "origin_kind",
                    Json::Str(ORIGIN_GENERALISED_FROM_CONSTRUCTED_EXAMPLES.to_string()),
                ),
                (
                    "row_pattern",
                    conjecture.row_pattern.to_json(),
                ),
                (
                    "target_pattern",
                    conjecture.target_pattern.to_json(),
                ),
                (
                    "induction",
                    Json::object([
                        ("base_width", Json::UInt(conjecture.induction.base_width as u64)),
                        (
                            "base_verified",
                            Json::Bool(conjecture.induction.base_verified),
                        ),
                        (
                            "step_verified",
                            Json::Bool(conjecture.induction.step_verified),
                        ),
                        ("symbolic_n", Json::Bool(conjecture.induction.symbolic_n)),
                        (
                            "intermediate_carry_cancelled",
                            Json::Bool(conjecture.induction.intermediate_carry_cancelled),
                        ),
                        (
                            "target_terms_base",
                            Json::UInt(conjecture.induction.target_terms_base as u64),
                        ),
                        (
                            "target_terms_step",
                            Json::UInt(conjecture.induction.target_terms_step as u64),
                        ),
                        (
                            "checked_widths",
                            Json::array(
                                conjecture
                                    .induction
                                    .checked_widths
                                    .iter()
                                    .map(|w| Json::UInt(*w as u64)),
                            ),
                        ),
                        (
                            "concrete_widths_verified",
                            Json::UInt(conjecture.induction.concrete_widths_verified as u64),
                        ),
                        (
                            "native_check_is_hol_kernel_theorem",
                            Json::Bool(false),
                        ),
                        (
                            "hol_replay_blocked",
                            Json::Bool(true),
                        ),
                    ]),
                ),
                ("honest_label", Json::Str(conjecture.honest_label.clone())),
            ]),
        ),
        (
            "library",
            Json::object([
                ("schema", Json::Str(LIBRARY_SCHEMA.to_string())),
                ("lemma_count", Json::UInt(library.len() as u64)),
                ("discovery_logs", Json::UInt(library.len() as u64)),
                (
                    "lemmas",
                    Json::array([lemma.to_json()]),
                ),
                (
                    "canonical_document",
                    library_json,
                ),
                ("reuse", reuse.to_json()),
            ]),
        ),
        ("literature_comparison", literature_json()),
        (
            "provenance",
            Json::object([
                (
                    "source",
                    Json::Str(
                        "constructed fixture certificates from certificate_families plus exact parsed committed real branch dumps and rows_raw elimination-combination files"
                            .to_string(),
                    ),
                ),
                (
                    "constructed_origin_kind",
                    Json::Str(ORIGIN_GENERALISED_FROM_CONSTRUCTED_EXAMPLES.to_string()),
                ),
                (
                    "real_row_sources",
                    Json::UInt(real_corpus.sources.len() as u64),
                ),
                (
                    "real_row_programs",
                    Json::UInt(real_corpus.programs.len() as u64),
                ),
                (
                    "real_row_instances",
                    Json::UInt(real_corpus.total_real_instances as u64),
                ),
                (
                    "sealed_provenance",
                    Json::Str("preserved: no sealed/protected target was opened".to_string()),
                ),
                ("human_proof_leakage", Json::Bool(false)),
                ("generated_only", Json::Bool(true)),
            ]),
        ),
        (
            "limitations",
            Json::array([
                Json::Str(
                    "weighted_carry_telescope is generalised_from_constructed_examples (16 constructed fixture certificates at widths 2..9, base 10); it is not discovered from real branch rows"
                        .to_string(),
                ),
                Json::Str(
                    "the native generic induction check is exact symbolic linear algebra in this checker with formal B, c and n; it is not a HOL Light kernel theorem and HOL replay of the induction schema is the open blocker for kernel-theorem status"
                        .to_string(),
                ),
                Json::Str(format!(
                    "the real-row corpus contains {} real instances from {} distinct dump digests and {} distinct combination digests over {} documented programs/branch states; this is a finite committed corpus past five programs, not an unseen population, and no cross-program transfer claim is made",
                    real_corpus.total_real_instances,
                    real_corpus.distinct_dump_digests,
                    real_corpus.distinct_combination_digests,
                    real_corpus.programs.len()
                )),
                Json::Str(
                    "lemma reuse is measured on the constructed weighted-carry fixture family; it is not evidence of transfer to sealed closures, real branch closures or LLM theorem-proving benchmarks"
                        .to_string(),
                ),
                Json::Str(
                    "the discovered power-of-2^64 weighting pattern is an empirical pattern over committed real rows and combinations; no width-generic induction proof or kernel theorem is claimed for it"
                        .to_string(),
                ),
                Json::Str(
                    "literature was verified via the arXiv API on 2026-12-22; live fetches failed for none of the six listed sources, and other queries (for example the broader Hipster query) returned unrelated results that were discarded"
                        .to_string(),
                ),
            ]),
        ),
    ]))
}

pub fn validate_report(report: &Json, schema_path: &std::path::Path) -> Result<(), TheoryError> {
    crate::tools::schema_validate::validate_file(schema_path, report).map_err(|errors| {
        TheoryError::Schema {
            detail: errors.join("; "),
        }
    })
}

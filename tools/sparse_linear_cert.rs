//! Adaptive exact sparse linear algebra engine for scaled linear certificates
//! (T11.116.11).
//!
//! Given linear facts `fact_i` and a target `target` over named atoms and
//! rational constants, this prototype seeks the exact rational vector `lambda`
//! solving
//!
//! ```text
//!     A^T lambda = e
//! ```
//!
//! where the rows of `A` are the facts and `e` is the target over the shared
//! atom/constant columns.  It returns the denominator-cleared integer
//! certificate
//!
//! ```text
//!     D * target = sum_i mu_i * fact_i ,   D > 0, mu_i in Z
//! ```
//!
//! in the same canonical `tekmerion-native-arith-cert/v1` format accepted by
//! `tools/native_arith_check.rs`.
//!
//! # Implemented paths
//!
//! * `markowitz`: sparse exact rational forward elimination with Markowitz
//!   pivoting (minimum `(row_nnz - 1) * (col_nnz - 1)` over the active
//!   submatrix), exact back substitution, and exact residual checking.
//! * `bareiss`: denominator-cleared integer matrix and fraction-free Bareiss
//!   elimination with Markowitz pivot selection; every update divides exactly
//!   by the previous pivot and a failed division is a typed refusal, never a
//!   silently wrong answer.
//! * `modular`: sparse modular elimination over several 61-bit primes, CRT
//!   accumulation and rational reconstruction (plus an explicit signed-integer
//!   candidate fast path).  Every reconstructed candidate is checked by the
//!   same exact rational residual verifier before it can be returned;
//!   rank-deficient/inconsistent modular reductions fall back to the exact
//!   rational path.
//! * `dense`: a deliberately naive dense rational Gaussian-elimination baseline
//!   used only for benchmarking/comparison, never selected adaptively.
//! * `auto`: adaptive selection over connected blocks of the bipartite
//!   fact/column graph.  Blocks are solved independently; a cheap structural
//!   simulation of Markowitz elimination estimates the work.  Blocks with
//!   estimate <= 256 or at most 8 unknowns use sparse Markowitz rational
//!   elimination; larger predicted work uses modular elimination first with
//!   exact verification and exact rational fallback.  Bareiss is available as
//!   an explicit path.
//!
//! # Trust boundary and refusal discipline
//!
//! No solver output is accepted without an independent exact replay of the
//! scaled identity from the original parsed forms / sparse matrix (all
//! residual entries must be exactly zero over QQ).  Explicit typed refusals
//! cover inconsistent/obstructed systems, non-integral solutions when the
//! caller requires `D = 1`, exhausted limits, dimension mismatches, malformed
//! or non-canonical input, digest mismatches and failed verification.
//!
//! This is an isolated prototype under `tools/`.  It does not modify `src/**`,
//! does not run HOL Light, does not read human proof files, and makes no
//! coverage, reserve, soundness or kernel-speedup claim.  Exact arbitrary
//! precision integer arithmetic reuses the repository's committed
//! `src/tools/arith_derive/exact_int.rs` read-only via `#[path]`.  The
//! committed current certificate finder `linear_certificate.rs` is also
//! included read-only (outside `cfg(test)`) only for equivalence and benchmark
//! comparison through the `equiv` and `bench` commands.

#![allow(dead_code)]

#[path = "../src/tools/arith_derive/exact_int.rs"]
mod exact_int;

#[path = "../src/tools/construction_context.rs"]
mod construction_context;

use construction_context::{CacheCapability, ConstructionContext, ContextRefusal};

#[cfg(not(test))]
#[path = "../src/tools/arith_derive/linear_certificate.rs"]
mod legacy_path;

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
#[cfg(not(test))]
use std::time::Instant;

pub use exact_int::ExactInt;

pub const SYSTEM_HEADER: &str = "tekmerion-sparse-system/v1";
pub const SYSTEM_CLAIM: &str = "claim=A-transpose-lambda-e";
pub const CERT_HEADER: &str = "tekmerion-native-arith-cert/v1";
pub const CERT_CLAIM: &str = "claim=scaled-linear-identity";
pub const MAX_ATOM_LEN: usize = 128;

// ---------------------------------------------------------------------------
// Exact rationals and linear forms
// ---------------------------------------------------------------------------

/// A reduced exact rational `num/den` with `den > 0`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Rational {
    num: ExactInt,
    den: ExactInt,
}

impl Default for Rational {
    fn default() -> Self {
        Rational::zero()
    }
}

impl Rational {
    pub fn zero() -> Rational {
        Rational {
            num: ExactInt::zero(),
            den: ExactInt::one(),
        }
    }

    pub fn one() -> Rational {
        Rational {
            num: ExactInt::one(),
            den: ExactInt::one(),
        }
    }

    pub fn from_i64(value: i64) -> Rational {
        Rational {
            num: ExactInt::from_i64(value),
            den: ExactInt::one(),
        }
    }

    pub fn from_exact_int(value: ExactInt) -> Rational {
        Rational {
            num: value,
            den: ExactInt::one(),
        }
    }

    pub fn new(num: ExactInt, den: ExactInt) -> Option<Rational> {
        if den.is_zero() {
            return None;
        }
        let (num, den) = if den.is_negative() {
            (num.neg(), den.neg())
        } else {
            (num, den)
        };
        if num.is_zero() {
            return Some(Rational::zero());
        }
        if den.is_one() {
            return Some(Rational { num, den });
        }
        let g = num.gcd(&den);
        let reduced_num = num.div_exact(&g)?;
        let reduced_den = den.div_exact(&g)?;
        Some(Rational {
            num: reduced_num,
            den: reduced_den,
        })
    }

    pub fn numerator(&self) -> &ExactInt {
        &self.num
    }

    pub fn denominator(&self) -> &ExactInt {
        &self.den
    }

    pub fn is_zero(&self) -> bool {
        self.num.is_zero()
    }

    pub fn is_integer(&self) -> bool {
        self.den.is_one()
    }

    pub fn neg(&self) -> Rational {
        Rational {
            num: self.num.neg(),
            den: self.den.clone(),
        }
    }

    pub fn add(&self, other: &Rational) -> Rational {
        if self.is_zero() {
            return other.clone();
        }
        if other.is_zero() {
            return self.clone();
        }
        let num = self.num.mul(&other.den).add(&other.num.mul(&self.den));
        let den = self.den.mul(&other.den);
        Rational::new(num, den).expect("nonzero denominator")
    }

    pub fn sub(&self, other: &Rational) -> Rational {
        if other.is_zero() {
            return self.clone();
        }
        self.add(&other.neg())
    }

    pub fn mul(&self, other: &Rational) -> Rational {
        if self.is_zero() || other.is_zero() {
            return Rational::zero();
        }
        let num = self.num.mul(&other.num);
        let den = self.den.mul(&other.den);
        Rational::new(num, den).expect("nonzero denominator")
    }

    pub fn mul_int(&self, factor: &ExactInt) -> Rational {
        if factor.is_zero() || self.is_zero() {
            return Rational::zero();
        }
        Rational::new(self.num.mul(factor), self.den.clone()).expect("nonzero denominator")
    }

    pub fn div(&self, other: &Rational) -> Option<Rational> {
        if other.is_zero() {
            return None;
        }
        if self.is_zero() {
            return Some(Rational::zero());
        }
        Rational::new(self.num.mul(&other.den), self.den.mul(&other.num))
    }

    pub fn to_scaled_integer(&self, scale: &ExactInt) -> Option<ExactInt> {
        let factor = scale.div_exact(&self.den)?;
        Some(self.num.mul(&factor))
    }

    pub fn canonical_token(&self) -> String {
        format!("{}/{}", self.num, self.den)
    }
}

/// A linear form `constant + sum_atom coeff * atom`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Form {
    constant: Rational,
    terms: BTreeMap<String, Rational>,
}

impl Form {
    pub fn zero() -> Form {
        Form::default()
    }

    pub fn from_parts(constant: Rational, terms: BTreeMap<String, Rational>) -> Form {
        Form { constant, terms }
    }

    pub fn constant(&self) -> &Rational {
        &self.constant
    }

    pub fn terms(&self) -> &BTreeMap<String, Rational> {
        &self.terms
    }

    pub fn coefficient(&self, atom: &str) -> Rational {
        self.terms.get(atom).cloned().unwrap_or_default()
    }

    pub fn is_zero(&self) -> bool {
        self.constant.is_zero() && self.terms.values().all(Rational::is_zero)
    }

    pub fn scale(&self, factor: &Rational) -> Form {
        let mut terms = BTreeMap::new();
        for (atom, coefficient) in &self.terms {
            let scaled = coefficient.mul(factor);
            if !scaled.is_zero() {
                terms.insert(atom.clone(), scaled);
            }
        }
        Form {
            constant: self.constant.mul(factor),
            terms,
        }
    }

    pub fn canonical_token(&self) -> String {
        let mut out = self.constant.canonical_token();
        for (atom, coefficient) in &self.terms {
            if coefficient.is_zero() {
                continue;
            }
            out.push(' ');
            out.push_str(atom);
            out.push('=');
            out.push_str(&coefficient.canonical_token());
        }
        out
    }
}

/// The sparse system `A^T lambda = e` over rationals.
///
/// `rows` are the shared columns of the facts/target (atoms plus an optional
/// constant column); `cols` are the facts (the unknowns `lambda_i`).
#[derive(Clone, Debug)]
pub struct MatrixSystem {
    pub rows: usize,
    pub cols: usize,
    pub row_entries: Vec<BTreeMap<usize, Rational>>,
    pub rhs: Vec<Rational>,
}

impl MatrixSystem {
    pub fn nnz(&self) -> u64 {
        self.row_entries
            .iter()
            .map(|row| row.values().filter(|v| !v.is_zero()).count() as u64)
            .sum()
    }
}

/// Parsed input system with its canonical forms retained for output
/// serialization and independent verification.
#[derive(Clone, Debug)]
pub struct System {
    pub target: Form,
    pub facts: Vec<Form>,
    /// Atom names in canonical ascending order.
    pub atoms: Vec<String>,
    pub include_constant: bool,
    pub matrix: MatrixSystem,
}

impl System {
    pub fn columns(&self) -> usize {
        self.atoms.len() + usize::from(self.include_constant)
    }

    pub fn from_parts(
        target: Form,
        facts: Vec<Form>,
        declared_dims: Option<(usize, usize)>,
    ) -> Result<System, Refusal> {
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
        let index: BTreeMap<&str, usize> = atoms
            .iter()
            .enumerate()
            .map(|(i, atom)| (atom.as_str(), i))
            .collect();
        let const_index = if include_constant {
            Some(atoms.len())
        } else {
            None
        };
        let form_to_vec = |form: &Form| -> Vec<Rational> {
            let mut row = vec![Rational::zero(); columns];
            for (atom, coeff) in &form.terms {
                if coeff.is_zero() {
                    continue;
                }
                if let Some(&col) = index.get(atom.as_str()) {
                    row[col] = coeff.clone();
                }
            }
            if let Some(col) = const_index {
                row[col] = form.constant.clone();
            }
            row
        };
        let target_vec = form_to_vec(&target);
        let fact_vecs: Vec<Vec<Rational>> = facts.iter().map(form_to_vec).collect();
        // A^T lambda = e: rows are shared columns, unknowns are facts.
        let mut row_entries = vec![BTreeMap::new(); columns];
        for (fact_index, fact_vec) in fact_vecs.iter().enumerate() {
            for (col, value) in fact_vec.iter().enumerate() {
                if !value.is_zero() {
                    row_entries[col].insert(fact_index, value.clone());
                }
            }
        }
        let rhs = target_vec;
        let matrix = MatrixSystem {
            rows: columns,
            cols: facts.len(),
            row_entries,
            rhs,
        };
        Ok(System {
            target,
            facts,
            atoms,
            include_constant,
            matrix,
        })
    }

    pub fn to_matrix_system(&self, target: &Form, facts: &[Form]) -> Result<MatrixSystem, Refusal> {
        let rebuilt = System::from_parts(target.clone(), facts.to_vec(), None)?;
        Ok(rebuilt.matrix)
    }
}

// ---------------------------------------------------------------------------
// Refusals, limits and statistics
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, PartialEq, Eq)]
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
    NonCanonical {
        detail: String,
    },
    DigestMismatch {
        declared: String,
        computed: String,
    },
    DimensionMismatch {
        expected_rows: usize,
        expected_cols: usize,
        actual_rows: usize,
        actual_cols: usize,
        detail: String,
    },
    Inconsistent {
        detail: String,
    },
    NonIntegral {
        denominator: ExactInt,
    },
    Exhausted {
        stage: String,
        detail: String,
    },
    VerificationFailed {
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
            Refusal::NonCanonical { .. } => "non_canonical",
            Refusal::DigestMismatch { .. } => "digest_mismatch",
            Refusal::DimensionMismatch { .. } => "dimension_mismatch",
            Refusal::Inconsistent { .. } => "inconsistent",
            Refusal::NonIntegral { .. } => "nonintegral",
            Refusal::Exhausted { .. } => "exhausted",
            Refusal::VerificationFailed { .. } => "verification_failed",
            Refusal::Io { .. } => "io_error",
        }
    }
}

impl fmt::Display for Refusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Refusal::UnsupportedHeader { found } => {
                write!(
                    f,
                    "unsupported_header: expected {SYSTEM_HEADER}/{CERT_HEADER}, found {found:?}"
                )
            }
            Refusal::UnsupportedClaim { found } => {
                write!(f, "unsupported_claim: found {found:?}")
            }
            Refusal::Malformed { line, detail } => write!(f, "malformed: line {line}: {detail}"),
            Refusal::NonCanonical { detail } => write!(f, "non_canonical: {detail}"),
            Refusal::DigestMismatch { declared, computed } => {
                write!(
                    f,
                    "digest_mismatch: declared {declared}, computed {computed}"
                )
            }
            Refusal::DimensionMismatch {
                expected_rows,
                expected_cols,
                actual_rows,
                actual_cols,
                detail,
            } => write!(
                f,
                "dimension_mismatch: expected {}x{} actual {}x{}: {}",
                expected_rows, expected_cols, actual_rows, actual_cols, detail
            ),
            Refusal::Inconsistent { detail } => write!(f, "inconsistent: {detail}"),
            Refusal::NonIntegral { denominator } => {
                write!(f, "nonintegral: solution denominator D={denominator}")
            }
            Refusal::Exhausted { stage, detail } => {
                write!(f, "exhausted: stage={stage}: {detail}")
            }
            Refusal::VerificationFailed { detail } => {
                write!(f, "verification_failed: {detail}")
            }
            Refusal::Io { detail } => write!(f, "io_error: {detail}"),
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Limits {
    pub max_eliminations: u64,
    pub max_fill_in: u64,
    pub max_primes: usize,
}

impl Default for Limits {
    fn default() -> Limits {
        Limits {
            max_eliminations: 5_000_000,
            max_fill_in: 5_000_000,
            max_primes: 64,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Algorithm {
    Auto,
    Markowitz,
    Bareiss,
    Modular,
    Dense,
}

impl Algorithm {
    pub fn parse(token: &str) -> Option<Algorithm> {
        match token {
            "auto" => Some(Algorithm::Auto),
            "markowitz" => Some(Algorithm::Markowitz),
            "bareiss" => Some(Algorithm::Bareiss),
            "modular" => Some(Algorithm::Modular),
            "dense" => Some(Algorithm::Dense),
            _ => None,
        }
    }

    pub fn names() -> &'static [&'static str] {
        &["auto", "markowitz", "bareiss", "modular", "dense"]
    }
}

#[derive(Clone, Debug, Default)]
pub struct SolveStats {
    pub solver: String,
    pub fallback_used: bool,
    pub blocks: usize,
    pub rows: usize,
    pub cols: usize,
    pub nnz_initial: u64,
    pub eliminations: u64,
    pub fill_ins: u64,
    pub pivots: u64,
    pub primes_used: usize,
    pub reconstruction_attempts: u64,
    pub exact_verification_passes: u64,
    pub markowitz_estimate: u64,
}

#[derive(Clone, Debug)]
pub struct ScaledSolution {
    pub scale: ExactInt,
    pub coeffs: Vec<ExactInt>,
    pub residual_rows: usize,
    pub nonzero_coeffs: usize,
    pub rational_lambda: Vec<Rational>,
}

struct Work {
    eliminations: u64,
    fill_ins: u64,
    pivots: u64,
    limits: Limits,
}

impl Work {
    fn new(limits: Limits) -> Work {
        Work {
            eliminations: 0,
            fill_ins: 0,
            pivots: 0,
            limits,
        }
    }

    fn charge_elim(&mut self, count: u64, stage: &str) -> Result<(), Refusal> {
        let observed = self.eliminations.saturating_add(count);
        if observed > self.limits.max_eliminations {
            return Err(Refusal::Exhausted {
                stage: stage.to_string(),
                detail: format!(
                    "eliminations {} exceed limit {}",
                    observed, self.limits.max_eliminations
                ),
            });
        }
        self.eliminations = observed;
        Ok(())
    }

    fn charge_fill(&mut self, stage: &str) -> Result<(), Refusal> {
        let observed = self.fill_ins.saturating_add(1);
        if observed > self.limits.max_fill_in {
            return Err(Refusal::Exhausted {
                stage: stage.to_string(),
                detail: format!(
                    "fill-in {} exceeds limit {}",
                    observed, self.limits.max_fill_in
                ),
            });
        }
        self.fill_ins = observed;
        Ok(())
    }
}

// ---------------------------------------------------------------------------
// Strict parsers / canonical serialization / SHA-256
// ---------------------------------------------------------------------------

fn add_term(map: &mut BTreeMap<String, Rational>, atom: &str, value: Rational) {
    if value.is_zero() {
        return;
    }
    let updated = match map.get(atom) {
        Some(existing) => existing.add(&value),
        None => value,
    };
    if updated.is_zero() {
        map.remove(atom);
    } else {
        map.insert(atom.to_string(), updated);
    }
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

fn parse_signed_decimal(token: &str, allow_negative: bool) -> Result<ExactInt, String> {
    let (negative, digits) = if let Some(rest) = token.strip_prefix('-') {
        if !allow_negative {
            return Err(format!("signed value not allowed: {token:?}"));
        }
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
    // Dimensions are small; convert through decimal length safely.
    let text = value.to_string();
    text.parse::<usize>()
        .map_err(|_| format!("{label} out of range: {text}"))
}

fn parse_rational(token: &str) -> Result<Rational, String> {
    let mut parts = token.split('/');
    let num_token = parts.next().ok_or_else(|| "empty rational".to_string())?;
    let den_token = parts
        .next()
        .ok_or_else(|| format!("rational must be num/den: {token:?}"))?;
    if parts.next().is_some() {
        return Err(format!("rational has extra '/': {token:?}"));
    }
    let num = parse_signed_decimal(num_token, true)?;
    let den = parse_positive_decimal(den_token, "denominator")?;
    let rational = Rational::new(num, den).ok_or_else(|| format!("invalid rational {token:?}"))?;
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

/// Parse the canonical input system grammar.
pub fn parse_system(text: &str) -> Result<System, Refusal> {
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
        let index = offset;
        let prefix = format!("fact=f{index} ");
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
    System::from_parts(target, facts, Some((declared_rows, declared_cols)))
}

#[derive(Clone, Debug)]
pub struct ParsedCertificate {
    pub scale: ExactInt,
    pub target: Form,
    pub facts: Vec<Form>,
    pub coeffs: Vec<ExactInt>,
    pub digest: String,
    pub payload_bytes: usize,
}

fn canonical_payload(
    scale: &ExactInt,
    target: &Form,
    facts: &[Form],
    coeffs: &[ExactInt],
) -> String {
    let mut out = String::new();
    out.push_str(CERT_HEADER);
    out.push('\n');
    out.push_str(CERT_CLAIM);
    out.push('\n');
    out.push_str(&format!("scale={scale}\n"));
    out.push_str(&format!("target {}\n", target.canonical_token()));
    for (index, fact) in facts.iter().enumerate() {
        out.push_str(&format!("fact=f{index} {}\n", fact.canonical_token()));
    }
    for (index, coeff) in coeffs.iter().enumerate() {
        out.push_str(&format!("coeff=f{index} {coeff}\n"));
    }
    out
}

fn parse_digest_hex(hex: &str, line: usize) -> Result<(), Refusal> {
    if hex.len() != 64 || !hex.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f')) {
        return Err(Refusal::Malformed {
            line,
            detail: format!("digest must be 64 lowercase hex characters: {hex:?}"),
        });
    }
    Ok(())
}

/// Parse the canonical certificate grammar, checking digest and round-trip.
pub fn parse_certificate(text: &str) -> Result<ParsedCertificate, Refusal> {
    let lines = check_lf_document(text, 7)?;
    if lines[0] != CERT_HEADER {
        return Err(Refusal::UnsupportedHeader {
            found: lines[0].to_string(),
        });
    }
    if lines[1] != CERT_CLAIM {
        return Err(Refusal::UnsupportedClaim {
            found: lines[1].to_string(),
        });
    }
    let scale_token = lines[2]
        .strip_prefix("scale=")
        .ok_or_else(|| Refusal::Malformed {
            line: 3,
            detail: "expected scale=<positive decimal integer>".to_string(),
        })?;
    if lines[2].contains("  ") || scale_token.contains(' ') {
        return Err(Refusal::Malformed {
            line: 3,
            detail: "scale line has whitespace".to_string(),
        });
    }
    let scale = parse_positive_decimal(scale_token, "scale")
        .map_err(|detail| Refusal::Malformed { line: 3, detail })?;
    if !lines[3].starts_with("target ") {
        return Err(Refusal::Malformed {
            line: 4,
            detail: "expected target <form>".to_string(),
        });
    }
    let target = form_from_line(lines[3], "target ", 4)?;
    let digest_index = lines.len() - 1;
    let digest_line = lines[digest_index];
    let digest = digest_line
        .strip_prefix("digest=sha256:")
        .ok_or_else(|| Refusal::Malformed {
            line: digest_index + 1,
            detail: "expected digest=sha256:<64 lowercase hex>".to_string(),
        })?;
    parse_digest_hex(digest, digest_index + 1)?;
    let mut cursor = 4usize;
    let mut facts = Vec::new();
    while cursor < digest_index {
        let prefix = format!("fact=f{} ", facts.len());
        if lines[cursor].starts_with("fact=") {
            if !lines[cursor].starts_with(&prefix) {
                return Err(Refusal::Malformed {
                    line: cursor + 1,
                    detail: format!("expected fact id in sequence, wanted {prefix:?}"),
                });
            }
            facts.push(form_from_line(lines[cursor], &prefix, cursor + 1)?);
            cursor += 1;
        } else {
            break;
        }
    }
    if facts.is_empty() {
        return Err(Refusal::Malformed {
            line: 5,
            detail: "certificate has no fact lines".to_string(),
        });
    }
    let mut coeffs = Vec::new();
    while cursor < digest_index {
        let prefix = format!("coeff=f{} ", coeffs.len());
        if !lines[cursor].starts_with(&prefix) {
            return Err(Refusal::Malformed {
                line: cursor + 1,
                detail: format!("expected coefficient line {prefix:?} or digest"),
            });
        }
        let token = lines[cursor][prefix.len()..].to_string();
        if token.contains(' ') || token.is_empty() {
            return Err(Refusal::Malformed {
                line: cursor + 1,
                detail: "coefficient token has whitespace".to_string(),
            });
        }
        let value = parse_signed_decimal(&token, true).map_err(|detail| Refusal::Malformed {
            line: cursor + 1,
            detail,
        })?;
        coeffs.push(value);
        cursor += 1;
    }
    if coeffs.len() != facts.len() {
        return Err(Refusal::DimensionMismatch {
            expected_rows: facts.len(),
            expected_cols: 1,
            actual_rows: coeffs.len(),
            actual_cols: 1,
            detail: format!(
                "certificate has {} facts but {} coefficient lines",
                facts.len(),
                coeffs.len()
            ),
        });
    }
    let payload = &text[..text.len() - (digest_line.len() + 1)];
    let computed = sha256_hex(payload.as_bytes());
    if computed != digest {
        return Err(Refusal::DigestMismatch {
            declared: digest.to_string(),
            computed,
        });
    }
    let canonical = canonical_payload(&scale, &target, &facts, &coeffs);
    if canonical != payload {
        return Err(Refusal::NonCanonical {
            detail: "parsed certificate fields do not round-trip canonically".to_string(),
        });
    }
    Ok(ParsedCertificate {
        scale,
        target,
        facts,
        coeffs,
        digest: digest.to_string(),
        payload_bytes: payload.as_bytes().len(),
    })
}

pub fn certificate_text(
    target: &Form,
    facts: &[Form],
    scale: &ExactInt,
    coeffs: &[ExactInt],
) -> String {
    let payload = canonical_payload(scale, target, facts, coeffs);
    let digest = sha256_hex(payload.as_bytes());
    format!("{payload}digest=sha256:{digest}\n")
}

/// SHA-256 of `data` as lowercase hex (self-contained; no external crate).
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
    let mut state: [u32; 8] = [
        0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab,
        0x5be0cd19,
    ];
    let bit_len = (data.len() as u64).wrapping_mul(8);
    let mut padded = data.to_vec();
    padded.push(0x80);
    while padded.len() % 64 != 56 {
        padded.push(0);
    }
    padded.extend_from_slice(&bit_len.to_be_bytes());
    for chunk in padded.chunks_exact(64) {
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
        let mut a = state[0];
        let mut b = state[1];
        let mut c = state[2];
        let mut d = state[3];
        let mut e = state[4];
        let mut f = state[5];
        let mut g = state[6];
        let mut h = state[7];
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let temp1 = h
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(K[i])
                .wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let temp2 = s0.wrapping_add(maj);
            h = g;
            g = f;
            f = e;
            e = d.wrapping_add(temp1);
            d = c;
            c = b;
            b = a;
            a = temp1.wrapping_add(temp2);
        }
        state[0] = state[0].wrapping_add(a);
        state[1] = state[1].wrapping_add(b);
        state[2] = state[2].wrapping_add(c);
        state[3] = state[3].wrapping_add(d);
        state[4] = state[4].wrapping_add(e);
        state[5] = state[5].wrapping_add(f);
        state[6] = state[6].wrapping_add(g);
        state[7] = state[7].wrapping_add(h);
    }
    let mut out = String::with_capacity(64);
    for word in state {
        for byte in word.to_be_bytes() {
            out.push_str(&format!("{byte:02x}"));
        }
    }
    out
}

// ---------------------------------------------------------------------------
// Exact final verification (independent of every solver path)
// ---------------------------------------------------------------------------

/// Verify the scaled identity `scale * target = sum_i coeff_i * fact_i`
/// directly from the original forms over QQ.  This is the sole acceptance
/// predicate; solver-internal assumptions or modular residues never bypass it.
pub fn verify_forms_identity(
    target: &Form,
    facts: &[Form],
    scale: &ExactInt,
    coeffs: &[ExactInt],
) -> Result<usize, Refusal> {
    if scale.sign() <= 0 {
        return Err(Refusal::Malformed {
            line: 0,
            detail: "scale must be a positive integer".to_string(),
        });
    }
    if coeffs.len() != facts.len() {
        return Err(Refusal::DimensionMismatch {
            expected_rows: facts.len(),
            expected_cols: 1,
            actual_rows: coeffs.len(),
            actual_cols: 1,
            detail: "coefficient count differs from fact count".to_string(),
        });
    }
    let scale_rat = Rational::from_exact_int(scale.clone());
    let lhs = target.scale(&scale_rat);
    let mut rhs = Form::zero();
    for (coeff, fact) in coeffs.iter().zip(facts.iter()) {
        if coeff.is_zero() {
            continue;
        }
        let scaled = fact.scale(&Rational::from_exact_int(coeff.clone()));
        rhs = add_forms(&rhs, &scaled);
    }
    let mut atoms: BTreeSet<&str> = BTreeSet::new();
    for atom in lhs.terms.keys() {
        atoms.insert(atom.as_str());
    }
    for atom in rhs.terms.keys() {
        atoms.insert(atom.as_str());
    }
    if lhs.constant != rhs.constant {
        return Err(Refusal::VerificationFailed {
            detail: format!(
                "constant mismatch: lhs={} rhs={}",
                lhs.constant.canonical_token(),
                rhs.constant.canonical_token()
            ),
        });
    }
    for atom in atoms {
        let l = lhs.coefficient(atom);
        let r = rhs.coefficient(atom);
        if l != r {
            return Err(Refusal::VerificationFailed {
                detail: format!(
                    "term {atom}: lhs={} rhs={}",
                    l.canonical_token(),
                    r.canonical_token()
                ),
            });
        }
    }
    Ok(facts.len() + lhs.terms.len() + rhs.terms.len() + 1)
}

fn add_forms(a: &Form, b: &Form) -> Form {
    let mut terms = a.terms.clone();
    for (atom, coeff) in &b.terms {
        add_term(&mut terms, atom, coeff.clone());
    }
    Form {
        constant: a.constant.add(&b.constant),
        terms,
    }
}

/// Verify `scale * e - A^T * coeffs == 0` row by row over QQ from the sparse
/// matrix.  Returns the number of residual rows checked.
pub fn verify_matrix_residual(
    matrix: &MatrixSystem,
    scale: &ExactInt,
    coeffs: &[ExactInt],
) -> Result<usize, Refusal> {
    if matrix.rows != matrix.row_entries.len() || matrix.rhs.len() != matrix.rows {
        return Err(Refusal::DimensionMismatch {
            expected_rows: matrix.rows,
            expected_cols: matrix.cols,
            actual_rows: matrix.row_entries.len(),
            actual_cols: matrix.rhs.len(),
            detail: "matrix row and rhs dimensions disagree".to_string(),
        });
    }
    if coeffs.len() != matrix.cols {
        return Err(Refusal::DimensionMismatch {
            expected_rows: matrix.rows,
            expected_cols: matrix.cols,
            actual_rows: coeffs.len(),
            actual_cols: coeffs.len(),
            detail: "coefficient vector dimension differs from matrix columns".to_string(),
        });
    }
    if scale.sign() <= 0 {
        return Err(Refusal::Malformed {
            line: 0,
            detail: "scale must be a positive integer".to_string(),
        });
    }
    let scale_rat = Rational::from_exact_int(scale.clone());
    for row in 0..matrix.rows {
        let mut residual = scale_rat.mul(&matrix.rhs[row]);
        for (&col, value) in &matrix.row_entries[row] {
            if value.is_zero() || coeffs[col].is_zero() {
                continue;
            }
            let term = value.mul(&Rational::from_exact_int(coeffs[col].clone()));
            residual = residual.sub(&term);
        }
        if !residual.is_zero() {
            return Err(Refusal::VerificationFailed {
                detail: format!(
                    "residual row {row} is nonzero: {}",
                    residual.canonical_token()
                ),
            });
        }
    }
    Ok(matrix.rows)
}

fn lcm_int(a: &ExactInt, b: &ExactInt) -> ExactInt {
    if a.is_zero() || b.is_zero() {
        return ExactInt::zero();
    }
    let gcd = a.gcd(b);
    let reduced = a.div_exact(&gcd).expect("gcd divides");
    reduced.abs().mul(&b.abs())
}

fn lcm_denominators(values: impl Iterator<Item = Rational>) -> ExactInt {
    let mut lcm = ExactInt::one();
    for value in values {
        if !value.is_zero() {
            lcm = lcm_int(&lcm, value.denominator());
        }
    }
    lcm
}

/// Scale a rational lambda to the integer certificate and verify it exactly.
pub fn rational_to_scaled(
    matrix: &MatrixSystem,
    lambda: &[Rational],
) -> Result<ScaledSolution, Refusal> {
    if lambda.len() != matrix.cols {
        return Err(Refusal::DimensionMismatch {
            expected_rows: matrix.rows,
            expected_cols: matrix.cols,
            actual_rows: lambda.len(),
            actual_cols: lambda.len(),
            detail: "lambda dimension differs from matrix columns".to_string(),
        });
    }
    let scale = lcm_denominators(lambda.iter().cloned());
    let mut coeffs = Vec::with_capacity(lambda.len());
    for value in lambda {
        let coeff = value
            .to_scaled_integer(&scale)
            .ok_or_else(|| Refusal::VerificationFailed {
                detail: "denominator does not divide the common scale".to_string(),
            })?;
        coeffs.push(coeff);
    }
    verify_matrix_residual(matrix, &scale, &coeffs)?;
    let nonzero_coeffs = coeffs.iter().filter(|v| !v.is_zero()).count();
    Ok(ScaledSolution {
        scale,
        coeffs,
        residual_rows: matrix.rows,
        nonzero_coeffs,
        rational_lambda: lambda.to_vec(),
    })
}

fn candidate_is_exact(matrix: &MatrixSystem, lambda: &[Rational]) -> bool {
    rational_to_scaled(matrix, lambda).is_ok()
}

// ---------------------------------------------------------------------------
// Markowitz sparse rational elimination
// ---------------------------------------------------------------------------

fn markowitz_pivot_choice(
    rows: &[BTreeMap<usize, Rational>],
    active_row_start: usize,
    active_col: &[bool],
) -> Option<(usize, usize)> {
    let nrows = rows.len();
    let ncols = active_col.len();
    let mut row_nnz = vec![0usize; nrows];
    let mut col_nnz = vec![0usize; ncols];
    for r in active_row_start..nrows {
        let mut count = 0usize;
        for (&c, v) in &rows[r] {
            if active_col[c] && !v.is_zero() {
                count += 1;
                col_nnz[c] += 1;
            }
        }
        row_nnz[r] = count;
    }
    let mut best: Option<(usize, usize, usize, usize, usize)> = None;
    for r in active_row_start..nrows {
        if row_nnz[r] == 0 {
            continue;
        }
        for (&c, v) in &rows[r] {
            if !active_col[c] || v.is_zero() {
                continue;
            }
            let product = (row_nnz[r] - 1).saturating_mul(col_nnz[c] - 1);
            let key = (product, row_nnz[r] + col_nnz[c], r, c);
            let replace = match best {
                None => true,
                Some((bp, bs, br, bc, _)) => key < (bp, bs, br, bc),
            };
            if replace {
                best = Some((key.0, key.1, key.2, key.3, c));
            }
        }
    }
    best.map(|(_, _, r, c, _)| (r, c))
}

/// Sparse exact rational forward elimination with Markowitz pivot selection.
/// Returns `Ok(None)` for an inconsistent system.
fn solve_markowitz(
    matrix: &MatrixSystem,
    work: &mut Work,
) -> Result<Option<Vec<Rational>>, Refusal> {
    let rows_count = matrix.rows;
    let cols_count = matrix.cols;
    let mut rows: Vec<BTreeMap<usize, Rational>> = matrix.row_entries.clone();
    let mut rhs: Vec<Rational> = matrix.rhs.clone();
    let mut active_col = vec![true; cols_count];
    let mut pivot_cols: Vec<usize> = Vec::new();
    let mut rank = 0usize;
    while rank < rows_count && rank < cols_count {
        let Some((pr, pc)) = markowitz_pivot_choice(&rows, rank, &active_col) else {
            break;
        };
        rows.swap(rank, pr);
        rhs.swap(rank, pr);
        let pivot_value = rows[rank].get(&pc).cloned().expect("pivot is nonzero");
        active_col[pc] = false;
        let pivot_terms: Vec<(usize, Rational)> = rows[rank]
            .iter()
            .filter(|(c, v)| active_col[**c] && !v.is_zero())
            .map(|(&c, v)| (c, v.clone()))
            .collect();
        let pivot_rhs = rhs[rank].clone();
        for r in (rank + 1)..rows_count {
            let Some(factor_value) = rows[r].remove(&pc) else {
                continue;
            };
            if factor_value.is_zero() {
                continue;
            }
            let factor = factor_value
                .div(&pivot_value)
                .ok_or_else(|| Refusal::Exhausted {
                    stage: "markowitz".to_string(),
                    detail: "zero pivot during elimination".to_string(),
                })?;
            for (c, pv) in &pivot_terms {
                work.charge_elim(1, "markowitz")?;
                let term = factor.mul(pv);
                let existed = rows[r].contains_key(c);
                let previous = rows[r].get(c).cloned().unwrap_or_default();
                let updated = previous.sub(&term);
                if updated.is_zero() {
                    rows[r].remove(c);
                } else {
                    if !existed {
                        work.charge_fill("markowitz")?;
                    }
                    rows[r].insert(*c, updated);
                }
            }
            let rhs_term = factor.mul(&pivot_rhs);
            rhs[r] = rhs[r].sub(&rhs_term);
        }
        pivot_cols.push(pc);
        work.pivots += 1;
        rank += 1;
    }
    for r in rank..rows_count {
        let has_active = rows[r].iter().any(|(c, v)| active_col[*c] && !v.is_zero());
        if !has_active && !rhs[r].is_zero() {
            return Ok(None);
        }
    }
    let mut x = vec![Rational::zero(); cols_count];
    for idx in (0..pivot_cols.len()).rev() {
        let pc = pivot_cols[idx];
        let pivot_value =
            rows[idx]
                .get(&pc)
                .cloned()
                .ok_or_else(|| Refusal::VerificationFailed {
                    detail: format!("missing pivot at back substitution row {idx}"),
                })?;
        let mut total = rhs[idx].clone();
        for (&c, v) in &rows[idx] {
            if c == pc || v.is_zero() || x[c].is_zero() {
                continue;
            }
            total = total.sub(&v.mul(&x[c]));
        }
        x[pc] = total.div(&pivot_value).ok_or_else(|| Refusal::Exhausted {
            stage: "markowitz".to_string(),
            detail: "zero pivot during back substitution".to_string(),
        })?;
    }
    Ok(Some(x))
}

// ---------------------------------------------------------------------------
// Fraction-free Bareiss elimination on the denominator-cleared integer matrix
// ---------------------------------------------------------------------------

fn integerise_matrix(
    matrix: &MatrixSystem,
) -> Result<(Vec<BTreeMap<usize, ExactInt>>, Vec<ExactInt>), Refusal> {
    let mut rows = Vec::with_capacity(matrix.rows);
    let mut rhs = Vec::with_capacity(matrix.rows);
    for row in 0..matrix.rows {
        let mut lcm = ExactInt::one();
        if !matrix.rhs[row].is_zero() {
            lcm = lcm_int(&lcm, matrix.rhs[row].denominator());
        }
        for value in matrix.row_entries[row].values() {
            if !value.is_zero() {
                lcm = lcm_int(&lcm, value.denominator());
            }
        }
        let mut int_row = BTreeMap::new();
        for (&col, value) in &matrix.row_entries[row] {
            if value.is_zero() {
                continue;
            }
            let factor =
                lcm.div_exact(value.denominator())
                    .ok_or_else(|| Refusal::VerificationFailed {
                        detail: "row lcm is not divisible by denominator".to_string(),
                    })?;
            let int_value = value.numerator().mul(&factor);
            if !int_value.is_zero() {
                int_row.insert(col, int_value);
            }
        }
        let rhs_factor = if matrix.rhs[row].is_zero() {
            ExactInt::one()
        } else {
            lcm.div_exact(matrix.rhs[row].denominator())
                .ok_or_else(|| Refusal::VerificationFailed {
                    detail: "row lcm is not divisible by rhs denominator".to_string(),
                })?
        };
        let int_rhs = matrix.rhs[row].numerator().mul(&rhs_factor);
        rows.push(int_row);
        rhs.push(int_rhs);
    }
    Ok((rows, rhs))
}

fn bareiss_pivot_choice(
    rows: &[BTreeMap<usize, ExactInt>],
    active_row_start: usize,
    active_col: &[bool],
) -> Option<(usize, usize)> {
    let nrows = rows.len();
    let ncols = active_col.len();
    let mut row_nnz = vec![0usize; nrows];
    let mut col_nnz = vec![0usize; ncols];
    for r in active_row_start..nrows {
        let mut count = 0usize;
        for (&c, v) in &rows[r] {
            if active_col[c] && !v.is_zero() {
                count += 1;
                col_nnz[c] += 1;
            }
        }
        row_nnz[r] = count;
    }
    let mut best: Option<(usize, usize, usize, usize)> = None;
    for r in active_row_start..nrows {
        if row_nnz[r] == 0 {
            continue;
        }
        for (&c, v) in &rows[r] {
            if !active_col[c] || v.is_zero() {
                continue;
            }
            let product = (row_nnz[r] - 1).saturating_mul(col_nnz[c] - 1);
            let key = (product, row_nnz[r] + col_nnz[c], r, c);
            let replace = match best {
                None => true,
                Some(previous) => key < previous,
            };
            if replace {
                best = Some(key);
            }
        }
    }
    best.map(|(_, _, r, c)| (r, c))
}

fn solve_bareiss(matrix: &MatrixSystem, work: &mut Work) -> Result<Option<Vec<Rational>>, Refusal> {
    let (mut rows, mut rhs) = integerise_matrix(matrix)?;
    let rows_count = matrix.rows;
    let cols_count = matrix.cols;
    let mut active_col = vec![true; cols_count];
    let mut pivot_cols: Vec<usize> = Vec::new();
    let mut prev_pivot = ExactInt::one();
    let mut rank = 0usize;
    while rank < rows_count && rank < cols_count {
        let Some((pr, pc)) = bareiss_pivot_choice(&rows, rank, &active_col) else {
            break;
        };
        rows.swap(rank, pr);
        rhs.swap(rank, pr);
        let pivot_value = rows[rank].get(&pc).cloned().expect("pivot is nonzero");
        active_col[pc] = false;
        let pivot_terms: Vec<(usize, ExactInt)> = rows[rank]
            .iter()
            .filter(|(c, v)| active_col[**c] && !v.is_zero())
            .map(|(&c, v)| (c, v.clone()))
            .collect();
        let pivot_rhs = rhs[rank].clone();
        for r in (rank + 1)..rows_count {
            let a_ic = rows[r].remove(&pc).unwrap_or_else(ExactInt::zero);
            let mut cols_to_update: BTreeSet<usize> = rows[r]
                .iter()
                .filter(|(c, v)| active_col[**c] && !v.is_zero())
                .map(|(&c, _)| c)
                .collect();
            if !a_ic.is_zero() {
                for (c, _) in &pivot_terms {
                    cols_to_update.insert(*c);
                }
            }
            for c in cols_to_update {
                let existed = rows[r].contains_key(&c);
                let row_value = rows[r].remove(&c).unwrap_or_else(ExactInt::zero);
                let pivot_c = pivot_terms
                    .iter()
                    .find(|(col, _)| *col == c)
                    .map(|(_, v)| v.clone())
                    .unwrap_or_else(ExactInt::zero);
                work.charge_elim(1, "bareiss")?;
                let numerator = pivot_value.mul(&row_value).sub(&a_ic.mul(&pivot_c));
                let updated =
                    numerator
                        .div_exact(&prev_pivot)
                        .ok_or_else(|| Refusal::Exhausted {
                            stage: "bareiss".to_string(),
                            detail: format!(
                                "non-exact division by previous pivot at row {r} col {c}"
                            ),
                        })?;
                if updated.is_zero() {
                    // omitted
                } else {
                    if !existed {
                        work.charge_fill("bareiss")?;
                    }
                    rows[r].insert(c, updated);
                }
            }
            let rhs_numerator = pivot_value.mul(&rhs[r]).sub(&a_ic.mul(&pivot_rhs));
            rhs[r] = rhs_numerator
                .div_exact(&prev_pivot)
                .ok_or_else(|| Refusal::Exhausted {
                    stage: "bareiss".to_string(),
                    detail: format!("non-exact rhs division at row {r}"),
                })?;
        }
        prev_pivot = pivot_value;
        pivot_cols.push(pc);
        work.pivots += 1;
        rank += 1;
    }
    for r in rank..rows_count {
        let has_active = rows[r].iter().any(|(c, v)| active_col[*c] && !v.is_zero());
        if !has_active && !rhs[r].is_zero() {
            return Ok(None);
        }
    }
    let mut x = vec![Rational::zero(); cols_count];
    for idx in (0..pivot_cols.len()).rev() {
        let pc = pivot_cols[idx];
        let pivot_value =
            rows[idx]
                .get(&pc)
                .cloned()
                .ok_or_else(|| Refusal::VerificationFailed {
                    detail: format!("missing Bareiss pivot at row {idx}"),
                })?;
        let mut total = Rational::from_exact_int(rhs[idx].clone());
        for (&c, v) in &rows[idx] {
            if c == pc || v.is_zero() || x[c].is_zero() {
                continue;
            }
            let coeff = Rational::from_exact_int(v.clone());
            total = total.sub(&coeff.mul(&x[c]));
        }
        let pivot_rat = Rational::from_exact_int(pivot_value);
        x[pc] = total.div(&pivot_rat).ok_or_else(|| Refusal::Exhausted {
            stage: "bareiss".to_string(),
            detail: "zero pivot in Bareiss back substitution".to_string(),
        })?;
    }
    Ok(Some(x))
}

// ---------------------------------------------------------------------------
// Modular elimination, CRT and rational reconstruction
// ---------------------------------------------------------------------------

const PRIME_COUNT: usize = 64;
const PRIMES_61: [u64; PRIME_COUNT] = [
    2305843009213693951,
    2305843009213693921,
    2305843009213693907,
    2305843009213693723,
    2305843009213693693,
    2305843009213693669,
    2305843009213693613,
    2305843009213693561,
    2305843009213693549,
    2305843009213693487,
    2305843009213693421,
    2305843009213693373,
    2305843009213693277,
    2305843009213693193,
    2305843009213693153,
    2305843009213693133,
    2305843009213693123,
    2305843009213693109,
    2305843009213693093,
    2305843009213693013,
    2305843009213692967,
    2305843009213692937,
    2305843009213692799,
    2305843009213692757,
    2305843009213692737,
    2305843009213692671,
    2305843009213692653,
    2305843009213692601,
    2305843009213692581,
    2305843009213692527,
    2305843009213692463,
    2305843009213692427,
    2305843009213692419,
    2305843009213692409,
    2305843009213692343,
    2305843009213692331,
    2305843009213692283,
    2305843009213692211,
    2305843009213692199,
    2305843009213692139,
    2305843009213692107,
    2305843009213692103,
    2305843009213692097,
    2305843009213692089,
    2305843009213692083,
    2305843009213692043,
    2305843009213692031,
    2305843009213692029,
    2305843009213692007,
    2305843009213691993,
    2305843009213691929,
    2305843009213691869,
    2305843009213691837,
    2305843009213691819,
    2305843009213691767,
    2305843009213691581,
    2305843009213691579,
    2305843009213691569,
    2305843009213691567,
    2305843009213691551,
    2305843009213691413,
    2305843009213691401,
    2305843009213691357,
    2305843009213691347,
];

fn mod_add(a: u64, b: u64, p: u64) -> u64 {
    let sum = a + b;
    if sum >= p {
        sum - p
    } else {
        sum
    }
}

fn mod_sub(a: u64, b: u64, p: u64) -> u64 {
    if a >= b {
        a - b
    } else {
        a + p - b
    }
}

fn mod_mul(a: u64, b: u64, p: u64) -> u64 {
    ((a as u128 * b as u128) % p as u128) as u64
}

fn mod_pow(mut base: u64, mut exp: u64, p: u64) -> u64 {
    let mut out = 1u64;
    base %= p;
    while exp > 0 {
        if exp & 1 == 1 {
            out = mod_mul(out, base, p);
        }
        base = mod_mul(base, base, p);
        exp >>= 1;
    }
    out
}

fn mod_inv(a: u64, p: u64) -> Option<u64> {
    if a == 0 {
        return None;
    }
    Some(mod_pow(a, p - 2, p))
}

fn exact_mod_u64(value: &ExactInt, p: u64) -> u64 {
    if value.is_zero() {
        return 0;
    }
    let text = value.to_string();
    let bytes = text.as_bytes();
    let start = if bytes.first() == Some(&b'-') { 1 } else { 0 };
    let mut acc = 0u64;
    for &byte in &bytes[start..] {
        let digit = (byte - b'0') as u64;
        acc = ((acc as u128 * 10 + digit as u128) % p as u128) as u64;
    }
    if value.is_negative() && acc != 0 {
        p - acc
    } else {
        acc
    }
}

fn rational_mod_p(value: &Rational, p: u64) -> Result<u64, ()> {
    let num = exact_mod_u64(value.numerator(), p);
    let den = exact_mod_u64(value.denominator(), p);
    if den == 0 {
        return Err(());
    }
    if den == 1 {
        return Ok(num);
    }
    let inv = mod_inv(den, p).ok_or(())?;
    Ok(mod_mul(num, inv, p))
}

pub enum PrimeSolve {
    Solved(Vec<u64>),
    RankDeficient,
    Inconsistent,
    BadPrime,
}

fn modular_solve_prime(
    matrix: &MatrixSystem,
    p: u64,
    work: &mut Work,
) -> Result<PrimeSolve, Refusal> {
    let rows_count = matrix.rows;
    let cols_count = matrix.cols;
    let mut rows: Vec<BTreeMap<usize, u64>> = Vec::with_capacity(rows_count);
    let mut rhs: Vec<u64> = Vec::with_capacity(rows_count);
    for r in 0..rows_count {
        let mut row = BTreeMap::new();
        for (&c, value) in &matrix.row_entries[r] {
            let residue = match rational_mod_p(value, p) {
                Ok(value) => value,
                Err(()) => return Ok(PrimeSolve::BadPrime),
            };
            if residue != 0 {
                row.insert(c, residue);
            }
        }
        let rhs_residue = match rational_mod_p(&matrix.rhs[r], p) {
            Ok(value) => value,
            Err(()) => return Ok(PrimeSolve::BadPrime),
        };
        rows.push(row);
        rhs.push(rhs_residue);
    }
    let mut active_col = vec![true; cols_count];
    let mut pivot_cols: Vec<usize> = Vec::new();
    let mut rank = 0usize;
    while rank < rows_count && rank < cols_count {
        // Markowitz choice on modular rows.
        let mut row_nnz = vec![0usize; rows_count];
        let mut col_nnz = vec![0usize; cols_count];
        for r in rank..rows_count {
            let mut count = 0usize;
            for (&c, &v) in &rows[r] {
                if active_col[c] && v != 0 {
                    count += 1;
                    col_nnz[c] += 1;
                }
            }
            row_nnz[r] = count;
        }
        let mut best: Option<(usize, usize, usize, usize)> = None;
        for r in rank..rows_count {
            if row_nnz[r] == 0 {
                continue;
            }
            for (&c, &v) in &rows[r] {
                if !active_col[c] || v == 0 {
                    continue;
                }
                let product = (row_nnz[r] - 1).saturating_mul(col_nnz[c] - 1);
                let key = (product, row_nnz[r] + col_nnz[c], r, c);
                let replace = match best {
                    None => true,
                    Some(previous) => key < previous,
                };
                if replace {
                    best = Some(key);
                }
            }
        }
        let Some((pr, pc)) = best.map(|(_, _, r, c)| (r, c)) else {
            break;
        };
        rows.swap(rank, pr);
        rhs.swap(rank, pr);
        let pivot_value = *rows[rank].get(&pc).expect("pivot is nonzero");
        let Some(inv_pivot) = mod_inv(pivot_value, p) else {
            return Ok(PrimeSolve::BadPrime);
        };
        active_col[pc] = false;
        let pivot_terms: Vec<(usize, u64)> = rows[rank]
            .iter()
            .filter(|(c, v)| active_col[**c] && **v != 0)
            .map(|(&c, &v)| (c, v))
            .collect();
        let pivot_rhs = rhs[rank];
        for r in (rank + 1)..rows_count {
            let Some(entry) = rows[r].remove(&pc) else {
                continue;
            };
            if entry == 0 {
                continue;
            }
            let factor = mod_mul(entry, inv_pivot, p);
            for &(c, pv) in &pivot_terms {
                work.charge_elim(1, "modular")?;
                let term = mod_mul(factor, pv, p);
                let existed = rows[r].contains_key(&c);
                let previous = rows[r].get(&c).copied().unwrap_or(0);
                let updated = mod_sub(previous, term, p);
                if updated == 0 {
                    rows[r].remove(&c);
                } else {
                    if !existed {
                        work.charge_fill("modular")?;
                    }
                    rows[r].insert(c, updated);
                }
            }
            rhs[r] = mod_sub(rhs[r], mod_mul(factor, pivot_rhs, p), p);
        }
        pivot_cols.push(pc);
        work.pivots += 1;
        rank += 1;
    }
    for r in rank..rows_count {
        let has_active = rows[r].iter().any(|(c, &v)| active_col[*c] && v != 0);
        if !has_active && rhs[r] != 0 {
            return Ok(PrimeSolve::Inconsistent);
        }
    }
    if rank < cols_count {
        return Ok(PrimeSolve::RankDeficient);
    }
    let mut x = vec![0u64; cols_count];
    for idx in (0..pivot_cols.len()).rev() {
        let pc = pivot_cols[idx];
        let pivot_value = *rows[idx]
            .get(&pc)
            .ok_or_else(|| Refusal::VerificationFailed {
                detail: format!("missing modular pivot at row {idx}"),
            })?;
        let Some(inv) = mod_inv(pivot_value, p) else {
            return Ok(PrimeSolve::BadPrime);
        };
        let mut total = rhs[idx];
        for (&c, &v) in &rows[idx] {
            if c == pc || v == 0 || x[c] == 0 {
                continue;
            }
            total = mod_sub(total, mod_mul(v, x[c], p), p);
        }
        x[pc] = mod_mul(total, inv, p);
    }
    Ok(PrimeSolve::Solved(x))
}

fn isqrt_floor(n: &ExactInt) -> ExactInt {
    if n.sign() <= 0 {
        return ExactInt::zero();
    }
    let one = ExactInt::one();
    let two = ExactInt::from_i64(2);
    // Find a power of two strictly above sqrt(n).
    let mut x = one.clone();
    while x.mul(&x) <= *n {
        x = x.add(&x);
    }
    // Newton iteration from above.
    loop {
        let quotient = n.div_floor(&x).expect("positive divisor");
        let sum = x.add(&quotient);
        let y = sum.div_floor(&two).expect("positive divisor");
        if y >= x {
            break;
        }
        x = y;
    }
    while x.mul(&x) > *n {
        x = x.sub(&one);
    }
    while x.add(&one).mul(&x.add(&one)) <= *n {
        x = x.add(&one);
    }
    x
}

fn rational_reconstruct(x: &ExactInt, modulus: &ExactInt, bound: &ExactInt) -> Option<Rational> {
    if x.is_zero() {
        return Some(Rational::zero());
    }
    let mut r0 = modulus.clone();
    let mut r1 = x.clone();
    let mut t0 = ExactInt::zero();
    let mut t1 = ExactInt::one();
    while r1.abs() > *bound {
        if r1.is_zero() {
            return None;
        }
        let q = r0.div_floor(&r1)?;
        let r2 = r0.sub(&q.mul(&r1));
        let t2 = t0.sub(&q.mul(&t1));
        r0 = r1;
        r1 = r2;
        t0 = t1;
        t1 = t2;
    }
    if r1.is_zero() {
        return None;
    }
    let mut num = r1;
    let mut den = t1;
    if den.is_zero() {
        return None;
    }
    if den.is_negative() {
        num = num.neg();
        den = den.neg();
    }
    let gcd = num.gcd(&den);
    if !gcd.is_zero() && !gcd.is_one() {
        num = num.div_exact(&gcd)?;
        den = den.div_exact(&gcd)?;
    }
    if num.abs() > *bound || den > *bound {
        return None;
    }
    let difference = num.sub(&x.mul(&den));
    difference.div_exact(modulus)?;
    Rational::new(num, den)
}

enum ModularAttempt {
    Solved {
        lambda: Vec<Rational>,
        primes_used: usize,
        reconstruction_attempts: u64,
        exact_passes: u64,
    },
    NeedExact {
        detail: String,
    },
}

fn signed_representative(residue: &ExactInt, modulus: &ExactInt) -> ExactInt {
    let half = modulus.div_floor(&ExactInt::from_i64(2)).expect("positive");
    if *residue > half {
        residue.sub(modulus)
    } else {
        residue.clone()
    }
}

fn solve_modular(
    matrix: &MatrixSystem,
    limits: Limits,
    work: &mut Work,
) -> Result<ModularAttempt, Refusal> {
    let cols_count = matrix.cols;
    let rows_count = matrix.rows;
    if cols_count == 0 {
        return Ok(ModularAttempt::Solved {
            lambda: Vec::new(),
            primes_used: 0,
            reconstruction_attempts: 0,
            exact_passes: 0,
        });
    }
    if rows_count == 0 {
        return Ok(ModularAttempt::Solved {
            lambda: vec![Rational::zero(); cols_count],
            primes_used: 0,
            reconstruction_attempts: 0,
            exact_passes: 0,
        });
    }
    let max_primes = limits.max_primes.min(PRIME_COUNT);
    let mut residues = vec![ExactInt::zero(); cols_count];
    let mut modulus = ExactInt::one();
    let mut primes_used = 0usize;
    let mut bad_or_degenerate = 0usize;
    let mut reconstruction_attempts = 0u64;
    let mut exact_passes = 0u64;
    for &p in PRIMES_61.iter().take(max_primes) {
        let prime_result = modular_solve_prime(matrix, p, work)?;
        let solution = match prime_result {
            PrimeSolve::Solved(solution) => solution,
            PrimeSolve::BadPrime => continue,
            PrimeSolve::RankDeficient | PrimeSolve::Inconsistent => {
                bad_or_degenerate += 1;
                if bad_or_degenerate >= 3 {
                    return Ok(ModularAttempt::NeedExact {
                        detail: "rank deficient or inconsistent modulo three primes".to_string(),
                    });
                }
                continue;
            }
        };
        let p_exact = ExactInt::from_u128(p as u128);
        let m_mod = exact_mod_u64(&modulus, p);
        let Some(inv_m) = mod_inv(m_mod, p) else {
            continue;
        };
        for j in 0..cols_count {
            let x_mod = exact_mod_u64(&residues[j], p);
            let difference = mod_sub(solution[j], x_mod, p);
            let t = mod_mul(difference, inv_m, p);
            let add = modulus.mul(&ExactInt::from_u128(t as u128));
            residues[j] = residues[j].add(&add);
        }
        modulus = modulus.mul(&p_exact);
        primes_used += 1;

        // Candidate 1: signed integer representatives (covers integral
        // certificates with large numerator using fewer primes than the
        // quadratic rational-reconstruction bound).
        reconstruction_attempts += 1;
        let integer_candidate: Vec<Rational> = residues
            .iter()
            .map(|r| Rational::from_exact_int(signed_representative(r, &modulus)))
            .collect();
        exact_passes += 1;
        if candidate_is_exact(matrix, &integer_candidate) {
            return Ok(ModularAttempt::Solved {
                lambda: integer_candidate,
                primes_used,
                reconstruction_attempts,
                exact_passes,
            });
        }

        // Candidate 2: rational reconstruction with |num|,den <= floor(sqrt(M/2)).
        let half_modulus = modulus.div_floor(&ExactInt::from_i64(2)).expect("positive");
        let bound = isqrt_floor(&half_modulus);
        if !bound.is_zero() {
            reconstruction_attempts += 1;
            let mut rational_candidate = Vec::with_capacity(cols_count);
            let mut all_ok = true;
            for residue in &residues {
                match rational_reconstruct(residue, &modulus, &bound) {
                    Some(value) => rational_candidate.push(value),
                    None => {
                        all_ok = false;
                        break;
                    }
                }
            }
            if all_ok {
                exact_passes += 1;
                if candidate_is_exact(matrix, &rational_candidate) {
                    return Ok(ModularAttempt::Solved {
                        lambda: rational_candidate,
                        primes_used,
                        reconstruction_attempts,
                        exact_passes,
                    });
                }
            }
        }
    }
    Err(Refusal::Exhausted {
        stage: "modular".to_string(),
        detail: format!(
            "no exact candidate verified after {primes_used} primes (max_primes={max_primes})"
        ),
    })
}

// ---------------------------------------------------------------------------
// Dense rational baseline (benchmark only)
// ---------------------------------------------------------------------------

fn solve_dense_baseline(
    matrix: &MatrixSystem,
    work: &mut Work,
) -> Result<Option<Vec<Rational>>, Refusal> {
    let rows_count = matrix.rows;
    let cols_count = matrix.cols;
    let mut aug: Vec<Vec<Rational>> = Vec::with_capacity(rows_count);
    for r in 0..rows_count {
        let mut row = vec![Rational::zero(); cols_count + 1];
        for (&c, v) in &matrix.row_entries[r] {
            row[c] = v.clone();
        }
        row[cols_count] = matrix.rhs[r].clone();
        aug.push(row);
    }
    let mut pivot_cols = Vec::new();
    let mut rank = 0usize;
    for col in 0..cols_count {
        if rank >= rows_count {
            break;
        }
        let pivot = (rank..rows_count).find(|&r| !aug[r][col].is_zero());
        let Some(pivot) = pivot else {
            continue;
        };
        aug.swap(rank, pivot);
        let pivot_value = aug[rank][col].clone();
        for r in (rank + 1)..rows_count {
            if aug[r][col].is_zero() {
                continue;
            }
            let factor = aug[r][col]
                .div(&pivot_value)
                .ok_or_else(|| Refusal::Exhausted {
                    stage: "dense".to_string(),
                    detail: "zero pivot".to_string(),
                })?;
            for c in col..=cols_count {
                work.charge_elim(1, "dense")?;
                if aug[rank][c].is_zero() {
                    continue;
                }
                let term = factor.mul(&aug[rank][c]);
                aug[r][c] = aug[r][c].sub(&term);
            }
        }
        pivot_cols.push(col);
        work.pivots += 1;
        rank += 1;
    }
    for r in rank..rows_count {
        if aug[r][..cols_count].iter().all(Rational::is_zero) && !aug[r][cols_count].is_zero() {
            return Ok(None);
        }
    }
    let mut x = vec![Rational::zero(); cols_count];
    for idx in (0..pivot_cols.len()).rev() {
        let pc = pivot_cols[idx];
        let mut total = aug[idx][cols_count].clone();
        for c in 0..cols_count {
            if c == pc || aug[idx][c].is_zero() || x[c].is_zero() {
                continue;
            }
            total = total.sub(&aug[idx][c].mul(&x[c]));
        }
        x[pc] = total.div(&aug[idx][pc]).ok_or_else(|| Refusal::Exhausted {
            stage: "dense".to_string(),
            detail: "zero pivot in back substitution".to_string(),
        })?;
    }
    Ok(Some(x))
}

// ---------------------------------------------------------------------------
// Block decomposition and adaptive driver
// ---------------------------------------------------------------------------

fn connected_blocks(matrix: &MatrixSystem) -> Vec<(Vec<usize>, Vec<usize>)> {
    let rows = matrix.rows;
    let cols = matrix.cols;
    let mut row_to_cols: Vec<Vec<usize>> = vec![Vec::new(); rows];
    let mut col_to_rows: Vec<Vec<usize>> = vec![Vec::new(); cols];
    for r in 0..rows {
        for (&c, v) in &matrix.row_entries[r] {
            if !v.is_zero() {
                row_to_cols[r].push(c);
                col_to_rows[c].push(r);
            }
        }
    }
    let mut row_seen = vec![false; rows];
    let mut col_seen = vec![false; cols];
    let mut blocks = Vec::new();
    for start_row in 0..rows {
        if row_seen[start_row] {
            continue;
        }
        let mut block_rows = Vec::new();
        let mut block_cols = Vec::new();
        let mut queue_rows = vec![start_row];
        let mut queue_cols: Vec<usize> = Vec::new();
        row_seen[start_row] = true;
        while !queue_rows.is_empty() || !queue_cols.is_empty() {
            if let Some(r) = queue_rows.pop() {
                block_rows.push(r);
                for &c in &row_to_cols[r] {
                    if !col_seen[c] {
                        col_seen[c] = true;
                        queue_cols.push(c);
                    }
                }
            } else if let Some(c) = queue_cols.pop() {
                block_cols.push(c);
                for &r in &col_to_rows[c] {
                    if !row_seen[r] {
                        row_seen[r] = true;
                        queue_rows.push(r);
                    }
                }
            }
        }
        block_rows.sort_unstable();
        block_cols.sort_unstable();
        blocks.push((block_rows, block_cols));
    }
    for start_col in 0..cols {
        if col_seen[start_col] {
            continue;
        }
        col_seen[start_col] = true;
        blocks.push((Vec::new(), vec![start_col]));
    }
    blocks
}

fn submatrix(matrix: &MatrixSystem, block_rows: &[usize], block_cols: &[usize]) -> MatrixSystem {
    let mut col_lookup = BTreeMap::new();
    for (local, &global) in block_cols.iter().enumerate() {
        col_lookup.insert(global, local);
    }
    let mut row_entries = Vec::with_capacity(block_rows.len());
    let mut rhs = Vec::with_capacity(block_rows.len());
    for &global_row in block_rows {
        let mut row = BTreeMap::new();
        for (&global_col, value) in &matrix.row_entries[global_row] {
            if !value.is_zero() {
                if let Some(&local) = col_lookup.get(&global_col) {
                    row.insert(local, value.clone());
                }
            }
        }
        row_entries.push(row);
        rhs.push(matrix.rhs[global_row].clone());
    }
    MatrixSystem {
        rows: block_rows.len(),
        cols: block_cols.len(),
        row_entries,
        rhs,
    }
}

/// Cheap structural simulation of Markowitz elimination: no arithmetic, only
/// the sparsity pattern.  It estimates the number of pivot-term updates and
/// fill-in insertions so the adaptive driver can choose between sparse rational
/// elimination and modular elimination from structure alone.  Cancellation is
/// ignored (an over-estimate, capped for pathological inputs).
fn symbolic_markowitz_estimate(matrix: &MatrixSystem) -> u64 {
    let nrows = matrix.rows;
    let ncols = matrix.cols;
    if nrows == 0 || ncols == 0 {
        return 0;
    }
    let mut rows: Vec<BTreeSet<usize>> = matrix
        .row_entries
        .iter()
        .map(|row| {
            row.iter()
                .filter(|(_, v)| !v.is_zero())
                .map(|(&c, _)| c)
                .collect()
        })
        .collect();
    let mut active_col = vec![true; ncols];
    let mut rank = 0usize;
    let mut ops = 0u64;
    const CAP: u64 = 200_000;
    while rank < nrows && rank < ncols && ops < CAP {
        let mut row_nnz = vec![0usize; nrows];
        let mut col_nnz = vec![0usize; ncols];
        for r in rank..nrows {
            let mut count = 0usize;
            for &c in &rows[r] {
                if active_col[c] {
                    count += 1;
                    col_nnz[c] += 1;
                }
            }
            row_nnz[r] = count;
        }
        let mut best: Option<(usize, usize, usize, usize)> = None;
        for r in rank..nrows {
            if row_nnz[r] == 0 {
                continue;
            }
            for &c in &rows[r] {
                if !active_col[c] {
                    continue;
                }
                let product = (row_nnz[r] - 1).saturating_mul(col_nnz[c] - 1);
                let key = (product, row_nnz[r] + col_nnz[c], r, c);
                let replace = match best {
                    None => true,
                    Some(previous) => key < previous,
                };
                if replace {
                    best = Some(key);
                }
            }
        }
        let Some((_, _, pr, pc)) = best else {
            break;
        };
        if pr != rank {
            rows.swap(rank, pr);
        }
        active_col[pc] = false;
        let pivot_terms: Vec<usize> = rows[rank]
            .iter()
            .filter(|c| active_col[**c])
            .copied()
            .collect();
        if !pivot_terms.is_empty() {
            for r in (rank + 1)..nrows {
                if rows[r].remove(&pc) {
                    for &c in &pivot_terms {
                        ops += 1;
                        rows[r].insert(c);
                        if ops >= CAP {
                            break;
                        }
                    }
                }
                if ops >= CAP {
                    break;
                }
            }
        }
        rank += 1;
    }
    ops
}

fn solve_core_with_algorithm(
    matrix: &MatrixSystem,
    algorithm: Algorithm,
    limits: Limits,
    stats: &mut SolveStats,
) -> Result<Vec<Rational>, Refusal> {
    match algorithm {
        Algorithm::Markowitz => {
            let mut work = Work::new(limits);
            let outcome = solve_markowitz(matrix, &mut work)?;
            stats.eliminations += work.eliminations;
            stats.fill_ins += work.fill_ins;
            stats.pivots += work.pivots;
            match outcome {
                Some(lambda) => {
                    stats.solver = "markowitz".to_string();
                    Ok(lambda)
                }
                None => Err(Refusal::Inconsistent {
                    detail: "A^T lambda = e has no rational solution (Markowitz)".to_string(),
                }),
            }
        }
        Algorithm::Bareiss => {
            let mut work = Work::new(limits);
            let outcome = solve_bareiss(matrix, &mut work)?;
            stats.eliminations += work.eliminations;
            stats.fill_ins += work.fill_ins;
            stats.pivots += work.pivots;
            match outcome {
                Some(lambda) => {
                    stats.solver = "bareiss".to_string();
                    Ok(lambda)
                }
                None => Err(Refusal::Inconsistent {
                    detail: "A^T lambda = e has no rational solution (Bareiss)".to_string(),
                }),
            }
        }
        Algorithm::Modular => {
            let mut work = Work::new(limits);
            match solve_modular(matrix, limits, &mut work)? {
                ModularAttempt::Solved {
                    lambda,
                    primes_used,
                    reconstruction_attempts,
                    exact_passes,
                } => {
                    stats.eliminations += work.eliminations;
                    stats.fill_ins += work.fill_ins;
                    stats.pivots += work.pivots;
                    stats.primes_used += primes_used;
                    stats.reconstruction_attempts += reconstruction_attempts;
                    stats.exact_verification_passes += exact_passes;
                    stats.solver = "modular".to_string();
                    Ok(lambda)
                }
                ModularAttempt::NeedExact { .. } => {
                    stats.eliminations += work.eliminations;
                    stats.fill_ins += work.fill_ins;
                    stats.pivots += work.pivots;
                    stats.fallback_used = true;
                    let mut fallback_work = Work::new(limits);
                    let outcome = solve_markowitz(matrix, &mut fallback_work)?;
                    stats.eliminations += fallback_work.eliminations;
                    stats.fill_ins += fallback_work.fill_ins;
                    stats.pivots += fallback_work.pivots;
                    match outcome {
                        Some(lambda) => {
                            stats.solver = "modular->markowitz".to_string();
                            Ok(lambda)
                        }
                        None => Err(Refusal::Inconsistent {
                            detail: "A^T lambda = e has no rational solution (modular fallback)"
                                .to_string(),
                        }),
                    }
                }
            }
        }
        Algorithm::Dense => {
            let mut work = Work::new(limits);
            let outcome = solve_dense_baseline(matrix, &mut work)?;
            stats.eliminations += work.eliminations;
            stats.fill_ins += work.fill_ins;
            stats.pivots += work.pivots;
            match outcome {
                Some(lambda) => {
                    stats.solver = "dense".to_string();
                    Ok(lambda)
                }
                None => Err(Refusal::Inconsistent {
                    detail: "A^T lambda = e has no rational solution (dense)".to_string(),
                }),
            }
        }
        Algorithm::Auto => {
            let estimate = symbolic_markowitz_estimate(matrix);
            stats.markowitz_estimate += estimate;
            // Adaptive policy (tuned on the committed fixtures; see receipt):
            // sparse blocks whose structural Markowitz elimination needs little
            // work stay on exact rational Markowitz elimination (the montmul
            // and fold fixtures have estimate 0); blocks with substantial
            // predicted fill use modular elimination first, with exact
            // verification and exact rational fallback.  Bareiss remains an
            // explicit path.
            let try_modular = matrix.cols > 8 && estimate > 256;
            if try_modular {
                let mut work = Work::new(limits);
                match solve_modular(matrix, limits, &mut work) {
                    Ok(ModularAttempt::Solved {
                        lambda,
                        primes_used,
                        reconstruction_attempts,
                        exact_passes,
                    }) => {
                        stats.eliminations += work.eliminations;
                        stats.fill_ins += work.fill_ins;
                        stats.pivots += work.pivots;
                        stats.primes_used += primes_used;
                        stats.reconstruction_attempts += reconstruction_attempts;
                        stats.exact_verification_passes += exact_passes;
                        if stats.solver.is_empty() {
                            stats.solver = "auto:modular".to_string();
                        } else {
                            stats.solver.push_str("+auto:modular");
                        }
                        return Ok(lambda);
                    }
                    Ok(ModularAttempt::NeedExact { .. }) => {
                        stats.eliminations += work.eliminations;
                        stats.fill_ins += work.fill_ins;
                        stats.pivots += work.pivots;
                        stats.fallback_used = true;
                    }
                    Err(Refusal::Exhausted { stage, detail }) => {
                        // With auto, a modular budget stop falls back to the
                        // exact rational path; the final certificate is still
                        // verified exactly.
                        stats.eliminations += work.eliminations;
                        stats.fill_ins += work.fill_ins;
                        stats.pivots += work.pivots;
                        stats.fallback_used = true;
                        let _ = (stage, detail);
                    }
                    Err(other) => return Err(other),
                }
            }
            let mut fallback_work = Work::new(limits);
            let outcome = solve_markowitz(matrix, &mut fallback_work)?;
            stats.eliminations += fallback_work.eliminations;
            stats.fill_ins += fallback_work.fill_ins;
            stats.pivots += fallback_work.pivots;
            match outcome {
                Some(lambda) => {
                    if stats.solver.is_empty() {
                        stats.solver = "auto:markowitz".to_string();
                    } else {
                        stats.solver.push_str("+auto:markowitz");
                    }
                    Ok(lambda)
                }
                None => Err(Refusal::Inconsistent {
                    detail: "A^T lambda = e has no rational solution (auto)".to_string(),
                }),
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Public wrappers for bounded-parallel callers (T11.116.14)
// ---------------------------------------------------------------------------

/// Deterministic 61-bit prime sequence used by the modular path.
pub fn primes_61() -> &'static [u64] {
    &PRIMES_61
}

/// Solve one independent modular prime task with task-local work counters.
pub fn modular_solve_prime_task(
    matrix: &MatrixSystem,
    p: u64,
    limits: Limits,
) -> Result<PrimeSolve, Refusal> {
    let mut work = Work::new(limits);
    modular_solve_prime(matrix, p, &mut work)
}

/// Exact nonnegative integer square root helper re-exported for callers that
/// reconstruct rationals from CRT residues.
pub fn isqrt_floor_pub(n: &ExactInt) -> ExactInt {
    isqrt_floor(n)
}

/// Exact rational reconstruction helper.
pub fn rational_reconstruct_pub(
    x: &ExactInt,
    modulus: &ExactInt,
    bound: &ExactInt,
) -> Option<Rational> {
    rational_reconstruct(x, modulus, bound)
}

/// Signed representative of a CRT residue.
pub fn signed_representative_pub(residue: &ExactInt, modulus: &ExactInt) -> ExactInt {
    signed_representative(residue, modulus)
}

/// Exact residual check for a candidate rational vector.
pub fn candidate_is_exact_pub(matrix: &MatrixSystem, lambda: &[Rational]) -> bool {
    candidate_is_exact(matrix, lambda)
}

/// Deterministic connected-block decomposition of the sparse matrix.
pub fn connected_blocks_pub(matrix: &MatrixSystem) -> Vec<(Vec<usize>, Vec<usize>)> {
    connected_blocks(matrix)
}

/// Deterministic submatrix for one connected block.
pub fn submatrix_pub(
    matrix: &MatrixSystem,
    block_rows: &[usize],
    block_cols: &[usize],
) -> MatrixSystem {
    submatrix(matrix, block_rows, block_cols)
}

/// Solve one submatrix with the existing exact core dispatch.
pub fn solve_core_with_algorithm_pub(
    matrix: &MatrixSystem,
    algorithm: Algorithm,
    limits: Limits,
    stats: &mut SolveStats,
) -> Result<Vec<Rational>, Refusal> {
    solve_core_with_algorithm(matrix, algorithm, limits, stats)
}

/// Full adaptive solve: block decomposition, exact solver dispatch, exact final
/// verification and integer scaling.  Runs through a fresh development
/// [`ConstructionContext`] permitting the adaptive-exact-solve capability, so
/// every caller shares the same context bookkeeping.
pub fn solve_system(
    system: &System,
    algorithm: Algorithm,
    require_integral: bool,
    limits: Limits,
) -> Result<(ScaledSolution, SolveStats), Refusal> {
    let mut context = ConstructionContext::development_with(&[CacheCapability::AdaptiveExactSolve]);
    match solve_system_in_context(&mut context, system, algorithm, require_integral, limits) {
        Ok(result) => result,
        Err(_) => solve_system_core(system, algorithm, require_integral, limits),
    }
}

/// Solve through a caller-owned [`ConstructionContext`] (T11.118.16).
///
/// The context must permit [`CacheCapability::AdaptiveExactSolve`]; otherwise
/// the call returns a typed `ConstructionCapabilityRefused` and no elimination
/// runs.  The target/facts are recorded as content-addressed canonical
/// semantics, dimensions and limits in the exact workspace, a target/facts ->
/// result dependency chain, and a residual obligation that is discharged only
/// for an exactly replayed scaled solution and marked residual for a typed
/// refusal.  No atom name is special-cased.
pub fn solve_system_in_context(
    context: &mut ConstructionContext,
    system: &System,
    algorithm: Algorithm,
    require_integral: bool,
    limits: Limits,
) -> Result<Result<(ScaledSolution, SolveStats), Refusal>, ContextRefusal> {
    context.require_capability(CacheCapability::AdaptiveExactSolve, "sparse-linear-cert")?;
    let target_text = system.target.canonical_token();
    let mut facts_text = String::new();
    for (index, fact) in system.facts.iter().enumerate() {
        facts_text.push_str(&format!("fact[{index}]={}\n", fact.canonical_token()));
    }
    let target_digest = construction_context::sha256_hex(target_text.as_bytes());
    let facts_digest = construction_context::sha256_hex(facts_text.as_bytes());
    context.record_semantics(&format!("sparse.target:{target_digest}"), &target_text)?;
    context.record_semantics(&format!("sparse.facts:{facts_digest}"), &facts_text)?;
    context.record_exact_int("sparse.rows", system.matrix.rows as i128)?;
    context.record_exact_int("sparse.cols", system.matrix.cols as i128)?;
    context.record_exact_int("sparse.nnz", system.matrix.nnz() as i128)?;
    context.record_exact_int("sparse.facts", system.facts.len() as i128)?;
    context.record_exact_int(
        "sparse.limits.max_eliminations",
        limits.max_eliminations as i128,
    )?;
    context.record_exact_int("sparse.limits.max_fill_in", limits.max_fill_in as i128)?;
    context.record_exact_int("sparse.limits.max_primes", limits.max_primes as i128)?;
    let target_node = format!("sparse:target:{target_digest}");
    let facts_node = format!("sparse:facts:{facts_digest}");
    context.record_dependency(&target_node, "sparse-target", &target_digest, &[])?;
    context.record_dependency(&facts_node, "sparse-facts", &facts_digest, &[])?;
    let result = solve_system_core(system, algorithm, require_integral, limits);
    let run_index = context.residual_state().entries().len();
    match &result {
        Ok((solution, stats)) => {
            let result_text = format!(
                "algorithm={:?};solver={};blocks={};rows={};cols={};nnz={};eliminations={};pivots={};primes={};exact_passes={};residual_rows={};nonzero_coeffs={};lambda={}",
                algorithm,
                stats.solver,
                stats.blocks,
                stats.rows,
                stats.cols,
                stats.nnz_initial,
                stats.eliminations,
                stats.pivots,
                stats.primes_used,
                stats.exact_verification_passes,
                solution.residual_rows,
                solution.nonzero_coeffs,
                solution.rational_lambda.len()
            );
            let result_digest = construction_context::sha256_hex(result_text.as_bytes());
            context.record_semantics(&format!("sparse.result:{result_digest}"), &result_text)?;
            context.record_exact_int(
                &format!("sparse.eliminations:{result_digest}"),
                stats.eliminations as i128,
            )?;
            context.record_exact_int(
                &format!("sparse.blocks:{result_digest}"),
                stats.blocks as i128,
            )?;
            let result_node = format!("sparse:result:{result_digest}");
            context.record_dependency(
                &result_node,
                "adaptive-exact-solve-result",
                &result_digest,
                &[&target_node, &facts_node],
            )?;
            let key = format!("sparse:run:{result_digest}:{run_index}");
            context.open_residual(&key, "scaled-linear-identity", "solved")?;
            context.discharge_residual(&key, "verified residual zero")?;
        }
        Err(refusal) => {
            let result_text = format!("refusal={}", refusal.kind());
            let result_digest = construction_context::sha256_hex(result_text.as_bytes());
            let key = format!("sparse:run:{result_digest}:{run_index}");
            context.open_residual(&key, "scaled-linear-identity", &result_text)?;
            context.mark_residual(&key, &result_text)?;
        }
    }
    Ok(result)
}

fn solve_system_core(
    system: &System,
    algorithm: Algorithm,
    require_integral: bool,
    limits: Limits,
) -> Result<(ScaledSolution, SolveStats), Refusal> {
    let matrix = &system.matrix;
    let mut stats = SolveStats {
        rows: matrix.rows,
        cols: matrix.cols,
        nnz_initial: matrix.nnz(),
        ..SolveStats::default()
    };
    if matrix.rows != matrix.row_entries.len() || matrix.rows != matrix.rhs.len() {
        return Err(Refusal::DimensionMismatch {
            expected_rows: matrix.rows,
            expected_cols: matrix.cols,
            actual_rows: matrix.row_entries.len(),
            actual_cols: matrix.rhs.len(),
            detail: "matrix shape is inconsistent".to_string(),
        });
    }
    if matrix
        .row_entries
        .iter()
        .any(|row| row.keys().any(|&c| c >= matrix.cols))
    {
        return Err(Refusal::DimensionMismatch {
            expected_rows: matrix.rows,
            expected_cols: matrix.cols,
            actual_rows: matrix.rows,
            actual_cols: matrix.cols,
            detail: "sparse row references an out-of-range column".to_string(),
        });
    }
    if matrix.cols == 0 {
        let zero_residual = verify_matrix_residual(matrix, &ExactInt::one(), &[])?;
        return Ok((
            ScaledSolution {
                scale: ExactInt::one(),
                coeffs: Vec::new(),
                residual_rows: zero_residual,
                nonzero_coeffs: 0,
                rational_lambda: Vec::new(),
            },
            stats,
        ));
    }
    let blocks = connected_blocks(matrix);
    stats.blocks = blocks.len();
    let mut lambda = vec![Rational::zero(); matrix.cols];
    for (block_rows, block_cols) in &blocks {
        if block_cols.is_empty() {
            // Zero block with no variables: every row must have zero rhs.
            for &r in block_rows {
                if !matrix.rhs[r].is_zero() {
                    return Err(Refusal::Inconsistent {
                        detail: format!("zero row block contains nonzero rhs at row {r}"),
                    });
                }
            }
            continue;
        }
        if block_rows.is_empty() {
            continue; // isolated fact variable: lambda = 0
        }
        let sub = submatrix(matrix, block_rows, block_cols);
        let sub_solution = solve_core_with_algorithm(&sub, algorithm, limits, &mut stats)?;
        for (local, &global_col) in block_cols.iter().enumerate() {
            lambda[global_col] = sub_solution[local].clone();
        }
    }
    // The final acceptance predicate is exact residual replay over the full
    // original system, independent of all block/solver internals.
    stats.exact_verification_passes += 1;
    let solution = rational_to_scaled(matrix, &lambda)?;
    let scaled = verify_forms_identity(
        &system.target,
        &system.facts,
        &solution.scale,
        &solution.coeffs,
    )?;
    let _ = scaled;
    if require_integral && solution.scale != ExactInt::one() {
        return Err(Refusal::NonIntegral {
            denominator: solution.scale,
        });
    }
    Ok((solution, stats))
}

// ---------------------------------------------------------------------------
// Verification entry points for canonical certificates
// ---------------------------------------------------------------------------

#[derive(Clone, Debug)]
pub struct Verified {
    pub facts: usize,
    pub nonzero_coeffs: usize,
    pub atoms: usize,
    pub scale: String,
    pub payload_bytes: usize,
    pub digest: String,
    pub residual_rows: usize,
}

impl Verified {
    pub fn report(&self) -> String {
        format!(
            "VERIFIED kind=scaled-linear-identity facts={} nonzero_coeffs={} atoms={} scale={} \
             payload_bytes={} digest={} residual_rows={} residual_nonzero=0",
            self.facts,
            self.nonzero_coeffs,
            self.atoms,
            self.scale,
            self.payload_bytes,
            self.digest,
            self.residual_rows
        )
    }
}

pub fn verify_certificate_text(
    text: &str,
    expected_system: Option<&System>,
) -> Result<Verified, Refusal> {
    let parsed = parse_certificate(text)?;
    let system = System::from_parts(parsed.target.clone(), parsed.facts.clone(), None)?;
    if let Some(expected) = expected_system {
        if parsed.target != expected.target || parsed.facts != expected.facts {
            return Err(Refusal::VerificationFailed {
                detail: "certificate target/fact forms do not match the supplied system"
                    .to_string(),
            });
        }
    }
    verify_forms_identity(&parsed.target, &parsed.facts, &parsed.scale, &parsed.coeffs)?;
    let residual_rows = verify_matrix_residual(&system.matrix, &parsed.scale, &parsed.coeffs)?;
    let nonzero = parsed.coeffs.iter().filter(|v| !v.is_zero()).count();
    let atoms = system.atoms.len();
    Ok(Verified {
        facts: parsed.facts.len(),
        nonzero_coeffs: nonzero,
        atoms,
        scale: parsed.scale.to_string(),
        payload_bytes: parsed.payload_bytes,
        digest: parsed.digest,
        residual_rows,
    })
}

// ---------------------------------------------------------------------------
// Committed legacy path (read-only) for equivalence and benchmark comparison
// ---------------------------------------------------------------------------

#[cfg(not(test))]
fn to_legacy_form(form: &Form) -> legacy_path::LinearForm {
    use legacy_path::{Fraction as LF, LinearForm};
    let mut lf = LinearForm::zero();
    for (atom, coeff) in &form.terms {
        if !coeff.is_zero() {
            let value = LF::new(coeff.numerator().clone(), coeff.denominator().clone())
                .expect("valid rational");
            lf.atom(atom, value);
        }
    }
    let constant = LF::new(
        form.constant.numerator().clone(),
        form.constant.denominator().clone(),
    )
    .expect("valid constant");
    lf.with_constant(constant)
}

#[cfg(not(test))]
fn legacy_find(system: &System) -> Result<(legacy_path::Certificate, ScaledSolution), Refusal> {
    let facts: Vec<legacy_path::LinearForm> = system.facts.iter().map(to_legacy_form).collect();
    let target = to_legacy_form(&system.target);
    let cert = legacy_path::find_certificate(&facts, &target);
    if cert.budget_exceeded.is_some() {
        return Err(Refusal::Exhausted {
            stage: "legacy".to_string(),
            detail: format!("legacy budget stop {:?}", cert.budget_exceeded),
        });
    }
    if !cert.in_span() {
        return Err(Refusal::Inconsistent {
            detail: "legacy finder reports target outside fact span".to_string(),
        });
    }
    let mu = cert
        .lambda
        .clone()
        .ok_or_else(|| Refusal::VerificationFailed {
            detail: "legacy finder produced no integer certificate".to_string(),
        })?;
    let scale = cert.denominator.clone();
    let rows = verify_matrix_residual(&system.matrix, &scale, &mu)?;
    let nonzero = mu.iter().filter(|v| !v.is_zero()).count();
    let lambda: Vec<Rational> = mu
        .iter()
        .map(|v| Rational::new(v.clone(), scale.clone()).expect("positive denominator"))
        .collect();
    let solution = ScaledSolution {
        scale,
        coeffs: mu,
        residual_rows: rows,
        nonzero_coeffs: nonzero,
        rational_lambda: lambda,
    };
    Ok((cert, solution))
}

// ---------------------------------------------------------------------------
// CLI helpers
// ---------------------------------------------------------------------------

fn read_text(path: &str) -> Result<String, Refusal> {
    std::fs::read_to_string(path).map_err(|error| Refusal::Io {
        detail: format!("{path}: {error}"),
    })
}

fn peak_rss_kb() -> Option<u64> {
    let text = std::fs::read_to_string("/proc/self/status").ok()?;
    for line in text.lines() {
        if let Some(rest) = line.strip_prefix("VmHWM:") {
            let token = rest.split_whitespace().next()?;
            return token.parse().ok();
        }
    }
    None
}

fn stats_suffix(stats: &SolveStats) -> String {
    format!(
        "solver={} fallback={} blocks={} rows={} cols={} nnz={} eliminations={} fill_ins={} \
         pivots={} primes={} recon_attempts={} exact_passes={} markowitz_estimate={}",
        stats.solver,
        stats.fallback_used,
        stats.blocks,
        stats.rows,
        stats.cols,
        stats.nnz_initial,
        stats.eliminations,
        stats.fill_ins,
        stats.pivots,
        stats.primes_used,
        stats.reconstruction_attempts,
        stats.exact_verification_passes,
        stats.markowitz_estimate
    )
}

#[derive(Clone)]
struct Sample {
    min_ms: f64,
    median_ms: f64,
    mean_ms: f64,
    p95_ms: f64,
    max_ms: f64,
    iterations: usize,
}

fn summarise(samples: &[f64]) -> Sample {
    let mut sorted = samples.to_vec();
    sorted.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let n = sorted.len();
    let min = sorted[0];
    let max = sorted[n - 1];
    let mean = sorted.iter().sum::<f64>() / n as f64;
    let median = if n % 2 == 1 {
        sorted[n / 2]
    } else {
        (sorted[n / 2 - 1] + sorted[n / 2]) / 2.0
    };
    let p95_index = ((0.95 * (n as f64 - 1.0)).ceil() as usize).min(n - 1);
    Sample {
        min_ms: min,
        median_ms: median,
        mean_ms: mean,
        p95_ms: sorted[p95_index],
        max_ms: max,
        iterations: n,
    }
}

fn json_escape(text: &str) -> String {
    let mut out = String::new();
    for ch in text.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\t' => out.push_str("\\t"),
            _ => out.push(ch),
        }
    }
    out
}

fn usage() {
    eprintln!("usage:");
    eprintln!("  sparse_linear_cert solve <system> [--solver auto|markowitz|bareiss|modular|dense] [--require-integral] [--out PATH] [--max-elim N] [--max-fill N] [--max-primes N]");
    eprintln!("  sparse_linear_cert verify <certificate> [--system <system>]");
    eprintln!("  sparse_linear_cert equiv <system> [--solver auto|markowitz|bareiss|modular]");
    eprintln!("  sparse_linear_cert bench <system> [--solvers auto,markowitz,bareiss,modular,dense,legacy] [--iterations N] [--warmup N] [--json]");
}

fn parse_limit(args: &[String], flag: &str, default: u64) -> Result<u64, String> {
    let mut iter = args.iter();
    let mut value = default;
    while let Some(arg) = iter.next() {
        if arg == flag {
            let token = iter
                .next()
                .ok_or_else(|| format!("missing value for {flag}"))?;
            value = token
                .parse::<u64>()
                .map_err(|_| format!("invalid integer for {flag}: {token}"))?;
        }
    }
    Ok(value)
}

fn run_solve(args: &[String]) -> i32 {
    if args.is_empty() {
        usage();
        return 2;
    }
    let system_path = &args[0];
    let mut algorithm = Algorithm::Auto;
    let mut require_integral = false;
    let mut out_path: Option<String> = None;
    let mut max_elim = Limits::default().max_eliminations;
    let mut max_fill = Limits::default().max_fill_in;
    let mut max_primes = Limits::default().max_primes;
    let mut index = 1usize;
    while index < args.len() {
        match args[index].as_str() {
            "--solver" => {
                index += 1;
                if index >= args.len() {
                    eprintln!("REFUSED malformed: missing --solver value");
                    return 2;
                }
                match Algorithm::parse(&args[index]) {
                    Some(value) => algorithm = value,
                    None => {
                        eprintln!("REFUSED malformed: unknown solver {:?}", args[index]);
                        return 2;
                    }
                }
            }
            "--require-integral" => require_integral = true,
            "--out" => {
                index += 1;
                if index >= args.len() {
                    eprintln!("REFUSED malformed: missing --out value");
                    return 2;
                }
                out_path = Some(args[index].clone());
            }
            "--max-elim" => {
                index += 1;
                max_elim = match args.get(index).and_then(|v| v.parse().ok()) {
                    Some(v) => v,
                    None => {
                        eprintln!("REFUSED malformed: invalid --max-elim");
                        return 2;
                    }
                };
            }
            "--max-fill" => {
                index += 1;
                max_fill = match args.get(index).and_then(|v| v.parse().ok()) {
                    Some(v) => v,
                    None => {
                        eprintln!("REFUSED malformed: invalid --max-fill");
                        return 2;
                    }
                };
            }
            "--max-primes" => {
                index += 1;
                max_primes = match args.get(index).and_then(|v| v.parse().ok()) {
                    Some(v) => v,
                    None => {
                        eprintln!("REFUSED malformed: invalid --max-primes");
                        return 2;
                    }
                };
            }
            other => {
                eprintln!("REFUSED malformed: unknown option {other:?}");
                return 2;
            }
        }
        index += 1;
    }
    let text = match read_text(system_path) {
        Ok(text) => text,
        Err(refusal) => {
            eprintln!("REFUSED {refusal}");
            return 2;
        }
    };
    let system = match parse_system(&text) {
        Ok(system) => system,
        Err(refusal) => {
            eprintln!("REFUSED {refusal}");
            return 1;
        }
    };
    let limits = Limits {
        max_eliminations: max_elim,
        max_fill_in: max_fill,
        max_primes,
    };
    match solve_system(&system, algorithm, require_integral, limits) {
        Ok((solution, stats)) => {
            let cert_text = certificate_text(
                &system.target,
                &system.facts,
                &solution.scale,
                &solution.coeffs,
            );
            if let Some(path) = out_path {
                if let Err(error) = std::fs::write(&path, cert_text.as_bytes()) {
                    eprintln!("REFUSED io_error: {path}: {error}");
                    return 2;
                }
            } else {
                print!("{cert_text}");
            }
            let rss = peak_rss_kb()
                .map(|v| v.to_string())
                .unwrap_or_else(|| "null".to_string());
            eprintln!(
                "sparse_linear_cert: SOLVED {} scale={} residual_rows={} peak_rss_kb={}",
                stats_suffix(&stats),
                solution.scale,
                solution.residual_rows,
                rss
            );
            0
        }
        Err(refusal) => {
            eprintln!("REFUSED {refusal}");
            1
        }
    }
}

fn run_verify(args: &[String]) -> i32 {
    if args.is_empty() {
        usage();
        return 2;
    }
    let cert_path = &args[0];
    let mut system_path: Option<&str> = None;
    let mut index = 1usize;
    while index < args.len() {
        if args[index] == "--system" {
            index += 1;
            if index >= args.len() {
                eprintln!("REFUSED malformed: missing --system value");
                return 2;
            }
            system_path = Some(&args[index]);
        } else {
            eprintln!("REFUSED malformed: unknown option {:?}", args[index]);
            return 2;
        }
        index += 1;
    }
    let cert_text = match read_text(cert_path) {
        Ok(text) => text,
        Err(refusal) => {
            eprintln!("REFUSED {refusal}");
            return 2;
        }
    };
    let expected_system = match system_path {
        Some(path) => match read_text(path).and_then(|text| parse_system(&text)) {
            Ok(system) => Some(system),
            Err(refusal) => {
                eprintln!("REFUSED {refusal}");
                return 1;
            }
        },
        None => None,
    };
    match verify_certificate_text(&cert_text, expected_system.as_ref()) {
        Ok(verified) => {
            println!("{}", verified.report());
            0
        }
        Err(refusal) => {
            eprintln!("REFUSED {refusal}");
            1
        }
    }
}

#[cfg(not(test))]
fn run_equiv(args: &[String]) -> i32 {
    if args.is_empty() {
        usage();
        return 2;
    }
    let system_path = &args[0];
    let mut algorithm = Algorithm::Auto;
    let mut index = 1usize;
    while index < args.len() {
        if args[index] == "--solver" {
            index += 1;
            if index >= args.len() {
                eprintln!("REFUSED malformed: missing --solver value");
                return 2;
            }
            algorithm = match Algorithm::parse(&args[index]) {
                Some(value) => value,
                None => {
                    eprintln!("REFUSED malformed: unknown solver");
                    return 2;
                }
            };
        } else {
            eprintln!("REFUSED malformed: unknown option {:?}", args[index]);
            return 2;
        }
        index += 1;
    }
    let system = match read_text(system_path).and_then(|text| parse_system(&text)) {
        Ok(system) => system,
        Err(refusal) => {
            eprintln!("REFUSED {refusal}");
            return 1;
        }
    };
    let (new_solution, stats) = match solve_system(&system, algorithm, false, Limits::default()) {
        Ok(value) => value,
        Err(refusal) => {
            eprintln!("REFUSED {refusal}");
            return 1;
        }
    };
    let (legacy_cert, legacy_solution) = match legacy_find(&system) {
        Ok(value) => value,
        Err(refusal) => {
            eprintln!("REFUSED {refusal}");
            return 1;
        }
    };
    let same_scale = new_solution.scale == legacy_solution.scale;
    let same_coeffs = new_solution.coeffs == legacy_solution.coeffs;
    let new_identity = verify_forms_identity(
        &system.target,
        &system.facts,
        &new_solution.scale,
        &new_solution.coeffs,
    )
    .is_ok();
    let old_identity = verify_forms_identity(
        &system.target,
        &system.facts,
        &legacy_solution.scale,
        &legacy_solution.coeffs,
    )
    .is_ok();
    println!(
        "EQUIV same_scale={} same_coeffs={} new_verified={} legacy_verified={} new_scale={} \
         legacy_scale={} new_nonzero={} legacy_nonzero={} legacy_eliminations={} \
         legacy_fill_ins={} new_solver={} new_eliminations={} new_fill_ins={}",
        same_scale,
        same_coeffs,
        new_identity,
        old_identity,
        new_solution.scale,
        legacy_solution.scale,
        new_solution.nonzero_coeffs,
        legacy_solution.nonzero_coeffs,
        legacy_cert.eliminations,
        legacy_cert.fill_in,
        stats.solver,
        stats.eliminations,
        stats.fill_ins
    );
    if same_scale && same_coeffs && new_identity && old_identity {
        0
    } else if new_identity && old_identity {
        0
    } else {
        1
    }
}

#[cfg(not(test))]
fn run_bench(args: &[String]) -> i32 {
    if args.is_empty() {
        usage();
        return 2;
    }
    let system_path = &args[0];
    let mut solvers: Vec<String> = vec![
        "auto".to_string(),
        "markowitz".to_string(),
        "bareiss".to_string(),
        "modular".to_string(),
        "dense".to_string(),
        "legacy".to_string(),
    ];
    let mut iterations = 3usize;
    let mut warmup = 1usize;
    let mut json = false;
    let mut index = 1usize;
    while index < args.len() {
        match args[index].as_str() {
            "--solvers" => {
                index += 1;
                if index >= args.len() {
                    eprintln!("REFUSED malformed: missing --solvers value");
                    return 2;
                }
                solvers = args[index].split(',').map(|s| s.to_string()).collect();
            }
            "--iterations" => {
                index += 1;
                iterations = match args.get(index).and_then(|v| v.parse().ok()) {
                    Some(value) if value > 0 => value,
                    _ => {
                        eprintln!("REFUSED malformed: invalid --iterations");
                        return 2;
                    }
                };
            }
            "--warmup" => {
                index += 1;
                warmup = match args.get(index).and_then(|v| v.parse().ok()) {
                    Some(value) => value,
                    _ => {
                        eprintln!("REFUSED malformed: invalid --warmup");
                        return 2;
                    }
                };
            }
            "--json" => json = true,
            other => {
                eprintln!("REFUSED malformed: unknown option {other:?}");
                return 2;
            }
        }
        index += 1;
    }
    let system = match read_text(system_path).and_then(|text| parse_system(&text)) {
        Ok(system) => system,
        Err(refusal) => {
            eprintln!("REFUSED {refusal}");
            return 1;
        }
    };
    let mut rows_out: Vec<String> = Vec::new();
    let mut all_ok = true;
    for solver_name in &solvers {
        let mut samples = Vec::with_capacity(iterations);
        let mut info = String::new();
        let mut ok = true;
        let mut error_text = String::new();
        for run in 0..(warmup + iterations) {
            let start = Instant::now();
            let result = match solver_name.as_str() {
                "legacy" => legacy_find(&system).map(|(cert, sol)| {
                    let stats = SolveStats {
                        solver: "legacy_current_path".to_string(),
                        blocks: 1,
                        rows: system.matrix.rows,
                        cols: system.matrix.cols,
                        nnz_initial: system.matrix.nnz(),
                        eliminations: cert.eliminations,
                        fill_ins: cert.fill_in,
                        ..SolveStats::default()
                    };
                    (sol, stats, None::<String>)
                }),
                other => Algorithm::parse(other)
                    .ok_or_else(|| Refusal::Malformed {
                        line: 0,
                        detail: format!("unknown solver {other:?}"),
                    })
                    .and_then(|alg| {
                        solve_system(&system, alg, false, Limits::default())
                            .map(|(sol, stats)| (sol, stats, None::<String>))
                    }),
            };
            let elapsed = start.elapsed().as_secs_f64() * 1000.0;
            match result {
                Ok((solution, stats, _)) => {
                    if run >= warmup {
                        samples.push(elapsed);
                    }
                    if run == 0 {
                        let identity_ok = verify_forms_identity(
                            &system.target,
                            &system.facts,
                            &solution.scale,
                            &solution.coeffs,
                        )
                        .is_ok();
                        ok = identity_ok;
                        info = format!(
                            "\"solver\":\"{}\",\"verified\":{},\"scale\":\"{}\",\"nonzero_coeffs\":{},\"eliminations\":{},\"fill_ins\":{},\"pivots\":{},\"primes\":{},\"blocks\":{},\"fallback\":{},\"markowitz_estimate\":{}",
                            json_escape(&stats.solver),
                            identity_ok,
                            solution.scale,
                            solution.nonzero_coeffs,
                            stats.eliminations,
                            stats.fill_ins,
                            stats.pivots,
                            stats.primes_used,
                            stats.blocks,
                            stats.fallback_used,
                            stats.markowitz_estimate
                        );
                    }
                }
                Err(refusal) => {
                    ok = false;
                    all_ok = false;
                    error_text = refusal.to_string();
                    break;
                }
            }
        }
        if !ok && error_text.is_empty() {
            all_ok = false;
            error_text = "verification failed".to_string();
        }
        if ok {
            let summary = summarise(&samples);
            rows_out.push(format!(
                "{{\"algorithm\":\"{}\",{},\"iterations\":{},\"min_ms\":{:.6},\"median_ms\":{:.6},\"mean_ms\":{:.6},\"p95_ms\":{:.6},\"max_ms\":{:.6}}}",
                json_escape(solver_name),
                info,
                summary.iterations,
                summary.min_ms,
                summary.median_ms,
                summary.mean_ms,
                summary.p95_ms,
                summary.max_ms
            ));
        } else {
            rows_out.push(format!(
                "{{\"algorithm\":\"{}\",\"status\":\"refused\",\"error\":\"{}\",\"iterations\":{},\"min_ms\":null,\"median_ms\":null,\"mean_ms\":null,\"p95_ms\":null,\"max_ms\":null}}",
                json_escape(solver_name),
                json_escape(&error_text),
                iterations
            ));
        }
    }
    let rss = peak_rss_kb()
        .map(|v| v.to_string())
        .unwrap_or_else(|| "null".to_string());
    let json_text = format!(
        "{{\"system\":\"{}\",\"rows\":{},\"cols\":{},\"nnz\":{},\"warmup\":{},\"iterations\":{},\"process_peak_rss_kb\":{},\"results\":[{}]}}",
        json_escape(system_path),
        system.matrix.rows,
        system.matrix.cols,
        system.matrix.nnz(),
        warmup,
        iterations,
        rss,
        rows_out.join(",")
    );
    let _ = json;
    println!("{json_text}");
    if all_ok {
        0
    } else {
        1
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.is_empty() {
        usage();
        std::process::exit(2);
    }
    let command = args[0].as_str();
    let rest = &args[1..];
    let code = match command {
        "solve" => run_solve(rest),
        "verify" => run_verify(rest),
        #[cfg(not(test))]
        "equiv" => run_equiv(rest),
        #[cfg(not(test))]
        "bench" => run_bench(rest),
        _ => {
            usage();
            2
        }
    };
    std::process::exit(code);
}

// ---------------------------------------------------------------------------
// Built-in tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    fn rat(n: i64) -> Rational {
        Rational::from_i64(n)
    }

    fn big_rat(n: &str) -> Rational {
        let ten = ExactInt::from_i64(10);
        let mut acc = ExactInt::zero();
        for byte in n.bytes() {
            acc = acc.mul(&ten).add(&ExactInt::from_i64((byte - b'0') as i64));
        }
        Rational::from_exact_int(acc)
    }

    fn form(constant: Rational, terms: &[(&str, Rational)]) -> Form {
        let mut map = BTreeMap::new();
        for (atom, coeff) in terms {
            map.insert(atom.to_string(), coeff.clone());
        }
        Form::from_parts(constant, map)
    }

    fn system(target: Form, facts: Vec<Form>) -> System {
        System::from_parts(target, facts, None).expect("system")
    }

    fn solve_ok(system: &System, algorithm: Algorithm) -> (ScaledSolution, SolveStats) {
        solve_system(system, algorithm, false, Limits::default()).expect("solvable")
    }

    #[test]
    fn markowitz_solves_small_rational_and_integer_systems() {
        // target = 7a - b = (6/5)(2a + 3b) + (23/5)(a - b).
        let target = form(Rational::zero(), &[("a", rat(7)), ("b", rat(-1))]);
        let facts = vec![
            form(Rational::zero(), &[("a", rat(2)), ("b", rat(3))]),
            form(Rational::zero(), &[("a", rat(1)), ("b", rat(-1))]),
        ];
        let sys = system(target, facts);
        for alg in [
            Algorithm::Markowitz,
            Algorithm::Bareiss,
            Algorithm::Modular,
            Algorithm::Dense,
            Algorithm::Auto,
        ] {
            let (sol, stats) = solve_ok(&sys, alg);
            assert_eq!(sol.scale, ExactInt::from_i64(5), "{alg:?}");
            assert_eq!(
                sol.coeffs,
                vec![ExactInt::from_i64(6), ExactInt::from_i64(23)]
            );
            assert_eq!(stats.blocks, 1);
            verify_forms_identity(&sys.target, &sys.facts, &sol.scale, &sol.coeffs)
                .expect("identity");
        }
        // Integer solution: 1*(2a+b) + 1*(a+3b) = 3a + 4b.
        let target = form(Rational::zero(), &[("a", rat(3)), ("b", rat(4))]);
        let facts = vec![
            form(Rational::zero(), &[("a", rat(2)), ("b", rat(1))]),
            form(Rational::zero(), &[("a", rat(1)), ("b", rat(3))]),
        ];
        let sys = system(target, facts);
        let (sol, _) = solve_ok(&sys, Algorithm::Auto);
        assert_eq!(sol.scale, ExactInt::one());
        assert_eq!(
            sol.coeffs,
            vec![ExactInt::from_i64(1), ExactInt::from_i64(1)]
        );
    }

    #[test]
    fn all_exact_paths_agree_on_a_medium_sparse_system() {
        let n = 20usize;
        let mut facts = Vec::new();
        for i in 0..n {
            let mut terms = vec![
                (format!("x{}", i), rat(2)),
                (format!("x{}", (i + 1) % n), rat(-1)),
            ];
            // add a few long-range sparse entries while keeping integral coefficients
            if i % 5 == 0 {
                terms.push((format!("x{}", (i + 7) % n), rat(1)));
            }
            let refs: Vec<(&str, Rational)> = terms
                .iter()
                .map(|(name, coeff)| (name.as_str(), coeff.clone()))
                .collect();
            facts.push(form(Rational::zero(), &refs));
        }
        // Build target as sum of all facts with small integer coefficients.
        let mut target_terms: BTreeMap<String, Rational> = BTreeMap::new();
        for (i, fact) in facts.iter().enumerate() {
            let coeff = if i % 3 == 0 { rat(-2) } else { rat(1) };
            for (atom, value) in &fact.terms {
                add_term(&mut target_terms, atom, value.mul(&coeff));
            }
        }
        let target = Form::from_parts(Rational::zero(), target_terms);
        let sys = system(target, facts);
        let mut reference: Option<(ExactInt, Vec<ExactInt>)> = None;
        for alg in [
            Algorithm::Markowitz,
            Algorithm::Bareiss,
            Algorithm::Modular,
            Algorithm::Auto,
        ] {
            let (sol, stats) = solve_ok(&sys, alg);
            verify_forms_identity(&sys.target, &sys.facts, &sol.scale, &sol.coeffs)
                .expect("verify");
            match &reference {
                None => reference = Some((sol.scale.clone(), sol.coeffs.clone())),
                Some((scale, coeffs)) => {
                    assert_eq!(&sol.scale, scale, "{alg:?} scale");
                    assert_eq!(&sol.coeffs, coeffs, "{alg:?} coeffs");
                }
            }
            if matches!(alg, Algorithm::Modular) {
                assert_eq!(stats.solver, "modular");
            }
        }
    }

    #[test]
    fn block_decomposition_solves_independent_blocks() {
        let target = form(
            Rational::zero(),
            &[
                ("a0", rat(4)),
                ("a1", rat(7)),
                ("b0", rat(8)),
                ("b1", rat(14)),
            ],
        );
        let facts = vec![
            form(Rational::zero(), &[("a0", rat(2)), ("a1", rat(1))]),
            form(Rational::zero(), &[("a0", rat(1)), ("a1", rat(3))]),
            form(Rational::zero(), &[("b0", rat(2)), ("b1", rat(1))]),
            form(Rational::zero(), &[("b0", rat(1)), ("b1", rat(3))]),
        ];
        let sys = system(target, facts);
        let (sol, stats) = solve_ok(&sys, Algorithm::Auto);
        assert_eq!(stats.blocks, 2);
        assert_eq!(sol.scale, ExactInt::one());
        assert_eq!(
            sol.coeffs,
            vec![
                ExactInt::from_i64(1),
                ExactInt::from_i64(2),
                ExactInt::from_i64(2),
                ExactInt::from_i64(4)
            ]
        );
    }

    #[test]
    fn inconsistent_and_out_of_span_systems_are_refused_exactly() {
        let facts = vec![
            form(Rational::zero(), &[("x", rat(4))]),
            form(Rational::zero(), &[("y", rat(2))]),
        ];
        let target = form(Rational::zero(), &[("x", rat(1)), ("z", rat(1))]);
        let sys = system(target, facts);
        for alg in [Algorithm::Markowitz, Algorithm::Bareiss, Algorithm::Auto] {
            let refused = solve_system(&sys, alg, false, Limits::default());
            assert!(
                matches!(refused, Err(Refusal::Inconsistent { .. })),
                "{alg:?}: {refused:?}"
            );
        }
        // Contradictory equations: x-column and y-column impose
        // lambda0 + 2*lambda1 = 1 and lambda0 + 2*lambda1 = 0.
        let facts = vec![
            form(Rational::zero(), &[("x", rat(1)), ("y", rat(1))]),
            form(Rational::zero(), &[("x", rat(2)), ("y", rat(2))]),
        ];
        let target = form(Rational::zero(), &[("x", rat(1))]);
        let sys = system(target, facts);
        let refused = solve_system(&sys, Algorithm::Markowitz, false, Limits::default());
        assert!(
            matches!(refused, Err(Refusal::Inconsistent { .. })),
            "{refused:?}"
        );
    }

    #[test]
    fn nonintegral_solution_is_refused_only_when_integrality_is_required() {
        let facts = vec![form(Rational::zero(), &[("a", rat(2))])];
        let target = form(Rational::zero(), &[("a", rat(1))]);
        let sys = system(target, facts);
        let (sol, _) = solve_ok(&sys, Algorithm::Auto);
        assert_eq!(sol.scale, ExactInt::from_i64(2));
        assert_eq!(sol.coeffs, vec![ExactInt::one()]);
        let refused = solve_system(&sys, Algorithm::Auto, true, Limits::default());
        assert_eq!(
            refused.unwrap_err(),
            Refusal::NonIntegral {
                denominator: ExactInt::from_i64(2)
            }
        );
    }

    #[test]
    fn exhausted_limits_are_typed_refusals() {
        let facts = vec![
            form(Rational::zero(), &[("a", rat(2)), ("b", rat(1))]),
            form(Rational::zero(), &[("a", rat(1)), ("b", rat(3))]),
        ];
        let target = form(Rational::zero(), &[("a", rat(3)), ("b", rat(4))]);
        let sys = system(target, facts);
        let limits = Limits {
            max_eliminations: 0,
            ..Limits::default()
        };
        let refused = solve_system(&sys, Algorithm::Markowitz, false, limits);
        assert!(
            matches!(refused, Err(Refusal::Exhausted { .. })),
            "{refused:?}"
        );
        // A single-prime modular run on a large-coefficient rational system is
        // exhausted rather than accepting an unverified residue.
        let facts = vec![form(
            Rational::zero(),
            &[(
                "a",
                big_rat(
                    "1000000000000000000000000000000000000000000000000000000000000000000000001",
                ),
            )],
        )];
        let target = form(Rational::zero(), &[("a", rat(1))]);
        let sys = system(target, facts);
        let limits = Limits {
            max_primes: 1,
            ..Limits::default()
        };
        let refused = solve_system(&sys, Algorithm::Modular, false, limits);
        assert!(
            matches!(refused, Err(Refusal::Exhausted { .. })),
            "{refused:?}"
        );
    }

    #[test]
    fn certificate_roundtrip_and_adversarial_tamper_refused() {
        let facts = vec![form(Rational::zero(), &[("a", rat(2))])];
        let target = form(Rational::zero(), &[("a", rat(1))]);
        let sys = system(target, facts);
        let (sol, _) = solve_ok(&sys, Algorithm::Auto);
        let text = certificate_text(&sys.target, &sys.facts, &sol.scale, &sol.coeffs);
        let verified = verify_certificate_text(&text, Some(&sys)).expect("verify");
        assert_eq!(verified.facts, 1);
        assert_eq!(verified.residual_rows, sys.matrix.rows);
        // Wrong coefficient with resealed digest.
        let tampered = text.replace("coeff=f0 1\n", "coeff=f0 2\n");
        let payload = &tampered[..tampered.rfind("digest=").unwrap()];
        let digest = sha256_hex(payload.as_bytes());
        let resealed = format!("{payload}digest=sha256:{digest}\n");
        let refused = verify_certificate_text(&resealed, Some(&sys));
        assert!(
            matches!(refused, Err(Refusal::VerificationFailed { .. })),
            "{refused:?}"
        );
        // Digest tamper.
        let bad_digest = text.replace("digest=sha256:", "digest=sha256:0");
        let refused = verify_certificate_text(&bad_digest, Some(&sys));
        assert!(
            matches!(
                refused,
                Err(Refusal::Malformed { .. }) | Err(Refusal::DigestMismatch { .. })
            ),
            "{refused:?}"
        );
        // Dimension mismatch in system dims.
        let text_sys = format!(
            "{}\n{}\ndims=2x2\ntarget {}\nfact=f0 {}\n",
            SYSTEM_HEADER,
            SYSTEM_CLAIM,
            sys.target.canonical_token(),
            sys.facts[0].canonical_token()
        );
        let refused = parse_system(&text_sys);
        assert!(
            matches!(refused, Err(Refusal::DimensionMismatch { .. })),
            "{refused:?}"
        );
    }

    #[test]
    fn construction_context_consumer_records_state_and_refuses_missing_capability() {
        let facts = vec![form(Rational::zero(), &[("a", rat(2))])];
        let target = form(Rational::zero(), &[("a", rat(1))]);
        let sys = system(target, facts);
        let limits = Limits::default();
        let expected = solve_system(&sys, Algorithm::Auto, false, limits).expect("baseline solve");
        let mut ctx = ConstructionContext::development_with(&[CacheCapability::AdaptiveExactSolve]);
        let in_ctx = solve_system_in_context(&mut ctx, &sys, Algorithm::Auto, false, limits)
            .expect("capability permitted")
            .expect("solve succeeds");
        assert_eq!(in_ctx.0.residual_rows, expected.0.residual_rows);
        assert_eq!(in_ctx.1.solver, expected.1.solver);
        assert_eq!(ctx.summary().dependency_nodes, 3);
        assert_eq!(ctx.summary().residual_discharged, 1);
        assert!(ctx.summary().digest.len() == 64);
        let mut denied = ConstructionContext::development_with(&[]);
        let refusal = solve_system_in_context(&mut denied, &sys, Algorithm::Auto, false, limits)
            .expect_err("capability must be refused");
        assert_eq!(refusal.code(), "ConstructionCapabilityRefused");
        assert!(denied.residual_state().entries().is_empty());
    }

    #[test]
    fn sha256_known_vector() {
        assert_eq!(
            sha256_hex(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }
}

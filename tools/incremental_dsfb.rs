//! Incremental DSFB residual intelligence for exact sparse linear certificates
//! (T11.116.12 / XCII.734).
//!
//! This is a standalone prototype under `tools/`, paralleling
//! `tools/sparse_linear_cert.rs` and `src/tools/arith_derive/linear_certificate.rs`.
//! It keeps task-local exact algebraic state while relationship rows are added:
//!
//! * incremental reduced row-echelon (RREF) rank/basis updates with exact
//!   rational arithmetic;
//! * incremental right-nullspace restriction
//!   `Null(A + r^T) = {N z : r^T N z = 0}`;
//! * sparse target-residual propagation `res <- res - res[p] * R_new`;
//! * obstruction-indexed candidate selection: a candidate row `r^T` is scored
//!   by `r^T v` against the current exact obstruction witness `v` (`A v = 0`,
//!   `e^T v = 1`) and a candidate with `r^T v = 0` is rejected before any row
//!   reduction or solve;
//! * dependency-directed partial recomputation (only basis rows, nullspace
//!   vectors and residual entries affected by the new pivot are updated) and
//!   cost-aware deterministic candidate scheduling (`input`, `cost`, `effect`,
//!   `ratio`);
//! * exact certificate extraction from the incremental basis combinations and
//!   exact final verification of every accepted certificate against the
//!   original full system (base facts plus accepted relationship rows), both as
//!   a scaled form identity over QQ and as a sparse matrix residual.
//!
//! Every intermediate state is task-local: there is no global mutable state,
//! no cache shared between invocations and no cross-task relationship memory.
//! Output order and candidate tie-breaking are deterministic.
//!
//! Inputs:
//! * base system: canonical `tekmerion-sparse-system/v1` (same grammar as
//!   `tools/sparse_linear_cert.rs`, LF-only, strict forms);
//! * candidate file: canonical `tekmerion-incremental-candidates/v1`:
//!
//! ```text
//! tekmerion-incremental-candidates/v1
//! claim=obstruction-directed-relationships
//! count=2
//! candidate=c0 cost=1 0/1 x=1/1
//! candidate=c1 cost=7 0/1 y=-1/1 x=1/1
//! ```
//!
//! The tool is not a proved checker and makes no coverage, reserve, HOL Light
//! or kernel speed claim.  It does not read human proof files.

#![allow(dead_code)]

#[path = "../src/tools/arith_derive/exact_int.rs"]
mod exact_int;

#[path = "../src/tools/construction_context.rs"]
mod construction_context;

use construction_context::{CacheCapability, ConstructionContext, ContextRefusal};

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::time::Instant;

use exact_int::ExactInt;

pub const SYSTEM_HEADER: &str = "tekmerion-sparse-system/v1";
pub const SYSTEM_CLAIM: &str = "claim=A-transpose-lambda-e";
pub const CANDIDATE_HEADER: &str = "tekmerion-incremental-candidates/v1";
pub const CANDIDATE_CLAIM: &str = "claim=obstruction-directed-relationships";
pub const CERT_HEADER: &str = "tekmerion-native-arith-cert/v1";
pub const CERT_CLAIM: &str = "claim=scaled-linear-identity";
pub const SEMANTICS_HEADER: &str = "tekmerion-dsfb-semantics/v1";
pub const SEMANTICS_CLAIM: &str = "claim=declared-machine-semantics";
pub const RELATIONSHIP_HEADER: &str = "tekmerion-dsfb-relationships/v1";
pub const RELATIONSHIP_CLAIM: &str = "claim=obstruction-directed-relationship-candidates";
pub const MAX_ATOM_LEN: usize = 128;

// ---------------------------------------------------------------------------
// Exact rationals and forms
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

    pub fn neg(&self) -> Rational {
        Rational {
            num: self.num.neg(),
            den: self.den.clone(),
        }
    }

    pub fn abs(&self) -> Rational {
        if self.num.is_negative() {
            self.neg()
        } else {
            self.clone()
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

    fn cmp_exact(&self, other: &Rational) -> std::cmp::Ordering {
        self.num.mul(&other.den).cmp(&other.num.mul(&self.den))
    }

    /// Exact comparison of `|self| / left_weight` and `|other| / right_weight`.
    fn cmp_abs_ratio(
        &self,
        self_weight: u64,
        other: &Rational,
        other_weight: u64,
    ) -> std::cmp::Ordering {
        let lhs = self.num.abs().mul(&ExactInt::from_i64(other_weight as i64));
        let rhs = other.num.abs().mul(&ExactInt::from_i64(self_weight as i64));
        // Compare lhs/self.den vs rhs/other.den.
        let left = lhs.mul(&other.den);
        let right = rhs.mul(&self.den);
        left.cmp(&right)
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

// ---------------------------------------------------------------------------
// Refusals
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
        witness: String,
    },
    Obstructed {
        detail: String,
        witness: String,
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
            Refusal::Obstructed { .. } => "obstructed",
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
                write!(f, "unsupported header: {found:?}")
            }
            Refusal::UnsupportedClaim { found } => {
                write!(f, "unsupported claim: {found:?}")
            }
            Refusal::Malformed { line, detail } => {
                write!(f, "malformed line {line}: {detail}")
            }
            Refusal::NonCanonical { detail } => write!(f, "non-canonical: {detail}"),
            Refusal::DigestMismatch { declared, computed } => {
                write!(
                    f,
                    "digest mismatch: declared={declared} computed={computed}"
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
                "dimension mismatch: expected {expected_rows}x{expected_cols}, \
                 got {actual_rows}x{actual_cols}: {detail}"
            ),
            Refusal::Inconsistent { detail, witness } => {
                write!(f, "inconsistent: {detail}; {witness}")
            }
            Refusal::Obstructed { detail, witness } => {
                write!(f, "obstructed: {detail}; {witness}")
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

fn malformed(line: usize, detail: impl Into<String>) -> Refusal {
    Refusal::Malformed {
        line,
        detail: detail.into(),
    }
}

// ---------------------------------------------------------------------------
// Strict parsing helpers
// ---------------------------------------------------------------------------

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
    let bad = |detail: String| malformed(line, detail);
    let Some((constant_token, term_tokens)) = tokens.split_first() else {
        return Err(bad("form has no constant token".to_string()));
    };
    let constant =
        parse_rational(constant_token).map_err(|detail| bad(format!("constant: {detail}")))?;
    let mut terms = BTreeMap::new();
    let mut previous: Option<&str> = None;
    for token in term_tokens {
        let mut pieces = token.split('=');
        let atom = pieces.next().unwrap_or("");
        let rat_token = pieces
            .next()
            .ok_or_else(|| bad(format!("term is not atom=rational: {token:?}")))?;
        if pieces.next().is_some() {
            return Err(bad(format!("term has extra '=': {token:?}")));
        }
        if !valid_atom(atom) {
            return Err(bad(format!("invalid atom {atom:?}")));
        }
        if let Some(prev) = previous {
            if prev == atom {
                return Err(bad(format!("duplicate atom {atom}")));
            }
            if prev > atom {
                return Err(bad(format!(
                    "atoms are not in canonical ascending order: {prev} then {atom}"
                )));
            }
        }
        previous = Some(atom);
        let coeff =
            parse_rational(rat_token).map_err(|detail| bad(format!("atom {atom}: {detail}")))?;
        if coeff.is_zero() {
            return Err(bad(format!(
                "zero coefficient for atom {atom} must be omitted"
            )));
        }
        terms.insert(atom.to_string(), coeff);
    }
    Ok(Form::from_parts(constant, terms))
}

fn form_from_line(line_text: &str, prefix: &str, line: usize) -> Result<Form, Refusal> {
    let bad = |detail: String| malformed(line, detail);
    if line_text.contains('\t') || line_text.contains("  ") || line_text.ends_with(' ') {
        return Err(bad("form line has non-canonical whitespace".to_string()));
    }
    let rest = line_text
        .strip_prefix(prefix)
        .ok_or_else(|| bad(format!("expected prefix {prefix:?}")))?;
    if rest.is_empty() {
        return Err(bad("form line has no form".to_string()));
    }
    let tokens: Vec<&str> = rest.split(' ').collect();
    parse_form_tokens(&tokens, line)
}

fn check_lf_document(text: &str, min_lines: usize) -> Result<Vec<&str>, Refusal> {
    if text.is_empty() {
        return Err(malformed(1, "empty input"));
    }
    if text.contains('\r') {
        return Err(malformed(
            1,
            "carriage return is not permitted (canonical format is LF-only)",
        ));
    }
    if !text.ends_with('\n') {
        return Err(malformed(1, "missing trailing newline"));
    }
    let body = &text[..text.len() - 1];
    let lines: Vec<&str> = body.split('\n').collect();
    for (index, line) in lines.iter().enumerate() {
        if line.is_empty() {
            return Err(malformed(index + 1, "blank line"));
        }
    }
    if lines.len() < min_lines {
        return Err(malformed(
            lines.len(),
            format!("document is too short ({} lines)", lines.len()),
        ));
    }
    Ok(lines)
}

// ---------------------------------------------------------------------------
// Base system and candidate file
// ---------------------------------------------------------------------------

#[derive(Clone, Debug)]
pub struct ParsedBase {
    pub target: Form,
    pub facts: Vec<Form>,
    pub base_atoms: Vec<String>,
    pub base_include_constant: bool,
}

impl ParsedBase {
    pub fn from_parts(
        target: Form,
        facts: Vec<Form>,
        declared_dims: Option<(usize, usize)>,
    ) -> Result<ParsedBase, Refusal> {
        let mut atom_set: BTreeSet<String> = BTreeSet::new();
        let mut include_constant = !target.constant.is_zero();
        for (atom, coeff) in target.terms() {
            if !coeff.is_zero() {
                atom_set.insert(atom.clone());
            }
        }
        for fact in &facts {
            if !fact.constant.is_zero() {
                include_constant = true;
            }
            for (atom, coeff) in fact.terms() {
                if !coeff.is_zero() {
                    atom_set.insert(atom.clone());
                }
            }
        }
        let base_atoms: Vec<String> = atom_set.into_iter().collect();
        let columns = base_atoms.len() + usize::from(include_constant);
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
        Ok(ParsedBase {
            target,
            facts,
            base_atoms,
            base_include_constant: include_constant,
        })
    }
}

pub fn parse_system(text: &str) -> Result<ParsedBase, Refusal> {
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
        .ok_or_else(|| malformed(3, "expected dims=<facts>x<columns>"))?;
    let mut dim_parts = dims_token.split('x');
    let rows_token = dim_parts.next().unwrap_or("");
    let cols_token = dim_parts.next().unwrap_or("");
    if dim_parts.next().is_some() {
        return Err(malformed(3, "dims has extra 'x'"));
    }
    let declared_rows =
        parse_usize_canonical(rows_token, "dims rows").map_err(|detail| malformed(3, detail))?;
    let declared_cols =
        parse_usize_canonical(cols_token, "dims columns").map_err(|detail| malformed(3, detail))?;
    if !lines[3].starts_with("target ") {
        return Err(malformed(4, "expected target <form>"));
    }
    let target = form_from_line(lines[3], "target ", 4)?;
    let mut facts = Vec::new();
    for (offset, line) in lines[4..].iter().enumerate() {
        let prefix = format!("fact=f{offset} ");
        let line_number = 5 + offset;
        if !line.starts_with(&prefix) {
            return Err(malformed(line_number, format!("expected {prefix:?} line")));
        }
        facts.push(form_from_line(line, &prefix, line_number)?);
    }
    if facts.is_empty() {
        return Err(malformed(5, "system has no fact lines"));
    }
    ParsedBase::from_parts(target, facts, Some((declared_rows, declared_cols)))
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Candidate {
    pub index: usize,
    pub cost: u64,
    pub form: Form,
}

impl Candidate {
    pub fn id(&self) -> String {
        format!("c{}", self.index)
    }
}

pub fn parse_candidates(text: &str) -> Result<Vec<Candidate>, Refusal> {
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
        .ok_or_else(|| malformed(3, "expected count=<n>"))?;
    let declared_count = parse_usize_canonical(count_token, "candidate count")
        .map_err(|detail| malformed(3, detail))?;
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
        let bad = |detail: String| malformed(line_number, detail);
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
        candidates.push(Candidate { index, cost, form });
    }
    Ok(candidates)
}

// ---------------------------------------------------------------------------
// Column universe and sparse rows
// ---------------------------------------------------------------------------

pub type Row = BTreeMap<usize, Rational>;

#[derive(Clone, Debug)]
pub struct Universe {
    pub atoms: Vec<String>,
    pub include_constant: bool,
    pub cols: usize,
    atom_index: BTreeMap<String, usize>,
}

impl Universe {
    pub fn build(base: &ParsedBase, candidates: &[Candidate]) -> Universe {
        let mut atom_set: BTreeSet<String> = base.base_atoms.iter().cloned().collect();
        let mut include_constant = base.base_include_constant;
        for candidate in candidates {
            if !candidate.form.constant.is_zero() {
                include_constant = true;
            }
            for atom in candidate.form.terms().keys() {
                atom_set.insert(atom.clone());
            }
        }
        let atoms: Vec<String> = atom_set.into_iter().collect();
        let cols = atoms.len() + usize::from(include_constant);
        let atom_index = atoms
            .iter()
            .enumerate()
            .map(|(i, atom)| (atom.clone(), i))
            .collect();
        Universe {
            atoms,
            include_constant,
            cols,
            atom_index,
        }
    }

    pub fn row_of_form(&self, form: &Form) -> Row {
        let mut row = Row::new();
        for (atom, coeff) in form.terms() {
            if coeff.is_zero() {
                continue;
            }
            if let Some(&col) = self.atom_index.get(atom) {
                row.insert(col, coeff.clone());
            }
        }
        if self.include_constant && !form.constant.is_zero() {
            row.insert(self.atoms.len(), form.constant.clone());
        }
        row
    }

    pub fn column_name(&self, col: usize) -> String {
        if col < self.atoms.len() {
            self.atoms[col].clone()
        } else {
            "const".to_string()
        }
    }

    pub fn render_row(&self, row: &Row) -> String {
        if row.is_empty() {
            return "0".to_string();
        }
        let mut parts = Vec::new();
        for (col, value) in row {
            parts.push(format!(
                "{}={}",
                self.column_name(*col),
                value.canonical_token()
            ));
        }
        parts.join(" ")
    }
}

/// Subtract `factor * src` from `dst`; returns the number of term updates
/// performed (used only for honest operation accounting).
fn sub_scaled(dst: &mut Row, src: &Row, factor: &Rational) -> u64 {
    if factor.is_zero() {
        return 0;
    }
    let mut terms = 0u64;
    for (col, value) in src {
        let term = factor.mul(value);
        let previous = dst.remove(col).unwrap_or_default();
        let updated = previous.sub(&term);
        if !updated.is_zero() {
            dst.insert(*col, updated);
        }
        terms += 1;
    }
    terms
}

/// Sparse dot product and a deterministic work count (number of lookups in the
/// smaller support).
fn row_dot(a: &Row, b: &Row) -> (Rational, u64) {
    let (small, large) = if a.len() <= b.len() { (a, b) } else { (b, a) };
    let mut total = Rational::zero();
    for (col, value) in small {
        if let Some(other) = large.get(col) {
            total = total.add(&value.mul(other));
        }
    }
    (total, small.len() as u64)
}

fn scaled_row(row: &Row, factor: &Rational) -> Row {
    let mut out = Row::new();
    if factor.is_zero() {
        return out;
    }
    for (col, value) in row {
        let scaled = value.mul(factor);
        if !scaled.is_zero() {
            out.insert(*col, scaled);
        }
    }
    out
}

fn add_scaled_row(dst: &mut Row, src: &Row, factor: &Rational) -> u64 {
    if factor.is_zero() {
        return 0;
    }
    let mut terms = 0u64;
    for (col, value) in src {
        let term = factor.mul(value);
        let previous = dst.remove(col).unwrap_or_default();
        let updated = previous.add(&term);
        if !updated.is_zero() {
            dst.insert(*col, updated);
        }
        terms += 1;
    }
    terms
}

// ---------------------------------------------------------------------------
// Operation accounting
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Ops {
    pub row_reductions: u64,
    pub reduce_terms: u64,
    pub basis_updates: u64,
    pub basis_update_terms: u64,
    pub combo_updates: u64,
    pub combo_update_terms: u64,
    pub nullspace_updates: u64,
    pub nullspace_update_terms: u64,
    pub residual_updates: u64,
    pub residual_update_terms: u64,
    pub candidate_scores: u64,
    pub dot_terms: u64,
    pub candidates_rejected_irrelevant: u64,
    pub candidates_accepted: u64,
    pub certificate_extractions: u64,
    pub extraction_terms: u64,
    pub exact_verifications: u64,
    pub full_recomputes: u64,
    pub witness_checks: u64,
}

impl Ops {
    pub fn total_terms(&self) -> u64 {
        self.reduce_terms
            + self.basis_update_terms
            + self.combo_update_terms
            + self.nullspace_update_terms
            + self.residual_update_terms
            + self.dot_terms
            + self.extraction_terms
    }

    pub fn merge_from(&mut self, other: &Ops) {
        self.row_reductions += other.row_reductions;
        self.reduce_terms += other.reduce_terms;
        self.basis_updates += other.basis_updates;
        self.basis_update_terms += other.basis_update_terms;
        self.combo_updates += other.combo_updates;
        self.combo_update_terms += other.combo_update_terms;
        self.nullspace_updates += other.nullspace_updates;
        self.nullspace_update_terms += other.nullspace_update_terms;
        self.residual_updates += other.residual_updates;
        self.residual_update_terms += other.residual_update_terms;
        self.candidate_scores += other.candidate_scores;
        self.dot_terms += other.dot_terms;
        self.candidates_rejected_irrelevant += other.candidates_rejected_irrelevant;
        self.candidates_accepted += other.candidates_accepted;
        self.certificate_extractions += other.certificate_extractions;
        self.extraction_terms += other.extraction_terms;
        self.exact_verifications += other.exact_verifications;
        self.full_recomputes += other.full_recomputes;
        self.witness_checks += other.witness_checks;
    }
}

// ---------------------------------------------------------------------------
// Incremental exact RREF / nullspace state
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BasisRow {
    pub pivot: usize,
    pub row: Row,
    pub combo: BTreeMap<usize, Rational>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KernelVec {
    pub lead: usize,
    pub vector: Row,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AddStatus {
    Independent {
        pivot: usize,
        rank: usize,
        nullspace_dim: usize,
    },
    Dependent {
        combo: BTreeMap<usize, Rational>,
    },
}

impl AddStatus {
    pub fn kind(&self) -> &'static str {
        match self {
            AddStatus::Independent { .. } => "independent",
            AddStatus::Dependent { .. } => "dependent",
        }
    }
}

#[derive(Clone, Debug)]
pub struct IncrementalState {
    pub cols: usize,
    pub basis: Vec<BasisRow>,
    pub nullspace: Vec<KernelVec>,
    pub target_residual: Row,
    pub original_rows: Vec<Row>,
    pub ops: Ops,
    pub version: u64,
}

impl IncrementalState {
    pub fn empty(cols: usize, target_row: &Row) -> IncrementalState {
        let mut nullspace = Vec::with_capacity(cols);
        for col in 0..cols {
            let mut vector = Row::new();
            vector.insert(col, Rational::one());
            nullspace.push(KernelVec { lead: col, vector });
        }
        IncrementalState {
            cols,
            basis: Vec::new(),
            nullspace,
            target_residual: target_row.clone(),
            original_rows: Vec::new(),
            ops: Ops::default(),
            version: 0,
        }
    }

    pub fn rank(&self) -> usize {
        self.basis.len()
    }

    pub fn nullspace_dim(&self) -> usize {
        self.nullspace.len()
    }

    pub fn target_in_span(&self) -> bool {
        self.target_residual.is_empty()
    }

    /// Append an original row (base fact or accepted relationship) and update
    /// the exact RREF basis, right nullspace and target residual incrementally.
    pub fn add_original_row(&mut self, row: Row) -> AddStatus {
        let index = self.original_rows.len();
        self.original_rows.push(row.clone());
        self.insert_row_at(index, &row)
    }

    fn insert_row_at(&mut self, index: usize, row: &Row) -> AddStatus {
        self.ops.row_reductions += 1;
        let mut residue = row.clone();
        let mut factors: Vec<(usize, Rational)> = Vec::new();
        for (bi, basis_row) in self.basis.iter().enumerate() {
            if let Some(value) = residue.get(&basis_row.pivot).cloned() {
                if !value.is_zero() {
                    self.ops.reduce_terms += sub_scaled(&mut residue, &basis_row.row, &value);
                    factors.push((bi, value));
                }
            }
        }
        if residue.is_empty() {
            let mut combo: BTreeMap<usize, Rational> = BTreeMap::new();
            for (bi, factor) in &factors {
                let terms = add_scaled_row(&mut combo, &self.basis[*bi].combo, factor);
                self.ops.combo_update_terms += terms;
            }
            self.ops.combo_updates += 1;
            return AddStatus::Dependent { combo };
        }
        let pivot = *residue.keys().next().expect("nonempty residue");
        let pivot_value = residue
            .get(&pivot)
            .cloned()
            .expect("pivot coordinate present");
        let inverse = Rational::one()
            .div(&pivot_value)
            .expect("nonzero pivot value");
        let new_row = scaled_row(&residue, &inverse);
        let mut new_combo: BTreeMap<usize, Rational> = BTreeMap::new();
        new_combo.insert(index, inverse.clone());
        for (bi, factor) in &factors {
            let scaled_factor = factor.neg().mul(&inverse);
            let terms = add_scaled_row(&mut new_combo, &self.basis[*bi].combo, &scaled_factor);
            self.ops.combo_update_terms += terms;
        }
        self.ops.combo_updates += 1;

        // Dependency-directed RREF update: only basis rows containing the new
        // pivot column are touched.
        for basis_row in self.basis.iter_mut() {
            if let Some(value) = basis_row.row.get(&pivot).cloned() {
                if !value.is_zero() {
                    self.ops.basis_updates += 1;
                    self.ops.basis_update_terms += sub_scaled(&mut basis_row.row, &new_row, &value);
                    self.ops.combo_updates += 1;
                    self.ops.combo_update_terms +=
                        sub_scaled(&mut basis_row.combo, &new_combo, &value);
                }
            }
        }
        let position = self
            .basis
            .iter()
            .position(|basis_row| basis_row.pivot > pivot)
            .unwrap_or(self.basis.len());
        self.basis.insert(
            position,
            BasisRow {
                pivot,
                row: new_row.clone(),
                combo: new_combo,
            },
        );

        // Nullspace restriction: Null(A + r^T) = {N z : r^T N z = 0}.
        // Since N is canonical, `new_row[lead]` is exactly r^T N_lead / r^T N_pivot.
        let pivot_index = self
            .nullspace
            .iter()
            .position(|kernel| kernel.lead == pivot)
            .expect("pivot was previously a free column");
        let pivot_vector = self.nullspace[pivot_index].vector.clone();
        let old_nullspace = std::mem::take(&mut self.nullspace);
        let mut new_nullspace = Vec::with_capacity(old_nullspace.len().saturating_sub(1));
        for (j, kernel) in old_nullspace.into_iter().enumerate() {
            if j == pivot_index {
                continue;
            }
            let factor = new_row.get(&kernel.lead).cloned().unwrap_or_default();
            let mut vector = kernel.vector;
            if !factor.is_zero() {
                self.ops.nullspace_updates += 1;
                self.ops.nullspace_update_terms += sub_scaled(&mut vector, &pivot_vector, &factor);
            }
            new_nullspace.push(KernelVec {
                lead: kernel.lead,
                vector,
            });
        }
        self.nullspace = new_nullspace;

        // Sparse residual propagation: only if the residual has a value at the
        // new pivot does it change.
        if let Some(value) = self.target_residual.get(&pivot).cloned() {
            if !value.is_zero() {
                self.ops.residual_updates += 1;
                self.ops.residual_update_terms +=
                    sub_scaled(&mut self.target_residual, &new_row, &value);
            }
        }
        self.version += 1;
        AddStatus::Independent {
            pivot,
            rank: self.basis.len(),
            nullspace_dim: self.nullspace.len(),
        }
    }

    /// Deterministic obstruction witness `v` with `A v = 0`, `e^T v = 1`.
    /// The lowest free-column basis vector with nonzero target dot is used.
    pub fn obstruction_witness(&self) -> Option<Witness> {
        for kernel in &self.nullspace {
            if let Some(dot) = self.target_residual.get(&kernel.lead).cloned() {
                if !dot.is_zero() {
                    let inverse = Rational::one().div(&dot).expect("nonzero target dot");
                    let vector = scaled_row(&kernel.vector, &inverse);
                    return Some(Witness {
                        lead: kernel.lead,
                        vector,
                        target_dot: Rational::one(),
                    });
                }
            }
        }
        None
    }

    pub fn extract_lambda(&mut self, target_row: &Row) -> Result<Vec<Rational>, Refusal> {
        let mut remainder = target_row.clone();
        let mut coefficients = vec![Rational::zero(); self.basis.len()];
        for (bi, basis_row) in self.basis.iter().enumerate() {
            if let Some(value) = remainder.get(&basis_row.pivot).cloned() {
                if !value.is_zero() {
                    self.ops.extraction_terms += sub_scaled(&mut remainder, &basis_row.row, &value);
                    coefficients[bi] = value;
                }
            }
        }
        if !remainder.is_empty() {
            return Err(Refusal::Inconsistent {
                detail: format!(
                    "target remainder is nonzero after basis reduction: {}",
                    remainder.len()
                ),
                witness: String::new(),
            });
        }
        let mut lambda = vec![Rational::zero(); self.original_rows.len()];
        for (bi, coefficient) in coefficients.iter().enumerate() {
            if coefficient.is_zero() {
                continue;
            }
            for (index, value) in &self.basis[bi].combo {
                let contribution = coefficient.mul(value);
                lambda[*index] = lambda[*index].add(&contribution);
                self.ops.extraction_terms += 1;
            }
        }
        self.ops.certificate_extractions += 1;
        Ok(lambda)
    }

    /// Recompute rank/nullspace/residual from scratch from `original_rows`.
    pub fn full_recompute(cols: usize, target_row: &Row, rows: &[Row]) -> IncrementalState {
        let mut state = IncrementalState::empty(cols, target_row);
        for row in rows {
            state.add_original_row(row.clone());
        }
        state.ops.full_recomputes += 1;
        state
    }

    pub fn equivalent_state(&self, other: &IncrementalState) -> bool {
        self.cols == other.cols
            && self.basis == other.basis
            && self.nullspace == other.nullspace
            && self.target_residual == other.target_residual
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Witness {
    pub lead: usize,
    pub vector: Row,
    pub target_dot: Rational,
}

impl Witness {
    pub fn render(&self, universe: &Universe) -> String {
        format!(
            "v = {} ; e^T v = {}",
            universe.render_row(&self.vector),
            self.target_dot.canonical_token()
        )
    }

    /// Independent exact check `A v = 0`, `e^T v = 1`.
    pub fn satisfies(&self, rows: &[Row], target_row: &Row) -> bool {
        if row_dot(target_row, &self.vector).0 != self.target_dot {
            return false;
        }
        rows.iter()
            .all(|row| row_dot(row, &self.vector).0.is_zero())
    }
}

// ---------------------------------------------------------------------------
// Exact final verification, scaling and canonical certificate text
// ---------------------------------------------------------------------------

fn lcm_int(a: &ExactInt, b: &ExactInt) -> ExactInt {
    if a.is_zero() || b.is_zero() {
        return ExactInt::zero();
    }
    let gcd = a.gcd(b);
    let reduced = a.div_exact(&gcd).expect("gcd divides");
    reduced.abs().mul(&b.abs())
}

fn lcm_denominators(values: &[Rational]) -> ExactInt {
    let mut lcm = ExactInt::one();
    for value in values {
        if !value.is_zero() {
            lcm = lcm_int(&lcm, value.denominator());
        }
    }
    lcm
}

fn lcm_denominators_iter(values: impl Iterator<Item = Rational>) -> ExactInt {
    let mut lcm = ExactInt::one();
    for value in values {
        if !value.is_zero() {
            lcm = lcm_int(&lcm, value.denominator());
        }
    }
    lcm
}

pub fn rational_lambda_to_scaled(
    lambda: &[Rational],
) -> Result<(ExactInt, Vec<ExactInt>), Refusal> {
    let _ = lcm_denominators(lambda);
    let scale = lcm_denominators_iter(lambda.iter().cloned());
    let mut coefficients = Vec::with_capacity(lambda.len());
    for value in lambda {
        let coefficient =
            value
                .to_scaled_integer(&scale)
                .ok_or_else(|| Refusal::VerificationFailed {
                    detail: "denominator does not divide the common scale".to_string(),
                })?;
        coefficients.push(coefficient);
    }
    Ok((scale, coefficients))
}

fn add_forms(a: &Form, b: &Form) -> Form {
    let mut terms = a.terms.clone();
    for (atom, coefficient) in &b.terms {
        let previous = terms.get(atom).cloned().unwrap_or_default();
        let updated = previous.add(coefficient);
        if updated.is_zero() {
            terms.remove(atom);
        } else {
            terms.insert(atom.clone(), updated);
        }
    }
    Form::from_parts(a.constant.add(&b.constant), terms)
}

pub fn verify_forms_identity(
    target: &Form,
    facts: &[Form],
    scale: &ExactInt,
    coeffs: &[ExactInt],
) -> Result<usize, Refusal> {
    if scale.sign() <= 0 {
        return Err(Refusal::VerificationFailed {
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
    for (coefficient, fact) in coeffs.iter().zip(facts.iter()) {
        if coefficient.is_zero() {
            continue;
        }
        let scaled = fact.scale(&Rational::from_exact_int(coefficient.clone()));
        rhs = add_forms(&rhs, &scaled);
    }
    let mut atoms: BTreeSet<&str> = BTreeSet::new();
    for atom in lhs.terms().keys() {
        atoms.insert(atom.as_str());
    }
    for atom in rhs.terms().keys() {
        atoms.insert(atom.as_str());
    }
    if lhs.constant() != rhs.constant() {
        return Err(Refusal::VerificationFailed {
            detail: format!(
                "constant mismatch: lhs={} rhs={}",
                lhs.constant().canonical_token(),
                rhs.constant().canonical_token()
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
    Ok(facts.len() + lhs.terms().len() + rhs.terms().len() + 1)
}

pub fn verify_matrix_residual(
    cols: usize,
    rows: &[Row],
    target_row: &Row,
    scale: &ExactInt,
    coeffs: &[ExactInt],
) -> Result<usize, Refusal> {
    if coeffs.len() != rows.len() {
        return Err(Refusal::DimensionMismatch {
            expected_rows: rows.len(),
            expected_cols: 1,
            actual_rows: coeffs.len(),
            actual_cols: 1,
            detail: "coefficient count differs from row count".to_string(),
        });
    }
    if scale.sign() <= 0 {
        return Err(Refusal::VerificationFailed {
            detail: "scale must be positive".to_string(),
        });
    }
    let scale_rat = Rational::from_exact_int(scale.clone());
    for col in 0..cols {
        let mut residual = scale_rat.mul(&target_row.get(&col).cloned().unwrap_or_default());
        for (row, coefficient) in rows.iter().zip(coeffs.iter()) {
            if coefficient.is_zero() {
                continue;
            }
            if let Some(value) = row.get(&col) {
                let term = value.mul(&Rational::from_exact_int(coefficient.clone()));
                residual = residual.sub(&term);
            }
        }
        if !residual.is_zero() {
            return Err(Refusal::VerificationFailed {
                detail: format!(
                    "residual column {col} is nonzero: {}",
                    residual.canonical_token()
                ),
            });
        }
    }
    Ok(cols)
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
    let mut message = data.to_vec();
    message.push(0x80);
    while message.len() % 64 != 56 {
        message.push(0);
    }
    message.extend_from_slice(&bit_len.to_be_bytes());
    for chunk in message.chunks(64) {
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
        let mut a = h[0];
        let mut b = h[1];
        let mut c = h[2];
        let mut d = h[3];
        let mut e = h[4];
        let mut f = h[5];
        let mut g = h[6];
        let mut hh = h[7];
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let t1 = hh
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(K[i])
                .wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let t2 = s0.wrapping_add(maj);
            hh = g;
            g = f;
            f = e;
            e = d.wrapping_add(t1);
            d = c;
            c = b;
            b = a;
            a = t1.wrapping_add(t2);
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
// Obstruction-directed solver
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Schedule {
    Input,
    Cost,
    Effect,
    Ratio,
}

impl Schedule {
    pub fn parse(token: &str) -> Option<Schedule> {
        match token {
            "input" => Some(Schedule::Input),
            "cost" => Some(Schedule::Cost),
            "effect" => Some(Schedule::Effect),
            "ratio" => Some(Schedule::Ratio),
            _ => None,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Schedule::Input => "input",
            Schedule::Cost => "cost",
            Schedule::Effect => "effect",
            Schedule::Ratio => "ratio",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EngineMode {
    Incremental,
    FullRecompute,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CandidateEval {
    pub candidate: usize,
    pub cost: u64,
    pub dot: Rational,
    pub outcome: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StepRecord {
    pub step: usize,
    pub witness: String,
    pub witness_lead: usize,
    pub evaluations: Vec<CandidateEval>,
    pub selected: Option<usize>,
    pub selected_cost: u64,
    pub selected_dot: Rational,
    pub rank_after: usize,
    pub nullspace_dim_after: usize,
    pub target_in_span_after: bool,
}

#[derive(Clone, Debug)]
pub struct CertificateResult {
    pub scale: ExactInt,
    pub coeffs: Vec<ExactInt>,
    pub nonzero_coeffs: usize,
    pub digest: String,
    pub payload_bytes: usize,
    pub text: String,
    pub residual_rows: usize,
    pub facts: Vec<Form>,
    pub forms_terms_checked: usize,
}

#[derive(Clone, Debug)]
pub struct RunResult {
    pub cols: usize,
    pub base_rows: usize,
    pub initial_rank: usize,
    pub initial_nullspace_dim: usize,
    pub initial_in_span: bool,
    pub accepted: Vec<usize>,
    pub steps: Vec<StepRecord>,
    pub rejected_irrelevant: u64,
    pub certificate: Option<CertificateResult>,
    pub refusal: Option<Refusal>,
    pub ops: Ops,
    pub final_rank: usize,
    pub final_nullspace_dim: usize,
    pub witness_checked: u64,
}

struct Engine {
    universe: Universe,
    base: ParsedBase,
    target_row: Row,
    candidates: Vec<Candidate>,
    candidate_rows: Vec<Row>,
    state: IncrementalState,
    mode: EngineMode,
    accepted_forms: Vec<Form>,
    full_rebuild_ops: Ops,
}

impl Engine {
    fn new(
        base: ParsedBase,
        candidates: Vec<Candidate>,
        universe: Universe,
        mode: EngineMode,
    ) -> Engine {
        let target_row = universe.row_of_form(&base.target);
        let candidate_rows: Vec<Row> = candidates
            .iter()
            .map(|candidate| universe.row_of_form(&candidate.form))
            .collect();
        let mut state = IncrementalState::empty(universe.cols, &target_row);
        for fact in &base.facts {
            let row = universe.row_of_form(fact);
            state.add_original_row(row);
        }
        Engine {
            universe,
            base,
            target_row,
            candidates,
            candidate_rows,
            state,
            mode,
            accepted_forms: Vec::new(),
            full_rebuild_ops: Ops::default(),
        }
    }

    fn add_accepted(&mut self, candidate_index: usize) -> AddStatus {
        let row = self.candidate_rows[candidate_index].clone();
        match self.mode {
            EngineMode::Incremental => self.state.add_original_row(row),
            EngineMode::FullRecompute => {
                let mut rows = self.state.original_rows.clone();
                rows.push(row);
                let mut fresh =
                    IncrementalState::full_recompute(self.universe.cols, &self.target_row, &rows);
                self.full_rebuild_ops.merge_from(&fresh.ops);
                fresh.ops = self.state.ops.clone();
                self.state = fresh;
                AddStatus::Independent {
                    pivot: self.state.basis.last().map(|row| row.pivot).unwrap_or(0),
                    rank: self.state.rank(),
                    nullspace_dim: self.state.nullspace_dim(),
                }
            }
        }
    }

    fn solve(&mut self, schedule: Schedule, max_steps: usize) -> RunResult {
        let initial_rank = self.state.rank();
        let initial_nullspace_dim = self.state.nullspace_dim();
        let initial_in_span = self.state.target_in_span();
        let mut remaining: BTreeSet<usize> = (0..self.candidates.len()).collect();
        let mut accepted = Vec::new();
        let mut steps = Vec::new();
        let mut rejected_irrelevant = 0u64;
        let mut witness_checked = 0u64;
        let mut refusal: Option<Refusal> = None;
        let mut certificate: Option<CertificateResult> = None;

        loop {
            if self.state.target_in_span() {
                break;
            }
            if steps.len() >= max_steps {
                let witness = self
                    .state
                    .obstruction_witness()
                    .map(|w| w.render(&self.universe))
                    .unwrap_or_else(|| "none".to_string());
                refusal = Some(Refusal::Exhausted {
                    stage: "step_limit".to_string(),
                    detail: format!("max steps {max_steps} reached; {witness}"),
                });
                break;
            }
            let Some(witness) = self.state.obstruction_witness() else {
                refusal = Some(Refusal::VerificationFailed {
                    detail: "target out of span but no obstruction witness exists".to_string(),
                });
                break;
            };
            // Exact witness check against current original rows (does not use
            // nullspace internals).
            if !witness.satisfies(&self.state.original_rows, &self.target_row) {
                refusal = Some(Refusal::VerificationFailed {
                    detail: "obstruction witness failed exact A v = 0, e^T v = 1 check".to_string(),
                });
                break;
            }
            witness_checked += 1;
            self.state.ops.witness_checks += 1;
            let witness_text = witness.render(&self.universe);
            let mut evaluations = Vec::new();
            let mut relevant: Vec<(usize, Rational)> = Vec::new();
            for &candidate_index in &remaining {
                let row = &self.candidate_rows[candidate_index];
                let (dot, work) = row_dot(row, &witness.vector);
                self.state.ops.candidate_scores += 1;
                self.state.ops.dot_terms += work;
                let cost = self.candidates[candidate_index].cost;
                if dot.is_zero() {
                    rejected_irrelevant += 1;
                    self.state.ops.candidates_rejected_irrelevant += 1;
                    evaluations.push(CandidateEval {
                        candidate: candidate_index,
                        cost,
                        dot,
                        outcome: "irrelevant".to_string(),
                    });
                } else {
                    evaluations.push(CandidateEval {
                        candidate: candidate_index,
                        cost,
                        dot: dot.clone(),
                        outcome: "relevant".to_string(),
                    });
                    relevant.push((candidate_index, dot));
                }
            }
            if relevant.is_empty() {
                let detail = format!(
                    "target is outside the exact span of the current facts and no remaining candidate has r^T v != 0"
                );
                refusal = Some(Refusal::Inconsistent {
                    detail,
                    witness: witness_text,
                });
                // Record terminal evaluation step so the witness and rejected
                // candidates are visible deterministically.
                steps.push(StepRecord {
                    step: steps.len(),
                    witness: witness.render(&self.universe),
                    witness_lead: witness.lead,
                    evaluations,
                    selected: None,
                    selected_cost: 0,
                    selected_dot: Rational::zero(),
                    rank_after: self.state.rank(),
                    nullspace_dim_after: self.state.nullspace_dim(),
                    target_in_span_after: self.state.target_in_span(),
                });
                break;
            }
            // Deterministic cost-aware scheduling.
            let selected = match schedule {
                Schedule::Input => relevant
                    .iter()
                    .min_by_key(|(index, _)| *index)
                    .map(|(index, dot)| (*index, dot.clone()))
                    .expect("relevant nonempty"),
                Schedule::Cost => relevant
                    .iter()
                    .min_by(|(a, adot), (b, bdot)| {
                        let ca = self.candidates[*a].cost;
                        let cb = self.candidates[*b].cost;
                        ca.cmp(&cb)
                            .then_with(|| bdot.abs().cmp_exact(&adot.abs()))
                            .then_with(|| a.cmp(b))
                    })
                    .map(|(index, dot)| (*index, dot.clone()))
                    .expect("relevant nonempty"),
                Schedule::Effect => relevant
                    .iter()
                    .min_by(|(a, adot), (b, bdot)| {
                        bdot.abs()
                            .cmp_exact(&adot.abs())
                            .then_with(|| self.candidates[*a].cost.cmp(&self.candidates[*b].cost))
                            .then_with(|| a.cmp(b))
                    })
                    .map(|(index, dot)| (*index, dot.clone()))
                    .expect("relevant nonempty"),
                Schedule::Ratio => relevant
                    .iter()
                    .min_by(|(a, adot), (b, bdot)| {
                        bdot.abs()
                            .cmp_abs_ratio(
                                self.candidates[*b].cost,
                                &adot.abs(),
                                self.candidates[*a].cost,
                            )
                            .then_with(|| self.candidates[*a].cost.cmp(&self.candidates[*b].cost))
                            .then_with(|| a.cmp(b))
                    })
                    .map(|(index, dot)| (*index, dot.clone()))
                    .expect("relevant nonempty"),
            };
            let (selected_index, selected_dot) = selected;
            let selected_cost = self.candidates[selected_index].cost;
            for evaluation in evaluations.iter_mut() {
                if evaluation.candidate == selected_index {
                    evaluation.outcome = "selected".to_string();
                }
            }
            let status = self.add_accepted(selected_index);
            if let AddStatus::Dependent { .. } = status {
                refusal = Some(Refusal::VerificationFailed {
                    detail: format!(
                        "selected candidate c{selected_index} had r^T v != 0 but reduced to a dependent row"
                    ),
                });
                break;
            }
            self.state.ops.candidates_accepted += 1;
            remaining.remove(&selected_index);
            accepted.push(selected_index);
            self.accepted_forms
                .push(self.candidates[selected_index].form.clone());
            steps.push(StepRecord {
                step: steps.len(),
                witness: witness_text,
                witness_lead: witness.lead,
                evaluations,
                selected: Some(selected_index),
                selected_cost,
                selected_dot,
                rank_after: self.state.rank(),
                nullspace_dim_after: self.state.nullspace_dim(),
                target_in_span_after: self.state.target_in_span(),
            });
        }

        if refusal.is_none() && self.state.target_in_span() {
            match self.finalise_certificate(&accepted) {
                Ok(result) => certificate = Some(result),
                Err(error) => refusal = Some(error),
            }
        }

        let mut total_ops = self.state.ops.clone();
        total_ops.merge_from(&self.full_rebuild_ops);
        RunResult {
            cols: self.universe.cols,
            base_rows: self.base.facts.len(),
            initial_rank,
            initial_nullspace_dim,
            initial_in_span,
            accepted,
            steps,
            rejected_irrelevant,
            certificate,
            refusal,
            ops: total_ops,
            final_rank: self.state.rank(),
            final_nullspace_dim: self.state.nullspace_dim(),
            witness_checked,
        }
    }

    fn finalise_certificate(&mut self, accepted: &[usize]) -> Result<CertificateResult, Refusal> {
        let lambda = self.state.extract_lambda(&self.target_row)?;
        let (scale, coeffs) = rational_lambda_to_scaled(&lambda)?;
        let mut facts = self.base.facts.clone();
        facts.extend(self.accepted_forms.iter().cloned());
        if facts.len() != self.state.original_rows.len() || coeffs.len() != facts.len() {
            return Err(Refusal::DimensionMismatch {
                expected_rows: facts.len(),
                expected_cols: 1,
                actual_rows: coeffs.len(),
                actual_cols: 1,
                detail: "final forms, original rows and coefficients disagree".to_string(),
            });
        }
        // Rebuild the final rows from the final forms independently and ensure
        // the incremental originals are the same forms.
        let rebuilt_rows: Vec<Row> = facts
            .iter()
            .map(|fact| self.universe.row_of_form(fact))
            .collect();
        if rebuilt_rows != self.state.original_rows {
            return Err(Refusal::VerificationFailed {
                detail: "incremental original rows differ from the original full system forms"
                    .to_string(),
            });
        }
        let forms_terms_checked =
            verify_forms_identity(&self.base.target, &facts, &scale, &coeffs)?;
        let residual_rows = verify_matrix_residual(
            self.universe.cols,
            &rebuilt_rows,
            &self.target_row,
            &scale,
            &coeffs,
        )?;
        self.state.ops.exact_verifications += 1;
        let payload = canonical_payload(&scale, &self.base.target, &facts, &coeffs);
        let digest = sha256_hex(payload.as_bytes());
        let payload_bytes = payload.as_bytes().len();
        let text = format!("{payload}digest=sha256:{digest}\n");
        let nonzero_coeffs = coeffs.iter().filter(|value| !value.is_zero()).count();
        let _ = accepted;
        Ok(CertificateResult {
            scale,
            coeffs,
            nonzero_coeffs,
            digest,
            payload_bytes,
            text,
            residual_rows,
            facts,
            forms_terms_checked,
        })
    }
}

#[derive(Clone)]
pub struct Prepared {
    pub universe: Universe,
    pub base: ParsedBase,
    pub candidates: Vec<Candidate>,
}

pub fn prepare(base_text: &str, candidate_text: &str) -> Result<Prepared, Refusal> {
    let base = parse_system(base_text)?;
    let candidates = parse_candidates(candidate_text)?;
    let universe = Universe::build(&base, &candidates);
    Ok(Prepared {
        universe,
        base,
        candidates,
    })
}

pub fn run_with_mode(
    prepared: Prepared,
    schedule: Schedule,
    max_steps: usize,
    mode: EngineMode,
) -> RunResult {
    let mut context = ConstructionContext::development_with(&[CacheCapability::IncrementalDsfb]);
    match run_with_mode_in_context(&mut context, prepared.clone(), schedule, max_steps, mode) {
        Ok(result) => result,
        Err(_) => {
            // The fresh development context above permits the capability and
            // starts empty, so a refusal here is unreachable; keep the core
            // solve as the caller-visible result regardless.
            run_with_mode_without_context(prepared, schedule, max_steps, mode)
        }
    }
}

/// Run incremental DSFB through a caller-owned [`ConstructionContext`]
/// (T11.118.16).
///
/// The context must permit [`CacheCapability::IncrementalDsfb`]; otherwise the
/// call returns a typed `ConstructionCapabilityRefused` and no row is reduced.
/// The base system, target, candidate set and schedule are recorded as
/// content-addressed canonical semantics, the dimensions and step cap in the
/// exact workspace, a base/candidates -> result dependency chain, and a
/// residual obligation that is discharged only when an exact certificate is
/// extracted and marked residual when the run refuses or exhausts.
pub fn run_with_mode_in_context(
    context: &mut ConstructionContext,
    prepared: Prepared,
    schedule: Schedule,
    max_steps: usize,
    mode: EngineMode,
) -> Result<RunResult, ContextRefusal> {
    context.require_capability(CacheCapability::IncrementalDsfb, "incremental-dsfb")?;
    let target_text = prepared.base.target.canonical_token();
    let mut facts_text = String::new();
    for (index, fact) in prepared.base.facts.iter().enumerate() {
        facts_text.push_str(&format!("fact[{index}]={}\n", fact.canonical_token()));
    }
    let mut candidates_text = String::new();
    for candidate in &prepared.candidates {
        candidates_text.push_str(&format!(
            "{}:cost={}:form={}\n",
            candidate.id(),
            candidate.cost,
            candidate.form.canonical_token()
        ));
    }
    let target_digest = construction_context::sha256_hex(target_text.as_bytes());
    let facts_digest = construction_context::sha256_hex(facts_text.as_bytes());
    let candidates_digest = construction_context::sha256_hex(candidates_text.as_bytes());
    context.record_semantics(&format!("dsfb.target:{target_digest}"), &target_text)?;
    context.record_semantics(&format!("dsfb.facts:{facts_digest}"), &facts_text)?;
    context.record_semantics(
        &format!("dsfb.candidates:{candidates_digest}"),
        &candidates_text,
    )?;
    context.record_semantics(
        &format!("dsfb.schedule:{target_digest}:{candidates_digest}"),
        schedule.name(),
    )?;
    context.record_exact_int("dsfb.cols", prepared.universe.cols as i128)?;
    context.record_exact_int("dsfb.base_rows", prepared.base.facts.len() as i128)?;
    context.record_exact_int("dsfb.candidates", prepared.candidates.len() as i128)?;
    context.record_exact_int("dsfb.max_steps", max_steps.min(i128::MAX as usize) as i128)?;
    let target_node = format!("dsfb:target:{target_digest}");
    let facts_node = format!("dsfb:facts:{facts_digest}");
    let candidates_node = format!("dsfb:candidates:{candidates_digest}");
    context.record_dependency(&target_node, "dsfb-target", &target_digest, &[])?;
    context.record_dependency(&facts_node, "dsfb-facts", &facts_digest, &[])?;
    context.record_dependency(&candidates_node, "dsfb-candidates", &candidates_digest, &[])?;
    let result = run_with_mode_without_context(prepared, schedule, max_steps, mode);
    let outcome = match (&result.certificate, &result.refusal) {
        (Some(certificate), None) => {
            format!(
                "certificate:{}:{}:{}:{}:{}:{}:{}",
                certificate.digest,
                certificate.facts.len(),
                certificate.nonzero_coeffs,
                certificate.residual_rows,
                result.final_rank,
                result.final_nullspace_dim,
                result.ops.total_terms()
            )
        }
        (_, Some(refusal)) => format!("refusal:{}", refusal.kind()),
        _ => format!(
            "open:rank={}:nullspace={}:terms={}",
            result.final_rank,
            result.final_nullspace_dim,
            result.ops.total_terms()
        ),
    };
    let result_digest = construction_context::sha256_hex(outcome.as_bytes());
    context.record_semantics(&format!("dsfb.result:{result_digest}"), &outcome)?;
    context.record_exact_int(
        &format!("dsfb.final_rank:{result_digest}"),
        result.final_rank as i128,
    )?;
    context.record_exact_int(
        &format!("dsfb.final_nullspace_dim:{result_digest}"),
        result.final_nullspace_dim as i128,
    )?;
    context.record_exact_int(
        &format!("dsfb.total_terms:{result_digest}"),
        result.ops.total_terms() as i128,
    )?;
    let result_node = format!("dsfb:result:{result_digest}");
    context.record_dependency(
        &result_node,
        "incremental-dsfb-result",
        &result_digest,
        &[&target_node, &facts_node, &candidates_node],
    )?;
    let run_index = context.residual_state().entries().len();
    let key = format!("dsfb:run:{result_digest}:{run_index}");
    context.open_residual(&key, "incremental-dsfb-run", &outcome)?;
    if result.certificate.is_some() && result.refusal.is_none() {
        context.discharge_residual(&key, &outcome)?;
    } else {
        context.mark_residual(&key, &outcome)?;
    }
    Ok(result)
}

fn run_with_mode_without_context(
    prepared: Prepared,
    schedule: Schedule,
    max_steps: usize,
    mode: EngineMode,
) -> RunResult {
    let Prepared {
        universe,
        base,
        candidates,
    } = prepared;
    let mut engine = Engine::new(base, candidates, universe, mode);
    engine.solve(schedule, max_steps)
}

// ---------------------------------------------------------------------------
// Replay mode (forced row additions, incremental vs full equivalence)
// ---------------------------------------------------------------------------

#[derive(Clone, Debug)]
pub struct ReplayStep {
    pub candidate: usize,
    pub status: String,
    pub pivot: Option<usize>,
    pub rank: usize,
    pub nullspace_dim: usize,
    pub target_in_span: bool,
    pub incremental_equiv_full: bool,
    pub full_recompute_ops: Ops,
}

#[derive(Clone, Debug)]
pub struct ReplayResult {
    pub cols: usize,
    pub initial_rank: usize,
    pub initial_nullspace_dim: usize,
    pub initial_in_span: bool,
    pub steps: Vec<ReplayStep>,
    pub final_rank: usize,
    pub final_nullspace_dim: usize,
    pub target_in_span: bool,
    pub incremental_equiv_full_all: bool,
    pub certificate: Option<CertificateResult>,
    pub refusal: Option<Refusal>,
    pub ops: Ops,
}

pub fn replay(prepared: Prepared, verify_if_solved: bool) -> ReplayResult {
    let Prepared {
        universe,
        base,
        candidates,
    } = prepared;
    let target_row = universe.row_of_form(&base.target);
    let mut state = IncrementalState::empty(universe.cols, &target_row);
    for fact in &base.facts {
        state.add_original_row(universe.row_of_form(fact));
    }
    let initial_rank = state.rank();
    let initial_nullspace_dim = state.nullspace_dim();
    let initial_in_span = state.target_in_span();
    let mut steps = Vec::new();
    let mut all_equiv = true;
    for candidate in &candidates {
        let row = universe.row_of_form(&candidate.form);
        let before_rank = state.rank();
        let status = state.add_original_row(row);
        let (status_kind, pivot) = match &status {
            AddStatus::Independent { pivot, .. } => (status.kind(), Some(*pivot)),
            AddStatus::Dependent { .. } => (status.kind(), None),
        };
        let full =
            IncrementalState::full_recompute(universe.cols, &target_row, &state.original_rows);
        let equiv = state.equivalent_state(&full);
        if !equiv {
            all_equiv = false;
        }
        if matches!(status, AddStatus::Independent { .. }) && state.rank() != before_rank + 1 {
            all_equiv = false;
        }
        steps.push(ReplayStep {
            candidate: candidate.index,
            status: status_kind.to_string(),
            pivot,
            rank: state.rank(),
            nullspace_dim: state.nullspace_dim(),
            target_in_span: state.target_in_span(),
            incremental_equiv_full: equiv,
            full_recompute_ops: full.ops,
        });
    }
    let mut refusal = None;
    let mut certificate = None;
    let solved = state.target_in_span();
    if solved && verify_if_solved {
        let mut engine = Engine {
            universe: universe.clone(),
            base: base.clone(),
            target_row: target_row.clone(),
            candidates: candidates.clone(),
            candidate_rows: candidates
                .iter()
                .map(|candidate| universe.row_of_form(&candidate.form))
                .collect(),
            state,
            mode: EngineMode::Incremental,
            accepted_forms: candidates.iter().map(|c| c.form.clone()).collect(),
            full_rebuild_ops: Ops::default(),
        };
        match engine.finalise_certificate(&[]) {
            Ok(result) => certificate = Some(result),
            Err(error) => refusal = Some(error),
        }
        let ops = engine.state.ops.clone();
        return ReplayResult {
            cols: universe.cols,
            initial_rank,
            initial_nullspace_dim,
            initial_in_span,
            steps,
            final_rank: engine.state.rank(),
            final_nullspace_dim: engine.state.nullspace_dim(),
            target_in_span: solved,
            incremental_equiv_full_all: all_equiv,
            certificate,
            refusal,
            ops,
        };
    }
    ReplayResult {
        cols: universe.cols,
        initial_rank,
        initial_nullspace_dim,
        initial_in_span,
        steps,
        final_rank: state.rank(),
        final_nullspace_dim: state.nullspace_dim(),
        target_in_span: solved,
        incremental_equiv_full_all: all_equiv,
        certificate,
        refusal,
        ops: state.ops,
    }
}

// ---------------------------------------------------------------------------
// JSON rendering
// ---------------------------------------------------------------------------

fn json_escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 2);
    out.push('"');
    for ch in text.chars() {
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
    out.push('"');
    out
}

fn ops_json(ops: &Ops) -> String {
    format!(
        "{{\"row_reductions\":{},\"reduce_terms\":{},\"basis_updates\":{},\"basis_update_terms\":{},\
         \"combo_updates\":{},\"combo_update_terms\":{},\"nullspace_updates\":{},\
         \"nullspace_update_terms\":{},\"residual_updates\":{},\"residual_update_terms\":{},\
         \"candidate_scores\":{},\"dot_terms\":{},\"candidates_rejected_irrelevant\":{},\
         \"candidates_accepted\":{},\"certificate_extractions\":{},\"extraction_terms\":{},\
         \"exact_verifications\":{},\"full_recomputes\":{},\"witness_checks\":{},\"total_terms\":{}}}",
        ops.row_reductions,
        ops.reduce_terms,
        ops.basis_updates,
        ops.basis_update_terms,
        ops.combo_updates,
        ops.combo_update_terms,
        ops.nullspace_updates,
        ops.nullspace_update_terms,
        ops.residual_updates,
        ops.residual_update_terms,
        ops.candidate_scores,
        ops.dot_terms,
        ops.candidates_rejected_irrelevant,
        ops.candidates_accepted,
        ops.certificate_extractions,
        ops.extraction_terms,
        ops.exact_verifications,
        ops.full_recomputes,
        ops.witness_checks,
        ops.total_terms()
    )
}

fn certificate_json(cert: &CertificateResult) -> String {
    format!(
        "{{\"scale\":{},\"nonzero_coeffs\":{},\"fact_count\":{},\"digest\":{},\"payload_bytes\":{},\n         \"residual_rows\":{},\"forms_terms_checked\":{},\"verified\":true,\"coefficients\":[{}]}}",
        json_escape(&cert.scale.to_string()),
        cert.nonzero_coeffs,
        cert.facts.len(),
        json_escape(&cert.digest),
        cert.payload_bytes,
        cert.residual_rows,
        cert.forms_terms_checked,
        cert.coeffs
            .iter()
            .map(|c| json_escape(&c.to_string()))
            .collect::<Vec<_>>()
            .join(",")
    )
}

pub fn run_json(result: &RunResult, schedule: Schedule, mode: EngineMode) -> String {
    let steps = result
        .steps
        .iter()
        .map(|step| {
            let evals = step
                .evaluations
                .iter()
                .map(|eval| {
                    format!(
                        "{{\"candidate\":{},\"cost\":{},\"dot\":{},\"outcome\":{}}}",
                        eval.candidate,
                        eval.cost,
                        json_escape(&eval.dot.canonical_token()),
                        json_escape(&eval.outcome)
                    )
                })
                .collect::<Vec<_>>()
                .join(",");
            format!(
                "{{\"step\":{},\"witness\":{},\"witness_lead\":{},\"evaluations\":[{}],\
                 \"selected\":{},\"selected_cost\":{},\"selected_dot\":{},\"rank_after\":{},\
                 \"nullspace_dim_after\":{},\"target_in_span_after\":{}}}",
                step.step,
                json_escape(&step.witness),
                step.witness_lead,
                evals,
                match step.selected {
                    Some(index) => index.to_string(),
                    None => "null".to_string(),
                },
                step.selected_cost,
                json_escape(&step.selected_dot.canonical_token()),
                step.rank_after,
                step.nullspace_dim_after,
                step.target_in_span_after
            )
        })
        .collect::<Vec<_>>()
        .join(",");
    let accepted = result
        .accepted
        .iter()
        .map(|index| index.to_string())
        .collect::<Vec<_>>()
        .join(",");
    let refusal = match &result.refusal {
        Some(refusal) => format!(
            "{{\"kind\":{},\"message\":{}}}",
            json_escape(refusal.kind()),
            json_escape(&refusal.to_string())
        ),
        None => "null".to_string(),
    };
    let certificate = match &result.certificate {
        Some(cert) => certificate_json(cert),
        None => "null".to_string(),
    };
    format!(
        "{{\"schema\":\"tekmerion.incremental-dsfb-run/1\",\"success\":{},\
         \"schedule\":{},\"mode\":{},\"cols\":{},\"base_rows\":{},\"initial_rank\":{},\
         \"initial_nullspace_dim\":{},\"initial_in_span\":{},\"accepted\":[{}],\
         \"rejected_irrelevant\":{},\"steps\":[{}],\"refusal\":{},\"certificate\":{},\
         \"final_rank\":{},\"final_nullspace_dim\":{},\"ops\":{},\"witness_checked\":{}}}",
        result.refusal.is_none() && result.certificate.is_some(),
        json_escape(schedule.name()),
        json_escape(match mode {
            EngineMode::Incremental => "incremental",
            EngineMode::FullRecompute => "full_recompute",
        }),
        result.cols,
        result.base_rows,
        result.initial_rank,
        result.initial_nullspace_dim,
        result.initial_in_span,
        accepted,
        result.rejected_irrelevant,
        steps,
        refusal,
        certificate,
        result.final_rank,
        result.final_nullspace_dim,
        ops_json(&result.ops),
        result.witness_checked
    )
}

pub fn replay_json(result: &ReplayResult) -> String {
    let steps = result
        .steps
        .iter()
        .map(|step| {
            format!(
                "{{\"candidate\":{},\"status\":{},\"pivot\":{},\"rank\":{},\
                 \"nullspace_dim\":{},\"target_in_span\":{},\"incremental_equiv_full\":{},\
                 \"full_recompute_ops\":{}}}",
                step.candidate,
                json_escape(&step.status),
                match step.pivot {
                    Some(pivot) => pivot.to_string(),
                    None => "null".to_string(),
                },
                step.rank,
                step.nullspace_dim,
                step.target_in_span,
                step.incremental_equiv_full,
                ops_json(&step.full_recompute_ops)
            )
        })
        .collect::<Vec<_>>()
        .join(",");
    let certificate = match &result.certificate {
        Some(cert) => certificate_json(cert),
        None => "null".to_string(),
    };
    let refusal = match &result.refusal {
        Some(refusal) => format!(
            "{{\"kind\":{},\"message\":{}}}",
            json_escape(refusal.kind()),
            json_escape(&refusal.to_string())
        ),
        None => "null".to_string(),
    };
    format!(
        "{{\"schema\":\"tekmerion.incremental-dsfb-replay/1\",\"cols\":{},\"initial_rank\":{},\
         \"initial_nullspace_dim\":{},\"initial_in_span\":{},\"steps\":[{}],\
         \"final_rank\":{},\"final_nullspace_dim\":{},\"target_in_span\":{},\
         \"incremental_equiv_full_all\":{},\"certificate\":{},\"refusal\":{},\"ops\":{}}}",
        result.cols,
        result.initial_rank,
        result.initial_nullspace_dim,
        result.initial_in_span,
        steps,
        result.final_rank,
        result.final_nullspace_dim,
        result.target_in_span,
        result.incremental_equiv_full_all,
        certificate,
        refusal,
        ops_json(&result.ops)
    )
}

// ---------------------------------------------------------------------------
// Typed relationship discovery against declared machine semantics (T11.116.23)
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NonnegativityWitness {
    pub atom: String,
    pub lower: Rational,
    pub source: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ParsedSemantics {
    pub source: String,
    pub facts: Vec<Form>,
    pub nonnegativity: Vec<NonnegativityWitness>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TypedRelationKind {
    Unit {
        atom: String,
    },
    Equality {
        left: String,
        right: String,
    },
    AffineConservation {
        x: String,
        a: Rational,
        y: String,
        b: Rational,
        c: Rational,
    },
    Congruence {
        x: String,
        y: String,
        modulus: Rational,
        quotient: Option<String>,
    },
    CarryBound {
        atom: String,
        upper: Rational,
        residue: String,
    },
    Bounds {
        atom: String,
        lower: Rational,
        upper: Rational,
    },
    ProductDecomposition {
        x: String,
        y: String,
        low: String,
        base: Rational,
        high: String,
    },
    InductiveRecurrence {
        state: String,
        next_state: String,
        driver: String,
        step_coefficient: Rational,
        driver_coefficient: Rational,
        constant: Rational,
    },
    OpaqueRecurrence {
        state: String,
        next_state: String,
        driver: String,
        detail: String,
    },
    ConditionalCorrection {
        raw: String,
        corrected: String,
        modulus: Rational,
        borrow: String,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TypedCandidate {
    pub index: usize,
    pub cost: u64,
    pub source: String,
    pub kind: TypedRelationKind,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SemanticsRefusal {
    NeedsNonnegativityWitness {
        atom: String,
        lower: Rational,
        upper: Rational,
    },
    NonlinearTerm {
        class: String,
        term: String,
    },
    NeedsQuotientWitness {
        x: String,
        y: String,
        modulus: Rational,
    },
    UncertifiedRecurrence {
        state: String,
        next_state: String,
        detail: String,
    },
    FalseUnderFacts {
        relation: String,
        detail: String,
    },
    NotEntailed {
        relation: String,
        detail: String,
    },
    InvalidCandidate {
        detail: String,
    },
    VerificationFailed {
        detail: String,
    },
}

impl SemanticsRefusal {
    pub fn kind(&self) -> &'static str {
        match self {
            SemanticsRefusal::NeedsNonnegativityWitness { .. } => "needs_nonnegativity_witness",
            SemanticsRefusal::NonlinearTerm { .. } => "nonlinear_term",
            SemanticsRefusal::NeedsQuotientWitness { .. } => "needs_quotient_witness",
            SemanticsRefusal::UncertifiedRecurrence { .. } => "uncertified_recurrence",
            SemanticsRefusal::FalseUnderFacts { .. } => "false_under_facts",
            SemanticsRefusal::NotEntailed { .. } => "not_entailed",
            SemanticsRefusal::InvalidCandidate { .. } => "invalid_candidate",
            SemanticsRefusal::VerificationFailed { .. } => "verification_failed",
        }
    }

    pub fn render(&self) -> String {
        match self {
            SemanticsRefusal::NeedsNonnegativityWitness {
                atom,
                lower,
                upper,
            } => format!(
                "bounds {} <= {atom} <= {} need a supplied nonnegativity witness",
                lower.canonical_token(),
                upper.canonical_token()
            ),
            SemanticsRefusal::NonlinearTerm { class, term } => format!(
                "candidate class {class} contains nonlinear term `{term}` outside the rational linear-equality fragment"
            ),
            SemanticsRefusal::NeedsQuotientWitness { x, y, modulus } => format!(
                "congruence {x} = {y} (mod {}) needs an explicit quotient-witness atom",
                modulus.canonical_token()
            ),
            SemanticsRefusal::UncertifiedRecurrence {
                state,
                next_state,
                detail,
            } => format!(
                "recurrence {next_state} = F({state}, d) is uncertified: {detail}"
            ),
            SemanticsRefusal::FalseUnderFacts { relation, detail } => format!(
                "candidate `{relation}` is false under the supplied exact semantics facts: {detail}"
            ),
            SemanticsRefusal::NotEntailed { relation, detail } => format!(
                "candidate `{relation}` is not entailed by the supplied exact semantics facts: {detail}"
            ),
            SemanticsRefusal::InvalidCandidate { detail } => {
                format!("invalid relationship candidate: {detail}")
            }
            SemanticsRefusal::VerificationFailed { detail } => {
                format!("semantics verification failed: {detail}")
            }
        }
    }
}

impl TypedCandidate {
    pub fn id(&self) -> String {
        format!("c{}", self.index)
    }

    pub fn class_str(&self) -> &'static str {
        match &self.kind {
            TypedRelationKind::Unit { .. } => "unit",
            TypedRelationKind::Equality { .. } => "equality",
            TypedRelationKind::AffineConservation { .. } => "affine_conservation",
            TypedRelationKind::Congruence { .. } => "congruence",
            TypedRelationKind::CarryBound { .. } => "carry_bound",
            TypedRelationKind::Bounds { .. } => "bounds",
            TypedRelationKind::ProductDecomposition { .. } => "product_decomposition",
            TypedRelationKind::InductiveRecurrence { .. } => "inductive_recurrence",
            TypedRelationKind::OpaqueRecurrence { .. } => "inductive_recurrence",
            TypedRelationKind::ConditionalCorrection { .. } => "conditional_correction",
        }
    }

    pub fn render(&self) -> String {
        match &self.kind {
            TypedRelationKind::Unit { atom } => format!("{atom} = 0"),
            TypedRelationKind::Equality { left, right } => format!("{left} = {right}"),
            TypedRelationKind::AffineConservation { x, a, y, b, c } => format!(
                "{}*{x} + {}*{y} = {}",
                a.canonical_token(),
                b.canonical_token(),
                c.canonical_token()
            ),
            TypedRelationKind::Congruence {
                x,
                y,
                modulus,
                quotient,
            } => match quotient {
                Some(q) => format!(
                    "{x} = {y} (mod {}) [quotient {q}]",
                    modulus.canonical_token()
                ),
                None => format!(
                    "{x} = {y} (mod {}) [no quotient witness]",
                    modulus.canonical_token()
                ),
            },
            TypedRelationKind::CarryBound {
                atom,
                upper,
                residue,
            } => format!(
                "0 <= {atom} <= {} [residue {residue}, {residue} >= 0]",
                upper.canonical_token()
            ),
            TypedRelationKind::Bounds { atom, lower, upper } => format!(
                "{} <= {atom} <= {}",
                lower.canonical_token(),
                upper.canonical_token()
            ),
            TypedRelationKind::ProductDecomposition {
                x,
                y,
                low,
                base,
                high,
            } => format!("{x} * {y} = {low} + {}*{high}", base.canonical_token()),
            TypedRelationKind::InductiveRecurrence {
                state,
                next_state,
                driver,
                step_coefficient,
                driver_coefficient,
                constant,
            } => format!(
                "{next_state} = {}*{state} + {}*{driver} + {}",
                step_coefficient.canonical_token(),
                driver_coefficient.canonical_token(),
                constant.canonical_token()
            ),
            TypedRelationKind::OpaqueRecurrence {
                state,
                next_state,
                driver,
                detail,
            } => format!("{next_state} = F({state}, {driver}) [{detail}]"),
            TypedRelationKind::ConditionalCorrection {
                raw,
                corrected,
                modulus,
                borrow,
            } => format!(
                "{raw} = {corrected} + {}*{borrow}",
                modulus.canonical_token()
            ),
        }
    }

    pub fn relation(&self) -> Result<Form, SemanticsRefusal> {
        match &self.kind {
            TypedRelationKind::Unit { atom } => Ok(form_from_terms(
                &[(atom.as_str(), Rational::one())],
                Rational::zero(),
            )),
            TypedRelationKind::Equality { left, right } => Ok(form_from_terms(
                &[
                    (left.as_str(), Rational::one()),
                    (right.as_str(), Rational::from_i64(-1)),
                ],
                Rational::zero(),
            )),
            TypedRelationKind::AffineConservation { x, a, y, b, c } => Ok(form_from_terms(
                &[(x.as_str(), a.clone()), (y.as_str(), b.clone())],
                c.neg(),
            )),
            TypedRelationKind::Congruence {
                x,
                y,
                modulus,
                quotient,
            } => {
                if modulus.is_zero() {
                    return Err(SemanticsRefusal::InvalidCandidate {
                        detail: format!("congruence modulus for `{x}` and `{y}` is zero"),
                    });
                }
                let Some(quotient) = quotient else {
                    return Err(SemanticsRefusal::NeedsQuotientWitness {
                        x: x.clone(),
                        y: y.clone(),
                        modulus: modulus.clone(),
                    });
                };
                Ok(form_from_terms(
                    &[
                        (x.as_str(), Rational::one()),
                        (y.as_str(), Rational::from_i64(-1)),
                        (quotient.as_str(), modulus.neg()),
                    ],
                    Rational::zero(),
                ))
            }
            TypedRelationKind::CarryBound {
                atom,
                upper,
                residue,
            } => {
                if upper.numerator().sign() < 0 {
                    return Err(SemanticsRefusal::InvalidCandidate {
                        detail: format!(
                            "carry bound for `{atom}` has negative upper endpoint {}",
                            upper.canonical_token()
                        ),
                    });
                }
                if atom == residue {
                    return Err(SemanticsRefusal::InvalidCandidate {
                        detail: format!(
                            "carry bound for `{atom}` uses the bounded atom itself as residue witness"
                        ),
                    });
                }
                Ok(form_from_terms(
                    &[
                        (atom.as_str(), Rational::one()),
                        (residue.as_str(), Rational::one()),
                    ],
                    upper.neg(),
                ))
            }
            TypedRelationKind::Bounds { atom, lower, upper } => {
                if rational_cmp(lower, upper) == std::cmp::Ordering::Greater {
                    Err(SemanticsRefusal::InvalidCandidate {
                        detail: format!(
                            "bounds for `{atom}` have lower {} greater than upper {}",
                            lower.canonical_token(),
                            upper.canonical_token()
                        ),
                    })
                } else {
                    Err(SemanticsRefusal::NeedsNonnegativityWitness {
                        atom: atom.clone(),
                        lower: lower.clone(),
                        upper: upper.clone(),
                    })
                }
            }
            TypedRelationKind::ProductDecomposition { x, y, .. } => {
                Err(SemanticsRefusal::NonlinearTerm {
                    class: "product_decomposition".to_string(),
                    term: format!("{x} * {y}"),
                })
            }
            TypedRelationKind::InductiveRecurrence {
                state,
                next_state,
                driver,
                step_coefficient,
                driver_coefficient,
                constant,
            } => Ok(form_from_terms(
                &[
                    (next_state.as_str(), Rational::one()),
                    (state.as_str(), step_coefficient.neg()),
                    (driver.as_str(), driver_coefficient.neg()),
                ],
                constant.neg(),
            )),
            TypedRelationKind::OpaqueRecurrence {
                state,
                next_state,
                detail,
                ..
            } => Err(SemanticsRefusal::UncertifiedRecurrence {
                state: state.clone(),
                next_state: next_state.clone(),
                detail: detail.clone(),
            }),
            TypedRelationKind::ConditionalCorrection {
                raw,
                corrected,
                modulus,
                borrow,
            } => {
                if modulus.is_zero() {
                    return Err(SemanticsRefusal::InvalidCandidate {
                        detail: format!("conditional correction for `{raw}` has zero modulus"),
                    });
                }
                Ok(form_from_terms(
                    &[
                        (raw.as_str(), Rational::one()),
                        (corrected.as_str(), Rational::from_i64(-1)),
                        (borrow.as_str(), modulus.neg()),
                    ],
                    Rational::zero(),
                ))
            }
        }
    }
}

fn rational_cmp(left: &Rational, right: &Rational) -> std::cmp::Ordering {
    left.numerator()
        .mul(right.denominator())
        .cmp(&right.numerator().mul(left.denominator()))
}

fn form_from_terms(terms: &[(&str, Rational)], constant: Rational) -> Form {
    let mut combined: BTreeMap<String, Rational> = BTreeMap::new();
    for (atom, coefficient) in terms {
        let previous = combined.get(*atom).cloned().unwrap_or_default();
        let updated = previous.add(coefficient);
        if updated.is_zero() {
            combined.remove(*atom);
        } else {
            combined.insert((*atom).to_string(), updated);
        }
    }
    Form::from_parts(constant, combined)
}

fn valid_source_token(token: &str) -> bool {
    if token.is_empty() || token.len() > MAX_ATOM_LEN {
        return false;
    }
    token
        .bytes()
        .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-' || b == b'.')
}

pub fn parse_semantics(text: &str) -> Result<ParsedSemantics, Refusal> {
    let lines = check_lf_document(text, 4)?;
    if lines[0] != SEMANTICS_HEADER {
        return Err(Refusal::UnsupportedHeader {
            found: lines[0].to_string(),
        });
    }
    if lines[1] != SEMANTICS_CLAIM {
        return Err(Refusal::UnsupportedClaim {
            found: lines[1].to_string(),
        });
    }
    let source = lines[2]
        .strip_prefix("source=")
        .ok_or_else(|| malformed(3, "expected source=<token>"))?;
    if !valid_source_token(source) {
        return Err(malformed(3, format!("invalid source token {source:?}")));
    }
    let facts_token = lines[3]
        .strip_prefix("facts=")
        .ok_or_else(|| malformed(4, "expected facts=<n>"))?;
    let fact_count = parse_usize_canonical(facts_token, "semantics fact count")
        .map_err(|detail| malformed(4, detail))?;
    let facts_end = 4 + fact_count;
    if lines.len() <= facts_end {
        return Err(malformed(
            lines.len(),
            "semantics document is missing its nonneg line".to_string(),
        ));
    }
    let mut facts = Vec::with_capacity(fact_count);
    for offset in 0..fact_count {
        let prefix = format!("fact=s{offset} ");
        let line_number = 5 + offset;
        let line = lines[4 + offset];
        if !line.starts_with(&prefix) {
            return Err(malformed(line_number, format!("expected {prefix:?} line")));
        }
        facts.push(form_from_line(line, &prefix, line_number)?);
    }
    let nonneg_line_number = 5 + fact_count;
    let nonneg_token = lines[facts_end]
        .strip_prefix("nonneg=")
        .ok_or_else(|| malformed(nonneg_line_number, "expected nonneg=<n>"))?;
    let nonneg_count = parse_usize_canonical(nonneg_token, "semantics nonneg count")
        .map_err(|detail| malformed(nonneg_line_number, detail))?;
    let expected_lines = facts_end + 1 + nonneg_count;
    if lines.len() != expected_lines {
        return Err(Refusal::DimensionMismatch {
            expected_rows: expected_lines,
            expected_cols: 1,
            actual_rows: lines.len(),
            actual_cols: 1,
            detail: "semantics line count does not match facts/nonneg declaration".to_string(),
        });
    }
    let mut nonnegativity = Vec::with_capacity(nonneg_count);
    let mut seen_nonneg_atoms: BTreeSet<String> = BTreeSet::new();
    for offset in 0..nonneg_count {
        let line_number = facts_end + 2 + offset;
        let line = lines[facts_end + 1 + offset];
        if line.contains('\t') || line.contains("  ") || line.ends_with(' ') {
            return Err(malformed(
                line_number,
                "nonneg line has non-canonical whitespace".to_string(),
            ));
        }
        let tokens: Vec<&str> = line.split(' ').collect();
        if tokens.len() != 4 {
            return Err(malformed(
                line_number,
                format!("expected 4 tokens on nonneg line, got {}", tokens.len()),
            ));
        }
        let expected_id = format!("nonneg=n{offset}");
        if tokens[0] != expected_id {
            return Err(malformed(
                line_number,
                format!("expected nonneg id {expected_id:?}"),
            ));
        }
        let atom = tokens[1]
            .strip_prefix("atom=")
            .ok_or_else(|| malformed(line_number, "expected atom=<atom>"))?;
        if !valid_atom(atom) {
            return Err(malformed(line_number, format!("invalid atom {atom:?}")));
        }
        if !seen_nonneg_atoms.insert(atom.to_string()) {
            return Err(malformed(
                line_number,
                format!("duplicate nonnegativity witness for {atom}"),
            ));
        }
        let lower_token = tokens[2]
            .strip_prefix("lower=")
            .ok_or_else(|| malformed(line_number, "expected lower=<rat>"))?;
        let lower = parse_rational(lower_token).map_err(|detail| malformed(line_number, detail))?;
        let witness_source = tokens[3]
            .strip_prefix("source=")
            .ok_or_else(|| malformed(line_number, "expected source=<token>"))?;
        if !valid_source_token(witness_source) {
            return Err(malformed(
                line_number,
                format!("invalid witness source token {witness_source:?}"),
            ));
        }
        nonnegativity.push(NonnegativityWitness {
            atom: atom.to_string(),
            lower,
            source: witness_source.to_string(),
        });
    }
    Ok(ParsedSemantics {
        source: source.to_string(),
        facts,
        nonnegativity,
    })
}

fn take_field<'a>(
    tokens: &[&'a str],
    position: &mut usize,
    key: &str,
    line: usize,
) -> Result<&'a str, Refusal> {
    if *position >= tokens.len() {
        return Err(malformed(line, format!("missing field {key}=...")));
    }
    let token = tokens[*position];
    let prefix = format!("{key}=");
    let value = token
        .strip_prefix(&prefix)
        .ok_or_else(|| malformed(line, format!("expected {key}=... got {token:?}")))?;
    *position += 1;
    if value.is_empty() {
        return Err(malformed(line, format!("field {key} is empty")));
    }
    Ok(value)
}

fn parse_atom_field(value: &str, line: usize, label: &str) -> Result<String, Refusal> {
    if !valid_atom(value) {
        return Err(malformed(line, format!("invalid {label} atom {value:?}")));
    }
    Ok(value.to_string())
}

fn parse_rat_field(value: &str, line: usize, label: &str) -> Result<Rational, Refusal> {
    parse_rational(value).map_err(|detail| malformed(line, format!("{label}: {detail}")))
}

pub fn parse_typed_relationships(text: &str) -> Result<Vec<TypedCandidate>, Refusal> {
    let lines = check_lf_document(text, 4)?;
    if lines[0] != RELATIONSHIP_HEADER {
        return Err(Refusal::UnsupportedHeader {
            found: lines[0].to_string(),
        });
    }
    if lines[1] != RELATIONSHIP_CLAIM {
        return Err(Refusal::UnsupportedClaim {
            found: lines[1].to_string(),
        });
    }
    let count_token = lines[2]
        .strip_prefix("count=")
        .ok_or_else(|| malformed(3, "expected count=<n>"))?;
    let declared_count = parse_usize_canonical(count_token, "relationship count")
        .map_err(|detail| malformed(3, detail))?;
    let body = &lines[3..];
    if body.len() != declared_count {
        return Err(Refusal::DimensionMismatch {
            expected_rows: declared_count,
            expected_cols: 1,
            actual_rows: body.len(),
            actual_cols: 1,
            detail: "relationship count does not match relationship lines".to_string(),
        });
    }
    let mut candidates = Vec::with_capacity(body.len());
    for (index, line) in body.iter().enumerate() {
        let line_number = 4 + index;
        let bad = |detail: String| malformed(line_number, detail);
        if line.contains('\t') || line.contains("  ") || line.ends_with(' ') {
            return Err(bad(
                "relationship line has non-canonical whitespace".to_string()
            ));
        }
        let tokens: Vec<&str> = line.split(' ').collect();
        let expected_id = format!("relationship=c{index}");
        if tokens[0] != expected_id {
            return Err(bad(format!("expected relationship id {expected_id:?}")));
        }
        let mut position = 1usize;
        let cost_token = take_field(&tokens, &mut position, "cost", line_number)?;
        let cost =
            parse_u64_canonical(cost_token, "relationship cost").map_err(|detail| bad(detail))?;
        if cost == 0 {
            return Err(bad("relationship cost must be positive".to_string()));
        }
        let source_token = take_field(&tokens, &mut position, "source", line_number)?;
        if !valid_source_token(source_token) {
            return Err(bad(format!("invalid source token {source_token:?}")));
        }
        let kind_token = take_field(&tokens, &mut position, "kind", line_number)?;
        let kind = match kind_token {
            "unit" => {
                let atom = parse_atom_field(
                    take_field(&tokens, &mut position, "atom", line_number)?,
                    line_number,
                    "unit",
                )?;
                TypedRelationKind::Unit { atom }
            }
            "equality" => {
                let left = parse_atom_field(
                    take_field(&tokens, &mut position, "left", line_number)?,
                    line_number,
                    "left",
                )?;
                let right = parse_atom_field(
                    take_field(&tokens, &mut position, "right", line_number)?,
                    line_number,
                    "right",
                )?;
                TypedRelationKind::Equality { left, right }
            }
            "affine" => {
                let x = parse_atom_field(
                    take_field(&tokens, &mut position, "x", line_number)?,
                    line_number,
                    "x",
                )?;
                let a = parse_rat_field(
                    take_field(&tokens, &mut position, "a", line_number)?,
                    line_number,
                    "a",
                )?;
                let y = parse_atom_field(
                    take_field(&tokens, &mut position, "y", line_number)?,
                    line_number,
                    "y",
                )?;
                let b = parse_rat_field(
                    take_field(&tokens, &mut position, "b", line_number)?,
                    line_number,
                    "b",
                )?;
                let c = parse_rat_field(
                    take_field(&tokens, &mut position, "c", line_number)?,
                    line_number,
                    "c",
                )?;
                TypedRelationKind::AffineConservation { x, a, y, b, c }
            }
            "congruence" => {
                let x = parse_atom_field(
                    take_field(&tokens, &mut position, "x", line_number)?,
                    line_number,
                    "x",
                )?;
                let y = parse_atom_field(
                    take_field(&tokens, &mut position, "y", line_number)?,
                    line_number,
                    "y",
                )?;
                let modulus = parse_rat_field(
                    take_field(&tokens, &mut position, "modulus", line_number)?,
                    line_number,
                    "modulus",
                )?;
                let quotient_token = take_field(&tokens, &mut position, "quotient", line_number)?;
                let quotient = if quotient_token == "none" {
                    None
                } else {
                    Some(parse_atom_field(quotient_token, line_number, "quotient")?)
                };
                TypedRelationKind::Congruence {
                    x,
                    y,
                    modulus,
                    quotient,
                }
            }
            "carry_bound" => {
                let atom = parse_atom_field(
                    take_field(&tokens, &mut position, "atom", line_number)?,
                    line_number,
                    "carry_bound",
                )?;
                let upper = parse_rat_field(
                    take_field(&tokens, &mut position, "upper", line_number)?,
                    line_number,
                    "upper",
                )?;
                let residue = parse_atom_field(
                    take_field(&tokens, &mut position, "residue", line_number)?,
                    line_number,
                    "residue",
                )?;
                TypedRelationKind::CarryBound {
                    atom,
                    upper,
                    residue,
                }
            }
            "bounds" => {
                let atom = parse_atom_field(
                    take_field(&tokens, &mut position, "atom", line_number)?,
                    line_number,
                    "bounds",
                )?;
                let lower = parse_rat_field(
                    take_field(&tokens, &mut position, "lower", line_number)?,
                    line_number,
                    "lower",
                )?;
                let upper = parse_rat_field(
                    take_field(&tokens, &mut position, "upper", line_number)?,
                    line_number,
                    "upper",
                )?;
                TypedRelationKind::Bounds { atom, lower, upper }
            }
            "product" => {
                let x = parse_atom_field(
                    take_field(&tokens, &mut position, "x", line_number)?,
                    line_number,
                    "product x",
                )?;
                let y = parse_atom_field(
                    take_field(&tokens, &mut position, "y", line_number)?,
                    line_number,
                    "product y",
                )?;
                let low = parse_atom_field(
                    take_field(&tokens, &mut position, "low", line_number)?,
                    line_number,
                    "low",
                )?;
                let base = parse_rat_field(
                    take_field(&tokens, &mut position, "base", line_number)?,
                    line_number,
                    "base",
                )?;
                let high = parse_atom_field(
                    take_field(&tokens, &mut position, "high", line_number)?,
                    line_number,
                    "high",
                )?;
                TypedRelationKind::ProductDecomposition {
                    x,
                    y,
                    low,
                    base,
                    high,
                }
            }
            "recurrence" => {
                let state = parse_atom_field(
                    take_field(&tokens, &mut position, "state", line_number)?,
                    line_number,
                    "state",
                )?;
                let next_state = parse_atom_field(
                    take_field(&tokens, &mut position, "next", line_number)?,
                    line_number,
                    "next",
                )?;
                let driver = parse_atom_field(
                    take_field(&tokens, &mut position, "driver", line_number)?,
                    line_number,
                    "driver",
                )?;
                let step_coefficient = parse_rat_field(
                    take_field(&tokens, &mut position, "a", line_number)?,
                    line_number,
                    "a",
                )?;
                let driver_coefficient = parse_rat_field(
                    take_field(&tokens, &mut position, "b", line_number)?,
                    line_number,
                    "b",
                )?;
                let constant = parse_rat_field(
                    take_field(&tokens, &mut position, "c", line_number)?,
                    line_number,
                    "c",
                )?;
                TypedRelationKind::InductiveRecurrence {
                    state,
                    next_state,
                    driver,
                    step_coefficient,
                    driver_coefficient,
                    constant,
                }
            }
            "opaque_recurrence" => {
                let state = parse_atom_field(
                    take_field(&tokens, &mut position, "state", line_number)?,
                    line_number,
                    "state",
                )?;
                let next_state = parse_atom_field(
                    take_field(&tokens, &mut position, "next", line_number)?,
                    line_number,
                    "next",
                )?;
                let driver = parse_atom_field(
                    take_field(&tokens, &mut position, "driver", line_number)?,
                    line_number,
                    "driver",
                )?;
                let detail = take_field(&tokens, &mut position, "detail", line_number)?;
                if !valid_source_token(detail) {
                    return Err(bad(format!("invalid detail token {detail:?}")));
                }
                TypedRelationKind::OpaqueRecurrence {
                    state,
                    next_state,
                    driver,
                    detail: detail.to_string(),
                }
            }
            "correction" => {
                let raw = parse_atom_field(
                    take_field(&tokens, &mut position, "raw", line_number)?,
                    line_number,
                    "raw",
                )?;
                let corrected = parse_atom_field(
                    take_field(&tokens, &mut position, "corrected", line_number)?,
                    line_number,
                    "corrected",
                )?;
                let modulus = parse_rat_field(
                    take_field(&tokens, &mut position, "modulus", line_number)?,
                    line_number,
                    "modulus",
                )?;
                let borrow = parse_atom_field(
                    take_field(&tokens, &mut position, "borrow", line_number)?,
                    line_number,
                    "borrow",
                )?;
                TypedRelationKind::ConditionalCorrection {
                    raw,
                    corrected,
                    modulus,
                    borrow,
                }
            }
            other => {
                return Err(bad(format!("unknown relationship kind {other:?}")));
            }
        };
        if position != tokens.len() {
            return Err(bad(format!(
                "unexpected trailing token {:?}",
                tokens[position]
            )));
        }
        candidates.push(TypedCandidate {
            index,
            cost,
            source: source_token.to_string(),
            kind,
        });
    }
    Ok(candidates)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RangeWitness {
    pub residue: String,
    pub lower: String,
    pub source: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SpanEvidence {
    pub semantics_facts: usize,
    pub rank_facts: usize,
    pub rank_with_relation: usize,
    pub scale: String,
    pub lambda: Vec<String>,
    pub mu: Vec<String>,
    pub identity_verified: bool,
    pub matrix_residual_verified: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CandidateValidation {
    pub relation: Option<Form>,
    pub certified: bool,
    pub evidence: Option<SpanEvidence>,
    pub range: Option<RangeWitness>,
    pub refusal: Option<SemanticsRefusal>,
}

enum SpanOutcome {
    InSpan(SpanEvidence),
    NotInSpan {
        rank_facts: usize,
        rank_with_relation: usize,
    },
}

fn verify_relation_in_span(facts: &[Form], relation: &Form) -> Result<SpanOutcome, Refusal> {
    let dummy = Candidate {
        index: 0,
        cost: 1,
        form: relation.clone(),
    };
    let base = ParsedBase::from_parts(relation.clone(), facts.to_vec(), None)?;
    let universe = Universe::build(&base, &[dummy]);
    let target_row = universe.row_of_form(relation);
    let fact_rows: Vec<Row> = facts
        .iter()
        .map(|fact| universe.row_of_form(fact))
        .collect();
    let mut state = IncrementalState::empty(universe.cols, &target_row);
    for row in &fact_rows {
        state.add_original_row(row.clone());
    }
    let rank_facts = state.rank();
    if state.target_in_span() {
        let lambda = state.extract_lambda(&target_row)?;
        let (scale, coeffs) = rational_lambda_to_scaled(&lambda)?;
        verify_forms_identity(relation, facts, &scale, &coeffs)?;
        verify_matrix_residual(universe.cols, &fact_rows, &target_row, &scale, &coeffs)?;
        return Ok(SpanOutcome::InSpan(SpanEvidence {
            semantics_facts: facts.len(),
            rank_facts,
            rank_with_relation: rank_facts,
            scale: scale.to_string(),
            lambda: lambda.iter().map(Rational::canonical_token).collect(),
            mu: coeffs.iter().map(|c| c.to_string()).collect(),
            identity_verified: true,
            matrix_residual_verified: true,
        }));
    }
    let mut extended = IncrementalState::empty(universe.cols, &target_row);
    for row in &fact_rows {
        extended.add_original_row(row.clone());
    }
    extended.add_original_row(target_row.clone());
    Ok(SpanOutcome::NotInSpan {
        rank_facts,
        rank_with_relation: extended.rank(),
    })
}

fn semantics_nonnegativity_for<'a>(
    semantics: &'a ParsedSemantics,
    atom: &str,
) -> Option<&'a NonnegativityWitness> {
    semantics
        .nonnegativity
        .iter()
        .find(|witness| witness.atom == atom)
}

fn validate_candidate(
    candidate: &TypedCandidate,
    semantics: &ParsedSemantics,
) -> Result<CandidateValidation, Refusal> {
    let relation = match candidate.relation() {
        Ok(relation) => relation,
        Err(refusal) => {
            return Ok(CandidateValidation {
                relation: None,
                certified: false,
                evidence: None,
                range: None,
                refusal: Some(refusal),
            });
        }
    };
    let mut range: Option<RangeWitness> = None;
    if let TypedRelationKind::CarryBound {
        atom,
        upper,
        residue,
    } = &candidate.kind
    {
        match semantics_nonnegativity_for(semantics, residue) {
            Some(witness) if witness.lower.numerator().sign() >= 0 => {
                range = Some(RangeWitness {
                    residue: residue.clone(),
                    lower: witness.lower.canonical_token(),
                    source: witness.source.clone(),
                });
            }
            _ => {
                return Ok(CandidateValidation {
                    relation: Some(relation),
                    certified: false,
                    evidence: None,
                    range: None,
                    refusal: Some(SemanticsRefusal::NeedsNonnegativityWitness {
                        atom: atom.clone(),
                        lower: Rational::zero(),
                        upper: upper.clone(),
                    }),
                });
            }
        }
    }
    match verify_relation_in_span(&semantics.facts, &relation)? {
        SpanOutcome::InSpan(evidence) => Ok(CandidateValidation {
            relation: Some(relation),
            certified: true,
            evidence: Some(evidence),
            range,
            refusal: None,
        }),
        SpanOutcome::NotInSpan {
            rank_facts,
            rank_with_relation,
        } => {
            let contradiction = Form::from_parts(Rational::one(), BTreeMap::new());
            let mut augmented = semantics.facts.clone();
            augmented.push(relation.clone());
            let refuted = match verify_relation_in_span(&augmented, &contradiction)? {
                SpanOutcome::InSpan(_) => true,
                SpanOutcome::NotInSpan { .. } => false,
            };
            let refusal = if refuted {
                SemanticsRefusal::FalseUnderFacts {
                    relation: relation.canonical_token(),
                    detail: format!(
                        "supplied semantics facts plus candidate derive 1 = 0 (rank {rank_facts} -> {rank_with_relation})"
                    ),
                }
            } else {
                SemanticsRefusal::NotEntailed {
                    relation: relation.canonical_token(),
                    detail: format!(
                        "relation is not in the exact rational span of semantics facts (rank {rank_facts} -> {rank_with_relation})"
                    ),
                }
            };
            Ok(CandidateValidation {
                relation: Some(relation),
                certified: false,
                evidence: None,
                range,
                refusal: Some(refusal),
            })
        }
    }
}

pub struct DiscoveryPrepared {
    pub base: ParsedBase,
    pub semantics: ParsedSemantics,
    pub candidates: Vec<TypedCandidate>,
    pub validations: Vec<CandidateValidation>,
    pub universe: Universe,
    pub target_row: Row,
    pub base_rows: Vec<Row>,
    pub candidate_rows: Vec<Option<Row>>,
}

pub fn prepare_discovery(
    system_text: &str,
    semantics_text: &str,
    relationships_text: &str,
) -> Result<DiscoveryPrepared, Refusal> {
    let base = parse_system(system_text)?;
    let semantics = parse_semantics(semantics_text)?;
    let candidates = parse_typed_relationships(relationships_text)?;
    let contradiction = Form::from_parts(Rational::one(), BTreeMap::new());
    if let SpanOutcome::InSpan(_) = verify_relation_in_span(&semantics.facts, &contradiction)? {
        return Err(Refusal::Inconsistent {
            detail: "declared semantics facts derive 1 = 0".to_string(),
            witness: String::new(),
        });
    }
    let mut validations = Vec::with_capacity(candidates.len());
    for candidate in &candidates {
        validations.push(validate_candidate(candidate, &semantics)?);
    }
    let relation_forms: Vec<Option<Form>> = validations
        .iter()
        .map(|validation| validation.relation.clone())
        .collect();
    let dummy_candidates: Vec<Candidate> = relation_forms
        .iter()
        .enumerate()
        .filter_map(|(index, form)| {
            form.clone().map(|form| Candidate {
                index,
                cost: candidates[index].cost,
                form,
            })
        })
        .collect();
    let universe = Universe::build(&base, &dummy_candidates);
    let target_row = universe.row_of_form(&base.target);
    let base_rows: Vec<Row> = base
        .facts
        .iter()
        .map(|fact| universe.row_of_form(fact))
        .collect();
    let candidate_rows: Vec<Option<Row>> = relation_forms
        .iter()
        .map(|form| form.as_ref().map(|relation| universe.row_of_form(relation)))
        .collect();
    Ok(DiscoveryPrepared {
        base,
        semantics,
        candidates,
        validations,
        universe,
        target_row,
        base_rows,
        candidate_rows,
    })
}

#[derive(Clone, Debug)]
pub struct DiscoveryStepEval {
    pub candidate: usize,
    pub kind: String,
    pub dot: Option<Rational>,
    pub outcome: String,
}

#[derive(Clone, Debug)]
pub struct DiscoveryStepRecord {
    pub step: usize,
    pub witness: String,
    pub witness_lead: usize,
    pub evaluations: Vec<DiscoveryStepEval>,
    pub selected: Option<usize>,
    pub selected_dot: Option<Rational>,
    pub rank_after: usize,
    pub nullspace_dim_after: usize,
    pub target_in_span_after: bool,
}

#[derive(Clone, Debug)]
pub struct DiscoveryCandidateRecord {
    pub candidate: usize,
    pub kind: String,
    pub source: String,
    pub cost: u64,
    pub render: String,
    pub relation: Option<String>,
    pub validated: bool,
    pub evidence: Option<SpanEvidence>,
    pub range: Option<RangeWitness>,
    pub refusal: Option<SemanticsRefusal>,
    pub first_obstruction_dot: Option<Rational>,
    pub status: String,
    pub relationship_index: Option<usize>,
}

#[derive(Clone, Debug)]
pub struct DiscoveryRelationshipRecord {
    pub candidate: usize,
    pub kind: String,
    pub source: String,
    pub render: String,
    pub relation: String,
    pub obstruction_dot: Rational,
    pub evidence: Option<SpanEvidence>,
    pub range: Option<RangeWitness>,
}

pub struct DiscoveryResult {
    pub schedule: Schedule,
    pub source: String,
    pub semantics_facts: usize,
    pub semantics_nonneg: usize,
    pub initial_in_span: bool,
    pub initial_rank: usize,
    pub initial_nullspace_dim: usize,
    pub initial_witness: Option<String>,
    pub initial_witness_lead: Option<usize>,
    pub initial_witness_exact: bool,
    pub steps: Vec<DiscoveryStepRecord>,
    pub relationships: Vec<DiscoveryRelationshipRecord>,
    pub candidates: Vec<DiscoveryCandidateRecord>,
    pub accepted: Vec<usize>,
    pub removed_by_minimisation: Vec<usize>,
    pub refusal: Option<Refusal>,
    pub certificate: Option<CertificateResult>,
    pub final_rank: usize,
    pub final_nullspace_dim: usize,
    pub final_target_in_span: bool,
    pub required_each: bool,
    pub removal_witnesses: Vec<(usize, String)>,
    pub ops: Ops,
    pub witness_checked: u64,
}

fn state_from_rows(cols: usize, target_row: &Row, rows: &[Row]) -> IncrementalState {
    let mut state = IncrementalState::empty(cols, target_row);
    for row in rows {
        state.add_original_row(row.clone());
    }
    state
}

fn select_relevant(
    schedule: Schedule,
    relevant: &[(usize, Rational)],
    candidates: &[TypedCandidate],
) -> usize {
    match schedule {
        Schedule::Input => relevant
            .iter()
            .min_by_key(|(index, _)| *index)
            .map(|(index, _)| *index)
            .expect("relevant nonempty"),
        Schedule::Cost => relevant
            .iter()
            .min_by(|(a, adot), (b, bdot)| {
                let ca = candidates[*a].cost;
                let cb = candidates[*b].cost;
                ca.cmp(&cb)
                    .then_with(|| bdot.abs().cmp_exact(&adot.abs()))
                    .then_with(|| a.cmp(b))
            })
            .map(|(index, _)| *index)
            .expect("relevant nonempty"),
        Schedule::Effect => relevant
            .iter()
            .min_by(|(a, adot), (b, bdot)| {
                bdot.abs()
                    .cmp_exact(&adot.abs())
                    .then_with(|| candidates[*a].cost.cmp(&candidates[*b].cost))
                    .then_with(|| a.cmp(b))
            })
            .map(|(index, _)| *index)
            .expect("relevant nonempty"),
        Schedule::Ratio => relevant
            .iter()
            .min_by(|(a, adot), (b, bdot)| {
                bdot.abs()
                    .cmp_abs_ratio(candidates[*b].cost, &adot.abs(), candidates[*a].cost)
                    .then_with(|| candidates[*a].cost.cmp(&candidates[*b].cost))
                    .then_with(|| a.cmp(b))
            })
            .map(|(index, _)| *index)
            .expect("relevant nonempty"),
    }
}

pub fn run_discovery(
    prepared: DiscoveryPrepared,
    schedule: Schedule,
    max_steps: usize,
) -> DiscoveryResult {
    let DiscoveryPrepared {
        base,
        semantics,
        candidates,
        validations,
        universe,
        target_row,
        base_rows,
        candidate_rows,
    } = prepared;
    let mut state = state_from_rows(universe.cols, &target_row, &base_rows);
    let initial_rank = state.rank();
    let initial_nullspace_dim = state.nullspace_dim();
    let initial_in_span = state.target_in_span();
    let initial_witness_full = state.obstruction_witness();
    let initial_witness_exact = initial_witness_full
        .as_ref()
        .map(|witness| witness.satisfies(&base_rows, &target_row))
        .unwrap_or(true);
    let initial_witness = initial_witness_full
        .as_ref()
        .map(|witness| witness.render(&universe));
    let initial_witness_lead = initial_witness_full.as_ref().map(|witness| witness.lead);

    let mut steps: Vec<DiscoveryStepRecord> = Vec::new();
    let mut accepted: Vec<usize> = Vec::new();
    let mut ever_selected = vec![false; candidates.len()];
    let mut first_dot: Vec<Option<Rational>> = vec![None; candidates.len()];
    let mut selected_dot: Vec<Option<Rational>> = vec![None; candidates.len()];
    let mut refusal: Option<Refusal> = None;
    let mut witness_checked = 0u64;

    loop {
        if state.target_in_span() {
            break;
        }
        if steps.len() >= max_steps {
            let witness = state
                .obstruction_witness()
                .map(|w| w.render(&universe))
                .unwrap_or_else(|| "none".to_string());
            refusal = Some(Refusal::Exhausted {
                stage: "step_limit".to_string(),
                detail: format!("max steps {max_steps} reached; {witness}"),
            });
            break;
        }
        let Some(witness) = state.obstruction_witness() else {
            refusal = Some(Refusal::VerificationFailed {
                detail: "target out of span but no obstruction witness exists".to_string(),
            });
            break;
        };
        if !witness.satisfies(&state.original_rows, &target_row) {
            refusal = Some(Refusal::VerificationFailed {
                detail: "obstruction witness failed exact A v = 0, e^T v = 1 check".to_string(),
            });
            break;
        }
        witness_checked += 1;
        state.ops.witness_checks += 1;
        let witness_text = witness.render(&universe);
        let mut evaluations = Vec::with_capacity(candidates.len());
        let mut relevant: Vec<(usize, Rational)> = Vec::new();
        for (index, validation) in validations.iter().enumerate() {
            let dot = candidate_rows[index]
                .as_ref()
                .map(|row| row_dot(row, &witness.vector).0);
            if first_dot[index].is_none() {
                if let Some(value) = &dot {
                    first_dot[index] = Some(value.clone());
                }
            }
            let outcome = if !validation.certified {
                "refused".to_string()
            } else if accepted.contains(&index) {
                "adopted".to_string()
            } else {
                let Some(dot_value) = &dot else {
                    refusal = Some(Refusal::VerificationFailed {
                        detail: format!("certified candidate c{index} has no relation row"),
                    });
                    break;
                };
                if dot_value.is_zero() {
                    state.ops.candidates_rejected_irrelevant += 1;
                    "irrelevant".to_string()
                } else {
                    relevant.push((index, dot_value.clone()));
                    "relevant".to_string()
                }
            };
            evaluations.push(DiscoveryStepEval {
                candidate: index,
                kind: candidates[index].class_str().to_string(),
                dot,
                outcome,
            });
        }
        if refusal.is_some() {
            break;
        }
        if relevant.is_empty() {
            refusal = Some(Refusal::Obstructed {
                detail: "target is outside the exact span of the current facts and no certified remaining candidate has r^T v != 0".to_string(),
                witness: witness_text.clone(),
            });
            steps.push(DiscoveryStepRecord {
                step: steps.len() + 1,
                witness: witness_text,
                witness_lead: witness.lead,
                evaluations,
                selected: None,
                selected_dot: None,
                rank_after: state.rank(),
                nullspace_dim_after: state.nullspace_dim(),
                target_in_span_after: state.target_in_span(),
            });
            break;
        }
        let selected_index = select_relevant(schedule, &relevant, &candidates);
        let selected_value = relevant
            .iter()
            .find(|(index, _)| *index == selected_index)
            .map(|(_, dot)| dot.clone())
            .expect("selected candidate present");
        for evaluation in &mut evaluations {
            if evaluation.candidate == selected_index {
                evaluation.outcome = "selected".to_string();
            }
        }
        let row = candidate_rows[selected_index]
            .clone()
            .expect("selected candidate has relation row");
        let status = state.add_original_row(row);
        if let AddStatus::Dependent { .. } = status {
            refusal = Some(Refusal::VerificationFailed {
                detail: format!(
                    "selected candidate c{selected_index} had r^T v != 0 but reduced to a dependent row"
                ),
            });
            break;
        }
        state.ops.candidates_accepted += 1;
        accepted.push(selected_index);
        ever_selected[selected_index] = true;
        selected_dot[selected_index] = Some(selected_value.clone());
        steps.push(DiscoveryStepRecord {
            step: steps.len() + 1,
            witness: witness_text,
            witness_lead: witness.lead,
            evaluations,
            selected: Some(selected_index),
            selected_dot: Some(selected_value),
            rank_after: state.rank(),
            nullspace_dim_after: state.nullspace_dim(),
            target_in_span_after: state.target_in_span(),
        });
    }

    let mut kept = accepted.clone();
    let mut removed_by_minimisation: Vec<usize> = Vec::new();
    if refusal.is_none() && state.target_in_span() {
        let mut position = 0usize;
        while position < kept.len() {
            let mut rows: Vec<Row> = base_rows.clone();
            for (other, candidate_index) in kept.iter().enumerate() {
                if other != position {
                    rows.push(
                        candidate_rows[*candidate_index]
                            .clone()
                            .expect("kept candidate has row"),
                    );
                }
            }
            let trial = state_from_rows(universe.cols, &target_row, &rows);
            if trial.target_in_span() {
                removed_by_minimisation.push(kept.remove(position));
            } else {
                position += 1;
            }
        }
    }

    let mut certificate: Option<CertificateResult> = None;
    let mut required_each = true;
    let mut removal_witnesses: Vec<(usize, String)> = Vec::new();
    let mut final_rows = base_rows.clone();
    for candidate_index in &kept {
        final_rows.push(
            candidate_rows[*candidate_index]
                .clone()
                .expect("kept candidate has row"),
        );
    }
    let mut final_state = state_from_rows(universe.cols, &target_row, &final_rows);
    if refusal.is_none() && state.target_in_span() {
        let lambda = match final_state.extract_lambda(&target_row) {
            Ok(lambda) => lambda,
            Err(error) => {
                refusal = Some(error);
                Vec::new()
            }
        };
        if refusal.is_none() {
            let (scale, coeffs) = match rational_lambda_to_scaled(&lambda) {
                Ok(pair) => pair,
                Err(error) => {
                    refusal = Some(error);
                    (ExactInt::zero(), Vec::new())
                }
            };
            if refusal.is_none() {
                let mut facts = base.facts.clone();
                for candidate_index in &kept {
                    facts.push(
                        validations[*candidate_index]
                            .relation
                            .clone()
                            .expect("kept candidate certified"),
                    );
                }
                let rebuilt_rows: Vec<Row> = facts
                    .iter()
                    .map(|fact| universe.row_of_form(fact))
                    .collect();
                if rebuilt_rows != final_rows {
                    refusal = Some(Refusal::VerificationFailed {
                        detail: "rebuilt final rows differ from incremental originals".to_string(),
                    });
                } else {
                    match verify_forms_identity(&base.target, &facts, &scale, &coeffs) {
                        Ok(forms_terms_checked) => {
                            match verify_matrix_residual(
                                universe.cols,
                                &rebuilt_rows,
                                &target_row,
                                &scale,
                                &coeffs,
                            ) {
                                Ok(residual_rows) => {
                                    final_state.ops.exact_verifications += 1;
                                    let payload =
                                        canonical_payload(&scale, &base.target, &facts, &coeffs);
                                    let digest = sha256_hex(payload.as_bytes());
                                    let payload_bytes = payload.as_bytes().len();
                                    let text = format!("{payload}digest=sha256:{digest}\n");
                                    let nonzero_coeffs =
                                        coeffs.iter().filter(|value| !value.is_zero()).count();
                                    certificate = Some(CertificateResult {
                                        scale,
                                        coeffs,
                                        nonzero_coeffs,
                                        digest,
                                        payload_bytes,
                                        text,
                                        residual_rows,
                                        facts,
                                        forms_terms_checked,
                                    });
                                }
                                Err(error) => refusal = Some(error),
                            }
                        }
                        Err(error) => refusal = Some(error),
                    }
                }
            }
        }
        for removal_index in &kept {
            let mut rows: Vec<Row> = base_rows.clone();
            for candidate_index in &kept {
                if candidate_index != removal_index {
                    rows.push(
                        candidate_rows[*candidate_index]
                            .clone()
                            .expect("kept candidate has row"),
                    );
                }
            }
            let without = state_from_rows(universe.cols, &target_row, &rows);
            if without.target_in_span() {
                required_each = false;
            } else if let Some(witness) = without.obstruction_witness() {
                removal_witnesses.push((*removal_index, witness.render(&universe)));
            }
        }
    }

    let final_rank = final_state.rank();
    let final_nullspace_dim = final_state.nullspace_dim();
    let final_target_in_span = final_state.target_in_span();
    let ops = state.ops.clone();
    let (relationship_records, candidate_records) = build_discovery_records(
        &candidates,
        &validations,
        &kept,
        &removed_by_minimisation,
        &ever_selected,
        &first_dot,
        &selected_dot,
    );
    DiscoveryResult {
        schedule,
        source: semantics.source,
        semantics_facts: semantics.facts.len(),
        semantics_nonneg: semantics.nonnegativity.len(),
        initial_in_span,
        initial_rank,
        initial_nullspace_dim,
        initial_witness,
        initial_witness_lead,
        initial_witness_exact,
        steps,
        relationships: relationship_records,
        candidates: candidate_records,
        accepted: kept,
        removed_by_minimisation,
        refusal,
        certificate,
        final_rank,
        final_nullspace_dim,
        final_target_in_span,
        required_each,
        removal_witnesses,
        ops,
        witness_checked,
    }
}

#[allow(clippy::too_many_arguments)]
fn build_discovery_records(
    candidates: &[TypedCandidate],
    validations: &[CandidateValidation],
    kept: &[usize],
    removed_by_minimisation: &[usize],
    ever_selected: &[bool],
    first_dot: &[Option<Rational>],
    selected_dot: &[Option<Rational>],
) -> (
    Vec<DiscoveryRelationshipRecord>,
    Vec<DiscoveryCandidateRecord>,
) {
    let relationships: Vec<DiscoveryRelationshipRecord> = kept
        .iter()
        .map(|candidate_index| {
            let candidate = &candidates[*candidate_index];
            let validation = &validations[*candidate_index];
            DiscoveryRelationshipRecord {
                candidate: *candidate_index,
                kind: candidate.class_str().to_string(),
                source: candidate.source.clone(),
                render: candidate.render(),
                relation: validation
                    .relation
                    .as_ref()
                    .expect("kept candidate has relation")
                    .canonical_token(),
                obstruction_dot: selected_dot[*candidate_index].clone().unwrap_or_default(),
                evidence: validation.evidence.clone(),
                range: validation.range.clone(),
            }
        })
        .collect();
    let candidates_records: Vec<DiscoveryCandidateRecord> = candidates
        .iter()
        .enumerate()
        .map(|(index, candidate)| {
            let validation = &validations[index];
            let (status, relationship_index) = if validation.refusal.is_some() {
                ("refused".to_string(), None)
            } else if let Some(position) = kept.iter().position(|i| *i == index) {
                ("adopted".to_string(), Some(position))
            } else if ever_selected[index] {
                ("adopted_removed_by_minimisation".to_string(), None)
            } else if removed_by_minimisation.contains(&index) {
                ("adopted_removed_by_minimisation".to_string(), None)
            } else if first_dot[index]
                .as_ref()
                .map(Rational::is_zero)
                .unwrap_or(false)
            {
                ("irrelevant".to_string(), None)
            } else {
                ("not_selected".to_string(), None)
            };
            DiscoveryCandidateRecord {
                candidate: index,
                kind: candidate.class_str().to_string(),
                source: candidate.source.clone(),
                cost: candidate.cost,
                render: candidate.render(),
                relation: validation.relation.as_ref().map(Form::canonical_token),
                validated: validation.certified,
                evidence: validation.evidence.clone(),
                range: validation.range.clone(),
                refusal: validation.refusal.clone(),
                first_obstruction_dot: first_dot[index].clone(),
                status,
                relationship_index,
            }
        })
        .collect();
    (relationships, candidates_records)
}

fn span_evidence_json(evidence: &SpanEvidence) -> String {
    format!(
        "{{\"semantics_facts\":{},\"rank_facts\":{},\"rank_with_relation\":{},\"scale\":{},\"lambda\":[{}],\"mu\":[{}],\"identity_verified\":{},\"matrix_residual_verified\":{}}}",
        evidence.semantics_facts,
        evidence.rank_facts,
        evidence.rank_with_relation,
        json_escape(&evidence.scale),
        evidence
            .lambda
            .iter()
            .map(|value| json_escape(value))
            .collect::<Vec<_>>()
            .join(","),
        evidence
            .mu
            .iter()
            .map(|value| json_escape(value))
            .collect::<Vec<_>>()
            .join(","),
        evidence.identity_verified,
        evidence.matrix_residual_verified
    )
}

fn range_witness_json(range: &RangeWitness) -> String {
    format!(
        "{{\"residue\":{},\"lower\":{},\"witness_source\":{}}}",
        json_escape(&range.residue),
        json_escape(&range.lower),
        json_escape(&range.source)
    )
}

fn semantics_refusal_json(refusal: &SemanticsRefusal) -> String {
    format!(
        "{{\"kind\":{},\"message\":{}}}",
        json_escape(refusal.kind()),
        json_escape(&refusal.render())
    )
}

pub fn discovery_json(result: &DiscoveryResult) -> String {
    let steps = result
        .steps
        .iter()
        .map(|step| {
            let evaluations = step
                .evaluations
                .iter()
                .map(|evaluation| {
                    format!(
                        "{{\"candidate\":{},\"kind\":{},\"dot\":{},\"outcome\":{}}}",
                        evaluation.candidate,
                        json_escape(&evaluation.kind),
                        match &evaluation.dot {
                            Some(dot) => json_escape(&dot.canonical_token()),
                            None => "null".to_string(),
                        },
                        json_escape(&evaluation.outcome)
                    )
                })
                .collect::<Vec<_>>()
                .join(",");
            format!(
                "{{\"step\":{},\"witness\":{},\"witness_lead\":{},\"evaluations\":[{}],\"selected\":{},\"selected_dot\":{},\"rank_after\":{},\"nullspace_dim_after\":{},\"target_in_span_after\":{}}}",
                step.step,
                json_escape(&step.witness),
                step.witness_lead,
                evaluations,
                match step.selected {
                    Some(index) => index.to_string(),
                    None => "null".to_string(),
                },
                match &step.selected_dot {
                    Some(dot) => json_escape(&dot.canonical_token()),
                    None => "null".to_string(),
                },
                step.rank_after,
                step.nullspace_dim_after,
                step.target_in_span_after
            )
        })
        .collect::<Vec<_>>()
        .join(",");
    let relationships = result
        .relationships
        .iter()
        .map(|relationship| {
            format!(
                "{{\"candidate\":{},\"kind\":{},\"source\":{},\"render\":{},\"relation\":{},\"obstruction_dot\":{},\"evidence\":{},\"range_witness\":{}}}",
                relationship.candidate,
                json_escape(&relationship.kind),
                json_escape(&relationship.source),
                json_escape(&relationship.render),
                json_escape(&relationship.relation),
                json_escape(&relationship.obstruction_dot.canonical_token()),
                relationship
                    .evidence
                    .as_ref()
                    .map(span_evidence_json)
                    .unwrap_or_else(|| "null".to_string()),
                relationship
                    .range
                    .as_ref()
                    .map(range_witness_json)
                    .unwrap_or_else(|| "null".to_string())
            )
        })
        .collect::<Vec<_>>()
        .join(",");
    let candidates = result
        .candidates
        .iter()
        .map(|candidate| {
            format!(
                "{{\"candidate\":{},\"kind\":{},\"source\":{},\"cost\":{},\"render\":{},\"relation\":{},\"validated\":{},\"evidence\":{},\"range_witness\":{},\"refusal\":{},\"first_obstruction_dot\":{},\"status\":{},\"relationship_index\":{}}}",
                candidate.candidate,
                json_escape(&candidate.kind),
                json_escape(&candidate.source),
                candidate.cost,
                json_escape(&candidate.render),
                match &candidate.relation {
                    Some(relation) => json_escape(relation),
                    None => "null".to_string(),
                },
                candidate.validated,
                candidate
                    .evidence
                    .as_ref()
                    .map(span_evidence_json)
                    .unwrap_or_else(|| "null".to_string()),
                candidate
                    .range
                    .as_ref()
                    .map(range_witness_json)
                    .unwrap_or_else(|| "null".to_string()),
                candidate
                    .refusal
                    .as_ref()
                    .map(semantics_refusal_json)
                    .unwrap_or_else(|| "null".to_string()),
                match &candidate.first_obstruction_dot {
                    Some(dot) => json_escape(&dot.canonical_token()),
                    None => "null".to_string(),
                },
                json_escape(&candidate.status),
                match candidate.relationship_index {
                    Some(index) => index.to_string(),
                    None => "null".to_string(),
                }
            )
        })
        .collect::<Vec<_>>()
        .join(",");
    let accepted = result
        .accepted
        .iter()
        .map(|index| format!("c{index}"))
        .map(|id| json_escape(&id))
        .collect::<Vec<_>>()
        .join(",");
    let removed = result
        .removed_by_minimisation
        .iter()
        .map(|index| format!("c{index}"))
        .map(|id| json_escape(&id))
        .collect::<Vec<_>>()
        .join(",");
    let refusal = match &result.refusal {
        Some(refusal) => format!(
            "{{\"kind\":{},\"message\":{}}}",
            json_escape(refusal.kind()),
            json_escape(&refusal.to_string())
        ),
        None => "null".to_string(),
    };
    let certificate = match &result.certificate {
        Some(cert) => certificate_json(cert),
        None => "null".to_string(),
    };
    let removal_witnesses = result
        .removal_witnesses
        .iter()
        .map(|(index, witness)| {
            format!(
                "{{\"candidate\":\"c{index}\",\"witness\":{}}}",
                json_escape(witness)
            )
        })
        .collect::<Vec<_>>()
        .join(",");
    let initial_obstruction = match &result.initial_witness {
        Some(witness) => format!(
            "{{\"witness\":{},\"witness_lead\":{},\"exact_A_v_zero_and_e_dot_v_one\":{}}}",
            json_escape(witness),
            result
                .initial_witness_lead
                .map(|lead| lead.to_string())
                .unwrap_or_else(|| "null".to_string()),
            result.initial_witness_exact
        ),
        None => "null".to_string(),
    };
    format!(
        "{{\"schema\":\"tekmerion.dsfb-discovery/1\",\"success\":{},\"schedule\":{},\"semantics\":{{\"source\":{},\"facts\":{},\"nonnegativity_witnesses\":{}}},\"initial_in_span\":{},\"initial_rank\":{},\"initial_nullspace_dim\":{},\"initial_obstruction\":{},\"steps\":[{}],\"relationships\":[{}],\"candidates\":[{}],\"accepted\":[{}],\"removed_by_minimisation\":[{}],\"final\":{{\"rank\":{},\"nullspace_dim\":{},\"target_in_span\":{},\"required_each\":{},\"removal_witnesses\":[{}]}},\"refusal\":{},\"certificate\":{},\"ops\":{},\"witness_checked\":{}}}",
        result.refusal.is_none() && result.certificate.is_some(),
        json_escape(result.schedule.name()),
        json_escape(&result.source),
        result.semantics_facts,
        result.semantics_nonneg,
        result.initial_in_span,
        result.initial_rank,
        result.initial_nullspace_dim,
        initial_obstruction,
        steps,
        relationships,
        candidates,
        accepted,
        removed,
        result.final_rank,
        result.final_nullspace_dim,
        result.final_target_in_span,
        result.required_each,
        removal_witnesses,
        refusal,
        certificate,
        ops_json(&result.ops),
        result.witness_checked
    )
}

fn run_discover_cli(args: &[String]) -> i32 {
    if args.len() < 3 {
        usage();
        return 2;
    }
    let system_path = args[2].clone();
    let mut semantics_path: Option<String> = None;
    let mut relationships_path: Option<String> = None;
    let mut schedule = Schedule::Cost;
    let mut out_path: Option<String> = None;
    let mut json = false;
    let mut max_steps = usize::MAX;
    let mut index = 3usize;
    while index < args.len() {
        match args[index].as_str() {
            "--semantics" => match parse_flag_value(args, &mut index, "--semantics") {
                Ok(value) => semantics_path = Some(value),
                Err(detail) => {
                    eprintln!("REFUSED malformed: {detail}");
                    return 2;
                }
            },
            "--relationships" => match parse_flag_value(args, &mut index, "--relationships") {
                Ok(value) => relationships_path = Some(value),
                Err(detail) => {
                    eprintln!("REFUSED malformed: {detail}");
                    return 2;
                }
            },
            "--schedule" => match parse_flag_value(args, &mut index, "--schedule") {
                Ok(value) => match Schedule::parse(&value) {
                    Some(parsed) => schedule = parsed,
                    None => {
                        eprintln!("REFUSED malformed: unknown schedule {value:?}");
                        return 2;
                    }
                },
                Err(detail) => {
                    eprintln!("REFUSED malformed: {detail}");
                    return 2;
                }
            },
            "--out" => match parse_flag_value(args, &mut index, "--out") {
                Ok(value) => out_path = Some(value),
                Err(detail) => {
                    eprintln!("REFUSED malformed: {detail}");
                    return 2;
                }
            },
            "--json" => json = true,
            "--max-steps" => match parse_flag_value(args, &mut index, "--max-steps") {
                Ok(value) => match parse_usize_arg(&value, "--max-steps") {
                    Ok(parsed) => max_steps = parsed,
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
            other => {
                eprintln!("REFUSED malformed: unknown option {other:?}");
                return 2;
            }
        }
        index += 1;
    }
    let Some(semantics_path) = semantics_path else {
        eprintln!("REFUSED malformed: missing --semantics <file>");
        return 2;
    };
    let Some(relationships_path) = relationships_path else {
        eprintln!("REFUSED malformed: missing --relationships <file>");
        return 2;
    };
    let system_text = match read_text(&system_path) {
        Ok(text) => text,
        Err(refusal) => {
            eprintln!("REFUSED {refusal}");
            return 2;
        }
    };
    let semantics_text = match read_text(&semantics_path) {
        Ok(text) => text,
        Err(refusal) => {
            eprintln!("REFUSED {refusal}");
            return 2;
        }
    };
    let relationships_text = match read_text(&relationships_path) {
        Ok(text) => text,
        Err(refusal) => {
            eprintln!("REFUSED {refusal}");
            return 2;
        }
    };
    let prepared = match prepare_discovery(&system_text, &semantics_text, &relationships_text) {
        Ok(prepared) => prepared,
        Err(refusal) => {
            eprintln!("REFUSED {refusal}");
            return 1;
        }
    };
    let result = run_discovery(prepared, schedule, max_steps);
    if let Some(path) = &out_path {
        if let Some(cert) = &result.certificate {
            if let Err(error) = std::fs::write(path, cert.text.as_bytes()) {
                eprintln!("REFUSED io_error: {path}: {error}");
                return 2;
            }
        }
    }
    if json {
        println!("{}", discovery_json(&result));
    } else if let Some(cert) = &result.certificate {
        println!(
            "DISCOVERED schedule={} source={} initial_in_span={} accepted=[{}] relationships={} removed={} verified=true required_each={} digest={} residual_rows={}",
            result.schedule.name(),
            result.source,
            result.initial_in_span,
            result
                .accepted
                .iter()
                .map(|index| format!("c{index}"))
                .collect::<Vec<_>>()
                .join(","),
            result.relationships.len(),
            result.removed_by_minimisation.len(),
            result.required_each,
            cert.digest,
            cert.residual_rows
        );
    } else if let Some(refusal) = &result.refusal {
        eprintln!("OBSTRUCTION {refusal}");
    }
    if let Some(refusal) = &result.refusal {
        eprintln!("REFUSED {refusal}");
        return 1;
    }
    if result.certificate.is_none() {
        eprintln!("REFUSED verification_failed: no accepted certificate produced");
        return 1;
    }
    0
}

// ---------------------------------------------------------------------------
// Bench subcommand support and timing helpers
// ---------------------------------------------------------------------------

pub struct Sample {
    pub min_ms: f64,
    pub median_ms: f64,
    pub mean_ms: f64,
    pub p95_ms: f64,
    pub max_ms: f64,
    pub iterations: usize,
}

fn now_ms(start: Instant) -> f64 {
    start.elapsed().as_secs_f64() * 1000.0
}

pub fn summarise(mut values: Vec<f64>) -> Sample {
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
        iterations: n,
    }
}

pub fn peak_rss_kb() -> Option<u64> {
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
// CLI
// ---------------------------------------------------------------------------

fn usage() {
    eprintln!("usage:");
    eprintln!(
        "  incremental_dsfb run <system> --candidates <file> [--schedule input|cost|effect|ratio] [--out PATH] [--json] [--max-steps N] [--mode incremental|full_recompute]"
    );
    eprintln!("  incremental_dsfb replay <system> --candidates <file> [--json] [--verify-solved]");
    eprintln!(
        "  incremental_dsfb bench <system> --candidates <file> [--schedule ...] [--iterations N] [--warmup N] [--json]"
    );
    eprintln!(
        "  incremental_dsfb discover <system> --semantics <file> --relationships <file> [--schedule input|cost|effect|ratio] [--out PATH] [--json] [--max-steps N]"
    );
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

fn run_bench(
    prepared: Prepared,
    schedule: Schedule,
    iterations: usize,
    warmup: usize,
    max_steps: usize,
) -> String {
    let run_once = |mode: EngineMode, prepared: &Prepared| -> RunResult {
        let base = prepared.base.clone();
        let candidates = prepared.candidates.clone();
        let universe = prepared.universe.clone();
        let mut engine = Engine::new(base, candidates, universe, mode);
        engine.solve(schedule, max_steps)
    };
    let mut warmup_left = warmup;
    while warmup_left > 0 {
        let _ = run_once(EngineMode::Incremental, &prepared);
        let _ = run_once(EngineMode::FullRecompute, &prepared);
        warmup_left -= 1;
    }
    let mut incremental_times = Vec::with_capacity(iterations);
    let mut full_times = Vec::with_capacity(iterations);
    let mut inc_result: Option<RunResult> = None;
    let mut full_result: Option<RunResult> = None;
    for _ in 0..iterations {
        let start = Instant::now();
        let result = run_once(EngineMode::Incremental, &prepared);
        incremental_times.push(now_ms(start));
        inc_result = Some(result);
        let start = Instant::now();
        let result = run_once(EngineMode::FullRecompute, &prepared);
        full_times.push(now_ms(start));
        full_result = Some(result);
    }
    let inc = inc_result.expect("at least one iteration");
    let full = full_result.expect("at least one iteration");
    let inc_sample = summarise(incremental_times);
    let full_sample = summarise(full_times);
    let digests_equal = match (&inc.certificate, &full.certificate) {
        (Some(a), Some(b)) => a.digest == b.digest,
        (None, None) => inc.refusal == full.refusal,
        _ => false,
    };
    let rss = peak_rss_kb()
        .map(|v| v.to_string())
        .unwrap_or_else(|| "null".to_string());
    format!(
        "{{\"schema\":\"tekmerion.incremental-dsfb-bench/1\",\"schedule\":{},\
         \"iterations\":{},\"warmup\":{},\"cols\":{},\"base_rows\":{},\
         \"certificate_success\":{},\"certificate_digests_equal\":{},\
         \"accepted_incremental\":[{}],\"accepted_full_recompute\":[{}],\
         \"incremental\":{{\"ms\":{{\"min\":{:.6},\"median\":{:.6},\"mean\":{:.6},\
         \"p95\":{:.6},\"max\":{:.6}}},\"ops\":{}}},\
         \"full_recompute\":{{\"ms\":{{\"min\":{:.6},\"median\":{:.6},\"mean\":{:.6},\
         \"p95\":{:.6},\"max\":{:.6}}},\"ops\":{}}},\
         \"speedup_median\":{:.6},\"ops_reduction_factor\":{:.6},\
         \"process_peak_rss_kb\":{},\"refusal\":{}}}",
        json_escape(schedule.name()),
        iterations,
        warmup,
        inc.cols,
        inc.base_rows,
        inc.refusal.is_none() && inc.certificate.is_some(),
        digests_equal,
        inc.accepted
            .iter()
            .map(|i| i.to_string())
            .collect::<Vec<_>>()
            .join(","),
        full.accepted
            .iter()
            .map(|i| i.to_string())
            .collect::<Vec<_>>()
            .join(","),
        inc_sample.min_ms,
        inc_sample.median_ms,
        inc_sample.mean_ms,
        inc_sample.p95_ms,
        inc_sample.max_ms,
        ops_json(&inc.ops),
        full_sample.min_ms,
        full_sample.median_ms,
        full_sample.mean_ms,
        full_sample.p95_ms,
        full_sample.max_ms,
        ops_json(&full.ops),
        if inc_sample.median_ms > 0.0 {
            full_sample.median_ms / inc_sample.median_ms
        } else {
            0.0
        },
        if inc.ops.total_terms() > 0 {
            full.ops.total_terms() as f64 / inc.ops.total_terms() as f64
        } else {
            0.0
        },
        rss,
        match &inc.refusal {
            Some(refusal) => json_escape(&refusal.to_string()),
            None => "null".to_string(),
        }
    )
}

fn main() {
    std::process::exit(run_cli());
}

fn run_cli() -> i32 {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 2 {
        usage();
        return 2;
    }
    let command = args[1].as_str();
    match command {
        "discover" => run_discover_cli(&args),
        "run" | "replay" | "bench" => {
            if args.len() < 3 {
                usage();
                return 2;
            }
            let system_path = args[2].clone();
            let mut candidates_path: Option<String> = None;
            let mut schedule = Schedule::Cost;
            let mut out_path: Option<String> = None;
            let mut json = false;
            let mut max_steps = usize::MAX;
            let mut verify_solved = false;
            let mut iterations = 10usize;
            let mut warmup = 1usize;
            let mut mode = EngineMode::Incremental;
            let mut index = 3usize;
            while index < args.len() {
                match args[index].as_str() {
                    "--candidates" => match parse_flag_value(&args, &mut index, "--candidates") {
                        Ok(value) => candidates_path = Some(value),
                        Err(detail) => {
                            eprintln!("REFUSED malformed: {detail}");
                            return 2;
                        }
                    },
                    "--schedule" => match parse_flag_value(&args, &mut index, "--schedule") {
                        Ok(value) => match Schedule::parse(&value) {
                            Some(parsed) => schedule = parsed,
                            None => {
                                eprintln!("REFUSED malformed: unknown schedule {value:?}");
                                return 2;
                            }
                        },
                        Err(detail) => {
                            eprintln!("REFUSED malformed: {detail}");
                            return 2;
                        }
                    },
                    "--out" => match parse_flag_value(&args, &mut index, "--out") {
                        Ok(value) => out_path = Some(value),
                        Err(detail) => {
                            eprintln!("REFUSED malformed: {detail}");
                            return 2;
                        }
                    },
                    "--json" => json = true,
                    "--verify-solved" => verify_solved = true,
                    "--max-steps" => match parse_flag_value(&args, &mut index, "--max-steps") {
                        Ok(value) => match parse_usize_arg(&value, "--max-steps") {
                            Ok(parsed) => max_steps = parsed,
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
                    "--iterations" => match parse_flag_value(&args, &mut index, "--iterations") {
                        Ok(value) => match parse_usize_arg(&value, "--iterations") {
                            Ok(parsed) if parsed > 0 => iterations = parsed,
                            _ => {
                                eprintln!("REFUSED malformed: invalid --iterations");
                                return 2;
                            }
                        },
                        Err(detail) => {
                            eprintln!("REFUSED malformed: {detail}");
                            return 2;
                        }
                    },
                    "--warmup" => match parse_flag_value(&args, &mut index, "--warmup") {
                        Ok(value) => match parse_usize_arg(&value, "--warmup") {
                            Ok(parsed) => warmup = parsed,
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
                    "--mode" => match parse_flag_value(&args, &mut index, "--mode") {
                        Ok(value) => match value.as_str() {
                            "incremental" => mode = EngineMode::Incremental,
                            "full_recompute" => mode = EngineMode::FullRecompute,
                            other => {
                                eprintln!("REFUSED malformed: unknown mode {other:?}");
                                return 2;
                            }
                        },
                        Err(detail) => {
                            eprintln!("REFUSED malformed: {detail}");
                            return 2;
                        }
                    },
                    other => {
                        eprintln!("REFUSED malformed: unknown option {other:?}");
                        return 2;
                    }
                }
                index += 1;
            }
            let Some(candidates_path) = candidates_path else {
                eprintln!("REFUSED malformed: missing --candidates <file>");
                return 2;
            };
            let base_text = match read_text(&system_path) {
                Ok(text) => text,
                Err(refusal) => {
                    eprintln!("REFUSED {refusal}");
                    return 2;
                }
            };
            let candidate_text = match read_text(&candidates_path) {
                Ok(text) => text,
                Err(refusal) => {
                    eprintln!("REFUSED {refusal}");
                    return 2;
                }
            };
            let prepared = match prepare(&base_text, &candidate_text) {
                Ok(prepared) => prepared,
                Err(refusal) => {
                    eprintln!("REFUSED {refusal}");
                    return 1;
                }
            };
            match command {
                "replay" => {
                    let result = replay(prepared, verify_solved);
                    if json {
                        println!("{}", replay_json(&result));
                    } else {
                        println!(
                            "REPLAY cols={} initial_rank={} initial_nullspace_dim={} steps={} final_rank={} final_nullspace_dim={} target_in_span={} incremental_equiv_full_all={} verified={}",
                            result.cols,
                            result.initial_rank,
                            result.initial_nullspace_dim,
                            result.steps.len(),
                            result.final_rank,
                            result.final_nullspace_dim,
                            result.target_in_span,
                            result.incremental_equiv_full_all,
                            result.certificate.is_some()
                        );
                    }
                    if let Some(refusal) = &result.refusal {
                        eprintln!("REFUSED {refusal}");
                        return 1;
                    }
                    0
                }
                "bench" => {
                    let output = run_bench(prepared, schedule, iterations, warmup, max_steps);
                    println!("{output}");
                    0
                }
                _ => {
                    let result = run_with_mode(prepared, schedule, max_steps, mode);
                    if let Some(path) = &out_path {
                        if let Some(cert) = &result.certificate {
                            if let Err(error) = std::fs::write(path, cert.text.as_bytes()) {
                                eprintln!("REFUSED io_error: {path}: {error}");
                                return 2;
                            }
                        }
                    }
                    if json {
                        println!("{}", run_json(&result, schedule, mode));
                    } else if let Some(cert) = &result.certificate {
                        println!(
                            "SOLVED schedule={} mode={} cols={} base_rows={} rank={} nullspace_dim={} accepted=[{}] rejected_irrelevant={} scale={} nonzero_coeffs={} digest={} verified=true residual_rows={}",
                            schedule.name(),
                            match mode {
                                EngineMode::Incremental => "incremental",
                                EngineMode::FullRecompute => "full_recompute",
                            },
                            result.cols,
                            result.base_rows,
                            result.final_rank,
                            result.final_nullspace_dim,
                            result
                                .accepted
                                .iter()
                                .map(|i| format!("c{i}"))
                                .collect::<Vec<_>>()
                                .join(","),
                            result.rejected_irrelevant,
                            cert.scale,
                            cert.nonzero_coeffs,
                            cert.digest,
                            cert.residual_rows
                        );
                    } else if let Some(refusal) = &result.refusal {
                        // fall through to refusal handling below
                        let _ = refusal;
                    }
                    if let Some(refusal) = &result.refusal {
                        eprintln!("REFUSED {refusal}");
                        return 1;
                    }
                    if result.certificate.is_none() {
                        eprintln!("REFUSED verification_failed: no accepted certificate produced");
                        return 1;
                    }
                    let rss = peak_rss_kb()
                        .map(|v| v.to_string())
                        .unwrap_or_else(|| "null".to_string());
                    let cert = result.certificate.as_ref().expect("checked");
                    eprintln!(
                        "incremental_dsfb: SOLVED schedule={} ops_total_terms={} op_row_reductions={} op_dot_terms={} op_nullspace_updates={} op_basis_updates={} verified=true digest={} peak_rss_kb={}",
                        schedule.name(),
                        result.ops.total_terms(),
                        result.ops.row_reductions,
                        result.ops.dot_terms,
                        result.ops.nullspace_updates,
                        result.ops.basis_updates,
                        cert.digest,
                        rss
                    );
                    0
                }
            }
        }
        "--help" | "-h" => {
            usage();
            0
        }
        other => {
            eprintln!("REFUSED malformed: unknown command {other:?}");
            2
        }
    }
}

// ---------------------------------------------------------------------------
// Unit tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    fn rat(num: i64, den: i64) -> Rational {
        Rational::new(ExactInt::from_i64(num), ExactInt::from_i64(den)).expect("valid rational")
    }

    fn row(pairs: &[(usize, i64)]) -> Row {
        let mut out = Row::new();
        for (col, value) in pairs {
            if *value != 0 {
                out.insert(*col, Rational::from_i64(*value));
            }
        }
        out
    }

    fn zero_row() -> Row {
        Row::new()
    }

    fn state_with(cols: usize, target_row: &Row, rows: &[Row]) -> IncrementalState {
        let mut state = IncrementalState::empty(cols, target_row);
        for r in rows {
            state.add_original_row(r.clone());
        }
        state
    }

    fn check_nullspace(rows: &[Row], state: &IncrementalState, cols: usize) {
        assert_eq!(state.nullspace_dim() + state.rank(), cols);
        for kernel in &state.nullspace {
            assert_eq!(kernel.vector.get(&kernel.lead), Some(&Rational::one()));
            for row in rows {
                assert!(row_dot(row, &kernel.vector).0.is_zero());
            }
        }
        for row in &state.original_rows {
            for kernel in &state.nullspace {
                assert!(row_dot(row, &kernel.vector).0.is_zero());
            }
        }
        // Independent basis rows and combos reproduce the original rows.
        for basis_row in &state.basis {
            assert_eq!(basis_row.row.get(&basis_row.pivot), Some(&Rational::one()));
            let mut rebuilt = Row::new();
            for (index, coefficient) in &basis_row.combo {
                add_scaled_row(&mut rebuilt, &state.original_rows[*index], coefficient);
            }
            assert_eq!(rebuilt, basis_row.row);
        }
    }

    #[test]
    fn shared_identity_hash_matches_known_vector() {
        assert_eq!(
            sha256_hex(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }

    #[test]
    fn incremental_rank_and_nullspace_updates_match_full_recomputation() {
        let cols = 4;
        let target = row(&[(0, 1), (1, 2)]);
        let sequence = vec![
            row(&[(0, 1), (1, 1)]),
            row(&[(1, 1), (2, 1)]),
            row(&[(0, 1), (1, 1)]), // dependent duplicate
            zero_row(),             // dependent zero row
            row(&[(2, 1), (3, -1)]),
            row(&[(0, 2), (2, 2)]), // linear combination, dependent
            row(&[(3, 1)]),
        ];
        let mut state = IncrementalState::empty(cols, &target);
        for (step, r) in sequence.iter().enumerate() {
            let status = state.add_original_row(r.clone());
            let full = IncrementalState::full_recompute(cols, &target, &state.original_rows);
            assert!(state.equivalent_state(&full), "mismatch at step {step}");
            check_nullspace(&state.original_rows, &state, cols);
            match status {
                AddStatus::Independent {
                    rank,
                    nullspace_dim,
                    ..
                } => {
                    assert_eq!(rank + nullspace_dim, cols);
                }
                AddStatus::Dependent { .. } => {}
            }
        }
        assert_eq!(state.rank(), 4);
        assert_eq!(state.nullspace_dim(), 0);
    }

    #[test]
    fn nullspace_restriction_eliminates_obstruction_witness() {
        let cols = 3;
        let target = row(&[(2, 1)]);
        let base = vec![row(&[(0, 1)])];
        let mut state = state_with(cols, &target, &base);
        assert_eq!(state.rank(), 1);
        assert_eq!(state.nullspace_dim(), 2);
        let witness = state.obstruction_witness().expect("obstructed");
        assert!(witness.satisfies(&state.original_rows, &target));
        let irrelevant = row(&[(0, 1)]);
        assert!(row_dot(&irrelevant, &witness.vector).0.is_zero());
        let relevant = row(&[(2, 1)]);
        assert!(!row_dot(&relevant, &witness.vector).0.is_zero());
        state.add_original_row(relevant);
        assert!(state.obstruction_witness().is_none());
        assert!(state.target_in_span());
        assert_eq!(state.rank(), 2);
        assert_eq!(state.nullspace_dim(), 1);
    }

    #[test]
    fn dependent_row_leaves_state_unchanged_and_reports_combo() {
        let cols = 3;
        let target = row(&[(0, 1)]);
        let base = vec![row(&[(0, 1), (1, 1)]), row(&[(1, 1), (2, 1)])];
        let mut state = state_with(cols, &target, &base);
        let before = state.clone();
        let status = state.add_original_row(row(&[(0, 1), (1, 2), (2, 1)]));
        match status {
            AddStatus::Dependent { combo } => {
                assert_eq!(combo.get(&0), Some(&Rational::one()));
                assert_eq!(combo.get(&1), Some(&Rational::one()));
            }
            _ => panic!("expected dependent"),
        }
        assert_eq!(state.rank(), before.rank());
        assert_eq!(state.nullspace_dim(), before.nullspace_dim());
        assert_eq!(state.basis, before.basis);
        assert_eq!(state.nullspace, before.nullspace);
        assert_eq!(state.target_residual, before.target_residual);
    }

    #[test]
    fn witness_normalisation_and_adversarial_tamper_check() {
        let cols = 3;
        let target = row(&[(1, 2), (2, 3)]);
        let base = vec![row(&[(0, 1)])];
        let state = state_with(cols, &target, &base);
        let witness = state.obstruction_witness().expect("obstructed");
        assert_eq!(witness.target_dot, Rational::one());
        assert!(witness.satisfies(&state.original_rows, &target));
        let mut tampered = witness.clone();
        tampered.target_dot = Rational::one();
        let mut changed = tampered.vector.clone();
        changed.insert(0, Rational::one());
        tampered.vector = changed;
        assert!(!tampered.satisfies(&state.original_rows, &target));
    }

    #[test]
    fn certificate_extraction_and_exact_verification_reject_tamper() {
        let base_text = "tekmerion-sparse-system/v1\nclaim=A-transpose-lambda-e\ndims=2x2\ntarget 0/1 x=1/1 y=1/1\nfact=f0 0/1 x=1/1\nfact=f1 0/1 y=1/1\n";
        let cand_text = "tekmerion-incremental-candidates/v1\nclaim=obstruction-directed-relationships\ncount=0\n";
        let prepared = prepare(base_text, cand_text).expect("parse");
        let result = run_with_mode(
            prepared,
            Schedule::Cost,
            usize::MAX,
            EngineMode::Incremental,
        );
        assert!(result.refusal.is_none());
        let cert = result.certificate.expect("certificate");
        assert_eq!(cert.scale.to_string(), "1");
        assert_eq!(
            cert.digest,
            sha256_hex(cert.text.split("digest=sha256:").next().unwrap().as_bytes())
        );
        let facts = cert.facts.clone();
        let target = parse_system(base_text).unwrap().target;
        assert!(verify_forms_identity(&target, &facts, &cert.scale, &cert.coeffs).is_ok());
        let mut bad = cert.coeffs.clone();
        bad[0] = bad[0].add(&ExactInt::one());
        assert!(verify_forms_identity(&target, &facts, &cert.scale, &bad).is_err());
    }

    #[test]
    fn inconsistent_target_is_refused_with_exact_witness() {
        let base_text = "tekmerion-sparse-system/v1\nclaim=A-transpose-lambda-e\ndims=1x2\ntarget 0/1 y=1/1\nfact=f0 0/1 x=1/1\n";
        let cand_text = "tekmerion-incremental-candidates/v1\nclaim=obstruction-directed-relationships\ncount=1\ncandidate=c0 cost=1 0/1 x=1/1\n";
        let prepared = prepare(base_text, cand_text).expect("parse");
        let result = run_with_mode(
            prepared,
            Schedule::Cost,
            usize::MAX,
            EngineMode::Incremental,
        );
        assert!(result.certificate.is_none());
        match result.refusal {
            Some(Refusal::Inconsistent { .. }) => {}
            other => panic!("expected inconsistent refusal, got {other:?}"),
        }
        assert_eq!(result.rejected_irrelevant, 1);
        assert_eq!(result.ops.row_reductions, 1); // base fact only; c0 rejected before reduction
    }

    #[test]
    fn custom_schedule_tie_break_and_determinism() {
        let base_text = "tekmerion-sparse-system/v1\nclaim=A-transpose-lambda-e\ndims=1x2\ntarget 0/1 y=1/1\nfact=f0 0/1 x=1/1\n";
        let cand_text = "tekmerion-incremental-candidates/v1\nclaim=obstruction-directed-relationships\ncount=2\ncandidate=c0 cost=5 0/1 x=1/1 y=-1/1\ncandidate=c1 cost=1 0/1 y=1/1\n";
        let prep1 = prepare(base_text, cand_text).expect("parse");
        let a = run_with_mode(prep1, Schedule::Cost, usize::MAX, EngineMode::Incremental);
        let prep2 = prepare(base_text, cand_text).expect("parse");
        let b = run_with_mode(prep2, Schedule::Cost, usize::MAX, EngineMode::Incremental);
        assert_eq!(a.accepted, b.accepted);
        assert_eq!(a.accepted, vec![1]);
        let prep3 = prepare(base_text, cand_text).expect("parse");
        let c = run_with_mode(prep3, Schedule::Input, usize::MAX, EngineMode::Incremental);
        assert_eq!(c.accepted, vec![0]);
    }

    #[test]
    fn replay_forced_additions_reports_incremental_full_equiv() {
        let base_text = "tekmerion-sparse-system/v1\nclaim=A-transpose-lambda-e\ndims=1x2\ntarget 0/1 z=1/1\nfact=f0 0/1 x=1/1\n";
        let cand_text = "tekmerion-incremental-candidates/v1\nclaim=obstruction-directed-relationships\ncount=4\ncandidate=c0 cost=1 0/1 y=1/1\ncandidate=c1 cost=1 0/1 x=1/1\ncandidate=c2 cost=1 0/1 z=1/1\ncandidate=c3 cost=1 0/1 y=2/1 z=-2/1\n";
        let prepared = prepare(base_text, cand_text).expect("parse");
        let result = replay(prepared, true);
        assert!(result.incremental_equiv_full_all);
        assert_eq!(result.steps[0].status, "independent");
        assert_eq!(result.steps[1].status, "dependent");
        assert_eq!(result.steps[2].status, "independent");
        assert_eq!(result.steps[3].status, "dependent");
        assert!(result.target_in_span);
        assert!(result.certificate.is_some());
        assert!(result.refusal.is_none());
    }

    #[test]
    fn malformed_candidate_inputs_are_refused() {
        let candidates = [
            "tekmerion-incremental-candidates/v1\nclaim=obstruction-directed-relationships\ncount=1\ncandidate=c0 cost=0 0/1 x=1/1\n",
            "tekmerion-incremental-candidates/v1\nclaim=obstruction-directed-relationships\ncount=1\ncandidate=c1 cost=1 0/1 x=1/1\n",
            "tekmerion-incremental-candidates/v1\nclaim=obstruction-directed-relationships\ncount=2\ncandidate=c0 cost=1 0/1 x=1/1\n",
            "tekmerion-incremental-candidates/v1\nclaim=obstruction-directed-relationships\ncount=1\ncandidate=c0 cost=01 0/1 x=1/1\n",
            "tekmerion-incremental-candidates/v1\nclaim=obstruction-directed-relationships\ncount=1\ncandidate=c0 cost=1 0/1 y=1/1 x=1/1\n",
            "tekmerion-incremental-candidates/v1\nclaim=obstruction-directed-relationships\ncount=1\ncandidate=c0 cost=1 0/1 x=1/0\n",
            "tekmerion-incremental-candidates/v1\r\nclaim=obstruction-directed-relationships\ncount=0\n",
        ];
        for text in candidates {
            assert!(parse_candidates(text).is_err(), "should refuse {text:?}");
        }
    }

    #[test]
    fn rational_ratio_comparison_is_exact() {
        let a = rat(3, 2);
        let b = rat(5, 4);
        assert!(a.abs().cmp_abs_ratio(1, &b.abs(), 1) == std::cmp::Ordering::Greater);
        // 3/2 / 6 = 1/4 < 5/4 / 1
        assert!(a.abs().cmp_abs_ratio(6, &b.abs(), 1) == std::cmp::Ordering::Less);
    }

    #[test]
    fn task_local_states_do_not_share_state() {
        let target_a = row(&[(0, 1)]);
        let target_b = row(&[(1, 1)]);
        let mut a = state_with(2, &target_a, &[row(&[(0, 1)])]);
        let b = state_with(2, &target_b, &[row(&[(1, 1)])]);
        let before_b = b.clone();
        a.add_original_row(row(&[(0, 1)]));
        assert_eq!(b.basis, before_b.basis);
        assert_eq!(b.nullspace, before_b.nullspace);
        assert_eq!(b.target_residual, before_b.target_residual);
    }

    #[test]
    fn construction_context_consumer_records_state_and_refuses_missing_capability() {
        let base_text = "tekmerion-sparse-system/v1\nclaim=A-transpose-lambda-e\ndims=1x3\ntarget 0/1 d=1/1\nfact=f0 0/1 a=1/1 b=1/1\n";
        let cand_text = "tekmerion-incremental-candidates/v1\nclaim=obstruction-directed-relationships\ncount=4\ncandidate=c0 cost=1 0/1 b=1/1 c=1/1\ncandidate=c1 cost=1 0/1 c=1/1 d=1/1\ncandidate=c2 cost=1 0/1 a=1/1 b=1/1\ncandidate=c3 cost=1 0/1 d=1/1\n";
        let expected = run_with_mode(
            prepare(base_text, cand_text).unwrap(),
            Schedule::Input,
            usize::MAX,
            EngineMode::Incremental,
        );
        let mut ctx = ConstructionContext::development_with(&[CacheCapability::IncrementalDsfb]);
        let in_ctx = run_with_mode_in_context(
            &mut ctx,
            prepare(base_text, cand_text).unwrap(),
            Schedule::Input,
            usize::MAX,
            EngineMode::Incremental,
        )
        .expect("capability permitted");
        assert_eq!(
            in_ctx.certificate.as_ref().map(|c| c.digest.clone()),
            expected.certificate.as_ref().map(|c| c.digest.clone())
        );
        let summary = ctx.summary();
        assert_eq!(summary.dependency_nodes, 4);
        assert_eq!(summary.residual_discharged, 1);
        assert_eq!(summary.digest.len(), 64);
        let mut denied = ConstructionContext::development_with(&[]);
        let refusal = run_with_mode_in_context(
            &mut denied,
            prepare(base_text, cand_text).unwrap(),
            Schedule::Input,
            usize::MAX,
            EngineMode::Incremental,
        )
        .expect_err("capability must be refused");
        assert_eq!(refusal.code(), "ConstructionCapabilityRefused");
        assert!(denied.residual_state().entries().is_empty());
    }

    #[test]
    fn bench_ops_accounting_prefers_incremental_over_full_recompute() {
        let base_text = "tekmerion-sparse-system/v1\nclaim=A-transpose-lambda-e\ndims=1x3\ntarget 0/1 d=1/1\nfact=f0 0/1 a=1/1 b=1/1\n";
        let cand_text = "tekmerion-incremental-candidates/v1\nclaim=obstruction-directed-relationships\ncount=4\ncandidate=c0 cost=1 0/1 b=1/1 c=1/1\ncandidate=c1 cost=1 0/1 c=1/1 d=1/1\ncandidate=c2 cost=1 0/1 a=1/1 b=1/1\ncandidate=c3 cost=1 0/1 d=1/1\n";
        let inc = run_with_mode(
            prepare(base_text, cand_text).unwrap(),
            Schedule::Input,
            usize::MAX,
            EngineMode::Incremental,
        );
        let full = run_with_mode(
            prepare(base_text, cand_text).unwrap(),
            Schedule::Input,
            usize::MAX,
            EngineMode::FullRecompute,
        );
        assert!(inc.refusal.is_none());
        assert!(full.refusal.is_none());
        assert_eq!(
            inc.certificate.as_ref().unwrap().digest,
            full.certificate.as_ref().unwrap().digest
        );
        // The full-recompute mode re-derives the entire state after each
        // accepted relationship, so its operation count is strictly larger.
        assert!(full.ops.total_terms() > inc.ops.total_terms());
        assert!(full.ops.row_reductions > inc.ops.row_reductions);
    }
}

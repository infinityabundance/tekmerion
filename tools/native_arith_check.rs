//! Native exact checker prototype for scaled linear arithmetic certificates
//! (T11.116.8).
//!
//! This is a deliberately small, standalone verifier for the pure-arithmetic
//! obligation form already produced by
//! `src/tools/arith_derive/linear_certificate.rs` and rendered into HOL:
//!
//! ```text
//!     D * target = sum_i mu_i * fact_i ,   D > 0, mu_i in Z
//! ```
//!
//! where `target` and each `fact_i` are exact linear forms over named atoms
//! with rational coefficients and a rational constant.
//!
//! The certificate is a canonical ASCII text:
//!
//! ```text
//! tekmerion-native-arith-cert/v1
//! claim=scaled-linear-identity
//! scale=<positive decimal integer>
//! target <const-rat> [<atom>=<rat> ...]
//! fact=f0 <const-rat> [<atom>=<rat> ...]
//! fact=f1 ...
//! coeff=f0 <signed decimal integer>
//! coeff=f1 ...
//! digest=sha256:<64 lowercase hex>
//! ```
//!
//! Verification parses the canonical text strictly, recomputes and compares
//! the SHA-256 of the canonical payload (everything before the `digest` line,
//! including its trailing newline), and then replays the claimed identity
//! exactly over the rationals with arbitrary-precision integers.  There is no
//! floating point, no width limit, no solver and no HOL tactic replay in the
//! verifier: a certificate is accepted only when every coefficient and the
//! constant agree exactly.  A wrong coefficient, missing fact/term, wrong
//! scale, tampered digest or non-canonical/malformed text is refused.
//!
//! **Scope and trust boundary.**  This is a prototype checker, not a G3-proved
//! checker and not wired onto the kernel verdict path.  Its format parser,
//! digest and identity replay are independent of the `linear_certificate.rs`
//! finder and of HOL, but exact integer arithmetic is delegated to the
//! repository's `exact_int.rs` module, included read-only via `#[path]` (no
//! `src/**` edit).  A bug in that arithmetic module or in this verifier would
//! affect the acceptance decision; no soundness claim beyond exact verification
//! of the supplied canonical certificate is made.

#![allow(dead_code)]

#[path = "../src/tools/arith_derive/exact_int.rs"]
mod exact_int;

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use exact_int::ExactInt;

pub const HEADER: &str = "tekmerion-native-arith-cert/v1";
pub const CLAIM_LINE: &str = "claim=scaled-linear-identity";
pub const MAX_ATOM_LEN: usize = 128;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Rational {
    num: ExactInt,
    den: ExactInt,
}

impl Rational {
    pub fn zero() -> Rational {
        Rational {
            num: ExactInt::zero(),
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
        let g = num.gcd(&den);
        let reduced_num = num.div_exact(&g)?;
        let reduced_den = den.div_exact(&g)?;
        Some(Rational {
            num: reduced_num,
            den: reduced_den,
        })
    }

    pub fn is_zero(&self) -> bool {
        self.num.is_zero()
    }

    pub fn add(&self, other: &Rational) -> Rational {
        let num = self.num.mul(&other.den).add(&other.num.mul(&self.den));
        let den = self.den.mul(&other.den);
        Rational::new(num, den).expect("nonzero denominator")
    }

    pub fn mul_int(&self, factor: &ExactInt) -> Rational {
        if factor.is_zero() || self.is_zero() {
            return Rational::zero();
        }
        Rational::new(self.num.mul(factor), self.den.clone()).expect("nonzero denominator")
    }

    pub fn canonical_token(&self) -> String {
        format!("{}/{}", self.num, self.den)
    }
}

/// A linear form `constant + sum_atom coeff * atom`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Form {
    constant: Rational,
    terms: BTreeMap<String, Rational>,
}

impl Form {
    pub fn canonical_token(&self) -> String {
        let mut out = self.constant.canonical_token();
        for (atom, coeff) in &self.terms {
            out.push(' ');
            out.push_str(atom);
            out.push('=');
            out.push_str(&coeff.canonical_token());
        }
        out
    }

    fn atom_count(&self) -> usize {
        self.terms.len()
    }

    fn accumulate(
        &self,
        factor: &ExactInt,
        constant: &mut Rational,
        terms: &mut BTreeMap<String, Rational>,
    ) {
        if factor.is_zero() {
            return;
        }
        *constant = constant.add(&self.constant.mul_int(factor));
        for (atom, coeff) in &self.terms {
            add_term(terms, atom, coeff.mul_int(factor));
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Certificate {
    pub scale: ExactInt,
    pub target: Form,
    pub facts: Vec<Form>,
    pub coeffs: Vec<ExactInt>,
    pub digest: String,
    pub payload_bytes: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Verified {
    pub facts: usize,
    pub nonzero_coeffs: usize,
    pub atoms: usize,
    pub scale: String,
    pub payload_bytes: usize,
    pub digest: String,
}

impl Verified {
    pub fn report(&self) -> String {
        format!(
            "VERIFIED kind=scaled-linear-identity facts={} nonzero_coeffs={} atoms={} \
             scale={} payload_bytes={} digest={}",
            self.facts,
            self.nonzero_coeffs,
            self.atoms,
            self.scale,
            self.payload_bytes,
            self.digest
        )
    }
}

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
    IdentityMismatch {
        term: String,
        lhs: String,
        rhs: String,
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
            Refusal::IdentityMismatch { .. } => "identity_mismatch",
            Refusal::Io { .. } => "io_error",
        }
    }
}

impl fmt::Display for Refusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Refusal::UnsupportedHeader { found } => {
                write!(f, "unsupported_header: expected {HEADER}, found {found:?}")
            }
            Refusal::UnsupportedClaim { found } => {
                write!(
                    f,
                    "unsupported_claim: expected {CLAIM_LINE}, found {found:?}"
                )
            }
            Refusal::Malformed { line, detail } => {
                write!(f, "malformed: line {line}: {detail}")
            }
            Refusal::NonCanonical { detail } => write!(f, "non_canonical: {detail}"),
            Refusal::DigestMismatch { declared, computed } => write!(
                f,
                "digest_mismatch: declared {declared}, computed {computed}"
            ),
            Refusal::IdentityMismatch { term, lhs, rhs } => {
                write!(f, "identity_mismatch: term {term}: lhs={lhs} rhs={rhs}")
            }
            Refusal::Io { detail } => write!(f, "io_error: {detail}"),
        }
    }
}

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

fn parse_form(tokens: &[&str], line: usize) -> Result<Form, Refusal> {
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
    parse_form(&tokens, line)
}

fn canonical_payload(cert: &Certificate) -> String {
    let mut out = String::new();
    out.push_str(HEADER);
    out.push('\n');
    out.push_str(CLAIM_LINE);
    out.push('\n');
    out.push_str(&format!("scale={}\n", cert.scale));
    out.push_str(&format!("target {}\n", cert.target.canonical_token()));
    for (index, fact) in cert.facts.iter().enumerate() {
        out.push_str(&format!("fact=f{index} {}\n", fact.canonical_token()));
    }
    for (index, coeff) in cert.coeffs.iter().enumerate() {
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

pub fn parse_certificate(text: &str) -> Result<Certificate, Refusal> {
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
    if lines.len() < 7 {
        return Err(Refusal::Malformed {
            line: lines.len(),
            detail: format!("certificate is too short ({} lines)", lines.len()),
        });
    }
    if lines[0] != HEADER {
        return Err(Refusal::UnsupportedHeader {
            found: lines[0].to_string(),
        });
    }
    if lines[1] != CLAIM_LINE {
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
    while cursor < digest_index && lines[cursor].starts_with("fact=") {
        let expected_prefix = format!("fact=f{} ", facts.len());
        let fact = form_from_line(lines[cursor], &expected_prefix, cursor + 1)?;
        facts.push(fact);
        cursor += 1;
    }
    if facts.is_empty() {
        return Err(Refusal::Malformed {
            line: cursor + 1,
            detail: "at least one fact line is required".to_string(),
        });
    }
    let mut coeffs = Vec::new();
    for index in 0..facts.len() {
        if cursor >= digest_index {
            return Err(Refusal::Malformed {
                line: cursor + 1,
                detail: format!("missing coefficient line for fact f{index}"),
            });
        }
        let expected_prefix = format!("coeff=f{index} ");
        let rest = lines[cursor]
            .strip_prefix(&expected_prefix)
            .ok_or_else(|| Refusal::Malformed {
                line: cursor + 1,
                detail: format!("expected {expected_prefix:?}"),
            })?;
        if rest.is_empty() || rest.contains(' ') || rest.contains('\t') {
            return Err(Refusal::Malformed {
                line: cursor + 1,
                detail: format!("coefficient for f{index} is malformed"),
            });
        }
        let coeff = parse_signed_decimal(rest, true).map_err(|detail| Refusal::Malformed {
            line: cursor + 1,
            detail: format!("coefficient f{index}: {detail}"),
        })?;
        coeffs.push(coeff);
        cursor += 1;
    }
    if cursor != digest_index {
        return Err(Refusal::Malformed {
            line: cursor + 1,
            detail: "unexpected trailing line before digest".to_string(),
        });
    }
    let payload_bytes = text.len() - digest_line.len() - 1;
    let cert = Certificate {
        scale,
        target,
        facts,
        coeffs,
        digest: digest.to_string(),
        payload_bytes,
    };
    let canonical = canonical_payload(&cert);
    let payload = &text[..payload_bytes];
    if canonical != payload {
        return Err(Refusal::NonCanonical {
            detail: "payload does not round-trip to the canonical serialization".to_string(),
        });
    }
    Ok(cert)
}

pub fn verify_certificate(cert: &Certificate) -> Result<(), Refusal> {
    verify_identity(cert)
}

pub fn verify_identity(cert: &Certificate) -> Result<(), Refusal> {
    let mut lhs_constant = Rational::zero();
    let mut lhs_terms: BTreeMap<String, Rational> = BTreeMap::new();
    cert.target
        .accumulate(&cert.scale, &mut lhs_constant, &mut lhs_terms);
    let mut rhs_constant = Rational::zero();
    let mut rhs_terms: BTreeMap<String, Rational> = BTreeMap::new();
    for (fact, coeff) in cert.facts.iter().zip(cert.coeffs.iter()) {
        fact.accumulate(coeff, &mut rhs_constant, &mut rhs_terms);
    }
    if lhs_constant != rhs_constant {
        return Err(Refusal::IdentityMismatch {
            term: "constant".to_string(),
            lhs: lhs_constant.canonical_token(),
            rhs: rhs_constant.canonical_token(),
        });
    }
    let mut atoms: BTreeSet<&String> = BTreeSet::new();
    atoms.extend(lhs_terms.keys());
    atoms.extend(rhs_terms.keys());
    for atom in atoms {
        let lhs = lhs_terms.get(atom).cloned().unwrap_or_else(Rational::zero);
        let rhs = rhs_terms.get(atom).cloned().unwrap_or_else(Rational::zero);
        if lhs != rhs {
            return Err(Refusal::IdentityMismatch {
                term: atom.clone(),
                lhs: lhs.canonical_token(),
                rhs: rhs.canonical_token(),
            });
        }
    }
    Ok(())
}

pub fn verify_text(text: &str) -> Result<Verified, Refusal> {
    let cert = parse_certificate(text)?;
    let payload = &text[..cert.payload_bytes];
    let computed = sha256_hex(payload.as_bytes());
    if computed != cert.digest {
        return Err(Refusal::DigestMismatch {
            declared: cert.digest.clone(),
            computed,
        });
    }
    verify_certificate(&cert)?;
    let mut atoms: BTreeSet<&str> = BTreeSet::new();
    for atom in cert.target.terms.keys() {
        atoms.insert(atom);
    }
    for fact in &cert.facts {
        for atom in fact.terms.keys() {
            atoms.insert(atom);
        }
    }
    let nonzero_coeffs = cert.coeffs.iter().filter(|c| !c.is_zero()).count();
    Ok(Verified {
        facts: cert.facts.len(),
        nonzero_coeffs,
        atoms: atoms.len(),
        scale: cert.scale.to_string(),
        payload_bytes: payload.as_bytes().len(),
        digest: computed,
    })
}

fn canonical_certificate_text(
    scale: &ExactInt,
    target: &Form,
    facts: &[Form],
    coeffs: &[ExactInt],
) -> String {
    let cert = Certificate {
        scale: scale.clone(),
        target: target.clone(),
        facts: facts.to_vec(),
        coeffs: coeffs.to_vec(),
        digest: String::new(),
        payload_bytes: 0,
    };
    let payload = canonical_payload(&cert);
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

fn main() {
    let args: Vec<String> = std::env::args().collect();
    match args.as_slice() {
        [_, command, path] if command == "verify" => {
            let text = match std::fs::read_to_string(path) {
                Ok(text) => text,
                Err(error) => {
                    let refusal = Refusal::Io {
                        detail: format!("{path}: {error}"),
                    };
                    eprintln!("REFUSED {}", refusal);
                    std::process::exit(2);
                }
            };
            match verify_text(&text) {
                Ok(verified) => println!("{}", verified.report()),
                Err(refusal) => {
                    eprintln!("REFUSED {}", refusal);
                    std::process::exit(1);
                }
            }
        }
        [_, command, path] if command == "canonicalize" => {
            let text = match std::fs::read_to_string(path) {
                Ok(text) => text,
                Err(error) => {
                    let refusal = Refusal::Io {
                        detail: format!("{path}: {error}"),
                    };
                    eprintln!("REFUSED {}", refusal);
                    std::process::exit(2);
                }
            };
            match verify_text(&text) {
                Ok(_) => print!("{text}"),
                Err(refusal) => {
                    eprintln!("REFUSED {}", refusal);
                    std::process::exit(1);
                }
            }
        }
        _ => {
            eprintln!("usage: native_arith_check verify <certificate>");
            eprintln!("       native_arith_check canonicalize <certificate>");
            std::process::exit(2);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rat(n: i64) -> Rational {
        Rational::new(ExactInt::from_i64(n), ExactInt::one()).expect("nonzero denominator")
    }

    fn form(constant: i64, terms: &[(&str, i64)]) -> Form {
        let mut map = BTreeMap::new();
        for (atom, coeff) in terms {
            map.insert(atom.to_string(), rat(*coeff));
        }
        Form {
            constant: rat(constant),
            terms: map,
        }
    }

    fn good_text() -> String {
        // f0 = 3x + 2y, f1 = 5y - z, target = 9x + 26y - 4z,
        // 3*f0 + 4*f1 = 9x + 26y - 4z (the XCII.600 two-fact style fixture).
        let target = form(0, &[("x", 9), ("y", 26), ("z", -4)]);
        let facts = vec![
            form(0, &[("x", 3), ("y", 2)]),
            form(0, &[("y", 5), ("z", -1)]),
        ];
        let coeffs = vec![ExactInt::from_i64(3), ExactInt::from_i64(4)];
        canonical_certificate_text(&ExactInt::one(), &target, &facts, &coeffs)
    }

    #[test]
    fn sha256_matches_known_vectors() {
        assert_eq!(
            sha256_hex(b""),
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
        assert_eq!(
            sha256_hex(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        assert_eq!(
            sha256_hex(b"abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq"),
            "248d6a61d20638b8e5c026930c3e6039a33ce45964ff2167f6ecedd419db06c1"
        );
    }

    #[test]
    fn valid_scaled_certificate_verifies() {
        let text = good_text();
        let verified = verify_text(&text).expect("valid certificate verifies");
        assert_eq!(verified.facts, 2);
        assert_eq!(verified.nonzero_coeffs, 2);
        assert_eq!(verified.atoms, 3);
        assert_eq!(verified.scale, "1");
        let payload_end = text.rfind("digest=").expect("digest line");
        assert_eq!(verified.digest, sha256_hex(text[..payload_end].as_bytes()));
    }

    #[test]
    fn two_fact_scaled_fixture_verifies() {
        // Required XCII.600 fixture: f0 = 2x, f1 = x, target = x, D = 2, mu = (1, 0).
        let target = form(0, &[("x", 1)]);
        let facts = vec![form(0, &[("x", 2)]), form(0, &[("x", 1)])];
        let coeffs = vec![ExactInt::from_i64(1), ExactInt::zero()];
        let text = canonical_certificate_text(&ExactInt::from_i64(2), &target, &facts, &coeffs);
        let verified = verify_text(&text).expect("scaled fixture verifies");
        assert_eq!(verified.scale, "2");
        assert_eq!(verified.nonzero_coeffs, 1);
    }

    #[test]
    fn wrong_coefficient_refused_even_after_digest_recompute() {
        let text = good_text();
        let tampered = text.replace("coeff=f0 3\n", "coeff=f0 5\n");
        let payload_end = tampered.rfind("digest=").expect("digest line");
        let payload = &tampered[..payload_end];
        let new_line = format!("digest=sha256:{}\n", sha256_hex(payload.as_bytes()));
        let start = tampered.rfind("digest=").expect("digest line");
        let rewritten = format!("{}{}", &tampered[..start], new_line);
        let refusal = verify_text(&rewritten).expect_err("wrong coefficient refused");
        assert_eq!(refusal.kind(), "identity_mismatch");
        assert!(refusal.to_string().contains("term x"), "{refusal}");
    }

    #[test]
    fn wrong_scale_refused_even_after_digest_recompute() {
        let text = good_text();
        let tampered = text.replace("scale=1\n", "scale=2\n");
        let payload_end = tampered.rfind("digest=").expect("digest line");
        let payload = &tampered[..payload_end];
        let new_line = format!("digest=sha256:{}\n", sha256_hex(payload.as_bytes()));
        let start = tampered.rfind("digest=").expect("digest line");
        let rewritten = format!("{}{}", &tampered[..start], new_line);
        let refusal = verify_text(&rewritten).expect_err("wrong scale refused");
        assert_eq!(refusal.kind(), "identity_mismatch");
    }

    #[test]
    fn missing_fact_term_refused_even_after_digest_recompute() {
        let text = good_text();
        let tampered = text.replace("fact=f1 0/1 y=5/1 z=-1/1\n", "fact=f1 0/1 y=5/1\n");
        let payload_end = tampered.rfind("digest=").expect("digest line");
        let payload = &tampered[..payload_end];
        let new_line = format!("digest=sha256:{}\n", sha256_hex(payload.as_bytes()));
        let start = tampered.rfind("digest=").expect("digest line");
        let rewritten = format!("{}{}", &tampered[..start], new_line);
        let refusal = verify_text(&rewritten).expect_err("missing term refused");
        assert_eq!(refusal.kind(), "identity_mismatch");
    }

    #[test]
    fn missing_coefficient_line_refused() {
        let text = good_text();
        let start = text.rfind("coeff=f1").expect("coeff f1");
        let end = start + text[start..].find('\n').expect("line end") + 1;
        let tampered = format!("{}{}", &text[..start], &text[end..]);
        assert_eq!(
            verify_text(&tampered).expect_err("missing coeff").kind(),
            "malformed"
        );
    }

    #[test]
    fn tampered_digest_and_body_refused() {
        let text = good_text();
        let mut bytes = text.into_bytes();
        let last = bytes.len() - 2;
        bytes[last] = if bytes[last] == b'0' { b'1' } else { b'0' };
        let tampered = String::from_utf8(bytes).expect("ascii");
        assert_eq!(
            verify_text(&tampered).expect_err("digest tamper").kind(),
            "digest_mismatch"
        );
        let text = good_text();
        let tampered = text.replace("x=9/1", "x=8/1");
        assert_eq!(
            verify_text(&tampered).expect_err("body tamper").kind(),
            "digest_mismatch"
        );
    }

    #[test]
    fn malformed_and_non_canonical_inputs_refused() {
        let cases: Vec<(&str, String)> = vec![
            (
                "wrong header",
                good_text().replacen(HEADER, "tekmerion-native-arith-cert/v2", 1),
            ),
            (
                "wrong claim",
                good_text().replacen(CLAIM_LINE, "claim=other", 1),
            ),
            ("crlf", good_text().replace('\n', "\r\n")),
            (
                "missing newline",
                good_text().trim_end_matches('\n').to_string(),
            ),
            (
                "blank line",
                good_text().replacen(
                    "claim=scaled-linear-identity\n",
                    "claim=scaled-linear-identity\n\n",
                    1,
                ),
            ),
            ("extra line", format!("{}extra=1\n", good_text())),
            ("upper digest", {
                let text = good_text();
                let hex = &text[text.len() - 65..text.len() - 1];
                text.replacen(hex, &hex.to_uppercase(), 1)
            }),
            ("unreduced rational", good_text().replace("x=3/1", "x=6/2")),
            ("negative zero rational", {
                let target = Form {
                    constant: Rational::zero(),
                    terms: BTreeMap::new(),
                };
                let facts = vec![form(0, &[("x", 1)])];
                let coeffs = vec![ExactInt::one()];
                canonical_certificate_text(&ExactInt::one(), &target, &facts, &coeffs)
                    .replace("x=1/1", "x=-0/1")
            }),
            ("zero term", good_text().replace("x=9/1", "x=9/1 y=0/1")),
            (
                "unsorted atoms",
                good_text().replace("x=9/1 y=26/1 z=-4/1", "y=26/1 x=9/1 z=-4/1"),
            ),
            (
                "duplicate atom",
                good_text().replace("x=9/1 y=26/1", "x=9/1 x=26/1"),
            ),
            (
                "leading zero scale",
                good_text().replace("scale=1\n", "scale=01\n"),
            ),
            ("zero scale", good_text().replace("scale=1\n", "scale=0\n")),
            (
                "negative scale",
                good_text().replace("scale=1\n", "scale=-1\n"),
            ),
            (
                "bad coeff",
                good_text().replace("coeff=f0 3\n", "coeff=f0 +3\n"),
            ),
            (
                "non-sequential fact",
                good_text().replace("fact=f1 ", "fact=f2 "),
            ),
            (
                "coeff names missing fact",
                good_text().replace("coeff=f1 ", "coeff=f9 "),
            ),
            ("no facts", {
                let target = form(0, &[("x", 1)]);
                let text = format!(
                    "{HEADER}\n{CLAIM_LINE}\nscale=1\ntarget {}\ndigest=sha256:{}\n",
                    target.canonical_token(),
                    "0".repeat(64)
                );
                text
            }),
            (
                "tab whitespace",
                good_text().replace("target 0/1 x=9/1", "target\t0/1 x=9/1"),
            ),
            (
                "double space",
                good_text().replace("target 0/1 x=9/1", "target 0/1  x=9/1"),
            ),
        ];
        for (name, text) in cases {
            let refusal = verify_text(&text).expect_err(name);
            assert!(
                matches!(
                    refusal.kind(),
                    "malformed"
                        | "non_canonical"
                        | "unsupported_header"
                        | "unsupported_claim"
                        | "digest_mismatch"
                ),
                "{name}: unexpected refusal {refusal:?}"
            );
        }
    }
}

//! Native port of `tools/modular_arith.py` (T11.131.7c).
//!
//! General modular reduction, inversion and iterative arithmetic prototype:
//! derivations from the numeric modulus value, exact certificates with
//! canonical SHA-256 digests, an independent replay verifier, fixture reports
//! and the CLI. **Not on the verdict path.**

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use crate::tools::big_math::{BigInt, BigRat};
use crate::tools::py_json::{self, guard_path_reason, JsonError, ParseOptions, J};
use crate::tools::sha256;

pub const TASK: &str = "T11.116.24";
pub const RECEIPT_ID: &str = "XCII.745";
pub const SCHEMA_CERT: &str = "tekmerion.modular-arithmetic-cert/v1";
pub const SCHEMA_REPORT: &str = "tekmerion.modular-arithmetic-report/v1";
pub const SCHEMA_FIXTURE: &str = "tekmerion.modular-arithmetic-fixture/v1";
pub const DEFAULT_FIXTURE: &str = "research/fixtures/modular-arithmetic/cases.json";
pub const DEFAULT_RESULTS: &str = "research/receipts/xcii745-modular-arithmetic-results.json";
pub const MAX_BITS: u64 = 65536;
pub const SOLINAS_MAX_TERMS: u64 = 8;
pub const MAX_FOLD_STEPS: usize = 10000;

#[derive(Debug, Clone)]
pub struct Refusal {
    pub code: String,
    pub detail: Option<J>,
}

impl Refusal {
    pub fn as_json(&self) -> J {
        let mut members = vec![("code".to_string(), J::Str(self.code.clone()))];
        if let Some(detail) = &self.detail {
            members.push(("detail".to_string(), detail.clone()));
        }
        J::Obj(members)
    }
}

pub type R<T> = Result<T, Refusal>;

fn ref_js(code: &str, detail: J) -> Refusal {
    Refusal {
        code: code.to_string(),
        detail: Some(detail),
    }
}

fn ref_none(code: &str) -> Refusal {
    Refusal {
        code: code.to_string(),
        detail: None,
    }
}

fn obj(members: Vec<(&str, J)>) -> J {
    J::obj(members)
}

fn bi(value: i64) -> BigInt {
    BigInt::from_i64(value)
}

fn s_big(value: &BigInt) -> J {
    J::str(value.to_string())
}

fn ref_js_v(code: &str, detail: J) -> R<()> {
    Err(ref_js(code, detail))
}

fn guard_path(path: &Path) -> R<()> {
    if let Some(reason) = guard_path_reason(path) {
        return Err(ref_js(
            "ForbiddenInputPath",
            obj(vec![
                ("reason", J::str(reason)),
                ("path", J::str(path.to_string_lossy().replace('\\', "/"))),
            ]),
        ));
    }
    Ok(())
}

fn path_posix(path: &Path) -> String {
    path.to_string_lossy().replace('\\', "/")
}

pub fn load_json_strict(path: &Path) -> R<J> {
    guard_path(path)?;
    if !path.is_file() {
        return Err(ref_js(
            "MissingFile",
            obj(vec![("path", J::str(path_posix(path)))]),
        ));
    }
    let raw = match fs::read(path) {
        Ok(raw) => raw,
        Err(error) => {
            return Err(ref_js(
                "UnreadableFile",
                obj(vec![
                    ("path", J::str(path_posix(path))),
                    ("error", J::str(error.to_string())),
                ]),
            ));
        }
    };
    let text = match std::str::from_utf8(&raw) {
        Ok(text) => text,
        Err(error) => {
            return Err(ref_js(
                "UnreadableFile",
                obj(vec![
                    ("path", J::str(path_posix(path))),
                    ("error", J::str(error.to_string())),
                ]),
            ));
        }
    };
    if text.contains('\r') {
        return Err(ref_js(
            "MalformedJson",
            obj(vec![("reason", J::str("crlf"))]),
        ));
    }
    match py_json::parse(text, ParseOptions::strict_wire()) {
        Ok(value) => Ok(value),
        Err(JsonError::DuplicateKey(key)) => {
            Err(ref_js("DuplicateJsonKey", obj(vec![("key", J::str(key))])))
        }
        Err(JsonError::UnsupportedFloat(token)) => Err(ref_js(
            "UnsupportedJsonFloat",
            obj(vec![("token", J::str(token))]),
        )),
        Err(JsonError::InvalidConstant(token)) => Err(ref_js(
            "InvalidJsonConstant",
            obj(vec![("token", J::str(token))]),
        )),
        Err(JsonError::Malformed(reason)) => Err(ref_js(
            "MalformedJson",
            obj(vec![("reason", J::str(reason))]),
        )),
    }
}

pub fn canonical_json(value: &J) -> String {
    value.dumps_canonical(true)
}

pub fn canonical_pretty(value: &J) -> String {
    format!("{}\n", value.dumps_pretty(1, true, true))
}

fn sha256_bytes(data: &[u8]) -> String {
    sha256::hex(data)
}

pub fn sha256_canonical(value: &J) -> String {
    sha256_bytes(canonical_json(value).as_bytes())
}

fn expect_keys<'a>(value: &'a J, required: &[&str], optional: &[&str], label: &str) -> R<&'a J> {
    let Some(members) = value.as_obj() else {
        return Err(ref_js(
            "MalformedObject",
            obj(vec![
                ("label", J::str(label)),
                ("got", J::str(value.type_name())),
            ]),
        ));
    };
    let keys: Vec<&str> = members.iter().map(|(k, _)| k.as_str()).collect();
    let mut missing: Vec<String> = required
        .iter()
        .filter(|key| !keys.contains(&**key))
        .map(|key| key.to_string())
        .collect();
    if !missing.is_empty() {
        missing.sort();
        return Err(ref_js(
            "MissingField",
            obj(vec![
                ("label", J::str(label)),
                ("fields", J::arr(missing.into_iter().map(J::Str).collect())),
            ]),
        ));
    }
    let mut extra: Vec<String> = keys
        .iter()
        .filter(|key| !required.contains(key) && !optional.contains(key))
        .map(|key| key.to_string())
        .collect();
    if !extra.is_empty() {
        extra.sort();
        return Err(ref_js(
            "UnknownField",
            obj(vec![
                ("label", J::str(label)),
                ("fields", J::arr(extra.into_iter().map(J::Str).collect())),
            ]),
        ));
    }
    Ok(value)
}

fn check_bits(value: &BigInt, field: &str) -> R<()> {
    let bits = value.bit_length();
    if bits > MAX_BITS {
        return Err(ref_js(
            "InputTooLarge",
            obj(vec![
                ("field", J::str(field)),
                ("bits", J::Int(bits as i64)),
                ("maximum", J::Int(MAX_BITS as i64)),
            ]),
        ));
    }
    Ok(())
}

fn is_canonical_uint(text: &str) -> bool {
    if text == "0" {
        return true;
    }
    let mut chars = text.chars();
    match chars.next() {
        Some(c) if ('1'..='9').contains(&c) => {}
        _ => return false,
    }
    chars.all(|c| c.is_ascii_digit())
}

fn is_canonical_int(text: &str) -> bool {
    text == "0"
        || (text.starts_with('-') && is_canonical_uint(&text[1..]))
        || is_canonical_uint(text)
}

fn parse_uint(value: &J, field: &str) -> R<BigInt> {
    match value {
        J::Bool(_) => Err(ref_js(
            "ExpectedInteger",
            obj(vec![("field", J::str(field)), ("got", J::str("bool"))]),
        )),
        J::Int(v) => {
            if *v < 0 {
                return Err(ref_js("NegativeInput", obj(vec![("field", J::str(field))])));
            }
            let out = BigInt::from_i64(*v);
            check_bits(&out, field)?;
            Ok(out)
        }
        J::UInt(v) => {
            let out = BigInt::from_decimal(&v.to_string()).unwrap();
            check_bits(&out, field)?;
            Ok(out)
        }
        J::BigInt(text) => {
            let out = BigInt::from_decimal(text).unwrap();
            if out.sign() < 0 {
                return Err(ref_js("NegativeInput", obj(vec![("field", J::str(field))])));
            }
            check_bits(&out, field)?;
            Ok(out)
        }
        J::Str(text) => {
            if text.chars().count() > 20000 {
                return Err(ref_js(
                    "InputTooLarge",
                    obj(vec![
                        ("field", J::str(field)),
                        ("reason", J::str("decimal_string")),
                    ]),
                ));
            }
            if !is_canonical_uint(text) {
                return Err(ref_js(
                    "MalformedInteger",
                    obj(vec![("field", J::str(field))]),
                ));
            }
            let out = BigInt::from_decimal(text).unwrap();
            check_bits(&out, field)?;
            Ok(out)
        }
        other => Err(ref_js(
            "ExpectedInteger",
            obj(vec![
                ("field", J::str(field)),
                ("got", J::str(other.type_name())),
            ]),
        )),
    }
}

fn parse_small_int(value: &J, field: &str, minimum: u64, maximum: u64) -> R<u64> {
    let out = parse_uint(value, field)?;
    if out < bi(minimum as i64) || out > bi(maximum as i64) {
        return Err(ref_js(
            "InputOutOfRange",
            obj(vec![
                ("field", J::str(field)),
                ("minimum", J::Int(minimum as i64)),
                ("maximum", J::Int(maximum as i64)),
            ]),
        ));
    }
    Ok(out.to_u64().unwrap())
}

fn parse_base(value: &J, field: &str) -> R<BigInt> {
    let out = parse_uint(value, field)?;
    if out < bi(2) {
        return Err(ref_js(
            "InvalidBase",
            obj(vec![("field", J::str(field)), ("value", J::big(&out))]),
        ));
    }
    Ok(out)
}

fn parse_claim_int(value: &J, field: &str) -> R<BigInt> {
    match value {
        J::Int(v) => Ok(BigInt::from_i64(*v)),
        J::UInt(v) => Ok(BigInt::from_decimal(&v.to_string()).unwrap()),
        J::BigInt(text) => Ok(BigInt::from_decimal(text).unwrap()),
        _ => Err(ref_js(
            "CertificateMalformed",
            obj(vec![
                ("field", J::str(field)),
                ("reason", J::str("expected_integer")),
            ]),
        )),
    }
}

fn parse_uint_str(value: &J, field: &str) -> R<BigInt> {
    match value {
        J::Str(text) if is_canonical_uint(text) => {
            let out = BigInt::from_decimal(text).unwrap();
            check_bits(&out, field)?;
            Ok(out)
        }
        _ => Err(ref_js(
            "CertificateMalformed",
            obj(vec![
                ("field", J::str(field)),
                ("reason", J::str("expected_unsigned_decimal")),
            ]),
        )),
    }
}

fn parse_int_str(value: &J, field: &str) -> R<BigInt> {
    if let J::Str(text) = value {
        if is_canonical_int(text) && text != "-0" {
            let out = BigInt::from_decimal(text).unwrap();
            let magnitude = out.abs();
            check_bits(&magnitude, field)?;
            return Ok(out);
        }
    }
    Err(ref_js(
        "CertificateMalformed",
        obj(vec![
            ("field", J::str(field)),
            ("reason", J::str("expected_signed_decimal")),
        ]),
    ))
}

fn parse_frac_str(value: &J, field: &str) -> R<BigRat> {
    let J::Str(text) = value else {
        return Err(ref_js(
            "CertificateMalformed",
            obj(vec![
                ("field", J::str(field)),
                ("reason", J::str("expected_fraction_string")),
            ]),
        ));
    };
    let malformed = || {
        ref_js(
            "CertificateMalformed",
            obj(vec![
                ("field", J::str(field)),
                ("reason", J::str("malformed_fraction")),
            ]),
        )
    };
    let Some((num_text, den_text)) = text.split_once('/') else {
        return Err(malformed());
    };
    if den_text.is_empty()
        || !den_text.bytes().all(|b| b.is_ascii_digit())
        || den_text.starts_with('0')
    {
        return Err(malformed());
    }
    if !is_canonical_int(num_text) {
        return Err(malformed());
    }
    let num = BigInt::from_decimal(num_text).ok_or_else(malformed)?;
    let den = BigInt::from_decimal(den_text).ok_or_else(malformed)?;
    if den <= bi(0) {
        return Err(malformed());
    }
    Ok(BigRat::new(num, den))
}

fn check(cond: bool, code: &str, field: &str, detail: Option<J>) -> R<()> {
    if cond {
        return Ok(());
    }
    let mut members = vec![("field".to_string(), J::str(field))];
    if let Some(detail) = detail {
        members.push(("detail".to_string(), detail));
    }
    Err(Refusal {
        code: code.to_string(),
        detail: Some(J::Obj(members)),
    })
}

fn frac_str(value: &BigRat) -> String {
    value.token()
}

fn is_power_of_two(value: &BigInt) -> bool {
    if value.sign() <= 0 {
        return false;
    }
    let bits = value.bit_length();
    if bits == 0 {
        return false;
    }
    *value == BigInt::one().shl(bits - 1)
}

fn non_adjacent_form(value: &BigInt) -> R<Vec<(i64, i64)>> {
    if value.sign() < 0 {
        return Err(ref_js("NegativeInput", obj(vec![("field", J::str("naf"))])));
    }
    let mut terms = Vec::new();
    let mut n = value.clone();
    let mut shift = 0i64;
    while !n.is_zero() {
        let rem4 = n.floor_mod(&bi(4)).to_u64().unwrap();
        if rem4 & 1 == 1 {
            let z = 2i64 - rem4 as i64;
            terms.push((z, shift));
            n = n.sub(&bi(z));
        }
        n = n.shr_floor(1);
        shift += 1;
    }
    Ok(terms)
}

struct NonPowerIdentity {
    k: u64,
    c: BigInt,
}

fn non_power_of_two_identity(p: &BigInt) -> R<NonPowerIdentity> {
    if *p < bi(3) {
        return Err(ref_js("ModulusTooSmall", obj(vec![("p", s_big(p))])));
    }
    if is_power_of_two(p) {
        return Err(ref_js("PowerOfTwoModulus", obj(vec![("p", s_big(p))])));
    }
    let k = p.bit_length();
    let c = BigInt::one().shl(k).sub(p);
    if !(c > bi(0) && c < *p) {
        return Err(ref_js(
            "InvalidModulusIdentity",
            obj(vec![
                ("p", s_big(p)),
                ("k", J::Int(k as i64)),
                ("c", s_big(&c)),
            ]),
        ));
    }
    Ok(NonPowerIdentity { k, c })
}

fn pseudo_mersenne_candidate(p: &BigInt) -> R<J> {
    let ident = non_power_of_two_identity(p)?;
    let k = ident.k;
    let d = ident.c;
    let limit = k / 2;
    let limit = if limit < 1 { 1 } else { limit };
    let small = d.bit_length() <= limit;
    Ok(obj(vec![
        ("supported", J::Bool(small)),
        ("p", s_big(p)),
        ("k", J::Int(k as i64)),
        ("d", s_big(&d)),
        ("two_k", s_big(&BigInt::one().shl(k))),
        ("offset_bits", J::Int(d.bit_length() as i64)),
        ("offset_bit_limit", J::Int(limit as i64)),
    ]))
}

struct PseudoIdentity {
    k: u64,
    d: BigInt,
}

fn derive_pseudo_mersenne(p: &BigInt) -> R<PseudoIdentity> {
    let ident = non_power_of_two_identity(p)?;
    let limit = (ident.k / 2).max(1);
    if ident.c.bit_length() > limit {
        return Err(ref_js(
            "NotPseudoMersenne",
            obj(vec![
                ("p", s_big(p)),
                ("offset_bits", J::Int(ident.c.bit_length() as i64)),
                ("offset_bit_limit", J::Int(limit as i64)),
            ]),
        ));
    }
    Ok(PseudoIdentity {
        k: ident.k,
        d: ident.c,
    })
}

pub fn solinas_candidate(p: &BigInt, max_terms: u64) -> R<J> {
    let ident = non_power_of_two_identity(p)?;
    let terms = non_adjacent_form(&ident.c)?;
    let non_adjacent = terms.windows(2).all(|pair| pair[1].1 - pair[0].1 >= 2);
    let mut total = BigInt::zero();
    for &(coeff, shift) in &terms {
        let term = scale_signed(&BigInt::one().shl(shift as u64), coeff);
        total = total.add(&term);
    }
    let sum_verified = total == ident.c;
    let supported = non_adjacent && sum_verified && (terms.len() as u64) <= max_terms;
    Ok(obj(vec![
        ("supported", J::Bool(supported)),
        ("p", s_big(p)),
        ("k", J::Int(ident.k as i64)),
        ("C", s_big(&ident.c)),
        (
            "terms",
            J::Arr(
                terms
                    .iter()
                    .map(|(coeff, shift)| {
                        obj(vec![
                            ("coefficient", J::Int(*coeff)),
                            ("shift", J::Int(*shift)),
                        ])
                    })
                    .collect(),
            ),
        ),
        ("sparsity", J::Int(terms.len() as i64)),
        ("max_terms", J::Int(max_terms as i64)),
        ("non_adjacent", J::Bool(non_adjacent)),
        ("sum_verified", J::Bool(sum_verified)),
    ]))
}

fn scale_signed(value: &BigInt, coeff: i64) -> BigInt {
    if coeff >= 0 {
        value.mul(&bi(coeff))
    } else {
        value.mul(&bi(-coeff)).neg()
    }
}

struct SolinasIdentity {
    k: u64,
    c: BigInt,
    terms: Vec<(i64, i64)>,
    sparsity: usize,
    max_terms: u64,
}

fn derive_solinas(p: &BigInt, max_terms: u64) -> R<SolinasIdentity> {
    let ident = non_power_of_two_identity(p)?;
    let terms = non_adjacent_form(&ident.c)?;
    let non_adjacent = terms.windows(2).all(|pair| pair[1].1 - pair[0].1 >= 2);
    let mut total = BigInt::zero();
    for &(coeff, shift) in &terms {
        total = total.add(&scale_signed(&BigInt::one().shl(shift as u64), coeff));
    }
    let sum_verified = total == ident.c;
    if !(non_adjacent && sum_verified && (terms.len() as u64) <= max_terms) {
        return Err(ref_js(
            "SolinasTooDense",
            obj(vec![
                ("p", s_big(p)),
                ("sparsity", J::Int(terms.len() as i64)),
                ("max_terms", J::Int(max_terms as i64)),
            ]),
        ));
    }
    let sparsity = terms.len();
    Ok(SolinasIdentity {
        k: ident.k,
        c: ident.c,
        terms,
        sparsity,
        max_terms,
    })
}

pub fn barrett_digit_count(p: &BigInt, base: &BigInt) -> R<u64> {
    if *p < bi(1) {
        return Err(ref_none("ZeroModulus"));
    }
    if *base < bi(2) {
        return Err(ref_js("InvalidBase", obj(vec![("base", J::big(base))])));
    }
    if base.bit_length() > MAX_BITS {
        return Err(ref_js(
            "InputTooLarge",
            obj(vec![("field", J::str("base"))]),
        ));
    }
    let mut n = 1u64;
    let mut power = base.clone();
    while power <= *p {
        power = power.mul(base);
        n += 1;
        if n > MAX_BITS {
            return Err(ref_js(
                "InputTooLarge",
                obj(vec![("field", J::str("base_digits"))]),
            ));
        }
    }
    Ok(n)
}

fn check_power_budget(base: &BigInt, n: u64) -> R<()> {
    let bits = n as u128 * base.bit_length() as u128;
    if bits > (MAX_BITS as u128) + 1024 {
        return Err(ref_js(
            "InputTooLarge",
            obj(vec![
                ("field", J::str("base_power")),
                ("bits", J::UInt(bits as u64)),
            ]),
        ));
    }
    Ok(())
}

struct BarrettParams {
    p: BigInt,
    base: BigInt,
    n: u64,
    b2n: BigInt,
    bnm1: BigInt,
    bnp1: BigInt,
    bn: BigInt,
    mu: BigInt,
    rem_mu: BigInt,
    derivation: J,
}

fn derive_barrett(p: &BigInt, base: &BigInt, n_opt: Option<u64>) -> R<BarrettParams> {
    if *p < bi(1) {
        return Err(ref_none("ZeroModulus"));
    }
    if *base < bi(2) {
        return Err(ref_js("InvalidBase", obj(vec![("base", J::big(base))])));
    }
    let n = match n_opt {
        Some(n) => n,
        None => barrett_digit_count(p, base)?,
    };
    if n < 1 {
        return Err(ref_js(
            "InvalidRadixDigits",
            obj(vec![("n", J::Int(n as i64))]),
        ));
    }
    check_power_budget(base, 2 * n + 2)?;
    let bnm1 = base.pow_u64(n - 1);
    let bn = base.pow_u64(n);
    if !(bnm1 <= *p && *p < bn) {
        return Err(ref_js(
            "BarrettRadixMismatch",
            obj(vec![
                ("p", s_big(p)),
                ("base", J::big(base)),
                ("n", J::Int(n as i64)),
            ]),
        ));
    }
    let b2n = base.pow_u64(2 * n);
    let bnp1 = base.pow_u64(n + 1);
    let (mu, rem_mu) = b2n.div_rem_floor(p);
    if !(rem_mu >= bi(0) && rem_mu < *p) {
        return Err(ref_js(
            "BarrettBoundViolation",
            obj(vec![("field", J::str("mu_remainder"))]),
        ));
    }
    let xmax = b2n.sub(&bi(1));
    let x1_max = xmax.floor_div(&bnm1);
    if x1_max != bnp1.sub(&bi(1)) {
        return Err(ref_js(
            "BarrettBoundViolation",
            obj(vec![("field", J::str("x1_max"))]),
        ));
    }
    let mu_min = BigRat::new(b2n.sub(&p.sub(&bi(1))), p.clone());
    let lower_difference = |x: &BigInt| -> BigRat {
        let x1_lower = BigRat::new(x.sub(&bnm1.sub(&bi(1))), bnm1.clone());
        let lhs = x1_lower.mul(&mu_min).div(&BigRat::from_int(&bnp1));
        let rhs = BigRat::new(x.clone(), p.clone()).sub(&BigRat::from_i64(2));
        lhs.sub(&rhs)
    };
    let l0 = lower_difference(&BigInt::zero());
    let lmax = lower_difference(&xmax);
    if !(!l0.is_negative() && !lmax.is_negative()) {
        return Err(ref_js(
            "BarrettBoundViolation",
            obj(vec![("field", J::str("error_lower_endpoints"))]),
        ));
    }
    if !(mu.mul(p) <= b2n && bnm1 <= *p) {
        return Err(ref_js(
            "BarrettBoundViolation",
            obj(vec![("field", J::str("error_upper"))]),
        ));
    }
    let derivation = obj(vec![
        ("base", J::big(base)),
        ("n", J::Int(n as i64)),
        ("b_pow_2n", s_big(&b2n)),
        ("mu", s_big(&mu)),
        ("rem_mu", s_big(&rem_mu)),
        ("mu_p_le_b2n", J::Bool(true)),
        ("rem_mu_in_range", J::Bool(true)),
        ("p_in_digit_range", J::Bool(true)),
        ("b_pow_n_minus_1", s_big(&bnm1)),
        ("x1_max", s_big(&x1_max)),
        ("x1_max_below_b_n_plus_1", J::Bool(true)),
        ("error_upper_formula", J::str("q_hat <= floor(x/p) = q")),
        ("error_lower_endpoint_0", J::str(frac_str(&l0))),
        ("error_lower_endpoint_xmax", J::str(frac_str(&lmax))),
        ("error_lower_endpoints_nonnegative", J::Bool(true)),
        ("error_lower", J::Int(0)),
        ("error_upper", J::Int(2)),
        ("remainder_upper_exclusive", s_big(&p.mul(&bi(3)))),
        ("max_conditional_subtractions", J::Int(2)),
    ]);
    Ok(BarrettParams {
        p: p.clone(),
        base: base.clone(),
        n,
        b2n,
        bnm1,
        bnp1,
        bn,
        mu,
        rem_mu,
        derivation,
    })
}

struct MontgomeryIdentity {
    p: BigInt,
    radix_bits: u64,
    r: BigInt,
    p_inv: BigInt,
    p_prime: BigInt,
    k: BigInt,
}

fn mod_inverse(a: &BigInt, modulus: &BigInt) -> Option<BigInt> {
    let mut old_r = a.floor_mod(modulus);
    let mut r = modulus.clone();
    let mut old_s = BigInt::one();
    let mut s = BigInt::zero();
    while !r.is_zero() {
        let (q, rem) = old_r.div_rem_floor(&r);
        old_r = r;
        r = rem;
        let next_s = old_s.sub(&q.mul(&s));
        old_s = s;
        s = next_s;
    }
    if old_r == BigInt::one() {
        Some(old_s.floor_mod(modulus))
    } else {
        None
    }
}

fn derive_montgomery(p: &BigInt, radix_bits: u64) -> R<MontgomeryIdentity> {
    if p.is_zero() {
        return Err(ref_none("ZeroModulus"));
    }
    if *p < bi(3) {
        return Err(ref_js("ModulusTooSmall", obj(vec![("p", s_big(p))])));
    }
    if p.is_even() {
        return Err(ref_js("ModulusNotOdd", obj(vec![("p", s_big(p))])));
    }
    if radix_bits < 1 {
        return Err(ref_js(
            "InvalidRadix",
            obj(vec![("radix_bits", J::Int(radix_bits as i64))]),
        ));
    }
    if radix_bits > MAX_BITS {
        return Err(ref_js(
            "InputTooLarge",
            obj(vec![("field", J::str("radix_bits"))]),
        ));
    }
    let r = BigInt::one().shl(radix_bits);
    if p.gcd_value(&r) != BigInt::one() {
        return Err(ref_js(
            "ModulusNotCoprimeToRadix",
            obj(vec![
                ("p", s_big(p)),
                ("radix_bits", J::Int(radix_bits as i64)),
            ]),
        ));
    }
    let p_inv = mod_inverse(p, &r).ok_or_else(|| {
        ref_js(
            "MontgomeryIdentityFailure",
            obj(vec![("field", J::str("p_inv"))]),
        )
    })?;
    if p.mul(&p_inv).floor_mod(&r) != BigInt::one() {
        return Err(ref_js(
            "MontgomeryIdentityFailure",
            obj(vec![("field", J::str("p_inv"))]),
        ));
    }
    let p_prime = p_inv.neg().floor_mod(&r);
    let numerator = p.mul(&p_prime).add(&BigInt::one());
    if !numerator.floor_mod(&r).is_zero() {
        return Err(ref_js(
            "MontgomeryIdentityFailure",
            obj(vec![("field", J::str("p_prime"))]),
        ));
    }
    let k = numerator.floor_div(&r);
    if !(p_prime >= bi(0) && p_prime < r && k >= bi(1)) {
        return Err(ref_js(
            "MontgomeryIdentityFailure",
            obj(vec![("field", J::str("range"))]),
        ));
    }
    Ok(MontgomeryIdentity {
        p: p.clone(),
        radix_bits,
        r,
        p_inv,
        p_prime,
        k,
    })
}

fn fibonacci_bound(p: &BigInt) -> R<J> {
    if *p < bi(1) {
        return Err(ref_none("ZeroModulus"));
    }
    let mut fibs: Vec<BigInt> = vec![BigInt::one(), BigInt::one()];
    loop {
        let nxt = fibs[fibs.len() - 1].add(&fibs[fibs.len() - 2]);
        if nxt <= *p && (fibs.len() as u64) < MAX_BITS * 2 {
            fibs.push(nxt);
        } else {
            break;
        }
    }
    let k = fibs.len() as i64;
    let fn2 = fibs[fibs.len() - 1].clone();
    let fn3 = fibs[fibs.len() - 1].add(&fibs[fibs.len() - 2]);
    let max_steps = (k - 2).max(0);
    if !(fn2 <= *p && *p < fn3) {
        return Err(ref_js(
            "FibonacciBoundFailure",
            obj(vec![("p", s_big(p)), ("k", J::Int(k))]),
        ));
    }
    if max_steps < 0 {
        return Err(ref_js(
            "FibonacciBoundFailure",
            obj(vec![("p", s_big(p)), ("k", J::Int(k))]),
        ));
    }
    Ok(obj(vec![
        ("method", J::str("fibonacci_lame")),
        ("p", s_big(p)),
        ("lower_F_N_plus_2", s_big(&fn2)),
        ("upper_F_N_plus_3", s_big(&fn3)),
        ("witness_lower_ok", J::Bool(fn2 <= *p)),
        ("witness_upper_ok", J::Bool(*p < fn3)),
        ("max_steps", J::Int(max_steps)),
    ]))
}

fn fold_bound(width: u64, k: u64, p: &BigInt, c: &BigInt) -> R<(u64, BigInt)> {
    if !(*c > bi(0) && *c < *p) {
        return Err(ref_js(
            "InvalidModulusIdentity",
            obj(vec![
                ("k", J::Int(k as i64)),
                ("c", s_big(c)),
                ("p", s_big(p)),
            ]),
        ));
    }
    let limit = BigInt::one().shl(k);
    let mut b = BigInt::one().shl(width).sub(&BigInt::one());
    let mut folds = 0u64;
    while b >= limit {
        let (hi, lo) = b.div_rem_floor(&limit);
        let nxt = lo.add(&hi.mul(c));
        if nxt >= b {
            return Err(ref_js(
                "FoldBoundNonDecreasing",
                obj(vec![("width", J::Int(width as i64))]),
            ));
        }
        b = nxt;
        folds += 1;
        if folds as usize > MAX_FOLD_STEPS {
            return Err(ref_js(
                "FoldBoundExceeded",
                obj(vec![("width", J::Int(width as i64))]),
            ));
        }
    }
    Ok((folds, b))
}

fn effective_width(x: &BigInt, width: Option<u64>) -> R<(u64, &'static str)> {
    match width {
        None => Ok((x.bit_length().max(1), "derived")),
        Some(width) => {
            if width < 1 {
                return Err(ref_js(
                    "InvalidWidth",
                    obj(vec![("width", J::Int(width as i64))]),
                ));
            }
            if *x >= BigInt::one().shl(width) {
                return Err(ref_js(
                    "InputExceedsDeclaredWidth",
                    obj(vec![
                        ("input_bits", J::Int(x.bit_length() as i64)),
                        ("width", J::Int(width as i64)),
                    ]),
                ));
            }
            Ok((width, "declared"))
        }
    }
}

pub fn reduce_pseudo_mersenne(x: &BigInt, p: &BigInt, width: Option<u64>) -> R<J> {
    let ident = derive_pseudo_mersenne(p)?;
    let k = ident.k;
    let d = ident.d;
    let (eff_width, width_source) = effective_width(x, width)?;
    let mut folds: Vec<(BigInt, BigInt, BigInt)> = Vec::new();
    let mut cur = x.clone();
    let limit = BigInt::one().shl(k);
    while cur >= limit {
        let (hi, lo) = cur.div_rem_floor(&limit);
        let nxt = lo.add(&hi.mul(&d));
        if cur != hi.mul(p).add(&nxt) {
            return Err(ref_js(
                "IdentityMismatch",
                obj(vec![("field", J::str("fold_identity"))]),
            ));
        }
        if hi > bi(0) && nxt >= cur {
            return Err(ref_js(
                "FoldNotDecreasing",
                obj(vec![("step", J::Int(folds.len() as i64 + 1))]),
            ));
        }
        folds.push((hi, lo, nxt.clone()));
        cur = nxt;
        if folds.len() > MAX_FOLD_STEPS {
            return Err(ref_js(
                "FoldBoundExceeded",
                obj(vec![("input_bits", J::Int(x.bit_length() as i64))]),
            ));
        }
    }
    let cond = if cur >= *p { 1i64 } else { 0 };
    let rem = cur.sub(&bi(cond).mul(p));
    if !(rem >= bi(0) && rem < *p) {
        return Err(ref_js(
            "IdentityMismatch",
            obj(vec![("field", J::str("remainder_range"))]),
        ));
    }
    let mut q_total = bi(cond);
    for (hi, _, _) in &folds {
        q_total = q_total.add(hi);
    }
    if *x != q_total.mul(p).add(&rem) {
        return Err(ref_js(
            "IdentityMismatch",
            obj(vec![("field", J::str("telescoped_identity"))]),
        ));
    }
    let (fold_bound, bound_after) = fold_bound(eff_width, k, p, &d)?;
    if folds.len() as u64 > fold_bound {
        return Err(ref_js(
            "BoundMismatch",
            obj(vec![
                ("field", J::str("fold_count")),
                ("actual", J::Int(folds.len() as i64)),
                ("bound", J::Int(fold_bound as i64)),
            ]),
        ));
    }
    let each_fold_identity = folds.iter().enumerate().all(|(i, (hi, _, folded))| {
        let prev = if i == 0 { x } else { &folds[i - 1].2 };
        hi.mul(p).add(folded) == *prev
    });
    let checks = obj(vec![
        ("identity_p_eq_2k_minus_d", J::Bool(*p == limit.sub(&d))),
        ("offset_nonnegative_below_p", J::Bool(d > bi(0) && d < *p)),
        ("each_fold_identity", J::Bool(each_fold_identity)),
        ("final_below_2k", J::Bool(cur < limit)),
        ("cond_subtractions_le_one", J::Bool(cond <= 1)),
        (
            "telescoped_identity",
            J::Bool(*x == q_total.mul(p).add(&rem)),
        ),
        ("remainder_in_range", J::Bool(rem >= bi(0) && rem < *p)),
        (
            "fold_count_within_derived_bound",
            J::Bool(folds.len() as u64 <= fold_bound),
        ),
    ]);
    let folds_json = J::Arr(
        folds
            .iter()
            .enumerate()
            .map(|(i, (hi, lo, folded))| {
                obj(vec![
                    ("i", J::Int(i as i64 + 1)),
                    ("hi", s_big(hi)),
                    ("lo", s_big(lo)),
                    ("folded", s_big(folded)),
                ])
            })
            .collect(),
    );
    Ok(obj(vec![
        ("kind", J::str("pseudo_mersenne_reduction")),
        (
            "identity",
            obj(vec![
                ("p", s_big(p)),
                ("k", J::Int(k as i64)),
                ("d", s_big(&d)),
                ("two_k", s_big(&limit)),
            ]),
        ),
        (
            "input",
            obj(vec![
                ("x", s_big(x)),
                ("width", J::Int(eff_width as i64)),
                ("width_source", J::str(width_source)),
            ]),
        ),
        (
            "bound",
            obj(vec![
                ("method", J::str("fold_contraction")),
                ("input_width", J::Int(eff_width as i64)),
                ("fold_bound", J::Int(fold_bound as i64)),
                ("bound_after_folds", s_big(&bound_after)),
                ("max_conditional_subtractions", J::Int(1)),
            ]),
        ),
        ("folds", folds_json),
        ("fold_count", J::Int(folds.len() as i64)),
        (
            "final",
            obj(vec![
                ("pre_conditional", s_big(&cur)),
                ("conditional_subtractions", J::Int(cond)),
                ("remainder", s_big(&rem)),
                ("quotient", s_big(&q_total)),
            ]),
        ),
        ("checks", checks),
    ]))
}

pub fn reduce_solinas(x: &BigInt, p: &BigInt, width: Option<u64>, max_terms: u64) -> R<J> {
    let ident = derive_solinas(p, max_terms)?;
    let k = ident.k;
    let c = ident.c;
    let terms = ident.terms;
    let (eff_width, width_source) = effective_width(x, width)?;
    let mut folds: Vec<(BigInt, BigInt, Vec<BigInt>, BigInt)> = Vec::new();
    let mut cur = x.clone();
    let limit = BigInt::one().shl(k);
    while cur >= limit {
        let (hi, lo) = cur.div_rem_floor(&limit);
        let contributions: Vec<BigInt> = terms
            .iter()
            .map(|&(coeff, shift)| scale_signed(&hi.shl(shift as u64), coeff))
            .collect();
        let mut sum = BigInt::zero();
        for value in &contributions {
            sum = sum.add(value);
        }
        if sum != hi.mul(&c) {
            return Err(ref_js(
                "IdentityMismatch",
                obj(vec![("field", J::str("sparse_terms"))]),
            ));
        }
        let folded = lo.add(&sum);
        if folded != lo.add(&sum) {
            return Err(ref_js(
                "IdentityMismatch",
                obj(vec![("field", J::str("sparse_fold"))]),
            ));
        }
        if cur != hi.mul(p).add(&folded) {
            return Err(ref_js(
                "IdentityMismatch",
                obj(vec![("field", J::str("fold_identity"))]),
            ));
        }
        if hi > bi(0) && folded >= cur {
            return Err(ref_js(
                "FoldNotDecreasing",
                obj(vec![("step", J::Int(folds.len() as i64 + 1))]),
            ));
        }
        folds.push((hi, lo, contributions, folded.clone()));
        cur = folded;
        if folds.len() > MAX_FOLD_STEPS {
            return Err(ref_js(
                "FoldBoundExceeded",
                obj(vec![("input_bits", J::Int(x.bit_length() as i64))]),
            ));
        }
    }
    let cond = if cur >= *p { 1i64 } else { 0 };
    let rem = cur.sub(&bi(cond).mul(p));
    if !(rem >= bi(0) && rem < *p) {
        return Err(ref_js(
            "IdentityMismatch",
            obj(vec![("field", J::str("remainder_range"))]),
        ));
    }
    let mut q_total = bi(cond);
    for (hi, _, _, _) in &folds {
        q_total = q_total.add(hi);
    }
    if *x != q_total.mul(p).add(&rem) {
        return Err(ref_js(
            "IdentityMismatch",
            obj(vec![("field", J::str("telescoped_identity"))]),
        ));
    }
    let (fold_bound, bound_after) = fold_bound(eff_width, k, p, &c)?;
    if folds.len() as u64 > fold_bound {
        return Err(ref_js(
            "BoundMismatch",
            obj(vec![
                ("field", J::str("fold_count")),
                ("actual", J::Int(folds.len() as i64)),
                ("bound", J::Int(fold_bound as i64)),
            ]),
        ));
    }
    let mut terms_sum = BigInt::zero();
    for &(coeff, shift) in &terms {
        terms_sum = terms_sum.add(&scale_signed(&BigInt::one().shl(shift as u64), coeff));
    }
    let each_fold_identity = folds.iter().enumerate().all(|(i, (hi, _, _, folded))| {
        let prev = if i == 0 { x } else { &folds[i - 1].3 };
        hi.mul(p).add(folded) == *prev
    });
    let term_contributions_sum = folds.iter().all(|(hi, _, contribs, _)| {
        let mut sum = BigInt::zero();
        for value in contribs {
            sum = sum.add(value);
        }
        sum == hi.mul(&c)
    });
    let checks = obj(vec![
        ("sparse_terms_sum_to_C", J::Bool(terms_sum == c)),
        (
            "terms_non_adjacent",
            J::Bool(terms.windows(2).all(|pair| pair[1].1 - pair[0].1 >= 2)),
        ),
        (
            "sparsity_within_bound",
            J::Bool((terms.len() as u64) <= max_terms),
        ),
        ("identity_p_eq_2k_minus_C", J::Bool(*p == limit.sub(&c))),
        ("each_fold_identity", J::Bool(each_fold_identity)),
        ("term_contributions_sum", J::Bool(term_contributions_sum)),
        ("final_below_2k", J::Bool(cur < limit)),
        ("cond_subtractions_le_one", J::Bool(cond <= 1)),
        (
            "telescoped_identity",
            J::Bool(*x == q_total.mul(p).add(&rem)),
        ),
        ("remainder_in_range", J::Bool(rem >= bi(0) && rem < *p)),
        (
            "fold_count_within_derived_bound",
            J::Bool((folds.len() as u64) <= fold_bound),
        ),
    ]);
    let folds_json = J::Arr(
        folds
            .iter()
            .enumerate()
            .map(|(i, (hi, lo, contribs, folded))| {
                obj(vec![
                    ("i", J::Int(i as i64 + 1)),
                    ("hi", s_big(hi)),
                    ("lo", s_big(lo)),
                    (
                        "term_contributions",
                        J::Arr(contribs.iter().map(s_big).collect()),
                    ),
                    ("folded", s_big(folded)),
                ])
            })
            .collect(),
    );
    Ok(obj(vec![
        ("kind", J::str("solinas_reduction")),
        (
            "identity",
            obj(vec![
                ("p", s_big(p)),
                ("k", J::Int(k as i64)),
                ("C", s_big(&c)),
                (
                    "terms",
                    J::Arr(
                        terms
                            .iter()
                            .map(|&(coeff, shift)| {
                                obj(vec![
                                    ("coefficient", J::Int(coeff)),
                                    ("shift", J::Int(shift)),
                                ])
                            })
                            .collect(),
                    ),
                ),
                ("sparsity", J::Int(ident.sparsity as i64)),
                ("max_terms", J::Int(max_terms as i64)),
                ("sum_verified", J::Bool(true)),
                ("non_adjacent", J::Bool(true)),
            ]),
        ),
        (
            "input",
            obj(vec![
                ("x", s_big(x)),
                ("width", J::Int(eff_width as i64)),
                ("width_source", J::str(width_source)),
            ]),
        ),
        (
            "bound",
            obj(vec![
                ("method", J::str("sparse_fold_contraction")),
                ("input_width", J::Int(eff_width as i64)),
                ("fold_bound", J::Int(fold_bound as i64)),
                ("bound_after_folds", s_big(&bound_after)),
                ("max_conditional_subtractions", J::Int(1)),
            ]),
        ),
        ("folds", folds_json),
        ("fold_count", J::Int(folds.len() as i64)),
        (
            "final",
            obj(vec![
                ("pre_conditional", s_big(&cur)),
                ("conditional_subtractions", J::Int(cond)),
                ("remainder", s_big(&rem)),
                ("quotient", s_big(&q_total)),
            ]),
        ),
        ("checks", checks),
    ]))
}

pub fn reduce_barrett(x: &BigInt, p: &BigInt, base: &BigInt, n_opt: Option<u64>) -> R<J> {
    let params = derive_barrett(p, base, n_opt)?;
    let b2n = &params.b2n;
    let bnm1 = &params.bnm1;
    let bnp1 = &params.bnp1;
    let mu = &params.mu;
    if x >= b2n {
        return Err(ref_js(
            "BarrettInputOutOfRange",
            obj(vec![
                ("input_bits", J::Int(x.bit_length() as i64)),
                ("maximum_bits", J::Int(b2n.bit_length() as i64 - 1)),
            ]),
        ));
    }
    let (x1, x0) = x.div_rem_floor(bnm1);
    if x1 >= *bnp1 {
        return Err(ref_js(
            "BarrettBoundViolation",
            obj(vec![("field", J::str("x1_range"))]),
        ));
    }
    let q_hat = x1.mul(mu).floor_div(bnp1);
    let (q, _) = x.div_rem_floor(p);
    let error = q.sub(&q_hat);
    if !(error >= bi(0) && error <= bi(2)) {
        return Err(ref_js(
            "BarrettErrorBoundViolation",
            obj(vec![
                ("quotient_error", J::big(&error)),
                ("derived_lower", J::Int(0)),
                ("derived_upper", J::Int(2)),
            ]),
        ));
    }
    let r0 = x.sub(&q_hat.mul(p));
    let cond = r0.floor_div(p);
    if !(cond >= bi(0) && cond <= bi(2)) {
        return Err(ref_js(
            "BarrettErrorBoundViolation",
            obj(vec![("conditional_subtractions", J::big(&cond))]),
        ));
    }
    let rem = r0.sub(&cond.mul(p));
    if !(rem >= bi(0) && rem < *p) {
        return Err(ref_js(
            "IdentityMismatch",
            obj(vec![("field", J::str("remainder_range"))]),
        ));
    }
    if cond != error {
        return Err(ref_js(
            "IdentityMismatch",
            obj(vec![(
                "field",
                J::str("conditional_subtractions_equal_error"),
            )]),
        ));
    }
    if q != q_hat.add(&cond) || *x != q.mul(p).add(&rem) {
        return Err(ref_js(
            "IdentityMismatch",
            obj(vec![("field", J::str("telescoped_identity"))]),
        ));
    }
    let checks = obj(vec![
        ("q_hat_le_q", J::Bool(q_hat <= q)),
        (
            "error_within_derived_range",
            J::Bool(error >= bi(0) && error <= bi(2)),
        ),
        ("error_upper_derivation", J::Bool(mu.mul(p) <= *b2n)),
        ("p_in_digit_range", J::Bool(*bnm1 <= *p && *p < params.bn)),
        ("x1_below_b_n_plus_1", J::Bool(x1 < *bnp1)),
        ("r0_exact", J::Bool(r0 == x.sub(&q_hat.mul(p)))),
        (
            "r0_upper_exclusive_3p",
            J::Bool(r0 >= bi(0) && r0 < p.mul(&bi(3))),
        ),
        ("conditional_subtractions_eq_error", J::Bool(cond == error)),
        ("conditional_subtractions_le_two", J::Bool(cond <= bi(2))),
        ("telescoped_identity", J::Bool(*x == q.mul(p).add(&rem))),
        ("remainder_in_range", J::Bool(rem >= bi(0) && rem < *p)),
    ]);
    Ok(obj(vec![
        ("kind", J::str("barrett_reduction")),
        (
            "identity",
            obj(vec![
                ("p", s_big(p)),
                ("base", J::big(base)),
                ("n", J::Int(params.n as i64)),
                ("mu", s_big(mu)),
                ("rem_mu", s_big(&params.rem_mu)),
            ]),
        ),
        ("bound_derivation", params.derivation.clone()),
        ("input", obj(vec![("x", s_big(x))])),
        (
            "approx",
            obj(vec![
                ("x1", s_big(&x1)),
                ("x0", s_big(&x0)),
                ("q_hat", s_big(&q_hat)),
                ("true_quotient", s_big(&q)),
                ("quotient_error", J::big(&error)),
            ]),
        ),
        (
            "reduction",
            obj(vec![
                ("r0", s_big(&r0)),
                ("conditional_subtractions", J::big(&cond)),
                ("final_remainder", s_big(&rem)),
                ("quotient", s_big(&q)),
            ]),
        ),
        ("checks", checks),
    ]))
}

pub fn reduce_wide_barrett(x: &BigInt, p: &BigInt, base: &BigInt, n_opt: Option<u64>) -> R<J> {
    let params = derive_barrett(p, base, n_opt)?;
    let n = params.n;
    let chunk_base = base.pow_u64(n);
    let mut digits: Vec<BigInt> = Vec::new();
    if x.is_zero() {
        digits.push(BigInt::zero());
    } else {
        let mut rem_split = x.clone();
        while !rem_split.is_zero() {
            let (q, chunk) = rem_split.div_rem_floor(&chunk_base);
            rem_split = q;
            digits.push(chunk);
        }
        digits.reverse();
    }
    let mut acc = BigInt::zero();
    let mut q_total = BigInt::zero();
    let mut stages = Vec::new();
    for (index, chunk) in digits.iter().enumerate() {
        let t = acc.mul(&chunk_base).add(chunk);
        if t >= params.b2n {
            return Err(ref_js(
                "WideStageOutOfRange",
                obj(vec![
                    ("stage", J::Int(index as i64)),
                    ("bits", J::Int(t.bit_length() as i64)),
                ]),
            ));
        }
        let stage_cert = reduce_barrett(&t, p, base, Some(n))?;
        let stage_q = parse_uint_str(
            stage_cert
                .get("reduction")
                .and_then(|r| r.get("quotient"))
                .unwrap(),
            "stage.quotient",
        )?;
        let stage_r = parse_uint_str(
            stage_cert
                .get("reduction")
                .and_then(|r| r.get("final_remainder"))
                .unwrap(),
            "stage.final_remainder",
        )?;
        stages.push(obj(vec![
            ("index", J::Int(index as i64)),
            ("chunk", s_big(chunk)),
            ("acc_before", s_big(&acc)),
            ("t", s_big(&t)),
            ("barrett", stage_cert),
        ]));
        q_total = q_total.mul(&chunk_base).add(&stage_q);
        acc = stage_r;
    }
    if !(acc >= bi(0) && acc < *p) {
        return Err(ref_js(
            "IdentityMismatch",
            obj(vec![("field", J::str("final_remainder_range"))]),
        ));
    }
    if *x != q_total.mul(p).add(&acc) {
        return Err(ref_js(
            "IdentityMismatch",
            obj(vec![("field", J::str("composed_identity"))]),
        ));
    }
    let single_stage = stages.iter().all(|stage| {
        let rem = parse_uint_str(
            stage
                .get("barrett")
                .and_then(|b| b.get("reduction"))
                .and_then(|r| r.get("final_remainder"))
                .unwrap(),
            "stage.final_remainder",
        )
        .unwrap();
        rem >= bi(0) && rem < *p
    });
    let checks = obj(vec![
        ("chunk_count_matches", J::Bool(stages.len() == digits.len())),
        ("single_stage_remainder_in_range", J::Bool(single_stage)),
        ("composed_identity", J::Bool(*x == q_total.mul(p).add(&acc))),
        (
            "final_remainder_in_range",
            J::Bool(acc >= bi(0) && acc < *p),
        ),
    ]);
    Ok(obj(vec![
        ("kind", J::str("wide_barrett_reduction")),
        (
            "identity",
            obj(vec![
                ("p", s_big(p)),
                ("base", J::big(base)),
                ("n", J::Int(n as i64)),
                ("chunk_base", s_big(&chunk_base)),
            ]),
        ),
        ("input", obj(vec![("x", s_big(x))])),
        ("stages", J::Arr(stages)),
        (
            "composition",
            obj(vec![
                ("chunk_count", J::Int(digits.len() as i64)),
                ("quotient", s_big(&q_total)),
                ("final_remainder", s_big(&acc)),
                ("max_conditional_subtractions_per_stage", J::Int(2)),
            ]),
        ),
        ("checks", checks),
    ]))
}

pub fn reduce_montgomery(t_value: &BigInt, p: &BigInt, radix_bits: u64) -> R<J> {
    let ident = derive_montgomery(p, radix_bits)?;
    let r = &ident.r;
    let p_prime = &ident.p_prime;
    let bound = p.mul(r);
    if *t_value >= bound {
        return Err(ref_js(
            "MontgomeryInputOutOfRange",
            obj(vec![
                ("input_bits", J::Int(t_value.bit_length() as i64)),
                ("maximum_bits", J::Int(bound.bit_length() as i64 - 1)),
            ]),
        ));
    }
    let t_mod = t_value.floor_mod(r);
    let m = t_mod.mul(p_prime).floor_mod(r);
    let total = t_value.add(&m.mul(p));
    if !total.floor_mod(r).is_zero() {
        return Err(ref_js("MontgomeryCancellationFailure", obj(vec![])));
    }
    let u = total.floor_div(r);
    if !(m >= bi(0) && m < *r && u >= bi(0) && u < p.mul(&bi(2))) {
        return Err(ref_js(
            "MontgomeryBoundViolation",
            obj(vec![("m", s_big(&m)), ("U", s_big(&u))]),
        ));
    }
    let cond = if u >= *p { 1i64 } else { 0 };
    let result = u.sub(&bi(cond).mul(p));
    if !(result >= bi(0) && result < *p) {
        return Err(ref_js(
            "IdentityMismatch",
            obj(vec![("field", J::str("remainder_range"))]),
        ));
    }
    if !result.mul(r).sub(t_value).floor_mod(p).is_zero() {
        return Err(ref_js(
            "IdentityMismatch",
            obj(vec![("field", J::str("montgomery_congruence"))]),
        ));
    }
    let checks = obj(vec![
        (
            "p_inv_identity",
            J::Bool(p.mul(&ident.p_inv).floor_mod(r) == BigInt::one()),
        ),
        (
            "p_prime_congruent_minus_one",
            J::Bool(p.mul(p_prime).floor_mod(r) == r.sub(&BigInt::one())),
        ),
        (
            "p_prime_plus_one_eq_kR",
            J::Bool(p.mul(p_prime).add(&BigInt::one()) == ident.k.mul(r)),
        ),
        (
            "input_in_range",
            J::Bool(t_value >= &bi(0) && t_value < &p.mul(r)),
        ),
        ("m_in_range", J::Bool(m >= bi(0) && m < *r)),
        ("divisible_by_R", J::Bool(total.floor_mod(r).is_zero())),
        ("T_plus_mp_eq_U_R", J::Bool(total == u.mul(r))),
        ("U_below_2p", J::Bool(u >= bi(0) && u < p.mul(&bi(2)))),
        ("cond_subtractions_le_one", J::Bool(cond <= 1)),
        (
            "result_congruent_mod_p",
            J::Bool(result.mul(r).sub(t_value).floor_mod(p).is_zero()),
        ),
        ("result_in_range", J::Bool(result >= bi(0) && result < *p)),
    ]);
    Ok(obj(vec![
        ("kind", J::str("montgomery_reduction")),
        (
            "identity",
            obj(vec![
                ("p", s_big(p)),
                ("radix_bits", J::Int(radix_bits as i64)),
                ("R", s_big(r)),
                ("p_inv", s_big(&ident.p_inv)),
                ("p_prime", s_big(p_prime)),
                ("k", s_big(&ident.k)),
            ]),
        ),
        ("input", obj(vec![("T", s_big(t_value))])),
        (
            "bound",
            obj(vec![
                ("T_upper_exclusive", s_big(&p.mul(r))),
                ("U_upper_exclusive", s_big(&p.mul(&bi(2)))),
                ("max_conditional_subtractions", J::Int(1)),
            ]),
        ),
        (
            "reduction",
            obj(vec![
                ("T_mod_R", s_big(&t_mod)),
                ("m", s_big(&m)),
                ("T_plus_m_p", s_big(&total)),
                ("U", s_big(&u)),
                ("conditional_subtractions", J::Int(cond)),
                ("final_remainder", s_big(&result)),
            ]),
        ),
        ("checks", checks),
    ]))
}

pub fn reduce_generic(x: &BigInt, p: &BigInt) -> R<J> {
    if p.is_zero() {
        return Err(ref_none("ZeroModulus"));
    }
    let (q, r) = x.div_rem_floor(p);
    let checks = obj(vec![
        ("x_eq_qp_plus_r", J::Bool(*x == q.mul(p).add(&r))),
        ("remainder_in_range", J::Bool(r >= bi(0) && r < *p)),
    ]);
    Ok(obj(vec![
        ("kind", J::str("generic_division_reduction")),
        ("identity", obj(vec![("p", s_big(p))])),
        ("input", obj(vec![("x", s_big(x))])),
        (
            "reduction",
            obj(vec![("quotient", s_big(&q)), ("remainder", s_big(&r))]),
        ),
        ("checks", checks),
    ]))
}

fn bit_at(x: &BigInt, index: u64) -> bool {
    let shifted = x.shr_floor(index);
    let rem = shifted.floor_mod(&bi(2));
    rem == BigInt::one()
}

pub fn reduce_generic_binary(x: &BigInt, p: &BigInt) -> R<J> {
    if p.is_zero() {
        return Err(ref_none("ZeroModulus"));
    }
    let (q, rem, iterations, subtractions) = if *p == BigInt::one() {
        (x.clone(), BigInt::zero(), 0u64, 0u64)
    } else {
        let mut q = BigInt::zero();
        let mut rem = BigInt::zero();
        let mut subtractions = 0u64;
        let mut iterations = 0u64;
        let bits = x.bit_length();
        if bits > 0 {
            for bit_index in (0..bits).rev() {
                let bit = bit_at(x, bit_index);
                rem = rem.shl(1);
                if bit {
                    rem = rem.add(&BigInt::one());
                }
                q = q.shl(1);
                if rem >= *p {
                    rem = rem.sub(p);
                    q = q.add(&BigInt::one());
                    subtractions += 1;
                }
                if !(rem >= bi(0) && rem < *p) {
                    return Err(ref_js(
                        "InvariantMismatch",
                        obj(vec![("field", J::str("binary_division_remainder"))]),
                    ));
                }
                iterations += 1;
            }
        }
        (q, rem, iterations, subtractions)
    };
    if *x != q.mul(p).add(&rem) {
        return Err(ref_js(
            "IdentityMismatch",
            obj(vec![("field", J::str("binary_division_identity"))]),
        ));
    }
    let bound = x.bit_length();
    if iterations > bound {
        return Err(ref_js(
            "BoundMismatch",
            obj(vec![("field", J::str("iterations"))]),
        ));
    }
    let checks = obj(vec![
        ("x_eq_qp_plus_r", J::Bool(*x == q.mul(p).add(&rem))),
        ("remainder_in_range", J::Bool(rem >= bi(0) && rem < *p)),
        ("iterations_le_bit_length", J::Bool(iterations <= bound)),
        ("positional_invariant_each_bit", J::Bool(true)),
    ]);
    Ok(obj(vec![
        ("kind", J::str("generic_binary_reduction")),
        ("identity", obj(vec![("p", s_big(p))])),
        ("input", obj(vec![("x", s_big(x))])),
        (
            "bound",
            obj(vec![
                ("method", J::str("binary_long_division")),
                ("fixed_iteration_bound", J::Int(bound as i64)),
                ("iterations", J::Int(iterations as i64)),
                ("subtractions", J::Int(subtractions as i64)),
                (
                    "invariant",
                    J::str("prefix = q_so_far*p + rem, 0 <= rem < p"),
                ),
            ]),
        ),
        (
            "reduction",
            obj(vec![("quotient", s_big(&q)), ("remainder", s_big(&rem))]),
        ),
        ("checks", checks),
    ]))
}

pub fn identify_modulus(p: &BigInt, base: &BigInt, radix_bits: u64) -> R<J> {
    if p.is_zero() {
        return Err(ref_none("ZeroModulus"));
    }
    let mut classes: Vec<(String, J)> = Vec::new();
    let pseudo = match pseudo_mersenne_candidate(p) {
        Ok(value) => value,
        Err(exc) => obj(vec![
            ("supported", J::Bool(false)),
            ("refusal", exc.as_json()),
        ]),
    };
    classes.push(("pseudo_mersenne".to_string(), pseudo));
    let solinas = match solinas_candidate(p, SOLINAS_MAX_TERMS) {
        Ok(value) => value,
        Err(exc) => obj(vec![
            ("supported", J::Bool(false)),
            ("refusal", exc.as_json()),
        ]),
    };
    classes.push(("solinas".to_string(), solinas));
    let barrett = match derive_barrett(p, base, None) {
        Ok(params) => obj(vec![
            ("supported", J::Bool(true)),
            ("base", J::big(base)),
            ("n", J::Int(params.n as i64)),
            ("mu", s_big(&params.mu)),
            ("rem_mu", s_big(&params.rem_mu)),
        ]),
        Err(exc) => obj(vec![
            ("supported", J::Bool(false)),
            ("refusal", exc.as_json()),
        ]),
    };
    classes.push(("barrett".to_string(), barrett));
    let montgomery = match derive_montgomery(p, radix_bits) {
        Ok(ident) => obj(vec![
            ("supported", J::Bool(true)),
            ("radix_bits", J::Int(radix_bits as i64)),
            ("R", s_big(&ident.r)),
            ("p_prime", s_big(&ident.p_prime)),
            ("k", s_big(&ident.k)),
        ]),
        Err(exc) => obj(vec![
            ("supported", J::Bool(false)),
            ("refusal", exc.as_json()),
        ]),
    };
    classes.push(("montgomery".to_string(), montgomery));
    classes.push((
        "generic".to_string(),
        obj(vec![("supported", J::Bool(true)), ("p", s_big(p))]),
    ));
    let checks = obj(vec![
        ("classification_from_value_only", J::Bool(true)),
        ("generic_always_applicable", J::Bool(true)),
    ]);
    Ok(obj(vec![
        ("kind", J::str("modulus_identification")),
        (
            "identity",
            obj(vec![
                ("p", s_big(p)),
                ("base", J::big(base)),
                ("radix_bits", J::Int(radix_bits as i64)),
            ]),
        ),
        ("classes", J::Obj(classes)),
        ("checks", checks),
    ]))
}

type Matrix2 = [[BigInt; 2]; 2];

fn mat_mul_2x2(a: &Matrix2, b: &Matrix2) -> Matrix2 {
    [
        [
            a[0][0].mul(&b[0][0]).add(&a[0][1].mul(&b[1][0])),
            a[0][0].mul(&b[0][1]).add(&a[0][1].mul(&b[1][1])),
        ],
        [
            a[1][0].mul(&b[0][0]).add(&a[1][1].mul(&b[1][0])),
            a[1][0].mul(&b[0][1]).add(&a[1][1].mul(&b[1][1])),
        ],
    ]
}

fn euclid_bezout_cert(a: &BigInt, p: &BigInt, mode: &str) -> R<J> {
    if p.is_zero() {
        return Err(ref_none("ZeroModulus"));
    }
    if mode == "inverse" {
        if *p < bi(2) {
            return Err(ref_js("ModulusTooSmall", obj(vec![("p", s_big(p))])));
        }
        if a.is_zero() {
            return Err(ref_js("ZeroInput", obj(vec![("p", s_big(p))])));
        }
        if *a >= *p {
            return Err(ref_js(
                "InputOutOfRange",
                obj(vec![("a", s_big(a)), ("p", s_big(p))]),
            ));
        }
    }
    let mut r0 = p.clone();
    let mut r1 = a.clone();
    let mut cp0 = BigInt::one();
    let mut ca0 = BigInt::zero();
    let mut cp1 = BigInt::zero();
    let mut ca1 = BigInt::one();
    let mut steps: Vec<J> = Vec::new();
    let mut total_matrix: Matrix2 = [
        [BigInt::one(), BigInt::zero()],
        [BigInt::zero(), BigInt::one()],
    ];
    while !r1.is_zero() {
        if steps.len() > (MAX_BITS as usize) * 2 {
            return Err(ref_js(
                "RankingViolation",
                obj(vec![("field", J::str("euclid_step_cap"))]),
            ));
        }
        let q = r0.floor_div(&r1);
        let r2 = r0.sub(&q.mul(&r1));
        if !(r2 >= bi(0) && r2 < r1) {
            return Err(ref_js(
                "RankingViolation",
                obj(vec![("field", J::str("r2_lt_r1"))]),
            ));
        }
        if cp0.mul(p).add(&ca0.mul(a)) != r0 || cp1.mul(p).add(&ca1.mul(a)) != r1 {
            return Err(ref_js(
                "InvariantMismatch",
                obj(vec![("field", J::str("bezout_before"))]),
            ));
        }
        let cp2 = cp0.sub(&q.mul(&cp1));
        let ca2 = ca0.sub(&q.mul(&ca1));
        if cp2.mul(p).add(&ca2.mul(a)) != r2 {
            return Err(ref_js(
                "InvariantMismatch",
                obj(vec![("field", J::str("bezout_after"))]),
            ));
        }
        let step_matrix: Matrix2 = [[BigInt::zero(), BigInt::one()], [BigInt::one(), q.neg()]];
        total_matrix = mat_mul_2x2(&step_matrix, &total_matrix);
        steps.push(obj(vec![
            ("i", J::Int(steps.len() as i64 + 1)),
            ("q", s_big(&q)),
            ("r0", s_big(&r0)),
            ("r1", s_big(&r1)),
            ("r2", s_big(&r2)),
            ("cp0", s_big(&cp0)),
            ("ca0", s_big(&ca0)),
            ("cp1", s_big(&cp1)),
            ("ca1", s_big(&ca1)),
        ]));
        r0 = r1;
        r1 = r2;
        cp0 = cp1;
        ca0 = ca1;
        cp1 = cp2;
        ca1 = ca2;
    }
    let g = r0;
    if !r1.is_zero() {
        return Err(ref_js(
            "InvariantMismatch",
            obj(vec![("field", J::str("final_zero_remainder"))]),
        ));
    }
    if g <= bi(0) {
        return Err(ref_js(
            "InvariantMismatch",
            obj(vec![("field", J::str("positive_gcd"))]),
        ));
    }
    if !a.floor_mod(&g).is_zero() || !p.floor_mod(&g).is_zero() {
        return Err(ref_js(
            "IdentityMismatch",
            obj(vec![("field", J::str("gcd_divides_inputs"))]),
        ));
    }
    if cp0.mul(p).add(&ca0.mul(a)) != g {
        return Err(ref_js(
            "InvariantMismatch",
            obj(vec![("field", J::str("final_bezout"))]),
        ));
    }
    if total_matrix[0][0] != cp0
        || total_matrix[0][1] != ca0
        || total_matrix[1][0] != cp1
        || total_matrix[1][1] != ca1
    {
        return Err(ref_js(
            "InvariantMismatch",
            obj(vec![("field", J::str("matrix_rows_match_coefficients"))]),
        ));
    }
    let det = total_matrix[0][0]
        .mul(&total_matrix[1][1])
        .sub(&total_matrix[0][1].mul(&total_matrix[1][0]));
    let parity = if steps.len() % 2 == 0 { bi(1) } else { bi(-1) };
    if !(det == bi(1) || det == bi(-1)) || det != parity {
        return Err(ref_js(
            "InvariantMismatch",
            obj(vec![("field", J::str("matrix_determinant"))]),
        ));
    }
    let bound = fibonacci_bound(p)?;
    let max_steps = bound.get("max_steps").and_then(J::as_i64).unwrap();
    if steps.len() as i64 > max_steps {
        return Err(ref_js(
            "BoundMismatch",
            obj(vec![
                ("field", J::str("euclid_steps")),
                ("actual", J::Int(steps.len() as i64)),
                ("bound", J::Int(max_steps)),
            ]),
        ));
    }
    let mut result_members = vec![
        ("gcd", s_big(&g)),
        ("bezout_cp", s_big(&cp0)),
        ("bezout_ca", s_big(&ca0)),
        ("r1_zero", J::Bool(r1.is_zero())),
        ("g_divides_a", J::Bool(a.floor_mod(&g).is_zero())),
        ("g_divides_p", J::Bool(p.floor_mod(&g).is_zero())),
    ];
    if mode == "inverse" {
        if g != BigInt::one() {
            return Err(ref_js(
                "NotInvertible",
                obj(vec![
                    ("method", J::str("extended_euclid")),
                    ("p", s_big(p)),
                    ("a", s_big(a)),
                    ("gcd", s_big(&g)),
                    ("bezout_cp", s_big(&cp0)),
                    ("bezout_ca", s_big(&ca0)),
                    ("identity_ok", J::Bool(cp0.mul(p).add(&ca0.mul(a)) == g)),
                    ("g_divides_a", J::Bool(a.floor_mod(&g).is_zero())),
                    ("g_divides_p", J::Bool(p.floor_mod(&g).is_zero())),
                ]),
            ));
        }
        let u = ca0.floor_mod(p);
        if !BigInt::one().sub(&u.mul(a)).floor_mod(p).is_zero() {
            return Err(ref_js(
                "InvariantMismatch",
                obj(vec![("field", J::str("normalised_bezout_divisibility"))]),
            ));
        }
        let v = BigInt::one().sub(&u.mul(a)).floor_div(p);
        if u.mul(a).add(&v.mul(p)) != BigInt::one() || !(u >= bi(0) && u < *p) {
            return Err(ref_js(
                "InvariantMismatch",
                obj(vec![("field", J::str("normalised_bezout"))]),
            ));
        }
        result_members.push((
            "inverse",
            obj(vec![
                ("u", s_big(&u)),
                ("v", s_big(&v)),
                ("u_in_range", J::Bool(u >= bi(0) && u < *p)),
                (
                    "a_u_plus_v_p_eq_one",
                    J::Bool(u.mul(a).add(&v.mul(p)) == BigInt::one()),
                ),
            ]),
        ));
    }
    let r1_decreases = steps.iter().all(|step| {
        let r2 = BigInt::from_decimal(step.get("r2").and_then(J::as_str).unwrap()).unwrap();
        let r1v = BigInt::from_decimal(step.get("r1").and_then(J::as_str).unwrap()).unwrap();
        r2 < r1v && r2 >= bi(0)
    });
    let mut checks_members = vec![
        (
            "g_divides_a_and_p",
            J::Bool(a.floor_mod(&g).is_zero() && p.floor_mod(&g).is_zero()),
        ),
        ("bezout_identity", J::Bool(cp0.mul(p).add(&ca0.mul(a)) == g)),
        (
            "matrix_maps_p_a_to_g_zero",
            J::Bool(
                total_matrix[0][0].mul(p).add(&total_matrix[0][1].mul(a)) == g
                    && total_matrix[1][0]
                        .mul(p)
                        .add(&total_matrix[1][1].mul(a))
                        .is_zero(),
            ),
        ),
        ("matrix_unimodular", J::Bool(det == bi(1) || det == bi(-1))),
        ("matrix_det_matches_step_parity", J::Bool(det == parity)),
        ("r1_strictly_decreases_each_step", J::Bool(r1_decreases)),
        (
            "steps_within_fibonacci_bound",
            J::Bool(steps.len() as i64 <= max_steps),
        ),
        ("final_r1_zero", J::Bool(r1.is_zero())),
    ];
    if mode == "inverse" {
        let inv = result_members
            .iter()
            .find(|(k, _)| *k == "inverse")
            .unwrap()
            .1
            .clone();
        let u = parse_uint_str(inv.get("u").unwrap(), "result.inverse.u")?;
        let v = parse_int_str(inv.get("v").unwrap(), "result.inverse.v")?;
        checks_members.push((
            "inverse_identity",
            J::Bool(u.mul(a).add(&v.mul(p)) == BigInt::one()),
        ));
        checks_members.push((
            "inverse_modular_check",
            J::Bool(a.mul(&u).sub(&BigInt::one()).floor_mod(p).is_zero()),
        ));
        checks_members.push(("inverse_in_range", J::Bool(u >= bi(0) && u < *p)));
    }
    Ok(obj(vec![
        ("kind", J::str("extended_euclid")),
        ("mode", J::str(mode)),
        (
            "identity",
            obj(vec![
                ("p", s_big(p)),
                ("a", s_big(a)),
                ("invariant", J::str("r_i = cp_i*p + ca_i*a")),
            ]),
        ),
        ("steps", J::Arr(steps.clone())),
        ("step_count", J::Int(steps.len() as i64)),
        (
            "ranking",
            obj(vec![
                ("function", J::str("r1")),
                ("strictly_decreases", J::Bool(true)),
                ("final_r1", s_big(&r1)),
            ]),
        ),
        ("bound", bound),
        (
            "result",
            J::Obj(
                result_members
                    .into_iter()
                    .map(|(k, v)| (k.to_string(), v))
                    .collect(),
            ),
        ),
        (
            "matrix_summary",
            obj(vec![
                (
                    "M",
                    J::Arr(vec![
                        J::Arr(vec![s_big(&total_matrix[0][0]), s_big(&total_matrix[0][1])]),
                        J::Arr(vec![s_big(&total_matrix[1][0]), s_big(&total_matrix[1][1])]),
                    ]),
                ),
                ("M_times_p_a", J::Arr(vec![s_big(&g), J::str("0")])),
                ("determinant", s_big(&det)),
            ]),
        ),
        (
            "checks",
            J::Obj(
                checks_members
                    .into_iter()
                    .map(|(k, v)| (k.to_string(), v))
                    .collect(),
            ),
        ),
    ]))
}

pub fn invert_extended(a: &BigInt, p: &BigInt) -> R<J> {
    euclid_bezout_cert(a, p, "inverse")
}

pub fn bezout_extended(a: &BigInt, p: &BigInt) -> R<J> {
    euclid_bezout_cert(a, p, "bezout")
}

pub fn invert_binary(a: &BigInt, p: &BigInt) -> R<J> {
    if p.is_zero() {
        return Err(ref_none("ZeroModulus"));
    }
    if *p < bi(3) {
        return Err(ref_js("ModulusTooSmall", obj(vec![("p", s_big(p))])));
    }
    if p.is_even() {
        return Err(ref_js("EvenModulusUnsupported", obj(vec![("p", s_big(p))])));
    }
    if a.is_zero() {
        return Err(ref_js("ZeroInput", obj(vec![("p", s_big(p))])));
    }
    if *a >= *p {
        return Err(ref_js(
            "InputOutOfRange",
            obj(vec![("a", s_big(a)), ("p", s_big(p))]),
        ));
    }
    let mut u = a.clone();
    let mut xu = BigInt::one();
    let mut yu = BigInt::zero();
    let mut v = p.clone();
    let mut xv = BigInt::zero();
    let mut yv = BigInt::one();
    if xu.mul(a).add(&yu.mul(p)) != u || xv.mul(a).add(&yv.mul(p)) != v {
        return Err(ref_js(
            "InvariantMismatch",
            obj(vec![("field", J::str("initial"))]),
        ));
    }
    let initial_potential = u.add(&v);
    let mut steps: Vec<J> = Vec::new();
    let potential_guard = a.add(p);
    while !(u == BigInt::one() || v == BigInt::one()) {
        if bi(steps.len() as i64) > potential_guard {
            return Err(ref_js(
                "RankingViolation",
                obj(vec![("field", J::str("binary_step_cap"))]),
            ));
        }
        if u == v {
            let g = u.clone();
            if xu.mul(a).add(&yu.mul(p)) != g || xv.mul(a).add(&yv.mul(p)) != g {
                return Err(ref_js(
                    "InvariantMismatch",
                    obj(vec![("field", J::str("equal_gcd_witness"))]),
                ));
            }
            return Err(ref_js(
                "NotInvertible",
                obj(vec![
                    ("method", J::str("binary_gcd")),
                    ("p", s_big(p)),
                    ("a", s_big(a)),
                    ("gcd", s_big(&g)),
                    ("bezout_x", s_big(&xu)),
                    ("bezout_y", s_big(&yu)),
                    ("identity_ok", J::Bool(xu.mul(a).add(&yu.mul(p)) == g)),
                    ("g_divides_a", J::Bool(a.floor_mod(&g).is_zero())),
                    ("g_divides_p", J::Bool(p.floor_mod(&g).is_zero())),
                    ("step_count", J::Int(steps.len() as i64)),
                ]),
            ));
        }
        let branch: &str;
        let parity_k: Option<i64>;
        let (u2, xu2, yu2, v2, xv2, yv2): (BigInt, BigInt, BigInt, BigInt, BigInt, BigInt);
        if u.is_even() {
            branch = "halve_u";
            parity_k = Some(if xu.bit_and_one() { 1 } else { 0 });
            let pk = bi(parity_k.unwrap());
            if !xu.add(&pk.mul(p)).is_even() || !yu.sub(&pk.mul(a)).is_even() {
                return Err(ref_js(
                    "InvariantMismatch",
                    obj(vec![("field", J::str("halve_u_parity"))]),
                ));
            }
            u2 = u.shr_floor(1);
            xu2 = xu.add(&pk.mul(p)).shr_floor(1);
            yu2 = yu.sub(&pk.mul(a)).shr_floor(1);
            v2 = v.clone();
            xv2 = xv.clone();
            yv2 = yv.clone();
        } else if v.is_even() {
            branch = "halve_v";
            parity_k = Some(if xv.bit_and_one() { 1 } else { 0 });
            let pk = bi(parity_k.unwrap());
            if !xv.add(&pk.mul(p)).is_even() || !yv.sub(&pk.mul(a)).is_even() {
                return Err(ref_js(
                    "InvariantMismatch",
                    obj(vec![("field", J::str("halve_v_parity"))]),
                ));
            }
            v2 = v.shr_floor(1);
            xv2 = xv.add(&pk.mul(p)).shr_floor(1);
            yv2 = yv.sub(&pk.mul(a)).shr_floor(1);
            u2 = u.clone();
            xu2 = xu.clone();
            yu2 = yu.clone();
        } else if u > v {
            branch = "subtract_u";
            parity_k = None;
            u2 = u.sub(&v);
            xu2 = xu.sub(&xv);
            yu2 = yu.sub(&yv);
            v2 = v.clone();
            xv2 = xv.clone();
            yv2 = yv.clone();
        } else {
            branch = "subtract_v";
            parity_k = None;
            v2 = v.sub(&u);
            xv2 = xv.sub(&xu);
            yv2 = yv.sub(&yu);
            u2 = u.clone();
            xu2 = xu.clone();
            yu2 = yu.clone();
        }
        if xu2.mul(a).add(&yu2.mul(p)) != u2 || xv2.mul(a).add(&yv2.mul(p)) != v2 {
            return Err(ref_js(
                "InvariantMismatch",
                obj(vec![("field", J::str("transition"))]),
            ));
        }
        if !(u2 > bi(0) && v2 > bi(0)) {
            return Err(ref_js(
                "InvariantMismatch",
                obj(vec![("field", J::str("positivity"))]),
            ));
        }
        let pot_before = u.add(&v);
        let pot_after = u2.add(&v2);
        if pot_after >= pot_before {
            return Err(ref_js(
                "RankingViolation",
                obj(vec![("field", J::str("potential_decrease"))]),
            ));
        }
        steps.push(obj(vec![
            ("i", J::Int(steps.len() as i64 + 1)),
            ("branch", J::str(branch)),
            (
                "parity_k",
                match parity_k {
                    Some(value) => J::Int(value),
                    None => J::Null,
                },
            ),
            ("u_before", s_big(&u)),
            ("v_before", s_big(&v)),
            ("xu_before", s_big(&xu)),
            ("yu_before", s_big(&yu)),
            ("xv_before", s_big(&xv)),
            ("yv_before", s_big(&yv)),
            ("u_after", s_big(&u2)),
            ("v_after", s_big(&v2)),
            ("xu_after", s_big(&xu2)),
            ("yu_after", s_big(&yu2)),
            ("xv_after", s_big(&xv2)),
            ("yv_after", s_big(&yv2)),
            ("potential_before", J::big(&pot_before)),
            ("potential_after", J::big(&pot_after)),
        ]));
        u = u2;
        xu = xu2;
        yu = yu2;
        v = v2;
        xv = xv2;
        yv = yv2;
    }
    if (u == BigInt::one()) == (v == BigInt::one()) {
        return Err(ref_js(
            "InvariantMismatch",
            obj(vec![("field", J::str("terminal_row"))]),
        ));
    }
    let (row, bx, by) = if u == BigInt::one() {
        ("u", xu.clone(), yu.clone())
    } else {
        ("v", xv.clone(), yv.clone())
    };
    if bx.mul(a).add(&by.mul(p)) != BigInt::one() {
        return Err(ref_js(
            "InvariantMismatch",
            obj(vec![("field", J::str("binary_bezout"))]),
        ));
    }
    let inv = bx.floor_mod(p);
    if !BigInt::one().sub(&inv.mul(a)).floor_mod(p).is_zero() {
        return Err(ref_js(
            "InvariantMismatch",
            obj(vec![("field", J::str("binary_normalised_bezout"))]),
        ));
    }
    let v_norm = BigInt::one().sub(&inv.mul(a)).floor_div(p);
    if inv.mul(a).add(&v_norm.mul(p)) != BigInt::one() || !(inv >= bi(0) && inv < *p) {
        return Err(ref_js(
            "InvariantMismatch",
            obj(vec![("field", J::str("binary_inverse"))]),
        ));
    }
    let final_potential = u.add(&v);
    let bound_input = a.add(p).sub(&bi(2));
    let bound_uniform = p.mul(&bi(2)).sub(&bi(3));
    if bi(steps.len() as i64) > bound_input || bi(steps.len() as i64) > bound_uniform {
        return Err(ref_js(
            "BoundMismatch",
            obj(vec![
                ("field", J::str("binary_steps")),
                ("actual", J::Int(steps.len() as i64)),
                ("bound", J::big(&bound_input)),
            ]),
        ));
    }
    let potential_strict = steps.iter().all(|step| {
        let after = parse_claim_int(step.get("potential_after").unwrap(), "p").unwrap();
        let before = parse_claim_int(step.get("potential_before").unwrap(), "p").unwrap();
        after < before
    });
    let checks = obj(vec![
        (
            "bezout_identity",
            J::Bool(bx.mul(a).add(&by.mul(p)) == BigInt::one()),
        ),
        (
            "inverse_identity",
            J::Bool(inv.mul(a).add(&v_norm.mul(p)) == BigInt::one()),
        ),
        (
            "inverse_modular_check",
            J::Bool(a.mul(&inv).sub(&BigInt::one()).floor_mod(p).is_zero()),
        ),
        ("inverse_in_range", J::Bool(inv >= bi(0) && inv < *p)),
        ("potential_strictly_decreases", J::Bool(potential_strict)),
        (
            "ranking_implies_fixed_bound",
            J::Bool(bi(steps.len() as i64) <= initial_potential.sub(&final_potential)),
        ),
        (
            "steps_within_fixed_bound",
            J::Bool(bi(steps.len() as i64) <= bound_input),
        ),
        (
            "steps_within_uniform_bound",
            J::Bool(bi(steps.len() as i64) <= bound_uniform),
        ),
        ("transition_invariants", J::Bool(true)),
    ]);
    Ok(obj(vec![
        ("kind", J::str("binary_gcd")),
        ("mode", J::str("inverse")),
        (
            "identity",
            obj(vec![
                ("p", s_big(p)),
                ("a", s_big(a)),
                ("invariant", J::str("u = xu*a + yu*p; v = xv*a + yv*p")),
            ]),
        ),
        ("steps", J::Arr(steps.clone())),
        ("step_count", J::Int(steps.len() as i64)),
        (
            "ranking",
            obj(vec![
                ("function", J::str("u + v")),
                ("strictly_decreases", J::Bool(true)),
                ("initial_potential", J::big(&initial_potential)),
                ("final_potential", J::big(&final_potential)),
                ("fixed_iteration_bound", J::big(&bound_input)),
                ("uniform_bound_independent_of_a", J::big(&bound_uniform)),
                ("decrease_at_least_one_per_step", J::Bool(true)),
            ]),
        ),
        (
            "final_state",
            obj(vec![
                ("u", s_big(&u)),
                ("xu", s_big(&xu)),
                ("yu", s_big(&yu)),
                ("v", s_big(&v)),
                ("xv", s_big(&xv)),
                ("yv", s_big(&yv)),
                ("terminal_row", J::str(row)),
                ("bezout_x", s_big(&bx)),
                ("bezout_y", s_big(&by)),
            ]),
        ),
        (
            "result",
            obj(vec![
                ("gcd", J::str("1")),
                ("inverse_u", s_big(&inv)),
                ("inverse_v", s_big(&v_norm)),
                ("u_in_range", J::Bool(inv >= bi(0) && inv < *p)),
                (
                    "a_u_plus_v_p_eq_one",
                    J::Bool(inv.mul(a).add(&v_norm.mul(p)) == BigInt::one()),
                ),
            ]),
        ),
        ("checks", checks),
    ]))
}

// ---------- Request decoding and dispatch ----------

#[derive(Debug, Clone)]
pub struct Decoded {
    op: String,
    p: BigInt,
    x: Option<BigInt>,
    base: Option<BigInt>,
    n: Option<u64>,
    radix_bits: Option<u64>,
    width: Option<u64>,
    max_terms: Option<u64>,
}

fn op_specs(op: &str) -> Option<(&'static [&'static str], &'static [&'static str])> {
    match op {
        "identify_modulus" => Some((&["modulus", "base", "radix_bits"], &[])),
        "reduce_pseudo_mersenne" => Some((&["modulus", "input"], &["width"])),
        "reduce_solinas" => Some((&["modulus", "input"], &["width", "max_terms"])),
        "reduce_barrett" => Some((&["modulus", "input", "base"], &["n"])),
        "reduce_wide_barrett" => Some((&["modulus", "input", "base"], &["n"])),
        "reduce_montgomery" => Some((&["modulus", "input", "radix_bits"], &[])),
        "reduce_generic" => Some((&["modulus", "input"], &[])),
        "reduce_generic_binary" => Some((&["modulus", "input"], &[])),
        "invert_extended_euclid" => Some((&["modulus", "input"], &[])),
        "invert_binary_gcd" => Some((&["modulus", "input"], &[])),
        "bezout_extended" => Some((&["modulus", "input"], &[])),
        _ => None,
    }
}

pub fn decode_request(req: &J) -> R<Decoded> {
    if req.as_obj().is_none() {
        return Err(ref_js(
            "RequestMalformed",
            obj(vec![("reason", J::str("not_object"))]),
        ));
    }
    let Some(op_value) = req.get("op") else {
        return Err(ref_js(
            "MissingField",
            obj(vec![
                ("label", J::str("request")),
                ("fields", J::arr(vec![J::str("op")])),
            ]),
        ));
    };
    let Some(op) = op_value.as_str() else {
        return Err(ref_js(
            "UnsupportedOperation",
            obj(vec![("op", J::str(op_value.py_str()))]),
        ));
    };
    let Some((required, optional)) = op_specs(op) else {
        return Err(ref_js(
            "UnsupportedOperation",
            obj(vec![("op", J::str(op))]),
        ));
    };
    let mut all_required: Vec<&str> = required.to_vec();
    all_required.push("op");
    expect_keys(req, &all_required, optional, "request")?;
    let p = parse_uint(req.get("modulus").unwrap(), "modulus")?;
    if p.is_zero() {
        return Err(ref_none("ZeroModulus"));
    }
    let mut dec = Decoded {
        op: op.to_string(),
        p,
        x: None,
        base: None,
        n: None,
        radix_bits: None,
        width: None,
        max_terms: None,
    };
    if let Some(input) = req.get("input") {
        dec.x = Some(parse_uint(input, "input")?);
    }
    if let Some(base) = req.get("base") {
        dec.base = Some(parse_base(base, "base")?);
    }
    if let Some(n) = req.get("n") {
        dec.n = Some(parse_small_int(n, "n", 1, MAX_BITS)?);
    }
    if let Some(radix_bits) = req.get("radix_bits") {
        dec.radix_bits = Some(parse_small_int(radix_bits, "radix_bits", 1, MAX_BITS)?);
    }
    if let Some(width) = req.get("width") {
        dec.width = Some(parse_small_int(width, "width", 1, MAX_BITS)?);
    }
    if let Some(max_terms) = req.get("max_terms") {
        dec.max_terms = Some(parse_small_int(max_terms, "max_terms", 1, 64)?);
    }
    Ok(dec)
}

fn request_record(dec: &Decoded) -> J {
    let mut members = vec![
        ("op".to_string(), J::Str(dec.op.clone())),
        ("modulus".to_string(), s_big(&dec.p)),
    ];
    if let Some(x) = &dec.x {
        members.push(("input".to_string(), s_big(x)));
    }
    if let Some(base) = &dec.base {
        members.push(("base".to_string(), J::big(base)));
    }
    if let Some(n) = dec.n {
        members.push(("n".to_string(), J::Int(n as i64)));
    }
    if let Some(radix_bits) = dec.radix_bits {
        members.push(("radix_bits".to_string(), J::Int(radix_bits as i64)));
    }
    if let Some(width) = dec.width {
        members.push(("width".to_string(), J::Int(width as i64)));
    }
    if let Some(max_terms) = dec.max_terms {
        members.push(("max_terms".to_string(), J::Int(max_terms as i64)));
    }
    J::Obj(members)
}

fn execute_decoded(dec: &Decoded) -> R<J> {
    match dec.op.as_str() {
        "identify_modulus" => {
            identify_modulus(&dec.p, dec.base.as_ref().unwrap(), dec.radix_bits.unwrap())
        }
        "reduce_pseudo_mersenne" => {
            reduce_pseudo_mersenne(dec.x.as_ref().unwrap(), &dec.p, dec.width)
        }
        "reduce_solinas" => reduce_solinas(
            dec.x.as_ref().unwrap(),
            &dec.p,
            dec.width,
            dec.max_terms.unwrap_or(SOLINAS_MAX_TERMS),
        ),
        "reduce_barrett" => reduce_barrett(
            dec.x.as_ref().unwrap(),
            &dec.p,
            dec.base.as_ref().unwrap(),
            dec.n,
        ),
        "reduce_wide_barrett" => reduce_wide_barrett(
            dec.x.as_ref().unwrap(),
            &dec.p,
            dec.base.as_ref().unwrap(),
            dec.n,
        ),
        "reduce_montgomery" => {
            reduce_montgomery(dec.x.as_ref().unwrap(), &dec.p, dec.radix_bits.unwrap())
        }
        "reduce_generic" => reduce_generic(dec.x.as_ref().unwrap(), &dec.p),
        "reduce_generic_binary" => reduce_generic_binary(dec.x.as_ref().unwrap(), &dec.p),
        "invert_extended_euclid" => invert_extended(dec.x.as_ref().unwrap(), &dec.p),
        "invert_binary_gcd" => invert_binary(dec.x.as_ref().unwrap(), &dec.p),
        "bezout_extended" => bezout_extended(dec.x.as_ref().unwrap(), &dec.p),
        _ => Err(ref_js(
            "UnsupportedOperation",
            obj(vec![("op", J::str(&dec.op))]),
        )),
    }
}

pub fn execute_request(req: &J) -> R<J> {
    execute_decoded(&decode_request(req)?)
}

// ---------- Verification path ----------

fn cert_keys<'a>(cert: &'a J, kind: &str, required: &[&str], optional: &[&str]) -> R<&'a J> {
    if cert.as_obj().is_none() {
        return Err(ref_js(
            "CertificateMalformed",
            obj(vec![("reason", J::str("not_object"))]),
        ));
    }
    if cert.get("kind").and_then(J::as_str) != Some(kind) {
        return Err(ref_js(
            "CertificateMalformed",
            obj(vec![("field", J::str("kind")), ("expected", J::str(kind))]),
        ));
    }
    let mut all: Vec<&str> = required.to_vec();
    all.push("kind");
    expect_keys(cert, &all, optional, "certificate")
}

fn json_eq(a: &J, b: &J) -> bool {
    match (a, b) {
        (J::Null, J::Null) => true,
        (J::Bool(x), J::Bool(y)) => x == y,
        (J::Str(x), J::Str(y)) => x == y,
        (J::Int(x), J::Int(y)) => x == y,
        (J::UInt(x), J::UInt(y)) => x == y,
        (J::Int(x), J::UInt(y)) => *x >= 0 && *x as u64 == *y,
        (J::UInt(x), J::Int(y)) => *y >= 0 && *x == *y as u64,
        (J::BigInt(x), J::BigInt(y)) => x == y,
        (J::Float(x), J::Float(y)) => x == y,
        (J::Arr(x), J::Arr(y)) => {
            x.len() == y.len() && x.iter().zip(y.iter()).all(|(u, v)| json_eq(u, v))
        }
        (J::Obj(x), J::Obj(y)) => {
            x.len() == y.len()
                && x.iter().all(|(key, value)| {
                    y.iter()
                        .find(|(other_key, _)| other_key == key)
                        .map(|(_, other_value)| json_eq(value, other_value))
                        .unwrap_or(false)
                })
        }
        _ => false,
    }
}

fn verify_checks(cert: &J, computed: &J, field_prefix: &str) -> R<()> {
    let Some(claimed) = cert.get(field_prefix) else {
        return Err(ref_js(
            "CertificateMalformed",
            obj(vec![("field", J::str(field_prefix))]),
        ));
    };
    let Some(claimed_obj) = claimed.as_obj() else {
        return Err(ref_js(
            "CertificateMalformed",
            obj(vec![("field", J::str(field_prefix))]),
        ));
    };
    let Some(computed_obj) = computed.as_obj() else {
        return Err(ref_none("CertificateMalformed"));
    };
    let claimed_keys: Vec<&str> = claimed_obj.iter().map(|(k, _)| k.as_str()).collect();
    let computed_keys: Vec<&str> = computed_obj.iter().map(|(k, _)| k.as_str()).collect();
    if claimed_obj.len() != computed_obj.len()
        || computed_keys.iter().any(|k| !claimed_keys.contains(k))
    {
        return Err(ref_js(
            "CertificateMalformed",
            obj(vec![
                ("field", J::str(field_prefix)),
                ("reason", J::str("check_fields")),
            ]),
        ));
    }
    let mut keys: Vec<&str> = computed_keys.clone();
    keys.sort();
    for key in keys {
        let claimed_value = claimed.get(key).unwrap();
        let computed_value = computed.get(key).unwrap();
        if !json_eq(claimed_value, computed_value)
            || std::mem::discriminant(claimed_value) != std::mem::discriminant(computed_value)
        {
            return Err(ref_js(
                "IdentityMismatch",
                obj(vec![("field", J::str(format!("{field_prefix}.{key}")))]),
            ));
        }
    }
    Ok(())
}

fn verify_pseudo_cert(dec: &Decoded, cert: &J) -> R<()> {
    let cert = cert_keys(
        cert,
        "pseudo_mersenne_reduction",
        &[
            "identity",
            "input",
            "bound",
            "folds",
            "fold_count",
            "final",
            "checks",
        ],
        &[],
    )?;
    let p = &dec.p;
    let x = dec.x.as_ref().unwrap();
    let ident = expect_keys(
        cert.get("identity").unwrap(),
        &["p", "k", "d", "two_k"],
        &[],
        "identity",
    )?;
    let k = parse_small_int(ident.get("k").unwrap(), "identity.k", 1, MAX_BITS)?.max(1);
    let d = parse_uint_str(ident.get("d").unwrap(), "identity.d")?;
    let two_k = parse_uint_str(ident.get("two_k").unwrap(), "identity.two_k")?;
    check(
        parse_uint_str(ident.get("p").unwrap(), "identity.p")? == *p,
        "IdentityMismatch",
        "identity.p",
        None,
    )?;
    check(
        two_k == BigInt::one().shl(k),
        "IdentityMismatch",
        "identity.two_k",
        None,
    )?;
    check(
        *p == two_k.sub(&d),
        "IdentityMismatch",
        "identity.p_eq_2k_minus_d",
        None,
    )?;
    check(
        d > bi(0) && d < *p && !is_power_of_two(p),
        "IdentityMismatch",
        "identity.offset",
        None,
    )?;
    check(
        d.bit_length() <= (k / 2).max(1),
        "IdentityMismatch",
        "identity.offset_limit",
        None,
    )?;
    check(
        k == p.bit_length(),
        "IdentityMismatch",
        "identity.k_bit_length",
        None,
    )?;
    let inp = expect_keys(
        cert.get("input").unwrap(),
        &["x", "width", "width_source"],
        &[],
        "input",
    )?;
    check(
        parse_uint_str(inp.get("x").unwrap(), "input.x")? == *x,
        "IdentityMismatch",
        "input.x",
        None,
    )?;
    let (eff_width, width_source) = effective_width(x, dec.width)?;
    check(
        parse_small_int(inp.get("width").unwrap(), "input.width", 1, MAX_BITS)? == eff_width,
        "IdentityMismatch",
        "input.width",
        None,
    )?;
    check(
        inp.get("width_source").and_then(J::as_str) == Some(width_source),
        "IdentityMismatch",
        "input.width_source",
        None,
    )?;
    let limit = BigInt::one().shl(k);
    let folds_claimed = cert.get("folds").unwrap().as_arr().ok_or_else(|| {
        ref_js(
            "CertificateMalformed",
            obj(vec![("field", J::str("folds"))]),
        )
    })?;
    let mut cur = x.clone();
    let mut his: Vec<BigInt> = Vec::new();
    for (index, fold) in folds_claimed.iter().enumerate() {
        let fold = expect_keys(
            fold,
            &["i", "hi", "lo", "folded"],
            &[],
            &format!("folds[{index}]"),
        )?;
        let hi = parse_uint_str(fold.get("hi").unwrap(), &format!("folds[{index}].hi"))?;
        let lo = parse_uint_str(fold.get("lo").unwrap(), &format!("folds[{index}].lo"))?;
        let folded = parse_uint_str(
            fold.get("folded").unwrap(),
            &format!("folds[{index}].folded"),
        )?;
        check(
            parse_claim_int(fold.get("i").unwrap(), &format!("folds[{index}].i"))?
                == bi(index as i64 + 1),
            "CertificateMalformed",
            &format!("folds[{index}].i"),
            None,
        )?;
        check(
            cur >= limit,
            "IdentityMismatch",
            &format!("folds[{index}].when_high_nonzero"),
            None,
        )?;
        let (exp_hi, exp_lo) = cur.div_rem_floor(&limit);
        check(
            hi == exp_hi && lo == exp_lo,
            "IdentityMismatch",
            &format!("folds[{index}].split"),
            None,
        )?;
        let exp_folded = lo.add(&hi.mul(&d));
        check(
            folded == exp_folded,
            "IdentityMismatch",
            &format!("folds[{index}].folded"),
            None,
        )?;
        check(
            cur == hi.mul(p).add(&folded),
            "IdentityMismatch",
            &format!("folds[{index}].identity"),
            None,
        )?;
        check(
            folded < cur,
            "IdentityMismatch",
            &format!("folds[{index}].decreasing"),
            None,
        )?;
        his.push(hi);
        cur = folded;
    }
    check(
        cur < limit,
        "IdentityMismatch",
        "folds.terminal_below_2k",
        None,
    )?;
    check(
        parse_claim_int(cert.get("fold_count").unwrap(), "fold_count")?
            == bi(folds_claimed.len() as i64),
        "CertificateMalformed",
        "fold_count",
        None,
    )?;
    let final_obj = expect_keys(
        cert.get("final").unwrap(),
        &[
            "pre_conditional",
            "conditional_subtractions",
            "remainder",
            "quotient",
        ],
        &[],
        "final",
    )?;
    let cond_j = final_obj.get("conditional_subtractions").unwrap();
    let cond = match cond_j {
        J::Int(v) if *v >= 0 => *v,
        _ => {
            return Err(ref_js(
                "CertificateMalformed",
                obj(vec![("field", J::str("final.conditional_subtractions"))]),
            ));
        }
    };
    check(
        parse_uint_str(
            final_obj.get("pre_conditional").unwrap(),
            "final.pre_conditional",
        )? == cur,
        "IdentityMismatch",
        "final.pre_conditional",
        None,
    )?;
    let exp_cond = if cur >= *p { 1i64 } else { 0 };
    check(
        cond == exp_cond,
        "IdentityMismatch",
        "final.conditional_subtractions",
        None,
    )?;
    let rem = parse_uint_str(final_obj.get("remainder").unwrap(), "final.remainder")?;
    check(
        rem >= bi(0) && rem < *p,
        "IdentityMismatch",
        "final.remainder_range",
        None,
    )?;
    check(
        rem == cur.sub(&bi(cond).mul(p)),
        "IdentityMismatch",
        "final.remainder",
        None,
    )?;
    let mut q_total = bi(cond);
    for hi in &his {
        q_total = q_total.add(hi);
    }
    check(
        parse_uint_str(final_obj.get("quotient").unwrap(), "final.quotient")? == q_total,
        "IdentityMismatch",
        "final.quotient",
        None,
    )?;
    check(
        *x == q_total.mul(p).add(&rem),
        "IdentityMismatch",
        "final.telescoped_identity",
        None,
    )?;
    let bound = expect_keys(
        cert.get("bound").unwrap(),
        &[
            "method",
            "input_width",
            "fold_bound",
            "bound_after_folds",
            "max_conditional_subtractions",
        ],
        &[],
        "bound",
    )?;
    check(
        bound.get("method").and_then(J::as_str) == Some("fold_contraction"),
        "CertificateMalformed",
        "bound.method",
        None,
    )?;
    check(
        parse_claim_int(bound.get("input_width").unwrap(), "bound.input_width")?
            == bi(eff_width as i64),
        "IdentityMismatch",
        "bound.input_width",
        None,
    )?;
    let (fold_bound, bound_after) = fold_bound(eff_width, k, p, &d)?;
    check(
        parse_claim_int(bound.get("fold_bound").unwrap(), "bound.fold_bound")?
            == bi(fold_bound as i64),
        "BoundMismatch",
        "bound.fold_bound",
        None,
    )?;
    check(
        parse_uint_str(
            bound.get("bound_after_folds").unwrap(),
            "bound.bound_after_folds",
        )? == bound_after,
        "BoundMismatch",
        "bound.bound_after_folds",
        None,
    )?;
    check(
        parse_claim_int(
            bound.get("max_conditional_subtractions").unwrap(),
            "bound.max_cond",
        )? == bi(1),
        "BoundMismatch",
        "bound.max_cond",
        None,
    )?;
    check(
        (folds_claimed.len() as u64) <= fold_bound,
        "BoundMismatch",
        "bound.actual_folds",
        None,
    )?;
    let computed = obj(vec![
        ("identity_p_eq_2k_minus_d", J::Bool(*p == limit.sub(&d))),
        ("offset_nonnegative_below_p", J::Bool(d > bi(0) && d < *p)),
        ("each_fold_identity", J::Bool(true)),
        ("final_below_2k", J::Bool(cur < limit)),
        ("cond_subtractions_le_one", J::Bool(cond <= 1)),
        (
            "telescoped_identity",
            J::Bool(*x == q_total.mul(p).add(&rem)),
        ),
        ("remainder_in_range", J::Bool(rem >= bi(0) && rem < *p)),
        (
            "fold_count_within_derived_bound",
            J::Bool((folds_claimed.len() as u64) <= fold_bound),
        ),
    ]);
    verify_checks(cert, &computed, "checks")
}

fn verify_solinas_cert(dec: &Decoded, cert: &J) -> R<()> {
    let cert = cert_keys(
        cert,
        "solinas_reduction",
        &[
            "identity",
            "input",
            "bound",
            "folds",
            "fold_count",
            "final",
            "checks",
        ],
        &[],
    )?;
    let p = &dec.p;
    let x = dec.x.as_ref().unwrap();
    let max_terms = dec.max_terms.unwrap_or(SOLINAS_MAX_TERMS);
    let ident = expect_keys(
        cert.get("identity").unwrap(),
        &[
            "p",
            "k",
            "C",
            "terms",
            "sparsity",
            "max_terms",
            "sum_verified",
            "non_adjacent",
        ],
        &[],
        "identity",
    )?;
    let k = parse_small_int(ident.get("k").unwrap(), "identity.k", 1, MAX_BITS)?;
    let c = parse_uint_str(ident.get("C").unwrap(), "identity.C")?;
    check(
        parse_uint_str(ident.get("p").unwrap(), "identity.p")? == *p,
        "IdentityMismatch",
        "identity.p",
        None,
    )?;
    check(
        *p == BigInt::one().shl(k).sub(&c) && c > bi(0) && c < *p,
        "IdentityMismatch",
        "identity.p_eq_2k_minus_C",
        None,
    )?;
    check(k == p.bit_length(), "IdentityMismatch", "identity.k", None)?;
    let terms_claimed = ident.get("terms").unwrap().as_arr().ok_or_else(|| {
        ref_js(
            "CertificateMalformed",
            obj(vec![("field", J::str("identity.terms"))]),
        )
    })?;
    let mut terms: Vec<(i64, i64)> = Vec::new();
    for (idx, term) in terms_claimed.iter().enumerate() {
        let term = expect_keys(
            term,
            &["coefficient", "shift"],
            &[],
            &format!("identity.terms[{idx}]"),
        )?;
        let coeff = term.get("coefficient").unwrap();
        let shift = term.get("shift").unwrap();
        let coeff_v = match coeff {
            J::Int(v) if *v == -1 || *v == 1 => *v,
            _ => {
                return Err(ref_js(
                    "IdentityMismatch",
                    obj(vec![(
                        "field",
                        J::str(format!("identity.terms[{idx}].coefficient")),
                    )]),
                ));
            }
        };
        let shift_v = match shift {
            J::Int(v) if *v >= 0 && (*v as u64) < MAX_BITS => *v,
            _ => {
                return Err(ref_js(
                    "CertificateMalformed",
                    obj(vec![(
                        "field",
                        J::str(format!("identity.terms[{idx}].shift")),
                    )]),
                ));
            }
        };
        terms.push((coeff_v, shift_v));
    }
    let exp_terms = non_adjacent_form(&c)?;
    check(
        terms == exp_terms,
        "IdentityMismatch",
        "identity.terms_match_naf",
        None,
    )?;
    check(
        terms.windows(2).all(|pair| pair[1].1 - pair[0].1 >= 2),
        "IdentityMismatch",
        "identity.terms_non_adjacent",
        None,
    )?;
    let mut terms_sum = BigInt::zero();
    for &(coeff, shift) in &terms {
        terms_sum = terms_sum.add(&scale_signed(&BigInt::one().shl(shift as u64), coeff));
    }
    check(
        terms_sum == c,
        "IdentityMismatch",
        "identity.terms_sum",
        None,
    )?;
    check(
        parse_claim_int(ident.get("sparsity").unwrap(), "identity.sparsity")?
            == bi(terms.len() as i64),
        "IdentityMismatch",
        "identity.sparsity",
        None,
    )?;
    check(
        parse_claim_int(ident.get("max_terms").unwrap(), "identity.max_terms")?
            == bi(max_terms as i64),
        "IdentityMismatch",
        "identity.max_terms",
        None,
    )?;
    check(
        ident.get("sum_verified").and_then(J::as_bool) == Some(true)
            && ident.get("non_adjacent").and_then(J::as_bool) == Some(true),
        "IdentityMismatch",
        "identity.flags",
        None,
    )?;
    check(
        (terms.len() as u64) <= max_terms,
        "SolinasTooDense",
        "identity.sparsity_bound",
        None,
    )?;
    let inp = expect_keys(
        cert.get("input").unwrap(),
        &["x", "width", "width_source"],
        &[],
        "input",
    )?;
    check(
        parse_uint_str(inp.get("x").unwrap(), "input.x")? == *x,
        "IdentityMismatch",
        "input.x",
        None,
    )?;
    let (eff_width, width_source) = effective_width(x, dec.width)?;
    check(
        inp.get("width").and_then(J::as_i64) == Some(eff_width as i64),
        "IdentityMismatch",
        "input.width",
        None,
    )?;
    check(
        inp.get("width_source").and_then(J::as_str) == Some(width_source),
        "IdentityMismatch",
        "input.width_source",
        None,
    )?;
    let limit = BigInt::one().shl(k);
    let folds_claimed = cert.get("folds").unwrap().as_arr().ok_or_else(|| {
        ref_js(
            "CertificateMalformed",
            obj(vec![("field", J::str("folds"))]),
        )
    })?;
    let mut cur = x.clone();
    let mut his: Vec<BigInt> = Vec::new();
    for (idx, fold) in folds_claimed.iter().enumerate() {
        let fold = expect_keys(
            fold,
            &["i", "hi", "lo", "term_contributions", "folded"],
            &[],
            &format!("folds[{idx}]"),
        )?;
        let hi = parse_uint_str(fold.get("hi").unwrap(), &format!("folds[{idx}].hi"))?;
        let lo = parse_uint_str(fold.get("lo").unwrap(), &format!("folds[{idx}].lo"))?;
        let folded = parse_uint_str(fold.get("folded").unwrap(), &format!("folds[{idx}].folded"))?;
        check(
            parse_claim_int(fold.get("i").unwrap(), &format!("folds[{idx}].i"))?
                == bi(idx as i64 + 1),
            "CertificateMalformed",
            &format!("folds[{idx}].i"),
            None,
        )?;
        check(
            cur >= limit,
            "IdentityMismatch",
            &format!("folds[{idx}].when_high_nonzero"),
            None,
        )?;
        let (exp_hi, exp_lo) = cur.div_rem_floor(&limit);
        check(
            hi == exp_hi && lo == exp_lo,
            "IdentityMismatch",
            &format!("folds[{idx}].split"),
            None,
        )?;
        let contribs_claimed = fold
            .get("term_contributions")
            .unwrap()
            .as_arr()
            .ok_or_else(|| {
                ref_js(
                    "CertificateMalformed",
                    obj(vec![(
                        "field",
                        J::str(format!("folds[{idx}].term_contributions")),
                    )]),
                )
            })?;
        if contribs_claimed.len() != terms.len() {
            return Err(ref_js(
                "CertificateMalformed",
                obj(vec![(
                    "field",
                    J::str(format!("folds[{idx}].term_contributions")),
                )]),
            ));
        }
        let mut contribs: Vec<BigInt> = Vec::new();
        for v in contribs_claimed {
            contribs.push(parse_int_str(
                v,
                &format!("folds[{idx}].term_contributions"),
            )?);
        }
        let exp_contribs: Vec<BigInt> = terms
            .iter()
            .map(|&(coeff, shift)| scale_signed(&hi.shl(shift as u64), coeff))
            .collect();
        check(
            contribs == exp_contribs,
            "IdentityMismatch",
            &format!("folds[{idx}].term_contributions"),
            None,
        )?;
        let mut contrib_sum = BigInt::zero();
        for value in &contribs {
            contrib_sum = contrib_sum.add(value);
        }
        check(
            contrib_sum == hi.mul(&c),
            "IdentityMismatch",
            &format!("folds[{idx}].term_sum"),
            None,
        )?;
        let exp_folded = lo.add(&hi.mul(&c));
        check(
            folded == exp_folded && folded == lo.add(&contrib_sum),
            "IdentityMismatch",
            &format!("folds[{idx}].folded"),
            None,
        )?;
        check(
            cur == hi.mul(p).add(&folded),
            "IdentityMismatch",
            &format!("folds[{idx}].identity"),
            None,
        )?;
        check(
            folded < cur,
            "IdentityMismatch",
            &format!("folds[{idx}].decreasing"),
            None,
        )?;
        his.push(hi);
        cur = folded;
    }
    check(
        cur < limit,
        "IdentityMismatch",
        "folds.terminal_below_2k",
        None,
    )?;
    check(
        parse_claim_int(cert.get("fold_count").unwrap(), "fold_count")?
            == bi(folds_claimed.len() as i64),
        "CertificateMalformed",
        "fold_count",
        None,
    )?;
    let final_obj = expect_keys(
        cert.get("final").unwrap(),
        &[
            "pre_conditional",
            "conditional_subtractions",
            "remainder",
            "quotient",
        ],
        &[],
        "final",
    )?;
    let cond = match final_obj.get("conditional_subtractions").unwrap() {
        J::Int(v) if *v >= 0 => *v,
        _ => {
            return Err(ref_js(
                "CertificateMalformed",
                obj(vec![("field", J::str("final.conditional_subtractions"))]),
            ));
        }
    };
    check(
        parse_uint_str(
            final_obj.get("pre_conditional").unwrap(),
            "final.pre_conditional",
        )? == cur,
        "IdentityMismatch",
        "final.pre_conditional",
        None,
    )?;
    let exp_cond = if cur >= *p { 1 } else { 0 };
    check(
        cond == exp_cond,
        "IdentityMismatch",
        "final.conditional_subtractions",
        None,
    )?;
    let rem = parse_uint_str(final_obj.get("remainder").unwrap(), "final.remainder")?;
    check(
        rem >= bi(0) && rem < *p,
        "IdentityMismatch",
        "final.remainder_range",
        None,
    )?;
    check(
        rem == cur.sub(&bi(cond).mul(p)),
        "IdentityMismatch",
        "final.remainder",
        None,
    )?;
    let mut q_total = bi(cond);
    for hi in &his {
        q_total = q_total.add(hi);
    }
    check(
        parse_uint_str(final_obj.get("quotient").unwrap(), "final.quotient")? == q_total,
        "IdentityMismatch",
        "final.quotient",
        None,
    )?;
    check(
        *x == q_total.mul(p).add(&rem),
        "IdentityMismatch",
        "final.telescoped_identity",
        None,
    )?;
    let bound = expect_keys(
        cert.get("bound").unwrap(),
        &[
            "method",
            "input_width",
            "fold_bound",
            "bound_after_folds",
            "max_conditional_subtractions",
        ],
        &[],
        "bound",
    )?;
    check(
        bound.get("method").and_then(J::as_str) == Some("sparse_fold_contraction"),
        "CertificateMalformed",
        "bound.method",
        None,
    )?;
    check(
        parse_claim_int(bound.get("input_width").unwrap(), "bound.input_width")?
            == bi(eff_width as i64),
        "IdentityMismatch",
        "bound.input_width",
        None,
    )?;
    let (fold_bound, bound_after) = fold_bound(eff_width, k, p, &c)?;
    check(
        parse_claim_int(bound.get("fold_bound").unwrap(), "bound.fold_bound")?
            == bi(fold_bound as i64),
        "BoundMismatch",
        "bound.fold_bound",
        None,
    )?;
    check(
        parse_uint_str(
            bound.get("bound_after_folds").unwrap(),
            "bound.bound_after_folds",
        )? == bound_after,
        "BoundMismatch",
        "bound.bound_after_folds",
        None,
    )?;
    check(
        parse_claim_int(
            bound.get("max_conditional_subtractions").unwrap(),
            "bound.max_cond",
        )? == bi(1),
        "BoundMismatch",
        "bound.max_cond",
        None,
    )?;
    check(
        (folds_claimed.len() as u64) <= fold_bound,
        "BoundMismatch",
        "bound.actual_folds",
        None,
    )?;
    let computed = obj(vec![
        ("sparse_terms_sum_to_C", J::Bool(terms_sum == c)),
        ("terms_non_adjacent", J::Bool(true)),
        (
            "sparsity_within_bound",
            J::Bool((terms.len() as u64) <= max_terms),
        ),
        ("identity_p_eq_2k_minus_C", J::Bool(*p == limit.sub(&c))),
        ("each_fold_identity", J::Bool(true)),
        ("term_contributions_sum", J::Bool(true)),
        ("final_below_2k", J::Bool(cur < limit)),
        ("cond_subtractions_le_one", J::Bool(cond <= 1)),
        (
            "telescoped_identity",
            J::Bool(*x == q_total.mul(p).add(&rem)),
        ),
        ("remainder_in_range", J::Bool(rem >= bi(0) && rem < *p)),
        (
            "fold_count_within_derived_bound",
            J::Bool((folds_claimed.len() as u64) <= fold_bound),
        ),
    ]);
    verify_checks(cert, &computed, "checks")
}

fn verify_barrett_fields(
    cert: &J,
    expected_p: &BigInt,
    expected_base: &BigInt,
    expected_n: u64,
    expected_x: &BigInt,
) -> R<()> {
    let cert = cert_keys(
        cert,
        "barrett_reduction",
        &[
            "identity",
            "bound_derivation",
            "input",
            "approx",
            "reduction",
            "checks",
        ],
        &[],
    )?;
    let ident = expect_keys(
        cert.get("identity").unwrap(),
        &["p", "base", "n", "mu", "rem_mu"],
        &[],
        "identity",
    )?;
    check(
        parse_uint_str(ident.get("p").unwrap(), "identity.p")? == *expected_p,
        "IdentityMismatch",
        "identity.p",
        None,
    )?;
    check(
        parse_claim_int(ident.get("base").unwrap(), "identity.base")? == *expected_base,
        "IdentityMismatch",
        "identity.base",
        None,
    )?;
    check(
        parse_claim_int(ident.get("n").unwrap(), "identity.n")? == bi(expected_n as i64),
        "IdentityMismatch",
        "identity.n",
        None,
    )?;
    let params = derive_barrett(expected_p, expected_base, Some(expected_n))?;
    let mu = parse_uint_str(ident.get("mu").unwrap(), "identity.mu")?;
    let rem_mu = parse_uint_str(ident.get("rem_mu").unwrap(), "identity.rem_mu")?;
    check(mu == params.mu, "IdentityMismatch", "identity.mu", None)?;
    check(
        rem_mu == params.rem_mu,
        "IdentityMismatch",
        "identity.rem_mu",
        None,
    )?;
    let derivation = cert.get("bound_derivation").unwrap();
    let Some(derivation_obj) = derivation.as_obj() else {
        return Err(ref_js(
            "CertificateMalformed",
            obj(vec![("field", J::str("bound_derivation"))]),
        ));
    };
    let exp_der = params.derivation.as_obj().unwrap();
    let der_keys: Vec<&str> = derivation_obj.iter().map(|(k, _)| k.as_str()).collect();
    let exp_keys: Vec<&str> = exp_der.iter().map(|(k, _)| k.as_str()).collect();
    if derivation_obj.len() != exp_der.len() || exp_keys.iter().any(|k| !der_keys.contains(k)) {
        return Err(ref_js(
            "CertificateMalformed",
            obj(vec![("field", J::str("bound_derivation"))]),
        ));
    }
    let mut keys: Vec<&str> = exp_keys.clone();
    keys.sort();
    for key in keys {
        let exp_val = params.derivation.get(key).unwrap();
        if key == "error_lower_endpoint_0" || key == "error_lower_endpoint_xmax" {
            let got = parse_frac_str(
                derivation.get(key).unwrap(),
                &format!("bound_derivation.{key}"),
            )?;
            let exp = parse_frac_str(exp_val, &format!("expected.{key}"))?;
            check(
                got == exp,
                "IdentityMismatch",
                &format!("bound_derivation.{key}"),
                None,
            )?;
            check(
                !got.is_negative(),
                "BoundMismatch",
                &format!("bound_derivation.{key}"),
                None,
            )?;
        } else {
            match exp_val {
                J::Bool(flag) => check(
                    json_eq(derivation.get(key).unwrap(), &J::Bool(*flag)),
                    "BoundMismatch",
                    &format!("bound_derivation.{key}"),
                    None,
                )?,
                J::Int(value) => check(
                    parse_claim_int(
                        derivation.get(key).unwrap(),
                        &format!("bound_derivation.{key}"),
                    )? == bi(*value),
                    "BoundMismatch",
                    &format!("bound_derivation.{key}"),
                    None,
                )?,
                _ => check(
                    json_eq(derivation.get(key).unwrap(), exp_val),
                    "BoundMismatch",
                    &format!("bound_derivation.{key}"),
                    None,
                )?,
            }
        }
    }
    let inp = expect_keys(cert.get("input").unwrap(), &["x"], &[], "input")?;
    check(
        parse_uint_str(inp.get("x").unwrap(), "input.x")? == *expected_x,
        "IdentityMismatch",
        "input.x",
        None,
    )?;
    check(
        *expected_x >= bi(0) && *expected_x < params.b2n,
        "BarrettInputOutOfRange",
        "input.x",
        None,
    )?;
    let approx = expect_keys(
        cert.get("approx").unwrap(),
        &["x1", "x0", "q_hat", "true_quotient", "quotient_error"],
        &[],
        "approx",
    )?;
    let red = expect_keys(
        cert.get("reduction").unwrap(),
        &[
            "r0",
            "conditional_subtractions",
            "final_remainder",
            "quotient",
        ],
        &[],
        "reduction",
    )?;
    let x1 = parse_uint_str(approx.get("x1").unwrap(), "approx.x1")?;
    let x0 = parse_uint_str(approx.get("x0").unwrap(), "approx.x0")?;
    let q_hat = parse_uint_str(approx.get("q_hat").unwrap(), "approx.q_hat")?;
    let q = parse_uint_str(approx.get("true_quotient").unwrap(), "approx.true_quotient")?;
    let error = parse_claim_int(
        approx.get("quotient_error").unwrap(),
        "approx.quotient_error",
    )
    .map_err(|_| {
        ref_js(
            "CertificateMalformed",
            obj(vec![("field", J::str("approx.quotient_error"))]),
        )
    })?;
    let _ = error;
    let error = match approx.get("quotient_error").unwrap() {
        J::Int(v) => *v,
        _ => {
            return Err(ref_js(
                "CertificateMalformed",
                obj(vec![("field", J::str("approx.quotient_error"))]),
            ));
        }
    };
    let r0 = parse_uint_str(red.get("r0").unwrap(), "reduction.r0")?;
    let cond = match red.get("conditional_subtractions").unwrap() {
        J::Int(v) => *v,
        _ => {
            return Err(ref_js(
                "CertificateMalformed",
                obj(vec![(
                    "field",
                    J::str("reduction.conditional_subtractions"),
                )]),
            ));
        }
    };
    let rem = parse_uint_str(
        red.get("final_remainder").unwrap(),
        "reduction.final_remainder",
    )?;
    let q_red = parse_uint_str(red.get("quotient").unwrap(), "reduction.quotient")?;
    let (exp_x1, exp_x0) = expected_x.div_rem_floor(&params.bnm1);
    check(
        x1 == exp_x1 && x0 == exp_x0,
        "IdentityMismatch",
        "approx.split",
        None,
    )?;
    check(
        *expected_x == x1.mul(&params.bnm1).add(&x0),
        "IdentityMismatch",
        "approx.recombine",
        None,
    )?;
    check(
        x1 < params.bnp1,
        "IdentityMismatch",
        "approx.x1_below_b_n_plus_1",
        None,
    )?;
    check(
        q_hat == x1.mul(&mu).floor_div(&params.bnp1),
        "IdentityMismatch",
        "approx.q_hat",
        None,
    )?;
    let (exp_q, _) = expected_x.div_rem_floor(expected_p);
    check(q == exp_q, "IdentityMismatch", "approx.true_quotient", None)?;
    check(
        error == q.sub(&q_hat).to_i64().unwrap_or(i64::MIN),
        "IdentityMismatch",
        "approx.quotient_error",
        None,
    )?;
    check(
        (0..=2).contains(&error),
        "BoundMismatch",
        "approx.quotient_error_range",
        None,
    )?;
    check(
        r0 == expected_x.sub(&q_hat.mul(expected_p)),
        "IdentityMismatch",
        "reduction.r0",
        None,
    )?;
    check(
        r0 >= bi(0) && r0 < expected_p.mul(&bi(3)),
        "BoundMismatch",
        "reduction.r0_bounds",
        None,
    )?;
    check(
        bi(cond) == r0.floor_div(expected_p),
        "IdentityMismatch",
        "reduction.cond",
        None,
    )?;
    check(
        cond == error && cond <= 2,
        "IdentityMismatch",
        "reduction.cond_eq_error",
        None,
    )?;
    check(
        rem == r0.sub(&bi(cond).mul(expected_p)),
        "IdentityMismatch",
        "reduction.remainder",
        None,
    )?;
    check(
        rem >= bi(0) && rem < *expected_p,
        "IdentityMismatch",
        "reduction.remainder_range",
        None,
    )?;
    check(
        q_red == q && q_red == q_hat.add(&bi(cond)),
        "IdentityMismatch",
        "reduction.quotient",
        None,
    )?;
    check(
        *expected_x == q_red.mul(expected_p).add(&rem),
        "IdentityMismatch",
        "reduction.identity",
        None,
    )?;
    let computed = obj(vec![
        ("q_hat_le_q", J::Bool(q_hat <= q)),
        (
            "error_within_derived_range",
            J::Bool((0..=2).contains(&error)),
        ),
        (
            "error_upper_derivation",
            J::Bool(mu.mul(expected_p) <= params.b2n),
        ),
        (
            "p_in_digit_range",
            J::Bool(params.bnm1 <= *expected_p && *expected_p < params.bn),
        ),
        ("x1_below_b_n_plus_1", J::Bool(x1 < params.bnp1)),
        (
            "r0_exact",
            J::Bool(r0 == expected_x.sub(&q_hat.mul(expected_p))),
        ),
        (
            "r0_upper_exclusive_3p",
            J::Bool(r0 >= bi(0) && r0 < expected_p.mul(&bi(3))),
        ),
        ("conditional_subtractions_eq_error", J::Bool(cond == error)),
        ("conditional_subtractions_le_two", J::Bool(cond <= 2)),
        (
            "telescoped_identity",
            J::Bool(*expected_x == q_red.mul(expected_p).add(&rem)),
        ),
        (
            "remainder_in_range",
            J::Bool(rem >= bi(0) && rem < *expected_p),
        ),
    ]);
    verify_checks(cert, &computed, "checks")
}

fn verify_barrett_cert(dec: &Decoded, cert: &J) -> R<()> {
    let p = &dec.p;
    let base = dec.base.as_ref().unwrap();
    let n = match dec.n {
        Some(n) => n,
        None => barrett_digit_count(p, base)?,
    };
    verify_barrett_fields(cert, p, base, n, dec.x.as_ref().unwrap())
}

fn verify_wide_barrett_cert(dec: &Decoded, cert: &J) -> R<()> {
    let cert = cert_keys(
        cert,
        "wide_barrett_reduction",
        &["identity", "input", "stages", "composition", "checks"],
        &[],
    )?;
    let p = &dec.p;
    let base = dec.base.as_ref().unwrap();
    let n = match dec.n {
        Some(n) => n,
        None => barrett_digit_count(p, base)?,
    };
    let params = derive_barrett(p, base, Some(n))?;
    let ident = expect_keys(
        cert.get("identity").unwrap(),
        &["p", "base", "n", "chunk_base"],
        &[],
        "identity",
    )?;
    check(
        parse_uint_str(ident.get("p").unwrap(), "identity.p")? == *p,
        "IdentityMismatch",
        "identity.p",
        None,
    )?;
    check(
        parse_claim_int(ident.get("base").unwrap(), "identity.base")? == *base
            && parse_claim_int(ident.get("n").unwrap(), "identity.n")? == bi(n as i64),
        "IdentityMismatch",
        "identity.params",
        None,
    )?;
    let chunk_base = base.pow_u64(n);
    check(
        parse_uint_str(ident.get("chunk_base").unwrap(), "identity.chunk_base")? == chunk_base,
        "IdentityMismatch",
        "identity.chunk_base",
        None,
    )?;
    let inp = expect_keys(cert.get("input").unwrap(), &["x"], &[], "input")?;
    let x = parse_uint_str(inp.get("x").unwrap(), "input.x")?;
    check(
        x == *dec.x.as_ref().unwrap(),
        "IdentityMismatch",
        "input.x",
        None,
    )?;
    let expected_chunks: Vec<BigInt> = if x.is_zero() {
        vec![BigInt::zero()]
    } else {
        let mut chunks = Vec::new();
        let mut temp = x.clone();
        while !temp.is_zero() {
            let (q, chunk) = temp.div_rem_floor(&chunk_base);
            temp = q;
            chunks.push(chunk);
        }
        chunks.reverse();
        chunks
    };
    let stages = cert.get("stages").unwrap().as_arr().ok_or_else(|| {
        ref_js(
            "CertificateMalformed",
            obj(vec![("field", J::str("stages"))]),
        )
    })?;
    check(
        stages.len() == expected_chunks.len(),
        "IdentityMismatch",
        "stages.count",
        None,
    )?;
    let mut acc = BigInt::zero();
    let mut q_total = BigInt::zero();
    for (idx, stage) in stages.iter().enumerate() {
        let stage = expect_keys(
            stage,
            &["index", "chunk", "acc_before", "t", "barrett"],
            &[],
            &format!("stages[{idx}]"),
        )?;
        check(
            parse_claim_int(stage.get("index").unwrap(), &format!("stages[{idx}].index"))?
                == bi(idx as i64),
            "CertificateMalformed",
            &format!("stages[{idx}].index"),
            None,
        )?;
        let chunk = parse_uint_str(stage.get("chunk").unwrap(), &format!("stages[{idx}].chunk"))?;
        check(
            chunk == expected_chunks[idx],
            "IdentityMismatch",
            &format!("stages[{idx}].chunk"),
            None,
        )?;
        check(
            parse_uint_str(
                stage.get("acc_before").unwrap(),
                &format!("stages[{idx}].acc_before"),
            )? == acc,
            "IdentityMismatch",
            &format!("stages[{idx}].acc_before"),
            None,
        )?;
        let t = parse_uint_str(stage.get("t").unwrap(), &format!("stages[{idx}].t"))?;
        let exp_t = acc.mul(&chunk_base).add(&chunk);
        check(
            t == exp_t,
            "IdentityMismatch",
            &format!("stages[{idx}].t"),
            None,
        )?;
        check(
            t < params.b2n,
            "WideStageOutOfRange",
            &format!("stages[{idx}].t_range"),
            None,
        )?;
        verify_barrett_fields(stage.get("barrett").unwrap(), p, base, n, &t)?;
        let barrett = stage.get("barrett").unwrap();
        let stage_q = parse_uint_str(
            barrett.get("reduction").unwrap().get("quotient").unwrap(),
            "stage.quotient",
        )?;
        let stage_r = parse_uint_str(
            barrett
                .get("reduction")
                .unwrap()
                .get("final_remainder")
                .unwrap(),
            "stage.final_remainder",
        )?;
        q_total = q_total.mul(&chunk_base).add(&stage_q);
        acc = stage_r;
    }
    let comp = expect_keys(
        cert.get("composition").unwrap(),
        &[
            "chunk_count",
            "quotient",
            "final_remainder",
            "max_conditional_subtractions_per_stage",
        ],
        &[],
        "composition",
    )?;
    check(
        parse_claim_int(comp.get("chunk_count").unwrap(), "composition.chunk_count")?
            == bi(stages.len() as i64),
        "CertificateMalformed",
        "composition.chunk_count",
        None,
    )?;
    check(
        parse_uint_str(comp.get("quotient").unwrap(), "composition.quotient")? == q_total,
        "IdentityMismatch",
        "composition.quotient",
        None,
    )?;
    check(
        parse_uint_str(
            comp.get("final_remainder").unwrap(),
            "composition.final_remainder",
        )? == acc,
        "IdentityMismatch",
        "composition.final_remainder",
        None,
    )?;
    check(
        parse_claim_int(
            comp.get("max_conditional_subtractions_per_stage").unwrap(),
            "composition.max_cond",
        )? == bi(2),
        "BoundMismatch",
        "composition.max_cond",
        None,
    )?;
    check(
        acc >= bi(0) && acc < *p,
        "IdentityMismatch",
        "composition.remainder_range",
        None,
    )?;
    check(
        x == q_total.mul(p).add(&acc),
        "IdentityMismatch",
        "composition.identity",
        None,
    )?;
    let single_stage = stages.iter().all(|stage| {
        let rem = parse_uint_str(
            stage
                .get("barrett")
                .unwrap()
                .get("reduction")
                .unwrap()
                .get("final_remainder")
                .unwrap(),
            "stage.final_remainder",
        )
        .unwrap();
        rem >= bi(0) && rem < *p
    });
    let computed = obj(vec![
        (
            "chunk_count_matches",
            J::Bool(stages.len() == expected_chunks.len()),
        ),
        ("single_stage_remainder_in_range", J::Bool(single_stage)),
        ("composed_identity", J::Bool(x == q_total.mul(p).add(&acc))),
        (
            "final_remainder_in_range",
            J::Bool(acc >= bi(0) && acc < *p),
        ),
    ]);
    verify_checks(cert, &computed, "checks")
}

fn verify_montgomery_cert(dec: &Decoded, cert: &J) -> R<()> {
    let cert = cert_keys(
        cert,
        "montgomery_reduction",
        &["identity", "input", "bound", "reduction", "checks"],
        &[],
    )?;
    let p = &dec.p;
    let w = dec.radix_bits.unwrap();
    let ident = derive_montgomery(p, w)?;
    let r = &ident.r;
    let ident_c = expect_keys(
        cert.get("identity").unwrap(),
        &["p", "radix_bits", "R", "p_inv", "p_prime", "k"],
        &[],
        "identity",
    )?;
    check(
        parse_uint_str(ident_c.get("p").unwrap(), "identity.p")? == *p,
        "IdentityMismatch",
        "identity.p",
        None,
    )?;
    check(
        parse_claim_int(ident_c.get("radix_bits").unwrap(), "identity.radix_bits")? == bi(w as i64),
        "IdentityMismatch",
        "identity.radix_bits",
        None,
    )?;
    check(
        parse_uint_str(ident_c.get("R").unwrap(), "identity.R")? == *r,
        "IdentityMismatch",
        "identity.R",
        None,
    )?;
    let p_inv = parse_uint_str(ident_c.get("p_inv").unwrap(), "identity.p_inv")?;
    let p_prime = parse_uint_str(ident_c.get("p_prime").unwrap(), "identity.p_prime")?;
    let k_val = parse_uint_str(ident_c.get("k").unwrap(), "identity.k")?;
    check(
        p_inv == ident.p_inv,
        "IdentityMismatch",
        "identity.p_inv",
        None,
    )?;
    check(
        p.mul(&p_inv).floor_mod(r) == BigInt::one(),
        "IdentityMismatch",
        "identity.p_inv_congruence",
        None,
    )?;
    check(
        p_prime == p_inv.neg().floor_mod(r),
        "IdentityMismatch",
        "identity.p_prime_congruence",
        None,
    )?;
    check(
        p_prime == ident.p_prime,
        "IdentityMismatch",
        "identity.p_prime",
        None,
    )?;
    check(
        p.mul(&p_prime).floor_mod(r) == r.sub(&BigInt::one()),
        "IdentityMismatch",
        "identity.p_prime_minus_one",
        None,
    )?;
    check(
        p.mul(&p_prime).add(&BigInt::one()) == k_val.mul(r),
        "IdentityMismatch",
        "identity.kR",
        None,
    )?;
    check(k_val == ident.k, "IdentityMismatch", "identity.k", None)?;
    let inp = expect_keys(cert.get("input").unwrap(), &["T"], &[], "input")?;
    let t_value = parse_uint_str(inp.get("T").unwrap(), "input.T")?;
    check(
        t_value == *dec.x.as_ref().unwrap(),
        "IdentityMismatch",
        "input.T",
        None,
    )?;
    check(
        t_value >= bi(0) && t_value < p.mul(r),
        "MontgomeryInputOutOfRange",
        "input.T_range",
        None,
    )?;
    let bound = expect_keys(
        cert.get("bound").unwrap(),
        &[
            "T_upper_exclusive",
            "U_upper_exclusive",
            "max_conditional_subtractions",
        ],
        &[],
        "bound",
    )?;
    check(
        parse_uint_str(bound.get("T_upper_exclusive").unwrap(), "bound.T_upper")? == p.mul(r),
        "BoundMismatch",
        "bound.T_upper",
        None,
    )?;
    check(
        parse_uint_str(bound.get("U_upper_exclusive").unwrap(), "bound.U_upper")? == p.mul(&bi(2)),
        "BoundMismatch",
        "bound.U_upper",
        None,
    )?;
    check(
        parse_claim_int(
            bound.get("max_conditional_subtractions").unwrap(),
            "bound.max_cond",
        )? == bi(1),
        "BoundMismatch",
        "bound.max_cond",
        None,
    )?;
    let red = expect_keys(
        cert.get("reduction").unwrap(),
        &[
            "T_mod_R",
            "m",
            "T_plus_m_p",
            "U",
            "conditional_subtractions",
            "final_remainder",
        ],
        &[],
        "reduction",
    )?;
    let t_mod = parse_uint_str(red.get("T_mod_R").unwrap(), "reduction.T_mod_R")?;
    let m = parse_uint_str(red.get("m").unwrap(), "reduction.m")?;
    let total = parse_uint_str(red.get("T_plus_m_p").unwrap(), "reduction.T_plus_m_p")?;
    let u = parse_uint_str(red.get("U").unwrap(), "reduction.U")?;
    let cond = match red.get("conditional_subtractions").unwrap() {
        J::Int(v) => *v,
        _ => {
            return Err(ref_js(
                "CertificateMalformed",
                obj(vec![(
                    "field",
                    J::str("reduction.conditional_subtractions"),
                )]),
            ));
        }
    };
    let result = parse_uint_str(
        red.get("final_remainder").unwrap(),
        "reduction.final_remainder",
    )?;
    check(
        t_mod == t_value.floor_mod(r),
        "IdentityMismatch",
        "reduction.T_mod_R",
        None,
    )?;
    check(
        m == t_mod.mul(&p_prime).floor_mod(r),
        "IdentityMismatch",
        "reduction.m",
        None,
    )?;
    check(
        total == t_value.add(&m.mul(p)),
        "IdentityMismatch",
        "reduction.T_plus_m_p",
        None,
    )?;
    check(
        m >= bi(0) && m < *r,
        "IdentityMismatch",
        "reduction.m_range",
        None,
    )?;
    check(
        total.floor_mod(r).is_zero(),
        "IdentityMismatch",
        "reduction.divisible_by_R",
        None,
    )?;
    check(
        u == total.floor_div(r),
        "IdentityMismatch",
        "reduction.U",
        None,
    )?;
    check(
        u >= bi(0) && u < p.mul(&bi(2)),
        "BoundMismatch",
        "reduction.U_bounds",
        None,
    )?;
    let exp_cond = if u >= *p { 1i64 } else { 0 };
    check(
        cond == exp_cond && cond <= 1,
        "IdentityMismatch",
        "reduction.cond",
        None,
    )?;
    check(
        result == u.sub(&bi(cond).mul(p)),
        "IdentityMismatch",
        "reduction.result",
        None,
    )?;
    check(
        result >= bi(0) && result < *p,
        "IdentityMismatch",
        "reduction.result_range",
        None,
    )?;
    check(
        result.mul(r).sub(&t_value).floor_mod(p).is_zero(),
        "IdentityMismatch",
        "reduction.congruence",
        None,
    )?;
    let computed = obj(vec![
        (
            "p_inv_identity",
            J::Bool(p.mul(&p_inv).floor_mod(r) == BigInt::one()),
        ),
        (
            "p_prime_congruent_minus_one",
            J::Bool(p.mul(&p_prime).floor_mod(r) == r.sub(&BigInt::one())),
        ),
        (
            "p_prime_plus_one_eq_kR",
            J::Bool(p.mul(&p_prime).add(&BigInt::one()) == k_val.mul(r)),
        ),
        (
            "input_in_range",
            J::Bool(t_value >= bi(0) && t_value < p.mul(r)),
        ),
        ("m_in_range", J::Bool(m >= bi(0) && m < *r)),
        ("divisible_by_R", J::Bool(total.floor_mod(r).is_zero())),
        ("T_plus_mp_eq_U_R", J::Bool(total == u.mul(r))),
        ("U_below_2p", J::Bool(u >= bi(0) && u < p.mul(&bi(2)))),
        ("cond_subtractions_le_one", J::Bool(cond <= 1)),
        (
            "result_congruent_mod_p",
            J::Bool(result.mul(r).sub(&t_value).floor_mod(p).is_zero()),
        ),
        ("result_in_range", J::Bool(result >= bi(0) && result < *p)),
    ]);
    verify_checks(cert, &computed, "checks")
}

fn verify_generic_cert(dec: &Decoded, cert: &J) -> R<()> {
    let cert = cert_keys(
        cert,
        "generic_division_reduction",
        &["identity", "input", "reduction", "checks"],
        &[],
    )?;
    let p = &dec.p;
    let x = dec.x.as_ref().unwrap();
    let ident = expect_keys(cert.get("identity").unwrap(), &["p"], &[], "identity")?;
    check(
        parse_uint_str(ident.get("p").unwrap(), "identity.p")? == *p,
        "IdentityMismatch",
        "identity.p",
        None,
    )?;
    let inp = expect_keys(cert.get("input").unwrap(), &["x"], &[], "input")?;
    check(
        parse_uint_str(inp.get("x").unwrap(), "input.x")? == *x,
        "IdentityMismatch",
        "input.x",
        None,
    )?;
    let red = expect_keys(
        cert.get("reduction").unwrap(),
        &["quotient", "remainder"],
        &[],
        "reduction",
    )?;
    let q = parse_uint_str(red.get("quotient").unwrap(), "reduction.quotient")?;
    let r = parse_uint_str(red.get("remainder").unwrap(), "reduction.remainder")?;
    check(
        *x == q.mul(p).add(&r),
        "IdentityMismatch",
        "reduction.identity",
        None,
    )?;
    check(
        r >= bi(0) && r < *p,
        "IdentityMismatch",
        "reduction.remainder_range",
        None,
    )?;
    let computed = obj(vec![
        ("x_eq_qp_plus_r", J::Bool(*x == q.mul(p).add(&r))),
        ("remainder_in_range", J::Bool(r >= bi(0) && r < *p)),
    ]);
    verify_checks(cert, &computed, "checks")
}

fn verify_generic_binary_cert(dec: &Decoded, cert: &J) -> R<()> {
    let cert = cert_keys(
        cert,
        "generic_binary_reduction",
        &["identity", "input", "bound", "reduction", "checks"],
        &[],
    )?;
    let p = &dec.p;
    let x = dec.x.as_ref().unwrap();
    let ident = expect_keys(cert.get("identity").unwrap(), &["p"], &[], "identity")?;
    check(
        parse_uint_str(ident.get("p").unwrap(), "identity.p")? == *p,
        "IdentityMismatch",
        "identity.p",
        None,
    )?;
    let inp = expect_keys(cert.get("input").unwrap(), &["x"], &[], "input")?;
    check(
        parse_uint_str(inp.get("x").unwrap(), "input.x")? == *x,
        "IdentityMismatch",
        "input.x",
        None,
    )?;
    let bound = expect_keys(
        cert.get("bound").unwrap(),
        &[
            "method",
            "fixed_iteration_bound",
            "iterations",
            "subtractions",
            "invariant",
        ],
        &[],
        "bound",
    )?;
    check(
        bound.get("method").and_then(J::as_str) == Some("binary_long_division"),
        "CertificateMalformed",
        "bound.method",
        None,
    )?;
    check(
        bound.get("invariant").and_then(J::as_str)
            == Some("prefix = q_so_far*p + rem, 0 <= rem < p"),
        "CertificateMalformed",
        "bound.invariant",
        None,
    )?;
    let claimed_iters = parse_small_int(
        bound.get("iterations").unwrap(),
        "bound.iterations",
        0,
        MAX_BITS,
    )?;
    let claimed_subs = parse_small_int(
        bound.get("subtractions").unwrap(),
        "bound.subtractions",
        0,
        MAX_BITS,
    )?;
    let claimed_bound = parse_small_int(
        bound.get("fixed_iteration_bound").unwrap(),
        "bound.fixed_iteration_bound",
        0,
        MAX_BITS,
    )?;
    let (q, r, iters, subs) = if *p == BigInt::one() {
        (x.clone(), BigInt::zero(), 0u64, 0u64)
    } else {
        let mut q = BigInt::zero();
        let mut r = BigInt::zero();
        let mut subs = 0u64;
        let mut iters = 0u64;
        let bits = x.bit_length();
        if bits > 0 {
            for bit_index in (0..bits).rev() {
                let bit = bit_at(x, bit_index);
                r = r.shl(1);
                if bit {
                    r = r.add(&BigInt::one());
                }
                q = q.shl(1);
                if r >= *p {
                    r = r.sub(p);
                    q = q.add(&BigInt::one());
                    subs += 1;
                }
                check(
                    r >= bi(0) && r < *p,
                    "InvariantMismatch",
                    "replay.remainder",
                    None,
                )?;
                iters += 1;
            }
        }
        (q, r, iters, subs)
    };
    check(
        *x == q.mul(p).add(&r),
        "IdentityMismatch",
        "replay.identity",
        None,
    )?;
    check(
        claimed_iters == iters,
        "BoundMismatch",
        "bound.iterations",
        None,
    )?;
    check(
        claimed_subs == subs,
        "IdentityMismatch",
        "bound.subtractions",
        None,
    )?;
    check(
        claimed_bound == x.bit_length(),
        "BoundMismatch",
        "bound.fixed_iteration_bound",
        None,
    )?;
    check(
        iters <= claimed_bound,
        "BoundMismatch",
        "bound.iterations_le_bound",
        None,
    )?;
    let red = expect_keys(
        cert.get("reduction").unwrap(),
        &["quotient", "remainder"],
        &[],
        "reduction",
    )?;
    check(
        parse_uint_str(red.get("quotient").unwrap(), "reduction.quotient")? == q,
        "IdentityMismatch",
        "reduction.quotient",
        None,
    )?;
    check(
        parse_uint_str(red.get("remainder").unwrap(), "reduction.remainder")? == r,
        "IdentityMismatch",
        "reduction.remainder",
        None,
    )?;
    let computed = obj(vec![
        ("x_eq_qp_plus_r", J::Bool(*x == q.mul(p).add(&r))),
        ("remainder_in_range", J::Bool(r >= bi(0) && r < *p)),
        ("iterations_le_bit_length", J::Bool(iters <= x.bit_length())),
        ("positional_invariant_each_bit", J::Bool(true)),
    ]);
    verify_checks(cert, &computed, "checks")
}

fn verify_euclid_cert(dec: &Decoded, cert: &J) -> R<()> {
    let mode = if dec.op == "invert_extended_euclid" {
        "inverse"
    } else {
        "bezout"
    };
    let cert = cert_keys(
        cert,
        "extended_euclid",
        &[
            "mode",
            "identity",
            "steps",
            "step_count",
            "ranking",
            "bound",
            "result",
            "matrix_summary",
            "checks",
        ],
        &[],
    )?;
    check(
        cert.get("mode").and_then(J::as_str) == Some(mode),
        "CertificateMalformed",
        "mode",
        None,
    )?;
    let p = &dec.p;
    let a = dec.x.as_ref().unwrap();
    if mode == "inverse" {
        check(
            *p >= bi(2) && *a > bi(0) && *a < *p,
            "InputOutOfRange",
            "request.inverse_contract",
            None,
        )?;
    }
    let ident = expect_keys(
        cert.get("identity").unwrap(),
        &["p", "a", "invariant"],
        &[],
        "identity",
    )?;
    check(
        parse_uint_str(ident.get("p").unwrap(), "identity.p")? == *p,
        "IdentityMismatch",
        "identity.p",
        None,
    )?;
    check(
        parse_uint_str(ident.get("a").unwrap(), "identity.a")? == *a,
        "IdentityMismatch",
        "identity.a",
        None,
    )?;
    check(
        ident.get("invariant").and_then(J::as_str) == Some("r_i = cp_i*p + ca_i*a"),
        "CertificateMalformed",
        "identity.invariant",
        None,
    )?;
    let steps_claimed = cert.get("steps").unwrap().as_arr().ok_or_else(|| {
        ref_js(
            "CertificateMalformed",
            obj(vec![("field", J::str("steps"))]),
        )
    })?;
    let mut r0 = p.clone();
    let mut r1 = a.clone();
    let mut cp0 = BigInt::one();
    let mut ca0 = BigInt::zero();
    let mut cp1 = BigInt::zero();
    let mut ca1 = BigInt::one();
    let mut total_matrix: Matrix2 = [
        [BigInt::one(), BigInt::zero()],
        [BigInt::zero(), BigInt::one()],
    ];
    for (idx, step) in steps_claimed.iter().enumerate() {
        let step = expect_keys(
            step,
            &["i", "q", "r0", "r1", "r2", "cp0", "ca0", "cp1", "ca1"],
            &[],
            &format!("steps[{idx}]"),
        )?;
        check(
            parse_claim_int(step.get("i").unwrap(), &format!("steps[{idx}].i"))?
                == bi(idx as i64 + 1),
            "CertificateMalformed",
            &format!("steps[{idx}].i"),
            None,
        )?;
        let q = parse_uint_str(step.get("q").unwrap(), &format!("steps[{idx}].q"))?;
        let sr0 = parse_uint_str(step.get("r0").unwrap(), &format!("steps[{idx}].r0"))?;
        let sr1 = parse_uint_str(step.get("r1").unwrap(), &format!("steps[{idx}].r1"))?;
        let sr2 = parse_uint_str(step.get("r2").unwrap(), &format!("steps[{idx}].r2"))?;
        let scp0 = parse_int_str(step.get("cp0").unwrap(), &format!("steps[{idx}].cp0"))?;
        let sca0 = parse_int_str(step.get("ca0").unwrap(), &format!("steps[{idx}].ca0"))?;
        let scp1 = parse_int_str(step.get("cp1").unwrap(), &format!("steps[{idx}].cp1"))?;
        let sca1 = parse_int_str(step.get("ca1").unwrap(), &format!("steps[{idx}].ca1"))?;
        check(
            sr0 == r0 && sr1 == r1 && r1 > bi(0),
            "InvariantMismatch",
            &format!("steps[{idx}].state"),
            None,
        )?;
        check(
            scp0 == cp0 && sca0 == ca0 && scp1 == cp1 && sca1 == ca1,
            "InvariantMismatch",
            &format!("steps[{idx}].coeffs"),
            None,
        )?;
        check(
            q == r0.floor_div(&r1),
            "InvariantMismatch",
            &format!("steps[{idx}].quotient"),
            None,
        )?;
        check(
            sr2 == r0.sub(&q.mul(&r1)),
            "IdentityMismatch",
            &format!("steps[{idx}].remainder"),
            None,
        )?;
        check(
            sr2 >= bi(0) && sr2 < r1,
            "RankingMismatch",
            &format!("steps[{idx}].ranking"),
            None,
        )?;
        check(
            cp0.mul(p).add(&ca0.mul(a)) == r0 && cp1.mul(p).add(&ca1.mul(a)) == r1,
            "InvariantMismatch",
            &format!("steps[{idx}].bezout_before"),
            None,
        )?;
        let cp2 = cp0.sub(&q.mul(&cp1));
        let ca2 = ca0.sub(&q.mul(&ca1));
        check(
            cp2.mul(p).add(&ca2.mul(a)) == sr2,
            "InvariantMismatch",
            &format!("steps[{idx}].bezout_after"),
            None,
        )?;
        total_matrix = mat_mul_2x2(
            &[[BigInt::zero(), BigInt::one()], [BigInt::one(), q.neg()]],
            &total_matrix,
        );
        r0 = r1;
        r1 = sr2;
        cp0 = cp1;
        ca0 = ca1;
        cp1 = cp2;
        ca1 = ca2;
    }
    check(
        parse_claim_int(cert.get("step_count").unwrap(), "step_count")?
            == bi(steps_claimed.len() as i64),
        "CertificateMalformed",
        "step_count",
        None,
    )?;
    let ranking = expect_keys(
        cert.get("ranking").unwrap(),
        &["function", "strictly_decreases", "final_r1"],
        &[],
        "ranking",
    )?;
    check(
        ranking.get("function").and_then(J::as_str) == Some("r1"),
        "CertificateMalformed",
        "ranking.function",
        None,
    )?;
    check(
        ranking.get("strictly_decreases").and_then(J::as_bool) == Some(true),
        "RankingMismatch",
        "ranking.strict",
        None,
    )?;
    check(
        parse_uint_str(ranking.get("final_r1").unwrap(), "ranking.final_r1")? == r1,
        "IdentityMismatch",
        "ranking.final_r1",
        None,
    )?;
    check(r1.is_zero(), "IdentityMismatch", "final.r1_zero", None)?;
    let g = r0.clone();
    check(
        g > bi(0) && a.floor_mod(&g).is_zero() && p.floor_mod(&g).is_zero(),
        "IdentityMismatch",
        "final.gcd",
        None,
    )?;
    check(
        cp0.mul(p).add(&ca0.mul(a)) == g,
        "IdentityMismatch",
        "final.bezout",
        None,
    )?;
    check(
        total_matrix[0][0] == cp0
            && total_matrix[0][1] == ca0
            && total_matrix[1][0] == cp1
            && total_matrix[1][1] == ca1,
        "InvariantMismatch",
        "matrix.rows",
        None,
    )?;
    let det = total_matrix[0][0]
        .mul(&total_matrix[1][1])
        .sub(&total_matrix[0][1].mul(&total_matrix[1][0]));
    let parity = if steps_claimed.len() % 2 == 0 {
        bi(1)
    } else {
        bi(-1)
    };
    check(
        (det == bi(1) || det == bi(-1)) && det == parity,
        "InvariantMismatch",
        "matrix.determinant",
        None,
    )?;
    let ms = expect_keys(
        cert.get("matrix_summary").unwrap(),
        &["M", "M_times_p_a", "determinant"],
        &[],
        "matrix_summary",
    )?;
    let m_claimed = ms.get("M").unwrap();
    let m_rows = m_claimed
        .as_arr()
        .filter(|rows| {
            rows.len() == 2
                && rows
                    .iter()
                    .all(|r| r.as_arr().map(|a| a.len() == 2).unwrap_or(false))
        })
        .ok_or_else(|| {
            ref_js(
                "CertificateMalformed",
                obj(vec![("field", J::str("matrix_summary.M"))]),
            )
        })?;
    let mut m_parsed: Matrix2 = [
        [BigInt::zero(), BigInt::zero()],
        [BigInt::zero(), BigInt::zero()],
    ];
    for i in 0..2 {
        for j in 0..2 {
            m_parsed[i][j] = parse_int_str(
                &m_rows[i].as_arr().unwrap()[j],
                &format!("matrix_summary.M[{i}][{j}]"),
            )?;
        }
    }
    check(
        m_parsed == total_matrix,
        "InvariantMismatch",
        "matrix_summary.M",
        None,
    )?;
    let mpa = ms.get("M_times_p_a").unwrap();
    let mpa_arr = mpa
        .as_arr()
        .filter(|items| items.len() == 2)
        .ok_or_else(|| {
            ref_js(
                "CertificateMalformed",
                obj(vec![("field", J::str("matrix_summary.M_times_p_a"))]),
            )
        })?;
    check(
        parse_int_str(&mpa_arr[0], "matrix_summary.M_times_p_a[0]")? == g,
        "IdentityMismatch",
        "matrix_summary.M_times_p_a[0]",
        None,
    )?;
    check(
        parse_int_str(&mpa_arr[1], "matrix_summary.M_times_p_a[1]")? == bi(0),
        "IdentityMismatch",
        "matrix_summary.M_times_p_a[1]",
        None,
    )?;
    check(
        parse_int_str(ms.get("determinant").unwrap(), "matrix_summary.determinant")? == det,
        "IdentityMismatch",
        "matrix_summary.determinant",
        None,
    )?;
    let fib = fibonacci_bound(p)?;
    let bound_claimed = expect_keys(
        cert.get("bound").unwrap(),
        &[
            "method",
            "p",
            "lower_F_N_plus_2",
            "upper_F_N_plus_3",
            "witness_lower_ok",
            "witness_upper_ok",
            "max_steps",
        ],
        &[],
        "bound",
    )?;
    check(
        bound_claimed.get("method").and_then(J::as_str) == Some("fibonacci_lame"),
        "CertificateMalformed",
        "bound.method",
        None,
    )?;
    check(
        parse_uint_str(bound_claimed.get("p").unwrap(), "bound.p")? == *p,
        "IdentityMismatch",
        "bound.p",
        None,
    )?;
    check(
        parse_uint_str(
            bound_claimed.get("lower_F_N_plus_2").unwrap(),
            "bound.lower",
        )? == parse_uint_str(fib.get("lower_F_N_plus_2").unwrap(), "fib.lower")?,
        "BoundMismatch",
        "bound.lower",
        None,
    )?;
    check(
        parse_uint_str(
            bound_claimed.get("upper_F_N_plus_3").unwrap(),
            "bound.upper",
        )? == parse_uint_str(fib.get("upper_F_N_plus_3").unwrap(), "fib.upper")?,
        "BoundMismatch",
        "bound.upper",
        None,
    )?;
    check(
        bound_claimed.get("witness_lower_ok").and_then(J::as_bool) == Some(true)
            && bound_claimed.get("witness_upper_ok").and_then(J::as_bool) == Some(true),
        "BoundMismatch",
        "bound.witness",
        None,
    )?;
    let max_steps = fib.get("max_steps").and_then(J::as_i64).unwrap();
    check(
        parse_claim_int(bound_claimed.get("max_steps").unwrap(), "bound.max_steps")?
            == bi(max_steps),
        "BoundMismatch",
        "bound.max_steps",
        None,
    )?;
    check(
        steps_claimed.len() as i64 <= max_steps,
        "BoundMismatch",
        "bound.actual_steps",
        None,
    )?;
    let result_required: &[&str] = if mode == "inverse" {
        &[
            "gcd",
            "bezout_cp",
            "bezout_ca",
            "r1_zero",
            "g_divides_a",
            "g_divides_p",
            "inverse",
        ]
    } else {
        &[
            "gcd",
            "bezout_cp",
            "bezout_ca",
            "r1_zero",
            "g_divides_a",
            "g_divides_p",
        ]
    };
    let result_obj = expect_keys(cert.get("result").unwrap(), result_required, &[], "result")?;
    check(
        parse_uint_str(result_obj.get("gcd").unwrap(), "result.gcd")? == g,
        "IdentityMismatch",
        "result.gcd",
        None,
    )?;
    check(
        parse_int_str(result_obj.get("bezout_cp").unwrap(), "result.bezout_cp")? == cp0,
        "IdentityMismatch",
        "result.bezout_cp",
        None,
    )?;
    check(
        parse_int_str(result_obj.get("bezout_ca").unwrap(), "result.bezout_ca")? == ca0,
        "IdentityMismatch",
        "result.bezout_ca",
        None,
    )?;
    check(
        result_obj.get("r1_zero").and_then(J::as_bool) == Some(true),
        "IdentityMismatch",
        "result.r1_zero",
        None,
    )?;
    check(
        result_obj.get("g_divides_a").and_then(J::as_bool) == Some(true)
            && result_obj.get("g_divides_p").and_then(J::as_bool) == Some(true),
        "IdentityMismatch",
        "result.g_divides",
        None,
    )?;
    let mut u_val = BigInt::zero();
    let mut v_val = BigInt::zero();
    if mode == "inverse" {
        check(
            g == BigInt::one(),
            "IdentityMismatch",
            "result.inverse_gcd_one",
            None,
        )?;
        let inv = expect_keys(
            result_obj.get("inverse").unwrap(),
            &["u", "v", "u_in_range", "a_u_plus_v_p_eq_one"],
            &[],
            "result.inverse",
        )?;
        u_val = parse_uint_str(inv.get("u").unwrap(), "result.inverse.u")?;
        v_val = parse_int_str(inv.get("v").unwrap(), "result.inverse.v")?;
        check(
            u_val >= bi(0)
                && u_val < *p
                && inv.get("u_in_range").and_then(J::as_bool) == Some(true),
            "IdentityMismatch",
            "result.inverse.u_range",
            None,
        )?;
        check(
            u_val.mul(a).add(&v_val.mul(p)) == BigInt::one()
                && inv.get("a_u_plus_v_p_eq_one").and_then(J::as_bool) == Some(true),
            "IdentityMismatch",
            "result.inverse.identity",
            None,
        )?;
        check(
            u_val == ca0.floor_mod(p) && v_val == BigInt::one().sub(&u_val.mul(a)).floor_div(p),
            "IdentityMismatch",
            "result.inverse.normalised",
            None,
        )?;
    }
    let r1_strict = steps_claimed.iter().all(|s| {
        let sr2 = parse_uint_str(s.get("r2").unwrap(), "r2").unwrap();
        let sr1 = parse_uint_str(s.get("r1").unwrap(), "r1").unwrap();
        sr2 < sr1 && sr2 >= bi(0)
    });
    let mut computed_members = vec![
        (
            "g_divides_a_and_p",
            J::Bool(a.floor_mod(&g).is_zero() && p.floor_mod(&g).is_zero()),
        ),
        ("bezout_identity", J::Bool(cp0.mul(p).add(&ca0.mul(a)) == g)),
        (
            "matrix_maps_p_a_to_g_zero",
            J::Bool(
                total_matrix[0][0].mul(p).add(&total_matrix[0][1].mul(a)) == g
                    && total_matrix[1][0]
                        .mul(p)
                        .add(&total_matrix[1][1].mul(a))
                        .is_zero(),
            ),
        ),
        ("matrix_unimodular", J::Bool(det == bi(1) || det == bi(-1))),
        ("matrix_det_matches_step_parity", J::Bool(det == parity)),
        ("r1_strictly_decreases_each_step", J::Bool(r1_strict)),
        (
            "steps_within_fibonacci_bound",
            J::Bool(steps_claimed.len() as i64 <= max_steps),
        ),
        ("final_r1_zero", J::Bool(r1.is_zero())),
    ];
    if mode == "inverse" {
        computed_members.push((
            "inverse_identity",
            J::Bool(u_val.mul(a).add(&v_val.mul(p)) == BigInt::one()),
        ));
        computed_members.push((
            "inverse_modular_check",
            J::Bool(a.mul(&u_val).sub(&BigInt::one()).floor_mod(p).is_zero()),
        ));
        computed_members.push(("inverse_in_range", J::Bool(u_val >= bi(0) && u_val < *p)));
    }
    let computed = J::Obj(
        computed_members
            .into_iter()
            .map(|(k, v)| (k.to_string(), v))
            .collect(),
    );
    verify_checks(cert, &computed, "checks")
}

fn verify_binary_cert(dec: &Decoded, cert: &J) -> R<()> {
    let cert = cert_keys(
        cert,
        "binary_gcd",
        &[
            "mode",
            "identity",
            "steps",
            "step_count",
            "ranking",
            "final_state",
            "result",
            "checks",
        ],
        &[],
    )?;
    check(
        cert.get("mode").and_then(J::as_str) == Some("inverse"),
        "CertificateMalformed",
        "mode",
        None,
    )?;
    let p = &dec.p;
    let a = dec.x.as_ref().unwrap();
    check(
        *p >= bi(3) && !p.is_even() && *a > bi(0) && *a < *p,
        "InputOutOfRange",
        "request.binary_contract",
        None,
    )?;
    let ident = expect_keys(
        cert.get("identity").unwrap(),
        &["p", "a", "invariant"],
        &[],
        "identity",
    )?;
    check(
        parse_uint_str(ident.get("p").unwrap(), "identity.p")? == *p,
        "IdentityMismatch",
        "identity.p",
        None,
    )?;
    check(
        parse_uint_str(ident.get("a").unwrap(), "identity.a")? == *a,
        "IdentityMismatch",
        "identity.a",
        None,
    )?;
    check(
        ident.get("invariant").and_then(J::as_str) == Some("u = xu*a + yu*p; v = xv*a + yv*p"),
        "CertificateMalformed",
        "identity.invariant",
        None,
    )?;
    let steps_claimed = cert.get("steps").unwrap().as_arr().ok_or_else(|| {
        ref_js(
            "CertificateMalformed",
            obj(vec![("field", J::str("steps"))]),
        )
    })?;
    let mut u = a.clone();
    let mut xu = BigInt::one();
    let mut yu = BigInt::zero();
    let mut v = p.clone();
    let mut xv = BigInt::zero();
    let mut yv = BigInt::one();
    check(
        xu.mul(a).add(&yu.mul(p)) == u && xv.mul(a).add(&yv.mul(p)) == v,
        "InvariantMismatch",
        "initial_state",
        None,
    )?;
    let initial_potential = u.add(&v);
    for (idx, step) in steps_claimed.iter().enumerate() {
        let step = expect_keys(
            step,
            &[
                "i",
                "branch",
                "parity_k",
                "u_before",
                "v_before",
                "xu_before",
                "yu_before",
                "xv_before",
                "yv_before",
                "u_after",
                "v_after",
                "xu_after",
                "yu_after",
                "xv_after",
                "yv_after",
                "potential_before",
                "potential_after",
            ],
            &[],
            &format!("steps[{idx}]"),
        )?;
        check(
            parse_claim_int(step.get("i").unwrap(), &format!("steps[{idx}].i"))?
                == bi(idx as i64 + 1),
            "CertificateMalformed",
            &format!("steps[{idx}].i"),
            None,
        )?;
        let ub = parse_uint_str(
            step.get("u_before").unwrap(),
            &format!("steps[{idx}].u_before"),
        )?;
        let vb = parse_uint_str(
            step.get("v_before").unwrap(),
            &format!("steps[{idx}].v_before"),
        )?;
        let xub = parse_int_str(
            step.get("xu_before").unwrap(),
            &format!("steps[{idx}].xu_before"),
        )?;
        let yub = parse_int_str(
            step.get("yu_before").unwrap(),
            &format!("steps[{idx}].yu_before"),
        )?;
        let xvb = parse_int_str(
            step.get("xv_before").unwrap(),
            &format!("steps[{idx}].xv_before"),
        )?;
        let yvb = parse_int_str(
            step.get("yv_before").unwrap(),
            &format!("steps[{idx}].yv_before"),
        )?;
        let ua = parse_uint_str(
            step.get("u_after").unwrap(),
            &format!("steps[{idx}].u_after"),
        )?;
        let va = parse_uint_str(
            step.get("v_after").unwrap(),
            &format!("steps[{idx}].v_after"),
        )?;
        let xua = parse_int_str(
            step.get("xu_after").unwrap(),
            &format!("steps[{idx}].xu_after"),
        )?;
        let yua = parse_int_str(
            step.get("yu_after").unwrap(),
            &format!("steps[{idx}].yu_after"),
        )?;
        let xva = parse_int_str(
            step.get("xv_after").unwrap(),
            &format!("steps[{idx}].xv_after"),
        )?;
        let yva = parse_int_str(
            step.get("yv_after").unwrap(),
            &format!("steps[{idx}].yv_after"),
        )?;
        check(
            ub == u && vb == v && xub == xu && yub == yu && xvb == xv && yvb == yv,
            "InvariantMismatch",
            &format!("steps[{idx}].before"),
            None,
        )?;
        check(
            xu.mul(a).add(&yu.mul(p)) == u && xv.mul(a).add(&yv.mul(p)) == v,
            "InvariantMismatch",
            &format!("steps[{idx}].invariant_before"),
            None,
        )?;
        check(
            parse_claim_int(
                step.get("potential_before").unwrap(),
                &format!("steps[{idx}].potential_before"),
            )? == u.add(&v),
            "RankingMismatch",
            &format!("steps[{idx}].potential_before"),
            None,
        )?;
        let branch = step.get("branch").and_then(J::as_str).unwrap_or("");
        let pk_value = step.get("parity_k").unwrap();
        if !["halve_u", "halve_v", "subtract_u", "subtract_v"].contains(&branch) {
            return Err(ref_js(
                "CertificateMalformed",
                obj(vec![("field", J::str(format!("steps[{idx}].branch")))]),
            ));
        }
        if u == BigInt::one() || v == BigInt::one() {
            return Err(ref_js(
                "CertificateMalformed",
                obj(vec![(
                    "field",
                    J::str(format!("steps[{idx}].loop_already_done")),
                )]),
            ));
        }
        if u == v {
            return Err(ref_js(
                "InvariantMismatch",
                obj(vec![("field", J::str(format!("steps[{idx}].equal_state")))]),
            ));
        }
        let exp: (BigInt, BigInt, BigInt, BigInt, BigInt, BigInt);
        if u.is_even() {
            check(
                branch == "halve_u",
                "InvariantMismatch",
                &format!("steps[{idx}].branch_priority"),
                None,
            )?;
            let pk_i = match pk_value {
                J::Int(k) => Some(*k),
                _ => None,
            };
            let want_pk = if xu.bit_and_one() { 1 } else { 0 };
            check(
                pk_i == Some(want_pk),
                "InvariantMismatch",
                &format!("steps[{idx}].parity_k"),
                None,
            )?;
            let pk = bi(want_pk);
            check(
                xu.add(&pk.mul(p)).is_even() && yu.sub(&pk.mul(a)).is_even(),
                "InvariantMismatch",
                &format!("steps[{idx}].halve_parity"),
                None,
            )?;
            exp = (
                u.shr_floor(1),
                xu.add(&pk.mul(p)).shr_floor(1),
                yu.sub(&pk.mul(a)).shr_floor(1),
                v.clone(),
                xv.clone(),
                yv.clone(),
            );
        } else if v.is_even() {
            check(
                branch == "halve_v",
                "InvariantMismatch",
                &format!("steps[{idx}].branch_priority"),
                None,
            )?;
            let pk_i = match pk_value {
                J::Int(k) => Some(*k),
                _ => None,
            };
            let want_pk = if xv.bit_and_one() { 1 } else { 0 };
            check(
                pk_i == Some(want_pk),
                "InvariantMismatch",
                &format!("steps[{idx}].parity_k"),
                None,
            )?;
            let pk = bi(want_pk);
            check(
                xv.add(&pk.mul(p)).is_even() && yv.sub(&pk.mul(a)).is_even(),
                "InvariantMismatch",
                &format!("steps[{idx}].halve_parity"),
                None,
            )?;
            exp = (
                u.clone(),
                xu.clone(),
                yu.clone(),
                v.shr_floor(1),
                xv.add(&pk.mul(p)).shr_floor(1),
                yv.sub(&pk.mul(a)).shr_floor(1),
            );
        } else if u > v {
            check(
                branch == "subtract_u",
                "InvariantMismatch",
                &format!("steps[{idx}].branch_priority"),
                None,
            )?;
            check(
                pk_value.is_null(),
                "CertificateMalformed",
                &format!("steps[{idx}].parity_k"),
                None,
            )?;
            exp = (
                u.sub(&v),
                xu.sub(&xv),
                yu.sub(&yv),
                v.clone(),
                xv.clone(),
                yv.clone(),
            );
        } else {
            check(
                branch == "subtract_v",
                "InvariantMismatch",
                &format!("steps[{idx}].branch_priority"),
                None,
            )?;
            check(
                pk_value.is_null(),
                "CertificateMalformed",
                &format!("steps[{idx}].parity_k"),
                None,
            )?;
            exp = (
                u.clone(),
                xu.clone(),
                yu.clone(),
                v.sub(&u),
                xv.sub(&xu),
                yv.sub(&yu),
            );
        }
        check(
            (
                ua.clone(),
                xua.clone(),
                yua.clone(),
                va.clone(),
                xva.clone(),
                yva.clone(),
            ) == exp,
            "InvariantMismatch",
            &format!("steps[{idx}].after"),
            None,
        )?;
        check(
            ua > bi(0) && va > bi(0),
            "InvariantMismatch",
            &format!("steps[{idx}].positivity"),
            None,
        )?;
        check(
            xua.mul(a).add(&yua.mul(p)) == ua && xva.mul(a).add(&yva.mul(p)) == va,
            "InvariantMismatch",
            &format!("steps[{idx}].invariant_after"),
            None,
        )?;
        check(
            ua.add(&va) < u.add(&v),
            "RankingMismatch",
            &format!("steps[{idx}].potential_decreases"),
            None,
        )?;
        check(
            parse_claim_int(
                step.get("potential_after").unwrap(),
                &format!("steps[{idx}].potential_after"),
            )? == ua.add(&va),
            "RankingMismatch",
            &format!("steps[{idx}].potential_after"),
            None,
        )?;
        u = ua;
        xu = xua;
        yu = yua;
        v = va;
        xv = xva;
        yv = yva;
    }
    check(
        parse_claim_int(cert.get("step_count").unwrap(), "step_count")?
            == bi(steps_claimed.len() as i64),
        "CertificateMalformed",
        "step_count",
        None,
    )?;
    if (u == BigInt::one()) == (v == BigInt::one()) {
        return Err(ref_js(
            "InvariantMismatch",
            obj(vec![("field", J::str("replay.terminal_row"))]),
        ));
    }
    let fs = expect_keys(
        cert.get("final_state").unwrap(),
        &[
            "u",
            "xu",
            "yu",
            "v",
            "xv",
            "yv",
            "terminal_row",
            "bezout_x",
            "bezout_y",
        ],
        &[],
        "final_state",
    )?;
    check(
        parse_uint_str(fs.get("u").unwrap(), "final_state.u")? == u,
        "IdentityMismatch",
        "final_state.u",
        None,
    )?;
    check(
        parse_int_str(fs.get("xu").unwrap(), "final_state.xu")? == xu,
        "IdentityMismatch",
        "final_state.xu",
        None,
    )?;
    check(
        parse_int_str(fs.get("yu").unwrap(), "final_state.yu")? == yu,
        "IdentityMismatch",
        "final_state.yu",
        None,
    )?;
    check(
        parse_uint_str(fs.get("v").unwrap(), "final_state.v")? == v,
        "IdentityMismatch",
        "final_state.v",
        None,
    )?;
    check(
        parse_int_str(fs.get("xv").unwrap(), "final_state.xv")? == xv,
        "IdentityMismatch",
        "final_state.xv",
        None,
    )?;
    check(
        parse_int_str(fs.get("yv").unwrap(), "final_state.yv")? == yv,
        "IdentityMismatch",
        "final_state.yv",
        None,
    )?;
    let (row, bx, by) = if u == BigInt::one() {
        ("u", xu.clone(), yu.clone())
    } else {
        ("v", xv.clone(), yv.clone())
    };
    check(
        fs.get("terminal_row").and_then(J::as_str) == Some(row),
        "IdentityMismatch",
        "final_state.terminal_row",
        None,
    )?;
    check(
        parse_int_str(fs.get("bezout_x").unwrap(), "final_state.bezout_x")? == bx,
        "IdentityMismatch",
        "final_state.bezout_x",
        None,
    )?;
    check(
        parse_int_str(fs.get("bezout_y").unwrap(), "final_state.bezout_y")? == by,
        "IdentityMismatch",
        "final_state.bezout_y",
        None,
    )?;
    check(
        bx.mul(a).add(&by.mul(p)) == BigInt::one(),
        "IdentityMismatch",
        "final_state.bezout_identity",
        None,
    )?;
    let inv = bx.floor_mod(p);
    let v_norm = BigInt::one().sub(&inv.mul(a)).floor_div(p);
    check(
        inv.mul(a).add(&v_norm.mul(p)) == BigInt::one() && inv >= bi(0) && inv < *p,
        "IdentityMismatch",
        "final_state.inverse_identity",
        None,
    )?;
    let result_obj = expect_keys(
        cert.get("result").unwrap(),
        &[
            "gcd",
            "inverse_u",
            "inverse_v",
            "u_in_range",
            "a_u_plus_v_p_eq_one",
        ],
        &[],
        "result",
    )?;
    check(
        result_obj.get("gcd").and_then(J::as_str) == Some("1"),
        "IdentityMismatch",
        "result.gcd",
        None,
    )?;
    check(
        parse_uint_str(result_obj.get("inverse_u").unwrap(), "result.inverse_u")? == inv,
        "IdentityMismatch",
        "result.inverse_u",
        None,
    )?;
    check(
        parse_int_str(result_obj.get("inverse_v").unwrap(), "result.inverse_v")? == v_norm,
        "IdentityMismatch",
        "result.inverse_v",
        None,
    )?;
    check(
        result_obj.get("u_in_range").and_then(J::as_bool) == Some(true) && inv >= bi(0) && inv < *p,
        "IdentityMismatch",
        "result.u_range",
        None,
    )?;
    check(
        result_obj.get("a_u_plus_v_p_eq_one").and_then(J::as_bool) == Some(true)
            && inv.mul(a).add(&v_norm.mul(p)) == BigInt::one(),
        "IdentityMismatch",
        "result.identity",
        None,
    )?;
    let ranking = expect_keys(
        cert.get("ranking").unwrap(),
        &[
            "function",
            "strictly_decreases",
            "initial_potential",
            "final_potential",
            "fixed_iteration_bound",
            "uniform_bound_independent_of_a",
            "decrease_at_least_one_per_step",
        ],
        &[],
        "ranking",
    )?;
    let final_potential = u.add(&v);
    let bound_input = a.add(p).sub(&bi(2));
    let bound_uniform = p.mul(&bi(2)).sub(&bi(3));
    check(
        ranking.get("function").and_then(J::as_str) == Some("u + v"),
        "CertificateMalformed",
        "ranking.function",
        None,
    )?;
    check(
        ranking.get("strictly_decreases").and_then(J::as_bool) == Some(true),
        "RankingMismatch",
        "ranking.strict",
        None,
    )?;
    check(
        parse_claim_int(
            ranking.get("initial_potential").unwrap(),
            "ranking.initial_potential",
        )? == initial_potential,
        "RankingMismatch",
        "ranking.initial_potential",
        None,
    )?;
    check(
        parse_claim_int(
            ranking.get("final_potential").unwrap(),
            "ranking.final_potential",
        )? == final_potential,
        "RankingMismatch",
        "ranking.final_potential",
        None,
    )?;
    check(
        parse_claim_int(
            ranking.get("fixed_iteration_bound").unwrap(),
            "ranking.fixed_iteration_bound",
        )? == bound_input,
        "BoundMismatch",
        "ranking.fixed_iteration_bound",
        None,
    )?;
    check(
        parse_claim_int(
            ranking.get("uniform_bound_independent_of_a").unwrap(),
            "ranking.uniform_bound",
        )? == bound_uniform,
        "BoundMismatch",
        "ranking.uniform_bound",
        None,
    )?;
    check(
        ranking
            .get("decrease_at_least_one_per_step")
            .and_then(J::as_bool)
            == Some(true),
        "RankingMismatch",
        "ranking.decrease",
        None,
    )?;
    check(
        bi(steps_claimed.len() as i64) <= bound_input
            && bi(steps_claimed.len() as i64) <= bound_uniform,
        "BoundMismatch",
        "ranking.actual_steps",
        None,
    )?;
    let potential_strict = steps_claimed.iter().all(|s| {
        let after = parse_claim_int(s.get("potential_after").unwrap(), "p").unwrap();
        let before = parse_claim_int(s.get("potential_before").unwrap(), "p").unwrap();
        after < before
    });
    let computed = obj(vec![
        (
            "bezout_identity",
            J::Bool(bx.mul(a).add(&by.mul(p)) == BigInt::one()),
        ),
        (
            "inverse_identity",
            J::Bool(inv.mul(a).add(&v_norm.mul(p)) == BigInt::one()),
        ),
        (
            "inverse_modular_check",
            J::Bool(a.mul(&inv).sub(&BigInt::one()).floor_mod(p).is_zero()),
        ),
        ("inverse_in_range", J::Bool(inv >= bi(0) && inv < *p)),
        ("potential_strictly_decreases", J::Bool(potential_strict)),
        (
            "ranking_implies_fixed_bound",
            J::Bool(bi(steps_claimed.len() as i64) <= initial_potential.sub(&final_potential)),
        ),
        (
            "steps_within_fixed_bound",
            J::Bool(bi(steps_claimed.len() as i64) <= bound_input),
        ),
        (
            "steps_within_uniform_bound",
            J::Bool(bi(steps_claimed.len() as i64) <= bound_uniform),
        ),
        ("transition_invariants", J::Bool(true)),
    ]);
    verify_checks(cert, &computed, "checks")
}

fn verify_identify_cert(dec: &Decoded, cert: &J) -> R<()> {
    let cert = cert_keys(
        cert,
        "modulus_identification",
        &["identity", "classes", "checks"],
        &[],
    )?;
    let p = &dec.p;
    let base = dec.base.as_ref().unwrap();
    let radix_bits = dec.radix_bits.unwrap();
    let ident = expect_keys(
        cert.get("identity").unwrap(),
        &["p", "base", "radix_bits"],
        &[],
        "identity",
    )?;
    check(
        parse_uint_str(ident.get("p").unwrap(), "identity.p")? == *p,
        "IdentityMismatch",
        "identity.p",
        None,
    )?;
    check(
        parse_claim_int(ident.get("base").unwrap(), "identity.base")? == *base
            && parse_claim_int(ident.get("radix_bits").unwrap(), "identity.radix_bits")?
                == bi(radix_bits as i64),
        "IdentityMismatch",
        "identity.params",
        None,
    )?;
    let classes = cert.get("classes").unwrap();
    let Some(classes_obj) = classes.as_obj() else {
        return Err(ref_js(
            "CertificateMalformed",
            obj(vec![("field", J::str("classes"))]),
        ));
    };
    let keys: Vec<&str> = classes_obj.iter().map(|(k, _)| k.as_str()).collect();
    let expected_keys = [
        "pseudo_mersenne",
        "solinas",
        "barrett",
        "montgomery",
        "generic",
    ];
    if classes_obj.len() != 5 || expected_keys.iter().any(|k| !keys.contains(k)) {
        return Err(ref_js(
            "CertificateMalformed",
            obj(vec![("field", J::str("classes.keys"))]),
        ));
    }
    let exp = identify_modulus(p, base, radix_bits)?;
    if !json_eq(classes, exp.get("classes").unwrap()) {
        return Err(ref_js(
            "IdentityMismatch",
            obj(vec![("field", J::str("classes"))]),
        ));
    }
    let computed = obj(vec![
        ("classification_from_value_only", J::Bool(true)),
        ("generic_always_applicable", J::Bool(true)),
    ]);
    verify_checks(cert, &computed, "checks")
}

pub fn verify_certificate(dec: &Decoded, cert: &J) -> R<()> {
    match dec.op.as_str() {
        "identify_modulus" => verify_identify_cert(dec, cert),
        "reduce_pseudo_mersenne" => verify_pseudo_cert(dec, cert),
        "reduce_solinas" => verify_solinas_cert(dec, cert),
        "reduce_barrett" => verify_barrett_cert(dec, cert),
        "reduce_wide_barrett" => verify_wide_barrett_cert(dec, cert),
        "reduce_montgomery" => verify_montgomery_cert(dec, cert),
        "reduce_generic" => verify_generic_cert(dec, cert),
        "reduce_generic_binary" => verify_generic_binary_cert(dec, cert),
        "invert_extended_euclid" | "bezout_extended" => verify_euclid_cert(dec, cert),
        "invert_binary_gcd" => verify_binary_cert(dec, cert),
        _ => Err(ref_js(
            "UnsupportedOperation",
            obj(vec![("op", J::str(&dec.op))]),
        )),
    }
}

// ---------- Fixture/report ----------

pub fn parse_fixture(doc: &J) -> R<J> {
    let doc = expect_keys(
        doc,
        &["schema", "description", "moduli", "cases"],
        &[],
        "fixture",
    )?;
    if doc.get("schema").and_then(J::as_str) != Some(SCHEMA_FIXTURE) {
        let schema = doc.get("schema").unwrap().clone();
        return Err(ref_js("UnsupportedSchema", obj(vec![("schema", schema)])));
    }
    let description = match doc.get("description") {
        Some(J::Str(text)) if !text.is_empty() => text.clone(),
        _ => {
            return Err(ref_js(
                "MalformedFixture",
                obj(vec![("field", J::str("description"))]),
            ));
        }
    };
    let Some(moduli) = doc.get("moduli").and_then(J::as_obj) else {
        return Err(ref_js(
            "MalformedFixture",
            obj(vec![("field", J::str("moduli"))]),
        ));
    };
    let mut resolved: BTreeMap<String, String> = BTreeMap::new();
    for (ident, value) in moduli {
        if !is_ident(ident) {
            return Err(ref_js(
                "MalformedFixture",
                obj(vec![("field", J::str("moduli.identifier"))]),
            ));
        }
        let parsed = parse_uint(value, &format!("moduli.{ident}"))?;
        resolved.insert(ident.clone(), parsed.to_string());
    }
    let cases = doc
        .get("cases")
        .and_then(J::as_arr)
        .filter(|items| !items.is_empty())
        .ok_or_else(|| ref_js("MalformedFixture", obj(vec![("field", J::str("cases"))])))?;
    let mut seen_ids: Vec<String> = Vec::new();
    let mut parsed_cases = Vec::new();
    for (index, case) in cases.iter().enumerate() {
        if case.as_obj().is_none() {
            return Err(ref_js(
                "MalformedFixture",
                obj(vec![("field", J::str(format!("cases[{index}]")))]),
            ));
        }
        let mut case = case.clone();
        let case_id = match case.get("id") {
            Some(J::Str(id)) if is_ident(id) => id.clone(),
            _ => {
                return Err(ref_js(
                    "MalformedFixture",
                    obj(vec![("field", J::str(format!("cases[{index}].id")))]),
                ));
            }
        };
        if seen_ids.contains(&case_id) {
            return Err(ref_js(
                "DuplicateCaseId",
                obj(vec![("id", J::str(case_id))]),
            ));
        }
        seen_ids.push(case_id.clone());
        if case.get("expect").is_none() || case.get("modulus").is_none() || case.get("op").is_none()
        {
            return Err(ref_js(
                "MalformedFixture",
                obj(vec![
                    ("field", J::str(format!("cases[{index}]"))),
                    ("reason", J::str("required")),
                ]),
            ));
        }
        let expect_val = case.get("expect").unwrap().clone();
        // remove id and expect
        if let J::Obj(members) = &mut case {
            members.retain(|(k, _)| k != "id" && k != "expect");
        }
        let expect_norm = if matches!(&expect_val, J::Str(s) if s == "ok") {
            J::str("ok")
        } else if let Some(members) = expect_val.as_obj() {
            if members.len() == 1 && members[0].0 == "refused" && members[0].1.as_str().is_some() {
                obj(vec![("refused", members[0].1.clone())])
            } else {
                return Err(ref_js(
                    "MalformedFixture",
                    obj(vec![("field", J::str(format!("cases[{index}].expect")))]),
                ));
            }
        } else {
            return Err(ref_js(
                "MalformedFixture",
                obj(vec![("field", J::str(format!("cases[{index}].expect")))]),
            ));
        };
        let mod_ref = match case.get("modulus").and_then(J::as_str) {
            Some(text) if resolved.contains_key(text) => text.to_string(),
            _ => {
                return Err(ref_js(
                    "UnknownModulusReference",
                    obj(vec![("field", J::str(format!("cases[{index}].modulus")))]),
                ));
            }
        };
        case.insert("modulus", J::str(resolved.get(&mod_ref).unwrap()));
        let dec = decode_request(&case)?;
        let rec = request_record(&dec);
        parsed_cases.push(obj(vec![
            ("id", J::str(case_id)),
            ("request", rec),
            ("expect", expect_norm),
        ]));
    }
    Ok(obj(vec![
        ("description", J::str(description)),
        ("cases", J::Arr(parsed_cases)),
    ]))
}

fn is_ident(text: &str) -> bool {
    !text.is_empty()
        && text
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
}

pub fn build_case_entry(case_id: &str, req_dec: &Decoded, expect: &J) -> R<J> {
    let req = request_record(req_dec);
    let expect_ok = matches!(expect, J::Str(s) if s == "ok");
    let expect_refused = if !expect_ok {
        expect.get("refused").and_then(J::as_str)
    } else {
        None
    };
    let entry = match execute_decoded(req_dec) {
        Ok(cert) => {
            if !expect_ok {
                return Err(ref_js(
                    "FixtureExpectationMismatch",
                    obj(vec![
                        ("id", J::str(case_id)),
                        ("expected", expect.clone()),
                        ("actual", J::str("ok")),
                    ]),
                ));
            }
            obj(vec![
                ("id", J::str(case_id)),
                ("request", req),
                ("status", J::str("ok")),
                ("certificate", cert),
            ])
        }
        Err(exc) => {
            if expect_ok {
                return Err(ref_js(
                    "FixtureExpectationMismatch",
                    obj(vec![
                        ("id", J::str(case_id)),
                        ("expected", J::str("ok")),
                        ("actual", J::str(&exc.code)),
                    ]),
                ));
            }
            if expect_refused != Some(exc.code.as_str()) {
                return Err(ref_js(
                    "FixtureExpectationMismatch",
                    obj(vec![
                        ("id", J::str(case_id)),
                        ("expected", J::str(expect_refused.unwrap_or(""))),
                        ("actual", J::str(&exc.code)),
                    ]),
                ));
            }
            obj(vec![
                ("id", J::str(case_id)),
                ("request", req),
                ("status", J::str("refused")),
                ("refusal", exc.as_json()),
            ])
        }
    };
    let digest = sha256_canonical(&entry);
    let mut entry = entry;
    entry.insert("digest", J::str(format!("sha256:{digest}")));
    Ok(entry)
}

fn summarize_entries(entries: &[J]) -> J {
    let mut ops: BTreeMap<String, i64> = BTreeMap::new();
    let mut refusal_codes: BTreeMap<String, i64> = BTreeMap::new();
    let mut kinds: BTreeMap<String, i64> = BTreeMap::new();
    let mut ok_count = 0i64;
    let mut refused_count = 0i64;
    for entry in entries {
        let op = entry
            .get("request")
            .and_then(|r| r.get("op"))
            .and_then(J::as_str)
            .unwrap_or("")
            .to_string();
        *ops.entry(op).or_insert(0) += 1;
        if entry.get("status").and_then(J::as_str) == Some("ok") {
            ok_count += 1;
            if let Some(kind) = entry
                .get("certificate")
                .and_then(|c| c.get("kind"))
                .and_then(J::as_str)
            {
                *kinds.entry(kind.to_string()).or_insert(0) += 1;
            }
        } else {
            refused_count += 1;
            if let Some(code) = entry
                .get("refusal")
                .and_then(|r| r.get("code"))
                .and_then(J::as_str)
            {
                *refusal_codes.entry(code.to_string()).or_insert(0) += 1;
            }
        }
    }
    let map_to_j = |map: BTreeMap<String, i64>| -> J {
        J::Obj(map.into_iter().map(|(k, v)| (k, J::Int(v))).collect())
    };
    obj(vec![
        ("cases", J::Int(entries.len() as i64)),
        ("ok", J::Int(ok_count)),
        ("refused", J::Int(refused_count)),
        ("ops", map_to_j(ops)),
        ("certificate_kinds", map_to_j(kinds)),
        ("refusal_codes", map_to_j(refusal_codes)),
    ])
}

pub fn build_report(root: &Path, fixture_rel: &str) -> R<J> {
    let fixture_path = if Path::new(fixture_rel).is_absolute() {
        PathBuf::from(fixture_rel)
    } else {
        root.join(fixture_rel)
    };
    let fixture_doc = load_json_strict(&fixture_path)?;
    let parsed = parse_fixture(&fixture_doc)?;
    let fixture_bytes = fs::read(&fixture_path).map_err(|error| {
        ref_js(
            "UnreadableFile",
            obj(vec![
                ("path", J::str(path_posix(&fixture_path))),
                ("error", J::str(error.to_string())),
            ]),
        )
    })?;
    let mut entries = Vec::new();
    for case in parsed.get("cases").and_then(J::as_arr).unwrap() {
        let dec = decode_request(case.get("request").unwrap())?;
        entries.push(build_case_entry(
            case.get("id").and_then(J::as_str).unwrap(),
            &dec,
            case.get("expect").unwrap(),
        )?);
    }
    let summary = summarize_entries(&entries);
    Ok(obj(vec![
        ("schema", J::str(SCHEMA_REPORT)),
        ("task", J::str(TASK)),
        ("receipt", J::str(RECEIPT_ID)),
        (
            "fixture",
            obj(vec![
                ("path", J::str(fixture_rel)),
                ("sha256", J::str(sha256_bytes(&fixture_bytes))),
                ("description", parsed.get("description").unwrap().clone()),
            ]),
        ),
        ("summary", summary),
        ("cases", J::Arr(entries)),
    ]))
}

pub fn verify_entry(entry: &J) -> R<()> {
    let entry = expect_keys(
        entry,
        &["id", "request", "status", "digest"],
        &["certificate", "refusal"],
        "entry",
    )?;
    if entry.get("id").and_then(J::as_str).is_none() {
        return Err(ref_js(
            "CertificateMalformed",
            obj(vec![("field", J::str("entry.id"))]),
        ));
    }
    let digest = entry.get("digest").and_then(J::as_str).unwrap_or("");
    if digest.len() != 71
        || !digest.starts_with("sha256:")
        || !digest[7..]
            .bytes()
            .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
    {
        return Err(ref_js(
            "DigestMismatch",
            obj(vec![
                ("field", J::str("entry.digest")),
                ("reason", J::str("malformed")),
            ]),
        ));
    }
    let payload = match entry {
        J::Obj(members) => J::Obj(
            members
                .iter()
                .filter(|(k, _)| k != "digest")
                .cloned()
                .collect(),
        ),
        _ => unreachable!(),
    };
    let expected = format!("sha256:{}", sha256_canonical(&payload));
    if digest != expected {
        return Err(ref_js(
            "DigestMismatch",
            obj(vec![
                ("field", J::str("entry.digest")),
                (
                    "entry",
                    J::str(entry.get("id").and_then(J::as_str).unwrap_or("")),
                ),
            ]),
        ));
    }
    let dec = decode_request(entry.get("request").unwrap())?;
    match entry.get("status").and_then(J::as_str) {
        Some("ok") => {
            if entry.get("certificate").is_none() || entry.get("refusal").is_some() {
                return Err(ref_js(
                    "CertificateMalformed",
                    obj(vec![("field", J::str("entry.status"))]),
                ));
            }
            verify_certificate(&dec, entry.get("certificate").unwrap())?;
        }
        Some("refused") => {
            if entry.get("refusal").is_none() || entry.get("certificate").is_some() {
                return Err(ref_js(
                    "CertificateMalformed",
                    obj(vec![("field", J::str("entry.status"))]),
                ));
            }
            let refusal = entry.get("refusal").unwrap();
            if refusal.as_obj().is_none() || refusal.get("code").is_none() {
                return Err(ref_js(
                    "CertificateMalformed",
                    obj(vec![("field", J::str("entry.refusal"))]),
                ));
            }
            match execute_decoded(&dec) {
                Err(exc) => {
                    if Some(&J::Str(exc.code.clone())) != refusal.get("code") {
                        return Err(ref_js(
                            "IdentityMismatch",
                            obj(vec![("field", J::str("entry.refusal.code"))]),
                        ));
                    }
                    if !json_eq(&exc.as_json(), refusal) {
                        return Err(ref_js(
                            "IdentityMismatch",
                            obj(vec![("field", J::str("entry.refusal.detail"))]),
                        ));
                    }
                }
                Ok(_) => {
                    return Err(ref_js(
                        "IdentityMismatch",
                        obj(vec![("field", J::str("entry.refusal.expected_refusal"))]),
                    ));
                }
            }
        }
        _ => {
            return Err(ref_js(
                "CertificateMalformed",
                obj(vec![("field", J::str("entry.status"))]),
            ));
        }
    }
    Ok(())
}

pub fn verify_report(report: &J, root: Option<&Path>) -> R<()> {
    let report = expect_keys(
        report,
        &["schema", "task", "receipt", "fixture", "summary", "cases"],
        &[],
        "report",
    )?;
    if report.get("schema").and_then(J::as_str) != Some(SCHEMA_REPORT) {
        let schema = report.get("schema").unwrap().clone();
        return Err(ref_js("UnsupportedSchema", obj(vec![("schema", schema)])));
    }
    if report.get("task").and_then(J::as_str) != Some(TASK)
        || report.get("receipt").and_then(J::as_str) != Some(RECEIPT_ID)
    {
        return Err(ref_js(
            "CertificateMalformed",
            obj(vec![("field", J::str("report.task"))]),
        ));
    }
    let fixture = expect_keys(
        report.get("fixture").unwrap(),
        &["path", "sha256", "description"],
        &[],
        "fixture",
    )?;
    let fixture_path = match fixture.get("path") {
        Some(J::Str(text)) if !text.is_empty() => text.clone(),
        _ => {
            return Err(ref_js(
                "CertificateMalformed",
                obj(vec![("field", J::str("fixture.path"))]),
            ));
        }
    };
    let fixture_sha = match fixture.get("sha256") {
        Some(J::Str(text))
            if text.len() == 64
                && text
                    .bytes()
                    .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase()) =>
        {
            text.clone()
        }
        _ => {
            return Err(ref_js(
                "CertificateMalformed",
                obj(vec![("field", J::str("fixture.sha256"))]),
            ));
        }
    };
    if let Some(root) = root {
        if fixture_path == DEFAULT_FIXTURE {
            let fixture_path = root.join(DEFAULT_FIXTURE);
            if fixture_path.is_file() {
                let actual = sha256_bytes(&fs::read(&fixture_path).map_err(|error| {
                    ref_js(
                        "UnreadableFile",
                        obj(vec![
                            ("path", J::str(path_posix(&fixture_path))),
                            ("error", J::str(error.to_string())),
                        ]),
                    )
                })?);
                if fixture_sha != actual {
                    return Err(ref_js(
                        "DigestMismatch",
                        obj(vec![("field", J::str("fixture.sha256"))]),
                    ));
                }
            }
        }
    }
    let cases = report
        .get("cases")
        .and_then(J::as_arr)
        .filter(|items| !items.is_empty())
        .ok_or_else(|| {
            ref_js(
                "CertificateMalformed",
                obj(vec![("field", J::str("cases"))]),
            )
        })?;
    let mut ids: Vec<String> = Vec::new();
    for entry in cases {
        verify_entry(entry)?;
        let id = entry
            .get("id")
            .and_then(J::as_str)
            .unwrap_or("")
            .to_string();
        if ids.contains(&id) {
            return Err(ref_js("DuplicateCaseId", obj(vec![("id", J::str(id))])));
        }
        ids.push(id);
    }
    let summary = expect_keys(
        report.get("summary").unwrap(),
        &[
            "cases",
            "ok",
            "refused",
            "ops",
            "certificate_kinds",
            "refusal_codes",
        ],
        &[],
        "summary",
    )?;
    let expected_summary = summarize_entries(cases);
    if !json_eq(summary, &expected_summary) {
        return Err(ref_js(
            "IdentityMismatch",
            obj(vec![("field", J::str("summary"))]),
        ));
    }
    Ok(())
}

// ---------- CLI ----------

fn print_result(value: &J) {
    print!("{}", canonical_pretty(value));
}

fn print_refusal(exc: &Refusal) {
    let detail = match &exc.detail {
        Some(detail) => canonical_json(detail),
        None => "null".to_string(),
    };
    eprintln!("modular_arith: REFUSED {} {}", exc.code, detail);
}

pub fn run_cli(argv: &[String]) -> i32 {
    let mut root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let mut check = false;
    let mut write_results: Option<String> = None;
    let mut command: Option<String> = None;
    let mut positionals: Vec<String> = Vec::new();
    let mut base: Option<String> = None;
    let mut radix_bits: Option<String> = None;
    let mut out: Option<String> = None;
    let mut i = 0usize;
    while i < argv.len() {
        let arg = &argv[i];
        match arg.as_str() {
            "--root" => {
                i += 1;
                if i >= argv.len() {
                    return 2;
                }
                root = PathBuf::from(&argv[i]);
            }
            "--check" => check = true,
            "--write-results" => {
                if i + 1 < argv.len() && !argv[i + 1].starts_with('-') {
                    i += 1;
                    write_results = Some(argv[i].clone());
                } else {
                    write_results = Some(DEFAULT_RESULTS.to_string());
                }
            }
            "--base" => {
                i += 1;
                if i >= argv.len() {
                    return 2;
                }
                base = Some(argv[i].clone());
            }
            "--radix-bits" => {
                i += 1;
                if i >= argv.len() {
                    return 2;
                }
                radix_bits = Some(argv[i].clone());
            }
            "--out" => {
                i += 1;
                if i >= argv.len() {
                    return 2;
                }
                out = Some(argv[i].clone());
            }
            other if other.starts_with('-') => {
                eprintln!("modular_arith: unrecognized arguments: {other}");
                return 2;
            }
            other => {
                if command.is_none() && ["run", "verify", "identify", "execute"].contains(&other) {
                    command = Some(other.to_string());
                } else {
                    positionals.push(other.to_string());
                }
            }
        }
        i += 1;
    }
    let root = fs::canonicalize(&root).unwrap_or_else(|_| root.clone());
    let guarded = |path: &Path| -> Result<(), Refusal> {
        if let Some(reason) = guard_path_reason(path) {
            return Err(ref_js(
                "ForbiddenInputPath",
                obj(vec![
                    ("reason", J::str(reason)),
                    ("path", J::str(path_posix(path))),
                ]),
            ));
        }
        Ok(())
    };
    let result = (|| -> R<i32> {
        if check {
            let built = build_report(&root, DEFAULT_FIXTURE)?;
            verify_report(&built, Some(&root))?;
            let expected_text = canonical_pretty(&built);
            let results_path = root.join(DEFAULT_RESULTS);
            guarded(&results_path)?;
            if !results_path.is_file() {
                return Err(ref_js(
                    "MissingFile",
                    obj(vec![("path", J::str(DEFAULT_RESULTS))]),
                ));
            }
            let committed = fs::read_to_string(&results_path).map_err(|error| {
                ref_js(
                    "UnreadableFile",
                    obj(vec![
                        ("path", J::str(DEFAULT_RESULTS)),
                        ("error", J::str(error.to_string())),
                    ]),
                )
            })?;
            if committed != expected_text {
                return Err(ref_js(
                    "StaleResults",
                    obj(vec![("path", J::str(DEFAULT_RESULTS))]),
                ));
            }
            let s = built.get("summary").unwrap();
            let cases = s.get("cases").and_then(J::as_i64).unwrap();
            let ok = s.get("ok").and_then(J::as_i64).unwrap();
            let refused = s.get("refused").and_then(J::as_i64).unwrap();
            let ops = s.get("ops").and_then(J::as_obj).unwrap().len();
            let kinds = s
                .get("certificate_kinds")
                .and_then(J::as_obj)
                .unwrap()
                .len();
            println!(
                "modular_arith: OK (cases={cases} ok={ok} refused={refused} ops={ops} kinds={kinds})"
            );
            return Ok(0);
        }
        if let Some(out_rel) = &write_results {
            let out_path = Path::new(out_rel);
            let out_path = if out_path.is_absolute() {
                out_path.to_path_buf()
            } else {
                root.join(out_path)
            };
            guarded(&out_path)?;
            let built = build_report(&root, DEFAULT_FIXTURE)?;
            verify_report(&built, Some(&root))?;
            py_json::write_text(&out_path, &canonical_pretty(&built)).map_err(|error| {
                ref_js(
                    "UnreadableFile",
                    obj(vec![
                        ("path", J::str(path_posix(&out_path))),
                        ("error", J::str(error)),
                    ]),
                )
            })?;
            println!("modular_arith: wrote {}", out_rel);
            return Ok(0);
        }
        match command.as_deref() {
            Some("run") => {
                let fixture_arg = positionals
                    .first()
                    .ok_or_else(|| ref_js("MissingFile", obj(vec![("path", J::str(""))])))?;
                let fixture_path = {
                    let p = Path::new(fixture_arg);
                    if p.is_absolute() {
                        p.to_path_buf()
                    } else {
                        root.join(p)
                    }
                };
                guarded(&fixture_path)?;
                let doc = load_json_strict(&fixture_path)?;
                let parsed = parse_fixture(&doc)?;
                let mut entries = Vec::new();
                for case in parsed.get("cases").and_then(J::as_arr).unwrap() {
                    let dec = decode_request(case.get("request").unwrap())?;
                    entries.push(build_case_entry(
                        case.get("id").and_then(J::as_str).unwrap(),
                        &dec,
                        case.get("expect").unwrap(),
                    )?);
                }
                let report = obj(vec![
                    ("schema", J::str(SCHEMA_REPORT)),
                    ("task", J::str(TASK)),
                    ("receipt", J::str(RECEIPT_ID)),
                    (
                        "fixture",
                        obj(vec![
                            ("path", J::str(fixture_arg)),
                            (
                                "sha256",
                                J::str(sha256_bytes(&fs::read(&fixture_path).map_err(
                                    |error| {
                                        ref_js(
                                            "UnreadableFile",
                                            obj(vec![
                                                ("path", J::str(path_posix(&fixture_path))),
                                                ("error", J::str(error.to_string())),
                                            ]),
                                        )
                                    },
                                )?)),
                            ),
                            ("description", parsed.get("description").unwrap().clone()),
                        ]),
                    ),
                    ("summary", summarize_entries(&entries)),
                    ("cases", J::Arr(entries)),
                ]);
                let text = canonical_pretty(&report);
                if let Some(out_arg) = &out {
                    let out_path = Path::new(out_arg);
                    let out_path = if out_path.is_absolute() {
                        out_path.to_path_buf()
                    } else {
                        root.join(out_path)
                    };
                    guarded(&out_path)?;
                    py_json::write_text(&out_path, &text).map_err(|error| {
                        ref_js(
                            "UnreadableFile",
                            obj(vec![
                                ("path", J::str(path_posix(&out_path))),
                                ("error", J::str(error)),
                            ]),
                        )
                    })?;
                } else {
                    print!("{text}");
                }
                Ok(0)
            }
            Some("verify") => {
                let report_arg = positionals
                    .first()
                    .ok_or_else(|| ref_js("MissingFile", obj(vec![("path", J::str(""))])))?;
                let report_path = Path::new(report_arg);
                let report_path = if report_path.is_absolute() {
                    report_path.to_path_buf()
                } else {
                    root.join(report_path)
                };
                let doc = load_json_strict(&report_path)?;
                verify_report(&doc, Some(&root))?;
                let s = doc.get("summary").unwrap();
                println!(
                    "modular_arith: verified cases={} ok={} refused={} sha256={}",
                    s.get("cases").and_then(J::as_i64).unwrap(),
                    s.get("ok").and_then(J::as_i64).unwrap(),
                    s.get("refused").and_then(J::as_i64).unwrap(),
                    sha256_canonical(&doc)
                );
                Ok(0)
            }
            Some("identify") => {
                let modulus = positionals
                    .first()
                    .ok_or_else(|| ref_js("MissingFile", obj(vec![("path", J::str(""))])))?;
                let p = parse_uint_owned(&J::Str(modulus.clone()), "modulus")?;
                let base = parse_base_owned(
                    &J::Str(base.clone().ok_or_else(|| {
                        ref_js("MalformedInteger", obj(vec![("field", J::str("base"))]))
                    })?),
                    "base",
                )?;
                let width = parse_small_int_owned(
                    &J::Str(radix_bits.clone().ok_or_else(|| {
                        ref_js(
                            "InputOutOfRange",
                            obj(vec![("field", J::str("radix_bits"))]),
                        )
                    })?),
                    "radix_bits",
                    1,
                    MAX_BITS,
                )?;
                let cert = identify_modulus(&p, &base, width)?;
                print_result(&cert);
                Ok(0)
            }
            Some("execute") => {
                let req_arg = positionals
                    .first()
                    .ok_or_else(|| ref_js("MissingFile", obj(vec![("path", J::str(""))])))?;
                let req_path = Path::new(req_arg);
                let req_path = if req_path.is_absolute() {
                    req_path.to_path_buf()
                } else {
                    root.join(req_path)
                };
                let req = load_json_strict(&req_path)?;
                match execute_request(&req) {
                    Ok(cert) => {
                        print_result(&obj(vec![("status", J::str("ok")), ("certificate", cert)]));
                        Ok(0)
                    }
                    Err(exc) => {
                        print_result(&obj(vec![
                            ("status", J::str("refused")),
                            ("refusal", exc.as_json()),
                        ]));
                        Ok(3)
                    }
                }
            }
            _ => {
                eprintln!("usage: modular_arith [--root DIR] [--check | --write-results [PATH]] {{run,verify,identify,execute}} ...");
                Ok(2)
            }
        }
    })();
    match result {
        Ok(code) => code,
        Err(exc) => {
            print_refusal(&exc);
            1
        }
    }
}

fn parse_uint_owned(value: &J, field: &str) -> R<BigInt> {
    parse_uint(value, field)
}
fn parse_base_owned(value: &J, field: &str) -> R<BigInt> {
    parse_base(value, field)
}
fn parse_small_int_owned(value: &J, field: &str, min: u64, max: u64) -> R<u64> {
    parse_small_int(value, field, min, max)
}

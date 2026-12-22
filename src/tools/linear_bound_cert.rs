//! Native port of `tools/linear_bound_cert.py` (T11.131.7c).
//!
//! Exact rational linear inequality bounds with Farkas multipliers, primal
//! witness, dual bound, unbounded rays, canonical certificate text with
//! SHA-256 payload digest, independent replay verifier, fixture report and
//! CLI. **Not on the verdict path.**

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Instant;

use crate::tools::big_math::{BigInt, BigRat};
use crate::tools::py_json::{self, guard_path_reason, JsonError, ParseOptions, J};
use crate::tools::sha256;

pub const TASK: &str = "T11.118.14";
pub const RECEIPT_ID: &str = "XCII.756";
pub const SCHEMA_CERT: &str = "tekmerion-linear-bound-cert/v1";
pub const CLAIM_CERT: &str = "claim=linear-inequality-bound";
pub const SCHEMA_SYSTEM: &str = "tekmerion-linear-bound-system/v1";
pub const CLAIM_SYSTEM: &str = "claim=linear-inequality-system";
pub const SCHEMA_FIXTURE: &str = "tekmerion.linear-bound-fixture/v1";
pub const SCHEMA_REPORT: &str = "tekmerion.linear-bound-report/v1";
pub const NATIVE_HEADER: &str = "tekmerion-native-arith-cert/v1";
pub const NATIVE_CLAIM: &str = "claim=scaled-linear-identity";
pub const DEFAULT_FIXTURE: &str = "research/fixtures/linear-bounds/cases.json";
pub const DEFAULT_RESULTS: &str = "research/receipts/xcii756-linear-bound-cert-results.json";
pub const MAX_ATOM_LEN: usize = 128;
pub const MAX_VARS: usize = 64;
pub const MAX_CONSTRAINTS: usize = 256;
pub const MAX_ITERATIONS: usize = 50000;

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

fn obj(members: Vec<(&str, J)>) -> J {
    J::obj(members)
}

fn refusal(code: &str, detail: J) -> R<()> {
    Err(ref_js(code, detail))
}

pub fn guard_path(path: &Path) -> R<()> {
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

fn load_json_strict(path: &Path) -> R<J> {
    guard_path(path)?;
    if !path.is_file() {
        return Err(ref_js(
            "MissingFile",
            obj(vec![("path", J::str(path_posix(path)))]),
        ));
    }
    let raw = fs::read(path).map_err(|error| {
        ref_js(
            "UnreadableFile",
            obj(vec![
                ("path", J::str(path_posix(path))),
                ("error", J::str(error.to_string())),
            ]),
        )
    })?;
    let text = std::str::from_utf8(&raw).map_err(|error| {
        ref_js(
            "UnreadableFile",
            obj(vec![
                ("path", J::str(path_posix(path))),
                ("error", J::str(error.to_string())),
            ]),
        )
    })?;
    if text.contains('\r') {
        return refusal("MalformedJson", obj(vec![("reason", J::str("crlf"))])).map(|_| J::Null);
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

fn canonical_json(value: &J) -> String {
    value.dumps_canonical(true)
}

pub fn canonical_pretty(value: &J) -> String {
    format!("{}\n", value.dumps_pretty(2, true, true))
}

fn sha256_bytes(data: &[u8]) -> String {
    sha256::hex(data)
}

fn sha256_canonical(value: &J) -> String {
    sha256_bytes(canonical_json(value).as_bytes())
}

fn expect_keys<'a>(value: &'a J, required: &[&str], optional: &[&str], label: &str) -> R<&'a J> {
    let Some(members) = value.as_obj() else {
        return Err(ref_js(
            "MalformedInput",
            obj(vec![
                ("field", J::str(label)),
                ("reason", J::str("not an object")),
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
            "MalformedInput",
            obj(vec![
                ("field", J::str(label)),
                ("missing", J::arr(missing.into_iter().map(J::Str).collect())),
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
            "MalformedInput",
            obj(vec![
                ("field", J::str(label)),
                ("extra", J::arr(extra.into_iter().map(J::Str).collect())),
            ]),
        ));
    }
    Ok(value)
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

fn frac_token(value: &BigRat) -> String {
    value.token()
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

fn parse_rat_token(token: &J, label: &str) -> R<BigRat> {
    let J::Str(text) = token else {
        return refusal(
            "Malformed",
            obj(vec![
                ("field", J::str(label)),
                ("reason", J::str("not a string")),
            ]),
        )
        .map(|_| BigRat::zero());
    };
    let Some((num_text, den_text)) = text.split_once('/') else {
        return refusal(
            "Malformed",
            obj(vec![("field", J::str(label)), ("token", J::str(text))]),
        )
        .map(|_| BigRat::zero());
    };
    if !is_canonical_int(num_text)
        || den_text.is_empty()
        || !den_text.bytes().all(|b| b.is_ascii_digit())
        || den_text.starts_with('0')
    {
        return refusal(
            "Malformed",
            obj(vec![("field", J::str(label)), ("token", J::str(text))]),
        )
        .map(|_| BigRat::zero());
    }
    let num = BigInt::from_decimal(num_text).unwrap();
    let den = BigInt::from_decimal(den_text).unwrap();
    if den <= BigInt::from_i64(0) {
        return refusal(
            "Malformed",
            obj(vec![("field", J::str(label)), ("token", J::str(text))]),
        )
        .map(|_| BigRat::zero());
    }
    let value = BigRat::new(num, den);
    if frac_token(&value) != *text {
        return refusal(
            "NonCanonical",
            obj(vec![
                ("field", J::str(label)),
                ("token", J::str(text)),
                ("canonical", J::str(frac_token(&value))),
            ]),
        )
        .map(|_| BigRat::zero());
    }
    Ok(value)
}

fn parse_uint_token(token: &J, label: &str) -> R<BigInt> {
    match token {
        J::Str(text) if is_canonical_uint(text) => Ok(BigInt::from_decimal(text).unwrap()),
        J::Str(text) => refusal(
            "Malformed",
            obj(vec![("field", J::str(label)), ("token", J::str(text))]),
        )
        .map(|_| BigInt::zero()),
        _ => refusal(
            "Malformed",
            obj(vec![("field", J::str(label)), ("token", token.clone())]),
        )
        .map(|_| BigInt::zero()),
    }
}

fn parse_atom(token: &J, label: &str) -> R<String> {
    let J::Str(text) = token else {
        return refusal(
            "Malformed",
            obj(vec![("field", J::str(label)), ("atom", token.clone())]),
        )
        .map(|_| String::new());
    };
    let mut chars = text.chars();
    let valid = matches!(chars.next(), Some(c) if c.is_ascii_alphabetic() || c == '_')
        && chars.all(|c| c.is_ascii_alphanumeric() || c == '_');
    if !valid || text.len() > MAX_ATOM_LEN {
        return refusal(
            "Malformed",
            obj(vec![("field", J::str(label)), ("atom", J::str(text))]),
        )
        .map(|_| String::new());
    }
    Ok(text.clone())
}

fn lhs_token(form: &BTreeMap<String, BigRat>) -> String {
    if form.is_empty() {
        return "0/1".to_string();
    }
    form.iter()
        .map(|(atom, value)| format!("{atom}={}", frac_token(value)))
        .collect::<Vec<_>>()
        .join(" ")
}

fn parse_lhs_tokens(
    tokens: &[String],
    vars_set: &BTreeSet<String>,
    label: &str,
) -> R<BTreeMap<String, BigRat>> {
    if tokens.is_empty() {
        return refusal(
            "Malformed",
            obj(vec![
                ("field", J::str(label)),
                ("reason", J::str("empty lhs")),
            ]),
        )
        .map(|_| BTreeMap::new());
    }
    if tokens.len() == 1 && tokens[0] == "0/1" {
        return Ok(BTreeMap::new());
    }
    let mut form = BTreeMap::new();
    let mut previous: Option<String> = None;
    for token in tokens {
        if token == "0/1" || !token.contains('=') {
            return refusal(
                "Malformed",
                obj(vec![("field", J::str(label)), ("token", J::str(token))]),
            )
            .map(|_| BTreeMap::new());
        }
        let pieces: Vec<&str> = token.split('=').collect();
        if pieces.len() != 2 {
            return refusal(
                "Malformed",
                obj(vec![("field", J::str(label)), ("token", J::str(token))]),
            )
            .map(|_| BTreeMap::new());
        }
        let atom = parse_atom(&J::Str(pieces[0].to_string()), label)?;
        if !vars_set.contains(&atom) {
            return refusal(
                "Malformed",
                obj(vec![
                    ("field", J::str(label)),
                    ("reason", J::str("undeclared variable")),
                    ("atom", J::str(&atom)),
                ]),
            )
            .map(|_| BTreeMap::new());
        }
        if let Some(prev) = &previous {
            if atom <= *prev {
                return refusal(
                    "NonCanonical",
                    obj(vec![
                        ("field", J::str(label)),
                        ("reason", J::str("atoms not ascending/unique")),
                        ("atom", J::str(&atom)),
                    ]),
                )
                .map(|_| BTreeMap::new());
            }
        }
        previous = Some(atom.clone());
        let coeff = parse_rat_token(&J::Str(pieces[1].to_string()), &format!("{label}.{atom}"))?;
        if coeff.is_zero() {
            return refusal(
                "NonCanonical",
                obj(vec![
                    ("field", J::str(label)),
                    ("reason", J::str("zero coefficient must be omitted")),
                    ("atom", J::str(&atom)),
                ]),
            )
            .map(|_| BTreeMap::new());
        }
        form.insert(atom, coeff);
    }
    Ok(form)
}

fn check_lf_document(text: &str, min_lines: usize) -> R<Vec<String>> {
    let malformed = |line: usize, detail: &str| -> Refusal {
        ref_js(
            "Malformed",
            obj(vec![
                ("line", J::Int(line as i64)),
                ("detail", J::str(detail)),
            ]),
        )
    };
    if text.is_empty() {
        return Err(malformed(1, "empty input"));
    }
    if text.contains('\r') {
        return Err(malformed(1, "carriage return is not permitted (LF only)"));
    }
    if !text.ends_with('\n') {
        return Err(malformed(1, "missing trailing newline"));
    }
    let body = &text[..text.len() - 1];
    if body.contains("\n\n") {
        return Err(malformed(1, "blank line is not permitted"));
    }
    let lines: Vec<String> = body.split('\n').map(|s| s.to_string()).collect();
    if lines.len() < min_lines {
        return Err(malformed(lines.len(), "too few lines"));
    }
    for (index, line) in lines.iter().enumerate() {
        let number = index + 1;
        if line.is_empty() {
            return Err(malformed(number, "empty line"));
        }
        if line.contains('\t')
            || line.contains("  ")
            || line.starts_with(' ')
            || line.ends_with(' ')
        {
            return Err(malformed(number, "non-canonical whitespace"));
        }
    }
    Ok(lines)
}

fn build_vars_line(vars_list: &[String]) -> String {
    format!("vars={}", vars_list.join(" "))
}

fn parse_vars_line(line: &str, number: usize) -> R<Vec<String>> {
    if !line.starts_with("vars=") {
        return refusal(
            "Malformed",
            obj(vec![
                ("line", J::Int(number as i64)),
                ("detail", J::str("expected vars=<atom> ...")),
            ]),
        )
        .map(|_| Vec::new());
    }
    let raw = &line[5..];
    if raw.is_empty() {
        return refusal(
            "Malformed",
            obj(vec![
                ("line", J::Int(number as i64)),
                ("detail", J::str("empty variable list")),
            ]),
        )
        .map(|_| Vec::new());
    }
    let tokens: Vec<String> = raw.split(' ').map(|s| s.to_string()).collect();
    let mut atoms = Vec::new();
    for tok in &tokens {
        atoms.push(parse_atom(&J::Str(tok.clone()), &format!("line {number}"))?);
    }
    if atoms.len() > MAX_VARS {
        return refusal(
            "InputTooLarge",
            obj(vec![
                ("field", J::str("vars")),
                ("count", J::Int(atoms.len() as i64)),
                ("max", J::Int(MAX_VARS as i64)),
            ]),
        )
        .map(|_| Vec::new());
    }
    let mut sorted = atoms.clone();
    sorted.sort();
    sorted.dedup();
    if sorted != atoms {
        return refusal(
            "NonCanonical",
            obj(vec![
                ("line", J::Int(number as i64)),
                ("detail", J::str("variables must be sorted and unique")),
            ]),
        )
        .map(|_| Vec::new());
    }
    Ok(atoms)
}

#[derive(Debug, Clone)]
struct Constraint {
    id: String,
    form: BTreeMap<String, BigRat>,
    rhs: BigRat,
}

fn parse_constraint_line(
    line: &str,
    number: usize,
    kind: &str,
    index: usize,
    vars_set: &BTreeSet<String>,
) -> R<Constraint> {
    let prefix = if kind == "equality" {
        format!("equality=e{index} ")
    } else {
        format!("inequality=i{index} ")
    };
    if !line.starts_with(&prefix) {
        return refusal(
            "Malformed",
            obj(vec![
                ("line", J::Int(number as i64)),
                ("detail", J::str(format!("expected {prefix:?}"))),
            ]),
        )
        .map(|_| unreachable!());
    }
    let rest = &line[prefix.len()..];
    let separator = if kind == "equality" { " = " } else { " <= " };
    if rest.matches(separator).count() != 1 {
        return refusal(
            "Malformed",
            obj(vec![
                ("line", J::Int(number as i64)),
                ("detail", J::str(format!("expected single {separator:?}"))),
            ]),
        )
        .map(|_| unreachable!());
    }
    let (left, right) = rest.split_once(separator).unwrap();
    let left_tokens: Vec<String> = left.split(' ').map(|s| s.to_string()).collect();
    let form = parse_lhs_tokens(&left_tokens, vars_set, &format!("line {number}"))?;
    let rhs = parse_rat_token(&J::Str(right.to_string()), &format!("line {number}.rhs"))?;
    Ok(Constraint {
        id: if kind == "equality" {
            format!("e{index}")
        } else {
            format!("i{index}")
        },
        form,
        rhs,
    })
}

#[derive(Debug, Clone)]
pub struct BoundSystem {
    vars: Vec<String>,
    equalities: Vec<Constraint>,
    inequalities: Vec<Constraint>,
    target_form: BTreeMap<String, BigRat>,
    target_rhs: BigRat,
}

impl BoundSystem {
    fn vars_set(&self) -> BTreeSet<String> {
        self.vars.iter().cloned().collect()
    }
}

fn system_lines(system: &BoundSystem) -> Vec<String> {
    let mut lines = vec![
        SCHEMA_SYSTEM.to_string(),
        CLAIM_SYSTEM.to_string(),
        build_vars_line(&system.vars),
        format!("equalities={}", system.equalities.len()),
    ];
    for item in &system.equalities {
        lines.push(format!(
            "equality={} {} = {}",
            item.id,
            lhs_token(&item.form),
            frac_token(&item.rhs)
        ));
    }
    lines.push(format!("inequalities={}", system.inequalities.len()));
    for item in &system.inequalities {
        lines.push(format!(
            "inequality={} {} <= {}",
            item.id,
            lhs_token(&item.form),
            frac_token(&item.rhs)
        ));
    }
    lines.push(format!(
        "target {} <= {}",
        lhs_token(&system.target_form),
        frac_token(&system.target_rhs)
    ));
    lines
}

pub fn parse_system_text(text: &str) -> R<BoundSystem> {
    let lines = check_lf_document(text, 5)?;
    if lines[0] != SCHEMA_SYSTEM {
        return refusal("UnsupportedHeader", obj(vec![("found", J::str(&lines[0]))]))
            .map(|_| unreachable!());
    }
    if lines[1] != CLAIM_SYSTEM {
        return refusal("UnsupportedClaim", obj(vec![("found", J::str(&lines[1]))]))
            .map(|_| unreachable!());
    }
    let vars_list = parse_vars_line(&lines[2], 3)?;
    let vars_set: BTreeSet<String> = vars_list.iter().cloned().collect();
    if !lines[3].starts_with("equalities=") {
        return refusal(
            "Malformed",
            obj(vec![
                ("line", J::Int(4)),
                ("detail", J::str("expected equalities=<n>")),
            ]),
        )
        .map(|_| unreachable!());
    }
    let m_big = parse_uint_token(&J::Str(lines[3][11..].to_string()), "line 4")?;
    if m_big > BigInt::from_i64(MAX_CONSTRAINTS as i64) {
        return refusal(
            "InputTooLarge",
            obj(vec![
                ("field", J::str("equalities")),
                ("count", J::big(&m_big)),
                ("max", J::Int(MAX_CONSTRAINTS as i64)),
            ]),
        )
        .map(|_| unreachable!());
    }
    let m = m_big.to_u64().unwrap() as usize;
    let mut cursor = 4usize;
    if lines.len() < cursor + m + 2 {
        return refusal(
            "Malformed",
            obj(vec![
                ("line", J::Int(lines.len() as i64)),
                ("detail", J::str("truncated system")),
            ]),
        )
        .map(|_| unreachable!());
    }
    let mut equalities = Vec::new();
    for i in 0..m {
        equalities.push(parse_constraint_line(
            &lines[cursor],
            cursor + 1,
            "equality",
            i,
            &vars_set,
        )?);
        cursor += 1;
    }
    if !lines[cursor].starts_with("inequalities=") {
        return refusal(
            "Malformed",
            obj(vec![
                ("line", J::Int(cursor as i64 + 1)),
                ("detail", J::str("expected inequalities=<n>")),
            ]),
        )
        .map(|_| unreachable!());
    }
    let k_big = parse_uint_token(
        &J::Str(lines[cursor][13..].to_string()),
        &format!("line {}", cursor + 1),
    )?;
    if k_big > BigInt::from_i64(MAX_CONSTRAINTS as i64) {
        return refusal(
            "InputTooLarge",
            obj(vec![
                ("field", J::str("inequalities")),
                ("count", J::big(&k_big)),
                ("max", J::Int(MAX_CONSTRAINTS as i64)),
            ]),
        )
        .map(|_| unreachable!());
    }
    let k = k_big.to_u64().unwrap() as usize;
    cursor += 1;
    if lines.len() < cursor + k + 1 {
        return refusal(
            "Malformed",
            obj(vec![
                ("line", J::Int(lines.len() as i64)),
                ("detail", J::str("truncated inequalities")),
            ]),
        )
        .map(|_| unreachable!());
    }
    let mut inequalities = Vec::new();
    for j in 0..k {
        inequalities.push(parse_constraint_line(
            &lines[cursor],
            cursor + 1,
            "inequality",
            j,
            &vars_set,
        )?);
        cursor += 1;
    }
    let target_line = &lines[cursor];
    cursor += 1;
    if !target_line.starts_with("target ") {
        return refusal(
            "Malformed",
            obj(vec![
                ("line", J::Int(cursor as i64)),
                ("detail", J::str("expected target <lhs> <= <rhs>")),
            ]),
        )
        .map(|_| unreachable!());
    }
    let rest = &target_line[7..];
    if rest.matches(" <= ").count() != 1 {
        return refusal(
            "Malformed",
            obj(vec![
                ("line", J::Int(cursor as i64)),
                ("detail", J::str("target must contain single ' <= '")),
            ]),
        )
        .map(|_| unreachable!());
    }
    let (left, right) = rest.split_once(" <= ").unwrap();
    let left_tokens: Vec<String> = left.split(' ').map(|s| s.to_string()).collect();
    let target_form = parse_lhs_tokens(&left_tokens, &vars_set, &format!("line {cursor}"))?;
    let target_rhs = parse_rat_token(&J::Str(right.to_string()), &format!("line {cursor}.rhs"))?;
    if cursor != lines.len() {
        return refusal(
            "Malformed",
            obj(vec![
                ("line", J::Int(cursor as i64 + 1)),
                ("detail", J::str("unexpected trailing lines")),
            ]),
        )
        .map(|_| unreachable!());
    }
    let system = BoundSystem {
        vars: vars_list,
        equalities,
        inequalities,
        target_form,
        target_rhs,
    };
    let rendered = format!("{}\n", system_lines(&system).join("\n"));
    if rendered != text {
        return refusal(
            "NonCanonical",
            obj(vec![("detail", J::str("system text is not canonical"))]),
        )
        .map(|_| unreachable!());
    }
    Ok(system)
}

// ---------- Exact rational LP / simplex ----------

struct LpStats {
    rows: usize,
    cols: usize,
    pivots: u64,
}

impl LpStats {
    fn to_j(&self) -> J {
        obj(vec![
            ("rows", J::Int(self.rows as i64)),
            ("cols", J::Int(self.cols as i64)),
            ("pivots", J::Int(self.pivots as i64)),
        ])
    }
}

fn lp_feasible(
    matrix: &[Vec<BigRat>],
    rhs: &[BigRat],
    ncols: usize,
) -> R<(Option<Vec<BigRat>>, LpStats)> {
    let m = matrix.len();
    let mut stats = LpStats {
        rows: m,
        cols: ncols,
        pivots: 0,
    };
    if rhs.len() != m {
        return refusal(
            "SolverFailure",
            obj(vec![("detail", J::str("matrix/rhs row mismatch"))]),
        )
        .map(|_| unreachable!());
    }
    if m == 0 {
        return Ok((Some(vec![BigRat::zero(); ncols]), stats));
    }
    let total = ncols + m;
    let mut t: Vec<Vec<BigRat>> = Vec::with_capacity(m);
    for i in 0..m {
        if matrix[i].len() != ncols {
            return refusal(
                "SolverFailure",
                obj(vec![("detail", J::str("matrix column mismatch"))]),
            )
            .map(|_| unreachable!());
        }
        let mut row = matrix[i].clone();
        let mut value = rhs[i].clone();
        if value.is_negative() {
            row = row.iter().map(|x| x.neg()).collect();
            value = value.neg();
        }
        // basis_row = row + identity column i + [value]
        let mut basis_row = row;
        for j in 0..m {
            basis_row.push(if j == i {
                BigRat::one()
            } else {
                BigRat::zero()
            });
        }
        basis_row.push(value);
        t.push(basis_row);
    }
    let mut obj_row: Vec<BigRat> = vec![BigRat::zero(); total];
    for j in 0..ncols {
        let mut sum = BigRat::zero();
        for i in 0..m {
            sum = sum.add(&t[i][j]);
        }
        obj_row[j] = sum.neg();
    }
    for j in ncols..total {
        let mut sum = BigRat::zero();
        for i in 0..m {
            sum = sum.add(&t[i][j]);
        }
        obj_row[j] = BigRat::one().sub(&sum);
    }
    let mut basis: Vec<usize> = (0..m).map(|i| ncols + i).collect();
    let mut iterations = 0usize;
    loop {
        let mut enter: Option<usize> = None;
        for j in 0..total {
            if obj_row[j].is_negative() {
                enter = Some(j);
                break;
            }
        }
        let Some(enter) = enter else {
            break;
        };
        iterations += 1;
        if iterations > MAX_ITERATIONS {
            return refusal(
                "Exhausted",
                obj(vec![
                    ("stage", J::str("simplex")),
                    ("max_iterations", J::Int(MAX_ITERATIONS as i64)),
                ]),
            )
            .map(|_| unreachable!());
        }
        let mut leave: Option<usize> = None;
        let mut best: Option<BigRat> = None;
        for i in 0..m {
            let coeff = &t[i][enter];
            if *coeff > BigRat::zero() {
                let theta = t[i][total].div(coeff);
                let take = match (&leave, &best) {
                    (None, _) | (_, None) => true,
                    (Some(leave_i), Some(best_theta)) => {
                        theta < *best_theta || (theta == *best_theta && basis[i] < basis[*leave_i])
                    }
                };
                if take {
                    best = Some(theta);
                    leave = Some(i);
                }
            }
        }
        let Some(leave) = leave else {
            return refusal(
                "SolverFailure",
                obj(vec![
                    ("stage", J::str("ratio-test")),
                    ("entering", J::Int(enter as i64)),
                ]),
            )
            .map(|_| unreachable!());
        };
        stats.pivots += 1;
        let pivot = t[leave][enter].clone();
        for x in t[leave].iter_mut() {
            *x = x.div(&pivot);
        }
        for i in 0..m {
            if i == leave {
                continue;
            }
            let factor = t[i][enter].clone();
            if !factor.is_zero() {
                let pivot_row = t[leave].clone();
                for j in 0..=total {
                    t[i][j] = t[i][j].sub(&factor.mul(&pivot_row[j]));
                }
            }
        }
        let factor = obj_row[enter].clone();
        if !factor.is_zero() {
            let pivot_row = t[leave].clone();
            for j in 0..total {
                obj_row[j] = obj_row[j].sub(&factor.mul(&pivot_row[j]));
            }
        }
        basis[leave] = enter;
    }
    let mut value = BigRat::zero();
    for i in 0..m {
        if basis[i] >= ncols {
            value = value.add(&t[i][total]);
        }
    }
    if !value.is_zero() {
        return Ok((None, stats));
    }
    let mut z = vec![BigRat::zero(); ncols];
    for i in 0..m {
        if basis[i] < ncols {
            z[basis[i]] = t[i][total].clone();
        }
    }
    for entry in &z {
        if entry.is_negative() {
            return refusal(
                "SolverFailure",
                obj(vec![("detail", J::str("negative variable in solution"))]),
            )
            .map(|_| unreachable!());
        }
    }
    for i in 0..m {
        let mut lhs = BigRat::zero();
        for j in 0..ncols {
            lhs = lhs.add(&matrix[i][j].mul(&z[j]));
        }
        if lhs != rhs[i] {
            return refusal(
                "SolverFailure",
                obj(vec![
                    ("detail", J::str("replayed primal equation mismatch")),
                    ("row", J::Int(i as i64)),
                ]),
            )
            .map(|_| unreachable!());
        }
    }
    Ok((Some(z), stats))
}

fn cardinality(system: &BoundSystem) -> (usize, usize, usize) {
    (
        system.vars.len(),
        system.equalities.len(),
        system.inequalities.len(),
    )
}

fn eq_matrix(system: &BoundSystem) -> Vec<Vec<BigRat>> {
    system
        .equalities
        .iter()
        .map(|item| {
            system
                .vars
                .iter()
                .map(|var| item.form.get(var).cloned().unwrap_or_else(BigRat::zero))
                .collect()
        })
        .collect()
}

fn ineq_matrix(system: &BoundSystem) -> Vec<Vec<BigRat>> {
    system
        .inequalities
        .iter()
        .map(|item| {
            system
                .vars
                .iter()
                .map(|var| item.form.get(var).cloned().unwrap_or_else(BigRat::zero))
                .collect()
        })
        .collect()
}

fn rhs_vectors(system: &BoundSystem) -> (Vec<BigRat>, Vec<BigRat>) {
    (
        system.equalities.iter().map(|i| i.rhs.clone()).collect(),
        system.inequalities.iter().map(|i| i.rhs.clone()).collect(),
    )
}

fn find_primal_witness(system: &BoundSystem) -> R<(Option<BTreeMap<String, BigRat>>, J)> {
    let (n, m, k) = cardinality(system);
    let a = eq_matrix(system);
    let c = ineq_matrix(system);
    let (b, d) = rhs_vectors(system);
    let ncols = 2 * n + k;
    let mut matrix = Vec::new();
    let mut rhs = Vec::new();
    for i in 0..m {
        let mut row = a[i].clone();
        row.extend(a[i].iter().map(|x| x.neg()));
        row.extend((0..k).map(|_| BigRat::zero()));
        matrix.push(row);
        rhs.push(b[i].clone());
    }
    for j in 0..k {
        let mut row = c[j].clone();
        row.extend(c[j].iter().map(|x| x.neg()));
        row.extend((0..k).map(|_| BigRat::zero()));
        row[2 * n + j] = BigRat::one();
        matrix.push(row);
        rhs.push(d[j].clone());
    }
    let (z, stats) = lp_feasible(&matrix, &rhs, ncols)?;
    let out_stats = obj(vec![("primal", stats.to_j())]);
    let Some(z) = z else {
        return Ok((None, out_stats));
    };
    let mut witness = BTreeMap::new();
    for i in 0..n {
        witness.insert(system.vars[i].clone(), z[i].sub(&z[n + i]));
    }
    Ok((Some(witness), out_stats))
}

struct FarkasResult {
    lambda: BTreeMap<String, BigRat>,
    mu: BTreeMap<String, BigRat>,
}

fn find_farkas_infeasibility(system: &BoundSystem) -> R<(Option<FarkasResult>, J)> {
    let (n, m, k) = cardinality(system);
    let a = eq_matrix(system);
    let c = ineq_matrix(system);
    let (b, d) = rhs_vectors(system);
    let ncols = 2 * m + k + 1;
    let mut matrix = Vec::new();
    let mut rhs = Vec::new();
    for v in 0..n {
        let mut row = vec![BigRat::zero(); ncols];
        for i in 0..m {
            row[i] = a[i][v].clone();
            row[m + i] = a[i][v].neg();
        }
        for j in 0..k {
            row[2 * m + j] = c[j][v].clone();
        }
        matrix.push(row);
        rhs.push(BigRat::zero());
    }
    let mut row = vec![BigRat::zero(); ncols];
    for i in 0..m {
        row[i] = b[i].clone();
        row[m + i] = b[i].neg();
    }
    for j in 0..k {
        row[2 * m + j] = d[j].clone();
    }
    row[2 * m + k] = BigRat::one();
    matrix.push(row);
    rhs.push(BigRat::from_i64(-1));
    let (z, stats) = lp_feasible(&matrix, &rhs, ncols)?;
    let out_stats = obj(vec![("farkas", stats.to_j())]);
    let Some(z) = z else {
        return Ok((None, out_stats));
    };
    let mut lambda = BTreeMap::new();
    for i in 0..m {
        lambda.insert(format!("e{i}"), z[i].sub(&z[m + i]));
    }
    let mut mu = BTreeMap::new();
    for j in 0..k {
        mu.insert(format!("i{j}"), z[2 * m + j].clone());
    }
    Ok((Some(FarkasResult { lambda, mu }), out_stats))
}

fn find_dual_bound(system: &BoundSystem) -> R<(Option<(Vec<BigRat>, Vec<BigRat>, BigRat)>, J)> {
    let (n, m, k) = cardinality(system);
    let a = eq_matrix(system);
    let c = ineq_matrix(system);
    let (b, d) = rhs_vectors(system);
    let q: Vec<BigRat> = system
        .vars
        .iter()
        .map(|var| {
            system
                .target_form
                .get(var)
                .cloned()
                .unwrap_or_else(BigRat::zero)
        })
        .collect();
    let u = system.target_rhs.clone();
    let ncols = 2 * m + k + 1;
    let mut matrix = Vec::new();
    let mut rhs = Vec::new();
    for v in 0..n {
        let mut row = vec![BigRat::zero(); ncols];
        for i in 0..m {
            row[i] = a[i][v].clone();
            row[m + i] = a[i][v].neg();
        }
        for j in 0..k {
            row[2 * m + j] = c[j][v].clone();
        }
        matrix.push(row);
        rhs.push(q[v].clone());
    }
    let mut row = vec![BigRat::zero(); ncols];
    for i in 0..m {
        row[i] = b[i].clone();
        row[m + i] = b[i].neg();
    }
    for j in 0..k {
        row[2 * m + j] = d[j].clone();
    }
    row[2 * m + k] = BigRat::one();
    matrix.push(row);
    rhs.push(u);
    let (z, stats) = lp_feasible(&matrix, &rhs, ncols)?;
    let out_stats = obj(vec![("dual", stats.to_j())]);
    let Some(z) = z else {
        return Ok((None, out_stats));
    };
    let lambdas: Vec<BigRat> = (0..m).map(|i| z[i].sub(&z[m + i])).collect();
    let mus: Vec<BigRat> = (0..k).map(|j| z[2 * m + j].clone()).collect();
    let slack = z[2 * m + k].clone();
    Ok((Some((lambdas, mus, slack)), out_stats))
}

fn find_unbounded_ray(system: &BoundSystem) -> R<(Option<BTreeMap<String, BigRat>>, J)> {
    let (n, m, k) = cardinality(system);
    let a = eq_matrix(system);
    let c = ineq_matrix(system);
    let q: Vec<BigRat> = system
        .vars
        .iter()
        .map(|var| {
            system
                .target_form
                .get(var)
                .cloned()
                .unwrap_or_else(BigRat::zero)
        })
        .collect();
    let ncols = 2 * n + k + 1;
    let mut matrix = Vec::new();
    let mut rhs = Vec::new();
    for i in 0..m {
        let mut row = a[i].clone();
        row.extend(a[i].iter().map(|x| x.neg()));
        row.extend((0..k).map(|_| BigRat::zero()));
        row.push(BigRat::zero());
        matrix.push(row);
        rhs.push(BigRat::zero());
    }
    for j in 0..k {
        let mut row = c[j].clone();
        row.extend(c[j].iter().map(|x| x.neg()));
        row.extend((0..k).map(|_| BigRat::zero()));
        row[2 * n + j] = BigRat::one();
        row.push(BigRat::zero());
        matrix.push(row);
        rhs.push(BigRat::zero());
    }
    let mut row = q.clone();
    row.extend(q.iter().map(|x| x.neg()));
    row.extend((0..k).map(|_| BigRat::zero()));
    row.push(BigRat::from_i64(-1));
    matrix.push(row);
    rhs.push(BigRat::one());
    let (z, stats) = lp_feasible(&matrix, &rhs, ncols)?;
    let out_stats = obj(vec![("ray", stats.to_j())]);
    let Some(z) = z else {
        return Ok((None, out_stats));
    };
    let mut ray = BTreeMap::new();
    for i in 0..n {
        ray.insert(system.vars[i].clone(), z[i].sub(&z[n + i]));
    }
    Ok((Some(ray), out_stats))
}

fn assignment_dot(form: &BTreeMap<String, BigRat>, values: &BTreeMap<String, BigRat>) -> BigRat {
    let mut total = BigRat::zero();
    for (atom, coeff) in form {
        let value = values.get(atom).cloned().unwrap_or_else(BigRat::zero);
        total = total.add(&coeff.mul(&value));
    }
    total
}

fn verify_witness(system: &BoundSystem, witness: &BTreeMap<String, BigRat>) -> R<()> {
    for item in &system.equalities {
        let got = assignment_dot(&item.form, witness);
        if got != item.rhs {
            return refusal(
                "WitnessViolation",
                obj(vec![
                    ("relation", J::str(&item.id)),
                    ("kind", J::str("equality")),
                    ("lhs", J::str(frac_token(&got))),
                    ("rhs", J::str(frac_token(&item.rhs))),
                ]),
            )
            .map(|_| ());
        }
    }
    for item in &system.inequalities {
        let got = assignment_dot(&item.form, witness);
        if got > item.rhs {
            return refusal(
                "WitnessViolation",
                obj(vec![
                    ("relation", J::str(&item.id)),
                    ("kind", J::str("inequality")),
                    ("lhs", J::str(frac_token(&got))),
                    ("rhs", J::str(frac_token(&item.rhs))),
                ]),
            )
            .map(|_| ());
        }
    }
    Ok(())
}

fn verify_multipliers(system: &BoundSystem, lambdas: &[BigRat], mus: &[BigRat]) -> R<BigRat> {
    let m = system.equalities.len();
    let k = system.inequalities.len();
    if lambdas.len() != m || mus.len() != k {
        return refusal(
            "Malformed",
            obj(vec![("detail", J::str("multiplier count mismatch"))]),
        )
        .map(|_| BigRat::zero());
    }
    for (j, mu) in mus.iter().enumerate() {
        if mu.is_negative() {
            return refusal(
                "NegativeMultiplier",
                obj(vec![
                    ("id", J::str(format!("i{j}"))),
                    ("value", J::str(frac_token(mu))),
                ]),
            )
            .map(|_| BigRat::zero());
        }
    }
    for var in &system.vars {
        let mut computed = BigRat::zero();
        for (i, item) in system.equalities.iter().enumerate() {
            if let Some(coeff) = item.form.get(var) {
                computed = computed.add(&lambdas[i].mul(coeff));
            }
        }
        for (j, item) in system.inequalities.iter().enumerate() {
            if let Some(coeff) = item.form.get(var) {
                computed = computed.add(&mus[j].mul(coeff));
            }
        }
        let expected = system
            .target_form
            .get(var)
            .cloned()
            .unwrap_or_else(BigRat::zero);
        if computed != expected {
            return refusal(
                "CoefficientMismatch",
                obj(vec![
                    ("variable", J::str(var)),
                    ("computed", J::str(frac_token(&computed))),
                    ("expected", J::str(frac_token(&expected))),
                ]),
            )
            .map(|_| BigRat::zero());
        }
    }
    let mut derived = BigRat::zero();
    for (i, item) in system.equalities.iter().enumerate() {
        derived = derived.add(&lambdas[i].mul(&item.rhs));
    }
    for (j, item) in system.inequalities.iter().enumerate() {
        derived = derived.add(&mus[j].mul(&item.rhs));
    }
    if derived > system.target_rhs {
        return refusal(
            "BoundViolation",
            obj(vec![
                ("derived", J::str(frac_token(&derived))),
                ("target", J::str(frac_token(&system.target_rhs))),
            ]),
        )
        .map(|_| BigRat::zero());
    }
    Ok(derived)
}

fn certificate_payload(
    system: &BoundSystem,
    witness: &BTreeMap<String, BigRat>,
    lambdas: &[BigRat],
    mus: &[BigRat],
) -> String {
    let body = system_lines(system);
    let mut lines = vec![
        SCHEMA_CERT.to_string(),
        CLAIM_CERT.to_string(),
        build_vars_line(&system.vars),
        format!(
            "witness {}",
            system
                .vars
                .iter()
                .map(|var| format!("{var}={}", frac_token(witness.get(var).unwrap())))
                .collect::<Vec<_>>()
                .join(" ")
        ),
    ];
    lines.extend(body.into_iter().skip(3));
    for (i, value) in lambdas.iter().enumerate() {
        lines.push(format!("lambda=e{i} {}", frac_token(value)));
    }
    for (j, value) in mus.iter().enumerate() {
        lines.push(format!("mu=i{j} {}", frac_token(value)));
    }
    format!("{}\n", lines.join("\n"))
}

fn certificate_text(
    system: &BoundSystem,
    witness: &BTreeMap<String, BigRat>,
    lambdas: &[BigRat],
    mus: &[BigRat],
) -> String {
    let payload = certificate_payload(system, witness, lambdas, mus);
    let digest = sha256_bytes(payload.as_bytes());
    format!("{payload}digest=sha256:{digest}\n")
}

fn parse_witness_line(
    line: &str,
    number: usize,
    vars_list: &[String],
) -> R<BTreeMap<String, BigRat>> {
    if !line.starts_with("witness ") {
        return refusal(
            "Malformed",
            obj(vec![
                ("line", J::Int(number as i64)),
                ("detail", J::str("expected witness <atom=rat> ...")),
            ]),
        )
        .map(|_| BTreeMap::new());
    }
    let tokens: Vec<&str> = line[8..].split(' ').collect();
    if tokens.len() != vars_list.len() {
        return refusal(
            "Malformed",
            obj(vec![
                ("line", J::Int(number as i64)),
                ("detail", J::str("witness must assign every variable")),
            ]),
        )
        .map(|_| BTreeMap::new());
    }
    let mut witness = BTreeMap::new();
    for (token, expected_atom) in tokens.iter().zip(vars_list.iter()) {
        let Some((atom_token, rat_token)) = token.split_once('=') else {
            return refusal(
                "Malformed",
                obj(vec![
                    ("line", J::Int(number as i64)),
                    ("token", J::str(*token)),
                ]),
            )
            .map(|_| BTreeMap::new());
        };
        let atom = parse_atom(&J::Str(atom_token.to_string()), &format!("line {number}"))?;
        if atom != *expected_atom {
            return refusal(
                "NonCanonical",
                obj(vec![
                    ("line", J::Int(number as i64)),
                    ("detail", J::str("witness atoms must follow vars order")),
                    ("atom", J::str(&atom)),
                ]),
            )
            .map(|_| BTreeMap::new());
        }
        let value = parse_rat_token(
            &J::Str(rat_token.to_string()),
            &format!("line {number}.{atom}"),
        )?;
        witness.insert(atom, value);
    }
    Ok(witness)
}

struct ParsedCertificate {
    system: BoundSystem,
    witness: BTreeMap<String, BigRat>,
    lambda: Vec<BigRat>,
    mu: Vec<BigRat>,
    digest: String,
    payload_bytes: usize,
}

fn parse_certificate_text(text: &str) -> R<ParsedCertificate> {
    let lines = check_lf_document(text, 8)?;
    if lines[0] != SCHEMA_CERT {
        return refusal("UnsupportedHeader", obj(vec![("found", J::str(&lines[0]))]))
            .map(|_| unreachable!());
    }
    if lines[1] != CLAIM_CERT {
        return refusal("UnsupportedClaim", obj(vec![("found", J::str(&lines[1]))]))
            .map(|_| unreachable!());
    }
    let digest_line = &lines[lines.len() - 1];
    if !digest_line.starts_with("digest=sha256:") {
        return refusal(
            "Malformed",
            obj(vec![
                ("line", J::Int(lines.len() as i64)),
                ("detail", J::str("expected digest=sha256:<hex>")),
            ]),
        )
        .map(|_| unreachable!());
    }
    let declared = &digest_line[14..];
    if declared.len() != 64
        || !declared
            .bytes()
            .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
    {
        return refusal(
            "Malformed",
            obj(vec![
                ("line", J::Int(lines.len() as i64)),
                ("detail", J::str("digest must be 64 lowercase hex")),
            ]),
        )
        .map(|_| unreachable!());
    }
    let payload = format!("{}\n", lines[..lines.len() - 1].join("\n"));
    let computed = sha256_bytes(payload.as_bytes());
    if computed != declared {
        return refusal(
            "DigestMismatch",
            obj(vec![
                ("declared", J::str(declared)),
                ("computed", J::str(&computed)),
            ]),
        )
        .map(|_| unreachable!());
    }
    let mut cursor = 2usize;
    let vars_list = parse_vars_line(&lines[cursor], cursor + 1)?;
    cursor += 1;
    let vars_set: BTreeSet<String> = vars_list.iter().cloned().collect();
    let witness = parse_witness_line(&lines[cursor], cursor + 1, &vars_list)?;
    cursor += 1;
    if cursor >= lines.len() || !lines[cursor].starts_with("equalities=") {
        return refusal(
            "Malformed",
            obj(vec![
                ("line", J::Int(cursor as i64 + 1)),
                ("detail", J::str("expected equalities=<n>")),
            ]),
        )
        .map(|_| unreachable!());
    }
    let m_big = parse_uint_token(
        &J::Str(lines[cursor][11..].to_string()),
        &format!("line {}", cursor + 1),
    )?;
    if m_big > BigInt::from_i64(MAX_CONSTRAINTS as i64) {
        return refusal(
            "InputTooLarge",
            obj(vec![
                ("field", J::str("equalities")),
                ("count", J::big(&m_big)),
                ("max", J::Int(MAX_CONSTRAINTS as i64)),
            ]),
        )
        .map(|_| unreachable!());
    }
    let m = m_big.to_u64().unwrap() as usize;
    cursor += 1;
    if lines.len() < cursor + m + 1 {
        return refusal(
            "Malformed",
            obj(vec![
                ("line", J::Int(lines.len() as i64)),
                ("detail", J::str("truncated equalities")),
            ]),
        )
        .map(|_| unreachable!());
    }
    let mut equalities = Vec::new();
    for i in 0..m {
        equalities.push(parse_constraint_line(
            &lines[cursor],
            cursor + 1,
            "equality",
            i,
            &vars_set,
        )?);
        cursor += 1;
    }
    if cursor >= lines.len() || !lines[cursor].starts_with("inequalities=") {
        return refusal(
            "Malformed",
            obj(vec![
                ("line", J::Int(cursor as i64 + 1)),
                ("detail", J::str("expected inequalities=<n>")),
            ]),
        )
        .map(|_| unreachable!());
    }
    let k_big = parse_uint_token(
        &J::Str(lines[cursor][13..].to_string()),
        &format!("line {}", cursor + 1),
    )?;
    if k_big > BigInt::from_i64(MAX_CONSTRAINTS as i64) {
        return refusal(
            "InputTooLarge",
            obj(vec![
                ("field", J::str("inequalities")),
                ("count", J::big(&k_big)),
                ("max", J::Int(MAX_CONSTRAINTS as i64)),
            ]),
        )
        .map(|_| unreachable!());
    }
    let k = k_big.to_u64().unwrap() as usize;
    cursor += 1;
    if lines.len() < cursor + k + 2 {
        return refusal(
            "Malformed",
            obj(vec![
                ("line", J::Int(lines.len() as i64)),
                ("detail", J::str("truncated inequalities/target")),
            ]),
        )
        .map(|_| unreachable!());
    }
    let mut inequalities = Vec::new();
    for j in 0..k {
        inequalities.push(parse_constraint_line(
            &lines[cursor],
            cursor + 1,
            "inequality",
            j,
            &vars_set,
        )?);
        cursor += 1;
    }
    let target_line = &lines[cursor];
    cursor += 1;
    if !target_line.starts_with("target ") {
        return refusal(
            "Malformed",
            obj(vec![
                ("line", J::Int(cursor as i64)),
                ("detail", J::str("expected target <lhs> <= <rhs>")),
            ]),
        )
        .map(|_| unreachable!());
    }
    let rest = &target_line[7..];
    if rest.matches(" <= ").count() != 1 {
        return refusal(
            "Malformed",
            obj(vec![
                ("line", J::Int(cursor as i64)),
                ("detail", J::str("target must contain single ' <= '")),
            ]),
        )
        .map(|_| unreachable!());
    }
    let (left, right) = rest.split_once(" <= ").unwrap();
    let left_tokens: Vec<String> = left.split(' ').map(|s| s.to_string()).collect();
    let target_form = parse_lhs_tokens(&left_tokens, &vars_set, &format!("line {cursor}"))?;
    let target_rhs = parse_rat_token(&J::Str(right.to_string()), &format!("line {cursor}.rhs"))?;
    let mut lambdas = Vec::new();
    for i in 0..m {
        let prefix = format!("lambda=e{i} ");
        if cursor >= lines.len() || !lines[cursor].starts_with(&prefix) {
            return refusal(
                "Malformed",
                obj(vec![
                    ("line", J::Int(cursor as i64 + 1)),
                    ("detail", J::str(format!("expected {prefix:?}"))),
                ]),
            )
            .map(|_| unreachable!());
        }
        let token = &lines[cursor][prefix.len()..];
        if token.is_empty() || token.contains(' ') {
            return refusal(
                "Malformed",
                obj(vec![
                    ("line", J::Int(cursor as i64 + 1)),
                    ("detail", J::str("bad lambda token")),
                ]),
            )
            .map(|_| unreachable!());
        }
        lambdas.push(parse_rat_token(
            &J::Str(token.to_string()),
            &format!("line {}.lambda", cursor + 1),
        )?);
        cursor += 1;
    }
    let mut mus = Vec::new();
    for j in 0..k {
        let prefix = format!("mu=i{j} ");
        if cursor >= lines.len() || !lines[cursor].starts_with(&prefix) {
            return refusal(
                "Malformed",
                obj(vec![
                    ("line", J::Int(cursor as i64 + 1)),
                    ("detail", J::str(format!("expected {prefix:?}"))),
                ]),
            )
            .map(|_| unreachable!());
        }
        let token = &lines[cursor][prefix.len()..];
        if token.is_empty() || token.contains(' ') {
            return refusal(
                "Malformed",
                obj(vec![
                    ("line", J::Int(cursor as i64 + 1)),
                    ("detail", J::str("bad mu token")),
                ]),
            )
            .map(|_| unreachable!());
        }
        mus.push(parse_rat_token(
            &J::Str(token.to_string()),
            &format!("line {}.mu", cursor + 1),
        )?);
        cursor += 1;
    }
    if cursor != lines.len() - 1 {
        return refusal(
            "Malformed",
            obj(vec![
                ("line", J::Int(cursor as i64 + 1)),
                ("detail", J::str("unexpected trailing lines")),
            ]),
        )
        .map(|_| unreachable!());
    }
    let system = BoundSystem {
        vars: vars_list,
        equalities,
        inequalities,
        target_form,
        target_rhs,
    };
    let rendered = certificate_payload(&system, &witness, &lambdas, &mus);
    if rendered != payload {
        return refusal(
            "NonCanonical",
            obj(vec![(
                "detail",
                J::str("certificate text is not canonical"),
            )]),
        )
        .map(|_| unreachable!());
    }
    Ok(ParsedCertificate {
        system,
        witness,
        lambda: lambdas,
        mu: mus,
        digest: declared.to_string(),
        payload_bytes: payload.as_bytes().len(),
    })
}

pub fn verify_certificate_text(text: &str) -> R<J> {
    let parsed = parse_certificate_text(text)?;
    verify_witness(&parsed.system, &parsed.witness)?;
    let derived = verify_multipliers(&parsed.system, &parsed.lambda, &parsed.mu)?;
    let witness = J::Obj(
        parsed
            .system
            .vars
            .iter()
            .map(|var| {
                (
                    var.clone(),
                    J::str(frac_token(parsed.witness.get(var).unwrap())),
                )
            })
            .collect(),
    );
    Ok(obj(vec![
        ("kind", J::str("linear-inequality-bound")),
        ("vars", J::Int(parsed.system.vars.len() as i64)),
        ("equalities", J::Int(parsed.system.equalities.len() as i64)),
        (
            "inequalities",
            J::Int(parsed.system.inequalities.len() as i64),
        ),
        ("derived_bound", J::str(frac_token(&derived))),
        (
            "target_bound",
            J::str(frac_token(&parsed.system.target_rhs)),
        ),
        ("witness", witness),
        (
            "lambda",
            J::Arr(
                parsed
                    .lambda
                    .iter()
                    .map(|v| J::str(frac_token(v)))
                    .collect(),
            ),
        ),
        (
            "mu",
            J::Arr(parsed.mu.iter().map(|v| J::str(frac_token(v))).collect()),
        ),
        ("digest", J::str(parsed.digest)),
        ("payload_bytes", J::Int(parsed.payload_bytes as i64)),
    ]))
}

pub fn solve_system(system: &BoundSystem) -> R<J> {
    let (n, m, k) = cardinality(system);
    let (witness_opt, primal_stats) = find_primal_witness(system)?;
    let mut stats_members: Vec<(String, J)> = vec![(
        "primal".to_string(),
        primal_stats.get("primal").unwrap().clone(),
    )];
    let Some(witness) = witness_opt else {
        let (farkas_opt, fstats) = find_farkas_infeasibility(system)?;
        if let Some(f) = fstats.get("farkas") {
            stats_members.push(("farkas".to_string(), f.clone()));
        }
        let Some(farkas) = farkas_opt else {
            return refusal(
                "Infeasible",
                obj(vec![
                    (
                        "detail",
                        J::str("system infeasible; no Farkas witness found"),
                    ),
                    ("ops", J::Obj(stats_members)),
                ]),
            )
            .map(|_| J::Null);
        };
        let a = eq_matrix(system);
        let c = ineq_matrix(system);
        let (b, d) = rhs_vectors(system);
        for (var_index, var) in system.vars.iter().enumerate() {
            let mut coeff = BigRat::zero();
            for i in 0..m {
                coeff = coeff.add(&farkas.lambda[&format!("e{i}")].mul(&a[i][var_index]));
            }
            for j in 0..k {
                coeff = coeff.add(&farkas.mu[&format!("i{j}")].mul(&c[j][var_index]));
            }
            if !coeff.is_zero() {
                return refusal(
                    "SolverFailure",
                    obj(vec![
                        ("detail", J::str("Farkas coefficient mismatch")),
                        ("variable", J::str(var)),
                    ]),
                )
                .map(|_| J::Null);
            }
        }
        for j in 0..k {
            if farkas.mu[&format!("i{j}")].is_negative() {
                return refusal(
                    "SolverFailure",
                    obj(vec![
                        ("detail", J::str("Farkas negative multiplier")),
                        ("id", J::str(format!("i{j}"))),
                    ]),
                )
                .map(|_| J::Null);
            }
        }
        let mut constant = BigRat::zero();
        for i in 0..m {
            constant = constant.add(&farkas.lambda[&format!("e{i}")].mul(&b[i]));
        }
        for j in 0..k {
            constant = constant.add(&farkas.mu[&format!("i{j}")].mul(&d[j]));
        }
        if !constant.is_negative() {
            return refusal(
                "SolverFailure",
                obj(vec![("detail", J::str("Farkas constant is not negative"))]),
            )
            .map(|_| J::Null);
        }
        let lambda_j = J::Obj(
            farkas
                .lambda
                .iter()
                .map(|(key, value)| (key.clone(), J::str(frac_token(value))))
                .collect(),
        );
        let mu_j = J::Obj(
            farkas
                .mu
                .iter()
                .map(|(key, value)| (key.clone(), J::str(frac_token(value))))
                .collect(),
        );
        return refusal(
            "Infeasible",
            obj(vec![
                ("lambda", lambda_j),
                ("mu", mu_j),
                ("constant", J::str(frac_token(&constant))),
                ("verified", J::Bool(true)),
                ("ops", J::Obj(stats_members)),
            ]),
        )
        .map(|_| J::Null);
    };
    let (dual_opt, dual_stats) = find_dual_bound(system)?;
    if let Some(dual) = dual_stats.get("dual") {
        stats_members.push(("dual".to_string(), dual.clone()));
    }
    if let Some((lambdas, mus, slack)) = dual_opt {
        if slack.is_negative() {
            return refusal(
                "SolverFailure",
                obj(vec![("detail", J::str("negative dual slack"))]),
            )
            .map(|_| J::Null);
        }
        let text = certificate_text(system, &witness, &lambdas, &mus);
        let verified = verify_certificate_text(&text)?;
        return Ok(obj(vec![
            ("status", J::str("certified")),
            ("certificate", J::str(text)),
            ("verified", verified),
            ("ops", J::Obj(stats_members)),
        ]));
    }
    let (ray_opt, ray_stats) = find_unbounded_ray(system)?;
    if let Some(ray) = ray_stats.get("ray") {
        stats_members.push(("ray".to_string(), ray.clone()));
    }
    if let Some(ray) = ray_opt {
        let a = eq_matrix(system);
        let c = ineq_matrix(system);
        for i in 0..m {
            let mut lhs = BigRat::zero();
            for v in 0..n {
                lhs = lhs.add(&a[i][v].mul(&ray[&system.vars[v]]));
            }
            if !lhs.is_zero() {
                return refusal(
                    "SolverFailure",
                    obj(vec![
                        ("detail", J::str("ray equality mismatch")),
                        ("row", J::Int(i as i64)),
                    ]),
                )
                .map(|_| J::Null);
            }
        }
        for j in 0..k {
            let mut lhs = BigRat::zero();
            for v in 0..n {
                lhs = lhs.add(&c[j][v].mul(&ray[&system.vars[v]]));
            }
            if lhs > BigRat::zero() {
                return refusal(
                    "SolverFailure",
                    obj(vec![
                        ("detail", J::str("ray inequality mismatch")),
                        ("row", J::Int(j as i64)),
                    ]),
                )
                .map(|_| J::Null);
            }
        }
        let mut gain = BigRat::zero();
        for var in &system.vars {
            if let Some(coeff) = system.target_form.get(var) {
                gain = gain.add(&coeff.mul(&ray[var]));
            }
        }
        if gain < BigRat::one() {
            return refusal(
                "SolverFailure",
                obj(vec![("detail", J::str("ray target gain below 1"))]),
            )
            .map(|_| J::Null);
        }
        let ray_j = J::Obj(
            system
                .vars
                .iter()
                .map(|var| (var.clone(), J::str(frac_token(&ray[var]))))
                .collect(),
        );
        return refusal(
            "Unbounded",
            obj(vec![
                ("ray", ray_j),
                ("gain", J::str(frac_token(&gain))),
                ("verified", J::Bool(true)),
                ("ops", J::Obj(stats_members)),
            ]),
        )
        .map(|_| J::Null);
    }
    refusal(
        "NotCertified",
        obj(vec![
            (
                "detail",
                J::str("feasible system; target is not implied by this linear system at the requested bound and no unbounded direction was found"),
            ),
            ("ops", J::Obj(stats_members)),
        ]),
    )
    .map(|_| J::Null)
}

fn gcd_big(a: &BigInt, b: &BigInt) -> BigInt {
    a.gcd_value(b)
}

fn lcm_big(a: &BigInt, b: &BigInt) -> BigInt {
    if a.is_zero() || b.is_zero() {
        return BigInt::zero();
    }
    let g = gcd_big(a, b);
    a.mul(b).abs().div_rem_floor(&g).0
}

pub fn native_equality_certificate(text: &str) -> R<String> {
    let parsed = parse_certificate_text(text)?;
    verify_witness(&parsed.system, &parsed.witness)?;
    verify_multipliers(&parsed.system, &parsed.lambda, &parsed.mu)?;
    let mut denom = BigInt::one();
    for value in parsed.lambda.iter().chain(parsed.mu.iter()) {
        denom = lcm_big(&denom, value.denominator());
    }
    if denom <= BigInt::zero() {
        return refusal(
            "SolverFailure",
            obj(vec![(
                "detail",
                J::str("invalid denominator clearing scale"),
            )]),
        )
        .map(|_| String::new());
    }
    let mut target_tokens = vec!["0/1".to_string()];
    for (var, value) in &parsed.system.target_form {
        target_tokens.push(format!("{var}={}", frac_token(value)));
    }
    let mut facts: Vec<String> = Vec::new();
    for item in parsed
        .system
        .equalities
        .iter()
        .chain(parsed.system.inequalities.iter())
    {
        let mut tokens = vec!["0/1".to_string()];
        for (atom, value) in &item.form {
            tokens.push(format!("{atom}={}", frac_token(value)));
        }
        facts.push(tokens.join(" "));
    }
    let mut coeffs: Vec<BigInt> = Vec::new();
    for value in parsed.lambda.iter().chain(parsed.mu.iter()) {
        let scaled = value.scale_int(&denom);
        if *scaled.denominator() != BigInt::one() {
            return refusal(
                "SolverFailure",
                obj(vec![("detail", J::str("denominator clearing failed"))]),
            )
            .map(|_| String::new());
        }
        coeffs.push(scaled.numerator().clone());
    }
    let mut lines = vec![
        NATIVE_HEADER.to_string(),
        NATIVE_CLAIM.to_string(),
        format!("scale={denom}"),
        format!("target {}", target_tokens.join(" ")),
    ];
    for (index, fact) in facts.iter().enumerate() {
        lines.push(format!("fact=f{index} {fact}"));
    }
    for (index, coeff) in coeffs.iter().enumerate() {
        lines.push(format!("coeff=f{index} {coeff}"));
    }
    let payload = format!("{}\n", lines.join("\n"));
    let digest = sha256_bytes(payload.as_bytes());
    Ok(format!("{payload}digest=sha256:{digest}\n"))
}

// ---------- Fixture report ----------

struct ParsedCase {
    id: String,
    source: String,
    system_text: String,
    system: BoundSystem,
    expect_status: String,
    expect_refusal: Option<String>,
}

fn parse_fixture(doc: &J) -> R<(String, Vec<ParsedCase>)> {
    let doc = expect_keys(doc, &["schema", "description", "cases"], &[], "fixture")?;
    if doc.get("schema").and_then(J::as_str) != Some(SCHEMA_FIXTURE) {
        return refusal(
            "UnsupportedSchema",
            obj(vec![("schema", doc.get("schema").unwrap().clone())]),
        )
        .map(|_| (String::new(), Vec::new()));
    }
    let description = match doc.get("description") {
        Some(J::Str(text)) if !text.is_empty() => text.clone(),
        _ => {
            return refusal(
                "MalformedFixture",
                obj(vec![("field", J::str("description"))]),
            )
            .map(|_| (String::new(), Vec::new()));
        }
    };
    let cases = doc
        .get("cases")
        .and_then(J::as_arr)
        .filter(|items| !items.is_empty())
        .ok_or_else(|| ref_js("MalformedFixture", obj(vec![("field", J::str("cases"))])))?;
    let mut seen: BTreeSet<String> = BTreeSet::new();
    let mut parsed_cases = Vec::new();
    for (index, case) in cases.iter().enumerate() {
        let case = expect_keys(
            case,
            &["id", "source", "system", "expect"],
            &[],
            &format!("cases[{index}]"),
        )?;
        let case_id = match case.get("id") {
            Some(J::Str(id)) if is_ident(id) => id.clone(),
            _ => {
                return refusal(
                    "MalformedFixture",
                    obj(vec![("field", J::str(format!("cases[{index}].id")))]),
                )
                .map(|_| (String::new(), Vec::new()));
            }
        };
        if seen.contains(&case_id) {
            return refusal("DuplicateCaseId", obj(vec![("id", J::str(case_id))]))
                .map(|_| (String::new(), Vec::new()));
        }
        seen.insert(case_id.clone());
        let source = match case.get("source") {
            Some(J::Str(text)) if !text.is_empty() => text.clone(),
            _ => {
                return refusal(
                    "MalformedFixture",
                    obj(vec![("field", J::str(format!("cases[{index}].source")))]),
                )
                .map(|_| (String::new(), Vec::new()));
            }
        };
        let system_text = match case.get("system") {
            Some(J::Str(text)) => text.clone(),
            _ => {
                return refusal(
                    "MalformedFixture",
                    obj(vec![("field", J::str(format!("cases[{index}].system")))]),
                )
                .map(|_| (String::new(), Vec::new()));
            }
        };
        let system = parse_system_text(&system_text)?;
        let expect = case.get("expect").unwrap();
        let (expect_status, expect_refusal) = if matches!(expect, J::Str(s) if s == "certified") {
            ("certified".to_string(), None)
        } else if expect.as_obj().is_some() {
            let exp = expect_keys(
                expect,
                &["status", "refusal"],
                &[],
                &format!("cases[{index}].expect"),
            )?;
            if exp.get("status").and_then(J::as_str) != Some("refused")
                || exp.get("refusal").and_then(J::as_str).is_none()
            {
                return refusal(
                    "MalformedFixture",
                    obj(vec![("field", J::str(format!("cases[{index}].expect")))]),
                )
                .map(|_| (String::new(), Vec::new()));
            }
            (
                "refused".to_string(),
                Some(exp.get("refusal").and_then(J::as_str).unwrap().to_string()),
            )
        } else {
            return refusal(
                "MalformedFixture",
                obj(vec![("field", J::str(format!("cases[{index}].expect")))]),
            )
            .map(|_| (String::new(), Vec::new()));
        };
        parsed_cases.push(ParsedCase {
            id: case_id,
            source,
            system_text,
            system,
            expect_status,
            expect_refusal,
        });
    }
    Ok((description, parsed_cases))
}

fn is_ident(text: &str) -> bool {
    !text.is_empty()
        && text
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
}

fn build_case_entry(case: &ParsedCase) -> R<J> {
    let _ = &case.system_text;
    match solve_system(&case.system) {
        Err(exc) => {
            if case.expect_status != "refused" {
                return refusal(
                    "FixtureExpectationMismatch",
                    obj(vec![
                        ("id", J::str(&case.id)),
                        ("expected", J::str("certified")),
                        ("actual", J::str(&exc.code)),
                    ]),
                )
                .map(|_| J::Null);
            }
            if case.expect_refusal.as_deref() != Some(exc.code.as_str()) {
                return refusal(
                    "FixtureExpectationMismatch",
                    obj(vec![
                        ("id", J::str(&case.id)),
                        (
                            "expected",
                            J::str(case.expect_refusal.clone().unwrap_or_default()),
                        ),
                        ("actual", J::str(&exc.code)),
                    ]),
                )
                .map(|_| J::Null);
            }
            let entry = obj(vec![
                ("id", J::str(&case.id)),
                ("source", J::str(&case.source)),
                ("status", J::str("refused")),
                ("refusal", exc.as_json()),
            ]);
            let digest = sha256_canonical(&entry);
            let mut entry = entry;
            entry.insert("digest", J::str(format!("sha256:{digest}")));
            Ok(entry)
        }
        Ok(outcome) => {
            if case.expect_status != "certified" {
                return refusal(
                    "FixtureExpectationMismatch",
                    obj(vec![
                        ("id", J::str(&case.id)),
                        ("expected", J::str(case.expect_status.clone())),
                        ("actual", J::str("certified")),
                    ]),
                )
                .map(|_| J::Null);
            }
            let entry = obj(vec![
                ("id", J::str(&case.id)),
                ("source", J::str(&case.source)),
                ("status", J::str("certified")),
                ("certificate", outcome.get("certificate").unwrap().clone()),
                ("verified", outcome.get("verified").unwrap().clone()),
                ("ops", outcome.get("ops").unwrap().clone()),
            ]);
            let digest = sha256_canonical(&entry);
            let mut entry = entry;
            entry.insert("digest", J::str(format!("sha256:{digest}")));
            Ok(entry)
        }
    }
}

fn summarize_entries(entries: &[J]) -> J {
    let mut certified = 0i64;
    let mut refused = 0i64;
    let mut refusal_kinds: BTreeMap<String, i64> = BTreeMap::new();
    for entry in entries {
        if entry.get("status").and_then(J::as_str) == Some("certified") {
            certified += 1;
        } else {
            refused += 1;
            if let Some(code) = entry
                .get("refusal")
                .and_then(|r| r.get("code"))
                .and_then(J::as_str)
            {
                *refusal_kinds.entry(code.to_string()).or_insert(0) += 1;
            }
        }
    }
    obj(vec![
        ("cases", J::Int(entries.len() as i64)),
        ("certified", J::Int(certified)),
        ("refused", J::Int(refused)),
        (
            "refusal_kinds",
            J::Obj(
                refusal_kinds
                    .into_iter()
                    .map(|(k, v)| (k, J::Int(v)))
                    .collect(),
            ),
        ),
    ])
}

pub fn build_report(root: &Path, fixture_rel: &str) -> R<J> {
    let fixture_path = if Path::new(fixture_rel).is_absolute() {
        PathBuf::from(fixture_rel)
    } else {
        root.join(fixture_rel)
    };
    let doc = load_json_strict(&fixture_path)?;
    let (description, parsed) = parse_fixture(&doc)?;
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
    for case in &parsed {
        entries.push(build_case_entry(case)?);
    }
    Ok(obj(vec![
        ("schema", J::str(SCHEMA_REPORT)),
        ("task", J::str(TASK)),
        ("receipt", J::str(RECEIPT_ID)),
        (
            "fixture",
            obj(vec![
                ("path", J::str(fixture_rel)),
                ("sha256", J::str(sha256_bytes(&fixture_bytes))),
                ("description", J::str(description)),
            ]),
        ),
        ("summary", summarize_entries(&entries)),
        ("cases", J::Arr(entries)),
    ]))
}

fn verify_entry(entry: &J) -> R<()> {
    let entry = expect_keys(
        entry,
        &["id", "source", "status", "digest"],
        &["certificate", "verified", "ops", "refusal"],
        "entry",
    )?;
    if entry.get("id").and_then(J::as_str).is_none() {
        return refusal("MalformedReport", obj(vec![("field", J::str("entry.id"))])).map(|_| ());
    }
    let digest = entry.get("digest").and_then(J::as_str).unwrap_or("");
    if digest.len() != 71
        || !digest.starts_with("sha256:")
        || !digest[7..]
            .bytes()
            .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
    {
        return refusal(
            "DigestMismatch",
            obj(vec![
                ("field", J::str("entry.digest")),
                ("reason", J::str("malformed")),
            ]),
        )
        .map(|_| ());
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
        return refusal(
            "DigestMismatch",
            obj(vec![
                ("field", J::str("entry.digest")),
                (
                    "entry",
                    J::str(entry.get("id").and_then(J::as_str).unwrap_or("")),
                ),
            ]),
        )
        .map(|_| ());
    }
    match entry.get("status").and_then(J::as_str) {
        Some("certified") => {
            if entry.get("certificate").is_none() || entry.get("refusal").is_some() {
                return refusal(
                    "MalformedReport",
                    obj(vec![
                        ("field", J::str("entry.status")),
                        (
                            "id",
                            J::str(entry.get("id").and_then(J::as_str).unwrap_or("")),
                        ),
                    ]),
                )
                .map(|_| ());
            }
            let cert_text = entry.get("certificate").and_then(J::as_str).unwrap_or("");
            let parsed = parse_certificate_text(cert_text)?;
            let keyed = cert_text
                == certificate_text(&parsed.system, &parsed.witness, &parsed.lambda, &parsed.mu);
            if !keyed {
                return refusal(
                    "NonCanonical",
                    obj(vec![
                        ("field", J::str("entry.certificate")),
                        (
                            "id",
                            J::str(entry.get("id").and_then(J::as_str).unwrap_or("")),
                        ),
                    ]),
                )
                .map(|_| ());
            }
            let verified = verify_certificate_text(cert_text)?;
            if !json_eq(&verified, entry.get("verified").unwrap_or(&J::Null)) {
                return refusal(
                    "IdentityMismatch",
                    obj(vec![
                        ("field", J::str("entry.verified")),
                        (
                            "id",
                            J::str(entry.get("id").and_then(J::as_str).unwrap_or("")),
                        ),
                    ]),
                )
                .map(|_| ());
            }
        }
        Some("refused") => {
            if entry.get("refusal").is_none() || entry.get("certificate").is_some() {
                return refusal(
                    "MalformedReport",
                    obj(vec![
                        ("field", J::str("entry.status")),
                        (
                            "id",
                            J::str(entry.get("id").and_then(J::as_str).unwrap_or("")),
                        ),
                    ]),
                )
                .map(|_| ());
            }
            let refusal_doc = entry.get("refusal").unwrap();
            if refusal_doc.as_obj().is_none() || refusal_doc.get("code").is_none() {
                return refusal(
                    "MalformedReport",
                    obj(vec![
                        ("field", J::str("entry.refusal")),
                        (
                            "id",
                            J::str(entry.get("id").and_then(J::as_str).unwrap_or("")),
                        ),
                    ]),
                )
                .map(|_| ());
            }
        }
        _ => {
            return refusal(
                "MalformedReport",
                obj(vec![
                    ("field", J::str("entry.status")),
                    (
                        "id",
                        J::str(entry.get("id").and_then(J::as_str).unwrap_or("")),
                    ),
                ]),
            )
            .map(|_| ());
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
        return refusal(
            "UnsupportedSchema",
            obj(vec![("schema", report.get("schema").unwrap().clone())]),
        )
        .map(|_| ());
    }
    if report.get("task").and_then(J::as_str) != Some(TASK)
        || report.get("receipt").and_then(J::as_str) != Some(RECEIPT_ID)
    {
        return refusal(
            "MalformedReport",
            obj(vec![("field", J::str("report.task"))]),
        )
        .map(|_| ());
    }
    let fixture = expect_keys(
        report.get("fixture").unwrap(),
        &["path", "sha256", "description"],
        &[],
        "fixture",
    )?;
    let fixture_path_text = match fixture.get("path") {
        Some(J::Str(text)) if !text.is_empty() => text.clone(),
        _ => {
            return refusal(
                "MalformedReport",
                obj(vec![("field", J::str("fixture.path"))]),
            )
            .map(|_| ());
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
            return refusal(
                "MalformedReport",
                obj(vec![("field", J::str("fixture.sha256"))]),
            )
            .map(|_| ());
        }
    };
    if let Some(root) = root {
        let fixture_path = root.join(&fixture_path_text);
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
            if actual != fixture_sha {
                return refusal(
                    "DigestMismatch",
                    obj(vec![("field", J::str("fixture.sha256"))]),
                )
                .map(|_| ());
            }
        }
    }
    let cases = report
        .get("cases")
        .and_then(J::as_arr)
        .filter(|items| !items.is_empty())
        .ok_or_else(|| ref_js("MalformedReport", obj(vec![("field", J::str("cases"))])))?;
    let mut seen: BTreeSet<String> = BTreeSet::new();
    for entry in cases {
        verify_entry(entry)?;
        let id = entry
            .get("id")
            .and_then(J::as_str)
            .unwrap_or("")
            .to_string();
        if seen.contains(&id) {
            return refusal("DuplicateCaseId", obj(vec![("id", J::str(id))])).map(|_| ());
        }
        seen.insert(id);
    }
    let summary = expect_keys(
        report.get("summary").unwrap(),
        &["cases", "certified", "refused", "refusal_kinds"],
        &[],
        "summary",
    )?;
    if !json_eq(summary, &summarize_entries(cases)) {
        return refusal("IdentityMismatch", obj(vec![("field", J::str("summary"))])).map(|_| ());
    }
    if let Some(root) = root {
        let fixture_path = root.join(&fixture_path_text);
        if fixture_path.is_file() {
            let fresh = build_report(root, &fixture_path_text)?;
            if !json_eq(&fresh, report) {
                return refusal(
                    "IdentityMismatch",
                    obj(vec![("field", J::str("report.rebuild"))]),
                )
                .map(|_| ());
            }
        }
    }
    Ok(())
}

// ---------- CLI ----------

fn read_text(path: &Path) -> R<String> {
    guard_path(path)?;
    if !path.is_file() {
        return refusal(
            "MissingCertificate",
            obj(vec![("path", J::str(path_posix(path)))]),
        )
        .map(|_| String::new());
    }
    fs::read_to_string(path).map_err(|error| {
        ref_js(
            "UnreadableFile",
            obj(vec![
                ("path", J::str(path_posix(path))),
                ("error", J::str(error.to_string())),
            ]),
        )
    })
}

fn emit(value: &J, as_json: bool) -> String {
    if as_json {
        canonical_pretty(value)
    } else if value.get("status").and_then(J::as_str) == Some("certified") {
        let v = value.get("verified").unwrap();
        format!(
            "CERTIFIED kind={} derived_bound={} target_bound={} lambda={} mu={} payload_bytes={} digest={}\n",
            v.get("kind").and_then(J::as_str).unwrap_or(""),
            v.get("derived_bound").and_then(J::as_str).unwrap_or(""),
            v.get("target_bound").and_then(J::as_str).unwrap_or(""),
            v.get("lambda").and_then(J::as_arr).map(|a| a.len()).unwrap_or(0),
            v.get("mu").and_then(J::as_arr).map(|a| a.len()).unwrap_or(0),
            v.get("payload_bytes").and_then(J::as_i64).unwrap_or(0),
            v.get("digest").and_then(J::as_str).unwrap_or(""),
        )
    } else if value.get("status").and_then(J::as_str) == Some("verified") {
        format!(
            "VERIFIED kind={} vars={} equalities={} inequalities={} derived_bound={} target_bound={} payload_bytes={} digest={}\n",
            value.get("kind").and_then(J::as_str).unwrap_or(""),
            value.get("vars").and_then(J::as_i64).unwrap_or(0),
            value.get("equalities").and_then(J::as_i64).unwrap_or(0),
            value.get("inequalities").and_then(J::as_i64).unwrap_or(0),
            value.get("derived_bound").and_then(J::as_str).unwrap_or(""),
            value.get("target_bound").and_then(J::as_str).unwrap_or(""),
            value.get("payload_bytes").and_then(J::as_i64).unwrap_or(0),
            value.get("digest").and_then(J::as_str).unwrap_or(""),
        )
    } else {
        let refusal = value.get("refusal").cloned().unwrap_or(J::Null);
        format!(
            "REFUSED {}: {}\n",
            refusal.get("code").and_then(J::as_str).unwrap_or("None"),
            canonical_json(refusal.get("detail").unwrap_or(&J::Null)),
        )
    }
}

fn bench(path: &Path, iterations: usize) -> R<J> {
    let text = read_text(path)?;
    let system = parse_system_text(&text)?;
    let mut solve_times: Vec<f64> = Vec::new();
    let mut verify_times: Vec<f64> = Vec::new();
    let mut cert_digest: Option<String> = None;
    let mut ops: Option<J> = None;
    for _ in 0..iterations {
        let start = Instant::now();
        let outcome = solve_system(&system)?;
        solve_times.push(start.elapsed().as_secs_f64() * 1000.0);
        let cert = outcome
            .get("certificate")
            .and_then(J::as_str)
            .unwrap()
            .to_string();
        ops = outcome.get("ops").cloned();
        let start = Instant::now();
        verify_certificate_text(&cert)?;
        verify_times.push(start.elapsed().as_secs_f64() * 1000.0);
        cert_digest = outcome
            .get("verified")
            .and_then(|v| v.get("digest"))
            .and_then(J::as_str)
            .map(|s| s.to_string());
    }
    let summarize = |values: &[f64]| -> J {
        let mut ordered = values.to_vec();
        ordered.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
        let min = ordered[0];
        let median = ordered[ordered.len() / 2];
        let max = ordered[ordered.len() - 1];
        let mean = values.iter().sum::<f64>() / values.len() as f64;
        obj(vec![
            ("min_ms", J::Float((min * 1e6).round() / 1e6)),
            ("median_ms", J::Float((median * 1e6).round() / 1e6)),
            ("max_ms", J::Float((max * 1e6).round() / 1e6)),
            ("mean_ms", J::Float((mean * 1e6).round() / 1e6)),
        ])
    };
    Ok(obj(vec![
        ("schema", J::str("tekmerion.linear-bound-bench/v1")),
        ("file", J::str(path_posix(path))),
        ("iterations", J::Int(iterations as i64)),
        ("solve", summarize(&solve_times)),
        ("verify", summarize(&verify_times)),
        ("ops", ops.unwrap_or(J::Null)),
        (
            "digest",
            match cert_digest {
                Some(d) => J::str(d),
                None => J::Null,
            },
        ),
    ]))
}

pub fn run_cli(argv: &[String]) -> i32 {
    let mut root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let mut check = false;
    let mut write_results: Option<String> = None;
    let mut command: Option<String> = None;
    let mut positionals: Vec<String> = Vec::new();
    let mut out: Option<String> = None;
    let mut json_flag = false;
    let mut iterations: usize = 200;
    let mut i = 0usize;
    while i < argv.len() {
        match argv[i].as_str() {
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
            "--out" => {
                i += 1;
                if i >= argv.len() {
                    return 2;
                }
                out = Some(argv[i].clone());
            }
            "--json" => json_flag = true,
            "--iterations" => {
                i += 1;
                if i >= argv.len() {
                    return 2;
                }
                iterations = match argv[i].parse::<usize>() {
                    Ok(v) => v,
                    Err(_) => return 2,
                };
            }
            other if other.starts_with('-') => {
                eprintln!("linear_bound_cert: unrecognized arguments: {other}");
                return 2;
            }
            other => {
                if command.is_none()
                    && ["solve", "verify", "native", "run", "verify-report", "bench"]
                        .contains(&other)
                {
                    command = Some(other.to_string());
                } else {
                    positionals.push(other.to_string());
                }
            }
        }
        i += 1;
    }
    let root = fs::canonicalize(&root).unwrap_or_else(|_| root.clone());
    let cwd = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
    let result = (|| -> R<i32> {
        if check {
            let report_path = root.join(DEFAULT_RESULTS);
            let doc = load_json_strict(&report_path)?;
            verify_report(&doc, Some(&root))?;
            let fresh = build_report(&root, DEFAULT_FIXTURE)?;
            if !json_eq(&doc, &fresh) {
                return refusal("ReportStale", obj(vec![("path", J::str(DEFAULT_RESULTS))]))
                    .map(|_| 1);
            }
            let s = fresh.get("summary").unwrap();
            print!(
                "linear_bound_cert: OK (cases={} certified={} refused={} refusal_kinds={})\n",
                s.get("cases").and_then(J::as_i64).unwrap(),
                s.get("certified").and_then(J::as_i64).unwrap(),
                s.get("refused").and_then(J::as_i64).unwrap(),
                s.get("refusal_kinds")
                    .and_then(J::as_obj)
                    .map(|m| m.len())
                    .unwrap_or(0),
            );
            return Ok(0);
        }
        if let Some(out_rel) = &write_results {
            let report = build_report(&root, DEFAULT_FIXTURE)?;
            let out_path = Path::new(out_rel);
            let out_path = if out_path.is_absolute() {
                out_path.to_path_buf()
            } else {
                root.join(out_path)
            };
            py_json::write_text(&out_path, &canonical_pretty(&report)).map_err(|error| {
                ref_js(
                    "UnreadableFile",
                    obj(vec![
                        ("path", J::str(path_posix(&out_path))),
                        ("error", J::str(error)),
                    ]),
                )
            })?;
            let s = report.get("summary").unwrap();
            print!(
                "linear_bound_cert: wrote {} cases={} certified={} refused={}\n",
                path_posix(&out_path),
                s.get("cases").and_then(J::as_i64).unwrap(),
                s.get("certified").and_then(J::as_i64).unwrap(),
                s.get("refused").and_then(J::as_i64).unwrap(),
            );
            return Ok(0);
        }
        match command.as_deref() {
            Some("solve") => {
                let path_arg = positionals
                    .first()
                    .ok_or_else(|| ref_js("MissingCertificate", obj(vec![("path", J::str(""))])))?;
                let path = Path::new(path_arg);
                let path = if path.is_absolute() {
                    path.to_path_buf()
                } else {
                    cwd.join(path)
                };
                let text = read_text(&path)?;
                let system = parse_system_text(&text)?;
                match solve_system(&system) {
                    Err(exc) => {
                        let value = obj(vec![
                            ("status", J::str("refused")),
                            ("refusal", exc.as_json()),
                        ]);
                        print!("{}", emit(&value, json_flag));
                        Ok(1)
                    }
                    Ok(outcome) => {
                        let certificate = outcome
                            .get("certificate")
                            .and_then(J::as_str)
                            .unwrap()
                            .to_string();
                        if let Some(out_arg) = &out {
                            let out_path = Path::new(out_arg);
                            let out_path = if out_path.is_absolute() {
                                out_path.to_path_buf()
                            } else {
                                cwd.join(out_path)
                            };
                            fs::write(&out_path, behavior_certificate_text(&certificate)).map_err(
                                |error| {
                                    ref_js(
                                        "UnreadableFile",
                                        obj(vec![
                                            ("path", J::str(path_posix(&out_path))),
                                            ("error", J::str(error.to_string())),
                                        ]),
                                    )
                                },
                            )?;
                        }
                        let mut value = obj(vec![("status", J::str("certified"))]);
                        for (key, item) in outcome.as_obj().unwrap() {
                            if key != "status" {
                                value.insert(key, item.clone());
                            }
                        }
                        print!("{}", emit(&value, json_flag));
                        Ok(0)
                    }
                }
            }
            Some("verify") => {
                let path_arg = positionals
                    .first()
                    .ok_or_else(|| ref_js("MissingCertificate", obj(vec![("path", J::str(""))])))?;
                let path = Path::new(path_arg);
                let path = if path.is_absolute() {
                    path.to_path_buf()
                } else {
                    cwd.join(path)
                };
                let text = read_text(&path)?;
                let verified = verify_certificate_text(&text)?;
                let mut value = obj(vec![("status", J::str("verified"))]);
                for (key, item) in verified.as_obj().unwrap() {
                    value.insert(key, item.clone());
                }
                if json_flag {
                    print!("{}", canonical_pretty(&value));
                } else {
                    print!("{}", emit(&value, false));
                }
                Ok(0)
            }
            Some("native") => {
                let path_arg = positionals
                    .first()
                    .ok_or_else(|| ref_js("MissingCertificate", obj(vec![("path", J::str(""))])))?;
                let path = Path::new(path_arg);
                let path = if path.is_absolute() {
                    path.to_path_buf()
                } else {
                    cwd.join(path)
                };
                let text = read_text(&path)?;
                let native = native_equality_certificate(&text)?;
                if let Some(out_arg) = &out {
                    let out_path = Path::new(out_arg);
                    let out_path = if out_path.is_absolute() {
                        out_path.to_path_buf()
                    } else {
                        cwd.join(out_path)
                    };
                    fs::write(&out_path, &native).map_err(|error| {
                        ref_js(
                            "UnreadableFile",
                            obj(vec![
                                ("path", J::str(path_posix(&out_path))),
                                ("error", J::str(error.to_string())),
                            ]),
                        )
                    })?;
                } else {
                    print!("{native}");
                }
                Ok(0)
            }
            Some("run") => {
                let fixture_arg = positionals
                    .first()
                    .ok_or_else(|| ref_js("MissingFile", obj(vec![("path", J::str(""))])))?;
                let fixture = Path::new(fixture_arg);
                let fixture = if fixture.is_absolute() {
                    fixture.to_path_buf()
                } else {
                    cwd.join(fixture)
                };
                let rel = match fs::canonicalize(&fixture) {
                    Ok(resolved) => match resolved.strip_prefix(&root) {
                        Ok(rel) => rel.to_string_lossy().replace('\\', "/"),
                        Err(_) => fixture.to_string_lossy().replace('\\', "/"),
                    },
                    Err(_) => fixture.to_string_lossy().replace('\\', "/"),
                };
                let report = build_report(&root, &rel)?;
                if let Some(out_arg) = &out {
                    let out_path = Path::new(out_arg);
                    let out_path = if out_path.is_absolute() {
                        out_path.to_path_buf()
                    } else {
                        cwd.join(out_path)
                    };
                    py_json::write_text(&out_path, &canonical_pretty(&report)).map_err(
                        |error| {
                            ref_js(
                                "UnreadableFile",
                                obj(vec![
                                    ("path", J::str(path_posix(&out_path))),
                                    ("error", J::str(error)),
                                ]),
                            )
                        },
                    )?;
                    let s = report.get("summary").unwrap();
                    eprint!(
                        "linear_bound_cert: report cases={} certified={} refused={}\n",
                        s.get("cases").and_then(J::as_i64).unwrap(),
                        s.get("certified").and_then(J::as_i64).unwrap(),
                        s.get("refused").and_then(J::as_i64).unwrap(),
                    );
                } else {
                    print!("{}", canonical_pretty(&report));
                }
                Ok(0)
            }
            Some("verify-report") => {
                let report_arg = positionals
                    .first()
                    .ok_or_else(|| ref_js("MissingFile", obj(vec![("path", J::str(""))])))?;
                let path = Path::new(report_arg);
                let path = if path.is_absolute() {
                    path.to_path_buf()
                } else {
                    cwd.join(path)
                };
                let doc = load_json_strict(&path)?;
                verify_report(&doc, Some(&root))?;
                let s = doc.get("summary").unwrap();
                print!(
                    "linear_bound_cert: verified cases={} certified={} refused={} sha256={}\n",
                    s.get("cases").and_then(J::as_i64).unwrap(),
                    s.get("certified").and_then(J::as_i64).unwrap(),
                    s.get("refused").and_then(J::as_i64).unwrap(),
                    sha256_canonical(&doc),
                );
                Ok(0)
            }
            Some("bench") => {
                let path_arg = positionals
                    .first()
                    .ok_or_else(|| ref_js("MissingCertificate", obj(vec![("path", J::str(""))])))?;
                let path = Path::new(path_arg);
                let path = if path.is_absolute() {
                    path.to_path_buf()
                } else {
                    cwd.join(path)
                };
                if iterations < 1 || iterations > 1_000_000 {
                    return refusal("Malformed", obj(vec![("field", J::str("iterations"))]))
                        .map(|_| 1);
                }
                let result = bench(&path, iterations)?;
                print!("{}", canonical_pretty(&result));
                Ok(0)
            }
            _ => {
                eprintln!("usage: linear_bound_cert [--root DIR] ...");
                Ok(2)
            }
        }
    })();
    match result {
        Ok(code) => code,
        Err(exc) => {
            if json_flag && matches!(command.as_deref(), Some("solve") | Some("verify")) {
                print!(
                    "{}",
                    canonical_pretty(&obj(vec![
                        ("status", J::str("refused")),
                        ("refusal", exc.as_json()),
                    ]))
                );
            } else {
                print!(
                    "REFUSED {}: {}\n",
                    exc.code,
                    match &exc.detail {
                        Some(detail) => canonical_json(detail),
                        None => "null".to_string(),
                    }
                );
            }
            if exc.code == "MissingCertificate" || exc.code == "MissingFile" {
                2
            } else {
                1
            }
        }
    }
}

fn behavior_certificate_text(text: &str) -> &str {
    text
}

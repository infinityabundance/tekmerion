//! `marginal_cost` — marginal engineering cost per accepted theorem.
//!
//! Native Rust port of `tools/marginal_cost.py`. Reads committed git blobs and
//! repository files only; no Python and no network. **Not on the verdict path.**

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

use crate::tools::csv;
use crate::tools::gov_util;
use crate::tools::measurement_regex::Regex;
use crate::tools::measurement_util::{
    abs_norm, default_root, read_json_str_py, read_text, sha256_bytes, write_text_atomic, PValue,
};

pub const SCHEMA: &str = "tekmerion.marginal-cost/1";
pub const TICKET: &str = "T11.111.3";
pub const RECEIPT: &str = "XCII.688";
pub const COVERAGE_REL: &str = "research/axis-a/coverage.csv";
pub const CURRENT_EMISSION_REL: &str = "research/axis-a/current-emission.csv";
pub const CONSTRUCTION_RECORDS_REL: &str = "research/axis-a/construction-records";
pub const HAND_CHOICES_REL: &str = "research/axis-a/construction-records/hand-choices.csv";
pub const RECEIPTS_REL: &str = "research/receipts";
pub const SHARED_LIBRARY_REL: &str = "research/dev-corpus/shared";
pub const DEFAULT_JSON_REL: &str = "research/axis-a/marginal-cost.json";
pub const DEFAULT_MD_REL: &str = "research/axis-a/marginal-cost.md";
pub const START_MARKER: &str = "<!-- TEKMERION_HARNESS_SESSIONS -->";
pub const END_MARKER: &str = "<!-- END TEKMERION_HARNESS_SESSIONS -->";

pub const PRIMITIVE_DEFINITION: &str = "Count of named reusable mathematical primitives in three committed structured inventories: pub const NAME: &str declarations in src/tools/arith_derive/pass_close_primitives.rs; lemmas[].id in research/axis-a/kernel-lemmas.json; lemmas[].name in research/axis-a/conservation-lemmas.json. It is not a count of every lemma proved, and a lemma added without a new named declaration in these inventories is not counted.";
pub const SESSION_DEFINITION: &str = "A measured kernel session is one command recorded by tools/cap.sh and summarised in a committed receipt marker block by tools/session_budget.py as kernel_sessions=<n> elapsed_s=<x>; it counts capped harness sessions (compile, link, kernel run and retry), not only kernel verdict attempts. Block lines may carry an optional ledger label prefix.";
pub const MISSING_SESSION_REASON: &str = "not-recorded: no receipt introduced in this window carries a parseable TEKMERION_HARNESS_SESSIONS footer (footer instrumentation starts at XCII.654; earlier sessions and elapsed time are not recorded)";

fn obj(entries: Vec<(&str, PValue)>) -> PValue {
    PValue::obj(entries)
}

fn val<'a>(value: &'a PValue, key: &str) -> &'a PValue {
    static NULL: PValue = PValue::Null;
    value.get(key).unwrap_or(&NULL)
}

fn truthy(value: &PValue) -> bool {
    match value {
        PValue::Null => false,
        PValue::Bool(b) => *b,
        PValue::Int(i) => *i != 0,
        PValue::UInt(u) => *u != 0,
        PValue::Float(f) => *f != 0.0,
        PValue::Str(s) => !s.is_empty(),
        PValue::Arr(a) => !a.is_empty(),
        PValue::Obj(o) => !o.is_empty(),
    }
}

fn py_str(value: &PValue) -> String {
    match value {
        PValue::Null => "None".to_string(),
        PValue::Bool(true) => "True".to_string(),
        PValue::Bool(false) => "False".to_string(),
        PValue::Int(i) => i.to_string(),
        PValue::UInt(u) => u.to_string(),
        PValue::Float(f) => crate::tools::measurement_util::py_float_repr(*f),
        PValue::Str(s) => s.clone(),
        other => other.dumps_compact(false, true),
    }
}

// ---------------------------------------------------------------------------
// Exact decimal (mantissa * 10^-scale), ROUND_HALF_UP for positive values.
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Decimal {
    mantissa: i128,
    scale: u32,
}

impl Decimal {
    pub fn zero() -> Self {
        Decimal {
            mantissa: 0,
            scale: 0,
        }
    }

    pub fn parse(text: &str) -> Result<Self, String> {
        let trimmed = text.trim();
        if trimmed.is_empty() {
            return Err(format!("not a decimal: '{text}'"));
        }
        let mut sign = 1i128;
        let mut body = trimmed;
        if let Some(rest) = body.strip_prefix('-') {
            sign = -1;
            body = rest;
        } else if let Some(rest) = body.strip_prefix('+') {
            body = rest;
        }
        if body.is_empty()
            || !body.chars().all(|c| c.is_ascii_digit() || c == '.')
            || body.matches('.').count() > 1
        {
            return Err(format!("not a decimal: '{text}'"));
        }
        let (int_part, frac_part) = match body.split_once('.') {
            Some((a, b)) => (a, b),
            None => (body, ""),
        };
        if int_part.is_empty() && frac_part.is_empty() {
            return Err(format!("not a decimal: '{text}'"));
        }
        let digits = format!("{int_part}{frac_part}");
        let mantissa: i128 = digits
            .parse::<i128>()
            .map_err(|_| format!("not a decimal: '{text}'"))?
            * sign;
        Ok(Decimal {
            mantissa,
            scale: frac_part.len() as u32,
        })
    }

    fn pow10(n: u32) -> i128 {
        10i128.pow(n)
    }

    fn align(&self, other: &Decimal) -> (i128, i128, u32) {
        let scale = self.scale.max(other.scale);
        let a = self.mantissa * Self::pow10(scale - self.scale);
        let b = other.mantissa * Self::pow10(scale - other.scale);
        (a, b, scale)
    }

    pub fn add(&self, other: &Decimal) -> Decimal {
        let (a, b, scale) = self.align(other);
        Decimal {
            mantissa: a + b,
            scale,
        }
    }

    pub fn cmp_val(&self, other: &Decimal) -> std::cmp::Ordering {
        let (a, b, _) = self.align(other);
        a.cmp(&b)
    }

    pub fn is_negative(&self) -> bool {
        self.mantissa < 0
    }

    /// Quantize to `scale` fractional digits, ROUND_HALF_UP on magnitude.
    pub fn quantize(&self, scale: u32) -> Decimal {
        if self.scale == scale {
            return *self;
        }
        if self.scale < scale {
            return Decimal {
                mantissa: self.mantissa * Self::pow10(scale - self.scale),
                scale,
            };
        }
        let diff = self.scale - scale;
        let divisor = Self::pow10(diff);
        let sign = if self.mantissa < 0 { -1 } else { 1 };
        let abs = self.mantissa.abs();
        let q = abs / divisor;
        let r = abs % divisor;
        let rounded = if r * 2 >= divisor { q + 1 } else { q };
        Decimal {
            mantissa: sign * rounded,
            scale,
        }
    }

    /// ROUND_HALF_UP division to `scale` fractional digits.
    pub fn div_to_scale(&self, denom: &Decimal, scale: u32) -> Result<Decimal, String> {
        if denom.mantissa == 0 {
            return Err("division by zero".to_string());
        }
        let (a, b, _) = self.align(denom);
        // quotient at target scale: (a / b) * 10^scale = a * 10^scale / b
        let sign = if (a < 0) ^ (b < 0) { -1 } else { 1 };
        let abs_a = a.abs();
        let abs_b = b.abs();
        let scaled = abs_a
            .checked_mul(Self::pow10(scale))
            .ok_or_else(|| "decimal overflow".to_string())?;
        let q = scaled / abs_b;
        let r = scaled % abs_b;
        let rounded = if r * 2 >= abs_b { q + 1 } else { q };
        Ok(Decimal {
            mantissa: sign * rounded,
            scale,
        })
    }

    pub fn to_plain_string(&self) -> String {
        let negative = self.mantissa < 0;
        let digits = self.mantissa.abs().to_string();
        let scale = self.scale as usize;
        let text = if scale == 0 {
            digits
        } else if digits.len() <= scale {
            format!("0.{}{}", "0".repeat(scale - digits.len()), digits)
        } else {
            let split = digits.len() - scale;
            format!("{}.{}", &digits[..split], &digits[split..])
        };
        if negative {
            format!("-{text}")
        } else {
            text
        }
    }

    pub fn to_fixed_string(&self, digits: u32) -> String {
        self.quantize(digits).to_plain_string()
    }
}

const QUANTUM_S: u32 = 3;
const QUANTUM_RATIO: u32 = 6;

fn parse_decimal(value: &str, label: &str) -> Result<Decimal, String> {
    let number =
        Decimal::parse(value).map_err(|_| format!("{label} is not a decimal: '{value}'"))?;
    if number.is_negative() {
        return Err(format!(
            "{label} is not a finite non-negative decimal: '{value}'"
        ));
    }
    Ok(number)
}

pub fn fmt_seconds(value: &Decimal) -> String {
    value.to_fixed_string(QUANTUM_S)
}

pub fn fmt_ratio(numerator: &Decimal, denominator: &Decimal) -> Result<String, String> {
    Ok(numerator
        .div_to_scale(denominator, QUANTUM_RATIO)?
        .to_plain_string())
}

fn ratio_block(
    numerator: Option<&RatioNum>,
    denominator: i64,
    numerator_key: &str,
    status_if_missing: &str,
    missing_reason: &str,
) -> Result<PValue, String> {
    let Some(num) = numerator else {
        return Ok(obj(vec![
            ("value", PValue::Null),
            ("numerator", PValue::Null),
            ("numerator_field", PValue::str(numerator_key)),
            ("denominator", PValue::Int(denominator)),
            ("denominator_field", PValue::str("accepted_delta")),
            ("status", PValue::str(status_if_missing)),
            ("reason", PValue::str(missing_reason)),
        ]));
    };
    let numerator_value = match num {
        RatioNum::Int(i) => PValue::Int(*i),
        RatioNum::Dec(d) => PValue::Str(d.to_plain_string()),
    };
    if denominator <= 0 {
        return Ok(obj(vec![
            ("value", PValue::Null),
            ("numerator", numerator_value),
            ("numerator_field", PValue::str(numerator_key)),
            ("denominator", PValue::Int(denominator)),
            ("denominator_field", PValue::str("accepted_delta")),
            ("status", PValue::str("no-positive-denominator")),
            (
                "reason",
                PValue::str(
                    "window accepted_delta <= 0; a per-additional-theorem ratio is not defined",
                ),
            ),
        ]));
    }
    let numerator_dec = match num {
        RatioNum::Int(i) => Decimal {
            mantissa: *i as i128,
            scale: 0,
        },
        RatioNum::Dec(d) => *d,
    };
    let denominator_dec = Decimal {
        mantissa: denominator as i128,
        scale: 0,
    };
    let value = fmt_ratio(&numerator_dec, &denominator_dec)?;
    Ok(obj(vec![
        ("value", PValue::Str(value)),
        ("numerator", numerator_value),
        ("numerator_field", PValue::str(numerator_key)),
        ("denominator", PValue::Int(denominator)),
        ("denominator_field", PValue::str("accepted_delta")),
        ("status", PValue::str("derived")),
        ("reason", PValue::Null),
    ]))
}

enum RatioNum {
    Int(i64),
    Dec(Decimal),
}

fn sorted_counts<I: IntoIterator<Item = String>>(values: I) -> Vec<(String, i64)> {
    let mut counts: BTreeMap<String, i64> = BTreeMap::new();
    for v in values {
        *counts.entry(v).or_insert(0) += 1;
    }
    counts.into_iter().collect()
}

fn counts_value(entries: &[(String, i64)]) -> PValue {
    PValue::Obj(
        entries
            .iter()
            .map(|(k, v)| (k.clone(), PValue::Int(*v)))
            .collect(),
    )
}

fn count_of(entries: &[(String, i64)], key: &str) -> i64 {
    entries
        .iter()
        .find(|(k, _)| k == key)
        .map(|(_, v)| *v)
        .unwrap_or(0)
}

// ---------------------------------------------------------------------------
// git access
// ---------------------------------------------------------------------------

fn git_bytes(root: &Path, args: &[String], check: bool) -> Result<Vec<u8>, String> {
    let mut argv: Vec<String> = vec![
        "git".to_string(),
        "-C".to_string(),
        root.to_string_lossy().into_owned(),
    ];
    argv.extend(args.iter().cloned());
    let output = crate::tools::subprocess::run(
        &argv,
        &crate::tools::subprocess::SubprocessOptions::default(),
    )
    .map_err(|e| e.to_string())?;
    if check && !output.success {
        let message = output.stderr_lossy().trim().to_string();
        return Err(format!("git {} failed: {message}", args.join(" ")));
    }
    Ok(output.stdout)
}

fn read_current(root: &Path, rel: &str) -> Result<Vec<u8>, String> {
    fs::read(root.join(rel)).map_err(|e| format!("{rel}: {e}"))
}

fn list_current_files(
    root: &Path,
    rel: &str,
    dir: &Path,
    suffix: &str,
    out: &mut Vec<String>,
) -> Result<(), String> {
    let mut entries: Vec<PathBuf> = fs::read_dir(dir)
        .map_err(|e| format!("{rel}: {e}"))?
        .filter_map(|entry| entry.ok().map(|e| e.path()))
        .collect();
    entries.sort();
    for path in entries {
        if path.is_dir() {
            list_current_files(root, rel, &path, suffix, out)?;
            continue;
        }
        let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
        if !name.ends_with(suffix) {
            continue;
        }
        let relative = path
            .strip_prefix(root)
            .map_err(|e| format!("{rel}: {e}"))?
            .to_string_lossy()
            .replace('\\', "/");
        out.push(relative);
    }
    Ok(())
}

fn list_current(root: &Path, rel: &str, suffix: &str) -> Result<Vec<String>, String> {
    let mut out = Vec::new();
    list_current_files(root, rel, &root.join(rel), suffix, &mut out)?;
    out.sort();
    Ok(out)
}

fn read_blob(root: &Path, reference: &str, path: &str) -> Result<Option<Vec<u8>>, String> {
    let argv = vec![
        "git".to_string(),
        "-C".to_string(),
        root.to_string_lossy().into_owned(),
        "show".to_string(),
        format!("{reference}:{path}"),
    ];
    let output = crate::tools::subprocess::run(
        &argv,
        &crate::tools::subprocess::SubprocessOptions::default(),
    )
    .map_err(|e| e.to_string())?;
    if !output.success {
        return Ok(None);
    }
    Ok(Some(output.stdout))
}

fn list_tree(root: &Path, reference: &str, path: &str) -> Result<Vec<String>, String> {
    let raw = git_bytes(
        root,
        &[
            "ls-tree".to_string(),
            "-r".to_string(),
            "--name-only".to_string(),
            reference.to_string(),
            "--".to_string(),
            path.to_string(),
        ],
        true,
    )?;
    let text = String::from_utf8_lossy(&raw);
    let mut lines: Vec<String> = gov_util::splitlines_py(&text)
        .iter()
        .filter(|line| !line.trim().is_empty())
        .map(|line| line.to_string())
        .collect();
    lines.sort();
    Ok(lines)
}

fn commit_of(root: &Path, reference: &str) -> Result<String, String> {
    let raw = git_bytes(
        root,
        &[
            "rev-list".to_string(),
            "-n1".to_string(),
            reference.to_string(),
        ],
        true,
    )?;
    Ok(String::from_utf8_lossy(&raw).trim().to_string())
}

fn is_ancestor(root: &Path, older: &str, newer: &str) -> Result<bool, String> {
    let output = crate::tools::subprocess::run(
        &[
            "git".to_string(),
            "-C".to_string(),
            root.to_string_lossy().into_owned(),
            "merge-base".to_string(),
            "--is-ancestor".to_string(),
            older.to_string(),
            newer.to_string(),
        ],
        &crate::tools::subprocess::SubprocessOptions::default(),
    )
    .map_err(|e| e.to_string())?;
    match output.exit_code {
        Some(0) => Ok(true),
        Some(1) => Ok(false),
        _ => Err(format!(
            "git merge-base --is-ancestor {older} {newer} failed: {}",
            output.stderr_lossy().trim()
        )),
    }
}

fn first_add_commit(root: &Path, path: &str) -> Result<Option<String>, String> {
    let raw = git_bytes(
        root,
        &[
            "log".to_string(),
            "--reverse".to_string(),
            "--diff-filter=A".to_string(),
            "--format=%H".to_string(),
            "HEAD".to_string(),
            "--".to_string(),
            path.to_string(),
        ],
        true,
    )?;
    let text = String::from_utf8_lossy(&raw);
    Ok(gov_util::splitlines_py(&text)
        .iter()
        .map(|s| s.trim())
        .find(|s| !s.is_empty())
        .map(str::to_string))
}

fn display_path(path: &Path, root: &Path) -> String {
    let resolved = abs_norm(path);
    let root_resolved = abs_norm(root);
    match resolved.strip_prefix(&root_resolved) {
        Ok(rel) => rel.to_string_lossy().replace('\\', "/"),
        Err(_) => path.to_string_lossy().replace('\\', "/"),
    }
}

// ---------------------------------------------------------------------------
// input recorder
// ---------------------------------------------------------------------------

#[derive(Default)]
struct InputRecorder {
    entries: BTreeMap<(String, String, String), PValue>,
}

impl InputRecorder {
    fn add(
        &mut self,
        reference: &str,
        commit: Option<&str>,
        path: &str,
        data: &[u8],
        role: &str,
    ) -> String {
        let digest = sha256_bytes(data);
        let key = (
            reference.to_string(),
            commit.unwrap_or("").to_string(),
            path.to_string(),
        );
        if let Some(entry) = self.entries.get_mut(&key) {
            if let Some(PValue::Arr(roles)) = entry.get_mut("roles") {
                if !roles.iter().any(|r| r.as_str() == Some(role)) {
                    roles.push(PValue::str(role));
                    roles.sort_by(|a, b| a.as_str().unwrap_or("").cmp(b.as_str().unwrap_or("")));
                }
            }
        } else {
            let entry = obj(vec![
                ("path", PValue::str(path)),
                ("ref", PValue::str(reference)),
                (
                    "commit",
                    match commit {
                        Some(c) => PValue::str(c),
                        None => PValue::Null,
                    },
                ),
                ("sha256", PValue::Str(digest.clone())),
                ("roles", PValue::Arr(vec![PValue::str(role)])),
            ]);
            self.entries.insert(key, entry);
        }
        digest
    }

    fn entries(&self) -> Vec<PValue> {
        let mut keys: Vec<&(String, String, String)> = self.entries.keys().collect();
        keys.sort_by(|a, b| a.0.cmp(&b.0).then(a.2.cmp(&b.2)).then(a.1.cmp(&b.1)));
        keys.into_iter()
            .map(|k| self.entries.get(k).unwrap().clone())
            .collect()
    }
}

// ---------------------------------------------------------------------------
// coverage snapshots
// ---------------------------------------------------------------------------

type Row = BTreeMap<String, String>;

fn parse_construction(value: &str) -> (String, String) {
    match value.split_once(':') {
        Some((kind, path)) => (kind.trim().to_string(), path.trim().to_string()),
        None => (String::new(), value.trim().to_string()),
    }
}

fn row_get<'a>(row: &'a Row, key: &str) -> &'a str {
    row.get(key).map(String::as_str).unwrap_or("")
}

struct CoverageData {
    row_count: usize,
    statuses: Vec<(String, i64)>,
    accepted: BTreeMap<String, Row>,
    accepted_by_arch: Vec<(String, i64)>,
    accepted_by_op: Vec<(String, i64)>,
    accepted_by_family: Vec<(String, i64)>,
    accepted_by_provenance: Vec<(String, i64)>,
    accepted_by_solver: Vec<(String, i64)>,
    accepted_by_construction_kind: Vec<(String, i64)>,
}

fn parse_coverage(raw: &[u8], label: &str) -> Result<CoverageData, String> {
    let text = std::str::from_utf8(raw).map_err(|e| format!("{label}: invalid utf-8: {e}"))?;
    let records = csv::parse(text)?;
    let Some((header, body)) = records.split_first() else {
        return Err(format!("{label}: coverage CSV columns are incomplete"));
    };
    let header_set: BTreeSet<&str> = header.iter().map(String::as_str).collect();
    let required = [
        "task",
        "arch",
        "op",
        "family",
        "status",
        "solver",
        "provenance",
        "construction",
    ];
    if !required.iter().all(|r| header_set.contains(r)) {
        return Err(format!("{label}: coverage CSV columns are incomplete"));
    }
    let mut rows: Vec<Row> = Vec::new();
    for record in body {
        let mut row = Row::new();
        for (k, v) in header.iter().zip(record.iter()) {
            row.insert(k.clone(), v.clone());
        }
        rows.push(row);
    }
    let tasks: BTreeSet<String> = rows
        .iter()
        .map(|r| row_get(r, "task").to_string())
        .collect();
    if tasks.len() != rows.len() {
        return Err(format!("{label}: duplicate task ids in coverage CSV"));
    }
    let accepted: BTreeMap<String, Row> = rows
        .iter()
        .filter(|r| row_get(r, "status") == "official_accepted")
        .map(|r| (row_get(r, "task").to_string(), r.clone()))
        .collect();
    let statuses = sorted_counts(rows.iter().map(|r| row_get(r, "status").to_string()));
    let accepted_rows: Vec<&Row> = accepted.values().collect();
    Ok(CoverageData {
        row_count: rows.len(),
        statuses,
        accepted_by_arch: sorted_counts(
            accepted_rows.iter().map(|r| row_get(r, "arch").to_string()),
        ),
        accepted_by_op: sorted_counts(accepted_rows.iter().map(|r| row_get(r, "op").to_string())),
        accepted_by_family: sorted_counts(
            accepted_rows
                .iter()
                .map(|r| row_get(r, "family").to_string()),
        ),
        accepted_by_provenance: sorted_counts(
            accepted_rows
                .iter()
                .map(|r| row_get(r, "provenance").to_string()),
        ),
        accepted_by_solver: sorted_counts(
            accepted_rows
                .iter()
                .map(|r| row_get(r, "solver").to_string()),
        ),
        accepted_by_construction_kind: sorted_counts(
            accepted_rows
                .iter()
                .map(|r| parse_construction(row_get(r, "construction")).0),
        ),
        accepted,
    })
}

// ---------------------------------------------------------------------------
// construction records and hand-choices ledger
// ---------------------------------------------------------------------------

fn record_hand_summary(doc: &PValue, label: &str) -> Result<BTreeMap<String, PValue>, String> {
    if doc.as_obj().is_none() {
        return Err(format!("{label}: construction record is not an object"));
    }
    let task_value = doc.get("task").cloned().unwrap_or(PValue::Null);
    let task_raw = if truthy(&task_value) {
        py_str(&task_value)
    } else {
        "".to_string()
    };
    let task = task_raw.trim().to_string();
    if task.is_empty() {
        return Err(format!("{label}: construction record has no task"));
    }
    let choices = val(doc, "hand_choices");
    if choices.as_obj().is_none() {
        return Err(format!("{label}: record has no hand_choices object"));
    }
    let inventory = choices
        .get("hand_authored_texts")
        .cloned()
        .unwrap_or(PValue::Arr(vec![]));
    let inventory_arr = inventory
        .as_arr()
        .ok_or_else(|| format!("{label}: hand_authored_texts is not an array"))?;
    let mut texts_total = 0i64;
    let mut text_entries = 0i64;
    let mut routine_texts = 0i64;
    let mut decisions_total = 0i64;
    let mut decisions_routine = 0i64;
    let mut lines_total = 0i64;
    for (position, entry) in inventory_arr.iter().enumerate() {
        if entry.as_obj().is_none() {
            return Err(format!(
                "{label}: hand_authored_texts[{position}] is not an object"
            ));
        }
        let kind_value = entry.get("kind").cloned().unwrap_or(PValue::Null);
        let kind = if truthy(&kind_value) {
            py_str(&kind_value)
        } else {
            "text".to_string()
        };
        let routine = matches!(entry.get("routine_specific"), Some(PValue::Bool(true)));
        let used = matches!(entry.get("used_by_emitter"), Some(PValue::Bool(true)));
        let independent = matches!(entry.get("independently_derived"), Some(PValue::Bool(true)));
        if kind == "text" {
            text_entries += 1;
            if routine && used && !independent {
                routine_texts += 1;
                let lines = entry.get("lines").cloned().unwrap_or(PValue::Int(0));
                if let Some(n) = lines.as_i64() {
                    if !matches!(lines, PValue::Bool(_)) && n > 0 {
                        lines_total += n;
                    }
                }
            }
        } else if kind == "decision" {
            decisions_total += 1;
            if routine && used && !independent {
                decisions_routine += 1;
            }
        } else {
            return Err(format!(
                "{label}: unknown hand_authored_texts kind '{kind}'"
            ));
        }
        let _ = &mut texts_total;
    }
    let still = choices.get("still_hand_supplied").cloned();
    let still = match still {
        Some(PValue::Int(n)) if n >= 0 => n,
        Some(PValue::UInt(u)) if u <= i64::MAX as u64 => u as i64,
        _ => {
            if let Some(items) = choices.get("items").and_then(PValue::as_arr) {
                items
                    .iter()
                    .filter(|item| {
                        item.as_obj().is_some()
                            && item.get_str("state") == Some("still_hand_supplied")
                    })
                    .count() as i64
            } else {
                0
            }
        }
    };
    let count_value = choices.get("count").cloned().unwrap_or(PValue::Null);
    let count = match count_value {
        PValue::Int(n) if n >= 0 => n,
        PValue::UInt(u) if u <= i64::MAX as u64 => u as i64,
        _ => {
            return Err(format!(
                "{label}: hand_choices.count is not a non-negative integer"
            ))
        }
    };
    let exposure = doc.get("exposure").cloned().unwrap_or(PValue::Null);
    let (exposure_class, human_proof_consulted) = if exposure.as_obj().is_some() {
        (
            exposure
                .get("exposure_class")
                .cloned()
                .unwrap_or(PValue::Null),
            exposure
                .get("human_proof_consulted")
                .cloned()
                .unwrap_or(PValue::Null),
        )
    } else {
        (PValue::Null, PValue::Null)
    };
    let mut out: BTreeMap<String, PValue> = BTreeMap::new();
    out.insert("task".to_string(), PValue::Str(task));
    out.insert("record_path".to_string(), PValue::str(label));
    out.insert("method".to_string(), val(doc, "method").clone());
    out.insert(
        "independently_constructed".to_string(),
        val(doc, "independently_constructed").clone(),
    );
    out.insert(
        "emitter_reproduces".to_string(),
        val(doc, "emitter_reproduces").clone(),
    );
    out.insert("hand_choice_count".to_string(), PValue::Int(count));
    out.insert("still_hand_supplied".to_string(), PValue::Int(still));
    out.insert(
        "routine_specific_hand_authored_texts".to_string(),
        PValue::Int(routine_texts),
    );
    out.insert(
        "hand_authored_decisions".to_string(),
        PValue::Int(decisions_total),
    );
    out.insert(
        "routine_specific_hand_authored_decisions".to_string(),
        PValue::Int(decisions_routine),
    );
    out.insert(
        "hand_authored_text_entries_total".to_string(),
        PValue::Int(text_entries),
    );
    out.insert(
        "hand_authored_texts_total".to_string(),
        PValue::Int(texts_total),
    );
    out.insert(
        "routine_specific_hand_authored_text_source_lines".to_string(),
        PValue::Int(lines_total),
    );
    out.insert(
        "exposure_class".to_string(),
        if exposure_class.is_null() {
            PValue::str("not-recorded")
        } else {
            exposure_class
        },
    );
    out.insert(
        "human_proof_consulted".to_string(),
        if human_proof_consulted.is_null() {
            PValue::str("not-recorded")
        } else {
            human_proof_consulted
        },
    );
    Ok(out)
}

fn map_get_int(map: &BTreeMap<String, PValue>, key: &str) -> i64 {
    map.get(key).and_then(PValue::as_i64).unwrap_or(0)
}

fn map_get_str(map: &BTreeMap<String, PValue>, key: &str) -> String {
    map.get(key)
        .map(py_str)
        .unwrap_or_else(|| "None".to_string())
}

fn summarize_record_docs(records: &[(String, Vec<u8>, PValue)]) -> Result<PValue, String> {
    let mut summaries: Vec<BTreeMap<String, PValue>> = Vec::new();
    for (path, _raw, doc) in records {
        summaries.push(record_hand_summary(doc, path)?);
    }
    let mut tasks: Vec<String> = summaries.iter().map(|s| map_get_str(s, "task")).collect();
    tasks.sort();
    let methods = sorted_counts(summaries.iter().map(|s| map_get_str(s, "method")));
    let exposure = sorted_counts(
        summaries
            .iter()
            .map(|s| s.get("exposure_class").map(py_str).unwrap_or_default()),
    );
    let class_flag = |s: &BTreeMap<String, PValue>, key: &str| -> String {
        match s.get(key) {
            Some(PValue::Bool(true)) => "true".to_string(),
            Some(PValue::Bool(false)) => "false".to_string(),
            _ => "not-recorded".to_string(),
        }
    };
    let independent = sorted_counts(
        summaries
            .iter()
            .map(|s| class_flag(s, "independently_constructed")),
    );
    let emitter = sorted_counts(
        summaries
            .iter()
            .map(|s| class_flag(s, "emitter_reproduces")),
    );
    let sum_field = |key: &str| -> i64 { summaries.iter().map(|s| map_get_int(s, key)).sum() };
    Ok(obj(vec![
        ("record_count", PValue::Int(summaries.len() as i64)),
        (
            "tasks",
            PValue::Arr(tasks.into_iter().map(PValue::Str).collect()),
        ),
        ("methods", counts_value(&methods)),
        ("exposure_classes", counts_value(&exposure)),
        ("independently_constructed", counts_value(&independent)),
        ("emitter_reproduces", counts_value(&emitter)),
        (
            "hand_choice_count",
            PValue::Int(sum_field("hand_choice_count")),
        ),
        (
            "still_hand_supplied",
            PValue::Int(sum_field("still_hand_supplied")),
        ),
        (
            "routine_specific_hand_authored_texts",
            PValue::Int(sum_field("routine_specific_hand_authored_texts")),
        ),
        (
            "routine_specific_hand_authored_decisions",
            PValue::Int(sum_field("routine_specific_hand_authored_decisions")),
        ),
        (
            "hand_authored_decisions",
            PValue::Int(sum_field("hand_authored_decisions")),
        ),
        (
            "hand_authored_text_entries_total",
            PValue::Int(sum_field("hand_authored_text_entries_total")),
        ),
        (
            "routine_specific_hand_authored_text_source_lines",
            PValue::Int(sum_field(
                "routine_specific_hand_authored_text_source_lines",
            )),
        ),
    ]))
}

fn parse_hand_choices_csv(raw: &[u8], label: &str) -> Result<Vec<Row>, String> {
    let text = std::str::from_utf8(raw).map_err(|e| format!("{label}: invalid utf-8: {e}"))?;
    let records = csv::parse(text)?;
    let Some((header, body)) = records.split_first() else {
        return Err(format!("{label}: hand-choices CSV has no header"));
    };
    let header_set: BTreeSet<&str> = header.iter().map(String::as_str).collect();
    let required = [
        "task",
        "count",
        "still_hand_supplied",
        "routine_specific_hand_authored_texts",
        "record_sha256",
    ];
    if !required.iter().all(|r| header_set.contains(r)) {
        return Err(format!("{label}: hand-choices CSV columns are incomplete"));
    }
    let mut rows: Vec<Row> = Vec::new();
    let mut seen: BTreeSet<String> = BTreeSet::new();
    for record in body {
        let mut row = Row::new();
        for (k, v) in header.iter().zip(record.iter()) {
            row.insert(k.clone(), v.clone());
        }
        let task = row_get(&row, "task").to_string();
        if !seen.insert(task) {
            return Err(format!("{label}: duplicate task rows in hand-choices CSV"));
        }
        rows.push(row);
    }
    Ok(rows)
}

fn summarize_hand_choices_csv(rows: &[Row], path: &str, present: bool) -> PValue {
    if !present {
        return obj(vec![
            ("path", PValue::str(path)),
            ("present", PValue::Bool(false)),
            ("rows", PValue::Null),
            ("sum_count", PValue::Null),
            ("sum_routine_specific_hand_authored_texts", PValue::Null),
            ("sum_still_hand_supplied", PValue::Null),
        ]);
    }
    let sum_int = |key: &str| -> i64 {
        rows.iter()
            .map(|r| row_get(r, key).trim().parse::<i64>().unwrap_or(0))
            .sum()
    };
    obj(vec![
        ("path", PValue::str(path)),
        ("present", PValue::Bool(true)),
        ("rows", PValue::Int(rows.len() as i64)),
        ("sum_count", PValue::Int(sum_int("count"))),
        (
            "sum_routine_specific_hand_authored_texts",
            PValue::Int(sum_int("routine_specific_hand_authored_texts")),
        ),
        (
            "sum_still_hand_supplied",
            PValue::Int(sum_int("still_hand_supplied")),
        ),
    ])
}

fn crosscheck_hand_choices(
    records: &[(String, Vec<u8>, PValue)],
    ledger_rows: &[Row],
) -> Result<Vec<String>, String> {
    let mut problems = Vec::new();
    let by_task: BTreeMap<String, &Row> = ledger_rows
        .iter()
        .map(|row| (row_get(row, "task").to_string(), row))
        .collect();
    let mut record_tasks: BTreeSet<String> = BTreeSet::new();
    for (path, raw, doc) in records {
        let summary = record_hand_summary(doc, path)?;
        let task = map_get_str(&summary, "task");
        record_tasks.insert(task.clone());
        let Some(row) = by_task.get(&task) else {
            problems.push(format!("missing-hand-choices-row:{task}"));
            continue;
        };
        let digest = sha256_bytes(raw);
        if row_get(row, "record_sha256") != digest {
            problems.push(format!(
                "record-sha-mismatch:{task}:{}!={digest}",
                row_get(row, "record_sha256")
            ));
        }
        let expected = [
            ("count", map_get_int(&summary, "hand_choice_count")),
            (
                "still_hand_supplied",
                map_get_int(&summary, "still_hand_supplied"),
            ),
            (
                "routine_specific_hand_authored_texts",
                map_get_int(&summary, "routine_specific_hand_authored_texts"),
            ),
        ];
        for (column, value) in expected {
            match row_get(row, column).parse::<i64>() {
                Ok(actual) => {
                    if actual != value {
                        problems.push(format!(
                            "hand-choices-count-mismatch:{task}:{column}:{actual}!={value}"
                        ));
                    }
                }
                Err(_) => problems.push(format!("hand-choices-non-integer:{task}:{column}")),
            }
        }
    }
    let extra: Vec<String> = by_task
        .keys()
        .filter(|t| !record_tasks.contains(*t))
        .cloned()
        .collect();
    for task in extra {
        problems.push(format!("extra-hand-choices-row:{task}"));
    }
    Ok(problems)
}

fn parse_primitive_inventory(kind: &str, raw: &[u8], label: &str) -> Result<Vec<String>, String> {
    let text = std::str::from_utf8(raw).map_err(|e| format!("{label}: invalid utf-8: {e}"))?;
    let mut names: Vec<String> = Vec::new();
    if kind == "rust_pub_const_str" {
        let re = Regex::new(r"^pub const ([A-Z0-9_]+):\s*&str\s*=").map_err(|e| e.to_string())?;
        let re_m = Regex::new_with(
            r"^pub const ([A-Z0-9_]+):\s*&str\s*=",
            crate::tools::measurement_regex::RegexOptions {
                ignore_case: false,
                multiline: true,
                dotall: false,
            },
        )
        .map_err(|e| e.to_string())?;
        let _ = re;
        let _ = re_m;
        // Multiline: scan each line for the anchored declaration.
        let line_re =
            Regex::new(r"^pub const ([A-Z0-9_]+):\s*&str\s*=").map_err(|e| e.to_string())?;
        for line in gov_util::splitlines_py(text) {
            if let Some(m) = line_re.find(line) {
                if let Some(name) = m.group(line, 1) {
                    names.push(name.to_string());
                }
            }
        }
    } else if kind == "json_lemmas_id" || kind == "json_lemmas_name" {
        let document =
            read_json_str_py(text).map_err(|error| format!("{label}: invalid JSON: {error}"))?;
        let lemmas = document
            .get("lemmas")
            .and_then(PValue::as_arr)
            .ok_or_else(|| format!("{label}: lemmas is not an array"))?;
        let field = if kind == "json_lemmas_id" {
            "id"
        } else {
            "name"
        };
        for (position, lemma) in lemmas.iter().enumerate() {
            if lemma.as_obj().is_none() {
                return Err(format!("{label}: lemmas[{position}].{field} is missing"));
            }
            let value = lemma.get(field).cloned().unwrap_or(PValue::Null);
            let text_value = if truthy(&value) {
                py_str(&value).trim().to_string()
            } else {
                "".to_string()
            };
            if text_value.is_empty() {
                return Err(format!("{label}: lemmas[{position}].{field} is missing"));
            }
            names.push(text_value);
        }
    } else {
        return Err(format!("unknown primitive inventory kind '{kind}'"));
    }
    let unique: BTreeSet<&String> = names.iter().collect();
    if unique.len() != names.len() {
        return Err(format!("{label}: duplicate primitive names"));
    }
    names.sort();
    Ok(names)
}

struct Snapshot {
    label: String,
    value: PValue,
    accepted: BTreeMap<String, Row>,
}

fn load_snapshot(
    root: &Path,
    label: &str,
    reference: &str,
    commit: Option<&str>,
    raw_coverage: &[u8],
    recorder: &mut InputRecorder,
    coverage_role: &str,
) -> Result<Snapshot, String> {
    let coverage = parse_coverage(raw_coverage, &format!("coverage@{label}"))?;
    recorder.add(reference, commit, COVERAGE_REL, raw_coverage, coverage_role);
    let blob_ref = commit.unwrap_or(reference);
    let mut snapshot = obj(vec![
        ("label", PValue::str(label)),
        ("ref", PValue::str(reference)),
        (
            "commit",
            match commit {
                Some(c) => PValue::str(c),
                None => PValue::Null,
            },
        ),
        ("coverage_sha256", PValue::Str(sha256_bytes(raw_coverage))),
        ("coverage_rows", PValue::Int(coverage.row_count as i64)),
        ("statuses", counts_value(&coverage.statuses)),
        ("accepted", PValue::Int(coverage.accepted.len() as i64)),
        ("accepted_by_arch", counts_value(&coverage.accepted_by_arch)),
        ("accepted_by_op", counts_value(&coverage.accepted_by_op)),
        (
            "accepted_by_family",
            counts_value(&coverage.accepted_by_family),
        ),
        (
            "accepted_by_provenance",
            counts_value(&coverage.accepted_by_provenance),
        ),
        (
            "accepted_by_solver",
            counts_value(&coverage.accepted_by_solver),
        ),
        (
            "accepted_by_construction_kind",
            counts_value(&coverage.accepted_by_construction_kind),
        ),
    ]);
    let mut categories: Vec<(String, PValue)> = Vec::new();
    let mut total_primitives = 0i64;
    let inventories = [
        (
            "conservation_lemmas",
            "research/axis-a/conservation-lemmas.json",
            "json_lemmas_name",
        ),
        (
            "kernel_lemmas",
            "research/axis-a/kernel-lemmas.json",
            "json_lemmas_id",
        ),
        (
            "pass_close_primitives",
            "src/tools/arith_derive/pass_close_primitives.rs",
            "rust_pub_const_str",
        ),
    ];
    for (name, path, kind) in inventories {
        let blob = if commit.is_none() {
            fs::read(root.join(path)).ok()
        } else {
            read_blob(root, blob_ref, path)?
        };
        match blob {
            None => categories.push((
                name.to_string(),
                obj(vec![
                    ("path", PValue::str(path)),
                    ("present", PValue::Bool(false)),
                    ("count", PValue::Null),
                    ("sha256", PValue::Null),
                    ("names", PValue::Null),
                ]),
            )),
            Some(blob) => {
                recorder.add(
                    reference,
                    commit,
                    path,
                    &blob,
                    "mathematical-primitive-inventory",
                );
                let names = parse_primitive_inventory(kind, &blob, &format!("{path}@{label}"))?;
                total_primitives += names.len() as i64;
                categories.push((
                    name.to_string(),
                    obj(vec![
                        ("path", PValue::str(path)),
                        ("present", PValue::Bool(true)),
                        ("count", PValue::Int(names.len() as i64)),
                        ("sha256", PValue::Str(sha256_bytes(&blob))),
                        (
                            "names",
                            PValue::Arr(names.into_iter().map(PValue::Str).collect()),
                        ),
                    ]),
                ));
            }
        }
    }
    snapshot.set(
        "mathematical_primitives",
        obj(vec![
            ("definition", PValue::str(PRIMITIVE_DEFINITION)),
            ("categories", PValue::Obj(categories)),
            ("total_count", PValue::Int(total_primitives)),
        ]),
    );
    let shared_paths = if commit.is_none() {
        list_current(root, SHARED_LIBRARY_REL, "")?
    } else {
        list_tree(root, blob_ref, SHARED_LIBRARY_REL)?
    };
    let mut shared_files = Vec::new();
    for path in &shared_paths {
        let blob = if commit.is_none() {
            read_current(root, path)?
        } else {
            read_blob(root, blob_ref, path)?
                .ok_or_else(|| format!("{path}@{label}: listed in tree but unreadable"))?
        };
        recorder.add(reference, commit, path, &blob, "shared-library-file");
        shared_files.push(obj(vec![
            ("path", PValue::Str(path.clone())),
            ("sha256", PValue::Str(sha256_bytes(&blob))),
        ]));
    }
    snapshot.set(
        "shared_library_files",
        obj(vec![
            ("path_prefix", PValue::str(SHARED_LIBRARY_REL)),
            ("count", PValue::Int(shared_files.len() as i64)),
            ("files", PValue::Arr(shared_files)),
        ]),
    );
    let record_paths: Vec<String> = if commit.is_none() {
        list_current(root, CONSTRUCTION_RECORDS_REL, ".construction.json")?
    } else {
        list_tree(root, blob_ref, CONSTRUCTION_RECORDS_REL)?
            .into_iter()
            .filter(|p| p.ends_with(".construction.json"))
            .collect()
    };
    let mut record_docs: Vec<(String, Vec<u8>, PValue)> = Vec::new();
    for path in record_paths {
        let raw = if commit.is_none() {
            read_current(root, &path)?
        } else {
            read_blob(root, blob_ref, &path)?
                .ok_or_else(|| format!("{path}@{label}: listed in tree but unreadable"))?
        };
        recorder.add(
            reference,
            commit,
            &path,
            &raw,
            "construction-record-snapshot",
        );
        let text =
            std::str::from_utf8(&raw).map_err(|e| format!("{path}@{label}: invalid utf-8: {e}"))?;
        let doc =
            read_json_str_py(text).map_err(|e| format!("{path}@{label}: invalid JSON: {e}"))?;
        record_docs.push((path, raw, doc));
    }
    let mut construction_summary = summarize_record_docs(&record_docs)?;
    let ledger_raw = if commit.is_none() {
        fs::read(root.join(HAND_CHOICES_REL)).ok()
    } else {
        read_blob(root, blob_ref, HAND_CHOICES_REL)?
    };
    let ledger_summary = match ledger_raw {
        None => summarize_hand_choices_csv(&[], HAND_CHOICES_REL, false),
        Some(raw) => {
            recorder.add(
                reference,
                commit,
                HAND_CHOICES_REL,
                &raw,
                "hand-choices-ledger-snapshot",
            );
            let rows = parse_hand_choices_csv(&raw, &format!("{HAND_CHOICES_REL}@{label}"))?;
            summarize_hand_choices_csv(&rows, HAND_CHOICES_REL, true)
        }
    };
    construction_summary.set("hand_choices_ledger", ledger_summary);
    snapshot.set("construction_records", construction_summary);
    Ok(Snapshot {
        label: label.to_string(),
        value: snapshot,
        accepted: coverage.accepted,
    })
}

// ---------------------------------------------------------------------------
// receipt footer parsing and erratum corrections
// ---------------------------------------------------------------------------

fn parse_summary_block(block: &str, label: &str) -> Result<PValue, String> {
    let re = Regex::new(
        r"^(?:(\S+)\s+)?kernel_sessions=(\d+)\s+elapsed_s=([0-9]+(?:\.[0-9]+)?)\s+max_session_s=([0-9]+(?:\.[0-9]+)?)\s+nonzero_rc=(\d+)$",
    )
    .map_err(|e| e.to_string())?;
    let mut components = Vec::new();
    let mut total_sessions: i64 = 0;
    let mut total_elapsed = Decimal::zero();
    let mut max_session = Decimal::zero();
    let mut total_nonzero: i64 = 0;
    let mut seen = false;
    for raw_line in gov_util::splitlines_py(block) {
        let line = raw_line.trim();
        if line.is_empty() {
            continue;
        }
        let matched = re
            .match_at(line, 0)
            .filter(|m| m.end == line.len())
            .ok_or_else(|| format!("{label}: unparsed footer line: '{line}'"))?;
        let sessions: i64 = matched
            .group(line, 2)
            .and_then(|s| s.parse().ok())
            .unwrap_or(0);
        let elapsed = parse_decimal(
            matched.group(line, 3).unwrap_or("0"),
            &format!("{label}:elapsed_s"),
        )?;
        let maximum = parse_decimal(
            matched.group(line, 4).unwrap_or("0"),
            &format!("{label}:max_session_s"),
        )?;
        let nonzero: i64 = matched
            .group(line, 5)
            .and_then(|s| s.parse().ok())
            .unwrap_or(0);
        seen = true;
        total_sessions += sessions;
        total_elapsed = total_elapsed.add(&elapsed);
        if maximum.cmp_val(&max_session) == std::cmp::Ordering::Greater {
            max_session = maximum;
        }
        total_nonzero += nonzero;
        components.push(obj(vec![
            (
                "label",
                match matched.group(line, 1) {
                    Some(l) => PValue::str(l),
                    None => PValue::Null,
                },
            ),
            ("kernel_sessions", PValue::Int(sessions)),
            ("elapsed_s", PValue::Str(fmt_seconds(&elapsed))),
            ("max_session_s", PValue::Str(fmt_seconds(&maximum))),
            ("nonzero_rc", PValue::Int(nonzero)),
        ]));
    }
    if !seen {
        return Err(format!("{label}: empty footer block"));
    }
    Ok(obj(vec![
        ("kernel_sessions", PValue::Int(total_sessions)),
        ("elapsed_s", PValue::Str(fmt_seconds(&total_elapsed))),
        ("max_session_s", PValue::Str(fmt_seconds(&max_session))),
        ("nonzero_rc", PValue::Int(total_nonzero)),
        ("components", PValue::Arr(components)),
    ]))
}

fn enclosing_fence(lines: &[&str], line_index: usize) -> Option<(usize, usize)> {
    let mut inside = false;
    let mut fence_start: Option<usize> = None;
    for (index, line) in lines.iter().enumerate().take(line_index + 1) {
        if line.trim().starts_with("```") {
            if !inside {
                inside = true;
                fence_start = Some(index);
            } else {
                inside = false;
                fence_start = None;
            }
        }
    }
    if !inside {
        return None;
    }
    let start = fence_start?;
    for (index, line) in lines.iter().enumerate().skip(line_index) {
        if line.trim().starts_with("```") {
            return Some((start, index));
        }
    }
    None
}

fn parse_receipt_markers(path: &str, raw: &[u8]) -> Result<(Option<PValue>, Vec<PValue>), String> {
    let text = std::str::from_utf8(raw).map_err(|e| format!("{path}: invalid utf-8: {e}"))?;
    let lines = gov_util::splitlines_py(text);
    let mut parsed: Option<PValue> = None;
    let mut skipped: Vec<PValue> = Vec::new();
    let digest = sha256_bytes(raw);
    let block_re = Regex::new(
        r"(?s)<!-- TEKMERION_HARNESS_SESSIONS -->\n(.*?)\n<!-- END TEKMERION_HARNESS_SESSIONS -->",
    )
    .map_err(|e| e.to_string())?;
    let fence_cat_re = Regex::new(r"^\s*\$\s*cat\s+(.+?)\s*$").map_err(|e| e.to_string())?;
    let receipt_re = Regex::new(r"--receipt\s+(\S+)").map_err(|e| e.to_string())?;
    for matched in block_re.find_iter(text) {
        let start_line = text[..matched.start].matches('\n').count();
        let block = matched.group(text, 1).unwrap_or("");
        let line_number = start_line + 1;
        if block.contains('<') || block.contains('>') {
            skipped.push(obj(vec![
                ("path", PValue::str(path)),
                ("sha256", PValue::Str(digest.clone())),
                ("line", PValue::Int(line_number as i64)),
                ("reason", PValue::str("non-numeric-template")),
            ]));
            continue;
        }
        if let Some((fstart, fend)) = enclosing_fence(&lines, start_line) {
            let fence_lines = &lines[fstart..=fend.min(lines.len() - 1)];
            let mut cat_paths: Vec<String> = Vec::new();
            let mut receipt_args: Vec<String> = Vec::new();
            for line in fence_lines {
                if let Some(m) = fence_cat_re.find(line) {
                    if let Some(p) = m.group(line, 1) {
                        cat_paths.push(p.trim_matches(|c| c == '\'' || c == '"').to_string());
                    }
                }
                if line.contains("session_budget.py") {
                    if let Some(m) = receipt_re.find(line) {
                        if let Some(p) = m.group(line, 1) {
                            receipt_args
                                .push(p.trim_matches(|c| c == '\'' || c == '"').to_string());
                        }
                    }
                }
            }
            if cat_paths.iter().any(|candidate| candidate != path) {
                skipped.push(obj(vec![
                    ("path", PValue::str(path)),
                    ("sha256", PValue::Str(digest.clone())),
                    ("line", PValue::Int(line_number as i64)),
                    ("reason", PValue::str("demo-or-quoted-other-receipt")),
                ]));
                continue;
            }
            if receipt_args.iter().any(|candidate| candidate != path) {
                skipped.push(obj(vec![
                    ("path", PValue::str(path)),
                    ("sha256", PValue::Str(digest.clone())),
                    ("line", PValue::Int(line_number as i64)),
                    ("reason", PValue::str("footer-for-other-receipt")),
                ]));
                continue;
            }
        }
        match parse_summary_block(block, &format!("{path}:{line_number}")) {
            Err(_) => {
                skipped.push(obj(vec![
                    ("path", PValue::str(path)),
                    ("sha256", PValue::Str(digest.clone())),
                    ("line", PValue::Int(line_number as i64)),
                    ("reason", PValue::str("unparsed-footer-block")),
                ]));
                continue;
            }
            Ok(stats) => {
                if parsed.is_some() {
                    return Err(format!("{path}: more than one measured footer block"));
                }
                parsed = Some(stats);
            }
        }
    }
    Ok((parsed, skipped))
}

fn parse_erratum_corrections(
    receipt_texts: &BTreeMap<String, (Vec<u8>, String)>,
) -> Result<BTreeMap<String, PValue>, String> {
    let mut corrections: BTreeMap<String, PValue> = BTreeMap::new();
    let target_re = Regex::new(r"\*\*Historical receipt left untouched:\*\*\s+`([^`]+)`")
        .map_err(|e| e.to_string())?;
    let block_re = Regex::new(r"```[^\n]*\n(.*?)\n```").map_err(|e| e.to_string())?;
    let options = crate::tools::measurement_regex::RegexOptions {
        ignore_case: false,
        multiline: false,
        dotall: true,
    };
    let block_re_dotall =
        Regex::new_with(r"```[^\n]*\n(.*?)\n```", options).map_err(|e| e.to_string())?;
    let _ = block_re;
    for (path, (raw, text)) in receipt_texts {
        if !text.contains("supersedes the footer numbers only") {
            continue;
        }
        if !text.contains("hand-computed") {
            continue;
        }
        let Some(target_match) = target_re.find(text) else {
            continue;
        };
        let target = target_match.group(text, 1).unwrap_or("").trim().to_string();
        let Some(anchor) = text.find("Verbatim output of") else {
            continue;
        };
        let after = &text[anchor..];
        let Some(block_match) = block_re_dotall.find(after) else {
            continue;
        };
        let block = block_match.group(after, 1).unwrap_or("");
        let stats = match parse_summary_block(block, &format!("{path}:erratum-correction")) {
            Ok(stats) => stats,
            Err(_) => continue,
        };
        if corrections.contains_key(&target) {
            return Err(format!("multiple erratum corrections for {target}"));
        }
        corrections.insert(
            target,
            obj(vec![
                ("correction_receipt", PValue::str(path)),
                ("correction_sha256", PValue::Str(sha256_bytes(raw))),
                ("kernel_sessions", val(&stats, "kernel_sessions").clone()),
                ("elapsed_s", val(&stats, "elapsed_s").clone()),
                ("max_session_s", val(&stats, "max_session_s").clone()),
                ("nonzero_rc", val(&stats, "nonzero_rc").clone()),
                ("components", val(&stats, "components").clone()),
            ]),
        );
    }
    Ok(corrections)
}

// ---------------------------------------------------------------------------
// metric assembly
// ---------------------------------------------------------------------------

fn string_list(value: &PValue) -> Vec<String> {
    value
        .as_arr()
        .map(|items| {
            items
                .iter()
                .filter_map(PValue::as_str)
                .map(str::to_string)
                .collect()
        })
        .unwrap_or_default()
}

fn p_str(value: &PValue, key: &str) -> String {
    value
        .get(key)
        .and_then(PValue::as_str)
        .unwrap_or("")
        .to_string()
}

fn p_int(value: &PValue, key: &str) -> i64 {
    value.get(key).and_then(PValue::as_i64).unwrap_or(0)
}

fn p_bool(value: &PValue, key: &str) -> bool {
    matches!(value.get(key), Some(PValue::Bool(true)))
}

fn parse_cents(value: &PValue, label: &str) -> Result<Decimal, String> {
    let text = value
        .as_str()
        .ok_or_else(|| format!("{label}: elapsed_s is not a string"))?;
    Decimal::parse(text).map_err(|_| format!("{label}: elapsed_s is not a decimal: '{text}'"))
}

fn csv_dict_rows(raw: &[u8], label: &str) -> Result<Vec<Row>, String> {
    let text = std::str::from_utf8(raw).map_err(|e| format!("{label}: invalid utf-8: {e}"))?;
    let records = csv::parse(text)?;
    let Some((header, body)) = records.split_first() else {
        return Ok(Vec::new());
    };
    let mut rows = Vec::new();
    for record in body {
        let mut row = Row::new();
        for (k, v) in header.iter().zip(record.iter()) {
            row.insert(k.clone(), v.clone());
        }
        rows.push(row);
    }
    Ok(rows)
}

pub fn build_metric(root: &Path) -> Result<(PValue, String), String> {
    let mut recorder = InputRecorder::default();

    let head_coverage =
        read_current(root, COVERAGE_REL).map_err(|e| format!("HEAD:{COVERAGE_REL}: {e}"))?;

    let raw_tags = git_bytes(root, &["tag".to_string(), "-l".to_string()], true)?;
    let tag_text = String::from_utf8_lossy(&raw_tags).into_owned();
    let mut raw_tags: Vec<String> = tag_text.split_whitespace().map(str::to_string).collect();
    raw_tags.sort();
    let version_re = Regex::new(r"^v(\d+)\.(\d+)\.(\d+)$").map_err(|e| e.to_string())?;
    let mut versioned: Vec<((u64, u64, u64), String)> = Vec::new();
    let mut skipped_tags: Vec<String> = Vec::new();
    for tag in raw_tags {
        let Some(m) = version_re.match_at(&tag, 0).filter(|m| m.end == tag.len()) else {
            continue;
        };
        let g = |i: usize| -> u64 {
            m.group(&tag, i)
                .and_then(|s| s.parse::<u64>().ok())
                .unwrap_or(0)
        };
        let version = (g(1), g(2), g(3));
        if read_blob(root, &tag, COVERAGE_REL)?.is_none() {
            skipped_tags.push(tag);
            continue;
        }
        versioned.push((version, tag));
    }
    versioned.sort_by(|a, b| a.0.cmp(&b.0));

    let mut snapshots: Vec<Snapshot> = Vec::new();
    for (_version, tag) in &versioned {
        let commit = commit_of(root, tag)?;
        let blob = read_blob(root, &commit, COVERAGE_REL)?
            .ok_or_else(|| format!("{tag}:{COVERAGE_REL} unreadable"))?;
        snapshots.push(load_snapshot(
            root,
            tag,
            tag,
            Some(&commit),
            &blob,
            &mut recorder,
            "release-coverage-snapshot",
        )?);
    }
    let head_snapshot = load_snapshot(
        root,
        "HEAD",
        "HEAD",
        None,
        &head_coverage,
        &mut recorder,
        "current-coverage",
    )?;
    let head_accepted = head_snapshot.accepted.clone();
    let head_value = head_snapshot.value.clone();
    snapshots.push(head_snapshot);
    if snapshots.len() < 2 {
        return Err("at least two coverage snapshots are required to form a window".to_string());
    }

    // Current emission census (reconciliation only).
    let emission_raw = read_current(root, CURRENT_EMISSION_REL)
        .map_err(|e| format!("HEAD:{CURRENT_EMISSION_REL}: {e}"))?;
    recorder.add(
        "HEAD",
        None,
        CURRENT_EMISSION_REL,
        &emission_raw,
        "current-emission-census",
    );
    let emission_rows = csv_dict_rows(&emission_raw, CURRENT_EMISSION_REL)?;
    let emission_tasks: BTreeSet<String> = emission_rows
        .iter()
        .map(|r| row_get(r, "task").to_string())
        .collect();
    let accepted_current = &head_accepted;
    let emission_matches = sorted_counts(
        emission_rows
            .iter()
            .map(|r| r.get("matches").cloned().unwrap_or_default()),
    );

    // Construction records in the current tree (strict reconciliation).
    let head_record_paths: Vec<String> =
        list_current(root, CONSTRUCTION_RECORDS_REL, ".construction.json")?;
    let mut head_record_docs: Vec<(String, Vec<u8>, PValue)> = Vec::new();
    for path in head_record_paths {
        let raw = read_current(root, &path)?;
        recorder.add("HEAD", None, &path, &raw, "construction-record");
        let text = std::str::from_utf8(&raw)
            .map_err(|e| format!("{path}: invalid JSON: invalid utf-8: {e}"))?;
        let doc = read_json_str_py(text).map_err(|e| format!("{path}: invalid JSON: {e}"))?;
        head_record_docs.push((path, raw, doc));
    }
    let hand_choices_raw = read_current(root, HAND_CHOICES_REL)
        .map_err(|e| format!("HEAD:{HAND_CHOICES_REL}: {e}"))?;
    recorder.add(
        "HEAD",
        None,
        HAND_CHOICES_REL,
        &hand_choices_raw,
        "hand-choices-ledger",
    );
    let hand_choices_rows = parse_hand_choices_csv(&hand_choices_raw, HAND_CHOICES_REL)?;
    let reconciliation_problems = crosscheck_hand_choices(&head_record_docs, &hand_choices_rows)?;
    if !reconciliation_problems.is_empty() {
        return Err(format!(
            "construction-record ledger disagreement: {}",
            reconciliation_problems.join("; ")
        ));
    }
    let mut head_record_summaries: Vec<BTreeMap<String, PValue>> = Vec::new();
    for (path, _raw, doc) in &head_record_docs {
        head_record_summaries.push(record_hand_summary(doc, path)?);
    }
    let head_record_by_task: BTreeMap<String, BTreeMap<String, PValue>> = head_record_summaries
        .iter()
        .map(|item| (map_get_str(item, "task"), item.clone()))
        .collect();
    let mut records_not_accepted: Vec<String> = head_record_by_task
        .keys()
        .filter(|task| !accepted_current.contains_key(*task))
        .cloned()
        .collect();
    records_not_accepted.sort();
    if !records_not_accepted.is_empty() {
        return Err(format!(
            "construction record task not in accepted coverage rows: {}",
            records_not_accepted.join(", ")
        ));
    }

    // Receipts in the current tree.
    let receipt_paths: Vec<String> = list_current(root, RECEIPTS_REL, ".md")?;
    let mut receipt_texts: BTreeMap<String, (Vec<u8>, String)> = BTreeMap::new();
    for path in &receipt_paths {
        let raw = read_current(root, path)?;
        let text = String::from_utf8_lossy(&raw).into_owned();
        receipt_texts.insert(path.clone(), (raw, text));
    }
    let corrections = parse_erratum_corrections(&receipt_texts)?;
    let mut correction_receipts: BTreeSet<String> = BTreeSet::new();
    for info in corrections.values() {
        if let Some(path) = info.get("correction_receipt").and_then(PValue::as_str) {
            correction_receipts.insert(path.to_string());
        }
    }
    for path in sorted(&correction_receipts) {
        if let Some((raw, _text)) = receipt_texts.get(&path) {
            recorder.add("HEAD", None, &path, raw, "session-footer-erratum-receipt");
        }
    }

    let mut parsed_receipts: BTreeMap<String, PValue> = BTreeMap::new();
    let mut skipped_blocks: Vec<PValue> = Vec::new();
    for path in &receipt_paths {
        let Some((raw, text)) = receipt_texts.get(path) else {
            continue;
        };
        if !text.contains(START_MARKER) {
            continue;
        }
        let (parsed_stats, skipped) = parse_receipt_markers(path, raw)?;
        skipped_blocks.extend(skipped.clone());
        if let Some(stats) = parsed_stats {
            recorder.add("HEAD", None, path, raw, "measured-receipt-footer");
            parsed_receipts.insert(path.clone(), stats);
        }
        for item in &skipped {
            if p_str(item, "path") == *path && p_str(item, "reason") != "unparsed-footer-block" {
                recorder.add("HEAD", None, path, raw, "skipped-marker-receipt");
            }
        }
    }
    if parsed_receipts.is_empty() {
        return Err("no receipt carries a parseable harness session footer".to_string());
    }

    // Build per-window acceptance deltas before assigning receipts to windows.
    let mut windows: Vec<PValue> = Vec::new();
    for index in 1..snapshots.len() {
        let previous = &snapshots[index - 1];
        let current = &snapshots[index];
        let prev_map = &previous.accepted;
        let curr_map = &current.accepted;
        let added_tasks: Vec<String> = curr_map
            .keys()
            .filter(|task| !prev_map.contains_key(*task))
            .cloned()
            .collect();
        let removed_tasks: Vec<String> = prev_map
            .keys()
            .filter(|task| !curr_map.contains_key(*task))
            .cloned()
            .collect();
        let added_rows: Vec<&Row> = added_tasks.iter().map(|t| &curr_map[t]).collect();
        let removed_rows: Vec<&Row> = removed_tasks.iter().map(|t| &prev_map[t]).collect();
        let accepted_delta = current.accepted.len() as i64 - previous.accepted.len() as i64;
        let prev_accepted = p_int(&previous.value, "accepted");
        let curr_accepted = p_int(&current.value, "accepted");
        let _ = (prev_accepted, curr_accepted);
        let added_by_arch =
            sorted_counts(added_rows.iter().map(|r| row_get(r, "arch").to_string()));
        let removed_by_arch =
            sorted_counts(removed_rows.iter().map(|r| row_get(r, "arch").to_string()));
        let added_by_op = sorted_counts(added_rows.iter().map(|r| row_get(r, "op").to_string()));
        let removed_by_op =
            sorted_counts(removed_rows.iter().map(|r| row_get(r, "op").to_string()));
        let added_by_family =
            sorted_counts(added_rows.iter().map(|r| row_get(r, "family").to_string()));
        let removed_by_family = sorted_counts(
            removed_rows
                .iter()
                .map(|r| row_get(r, "family").to_string()),
        );
        let mut window = obj(vec![
            (
                "id",
                PValue::str(format!("{}..{}", previous.label, current.label)),
            ),
            ("from", PValue::str(previous.label.clone())),
            ("to", PValue::str(current.label.clone())),
            (
                "accepted_start",
                PValue::Int(p_int(&previous.value, "accepted")),
            ),
            (
                "accepted_end",
                PValue::Int(p_int(&current.value, "accepted")),
            ),
            ("accepted_delta", PValue::Int(accepted_delta)),
            (
                "accepted_added_count",
                PValue::Int(added_tasks.len() as i64),
            ),
            (
                "accepted_removed_count",
                PValue::Int(removed_tasks.len() as i64),
            ),
            (
                "accepted_added",
                PValue::Arr(added_tasks.iter().map(PValue::str).collect()),
            ),
            (
                "accepted_removed",
                PValue::Arr(removed_tasks.iter().map(PValue::str).collect()),
            ),
            ("added_by_arch", counts_value(&added_by_arch)),
            ("removed_by_arch", counts_value(&removed_by_arch)),
            ("added_by_op", counts_value(&added_by_op)),
            ("removed_by_op", counts_value(&removed_by_op)),
            ("added_by_family", counts_value(&added_by_family)),
            ("removed_by_family", counts_value(&removed_by_family)),
        ]);

        // Mathematical primitive deltas.
        let primitive_names = [
            "conservation_lemmas",
            "kernel_lemmas",
            "pass_close_primitives",
        ];
        let prev_categories = previous
            .value
            .get("mathematical_primitives")
            .and_then(|v| v.get("categories"));
        let curr_categories = current
            .value
            .get("mathematical_primitives")
            .and_then(|v| v.get("categories"));
        let mut primitive_categories: BTreeMap<String, PValue> = BTreeMap::new();
        let mut primitive_total_delta: i64 = 0;
        for name in primitive_names {
            let prev_cat = prev_categories.and_then(|c| c.get(name));
            let curr_cat = curr_categories.and_then(|c| c.get(name));
            let prev_present = prev_cat.map(|c| p_bool(c, "present")).unwrap_or(false);
            let curr_present = curr_cat.map(|c| p_bool(c, "present")).unwrap_or(false);
            let prev_count = prev_cat
                .and_then(|c| c.get("count"))
                .and_then(PValue::as_i64)
                .unwrap_or(0);
            let curr_count = curr_cat
                .and_then(|c| c.get("count"))
                .and_then(PValue::as_i64)
                .unwrap_or(0);
            let (delta, basis) = if prev_present && curr_present {
                (curr_count - prev_count, "count-delta")
            } else if !prev_present && curr_present {
                (curr_count, "inventory-added")
            } else if prev_present && !curr_present {
                (-prev_count, "inventory-removed")
            } else {
                (0, "absent-both")
            };
            primitive_total_delta += delta;
            primitive_categories.insert(
                name.to_string(),
                obj(vec![
                    ("previous_present", PValue::Bool(prev_present)),
                    ("current_present", PValue::Bool(curr_present)),
                    (
                        "previous_count",
                        prev_cat
                            .and_then(|c| c.get("count"))
                            .cloned()
                            .unwrap_or(PValue::Null),
                    ),
                    (
                        "current_count",
                        curr_cat
                            .and_then(|c| c.get("count"))
                            .cloned()
                            .unwrap_or(PValue::Null),
                    ),
                    ("delta", PValue::Int(delta)),
                    ("basis", PValue::str(basis)),
                ]),
            );
        }
        window.set(
            "new_mathematical_primitives",
            obj(vec![
                ("total_delta", PValue::Int(primitive_total_delta)),
                (
                    "basis",
                    PValue::str(
                        "sum of per-category deltas; an inventory absent at the previous snapshot and present now contributes its full current count (basis=inventory-added); absent-both contributes 0",
                    ),
                ),
                (
                    "categories",
                    PValue::Obj(primitive_categories.into_iter().collect()),
                ),
            ]),
        );
        let primitive_num = RatioNum::Int(primitive_total_delta);
        let primitive_ratio = ratio_block(
            Some(&primitive_num),
            accepted_delta,
            "new_mathematical_primitives_total_delta",
            "no-positive-denominator",
            "",
        )?;
        window.set(
            "marginal_new_mathematical_primitives_per_additional_accepted_theorem",
            primitive_ratio,
        );

        let prev_shared: BTreeSet<String> = previous
            .value
            .get("shared_library_files")
            .and_then(|v| v.get("files"))
            .and_then(PValue::as_arr)
            .map(|items| {
                items
                    .iter()
                    .filter_map(|item| item.get("path").and_then(PValue::as_str))
                    .map(str::to_string)
                    .collect()
            })
            .unwrap_or_default();
        let curr_shared: BTreeSet<String> = current
            .value
            .get("shared_library_files")
            .and_then(|v| v.get("files"))
            .and_then(PValue::as_arr)
            .map(|items| {
                items
                    .iter()
                    .filter_map(|item| item.get("path").and_then(PValue::as_str))
                    .map(str::to_string)
                    .collect()
            })
            .unwrap_or_default();
        let prev_shared_count = previous
            .value
            .get("shared_library_files")
            .map(|v| p_int(v, "count"))
            .unwrap_or(0);
        let curr_shared_count = current
            .value
            .get("shared_library_files")
            .map(|v| p_int(v, "count"))
            .unwrap_or(0);
        let added_shared: Vec<String> = curr_shared.difference(&prev_shared).cloned().collect();
        let removed_shared: Vec<String> = prev_shared.difference(&curr_shared).cloned().collect();
        window.set(
            "shared_library_files",
            obj(vec![
                ("previous_count", PValue::Int(prev_shared_count)),
                ("current_count", PValue::Int(curr_shared_count)),
                ("delta", PValue::Int(curr_shared_count - prev_shared_count)),
                (
                    "added_files",
                    PValue::Arr(added_shared.into_iter().map(PValue::Str).collect()),
                ),
                (
                    "removed_files",
                    PValue::Arr(removed_shared.into_iter().map(PValue::Str).collect()),
                ),
            ]),
        );

        let prev_records = previous
            .value
            .get("construction_records")
            .cloned()
            .unwrap_or_else(|| PValue::obj(vec![]));
        let curr_records = current
            .value
            .get("construction_records")
            .cloned()
            .unwrap_or_else(|| PValue::obj(vec![]));
        let record_fields = [
            "record_count",
            "hand_choice_count",
            "still_hand_supplied",
            "routine_specific_hand_authored_texts",
            "routine_specific_hand_authored_decisions",
            "hand_authored_decisions",
            "hand_authored_text_entries_total",
            "routine_specific_hand_authored_text_source_lines",
        ];
        let mut deltas: Vec<(String, PValue)> = Vec::new();
        for field in record_fields {
            deltas.push((
                field.to_string(),
                PValue::Int(p_int(&curr_records, field) - p_int(&prev_records, field)),
            ));
        }
        let prev_tasks: BTreeSet<String> = prev_records
            .get("tasks")
            .map(string_list)
            .unwrap_or_default()
            .into_iter()
            .collect();
        let curr_tasks: BTreeSet<String> = curr_records
            .get("tasks")
            .map(string_list)
            .unwrap_or_default()
            .into_iter()
            .collect();
        let added_records: Vec<String> = curr_tasks.difference(&prev_tasks).cloned().collect();
        let removed_records: Vec<String> = prev_tasks.difference(&curr_tasks).cloned().collect();
        window.set(
            "construction_records",
            obj(vec![
                ("deltas", PValue::Obj(deltas)),
                (
                    "added_record_tasks",
                    PValue::Arr(added_records.into_iter().map(PValue::Str).collect()),
                ),
                (
                    "removed_record_tasks",
                    PValue::Arr(removed_records.into_iter().map(PValue::Str).collect()),
                ),
            ]),
        );
        windows.push(window);
    }

    // Receipt entries with effective stats (erratum applied) and window.
    let mut measured_receipts: BTreeMap<String, PValue> = BTreeMap::new();
    for path in parsed_receipts.keys() {
        let recorded = parsed_receipts.get(path).unwrap();
        let (raw, _text) = receipt_texts.get(path).unwrap();
        let correction = corrections.get(path);
        let (effective, status) = match correction {
            Some(corr) => (
                obj(vec![
                    ("kernel_sessions", val(corr, "kernel_sessions").clone()),
                    ("elapsed_s", val(corr, "elapsed_s").clone()),
                    ("max_session_s", val(corr, "max_session_s").clone()),
                    ("nonzero_rc", val(corr, "nonzero_rc").clone()),
                    ("components", val(corr, "components").clone()),
                ]),
                "measured-corrected-by-erratum",
            ),
            None => (recorded.clone(), "measured"),
        };
        let introduced = first_add_commit(root, path)?;
        let mut window_index: Option<usize> = None;
        if let Some(intro) = introduced.as_deref() {
            for (idx, snap) in snapshots.iter().enumerate() {
                let commit = snap.value.get("commit").and_then(PValue::as_str);
                match commit {
                    None => {
                        window_index = Some(idx);
                        break;
                    }
                    Some(c) => {
                        if is_ancestor(root, intro, c)? {
                            window_index = Some(idx);
                            break;
                        }
                    }
                }
            }
        }
        let window_id: PValue = match window_index {
            None => PValue::Null,
            Some(0) => PValue::str(format!("baseline:{}", snapshots[0].label)),
            Some(idx) => PValue::str(
                windows[idx - 1]
                    .get("id")
                    .and_then(PValue::as_str)
                    .unwrap_or("")
                    .to_string(),
            ),
        };
        let recorded_footer = if correction.is_some() {
            obj(vec![
                ("kernel_sessions", val(recorded, "kernel_sessions").clone()),
                ("elapsed_s", val(recorded, "elapsed_s").clone()),
                ("max_session_s", val(recorded, "max_session_s").clone()),
                ("nonzero_rc", val(recorded, "nonzero_rc").clone()),
                ("components", val(recorded, "components").clone()),
            ])
        } else {
            PValue::Null
        };
        let correction_receipt = if correction.is_some() {
            val(correction.unwrap(), "correction_receipt").clone()
        } else {
            PValue::Null
        };
        let entry = obj(vec![
            ("path", PValue::str(path.clone())),
            ("sha256", PValue::Str(sha256_bytes(raw))),
            (
                "introduced_commit",
                match introduced {
                    Some(c) => PValue::Str(c),
                    None => PValue::Null,
                },
            ),
            ("window", window_id),
            ("status", PValue::str(status)),
            (
                "kernel_sessions",
                val(&effective, "kernel_sessions").clone(),
            ),
            ("elapsed_s", val(&effective, "elapsed_s").clone()),
            ("max_session_s", val(&effective, "max_session_s").clone()),
            ("nonzero_rc", val(&effective, "nonzero_rc").clone()),
            ("components", val(&effective, "components").clone()),
            ("recorded_footer", recorded_footer),
            ("correction_receipt", correction_receipt),
            ("accepted_rows_referencing", PValue::Arr(Vec::new())),
        ]);
        measured_receipts.insert(path.clone(), entry);
    }

    // Link accepted rows to construction receipts.
    let mut receipt_references: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for task in accepted_current.keys() {
        let row = &accepted_current[task];
        let (_kind, receipt_path) = parse_construction(row_get(row, "construction"));
        receipt_references
            .entry(receipt_path)
            .or_default()
            .push(task.clone());
    }
    for (path, entry) in measured_receipts.iter_mut() {
        let mut refs = receipt_references.get(path).cloned().unwrap_or_default();
        refs.sort();
        entry.set(
            "accepted_rows_referencing",
            PValue::Arr(refs.into_iter().map(PValue::Str).collect()),
        );
    }

    // Populate per-window measured sessions and construction-linked cost.
    for w_index in 0..windows.len() {
        let window_id = windows[w_index]
            .get("id")
            .and_then(PValue::as_str)
            .unwrap_or("")
            .to_string();
        let accepted_delta = p_int(&windows[w_index], "accepted_delta");
        let mut receipt_entries: Vec<&PValue> = measured_receipts
            .values()
            .filter(|entry| {
                entry.get("window").and_then(PValue::as_str) == Some(window_id.as_str())
            })
            .collect();
        receipt_entries.sort_by(|a, b| {
            a.get("path")
                .and_then(PValue::as_str)
                .unwrap_or("")
                .cmp(b.get("path").and_then(PValue::as_str).unwrap_or(""))
        });
        if !receipt_entries.is_empty() {
            let total_sessions: i64 = receipt_entries
                .iter()
                .map(|e| p_int(e, "kernel_sessions"))
                .sum();
            let mut total_elapsed = Decimal::zero();
            for entry in &receipt_entries {
                let value = parse_cents(val(entry, "elapsed_s"), "elapsed_s")?;
                total_elapsed = total_elapsed.add(&value);
            }
            let total_nonzero: i64 = receipt_entries.iter().map(|e| p_int(e, "nonzero_rc")).sum();
            let mut max_session = Decimal::zero();
            for entry in &receipt_entries {
                let value = parse_cents(val(entry, "max_session_s"), "max_session_s")?;
                if value.cmp_val(&max_session) == std::cmp::Ordering::Greater {
                    max_session = value;
                }
            }
            let sessions_num = RatioNum::Int(total_sessions);
            let sessions_ratio = ratio_block(
                Some(&sessions_num),
                accepted_delta,
                "measured_kernel_sessions",
                "not-recorded",
                "",
            )?;
            let elapsed_num = RatioNum::Dec(total_elapsed);
            let elapsed_ratio = ratio_block(
                Some(&elapsed_num),
                accepted_delta,
                "measured_elapsed_s",
                "not-recorded",
                "",
            )?;
            windows[w_index].set(
                "all_measured_receipts_in_window",
                obj(vec![
                    ("status", PValue::str("measured-partial")),
                    (
                        "reason",
                        PValue::str(
                            "sum over receipts introduced in the window that carry a parseable footer; receipts without a footer and earlier unrecorded sessions are not counted",
                        ),
                    ),
                    (
                        "measured_receipt_count",
                        PValue::Int(receipt_entries.len() as i64),
                    ),
                    (
                        "measured_receipts",
                        PValue::Arr(
                            receipt_entries
                                .iter()
                                .map(|e| PValue::str(p_str(e, "path")))
                                .collect(),
                        ),
                    ),
                    ("kernel_sessions", PValue::Int(total_sessions)),
                    ("elapsed_s", PValue::Str(fmt_seconds(&total_elapsed))),
                    ("max_session_s", PValue::Str(fmt_seconds(&max_session))),
                    ("nonzero_rc", PValue::Int(total_nonzero)),
                    (
                        "marginal_kernel_sessions_per_additional_accepted_theorem",
                        sessions_ratio,
                    ),
                    (
                        "marginal_elapsed_s_per_additional_accepted_theorem",
                        elapsed_ratio,
                    ),
                ]),
            );
        } else {
            let sessions_ratio = ratio_block(
                None,
                accepted_delta,
                "measured_kernel_sessions",
                "not-recorded",
                MISSING_SESSION_REASON,
            )?;
            let elapsed_ratio = ratio_block(
                None,
                accepted_delta,
                "measured_elapsed_s",
                "not-recorded",
                MISSING_SESSION_REASON,
            )?;
            windows[w_index].set(
                "all_measured_receipts_in_window",
                obj(vec![
                    ("status", PValue::str("not-recorded")),
                    ("reason", PValue::str(MISSING_SESSION_REASON)),
                    ("measured_receipt_count", PValue::Int(0)),
                    ("measured_receipts", PValue::Arr(Vec::new())),
                    ("kernel_sessions", PValue::Null),
                    ("elapsed_s", PValue::Null),
                    ("max_session_s", PValue::Null),
                    ("nonzero_rc", PValue::Null),
                    (
                        "marginal_kernel_sessions_per_additional_accepted_theorem",
                        sessions_ratio,
                    ),
                    (
                        "marginal_elapsed_s_per_additional_accepted_theorem",
                        elapsed_ratio,
                    ),
                ]),
            );
        }

        // Construction-receipt-linked subset of the rows added in this window.
        let window_snapshot_index = w_index + 1;
        let to_map = &snapshots[window_snapshot_index].accepted;
        let added_tasks = string_list(val(&windows[w_index], "accepted_added"));
        let mut linked_paths: BTreeSet<String> = BTreeSet::new();
        let mut linked_tasks: Vec<String> = Vec::new();
        let mut unlinked_tasks: Vec<String> = Vec::new();
        for task in &added_tasks {
            let row = to_map
                .get(task)
                .ok_or_else(|| format!("internal error: accepted task {task} missing"))?;
            let (_kind, receipt_path) = parse_construction(row_get(row, "construction"));
            if measured_receipts.contains_key(&receipt_path) {
                linked_tasks.push(task.clone());
                linked_paths.insert(receipt_path);
            } else {
                unlinked_tasks.push(task.clone());
            }
        }
        if !linked_paths.is_empty() {
            let linked_entries: Vec<&PValue> = linked_paths
                .iter()
                .map(|path| measured_receipts.get(path).unwrap())
                .collect();
            let linked_sessions: i64 = linked_entries
                .iter()
                .map(|e| p_int(e, "kernel_sessions"))
                .sum();
            let mut linked_elapsed = Decimal::zero();
            for entry in &linked_entries {
                let value = parse_cents(val(entry, "elapsed_s"), "elapsed_s")?;
                linked_elapsed = linked_elapsed.add(&value);
            }
            let linked_nonzero: i64 = linked_entries.iter().map(|e| p_int(e, "nonzero_rc")).sum();
            let sessions_num = RatioNum::Int(linked_sessions);
            let sessions_ratio = ratio_block(
                Some(&sessions_num),
                accepted_delta,
                "construction_linked_kernel_sessions",
                "not-recorded",
                "",
            )?;
            let elapsed_num = RatioNum::Dec(linked_elapsed);
            let elapsed_ratio = ratio_block(
                Some(&elapsed_num),
                accepted_delta,
                "construction_linked_elapsed_s",
                "not-recorded",
                "",
            )?;
            linked_tasks.sort();
            unlinked_tasks.sort();
            windows[w_index].set(
                "construction_linked",
                obj(vec![
                    (
                        "status",
                        PValue::str("measured-linked-construction-receipts"),
                    ),
                    (
                        "reason",
                        PValue::str(
                            "kernel_sessions/elapsed_s summed once per distinct measured construction receipt referenced by accepted rows added in this window; the ratio denominator is the window accepted delta",
                        ),
                    ),
                    ("added_rows", PValue::Int(added_tasks.len() as i64)),
                    ("linked_rows", PValue::Int(linked_tasks.len() as i64)),
                    (
                        "linked_tasks",
                        PValue::Arr(linked_tasks.into_iter().map(PValue::Str).collect()),
                    ),
                    ("unlinked_rows", PValue::Int(unlinked_tasks.len() as i64)),
                    (
                        "unlinked_tasks",
                        PValue::Arr(unlinked_tasks.into_iter().map(PValue::Str).collect()),
                    ),
                    (
                        "measured_receipts",
                        PValue::Arr(
                            linked_paths
                                .into_iter()
                                .map(PValue::Str)
                                .collect(),
                        ),
                    ),
                    ("kernel_sessions", PValue::Int(linked_sessions)),
                    ("elapsed_s", PValue::Str(fmt_seconds(&linked_elapsed))),
                    ("nonzero_rc", PValue::Int(linked_nonzero)),
                    (
                        "marginal_kernel_sessions_per_additional_accepted_theorem",
                        sessions_ratio,
                    ),
                    (
                        "marginal_elapsed_s_per_additional_accepted_theorem",
                        elapsed_ratio,
                    ),
                ]),
            );
        } else {
            let reason = "not-recorded: no accepted row added in this window points at a construction receipt carrying a measured session footer";
            let sessions_ratio = ratio_block(
                None,
                accepted_delta,
                "construction_linked_kernel_sessions",
                "not-recorded",
                reason,
            )?;
            let elapsed_ratio = ratio_block(
                None,
                accepted_delta,
                "construction_linked_elapsed_s",
                "not-recorded",
                reason,
            )?;
            linked_tasks.sort();
            unlinked_tasks.sort();
            windows[w_index].set(
                "construction_linked",
                obj(vec![
                    ("status", PValue::str("not-recorded")),
                    ("reason", PValue::str(reason)),
                    ("added_rows", PValue::Int(added_tasks.len() as i64)),
                    ("linked_rows", PValue::Int(0)),
                    ("linked_tasks", PValue::Arr(Vec::new())),
                    ("unlinked_rows", PValue::Int(unlinked_tasks.len() as i64)),
                    (
                        "unlinked_tasks",
                        PValue::Arr(unlinked_tasks.into_iter().map(PValue::Str).collect()),
                    ),
                    ("measured_receipts", PValue::Arr(Vec::new())),
                    ("kernel_sessions", PValue::Null),
                    ("elapsed_s", PValue::Null),
                    ("nonzero_rc", PValue::Null),
                    (
                        "marginal_kernel_sessions_per_additional_accepted_theorem",
                        sessions_ratio,
                    ),
                    (
                        "marginal_elapsed_s_per_additional_accepted_theorem",
                        elapsed_ratio,
                    ),
                ]),
            );
        }
    }

    // Per-row accepted breakdown.
    let mut measured_construction_paths: BTreeSet<String> = BTreeSet::new();
    let mut all_construction_paths: BTreeSet<String> = BTreeSet::new();
    let mut accepted_by_task_rows: BTreeMap<String, PValue> = BTreeMap::new();
    for task in accepted_current.keys() {
        let row = &accepted_current[task];
        let (kind, receipt_path) = parse_construction(row_get(row, "construction"));
        all_construction_paths.insert(receipt_path.clone());
        let measured_entry = measured_receipts.get(&receipt_path);
        if measured_entry.is_some() {
            measured_construction_paths.insert(receipt_path.clone());
        }
        let record = head_record_by_task.get(task);
        let emission_row = emission_rows
            .iter()
            .find(|r| row_get(r, "task") == task.as_str());
        let record_field = |field: &str| -> PValue {
            record
                .and_then(|r| r.get(field))
                .cloned()
                .unwrap_or(PValue::Null)
        };
        let entry = obj(vec![
            ("task", PValue::str(task.clone())),
            ("arch", PValue::str(row_get(row, "arch"))),
            ("op", PValue::str(row_get(row, "op"))),
            ("family", PValue::str(row_get(row, "family"))),
            ("status", PValue::str(row_get(row, "status"))),
            ("solver", PValue::str(row_get(row, "solver"))),
            ("provenance", PValue::str(row_get(row, "provenance"))),
            ("construction", PValue::str(row_get(row, "construction"))),
            ("construction_kind", PValue::str(kind)),
            ("construction_receipt", PValue::str(receipt_path)),
            (
                "construction_receipt_measured",
                PValue::Bool(measured_entry.is_some()),
            ),
            (
                "construction_receipt_kernel_sessions",
                measured_entry
                    .and_then(|e| e.get("kernel_sessions"))
                    .cloned()
                    .unwrap_or(PValue::Null),
            ),
            (
                "construction_receipt_elapsed_s",
                measured_entry
                    .and_then(|e| e.get("elapsed_s"))
                    .cloned()
                    .unwrap_or(PValue::Null),
            ),
            (
                "construction_receipt_window",
                measured_entry
                    .and_then(|e| e.get("window"))
                    .cloned()
                    .unwrap_or(PValue::Null),
            ),
            (
                "construction_record_present",
                PValue::Bool(record.is_some()),
            ),
            ("construction_record_method", record_field("method")),
            ("hand_choice_count", record_field("hand_choice_count")),
            (
                "routine_specific_hand_authored_texts",
                record_field("routine_specific_hand_authored_texts"),
            ),
            (
                "hand_authored_decisions",
                record_field("hand_authored_decisions"),
            ),
            ("exposure_class", record_field("exposure_class")),
            (
                "independently_constructed",
                record_field("independently_constructed"),
            ),
            ("emission_present", PValue::Bool(emission_row.is_some())),
            (
                "emission_matches",
                emission_row
                    .and_then(|r| r.get("matches"))
                    .map(|s| PValue::str(s.clone()))
                    .unwrap_or(PValue::Null),
            ),
        ]);
        accepted_by_task_rows.insert(task.clone(), entry);
    }

    let rows_with_measured: Vec<String> = accepted_by_task_rows
        .iter()
        .filter(|(_, row)| p_bool(row, "construction_receipt_measured"))
        .map(|(task, _)| task.clone())
        .collect();
    let constructed_paths_total = all_construction_paths.len() as i64;
    let constructed_paths_measured = measured_construction_paths.len() as i64;
    let head_construction_summary = head_value
        .get("construction_records")
        .cloned()
        .unwrap_or_else(|| PValue::obj(vec![]));

    let measured_total_sessions: i64 = measured_receipts
        .values()
        .map(|e| p_int(e, "kernel_sessions"))
        .sum();
    let mut measured_total_elapsed = Decimal::zero();
    for entry in measured_receipts.values() {
        let value = parse_cents(val(entry, "elapsed_s"), "elapsed_s")?;
        measured_total_elapsed = measured_total_elapsed.add(&value);
    }
    let measured_total_nonzero: i64 = measured_receipts
        .values()
        .map(|e| p_int(e, "nonzero_rc"))
        .sum();
    let mut measured_max_session = Decimal::zero();
    for entry in measured_receipts.values() {
        let value = parse_cents(val(entry, "max_session_s"), "max_session_s")?;
        if value.cmp_val(&measured_max_session) == std::cmp::Ordering::Greater {
            measured_max_session = value;
        }
    }

    let windows_measured: Vec<String> = windows
        .iter()
        .filter(|w| {
            w.get("all_measured_receipts_in_window")
                .map(|v| p_str(v, "status") != "not-recorded")
                .unwrap_or(false)
        })
        .map(|w| p_str(w, "id"))
        .collect();
    let windows_construction_linked: Vec<String> = windows
        .iter()
        .filter(|w| {
            w.get("construction_linked")
                .map(|v| p_str(v, "status") != "not-recorded")
                .unwrap_or(false)
        })
        .map(|w| p_str(w, "id"))
        .collect();
    let windows_without_measured: Vec<String> = windows
        .iter()
        .map(|w| p_str(w, "id"))
        .filter(|id| !windows_measured.contains(id))
        .collect();
    let windows_without_linked: Vec<String> = windows
        .iter()
        .map(|w| p_str(w, "id"))
        .filter(|id| !windows_construction_linked.contains(id))
        .collect();

    let accepted_with_record = accepted_current
        .keys()
        .filter(|task| head_record_by_task.contains_key(*task))
        .count() as i64;
    let accepted_total = accepted_current.len() as i64;
    let missing_exposure = head_record_summaries
        .iter()
        .filter(|item| map_get_str(item, "exposure_class") == "not-recorded")
        .count() as i64;

    let snapshots_out: Vec<PValue> = snapshots
        .iter()
        .map(|snapshot| {
            let mut value = snapshot.value.clone();
            if let PValue::Obj(members) = &mut value {
                members.retain(|(key, _)| !key.starts_with('_'));
            }
            value
        })
        .collect();

    let head_statuses = head_value
        .get("statuses")
        .cloned()
        .unwrap_or_else(|| PValue::obj(vec![]));
    let unsupported = head_statuses
        .get("unsupported")
        .and_then(PValue::as_i64)
        .unwrap_or(0);

    let mut summary = head_construction_summary;
    let mut ledger = summarize_hand_choices_csv(&hand_choices_rows, HAND_CHOICES_REL, true);
    ledger.set(
        "ledger_reconciliation",
        obj(vec![
            ("status", PValue::str("ok")),
            ("problems", PValue::Arr(Vec::new())),
            (
                "record_sha256_checked",
                PValue::Int(head_record_docs.len() as i64),
            ),
        ]),
    );
    summary.set("hand_choices_ledger", ledger);

    let mut record_values: Vec<PValue> = head_record_summaries
        .iter()
        .map(|item| PValue::Obj(item.clone().into_iter().collect()))
        .collect();
    record_values.sort_by(|a, b| p_str(a, "task").cmp(&p_str(b, "task")));

    let mut skipped_sorted = skipped_blocks.clone();
    skipped_sorted.sort_by(|a, b| {
        let ka = (p_str(a, "path"), p_int(a, "line"), p_str(a, "reason"));
        let kb = (p_str(b, "path"), p_int(b, "line"), p_str(b, "reason"));
        ka.cmp(&kb)
    });
    let corrections_list: Vec<PValue> = corrections
        .iter()
        .map(|(target, info)| {
            let mut entry = obj(vec![("target_receipt", PValue::str(target.clone()))]);
            if let PValue::Obj(members) = info {
                for (k, v) in members {
                    entry.set(k, v.clone());
                }
            }
            entry
        })
        .collect();

    let document = obj(vec![
        ("schema", PValue::str(SCHEMA)),
        ("ticket", PValue::str(TICKET)),
        ("receipt", PValue::str(RECEIPT)),
        (
            "scope",
            PValue::str(
                "Derived metric over committed repository files only. It makes no coverage, synthesis, admission or soundness claim and runs no kernel or network command.",
            ),
        ),
        (
            "definitions",
            obj(vec![
                (
                    "accepted_theorem",
                    PValue::str("a research/axis-a/coverage.csv row with status == official_accepted"),
                ),
                (
                    "window",
                    PValue::str("consecutive coverage snapshot pair (from_release, to_release]; release snapshots are git tags vX.Y.Z whose tree contains research/axis-a/coverage.csv, plus HEAD; accepted_delta is accepted(to) - accepted(from)"),
                ),
                ("measured_kernel_session", PValue::str(SESSION_DEFINITION)),
                (
                    "new_mathematical_primitives",
                    PValue::str(PRIMITIVE_DEFINITION),
                ),
                (
                    "routine_specific_hand_authored_text",
                    PValue::str("a hand_choices.hand_authored_texts entry with kind=text, routine_specific=true, used_by_emitter=true and independently_derived=false; kind=decision entries document choices inside a text and are counted separately, never in the hand-choice count"),
                ),
                (
                    "construction_linked_cost",
                    PValue::str("kernel_sessions and elapsed_s summed once per distinct receipt named by the construction field of accepted rows added in the window; ratios divide by the window accepted_delta"),
                ),
                (
                    "missing_data",
                    PValue::str("null plus explicit status/reason; nothing is imputed and no historical session total is invented"),
                ),
            ]),
        ),
        ("inputs", PValue::Arr(recorder.entries())),
        (
            "skipped_release_tags",
            PValue::Arr(skipped_tags.into_iter().map(PValue::Str).collect()),
        ),
        ("snapshots", PValue::Arr(snapshots_out)),
        ("windows", PValue::Arr(windows.clone())),
        (
            "current_emission",
            obj(vec![
                ("path", PValue::str(CURRENT_EMISSION_REL)),
                ("sha256", PValue::Str(sha256_bytes(&emission_raw))),
                ("rows", PValue::Int(emission_rows.len() as i64)),
                ("matches", counts_value(&emission_matches)),
                ("accepted_tasks", PValue::Int(accepted_total)),
                (
                    "tasks_equal_accepted_set",
                    PValue::Bool(emission_tasks == accepted_current.keys().cloned().collect()),),
            ]),
        ),
        (
            "current_summary",
            obj(vec![
                (
                    "coverage_rows",
                    head_value.get("coverage_rows").cloned().unwrap_or(PValue::Null),
                ),
                ("statuses", head_statuses.clone()),
                ("accepted", PValue::Int(accepted_total)),
                ("unsupported", PValue::Int(unsupported)),
                (
                    "accepted_by_arch",
                    head_value.get("accepted_by_arch").cloned().unwrap_or(PValue::Null),
                ),
                (
                    "accepted_by_op",
                    head_value.get("accepted_by_op").cloned().unwrap_or(PValue::Null),
                ),
                (
                    "accepted_by_family",
                    head_value.get("accepted_by_family").cloned().unwrap_or(PValue::Null),
                ),
                (
                    "accepted_by_provenance",
                    head_value.get("accepted_by_provenance").cloned().unwrap_or(PValue::Null),
                ),
                (
                    "accepted_by_solver",
                    head_value.get("accepted_by_solver").cloned().unwrap_or(PValue::Null),
                ),
                (
                    "accepted_by_construction_kind",
                    head_value
                        .get("accepted_by_construction_kind")
                        .cloned()
                        .unwrap_or(PValue::Null),
                ),
                (
                    "construction_receipts_referenced",
                    PValue::Int(constructed_paths_total),
                ),
                (
                    "construction_receipts_with_measured_footer",
                    PValue::Int(constructed_paths_measured),
                ),
                (
                    "construction_receipts_without_measured_footer",
                    PValue::Int(constructed_paths_total - constructed_paths_measured),
                ),
                (
                    "accepted_rows_with_measured_construction_receipt",
                    PValue::Int(rows_with_measured.len() as i64),
                ),
                (
                    "accepted_rows_without_measured_construction_receipt",
                    PValue::Int(accepted_total - rows_with_measured.len() as i64),
                ),
                (
                    "accepted_rows_with_construction_record",
                    PValue::Int(accepted_with_record),
                ),
                (
                    "accepted_rows_without_construction_record",
                    PValue::Int(accepted_total - accepted_with_record),
                ),
                (
                    "receipts_with_measured_footer",
                    PValue::Int(measured_receipts.len() as i64),
                ),
                (
                    "measured_sessions_total",
                    obj(vec![
                        ("kernel_sessions", PValue::Int(measured_total_sessions)),
                        (
                            "elapsed_s",
                            PValue::Str(fmt_seconds(&measured_total_elapsed)),
                        ),
                        (
                            "max_session_s",
                            PValue::Str(fmt_seconds(&measured_max_session)),
                        ),
                        ("nonzero_rc", PValue::Int(measured_total_nonzero)),
                    ]),
                ),
                (
                    "skipped_marker_blocks",
                    PValue::Int(skipped_blocks.len() as i64),
                ),
            ]),
        ),
        (
            "construction_records",
            obj(vec![
                ("summary", summary),
                ("records", PValue::Arr(record_values)),
            ]),
        ),
        (
            "receipts",
            obj(vec![
                (
                    "measured",
                    PValue::Arr(measured_receipts.values().cloned().collect()),
                ),
                ("skipped_blocks", PValue::Arr(skipped_sorted)),
                ("corrections", PValue::Arr(corrections_list)),
            ]),
        ),
        (
            "accepted_rows",
            PValue::Arr(accepted_by_task_rows.values().cloned().collect()),
        ),
        (
            "missing_data",
            obj(vec![
                ("accepted_rows_total", PValue::Int(accepted_total)),
                (
                    "accepted_rows_with_measured_construction_receipt",
                    PValue::Int(rows_with_measured.len() as i64),
                ),
                (
                    "accepted_rows_without_measured_construction_receipt",
                    PValue::Int(accepted_total - rows_with_measured.len() as i64),
                ),
                (
                    "construction_receipt_paths_referenced",
                    PValue::Int(constructed_paths_total),
                ),
                (
                    "construction_receipt_paths_with_measured_footer",
                    PValue::Int(constructed_paths_measured),
                ),
                (
                    "construction_receipt_paths_without_measured_footer",
                    PValue::Int(constructed_paths_total - constructed_paths_measured),
                ),
                (
                    "accepted_rows_with_construction_record",
                    PValue::Int(accepted_with_record),
                ),
                (
                    "accepted_rows_without_construction_record",
                    PValue::Int(accepted_total - accepted_with_record),
                ),
                (
                    "construction_records_missing_exposure_class",
                    PValue::Int(missing_exposure),
                ),
                ("windows_total", PValue::Int(windows.len() as i64)),
                (
                    "windows_with_measured_receipts",
                    PValue::Arr(windows_measured.into_iter().map(PValue::Str).collect()),
                ),
                (
                    "windows_without_measured_receipts",
                    PValue::Arr(windows_without_measured.into_iter().map(PValue::Str).collect()),
                ),
                (
                    "windows_with_construction_linked_measured_receipt",
                    PValue::Arr(
                        windows_construction_linked
                            .into_iter()
                            .map(PValue::Str)
                            .collect(),
                    ),
                ),
                (
                    "windows_without_construction_linked_measured_receipt",
                    PValue::Arr(windows_without_linked.into_iter().map(PValue::Str).collect()),
                ),
                (
                    "receipts_with_measured_footer",
                    PValue::Int(measured_receipts.len() as i64),
                ),
                (
                    "skipped_marker_blocks",
                    PValue::Int(skipped_blocks.len() as i64),
                ),
                (
                    "historical_session_time_note",
                    PValue::str("tools/cap.sh emitted elapsed_s and tools/session_budget.py wrote receipt footers only from XCII.654; earlier receipts have no measured session total or elapsed time (XCII.654b)."),
                ),
                (
                    "new_mathematical_primitives_note",
                    PValue::str("Only the three named committed inventories are counted; no committed per-window ledger of all mathematical lemmas exists."),
                ),
            ]),
        ),
        (
            "limitations",
            PValue::Arr(vec![
                PValue::str("No coverage, synthesis, admission or soundness claim is made; this is a derived metric over committed files."),
                PValue::str("Session footers begin at XCII.654; windows before instrumentation are emitted as not-recorded rather than estimated."),
                PValue::str("XCII.680's recorded footer was hand-computed; the effective value used here is the verbatim correction in committed XCII.683, and both recorded and effective values are retained."),
                PValue::str("Only receipts introduced in a window with parseable marker blocks are summed; receipts without footers and quoted/template blocks are excluded explicitly."),
                PValue::str("Construction-linked marginal cost covers only accepted rows whose construction field points at a measured receipt (a small sample); other rows are explicitly counted as unmeasured."),
                PValue::str("Only 7 accepted rows have a committed construction record; hand-authored text/decision counts are therefore not a full-corpus inventory."),
                PValue::str("New mathematical primitives are narrowly defined as named declarations in three committed inventories; other lemmas without a new named declaration are not counted."),
                PValue::str("Receipts are attributed to release windows by their first-add commit's earliest enclosing release-tag boundary; receipt work may span commits."),
            ]),
        ),
    ]);

    let markdown = render_markdown(&document);
    Ok((document, markdown))
}

fn sorted<T: Ord + Clone>(set: &BTreeSet<T>) -> Vec<T> {
    set.iter().cloned().collect()
}

// ---------------------------------------------------------------------------
// Markdown rendering
// ---------------------------------------------------------------------------

fn py_repr_string(text: &str) -> String {
    let quote = if text.contains('\'') && !text.contains('"') {
        '"'
    } else {
        '\''
    };
    let mut out = String::new();
    out.push(quote);
    for ch in text.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if c == quote => {
                out.push('\\');
                out.push(c);
            }
            c => out.push(c),
        }
    }
    out.push(quote);
    out
}

fn py_repr_value(value: &PValue) -> String {
    match value {
        PValue::Null => "None".to_string(),
        PValue::Bool(true) => "True".to_string(),
        PValue::Bool(false) => "False".to_string(),
        PValue::Int(i) => i.to_string(),
        PValue::UInt(u) => u.to_string(),
        PValue::Float(f) => crate::tools::measurement_util::py_float_repr(*f),
        PValue::Str(s) => py_repr_string(s),
        PValue::Arr(items) => {
            let parts: Vec<String> = items.iter().map(py_repr_value).collect();
            format!("[{}]", parts.join(", "))
        }
        PValue::Obj(members) => {
            let parts: Vec<String> = members
                .iter()
                .map(|(k, v)| format!("{}: {}", py_repr_string(k), py_repr_value(v)))
                .collect();
            format!("{{{}}}", parts.join(", "))
        }
    }
}

fn cell(value: &PValue) -> String {
    match value {
        PValue::Null => "not-recorded".to_string(),
        PValue::Bool(true) => "true".to_string(),
        PValue::Bool(false) => "false".to_string(),
        PValue::Str(s) => s.replace('|', "\\|"),
        PValue::Int(i) => i.to_string(),
        PValue::UInt(u) => u.to_string(),
        PValue::Float(f) => crate::tools::measurement_util::py_float_repr(*f),
        other => py_repr_value(other).replace('|', "\\|"),
    }
}

fn table(headers: &[&str], rows: Vec<Vec<PValue>>) -> Vec<String> {
    let mut lines = Vec::new();
    lines.push(format!("| {} |", headers.join(" | ")));
    lines.push(format!(
        "|{}|",
        (0..headers.len())
            .map(|_| "---")
            .collect::<Vec<_>>()
            .join("|")
    ));
    for row in rows {
        let cells: Vec<String> = row.iter().map(cell).collect();
        lines.push(format!("| {} |", cells.join(" | ")));
    }
    lines
}

fn json_sort(value: &PValue) -> String {
    value.dumps_compact(true, true)
}

pub fn render_markdown(doc: &PValue) -> String {
    let summary = val(doc, "current_summary");
    let missing = val(doc, "missing_data");
    let mut lines: Vec<String> = Vec::new();
    lines.push("# Marginal engineering cost per accepted theorem".to_string());
    lines.push(String::new());
    lines.push(format!(
        "Task `{}` / receipt `{}`. Generated by `tools/marginal_cost.py` from committed repository files only; no timestamps, no hand-entered values, no network.",
        p_str(doc, "ticket"),
        p_str(doc, "receipt")
    ));
    lines.push(String::new());
    lines.push(p_str(doc, "scope"));
    lines.push(String::new());

    lines.push("## Definitions".to_string());
    lines.push(String::new());
    if let Some(defs) = doc.get("definitions").and_then(PValue::as_obj) {
        let mut pairs: Vec<(&String, &PValue)> = defs.iter().map(|(k, v)| (k, v)).collect();
        pairs.sort_by(|a, b| a.0.cmp(b.0));
        for (key, value) in pairs {
            lines.push(format!("- **`{key}`** — {}", cell(value)));
        }
    }
    lines.push(String::new());

    lines.push("## Inputs (paths, refs, sha256)".to_string());
    lines.push(String::new());
    let mut input_rows = Vec::new();
    for item in val(doc, "inputs").as_arr().unwrap_or(&[]) {
        let commit = item.get("commit").cloned().unwrap_or(PValue::Null);
        let commit_text = if truthy(&commit) {
            PValue::Str(py_str(&commit))
        } else {
            PValue::str("HEAD (unpinned commit)")
        };
        let roles = string_list(val(item, "roles")).join(",");
        input_rows.push(vec![
            PValue::str(format!("`{}`", p_str(item, "path"))),
            PValue::str(p_str(item, "ref")),
            commit_text,
            PValue::Str(roles),
            PValue::str(format!("`{}`", p_str(item, "sha256"))),
        ]);
    }
    lines.extend(table(
        &["path", "ref", "commit", "role", "sha256"],
        input_rows,
    ));
    lines.push(String::new());

    lines.push("## Current snapshot".to_string());
    lines.push(String::new());
    lines.push(format!(
        "- Coverage rows: **{}**; accepted: **{}**; unsupported: **{}**; statuses: {}",
        p_int(summary, "coverage_rows"),
        p_int(summary, "accepted"),
        p_int(summary, "unsupported"),
        json_sort(val(summary, "statuses"))
    ));
    lines.push(format!(
        "- Accepted by arch: {}",
        json_sort(val(summary, "accepted_by_arch"))
    ));
    lines.push(format!(
        "- Accepted by construction kind: {}",
        json_sort(val(summary, "accepted_by_construction_kind"))
    ));
    lines.push(format!(
        "- Accepted by provenance: {}",
        json_sort(val(summary, "accepted_by_provenance"))
    ));
    lines.push(format!(
        "- Accepted by solver: {}",
        json_sort(val(summary, "accepted_by_solver"))
    ));
    lines.push(format!(
        "- Construction receipts referenced: **{}** (measured footer: **{}**, without: **{}**)",
        p_int(summary, "construction_receipts_referenced"),
        p_int(summary, "construction_receipts_with_measured_footer"),
        p_int(summary, "construction_receipts_without_measured_footer")
    ));
    lines.push(format!(
        "- Accepted rows with measured construction receipt: **{}**; without: **{}**",
        p_int(summary, "accepted_rows_with_measured_construction_receipt"),
        p_int(
            summary,
            "accepted_rows_without_measured_construction_receipt"
        )
    ));
    lines.push(format!(
        "- Accepted rows with construction record: **{}**; without: **{}**",
        p_int(summary, "accepted_rows_with_construction_record"),
        p_int(summary, "accepted_rows_without_construction_record")
    ));
    let totals = val(summary, "measured_sessions_total");
    lines.push(format!(
        "- Measured receipt footers: **{}**; skipped marker blocks: **{}**; kernel sessions: **{}**; elapsed_s: **{}**; max_session_s: **{}**; nonzero_rc: **{}**",
        p_int(summary, "receipts_with_measured_footer"),
        p_int(summary, "skipped_marker_blocks"),
        p_int(totals, "kernel_sessions"),
        p_str(totals, "elapsed_s"),
        p_str(totals, "max_session_s"),
        p_int(totals, "nonzero_rc")
    ));
    let emission = val(doc, "current_emission");
    lines.push(format!(
        "- Current emission rows: **{}**; matches: {}; tasks equal accepted set: **{}**",
        p_int(emission, "rows"),
        json_sort(val(emission, "matches")),
        cell(val(emission, "tasks_equal_accepted_set"))
    ));
    lines.push(String::new());

    lines.push("## Release snapshots".to_string());
    lines.push(String::new());
    let mut snapshot_rows = Vec::new();
    let mut previous_accepted: Option<i64> = None;
    for snapshot in val(doc, "snapshots").as_arr().unwrap_or(&[]) {
        let accepted = p_int(snapshot, "accepted");
        let delta = match previous_accepted {
            None => PValue::Null,
            Some(prev) => PValue::Int(accepted - prev),
        };
        let commit = snapshot.get("commit").cloned().unwrap_or(PValue::Null);
        let commit_value = if truthy(&commit) {
            PValue::Str(py_str(&commit))
        } else {
            PValue::str("HEAD")
        };
        let records = val(snapshot, "construction_records");
        snapshot_rows.push(vec![
            PValue::str(p_str(snapshot, "label")),
            commit_value,
            PValue::Int(accepted),
            delta,
            val(snapshot, "accepted_by_arch").clone(),
            val(val(snapshot, "mathematical_primitives"), "total_count").clone(),
            val(val(snapshot, "shared_library_files"), "count").clone(),
            val(records, "record_count").clone(),
            val(records, "routine_specific_hand_authored_texts").clone(),
            val(records, "hand_authored_decisions").clone(),
        ]);
        previous_accepted = Some(accepted);
    }
    lines.extend(table(
        &[
            "snapshot",
            "commit",
            "accepted",
            "delta",
            "by arch",
            "math primitives",
            "shared lib files",
            "construction records",
            "routine-specific texts",
            "hand-authored decisions",
        ],
        snapshot_rows,
    ));
    lines.push(String::new());

    lines.push("## Per-window deltas and marginal cost".to_string());
    lines.push(String::new());
    let mut window_rows = Vec::new();
    for window in val(doc, "windows").as_arr().unwrap_or(&[]) {
        let broad = val(window, "all_measured_receipts_in_window");
        let linked = val(window, "construction_linked");
        let primitive = val(window, "new_mathematical_primitives");
        let records = val(val(window, "construction_records"), "deltas");
        let broad_ratio = val(
            broad,
            "marginal_kernel_sessions_per_additional_accepted_theorem",
        );
        let linked_ratio = val(
            linked,
            "marginal_kernel_sessions_per_additional_accepted_theorem",
        );
        window_rows.push(vec![
            PValue::str(p_str(window, "id")),
            val(window, "accepted_delta").clone(),
            val(window, "accepted_added_count").clone(),
            val(window, "accepted_removed_count").clone(),
            val(window, "added_by_arch").clone(),
            val(window, "added_by_op").clone(),
            val(primitive, "total_delta").clone(),
            val(records, "routine_specific_hand_authored_texts").clone(),
            val(records, "routine_specific_hand_authored_decisions").clone(),
            val(broad, "measured_receipt_count").clone(),
            val(broad, "kernel_sessions").clone(),
            val(broad, "elapsed_s").clone(),
            val(broad_ratio, "value").clone(),
            val(linked, "linked_rows").clone(),
            val(linked, "kernel_sessions").clone(),
            val(linked, "elapsed_s").clone(),
            val(linked_ratio, "value").clone(),
        ]);
    }
    lines.extend(table(
        &[
            "window",
            "accepted Δ",
            "added",
            "removed",
            "added by arch",
            "added by op",
            "new math primitives Δ",
            "routine texts Δ",
            "routine decisions Δ",
            "measured receipts",
            "all measured sessions",
            "all measured elapsed_s",
            "all sessions / added theorem",
            "construction-linked rows",
            "construction-linked sessions",
            "construction-linked elapsed_s",
            "construction-linked sessions / added theorem",
        ],
        window_rows,
    ));
    lines.push(String::new());
    lines.push("`not-recorded` means the window has no measured data; `null` in JSON carries the same meaning with a reason. Zero-session windows with no receipts are not recorded, not zero. Ratios divide by the window `accepted_delta` and are omitted when it is not positive.".to_string());
    lines.push(String::new());

    lines.push("### Per-window added and removed task ids".to_string());
    lines.push(String::new());
    for window in val(doc, "windows").as_arr().unwrap_or(&[]) {
        let added = string_list(val(window, "accepted_added"));
        let removed = string_list(val(window, "accepted_removed"));
        let added_text = if added.is_empty() {
            "none".to_string()
        } else {
            added
                .iter()
                .map(|task| format!("`{task}`"))
                .collect::<Vec<_>>()
                .join(", ")
        };
        let removed_text = if removed.is_empty() {
            "none".to_string()
        } else {
            removed
                .iter()
                .map(|task| format!("`{task}`"))
                .collect::<Vec<_>>()
                .join(", ")
        };
        lines.push(format!(
            "- `{}`: added {}; removed {}",
            p_str(window, "id"),
            added_text,
            removed_text
        ));
    }
    lines.push(String::new());

    lines.push("## Construction records (current)".to_string());
    lines.push(String::new());
    let mut record_rows = Vec::new();
    for record in val(val(doc, "construction_records"), "records")
        .as_arr()
        .unwrap_or(&[])
    {
        record_rows.push(vec![
            PValue::str(format!("`{}`", p_str(record, "task"))),
            val(record, "method").clone(),
            val(record, "hand_choice_count").clone(),
            val(record, "routine_specific_hand_authored_texts").clone(),
            val(record, "hand_authored_decisions").clone(),
            val(record, "routine_specific_hand_authored_text_source_lines").clone(),
            val(record, "exposure_class").clone(),
            val(record, "independently_constructed").clone(),
            val(record, "emitter_reproduces").clone(),
        ]);
    }
    lines.extend(table(
        &[
            "task",
            "method",
            "hand choice count",
            "routine-specific texts",
            "decisions",
            "counted text source lines",
            "exposure class",
            "independently constructed",
            "emitter reproduces",
        ],
        record_rows,
    ));
    lines.push(String::new());
    let construction_summary = val(val(doc, "construction_records"), "summary");
    lines.push(format!(
        "- Totals: records **{}**, hand choices **{}**, routine-specific hand-authored texts **{}**, routine-specific decisions **{}**, still hand supplied **{}**.",
        p_int(construction_summary, "record_count"),
        p_int(construction_summary, "hand_choice_count"),
        p_int(construction_summary, "routine_specific_hand_authored_texts"),
        p_int(construction_summary, "routine_specific_hand_authored_decisions"),
        p_int(construction_summary, "still_hand_supplied")
    ));
    let ledger = val(construction_summary, "hand_choices_ledger");
    let reconciliation = val(ledger, "ledger_reconciliation");
    lines.push(format!(
        "- `hand-choices.csv` reconciliation: **{}** ({} record sha256 checked; ledger rows {}, sum count {}).",
        p_str(reconciliation, "status"),
        p_int(reconciliation, "record_sha256_checked"),
        p_int(ledger, "rows"),
        p_int(ledger, "sum_count")
    ));
    lines.push(String::new());

    lines.push("## Measured receipt footers".to_string());
    lines.push(String::new());
    let mut receipt_rows = Vec::new();
    for entry in val(val(doc, "receipts"), "measured")
        .as_arr()
        .unwrap_or(&[])
    {
        let referencing = val(entry, "accepted_rows_referencing")
            .as_arr()
            .map(|a| a.len() as i64)
            .unwrap_or(0);
        receipt_rows.push(vec![
            PValue::str(format!("`{}`", p_str(entry, "path"))),
            val(entry, "window").clone(),
            val(entry, "kernel_sessions").clone(),
            val(entry, "elapsed_s").clone(),
            val(entry, "max_session_s").clone(),
            val(entry, "nonzero_rc").clone(),
            val(entry, "status").clone(),
            PValue::Int(referencing),
        ]);
    }
    lines.extend(table(
        &[
            "receipt",
            "window",
            "kernel_sessions",
            "elapsed_s",
            "max_session_s",
            "nonzero_rc",
            "status",
            "referenced by accepted rows",
        ],
        receipt_rows,
    ));
    lines.push(String::new());
    let skipped = val(val(doc, "receipts"), "skipped_blocks")
        .as_arr()
        .unwrap_or(&[]);
    if !skipped.is_empty() {
        lines.push("Skipped marker blocks (never treated as measurements):".to_string());
        lines.push(String::new());
        for item in skipped {
            lines.push(format!(
                "- `{}` line {}: {} (sha256 `{}`)",
                p_str(item, "path"),
                p_int(item, "line"),
                p_str(item, "reason"),
                p_str(item, "sha256")
            ));
        }
        lines.push(String::new());
    }
    let corrections = val(val(doc, "receipts"), "corrections")
        .as_arr()
        .unwrap_or(&[]);
    if !corrections.is_empty() {
        lines.push("Applied footer corrections:".to_string());
        lines.push(String::new());
        for item in corrections {
            lines.push(format!(
                "- `{}` effective `kernel_sessions={} elapsed_s={} max_session_s={} nonzero_rc={}` from `{}` (sha256 `{}`)",
                p_str(item, "target_receipt"),
                p_int(item, "kernel_sessions"),
                p_str(item, "elapsed_s"),
                p_str(item, "max_session_s"),
                p_int(item, "nonzero_rc"),
                p_str(item, "correction_receipt"),
                p_str(item, "correction_sha256")
            ));
        }
        lines.push(String::new());
    }

    lines.push("## Missing-data accounting".to_string());
    lines.push(String::new());
    let mut missing_rows = Vec::new();
    if let Some(members) = missing.as_obj() {
        let mut pairs: Vec<(&String, &PValue)> = members.iter().map(|(k, v)| (k, v)).collect();
        pairs.sort_by(|a, b| a.0.cmp(b.0));
        for (key, value) in pairs {
            let rendered = match value {
                PValue::Arr(_) | PValue::Obj(_) => PValue::Str(json_sort(value)),
                other => other.clone(),
            };
            missing_rows.push(vec![PValue::str(format!("`{key}`")), rendered]);
        }
    }
    lines.extend(table(&["field", "value"], missing_rows));
    lines.push(String::new());

    lines.push("## Limitations".to_string());
    lines.push(String::new());
    for item in val(doc, "limitations").as_arr().unwrap_or(&[]) {
        lines.push(format!("- {}", cell(item)));
    }
    lines.push(String::new());
    lines.join("\n")
}

// ---------------------------------------------------------------------------
// CLI
// ---------------------------------------------------------------------------

fn arg_error(message: &str) -> i32 {
    eprintln!("marginal_cost: {message}");
    2
}

pub fn run(argv: &[String]) -> i32 {
    let mut root = default_root();
    let mut out_json: Option<PathBuf> = None;
    let mut out_md: Option<PathBuf> = None;
    let mut check = false;
    let mut i = 0;
    while i < argv.len() {
        let arg = argv[i].as_str();
        if matches!(arg, "--root" | "--out-json" | "--out-md") {
            if i + 1 >= argv.len() {
                return arg_error(&format!("argument {arg}: expected one argument"));
            }
            let value = PathBuf::from(&argv[i + 1]);
            match arg {
                "--root" => root = value,
                "--out-json" => out_json = Some(value),
                _ => out_md = Some(value),
            }
            i += 2;
        } else if arg == "--check" {
            check = true;
            i += 1;
        } else if arg == "-h" || arg == "--help" {
            println!(
                "usage: marginal_cost [--root DIR] [--out-json PATH] [--out-md PATH] [--check]"
            );
            return 0;
        } else if let Some(value) = arg.strip_prefix("--root=") {
            root = PathBuf::from(value);
            i += 1;
        } else if let Some(value) = arg.strip_prefix("--out-json=") {
            out_json = Some(PathBuf::from(value));
            i += 1;
        } else if let Some(value) = arg.strip_prefix("--out-md=") {
            out_md = Some(PathBuf::from(value));
            i += 1;
        } else {
            return arg_error(&format!("unrecognized arguments: {arg}"));
        }
    }
    let root = abs_norm(&root);
    let out_json = out_json
        .map(|p| abs_norm(&p))
        .unwrap_or_else(|| root.join(DEFAULT_JSON_REL));
    let out_md = out_md
        .map(|p| abs_norm(&p))
        .unwrap_or_else(|| root.join(DEFAULT_MD_REL));
    let (document, markdown) = match build_metric(&root) {
        Ok(pair) => pair,
        Err(error) => {
            eprintln!("marginal_cost: {error}");
            return 2;
        }
    };
    let json_text = format!("{}\n", document.dumps_pretty(2, true, false));
    let summary = val(&document, "current_summary");
    let totals = val(summary, "measured_sessions_total");
    let status_line = format!(
        "marginal_cost: accepted={}/{} windows={} measured_receipts={} measured_kernel_sessions={} measured_elapsed_s={} construction_linked_rows={} unmeasured_rows={} construction_records={}",
        p_int(summary, "accepted"),
        p_int(summary, "coverage_rows"),
        val(&document, "windows").as_arr().map(|a| a.len()).unwrap_or(0),
        p_int(summary, "receipts_with_measured_footer"),
        p_int(totals, "kernel_sessions"),
        p_str(totals, "elapsed_s"),
        p_int(summary, "accepted_rows_with_measured_construction_receipt"),
        p_int(summary, "accepted_rows_without_measured_construction_receipt"),
        p_int(summary, "accepted_rows_with_construction_record")
    );
    if check {
        let mut problems: Vec<String> = Vec::new();
        for (path, expected, kind) in [(&out_json, &json_text, "json"), (&out_md, &markdown, "md")]
        {
            if !path.is_file() {
                problems.push(format!(
                    "missing {kind} output: {}",
                    display_path(path, &root)
                ));
                continue;
            }
            let actual = match read_text(path) {
                Ok(text) => text,
                Err(error) => {
                    eprintln!("marginal_cost: {error}");
                    return 2;
                }
            };
            if actual != *expected {
                problems.push(format!(
                    "drift in {kind} output: {}",
                    display_path(path, &root)
                ));
            }
        }
        if !problems.is_empty() {
            for problem in problems {
                eprintln!("marginal_cost: {problem}");
            }
            return 1;
        }
        println!("{status_line}");
        println!(
            "marginal_cost: check=ok json={} md={}",
            display_path(&out_json, &root),
            display_path(&out_md, &root)
        );
        return 0;
    }
    if let Err(error) = write_text_atomic(&out_json, &json_text) {
        eprintln!("marginal_cost: {error}");
        return 2;
    }
    if let Err(error) = write_text_atomic(&out_md, &markdown) {
        eprintln!("marginal_cost: {error}");
        return 2;
    }
    println!("{status_line}");
    println!(
        "marginal_cost: wrote {} bytes={}",
        display_path(&out_json, &root),
        json_text.len()
    );
    println!(
        "marginal_cost: wrote {} bytes={}",
        display_path(&out_md, &root),
        markdown.len()
    );
    0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decimal_rounds_half_up_and_formats() {
        let a = parse_decimal("1.2345", "x").unwrap();
        assert_eq!(fmt_seconds(&a), "1.235");
        let b = parse_decimal("100000.0005", "x").unwrap();
        assert_eq!(fmt_seconds(&b), "100000.001");
        let num = parse_decimal("10", "x").unwrap();
        let den = Decimal {
            mantissa: 3,
            scale: 0,
        };
        assert_eq!(fmt_ratio(&num, &den).unwrap(), "3.333333");
        assert_eq!(
            parse_decimal("0.100", "x")
                .unwrap()
                .add(&parse_decimal("0.200", "x").unwrap())
                .to_plain_string(),
            "0.300"
        );
    }
}

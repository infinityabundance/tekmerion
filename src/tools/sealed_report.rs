//! Native port of `tools/sealed_report.py` (T11.131.7d).
//! **Not on the verdict path; no Python runtime dependency.**
//!
//! Reads the recorded sealed-pilot/population-2 CSV and census inputs under a
//! repository root, validates every row against coverage and census records,
//! and writes deterministic JSON and Markdown reports. Any recorded
//! inconsistency is a hard data error: nothing is written and exit status 2 is
//! returned.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

use crate::tools::big_math::{self, BigInt, BigRat};
use crate::tools::csv;
use crate::tools::gov_util;
use crate::tools::measurement_util::py_float_repr;
use crate::tools::py_json::{self, JsonError, ParseOptions, J};
use crate::tools::sha256;

pub const PROTOCOL: &str = "tekmerion-sealed-report";
pub const VERSION: u64 = 1;
pub const TOOL: &str = "tools/sealed_report.py";

pub const REFUSAL_STAGES: &[&str] = &["parse", "registry", "structure", "close", "unknown"];
pub const DEFAULT_JSON: &str = "research/axis-a/sealed-report.json";
pub const DEFAULT_MD: &str = "research/axis-a/sealed-report.md";
pub const POPULATION3_PLAN: &str = "research/sealed/population3-plan.json";
pub const POPULATION3_SCHEMA: &str = "tekmerion-sealed-population3-preregistration";
pub const POPULATION3_LEDGER: &str = "research/sealed/coverage-at-freeze.csv";
pub const POPULATION3_QUERY_SOURCE: &str = "problems.json#query";

pub const SYNTHESIS_STATEMENT: &str = "No result on these populations counts as independent synthesis: every target, answer and refusal is already published, so each population is a development fixture. An independent-synthesis claim requires a fresh population selected and frozen before any receipt naming its ops is written (research/sealed/population3-plan.md).";

pub const POPULATIONS: &[(&str, &str, &str)] = &[
    (
        "pilot",
        "research/axis-a/sealed-results.csv",
        "research/axis-a/sealed-refusals.json",
    ),
    (
        "population2",
        "research/axis-a/sealed-results-population2-sealedguard2.csv",
        "research/sealed/population2/sealed-refusals-sealedguard2.json",
    ),
];

pub const POP2_PRIMARY: &str = "research/axis-a/sealed-results-population2-sealedguard2.csv";
pub const POP2_OTHER: &str = "research/axis-a/sealed-results-population2.csv";

pub const CROSS_CHECK_FIELDS: &[&str] = &[
    "task",
    "arch",
    "status",
    "expected_outcome",
    "observed_outcome",
    "correct",
    "exit_code",
    "object_sha256",
    "statement_sha256",
    "validation_proof_sha256",
    "answer_sha256",
];

pub const SOURCES: &[&str] = &[
    "research/axis-a/sealed-results.csv",
    "research/axis-a/sealed-results-population2.csv",
    "research/axis-a/sealed-results-population2-sealedguard2.csv",
    "research/axis-a/sealed-refusals.json",
    "research/sealed/population2/sealed-refusals-sealedguard2.json",
    "research/receipts/xcii481-sealed-pilot.md",
    "research/receipts/xcii486-sealed-refusals.md",
    "research/receipts/xcii527-sealed-population2-run.md",
    "research/receipts/xcii529-guard-grammar.md",
    "research/sealed/population2/harness-manifest.json",
    "research/axis-a/coverage.csv",
];

pub const CANONICAL_OUTCOMES: &[&str] = &["emitted", "refused", "crashed"];

pub fn canonical_outcome(value: &str) -> String {
    let raw = value.trim();
    if raw == "proved" {
        "emitted".to_string()
    } else {
        raw.to_string()
    }
}

/// Replace path-like `.o` references in a refusal reason.
fn replace_object_paths(text: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    let mut out = String::new();
    let mut i = 0usize;
    while i < chars.len() {
        if chars[i] == '/' {
            let start = i;
            let mut j = i;
            while j < chars.len() && !chars[j].is_whitespace() && chars[j] != '"' {
                j += 1;
            }
            let run: String = chars[start..j].iter().collect();
            if let Some(pos) = run.rfind(".o") {
                let end = start + run[..pos + 2].chars().count();
                out.push_str("<object>");
                i = end;
                continue;
            }
            out.push('/');
            i += 1;
        } else {
            out.push(chars[i]);
            i += 1;
        }
    }
    out
}

pub fn normalize_reason(reason: &str, task: &str) -> String {
    let text = if task.is_empty() {
        reason.to_string()
    } else {
        reason.replace(task, "<task>")
    };
    replace_object_paths(&text)
}

fn py_str_j(value: &J) -> String {
    value.py_str()
}

fn j_str_or_empty(value: Option<&J>) -> String {
    match value {
        None | Some(J::Null) => String::new(),
        Some(J::Bool(false)) => String::new(),
        Some(J::Int(0)) | Some(J::UInt(0)) => String::new(),
        Some(J::Float(n)) if *n == 0.0 => String::new(),
        Some(J::Str(s)) => s.clone(),
        Some(other) => py_str_j(other),
    }
}

fn j_trimmed(value: Option<&J>) -> String {
    j_str_or_empty(value).trim().to_string()
}

fn j_eq_str(value: Option<&J>, want: &str) -> bool {
    matches!(value, Some(J::Str(s)) if s == want)
}

/// Python `int(value)` for the scalar types present in census/CSV records.
fn py_int_value(value: Option<&J>) -> Option<i64> {
    match value {
        None | Some(J::Null) => None,
        Some(J::Bool(b)) => Some(if *b { 1 } else { 0 }),
        Some(J::Int(n)) => Some(*n),
        Some(J::UInt(n)) => i64::try_from(*n).ok(),
        Some(J::BigInt(text)) => text.parse::<i64>().ok(),
        Some(J::Float(f)) if f.is_finite() && f.fract() == 0.0 => Some(*f as i64),
        Some(J::Str(s)) => py_int_parse(s),
        _ => None,
    }
}

fn py_int_parse(raw: &str) -> Option<i64> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    if let Some(rest) = trimmed.strip_prefix('+') {
        return rest.parse::<i64>().ok();
    }
    trimmed.parse::<i64>().ok()
}

fn py_int_row(row: &BTreeMap<String, String>, key: &str) -> Option<i64> {
    let raw = row.get(key).map(String::as_str).unwrap_or("");
    py_int_parse(raw)
}

#[derive(Debug, Clone)]
struct Dec {
    value: BigRat,
}

impl Dec {
    fn zero() -> Dec {
        Dec {
            value: BigRat::zero(),
        }
    }

    fn from_i64(n: i64) -> Dec {
        Dec {
            value: BigRat::from_i64(n),
        }
    }

    fn parse(raw: &str) -> Option<Dec> {
        let text = raw.trim();
        if text.is_empty() {
            return None;
        }
        let (negative, rest) = if let Some(r) = text.strip_prefix('-') {
            (true, r)
        } else if let Some(r) = text.strip_prefix('+') {
            (false, r)
        } else {
            (false, text)
        };
        let (mantissa, exp) = match rest.find(['e', 'E']) {
            Some(pos) => {
                let exp_text = &rest[pos + 1..];
                let exp: i64 = exp_text.parse().ok()?;
                (&rest[..pos], exp)
            }
            None => (rest, 0i64),
        };
        if mantissa.is_empty() {
            return None;
        }
        let mut digits = String::new();
        let mut frac_len: i64 = 0;
        let mut seen_dot = false;
        for ch in mantissa.chars() {
            match ch {
                '0'..='9' => digits.push(ch),
                '.' if !seen_dot => seen_dot = true,
                _ => return None,
            }
            if seen_dot && ch != '.' {
                frac_len += 1;
            }
        }
        if digits.is_empty() {
            return None;
        }
        let mut num = big_math::parse_decimal(&digits)?;
        if negative {
            num = num.neg();
        }
        let scale = frac_len - exp;
        let den = if scale >= 0 {
            BigInt::from_i64(10).pow_u64(scale as u64)
        } else {
            num = num.mul(&BigInt::from_i64(10).pow_u64((-scale) as u64));
            BigInt::one()
        };
        Some(Dec {
            value: BigRat::new(num, den),
        })
    }

    fn add(&self, other: &Dec) -> Dec {
        Dec {
            value: self.value.add(&other.value),
        }
    }

    fn div_i64(&self, n: i64) -> Dec {
        Dec {
            value: self.value.div(&BigRat::from_i64(n)),
        }
    }

    fn is_negative(&self) -> bool {
        self.value.is_negative()
    }

    fn to_f64(&self) -> f64 {
        bigrat_to_f64(&self.value)
    }
}

fn bigint_abs_decimal(value: &BigInt) -> String {
    if value.sign() < 0 {
        value.neg().to_string()
    } else {
        value.to_string()
    }
}

fn bigrat_to_f64(value: &BigRat) -> f64 {
    if value.is_zero() {
        return 0.0;
    }
    let negative = value.is_negative();
    let num = bigint_abs_decimal(value.numerator());
    let den = bigint_abs_decimal(value.denominator());
    let num_int = big_math::parse_decimal(&num).unwrap_or_else(BigInt::zero);
    let den_int = big_math::parse_decimal(&den).unwrap_or_else(BigInt::one);
    let (int_part, mut rem) = num_int.div_rem_floor(&den_int);
    let ten = BigInt::from_i64(10);
    let mut out = String::new();
    if negative {
        out.push('-');
    }
    out.push_str(&int_part.to_string());
    out.push('.');
    let mut digits = 0usize;
    while digits < 40 {
        rem = rem.mul(&ten);
        let (digit, next_rem) = rem.div_rem_floor(&den_int);
        out.push_str(&digit.to_string());
        rem = next_rem;
        digits += 1;
        if rem.is_zero() {
            break;
        }
    }
    out.parse::<f64>().unwrap_or(0.0)
}

struct Row {
    map: BTreeMap<String, String>,
    line: usize,
    file: String,
}

impl Row {
    fn get(&self, key: &str) -> &str {
        self.map.get(key).map(String::as_str).unwrap_or("")
    }
}

struct PopAgg {
    j: J,
    total_dur: Dec,
    mean_dur: Dec,
}

fn json_error_message(error: &JsonError) -> String {
    match error {
        JsonError::Malformed(reason) => reason.clone(),
        JsonError::DuplicateKey(key) => format!("duplicate key {key:?}"),
        JsonError::UnsupportedFloat(token) => format!("unsupported float {token}"),
        JsonError::InvalidConstant(token) => format!("invalid constant {token}"),
    }
}

fn is_stage(stage: &str) -> bool {
    REFUSAL_STAGES.contains(&stage)
}

fn stage_index(stage: &str) -> usize {
    REFUSAL_STAGES
        .iter()
        .position(|s| *s == stage)
        .unwrap_or(99)
}

pub fn sha256_text(text: &str) -> String {
    sha256::hex(text.as_bytes())
}

fn read_sources(root: &Path, errors: &mut Vec<String>) -> Vec<J> {
    let mut out = Vec::new();
    for rel in SOURCES {
        let path = root.join(rel);
        if !path.is_file() {
            errors.push(format!("missing source: {rel}"));
            continue;
        }
        let bytes = match fs::metadata(&path) {
            Ok(meta) => meta.len(),
            Err(_) => 0,
        };
        let digest = match sha256::hex_file(&path) {
            Ok(value) => value,
            Err(error) => {
                errors.push(format!("cannot read source {rel}: {error}"));
                continue;
            }
        };
        out.push(J::obj(vec![
            ("path", J::str(*rel)),
            ("bytes", J::int(bytes as i64)),
            ("sha256", J::str(digest)),
        ]));
    }
    out
}

fn generated_from(sources: &[J]) -> String {
    let mut payload = String::new();
    for source in sources {
        let path = source.get("path").and_then(J::as_str).unwrap_or("");
        let digest = source.get("sha256").and_then(J::as_str).unwrap_or("");
        payload.push_str(&format!("{path}:{digest}\n"));
    }
    sha256_text(&payload)
}

fn read_csv_records(path: &Path) -> Result<(Vec<String>, Vec<BTreeMap<String, String>>), String> {
    let text = fs::read_to_string(path).map_err(|e| e.to_string())?;
    crate::tools::reuse_guard::refuse_text(
        &format!("sealed_report csv {}", path.display()),
        &text,
    )?;
    let rows = csv::parse(&text)?;
    let Some((header, body)) = rows.split_first() else {
        return Ok((Vec::new(), Vec::new()));
    };
    let mut out = Vec::new();
    for row in body {
        let mut map = BTreeMap::new();
        for (index, key) in header.iter().enumerate() {
            map.insert(key.clone(), row.get(index).cloned().unwrap_or_default());
        }
        out.push(map);
    }
    Ok((header.clone(), out))
}

fn read_csv(path: &Path, rel: &str, errors: &mut Vec<String>) -> Vec<Row> {
    if !path.is_file() {
        errors.push(format!("missing results csv: {rel}"));
        return Vec::new();
    }
    let (header, rows) = match read_csv_records(path) {
        Ok(value) => value,
        Err(_) => {
            errors.push(format!("{rel}: invalid CSV"));
            return Vec::new();
        }
    };
    let required = [
        "task",
        "arch",
        "status",
        "expected_outcome",
        "observed_outcome",
        "correct",
        "exit_code",
        "duration_s",
        "object_sha256",
        "statement_sha256",
        "validation_proof_sha256",
        "answer_sha256",
    ];
    let present: BTreeSet<&str> = header.iter().map(String::as_str).collect();
    let mut missing: Vec<&str> = required
        .iter()
        .copied()
        .filter(|column| !present.contains(column))
        .collect();
    missing.sort();
    if !missing.is_empty() {
        errors.push(format!("{rel}: missing columns: {}", missing.join(", ")));
        return Vec::new();
    }
    rows.into_iter()
        .enumerate()
        .map(|(index, map)| Row {
            map,
            line: index + 2,
            file: rel.to_string(),
        })
        .collect()
}

fn read_census(path: &Path, rel: &str, errors: &mut Vec<String>) -> BTreeMap<String, J> {
    if !path.is_file() {
        errors.push(format!("missing census json: {rel}"));
        return BTreeMap::new();
    }
    let text = match fs::read_to_string(path) {
        Ok(text) => text,
        Err(error) => {
            errors.push(format!("{rel}: invalid JSON: {error}"));
            return BTreeMap::new();
        }
    };
    if let Err(message) =
        crate::tools::reuse_guard::refuse_text(&format!("sealed_report {rel}"), &text)
    {
        errors.push(message);
        return BTreeMap::new();
    }
    let data = match py_json::parse(&text, ParseOptions::relaxed()) {
        Ok(value) => value,
        Err(error) => {
            errors.push(format!(
                "{rel}: invalid JSON: {}",
                json_error_message(&error)
            ));
            return BTreeMap::new();
        }
    };
    let Some(tasks) = data.get("tasks").and_then(J::as_arr) else {
        errors.push(format!("{rel}: 'tasks' is not a list"));
        return BTreeMap::new();
    };
    let mut out = BTreeMap::new();
    for entry in tasks {
        let task = match entry.get("task").and_then(J::as_str) {
            Some(text) if !text.is_empty() => text.to_string(),
            _ => {
                errors.push(format!("{rel}: census entry without a task id"));
                continue;
            }
        };
        if out.contains_key(&task) {
            errors.push(format!("{rel}: duplicate census task: {task}"));
            continue;
        }
        out.insert(task, entry.clone());
    }
    out
}

fn read_coverage(
    path: &Path,
    rel: &str,
    errors: &mut Vec<String>,
) -> BTreeMap<String, BTreeMap<String, String>> {
    if !path.is_file() {
        errors.push(format!("missing coverage csv: {rel}"));
        return BTreeMap::new();
    }
    let (header, rows) = match read_csv_records(path) {
        Ok(value) => value,
        Err(_) => {
            errors.push(format!("{rel}: invalid CSV"));
            return BTreeMap::new();
        }
    };
    let required = ["task", "arch", "op", "family"];
    let present: BTreeSet<&str> = header.iter().map(String::as_str).collect();
    let mut missing: Vec<&str> = required
        .iter()
        .copied()
        .filter(|column| !present.contains(column))
        .collect();
    missing.sort();
    if !missing.is_empty() {
        errors.push(format!("{rel}: missing columns: {}", missing.join(", ")));
        return BTreeMap::new();
    }
    let mut out = BTreeMap::new();
    for (index, row) in rows.into_iter().enumerate() {
        let task = row
            .get("task")
            .map(|s| s.trim().to_string())
            .unwrap_or_default();
        if task.is_empty() {
            errors.push(format!("{rel}: row {}: empty task", index + 2));
            continue;
        }
        if out.contains_key(&task) {
            errors.push(format!("{rel}: duplicate coverage task: {task}"));
            continue;
        }
        out.insert(task, row);
    }
    out
}

fn parse_duration(row: &Row, errors: &mut Vec<String>) -> Dec {
    let raw = row.get("duration_s").trim().to_string();
    match Dec::parse(&raw) {
        Some(value) => {
            if value.is_negative() {
                errors.push(format!(
                    "{}: row {} task {}: negative duration_s {}",
                    row.file,
                    row.line,
                    row.get("task"),
                    gov_util::py_repr(&raw)
                ));
            }
            value
        }
        None => {
            errors.push(format!(
                "{}: row {} task {}: invalid duration_s {}",
                row.file,
                row.line,
                row.get("task"),
                gov_util::py_repr(&raw)
            ));
            Dec::zero()
        }
    }
}

fn validate_population(
    pop_name: &str,
    results_rel: &str,
    census_rel: &str,
    rows: &[Row],
    census: &BTreeMap<String, J>,
    coverage: &BTreeMap<String, BTreeMap<String, String>>,
    errors: &mut Vec<String>,
) {
    let _ = pop_name;
    let mut seen_tasks: BTreeSet<String> = BTreeSet::new();
    for row in rows {
        let task = row.get("task").to_string();
        let rel = &row.file;
        let line = row.line;
        if seen_tasks.contains(&task) {
            errors.push(format!("{rel}: row {line} duplicate task: {task}"));
        }
        seen_tasks.insert(task.clone());

        let raw_outcome = row.get("observed_outcome").trim().to_string();
        let outcome = canonical_outcome(&raw_outcome);
        let raw_expected = row.get("expected_outcome").trim().to_string();
        let expected = canonical_outcome(&raw_expected);
        let correct_raw = row.get("correct").trim().to_ascii_lowercase();
        if correct_raw != "true" && correct_raw != "false" {
            errors.push(format!(
                "{rel}: row {line} task {task}: correct must be true/false, got {}",
                gov_util::py_repr(&correct_raw)
            ));
        }
        let is_correct = correct_raw == "true";
        if !CANONICAL_OUTCOMES.contains(&outcome.as_str()) {
            errors.push(format!(
                "{rel}: row {line} task {task}: unknown observed_outcome {}",
                gov_util::py_repr(&raw_outcome)
            ));
        }
        if !CANONICAL_OUTCOMES.contains(&expected.as_str()) {
            errors.push(format!(
                "{rel}: row {line} task {task}: unknown expected_outcome {}",
                gov_util::py_repr(&raw_expected)
            ));
        }
        if is_correct != (outcome == expected) {
            errors.push(format!(
                "{rel}: row {line} task {task}: correct={correct_raw} disagrees with observed_outcome={} / expected_outcome={}",
                gov_util::py_repr(&outcome),
                gov_util::py_repr(&expected)
            ));
        }

        let digest = row.get("answer_sha256").trim().to_string();
        if outcome == "emitted" && digest.is_empty() {
            errors.push(format!(
                "{rel}: row {line} task {task}: DATA ERROR: observed 'emitted' but answer_sha256 is empty (not smoothed)"
            ));
        }
        if !digest.is_empty() && outcome != "emitted" {
            errors.push(format!(
                "{rel}: row {line} task {task}: answer_sha256 is present but observed_outcome={}",
                gov_util::py_repr(&outcome)
            ));
        }

        match coverage.get(&task) {
            None => errors.push(format!(
                "{results_rel}: task {task} is absent from research/axis-a/coverage.csv"
            )),
            Some(cov) => {
                let cov_arch = cov.get("arch").map(|s| s.trim()).unwrap_or("");
                let row_arch = row.get("arch").trim();
                if !cov_arch.is_empty() && !row_arch.is_empty() && cov_arch != row_arch {
                    errors.push(format!(
                        "{results_rel}: task {task}: arch={} disagrees with coverage arch={}",
                        gov_util::py_repr(row_arch),
                        gov_util::py_repr(cov_arch)
                    ));
                }
            }
        }

        if outcome == "refused" {
            let Some(entry) = census.get(&task) else {
                errors.push(format!(
                    "{census_rel}: task {task} is refused but absent from the census"
                ));
                continue;
            };
            let stage_value = entry.get("stage");
            let stage = match stage_value {
                Some(J::Str(text)) => text.clone(),
                other => other.map(py_str_j).unwrap_or_else(|| "None".to_string()),
            };
            if !is_stage(&stage) {
                errors.push(format!(
                    "{census_rel}: task {task}: stage {} is outside {}",
                    gov_util::py_repr(&stage),
                    REFUSAL_STAGES.join(", ")
                ));
            }
            let answer_bytes = match entry.get("answer_bytes") {
                None => 0,
                Some(value) => match py_int_value(Some(value)) {
                    Some(number) => number,
                    None => {
                        errors.push(format!(
                            "{census_rel}: task {task}: non-integer answer_bytes {}",
                            value.py_repr()
                        ));
                        0
                    }
                },
            };
            if answer_bytes < 0 {
                errors.push(format!(
                    "{census_rel}: task {task}: negative answer_bytes {answer_bytes}"
                ));
            }
            let census_digest = j_trimmed(entry.get("answer_sha256"));
            if answer_bytes > 0 && census_digest.is_empty() {
                errors.push(format!(
                    "{census_rel}: task {task}: answer_bytes={answer_bytes} but answer_sha256 is empty"
                ));
            }
            if !census_digest.is_empty() && answer_bytes == 0 {
                errors.push(format!(
                    "{census_rel}: task {task}: answer_sha256 present but answer_bytes=0"
                ));
            }
            if outcome == "refused" && (answer_bytes != 0 || !census_digest.is_empty()) {
                errors.push(format!(
                    "{census_rel}: task {task}: refused row records an answer (answer_bytes={answer_bytes})"
                ));
            }
            let row_exit = py_int_row(&row.map, "exit_code");
            // Python int(entry.get("exit_code", "")): missing/null is an error.
            let entry_exit_parse = match entry.get("exit_code") {
                None => None,
                Some(J::Null) => None,
                Some(value) => py_int_value(Some(value)),
            };
            match (row_exit, entry_exit_parse) {
                (Some(row_value), Some(entry_value)) => {
                    if row_value != entry_value {
                        errors.push(format!(
                            "{census_rel}: task {task}: exit_code {} disagrees with CSV {}",
                            entry
                                .get("exit_code")
                                .map(J::py_repr)
                                .unwrap_or_else(|| "None".to_string()),
                            gov_util::py_repr(row.get("exit_code"))
                        ));
                    }
                }
                _ => {
                    errors.push(format!("{census_rel}: task {task}: non-integer exit_code"));
                }
            }
        }
    }

    let extra: Vec<String> = census
        .keys()
        .filter(|task| !seen_tasks.contains(*task))
        .cloned()
        .collect();
    for task in extra {
        errors.push(format!(
            "{census_rel}: census task {task} is absent from {results_rel}"
        ));
    }
}

fn sorted_counts_reasons(counts: &BTreeMap<(String, String), i64>) -> Vec<J> {
    let mut items: Vec<((String, String), i64)> =
        counts.iter().map(|(k, v)| (k.clone(), *v)).collect();
    items.sort_by(|a, b| {
        (stage_index(&a.0 .0), -a.1, a.0 .1.clone()).cmp(&(
            stage_index(&b.0 .0),
            -b.1,
            b.0 .1.clone(),
        ))
    });
    items
        .into_iter()
        .map(|((stage, reason), count)| {
            J::obj(vec![
                ("stage", J::str(stage)),
                ("reason", J::str(reason)),
                ("count", J::int(count)),
            ])
        })
        .collect()
}

fn aggregate_population(
    pop_name: &str,
    results_rel: &str,
    census_rel: &str,
    rows: &[Row],
    census: &BTreeMap<String, J>,
    coverage: &BTreeMap<String, BTreeMap<String, String>>,
    errors: &mut Vec<String>,
) -> PopAgg {
    let _ = pop_name;
    let mut counts: BTreeMap<String, i64> = BTreeMap::new();
    for row in rows {
        let outcome = canonical_outcome(row.get("observed_outcome"));
        *counts.entry(outcome).or_insert(0) += 1;
    }
    let emitted = *counts.get("emitted").unwrap_or(&0);
    let refused = *counts.get("refused").unwrap_or(&0);
    let crashed = *counts.get("crashed").unwrap_or(&0);
    let expectation_correct = rows
        .iter()
        .filter(|row| row.get("correct").trim().eq_ignore_ascii_case("true"))
        .count() as i64;

    let mut stage_counts: BTreeMap<String, i64> = BTreeMap::new();
    for stage in REFUSAL_STAGES {
        stage_counts.insert((*stage).to_string(), 0);
    }
    let mut reason_counts: BTreeMap<(String, String), i64> = BTreeMap::new();
    let mut reason_class_counts: BTreeMap<(String, String), i64> = BTreeMap::new();
    let mut answer_bearing_targets = 0i64;
    let mut answer_bytes_total = 0i64;
    let mut answer_bytes_by_target: BTreeMap<String, i64> = BTreeMap::new();

    for row in rows {
        let task = row.get("task").to_string();
        let outcome = canonical_outcome(row.get("observed_outcome"));
        let digest = row.get("answer_sha256").trim().to_string();
        if !digest.is_empty() {
            answer_bearing_targets += 1;
        }
        let entry = census.get(&task);
        if outcome == "refused" {
            if let Some(entry) = entry {
                let stage = match entry.get("stage") {
                    Some(J::Str(text)) => text.clone(),
                    other => other.map(py_str_j).unwrap_or_else(|| "None".to_string()),
                };
                if let Some(value) = stage_counts.get_mut(&stage) {
                    *value += 1;
                }
                let reason = match entry.get("reason") {
                    None => String::new(),
                    Some(value) => py_str_j(value),
                };
                *reason_counts
                    .entry((stage.clone(), reason.clone()))
                    .or_insert(0) += 1;
                *reason_class_counts
                    .entry((stage.clone(), normalize_reason(&reason, &task)))
                    .or_insert(0) += 1;
            }
        }
        let nbytes = if let Some(entry) = entry {
            match entry.get("answer_bytes") {
                None => 0,
                Some(value) => py_int_value(Some(value)).unwrap_or(0),
            }
        } else {
            0
        };
        answer_bytes_total += nbytes;
        if !digest.is_empty() {
            answer_bytes_by_target.insert(task, nbytes);
        }
    }

    let reasons = sorted_counts_reasons(&reason_counts);
    let reason_classes = sorted_counts_reasons(&reason_class_counts);

    let durations: Vec<Dec> = rows.iter().map(|row| parse_duration(row, errors)).collect();
    let mut total_duration = Dec::zero();
    for duration in &durations {
        total_duration = total_duration.add(duration);
    }
    let mean_duration = if rows.is_empty() {
        Dec::zero()
    } else {
        total_duration.div_i64(rows.len() as i64)
    };

    let mut family_to_stages: BTreeMap<String, BTreeMap<String, i64>> = BTreeMap::new();
    let mut family_to_arches: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    let mut family_targets: BTreeMap<String, i64> = BTreeMap::new();
    let mut ops: BTreeSet<String> = BTreeSet::new();
    let mut families: BTreeSet<String> = BTreeSet::new();
    let mut arches: BTreeSet<String> = BTreeSet::new();
    let mut tasks_with_empty_family = 0i64;
    for row in rows {
        let task = row.get("task");
        let cov = coverage.get(task);
        let op = cov
            .and_then(|c| c.get("op"))
            .map(|s| s.trim())
            .unwrap_or("");
        let family = cov
            .and_then(|c| c.get("family"))
            .map(|s| s.trim())
            .unwrap_or("");
        let row_arch = row.get("arch").trim();
        let arch = if !row_arch.is_empty() {
            row_arch
        } else {
            cov.and_then(|c| c.get("arch"))
                .map(|s| s.trim())
                .unwrap_or("")
        };
        if !op.is_empty() {
            ops.insert(op.to_string());
        }
        if !family.is_empty() {
            families.insert(family.to_string());
        } else {
            tasks_with_empty_family += 1;
        }
        if !arch.is_empty() {
            arches.insert(arch.to_string());
        }
        let key = if family.is_empty() {
            "(none)".to_string()
        } else {
            family.to_string()
        };
        family_to_arches
            .entry(key.clone())
            .or_default()
            .insert(arch.to_string());
        *family_targets.entry(key.clone()).or_insert(0) += 1;
        let outcome = canonical_outcome(row.get("observed_outcome"));
        if outcome == "refused" {
            if let Some(entry) = census.get(task) {
                if let Some(J::Str(stage)) = entry.get("stage") {
                    if is_stage(stage) {
                        *family_to_stages
                            .entry(key)
                            .or_default()
                            .entry(stage.clone())
                            .or_insert(0) += 1;
                    }
                }
            }
        }
    }

    let mut family_blocks = Vec::new();
    for (family, stages) in &family_to_stages {
        let arches_list: Vec<J> = family_to_arches
            .get(family)
            .map(|set| {
                set.iter()
                    .filter(|a| !a.is_empty())
                    .map(|a| J::str(a.clone()))
                    .collect()
            })
            .unwrap_or_default();
        let mut class_list = Vec::new();
        for stage in REFUSAL_STAGES {
            class_list.push((*stage, J::int(*stages.get(*stage).unwrap_or(&0))));
        }
        family_blocks.push((
            family.clone(),
            J::obj(vec![
                ("targets", J::int(*family_targets.get(family).unwrap_or(&0))),
                ("arches", J::Arr(arches_list)),
                ("refusal_classes", J::obj(class_list)),
            ]),
        ));
    }

    let shared_two: Vec<J> = REFUSAL_STAGES
        .iter()
        .filter(|stage| {
            family_to_stages
                .values()
                .filter(|stages| *stages.get(**stage).unwrap_or(&0) > 0)
                .count()
                >= 2
        })
        .map(|stage| J::str(*stage))
        .collect();
    let shared_all: Vec<J> = REFUSAL_STAGES
        .iter()
        .filter(|stage| {
            !family_to_stages.is_empty()
                && family_to_stages
                    .values()
                    .all(|stages| *stages.get(**stage).unwrap_or(&0) > 0)
        })
        .map(|stage| J::str(*stage))
        .collect();

    let answer_bytes_by_target_j = J::Obj(
        answer_bytes_by_target
            .iter()
            .map(|(task, nbytes)| (task.clone(), J::int(*nbytes)))
            .collect(),
    );

    let budget_basis = "not recorded: each target was exercised once at the recorded 8G cap; no larger-budget run exists in the sealed records";
    let dep_basis = if answer_bearing_targets == 0 {
        "no answer was emitted, so there is no certificate to dependency-close"
    } else {
        "not recorded for the emitted answers"
    };
    let checked_reason = format!(
        "no kernel verdict exists for any emitted answer; {answer_bearing_targets} answer(s) were emitted in this population"
    );

    let j = J::obj(vec![
        ("results", J::str(results_rel)),
        ("census", J::str(census_rel)),
        ("targets", J::int(rows.len() as i64)),
        ("emitted", J::int(emitted)),
        ("refused", J::int(refused)),
        ("crashed", J::int(crashed)),
        ("expectation_correct", J::int(expectation_correct)),
        ("single_attempt_success", J::int(emitted)),
        ("budget_constrained_success", J::Null),
        ("budget_constrained_success_basis", J::str(budget_basis)),
        (
            "dependency_closed",
            if answer_bearing_targets == 0 {
                J::int(0)
            } else {
                J::Null
            },
        ),
        ("dependency_closed_basis", J::str(dep_basis)),
        ("answer_bearing_targets", J::int(answer_bearing_targets)),
        ("answer_bytes_total", J::int(answer_bytes_total)),
        ("answer_bytes_by_target", answer_bytes_by_target_j),
        (
            "cost",
            J::obj(vec![
                ("total_duration_s", J::Float(total_duration.to_f64())),
                ("mean_duration_s", J::Float(mean_duration.to_f64())),
            ]),
        ),
        (
            "refusal_classes_by_stage",
            J::obj(
                REFUSAL_STAGES
                    .iter()
                    .map(|stage| {
                        (
                            (*stage).to_string(),
                            J::int(*stage_counts.get(*stage).unwrap_or(&0)),
                        )
                    })
                    .collect::<Vec<_>>(),
            ),
        ),
        ("refusal_reasons", J::Arr(reasons)),
        ("refusal_reason_classes", J::Arr(reason_classes)),
        (
            "independence",
            J::obj(vec![
                ("independent_synthesis", J::Bool(false)),
                ("strict_blind_population", J::Bool(false)),
                ("checked_theorem", J::Bool(false)),
                ("route_selection_independence", J::Bool(false)),
                (
                    "reasons",
                    J::obj(vec![
                        (
                            "independent_synthesis",
                            J::str("targets are drawn from the s2n-bignum benchmark dataset and accepted-family ops; no independently written implementation population"),
                        ),
                        (
                            "strict_blind_population",
                            J::str("the population is capped by the unique-(op,family) selection rule, so it is not strict-blind (T11.86.1.3 boundary)"),
                        ),
                        ("checked_theorem", J::str(checked_reason)),
                        (
                            "route_selection_independence",
                            J::str("route and refusal stages are recorded from the emitter/census, not selected independently of the construction engine"),
                        ),
                    ]),
                ),
            ]),
        ),
        (
            "cross_family",
            J::obj(vec![
                (
                    "distinct_ops",
                    J::Arr(ops.iter().map(|s| J::str(s.clone())).collect()),
                ),
                (
                    "distinct_families",
                    J::Arr(families.iter().map(|s| J::str(s.clone())).collect()),
                ),
                (
                    "distinct_arches",
                    J::Arr(arches.iter().map(|s| J::str(s.clone())).collect()),
                ),
                ("distinct_op_count", J::int(ops.len() as i64)),
                ("distinct_family_count", J::int(families.len() as i64)),
                ("distinct_arch_count", J::int(arches.len() as i64)),
                ("tasks_with_empty_family", J::int(tasks_with_empty_family)),
                ("families", J::Obj(family_blocks)),
                (
                    "shared_refusal_classes_at_least_two_families",
                    J::Arr(shared_two.clone()),
                ),
                ("shared_refusal_classes_all_families", J::Arr(shared_all)),
                (
                    "shared_refusal_class_count",
                    J::int(shared_two.len() as i64),
                ),
            ]),
        ),
    ]);
    PopAgg {
        j,
        total_dur: total_duration,
        mean_dur: mean_duration,
    }
}

fn cross_check_pop2(rows_by_results: &BTreeMap<String, Vec<Row>>, errors: &mut Vec<String>) -> J {
    let primary = rows_by_results
        .get(POP2_PRIMARY)
        .map(|rows| rows.as_slice())
        .unwrap_or(&[]);
    let other = rows_by_results
        .get(POP2_OTHER)
        .map(|rows| rows.as_slice())
        .unwrap_or(&[]);
    let mut p: BTreeMap<String, &Row> = BTreeMap::new();
    for row in primary {
        p.insert(row.get("task").to_string(), row);
    }
    let mut o: BTreeMap<String, &Row> = BTreeMap::new();
    for row in other {
        o.insert(row.get("task").to_string(), row);
    }
    let mut tasks: BTreeSet<String> = BTreeSet::new();
    tasks.extend(p.keys().cloned());
    tasks.extend(o.keys().cloned());
    let mut differing: Vec<J> = Vec::new();
    for task in tasks {
        let in_p = p.contains_key(&task);
        let in_o = o.contains_key(&task);
        if !in_p || !in_o {
            differing.push(J::obj(vec![
                ("task", J::str(task.clone())),
                ("field", J::str("presence")),
                ("primary", J::Bool(in_p)),
                ("other", J::Bool(in_o)),
            ]));
            continue;
        }
        let p_row = p[&task];
        let o_row = o[&task];
        for field in CROSS_CHECK_FIELDS {
            if p_row.get(field).trim() != o_row.get(field).trim() {
                let value_p = p_row.map.get(*field).map(|s| J::str(s.clone()));
                let value_o = o_row.map.get(*field).map(|s| J::str(s.clone()));
                differing.push(J::obj(vec![
                    ("task", J::str(task.clone())),
                    ("field", J::str(*field)),
                    ("primary", value_p.unwrap_or(J::Null)),
                    ("other", value_o.unwrap_or(J::Null)),
                ]));
            }
        }
    }
    if !differing.is_empty() {
        for item in &differing {
            let task = item.get("task").and_then(J::as_str).unwrap_or("");
            let field = item.get("field").and_then(J::as_str).unwrap_or("");
            errors.push(format!(
                "{POP2_OTHER}: cross-check disagreement with {POP2_PRIMARY}: {task} field {field}"
            ));
        }
    }
    J::obj(vec![
        ("primary", J::str(POP2_PRIMARY)),
        ("other", J::str(POP2_OTHER)),
        (
            "compared_fields",
            J::Arr(CROSS_CHECK_FIELDS.iter().map(|f| J::str(*f)).collect()),
        ),
        ("identical_outcomes", J::Bool(differing.is_empty())),
        ("differences", J::Arr(differing)),
    ])
}

fn reason_counts_from_j(items: &[J]) -> BTreeMap<(String, String), i64> {
    let mut out = BTreeMap::new();
    for item in items {
        let stage = item
            .get("stage")
            .and_then(J::as_str)
            .unwrap_or("")
            .to_string();
        let reason = item
            .get("reason")
            .and_then(J::as_str)
            .unwrap_or("")
            .to_string();
        let count = item.get("count").and_then(J::as_i64).unwrap_or(0);
        *out.entry((stage, reason)).or_insert(0) += count;
    }
    out
}

fn total_report(pops: &[(&str, &PopAgg)], errors: &mut Vec<String>) -> J {
    let _ = errors;
    let mut stage_totals: BTreeMap<String, i64> = BTreeMap::new();
    for stage in REFUSAL_STAGES {
        stage_totals.insert((*stage).to_string(), 0);
    }
    let mut reason_totals: BTreeMap<(String, String), i64> = BTreeMap::new();
    let mut reason_class_totals: BTreeMap<(String, String), i64> = BTreeMap::new();
    let mut family_to_stages: BTreeMap<String, BTreeMap<String, i64>> = BTreeMap::new();
    let mut ops: BTreeSet<String> = BTreeSet::new();
    let mut families: BTreeSet<String> = BTreeSet::new();
    let mut arches: BTreeSet<String> = BTreeSet::new();
    let mut total_dec = Dec::zero();
    for (_, pop) in pops {
        let j = &pop.j;
        if let Some(stages) = j.get("refusal_classes_by_stage") {
            for stage in REFUSAL_STAGES {
                let value = stages.get(stage).and_then(J::as_i64).unwrap_or(0);
                *stage_totals.get_mut(*stage).unwrap() += value;
            }
        }
        if let Some(items) = j.get("refusal_reasons").and_then(J::as_arr) {
            for ((stage, reason), count) in reason_counts_from_j(items) {
                *reason_totals.entry((stage, reason)).or_insert(0) += count;
            }
        }
        if let Some(items) = j.get("refusal_reason_classes").and_then(J::as_arr) {
            for ((stage, reason), count) in reason_counts_from_j(items) {
                *reason_class_totals.entry((stage, reason)).or_insert(0) += count;
            }
        }
        if let Some(cf) = j.get("cross_family") {
            for (key, set) in [
                ("distinct_ops", &mut ops),
                ("distinct_families", &mut families),
                ("distinct_arches", &mut arches),
            ] {
                if let Some(arr) = cf.get(key).and_then(J::as_arr) {
                    for item in arr {
                        if let Some(text) = item.as_str() {
                            set.insert(text.to_string());
                        }
                    }
                }
            }
            if let Some(fam_obj) = cf.get("families") {
                if let Some(members) = fam_obj.as_obj() {
                    for (family, block) in members {
                        let entry = family_to_stages.entry(family.clone()).or_default();
                        for stage in REFUSAL_STAGES {
                            let value = block
                                .get("refusal_classes")
                                .and_then(|classes| classes.get(stage))
                                .and_then(J::as_i64)
                                .unwrap_or(0);
                            *entry.entry((*stage).to_string()).or_insert(0) += value;
                        }
                    }
                }
            }
        }
        // Python: float(sum(Decimal(str(p["cost"]["total_duration_s"])))).
        let total_float = j
            .get("cost")
            .and_then(|c| c.get("total_duration_s"))
            .and_then(J::as_f64)
            .unwrap_or(0.0);
        let text = py_float_repr(total_float);
        if let Some(dec) = Dec::parse(&text) {
            total_dec = total_dec.add(&dec);
        }
    }
    let reasons = sorted_counts_reasons(&reason_totals);
    let reason_classes = sorted_counts_reasons(&reason_class_totals);
    let shared_two: Vec<J> = REFUSAL_STAGES
        .iter()
        .filter(|stage| {
            family_to_stages
                .values()
                .filter(|stages| *stages.get(**stage).unwrap_or(&0) > 0)
                .count()
                >= 2
        })
        .map(|stage| J::str(*stage))
        .collect();
    let shared_all: Vec<J> = REFUSAL_STAGES
        .iter()
        .filter(|stage| {
            !family_to_stages.is_empty()
                && family_to_stages
                    .values()
                    .all(|stages| *stages.get(**stage).unwrap_or(&0) > 0)
        })
        .map(|stage| J::str(*stage))
        .collect();

    let sum_of = |key: &str| -> i64 {
        pops.iter()
            .map(|(_, pop)| pop.j.get(key).and_then(J::as_i64).unwrap_or(0))
            .sum()
    };
    let answer_bytes = sum_of("answer_bytes_total");
    let answer_bearing = sum_of("answer_bearing_targets");
    let total_targets_sum = sum_of("targets");
    let total_cost = total_dec.to_f64();
    let mean_cost = if total_targets_sum > 0 {
        total_dec.div_i64(total_targets_sum).to_f64()
    } else {
        0.0
    };
    let checked_reason = format!(
        "no kernel verdict exists for any emitted answer; {answer_bearing} answer(s) were emitted across both populations"
    );
    let j = J::obj(vec![
        ("targets", J::int(sum_of("targets"))),
        ("emitted", J::int(sum_of("emitted"))),
        ("refused", J::int(sum_of("refused"))),
        ("crashed", J::int(sum_of("crashed"))),
        ("expectation_correct", J::int(sum_of("expectation_correct"))),
        ("single_attempt_success", J::int(sum_of("single_attempt_success"))),
        ("budget_constrained_success", J::Null),
        (
            "budget_constrained_success_basis",
            J::str("not recorded in any population: every target was exercised once at the recorded 8G cap"),
        ),
        (
            "dependency_closed",
            if answer_bearing == 0 {
                J::int(0)
            } else {
                J::Null
            },
        ),
        (
            "dependency_closed_basis",
            J::str(
                if answer_bearing == 0 {
                    "no answer was emitted in either population, so there is no certificate to dependency-close"
                } else {
                    "not recorded for the emitted answers"
                },
            ),
        ),
        ("answer_bearing_targets", J::int(answer_bearing)),
        ("answer_bytes_total", J::int(answer_bytes)),
        (
            "cost",
            J::obj(vec![
                ("total_duration_s", J::Float(total_cost)),
                ("mean_duration_s", J::Float(mean_cost)),
            ]),
        ),
        (
            "refusal_classes_by_stage",
            J::obj(
                REFUSAL_STAGES
                    .iter()
                    .map(|stage| {
                        (
                            (*stage).to_string(),
                            J::int(*stage_totals.get(*stage).unwrap_or(&0)),
                        )
                    })
                    .collect::<Vec<_>>(),
            ),
        ),
        ("refusal_reasons", J::Arr(reasons)),
        ("refusal_reason_classes", J::Arr(reason_classes)),
        (
            "independence",
            J::obj(vec![
                ("independent_synthesis", J::Bool(false)),
                ("strict_blind_population", J::Bool(false)),
                ("checked_theorem", J::Bool(false)),
                ("route_selection_independence", J::Bool(false)),
                (
                    "reasons",
                    J::obj(vec![
                        (
                            "independent_synthesis",
                            J::str("all targets are drawn from the s2n-bignum benchmark dataset and accepted-family ops; no independently written implementation population"),
                        ),
                        (
                            "strict_blind_population",
                            J::str("both populations are capped by the unique-(op,family) selection rule, so neither is strict-blind (T11.86.1.3 boundary)"),
                        ),
                        ("checked_theorem", J::str(checked_reason)),
                        (
                            "route_selection_independence",
                            J::str("route and refusal stages are recorded from the emitter/census, not selected independently of the construction engine"),
                        ),
                    ]),
                ),
            ]),
        ),
        (
            "cross_family",
            J::obj(vec![
                (
                    "distinct_ops",
                    J::Arr(ops.iter().map(|s| J::str(s.clone())).collect()),
                ),
                (
                    "distinct_families",
                    J::Arr(families.iter().map(|s| J::str(s.clone())).collect()),
                ),
                (
                    "distinct_arches",
                    J::Arr(arches.iter().map(|s| J::str(s.clone())).collect()),
                ),
                ("distinct_op_count", J::int(ops.len() as i64)),
                ("distinct_family_count", J::int(families.len() as i64)),
                ("distinct_arch_count", J::int(arches.len() as i64)),
                (
                    "shared_refusal_classes_at_least_two_families",
                    J::Arr(shared_two.clone()),
                ),
                ("shared_refusal_classes_all_families", J::Arr(shared_all)),
                (
                    "shared_refusal_class_count",
                    J::int(shared_two.len() as i64),
                ),
            ]),
        ),
    ]);
    j
}

fn population_status(pops: &[(&str, &PopAgg)]) -> J {
    let mut entries = Vec::new();
    let mut target_count = 0i64;
    for (name, pop) in pops {
        let targets = pop.j.get("targets").and_then(J::as_i64).unwrap_or(0);
        target_count += targets;
        let results = pop.j.get("results").and_then(J::as_str).unwrap_or("");
        let census = pop.j.get("census").and_then(J::as_str).unwrap_or("");
        entries.push((
            (*name).to_string(),
            J::obj(vec![
                ("status", J::str("development-fixture")),
                ("blind", J::Bool(false)),
                ("counts_as_independent_synthesis", J::Bool(false)),
                ("targets", J::int(targets)),
                (
                    "reason",
                    J::str(format!(
                        "its {targets} result rows and typed refusals are published in {results} and {census}, so it can no longer be blind"
                    )),
                ),
            ]),
        ));
    }
    J::obj(vec![
        ("schema", J::str("tekmerion-sealed-population-status")),
        ("version", J::int(1)),
        ("populations", J::Obj(entries)),
        ("population_count", J::int(pops.len() as i64)),
        ("target_count", J::int(target_count)),
        ("statement", J::str(SYNTHESIS_STATEMENT)),
    ])
}

pub fn load_population3_plan(root: &Path) -> Result<J, String> {
    let path = root.join(POPULATION3_PLAN);
    let text = fs::read_to_string(&path)
        .map_err(|error| format!("cannot read {POPULATION3_PLAN}: {error}"))?;
    crate::tools::reuse_guard::refuse_text(&format!("sealed_report {POPULATION3_PLAN}"), &text)?;
    py_json::parse(&text, ParseOptions::relaxed()).map_err(|error| {
        format!(
            "{POPULATION3_PLAN} is not valid JSON: {}",
            json_error_message(&error)
        )
    })
}

pub fn validate_population3_plan(plan: &J, selected_tasks: &[String]) -> Result<(), String> {
    if !j_eq_str(plan.get("schema"), POPULATION3_SCHEMA) {
        let schema = plan
            .get("schema")
            .map(J::py_repr)
            .unwrap_or_else(|| "None".to_string());
        return Err(format!("unexpected plan schema: {schema}"));
    }
    let Some(selection) = plan.get("selection") else {
        return Err("plan has no selection object".to_string());
    };
    if selection.as_obj().is_none() {
        return Err("plan has no selection object".to_string());
    }
    let ledger = selection.get("ledger");
    if !j_eq_str(ledger, POPULATION3_LEDGER) {
        return Err(format!(
            "selection ledger must be {}, got {}",
            gov_util::py_repr(POPULATION3_LEDGER),
            ledger.map(J::py_repr).unwrap_or_else(|| "None".to_string())
        ));
    }
    if !j_eq_str(selection.get("touched_source"), "freeze-epoch") {
        return Err("selection must use the freeze-epoch touched set".to_string());
    }
    let query = selection.get("query_source");
    if !j_eq_str(query, POPULATION3_QUERY_SOURCE) {
        return Err(format!(
            "selection query source must be {}, got {}",
            gov_util::py_repr(POPULATION3_QUERY_SOURCE),
            query.map(J::py_repr).unwrap_or_else(|| "None".to_string())
        ));
    }
    if !matches!(selection.get("frozen_before_receipts"), Some(J::Bool(true))) {
        return Err(
            "selection must be frozen before any receipt naming its ops is written".to_string(),
        );
    }
    let Some(receipt_rule) = plan.get("receipt_rule") else {
        return Err("plan must require receipts only after the run".to_string());
    };
    if receipt_rule.as_obj().is_none()
        || !matches!(receipt_rule.get("written_after_run"), Some(J::Bool(true)))
    {
        return Err("plan must require receipts only after the run".to_string());
    }
    let Some(exclusions) = plan.get("exclusions") else {
        return Err("plan has no exclusions object".to_string());
    };
    if exclusions.as_obj().is_none() {
        return Err("plan has no exclusions object".to_string());
    }
    let pilot = exclusions.get("population1_pilot");
    let pop2 = exclusions.get("population2");
    let (Some(J::Arr(pilot)), Some(J::Arr(pop2))) = (pilot, pop2) else {
        return Err("exclusions must list population1_pilot and population2".to_string());
    };
    let pilot_ids: Vec<String> = pilot.iter().map(J::py_str).collect();
    let pop2_ids: Vec<String> = pop2.iter().map(J::py_str).collect();
    let mut combined: Vec<String> = pilot_ids.clone();
    combined.extend(pop2_ids.clone());
    if combined.is_empty() {
        return Err("exclusion lists are empty".to_string());
    }
    let unique: BTreeSet<&String> = combined.iter().collect();
    if unique.len() != combined.len() {
        return Err("exclusion lists contain duplicate task ids".to_string());
    }
    for (name, ids) in [
        ("population1_pilot", &pilot_ids),
        ("population2", &pop2_ids),
    ] {
        let mut sorted = ids.clone();
        sorted.sort();
        if *ids != sorted {
            return Err(format!("{name} exclusion list is not sorted"));
        }
    }
    if let Some(all_ids) = exclusions.get("all_task_ids") {
        if !all_ids.is_null() {
            let J::Arr(items) = all_ids else {
                return Err("exclusions.all_task_ids is not the sorted union".to_string());
            };
            let given: Vec<String> = items.iter().map(J::py_str).collect();
            let mut expected: Vec<String> = unique.iter().map(|s| (*s).clone()).collect();
            expected.sort();
            if given != expected {
                return Err("exclusions.all_task_ids is not the sorted union".to_string());
            }
        }
    }
    let excluded: BTreeSet<&String> = unique;
    let selected: BTreeSet<&String> = selected_tasks.iter().collect();
    let overlap: Vec<String> = excluded
        .intersection(&selected)
        .map(|s| (*s).clone())
        .collect();
    if !overlap.is_empty() {
        let mut sorted = overlap;
        sorted.sort();
        return Err(format!(
            "selected task(s) overlap an excluded task: {}",
            sorted.join(", ")
        ));
    }
    Ok(())
}

pub struct BuildResult {
    pub report: J,
    pub errors: Vec<String>,
}

pub fn build_report(root: &Path) -> BuildResult {
    // Reuse refusal is enforced inside each source reader (CSV/census/coverage).
    let mut errors: Vec<String> = Vec::new();
    let sources = read_sources(root, &mut errors);
    let coverage = read_coverage(
        &root.join("research/axis-a/coverage.csv"),
        "research/axis-a/coverage.csv",
        &mut errors,
    );
    let mut rows_by_results: BTreeMap<String, Vec<Row>> = BTreeMap::new();
    let mut aggs: Vec<PopAgg> = Vec::new();
    for (name, results_rel, census_rel) in POPULATIONS {
        let rows = read_csv(&root.join(results_rel), results_rel, &mut errors);
        let census = read_census(&root.join(census_rel), census_rel, &mut errors);
        rows_by_results.insert((*results_rel).to_string(), rows);
        let rows_ref = rows_by_results.get(*results_rel).unwrap();
        validate_population(
            name,
            results_rel,
            census_rel,
            rows_ref,
            &census,
            &coverage,
            &mut errors,
        );
        let agg = aggregate_population(
            name,
            results_rel,
            census_rel,
            rows_ref,
            &census,
            &coverage,
            &mut errors,
        );
        aggs.push(agg);
    }
    if !rows_by_results.contains_key(POP2_OTHER) {
        let rows = read_csv(&root.join(POP2_OTHER), POP2_OTHER, &mut errors);
        rows_by_results.insert(POP2_OTHER.to_string(), rows);
    }
    let cross = cross_check_pop2(&rows_by_results, &mut errors);
    let pop_refs: Vec<(&str, &PopAgg)> = POPULATIONS
        .iter()
        .zip(aggs.iter())
        .map(|((name, _, _), agg)| (*name, agg))
        .collect();
    let total = total_report(&pop_refs, &mut errors);
    let populations_j = J::Obj(
        pop_refs
            .iter()
            .map(|(name, agg)| ((*name).to_string(), agg.j.clone()))
            .collect(),
    );
    let report = J::obj(vec![
        ("protocol", J::str(PROTOCOL)),
        ("version", J::int(VERSION as i64)),
        ("generated_by", J::str(TOOL)),
        ("generated_from", J::str(generated_from(&sources))),
        ("populations", populations_j),
        ("population_status", population_status(&pop_refs)),
        ("total", total),
        ("cross_checks", J::obj(vec![("population2_runs", cross)])),
        ("sources", J::Arr(sources)),
        (
            "data_errors",
            J::Arr(errors.iter().map(|e| J::str(e.clone())).collect()),
        ),
    ]);
    BuildResult { report, errors }
}

fn bool_lower(value: Option<&J>) -> String {
    match value {
        Some(J::Bool(true)) => "true".to_string(),
        Some(J::Bool(false)) => "false".to_string(),
        Some(other) => other.py_str().to_lowercase(),
        None => "null".to_string(),
    }
}

fn fmt_int(value: Option<&J>) -> String {
    match value {
        None | Some(J::Null) => "not recorded".to_string(),
        Some(other) => other.py_str(),
    }
}

fn join_strings(value: Option<&J>) -> String {
    match value.and_then(J::as_arr) {
        Some(items) => items
            .iter()
            .map(|item| item.py_str())
            .collect::<Vec<_>>()
            .join(", "),
        None => String::new(),
    }
}

fn get_obj<'a>(value: &'a J, key: &str) -> Option<&'a J> {
    value.get(key)
}

fn sum_i64_in_obj(value: Option<&J>) -> i64 {
    match value.and_then(J::as_obj) {
        Some(members) => members.iter().map(|(_, v)| v.as_i64().unwrap_or(0)).sum(),
        None => 0,
    }
}

fn sum_reason_counts(items: Option<&J>) -> i64 {
    match items.and_then(J::as_arr) {
        Some(arr) => arr
            .iter()
            .map(|item| item.get("count").and_then(J::as_i64).unwrap_or(0))
            .sum(),
        None => 0,
    }
}

pub fn render_markdown(report: &J) -> String {
    let mut lines: Vec<String> = Vec::new();
    lines.push("# Sealed evaluation report".to_string());
    lines.push(String::new());
    lines.push("Generated by `tools/sealed_report.py` from the recorded files below. Every number is computed from those records; no kernel verdict is asserted.".to_string());
    lines.push(String::new());
    lines.push(format!(
        "- Protocol: `{}` v{}",
        report.get("protocol").and_then(J::as_str).unwrap_or(""),
        report.get("version").and_then(J::as_i64).unwrap_or(0)
    ));
    lines.push(format!(
        "- `generated_from`: `{}`",
        report
            .get("generated_from")
            .and_then(J::as_str)
            .unwrap_or("")
    ));
    lines.push(String::new());

    lines.push("## Sources".to_string());
    lines.push(String::new());
    lines.push("| path | bytes | SHA-256 |".to_string());
    lines.push("| --- | ---: | --- |".to_string());
    if let Some(sources) = report.get("sources").and_then(J::as_arr) {
        for src in sources {
            lines.push(format!(
                "| `{}` | {} | `{}` |",
                src.get("path").and_then(J::as_str).unwrap_or(""),
                src.get("bytes").and_then(J::as_i64).unwrap_or(0),
                src.get("sha256").and_then(J::as_str).unwrap_or("")
            ));
        }
    }
    lines.push(String::new());

    lines.push("## Population status".to_string());
    lines.push(String::new());
    let status = report.get("population_status");
    lines.push(
        status
            .and_then(|s| s.get("statement"))
            .and_then(J::as_str)
            .unwrap_or("")
            .to_string(),
    );
    lines.push(String::new());
    lines.push(
        "| population | status | targets | blind | counts as independent synthesis | reason |"
            .to_string(),
    );
    lines.push("| --- | --- | ---: | --- | --- | --- |".to_string());
    if let Some(members) = status
        .and_then(|s| s.get("populations"))
        .and_then(J::as_obj)
    {
        for (name, entry) in members {
            lines.push(format!(
                "| `{name}` | `{}` | {} | `{}` | `{}` | {} |",
                entry.get("status").and_then(J::as_str).unwrap_or(""),
                entry.get("targets").and_then(J::as_i64).unwrap_or(0),
                bool_lower(entry.get("blind")),
                bool_lower(entry.get("counts_as_independent_synthesis")),
                entry.get("reason").and_then(J::as_str).unwrap_or("")
            ));
        }
    }
    lines.push(String::new());

    lines.push("## Totals".to_string());
    lines.push(String::new());
    let total = report.get("total").cloned().unwrap_or(J::Null);
    lines.push("| metric | value |".to_string());
    lines.push("| --- | ---: |".to_string());
    let metric_keys = [
        ("targets", "targets"),
        ("emitted", "emitted (answer only; not a proof)"),
        ("refused", "refused"),
        ("crashed", "crashed"),
        ("expectation_correct", "expectation-correct"),
        ("single_attempt_success", "single-attempt success"),
        ("budget_constrained_success", "budget-constrained success"),
        ("dependency_closed", "dependency-closed"),
        ("answer_bearing_targets", "answer-bearing targets"),
        ("answer_bytes_total", "answer/certificate bytes"),
    ];
    for (key, label) in metric_keys {
        lines.push(format!("| {label} | {} |", fmt_int(total.get(key))));
    }
    lines.push(String::new());
    lines.push(format!(
        "Budget-constrained basis: {}",
        total
            .get("budget_constrained_success_basis")
            .and_then(J::as_str)
            .unwrap_or("")
    ));
    lines.push(String::new());
    lines.push(format!(
        "Dependency-closed basis: {}",
        total
            .get("dependency_closed_basis")
            .and_then(J::as_str)
            .unwrap_or("")
    ));
    lines.push(String::new());
    lines.push("### Refusal classes (total)".to_string());
    lines.push(String::new());
    lines.push("| stage | count |".to_string());
    lines.push("| --- | ---: |".to_string());
    for stage in REFUSAL_STAGES {
        lines.push(format!(
            "| {stage} | {} |",
            total
                .get("refusal_classes_by_stage")
                .and_then(|v| v.get(stage))
                .and_then(J::as_i64)
                .unwrap_or(0)
        ));
    }
    lines.push(format!(
        "| **sum** | **{}** |",
        sum_i64_in_obj(total.get("refusal_classes_by_stage"))
    ));
    lines.push(String::new());
    lines.push("### Reason classes (total, task-normalised)".to_string());
    lines.push(String::new());
    lines.push("| stage | count | reason |".to_string());
    lines.push("| --- | ---: | --- |".to_string());
    if let Some(items) = total.get("refusal_reason_classes").and_then(J::as_arr) {
        for item in items {
            lines.push(format!(
                "| {} | {} | {} |",
                item.get("stage").and_then(J::as_str).unwrap_or(""),
                item.get("count").and_then(J::as_i64).unwrap_or(0),
                item.get("reason").and_then(J::as_str).unwrap_or("")
            ));
        }
    }
    lines.push(format!(
        "| **sum** | **{}** | |",
        sum_reason_counts(total.get("refusal_reason_classes"))
    ));
    lines.push(String::new());
    lines.push("### Cross-family coverage (total)".to_string());
    lines.push(String::new());
    let cf_total = total.get("cross_family");
    lines.push(format!(
        "- distinct ops: {}",
        cf_total
            .and_then(|c| c.get("distinct_op_count"))
            .and_then(J::as_i64)
            .unwrap_or(0)
    ));
    lines.push(format!(
        "- distinct families: {}",
        cf_total
            .and_then(|c| c.get("distinct_family_count"))
            .and_then(J::as_i64)
            .unwrap_or(0)
    ));
    lines.push(format!(
        "- distinct arches: {}",
        cf_total
            .and_then(|c| c.get("distinct_arch_count"))
            .and_then(J::as_i64)
            .unwrap_or(0)
    ));
    let two =
        join_strings(cf_total.and_then(|c| c.get("shared_refusal_classes_at_least_two_families")));
    let all = join_strings(cf_total.and_then(|c| c.get("shared_refusal_classes_all_families")));
    lines.push(format!(
        "- refusal classes shared by at least two families: {} ({})",
        cf_total
            .and_then(|c| c.get("shared_refusal_class_count"))
            .and_then(J::as_i64)
            .unwrap_or(0),
        if two.is_empty() {
            "none".to_string()
        } else {
            two
        }
    ));
    let all_count = cf_total
        .and_then(|c| c.get("shared_refusal_classes_all_families"))
        .and_then(J::as_arr)
        .map(|a| a.len())
        .unwrap_or(0);
    lines.push(format!(
        "- refusal classes shared by all families: {all_count} ({})",
        if all.is_empty() {
            "none".to_string()
        } else {
            all
        }
    ));
    lines.push(String::new());

    lines.push("### Independence declarations".to_string());
    lines.push(String::new());
    lines.push("| field | value | reason |".to_string());
    lines.push("| --- | --- | --- |".to_string());
    for field in [
        "independent_synthesis",
        "strict_blind_population",
        "checked_theorem",
        "route_selection_independence",
    ] {
        let indep = total.get("independence");
        lines.push(format!(
            "| `{field}` | `{}` | {} |",
            bool_lower(indep.and_then(|i| i.get(field))),
            indep
                .and_then(|i| i.get("reasons"))
                .and_then(|r| r.get(field))
                .and_then(J::as_str)
                .unwrap_or("")
        ));
    }
    lines.push(String::new());

    if let Some(pops) = report.get("populations").and_then(J::as_obj) {
        for (name, pop) in pops {
            lines.push(format!("## Population: `{name}`"));
            lines.push(String::new());
            lines.push(format!(
                "- results: `{}`",
                pop.get("results").and_then(J::as_str).unwrap_or("")
            ));
            lines.push(format!(
                "- census: `{}`",
                pop.get("census").and_then(J::as_str).unwrap_or("")
            ));
            lines.push(String::new());
            lines.push("| metric | value |".to_string());
            lines.push("| --- | ---: |".to_string());
            for (key, label) in metric_keys {
                lines.push(format!("| {label} | {} |", fmt_int(pop.get(key))));
            }
            lines.push(String::new());
            let total_d = pop
                .get("cost")
                .and_then(|c| c.get("total_duration_s"))
                .and_then(J::as_f64)
                .unwrap_or(0.0);
            let mean_d = pop
                .get("cost")
                .and_then(|c| c.get("mean_duration_s"))
                .and_then(J::as_f64)
                .unwrap_or(0.0);
            lines.push(format!(
                "- cost: total {:.3} s, mean {:.6} s/target",
                total_d, mean_d
            ));
            lines.push(String::new());
            lines.push("Refusal classes by stage:".to_string());
            lines.push(String::new());
            lines.push("| stage | count |".to_string());
            lines.push("| --- | ---: |".to_string());
            for stage in REFUSAL_STAGES {
                lines.push(format!(
                    "| {stage} | {} |",
                    pop.get("refusal_classes_by_stage")
                        .and_then(|v| v.get(stage))
                        .and_then(J::as_i64)
                        .unwrap_or(0)
                ));
            }
            lines.push(format!(
                "| **sum** | **{}** |",
                sum_i64_in_obj(pop.get("refusal_classes_by_stage"))
            ));
            lines.push(String::new());
            lines.push("Reason text counts (verbatim):".to_string());
            lines.push(String::new());
            lines.push("```text".to_string());
            lines.push("count\tstage\treason".to_string());
            if let Some(items) = pop.get("refusal_reasons").and_then(J::as_arr) {
                for item in items {
                    lines.push(format!(
                        "{}\t{}\t{}",
                        item.get("count").and_then(J::as_i64).unwrap_or(0),
                        item.get("stage").and_then(J::as_str).unwrap_or(""),
                        item.get("reason").and_then(J::as_str).unwrap_or("")
                    ));
                }
            }
            lines.push("```".to_string());
            lines.push(String::new());
            lines.push("Reason classes (task-normalised):".to_string());
            lines.push(String::new());
            lines.push("| stage | count | reason |".to_string());
            lines.push("| --- | ---: | --- |".to_string());
            if let Some(items) = pop.get("refusal_reason_classes").and_then(J::as_arr) {
                for item in items {
                    lines.push(format!(
                        "| {} | {} | {} |",
                        item.get("stage").and_then(J::as_str).unwrap_or(""),
                        item.get("count").and_then(J::as_i64).unwrap_or(0),
                        item.get("reason").and_then(J::as_str).unwrap_or("")
                    ));
                }
            }
            lines.push(format!(
                "| **sum** | **{}** | |",
                sum_reason_counts(pop.get("refusal_reason_classes"))
            ));
            lines.push(String::new());
            let cf = pop.get("cross_family");
            lines.push("Cross-family coverage:".to_string());
            lines.push(String::new());
            lines.push(format!(
                "- distinct ops: {} ({})",
                cf.and_then(|c| c.get("distinct_op_count"))
                    .and_then(J::as_i64)
                    .unwrap_or(0),
                join_strings(cf.and_then(|c| c.get("distinct_ops")))
            ));
            let fams = join_strings(cf.and_then(|c| c.get("distinct_families")));
            lines.push(format!(
                "- distinct families: {} ({})",
                cf.and_then(|c| c.get("distinct_family_count"))
                    .and_then(J::as_i64)
                    .unwrap_or(0),
                if fams.is_empty() {
                    "none".to_string()
                } else {
                    fams
                }
            ));
            lines.push(format!(
                "- distinct arches: {} ({})",
                cf.and_then(|c| c.get("distinct_arch_count"))
                    .and_then(J::as_i64)
                    .unwrap_or(0),
                join_strings(cf.and_then(|c| c.get("distinct_arches")))
            ));
            lines.push(format!(
                "- targets with an empty family field: {}",
                cf.and_then(|c| c.get("tasks_with_empty_family"))
                    .and_then(J::as_i64)
                    .unwrap_or(0)
            ));
            let two = join_strings(
                cf.and_then(|c| c.get("shared_refusal_classes_at_least_two_families")),
            );
            lines.push(format!(
                "- refusal classes shared by at least two families: {} ({})",
                cf.and_then(|c| c.get("shared_refusal_class_count"))
                    .and_then(J::as_i64)
                    .unwrap_or(0),
                if two.is_empty() {
                    "none".to_string()
                } else {
                    two
                }
            ));
            let all = join_strings(cf.and_then(|c| c.get("shared_refusal_classes_all_families")));
            let all_count = cf
                .and_then(|c| c.get("shared_refusal_classes_all_families"))
                .and_then(J::as_arr)
                .map(|a| a.len())
                .unwrap_or(0);
            lines.push(format!(
                "- refusal classes shared by all families: {all_count} ({})",
                if all.is_empty() {
                    "none".to_string()
                } else {
                    all
                }
            ));
            lines.push(String::new());
            lines.push("Per-family refusal classes:".to_string());
            lines.push(String::new());
            lines.push(format!(
                "| family | targets | arches | {} |",
                REFUSAL_STAGES.join(" | ")
            ));
            lines.push(format!(
                "| --- | ---: | --- | {} |",
                REFUSAL_STAGES
                    .iter()
                    .map(|_| "---:")
                    .collect::<Vec<_>>()
                    .join(" | ")
            ));
            if let Some(members) = cf.and_then(|c| c.get("families")).and_then(J::as_obj) {
                for (family, block) in members {
                    let arches = join_strings(block.get("arches"));
                    let counts = REFUSAL_STAGES
                        .iter()
                        .map(|stage| {
                            block
                                .get("refusal_classes")
                                .and_then(|c| c.get(stage))
                                .and_then(J::as_i64)
                                .unwrap_or(0)
                                .to_string()
                        })
                        .collect::<Vec<_>>()
                        .join(" | ");
                    lines.push(format!(
                        "| `{family}` | {} | {arches} | {counts} |",
                        block.get("targets").and_then(J::as_i64).unwrap_or(0)
                    ));
                }
            }
            lines.push(String::new());
            lines.push("Independence declarations:".to_string());
            lines.push(String::new());
            lines.push("| field | value | reason |".to_string());
            lines.push("| --- | --- | --- |".to_string());
            for field in [
                "independent_synthesis",
                "strict_blind_population",
                "checked_theorem",
                "route_selection_independence",
            ] {
                let indep = pop.get("independence");
                lines.push(format!(
                    "| `{field}` | `{}` | {} |",
                    bool_lower(indep.and_then(|i| i.get(field))),
                    indep
                        .and_then(|i| i.get("reasons"))
                        .and_then(|r| r.get(field))
                        .and_then(J::as_str)
                        .unwrap_or("")
                ));
            }
            lines.push(String::new());
        }
    }

    lines.push("## Cross-checks".to_string());
    lines.push(String::new());
    if let Some(cc) = report
        .get("cross_checks")
        .and_then(|c| c.get("population2_runs"))
    {
        lines.push(format!(
            "- primary: `{}`",
            cc.get("primary").and_then(J::as_str).unwrap_or("")
        ));
        lines.push(format!(
            "- other: `{}`",
            cc.get("other").and_then(J::as_str).unwrap_or("")
        ));
        lines.push(format!(
            "- outcome-bearing fields identical: `{}`",
            bool_lower(cc.get("identical_outcomes"))
        ));
        lines.push(format!(
            "- compared fields: {}",
            join_strings(cc.get("compared_fields"))
        ));
        if let Some(diffs) = cc.get("differences").and_then(J::as_arr) {
            if !diffs.is_empty() {
                lines.push(String::new());
                lines.push("Differences:".to_string());
                lines.push(String::new());
                for item in diffs {
                    lines.push(format!(
                        "- `{}` field `{}`: {} vs {}",
                        item.get("task").and_then(J::as_str).unwrap_or(""),
                        item.get("field").and_then(J::as_str).unwrap_or(""),
                        item.get("primary")
                            .map(J::py_repr)
                            .unwrap_or_else(|| "None".to_string()),
                        item.get("other")
                            .map(J::py_repr)
                            .unwrap_or_else(|| "None".to_string())
                    ));
                }
            }
        }
    }
    lines.push(String::new());

    lines.push("## Data errors".to_string());
    lines.push(String::new());
    let errors: Vec<J> = report
        .get("data_errors")
        .and_then(J::as_arr)
        .map(|items| items.to_vec())
        .unwrap_or_default();
    if errors.is_empty() {
        lines.push(
            "None. Every recorded row reconciled with its census and coverage row.".to_string(),
        );
    } else {
        for err in errors {
            lines.push(format!("- {}", err.py_str()));
        }
    }
    lines.push(String::new());
    lines.join("\n")
}

pub fn dump_json(report: &J) -> String {
    report.dumps_pretty(2, true, false) + "\n"
}

fn default_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn resolve_root(raw: &str) -> PathBuf {
    let path = PathBuf::from(raw);
    match fs::canonicalize(&path) {
        Ok(resolved) => resolved,
        Err(_) => path,
    }
}

fn parse_cli(argv: &[String]) -> Result<(String, Option<String>, Option<String>), String> {
    let mut root = default_root().to_string_lossy().into_owned();
    let mut json_out: Option<String> = None;
    let mut md_out: Option<String> = None;
    let mut i = 0usize;
    while i < argv.len() {
        match argv[i].as_str() {
            "--root" => {
                i += 1;
                if i >= argv.len() {
                    return Err("argument --root: expected one argument".to_string());
                }
                root = argv[i].clone();
            }
            "--json-out" => {
                i += 1;
                if i >= argv.len() {
                    return Err("argument --json-out: expected one argument".to_string());
                }
                json_out = Some(argv[i].clone());
            }
            "--md-out" => {
                i += 1;
                if i >= argv.len() {
                    return Err("argument --md-out: expected one argument".to_string());
                }
                md_out = Some(argv[i].clone());
            }
            other => {
                return Err(format!("unrecognized arguments: {other}"));
            }
        }
        i += 1;
    }
    Ok((root, json_out, md_out))
}

pub fn run_cli(argv: &[String]) -> i32 {
    let (root_raw, json_arg, md_arg) = match parse_cli(argv) {
        Ok(values) => values,
        Err(error) => {
            eprintln!("usage: sealed_report.py [-h] [--root ROOT] [--json-out JSON_OUT] [--md-out MD_OUT]");
            eprintln!("sealed_report.py: error: {error}");
            return 2;
        }
    };
    let root = resolve_root(&root_raw);
    let result = build_report(&root);
    if !result.errors.is_empty() {
        for err in &result.errors {
            eprintln!("DATA_ERROR: {err}");
        }
        eprintln!(
            "sealed_report: refused: {} data error(s); no outputs written",
            result.errors.len()
        );
        return 2;
    }
    let json_path = match json_arg {
        Some(value) => PathBuf::from(value),
        None => root.join(DEFAULT_JSON),
    };
    let md_path = match md_arg {
        Some(value) => PathBuf::from(value),
        None => root.join(DEFAULT_MD),
    };
    let json_text = dump_json(&result.report);
    let md_text = render_markdown(&result.report);
    if let Some(parent) = json_path.parent() {
        if !parent.as_os_str().is_empty() {
            if let Err(error) = fs::create_dir_all(parent) {
                eprintln!("sealed_report: write failed: {error}");
                return 2;
            }
        }
    }
    if let Some(parent) = md_path.parent() {
        if !parent.as_os_str().is_empty() {
            if let Err(error) = fs::create_dir_all(parent) {
                eprintln!("sealed_report: write failed: {error}");
                return 2;
            }
        }
    }
    if let Err(error) = fs::write(&json_path, json_text.as_bytes()) {
        eprintln!("sealed_report: write failed: {error}");
        return 2;
    }
    if let Err(error) = fs::write(&md_path, md_text.as_bytes()) {
        eprintln!("sealed_report: write failed: {error}");
        return 2;
    }
    let total = result.report.get("total").cloned().unwrap_or(J::Null);
    let populations = result
        .report
        .get("populations")
        .and_then(J::as_obj)
        .map(|m| m.len())
        .unwrap_or(0);
    println!(
        "sealed_report: populations={} targets={} emitted={} refused={} crashed={} expectation_correct={}",
        populations,
        total.get("targets").and_then(J::as_i64).unwrap_or(0),
        total.get("emitted").and_then(J::as_i64).unwrap_or(0),
        total.get("refused").and_then(J::as_i64).unwrap_or(0),
        total.get("crashed").and_then(J::as_i64).unwrap_or(0),
        total.get("expectation_correct").and_then(J::as_i64).unwrap_or(0)
    );
    println!(
        "sealed_report: generated_from={}",
        result
            .report
            .get("generated_from")
            .and_then(J::as_str)
            .unwrap_or("")
    );
    println!("sealed_report: wrote {}", json_path.display());
    println!("sealed_report: wrote {}", md_path.display());
    0
}

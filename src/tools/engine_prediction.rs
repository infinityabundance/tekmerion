//! Native port of `tools/engine_prediction.py` (T11.131.7d).
//! **Not on the verdict path; no Python runtime dependency.**

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::fs;
use std::path::{Component, Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use crate::tools::gov_util;
use crate::tools::measurement_util::{py_round, PValue};
use crate::tools::py_json::{self, JsonError, ParseOptions, J};
use crate::tools::rate_stats;
use crate::tools::sha256;

pub const SCHEMA: &str = "tekmerion.engine-prediction-log.v1";
pub const RECORD_SCHEMA: &str = "tekmerion.engine-prediction-record.v1";
pub const CALIBRATION_SCHEMA: &str = "tekmerion.engine-prediction-calibration.v1";
pub const TASK: &str = "T11.117.9";
pub const DEFAULT_LOG_REL: &str = "research/axis-a/engine-predictions.json";
pub const DEFAULT_JSON_REL: &str = "research/axis-a/engine-prediction-calibration.json";
pub const DEFAULT_MD_REL: &str = "research/axis-a/engine-prediction-calibration.md";
pub const MAX_BLOB_BYTES: usize = 8 * 1024 * 1024;
pub const LOG_LOSS_EPSILON: f64 = 1e-15;
pub const RELIABILITY_BINS: usize = 5;

pub const OUTCOME_CLASSES: &[&str] = &[
    "accepted",
    "refused",
    "exhausted",
    "false-with-counterexample",
    "close",
    "refuse",
    "capped",
];

pub const PREDICTION_FIELDS: &[&str] = &[
    "kind",
    "prediction_id",
    "target",
    "scope",
    "created_utc",
    "mode",
    "backfill_source",
    "expected_outcome",
    "expected_close",
    "expected_failing_step",
    "expected_goal",
    "probability",
    "rationale",
    "author",
    "model",
    "identity",
    "prev_sha256",
    "record_sha256",
];

pub const OUTCOME_FIELDS: &[&str] = &[
    "kind",
    "prediction_id",
    "observed_utc",
    "actual_outcome",
    "actual_failing_step",
    "actual_goal",
    "evidence",
    "notes",
    "prev_sha256",
    "record_sha256",
];

pub const EVIDENCE_FIELDS: &[&str] = &["path", "sha256", "bytes"];
pub const IDENTITY_FIELDS: &[&str] = &["commit", "engine", "image", "freeze"];
pub const ARTIFACT_PIN_FIELDS: &[&str] = &["path", "sha256"];
pub const LOG_FIELDS: &[&str] = &[
    "schema",
    "task",
    "append_only",
    "record_count",
    "head_sha256",
    "records",
];

const FORBIDDEN_PATH_FRAGMENTS: &[&str] = &[
    ".bench/s2n-bignum/arm/proofs",
    ".bench/s2n-bignum/x86/proofs",
    ".bench/ml_files",
    ".bench/toplevel-thms",
];

#[derive(Debug, Clone)]
pub enum EpError {
    Refused(String),
    Io(String),
}

impl EpError {
    fn refused(message: impl Into<String>) -> Self {
        EpError::Refused(message.into())
    }
    fn io(message: impl Into<String>) -> Self {
        EpError::Io(message.into())
    }
}

pub fn canonical_json(value: &J) -> String {
    value.dumps_canonical(true)
}

pub fn pretty_json(value: &J) -> String {
    value.dumps_pretty(2, true, true) + "\n"
}

pub fn sha256_bytes(data: &[u8]) -> String {
    sha256::hex(data)
}

pub fn sha256_file(path: &Path) -> Result<String, String> {
    sha256::hex_file(path)
}

fn json_error_message(error: &JsonError) -> String {
    match error {
        JsonError::Malformed(reason) => reason.clone(),
        JsonError::DuplicateKey(key) => format!("duplicate key {key:?}"),
        JsonError::UnsupportedFloat(token) => format!("unsupported float {token}"),
        JsonError::InvalidConstant(token) => format!("invalid constant {token}"),
    }
}

fn py_repr_opt(value: Option<&J>) -> String {
    match value {
        None | Some(J::Null) => "None".to_string(),
        Some(other) => other.py_repr(),
    }
}

fn py_str_opt(value: Option<&J>) -> String {
    match value {
        None | Some(J::Null) => "None".to_string(),
        Some(other) => other.py_str(),
    }
}

fn j_is_none(value: Option<&J>) -> bool {
    matches!(value, None | Some(J::Null))
}

fn parse_relaxed(text: &str) -> Result<J, JsonError> {
    py_json::parse(text, ParseOptions::relaxed())
}

pub fn normalize_outcome(value: Option<&J>) -> Result<String, EpError> {
    let Some(J::Str(text)) = value else {
        return Err(EpError::refused(format!(
            "unknown-outcome: {}",
            py_repr_opt(value)
        )));
    };
    let mapped = match text.as_str() {
        "accepted" | "close" => "close",
        "refused" | "refuse" => "refuse",
        "exhausted" => "exhausted",
        "false-with-counterexample" => "false-with-counterexample",
        "capped" => "capped",
        _ => {
            return Err(EpError::refused(format!(
                "unknown-outcome: {}",
                py_repr_opt(value)
            )))
        }
    };
    Ok(mapped.to_string())
}

fn expected_close_for(value: &str) -> bool {
    matches!(
        match value {
            "accepted" | "close" => "close",
            "refused" | "refuse" => "refuse",
            "exhausted" => "exhausted",
            "false-with-counterexample" => "false-with-counterexample",
            "capped" => "capped",
            _ => "",
        },
        "close"
    )
}

fn is_lower_hex64(text: &str) -> bool {
    text.len() == 64
        && text
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

fn is_prediction_id(text: &str) -> bool {
    let mut chars = text.chars();
    let Some(first) = chars.next() else {
        return false;
    };
    if !(first.is_ascii_alphanumeric()) {
        return false;
    }
    let mut count = 1usize;
    for ch in chars {
        count += 1;
        if count > 128 {
            return false;
        }
        if !(ch.is_ascii_alphanumeric() || matches!(ch, '.' | '_' | ':' | '-')) {
            return false;
        }
    }
    true
}

fn find_forbidden_path_re(text: &str) -> bool {
    // \.bench/s2n-bignum/[^/\s]+/proofs(?:/|$|\s)
    let mut haystack = text;
    while let Some(pos) = haystack.find(".bench/s2n-bignum/") {
        let after = &haystack[pos + ".bench/s2n-bignum/".len()..];
        let segment_len = after
            .chars()
            .take_while(|c| *c != '/' && !c.is_whitespace())
            .map(char::len_utf8)
            .sum::<usize>();
        if segment_len > 0 {
            let rest = &after[segment_len..];
            if let Some(tail) = rest.strip_prefix("/proofs") {
                if tail.is_empty()
                    || tail.starts_with('/')
                    || tail
                        .chars()
                        .next()
                        .map(char::is_whitespace)
                        .unwrap_or(false)
                {
                    return true;
                }
            }
        }
        haystack = &haystack[pos + 1..];
    }
    false
}

fn has_pem(text: &str) -> bool {
    let bytes = text.as_bytes();
    let marker = "-----BEGIN ";
    let mut i = 0usize;
    while i + marker.len() <= text.len() {
        if text.is_char_boundary(i) && text[i..].starts_with(marker) {
            let rest = &text[i + marker.len()..];
            if let Some(end) = rest.find("PRIVATE KEY-----") {
                let middle = &rest[..end];
                if middle
                    .chars()
                    .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == ' ')
                {
                    return true;
                }
            }
        }
        i += 1;
        let _ = bytes;
    }
    false
}

fn has_secret(text: &str) -> bool {
    let lower = text.to_lowercase();
    let chars: Vec<char> = lower.chars().collect();
    let keywords = [
        "api_key",
        "api-key",
        "apikey",
        "access_token",
        "access-token",
        "accesstoken",
        "password",
        "passwd",
        "secret",
    ];
    let mut i = 0usize;
    while i < chars.len() {
        if i > 0 && chars[i - 1].is_alphanumeric() {
            i += 1;
            continue;
        }
        let rest: String = chars[i..].iter().collect();
        let mut matched = None;
        for kw in keywords {
            if rest.starts_with(kw) {
                matched = Some(kw.len());
                break;
            }
        }
        if let Some(len) = matched {
            let mut j = i + len;
            while j < chars.len() && chars[j].is_whitespace() {
                j += 1;
            }
            if j < chars.len() && (chars[j] == ':' || chars[j] == '=') {
                j += 1;
                while j < chars.len() && chars[j].is_whitespace() {
                    j += 1;
                }
                if j < chars.len() && !chars[j].is_whitespace() {
                    return true;
                }
            }
        }
        i += 1;
    }
    false
}

fn public_safe_problems(value: &str, field: &str) -> Vec<String> {
    let mut problems = Vec::new();
    let mut fragment_hit = false;
    for fragment in FORBIDDEN_PATH_FRAGMENTS {
        if value.contains(fragment) {
            problems.push(format!("{field}:forbidden-proof-path-fragment"));
            fragment_hit = true;
            break;
        }
    }
    if !fragment_hit && find_forbidden_path_re(value) {
        problems.push(format!("{field}:forbidden-proof-path-fragment"));
    }
    if has_pem(value) || has_secret(value) {
        problems.push(format!("{field}:secret-material-refused"));
    }
    problems
}

fn require_nonempty_str(
    value: Option<&J>,
    field: &str,
    problems: &mut Vec<String>,
    public_safe: bool,
) {
    match value {
        Some(J::Str(text)) if !text.trim().is_empty() => {
            if public_safe {
                problems.extend(public_safe_problems(text, field));
            }
        }
        _ => problems.push(format!("{field}:must-be-nonempty-string")),
    }
}

fn validate_optional_str(value: Option<&J>, field: &str, problems: &mut Vec<String>) {
    if j_is_none(value) {
        return;
    }
    require_nonempty_str(value, field, problems, true);
}

fn validate_digest(value: Option<&J>, field: &str, problems: &mut Vec<String>) {
    match value {
        Some(J::Str(text)) if is_lower_hex64(text) => {}
        _ => problems.push(format!("{field}:must-be-lowercase-sha256-hex")),
    }
}

fn validate_identity(identity: Option<&J>, problems: &mut Vec<String>) {
    if j_is_none(identity) {
        return;
    }
    let Some(identity) = identity else {
        return;
    };
    let Some(members) = identity.as_obj() else {
        problems.push("identity:must-be-object-or-null".to_string());
        return;
    };
    for (key, _) in members {
        if !IDENTITY_FIELDS.contains(&key.as_str()) {
            problems.push(format!("identity:unexpected-field:{key}"));
        }
    }
    for pin_key in ["engine", "image", "freeze"] {
        let Some((_, pin)) = members.iter().find(|(k, _)| k == pin_key) else {
            continue;
        };
        let Some(pin_members) = pin.as_obj() else {
            problems.push(format!("identity.{pin_key}:must-be-object"));
            continue;
        };
        for (key, _) in pin_members {
            if !ARTIFACT_PIN_FIELDS.contains(&key.as_str()) {
                problems.push(format!("identity.{pin_key}:unexpected-field:{key}"));
            }
        }
        for required in ARTIFACT_PIN_FIELDS {
            if !pin_members.iter().any(|(k, _)| k == required) {
                problems.push(format!("identity.{pin_key}:missing-field:{required}"));
            }
        }
        if let Some((_, path)) = pin_members.iter().find(|(k, _)| k == "path") {
            require_nonempty_str(
                Some(path),
                &format!("identity.{pin_key}.path"),
                problems,
                true,
            );
        }
        if let Some((_, sha)) = pin_members.iter().find(|(k, _)| k == "sha256") {
            validate_digest(Some(sha), &format!("identity.{pin_key}.sha256"), problems);
        }
    }
    if let Some((_, commit)) = members.iter().find(|(k, _)| k == "commit") {
        require_nonempty_str(Some(commit), "identity.commit", problems, true);
    }
}

// ---------------------------------------------------------------------------
// Timestamps
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Timestamp {
    year: i32,
    month: u32,
    day: u32,
    hour: u32,
    minute: u32,
    second: u32,
    micro: u32,
}

fn days_in_month(year: i32, month: u32) -> u32 {
    match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 => {
            if (year % 4 == 0 && year % 100 != 0) || year % 400 == 0 {
                29
            } else {
                28
            }
        }
        _ => 0,
    }
}

pub fn parse_utc_timestamp(
    value: Option<&J>,
    field: &str,
    problems: &mut Vec<String>,
) -> Option<Timestamp> {
    let text = match value {
        Some(J::Str(text)) if !text.trim().is_empty() => text.as_str(),
        _ => {
            problems.push(format!("{field}:timestamp-not-a-string"));
            return None;
        }
    };
    let has_tz_suffix = {
        if text.ends_with('Z') {
            true
        } else if text.len() >= 6 {
            let tail = &text[text.len() - 6..];
            tail.starts_with('+') || tail.starts_with('-')
        } else {
            false
        }
    };
    if !text.contains('T') || !has_tz_suffix {
        problems.push(format!("{field}:timestamp-missing-timezone"));
        return None;
    }
    if !text.ends_with('Z') && !text.ends_with("+00:00") {
        problems.push(format!("{field}:timestamp-not-utc"));
        return None;
    }
    // ^YYYY-MM-DDTHH:MM:SS(.frac{1,6})?(Z|\+00:00)$
    let core = text
        .strip_suffix('Z')
        .or_else(|| text.strip_suffix("+00:00"));
    let Some(core) = core else {
        problems.push(format!("{field}:timestamp-malformed"));
        return None;
    };
    let Some((date, time)) = core.split_once('T') else {
        problems.push(format!("{field}:timestamp-malformed"));
        return None;
    };
    let date_parts: Vec<&str> = date.split('-').collect();
    if date_parts.len() != 3
        || date_parts[0].len() != 4
        || date_parts[1].len() != 2
        || date_parts[2].len() != 2
        || !date_parts
            .iter()
            .all(|p| p.chars().all(|c| c.is_ascii_digit()))
    {
        problems.push(format!("{field}:timestamp-malformed"));
        return None;
    }
    let (time_main, frac) = match time.split_once('.') {
        Some((main, frac)) => (main, Some(frac)),
        None => (time, None),
    };
    let time_parts: Vec<&str> = time_main.split(':').collect();
    if time_parts.len() != 3
        || time_parts.iter().any(|p| p.len() != 2)
        || !time_parts
            .iter()
            .all(|p| p.chars().all(|c| c.is_ascii_digit()))
    {
        problems.push(format!("{field}:timestamp-malformed"));
        return None;
    }
    if let Some(frac) = frac {
        if frac.is_empty() || frac.len() > 6 || !frac.chars().all(|c| c.is_ascii_digit()) {
            problems.push(format!("{field}:timestamp-malformed"));
            return None;
        }
    }
    let year: i32 = date_parts[0].parse().unwrap_or(0);
    let month: u32 = date_parts[1].parse().unwrap_or(0);
    let day: u32 = date_parts[2].parse().unwrap_or(0);
    let hour: u32 = time_parts[0].parse().unwrap_or(0);
    let minute: u32 = time_parts[1].parse().unwrap_or(0);
    let second: u32 = time_parts[2].parse().unwrap_or(0);
    let micro: u32 = match frac {
        Some(f) => {
            let padded = format!("{:0<6}", f);
            padded.parse().unwrap_or(0)
        }
        None => 0,
    };
    let valid = (1..=9999).contains(&year)
        && (1..=12).contains(&month)
        && day >= 1
        && day <= days_in_month(year, month)
        && hour <= 23
        && minute <= 59
        && second <= 59;
    if !valid {
        problems.push(format!("{field}:timestamp-invalid-calendar"));
        return None;
    }
    Some(Timestamp {
        year,
        month,
        day,
        hour,
        minute,
        second,
        micro,
    })
}

pub fn now_utc() -> String {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default();
    let secs = now.as_secs() as i64;
    let micros = now.subsec_micros();
    let days = secs.div_euclid(86400);
    let rem = secs.rem_euclid(86400);
    let hour = (rem / 3600) as u32;
    let minute = ((rem % 3600) / 60) as u32;
    let second = (rem % 60) as u32;
    // Howard Hinnant civil_from_days.
    let z = days + 719468;
    let era = if z >= 0 { z } else { z - 146096 } / 146097;
    let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    let year = (y + if m <= 2 { 1 } else { 0 }) as i32;
    format!("{year:04}-{m:02}-{d:02}T{hour:02}:{minute:02}:{second:02}.{micros:06}Z")
}

// ---------------------------------------------------------------------------
// Evidence resolution
// ---------------------------------------------------------------------------

fn py_posix_as_posix(text: &str) -> String {
    let parts: Vec<&str> = text
        .split('/')
        .filter(|part| !part.is_empty() && *part != ".")
        .collect();
    if text.starts_with('/') {
        format!("/{}", parts.join("/"))
    } else {
        parts.join("/")
    }
}

fn canonicalize_missing(path: &Path) -> PathBuf {
    if let Ok(canonical) = fs::canonicalize(path) {
        return canonical;
    }
    let mut trailing: Vec<String> = Vec::new();
    let mut current = path.to_path_buf();
    while !current.exists() {
        let Some(name) = current
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
        else {
            break;
        };
        trailing.push(name);
        let Some(parent) = current.parent() else {
            break;
        };
        current = parent.to_path_buf();
    }
    let mut base = fs::canonicalize(&current).unwrap_or(current);
    for part in trailing.iter().rev() {
        base.push(part);
    }
    let mut normalized = PathBuf::new();
    for component in base.components() {
        match component {
            Component::CurDir => {}
            Component::ParentDir => {
                normalized.pop();
            }
            other => normalized.push(other.as_os_str()),
        }
    }
    normalized
}

fn relative_to(root: &Path, path: &Path) -> Option<String> {
    let rel = path.strip_prefix(root).ok()?;
    let parts: Vec<String> = rel
        .components()
        .map(|c| c.as_os_str().to_string_lossy().into_owned())
        .collect();
    Some(parts.join("/"))
}

fn resolve_evidence(
    root: &Path,
    value: Option<&J>,
    field: &str,
    problems: &mut Vec<String>,
    require_existing: bool,
) -> (Option<String>, Option<Vec<u8>>, Option<String>) {
    let text = match value {
        Some(J::Str(text)) if !text.trim().is_empty() => text.as_str(),
        _ => {
            problems.push(format!("{field}:must-be-nonempty-string"));
            return (None, None, None);
        }
    };
    problems.extend(public_safe_problems(text, field));
    let raw_path = Path::new(text);
    if raw_path.is_absolute() {
        problems.push(format!("{field}:must-be-repository-relative"));
        return (None, None, None);
    }
    if raw_path
        .components()
        .any(|c| matches!(c, Component::ParentDir))
    {
        problems.push(format!("{field}:path-traversal-refused"));
        return (None, None, None);
    }
    let raw_posix = py_posix_as_posix(text);
    let root_resolved = fs::canonicalize(root).unwrap_or_else(|_| root.to_path_buf());
    let candidate = canonicalize_missing(&root_resolved.join(raw_posix.as_str()));
    let Some(rel) = relative_to(&root_resolved, &candidate) else {
        problems.push(format!("{field}:path-outside-repository"));
        return (None, None, None);
    };
    if rel != raw_posix {
        problems.push(format!("{field}:path-not-canonical"));
        return (None, None, None);
    }
    if !require_existing {
        return (Some(rel), None, None);
    }
    if !candidate.is_file() {
        problems.push(format!("{field}:evidence-missing-or-not-a-file"));
        return (Some(rel), None, None);
    }
    let data = match fs::read(&candidate) {
        Ok(data) => data,
        Err(error) => {
            problems.push(format!("{field}:evidence-unreadable:{error}"));
            return (Some(rel), None, None);
        }
    };
    if data.len() > MAX_BLOB_BYTES {
        problems.push(format!("{field}:evidence-exceeds-8MiB"));
        return (Some(rel), None, None);
    }
    let digest = sha256_bytes(&data);
    (Some(rel), Some(data), Some(digest))
}

// ---------------------------------------------------------------------------
// Log hashing and I/O
// ---------------------------------------------------------------------------

fn remove_key(record: &J, key: &str) -> J {
    match record.as_obj() {
        Some(members) => J::Obj(
            members
                .iter()
                .filter(|(k, _)| k != key)
                .map(|(k, v)| (k.clone(), v.clone()))
                .collect(),
        ),
        None => record.clone(),
    }
}

pub fn compute_record_sha256(record: &J) -> String {
    let body = remove_key(record, "record_sha256");
    sha256_bytes(canonical_json(&body).as_bytes())
}

pub fn finalize_record(record: J, prev_sha256: Option<&str>) -> J {
    let mut members: Vec<(String, J)> = match record {
        J::Obj(members) => members,
        other => vec![("value".to_string(), other)],
    };
    let set = |members: &mut Vec<(String, J)>, key: &str, value: J| {
        if let Some((_, existing)) = members.iter_mut().find(|(k, _)| k == key) {
            *existing = value;
        } else {
            members.push((key.to_string(), value));
        }
    };
    set(
        &mut members,
        "prev_sha256",
        prev_sha256.map(J::str).unwrap_or(J::Null),
    );
    let mut out = J::Obj(members);
    let digest = compute_record_sha256(&out);
    if let J::Obj(members) = &mut out {
        members.push(("record_sha256".to_string(), J::Str(digest)));
    }
    out
}

pub fn new_log_document() -> J {
    J::obj(vec![
        ("schema", J::str(SCHEMA)),
        ("task", J::str(TASK)),
        ("append_only", J::Bool(true)),
        ("record_count", J::int(0)),
        ("head_sha256", J::Null),
        ("records", J::Arr(Vec::new())),
    ])
}

pub fn load_log_document(path: &Path, allow_missing: bool) -> Result<J, EpError> {
    if !path.is_file() {
        if allow_missing {
            return Ok(new_log_document());
        }
        return Err(EpError::refused(format!("log-missing: {}", path.display())));
    }
    let size = match fs::metadata(path) {
        Ok(meta) => meta.len(),
        Err(error) => {
            return Err(EpError::refused(format!(
                "log-unreadable: {}: {error}",
                path.display()
            )))
        }
    };
    if size as usize > MAX_BLOB_BYTES {
        return Err(EpError::refused(format!("log-exceeds-8MiB: {size}")));
    }
    let text = match fs::read_to_string(path) {
        Ok(text) => text,
        Err(error) => {
            return Err(EpError::refused(format!(
                "log-unreadable-json: {}: {error}",
                path.display()
            )))
        }
    };
    let doc = match parse_relaxed(&text) {
        Ok(doc) => doc,
        Err(error) => {
            return Err(EpError::refused(format!(
                "log-unreadable-json: {}: {}",
                path.display(),
                json_error_message(&error)
            )))
        }
    };
    if doc.as_obj().is_none() {
        return Err(EpError::refused("log-root-must-be-object"));
    }
    Ok(doc)
}

fn write_text_atomic(path: &Path, text: &str) -> Result<(), EpError> {
    let data = text.as_bytes();
    if data.len() > MAX_BLOB_BYTES {
        return Err(EpError::refused(format!(
            "output-exceeds-8MiB: {}: {}",
            path.display(),
            data.len()
        )));
    }
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent).map_err(|e| EpError::io(e.to_string()))?;
        }
    }
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| "log".to_string());
    let tmp = path.with_file_name(format!(".{name}.{}.tmp", std::process::id()));
    fs::write(&tmp, data).map_err(|e| EpError::io(e.to_string()))?;
    match fs::rename(&tmp, path) {
        Ok(()) => Ok(()),
        Err(error) => {
            let _ = fs::remove_file(&tmp);
            Err(EpError::io(error.to_string()))
        }
    }
}

pub fn write_log_document(path: &Path, doc: &J) -> Result<(), EpError> {
    write_text_atomic(path, &pretty_json(doc))
}

// ---------------------------------------------------------------------------
// Validation
// ---------------------------------------------------------------------------

fn j_num_eq(a: &J, b: &J) -> bool {
    match (a.as_f64(), b.as_f64()) {
        (Some(x), Some(y)) => {
            if matches!(a, J::Bool(_)) || matches!(b, J::Bool(_)) {
                false
            } else {
                x == y
            }
        }
        _ => a == b && !matches!(a, J::Bool(_)),
    }
}

fn j_val_eq(a: Option<&J>, b: Option<&J>) -> bool {
    match (j_is_none(a), j_is_none(b)) {
        (true, true) => true,
        (true, false) | (false, true) => false,
        _ => match (a, b) {
            (Some(J::Str(x)), Some(J::Str(y))) => x == y,
            _ => match (a, b) {
                (Some(x), Some(y)) => j_num_eq(x, y),
                _ => false,
            },
        },
    }
}

pub fn validate_log_document(doc: &J, root: &Path, check_evidence: bool) -> Vec<String> {
    let mut problems: Vec<String> = Vec::new();
    let Some(doc_members) = doc.as_obj() else {
        return vec!["log-root-must-be-object".to_string()];
    };
    for (key, _) in doc_members {
        if !LOG_FIELDS.contains(&key.as_str()) {
            problems.push(format!("log:unexpected-field:{key}"));
        }
    }
    for key in LOG_FIELDS {
        if !doc_members.iter().any(|(k, _)| k == key) {
            problems.push(format!("log:missing-field:{key}"));
        }
    }
    if !matches!(doc.get("schema"), Some(J::Str(s)) if s == SCHEMA) {
        problems.push(format!(
            "log:schema-mismatch:{}",
            py_repr_opt(doc.get("schema"))
        ));
    }
    if !matches!(doc.get("task"), Some(J::Str(s)) if s == TASK) {
        problems.push(format!(
            "log:task-mismatch:{}",
            py_repr_opt(doc.get("task"))
        ));
    }
    if !matches!(doc.get("append_only"), Some(J::Bool(true))) {
        problems.push("log:append_only-must-be-true".to_string());
    }
    let records: Vec<J> = match doc.get("records") {
        Some(J::Arr(items)) => items.clone(),
        _ => {
            problems.push("log:records-must-be-list".to_string());
            return problems;
        }
    };
    let record_count = doc.get("record_count");
    let count_matches = match record_count {
        Some(J::Bool(_)) => false,
        Some(J::Int(n)) => *n == records.len() as i64,
        Some(J::UInt(n)) => *n == records.len() as u64,
        Some(J::Float(f)) => *f == records.len() as f64,
        _ => false,
    };
    if !count_matches {
        problems.push(format!(
            "log:record_count-mismatch:recorded={}:actual={}",
            py_repr_opt(record_count),
            records.len()
        ));
    }
    let head = doc.get("head_sha256");
    let expected_head: Option<J> = if let Some(last) = records.last() {
        if last.as_obj().is_some() {
            last.get("record_sha256").cloned()
        } else {
            None
        }
    } else {
        None
    };
    if !j_val_eq(head, expected_head.as_ref()) {
        problems.push(format!(
            "log:head_sha256-mismatch:recorded={}:actual={}",
            py_repr_opt(head),
            py_repr_opt(expected_head.as_ref())
        ));
    }

    let mut prediction_positions: HashMap<String, usize> = HashMap::new();
    for (index, record) in records.iter().enumerate() {
        if record.as_obj().is_some() && record.get("kind").and_then(J::as_str) == Some("prediction")
        {
            if let Some(pid) = record.get("prediction_id").and_then(J::as_str) {
                prediction_positions.entry(pid.to_string()).or_insert(index);
            }
        }
    }

    let mut predictions: HashMap<String, J> = HashMap::new();
    let mut prediction_times: HashMap<String, Timestamp> = HashMap::new();
    let mut outcome_ids: HashSet<String> = HashSet::new();
    let mut prev_hash: Option<String> = None;

    for (index, record) in records.iter().enumerate() {
        let where_ = format!("record[{index}]");
        let Some(rec_members) = record.as_obj() else {
            problems.push(format!("{where_}:must-be-object"));
            prev_hash = None;
            continue;
        };
        let kind = record.get("kind");
        let kind_str = kind.and_then(J::as_str);
        if kind_str != Some("prediction") && kind_str != Some("outcome") {
            problems.push(format!("{where_}:unknown-kind:{}", py_repr_opt(kind)));
            prev_hash = match record.get("record_sha256") {
                Some(J::Str(s)) => Some(s.clone()),
                _ => None,
            };
            continue;
        }
        let expected_fields: &[&str] = if kind_str == Some("prediction") {
            PREDICTION_FIELDS
        } else {
            OUTCOME_FIELDS
        };
        for (key, _) in rec_members {
            if !expected_fields.contains(&key.as_str()) {
                problems.push(format!("{where_}:unexpected-field:{key}"));
            }
        }
        for key in expected_fields {
            if !rec_members.iter().any(|(k, _)| k == key) {
                problems.push(format!("{where_}:missing-field:{key}"));
            }
        }
        // Chain integrity.
        if index == 0 {
            if !j_is_none(record.get("prev_sha256")) {
                problems.push(format!(
                    "{where_}:prev_sha256-must-be-null-for-first-record"
                ));
            }
        } else {
            let recorded_prev = record.get("prev_sha256");
            let matches = match &prev_hash {
                None => j_is_none(recorded_prev),
                Some(expected) => matches!(recorded_prev, Some(J::Str(s)) if s == expected),
            };
            if !matches {
                problems.push(format!(
                    "{where_}:prev_sha256-mismatch:recorded={}:expected={}",
                    py_repr_opt(recorded_prev),
                    match &prev_hash {
                        None => "None".to_string(),
                        Some(text) => gov_util::py_repr(text),
                    }
                ));
            }
        }
        let stored_hash = record.get("record_sha256");
        match stored_hash {
            Some(J::Str(text)) if is_lower_hex64(text) => {
                let actual = compute_record_sha256(record);
                if text != &actual {
                    problems.push(format!(
                        "{where_}:record_sha256-mismatch:recorded={text}:actual={actual}"
                    ));
                }
            }
            _ => problems.push(format!("{where_}:record_sha256-malformed")),
        }
        prev_hash = match stored_hash {
            Some(J::Str(text)) => Some(text.clone()),
            _ => None,
        };

        if kind_str == Some("prediction") {
            let prefix = format!("{where_}.prediction");
            let pid = record.get("prediction_id");
            let pid_key = match pid {
                Some(J::Str(text)) if is_prediction_id(text) => {
                    let key = text.clone();
                    if predictions.contains_key(&key) {
                        problems.push(format!("{prefix}:duplicate-prediction-id:{key}"));
                    }
                    Some(key)
                }
                _ => {
                    problems.push(format!("{prefix}.prediction_id:malformed"));
                    None
                }
            };
            require_nonempty_str(
                record.get("target"),
                &format!("{prefix}.target"),
                &mut problems,
                true,
            );
            require_nonempty_str(
                record.get("scope"),
                &format!("{prefix}.scope"),
                &mut problems,
                true,
            );
            let created = parse_utc_timestamp(
                record.get("created_utc"),
                &format!("{prefix}.created_utc"),
                &mut problems,
            );
            let mode = record.get("mode");
            let mode_str = mode.and_then(J::as_str);
            if !matches!(mode_str, Some("prospective") | Some("retrospective")) {
                problems.push(format!("{prefix}.mode:invalid:{}", py_repr_opt(mode)));
            }
            let backfill_source = record.get("backfill_source");
            if mode_str == Some("prospective") {
                if !j_is_none(backfill_source) {
                    problems.push(format!("{prefix}.backfill_source:prospective-must-be-null"));
                }
            } else if mode_str == Some("retrospective") {
                match backfill_source {
                    Some(J::Str(text)) if !text.trim().is_empty() => {
                        problems.extend(public_safe_problems(
                            text,
                            &format!("{prefix}.backfill_source"),
                        ));
                    }
                    _ => problems.push(format!(
                        "{prefix}.backfill_source:retrospective-requires-nonempty-source"
                    )),
                }
            }
            let expected_outcome = record.get("expected_outcome");
            let expected_class = match expected_outcome {
                Some(J::Str(text)) if OUTCOME_CLASSES.contains(&text.as_str()) => {
                    Some(normalize_outcome(expected_outcome).unwrap_or_default())
                }
                _ => {
                    problems.push(format!(
                        "{prefix}.expected_outcome:invalid:{}",
                        py_repr_opt(expected_outcome)
                    ));
                    None
                }
            };
            let expected_close = record.get("expected_close");
            match expected_close {
                Some(J::Bool(value)) => {
                    if let Some(class) = &expected_class {
                        let want = class == "close";
                        if *value != want {
                            problems.push(format!(
                                "{prefix}.expected_close:inconsistent-with-expected_outcome:recorded={}:expected={}",
                                if *value { "True" } else { "False" },
                                if want { "True" } else { "False" }
                            ));
                        }
                    }
                }
                _ => problems.push(format!("{prefix}.expected_close:must-be-boolean")),
            }
            validate_optional_str(
                record.get("expected_failing_step"),
                &format!("{prefix}.expected_failing_step"),
                &mut problems,
            );
            validate_optional_str(
                record.get("expected_goal"),
                &format!("{prefix}.expected_goal"),
                &mut problems,
            );
            if matches!(expected_close, Some(J::Bool(true)))
                && !j_is_none(record.get("expected_failing_step"))
            {
                problems.push(format!(
                    "{prefix}.expected_failing_step:must-be-null-for-expected-close"
                ));
            }
            let probability = record.get("probability");
            if !j_is_none(probability) {
                let prob = probability.unwrap();
                if matches!(prob, J::Bool(_)) {
                    problems.push(format!("{prefix}.probability:must-be-number-or-null"));
                } else if let Some(value) = prob.as_f64() {
                    if !value.is_finite() || !(0.0..=1.0).contains(&value) {
                        problems.push(format!(
                            "{prefix}.probability:out-of-range:{}",
                            prob.py_repr()
                        ));
                    }
                } else {
                    problems.push(format!("{prefix}.probability:must-be-number-or-null"));
                }
            }
            require_nonempty_str(
                record.get("rationale"),
                &format!("{prefix}.rationale"),
                &mut problems,
                true,
            );
            require_nonempty_str(
                record.get("author"),
                &format!("{prefix}.author"),
                &mut problems,
                true,
            );
            require_nonempty_str(
                record.get("model"),
                &format!("{prefix}.model"),
                &mut problems,
                true,
            );
            validate_identity(record.get("identity"), &mut problems);
            if let Some(key) = pid_key {
                predictions.insert(key.clone(), record.clone());
                if let Some(created) = created {
                    prediction_times.insert(key, created);
                }
            }
        } else {
            let prefix = format!("{where_}.outcome");
            let pid = record.get("prediction_id");
            let pid_key = match pid {
                Some(J::Str(text)) if is_prediction_id(text) => {
                    let key = text.clone();
                    if !predictions.contains_key(&key) {
                        if let Some(pos) = prediction_positions.get(&key) {
                            if *pos > index {
                                problems.push(format!("{prefix}:outcome-before-prediction:{key}"));
                            } else {
                                problems.push(format!("{prefix}:unknown-prediction-id:{key}"));
                            }
                        } else {
                            problems.push(format!("{prefix}:unknown-prediction-id:{key}"));
                        }
                    } else if outcome_ids.contains(&key) {
                        problems.push(format!("{prefix}:duplicate-outcome-for-prediction:{key}"));
                    }
                    outcome_ids.insert(key.clone());
                    Some(key)
                }
                _ => {
                    problems.push(format!("{prefix}.prediction_id:malformed"));
                    None
                }
            };
            let observed = parse_utc_timestamp(
                record.get("observed_utc"),
                &format!("{prefix}.observed_utc"),
                &mut problems,
            );
            let actual_outcome = record.get("actual_outcome");
            if !matches!(actual_outcome, Some(J::Str(text)) if OUTCOME_CLASSES.contains(&text.as_str()))
            {
                problems.push(format!(
                    "{prefix}.actual_outcome:invalid:{}",
                    py_repr_opt(actual_outcome)
                ));
            }
            validate_optional_str(
                record.get("actual_failing_step"),
                &format!("{prefix}.actual_failing_step"),
                &mut problems,
            );
            validate_optional_str(
                record.get("actual_goal"),
                &format!("{prefix}.actual_goal"),
                &mut problems,
            );
            if !j_is_none(record.get("notes")) {
                match record.get("notes") {
                    Some(J::Str(text)) => {
                        problems.extend(public_safe_problems(text, &format!("{prefix}.notes")))
                    }
                    _ => problems.push(format!("{prefix}.notes:must-be-string-or-null")),
                }
            }
            let evidence = record.get("evidence");
            match evidence.and_then(J::as_obj) {
                Some(ev_members) => {
                    for (key, _) in ev_members {
                        if !EVIDENCE_FIELDS.contains(&key.as_str()) {
                            problems.push(format!("{prefix}.evidence:unexpected-field:{key}"));
                        }
                    }
                    for key in EVIDENCE_FIELDS {
                        if !ev_members.iter().any(|(k, _)| k == key) {
                            problems.push(format!("{prefix}.evidence:missing-field:{key}"));
                        }
                    }
                    let ev_path = evidence.and_then(|e| e.get("path"));
                    let ev_sha = evidence.and_then(|e| e.get("sha256"));
                    let ev_bytes = evidence.and_then(|e| e.get("bytes"));
                    let mut ev_bytes_int: Option<i64> = None;
                    match ev_bytes {
                        Some(J::Int(n)) if *n >= 0 => ev_bytes_int = Some(*n),
                        Some(J::UInt(n)) => ev_bytes_int = i64::try_from(*n).ok(),
                        _ => {
                            problems.push(format!(
                                "{prefix}.evidence.bytes:must-be-nonnegative-integer"
                            ));
                        }
                    }
                    validate_digest(ev_sha, &format!("{prefix}.evidence.sha256"), &mut problems);
                    let mut ev_problems = Vec::new();
                    let (_rel, data, actual_sha) = resolve_evidence(
                        root,
                        ev_path,
                        &format!("{prefix}.evidence.path"),
                        &mut ev_problems,
                        check_evidence,
                    );
                    problems.extend(ev_problems);
                    if check_evidence {
                        if let (Some(data), Some(actual_sha)) = (data, actual_sha) {
                            if let Some(recorded) = ev_bytes_int {
                                if recorded != data.len() as i64 {
                                    problems.push(format!(
                                        "{prefix}.evidence.bytes-mismatch:recorded={recorded}:actual={}",
                                        data.len()
                                    ));
                                }
                            }
                            if let Some(J::Str(recorded)) = ev_sha {
                                if recorded != &actual_sha {
                                    problems.push(format!(
                                        "{prefix}.evidence.sha256-mismatch:recorded={recorded}:actual={actual_sha}"
                                    ));
                                }
                            }
                        }
                    }
                }
                _ => problems.push(format!("{prefix}.evidence:must-be-object")),
            }
            if let (Some(key), Some(observed)) = (&pid_key, observed) {
                if predictions.contains_key(key)
                    && predictions
                        .get(key)
                        .and_then(|p| p.get("mode"))
                        .and_then(J::as_str)
                        == Some("prospective")
                {
                    if let Some(created) = prediction_times.get(key) {
                        if observed <= *created {
                            let created_raw = predictions
                                .get(key)
                                .and_then(|p| p.get("created_utc"))
                                .map(J::py_str)
                                .unwrap_or_else(|| "None".to_string());
                            let observed_raw = py_str_opt(record.get("observed_utc"));
                            problems.push(format!(
                                "{prefix}:prospective-outcome-not-after-prediction:{key}:created={created_raw}:observed={observed_raw}"
                            ));
                        }
                    }
                }
            }
        }
    }
    problems
}

pub fn validate_log_file(path: &Path, root: &Path, check_evidence: bool) -> Result<J, EpError> {
    let doc = load_log_document(path, false)?;
    let problems = validate_log_document(&doc, root, check_evidence);
    if !problems.is_empty() {
        return Err(EpError::refused(problems.join("; ")));
    }
    Ok(doc)
}

// ---------------------------------------------------------------------------
// Append helpers
// ---------------------------------------------------------------------------

pub struct PredictionInput {
    pub prediction_id: String,
    pub target: String,
    pub scope: String,
    pub created_utc: String,
    pub expected_outcome: String,
    pub rationale: String,
    pub author: String,
    pub model: String,
    pub mode: String,
    pub backfill_source: Option<String>,
    pub expected_failing_step: Option<String>,
    pub expected_goal: Option<String>,
    pub probability: Option<f64>,
    pub identity: Option<J>,
}

pub fn build_prediction_record(input: &PredictionInput) -> Result<J, EpError> {
    if !OUTCOME_CLASSES.contains(&input.expected_outcome.as_str()) {
        return Err(EpError::refused(format!(
            "invalid-expected-outcome: {}",
            gov_util::py_repr(&input.expected_outcome)
        )));
    }
    if let Some(probability) = input.probability {
        if !probability.is_finite() || !(0.0..=1.0).contains(&probability) {
            let rendered = if probability.is_nan() {
                "nan".to_string()
            } else if probability == f64::INFINITY {
                "inf".to_string()
            } else if probability == f64::NEG_INFINITY {
                "-inf".to_string()
            } else {
                crate::tools::measurement_util::py_float_repr(probability)
            };
            return Err(EpError::refused(format!(
                "probability-invalid: out of range [0,1]: {rendered}"
            )));
        }
    }
    let opt_str = |value: &Option<String>| value.clone().map(J::Str).unwrap_or(J::Null);
    Ok(J::obj(vec![
        ("kind", J::str("prediction")),
        ("prediction_id", J::str(input.prediction_id.clone())),
        ("target", J::str(input.target.clone())),
        ("scope", J::str(input.scope.clone())),
        ("created_utc", J::str(input.created_utc.clone())),
        ("mode", J::str(input.mode.clone())),
        ("backfill_source", opt_str(&input.backfill_source)),
        ("expected_outcome", J::str(input.expected_outcome.clone())),
        (
            "expected_close",
            J::Bool(expected_close_for(&input.expected_outcome)),
        ),
        (
            "expected_failing_step",
            opt_str(&input.expected_failing_step),
        ),
        ("expected_goal", opt_str(&input.expected_goal)),
        (
            "probability",
            input.probability.map(J::Float).unwrap_or(J::Null),
        ),
        ("rationale", J::str(input.rationale.clone())),
        ("author", J::str(input.author.clone())),
        ("model", J::str(input.model.clone())),
        ("identity", input.identity.clone().unwrap_or(J::Null)),
    ]))
}

fn append_record(
    path: &Path,
    root: &Path,
    body: J,
    allow_missing: bool,
) -> Result<(J, J), EpError> {
    let mut doc = load_log_document(path, allow_missing)?;
    let problems = validate_log_document(&doc, root, true);
    if !problems.is_empty() {
        return Err(EpError::refused(format!(
            "existing-log-invalid: {}",
            problems.join("; ")
        )));
    }
    let prev = doc
        .get("head_sha256")
        .and_then(J::as_str)
        .map(|s| s.to_string());
    let record = finalize_record(body, prev.as_deref());
    let digest = record
        .get("record_sha256")
        .and_then(J::as_str)
        .unwrap_or("")
        .to_string();
    {
        let records = doc
            .get_mut("records")
            .and_then(J::as_arr_mut)
            .ok_or_else(|| EpError::refused("log:records-must-be-list"))?;
        records.push(record.clone());
        let count = records.len() as i64;
        let _ = count;
    }
    let count = doc
        .get("records")
        .and_then(J::as_arr)
        .map(|a| a.len() as i64)
        .unwrap_or(0);
    if let Some(members) = doc.as_obj_mut() {
        for (key, value) in members.iter_mut() {
            if key == "record_count" {
                *value = J::int(count);
            } else if key == "head_sha256" {
                *value = J::Str(digest.clone());
            }
        }
    }
    let problems = validate_log_document(&doc, root, true);
    if !problems.is_empty() {
        return Err(EpError::refused(problems.join("; ")));
    }
    write_log_document(path, &doc)?;
    Ok((record, doc))
}

pub fn append_prediction(
    log_path: &Path,
    input: &PredictionInput,
    root: &Path,
) -> Result<(J, J), EpError> {
    let body = build_prediction_record(input)?;
    append_record(log_path, root, body, true)
}

pub struct OutcomeInput {
    pub prediction_id: String,
    pub observed_utc: String,
    pub actual_outcome: String,
    pub evidence: String,
    pub actual_failing_step: Option<String>,
    pub actual_goal: Option<String>,
    pub notes: Option<String>,
    pub evidence_sha256: Option<String>,
}

pub fn append_outcome(
    log_path: &Path,
    input: &OutcomeInput,
    root: &Path,
) -> Result<(J, J), EpError> {
    if !OUTCOME_CLASSES.contains(&input.actual_outcome.as_str()) {
        return Err(EpError::refused(format!(
            "invalid-actual-outcome: {}",
            gov_util::py_repr(&input.actual_outcome)
        )));
    }
    let doc = load_log_document(log_path, false)?;
    let problems = validate_log_document(&doc, root, true);
    if !problems.is_empty() {
        return Err(EpError::refused(format!(
            "existing-log-invalid: {}",
            problems.join("; ")
        )));
    }
    let mut ev_problems = Vec::new();
    let (rel, data, actual_sha) = resolve_evidence(
        root,
        Some(&J::Str(input.evidence.clone())),
        "evidence",
        &mut ev_problems,
        true,
    );
    if !ev_problems.is_empty() || rel.is_none() || data.is_none() || actual_sha.is_none() {
        let message = if ev_problems.is_empty() {
            "evidence-unresolved".to_string()
        } else {
            ev_problems.join("; ")
        };
        return Err(EpError::refused(message));
    }
    let actual_sha = actual_sha.unwrap();
    if let Some(claimed) = &input.evidence_sha256 {
        if !is_lower_hex64(claimed) {
            return Err(EpError::refused("evidence-sha256-malformed"));
        }
        if claimed != &actual_sha {
            return Err(EpError::refused(format!(
                "evidence-sha256-mismatch:claimed={claimed}:actual={actual_sha}"
            )));
        }
    }
    let data = data.unwrap();
    let rel = rel.unwrap();
    let body = J::obj(vec![
        ("kind", J::str("outcome")),
        ("prediction_id", J::str(input.prediction_id.clone())),
        ("observed_utc", J::str(input.observed_utc.clone())),
        ("actual_outcome", J::str(input.actual_outcome.clone())),
        (
            "actual_failing_step",
            input
                .actual_failing_step
                .clone()
                .map(J::Str)
                .unwrap_or(J::Null),
        ),
        (
            "actual_goal",
            input.actual_goal.clone().map(J::Str).unwrap_or(J::Null),
        ),
        (
            "evidence",
            J::obj(vec![
                ("path", J::str(rel)),
                ("sha256", J::str(actual_sha)),
                ("bytes", J::int(data.len() as i64)),
            ]),
        ),
        ("notes", input.notes.clone().map(J::Str).unwrap_or(J::Null)),
    ]);
    append_record(log_path, root, body, false)
}

// ---------------------------------------------------------------------------
// Scoring and report
// ---------------------------------------------------------------------------

fn pvalue_to_j(value: &PValue) -> J {
    match value {
        PValue::Null => J::Null,
        PValue::Bool(b) => J::Bool(*b),
        PValue::Int(n) => J::Int(*n),
        PValue::UInt(n) => J::uint(*n),
        PValue::Float(f) => J::Float(*f),
        PValue::Str(s) => J::Str(s.clone()),
        PValue::Arr(items) => J::Arr(items.iter().map(pvalue_to_j).collect()),
        PValue::Obj(members) => J::Obj(
            members
                .iter()
                .map(|(k, v)| (k.clone(), pvalue_to_j(v)))
                .collect(),
        ),
    }
}

fn wilson_entry(k: i64, n: i64) -> J {
    match rate_stats::wilson_interval(k, n, 0.95) {
        Ok(value) => pvalue_to_j(&value),
        Err(_) => J::Null,
    }
}

fn round_opt(value: Option<f64>) -> J {
    match value {
        Some(v) => J::Float(py_round(v, 9)),
        None => J::Null,
    }
}

#[derive(Debug, Clone)]
struct ReportRow {
    prediction_id: String,
    target: String,
    scope: String,
    mode: String,
    created_utc: String,
    expected_outcome: String,
    expected_class: String,
    expected_close: bool,
    expected_failing_step: Option<String>,
    expected_goal: Option<String>,
    probability: Option<f64>,
    probability_j: J,
    rationale: String,
    author: String,
    model: String,
    scored: bool,
    observed_utc: Option<String>,
    actual_outcome: Option<String>,
    actual_class: Option<String>,
    actual_failing_step: Option<String>,
    actual_goal: Option<String>,
    evidence_path: Option<String>,
    evidence_sha256: Option<String>,
    outcome_match: Option<bool>,
    failing_step_match: Option<bool>,
    goal_match: Option<bool>,
}

impl ReportRow {
    fn to_json(&self) -> J {
        let opt_str = |v: &Option<String>| v.clone().map(J::Str).unwrap_or(J::Null);
        let opt_bool = |v: Option<bool>| v.map(J::Bool).unwrap_or(J::Null);
        J::obj(vec![
            ("prediction_id", J::str(self.prediction_id.clone())),
            ("target", J::str(self.target.clone())),
            ("scope", J::str(self.scope.clone())),
            ("mode", J::str(self.mode.clone())),
            ("created_utc", J::str(self.created_utc.clone())),
            ("expected_outcome", J::str(self.expected_outcome.clone())),
            ("expected_class", J::str(self.expected_class.clone())),
            ("expected_close", J::Bool(self.expected_close)),
            (
                "expected_failing_step",
                opt_str(&self.expected_failing_step),
            ),
            ("expected_goal", opt_str(&self.expected_goal)),
            ("probability", self.probability_j.clone()),
            ("rationale", J::str(self.rationale.clone())),
            ("author", J::str(self.author.clone())),
            ("model", J::str(self.model.clone())),
            ("scored", J::Bool(self.scored)),
            ("observed_utc", opt_str(&self.observed_utc)),
            ("actual_outcome", opt_str(&self.actual_outcome)),
            ("actual_class", opt_str(&self.actual_class)),
            ("actual_failing_step", opt_str(&self.actual_failing_step)),
            ("actual_goal", opt_str(&self.actual_goal)),
            ("evidence_path", opt_str(&self.evidence_path)),
            ("evidence_sha256", opt_str(&self.evidence_sha256)),
            ("outcome_match", opt_bool(self.outcome_match)),
            ("failing_step_match", opt_bool(self.failing_step_match)),
            ("goal_match", opt_bool(self.goal_match)),
        ])
    }
}

fn probability_metrics(rows: &[&ReportRow]) -> J {
    let rows_list: Vec<&&ReportRow> = rows
        .iter()
        .filter(|row| row.probability.is_some())
        .collect();
    let n = rows_list.len();
    let definition = "probability is the forecast probability that the actual outcome class equals the predicted expected_outcome class (aliases normalised: accepted->close, refused->refuse)";
    let mut base = vec![
        ("definition".to_string(), J::str(definition)),
        ("n".to_string(), J::int(n as i64)),
        ("log_loss_epsilon".to_string(), J::Float(LOG_LOSS_EPSILON)),
        (
            "reliability_bins_definition".to_string(),
            J::Arr(
                (0..RELIABILITY_BINS)
                    .map(|idx| {
                        J::obj(vec![
                            ("low", J::Float(idx as f64 / RELIABILITY_BINS as f64)),
                            ("high", J::Float((idx + 1) as f64 / RELIABILITY_BINS as f64)),
                            ("upper_inclusive", J::Bool(idx == RELIABILITY_BINS - 1)),
                        ])
                    })
                    .collect(),
            ),
        ),
    ];
    if n == 0 {
        base.extend([
            ("defined".to_string(), J::Bool(false)),
            ("reason".to_string(), J::str("no_probabilistic_predictions")),
            ("count_correct".to_string(), J::int(0)),
            ("mean_probability".to_string(), J::Null),
            ("observed_frequency".to_string(), J::Null),
            ("brier".to_string(), J::Null),
            ("log_loss".to_string(), J::Null),
            ("reliability_bins".to_string(), J::Arr(Vec::new())),
        ]);
        return J::Obj(base);
    }
    let pairs: Vec<(f64, i64)> = rows_list
        .iter()
        .map(|row| {
            (
                row.probability.unwrap_or(0.0),
                if row.outcome_match.unwrap_or(false) {
                    1
                } else {
                    0
                },
            )
        })
        .collect();
    let count_correct: i64 = pairs.iter().map(|(_, y)| *y).sum();
    let mean_probability = pairs.iter().map(|(p, _)| *p).sum::<f64>() / n as f64;
    let brier = pairs
        .iter()
        .map(|(p, y)| {
            let diff = *p - *y as f64;
            diff * diff
        })
        .sum::<f64>()
        / n as f64;
    let eps = LOG_LOSS_EPSILON;
    let log_loss = -pairs
        .iter()
        .map(|(p, y)| {
            let pc = (1.0 - eps).min(eps.max(*p));
            let pnc = (1.0 - eps).min(eps.max(1.0 - *p));
            *y as f64 * pc.ln() + (1 - *y) as f64 * pnc.ln()
        })
        .sum::<f64>()
        / n as f64;
    let mut bins = Vec::new();
    for idx in 0..RELIABILITY_BINS {
        let low = idx as f64 / RELIABILITY_BINS as f64;
        let high = (idx + 1) as f64 / RELIABILITY_BINS as f64;
        let members: Vec<(f64, i64)> = pairs
            .iter()
            .copied()
            .filter(|(p, _)| {
                if idx == RELIABILITY_BINS - 1 {
                    low <= *p && *p <= high
                } else {
                    low <= *p && *p < high
                }
            })
            .collect();
        let count = members.len();
        let mean_p = if count > 0 {
            Some(members.iter().map(|(p, _)| *p).sum::<f64>() / count as f64)
        } else {
            None
        };
        let acc = if count > 0 {
            Some(members.iter().map(|(_, y)| *y as f64).sum::<f64>() / count as f64)
        } else {
            None
        };
        let gap = match (acc, mean_p) {
            (Some(a), Some(m)) => Some(a - m),
            _ => None,
        };
        bins.push(J::obj(vec![
            ("low", J::Float(low)),
            ("high", J::Float(high)),
            ("upper_inclusive", J::Bool(idx == RELIABILITY_BINS - 1)),
            ("count", J::int(count as i64)),
            ("mean_probability", round_opt(mean_p)),
            ("empirical_accuracy", round_opt(acc)),
            ("calibration_gap", round_opt(gap)),
        ]));
    }
    base.extend([
        ("defined".to_string(), J::Bool(true)),
        ("reason".to_string(), J::Null),
        ("count_correct".to_string(), J::int(count_correct)),
        (
            "mean_probability".to_string(),
            round_opt(Some(mean_probability)),
        ),
        (
            "observed_frequency".to_string(),
            round_opt(Some(count_correct as f64 / n as f64)),
        ),
        ("brier".to_string(), round_opt(Some(brier))),
        ("log_loss".to_string(), round_opt(Some(log_loss))),
        ("reliability_bins".to_string(), J::Arr(bins)),
    ]);
    J::Obj(base)
}

fn summary(rows: &[&ReportRow]) -> J {
    let n = rows.len() as i64;
    let outcome_k = rows
        .iter()
        .filter(|row| row.outcome_match == Some(true))
        .count() as i64;
    let close_refuse: Vec<&&ReportRow> = rows
        .iter()
        .filter(|row| row.expected_class == "close" || row.expected_class == "refuse")
        .collect();
    let close_refuse_k = close_refuse
        .iter()
        .filter(|row| row.actual_class.as_deref() == Some(row.expected_class.as_str()))
        .count() as i64;
    let step_rows: Vec<&&ReportRow> = rows
        .iter()
        .filter(|row| row.expected_failing_step.is_some())
        .collect();
    let step_k = step_rows
        .iter()
        .filter(|row| row.actual_failing_step == row.expected_failing_step)
        .count() as i64;
    let goal_rows: Vec<&&ReportRow> = rows
        .iter()
        .filter(|row| row.expected_goal.is_some())
        .collect();
    let goal_k = goal_rows
        .iter()
        .filter(|row| row.actual_goal == row.expected_goal)
        .count() as i64;
    let mut conf = vec![
        (
            "expected_close".to_string(),
            vec![
                ("actual_close", 0i64),
                ("actual_refuse", 0i64),
                ("actual_other", 0i64),
            ],
        ),
        (
            "expected_refuse".to_string(),
            vec![
                ("actual_close", 0i64),
                ("actual_refuse", 0i64),
                ("actual_other", 0i64),
            ],
        ),
    ];
    for row in &close_refuse {
        let exp_key = if row.expected_class == "close" {
            "expected_close"
        } else {
            "expected_refuse"
        };
        let actual_key = match row.actual_class.as_deref() {
            Some("close") => "actual_close",
            Some("refuse") => "actual_refuse",
            _ => "actual_other",
        };
        for (key, counts) in conf.iter_mut() {
            if key == exp_key {
                for (name, count) in counts.iter_mut() {
                    if *name == actual_key {
                        *count += 1;
                    }
                }
            }
        }
    }
    let confusion = J::Obj(
        conf.into_iter()
            .map(|(k, counts)| {
                (
                    k,
                    J::Obj(
                        counts
                            .into_iter()
                            .map(|(n, c)| (n.to_string(), J::int(c)))
                            .collect(),
                    ),
                )
            })
            .collect(),
    );
    let all_rows: Vec<&ReportRow> = rows.to_vec();
    J::obj(vec![
        ("n", J::int(n)),
        (
            "outcome_accuracy",
            J::obj(vec![
                (
                    "description",
                    J::str("normalised expected_outcome class equals actual_outcome class"),
                ),
                ("k", J::int(outcome_k)),
                ("n", J::int(n)),
                ("wilson", wilson_entry(outcome_k, n)),
            ]),
        ),
        (
            "close_refusal_accuracy",
            J::obj(vec![
                (
                    "description",
                    J::str("denominator is scored predictions whose expected class is close or refuse; a non-close/refuse actual outcome counts as incorrect"),
                ),
                ("k", J::int(close_refuse_k)),
                ("n", J::int(close_refuse.len() as i64)),
                (
                    "wilson",
                    wilson_entry(close_refuse_k, close_refuse.len() as i64),
                ),
                ("confusion", confusion),
            ]),
        ),
        (
            "exact_failing_step_match_rate",
            J::obj(vec![
                (
                    "description",
                    J::str("denominator is scored predictions with a non-null expected_failing_step; match requires exact string equality with actual_failing_step"),
                ),
                ("k", J::int(step_k)),
                ("n", J::int(step_rows.len() as i64)),
                ("wilson", wilson_entry(step_k, step_rows.len() as i64)),
            ]),
        ),
        (
            "exact_goal_match_rate",
            J::obj(vec![
                (
                    "description",
                    J::str("denominator is scored predictions with a non-null expected_goal; match requires exact string equality with actual_goal"),
                ),
                ("k", J::int(goal_k)),
                ("n", J::int(goal_rows.len() as i64)),
                ("wilson", wilson_entry(goal_k, goal_rows.len() as i64)),
            ]),
        ),
        (
            "probability_calibration",
            probability_metrics(&all_rows),
        ),
    ])
}

fn display_path(root: &Path, path: &Path) -> String {
    let resolved = fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    let root_resolved = fs::canonicalize(root).unwrap_or_else(|_| root.to_path_buf());
    if let Some(rel) = relative_to(&root_resolved, &resolved) {
        rel
    } else {
        path.to_string_lossy().into_owned()
    }
}

pub fn build_report(doc: &J, log_path: &Path, root: &Path) -> Result<J, EpError> {
    let problems = validate_log_document(doc, root, true);
    if !problems.is_empty() {
        return Err(EpError::refused(problems.join("; ")));
    }
    let mut outcomes_by_id: HashMap<String, J> = HashMap::new();
    let mut ordered_predictions: Vec<J> = Vec::new();
    if let Some(records) = doc.get("records").and_then(J::as_arr) {
        for record in records {
            let kind = record.get("kind").and_then(J::as_str);
            let pid = record
                .get("prediction_id")
                .and_then(J::as_str)
                .unwrap_or("")
                .to_string();
            if kind == Some("prediction") {
                ordered_predictions.push(record.clone());
            } else {
                outcomes_by_id.insert(pid, record.clone());
            }
        }
    }
    let mut rows: Vec<ReportRow> = Vec::new();
    for prediction in &ordered_predictions {
        let pid = prediction
            .get("prediction_id")
            .and_then(J::as_str)
            .unwrap_or("")
            .to_string();
        let outcome = outcomes_by_id.get(&pid);
        let expected_class = normalize_outcome(prediction.get("expected_outcome"))?;
        let expected_step = prediction
            .get("expected_failing_step")
            .and_then(J::as_str)
            .map(|s| s.to_string());
        let expected_goal = prediction
            .get("expected_goal")
            .and_then(J::as_str)
            .map(|s| s.to_string());
        let probability_j = prediction.get("probability").cloned().unwrap_or(J::Null);
        let probability = if j_is_none(prediction.get("probability")) {
            None
        } else {
            prediction.get("probability").and_then(J::as_f64)
        };
        let mut row = ReportRow {
            prediction_id: pid.clone(),
            target: prediction
                .get("target")
                .and_then(J::as_str)
                .unwrap_or("")
                .to_string(),
            scope: prediction
                .get("scope")
                .and_then(J::as_str)
                .unwrap_or("")
                .to_string(),
            mode: prediction
                .get("mode")
                .and_then(J::as_str)
                .unwrap_or("")
                .to_string(),
            created_utc: prediction
                .get("created_utc")
                .and_then(J::as_str)
                .unwrap_or("")
                .to_string(),
            expected_outcome: prediction
                .get("expected_outcome")
                .and_then(J::as_str)
                .unwrap_or("")
                .to_string(),
            expected_class: expected_class.clone(),
            expected_close: matches!(prediction.get("expected_close"), Some(J::Bool(true))),
            expected_failing_step: expected_step.clone(),
            expected_goal: expected_goal.clone(),
            probability,
            probability_j,
            rationale: prediction
                .get("rationale")
                .and_then(J::as_str)
                .unwrap_or("")
                .to_string(),
            author: prediction
                .get("author")
                .and_then(J::as_str)
                .unwrap_or("")
                .to_string(),
            model: prediction
                .get("model")
                .and_then(J::as_str)
                .unwrap_or("")
                .to_string(),
            scored: outcome.is_some(),
            observed_utc: None,
            actual_outcome: None,
            actual_class: None,
            actual_failing_step: None,
            actual_goal: None,
            evidence_path: None,
            evidence_sha256: None,
            outcome_match: None,
            failing_step_match: None,
            goal_match: None,
        };
        if let Some(outcome) = outcome {
            let actual_class = normalize_outcome(outcome.get("actual_outcome"))?;
            let actual_step = outcome
                .get("actual_failing_step")
                .and_then(J::as_str)
                .map(|s| s.to_string());
            let actual_goal = outcome
                .get("actual_goal")
                .and_then(J::as_str)
                .map(|s| s.to_string());
            row.observed_utc = outcome
                .get("observed_utc")
                .and_then(J::as_str)
                .map(|s| s.to_string());
            row.actual_outcome = outcome
                .get("actual_outcome")
                .and_then(J::as_str)
                .map(|s| s.to_string());
            row.actual_failing_step = actual_step.clone();
            row.actual_goal = actual_goal.clone();
            row.evidence_path = outcome
                .get("evidence")
                .and_then(|e| e.get("path"))
                .and_then(J::as_str)
                .map(|s| s.to_string());
            row.evidence_sha256 = outcome
                .get("evidence")
                .and_then(|e| e.get("sha256"))
                .and_then(J::as_str)
                .map(|s| s.to_string());
            row.outcome_match = Some(expected_class == actual_class);
            row.failing_step_match = expected_step
                .as_ref()
                .map(|e| actual_step.as_ref() == Some(e));
            row.goal_match = expected_goal
                .as_ref()
                .map(|g| actual_goal.as_ref() == Some(g));
            row.actual_class = Some(actual_class);
        }
        rows.push(row);
    }
    let scored_prospective: Vec<&ReportRow> = rows
        .iter()
        .filter(|r| r.scored && r.mode == "prospective")
        .collect();
    let scored_retrospective: Vec<&ReportRow> = rows
        .iter()
        .filter(|r| r.scored && r.mode == "retrospective")
        .collect();
    let prospective_count = rows.iter().filter(|r| r.mode == "prospective").count() as i64;
    let retrospective_count = rows.iter().filter(|r| r.mode == "retrospective").count() as i64;
    let unscored = rows.iter().filter(|r| !r.scored).count() as i64;
    let with_prob = scored_prospective
        .iter()
        .filter(|r| r.probability.is_some())
        .count() as i64;
    let outcomes_total = outcomes_by_id.len() as i64;
    let records_len = doc
        .get("records")
        .and_then(J::as_arr)
        .map(|a| a.len() as i64)
        .unwrap_or(0);
    let counts = J::obj(vec![
        ("records", J::int(records_len)),
        ("predictions_total", J::int(rows.len() as i64)),
        ("outcomes_total", J::int(outcomes_total)),
        ("prospective_predictions", J::int(prospective_count)),
        ("retrospective_predictions", J::int(retrospective_count)),
        (
            "scored_prospective",
            J::int(scored_prospective.len() as i64),
        ),
        (
            "scored_retrospective",
            J::int(scored_retrospective.len() as i64),
        ),
        ("unscored_predictions", J::int(unscored)),
        ("prospective_with_probability", J::int(with_prob)),
    ]);
    let notes = [
        "Official coverage/admission/reserve/soundness outcomes are not claimed or changed.",
        "Primary calibration covers only prospective predictions scored against bound evidence.",
        "Retrospective/backfilled predictions are labelled and excluded from primary calibration.",
        "Wilson intervals come from tools/rate_stats.py; n=0 is undefined (no_trials).",
        "Brier/log loss/reliability bins are computed only when scored prospective predictions carry probabilities; log loss clips to [epsilon, 1-epsilon].",
        "Small samples are not a statistical guarantee.",
    ];
    let report = J::obj(vec![
        ("schema", J::str(CALIBRATION_SCHEMA)),
        ("task", J::str(TASK)),
        ("source_log", J::str(display_path(root, log_path))),
        (
            "source_log_sha256",
            J::str(sha256_file(log_path).map_err(EpError::io)?),
        ),
        (
            "source_log_head_sha256",
            doc.get("head_sha256").cloned().unwrap_or(J::Null),
        ),
        ("deterministic", J::Bool(true)),
        ("primary_excludes_retrospective", J::Bool(true)),
        ("counts", counts),
        ("primary_prospective", summary(&scored_prospective)),
        (
            "retrospective_excluded",
            J::obj(vec![
                ("excluded_from_primary", J::Bool(true)),
                (
                    "reason",
                    J::str("retrospective/backfilled predictions are labelled and excluded from primary calibration"),
                ),
                ("summary", summary(&scored_retrospective)),
            ]),
        ),
        (
            "predictions",
            J::Arr(rows.iter().map(ReportRow::to_json).collect()),
        ),
        (
            "notes",
            J::Arr(notes.iter().map(|n| J::str(*n)).collect()),
        ),
    ]);
    Ok(report)
}

fn fmt_rate(entry: &J) -> String {
    let wilson = entry.get("wilson").cloned().unwrap_or(J::Null);
    let defined = matches!(wilson.get("defined"), Some(J::Bool(true)));
    if !defined {
        return format!(
            "undefined (n={}, reason={})",
            entry.get("n").and_then(J::as_i64).unwrap_or(0),
            wilson
                .get("reason")
                .map(J::py_str)
                .unwrap_or_else(|| "None".to_string())
        );
    }
    let confidence = wilson.get("confidence").and_then(J::as_f64).unwrap_or(0.0);
    let pct = py_round(confidence * 100.0, 0) as i64;
    format!(
        "{}/{} = {:.6} (Wilson {}% CI {:.6}..{:.6})",
        entry.get("k").and_then(J::as_i64).unwrap_or(0),
        entry.get("n").and_then(J::as_i64).unwrap_or(0),
        wilson.get("estimate").and_then(J::as_f64).unwrap_or(0.0),
        pct,
        wilson.get("low").and_then(J::as_f64).unwrap_or(0.0),
        wilson.get("high").and_then(J::as_f64).unwrap_or(0.0),
    )
}

fn opt_md(value: Option<&J>) -> String {
    match value {
        None | Some(J::Null) => "-".to_string(),
        Some(J::Bool(true)) => "yes".to_string(),
        Some(J::Bool(false)) => "no".to_string(),
        Some(other) => other.py_str().replace('|', "\\|"),
    }
}

pub fn render_markdown(report: &J) -> String {
    let mut lines: Vec<String> = Vec::new();
    lines.push("# Engine result prediction calibration (T11.117.9)".to_string());
    lines.push(String::new());
    lines.push("Deterministic generated report from `tools/engine_prediction.py`.".to_string());
    lines.push(String::new());
    lines.push(format!(
        "- Source log: `{}`",
        report.get("source_log").and_then(J::as_str).unwrap_or("")
    ));
    lines.push(format!(
        "- Source log SHA-256: `{}`",
        report
            .get("source_log_sha256")
            .and_then(J::as_str)
            .unwrap_or("")
    ));
    lines.push(format!(
        "- Source log head SHA-256: `{}`",
        report
            .get("source_log_head_sha256")
            .and_then(J::as_str)
            .unwrap_or("")
    ));
    lines.push("- Primary calibration excludes retrospective/backfilled predictions.".to_string());
    lines.push(String::new());
    lines.push("## Counts".to_string());
    lines.push(String::new());
    lines.push("| metric | count |".to_string());
    lines.push("|---|---:|".to_string());
    let counts = report.get("counts");
    for key in [
        "records",
        "predictions_total",
        "outcomes_total",
        "prospective_predictions",
        "retrospective_predictions",
        "scored_prospective",
        "scored_retrospective",
        "unscored_predictions",
        "prospective_with_probability",
    ] {
        lines.push(format!(
            "| `{key}` | {} |",
            counts
                .and_then(|c| c.get(key))
                .and_then(J::as_i64)
                .unwrap_or(0)
        ));
    }
    lines.push(String::new());
    lines.push("## Primary calibration (prospective only)".to_string());
    lines.push(String::new());
    let primary = report
        .get("primary_prospective")
        .cloned()
        .unwrap_or(J::Null);
    lines.push(format!(
        "- Outcome accuracy: {}",
        fmt_rate(primary.get("outcome_accuracy").unwrap_or(&J::Null))
    ));
    lines.push(format!(
        "- Close/refusal accuracy: {}",
        fmt_rate(primary.get("close_refusal_accuracy").unwrap_or(&J::Null))
    ));
    lines.push(format!(
        "- Exact failing-step match rate: {}",
        fmt_rate(
            primary
                .get("exact_failing_step_match_rate")
                .unwrap_or(&J::Null)
        )
    ));
    lines.push(format!(
        "- Exact goal match rate: {}",
        fmt_rate(primary.get("exact_goal_match_rate").unwrap_or(&J::Null))
    ));
    let prob = primary
        .get("probability_calibration")
        .cloned()
        .unwrap_or(J::Null);
    lines.push(String::new());
    lines.push("### Probability calibration".to_string());
    lines.push(String::new());
    if !matches!(prob.get("defined"), Some(J::Bool(true))) {
        lines.push(format!(
            "Not computed: n=0 (`reason={}`); Brier=null, log_loss=null.",
            prob.get("reason")
                .map(J::py_str)
                .unwrap_or_else(|| "None".to_string())
        ));
    } else {
        lines.push(format!(
            "- Definition: {}",
            prob.get("definition").and_then(J::as_str).unwrap_or("")
        ));
        lines.push(format!(
            "- n={}, mean_probability={:.6}, observed_frequency={:.6}",
            prob.get("n").and_then(J::as_i64).unwrap_or(0),
            prob.get("mean_probability")
                .and_then(J::as_f64)
                .unwrap_or(0.0),
            prob.get("observed_frequency")
                .and_then(J::as_f64)
                .unwrap_or(0.0)
        ));
        lines.push(format!(
            "- Brier={:.6}, log_loss={:.6} (clipped to epsilon={})",
            prob.get("brier").and_then(J::as_f64).unwrap_or(0.0),
            prob.get("log_loss").and_then(J::as_f64).unwrap_or(0.0),
            prob.get("log_loss_epsilon")
                .map(J::py_str)
                .unwrap_or_else(|| "None".to_string())
        ));
        lines.push(String::new());
        lines.push("| bin | count | mean probability | empirical accuracy | gap |".to_string());
        lines.push("|---|---:|---:|---:|---:|".to_string());
        if let Some(bins) = prob.get("reliability_bins").and_then(J::as_arr) {
            for item in bins {
                let lo = item.get("low").and_then(J::as_f64).unwrap_or(0.0);
                let hi = item.get("high").and_then(J::as_f64).unwrap_or(0.0);
                let bracket = if matches!(item.get("upper_inclusive"), Some(J::Bool(true))) {
                    "]"
                } else {
                    ")"
                };
                let opt_fmt = |key: &str| match item.get(key) {
                    Some(J::Null) | None => "null".to_string(),
                    Some(v) => format!("{:.6}", v.as_f64().unwrap_or(0.0)),
                };
                lines.push(format!(
                    "| [{lo:.1}, {hi:.1}{bracket} | {} | {} | {} | {} |",
                    item.get("count").and_then(J::as_i64).unwrap_or(0),
                    opt_fmt("mean_probability"),
                    opt_fmt("empirical_accuracy"),
                    opt_fmt("calibration_gap")
                ));
            }
        }
    }
    lines.push(String::new());
    lines.push("## Retrospective/backfilled predictions (excluded from primary)".to_string());
    lines.push(String::new());
    let retro = report
        .get("retrospective_excluded")
        .and_then(|r| r.get("summary"))
        .cloned()
        .unwrap_or(J::Null);
    if retro.get("n").and_then(J::as_i64).unwrap_or(0) == 0 {
        lines.push("No scored retrospective predictions.".to_string());
    } else {
        lines.push(format!(
            "- n={}",
            retro.get("n").and_then(J::as_i64).unwrap_or(0)
        ));
        lines.push(format!(
            "- Outcome accuracy: {}",
            fmt_rate(retro.get("outcome_accuracy").unwrap_or(&J::Null))
        ));
        lines.push(format!(
            "- Close/refusal accuracy: {}",
            fmt_rate(retro.get("close_refusal_accuracy").unwrap_or(&J::Null))
        ));
        lines.push(format!(
            "- Exact failing-step match rate: {}",
            fmt_rate(
                retro
                    .get("exact_failing_step_match_rate")
                    .unwrap_or(&J::Null)
            )
        ));
        lines.push(format!(
            "- Exact goal match rate: {}",
            fmt_rate(retro.get("exact_goal_match_rate").unwrap_or(&J::Null))
        ));
    }
    lines.push(String::new());
    lines.push("## Predictions".to_string());
    lines.push(String::new());
    lines.push(
        "| prediction_id | mode | target | expected | actual | outcome match | step match | probability | scored |"
            .to_string(),
    );
    lines.push("|---|---|---|---|---|---|---|---:|---|".to_string());
    if let Some(rows) = report.get("predictions").and_then(J::as_arr) {
        for row in rows {
            lines.push(format!(
                "| `{}` | {} | `{}` | {} | {} | {} | {} | {} | {} |",
                row.get("prediction_id").and_then(J::as_str).unwrap_or(""),
                row.get("mode").and_then(J::as_str).unwrap_or(""),
                row.get("target").and_then(J::as_str).unwrap_or(""),
                opt_md(row.get("expected_outcome")),
                opt_md(row.get("actual_outcome")),
                opt_md(row.get("outcome_match")),
                opt_md(row.get("failing_step_match")),
                opt_md(row.get("probability")),
                opt_md(row.get("scored")),
            ));
        }
    }
    lines.push(String::new());
    lines.push("## Notes and limits".to_string());
    lines.push(String::new());
    if let Some(notes) = report.get("notes").and_then(J::as_arr) {
        for note in notes {
            lines.push(format!("- {}", note.py_str()));
        }
    }
    lines.push(String::new());
    lines.join("\n")
}

// ---------------------------------------------------------------------------
// CLI
// ---------------------------------------------------------------------------

fn resolve_user_path(root: &Path, value: Option<&str>, default_rel: &str) -> PathBuf {
    match value {
        None | Some("") => root.join(default_rel),
        Some(text) => {
            let path = PathBuf::from(text);
            if path.is_absolute() {
                path
            } else {
                root.join(path)
            }
        }
    }
}

fn parse_identity_json(value: Option<&str>) -> Result<Option<J>, EpError> {
    let Some(text) = value else {
        return Ok(None);
    };
    let parsed = parse_relaxed(text).map_err(|error| {
        EpError::refused(format!(
            "identity-json-invalid: {}",
            json_error_message(&error)
        ))
    })?;
    if parsed.as_obj().is_none() {
        return Err(EpError::refused("identity-json-must-be-object"));
    }
    Ok(Some(parsed))
}

fn parse_probability(text: &str) -> Result<f64, String> {
    text.trim()
        .parse::<f64>()
        .map_err(|_| format!("invalid float value: {text:?}"))
}

fn parse_f64_arg(text: &str) -> Result<f64, String> {
    parse_probability(text)
}

fn cmd_predict(args: &Parsed, root: &Path) -> Result<i32, EpError> {
    let log_path = resolve_user_path(root, args.value("log").as_deref(), DEFAULT_LOG_REL);
    let created = args
        .value("created-utc")
        .filter(|s| !s.is_empty())
        .unwrap_or_else(now_utc);
    let probability = match args.value("probability") {
        Some(text) => Some(
            parse_probability(&text)
                .map_err(|e| EpError::io(format!("argument --probability: {e}")))?,
        ),
        None => None,
    };
    let identity = parse_identity_json(args.value("identity-json").as_deref())?;
    let input = PredictionInput {
        prediction_id: args.require("prediction-id")?,
        target: args.require("target")?,
        scope: args.require("scope")?,
        created_utc: created,
        expected_outcome: args.require("expected-outcome")?,
        rationale: args.require("rationale")?,
        author: args.require("author")?,
        model: args.require("model")?,
        mode: args
            .value("mode")
            .unwrap_or_else(|| "prospective".to_string()),
        backfill_source: args.value("backfill-source"),
        expected_failing_step: args.value("expected-failing-step"),
        expected_goal: args.value("expected-goal"),
        probability,
        identity,
    };
    let (record, _doc) = append_prediction(&log_path, &input, root)?;
    println!(
        "engine_prediction: appended prediction id={} mode={} created_utc={} record_sha256={}",
        record
            .get("prediction_id")
            .and_then(J::as_str)
            .unwrap_or(""),
        record.get("mode").and_then(J::as_str).unwrap_or(""),
        record.get("created_utc").and_then(J::as_str).unwrap_or(""),
        record
            .get("record_sha256")
            .and_then(J::as_str)
            .unwrap_or("")
    );
    Ok(0)
}

fn cmd_outcome(args: &Parsed, root: &Path) -> Result<i32, EpError> {
    let log_path = resolve_user_path(root, args.value("log").as_deref(), DEFAULT_LOG_REL);
    let observed = args
        .value("observed-utc")
        .filter(|s| !s.is_empty())
        .unwrap_or_else(now_utc);
    let input = OutcomeInput {
        prediction_id: args.require("prediction-id")?,
        observed_utc: observed,
        actual_outcome: args.require("actual-outcome")?,
        evidence: args.require("evidence")?,
        actual_failing_step: args.value("actual-failing-step"),
        actual_goal: args.value("actual-goal"),
        notes: args.value("notes"),
        evidence_sha256: args.value("evidence-sha256"),
    };
    let (record, _doc) = append_outcome(&log_path, &input, root)?;
    println!(
        "engine_prediction: appended outcome prediction_id={} actual_outcome={} observed_utc={} evidence_sha256={} record_sha256={}",
        record.get("prediction_id").and_then(J::as_str).unwrap_or(""),
        record.get("actual_outcome").and_then(J::as_str).unwrap_or(""),
        record.get("observed_utc").and_then(J::as_str).unwrap_or(""),
        record
            .get("evidence")
            .and_then(|e| e.get("sha256"))
            .and_then(J::as_str)
            .unwrap_or(""),
        record.get("record_sha256").and_then(J::as_str).unwrap_or("")
    );
    Ok(0)
}

fn cmd_validate(args: &Parsed, root: &Path) -> Result<i32, EpError> {
    let log_path = resolve_user_path(root, args.value("log").as_deref(), DEFAULT_LOG_REL);
    let doc = load_log_document(&log_path, false)?;
    let problems = validate_log_document(&doc, root, true);
    if !problems.is_empty() {
        eprintln!("engine_prediction: REFUSED");
        for problem in problems {
            eprintln!("  {problem}");
        }
        return Ok(1);
    }
    let records = doc.get("records").and_then(J::as_arr).unwrap_or(&[]);
    let predictions = records
        .iter()
        .filter(|r| r.get("kind").and_then(J::as_str) == Some("prediction"))
        .count();
    let outcomes = records
        .iter()
        .filter(|r| r.get("kind").and_then(J::as_str) == Some("outcome"))
        .count();
    println!(
        "engine_prediction: OK records={} predictions={} outcomes={} head_sha256={}",
        records.len(),
        predictions,
        outcomes,
        doc.get("head_sha256")
            .map(J::py_str)
            .unwrap_or_else(|| "None".to_string())
    );
    Ok(0)
}

fn cmd_report(args: &Parsed, root: &Path) -> Result<i32, EpError> {
    let log_path = resolve_user_path(root, args.value("log").as_deref(), DEFAULT_LOG_REL);
    let doc = validate_log_file(&log_path, root, true)?;
    let report = build_report(&doc, &log_path, root)?;
    let json_text = pretty_json(&report);
    let md_text = render_markdown(&report);
    let json_path = resolve_user_path(root, args.value("out-json").as_deref(), DEFAULT_JSON_REL);
    let md_path = resolve_user_path(root, args.value("out-md").as_deref(), DEFAULT_MD_REL);
    let primary = report
        .get("primary_prospective")
        .and_then(|p| p.get("outcome_accuracy"))
        .cloned()
        .unwrap_or(J::Null);
    let counts = report.get("counts");
    let summary_line = format!(
        "prospective_scored={} retrospective_scored={} outcome_correct={}/{}",
        counts
            .and_then(|c| c.get("scored_prospective"))
            .and_then(J::as_i64)
            .unwrap_or(0),
        counts
            .and_then(|c| c.get("scored_retrospective"))
            .and_then(J::as_i64)
            .unwrap_or(0),
        primary.get("k").and_then(J::as_i64).unwrap_or(0),
        primary.get("n").and_then(J::as_i64).unwrap_or(0)
    );
    if args.flag("write") {
        write_text_atomic(&json_path, &json_text)?;
        write_text_atomic(&md_path, &md_text)?;
        println!(
            "engine_prediction: wrote {} ({} bytes) and {} ({} bytes) {}",
            display_path(root, &json_path),
            json_text.as_bytes().len(),
            display_path(root, &md_path),
            md_text.as_bytes().len(),
            summary_line
        );
        return Ok(0);
    }
    if args.flag("check") {
        let mut mismatches: Vec<String> = Vec::new();
        for (label, path, expected_text) in
            [("json", &json_path, &json_text), ("md", &md_path, &md_text)]
        {
            if !path.is_file() {
                mismatches.push(format!("missing-{label}:{}", display_path(root, path)));
                continue;
            }
            match fs::read(path) {
                Ok(actual) => {
                    if actual != expected_text.as_bytes() {
                        mismatches.push(format!("mismatch-{label}:{}", display_path(root, path)));
                    }
                }
                Err(error) => {
                    mismatches.push(format!("unreadable-{label}:{error}"));
                }
            }
        }
        if !mismatches.is_empty() {
            eprintln!("engine_prediction: REFUSED {}", mismatches.join(" "));
            return Ok(1);
        }
        println!(
            "engine_prediction: OK {} json={} md={}",
            summary_line,
            display_path(root, &json_path),
            display_path(root, &md_path)
        );
        return Ok(0);
    }
    print!("{json_text}");
    Ok(0)
}

struct Parsed {
    root: String,
    command: String,
    values: BTreeMap<String, String>,
    flags: BTreeSet<String>,
}

impl Parsed {
    fn value(&self, key: &str) -> Option<String> {
        self.values.get(key).cloned()
    }
    fn require(&self, key: &str) -> Result<String, EpError> {
        self.value(key)
            .ok_or_else(|| EpError::io(format!("the following arguments are required: --{key}")))
    }
    fn flag(&self, key: &str) -> bool {
        self.flags.contains(key)
    }
}

fn parse_cli(argv: &[String]) -> Result<Parsed, String> {
    let default_root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let mut root = default_root.to_string_lossy().into_owned();
    let mut i = 0usize;
    while i < argv.len() {
        if argv[i] == "--root" {
            i += 1;
            if i >= argv.len() {
                return Err("argument --root: expected one argument".to_string());
            }
            root = argv[i].clone();
            i += 1;
        } else if argv[i].starts_with("--root=") {
            root = argv[i]["--root=".len()..].to_string();
            i += 1;
        } else if argv[i].starts_with('-') {
            return Err(format!("unrecognized arguments: {}", argv[i]));
        } else {
            break;
        }
    }
    if i >= argv.len() {
        return Err("the following arguments are required: command".to_string());
    }
    let command = argv[i].clone();
    i += 1;
    let allowed: &[&str] = match command.as_str() {
        "predict" => &[
            "log",
            "prediction-id",
            "target",
            "scope",
            "created-utc",
            "mode",
            "backfill-source",
            "expected-outcome",
            "expected-failing-step",
            "expected-goal",
            "probability",
            "rationale",
            "author",
            "model",
            "identity-json",
        ],
        "outcome" => &[
            "log",
            "prediction-id",
            "observed-utc",
            "actual-outcome",
            "actual-failing-step",
            "actual-goal",
            "evidence",
            "evidence-sha256",
            "notes",
        ],
        "validate" => &["log"],
        "report" | "score" => &["log", "out-json", "out-md"],
        other => return Err(format!("argument command: invalid choice: {other:?}")),
    };
    let mut values = BTreeMap::new();
    let mut flags = BTreeSet::new();
    while i < argv.len() {
        let arg = &argv[i];
        if arg == "--write" && matches!(command.as_str(), "report" | "score") {
            flags.insert("write".to_string());
            i += 1;
            continue;
        }
        if arg == "--check" && matches!(command.as_str(), "report" | "score") {
            flags.insert("check".to_string());
            i += 1;
            continue;
        }
        if let Some(name) = arg.strip_prefix("--") {
            let (key, inline) = match name.split_once('=') {
                Some((k, v)) => (k.to_string(), Some(v.to_string())),
                None => (name.to_string(), None),
            };
            if !allowed.contains(&key.as_str()) {
                return Err(format!("unrecognized arguments: {arg}"));
            }
            let value = if let Some(v) = inline {
                v
            } else {
                i += 1;
                if i >= argv.len() {
                    return Err(format!("argument --{key}: expected one argument"));
                }
                argv[i].clone()
            };
            values.insert(key, value);
            i += 1;
        } else {
            return Err(format!("unrecognized arguments: {arg}"));
        }
    }
    Ok(Parsed {
        root,
        command,
        values,
        flags,
    })
}

pub fn run_cli(argv: &[String]) -> i32 {
    let parsed = match parse_cli(argv) {
        Ok(parsed) => parsed,
        Err(error) => {
            eprintln!("engine_prediction.py: error: {error}");
            return 2;
        }
    };
    if parsed.flag("write") && parsed.flag("check") {
        eprintln!("engine_prediction.py: error: --write and --check are mutually exclusive");
        return 2;
    }
    if parsed.command == "predict" {
        for (key, choices) in [
            ("mode", &["prospective", "retrospective"][..]),
            ("expected-outcome", OUTCOME_CLASSES),
        ] {
            if let Some(value) = parsed.value(key) {
                if !choices.contains(&value.as_str()) {
                    eprintln!(
                        "engine_prediction.py: error: argument --{key}: invalid choice: {value:?} (choose from {choices:?})"
                    );
                    return 2;
                }
            }
        }
        for key in [
            "prediction-id",
            "target",
            "scope",
            "expected-outcome",
            "rationale",
            "author",
            "model",
        ] {
            if parsed.value(key).is_none() {
                eprintln!(
                    "engine_prediction.py: error: the following arguments are required: --{key}"
                );
                return 2;
            }
        }
        if let Some(text) = parsed.value("probability") {
            if parse_f64_arg(&text).is_err() {
                eprintln!(
                    "engine_prediction.py: error: argument --probability: invalid float value: {text:?}"
                );
                return 2;
            }
        }
    }
    if parsed.command == "outcome" {
        if let Some(value) = parsed.value("actual-outcome") {
            if !OUTCOME_CLASSES.contains(&value.as_str()) {
                eprintln!(
                    "engine_prediction.py: error: argument --actual-outcome: invalid choice: {value:?}"
                );
                return 2;
            }
        }
        for key in ["prediction-id", "actual-outcome", "evidence"] {
            if parsed.value(key).is_none() {
                eprintln!(
                    "engine_prediction.py: error: the following arguments are required: --{key}"
                );
                return 2;
            }
        }
    }
    let root_raw = PathBuf::from(&parsed.root);
    let root = fs::canonicalize(&root_raw).unwrap_or(root_raw);
    let result = match parsed.command.as_str() {
        "predict" => cmd_predict(&parsed, &root),
        "outcome" => cmd_outcome(&parsed, &root),
        "validate" => cmd_validate(&parsed, &root),
        "report" | "score" => cmd_report(&parsed, &root),
        other => Err(EpError::io(format!("unknown command: {other}"))),
    };
    match result {
        Ok(code) => code,
        Err(EpError::Refused(message)) => {
            eprintln!("engine_prediction: REFUSED {message}");
            1
        }
        Err(EpError::Io(message)) => {
            eprintln!("engine_prediction: IO-ERROR {message}");
            2
        }
    }
}

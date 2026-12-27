//! Native Rust port of `tools/self_containment_replay.py` (T11.131.6f).
//! **Not on the verdict path; no Python runtime dependency.**
//!
//! Builds the no-prefix sealed replay / self-containment matrix over the
//! committed accepted rows, verifies committed observation/refusal evidence,
//! and can run bounded real no-prefix replays sequentially under `cap.sh`.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Instant;

use crate::tools::answer_self_containment as asc;
use crate::tools::csv;
use crate::tools::current_evidence as ce;
use crate::tools::evidence_util as eu;
use crate::tools::gov_util;
use crate::tools::json::{self, Json};
use crate::tools::measurement_util::{py_float_repr, PValue};
use crate::tools::proof_access;
use crate::tools::reuse_guard;
use crate::tools::sealed_common::{read_text, rel_to_string, root_abs, sha256_bytes, sha256_file};

pub const SCHEMA: &str = "tekmerion.self-containment-replay.v1";

pub fn helper_module(task: &str) -> Option<&'static str> {
    match task {
        "arm.bignum_mod_n256_4.BIGNUM_MOD_N256_4_CORRECT"
        | "arm.bignum_mod_n384_6.BIGNUM_MOD_N384_6_CORRECT"
        | "x86.bignum_mod_n256_4.BIGNUM_MOD_N256_4_CORRECT"
        | "x86.bignum_mod_n384_6.BIGNUM_MOD_N384_6_CORRECT" => Some("x25_bignum_defs"),
        _ => None,
    }
}

#[derive(Debug, Clone)]
pub struct ReplayPaths {
    pub root: PathBuf,
    pub coverage: PathBuf,
    pub observations: PathBuf,
    pub expected: PathBuf,
    pub artifacts: PathBuf,
    pub refusals_csv: PathBuf,
    pub scanner_report: PathBuf,
    pub library_dir: PathBuf,
    pub sealed_capture: PathBuf,
    pub work_root: PathBuf,
    pub logs_dir: PathBuf,
    pub report_json: PathBuf,
    pub report_md: PathBuf,
    pub proof_log: PathBuf,
}

impl ReplayPaths {
    pub fn from_root(root: &Path) -> Self {
        let root = gov_util::realpath_py(root);
        ReplayPaths {
            coverage: root.join("research/axis-a/coverage.csv"),
            observations: root.join("research/axis-a/observations"),
            expected: root.join("research/axis-a/expected-statements.csv"),
            artifacts: root.join("research/axis-a/artifact-bindings.csv"),
            refusals_csv: root.join("research/axis-a/evidence-refusals.csv"),
            scanner_report: root.join("research/axis-a/answer-self-containment.json"),
            library_dir: root.join(".bench/xcii34/gen"),
            sealed_capture: root.join("tools/sealed_capture.sh"),
            work_root: root.join(".bench/t11182/replay"),
            logs_dir: root.join("research/axis-a/self-containment-replay-logs"),
            report_json: root.join("research/axis-a/self-containment-replay.json"),
            report_md: root.join("research/axis-a/self-containment-replay.md"),
            proof_log: root.join("research/axis-a/proof-consultations.jsonl"),
            root,
        }
    }

    pub fn default() -> Self {
        Self::from_root(&root_abs())
    }
}

fn pv_get_none<'a>(value: &'a PValue, key: &str) -> Option<&'a PValue> {
    value.get(key).filter(|v| !v.is_null())
}

fn pv_is_nullish(value: Option<&PValue>) -> bool {
    match value {
        None => true,
        Some(v) => v.is_null(),
    }
}

fn pv_opt_eq(a: Option<&PValue>, b: Option<&PValue>) -> bool {
    if pv_is_nullish(a) && pv_is_nullish(b) {
        return true;
    }
    if pv_is_nullish(a) || pv_is_nullish(b) {
        return false;
    }
    a.unwrap() == b.unwrap()
}

fn pv_truthy(value: Option<&PValue>) -> bool {
    match value {
        None | Some(PValue::Null) => false,
        Some(PValue::Bool(flag)) => *flag,
        Some(PValue::Int(n)) => *n != 0,
        Some(PValue::UInt(n)) => *n != 0,
        Some(PValue::Float(n)) => *n != 0.0,
        Some(PValue::Str(text)) => !text.is_empty(),
        Some(PValue::Arr(items)) => !items.is_empty(),
        Some(PValue::Obj(items)) => !items.is_empty(),
    }
}

fn pv_repr_opt(value: Option<&PValue>) -> String {
    match value {
        None | Some(PValue::Null) => "None".to_string(),
        Some(PValue::Bool(true)) => "True".to_string(),
        Some(PValue::Bool(false)) => "False".to_string(),
        Some(PValue::Int(n)) => n.to_string(),
        Some(PValue::UInt(n)) => n.to_string(),
        Some(PValue::Float(n)) => py_float_repr(*n),
        Some(PValue::Str(text)) => gov_util::py_repr(text),
        Some(PValue::Arr(items)) => {
            let inner: Vec<String> = items.iter().map(|v| pv_repr_opt(Some(v))).collect();
            format!("[{}]", inner.join(", "))
        }
        Some(PValue::Obj(members)) => {
            let inner: Vec<String> = members
                .iter()
                .map(|(k, v)| format!("{}: {}", gov_util::py_repr(k), pv_repr_opt(Some(v))))
                .collect();
            format!("{{{}}}", inner.join(", "))
        }
    }
}

fn pv_str_opt(value: Option<&PValue>) -> String {
    match value {
        None | Some(PValue::Null) => "None".to_string(),
        Some(PValue::Bool(true)) => "True".to_string(),
        Some(PValue::Bool(false)) => "False".to_string(),
        Some(PValue::Int(n)) => n.to_string(),
        Some(PValue::UInt(n)) => n.to_string(),
        Some(PValue::Float(n)) => py_float_repr(*n),
        Some(PValue::Str(text)) => text.clone(),
        Some(other) => pv_repr_opt(Some(other)),
    }
}

fn pv_for_fstring(value: Option<&PValue>, missing: &str) -> String {
    match value {
        None => missing.to_string(),
        Some(PValue::Null) => "None".to_string(),
        Some(other) => pv_str_opt(Some(other)),
    }
}

fn pv_num_eq_zero(value: Option<&PValue>) -> bool {
    match value {
        Some(PValue::Int(0)) | Some(PValue::UInt(0)) => true,
        Some(PValue::Float(n)) if *n == 0.0 => true,
        Some(PValue::Bool(false)) => true,
        _ => false,
    }
}

fn pv_num_eq(value: &PValue, expected: i64) -> bool {
    match value {
        PValue::Int(n) => *n == expected,
        PValue::UInt(n) => *n as i64 == expected,
        PValue::Float(n) => *n == expected as f64,
        PValue::Bool(flag) => (*flag as i64) == expected,
        _ => false,
    }
}

fn pv_num_eq_len(value: &PValue, len: usize) -> bool {
    match value {
        PValue::Int(n) => *n >= 0 && *n as usize == len,
        PValue::UInt(n) => *n as usize == len,
        PValue::Float(n) => *n == len as f64,
        _ => false,
    }
}

fn section<'a>(record: &'a PValue, key: &str) -> Option<&'a PValue> {
    record.get(key).filter(|value| pv_truthy(Some(value)))
}

fn section_str_eq(value: Option<&PValue>, key: &str, expected: &str) -> bool {
    value.and_then(|v| v.get_str(key)) == Some(expected)
}

fn mask_eq(value: Option<&PValue>) -> bool {
    let Some(PValue::Arr(items)) = value else {
        return false;
    };
    items.len() == 3
        && pv_num_eq(&items[0], 1)
        && pv_num_eq(&items[1], 2)
        && pv_num_eq(&items[2], 3)
}

fn optional_value(value: Option<&PValue>) -> PValue {
    value.cloned().unwrap_or(PValue::Null)
}

fn optional_string(value: Option<&str>) -> PValue {
    match value {
        Some(text) => PValue::Str(text.to_string()),
        None => PValue::Null,
    }
}

fn slug(task: &str) -> String {
    task.replace('.', "__")
}

fn observation_dir(paths: &ReplayPaths, task: &str) -> PathBuf {
    let (arch, rest) = task.split_once('.').unwrap_or(("", task));
    let (base, theorem) = rest.split_once('.').unwrap_or((rest, ""));
    paths
        .observations
        .join(format!("{arch}__{base}__{theorem}"))
}

pub fn resolve_path(root: &Path, raw: &str) -> PathBuf {
    let path = Path::new(raw);
    if path.is_absolute() {
        path.to_path_buf()
    } else {
        root.join(path)
    }
}

fn rel_path(root: &Path, path: &Path) -> String {
    let root_real = gov_util::realpath_py(root);
    let path_real = gov_util::realpath_py(path);
    match path_real.strip_prefix(&root_real) {
        Ok(rel) => rel.to_string_lossy().replace('\\', "/"),
        Err(_) => path.to_string_lossy().into_owned(),
    }
}

pub fn load_csv_by_task(path: &Path) -> Result<BTreeMap<String, BTreeMap<String, String>>, String> {
    let bytes = fs::read(path).map_err(|error| error.to_string())?;
    let text = String::from_utf8(bytes).map_err(|error| error.to_string())?;
    reuse_guard::refuse_text(
        &format!("self_containment_replay csv {}", path.display()),
        &text,
    )?;
    let rows = csv::parse_dicts(&text)?;
    let mut out = BTreeMap::new();
    for row in rows {
        if let Some(task) = row.get("task") {
            out.insert(task.clone(), row);
        }
    }
    Ok(out)
}

pub fn free_g() -> (Vec<String>, Option<i64>) {
    let output = Command::new("free").arg("-g").output();
    let stdout = match output {
        Ok(output) => String::from_utf8_lossy(&output.stdout).into_owned(),
        Err(_) => String::new(),
    };
    let trimmed = stdout.trim();
    let lines: Vec<String> = if trimmed.is_empty() {
        Vec::new()
    } else {
        trimmed.lines().map(str::to_string).collect()
    };
    let mut available = None;
    for line in &lines {
        if line.starts_with("Mem:") {
            let fields: Vec<&str> = line.split_whitespace().collect();
            if fields.len() >= 7 {
                available = fields[6].parse::<i64>().ok();
            }
        }
    }
    (lines, available)
}

pub fn cap_gb(cap: &str) -> Result<i64, String> {
    let value = cap.trim().to_uppercase();
    if let Some(rest) = value.strip_suffix('G') {
        rest.trim()
            .parse::<i64>()
            .map_err(|_| format!("invalid cap {cap:?}"))
    } else if let Some(rest) = value.strip_suffix('M') {
        let parsed = rest
            .trim()
            .parse::<i64>()
            .map_err(|_| format!("invalid cap {cap:?}"))?;
        Ok(std::cmp::max(1, parsed / 1024))
    } else {
        value
            .trim()
            .parse::<i64>()
            .map_err(|_| format!("invalid cap {cap:?}"))
    }
}

pub fn proof_access_status(paths: &ReplayPaths) -> PValue {
    let state = paths.root.join(".bench/proof-access-state.json");
    let (rc, locked, content_read) = match proof_access::status(&paths.root, &state, None) {
        Ok(doc) => {
            let locked = convert_j(doc.get("locked"));
            let content_read = convert_j(doc.get("content_read"));
            (PValue::Int(0), locked, content_read)
        }
        Err(_) => (PValue::Int(2), PValue::Null, PValue::Null),
    };
    PValue::obj(vec![
        ("rc", rc),
        ("locked", locked),
        ("content_read", content_read),
    ])
}

fn convert_j(value: Option<&crate::tools::py_json::J>) -> PValue {
    match value {
        None => PValue::Null,
        Some(crate::tools::py_json::J::Null) => PValue::Null,
        Some(crate::tools::py_json::J::Bool(flag)) => PValue::Bool(*flag),
        Some(crate::tools::py_json::J::Int(n)) => PValue::Int(*n),
        Some(crate::tools::py_json::J::UInt(n)) => PValue::uint(*n),
        Some(crate::tools::py_json::J::Float(n)) => PValue::Float(*n),
        Some(crate::tools::py_json::J::Str(text)) => PValue::Str(text.clone()),
        Some(other) => PValue::Str(other.py_str()),
    }
}

pub fn exposure_lines(paths: &ReplayPaths) -> usize {
    if !paths.proof_log.is_file() {
        return 0;
    }
    match fs::read(&paths.proof_log) {
        Ok(bytes) => String::from_utf8_lossy(&bytes)
            .lines()
            .filter(|line| !line.trim().is_empty())
            .count(),
        Err(_) => 0,
    }
}

pub fn manifest_last(text: &str, name: &str) -> Option<String> {
    let prefix = format!("{name}=");
    let mut value = None;
    for line in text.lines() {
        if let Some(rest) = line.strip_prefix(&prefix) {
            value = Some(rest.to_string());
        }
    }
    value
}

pub fn manifest_path_sha(value: Option<&str>) -> (Option<String>, Option<String>) {
    let Some(value) = value else {
        return (None, None);
    };
    if value.is_empty() {
        return (None, None);
    }
    if let Some(index) = value.rfind(" sha256=") {
        let path = value[..index].to_string();
        let digest = value[index + " sha256=".len()..].trim().to_lowercase();
        return (Some(path), Some(digest));
    }
    (Some(value.to_string()), None)
}

fn find_boundary_field(line: &str, key: &str) -> Option<String> {
    let needle = format!("{key}=");
    let bytes = line.as_bytes();
    let mut start = 0usize;
    while let Some(found) = line[start..].find(&needle) {
        let index = start + found;
        let boundary =
            index == 0 || !(bytes[index - 1].is_ascii_alphanumeric() || bytes[index - 1] == b'_');
        if boundary {
            let value_start = index + needle.len();
            let rest = &line[value_start..];
            let value: String = rest.chars().take_while(|c| !c.is_whitespace()).collect();
            if !value.is_empty() {
                return Some(value);
            }
        }
        start = index + needle.len();
        if start >= line.len() {
            break;
        }
    }
    None
}

pub fn parse_checked_verdict(text: &str) -> BTreeMap<String, String> {
    if reuse_guard::is_reused_text(text) {
        return BTreeMap::new();
    }
    let mut last: Option<String> = None;
    for line in text.lines() {
        if let Some(rest) = line.strip_prefix("CheckedVerdict ") {
            if !rest.is_empty() {
                last = Some(rest.to_string());
            }
        }
    }
    let Some(line) = last else {
        return BTreeMap::new();
    };
    let mut fields = BTreeMap::new();
    for key in [
        "theorem",
        "conclusion_sha256",
        "answer_sha256",
        "object_sha256",
        "hyp",
        "frees",
        "source",
    ] {
        if let Some(value) = find_boundary_field(&line, key) {
            fields.insert(key.to_string(), value);
        }
    }
    // `mask=[...]` with a word boundary before `mask`.
    if let Some(index) = line.find("mask=[") {
        let boundary = index == 0
            || !(line.as_bytes()[index - 1].is_ascii_alphanumeric()
                || line.as_bytes()[index - 1] == b'_');
        if boundary {
            let inner_start = index + "mask=[".len();
            if let Some(end_rel) = line[inner_start..].find(']') {
                let inner = &line[inner_start..inner_start + end_rel];
                if !inner.is_empty() {
                    let joined: Vec<String> = inner
                        .split(',')
                        .map(|part| part.trim().to_string())
                        .collect();
                    fields.insert("mask".to_string(), joined.join(","));
                }
            }
        }
    }
    fields
}

pub fn parse_verdict_fields(text: &str) -> BTreeMap<String, String> {
    if reuse_guard::is_reused_text(text) {
        return BTreeMap::new();
    }
    let mut last: Option<String> = None;
    for line in text.lines() {
        if let Some(rest) = line.strip_prefix("===VERDICT=== ") {
            if !rest.is_empty() {
                last = Some(rest.to_string());
            }
        }
    }
    let Some(line) = last else {
        return BTreeMap::new();
    };
    let mut fields = BTreeMap::new();
    for part in line.split_whitespace() {
        if let Some((key, value)) = part.split_once('=') {
            fields.insert(key.to_string(), value.to_string());
        }
    }
    fields
}

pub fn read_gzip_or_text(path: &Path, encoding: Option<&str>) -> Result<Vec<u8>, String> {
    let data = fs::read(path).map_err(|error| error.to_string())?;
    if encoding.unwrap_or("").trim().to_lowercase() == "gzip" {
        return eu::gzip_decompress(&data);
    }
    Ok(data)
}

pub fn unbound_names_in(text: &str) -> Vec<String> {
    let prefix = "Unbound value ";
    let chars: Vec<char> = text.chars().collect();
    let pchars: Vec<char> = prefix.chars().collect();
    let mut out = Vec::new();
    let mut i = 0usize;
    while i + pchars.len() <= chars.len() {
        if chars[i..i + pchars.len()] == pchars[..] {
            let mut j = i + pchars.len();
            if j < chars.len() && (chars[j].is_ascii_alphabetic() || chars[j] == '_') {
                let start = j;
                j += 1;
                while j < chars.len()
                    && (chars[j].is_ascii_alphanumeric() || chars[j] == '_' || chars[j] == '\'')
                {
                    j += 1;
                }
                out.push(chars[start..j].iter().collect());
                i = j;
                continue;
            }
        }
        i += 1;
    }
    out
}

fn has_checked_line(text: &str) -> bool {
    text.lines().any(|line| {
        line == "sealed: ADMITTED: kernel rc=0, adjudicator rc=0"
            || line == "sealed: CHECKED: kernel rc=0, adjudicator rc=0"
    })
}

fn static_scan_row(
    task: &str,
    answer_text: &str,
    query_text: &str,
    symbols: &BTreeSet<String>,
) -> PValue {
    let scanned = asc::scan_answer(task, answer_text, query_text, symbols);
    let status = scanned.get_str("status").unwrap_or("unknown").to_string();
    let unbound_names: Vec<String> = scanned
        .get("unbound_identifiers")
        .and_then(Json::as_array)
        .map(|items| {
            items
                .iter()
                .filter_map(|item| item.get_str("name").map(str::to_string))
                .collect()
        })
        .unwrap_or_default();
    let unbound_count = scanned.get_i64("unbound_count").unwrap_or(0);
    let used_identifier_count = scanned.get_i64("used_identifier_count").unwrap_or(0);
    PValue::obj(vec![
        ("status", PValue::Str(status)),
        (
            "unbound_identifiers",
            PValue::Arr(unbound_names.into_iter().map(PValue::Str).collect()),
        ),
        ("unbound_count", PValue::Int(unbound_count)),
        ("used_identifier_count", PValue::Int(used_identifier_count)),
        ("matches_committed_report", PValue::Bool(false)),
    ])
}

fn obj_or_empty(value: Option<&PValue>) -> Option<&PValue> {
    value.filter(|v| pv_truthy(Some(v)))
}

pub fn verify_observation(
    paths: &ReplayPaths,
    task: &str,
    record: &PValue,
    answer_sha: &str,
    statement_sha: &str,
    expected_sha: &str,
    object_sha: &str,
) -> (Vec<String>, PValue) {
    if let Err(message) = reuse_guard::refuse_pvalue("self_containment_replay observation", record)
    {
        return (vec![message], PValue::Null);
    }
    let mut problems: Vec<String> = Vec::new();
    let mut archive: Vec<(String, PValue)> = Vec::new();
    let theorem = task.rsplit('.').next().unwrap_or("");
    if record.get_str("schema") != Some("bound-observation/v1") {
        problems.push(format!(
            "observation-schema:{}",
            pv_repr_opt(record.get("schema"))
        ));
    }
    if record.get_str("task") != Some(task) {
        problems.push(format!(
            "observation-task:{}",
            pv_repr_opt(record.get("task"))
        ));
    }
    let observation = obj_or_empty(record.get("observation"));
    let verdict = obj_or_empty(record.get("verdict"));
    let certificate = obj_or_empty(record.get("certificate"));
    let statement = obj_or_empty(record.get("statement"));
    let artifact = obj_or_empty(record.get("artifact"));
    let adjudication = obj_or_empty(record.get("adjudication"));
    let transcript = obj_or_empty(record.get("transcript"));

    if observation.and_then(|v| v.get_str("status")) != Some("checked") {
        problems.push(format!(
            "observation-status:{}",
            pv_repr_opt(observation.and_then(|v| v.get("status")))
        ));
    }
    if observation.and_then(|v| v.get_str("answer_sha256")) != Some(answer_sha) {
        problems.push("observation-answer-sha-mismatch".to_string());
    }
    if certificate.and_then(|v| v.get_str("sha256")) != Some(answer_sha) {
        problems.push("certificate-sha-mismatch".to_string());
    }
    if statement.and_then(|v| v.get_str("file_sha256")) != Some(statement_sha) {
        problems.push("statement-file-sha-mismatch".to_string());
    }
    if statement.and_then(|v| v.get_str("expected_statement_sha256")) != Some(expected_sha) {
        problems.push("statement-expected-sha-mismatch".to_string());
    }
    if artifact.and_then(|v| v.get_str("sha256")) != Some(object_sha) {
        problems.push("artifact-sha-mismatch".to_string());
    }
    if verdict.and_then(|v| v.get_str("status")) != Some("checked") {
        problems.push(format!(
            "verdict-status:{}",
            pv_repr_opt(verdict.and_then(|v| v.get("status")))
        ));
    }
    // Legacy and current observation writers record the theorem suffix in
    // `verdict.theorem`; four T11.139.14 admission-lifecycle records wrote the
    // full task id there (the kernel transcript line and all cryptographic
    // identities carry the theorem suffix and are checked separately below).
    // Accept exactly those two spellings, never an unrelated theorem.
    let verdict_theorem = verdict.and_then(|v| v.get_str("theorem"));
    if verdict_theorem != Some(theorem) && verdict_theorem != Some(task) {
        problems.push(format!(
            "verdict-theorem:{}",
            pv_repr_opt(verdict.and_then(|v| v.get("theorem")))
        ));
    }
    if verdict.and_then(|v| v.get_str("conclusion_sha256")) != Some(expected_sha) {
        problems.push("verdict-conclusion-sha-mismatch".to_string());
    }
    if verdict.and_then(|v| v.get_str("object_sha256")) != Some(object_sha) {
        problems.push("verdict-object-sha-mismatch".to_string());
    }
    if !pv_num_eq_zero(verdict.and_then(|v| v.get("nhyps")))
        || !pv_num_eq_zero(verdict.and_then(|v| v.get("nfrees")))
    {
        problems.push(format!(
            "verdict-not-closed:hyps={}:frees={}",
            pv_str_opt(verdict.and_then(|v| v.get("nhyps"))),
            pv_str_opt(verdict.and_then(|v| v.get("nfrees")))
        ));
    }
    if !mask_eq(verdict.and_then(|v| v.get("axiom_mask_ids"))) {
        problems.push(format!(
            "verdict-mask:{}",
            pv_repr_opt(verdict.and_then(|v| v.get("axiom_mask_ids")))
        ));
    }
    let verdict_json = verdict.map(|v| v.to_json()).unwrap_or(Json::Null);
    let recomputed_verdict = ce::verdict_identity(&verdict_json);
    let recorded_verdict_sha = verdict.and_then(|v| v.get_str("sha256"));
    match &recomputed_verdict {
        Some(digest) if recorded_verdict_sha == Some(digest.as_str()) => {}
        _ => problems.push("verdict-identity-mismatch".to_string()),
    }
    let observation_json = observation.map(|v| v.to_json()).unwrap_or(Json::Null);
    let recomputed_observation = ce::observation_identity(&observation_json);
    let recorded_observation_sha = observation.and_then(|v| v.get_str("sha256"));
    match &recomputed_observation {
        Some(digest) if recorded_observation_sha == Some(digest.as_str()) => {}
        _ => problems.push("observation-identity-mismatch".to_string()),
    }

    let adj_path_raw = adjudication.and_then(|v| v.get_str("path"));
    let mut capture_text = String::new();
    match adj_path_raw {
        Some(raw) if !raw.is_empty() => {
            let adj_path = resolve_path(&paths.root, raw);
            if !adj_path.is_file() {
                problems.push(format!("adjudication-bytes-unavailable:{raw}"));
            } else {
                let encoding = adjudication.and_then(|v| v.get_str("encoding"));
                let raw_bytes = match read_gzip_or_text(&adj_path, encoding) {
                    Ok(bytes) => bytes,
                    Err(error) => {
                        problems.push(format!("adjudication-unreadable:{error}"));
                        Vec::new()
                    }
                };
                capture_text = String::from_utf8_lossy(&raw_bytes).into_owned();
                if !raw_bytes.is_empty() {
                    let digest = sha256_bytes(&raw_bytes);
                    if adjudication.and_then(|v| v.get_str("sha256")) != Some(digest.as_str()) {
                        problems.push("adjudication-sha256-mismatch".to_string());
                    }
                    if let Some(bytes_value) = adjudication.and_then(|v| v.get("bytes")) {
                        if !bytes_value.is_null() && !pv_num_eq_len(bytes_value, raw_bytes.len()) {
                            problems.push("adjudication-bytes-mismatch".to_string());
                        }
                    }
                }
                if !capture_text.is_empty() && !capture_text.contains("mode=sealed") {
                    problems.push("adjudication-not-sealed-mode".to_string());
                }
                let upstream = manifest_last(&capture_text, "upstream_proof");
                let upstream_ok = upstream
                    .as_deref()
                    .map(|value| value.contains("reachable=no") && value.contains("read=no"))
                    .unwrap_or(false);
                if !upstream_ok {
                    problems.push("adjudication-upstream-proof-not-absent".to_string());
                }
                if adjudication.and_then(|v| v.get_str("answer_sha256")) != Some(answer_sha) {
                    problems.push("adjudication-answer-sha-mismatch".to_string());
                }
                if adjudication.and_then(|v| v.get_str("conclusion_sha256")) != Some(expected_sha) {
                    problems.push("adjudication-conclusion-sha-mismatch".to_string());
                }
                if adjudication.and_then(|v| v.get_str("object_sha256")) != Some(object_sha) {
                    problems.push("adjudication-object-sha-mismatch".to_string());
                }
                if adjudication.and_then(|v| v.get_str("statement_file_sha256"))
                    != Some(statement_sha)
                {
                    problems.push("adjudication-statement-sha-mismatch".to_string());
                }
                if !pv_num_eq_zero(adjudication.and_then(|v| v.get("kernel_exit"))) {
                    problems.push(format!(
                        "adjudication-kernel-exit:{}",
                        pv_str_opt(adjudication.and_then(|v| v.get("kernel_exit")))
                    ));
                }
                if !pv_num_eq_zero(adjudication.and_then(|v| v.get("adjudicator_exit"))) {
                    problems.push(format!(
                        "adjudication-adjudicator-exit:{}",
                        pv_str_opt(adjudication.and_then(|v| v.get("adjudicator_exit")))
                    ));
                }
                if !capture_text.contains("CheckedVerdict ") {
                    problems.push("adjudication-checked-verdict-missing".to_string());
                }
                if !has_checked_line(&capture_text) {
                    problems.push("adjudication-sealed-checked-line-missing".to_string());
                }
                for (name, expected_value) in [
                    ("answer_fed", answer_sha),
                    ("object", object_sha),
                    ("statement", statement_sha),
                ] {
                    let (_path, digest) =
                        manifest_path_sha(manifest_last(&capture_text, name).as_deref());
                    if digest.as_deref() != Some(expected_value) {
                        problems.push(format!("adjudication-manifest-{name}-sha-mismatch"));
                    }
                }
                if manifest_last(&capture_text, "expected_statement_sha256").as_deref()
                    != Some(expected_sha)
                {
                    problems.push("adjudication-manifest-expected-statement-mismatch".to_string());
                }
                if manifest_last(&capture_text, "expected_object_sha256").as_deref()
                    != Some(object_sha)
                {
                    problems.push("adjudication-manifest-expected-object-mismatch".to_string());
                }
                archive.push((
                    "capture_log".to_string(),
                    PValue::obj(vec![
                        ("path", PValue::Str(rel_path(&paths.root, &adj_path))),
                        (
                            "encoding",
                            optional_value(adjudication.and_then(|v| v.get("encoding"))),
                        ),
                        (
                            "sha256",
                            optional_value(adjudication.and_then(|v| v.get("sha256"))),
                        ),
                    ]),
                ));
            }
        }
        _ => {
            problems.push("adjudication-path-missing".to_string());
        }
    }

    let tr_path_raw = transcript.and_then(|v| v.get_str("path"));
    match tr_path_raw {
        Some(raw) if !raw.is_empty() => {
            let tr_path = resolve_path(&paths.root, raw);
            if !tr_path.is_file() {
                problems.push(format!("transcript-bytes-unavailable:{raw}"));
            } else {
                let encoding = transcript.and_then(|v| v.get_str("encoding"));
                let raw_bytes = match read_gzip_or_text(&tr_path, encoding) {
                    Ok(bytes) => bytes,
                    Err(error) => {
                        problems.push(format!("transcript-unreadable:{error}"));
                        Vec::new()
                    }
                };
                let transcript_text = String::from_utf8_lossy(&raw_bytes).into_owned();
                if !raw_bytes.is_empty() {
                    let digest = sha256_bytes(&raw_bytes);
                    if transcript.and_then(|v| v.get_str("sha256")) != Some(digest.as_str()) {
                        problems.push("transcript-sha256-mismatch".to_string());
                    }
                    if let Some(bytes_value) = transcript.and_then(|v| v.get("bytes")) {
                        if !bytes_value.is_null() && !pv_num_eq_len(bytes_value, raw_bytes.len()) {
                            problems.push("transcript-bytes-mismatch".to_string());
                        }
                    }
                }
                let parsed = parse_verdict_fields(&transcript_text);
                if parsed.get("status").map(String::as_str) != Some("checked") {
                    problems.push(format!(
                        "transcript-status:{}",
                        pv_repr_opt(
                            parsed
                                .get("status")
                                .map(|s| PValue::Str(s.clone()))
                                .as_ref()
                        )
                    ));
                }
                if parsed.get("theorem").map(String::as_str) != Some(theorem) {
                    problems.push(format!(
                        "transcript-theorem:{}",
                        pv_repr_opt(
                            parsed
                                .get("theorem")
                                .map(|s| PValue::Str(s.clone()))
                                .as_ref()
                        )
                    ));
                }
                if parsed.get("conclusion_sha256").map(String::as_str) != Some(expected_sha) {
                    problems.push("transcript-conclusion-sha-mismatch".to_string());
                }
                if parsed.get("object_sha256").map(String::as_str) != Some(object_sha) {
                    problems.push("transcript-object-sha-mismatch".to_string());
                }
                if parsed.get("hyp").map(String::as_str) != Some("0")
                    || parsed.get("frees").map(String::as_str) != Some("0")
                {
                    problems.push(format!(
                        "transcript-not-closed:hyp={}:frees={}",
                        parsed.get("hyp").cloned().unwrap_or_else(|| "None".into()),
                        parsed
                            .get("frees")
                            .cloned()
                            .unwrap_or_else(|| "None".into())
                    ));
                }
                if parsed.get("axiom_mask").map(String::as_str) != Some("1,2,3") {
                    problems.push(format!(
                        "transcript-mask:{}",
                        pv_repr_opt(
                            parsed
                                .get("axiom_mask")
                                .map(|s| PValue::Str(s.clone()))
                                .as_ref()
                        )
                    ));
                }
                archive.push((
                    "transcript".to_string(),
                    PValue::obj(vec![
                        ("path", PValue::Str(rel_path(&paths.root, &tr_path))),
                        (
                            "encoding",
                            optional_value(transcript.and_then(|v| v.get("encoding"))),
                        ),
                        (
                            "sha256",
                            optional_value(transcript.and_then(|v| v.get("sha256"))),
                        ),
                    ]),
                ));
            }
        }
        _ => {
            problems.push("transcript-path-missing".to_string());
        }
    }
    (problems, PValue::Obj(archive))
}

pub fn verify_refusal(
    task: &str,
    refusal: &PValue,
    static_row: &PValue,
    refusal_csv: Option<&BTreeMap<String, String>>,
) -> (Vec<String>, PValue) {
    if let Err(message) = reuse_guard::refuse_pvalue("self_containment_replay refusal", refusal) {
        return (vec![message], PValue::Null);
    }
    let mut problems: Vec<String> = Vec::new();
    let reason_value = refusal
        .get("reason")
        .cloned()
        .unwrap_or_else(|| PValue::Str(String::new()));
    let reason_string = match &reason_value {
        PValue::Str(text) => text.clone(),
        PValue::Null => String::new(),
        other => {
            if pv_truthy(Some(other)) {
                pv_str_opt(Some(other))
            } else {
                String::new()
            }
        }
    };
    let evidence_refusals = match refusal_csv {
        Some(map) => {
            let mut entries: Vec<(String, PValue)> = map
                .iter()
                .map(|(k, v)| (k.clone(), PValue::Str(v.clone())))
                .collect();
            entries.sort_by(|a, b| a.0.cmp(&b.0));
            PValue::Obj(entries)
        }
        None => PValue::obj(vec![]),
    };
    if refusal.get_str("status") != Some("refused") {
        problems.push(format!(
            "refusal-status:{}",
            pv_repr_opt(refusal.get("status"))
        ));
    }
    if refusal.get_str("task") != Some(task) {
        problems.push(format!("refusal-task:{}", pv_repr_opt(refusal.get("task"))));
    }
    if !reason_string.contains("capture-refused") {
        problems.push("refusal-not-capture-refused".to_string());
    }
    let observed = unbound_names_in(&reason_string);
    let static_names: BTreeSet<String> = static_row
        .get_arr("unbound_identifiers")
        .map(|items| {
            items
                .iter()
                .filter_map(PValue::as_str)
                .map(str::to_string)
                .collect()
        })
        .unwrap_or_default();
    if observed.is_empty() {
        problems.push("refusal-no-unbound-name".to_string());
    }
    for name in &observed {
        if !static_names.contains(name) {
            problems.push(format!("refusal-unbound-name-not-in-static-scan:{name}"));
        }
    }
    if static_row.get_str("status") != Some("unbound") {
        problems.push("refusal-row-static-scan-is-self-contained".to_string());
    }
    match refusal_csv {
        None => problems.push("refusal-missing-from-evidence-refusals-csv".to_string()),
        Some(map) => {
            let helper = map.get("helper").map(|s| s.trim()).unwrap_or("");
            if !helper.is_empty() && !static_names.is_empty() && !static_names.contains(helper) {
                problems.push(format!("refusal-csv-helper-not-in-static-scan:{helper}"));
            }
            let disposition = map.get("disposition").map(|s| s.trim()).unwrap_or("");
            if disposition != "refused" {
                problems.push("refusal-csv-disposition-not-refused".to_string());
            }
        }
    }
    let detail = PValue::obj(vec![
        ("reason", reason_value),
        ("evidence_refusals", evidence_refusals),
        (
            "unbound_observed",
            PValue::Arr(observed.into_iter().map(PValue::Str).collect()),
        ),
    ]);
    (problems, detail)
}

pub fn collect_rows(paths: &ReplayPaths, symbols: &BTreeSet<String>) -> Result<PValue, String> {
    let coverage_bytes = fs::read(&paths.coverage).map_err(|error| error.to_string())?;
    let coverage_text = String::from_utf8(coverage_bytes).map_err(|error| error.to_string())?;
    let coverage_rows = csv::parse_dicts(&coverage_text)?;
    let mut accepted: Vec<String> = Vec::new();
    for row in &coverage_rows {
        if row.get("status").map(String::as_str) == Some("official_accepted") {
            if let Some(task) = row.get("task") {
                accepted.push(task.clone());
            }
        }
    }
    accepted.sort();
    let expected = load_csv_by_task(&paths.expected)?;
    let artifacts = load_csv_by_task(&paths.artifacts)?;
    let refusals_csv = load_csv_by_task(&paths.refusals_csv)?;
    let mut scanner_committed: BTreeMap<String, PValue> = BTreeMap::new();
    if paths.scanner_report.is_file() {
        let doc = sealed_common_read_pv(&paths.scanner_report)?;
        if let Some(rows) = doc.get("rows").and_then(PValue::as_arr) {
            for row in rows {
                if let Some(task) = row.get_str("task") {
                    if !task.is_empty() {
                        scanner_committed.insert(task.to_string(), row.clone());
                    }
                }
            }
        }
    }
    let mut rows: Vec<PValue> = Vec::new();
    for task in &accepted {
        let arch = task.split('.').next().unwrap_or("");
        let theorem = task.rsplit('.').next().unwrap_or("");
        let dir = observation_dir(paths, task);
        let answer_path = dir.join("answer.fed");
        let statement_path = dir.join("statement.txt");
        let answer_sha = sha256_file(&answer_path)?;
        let statement_sha = sha256_file(&statement_path)?;
        let answer_text = read_text(&answer_path).unwrap_or_default();
        let query_text = read_text(&statement_path).unwrap_or_default();
        let mut static_row = static_scan_row(task, &answer_text, &query_text, symbols);
        if let Some(committed) = scanner_committed.get(task) {
            let committed_names: Vec<String> = committed
                .get_arr("unbound_identifiers")
                .map(|items| {
                    items
                        .iter()
                        .filter_map(|item| item.get_str("name").map(str::to_string))
                        .collect()
                })
                .unwrap_or_default();
            let mut committed_sorted = committed_names;
            committed_sorted.sort();
            let static_names: Vec<String> = static_row
                .get_arr("unbound_identifiers")
                .map(|items| {
                    items
                        .iter()
                        .filter_map(PValue::as_str)
                        .map(str::to_string)
                        .collect()
                })
                .unwrap_or_default();
            let mut static_sorted = static_names;
            static_sorted.sort();
            let matches = committed.get_str("status") == static_row.get_str("status")
                && committed_sorted == static_sorted
                && committed.get_str("answer_sha256") == Some(answer_sha.as_str())
                && committed.get_str("query_sha256") == Some(statement_sha.as_str());
            static_row.set("matches_committed_report", PValue::Bool(matches));
        }
        let expected_sha = expected
            .get(task)
            .and_then(|row| row.get("expected_statement_sha256"))
            .cloned()
            .unwrap_or_default()
            .to_lowercase();
        let artifact_row = artifacts.get(task);
        let object_path_raw = artifact_row
            .and_then(|row| row.get("object_path"))
            .cloned()
            .unwrap_or_default();
        let object_path = if object_path_raw.is_empty() {
            None
        } else {
            Some(resolve_path(&paths.root, &object_path_raw))
        };
        let object_present = object_path.as_ref().map(|p| p.is_file()).unwrap_or(false);
        let object_actual_sha = if object_present {
            sha256_file(object_path.as_ref().unwrap())?
        } else {
            String::new()
        };
        let object_recorded_sha = artifact_row
            .and_then(|row| row.get("object_sha256"))
            .cloned()
            .unwrap_or_default()
            .to_lowercase();
        let slashed = format!("/{object_path_raw}");
        let object_ok = object_present
            && object_actual_sha == object_recorded_sha
            && !slashed.contains("/proofs/")
            && !slashed.contains("/ml_files/")
            && !slashed.contains("/toplevel-thms/");

        let observation_path = dir.join("observation.json");
        let refusal_path = dir.join("refusal.json");
        let mut evidence = if observation_path.is_file() {
            let record = sealed_common_read_pv(&observation_path)?;
            let (problems, archive) = verify_observation(
                paths,
                task,
                &record,
                &answer_sha,
                &statement_sha,
                &expected_sha,
                &object_recorded_sha,
            );
            let status = if problems.is_empty() {
                "pass"
            } else {
                "invalid"
            };
            let identity = section(&record, "observation")
                .and_then(|v| v.get("identity"))
                .cloned()
                .unwrap_or(PValue::Null);
            let transcript_sha = section(&record, "transcript")
                .and_then(|v| v.get("sha256"))
                .cloned()
                .unwrap_or(PValue::Null);
            PValue::obj(vec![
                ("source", PValue::Str("observation".into())),
                ("status", PValue::Str(status.into())),
                (
                    "problems",
                    PValue::Arr(problems.into_iter().map(PValue::Str).collect()),
                ),
                (
                    "stale_refusal_present",
                    PValue::Bool(refusal_path.is_file()),
                ),
                ("exposure", optional_value(record.get("exposure"))),
                ("identity", identity),
                ("transcript_sha256", transcript_sha),
                ("archive", archive),
            ])
        } else if refusal_path.is_file() {
            let refusal = sealed_common_read_pv(&refusal_path)?;
            let (problems, detail) =
                verify_refusal(task, &refusal, &static_row, refusals_csv.get(task));
            let status = if problems.is_empty() {
                "fail"
            } else {
                "invalid"
            };
            let mut members = vec![
                ("source".to_string(), PValue::Str("refusal".into())),
                ("status".to_string(), PValue::Str(status.into())),
                (
                    "problems".to_string(),
                    PValue::Arr(problems.into_iter().map(PValue::Str).collect()),
                ),
            ];
            if let PValue::Obj(inner) = detail {
                members.extend(inner);
            }
            PValue::Obj(members)
        } else {
            PValue::obj(vec![
                ("source", PValue::Str("none".into())),
                ("status", PValue::Str("none".into())),
                (
                    "problems",
                    PValue::Arr(vec![PValue::Str(
                        "no-committed-observation-or-refusal".into(),
                    )]),
                ),
            ])
        };
        if !object_ok {
            if evidence.get_str("status") == Some("pass") {
                evidence.set("status", PValue::Str("invalid".into()));
            }
            if let Some(PValue::Arr(problems)) = evidence.get_mut("problems") {
                problems.push(PValue::Str("object-binding-unavailable-or-mismatch".into()));
            }
        }
        if static_row.get_str("status") == Some("unbound")
            && evidence.get_str("status") == Some("pass")
        {
            evidence.set("status", PValue::Str("invalid".into()));
            if let Some(PValue::Arr(problems)) = evidence.get_mut("problems") {
                problems.push(PValue::Str(
                    "unbound-static-scan-with-passing-observation".into(),
                ));
            }
        }
        let evidence_source = evidence.get_str("source").unwrap_or("none");
        let evidence_status = evidence.get_str("status").unwrap_or("");
        let replay_status = if evidence_source != "none" {
            "evidence-derived"
        } else {
            "unrun"
        };
        let replay_result = match evidence_status {
            "pass" => "pass",
            "fail" => "fail",
            "invalid" => "invalid",
            _ => "unrun",
        };
        let answer_bytes = answer_path.metadata().map(|m| m.len()).unwrap_or(0) as i64;
        let statement_bytes = statement_path.metadata().map(|m| m.len()).unwrap_or(0) as i64;
        rows.push(PValue::obj(vec![
            ("task", PValue::Str(task.clone())),
            ("arch", PValue::Str(arch.to_string())),
            ("theorem", PValue::Str(theorem.to_string())),
            (
                "answer",
                PValue::obj(vec![
                    ("path", PValue::Str(rel_path(&paths.root, &answer_path))),
                    ("sha256", PValue::Str(answer_sha)),
                    ("bytes", PValue::Int(answer_bytes)),
                ]),
            ),
            (
                "query",
                PValue::obj(vec![
                    ("path", PValue::Str(rel_path(&paths.root, &statement_path))),
                    ("sha256", PValue::Str(statement_sha)),
                    ("bytes", PValue::Int(statement_bytes)),
                ]),
            ),
            (
                "object",
                PValue::obj(vec![
                    ("path", PValue::Str(object_path_raw)),
                    ("recorded_sha256", PValue::Str(object_recorded_sha)),
                    ("actual_sha256", PValue::Str(object_actual_sha)),
                    ("present", PValue::Bool(object_present)),
                    ("matches", PValue::Bool(object_ok)),
                ]),
            ),
            ("expected_statement_sha256", PValue::Str(expected_sha)),
            ("static_scan", static_row),
            ("evidence", evidence),
            (
                "replay",
                PValue::obj(vec![
                    ("status", PValue::Str(replay_status.into())),
                    ("result", PValue::Str(replay_result.into())),
                    ("blocker", PValue::Str(String::new())),
                ]),
            ),
        ]));
    }
    let coverage_sha = sha256_file(&paths.coverage)?;
    let allowlist_sha = sha256_file(&paths.root.join(asc::ALLOWLIST_REL))?;
    Ok(PValue::obj(vec![
        ("schema", PValue::Str(SCHEMA.into())),
        ("coverage_sha256", PValue::Str(coverage_sha)),
        ("allowlist_sha256", PValue::Str(allowlist_sha)),
        ("rows", PValue::Arr(rows)),
    ]))
}

fn sealed_common_read_pv(path: &Path) -> Result<PValue, String> {
    let bytes = fs::read(path).map_err(|error| error.to_string())?;
    let doc = json::parse_exact(&bytes)?;
    Ok(PValue::from_json(&doc))
}

pub fn verify_replay_manifest(
    task: &str,
    text: &str,
    answer_sha: &str,
    statement_sha: &str,
    expected_sha: &str,
    object_sha: &str,
) -> (Vec<String>, PValue) {
    let mut problems: Vec<String> = Vec::new();
    if let Err(message) = reuse_guard::refuse_text("self_containment_replay manifest", text) {
        problems.push(message);
    }
    let theorem = task.rsplit('.').next().unwrap_or("");
    if !text.contains("mode=sealed") {
        problems.push("replay-not-sealed-mode".to_string());
    }
    let upstream = manifest_last(text, "upstream_proof");
    let upstream_ok = upstream
        .as_deref()
        .map(|value| value.contains("reachable=no") && value.contains("read=no"))
        .unwrap_or(false);
    if !upstream_ok {
        problems.push("replay-upstream-proof-not-absent".to_string());
    }
    if !text.contains("library_trust_guard:") || !text.contains("no-preloaded-image-marker") {
        problems.push("replay-preloaded-image-guard-not-shown".to_string());
    }
    if !text.contains("verdict=allow") {
        problems.push("replay-library-guard-not-allow".to_string());
    }
    if text.contains("--allow-preloaded-image-dev-corpus") {
        problems.push("replay-preloaded-image-opt-in-present".to_string());
    }
    for (name, expected_value) in [
        ("answer_fed", answer_sha),
        ("object", object_sha),
        ("statement", statement_sha),
    ] {
        let (_path, digest) = manifest_path_sha(manifest_last(text, name).as_deref());
        if digest.as_deref() != Some(expected_value) {
            problems.push(format!("replay-manifest-{name}-sha-mismatch"));
        }
    }
    if manifest_last(text, "expected_statement_sha256").as_deref() != Some(expected_sha) {
        problems.push("replay-manifest-expected-statement-mismatch".to_string());
    }
    if manifest_last(text, "expected_object_sha256").as_deref() != Some(object_sha) {
        problems.push("replay-manifest-expected-object-mismatch".to_string());
    }
    let checked = parse_checked_verdict(text);
    if !check_checked_verdict_fields(
        &checked,
        task,
        theorem,
        answer_sha,
        expected_sha,
        object_sha,
    ) {
        problems.push("replay-checked-verdict-mismatch".to_string());
    }
    if !has_checked_line(text) {
        problems.push("replay-sealed-checked-line-missing".to_string());
    }
    let parsed = parse_verdict_fields(text);
    let parsed_ok = parsed.get("status").map(String::as_str) == Some("checked")
        && parsed.get("theorem").map(String::as_str) == Some(theorem)
        && parsed.get("conclusion_sha256").map(String::as_str) == Some(expected_sha)
        && parsed.get("object_sha256").map(String::as_str) == Some(object_sha)
        && parsed.get("hyp").map(String::as_str) == Some("0")
        && parsed.get("frees").map(String::as_str) == Some("0")
        && parsed.get("axiom_mask").map(String::as_str) == Some("1,2,3");
    if !parsed_ok {
        problems.push("replay-transcript-verdict-mismatch".to_string());
    }
    let checked_obj = PValue::Obj(
        checked
            .iter()
            .map(|(k, v)| (k.clone(), PValue::Str(v.clone())))
            .collect(),
    );
    let manifest_obj = PValue::obj(vec![
        (
            "object",
            optional_string(manifest_last(text, "object").as_deref()),
        ),
        (
            "statement",
            optional_string(manifest_last(text, "statement").as_deref()),
        ),
        (
            "answer_fed",
            optional_string(manifest_last(text, "answer_fed").as_deref()),
        ),
        (
            "expected_statement_sha256",
            optional_string(manifest_last(text, "expected_statement_sha256").as_deref()),
        ),
        (
            "expected_object_sha256",
            optional_string(manifest_last(text, "expected_object_sha256").as_deref()),
        ),
    ]);
    let detail = PValue::obj(vec![
        ("mode_sealed", PValue::Bool(text.contains("mode=sealed"))),
        ("upstream_proof", optional_string(upstream.as_deref())),
        (
            "preloaded_image_guard",
            PValue::Bool(
                text.contains("no-preloaded-image-marker")
                    && !text.contains("--allow-preloaded-image-dev-corpus"),
            ),
        ),
        (
            "library",
            optional_string(manifest_last(text, "library").as_deref()),
        ),
        (
            "library_source",
            optional_string(manifest_last(text, "library_source").as_deref()),
        ),
        ("checked_verdict", checked_obj),
        ("manifest", manifest_obj),
    ]);
    (problems, detail)
}

pub fn check_checked_verdict_fields(
    fields: &BTreeMap<String, String>,
    task: &str,
    theorem: &str,
    answer_sha: &str,
    expected_sha: &str,
    object_sha: &str,
) -> bool {
    fields.get("theorem").map(String::as_str) == Some(theorem)
        && fields.get("conclusion_sha256").map(String::as_str) == Some(expected_sha)
        && fields.get("answer_sha256").map(String::as_str) == Some(answer_sha)
        && fields.get("object_sha256").map(String::as_str) == Some(object_sha)
        && fields.get("hyp").map(String::as_str) == Some("0")
        && fields.get("frees").map(String::as_str) == Some("0")
        && fields.get("mask").map(String::as_str) == Some("1,2,3")
        && fields.get("source").map(String::as_str) == Some(task)
}

#[derive(Debug, Clone)]
struct CapPeak {
    group: String,
    rc: i64,
    sampled_group_peak_rss_kb: i64,
    max_process_vmhwm_kb: i64,
    elapsed_s: f64,
}

impl CapPeak {
    fn to_pvalue(&self) -> PValue {
        PValue::obj(vec![
            ("group", PValue::Str(self.group.clone())),
            ("rc", PValue::Int(self.rc)),
            (
                "sampled_group_peak_rss_kb",
                PValue::Int(self.sampled_group_peak_rss_kb),
            ),
            (
                "max_process_vmhwm_kb",
                PValue::Int(self.max_process_vmhwm_kb),
            ),
            ("elapsed_s", PValue::Float(self.elapsed_s)),
        ])
    }
}

fn parse_cap_peaks(text: &str) -> Vec<CapPeak> {
    let prefix = "cap.sh: group=";
    let mut peaks = Vec::new();
    let mut pos = 0usize;
    while let Some(rel) = text[pos..].find(prefix) {
        let start = pos + rel;
        let mut rest = &text[start + prefix.len()..];
        let parse_token = |rest: &mut &str| -> Option<String> {
            let trimmed = rest.trim_start();
            if trimmed.is_empty() {
                return None;
            }
            let end = trimmed.find(char::is_whitespace).unwrap_or(trimmed.len());
            let token = trimmed[..end].to_string();
            *rest = &trimmed[end..];
            Some(token)
        };
        let group = match parse_token(&mut rest) {
            Some(token) => token,
            None => {
                pos = start + prefix.len();
                continue;
            }
        };
        let expected = [
            "rc=",
            " sampled_group_peak_rss_kb=",
            " max_process_vmhwm_kb=",
            " elapsed_s=",
        ];
        let mut values: Vec<String> = Vec::new();
        let mut ok = true;
        for (idx, marker) in expected.iter().enumerate() {
            let trimmed = if idx == 0 { rest } else { rest };
            if idx == 0 {
                if let Some(stripped) = trimmed.strip_prefix(" rc=") {
                    rest = stripped;
                } else {
                    ok = false;
                    break;
                }
            } else if let Some(stripped) = trimmed.strip_prefix(marker) {
                rest = stripped;
            } else {
                ok = false;
                break;
            }
            let token = match parse_token(&mut rest) {
                Some(token) => token,
                None => {
                    ok = false;
                    break;
                }
            };
            values.push(token);
        }
        if !ok || values.len() != 4 {
            pos = start + prefix.len();
            continue;
        }
        let rc = match values[0].parse::<i64>() {
            Ok(v) if values[0].chars().all(|c| c.is_ascii_digit() || c == '-') => v,
            _ => {
                pos = start + prefix.len();
                continue;
            }
        };
        let sampled = match values[1].chars().all(|c| c.is_ascii_digit()) {
            true => values[1].parse::<i64>().ok(),
            false => None,
        };
        let hwm = match values[2].chars().all(|c| c.is_ascii_digit()) {
            true => values[2].parse::<i64>().ok(),
            false => None,
        };
        let elapsed = values[3]
            .chars()
            .all(|c| c.is_ascii_digit() || c == '.')
            .then(|| values[3].parse::<f64>().ok())
            .flatten();
        let (Some(sampled), Some(hwm), Some(elapsed)) = (sampled, hwm, elapsed) else {
            pos = start + prefix.len();
            continue;
        };
        peaks.push(CapPeak {
            group,
            rc,
            sampled_group_peak_rss_kb: sampled,
            max_process_vmhwm_kb: hwm,
            elapsed_s: elapsed,
        });
        let consumed = text[start..].len() - rest.len();
        pos = start + consumed.max(prefix.len());
    }
    peaks
}

enum ReplayCapture {
    Completed {
        code: i32,
        stdout: Vec<u8>,
        stderr: Vec<u8>,
    },
    Timeout {
        stdout: Vec<u8>,
        stderr: Vec<u8>,
    },
    SpawnError(String),
}

fn run_replay_command(argv: &[String], cwd: &Path, timeout_s: i64) -> ReplayCapture {
    let mut command = Command::new(&argv[0]);
    command
        .args(&argv[1..])
        .current_dir(cwd)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        // SAFETY: setsid is async-signal-safe and only changes the child session.
        unsafe {
            command.pre_exec(|| {
                if libc::setsid() == -1 {
                    Err(std::io::Error::last_os_error())
                } else {
                    Ok(())
                }
            });
        }
    }
    let mut child = match command.spawn() {
        Ok(child) => child,
        Err(error) => return ReplayCapture::SpawnError(error.to_string()),
    };
    let pid = child.id();
    let mut out_pipe = child.stdout.take();
    let mut err_pipe = child.stderr.take();
    let out_handle = std::thread::spawn(move || {
        let mut buf = Vec::new();
        if let Some(pipe) = out_pipe.as_mut() {
            let _ = pipe.read_to_end(&mut buf);
        }
        buf
    });
    let err_handle = std::thread::spawn(move || {
        let mut buf = Vec::new();
        if let Some(pipe) = err_pipe.as_mut() {
            let _ = pipe.read_to_end(&mut buf);
        }
        buf
    });
    let deadline = Some(Instant::now() + std::time::Duration::from_secs(timeout_s as u64));
    let mut status = None;
    let mut timed_out = false;
    loop {
        match child.try_wait() {
            Ok(Some(exited)) => {
                status = Some(exited);
                break;
            }
            Ok(None) => {
                if let Some(deadline) = deadline {
                    if Instant::now() >= deadline {
                        timed_out = true;
                        break;
                    }
                }
                std::thread::sleep(std::time::Duration::from_millis(10));
            }
            Err(error) => {
                let _ = child.kill();
                let _ = child.wait();
                let stdout = out_handle.join().unwrap_or_default();
                let stderr = err_handle.join().unwrap_or_default();
                return ReplayCapture::SpawnError(format!(
                    "{error} (stdout={} stderr={})",
                    stdout.len(),
                    stderr.len()
                ));
            }
        }
    }
    if timed_out {
        #[cfg(unix)]
        unsafe {
            libc::kill(-(pid as i32), libc::SIGKILL);
        }
        let _ = child.kill();
        let _ = child.wait();
        let stdout = out_handle.join().unwrap_or_default();
        let stderr = err_handle.join().unwrap_or_default();
        return ReplayCapture::Timeout { stdout, stderr };
    }
    let stdout = out_handle.join().unwrap_or_default();
    let stderr = err_handle.join().unwrap_or_default();
    let status = status.unwrap();
    #[cfg(unix)]
    let code = {
        use std::os::unix::process::ExitStatusExt;
        if let Some(signal) = status.signal() {
            -signal
        } else {
            status.code().unwrap_or(1)
        }
    };
    #[cfg(not(unix))]
    let code = status.code().unwrap_or(1);
    ReplayCapture::Completed {
        code,
        stdout,
        stderr,
    }
}

fn tail_lines(text: &str, count: usize) -> String {
    let trimmed = text.trim();
    let lines: Vec<&str> = trimmed.lines().collect();
    let start = lines.len().saturating_sub(count);
    lines[start..].join("\n")
}

fn round3(value: f64) -> f64 {
    (value * 1000.0).round() / 1000.0
}

pub fn replay_one(
    paths: &ReplayPaths,
    task: &str,
    row: &PValue,
    cap: &str,
    timeout: i64,
) -> Result<PValue, String> {
    let arch = row.get_str("arch").unwrap_or("");
    let answer_path = resolve_path(
        &paths.root,
        row.get("answer")
            .and_then(|v| v.get_str("path"))
            .unwrap_or(""),
    );
    let statement_path = resolve_path(
        &paths.root,
        row.get("query")
            .and_then(|v| v.get_str("path"))
            .unwrap_or(""),
    );
    let workdir = paths.work_root.join(slug(task));
    if workdir.exists() {
        fs::remove_dir_all(&workdir).map_err(|error| error.to_string())?;
    }
    fs::create_dir_all(&workdir).map_err(|error| error.to_string())?;
    let mut command: Vec<String> = vec![
        paths.sealed_capture.to_string_lossy().into_owned(),
        "--task".into(),
        task.to_string(),
        "--arch".into(),
        arch.to_string(),
        "--statement".into(),
        statement_path.to_string_lossy().into_owned(),
        "--library-dir".into(),
        paths.library_dir.to_string_lossy().into_owned(),
        "--answer".into(),
        answer_path.to_string_lossy().into_owned(),
        "--cap".into(),
        cap.to_string(),
        "--timeout".into(),
        timeout.to_string(),
        "--workdir".into(),
        workdir.to_string_lossy().into_owned(),
    ];
    let extra = helper_module(task);
    if let Some(extra) = extra {
        command.push("--extra-module".into());
        command.push(extra.to_string());
    }
    let (free_lines, available) = free_g();
    let exposure_before = exposure_lines(paths);
    let started = Instant::now();
    let mut timed_out = false;
    let cap_gb_value = cap_gb(cap)?;
    let (rc, log_text, blocker) = if available.is_none() || available.unwrap() < 3 * cap_gb_value {
        let available_text = available
            .map(|v| v.to_string())
            .unwrap_or_else(|| "None".to_string());
        (
            None,
            String::new(),
            format!(
                "insufficient-memory:available={available_text}G:cap={cap}:need>={}G",
                3 * cap_gb_value
            ),
        )
    } else {
        match run_replay_command(&command, &paths.root, timeout + 300) {
            ReplayCapture::SpawnError(error) => {
                return Err(format!("cannot run sealed capture: {error}"))
            }
            ReplayCapture::Completed {
                code,
                stdout,
                stderr,
            } => {
                let mut bytes = stdout;
                bytes.extend_from_slice(&stderr);
                (
                    Some(code),
                    String::from_utf8_lossy(&bytes).into_owned(),
                    String::new(),
                )
            }
            ReplayCapture::Timeout { stdout, stderr } => {
                timed_out = true;
                let mut bytes = stdout;
                bytes.extend_from_slice(&stderr);
                (
                    Some(124),
                    String::from_utf8_lossy(&bytes).into_owned(),
                    String::new(),
                )
            }
        }
    };
    let elapsed = started.elapsed().as_secs_f64();
    let exposure_after = exposure_lines(paths);
    let (free_after, available_after) = free_g();
    fs::create_dir_all(&paths.logs_dir).map_err(|error| error.to_string())?;
    let log_raw = log_text.as_bytes();
    let log_gz = eu::gzip_compress9(log_raw)?;
    let log_path = paths.logs_dir.join(format!("{}.log.gz", slug(task)));
    fs::write(&log_path, &log_gz).map_err(|error| error.to_string())?;

    let peaks = parse_cap_peaks(&log_text);
    let last_peak = peaks.last().cloned();
    let answer_sha = row
        .get("answer")
        .and_then(|v| v.get_str("sha256"))
        .unwrap_or("");
    let query_sha = row
        .get("query")
        .and_then(|v| v.get_str("sha256"))
        .unwrap_or("");
    let expected_sha = row.get_str("expected_statement_sha256").unwrap_or("");
    let object_sha = row
        .get("object")
        .and_then(|v| v.get_str("actual_sha256"))
        .unwrap_or("");
    let (manifest_problems, manifest_detail) = verify_replay_manifest(
        task,
        &log_text,
        answer_sha,
        query_sha,
        expected_sha,
        object_sha,
    );
    let unbound_names: Vec<String> = {
        let mut set: BTreeSet<String> = BTreeSet::new();
        for name in unbound_names_in(&log_text) {
            set.insert(name);
        }
        set.into_iter().collect()
    };
    let rc_zero = rc == Some(0);
    let (result, failure_class) = if !blocker.is_empty() {
        ("blocked", "blocked")
    } else if timed_out || log_text.contains("cap.sh: TIMEOUT") {
        ("timeout", "timeout")
    } else if !rc_zero && !unbound_names.is_empty() {
        ("unbound", "unbound-proof-local")
    } else if !rc_zero
        && (log_text.contains("Out_of_memory")
            || log_text.contains("Cannot allocate memory")
            || log_text.contains("Fatal error: exception Out_of_memory"))
    {
        ("capped", "memory-cap")
    } else if rc_zero && manifest_problems.is_empty() {
        ("pass", "")
    } else if rc_zero {
        ("fail", "verification-mismatch")
    } else {
        ("fail", "capture-failed")
    };
    let tail = tail_lines(&log_text, 8);
    let failure_detail = if result == "pass" {
        String::new()
    } else {
        tail
    };
    let peak_value = match &last_peak {
        Some(peak) => peak.to_pvalue(),
        None => PValue::Null,
    };
    let log_info = PValue::obj(vec![
        ("path", PValue::Str(rel_path(&paths.root, &log_path))),
        ("bytes_compressed", PValue::Int(log_gz.len() as i64)),
        ("sha256_compressed", PValue::Str(sha256_bytes(&log_gz))),
        ("bytes_uncompressed", PValue::Int(log_raw.len() as i64)),
        ("sha256_uncompressed", PValue::Str(sha256_bytes(log_raw))),
    ]);
    Ok(PValue::obj(vec![
        ("status", PValue::Str("replay-verified".into())),
        ("result", PValue::Str(result.into())),
        ("failure_class", PValue::Str(failure_class.into())),
        ("failure_detail", PValue::Str(failure_detail)),
        ("blocker", PValue::Str(blocker)),
        (
            "command",
            PValue::Arr(command.into_iter().map(PValue::Str).collect()),
        ),
        ("extra_module", optional_string(extra)),
        ("cap", PValue::Str(cap.to_string())),
        ("timeout_s", PValue::Int(timeout)),
        (
            "free_g_before",
            PValue::Arr(free_lines.into_iter().map(PValue::Str).collect()),
        ),
        (
            "available_g_before",
            match available {
                Some(v) => PValue::Int(v),
                None => PValue::Null,
            },
        ),
        (
            "free_g_after",
            PValue::Arr(free_after.into_iter().map(PValue::Str).collect()),
        ),
        (
            "available_g_after",
            match available_after {
                Some(v) => PValue::Int(v),
                None => PValue::Null,
            },
        ),
        ("exposure_lines_before", PValue::Int(exposure_before as i64)),
        ("exposure_lines_after", PValue::Int(exposure_after as i64)),
        (
            "exposure_log_unchanged",
            PValue::Bool(exposure_before == exposure_after),
        ),
        ("elapsed_s", PValue::Float(round3(elapsed))),
        (
            "returncode",
            match rc {
                Some(v) => PValue::Int(v as i64),
                None => PValue::Null,
            },
        ),
        ("timed_out", PValue::Bool(timed_out)),
        (
            "unbound_names",
            PValue::Arr(unbound_names.into_iter().map(PValue::Str).collect()),
        ),
        (
            "cap_runs",
            PValue::Arr(peaks.iter().map(CapPeak::to_pvalue).collect()),
        ),
        ("peak", peak_value),
        ("manifest_verification", manifest_detail),
        (
            "manifest_problems",
            PValue::Arr(manifest_problems.into_iter().map(PValue::Str).collect()),
        ),
        ("log", log_info),
    ]))
}

fn count_where(rows: &[PValue], predicate: impl Fn(&PValue) -> bool) -> i64 {
    rows.iter().filter(|row| predicate(row)).count() as i64
}

pub fn apply_outcomes(doc: &mut PValue) {
    let rows: Vec<PValue> = doc
        .get("rows")
        .and_then(PValue::as_arr)
        .map(|items| items.to_vec())
        .unwrap_or_default();
    let summary = PValue::obj(vec![
        ("accepted_rows", PValue::Int(rows.len() as i64)),
        (
            "static_scanned_rows",
            PValue::Int(count_where(&rows, |r| {
                r.get("static_scan").and_then(|s| s.get_str("status")) != Some("none")
            })),
        ),
        (
            "static_self_contained_rows",
            PValue::Int(count_where(&rows, |r| {
                r.get("static_scan").and_then(|s| s.get_str("status")) == Some("self_contained")
            })),
        ),
        (
            "static_unbound_rows",
            PValue::Int(count_where(&rows, |r| {
                r.get("static_scan").and_then(|s| s.get_str("status")) == Some("unbound")
            })),
        ),
        (
            "static_committed_report_matches",
            PValue::Int(count_where(&rows, |r| {
                pv_truthy(
                    r.get("static_scan")
                        .and_then(|s| s.get("matches_committed_report")),
                )
            })),
        ),
        (
            "evidence_observation_pass_rows",
            PValue::Int(count_where(&rows, |r| {
                let e = r.get("evidence");
                e.and_then(|v| v.get_str("source")) == Some("observation")
                    && e.and_then(|v| v.get_str("status")) == Some("pass")
            })),
        ),
        (
            "evidence_refusal_fail_rows",
            PValue::Int(count_where(&rows, |r| {
                let e = r.get("evidence");
                e.and_then(|v| v.get_str("source")) == Some("refusal")
                    && e.and_then(|v| v.get_str("status")) == Some("fail")
            })),
        ),
        (
            "evidence_invalid_rows",
            PValue::Int(count_where(&rows, |r| {
                r.get("evidence").and_then(|v| v.get_str("status")) == Some("invalid")
            })),
        ),
        (
            "evidence_none_rows",
            PValue::Int(count_where(&rows, |r| {
                r.get("evidence").and_then(|v| v.get_str("status")) == Some("none")
            })),
        ),
        (
            "replay_verified_rows",
            PValue::Int(count_where(&rows, |r| {
                r.get("replay").and_then(|v| v.get_str("status")) == Some("replay-verified")
            })),
        ),
        (
            "replay_verified_pass_rows",
            PValue::Int(count_where(&rows, |r| {
                let replay = r.get("replay");
                replay.and_then(|v| v.get_str("status")) == Some("replay-verified")
                    && replay.and_then(|v| v.get_str("result")) == Some("pass")
            })),
        ),
        (
            "replay_verified_fail_rows",
            PValue::Int(count_where(&rows, |r| {
                let replay = r.get("replay");
                let result = replay.and_then(|v| v.get_str("result"));
                replay.and_then(|v| v.get_str("status")) == Some("replay-verified")
                    && result != Some("pass")
                    && result != Some("blocked")
            })),
        ),
        (
            "replay_verified_blocked_rows",
            PValue::Int(count_where(&rows, |r| {
                let replay = r.get("replay");
                replay.and_then(|v| v.get_str("status")) == Some("replay-verified")
                    && replay.and_then(|v| v.get_str("result")) == Some("blocked")
            })),
        ),
        (
            "evidence_derived_rows",
            PValue::Int(count_where(&rows, |r| {
                r.get("replay").and_then(|v| v.get_str("status")) == Some("evidence-derived")
            })),
        ),
        (
            "unrun_rows",
            PValue::Int(count_where(&rows, |r| {
                r.get("replay").and_then(|v| v.get_str("status")) == Some("unrun")
            })),
        ),
        (
            "overall_pass_rows",
            PValue::Int(count_where(&rows, |r| {
                let replay = r.get("replay");
                let replay_status = replay.and_then(|v| v.get_str("status"));
                let evidence_status = r.get("evidence").and_then(|v| v.get_str("status"));
                (replay_status == Some("replay-verified")
                    && replay.and_then(|v| v.get_str("result")) == Some("pass"))
                    || (replay_status != Some("replay-verified") && evidence_status == Some("pass"))
            })),
        ),
        (
            "overall_fail_rows",
            PValue::Int(count_where(&rows, |r| {
                let replay = r.get("replay");
                let replay_status = replay.and_then(|v| v.get_str("status"));
                let result = replay.and_then(|v| v.get_str("result"));
                let evidence_status = r.get("evidence").and_then(|v| v.get_str("status"));
                (replay_status == Some("replay-verified")
                    && result != Some("pass")
                    && result != Some("blocked"))
                    || (replay_status != Some("replay-verified")
                        && (evidence_status == Some("fail") || evidence_status == Some("invalid")))
            })),
        ),
    ]);
    let mut unbound_review = Vec::new();
    for row in &rows {
        let static_scan = row.get("static_scan");
        if static_scan.and_then(|s| s.get_str("status")) != Some("unbound") {
            continue;
        }
        let evidence = row.get("evidence");
        let evidence_refusals = evidence
            .and_then(|e| e.get("evidence_refusals"))
            .filter(|v| pv_truthy(Some(v)));
        let get_field = |key: &str| -> PValue {
            evidence_refusals
                .and_then(|v| v.get(key))
                .cloned()
                .unwrap_or_else(|| PValue::Str(String::new()))
        };
        let refusal_reason = evidence
            .and_then(|e| e.get("reason"))
            .cloned()
            .unwrap_or_else(|| PValue::Str(String::new()));
        unbound_review.push(PValue::obj(vec![
            ("task", row.get("task").cloned().unwrap_or(PValue::Null)),
            (
                "unbound_identifiers",
                static_scan
                    .and_then(|s| s.get("unbound_identifiers"))
                    .cloned()
                    .unwrap_or_else(|| PValue::Arr(Vec::new())),
            ),
            (
                "answer_sha256",
                row.get("answer")
                    .and_then(|v| v.get("sha256"))
                    .cloned()
                    .unwrap_or(PValue::Null),
            ),
            (
                "query_sha256",
                row.get("query")
                    .and_then(|v| v.get("sha256"))
                    .cloned()
                    .unwrap_or(PValue::Null),
            ),
            (
                "object_sha256",
                row.get("object")
                    .and_then(|v| v.get("recorded_sha256"))
                    .cloned()
                    .unwrap_or(PValue::Null),
            ),
            (
                "evidence_status",
                evidence
                    .and_then(|e| e.get("status"))
                    .cloned()
                    .unwrap_or(PValue::Null),
            ),
            ("refusal_reason", refusal_reason),
            ("evidence_refusals_helper", get_field("helper")),
            ("evidence_refusals_class", get_field("class")),
            ("evidence_refusals_disposition", get_field("disposition")),
            (
                "action",
                PValue::Str(
                    "repair-or-removal-review; not auto-deleted; coverage unchanged".into(),
                ),
            ),
        ]));
    }
    let mut verified_tasks: Vec<String> = rows
        .iter()
        .filter(|r| r.get("replay").and_then(|v| v.get_str("status")) == Some("replay-verified"))
        .filter_map(|r| r.get_str("task").map(str::to_string))
        .collect();
    verified_tasks.sort();
    doc.set("summary", summary);
    doc.set("unbound_review", PValue::Arr(unbound_review));
    doc.set(
        "replay_verified_rows",
        PValue::Arr(verified_tasks.into_iter().map(PValue::Str).collect()),
    );
}

fn summary_i64(doc: &PValue, key: &str) -> i64 {
    doc.get("summary")
        .and_then(|s| s.get(key))
        .and_then(PValue::as_i64)
        .unwrap_or(0)
}

pub fn render_markdown(doc: &PValue) -> String {
    let s = doc.get("summary").cloned().unwrap_or(PValue::Null);
    let mut lines: Vec<String> = Vec::new();
    lines.push("# No-prefix sealed replay and self-containment matrix (T11.118.2)".into());
    lines.push(String::new());
    lines.push(
        "Generated by `tools/self_containment_replay.py` from committed answer/query/".into(),
    );
    lines.push("object bytes, committed observations/refusals and real no-prefix sealed".into());
    lines.push("replays. No proof file is read.".into());
    lines.push(String::new());
    lines.push(format!(
        "- schema: `{}`",
        doc.get_str("schema").unwrap_or("")
    ));
    lines.push(format!(
        "- coverage sha256: `{}`",
        doc.get_str("coverage_sha256").unwrap_or("")
    ));
    lines.push(format!(
        "- allowlist sha256: `{}`",
        doc.get_str("allowlist_sha256").unwrap_or("")
    ));
    lines.push(format!(
        "- accepted rows: **{}**",
        s.get_i64("accepted_rows").unwrap_or(0)
    ));
    lines.push(format!(
        "- static scanner: self-contained **{}**, unbound **{}**, committed-report matches **{}**",
        s.get_i64("static_self_contained_rows").unwrap_or(0),
        s.get_i64("static_unbound_rows").unwrap_or(0),
        s.get_i64("static_committed_report_matches").unwrap_or(0)
    ));
    lines.push(format!(
        "- committed evidence: observation-pass **{}**, refusal-fail **{}**, invalid **{}**, none **{}**",
        s.get_i64("evidence_observation_pass_rows").unwrap_or(0),
        s.get_i64("evidence_refusal_fail_rows").unwrap_or(0),
        s.get_i64("evidence_invalid_rows").unwrap_or(0),
        s.get_i64("evidence_none_rows").unwrap_or(0)
    ));
    lines.push(format!(
        "- real replay: replay-verified **{}** (pass **{}**, fail/unbound **{}**, blocked **{}**), evidence-derived **{}**, unrun **{}**",
        s.get_i64("replay_verified_rows").unwrap_or(0),
        s.get_i64("replay_verified_pass_rows").unwrap_or(0),
        s.get_i64("replay_verified_fail_rows").unwrap_or(0),
        s.get_i64("replay_verified_blocked_rows").unwrap_or(0),
        s.get_i64("evidence_derived_rows").unwrap_or(0),
        s.get_i64("unrun_rows").unwrap_or(0)
    ));
    lines.push(format!(
        "- overall: pass **{}**, fail **{}**",
        s.get_i64("overall_pass_rows").unwrap_or(0),
        s.get_i64("overall_fail_rows").unwrap_or(0)
    ));
    lines.push(String::new());
    lines.push("## Replay runs (real no-prefix sealed captures)".into());
    lines.push(String::new());
    lines.push("| task | result | rc | elapsed s | cap | peak VmHWM kB | log sha256 |".into());
    lines.push("|---|---|---:|---:|---|---:|---|".into());
    if let Some(rows) = doc.get_arr("rows") {
        for row in rows {
            let replay = row.get("replay");
            if replay.and_then(|v| v.get_str("status")) != Some("replay-verified") {
                continue;
            }
            let replay = replay.unwrap();
            let peak = replay.get("peak").filter(|v| pv_truthy(Some(v)));
            let log_info = replay.get("log").filter(|v| pv_truthy(Some(v)));
            let result = replay.get_str("result").unwrap_or("");
            let rc = pv_for_fstring(replay.get("returncode"), "None");
            let elapsed = pv_for_fstring(replay.get("elapsed_s"), "None");
            let cap = pv_for_fstring(replay.get("cap"), "None");
            let hwm = pv_for_fstring(peak.and_then(|p| p.get("max_process_vmhwm_kb")), "—");
            let log_sha = pv_for_fstring(log_info.and_then(|l| l.get("sha256_compressed")), "—");
            lines.push(format!(
                "| `{}` | {result} | {rc} | {elapsed} | {cap} | {hwm} | `{log_sha}` |",
                row.get_str("task").unwrap_or("")
            ));
        }
    }
    lines.push(String::new());
    lines.push("## Static self-containment results".into());
    lines.push(String::new());
    lines.push("| status | rows |".into());
    lines.push("|---|---:|".into());
    lines.push(format!(
        "| self_contained | {} |",
        s.get_i64("static_self_contained_rows").unwrap_or(0)
    ));
    lines.push(format!(
        "| unbound | {} |",
        s.get_i64("static_unbound_rows").unwrap_or(0)
    ));
    lines.push(String::new());
    lines.push("## Unbound / failing rows for repair or removal review (not deleted)".into());
    lines.push(String::new());
    lines.push("| task | unbound identifiers | refusal evidence | action |".into());
    lines.push("|---|---|---|---|".into());
    if let Some(items) = doc.get_arr("unbound_review") {
        for item in items {
            let names = item
                .get_arr("unbound_identifiers")
                .map(|items| {
                    items
                        .iter()
                        .map(|n| format!("`{}`", pv_str_opt(Some(n))))
                        .collect::<Vec<_>>()
                        .join(", ")
                })
                .unwrap_or_default();
            lines.push(format!(
                "| `{}` | {names} | {} | {} |",
                item.get_str("task").unwrap_or(""),
                pv_for_fstring(item.get("evidence_status"), "None"),
                pv_for_fstring(item.get("action"), "None")
            ));
        }
    }
    lines.push(String::new());
    lines.push("## Per-row matrix".into());
    lines.push(String::new());
    lines.push(
        "| task | static | evidence | replay | result | answer sha256 | query sha256 | object sha256 |"
            .into(),
    );
    lines.push("|---|---|---|---|---|---|---|---|".into());
    if let Some(rows) = doc.get_arr("rows") {
        for row in rows {
            let static_status = row
                .get("static_scan")
                .and_then(|v| v.get_str("status"))
                .unwrap_or("");
            let evidence = row.get("evidence");
            let evidence_source = evidence.and_then(|v| v.get_str("source")).unwrap_or("");
            let evidence_status = evidence.and_then(|v| v.get_str("status")).unwrap_or("");
            let replay = row.get("replay");
            let replay_status = replay.and_then(|v| v.get_str("status")).unwrap_or("");
            let replay_result = replay.and_then(|v| v.get_str("result")).unwrap_or("");
            let answer_sha = row
                .get("answer")
                .and_then(|v| v.get_str("sha256"))
                .unwrap_or("");
            let query_sha = row
                .get("query")
                .and_then(|v| v.get_str("sha256"))
                .unwrap_or("");
            let object_sha = row
                .get("object")
                .and_then(|v| v.get_str("recorded_sha256"))
                .unwrap_or("");
            lines.push(format!(
                "| `{}` | {static_status} | {evidence_source}:{evidence_status} | {replay_status} | {replay_result} | `{answer_sha}` | `{query_sha}` | `{object_sha}` |",
                row.get_str("task").unwrap_or("")
            ));
        }
    }
    lines.push(String::new());
    lines.push("## Method and limits".into());
    lines.push(String::new());
    lines.push("- Static scan: `tools/answer_self_containment.py` over committed".into());
    lines.push("  `answer.fed` and `statement.txt`, against the committed allowlist.".into());
    lines
        .push("- Evidence-derived rows verify the committed `observation.json` capture log".into());
    lines.push(
        "  and transcript bytes, CheckedVerdict, manifest answer/query/object/expected".into(),
    );
    lines.push("  identities, sealed mode and `upstream_proof=... reachable=no read=no`;".into());
    lines.push("  refusal rows verify the committed sealed refusal's `Unbound value` name".into());
    lines.push("  against the static scan and `evidence-refusals.csv`.".into());
    lines.push("- Replay-verified rows were run sequentially through".into());
    lines.push("  `tools/sealed_capture.sh` with a fresh workdir, no prefix, no".into());
    lines.push("  `--allow-preloaded-image-dev-corpus`, proof tree locked, exposure log".into());
    lines.push("  count unchanged, and the recorded cap/timeout.".into());
    lines.push("- Rows outside the replay-verified subset remain evidence-derived from the".into());
    lines.push("  committed no-prefix sealed observation/refusal bytes; they were not".into());
    lines.push("  re-executed in this bounded audit.".into());
    lines.push(String::new());
    lines.join("\n")
}

pub fn build_report(
    paths: &ReplayPaths,
    replay_tasks: &[String],
    cap: &str,
    timeout: i64,
    symbols: Option<&BTreeSet<String>>,
) -> Result<PValue, String> {
    let loaded_symbols;
    let symbols = match symbols {
        Some(symbols) => symbols,
        None => {
            let (symbols, _cfg) = asc::load_allowlist_cached(&paths.root)?;
            loaded_symbols = symbols;
            &loaded_symbols
        }
    };
    let mut doc = collect_rows(paths, symbols)?;
    let proof_before = proof_access_status(paths);
    let exposure_before = exposure_lines(paths);
    let (free_lines_before, available_before) = free_g();
    let mut seen: BTreeSet<String> = BTreeSet::new();
    let mut ordered_tasks: Vec<String> = Vec::new();
    for task in replay_tasks {
        if seen.insert(task.clone()) {
            ordered_tasks.push(task.clone());
        }
    }
    let mut positions: BTreeMap<String, usize> = BTreeMap::new();
    if let Some(rows) = doc.get_arr("rows") {
        for (index, row) in rows.iter().enumerate() {
            if let Some(task) = row.get_str("task") {
                positions.insert(task.to_string(), index);
            }
        }
    }
    for task in &ordered_tasks {
        let Some(&index) = positions.get(task) else {
            return Err(format!(
                "self_containment_replay: not an accepted row: {task}"
            ));
        };
        let row = doc
            .get("rows")
            .and_then(PValue::as_arr)
            .and_then(|rows| rows.get(index))
            .cloned()
            .unwrap_or(PValue::Null);
        let replay = replay_one(paths, task, &row, cap, timeout)?;
        if let Some(PValue::Arr(rows)) = doc.get_mut("rows") {
            rows[index].set("replay", replay);
        }
    }
    let proof_after = proof_access_status(paths);
    let exposure_after = exposure_lines(paths);
    let (free_lines_after, available_after) = free_g();
    let environment = PValue::obj(vec![
        ("cap", PValue::Str(cap.to_string())),
        ("timeout_s", PValue::Int(timeout)),
        (
            "free_g_before",
            PValue::Arr(free_lines_before.into_iter().map(PValue::Str).collect()),
        ),
        (
            "available_g_before",
            match available_before {
                Some(v) => PValue::Int(v),
                None => PValue::Null,
            },
        ),
        (
            "free_g_after",
            PValue::Arr(free_lines_after.into_iter().map(PValue::Str).collect()),
        ),
        (
            "available_g_after",
            match available_after {
                Some(v) => PValue::Int(v),
                None => PValue::Null,
            },
        ),
        ("proof_access_before", proof_before.clone()),
        ("proof_access_after", proof_after.clone()),
        ("exposure_lines_before", PValue::Int(exposure_before as i64)),
        ("exposure_lines_after", PValue::Int(exposure_after as i64)),
        (
            "exposure_log_unchanged",
            PValue::Bool(exposure_before == exposure_after),
        ),
        ("preloaded_image_allowed", PValue::Bool(false)),
        ("no_prefix", PValue::Bool(true)),
        ("human_proof_files_read", PValue::Bool(false)),
    ]);
    doc.set("environment", environment);
    apply_outcomes(&mut doc);
    let proof_before_locked = proof_before.get("locked") == Some(&PValue::Bool(true));
    let proof_before_read = proof_before.get("content_read") == Some(&PValue::Bool(false));
    let proof_after_locked = proof_after.get("locked") == Some(&PValue::Bool(true));
    let proof_after_read = proof_after.get("content_read") == Some(&PValue::Bool(false));
    let environment_ok = proof_before_locked
        && proof_before_read
        && proof_after_locked
        && proof_after_read
        && exposure_before == exposure_after;
    doc.set("environment_ok", PValue::Bool(environment_ok));
    Ok(doc)
}

fn py_get_eq(a: Option<&PValue>, b: Option<&PValue>) -> bool {
    pv_opt_eq(a, b)
}

pub fn check_committed(paths: &ReplayPaths) -> i32 {
    if !paths.report_json.is_file() || !paths.report_md.is_file() {
        eprintln!("self_containment_replay: REFUSED: committed report missing");
        return 2;
    }
    let committed = match sealed_common_read_pv(&paths.report_json) {
        Ok(doc) => doc,
        Err(error) => {
            eprintln!("self_containment_replay: {error}");
            return 1;
        }
    };
    let symbols = match asc::load_allowlist_cached(&paths.root) {
        Ok((symbols, _cfg)) => symbols,
        Err(error) => {
            eprintln!("self_containment_replay: {error}");
            return 1;
        }
    };
    let fresh = match collect_rows(paths, &symbols) {
        Ok(doc) => doc,
        Err(error) => {
            eprintln!("self_containment_replay: {error}");
            return 1;
        }
    };
    let mut fresh_by: BTreeMap<String, PValue> = BTreeMap::new();
    if let Some(rows) = fresh.get_arr("rows") {
        for row in rows {
            if let Some(task) = row.get_str("task") {
                fresh_by.insert(task.to_string(), row.clone());
            }
        }
    }
    let mut drift: Vec<String> = Vec::new();
    if committed.get_str("schema") != Some(SCHEMA) {
        drift.push("schema".into());
    }
    if committed.get("coverage_sha256") != fresh.get("coverage_sha256") {
        drift.push("coverage_sha256".into());
    }
    if committed.get("allowlist_sha256") != fresh.get("allowlist_sha256") {
        drift.push("allowlist_sha256".into());
    }
    let mut committed_rows: BTreeMap<String, PValue> = BTreeMap::new();
    if let Some(rows) = committed.get_arr("rows") {
        for row in rows {
            if let Some(task) = row.get_str("task") {
                committed_rows.insert(task.to_string(), row.clone());
            }
        }
    }
    let committed_keys: BTreeSet<String> = committed_rows.keys().cloned().collect();
    let fresh_keys: BTreeSet<String> = fresh_by.keys().cloned().collect();
    if committed_keys != fresh_keys {
        drift.push("row-set".into());
    }
    let common: BTreeSet<String> = committed_keys.intersection(&fresh_keys).cloned().collect();
    for task in common {
        let c = &committed_rows[&task];
        let f = &fresh_by[&task];
        for field in [
            "answer",
            "query",
            "object",
            "expected_statement_sha256",
            "static_scan",
            "evidence",
        ] {
            if !py_get_eq(c.get(field), f.get(field)) {
                drift.push(format!("{task}:{field}"));
            }
        }
        let replay = c.get("replay").filter(|v| pv_truthy(Some(v)));
        let replay_status = replay.and_then(|v| v.get_str("status"));
        if replay_status == Some("replay-verified") {
            let replay = replay.unwrap();
            let log_info = replay.get("log").filter(|v| pv_truthy(Some(v)));
            let log_path_raw = log_info.and_then(|l| l.get_str("path")).unwrap_or("");
            let log_path = resolve_path(&paths.root, log_path_raw);
            if log_path_raw.is_empty() || !log_path.is_file() {
                drift.push(format!("{task}:replay-log-missing"));
            } else {
                let data = fs::read(&log_path).unwrap_or_default();
                let recorded_sha = log_info.and_then(|l| l.get_str("sha256_compressed"));
                if Some(sha256_bytes(&data).as_str()) != recorded_sha {
                    drift.push(format!("{task}:replay-log-sha-mismatch"));
                }
                let text = match eu::gzip_decompress(&data) {
                    Ok(raw) => String::from_utf8_lossy(&raw).into_owned(),
                    Err(_) => String::new(),
                };
                let result = replay.get_str("result");
                if result == Some("pass") {
                    let answer_sha = f
                        .get("answer")
                        .and_then(|v| v.get_str("sha256"))
                        .unwrap_or("");
                    if !has_checked_line(&text)
                        || !text.contains(&format!("answer_sha256={answer_sha}"))
                    {
                        drift.push(format!("{task}:replay-log-pass-mismatch"));
                    }
                } else if result == Some("unbound") {
                    if unbound_names_in(&text).is_empty() {
                        drift.push(format!("{task}:replay-log-unbound-mismatch"));
                    }
                }
                if replay.get("exposure_log_unchanged") != Some(&PValue::Bool(true)) {
                    drift.push(format!("{task}:replay-exposure-changed"));
                }
            }
        } else if replay_status != Some("evidence-derived") {
            if replay_status != Some("unrun") {
                drift.push(format!(
                    "{task}:replay-status:{}",
                    pv_for_fstring(replay.and_then(|v| v.get("status")), "None")
                ));
            }
        }
    }
    let env = committed.get("environment").filter(|v| pv_truthy(Some(v)));
    let env_unchanged =
        env.and_then(|e| e.get("exposure_log_unchanged")) == Some(&PValue::Bool(true));
    let preloaded_allowed = env
        .and_then(|e| e.get("preloaded_image_allowed"))
        .map(|v| pv_truthy(Some(v)))
        .unwrap_or(false);
    if !env_unchanged || preloaded_allowed {
        drift.push("environment".into());
    }
    if committed.get("environment_ok") != Some(&PValue::Bool(true)) {
        drift.push("environment_ok".into());
    }
    let expected_md = render_markdown(&committed);
    let rows_truthy = committed
        .get("rows")
        .map(|v| pv_truthy(Some(v)))
        .unwrap_or(false);
    if rows_truthy {
        let actual_md = fs::read_to_string(&paths.report_md).unwrap_or_default();
        if actual_md != expected_md {
            drift.push("markdown".into());
        }
    }
    if !drift.is_empty() {
        eprintln!(
            "self_containment_replay: DRIFT: {}",
            drift
                .iter()
                .take(10)
                .cloned()
                .collect::<Vec<_>>()
                .join(", ")
        );
        return 1;
    }
    println!(
        "self_containment_replay: OK accepted={} self_contained={} unbound={} replay_verified={} evidence_derived={} unrun={} overall_pass={} overall_fail={}",
        summary_i64(&committed, "accepted_rows"),
        summary_i64(&committed, "static_self_contained_rows"),
        summary_i64(&committed, "static_unbound_rows"),
        summary_i64(&committed, "replay_verified_rows"),
        summary_i64(&committed, "evidence_derived_rows"),
        summary_i64(&committed, "unrun_rows"),
        summary_i64(&committed, "overall_pass_rows"),
        summary_i64(&committed, "overall_fail_rows"),
    );
    0
}

#[derive(Default)]
struct Args {
    write: bool,
    check: bool,
    replay_task: Vec<String>,
    replay_tasks_file: Option<String>,
    cap: Option<String>,
    timeout: Option<i64>,
    json: Option<String>,
    md: Option<String>,
}

fn parse_args(argv: &[String]) -> Result<Option<Args>, String> {
    let mut args = Args::default();
    let mut i = 0usize;
    while i < argv.len() {
        let arg = argv[i].as_str();
        if arg == "-h" || arg == "--help" {
            println!(
                "usage: self_containment_replay.py [-h] [--write] [--check]\n\
                                   [--replay-task REPLAY_TASK]\n\
                                   [--replay-tasks-file REPLAY_TASKS_FILE]\n\
                                   [--cap CAP] [--timeout TIMEOUT] [--json JSON] [--md MD]"
            );
            return Ok(None);
        }
        if arg == "--write" {
            args.write = true;
            i += 1;
            continue;
        }
        if arg == "--check" {
            args.check = true;
            i += 1;
            continue;
        }
        let (flag, inline) = match arg.split_once('=') {
            Some((f, v)) => (f, Some(v.to_string())),
            None => (arg, None),
        };
        let mut take = |i: &mut usize| -> Result<String, String> {
            match &inline {
                Some(value) => Ok(value.clone()),
                None => {
                    let value = argv
                        .get(*i + 1)
                        .cloned()
                        .ok_or_else(|| format!("argument {flag}: expected one argument"))?;
                    *i += 1;
                    Ok(value)
                }
            }
        };
        match flag {
            "--replay-task" => {
                args.replay_task.push(take(&mut i)?);
            }
            "--replay-tasks-file" => args.replay_tasks_file = Some(take(&mut i)?),
            "--cap" => args.cap = Some(take(&mut i)?),
            "--timeout" => {
                let value = take(&mut i)?;
                args.timeout =
                    Some(value.trim().parse::<i64>().map_err(|_| {
                        format!("argument --timeout: invalid int value: '{value}'")
                    })?);
            }
            "--json" => args.json = Some(take(&mut i)?),
            "--md" => args.md = Some(take(&mut i)?),
            other => return Err(format!("unrecognized arguments: {other}")),
        }
        i += 1;
    }
    Ok(Some(args))
}

pub fn run_cli(argv: &[String]) -> i32 {
    let paths = ReplayPaths::default();
    let args = match parse_args(argv) {
        Ok(Some(args)) => args,
        Ok(None) => return 0,
        Err(error) => {
            eprintln!("self_containment_replay: error: {error}");
            return 2;
        }
    };
    if args.check {
        return check_committed(&paths);
    }
    let mut replay_tasks = args.replay_task.clone();
    if let Some(file) = &args.replay_tasks_file {
        let text = match fs::read_to_string(file) {
            Ok(text) => text,
            Err(error) => {
                eprintln!("self_containment_replay: {error}");
                return 1;
            }
        };
        for line in text.lines() {
            let trimmed = line.trim();
            if !trimmed.is_empty() && !line.trim_start().starts_with('#') {
                replay_tasks.push(trimmed.to_string());
            }
        }
    }
    let cap = args.cap.clone().unwrap_or_else(|| "16G".to_string());
    let timeout = args.timeout.unwrap_or(1800);
    let json_path = args
        .json
        .clone()
        .unwrap_or_else(|| paths.report_json.to_string_lossy().into_owned());
    let md_path = args
        .md
        .clone()
        .unwrap_or_else(|| paths.report_md.to_string_lossy().into_owned());
    if args.write {
        if replay_tasks.is_empty() && paths.report_json.is_file() {
            eprintln!(
                "self_containment_replay: error: --write with no --replay-task would drop committed replay rows"
            );
            return 2;
        }
        let doc = match build_report(&paths, &replay_tasks, &cap, timeout, None) {
            Ok(doc) => doc,
            Err(error) => {
                eprintln!("{error}");
                return 1;
            }
        };
        let json_text = format!("{}\n", doc.dumps_pretty(1, true, true));
        let md_text = render_markdown(&doc);
        if let Err(error) = fs::write(&json_path, json_text.as_bytes()) {
            eprintln!("self_containment_replay: {error}");
            return 1;
        }
        if let Err(error) = fs::write(&md_path, md_text.as_bytes()) {
            eprintln!("self_containment_replay: {error}");
            return 1;
        }
        let s = doc.get("summary").cloned().unwrap_or(PValue::Null);
        println!(
            "self_containment_replay: wrote {} ({} bytes), {} ({} bytes); accepted={} self_contained={} unbound={} replay_verified={} evidence_derived={} unrun={}",
            json_path,
            json_text.as_bytes().len(),
            md_path,
            md_text.as_bytes().len(),
            s.get_i64("accepted_rows").unwrap_or(0),
            s.get_i64("static_self_contained_rows").unwrap_or(0),
            s.get_i64("static_unbound_rows").unwrap_or(0),
            s.get_i64("replay_verified_rows").unwrap_or(0),
            s.get_i64("evidence_derived_rows").unwrap_or(0),
            s.get_i64("unrun_rows").unwrap_or(0)
        );
        return 0;
    }
    let doc = match build_report(&paths, &replay_tasks, &cap, timeout, None) {
        Ok(doc) => doc,
        Err(error) => {
            eprintln!("{error}");
            return 1;
        }
    };
    let s = doc.get("summary").cloned().unwrap_or(PValue::Null);
    println!(
        "self_containment_replay: accepted={} self_contained={} unbound={} evidence_pass={} evidence_fail={} invalid={} replay_verified={}",
        s.get_i64("accepted_rows").unwrap_or(0),
        s.get_i64("static_self_contained_rows").unwrap_or(0),
        s.get_i64("static_unbound_rows").unwrap_or(0),
        s.get_i64("evidence_observation_pass_rows").unwrap_or(0),
        s.get_i64("evidence_refusal_fail_rows").unwrap_or(0),
        s.get_i64("evidence_invalid_rows").unwrap_or(0),
        s.get_i64("replay_verified_rows").unwrap_or(0)
    );
    if s.get_i64("evidence_invalid_rows").unwrap_or(0) == 0
        && s.get_i64("unrun_rows").unwrap_or(0) == 0
    {
        0
    } else {
        1
    }
}

pub fn default_paths() -> ReplayPaths {
    ReplayPaths::default()
}

pub fn rel_for_test(root: &Path, path: &Path) -> String {
    rel_to_string(root, path)
}

pub fn _unused_read_text(path: &Path) -> String {
    read_text(path).unwrap_or_default()
}

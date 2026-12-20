//! Shared helpers for the native `tools/evidence_dimensions.py` port
//! (T11.131.2b). **Not on the verdict path; no Python runtime dependency.**

use std::collections::BTreeMap;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use crate::tools::gov_util;
use crate::tools::json::{self, Json};
use crate::tools::sha256;

pub fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

#[derive(Debug, Clone)]
pub struct EvidenceContext {
    pub root: PathBuf,
    pub frozen: PathBuf,
    pub expected_statements: PathBuf,
    pub semantics_root: PathBuf,
}

impl EvidenceContext {
    pub fn new(root: PathBuf) -> Self {
        let frozen = root.join("research/sealed/frozen.json");
        let expected_statements = root.join("research/axis-a/expected-statements.csv");
        let semantics_root = root.join(".bench/s2n-bignum");
        EvidenceContext {
            root,
            frozen,
            expected_statements,
            semantics_root,
        }
    }
    pub fn default_root() -> Self {
        Self::new(repo_root())
    }
}

pub fn read_json(path: &Path) -> Result<Json, String> {
    let bytes = fs::read(path).map_err(|error| error.to_string())?;
    json::parse_exact(&bytes)
}

pub fn read_json_lossy(path: &Path) -> Result<Json, String> {
    let bytes = fs::read(path).map_err(|error| error.to_string())?;
    let text = String::from_utf8_lossy(&bytes);
    json::parse_exact(text.as_bytes())
}

pub fn file_sha256(path: &Path) -> Result<String, String> {
    sha256::hex_file(path)
}

pub fn is_hex64(value: Option<&str>) -> bool {
    let Some(value) = value else {
        return false;
    };
    let trimmed = value.trim().to_ascii_lowercase();
    trimmed.len() == 64 && trimmed.bytes().all(|b| b.is_ascii_hexdigit())
}

pub fn text_sha256(text: &str) -> String {
    sha256::hex(text.as_bytes())
}

pub fn trimmed_lower(value: Option<&str>) -> String {
    value.unwrap_or("").trim().to_ascii_lowercase()
}

pub fn magic_trimmed_lower(value: Option<&str>) -> String {
    value.unwrap_or("").trim().to_ascii_lowercase()
}

pub fn str_field(value: &Json, key: &str) -> String {
    value
        .get(key)
        .and_then(Json::as_str)
        .unwrap_or("")
        .to_string()
}

pub fn str_field_trim(value: &Json, key: &str) -> String {
    str_field(value, key).trim().to_string()
}

pub fn opt_str_field(value: &Json, key: &str) -> Option<String> {
    value.get(key).and_then(Json::as_str).map(|s| s.to_string())
}

/// Python `value or ""` followed by `str(...)` for a present JSON value.
pub fn json_or_empty_str(value: &Json) -> String {
    py_or_empty_str(Some(value))
}

/// Python `value or ""` followed by `str(...)` for the common JSON value types.
pub fn py_or_empty_str(value: Option<&Json>) -> String {
    match value {
        None | Some(Json::Null) => String::new(),
        Some(Json::Bool(false)) => String::new(),
        Some(Json::Int(0)) | Some(Json::UInt(0)) => String::new(),
        Some(Json::Num(n)) if *n == 0.0 => String::new(),
        Some(Json::Str(s)) => s.clone(),
        Some(other) => py_str(other),
    }
}

/// Python `str(value)` for JSON-shaped values.
pub fn py_str(value: &Json) -> String {
    match value {
        Json::Null => "None".to_string(),
        Json::Bool(true) => "True".to_string(),
        Json::Bool(false) => "False".to_string(),
        Json::Int(n) => n.to_string(),
        Json::UInt(n) => n.to_string(),
        Json::Num(n) => {
            if n.fract() == 0.0 && n.is_finite() {
                format!("{n:.1}")
            } else {
                n.to_string()
            }
        }
        Json::Str(s) => s.clone(),
        _ => py_repr_value(value),
    }
}

/// Python `str(value or "")` semantics for error-message formatting.
pub fn py_str_or_empty(value: Option<&Json>) -> String {
    py_or_empty_str(value)
}

/// Python `repr(value)` for JSON-shaped values (approximate insertion order by
/// sorted keys for objects, matching the canonical parser's map order).
pub fn py_repr_value(value: &Json) -> String {
    match value {
        Json::Null => "None".to_string(),
        Json::Bool(true) => "True".to_string(),
        Json::Bool(false) => "False".to_string(),
        Json::Int(n) => n.to_string(),
        Json::UInt(n) => n.to_string(),
        Json::Num(n) => {
            if n.fract() == 0.0 && n.is_finite() {
                format!("{n:.1}")
            } else {
                n.to_string()
            }
        }
        Json::Str(s) => gov_util::py_repr(s),
        Json::Arr(items) => {
            let inner: Vec<String> = items.iter().map(py_repr_value).collect();
            format!("[{}]", inner.join(", "))
        }
        Json::Obj(map) => {
            let inner: Vec<String> = map
                .iter()
                .map(|(k, v)| format!("{}: {}", gov_util::py_repr(k), py_repr_value(v)))
                .collect();
            format!("{{{}}}", inner.join(", "))
        }
    }
}

/// Python `bool(value)` truthiness.
pub fn py_truthy(value: Option<&Json>) -> bool {
    match value {
        None | Some(Json::Null) => false,
        Some(Json::Bool(b)) => *b,
        Some(Json::Int(n)) => *n != 0,
        Some(Json::UInt(n)) => *n != 0,
        Some(Json::Num(n)) => *n != 0.0,
        Some(Json::Str(s)) => !s.is_empty(),
        Some(Json::Arr(a)) => !a.is_empty(),
        Some(Json::Obj(o)) => !o.is_empty(),
    }
}

pub fn json_int(value: Option<&Json>) -> Option<i64> {
    value.and_then(Json::as_i64)
}

pub fn json_uint(value: Option<&Json>) -> Option<u64> {
    value.and_then(Json::as_u64)
}

pub fn json_is_int(value: &Json) -> bool {
    matches!(value, Json::Int(_) | Json::UInt(_))
}

pub fn json_is_bool(value: &Json) -> bool {
    matches!(value, Json::Bool(_))
}

pub fn json_array(value: Option<&Json>) -> Vec<Json> {
    match value {
        Some(Json::Arr(items)) => items.clone(),
        _ => Vec::new(),
    }
}

pub fn json_obj_get<'a>(value: &'a Json, key: &str) -> Option<&'a Json> {
    value.get(key)
}

pub fn dict_get<'a>(value: &'a Json, key: &str) -> Option<&'a Json> {
    match value {
        Json::Obj(_) => value.get(key),
        _ => None,
    }
}

pub fn dict_get_str<'a>(value: &'a Json, key: &str) -> Option<&'a str> {
    dict_get(value, key).and_then(Json::as_str)
}

pub fn dict_get_obj<'a>(value: &'a Json, key: &str) -> Option<&'a Json> {
    dict_get(value, key).filter(|v| matches!(v, Json::Obj(_)))
}

pub fn json_obj(map: Vec<(String, Json)>) -> Json {
    Json::Obj(map.into_iter().collect::<BTreeMap<_, _>>())
}

pub fn json_obj_mut_set(value: &mut Json, key: &str, val: Json) {
    if let Json::Obj(map) = value {
        map.insert(key.to_string(), val);
    }
}

pub fn json_obj_remove(value: &mut Json, key: &str) {
    if let Json::Obj(map) = value {
        map.remove(key);
    }
}

pub fn csv_rows(path: &Path) -> Result<Vec<BTreeMap<String, String>>, String> {
    let bytes = fs::read(path).map_err(|error| error.to_string())?;
    let text = String::from_utf8(bytes).map_err(|error| error.to_string())?;
    let text = text.strip_prefix('\u{feff}').unwrap_or(&text);
    crate::tools::csv::parse_dicts(text)
}

pub fn load_csv_map(path: &Path, key: &str) -> BTreeMap<String, BTreeMap<String, String>> {
    let mut out = BTreeMap::new();
    if !path.exists() {
        return out;
    }
    if let Ok(rows) = csv_rows(path) {
        for row in rows {
            if let Some(value) = row.get(key) {
                out.insert(value.clone(), row);
            }
        }
    }
    out
}

pub fn repo_relative(root: &Path, path: &Path) -> String {
    let absolute = gov_util::abspath(path);
    let base = gov_util::abspath(root);
    if absolute == base || absolute.starts_with(&base) {
        return gov_util::relpath(&absolute, &base)
            .to_string_lossy()
            .replace('\\', "/");
    }
    gov_util::relpath(&absolute, &base)
        .to_string_lossy()
        .replace('\\', "/")
}

pub fn rel_to_root(root: &Path, path: &Path) -> String {
    let root_str = root.to_string_lossy().replace('\\', "/");
    let absolute = gov_util::abspath(path);
    let absolute_str = absolute.to_string_lossy().replace('\\', "/");
    if absolute_str == root_str || absolute_str.starts_with(&format!("{root_str}/")) {
        return gov_util::relpath(&absolute, root)
            .to_string_lossy()
            .replace('\\', "/");
    }
    absolute_str
}

pub fn resolve_construction_evidence(root: &Path, record_path: &Path, raw: &str) -> PathBuf {
    let path = Path::new(raw);
    if path.is_absolute() {
        return path.to_path_buf();
    }
    let record_dir = gov_util::abspath(record_path)
        .parent()
        .map(Path::to_path_buf)
        .unwrap_or_else(|| PathBuf::from("."));
    for base in [record_dir.as_path(), root] {
        let candidate = base.join(raw);
        if candidate.exists() {
            return candidate;
        }
    }
    root.join(raw)
}

pub fn resolve_receipt(root: &Path, protocol_path: &Path, receipt: &str) -> PathBuf {
    let path = Path::new(receipt);
    if path.is_absolute() {
        return path.to_path_buf();
    }
    let protocol_dir = gov_util::abspath(protocol_path)
        .parent()
        .map(Path::to_path_buf)
        .unwrap_or_else(|| PathBuf::from("."));
    for base in [protocol_dir.as_path(), root] {
        let candidate = base.join(receipt);
        if candidate.exists() {
            return candidate;
        }
    }
    root.join(receipt)
}

pub fn resolve_root_path(root: &Path, raw: &str) -> Option<PathBuf> {
    if raw.is_empty() {
        return None;
    }
    let path = Path::new(raw);
    Some(if path.is_absolute() {
        path.to_path_buf()
    } else {
        root.join(raw)
    })
}

pub fn atomic_write_text(path: &Path, text: &str) -> Result<(), String> {
    let directory = path
        .parent()
        .map(Path::to_path_buf)
        .unwrap_or_else(|| PathBuf::from("."));
    fs::create_dir_all(&directory).map_err(|error| error.to_string())?;
    let nonce = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|delta| delta.as_nanos())
        .unwrap_or(0);
    let temporary = directory.join(format!(".recompute-{}-{}.tmp", std::process::id(), nonce));
    fs::write(&temporary, text).map_err(|error| error.to_string())?;
    fs::rename(&temporary, path).map_err(|error| {
        let _ = fs::remove_file(&temporary);
        error.to_string()
    })
}

pub fn atomic_write_json(path: &Path, document: &Json) -> Result<(), String> {
    let mut text = json::encode_pretty(document, 2);
    text.push('\n');
    atomic_write_text(path, &text)
}

pub fn write_csv_records(rows: &[Vec<String>], terminator: &str) -> String {
    let mut out = String::new();
    for row in rows {
        let escaped: Vec<String> = row
            .iter()
            .map(|field| crate::tools::csv::escape_field(field))
            .collect();
        out.push_str(&escaped.join(","));
        out.push_str(terminator);
    }
    out
}

pub fn write_csv_lf(rows: &[Vec<String>]) -> String {
    write_csv_records(rows, "\n")
}

pub fn write_csv_crlf(rows: &[Vec<String>]) -> String {
    write_csv_records(rows, "\r\n")
}

pub fn atomic_write_csv(
    path: &Path,
    header: &[String],
    rows: &[Vec<String>],
) -> Result<(), String> {
    let mut all = Vec::with_capacity(rows.len() + 1);
    all.push(header.to_vec());
    all.extend(rows.iter().cloned());
    atomic_write_text(path, &write_csv_crlf(&all))
}

/// Python `gzip.decompress` via the system `gzip` binary (native tool, no Python).
pub fn gzip_decompress(bytes: &[u8]) -> Result<Vec<u8>, String> {
    let mut child = Command::new("gzip")
        .args(["-dc"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|error| format!("cannot spawn gzip: {error}"))?;
    if let Some(mut stdin) = child.stdin.take() {
        let _ = stdin.write_all(bytes);
    }
    let output = child
        .wait_with_output()
        .map_err(|error| format!("cannot run gzip: {error}"))?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
        if stderr.contains("not in gzip format") || stderr.contains("unexpected end of file") {
            return Err("Not a gzipped file".to_string());
        }
        return Err(if stderr.is_empty() {
            "gzip: error".to_string()
        } else {
            stderr
        });
    }
    Ok(output.stdout)
}

fn gzip_header_patch(mut bytes: Vec<u8>) -> Vec<u8> {
    // Python `gzip.compress(..., 9)` uses OS=255; GNU gzip writes OS=3.
    if bytes.len() >= 10 && bytes[0] == 0x1f && bytes[1] == 0x8b && bytes[2] == 0x08 {
        bytes[9] = 0xff;
    }
    bytes
}

/// Deterministic gzip compression (`gzip.compress(raw, 9)` shape): mtime 0,
/// level 9, OS byte patched to 255 to match Python's header.
pub fn gzip_compress9(bytes: &[u8]) -> Result<Vec<u8>, String> {
    let mut child = Command::new("gzip")
        .args(["-9", "-n", "-c"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|error| format!("cannot spawn gzip: {error}"))?;
    if let Some(mut stdin) = child.stdin.take() {
        let _ = stdin.write_all(bytes);
    }
    let output = child
        .wait_with_output()
        .map_err(|error| format!("cannot run gzip: {error}"))?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
        return Err(if stderr.is_empty() {
            "gzip: error".to_string()
        } else {
            stderr
        });
    }
    Ok(gzip_header_patch(output.stdout))
}

/// Python `lzma.open(path, "rb").read()` via the system `xz` binary.
pub fn xz_decompress(bytes: &[u8]) -> Result<Vec<u8>, String> {
    let mut child = Command::new("xz")
        .args(["-dc"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|error| format!("cannot spawn xz: {error}"))?;
    if let Some(mut stdin) = child.stdin.take() {
        let _ = stdin.write_all(bytes);
    }
    let output = child
        .wait_with_output()
        .map_err(|error| format!("cannot run xz: {error}"))?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
        // Normalise the common corrupt-input message toward Python's lzma text.
        if stderr.contains("Compressed data is corrupt")
            || stderr.contains("Unexpected end of input")
        {
            return Err("Corrupt input data".to_string());
        }
        return Err(if stderr.is_empty() {
            "LZMA error".to_string()
        } else {
            stderr
        });
    }
    Ok(output.stdout)
}

/// Python `str.splitlines()` over a decoded string; returns `(start, line)`.
pub fn lines_with_offsets(text: &str) -> Vec<(usize, &str)> {
    let mut out = Vec::new();
    let bytes = text.as_bytes();
    let mut start = 0usize;
    let mut i = 0usize;
    while i < text.len() {
        let ch = text[i..].chars().next().unwrap();
        let len = ch.len_utf8();
        let is_break = ch == '\n'
            || ch == '\r'
            || matches!(
                ch,
                '\u{000b}' | '\u{000c}' | '\u{0085}' | '\u{2028}' | '\u{2029}'
            );
        if is_break {
            out.push((start, &text[start..i]));
            if ch == '\r' && i + 1 < text.len() && bytes[i + 1] == b'\n' {
                i += 2;
            } else {
                i += len;
            }
            start = i;
        } else {
            i += len;
        }
    }
    if start < text.len() {
        out.push((start, &text[start..]));
    }
    out
}

/// Python `re.findall`-style multiline match helper for simple anchored lines.
pub fn line_matches_at_start<'a>(text: &'a str, prefix: &str) -> Vec<(usize, &'a str)> {
    let mut out = Vec::new();
    let mut offset = 0usize;
    for line in gov_util::splitlines_py(text) {
        if line.starts_with(prefix) {
            out.push((offset, line));
        }
        offset += line.len() + 1;
    }
    out
}

fn tm_to_parts(tm: &libc::tm) -> (i32, i32, i32, i32, i32, i32) {
    (
        tm.tm_year + 1900,
        tm.tm_mon + 1,
        tm.tm_mday,
        tm.tm_hour,
        tm.tm_min,
        tm.tm_sec,
    )
}

pub fn today_local_iso() -> String {
    unsafe {
        let now = libc::time(std::ptr::null_mut());
        let mut tm: libc::tm = std::mem::zeroed();
        libc::localtime_r(&now, &mut tm);
        let (year, month, day, _, _, _) = tm_to_parts(&tm);
        format!("{year:04}-{month:02}-{day:02}")
    }
}

pub fn utc_iso_from_unix(unix_seconds: i64) -> String {
    unsafe {
        let time_value = unix_seconds as libc::time_t;
        let mut tm: libc::tm = std::mem::zeroed();
        libc::gmtime_r(&time_value, &mut tm);
        let (year, month, day, hour, minute, second) = tm_to_parts(&tm);
        format!("{year:04}-{month:02}-{day:02}T{hour:02}:{minute:02}:{second:02}+00:00")
    }
}

pub fn now_utc_iso() -> String {
    let seconds = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);
    utc_iso_from_unix(seconds)
}

/// Strip wrapping and backtick markup like `_strip_markdown`.
pub fn strip_markdown(text: &str) -> String {
    let trimmed = text.trim();
    let mut out = String::new();
    let mut chars = trimmed.chars().peekable();
    while let Some(ch) = chars.next() {
        if ch == '*' && chars.peek() == Some(&'*') {
            // Consume until closing '**' with non-greedy intent.
            let mut probe = chars.clone();
            probe.next(); // second '*'
            let mut body = String::new();
            let mut closed = false;
            let mut temp = probe.clone();
            while let Some(c) = temp.next() {
                if c == '*' && temp.peek() == Some(&'*') {
                    temp.next();
                    closed = true;
                    break;
                }
                body.push(c);
            }
            if closed {
                out.push_str(&body);
                chars = temp;
                continue;
            }
        }
        out.push(ch);
    }
    out.replace('`', "").trim().to_string()
}

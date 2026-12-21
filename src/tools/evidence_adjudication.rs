//! Kernel-verdict and adjudication-event parsing shared by the native
//! evidence-dimension port (`tools/evidence_dimensions.py`, T11.131.2b).

use std::fs;
use std::path::Path;

use crate::tools::evidence_util as eu;
use crate::tools::gov_util;
use crate::tools::json::Json;
use crate::tools::reuse_guard;

pub const VERDICT_PREFIX: &str = "===VERDICT=== ";
pub const CHECKED_VERDICT_PREFIX: &str = "CheckedVerdict ";

fn is_word_char(ch: char) -> bool {
    ch.is_alphanumeric() || ch == '_'
}

fn find_word_prefixed_value<'a>(text: &'a str, name: &str) -> Option<&'a str> {
    let chars: Vec<(usize, char)> = text.char_indices().collect();
    let needle: Vec<char> = format!("{name}=").chars().collect();
    let mut i = 0usize;
    while i + needle.len() <= chars.len() {
        let before_ok = i == 0 || !is_word_char(chars[i - 1].1);
        if before_ok && (0..needle.len()).all(|offset| chars[i + offset].1 == needle[offset]) {
            let value_start_byte = if i + needle.len() < chars.len() {
                chars[i + needle.len()].0
            } else {
                text.len()
            };
            return Some(&text[value_start_byte..]);
        }
        i += 1;
    }
    None
}

fn capture_non_whitespace(text: &str, name: &str) -> Option<String> {
    let rest = find_word_prefixed_value(text, name)?;
    let end = rest
        .char_indices()
        .find(|(_, ch)| ch.is_whitespace())
        .map(|(index, _)| index)
        .unwrap_or(rest.len());
    if end == 0 {
        None
    } else {
        Some(rest[..end].to_string())
    }
}

fn capture_hex64(text: &str, name: &str) -> Option<String> {
    let rest = find_word_prefixed_value(text, name)?;
    let bytes = rest.as_bytes();
    if bytes.len() < 64 {
        return None;
    }
    if !bytes[..64].iter().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let candidate = &rest[..64];
    if bytes.len() > 64 && (bytes[64].is_ascii_alphanumeric() || bytes[64] == b'_') {
        return None;
    }
    Some(candidate.to_string())
}

fn capture_mask(text: &str) -> Option<String> {
    let chars: Vec<(usize, char)> = text.char_indices().collect();
    let needle: Vec<char> = "mask=[".chars().collect();
    let mut i = 0usize;
    while i + needle.len() <= chars.len() {
        let before_ok = i == 0 || !is_word_char(chars[i - 1].1);
        if before_ok && (0..needle.len()).all(|offset| chars[i + offset].1 == needle[offset]) {
            let mut j = i + needle.len();
            let start_byte = if j < chars.len() {
                chars[j].0
            } else {
                text.len()
            };
            while j < chars.len()
                && (chars[j].1.is_ascii_digit() || chars[j].1 == ',' || chars[j].1.is_whitespace())
            {
                j += 1;
            }
            if j > i + needle.len() && j < chars.len() && chars[j].1 == ']' {
                let end_byte = chars[j].0;
                return Some(text[start_byte..end_byte].to_string());
            }
        }
        i += 1;
    }
    None
}

fn parse_checked_verdict_line(line: &str) -> Vec<(String, String)> {
    let mut fields = Vec::new();
    if let Some(value) = capture_non_whitespace(line, "theorem") {
        fields.push(("theorem".to_string(), value));
    }
    if let Some(value) = capture_hex64(line, "conclusion_sha256") {
        fields.push(("conclusion_sha256".to_string(), value));
    }
    if let Some(value) = capture_hex64(line, "answer_sha256") {
        fields.push(("answer_sha256".to_string(), value));
    }
    if let Some(value) = capture_hex64(line, "object_sha256") {
        fields.push(("object_sha256".to_string(), value));
    }
    if let Some(value) = capture_non_whitespace(line, "hyp") {
        fields.push(("hyp".to_string(), value));
    }
    if let Some(value) = capture_non_whitespace(line, "frees") {
        fields.push(("frees".to_string(), value));
    }
    if let Some(value) = capture_mask(line) {
        fields.push(("axiom_mask".to_string(), value));
    }
    if let Some(value) = capture_non_whitespace(line, "source") {
        fields.push(("source".to_string(), value));
    }
    fields
}

/// Parse the single `===VERDICT===` line of a captured kernel transcript.
pub fn parse_verdict_line(text: &str) -> Option<Json> {
    if reuse_guard::is_reused_text(text) {
        return None;
    }
    let matches: Vec<&str> = text
        .split('\n')
        .filter_map(|line| line.strip_prefix(VERDICT_PREFIX))
        .filter(|rest| !rest.is_empty())
        .collect();
    if matches.len() != 1 {
        return None;
    }
    let mut fields = std::collections::BTreeMap::new();
    for part in matches[0].split_whitespace() {
        if let Some((key, value)) = part.split_once('=') {
            fields.insert(key.to_string(), Json::Str(value.to_string()));
        }
    }
    Some(Json::Obj(fields))
}

pub fn last_manifest_value(text: &str, name: &str) -> Option<String> {
    let mut value: Option<String> = None;
    let prefix = format!("{name}=");
    for line in gov_util::splitlines_py(text) {
        if let Some(rest) = line.strip_prefix(&prefix) {
            value = Some(rest.trim().to_string());
        }
    }
    value
}

fn checked_verdict_lines(text: &str) -> Vec<&str> {
    text.split('\n')
        .filter_map(|line| line.strip_prefix(CHECKED_VERDICT_PREFIX))
        .collect()
}

fn sealed_verdict_lines(text: &str) -> Vec<(i64, i64)> {
    let mut out = Vec::new();
    for line in text.split('\n') {
        let Some(rest) = line.strip_prefix("sealed: ") else {
            continue;
        };
        let rest = if let Some(value) = rest.strip_prefix("ADMITTED: ") {
            value
        } else if let Some(value) = rest.strip_prefix("CHECKED: ") {
            value
        } else {
            continue;
        };
        let Some(rest) = rest.strip_prefix("kernel rc=") else {
            continue;
        };
        let Some((kernel_text, rest)) = rest.split_once(", adjudicator rc=") else {
            continue;
        };
        if kernel_text.is_empty()
            || !kernel_text
                .strip_prefix('-')
                .unwrap_or(kernel_text)
                .bytes()
                .all(|b| b.is_ascii_digit())
        {
            continue;
        }
        if rest.is_empty()
            || !rest
                .strip_prefix('-')
                .unwrap_or(rest)
                .bytes()
                .all(|b| b.is_ascii_digit())
        {
            continue;
        }
        if let (Ok(kernel), Ok(adjudicator)) = (kernel_text.parse::<i64>(), rest.parse::<i64>()) {
            out.push((kernel, adjudicator));
        }
    }
    out
}

fn find_sha256_claim(text: &str) -> Option<String> {
    let needle = "sha256=";
    let bytes = text.as_bytes();
    let mut index = 0usize;
    while index + needle.len() + 64 <= bytes.len() {
        if &bytes[index..index + needle.len()] == needle.as_bytes() {
            let start = index + needle.len();
            let candidate = &text[start..start + 64];
            if candidate.bytes().all(|b| b.is_ascii_hexdigit()) {
                let after = bytes.get(start + 64).copied();
                let boundary_ok = after
                    .map(|b| !(b.is_ascii_alphanumeric() || b == b'_'))
                    .unwrap_or(true);
                if boundary_ok {
                    return Some(candidate.to_string());
                }
            }
        }
        index += 1;
    }
    None
}

/// Parse the authoritative adjudication event from a capture log.
pub fn parse_adjudication_event(text: &str) -> Option<Json> {
    if reuse_guard::is_reused_text(text) {
        return None;
    }
    let matches = checked_verdict_lines(text);
    if matches.len() != 1 {
        return None;
    }
    let line = matches[0];
    let mut parsed = std::collections::BTreeMap::new();
    parsed.insert("checked_verdict".to_string(), Json::Str(line.to_string()));
    for (name, value) in parse_checked_verdict_line(line) {
        parsed.insert(name, Json::Str(value));
    }
    let verdicts = sealed_verdict_lines(text);
    if let Some((kernel_exit, adjudicator_exit)) = verdicts.last() {
        parsed.insert("kernel_exit".to_string(), Json::Int(*kernel_exit));
        parsed.insert("adjudicator_exit".to_string(), Json::Int(*adjudicator_exit));
    }
    for name in [
        "task",
        "kernel",
        "adjudicator",
        "answer_fed",
        "statement",
        "object",
        "expected_statement_sha256",
        "expected_object_sha256",
    ] {
        if let Some(value) = last_manifest_value(text, name) {
            parsed.insert(format!("manifest_{name}"), Json::Str(value));
        }
    }
    for name in ["answer_fed", "adjudicator", "statement", "object"] {
        if let Some(Json::Str(value)) = parsed.get(&format!("manifest_{name}")) {
            if let Some(digest) = find_sha256_claim(value) {
                parsed.insert(format!("manifest_{name}_sha256"), Json::Str(digest));
            }
        }
    }
    Some(Json::Obj(parsed))
}

fn parsed_str(parsed: &Json, key: &str) -> String {
    parsed.get(key).map(eu::py_str).unwrap_or_default()
}

pub fn adjudication_event_entry(
    rel_path: &str,
    text: &str,
    task: &str,
    certificate_sha: &str,
    statement_sha: &str,
    artifact_sha: &str,
    statement_file_sha: &str,
    adjudicator_sha: &str,
) -> (Option<Json>, Vec<String>) {
    if let Err(message) = reuse_guard::refuse_text("evidence_adjudication", text) {
        return (None, vec![format!("adjudication:{message}")]);
    }
    let checked_matches = checked_verdict_lines(text);
    if checked_matches.len() > 1 {
        return (
            None,
            vec![format!(
                "adjudication:ambiguous-checked-verdict-lines:{}",
                checked_matches.len()
            )],
        );
    }
    let banners = sealed_verdict_lines(text);
    if banners.len() > 1 {
        return (
            None,
            vec![format!(
                "adjudication:ambiguous-sealed-banner:{}",
                banners.len()
            )],
        );
    }
    let Some(parsed) = parse_adjudication_event(text) else {
        return (
            None,
            vec!["adjudication:no-checked-verdict-line".to_string()],
        );
    };
    let mut problems = Vec::new();
    let cert = certificate_sha.trim().to_ascii_lowercase();
    if !eu::is_hex64(Some(&cert)) {
        problems.push(format!(
            "adjudication:certificate-digest-unavailable:{}",
            gov_util::py_repr(&cert)
        ));
    }
    let statement_sha_lower = statement_sha.trim().to_ascii_lowercase();
    let artifact_sha_lower = artifact_sha.trim().to_ascii_lowercase();
    let statement_file_sha_lower = statement_file_sha.trim().to_ascii_lowercase();
    let adjudicator_sha_lower = adjudicator_sha.trim().to_ascii_lowercase();
    let checks: Vec<(String, String, String)> = vec![
        (
            "answer_sha256".into(),
            parsed_str(&parsed, "answer_sha256").to_lowercase(),
            cert.clone(),
        ),
        (
            "answer_fed_sha256".into(),
            parsed_str(&parsed, "manifest_answer_fed_sha256").to_lowercase(),
            cert.clone(),
        ),
        (
            "conclusion_sha256".into(),
            parsed_str(&parsed, "conclusion_sha256").to_lowercase(),
            statement_sha_lower.clone(),
        ),
        (
            "object_sha256".into(),
            parsed_str(&parsed, "object_sha256").to_lowercase(),
            artifact_sha_lower.clone(),
        ),
        (
            "expected_statement_sha256".into(),
            parsed_str(&parsed, "manifest_expected_statement_sha256").to_lowercase(),
            statement_sha_lower.clone(),
        ),
        (
            "expected_object_sha256".into(),
            parsed_str(&parsed, "manifest_expected_object_sha256").to_lowercase(),
            artifact_sha_lower.clone(),
        ),
        (
            "statement_file_sha256".into(),
            parsed_str(&parsed, "manifest_statement_sha256").to_lowercase(),
            statement_file_sha_lower.clone(),
        ),
        (
            "task".into(),
            parsed_str(&parsed, "manifest_task"),
            task.to_string(),
        ),
        (
            "source".into(),
            parsed_str(&parsed, "source"),
            task.to_string(),
        ),
        (
            "adjudicator_sha256".into(),
            parsed_str(&parsed, "manifest_adjudicator_sha256").to_lowercase(),
            adjudicator_sha_lower.clone(),
        ),
    ];
    for (label, got, want) in checks {
        if got != want {
            problems.push(format!(
                "adjudication:{label}-mismatch:event={}:record={}",
                gov_util::py_repr(&got),
                gov_util::py_repr(&want)
            ));
        }
    }
    let hyp = parsed.get("hyp").map(eu::py_str);
    let frees = parsed.get("frees").map(eu::py_str);
    if hyp.as_deref() != Some("0") || frees.as_deref() != Some("0") {
        problems.push(format!(
            "adjudication:not-closed:hyp={}:frees={}",
            gov_util::py_repr(hyp.as_deref().unwrap_or("None")),
            gov_util::py_repr(frees.as_deref().unwrap_or("None"))
        ));
    }
    let mask: String = parsed
        .get("axiom_mask")
        .map(eu::py_str)
        .unwrap_or_default()
        .chars()
        .filter(|ch| !ch.is_whitespace())
        .collect();
    if mask != "1,2,3" {
        problems.push(format!(
            "adjudication:axiom-mask:{}",
            gov_util::py_repr(&mask)
        ));
    }
    let kernel_exit = parsed.get("kernel_exit");
    let adjudicator_exit = parsed.get("adjudicator_exit");
    let is_zero = |value: Option<&Json>| value.and_then(Json::as_i64) == Some(0);
    if !is_zero(kernel_exit) || !is_zero(adjudicator_exit) {
        problems.push(format!(
            "adjudication:nonzero-exit:kernel={}:adjudicator={}",
            kernel_exit
                .map(eu::py_repr_value)
                .unwrap_or_else(|| "None".into()),
            adjudicator_exit
                .map(eu::py_repr_value)
                .unwrap_or_else(|| "None".into())
        ));
    }
    let data = text.as_bytes();
    let entry = Json::object([
        ("path", Json::Str(rel_path.to_string())),
        ("encoding", Json::Str("gzip".to_string())),
        ("bytes", Json::Int(data.len() as i64)),
        ("sha256", Json::Str(eu::text_sha256(text))),
        ("task", Json::Str(task.to_string())),
        ("answer_sha256", Json::Str(cert)),
        ("conclusion_sha256", Json::Str(statement_sha_lower)),
        ("object_sha256", Json::Str(artifact_sha_lower)),
        ("statement_file_sha256", Json::Str(statement_file_sha_lower)),
        ("adjudicator_sha256", Json::Str(adjudicator_sha_lower)),
        (
            "kernel_path",
            Json::Str(parsed_str(&parsed, "manifest_kernel")),
        ),
        (
            "adjudicator_exit",
            adjudicator_exit.cloned().unwrap_or(Json::Null),
        ),
        ("kernel_exit", kernel_exit.cloned().unwrap_or(Json::Null)),
        (
            "checked_verdict",
            Json::Str(parsed_str(&parsed, "checked_verdict")),
        ),
    ]);
    (Some(entry), problems)
}

pub fn record_path(root: &Path, path: Option<&Json>) -> Option<std::path::PathBuf> {
    let Some(Json::Str(text)) = path else {
        return None;
    };
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return None;
    }
    let candidate = Path::new(trimmed);
    Some(if candidate.is_absolute() {
        candidate.to_path_buf()
    } else {
        root.join(candidate)
    })
}

pub fn adjudication_source_path(root: &Path, record: &Json) -> Option<std::path::PathBuf> {
    let adjudication = record.get("adjudication");
    if let Some(Json::Str(path)) = adjudication.and_then(|value| value.get("path")) {
        if !path.is_empty() {
            return record_path(root, Some(&Json::Str(path.clone())));
        }
    }
    let transcript = record.get("transcript").cloned().unwrap_or(Json::Null);
    let transcript_path = record_path(root, transcript.get("path"));
    if let Some(transcript_path) = transcript_path {
        if let Some(parent) = transcript_path.parent() {
            let candidate = parent.join("capture.log.gz");
            if candidate.is_file() {
                return Some(candidate);
            }
        }
    }
    None
}

pub fn record_adjudicator_sha(record: &Json) -> String {
    let engine = record.get("engine").cloned().unwrap_or(Json::Null);
    let doc = engine
        .get("doc")
        .filter(|value| matches!(value, Json::Obj(_)))
        .cloned()
        .unwrap_or(Json::Null);
    for entry in eu::json_array(doc.get("engine_binaries")) {
        if entry.get("name").and_then(Json::as_str) == Some("adjudicate") {
            return entry
                .get("sha256")
                .and_then(Json::as_str)
                .unwrap_or("")
                .trim()
                .to_ascii_lowercase();
        }
    }
    String::new()
}

pub fn build_adjudication_for_record(root: &Path, record: &Json) -> (Option<Json>, Vec<String>) {
    if let Err(message) = reuse_guard::refuse_json("evidence_adjudication record", record) {
        return (None, vec![message]);
    }
    let path = match adjudication_source_path(root, record) {
        Some(path) => path,
        None => {
            return (
                None,
                vec![format!(
                    "capture-log-unavailable:{}",
                    gov_util::py_repr("None")
                )],
            );
        }
    };
    if !path.is_file() {
        return (
            None,
            vec![format!(
                "capture-log-unavailable:{}",
                gov_util::py_repr(&path.to_string_lossy())
            )],
        );
    }
    let raw = match fs::read(&path) {
        Ok(raw) => raw,
        Err(error) => {
            return (None, vec![format!("capture-log-unreadable:{error}")]);
        }
    };
    let decompressed = match eu::gzip_decompress(&raw) {
        Ok(bytes) => bytes,
        Err(error) => {
            return (None, vec![format!("capture-log-unreadable:{error}")]);
        }
    };
    let text = String::from_utf8_lossy(&decompressed).to_string();
    let statement = record.get("statement").cloned().unwrap_or(Json::Null);
    let certificate = record.get("certificate").cloned().unwrap_or(Json::Null);
    let artifact = record.get("artifact").cloned().unwrap_or(Json::Null);
    let rel = eu::rel_to_root(root, &path);
    let task = record
        .get("task")
        .and_then(Json::as_str)
        .unwrap_or("")
        .to_string();
    let certificate_sha = certificate
        .get("sha256")
        .and_then(Json::as_str)
        .unwrap_or("")
        .trim()
        .to_ascii_lowercase();
    let statement_sha = statement
        .get("expected_statement_sha256")
        .and_then(Json::as_str)
        .unwrap_or("")
        .trim()
        .to_ascii_lowercase();
    let artifact_sha = artifact
        .get("sha256")
        .and_then(Json::as_str)
        .unwrap_or("")
        .trim()
        .to_ascii_lowercase();
    let statement_file_sha = statement
        .get("file_sha256")
        .and_then(Json::as_str)
        .unwrap_or("")
        .trim()
        .to_ascii_lowercase();
    let adjudicator_sha = record_adjudicator_sha(record);
    adjudication_event_entry(
        &rel,
        &text,
        &task,
        &certificate_sha,
        &statement_sha,
        &artifact_sha,
        &statement_file_sha,
        &adjudicator_sha,
    )
}

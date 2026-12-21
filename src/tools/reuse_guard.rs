//! Reuse-safety gate: conservative detection and fail-closed refusal of
//! reused verdicts at admission, sealed-capture, reserve and official-census
//! boundaries (T11.134.2).
//!
//! Reusing a recorded verdict decides the verdict without executing the
//! independent checker. Those gate paths must always replay through the
//! kernel, so any evidence/report that carries a reuse marker is refused
//! rather than trusted. Detection is deliberately conservative: JSON is
//! inspected structurally, and text/NDJSON/human input is matched only on
//! explicit key/value markers, never on an ordinary sentence that happens to
//! mention a reuse field name.

use crate::tools::json::{self, Json};
use crate::tools::measurement_util::PValue;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReuseMarker {
    /// Machine-readable marker kind: `reused_from`, `outcome_class` or
    /// `execution_reuse`.
    pub kind: &'static str,
    /// Human-readable detail naming the marker and its value.
    pub detail: String,
}

impl ReuseMarker {
    fn new(kind: &'static str, detail: impl Into<String>) -> Self {
        ReuseMarker {
            kind,
            detail: detail.into(),
        }
    }
}

fn non_empty_str(value: &Json) -> Option<String> {
    match value {
        Json::Str(text) if !text.trim().is_empty() => Some(text.clone()),
        _ => None,
    }
}

fn p_non_empty_str(value: &PValue) -> Option<String> {
    match value {
        PValue::Str(text) if !text.trim().is_empty() => Some(text.clone()),
        _ => None,
    }
}

fn detect_json_object(map: &std::collections::BTreeMap<String, Json>) -> Option<ReuseMarker> {
    if let Some(value) = map.get("reused_from") {
        if let Some(id) = non_empty_str(value) {
            return Some(ReuseMarker::new("reused_from", format!("reused_from={id}")));
        }
    }
    if let Some(value) = map.get("outcome_class") {
        if value.as_str() == Some("REUSED") {
            return Some(ReuseMarker::new("outcome_class", "outcome_class=REUSED"));
        }
    }
    if let Some(Json::Obj(inner)) = map.get("execution_reuse") {
        let reused = inner.get("reused").and_then(Json::as_bool) == Some(true);
        let decision = inner.get("decision").and_then(Json::as_str) == Some("reused");
        if reused || decision {
            return Some(ReuseMarker::new(
                "execution_reuse",
                "execution_reuse.reused=true",
            ));
        }
    }
    // Recurse into nested values so embedded completion reports (for example
    // `runs inspect` output carrying `result`) are also caught.
    for (key, value) in map {
        if key == "matched" || key == "spec" || key == "source_meta" {
            continue;
        }
        if let Some(marker) = detect_json(value) {
            return Some(marker);
        }
    }
    None
}

/// Conservative structural detection of reuse markers in a JSON value.
pub fn detect_json(value: &Json) -> Option<ReuseMarker> {
    match value {
        Json::Obj(map) => detect_json_object(map),
        Json::Arr(items) => items.iter().find_map(detect_json),
        _ => None,
    }
}

fn detect_pvalue_object(map: &[(String, PValue)]) -> Option<ReuseMarker> {
    if let Some(value) = map
        .iter()
        .find(|(key, _)| key == "reused_from")
        .map(|(_, v)| v)
    {
        if let Some(id) = p_non_empty_str(value) {
            return Some(ReuseMarker::new("reused_from", format!("reused_from={id}")));
        }
    }
    if let Some(value) = map
        .iter()
        .find(|(key, _)| key == "outcome_class")
        .map(|(_, v)| v)
    {
        if value.as_str() == Some("REUSED") {
            return Some(ReuseMarker::new("outcome_class", "outcome_class=REUSED"));
        }
    }
    if let Some(PValue::Obj(inner)) = map
        .iter()
        .find(|(key, _)| key == "execution_reuse")
        .map(|(_, v)| v)
    {
        let reused = inner
            .iter()
            .find(|(key, _)| key.as_str() == "reused")
            .map(|(_, v)| v.as_bool() == Some(true))
            .unwrap_or(false);
        let decision = inner
            .iter()
            .find(|(key, _)| key.as_str() == "decision")
            .map(|(_, v)| v.as_str() == Some("reused"))
            .unwrap_or(false);
        if reused || decision {
            return Some(ReuseMarker::new(
                "execution_reuse",
                "execution_reuse.reused=true",
            ));
        }
    }
    for (key, value) in map {
        if key == "matched" || key == "spec" || key == "source_meta" {
            continue;
        }
        if let Some(marker) = detect_pvalue(value) {
            return Some(marker);
        }
    }
    None
}

/// Conservative structural detection of reuse markers in a `PValue` document
/// used by the Python-compatible tooling ports.
pub fn detect_pvalue(value: &PValue) -> Option<ReuseMarker> {
    match value {
        PValue::Obj(map) => detect_pvalue_object(map),
        PValue::Arr(items) => items.iter().find_map(detect_pvalue),
        _ => None,
    }
}

fn rest_after_marker<'a>(line: &'a str, marker: &str) -> Option<&'a str> {
    let index = line.find(marker)?;
    Some(&line[index + marker.len()..])
}

fn quoted_or_bare_value(rest: &str) -> Option<String> {
    let trimmed = rest.trim_start();
    let trimmed = trimmed.strip_prefix(':').unwrap_or(trimmed).trim_start();
    let trimmed = trimmed.strip_prefix('=').unwrap_or(trimmed).trim_start();
    if trimmed.is_empty() {
        return None;
    }
    let lowered = trimmed.to_ascii_lowercase();
    if lowered.starts_with("null") || lowered.starts_with("none") || lowered.starts_with("false") {
        return None;
    }
    if let Some(rest) = trimmed.strip_prefix('"') {
        let end = rest.find('"')?;
        let value = &rest[..end];
        if value.trim().is_empty() {
            return None;
        }
        return Some(value.to_string());
    }
    let token: String = trimmed
        .chars()
        .take_while(|ch| !ch.is_whitespace() && *ch != ',' && *ch != '}')
        .collect();
    let token = token.trim_matches(['"', '\'']).trim().to_string();
    if token.is_empty() || token == "null" || token == "None" {
        None
    } else {
        Some(token)
    }
}

fn detect_line(line: &str) -> Option<ReuseMarker> {
    let trimmed = line.trim();
    if trimmed.is_empty() {
        return None;
    }
    // Structured JSON / NDJSON line: inspect structurally first.
    if trimmed.starts_with('{') || trimmed.starts_with('[') {
        if let Ok(value) = json::parse(trimmed.as_bytes()) {
            if let Some(marker) = detect_json(&value) {
                return Some(marker);
            }
            return None;
        }
    }
    // Human/plain-text markers require an explicit key/value form, never a
    // bare mention of the field name in prose.
    for (marker, kind) in [
        ("\"outcome_class\"", "outcome_class"),
        ("outcome_class:", "outcome_class"),
        ("outcome_class=", "outcome_class"),
    ] {
        if let Some(rest) = rest_after_marker(trimmed, marker) {
            if let Some(value) = quoted_or_bare_value(rest) {
                if value.eq_ignore_ascii_case("REUSED") {
                    return Some(ReuseMarker::new(kind, "outcome_class=REUSED"));
                }
            }
        }
    }
    for (marker, kind) in [
        ("\"reused_from\"", "reused_from"),
        ("reused_from:", "reused_from"),
        ("reused_from=", "reused_from"),
    ] {
        if let Some(rest) = rest_after_marker(trimmed, marker) {
            if let Some(value) = quoted_or_bare_value(rest) {
                if !value.eq_ignore_ascii_case("null") && !value.eq_ignore_ascii_case("none") {
                    return Some(ReuseMarker::new(kind, format!("reused_from={value}")));
                }
            }
        }
    }
    // `execution_reuse` textual line with reused=true / decision=reused.
    if trimmed.contains("execution_reuse")
        && (trimmed.contains("\"reused\":true")
            || trimmed.contains("\"reused\": true")
            || trimmed.contains("reused=true")
            || trimmed.contains("\"decision\":\"reused\"")
            || trimmed.contains("\"decision\": \"reused\""))
    {
        return Some(ReuseMarker::new(
            "execution_reuse",
            "execution_reuse.reused=true",
        ));
    }
    None
}

/// Conservative detection in text/NDJSON/human output.
pub fn detect_text(text: &str) -> Option<ReuseMarker> {
    for line in text.lines() {
        if let Some(marker) = detect_line(line) {
            return Some(marker);
        }
    }
    None
}

pub fn refusal_message(context: &str, marker: &ReuseMarker) -> String {
    format!(
        "reused-evidence-refused: {context} refuses reused verdict evidence ({}) because reuse decides a verdict without executing the independent checker; this path always replays through the kernel",
        marker.detail
    )
}

/// Fail-closed refusal for JSON ingestion.
pub fn refuse_json(context: &str, value: &Json) -> Result<(), String> {
    match detect_json(value) {
        Some(marker) => Err(refusal_message(context, &marker)),
        None => Ok(()),
    }
}

/// Fail-closed refusal for JSON ingestion at a boundary that reads text then parses.
pub fn refuse_json_text(context: &str, text: &str) -> Result<(), String> {
    if let Ok(value) = json::parse(text.trim().as_bytes()) {
        if let Some(marker) = detect_json(&value) {
            return Err(refusal_message(context, &marker));
        }
    }
    refuse_text(context, text)
}

pub fn refuse_text(context: &str, text: &str) -> Result<(), String> {
    match detect_text(text) {
        Some(marker) => Err(refusal_message(context, &marker)),
        None => Ok(()),
    }
}

pub fn refuse_pvalue(context: &str, value: &PValue) -> Result<(), String> {
    match detect_pvalue(value) {
        Some(marker) => Err(refusal_message(context, &marker)),
        None => Ok(()),
    }
}

pub fn refuse_pvalue_text(context: &str, text: &str) -> Result<(), String> {
    refuse_text(context, text)
}

/// Structured CLI refusal used by admission/verify-side gates.
pub fn structured_refusal(
    context: &str,
    marker: &ReuseMarker,
) -> crate::tools::observability::StructuredError {
    use crate::tools::json::Json;
    use crate::tools::observability::{ErrorClass, StructuredError};
    StructuredError::new(ErrorClass::Refused, refusal_message(context, marker))
        .with_recovery(
            "discard the reused report and rerun the target through the kernel so a fresh independently checked verdict is recorded",
        )
        .with_detail(Json::object([
            (
                "reason_code",
                Json::Str("reused-evidence-refused".to_string()),
            ),
            ("gate", Json::Str(context.to_string())),
            ("marker", Json::Str(marker.kind.to_string())),
            ("detail", Json::Str(marker.detail.clone())),
        ]))
}

/// Convenience predicate for callers that only need a boolean.
pub fn is_reused_json(value: &Json) -> bool {
    detect_json(value).is_some()
}

pub fn is_reused_text(text: &str) -> bool {
    detect_text(text).is_some()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_json_reuse_markers_and_ignores_fresh() {
        let fresh = Json::object([
            ("verdict", Json::Str("verified".to_string())),
            ("outcome_class", Json::Str("VERIFIED".to_string())),
            ("reused_from", Json::Null),
            (
                "execution_reuse",
                Json::object([
                    ("decision", Json::Str("recomputed".to_string())),
                    ("reused", Json::Bool(false)),
                ]),
            ),
        ]);
        assert!(detect_json(&fresh).is_none());
        let reused = Json::object([("reused_from", Json::Str("run-123".to_string()))]);
        assert_eq!(detect_json(&reused).unwrap().kind, "reused_from");
        let outcome = Json::object([("outcome_class", Json::Str("REUSED".to_string()))]);
        assert_eq!(detect_json(&outcome).unwrap().kind, "outcome_class");
        let exec = Json::object([(
            "execution_reuse",
            Json::object([("reused", Json::Bool(true))]),
        )]);
        assert_eq!(detect_json(&exec).unwrap().kind, "execution_reuse");
        // Nested embedded result is caught.
        let nested = Json::object([(
            "result",
            Json::object([("reused_from", Json::Str("run-9".to_string()))]),
        )]);
        assert!(detect_json(&nested).is_some());
    }

    #[test]
    fn detects_text_and_ignores_normal_prose() {
        assert!(detect_text("This report explains how reused_from is recorded.").is_none());
        assert!(detect_text("the outcome_class is documented elsewhere").is_none());
        assert!(refuse_text("gate", "reused_from: run-1").is_err());
        assert!(refuse_text("gate", "outcome_class: REUSED").is_err());
        assert!(refuse_text("gate", "  outcome_class: VERIFIED").is_ok());
        assert!(refuse_text("gate", "{\"outcome_class\":\"REUSED\"}").is_err());
        assert!(refuse_text(
            "gate",
            "{\"reused_from\":\"run-1\",\"verdict\":\"verified\"}\noutcome_class: REUSED"
        )
        .is_err());
        assert!(refuse_text("gate", "reused_from: null\noutcome_class: VERIFIED").is_ok());
        // A fresh JSON report passes even if field names are mentioned.
        let fresh = Json::object([(
            "detail",
            Json::Str("mentions reused_from and outcome_class: REUSED? no".to_string()),
        )]);
        assert!(refuse_json("gate", &fresh).is_ok());
    }
}

//! Typed claims, assessments and evidence residuals (T11.131.2a port of
//! `tools/claim_assessment.py`). **Not on the verdict path.**
//!
//! Reads committed evidence bytes and answers which required evidence roles are
//! actually validated for a claim, and what is missing. Prose is never
//! authority; the residual is derived from files on disk.
//!
//! All seven role kinds are native ports: `admission_record`,
//! `construction_record` and `evidence_bundle` delegate to the native
//! `evidence_bound`, `evidence_construction` and `evidence_bundle` validators
//! (T11.131.2b); `checked_verdict`, `dependency_closure`, `refusal` and
//! `sibling_transfer` are native with recorded parity fixtures.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

use crate::tools::evidence_bound;
use crate::tools::evidence_bundle;
use crate::tools::evidence_construction;
use crate::tools::evidence_util;
use crate::tools::json::{self, Json};
use crate::tools::sha256;

pub const SCHEMA: &str = "tekmerion.claim/1";
pub const ASSESSMENT_SCHEMA: &str = "tekmerion.claim-assessment/1";

pub const KINDS: &[&str] = &[
    "checked_verdict",
    "admission_record",
    "construction_record",
    "evidence_bundle",
    "dependency_closure",
    "refusal",
    "sibling_transfer",
];
pub const TRANSITIONS: &[&str] = &["checked", "admitted", "generalises", "refuted", "stale"];
pub const STATUSES: &[&str] = &["ESTABLISHED", "UNRESOLVED", "REFUTED", "STALE"];

/// Legacy deferred-capability vocabulary kept for diagnostic compatibility;
/// no role kind is deferred since T11.131.2b.
pub const DEFERRED_KINDS: &[&str] = &[];
pub const DEFERRED_CAPABILITY_PREFIX: &str = "deferred-authority:evidence_dimensions:";

pub const EXIT_ESTABLISHED: i32 = 0;
pub const EXIT_NOT_ESTABLISHED: i32 = 1;
pub const EXIT_USAGE: i32 = 2;

fn implemented_capability(capability: &str) -> bool {
    KINDS.contains(&capability)
        || matches!(capability, "sha256-digest" | "json-parse" | "markdown-scan")
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClaimError(pub String);

impl std::fmt::Display for ClaimError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

fn py_repr(text: &str) -> String {
    format!("'{}'", text.replace('\\', "\\\\").replace('\'', "\\'"))
}

fn py_value_string(value: Option<&Json>) -> String {
    match value {
        None | Some(Json::Null) => String::new(),
        Some(Json::Str(text)) => text.clone(),
        Some(Json::Bool(true)) => "True".to_string(),
        Some(Json::Bool(false)) => "False".to_string(),
        Some(Json::Int(n)) => n.to_string(),
        Some(Json::UInt(n)) => n.to_string(),
        Some(Json::Num(n)) => n.to_string(),
        Some(Json::Arr(_)) | Some(Json::Obj(_)) => json::encode(value.unwrap()),
    }
}

fn normalized_value(value: Option<&Json>) -> String {
    py_value_string(value).trim().to_ascii_lowercase()
}

fn normalized_str(value: &str) -> String {
    value.trim().to_ascii_lowercase()
}

fn is_hex64_lower(value: &str) -> bool {
    value.len() == 64
        && value
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

pub fn normalize_target(raw: Option<&Json>) -> Result<Json, ClaimError> {
    match raw {
        Some(Json::Str(text)) => {
            let name = text.trim();
            if name.is_empty() {
                return Err(ClaimError("target must be a non-empty string".into()));
            }
            Ok(Json::object([
                ("kind", Json::Str("theorem".into())),
                ("name", Json::Str(name.to_string())),
                ("task", Json::Str(name.to_string())),
            ]))
        }
        Some(Json::Obj(map)) => {
            let pick = |keys: &[&str]| -> String {
                for key in keys {
                    if let Some(value) = map.get(*key) {
                        let text = py_value_string(Some(value));
                        if !text.is_empty() && text != "None" {
                            return text.trim().to_string();
                        }
                    }
                }
                String::new()
            };
            let name_raw = {
                let first = map.get("name").map(|v| py_value_string(Some(v)));
                if first.as_deref().map(|s| !s.is_empty()).unwrap_or(false) {
                    first.unwrap()
                } else {
                    let theorem = map.get("theorem").map(|v| py_value_string(Some(v)));
                    if theorem.as_deref().map(|s| !s.is_empty()).unwrap_or(false) {
                        theorem.unwrap()
                    } else {
                        map.get("task")
                            .map(|v| py_value_string(Some(v)))
                            .unwrap_or_default()
                    }
                }
            };
            let name = name_raw.trim().to_string();
            let task_raw = map
                .get("task")
                .map(|v| py_value_string(Some(v)))
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| name.clone());
            let task = task_raw.trim().to_string();
            let kind = map
                .get("kind")
                .map(|v| py_value_string(Some(v)))
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| "theorem".into());
            if name.is_empty() && task.is_empty() {
                return Err(ClaimError("target must name a theorem or task".into()));
            }
            let _ = pick;
            let final_name = if name.is_empty() {
                task.clone()
            } else {
                name.clone()
            };
            let final_task = if task.is_empty() { name } else { task };
            Ok(Json::object([
                ("kind", Json::Str(kind.trim().to_string())),
                ("name", Json::Str(final_name)),
                ("task", Json::Str(final_task)),
            ]))
        }
        _ => Err(ClaimError("target must be a string or an object".into())),
    }
}

fn target_tokens(claim_target: &Json, role: &Json) -> Vec<String> {
    let mut values: BTreeSet<String> = BTreeSet::new();
    let name = normalized_value(claim_target.get("name"));
    if !name.is_empty() {
        values.insert(name);
    }
    let task = normalized_value(claim_target.get("task"));
    if !task.is_empty() {
        values.insert(task);
    }
    let role_target = normalized_value(role.get("target"));
    if !role_target.is_empty() {
        values.insert(role_target);
    }
    values.into_iter().collect()
}

fn field_names_target(value: Option<&Json>, tokens: &[String]) -> bool {
    let text = normalized_value(value);
    if text.is_empty() {
        return false;
    }
    tokens
        .iter()
        .any(|token| token == &text || text.contains(token.as_str()) || token.contains(&text))
}

fn clean_line(line: &str) -> String {
    let trimmed = line.trim();
    let stripped = trimmed.trim_start_matches(|c: char| ">*-+ \t".contains(c));
    let replaced = stripped.replace('`', "").replace('*', "");
    replaced.trim().to_string()
}

fn is_field_key_char(c: char, first: bool) -> bool {
    if first {
        c.is_ascii_alphabetic() || c == '_'
    } else {
        c.is_ascii_alphanumeric() || c == '_'
    }
}

fn parse_verdict_fields(text: &str) -> BTreeMap<String, String> {
    let chars: Vec<char> = text.chars().collect();
    let mut fields = BTreeMap::new();
    let mut i = 0usize;
    while i < chars.len() {
        if !is_field_key_char(chars[i], true) {
            i += 1;
            continue;
        }
        let mut j = i + 1;
        while j < chars.len() && is_field_key_char(chars[j], false) {
            j += 1;
        }
        if j < chars.len() && chars[j] == '=' {
            let key: String = chars[i..j].iter().collect();
            let mut k = j + 1;
            let value: String;
            if k < chars.len() && chars[k] == '"' {
                let mut end = k + 1;
                while end < chars.len() && chars[end] != '"' {
                    end += 1;
                }
                if end < chars.len() {
                    value = chars[k..=end].iter().collect();
                    k = end + 1;
                } else {
                    // `\S+` fallback would not apply cleanly; Python `"[^"]*"`
                    // also fails here, so no match at this position.
                    i = j + 1;
                    continue;
                }
            } else if k < chars.len() && chars[k] == '[' {
                let mut end = k + 1;
                while end < chars.len() && chars[end] != ']' {
                    end += 1;
                }
                if end < chars.len() {
                    value = chars[k..=end].iter().collect();
                    k = end + 1;
                } else {
                    i = j + 1;
                    continue;
                }
            } else {
                let mut end = k;
                while end < chars.len() && !chars[end].is_whitespace() {
                    end += 1;
                }
                if end == k {
                    i = j + 1;
                    continue;
                }
                value = chars[k..end].iter().collect();
                k = end;
            }
            let trimmed = value.trim().trim_matches('"').to_string();
            fields.insert(key.to_ascii_lowercase(), trimmed);
            i = k;
            continue;
        }
        i = j;
    }
    fields
}

pub fn parse_verdict_line(line: &str) -> Option<Json> {
    let text = clean_line(line);
    let is_checked = text.starts_with("CheckedVerdict");
    let is_verdict = text.starts_with("===VERDICT===");
    if !is_checked && !is_verdict {
        return None;
    }
    let mut fields = parse_verdict_fields(&text);
    let mut status = normalized_value(fields.get("status").map(|s| Json::Str(s.clone())).as_ref());
    if is_checked && status.is_empty() {
        status = "checked".to_string();
    }
    fields.insert("_status".to_string(), status);
    fields.insert("_raw".to_string(), text);
    Some(Json::Obj(
        fields.into_iter().map(|(k, v)| (k, Json::Str(v))).collect(),
    ))
}

pub fn find_verdict(text: &str, object_sha256: &str) -> Option<Json> {
    let wanted = normalized_str(object_sha256);
    for line in text.lines() {
        let Some(fields) = parse_verdict_line(line) else {
            continue;
        };
        if fields.get_str("_status") != Some("checked") {
            continue;
        }
        if !wanted.is_empty() && normalized_value(fields.get("object_sha256")) != wanted {
            continue;
        }
        return Some(fields);
    }
    None
}

// ---------------------------------------------------------------------------
// Role results and residuals
// ---------------------------------------------------------------------------

#[derive(Debug, Clone)]
pub struct RoleResult {
    pub role: String,
    pub kind: String,
    pub path: String,
    pub expected_sha256: String,
    pub state: String,
    pub detail: String,
    pub observed_sha256: String,
    pub supported_transitions: Vec<String>,
    pub declared_transition: String,
    pub capability: String,
    pub refutes: bool,
    pub extra: BTreeMap<String, Json>,
}

impl RoleResult {
    pub fn as_json(&self) -> Json {
        Json::object([
            ("role", Json::Str(self.role.clone())),
            ("kind", Json::Str(self.kind.clone())),
            ("path", Json::Str(self.path.clone())),
            ("expected_sha256", Json::Str(self.expected_sha256.clone())),
            ("observed_sha256", Json::Str(self.observed_sha256.clone())),
            ("state", Json::Str(self.state.clone())),
            ("detail", Json::Str(self.detail.clone())),
            (
                "supported_transitions",
                Json::array(
                    self.supported_transitions
                        .iter()
                        .map(|s| Json::Str(s.clone())),
                ),
            ),
            (
                "declared_transition",
                Json::Str(self.declared_transition.clone()),
            ),
            ("capability", Json::Str(self.capability.clone())),
            ("refutes", Json::Bool(self.refutes)),
            ("extra", Json::Obj(self.extra.clone())),
        ])
    }

    fn validated(mut self, transitions: &[&str], detail: impl Into<String>) -> RoleResult {
        self.state = "validated".into();
        self.supported_transitions = transitions.iter().map(|s| (*s).to_string()).collect();
        self.detail = detail.into();
        self
    }

    fn invalid(mut self, reason: &str, detail: &str) -> RoleResult {
        self.state = "invalid".into();
        self.detail = if detail.is_empty() {
            reason.to_string()
        } else {
            format!("{reason}: {detail}")
        };
        self
    }
}

pub fn residual_item(
    residual_class: &str,
    role: &str,
    kind: &str,
    path: &str,
    reason: &str,
    transition: &str,
    capability: &str,
    detail: &str,
) -> Json {
    Json::object([
        ("class", Json::Str(residual_class.into())),
        ("role", Json::Str(role.into())),
        ("kind", Json::Str(kind.into())),
        ("path", Json::Str(path.into())),
        ("reason", Json::Str(reason.into())),
        ("transition", Json::Str(transition.into())),
        ("capability", Json::Str(capability.into())),
        ("detail", Json::Str(detail.into())),
    ])
}

fn residual_order(class: &str) -> i64 {
    match class {
        "MissingEvidence" => 0,
        "MissingMechanism" => 1,
        "MissingCapability" => 2,
        _ => 99,
    }
}

fn residual_sort_key(item: &Json) -> (i64, String, String, String, String) {
    (
        residual_order(item.get_str("class").unwrap_or("")),
        item.get_str("role").unwrap_or("").to_string(),
        item.get_str("transition").unwrap_or("").to_string(),
        item.get_str("capability").unwrap_or("").to_string(),
        item.get_str("detail").unwrap_or("").to_string(),
    )
}

// ---------------------------------------------------------------------------
// Claim loading and schema
// ---------------------------------------------------------------------------

pub fn load_claim(path: &Path) -> Result<Json, ClaimError> {
    let data = fs::read(path).map_err(|error| {
        ClaimError(format!(
            "cannot read claim file {}: {error}",
            path.display()
        ))
    })?;
    let claim = json::parse_exact(&data).map_err(|error| {
        ClaimError(format!(
            "claim file {} is not valid JSON: {error}",
            path.display()
        ))
    })?;
    if !matches!(claim, Json::Obj(_)) {
        return Err(ClaimError("claim must be a JSON object".into()));
    }
    Ok(claim)
}

pub fn validate_claim_schema(claim: &Json) -> Result<Json, ClaimError> {
    let schema = py_value_string(claim.get("schema")).trim().to_string();
    if schema != SCHEMA {
        return Err(ClaimError(format!(
            "schema must be {SCHEMA}, got {}",
            py_repr(&py_value_string(claim.get("schema")))
        )));
    }
    let claim_id = py_value_string(claim.get("id")).trim().to_string();
    if claim_id.is_empty() {
        return Err(ClaimError("id must be a non-empty string".into()));
    }
    let statement = py_value_string(claim.get("statement")).trim().to_string();
    if statement.is_empty() {
        return Err(ClaimError(
            "statement must be a non-empty string (descriptive prose only)".into(),
        ));
    }
    let target = normalize_target(claim.get("target"))?;
    let transition = normalized_value(claim.get("transition"));
    if !TRANSITIONS.contains(&transition.as_str()) {
        return Err(ClaimError(format!(
            "transition must be one of {}; got {}",
            TRANSITIONS.join(", "),
            py_repr(&transition)
        )));
    }
    let raw_required = match claim.get("required") {
        None => Vec::new(),
        Some(Json::Arr(items)) => items.clone(),
        _ => return Err(ClaimError("required must be a list".into())),
    };
    let mut required = Vec::new();
    let mut seen_roles: BTreeSet<String> = BTreeSet::new();
    for (index, item) in raw_required.iter().enumerate() {
        let Json::Obj(map) = item else {
            return Err(ClaimError(format!("required[{index}] must be an object")));
        };
        let role = py_value_string(map.get("role")).trim().to_string();
        if role.is_empty() {
            return Err(ClaimError(format!(
                "required[{index}].role must be a non-empty string"
            )));
        }
        if !seen_roles.insert(role.clone()) {
            return Err(ClaimError(format!(
                "duplicate required role {}",
                py_repr(&role)
            )));
        }
        let kind = normalized_value(map.get("kind"));
        if !KINDS.contains(&kind.as_str()) {
            return Err(ClaimError(format!(
                "required[{index}].kind must be one of {}; got {}",
                KINDS.join(", "),
                py_repr(&kind)
            )));
        }
        let path = py_value_string(map.get("path")).trim().to_string();
        if path.is_empty() {
            return Err(ClaimError(format!(
                "required[{index}].path must be a non-empty string"
            )));
        }
        let digest = normalized_value(map.get("sha256"));
        if !is_hex64_lower(&digest) {
            return Err(ClaimError(format!(
                "required[{index}].sha256 must be 64 hex characters"
            )));
        }
        let role_transition = normalized_value(map.get("transition"));
        if !role_transition.is_empty() && !TRANSITIONS.contains(&role_transition.as_str()) {
            return Err(ClaimError(format!(
                "required[{index}].transition must be one of {}",
                TRANSITIONS.join(", ")
            )));
        }
        let capability = py_value_string(map.get("capability")).trim().to_string();
        required.push(Json::object([
            ("role", Json::Str(role)),
            ("kind", Json::Str(kind)),
            ("path", Json::Str(path)),
            ("sha256", Json::Str(digest)),
            (
                "target",
                Json::Str(py_value_string(map.get("target")).trim().to_string()),
            ),
            ("transition", Json::Str(role_transition)),
            ("capability", Json::Str(capability)),
            (
                "bundle_root",
                Json::Str(py_value_string(map.get("bundle_root")).trim().to_string()),
            ),
            (
                "variant_object_sha256",
                Json::Str(normalized_value(map.get("variant_object_sha256"))),
            ),
            (
                "answer_marker",
                Json::Str(py_value_string(map.get("answer_marker")).trim().to_string()),
            ),
            (
                "object_sha256",
                Json::Str(normalized_value(map.get("object_sha256"))),
            ),
            (
                "answer_sha256",
                Json::Str(normalized_value(map.get("answer_sha256"))),
            ),
            (
                "conclusion_sha256",
                Json::Str(normalized_value(map.get("conclusion_sha256"))),
            ),
        ]));
    }
    let mut chain = Vec::new();
    if let Some(raw_chain) = claim.get("chain") {
        if !raw_chain.is_null() {
            let Json::Arr(names) = raw_chain else {
                return Err(ClaimError("chain must be a list of role names".into()));
            };
            for name in names {
                let Some(name) = name.as_str() else {
                    return Err(ClaimError("chain must be a list of role names".into()));
                };
                if !seen_roles.contains(name) {
                    return Err(ClaimError(format!(
                        "chain names an undeclared role {}",
                        py_repr(name)
                    )));
                }
                chain.push(Json::Str(name.to_string()));
            }
        }
    }
    Ok(Json::object([
        ("schema", Json::Str(SCHEMA.into())),
        ("id", Json::Str(claim_id)),
        ("statement", Json::Str(statement)),
        ("target", target),
        ("transition", Json::Str(transition)),
        ("required", Json::Arr(required)),
        ("chain", Json::Arr(chain)),
    ]))
}

// ---------------------------------------------------------------------------
// Kind validators
// ---------------------------------------------------------------------------

fn role_get<'a>(role: &'a Json, key: &str) -> &'a str {
    role.get_str(key).unwrap_or("")
}

pub fn validate_checked_verdict(
    result: RoleResult,
    role: &Json,
    text: &str,
    tokens: &[String],
) -> RoleResult {
    let wanted = {
        let variant = role_get(role, "variant_object_sha256");
        if !variant.is_empty() {
            variant.to_string()
        } else {
            role_get(role, "object_sha256").to_string()
        }
    };
    if let Err(message) =
        crate::tools::reuse_guard::refuse_text("claim_assessment checked_verdict", text)
    {
        return result.invalid("reused-evidence-refused", &message);
    }
    let verdict = find_verdict(text, &wanted);
    let Some(verdict) = verdict else {
        if !wanted.is_empty() {
            return result.invalid("no-checked-verdict", &format!("object_sha256={wanted}"));
        }
        return result.invalid("no-checked-verdict", "");
    };
    if !tokens.is_empty()
        && !(field_names_target(verdict.get("theorem"), tokens)
            || field_names_target(verdict.get("source"), tokens))
    {
        let detail = {
            let theorem = verdict.get_str("theorem").unwrap_or("");
            if !theorem.is_empty() {
                theorem.to_string()
            } else {
                verdict.get_str("source").unwrap_or("").to_string()
            }
        };
        return result.invalid("target-mismatch", &detail);
    }
    for anchor in ["object_sha256", "answer_sha256", "conclusion_sha256"] {
        let expected = role_get(role, anchor);
        if !expected.is_empty() && normalized_value(verdict.get(anchor)) != expected {
            return result.invalid("verdict-anchor-mismatch", anchor);
        }
    }
    let mut extra = result.extra.clone();
    let mut verdict_fields = BTreeMap::new();
    if let Some(Json::Obj(map)) = Some(&verdict) {
        for (key, value) in map {
            if !key.starts_with('_') {
                verdict_fields.insert(key.clone(), value.clone());
            }
        }
    }
    extra.insert("verdict".to_string(), Json::Obj(verdict_fields));
    let mut updated = result;
    updated.extra = extra;
    updated.validated(&["checked"], "checked verdict line validated")
}

fn validate_dependency_closure(
    result: RoleResult,
    _role: &Json,
    text: &str,
    tokens: &[String],
) -> RoleResult {
    let Ok(record) = json::parse_exact(text.as_bytes()) else {
        return result.invalid("invalid-json", "");
    };
    if !matches!(record, Json::Obj(_)) {
        return result.invalid("record-not-an-object", "");
    }
    if !tokens.is_empty() {
        let candidate = if let Some(task) = record.get("task").filter(|v| is_truthy(v)) {
            Some(task.clone())
        } else {
            record.get("theorem").filter(|v| is_truthy(v)).cloned()
        };
        if let Some(candidate) = candidate {
            if !field_names_target(Some(&candidate), tokens) {
                return result.invalid("target-mismatch", &py_value_string(Some(&candidate)));
            }
        }
    }
    let mut status = String::new();
    for key in ["status", "verdict"] {
        if let Some(Json::Str(value)) = record.get(key) {
            status = normalized_str(value);
            break;
        }
    }
    if status.is_empty() {
        if let Some(closure) = record.get("closure").filter(|v| matches!(v, Json::Obj(_))) {
            let value = if let Some(v) = closure.get("status").filter(|v| is_truthy(v)) {
                Some(v)
            } else {
                closure.get("verdict").filter(|v| is_truthy(v))
            };
            if let Some(v) = value {
                status = normalized_value(Some(v));
            }
        }
    }
    if !["pass", "ok", "closed", "valid", "checked", "admitted"].contains(&status.as_str()) {
        let detail = if status.is_empty() {
            "status-missing".to_string()
        } else {
            status.clone()
        };
        return result.invalid("closure-not-pass", &detail);
    }
    let transitions: &[&str] = if status == "admitted" {
        &["admitted"]
    } else {
        &["checked"]
    };
    let mut updated = result;
    updated
        .extra
        .insert("status".to_string(), Json::Str(status.clone()));
    updated.validated(transitions, &format!("dependency closure status {status}"))
}

fn is_truthy(value: &Json) -> bool {
    match value {
        Json::Null => false,
        Json::Bool(b) => *b,
        Json::Str(s) => !s.is_empty(),
        Json::Arr(items) => !items.is_empty(),
        Json::Obj(map) => !map.is_empty(),
        Json::Num(n) => *n != 0.0,
        Json::Int(n) => *n != 0,
        Json::UInt(n) => *n != 0,
    }
}

fn validate_refusal(result: RoleResult, _role: &Json, text: &str, tokens: &[String]) -> RoleResult {
    let Ok(record) = json::parse_exact(text.as_bytes()) else {
        return result.invalid("invalid-json", "");
    };
    if !matches!(record, Json::Obj(_)) {
        return result.invalid("record-not-an-object", "");
    }
    let status = normalized_value(record.get("status"));
    let refused = status == "refused" || record.get_bool("refused") == Some(true);
    if !refused {
        let detail = if status.is_empty() {
            "status-missing".to_string()
        } else {
            status
        };
        return result.invalid("not-a-refusal", &detail);
    }
    if !tokens.is_empty() && !field_names_target(record.get("task"), tokens) {
        return result.invalid("target-mismatch", &py_value_string(record.get("task")));
    }
    let reason = py_value_string(record.get("reason")).trim().to_string();
    let mut updated = result;
    updated.refutes = true;
    updated
        .extra
        .insert("refusal_reason".to_string(), Json::Str(reason.clone()));
    let detail = format!(
        "refusal recorded ({})",
        if reason.is_empty() {
            "no reason"
        } else {
            &reason
        }
    );
    updated.validated(&["refuted"], detail)
}

fn validate_sibling_transfer(
    result: RoleResult,
    role: &Json,
    text: &str,
    tokens: &[String],
) -> RoleResult {
    let marker = role_get(role, "answer_marker");
    let emission = text.lines().any(|line| {
        line.contains("wrote ")
            && line.contains(".answer")
            && line.contains("bytes=")
            && (marker.is_empty() || line.contains(marker))
    });
    if !emission {
        return result.invalid(
            "no-answer-emission",
            if marker.is_empty() {
                "any .answer marker"
            } else {
                marker
            },
        );
    }
    let variant_sha = role_get(role, "variant_object_sha256");
    let lower = text.to_ascii_lowercase();
    if !variant_sha.is_empty() && !lower.contains(&variant_sha.to_ascii_lowercase()) {
        return result.invalid("variant-object-not-named", variant_sha);
    }
    if !tokens.is_empty() && !tokens.iter().any(|token| lower.contains(token.as_str())) {
        return result.invalid("target-mismatch", "");
    }
    let verdict = if variant_sha.is_empty() {
        None
    } else {
        find_verdict(text, variant_sha)
    };
    let mut updated = result;
    if let Some(verdict) = verdict {
        let mut fields = BTreeMap::new();
        if let Json::Obj(map) = &verdict {
            for (key, value) in map {
                if !key.starts_with('_') {
                    fields.insert(key.clone(), value.clone());
                }
            }
        }
        updated
            .extra
            .insert("kernel_verdict".to_string(), Json::Obj(fields));
        let detail =
            format!("variant answer emitted and sealed kernel verdict present for {variant_sha}");
        return updated.validated(&["generalises"], detail);
    }
    updated
        .extra
        .insert("kernel_verdict".to_string(), Json::Null);
    let detail = format!(
        "variant answer emitted; no sealed-kernel verdict for object {}",
        if variant_sha.is_empty() {
            "?"
        } else {
            variant_sha
        }
    );
    updated.validated(&["transferred"], detail)
}

// ---------------------------------------------------------------------------
// Role and claim assessment
// ---------------------------------------------------------------------------

fn resolve_path(path: &str, repo_root: &Path) -> PathBuf {
    let candidate = Path::new(path);
    if candidate.is_absolute() {
        candidate.to_path_buf()
    } else {
        repo_root.join(candidate)
    }
}

pub fn validate_required_role(role: &Json, claim_target: &Json, repo_root: &Path) -> RoleResult {
    let role_name = role_get(role, "role").to_string();
    let kind = role_get(role, "kind").to_string();
    let role_path = role_get(role, "path").to_string();
    let expected_sha256 = role_get(role, "sha256").to_string();
    let declared_transition = role_get(role, "transition").to_string();
    let capability = role_get(role, "capability").to_string();
    let mut result = RoleResult {
        role: role_name,
        kind: kind.clone(),
        path: role_path.clone(),
        expected_sha256,
        state: "missing".into(),
        detail: String::new(),
        observed_sha256: String::new(),
        supported_transitions: Vec::new(),
        declared_transition,
        capability: capability.clone(),
        refutes: false,
        extra: BTreeMap::new(),
    };
    let tokens = target_tokens(claim_target, role);
    if !capability.is_empty() && !implemented_capability(&capability) {
        result.state = "unsupported_capability".into();
        result.detail = format!("capability {} is not implemented", py_repr(&capability));
        return result;
    }
    let path = resolve_path(&role_path, repo_root);
    let data = match fs::read(&path) {
        Ok(data) => data,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            result.state = "missing".into();
            result.detail = "required role is absent".into();
            return result;
        }
        Err(error) => {
            result.state = "unreadable".into();
            result.detail = format!("unreadable: {error}");
            return result;
        }
    };
    result.observed_sha256 = sha256::hex(&data);
    if result.observed_sha256 != role_get(role, "sha256") {
        result.state = "digest_mismatch".into();
        result.detail = format!(
            "recorded {} but the file is {}",
            role_get(role, "sha256"),
            result.observed_sha256
        );
        return result;
    }
    let text = match std::str::from_utf8(&data) {
        Ok(text) => text.to_string(),
        Err(error) => {
            result.state = "unreadable".into();
            result.detail = format!("not UTF-8: {error}");
            return result;
        }
    };
    if let Err(message) = crate::tools::reuse_guard::refuse_text(
        &format!("claim_assessment role {} ({kind})", result.role),
        &text,
    ) {
        result.state = "invalid".into();
        result.detail = format!("reused-evidence-refused: {message}");
        return result;
    }
    match kind.as_str() {
        "checked_verdict" => validate_checked_verdict(result, role, &text, &tokens),
        "construction_record" => {
            validate_construction_record_native(result, role, &path, &text, repo_root, &tokens)
        }
        "evidence_bundle" => {
            validate_evidence_bundle_native(result, role, &path, &text, repo_root, &tokens)
        }
        "admission_record" => {
            validate_admission_record_native(result, role, &path, &text, repo_root, &tokens)
        }
        "dependency_closure" => validate_dependency_closure(result, role, &text, &tokens),
        "refusal" => validate_refusal(result, role, &text, &tokens),
        "sibling_transfer" => validate_sibling_transfer(result, role, &text, &tokens),
        _ => {
            result.state = "invalid".into();
            result.detail = format!("unhandled kind {}", py_repr(&kind));
            result
        }
    }
}

fn first_refusal_lines(lines: &[String]) -> String {
    for line in lines {
        let stripped = line.trim();
        if let Some(rest) = stripped.strip_prefix("refuse ") {
            return rest.trim().to_string();
        }
    }
    "authority-refused".to_string()
}

fn validate_construction_record_native(
    result: RoleResult,
    _role: &Json,
    path: &Path,
    text: &str,
    repo_root: &Path,
    tokens: &[String],
) -> RoleResult {
    let record = match json::parse_exact(text.as_bytes()) {
        Ok(value) => value,
        Err(error) => return result.invalid("unreadable-record", &error),
    };
    if let Err(message) =
        crate::tools::reuse_guard::refuse_json("claim_assessment construction_record", &record)
    {
        return result.invalid("reused-evidence-refused", &message);
    }
    if !matches!(record, Json::Obj(_)) {
        return result.invalid("record-not-an-object", "");
    }
    if !tokens.is_empty() {
        let theorem = record
            .get("sealed_verdict")
            .filter(|v| matches!(v, Json::Obj(_)))
            .and_then(|s| s.get("theorem"));
        if !(field_names_target(record.get("task"), tokens) || field_names_target(theorem, tokens))
        {
            return result.invalid("target-mismatch", &py_value_string(record.get("task")));
        }
    }
    let ctx = evidence_util::EvidenceContext::new(repo_root.to_path_buf());
    let issues = evidence_construction::validate_construction_record(&ctx, &record, path);
    if !issues.is_empty() {
        return result.invalid("construction-record-refused", &issues[0]);
    }
    let status = normalized_value(
        record
            .get("sealed_verdict")
            .filter(|v| matches!(v, Json::Obj(_)))
            .and_then(|v| v.get("status")),
    );
    let transitions: &[&str] = if status == "checked" {
        &["checked"]
    } else if status == "admitted" || status == "admission" {
        &["admitted"]
    } else {
        &[]
    };
    let mut result = result;
    result
        .extra
        .insert("sealed_status".into(), Json::Str(status.clone()));
    result.validated(
        transitions,
        format!(
            "construction record validated (sealed status {})",
            if status.is_empty() { "?" } else { &status }
        ),
    )
}

fn validate_evidence_bundle_native(
    result: RoleResult,
    role: &Json,
    path: &Path,
    text: &str,
    repo_root: &Path,
    tokens: &[String],
) -> RoleResult {
    let role_bundle_root = role.get_str("bundle_root").unwrap_or("");
    let bundle_root = if !role_bundle_root.is_empty() {
        resolve_path(role_bundle_root, repo_root)
    } else {
        path.parent()
            .unwrap_or_else(|| Path::new("."))
            .to_path_buf()
    };
    let manifest = match json::parse_exact(text.as_bytes()) {
        Ok(value) => value,
        Err(error) => return result.invalid("unreadable-manifest", &error),
    };
    if let Err(message) =
        crate::tools::reuse_guard::refuse_json("claim_assessment evidence_bundle", &manifest)
    {
        return result.invalid("reused-evidence-refused", &message);
    }
    if !matches!(manifest, Json::Obj(_)) {
        return result.invalid("manifest-not-an-object", "");
    }
    if !tokens.is_empty() && !field_names_target(manifest.get("task"), tokens) {
        return result.invalid("target-mismatch", &py_value_string(manifest.get("task")));
    }
    let ctx = evidence_util::EvidenceContext::new(repo_root.to_path_buf());
    let (rc, lines) = evidence_bundle::check_bundle_lines(
        &ctx,
        &bundle_root.to_string_lossy(),
        &path.to_string_lossy(),
    );
    if rc != 0 {
        return result.invalid("evidence-bundle-refused", &first_refusal_lines(&lines));
    }
    let verdict = manifest
        .get("verdict")
        .filter(|v| matches!(v, Json::Obj(_)))
        .cloned()
        .unwrap_or_else(|| Json::object(Vec::<(String, Json)>::new()));
    let status = normalized_value(verdict.get("status"));
    let transitions: &[&str] = if status == "checked" {
        &["checked"]
    } else if status == "admitted" || verdict.get("admitted").and_then(Json::as_bool) == Some(true)
    {
        &["admitted"]
    } else {
        &[]
    };
    let mut result = result;
    result.extra.insert(
        "verdict".into(),
        Json::object([
            ("status", Json::Str(status.clone())),
            (
                "admitted",
                Json::Bool(evidence_util::py_truthy(verdict.get("admitted"))),
            ),
        ]),
    );
    result.validated(
        transitions,
        format!(
            "evidence bundle validated (verdict status {})",
            if status.is_empty() { "?" } else { &status }
        ),
    )
}

fn validate_admission_record_native(
    result: RoleResult,
    _role: &Json,
    _path: &Path,
    text: &str,
    repo_root: &Path,
    tokens: &[String],
) -> RoleResult {
    let record = match json::parse_exact(text.as_bytes()) {
        Ok(value) => value,
        Err(error) => return result.invalid("unreadable-record", &error),
    };
    if let Err(message) =
        crate::tools::reuse_guard::refuse_json("claim_assessment admission_record", &record)
    {
        return result.invalid("reused-evidence-refused", &message);
    }
    if !matches!(record, Json::Obj(_)) {
        return result.invalid("record-not-an-object", "");
    }
    if !tokens.is_empty() {
        let theorem = record
            .get("verdict")
            .filter(|v| matches!(v, Json::Obj(_)))
            .and_then(|v| v.get("theorem"));
        if !(field_names_target(record.get("task"), tokens) || field_names_target(theorem, tokens))
        {
            return result.invalid("target-mismatch", &py_value_string(record.get("task")));
        }
    }
    let ctx = evidence_util::EvidenceContext::new(repo_root.to_path_buf());
    let recomputed = evidence_bound::recompute_bound_observation(&ctx, &record, true, None);
    if !recomputed.problems.is_empty() {
        let task_display = match record.get("task") {
            Some(value) => evidence_util::py_str(value),
            None => "?".to_string(),
        };
        return result.invalid(
            "admission-record-refused",
            &format!("{task_display}: {}", recomputed.problems[0]),
        );
    }
    let verdict_status = normalized_value(
        record
            .get("verdict")
            .filter(|v| matches!(v, Json::Obj(_)))
            .and_then(|v| v.get("status")),
    );
    let observation_status = normalized_value(
        record
            .get("observation")
            .filter(|v| matches!(v, Json::Obj(_)))
            .and_then(|v| v.get("status")),
    );
    let status = if !verdict_status.is_empty() {
        verdict_status
    } else {
        observation_status
    };
    let transitions: &[&str] = if status.is_empty() || status == "admitted" || status == "checked" {
        &["admitted"]
    } else {
        &[]
    };
    let mut result = result;
    result
        .extra
        .insert("status".into(), Json::Str(status.clone()));
    result.validated(
        transitions,
        format!(
            "bound observation admitted (status {})",
            if status.is_empty() { "?" } else { &status }
        ),
    )
}

pub fn assess_claim(claim: &Json, repo_root: &Path) -> Json {
    let required = claim
        .get_array("required")
        .map(|items| items.to_vec())
        .unwrap_or_default();
    let target = claim.get("target").cloned().unwrap_or(Json::Null);
    let results: Vec<RoleResult> = required
        .iter()
        .map(|role| validate_required_role(role, &target, repo_root))
        .collect();
    let mut residual: Vec<Json> = Vec::new();
    let mut validated: Vec<String> = Vec::new();
    let mut supported: BTreeSet<String> = BTreeSet::new();
    let mut stale_any = false;
    let mut refused_any = false;
    let mut refused_by = String::new();
    let mut refusal_reason = String::new();
    for result in &results {
        match result.state.as_str() {
            "validated" => {
                validated.push(result.role.clone());
                for transition in &result.supported_transitions {
                    supported.insert(transition.clone());
                }
            }
            "digest_mismatch" => {
                stale_any = true;
                residual.push(residual_item(
                    "MissingEvidence",
                    &result.role,
                    &result.kind,
                    &result.path,
                    "digest_mismatch",
                    "",
                    "",
                    &result.detail,
                ));
            }
            "missing" | "unreadable" => {
                residual.push(residual_item(
                    "MissingEvidence",
                    &result.role,
                    &result.kind,
                    &result.path,
                    &result.state,
                    "",
                    "",
                    &result.detail,
                ));
            }
            "invalid" => {
                let reason = result.detail.split(':').next().unwrap_or("").trim();
                let reason = if reason.is_empty() { "invalid" } else { reason };
                residual.push(residual_item(
                    "MissingEvidence",
                    &result.role,
                    &result.kind,
                    &result.path,
                    reason,
                    "",
                    "",
                    &result.detail,
                ));
            }
            "unsupported_capability" => {
                residual.push(residual_item(
                    "MissingCapability",
                    &result.role,
                    &result.kind,
                    &result.path,
                    "capability-not-implemented",
                    "",
                    &result.capability,
                    &result.detail,
                ));
            }
            _ => {}
        }
        if result.refutes && result.state == "validated" {
            refused_any = true;
            refused_by = result.role.clone();
            refusal_reason = result
                .extra
                .get("refusal_reason")
                .and_then(Json::as_str)
                .unwrap_or("")
                .to_string();
        }
    }
    let transition = claim.get_str("transition").unwrap_or("").to_string();
    let mechanism_supported = supported.contains(&transition);
    if !mechanism_supported && !stale_any && !refused_any {
        let declared_roles: Vec<String> = results
            .iter()
            .filter(|r| r.declared_transition == transition)
            .map(|r| r.role.clone())
            .collect();
        let mut detail_parts = Vec::new();
        if required.is_empty() {
            detail_parts.push(
                "claim declares no required evidence roles; prose is not authority".to_string(),
            );
        }
        if !declared_roles.is_empty() {
            detail_parts.push(format!(
                "roles declaring this transition: {}",
                declared_roles.join(", ")
            ));
        }
        if !supported.is_empty() {
            detail_parts.push(format!(
                "validated transitions: {}",
                supported.iter().cloned().collect::<Vec<_>>().join(", ")
            ));
        } else {
            detail_parts.push("no validated record supports any transition".to_string());
        }
        residual.push(residual_item(
            "MissingMechanism",
            "",
            "",
            "",
            "",
            &transition,
            "",
            &detail_parts.join("; "),
        ));
    }
    let status = if stale_any {
        "STALE"
    } else if refused_any {
        "REFUTED"
    } else if !required.is_empty()
        && validated.len() == required.len()
        && mechanism_supported
        && residual.is_empty()
    {
        "ESTABLISHED"
    } else {
        "UNRESOLVED"
    };
    residual.sort_by(|a, b| residual_sort_key(a).cmp(&residual_sort_key(b)));
    let chain: Vec<String> = claim
        .get_array("chain")
        .map(|items| {
            items
                .iter()
                .filter_map(Json::as_str)
                .map(str::to_string)
                .collect()
        })
        .unwrap_or_default();
    let chain_status = if chain.is_empty() {
        "absent".to_string()
    } else {
        let validated_roles: BTreeSet<&String> = results
            .iter()
            .filter(|r| r.state == "validated")
            .map(|r| &r.role)
            .collect();
        let complete = chain
            .iter()
            .all(|name| validated_roles.iter().any(|role| *role == name));
        if complete { "complete" } else { "incomplete" }.to_string()
    };
    let mut mechanism_supported_transitions: Vec<String> = supported.iter().cloned().collect();
    mechanism_supported_transitions.sort();
    Json::object([
        ("schema", Json::Str(ASSESSMENT_SCHEMA.into())),
        ("id", claim.get("id").cloned().unwrap_or(Json::Null)),
        (
            "statement",
            claim.get("statement").cloned().unwrap_or(Json::Null),
        ),
        ("statement_is_authority", Json::Bool(false)),
        ("target", target),
        ("transition", Json::Str(transition.clone())),
        ("status", Json::Str(status.into())),
        (
            "required",
            Json::array(results.iter().map(RoleResult::as_json)),
        ),
        (
            "validated_roles",
            Json::array(validated.into_iter().map(Json::Str)),
        ),
        ("residual", Json::Arr(residual)),
        (
            "mechanism",
            Json::object([
                ("transition", Json::Str(transition)),
                ("supported", Json::Bool(mechanism_supported)),
                (
                    "supported_transitions",
                    Json::array(mechanism_supported_transitions.into_iter().map(Json::Str)),
                ),
            ]),
        ),
        (
            "chain",
            Json::array(chain.iter().map(|name| Json::Str(name.clone()))),
        ),
        ("chain_status", Json::Str(chain_status)),
        (
            "refutation",
            if refused_any {
                Json::object([
                    ("role", Json::Str(refused_by)),
                    ("reason", Json::Str(refusal_reason)),
                ])
            } else {
                Json::Null
            },
        ),
    ])
}

pub fn render_human(assessment: &Json) -> String {
    let mut lines = Vec::new();
    lines.push(format!("claim {}", assessment.get_str("id").unwrap_or("")));
    lines.push(format!(
        "  statement (descriptive, not authority): {}",
        assessment.get_str("statement").unwrap_or("")
    ));
    let target = assessment.get("target").cloned().unwrap_or(Json::Null);
    lines.push(format!(
        "  target {} kind={} task={}",
        target.get_str("name").unwrap_or(""),
        target.get_str("kind").unwrap_or(""),
        target.get_str("task").unwrap_or("")
    ));
    lines.push(format!(
        "  transition {}",
        assessment.get_str("transition").unwrap_or("")
    ));
    lines.push(format!(
        "  status {}",
        assessment.get_str("status").unwrap_or("")
    ));
    let required = assessment
        .get_array("required")
        .map(|items| items.to_vec())
        .unwrap_or_default();
    let validated = assessment
        .get_array("validated_roles")
        .map(|items| items.len())
        .unwrap_or(0);
    lines.push(format!(
        "  required {} validated {validated}",
        required.len()
    ));
    for role in &required {
        if role.get_str("state") == Some("validated") {
            let transitions: Vec<&str> = role
                .get_array("supported_transitions")
                .map(|items| items.iter().filter_map(Json::as_str).collect())
                .unwrap_or_default();
            lines.push(format!(
                "    validated {} kind={} supports={} sha256={}",
                role.get_str("role").unwrap_or(""),
                role.get_str("kind").unwrap_or(""),
                if transitions.is_empty() {
                    "-".to_string()
                } else {
                    transitions.join(",")
                },
                role.get_str("observed_sha256").unwrap_or("")
            ));
        } else {
            lines.push(format!(
                "    not-validated {} kind={} state={} detail={}",
                role.get_str("role").unwrap_or(""),
                role.get_str("kind").unwrap_or(""),
                role.get_str("state").unwrap_or(""),
                role.get_str("detail").unwrap_or("")
            ));
        }
    }
    let residual = assessment
        .get_array("residual")
        .map(|items| items.to_vec())
        .unwrap_or_default();
    lines.push(format!("  residual {}", residual.len()));
    for item in &residual {
        let mut parts = vec![item.get_str("class").unwrap_or("").to_string()];
        for key in ["role", "kind", "reason", "transition", "capability"] {
            if let Some(value) = item.get_str(key) {
                if !value.is_empty() {
                    parts.push(format!("{key}={value}"));
                }
            }
        }
        if let Some(detail) = item.get_str("detail") {
            if !detail.is_empty() {
                parts.push(format!("detail={detail}"));
            }
        }
        lines.push(format!("    {}", parts.join(" ")));
    }
    let mechanism = assessment.get("mechanism").cloned().unwrap_or(Json::Null);
    let supported_transitions: Vec<&str> = mechanism
        .get_array("supported_transitions")
        .map(|items| items.iter().filter_map(Json::as_str).collect())
        .unwrap_or_default();
    lines.push(format!(
        "  mechanism transition={} supported={} validated-transitions={}",
        mechanism.get_str("transition").unwrap_or(""),
        mechanism.get_bool("supported").unwrap_or(false),
        if supported_transitions.is_empty() {
            "-".to_string()
        } else {
            supported_transitions.join(",")
        }
    ));
    let chain: Vec<&str> = assessment
        .get_array("chain")
        .map(|items| items.iter().filter_map(Json::as_str).collect())
        .unwrap_or_default();
    if !chain.is_empty() {
        lines.push(format!(
            "  chain {} status={}",
            chain.join("->"),
            assessment.get_str("chain_status").unwrap_or("")
        ));
    }
    if let Some(refutation) = assessment.get("refutation").filter(|v| !v.is_null()) {
        let reason = refutation.get_str("reason").unwrap_or("");
        lines.push(format!(
            "  refuted-by {} reason={}",
            refutation.get_str("role").unwrap_or(""),
            if reason.is_empty() { "-" } else { reason }
        ));
    }
    lines.join("\n")
}

pub fn render_json(assessment: &Json) -> String {
    json::encode_pretty(assessment, 2)
}

pub fn self_test() -> i32 {
    let mut failures = 0;
    let mut check = |name: &str, condition: bool, detail: &str| {
        println!(
            "claim_assessment self-test {} {name}",
            if condition { "ok" } else { "FAIL" }
        );
        if !condition {
            failures += 1;
            if !detail.is_empty() {
                println!("  {detail}");
            }
        }
    };
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let tmp = std::env::temp_dir().join(format!("claim-assessment-{}-{nanos}", std::process::id()));
    let _ = fs::create_dir_all(&tmp);
    let verdict = format!(
        "CheckedVerdict theorem=TEST_THM conclusion_sha256={} answer_sha256={} object_sha256={} hyp=0 frees=0 mask=[1, 2, 3] source=test.TEST_THM\n",
        "0".repeat(64),
        "1".repeat(64),
        "2".repeat(64)
    );
    let verdict_path = tmp.join("verdict.txt");
    let _ = fs::write(&verdict_path, &verdict);
    let verdict_sha = sha256::hex(verdict.as_bytes());
    let base = |required: Json, transition: &str| {
        Json::object([
            ("schema", Json::Str(SCHEMA.into())),
            ("id", Json::Str("self-test".into())),
            (
                "statement",
                Json::Str("A prose sentence that is not authority.".into()),
            ),
            (
                "target",
                Json::object([
                    ("kind", Json::Str("theorem".into())),
                    ("name", Json::Str("TEST_THM".into())),
                    ("task", Json::Str("test.TEST_THM".into())),
                ]),
            ),
            ("transition", Json::Str(transition.into())),
            ("required", required),
        ])
    };
    let verdict_str = verdict_path.to_string_lossy().into_owned();
    let established = base(
        Json::array([Json::object([
            ("role", Json::Str("verdict".into())),
            ("kind", Json::Str("checked_verdict".into())),
            ("path", Json::Str(verdict_str.clone())),
            ("sha256", Json::Str(verdict_sha.clone())),
            ("target", Json::Str("TEST_THM".into())),
            ("transition", Json::Str("checked".into())),
        ])]),
        "checked",
    );
    let result = assess_claim(&validate_claim_schema(&established).unwrap(), &tmp);
    check(
        "checked-verdict-establishes",
        result.get_str("status") == Some("ESTABLISHED"),
        result.get_str("status").unwrap_or(""),
    );
    let mismatched = base(
        Json::array([Json::object([
            ("role", Json::Str("verdict".into())),
            ("kind", Json::Str("checked_verdict".into())),
            ("path", Json::Str(verdict_str.clone())),
            ("sha256", Json::Str("f".repeat(64))),
        ])]),
        "checked",
    );
    let result = assess_claim(&validate_claim_schema(&mismatched).unwrap(), &tmp);
    check(
        "digest-mismatch-is-stale",
        result.get_str("status") == Some("STALE")
            && result
                .get_array("residual")
                .unwrap()
                .iter()
                .any(|item| item.get_str("class") == Some("MissingEvidence")),
        result.get_str("status").unwrap_or(""),
    );
    let prose_only = base(Json::array([]), "checked");
    let result = assess_claim(&validate_claim_schema(&prose_only).unwrap(), &tmp);
    check(
        "prose-cannot-establish",
        result.get_str("status") == Some("UNRESOLVED")
            && result.get_bool("statement_is_authority") == Some(false),
        result.get_str("status").unwrap_or(""),
    );
    let capability = base(
        Json::array([Json::object([
            ("role", Json::Str("replay".into())),
            ("kind", Json::Str("checked_verdict".into())),
            ("path", Json::Str(verdict_str)),
            ("sha256", Json::Str(verdict_sha)),
            ("capability", Json::Str("hol-kernel-replay".into())),
        ])]),
        "generalises",
    );
    let result = assess_claim(&validate_claim_schema(&capability).unwrap(), &tmp);
    check(
        "unimplemented-capability-is-typed",
        result
            .get_array("residual")
            .unwrap()
            .iter()
            .any(|item| item.get_str("class") == Some("MissingCapability")),
        &render_json(result.get("residual").unwrap()),
    );
    let _ = fs::remove_dir_all(&tmp);
    if failures > 0 {
        println!("claim_assessment self-test FAILED: {failures} case(s)");
        return EXIT_NOT_ESTABLISHED;
    }
    println!("claim_assessment self-test ok: 4 cases");
    0
}

pub fn run_cli(argv: &[String]) -> i32 {
    let mut claim: Option<String> = None;
    let mut as_json = false;
    let mut repo: Option<String> = None;
    let mut do_self_test = false;
    let mut index = 0;
    while index < argv.len() {
        let token = &argv[index];
        match token.as_str() {
            "--claim" => {
                index += 1;
                if index >= argv.len() {
                    eprintln!("claim_assessment: --claim requires a value");
                    return EXIT_USAGE;
                }
                claim = Some(argv[index].clone());
            }
            "--json" => as_json = true,
            "--repo" => {
                index += 1;
                if index >= argv.len() {
                    eprintln!("claim_assessment: --repo requires a value");
                    return EXIT_USAGE;
                }
                repo = Some(argv[index].clone());
            }
            "--self-test" => do_self_test = true,
            other => {
                eprintln!("claim_assessment: unrecognized argument {other}");
                return EXIT_USAGE;
            }
        }
        index += 1;
    }
    if do_self_test {
        return self_test();
    }
    let Some(claim_path) = claim else {
        eprintln!("claim_assessment: --claim is required");
        return EXIT_USAGE;
    };
    let repo_root = match repo {
        Some(raw) => {
            let path = PathBuf::from(raw);
            fs::canonicalize(&path).unwrap_or(path)
        }
        None => std::env::current_dir().unwrap_or_else(|_| PathBuf::from(".")),
    };
    if !repo_root.is_dir() {
        eprintln!("claim_assessment: not a directory: {}", repo_root.display());
        return EXIT_USAGE;
    }
    let validated = match load_claim(Path::new(&claim_path)).and_then(|c| validate_claim_schema(&c))
    {
        Ok(claim) => claim,
        Err(error) => {
            eprintln!("claim_assessment: {}", error.0);
            return EXIT_USAGE;
        }
    };
    let assessment = assess_claim(&validated, &repo_root);
    if as_json {
        println!("{}", render_json(&assessment));
    } else {
        println!("{}", render_human(&assessment));
    }
    if assessment.get_str("status") == Some("ESTABLISHED") {
        EXIT_ESTABLISHED
    } else {
        EXIT_NOT_ESTABLISHED
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn verdict_line_parsing_and_clean_line() {
        let fields = parse_verdict_line(
            "> *CheckedVerdict* theorem=T conclusion_sha256=\"abc\" mask=[1, 2, 3] source=x",
        )
        .unwrap();
        assert_eq!(fields.get_str("theorem"), Some("T"));
        assert_eq!(fields.get_str("conclusion_sha256"), Some("abc"));
        assert_eq!(fields.get_str("mask"), Some("[1, 2, 3]"));
        assert_eq!(fields.get_str("_status"), Some("checked"));
        assert!(find_verdict("nothing here", "").is_none());
        assert!(parse_verdict_line("plain line").is_none());
    }

    #[test]
    fn schema_validation_refuses_missing_fields_and_duplicates() {
        let base = json::parse_exact(
            br#"{"schema":"tekmerion.claim/1","id":"x","statement":"s","target":"T","transition":"checked","required":[]}"#,
        )
        .unwrap();
        assert!(validate_claim_schema(&base).is_ok());
        let duplicate = json::parse_exact(
            br#"{"schema":"tekmerion.claim/1","id":"x","statement":"s","target":"T","transition":"checked","required":[{"role":"a","kind":"refusal","path":"p","sha256":"0000000000000000000000000000000000000000000000000000000000000000"},{"role":"a","kind":"refusal","path":"p","sha256":"0000000000000000000000000000000000000000000000000000000000000000"}]}"#,
        )
        .unwrap();
        assert!(validate_claim_schema(&duplicate).is_err());
    }
}

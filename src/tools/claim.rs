//! Native Rust assessment of `tekmerion.claim/1` documents.
//!
//! This ports the documented semantics of `tools/claim_assessment.py` for the
//! self-contained kinds (`checked_verdict`, `sibling_transfer`, `refusal`,
//! `dependency_closure`) and implements the verifiable parts of
//! `evidence_bundle` natively. Kinds whose full validator lives in the
//! not-yet-ported `tools/evidence_dimensions.py` are reported as explicit
//! `MissingCapability` residuals with the exact porting blocker (T11.131);
//! Python is never invoked. **Not on the native verdict path.**

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Component, Path, PathBuf};

use crate::tools::json::{self, Json};
use crate::tools::sha256;

pub const CLAIM_SCHEMA: &str = "tekmerion.claim/1";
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

/// Kinds whose full documented validator is implemented natively here.
pub const NATIVE_FULL_KINDS: &[&str] = &[
    "checked_verdict",
    "dependency_closure",
    "refusal",
    "sibling_transfer",
];
/// Kinds with a native partial pre-check and an explicit porting blocker.
pub const NATIVE_PARTIAL_KINDS: &[&str] = &["evidence_bundle", "construction_record"];
/// Kinds deferred to T11.131 (their validator is in tools/evidence_dimensions.py).
pub const PORTING_BLOCKED_KINDS: &[&str] = &["admission_record"];

pub const IMPLEMENTED_CAPABILITIES: &[&str] = &[
    "checked_verdict",
    "dependency_closure",
    "refusal",
    "sibling_transfer",
    "evidence_bundle",
    "construction_record",
    "admission_record",
    "sha256-digest",
    "json-parse",
    "markdown-scan",
    "xz-transcript-decompression",
];

#[derive(Clone, Debug)]
pub struct ClaimRole {
    pub role: String,
    pub kind: String,
    pub path: String,
    pub sha256: String,
    pub target: String,
    pub transition: String,
    pub capability: String,
    pub bundle_root: String,
    pub variant_object_sha256: String,
    pub answer_marker: String,
    pub object_sha256: String,
    pub answer_sha256: String,
    pub conclusion_sha256: String,
    pub raw: BTreeMap<String, Json>,
}

#[derive(Clone, Debug)]
pub struct ClaimTarget {
    pub kind: String,
    pub name: String,
    pub task: String,
}

#[derive(Clone, Debug)]
pub struct Claim {
    pub schema: String,
    pub id: String,
    pub statement: String,
    pub target: ClaimTarget,
    pub transition: String,
    pub required: Vec<ClaimRole>,
    pub chain: Vec<String>,
}

#[derive(Clone, Debug)]
pub struct ClaimValidationError(pub String);

#[derive(Clone, Debug)]
pub struct RoleResult {
    pub role: String,
    pub kind: String,
    pub path: String,
    pub expected_sha256: String,
    pub observed_sha256: String,
    pub state: String,
    pub detail: String,
    pub supported_transitions: Vec<String>,
    pub declared_transition: String,
    pub capability: String,
    pub refutes: bool,
    pub extra: BTreeMap<String, Json>,
}

impl RoleResult {
    pub fn from_json(value: &Json) -> Option<Self> {
        let obj = value.as_obj()?;
        let string = |key: &str| {
            obj.get(key)
                .and_then(Json::as_str)
                .unwrap_or("")
                .to_string()
        };
        let supported_transitions = obj
            .get("supported_transitions")
            .and_then(Json::as_array)
            .map(|items| {
                items
                    .iter()
                    .filter_map(Json::as_str)
                    .map(str::to_string)
                    .collect()
            })
            .unwrap_or_default();
        Some(RoleResult {
            role: string("role"),
            kind: string("kind"),
            path: string("path"),
            expected_sha256: string("expected_sha256"),
            observed_sha256: string("observed_sha256"),
            state: string("state"),
            detail: string("detail"),
            supported_transitions,
            declared_transition: string("declared_transition"),
            capability: string("capability"),
            refutes: matches!(obj.get("refutes"), Some(Json::Bool(true))),
            extra: obj
                .get("extra")
                .and_then(Json::as_obj)
                .cloned()
                .unwrap_or_default(),
        })
    }

    pub fn to_json(&self) -> Json {
        let mut map = BTreeMap::new();
        map.insert("role".into(), Json::Str(self.role.clone()));
        map.insert("kind".into(), Json::Str(self.kind.clone()));
        map.insert("path".into(), Json::Str(self.path.clone()));
        map.insert(
            "expected_sha256".into(),
            Json::Str(self.expected_sha256.clone()),
        );
        map.insert(
            "observed_sha256".into(),
            Json::Str(self.observed_sha256.clone()),
        );
        map.insert("state".into(), Json::Str(self.state.clone()));
        map.insert("detail".into(), Json::Str(self.detail.clone()));
        map.insert(
            "supported_transitions".into(),
            Json::Arr(
                self.supported_transitions
                    .iter()
                    .cloned()
                    .map(Json::Str)
                    .collect(),
            ),
        );
        map.insert(
            "declared_transition".into(),
            Json::Str(self.declared_transition.clone()),
        );
        map.insert("capability".into(), Json::Str(self.capability.clone()));
        map.insert("refutes".into(), Json::Bool(self.refutes));
        map.insert("extra".into(), Json::Obj(self.extra.clone()));
        Json::Obj(map)
    }
}

#[derive(Clone, Debug)]
pub struct ResidualItem {
    pub class: String,
    pub role: String,
    pub kind: String,
    pub path: String,
    pub reason: String,
    pub transition: String,
    pub capability: String,
    pub detail: String,
}

impl ResidualItem {
    fn new(class: &str) -> Self {
        ResidualItem {
            class: class.to_string(),
            role: String::new(),
            kind: String::new(),
            path: String::new(),
            reason: String::new(),
            transition: String::new(),
            capability: String::new(),
            detail: String::new(),
        }
    }

    pub fn to_json(&self) -> Json {
        let mut map = BTreeMap::new();
        map.insert("class".into(), Json::Str(self.class.clone()));
        map.insert("role".into(), Json::Str(self.role.clone()));
        map.insert("kind".into(), Json::Str(self.kind.clone()));
        map.insert("path".into(), Json::Str(self.path.clone()));
        map.insert("reason".into(), Json::Str(self.reason.clone()));
        map.insert("transition".into(), Json::Str(self.transition.clone()));
        map.insert("capability".into(), Json::Str(self.capability.clone()));
        map.insert("detail".into(), Json::Str(self.detail.clone()));
        Json::Obj(map)
    }

    fn sort_key(&self) -> (u8, String, String, String, String) {
        let order = match self.class.as_str() {
            "MissingEvidence" => 0,
            "MissingMechanism" => 1,
            "MissingCapability" => 2,
            _ => 99,
        };
        (
            order,
            self.role.clone(),
            self.transition.clone(),
            self.capability.clone(),
            self.detail.clone(),
        )
    }
}

pub struct Assessment {
    pub claim: Claim,
    pub results: Vec<RoleResult>,
    pub validated_roles: Vec<String>,
    pub residual: Vec<ResidualItem>,
    pub status: String,
    pub supported_transitions: Vec<String>,
    pub mechanism_supported: bool,
    pub chain_status: String,
    pub refutation: Option<(String, String)>,
}

fn normalized(value: Option<&Json>) -> String {
    match value {
        Some(Json::Str(s)) => s.trim().to_ascii_lowercase(),
        Some(Json::Num(n)) => n.to_string(),
        Some(Json::Bool(b)) => b.to_string(),
        _ => String::new(),
    }
}

fn raw_string(value: Option<&Json>) -> String {
    match value {
        Some(Json::Str(s)) => s.trim().to_string(),
        _ => String::new(),
    }
}

fn is_hex64(text: &str) -> bool {
    text.len() == 64 && text.chars().all(|ch| ch.is_ascii_hexdigit())
}

/// Parse a `tekmerion.claim/1` file.
pub fn load_claim(path: &Path) -> Result<Claim, ClaimValidationError> {
    let bytes = fs::read(path).map_err(|error| {
        ClaimValidationError(format!(
            "cannot read claim file {}: {error}",
            path.display()
        ))
    })?;
    let value = json::parse(&bytes).map_err(|error| {
        ClaimValidationError(format!(
            "claim file {} is not valid JSON: {error}",
            path.display()
        ))
    })?;
    let obj = value
        .as_obj()
        .ok_or_else(|| ClaimValidationError("claim must be a JSON object".to_string()))?;
    validate_claim_schema(obj)
}

pub fn validate_claim_schema(obj: &BTreeMap<String, Json>) -> Result<Claim, ClaimValidationError> {
    let schema = raw_string(obj.get("schema"));
    if schema != CLAIM_SCHEMA {
        return Err(ClaimValidationError(format!(
            "schema must be {CLAIM_SCHEMA:?}, got {:?}",
            obj.get("schema").and_then(Json::as_str).unwrap_or("null")
        )));
    }
    let id = raw_string(obj.get("id"));
    if id.is_empty() {
        return Err(ClaimValidationError(
            "id must be a non-empty string".to_string(),
        ));
    }
    let statement = raw_string(obj.get("statement"));
    if statement.is_empty() {
        return Err(ClaimValidationError(
            "statement must be a non-empty string (descriptive prose only)".to_string(),
        ));
    }
    let target = normalize_target(obj.get("target"))?;
    let transition = normalized(obj.get("transition"));
    if !TRANSITIONS.contains(&transition.as_str()) {
        return Err(ClaimValidationError(format!(
            "transition must be one of {}; got {transition:?}",
            TRANSITIONS.join(", ")
        )));
    }
    let raw_required: Vec<Json> = match obj.get("required") {
        None | Some(Json::Null) => Vec::new(),
        Some(Json::Arr(items)) => items.clone(),
        Some(_) => return Err(ClaimValidationError("required must be a list".to_string())),
    };
    let mut required = Vec::new();
    let mut seen = BTreeSet::new();
    for (index, item) in raw_required.iter().enumerate() {
        let role_obj = item
            .as_obj()
            .ok_or_else(|| ClaimValidationError(format!("required[{index}] must be an object")))?;
        let role = raw_string(role_obj.get("role"));
        if role.is_empty() {
            return Err(ClaimValidationError(format!(
                "required[{index}].role must be a non-empty string"
            )));
        }
        if !seen.insert(role.clone()) {
            return Err(ClaimValidationError(format!(
                "duplicate required role {role:?}"
            )));
        }
        let kind = normalized(role_obj.get("kind"));
        if !KINDS.contains(&kind.as_str()) {
            return Err(ClaimValidationError(format!(
                "required[{index}].kind must be one of {}; got {kind:?}",
                KINDS.join(", ")
            )));
        }
        let path = raw_string(role_obj.get("path"));
        if path.is_empty() {
            return Err(ClaimValidationError(format!(
                "required[{index}].path must be a non-empty string"
            )));
        }
        let digest = normalized(role_obj.get("sha256"));
        if !is_hex64(&digest) {
            return Err(ClaimValidationError(format!(
                "required[{index}].sha256 must be 64 hex characters"
            )));
        }
        let role_transition = normalized(role_obj.get("transition"));
        if !role_transition.is_empty() && !TRANSITIONS.contains(&role_transition.as_str()) {
            return Err(ClaimValidationError(format!(
                "required[{index}].transition must be one of {}",
                TRANSITIONS.join(", ")
            )));
        }
        let capability = raw_string(role_obj.get("capability"));
        required.push(ClaimRole {
            role,
            kind,
            path,
            sha256: digest,
            target: raw_string(role_obj.get("target")),
            transition: role_transition,
            capability,
            bundle_root: raw_string(role_obj.get("bundle_root")),
            variant_object_sha256: normalized(role_obj.get("variant_object_sha256")),
            answer_marker: raw_string(role_obj.get("answer_marker")),
            object_sha256: normalized(role_obj.get("object_sha256")),
            answer_sha256: normalized(role_obj.get("answer_sha256")),
            conclusion_sha256: normalized(role_obj.get("conclusion_sha256")),
            raw: role_obj.clone(),
        });
    }
    let mut chain = Vec::new();
    match obj.get("chain") {
        None | Some(Json::Null) => {}
        Some(Json::Arr(items)) => {
            for item in items {
                let Some(name) = item.as_str() else {
                    return Err(ClaimValidationError(
                        "chain must be a list of role names".to_string(),
                    ));
                };
                if !seen.contains(name) {
                    return Err(ClaimValidationError(format!(
                        "chain names an undeclared role {name:?}"
                    )));
                }
                chain.push(name.to_string());
            }
        }
        Some(_) => {
            return Err(ClaimValidationError(
                "chain must be a list of role names".to_string(),
            ))
        }
    }
    Ok(Claim {
        schema,
        id,
        statement,
        target,
        transition,
        required,
        chain,
    })
}

fn normalize_target(raw: Option<&Json>) -> Result<ClaimTarget, ClaimValidationError> {
    match raw {
        Some(Json::Str(value)) => {
            let name = value.trim();
            if name.is_empty() {
                return Err(ClaimValidationError(
                    "target must be a non-empty string".to_string(),
                ));
            }
            Ok(ClaimTarget {
                kind: "theorem".to_string(),
                name: name.to_string(),
                task: name.to_string(),
            })
        }
        Some(Json::Obj(map)) => {
            let name = {
                let candidate = raw_string(map.get("name"));
                if candidate.is_empty() {
                    let theorem = raw_string(map.get("theorem"));
                    if theorem.is_empty() {
                        raw_string(map.get("task"))
                    } else {
                        theorem
                    }
                } else {
                    candidate
                }
            };
            let task = {
                let candidate = raw_string(map.get("task"));
                if candidate.is_empty() {
                    name.clone()
                } else {
                    candidate
                }
            };
            let kind = {
                let candidate = raw_string(map.get("kind"));
                if candidate.is_empty() {
                    "theorem".to_string()
                } else {
                    candidate
                }
            };
            if name.is_empty() && task.is_empty() {
                return Err(ClaimValidationError(
                    "target must name a theorem or task".to_string(),
                ));
            }
            let final_name = if name.is_empty() {
                task.clone()
            } else {
                name.clone()
            };
            let final_task = if task.is_empty() { name } else { task };
            Ok(ClaimTarget {
                kind,
                name: final_name,
                task: final_task,
            })
        }
        _ => Err(ClaimValidationError(
            "target must be a string or an object".to_string(),
        )),
    }
}

fn target_tokens(target: &ClaimTarget, role: &ClaimRole) -> Vec<String> {
    let mut values: BTreeSet<String> = BTreeSet::new();
    for value in [&target.name, &target.task] {
        let normalized = value.trim().to_ascii_lowercase();
        if !normalized.is_empty() {
            values.insert(normalized);
        }
    }
    let role_target = role.target.trim().to_ascii_lowercase();
    if !role_target.is_empty() {
        values.insert(role_target);
    }
    values.into_iter().collect()
}

fn field_names_target(value: &str, tokens: &[String]) -> bool {
    let text = value.trim().to_ascii_lowercase();
    if text.is_empty() {
        return false;
    }
    tokens.iter().any(|token| {
        token == &text || text.contains(token.as_str()) || token.contains(text.as_str())
    })
}

fn clean_line(line: &str) -> String {
    let text = line.trim();
    let text = text.trim_start_matches(|ch: char| matches!(ch, '>' | '*' | '-' | '+' | ' ' | '\t'));
    let text = text.replace('`', "").replace('*', "");
    text.trim().to_string()
}

fn parse_verdict_fields(text: &str) -> BTreeMap<String, String> {
    let mut fields = BTreeMap::new();
    let bytes = text.as_bytes();
    let mut index = 0usize;
    while index < bytes.len() {
        let ch = bytes[index] as char;
        if !(ch.is_ascii_alphabetic() || ch == '_') {
            index += 1;
            continue;
        }
        let key_start = index;
        index += 1;
        while index < bytes.len() {
            let c = bytes[index] as char;
            if c.is_ascii_alphanumeric() || c == '_' {
                index += 1;
            } else {
                break;
            }
        }
        if index >= bytes.len() || bytes[index] != b'=' {
            continue;
        }
        let key = text[key_start..index].to_ascii_lowercase();
        index += 1;
        if index >= bytes.len() {
            break;
        }
        let value = if bytes[index] == b'"' {
            index += 1;
            let start = index;
            while index < bytes.len() && bytes[index] != b'"' {
                index += 1;
            }
            let value = text[start..index].to_string();
            if index < bytes.len() {
                index += 1;
            }
            value
        } else if bytes[index] == b'[' {
            let start = index;
            while index < bytes.len() && bytes[index] != b']' {
                index += 1;
            }
            if index < bytes.len() {
                index += 1;
            }
            text[start..index].to_string()
        } else {
            let start = index;
            while index < bytes.len() && !bytes[index].is_ascii_whitespace() {
                index += 1;
            }
            text[start..index].to_string()
        };
        fields.insert(key, value.trim().trim_matches('"').to_string());
    }
    fields
}

pub fn parse_verdict_line(line: &str) -> Option<BTreeMap<String, String>> {
    let text = clean_line(line);
    let is_checked = text.starts_with("CheckedVerdict");
    let is_verdict = text.starts_with("===VERDICT===");
    if !is_checked && !is_verdict {
        return None;
    }
    let mut fields = parse_verdict_fields(&text);
    let status = fields
        .get("status")
        .map(|value| value.trim().to_ascii_lowercase())
        .unwrap_or_default();
    let status = if is_checked && status.is_empty() {
        "checked".to_string()
    } else {
        status
    };
    fields.insert("_status".to_string(), status);
    fields.insert("_raw".to_string(), text);
    Some(fields)
}

pub fn find_verdict(text: &str, object_sha256: &str) -> Option<BTreeMap<String, String>> {
    let wanted = object_sha256.trim().to_ascii_lowercase();
    for line in text.lines() {
        let Some(fields) = parse_verdict_line(line) else {
            continue;
        };
        if fields.get("_status").map(String::as_str) != Some("checked") {
            continue;
        }
        if !wanted.is_empty()
            && fields
                .get("object_sha256")
                .map(|value| value.trim().to_ascii_lowercase())
                .unwrap_or_default()
                != wanted
        {
            continue;
        }
        return Some(fields);
    }
    None
}

fn verdict_json(fields: &BTreeMap<String, String>) -> Json {
    let mut map = BTreeMap::new();
    for (key, value) in fields {
        if key.starts_with('_') {
            continue;
        }
        map.insert(key.clone(), Json::Str(value.clone()));
    }
    Json::Obj(map)
}

fn validated(mut result: RoleResult, transitions: &[&str], detail: String) -> RoleResult {
    result.state = "validated".to_string();
    result.supported_transitions = transitions.iter().map(|value| value.to_string()).collect();
    result.detail = detail;
    result
}

fn invalid(mut result: RoleResult, reason: &str, detail: &str) -> RoleResult {
    result.state = "invalid".to_string();
    result.detail = if detail.is_empty() {
        reason.to_string()
    } else {
        format!("{reason}: {detail}")
    };
    result
}

fn unsupported(mut result: RoleResult, capability: &str, detail: String) -> RoleResult {
    result.state = "unsupported_capability".to_string();
    result.capability = capability.to_string();
    result.detail = detail;
    result
}

/// Confine an embedded evidence path to the repository root. Absolute paths and
/// any `..` component are refused; a symlink leaving the canonical root is
/// also refused.
pub fn resolve_confined(repo_root: &Path, relative: &str) -> Result<PathBuf, String> {
    let candidate_path = Path::new(relative);
    if candidate_path.is_absolute() {
        return Err(format!("absolute evidence path refused: {relative}"));
    }
    if candidate_path
        .components()
        .any(|component| matches!(component, Component::ParentDir))
    {
        return Err(format!(
            "parent-directory evidence path refused: {relative}"
        ));
    }
    let root = fs::canonicalize(repo_root)
        .map_err(|error| format!("repository root unreadable: {error}"))?;
    let joined = repo_root.join(candidate_path);
    match fs::canonicalize(&joined) {
        Ok(canonical) => {
            if !canonical.starts_with(&root) {
                return Err(format!(
                    "evidence path escapes repository via symlink: {relative}"
                ));
            }
            Ok(canonical)
        }
        Err(_) => Ok(joined),
    }
}

/// Validate one role of a claim (used by the resumable verifier loop).
pub fn validate_claim_role(claim: &Claim, role: &ClaimRole, repo_root: &Path) -> RoleResult {
    validate_required_role(role, &claim.target, repo_root)
}

pub fn assess_claim(claim: &Claim, repo_root: &Path) -> Assessment {
    let results: Vec<RoleResult> = claim
        .required
        .iter()
        .map(|role| validate_required_role(role, &claim.target, repo_root))
        .collect();
    assemble_assessment(claim, results)
}

/// Assemble the documented assessment from already-validated role results.
pub fn assemble_assessment(claim: &Claim, results: Vec<RoleResult>) -> Assessment {
    let mut residual: Vec<ResidualItem> = Vec::new();
    let mut validated_roles: Vec<String> = Vec::new();
    let mut supported: BTreeSet<String> = BTreeSet::new();
    let mut stale_any = false;
    let mut refused_any = false;
    let mut refuted_by = String::new();
    let mut refusal_reason = String::new();

    for result in &results {
        match result.state.as_str() {
            "validated" => {
                validated_roles.push(result.role.clone());
                for transition in &result.supported_transitions {
                    supported.insert(transition.clone());
                }
                if result.refutes {
                    refused_any = true;
                    refuted_by = result.role.clone();
                    refusal_reason = result
                        .extra
                        .get("refusal_reason")
                        .and_then(Json::as_str)
                        .unwrap_or("")
                        .to_string();
                }
            }
            "digest_mismatch" => {
                stale_any = true;
                let mut item = ResidualItem::new("MissingEvidence");
                item.role = result.role.clone();
                item.kind = result.kind.clone();
                item.path = result.path.clone();
                item.reason = "digest_mismatch".to_string();
                item.detail = result.detail.clone();
                residual.push(item);
            }
            "missing" | "unreadable" => {
                let mut item = ResidualItem::new("MissingEvidence");
                item.role = result.role.clone();
                item.kind = result.kind.clone();
                item.path = result.path.clone();
                item.reason = result.state.clone();
                item.detail = result.detail.clone();
                residual.push(item);
            }
            "invalid" => {
                let reason = result
                    .detail
                    .split_once(':')
                    .map(|(head, _)| head.trim().to_string())
                    .filter(|head| !head.is_empty())
                    .unwrap_or_else(|| "invalid".to_string());
                let mut item = ResidualItem::new("MissingEvidence");
                item.role = result.role.clone();
                item.kind = result.kind.clone();
                item.path = result.path.clone();
                item.reason = reason;
                item.detail = result.detail.clone();
                residual.push(item);
            }
            "unsupported_capability" => {
                let mut item = ResidualItem::new("MissingCapability");
                item.role = result.role.clone();
                item.kind = result.kind.clone();
                item.path = result.path.clone();
                item.reason = "capability-not-implemented".to_string();
                item.capability = result.capability.clone();
                item.detail = result.detail.clone();
                residual.push(item);
            }
            _ => {}
        }
    }

    let mechanism_supported = supported.contains(&claim.transition);
    if !mechanism_supported && !stale_any && !refused_any {
        let declared_roles: Vec<String> = results
            .iter()
            .filter(|result| result.declared_transition == claim.transition)
            .map(|result| result.role.clone())
            .collect();
        let mut detail_parts = Vec::new();
        if claim.required.is_empty() {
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
        if supported.is_empty() {
            detail_parts.push("no validated record supports any transition".to_string());
        } else {
            detail_parts.push(format!(
                "validated transitions: {}",
                supported.iter().cloned().collect::<Vec<_>>().join(", ")
            ));
        }
        let mut item = ResidualItem::new("MissingMechanism");
        item.transition = claim.transition.clone();
        item.detail = detail_parts.join("; ");
        residual.push(item);
    }

    let status = if stale_any {
        "STALE"
    } else if refused_any {
        "REFUTED"
    } else if !claim.required.is_empty()
        && validated_roles.len() == claim.required.len()
        && mechanism_supported
        && residual.is_empty()
    {
        "ESTABLISHED"
    } else {
        "UNRESOLVED"
    };
    residual.sort_by_key(ResidualItem::sort_key);
    let chain_status = if claim.chain.is_empty() {
        "absent".to_string()
    } else {
        let validated_set: BTreeSet<&str> = results
            .iter()
            .filter(|result| result.state == "validated")
            .map(|result| result.role.as_str())
            .collect();
        if claim
            .chain
            .iter()
            .all(|role| validated_set.contains(role.as_str()))
        {
            "complete".to_string()
        } else {
            "incomplete".to_string()
        }
    };
    Assessment {
        claim: claim.clone(),
        results,
        validated_roles,
        residual,
        status: status.to_string(),
        supported_transitions: supported.into_iter().collect(),
        mechanism_supported,
        chain_status,
        refutation: if refused_any {
            Some((refuted_by, refusal_reason))
        } else {
            None
        },
    }
}

fn validate_required_role(role: &ClaimRole, target: &ClaimTarget, repo_root: &Path) -> RoleResult {
    let mut result = RoleResult {
        role: role.role.clone(),
        kind: role.kind.clone(),
        path: role.path.clone(),
        expected_sha256: role.sha256.clone(),
        observed_sha256: String::new(),
        state: "missing".to_string(),
        detail: "required role is absent".to_string(),
        supported_transitions: Vec::new(),
        declared_transition: role.transition.clone(),
        capability: role.capability.clone(),
        refutes: false,
        extra: BTreeMap::new(),
    };
    let tokens = target_tokens(target, role);
    if !role.capability.is_empty() && !IMPLEMENTED_CAPABILITIES.contains(&role.capability.as_str())
    {
        result.state = "unsupported_capability".to_string();
        result.detail = format!("capability {:?} is not implemented", role.capability);
        return result;
    }
    let path = match resolve_confined(repo_root, &role.path) {
        Ok(path) => path,
        Err(reason) => {
            result.state = "unreadable".to_string();
            result.detail = format!("unreadable: {reason}");
            return result;
        }
    };
    let data = match fs::read(&path) {
        Ok(data) => data,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            result.state = "missing".to_string();
            result.detail = "required role is absent".to_string();
            return result;
        }
        Err(error) => {
            result.state = "unreadable".to_string();
            result.detail = format!("unreadable: {error}");
            return result;
        }
    };
    result.observed_sha256 = sha256::hex(&data);
    if result.observed_sha256 != role.sha256 {
        result.state = "digest_mismatch".to_string();
        result.detail = format!(
            "recorded {} but the file is {}",
            role.sha256, result.observed_sha256
        );
        return result;
    }
    let text = match String::from_utf8(data) {
        Ok(text) => text,
        Err(error) => {
            result.state = "unreadable".to_string();
            result.detail = format!("not UTF-8: {error}");
            return result;
        }
    };
    match role.kind.as_str() {
        "checked_verdict" => validate_checked_verdict(result, role, &text, &tokens),
        "dependency_closure" => validate_dependency_closure(result, &text, &tokens),
        "refusal" => validate_refusal(result, &text, &tokens),
        "sibling_transfer" => validate_sibling_transfer(result, role, &text, &tokens),
        "evidence_bundle" => validate_evidence_bundle(result, role, &path, repo_root, &tokens),
        "construction_record" => validate_construction_record(result, &path, &text, &tokens),
        "admission_record" => unsupported(
            result,
            "admission-record-validator",
            "porting blocker: admission_record validation lives in tools/evidence_dimensions.py \
             (--admit-observation) and is not yet ported natively (T11.131); no Python is invoked"
                .to_string(),
        ),
        other => invalid(result, "unhandled kind", other),
    }
}

fn validate_checked_verdict(
    result: RoleResult,
    role: &ClaimRole,
    text: &str,
    tokens: &[String],
) -> RoleResult {
    let wanted = if !role.variant_object_sha256.is_empty() {
        role.variant_object_sha256.clone()
    } else {
        role.object_sha256.clone()
    };
    let verdict = find_verdict(text, &wanted);
    let Some(verdict) = verdict else {
        return if !wanted.is_empty() {
            invalid(
                result,
                "no-checked-verdict",
                &format!("object_sha256={wanted}"),
            )
        } else {
            invalid(result, "no-checked-verdict", "")
        };
    };
    if !tokens.is_empty() {
        let theorem = verdict.get("theorem").map(String::as_str).unwrap_or("");
        let source = verdict.get("source").map(String::as_str).unwrap_or("");
        if !(field_names_target(theorem, tokens) || field_names_target(source, tokens)) {
            let shown = if !theorem.is_empty() { theorem } else { source };
            return invalid(result, "target-mismatch", shown);
        }
    }
    for anchor in ["object_sha256", "answer_sha256", "conclusion_sha256"] {
        let expected = match anchor {
            "object_sha256" => &role.object_sha256,
            "answer_sha256" => &role.answer_sha256,
            _ => &role.conclusion_sha256,
        };
        if !expected.is_empty() {
            let observed = verdict
                .get(anchor)
                .map(|value| value.trim().to_ascii_lowercase())
                .unwrap_or_default();
            if &observed != expected {
                return invalid(result, "verdict-anchor-mismatch", anchor);
            }
        }
    }
    let mut result = result;
    result
        .extra
        .insert("verdict".into(), verdict_json(&verdict));
    validated(
        result,
        &["checked"],
        "checked verdict line validated".to_string(),
    )
}

fn validate_construction_record(
    mut result: RoleResult,
    path: &Path,
    text: &str,
    tokens: &[String],
) -> RoleResult {
    // Native structural pre-check. The full validator lives in
    // tools/evidence_dimensions.py (--check-construction-record); until it is
    // ported (T11.131) a clean pre-check is reported as an explicit porting
    // blocker instead of claiming full validation.
    let Ok(value) = json::parse(text.as_bytes()) else {
        return invalid(result, "invalid-json", "construction record is not JSON");
    };
    let Some(record) = value.as_obj() else {
        return invalid(result, "record-not-an-object", "");
    };
    if tokens.len() > 0 {
        let task = record.get("task").and_then(Json::as_str).unwrap_or("");
        let theorem = record
            .get("sealed_verdict")
            .and_then(Json::as_obj)
            .and_then(|map| map.get("theorem"))
            .and_then(Json::as_str)
            .unwrap_or("");
        if !(field_names_target(task, tokens) || field_names_target(theorem, tokens)) {
            return invalid(result, "target-mismatch", task);
        }
    }
    let mut problems = Vec::new();
    if raw_string(record.get("schema")) != "tekmerion.construction-record/1" {
        problems.push("schema-mismatch".to_string());
    }
    if raw_string(record.get("task")).is_empty() {
        problems.push("task-missing".to_string());
    }
    for field in ["independently_constructed", "emitter_reproduces"] {
        if !matches!(record.get(field), Some(Json::Bool(_))) {
            problems.push(format!("{field}-not-a-boolean"));
        }
    }
    if let Some(Json::Obj(object)) = record.get("object") {
        let digest = object.get("sha256").and_then(Json::as_str).unwrap_or("");
        if !is_hex64(&digest.to_ascii_lowercase()) {
            problems.push("object-sha256-malformed".to_string());
        }
    } else {
        problems.push("object-missing".to_string());
    }
    if let Some(Json::Obj(certificate)) = record.get("certificate") {
        for field in ["answer_sha256", "conclusion_sha256"] {
            let digest = certificate.get(field).and_then(Json::as_str).unwrap_or("");
            if !is_hex64(&digest.to_ascii_lowercase()) {
                problems.push(format!("certificate-{field}-malformed"));
            }
        }
    } else {
        problems.push("certificate-missing".to_string());
    }
    if let Some(Json::Arr(evidence_items)) = record.get("evidence") {
        let base = path.parent().unwrap_or_else(|| Path::new("."));
        for (index, item) in evidence_items.iter().enumerate() {
            let Some(obj) = item.as_obj() else {
                problems.push(format!("evidence[{index}]-not-an-object"));
                continue;
            };
            let item_path = raw_string(obj.get("path"));
            let claimed = raw_string(obj.get("sha256")).to_ascii_lowercase();
            if item_path.is_empty() || !is_hex64(&claimed) {
                problems.push(format!("evidence[{index}]-malformed"));
                continue;
            }
            let resolved = base.join(&item_path);
            match fs::read(&resolved) {
                Ok(bytes) => {
                    if sha256::hex(&bytes) != claimed {
                        problems.push(format!("evidence[{index}]-sha256-mismatch:{item_path}"));
                    }
                }
                Err(_) => problems.push(format!("evidence[{index}]-missing:{item_path}")),
            }
        }
    } else {
        problems.push("evidence-missing".to_string());
    }
    if !problems.is_empty() {
        return invalid(result, "construction-record-refused", &problems[0]);
    }
    let sealed_status = record
        .get("sealed_verdict")
        .and_then(Json::as_obj)
        .map(|map| {
            map.get("status")
                .and_then(Json::as_str)
                .map(|value| value.trim().to_ascii_lowercase())
                .unwrap_or_default()
        })
        .unwrap_or_default();
    result
        .extra
        .insert("sealed_status".into(), Json::Str(sealed_status.clone()));
    result.extra.insert(
        "native_precheck".into(),
        Json::Str("structural checks passed".to_string()),
    );
    unsupported(
        result,
        "construction-record-validator",
        format!(
            "porting blocker: files/digests/structure pre-check passed (sealed status {sealed_status:?}); \
             full construction-record validation lives in tools/evidence_dimensions.py \
             (--check-construction-record) and is not yet ported natively (T11.131); no Python is invoked"
        ),
    )
}

fn validate_evidence_bundle(
    mut result: RoleResult,
    role: &ClaimRole,
    path: &Path,
    repo_root: &Path,
    tokens: &[String],
) -> RoleResult {
    let bytes = match fs::read(path) {
        Ok(bytes) => bytes,
        Err(error) => return invalid(result, "unreadable-manifest", &error.to_string()),
    };
    let Ok(value) = json::parse(&bytes) else {
        return invalid(result, "invalid-json", "manifest is not JSON");
    };
    let Some(manifest) = value.as_obj() else {
        return invalid(result, "manifest-not-an-object", "");
    };
    if !role.bundle_root.is_empty() {
        if let Err(reason) = resolve_confined(repo_root, &role.bundle_root) {
            return invalid(result, "manifest-root-refused", &reason);
        }
    }
    if !tokens.is_empty() {
        let task = manifest.get("task").and_then(Json::as_str).unwrap_or("");
        if !field_names_target(task, tokens) {
            return invalid(result, "target-mismatch", task);
        }
    }
    let bundle_root = if !role.bundle_root.is_empty() {
        repo_root.join(&role.bundle_root)
    } else {
        path.parent()
            .unwrap_or_else(|| Path::new("."))
            .to_path_buf()
    };
    let Some(Json::Arr(files)) = manifest.get("files") else {
        return invalid(result, "evidence-bundle-files-missing", "");
    };
    let mut problems: Vec<String> = Vec::new();
    let root_canonical = fs::canonicalize(&bundle_root).unwrap_or_else(|_| bundle_root.clone());
    for item in files {
        let Some(obj) = item.as_obj() else {
            problems.push("evidence-bundle-file-entry-not-an-object".to_string());
            continue;
        };
        let name = raw_string(obj.get("name"));
        if name.is_empty() {
            problems.push("evidence-bundle-file-name-missing".to_string());
            continue;
        }
        let expected_sha = raw_string(obj.get("sha256")).to_ascii_lowercase();
        let expected_bytes = match obj.get("bytes") {
            Some(Json::Num(n)) => *n as u64,
            _ => {
                problems.push(format!("evidence-bundle-file-bytes-missing:{name}"));
                continue;
            }
        };
        let candidate_path = Path::new(&name);
        if candidate_path.is_absolute()
            || candidate_path
                .components()
                .any(|component| matches!(component, Component::ParentDir))
        {
            problems.push(format!("evidence-bundle-path-escape:{name}"));
            continue;
        }
        let candidate = bundle_root.join(candidate_path);
        let canonical =
            fs::canonicalize(&candidate).unwrap_or_else(|_| root_canonical.join(candidate_path));
        if !canonical.starts_with(&root_canonical) {
            problems.push(format!("evidence-bundle-path-escape:{name}"));
            continue;
        }
        match fs::read(&candidate) {
            Ok(payload) => {
                let actual_sha = sha256::hex(&payload);
                if actual_sha != expected_sha {
                    problems.push(format!(
                        "evidence-bundle-file-sha256-mismatch:{name}:manifest={expected_sha}:actual={actual_sha}"
                    ));
                }
                if payload.len() as u64 != expected_bytes {
                    problems.push(format!(
                        "evidence-bundle-file-bytes-mismatch:{name}:manifest={expected_bytes}:actual={}",
                        payload.len()
                    ));
                }
            }
            Err(_) => problems.push(format!("evidence-bundle-file-missing:{name}")),
        }
    }
    if !problems.is_empty() {
        return invalid(result, "evidence-bundle-refused", &problems[0]);
    }

    let raw_verdict = manifest.get("verdict").and_then(Json::as_obj);
    let status = raw_verdict
        .and_then(|map| map.get("status"))
        .and_then(Json::as_str)
        .map(|value| value.trim().to_ascii_lowercase())
        .unwrap_or_default();
    let admitted = raw_verdict
        .and_then(|map| map.get("admitted"))
        .map(|value| matches!(value, Json::Bool(true)))
        .unwrap_or(false);
    let transitions: Vec<&str> = if status == "checked" {
        vec!["checked"]
    } else if status == "admitted" || admitted {
        vec!["admitted"]
    } else {
        Vec::new()
    };

    // The Python authority decompresses `sealed.transcript.xz` and checks
    // `transcript.raw_sha256`. There is no xz decoder in the Rust tree yet;
    // refuse to claim full validation and report the exact blocker.
    let transcript_raw = manifest
        .get("transcript")
        .and_then(Json::as_obj)
        .and_then(|map| map.get("raw_sha256"))
        .and_then(Json::as_str)
        .unwrap_or("");
    if !transcript_raw.is_empty() {
        result
            .extra
            .insert("verdict".into(), verdict_extra(&status, admitted));
        return unsupported(
            result,
            "xz-transcript-decompression",
            "porting blocker: manifest files/digests/sizes verified natively, but \
             sealed.transcript.xz raw_sha256 verification needs an xz decoder that is not \
             in the Rust tree (tools/evidence_dimensions.py check_bundle does this; T11.131); \
             no Python is invoked"
                .to_string(),
        );
    }
    result
        .extra
        .insert("verdict".into(), verdict_extra(&status, admitted));
    let detail = format!(
        "evidence bundle validated natively (verdict status {})",
        if status.is_empty() { "?" } else { &status }
    );
    validated(result, &transitions, detail)
}

fn verdict_extra(status: &str, admitted: bool) -> Json {
    let mut map = BTreeMap::new();
    map.insert("status".into(), Json::Str(status.to_string()));
    map.insert("admitted".into(), Json::Bool(admitted));
    Json::Obj(map)
}

fn validate_dependency_closure(
    mut result: RoleResult,
    text: &str,
    tokens: &[String],
) -> RoleResult {
    let Ok(value) = json::parse(text.as_bytes()) else {
        return invalid(result, "invalid-json", "record is not JSON");
    };
    let Some(record) = value.as_obj() else {
        return invalid(result, "record-not-an-object", "");
    };
    if !tokens.is_empty() {
        let candidate = record
            .get("task")
            .or_else(|| record.get("theorem"))
            .and_then(Json::as_str)
            .unwrap_or("");
        if !candidate.is_empty() && !field_names_target(candidate, tokens) {
            return invalid(result, "target-mismatch", candidate);
        }
    }
    let mut status = String::new();
    for key in ["status", "verdict"] {
        if let Some(Json::Str(value)) = record.get(key) {
            status = normalized(Some(&Json::Str(value.clone())));
            break;
        }
    }
    if status.is_empty() {
        if let Some(Json::Obj(closure)) = record.get("closure") {
            let raw = closure.get("status").or_else(|| closure.get("verdict"));
            if let Some(Json::Str(value)) = raw {
                status = value.trim().to_ascii_lowercase();
            }
        }
    }
    if !["pass", "ok", "closed", "valid", "checked", "admitted"].contains(&status.as_str()) {
        return invalid(
            result,
            "closure-not-pass",
            if status.is_empty() {
                "status-missing"
            } else {
                &status
            },
        );
    }
    let transitions: &[&str] = if status == "admitted" {
        &["admitted"]
    } else {
        &["checked"]
    };
    result
        .extra
        .insert("status".into(), Json::Str(status.clone()));
    validated(
        result,
        transitions,
        format!("dependency closure status {status}"),
    )
}

fn validate_refusal(mut result: RoleResult, text: &str, tokens: &[String]) -> RoleResult {
    let Ok(value) = json::parse(text.as_bytes()) else {
        return invalid(result, "invalid-json", "record is not JSON");
    };
    let Some(record) = value.as_obj() else {
        return invalid(result, "record-not-an-object", "");
    };
    let status = record
        .get("status")
        .and_then(Json::as_str)
        .map(|value| value.trim().to_ascii_lowercase())
        .unwrap_or_default();
    let refused = status == "refused" || matches!(record.get("refused"), Some(Json::Bool(true)));
    if !refused {
        return invalid(
            result,
            "not-a-refusal",
            if status.is_empty() {
                "status-missing"
            } else {
                &status
            },
        );
    }
    if !tokens.is_empty() {
        let task = record.get("task").and_then(Json::as_str).unwrap_or("");
        if !field_names_target(task, tokens) {
            return invalid(result, "target-mismatch", task);
        }
    }
    let reason = record
        .get("reason")
        .and_then(Json::as_str)
        .unwrap_or("")
        .trim()
        .to_string();
    result.refutes = true;
    result
        .extra
        .insert("refusal_reason".into(), Json::Str(reason.clone()));
    validated(
        result,
        &["refuted"],
        format!(
            "refusal recorded ({})",
            if reason.is_empty() {
                "no reason"
            } else {
                &reason
            }
        ),
    )
}

fn validate_sibling_transfer(
    mut result: RoleResult,
    role: &ClaimRole,
    text: &str,
    tokens: &[String],
) -> RoleResult {
    let marker = &role.answer_marker;
    let emission = text.lines().any(|line| {
        line.contains("wrote ")
            && line.contains(".answer")
            && line.contains("bytes=")
            && (marker.is_empty() || line.contains(marker.as_str()))
    });
    if !emission {
        return invalid(
            result,
            "no-answer-emission",
            if marker.is_empty() {
                "any .answer marker"
            } else {
                marker
            },
        );
    }
    let variant_sha = role.variant_object_sha256.as_str();
    let lower = text.to_ascii_lowercase();
    if !variant_sha.is_empty() && !lower.contains(&variant_sha.to_ascii_lowercase()) {
        return invalid(result, "variant-object-not-named", variant_sha);
    }
    if !tokens.is_empty() && !tokens.iter().any(|token| lower.contains(token)) {
        return invalid(result, "target-mismatch", "");
    }
    let verdict = if !variant_sha.is_empty() {
        find_verdict(text, variant_sha)
    } else {
        None
    };
    if let Some(verdict) = verdict {
        result
            .extra
            .insert("kernel_verdict".into(), verdict_json(&verdict));
        return validated(
            result,
            &["generalises"],
            format!("variant answer emitted and sealed kernel verdict present for {variant_sha}"),
        );
    }
    result.extra.insert("kernel_verdict".into(), Json::Null);
    let detail = format!(
        "variant answer emitted; no sealed-kernel verdict for object {}",
        if variant_sha.is_empty() {
            "?"
        } else {
            variant_sha
        }
    );
    validated(result, &["transferred"], detail)
}

impl Assessment {
    pub fn to_json(&self) -> Json {
        let mut map = BTreeMap::new();
        map.insert("schema".into(), Json::Str(ASSESSMENT_SCHEMA.to_string()));
        map.insert("id".into(), Json::Str(self.claim.id.clone()));
        map.insert("statement".into(), Json::Str(self.claim.statement.clone()));
        map.insert("statement_is_authority".into(), Json::Bool(false));
        let mut target = BTreeMap::new();
        target.insert("kind".into(), Json::Str(self.claim.target.kind.clone()));
        target.insert("name".into(), Json::Str(self.claim.target.name.clone()));
        target.insert("task".into(), Json::Str(self.claim.target.task.clone()));
        map.insert("target".into(), Json::Obj(target));
        map.insert(
            "transition".into(),
            Json::Str(self.claim.transition.clone()),
        );
        map.insert("status".into(), Json::Str(self.status.clone()));
        map.insert(
            "required".into(),
            Json::Arr(self.results.iter().map(RoleResult::to_json).collect()),
        );
        map.insert(
            "validated_roles".into(),
            Json::Arr(
                self.validated_roles
                    .iter()
                    .cloned()
                    .map(Json::Str)
                    .collect(),
            ),
        );
        map.insert(
            "residual".into(),
            Json::Arr(self.residual.iter().map(ResidualItem::to_json).collect()),
        );
        let mut mechanism = BTreeMap::new();
        mechanism.insert(
            "transition".into(),
            Json::Str(self.claim.transition.clone()),
        );
        mechanism.insert("supported".into(), Json::Bool(self.mechanism_supported));
        mechanism.insert(
            "supported_transitions".into(),
            Json::Arr(
                self.supported_transitions
                    .iter()
                    .cloned()
                    .map(Json::Str)
                    .collect(),
            ),
        );
        map.insert("mechanism".into(), Json::Obj(mechanism));
        map.insert(
            "chain".into(),
            Json::Arr(self.claim.chain.iter().cloned().map(Json::Str).collect()),
        );
        map.insert("chain_status".into(), Json::Str(self.chain_status.clone()));
        map.insert(
            "refutation".into(),
            match &self.refutation {
                Some((role, reason)) => {
                    let mut map = BTreeMap::new();
                    map.insert("role".into(), Json::Str(role.clone()));
                    map.insert("reason".into(), Json::Str(reason.clone()));
                    Json::Obj(map)
                }
                None => Json::Null,
            },
        );
        let mut native = BTreeMap::new();
        native.insert("engine".into(), Json::Str("native-rust".to_string()));
        native.insert("python_invoked".into(), Json::Bool(false));
        native.insert(
            "full_kinds".into(),
            Json::Arr(
                FULL_KIND_LIST
                    .iter()
                    .map(|s| Json::Str((*s).to_string()))
                    .collect(),
            ),
        );
        native.insert(
            "partial_kinds".into(),
            Json::Arr(
                PARTIAL_KIND_LIST
                    .iter()
                    .map(|s| Json::Str((*s).to_string()))
                    .collect(),
            ),
        );
        native.insert(
            "porting_blocked_kinds".into(),
            Json::Arr(
                BLOCKED_KIND_LIST
                    .iter()
                    .map(|s| Json::Str((*s).to_string()))
                    .collect(),
            ),
        );
        map.insert("native_assessment".into(), Json::Obj(native));
        Json::Obj(map)
    }

    pub fn render_human(&self) -> String {
        let mut lines = Vec::new();
        lines.push(format!("claim {}", self.claim.id));
        lines.push(format!(
            "  statement (descriptive, not authority): {}",
            self.claim.statement
        ));
        lines.push(format!(
            "  target {} kind={} task={}",
            self.claim.target.name, self.claim.target.kind, self.claim.target.task
        ));
        lines.push(format!("  transition {}", self.claim.transition));
        lines.push(format!("  status {}", self.status));
        lines.push(format!(
            "  required {} validated {}",
            self.results.len(),
            self.validated_roles.len()
        ));
        for role in &self.results {
            if role.state == "validated" {
                lines.push(format!(
                    "    validated {} kind={} supports={} sha256={}",
                    role.role,
                    role.kind,
                    if role.supported_transitions.is_empty() {
                        "-".to_string()
                    } else {
                        role.supported_transitions.join(",")
                    },
                    role.observed_sha256
                ));
            } else {
                lines.push(format!(
                    "    not-validated {} kind={} state={} detail={}",
                    role.role, role.kind, role.state, role.detail
                ));
            }
        }
        lines.push(format!("  residual {}", self.residual.len()));
        for item in &self.residual {
            let mut parts = vec![item.class.clone()];
            for (key, value) in [
                ("role", &item.role),
                ("kind", &item.kind),
                ("reason", &item.reason),
                ("transition", &item.transition),
                ("capability", &item.capability),
                ("detail", &item.detail),
            ] {
                if !value.is_empty() {
                    parts.push(format!("{key}={value}"));
                }
            }
            lines.push(format!("    {}", parts.join(" ")));
        }
        lines.push(format!(
            "  mechanism transition={} supported={} validated-transitions={}",
            self.claim.transition,
            self.mechanism_supported,
            if self.supported_transitions.is_empty() {
                "-".to_string()
            } else {
                self.supported_transitions.join(",")
            }
        ));
        if !self.claim.chain.is_empty() {
            lines.push(format!(
                "  chain {} status={}",
                self.claim.chain.join("->"),
                self.chain_status
            ));
        }
        if let Some((role, reason)) = &self.refutation {
            lines.push(format!(
                "  refuted-by {role} reason={}",
                if reason.is_empty() { "-" } else { reason }
            ));
        }
        lines.join("\n")
    }
}

const FULL_KIND_LIST: &[&str] = NATIVE_FULL_KINDS;
const PARTIAL_KIND_LIST: &[&str] = NATIVE_PARTIAL_KINDS;
const BLOCKED_KIND_LIST: &[&str] = PORTING_BLOCKED_KINDS;

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_repo(label: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "tekmerion-claim-test-{label}-{}-{}",
            std::process::id(),
            crate::tools::proc::now_unix_ms()
        ));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn write_claim(repo: &Path, value: Json) -> PathBuf {
        let path = repo.join("claim.json");
        fs::write(&path, json::encode(&value)).unwrap();
        path
    }

    #[test]
    fn checked_verdict_establishes_and_digest_mismatch_is_stale() {
        let repo = temp_repo("verdict");
        let verdict_text = "CheckedVerdict theorem=TEST_THM conclusion_sha256=0000000000000000000000000000000000000000000000000000000000000000 answer_sha256=1111111111111111111111111111111111111111111111111111111111111111 object_sha256=2222222222222222222222222222222222222222222222222222222222222222 hyp=0 frees=0 mask=[1, 2, 3] source=test.TEST_THM\n";
        fs::write(repo.join("verdict.txt"), verdict_text).unwrap();
        let digest = sha256::hex(verdict_text.as_bytes());
        let claim_value = json::parse(
            format!(
                r#"{{"schema":"tekmerion.claim/1","id":"self-test","statement":"prose","target":{{"kind":"theorem","name":"TEST_THM","task":"test.TEST_THM"}},"transition":"checked","required":[{{"role":"verdict","kind":"checked_verdict","path":"verdict.txt","sha256":"{digest}","target":"TEST_THM","transition":"checked"}}]}}"#
            )
            .as_bytes(),
        )
        .unwrap();
        let claim_path = write_claim(&repo, claim_value);
        let claim = load_claim(&claim_path).unwrap();
        let assessment = assess_claim(&claim, &repo);
        assert_eq!(
            assessment.status,
            "ESTABLISHED",
            "{}",
            assessment.render_human()
        );

        let stale_value = json::parse(
            format!(
                r#"{{"schema":"tekmerion.claim/1","id":"stale","statement":"prose","target":{{"kind":"theorem","name":"TEST_THM","task":"test.TEST_THM"}},"transition":"checked","required":[{{"role":"verdict","kind":"checked_verdict","path":"verdict.txt","sha256":"{}","target":"TEST_THM","transition":"checked"}}]}}"#,
                "f".repeat(64)
            )
            .as_bytes(),
        )
        .unwrap();
        let stale_path = write_claim(&repo, stale_value);
        let stale_claim = load_claim(&stale_path).unwrap();
        let stale = assess_claim(&stale_claim, &repo);
        assert_eq!(stale.status, "STALE");
        assert_eq!(stale.residual[0].class, "MissingEvidence");
        let _ = fs::remove_dir_all(&repo);
    }

    #[test]
    fn prose_cannot_establish_and_unsupported_capability_is_typed() {
        let repo = temp_repo("prose");
        let prose = json::parse(
            br#"{"schema":"tekmerion.claim/1","id":"p","statement":"prose","target":{"kind":"theorem","name":"T","task":"t.T"},"transition":"checked","required":[]}"#,
        )
        .unwrap();
        let path = write_claim(&repo, prose);
        let claim = load_claim(&path).unwrap();
        let assessment = assess_claim(&claim, &repo);
        assert_eq!(assessment.status, "UNRESOLVED");
        assert!(assessment
            .residual
            .iter()
            .any(|item| item.class == "MissingMechanism"));

        let verdict_text = "CheckedVerdict theorem=T object_sha256=a";
        fs::write(repo.join("verdict.txt"), verdict_text).unwrap();
        let digest = sha256::hex(verdict_text.as_bytes());
        let capability = json::parse(
            format!(
                r#"{{"schema":"tekmerion.claim/1","id":"c","statement":"prose","target":{{"kind":"theorem","name":"T","task":"t.T"}},"transition":"generalises","required":[{{"role":"replay","kind":"checked_verdict","path":"verdict.txt","sha256":"{digest}","capability":"hol-kernel-replay"}}]}}"#
            )
            .as_bytes(),
        )
        .unwrap();
        let path = write_claim(&repo, capability);
        let claim = load_claim(&path).unwrap();
        let assessment = assess_claim(&claim, &repo);
        assert!(
            assessment
                .residual
                .iter()
                .any(|item| item.class == "MissingCapability"),
            "{}",
            assessment.render_human()
        );
        let _ = fs::remove_dir_all(&repo);
    }

    #[test]
    fn sibling_transfer_emission_without_verdict_is_only_transferred() {
        let repo = temp_repo("sibling");
        let text = format!(
            "5270f8bd55a5234b6d26ce337e840c876dbe6bf381e49a7cb7dc11ebcde2a820  var.o\nwrote out/variant.answer mode=answer bytes=123\n{}",
            "===VERDICT=== status=checked theorem=TASK object_sha256={}\n".replace("{}", &"0".repeat(64))
        );
        fs::write(repo.join("receipt.md"), &text).unwrap();
        let digest = sha256::hex(text.as_bytes());
        let claim = json::parse(
            format!(
                r#"{{"schema":"tekmerion.claim/1","id":"s","statement":"prose","target":{{"kind":"theorem","name":"TASK","task":"x.TASK"}},"transition":"generalises","required":[{{"role":"transfer","kind":"sibling_transfer","path":"receipt.md","sha256":"{digest}","variant_object_sha256":"5270f8bd55a5234b6d26ce337e840c876dbe6bf381e49a7cb7dc11ebcde2a820","answer_marker":"variant.answer"}}]}}"#
            )
            .as_bytes(),
        )
        .unwrap();
        let path = write_claim(&repo, claim);
        let claim = load_claim(&path).unwrap();
        let assessment = assess_claim(&claim, &repo);
        assert_eq!(assessment.status, "UNRESOLVED");
        assert_eq!(
            assessment.results[0].supported_transitions,
            vec!["transferred".to_string()]
        );
        assert!(assessment
            .residual
            .iter()
            .any(|item| item.class == "MissingMechanism"));
        let _ = fs::remove_dir_all(&repo);
    }

    #[test]
    fn refusal_refutes_but_is_not_a_completion_disproof_mapping() {
        let repo = temp_repo("refusal");
        let refusal = r#"{"status":"refused","task":"x.TASK","reason":"test refusal"}"#;
        fs::write(repo.join("refusal.json"), refusal).unwrap();
        let digest = sha256::hex(refusal.as_bytes());
        let claim = json::parse(
            format!(
                r#"{{"schema":"tekmerion.claim/1","id":"r","statement":"prose","target":{{"kind":"theorem","name":"TASK","task":"x.TASK"}},"transition":"refuted","required":[{{"role":"refusal","kind":"refusal","path":"refusal.json","sha256":"{digest}"}}]}}"#
            )
            .as_bytes(),
        )
        .unwrap();
        let path = write_claim(&repo, claim);
        let claim = load_claim(&path).unwrap();
        let assessment = assess_claim(&claim, &repo);
        assert_eq!(assessment.status, "REFUTED");
        assert_eq!(assessment.refutation.unwrap().0, "refusal");
        let _ = fs::remove_dir_all(&repo);
    }

    #[test]
    fn embedded_path_escape_is_refused() {
        let repo = temp_repo("escape");
        let claim = json::parse(
            br#"{"schema":"tekmerion.claim/1","id":"e","statement":"prose","target":"t.T","transition":"checked","required":[{"role":"v","kind":"checked_verdict","path":"../outside.txt","sha256":"0000000000000000000000000000000000000000000000000000000000000000"}]}"#,
        )
        .unwrap();
        let path = write_claim(&repo, claim);
        let claim = load_claim(&path).unwrap();
        let assessment = assess_claim(&claim, &repo);
        assert_eq!(assessment.results[0].state, "unreadable");
        assert!(assessment.results[0].detail.contains("parent-directory"));
        let _ = fs::remove_dir_all(&repo);
    }
}

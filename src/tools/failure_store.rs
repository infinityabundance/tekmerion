//! Content-addressed failure-evidence store (T11.131.2a port of
//! `dev/failure_store/store.py`). **Not on the verdict path.**
//!
//! An append-only, content-addressed record store over `events/`,
//! `diagnoses/`, `links/` and `negative/`. Each record is a canonical JSON
//! object (sorted keys, compact, UTF-8); its id is the SHA-256 of exactly those
//! bytes and the file `<id>.json` contains exactly those bytes. Reading adds
//! the derived `id` in memory. The typed classifier never inflates a resource
//! limit, backend exception, missing premise or policy refusal into a refuted
//! proposition.
//!
//! `seed-real` ingests the committed refusal and receipts natively through
//! `failure_store_seed::seed_real` (same deterministic records as the Python
//! tool); all read/verify/view/index operations and all validators are native
//! and parity-tested against the committed store.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

use crate::tools::json::{self, Json};
use crate::tools::sha256;

pub const SCHEMA_EVENT: &str = "tekmerion-failure-event/v1";
pub const SCHEMA_DIAGNOSIS: &str = "tekmerion-failure-diagnosis/v1";
pub const SCHEMA_LINK: &str = "tekmerion-failure-link/v1";
pub const SCHEMA_NEGATIVE: &str = "tekmerion-failure-negative/v1";
pub const SCHEMA_INDEX: &str = "tekmerion-failure-store-index/v1";

pub const OUTCOME_TYPES: &[&str] = &[
    "residual",
    "missing_premise",
    "counterexample",
    "representation_mismatch",
    "unsupported_semantics",
    "resource_exhausted",
    "backend_exception",
    "policy_refusal",
];

pub const FAILURE_KINDS: &[&str] = &[
    "mathematical_residual",
    "missing_premise",
    "incorrect_invariant",
    "missing_range_bound",
    "missing_witness",
    "representation_mismatch",
    "semantic_gap",
    "abstraction_gap",
    "verified_counterexample",
    "tactic_failure",
    "resource_exhaustion",
    "implementation_defect",
    "assurance_refusal",
];

pub const RETENTION_TIERS: &[&str] = &["occurrence", "structured", "diagnostic", "replayable"];

pub const EDGE_KINDS: &[&str] = &[
    "depends_on",
    "caused_by",
    "refines",
    "contradicts",
    "resolved_by",
    "generalizes",
    "recurs_in",
    "supersedes",
    "invalidated_by",
];

pub const EDGE_STATUS: &[&str] = &["hypothesis", "established"];
pub const AUTHORITIES: &[&str] = &["certified_impossibility", "empirical_strategy_failure"];
pub const REPLAY_STATUS: &[&str] = &[
    "replayed",
    "command-recorded-not-run",
    "artifact-retained",
    "not-recorded",
];
pub const CONFIDENCE: &[&str] = &["low", "medium", "high"];
pub const RELATIONS: &[&str] = &["confirms", "corrects", "supersedes"];

pub fn edge_meaning(kind: &str) -> Option<&'static str> {
    Some(match kind {
        "depends_on" => "from depends on to",
        "caused_by" => "from was caused by to",
        "refines" => "from is refined to to (to is the smaller residual or record)",
        "contradicts" => "from contradicts to",
        "resolved_by" => "from is resolved by to",
        "generalizes" => "from generalizes to",
        "recurs_in" => "from recurs in to",
        "supersedes" => "from supersedes to",
        "invalidated_by" => "from is invalidated by to",
        _ => return None,
    })
}

pub const SUPERSESSIONS_RELATIVE: &str = "research/axis-a/supersessions.json";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoreError(pub String);

impl std::fmt::Display for StoreError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for StoreError {}

fn err<T>(message: impl Into<String>) -> Result<T, StoreError> {
    Err(StoreError(message.into()))
}

fn require(condition: bool, message: impl Into<String>) -> Result<(), StoreError> {
    if condition {
        Ok(())
    } else {
        err(message)
    }
}

pub fn canonical_bytes(body: &Json) -> Vec<u8> {
    json::encode(body).into_bytes()
}

pub fn address(body: &Json) -> String {
    sha256::hex(&canonical_bytes(body))
}

pub fn sha256_file(path: &Path) -> Result<String, String> {
    sha256::hex_file(path)
}

fn is_hex64_text(value: &str) -> bool {
    value.len() == 64
        && value
            .bytes()
            .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
}

// ---------------------------------------------------------------------------
// Supersession annotation (derived; records stay immutable)
// ---------------------------------------------------------------------------

pub fn load_supersession_entries(repo_root: Option<&Path>) -> Vec<Json> {
    let Some(root) = repo_root else {
        return Vec::new();
    };
    let path = root.join(SUPERSESSIONS_RELATIVE);
    if !path.is_file() {
        return Vec::new();
    }
    let Ok(bytes) = fs::read(&path) else {
        return Vec::new();
    };
    let Ok(body) = json::parse_exact(&bytes) else {
        return Vec::new();
    };
    let entries = match &body {
        Json::Obj(map) => map.get("supersessions").cloned(),
        _ => Some(body),
    };
    match entries {
        Some(Json::Arr(items)) => items
            .into_iter()
            .filter(|item| matches!(item, Json::Obj(_)))
            .collect(),
        _ => Vec::new(),
    }
}

pub fn annotate_event_supersession(body: &mut Json, repo_root: Option<&Path>) {
    let entries = load_supersession_entries(repo_root);
    if entries.is_empty() {
        return;
    }
    let Some(provenance) = body.get("provenance").cloned() else {
        return;
    };
    let Json::Arr(provenance_items) = provenance else {
        return;
    };
    let Some(root_map) = body.as_obj_mut() else {
        return;
    };
    let mut applied: BTreeSet<String> = BTreeSet::new();
    // Per-source buckets keyed by provenance index, in first-match order.
    let mut bucket_order: Vec<usize> = Vec::new();
    let mut buckets: BTreeMap<usize, (BTreeSet<String>, Vec<Json>)> = BTreeMap::new();
    for entry in &entries {
        let Some(superseded) = entry
            .get("superseded")
            .filter(|v| matches!(v, Json::Obj(_)))
        else {
            continue;
        };
        let path = superseded.get_str("path").unwrap_or("");
        let digest = superseded.get_str("sha256").unwrap_or("");
        if path.is_empty() || digest.is_empty() {
            continue;
        }
        for (index, source) in provenance_items.iter().enumerate() {
            if !matches!(source, Json::Obj(_)) {
                continue;
            }
            if source.get_str("path") == Some(path) && source.get_str("sha256") == Some(digest) {
                let bucket = buckets.entry(index).or_insert_with(|| {
                    bucket_order.push(index);
                    (BTreeSet::new(), Vec::new())
                });
                if let Some(id) = entry.get("id").and_then(Json::as_str) {
                    bucket.0.insert(id.to_string());
                    applied.insert(id.to_string());
                }
                bucket.1.push(Json::object([
                    ("id", entry.get("id").cloned().unwrap_or(Json::Null)),
                    (
                        "superseding",
                        entry.get("superseding").cloned().unwrap_or(Json::Null),
                    ),
                    ("reason", entry.get("reason").cloned().unwrap_or(Json::Null)),
                ]));
            }
        }
    }
    if !bucket_order.is_empty() {
        if let Some(Json::Arr(items)) = root_map.get_mut("provenance") {
            for index in bucket_order {
                if let Some((ids, supersessions)) = buckets.get(&index) {
                    if let Some(Json::Obj(source)) = items.get_mut(index) {
                        source.insert(
                            "superseded_by".to_string(),
                            Json::array(ids.iter().map(|id| Json::Str(id.clone()))),
                        );
                        source.insert(
                            "supersessions".to_string(),
                            Json::Arr(supersessions.clone()),
                        );
                    }
                }
            }
        }
    }
    if !applied.is_empty() {
        root_map.insert(
            "superseded_by".to_string(),
            Json::array(applied.iter().map(|id| Json::Str(id.clone()))),
        );
        root_map.insert(
            "effective_status".to_string(),
            Json::Str("superseded".into()),
        );
    }
}

// ---------------------------------------------------------------------------
// Typed outcome classification
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Classification {
    pub kind: &'static str,
    pub category: &'static str,
    pub logical_status: &'static str,
    pub logical_invalidity: bool,
    pub can_exclude: bool,
    pub caveat: String,
}

impl Classification {
    pub fn to_json(&self) -> Json {
        Json::object([
            ("kind", Json::Str(self.kind.into())),
            ("category", Json::Str(self.category.into())),
            ("logical_status", Json::Str(self.logical_status.into())),
            ("logical_invalidity", Json::Bool(self.logical_invalidity)),
            ("can_exclude", Json::Bool(self.can_exclude)),
            ("caveat", Json::Str(self.caveat.clone())),
        ])
    }
}

fn py_repr(text: &str) -> String {
    if !text.contains('\'') {
        format!("'{text}'")
    } else if !text.contains('"') {
        format!("\"{text}\"")
    } else {
        format!("'{}'", text.replace('\'', "\\'"))
    }
}

fn counterexample_is_validated(outcome: &Json) -> bool {
    let Some(validation) = outcome
        .get("validation")
        .filter(|v| matches!(v, Json::Obj(_)))
    else {
        return false;
    };
    if validation.get_str("status") != Some("checked") {
        return false;
    }
    let checker = validation
        .get("checker")
        .and_then(Json::as_str)
        .unwrap_or("")
        .trim();
    let domain = validation
        .get("domain")
        .and_then(Json::as_str)
        .unwrap_or("")
        .trim();
    !checker.is_empty() && !domain.is_empty()
}

pub fn classify(outcome: &Json) -> Result<Classification, StoreError> {
    let kind = outcome.get_str("type").unwrap_or("");
    let simple = |kind: &'static str,
                  category: &'static str,
                  logical_status: &'static str,
                  logical_invalidity: bool,
                  can_exclude: bool,
                  caveat: &str| {
        Ok(Classification {
            kind,
            category,
            logical_status,
            logical_invalidity,
            can_exclude,
            caveat: caveat.to_string(),
        })
    };
    match kind {
        "residual" => simple(
            "mathematical_residual",
            "typed-residual",
            "not-refuted",
            false,
            false,
            "a residual names a discrepancy; it is not a refutation",
        ),
        "missing_premise" => {
            let named = outcome
                .get("required")
                .and_then(Json::as_array)
                .map(|items| {
                    items
                        .iter()
                        .any(|p| p.as_str().map(|s| !s.trim().is_empty()).unwrap_or(false))
                })
                .unwrap_or(false);
            let caveat = if named {
                "a named premise is still missing; the proposition is neither proved nor refuted"
            } else {
                "no required premise is named; the gap is asserted, not evidenced"
            };
            simple(
                "missing_premise",
                "insufficient-evidence",
                "not-refuted",
                false,
                false,
                caveat,
            )
        }
        "counterexample" => {
            if counterexample_is_validated(outcome) {
                let domain = outcome
                    .get("validation")
                    .and_then(|v| v.get_str("domain"))
                    .unwrap_or("");
                let caveat = format!(
                    "the refutation holds in the checked domain {} only; it is not a universal falsehood",
                    py_repr(domain)
                );
                Ok(Classification {
                    kind: "verified_counterexample",
                    category: "validated-refutation",
                    logical_status: "refuted-in-domain",
                    logical_invalidity: true,
                    can_exclude: true,
                    caveat,
                })
            } else {
                simple(
                    "missing_witness",
                    "insufficient-evidence",
                    "not-refuted",
                    false,
                    false,
                    "an unvalidated or rejected witness is not a refutation",
                )
            }
        }
        "representation_mismatch" => simple(
            "representation_mismatch",
            "typed-residual",
            "not-refuted",
            false,
            false,
            "a representation mismatch concerns form and encoding, not truth",
        ),
        "unsupported_semantics" => simple(
            "semantic_gap",
            "unsupported-functionality",
            "not-refuted",
            false,
            false,
            "unsupported functionality is a gap in the backend, not a false theorem",
        ),
        "resource_exhausted" => simple(
            "resource_exhaustion",
            "exhausted-resources",
            "not-refuted",
            false,
            false,
            "resource exhaustion neither refutes nor confirms the proposition",
        ),
        "backend_exception" => simple(
            "implementation_defect",
            "implementation-fault",
            "not-refuted",
            false,
            false,
            "a backend exception is an implementation or tactic fault, not a refutation",
        ),
        "policy_refusal" => simple(
            "assurance_refusal",
            "policy-refusal",
            "not-refuted",
            false,
            false,
            "a policy refusal withholds assurance; no mathematical claim follows",
        ),
        other => err(format!(
            "unknown outcome type: {}",
            if outcome.get("type").is_none() {
                "None".to_string()
            } else {
                py_repr(other)
            }
        )),
    }
}

// ---------------------------------------------------------------------------
// Validation
// ---------------------------------------------------------------------------

fn require_dict<'a>(value: Option<&'a Json>, name: &str) -> Result<&'a Json, StoreError> {
    match value {
        Some(v @ Json::Obj(_)) => Ok(v),
        _ => err(format!("{name} must be an object")),
    }
}

fn require_dict_value<'a>(value: Option<&'a Json>, name: &str) -> Result<&'a Json, StoreError> {
    require_dict(value, name)
}

fn require_str(value: Option<&Json>, name: &str) -> Result<(), StoreError> {
    let ok = value
        .and_then(Json::as_str)
        .map(|s| !s.trim().is_empty())
        .unwrap_or(false);
    require(ok, format!("{name} must be a non-empty string"))
}

fn require_hex(value: Option<&Json>, name: &str) -> Result<(), StoreError> {
    let ok = value
        .and_then(Json::as_str)
        .map(is_hex64_text)
        .unwrap_or(false);
    require(ok, format!("{name} must be a 64-hex id"))
}

fn validate_evidence(evidence: Option<&Json>, name: &str) -> Result<(), StoreError> {
    let Some(Json::Arr(items)) = evidence else {
        return err(format!("{name} must be a list"));
    };
    for (index, item) in items.iter().enumerate() {
        let item = require_dict_value(Some(item), &format!("{name}[{index}]"))?;
        require_str(item.get("source"), &format!("{name}[{index}].source"))?;
        require_str(item.get("detail"), &format!("{name}[{index}].detail"))?;
    }
    Ok(())
}

fn validate_outcome(outcome: Option<&Json>) -> Result<&Json, StoreError> {
    let outcome = require_dict_value(outcome, "outcome")?;
    let kind = outcome.get_str("type").unwrap_or("");
    require(
        OUTCOME_TYPES.contains(&kind),
        format!(
            "outcome.type must be one of {:?}, got {}",
            OUTCOME_TYPES,
            if outcome.get("type").is_none() {
                "None".to_string()
            } else {
                py_repr(kind)
            }
        ),
    )?;
    match kind {
        "residual" => require_str(outcome.get("residual"), "outcome.residual")?,
        "missing_premise" => {
            require_str(outcome.get("theorem"), "outcome.theorem")?;
            let ok = match outcome.get("required") {
                None => true,
                Some(Json::Arr(_)) => true,
                _ => false,
            };
            require(ok, "outcome.required must be a list")?;
        }
        "counterexample" => {
            require_str(outcome.get("proposition"), "outcome.proposition")?;
            require_str(outcome.get("witness"), "outcome.witness")?;
            let validation = require_dict_value(outcome.get("validation"), "outcome.validation")?;
            let status = validation.get_str("status").unwrap_or("");
            require(
                ["unvalidated", "checked", "rejected"].contains(&status),
                "outcome.validation.status must be unvalidated, checked or rejected",
            )?;
            if status == "checked" {
                require_str(validation.get("checker"), "outcome.validation.checker")?;
                require_str(validation.get("domain"), "outcome.validation.domain")?;
            }
            if status == "rejected" {
                require_str(validation.get("reason"), "outcome.validation.reason")?;
            }
        }
        "representation_mismatch" => {
            require_str(outcome.get("expected"), "outcome.expected")?;
            require_str(outcome.get("actual"), "outcome.actual")?;
        }
        "unsupported_semantics" => require_str(outcome.get("operation"), "outcome.operation")?,
        "resource_exhausted" => {
            let limit = require_dict_value(outcome.get("limit"), "outcome.limit")?;
            require_str(limit.get("resource"), "outcome.limit.resource")?;
            require_str(limit.get("limit"), "outcome.limit.limit")?;
        }
        "backend_exception" => require_str(outcome.get("diagnostic"), "outcome.diagnostic")?,
        "policy_refusal" => require_str(outcome.get("violation"), "outcome.violation")?,
        _ => {}
    }
    Ok(outcome)
}

fn is_int_ge(value: &Json, minimum: i64) -> bool {
    match value {
        Json::Int(v) => *v >= minimum,
        Json::UInt(v) => *v >= minimum as u64,
        Json::Num(v) => v.is_finite() && v.fract() == 0.0 && *v >= minimum as f64,
        _ => false,
    }
}

fn validate_replay(replay: Option<&Json>) -> Result<(), StoreError> {
    let replay = require_dict_value(replay, "replay")?;
    let status = replay.get_str("status").unwrap_or("");
    require(
        REPLAY_STATUS.contains(&status),
        format!("replay.status must be one of {:?}", REPLAY_STATUS),
    )?;
    if status == "not-recorded" {
        require_str(replay.get("reason"), "replay.reason")?;
    }
    if status == "replayed" || status == "command-recorded-not-run" {
        require_str(replay.get("command"), "replay.command")?;
    }
    if status == "replayed" || status == "artifact-retained" {
        let Some(Json::Arr(artifacts)) = replay.get("artifacts") else {
            return err("replay.artifacts must be a non-empty list");
        };
        require(
            !artifacts.is_empty(),
            "replay.artifacts must be a non-empty list",
        )?;
        for (index, artifact) in artifacts.iter().enumerate() {
            let artifact =
                require_dict_value(Some(artifact), &format!("replay.artifacts[{index}]"))?;
            require_str(
                artifact.get("path"),
                &format!("replay.artifacts[{index}].path"),
            )?;
            require_hex(
                artifact.get("sha256"),
                &format!("replay.artifacts[{index}].sha256"),
            )?;
        }
    }
    Ok(())
}

pub fn validate_event(body: &Json) -> Result<(), StoreError> {
    if !matches!(body, Json::Obj(_)) {
        return err("event must be an object");
    }
    require(
        body.get_str("schema") == Some(SCHEMA_EVENT),
        format!("event.schema must be {SCHEMA_EVENT}"),
    )?;
    require(
        body.get_str("record_class") == Some("observation"),
        "event.record_class must be observation",
    )?;
    require_str(body.get("recorded_at"), "recorded_at")?;
    require_str(body.get("attempt"), "attempt")?;
    let parent_ok = match body.get("parent") {
        Some(Json::Null) => true,
        Some(Json::Str(text)) => is_hex64_text(text),
        _ => false,
    };
    require(parent_ok, "parent must be null or a 64-hex id")?;
    require_str(body.get("obligation"), "obligation")?;
    require_str(body.get("context"), "context")?;
    require_str(body.get("backend"), "backend")?;
    let before = require_dict_value(body.get("before"), "before")?;
    require_str(before.get("state"), "before.state")?;
    let outcome = validate_outcome(body.get("outcome"))?;
    let operation = require_dict_value(body.get("operation"), "operation")?;
    require_str(operation.get("name"), "operation.name")?;
    let Some(Json::Arr(dependencies)) = body.get("dependencies") else {
        return err("dependencies must be a list");
    };
    for (index, dependency) in dependencies.iter().enumerate() {
        let dependency = require_dict_value(Some(dependency), &format!("dependencies[{index}]"))?;
        require_str(
            dependency.get("obligation"),
            &format!("dependencies[{index}].obligation"),
        )?;
        require_str(
            dependency.get("description"),
            &format!("dependencies[{index}].description"),
        )?;
    }
    let cost = require_dict_value(body.get("cost"), "cost")?;
    for key in ["wall_millis", "memory_bytes", "steps"] {
        let Some(value) = cost.get(key) else {
            return err(format!("cost.{key} must be present"));
        };
        require(
            value.is_null() || is_int_ge(value, 0),
            format!("cost.{key} must be null or a non-negative integer"),
        )?;
    }
    let Some(Json::Arr(provenance)) = body.get("provenance") else {
        return err("provenance must be a non-empty list");
    };
    require(
        !provenance.is_empty(),
        "provenance must be a non-empty list",
    )?;
    for (index, source) in provenance.iter().enumerate() {
        let source = require_dict_value(Some(source), &format!("provenance[{index}]"))?;
        require_str(source.get("role"), &format!("provenance[{index}].role"))?;
        require_str(source.get("path"), &format!("provenance[{index}].path"))?;
        require_hex(source.get("sha256"), &format!("provenance[{index}].sha256"))?;
    }
    let retention = require_dict_value(body.get("retention"), "retention")?;
    let tier = retention.get_str("tier").unwrap_or("");
    require(
        RETENTION_TIERS.contains(&tier),
        format!("retention.tier must be one of {:?}", RETENTION_TIERS),
    )?;
    validate_replay(body.get("replay"))?;
    let observation = require_dict_value(body.get("observation"), "observation")?;
    let observation_empty = match observation {
        Json::Obj(map) => map.is_empty(),
        _ => false,
    };
    require(!observation_empty, "observation must not be empty")?;
    let epistemic = require_dict_value(body.get("epistemic"), "epistemic")?;
    let derived = classify(outcome)?;
    require(
        epistemic.get_str("category") == Some(derived.category),
        format!(
            "epistemic.category must match the typed classification ({}), got {}",
            py_repr(derived.category),
            epistemic
                .get("category")
                .map(|v| match v {
                    Json::Str(s) => py_repr(s),
                    _ => "None".to_string(),
                })
                .unwrap_or_else(|| "None".to_string())
        ),
    )?;
    require(
        matches!(epistemic.get("logical_invalidity"), Some(Json::Bool(_))),
        "epistemic.logical_invalidity must be a boolean",
    )?;
    require(
        epistemic.get_bool("logical_invalidity") == Some(derived.logical_invalidity),
        "logical_invalidity may be true only for a counterexample validated by a \
         named checker in a named domain; a timeout, missing artifact, backend \
         exception or policy refusal is never a false theorem",
    )?;
    require_str(epistemic.get("note"), "epistemic.note")?;
    Ok(())
}

pub fn validate_diagnosis(body: &Json) -> Result<(), StoreError> {
    if !matches!(body, Json::Obj(_)) {
        return err("diagnosis must be an object");
    }
    require(
        body.get_str("schema") == Some(SCHEMA_DIAGNOSIS),
        format!("diagnosis.schema must be {SCHEMA_DIAGNOSIS}"),
    )?;
    require(
        body.get_str("record_class") == Some("diagnosis"),
        "diagnosis.record_class must be diagnosis",
    )?;
    require_hex(body.get("of"), "diagnosis.of")?;
    let kind = body.get_str("kind").unwrap_or("");
    require(
        FAILURE_KINDS.contains(&kind),
        format!("diagnosis.kind must be one of {:?}", FAILURE_KINDS),
    )?;
    let confidence = body.get_str("confidence").unwrap_or("");
    require(
        CONFIDENCE.contains(&confidence),
        format!("diagnosis.confidence must be one of {:?}", CONFIDENCE),
    )?;
    let relation = body.get_str("relation").unwrap_or("");
    require(
        RELATIONS.contains(&relation),
        format!("diagnosis.relation must be one of {:?}", RELATIONS),
    )?;
    let supersedes = body.get("supersedes");
    if relation == "supersedes" {
        require_hex(supersedes, "diagnosis.supersedes")?;
    } else {
        require(
            matches!(supersedes, None | Some(Json::Null)),
            "only a supersedes diagnosis may name a superseded diagnosis",
        )?;
    }
    validate_evidence(body.get("evidence"), "diagnosis.evidence")?;
    require_str(body.get("rationale"), "diagnosis.rationale")?;
    Ok(())
}

pub fn validate_link(body: &Json) -> Result<(), StoreError> {
    if !matches!(body, Json::Obj(_)) {
        return err("link must be an object");
    }
    require(
        body.get_str("schema") == Some(SCHEMA_LINK),
        format!("link.schema must be {SCHEMA_LINK}"),
    )?;
    require(
        body.get_str("record_class") == Some("link"),
        "link.record_class must be link",
    )?;
    require_hex(body.get("from"), "link.from")?;
    require_hex(body.get("to"), "link.to")?;
    require(
        body.get_str("from") != body.get_str("to"),
        "a link must not be a self-loop",
    )?;
    let kind = body.get_str("kind").unwrap_or("");
    require(
        EDGE_KINDS.contains(&kind),
        format!("link.kind must be one of {:?}", EDGE_KINDS),
    )?;
    let status = body.get_str("status").unwrap_or("");
    require(
        EDGE_STATUS.contains(&status),
        format!("link.status must be one of {:?}", EDGE_STATUS),
    )?;
    let evidence = body.get("evidence");
    validate_evidence(evidence, "link.evidence")?;
    if status == "established" {
        let non_empty = matches!(evidence, Some(Json::Arr(items)) if !items.is_empty());
        require(non_empty, "an established link requires evidence")?;
    }
    Ok(())
}

pub fn validate_negative(body: &Json) -> Result<(), StoreError> {
    if !matches!(body, Json::Obj(_)) {
        return err("negative knowledge must be an object");
    }
    require(
        body.get_str("schema") == Some(SCHEMA_NEGATIVE),
        format!("negative.schema must be {SCHEMA_NEGATIVE}"),
    )?;
    require(
        body.get_str("record_class") == Some("negative-knowledge"),
        "negative.record_class must be negative-knowledge",
    )?;
    let kind = body.get_str("kind").unwrap_or("");
    require(
        FAILURE_KINDS.contains(&kind),
        format!("negative.kind must be one of {:?}", FAILURE_KINDS),
    )?;
    require_str(body.get("statement"), "negative.statement")?;
    require_str(body.get("domain"), "negative.domain")?;
    let authority = body.get_str("authority").unwrap_or("");
    require(
        AUTHORITIES.contains(&authority),
        format!("negative.authority must be one of {:?}", AUTHORITIES),
    )?;
    validate_evidence(body.get("evidence"), "negative.evidence")?;
    require(
        body.get("attempts")
            .map(|v| is_int_ge(v, 1))
            .unwrap_or(false),
        "negative.attempts must be a positive integer",
    )?;
    let Some(Json::Arr(events)) = body.get("events") else {
        return err("negative.events must be a non-empty list");
    };
    require(
        !events.is_empty(),
        "negative.events must be a non-empty list",
    )?;
    for (index, event_id) in events.iter().enumerate() {
        require_hex(Some(event_id), &format!("negative.events[{index}]"))?;
    }
    require(
        body.get("scheduling_weight")
            .map(|v| is_int_ge(v, 0))
            .unwrap_or(false),
        "negative.scheduling_weight must be a non-negative integer",
    )?;
    if authority == "certified_impossibility" {
        let has_evidence =
            matches!(body.get("evidence"), Some(Json::Arr(items)) if !items.is_empty());
        require(has_evidence, "a certified impossibility requires evidence")?;
        let refutation = require_dict_value(
            body.get("refutation"),
            "negative.refutation (required for certified)",
        )?;
        require_hex(refutation.get("event"), "negative.refutation.event")?;
        require_str(refutation.get("domain"), "negative.refutation.domain")?;
        require(
            refutation.get_str("domain") == body.get_str("domain"),
            "a certified impossibility must name the same domain as its refutation",
        )?;
    } else {
        require(
            matches!(body.get("refutation"), None | Some(Json::Null)),
            "an empirical strategy failure must not carry a refutation claim",
        )?;
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// Store
// ---------------------------------------------------------------------------

#[derive(Debug, Clone)]
pub struct FailureStore {
    pub root: PathBuf,
    pub repo_root: Option<PathBuf>,
}

pub fn directory_name(kind: &str) -> Option<&'static str> {
    Some(match kind {
        "event" => "events",
        "diagnosis" => "diagnoses",
        "link" => "links",
        "negative" => "negative",
        _ => return None,
    })
}

fn json_str<'a>(value: &'a Json, key: &str) -> &'a str {
    value.get_str(key).unwrap_or("")
}

/// Digests of Python prototypes retired in the content-addressed deletion
/// ledger. A historical failure event may cite a retired source path; it is
/// accepted only when the recorded provenance digest equals the retired
/// entry's digest in `research/rust-port-deletions.json`.
fn retired_provenance_digests(repo_root: &Path) -> BTreeMap<String, String> {
    let mut out = BTreeMap::new();
    let Ok(bytes) = fs::read(repo_root.join("research/rust-port-deletions.json")) else {
        return out;
    };
    let Ok(doc) = json::parse(&bytes) else {
        return out;
    };
    let Some(deletions) = doc.get("deletions").and_then(Json::as_array) else {
        return out;
    };
    for entry in deletions {
        if entry.get_str("status") != Some("retired") {
            continue;
        }
        let path = entry.get_str("path").unwrap_or("");
        let sha = entry.get_str("sha256").unwrap_or("");
        if !path.is_empty() && !sha.is_empty() {
            out.insert(path.to_string(), sha.to_string());
        }
    }
    out
}

impl FailureStore {
    pub fn new(root: impl Into<PathBuf>, repo_root: Option<PathBuf>) -> Self {
        FailureStore {
            root: root.into(),
            repo_root,
        }
    }

    pub fn directory(&self, kind: &str) -> Result<PathBuf, StoreError> {
        match directory_name(kind) {
            Some(name) => Ok(self.root.join(name)),
            None => err(format!("unknown record kind: {}", py_repr(kind))),
        }
    }

    pub fn path_for(&self, kind: &str, record_id: &str) -> Result<PathBuf, StoreError> {
        Ok(self.directory(kind)?.join(format!("{record_id}.json")))
    }

    pub fn put(&self, kind: &str, body: &Json) -> Result<(String, bool), StoreError> {
        match kind {
            "event" => validate_event(body)?,
            "diagnosis" => validate_diagnosis(body)?,
            "link" => validate_link(body)?,
            "negative" => validate_negative(body)?,
            _ => return err(format!("unknown record kind: {}", py_repr(kind))),
        }
        let record_id = address(body);
        let data = canonical_bytes(body);
        let directory = self.directory(kind)?;
        fs::create_dir_all(&directory).map_err(|error| {
            StoreError(format!("cannot create {}: {error}", directory.display()))
        })?;
        let path = directory.join(format!("{record_id}.json"));
        if path.exists() {
            let existing = fs::read(&path)
                .map_err(|error| StoreError(format!("cannot read {}: {error}", path.display())))?;
            if existing == data {
                return Ok((record_id, false));
            }
            return err(format!(
                "append-only violation: {} exists with different bytes for address {record_id}",
                path.display()
            ));
        }
        self.validate_references(kind, body)?;
        let mut options = fs::OpenOptions::new();
        options.write(true).create_new(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o644);
        }
        match options.open(&path) {
            Ok(mut handle) => {
                handle.write_all(&data).map_err(|error| {
                    StoreError(format!("cannot write {}: {error}", path.display()))
                })?;
                Ok((record_id, true))
            }
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {
                let existing = fs::read(&path).map_err(|error| {
                    StoreError(format!("cannot read {}: {error}", path.display()))
                })?;
                if existing == data {
                    Ok((record_id, false))
                } else {
                    err(format!(
                        "append-only violation: concurrent write to {}",
                        path.display()
                    ))
                }
            }
            Err(error) => err(format!("cannot create {}: {error}", path.display())),
        }
    }

    fn validate_references(&self, kind: &str, body: &Json) -> Result<(), StoreError> {
        if kind == "event" {
            return Ok(());
        }
        let events = self.events()?;
        if kind == "diagnosis" {
            let of = json_str(body, "of");
            if !events.contains_key(of) {
                return err(format!("diagnosis names an unknown event: {of}"));
            }
            if let Some(supersedes) = body.get("supersedes").and_then(Json::as_str) {
                match self.diagnoses()?.get(supersedes) {
                    None => {
                        return err(format!(
                            "diagnosis supersedes an unknown diagnosis: {supersedes}"
                        ))
                    }
                    Some(target) => {
                        if json_str(target, "of") != of {
                            return err("diagnosis supersedes a diagnosis of another event");
                        }
                    }
                }
            }
        } else if kind == "link" {
            for endpoint in ["from", "to"] {
                let value = json_str(body, endpoint);
                if !events.contains_key(value) {
                    return err(format!("link names an unknown {endpoint} event: {value}"));
                }
            }
            for existing in self.links()?.values() {
                if json_str(existing, "from") == json_str(body, "from")
                    && json_str(existing, "to") == json_str(body, "to")
                    && json_str(existing, "kind") == json_str(body, "kind")
                {
                    return err(format!(
                        "duplicate edge: ({}, {}, {})",
                        py_repr(json_str(body, "from")),
                        py_repr(json_str(body, "to")),
                        py_repr(json_str(body, "kind"))
                    ));
                }
            }
        } else if kind == "negative" {
            if let Some(Json::Arr(event_ids)) = body.get("events") {
                for event_id in event_ids {
                    let id = event_id.as_str().unwrap_or("");
                    if !events.contains_key(id) {
                        return err(format!("negative knowledge names an unknown event: {id}"));
                    }
                }
            }
            if json_str(body, "authority") == "certified_impossibility" {
                let refutation_event = body
                    .get("refutation")
                    .and_then(|r| r.get_str("event"))
                    .unwrap_or("");
                let Some(event) = events.get(refutation_event) else {
                    return err("a certified impossibility requires a refutation event");
                };
                let outcome = event.get("outcome").unwrap_or(&Json::Null);
                let derived = classify(outcome)?;
                if !(derived.kind == "verified_counterexample" && derived.logical_invalidity) {
                    return err(
                        "a certified impossibility must be backed by a validated counterexample",
                    );
                }
            }
        }
        Ok(())
    }

    pub fn add_event(&self, body: &Json) -> Result<(String, bool), StoreError> {
        self.put("event", body)
    }
    pub fn add_diagnosis(&self, body: &Json) -> Result<(String, bool), StoreError> {
        self.put("diagnosis", body)
    }
    pub fn add_link(&self, body: &Json) -> Result<(String, bool), StoreError> {
        self.put("link", body)
    }
    pub fn add_negative(&self, body: &Json) -> Result<(String, bool), StoreError> {
        self.put("negative", body)
    }

    pub fn records(&self, kind: &str) -> Result<BTreeMap<String, Json>, StoreError> {
        let directory = self.directory(kind)?;
        let mut found = BTreeMap::new();
        if !directory.is_dir() {
            return Ok(found);
        }
        let mut paths: Vec<(String, PathBuf)> = Vec::new();
        for entry in fs::read_dir(&directory)
            .map_err(|error| StoreError(format!("cannot read {}: {error}", directory.display())))?
        {
            let entry = entry.map_err(|error| {
                StoreError(format!("cannot read {}: {error}", directory.display()))
            })?;
            let name = entry.file_name().to_string_lossy().into_owned();
            if name.ends_with(".json") {
                paths.push((name, entry.path()));
            }
        }
        paths.sort_by(|a, b| a.0.cmp(&b.0));
        for (name, path) in paths {
            let raw = fs::read(&path).map_err(|error| {
                StoreError(format!("unreadable record {}: {error}", path.display()))
            })?;
            let digest = sha256::hex(&raw);
            let stem = name.trim_end_matches(".json");
            if stem != digest {
                return err(format!(
                    "content-address mismatch: {} is named {stem} but hashes to {digest}",
                    path.display()
                ));
            }
            let body = json::parse_exact(&raw).map_err(|error| {
                StoreError(format!("unreadable record {}: {error}", path.display()))
            })?;
            if canonical_bytes(&body) != raw {
                return err(format!(
                    "record {} is not in canonical form",
                    path.display()
                ));
            }
            let mut body = body;
            if let Some(map) = body.as_obj_mut() {
                map.insert("id".to_string(), Json::Str(stem.to_string()));
            } else {
                return err(format!(
                    "unreadable record {}: not a JSON object",
                    path.display()
                ));
            }
            if kind == "event" {
                annotate_event_supersession(&mut body, self.repo_root.as_deref());
            }
            found.insert(stem.to_string(), body);
        }
        Ok(found)
    }

    pub fn events(&self) -> Result<BTreeMap<String, Json>, StoreError> {
        self.records("event")
    }
    pub fn diagnoses(&self) -> Result<BTreeMap<String, Json>, StoreError> {
        self.records("diagnosis")
    }
    pub fn links(&self) -> Result<BTreeMap<String, Json>, StoreError> {
        self.records("link")
    }
    pub fn negative(&self) -> Result<BTreeMap<String, Json>, StoreError> {
        self.records("negative")
    }

    pub fn index(&self) -> Result<Json, StoreError> {
        let events = self.events()?;
        let diagnoses = self.diagnoses()?;
        let links = self.links()?;
        let negative = self.negative()?;
        let mut event_rows = Vec::new();
        let mut logical_refutations = 0i64;
        for (event_id, event) in &events {
            let outcome = event.get("outcome").unwrap_or(&Json::Null);
            let derived = classify(outcome)?;
            if derived.logical_invalidity {
                logical_refutations += 1;
            }
            let sources: Vec<Json> = event
                .get("provenance")
                .and_then(Json::as_array)
                .map(|items| {
                    items
                        .iter()
                        .map(|source| Json::Str(json_str(source, "path").to_string()))
                        .collect()
                })
                .unwrap_or_default();
            event_rows.push(Json::object([
                ("id", Json::Str(event_id.clone())),
                (
                    "recorded_at",
                    event.get("recorded_at").cloned().unwrap_or(Json::Null),
                ),
                (
                    "attempt",
                    event.get("attempt").cloned().unwrap_or(Json::Null),
                ),
                (
                    "obligation",
                    event.get("obligation").cloned().unwrap_or(Json::Null),
                ),
                (
                    "outcome_type",
                    Json::Str(json_str(outcome, "type").to_string()),
                ),
                ("kind", Json::Str(derived.kind.to_string())),
                (
                    "epistemic_category",
                    Json::Str(derived.category.to_string()),
                ),
                (
                    "logical_status",
                    Json::Str(derived.logical_status.to_string()),
                ),
                (
                    "retention_tier",
                    event
                        .get("retention")
                        .and_then(|r| r.get("tier"))
                        .cloned()
                        .unwrap_or(Json::Null),
                ),
                ("sources", Json::Arr(sources)),
            ]));
        }
        let mut link_ids: Vec<&String> = links.keys().collect();
        link_ids.sort_by(|a, b| {
            let la = &links[*a];
            let lb = &links[*b];
            (
                json_str(la, "from"),
                json_str(la, "to"),
                json_str(la, "kind"),
            )
                .cmp(&(
                    json_str(lb, "from"),
                    json_str(lb, "to"),
                    json_str(lb, "kind"),
                ))
        });
        let mut edge_rows = Vec::new();
        for link_id in &link_ids {
            let link = &links[*link_id];
            let kind = json_str(link, "kind");
            edge_rows.push(Json::object([
                ("id", Json::Str((*link_id).clone())),
                ("from", link.get("from").cloned().unwrap_or(Json::Null)),
                ("to", link.get("to").cloned().unwrap_or(Json::Null)),
                ("kind", link.get("kind").cloned().unwrap_or(Json::Null)),
                ("status", link.get("status").cloned().unwrap_or(Json::Null)),
                (
                    "meaning",
                    Json::Str(edge_meaning(kind).unwrap_or("").to_string()),
                ),
                (
                    "evidence",
                    link.get("evidence").cloned().unwrap_or(Json::Null),
                ),
            ]));
        }
        let mut diagnosis_rows = Vec::new();
        for (diagnosis_id, diagnosis) in &diagnoses {
            diagnosis_rows.push(Json::object([
                ("id", Json::Str(diagnosis_id.clone())),
                ("of", diagnosis.get("of").cloned().unwrap_or(Json::Null)),
                ("kind", diagnosis.get("kind").cloned().unwrap_or(Json::Null)),
                (
                    "relation",
                    diagnosis.get("relation").cloned().unwrap_or(Json::Null),
                ),
                (
                    "confidence",
                    diagnosis.get("confidence").cloned().unwrap_or(Json::Null),
                ),
                (
                    "supersedes",
                    diagnosis.get("supersedes").cloned().unwrap_or(Json::Null),
                ),
            ]));
        }
        let mut negative_rows = Vec::new();
        let mut certified = 0i64;
        for (negative_id, entry) in &negative {
            let authority = json_str(entry, "authority");
            if authority == "certified_impossibility" {
                certified += 1;
            }
            negative_rows.push(Json::object([
                ("id", Json::Str(negative_id.clone())),
                ("kind", entry.get("kind").cloned().unwrap_or(Json::Null)),
                (
                    "authority",
                    entry.get("authority").cloned().unwrap_or(Json::Null),
                ),
                ("domain", entry.get("domain").cloned().unwrap_or(Json::Null)),
                (
                    "statement",
                    entry.get("statement").cloned().unwrap_or(Json::Null),
                ),
                (
                    "attempts",
                    entry.get("attempts").cloned().unwrap_or(Json::Null),
                ),
                (
                    "scheduling_weight",
                    entry
                        .get("scheduling_weight")
                        .cloned()
                        .unwrap_or(Json::Null),
                ),
                ("events", entry.get("events").cloned().unwrap_or(Json::Null)),
                (
                    "may_exclude_in_its_domain",
                    Json::Bool(authority == "certified_impossibility"),
                ),
            ]));
        }
        let established = links
            .values()
            .filter(|link| link.get_str("status") == Some("established"))
            .count() as i64;
        Ok(Json::object([
            ("schema", Json::Str(SCHEMA_INDEX.into())),
            (
                "generated_by",
                Json::Str("dev/failure_store/store.py".into()),
            ),
            (
                "counts",
                Json::object([
                    ("events", Json::Int(event_rows.len() as i64)),
                    ("diagnoses", Json::Int(diagnosis_rows.len() as i64)),
                    ("links", Json::Int(edge_rows.len() as i64)),
                    ("links_established", Json::Int(established)),
                    (
                        "links_hypothesis",
                        Json::Int(edge_rows.len() as i64 - established),
                    ),
                    ("negative_knowledge", Json::Int(negative_rows.len() as i64)),
                    ("certified_impossibilities", Json::Int(certified)),
                    (
                        "empirical_strategy_failures",
                        Json::Int(negative_rows.len() as i64 - certified),
                    ),
                    ("logical_refutations", Json::Int(logical_refutations)),
                ]),
            ),
            ("events", Json::Arr(event_rows)),
            ("edges", Json::Arr(edge_rows)),
            ("diagnoses", Json::Arr(diagnosis_rows)),
            ("negative_knowledge", Json::Arr(negative_rows)),
        ]))
    }

    pub fn write_index(&self) -> Result<PathBuf, StoreError> {
        let path = self.root.join("index.json");
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(|error| {
                StoreError(format!("cannot create {}: {error}", parent.display()))
            })?;
        }
        let index = self.index()?;
        let data = format!("{}\n", json::encode_pretty(&index, 2));
        fs::write(&path, data)
            .map_err(|error| StoreError(format!("cannot write {}: {error}", path.display())))?;
        Ok(path)
    }

    pub fn may_exclude(
        &self,
        candidate_domain: &str,
    ) -> Result<(bool, Option<String>), StoreError> {
        for entry in self.negative()?.values() {
            if json_str(entry, "authority") == "certified_impossibility"
                && json_str(entry, "domain") == candidate_domain
            {
                return Ok((true, entry.get_str("id").map(str::to_string)));
            }
        }
        Ok((false, None))
    }

    pub fn scheduling_weight(&self, candidate_domain: &str) -> Result<i64, StoreError> {
        let mut total = 0i64;
        for entry in self.negative()?.values() {
            if json_str(entry, "authority") == "empirical_strategy_failure"
                && json_str(entry, "domain") == candidate_domain
            {
                total += entry.get_i64("scheduling_weight").unwrap_or(0);
            }
        }
        Ok(total)
    }

    pub fn verify(&self) -> Vec<String> {
        let mut problems = Vec::new();
        let retired = self
            .repo_root
            .as_deref()
            .map(retired_provenance_digests)
            .unwrap_or_default();
        let mut records: BTreeMap<&str, BTreeMap<String, Json>> = BTreeMap::new();
        for kind in ["event", "diagnosis", "link", "negative"] {
            match self.records(kind) {
                Ok(items) => {
                    records.insert(kind, items);
                }
                Err(error) => {
                    problems.push(error.0);
                    records.insert(kind, BTreeMap::new());
                }
            }
        }
        let empty = BTreeMap::new();
        let events = records.get("event").unwrap_or(&empty);
        let diagnoses = records.get("diagnosis").unwrap_or(&empty);
        let links = records.get("link").unwrap_or(&empty);
        let negative = records.get("negative").unwrap_or(&empty);
        for (kind, items) in &records {
            for (record_id, body) in items {
                let mut payload = body.clone();
                if let Some(map) = payload.as_obj_mut() {
                    map.remove("id");
                }
                let result = match *kind {
                    "event" => validate_event(&payload),
                    "diagnosis" => validate_diagnosis(&payload),
                    "link" => validate_link(&payload),
                    "negative" => validate_negative(&payload),
                    _ => Ok(()),
                };
                if let Err(error) = result {
                    problems.push(format!("{kind} {record_id}: {}", error.0));
                }
            }
        }
        if let Some(repo_root) = &self.repo_root {
            for (event_id, event) in events {
                if let Some(provenance) = event.get("provenance").and_then(Json::as_array) {
                    for source in provenance {
                        let path_text = json_str(source, "path");
                        if !repo_root.join(path_text).is_file() {
                            let recorded = json_str(source, "sha256");
                            let retired_match = retired
                                .get(path_text)
                                .map(|sha| sha == recorded)
                                .unwrap_or(false);
                            if !retired_match {
                                problems.push(format!(
                                    "event {event_id}: provenance source missing: {path_text}"
                                ));
                            }
                        }
                    }
                }
            }
        }
        for (diagnosis_id, diagnosis) in diagnoses {
            let of = json_str(diagnosis, "of");
            if !events.contains_key(of) {
                problems.push(format!("diagnosis {diagnosis_id}: unknown event {of}"));
            }
            if let Some(supersedes) = diagnosis.get("supersedes").and_then(Json::as_str) {
                match diagnoses.get(supersedes) {
                    None => problems.push(format!(
                        "diagnosis {diagnosis_id}: supersedes unknown diagnosis {supersedes}"
                    )),
                    Some(target) => {
                        if json_str(target, "of") != of {
                            problems.push(format!(
                                "diagnosis {diagnosis_id}: supersedes a diagnosis of another event"
                            ));
                        }
                    }
                }
            }
        }
        let mut seen: BTreeSet<(String, String, String)> = BTreeSet::new();
        for (link_id, link) in links {
            for endpoint in ["from", "to"] {
                let value = json_str(link, endpoint);
                if !events.contains_key(value) {
                    problems.push(format!("link {link_id}: unknown {endpoint} event {value}"));
                }
            }
            let key = (
                json_str(link, "from").to_string(),
                json_str(link, "to").to_string(),
                json_str(link, "kind").to_string(),
            );
            if !seen.insert(key.clone()) {
                problems.push(format!(
                    "link {link_id}: duplicate edge ({}, {}, {})",
                    py_repr(&key.0),
                    py_repr(&key.1),
                    py_repr(&key.2)
                ));
            }
        }
        for (negative_id, entry) in negative {
            if let Some(Json::Arr(event_ids)) = entry.get("events") {
                for event_id in event_ids {
                    let id = event_id.as_str().unwrap_or("");
                    if !events.contains_key(id) {
                        problems.push(format!("negative {negative_id}: unknown event {id}"));
                    }
                }
            }
            if json_str(entry, "authority") == "certified_impossibility" {
                let refutation_event = entry
                    .get("refutation")
                    .and_then(|r| r.get_str("event"))
                    .unwrap_or("");
                match events.get(refutation_event) {
                    None => problems.push(format!(
                        "negative {negative_id}: certified impossibility without a refutation event"
                    )),
                    Some(event) => {
                        let outcome = event.get("outcome").unwrap_or(&Json::Null);
                        match classify(outcome) {
                            Ok(derived) => {
                                if !(derived.kind == "verified_counterexample"
                                    && derived.logical_invalidity)
                                {
                                    problems.push(format!(
                                        "negative {negative_id}: certified impossibility is not backed by a validated counterexample"
                                    ));
                                }
                            }
                            Err(error) => {
                                problems.push(format!("negative {negative_id}: {}", error.0))
                            }
                        }
                    }
                }
            }
        }
        problems
    }

    pub fn provenance_drift(&self) -> Vec<Json> {
        let mut drift = Vec::new();
        let Some(repo_root) = &self.repo_root else {
            return drift;
        };
        let Ok(events) = self.events() else {
            return drift;
        };
        for (event_id, event) in events {
            if let Some(provenance) = event.get("provenance").and_then(Json::as_array) {
                for source in provenance {
                    let path_text = json_str(source, "path");
                    let path = repo_root.join(path_text);
                    if !path.is_file() {
                        continue;
                    }
                    let Ok(current) = sha256::hex_file(&path) else {
                        continue;
                    };
                    let recorded = json_str(source, "sha256");
                    if current != recorded {
                        drift.push(Json::object([
                            ("event_id", Json::Str(event_id.clone())),
                            ("path", Json::Str(path_text.to_string())),
                            ("recorded", Json::Str(recorded.to_string())),
                            ("current", Json::Str(current)),
                        ]));
                    }
                }
            }
        }
        drift
    }
}

// ---------------------------------------------------------------------------
// CLI (mirrors dev/failure_store/store.py)
// ---------------------------------------------------------------------------

pub fn default_repo_root() -> PathBuf {
    // The Rust module lives at <repo>/src/tools/failure_store.rs; the tool
    // owns repository data relative to its current working directory when no
    // explicit --root is passed. Callers (API/tests) pass the repository root
    // explicitly.
    std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."))
}

pub fn run_cli(argv: &[String]) -> i32 {
    let mut root: Option<String> = None;
    let mut command: Option<String> = None;
    let mut positional: Vec<String> = Vec::new();
    let mut index = 0;
    while index < argv.len() {
        let token = &argv[index];
        if token == "--root" {
            index += 1;
            if index >= argv.len() {
                eprintln!("error: --root requires a directory");
                return 2;
            }
            root = Some(argv[index].clone());
        } else if token.starts_with("--root=") {
            root = Some(token["--root=".len()..].to_string());
        } else if token.starts_with('-') {
            eprintln!("error: unknown option {token}");
            return 2;
        } else if command.is_none() {
            command = Some(token.clone());
        } else {
            positional.push(token.clone());
        }
        index += 1;
    }
    let Some(command) = command else {
        eprintln!("error: a command is required (seed-real|index|list|show|graph|negative|verify)");
        return 2;
    };
    let repo_root = default_repo_root();
    let root_path = match root {
        Some(value) => PathBuf::from(value),
        None => repo_root.join("research").join("failures"),
    };
    let store = FailureStore::new(root_path, Some(repo_root));
    match run_command(&store, &command, &positional) {
        Ok(code) => code,
        Err(error) => {
            eprintln!("error: {}", error.0);
            2
        }
    }
}

fn run_command(
    store: &FailureStore,
    command: &str,
    positional: &[String],
) -> Result<i32, StoreError> {
    match command {
        "seed-real" => {
            let repo_root = store.repo_root.clone().unwrap_or_else(default_repo_root);
            let (added, duplicate) =
                crate::tools::failure_store_seed::seed_real(store, &repo_root)?;
            println!(
                "seed-real: added={added} duplicate={duplicate} root={}",
                store.root.display()
            );
            Ok(0)
        }
        "index" => {
            let path = store.write_index()?;
            println!("wrote {}", path.display());
            Ok(0)
        }
        "list" => {
            let events = store.events()?;
            if events.is_empty() {
                println!("no events");
                return Ok(0);
            }
            for (event_id, event) in &events {
                let outcome = event.get("outcome").unwrap_or(&Json::Null);
                let derived = classify(outcome)?;
                println!(
                    "{}  {:<22} {:<26} {}",
                    event_id,
                    json_str(outcome, "type"),
                    derived.category,
                    json_str(event, "obligation")
                );
            }
            Ok(0)
        }
        "show" => {
            let prefix = positional.first().map(String::as_str).unwrap_or("");
            let events = store.events()?;
            let event_id = if events.contains_key(prefix) {
                prefix.to_string()
            } else {
                let matches: Vec<&String> =
                    events.keys().filter(|id| id.starts_with(prefix)).collect();
                if matches.is_empty() {
                    return err(format!("no event id starts with {}", py_repr(prefix)));
                }
                if matches.len() > 1 {
                    return err(format!(
                        "ambiguous prefix {}: {}",
                        py_repr(prefix),
                        matches
                            .iter()
                            .map(|id| (**id).clone())
                            .collect::<Vec<_>>()
                            .join(", ")
                    ));
                }
                matches[0].clone()
            };
            let event = events.get(&event_id).unwrap();
            let diagnoses_map = store.diagnoses()?;
            let diagnoses: Vec<&Json> = diagnoses_map
                .values()
                .filter(|d| json_str(d, "of") == event_id)
                .collect();
            let links_map = store.links()?;
            let links: Vec<&Json> = links_map
                .values()
                .filter(|l| json_str(l, "from") == event_id || json_str(l, "to") == event_id)
                .collect();
            let negative_map = store.negative()?;
            let negative: Vec<&Json> = negative_map
                .values()
                .filter(|n| {
                    n.get("events")
                        .and_then(Json::as_array)
                        .map(|items| items.iter().any(|v| v.as_str() == Some(event_id.as_str())))
                        .unwrap_or(false)
                })
                .collect();
            println!("id={event_id}");
            println!("{}", json::encode_pretty(event, 2));
            println!("\ndiagnoses={}", diagnoses.len());
            let mut diagnoses_sorted = diagnoses.clone();
            diagnoses_sorted.sort_by(|a, b| json_str(a, "id").cmp(json_str(b, "id")));
            println!(
                "{}",
                json::encode_pretty(
                    &Json::Arr(diagnoses_sorted.into_iter().cloned().collect()),
                    2
                )
            );
            println!("\nlinks={}", links.len());
            let mut links_sorted = links.clone();
            links_sorted.sort_by(|a, b| json_str(a, "id").cmp(json_str(b, "id")));
            println!(
                "{}",
                json::encode_pretty(&Json::Arr(links_sorted.into_iter().cloned().collect()), 2)
            );
            println!("\nnegative_knowledge={}", negative.len());
            let mut negative_sorted = negative.clone();
            negative_sorted.sort_by(|a, b| json_str(a, "id").cmp(json_str(b, "id")));
            println!(
                "{}",
                json::encode_pretty(
                    &Json::Arr(negative_sorted.into_iter().cloned().collect()),
                    2
                )
            );
            Ok(0)
        }
        "graph" => {
            let links = store.links()?;
            if links.is_empty() {
                println!("no links");
                return Ok(0);
            }
            let mut values: Vec<&Json> = links.values().collect();
            values.sort_by(|a, b| {
                (json_str(a, "from"), json_str(a, "kind"), json_str(a, "to")).cmp(&(
                    json_str(b, "from"),
                    json_str(b, "kind"),
                    json_str(b, "to"),
                ))
            });
            for link in &values {
                let from = json_str(link, "from");
                let to = json_str(link, "to");
                let kind = json_str(link, "kind");
                println!(
                    "{} --{}[{}]--> {}  ({})",
                    &from[..from.len().min(12)],
                    kind,
                    json_str(link, "status"),
                    &to[..to.len().min(12)],
                    edge_meaning(kind).unwrap_or("")
                );
            }
            let index = store.index()?;
            let counts = index.get("counts").unwrap_or(&Json::Null);
            println!(
                "\nlinks={} established={} hypothesis={}",
                counts.get_i64("links").unwrap_or(0),
                counts.get_i64("links_established").unwrap_or(0),
                counts.get_i64("links_hypothesis").unwrap_or(0)
            );
            Ok(0)
        }
        "negative" => {
            let entries = store.negative()?;
            if entries.is_empty() {
                println!("no negative knowledge");
                return Ok(0);
            }
            let index = store.index()?;
            for entry in entries.values() {
                let domain = json_str(entry, "domain");
                let (may_exclude, _) = store.may_exclude(domain)?;
                let id = json_str(entry, "id");
                println!(
                    "{}  {:<28} may_exclude={:<5} weight={}  {}",
                    &id[..id.len().min(12)],
                    json_str(entry, "authority"),
                    may_exclude.to_string(),
                    entry.get_i64("scheduling_weight").unwrap_or(0),
                    domain
                );
                println!("             {}", json_str(entry, "statement"));
            }
            let counts = index.get("counts").unwrap_or(&Json::Null);
            println!(
                "\ncertified_impossibilities={} empirical_strategy_failures={}",
                counts.get_i64("certified_impossibilities").unwrap_or(0),
                counts.get_i64("empirical_strategy_failures").unwrap_or(0)
            );
            Ok(0)
        }
        "verify" => {
            let problems = store.verify();
            let drift = store.provenance_drift();
            let index = store.index()?;
            let counts = index.get("counts").unwrap_or(&Json::Null);
            println!(
                "events={} diagnoses={} links={} negative={} certified_impossibilities={} logical_refutations={}",
                counts.get_i64("events").unwrap_or(0),
                counts.get_i64("diagnoses").unwrap_or(0),
                counts.get_i64("links").unwrap_or(0),
                counts.get_i64("negative_knowledge").unwrap_or(0),
                counts.get_i64("certified_impossibilities").unwrap_or(0),
                counts.get_i64("logical_refutations").unwrap_or(0)
            );
            for problem in &problems {
                println!("PROBLEM {problem}");
            }
            for item in &drift {
                println!(
                    "PROVENANCE_DRIFT event {} {} recorded {} current {}",
                    item.get_str("event_id").unwrap_or(""),
                    item.get_str("path").unwrap_or(""),
                    item.get_str("recorded").unwrap_or(""),
                    item.get_str("current").unwrap_or("")
                );
            }
            if !drift.is_empty() {
                println!(
                    "provenance_drift={} (non-fatal: recorded source changed; event preserved, not rewritten)",
                    drift.len()
                );
            }
            if !problems.is_empty() {
                return Ok(1);
            }
            println!("ok");
            Ok(0)
        }
        other => err(format!("unknown command {}", py_repr(other))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn outcome(kind: &str, extra: Json) -> Json {
        let mut map = match extra {
            Json::Obj(m) => m,
            _ => BTreeMap::new(),
        };
        map.insert("type".to_string(), Json::Str(kind.to_string()));
        Json::Obj(map)
    }

    #[test]
    fn canonical_bytes_and_address_match_python_shape() {
        let one =
            json::parse_exact(br#"{"b":2,"a":1,"nested":{"z":[3,2,1],"y":"\u00e9"}}"#).unwrap();
        let two =
            json::parse_exact(br#"{"nested":{"y":"\u00e9","z":[3,2,1]},"a":1,"b":2}"#).unwrap();
        assert_eq!(canonical_bytes(&one), canonical_bytes(&two));
        let raw = canonical_bytes(&one);
        assert!(raw.starts_with(b"{\"a\":1,\"b\":2,"));
        assert!(!raw.contains(&b' '));
        assert!(!raw.contains(&b'\n'));
        assert_eq!(address(&one), sha256::hex(&raw));
    }

    #[test]
    fn classification_is_conservative_for_all_eight_outcomes() {
        let cases: Vec<(&str, Json, &str, &str, bool)> = vec![
            (
                "residual",
                outcome(
                    "residual",
                    Json::object([("residual", Json::Str("r".into()))]),
                ),
                "mathematical_residual",
                "typed-residual",
                false,
            ),
            (
                "missing_premise",
                outcome(
                    "missing_premise",
                    Json::object([
                        ("theorem", Json::Str("T".into())),
                        ("required", Json::array([Json::Str("p".into())])),
                    ]),
                ),
                "missing_premise",
                "insufficient-evidence",
                false,
            ),
            (
                "representation_mismatch",
                outcome(
                    "representation_mismatch",
                    Json::object([
                        ("expected", Json::Str("e".into())),
                        ("actual", Json::Str("a".into())),
                    ]),
                ),
                "representation_mismatch",
                "typed-residual",
                false,
            ),
            (
                "unsupported_semantics",
                outcome(
                    "unsupported_semantics",
                    Json::object([("operation", Json::Str("op".into()))]),
                ),
                "semantic_gap",
                "unsupported-functionality",
                false,
            ),
            (
                "resource_exhausted",
                outcome(
                    "resource_exhausted",
                    Json::object([(
                        "limit",
                        Json::object([
                            ("resource", Json::Str("memory".into())),
                            ("limit", Json::Str("cap".into())),
                        ]),
                    )]),
                ),
                "resource_exhaustion",
                "exhausted-resources",
                false,
            ),
            (
                "backend_exception",
                outcome(
                    "backend_exception",
                    Json::object([("diagnostic", Json::Str("boom".into()))]),
                ),
                "implementation_defect",
                "implementation-fault",
                false,
            ),
            (
                "policy_refusal",
                outcome(
                    "policy_refusal",
                    Json::object([("violation", Json::Str("v".into()))]),
                ),
                "assurance_refusal",
                "policy-refusal",
                false,
            ),
        ];
        for (label, value, kind, category, invalid) in cases {
            let derived = classify(&value).unwrap();
            assert_eq!(derived.kind, kind, "{label}");
            assert_eq!(derived.category, category, "{label}");
            assert_eq!(derived.logical_invalidity, invalid, "{label}");
            assert!(!derived.can_exclude);
        }
        let unvalidated = outcome(
            "counterexample",
            Json::object([
                ("proposition", Json::Str("P".into())),
                ("witness", Json::Str("w".into())),
                (
                    "validation",
                    Json::object([("status", Json::Str("unvalidated".into()))]),
                ),
            ]),
        );
        let derived = classify(&unvalidated).unwrap();
        assert_eq!(derived.kind, "missing_witness");
        assert!(!derived.logical_invalidity);
        let validated = outcome(
            "counterexample",
            Json::object([
                ("proposition", Json::Str("P".into())),
                ("witness", Json::Str("w".into())),
                (
                    "validation",
                    Json::object([
                        ("status", Json::Str("checked".into())),
                        ("checker", Json::Str("kernel".into())),
                        ("domain", Json::Str("64-bit".into())),
                    ]),
                ),
            ]),
        );
        let derived = classify(&validated).unwrap();
        assert_eq!(derived.kind, "verified_counterexample");
        assert_eq!(derived.category, "validated-refutation");
        assert!(derived.logical_invalidity);
        assert!(derived.can_exclude);
        assert!(classify(&outcome(
            "unknown",
            Json::object(Vec::<(String, Json)>::new())
        ))
        .is_err());
    }
}

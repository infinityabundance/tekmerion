//! Bound-observation/v1 recomputation, admission and migration ported from
//! `tools/evidence_dimensions.py` (T11.131.2b).

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;
use std::sync::{Mutex, OnceLock};

use crate::tools::current_evidence;
use crate::tools::evidence_adjudication as adj;
use crate::tools::evidence_metrics as metrics;
use crate::tools::evidence_util as eu;
use crate::tools::json::{self, Json};

pub const BOUND_OBSERVATION_SCHEMA: &str = "bound-observation/v1";
pub const BOUND_OBSERVATION_EXPOSURES: &[&str] =
    &["development-exposed", "clean-object", "unknown"];
pub const SEALED_OBSERVATION_IDENTITY: &str = "sealed-capture-adjudication";

type BenchmarkCache = Mutex<BTreeMap<String, BTreeSet<String>>>;
fn benchmark_cache() -> &'static BenchmarkCache {
    static CACHE: OnceLock<BenchmarkCache> = OnceLock::new();
    CACHE.get_or_init(|| Mutex::new(BTreeMap::new()))
}

pub fn benchmark_tasks(ctx: &eu::EvidenceContext) -> BTreeSet<String> {
    let key = ctx.root.to_string_lossy().to_string();
    if let Ok(cache) = benchmark_cache().lock() {
        if let Some(found) = cache.get(&key) {
            return found.clone();
        }
    }
    let mut tasks = BTreeSet::new();
    let coverage = ctx.root.join("research/axis-a/coverage.csv");
    if let Ok(rows) = eu::csv_rows(&coverage) {
        for row in rows {
            if row.get("status").map(String::as_str) == Some("official_accepted") {
                if let Some(task) = row.get("task") {
                    tasks.insert(task.clone());
                }
            }
        }
    }
    if let Ok(mut cache) = benchmark_cache().lock() {
        cache.insert(key, tasks.clone());
    }
    tasks
}

pub fn exposure_problem(record: &Json, require: bool) -> String {
    let exposure = record.get("exposure");
    let exposure_is_none = exposure.is_none() || exposure.map(Json::is_null).unwrap_or(false);
    if exposure_is_none {
        if require {
            return format!(
                "exposure:missing: bound-observation/v1 requires exposure ({})",
                BOUND_OBSERVATION_EXPOSURES.join(", ")
            );
        }
        return String::new();
    }
    match exposure {
        Some(Json::Str(text)) if BOUND_OBSERVATION_EXPOSURES.contains(&text.as_str()) => {}
        Some(value) => {
            return format!(
                "exposure:invalid:{}: allowed {}",
                eu::py_repr_value(value),
                BOUND_OBSERVATION_EXPOSURES.join(", ")
            );
        }
        None => {}
    }
    if let Some(ledger) = record.get("exposure_record") {
        if !ledger.is_null() {
            let valid = matches!(ledger, Json::Str(text) if !text.trim().is_empty());
            if !valid {
                return "exposure:exposure_record-empty".to_string();
            }
        }
    }
    String::new()
}

pub fn identity_exposure_problem(record: &Json, exposure: Option<&str>) -> String {
    let Some(exposure) = exposure else {
        return String::new();
    };
    let observation = record
        .get("observation")
        .filter(|v| matches!(v, Json::Obj(_)));
    let identity = observation
        .and_then(|o| o.get("identity"))
        .and_then(Json::as_str);
    let identity = match identity {
        Some(text) if !text.is_empty() => text,
        _ => return "identity:missing".to_string(),
    };
    if exposure == "clean-object" {
        if identity == SEALED_OBSERVATION_IDENTITY
            || identity == format!("{SEALED_OBSERVATION_IDENTITY}/clean-object")
        {
            return String::new();
        }
        return format!(
            "identity:{}:claims-stronger-than-clean-object",
            crate::tools::gov_util::py_repr(identity)
        );
    }
    let qualifier = match exposure {
        "development-exposed" => "dev-exposed",
        "unknown" => "unknown",
        _ => return String::new(),
    };
    let expected = format!("{SEALED_OBSERVATION_IDENTITY}/{qualifier}");
    if identity == SEALED_OBSERVATION_IDENTITY {
        return format!(
            "identity:sealed-capture-adjudication-with-exposure:{exposure}: a sealed identity is only allowed when exposure == clean-object"
        );
    }
    if identity != expected {
        return format!(
            "identity:{}:expected:{}:exposure:{exposure}",
            crate::tools::gov_util::py_repr(identity),
            crate::tools::gov_util::py_repr(&expected)
        );
    }
    String::new()
}

fn or_empty_obj(value: Option<&Json>) -> Json {
    match value {
        Some(v) if eu::py_truthy(Some(v)) => v.clone(),
        _ => Json::object(Vec::<(String, Json)>::new()),
    }
}

fn record_path(ctx: &eu::EvidenceContext, path: Option<&Json>) -> Option<std::path::PathBuf> {
    adj::record_path(&ctx.root, path)
}

fn digest_of_recorded_bytes(
    ctx: &eu::EvidenceContext,
    problems: &mut Vec<String>,
    label: &str,
    entry: &Json,
    field: &str,
) -> Option<String> {
    if !matches!(entry, Json::Obj(_)) {
        problems.push(format!("{label}:not-an-object"));
        return None;
    }
    let path = record_path(ctx, entry.get("path"));
    let unavailable = path.as_ref().map(|p| !p.is_file()).unwrap_or(true);
    if unavailable {
        let raw_path = entry.get("path").cloned().unwrap_or(Json::Null);
        problems.push(format!(
            "{label}:bytes-unavailable:{}",
            eu::py_repr_value(&raw_path)
        ));
        return None;
    }
    let path = path.unwrap();
    let actual_bytes = fs::metadata(&path).map(|m| m.len() as i64).unwrap_or(-1);
    let actual_sha = match eu::file_sha256(&path) {
        Ok(value) => value,
        Err(error) => {
            problems.push(format!("{label}:bytes-unavailable:{error}"));
            return None;
        }
    };
    if entry.get("present").and_then(Json::as_bool) == Some(false) {
        problems.push(format!("{label}:recorded-absent"));
    }
    if let Some(recorded_bytes) = entry.get("bytes") {
        if recorded_bytes.as_i64() != Some(actual_bytes) {
            problems.push(format!(
                "{label}:bytes-mismatch:recorded={}:actual={actual_bytes}",
                eu::py_repr_value(recorded_bytes)
            ));
        }
    }
    let recorded = entry
        .get(field)
        .map(eu::json_or_empty_str)
        .unwrap_or_default()
        .trim()
        .to_ascii_lowercase();
    if !eu::is_hex64(Some(&recorded)) {
        problems.push(format!(
            "{label}:digest-unrecorded:{}",
            crate::tools::gov_util::py_repr(&recorded)
        ));
        return None;
    }
    if recorded != actual_sha {
        problems.push(format!(
            "{label}:sha256-mismatch:recorded={recorded}:actual={actual_sha}"
        ));
        return None;
    }
    Some(actual_sha)
}

pub fn answer_self_containment_problems(ctx: &eu::EvidenceContext, record: &Json) -> Vec<String> {
    if !matches!(record, Json::Obj(_)) {
        return vec!["self_containment:record-not-an-object".to_string()];
    }
    let certificate = record.get("certificate").cloned().unwrap_or(Json::Null);
    let statement = record.get("statement").cloned().unwrap_or(Json::Null);
    let cert_obj = certificate.is_null() || matches!(certificate, Json::Obj(_));
    let stmt_obj = statement.is_null() || matches!(statement, Json::Obj(_));
    if !cert_obj || !stmt_obj {
        return vec!["self_containment:certificate-or-statement-not-an-object".to_string()];
    }
    let task = record.get("task").and_then(Json::as_str);
    let cert_path = certificate.get("path");
    let stmt_path = statement.get("path");
    metrics::self_containment_problems(ctx, task, cert_path, stmt_path)
}

pub fn dependency_closure_digest(mask: &Json, nhyps: &Json, nfrees: &Json) -> String {
    let body = Json::object([
        ("axiom_mask_ids", mask.clone()),
        ("nhyps", nhyps.clone()),
        ("nfrees", nfrees.clone()),
    ]);
    let material = format!("dependency-closure/v1\n{}\n", json::encode_canonical(&body));
    eu::text_sha256(&material)
}

fn json_str_or_null(value: Option<&String>) -> Json {
    value.map(|s| Json::Str(s.clone())).unwrap_or(Json::Null)
}

fn components_to_json(components: &BTreeMap<String, Option<String>>) -> Json {
    Json::Obj(
        components
            .iter()
            .map(|(name, value)| (name.clone(), json_str_or_null(value.as_ref())))
            .collect(),
    )
}

fn components_get<'a>(
    components: &'a BTreeMap<String, Option<String>>,
    name: &str,
) -> Option<&'a String> {
    components.get(name).and_then(|value| value.as_ref())
}

fn hex_option(value: Option<&String>) -> bool {
    value.map(|s| eu::is_hex64(Some(s))).unwrap_or(false)
}

fn parse_value_str(parsed: &Json, key: &str) -> String {
    parsed.get(key).map(eu::py_str).unwrap_or_default()
}

fn optional_json_eq(a: Option<&Json>, b: Option<&Json>) -> bool {
    match (a, b) {
        (None, None) => true,
        (Some(Json::Null), None) | (None, Some(Json::Null)) => true,
        (Some(Json::Null), Some(Json::Null)) => true,
        (Some(a), Some(b)) => a == b,
        _ => false,
    }
}

fn optional_json_repr(value: Option<&Json>) -> String {
    value
        .map(eu::py_repr_value)
        .unwrap_or_else(|| "None".to_string())
}

fn option_string_eq_opt_str(a: Option<&String>, b: Option<&str>) -> bool {
    match (a, b) {
        (None, None) => true,
        (Some(a), Some(b)) => a == b,
        _ => false,
    }
}

fn option_string_repr(a: Option<&String>) -> String {
    a.map(|s| crate::tools::gov_util::py_repr(s))
        .unwrap_or_else(|| "None".to_string())
}

#[derive(Debug, Clone)]
pub struct RecomputeResult {
    pub problems: Vec<String>,
    pub recomputed: Json,
}

pub fn recompute_bound_observation(
    ctx: &eu::EvidenceContext,
    record: &Json,
    check_recorded_keys: bool,
    require_exposure: Option<bool>,
) -> RecomputeResult {
    let mut problems: Vec<String> = Vec::new();
    let empty_recomputed = Json::object(Vec::<(String, Json)>::new());
    if !matches!(record, Json::Obj(_)) {
        return RecomputeResult {
            problems: vec!["record:not-an-object".to_string()],
            recomputed: empty_recomputed,
        };
    }
    if record.get_str("schema") != Some(BOUND_OBSERVATION_SCHEMA) {
        let value = record.get("schema").cloned().unwrap_or(Json::Null);
        problems.push(format!("schema:{}", eu::py_repr_value(&value)));
    }
    let task_value = record.get("task");
    let arch_value = record.get("arch");
    let task_is_valid = matches!(task_value, Some(Json::Str(text)) if !text.is_empty());
    if !task_is_valid {
        problems.push("task:missing".to_string());
    }
    let arch = arch_value.and_then(Json::as_str).unwrap_or("");
    if arch != "arm" && arch != "x86" {
        problems.push(format!("arch:{}", optional_json_repr(arch_value)));
    }
    let task = task_value.and_then(Json::as_str).unwrap_or("").to_string();
    let require = match require_exposure {
        Some(value) => value,
        None => {
            if task.is_empty() {
                true
            } else {
                !benchmark_tasks(ctx).contains(&task)
            }
        }
    };
    let exposure = record
        .get("exposure")
        .filter(|v| !v.is_null())
        .and_then(Json::as_str)
        .map(|s| s.to_string());
    let exposure_issue = exposure_problem(record, require);
    if !exposure_issue.is_empty() {
        problems.push(exposure_issue);
    } else {
        let identity_issue = identity_exposure_problem(record, exposure.as_deref());
        if !identity_issue.is_empty() {
            problems.push(identity_issue);
        }
    }
    if !problems.is_empty() {
        return RecomputeResult {
            problems,
            recomputed: empty_recomputed,
        };
    }
    let mut components: BTreeMap<String, Option<String>> = BTreeMap::new();
    let artifact = or_empty_obj(record.get("artifact"));
    components.insert(
        "artifact".to_string(),
        digest_of_recorded_bytes(ctx, &mut problems, "artifact", &artifact, "sha256"),
    );
    let statement = or_empty_obj(record.get("statement"));
    let statement_file_sha = digest_of_recorded_bytes(
        ctx,
        &mut problems,
        "statement-file",
        &statement,
        "file_sha256",
    );
    let expected_map = eu::load_csv_map(&ctx.expected_statements, "task");
    let expected_row = expected_map.get(&task);
    let expected_sha = expected_row
        .and_then(|row| row.get("expected_statement_sha256"))
        .map(|s| s.trim().to_ascii_lowercase())
        .unwrap_or_default();
    if !eu::is_hex64(Some(&expected_sha)) {
        problems.push("statement:no-expected-digest-for-task".to_string());
        components.insert("statement".to_string(), None);
    } else {
        let recorded = statement
            .get("expected_statement_sha256")
            .map(eu::json_or_empty_str)
            .unwrap_or_default()
            .trim()
            .to_ascii_lowercase();
        if recorded != expected_sha {
            problems.push(format!(
                "statement:expected-digest-mismatch:recorded={recorded}:table={expected_sha}"
            ));
        }
        components.insert("statement".to_string(), Some(expected_sha));
    }
    if statement_file_sha.is_none() {
        components.insert("statement".to_string(), None);
    }
    let certificate = or_empty_obj(record.get("certificate"));
    components.insert(
        "certificate".to_string(),
        digest_of_recorded_bytes(ctx, &mut problems, "certificate", &certificate, "sha256"),
    );
    for problem in answer_self_containment_problems(ctx, record) {
        problems.push(problem);
    }
    let semantics = or_empty_obj(record.get("semantics"));
    components.insert(
        "semantics".to_string(),
        digest_of_recorded_bytes(ctx, &mut problems, "semantics", &semantics, "sha256"),
    );
    let expected_semantics = metrics::SEMANTICS_FILE
        .iter()
        .find(|(name, _)| *name == arch)
        .map(|(_, rel)| *rel);
    if let Some(expected_suffix) = expected_semantics {
        let recorded_path = if matches!(semantics, Json::Obj(_)) {
            semantics
                .get("path")
                .and_then(Json::as_str)
                .unwrap_or("")
                .to_string()
        } else {
            String::new()
        };
        if !recorded_path.ends_with(expected_suffix) {
            let raw_path = if matches!(semantics, Json::Obj(_)) {
                semantics.get("path").cloned().unwrap_or(Json::Null)
            } else {
                Json::Null
            };
            problems.push(format!(
                "semantics:wrong-model:recorded={}:expected-suffix={expected_suffix}",
                eu::py_repr_value(&raw_path)
            ));
        }
    }
    let dependencies = or_empty_obj(record.get("dependencies"));
    let mask = dependencies
        .get("axiom_mask_ids")
        .cloned()
        .unwrap_or(Json::Null);
    let nhyps = dependencies.get("nhyps").cloned().unwrap_or(Json::Null);
    let nfrees = dependencies.get("nfrees").cloned().unwrap_or(Json::Null);
    let mask_ok = match &mask {
        Json::Arr(items) => {
            items.len() == 3
                && items
                    .iter()
                    .zip(metrics::FOUNDATIONAL_MASK.iter())
                    .all(|(item, want)| item.as_i64() == Some(*want))
        }
        _ => false,
    };
    let nhyps_zero = matches!(&nhyps, Json::Int(0) | Json::UInt(0))
        || matches!(&nhyps, Json::Bool(false))
        || matches!(&nhyps, Json::Num(n) if *n == 0.0);
    let nfrees_zero = matches!(&nfrees, Json::Int(0) | Json::UInt(0))
        || matches!(&nfrees, Json::Bool(false))
        || matches!(&nfrees, Json::Num(n) if *n == 0.0);
    if !mask_ok || !nhyps_zero || !nfrees_zero {
        problems.push(format!(
            "dependencies:not-foundational:mask={}:nhyps={}:nfrees={}",
            eu::py_repr_value(&mask),
            eu::py_repr_value(&nhyps),
            eu::py_repr_value(&nfrees)
        ));
        components.insert("dependencies".to_string(), None);
    } else {
        let digest = dependency_closure_digest(&mask, &nhyps, &nfrees);
        let recorded = dependencies
            .get("sha256")
            .map(eu::json_or_empty_str)
            .unwrap_or_default()
            .trim()
            .to_ascii_lowercase();
        if recorded != digest {
            problems.push(format!(
                "dependencies:digest-mismatch:recorded={recorded}:recomputed={digest}"
            ));
        }
        components.insert("dependencies".to_string(), Some(digest));
    }
    let target = or_empty_obj(record.get("target_manifest"));
    let manifest_sha =
        digest_of_recorded_bytes(ctx, &mut problems, "target-manifest", &target, "sha256");
    let frozen_doc = match fs::read(&ctx.frozen)
        .ok()
        .and_then(|bytes| json::parse_exact(&bytes).ok())
    {
        Some(doc) => Some(doc),
        None => {
            problems.push("frozen-descriptor-unreadable:frozen descriptor unreadable".to_string());
            None
        }
    };
    if let (Some(frozen_doc), Some(manifest_sha)) = (&frozen_doc, &manifest_sha) {
        if matches!(frozen_doc, Json::Obj(_)) {
            let frozen_manifest = frozen_doc
                .get("manifest_sha256")
                .map(eu::json_or_empty_str)
                .unwrap_or_default()
                .trim()
                .to_ascii_lowercase();
            if frozen_manifest != *manifest_sha {
                problems.push(format!(
                    "target-manifest:disagrees-with-freeze:recorded={manifest_sha}:frozen={frozen_manifest}"
                ));
            }
        }
    }
    components.insert("target_manifest".to_string(), manifest_sha);
    let mut engine_live: Vec<(String, String, String)> = Vec::new();
    let mut engine_freeze_match = Json::object([
        ("value", Json::Str("unknown".into())),
        ("recorded_cargo_lock_sha256", Json::Null),
        ("current_cargo_lock_sha256", Json::Null),
        ("recorded_dependency_closure", Json::Null),
        ("current_dependency_closure", Json::Null),
        ("cargo_lock_match", Json::Bool(false)),
        ("dependency_closure_match", Json::Bool(false)),
        ("reason", Json::Str("current_evidence-unavailable".into())),
    ]);
    let engine = or_empty_obj(record.get("engine"));
    let engine_doc_value = engine.get("doc");
    let engine_doc_readable = matches!(engine_doc_value, Some(Json::Obj(map)) if !map.is_empty());
    let mut engine_doc = if engine_doc_readable {
        engine_doc_value.cloned().unwrap_or(Json::Null)
    } else {
        problems.push("engine:doc-unreadable".to_string());
        if let Json::Obj(map) = &mut engine_freeze_match {
            map.insert(
                "reason".to_string(),
                Json::Str("engine-doc-unreadable".into()),
            );
        }
        Json::object(Vec::<(String, Json)>::new())
    };
    for (index, entry) in eu::json_array(engine_doc.get("engine_binaries"))
        .iter()
        .enumerate()
    {
        let label = format!("engine.binaries[{index}]");
        let complete = matches!(entry, Json::Obj(_))
            && ["path", "bytes", "sha256", "present"]
                .iter()
                .all(|field| entry.get(field).is_some());
        if !complete {
            problems.push(format!("{label}:incomplete-record"));
            continue;
        }
        if entry.get("present").and_then(Json::as_bool) != Some(true) {
            problems.push(format!("{label}:recorded-absent"));
            continue;
        }
        let recorded = entry
            .get("sha256")
            .map(eu::json_or_empty_str)
            .unwrap_or_default()
            .trim()
            .to_ascii_lowercase();
        if !eu::is_hex64(Some(&recorded)) {
            problems.push(format!(
                "{label}:digest-unrecorded:{}",
                crate::tools::gov_util::py_repr(&recorded)
            ));
            continue;
        }
        let full = record_path(ctx, entry.get("path"));
        let available = full.as_ref().map(|p| p.is_file()).unwrap_or(false);
        if !available {
            let raw = entry.get("path").cloned().unwrap_or(Json::Null);
            engine_live.push((
                label,
                "unknown".to_string(),
                format!("bytes-unavailable:{}", eu::py_str(&raw)),
            ));
            continue;
        }
        let full = full.unwrap();
        match eu::file_sha256(&full) {
            Ok(actual) if actual == recorded => {
                engine_live.push((label, "yes".to_string(), String::new()));
            }
            Ok(actual) => engine_live.push((
                label,
                "no".to_string(),
                format!("recorded={recorded}:actual={actual}"),
            )),
            Err(error) => engine_live.push((
                label,
                "unknown".to_string(),
                format!("bytes-unavailable:{error}"),
            )),
        }
    }
    let cargo_lock_entry = engine_doc.get("cargo_lock").cloned().unwrap_or(Json::Null);
    let mut recorded_lock = String::new();
    if engine_doc_readable {
        if !matches!(cargo_lock_entry, Json::Obj(_)) {
            problems.push("engine.cargo_lock:not-an-object".to_string());
        } else {
            if !["path", "bytes", "sha256", "present"]
                .iter()
                .all(|field| cargo_lock_entry.get(field).is_some())
            {
                problems.push("engine.cargo_lock:incomplete-record".to_string());
            }
            if cargo_lock_entry.get("present").and_then(Json::as_bool) != Some(true) {
                problems.push("engine.cargo_lock:recorded-absent".to_string());
            }
            recorded_lock = cargo_lock_entry
                .get("sha256")
                .map(eu::json_or_empty_str)
                .unwrap_or_default()
                .trim()
                .to_ascii_lowercase();
            if !eu::is_hex64(Some(&recorded_lock)) {
                problems.push(format!(
                    "engine.cargo_lock:digest-unrecorded:{}",
                    crate::tools::gov_util::py_repr(&recorded_lock)
                ));
                recorded_lock = String::new();
            }
        }
    }
    let closure_value = engine_doc
        .get("dependency_closure")
        .cloned()
        .unwrap_or(Json::Null);
    let mut closure = closure_value.clone();
    if engine_doc_readable {
        if !matches!(closure_value, Json::Arr(_)) {
            problems.push("engine.dependency_closure:malformed".to_string());
            closure = Json::Null;
        }
        if let Json::Obj(map) = &mut engine_freeze_match {
            map.insert(
                "recorded_cargo_lock_sha256".to_string(),
                if recorded_lock.is_empty() {
                    Json::Null
                } else {
                    Json::Str(recorded_lock.clone())
                },
            );
            map.insert("recorded_dependency_closure".to_string(), closure.clone());
        }
        if let Some(frozen_doc) = frozen_doc
            .as_ref()
            .filter(|doc| matches!(doc, Json::Obj(_)))
        {
            let frozen_lock = frozen_doc
                .get("cargo_lock")
                .and_then(|lock| lock.get("sha256"))
                .map(eu::json_or_empty_str)
                .unwrap_or_default()
                .trim()
                .to_ascii_lowercase();
            let frozen_closure = frozen_doc
                .get("dependency_closure")
                .cloned()
                .unwrap_or(Json::Null);
            let lock_match = !recorded_lock.is_empty() && recorded_lock == frozen_lock;
            let closure_match = matches!(closure, Json::Arr(_)) && closure == frozen_closure;
            if let Json::Obj(map) = &mut engine_freeze_match {
                map.insert(
                    "current_cargo_lock_sha256".to_string(),
                    if frozen_lock.is_empty() {
                        Json::Null
                    } else {
                        Json::Str(frozen_lock.clone())
                    },
                );
                map.insert(
                    "current_dependency_closure".to_string(),
                    frozen_closure.clone(),
                );
                map.insert("cargo_lock_match".to_string(), Json::Bool(lock_match));
                map.insert(
                    "dependency_closure_match".to_string(),
                    Json::Bool(closure_match),
                );
                if lock_match && closure_match {
                    map.insert("value".to_string(), Json::Str("yes".into()));
                    map.insert("reason".to_string(), Json::Str(String::new()));
                } else {
                    map.insert("value".to_string(), Json::Str("no".into()));
                    let recorded_display = if recorded_lock.is_empty() {
                        "unavailable"
                    } else {
                        &recorded_lock
                    };
                    let frozen_display = if frozen_lock.is_empty() {
                        "unavailable".to_string()
                    } else {
                        frozen_lock.clone()
                    };
                    let mut reason = format!(
                        "engine-freeze-mismatch:cargo_lock recorded={recorded_display}:current={frozen_display}"
                    );
                    if !closure_match {
                        reason.push_str(";dependency_closure=differs");
                    }
                    map.insert("reason".to_string(), Json::Str(reason));
                }
            }
        } else if let Json::Obj(map) = &mut engine_freeze_match {
            map.insert(
                "reason".to_string(),
                Json::Str("frozen-descriptor-unreadable".into()),
            );
        }
    }
    let engine_sha = current_evidence::engine_identity_from_doc(&engine_doc);
    let recorded_engine = engine
        .get("identity_sha256")
        .map(eu::json_or_empty_str)
        .unwrap_or_default()
        .trim()
        .to_ascii_lowercase();
    let engine_sha_hex = engine_sha
        .as_ref()
        .map(|value| eu::is_hex64(Some(value)))
        .unwrap_or(false);
    if !engine_sha_hex {
        problems.push("engine:identity-unavailable".to_string());
    } else if !eu::is_hex64(Some(&recorded_engine)) {
        problems.push("engine:identity-sha256-missing".to_string());
    } else if recorded_engine != *engine_sha.as_ref().unwrap() {
        problems.push(format!(
            "engine:identity-mismatch:recorded={recorded_engine}:recomputed={}",
            engine_sha.as_ref().unwrap()
        ));
    }
    components.insert(
        "engine".to_string(),
        if engine_sha_hex { engine_sha } else { None },
    );
    let kernel = or_empty_obj(record.get("kernel"));
    let kernel_doc = or_empty_obj(kernel.get("doc"));
    let hol = or_empty_obj(kernel_doc.get("hol"));
    let entry_point = or_empty_obj(hol.get("entry_point"));
    let _ = digest_of_recorded_bytes(
        ctx,
        &mut problems,
        "kernel.hol.entry_point",
        &entry_point,
        "sha256",
    );
    for (index, entry) in eu::json_array(hol.get("library")).iter().enumerate() {
        let _ = digest_of_recorded_bytes(
            ctx,
            &mut problems,
            &format!("kernel.hol.library[{index}]"),
            entry,
            "sha256",
        );
    }
    for (index, entry) in eu::json_array(kernel_doc.get("kernel_library"))
        .iter()
        .enumerate()
    {
        let _ = digest_of_recorded_bytes(
            ctx,
            &mut problems,
            &format!("kernel.scripts[{index}]"),
            entry,
            "sha256",
        );
    }
    let kernel_sha = current_evidence::kernel_identity_from_doc(&kernel_doc);
    let recorded_kernel = kernel
        .get("identity_sha256")
        .map(eu::json_or_empty_str)
        .unwrap_or_default()
        .trim()
        .to_ascii_lowercase();
    let kernel_sha_hex = kernel_sha
        .as_ref()
        .map(|value| eu::is_hex64(Some(value)))
        .unwrap_or(false);
    if !kernel_sha_hex {
        problems.push("kernel:identity-unavailable".to_string());
    } else if recorded_kernel != *kernel_sha.as_ref().unwrap() {
        problems.push(format!(
            "kernel:identity-mismatch:recorded={recorded_kernel}:recomputed={}",
            kernel_sha.as_ref().unwrap()
        ));
    }
    components.insert(
        "kernel".to_string(),
        if kernel_sha_hex { kernel_sha } else { None },
    );
    let configuration_sha = crate::tools::evidence_keys::configuration_identity(record);
    let recorded_configuration = match record.get("configuration") {
        Some(value) if matches!(value, Json::Obj(_)) => value
            .get("sha256")
            .map(eu::json_or_empty_str)
            .unwrap_or_default(),
        _ => record
            .get("configuration_sha256")
            .map(eu::json_or_empty_str)
            .unwrap_or_default(),
    };
    let configuration_sha_hex = configuration_sha
        .as_ref()
        .map(|value| eu::is_hex64(Some(value)))
        .unwrap_or(false);
    if !configuration_sha_hex {
        problems.push("configuration:identity-unavailable".to_string());
    } else {
        let recorded = recorded_configuration.trim().to_ascii_lowercase();
        if !recorded.is_empty() && recorded != *configuration_sha.as_ref().unwrap() {
            problems.push(format!(
                "configuration:identity-mismatch:recorded={recorded}:recomputed={}",
                configuration_sha.as_ref().unwrap()
            ));
        }
    }
    components.insert(
        "configuration".to_string(),
        if configuration_sha_hex {
            configuration_sha
        } else {
            None
        },
    );
    let transcript = or_empty_obj(record.get("transcript"));
    let mut transcript_text: Option<String> = None;
    let mut transcript_sha: Option<String> = None;
    let mut transcript_len: Option<i64> = None;
    let path = record_path(ctx, transcript.get("path"));
    if path.as_ref().map(|p| !p.is_file()).unwrap_or(true) {
        let raw = transcript.get("path").cloned().unwrap_or(Json::Null);
        problems.push(format!(
            "transcript:bytes-unavailable:{}",
            eu::py_repr_value(&raw)
        ));
    } else {
        let path = path.unwrap();
        match fs::read(&path) {
            Ok(mut raw) => {
                let encoding = transcript
                    .get("encoding")
                    .map(eu::json_or_empty_str)
                    .unwrap_or_default();
                let mut failed = false;
                if encoding == "gzip" {
                    match eu::gzip_decompress(&raw) {
                        Ok(decoded) => raw = decoded,
                        Err(error) => {
                            problems.push(format!("transcript:unreadable:{error}"));
                            failed = true;
                        }
                    }
                }
                if !failed {
                    transcript_len = Some(raw.len() as i64);
                    transcript_text = Some(String::from_utf8_lossy(&raw).to_string());
                    transcript_sha = Some(crate::tools::sha256::hex(&raw));
                }
            }
            Err(error) => {
                problems.push(format!("transcript:unreadable:{error}"));
            }
        }
    }
    if let Some(text) = &transcript_text {
        let recorded_bytes = transcript.get("bytes").cloned().unwrap_or(Json::Null);
        if recorded_bytes.as_i64() != transcript_len {
            problems.push(format!(
                "transcript:bytes-mismatch:recorded={}:actual={}",
                eu::py_repr_value(&recorded_bytes),
                transcript_len.unwrap_or(0)
            ));
        }
        let recorded = transcript
            .get("sha256")
            .map(eu::json_or_empty_str)
            .unwrap_or_default()
            .trim()
            .to_ascii_lowercase();
        if Some(recorded.as_str()) != transcript_sha.as_deref() {
            problems.push(format!(
                "transcript:sha256-mismatch:recorded={recorded}:actual={}",
                transcript_sha.as_deref().unwrap_or("")
            ));
        }
        let _ = text;
    }
    components.insert("transcript_sha256".to_string(), transcript_sha.clone());
    let verdict = or_empty_obj(record.get("verdict"));
    let observation = or_empty_obj(record.get("observation"));
    if let Some(text) = &transcript_text {
        let line = adj::parse_verdict_line(text);
        if line.is_none() {
            problems.push("transcript:no-verdict-line".to_string());
        } else {
            let line = line.unwrap();
            let checks: Vec<(&str, Option<Json>, Option<Json>)> = vec![
                (
                    "status",
                    line.get("status").cloned(),
                    verdict.get("status").cloned(),
                ),
                (
                    "theorem",
                    line.get("theorem").cloned(),
                    Some(Json::Str(task.rsplit('.').next().unwrap_or("").to_string())),
                ),
            ];
            for (name, got, want) in checks {
                if !optional_json_eq(got.as_ref(), want.as_ref()) {
                    problems.push(format!(
                        "transcript:verdict-{name}-mismatch:line={}:recorded={}",
                        optional_json_repr(got.as_ref()),
                        optional_json_repr(want.as_ref())
                    ));
                }
            }
            let string_checks: Vec<(&str, String, Option<String>)> = vec![
                (
                    "conclusion_sha256",
                    line.get("conclusion_sha256")
                        .map(eu::json_or_empty_str)
                        .unwrap_or_default()
                        .to_ascii_lowercase(),
                    components_get(&components, "statement").cloned(),
                ),
                (
                    "object_sha256",
                    line.get("object_sha256")
                        .map(eu::json_or_empty_str)
                        .unwrap_or_default()
                        .to_ascii_lowercase(),
                    components_get(&components, "artifact").cloned(),
                ),
                (
                    "hyp",
                    line.get("hyp")
                        .map(eu::json_or_empty_str)
                        .unwrap_or_default(),
                    Some(
                        verdict
                            .get("nhyps")
                            .map(eu::py_str)
                            .unwrap_or_else(|| "None".into()),
                    ),
                ),
                (
                    "frees",
                    line.get("frees")
                        .map(eu::json_or_empty_str)
                        .unwrap_or_default(),
                    Some(
                        verdict
                            .get("nfrees")
                            .map(eu::py_str)
                            .unwrap_or_else(|| "None".into()),
                    ),
                ),
                (
                    "axiom_mask",
                    line.get("axiom_mask")
                        .map(eu::json_or_empty_str)
                        .unwrap_or_default(),
                    Some("1,2,3".to_string()),
                ),
            ];
            for (name, got, want) in string_checks {
                if Some(got.as_str()) != want.as_deref() {
                    problems.push(format!(
                        "transcript:verdict-{name}-mismatch:line={}:recorded={}",
                        crate::tools::gov_util::py_repr(&got),
                        want.as_deref()
                            .map(crate::tools::gov_util::py_repr)
                            .unwrap_or_else(|| "None".into())
                    ));
                }
            }
        }
    }
    if verdict.get_str("status") != Some("checked") {
        let value = verdict.get("status").cloned().unwrap_or(Json::Null);
        problems.push(format!("verdict:not-checked:{}", eu::py_repr_value(&value)));
    }
    let adj_zero = |name: &str| -> bool {
        match verdict.get(name) {
            Some(Json::Int(n)) => *n == 0,
            Some(Json::UInt(n)) => *n == 0,
            Some(Json::Num(n)) => *n == 0.0,
            Some(Json::Bool(b)) => !*b,
            _ => false,
        }
    };
    if !adj_zero("adjudicator_exit") || !adj_zero("kernel_exit") {
        let adjudicator = verdict
            .get("adjudicator_exit")
            .cloned()
            .unwrap_or(Json::Null);
        let kernel = verdict.get("kernel_exit").cloned().unwrap_or(Json::Null);
        problems.push(format!(
            "verdict:nonzero-exit:adjudicator={}:kernel={}",
            eu::py_repr_value(&adjudicator),
            eu::py_repr_value(&kernel)
        ));
    }
    let verdict_mask_ok = match verdict.get("axiom_mask_ids") {
        Some(Json::Arr(items)) => {
            items.len() == 3
                && items
                    .iter()
                    .zip(metrics::FOUNDATIONAL_MASK.iter())
                    .all(|(item, want)| item.as_i64() == Some(*want))
        }
        _ => false,
    };
    if !verdict_mask_ok {
        let value = verdict.get("axiom_mask_ids").cloned().unwrap_or(Json::Null);
        problems.push(format!("verdict:axiom-mask:{}", eu::py_repr_value(&value)));
    }
    let zero_field = |name: &str| -> bool {
        match verdict.get(name) {
            Some(Json::Int(n)) => *n == 0,
            Some(Json::UInt(n)) => *n == 0,
            Some(Json::Num(n)) => *n == 0.0,
            Some(Json::Bool(b)) => !*b,
            _ => false,
        }
    };
    if !zero_field("nhyps") || !zero_field("nfrees") {
        let hyp = verdict.get("nhyps").cloned().unwrap_or(Json::Null);
        let frees = verdict.get("nfrees").cloned().unwrap_or(Json::Null);
        problems.push(format!(
            "verdict:counts:hyp={}:frees={}",
            eu::py_repr_value(&hyp),
            eu::py_repr_value(&frees)
        ));
    }
    let adjudication_value = record.get("adjudication");
    let adjudication = or_empty_obj(adjudication_value);
    let mut adjudication_text: Option<String> = None;
    let adjudication_is_obj_nonempty = adjudication
        .as_obj()
        .map(|map| !map.is_empty())
        .unwrap_or(false);
    if !adjudication_is_obj_nonempty {
        problems.push("adjudication:not-recorded".to_string());
    } else {
        let adjudication_path = record_path(ctx, adjudication.get("path"));
        if adjudication_path
            .as_ref()
            .map(|p| !p.is_file())
            .unwrap_or(true)
        {
            let raw = adjudication.get("path").cloned().unwrap_or(Json::Null);
            problems.push(format!(
                "adjudication:bytes-unavailable:{}",
                eu::py_repr_value(&raw)
            ));
        } else {
            let path = adjudication_path.unwrap();
            match fs::read(&path) {
                Ok(mut raw) => {
                    let encoding = adjudication
                        .get("encoding")
                        .map(eu::json_or_empty_str)
                        .unwrap_or_default();
                    let mut failed = false;
                    if encoding == "gzip" {
                        match eu::gzip_decompress(&raw) {
                            Ok(decoded) => raw = decoded,
                            Err(error) => {
                                problems.push(format!("adjudication:unreadable:{error}"));
                                failed = true;
                            }
                        }
                    }
                    if !failed {
                        let actual_len = raw.len() as i64;
                        let actual_sha = crate::tools::sha256::hex(&raw);
                        adjudication_text = Some(String::from_utf8_lossy(&raw).to_string());
                        let recorded_bytes =
                            adjudication.get("bytes").cloned().unwrap_or(Json::Null);
                        if recorded_bytes.as_i64() != Some(actual_len) {
                            problems.push(format!(
                                "adjudication:bytes-mismatch:recorded={}:actual={actual_len}",
                                eu::py_repr_value(&recorded_bytes)
                            ));
                        }
                        let recorded = adjudication
                            .get("sha256")
                            .map(eu::json_or_empty_str)
                            .unwrap_or_default()
                            .trim()
                            .to_ascii_lowercase();
                        if recorded != actual_sha {
                            problems.push(format!(
                                "adjudication:sha256-mismatch:recorded={recorded}:actual={actual_sha}"
                            ));
                        }
                    }
                }
                Err(error) => {
                    problems.push(format!("adjudication:unreadable:{error}"));
                }
            }
        }
    }
    if let Some(text) = &adjudication_text {
        let parsed = adj::parse_adjudication_event(text);
        let cert_component = components_get(&components, "certificate").cloned();
        let recorded_answer = adjudication
            .get("answer_sha256")
            .map(eu::json_or_empty_str)
            .unwrap_or_default()
            .trim()
            .to_ascii_lowercase();
        if !eu::is_hex64(Some(&recorded_answer)) {
            problems.push(format!(
                "adjudication:answer-digest-unrecorded:{}",
                crate::tools::gov_util::py_repr(&recorded_answer)
            ));
        } else if let Some(cert) = &cert_component {
            if recorded_answer != *cert {
                problems.push(format!(
                    "adjudication:answer-digest-disagrees-with-certificate:recorded={recorded_answer}:certificate={cert}"
                ));
            }
        }
        if let Some(parsed) = parsed {
            let mask: String = parsed
                .get("axiom_mask")
                .map(eu::json_or_empty_str)
                .unwrap_or_default()
                .chars()
                .filter(|c| !c.is_whitespace())
                .collect();
            let string_checks: Vec<(&str, String, Option<String>)> = vec![
                (
                    "answer_sha256",
                    parse_value_str(&parsed, "answer_sha256").to_ascii_lowercase(),
                    cert_component.clone(),
                ),
                (
                    "answer_fed_sha256",
                    parse_value_str(&parsed, "manifest_answer_fed_sha256").to_ascii_lowercase(),
                    cert_component.clone(),
                ),
                (
                    "conclusion_sha256",
                    parse_value_str(&parsed, "conclusion_sha256").to_ascii_lowercase(),
                    components_get(&components, "statement").cloned(),
                ),
                (
                    "object_sha256",
                    parse_value_str(&parsed, "object_sha256").to_ascii_lowercase(),
                    components_get(&components, "artifact").cloned(),
                ),
                (
                    "expected_statement_sha256",
                    parse_value_str(&parsed, "manifest_expected_statement_sha256")
                        .to_ascii_lowercase(),
                    components_get(&components, "statement").cloned(),
                ),
                (
                    "expected_object_sha256",
                    parse_value_str(&parsed, "manifest_expected_object_sha256")
                        .to_ascii_lowercase(),
                    components_get(&components, "artifact").cloned(),
                ),
                (
                    "statement_file_sha256",
                    parse_value_str(&parsed, "manifest_statement_sha256").to_ascii_lowercase(),
                    Some(
                        statement
                            .get("file_sha256")
                            .map(eu::json_or_empty_str)
                            .unwrap_or_default()
                            .trim()
                            .to_ascii_lowercase(),
                    ),
                ),
                (
                    "adjudicator_sha256",
                    parse_value_str(&parsed, "manifest_adjudicator_sha256").to_ascii_lowercase(),
                    Some(adj::record_adjudicator_sha(record)),
                ),
            ];
            for (name, got, want) in string_checks {
                if Some(got.as_str()) != want.as_deref() {
                    problems.push(format!(
                        "adjudication:{name}-mismatch:event={}:record={}",
                        crate::tools::gov_util::py_repr(&got),
                        want.as_deref()
                            .map(crate::tools::gov_util::py_repr)
                            .unwrap_or_else(|| "None".into())
                    ));
                }
            }
            for name in ["task", "source"] {
                let got = parsed
                    .get("manifest_task")
                    .map(|_| parse_value_str(&parsed, format!("manifest_{name}").as_str()));
                let got_value = if name == "task" {
                    parsed.get("manifest_task").cloned()
                } else {
                    parsed.get("source").cloned()
                };
                let want = Json::Str(task.clone());
                if !optional_json_eq(got_value.as_ref(), Some(&want)) {
                    problems.push(format!(
                        "adjudication:{name}-mismatch:event={}:record={}",
                        optional_json_repr(got_value.as_ref()),
                        crate::tools::gov_util::py_repr(&task)
                    ));
                }
                let _ = got;
            }
            let hyp = parsed.get("hyp").cloned().unwrap_or(Json::Null);
            let frees = parsed.get("frees").cloned().unwrap_or(Json::Null);
            let hyp_str = hyp.as_str().map(|s| s.to_string());
            let frees_str = frees.as_str().map(|s| s.to_string());
            if hyp_str.as_deref() != Some("0") || frees_str.as_deref() != Some("0") {
                problems.push(format!(
                    "adjudication:not-closed:hyp={}:frees={}",
                    eu::py_repr_value(&hyp),
                    eu::py_repr_value(&frees)
                ));
            }
            if mask != "1,2,3" {
                problems.push(format!(
                    "adjudication:axiom-mask:{}",
                    crate::tools::gov_util::py_repr(&mask)
                ));
            }
            let kernel_exit = parsed.get("kernel_exit").cloned().unwrap_or(Json::Null);
            let adjudicator_exit = parsed
                .get("adjudicator_exit")
                .cloned()
                .unwrap_or(Json::Null);
            let zero_json = |value: &Json| match value {
                Json::Int(n) => *n == 0,
                Json::UInt(n) => *n == 0,
                Json::Num(n) => *n == 0.0,
                Json::Bool(b) => !*b,
                _ => false,
            };
            if !zero_json(&kernel_exit) || !zero_json(&adjudicator_exit) {
                problems.push(format!(
                    "adjudication:nonzero-exit:kernel={}:adjudicator={}",
                    eu::py_repr_value(&kernel_exit),
                    eu::py_repr_value(&adjudicator_exit)
                ));
            }
            let recorded_kernel = adjudication
                .get("kernel_path")
                .cloned()
                .unwrap_or(Json::Null);
            if eu::py_truthy(Some(&recorded_kernel)) {
                let event_kernel = parsed.get("manifest_kernel").cloned().unwrap_or(Json::Null);
                if event_kernel != recorded_kernel {
                    problems.push(format!(
                        "adjudication:kernel-path-mismatch:event={}:record={}",
                        eu::py_repr_value(&event_kernel),
                        eu::py_repr_value(&recorded_kernel)
                    ));
                }
            }
        } else {
            problems.push("adjudication:no-checked-verdict-line".to_string());
        }
    }
    let verdict_sha = current_evidence::verdict_identity(&verdict);
    let recorded_verdict = verdict
        .get("sha256")
        .map(eu::json_or_empty_str)
        .unwrap_or_default()
        .trim()
        .to_ascii_lowercase();
    match &verdict_sha {
        Some(sha) if eu::is_hex64(Some(sha)) => {
            if recorded_verdict != *sha {
                problems.push(format!(
                    "verdict:digest-mismatch:recorded={recorded_verdict}:recomputed={sha}"
                ));
            }
        }
        _ => problems.push("verdict:digest-unavailable".to_string()),
    }
    components.insert("verdict".to_string(), verdict_sha);
    let observation_sha = current_evidence::observation_identity(&observation);
    let recorded_observation = observation
        .get("sha256")
        .map(eu::json_or_empty_str)
        .unwrap_or_default()
        .trim()
        .to_ascii_lowercase();
    match &observation_sha {
        Some(sha) if eu::is_hex64(Some(sha)) => {
            if recorded_observation != *sha {
                problems.push(format!(
                    "observation:digest-mismatch:recorded={recorded_observation}:recomputed={sha}"
                ));
            }
        }
        _ => problems.push("observation:digest-unavailable".to_string()),
    }
    components.insert("observation_sha256".to_string(), observation_sha);
    let mut components_json = components_to_json(&components);
    let (proof_key, proof_reason) = metrics::compute_evidence_key(&components_json, None);
    let proof_hex = eu::is_hex64(Some(&proof_key));
    components.insert(
        "proof_key".to_string(),
        if proof_hex {
            Some(proof_key.clone())
        } else {
            None
        },
    );
    components_json = components_to_json(&components);
    let (construction_key, construction_reason) =
        metrics::compute_construction_key(&components_json, None);
    let construction_hex = eu::is_hex64(Some(&construction_key));
    components.insert(
        "construction_key".to_string(),
        if construction_hex {
            Some(construction_key.clone())
        } else {
            None
        },
    );
    components_json = components_to_json(&components);
    let (observation_key, observation_reason) =
        metrics::compute_observation_key(&components_json, None);
    let keys = or_empty_obj(record.get("keys"));
    let recorded_proof = keys
        .get("K_proof")
        .map(eu::json_or_empty_str)
        .unwrap_or_default()
        .trim()
        .to_ascii_lowercase();
    let recorded_construction_key = keys
        .get("K_construction")
        .map(eu::json_or_empty_str)
        .unwrap_or_default()
        .trim()
        .to_ascii_lowercase();
    let recorded_observation_key = keys
        .get("K_observation")
        .map(eu::json_or_empty_str)
        .unwrap_or_default()
        .trim()
        .to_ascii_lowercase();
    if !proof_hex {
        problems.push(format!("K_proof:unavailable:{proof_reason}"));
    } else if check_recorded_keys && recorded_proof != proof_key {
        problems.push(format!(
            "K_proof:mismatch:recorded={recorded_proof}:recomputed={proof_key}"
        ));
    }
    if !construction_hex {
        problems.push(format!("K_construction:unavailable:{construction_reason}"));
    } else if check_recorded_keys && recorded_construction_key != construction_key {
        problems.push(format!(
            "K_construction:mismatch:recorded={recorded_construction_key}:recomputed={construction_key}"
        ));
    }
    let observation_hex = eu::is_hex64(Some(&observation_key));
    if !observation_hex {
        problems.push(format!("K_observation:unavailable:{observation_reason}"));
    } else if check_recorded_keys && recorded_observation_key != observation_key {
        problems.push(format!(
            "K_observation:mismatch:recorded={recorded_observation_key}:recomputed={observation_key}"
        ));
    }
    let engine_live_json = Json::Arr(
        engine_live
            .iter()
            .map(|(name, status, reason)| {
                Json::array([
                    Json::Str(name.clone()),
                    Json::Str(status.clone()),
                    Json::Str(reason.clone()),
                ])
            })
            .collect(),
    );
    let recomputed = Json::object([
        ("task", Json::Str(task)),
        ("components", components_to_json(&components)),
        ("K_proof", Json::Str(proof_key)),
        ("K_construction", Json::Str(construction_key)),
        ("K_observation", Json::Str(observation_key)),
        ("proof_reason", Json::Str(proof_reason)),
        ("construction_reason", Json::Str(construction_reason)),
        ("observation_reason", Json::Str(observation_reason)),
        ("engine_live_bytes", engine_live_json),
        ("engine_freeze_match", engine_freeze_match),
    ]);
    RecomputeResult {
        problems,
        recomputed,
    }
}

pub fn current_artifact_supersession(
    record: &Json,
    task: &str,
    components: &Json,
    emission: &BTreeMap<String, BTreeMap<String, String>>,
    audit: Option<&Json>,
) -> bool {
    if !matches!(record, Json::Obj(_)) {
        return false;
    }
    if record.get_str("certificate_origin") != Some("current-emission") {
        return false;
    }
    if let Some(value) = components.get("certificate").and_then(Json::as_str) {
        if eu::is_hex64(Some(value)) {
            return false;
        }
    }
    let Some(census) = emission.get(task) else {
        return false;
    };
    if census.get("matches").map(|s| s.trim()) != Some("no") {
        return false;
    }
    let census_emitted = census
        .get("emitted_sha256")
        .map(|s| s.trim().to_ascii_lowercase())
        .unwrap_or_default();
    let census_audit = census
        .get("audit_sha256")
        .map(|s| s.trim().to_ascii_lowercase())
        .unwrap_or_default();
    if !eu::is_hex64(Some(&census_emitted)) || !eu::is_hex64(Some(&census_audit)) {
        return false;
    }
    if census_emitted == census_audit {
        return false;
    }
    let audited = audit
        .and_then(|a| a.get("answer_sha256"))
        .map(eu::json_or_empty_str)
        .unwrap_or_default()
        .trim()
        .to_ascii_lowercase();
    if eu::is_hex64(Some(&audited)) && census_audit != audited {
        return false;
    }
    let certificate = or_empty_obj(record.get("certificate"));
    let bound_certificate = certificate
        .get("sha256")
        .map(eu::json_or_empty_str)
        .unwrap_or_default()
        .trim()
        .to_ascii_lowercase();
    if bound_certificate != census_emitted {
        return false;
    }
    let audit_answer = certificate
        .get("audit_answer_sha256")
        .map(eu::json_or_empty_str)
        .unwrap_or_default()
        .trim()
        .to_ascii_lowercase();
    if audit_answer != census_audit {
        return false;
    }
    let supersedes = or_empty_obj(record.get("certificate_supersedes"));
    let supersedes_current = supersedes
        .get("current_emission_sha256")
        .map(eu::json_or_empty_str)
        .unwrap_or_default()
        .trim()
        .to_ascii_lowercase();
    if supersedes_current != census_emitted {
        return false;
    }
    let supersedes_historical = supersedes
        .get("historical_audit_answer_sha256")
        .map(eu::json_or_empty_str)
        .unwrap_or_default()
        .trim()
        .to_ascii_lowercase();
    if supersedes_historical != census_audit {
        return false;
    }
    true
}

pub fn load_bound_observations(
    ctx: &eu::EvidenceContext,
    directory: Option<&str>,
) -> (BTreeMap<String, Json>, Vec<(String, String)>) {
    let mut by_task = BTreeMap::new();
    let mut unavailable = Vec::new();
    let Some(directory) = directory else {
        return (by_task, unavailable);
    };
    if directory.is_empty() {
        return (by_task, unavailable);
    }
    let dir = Path::new(directory);
    if !dir.is_dir() {
        unavailable.push((
            directory.to_string(),
            "bound-observations-directory-missing".to_string(),
        ));
        return (by_task, unavailable);
    }
    let mut names: Vec<String> = fs::read_dir(dir)
        .ok()
        .map(|entries| {
            entries
                .filter_map(|e| e.ok())
                .filter_map(|e| e.file_name().to_str().map(|s| s.to_string()))
                .collect()
        })
        .unwrap_or_default();
    names.sort();
    for name in names {
        let path = dir.join(&name).join("observation.json");
        if !path.is_file() {
            continue;
        }
        let record = match fs::read(&path)
            .ok()
            .and_then(|bytes| json::parse_exact(&bytes).ok())
        {
            Some(record) => record,
            None => {
                unavailable.push((name, "unreadable:invalid json".to_string()));
                continue;
            }
        };
        let result = recompute_bound_observation(ctx, &record, true, None);
        let task = if matches!(record, Json::Obj(_)) {
            record
                .get("task")
                .and_then(Json::as_str)
                .map(|s| s.to_string())
        } else {
            None
        };
        if !result.problems.is_empty() {
            unavailable.push((task.unwrap_or(name), result.problems[0].clone()));
            continue;
        }
        let mut recomputed = result.recomputed;
        eu::json_obj_mut_set(&mut recomputed, "record", record.clone());
        eu::json_obj_mut_set(
            &mut recomputed,
            "path",
            Json::Str(eu::repo_relative(&ctx.root, &path)),
        );
        eu::json_obj_mut_set(
            &mut recomputed,
            "sha256",
            Json::Str(eu::file_sha256(&path).unwrap_or_default()),
        );
        by_task.insert(task.unwrap_or_default(), recomputed);
    }
    (by_task, unavailable)
}

pub fn check_bound_observation_lines(ctx: &eu::EvidenceContext, path: &str) -> (i32, Vec<String>) {
    let mut lines: Vec<String> = Vec::new();
    let path_obj = Path::new(path);
    let record = match fs::read(path_obj)
        .ok()
        .and_then(|bytes| json::parse_exact(&bytes).ok())
    {
        Some(record) => record,
        None => {
            lines.push("refused 1".to_string());
            lines.push(format!("  refuse {path}: unreadable: invalid json"));
            return (2, lines);
        }
    };
    let result = recompute_bound_observation(ctx, &record, true, None);
    let task = if matches!(record, Json::Obj(_)) {
        record
            .get("task")
            .map(eu::py_str)
            .unwrap_or_else(|| "?".into())
    } else {
        "?".to_string()
    };
    lines.push(format!("bound_observation {task}"));
    if !result.problems.is_empty() {
        lines.push("refused 1".to_string());
        for problem in &result.problems {
            lines.push(format!("  refuse {task}: {problem}"));
        }
        return (1, lines);
    }
    lines.push(format!(
        "  K_proof {}",
        result.recomputed.get_str("K_proof").unwrap_or("unknown")
    ));
    lines.push(format!(
        "  K_construction {}",
        result
            .recomputed
            .get_str("K_construction")
            .unwrap_or("unknown")
    ));
    lines.push(format!(
        "  K_observation {}",
        result
            .recomputed
            .get_str("K_observation")
            .unwrap_or("unknown")
    ));
    if let Some(live) = result
        .recomputed
        .get("engine_live_bytes")
        .and_then(Json::as_array)
    {
        if !live.is_empty() {
            let items: Vec<String> = live
                .iter()
                .filter_map(Json::as_array)
                .filter(|items| items.len() >= 2)
                .map(|items| {
                    format!(
                        "{}={}",
                        items[0].as_str().unwrap_or(""),
                        items[1].as_str().unwrap_or("")
                    )
                })
                .collect();
            lines.push(format!("  engine_live_bytes {}", items.join(",")));
        }
    }
    if let Some(freeze) = result.recomputed.get("engine_freeze_match") {
        if matches!(freeze, Json::Obj(_)) && !freeze.as_obj().map(|m| m.is_empty()).unwrap_or(true)
        {
            let value = freeze.get_str("value").unwrap_or("unknown");
            let recorded = freeze
                .get("recorded_cargo_lock_sha256")
                .and_then(Json::as_str)
                .filter(|s| !s.is_empty())
                .unwrap_or("unavailable");
            let current = freeze
                .get("current_cargo_lock_sha256")
                .and_then(Json::as_str)
                .filter(|s| !s.is_empty())
                .unwrap_or("unavailable");
            lines.push(format!(
                "  engine_freeze_match {value} cargo_lock={recorded}/{current}"
            ));
        }
    }
    lines.push("admitted 1".to_string());
    (0, lines)
}

pub fn check_bound_observation(ctx: &eu::EvidenceContext, path: &str) -> i32 {
    let (rc, lines) = check_bound_observation_lines(ctx, path);
    for line in lines {
        println!("{line}");
    }
    rc
}

pub fn check_bound_observations_strict(ctx: &eu::EvidenceContext, path: &str) -> i32 {
    let path_obj = Path::new(path);
    let mut refusal_only: Vec<(String, String)> = Vec::new();
    let entries: Vec<(String, std::path::PathBuf)>;
    if path_obj.is_dir() {
        let mut found = Vec::new();
        let mut names: Vec<String> = fs::read_dir(path_obj)
            .ok()
            .map(|entries| {
                entries
                    .filter_map(|e| e.ok())
                    .filter_map(|e| e.file_name().to_str().map(|s| s.to_string()))
                    .collect()
            })
            .unwrap_or_default();
        names.sort();
        for name in names {
            let task_dir = path_obj.join(&name);
            let candidate = task_dir.join("observation.json");
            if candidate.is_file() {
                found.push((name, candidate));
            } else if task_dir.join("refusal.json").is_file() {
                let refusal = fs::read(task_dir.join("refusal.json"))
                    .ok()
                    .and_then(|bytes| json::parse_exact(&bytes).ok());
                let reason = refusal
                    .as_ref()
                    .and_then(|r| r.get("reason"))
                    .map(eu::json_or_empty_str)
                    .unwrap_or_default();
                let label = refusal
                    .as_ref()
                    .and_then(|r| r.get("task"))
                    .map(eu::py_str)
                    .filter(|s| !s.is_empty())
                    .unwrap_or_else(|| name.clone());
                refusal_only.push((label, reason));
            }
        }
        if found.is_empty() && refusal_only.is_empty() {
            println!("admission_mode strict (every mandatory component present, recomputed, bytes verified)");
            println!("observations 0");
            println!("admitted 0");
            println!("refused 1");
            println!("  refuse (table): empty-table");
            return 1;
        }
        entries = found;
    } else {
        let label = path_obj
            .parent()
            .and_then(|p| p.file_name())
            .and_then(|s| s.to_str())
            .filter(|s| !s.is_empty())
            .unwrap_or(path)
            .to_string();
        entries = vec![(label, path_obj.to_path_buf())];
    }
    let mut admitted: Vec<String> = Vec::new();
    let mut refusals: Vec<(String, String)> = Vec::new();
    let mut engine_live_no = 0i64;
    let mut engine_live_unknown = 0i64;
    let mut engine_freeze_yes = 0i64;
    let mut engine_freeze_no = 0i64;
    let mut engine_freeze_unknown = 0i64;
    for (label, record_path) in &entries {
        let record = match fs::read(record_path)
            .ok()
            .and_then(|bytes| json::parse_exact(&bytes).ok())
        {
            Some(record) => record,
            None => {
                refusals.push((label.clone(), "unreadable:invalid json".to_string()));
                continue;
            }
        };
        let task = if matches!(record, Json::Obj(_)) {
            record
                .get("task")
                .map(eu::py_str)
                .unwrap_or_else(|| label.clone())
        } else {
            label.clone()
        };
        let result = recompute_bound_observation(ctx, &record, true, None);
        if let Some(live) = result
            .recomputed
            .get("engine_live_bytes")
            .and_then(Json::as_array)
        {
            for item in live {
                if let Some(items) = item.as_array() {
                    match items.get(1).and_then(Json::as_str) {
                        Some("no") => engine_live_no += 1,
                        Some("unknown") => engine_live_unknown += 1,
                        _ => {}
                    }
                }
            }
        }
        let freeze_value = result
            .recomputed
            .get("engine_freeze_match")
            .and_then(|f| f.get_str("value"));
        match freeze_value {
            Some("yes") => engine_freeze_yes += 1,
            Some("no") => engine_freeze_no += 1,
            _ => engine_freeze_unknown += 1,
        }
        if !result.problems.is_empty() {
            refusals.push((
                task,
                result.problems[..result.problems.len().min(3)].join("; "),
            ));
        } else {
            admitted.push(task);
        }
    }
    let total = entries.len() + refusal_only.len();
    let refused = refusals.len() + refusal_only.len();
    let benchmark = benchmark_tasks(ctx);
    let benchmark_admitted = admitted.iter().filter(|t| benchmark.contains(*t)).count();
    let extra_admitted = admitted.len() - benchmark_admitted;
    let benchmark_refused = refusals
        .iter()
        .filter(|(task, _)| benchmark.contains(task))
        .count()
        + refusal_only
            .iter()
            .filter(|(task, _)| benchmark.contains(task))
            .count();
    let extra_refused = refused - benchmark_refused;
    println!(
        "admission_mode strict (every mandatory component present, recomputed, bytes verified)"
    );
    println!("observations {total}");
    println!("admitted {}", admitted.len());
    for task in &admitted {
        println!("  admit {task}");
    }
    println!("refused {refused}");
    for (task, reason) in &refusals {
        println!("  refuse {task}: {reason}");
    }
    for (task, reason) in &refusal_only {
        let display = if reason.is_empty() {
            "-"
        } else {
            reason.as_str()
        };
        println!("  refuse {task}: recorded-refusal:{display}");
    }
    println!(
        "denominator {} admitted, {refused} refused, of {total} (benchmark {}/{}, extra {}/{})",
        admitted.len(),
        benchmark_admitted,
        benchmark_admitted + benchmark_refused,
        extra_admitted,
        extra_admitted + extra_refused
    );
    println!(
        "engine_live_bytes mismatch={engine_live_no} unknown={engine_live_unknown} (construction pin retained; not a K_proof input)"
    );
    println!(
        "engine_freeze_match yes={engine_freeze_yes} no={engine_freeze_no} unknown={engine_freeze_unknown} (current freshness; historical validity unaffected)"
    );
    if !refusals.is_empty() {
        1
    } else {
        0
    }
}

pub fn recompute_records(ctx: &eu::EvidenceContext, directory: &str) -> i32 {
    let dir = Path::new(directory);
    if !dir.is_dir() {
        println!("refusing: not a directory: {directory}");
        return 2;
    }
    let mut total = 0usize;
    let mut updated = 0usize;
    let mut rebound = 0usize;
    let mut failed: Vec<(String, String)> = Vec::new();
    let mut names: Vec<String> = fs::read_dir(dir)
        .ok()
        .map(|entries| {
            entries
                .filter_map(|e| e.ok())
                .filter_map(|e| e.file_name().to_str().map(|s| s.to_string()))
                .collect()
        })
        .unwrap_or_default();
    names.sort();
    for name in names {
        let record_path = dir.join(&name).join("observation.json");
        if !record_path.is_file() {
            continue;
        }
        total += 1;
        let mut record = match fs::read(&record_path)
            .ok()
            .and_then(|bytes| json::parse_exact(&bytes).ok())
        {
            Some(record) => record,
            None => {
                failed.push((name.clone(), "unreadable:invalid json".to_string()));
                continue;
            }
        };
        let (adjudication, adjudication_problems) =
            adj::build_adjudication_for_record(&ctx.root, &record);
        if !adjudication_problems.is_empty() {
            let task = if matches!(record, Json::Obj(_)) {
                record
                    .get("task")
                    .map(eu::py_str)
                    .unwrap_or_else(|| name.clone())
            } else {
                name.clone()
            };
            failed.push((
                task,
                adjudication_problems[..adjudication_problems.len().min(3)].join("; "),
            ));
            continue;
        }
        let had_adjudication = record
            .get("adjudication")
            .map(|value| eu::py_truthy(Some(value)))
            .unwrap_or(false);
        eu::json_obj_mut_set(
            &mut record,
            "adjudication",
            adjudication.unwrap_or(Json::Null),
        );
        let result = recompute_bound_observation(ctx, &record, false, None);
        if !result.problems.is_empty() {
            let task = record
                .get("task")
                .map(eu::py_str)
                .unwrap_or_else(|| name.clone());
            failed.push((
                task,
                result.problems[..result.problems.len().min(3)].join("; "),
            ));
            continue;
        }
        let mut keys = record
            .get("keys")
            .filter(|v| matches!(v, Json::Obj(_)))
            .cloned()
            .unwrap_or_else(|| Json::object(Vec::<(String, Json)>::new()));
        eu::json_obj_mut_set(
            &mut keys,
            "K_proof",
            Json::Str(
                result
                    .recomputed
                    .get_str("K_proof")
                    .unwrap_or("unknown")
                    .to_string(),
            ),
        );
        eu::json_obj_mut_set(
            &mut keys,
            "K_construction",
            Json::Str(
                result
                    .recomputed
                    .get_str("K_construction")
                    .unwrap_or("unknown")
                    .to_string(),
            ),
        );
        eu::json_obj_mut_set(
            &mut keys,
            "K_observation",
            Json::Str(
                result
                    .recomputed
                    .get_str("K_observation")
                    .unwrap_or("unknown")
                    .to_string(),
            ),
        );
        eu::json_obj_mut_set(&mut record, "keys", keys);
        let mut payload = crate::tools::gov_util::encode_pretty_sorted(&record, 1, true);
        payload.push('\n');
        if fs::write(&record_path, payload).is_err() {
            failed.push((name.clone(), "write-failed".to_string()));
            continue;
        }
        updated += 1;
        if !had_adjudication {
            rebound += 1;
        }
    }
    println!("records {total}");
    println!("recomputed {updated}");
    println!("adjudication_bound {rebound}");
    println!("failed {}", failed.len());
    for (task, reason) in &failed {
        println!("  failed {task}: {reason}");
    }
    if failed.is_empty() {
        0
    } else {
        1
    }
}

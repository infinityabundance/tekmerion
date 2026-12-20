//! Native port of the subset of `tools/current_evidence.py` used by the
//! evidence-dimension/admission tools (T11.131.2b).
//! **Not on the verdict path; no Python runtime dependency.**
//!
//! Covers separate freeze identities, frozen-descriptor validation and
//! authenticity, per-row structured observation/verdict/transcript identities,
//! audit identity matchers and the extension-row resolver.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

use crate::tools::csv;
use crate::tools::evidence_util as eu;
use crate::tools::gov_util;
use crate::tools::json::{self, Json};

pub const ENGINE_IDENTITY_FIELDS: &[&str] =
    &["engine_binaries", "cargo_lock", "dependency_closure"];
pub const KERNEL_IDENTITY_FIELDS: &[&str] = &["hol", "kernel_library"];
pub const FROZEN_RECORD_FIELDS: &[&str] = &["path", "bytes", "sha256", "present"];
pub const ENGINE_ROW_FIELDS: &[&str] = &[
    "engine_sha256",
    "engine_identity_sha256",
    "adjudication_engine_sha256",
];
pub const KERNEL_ROW_FIELDS: &[&str] = &[
    "kernel_environment_sha256",
    "kernel_identity_sha256",
    "adjudication_kernel_sha256",
    "kernel_patch_sha256",
];
pub const OBSERVATION_CORE_FIELDS: &[&str] = &[
    "task",
    "status",
    "answer_sha256",
    "axiom_mask_ids",
    "nhyps",
    "nfrees",
];
pub const OBSERVATION_OPTIONAL_FIELDS: &[&str] = &["arch", "identity"];
pub const TRANSCRIPT_ROW_FIELDS: &[&str] = &[
    "transcript_sha256",
    "capture_transcript_sha256",
    "replay_transcript_sha256",
    "execution_transcript_sha256",
];
pub const TRANSCRIPT_PATH_FIELDS: &[&str] = &["transcript_path", "capture_transcript_path"];

pub fn is_sha256(value: Option<&Json>) -> bool {
    match value {
        Some(Json::Str(text)) => {
            text.len() == 64
                && text
                    .bytes()
                    .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
        }
        _ => false,
    }
}

pub fn canonical_json_sha256(value: &Json) -> String {
    eu::text_sha256(&json::encode_canonical(value))
}

pub fn validated(value: Option<&Json>) -> Option<String> {
    let Some(Json::Str(text)) = value else {
        return None;
    };
    let trimmed = text.trim().to_ascii_lowercase();
    if trimmed.len() == 64 && trimmed.bytes().all(|b| b.is_ascii_hexdigit()) {
        Some(trimmed)
    } else {
        None
    }
}

pub fn target_manifest_from_doc(doc: &Json) -> Option<String> {
    if !matches!(doc, Json::Obj(_)) {
        return None;
    }
    validated(doc.get("manifest_sha256"))
}

pub fn engine_identity_from_doc(doc: &Json) -> Option<String> {
    if !matches!(doc, Json::Obj(_)) {
        return None;
    }
    for name in ENGINE_IDENTITY_FIELDS {
        if doc.get(name).is_none() {
            return None;
        }
    }
    let binaries = doc.get("engine_binaries")?;
    let lock = doc.get("cargo_lock")?;
    let closure = doc.get("dependency_closure")?;
    let Json::Arr(items) = binaries else {
        return None;
    };
    if items.is_empty() || !items.iter().all(|entry| matches!(entry, Json::Obj(_))) {
        return None;
    }
    if !matches!(lock, Json::Obj(_)) || !matches!(closure, Json::Arr(_)) {
        return None;
    }
    Some(canonical_json_sha256(&Json::object([
        ("engine_binaries", binaries.clone()),
        ("cargo_lock", lock.clone()),
        ("dependency_closure", closure.clone()),
    ])))
}

pub fn kernel_identity_from_doc(doc: &Json) -> Option<String> {
    if !matches!(doc, Json::Obj(_)) {
        return None;
    }
    let hol = doc.get("hol")?;
    let library = doc.get("kernel_library")?;
    if !matches!(hol, Json::Obj(_)) {
        return None;
    }
    let Json::Arr(library_items) = library else {
        return None;
    };
    if library_items.is_empty() {
        return None;
    }
    let digest = canonical_json_sha256(&Json::object([
        ("hol", hol.clone()),
        ("kernel_library", library.clone()),
    ]));
    if Some(digest.clone()) == target_manifest_from_doc(doc) {
        return None;
    }
    Some(digest)
}

pub fn row_recorded_identity(row: &Json, fields: &[&str]) -> Option<String> {
    if !matches!(row, Json::Obj(_)) {
        return None;
    }
    for field in fields {
        if let Some(value) = validated(row.get(field)) {
            return Some(value);
        }
    }
    None
}

pub fn observation_identity(row: &Json) -> Option<String> {
    if !matches!(row, Json::Obj(_)) {
        return None;
    }
    let task = match row.get("task") {
        Some(Json::Str(text)) if !text.is_empty() => text.clone(),
        _ => return None,
    };
    let status = match row.get("status") {
        Some(Json::Str(text)) if !text.is_empty() => text.clone(),
        _ => return None,
    };
    let answer = validated(row.get("answer_sha256"))?;
    let mask = row.get("axiom_mask_ids")?;
    let Json::Arr(mask_items) = mask else {
        return None;
    };
    if mask_items.is_empty() {
        return None;
    }
    if row.get("nhyps").map_or(true, Json::is_null) || row.get("nfrees").map_or(true, Json::is_null)
    {
        return None;
    }
    let mut observation = BTreeMap::new();
    observation.insert("task".to_string(), Json::Str(task));
    observation.insert("status".to_string(), Json::Str(status));
    observation.insert("answer_sha256".to_string(), Json::Str(answer));
    observation.insert("axiom_mask_ids".to_string(), mask.clone());
    observation.insert(
        "nhyps".to_string(),
        row.get("nhyps").cloned().unwrap_or(Json::Null),
    );
    observation.insert(
        "nfrees".to_string(),
        row.get("nfrees").cloned().unwrap_or(Json::Null),
    );
    for field in OBSERVATION_OPTIONAL_FIELDS {
        if let Some(value) = row.get(field) {
            if !value.is_null() {
                observation.insert((*field).to_string(), value.clone());
            }
        }
    }
    Some(canonical_json_sha256(&Json::Obj(observation)))
}

pub fn transcript_identity(row: &Json, root: Option<&Path>) -> Option<String> {
    if !matches!(row, Json::Obj(_)) {
        return None;
    }
    for field in TRANSCRIPT_ROW_FIELDS {
        if let Some(digest) = validated(row.get(field)) {
            return Some(digest);
        }
    }
    if let Some(root) = root {
        for field in TRANSCRIPT_PATH_FIELDS {
            let Some(raw) = row.get(field).and_then(Json::as_str) else {
                continue;
            };
            if raw.trim().is_empty() {
                continue;
            }
            let path = Path::new(raw);
            let full = if path.is_absolute() {
                path.to_path_buf()
            } else {
                root.join(raw)
            };
            if full.is_file() {
                if let Ok(bytes) = fs::read(&full) {
                    return Some(crate::tools::sha256::hex(&bytes));
                }
            }
        }
    }
    None
}

pub fn verdict_identity(row: &Json) -> Option<String> {
    if !matches!(row, Json::Obj(_)) {
        return None;
    }
    let status = match row.get("status") {
        Some(Json::Str(text)) if !text.is_empty() => text.clone(),
        _ => return None,
    };
    let mask = row.get("axiom_mask_ids")?;
    let Json::Arr(mask_items) = mask else {
        return None;
    };
    if mask_items.is_empty() {
        return None;
    }
    if row.get("nhyps").map_or(true, Json::is_null) || row.get("nfrees").map_or(true, Json::is_null)
    {
        return None;
    }
    Some(canonical_json_sha256(&Json::object([
        ("status", Json::Str(status)),
        ("axiom_mask_ids", mask.clone()),
        ("nhyps", row.get("nhyps").cloned().unwrap_or(Json::Null)),
        ("nfrees", row.get("nfrees").cloned().unwrap_or(Json::Null)),
    ])))
}

fn record_problem(kind: &str, entry: &Json) -> Option<String> {
    if !matches!(entry, Json::Obj(_)) {
        return Some(format!("{kind}:not-an-object"));
    }
    for field in FROZEN_RECORD_FIELDS {
        if entry.get(field).is_none() {
            return Some(format!("{kind}:missing-{field}"));
        }
    }
    let path = entry.get("path");
    match path {
        Some(Json::Str(text)) if !text.trim().is_empty() => {}
        _ => return Some(format!("{kind}:bad-path")),
    }
    let size = entry.get("bytes");
    let valid_size = match size {
        Some(Json::Int(n)) => *n >= 0,
        Some(Json::UInt(_)) => true,
        _ => false,
    };
    if !valid_size {
        return Some(format!("{kind}:bad-bytes"));
    }
    if !is_sha256(entry.get("sha256")) {
        return Some(format!("{kind}:bad-sha256"));
    }
    if entry.get("present").and_then(Json::as_bool) != Some(true) {
        return Some(format!("{kind}:absent"));
    }
    None
}

pub fn validate_frozen_descriptor(
    doc: &Json,
    root: Option<&Path>,
    verify_bytes: bool,
    refuse_mismatch: bool,
) -> Result<(), String> {
    if !matches!(doc, Json::Obj(_)) {
        return Err("frozen descriptor is not an object".to_string());
    }
    let schema = doc.get("schema");
    match schema {
        Some(Json::Str(text)) if !text.trim().is_empty() => {}
        _ => return Err("frozen descriptor has no `schema`".to_string()),
    }
    if !is_sha256(doc.get("manifest_sha256")) {
        return Err(
            "frozen descriptor has no valid target manifest digest (`manifest_sha256`, the SHA-256 of research/sealed/targets.json)".to_string(),
        );
    }
    let engine_items = match doc.get("engine_binaries") {
        Some(Json::Arr(items)) if !items.is_empty() => items,
        _ => {
            return Err("frozen descriptor has no nonempty `engine_binaries`".to_string());
        }
    };
    let kernel_items = match doc.get("kernel_library") {
        Some(Json::Arr(items)) if !items.is_empty() => items,
        _ => return Err("frozen descriptor has no nonempty `kernel_library`".to_string()),
    };
    let Some(hol) = doc.get("hol").filter(|v| matches!(v, Json::Obj(_))) else {
        return Err("frozen descriptor has no `hol` object".to_string());
    };
    let entry_point = hol.get("entry_point").cloned().unwrap_or(Json::Null);
    let library_items = match hol.get("library") {
        Some(Json::Arr(items)) if !items.is_empty() => items,
        _ => return Err("frozen descriptor has no nonempty `hol.library`".to_string()),
    };
    let lock = doc.get("cargo_lock").cloned().unwrap_or(Json::Null);
    let closure_items = match doc.get("dependency_closure") {
        Some(Json::Arr(items)) if !items.is_empty() => items,
        _ => return Err("frozen descriptor has no nonempty `dependency_closure`".to_string()),
    };
    for item in closure_items {
        let valid = matches!(item, Json::Obj(_))
            && item
                .get("name")
                .and_then(Json::as_str)
                .map(|s| !s.is_empty())
                .unwrap_or(false)
            && item
                .get("version")
                .and_then(Json::as_str)
                .map(|s| !s.is_empty())
                .unwrap_or(false);
        if !valid {
            return Err(
                "frozen descriptor `dependency_closure` entry is malformed (expected {name, version})"
                    .to_string(),
            );
        }
    }
    let mut records: Vec<(String, Json)> = Vec::new();
    for item in engine_items {
        records.push(("engine_binaries".to_string(), item.clone()));
    }
    for item in kernel_items {
        records.push(("kernel_library".to_string(), item.clone()));
    }
    records.push(("hol.entry_point".to_string(), entry_point));
    for item in library_items {
        records.push(("hol.library".to_string(), item.clone()));
    }
    records.push(("cargo_lock".to_string(), lock));
    for (kind, item) in records {
        if let Some(problem) = record_problem(&kind, &item) {
            return Err(format!("frozen descriptor {problem}"));
        }
        if verify_bytes {
            if let Some(root) = root {
                let path = item.get("path").and_then(Json::as_str).unwrap_or("");
                let path_obj = Path::new(path);
                let full = if path_obj.is_absolute() {
                    path_obj.to_path_buf()
                } else {
                    root.join(path_obj)
                };
                if !full.is_file() {
                    return Err(format!(
                        "frozen descriptor {kind} artifact is missing: {path}"
                    ));
                }
                let bytes = fs::read(&full).map_err(|error| error.to_string())?;
                let actual = crate::tools::sha256::hex(&bytes);
                let recorded = item
                    .get("sha256")
                    .and_then(Json::as_str)
                    .unwrap_or("")
                    .trim()
                    .to_ascii_lowercase();
                if actual != recorded && refuse_mismatch {
                    return Err(format!(
                        "frozen descriptor {kind} artifact does not match its recorded sha256: {path} recorded={recorded} actual={actual}"
                    ));
                }
            }
        }
    }
    Ok(())
}

pub fn frozen_artifact_results(
    doc: &Json,
    root: &Path,
) -> Vec<(String, Option<String>, String, String)> {
    let mut results = Vec::new();
    let add =
        |results: &mut Vec<(String, Option<String>, String, String)>, kind: &str, item: &Json| {
            let path_as_string = item
                .get("path")
                .and_then(Json::as_str)
                .map(|s| s.to_string());
            if let Some(problem) = record_problem(kind, item) {
                results.push((
                    kind.to_string(),
                    path_as_string,
                    "unknown".to_string(),
                    problem,
                ));
                return;
            }
            let path = item.get("path").and_then(Json::as_str).unwrap_or("");
            let path_obj = Path::new(path);
            let full = if path_obj.is_absolute() {
                path_obj.to_path_buf()
            } else {
                root.join(path_obj)
            };
            if !full.is_file() {
                results.push((
                    kind.to_string(),
                    Some(path.to_string()),
                    "unknown".to_string(),
                    format!("bytes-unavailable:{path}"),
                ));
                return;
            }
            let Ok(bytes) = fs::read(&full) else {
                results.push((
                    kind.to_string(),
                    Some(path.to_string()),
                    "unknown".to_string(),
                    format!("bytes-unavailable:{path}"),
                ));
                return;
            };
            let actual = crate::tools::sha256::hex(&bytes);
            let recorded = item
                .get("sha256")
                .and_then(Json::as_str)
                .unwrap_or("")
                .trim()
                .to_ascii_lowercase();
            if actual != recorded {
                results.push((
                    kind.to_string(),
                    Some(path.to_string()),
                    "no".to_string(),
                    format!("digest-mismatch:recorded={recorded}:actual={actual}"),
                ));
            } else {
                results.push((
                    kind.to_string(),
                    Some(path.to_string()),
                    "yes".to_string(),
                    String::new(),
                ));
            }
        };
    if !matches!(doc, Json::Obj(_)) {
        return results;
    }
    for item in eu::json_array(doc.get("engine_binaries")) {
        add(&mut results, "engine_binaries", &item);
    }
    for item in eu::json_array(doc.get("kernel_library")) {
        add(&mut results, "kernel_library", &item);
    }
    if let Some(hol) = doc.get("hol").filter(|v| matches!(v, Json::Obj(_))) {
        add(
            &mut results,
            "hol.entry_point",
            hol.get("entry_point").unwrap_or(&Json::Null),
        );
        for item in eu::json_array(hol.get("library")) {
            add(&mut results, "hol.library", &item);
        }
    }
    add(
        &mut results,
        "cargo_lock",
        doc.get("cargo_lock").unwrap_or(&Json::Null),
    );
    results
}

pub fn frozen_authenticity(doc: &Json, root: &Path) -> (String, String) {
    let results = frozen_artifact_results(doc, root);
    if results.is_empty() {
        return ("unknown".to_string(), "no-artifacts".to_string());
    }
    if results.iter().any(|(_, _, value, _)| value == "no") {
        return ("no".to_string(), String::new());
    }
    if results.iter().any(|(_, _, value, _)| value == "unknown") {
        return ("unknown".to_string(), String::new());
    }
    ("yes".to_string(), String::new())
}

pub fn frozen_identities_from_doc(
    doc: &Json,
    root: Option<&Path>,
    verify_bytes: bool,
    refuse_mismatch: bool,
) -> Result<BTreeMap<String, String>, String> {
    let target = target_manifest_from_doc(doc);
    validate_frozen_descriptor(doc, root, verify_bytes, refuse_mismatch)?;
    let Some(target) = target else {
        return Err(
            "frozen descriptor has no valid target manifest digest (manifest_sha256, the SHA-256 of research/sealed/targets.json)"
                .to_string(),
        );
    };
    let Some(engine) = engine_identity_from_doc(doc) else {
        return Err(
            "frozen descriptor cannot name the engine identity (engine_binaries + cargo_lock + dependency_closure)"
                .to_string(),
        );
    };
    let Some(kernel) = kernel_identity_from_doc(doc) else {
        return Err(
            "frozen descriptor cannot name the kernel identity (hol + kernel_library), or it equals the target manifest digest"
                .to_string(),
        );
    };
    let distinct: BTreeSet<&String> = [&target, &engine, &kernel].into_iter().collect();
    if distinct.len() != 3 {
        return Err("target manifest, engine and kernel identities are not distinct".to_string());
    }
    let mut out = BTreeMap::new();
    out.insert("target_manifest_sha256".to_string(), target);
    out.insert("engine_sha256".to_string(), engine);
    out.insert("kernel_environment_sha256".to_string(), kernel);
    Ok(out)
}

pub fn load_frozen_document(path: &Path) -> Result<Json, String> {
    let bytes = fs::read(path)
        .map_err(|error| format!("cannot read frozen descriptor {}: {error}", path.display()))?;
    let doc = json::parse_exact(&bytes).map_err(|error| {
        format!(
            "frozen descriptor {} is not valid JSON: {error}",
            path.display()
        )
    })?;
    if !matches!(doc, Json::Obj(_)) {
        return Err(format!(
            "frozen descriptor {} is not an object",
            path.display()
        ));
    }
    Ok(doc)
}

pub fn load_frozen_identities(
    path: &Path,
    root: &Path,
    verify_bytes: bool,
    refuse_mismatch: bool,
) -> Result<BTreeMap<String, String>, String> {
    let doc = load_frozen_document(path)?;
    frozen_identities_from_doc(&doc, Some(root), verify_bytes, refuse_mismatch)
}

pub fn audit_identity_matches(doc: &Json, field: &str, expected: &str) -> (bool, String) {
    let recorded = if matches!(doc, Json::Obj(_)) {
        doc.get(field)
            .map(eu::json_or_empty_str)
            .unwrap_or_default()
            .trim()
            .to_ascii_lowercase()
    } else {
        String::new()
    };
    if recorded.is_empty() {
        return (
            false,
            format!(
                "the audit records no {field}; regenerate it with tools/current_evidence.py --out"
            ),
        );
    }
    if !(recorded.len() == 64 && recorded.bytes().all(|b| b.is_ascii_hexdigit())) {
        return (
            false,
            format!(
                "audit {field} is malformed: {}",
                eu::py_repr_value(&Json::Str(recorded))
            ),
        );
    }
    let expected = expected.trim().to_ascii_lowercase();
    if recorded != expected {
        return (
            false,
            format!("audit {field}={recorded} is stale (current {expected})"),
        );
    }
    (true, String::new())
}

pub fn audit_engine_matches(doc: &Json, expected: &str) -> (bool, String) {
    audit_identity_matches(doc, "engine_sha256", expected)
}

pub fn audit_kernel_matches(doc: &Json, expected: &str) -> (bool, String) {
    audit_identity_matches(doc, "kernel_environment_sha256", expected)
}

pub fn audit_target_manifest_matches(doc: &Json, expected: &str) -> (bool, String) {
    audit_identity_matches(doc, "target_manifest_sha256", expected)
}

pub fn evidence_ok(row: &Json) -> bool {
    let status_ok = row.get("status").and_then(Json::as_str) == Some("PASS");
    let mask_ok = match row.get("axiom_mask_ids") {
        Some(Json::Arr(items)) => {
            items.len() == 3
                && items
                    .iter()
                    .zip([1i64, 2, 3])
                    .all(|(item, want)| item.as_i64() == Some(want))
        }
        _ => false,
    };
    let nhyps_ok = row.get("nhyps").and_then(Json::as_i64) == Some(0);
    let nfrees_ok = row.get("nfrees").and_then(Json::as_i64) == Some(0);
    status_ok && mask_ok && nhyps_ok && nfrees_ok
}

pub fn resolve(replay: &Json) -> (BTreeMap<String, Json>, Vec<Json>, Vec<String>) {
    let mut rejections = Vec::new();
    let mut current: BTreeMap<String, Json> = BTreeMap::new();
    for row in eu::json_array(replay.get("rows")) {
        let Some(task) = row.get("task").and_then(Json::as_str) else {
            rejections.push("base-row-malformed".to_string());
            continue;
        };
        let task = task.to_string();
        if current.contains_key(&task) {
            rejections.push(format!("base-duplicate:{task}"));
            continue;
        }
        if !is_sha256(row.get("answer_sha256")) {
            rejections.push(format!("base-invalid-hash:{task}"));
            continue;
        }
        if !evidence_ok(&row) {
            rejections.push(format!("base-invalid-evidence:{task}"));
            continue;
        }
        current.insert(task, row);
    }
    let mut events: Vec<Json> = Vec::new();
    if let Json::Obj(map) = replay {
        for (name, value) in map {
            if name == "rows" || !matches!(value, Json::Obj(_)) {
                continue;
            }
            let rows = match value.get("rows") {
                Some(Json::Arr(items)) => items,
                _ => continue,
            };
            let mut seen_in_extension: BTreeSet<String> = BTreeSet::new();
            for row in rows {
                let Some(task) = row.get("task").and_then(Json::as_str) else {
                    rejections.push(format!("{name}:row-malformed"));
                    continue;
                };
                let task = task.to_string();
                let new_hash = row.get("answer_sha256");
                if !is_sha256(new_hash) {
                    rejections.push(format!("{name}:invalid-hash:{task}"));
                    continue;
                }
                if !current.contains_key(&task) {
                    rejections.push(format!("{name}:unknown-task:{task}"));
                    continue;
                }
                if !seen_in_extension.insert(task.clone()) {
                    rejections.push(format!("{name}:conflict:{task}"));
                    continue;
                }
                let previous = row.get("previous_answer_sha256");
                let replaced = current
                    .get(&task)
                    .and_then(|r| r.get("answer_sha256"))
                    .and_then(Json::as_str)
                    .unwrap_or("")
                    .to_string();
                let new_hash_str = new_hash.and_then(Json::as_str).unwrap_or("").to_string();
                if new_hash_str != replaced {
                    if previous.map_or(true, Json::is_null) {
                        rejections.push(format!("{name}:missing-previous:{task}"));
                        continue;
                    }
                    if !is_sha256(previous) {
                        rejections.push(format!("{name}:invalid-previous:{task}"));
                        continue;
                    }
                    if previous.and_then(Json::as_str) != Some(replaced.as_str()) {
                        rejections.push(format!("{name}:stale-previous:{task}"));
                        continue;
                    }
                } else if !previous.map_or(true, Json::is_null) {
                    if previous.and_then(Json::as_str) != Some(replaced.as_str()) {
                        rejections.push(format!("{name}:stale-previous:{task}"));
                        continue;
                    }
                }
                if !evidence_ok(row) {
                    rejections.push(format!("{name}:invalid-evidence:{task}"));
                    continue;
                }
                current.insert(task.clone(), row.clone());
                events.push(Json::object([
                    ("extension", Json::Str(name.clone())),
                    ("task", Json::Str(task.clone())),
                    (
                        "previous_answer_sha256",
                        previous.cloned().unwrap_or(Json::Null),
                    ),
                    ("answer_sha256", new_hash.cloned().unwrap_or(Json::Null)),
                ]));
            }
            if let Some(rebinding) = value.get("identity_rebinding") {
                if let Some(declared) = rebinding.get("tasks").and_then(Json::as_array) {
                    for entry in declared {
                        if !matches!(entry, Json::Obj(_)) {
                            rejections.push(format!("{name}:rebinding-malformed"));
                            continue;
                        }
                        let task = entry
                            .get("task")
                            .and_then(Json::as_str)
                            .map(|s| s.to_string());
                        let want = entry.get("answer_sha256");
                        let got = task
                            .as_ref()
                            .and_then(|t| current.get(t))
                            .and_then(|row| row.get("answer_sha256"));
                        let matches = match (want, got) {
                            (Some(a), Some(b)) => a == b,
                            _ => false,
                        };
                        if task.is_none() || !matches {
                            rejections.push(format!(
                                "{name}:rebinding-row-mismatch:{}",
                                task.as_deref().unwrap_or("None")
                            ));
                            continue;
                        }
                        let task_value = task.clone().unwrap();
                        let event = events.iter().find(|event| {
                            event.get_str("extension") == Some(name.as_str())
                                && event.get_str("task") == Some(task_value.as_str())
                        });
                        let declared_previous = entry.get("previous_answer_sha256");
                        let bad = match event {
                            None => true,
                            Some(event) => {
                                if let Some(prev) = declared_previous {
                                    if !prev.is_null()
                                        && event.get("previous_answer_sha256") != Some(prev)
                                    {
                                        true
                                    } else {
                                        false
                                    }
                                } else {
                                    false
                                }
                            }
                        };
                        if bad {
                            rejections.push(format!("{name}:rebinding-row-mismatch:{task_value}"));
                        }
                    }
                }
            }
        }
    }
    (current, events, rejections)
}

fn os_error_text(error: &std::io::Error, path: &Path) -> String {
    let code = error.raw_os_error().unwrap_or(0);
    let message = match error.kind() {
        std::io::ErrorKind::NotFound => "No such file or directory".to_string(),
        std::io::ErrorKind::PermissionDenied => "Permission denied".to_string(),
        _ => error.to_string(),
    };
    format!("[Errno {code}] {message}: '{}'", path.display())
}

/// Read one replay document once, hashing and parsing the same bytes.
pub fn load_with_digest(path: &Path) -> Result<(Json, String), String> {
    let data = fs::read(path).map_err(|error| {
        format!(
            "cannot read {}: {}",
            path.display(),
            os_error_text(&error, path)
        )
    })?;
    let digest = crate::tools::sha256::hex(&data);
    let parsed = json::parse_exact(&data)
        .map_err(|error| format!("cannot read {}: {error}", path.display()))?;
    let ok = matches!(parsed, Json::Obj(_)) && matches!(parsed.get("rows"), Some(Json::Arr(_)));
    if !ok {
        return Err(format!(
            "{}: expected an object with a `rows` list",
            path.display()
        ));
    }
    Ok((parsed, digest))
}

pub fn load(path: &Path) -> Result<Json, String> {
    load_with_digest(path).map(|(doc, _)| doc)
}

pub fn engine_manifest_from_doc(doc: &Json) -> Option<String> {
    target_manifest_from_doc(doc)
}

pub fn load_target_manifest(path: &Path) -> Result<String, String> {
    let data = fs::read(path)
        .map_err(|error| format!("cannot read frozen descriptor {}: {error}", path.display()))?;
    let doc = json::parse_exact(&data).map_err(|error| {
        format!(
            "frozen descriptor {} is not valid JSON: {error}",
            path.display()
        )
    })?;
    target_manifest_from_doc(&doc).ok_or_else(|| {
        format!(
            "frozen descriptor {} has no valid target manifest digest (manifest_sha256)",
            path.display()
        )
    })
}

pub fn load_engine_manifest(path: &Path) -> Result<String, String> {
    load_target_manifest(path)
}

pub fn accepted_tasks(path: &Path) -> Result<Vec<String>, String> {
    let text = fs::read_to_string(path).map_err(|error| {
        format!(
            "cannot read {}: {}",
            path.display(),
            os_error_text(&error, path)
        )
    })?;
    let rows =
        csv::parse(&text).map_err(|error| format!("cannot read {}: {error}", path.display()))?;
    let Some((header, body)) = rows.split_first() else {
        return Err(format!("{}: coverage schema missing []", path.display()));
    };
    let header_set: BTreeSet<&str> = header.iter().map(String::as_str).collect();
    let required = ["task", "status"];
    let mut missing: Vec<String> = required
        .iter()
        .filter(|key| !header_set.contains(**key))
        .map(|key| (*key).to_string())
        .collect();
    if !missing.is_empty() {
        missing.sort();
        return Err(format!(
            "{}: coverage schema missing {}",
            path.display(),
            gov_util::py_list_repr(&missing)
        ));
    }
    let task_idx = header.iter().position(|h| h == "task").unwrap();
    let status_idx = header.iter().position(|h| h == "status").unwrap();
    let mut tasks = Vec::new();
    for row in body {
        let status = row.get(status_idx).map(String::as_str).unwrap_or("");
        if status == "official_accepted" {
            tasks.push(row.get(task_idx).cloned().unwrap_or_default());
        }
    }
    if tasks.is_empty() {
        return Err(format!(
            "{}: no official_accepted rows (empty or wrong schema)",
            path.display()
        ));
    }
    Ok(tasks)
}

pub fn load_evidence_certificates(root: &Path) -> Result<BTreeMap<String, Json>, String> {
    let mut bundles: BTreeMap<String, Json> = BTreeMap::new();
    if !root.is_dir() {
        return Ok(bundles);
    }
    let mut entries: Vec<PathBuf> = fs::read_dir(root)
        .map_err(|error| format!("cannot read {}: {error}", root.display()))?
        .filter_map(|entry| entry.ok().map(|e| e.path()))
        .collect();
    entries.sort();
    let repo_root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    for bundle in entries {
        let manifest_path = bundle.join("MANIFEST.json");
        if !bundle.is_dir() || !manifest_path.is_file() {
            continue;
        }
        let text = fs::read_to_string(&manifest_path).map_err(|error| {
            format!(
                "evidence bundle manifest {} unreadable: {error}",
                manifest_path.display()
            )
        })?;
        let manifest = json::parse_exact(text.as_bytes()).map_err(|error| {
            format!(
                "evidence bundle manifest {} unreadable: {error}",
                manifest_path.display()
            )
        })?;
        if !matches!(manifest, Json::Obj(_))
            || manifest.get_str("schema") != Some("tekmerion.evidence-bundle/1")
        {
            continue;
        }
        let task = match manifest.get("task") {
            Some(Json::Str(text)) if !text.trim().is_empty() => text.clone(),
            _ => {
                return Err(format!(
                    "evidence bundle {} names no task",
                    manifest_path.display()
                ))
            }
        };
        let answer = manifest
            .get("digests")
            .and_then(|d| d.get("answer_sha256"))
            .cloned()
            .unwrap_or(Json::Null);
        if !is_sha256(Some(&answer)) {
            return Err(format!(
                "evidence bundle {} records no valid answer digest",
                manifest_path.display()
            ));
        }
        let answer = answer.as_str().unwrap_or("").to_string();
        let answer_path = bundle.join("answer.answer");
        if !answer_path.is_file() {
            return Err(format!(
                "evidence bundle {} has no answer.answer",
                manifest_path.display()
            ));
        }
        let actual = crate::tools::sha256::hex_file(&answer_path)
            .map_err(|error| format!("cannot read {}: {error}", answer_path.display()))?;
        if actual != answer {
            let bundle_name = bundle
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default();
            return Err(format!(
                "evidence bundle {bundle_name}: answer.answer sha256={actual} disagrees with manifest digests.answer_sha256={answer}"
            ));
        }
        let file_entry = manifest
            .get("files")
            .and_then(Json::as_array)
            .and_then(|files| {
                files
                    .iter()
                    .find(|item| item.get_str("name") == Some("answer.answer"))
            });
        let recorded_file = match file_entry.and_then(|e| e.get("sha256")) {
            Some(Json::Str(text)) => text.trim().to_ascii_lowercase(),
            Some(Json::Null) | None => String::new(),
            Some(Json::Bool(false)) | Some(Json::Int(0)) | Some(Json::UInt(0)) => String::new(),
            Some(other) => eu::py_str(other).trim().to_ascii_lowercase(),
        };
        if recorded_file != answer {
            return Err(format!(
                "evidence bundle {}: files[answer.answer] does not bind digests.answer_sha256",
                manifest_path.display()
            ));
        }
        let source = if let Ok(rel) = manifest_path.strip_prefix(&repo_root) {
            rel.components()
                .map(|c| c.as_os_str().to_string_lossy().into_owned())
                .collect::<Vec<_>>()
                .join("/")
        } else {
            manifest_path.to_string_lossy().into_owned()
        };
        if let Some(prior) = bundles.get(&task) {
            if prior.get_str("answer_sha256") != Some(answer.as_str()) {
                return Err(format!(
                    "conflicting evidence bundles for {task}: {} vs {answer}",
                    prior.get_str("answer_sha256").unwrap_or("")
                ));
            }
        }
        bundles.insert(
            task,
            Json::object([
                ("answer_sha256", Json::Str(answer)),
                ("source", Json::Str(source)),
            ]),
        );
    }
    Ok(bundles)
}

pub fn audit(
    current: &BTreeMap<String, Json>,
    accepted: &[String],
    replay_sha256: &str,
    target_manifest_sha256: &str,
    engine_sha256: &str,
    kernel_environment_sha256: &str,
    certificates: Option<&BTreeMap<String, Json>>,
) -> Json {
    let mut accepted_sorted = accepted.to_vec();
    accepted_sorted.sort();
    let mut tasks: Vec<Json> = Vec::new();
    let mut missing: Vec<Json> = Vec::new();
    for task in accepted_sorted {
        let Some(row) = current.get(&task) else {
            missing.push(Json::Str(task));
            continue;
        };
        let arch = task.split('.').next().unwrap_or("").to_string();
        let mut entry = BTreeMap::new();
        entry.insert("task".to_string(), Json::Str(task.clone()));
        entry.insert("arch".to_string(), Json::Str(arch));
        entry.insert(
            "answer_sha256".to_string(),
            row.get("answer_sha256").cloned().unwrap_or(Json::Null),
        );
        entry.insert(
            "source".to_string(),
            Json::Str("research/receipts/xcii25-dependency-closed-replay.json".to_string()),
        );
        if let Some(cert) = certificates.and_then(|c| c.get(&task)) {
            let cert_answer = cert.get("answer_sha256").cloned().unwrap_or(Json::Null);
            if is_sha256(Some(&cert_answer)) {
                entry.insert("certificate_answer_sha256".to_string(), cert_answer.clone());
                let source = match cert.get("source") {
                    Some(Json::Str(text)) => text.clone(),
                    _ => String::new(),
                };
                entry.insert("certificate_source".to_string(), Json::Str(source));
                entry.insert(
                    "certificate_matches_answer_sha256".to_string(),
                    Json::Bool(row.get("answer_sha256") == Some(&cert_answer)),
                );
            }
        }
        tasks.push(Json::Obj(entry));
    }
    Json::object([
        ("schema", Json::Str("tekmerion.current-identity-audit.v1".to_string())),
        ("generated_by", Json::Str("tools/current_evidence.py".to_string())),
        ("replay_sha256", Json::Str(replay_sha256.to_string())),
        ("ledger_sha256", Json::Str(replay_sha256.to_string())),
        (
            "target_manifest_sha256",
            Json::Str(target_manifest_sha256.to_string()),
        ),
        (
            "engine_manifest_sha256",
            Json::Str(target_manifest_sha256.to_string()),
        ),
        ("engine_sha256", Json::Str(engine_sha256.to_string())),
        (
            "kernel_environment_sha256",
            Json::Str(kernel_environment_sha256.to_string()),
        ),
        (
            "note",
            Json::Str("answer_sha256 is the accepted/current identity after folding the validated identity-rebinding extensions over the base replay rows; it is not a fresh emission. Where a committed sealed evidence bundle exists, certificate_answer_sha256 names that bundle's answer digest (certificate_source) alongside answer_sha256, never substituted for it; certificate_matches_answer_sha256 records whether they agree".to_string()),
        ),
        (
            "source",
            Json::Str("research/receipts/xcii25-dependency-closed-replay.json".to_string()),
        ),
        ("tasks", Json::Arr(tasks)),
        ("missing", Json::Arr(missing)),
    ])
}

pub fn admitted(doc: &Json, rejections: &[String]) -> bool {
    let missing_empty = doc
        .get("missing")
        .and_then(Json::as_array)
        .map(|a| a.is_empty())
        .unwrap_or(false);
    rejections.is_empty() && missing_empty
}

fn is_sha_opt(value: Option<&String>) -> bool {
    match value {
        Some(text) => is_sha256(Some(&Json::Str(text.clone()))),
        None => false,
    }
}

fn parse_json_str(text: &str) -> Json {
    json::parse_exact(text.as_bytes()).expect("embedded self-test JSON")
}

fn set_key(value: &mut Json, key: &str, item: Json) {
    value
        .as_obj_mut()
        .expect("object")
        .insert(key.to_string(), item);
}

fn arr_mut<'a>(value: &'a mut Json, key: &str) -> &'a mut Vec<Json> {
    value
        .as_obj_mut()
        .expect("object")
        .get_mut(key)
        .expect("key")
        .as_array_mut()
        .expect("array")
}

fn remove_key(value: &mut Json, key: &str) {
    value.as_obj_mut().expect("object").remove(key);
}

fn self_test_record(root: &Path, name: &str, data: &[u8]) -> Json {
    let path = root.join(name);
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).unwrap();
    }
    fs::write(&path, data).unwrap();
    Json::object([
        ("path", Json::Str(name.to_string())),
        ("present", Json::Bool(true)),
        ("bytes", Json::Int(data.len() as i64)),
        ("sha256", Json::Str(crate::tools::sha256::hex(data))),
    ])
}

fn self_test_temp(tag: &str) -> PathBuf {
    let path = std::env::temp_dir().join(format!(
        "tekmerion-current-evidence-{tag}-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0)
    ));
    let _ = fs::remove_dir_all(&path);
    fs::create_dir_all(&path).unwrap();
    path
}

pub fn self_test() -> i32 {
    let base = parse_json_str(
        r#"{
          "rows": [
            {"task": "t.a", "answer_sha256": "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa", "status": "PASS", "axiom_mask_ids": [1, 2, 3], "nhyps": 0, "nfrees": 0},
            {"task": "t.b", "answer_sha256": "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb", "status": "PASS", "axiom_mask_ids": [1, 2, 3], "nhyps": 0, "nfrees": 0}
          ],
          "ext1": {
            "rows": [
              {"task": "t.a", "previous_answer_sha256": "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa", "answer_sha256": "cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc", "status": "PASS", "axiom_mask_ids": [1, 2, 3], "nhyps": 0, "nfrees": 0}
            ],
            "identity_rebinding": {"tasks": [{"task": "t.a", "answer_sha256": "cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc"}]}
          }
        }"#,
    );
    let frozen = parse_json_str(
        r#"{
          "schema": "sealed-engine-freeze/v1",
          "manifest_sha256": "1111111111111111111111111111111111111111111111111111111111111111",
          "engine_binaries": [{"name": "emit", "path": "target/release/emit", "present": true, "bytes": 10, "sha256": "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa", "profile": "release"}],
          "cargo_lock": {"path": "Cargo.lock", "present": true, "bytes": 1, "sha256": "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb"},
          "dependency_closure": [{"name": "tekmerion", "version": "0.4.1"}],
          "hol": {"entry_point": {"path": "hol.sh", "present": true, "bytes": 1, "sha256": "cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc"}, "library": [{"path": "hol_lib.cmxa", "present": true, "bytes": 1, "sha256": "dddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddd"}]},
          "kernel_library": [{"path": "tools/telescope_check.ml", "present": true, "bytes": 1, "sha256": "eeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeee"}]
        }"#,
    );
    let mut cases: Vec<(String, bool)> = Vec::new();
    let mut check = |name: &str, cond: bool| {
        cases.push((name.to_string(), cond));
    };
    let (cur, ev, rej) = resolve(&base);
    check(
        "clean fold applies replacement",
        cur.get("t.a").and_then(|r| r.get_str("answer_sha256")) == Some(&"c".repeat(64)),
    );
    check(
        "clean fold keeps untouched row",
        cur.get("t.b").and_then(|r| r.get_str("answer_sha256")) == Some(&"b".repeat(64)),
    );
    check("clean fold records one event", ev.len() == 1);
    check("clean fold has no rejection", rej.is_empty());

    let mut stale = base.clone();
    arr_mut(stale.get_mut("ext1").unwrap(), "rows")[0]
        .as_obj_mut()
        .unwrap()
        .insert(
            "previous_answer_sha256".to_string(),
            Json::Str("d".repeat(64)),
        );
    let (_, _, rej) = resolve(&stale);
    check(
        "stale previous refused",
        rej.iter().any(|r| r.starts_with("ext1:stale-previous")),
    );

    let mut no_prev = base.clone();
    remove_key(
        &mut arr_mut(no_prev.get_mut("ext1").unwrap(), "rows")[0],
        "previous_answer_sha256",
    );
    let (_, _, rej) = resolve(&no_prev);
    check(
        "missing predecessor refused",
        rej.iter().any(|r| r.starts_with("ext1:missing-previous")),
    );

    let mut bad_evidence = base.clone();
    set_key(
        &mut arr_mut(bad_evidence.get_mut("ext1").unwrap(), "rows")[0],
        "nhyps",
        Json::Int(1),
    );
    let (_, _, rej) = resolve(&bad_evidence);
    check(
        "invalid evidence refused",
        rej.iter().any(|r| r.starts_with("ext1:invalid-evidence")),
    );

    let mut bad_base = base.clone();
    set_key(
        &mut arr_mut(&mut bad_base, "rows")[1],
        "axiom_mask_ids",
        Json::array([Json::Int(1), Json::Int(2)]),
    );
    let (_, _, rej) = resolve(&bad_base);
    check(
        "invalid base evidence refused",
        rej.iter().any(|r| r.starts_with("base-invalid-evidence")),
    );

    let good = audit(
        &cur,
        &["t.a".to_string(), "t.b".to_string()],
        "",
        "",
        "",
        "",
        None,
    );
    check("clean doc admitted", admitted(&good, &[]));
    check(
        "rejection not admitted",
        !admitted(&good, &["x".to_string()]),
    );
    let missing_doc = audit(
        &cur,
        &[
            "t.a".to_string(),
            "t.b".to_string(),
            "t.missing".to_string(),
        ],
        "",
        "",
        "",
        "",
        None,
    );
    check("missing task not admitted", !admitted(&missing_doc, &[]));

    let mut unknown = base.clone();
    set_key(
        &mut arr_mut(unknown.get_mut("ext1").unwrap(), "rows")[0],
        "task",
        Json::Str("t.zzz".to_string()),
    );
    set_key(
        &mut arr_mut(
            unknown
                .get_mut("ext1")
                .unwrap()
                .get_mut("identity_rebinding")
                .unwrap(),
            "tasks",
        )[0],
        "task",
        Json::Str("t.zzz".to_string()),
    );
    let (_, _, rej) = resolve(&unknown);
    check(
        "unknown task refused",
        rej.iter().any(|r| r.starts_with("ext1:unknown-task")),
    );

    let mut dup = base.clone();
    {
        let rows = arr_mut(dup.get_mut("ext1").unwrap(), "rows");
        let first = rows[0].clone();
        rows.push(first);
    }
    let (_, _, rej) = resolve(&dup);
    check(
        "duplicate in one extension refused",
        rej.iter().any(|r| r.contains("ext1:conflict")),
    );

    let mut bad = base.clone();
    set_key(
        &mut arr_mut(bad.get_mut("ext1").unwrap(), "rows")[0],
        "answer_sha256",
        Json::Str("XYZ".to_string()),
    );
    let (_, _, rej) = resolve(&bad);
    check(
        "malformed hash refused",
        rej.iter().any(|r| r.contains("ext1:invalid-hash")),
    );

    let mut mismatch = base.clone();
    set_key(
        &mut arr_mut(
            mismatch
                .get_mut("ext1")
                .unwrap()
                .get_mut("identity_rebinding")
                .unwrap(),
            "tasks",
        )[0],
        "answer_sha256",
        Json::Str("e".repeat(64)),
    );
    let (_, _, rej) = resolve(&mismatch);
    check(
        "rebinding-row mismatch refused",
        rej.iter()
            .any(|r| r.contains("ext1:rebinding-row-mismatch")),
    );

    let doc = audit(
        &cur,
        &[
            "t.a".to_string(),
            "t.b".to_string(),
            "t.missing".to_string(),
        ],
        "",
        "",
        "",
        "",
        None,
    );
    check(
        "missing accepted task reported",
        doc.get("missing")
            .and_then(Json::as_array)
            .map(|a| a.len() == 1 && a[0].as_str() == Some("t.missing"))
            .unwrap_or(false),
    );

    let ids = frozen_identities_from_doc(&frozen, None, false, true).unwrap();
    let target = ids["target_manifest_sha256"].clone();
    let engine = ids["engine_sha256"].clone();
    let kernel = ids["kernel_environment_sha256"].clone();
    check(
        "target manifest identity is the descriptor digest",
        target == "1".repeat(64),
    );
    check(
        "target manifest is not the kernel identity",
        target != kernel,
    );
    check("engine is not the kernel identity", engine != kernel);
    check("engine is not the target manifest", engine != target);
    check(
        "freeze identities are 64-hex",
        [&target, &engine, &kernel]
            .iter()
            .all(|x| is_sha_opt(Some(x))),
    );

    let mut kernel_changed = frozen.clone();
    set_key(
        &mut arr_mut(&mut kernel_changed, "kernel_library")[0],
        "sha256",
        Json::Str("9".repeat(64)),
    );
    check(
        "kernel identity changes with a kernel-library hash",
        kernel_identity_from_doc(&kernel_changed) != Some(kernel.clone()),
    );
    check(
        "kernel change leaves the engine identity fixed",
        engine_identity_from_doc(&kernel_changed) == Some(engine.clone()),
    );

    let mut engine_changed = frozen.clone();
    set_key(
        &mut arr_mut(&mut engine_changed, "engine_binaries")[0],
        "sha256",
        Json::Str("8".repeat(64)),
    );
    check(
        "engine identity changes with an engine-binary hash",
        engine_identity_from_doc(&engine_changed) != Some(engine.clone()),
    );
    check(
        "engine change leaves the kernel identity fixed",
        kernel_identity_from_doc(&engine_changed) == Some(kernel.clone()),
    );

    let row_a = parse_json_str(
        r#"{"task": "t.a", "arch": "arm", "status": "PASS", "answer_sha256": "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa", "axiom_mask_ids": [1, 2, 3], "nhyps": 0, "nfrees": 0, "identity": "rerun-current"}"#,
    );
    let mut row_b = row_a.clone();
    set_key(&mut row_b, "task", Json::Str("t.b".to_string()));
    set_key(&mut row_b, "answer_sha256", Json::Str("b".repeat(64)));
    let observation_a = observation_identity(&row_a);
    let observation_b = observation_identity(&row_b);
    let ledger = "e".repeat(64);
    check(
        "observation is a 64-hex structured verdict",
        is_sha_opt(observation_a.as_ref()) && is_sha_opt(observation_b.as_ref()),
    );
    check(
        "observation differs across tasks",
        observation_a != observation_b,
    );
    check(
        "observation differs from the ledger digest",
        observation_a.as_deref() != Some(ledger.as_str())
            && observation_b.as_deref() != Some(ledger.as_str()),
    );
    check(
        "a row without a capture has no transcript",
        transcript_identity(&row_a, None).is_none(),
    );
    let mut transcript_row = row_a.clone();
    set_key(
        &mut transcript_row,
        "transcript_sha256",
        Json::Str("7".repeat(64)),
    );
    check(
        "a recorded transcript is carried verbatim",
        transcript_identity(&transcript_row, None) == Some("7".repeat(64)),
    );
    let tmp = self_test_temp("capture");
    fs::write(tmp.join("capture.log"), b"captured execution record").unwrap();
    let capture_row = parse_json_str(r#"{"transcript_path": "capture.log"}"#);
    check(
        "a transcript path is re-hashed from its bytes",
        transcript_identity(&capture_row, Some(&tmp))
            == Some(crate::tools::sha256::hex(b"captured execution record")),
    );
    let absent_row = parse_json_str(r#"{"transcript_path": "absent.log"}"#);
    check(
        "a missing transcript path is unavailable",
        transcript_identity(&absent_row, Some(&tmp)).is_none(),
    );
    let _ = fs::remove_dir_all(&tmp);
    check(
        "observation and transcript are distinct outputs",
        observation_identity(&transcript_row) != transcript_identity(&transcript_row, None),
    );
    check(
        "verdict digest is structured and task-independent",
        verdict_identity(&row_a) == verdict_identity(&row_b)
            && is_sha_opt(verdict_identity(&row_a).as_ref()),
    );

    check(
        "row without an engine record has no engine identity",
        row_recorded_identity(&row_a, ENGINE_ROW_FIELDS).is_none(),
    );
    check(
        "row without a kernel record has no kernel identity",
        row_recorded_identity(&row_a, KERNEL_ROW_FIELDS).is_none(),
    );

    let empty = parse_json_str("{}");
    check(
        "empty descriptor has no target manifest",
        target_manifest_from_doc(&empty).is_none(),
    );
    check(
        "empty descriptor has no engine identity",
        engine_identity_from_doc(&empty).is_none(),
    );
    check(
        "empty descriptor has no kernel identity",
        kernel_identity_from_doc(&empty).is_none(),
    );
    check(
        "malformed target manifest rejected",
        target_manifest_from_doc(&parse_json_str(r#"{"manifest_sha256": "XYZ"}"#)).is_none(),
    );
    let mut empty_engine = frozen.clone();
    set_key(&mut empty_engine, "engine_binaries", Json::array([]));
    check(
        "empty engine-binaries list rejected",
        engine_identity_from_doc(&empty_engine).is_none(),
    );
    let mut bad_kernel = frozen.clone();
    set_key(
        &mut bad_kernel,
        "kernel_library",
        Json::Str("nope".to_string()),
    );
    check(
        "malformed kernel library rejected",
        kernel_identity_from_doc(&bad_kernel).is_none(),
    );
    let bad_obs = parse_json_str(
        r#"{"task": "t.a", "status": "PASS", "answer_sha256": "XYZ", "axiom_mask_ids": [1, 2, 3], "nhyps": 0, "nfrees": 0}"#,
    );
    check(
        "malformed observation row rejected",
        observation_identity(&bad_obs).is_none(),
    );
    let mut collision = frozen.clone();
    let collision_kernel = kernel_identity_from_doc(&collision);
    set_key(
        &mut collision,
        "manifest_sha256",
        collision_kernel
            .clone()
            .map(Json::Str)
            .unwrap_or(Json::Null),
    );
    check(
        "kernel identity equal to the target manifest is refused",
        kernel_identity_from_doc(&collision).is_none(),
    );
    check(
        "colliding identities are refused as a freeze",
        frozen_identities_from_doc(&collision, None, false, true).is_err(),
    );

    let frozen_rejected = |doc: &Json| frozen_identities_from_doc(doc, None, false, true).is_err();
    check("descriptor without schema refused", frozen_rejected(&empty));
    check(
        "descriptor without engine_binaries refused",
        frozen_rejected(&empty_engine),
    );
    let mut empty_kernel = frozen.clone();
    set_key(&mut empty_kernel, "kernel_library", Json::array([]));
    check(
        "descriptor without kernel_library refused",
        frozen_rejected(&empty_kernel),
    );
    let mut empty_hol_lib = frozen.clone();
    let entry_point = frozen
        .get("hol")
        .and_then(|h| h.get("entry_point"))
        .cloned()
        .unwrap_or(Json::Null);
    set_key(
        &mut empty_hol_lib,
        "hol",
        Json::object([("entry_point", entry_point), ("library", Json::array([]))]),
    );
    check(
        "descriptor without hol.library refused",
        frozen_rejected(&empty_hol_lib),
    );
    let mut missing_present = frozen.clone();
    remove_key(
        &mut arr_mut(&mut missing_present, "engine_binaries")[0],
        "present",
    );
    check(
        "artifact record without present refused",
        frozen_rejected(&missing_present),
    );
    let mut absent_entry = frozen.clone();
    set_key(
        &mut arr_mut(&mut absent_entry, "kernel_library")[0],
        "present",
        Json::Bool(false),
    );
    check(
        "artifact record declared absent refused",
        frozen_rejected(&absent_entry),
    );
    let mut bad_bytes = frozen.clone();
    set_key(
        &mut arr_mut(&mut bad_bytes, "engine_binaries")[0],
        "bytes",
        Json::Str("ten".to_string()),
    );
    check(
        "artifact record with malformed bytes refused",
        frozen_rejected(&bad_bytes),
    );
    let mut empty_closure = frozen.clone();
    set_key(&mut empty_closure, "dependency_closure", Json::array([]));
    check(
        "descriptor without dependency_closure refused",
        frozen_rejected(&empty_closure),
    );

    let tmp = self_test_temp("bytes");
    let emit = self_test_record(&tmp, "emit", b"engine");
    let kernel_rec = self_test_record(&tmp, "kernel.ml", b"kernel");
    let hol_rec = self_test_record(&tmp, "hol.sh", b"hol");
    let hol_lib = self_test_record(&tmp, "hol_lib.cmxa", b"library");
    let lock_rec = self_test_record(&tmp, "Cargo.lock", b"lock");
    let checksummed = Json::object([
        ("schema", Json::Str("sealed-engine-freeze/v1".to_string())),
        ("manifest_sha256", Json::Str("1".repeat(64))),
        ("engine_binaries", Json::array([emit])),
        ("kernel_library", Json::array([kernel_rec])),
        (
            "hol",
            Json::object([
                ("entry_point", hol_rec),
                ("library", Json::array([hol_lib])),
            ]),
        ),
        ("cargo_lock", lock_rec),
        (
            "dependency_closure",
            Json::array([parse_json_str(
                r#"{"name": "tekmerion", "version": "0.4.1"}"#,
            )]),
        ),
    ]);
    check(
        "matching artifact bytes derive identities",
        frozen_identities_from_doc(&checksummed, Some(&tmp), true, true).is_ok(),
    );
    let mut mismatched = checksummed.clone();
    set_key(
        &mut arr_mut(&mut mismatched, "kernel_library")[0],
        "sha256",
        Json::Str("0".repeat(64)),
    );
    check(
        "mismatched artifact bytes refused",
        validate_frozen_descriptor(&mismatched, Some(&tmp), true, true).is_err(),
    );
    let mut missing_file = checksummed.clone();
    set_key(
        &mut arr_mut(&mut missing_file, "engine_binaries")[0],
        "path",
        Json::Str("does-not-exist".to_string()),
    );
    check(
        "missing artifact bytes refused",
        validate_frozen_descriptor(&missing_file, Some(&tmp), true, true).is_err(),
    );
    check(
        "matching frozen bytes authenticate",
        frozen_authenticity(&checksummed, &tmp).0 == "yes",
    );
    check(
        "mismatched frozen bytes do not authenticate",
        frozen_authenticity(&mismatched, &tmp).0 == "no",
    );
    let _ = fs::remove_dir_all(&tmp);

    let tmp = self_test_temp("loader");
    let good_descriptor = tmp.join("frozen.json");
    fs::write(&good_descriptor, json::encode(&frozen)).unwrap();
    let repo_root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let loaded = load_frozen_identities(&good_descriptor, &repo_root, false, true);
    check(
        "loader returns three distinct identities",
        loaded
            .as_ref()
            .map(|ids| {
                let vals: BTreeSet<&String> = ids.values().collect();
                vals.len() == 3
            })
            .unwrap_or(false),
    );
    let no_manifest = tmp.join("bad.json");
    fs::write(&no_manifest, r#"{"schema": "sealed-engine-freeze/v1"}"#).unwrap();
    let loaded_rejected = load_frozen_identities(&no_manifest, &repo_root, false, true).is_err();
    check(
        "loader refuses a descriptor with no identities",
        loaded_rejected,
    );
    let _ = fs::remove_dir_all(&tmp);

    let doc = audit(
        &cur,
        &["t.a".to_string(), "t.b".to_string()],
        &ledger,
        &target,
        &engine,
        &kernel,
        None,
    );
    check(
        "audit records the target manifest",
        doc.get_str("target_manifest_sha256") == Some(target.as_str()),
    );
    check(
        "audit records the engine identity",
        doc.get_str("engine_sha256") == Some(engine.as_str()),
    );
    check(
        "audit records the kernel identity",
        doc.get_str("kernel_environment_sha256") == Some(kernel.as_str()),
    );
    check(
        "audit keeps engine_manifest_sha256 as the target alias",
        doc.get_str("engine_manifest_sha256") == Some(target.as_str()),
    );
    check(
        "matching engine identity accepted",
        audit_engine_matches(&doc, &engine).0,
    );
    check(
        "engine check refuses the target manifest",
        !audit_engine_matches(&doc, &target).0,
    );
    check(
        "matching kernel identity accepted",
        audit_kernel_matches(&doc, &kernel).0,
    );
    check(
        "matching target manifest accepted",
        audit_target_manifest_matches(&doc, &target).0,
    );
    check(
        "matching ledger accepted",
        audit_identity_matches(&doc, "replay_sha256", &ledger).0,
    );
    check(
        "missing engine identity refused",
        !audit_engine_matches(&empty, &engine).0,
    );
    check(
        "malformed engine identity refused",
        !audit_engine_matches(&parse_json_str(r#"{"engine_sha256": "XYZ"}"#), &engine).0,
    );
    check(
        "stale engine identity refused",
        !audit_engine_matches(
            &Json::object([("engine_sha256", Json::Str("f".repeat(64)))]),
            &engine,
        )
        .0,
    );
    check(
        "legacy accessor returns the target manifest",
        engine_manifest_from_doc(&parse_json_str(
            r#"{"manifest_sha256": "1111111111111111111111111111111111111111111111111111111111111111"}"#,
        )) == Some("1".repeat(64)),
    );
    check(
        "legacy accessor rejects a malformed manifest",
        engine_manifest_from_doc(&parse_json_str(r#"{"manifest_sha256": "XYZ"}"#)).is_none(),
    );
    let tmp = self_test_temp("target");
    let no_target = tmp.join("frozen.json");
    fs::write(&no_target, r#"{"schema": "sealed-engine-freeze/v1"}"#).unwrap();
    let target_loader_rejected = load_target_manifest(&no_target).is_err();
    let _ = fs::remove_dir_all(&tmp);
    check(
        "loader refuses descriptor with no target manifest",
        target_loader_rejected,
    );

    let failed: Vec<&String> = cases
        .iter()
        .filter(|(_, ok)| !ok)
        .map(|(name, _)| name)
        .collect();
    for (name, ok) in &cases {
        println!("self-test {} {name}", if *ok { "ok" } else { "FAIL" });
    }
    if !failed.is_empty() {
        println!("self-test FAILED: {} case(s)", failed.len());
        return 1;
    }
    println!("self-test ok: {} cases", cases.len());
    0
}

fn default_repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

pub fn run_cli(argv: &[String]) -> i32 {
    let repo_root = default_repo_root();
    let mut replay = repo_root.join("research/receipts/xcii25-dependency-closed-replay.json");
    let mut coverage = repo_root.join("research/axis-a/coverage.csv");
    let mut frozen = repo_root.join("research/sealed/frozen.json");
    let mut out: Option<PathBuf> = None;
    let mut self_test_flag = false;
    let mut i = 0usize;
    while i < argv.len() {
        match argv[i].as_str() {
            "--replay" => {
                i += 1;
                if i >= argv.len() {
                    eprintln!(
                        "current_evidence.py: error: argument --replay: expected one argument"
                    );
                    return 2;
                }
                replay = PathBuf::from(&argv[i]);
            }
            "--coverage" => {
                i += 1;
                if i >= argv.len() {
                    eprintln!(
                        "current_evidence.py: error: argument --coverage: expected one argument"
                    );
                    return 2;
                }
                coverage = PathBuf::from(&argv[i]);
            }
            "--frozen" => {
                i += 1;
                if i >= argv.len() {
                    eprintln!(
                        "current_evidence.py: error: argument --frozen: expected one argument"
                    );
                    return 2;
                }
                frozen = PathBuf::from(&argv[i]);
            }
            "--out" => {
                i += 1;
                if i >= argv.len() {
                    eprintln!("current_evidence.py: error: argument --out: expected one argument");
                    return 2;
                }
                out = Some(PathBuf::from(&argv[i]));
            }
            "--check" => {}
            "--self-test" => self_test_flag = true,
            other => {
                eprintln!("current_evidence.py: error: unrecognized arguments: {other}");
                return 2;
            }
        }
        i += 1;
    }
    if self_test_flag {
        return self_test();
    }
    let loaded: Result<
        (
            Json,
            String,
            Vec<String>,
            BTreeMap<String, String>,
            BTreeMap<String, Json>,
        ),
        String,
    > = (|| {
        let (replay_doc, replay_digest) = load_with_digest(&replay)?;
        let accepted = accepted_tasks(&coverage)?;
        let identities = if out.is_some() {
            load_frozen_identities(&frozen, &repo_root, false, true)?
        } else {
            BTreeMap::new()
        };
        let certificates = if out.is_some() {
            load_evidence_certificates(&repo_root.join("research/evidence"))?
        } else {
            BTreeMap::new()
        };
        Ok((
            replay_doc,
            replay_digest,
            accepted,
            identities,
            certificates,
        ))
    })();
    let (replay_doc, replay_digest, accepted, identities, certificates) = match loaded {
        Ok(values) => values,
        Err(error) => {
            eprintln!("RESOLVE_ERROR {error}");
            return 2;
        }
    };
    let base_rows = replay_doc
        .get("rows")
        .and_then(Json::as_array)
        .map(|a| a.len())
        .unwrap_or(0);
    let (current, events, rejections) = resolve(&replay_doc);
    let doc = audit(
        &current,
        &accepted,
        &replay_digest,
        identities
            .get("target_manifest_sha256")
            .map(String::as_str)
            .unwrap_or(""),
        identities
            .get("engine_sha256")
            .map(String::as_str)
            .unwrap_or(""),
        identities
            .get("kernel_environment_sha256")
            .map(String::as_str)
            .unwrap_or(""),
        Some(&certificates),
    );
    println!("BASE_ROWS {base_rows}");
    println!("EVENTS_APPLIED {}", events.len());
    println!("REJECTIONS {}", rejections.len());
    for reason in &rejections {
        eprintln!("  REJECTED {reason}");
    }
    println!("ACCEPTED_TASKS {}", accepted.len());
    let resolved = doc
        .get("tasks")
        .and_then(Json::as_array)
        .map(|a| a.len())
        .unwrap_or(0);
    println!("RESOLVED_IDENTITIES {resolved}");
    let missing = doc
        .get("missing")
        .and_then(Json::as_array)
        .map(|a| a.to_vec())
        .unwrap_or_default();
    println!("MISSING {}", missing.len());
    for task in &missing {
        eprintln!("  MISSING {}", task.as_str().unwrap_or(""));
    }
    if let Some(out_path) = &out {
        println!(
            "ledger_sha256 {}",
            doc.get_str("ledger_sha256").unwrap_or("")
        );
        println!(
            "target_manifest_sha256 {}",
            doc.get_str("target_manifest_sha256").unwrap_or("")
        );
        println!(
            "engine_sha256 {}",
            doc.get_str("engine_sha256").unwrap_or("")
        );
        println!(
            "kernel_environment_sha256 {}",
            doc.get_str("kernel_environment_sha256").unwrap_or("")
        );
        let tasks = doc
            .get("tasks")
            .and_then(Json::as_array)
            .map(|a| a.to_vec())
            .unwrap_or_default();
        let joins: Vec<&Json> = tasks
            .iter()
            .filter(|entry| entry.get("certificate_answer_sha256").is_some())
            .collect();
        println!("certificate_joins {}", joins.len());
        for entry in joins {
            let matches = matches!(
                entry.get("certificate_matches_answer_sha256"),
                Some(Json::Bool(true))
            );
            if !matches {
                println!(
                    "certificate_identity_split {} answer_sha256={} certificate_answer_sha256={} source={}",
                    entry.get_str("task").unwrap_or(""),
                    entry.get_str("answer_sha256").unwrap_or(""),
                    entry.get_str("certificate_answer_sha256").unwrap_or(""),
                    entry.get_str("certificate_source").unwrap_or("")
                );
            }
        }
    }
    if !admitted(&doc, &rejections) {
        return 1;
    }
    if let Some(out_path) = &out {
        if let Some(parent) = out_path.parent() {
            if !parent.as_os_str().is_empty() {
                let _ = fs::create_dir_all(parent);
            }
        }
        let name = out_path
            .file_name()
            .map(|n| format!("{}.tmp", n.to_string_lossy()))
            .unwrap_or_else(|| "audit.tmp".to_string());
        let tmp = out_path.with_file_name(name);
        let text = json::encode_pretty(&doc, 1) + "\n";
        if let Err(error) = fs::write(&tmp, text) {
            eprintln!("RESOLVE_ERROR {error}");
            return 2;
        }
        if let Err(error) = fs::rename(&tmp, out_path) {
            eprintln!("RESOLVE_ERROR {error}");
            return 2;
        }
    }
    0
}

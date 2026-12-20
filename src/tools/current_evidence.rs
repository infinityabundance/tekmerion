//! Native port of the subset of `tools/current_evidence.py` used by the
//! evidence-dimension/admission tools (T11.131.2b).
//! **Not on the verdict path; no Python runtime dependency.**
//!
//! Covers separate freeze identities, frozen-descriptor validation and
//! authenticity, per-row structured observation/verdict/transcript identities,
//! audit identity matchers and the extension-row resolver.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;

use crate::tools::evidence_util as eu;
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

/// Read one replay document once, hashing and parsing the same bytes.
pub fn load_with_digest(path: &Path) -> Result<(Json, String), String> {
    let data =
        fs::read(path).map_err(|error| format!("cannot read {}: {error}", path.display()))?;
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

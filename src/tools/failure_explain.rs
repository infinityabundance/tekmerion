//! Read-only obstruction/failure explanation from the committed
//! `research/failures` store (T11.130.9 `explain`, T11.130.4 searchable
//! diagnostics). **Not on the verdict path.**
//!
//! The failure store is content-addressed: the record id is the SHA-256 of the
//! canonical record bytes, and the file name is `<id>.json`. We verify that
//! invariant on read. `dev/failure_store/store.py` is Python and is not
//! invoked; the index file is a derived view and is never trusted over the
//! record bytes.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use crate::tools::json::{self, Json};
use crate::tools::sha256;

pub const FAILURES_DIR: &str = "research/failures";
const RECORD_DIRS: [&str; 4] = ["events", "diagnoses", "links", "negative"];

#[derive(Clone, Debug)]
pub struct FailureRecord {
    pub id: String,
    pub record_class: String,
    pub path: PathBuf,
    pub bytes: usize,
    pub recorded_sha256: String,
    pub integrity_ok: bool,
    pub record: Json,
}

pub fn load_all(repo: &Path) -> Result<Vec<FailureRecord>, String> {
    let root = repo.join(FAILURES_DIR);
    let mut records = Vec::new();
    for dir in RECORD_DIRS {
        let path = root.join(dir);
        let Ok(entries) = fs::read_dir(&path) else {
            continue;
        };
        let mut files: Vec<PathBuf> = entries
            .filter_map(|entry| entry.ok().map(|entry| entry.path()))
            .filter(|path| path.extension().and_then(|e| e.to_str()) == Some("json"))
            .collect();
        files.sort();
        for file in files {
            let bytes = fs::read(&file).map_err(|error| {
                format!("cannot read failure record {}: {error}", file.display())
            })?;
            let value = json::parse(&bytes).map_err(|error| {
                format!("failure record {} is not JSON: {error}", file.display())
            })?;
            let stem = file
                .file_stem()
                .and_then(|stem| stem.to_str())
                .unwrap_or("")
                .to_string();
            let digest = sha256::hex(&bytes);
            let record_class = value
                .get("record_class")
                .and_then(Json::as_str)
                .unwrap_or(dir)
                .to_string();
            records.push(FailureRecord {
                id: stem.clone(),
                record_class,
                path: file,
                bytes: bytes.len(),
                integrity_ok: digest == stem,
                recorded_sha256: digest,
                record: value,
            });
        }
    }
    records.sort_by(|a, b| a.id.cmp(&b.id));
    Ok(records)
}

fn relative(repo: &Path, path: &Path) -> String {
    path.strip_prefix(repo)
        .map(|p| p.to_string_lossy().into_owned())
        .unwrap_or_else(|_| path.to_string_lossy().into_owned())
}

/// Explain one obstruction/failure id (exact id or unique prefix).
pub fn explain_failure(repo: &Path, selector: &str) -> Result<Json, String> {
    let selector = selector.trim();
    if selector.is_empty() {
        return Err("empty obstruction id".to_string());
    }
    let records = load_all(repo)?;
    let exact: Vec<&FailureRecord> = records.iter().filter(|r| r.id == selector).collect();
    let matches: Vec<&FailureRecord> = if !exact.is_empty() {
        exact
    } else {
        records
            .iter()
            .filter(|r| r.id.starts_with(selector))
            .collect()
    };
    let record = match matches.len() {
        0 => return Err(format!("not-found:{selector}")),
        1 => matches[0],
        _ => {
            let candidates: Vec<String> = matches.iter().map(|r| r.id.clone()).collect();
            return Err(format!("ambiguous:{selector}:{}", candidates.join(",")));
        }
    };

    let subject_id = if record.record_class == "diagnosis" {
        record
            .record
            .get("of")
            .and_then(Json::as_str)
            .unwrap_or(record.id.as_str())
    } else {
        record.id.as_str()
    };
    let related_diagnoses: Vec<Json> = records
        .iter()
        .filter(|other| other.record_class == "diagnosis")
        .filter(|other| other.record.get("of").and_then(Json::as_str) == Some(subject_id))
        .map(|other| {
            let mut map = BTreeMap::new();
            map.insert("id".into(), Json::Str(other.id.clone()));
            map.insert(
                "kind".into(),
                other.record.get("kind").cloned().unwrap_or(Json::Null),
            );
            map.insert(
                "confidence".into(),
                other
                    .record
                    .get("confidence")
                    .cloned()
                    .unwrap_or(Json::Null),
            );
            map.insert(
                "relation".into(),
                other.record.get("relation").cloned().unwrap_or(Json::Null),
            );
            map.insert(
                "supersedes".into(),
                other
                    .record
                    .get("supersedes")
                    .cloned()
                    .unwrap_or(Json::Null),
            );
            map.insert("record".into(), other.record.clone());
            Json::Obj(map)
        })
        .collect();

    let related_links: Vec<Json> = records
        .iter()
        .filter(|other| other.record_class == "link")
        .filter(|other| {
            other.record.get("from").and_then(Json::as_str) == Some(subject_id)
                || other.record.get("to").and_then(Json::as_str) == Some(subject_id)
        })
        .map(|other| {
            let mut map = BTreeMap::new();
            map.insert("id".into(), Json::Str(other.id.clone()));
            for key in ["from", "to", "kind", "status", "meaning", "note"] {
                if let Some(value) = other.record.get(key) {
                    map.insert(key.to_string(), value.clone());
                }
            }
            map.insert("record".into(), other.record.clone());
            Json::Obj(map)
        })
        .collect();

    let related_negative: Vec<Json> = records
        .iter()
        .filter(|other| other.record_class == "negative-knowledge")
        .filter(|other| {
            other
                .record
                .get("events")
                .and_then(Json::as_array)
                .is_some_and(|events| {
                    events
                        .iter()
                        .filter_map(Json::as_str)
                        .any(|id| id == subject_id)
                })
        })
        .map(|other| {
            let mut map = BTreeMap::new();
            map.insert("id".into(), Json::Str(other.id.clone()));
            for key in [
                "kind",
                "statement",
                "authority",
                "domain",
                "scheduling_weight",
                "attempts",
            ] {
                if let Some(value) = other.record.get(key) {
                    map.insert(key.to_string(), value.clone());
                }
            }
            map.insert("record".into(), other.record.clone());
            Json::Obj(map)
        })
        .collect();

    let index_entry = index_entry_for(repo, &record.id);

    let mut result = BTreeMap::new();
    result.insert(
        "schema".into(),
        Json::Str("tekmerion.obstruction-explain/1".to_string()),
    );
    result.insert("id".into(), Json::Str(record.id.clone()));
    result.insert(
        "record_class".into(),
        Json::Str(record.record_class.clone()),
    );
    result.insert("subject_id".into(), Json::Str(subject_id.to_string()));
    result.insert(
        "source_path".into(),
        Json::Str(relative(repo, &record.path)),
    );
    let mut integrity = BTreeMap::new();
    integrity.insert(
        "content_address_matches_id".into(),
        Json::Bool(record.integrity_ok),
    );
    integrity.insert("sha256".into(), Json::Str(record.recorded_sha256.clone()));
    integrity.insert("bytes".into(), Json::Num(record.bytes as f64));
    result.insert("integrity".into(), Json::Obj(integrity));
    result.insert("record".into(), record.record.clone());
    result.insert("diagnoses".into(), Json::Arr(related_diagnoses));
    result.insert("links".into(), Json::Arr(related_links));
    result.insert("negative_knowledge".into(), Json::Arr(related_negative));
    result.insert("index_entry".into(), index_entry.unwrap_or(Json::Null));
    let mut unavailable = Vec::new();
    unavailable.push(
        "dev/failure_store/store.py is not invoked (Python tool port pending T11.131); records are read natively from research/failures"
            .to_string(),
    );
    unavailable.push(
        "semantic ranking/scheduling of obstruction classes is not computed natively; only committed record fields are shown".to_string(),
    );
    result.insert(
        "unavailable".into(),
        Json::Arr(unavailable.into_iter().map(Json::Str).collect()),
    );
    result.insert(
        "authority".into(),
        Json::Str(
            "read-only committed research/failures records; no Python, no network".to_string(),
        ),
    );
    Ok(Json::Obj(result))
}

fn index_entry_for(repo: &Path, id: &str) -> Option<Json> {
    let path = repo.join(FAILURES_DIR).join("index.json");
    let bytes = fs::read(&path).ok()?;
    let value = json::parse(&bytes).ok()?;
    for key in [
        "events",
        "diagnoses",
        "edges",
        "links",
        "negative_knowledge",
    ] {
        if let Some(Json::Arr(items)) = value.get(key) {
            for item in items {
                if item.get("id").and_then(Json::as_str) == Some(id) {
                    let mut map = BTreeMap::new();
                    map.insert("section".into(), Json::Str(key.to_string()));
                    map.insert("entry".into(), item.clone());
                    return Some(Json::Obj(map));
                }
            }
        }
    }
    None
}

pub fn render_explain_human(doc: &Json) -> String {
    let mut out = String::new();
    out.push_str(&format!(
        "obstruction {}\n",
        doc.get("id").and_then(Json::as_str).unwrap_or("?")
    ));
    out.push_str(&format!(
        "  record_class: {}  source: {}\n",
        doc.get("record_class")
            .and_then(Json::as_str)
            .unwrap_or("?"),
        doc.get("source_path").and_then(Json::as_str).unwrap_or("?")
    ));
    if let Some(integrity) = doc.get("integrity") {
        out.push_str(&format!(
            "  content_address_matches_id: {}  sha256: {}\n",
            integrity
                .get("content_address_matches_id")
                .map(crate::tools::coverage::json_display)
                .unwrap_or_else(|| "?".to_string()),
            integrity
                .get("sha256")
                .and_then(Json::as_str)
                .unwrap_or("?")
        ));
    }
    if let Some(record) = doc.get("record") {
        if let Some(obj) = record.as_obj() {
            for key in [
                "kind",
                "outcome_type",
                "epistemic_category",
                "logical_invalidity",
                "obligation",
                "attempt",
                "statement",
                "rationale",
                "confidence",
                "status",
                "from",
                "to",
                "recorded_at",
            ] {
                if let Some(value) = obj.get(key) {
                    out.push_str(&format!(
                        "  {key}: {}\n",
                        crate::tools::coverage::json_display(value)
                    ));
                }
            }
            if let Some(epistemic) = obj.get("epistemic") {
                out.push_str(&format!("  epistemic: {}\n", json::encode(epistemic)));
            }
            if let Some(provenance) = obj.get("provenance") {
                out.push_str(&format!("  provenance: {}\n", json::encode(provenance)));
            }
        }
    }
    if let Some(Json::Arr(items)) = doc.get("diagnoses") {
        out.push_str(&format!("related diagnoses ({}):\n", items.len()));
        for item in items {
            out.push_str(&format!(
                "  {} kind={} confidence={} relation={}\n",
                item.get("id").and_then(Json::as_str).unwrap_or("?"),
                item.get("kind").and_then(Json::as_str).unwrap_or("?"),
                item.get("confidence").and_then(Json::as_str).unwrap_or("?"),
                item.get("relation").and_then(Json::as_str).unwrap_or("?")
            ));
        }
    }
    if let Some(Json::Arr(items)) = doc.get("links") {
        out.push_str(&format!("related links ({}):\n", items.len()));
        for item in items {
            out.push_str(&format!(
                "  {} {} -> {} kind={} status={}\n",
                item.get("id").and_then(Json::as_str).unwrap_or("?"),
                item.get("from").and_then(Json::as_str).unwrap_or("?"),
                item.get("to").and_then(Json::as_str).unwrap_or("?"),
                item.get("kind").and_then(Json::as_str).unwrap_or("?"),
                item.get("status").and_then(Json::as_str).unwrap_or("?")
            ));
        }
    }
    if let Some(Json::Arr(items)) = doc.get("negative_knowledge") {
        if !items.is_empty() {
            out.push_str(&format!("related negative knowledge ({}):\n", items.len()));
            for item in items {
                out.push_str(&format!(
                    "  {} kind={} statement={}\n",
                    item.get("id").and_then(Json::as_str).unwrap_or("?"),
                    item.get("kind").and_then(Json::as_str).unwrap_or("?"),
                    item.get("statement").and_then(Json::as_str).unwrap_or("?")
                ));
            }
        }
    }
    if let Some(Json::Arr(items)) = doc.get("unavailable") {
        out.push_str("unavailable:\n");
        for item in items {
            if let Some(text) = item.as_str() {
                out.push_str(&format!("  - {text}\n"));
            }
        }
    }
    out
}

/// Searchable diagnostics: substring search over committed failure records and
/// the coverage ledger (bounded result list).
pub fn search_diagnostics(repo: &Path, query: &str, limit: usize) -> Result<Json, String> {
    let needle = query.trim().to_ascii_lowercase();
    if needle.is_empty() {
        return Err("empty search query".to_string());
    }
    let mut matches = Vec::new();
    let records = load_all(repo).unwrap_or_default();
    for record in records {
        if matches.len() >= limit {
            break;
        }
        let text = json::encode(&record.record).to_ascii_lowercase();
        if text.contains(&needle) || record.id.to_ascii_lowercase().contains(&needle) {
            let mut item = BTreeMap::new();
            item.insert("source".into(), Json::Str("research/failures".to_string()));
            item.insert("id".into(), Json::Str(record.id.clone()));
            item.insert(
                "record_class".into(),
                Json::Str(record.record_class.clone()),
            );
            item.insert(
                "kind".into(),
                record
                    .record
                    .get("kind")
                    .or_else(|| record.record.get("outcome_type"))
                    .or_else(|| record.record.get("status"))
                    .cloned()
                    .unwrap_or(Json::Null),
            );
            item.insert(
                "snippet".into(),
                Json::Str(snippet_of(&json::encode(&record.record), &needle)),
            );
            matches.push(Json::Obj(item));
        }
    }
    if let Ok(rows) = crate::tools::coverage::load_rows(repo) {
        for row in rows {
            if matches.len() >= limit {
                break;
            }
            let haystack = format!(
                "{} {} {} {} {} {}",
                row.task, row.arch, row.op, row.family, row.status, row.solver
            )
            .to_ascii_lowercase();
            if haystack.contains(&needle) {
                let mut item = BTreeMap::new();
                item.insert(
                    "source".into(),
                    Json::Str("research/axis-a/coverage.csv".to_string()),
                );
                item.insert("id".into(), Json::Str(row.task.clone()));
                item.insert("op".into(), Json::Str(row.op.clone()));
                item.insert("family".into(), Json::Str(row.family.clone()));
                item.insert("status".into(), Json::Str(row.status.clone()));
                item.insert("arch".into(), Json::Str(row.arch.clone()));
                matches.push(Json::Obj(item));
            }
        }
    }
    let mut doc = BTreeMap::new();
    doc.insert(
        "schema".into(),
        Json::Str("tekmerion.diagnostics-search/1".to_string()),
    );
    doc.insert("query".into(), Json::Str(query.to_string()));
    doc.insert("limit".into(), Json::Num(limit as f64));
    doc.insert("matches".into(), Json::Arr(matches));
    Ok(Json::Obj(doc))
}

fn snippet_of(text: &str, needle: &str) -> String {
    let lower = text.to_ascii_lowercase();
    let Some(index) = lower.find(needle) else {
        return text.chars().take(120).collect();
    };
    let start = index.saturating_sub(40);
    let end = (index + needle.len() + 80).min(text.len());
    let mut snippet: String = text[start..end].chars().collect();
    if start > 0 {
        snippet = format!("…{snippet}");
    }
    if end < text.len() {
        snippet.push('…');
    }
    snippet
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn explains_a_real_failure_event_and_rejects_unknown() {
        let repo = Path::new(env!("CARGO_MANIFEST_DIR"));
        let doc = explain_failure(repo, "0180002735f9").expect("explain real diagnosis prefix");
        assert_eq!(
            doc.get("record_class").and_then(Json::as_str),
            Some("diagnosis")
        );
        assert_eq!(
            doc.get("integrity")
                .and_then(|i| i.get("content_address_matches_id"))
                .and_then(|v| match v {
                    Json::Bool(b) => Some(*b),
                    _ => None,
                }),
            Some(true)
        );
        let error = explain_failure(repo, "does-not-exist").unwrap_err();
        assert!(error.starts_with("not-found:"));
        let json = json::encode(&doc);
        assert!(json.contains("resource_exhaustion"));
    }

    #[test]
    fn search_finds_failure_terms_and_coverage_tasks() {
        let repo = Path::new(env!("CARGO_MANIFEST_DIR"));
        let doc = search_diagnostics(repo, "resource_exhaustion", 20).unwrap();
        let matches = doc.get("matches").and_then(Json::as_array).unwrap();
        assert!(!matches.is_empty());
        let doc = search_diagnostics(repo, "bignum_madd", 20).unwrap();
        let matches = doc.get("matches").and_then(Json::as_array).unwrap();
        assert!(matches.len() >= 2);
    }
}

//! Read-only obstruction/failure explanation from the committed
//! `research/failures` store (T11.130.9 `explain`, T11.130.4 searchable
//! diagnostics, T11.133.7 obstruction intelligence). **Not on the verdict
//! path.**
//!
//! The failure store is content-addressed: the record id is the SHA-256 of the
//! canonical record bytes, and the file name is `<id>.json`. We verify that
//! invariant on read. `dev/failure_store/store.py` is Python and is not
//! invoked; the index file is a derived view and is never trusted over the
//! record bytes.
//!
//! Every field in the explanation is either read directly from committed data
//! (label `established`), structurally derived from a committed ledger (label
//! `predicted`), or explicitly `null`/`unknown` with a reason. No value is
//! guessed and no optimality is claimed.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

use crate::tools::coverage::{self, CoverageRow};
use crate::tools::diagnostics;
use crate::tools::json::{self, Json};
use crate::tools::sha256;

pub const FAILURES_DIR: &str = "research/failures";
pub const EXPLANATION_SCHEMA: &str = "tekmerion.obstruction-explanation/1";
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

#[derive(Clone, Copy, Debug, Default)]
pub struct ExplainOptions {
    pub dependencies: bool,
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

fn str_at<'a>(value: &'a Json, path: &[&str]) -> Option<&'a str> {
    let mut current = value;
    for key in path {
        current = current.get(key)?;
    }
    current.as_str()
}

fn json_display_value(value: Option<&Json>) -> String {
    value
        .map(coverage::json_display)
        .unwrap_or_else(|| "null".to_string())
}

struct DiagnosisPick {
    id: String,
    kind: Option<String>,
    confidence: Option<String>,
    relation: Option<String>,
    source: String,
}

fn pick_diagnosis(record: &FailureRecord, related_diagnoses: &[Json]) -> Option<DiagnosisPick> {
    if record.record_class == "diagnosis" {
        return Some(DiagnosisPick {
            id: record.id.clone(),
            kind: record
                .record
                .get("kind")
                .and_then(Json::as_str)
                .map(str::to_string),
            confidence: record
                .record
                .get("confidence")
                .and_then(Json::as_str)
                .map(str::to_string),
            relation: record
                .record
                .get("relation")
                .and_then(Json::as_str)
                .map(str::to_string),
            source: "record".to_string(),
        });
    }
    let mut best: Option<(u8, String, DiagnosisPick)> = None;
    for item in related_diagnoses {
        let id = item
            .get("id")
            .and_then(Json::as_str)
            .unwrap_or("")
            .to_string();
        let kind = item.get("kind").and_then(Json::as_str).map(str::to_string);
        let confidence = item
            .get("confidence")
            .and_then(Json::as_str)
            .map(str::to_string);
        let relation = item
            .get("relation")
            .and_then(Json::as_str)
            .map(str::to_string);
        let priority = match relation.as_deref() {
            Some("supersedes") => 0,
            Some("corrects") => 1,
            Some("confirms") => 2,
            _ => 3,
        };
        let candidate = DiagnosisPick {
            id: id.clone(),
            kind,
            confidence,
            relation,
            source: format!("diagnoses[{id}]"),
        };
        let better = match &best {
            None => true,
            Some((best_priority, best_id, _)) => {
                priority < *best_priority || (priority == *best_priority && id < *best_id)
            }
        };
        if better {
            best = Some((priority, id, candidate));
        }
    }
    best.map(|(_, _, pick)| pick)
}

fn obstruction_from_outcome_type(outcome_type: &str) -> Option<&'static str> {
    match outcome_type
        .trim()
        .to_ascii_lowercase()
        .replace('-', "_")
        .as_str()
    {
        "resource_exhausted" => Some("resource_exhaustion"),
        "residual" | "typed_residual" => Some("mathematical_residual"),
        "unsupported_semantics" => Some("semantic_gap"),
        "policy_refusal" => Some("assurance_refusal"),
        "backend_exception" => Some("tactic_failure"),
        _ => None,
    }
}

fn build_corpus(
    record: &FailureRecord,
    related_diagnoses: &[Json],
    related_links: &[Json],
    related_negative: &[Json],
) -> String {
    let mut parts = vec![json::encode(&record.record)];
    for item in related_diagnoses {
        parts.push(json::encode(item));
    }
    for item in related_links {
        parts.push(json::encode(item));
    }
    for item in related_negative {
        parts.push(json::encode(item));
    }
    parts.join("\n")
}

fn coverage_tasks_in_text(corpus: &str, rows: &[CoverageRow]) -> Vec<CoverageRow> {
    let mut matched: Vec<CoverageRow> = rows
        .iter()
        .filter(|row| !row.task.is_empty() && corpus.contains(&row.task))
        .cloned()
        .collect();
    matched.sort_by(|a, b| a.task.cmp(&b.task));
    matched.dedup_by(|a, b| a.task == b.task);
    matched
}

fn explicit_tasks(record: &Json) -> Vec<(String, String)> {
    let mut out = Vec::new();
    for (label, path) in [
        ("record.before.task", &["before", "task"][..]),
        ("record.observation.task", &["observation", "task"][..]),
    ] {
        if let Some(value) = str_at(record, path) {
            let value = value.trim();
            if !value.is_empty() {
                out.push((value.to_string(), label.to_string()));
            }
        }
    }
    if let Some(attempt) = record.get("attempt").and_then(Json::as_str) {
        if let Some(prefix) = attempt.split('/').next() {
            let prefix = prefix.trim();
            if !prefix.is_empty() && prefix.contains('.') {
                out.push((prefix.to_string(), "record.attempt".to_string()));
            }
        }
    }
    out.sort_by(|a, b| a.0.cmp(&b.0));
    out.dedup_by(|a, b| a.0 == b.0);
    out
}

fn task_items_json(
    matched_rows: &[CoverageRow],
    explicit: &[(String, String)],
) -> (Vec<Json>, u64) {
    let mut items: Vec<Json> = Vec::new();
    let mut seen: BTreeSet<String> = BTreeSet::new();
    for row in matched_rows {
        if seen.insert(row.task.clone()) {
            let mut map = BTreeMap::new();
            map.insert("task".into(), Json::Str(row.task.clone()));
            map.insert("arch".into(), Json::Str(row.arch.clone()));
            map.insert("op".into(), Json::Str(row.op.clone()));
            map.insert("family".into(), Json::Str(row.family.clone()));
            map.insert("status".into(), Json::Str(row.status.clone()));
            map.insert("solver".into(), Json::Str(row.solver.clone()));
            map.insert("provenance".into(), Json::Str(row.provenance.clone()));
            map.insert("construction".into(), Json::Str(row.construction.clone()));
            map.insert("in_coverage".into(), Json::Bool(true));
            map.insert(
                "source".into(),
                Json::Str("research/axis-a/coverage.csv".to_string()),
            );
            map.insert("label".into(), Json::Str("established".to_string()));
            items.push(Json::Obj(map));
        }
    }
    for (task, source) in explicit {
        if seen.insert(task.clone()) {
            let mut map = BTreeMap::new();
            map.insert("task".into(), Json::Str(task.clone()));
            map.insert("in_coverage".into(), Json::Bool(false));
            map.insert("source".into(), Json::Str(source.clone()));
            map.insert("label".into(), Json::Str("established".to_string()));
            map.insert(
                "note".into(),
                Json::Str(
                    "task id recorded in the failure record; not matched to research/axis-a/coverage.csv"
                        .to_string(),
                ),
            );
            items.push(Json::Obj(map));
        }
    }
    items.sort_by(|a, b| {
        a.get("task")
            .and_then(Json::as_str)
            .unwrap_or("")
            .cmp(b.get("task").and_then(Json::as_str).unwrap_or(""))
    });
    let total = items.len() as u64;
    (items, total)
}

fn bounded_items_section(
    items: Vec<Json>,
    cap: usize,
    source: &str,
    label: &str,
    empty_reason: &str,
) -> Json {
    let total = items.len();
    let available = total > 0;
    let mut map = BTreeMap::new();
    map.insert("available".into(), Json::Bool(available));
    map.insert("count".into(), Json::Num(total as f64));
    map.insert(
        "items".into(),
        Json::Arr(items.into_iter().take(cap).collect()),
    );
    map.insert(
        "omitted".into(),
        Json::Num(total.saturating_sub(cap) as f64),
    );
    map.insert("source".into(), Json::Str(source.to_string()));
    map.insert("label".into(), Json::Str(label.to_string()));
    map.insert(
        "reason".into(),
        if available {
            Json::Null
        } else {
            Json::Str(empty_reason.to_string())
        },
    );
    Json::Obj(map)
}

fn bounded_projection(value: Option<&Json>, cap: usize) -> Json {
    match value {
        Some(Json::Arr(items)) => {
            let mut map = BTreeMap::new();
            map.insert("count".into(), Json::Num(items.len() as f64));
            map.insert(
                "items".into(),
                Json::Arr(items.iter().take(cap).cloned().collect()),
            );
            map.insert(
                "omitted".into(),
                Json::Num(items.len().saturating_sub(cap) as f64),
            );
            Json::Obj(map)
        }
        Some(other) => other.clone(),
        None => Json::Null,
    }
}

fn normalize_counterexample(value: &Json) -> Option<String> {
    match value {
        Json::Bool(flag) => Some(if *flag { "true" } else { "false" }.to_string()),
        Json::Str(text) => {
            let normalized = text.trim().to_ascii_lowercase();
            match normalized.as_str() {
                "true" | "false" | "unknown" => Some(normalized),
                _ => None,
            }
        }
        Json::Obj(map) => map
            .get("established")
            .or_else(|| map.get("value"))
            .and_then(normalize_counterexample),
        _ => None,
    }
}

fn recorded_counterexample(record: &Json) -> Option<(String, String)> {
    let normalize = normalize_counterexample;
    for (path, label) in [
        (
            &["counterexample_established"][..],
            "record.counterexample_established",
        ),
        (
            &["outcome", "counterexample_established"][..],
            "record.outcome.counterexample_established",
        ),
        (
            &["observation", "counterexample_established"][..],
            "record.observation.counterexample_established",
        ),
        (&["counterexample"][..], "record.counterexample"),
        (
            &["outcome", "counterexample"][..],
            "record.outcome.counterexample",
        ),
    ] {
        let mut current = record;
        let mut found = true;
        for key in path {
            match current.get(key) {
                Some(next) => current = next,
                None => {
                    found = false;
                    break;
                }
            }
        }
        if found {
            if let Some(status) = normalize(current) {
                return Some((status, label.to_string()));
            }
        }
    }
    None
}

fn push_strategy(strategies: &mut Vec<Json>, action: &str, command: Option<String>, reason: &str) {
    let validated =
        command.filter(|command| diagnostics::validate_recovery_command(command).is_ok());
    let no_reason = if validated.is_none() {
        Some(
            "no supported command is available for this action from the recorded context"
                .to_string(),
        )
    } else {
        None
    };
    let mut map = BTreeMap::new();
    map.insert("action".into(), Json::Str(action.to_string()));
    let valid = validated.is_some();
    map.insert(
        "command".into(),
        validated.map(Json::Str).unwrap_or(Json::Null),
    );
    map.insert("command_valid".into(), Json::Bool(valid));
    map.insert("reason".into(), Json::Str(reason.to_string()));
    map.insert("label".into(), Json::Str("predicted".to_string()));
    map.insert(
        "label_note".into(),
        Json::Str(
            "derived recommendation from committed classification and CLI policy; not a claim of optimality or success"
                .to_string(),
        ),
    );
    map.insert(
        "no_command_reason".into(),
        no_reason.map(Json::Str).unwrap_or(Json::Null),
    );
    strategies.push(Json::Obj(map));
}

/// Explain one obstruction/failure id (exact id or unique prefix).
pub fn explain_failure(repo: &Path, selector: &str) -> Result<Json, String> {
    explain_failure_with_options(repo, selector, ExplainOptions::default())
}

pub fn explain_failure_with_options(
    repo: &Path,
    selector: &str,
    options: ExplainOptions,
) -> Result<Json, String> {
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
    let subject_event = records
        .iter()
        .find(|other| other.id == subject_id && other.id != record.id);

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
            for key in [
                "from", "to", "kind", "status", "meaning", "note", "evidence",
            ] {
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
                "events",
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

    // --- classification ---------------------------------------------------
    let diagnosis = pick_diagnosis(record, &related_diagnoses);
    let diagnosis_kind = diagnosis.as_ref().and_then(|pick| pick.kind.clone());
    let reason_code = if record.record_class == "diagnosis" {
        diagnosis_kind
            .clone()
            .or_else(|| {
                record
                    .record
                    .get("kind")
                    .and_then(Json::as_str)
                    .map(str::to_string)
            })
            .unwrap_or_else(|| record.record_class.clone())
    } else {
        str_at(&record.record, &["outcome", "type"])
            .map(str::to_string)
            .or_else(|| {
                record
                    .record
                    .get("kind")
                    .and_then(Json::as_str)
                    .map(str::to_string)
            })
            .unwrap_or_else(|| record.record_class.clone())
    };
    let outcome_type = str_at(&record.record, &["outcome", "type"]).map(str::to_string);
    let (obstruction_class, obstruction_label, obstruction_source, obstruction_note) = if let Some(
        kind,
    ) =
        &diagnosis_kind
    {
        (
            Some(kind.clone()),
            "established".to_string(),
            diagnosis
                .as_ref()
                .map(|pick| format!("{}.kind", pick.source))
                .unwrap_or_else(|| "diagnoses[].kind".to_string()),
            None,
        )
    } else if let Some(outcome_type) = &outcome_type {
        match obstruction_from_outcome_type(outcome_type) {
                Some(mapped) => (
                    Some(mapped.to_string()),
                    "predicted".to_string(),
                    "record.outcome.type".to_string(),
                    Some(format!(
                        "derived by a documented outcome-type mapping from committed outcome.type={outcome_type:?}; no diagnosis kind is recorded"
                    )),
                ),
                None => (
                    None,
                    "unknown".to_string(),
                    "record.outcome.type".to_string(),
                    Some(format!(
                        "outcome.type {outcome_type:?} has no documented obstruction-class mapping and no diagnosis kind is recorded"
                    )),
                ),
            }
    } else if record.record_class == "negative-knowledge" {
        match record.record.get("kind").and_then(Json::as_str) {
            Some(kind) => (
                Some(kind.to_string()),
                "established".to_string(),
                "record.kind".to_string(),
                None,
            ),
            None => (
                None,
                "unknown".to_string(),
                "record.kind".to_string(),
                Some("negative-knowledge record has no kind field".to_string()),
            ),
        }
    } else {
        (
            None,
            "unknown".to_string(),
            "none".to_string(),
            Some(
                "no diagnosis kind, outcome.type or applicable obstruction-kind field is recorded"
                    .to_string(),
            ),
        )
    };
    let spec = diagnostics::for_obstruction_class(obstruction_class.as_deref());
    let epistemic_category = str_at(&record.record, &["epistemic", "category"]).map(str::to_string);
    let logical_invalidity = record
        .record
        .get("epistemic")
        .and_then(|value| value.get("logical_invalidity"))
        .and_then(Json::as_bool);
    let classification = Json::object([
        (
            "obstruction_class",
            obstruction_class
                .clone()
                .map(Json::Str)
                .unwrap_or(Json::Null),
        ),
        ("obstruction_label", Json::Str(obstruction_label.clone())),
        ("reason_code", Json::Str(reason_code.clone())),
        ("diagnostic_code", Json::Str(spec.code.to_string())),
        ("diagnostic_id", Json::Str(spec.id.to_string())),
        (
            "diagnosis_id",
            diagnosis
                .as_ref()
                .map(|pick| Json::Str(pick.id.clone()))
                .unwrap_or(Json::Null),
        ),
        (
            "relation",
            diagnosis
                .as_ref()
                .and_then(|pick| pick.relation.clone())
                .map(Json::Str)
                .unwrap_or(Json::Null),
        ),
        ("source", Json::Str(obstruction_source.clone())),
        (
            "note",
            obstruction_note
                .clone()
                .map(Json::Str)
                .unwrap_or(Json::Null),
        ),
        (
            "epistemic_category",
            epistemic_category
                .clone()
                .map(Json::Str)
                .unwrap_or(Json::Null),
        ),
        (
            "logical_invalidity",
            logical_invalidity.map(Json::Bool).unwrap_or(Json::Null),
        ),
    ]);

    // --- tasks / coverage -------------------------------------------------
    let mut corpus = build_corpus(
        record,
        &related_diagnoses,
        &related_links,
        &related_negative,
    );
    if let Some(event) = subject_event {
        corpus.push('\n');
        corpus.push_str(&json::encode(&event.record));
    }
    let coverage_load = coverage::load_rows(repo);
    let coverage_error = coverage_load.as_ref().err().cloned();
    let coverage_rows = coverage_load.unwrap_or_default();
    let matched_rows = coverage_tasks_in_text(&corpus, &coverage_rows);
    let explicit_tasks = explicit_tasks(&record.record);
    let (task_items, task_total) = task_items_json(&matched_rows, &explicit_tasks);
    let target_task = matched_rows
        .first()
        .map(|row| row.task.clone())
        .or_else(|| explicit_tasks.first().map(|(task, _)| task.clone()));
    let affected_tasks = bounded_items_section(
        task_items,
        5,
        "research/axis-a/coverage.csv task ids found in the committed record (plus before.task/observation.task/attempt ids)",
        "established",
        "no coverage task id or record task field is recorded in this obstruction",
    );

    // --- location ---------------------------------------------------------
    let target_source = if let Some(row) = matched_rows.first() {
        Some(format!(
            "research/axis-a/coverage.csv task id matched in the committed record ({})",
            row.task
        ))
    } else {
        explicit_tasks
            .first()
            .map(|(_, source)| format!("{source} (no coverage.csv match)"))
    };
    let operation = str_at(&record.record, &["operation", "name"])
        .or_else(|| str_at(&record.record, &["operation", "detail"]));
    let stage = str_at(&record.record, &["observation", "status"]).or_else(|| {
        record
            .record
            .get("outcome")
            .and_then(|o| o.get("type"))
            .and_then(Json::as_str)
    });
    let phase = record.record.get("phase").and_then(Json::as_str);
    let branch = record.record.get("branch").and_then(Json::as_str);
    let first_dependency = record
        .record
        .get("dependencies")
        .and_then(Json::as_array)
        .and_then(|deps| {
            deps.iter()
                .find_map(|dep| dep.get("obligation").and_then(Json::as_str))
        });
    let source_path = relative(repo, &record.path);
    let location = diagnostics::location_document(
        &[
            ("phase", phase),
            ("stage", stage),
            ("file", Some(source_path.as_str())),
            ("branch", branch),
            ("dependency", first_dependency),
            ("target", target_task.as_deref()),
            ("operation", operation),
        ],
        &[
            ("phase", "no phase field is recorded in the failure record"),
            ("stage", "no observation.status or outcome.type is recorded"),
            (
                "branch",
                "no branch field is recorded in the failure record",
            ),
            (
                "dependency",
                "no dependencies[].obligation is recorded in the failure record",
            ),
            (
                "target",
                "no coverage task or before.task/observation.task/attempt task id is recorded",
            ),
            (
                "operation",
                "no operation.name or operation.detail is recorded in the failure record",
            ),
        ],
    );

    // --- known constraints ------------------------------------------------
    let mut constraint_items: Vec<Json> = Vec::new();
    let mut constraint_sources: BTreeSet<String> = BTreeSet::new();
    for source in [Some(&*record), subject_event] {
        let Some(source_record) = source else {
            continue;
        };
        let source_label = relative(repo, &source_record.path);
        if let Some(items) = source_record
            .record
            .get("constraints")
            .and_then(Json::as_array)
        {
            for item in items {
                constraint_sources.insert(format!("{source_label}#constraints"));
                let mut map = BTreeMap::new();
                map.insert("kind".into(), Json::Str("recorded_constraint".to_string()));
                map.insert("value".into(), item.clone());
                map.insert(
                    "source".into(),
                    Json::Str(format!("{source_label}#constraints")),
                );
                map.insert("label".into(), Json::Str("established".to_string()));
                constraint_items.push(Json::Obj(map));
            }
        }
        if let Some(limit) = source_record
            .record
            .get("outcome")
            .and_then(|outcome| outcome.get("limit"))
        {
            if !limit.is_null() {
                let field = format!("{source_label}#outcome.limit");
                constraint_sources.insert(field.clone());
                let mut map = BTreeMap::new();
                map.insert("kind".into(), Json::Str("resource_limit".to_string()));
                map.insert("value".into(), limit.clone());
                map.insert("source".into(), Json::Str(field));
                map.insert("label".into(), Json::Str("established".to_string()));
                constraint_items.push(Json::Obj(map));
            }
        }
    }
    let known_constraints = bounded_items_section(
        constraint_items,
        10,
        &constraint_sources
            .iter()
            .cloned()
            .collect::<Vec<_>>()
            .join(", "),
        "established",
        "no explicit constraint field (constraints or outcome.limit) is recorded in this committed record",
    );

    // --- missing relationship ---------------------------------------------
    let mut missing: Option<(String, String)> = None;
    for source_record in [Some(&*record), subject_event].into_iter().flatten() {
        for (label, path) in [
            ("outcome.residual", &["outcome", "residual"][..]),
            ("observation.named_gap", &["observation", "named_gap"][..]),
            (
                "observation.named_residual",
                &["observation", "named_residual"][..],
            ),
            ("observation.refusal", &["observation", "refusal"][..]),
            ("outcome.violation", &["outcome", "violation"][..]),
        ] {
            if let Some(value) = str_at(&source_record.record, path) {
                let value = value.trim();
                if !value.is_empty() {
                    missing = Some((
                        value.to_string(),
                        format!("{}#{}", relative(repo, &source_record.path), label),
                    ));
                    break;
                }
            }
        }
        if missing.is_some() {
            break;
        }
    }
    let missing_relationship = match missing {
        Some((value, source)) => Json::object([
            ("recorded", Json::Bool(true)),
            ("value", Json::Str(value)),
            ("source", Json::Str(source)),
            ("label", Json::Str("established".to_string())),
            ("reason", Json::Null),
        ]),
        None => Json::object([
            ("recorded", Json::Bool(false)),
            ("value", Json::Null),
            ("source", Json::Null),
            ("label", Json::Null),
            (
                "reason",
                Json::Str(
                    "no residual, named_gap, named_residual, refusal or violation field is recorded in this committed record"
                        .to_string(),
                ),
            ),
        ]),
    };

    // --- affected obligations --------------------------------------------
    let mut obligations: BTreeSet<String> = BTreeSet::new();
    for source_record in [Some(&*record), subject_event].into_iter().flatten() {
        if let Some(obligation) = source_record
            .record
            .get("obligation")
            .and_then(Json::as_str)
        {
            if !obligation.trim().is_empty() {
                obligations.insert(obligation.trim().to_string());
            }
        }
        if let Some(deps) = source_record
            .record
            .get("dependencies")
            .and_then(Json::as_array)
        {
            for dep in deps {
                if let Some(obligation) = dep.get("obligation").and_then(Json::as_str) {
                    if !obligation.trim().is_empty() {
                        obligations.insert(obligation.trim().to_string());
                    }
                }
            }
        }
    }
    let obligation_items: Vec<Json> = obligations
        .iter()
        .map(|obligation| {
            let mut map = BTreeMap::new();
            map.insert("obligation".into(), Json::Str(obligation.clone()));
            map.insert("label".into(), Json::Str("established".to_string()));
            Json::Obj(map)
        })
        .collect();
    let affected_obligations = bounded_items_section(
        obligation_items,
        5,
        "committed failure record obligation field and dependencies[].obligation",
        "established",
        "no obligation or dependency obligation is recorded in this obstruction",
    );

    // --- affected negative knowledge --------------------------------------
    let negative_items: Vec<Json> = related_negative
        .iter()
        .map(|item| {
            let mut map = BTreeMap::new();
            for key in ["id", "kind", "statement", "authority", "domain", "events"] {
                if let Some(value) = item.get(key) {
                    map.insert(key.to_string(), value.clone());
                }
            }
            map.insert("label".into(), Json::Str("established".to_string()));
            Json::Obj(map)
        })
        .collect();
    let affected_negative_knowledge = bounded_items_section(
        negative_items,
        5,
        "committed research/failures negative-knowledge records whose events[] include this subject id",
        "established",
        "no committed negative-knowledge record references this subject id",
    );

    // --- counterexample ---------------------------------------------------
    let counterexample = recorded_counterexample(&record.record)
        .or_else(|| subject_event.and_then(|event| recorded_counterexample(&event.record)));
    let (counterexample_established, counterexample_reason, counterexample_source) =
        match counterexample {
            Some((status, source)) => (
                status,
                format!("recorded in committed field {source}"),
                Some(source),
            ),
            None => (
                "unknown".to_string(),
                "no counterexample field is recorded in this committed record or its subject event; neither a counterexample nor its non-existence is implied"
                    .to_string(),
                None,
            ),
        };

    // --- existing evidence preserved --------------------------------------
    let subject_integrity_ok = subject_event
        .map(|event| event.integrity_ok)
        .unwrap_or(true);
    let provenance_entries: Vec<Json> = record
        .record
        .get("provenance")
        .and_then(Json::as_array)
        .map(|items| items.to_vec())
        .unwrap_or_default();
    let evidence_entries: Vec<Json> = record
        .record
        .get("evidence")
        .and_then(Json::as_array)
        .map(|items| items.to_vec())
        .unwrap_or_default();
    let evidence_ref_count = provenance_entries.len() + evidence_entries.len();
    let (existing_evidence_preserved, evidence_preserved_reason) = if !record.integrity_ok
        || !subject_integrity_ok
    {
        (
                "false".to_string(),
                format!(
                    "content address mismatch: record sha256={} does not match its file id or a linked subject record failed integrity",
                    record.recorded_sha256
                ),
            )
    } else if evidence_ref_count > 0 {
        (
                "true".to_string(),
                format!(
                    "committed failure record content address matches its file id; {evidence_ref_count} provenance/evidence reference(s) are recorded and preserved read-only"
                ),
            )
    } else {
        (
                "true".to_string(),
                "committed failure record content address matches its file id and the record bytes are preserved read-only; no separate provenance/evidence references are recorded"
                    .to_string(),
            )
    };

    // --- confidence -------------------------------------------------------
    let (confidence, confidence_source, confidence_reason) = if let Some(value) =
        record.record.get("confidence").and_then(Json::as_str)
    {
        (
            Some(value.to_string()),
            Some("record.confidence".to_string()),
            None,
        )
    } else if let Some(pick) = &diagnosis {
        match &pick.confidence {
            Some(value) => (
                Some(value.clone()),
                Some(format!("{}.confidence", pick.source)),
                None,
            ),
            None => (
                None,
                None,
                Some("the selected related diagnosis has no confidence field".to_string()),
            ),
        }
    } else {
        (
            None,
            None,
            Some(
                "no confidence field is recorded in this record or a related diagnosis".to_string(),
            ),
        )
    };

    // --- provenance -------------------------------------------------------
    let mut provenance_map = BTreeMap::new();
    provenance_map.insert("source_path".into(), Json::Str(source_path.clone()));
    provenance_map.insert(
        "record_sha256".into(),
        Json::Str(record.recorded_sha256.clone()),
    );
    provenance_map.insert("bytes".into(), Json::Num(record.bytes as f64));
    provenance_map.insert(
        "content_address_matches_id".into(),
        Json::Bool(record.integrity_ok),
    );
    provenance_map.insert("count".into(), Json::Num(evidence_ref_count as f64));
    provenance_map.insert(
        "entries".into(),
        Json::Arr(provenance_entries.iter().take(10).cloned().collect()),
    );
    provenance_map.insert(
        "evidence_entries".into(),
        Json::Arr(evidence_entries.iter().take(10).cloned().collect()),
    );
    provenance_map.insert(
        "entries_omitted".into(),
        Json::Num(evidence_ref_count.saturating_sub(20) as f64),
    );
    provenance_map.insert("label".into(), Json::Str("established".to_string()));
    provenance_map.insert(
        "authority".into(),
        Json::Str(
            "read-only committed research/failures record; no Python, no network".to_string(),
        ),
    );

    // --- recovery strategies ---------------------------------------------
    let mut strategies: Vec<Json> = Vec::new();
    push_strategy(
        &mut strategies,
        "inspect_explanation",
        Some(format!("tekmerion explain {} --json", record.id)),
        "re-read this committed explanation as canonical JSON",
    );
    push_strategy(
        &mut strategies,
        "inspect_dependencies",
        Some(format!(
            "tekmerion explain {} --dependencies --json",
            record.id
        )),
        "show committed dependency and capability links for this obstruction",
    );
    let search_term = obstruction_class
        .clone()
        .unwrap_or_else(|| reason_code.clone());
    let search_command = diagnostics::is_safe_arg(&search_term)
        .then(|| format!("tekmerion diagnostics --search {search_term}"));
    push_strategy(
        &mut strategies,
        "search_related_obstructions",
        search_command,
        "search committed failure records and coverage rows for related obstructions",
    );
    if let Some(task) = &target_task {
        if diagnostics::is_safe_arg(task) {
            push_strategy(
                &mut strategies,
                "inspect_task_dependencies",
                Some(format!("tekmerion deps {task}")),
                "inspect committed task metadata, evidence and failure events for the matched task",
            );
            push_strategy(
                &mut strategies,
                "search_task_coverage",
                Some(format!("tekmerion coverage --search {task} --json")),
                "inspect committed coverage rows for the matched task",
            );
        } else {
            push_strategy(
                &mut strategies,
                "inspect_task_dependencies",
                None,
                "the matched task id contains characters outside the command-safe set; inspect coverage manually",
            );
        }
    }
    if obstruction_class.as_deref() == Some("resource_exhaustion") {
        push_strategy(
            &mut strategies,
            "check_host_resources",
            Some("tekmerion doctor --format json".to_string()),
            "check host memory/disk/toolchain gates before re-running a resource-limited step",
        );
    }
    let primary_recovery_command = strategies.iter().find_map(|strategy| {
        strategy
            .get("command")
            .and_then(Json::as_str)
            .map(str::to_string)
    });
    let no_recovery_command_reason = if primary_recovery_command.is_some() {
        Json::Null
    } else {
        Json::Str(
            "no supported recovery command could be derived from the recorded context; inspect the explanation manually"
                .to_string(),
        )
    };

    // --- dependencies (optional) -----------------------------------------
    let dependencies = if options.dependencies {
        build_dependencies_section(
            repo,
            record,
            subject_event,
            &related_links,
            &related_negative,
            &matched_rows,
            &explicit_tasks,
            &corpus,
            &coverage_error,
            &task_items_for_dependencies(&matched_rows, &explicit_tasks),
        )
    } else {
        Json::object([
            ("included", Json::Bool(false)),
            ("available", Json::Null),
            (
                "reason",
                Json::Str(
                    "pass --dependencies to include committed dependency/capability links for this obstruction or its matched target"
                        .to_string(),
                ),
            ),
        ])
    };

    // --- five-question diagnostic ----------------------------------------
    let diagnostic = Json::object([
        ("schema", Json::Str("tekmerion.diagnostic/1".to_string())),
        ("code", Json::Str(spec.code.to_string())),
        ("id", Json::Str(spec.id.to_string())),
        ("category", Json::Str(spec.category.to_string())),
        ("summary", Json::Str(spec.summary.to_string())),
        (
            "outcome_class",
            Json::Str(
                diagnostics::outcome_code(
                    spec.outcome_class.unwrap_or("INCONCLUSIVE"),
                )
                .outcome_class
                .unwrap_or("INCONCLUSIVE")
                .to_string(),
            ),
        ),
        (
            "what_happened",
            Json::Str(format!(
                "committed {} record {} classified as {} (reason_code {})",
                record.record_class,
                record.id,
                obstruction_class
                    .clone()
                    .unwrap_or_else(|| "unknown".to_string()),
                reason_code
            )),
        ),
        ("where", location.clone()),
        (
            "why",
            Json::object([
                ("reason_code", Json::Str(reason_code.clone())),
                (
                    "obstruction_class",
                    obstruction_class
                        .clone()
                        .map(Json::Str)
                        .unwrap_or(Json::Null),
                ),
                ("summary", Json::Str(spec.summary.to_string())),
                ("missing_relationship", missing_relationship.clone()),
                (
                    "obstruction",
                    Json::object([
                        ("record_class", Json::Str(record.record_class.clone())),
                        ("record_id", Json::Str(record.id.clone())),
                        (
                            "label",
                            Json::Str(obstruction_label.clone()),
                        ),
                        (
                            "diagnostic_code",
                            Json::Str(spec.code.to_string()),
                        ),
                    ]),
                ),
            ]),
        ),
        (
            "what_remains_valid",
            Json::object([
                (
                    "committed_evidence_preserved",
                    Json::Str(existing_evidence_preserved.clone()),
                ),
                (
                    "detail",
                    Json::Str(evidence_preserved_reason.clone()),
                ),
                ("checkpoint_saved", Json::Str("unknown".to_string())),
                (
                    "checkpoint_note",
                    Json::Str(
                        "explain reads committed failure records only; no run checkpoint is created or implied"
                            .to_string(),
                    ),
                ),
            ]),
        ),
        (
            "what_next",
            Json::object([
                (
                    "recovery",
                    Json::Str(
                        "inspect the committed explanation, then use the context-derived commands below"
                            .to_string(),
                    ),
                ),
                (
                    "command",
                    primary_recovery_command
                        .clone()
                        .map(Json::Str)
                        .unwrap_or(Json::Null),
                ),
                (
                    "command_valid",
                    Json::Bool(primary_recovery_command.is_some()),
                ),
                (
                    "reason_if_no_command",
                    no_recovery_command_reason.clone(),
                ),
                (
                    "strategies",
                    Json::Arr(strategies.clone()),
                ),
            ]),
        ),
    ]);

    let mut result = BTreeMap::new();
    result.insert("schema".into(), Json::Str(EXPLANATION_SCHEMA.to_string()));
    result.insert("id".into(), Json::Str(record.id.clone()));
    result.insert(
        "record_class".into(),
        Json::Str(record.record_class.clone()),
    );
    result.insert("subject_id".into(), Json::Str(subject_id.to_string()));
    result.insert("source_path".into(), Json::Str(source_path.clone()));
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
    result.insert("classification".into(), classification);
    result.insert("location".into(), location);
    result.insert("known_constraints".into(), known_constraints);
    result.insert("missing_relationship".into(), missing_relationship);
    result.insert("affected_obligations".into(), affected_obligations);
    result.insert("affected_tasks".into(), affected_tasks);
    result.insert(
        "affected_negative_knowledge".into(),
        affected_negative_knowledge,
    );
    result.insert(
        "counterexample_established".into(),
        Json::Str(counterexample_established),
    );
    result.insert(
        "counterexample_reason".into(),
        Json::Str(counterexample_reason),
    );
    result.insert(
        "counterexample_source".into(),
        counterexample_source.map(Json::Str).unwrap_or(Json::Null),
    );
    result.insert(
        "existing_evidence_preserved".into(),
        Json::Str(existing_evidence_preserved),
    );
    result.insert(
        "evidence_preserved_reason".into(),
        Json::Str(evidence_preserved_reason),
    );
    result.insert("recovery_strategies".into(), Json::Arr(strategies));
    result.insert(
        "primary_recovery_command".into(),
        primary_recovery_command
            .map(Json::Str)
            .unwrap_or(Json::Null),
    );
    result.insert(
        "no_recovery_command_reason".into(),
        no_recovery_command_reason,
    );
    result.insert(
        "confidence".into(),
        confidence.map(Json::Str).unwrap_or(Json::Null),
    );
    result.insert(
        "confidence_source".into(),
        confidence_source.map(Json::Str).unwrap_or(Json::Null),
    );
    result.insert(
        "confidence_reason".into(),
        confidence_reason.map(Json::Str).unwrap_or(Json::Null),
    );
    result.insert("provenance".into(), Json::Obj(provenance_map));
    result.insert("dependencies".into(), dependencies);
    result.insert("diagnostic_code".into(), Json::Str(spec.code.to_string()));
    result.insert("diagnostic".into(), diagnostic);
    result.insert(
        "labels".into(),
        Json::object([
            (
                "established",
                Json::Str(
                    "directly read from committed failure records or committed ledgers without inference"
                        .to_string(),
                ),
            ),
            (
                "predicted",
                Json::Str(
                    "derived recommendation or structural consequence from committed data (for example frontier prerequisites or recovery options); not an observed causal claim and not a claim of optimality"
                        .to_string(),
                ),
            ),
            ("optimality_claimed", Json::Bool(false)),
        ]),
    );
    result.insert("optimality_claimed".into(), Json::Bool(false));
    let mut unavailable = Vec::new();
    unavailable.push(
        "dev/failure_store/store.py is not invoked (Python tool port pending T11.131); records are read natively from research/failures"
            .to_string(),
    );
    unavailable.push(
        "semantic ranking/scheduling of obstruction classes is not computed natively; only committed record fields are shown"
            .to_string(),
    );
    if let Some(error) = coverage_error {
        unavailable.push(format!("coverage ledger unavailable: {error}"));
    }
    result.insert(
        "unavailable".into(),
        Json::Arr(unavailable.into_iter().map(Json::Str).collect()),
    );
    result.insert(
        "authority".into(),
        Json::Str(
            "read-only committed research/failures records plus committed coverage/frontier ledgers when --dependencies is requested; no Python, no network"
                .to_string(),
        ),
    );
    Ok(Json::Obj(result))
}

fn task_items_for_dependencies(
    matched_rows: &[CoverageRow],
    explicit: &[(String, String)],
) -> Vec<Json> {
    let (items, _) = task_items_json(matched_rows, explicit);
    items
}

fn build_dependencies_section(
    repo: &Path,
    record: &FailureRecord,
    subject_event: Option<&FailureRecord>,
    related_links: &[Json],
    related_negative: &[Json],
    matched_rows: &[CoverageRow],
    explicit: &[(String, String)],
    corpus: &str,
    coverage_error: &Option<String>,
    task_items: &[Json],
) -> Json {
    let mut map = BTreeMap::new();
    map.insert("included".into(), Json::Bool(true));
    map.insert(
        "schema".into(),
        Json::Str("tekmerion.obstruction-dependencies/1".to_string()),
    );
    map.insert(
        "label_legend".into(),
        Json::object([
            (
                "established",
                Json::Str(
                    "directly recorded in the committed failure record or a committed ledger row"
                        .to_string(),
                ),
            ),
            (
                "predicted",
                Json::Str(
                    "structurally derived from committed data (hypothesis links, frontier prerequisite closure); not an observed causal claim and not a claim of optimality"
                        .to_string(),
                ),
            ),
        ]),
    );

    // Record dependencies (own record first, then a linked subject event for
    // diagnosis records; each item names its committed source record).
    let mut record_deps: Vec<Json> = Vec::new();
    let mut dep_sources: BTreeSet<String> = BTreeSet::new();
    for source in [Some(record), subject_event].into_iter().flatten() {
        if let Some(deps) = source.record.get("dependencies").and_then(Json::as_array) {
            let source_label = relative(repo, &source.path);
            for dep in deps {
                dep_sources.insert(format!("{source_label}#dependencies"));
                let mut item = BTreeMap::new();
                item.insert(
                    "obligation".into(),
                    dep.get("obligation").cloned().unwrap_or(Json::Null),
                );
                item.insert(
                    "description".into(),
                    dep.get("description").cloned().unwrap_or(Json::Null),
                );
                item.insert(
                    "source".into(),
                    Json::Str(format!("{source_label}#dependencies")),
                );
                item.insert("label".into(), Json::Str("established".to_string()));
                record_deps.push(Json::Obj(item));
            }
        }
    }
    let dep_source_text = if dep_sources.is_empty() {
        "committed failure record dependencies[]".to_string()
    } else {
        dep_sources.into_iter().collect::<Vec<_>>().join(", ")
    };
    map.insert(
        "record_dependencies".into(),
        bounded_items_section(
            record_deps,
            5,
            &dep_source_text,
            "established",
            "no dependencies[] entry is recorded in this failure record or its linked subject event",
        ),
    );

    // Committed links
    let mut link_items: Vec<Json> = Vec::new();
    for link in related_links {
        let status = link.get("status").and_then(Json::as_str).unwrap_or("");
        let label = if status == "established" {
            "established"
        } else {
            "predicted"
        };
        let mut item = BTreeMap::new();
        for key in [
            "id", "from", "to", "kind", "status", "meaning", "note", "evidence",
        ] {
            if let Some(value) = link.get(key) {
                item.insert(key.to_string(), value.clone());
            }
        }
        item.insert("label".into(), Json::Str(label.to_string()));
        if !status.is_empty() && status != "established" {
            item.insert(
                "label_note".into(),
                Json::Str(format!(
                    "committed link status={status}; not an established link"
                )),
            );
        }
        link_items.push(Json::Obj(item));
    }
    map.insert(
        "committed_links".into(),
        bounded_items_section(
            link_items,
            10,
            "committed research/failures/link records touching this subject id",
            "established-or-predicted-by-committed-link-status",
            "no committed failure link references this subject id",
        ),
    );

    // Related negative knowledge
    let mut negative_items: Vec<Json> = Vec::new();
    for item in related_negative {
        let mut entry = BTreeMap::new();
        for key in ["id", "kind", "statement", "authority", "domain", "events"] {
            if let Some(value) = item.get(key) {
                entry.insert(key.to_string(), value.clone());
            }
        }
        entry.insert("label".into(), Json::Str("established".to_string()));
        negative_items.push(Json::Obj(entry));
    }
    map.insert(
        "negative_knowledge".into(),
        bounded_items_section(
            negative_items,
            5,
            "committed research/failures negative-knowledge records referencing this subject",
            "established",
            "no committed negative-knowledge record references this subject id",
        ),
    );

    // Target coverage rows
    map.insert(
        "target_coverage".into(),
        bounded_items_section(
            task_items.to_vec(),
            5,
            "research/axis-a/coverage.csv rows matched from the committed failure record",
            "established",
            "no coverage task row was matched from this failure record",
        ),
    );
    if let Some(error) = coverage_error {
        map.insert(
            "target_coverage_unavailable".into(),
            Json::Str(format!("coverage ledger unavailable: {error}")),
        );
    }

    // Target ledger via the existing deps path (verify::task_summary_json)
    let target_task = matched_rows
        .first()
        .map(|row| row.task.clone())
        .or_else(|| explicit.first().map(|(task, _)| task.clone()));
    let target_ledger = match &target_task {
        Some(task) => match crate::tools::verify::task_summary_json(repo, task) {
            Ok(doc) => {
                let mut ledger = BTreeMap::new();
                ledger.insert("available".into(), Json::Bool(true));
                ledger.insert("task".into(), Json::Str(task.clone()));
                ledger.insert(
                    "source_command".into(),
                    Json::Str(format!("tekmerion deps {task} --format json")),
                );
                ledger.insert("label".into(), Json::Str("established".to_string()));
                ledger.insert(
                    "note".into(),
                    Json::Str(
                        "committed ledgers read through verify::task_summary_json (the same data as `tekmerion deps <task>`); no checker re-execution"
                            .to_string(),
                    ),
                );
                for key in ["coverage_status", "coverage_row", "artifact_binding"] {
                    if let Some(value) = doc.get(key) {
                        ledger.insert(key.to_string(), value.clone());
                    }
                }
                for (key, cap) in [
                    ("claims", 3usize),
                    ("construction_records", 2),
                    ("evidence_bundles", 2),
                    ("failure_events", 5),
                ] {
                    ledger.insert(key.to_string(), bounded_projection(doc.get(key), cap));
                }
                Json::Obj(ledger)
            }
            Err(error) => Json::object([
                ("available", Json::Bool(false)),
                ("task", Json::Str(task.clone())),
                (
                    "reason",
                    Json::Str(format!("task summary unavailable: {error}")),
                ),
            ]),
        },
        None => Json::object([
            ("available", Json::Bool(false)),
            (
                "reason",
                Json::Str(
                    "no coverage task id is recorded in this obstruction; no task ledger is attached"
                        .to_string(),
                ),
            ),
        ]),
    };
    map.insert("target_ledger".into(), target_ledger);

    // Frontier capability links (predicted structural prerequisites)
    let frontier_path = repo.join(coverage::COVERAGE_FRONTIER);
    let mut capability_items: Vec<Json> = Vec::new();
    let mut frontier_unavailable: Option<String> = None;
    match fs::read(&frontier_path)
        .map_err(|error| format!("cannot read {}: {error}", frontier_path.display()))
        .and_then(|bytes| json::parse(&bytes).map_err(|error| format!("invalid JSON: {error}")))
    {
        Ok(frontier) => {
            let mut ids: Vec<String> = frontier
                .get("capability_dependency_graph")
                .and_then(|graph| graph.get("capability_nodes"))
                .and_then(Json::as_array)
                .map(|nodes| {
                    nodes
                        .iter()
                        .filter_map(|node| {
                            node.get("id").and_then(Json::as_str).map(str::to_string)
                        })
                        .collect()
                })
                .unwrap_or_default();
            ids.sort();
            ids.dedup();
            let corpus_lower = corpus.to_ascii_lowercase();
            for id in ids {
                if corpus_lower.contains(&id.to_ascii_lowercase()) {
                    let exploration = coverage::dependency_exploration(&frontier, &id);
                    let mut item = BTreeMap::new();
                    item.insert("capability".into(), Json::Str(id));
                    item.insert("label".into(), Json::Str("predicted".to_string()));
                    item.insert("available".into(), Json::Bool(true));
                    item.insert(
                        "note".into(),
                        Json::Str(
                            "committed structural prerequisite graph from research/axis-a/coverage-frontier.json; relevance is derived from a literal capability-id mention in the record and is not an observed causal claim"
                                .to_string(),
                        ),
                    );
                    for key in ["node", "prerequisite_closure", "edges_touching", "counts"] {
                        if let Some(value) = exploration.get(key) {
                            item.insert(key.to_string(), value.clone());
                        }
                    }
                    capability_items.push(Json::Obj(item));
                }
            }
        }
        Err(error) => frontier_unavailable = Some(error),
    }
    let capability_section = bounded_items_section(
        capability_items,
        3,
        "research/axis-a/coverage-frontier.json capability_dependency_graph",
        "predicted",
        "no coverage-frontier capability id is recorded literally in this obstruction's committed record; no capability link is inferred",
    );
    map.insert("capability_links".into(), capability_section);
    if let Some(error) = frontier_unavailable {
        map.insert(
            "capability_links_unavailable".into(),
            Json::Str(format!("frontier ledger unavailable: {error}")),
        );
    }

    map.insert("optimality_claimed".into(), Json::Bool(false));
    Json::Obj(map)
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
    if let Some(code) = doc.get("diagnostic_code").and_then(Json::as_str) {
        out.push_str(&format!("  diagnostic_code: {code}\n"));
    }
    if let Some(classification) = doc.get("classification") {
        out.push_str(&format!(
            "  classification: obstruction_class={} label={} reason_code={} source={}\n",
            classification
                .get("obstruction_class")
                .map(coverage::json_display)
                .unwrap_or_else(|| "null".to_string()),
            classification
                .get("obstruction_label")
                .and_then(Json::as_str)
                .unwrap_or("unknown"),
            classification
                .get("reason_code")
                .and_then(Json::as_str)
                .unwrap_or("?"),
            classification
                .get("source")
                .and_then(Json::as_str)
                .unwrap_or("?")
        ));
        if let Some(note) = classification.get("note").and_then(Json::as_str) {
            out.push_str(&format!("    note: {note}\n"));
        }
    }
    if let Some(location) = doc.get("location") {
        out.push_str(&format!(
            "  location: phase={} stage={} target={} file={} branch={} dependency={} operation={}\n",
            json_display_value(location.get("phase")),
            json_display_value(location.get("stage")),
            json_display_value(location.get("target")),
            json_display_value(location.get("file")),
            json_display_value(location.get("branch")),
            json_display_value(location.get("dependency")),
            json_display_value(location.get("operation"))
        ));
    }
    if let Some(constraints) = doc.get("known_constraints") {
        out.push_str(&format!(
            "  known_constraints: available={} count={} source={}\n",
            constraints
                .get("available")
                .and_then(Json::as_bool)
                .map(|value| value.to_string())
                .unwrap_or_else(|| "false".to_string()),
            json_display_value(constraints.get("count")),
            constraints
                .get("source")
                .and_then(Json::as_str)
                .unwrap_or("")
        ));
        if !constraints
            .get("available")
            .and_then(Json::as_bool)
            .unwrap_or(false)
        {
            if let Some(reason) = constraints.get("reason").and_then(Json::as_str) {
                out.push_str(&format!("    reason: {reason}\n"));
            }
        }
    }
    if let Some(missing) = doc.get("missing_relationship") {
        out.push_str(&format!(
            "  missing_relationship: recorded={} value={} source={}\n",
            missing
                .get("recorded")
                .and_then(Json::as_bool)
                .map(|value| value.to_string())
                .unwrap_or_else(|| "false".to_string()),
            json_display_value(missing.get("value")),
            missing
                .get("source")
                .map(coverage::json_display)
                .unwrap_or_else(|| "null".to_string())
        ));
        if let Some(reason) = missing.get("reason").and_then(Json::as_str) {
            out.push_str(&format!("    reason: {reason}\n"));
        }
    }
    for (key, label) in [
        ("affected_obligations", "affected_obligations"),
        ("affected_tasks", "affected_tasks"),
        ("affected_negative_knowledge", "affected_negative_knowledge"),
    ] {
        if let Some(section) = doc.get(key) {
            out.push_str(&format!(
                "  {label}: available={} count={} omitted={}\n",
                section
                    .get("available")
                    .and_then(Json::as_bool)
                    .map(|value| value.to_string())
                    .unwrap_or_else(|| "false".to_string()),
                json_display_value(section.get("count")),
                json_display_value(section.get("omitted"))
            ));
            if let Some(Json::Arr(items)) = section.get("items") {
                for item in items {
                    out.push_str(&format!("    - {}\n", json::encode(item)));
                }
            }
            if let Some(reason) = section.get("reason").and_then(Json::as_str) {
                out.push_str(&format!("    reason: {reason}\n"));
            }
        }
    }
    out.push_str(&format!(
        "  counterexample_established: {} ({})\n",
        doc.get("counterexample_established")
            .and_then(Json::as_str)
            .unwrap_or("unknown"),
        doc.get("counterexample_reason")
            .and_then(Json::as_str)
            .unwrap_or("")
    ));
    out.push_str(&format!(
        "  existing_evidence_preserved: {} ({})\n",
        doc.get("existing_evidence_preserved")
            .and_then(Json::as_str)
            .unwrap_or("unknown"),
        doc.get("evidence_preserved_reason")
            .and_then(Json::as_str)
            .unwrap_or("")
    ));
    out.push_str(&format!(
        "  confidence: {} source={} {}\n",
        doc.get("confidence")
            .map(coverage::json_display)
            .unwrap_or_else(|| "null".to_string()),
        doc.get("confidence_source")
            .map(coverage::json_display)
            .unwrap_or_else(|| "null".to_string()),
        doc.get("confidence_reason")
            .and_then(Json::as_str)
            .unwrap_or("")
    ));
    if let Some(Json::Arr(strategies)) = doc.get("recovery_strategies") {
        out.push_str(&format!("recovery_strategies ({}):\n", strategies.len()));
        for item in strategies {
            out.push_str(&format!(
                "  - {}: command={} valid={} label={} reason={}\n",
                item.get("action").and_then(Json::as_str).unwrap_or("?"),
                item.get("command")
                    .map(coverage::json_display)
                    .unwrap_or_else(|| "null".to_string()),
                item.get("command_valid")
                    .and_then(Json::as_bool)
                    .map(|value| value.to_string())
                    .unwrap_or_else(|| "false".to_string()),
                item.get("label").and_then(Json::as_str).unwrap_or("?"),
                item.get("reason").and_then(Json::as_str).unwrap_or("")
            ));
        }
    }
    if let Some(diagnostic) = doc.get("diagnostic") {
        out.push_str("diagnostic:\n");
        out.push_str(&format!(
            "  what_happened: {}\n",
            diagnostic
                .get("what_happened")
                .and_then(Json::as_str)
                .unwrap_or("?")
        ));
        if let Some(where_doc) = diagnostic.get("where") {
            out.push_str(&format!(
                "  where: {}\n",
                diagnostic_location_line(where_doc)
            ));
        }
        if let Some(why) = diagnostic.get("why") {
            out.push_str(&format!(
                "  why: reason_code={} {}\n",
                why.get("reason_code").and_then(Json::as_str).unwrap_or("?"),
                why.get("summary").and_then(Json::as_str).unwrap_or("")
            ));
        }
        if let Some(valid) = diagnostic.get("what_remains_valid") {
            out.push_str(&format!(
                "  what_remains_valid: committed_evidence_preserved={} checkpoint_saved={} {}\n",
                valid
                    .get("committed_evidence_preserved")
                    .and_then(Json::as_str)
                    .unwrap_or("unknown"),
                valid
                    .get("checkpoint_saved")
                    .and_then(Json::as_str)
                    .unwrap_or("unknown"),
                valid.get("detail").and_then(Json::as_str).unwrap_or("")
            ));
        }
        if let Some(next) = diagnostic.get("what_next") {
            out.push_str(&format!(
                "  what_next: command={} valid={} {}\n",
                next.get("command")
                    .map(coverage::json_display)
                    .unwrap_or_else(|| "null".to_string()),
                next.get("command_valid")
                    .and_then(Json::as_bool)
                    .map(|value| value.to_string())
                    .unwrap_or_else(|| "false".to_string()),
                next.get("reason_if_no_command")
                    .and_then(Json::as_str)
                    .unwrap_or("")
            ));
        }
    }
    if let Some(integrity) = doc.get("integrity") {
        out.push_str(&format!(
            "  content_address_matches_id: {}  sha256: {}\n",
            integrity
                .get("content_address_matches_id")
                .map(coverage::json_display)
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
                    out.push_str(&format!("  {key}: {}\n", coverage::json_display(value)));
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
    if let Some(dependencies) = doc.get("dependencies") {
        if dependencies.get("included").and_then(Json::as_bool) == Some(true) {
            out.push_str("dependencies (included):\n");
            for (key, label) in [
                ("record_dependencies", "record_dependencies"),
                ("committed_links", "committed_links"),
                ("negative_knowledge", "negative_knowledge"),
                ("target_coverage", "target_coverage"),
            ] {
                if let Some(section) = dependencies.get(key) {
                    out.push_str(&format!(
                        "  {label}: available={} count={} label={}\n",
                        section
                            .get("available")
                            .and_then(Json::as_bool)
                            .map(|value| value.to_string())
                            .unwrap_or_else(|| "false".to_string()),
                        json_display_value(section.get("count")),
                        section.get("label").and_then(Json::as_str).unwrap_or("?")
                    ));
                }
            }
            if let Some(ledger) = dependencies.get("target_ledger") {
                out.push_str(&format!(
                    "  target_ledger: available={} task={} reason={}\n",
                    ledger
                        .get("available")
                        .and_then(Json::as_bool)
                        .map(|value| value.to_string())
                        .unwrap_or_else(|| "false".to_string()),
                    ledger.get("task").and_then(Json::as_str).unwrap_or("null"),
                    ledger.get("reason").and_then(Json::as_str).unwrap_or("")
                ));
            }
            if let Some(caps) = dependencies.get("capability_links") {
                out.push_str(&format!(
                    "  capability_links: available={} count={} label={} reason={}\n",
                    caps.get("available")
                        .and_then(Json::as_bool)
                        .map(|value| value.to_string())
                        .unwrap_or_else(|| "false".to_string()),
                    json_display_value(caps.get("count")),
                    caps.get("label").and_then(Json::as_str).unwrap_or("?"),
                    caps.get("reason").and_then(Json::as_str).unwrap_or("")
                ));
            }
        } else if let Some(reason) = dependencies.get("reason").and_then(Json::as_str) {
            out.push_str(&format!("dependencies: not included ({reason})\n"));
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

fn diagnostic_location_line(location: &Json) -> String {
    let mut parts = Vec::new();
    for field in diagnostics::LOCATION_FIELDS {
        let value = location
            .get(field)
            .and_then(Json::as_str)
            .unwrap_or("unavailable");
        parts.push(format!("{field}={value}"));
    }
    parts.join(" ")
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
    if let Ok(rows) = coverage::load_rows(repo) {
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
        assert_eq!(
            doc.get("schema").and_then(Json::as_str),
            Some(EXPLANATION_SCHEMA)
        );
        assert!(
            doc.get("classification")
                .and_then(|c| c.get("obstruction_class"))
                .and_then(Json::as_str)
                == Some("resource_exhaustion")
        );
        assert_eq!(
            doc.get("counterexample_established").and_then(Json::as_str),
            Some("unknown")
        );
        let error = explain_failure(repo, "does-not-exist").unwrap_err();
        assert!(error.starts_with("not-found:"));
        let json = json::encode(&doc);
        assert!(json.contains("resource_exhaustion"));
    }

    #[test]
    fn dependencies_include_committed_links_and_target_ledger() {
        let repo = Path::new(env!("CARGO_MANIFEST_DIR"));
        let doc = explain_failure_with_options(
            repo,
            "b893cbf384f",
            ExplainOptions { dependencies: true },
        )
        .expect("explain resource-exhaustion event");
        let dependencies = doc.get("dependencies").expect("dependencies");
        assert_eq!(
            dependencies.get("included").and_then(Json::as_bool),
            Some(true)
        );
        assert!(
            dependencies
                .get("committed_links")
                .and_then(|s| s.get("count"))
                .and_then(Json::as_u64)
                .unwrap_or(0)
                >= 1
        );
        let ledger = dependencies.get("target_ledger").expect("target ledger");
        assert_eq!(ledger.get("available").and_then(Json::as_bool), Some(true));
        assert_eq!(
            ledger.get("task").and_then(Json::as_str),
            Some("x86.bignum_madd.BIGNUM_MADD_CORRECT")
        );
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

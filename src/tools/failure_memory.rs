//! Native port of `tools/failure_memory.py` (T11.131.7b).
//!
//! Deterministic failure-memory query and prompt export over the committed
//! `research/failures` store, with the same fail-closed leakage filter, JSON
//! export, prompt rendering and check/query commands as the Python prototype.
//! **Not on the verdict path.** No Python runtime is invoked.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

use crate::tools::failure_store::{self, FailureStore};
use crate::tools::json::Json;
use crate::tools::measurement_util::{self, py_float_repr, PValue};
use crate::tools::sha256;

pub const SCHEMA_EXPORT: &str = "tekmerion.failure-memory/v1";
pub const SCHEMA_QUERY: &str = "tekmerion.failure-memory-query/v1";
pub const SCHEMA_PROMPT: &str = "tekmerion.failure-memory-prompt/v1";
pub const DEFAULT_EXPORT_DIR: &str = "research/failure-memory";
const RESERVE_FILES: &[&str] = &[
    "research/axis-a/sealed-reserve.json",
    "research/axis-a/sealed-reserve-v1.json",
    "research/axis-a/sealed-reserve-v2.json",
    "research/axis-a/sealed-reserve-v3.json",
];
const ALLOWLIST_REL: &str = "research/sealed/sealed-clean/allowlist.json";
const LINEAR_CERT_REL: &str = "src/tools/arith_derive/linear_certificate.rs";
const PROHIBITED_PATH_FRAGMENTS: &[&str] = &[
    ".bench/s2n-bignum/",
    ".bench/ml_files",
    ".bench/toplevel-thms",
    "/proofs/",
    "proofs/",
    "proof-consultations.jsonl",
];
const PROHIBITED_TERM_FIELDS: &[&str] = &[
    "prohibited_module_names",
    "prohibited_module_prefixes",
    "prohibited_file_names",
    "prohibited_environment_tokens",
    "prohibited_plugin_tokens",
];
const LIMITS: &[&str] = &[
    "read-only advisory export; no exclusion authority is created",
    "negative knowledge with empirical authority contributes scheduling_weight only",
    "no proof tree, .bench artifact or human proof file is read",
    "filtered records are dropped in full; generic reasons only, never the matched value",
    "deterministic output; contains no timestamp or machine path",
];

fn repo_root() -> PathBuf {
    std::env::var_os("TEKMERION_REPO_ROOT")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")))
}

fn to_py_str(value: Option<&PValue>, default: &str) -> String {
    match value {
        None => default.to_string(),
        Some(PValue::Null) => "None".to_string(),
        Some(PValue::Bool(true)) => "True".to_string(),
        Some(PValue::Bool(false)) => "False".to_string(),
        Some(PValue::Int(number)) => number.to_string(),
        Some(PValue::UInt(number)) => number.to_string(),
        Some(PValue::Float(number)) => py_float_repr(*number),
        Some(PValue::Str(text)) => text.clone(),
        Some(PValue::Arr(_)) | Some(PValue::Obj(_)) => "None".to_string(),
    }
}

fn p_str<'a>(value: &'a PValue, key: &str, default: &'a str) -> &'a str {
    value.get_str(key).unwrap_or(default)
}

fn p_i64(value: &PValue, key: &str) -> Option<i64> {
    value.get_i64(key)
}

fn read_json_object(path: &Path, label: &str) -> Result<PValue, String> {
    let bytes = fs::read(path).map_err(|_| format!("cannot read JSON input {label}: OSError"))?;
    let text = std::str::from_utf8(&bytes)
        .map_err(|_| format!("cannot read JSON input {label}: UnicodeDecodeError"))?;
    let value = measurement_util::read_json_str_py(text)
        .map_err(|_| format!("cannot read JSON input {label}: JSONDecodeError"))?;
    if value.as_obj().is_none() {
        return Err(format!("JSON input is not an object: {label}"));
    }
    Ok(value)
}

fn relative_label(repo: &Path, path: &Path) -> String {
    let repo_resolved = fs::canonicalize(repo).unwrap_or_else(|_| measurement_util::abs_norm(repo));
    let path_resolved = fs::canonicalize(path).unwrap_or_else(|_| measurement_util::abs_norm(path));
    match path_resolved.strip_prefix(&repo_resolved) {
        Ok(rel) => rel.to_string_lossy().replace('\\', "/"),
        Err(_) => "<external-store>".to_string(),
    }
}

fn sha256_file_checked(path: &Path) -> Result<String, String> {
    sha256::hex_file(path)
}

pub struct ProtectedTargets {
    pub ids: BTreeSet<String>,
    pub sources: Vec<PValue>,
}

pub fn load_protected_target_ids(repo: &Path) -> Result<ProtectedTargets, String> {
    let mut ids = BTreeSet::new();
    let mut sources = Vec::new();
    let mut active_present = false;
    for rel in RESERVE_FILES {
        let path = repo.join(rel);
        if !path.is_file() {
            sources.push(PValue::Obj(vec![
                ("path".into(), PValue::str(*rel)),
                ("present".into(), PValue::Bool(false)),
                ("task_count".into(), PValue::Int(0)),
                ("sha256".into(), PValue::Null),
            ]));
            continue;
        }
        let body = read_json_object(
            &path,
            &path
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or(rel)
                .to_string(),
        )?;
        let Some(tasks_val) = body.get("tasks") else {
            return Err(format!("reserve manifest has malformed tasks: {rel}"));
        };
        let Some(tasks) = tasks_val.as_arr() else {
            return Err(format!("reserve manifest has malformed tasks: {rel}"));
        };
        for task in tasks {
            let Some(text) = task.as_str() else {
                return Err(format!("reserve manifest has malformed tasks: {rel}"));
            };
            if text.trim().is_empty() {
                return Err(format!("reserve manifest has malformed tasks: {rel}"));
            }
            ids.insert(text.trim().to_string());
        }
        if *rel == RESERVE_FILES[0] {
            active_present = true;
        }
        sources.push(PValue::Obj(vec![
            ("path".into(), PValue::str(*rel)),
            ("present".into(), PValue::Bool(true)),
            ("task_count".into(), PValue::Int(tasks.len() as i64)),
            ("sha256".into(), PValue::str(sha256_file_checked(&path)?)),
        ]));
    }
    if !active_present {
        return Err(format!(
            "active protected reserve manifest missing: {}",
            RESERVE_FILES[0]
        ));
    }
    Ok(ProtectedTargets { ids, sources })
}

pub struct ProhibitedTerms {
    pub terms: Vec<String>,
    pub source: PValue,
}

pub fn load_prohibited_terms(repo: &Path) -> Result<ProhibitedTerms, String> {
    let path = repo.join(ALLOWLIST_REL);
    if !path.is_file() {
        return Err(format!("sealed-clean allowlist missing: {ALLOWLIST_REL}"));
    }
    let body = read_json_object(
        &path,
        &path
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("allowlist.json")
            .to_string(),
    )?;
    let mut terms: BTreeSet<String> = BTreeSet::new();
    let mut field_counts: Vec<(String, PValue)> = Vec::new();
    for field in PROHIBITED_TERM_FIELDS {
        let Some(values) = body.get(field) else {
            continue;
        };
        if values.is_null() {
            continue;
        }
        let Some(items) = values.as_arr() else {
            return Err(format!("allowlist field {field} is malformed"));
        };
        for item in items {
            let Some(text) = item.as_str() else {
                return Err(format!("allowlist field {field} is malformed"));
            };
            if text.is_empty() {
                return Err(format!("allowlist field {field} is malformed"));
            }
            terms.insert(text.to_string());
        }
        field_counts.push((field.to_string(), PValue::Int(items.len() as i64)));
    }
    for fragment in PROHIBITED_PATH_FRAGMENTS {
        terms.insert((*fragment).to_string());
    }
    let mut ordered: Vec<String> = terms.into_iter().collect();
    ordered.sort_by(|a, b| (a.to_lowercase(), a.clone()).cmp(&(b.to_lowercase(), b.clone())));
    let source = PValue::Obj(vec![
        ("path".into(), PValue::str(ALLOWLIST_REL)),
        ("sha256".into(), PValue::str(sha256_file_checked(&path)?)),
        ("by_field".into(), PValue::Obj(field_counts)),
        (
            "path_fragment_count".into(),
            PValue::Int(PROHIBITED_PATH_FRAGMENTS.len() as i64),
        ),
        (
            "total_unique_terms".into(),
            PValue::Int(ordered.len() as i64),
        ),
    ]);
    Ok(ProhibitedTerms {
        terms: ordered,
        source,
    })
}

pub fn load_linear_obstruction_classes(repo: &Path) -> Result<PValue, String> {
    let path = repo.join(LINEAR_CERT_REL);
    if !path.is_file() {
        return Ok(PValue::Obj(vec![
            ("source".into(), PValue::str(LINEAR_CERT_REL)),
            ("available".into(), PValue::Bool(false)),
            ("sha256".into(), PValue::Null),
            ("variants".into(), PValue::Arr(Vec::new())),
            ("variant_count".into(), PValue::Int(0)),
            (
                "note".into(),
                PValue::str("source absent; no classes inferred"),
            ),
        ]));
    }
    let text = fs::read_to_string(&path)
        .map_err(|error| format!("cannot read {}: {error}", path.display()))?;
    let variants = parse_obstruction_variants(&text);
    Ok(PValue::Obj(vec![
        ("source".into(), PValue::str(LINEAR_CERT_REL)),
        ("available".into(), PValue::Bool(!variants.is_empty())),
        ("sha256".into(), PValue::str(sha256_file_checked(&path)?)),
        (
            "variants".into(),
            PValue::Arr(variants.iter().map(|item| PValue::str(item)).collect()),
        ),
        ("variant_count".into(), PValue::Int(variants.len() as i64)),
        (
            "note".into(),
            PValue::str("names parsed from the enum declaration; no semantic inference"),
        ),
    ]))
}

fn parse_obstruction_variants(text: &str) -> Vec<String> {
    let needle = "ObstructionClass";
    let mut search = 0usize;
    let mut enum_body: Option<&str> = None;
    while let Some(pos) = text[search..].find(needle) {
        let abs = search + pos;
        let before = &text[..abs];
        let trimmed_before = before.trim_end();
        let has_pub_enum = trimmed_before.ends_with("enum")
            && trimmed_before[..trimmed_before.len().saturating_sub(4)]
                .trim_end()
                .ends_with("pub");
        if has_pub_enum {
            let after = &text[abs + needle.len()..];
            let after_trim = after.trim_start();
            if let Some(rest) = after_trim.strip_prefix('{') {
                if let Some(end) = rest.find("\n}") {
                    enum_body = Some(&rest[..end]);
                    break;
                }
            }
        }
        search = abs + needle.len();
    }
    let Some(body) = enum_body else {
        return Vec::new();
    };
    let mut variants = Vec::new();
    for line in body.split('\n') {
        let mut chars = line.chars();
        let mut prefix_ok = true;
        for _ in 0..4 {
            match chars.next() {
                Some(ch) if ch.is_whitespace() => {}
                _ => {
                    prefix_ok = false;
                    break;
                }
            }
        }
        if !prefix_ok {
            continue;
        }
        let rest: String = chars.collect();
        let candidate = rest.trim_end();
        let Some(comma_pos) = candidate.find(',') else {
            continue;
        };
        let name = candidate[..comma_pos].trim_end();
        let mut name_chars = name.chars();
        let Some(first) = name_chars.next() else {
            continue;
        };
        if !first.is_ascii_uppercase() {
            continue;
        }
        if name_chars.all(|ch| ch.is_ascii_alphanumeric() || ch == '_') {
            variants.push(name.to_string());
        }
    }
    variants
}

pub struct LeakageFilter {
    pub protected_lower: Vec<String>,
    pub terms_lower: Vec<String>,
    pub protected_count: usize,
    pub term_count: usize,
}

impl LeakageFilter {
    pub fn new(protected_ids: &BTreeSet<String>, prohibited_terms: &[String]) -> Self {
        let mut protected: Vec<String> = protected_ids
            .iter()
            .filter(|item| !item.is_empty())
            .map(|item| item.to_lowercase())
            .collect();
        protected.sort();
        protected.dedup();
        let mut terms: Vec<String> = prohibited_terms
            .iter()
            .filter(|item| !item.is_empty())
            .map(|item| item.to_lowercase())
            .collect();
        terms.sort();
        terms.dedup();
        LeakageFilter {
            protected_count: protected.len(),
            term_count: terms.len(),
            protected_lower: protected,
            terms_lower: terms,
        }
    }

    pub fn reasons_for_string(&self, value: &str) -> Vec<String> {
        let lowered = value.to_lowercase();
        let mut reasons = Vec::new();
        if self
            .protected_lower
            .iter()
            .any(|target| lowered.contains(target))
        {
            reasons.push("protected-target-hint".to_string());
        }
        if self.terms_lower.iter().any(|term| lowered.contains(term)) {
            reasons.push("prohibited-term".to_string());
        }
        reasons
    }

    pub fn reasons_for_value(&self, value: &PValue) -> Vec<String> {
        let mut found: BTreeSet<String> = BTreeSet::new();
        self.collect_value(value, &mut found);
        found.into_iter().collect()
    }

    fn collect_value(&self, value: &PValue, found: &mut BTreeSet<String>) {
        match value {
            PValue::Str(text) => {
                for reason in self.reasons_for_string(text) {
                    found.insert(reason);
                }
            }
            PValue::Obj(members) => {
                for (key, item) in members {
                    for reason in self.reasons_for_string(key) {
                        found.insert(reason);
                    }
                    self.collect_value(item, found);
                }
            }
            PValue::Arr(items) => {
                for item in items {
                    self.collect_value(item, found);
                }
            }
            PValue::Null
            | PValue::Bool(_)
            | PValue::Int(_)
            | PValue::UInt(_)
            | PValue::Float(_) => {}
        }
    }
}

fn sanitise_prompt_text(value: &str) -> String {
    value
        .replace(['\r', '\n'], " ")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

pub fn build_export(repo_root: &Path, store_root: Option<&Path>) -> Result<PValue, String> {
    let repo =
        fs::canonicalize(repo_root).unwrap_or_else(|_| measurement_util::abs_norm(repo_root));
    let store_path = store_root
        .map(PathBuf::from)
        .unwrap_or_else(|| repo.join("research/failures"));
    if !store_path.is_dir() {
        return Err(format!(
            "failure store directory missing: {}",
            relative_label(&repo, &store_path)
        ));
    }

    let protected = load_protected_target_ids(&repo)?;
    let prohibited = load_prohibited_terms(&repo)?;
    let linear_classes = load_linear_obstruction_classes(&repo)?;
    let leak_filter = LeakageFilter::new(&protected.ids, &prohibited.terms);

    let store = FailureStore::new(&store_path, Some(repo.clone()));
    let problems = store.verify();
    if !problems.is_empty() {
        let joined = problems
            .iter()
            .take(3)
            .map(|item| item.as_str())
            .collect::<Vec<_>>()
            .join("; ");
        return Err(format!("failure store verification failed: {joined}"));
    }
    let events = store
        .events()
        .map_err(|error| format!("failure store verification raised: {}", error.0))?;
    let negative = store
        .negative()
        .map_err(|error| format!("failure store verification raised: {}", error.0))?;
    let index = store
        .index()
        .map_err(|error| format!("failure store verification raised: {}", error.0))?;
    let index_value = PValue::from_json(&index);
    let index_counts = index_value
        .get("counts")
        .cloned()
        .unwrap_or_else(|| PValue::Obj(Vec::new()));

    let mut dropped_events = 0i64;
    let mut dropped_dead_ends = 0i64;
    let mut dropped_reasons: BTreeMap<String, i64> = BTreeMap::new();
    let mut exported_events: Vec<PValue> = Vec::new();
    let mut task_by_event: BTreeMap<String, Vec<String>> = BTreeMap::new();

    for (event_id, event_json) in &events {
        let event = PValue::from_json(event_json);
        let outcome = event.get("outcome").cloned().unwrap_or(PValue::Null);
        let derived = failure_store::classify(event_json.get("outcome").unwrap_or(&Json::Null))
            .map_err(|error| format!("failure store verification raised: {}", error.0))?;
        let _ = outcome;
        let attempt_text = to_py_str(event.get("attempt"), "");
        let mut tasks_set: BTreeSet<String> = BTreeSet::new();
        let first = attempt_text
            .split_once('/')
            .map(|(left, _)| left)
            .unwrap_or(&attempt_text)
            .trim();
        if !first.is_empty() {
            tasks_set.insert(first.to_string());
        }
        let tasks: Vec<String> = tasks_set.into_iter().collect();
        let superseded_by: Vec<PValue> = event
            .get("superseded_by")
            .and_then(PValue::as_arr)
            .map(|items| {
                let mut values: Vec<String> = items
                    .iter()
                    .filter_map(|item| item.as_str().map(str::to_string))
                    .collect();
                values.sort();
                values.into_iter().map(PValue::str).collect()
            })
            .unwrap_or_default();
        let row = PValue::Obj(vec![
            ("id".into(), PValue::str(event_id)),
            ("attempt".into(), PValue::str(attempt_text)),
            (
                "obligation".into(),
                PValue::str(to_py_str(event.get("obligation"), "")),
            ),
            (
                "context".into(),
                PValue::str(to_py_str(event.get("context"), "")),
            ),
            (
                "outcome_type".into(),
                PValue::str(to_py_str(outcome.get("type"), "")),
            ),
            ("kind".into(), PValue::str(derived.kind)),
            ("epistemic_category".into(), PValue::str(derived.category)),
            (
                "logical_invalidity".into(),
                PValue::Bool(derived.logical_invalidity),
            ),
            (
                "effective_status".into(),
                PValue::str(p_str(&event, "effective_status", "current")),
            ),
            ("superseded_by".into(), PValue::Arr(superseded_by)),
            (
                "tasks".into(),
                PValue::Arr(tasks.iter().map(|item| PValue::str(item)).collect()),
            ),
        ]);
        let reasons = leak_filter.reasons_for_value(&row);
        if !reasons.is_empty() {
            dropped_events += 1;
            for reason in reasons {
                *dropped_reasons.entry(reason).or_insert(0) += 1;
            }
            continue;
        }
        exported_events.push(row);
        task_by_event.insert(event_id.clone(), tasks);
    }

    let mut exported_dead_ends: Vec<PValue> = Vec::new();
    for (entry_id, entry_json) in &negative {
        let entry = PValue::from_json(entry_json);
        let domain = p_str(&entry, "domain", "").to_string();
        let (may_exclude, excluding) = store
            .may_exclude(&domain)
            .map_err(|error| format!("failure store verification raised: {}", error.0))?;
        let mut tasks: BTreeSet<String> = BTreeSet::new();
        if let Some(events_arr) = entry.get("events").and_then(PValue::as_arr) {
            for event_id in events_arr {
                if let Some(id) = event_id.as_str() {
                    if let Some(found) = task_by_event.get(id) {
                        for task in found {
                            tasks.insert(task.clone());
                        }
                    }
                }
            }
        }
        let mut evidence = Vec::new();
        if let Some(items) = entry.get("evidence").and_then(PValue::as_arr) {
            for item in items {
                if item.as_obj().is_some() {
                    evidence.push(PValue::Obj(vec![
                        (
                            "source".into(),
                            PValue::str(to_py_str(item.get("source"), "")),
                        ),
                        (
                            "detail".into(),
                            PValue::str(to_py_str(item.get("detail"), "")),
                        ),
                    ]));
                }
            }
        }
        let mut events_sorted: Vec<String> = entry
            .get("events")
            .and_then(PValue::as_arr)
            .map(|items| {
                items
                    .iter()
                    .filter_map(|item| item.as_str().map(str::to_string))
                    .collect()
            })
            .unwrap_or_default();
        events_sorted.sort();
        let authority = p_str(&entry, "authority", "");
        let exclusion_authority = if authority == "certified_impossibility" {
            "domain_exclusion_with_validated_refutation"
        } else {
            "scheduling_weight_only"
        };
        let row = PValue::Obj(vec![
            ("id".into(), PValue::str(entry_id)),
            ("kind".into(), PValue::str(p_str(&entry, "kind", ""))),
            ("authority".into(), PValue::str(authority)),
            ("domain".into(), PValue::str(&domain)),
            (
                "statement".into(),
                PValue::str(p_str(&entry, "statement", "")),
            ),
            (
                "attempts".into(),
                PValue::Int(p_i64(&entry, "attempts").unwrap_or(0)),
            ),
            (
                "scheduling_weight".into(),
                PValue::Int(p_i64(&entry, "scheduling_weight").unwrap_or(0)),
            ),
            ("may_exclude".into(), PValue::Bool(may_exclude)),
            (
                "excluding_entry".into(),
                excluding.map(PValue::str).unwrap_or(PValue::Null),
            ),
            (
                "exclusion_authority".into(),
                PValue::str(exclusion_authority),
            ),
            (
                "events".into(),
                PValue::Arr(events_sorted.iter().map(PValue::str).collect()),
            ),
            (
                "tasks".into(),
                PValue::Arr(tasks.iter().map(PValue::str).collect()),
            ),
            ("evidence".into(), PValue::Arr(evidence)),
            (
                "source_record".into(),
                PValue::str(format!("research/failures/negative/{entry_id}.json")),
            ),
        ]);
        let reasons = leak_filter.reasons_for_value(&row);
        if !reasons.is_empty() {
            dropped_dead_ends += 1;
            for reason in reasons {
                *dropped_reasons.entry(reason).or_insert(0) += 1;
            }
            continue;
        }
        exported_dead_ends.push(row);
    }

    struct ClassBucket {
        failure_event_count: i64,
        negative_knowledge_count: i64,
        epistemic_categories: BTreeSet<String>,
        record_ids: BTreeSet<String>,
        tasks: BTreeSet<String>,
    }
    let mut classes: BTreeMap<String, ClassBucket> = BTreeMap::new();
    for row in &exported_events {
        let kind = row.get_str("kind").unwrap_or("").to_string();
        let bucket = classes.entry(kind).or_insert_with(|| ClassBucket {
            failure_event_count: 0,
            negative_knowledge_count: 0,
            epistemic_categories: BTreeSet::new(),
            record_ids: BTreeSet::new(),
            tasks: BTreeSet::new(),
        });
        bucket.failure_event_count += 1;
        if let Some(category) = row.get_str("epistemic_category") {
            bucket.epistemic_categories.insert(category.to_string());
        }
        if let Some(id) = row.get_str("id") {
            bucket.record_ids.insert(id.to_string());
        }
        if let Some(tasks) = row.get("tasks").and_then(PValue::as_arr) {
            for task in tasks {
                if let Some(text) = task.as_str() {
                    bucket.tasks.insert(text.to_string());
                }
            }
        }
    }
    for row in &exported_dead_ends {
        let kind = row.get_str("kind").unwrap_or("").to_string();
        let bucket = classes.entry(kind).or_insert_with(|| ClassBucket {
            failure_event_count: 0,
            negative_knowledge_count: 0,
            epistemic_categories: BTreeSet::new(),
            record_ids: BTreeSet::new(),
            tasks: BTreeSet::new(),
        });
        bucket.negative_knowledge_count += 1;
        if let Some(id) = row.get_str("id") {
            bucket.record_ids.insert(id.to_string());
        }
        if let Some(tasks) = row.get("tasks").and_then(PValue::as_arr) {
            for task in tasks {
                if let Some(text) = task.as_str() {
                    bucket.tasks.insert(text.to_string());
                }
            }
        }
    }
    let mut obstruction_rows = Vec::new();
    for (name, bucket) in &classes {
        obstruction_rows.push(PValue::Obj(vec![
            ("class".into(), PValue::str(name)),
            (
                "failure_event_count".into(),
                PValue::Int(bucket.failure_event_count),
            ),
            (
                "negative_knowledge_count".into(),
                PValue::Int(bucket.negative_knowledge_count),
            ),
            (
                "epistemic_categories".into(),
                PValue::Arr(
                    bucket
                        .epistemic_categories
                        .iter()
                        .map(PValue::str)
                        .collect(),
                ),
            ),
            (
                "record_ids".into(),
                PValue::Arr(bucket.record_ids.iter().map(PValue::str).collect()),
            ),
            (
                "tasks".into(),
                PValue::Arr(bucket.tasks.iter().map(PValue::str).collect()),
            ),
        ]));
    }
    let linear_variant_count = linear_classes.get_i64("variant_count").unwrap_or(0);
    let dropped_reasons_value = PValue::Obj(
        dropped_reasons
            .iter()
            .map(|(key, value)| (key.clone(), PValue::Int(*value)))
            .collect(),
    );
    let mut export = PValue::Obj(vec![
        ("schema".into(), PValue::str(SCHEMA_EXPORT)),
        ("generated_by".into(), PValue::str("tools/failure_memory.py")),
        (
            "store".into(),
            PValue::Obj(vec![
                ("path".into(), PValue::str(relative_label(&repo, &store_path))),
                ("verified".into(), PValue::Bool(true)),
                ("counts".into(), index_counts.clone()),
            ]),
        ),
        (
            "inputs".into(),
            PValue::Obj(vec![
                (
                    "protected_reserve_manifests".into(),
                    PValue::Arr(protected.sources),
                ),
                ("prohibited_terms_source".into(), prohibited.source),
                (
                    "linear_certificate_obstruction_classes".into(),
                    linear_classes.clone(),
                ),
            ]),
        ),
        (
            "counts".into(),
            PValue::Obj(vec![
                (
                    "store_events".into(),
                    index_counts.get("events").cloned().unwrap_or(PValue::Int(0)),
                ),
                (
                    "store_diagnoses".into(),
                    index_counts
                        .get("diagnoses")
                        .cloned()
                        .unwrap_or(PValue::Int(0)),
                ),
                (
                    "store_links".into(),
                    index_counts.get("links").cloned().unwrap_or(PValue::Int(0)),
                ),
                (
                    "store_negative_knowledge".into(),
                    index_counts
                        .get("negative_knowledge")
                        .cloned()
                        .unwrap_or(PValue::Int(0)),
                ),
                (
                    "exported_failure_events".into(),
                    PValue::Int(exported_events.len() as i64),
                ),
                (
                    "exported_known_dead_ends".into(),
                    PValue::Int(exported_dead_ends.len() as i64),
                ),
                (
                    "failure_store_obstruction_classes".into(),
                    PValue::Int(obstruction_rows.len() as i64),
                ),
                (
                    "linear_certificate_obstruction_classes".into(),
                    PValue::Int(linear_variant_count),
                ),
                ("dropped_events".into(), PValue::Int(dropped_events)),
                (
                    "dropped_known_dead_ends".into(),
                    PValue::Int(dropped_dead_ends),
                ),
                (
                    "dropped_records".into(),
                    PValue::Int(dropped_events + dropped_dead_ends),
                ),
            ]),
        ),
        (
            "filter".into(),
            PValue::Obj(vec![
                (
                    "policy".into(),
                    PValue::str(
                        "drop the whole record when any exported string contains a protected reserve target id or a prohibited term; post-scan the full JSON and prompt text fail-closed",
                    ),
                ),
                (
                    "protected_target_count".into(),
                    PValue::Int(leak_filter.protected_count as i64),
                ),
                (
                    "prohibited_term_count".into(),
                    PValue::Int(leak_filter.term_count as i64),
                ),
                ("dropped_events".into(), PValue::Int(dropped_events)),
                (
                    "dropped_known_dead_ends".into(),
                    PValue::Int(dropped_dead_ends),
                ),
                ("dropped_reasons".into(), dropped_reasons_value),
            ]),
        ),
        (
            "obstruction_classes".into(),
            PValue::Obj(vec![
                ("failure_store".into(), PValue::Arr(obstruction_rows)),
                ("linear_certificate".into(), linear_classes),
            ]),
        ),
        ("known_dead_ends".into(), PValue::Arr(exported_dead_ends)),
        ("failure_events".into(), PValue::Arr(exported_events)),
        (
            "limits".into(),
            PValue::Arr(LIMITS.iter().map(|item| PValue::str(*item)).collect()),
        ),
    ]);

    let prompt_text = render_prompt(&export);
    export.set(
        "prompt",
        PValue::Obj(vec![
            ("schema".into(), PValue::str(SCHEMA_PROMPT)),
            ("format".into(), PValue::str("text/plain")),
            ("text".into(), PValue::str(&prompt_text)),
        ]),
    );

    let export_text = canonical_text_json(&export);
    for (label, text) in [
        ("json", export_text.as_str()),
        ("prompt", prompt_text.as_str()),
    ] {
        let reasons = leak_filter.reasons_for_string(text);
        if !reasons.is_empty() {
            return Err(format!(
                "post-export leakage scan refused {label}: {}",
                reasons.join(",")
            ));
        }
    }
    Ok(export)
}

pub fn canonical_text_json(document: &PValue) -> String {
    format!("{}\n", document.dumps_pretty(2, true, true))
}

pub fn render_prompt(export: &PValue) -> String {
    let mut lines: Vec<String> = Vec::new();
    lines.push("Tekmerion failure memory (deterministic, advisory only)".to_string());
    let verified = export
        .get("store")
        .and_then(|store| store.get("verified"))
        .and_then(PValue::as_bool)
        .unwrap_or(false);
    lines.push(format!(
        "source: research/failures verified={}; generated_by=tools/failure_memory.py",
        if verified { "true" } else { "false" }
    ));
    let counts = export.get("counts");
    let count_i64 = |key: &str| -> i64 { counts.and_then(|value| value.get_i64(key)).unwrap_or(0) };
    lines.push(format!(
        "counts: events={} dead_ends={} obstruction_classes={}",
        count_i64("exported_failure_events"),
        count_i64("exported_known_dead_ends"),
        count_i64("failure_store_obstruction_classes")
    ));
    lines.push(String::new());
    lines.push("Known dead ends (negative knowledge; never a proof refutation):".to_string());
    let dead_ends = export
        .get("known_dead_ends")
        .and_then(PValue::as_arr)
        .unwrap_or(&[]);
    if dead_ends.is_empty() {
        lines.push("- none".to_string());
    }
    for row in dead_ends {
        let may_exclude = row.get_bool("may_exclude").unwrap_or(false);
        lines.push(format!(
            "- id={} kind={} authority={} weight={} attempts={} may_exclude={}",
            row.get_str("id").unwrap_or(""),
            row.get_str("kind").unwrap_or(""),
            row.get_str("authority").unwrap_or(""),
            row.get_i64("scheduling_weight").unwrap_or(0),
            row.get_i64("attempts").unwrap_or(0),
            if may_exclude { "true" } else { "false" }
        ));
        lines.push(format!(
            "  domain: {}",
            sanitise_prompt_text(row.get_str("domain").unwrap_or(""))
        ));
        lines.push(format!(
            "  statement: {}",
            sanitise_prompt_text(row.get_str("statement").unwrap_or(""))
        ));
        let tasks = row
            .get("tasks")
            .and_then(PValue::as_arr)
            .map(|items| {
                items
                    .iter()
                    .filter_map(|item| item.as_str())
                    .collect::<Vec<_>>()
                    .join(", ")
            })
            .unwrap_or_default();
        if !tasks.is_empty() {
            lines.push(format!("  tasks: {tasks}"));
        }
        let events = row
            .get("events")
            .and_then(PValue::as_arr)
            .map(|items| {
                items
                    .iter()
                    .filter_map(|item| item.as_str())
                    .collect::<Vec<_>>()
                    .join(", ")
            })
            .unwrap_or_default();
        if !events.is_empty() {
            lines.push(format!("  events: {events}"));
        }
    }
    lines.push(String::new());
    lines.push("Obstruction classes observed in the failure store:".to_string());
    let store_classes = export
        .get("obstruction_classes")
        .and_then(|value| value.get("failure_store"))
        .and_then(PValue::as_arr)
        .unwrap_or(&[]);
    if store_classes.is_empty() {
        lines.push("- none".to_string());
    }
    for row in store_classes {
        let categories = row
            .get("epistemic_categories")
            .and_then(PValue::as_arr)
            .map(|items| {
                items
                    .iter()
                    .filter_map(|item| item.as_str())
                    .collect::<Vec<_>>()
                    .join(",")
            })
            .unwrap_or_default();
        lines.push(format!(
            "- class={} events={} dead_ends={} categories={}",
            row.get_str("class").unwrap_or(""),
            row.get_i64("failure_event_count").unwrap_or(0),
            row.get_i64("negative_knowledge_count").unwrap_or(0),
            if categories.is_empty() {
                "none".to_string()
            } else {
                categories
            }
        ));
    }
    let linear = export
        .get("obstruction_classes")
        .and_then(|value| value.get("linear_certificate"));
    let linear_source = linear
        .and_then(|value| value.get_str("source"))
        .unwrap_or("");
    let variants = linear
        .and_then(|value| value.get("variants"))
        .and_then(PValue::as_arr)
        .map(|items| {
            items
                .iter()
                .filter_map(|item| item.as_str())
                .collect::<Vec<_>>()
                .join(", ")
        })
        .unwrap_or_default();
    lines.push(String::new());
    lines.push(format!(
        "Linear-certificate obstruction classes ({}): {}",
        linear_source,
        if variants.is_empty() {
            "unavailable".to_string()
        } else {
            variants
        }
    ));
    lines.push(String::new());
    lines.push("Failure events (never a refutation unless logical_invalidity=true):".to_string());
    let failure_events = export
        .get("failure_events")
        .and_then(PValue::as_arr)
        .unwrap_or(&[]);
    if failure_events.is_empty() {
        lines.push("- none".to_string());
    }
    for row in failure_events {
        let mut status = row.get_str("effective_status").unwrap_or("").to_string();
        let superseded = row
            .get("superseded_by")
            .and_then(PValue::as_arr)
            .map(|items| {
                items
                    .iter()
                    .filter_map(|item| item.as_str())
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default();
        if !superseded.is_empty() {
            status.push_str(" by ");
            status.push_str(&superseded.join(","));
        }
        let logical_invalidity = row.get_bool("logical_invalidity").unwrap_or(false);
        lines.push(format!(
            "- id={} outcome={} kind={} category={} logical_invalidity={} status={}",
            row.get_str("id").unwrap_or(""),
            row.get_str("outcome_type").unwrap_or(""),
            row.get_str("kind").unwrap_or(""),
            row.get_str("epistemic_category").unwrap_or(""),
            if logical_invalidity { "true" } else { "false" },
            status
        ));
        lines.push(format!(
            "  attempt: {}",
            sanitise_prompt_text(row.get_str("attempt").unwrap_or(""))
        ));
        lines.push(format!(
            "  obligation: {}",
            sanitise_prompt_text(row.get_str("obligation").unwrap_or(""))
        ));
    }
    lines.push(String::new());
    let filter = export.get("filter");
    let dropped_reasons = filter
        .and_then(|value| value.get("dropped_reasons"))
        .cloned()
        .unwrap_or_else(|| PValue::Obj(Vec::new()));
    lines.push(format!(
        "Filter: protected_targets={} prohibited_terms={} dropped_records={} reasons={}",
        filter
            .and_then(|value| value.get_i64("protected_target_count"))
            .unwrap_or(0),
        filter
            .and_then(|value| value.get_i64("prohibited_term_count"))
            .unwrap_or(0),
        filter
            .and_then(|value| value.get_i64("dropped_events"))
            .unwrap_or(0)
            + filter
                .and_then(|value| value.get_i64("dropped_known_dead_ends"))
                .unwrap_or(0),
        dropped_reasons.dumps_compact(true, true)
    ));
    let limits = export
        .get("limits")
        .and_then(PValue::as_arr)
        .map(|items| {
            items
                .iter()
                .filter_map(|item| item.as_str())
                .collect::<Vec<_>>()
                .join("; ")
        })
        .unwrap_or_default();
    lines.push(format!("Limits: {limits}"));
    format!("{}\n", lines.join("\n"))
}

pub fn query_document(
    export: &PValue,
    kind: Option<&str>,
    domain: Option<&str>,
    task: Option<&str>,
    event: Option<&str>,
    authority: Option<&str>,
) -> PValue {
    let kind_l = kind.map(|value| value.to_lowercase());
    let domain_l = domain.map(|value| value.to_lowercase());
    let task_l = task.map(|value| value.to_lowercase());
    let event_l = event.map(|value| value.to_lowercase());
    let authority_l = authority.map(|value| value.to_lowercase());

    let mut dead_ends: Vec<PValue> = Vec::new();
    for row in export
        .get("known_dead_ends")
        .and_then(PValue::as_arr)
        .unwrap_or(&[])
    {
        let row_kind = row.get_str("kind").unwrap_or("").to_string();
        let row_authority = row.get_str("authority").unwrap_or("").to_string();
        let row_domain = row.get_str("domain").unwrap_or("").to_string();
        let tasks_join = row
            .get("tasks")
            .and_then(PValue::as_arr)
            .map(|items| {
                items
                    .iter()
                    .filter_map(|item| item.as_str())
                    .collect::<Vec<_>>()
                    .join(" ")
            })
            .unwrap_or_default();
        let events_join = row
            .get("events")
            .and_then(PValue::as_arr)
            .map(|items| {
                items
                    .iter()
                    .filter_map(|item| item.as_str())
                    .collect::<Vec<_>>()
                    .join(" ")
            })
            .unwrap_or_default();
        let haystack = format!(
            "{} {} {} {} {} {} {}",
            row.get_str("id").unwrap_or(""),
            row_kind,
            row_authority,
            row_domain,
            row.get_str("statement").unwrap_or(""),
            tasks_join,
            events_join
        );
        if let Some(needle) = &kind_l {
            if &row_kind.to_lowercase() != needle {
                continue;
            }
        }
        if let Some(needle) = &authority_l {
            if &row_authority.to_lowercase() != needle {
                continue;
            }
        }
        if let Some(needle) = &domain_l {
            if !row_domain.to_lowercase().contains(needle) {
                continue;
            }
        }
        if let Some(needle) = &task_l {
            if !haystack.to_lowercase().contains(needle) {
                continue;
            }
        }
        if let Some(needle) = &event_l {
            let matched = row
                .get("events")
                .and_then(PValue::as_arr)
                .map(|items| {
                    items.iter().any(|item| {
                        item.as_str()
                            .map(|id| id.to_lowercase().starts_with(needle))
                            .unwrap_or(false)
                    })
                })
                .unwrap_or(false);
            if !matched {
                continue;
            }
        }
        dead_ends.push(row.clone());
    }

    let mut events: Vec<PValue> = Vec::new();
    for row in export
        .get("failure_events")
        .and_then(PValue::as_arr)
        .unwrap_or(&[])
    {
        let row_kind = row.get_str("kind").unwrap_or("").to_string();
        let haystack = format!(
            "{} {} {} {} {} {} {}",
            row.get_str("id").unwrap_or(""),
            row.get_str("attempt").unwrap_or(""),
            row.get_str("obligation").unwrap_or(""),
            row.get_str("context").unwrap_or(""),
            row_kind,
            row.get_str("epistemic_category").unwrap_or(""),
            row.get_str("outcome_type").unwrap_or("")
        );
        if let Some(needle) = &kind_l {
            if &row_kind.to_lowercase() != needle {
                continue;
            }
        }
        if authority_l.is_some() {
            continue;
        }
        if let Some(needle) = &domain_l {
            if !haystack.to_lowercase().contains(needle) {
                continue;
            }
        }
        if let Some(needle) = &task_l {
            if !haystack.to_lowercase().contains(needle) {
                continue;
            }
        }
        if let Some(needle) = &event_l {
            if !row
                .get_str("id")
                .unwrap_or("")
                .to_lowercase()
                .starts_with(needle)
            {
                continue;
            }
        }
        events.push(row.clone());
    }

    let all_classes = export
        .get("obstruction_classes")
        .and_then(|value| value.get("failure_store"))
        .and_then(PValue::as_arr)
        .unwrap_or(&[]);
    let classes: Vec<PValue> = if kind_l.is_some()
        || domain_l.is_some()
        || task_l.is_some()
        || event_l.is_some()
        || authority_l.is_some()
    {
        all_classes
            .iter()
            .filter(|row| {
                let class = row.get_str("class").unwrap_or("").to_lowercase();
                if let Some(needle) = &kind_l {
                    if &class != needle {
                        return false;
                    }
                }
                if let Some(needle) = &domain_l {
                    if !class.contains(needle) {
                        return false;
                    }
                }
                if let Some(needle) = &task_l {
                    let matched = row
                        .get("tasks")
                        .and_then(PValue::as_arr)
                        .map(|items| {
                            items.iter().any(|item| {
                                item.as_str()
                                    .map(|task| task.to_lowercase().contains(needle))
                                    .unwrap_or(false)
                            })
                        })
                        .unwrap_or(false);
                    if !matched {
                        return false;
                    }
                }
                true
            })
            .cloned()
            .collect()
    } else {
        all_classes.to_vec()
    };

    PValue::Obj(vec![
        ("schema".into(), PValue::str(SCHEMA_QUERY)),
        (
            "generated_by".into(),
            PValue::str("tools/failure_memory.py"),
        ),
        (
            "query".into(),
            PValue::Obj(vec![
                ("kind".into(), kind.map(PValue::str).unwrap_or(PValue::Null)),
                (
                    "domain".into(),
                    domain.map(PValue::str).unwrap_or(PValue::Null),
                ),
                ("task".into(), task.map(PValue::str).unwrap_or(PValue::Null)),
                (
                    "event".into(),
                    event.map(PValue::str).unwrap_or(PValue::Null),
                ),
                (
                    "authority".into(),
                    authority.map(PValue::str).unwrap_or(PValue::Null),
                ),
            ]),
        ),
        (
            "counts".into(),
            PValue::Obj(vec![
                (
                    "known_dead_ends".into(),
                    PValue::Int(dead_ends.len() as i64),
                ),
                ("failure_events".into(), PValue::Int(events.len() as i64)),
                (
                    "obstruction_classes".into(),
                    PValue::Int(classes.len() as i64),
                ),
            ]),
        ),
        ("known_dead_ends".into(), PValue::Arr(dead_ends)),
        ("failure_events".into(), PValue::Arr(events)),
        ("obstruction_classes".into(), PValue::Arr(classes)),
        (
            "linear_certificate_obstruction_classes".into(),
            export
                .get("obstruction_classes")
                .and_then(|value| value.get("linear_certificate"))
                .cloned()
                .unwrap_or(PValue::Null),
        ),
        (
            "filter".into(),
            export.get("filter").cloned().unwrap_or(PValue::Null),
        ),
        (
            "limits".into(),
            export.get("limits").cloned().unwrap_or(PValue::Null),
        ),
    ])
}

fn write_export_files(out_dir: &Path, export: &PValue) -> Result<(PathBuf, PathBuf), String> {
    fs::create_dir_all(out_dir)
        .map_err(|error| format!("cannot create {}: {error}", out_dir.display()))?;
    let json_path = out_dir.join("export.json");
    let prompt_path = out_dir.join("prompt.txt");
    let json_text = canonical_text_json(export);
    let prompt_text = export
        .get("prompt")
        .and_then(|value| value.get_str("text"))
        .unwrap_or("")
        .to_string();
    fs::write(&json_path, json_text)
        .map_err(|error| format!("cannot write {}: {error}", json_path.display()))?;
    fs::write(&prompt_path, prompt_text)
        .map_err(|error| format!("cannot write {}: {error}", prompt_path.display()))?;
    Ok((json_path, prompt_path))
}

fn print_refused(error: &str) {
    eprintln!("failure_memory: refused: {error}");
}

struct Cli {
    repo: PathBuf,
    store_root: Option<PathBuf>,
    command: String,
    command_args: Vec<String>,
}

fn parse_cli(argv: &[String]) -> Result<Cli, String> {
    let mut repo: Option<PathBuf> = None;
    let mut store_root: Option<PathBuf> = None;
    let mut i = 0usize;
    let mut command: Option<String> = None;
    let mut command_args: Vec<String> = Vec::new();
    while i < argv.len() {
        let arg = &argv[i];
        if command.is_none() {
            if arg == "--repo" {
                let Some(value) = argv.get(i + 1) else {
                    return Err("argument --repo: expected one argument".to_string());
                };
                repo = Some(PathBuf::from(value));
                i += 2;
                continue;
            }
            if let Some(value) = arg.strip_prefix("--repo=") {
                repo = Some(PathBuf::from(value));
                i += 1;
                continue;
            }
            if arg == "--store-root" {
                let Some(value) = argv.get(i + 1) else {
                    return Err("argument --store-root: expected one argument".to_string());
                };
                store_root = Some(PathBuf::from(value));
                i += 2;
                continue;
            }
            if let Some(value) = arg.strip_prefix("--store-root=") {
                store_root = Some(PathBuf::from(value));
                i += 1;
                continue;
            }
            if arg.starts_with('-') {
                return Err(format!("unrecognized arguments: {arg}"));
            }
            command = Some(arg.clone());
            i += 1;
            continue;
        }
        command_args.push(arg.clone());
        i += 1;
    }
    let Some(command) = command else {
        return Err("the following arguments are required: command".to_string());
    };
    if !["export", "prompt", "query", "check"].contains(&command.as_str()) {
        return Err(format!("invalid choice: {command:?}"));
    }
    Ok(Cli {
        repo: repo.unwrap_or_else(repo_root),
        store_root,
        command,
        command_args,
    })
}

fn parse_command_flags(
    command: &str,
    args: &[String],
    value_opts: &[&str],
) -> Result<(Vec<(String, String)>, Vec<String>), String> {
    let mut values = Vec::new();
    let mut flags = Vec::new();
    let mut i = 0usize;
    while i < args.len() {
        let arg = &args[i];
        if let Some((name, value)) = arg.strip_prefix("--").and_then(|rest| rest.split_once('=')) {
            if value_opts.contains(&name) {
                values.push((name.to_string(), value.to_string()));
                i += 1;
                continue;
            }
            return Err(format!(
                "{command}: error: unrecognized argument --{name}={value}"
            ));
        }
        if let Some(name) = arg.strip_prefix("--") {
            if value_opts.contains(&name) {
                let Some(value) = args.get(i + 1) else {
                    return Err(format!(
                        "{command}: error: argument --{name}: expected one argument"
                    ));
                };
                values.push((name.to_string(), value.clone()));
                i += 2;
                continue;
            }
            return Err(format!("{command}: error: unrecognized argument --{name}"));
        }
        return Err(format!("{command}: error: unrecognized arguments: {arg}"));
    }
    Ok((values, flags))
}

fn get_opt<'a>(values: &'a [(String, String)], name: &str) -> Option<&'a str> {
    values
        .iter()
        .rev()
        .find(|(key, _)| key == name)
        .map(|(_, value)| value.as_str())
}

pub fn run_cli(argv: &[String]) -> i32 {
    let cli = match parse_cli(argv) {
        Ok(cli) => cli,
        Err(error) => {
            eprintln!("failure_memory: {error}");
            return 2;
        }
    };
    match cli.command.as_str() {
        "export" => {
            let (values, _) =
                match parse_command_flags("export", &cli.command_args, &["out", "format"]) {
                    Ok(parsed) => parsed,
                    Err(error) => {
                        eprintln!("{}", error);
                        return 2;
                    }
                };
            let format = get_opt(&values, "format").unwrap_or("json");
            if !["json", "prompt"].contains(&format) {
                eprintln!(
                    "export: error: argument --format: invalid choice: '{format}' (choose from 'json', 'prompt')"
                );
                return 2;
            }
            let out = get_opt(&values, "out");
            let export = match build_export(&cli.repo, cli.store_root.as_deref()) {
                Ok(export) => export,
                Err(error) => {
                    print_refused(&error);
                    return 2;
                }
            };
            if let Some(out_dir) = out {
                match write_export_files(Path::new(out_dir), &export) {
                    Ok((json_path, prompt_path)) => {
                        println!(
                            "failure_memory: wrote {} and {}",
                            json_path.display(),
                            prompt_path.display()
                        );
                    }
                    Err(error) => {
                        print_refused(&error);
                        return 2;
                    }
                }
            } else if format == "prompt" {
                print!(
                    "{}",
                    export
                        .get("prompt")
                        .and_then(|value| value.get_str("text"))
                        .unwrap_or("")
                );
            } else {
                print!("{}", canonical_text_json(&export));
            }
            0
        }
        "prompt" => {
            let (values, _) = match parse_command_flags(
                "prompt",
                &cli.command_args,
                &["kind", "domain", "task", "event", "authority"],
            ) {
                Ok(parsed) => parsed,
                Err(error) => {
                    eprintln!("{}", error);
                    return 2;
                }
            };
            let kind = get_opt(&values, "kind");
            let domain = get_opt(&values, "domain");
            let task = get_opt(&values, "task");
            let event = get_opt(&values, "event");
            let authority = get_opt(&values, "authority");
            let export = match build_export(&cli.repo, cli.store_root.as_deref()) {
                Ok(export) => export,
                Err(error) => {
                    print_refused(&error);
                    return 2;
                }
            };
            if kind.is_some()
                || domain.is_some()
                || task.is_some()
                || event.is_some()
                || authority.is_some()
            {
                let result = query_document(&export, kind, domain, task, event, authority);
                let filtered = PValue::Obj(vec![
                    ("schema".into(), PValue::str(SCHEMA_EXPORT)),
                    (
                        "store".into(),
                        export.get("store").cloned().unwrap_or(PValue::Null),
                    ),
                    (
                        "counts".into(),
                        export.get("counts").cloned().unwrap_or(PValue::Null),
                    ),
                    (
                        "filter".into(),
                        export.get("filter").cloned().unwrap_or(PValue::Null),
                    ),
                    (
                        "obstruction_classes".into(),
                        PValue::Obj(vec![
                            (
                                "failure_store".into(),
                                result
                                    .get("obstruction_classes")
                                    .cloned()
                                    .unwrap_or(PValue::Null),
                            ),
                            (
                                "linear_certificate".into(),
                                result
                                    .get("linear_certificate_obstruction_classes")
                                    .cloned()
                                    .unwrap_or(PValue::Null),
                            ),
                        ]),
                    ),
                    (
                        "known_dead_ends".into(),
                        result
                            .get("known_dead_ends")
                            .cloned()
                            .unwrap_or(PValue::Null),
                    ),
                    (
                        "failure_events".into(),
                        result
                            .get("failure_events")
                            .cloned()
                            .unwrap_or(PValue::Null),
                    ),
                    (
                        "limits".into(),
                        export.get("limits").cloned().unwrap_or(PValue::Null),
                    ),
                ]);
                print!("{}", render_prompt(&filtered));
            } else {
                print!(
                    "{}",
                    export
                        .get("prompt")
                        .and_then(|value| value.get_str("text"))
                        .unwrap_or("")
                );
            }
            0
        }
        "query" => {
            let (values, _) = match parse_command_flags(
                "query",
                &cli.command_args,
                &["kind", "domain", "task", "event", "authority"],
            ) {
                Ok(parsed) => parsed,
                Err(error) => {
                    eprintln!("{}", error);
                    return 2;
                }
            };
            let export = match build_export(&cli.repo, cli.store_root.as_deref()) {
                Ok(export) => export,
                Err(error) => {
                    print_refused(&error);
                    return 2;
                }
            };
            let result = query_document(
                &export,
                get_opt(&values, "kind"),
                get_opt(&values, "domain"),
                get_opt(&values, "task"),
                get_opt(&values, "event"),
                get_opt(&values, "authority"),
            );
            print!("{}", canonical_text_json(&result));
            0
        }
        "check" => {
            let (values, _) = match parse_command_flags("check", &cli.command_args, &["dir"]) {
                Ok(parsed) => parsed,
                Err(error) => {
                    eprintln!("{}", error);
                    return 2;
                }
            };
            let dir = get_opt(&values, "dir")
                .map(PathBuf::from)
                .unwrap_or_else(|| cli.repo.join(DEFAULT_EXPORT_DIR));
            let export = match build_export(&cli.repo, cli.store_root.as_deref()) {
                Ok(export) => export,
                Err(error) => {
                    print_refused(&error);
                    return 2;
                }
            };
            let expected_json = canonical_text_json(&export);
            let expected_prompt = export
                .get("prompt")
                .and_then(|value| value.get_str("text"))
                .unwrap_or("")
                .to_string();
            let json_path = dir.join("export.json");
            let prompt_path = dir.join("prompt.txt");
            let mut problems: Vec<String> = Vec::new();
            if !json_path.is_file() {
                problems.push(format!("missing {}", json_path.display()));
            } else if fs::read_to_string(&json_path).ok().as_deref() != Some(expected_json.as_str())
            {
                problems.push(format!("drift {}", json_path.display()));
            }
            if !prompt_path.is_file() {
                problems.push(format!("missing {}", prompt_path.display()));
            } else if fs::read_to_string(&prompt_path).ok().as_deref()
                != Some(expected_prompt.as_str())
            {
                problems.push(format!("drift {}", prompt_path.display()));
            }
            if !problems.is_empty() {
                println!("failure_memory: check=FAIL {}", problems.join("; "));
                return 1;
            }
            let counts = export.get("counts");
            let count_i64 = |key: &str| counts.and_then(|value| value.get_i64(key)).unwrap_or(0);
            let filter = export.get("filter");
            println!(
                "failure_memory: check=ok dead_ends={} events={} obstruction_classes={} linear_classes={} dropped_records={} protected_targets={} prohibited_terms={}",
                count_i64("exported_known_dead_ends"),
                count_i64("exported_failure_events"),
                count_i64("failure_store_obstruction_classes"),
                count_i64("linear_certificate_obstruction_classes"),
                count_i64("dropped_records"),
                filter
                    .and_then(|value| value.get_i64("protected_target_count"))
                    .unwrap_or(0),
                filter
                    .and_then(|value| value.get_i64("prohibited_term_count"))
                    .unwrap_or(0)
            );
            0
        }
        _ => 2,
    }
}

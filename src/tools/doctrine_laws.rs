//! Six timeless architectural laws, seven foundational capabilities and a
//! fail-closed checklist/TODO checker (T11.128.2). **Not on the verdict path.**
//!
//! The canonical decisions and doctrine are recorded in
//! `research/decisions/0039-timeless-architectural-laws-and-foundational-capabilities.md`
//! and `research/DOCTRINE.md` (referencing the existing decisions 0030/0031).
//! This module is the executable checker:
//!
//! * the checklist document must declare exactly the six laws and seven
//!   capabilities and every checklist entry must declare exactly one objective
//!   (a foundational capability) and a TBC impact (`unchanged`, or
//!   `approved_expansion` with an existing decision record);
//! * existing TODO items at adoption time are grandfathered by identifier in
//!   `research/doctrine-laws-todo-baseline.json`; any subsequent TODO item must
//!   carry an inline `Doctrine: objective=...; tbc_impact=...` declaration or a
//!   matching checklist entry, or the check fails closed;
//! * unknown objectives, multiple objectives, non-unchanged TBC impact without
//!   an approved decision, unknown checklist references and malformed documents
//!   are refused; a checklist `todo_id` is known when it is active in
//!   `TODO.md` or archived under `research/todo-archive/` (a completed item
//!   keeps its historical declaration).

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;

use crate::tools::json::{self, Json};
use crate::tools::sha256;
use crate::tools::todo_index;

pub const SCHEMA: &str = "tekmerion.doctrine-laws-check/1";
pub const CHECKLIST_SCHEMA: &str = "tekmerion.doctrine-laws-checklist/1";
pub const BASELINE_SCHEMA: &str = "tekmerion.doctrine-laws-todo-baseline/1";
pub const TASK: &str = "T11.128.2";
pub const DECISION_REL: &str =
    "research/decisions/0039-timeless-architectural-laws-and-foundational-capabilities.md";
pub const DOCTRINE_REL: &str = "research/DOCTRINE.md";
pub const CHECKLIST_REL: &str = "research/doctrine-laws-checklist.json";
pub const BASELINE_REL: &str = "research/doctrine-laws-todo-baseline.json";
pub const TODO_REL: &str = "TODO.md";

pub const TBC_RULE: &str =
    "every future TODO addition must advance one objective without expanding the TCB";

pub const LAWS: &[(&str, &str)] = &[
    ("L1", "mathematics must outlive implementation"),
    ("L2", "trust must be reconstructable"),
    ("L3", "knowledge must be cumulative"),
    (
        "L4",
        "nothing unverified may silently acquire verified status",
    ),
    ("L5", "complexity must justify its existence"),
    (
        "L6",
        "assurance machinery must itself be subject to assurance",
    ),
];

pub const CAPABILITIES: &[(&str, &str)] = &[
    ("soundness", "soundness"),
    ("semantic_correspondence", "semantic correspondence"),
    (
        "canonical_mathematical_knowledge",
        "canonical mathematical knowledge",
    ),
    ("formal_evidence_lifecycle", "formal evidence lifecycle"),
    ("recoverable_foundations", "recoverable foundations"),
    (
        "resource_efficient_reasoning",
        "resource-efficient reasoning",
    ),
    (
        "explicit_epistemic_boundaries",
        "explicit epistemic boundaries",
    ),
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Declaration {
    pub objective: String,
    pub tbc_impact: String,
    pub tbc_decision: Option<String>,
}

#[derive(Debug, Clone)]
pub struct TodoEntryInfo {
    pub key: String,
    pub id: Option<String>,
    pub inline: Option<Result<Declaration, String>>,
}

#[derive(Debug, Clone)]
pub struct CheckSummary {
    pub ok: bool,
    pub problems: Vec<String>,
    pub todo_item_count: usize,
    pub todo_items_without_id: usize,
    pub grandfathered_count: usize,
    pub new_declared_count: usize,
    pub checklist_entry_count: usize,
    pub objective_counts: BTreeMap<String, usize>,
}

fn read_file(root: &Path, relative: &str) -> Result<Vec<u8>, String> {
    let path = root.join(relative);
    fs::read(&path).map_err(|error| format!("cannot read {relative}: {error}"))
}

fn read_json(root: &Path, relative: &str) -> Result<Json, String> {
    let bytes = read_file(root, relative)?;
    json::parse(&bytes).map_err(|error| format!("{relative}: invalid JSON: {error}"))
}

fn sha256_hex(bytes: &[u8]) -> String {
    sha256::hex(bytes)
}

fn is_known_capability(id: &str) -> bool {
    CAPABILITIES.iter().any(|(capability, _)| *capability == id)
}

fn is_trimmed_nonempty(text: &str) -> bool {
    !text.trim().is_empty()
}

fn parse_bool_like(_key: &str, value: &str) -> Result<String, String> {
    let lowered = value.trim().to_ascii_lowercase();
    match lowered.as_str() {
        "unchanged" => Ok("unchanged".to_string()),
        "approved_expansion" | "approved-expansion" | "expanded" => {
            Ok("approved_expansion".to_string())
        }
        other => Err(format!(
            "unknown tbc impact {other:?} (expected unchanged or approved_expansion)"
        )),
    }
}

/// Parse an inline declaration from `Doctrine: objective=<id>; tbc_impact=<...>`
/// (optionally `tbc=<...>` and `tbc_decision=<path>`).
pub fn parse_inline_declaration(raw: &str) -> Result<Declaration, String> {
    let lower = raw.to_ascii_lowercase();
    let marker = "doctrine:";
    let Some(index) = lower.find(marker) else {
        return Err("missing Doctrine: marker".to_string());
    };
    let tail = &raw[index + marker.len()..];
    let line = tail.lines().next().unwrap_or("").trim();
    let line = line.trim_start_matches('*').trim();
    let mut objective: Option<String> = None;
    let mut tbc_impact: Option<String> = None;
    let mut tbc_decision: Option<String> = None;
    for part in line.split([';', ',']) {
        let part = part.trim();
        if part.is_empty() {
            continue;
        }
        let Some((key, value)) = part.split_once('=') else {
            return Err(format!("malformed Doctrine declaration token {part:?}"));
        };
        let key = key.trim().to_ascii_lowercase();
        let value = value.trim().trim_matches('`').trim();
        if value.is_empty() {
            return Err(format!("empty Doctrine declaration value for {key:?}"));
        }
        match key.as_str() {
            "objective" | "objectives" => {
                if objective.is_some() {
                    return Err("more than one objective declared".to_string());
                }
                if value.contains('+')
                    || value.contains('/')
                    || value.split_whitespace().count() > 1
                {
                    return Err(format!(
                        "declaration must name exactly one objective, found {value:?}"
                    ));
                }
                if !is_known_capability(value) {
                    return Err(format!("undeclared objective {value:?}"));
                }
                objective = Some(value.to_string());
            }
            "tbc" | "tbc_impact" | "tcb_impact" | "tcb" => {
                if tbc_impact.is_some() {
                    return Err("more than one TBC impact declared".to_string());
                }
                tbc_impact = Some(parse_bool_like("tbc_impact", value)?);
            }
            "tbc_decision" | "tcb_decision" | "decision" => {
                tbc_decision = Some(value.to_string());
            }
            other => return Err(format!("unknown Doctrine declaration key {other:?}")),
        }
    }
    let objective = objective.ok_or_else(|| "missing objective declaration".to_string())?;
    let tbc_impact = tbc_impact.ok_or_else(|| "missing TBC impact declaration".to_string())?;
    Ok(Declaration {
        objective,
        tbc_impact,
        tbc_decision,
    })
}

fn ensure_decision_exists(root: &Path, decision: &str) -> Result<(), String> {
    if !is_trimmed_nonempty(decision) {
        return Err("tbc_decision must be non-empty".to_string());
    }
    let path = root.join(decision);
    if !path.is_file() {
        return Err(format!("tbc_decision {decision:?} does not exist"));
    }
    Ok(())
}

fn validate_declaration(root: &Path, declaration: &Declaration) -> Result<(), String> {
    if !is_known_capability(&declaration.objective) {
        return Err(format!("undeclared objective {:?}", declaration.objective));
    }
    match declaration.tbc_impact.as_str() {
        "unchanged" => {
            if let Some(decision) = &declaration.tbc_decision {
                if !is_trimmed_nonempty(decision) {
                    return Err("tbc_decision must not be empty".to_string());
                }
            }
            Ok(())
        }
        "approved_expansion" => {
            let Some(decision) = &declaration.tbc_decision else {
                return Err(
                    "tbc_impact=approved_expansion requires an explicit tbc_decision decision record"
                        .to_string(),
                );
            };
            ensure_decision_exists(root, decision)
        }
        other => Err(format!("unknown tbc_impact {other:?}")),
    }
}

fn parse_law_capability_lists(
    doc: &Json,
    kind: &str,
    expected: &[(&str, &str)],
) -> Result<Vec<String>, Vec<String>> {
    let mut problems = Vec::new();
    let Some(items) = doc.get(kind).and_then(Json::as_array) else {
        return Err(vec![format!("{kind} must be an array")]);
    };
    let mut seen = BTreeSet::new();
    for (index, item) in items.iter().enumerate() {
        let id = item.get("id").and_then(Json::as_str).unwrap_or("");
        let statement = item.get("statement").and_then(Json::as_str).unwrap_or("");
        if id.is_empty() || statement.trim().is_empty() {
            problems.push(format!(
                "{kind}[{index}] must have non-empty id and statement"
            ));
            continue;
        }
        if !seen.insert(id.to_string()) {
            problems.push(format!("duplicate {kind} id {id:?}"));
        }
        let Some((_, canonical)) = expected.iter().find(|(expected_id, _)| *expected_id == id)
        else {
            problems.push(format!("undeclared {kind} id {id:?}"));
            continue;
        };
        if statement.trim().to_ascii_lowercase() != canonical.to_ascii_lowercase() {
            problems.push(format!(
                "{kind} {id:?} statement {statement:?} does not match the adopted canonical statement {canonical:?}"
            ));
        }
    }
    for (expected_id, _) in expected {
        if !seen.contains(*expected_id) {
            problems.push(format!("missing {kind} {expected_id:?}"));
        }
    }
    if problems.is_empty() {
        Ok(items
            .iter()
            .filter_map(|item| item.get("id").and_then(Json::as_str).map(str::to_string))
            .collect())
    } else {
        Err(problems)
    }
}

fn parse_checklist_entries(
    root: &Path,
    doc: &Json,
    todo_ids: Option<&BTreeSet<String>>,
) -> Result<Vec<(String, Option<String>, Declaration)>, Vec<String>> {
    let mut problems = Vec::new();
    let Some(entries) = doc.get("entries").and_then(Json::as_array) else {
        return Err(vec!["entries must be an array".to_string()]);
    };
    let mut out = Vec::new();
    let mut seen_ids = BTreeSet::new();
    for (index, entry) in entries.iter().enumerate() {
        let id = entry.get("id").and_then(Json::as_str).unwrap_or("");
        if !is_trimmed_nonempty(id) {
            problems.push(format!("entries[{index}] has empty id"));
            continue;
        }
        if !seen_ids.insert(id.to_string()) {
            problems.push(format!("duplicate checklist entry id {id:?}"));
        }
        let todo_id = entry
            .get("todo_id")
            .and_then(Json::as_str)
            .map(str::to_string);
        if let Some(todo_id) = &todo_id {
            if todo_id.trim().is_empty() {
                problems.push(format!("entry {id:?}: todo_id is empty"));
            } else if let Some(ids) = todo_ids {
                if !ids.contains(todo_id) {
                    problems.push(format!(
                        "entry {id:?}: todo_id {todo_id:?} is not present in TODO.md"
                    ));
                }
            }
        }
        let objective = entry.get("objective").and_then(Json::as_str).unwrap_or("");
        if !is_known_capability(objective) {
            problems.push(format!(
                "entry {id:?}: missing or undeclared objective {objective:?}"
            ));
        }
        let tbc_impact_raw = entry.get("tbc_impact").and_then(Json::as_str).unwrap_or("");
        let tbc_impact = match parse_bool_like("tbc_impact", tbc_impact_raw) {
            Ok(value) => value,
            Err(error) => {
                problems.push(format!("entry {id:?}: {error}"));
                "unchanged".to_string()
            }
        };
        let tbc_decision = entry
            .get("tbc_decision")
            .and_then(Json::as_str)
            .map(str::to_string);
        let declaration = Declaration {
            objective: objective.to_string(),
            tbc_impact,
            tbc_decision,
        };
        if let Err(error) = validate_declaration(root, &declaration) {
            problems.push(format!("entry {id:?}: {error}"));
        }
        let rationale = entry.get("rationale").and_then(Json::as_str).unwrap_or("");
        if rationale.trim().is_empty() {
            problems.push(format!("entry {id:?}: missing rationale"));
        }
        out.push((id.to_string(), todo_id, declaration));
    }
    if problems.is_empty() {
        Ok(out)
    } else {
        Err(problems)
    }
}

pub fn validate_checklist_document(
    root: &Path,
    doc: &Json,
    todo_ids: Option<&BTreeSet<String>>,
) -> Result<Vec<(String, Option<String>, Declaration)>, Vec<String>> {
    let mut all_problems = Vec::new();
    if doc.get("schema").and_then(Json::as_str) != Some(CHECKLIST_SCHEMA) {
        all_problems.push(format!("checklist schema must be {CHECKLIST_SCHEMA}"));
    }
    if doc.get("task").and_then(Json::as_str) != Some(TASK) {
        all_problems.push(format!("checklist task must be {TASK}"));
    }
    if doc.get("decision").and_then(Json::as_str) != Some(DECISION_REL) {
        all_problems.push(format!("checklist decision must be {DECISION_REL}"));
    }
    if let Err(problems) = parse_law_capability_lists(doc, "laws", LAWS) {
        all_problems.extend(problems);
    }
    if let Err(problems) = parse_law_capability_lists(doc, "capabilities", CAPABILITIES) {
        all_problems.extend(problems);
    }
    let rule = doc
        .get("todo_adoption_rule")
        .and_then(Json::as_str)
        .unwrap_or("");
    if !rule.to_ascii_lowercase().contains("one objective") {
        all_problems.push(
            "todo_adoption_rule must require advancing one objective without expanding the TCB"
                .to_string(),
        );
    }
    if doc.get("baseline_path").and_then(Json::as_str) != Some(BASELINE_REL) {
        all_problems.push(format!("baseline_path must be {BASELINE_REL}"));
    }
    match parse_checklist_entries(root, doc, todo_ids) {
        Ok(entries) => {
            if all_problems.is_empty() {
                Ok(entries)
            } else {
                Err(all_problems)
            }
        }
        Err(problems) => {
            all_problems.extend(problems);
            Err(all_problems)
        }
    }
}

fn validate_baseline(doc: &Json) -> Result<BTreeSet<String>, Vec<String>> {
    let mut problems = Vec::new();
    if doc.get("schema").and_then(Json::as_str) != Some(BASELINE_SCHEMA) {
        problems.push(format!("baseline schema must be {BASELINE_SCHEMA}"));
    }
    if doc.get("task").and_then(Json::as_str) != Some(TASK) {
        problems.push(format!("baseline task must be {TASK}"));
    }
    if doc.get("adopted_decision").and_then(Json::as_str) != Some(DECISION_REL) {
        problems.push(format!("baseline adopted_decision must be {DECISION_REL}"));
    }
    let Some(items) = doc.get("grandfathered_ids").and_then(Json::as_array) else {
        return Err(problems
            .into_iter()
            .chain(vec!["grandfathered_ids must be an array".to_string()])
            .collect());
    };
    let mut out = BTreeSet::new();
    for (index, item) in items.iter().enumerate() {
        let Some(text) = item.as_str() else {
            problems.push(format!("grandfathered_ids[{index}] is not a string"));
            continue;
        };
        if !is_trimmed_nonempty(text) {
            problems.push(format!("grandfathered_ids[{index}] is empty"));
            continue;
        }
        if !out.insert(text.to_string()) {
            problems.push(format!("duplicate grandfathered id {text:?}"));
        }
    }
    if let Some(count) = doc.get("item_count").and_then(Json::as_u64) {
        if count as usize != items.len() {
            problems.push(format!(
                "baseline item_count {count} does not match grandfathered_ids length {}",
                items.len()
            ));
        }
    } else {
        problems.push("baseline item_count must be an integer".to_string());
    }
    if problems.is_empty() {
        Ok(out)
    } else {
        Err(problems)
    }
}

pub fn todo_entries(root: &Path) -> Result<Vec<TodoEntryInfo>, String> {
    let bytes = read_file(root, TODO_REL)?;
    let text = String::from_utf8_lossy(&bytes).into_owned();
    let parsed = todo_index::parse_markdown(&text, "");
    let mut entries = Vec::new();
    let mut index = 0usize;
    for section in &parsed.sections {
        for item in &section.items {
            index += 1;
            let (key, id) = match &item.id {
                Some(id) => (id.clone(), Some(id.clone())),
                None => {
                    let first_line = item.lines.first().map(|line| line.trim()).unwrap_or("");
                    let digest = sha256::hex(first_line.as_bytes());
                    (
                        format!("anonymous:{}:{}", section.title, &digest[..16]),
                        None,
                    )
                }
            };
            let inline = if item.raw.to_ascii_lowercase().contains("doctrine:") {
                Some(parse_inline_declaration(&item.raw))
            } else {
                None
            };
            entries.push(TodoEntryInfo { key, id, inline });
        }
    }
    let _ = index;
    Ok(entries)
}

fn section_present(root: &Path, relative: &str, required: &[(&str, &str)]) -> Vec<String> {
    let mut problems = Vec::new();
    match read_file(root, relative) {
        Ok(bytes) => {
            let text = String::from_utf8_lossy(&bytes).to_ascii_lowercase();
            for (id, statement) in required {
                if !text.contains(&statement.to_ascii_lowercase()) {
                    problems.push(format!(
                        "{relative}: missing adopted statement for {id} ({statement:?})"
                    ));
                }
            }
            if relative == DECISION_REL && !text.contains("without expanding the tcb") {
                problems.push(format!(
                    "{relative}: missing the rule requiring one objective without expanding the TCB"
                ));
            }
        }
        Err(error) => problems.push(error),
    }
    problems
}

fn archived_todo_ids(root: &Path) -> BTreeSet<String> {
    todo_index::collect_entries(root)
        .into_iter()
        .filter(|entry| entry.kind == "archive" && entry.original_id_present)
        .map(|entry| entry.id)
        .collect()
}

pub fn check(root: &Path) -> CheckSummary {
    let mut problems = Vec::new();
    let todo = match todo_entries(root) {
        Ok(entries) => entries,
        Err(error) => {
            return CheckSummary {
                ok: false,
                problems: vec![error],
                todo_item_count: 0,
                todo_items_without_id: 0,
                grandfathered_count: 0,
                new_declared_count: 0,
                checklist_entry_count: 0,
                objective_counts: BTreeMap::new(),
            }
        }
    };
    let todo_ids: BTreeSet<String> = todo.iter().filter_map(|entry| entry.id.clone()).collect();
    let archived_ids = archived_todo_ids(root);
    let known_ids: BTreeSet<String> = todo_ids.union(&archived_ids).cloned().collect();
    let checklist = match read_json(root, CHECKLIST_REL) {
        Ok(doc) => match validate_checklist_document(root, &doc, Some(&known_ids)) {
            Ok(entries) => entries,
            Err(errors) => {
                problems.extend(errors);
                Vec::new()
            }
        },
        Err(error) => {
            problems.push(error);
            Vec::new()
        }
    };
    let baseline_doc = match read_json(root, BASELINE_REL) {
        Ok(doc) => match validate_baseline(&doc) {
            Ok(ids) => ids,
            Err(errors) => {
                problems.extend(errors);
                BTreeSet::new()
            }
        },
        Err(error) => {
            problems.push(error);
            BTreeSet::new()
        }
    };
    // Decision and doctrine must carry the adopted statements.
    problems.extend(section_present(root, DECISION_REL, LAWS));
    problems.extend(section_present(root, DECISION_REL, &[]));
    for (capability, statement) in CAPABILITIES {
        if let Ok(bytes) = read_file(root, DECISION_REL) {
            let text = String::from_utf8_lossy(&bytes).to_ascii_lowercase();
            if !text.contains(&capability.to_ascii_lowercase())
                || !text.contains(&statement.to_ascii_lowercase())
            {
                problems.push(format!(
                    "{DECISION_REL}: missing adopted capability {capability} ({statement})"
                ));
            }
        }
    }
    problems.extend(section_present(root, DOCTRINE_REL, LAWS));
    for (capability, statement) in CAPABILITIES {
        if let Ok(bytes) = read_file(root, DOCTRINE_REL) {
            let text = String::from_utf8_lossy(&bytes).to_ascii_lowercase();
            if !text.contains(&capability.to_ascii_lowercase())
                || !text.contains(&statement.to_ascii_lowercase())
            {
                problems.push(format!(
                    "{DOCTRINE_REL}: missing adopted capability {capability} ({statement})"
                ));
            }
        }
    }
    let checklist_by_todo: BTreeMap<String, Declaration> = checklist
        .iter()
        .filter_map(|(_, todo_id, declaration)| {
            todo_id
                .clone()
                .map(|todo_id| (todo_id, declaration.clone()))
        })
        .collect();
    let mut grandfathered = 0usize;
    let mut new_declared = 0usize;
    let mut without_id = 0usize;
    let mut objective_counts: BTreeMap<String, usize> = BTreeMap::new();
    for entry in &todo {
        if entry.id.is_none() {
            without_id += 1;
        }
        if let Some(inline) = &entry.inline {
            match inline {
                Ok(declaration) => {
                    if let Err(error) = validate_declaration(root, declaration) {
                        problems.push(format!("TODO item {}: {error}", entry.key));
                    } else {
                        *objective_counts
                            .entry(declaration.objective.clone())
                            .or_insert(0) += 1;
                    }
                }
                Err(error) => {
                    problems.push(format!("TODO item {}: {error}", entry.key));
                }
            }
        }
        if baseline_doc.contains(&entry.key) {
            grandfathered += 1;
            continue;
        }
        let declaration = match (&entry.inline, checklist_by_todo.get(&entry.key)) {
            (Some(Ok(inline)), Some(checklist_decl)) => {
                if inline != checklist_decl {
                    problems.push(format!(
                        "TODO item {}: inline declaration disagrees with checklist entry",
                        entry.key
                    ));
                }
                Some(inline.clone())
            }
            (Some(Ok(inline)), None) => Some(inline.clone()),
            (None, Some(checklist_decl)) => Some(checklist_decl.clone()),
            (Some(Err(_)), _) | (None, None) => None,
        };
        match declaration {
            Some(declaration) => {
                if let Err(error) = validate_declaration(root, &declaration) {
                    problems.push(format!("TODO item {}: {error}", entry.key));
                } else {
                    new_declared += 1;
                    *objective_counts
                        .entry(declaration.objective.clone())
                        .or_insert(0) += 1;
                }
            }
            None => problems.push(format!(
                "TODO item {} has no objective/TBC declaration and is not in the adoption baseline",
                entry.key
            )),
        }
    }
    problems.sort();
    problems.dedup();
    CheckSummary {
        ok: problems.is_empty(),
        problems,
        todo_item_count: todo.len(),
        todo_items_without_id: without_id,
        grandfathered_count: grandfathered,
        new_declared_count: new_declared,
        checklist_entry_count: checklist.len(),
        objective_counts,
    }
}

pub fn build_baseline_document(root: &Path) -> Result<Json, String> {
    let entries = todo_entries(root)?;
    let mut ids: Vec<String> = entries.iter().map(|entry| entry.key.clone()).collect();
    ids.sort();
    ids.dedup();
    Ok(Json::object([
        ("schema", Json::Str(BASELINE_SCHEMA.to_string())),
        ("task", Json::Str(TASK.to_string())),
        ("adopted_decision", Json::Str(DECISION_REL.to_string())),
        (
            "note",
            Json::Str(
                "TODO item identifiers present at adoption time are grandfathered; any later TODO item must declare exactly one objective and a TBC impact.".to_string(),
            ),
        ),
        ("item_count", Json::UInt(ids.len() as u64)),
        (
            "grandfathered_ids",
            Json::Arr(ids.into_iter().map(Json::Str).collect()),
        ),
    ]))
}

fn file_digest(root: &Path, relative: &str) -> Json {
    match read_file(root, relative) {
        Ok(bytes) => Json::object([
            ("path", Json::Str(relative.to_string())),
            ("present", Json::Bool(true)),
            ("bytes", Json::UInt(bytes.len() as u64)),
            ("sha256", Json::Str(sha256_hex(&bytes))),
        ]),
        Err(_) => Json::object([
            ("path", Json::Str(relative.to_string())),
            ("present", Json::Bool(false)),
            ("bytes", Json::UInt(0)),
            ("sha256", Json::Null),
        ]),
    }
}

pub fn build_report(root: &Path) -> Result<Json, String> {
    let summary = check(root);
    let checklist_entries = read_json(root, CHECKLIST_REL)
        .ok()
        .and_then(|doc| validate_checklist_document(root, &doc, None).ok())
        .unwrap_or_default();
    let entries_json: Vec<Json> = checklist_entries
        .iter()
        .map(|(id, todo_id, declaration)| {
            let mut members = vec![
                ("id", Json::Str(id.clone())),
                ("objective", Json::Str(declaration.objective.clone())),
                ("tbc_impact", Json::Str(declaration.tbc_impact.clone())),
            ];
            members.push((
                "todo_id",
                match todo_id {
                    Some(todo_id) => Json::Str(todo_id.clone()),
                    None => Json::Null,
                },
            ));
            members.push((
                "tbc_decision",
                match &declaration.tbc_decision {
                    Some(decision) => Json::Str(decision.clone()),
                    None => Json::Null,
                },
            ));
            Json::object(members)
        })
        .collect();
    let laws_json: Vec<Json> = LAWS
        .iter()
        .map(|(id, statement)| {
            Json::object([
                ("id", Json::Str((*id).to_string())),
                ("statement", Json::Str((*statement).to_string())),
            ])
        })
        .collect();
    let capabilities_json: Vec<Json> = CAPABILITIES
        .iter()
        .map(|(id, statement)| {
            Json::object([
                ("id", Json::Str((*id).to_string())),
                ("statement", Json::Str((*statement).to_string())),
            ])
        })
        .collect();
    let mut objective_counts = BTreeMap::new();
    for (id, count) in &summary.objective_counts {
        objective_counts.insert(id.clone(), Json::UInt(*count as u64));
    }
    Ok(Json::object([
        ("schema", Json::Str(SCHEMA.to_string())),
        ("task", Json::Str(TASK.to_string())),
        (
            "authority",
            Json::Str(
                "native checklist/checker for adopted doctrine; read-only and not on the verdict path".to_string(),
            ),
        ),
        ("decision_record", Json::Str(DECISION_REL.to_string())),
        ("doctrine", Json::Str(DOCTRINE_REL.to_string())),
        ("laws", Json::Arr(laws_json)),
        ("capabilities", Json::Arr(capabilities_json)),
        ("todo_adoption_rule", Json::Str(TBC_RULE.to_string())),
        ("entries", Json::Arr(entries_json)),
        (
            "artifacts",
            Json::object([
                ("decision", file_digest(root, DECISION_REL)),
                ("doctrine", file_digest(root, DOCTRINE_REL)),
                ("checklist", file_digest(root, CHECKLIST_REL)),
                ("baseline", file_digest(root, BASELINE_REL)),
                ("todo", file_digest(root, TODO_REL)),
            ]),
        ),
        (
            "check",
            Json::object([
                ("ok", Json::Bool(summary.ok)),
                (
                    "problems",
                    Json::Arr(summary.problems.iter().cloned().map(Json::Str).collect()),
                ),
                ("todo_item_count", Json::UInt(summary.todo_item_count as u64)),
                (
                    "todo_items_without_id",
                    Json::UInt(summary.todo_items_without_id as u64),
                ),
                (
                    "grandfathered_count",
                    Json::UInt(summary.grandfathered_count as u64),
                ),
                (
                    "new_declared_count",
                    Json::UInt(summary.new_declared_count as u64),
                ),
                (
                    "checklist_entry_count",
                    Json::UInt(summary.checklist_entry_count as u64),
                ),
                ("objective_counts", Json::Obj(objective_counts)),
            ]),
        ),
        (
            "limitations",
            Json::Arr(vec![
                Json::Str(
                    "The checker validates declarations and document structure; it does not prove that a declared objective is actually advanced by the work.".to_string(),
                ),
                Json::Str(
                    "Existing TODO items at adoption time are grandfathered by identifier; new items are enforced fail-closed.".to_string(),
                ),
                Json::Str(
                    "No coverage, reserve, admission, kernel, provenance or sealed-policy verdict is changed.".to_string(),
                ),
            ]),
        ),
    ]))
}

pub fn summary_line(summary: &CheckSummary) -> String {
    format!(
        "doctrine_laws: {} laws={} capabilities={} checklist_entries={} todo_items={} grandfathered={} new_declared={} problems={}",
        if summary.ok { "OK" } else { "REFUSED" },
        LAWS.len(),
        CAPABILITIES.len(),
        summary.checklist_entry_count,
        summary.todo_item_count,
        summary.grandfathered_count,
        summary.new_declared_count,
        summary.problems.len()
    )
}

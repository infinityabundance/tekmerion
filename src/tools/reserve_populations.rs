//! Native port of `tools/reserve_populations.py` (T11.131.6e).
//! Deterministic two-population protected reserve preregistration and
//! selection. **Not on the verdict path; no Python runtime dependency.**

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

use crate::tools::measurement_util::PValue;
use crate::tools::reserve_scope;
use crate::tools::reuse_guard;
use crate::tools::sealed_common;
use crate::tools::sha256;

pub const SCHEMA: &str = "tekmerion.reserve-populations/v1";
pub const SCHEMA_V2: &str = "tekmerion.reserve-populations/v2";
pub const SCHEMA_V3: &str = "tekmerion.reserve-populations/v3";
pub const SCHEMA_V4: &str = "tekmerion.reserve-populations/v4";
pub const B_PROTOCOL_SCHEMA: &str = "tekmerion.reserve-population-b-protocol/v1";
pub const PROTECTED_RESERVE_SIZE: usize = 33;
pub const MAX_TARGETS: i64 = 4;
pub const ASSIGNED_A: &str = "A";
pub const ASSIGNED_B: &str = "B";

pub const RESERVE_REL: &str = "research/axis-a/sealed-reserve.json";
pub const WITNESSES_REL: &str = "research/axis-a/reserve-shape-witnesses.json";
pub const CLASSIFICATION_REL: &str = "research/experiments/xcii678/reserve-classification.json";
pub const SPENT_REL: &str = "research/axis-a/sealed-reserve-spent.json";
pub const DEFAULT_REGISTRY_REL: &str = "research/sealed/reserve-populations.json";
pub const DEFAULT_REGISTRY_V2_REL: &str = "research/sealed/reserve-populations-v2.json";
pub const DEFAULT_REGISTRY_V3_REL: &str = "research/sealed/reserve-populations-v3.json";
pub const DEFAULT_REGISTRY_V4_REL: &str = "research/sealed/reserve-populations-v4.json";
pub const TARGET_CONTRACTS_V4_REL: &str = "research/axis-a/reserve-target-contracts-v4.json";
pub const DEFAULT_V4_REPORT_REL: &str = "research/sealed/reserve-populations-v4-eligibility.json";

pub const SELECTION_RULE_A: &str = "Among ids assigned Population A whose typed query shape has a valid kernel-checked same-shape witness (exposed target or private/dev-corpus routine of the exact same typed query shape and arch, validated by tools/reserve_scope.py), take all sorted lexicographically by task id up to max_targets (4); if none qualify, select nothing and spend nothing.";
pub const SELECTION_RULE_B: &str = "Population B ids are held and cannot be spent under the current frozen constructors. After a constructor demonstrates a kernel-checked witness on a same-shaped non-benchmark private/development instance (never the reserve target itself and never from human-proof consultation) AND a separate Population B protocol is preregistered and anchored, take all eligible sorted ids up to max_targets (4) under that separate protocol; otherwise refuse and spend nothing.";
pub const ASSIGNMENT_RULE: &str = "At v1 registration an id is assigned Population A iff the canonical witness table contains a valid kernel-checked same-shape witness for its typed query shape and arch (tools/reserve_scope.evaluate_candidate in_scope=true); otherwise it is assigned Population B. Assignments are frozen in this registry and never silently migrate when capability grows.";
pub const ASSIGNMENT_RULE_V2: &str = "At v2 preregistration an id is assigned Population A iff the canonical witness table contains a valid kernel-checked same-shape witness for its typed query shape and arch (tools/reserve_scope.evaluate_candidate in_scope=true); otherwise it is assigned Population B. Assignments are frozen in this v2 registry; v1 remains byte-identical and is not edited. A v2 B id is never silently migrated later; any reassignment requires another versioned preregistration.";
pub const MIGRATION_POLICY_V2: &str = "v1 assignments are frozen and are not edited. v2 is a new deterministic preregistration whose own assigned_population snapshot is frozen once written: capability reclassification may update shape_supported_now and eligibility only. A v2 Population B id that later gains a witness is NOT migrated to A; it stays B and requires the separate preregistered B protocol. Any reassignment or partition change requires a new versioned preregistration committed and anchored before any run, never a silent edit.";
pub const ASSIGNMENT_RULE_V3: &str = "At v3 preregistration an id is assigned Population A iff the canonical witness table contains a valid kernel-checked same-shape witness for its typed query shape and arch (tools/reserve_scope.evaluate_candidate in_scope=true); otherwise it is assigned Population B. Assignments are frozen in this v3 registry; v1 and v2 remain byte-identical and are not edited. A v3 B id is never silently migrated later; any reassignment requires another versioned preregistration.";
pub const MIGRATION_POLICY_V3: &str = "v1 and v2 assignments are frozen and are not edited. v3 is a new deterministic preregistration whose own assigned_population snapshot is frozen once written: capability reclassification may update shape_supported_now and eligibility only. A v3 Population B id that later gains a witness is NOT migrated to A; it stays B and requires the separate preregistered B protocol. Any reassignment or partition change requires a new versioned preregistration committed and anchored before any run, never a silent edit.";
pub const ASSIGNMENT_RULE_V4: &str = "At v4 preregistration an id is assigned Population A iff the canonical witness table contains a valid kernel-checked witness matching its public-query v4 target contract: precondition guard shape, limb count, reduction requirement and modulus class (residue class of 2^(64n) MOD p and word-boundary-Mersenne class), plus arch, validated by tools/reserve_scope.evaluate_candidate_v4 against target contracts derived from public queries and committed public modulus definitions; otherwise it is assigned Population B. A witness lacking v4 metadata is refused in v4 mode. v1, v2 and v3 remain byte-frozen; a v4 B id never silently migrates.";
pub const MIGRATION_POLICY_V4: &str = "v1, v2 and v3 registries and assignments are frozen and are not edited. v4 is a new deterministic preregistration whose own assigned_population snapshot is frozen once written: capability reclassification may update shape_supported_now and eligibility only. A v4 Population B id that later gains a v4-matching witness is NOT migrated to A; it stays B and requires the separate preregistered B protocol. Any reassignment or partition change requires a new versioned preregistration committed and anchored before any run, never a silent edit.";

#[derive(Debug, Clone)]
pub enum PopError {
    Population(String),
    Selection(String),
}

impl std::fmt::Display for PopError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            PopError::Population(msg) | PopError::Selection(msg) => write!(f, "{msg}"),
        }
    }
}

fn perr(msg: impl Into<String>) -> PopError {
    PopError::Population(msg.into())
}

fn serr(msg: impl Into<String>) -> PopError {
    PopError::Selection(msg.into())
}

pub fn canonical_text(document: &PValue) -> String {
    format!("{}\n", document.dumps_pretty(2, true, true))
}

fn resolve(root: &Path, rel: &str) -> PathBuf {
    root.join(rel)
}

fn rel_label(root: &Path, path: &Path) -> String {
    let root_canon = gov_realpath(root);
    let path_canon = gov_realpath(path);
    match path_canon.strip_prefix(&root_canon) {
        Ok(rel) => rel.to_string_lossy().replace('\\', "/"),
        Err(_) => path.to_string_lossy().into_owned(),
    }
}

fn gov_realpath(path: &Path) -> PathBuf {
    fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf())
}

fn py_str(value: Option<&PValue>) -> String {
    match value {
        None | Some(PValue::Null) => "None".into(),
        Some(PValue::Bool(true)) => "True".into(),
        Some(PValue::Bool(false)) => "False".into(),
        Some(PValue::Str(s)) => s.clone(),
        Some(PValue::Int(n)) => n.to_string(),
        Some(PValue::UInt(n)) => n.to_string(),
        Some(PValue::Float(n)) => crate::tools::measurement_util::py_float_repr(*n),
        Some(PValue::Arr(items)) => format!(
            "[{}]",
            items
                .iter()
                .map(|v| py_repr(Some(v)))
                .collect::<Vec<_>>()
                .join(", ")
        ),
        Some(value) => py_repr(Some(value)),
    }
}

fn py_repr(value: Option<&PValue>) -> String {
    match value {
        None | Some(PValue::Null) => "None".into(),
        Some(PValue::Bool(true)) => "True".into(),
        Some(PValue::Bool(false)) => "False".into(),
        Some(PValue::Str(s)) => crate::tools::gov_util::py_repr(s),
        Some(PValue::Int(n)) => n.to_string(),
        Some(PValue::UInt(n)) => n.to_string(),
        Some(PValue::Float(n)) => crate::tools::measurement_util::py_float_repr(*n),
        Some(PValue::Arr(items)) => format!(
            "[{}]",
            items
                .iter()
                .map(|v| py_repr(Some(v)))
                .collect::<Vec<_>>()
                .join(", ")
        ),
        Some(PValue::Obj(members)) => format!(
            "{{{}}}",
            members
                .iter()
                .map(|(k, v)| format!(
                    "{}: {}",
                    crate::tools::gov_util::py_repr(k),
                    py_repr(Some(v))
                ))
                .collect::<Vec<_>>()
                .join(", ")
        ),
    }
}

fn py_list_repr(items: &[String]) -> String {
    format!(
        "[{}]",
        items
            .iter()
            .map(|s| crate::tools::gov_util::py_repr(s))
            .collect::<Vec<_>>()
            .join(", ")
    )
}

fn is_sha256(text: &str) -> bool {
    text.len() == 64
        && text
            .bytes()
            .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
}

fn sha256_bytes(data: &[u8]) -> String {
    sha256::hex(data)
}

fn sha256_file(path: &Path) -> Result<String, PopError> {
    fs::read(path)
        .map(|bytes| sha256::hex(&bytes))
        .map_err(|e| perr(format!("{}: {e}", path.display())))
}

fn parse_json_bytes(raw: &[u8], context: &str) -> Result<PValue, PopError> {
    let text = std::str::from_utf8(raw).map_err(|e| perr(format!("{context}: {e}")))?;
    reuse_guard::refuse_text(&format!("reserve_populations {context}"), text).map_err(perr)?;
    let doc = crate::tools::measurement_util::read_json_str_py_loose(text)
        .map_err(|e| perr(format!("{context}: {e}")))?;
    reuse_guard::refuse_pvalue(&format!("reserve_populations {context}"), &doc).map_err(perr)?;
    Ok(doc)
}

fn read_json_file(
    path: &Path,
    missing: &str,
    unreadable: &str,
) -> Result<(PValue, Vec<u8>), PopError> {
    if !path.is_file() {
        return Err(perr(format!("{missing}: {}", path.display())));
    }
    let raw = fs::read(path).map_err(|e| perr(format!("{unreadable}: {e}")))?;
    let doc = parse_json_bytes(&raw, unreadable)?;
    Ok((doc, raw))
}

fn string_array(value: Option<&PValue>, message: &str) -> Result<Vec<String>, PopError> {
    let arr = value
        .and_then(PValue::as_arr)
        .ok_or_else(|| perr(message.to_string()))?;
    let mut out = Vec::new();
    for item in arr {
        match item.as_str() {
            Some(text) if !text.is_empty() => out.push(text.to_string()),
            _ => return Err(perr(message.to_string())),
        }
    }
    Ok(out)
}

fn sorted_unique(values: impl IntoIterator<Item = String>) -> Vec<String> {
    let set: BTreeSet<String> = values.into_iter().collect();
    set.into_iter().collect()
}

fn pv_str_array(values: &[String]) -> PValue {
    PValue::Arr(values.iter().map(|s| PValue::Str(s.clone())).collect())
}

fn pv_bool(value: bool) -> PValue {
    PValue::Bool(value)
}

// ---------------------------------------------------------------------------
// source loading and validation
// ---------------------------------------------------------------------------

pub fn load_reserve(
    root: &Path,
    snapshot_path: Option<&Path>,
) -> Result<(PValue, Vec<u8>, String), PopError> {
    let (path, label) = match snapshot_path {
        Some(path) => (path.to_path_buf(), path.to_string_lossy().into_owned()),
        None => (resolve(root, RESERVE_REL), RESERVE_REL.to_string()),
    };
    if !path.is_file() {
        return Err(perr(format!("reserve file missing: {label}")));
    }
    let raw = fs::read(&path).map_err(|e| perr(format!("reserve file unreadable: {e}")))?;
    let doc = parse_json_bytes(&raw, "reserve file unreadable")?;
    if doc.get_str("schema") != Some("tekmerion.sealed-reserve.v1") {
        return Err(perr(format!(
            "reserve schema mismatch: {}",
            py_repr(doc.get("schema"))
        )));
    }
    let tasks = string_array(
        doc.get("tasks"),
        "reserve tasks must be a list of non-empty task ids",
    )?;
    let mut sorted_tasks = tasks.clone();
    sorted_tasks.sort();
    sorted_tasks.dedup();
    if tasks != sorted_tasks {
        return Err(perr("reserve task list is not sorted/unique"));
    }
    if tasks.len() > PROTECTED_RESERVE_SIZE || tasks.is_empty() {
        return Err(perr(format!(
            "protected reserve must contain at most {PROTECTED_RESERVE_SIZE} remaining ids and at least one, found {}",
            tasks.len()
        )));
    }
    if doc.get_i64("size") != Some(tasks.len() as i64) {
        return Err(perr(format!(
            "reserve size field mismatch: {} != {}",
            py_repr(doc.get("size")),
            tasks.len()
        )));
    }
    let joined = format!("{}\n", tasks.join("\n"));
    let computed = sha256_bytes(joined.as_bytes());
    if doc.get_str("sha256") != Some(computed.as_str()) {
        return Err(perr(format!(
            "reserve task-list sha256 mismatch: {} != {computed}",
            py_repr(doc.get("sha256"))
        )));
    }
    Ok((doc, raw, computed))
}

fn spent_history_entries(doc: &PValue, key: &str) -> Result<Vec<PValue>, PopError> {
    let value = match doc.get(key) {
        None | Some(PValue::Null) => return Ok(Vec::new()),
        Some(value) => value,
    };
    let arr = value
        .as_arr()
        .ok_or_else(|| perr(format!("spent record {key} must be a list")))?;
    for entry in arr {
        if !matches!(entry, PValue::Obj(_)) {
            return Err(perr(format!("spent record {key} entry is not an object")));
        }
    }
    Ok(arr.to_vec())
}

pub fn analyze_spent_ledger(doc: &PValue) -> Result<PValue, PopError> {
    let spent = doc
        .get("spent")
        .and_then(PValue::as_obj)
        .ok_or_else(|| perr("spent record has no spent mapping"))?;
    let spent_map_ids: BTreeSet<String> = spent.iter().map(|(k, _)| k.clone()).collect();
    let mut attempt_spent_ids: BTreeSet<String> = BTreeSet::new();
    let mut voided_ids: BTreeSet<String> = BTreeSet::new();
    let mut restored_ids: BTreeSet<String> = BTreeSet::new();
    let mut unrestored_ids: BTreeSet<String> = BTreeSet::new();
    let mut attempt_history: Vec<PValue> = Vec::new();
    for entry in spent_history_entries(doc, "attempts")? {
        let target = entry
            .get_str("target")
            .filter(|s| !s.is_empty())
            .ok_or_else(|| perr("spent record attempt entry lacks target"))?
            .to_string();
        let status = entry.get("status").cloned().unwrap_or(PValue::Null);
        let returned = entry.get("returned_to_active_reserve");
        let returned_bool = match returned {
            None | Some(PValue::Null) => None,
            Some(value) => Some(value_truthy(value)),
        };
        let mut history = Vec::new();
        history.push((
            "attempt".to_string(),
            entry.get("attempt").cloned().unwrap_or(PValue::Null),
        ));
        history.push(("target".to_string(), PValue::Str(target.clone())));
        history.push(("status".to_string(), status.clone()));
        if let Some(value) = returned_bool {
            history.push((
                "returned_to_active_reserve".to_string(),
                PValue::Bool(value),
            ));
        }
        attempt_history.push(PValue::Obj(history));
        if status.as_str() == Some("spent") {
            attempt_spent_ids.insert(target.clone());
        }
        let is_voided = status.as_str() == Some("voided");
        if is_voided || returned_bool == Some(true) {
            voided_ids.insert(target.clone());
            if returned_bool == Some(true) {
                restored_ids.insert(target.clone());
            } else {
                unrestored_ids.insert(target.clone());
            }
        }
    }
    for entry in spent_history_entries(doc, "voids")? {
        let target = entry
            .get_str("target")
            .filter(|s| !s.is_empty())
            .ok_or_else(|| perr("spent record void entry lacks target"))?
            .to_string();
        voided_ids.insert(target.clone());
        if entry.get_bool("returned_to_active_reserve") == Some(true) {
            restored_ids.insert(target.clone());
        } else {
            unrestored_ids.insert(target.clone());
        }
    }
    let mut current_spent: BTreeSet<String> = spent_map_ids.clone();
    current_spent.extend(attempt_spent_ids.iter().cloned());
    for id in unrestored_ids.difference(&restored_ids) {
        current_spent.insert(id.clone());
    }
    let restored_now: BTreeSet<String> = restored_ids.difference(&current_spent).cloned().collect();
    let to_vec = |set: &BTreeSet<String>| -> PValue {
        pv_str_array(&set.iter().cloned().collect::<Vec<_>>())
    };
    Ok(PValue::obj(vec![
        ("spent_map_ids_sorted", to_vec(&spent_map_ids)),
        ("attempt_spent_ids_sorted", to_vec(&attempt_spent_ids)),
        ("current_spent_ids_sorted", to_vec(&current_spent)),
        ("voided_ids_sorted", to_vec(&voided_ids)),
        ("voided_but_restored_ids_sorted", to_vec(&restored_now)),
        ("attempt_history", PValue::Arr(attempt_history)),
    ]))
}

fn value_truthy(value: &PValue) -> bool {
    match value {
        PValue::Null => false,
        PValue::Bool(b) => *b,
        PValue::Int(n) => *n != 0,
        PValue::UInt(n) => *n != 0,
        PValue::Float(n) => *n != 0.0,
        PValue::Str(s) => !s.is_empty(),
        PValue::Arr(a) => !a.is_empty(),
        PValue::Obj(o) => !o.is_empty(),
    }
}

pub fn load_ledger_analysis(root: &Path) -> Result<PValue, PopError> {
    let path = resolve(root, SPENT_REL);
    if !path.is_file() {
        return Ok(PValue::obj(vec![
            ("spent_map_ids_sorted", PValue::Arr(Vec::new())),
            ("attempt_spent_ids_sorted", PValue::Arr(Vec::new())),
            ("current_spent_ids_sorted", PValue::Arr(Vec::new())),
            ("voided_ids_sorted", PValue::Arr(Vec::new())),
            ("voided_but_restored_ids_sorted", PValue::Arr(Vec::new())),
            ("attempt_history", PValue::Arr(Vec::new())),
        ]));
    }
    let raw = fs::read(&path).map_err(|e| perr(format!("spent record unreadable: {e}")))?;
    let doc = parse_json_bytes(&raw, "spent record unreadable")?;
    analyze_spent_ledger(&doc)
}

fn string_list(value: Option<&PValue>) -> Vec<String> {
    value
        .and_then(PValue::as_arr)
        .map(|items| {
            items
                .iter()
                .map(|v| v.as_str().unwrap_or("").to_string())
                .collect()
        })
        .unwrap_or_default()
}

pub fn load_spent(
    root: &Path,
    reserve_tasks: &[String],
    reserve_raw: &[u8],
    task_list_sha: &str,
    override_doc: Option<(PValue, Vec<u8>)>,
) -> Result<(PValue, Vec<u8>), PopError> {
    let (doc, raw) = match override_doc {
        Some((doc, raw)) => {
            if !matches!(doc, PValue::Obj(_)) {
                return Err(perr("spent override is not a JSON object"));
            }
            (doc, raw)
        }
        None => {
            let path = resolve(root, SPENT_REL);
            if !path.is_file() {
                return Err(perr(format!("spent record missing: {SPENT_REL}")));
            }
            let raw = fs::read(&path).map_err(|e| perr(format!("spent record unreadable: {e}")))?;
            let doc = parse_json_bytes(&raw, "spent record unreadable")?;
            (doc, raw)
        }
    };
    if doc.get("spent").and_then(PValue::as_obj).is_none() {
        return Err(perr("spent record has no spent mapping"));
    }
    let analysis = analyze_spent_ledger(&doc)?;
    let current = string_list(analysis.get("current_spent_ids_sorted"));
    let reserve_set: BTreeSet<String> = reserve_tasks.iter().cloned().collect();
    let overlap: Vec<String> = current
        .into_iter()
        .filter(|id| reserve_set.contains(id))
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect();
    if !overlap.is_empty() {
        return Err(perr(format!(
            "active reserve overlaps spent record: {}",
            overlap.join(", ")
        )));
    }
    if let Some(value) = doc.get("active_size") {
        if !value.is_null() && value.as_i64() != Some(reserve_tasks.len() as i64) {
            return Err(perr(format!(
                "spent record active_size mismatch: {} != {}",
                py_repr(Some(value)),
                reserve_tasks.len()
            )));
        }
    }
    if let Some(value) = doc.get("active_file_sha256") {
        if !value.is_null() && value.as_str() != Some(sha256_bytes(reserve_raw).as_str()) {
            return Err(perr(
                "spent record active_file_sha256 does not match active reserve",
            ));
        }
    }
    if let Some(value) = doc.get("active_task_list_sha256") {
        if !value.is_null() && value.as_str() != Some(task_list_sha) {
            return Err(perr(
                "spent record active_task_list_sha256 does not match active reserve",
            ));
        }
    }
    Ok((doc, raw))
}

pub fn load_classification(
    root: &Path,
    reserve_tasks: &[String],
) -> Result<(PValue, Vec<u8>, BTreeMap<String, PValue>), PopError> {
    let path = resolve(root, CLASSIFICATION_REL);
    if !path.is_file() {
        return Err(perr(format!(
            "classification file missing: {CLASSIFICATION_REL}"
        )));
    }
    let raw = fs::read(&path).map_err(|e| perr(format!("classification unreadable: {e}")))?;
    let doc = parse_json_bytes(&raw, "classification unreadable")?;
    let rows = doc
        .get_arr("rows")
        .ok_or_else(|| perr("classification has no rows list"))?;
    let mut by_task: BTreeMap<String, PValue> = BTreeMap::new();
    for row in rows {
        if !matches!(row, PValue::Obj(_)) {
            return Err(perr("classification row is not an object"));
        }
        let task = row
            .get_str("task")
            .filter(|s| !s.is_empty())
            .ok_or_else(|| perr("classification row missing task"))?;
        if by_task.contains_key(task) {
            return Err(perr(format!("duplicate classification row: {task}")));
        }
        by_task.insert(task.to_string(), row.clone());
    }
    let reserve_set: BTreeSet<String> = reserve_tasks.iter().cloned().collect();
    let missing: Vec<String> = reserve_set
        .iter()
        .filter(|task| !by_task.contains_key(*task))
        .cloned()
        .collect();
    if !missing.is_empty() {
        return Err(perr(format!(
            "classification missing active reserve id(s): {}",
            missing.join(", ")
        )));
    }
    for task in reserve_tasks {
        let row = &by_task[task];
        let shape_ok = row
            .get_str("query_shape_class")
            .map(|s| !s.is_empty())
            .unwrap_or(false);
        if !shape_ok {
            return Err(perr(format!(
                "classification row lacks query_shape_class: {task}"
            )));
        }
        let arch = task.split('.').next().unwrap_or("");
        if row.get_str("arch") != Some(arch) {
            return Err(perr(format!(
                "classification arch mismatch for {task}: {} != {}",
                py_repr(row.get("arch")),
                py_repr(Some(&PValue::Str(arch.to_string())))
            )));
        }
        let query_sha = row.get_str("query_sha256").unwrap_or("");
        if !is_sha256(query_sha) {
            return Err(perr(format!(
                "classification row lacks valid query_sha256: {task}"
            )));
        }
    }
    Ok((doc, raw, by_task))
}

fn arch_matches(witness: &PValue, arch: &str) -> bool {
    match witness.get("arch") {
        None | Some(PValue::Null) => true,
        Some(PValue::Str(s)) => s.is_empty() || s == "any" || s == arch,
        _ => false,
    }
}

pub fn load_target_contracts_v4(
    root: &Path,
    override_doc: Option<(PValue, Vec<u8>)>,
) -> Result<(PValue, Vec<u8>), PopError> {
    let (document, raw) = match override_doc {
        Some((document, raw)) => (document, raw),
        None => {
            let path = resolve(root, TARGET_CONTRACTS_V4_REL);
            if !path.is_file() {
                return Err(perr(format!(
                    "v4 target contracts missing: {TARGET_CONTRACTS_V4_REL}"
                )));
            }
            let raw = fs::read(&path)
                .map_err(|e| perr(format!("v4 target contracts unreadable: {e}")))?;
            let document = parse_json_bytes(&raw, "v4 target contracts unreadable")?;
            (document, raw)
        }
    };
    if document.get_str("schema") != Some(reserve_scope::TARGET_CONTRACTS_SCHEMA_V4) {
        return Err(perr(format!(
            "v4 target contracts schema mismatch: {}",
            py_repr(document.get("schema"))
        )));
    }
    if document.get_str("rule_version") != Some(reserve_scope::WITNESS_RULE_VERSION_V4) {
        return Err(perr(format!(
            "v4 target contracts rule_version mismatch: {}",
            py_repr(document.get("rule_version"))
        )));
    }
    let rows = document
        .get("rows")
        .and_then(PValue::as_arr)
        .filter(|rows| !rows.is_empty())
        .ok_or_else(|| perr("v4 target contracts has no rows list"))?;
    let _ = rows;
    Ok((document, raw))
}

pub fn validate_private_dev_witness(
    witness: &PValue,
    reserve_tasks: &BTreeSet<String>,
    classification_tasks: &BTreeSet<String>,
    candidate_task: &str,
    root: &Path,
) -> (bool, String) {
    let (ok, reason) = reserve_scope::validate_witness(witness, root);
    if !ok {
        return (false, reason);
    }
    if witness.get_str("source_class") != Some("private_dev_corpus") {
        return (
            false,
            format!(
                "Population B requires source_class=private_dev_corpus, got {}",
                py_repr(witness.get("source_class"))
            ),
        );
    }
    if witness.get_bool("human_proof_consulted") != Some(false) {
        return (
            false,
            "Population B witness must record human_proof_consulted=false explicitly".to_string(),
        );
    }
    let wtask = py_str(witness.get("task"));
    let routine = py_str(witness.get("routine"));
    if wtask == candidate_task || reserve_tasks.contains(&wtask) || reserve_tasks.contains(&routine)
    {
        return (
            false,
            "the protected reserve target cannot witness itself (reserve id named by witness)"
                .to_string(),
        );
    }
    if classification_tasks.contains(&wtask) {
        return (
            false,
            "witness names a benchmark/reserve classification task; a B witness must be a non-benchmark private/development instance"
                .to_string(),
        );
    }
    (
        true,
        "valid kernel-checked non-benchmark private/dev same-shape witness".to_string(),
    )
}

fn assignment_snapshot_from_existing(
    existing: &PValue,
    tasks: &[String],
) -> Result<BTreeMap<String, (String, bool, String)>, PopError> {
    let rows = existing
        .get_arr("rows")
        .ok_or_else(|| perr("existing registry has no rows list"))?;
    let mut by_task: BTreeMap<String, PValue> = BTreeMap::new();
    for row in rows {
        if let Some(task) = row.get_str("task") {
            by_task.insert(task.to_string(), row.clone());
        }
    }
    let missing: Vec<String> = tasks
        .iter()
        .filter(|task| !by_task.contains_key(*task))
        .cloned()
        .collect();
    let task_set: BTreeSet<String> = tasks.iter().cloned().collect();
    let extra: Vec<String> = by_task
        .keys()
        .filter(|task| !task_set.contains(*task))
        .cloned()
        .collect();
    if !missing.is_empty() || !extra.is_empty() {
        return Err(perr(format!(
            "existing registry task set does not match active reserve: missing={} extra={}",
            py_list_repr(&missing),
            py_list_repr(&extra)
        )));
    }
    let mut snapshot = BTreeMap::new();
    for task in tasks {
        let row = &by_task[task];
        let assigned = row.get_str("assigned_population").unwrap_or("");
        if assigned != ASSIGNED_A && assigned != ASSIGNED_B {
            return Err(perr(format!(
                "existing registry bad assigned_population for {task}: {}",
                py_repr(row.get("assigned_population"))
            )));
        }
        let at_reg = row.get_bool("shape_supported_at_registration");
        let Some(at_reg) = at_reg else {
            return Err(perr(format!(
                "existing registry bad shape_supported_at_registration for {task}: {}",
                py_repr(row.get("shape_supported_at_registration"))
            )));
        };
        if (assigned == ASSIGNED_A) != at_reg {
            return Err(perr(format!(
                "existing registry assignment snapshot inconsistent for {task}: assigned={} shape_supported_at_registration={}",
                py_repr(row.get("assigned_population")),
                py_repr(row.get("shape_supported_at_registration"))
            )));
        }
        let reason = row.get_str("assignment_reason").unwrap_or("");
        if reason.is_empty() {
            return Err(perr(format!(
                "existing registry lacks assignment_reason for {task}"
            )));
        }
        snapshot.insert(
            task.clone(),
            (assigned.to_string(), at_reg, reason.to_string()),
        );
    }
    Ok(snapshot)
}

fn witness_valid_list(class_info: &PValue) -> Vec<PValue> {
    class_info
        .get_arr("valid_witnesses")
        .map(|items| items.to_vec())
        .unwrap_or_default()
}

fn filter_arch_witnesses(valid: &[PValue], arch: &str) -> Vec<PValue> {
    valid
        .iter()
        .filter(|w| arch_matches(w, arch))
        .cloned()
        .collect()
}

fn count_source_class(witnesses: &[PValue], class: &str) -> Vec<PValue> {
    witnesses
        .iter()
        .filter(|w| w.get_str("source_class") == Some(class))
        .cloned()
        .collect()
}

pub struct BuildOverrides {
    pub witness: Option<(PValue, Vec<u8>)>,
    pub contracts: Option<(PValue, Vec<u8>)>,
    pub reserve: Option<(PValue, Vec<u8>, String)>,
    pub spent: Option<(PValue, Vec<u8>)>,
}

impl Default for BuildOverrides {
    fn default() -> Self {
        BuildOverrides {
            witness: None,
            contracts: None,
            reserve: None,
            spent: None,
        }
    }
}

pub fn build_registry(
    root: &Path,
    existing: Option<&PValue>,
    witness_rule: &str,
    overrides: &BuildOverrides,
) -> Result<PValue, PopError> {
    let (reserve_doc, reserve_raw, task_list_sha) = match &overrides.reserve {
        Some((doc, raw, sha)) => (doc.clone(), raw.clone(), sha.clone()),
        None => load_reserve(root, None)?,
    };
    let tasks = string_array(reserve_doc.get("tasks"), "reserve tasks invalid")?;
    let reserve_tasks: BTreeSet<String> = tasks.iter().cloned().collect();
    let (spent_doc, spent_raw) = load_spent(
        root,
        &tasks,
        &reserve_raw,
        &task_list_sha,
        overrides.spent.clone(),
    )?;
    let (classification_doc, classification_raw, class_rows) = load_classification(root, &tasks)?;
    let classification_tasks: BTreeSet<String> = class_rows.keys().cloned().collect();
    let witnesses_path = resolve(root, WITNESSES_REL);
    let (witness_doc, witness_raw) = match &overrides.witness {
        Some((doc, raw)) => (doc.clone(), raw.clone()),
        None => {
            if !witnesses_path.is_file() {
                return Err(perr(format!("witness document missing: {WITNESSES_REL}")));
            }
            let raw = fs::read(&witnesses_path).map_err(|e| perr(e.to_string()))?;
            let doc =
                reserve_scope::load_witnesses(root, Some(&witnesses_path)).map_err(|e| perr(e))?;
            (doc, raw)
        }
    };
    let snapshot = match existing {
        Some(doc) => Some(assignment_snapshot_from_existing(doc, &tasks)?),
        None => None,
    };
    let contracts_doc = if witness_rule == "v4" {
        Some(load_target_contracts_v4(root, overrides.contracts.clone())?.0)
    } else {
        None
    };
    let mut class_cache: BTreeMap<String, PValue> = BTreeMap::new();
    let mut rows: Vec<PValue> = Vec::new();
    for task in &tasks {
        let class_row = &class_rows[task];
        let shape_class = class_row
            .get_str("query_shape_class")
            .unwrap_or("")
            .to_string();
        let arch = class_row.get_str("arch").unwrap_or("").to_string();
        let row_for_eval = PValue::obj(vec![
            ("task", PValue::Str(task.clone())),
            ("arch", PValue::Str(arch.clone())),
            ("query_shape_class", PValue::Str(shape_class.clone())),
        ]);
        let (evaluation, class_info) = if witness_rule == "v4" {
            let contracts = contracts_doc.as_ref().unwrap();
            let evaluation =
                reserve_scope::evaluate_candidate_v4(&row_for_eval, &witness_doc, contracts, root);
            let class_info = PValue::obj(vec![(
                "valid_witnesses",
                PValue::Arr(witness_valid_list(&evaluation)),
            )]);
            (evaluation, class_info)
        } else {
            let evaluation = reserve_scope::evaluate_candidate(&row_for_eval, &witness_doc, root);
            if !class_cache.contains_key(&shape_class) {
                class_cache.insert(
                    shape_class.clone(),
                    reserve_scope::evaluate_class(&shape_class, &witness_doc, root),
                );
            }
            let class_info = class_cache[&shape_class].clone();
            (evaluation, class_info)
        };
        let valid_witnesses = witness_valid_list(&class_info);
        let arch_witnesses = filter_arch_witnesses(&valid_witnesses, &arch);
        let exposed = count_source_class(&arch_witnesses, "exposed");
        let private = count_source_class(&arch_witnesses, "private_dev_corpus");
        let mut private_valid = Vec::new();
        let mut private_reasons = Vec::new();
        for witness in &private {
            let (ok, reason) = validate_private_dev_witness(
                witness,
                &reserve_tasks,
                &classification_tasks,
                task,
                root,
            );
            if ok {
                private_valid.push(witness.clone());
            } else {
                private_reasons.push(format!("{}: {reason}", py_str(witness.get("task"))));
            }
        }
        let shape_supported_now = evaluation.get_bool("in_scope") == Some(true);
        let private_dev_ready = !private_valid.is_empty();
        let eval_reason = py_str(evaluation.get("reason"));
        let (assigned, supported_at_reg, assignment_reason) = if let Some(snapshot) = &snapshot {
            let (assigned, supported, reason) = snapshot[task].clone();
            (assigned, supported, reason)
        } else {
            let supported_at_reg = shape_supported_now;
            if supported_at_reg {
                (
                    ASSIGNED_A.to_string(),
                    supported_at_reg,
                    format!(
                        "assigned Population A at registration: typed query shape {} has a valid kernel-checked same-shape witness ({eval_reason})",
                        crate::tools::gov_util::py_repr(&shape_class)
                    ),
                )
            } else {
                (
                    ASSIGNED_B.to_string(),
                    supported_at_reg,
                    format!(
                        "assigned Population B at registration: typed query shape {} had no valid kernel-checked same-shape witness ({eval_reason}); held pending a separately preregistered protocol",
                        crate::tools::gov_util::py_repr(&shape_class)
                    ),
                )
            }
        };
        let (eligible, eligibility_reason, spend_block, spendable) = if assigned == ASSIGNED_A {
            if shape_supported_now {
                (
                    true,
                    format!(
                        "Population A eligible: valid kernel-checked same-shape witness ({eval_reason})"
                    ),
                    "none: witness-backed Population A selection may proceed under the existing preregistration/preflight protocol".to_string(),
                    true,
                )
            } else {
                (
                    false,
                    format!("Population A ineligible: {eval_reason}"),
                    "no valid kernel-checked same-shape witness for this assigned Population A id"
                        .to_string(),
                    false,
                )
            }
        } else {
            if !private_dev_ready {
                let detail = if !private_reasons.is_empty() {
                    sorted_unique(private_reasons.iter().cloned()).join("; ")
                } else {
                    eval_reason.clone()
                };
                (
                    false,
                    format!(
                        "Population B held: no valid kernel-checked non-benchmark private/development same-shape witness ({detail})"
                    ),
                    "Population B cannot be spent under the current frozen constructors; requires a separately preregistered Population B protocol and a valid non-benchmark private/development same-shape witness".to_string(),
                    false,
                )
            } else {
                (
                    false,
                    "Population B held: valid private/dev same-shape witness is present but a separately preregistered Population B protocol is required".to_string(),
                    "Population B cannot be spent under the current frozen constructors; requires a separately preregistered Population B protocol and a valid non-benchmark private/development same-shape witness".to_string(),
                    false,
                )
            }
        };
        let migration_blocked = assigned == ASSIGNED_B && shape_supported_now;
        let source_classes: BTreeSet<String> = arch_witnesses
            .iter()
            .map(|w| py_str(w.get("source_class")))
            .collect();
        let mut row_doc = PValue::obj(vec![
            ("task", PValue::Str(task.clone())),
            ("arch", PValue::Str(arch)),
            (
                "op",
                PValue::Str(class_row.get_str("op").unwrap_or("").to_string()),
            ),
            (
                "family",
                PValue::Str(class_row.get_str("family").unwrap_or("").to_string()),
            ),
            ("query_shape_class", PValue::Str(shape_class)),
            (
                "query_sha256",
                PValue::Str(class_row.get_str("query_sha256").unwrap_or("").to_string()),
            ),
            ("assigned_population", PValue::Str(assigned)),
            ("assignment_reason", PValue::Str(assignment_reason)),
            (
                "shape_supported_at_registration",
                PValue::Bool(supported_at_reg),
            ),
            ("shape_supported_now", PValue::Bool(shape_supported_now)),
            (
                "capability_changed_since_registration",
                PValue::Bool(shape_supported_now != supported_at_reg),
            ),
            ("migration_blocked", PValue::Bool(migration_blocked)),
            (
                "valid_witness_count_in_class",
                PValue::int(valid_witnesses.len() as i64),
            ),
            (
                "valid_witness_count_for_arch",
                PValue::int(arch_witnesses.len() as i64),
            ),
            (
                "witness_source_classes",
                pv_str_array(&source_classes.into_iter().collect::<Vec<_>>()),
            ),
            ("exposed_witness_count", PValue::int(exposed.len() as i64)),
            (
                "private_dev_corpus_witness_count",
                PValue::int(private.len() as i64),
            ),
            ("private_dev_witness_ready", PValue::Bool(private_dev_ready)),
            (
                "private_dev_witness_tasks",
                pv_str_array(&sorted_unique(
                    private_valid
                        .iter()
                        .map(|w| py_str(w.get("task")))
                        .collect::<Vec<_>>(),
                )),
            ),
            (
                "private_dev_witness_rejections",
                pv_str_array(&sorted_unique(private_reasons)),
            ),
            (
                "eligibility",
                PValue::obj(vec![
                    ("eligible", PValue::Bool(eligible)),
                    ("reason", PValue::Str(eligibility_reason)),
                ]),
            ),
            ("spendable", PValue::Bool(spendable)),
            ("spend_block_reason", PValue::Str(spend_block)),
        ]);
        if witness_rule == "v4" {
            row_doc.set(
                "v4_eligible",
                PValue::Bool(evaluation.get_bool("in_scope") == Some(true)),
            );
            row_doc.set("v4_reason", PValue::Str(py_str(evaluation.get("reason"))));
            let rejections: Vec<String> = evaluation
                .get_arr("invalid_witnesses")
                .map(|items| {
                    items
                        .iter()
                        .map(|item| {
                            format!(
                                "{}: {}",
                                py_str(item.get("task")),
                                py_str(item.get("reason"))
                            )
                        })
                        .collect()
                })
                .unwrap_or_default();
            row_doc.set(
                "v4_witness_rejections",
                pv_str_array(&sorted_unique(rejections)),
            );
        }
        rows.push(row_doc);
    }
    rows.sort_by(|a, b| {
        a.get_str("task")
            .unwrap_or("")
            .cmp(b.get_str("task").unwrap_or(""))
    });
    let assigned_a: Vec<String> = rows
        .iter()
        .filter(|r| r.get_str("assigned_population") == Some(ASSIGNED_A))
        .map(|r| r.get_str("task").unwrap_or("").to_string())
        .collect();
    let assigned_b: Vec<String> = rows
        .iter()
        .filter(|r| r.get_str("assigned_population") == Some(ASSIGNED_B))
        .map(|r| r.get_str("task").unwrap_or("").to_string())
        .collect();
    let eligible_a: Vec<String> = rows
        .iter()
        .filter(|r| {
            r.get_str("assigned_population") == Some(ASSIGNED_A)
                && r.get("eligibility").and_then(|e| e.get_bool("eligible")) == Some(true)
        })
        .map(|r| r.get_str("task").unwrap_or("").to_string())
        .collect();
    let private_ready_b: Vec<String> = rows
        .iter()
        .filter(|r| {
            r.get_str("assigned_population") == Some(ASSIGNED_B)
                && r.get_bool("private_dev_witness_ready") == Some(true)
        })
        .map(|r| r.get_str("task").unwrap_or("").to_string())
        .collect();
    let eligible_b: Vec<String> = Vec::new();
    let spendable_ids: Vec<String> = rows
        .iter()
        .filter(|r| r.get_bool("spendable") == Some(true))
        .map(|r| r.get_str("task").unwrap_or("").to_string())
        .collect();
    let spent_map_len = spent_doc
        .get("spent")
        .and_then(PValue::as_obj)
        .map(|m| m.len())
        .unwrap_or(0);

    let freeze_policy = PValue::obj(vec![
        ("registry_has_no_timestamp", PValue::Bool(true)),
        ("registry_has_no_self_hash", PValue::Bool(true)),
        (
            "self_hash_policy",
            PValue::str("This file never embeds its own sha256. Compute sha256 externally and record it in the receipt and in a separate preregistration file."),
        ),
        (
            "anchor_sequence",
            PValue::Arr(vec![
                PValue::str("Generate the registry deterministically and compute its sha256."),
                PValue::str("Record registry sha256, selected ids (or explicit empty selection), exact commands, freeze commit and source digests in a separate deterministic preregistration JSON built without timestamps or self-hashes."),
                PValue::str("Fix the preregistration bytes, compute their sha256, and OTS-anchor them to preregistration.json.ots BEFORE preflight and BEFORE any spend/run."),
                PValue::str("Never edit or regenerate a file after it is anchored: any change in any source digest (reserve, witness table, classification, selection, freeze) is a new freeze with a new preregistration file/hash and a new run. Do not overwrite an existing .ots anchor."),
                PValue::str("Archive the active reserve byte-identically before any spend; apply spend only after the preregistration anchor and through the existing jail/preflight protocol."),
            ]),
        ),
        (
            "ordering_rule",
            PValue::str("mtime/preregistration bytes fixed and OTS-anchored before preflight stamp and before any selected answer/result file is written"),
        ),
        ("assignment_policy", PValue::str(ASSIGNMENT_RULE)),
        (
            "migration_policy",
            PValue::str("An id's assigned_population is frozen once registered. Capability reclassification may change shape_supported_now and eligibility only. A Population B id that becomes supported is NOT migrated to A and cannot be spent under A; it stays B and needs the separate preregistered B protocol. Any reassignment or partition change requires a new versioned preregistration committed and anchored before any run, never a silent edit."),
        ),
    ]);

    let sources = PValue::obj(vec![
        (
            "reserve",
            PValue::obj(vec![
                ("path", PValue::str(RESERVE_REL)),
                ("file_sha256", PValue::str(sha256_bytes(&reserve_raw))),
                ("size", PValue::int(tasks.len() as i64)),
                ("task_list_sha256", PValue::str(task_list_sha.clone())),
            ]),
        ),
        (
            "witnesses",
            PValue::obj(vec![
                ("path", PValue::str(WITNESSES_REL)),
                ("file_sha256", PValue::str(sha256_bytes(&witness_raw))),
                (
                    "schema",
                    witness_doc.get("schema").cloned().unwrap_or(PValue::Null),
                ),
            ]),
        ),
        (
            "classification",
            PValue::obj(vec![
                ("path", PValue::str(CLASSIFICATION_REL)),
                (
                    "file_sha256",
                    PValue::str(sha256_bytes(&classification_raw)),
                ),
                (
                    "generated_by",
                    classification_doc
                        .get("generated_by")
                        .cloned()
                        .unwrap_or(PValue::Null),
                ),
                ("public_statement_only", PValue::Bool(true)),
                (
                    "note",
                    PValue::str("Static XCII.678 classification from public query strings only; no human proof was opened or read."),
                ),
            ]),
        ),
        (
            "spent",
            PValue::obj(vec![
                ("path", PValue::str(SPENT_REL)),
                ("file_sha256", PValue::str(sha256_bytes(&spent_raw))),
                ("spent_count", PValue::int(spent_map_len as i64)),
                ("active_size", PValue::int(tasks.len() as i64)),
            ]),
        ),
    ]);

    let partition = PValue::obj(vec![
        ("rule", PValue::str(ASSIGNMENT_RULE)),
        ("total", PValue::int(tasks.len() as i64)),
        ("A", pv_str_array(&assigned_a)),
        ("B", pv_str_array(&assigned_b)),
        (
            "counts",
            PValue::obj(vec![
                ("A", PValue::int(assigned_a.len() as i64)),
                ("B", PValue::int(assigned_b.len() as i64)),
                ("total", PValue::int(tasks.len() as i64)),
            ]),
        ),
        (
            "disjoint",
            PValue::Bool(
                assigned_a
                    .iter()
                    .collect::<BTreeSet<_>>()
                    .is_disjoint(&assigned_b.iter().collect()),
            ),
        ),
        (
            "exhaustive",
            PValue::Bool({
                let mut combined = assigned_a.clone();
                combined.extend(assigned_b.iter().cloned());
                combined.sort();
                combined == tasks
            }),
        ),
        ("assignment_frozen", PValue::Bool(true)),
    ]);

    let spendable_a: Vec<String> = rows
        .iter()
        .filter(|r| {
            r.get_str("assigned_population") == Some(ASSIGNED_A)
                && r.get_bool("spendable") == Some(true)
        })
        .map(|r| r.get_str("task").unwrap_or("").to_string())
        .collect();

    let populations = PValue::obj(vec![
        (
            "A",
            PValue::obj(vec![
                (
                    "label",
                    PValue::str("supported-shape reliability and implementation generalisation"),
                ),
                (
                    "purpose",
                    PValue::str("Measure reliability and implementation generalisation on specification shapes already supported by the frozen constructor."),
                ),
                (
                    "definition",
                    PValue::str("Ids whose typed query shape has a valid kernel-checked witness on an exposed target or a private/development-corpus routine of the exact same typed query shape and arch."),
                ),
                ("assigned_ids_sorted", pv_str_array(&assigned_a)),
                ("assigned_count", PValue::int(assigned_a.len() as i64)),
                (
                    "eligibility_rule",
                    PValue::str("assigned_population == A AND tools/reserve_scope.evaluate_candidate reports in_scope=true against the canonical witness table at selection time (same typed query shape and arch; verdict status=checked; cited receipt digest verified)."),
                ),
                ("selection_rule", PValue::str(SELECTION_RULE_A)),
                ("ordering", PValue::str("lexicographic by task id")),
                ("max_targets", PValue::int(MAX_TARGETS)),
                ("current_eligible_ids_sorted", pv_str_array(&eligible_a)),
                ("current_eligible_count", PValue::int(eligible_a.len() as i64)),
                ("spendable_ids_sorted", pv_str_array(&spendable_a)),
                ("spend_permitted", PValue::Bool(!eligible_a.is_empty())),
                (
                    "spend_statement",
                    PValue::str(if eligible_a.is_empty() {
                        "no Population A id currently has a valid kernel-checked same-shape witness; select nothing and spend nothing".to_string()
                    } else {
                        format!(
                            "{} witness-backed Population A id(s) are eligible for selection under the preregistered cap",
                            eligible_a.len()
                        )
                    }),
                ),
            ]),
        ),
        (
            "B",
            PValue::obj(vec![
                (
                    "label",
                    PValue::str("previously unsupported-shape mathematical discovery and algorithmic generalisation"),
                ),
                (
                    "purpose",
                    PValue::str("Measure mathematical discovery and algorithmic generalisation on specification shapes that were unsupported at registration."),
                ),
                (
                    "definition",
                    PValue::str("A preregistered held-out population of target ids whose typed query shapes are unsupported at registration (static public-statement classification only) and therefore lack a same-shape kernel-checked witness at registration."),
                ),
                ("assigned_ids_sorted", pv_str_array(&assigned_b)),
                ("assigned_count", PValue::int(assigned_b.len() as i64)),
                (
                    "eligibility_rule",
                    PValue::str("assigned_population == B AND a separately preregistered Population B protocol is active AND the canonical witness table records a valid kernel-checked witness for the exact same typed query shape and arch on a non-benchmark private/development instance (source_class=private_dev_corpus, human_proof_consulted=false, witness task/routine is neither the reserve target nor a benchmark classification task). By construction no B id is spendable under the current frozen constructors."),
                ),
                ("selection_rule", PValue::str(SELECTION_RULE_B)),
                ("ordering", PValue::str("lexicographic by task id")),
                ("max_targets", PValue::int(MAX_TARGETS)),
                ("requires_private_dev_corpus_witness", PValue::Bool(true)),
                ("requires_separate_preregistered_protocol", PValue::Bool(true)),
                ("separate_protocol_schema", PValue::str(B_PROTOCOL_SCHEMA)),
                ("b_protocol_present_in_registry", PValue::Bool(false)),
                (
                    "private_dev_witness_ready_ids_sorted",
                    pv_str_array(&private_ready_b),
                ),
                (
                    "private_dev_witness_ready_count",
                    PValue::int(private_ready_b.len() as i64),
                ),
                ("current_eligible_ids_sorted", pv_str_array(&eligible_b)),
                ("current_eligible_count", PValue::int(0)),
                ("spendable_ids_sorted", PValue::Arr(Vec::new())),
                ("spend_permitted", PValue::Bool(false)),
                (
                    "spend_statement",
                    PValue::str("Population B is held: no reserve spend is permitted under the current frozen constructors; a B id becomes eligible only after a constructor demonstrates a kernel-checked witness on a same-shaped non-benchmark private/development instance and a separate Population B protocol is preregistered and anchored; no spend is made"),
                ),
            ]),
        ),
    ]);

    let rules = PValue::obj(vec![
        ("ordering", PValue::str("lexicographic ascending by full task id")),
        ("batch_cap", PValue::int(MAX_TARGETS)),
        (
            "batch_cap_note",
            PValue::str("at most 4 targets per preregistered run; cap may not be raised in a run"),
        ),
        ("no_retry", PValue::Bool(true)),
        (
            "no_retry_rule",
            PValue::str("Each selected target is attempted once. A refusal, residual, crash or cap is recorded as the result; it is never retried in the same or a new run."),
        ),
        ("no_cherry_pick", PValue::Bool(true)),
        (
            "no_cherry_pick_rule",
            PValue::str("Every selected id is reported including refused/residual/crashed rows; no post-hoc dropping, replacement, or selection of a subset from a run."),
        ),
        ("no_rerun", PValue::Bool(true)),
        (
            "no_rerun_rule",
            PValue::str("A spent reserve id is removed from the active reserve and never re-entered, re-selected or rerun on another engine; a new engine needs a fresh preregistered reserve selection from unspent ids."),
        ),
        ("no_spend_without_witness", PValue::Bool(true)),
        (
            "no_spend_without_witness_rule",
            PValue::str("No reserve id may be selected or spent without a valid kernel-checked same-shape witness for its assigned population; Population B additionally requires a separately preregistered protocol."),
        ),
        ("no_silent_migration", PValue::Bool(true)),
        ("static_classification_no_human_proofs", PValue::Bool(true)),
        ("isolation_required", PValue::Bool(true)),
        ("preflight_required", PValue::Bool(true)),
        ("preflight_ok_required", PValue::Bool(true)),
        ("jail_required", PValue::Bool(true)),
        (
            "preflight_gates",
            PValue::Arr(vec![
                PValue::str("blindness (with explicit publicly-enumerated-reserve relaxation declaration; no blindness claim)"),
                PValue::str("freeze_identity (immutable commit SHA and verified emitters)"),
                PValue::str("jail_selftest"),
                PValue::str("digest_pins (targets, queries, manifests, guard/frozen/attestation, registry)"),
                PValue::str("reserve (active reserve disjoint from spent record and selected population)"),
            ]),
        ),
        (
            "isolation_rules",
            PValue::Arr(vec![
                PValue::str("Run only inside the existing jailed sealed harness with proof roots locked."),
                PValue::str("No network, no human proof access, no development-corpus mutation."),
                PValue::str("No kernel run in the orchestrator foreground; one capped process at a time."),
                PValue::str("Each heavy command runs through tools/cap.sh with the recorded cap and timeout; a fired cap is a recorded result, never silently retried."),
            ]),
        ),
        (
            "result_schema",
            PValue::obj(vec![
                (
                    "columns",
                    PValue::Arr(
                        [
                            "task","assigned_population","arch","op","family","query_shape_class","emitted","kernel_verdict","answer_sha256","answer_bytes","session_count","cap_fired","exposure_class","notes",
                        ].iter().map(|s| PValue::str(*s)).collect()
                    ),
                ),
                (
                    "emitted_definition",
                    PValue::str("emitted=true means only that the frozen emitter produced an answer inside the jail; it is not a proof and never fills kernel_verdict."),
                ),
                (
                    "kernel_verdict_values",
                    PValue::Arr(["not-run","checked","residual","missing","refused","unknown"].iter().map(|s| PValue::str(*s)).collect()),
                ),
                ("kernel_verdict_default", PValue::str("not-run")),
                (
                    "kernel_verdict_rule",
                    PValue::str("Kernel status belongs only in kernel_verdict. An emitter outcome must never be reported as proved/checked; a run that performs no kernel check leaves kernel_verdict=not-run."),
                ),
                (
                    "session_count_note",
                    PValue::str("session_count counts capped harness sessions (compile, link, kernel run and retries) recorded by tools/cap.sh for that population; it is not a count of target verdicts alone. Report session counts separately per population and pair them with the population's own row count."),
                ),
                (
                    "reporting_rule",
                    PValue::str("Report Population A and Population B separately with their own denominators, row tables and session counts. Never sum A+B into a single rate, never compare or pool a held-out reserve population with development-corpus results, and never describe Population B results as algorithmic discovery unless an actual private/development same-shape witness was recorded before the run."),
                ),
            ]),
        ),
        (
            "exposure_accounting",
            PValue::str("The protected reserve is publicly enumerated (not blind). Every spent reserve id becomes development-exposed permanently and is recorded in research/axis-a/sealed-reserve-spent.json and the exposure ledger; spent ids are removed from the active reserve and never reused. Results are reported with explicit exposure class and no independent-synthesis claim beyond what the preregistered protocol supports."),
        ),
    ]);

    let counts = PValue::obj(vec![
        ("total", PValue::int(rows.len() as i64)),
        ("assigned_A", PValue::int(assigned_a.len() as i64)),
        ("assigned_B", PValue::int(assigned_b.len() as i64)),
        ("eligible_A", PValue::int(eligible_a.len() as i64)),
        ("eligible_B", PValue::int(eligible_b.len() as i64)),
        (
            "private_dev_witness_ready_B",
            PValue::int(private_ready_b.len() as i64),
        ),
        ("spendable_total", PValue::int(spendable_ids.len() as i64)),
        ("reserve_spent_this_operation", PValue::int(0)),
    ]);

    let spend = PValue::obj(vec![
        ("reserve_spent", PValue::Bool(false)),
        ("spent_this_operation", PValue::int(0)),
        ("targets_json_modified", PValue::Bool(false)),
        ("spent_record_modified", PValue::Bool(false)),
        ("spendable_ids_sorted", pv_str_array(&spendable_ids)),
        (
            "statement",
            PValue::str("Registering the two populations spends no reserve id. No targets.json, spent record, coverage cell or reserve task list was modified."),
        ),
    ]);

    Ok(PValue::obj(vec![
        ("schema", PValue::str(SCHEMA)),
        (
            "generated_for",
            PValue::str("T11.112.3 (XCII.705) two complementary protected evaluation populations"),
        ),
        ("generated_by", PValue::str("tools/reserve_populations.py")),
        ("protocol_version", PValue::str("reserve-populations/v1")),
        ("freeze_policy", freeze_policy),
        ("sources", sources),
        ("partition", partition),
        ("populations", populations),
        ("rules", rules),
        ("counts", counts),
        ("spend", spend),
        ("rows", PValue::Arr(rows)),
    ]))
}

pub fn build_registry_v2(
    root: &Path,
    existing: Option<&PValue>,
    overrides: &BuildOverrides,
) -> Result<PValue, PopError> {
    let mut doc = build_registry(root, existing, "v1", overrides)?;
    doc.set("schema", PValue::str(SCHEMA_V2));
    doc.set(
        "generated_for",
        PValue::str("T11.114.1 (XCII.715) witness-backed v2 reserve-population preregistration"),
    );
    doc.set("protocol_version", PValue::str("reserve-populations/v2"));
    if let Some(freeze) = doc.get_mut("freeze_policy") {
        freeze.set("assignment_policy", PValue::str(ASSIGNMENT_RULE_V2));
        freeze.set("migration_policy", PValue::str(MIGRATION_POLICY_V2));
        freeze.set(
            "supersedes_for_new_preregistration_only",
            PValue::str(
                "research/sealed/reserve-populations.json (v1 remains frozen and unchanged)",
            ),
        );
    }
    if let Some(partition) = doc.get_mut("partition") {
        partition.set("rule", PValue::str(ASSIGNMENT_RULE_V2));
    }
    if let Some(populations) = doc.get_mut("populations") {
        for name in ["A", "B"] {
            if let Some(pop) = populations.get_mut(name) {
                pop.set("assignment_rule", PValue::str(ASSIGNMENT_RULE_V2));
                pop.set("version", PValue::str("reserve-populations/v2"));
            }
        }
    }
    if let Some(spend) = doc.get_mut("spend") {
        spend.set(
            "statement",
            PValue::str("Registering the v2 populations spends no reserve id. No targets.json, spent record, coverage cell, v1 registry or reserve task list was modified."),
        );
    }
    Ok(doc)
}

pub fn build_registry_v3(
    root: &Path,
    existing: Option<&PValue>,
    overrides: &BuildOverrides,
) -> Result<PValue, PopError> {
    let mut doc = build_registry(root, existing, "v1", overrides)?;
    doc.set("schema", PValue::str(SCHEMA_V3));
    doc.set(
        "generated_for",
        PValue::str("T11.114.2 (XCII.716) witness-backed v3 reserve-population preregistration"),
    );
    doc.set("protocol_version", PValue::str("reserve-populations/v3"));
    if let Some(freeze) = doc.get_mut("freeze_policy") {
        freeze.set("assignment_policy", PValue::str(ASSIGNMENT_RULE_V3));
        freeze.set("migration_policy", PValue::str(MIGRATION_POLICY_V3));
        freeze.set(
            "supersedes_for_new_preregistration_only",
            PValue::str("research/sealed/reserve-populations.json (v1) and research/sealed/reserve-populations-v2.json (v2) remain frozen and unchanged"),
        );
    }
    if let Some(partition) = doc.get_mut("partition") {
        partition.set("rule", PValue::str(ASSIGNMENT_RULE_V3));
    }
    if let Some(populations) = doc.get_mut("populations") {
        for name in ["A", "B"] {
            if let Some(pop) = populations.get_mut(name) {
                pop.set("assignment_rule", PValue::str(ASSIGNMENT_RULE_V3));
                pop.set("version", PValue::str("reserve-populations/v3"));
            }
        }
    }
    if let Some(spend) = doc.get_mut("spend") {
        spend.set(
            "statement",
            PValue::str("Registering the v3 populations spends no reserve id. No targets.json, spent record, coverage cell, v1/v2 registry or reserve task list was modified."),
        );
    }
    Ok(doc)
}

pub fn build_registry_v4(
    root: &Path,
    existing: Option<&PValue>,
    overrides: &BuildOverrides,
) -> Result<PValue, PopError> {
    let mut doc = build_registry(root, existing, "v4", overrides)?;
    doc.set("schema", PValue::str(SCHEMA_V4));
    doc.set(
        "generated_for",
        PValue::str("T11.115.1 (XCII.718) v4 public-query precondition and modulus-class reserve-population preregistration"),
    );
    doc.set("protocol_version", PValue::str("reserve-populations/v4"));
    if let Some(freeze) = doc.get_mut("freeze_policy") {
        freeze.set("assignment_policy", PValue::str(ASSIGNMENT_RULE_V4));
        freeze.set("migration_policy", PValue::str(MIGRATION_POLICY_V4));
        freeze.set(
            "supersedes_for_new_preregistration_only",
            PValue::str("research/sealed/reserve-populations.json (v1), research/sealed/reserve-populations-v2.json (v2), and research/sealed/reserve-populations-v3.json (v3) remain frozen and unchanged"),
        );
    }
    if let Some(partition) = doc.get_mut("partition") {
        partition.set("rule", PValue::str(ASSIGNMENT_RULE_V4));
    }
    if let Some(populations) = doc.get_mut("populations") {
        for name in ["A", "B"] {
            if let Some(pop) = populations.get_mut(name) {
                pop.set("assignment_rule", PValue::str(ASSIGNMENT_RULE_V4));
                pop.set("version", PValue::str("reserve-populations/v4"));
            }
        }
    }
    let contracts_raw = match &overrides.contracts {
        Some((_doc, raw)) => raw.clone(),
        None => {
            let path = resolve(root, TARGET_CONTRACTS_V4_REL);
            if !path.is_file() {
                return Err(perr(format!(
                    "v4 target contracts missing: {TARGET_CONTRACTS_V4_REL}"
                )));
            }
            fs::read(&path).map_err(|e| perr(e.to_string()))?
        }
    };
    if let Some(sources) = doc.get_mut("sources") {
        sources.set(
            "target_contracts_v4",
            PValue::obj(vec![
                ("path", PValue::str(TARGET_CONTRACTS_V4_REL)),
                ("file_sha256", PValue::str(sha256_bytes(&contracts_raw))),
                (
                    "schema",
                    PValue::str(reserve_scope::TARGET_CONTRACTS_SCHEMA_V4),
                ),
                (
                    "rule_version",
                    PValue::str(reserve_scope::WITNESS_RULE_VERSION_V4),
                ),
            ]),
        );
    }
    if let Some(spend) = doc.get_mut("spend") {
        spend.set(
            "statement",
            PValue::str("Registering the v4 populations spends no reserve id. No targets.json, spent record, coverage cell, v1/v2/v3 registry or reserve task list was modified."),
        );
    }
    Ok(doc)
}

// ---------------------------------------------------------------------------
// verification
// ---------------------------------------------------------------------------

pub fn validate_structure(doc: &PValue, reserve_doc: &PValue) -> Result<(), PopError> {
    let schema = doc.get_str("schema").unwrap_or("");
    if ![SCHEMA, SCHEMA_V2, SCHEMA_V3, SCHEMA_V4].contains(&schema) {
        return Err(perr(format!(
            "registry schema mismatch: {}",
            py_repr(doc.get("schema"))
        )));
    }
    let tasks = string_array(reserve_doc.get("tasks"), "reserve tasks invalid")?;
    let rows = doc
        .get_arr("rows")
        .ok_or_else(|| perr("registry has no rows list"))?;
    let mut row_tasks: Vec<String> = rows
        .iter()
        .filter_map(|row| row.get_str("task").map(|s| s.to_string()))
        .collect();
    let mut sorted_tasks = tasks.clone();
    sorted_tasks.sort();
    row_tasks.sort();
    if row_tasks != sorted_tasks {
        return Err(perr(
            "registry rows do not match the active reserve task list",
        ));
    }
    let partition = doc
        .get("partition")
        .cloned()
        .unwrap_or(PValue::Obj(Vec::new()));
    let part_a = string_list(partition.get("A"));
    let part_b = string_list(partition.get("B"));
    if partition.get("A").and_then(PValue::as_arr).is_none()
        || partition.get("B").and_then(PValue::as_arr).is_none()
    {
        return Err(perr("registry partition lists missing"));
    }
    let mut sorted_a = part_a.clone();
    sorted_a.sort();
    let mut sorted_b = part_b.clone();
    sorted_b.sort();
    if sorted_a != part_a || sorted_b != part_b {
        return Err(perr("registry partition lists are not sorted"));
    }
    let set_a: BTreeSet<&String> = part_a.iter().collect();
    let set_b: BTreeSet<&String> = part_b.iter().collect();
    if !set_a.is_disjoint(&set_b) {
        return Err(perr("registry populations are not disjoint"));
    }
    let mut combined = part_a.clone();
    combined.extend(part_b.iter().cloned());
    combined.sort();
    let mut sorted_tasks_all = tasks.clone();
    sorted_tasks_all.sort();
    if combined != sorted_tasks_all {
        return Err(perr(
            "registry populations are not exhaustive over the 33 ids",
        ));
    }
    let expected_counts = PValue::obj(vec![
        ("A", PValue::int(part_a.len() as i64)),
        ("B", PValue::int(part_b.len() as i64)),
        ("total", PValue::int(tasks.len() as i64)),
    ]);
    if partition.get("counts") != Some(&expected_counts) {
        return Err(perr("registry partition counts inconsistent"));
    }
    if partition.get_bool("disjoint") != Some(true)
        || partition.get_bool("exhaustive") != Some(true)
    {
        return Err(perr("registry partition flags not true"));
    }
    for row in rows {
        let task = row.get_str("task").unwrap_or("");
        let assigned = row.get_str("assigned_population").unwrap_or("");
        if assigned == ASSIGNED_A && !part_a.iter().any(|t| t == task) {
            return Err(perr(format!(
                "row assigned A missing from partition A: {task}"
            )));
        }
        if assigned == ASSIGNED_B && !part_b.iter().any(|t| t == task) {
            return Err(perr(format!(
                "row assigned B missing from partition B: {task}"
            )));
        }
        if assigned == ASSIGNED_B && row.get_bool("spendable") != Some(false) {
            return Err(perr(format!(
                "Population B row must not be spendable in the static registry: {task}"
            )));
        }
        if row.get_bool("spendable").is_none() {
            return Err(perr(format!("row spendable is not boolean: {task}")));
        }
    }
    let counts = doc
        .get("counts")
        .cloned()
        .unwrap_or(PValue::Obj(Vec::new()));
    if counts.get_i64("total") != Some(tasks.len() as i64) {
        return Err(perr("registry total count mismatch"));
    }
    if counts.get_i64("assigned_A") != Some(part_a.len() as i64)
        || counts.get_i64("assigned_B") != Some(part_b.len() as i64)
    {
        return Err(perr("registry assigned counts mismatch"));
    }
    if counts.get_i64("reserve_spent_this_operation") != Some(0) {
        return Err(perr("registry claims a reserve spend"));
    }
    let spend = doc.get("spend").cloned().unwrap_or(PValue::Obj(Vec::new()));
    if spend.get_bool("reserve_spent") != Some(false)
        || spend.get_i64("spent_this_operation") != Some(0)
    {
        return Err(perr("registry spend statement is not no-spend"));
    }
    Ok(())
}

fn find_archived_reserve(
    root: &Path,
    recorded_sha: &str,
) -> Option<(PValue, Vec<u8>, String, PathBuf)> {
    let dir = resolve(root, "research/axis-a");
    let mut candidates: Vec<PathBuf> = fs::read_dir(&dir)
        .ok()?
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| {
            path.file_name()
                .and_then(|n| n.to_str())
                .map(|name| name.starts_with("sealed-reserve-v") && name.ends_with(".json"))
                .unwrap_or(false)
        })
        .collect();
    candidates.sort();
    for candidate in candidates {
        let raw = fs::read(&candidate).ok()?;
        if sha256_bytes(&raw) == recorded_sha {
            let (doc, raw2, sha) = load_reserve(root, Some(&candidate)).ok()?;
            return Some((doc, raw2, sha, candidate));
        }
    }
    None
}

fn find_archived_spent(
    root: &Path,
    recorded_sha: &str,
) -> Result<Option<(PValue, Vec<u8>)>, PopError> {
    let dir = resolve(root, "research/axis-a");
    let mut candidates: Vec<PathBuf> = match fs::read_dir(&dir) {
        Ok(read) => read
            .flatten()
            .map(|entry| entry.path())
            .filter(|path| {
                path.file_name()
                    .and_then(|n| n.to_str())
                    .map(|name| {
                        name.starts_with("sealed-reserve-spent-") && name.ends_with(".json")
                    })
                    .unwrap_or(false)
            })
            .collect(),
        Err(_) => Vec::new(),
    };
    candidates.sort();
    for candidate in candidates {
        let raw = fs::read(&candidate).map_err(|e| perr(e.to_string()))?;
        if sha256_bytes(&raw) == recorded_sha {
            let doc = parse_json_bytes(
                &raw,
                &format!("spent snapshot unreadable: {}", candidate.display()),
            )?;
            return Ok(Some((doc, raw)));
        }
    }
    Ok(None)
}

pub fn verify_registry(root: &Path, registry_path: &Path) -> Result<PValue, PopError> {
    if !registry_path.is_file() {
        return Err(perr(format!(
            "registry missing: {}",
            registry_path.display()
        )));
    }
    let raw = fs::read(registry_path).map_err(|e| perr(format!("registry unreadable: {e}")))?;
    let existing = parse_json_bytes(&raw, "registry unreadable")?;
    let (mut reserve_doc, live_reserve_raw, _task_list) = load_reserve(root, None)?;
    let recorded_reserve_sha = existing
        .get("sources")
        .and_then(|s| s.get("reserve"))
        .and_then(|r| r.get("file_sha256"))
        .and_then(PValue::as_str)
        .map(|s| s.to_string());
    let mut reserve_override: Option<(PValue, Vec<u8>, String)> = None;
    if let Some(recorded) = &recorded_reserve_sha {
        if sha256_bytes(&live_reserve_raw) != *recorded {
            let found = find_archived_reserve(root, recorded).ok_or_else(|| {
                perr(format!(
                    "registry reserve source digest {recorded} has no archived byte-exact snapshot"
                ))
            })?;
            reserve_doc = found.0.clone();
            reserve_override = Some((found.0, found.1, found.2));
        }
    }
    validate_structure(&existing, &reserve_doc)?;
    let recorded_spent_sha = existing
        .get("sources")
        .and_then(|s| s.get("spent"))
        .and_then(|r| r.get("file_sha256"))
        .and_then(PValue::as_str)
        .map(|s| s.to_string());
    let mut spent_override: Option<(PValue, Vec<u8>)> = None;
    let live_spent_path = resolve(root, SPENT_REL);
    let live_spent_sha = if live_spent_path.is_file() {
        Some(sha256_file(&live_spent_path)?)
    } else {
        None
    };
    if let Some(recorded) = &recorded_spent_sha {
        if live_spent_sha.as_deref() != Some(recorded.as_str()) {
            let found = find_archived_spent(root, recorded)?.ok_or_else(|| {
                perr(format!(
                    "registry spent source digest {recorded} has no archived byte-exact snapshot"
                ))
            })?;
            spent_override = Some(found);
        }
    }
    let schema = existing.get_str("schema").unwrap_or("").to_string();
    let recorded_witness_sha = existing
        .get("sources")
        .and_then(|s| s.get("witnesses"))
        .and_then(|r| r.get("file_sha256"))
        .and_then(PValue::as_str)
        .map(|s| s.to_string());
    let live_witness_path = resolve(root, WITNESSES_REL);
    let live_witness_sha = if live_witness_path.is_file() {
        Some(sha256_file(&live_witness_path)?)
    } else {
        None
    };
    let mut witness_override = None;
    if let Some(recorded) = &recorded_witness_sha {
        if !recorded.is_empty() && live_witness_sha.as_deref() != Some(recorded.as_str()) {
            let snapshot_rel = match schema.as_str() {
                SCHEMA => Some("research/sealed/reserve-populations-v1-witnesses.json"),
                SCHEMA_V2 => Some("research/sealed/reserve-populations-v2-witnesses.json"),
                SCHEMA_V3 => Some("research/sealed/reserve-populations-v3-witnesses.json"),
                SCHEMA_V4 => Some("research/sealed/reserve-populations-v4-witnesses.json"),
                _ => None,
            };
            if let Some(snapshot_rel) = snapshot_rel {
                let snapshot_path = resolve(root, snapshot_rel);
                if snapshot_path.is_file() {
                    let snapshot_raw = fs::read(&snapshot_path).map_err(|e| perr(e.to_string()))?;
                    if sha256_bytes(&snapshot_raw) != *recorded {
                        return Err(perr(format!(
                            "frozen {schema} witness snapshot does not match the registry's recorded witness digest"
                        )));
                    }
                    let snapshot_doc =
                        parse_json_bytes(&snapshot_raw, "witness snapshot unreadable")?;
                    witness_override = Some((snapshot_doc, snapshot_raw));
                }
            }
        }
    }
    let overrides = BuildOverrides {
        witness: witness_override,
        contracts: None,
        reserve: reserve_override,
        spent: spent_override,
    };
    let expected = match schema.as_str() {
        SCHEMA_V4 => build_registry_v4(root, Some(&existing), &overrides)?,
        SCHEMA_V3 => build_registry_v3(root, Some(&existing), &overrides)?,
        SCHEMA_V2 => build_registry_v2(root, Some(&existing), &overrides)?,
        _ => build_registry(root, Some(&existing), "v1", &overrides)?,
    };
    let expected_text = canonical_text(&expected);
    if raw != expected_text.as_bytes() {
        return Err(perr(
            "registry drift or tamper detected: bytes differ from deterministic recomputation from current sources and the frozen assignment snapshot",
        ));
    }
    Ok(existing)
}

// ---------------------------------------------------------------------------
// selection
// ---------------------------------------------------------------------------

fn check_cap(cap: Option<i64>, max_targets: i64) -> Result<i64, PopError> {
    let Some(cap) = cap else {
        return Ok(max_targets);
    };
    if cap < 0 {
        return Err(serr(format!("cap must be non-negative, got {cap}")));
    }
    if cap > max_targets {
        return Err(serr(format!(
            "cap {cap} exceeds preregistered batch cap {max_targets}"
        )));
    }
    Ok(cap)
}

fn pop_int(registry: &PValue, name: &str, key: &str) -> i64 {
    registry
        .get("populations")
        .and_then(|p| p.get(name))
        .and_then(|p| p.get(key))
        .and_then(PValue::as_i64)
        .unwrap_or(0)
}

pub fn validate_b_protocol(
    protocol_path: &Path,
    registry_path: &Path,
    registry: &PValue,
    root: &Path,
) -> Result<PValue, PopError> {
    if !protocol_path.is_file() {
        return Err(serr(format!(
            "Population B protocol missing: {}",
            protocol_path.display()
        )));
    }
    let normalized = protocol_path.to_string_lossy().replace('\\', "/");
    if normalized.contains("/proofs/") || normalized.ends_with(".ml") {
        return Err(serr("Population B protocol path points into a proof tree"));
    }
    let text = fs::read_to_string(protocol_path)
        .map_err(|e| serr(format!("Population B protocol unreadable: {e}")))?;
    reuse_guard::refuse_text("reserve_populations Population B protocol", &text).map_err(serr)?;
    let protocol = crate::tools::measurement_util::read_json_str_py_loose(&text)
        .map_err(|e| serr(format!("Population B protocol unreadable: {e}")))?;
    if protocol.get_str("schema") != Some(B_PROTOCOL_SCHEMA) {
        return Err(serr(format!(
            "Population B protocol schema mismatch: {}",
            py_repr(protocol.get("schema"))
        )));
    }
    if protocol.get_str("population") != Some(ASSIGNED_B) {
        return Err(serr("Population B protocol must declare population='B'"));
    }
    if protocol.get_str("status") != Some("preregistered") {
        return Err(serr(format!(
            "Population B protocol status must be 'preregistered', got {}",
            py_repr(protocol.get("status"))
        )));
    }
    if protocol.get_bool("preregistered_before_run") != Some(true) {
        return Err(serr(
            "Population B protocol must record preregistered_before_run=true",
        ));
    }
    let registry_sha = sha256_file(registry_path)?;
    if protocol.get_str("registry_sha256") != Some(registry_sha.as_str()) {
        return Err(serr(
            "Population B protocol registry_sha256 does not match the registry bytes",
        ));
    }
    let (reserve_doc, reserve_raw, task_list_sha) = load_reserve(root, None)?;
    if protocol.get_str("reserve_file_sha256") != Some(sha256_bytes(&reserve_raw).as_str()) {
        return Err(serr(
            "Population B protocol reserve_file_sha256 does not match active reserve",
        ));
    }
    if protocol.get_str("reserve_task_list_sha256") != Some(task_list_sha.as_str()) {
        return Err(serr(
            "Population B protocol reserve_task_list_sha256 does not match active reserve",
        ));
    }
    let anchor = protocol
        .get("anchor")
        .filter(|value| matches!(value, PValue::Obj(_)))
        .ok_or_else(|| serr("Population B protocol lacks an anchor object"))?;
    let ots_rel = anchor.get_str("ots_path");
    let ots_sha = anchor.get_str("ots_sha256");
    let Some(ots_rel) = ots_rel.filter(|s| !s.trim().is_empty()) else {
        return Err(serr("Population B protocol anchor.ots_path missing"));
    };
    let Some(ots_sha) = ots_sha.filter(|s| is_sha256(s)) else {
        return Err(serr("Population B protocol anchor.ots_sha256 invalid"));
    };
    let ots_normalized = ots_rel.replace('\\', "/");
    if ots_normalized.contains("/proofs/") || ots_normalized.ends_with(".ml") {
        return Err(serr(
            "Population B protocol anchor points into a proof tree",
        ));
    }
    let ots_path = root.join(ots_rel);
    if !ots_path.is_file() {
        return Err(serr(format!(
            "Population B protocol anchor proof does not exist: {ots_rel}"
        )));
    }
    if sha256_file(&ots_path)? != ots_sha {
        return Err(serr(
            "Population B protocol anchor.ots_sha256 does not match the anchor file",
        ));
    }
    let registry_tasks: BTreeSet<String> = registry
        .get_arr("rows")
        .map(|rows| {
            rows.iter()
                .filter_map(|r| r.get_str("task").map(|s| s.to_string()))
                .collect()
        })
        .unwrap_or_default();
    let reserve_tasks: BTreeSet<String> =
        string_array(reserve_doc.get("tasks"), "reserve tasks invalid")?
            .into_iter()
            .collect();
    if registry_tasks != reserve_tasks {
        return Err(serr("registry task set does not match active reserve"));
    }
    Ok(protocol)
}

pub fn select_population(
    population: &str,
    root: &Path,
    registry_path: Option<&Path>,
    cap: Option<i64>,
    b_protocol_path: Option<&Path>,
) -> Result<PValue, PopError> {
    let registry_file = registry_path
        .map(|p| p.to_path_buf())
        .unwrap_or_else(|| resolve(root, DEFAULT_REGISTRY_REL));
    let registry = verify_registry(root, &registry_file)?;
    if population != ASSIGNED_A && population != ASSIGNED_B {
        return Err(serr(format!(
            "unknown population: {}",
            crate::tools::gov_util::py_repr(population)
        )));
    }
    let registry_schema = registry.get_str("schema").unwrap_or("");
    if population == ASSIGNED_A {
        let max_targets = pop_int(&registry, ASSIGNED_A, "max_targets");
        let chosen_cap = check_cap(cap, max_targets)?;
        let rows = registry.get_arr("rows").unwrap_or(&[]);
        let mut rows_by_task: BTreeMap<String, PValue> = BTreeMap::new();
        for row in rows {
            if let Some(task) = row.get_str("task") {
                rows_by_task.insert(task.to_string(), row.clone());
            }
        }
        let (reserve_doc, _reserve_raw, _reserve_list_sha) = load_reserve(root, None)?;
        let active_reserve_tasks: BTreeSet<String> =
            string_array(reserve_doc.get("tasks"), "reserve tasks invalid")?
                .into_iter()
                .collect();
        let ledger = load_ledger_analysis(root)?;
        let live_spent: BTreeSet<String> = string_list(ledger.get("current_spent_ids_sorted"))
            .into_iter()
            .collect();
        let restored_ids: BTreeSet<String> =
            string_list(ledger.get("voided_but_restored_ids_sorted"))
                .into_iter()
                .collect();
        let registry_a_witness_eligible: Vec<String> = rows
            .iter()
            .filter(|row| {
                row.get_str("assigned_population") == Some(ASSIGNED_A)
                    && row.get("eligibility").and_then(|e| e.get_bool("eligible")) == Some(true)
            })
            .map(|row| row.get_str("task").unwrap_or("").to_string())
            .collect();
        let spent_excluded: Vec<String> = registry_a_witness_eligible
            .iter()
            .filter(|task| live_spent.contains(*task))
            .cloned()
            .collect::<BTreeSet<_>>()
            .into_iter()
            .collect();
        let eligible: Vec<String> = registry_a_witness_eligible
            .iter()
            .filter(|task| active_reserve_tasks.contains(*task) && !live_spent.contains(*task))
            .cloned()
            .collect::<BTreeSet<_>>()
            .into_iter()
            .collect();
        let witness_doc = reserve_scope::load_witnesses(root, None).map_err(|e| perr(e))?;
        let registry_tasks: Vec<String> = rows
            .iter()
            .filter_map(|r| r.get_str("task").map(|s| s.to_string()))
            .collect();
        let (_classification_doc, _raw, _class_rows) = load_classification(root, &registry_tasks)?;
        let contracts_doc = if registry_schema == SCHEMA_V4 {
            Some(load_target_contracts_v4(root, None)?.0)
        } else {
            None
        };
        for task in &eligible {
            let row = &rows_by_task[task];
            let row_for_eval = PValue::obj(vec![
                ("task", PValue::Str(task.clone())),
                ("arch", row.get("arch").cloned().unwrap_or(PValue::Null)),
                (
                    "query_shape_class",
                    row.get("query_shape_class")
                        .cloned()
                        .unwrap_or(PValue::Null),
                ),
            ]);
            let evaluation = if registry_schema == SCHEMA_V4 {
                reserve_scope::evaluate_candidate_v4(
                    &row_for_eval,
                    &witness_doc,
                    contracts_doc.as_ref().unwrap(),
                    root,
                )
            } else {
                reserve_scope::evaluate_candidate(&row_for_eval, &witness_doc, root)
            };
            if evaluation.get_bool("in_scope") != Some(true) {
                return Err(serr(format!(
                    "refusing to select {task}: {}",
                    py_str(evaluation.get("reason"))
                )));
            }
        }
        let selected: Vec<String> = eligible
            .iter()
            .take(chosen_cap.max(0) as usize)
            .cloned()
            .collect();
        let assigned_ids: Vec<String> = rows
            .iter()
            .filter(|r| r.get_str("assigned_population") == Some(ASSIGNED_A))
            .map(|r| r.get_str("task").unwrap_or("").to_string())
            .collect();
        let voided_restored_ids: Vec<String> = registry_a_witness_eligible
            .iter()
            .filter(|task| {
                restored_ids.contains(*task)
                    && active_reserve_tasks.contains(*task)
                    && !live_spent.contains(*task)
            })
            .cloned()
            .collect::<BTreeSet<_>>()
            .into_iter()
            .collect();
        return Ok(PValue::obj(vec![
            ("population", PValue::str(ASSIGNED_A)),
            ("registry_sha256", PValue::str(sha256_file(&registry_file)?)),
            ("cap", PValue::int(chosen_cap)),
            ("max_targets", PValue::int(max_targets)),
            ("assigned_ids_sorted", pv_str_array(&assigned_ids)),
            ("eligible_ids_sorted", pv_str_array(&eligible)),
            ("spent_excluded_ids_sorted", pv_str_array(&spent_excluded)),
            (
                "voided_but_restored_ids_sorted",
                pv_str_array(&voided_restored_ids),
            ),
            ("selected_task_ids", pv_str_array(&selected)),
            ("spend_permitted", PValue::Bool(!selected.is_empty())),
            ("spent", PValue::Bool(false)),
            (
                "spend_statement",
                PValue::str(if selected.is_empty() {
                    "no witness-backed eligible Population A id; select nothing and spend nothing"
                        .to_string()
                } else {
                    format!(
                        "{} witness-backed Population A id(s) selected; no spend occurs in select mode and a preregistered run is still required",
                        selected.len()
                    )
                }),
            ),
        ]));
    }

    // Population B
    let max_targets = pop_int(&registry, ASSIGNED_B, "max_targets");
    let chosen_cap = check_cap(cap, max_targets)?;
    let Some(b_protocol_path) = b_protocol_path else {
        return Err(serr(
            "Population B selection refused: no separately preregistered Population B protocol supplied",
        ));
    };
    let protocol_path = if b_protocol_path.is_absolute() {
        b_protocol_path.to_path_buf()
    } else {
        root.join(b_protocol_path)
    };
    validate_b_protocol(&protocol_path, &registry_file, &registry, root)?;
    let rows = registry.get_arr("rows").unwrap_or(&[]);
    let mut rows_by_task: BTreeMap<String, PValue> = BTreeMap::new();
    for row in rows {
        if let Some(task) = row.get_str("task") {
            rows_by_task.insert(task.to_string(), row.clone());
        }
    }
    let witness_doc = reserve_scope::load_witnesses(root, None).map_err(|e| perr(e))?;
    let registry_tasks: Vec<String> = rows
        .iter()
        .filter_map(|r| r.get_str("task").map(|s| s.to_string()))
        .collect();
    let (_classification_doc, _raw, class_rows) = load_classification(root, &registry_tasks)?;
    let (reserve_doc, _reserve_raw, _task_list) = load_reserve(root, None)?;
    let reserve_tasks: BTreeSet<String> =
        string_array(reserve_doc.get("tasks"), "reserve tasks invalid")?
            .into_iter()
            .collect();
    let classification_tasks: BTreeSet<String> = class_rows.keys().cloned().collect();
    let contracts_doc = if registry_schema == SCHEMA_V4 {
        Some(load_target_contracts_v4(root, None)?.0)
    } else {
        None
    };
    let ledger = load_ledger_analysis(root)?;
    let live_spent: BTreeSet<String> = string_list(ledger.get("current_spent_ids_sorted"))
        .into_iter()
        .collect();
    let restored_ids: BTreeSet<String> = string_list(ledger.get("voided_but_restored_ids_sorted"))
        .into_iter()
        .collect();
    let mut eligible: Vec<String> = Vec::new();
    let mut rejections: Vec<String> = Vec::new();
    for row in rows {
        if row.get_str("assigned_population") != Some(ASSIGNED_B) {
            continue;
        }
        let task = row.get_str("task").unwrap_or("");
        if live_spent.contains(task) {
            rejections.push(format!(
                "{task}: already spent or attempt-spent; never reselected"
            ));
            continue;
        }
        if row.get_bool("private_dev_witness_ready") != Some(true) {
            let reason = row
                .get("eligibility")
                .and_then(|e| e.get_str("reason"))
                .unwrap_or("");
            rejections.push(format!("{task}: {reason}"));
            continue;
        }
        let class_info = if registry_schema == SCHEMA_V4 {
            let row_for_eval = PValue::obj(vec![
                ("task", PValue::str(task)),
                ("arch", row.get("arch").cloned().unwrap_or(PValue::Null)),
                (
                    "query_shape_class",
                    row.get("query_shape_class")
                        .cloned()
                        .unwrap_or(PValue::Null),
                ),
            ]);
            let eval = reserve_scope::evaluate_candidate_v4(
                &row_for_eval,
                &witness_doc,
                contracts_doc.as_ref().unwrap(),
                root,
            );
            PValue::obj(vec![(
                "valid_witnesses",
                PValue::Arr(witness_valid_list(&eval)),
            )])
        } else {
            reserve_scope::evaluate_class(
                row.get_str("query_shape_class").unwrap_or(""),
                &witness_doc,
                root,
            )
        };
        let mut ok_any = false;
        for witness in witness_valid_list(&class_info) {
            if !arch_matches(&witness, row.get_str("arch").unwrap_or("")) {
                continue;
            }
            let (ok, _reason) = validate_private_dev_witness(
                &witness,
                &reserve_tasks,
                &classification_tasks,
                task,
                root,
            );
            if ok {
                ok_any = true;
                break;
            }
        }
        if ok_any {
            eligible.push(task.to_string());
        } else {
            rejections.push(format!(
                "{task}: no valid stored private/dev same-shape witness"
            ));
        }
    }
    eligible.sort();
    if eligible.is_empty() {
        let detail = if rejections.is_empty() {
            "no Population B witness".to_string()
        } else {
            rejections
                .iter()
                .take(3)
                .cloned()
                .collect::<Vec<_>>()
                .join("; ")
        };
        return Err(serr(format!(
            "Population B selection refused: no valid recorded non-benchmark private/dev same-shape witness in the registry ({detail})"
        )));
    }
    let selected: Vec<String> = eligible
        .iter()
        .take(chosen_cap.max(0) as usize)
        .cloned()
        .collect();
    for task in &selected {
        let row = &rows_by_task[task];
        if row.get_bool("spendable") == Some(true)
            && row.get_str("assigned_population") == Some(ASSIGNED_B)
        {
            return Err(serr(format!(
                "internal refusal: B row reported spendable in static registry: {task}"
            )));
        }
    }
    let assigned_ids: Vec<String> = rows
        .iter()
        .filter(|r| r.get_str("assigned_population") == Some(ASSIGNED_B))
        .map(|r| r.get_str("task").unwrap_or("").to_string())
        .collect();
    let spent_excluded: Vec<String> = assigned_ids
        .iter()
        .filter(|task| live_spent.contains(*task))
        .cloned()
        .collect();
    let voided_restored: Vec<String> = assigned_ids
        .iter()
        .filter(|task| restored_ids.contains(*task) && !live_spent.contains(*task))
        .cloned()
        .collect();
    let protocol_label = {
        let root_canon = gov_realpath(root);
        let proto_canon = gov_realpath(&protocol_path);
        match proto_canon.strip_prefix(&root_canon) {
            Ok(rel) => rel.to_string_lossy().replace('\\', "/"),
            Err(_) => protocol_path.to_string_lossy().into_owned(),
        }
    };
    Ok(PValue::obj(vec![
        ("population", PValue::str(ASSIGNED_B)),
        ("registry_sha256", PValue::str(sha256_file(&registry_file)?)),
        ("protocol_path", PValue::str(protocol_label)),
        ("protocol_sha256", PValue::str(sha256_file(&protocol_path)?)),
        ("cap", PValue::int(chosen_cap)),
        ("max_targets", PValue::int(max_targets)),
        ("assigned_ids_sorted", pv_str_array(&assigned_ids)),
        ("eligible_ids_sorted", pv_str_array(&eligible)),
        ("spent_excluded_ids_sorted", pv_str_array(&spent_excluded)),
        (
            "voided_but_restored_ids_sorted",
            pv_str_array(&voided_restored),
        ),
        ("selected_task_ids", pv_str_array(&selected)),
        ("spend_permitted", PValue::Bool(!selected.is_empty())),
        ("spent", PValue::Bool(false)),
        (
            "spend_statement",
            PValue::str(format!(
                "{} private/dev-witness-backed Population B id(s) selected under the separately preregistered protocol; no spend occurs in select mode",
                selected.len()
            )),
        ),
    ]))
}

pub fn rederive_v4_eligibility(
    root: &Path,
    contracts_override: Option<(PValue, Vec<u8>)>,
    reserve_snapshot: Option<&Path>,
    spent_snapshot: Option<&Path>,
) -> Result<PValue, PopError> {
    let (contracts_doc, contracts_raw) = load_target_contracts_v4(root, contracts_override)?;
    let mut contract_rows: BTreeMap<String, PValue> = BTreeMap::new();
    if let Some(rows) = contracts_doc.get_arr("rows") {
        for row in rows {
            if let Some(task) = row.get_str("task") {
                contract_rows.insert(task.to_string(), row.clone());
            }
        }
    }
    let (live_reserve_doc, live_reserve_raw, live_task_list_sha) = load_reserve(root, None)?;
    let (active_doc, active_raw, active_task_list_sha, active_label) =
        if let Some(snapshot) = reserve_snapshot {
            let snapshot_path = if snapshot.is_absolute() {
                snapshot.to_path_buf()
            } else {
                root.join(snapshot)
            };
            let (doc, raw, sha) = load_reserve(root, Some(&snapshot_path))?;
            let label = rel_label(root, &snapshot_path);
            (doc, raw, sha, label)
        } else {
            (
                live_reserve_doc.clone(),
                live_reserve_raw.clone(),
                live_task_list_sha.clone(),
                RESERVE_REL.to_string(),
            )
        };
    let active_tasks_vec = string_array(active_doc.get("tasks"), "reserve tasks invalid")?;
    let live_tasks_vec = string_array(live_reserve_doc.get("tasks"), "reserve tasks invalid")?;
    let active_set: BTreeSet<String> = active_tasks_vec.iter().cloned().collect();
    let live_set: BTreeSet<String> = live_tasks_vec.iter().cloned().collect();
    let contract_set: BTreeSet<String> = contract_rows.keys().cloned().collect();
    let (reserve_doc, reserve_raw, task_list_sha, reserve_label) = if active_set == contract_set {
        (
            active_doc.clone(),
            active_raw.clone(),
            active_task_list_sha.clone(),
            active_label.clone(),
        )
    } else if live_set == contract_set {
        (
            live_reserve_doc.clone(),
            live_reserve_raw.clone(),
            live_task_list_sha.clone(),
            RESERVE_REL.to_string(),
        )
    } else {
        let v4_path = resolve(root, DEFAULT_REGISTRY_V4_REL);
        let recorded = if v4_path.is_file() {
            fs::read_to_string(&v4_path)
                .ok()
                .and_then(|text| crate::tools::measurement_util::read_json_str_py_loose(&text).ok())
                .and_then(|doc| {
                    doc.get("sources")
                        .and_then(|s| s.get("reserve"))
                        .and_then(|r| r.get("file_sha256"))
                        .and_then(PValue::as_str)
                        .map(|s| s.to_string())
                })
        } else {
            None
        };
        let found = match recorded {
            Some(sha) => find_archived_reserve(root, &sha),
            None => None,
        };
        let Some((doc, raw, sha, path)) = found else {
            return Err(perr(
                "v4 evaluation reserve does not match target contracts and no archived byte-exact pre-spend reserve was found",
            ));
        };
        (doc, raw, sha, rel_label(root, &path))
    };
    let tasks = string_array(reserve_doc.get("tasks"), "reserve tasks invalid")?;

    let (spent_doc, spent_raw, spent_label) = if let Some(spent_snapshot) = spent_snapshot {
        let spent_path = if spent_snapshot.is_absolute() {
            spent_snapshot.to_path_buf()
        } else {
            root.join(spent_snapshot)
        };
        if !spent_path.is_file() {
            return Err(perr(format!(
                "spent snapshot missing: {}",
                spent_path.display()
            )));
        }
        let raw =
            fs::read(&spent_path).map_err(|e| perr(format!("spent snapshot unreadable: {e}")))?;
        let doc_override = parse_json_bytes(&raw, "spent snapshot unreadable")?;
        let (doc, raw) = load_spent(
            root,
            &active_tasks_vec,
            &active_raw,
            &active_task_list_sha,
            Some((doc_override, raw)),
        )?;
        (doc, raw, rel_label(root, &spent_path))
    } else {
        let (doc, raw) = load_spent(
            root,
            &active_tasks_vec,
            &active_raw,
            &active_task_list_sha,
            None,
        )?;
        (doc, raw, SPENT_REL.to_string())
    };
    let ledger = analyze_spent_ledger(&spent_doc)?;
    let current_spent: BTreeSet<String> = string_list(ledger.get("current_spent_ids_sorted"))
        .into_iter()
        .collect();
    let voided_restored: BTreeSet<String> =
        string_list(ledger.get("voided_but_restored_ids_sorted"))
            .into_iter()
            .collect();
    let active_task_set: BTreeSet<String> = active_tasks_vec.iter().cloned().collect();
    let (classification_doc, classification_raw, class_rows) = load_classification(root, &tasks)?;
    let witness_path = resolve(root, WITNESSES_REL);
    if !witness_path.is_file() {
        return Err(perr(format!("witness document missing: {WITNESSES_REL}")));
    }
    let witness_raw = fs::read(&witness_path).map_err(|e| perr(e.to_string()))?;
    let witness_doc =
        reserve_scope::load_witnesses(root, Some(&witness_path)).map_err(|e| perr(e))?;
    let task_set: BTreeSet<String> = tasks.iter().cloned().collect();
    let missing: Vec<String> = task_set
        .iter()
        .filter(|task| !contract_rows.contains_key(*task))
        .cloned()
        .collect();
    let extra: Vec<String> = contract_rows
        .keys()
        .filter(|task| !task_set.contains(*task))
        .cloned()
        .collect();
    if !missing.is_empty() || !extra.is_empty() {
        return Err(perr(format!(
            "v4 target contracts task set mismatch: missing={} extra={}",
            py_list_repr(&missing),
            py_list_repr(&extra)
        )));
    }
    for task in &tasks {
        let contract = &contract_rows[task];
        let class_row = &class_rows[task];
        if contract.get_str("query_sha256") != class_row.get_str("query_sha256") {
            return Err(perr(format!(
                "v4 target contract query_sha256 mismatch: {task}"
            )));
        }
    }
    let v3_path = resolve(root, DEFAULT_REGISTRY_V3_REL);
    let mut v3_by_task: BTreeMap<String, PValue> = BTreeMap::new();
    let mut v3_info = PValue::Null;
    if v3_path.is_file() {
        let v3_raw = fs::read(&v3_path).map_err(|e| perr(e.to_string()))?;
        let v3_doc = parse_json_bytes(&v3_raw, "v3 registry unreadable")?;
        if let Some(rows) = v3_doc.get_arr("rows") {
            for row in rows {
                if let Some(task) = row.get_str("task") {
                    v3_by_task.insert(task.to_string(), row.clone());
                }
            }
        }
        v3_info = PValue::obj(vec![
            ("path", PValue::str(DEFAULT_REGISTRY_V3_REL)),
            ("file_sha256", PValue::str(sha256_bytes(&v3_raw))),
            (
                "schema",
                v3_doc.get("schema").cloned().unwrap_or(PValue::Null),
            ),
        ]);
    }
    let mut rows: Vec<PValue> = Vec::new();
    for task in &tasks {
        let class_row = &class_rows[task];
        let arch = class_row.get_str("arch").unwrap_or("");
        let shape_class = class_row.get_str("query_shape_class").unwrap_or("");
        let contract = &contract_rows[task];
        let row_for_eval = PValue::obj(vec![
            ("task", PValue::str(task)),
            ("arch", PValue::str(arch)),
            ("query_shape_class", PValue::str(shape_class)),
        ]);
        let evaluation =
            reserve_scope::evaluate_candidate_v4(&row_for_eval, &witness_doc, &contracts_doc, root);
        let v3_row = v3_by_task.get(task);
        let v3_elig = v3_row.and_then(|r| r.get("eligibility"));
        let witness_eligible = evaluation.get_bool("in_scope") == Some(true);
        let in_active = active_task_set.contains(task);
        let currently_spent = current_spent.contains(task);
        let restored = voided_restored.contains(task) && !currently_spent;
        let eligible = witness_eligible && in_active && !currently_spent;
        let eval_reason = py_str(evaluation.get("reason"));
        let (eligibility_state, eligibility_reason) = if witness_eligible && currently_spent {
            (
                "spent_excluded",
                format!(
                    "excluded: currently spent (active spent ledger); witness rule: {eval_reason}"
                ),
            )
        } else if witness_eligible && restored && in_active {
            (
                "voided_but_restored",
                format!(
                    "eligible in active reserve: voided attempt restored this id and no later spend is current; witness rule: {eval_reason}"
                ),
            )
        } else if eligible {
            ("eligible_in_active_reserve", eval_reason.clone())
        } else if witness_eligible && !in_active {
            (
                "inactive_not_spent",
                format!(
                    "excluded: not in the active reserve and not in current spent; witness rule: {eval_reason}"
                ),
            )
        } else {
            ("ineligible", eval_reason.clone())
        };
        let valid_witnesses = witness_valid_list(&evaluation);
        let invalid_witnesses = evaluation
            .get_arr("invalid_witnesses")
            .map(|items| items.to_vec())
            .unwrap_or_default();
        let matching: Vec<String> = sorted_unique(
            valid_witnesses
                .iter()
                .filter(|w| matches!(w, PValue::Obj(_)))
                .map(|w| py_str(w.get("task")))
                .collect::<Vec<_>>(),
        );
        let rejections: Vec<PValue> = invalid_witnesses
            .iter()
            .map(|item| {
                PValue::obj(vec![
                    ("index", item.get("index").cloned().unwrap_or(PValue::Null)),
                    ("task", item.get("task").cloned().unwrap_or(PValue::Null)),
                    (
                        "reason",
                        item.get("reason").cloned().unwrap_or(PValue::Null),
                    ),
                ])
            })
            .collect();
        let v3_assigned = match v3_row {
            Some(row) => row
                .get("assigned_population")
                .cloned()
                .unwrap_or(PValue::Null),
            None => PValue::Null,
        };
        let v3_eligible_bool = v3_elig
            .filter(|e| matches!(e, PValue::Obj(_)))
            .map(|e| e.get_bool("eligible") == Some(true))
            .unwrap_or(false);
        rows.push(PValue::obj(vec![
            ("task", PValue::str(task)),
            ("arch", PValue::str(arch)),
            ("query_shape_class", PValue::str(shape_class)),
            (
                "query_sha256",
                PValue::str(class_row.get_str("query_sha256").unwrap_or("")),
            ),
            (
                "target_v4_supported",
                PValue::Bool(contract.get_bool("v4_supported") == Some(true)),
            ),
            (
                "target_preconditions",
                contract
                    .get("preconditions")
                    .cloned()
                    .unwrap_or(PValue::Null),
            ),
            (
                "target_modulus_class",
                contract
                    .get("modulus_class")
                    .cloned()
                    .unwrap_or(PValue::Null),
            ),
            ("v3_assigned_population", v3_assigned),
            ("v3_eligible", PValue::Bool(v3_eligible_bool)),
            ("v4_witness_eligible", PValue::Bool(witness_eligible)),
            ("v4_eligible", PValue::Bool(eligible)),
            ("in_active_reserve", PValue::Bool(in_active)),
            ("currently_spent", PValue::Bool(currently_spent)),
            (
                "spent_excluded",
                PValue::Bool(witness_eligible && currently_spent),
            ),
            ("voided_but_restored", PValue::Bool(restored)),
            ("eligibility_state", PValue::str(eligibility_state)),
            ("eligibility_reason", PValue::str(eligibility_reason)),
            ("v4_reason", PValue::str(eval_reason)),
            ("v4_matching_witnesses", pv_str_array(&matching)),
            ("v4_witness_rejections", PValue::Arr(rejections)),
        ]));
    }
    rows.sort_by(|a, b| {
        a.get_str("task")
            .unwrap_or("")
            .cmp(b.get_str("task").unwrap_or(""))
    });
    let v3_previous: Vec<String> = rows
        .iter()
        .filter(|r| r.get_bool("v3_eligible") == Some(true))
        .map(|r| r.get_str("task").unwrap_or("").to_string())
        .collect();
    let witness_eligible_ids: Vec<String> = rows
        .iter()
        .filter(|r| r.get_bool("v4_witness_eligible") == Some(true))
        .map(|r| r.get_str("task").unwrap_or("").to_string())
        .collect();
    let v4_eligible_ids: Vec<String> = rows
        .iter()
        .filter(|r| r.get_bool("v4_eligible") == Some(true))
        .map(|r| r.get_str("task").unwrap_or("").to_string())
        .collect();
    let spent_excluded_ids: Vec<String> = rows
        .iter()
        .filter(|r| r.get_bool("spent_excluded") == Some(true))
        .map(|r| r.get_str("task").unwrap_or("").to_string())
        .collect();
    let v3_set: BTreeSet<String> = v3_previous.iter().cloned().collect();
    let v4_set: BTreeSet<String> = v4_eligible_ids.iter().cloned().collect();
    let witness_set: BTreeSet<String> = witness_eligible_ids.iter().cloned().collect();
    let spent_set: BTreeSet<String> = spent_excluded_ids.iter().cloned().collect();
    let previous_still: Vec<String> = v3_set.intersection(&v4_set).cloned().collect();
    let previous_still_witness: Vec<String> = v3_set.intersection(&witness_set).cloned().collect();
    let previous_now_ineligible: Vec<String> = v3_set.difference(&v4_set).cloned().collect();
    let previous_spent_excluded: Vec<String> = v3_set.intersection(&spent_set).cloned().collect();
    let voided_history = string_list(ledger.get("voided_ids_sorted"));
    let current_spent_list = string_list(ledger.get("current_spent_ids_sorted"));
    let voided_restored_list = string_list(ledger.get("voided_but_restored_ids_sorted"));
    let attempt_history = ledger
        .get("attempt_history")
        .cloned()
        .unwrap_or(PValue::Arr(Vec::new()));
    let spent_doc_count = spent_doc
        .get("spent")
        .and_then(PValue::as_obj)
        .map(|m| m.len())
        .unwrap_or(0);
    Ok(PValue::obj(vec![
        ("schema", PValue::str("tekmerion.reserve-v4-rederivation/v2")),
        (
            "rule_version",
            PValue::str(reserve_scope::WITNESS_RULE_VERSION_V4),
        ),
        (
            "generated_for",
            PValue::str("T11.118.6 deterministic v4 eligibility re-derivation excluding currently spent ids and distinguishing active-reserve eligibility, spent exclusion and void-restored ids"),
        ),
        ("generated_by", PValue::str("tools/reserve_populations.py")),
        (
            "sources",
            PValue::obj(vec![
                (
                    "reserve",
                    PValue::obj(vec![
                        ("path", PValue::str(reserve_label)),
                        ("file_sha256", PValue::str(sha256_bytes(&reserve_raw))),
                        ("size", PValue::int(tasks.len() as i64)),
                        ("task_list_sha256", PValue::str(task_list_sha)),
                    ]),
                ),
                (
                    "active_reserve",
                    PValue::obj(vec![
                        ("path", PValue::str(active_label)),
                        ("file_sha256", PValue::str(sha256_bytes(&active_raw))),
                        ("size", PValue::int(active_tasks_vec.len() as i64)),
                        ("task_list_sha256", PValue::str(active_task_list_sha)),
                    ]),
                ),
                (
                    "spent",
                    PValue::obj(vec![
                        ("path", PValue::str(spent_label)),
                        ("file_sha256", PValue::str(sha256_bytes(&spent_raw))),
                        ("spent_count", PValue::int(spent_doc_count as i64)),
                        ("current_spent_count", PValue::int(current_spent.len() as i64)),
                        ("voided_count", PValue::int(voided_history.len() as i64)),
                        ("voided_but_restored_count", PValue::int(voided_restored.len() as i64)),
                        ("attempt_count", PValue::int(attempt_history.as_arr().map(|a| a.len()).unwrap_or(0) as i64)),
                        ("active_size", spent_doc.get("active_size").cloned().unwrap_or(PValue::Null)),
                    ]),
                ),
                (
                    "classification",
                    PValue::obj(vec![
                        ("path", PValue::str(CLASSIFICATION_REL)),
                        ("file_sha256", PValue::str(sha256_bytes(&classification_raw))),
                    ]),
                ),
                (
                    "witnesses",
                    PValue::obj(vec![
                        ("path", PValue::str(WITNESSES_REL)),
                        ("file_sha256", PValue::str(sha256_bytes(&witness_raw))),
                        (
                            "schema",
                            witness_doc.get("schema").cloned().unwrap_or(PValue::Null),
                        ),
                    ]),
                ),
                (
                    "target_contracts_v4",
                    PValue::obj(vec![
                        ("path", PValue::str(TARGET_CONTRACTS_V4_REL)),
                        ("file_sha256", PValue::str(sha256_bytes(&contracts_raw))),
                        (
                            "schema",
                            contracts_doc.get("schema").cloned().unwrap_or(PValue::Null),
                        ),
                        (
                            "rule_version",
                            contracts_doc.get("rule_version").cloned().unwrap_or(PValue::Null),
                        ),
                    ]),
                ),
                ("v3_registry", v3_info),
            ]),
        ),
        (
            "previously_v3_eligible_ids_sorted",
            pv_str_array(&v3_previous),
        ),
        (
            "v4_witness_eligible_ids_sorted",
            pv_str_array(&witness_eligible_ids),
        ),
        ("v4_eligible_ids_sorted", pv_str_array(&v4_eligible_ids)),
        (
            "eligible_in_active_reserve_ids_sorted",
            pv_str_array(&v4_eligible_ids),
        ),
        (
            "spent_excluded_ids_sorted",
            pv_str_array(&spent_excluded_ids),
        ),
        (
            "voided_but_restored_ids_sorted",
            pv_str_array(&voided_restored_list),
        ),
        ("voided_history_ids_sorted", pv_str_array(&voided_history)),
        ("current_spent_ids_sorted", pv_str_array(&current_spent_list)),
        ("attempt_history", attempt_history),
        (
            "previously_v3_eligible_still_v4_eligible_sorted",
            pv_str_array(&previous_still),
        ),
        (
            "previously_v3_eligible_still_v4_witness_eligible_sorted",
            pv_str_array(&previous_still_witness),
        ),
        (
            "previously_v3_eligible_now_v4_ineligible_sorted",
            pv_str_array(&previous_now_ineligible),
        ),
        (
            "previously_v3_eligible_spent_excluded_sorted",
            pv_str_array(&previous_spent_excluded),
        ),
        (
            "counts",
            PValue::obj(vec![
                ("total", PValue::int(rows.len() as i64)),
                ("v4_witness_eligible", PValue::int(witness_eligible_ids.len() as i64)),
                ("v4_eligible", PValue::int(v4_eligible_ids.len() as i64)),
                ("v4_ineligible", PValue::int((rows.len() - v4_eligible_ids.len()) as i64)),
                ("eligible_in_active_reserve", PValue::int(v4_eligible_ids.len() as i64)),
                ("spent_excluded", PValue::int(spent_excluded_ids.len() as i64)),
                ("voided_but_restored", PValue::int(voided_restored.len() as i64)),
                ("currently_spent_total", PValue::int(current_spent.len() as i64)),
                ("previously_v3_eligible", PValue::int(v3_previous.len() as i64)),
                ("previously_v3_eligible_still_v4_eligible", PValue::int(previous_still.len() as i64)),
                ("previously_v3_eligible_still_v4_witness_eligible", PValue::int(previous_still_witness.len() as i64)),
                ("previously_v3_eligible_now_v4_ineligible", PValue::int(previous_now_ineligible.len() as i64)),
                ("previously_v3_eligible_spent_excluded", PValue::int(previous_spent_excluded.len() as i64)),
                ("reserve_spent_this_operation", PValue::int(0)),
            ]),
        ),
        (
            "spend",
            PValue::obj(vec![
                ("reserve_spent", PValue::Bool(false)),
                ("spent_this_operation", PValue::int(0)),
                ("statement", PValue::str("v4 eligibility re-derivation is report-only; no reserve id is spent.")),
            ]),
        ),
        ("rows", PValue::Arr(rows)),
    ]))
}

// ---------------------------------------------------------------------------
// CLI
// ---------------------------------------------------------------------------

fn cli_arg_error(message: &str) -> i32 {
    eprintln!("reserve_populations.py: error: {message}");
    2
}

fn take_value(args: &[String], index: &mut usize, key: &str) -> Result<String, String> {
    *index += 1;
    args.get(*index)
        .cloned()
        .ok_or_else(|| format!("argument --{key}: expected one argument"))
}

fn parse_i64(value: &str, key: &str) -> Result<i64, String> {
    value
        .trim()
        .parse::<i64>()
        .map_err(|_| format!("argument --{key}: invalid int value: {value:?}"))
}

pub struct CliOptions {
    pub root: PathBuf,
    pub registry: Option<PathBuf>,
    pub write: bool,
    pub check: bool,
    pub select: Option<String>,
    pub rederive: Option<String>,
    pub cap: Option<i64>,
    pub b_protocol: Option<String>,
    pub contracts_v4: Option<String>,
    pub reserve_snapshot: Option<String>,
    pub spent_snapshot: Option<String>,
    pub schema_version: Option<String>,
}

fn parse_cli(argv: &[String]) -> Result<CliOptions, String> {
    let mut root = sealed_common::repo_root();
    let mut opts = CliOptions {
        root: PathBuf::new(),
        registry: None,
        write: false,
        check: false,
        select: None,
        rederive: None,
        cap: None,
        b_protocol: None,
        contracts_v4: None,
        reserve_snapshot: None,
        spent_snapshot: None,
        schema_version: None,
    };
    let mut i = 0usize;
    while i < argv.len() {
        let arg = &argv[i];
        if arg == "-h" || arg == "--help" {
            println!("usage: reserve_populations.py [-h] [--root ROOT] [--registry REGISTRY] [--write | --check | --select {{A,B}} | --rederive-v4-report PATH] [--cap CAP] [--b-protocol B_PROTOCOL] [--contracts-v4 CONTRACTS_V4] [--reserve-snapshot RESERVE_SNAPSHOT] [--spent-snapshot SPENT_SNAPSHOT] [--schema-version {{v1,v2,v3,v4,4}}]");
            std::process::exit(0);
        }
        let Some(rest) = arg.strip_prefix("--") else {
            return Err(format!("unrecognized arguments: {arg}"));
        };
        let (key, inline) = match rest.split_once('=') {
            Some((k, v)) => (k.to_string(), Some(v.to_string())),
            None => (rest.to_string(), None),
        };
        if key == "write" || key == "check" {
            if key == "write" {
                opts.write = true;
            } else {
                opts.check = true;
            }
            i += 1;
            continue;
        }
        let value = match inline {
            Some(v) => v,
            None => take_value(argv, &mut i, &key)?,
        };
        match key.as_str() {
            "root" => root = PathBuf::from(value),
            "registry" => opts.registry = Some(PathBuf::from(value)),
            "select" => {
                if value != ASSIGNED_A && value != ASSIGNED_B {
                    return Err(format!(
                        "argument --select: invalid choice: {value:?} (choose from 'A', 'B')"
                    ));
                }
                opts.select = Some(value);
            }
            "rederive-v4-report" => opts.rederive = Some(value),
            "cap" => opts.cap = Some(parse_i64(&value, "cap")?),
            "b-protocol" => opts.b_protocol = Some(value),
            "contracts-v4" => opts.contracts_v4 = Some(value),
            "reserve-snapshot" => opts.reserve_snapshot = Some(value),
            "spent-snapshot" => opts.spent_snapshot = Some(value),
            "schema-version" => {
                let norm = if value == "4" {
                    "v4".to_string()
                } else {
                    value
                };
                if !["v1", "v2", "v3", "v4"].contains(&norm.as_str()) {
                    return Err(format!(
                        "argument --schema-version: invalid choice: {norm:?} (choose from 'v1', 'v2', 'v3', 'v4', '4')"
                    ));
                }
                opts.schema_version = Some(norm);
            }
            _ => return Err(format!("unrecognized arguments: --{key}")),
        }
        i += 1;
    }
    let mode_count = opts.write as u8
        + opts.check as u8
        + opts.select.is_some() as u8
        + opts.rederive.is_some() as u8;
    if mode_count > 1 {
        return Err("argument mode: mutually exclusive options supplied".to_string());
    }
    opts.root = gov_realpath(&root);
    Ok(opts)
}

fn read_contracts_override(root: &Path, raw_path: &str) -> Result<(PValue, Vec<u8>), PopError> {
    let path = Path::new(raw_path);
    let path = if path.is_absolute() {
        path.to_path_buf()
    } else {
        root.join(path)
    };
    let raw = fs::read(&path).map_err(|e| perr(format!("{}: {e}", path.display())))?;
    let doc = parse_json_bytes(&raw, "v4 target contracts unreadable")?;
    Ok((doc, raw))
}

pub fn run_cli(argv: &[String]) -> i32 {
    let opts = match parse_cli(argv) {
        Ok(opts) => opts,
        Err(message) => return cli_arg_error(&message),
    };
    let root = opts.root.clone();
    let registry_path = if let Some(path) = &opts.registry {
        if path.is_absolute() {
            path.clone()
        } else {
            root.join(path)
        }
    } else if opts.schema_version.as_deref() == Some("v4") {
        resolve(&root, DEFAULT_REGISTRY_V4_REL)
    } else if opts.schema_version.as_deref() == Some("v3") {
        resolve(&root, DEFAULT_REGISTRY_V3_REL)
    } else if opts.schema_version.as_deref() == Some("v2") {
        resolve(&root, DEFAULT_REGISTRY_V2_REL)
    } else {
        resolve(&root, DEFAULT_REGISTRY_REL)
    };
    let result = (|| -> Result<i32, PopError> {
        if let Some(rederive_path) = &opts.rederive {
            let contracts_override = match &opts.contracts_v4 {
                Some(path) => Some(read_contracts_override(&root, path)?),
                None => None,
            };
            let report = rederive_v4_eligibility(
                &root,
                contracts_override,
                opts.reserve_snapshot.as_deref().map(Path::new),
                opts.spent_snapshot.as_deref().map(Path::new),
            )?;
            let text = canonical_text(&report);
            if rederive_path == "-" {
                print!("{text}");
                return Ok(0);
            }
            let out_path = Path::new(rederive_path);
            let out_path = if out_path.is_absolute() {
                out_path.to_path_buf()
            } else {
                root.join(out_path)
            };
            if let Some(parent) = out_path.parent() {
                let _ = fs::create_dir_all(parent);
            }
            fs::write(&out_path, &text).map_err(|e| perr(e.to_string()))?;
            let rel_out = rel_label(&root, &out_path);
            println!("wrote {rel_out}");
            let witness_sha = report
                .get("sources")
                .and_then(|s| s.get("witnesses"))
                .and_then(|w| w.get_str("file_sha256"))
                .unwrap_or("");
            println!("witnesses_sha256 {witness_sha}");
            let counts = report.get("counts").cloned().unwrap_or(PValue::Null);
            let ci = |key: &str| counts.get_i64(key).unwrap_or(0);
            println!(
                "counts total={} v4_eligible={} v4_ineligible={} v4_witness_eligible={} eligible_in_active_reserve={} spent_excluded={} voided_but_restored={} v3_eligible_previously={} still_v4_eligible={} now_v4_ineligible={} reserve_spent_this_operation={}",
                ci("total"),
                ci("v4_eligible"),
                ci("v4_ineligible"),
                ci("v4_witness_eligible"),
                ci("eligible_in_active_reserve"),
                ci("spent_excluded"),
                ci("voided_but_restored"),
                ci("previously_v3_eligible"),
                ci("previously_v3_eligible_still_v4_eligible"),
                ci("previously_v3_eligible_now_v4_ineligible"),
                ci("reserve_spent_this_operation")
            );
            if let Some(rows) = report.get_arr("rows") {
                for row in rows {
                    if row.get_bool("v3_eligible") == Some(true) {
                        println!(
                            "previously_v3_eligible {} v4_eligible={} state={} reason={}",
                            row.get_str("task").unwrap_or(""),
                            if row.get_bool("v4_eligible") == Some(true) {
                                "true"
                            } else {
                                "false"
                            },
                            row.get_str("eligibility_state").unwrap_or(""),
                            row.get_str("eligibility_reason").unwrap_or("")
                        );
                    }
                }
            }
            return Ok(0);
        }
        if opts.write {
            let existing = if registry_path.is_file() {
                let text = fs::read_to_string(&registry_path)
                    .map_err(|e| perr(format!("existing registry unreadable: {e}")))?;
                reuse_guard::refuse_text("reserve_populations existing registry", &text)
                    .map_err(perr)?;
                let doc = crate::tools::measurement_util::read_json_str_py_loose(&text)
                    .map_err(|e| perr(format!("existing registry unreadable: {e}")))?;
                Some(doc)
            } else {
                None
            };
            let requested = if let Some(version) = &opts.schema_version {
                version.clone()
            } else if let Some(existing) = &existing {
                match existing.get_str("schema") {
                    Some(SCHEMA_V4) => "v4".to_string(),
                    Some(SCHEMA_V3) => "v3".to_string(),
                    Some(SCHEMA_V2) => "v2".to_string(),
                    Some(SCHEMA) => "v1".to_string(),
                    other => {
                        return Err(perr(format!(
                            "existing registry has unknown schema: {}",
                            py_repr(other.map(|_| existing.get("schema").unwrap()))
                        )));
                    }
                }
            } else {
                let name = registry_path
                    .file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or("");
                if name.ends_with("-v4.json") {
                    "v4".to_string()
                } else if name.ends_with("-v3.json") {
                    "v3".to_string()
                } else if name.ends_with("-v2.json") {
                    "v2".to_string()
                } else {
                    "v1".to_string()
                }
            };
            if let Some(existing) = &existing {
                let existing_schema = existing.get_str("schema").unwrap_or("");
                let expected_schema = match requested.as_str() {
                    "v1" => SCHEMA,
                    "v2" => SCHEMA_V2,
                    "v3" => SCHEMA_V3,
                    _ => SCHEMA_V4,
                };
                if existing_schema != expected_schema {
                    return Err(perr(format!(
                        "refusing to rewrite a frozen {existing_schema:?} registry as {requested}; use a new versioned registry path"
                    )));
                }
            }
            let contracts_override = match &opts.contracts_v4 {
                Some(path) => Some(read_contracts_override(&root, path)?),
                None => None,
            };
            let overrides = BuildOverrides {
                contracts: contracts_override,
                ..BuildOverrides::default()
            };
            let doc = match requested.as_str() {
                "v4" => build_registry_v4(&root, existing.as_ref(), &overrides)?,
                "v3" => build_registry_v3(&root, existing.as_ref(), &overrides)?,
                "v2" => build_registry_v2(&root, existing.as_ref(), &overrides)?,
                _ => build_registry(&root, existing.as_ref(), "v1", &overrides)?,
            };
            let text = canonical_text(&doc);
            if let Some(parent) = registry_path.parent() {
                let _ = fs::create_dir_all(parent);
            }
            fs::write(&registry_path, &text).map_err(|e| perr(e.to_string()))?;
            println!("wrote {}", rel_label(&root, &registry_path));
            println!("registry_sha256 {}", sha256_bytes(text.as_bytes()));
            let counts = doc.get("counts").cloned().unwrap_or(PValue::Null);
            let ci = |key: &str| counts.get_i64(key).unwrap_or(0);
            println!(
                "counts total={} assigned_A={} assigned_B={} eligible_A={} eligible_B={} spendable_total={} reserve_spent_this_operation={}",
                ci("total"),
                ci("assigned_A"),
                ci("assigned_B"),
                ci("eligible_A"),
                ci("eligible_B"),
                ci("spendable_total"),
                ci("reserve_spent_this_operation")
            );
            let partition_counts = doc
                .get("partition")
                .and_then(|p| p.get("counts"))
                .and_then(PValue::as_obj)
                .map(|members| {
                    let mut items: Vec<(String, i64)> = members
                        .iter()
                        .map(|(k, v)| (k.clone(), v.as_i64().unwrap_or(0)))
                        .collect();
                    items.sort_by(|a, b| a.0.cmp(&b.0));
                    items
                })
                .unwrap_or_default();
            for (name, count) in partition_counts {
                if name == "A" || name == "B" {
                    println!("population {name} count={count}");
                }
            }
            println!("spend_permitted false");
            return Ok(0);
        }
        if opts.check {
            let doc = verify_registry(&root, &registry_path)?;
            let schema = doc.get_str("schema").unwrap_or("");
            if matches!(schema, SCHEMA_V2 | SCHEMA_V3 | SCHEMA_V4) {
                println!("schema {schema}");
            }
            let counts = doc.get("counts").cloned().unwrap_or(PValue::Null);
            let ci = |key: &str| counts.get_i64(key).unwrap_or(0);
            println!(
                "check: OK total={} assigned_A={} assigned_B={} eligible_A={} eligible_B={} spendable_total={} reserve_spent_this_operation=0",
                ci("total"),
                ci("assigned_A"),
                ci("assigned_B"),
                ci("eligible_A"),
                ci("eligible_B"),
                ci("spendable_total")
            );
            return Ok(0);
        }
        if let Some(population) = &opts.select {
            let result = select_population(
                population,
                &root,
                Some(&registry_path),
                opts.cap,
                opts.b_protocol.as_deref().map(Path::new),
            )?;
            let join = |key: &str| {
                result
                    .get_arr(key)
                    .map(|items| {
                        items
                            .iter()
                            .map(|v| v.as_str().unwrap_or("").to_string())
                            .collect::<Vec<_>>()
                            .join(",")
                    })
                    .unwrap_or_default()
            };
            println!("population {}", result.get_str("population").unwrap_or(""));
            println!(
                "registry_sha256 {}",
                result.get_str("registry_sha256").unwrap_or("")
            );
            println!(
                "cap {} max_targets {}",
                result.get_i64("cap").unwrap_or(0),
                result.get_i64("max_targets").unwrap_or(0)
            );
            println!("assigned_ids_sorted {}", join("assigned_ids_sorted"));
            println!("eligible_ids_sorted {}", join("eligible_ids_sorted"));
            println!("selected_task_ids {}", join("selected_task_ids"));
            println!(
                "spend_permitted {}",
                if result.get_bool("spend_permitted") == Some(true) {
                    "true"
                } else {
                    "false"
                }
            );
            println!(
                "spended {}",
                if result.get_bool("spent") == Some(true) {
                    "true"
                } else {
                    "false"
                }
            );
            println!(
                "spend_statement {}",
                result.get_str("spend_statement").unwrap_or("")
            );
            return Ok(0);
        }
        let doc = verify_registry(&root, &registry_path)?;
        print!("{}", canonical_text(&doc));
        Ok(0)
    })();
    match result {
        Ok(code) => code,
        Err(PopError::Selection(message)) => {
            eprintln!("selection refused: {message}");
            2
        }
        Err(PopError::Population(message)) => {
            eprintln!("reserve_populations: {message}");
            1
        }
    }
}

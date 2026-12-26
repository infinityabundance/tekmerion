//! Native port of `tools/clean_provenance_status.py` (T11.131.6c).
//!
//! Separate third-headline clean-provenance status derivation over the
//! official accepted rows (JSON/Markdown renderers). **Not on the verdict
//! path.**

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use crate::tools::gov_util;
use crate::tools::measurement_util::PValue;
use crate::tools::sealed_common::*;
use crate::tools::sha256;

pub const COVERAGE_REL: &str = "research/axis-a/coverage.csv";
pub const ROWS_REL: &str = "research/axis-a/template-provenance-rows.json";
pub const MAP_REL: &str = "research/axis-a/template-provenance.json";
pub const SCANNER_REPORT_REL: &str = "research/axis-a/answer-self-containment.json";
pub const STRICT_STATUS_REL: &str = "research/axis-a/self-containment-admission-status.json";
pub const REPORT_JSON_REL: &str = "research/axis-a/clean-provenance-status.json";
pub const REPORT_MD_REL: &str = "research/axis-a/clean-provenance-status.md";

pub const SCHEMA: &str = "tekmerion.clean-provenance-status.v1";
pub const ROWS_SCHEMA: &str = "tekmerion.template-provenance-rows.v1";
pub const MAP_SCHEMA: &str = "tekmerion.template-provenance.v1";
pub const SCANNER_SCHEMA: &str = "tekmerion.answer-self-containment.v1";
pub const STRICT_SCHEMA: &str = "tekmerion.self-containment-admission-status.v1";

pub const CLEAN_EXPOSURE: &str = "post-lock-no-human-proof-recorded";
pub const RULE_ID: &str = "post-lock-clean-provenance-self-contained-accepted";
pub const RULE_DEFINITION: &str = "A row counts for the third headline iff it is official_accepted in research/axis-a/coverage.csv; its committed construction-receipt commit is strictly after the decision-0002 lock commit timestamp (2026-12-16T10:42:19Z, commit 84b59dba7e3a9e0da6092d7e91d288789f340dd4); its origin exposure summary and every origin/template exposure class are exactly post-lock-no-human-proof-recorded (no consulted-proof-derived, mixed, pre-lock-* or unknown-needs-review class; every matched template records human_proof_consulted beginning with 'no'); any committed construction record must record human_proof_consulted beginning with 'no' and must not be unknown (a reserve-spent/public-diagnostic development-exposed label with human_proof_consulted=no is recorded as a caveat, not treated as human-proof consultation); and its answer is strictly self-contained (scanner status self_contained, strict_admission_eligible=true, zero unbound identifiers). Post-lock rows with consulted/mixed/unknown provenance or unbound answers are excluded.";
pub const HEADLINE_PREFIX: &str = "post-lock clean-provenance self-contained accepted";

fn pv_repr(value: Option<&PValue>) -> String {
    match value {
        None | Some(PValue::Null) => "None".to_string(),
        Some(PValue::Bool(true)) => "True".to_string(),
        Some(PValue::Bool(false)) => "False".to_string(),
        Some(PValue::Str(s)) => gov_util::py_repr(s),
        Some(PValue::Int(n)) => n.to_string(),
        Some(PValue::UInt(n)) => n.to_string(),
        Some(PValue::Float(n)) => crate::tools::measurement_util::py_float_repr(*n),
        Some(PValue::Arr(items)) => format!(
            "[{}]",
            items
                .iter()
                .map(|v| pv_repr(Some(v)))
                .collect::<Vec<_>>()
                .join(", ")
        ),
        Some(PValue::Obj(members)) => format!(
            "{{{}}}",
            members
                .iter()
                .map(|(k, v)| format!("{}: {}", gov_util::py_repr(k), pv_repr(Some(v))))
                .collect::<Vec<_>>()
                .join(", ")
        ),
    }
}

fn pv_str(value: Option<&PValue>) -> String {
    match value {
        None | Some(PValue::Null) => "None".to_string(),
        Some(PValue::Str(s)) => s.clone(),
        other => pv_repr(other),
    }
}

fn truthy(value: Option<&PValue>) -> bool {
    match value {
        None | Some(PValue::Null) => false,
        Some(PValue::Bool(b)) => *b,
        Some(PValue::Int(n)) => *n != 0,
        Some(PValue::UInt(n)) => *n != 0,
        Some(PValue::Float(n)) => *n != 0.0,
        Some(PValue::Str(s)) => !s.is_empty(),
        Some(PValue::Arr(items)) => !items.is_empty(),
        Some(PValue::Obj(items)) => !items.is_empty(),
    }
}

fn str_of(value: Option<&PValue>) -> String {
    match value {
        None | Some(PValue::Null) => "None".to_string(),
        Some(v) => pv_str(Some(v)),
    }
}

fn load_json(path: &Path) -> Result<PValue, String> {
    let text =
        fs::read_to_string(path).map_err(|e| format!("cannot read {}: {e}", path.display()))?;
    let doc = crate::tools::measurement_util::read_json_str_py_loose(&text)
        .map_err(|e| format!("cannot read {}: {e}", path.display()))?;
    if doc.as_obj().is_none() {
        return Err(format!("{}: expected a JSON object", path.display()));
    }
    Ok(doc)
}

fn load_csv(path: &Path) -> Result<Vec<BTreeMap<String, String>>, String> {
    let text =
        fs::read_to_string(path).map_err(|e| format!("cannot read {}: {e}", path.display()))?;
    let rows = crate::tools::csv::parse(&text)
        .map_err(|e| format!("cannot read {}: {e}", path.display()))?;
    let Some((header, body)) = rows.split_first() else {
        return Ok(Vec::new());
    };
    let mut out = Vec::new();
    for row in body {
        let mut map = BTreeMap::new();
        for (i, key) in header.iter().enumerate() {
            map.insert(key.clone(), row.get(i).cloned().unwrap_or_default());
        }
        out.push(map);
    }
    Ok(out)
}

fn clean_row_reasons(
    row: &PValue,
    tags_by_id: &BTreeMap<String, PValue>,
    scanner_by_task: &BTreeMap<String, PValue>,
    construction_record: Option<&PValue>,
) -> Vec<String> {
    let mut reasons: Vec<String> = Vec::new();
    let summary = row.get("template_origin_exposure_summary");
    let classes_value = row.get("template_origin_exposure_classes");
    let classes: Vec<PValue> = match classes_value {
        Some(PValue::Arr(items)) if !items.is_empty() => items.clone(),
        _ => Vec::new(),
    };
    if summary.and_then(PValue::as_str) != Some(CLEAN_EXPOSURE) {
        reasons.push(format!(
            "origin exposure summary is {}, not {}",
            pv_repr(summary),
            gov_util::py_repr(CLEAN_EXPOSURE)
        ));
    }
    let classes_match = classes.len() == 1 && classes[0].as_str() == Some(CLEAN_EXPOSURE);
    if !classes_match {
        let classes_repr = if classes.is_empty() {
            "[]".to_string()
        } else {
            pv_repr(Some(&PValue::Arr(classes.clone())))
        };
        reasons.push(format!(
            "origin exposure classes are {classes_repr}, not exclusively {}",
            gov_util::py_repr(CLEAN_EXPOSURE)
        ));
    }
    let class_strings: Vec<String> = classes
        .iter()
        .map(|v| v.as_str().unwrap_or("").to_string())
        .collect();
    if class_strings.iter().any(|c| c == "consulted-proof-derived") {
        reasons.push("provenance includes consulted-proof-derived".to_string());
    }
    if class_strings.iter().any(|c| c == "mixed") {
        reasons.push("provenance is mixed (includes a non-clean origin)".to_string());
    }
    for cls in &class_strings {
        if cls.starts_with("pre-lock") || cls == "unknown-needs-review" {
            reasons.push(format!("provenance includes non-clean class {cls}"));
        }
    }
    if row
        .get("template_origin_legacy_exposure_class")
        .and_then(PValue::as_str)
        != Some("candidate-clean")
    {
        reasons.push(format!(
            "origin legacy exposure is {}, not 'candidate-clean'",
            pv_repr(row.get("template_origin_legacy_exposure_class"))
        ));
    }
    if row
        .get("row_construction_exposure_class")
        .and_then(PValue::as_str)
        == Some("unknown")
    {
        reasons.push("row construction exposure is 'unknown' (not clean)".to_string());
    }
    if let Some(crec) = construction_record {
        if crec.as_obj().is_some() {
            let exposure = crec
                .get("exposure")
                .filter(|v| truthy(Some(v)))
                .cloned()
                .unwrap_or_else(|| PValue::obj(Vec::new()));
            let human_raw = exposure.get("human_proof_consulted");
            let human = if truthy(human_raw) {
                str_of(human_raw)
            } else {
                String::new()
            };
            if !human.to_lowercase().starts_with("no") {
                reasons.push(format!(
                    "construction record human_proof_consulted is {}, not 'no...'",
                    gov_util::py_repr(&human)
                ));
            }
            let exposure_class = exposure.get("exposure_class");
            if exposure_class.and_then(PValue::as_str) == Some("unknown") {
                reasons.push(
                    "construction record exposure_class is 'unknown' (not clean)".to_string(),
                );
            }
            if exposure_class.and_then(PValue::as_str) == Some("development-exposed")
                && !human.to_lowercase().starts_with("no")
            {
                reasons.push(
                    "construction record is development-exposed without a recorded no-human-proof finding".to_string(),
                );
            }
        }
    }
    if let Some(oc) = row.get("origin_classification") {
        if oc.as_obj().is_some() {
            if oc.get("status").and_then(PValue::as_str) != Some("classified") {
                reasons.push(format!(
                    "origin classification status is {}",
                    pv_repr(oc.get("status"))
                ));
            }
            if oc.get("exposure_class").and_then(PValue::as_str) != Some(CLEAN_EXPOSURE) {
                reasons.push(format!(
                    "origin_classification exposure is {}",
                    pv_repr(oc.get("exposure_class"))
                ));
            }
            let human_raw = oc.get("human_proof_consulted");
            let human = if truthy(human_raw) {
                str_of(human_raw)
            } else {
                String::new()
            };
            if !human.to_lowercase().starts_with("no") {
                reasons.push(format!(
                    "origin_classification human_proof_consulted is {}, not 'no...'",
                    gov_util::py_repr(&human)
                ));
            }
        }
    }
    if let Some(PValue::Arr(tags)) = row.get("template_tags") {
        for tag in tags {
            let tid = tag.get("id");
            let lookup = if matches!(tid, None | Some(PValue::Null)) {
                "None".to_string()
            } else {
                pv_str(tid)
            };
            let Some(entry) = tags_by_id.get(&lookup) else {
                reasons.push(format!(
                    "template tag {} is missing from the template map",
                    pv_repr(tid)
                ));
                continue;
            };
            if entry.get("exposure_class").and_then(PValue::as_str) != Some(CLEAN_EXPOSURE) {
                reasons.push(format!(
                    "template {lookup} exposure is {}, not {}",
                    pv_repr(entry.get("exposure_class")),
                    gov_util::py_repr(CLEAN_EXPOSURE)
                ));
            }
            let human_raw = entry.get("human_proof_consulted");
            let human = if truthy(human_raw) {
                str_of(human_raw)
            } else {
                String::new()
            };
            if !human.to_lowercase().starts_with("no") {
                reasons.push(format!(
                    "template {lookup} human_proof_consulted is {}, not 'no...'",
                    gov_util::py_repr(&human)
                ));
            }
            if entry.get("legacy_exposure_class").and_then(PValue::as_str)
                != Some("candidate-clean")
            {
                reasons.push(format!(
                    "template {lookup} legacy exposure is {}",
                    pv_repr(entry.get("legacy_exposure_class"))
                ));
            }
        }
    }
    let status = row.get("self_contained_status");
    let eligible = row.get("strict_admission_eligible");
    let unbound = row.get("unbound_identifiers");
    if status.and_then(PValue::as_str) != Some("self_contained") {
        reasons.push(format!(
            "self_contained_status is {}, not 'self_contained'",
            pv_repr(status)
        ));
    }
    if !matches!(eligible, Some(PValue::Bool(true))) {
        reasons.push(format!(
            "strict_admission_eligible is {}, not True",
            pv_repr(eligible)
        ));
    }
    if truthy(unbound) {
        reasons.push(format!("unbound identifiers: {}", pv_repr(unbound)));
    }
    let task_value = row.get("task");
    let task_key = str_of(task_value);
    match scanner_by_task.get(&task_key) {
        None => reasons.push("task is missing from answer-self-containment.json".to_string()),
        Some(scan) => {
            if scan.get("status").and_then(PValue::as_str) != Some("self_contained") {
                reasons.push(format!(
                    "scanner status is {}, not 'self_contained'",
                    pv_repr(scan.get("status"))
                ));
            }
            if truthy(scan.get("unbound_identifiers")) {
                let names: Vec<PValue> = scan
                    .get("unbound_identifiers")
                    .and_then(PValue::as_arr)
                    .map(|items| {
                        items
                            .iter()
                            .map(|u| u.get("name").cloned().unwrap_or(PValue::Null))
                            .collect()
                    })
                    .unwrap_or_default();
                reasons.push(format!(
                    "scanner reports unbound identifiers: {}",
                    pv_repr(Some(&PValue::Arr(names)))
                ));
            }
        }
    }
    reasons
}

fn copy_field(out: &mut Vec<(String, PValue)>, key: &str, value: Option<&PValue>) {
    out.push((key.to_string(), value.cloned().unwrap_or(PValue::Null)));
}

pub fn derive_status(root: &Path) -> Result<PValue, String> {
    let coverage = load_csv(&root.join(COVERAGE_REL))?;
    let rows_doc = load_json(&root.join(ROWS_REL))?;
    let map_doc = load_json(&root.join(MAP_REL))?;
    let scanner_doc = load_json(&root.join(SCANNER_REPORT_REL))?;
    let strict_doc = load_json(&root.join(STRICT_STATUS_REL))?;

    if rows_doc.get("schema").and_then(PValue::as_str) != Some(ROWS_SCHEMA) {
        return Err("template-provenance-rows.json schema mismatch".to_string());
    }
    if map_doc.get("schema").and_then(PValue::as_str) != Some(MAP_SCHEMA) {
        return Err("template-provenance.json schema mismatch".to_string());
    }
    if scanner_doc.get("schema").and_then(PValue::as_str) != Some(SCANNER_SCHEMA) {
        return Err("answer-self-containment.json schema mismatch".to_string());
    }
    if strict_doc.get("schema").and_then(PValue::as_str) != Some(STRICT_SCHEMA) {
        return Err("self-containment-admission-status.json schema mismatch".to_string());
    }

    let accepted: Vec<&BTreeMap<String, String>> = coverage
        .iter()
        .filter(|r| r.get("status").map(|s| s.trim()).unwrap_or("") == "official_accepted")
        .collect();
    let mut accepted_tasks: Vec<String> = accepted
        .iter()
        .map(|r| {
            r.get("task")
                .map(|s| s.trim().to_string())
                .unwrap_or_default()
        })
        .collect();
    accepted_tasks.sort();
    let rows = rows_doc
        .get("rows")
        .and_then(PValue::as_arr)
        .ok_or_else(|| "template-provenance-rows.json has no rows list".to_string())?
        .to_vec();
    let mut row_tasks: Vec<String> = rows
        .iter()
        .map(|r| match r.get("task") {
            Some(PValue::Str(s)) => s.clone(),
            Some(PValue::Null) | None => String::new(),
            Some(v) => pv_str(Some(v)),
        })
        .collect();
    row_tasks.sort();
    if row_tasks != accepted_tasks {
        return Err(
            "template-provenance row tasks disagree with official_accepted coverage rows"
                .to_string(),
        );
    }
    let scanner_rows = scanner_doc
        .get("rows")
        .and_then(PValue::as_arr)
        .ok_or_else(|| "answer-self-containment.json has no rows list".to_string())?
        .to_vec();
    let mut scanner_by_task: BTreeMap<String, PValue> = BTreeMap::new();
    for r in scanner_rows {
        if r.as_obj().is_none() {
            continue;
        }
        let task = r.get("task");
        if truthy(task) {
            scanner_by_task.insert(str_of(task), r.clone());
        }
    }
    let scanner_keys: Vec<String> = scanner_by_task.keys().cloned().collect();
    if scanner_keys != accepted_tasks {
        return Err(
            "answer-self-containment rows disagree with official_accepted coverage rows"
                .to_string(),
        );
    }
    let strict_rows = strict_doc
        .get("rows")
        .and_then(PValue::as_arr)
        .map(|v| v.len())
        .unwrap_or(0);
    let strict_rows_is_list = strict_doc.get("rows").and_then(PValue::as_arr).is_some();
    if !strict_rows_is_list || strict_rows != accepted.len() {
        return Err(
            "self-containment-admission-status rows disagree with accepted rows".to_string(),
        );
    }
    let mut construction_records: BTreeMap<String, Option<PValue>> = BTreeMap::new();
    for row in &rows {
        let task_key = match row.get("task") {
            Some(v) if truthy(Some(v)) => str_of(Some(v)),
            Some(v) => str_of(Some(v)),
            None => "None".to_string(),
        };
        let rel_value = row.get("construction_record");
        if !truthy(rel_value) {
            construction_records.insert(task_key, None);
            continue;
        }
        let rel = str_of(rel_value);
        let rec_path = root.join(&rel);
        let loaded = if rec_path.is_file() {
            Some(load_json(&rec_path)?)
        } else {
            None
        };
        construction_records.insert(task_key, loaded);
    }

    let scope = rows_doc
        .get("scope")
        .filter(|v| truthy(Some(v)))
        .cloned()
        .unwrap_or_else(|| PValue::obj(Vec::new()));
    let lock_raw = scope.get("lock").cloned().unwrap_or(PValue::Null);
    if lock_raw.as_obj().is_none() {
        return Err("template-provenance-rows.json is missing lock metadata".to_string());
    }
    if lock_raw.get("history_status").and_then(PValue::as_str) != Some("determined")
        || lock_raw.get("timestamp").and_then(PValue::as_str) == Some("unknown")
        || lock_raw.get("commit").and_then(PValue::as_str) == Some("unknown")
    {
        return Err("lock metadata is not determined".to_string());
    }
    let lock = PValue::obj(vec![
        (
            "decision_record",
            lock_raw
                .get("decision_record")
                .cloned()
                .unwrap_or(PValue::Null),
        ),
        (
            "commit",
            lock_raw.get("commit").cloned().unwrap_or(PValue::Null),
        ),
        (
            "timestamp",
            lock_raw.get("timestamp").cloned().unwrap_or(PValue::Null),
        ),
        (
            "date",
            lock_raw.get("date").cloned().unwrap_or(PValue::Null),
        ),
        (
            "subject",
            lock_raw.get("subject").cloned().unwrap_or(PValue::Null),
        ),
        (
            "rule",
            lock_raw.get("rule").cloned().unwrap_or(PValue::Null),
        ),
    ]);
    let decision_record = ver_str(&lock, "decision_record");
    if !root.join(&decision_record).is_file() {
        return Err(format!("lock decision record missing: {decision_record}"));
    }

    let mut tags_by_id: BTreeMap<String, PValue> = BTreeMap::new();
    for key in ["templates", "related_lemma_sources"] {
        if let Some(PValue::Arr(items)) = map_doc.get(key) {
            for item in items {
                if item.as_obj().is_some() && truthy(item.get("id")) {
                    tags_by_id.insert(str_of(item.get("id")), item.clone());
                }
            }
        }
    }

    let mut post_lock_rows: Vec<PValue> = Vec::new();
    let mut included_rows: Vec<PValue> = Vec::new();
    let mut excluded_post_lock_rows: Vec<PValue> = Vec::new();
    let mut calendar_rows: Vec<PValue> = Vec::new();
    let mut calendar_included: Vec<PValue> = Vec::new();
    let mut calendar_excluded: Vec<PValue> = Vec::new();

    let mut sorted_rows = rows.clone();
    sorted_rows.sort_by(|a, b| {
        let ta = match a.get("task") {
            Some(PValue::Str(s)) => s.clone(),
            Some(PValue::Null) | None => String::new(),
            Some(v) => pv_str(Some(v)),
        };
        let tb = match b.get("task") {
            Some(PValue::Str(s)) => s.clone(),
            Some(PValue::Null) | None => String::new(),
            Some(v) => pv_str(Some(v)),
        };
        ta.cmp(&tb)
    });
    for row in &sorted_rows {
        let task = match row.get("task") {
            Some(PValue::Str(s)) => s.clone(),
            Some(PValue::Null) | None => String::new(),
            Some(v) => pv_str(Some(v)),
        };
        let lock_rel = row
            .get("construction_lock_relation")
            .cloned()
            .unwrap_or(PValue::Null);
        let crec = construction_records.get(&task).and_then(|v| v.as_ref());
        let reasons = clean_row_reasons(row, &tags_by_id, &scanner_by_task, crec);
        let crev_exposure = crec
            .filter(|c| c.as_obj().is_some())
            .and_then(|c| c.get("exposure"))
            .filter(|v| truthy(Some(v)))
            .cloned()
            .unwrap_or_else(|| PValue::obj(Vec::new()));
        let mut base: Vec<(String, PValue)> = Vec::new();
        base.push(("task".to_string(), PValue::str(task.clone())));
        copy_field(&mut base, "arch", row.get("arch"));
        copy_field(
            &mut base,
            "construction_receipt",
            row.get("construction_receipt"),
        );
        copy_field(
            &mut base,
            "construction_receipt_commit",
            row.get("construction_receipt_commit"),
        );
        copy_field(
            &mut base,
            "construction_receipt_timestamp",
            row.get("construction_receipt_timestamp"),
        );
        copy_field(
            &mut base,
            "construction_receipt_date",
            row.get("construction_receipt_date"),
        );
        copy_field(&mut base, "construction_lock_relation", Some(&lock_rel));
        copy_field(
            &mut base,
            "origin_exposure_summary",
            row.get("template_origin_exposure_summary"),
        );
        copy_field(
            &mut base,
            "origin_exposure_classes",
            row.get("template_origin_exposure_classes"),
        );
        copy_field(
            &mut base,
            "row_construction_exposure_class",
            row.get("row_construction_exposure_class"),
        );
        copy_field(
            &mut base,
            "construction_record",
            row.get("construction_record"),
        );
        copy_field(
            &mut base,
            "construction_record_exposure_class",
            crev_exposure.get("exposure_class"),
        );
        copy_field(
            &mut base,
            "construction_record_human_proof_consulted",
            crev_exposure.get("human_proof_consulted"),
        );
        copy_field(&mut base, "template_ids", row.get("template_ids"));
        copy_field(
            &mut base,
            "self_contained_status",
            row.get("self_contained_status"),
        );
        copy_field(
            &mut base,
            "strict_admission_eligible",
            row.get("strict_admission_eligible"),
        );
        copy_field(&mut base, "answer_sha256", row.get("answer_sha256"));
        let base_value = PValue::Obj(base);
        if lock_rel.as_str() == Some("post-lock") {
            post_lock_rows.push(base_value.clone());
            if reasons.is_empty() {
                included_rows.push(base_value.clone());
            } else {
                let mut excluded = match base_value.clone() {
                    PValue::Obj(members) => members,
                    _ => Vec::new(),
                };
                excluded.push((
                    "exclusion_reasons".to_string(),
                    PValue::Arr(reasons.iter().map(|r| PValue::str(r.clone())).collect()),
                ));
                excluded_post_lock_rows.push(PValue::Obj(excluded));
            }
        }
        let receipt_date = row.get("construction_receipt_date");
        if receipt_date == lock.get("date") {
            calendar_rows.push(base_value.clone());
            if reasons.is_empty() {
                calendar_included.push(base_value.clone());
            } else {
                let mut excluded = match base_value.clone() {
                    PValue::Obj(members) => members,
                    _ => Vec::new(),
                };
                excluded.push((
                    "exclusion_reasons".to_string(),
                    PValue::Arr(reasons.iter().map(|r| PValue::str(r.clone())).collect()),
                ));
                calendar_excluded.push(PValue::Obj(excluded));
            }
        }
    }
    let included_tasks: Vec<String> = included_rows
        .iter()
        .map(|r| pv_str(r.get("task")))
        .collect();
    let headline = format!(
        "{} {HEADLINE_PREFIX} row(s) ({})",
        included_rows.len(),
        if included_tasks.is_empty() {
            "none".to_string()
        } else {
            included_tasks.join(", ")
        }
    );
    let summary = strict_doc
        .get("summary")
        .filter(|v| truthy(Some(v)))
        .cloned()
        .unwrap_or_else(|| PValue::obj(Vec::new()));
    let strict_self = summary.get("self_contained_accepted");
    let strict_pending = summary.get("pending_repair_unbound");
    if !matches!(strict_self, Some(PValue::Int(_)) | Some(PValue::UInt(_)))
        || !matches!(strict_pending, Some(PValue::Int(_)) | Some(PValue::UInt(_)))
    {
        return Err("self-containment-admission-status summary is malformed".to_string());
    }
    let strict_self_val = strict_self.and_then(PValue::as_i64).unwrap_or(0);
    let strict_pending_val = strict_pending.and_then(PValue::as_i64).unwrap_or(0);
    if strict_self_val + strict_pending_val != accepted.len() as i64 {
        return Err(
            "self-containment-admission-status counts disagree with accepted rows".to_string(),
        );
    }
    let rows_counts = rows_doc
        .get("counts")
        .filter(|v| truthy(Some(v)))
        .cloned()
        .unwrap_or_else(|| PValue::obj(Vec::new()));
    let resolution = rows_counts
        .get("rows_by_origin_resolution")
        .cloned()
        .unwrap_or_else(|| PValue::obj(Vec::new()));
    let unmatched_classified = resolution
        .get("classified-from-construction-receipt")
        .cloned()
        .unwrap_or(PValue::int(0));
    let unmatched_unresolved = resolution
        .get("unresolved")
        .cloned()
        .unwrap_or(PValue::int(0));
    let counts = PValue::obj(vec![
        ("official_accepted_rows", PValue::int(accepted.len() as i64)),
        (
            "strict_self_contained_accepted",
            PValue::int(strict_self_val),
        ),
        ("strict_pending_repair", PValue::int(strict_pending_val)),
        (
            "post_lock_rows_exact_boundary",
            PValue::int(post_lock_rows.len() as i64),
        ),
        ("included_rows", PValue::int(included_rows.len() as i64)),
        (
            "excluded_post_lock_rows",
            PValue::int(excluded_post_lock_rows.len() as i64),
        ),
        (
            "calendar_day_post_lock_rows",
            PValue::int(calendar_rows.len() as i64),
        ),
        (
            "calendar_day_included_rows",
            PValue::int(calendar_included.len() as i64),
        ),
        (
            "calendar_day_excluded_rows",
            PValue::int(calendar_excluded.len() as i64),
        ),
        ("unmatched_rows_classified", unmatched_classified),
        ("unmatched_rows_unresolved", unmatched_unresolved),
    ]);

    let mut source_rels: Vec<String> = vec![
        COVERAGE_REL.to_string(),
        ROWS_REL.to_string(),
        MAP_REL.to_string(),
        SCANNER_REPORT_REL.to_string(),
        STRICT_STATUS_REL.to_string(),
        decision_record.clone(),
    ];
    let mut extra_rels: Vec<String> = rows
        .iter()
        .filter_map(|r| {
            let v = r.get("construction_record");
            if truthy(v) {
                Some(str_of(v))
            } else {
                None
            }
        })
        .collect();
    extra_rels.sort();
    extra_rels.dedup();
    for rel in extra_rels {
        if root.join(&rel).is_file() {
            source_rels.push(rel);
        }
    }
    let mut sources = Vec::new();
    for rel in &source_rels {
        sources.push(PValue::obj(vec![
            ("path", PValue::str(rel.clone())),
            ("sha256", PValue::str(sha256::hex_file(&root.join(rel))?)),
        ]));
    }

    let calendar_note = format!(
        "The primary boundary is the exact decision-0002 commit timestamp ({}). If the boundary were instead the calendar date {} (>=00:00Z), the same included row remains and the two pre-timestamp consulted-proof-derived rows on that date are still excluded (consulted provenance).",
        pv_str(lock.get("timestamp")),
        pv_str(lock.get("date"))
    );
    let mut calendar_excluded_with_reasons = Vec::new();
    for r in &calendar_excluded {
        calendar_excluded_with_reasons.push(r.clone());
    }
    let calendar_included_tasks = PValue::Arr(
        calendar_included
            .iter()
            .map(|r| PValue::str(pv_str(r.get("task"))))
            .collect(),
    );
    let strict_summary =
        format!("{strict_self_val} self-contained accepted + {strict_pending_val} pending repair");
    Ok(PValue::obj(vec![
        ("schema", PValue::str(SCHEMA)),
        ("generated_by", PValue::str("tools/clean_provenance_status.py")),
        (
            "scope",
            PValue::str(format!(
                "Separate third headline over the {} official_accepted rows. It counts only rows built after the decision-0002 lock with clean post-lock provenance and a strictly self-contained answer. It is separate from the {}/{} historical accepted ledger, the {} strict self-contained accepted (+{} pending repair) status, and any independent-construction claim (none is made). No coverage/admission/answer ledger is modified.",
                accepted.len(),
                accepted.len(),
                coverage.len(),
                strict_self_val,
                strict_pending_val
            )),
        ),
        ("separate_from_official_coverage", PValue::Bool(true)),
        ("separate_from_strict_self_containment", PValue::Bool(true)),
        ("independently_constructed_claim", PValue::Bool(false)),
        ("goal_metric", PValue::Bool(true)),
        ("coverage_mutated", PValue::Bool(false)),
        ("lock", lock.clone()),
        (
            "rule",
            PValue::obj(vec![
                ("id", PValue::str(RULE_ID)),
                ("definition", PValue::str(RULE_DEFINITION)),
                ("clean_exposure_class", PValue::str(CLEAN_EXPOSURE)),
                (
                    "required_self_contained_status",
                    PValue::str("self_contained"),
                ),
                ("required_strict_admission_eligible", PValue::Bool(true)),
                (
                    "excluded_provenance_classes",
                    PValue::arr(vec![
                        PValue::str("consulted-proof-derived"),
                        PValue::str("mixed"),
                        PValue::str("pre-lock-unknown"),
                        PValue::str("pre-lock-local-source"),
                        PValue::str("unknown-needs-review"),
                    ]),
                ),
            ]),
        ),
        ("counts", counts),
        ("headline", PValue::str(headline)),
        (
            "third_headline",
            PValue::obj(vec![
                (
                    "name",
                    PValue::str("Post-lock clean-provenance self-contained accepted"),
                ),
                ("count", PValue::int(included_rows.len() as i64)),
                (
                    "tasks",
                    PValue::Arr(
                        included_tasks
                            .iter()
                            .map(|t| PValue::str(t.clone()))
                            .collect(),
                    ),
                ),
                ("goal_metric_to_grow", PValue::Bool(true)),
                (
                    "separate_from",
                    PValue::obj(vec![
                        (
                            "historical_accepted",
                            PValue::str(format!(
                                "{}/{} accepted",
                                accepted.len(),
                                coverage.len()
                            )),
                        ),
                        ("strict_self_containment", PValue::str(strict_summary)),
                        (
                            "independent_construction",
                            PValue::str("yes 0 (not claimed)"),
                        ),
                    ]),
                ),
            ]),
        ),
        ("included_rows", PValue::arr(included_rows)),
        (
            "excluded_post_lock_rows",
            PValue::arr(excluded_post_lock_rows),
        ),
        (
            "lock_boundary_sensitivity",
            PValue::obj(vec![
                ("note", PValue::str(calendar_note)),
                (
                    "calendar_date",
                    lock.get("date").cloned().unwrap_or(PValue::Null),
                ),
                (
                    "post_lock_rows",
                    PValue::int(calendar_rows.len() as i64),
                ),
                (
                    "included_rows",
                    PValue::int(calendar_included.len() as i64),
                ),
                (
                    "excluded_rows",
                    PValue::int(calendar_excluded.len() as i64),
                ),
                ("calendar_included_tasks", calendar_included_tasks),
                (
                    "calendar_excluded",
                    PValue::arr(calendar_excluded_with_reasons),
                ),
            ]),
        ),
        ("sources", PValue::arr(sources)),
    ]))
}

fn ver_str<'a>(doc: &'a PValue, key: &str) -> String {
    match doc.get(key) {
        Some(PValue::Str(s)) => s.clone(),
        _ => "None".to_string(),
    }
}

pub fn render_json(doc: &PValue) -> String {
    format!("{}\n", doc.dumps_pretty(2, true, false))
}

pub fn render_md(doc: &PValue) -> String {
    let mut lines: Vec<String> = Vec::new();
    lines.push("# Post-lock clean-provenance self-contained headline (T11.120.5)".to_string());
    lines.push(String::new());
    lines.push(
        "Deterministic output of `tools/clean_provenance_status.py --write`; do not hand-edit."
            .to_string(),
    );
    lines.push(String::new());
    let c = doc.get("counts").cloned().unwrap_or(PValue::Null);
    lines.push(format!(
        "This is a **separate third headline** over the {} official accepted rows. It is not the {}/898 historical accepted count, not the {} strict self-contained accepted (+{} pending repair) status, and not an independent-construction claim.",
        pv_str(c.get("official_accepted_rows")),
        pv_str(c.get("official_accepted_rows")),
        pv_str(c.get("strict_self_contained_accepted")),
        pv_str(c.get("strict_pending_repair"))
    ));
    lines.push(String::new());
    lines.push(format!("- headline: **{}**", pv_str(doc.get("headline"))));
    lines.push(format!(
        "- rule id: `{}`",
        pv_str(doc.get("rule").and_then(|r| r.get("id")))
    ));
    lines.push(format!(
        "- rule: {}",
        pv_str(doc.get("rule").and_then(|r| r.get("definition")))
    ));
    let lock = doc.get("lock").cloned().unwrap_or(PValue::Null);
    lines.push(format!(
        "- lock decision: `{}` commit `{}` ({})",
        pv_str(lock.get("decision_record")),
        pv_str(lock.get("commit")),
        pv_str(lock.get("timestamp"))
    ));
    lines.push(format!("- locked rule: {}", pv_str(lock.get("rule"))));
    lines.push(String::new());
    lines.push("## Counts".to_string());
    lines.push(String::new());
    lines.push(format!(
        "- official accepted rows: **{}**",
        pv_str(c.get("official_accepted_rows"))
    ));
    lines.push(format!(
        "- strict self-contained accepted: **{}**",
        pv_str(c.get("strict_self_contained_accepted"))
    ));
    lines.push(format!(
        "- strict pending repair: **{}**",
        pv_str(c.get("strict_pending_repair"))
    ));
    lines.push(format!(
        "- post-lock rows (exact commit boundary): **{}**",
        pv_str(c.get("post_lock_rows_exact_boundary"))
    ));
    lines.push(format!(
        "- included third-headline rows: **{}**",
        pv_str(c.get("included_rows"))
    ));
    lines.push(format!(
        "- excluded post-lock rows: **{}**",
        pv_str(c.get("excluded_post_lock_rows"))
    ));
    let cal = doc
        .get("lock_boundary_sensitivity")
        .cloned()
        .unwrap_or(PValue::Null);
    lines.push(format!(
        "- calendar-day sensitivity ({}): post-lock rows **{}**, included **{}**, excluded **{}**",
        pv_str(cal.get("calendar_date")),
        pv_str(c.get("calendar_day_post_lock_rows")),
        pv_str(c.get("calendar_day_included_rows")),
        pv_str(c.get("calendar_day_excluded_rows")),
    ));
    lines.push(format!(
        "- classified unmatched rows from template provenance: **{}** (unresolved **{}**)",
        pv_str(c.get("unmatched_rows_classified")),
        pv_str(c.get("unmatched_rows_unresolved"))
    ));
    lines.push(String::new());
    lines.push("## Included rows (goal metric to grow)".to_string());
    lines.push(String::new());
    lines.push(
        "| task | arch | construction receipt | build date | origin exposure | row construction exposure | construction record exposure / human proof | self-contained | answer sha256 |"
            .to_string(),
    );
    lines.push("|---|---|---|---|---|---|---|---|---|".to_string());
    if let Some(PValue::Arr(rows)) = doc.get("included_rows") {
        for row in rows {
            let crev = if truthy(row.get("construction_record")) {
                format!(
                    "`{}` / `{}`",
                    pv_str(row.get("construction_record_exposure_class")),
                    pv_str(row.get("construction_record_human_proof_consulted"))
                )
            } else {
                "—".to_string()
            };
            lines.push(format!(
                "| `{}` | {} | `{}` | {} | `{}` | `{}` | {} | `{}` | `{}` |",
                pv_str(row.get("task")),
                pv_str(row.get("arch")),
                pv_str(row.get("construction_receipt")),
                pv_str(row.get("construction_receipt_date")),
                pv_str(row.get("origin_exposure_summary")),
                pv_str(row.get("row_construction_exposure_class")),
                crev,
                pv_str(row.get("self_contained_status")),
                pv_str(row.get("answer_sha256")),
            ));
        }
    }
    lines.push(String::new());
    lines.push("## Excluded post-lock rows".to_string());
    lines.push(String::new());
    lines.push(
        "| task | origin exposure | construction exposure | self-contained | exclusion reasons |"
            .to_string(),
    );
    lines.push("|---|---|---|---|---|".to_string());
    if let Some(PValue::Arr(rows)) = doc.get("excluded_post_lock_rows") {
        for row in rows {
            let reasons = pv_str(row.get("exclusion_reasons"))
                .trim_matches(|c| c == '[' || c == ']')
                .to_string();
            let _ = reasons;
            let joined = match row.get("exclusion_reasons") {
                Some(PValue::Arr(items)) => items
                    .iter()
                    .map(|v| pv_str(Some(v)))
                    .collect::<Vec<_>>()
                    .join("; "),
                _ => String::new(),
            };
            lines.push(format!(
                "| `{}` | `{}` | `{}` | `{}` | {} |",
                pv_str(row.get("task")),
                pv_str(row.get("origin_exposure_summary")),
                pv_str(row.get("row_construction_exposure_class")),
                pv_str(row.get("self_contained_status")),
                joined.replace('|', "\\|"),
            ));
        }
    }
    lines.push(String::new());
    lines.push("## Lock-boundary sensitivity".to_string());
    lines.push(String::new());
    lines.push(pv_str(cal.get("note")));
    lines.push(String::new());
    lines.push("Calendar-date excluded rows:".to_string());
    lines.push(String::new());
    lines.push("| task | origin exposure | exclusion reasons |".to_string());
    lines.push("|---|---|---|".to_string());
    if let Some(PValue::Arr(rows)) = cal.get("calendar_excluded") {
        for row in rows {
            let joined = match row.get("exclusion_reasons") {
                Some(PValue::Arr(items)) => items
                    .iter()
                    .map(|v| pv_str(Some(v)))
                    .collect::<Vec<_>>()
                    .join("; "),
                _ => String::new(),
            };
            lines.push(format!(
                "| `{}` | `{}` | {} |",
                pv_str(row.get("task")),
                pv_str(row.get("origin_exposure_summary")),
                joined.replace('|', "\\|"),
            ));
        }
    }
    lines.push(String::new());
    lines.push("## Sources".to_string());
    lines.push(String::new());
    if let Some(PValue::Arr(sources)) = doc.get("sources") {
        for src in sources {
            lines.push(format!(
                "- `{}` (`{}`)",
                pv_str(src.get("path")),
                pv_str(src.get("sha256"))
            ));
        }
    }
    lines.push(String::new());
    lines.join("\n") + "\n"
}

fn write_text(path: &Path, text: &str) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    fs::write(path, text.as_bytes()).map_err(|e| e.to_string())
}

pub fn run_cli(argv: &[String]) -> i32 {
    let mut root = repo_root();
    let mut write = false;
    let mut check = false;
    let mut i = 0usize;
    while i < argv.len() {
        let token = &argv[i];
        if token == "--root" {
            i += 1;
            let Some(value) = argv.get(i) else {
                eprintln!("clean_provenance_status: error: --root needs a value");
                return 2;
            };
            root = PathBuf::from(value);
        } else if let Some(value) = token.strip_prefix("--root=") {
            root = PathBuf::from(value);
        } else if token == "--write" {
            write = true;
        } else if token == "--check" {
            check = true;
        } else if token == "-h" || token == "--help" {
            println!("usage: clean_provenance_status [--root ROOT] [--write | --check]");
            return 0;
        } else {
            eprintln!("clean_provenance_status: error: unrecognized arguments: {token}");
            return 2;
        }
        i += 1;
    }
    if write && check {
        eprintln!("clean_provenance_status: error: --write and --check are mutually exclusive");
        return 2;
    }
    let root = gov_util::realpath_py(&root);
    let doc = match derive_status(&root) {
        Ok(doc) => doc,
        Err(error) => {
            eprintln!("clean_provenance_status: REFUSED: {error}");
            return 2;
        }
    };
    let json_text = render_json(&doc);
    let md_text = render_md(&doc);
    let c = doc.get("counts").cloned().unwrap_or(PValue::Null);
    let headline = pv_str(doc.get("headline"));
    let summary_tail = format!(
        "official_accepted={} strict_self_contained={} included={} post_lock_rows={} excluded={} headline='{headline}'",
        pv_str(c.get("official_accepted_rows")),
        pv_str(c.get("strict_self_contained_accepted")),
        pv_str(c.get("included_rows")),
        pv_str(c.get("post_lock_rows_exact_boundary")),
        pv_str(c.get("excluded_post_lock_rows")),
    );
    if write {
        if let Err(error) = write_text(&root.join(REPORT_JSON_REL), &json_text) {
            eprintln!("clean_provenance_status: REFUSED: {error}");
            return 2;
        }
        if let Err(error) = write_text(&root.join(REPORT_MD_REL), &md_text) {
            eprintln!("clean_provenance_status: REFUSED: {error}");
            return 2;
        }
        println!(
            "clean_provenance_status: wrote {REPORT_JSON_REL} ({} bytes), {REPORT_MD_REL} ({} bytes); {summary_tail}",
            json_text.len(),
            md_text.len(),
        );
        return 0;
    }
    if check {
        let mut ok = true;
        for (rel, expected) in [
            (REPORT_JSON_REL, json_text.as_str()),
            (REPORT_MD_REL, md_text.as_str()),
        ] {
            let path = root.join(rel);
            if !path.is_file() {
                eprintln!("clean_provenance_status: missing report {rel}");
                ok = false;
                continue;
            }
            let actual = fs::read_to_string(&path).unwrap_or_default();
            if actual != expected {
                eprintln!("clean_provenance_status: DRIFT: stale report {rel}");
                ok = false;
            }
        }
        if !ok {
            return 1;
        }
        println!("clean_provenance_status: OK {summary_tail}");
        return 0;
    }
    println!("clean_provenance_status: {summary_tail}");
    0
}

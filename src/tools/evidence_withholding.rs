//! Withholding-protocol validation (`--check-withholding` and the
//! independence dimension, ported from `tools/evidence_dimensions.py`).

use std::fs;
use std::path::Path;

use crate::tools::evidence_construction::ConstructionEntry;
use crate::tools::evidence_util as eu;
use crate::tools::gov_util;
use crate::tools::json::{self, Json};

pub const REQUIRED_PRESENT_ARTIFACTS: &[&str] = &["human_target_proof"];

pub fn validate_withholding_record(
    ctx: &eu::EvidenceContext,
    record: &Json,
    protocol: &Json,
    protocol_path: &Path,
) -> (bool, String) {
    if !matches!(record, Json::Obj(_)) {
        return (false, "record-not-an-object".to_string());
    }
    let protocol_id = match protocol.get("protocol") {
        Some(Json::Str(text)) if !text.is_empty() => text.clone(),
        _ => return (false, "protocol-id-missing".to_string()),
    };
    let version = match protocol.get("version") {
        Some(value @ (Json::Int(_) | Json::UInt(_))) => value.clone(),
        _ => return (false, "protocol-version-missing".to_string()),
    };
    for field in [
        "task",
        "protocol",
        "protocol_version",
        "withheld",
        "verifier",
        "run_id",
        "receipt",
        "receipt_sha256",
        "sealed_at",
    ] {
        let value = record.get(field);
        let missing = match value {
            None | Some(Json::Null) => true,
            Some(Json::Str(text)) => text.is_empty(),
            Some(Json::Arr(items)) => items.is_empty(),
            Some(Json::Obj(map)) => map.is_empty(),
            _ => false,
        };
        if missing {
            return (false, format!("missing-field:{field}"));
        }
    }
    let record_protocol = record.get("protocol").cloned().unwrap_or(Json::Null);
    if record_protocol.as_str() != Some(protocol_id.as_str()) {
        return (
            false,
            format!("protocol-mismatch:{}", eu::py_repr_value(&record_protocol)),
        );
    }
    let record_version = record
        .get("protocol_version")
        .cloned()
        .unwrap_or(Json::Null);
    if record_version != version {
        return (
            false,
            format!(
                "protocol-version-mismatch:{}",
                eu::py_repr_value(&record_version)
            ),
        );
    }
    if record.get("verified").and_then(Json::as_bool) != Some(true) {
        return (false, "not-verified".to_string());
    }
    let withheld = record.get("withheld").cloned().unwrap_or(Json::Null);
    let Json::Arr(withheld_items) = withheld else {
        return (false, "withheld-not-a-list".to_string());
    };
    if withheld_items.is_empty() {
        return (false, "withheld-empty".to_string());
    }
    let mut required: Vec<String> = eu::json_array(protocol.get("withheld_artifacts"))
        .iter()
        .filter_map(|value| value.as_str().map(|s| s.to_string()))
        .collect();
    required.sort();
    required.dedup();
    let mut named: Vec<String> = Vec::new();
    for item in &withheld_items {
        if !matches!(item, Json::Obj(_)) {
            return (false, "withheld-item-not-an-object".to_string());
        }
        let artifact = match item.get("artifact") {
            Some(Json::Str(text)) if !text.is_empty() => text.clone(),
            _ => return (false, "withheld-item-missing-artifact".to_string()),
        };
        let absent_value = item.get("absent");
        let absent_true = absent_value.and_then(Json::as_bool) == Some(true);
        let absent_false = absent_value.and_then(Json::as_bool) == Some(false);
        if absent_true {
            if REQUIRED_PRESENT_ARTIFACTS.contains(&artifact.as_str()) {
                return (
                    false,
                    format!("withheld-item-absent-not-permitted:{artifact}"),
                );
            }
            if item.get("sha256").is_some() {
                return (
                    false,
                    format!("withheld-item-absent-with-digest:{artifact}"),
                );
            }
            let reason = item.get("reason").and_then(Json::as_str).unwrap_or("");
            if reason.trim().is_empty() {
                return (
                    false,
                    format!("withheld-item-absent-without-reason:{artifact}"),
                );
            }
        } else if !absent_value.map_or(true, |v| matches!(v, Json::Null) || absent_false) {
            return (false, format!("withheld-item-bad-absent:{artifact}"));
        } else {
            let digest = item.get("sha256").and_then(Json::as_str).unwrap_or("");
            if !eu::is_hex64(Some(digest)) {
                return (false, format!("withheld-item-bad-digest:{artifact}"));
            }
        }
        named.push(artifact);
    }
    let missing: Vec<String> = required
        .iter()
        .filter(|name| !named.contains(name))
        .cloned()
        .collect();
    if !missing.is_empty() {
        let mut sorted = missing;
        sorted.sort();
        return (
            false,
            format!("withheld-artifacts-incomplete:{}", sorted.join(",")),
        );
    }
    let claimed = record
        .get("receipt_sha256")
        .map(eu::py_str)
        .unwrap_or_default()
        .trim()
        .to_ascii_lowercase();
    if !eu::is_hex64(Some(&claimed)) {
        return (
            false,
            format!("receipt-sha256-malformed:{}", gov_util::py_repr(&claimed)),
        );
    }
    let receipt_value = record.get("receipt").map(eu::py_str).unwrap_or_default();
    let receipt_path = eu::resolve_receipt(&ctx.root, protocol_path, &receipt_value);
    if !receipt_path.is_file() {
        return (false, format!("receipt-missing:{receipt_value}"));
    }
    let actual = match eu::file_sha256(&receipt_path) {
        Ok(value) => value,
        Err(error) => return (false, format!("receipt-missing:{error}")),
    };
    if actual != claimed {
        return (
            false,
            format!("receipt-sha256-mismatch:claimed={claimed}:actual={actual}"),
        );
    }
    (true, String::new())
}

pub fn independence_dimension(
    ctx: &eu::EvidenceContext,
    task: &str,
    coverage_row: &Json,
    protocol: &Json,
    protocol_path: &Path,
    construction_entry: Option<&ConstructionEntry>,
) -> (String, String) {
    let construction = coverage_row
        .get("construction")
        .and_then(Json::as_str)
        .unwrap_or("")
        .trim()
        .to_string();
    if construction.starts_with("transplanted:") {
        return (
            "no".to_string(),
            "disclosed-transplant: the coverage row records `construction = transplanted:<receipt>`, so the answer was derived from the human target proof body; the target proof was not withheld and the row is non-independent by definition.".to_string(),
        );
    }
    if let Some(entry) = construction_entry {
        let record = &entry.record;
        let where_path = format!("construction-record:{}", entry.path);
        let method = record
            .get("method")
            .and_then(Json::as_str)
            .unwrap_or("")
            .trim()
            .to_string();
        if record
            .get("independently_constructed")
            .and_then(Json::as_bool)
            == Some(true)
        {
            if method != "independent-synthesis" {
                return (
                    "no".to_string(),
                    format!("{where_path}:claims-independence-with-method={method}"),
                );
            }
            let records = protocol
                .get("records")
                .filter(|v| matches!(v, Json::Obj(_)));
            let entry = records.and_then(|r| r.get(task));
            let Some(entry) = entry else {
                return (
                    "no".to_string(),
                    format!("{where_path}:claims-independence-without-withholding-record"),
                );
            };
            let (ok, reason) = validate_withholding_record(ctx, entry, protocol, protocol_path);
            if ok {
                return ("yes".to_string(), String::new());
            }
            return (
                "no".to_string(),
                format!("{where_path}:withholding-record-invalid:{reason}"),
            );
        }
        return (
            "no".to_string(),
            format!("{where_path}:method={method}:not-independently-constructed"),
        );
    }
    let records = protocol
        .get("records")
        .filter(|v| matches!(v, Json::Obj(_)));
    let entry = records.and_then(|r| r.get(task));
    let Some(entry) = entry else {
        if !eu::py_truthy(Some(protocol)) {
            return (
                "unknown".to_string(),
                "no-verified-target-proof-withholding-record: independent construction requires a preregistered protocol in `research/protocols/withholding.json` naming the withheld artefacts (the human target proof and any pre-proved equivalent theorem) and a receipt verifying the withholding was in force while the answer was derived. `construction = generated` records who ran the emitter, not withholding; an identical answer digest is deterministic reproducibility, not independence.".to_string(),
            );
        }
        return (
            "unknown".to_string(),
            "task-not-in-withholding-protocol".to_string(),
        );
    };
    let (ok, reason) = validate_withholding_record(ctx, entry, protocol, protocol_path);
    if ok {
        ("yes".to_string(), String::new())
    } else {
        (
            "no".to_string(),
            format!("withholding-record-invalid:{reason}"),
        )
    }
}

pub fn check_withholding_lines(ctx: &eu::EvidenceContext, path: &str) -> (i32, Vec<String>) {
    let mut lines: Vec<String> = Vec::new();
    let path_obj = Path::new(path);
    if !path_obj.exists() {
        lines.push(format!("withholding protocol not found: {path}"));
        return (1, lines);
    }
    let bytes = match fs::read(path_obj) {
        Ok(bytes) => bytes,
        Err(_) => {
            lines.push(format!("withholding protocol not found: {path}"));
            return (1, lines);
        }
    };
    let protocol = match json::parse_exact(&bytes) {
        Ok(value) => value,
        Err(_) => {
            lines.push(format!("withholding protocol not found: {path}"));
            return (1, lines);
        }
    };
    let mut problems: Vec<String> = Vec::new();
    let protocol_id = protocol.get("protocol");
    if !matches!(protocol_id, Some(Json::Str(text)) if !text.is_empty()) {
        problems.push("protocol-id-missing".to_string());
    }
    if !matches!(protocol.get("version"), Some(Json::Int(_) | Json::UInt(_))) {
        problems.push("protocol-version-missing".to_string());
    }
    let declared = protocol.get("withheld_artifacts");
    if !matches!(declared, Some(Json::Arr(items)) if !items.is_empty()) {
        problems.push("withheld-artifacts-missing".to_string());
    }
    let records = match protocol.get("records") {
        Some(Json::Obj(map)) => map.clone(),
        _ => {
            problems.push("records-not-an-object".to_string());
            std::collections::BTreeMap::new()
        }
    };
    let mut accepted = 0usize;
    for (task, record) in &records {
        if matches!(record, Json::Obj(_))
            && record.get("task").and_then(Json::as_str) != Some(task.as_str())
        {
            let task_value = record.get("task").cloned().unwrap_or(Json::Null);
            problems.push(format!(
                "{task}:task-key-mismatch:{}",
                eu::py_repr_value(&task_value)
            ));
            lines.push(format!("  refuse {task}: task-key-mismatch"));
            continue;
        }
        let (ok, reason) = validate_withholding_record(ctx, record, &protocol, path_obj);
        if ok {
            accepted += 1;
            lines.push(format!("  accept {task}"));
        } else {
            problems.push(format!("{task}:{reason}"));
            lines.push(format!("  refuse {task}: {reason}"));
        }
    }
    lines.push(format!("records {}", records.len()));
    lines.push(format!("accepted {accepted}"));
    if !problems.is_empty() {
        lines.push(format!("refused {}", problems.join("; ")));
        return (1, lines);
    }
    (0, lines)
}

pub fn check_withholding(ctx: &eu::EvidenceContext, path: &str) -> i32 {
    let (rc, lines) = check_withholding_lines(ctx, path);
    for line in lines {
        println!("{line}");
    }
    rc
}

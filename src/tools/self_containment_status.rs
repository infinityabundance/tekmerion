//! Native port of the strict self-containment admission status gate
//! (`tools/self_containment_status.py`, T11.131.2b). **Not on the verdict path.**

use std::fs;
use std::path::Path;

use crate::tools::json::{self, Json};

pub const STATUS_REPORT_REL: &str = "research/axis-a/self-containment-admission-status.json";
pub const STATUS_SCHEMA: &str = "tekmerion.self-containment-admission-status.v1";
pub const CLASS_SELF_CONTAINED: &str = "self_contained_accepted";
pub const CLASS_PENDING_REPAIR: &str = "pending_repair_unbound";

fn load_status_report(root: &Path) -> Result<Json, String> {
    let path = root.join(STATUS_REPORT_REL);
    let bytes =
        fs::read(&path).map_err(|error| format!("strict status report unavailable: {error}"))?;
    let report = json::parse_exact(&bytes)
        .map_err(|error| format!("strict status report unavailable: {error}"))?;
    if !matches!(report, Json::Obj(_)) || report.get_str("schema") != Some(STATUS_SCHEMA) {
        return Err("strict status report schema mismatch".to_string());
    }
    match report.get("rows").and_then(Json::as_array) {
        Some(rows) if !rows.is_empty() => Ok(report),
        _ => Err("strict status report has no rows".to_string()),
    }
}

fn is_eligible(row: &Json) -> bool {
    if !matches!(row, Json::Obj(_)) {
        return false;
    }
    let unbound = row.get("unbound_identifiers").and_then(Json::as_array);
    if unbound.map_or(true, |items| !items.is_empty()) {
        return false;
    }
    let unbound_count = match row.get("unbound_count") {
        Some(Json::Int(n)) => *n,
        Some(Json::UInt(n)) => *n as i64,
        Some(Json::Str(text)) => match text.trim().parse::<i64>() {
            Ok(n) => n,
            Err(_) => return false,
        },
        Some(Json::Num(n)) if n.fract() == 0.0 => *n as i64,
        None => -1,
        _ => return false,
    };
    row.get_str("status") == Some("self_contained")
        && row.get_str("classification") == Some(CLASS_SELF_CONTAINED)
        && row.get("strict_admission_eligible").and_then(Json::as_bool) == Some(true)
        && row.get("pending_repair").and_then(Json::as_bool) == Some(false)
        && unbound_count == 0
}

pub fn strict_gate_problem(task: &str, root: &Path) -> String {
    let report = match load_status_report(root) {
        Ok(report) => report,
        Err(error) => return format!("self_containment:status-report-unavailable:{error}"),
    };
    let rows = report.get("rows").and_then(Json::as_array).unwrap_or(&[]);
    let found = rows
        .iter()
        .find(|row| matches!(row, Json::Obj(_)) && row.get_str("task") == Some(task));
    let Some(row) = found else {
        return String::new();
    };
    if is_eligible(row) {
        return String::new();
    }
    let task_value = row
        .get("task")
        .map(crate::tools::evidence_util::py_str)
        .unwrap_or_else(|| "?".into());
    let names = row
        .get("unbound_identifiers")
        .and_then(Json::as_array)
        .map(|items| {
            items
                .iter()
                .map(crate::tools::evidence_util::py_str)
                .collect::<Vec<_>>()
                .join(",")
        })
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "-".into());
    let classification = row
        .get("classification")
        .map(crate::tools::evidence_util::py_repr_value)
        .unwrap_or_else(|| "None".into());
    let status = row
        .get("status")
        .map(crate::tools::evidence_util::py_repr_value)
        .unwrap_or_else(|| "None".into());
    let inner = format!(
        "strict-self-containment-refused:task={task_value}:classification={classification}:status={status}:unbound={names}:purpose=existing-row strict admission of {task}"
    );
    format!("self_containment:strict-status-refused:{task}:{inner}")
}

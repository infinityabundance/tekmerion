//! Native port of the strict self-containment admission status gate and
//! status report/CLI (`tools/self_containment_status.py`, T11.131.6b).
//! **Not on the verdict path.**

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

use crate::tools::csv;
use crate::tools::json::{self, Json};
use crate::tools::measurement_util::PValue;
use crate::tools::reuse_guard;
use crate::tools::sealed_common::*;
use crate::tools::sha256;

pub const STATUS_REPORT_REL: &str = "research/axis-a/self-containment-admission-status.json";
pub const STATUS_MD_REL: &str = "research/axis-a/self-containment-admission-status.md";
pub const COVERAGE_REL: &str = "research/axis-a/coverage.csv";
pub const SCANNER_REPORT_REL: &str = "research/axis-a/answer-self-containment.json";
pub const ALLOWLIST_REL: &str = "tools/answer_self_containment_allowlist.json";
pub const STATUS_SCHEMA: &str = "tekmerion.self-containment-admission-status.v1";
pub const SCANNER_SCHEMA: &str = "tekmerion.answer-self-containment.v1";
pub const CLASS_SELF_CONTAINED: &str = "self_contained_accepted";
pub const CLASS_PENDING_REPAIR: &str = "pending_repair_unbound";
pub const EXPECTED_ACCEPTED_ROWS: i64 = 293;
pub const EXPECTED_SELF_CONTAINED: i64 = 260;
pub const EXPECTED_PENDING_REPAIR: i64 = 33;

fn load_status_report(root: &Path) -> Result<Json, String> {
    let path = root.join(STATUS_REPORT_REL);
    let bytes =
        fs::read(&path).map_err(|error| format!("strict status report unavailable: {error}"))?;
    let report = json::parse_exact(&bytes)
        .map_err(|error| format!("strict status report unavailable: {error}"))?;
    reuse_guard::refuse_json("self_containment_status report", &report)?;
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

// ---------------------------------------------------------------------------
// Status derivation and rendering (T11.131.6b)
// ---------------------------------------------------------------------------

fn pv_py_repr(value: Option<&PValue>) -> String {
    match value {
        None | Some(PValue::Null) => "None".into(),
        Some(PValue::Bool(true)) => "True".into(),
        Some(PValue::Bool(false)) => "False".into(),
        Some(PValue::Int(n)) => n.to_string(),
        Some(PValue::UInt(n)) => n.to_string(),
        Some(PValue::Float(n)) => crate::tools::measurement_util::py_float_repr(*n),
        Some(PValue::Str(s)) => crate::tools::gov_util::py_repr(s),
        Some(PValue::Arr(items)) => format!(
            "[{}]",
            items
                .iter()
                .map(|v| pv_py_repr(Some(v)))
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
                    pv_py_repr(Some(v))
                ))
                .collect::<Vec<_>>()
                .join(", ")
        ),
    }
}

fn pv_py_str(value: Option<&PValue>) -> String {
    match value {
        None | Some(PValue::Null) => "None".into(),
        Some(PValue::Bool(true)) => "True".into(),
        Some(PValue::Bool(false)) => "False".into(),
        Some(PValue::Str(s)) => s.clone(),
        Some(PValue::Int(n)) => n.to_string(),
        Some(PValue::UInt(n)) => n.to_string(),
        Some(PValue::Float(n)) => crate::tools::measurement_util::py_float_repr(*n),
        Some(other) => pv_py_repr(Some(other)),
    }
}

fn is_hex64_value(value: Option<&PValue>) -> bool {
    match value.and_then(PValue::as_str) {
        Some(text) => text.len() == 64 && text.chars().all(|c| c.is_ascii_hexdigit()),
        None => false,
    }
}

fn classify_row(status: &str, names: &[String]) -> Result<(String, bool), String> {
    if status == "self_contained" && names.is_empty() {
        return Ok((CLASS_SELF_CONTAINED.to_string(), true));
    }
    if status == "unbound" && !names.is_empty() {
        return Ok((CLASS_PENDING_REPAIR.to_string(), false));
    }
    let names_repr = format!(
        "[{}]",
        names
            .iter()
            .map(|n| crate::tools::gov_util::py_repr(n))
            .collect::<Vec<_>>()
            .join(", ")
    );
    Err(format!(
        "inconsistent row: status={}, unbound={names_repr}",
        crate::tools::gov_util::py_repr(status)
    ))
}

fn unbound_names(row: &PValue, task: &str) -> Result<(Vec<String>, BTreeMap<String, i64>), String> {
    let items = match row.get("unbound_identifiers").and_then(PValue::as_arr) {
        Some(items) => items,
        None => return Err(format!("{task}: unbound_identifiers is not a list")),
    };
    let mut names: Vec<String> = Vec::new();
    let mut occurrences: BTreeMap<String, i64> = BTreeMap::new();
    for item in items {
        if !matches!(item, PValue::Obj(_)) {
            return Err(format!("{task}: unbound identifier entry is not an object"));
        }
        let name = match item.get("name").and_then(PValue::as_str) {
            Some(name) if !name.is_empty() => name.to_string(),
            _ => return Err(format!("{task}: unbound identifier entry has no name")),
        };
        let occ = match item.get("occurrences") {
            Some(PValue::Int(n)) if *n > 0 => *n,
            Some(PValue::UInt(n)) if *n > 0 && *n <= i64::MAX as u64 => *n as i64,
            _ => {
                return Err(format!(
                    "{task}: unbound identifier {name} has bad occurrences"
                ))
            }
        };
        if occurrences.contains_key(&name) {
            return Err(format!("{task}: duplicate unbound identifier {name}"));
        }
        names.push(name.clone());
        occurrences.insert(name, occ);
    }
    names.sort();
    if let Some(recorded) = row.get("unbound_count") {
        if !matches!(recorded, PValue::Null) {
            let recorded_int = recorded.as_i64();
            if recorded_int != Some(names.len() as i64) {
                return Err(format!(
                    "{task}: unbound_count={} disagrees with {} entries",
                    pv_py_str(Some(recorded)),
                    names.len()
                ));
            }
        }
    }
    Ok((names, occurrences))
}

pub fn derive_status(root: &Path) -> Result<PValue, String> {
    let coverage_path = root.join(COVERAGE_REL);
    let scanner_path = root.join(SCANNER_REPORT_REL);
    let allowlist_path = root.join(ALLOWLIST_REL);
    for (label, path) in [
        ("coverage ledger", &coverage_path),
        ("self-containment scanner report", &scanner_path),
        ("scanner allowlist", &allowlist_path),
    ] {
        if !path.is_file() {
            return Err(format!(
                "{label} missing: {}",
                path.strip_prefix(root)
                    .map(|p| p.to_string_lossy().replace('\\', "/"))
                    .unwrap_or_else(|_| path.to_string_lossy().into_owned())
            ));
        }
    }
    let coverage_sha = sha256_file(&coverage_path)?;
    let scanner_sha = sha256_file(&scanner_path)?;
    let allowlist_sha = sha256_file(&allowlist_path)?;
    let coverage_text = read_text(&coverage_path)?;
    let coverage_rows = csv::parse_dicts(&coverage_text)?;
    let total_rows = coverage_rows.len() as i64;
    let mut accepted_tasks: Vec<String> = Vec::new();
    for row in &coverage_rows {
        if row.get("status").map(|s| s.as_str()) == Some("official_accepted") {
            accepted_tasks.push(row.get("task").cloned().unwrap_or_default());
        }
    }
    let accepted_set: BTreeSet<String> = accepted_tasks.iter().cloned().collect();
    if accepted_tasks.len() != accepted_set.len() {
        return Err("duplicate official_accepted task in coverage ledger".to_string());
    }
    if accepted_tasks.len() as i64 != EXPECTED_ACCEPTED_ROWS {
        return Err(format!(
            "official_accepted rows = {}, expected {EXPECTED_ACCEPTED_ROWS}",
            accepted_tasks.len()
        ));
    }
    let scanner = read_json_pv(&scanner_path)
        .map_err(|error| format!("scanner report unreadable: {error}"))?;
    reuse_guard::refuse_pvalue("self_containment_status scanner report", &scanner)?;
    if !matches!(scanner, PValue::Obj(_)) {
        return Err("scanner report is not an object".to_string());
    }
    if scanner.get_str("schema") != Some(SCANNER_SCHEMA) {
        return Err(format!(
            "scanner report schema {} != {}",
            pv_py_repr(scanner.get("schema")),
            crate::tools::gov_util::py_repr(SCANNER_SCHEMA)
        ));
    }
    if scanner.get_str("coverage_sha256") != Some(coverage_sha.as_str()) {
        return Err("scanner report coverage_sha256 disagrees with committed coverage.csv (regenerate answer-self-containment.json)".to_string());
    }
    if scanner.get_str("allowlist_sha256") != Some(allowlist_sha.as_str()) {
        return Err("scanner report allowlist_sha256 disagrees with committed allowlist (regenerate answer-self-containment.json)".to_string());
    }
    let scanner_rows = match scanner.get("rows").and_then(PValue::as_arr) {
        Some(rows) => rows,
        None => return Err("scanner report rows is not a list".to_string()),
    };
    let mut rows_by_task: BTreeMap<String, PValue> = BTreeMap::new();
    for raw in scanner_rows {
        if !matches!(raw, PValue::Obj(_)) {
            return Err("scanner row is not an object".to_string());
        }
        let task = match raw.get("task").and_then(PValue::as_str) {
            Some(task) if !task.is_empty() => task.to_string(),
            _ => return Err("scanner row has no task".to_string()),
        };
        if rows_by_task.contains_key(&task) {
            return Err(format!("duplicate scanner row for task {task}"));
        }
        rows_by_task.insert(task, raw.clone());
    }
    let scanner_tasks: BTreeSet<String> = rows_by_task.keys().cloned().collect();
    let missing: Vec<String> = accepted_set.difference(&scanner_tasks).cloned().collect();
    let extra: Vec<String> = scanner_tasks.difference(&accepted_set).cloned().collect();
    if !missing.is_empty() {
        return Err(format!(
            "accepted rows missing from scanner report: {}",
            missing
                .iter()
                .take(10)
                .cloned()
                .collect::<Vec<_>>()
                .join(", ")
        ));
    }
    if !extra.is_empty() {
        return Err(format!(
            "scanner report has non-accepted rows: {}",
            extra
                .iter()
                .take(10)
                .cloned()
                .collect::<Vec<_>>()
                .join(", ")
        ));
    }
    let mut status_rows: Vec<PValue> = Vec::new();
    let mut name_rows: BTreeMap<String, i64> = BTreeMap::new();
    let mut name_occ: BTreeMap<String, i64> = BTreeMap::new();
    let mut total_occurrences = 0i64;
    let mut self_count = 0i64;
    let mut pending_count = 0i64;
    let mut sorted_accepted: Vec<String> = accepted_tasks.clone();
    sorted_accepted.sort();
    for task in &sorted_accepted {
        let raw = &rows_by_task[task];
        let status = match raw.get("status") {
            Some(PValue::Str(s)) if s == "self_contained" || s == "unbound" => s.clone(),
            other => {
                return Err(format!(
                    "{task}: unclassified scanner status {}",
                    pv_py_repr(other)
                ))
            }
        };
        let (names, occurrences) = unbound_names(raw, task)?;
        let (classification, eligible) = classify_row(&status, &names)?;
        if eligible {
            self_count += 1;
        } else {
            pending_count += 1;
        }
        for (name, occ) in &occurrences {
            *name_rows.entry(name.clone()).or_insert(0) += 1;
            *name_occ.entry(name.clone()).or_insert(0) += *occ;
            total_occurrences += *occ;
        }
        let answer_sha_value = raw.get("answer_sha256");
        if !is_hex64_value(answer_sha_value) {
            return Err(format!("{task}: missing or malformed answer_sha256"));
        }
        status_rows.push(PValue::obj(vec![
            ("task", PValue::str(task.clone())),
            ("status", PValue::str(status)),
            ("classification", PValue::str(classification)),
            ("strict_admission_eligible", PValue::Bool(eligible)),
            ("pending_repair", PValue::Bool(!eligible)),
            (
                "unbound_identifiers",
                PValue::Arr(names.iter().map(|n| PValue::str(n.clone())).collect()),
            ),
            ("unbound_count", PValue::int(names.len() as i64)),
            (
                "answer_sha256",
                answer_sha_value.cloned().unwrap_or(PValue::Null),
            ),
            (
                "answer_path",
                raw.get("answer_path").cloned().unwrap_or(PValue::Null),
            ),
            (
                "query_path",
                raw.get("query_path").cloned().unwrap_or(PValue::Null),
            ),
        ]));
    }
    if self_count != EXPECTED_SELF_CONTAINED {
        return Err(format!(
            "self_contained_accepted = {self_count}, expected {EXPECTED_SELF_CONTAINED}"
        ));
    }
    if pending_count != EXPECTED_PENDING_REPAIR {
        return Err(format!(
            "pending_repair_unbound = {pending_count}, expected {EXPECTED_PENDING_REPAIR}"
        ));
    }
    let scanner_summary = match scanner.get("summary") {
        Some(v) if matches!(v, PValue::Obj(_)) => v,
        _ => return Err("scanner report summary is not an object".to_string()),
    };
    let expected_summary: [(&str, i64); 6] = [
        ("accepted_rows", accepted_tasks.len() as i64),
        ("scanned_rows", status_rows.len() as i64),
        ("self_contained_rows", self_count),
        ("unbound_rows", pending_count),
        ("distinct_unbound_identifiers", name_rows.len() as i64),
        ("unbound_identifier_occurrences", total_occurrences),
    ];
    for (key, expected) in expected_summary {
        let actual = scanner_summary.get(key);
        let matches = actual.and_then(PValue::as_i64) == Some(expected);
        if !matches {
            return Err(format!(
                "scanner summary {key}={}, derived {expected}",
                pv_py_repr(actual)
            ));
        }
    }
    let expected_names = PValue::Obj(
        name_rows
            .iter()
            .map(|(name, rows)| {
                (
                    name.clone(),
                    PValue::obj(vec![
                        ("rows", PValue::int(*rows)),
                        (
                            "occurrences",
                            PValue::int(name_occ.get(name).copied().unwrap_or(0)),
                        ),
                    ]),
                )
            })
            .collect(),
    );
    if scanner_summary.get("unbound_names") != Some(&expected_names) {
        return Err("scanner summary unbound_names disagrees with derived rows".to_string());
    }
    let pending_tasks: Vec<PValue> = status_rows
        .iter()
        .filter(|row| row.get_bool("strict_admission_eligible") != Some(true))
        .map(|row| PValue::str(row.get_str("task").unwrap_or("").to_string()))
        .collect();
    let strict_headline =
        format!("{self_count} self-contained accepted + {pending_count} pending repair");
    let summary = PValue::obj(vec![
        (
            "official_accepted_rows",
            PValue::int(accepted_tasks.len() as i64),
        ),
        ("self_contained_accepted", PValue::int(self_count)),
        ("pending_repair_unbound", PValue::int(pending_count)),
        ("strict_admission_eligible_rows", PValue::int(self_count)),
        (
            "strict_admission_ineligible_rows",
            PValue::int(pending_count),
        ),
        (
            "distinct_unbound_identifiers",
            PValue::int(name_rows.len() as i64),
        ),
        (
            "unbound_identifier_occurrences",
            PValue::int(total_occurrences),
        ),
        ("unbound_names", expected_names),
        ("pending_repair_tasks", PValue::Arr(pending_tasks)),
        (
            "official_coverage",
            PValue::obj(vec![
                (
                    "official_accepted_rows",
                    PValue::int(accepted_tasks.len() as i64),
                ),
                ("total_rows", PValue::int(total_rows)),
                (
                    "headline",
                    PValue::str(format!("{}/{}", accepted_tasks.len(), total_rows)),
                ),
            ]),
        ),
        ("strict_headline", PValue::str(strict_headline)),
    ]);
    Ok(PValue::obj(vec![
        ("schema", PValue::str(STATUS_SCHEMA)),
        ("dimension", PValue::str("strict_self_containment_admission")),
        ("separate_from_official_coverage", PValue::Bool(true)),
        ("coverage_mutated", PValue::Bool(false)),
        (
            "note",
            PValue::str(format!(
                "Separate strict admission dimension. The official coverage ledger remains {}/{} and no coverage cell is modified by this report.",
                accepted_tasks.len(),
                total_rows
            )),
        ),
        ("coverage_path", PValue::str(COVERAGE_REL)),
        ("coverage_sha256", PValue::str(coverage_sha)),
        ("scanner_report_path", PValue::str(SCANNER_REPORT_REL)),
        ("scanner_report_sha256", PValue::str(scanner_sha)),
        ("allowlist_path", PValue::str(ALLOWLIST_REL)),
        ("allowlist_sha256", PValue::str(allowlist_sha)),
        (
            "expected_classes",
            PValue::obj(vec![
                (
                    CLASS_SELF_CONTAINED,
                    PValue::int(EXPECTED_SELF_CONTAINED),
                ),
                (
                    CLASS_PENDING_REPAIR,
                    PValue::int(EXPECTED_PENDING_REPAIR),
                ),
                (
                    "official_accepted_rows",
                    PValue::int(EXPECTED_ACCEPTED_ROWS),
                ),
            ]),
        ),
        ("summary", summary),
        ("rows", PValue::Arr(status_rows)),
    ]))
}

pub fn render_json(report: &PValue) -> String {
    format!("{}\n", report.dumps_pretty(1, true, true))
}

pub fn render_markdown(report: &PValue) -> String {
    let s = report.get("summary").cloned().unwrap_or(PValue::Null);
    let official = s
        .get("official_coverage")
        .and_then(|o| o.get_str("headline"))
        .unwrap_or("");
    let mut lines: Vec<String> = vec![
        "# Strict self-containment admission status (T11.119.4)".into(),
        String::new(),
        "Generated by `tools/self_containment_status.py` from the committed".into(),
        "`research/axis-a/coverage.csv` (`status = official_accepted` rows) and the".into(),
        "committed `research/axis-a/answer-self-containment.json` scanner report.".into(),
        "This is a separate strict admission dimension from official coverage: the".into(),
        format!("official ledger remains **{official}** and no"),
        "coverage cell is modified.".into(),
        String::new(),
        format!("- schema: `{}`", report.get_str("schema").unwrap_or("")),
        format!(
            "- coverage: `{}` (`{}`)",
            report.get_str("coverage_path").unwrap_or(""),
            report.get_str("coverage_sha256").unwrap_or("")
        ),
        format!(
            "- scanner report: `{}` (`{}`)",
            report.get_str("scanner_report_path").unwrap_or(""),
            report.get_str("scanner_report_sha256").unwrap_or("")
        ),
        format!(
            "- allowlist: `{}` (`{}`)",
            report.get_str("allowlist_path").unwrap_or(""),
            report.get_str("allowlist_sha256").unwrap_or("")
        ),
        format!(
            "- official accepted rows: **{}**",
            s.get_i64("official_accepted_rows").unwrap_or(0)
        ),
        format!(
            "- self-contained accepted: **{}**",
            s.get_i64("self_contained_accepted").unwrap_or(0)
        ),
        format!(
            "- pending repair (unbound): **{}**",
            s.get_i64("pending_repair_unbound").unwrap_or(0)
        ),
        format!(
            "- strict admission eligible: **{}**",
            s.get_i64("strict_admission_eligible_rows").unwrap_or(0)
        ),
        format!(
            "- strict admission ineligible (pending repair): **{}**",
            s.get_i64("strict_admission_ineligible_rows").unwrap_or(0)
        ),
        format!(
            "- distinct unbound identifiers: **{}**",
            s.get_i64("distinct_unbound_identifiers").unwrap_or(0)
        ),
        format!(
            "- unbound identifier occurrences: **{}**",
            s.get_i64("unbound_identifier_occurrences").unwrap_or(0)
        ),
        format!(
            "- strict headline: **{}**",
            s.get_str("strict_headline").unwrap_or("")
        ),
        String::new(),
        "## Unbound identifiers (pending repair)".into(),
        String::new(),
        "| identifier | rows | occurrences |".into(),
        "|---|---:|---:|".into(),
    ];
    if let Some(names) = s.get("unbound_names").and_then(PValue::as_obj) {
        let mut items: Vec<(&String, &PValue)> = names.iter().map(|(k, v)| (k, v)).collect();
        items.sort_by(|a, b| a.0.cmp(b.0));
        for (name, info) in items {
            lines.push(format!(
                "| `{name}` | {} | {} |",
                info.get_i64("rows").unwrap_or(0),
                info.get_i64("occurrences").unwrap_or(0)
            ));
        }
    }
    lines.extend([
        String::new(),
        "## Per-row strict status".into(),
        String::new(),
        "| task | status | classification | strict_admission_eligible | pending_repair | unbound identifiers | answer sha256 |".into(),
        "|---|---|---|---|---|---|---|".into(),
    ]);
    if let Some(rows) = report.get("rows").and_then(PValue::as_arr) {
        for row in rows {
            let names = row
                .get("unbound_identifiers")
                .and_then(PValue::as_arr)
                .map(|items| {
                    items
                        .iter()
                        .filter_map(|v| v.as_str())
                        .map(|u| format!("`{u}`"))
                        .collect::<Vec<_>>()
                        .join(", ")
                })
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| "—".to_string());
            let eligible = if row.get_bool("strict_admission_eligible") == Some(true) {
                "true"
            } else {
                "false"
            };
            let pending = if row.get_bool("pending_repair") == Some(true) {
                "true"
            } else {
                "false"
            };
            lines.push(format!(
                "| `{}` | {} | {} | {eligible} | {pending} | {names} | `{}` |",
                row.get_str("task").unwrap_or(""),
                row.get_str("status").unwrap_or(""),
                row.get_str("classification").unwrap_or(""),
                row.get_str("answer_sha256").unwrap_or("")
            ));
        }
    }
    lines.extend([
        String::new(),
        "## Gate and limits".into(),
        String::new(),
        "- Gate: `require_self_contained(row, ...)` refuses pending-repair rows for".into(),
        "  strict admission or authoritative evidence. It re-checks status,".into(),
        "  classification, eligibility, pending flag and unbound identifiers.".into(),
        "- Existing admitted rows are not exempt from the gate.".into(),
        "- An unbound row cannot be marked `strict_admission_eligible = true`:".into(),
        "  eligibility is derived only from a clean `self_contained` status with".into(),
        "  zero unbound identifiers.".into(),
        "- Rows classified `pending_repair_unbound` remain `official_accepted` in".into(),
        "  the official ledger pending repair/removal review; no coverage cell is".into(),
        "  edited here.".into(),
        "- Derived from committed scanner/coverage inputs only; no proof file, no".into(),
        "  `.bench` file and no network access is used.".into(),
        String::new(),
    ]);
    lines.join("\n")
}

pub fn run_cli(argv: &[String]) -> i32 {
    let default_root = root_abs();
    let mut root = default_root.clone();
    let mut write = false;
    let mut check = false;
    let mut json_rel = STATUS_REPORT_REL.to_string();
    let mut md_rel = STATUS_MD_REL.to_string();
    let mut i = 0usize;
    while i < argv.len() {
        match argv[i].as_str() {
            "--root" => {
                i += 1;
                if i >= argv.len() {
                    eprintln!("self_containment_status: error: --root requires a value");
                    return 2;
                }
                root = crate::tools::gov_util::realpath_py(Path::new(&argv[i]));
            }
            "--write" => write = true,
            "--check" => check = true,
            "--json" => {
                i += 1;
                if i >= argv.len() {
                    return 2;
                }
                json_rel = argv[i].clone();
            }
            "--md" => {
                i += 1;
                if i >= argv.len() {
                    return 2;
                }
                md_rel = argv[i].clone();
            }
            "-h" | "--help" => {
                println!("usage: self_containment_status [-h] [--root ROOT] [--write] [--check] [--json JSON] [--md MD]");
                return 0;
            }
            other => {
                eprintln!("self_containment_status: error: unrecognized arguments: {other}");
                return 2;
            }
        }
        i += 1;
    }
    let report = match derive_status(&root) {
        Ok(report) => report,
        Err(error) => {
            eprintln!("self_containment_status: REFUSED: {error}");
            return 2;
        }
    };
    let json_text = render_json(&report);
    let md_text = render_markdown(&report);
    let json_path = root.join(&json_rel);
    let md_path = root.join(&md_rel);
    let s = report.get("summary").cloned().unwrap_or(PValue::Null);
    let headline = s.get_str("strict_headline").unwrap_or("");
    if write {
        if let Err(error) = write_text(&json_path, &json_text) {
            eprintln!("self_containment_status: {error}");
            return 2;
        }
        if let Err(error) = write_text(&md_path, &md_text) {
            eprintln!("self_containment_status: {error}");
            return 2;
        }
        println!(
            "self_containment_status: wrote {} ({} bytes), {} ({} bytes); official_accepted={} self_contained_accepted={} pending_repair_unbound={} strict_headline='{headline}'",
            json_rel,
            json_text.len(),
            md_rel,
            md_text.len(),
            s.get_i64("official_accepted_rows").unwrap_or(0),
            s.get_i64("self_contained_accepted").unwrap_or(0),
            s.get_i64("pending_repair_unbound").unwrap_or(0),
        );
        return 0;
    }
    if check {
        let mut drift: Vec<String> = Vec::new();
        if !json_path.is_file() || fs::read_to_string(&json_path).unwrap_or_default() != json_text {
            drift.push(json_rel.clone());
        }
        if !md_path.is_file() || fs::read_to_string(&md_path).unwrap_or_default() != md_text {
            drift.push(md_rel.clone());
        }
        if !drift.is_empty() {
            eprintln!("self_containment_status: DRIFT: {}", drift.join(", "));
            return 1;
        }
        println!(
            "self_containment_status: OK official_accepted={} self_contained_accepted={} pending_repair_unbound={} strict_headline='{headline}'",
            s.get_i64("official_accepted_rows").unwrap_or(0),
            s.get_i64("self_contained_accepted").unwrap_or(0),
            s.get_i64("pending_repair_unbound").unwrap_or(0),
        );
        return 0;
    }
    println!(
        "self_containment_status: official_accepted={} self_contained_accepted={} pending_repair_unbound={} distinct_unbound_identifiers={} unbound_identifier_occurrences={} strict_headline='{headline}'",
        s.get_i64("official_accepted_rows").unwrap_or(0),
        s.get_i64("self_contained_accepted").unwrap_or(0),
        s.get_i64("pending_repair_unbound").unwrap_or(0),
        s.get_i64("distinct_unbound_identifiers").unwrap_or(0),
        s.get_i64("unbound_identifier_occurrences").unwrap_or(0),
    );
    0
}

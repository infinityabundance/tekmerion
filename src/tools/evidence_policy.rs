//! Policy differences, promotion evidence and dimension preservation
//! (`--check-dimensions`) ported from `tools/evidence_dimensions.py`.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use crate::tools::evidence_bound;
use crate::tools::evidence_construction;
use crate::tools::evidence_metrics as metrics;
use crate::tools::evidence_util as eu;
use crate::tools::json::{self, Json};

pub const DIMENSION_EVIDENCE_KIND: &[(&str, &str)] = &[
    ("currently_admissible", "observation-record"),
    ("currently_reproducible", "emission-record"),
    ("independently_constructed", "construction-record"),
];
pub const DEFAULT_EVIDENCE_KIND: &str = "receipt";

pub fn dimension_evidence_kind(dimension: &str) -> &'static str {
    DIMENSION_EVIDENCE_KIND
        .iter()
        .find(|(name, _)| *name == dimension)
        .map(|(_, kind)| *kind)
        .unwrap_or(DEFAULT_EVIDENCE_KIND)
}

pub fn negative_preservation_violation(committed: &str, regenerated: &str) -> bool {
    let committed = committed.trim();
    let regenerated = regenerated.trim();
    (committed == "no" && (regenerated == "unknown" || regenerated == "yes"))
        || (committed == "yes" && regenerated == "no")
}

pub fn policy_differences_for_row(
    values: &BTreeMap<String, String>,
    reasons: &BTreeMap<String, String>,
    authoritative_row: Option<&BTreeMap<String, String>>,
    evidence_by_dimension: &BTreeMap<String, Json>,
) -> Vec<Json> {
    let Some(authoritative_row) = authoritative_row else {
        return Vec::new();
    };
    let mut differences = Vec::new();
    for name in metrics::DIMENSIONS {
        let committed = authoritative_row.get(*name).map(|s| s.trim()).unwrap_or("");
        let regenerated = values.get(*name).map(String::as_str).unwrap_or("");
        if committed.is_empty() || committed == regenerated {
            continue;
        }
        let policy = metrics::dimension_policy(name);
        let authoritative_reason = authoritative_row
            .get(&format!("{name}_reason"))
            .map(|s| s.trim())
            .unwrap_or("");
        let mut entry = Json::object([
            ("dimension", Json::Str((*name).to_string())),
            ("committed", Json::Str(committed.to_string())),
            ("regenerated", Json::Str(regenerated.to_string())),
            ("policy", Json::Str(policy.to_string())),
            (
                "authoritative_reason",
                Json::Str(authoritative_reason.to_string()),
            ),
            (
                "generated_reason",
                Json::Str(reasons.get(*name).cloned().unwrap_or_default()),
            ),
            ("note", Json::Str(metrics::policy_note(policy).to_string())),
            (
                "regression",
                Json::Bool(negative_preservation_violation(committed, regenerated)),
            ),
        ]);
        if let Some(evidence) = evidence_by_dimension.get(*name) {
            if eu::py_truthy(Some(evidence)) {
                eu::json_obj_mut_set(&mut entry, "evidence", evidence.clone());
            }
        }
        differences.push(entry);
    }
    differences
}

pub fn recorded_policy_dimensions(
    row: &BTreeMap<String, String>,
) -> (BTreeMap<String, Json>, Vec<String>) {
    let blob = row
        .get("policy_differences")
        .map(|s| s.trim())
        .unwrap_or("");
    if blob.is_empty() {
        return (BTreeMap::new(), Vec::new());
    }
    let entries = match json::parse_exact(blob.as_bytes()) {
        Ok(value) => value,
        Err(_) => {
            return (
                BTreeMap::new(),
                vec!["malformed-policy-differences".to_string()],
            );
        }
    };
    let Json::Arr(entries) = entries else {
        return (
            BTreeMap::new(),
            vec!["policy-differences-not-a-list".to_string()],
        );
    };
    let mut by_dimension = BTreeMap::new();
    let mut problems = Vec::new();
    for entry in entries {
        if !matches!(entry, Json::Obj(_)) {
            problems.push("policy-difference-not-an-object".to_string());
            continue;
        }
        let name = entry
            .get("dimension")
            .map(eu::json_or_empty_str)
            .unwrap_or_default()
            .trim()
            .to_string();
        if !metrics::DIMENSIONS.contains(&name.as_str()) {
            problems.push(format!(
                "unknown-dimension:{}",
                if name.is_empty() { "-" } else { &name }
            ));
            continue;
        }
        by_dimension.insert(name, entry.clone());
    }
    (by_dimension, problems)
}

fn evidence_path(ctx: &eu::EvidenceContext, path: Option<&Json>) -> Option<PathBuf> {
    let raw = path.and_then(Json::as_str)?;
    if raw.is_empty() {
        return None;
    }
    let resolved = eu::resolve_root_path(&ctx.root, raw)?;
    if resolved.is_dir() {
        let candidate = resolved.join("observation.json");
        return if candidate.is_file() {
            Some(candidate)
        } else {
            None
        };
    }
    if resolved.is_file() {
        Some(resolved)
    } else {
        None
    }
}

fn evidence_digest(
    ctx: &eu::EvidenceContext,
    path: &Path,
    claimed: Option<&Json>,
    require: bool,
) -> (bool, String) {
    let claimed = claimed
        .map(eu::json_or_empty_str)
        .unwrap_or_default()
        .trim()
        .to_ascii_lowercase();
    if claimed.is_empty() {
        if require {
            return (false, "sha256-missing".to_string());
        }
        return (true, String::new());
    }
    if !eu::is_hex64(Some(&claimed)) {
        return (false, "sha256-malformed".to_string());
    }
    let actual = match eu::file_sha256(path) {
        Ok(value) => value,
        Err(error) => return (false, format!("unreadable:{error}")),
    };
    if actual != claimed {
        return (
            false,
            format!("sha256-mismatch:claimed={claimed}:actual={actual}"),
        );
    }
    (true, String::new())
}

fn validate_observation_evidence(
    ctx: &eu::EvidenceContext,
    evidence: &Json,
    subject: &str,
) -> (bool, String) {
    let Some(path) = evidence_path(ctx, evidence.get("path")) else {
        return (false, "observation-record-unavailable".to_string());
    };
    let (ok, why) = evidence_digest(ctx, &path, evidence.get("sha256"), true);
    if !ok {
        return (false, why);
    }
    let record = match fs::read(&path)
        .ok()
        .and_then(|bytes| json::parse_exact(&bytes).ok())
    {
        Some(record) => record,
        None => {
            return (
                false,
                "observation-record-unreadable:invalid json".to_string(),
            )
        }
    };
    let result = evidence_bound::recompute_bound_observation(ctx, &record, true, None);
    if !result.problems.is_empty() {
        return (
            false,
            format!("observation-record-not-admitted:{}", result.problems[0]),
        );
    }
    let task = record
        .get("task")
        .map(eu::json_or_empty_str)
        .unwrap_or_default()
        .trim()
        .to_string();
    if !subject.is_empty() && task != subject {
        return (
            false,
            format!("observation-subject({task})-disagrees-with({subject})"),
        );
    }
    (true, String::new())
}

fn validate_emission_evidence(
    ctx: &eu::EvidenceContext,
    evidence: &Json,
    subject: &str,
) -> (bool, String) {
    let Some(path) = evidence_path(ctx, evidence.get("path")) else {
        return (false, "emission-record-unavailable".to_string());
    };
    if eu::py_truthy(evidence.get("sha256")) {
        let (ok, why) = evidence_digest(ctx, &path, evidence.get("sha256"), false);
        if !ok {
            return (false, why);
        }
    }
    let path_text = path.to_string_lossy().to_string();
    let row_opt: Option<Json> = if path_text.to_ascii_lowercase().ends_with(".json") {
        let document = match fs::read(&path)
            .ok()
            .and_then(|bytes| json::parse_exact(&bytes).ok())
        {
            Some(doc) => doc,
            None => return (false, "emission-record-unreadable:invalid json".to_string()),
        };
        let rows_value = if matches!(document, Json::Obj(_)) {
            document.get("rows").cloned()
        } else {
            Some(document.clone())
        };
        let rows_value = rows_value.unwrap_or(Json::Null);
        match rows_value {
            Json::Arr(rows) => rows.into_iter().find(|r| {
                matches!(r, Json::Obj(_))
                    && r.get("task").map(eu::json_or_empty_str).unwrap_or_default() == subject
            }),
            Json::Obj(map) => map.get(subject).cloned(),
            _ => {
                if matches!(document, Json::Obj(_)) && document.get("task").is_none() {
                    Some(document)
                } else {
                    None
                }
            }
        }
    } else {
        match eu::csv_rows(&path) {
            Ok(rows) => rows
                .into_iter()
                .find(|r| r.get("task").map(|s| s.trim()) == Some(subject))
                .map(|r| Json::Obj(r.into_iter().map(|(k, v)| (k, Json::Str(v))).collect())),
            Err(_) => return (false, "emission-record-unreadable:invalid csv".to_string()),
        }
    };
    let Some(row) = row_opt else {
        return (false, "no-emission-record-for-subject".to_string());
    };
    let matches = row
        .get("matches")
        .map(eu::json_or_empty_str)
        .unwrap_or_default()
        .trim()
        .to_ascii_lowercase();
    if matches != "yes" {
        return (false, "emission-not-matching".to_string());
    }
    let emitted = row
        .get("emitted_sha256")
        .map(eu::json_or_empty_str)
        .unwrap_or_default()
        .trim()
        .to_ascii_lowercase();
    let audited = row
        .get("audit_sha256")
        .map(eu::json_or_empty_str)
        .unwrap_or_default()
        .trim()
        .to_ascii_lowercase();
    if !eu::is_hex64(Some(&emitted)) || !eu::is_hex64(Some(&audited)) {
        return (false, "emission-digests-malformed".to_string());
    }
    if emitted != audited {
        return (false, "emission-does-not-bind-the-answer".to_string());
    }
    (true, String::new())
}

fn validate_construction_evidence(
    ctx: &eu::EvidenceContext,
    evidence: &Json,
    subject: &str,
) -> (bool, String) {
    let Some(path) = evidence_path(ctx, evidence.get("path")) else {
        return (false, "construction-record-unavailable".to_string());
    };
    if eu::py_truthy(evidence.get("sha256")) {
        let (ok, why) = evidence_digest(ctx, &path, evidence.get("sha256"), false);
        if !ok {
            return (false, why);
        }
    }
    let record = match fs::read(&path)
        .ok()
        .and_then(|bytes| json::parse_exact(&bytes).ok())
    {
        Some(record) => record,
        None => {
            return (
                false,
                "construction-record-unreadable:invalid json".to_string(),
            )
        }
    };
    let problems = evidence_construction::validate_construction_record(ctx, &record, &path);
    if !problems.is_empty() {
        return (
            false,
            format!("construction-record-invalid:{}", problems[0]),
        );
    }
    let task = record
        .get("task")
        .map(eu::json_or_empty_str)
        .unwrap_or_default()
        .trim()
        .to_string();
    if !subject.is_empty() && task != subject {
        return (
            false,
            format!("construction-subject({task})-disagrees-with({subject})"),
        );
    }
    (true, String::new())
}

fn validate_receipt_evidence(
    ctx: &eu::EvidenceContext,
    evidence: &Json,
    _subject: &str,
) -> (bool, String) {
    let Some(path) = evidence_path(ctx, evidence.get("path")) else {
        return (false, "receipt-unavailable".to_string());
    };
    evidence_digest(ctx, &path, evidence.get("sha256"), true)
}

pub fn validate_promotion_evidence(
    ctx: &eu::EvidenceContext,
    dimension: &str,
    entry: &Json,
    subject: &str,
) -> (bool, String) {
    let kind = dimension_evidence_kind(dimension);
    let Some(evidence) = entry.get("evidence").filter(|v| matches!(v, Json::Obj(_))) else {
        return (false, "uncited-evidence".to_string());
    };
    let declared = evidence
        .get("kind")
        .map(eu::json_or_empty_str)
        .unwrap_or_default()
        .trim()
        .to_string();
    if declared != kind {
        return (
            false,
            format!(
                "evidence-kind({})-is-not({kind})",
                if declared.is_empty() { "-" } else { &declared }
            ),
        );
    }
    match kind {
        "observation-record" => validate_observation_evidence(ctx, evidence, subject),
        "emission-record" => validate_emission_evidence(ctx, evidence, subject),
        "construction-record" => validate_construction_evidence(ctx, evidence, subject),
        "receipt" => validate_receipt_evidence(ctx, evidence, subject),
        _ => (false, format!("unknown-evidence-kind:{kind}")),
    }
}

pub fn validate_policy_transition(
    ctx: &eu::EvidenceContext,
    subject: &str,
    dimension: &str,
    committed: &str,
    regenerated: &str,
    entry: &Json,
) -> (bool, String) {
    let policy = entry
        .get("policy")
        .map(eu::json_or_empty_str)
        .unwrap_or_default()
        .trim()
        .to_string();
    if policy.is_empty() {
        return (false, "policy-missing".to_string());
    }
    if !metrics::policy_registry().contains(&policy) {
        return (false, format!("unknown-policy:{policy}"));
    }
    let expected = metrics::dimension_policy(dimension);
    if !expected.is_empty() && policy != expected {
        return (
            false,
            format!("policy({policy})-is-not-the-{dimension}-policy({expected})"),
        );
    }
    let reason = {
        let note = entry
            .get("note")
            .map(eu::json_or_empty_str)
            .unwrap_or_default();
        let generated = entry
            .get("generated_reason")
            .map(eu::json_or_empty_str)
            .unwrap_or_default();
        let value = if !note.is_empty() { note } else { generated };
        value.trim().to_string()
    };
    if reason.is_empty() {
        return (false, "reason-missing".to_string());
    }
    if regenerated == "yes" && committed != "yes" {
        let (ok, why) = validate_promotion_evidence(ctx, dimension, entry, subject);
        if !ok {
            return (false, format!("uncited-promotion:{why}"));
        }
    }
    (true, String::new())
}

pub fn check_dimension_preservation(
    ctx: &eu::EvidenceContext,
    authoritative_path: &str,
    regenerated_path: &str,
) -> i32 {
    let authoritative = eu::load_csv_map(Path::new(authoritative_path), "task");
    let regenerated = eu::load_csv_map(Path::new(regenerated_path), "task");
    if authoritative.is_empty() {
        println!("refusing: authoritative dimension table not found: {authoritative_path}");
        return 2;
    }
    if regenerated.is_empty() {
        println!("refusing: regenerated dimension table not found: {regenerated_path}");
        return 2;
    }
    let mut problems = Vec::new();
    let mut checked = 0i64;
    let mut recorded_count = 0i64;
    let mut allowed_transitions = 0i64;
    for (task, committed_row) in &authoritative {
        let Some(regenerated_row) = regenerated.get(task) else {
            problems.push(format!("{task}:missing-regenerated-row"));
            continue;
        };
        let (recorded, recorded_problems) = recorded_policy_dimensions(regenerated_row);
        for problem in recorded_problems {
            problems.push(format!("{task}:{problem}"));
        }
        for name in metrics::DIMENSIONS {
            let committed = committed_row.get(*name).map(|s| s.trim()).unwrap_or("");
            if committed.is_empty() {
                continue;
            }
            let value = regenerated_row.get(*name).map(|s| s.trim()).unwrap_or("");
            checked += 1;
            if committed == value {
                continue;
            }
            if let Some(entry) = recorded.get(*name) {
                let (ok, why) =
                    validate_policy_transition(ctx, task, name, committed, value, entry);
                if !ok {
                    problems.push(format!("{task}:{name}:{committed}->{value}:{why}"));
                    continue;
                }
                recorded_count += 1;
                println!(
                    "policy-difference {task} {name} {committed}->{value} policy={} regression={}",
                    entry
                        .get("policy")
                        .map(eu::py_str)
                        .unwrap_or_else(|| "None".into()),
                    eu::py_truthy(entry.get("regression"))
                );
                continue;
            }
            if negative_preservation_violation(committed, value) {
                problems.push(format!(
                    "{task}:{name}:{committed}->{value}:no-policy-difference"
                ));
            } else {
                allowed_transitions += 1;
            }
        }
    }
    println!("rows {}", authoritative.len());
    println!("dimensions_checked {checked}");
    println!("policy_differences_recorded {recorded_count}");
    println!("allowed_transitions {allowed_transitions}");
    if !problems.is_empty() {
        for problem in &problems {
            println!("  refuse {problem}");
        }
        println!("policy_regressions {}", problems.len());
        return 1;
    }
    println!("policy_regressions 0");
    0
}

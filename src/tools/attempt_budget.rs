//! Native port of `tools/attempt_budget.py` (T11.131.7c).
//!
//! Per-target kernel attempt budget protocol/preregistration/ledger validation
//! and deterministic attempt table generation/rendering. **Not on the verdict
//! path.**

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

use crate::tools::attempt_ledger as al;
use crate::tools::py_json::{self, ParseOptions, J};
use crate::tools::subprocess::SubprocessOutput;

pub const PROTOCOL_SCHEMA: &str = "tekmerion.kernel-attempt-budget-protocol/v1";
pub const PROTOCOL_ID: &str = "kernel-attempt-budget-v1";
pub const TABLE_SCHEMA: &str = "tekmerion.kernel-attempt-budget-table/v1";
pub const PROTOCOL_PATH: &str = "research/sealed/attempt-budget-protocol.json";
pub const TABLE_JSON: &str = "research/axis-a/kernel-attempt-budget-table.json";
pub const TABLE_MD: &str = "research/axis-a/kernel-attempt-budget-table.md";
pub const UNLIMITED_STRINGS: &[&str] = &[
    "unlimited",
    "infinite",
    "inf",
    "infinity",
    "none",
    "null",
    "*",
    "any",
];
pub const BUDGET_RECORD_INTS: &[&str] = &[
    "attempt_budget",
    "per_target_attempt_budget",
    "max_attempts",
];
pub const FORBIDDEN_TRUE_FLAGS: &[&str] = &[
    "unlimited",
    "allow_unlimited",
    "unlimited_allowed",
    "allow_budget_increase_after_results",
    "increase_after_results_allowed",
    "budget_increase_allowed",
];

fn obj(members: Vec<(&str, J)>) -> J {
    J::obj(members)
}

fn is_truthy(value: Option<&J>) -> bool {
    match value {
        None | Some(J::Null) => false,
        Some(J::Bool(flag)) => *flag,
        Some(J::Int(v)) => *v != 0,
        Some(J::UInt(v)) => *v != 0,
        Some(J::Float(v)) => *v != 0.0,
        Some(J::Str(text)) => !text.is_empty(),
        Some(J::Arr(items)) => !items.is_empty(),
        Some(J::Obj(items)) => !items.is_empty(),
        Some(J::IntKeyObj(items)) => !items.is_empty(),
        Some(J::BigInt(text)) => text != "0",
    }
}

fn is_int_j(value: &J) -> bool {
    matches!(value, J::Int(_) | J::UInt(_) | J::BigInt(_))
}

fn j_int(value: Option<&J>) -> Option<i64> {
    let value = value?;
    if !is_int_j(value) {
        return None;
    }
    match value {
        J::Int(v) => Some(*v),
        J::UInt(v) => i64::try_from(*v).ok(),
        J::BigInt(text) => text.parse::<i64>().ok(),
        _ => None,
    }
}

fn py_repr_j(value: Option<&J>) -> String {
    match value {
        None | Some(J::Null) => "None".to_string(),
        Some(v) => v.py_repr(),
    }
}

fn py_str_j(value: Option<&J>) -> String {
    match value {
        None | Some(J::Null) => "None".to_string(),
        Some(v) => v.py_str(),
    }
}

fn is_true_exact(value: Option<&J>) -> bool {
    matches!(value, Some(J::Bool(true)))
}

fn is_false_exact(value: Option<&J>) -> bool {
    matches!(value, Some(J::Bool(false)))
}

fn dedupe(items: Vec<String>) -> Vec<String> {
    let mut seen: BTreeSet<String> = BTreeSet::new();
    let mut out = Vec::new();
    for item in items {
        if seen.insert(item.clone()) {
            out.push(item);
        }
    }
    out
}

fn canonical_json(data: &J, compact: bool) -> String {
    if compact {
        data.dumps_canonical(true)
    } else {
        format!("{}\n", data.dumps_pretty(2, true, true))
    }
}

pub fn check_budget_value(value: Option<&J>, label: &str) -> J {
    let mut problems: Vec<String> = Vec::new();
    let mut ok_value: Option<J> = None;
    match value {
        None | Some(J::Null) => problems.push(format!("{label}:missing")),
        Some(J::Str(text)) => {
            let lowered = text.trim().to_lowercase();
            if UNLIMITED_STRINGS.contains(&lowered.as_str()) {
                problems.push(format!("{label}:unlimited-forbidden:{}", py_repr_j(value)));
            } else {
                problems.push(format!("{label}:not-an-integer:{}", py_repr_j(value)));
            }
        }
        Some(J::Bool(_)) => {
            problems.push(format!("{label}:boolean-not-allowed:{}", py_repr_j(value)))
        }
        Some(v) if !is_int_j(v) => {
            problems.push(format!("{label}:not-an-integer:{}", py_repr_j(value)))
        }
        Some(v) => {
            let numeric = j_int(Some(v));
            if let Some(n) = numeric {
                if n < 1 {
                    problems.push(format!("{label}:must-be-positive:{n}"));
                } else {
                    ok_value = Some(v.clone());
                }
            } else {
                // Arbitrary-size integer: negative if it starts with '-'.
                let text = match v {
                    J::BigInt(text) => text.clone(),
                    _ => String::new(),
                };
                if text.starts_with('-') {
                    problems.push(format!("{label}:must-be-positive:{text}"));
                } else {
                    ok_value = Some(v.clone());
                }
            }
        }
    }
    let ok = problems.is_empty();
    obj(vec![
        ("ok", J::Bool(ok)),
        (
            "value",
            if ok {
                ok_value.unwrap_or(J::Null)
            } else {
                J::Null
            },
        ),
        (
            "problems",
            J::Arr(problems.into_iter().map(J::Str).collect()),
        ),
    ])
}

fn parse_budget_record(record: &J, label: &str) -> (Option<i64>, Vec<String>) {
    let mut problems: Vec<String> = Vec::new();
    for flag in FORBIDDEN_TRUE_FLAGS {
        if is_true_exact(record.get(flag)) {
            problems.push(format!("{label}:{flag}-forbidden"));
        }
    }
    let mut values: Vec<(String, i64)> = Vec::new();
    for key in BUDGET_RECORD_INTS {
        if let Some(value) = record.get(key) {
            let result = check_budget_value(Some(value), &format!("{label}.{key}"));
            if result.get("ok").and_then(J::as_bool) == Some(true) {
                if let Some(v) = j_int(result.get("value")) {
                    values.push((key.to_string(), v));
                }
            } else if let Some(items) = result.get("problems").and_then(J::as_arr) {
                for item in items {
                    if let Some(text) = item.as_str() {
                        problems.push(text.to_string());
                    }
                }
            }
        }
    }
    if values.is_empty() && problems.is_empty() {
        problems.push(format!("{label}:missing-positive-integer"));
    }
    let unique: BTreeSet<i64> = values.iter().map(|(_, v)| *v).collect();
    if unique.len() > 1 {
        problems.push(format!(
            "{label}:conflicting-budgets:{}",
            values
                .iter()
                .map(|(k, v)| format!("{k}={v}"))
                .collect::<Vec<_>>()
                .join(",")
        ));
        return (None, problems);
    }
    (
        if !values.is_empty() && problems.is_empty() {
            Some(values[0].1)
        } else {
            None
        },
        problems,
    )
}

fn load_json_input_path(value: &str, label: &str) -> Result<J, Vec<String>> {
    let path = Path::new(value);
    let text = match fs::read_to_string(path) {
        Ok(text) => text,
        Err(error) => {
            return Err(vec![format!("{label}-unreadable:{value}:{error}")]);
        }
    };
    match py_json::parse(&text, ParseOptions::relaxed()) {
        Ok(doc) => Ok(doc),
        Err(error) => Err(vec![format!("{label}-unreadable:{value}:{error:?}")]),
    }
}

pub fn validate_protocol(protocol_path: &str) -> J {
    let doc = match load_json_input_path(protocol_path, "protocol") {
        Ok(doc) => doc,
        Err(problems) => {
            return obj(vec![
                ("ok", J::Bool(false)),
                (
                    "problems",
                    J::Arr(problems.into_iter().map(J::Str).collect()),
                ),
            ]);
        }
    };
    if doc.as_obj().is_none() {
        return obj(vec![
            ("ok", J::Bool(false)),
            ("problems", J::arr(vec![J::str("protocol-not-an-object")])),
        ]);
    }
    let mut problems: Vec<String> = Vec::new();
    if doc.get("schema").and_then(J::as_str) != Some(PROTOCOL_SCHEMA) {
        problems.push(format!("protocol-schema:{}", py_repr_j(doc.get("schema"))));
    }
    let protocol_id_text = {
        let value = doc.get("protocol_id");
        if is_truthy(value) {
            value.unwrap().py_str()
        } else {
            String::new()
        }
    };
    if protocol_id_text.trim().is_empty() {
        problems.push("protocol-id-missing".to_string());
    }
    if !is_false_exact(doc.get("retroactive")) {
        problems.push("protocol-retroactive-must-be-false".to_string());
    }
    let budget = doc.get("budget");
    if budget.map(|b| b.as_obj().is_none()).unwrap_or(true) {
        problems.push("protocol-budget-missing-or-not-an-object".to_string());
    } else {
        let budget = budget.unwrap();
        let default_result = check_budget_value(budget.get("default"), "budget.default");
        if default_result.get("ok").and_then(J::as_bool) != Some(true) {
            if let Some(items) = default_result.get("problems").and_then(J::as_arr) {
                for item in items {
                    if let Some(text) = item.as_str() {
                        problems.push(text.to_string());
                    }
                }
            }
        }
        for key in [
            "per_target",
            "required_before_runs",
            "positive_integer_only",
            "retry_counts_toward_budget",
            "exhaustion_stops_run",
        ] {
            if !is_true_exact(budget.get(key)) {
                problems.push(format!(
                    "budget.{key}:must-be-true:{}",
                    py_repr_j(budget.get(key))
                ));
            }
        }
        for key in [
            "unlimited_allowed",
            "zero_or_negative_allowed",
            "increase_after_results_allowed",
            "ad_hoc_budget_increase_allowed",
        ] {
            if !is_false_exact(budget.get(key)) {
                problems.push(format!(
                    "budget.{key}:must-be-false:{}",
                    py_repr_j(budget.get(key))
                ));
            }
        }
        let counts = budget.get("counts");
        let counts_ok = counts
            .and_then(J::as_arr)
            .map(|items| {
                let set: BTreeSet<String> = items.iter().map(J::py_str).collect();
                al::SWITCH_KINDS.iter().all(|kind| set.contains(*kind))
            })
            .unwrap_or(false);
        if !counts_ok {
            problems.push(format!(
                "budget.counts-missing-switch-kinds:{}",
                py_repr_j(counts)
            ));
        }
        if budget.get("exhaustion_outcome").and_then(J::as_str) != Some("exhausted") {
            problems.push(format!(
                "budget.exhaustion-outcome:{}",
                py_repr_j(budget.get("exhaustion_outcome"))
            ));
        }
        for flag in FORBIDDEN_TRUE_FLAGS {
            if is_true_exact(budget.get(flag)) {
                problems.push(format!("budget.{flag}-forbidden"));
            }
        }
    }
    let failure = doc.get("failure_information");
    if failure.map(|f| f.as_obj().is_none()).unwrap_or(true) {
        problems.push("protocol-failure-information-missing-or-not-an-object".to_string());
    } else {
        let failure = failure.unwrap();
        if !is_true_exact(failure.get("required_for_failed_attempts")) {
            problems.push("failure_information.required_for_failed_attempts-not-true".to_string());
        }
        if !is_false_exact(failure.get("dump_unbounded_transcript")) {
            problems
                .push("failure_information.dump_unbounded_transcript-must-be-false".to_string());
        }
        if !is_true_exact(failure.get("transcript_digest_retained")) {
            problems
                .push("failure_information.transcript_digest_retained-must-be-true".to_string());
        }
        let classes = failure.get("failure_classes");
        let classes_ok = classes
            .and_then(J::as_arr)
            .map(|items| {
                let set: BTreeSet<String> = items.iter().map(J::py_str).collect();
                let expected: BTreeSet<String> =
                    al::FAILURE_CLASSES.iter().map(|s| s.to_string()).collect();
                set == expected
            })
            .unwrap_or(false);
        if !classes_ok {
            problems.push(format!(
                "failure_information.failure_classes:{}",
                py_repr_j(classes)
            ));
        }
        let fields = failure.get("fields");
        let fields_ok = fields
            .and_then(J::as_arr)
            .map(|items| {
                let set: BTreeSet<String> = items.iter().map(J::py_str).collect();
                [
                    "failure_class",
                    "message_sha256",
                    "message_bytes",
                    "message_lines",
                ]
                .iter()
                .all(|f| set.contains(*f))
            })
            .unwrap_or(false);
        if !fields_ok {
            problems.push(format!("failure_information.fields:{}", py_repr_j(fields)));
        }
        if j_int(failure.get("max_message_bytes")) != Some(al::MAX_FAILURE_MESSAGE_BYTES as i64) {
            problems.push(format!(
                "failure_information.max_message_bytes:{}:expected={}",
                py_repr_j(failure.get("max_message_bytes")),
                al::MAX_FAILURE_MESSAGE_BYTES
            ));
        }
        if j_int(failure.get("max_message_lines")) != Some(al::MAX_FAILURE_MESSAGE_LINES as i64) {
            problems.push(format!(
                "failure_information.max_message_lines:{}:expected={}",
                py_repr_j(failure.get("max_message_lines")),
                al::MAX_FAILURE_MESSAGE_LINES
            ));
        }
    }
    let reporting = doc.get("reporting");
    if reporting.map(|r| r.as_obj().is_none()).unwrap_or(true) {
        problems.push("protocol-reporting-missing-or-not-an-object".to_string());
    } else {
        let reporting = reporting.unwrap();
        for key in [
            "show_closes_alongside_attempts",
            "forbid_unlimited_trial_and_error_fitting",
        ] {
            if !is_true_exact(reporting.get(key)) {
                problems.push(format!(
                    "reporting.{key}:must-be-true:{}",
                    py_repr_j(reporting.get(key))
                ));
            }
        }
        if reporting.get("source_tool").and_then(J::as_str) != Some("tools/attempt_budget.py") {
            problems.push(format!(
                "reporting.source_tool:{}",
                py_repr_j(reporting.get("source_tool"))
            ));
        }
    }
    let default_attempt_budget = match doc.get("budget") {
        Some(budget) if budget.as_obj().is_some() => {
            budget.get("default").cloned().unwrap_or(J::Null)
        }
        _ => J::Null,
    };
    obj(vec![
        ("ok", J::Bool(problems.is_empty())),
        ("schema", doc.get("schema").cloned().unwrap_or(J::Null)),
        (
            "protocol_id",
            doc.get("protocol_id").cloned().unwrap_or(J::Null),
        ),
        ("default_attempt_budget", default_attempt_budget),
        (
            "failure_classes",
            J::Arr(al::FAILURE_CLASSES.iter().map(|s| J::str(*s)).collect()),
        ),
        (
            "max_message_bytes",
            J::Int(al::MAX_FAILURE_MESSAGE_BYTES as i64),
        ),
        (
            "max_message_lines",
            J::Int(al::MAX_FAILURE_MESSAGE_LINES as i64),
        ),
        (
            "problems",
            J::Arr(dedupe(problems).into_iter().map(J::Str).collect()),
        ),
    ])
}

fn add_int_candidate(candidates: &mut Vec<J>, problems: &mut Vec<String>, value: &J, source: &str) {
    if value.as_obj().is_some() {
        let (parsed, record_problems) = parse_budget_record(value, source);
        problems.extend(record_problems);
        if let Some(budget) = parsed {
            candidates.push(obj(vec![
                ("source", J::str(source)),
                ("budget", J::Int(budget)),
            ]));
        }
        return;
    }
    let result = check_budget_value(Some(value), source);
    if result.get("ok").and_then(J::as_bool) == Some(true) {
        if let Some(budget) = j_int(result.get("value")) {
            candidates.push(obj(vec![
                ("source", J::str(source)),
                ("budget", J::Int(budget)),
            ]));
        }
    } else if let Some(items) = result.get("problems").and_then(J::as_arr) {
        for item in items {
            if let Some(text) = item.as_str() {
                problems.push(text.to_string());
            }
        }
    }
}

pub fn extract_preregistered_budget(preregistration_path: &str, target_task: Option<&str>) -> J {
    let doc = match load_json_input_path(preregistration_path, "preregistration") {
        Ok(doc) => doc,
        Err(problems) => {
            return obj(vec![
                ("ok", J::Bool(false)),
                ("budget", J::Null),
                ("sources", J::Arr(Vec::new())),
                (
                    "problems",
                    J::Arr(problems.into_iter().map(J::Str).collect()),
                ),
            ]);
        }
    };
    if doc.as_obj().is_none() {
        return obj(vec![
            ("ok", J::Bool(false)),
            ("budget", J::Null),
            ("sources", J::Arr(Vec::new())),
            (
                "problems",
                J::arr(vec![J::str("preregistration-not-an-object")]),
            ),
        ]);
    }
    let mut problems: Vec<String> = Vec::new();
    let mut candidates: Vec<J> = Vec::new();
    let targets = doc.get("targets");
    let mut target_missing: Vec<String> = Vec::new();
    if let Some(items) = targets.and_then(J::as_arr) {
        for (index, target) in items.iter().enumerate() {
            if target.as_obj().is_none() {
                continue;
            }
            let task = target.get("task");
            if let Some(want) = target_task {
                if task.and_then(J::as_str) != Some(want) {
                    continue;
                }
            }
            let label = format!("targets[{index}]");
            let mut found_target_budget = false;
            for key in BUDGET_RECORD_INTS {
                if let Some(value) = target.get(key) {
                    found_target_budget = true;
                    add_int_candidate(
                        &mut candidates,
                        &mut problems,
                        value,
                        &format!("{label}.{key}"),
                    );
                }
            }
            if !found_target_budget {
                let task_str = if is_truthy(task) {
                    task.unwrap().py_str()
                } else {
                    label.clone()
                };
                target_missing.push(task_str);
            }
        }
    }
    let mut global_present = false;
    if let Some(value) = doc.get("per_target_attempt_budget") {
        global_present = true;
        add_int_candidate(
            &mut candidates,
            &mut problems,
            value,
            "per_target_attempt_budget",
        );
    }
    if let Some(value) = doc.get("attempt_budget") {
        global_present = true;
        add_int_candidate(&mut candidates, &mut problems, value, "attempt_budget");
    }
    if let Some(attempt) = doc.get("attempt") {
        if attempt.as_obj().is_some() {
            if let Some(value) = attempt.get("attempt_budget") {
                global_present = true;
                add_int_candidate(
                    &mut candidates,
                    &mut problems,
                    value,
                    "attempt.attempt_budget",
                );
            }
        }
    }
    if !target_missing.is_empty() && !global_present {
        problems.push(format!(
            "attempt-budget:missing-for-target:{}",
            target_missing.join(",")
        ));
    }
    if let Some(task) = target_task {
        let found = targets
            .and_then(J::as_arr)
            .map(|items| {
                items.iter().any(|row| {
                    row.as_obj().is_some() && row.get("task").and_then(J::as_str) == Some(task)
                })
            })
            .unwrap_or(false);
        if !found {
            problems.push(format!("target-not-in-preregistration:{task}"));
        }
    }
    let sources: Vec<J> = candidates
        .iter()
        .map(|c| c.get("source").cloned().unwrap_or(J::Null))
        .collect();
    if candidates.is_empty() {
        if problems.is_empty() {
            problems.push("attempt-budget:missing".to_string());
        }
        return obj(vec![
            ("ok", J::Bool(false)),
            ("budget", J::Null),
            ("sources", J::Arr(sources)),
            (
                "problems",
                J::Arr(dedupe(problems).into_iter().map(J::Str).collect()),
            ),
        ]);
    }
    let budgets: Vec<i64> = {
        let set: BTreeSet<i64> = candidates
            .iter()
            .filter_map(|c| j_int(c.get("budget")))
            .collect();
        set.into_iter().collect()
    };
    if budgets.len() != 1 {
        problems.push(format!(
            "attempt-budget:conflicting:{}",
            candidates
                .iter()
                .map(|c| format!(
                    "{}={}",
                    c.get("source")
                        .map(J::py_str)
                        .unwrap_or_else(|| "None".to_string()),
                    c.get("budget")
                        .map(J::py_str)
                        .unwrap_or_else(|| "None".to_string())
                ))
                .collect::<Vec<_>>()
                .join(",")
        ));
    }
    let ok = problems.is_empty() && budgets.len() == 1;
    obj(vec![
        ("ok", J::Bool(ok)),
        (
            "budget",
            if budgets.len() == 1 && ok {
                J::Int(budgets[0])
            } else {
                J::Null
            },
        ),
        ("sources", J::Arr(sources)),
        (
            "problems",
            J::Arr(dedupe(problems).into_iter().map(J::Str).collect()),
        ),
    ])
}

pub fn validate_budgeted_ledger(
    ledger: &J,
    budget_value: &J,
    ledger_path: &str,
    base_dir: Option<&str>,
    require_transcripts: bool,
    require_failure_information: bool,
    target_task: Option<&str>,
) -> J {
    let mut result_members: Vec<(String, J)> = vec![
        ("ok".to_string(), J::Bool(false)),
        ("budget".to_string(), J::Null),
        ("attempts".to_string(), J::Int(0)),
        ("outcome".to_string(), J::Null),
        ("failure_class_counts".to_string(), J::Obj(Vec::new())),
        ("problems".to_string(), J::Arr(Vec::new())),
    ];
    let budget_check = check_budget_value(Some(budget_value), "attempt_budget");
    if budget_check.get("ok").and_then(J::as_bool) != Some(true) {
        let problems = budget_check
            .get("problems")
            .cloned()
            .unwrap_or_else(|| J::Arr(Vec::new()));
        let mut result = J::Obj(result_members);
        result.insert("problems", problems);
        return result;
    }
    let resolved_budget = j_int(budget_check.get("value")).unwrap();
    result_members[1].1 = J::Int(resolved_budget);
    if ledger.as_obj().is_none() {
        let mut result = J::Obj(result_members);
        result.insert("problems", J::arr(vec![J::str("ledger-not-an-object")]));
        return result;
    }
    let mut problems: Vec<String> = Vec::new();
    let ledger_pv = ledger
        .to_pvalue()
        .unwrap_or(crate::tools::measurement_util::PValue::Null);
    let base_path = base_dir.map(PathBuf::from);
    problems.extend(al::validate_ledger_data(
        &ledger_pv,
        Path::new(ledger_path),
        base_path.as_deref(),
        require_transcripts,
        None,
        require_failure_information,
    ));
    let attempts: &[J] = ledger.get("attempts").and_then(J::as_arr).unwrap_or(&[]);
    result_members[2].1 = J::Int(attempts.len() as i64);
    result_members[3].1 = ledger.get("outcome").cloned().unwrap_or(J::Null);
    let task = {
        let value = ledger.get("task");
        if is_truthy(value) {
            value.unwrap().py_str()
        } else {
            String::new()
        }
    };
    if let Some(target) = target_task {
        if task != target {
            problems.push(format!(
                "target-mismatch:{}:expected={}",
                J::str(task.as_str()).py_repr(),
                J::str(target).py_repr()
            ));
        }
    }
    if let Some(recorded_value) = ledger.get("attempt_budget") {
        let recorded_check = check_budget_value(Some(recorded_value), "ledger.attempt_budget");
        if recorded_check.get("ok").and_then(J::as_bool) != Some(true) {
            if let Some(items) = recorded_check.get("problems").and_then(J::as_arr) {
                for item in items {
                    if let Some(text) = item.as_str() {
                        problems.push(text.to_string());
                    }
                }
            }
        } else {
            let recorded_budget = j_int(recorded_check.get("value")).unwrap_or(0);
            if recorded_budget > resolved_budget {
                problems.push(format!(
                    "attempt-budget-increase-refused:recorded={recorded_budget}:preregistered={resolved_budget}"
                ));
            } else if recorded_budget != resolved_budget {
                problems.push(format!(
                    "attempt-budget-mismatch:recorded={recorded_budget}:preregistered={resolved_budget}"
                ));
            }
        }
    }
    if attempts.len() as i64 > resolved_budget {
        problems.push(format!(
            "budget-overspend:attempts={}:budget={resolved_budget}",
            attempts.len()
        ));
    }
    if let Some(exhausted_at_value) = ledger.get("budget_exhausted_at_attempt") {
        if !exhausted_at_value.is_null() {
            if let Some(exhausted_at) = j_int(Some(exhausted_at_value)) {
                if exhausted_at < 1 {
                    problems.push(format!(
                        "budget-exhausted-at-attempt:{}",
                        py_repr_j(Some(exhausted_at_value))
                    ));
                } else if exhausted_at > resolved_budget {
                    problems.push(format!(
                        "budget-exhausted-at-exceeds-budget:{exhausted_at}:budget={resolved_budget}"
                    ));
                } else {
                    for (position, attempt) in attempts.iter().enumerate() {
                        let index = if attempt.as_obj().is_some() {
                            attempt.get("attempt_index").and_then(J::as_i64)
                        } else {
                            Some(position as i64 + 1)
                        };
                        if let Some(index) = index {
                            if index > exhausted_at {
                                problems.push(format!(
                                    "attempt-after-budget-exhausted:attempt={index}:exhausted_at={exhausted_at}"
                                ));
                            }
                        }
                    }
                }
            } else {
                problems.push(format!(
                    "budget-exhausted-at-attempt:{}",
                    py_repr_j(Some(exhausted_at_value))
                ));
            }
        }
    }
    if ledger.get("outcome").and_then(J::as_str) == Some("exhausted") {
        if (attempts.len() as i64) < resolved_budget {
            problems.push(format!(
                "budget-exhausted-before-limit:attempts={}:budget={resolved_budget}",
                attempts.len()
            ));
        }
        if is_false_exact(ledger.get("budget_exhausted")) {
            problems.push("exhausted-outcome-disagrees-with-budget-exhausted-flag".to_string());
        }
    }
    for (position, attempt) in attempts.iter().enumerate() {
        let index = if attempt.as_obj().is_some() {
            attempt.get("attempt_index").and_then(J::as_i64)
        } else {
            Some(position as i64 + 1)
        };
        if let Some(index) = index {
            if index > resolved_budget {
                problems.push(format!(
                    "attempt-after-budget-exhausted:attempt={index}:budget={resolved_budget}"
                ));
            }
        }
    }
    let mut counts: BTreeMap<String, i64> = BTreeMap::new();
    for attempt in attempts {
        if attempt.as_obj().is_none() || attempt.get("status").and_then(J::as_str) != Some("failed")
        {
            continue;
        }
        if let Some(info) = attempt.get("failure_information") {
            if info.as_obj().is_some() {
                let failure_class = if is_truthy(info.get("failure_class")) {
                    info.get("failure_class").unwrap().py_str()
                } else {
                    "other".to_string()
                };
                *counts.entry(failure_class).or_insert(0) += 1;
            }
        }
    }
    result_members[4].1 = J::Obj(counts.into_iter().map(|(k, v)| (k, J::Int(v))).collect());
    let deduped = dedupe(problems);
    let ok = deduped.is_empty();
    result_members[5].1 = J::Arr(deduped.into_iter().map(J::Str).collect());
    result_members[0].1 = J::Bool(ok);
    J::Obj(result_members)
}

// ---------- Table generation ----------

fn read_text(path: &Path) -> Result<String, String> {
    fs::read_to_string(path).map_err(|error| format!("{}: {error}", path.display()))
}

fn line_of(path: &Path, needle: &str, occurrence: usize) -> Result<i64, String> {
    let text = read_text(path)?;
    let hits: Vec<usize> = text
        .lines()
        .enumerate()
        .filter(|(_, line)| line.contains(needle))
        .map(|(idx, _)| idx + 1)
        .collect();
    if hits.len() <= occurrence {
        return Err(format!(
            "{}: needle {:?} occurrence {} not found (hits={:?})",
            path.display(),
            needle,
            occurrence,
            hits
        ));
    }
    Ok(hits[occurrence] as i64)
}

fn source_obj(rel: &str, field: &str, line: i64) -> J {
    obj(vec![
        ("path", J::str(rel)),
        ("field", J::str(field)),
        ("line", J::Int(line)),
    ])
}

fn derive_failure_class(
    reason: &str,
    text: &str,
    kernel_rc: i64,
    adjudicator_rc: Option<i64>,
) -> String {
    al::classify_failure(text, reason, kernel_rc, adjudicator_rc)
}

fn extract_recorded_budget(doc: &J, accounting: &J) -> Option<i64> {
    let mut candidates: Vec<&J> = Vec::new();
    if let Some(value) = doc.get("attempt_budget") {
        if (is_int_j(value) || value.as_obj().is_some()) && !matches!(value, J::Bool(_)) {
            candidates.push(value);
        }
    }
    if accounting.as_obj().is_some() {
        if let Some(value) = accounting.get("attempt_budget") {
            candidates.push(value);
        }
    }
    for candidate in candidates {
        if is_int_j(candidate) {
            if let Some(v) = j_int(Some(candidate)) {
                if v >= 1 {
                    return Some(v);
                }
            }
        }
        if candidate.as_obj().is_some() {
            for key in BUDGET_RECORD_INTS {
                if let Some(value) = candidate.get(key) {
                    if is_int_j(value) {
                        if let Some(v) = j_int(Some(value)) {
                            if v >= 1 {
                                return Some(v);
                            }
                        }
                    }
                }
            }
        }
    }
    None
}

#[allow(clippy::too_many_arguments)]
fn make_row(
    row_id: &str,
    kind: &str,
    task: &str,
    outcome: &str,
    closed: bool,
    refused: bool,
    attempts_taken: Option<i64>,
    attempts_recorded: bool,
    attempt_budget: Option<i64>,
    budget_status: &str,
    budget_exhausted: Option<bool>,
    failure_classes: Vec<String>,
    failure_information_present: Option<bool>,
    sources: Vec<J>,
    notes: &str,
) -> J {
    let closes = if closed { 1i64 } else { 0i64 };
    let attempts_gt_closes = attempts_taken.map(|n| n > closes);
    let classes: Vec<J> = failure_classes
        .into_iter()
        .collect::<BTreeSet<_>>()
        .into_iter()
        .map(J::Str)
        .collect();
    obj(vec![
        ("id", J::str(row_id)),
        ("kind", J::str(kind)),
        ("task", J::str(task)),
        ("outcome", J::str(outcome)),
        ("closes", J::Int(closes)),
        ("closed", J::Bool(closed)),
        ("refused", J::Bool(refused)),
        (
            "attempts_taken",
            match attempts_taken {
                Some(v) => J::Int(v),
                None => J::Null,
            },
        ),
        ("attempts_recorded", J::Bool(attempts_recorded)),
        (
            "attempt_budget",
            match attempt_budget {
                Some(v) => J::Int(v),
                None => J::Null,
            },
        ),
        ("budget_status", J::str(budget_status)),
        (
            "budget_exhausted",
            match budget_exhausted {
                Some(v) => J::Bool(v),
                None => J::Null,
            },
        ),
        ("failure_classes", J::Arr(classes)),
        (
            "failure_information_present",
            match failure_information_present {
                Some(v) => J::Bool(v),
                None => J::Null,
            },
        ),
        (
            "attempts_gt_closes",
            match attempts_gt_closes {
                Some(v) => J::Bool(v),
                None => J::Null,
            },
        ),
        ("sources", J::Arr(sources)),
        ("notes", J::str(notes)),
    ])
}

fn construction_row(repo: &Path, path: &Path) -> Result<J, String> {
    let rel = path
        .strip_prefix(repo)
        .map(|p| p.to_string_lossy().replace('\\', "/"))
        .unwrap_or_else(|_| path.to_string_lossy().replace('\\', "/"));
    let text = read_text(path)?;
    let doc = py_json::parse(&text, ParseOptions::relaxed()).map_err(|e| format!("{e:?}"))?;
    let task = {
        let value = doc.get("task");
        if is_truthy(value) {
            value.unwrap().py_str()
        } else {
            String::new()
        }
    };
    let verdict = match doc.get("sealed_verdict") {
        Some(v) if v.as_obj().is_some() => v.clone(),
        _ => J::Obj(Vec::new()),
    };
    let status = {
        let value = verdict.get("status");
        if is_truthy(value) {
            value.unwrap().py_str()
        } else {
            String::new()
        }
    };
    let outcome = if status == "CHECKED" {
        "checked".to_string()
    } else if !status.is_empty() {
        status.to_lowercase()
    } else {
        "unknown".to_string()
    };
    let closed = outcome == "checked";
    let refused = outcome == "refused" || outcome == "rejected";
    let mut sources = vec![
        source_obj(&rel, "task", line_of(path, "\"task\":", 0)?),
        source_obj(
            &rel,
            "sealed_verdict.status",
            if !status.is_empty() {
                line_of(path, &format!("\"status\": \"{status}\""), 0)?
            } else {
                line_of(path, "\"sealed_verdict\"", 0)?
            },
        ),
    ];
    let accounting = doc.get("attempt_accounting").cloned().unwrap_or(J::Null);
    let mut failure_classes: Vec<String> = Vec::new();
    let (attempts_taken, attempts_recorded) = if accounting.as_obj().is_some()
        && accounting.get("attempts").and_then(J::as_arr).is_some()
    {
        let attempts: Vec<&J> = accounting
            .get("attempts")
            .and_then(J::as_arr)
            .unwrap()
            .iter()
            .filter(|item| item.as_obj().is_some())
            .collect();
        sources.push(source_obj(
            &rel,
            "attempt_accounting.attempts",
            line_of(path, "\"attempt_accounting\"", 0)?,
        ));
        for (index, attempt) in attempts.iter().enumerate() {
            if attempt.get("status").and_then(J::as_str) != Some("failed") {
                continue;
            }
            let reason = {
                let value = attempt.get("reason");
                if is_truthy(value) {
                    value.unwrap().py_str()
                } else {
                    String::new()
                }
            };
            let kernel_rc = attempt
                .get("kernel_rc")
                .filter(|v| is_int_j(v))
                .and_then(|v| j_int(Some(v)))
                .unwrap_or(0);
            let adjudicator_rc = attempt
                .get("adjudicator_rc")
                .filter(|v| is_int_j(v))
                .and_then(|v| j_int(Some(v)));
            let failure_class = derive_failure_class(&reason, "", kernel_rc, adjudicator_rc);
            failure_classes.push(failure_class);
            let line = line_of(path, &format!("\"reason\": \"{reason}\""), 0).unwrap_or(line_of(
                path,
                "\"attempt_accounting\"",
                0,
            )?);
            sources.push(source_obj(
                &rel,
                &format!("attempt_accounting.attempts[{index}].reason"),
                line,
            ));
        }
        (Some(attempts.len() as i64), true)
    } else {
        (None, false)
    };
    let budget = extract_recorded_budget(&doc, &accounting);
    let budget_status = if budget.is_some() {
        "recorded"
    } else {
        "budget_not_recorded"
    };
    if budget.is_some() {
        sources.push(source_obj(
            &rel,
            "attempt_budget",
            line_of(path, "\"attempt_budget\"", 0)?,
        ));
    }
    let notes = if budget.is_none() {
        "Derived from committed construction record; historical budget field is absent and labelled budget_not_recorded rather than invented."
    } else {
        "Derived from committed construction record."
    };
    Ok(make_row(
        &format!("construction:{task}"),
        "construction-record",
        &task,
        &outcome,
        closed,
        refused,
        attempts_taken,
        attempts_recorded,
        budget,
        budget_status,
        None,
        failure_classes,
        None,
        sources,
        notes,
    ))
}

fn regex_attempts(stdout_tail: &str) -> Option<i64> {
    // \battempts=(\d+)\b
    let bytes = stdout_tail.as_bytes();
    let mut start = 0usize;
    while let Some(pos) = stdout_tail[start..].find("attempts=") {
        let idx = start + pos;
        let before_ok = idx == 0
            || !(stdout_tail[..idx]
                .chars()
                .next_back()
                .map(|c| c.is_ascii_alphanumeric() || c == '_')
                .unwrap_or(false));
        let digits_start = idx + "attempts=".len();
        let mut end = digits_start;
        while end < bytes.len() && bytes[end].is_ascii_digit() {
            end += 1;
        }
        if before_ok && end > digits_start {
            let after_ok = end >= bytes.len()
                || !(bytes[end] as char).is_ascii_alphanumeric() && bytes[end] != b'_';
            if after_ok {
                if let Ok(value) = stdout_tail[digits_start..end].parse::<i64>() {
                    return Some(value);
                }
            }
        }
        start = idx + 1;
    }
    None
}

fn regex_ctor_retried(stdout_tail: &str) -> Option<i64> {
    let marker = "===EXEC CTOR===";
    let pos = stdout_tail.find(marker)?;
    let rest = &stdout_tail[pos + marker.len()..];
    let mut chars = rest.char_indices().peekable();
    let mut skipped = false;
    while let Some((_, c)) = chars.peek().copied() {
        if c.is_whitespace() {
            skipped = true;
            chars.next();
        } else {
            break;
        }
    }
    if !skipped || !rest[chars.peek().map(|(i, _)| *i).unwrap_or(rest.len())..].starts_with("ctor=")
    {
        return None;
    }
    let ctor_start = chars.peek().unwrap().0 + "ctor=".len();
    let mut idx = ctor_start;
    let mut consumed = false;
    for (i, c) in rest[ctor_start..].char_indices() {
        if c.is_whitespace() {
            idx = ctor_start + i;
            consumed = true;
            break;
        }
        idx = ctor_start + i + c.len_utf8();
    }
    if !consumed && idx == ctor_start {
        return None;
    }
    let mut after_ctor = &rest[idx..];
    let ws_start = after_ctor.len() - after_ctor.trim_start().len();
    if ws_start == 0 {
        return None;
    }
    after_ctor = &after_ctor[ws_start..];
    let rest2 = after_ctor.strip_prefix("retried=")?;
    let digits: String = rest2.chars().take_while(|c| c.is_ascii_digit()).collect();
    if digits.is_empty() {
        return None;
    }
    digits.parse::<i64>().ok()
}

fn mutation_kernel_row(
    repo: &Path,
    path: &Path,
    experiment: &str,
    ledger_dir: Option<&Path>,
) -> Result<J, String> {
    let rel = path
        .strip_prefix(repo)
        .map(|p| p.to_string_lossy().replace('\\', "/"))
        .unwrap_or_else(|_| path.to_string_lossy().replace('\\', "/"));
    let text = read_text(path)?;
    let doc = py_json::parse(&text, ParseOptions::relaxed()).map_err(|e| format!("{e:?}"))?;
    let task = {
        let value = doc.get("task");
        if is_truthy(value) {
            value.unwrap().py_str()
        } else {
            String::new()
        }
    };
    let kernel = match doc.get("kernel") {
        Some(k) if k.as_obj().is_some() => k.clone(),
        _ => J::Obj(Vec::new()),
    };
    let status = {
        if is_truthy(doc.get("status")) {
            doc.get("status").unwrap().py_str()
        } else if is_truthy(kernel.get("status")) {
            kernel.get("status").unwrap().py_str()
        } else {
            String::new()
        }
    };
    let killed = is_true_exact(doc.get("killed"));
    let refused = is_truthy(kernel.get("refused_line"))
        || (status == "killed_kernel_or_adjudicator" && killed);
    let checked =
        is_truthy(kernel.get("checked_line")) || is_truthy(kernel.get("has_verdict_checked"));
    let outcome = if checked {
        "checked".to_string()
    } else if refused {
        "refused".to_string()
    } else if !status.is_empty() {
        status.clone()
    } else {
        "unknown".to_string()
    };
    let closed = outcome == "checked";
    let stdout_tail = {
        let value = kernel.get("stdout_tail");
        if is_truthy(value) {
            value.unwrap().py_str()
        } else {
            String::new()
        }
    };
    let mut attempts_taken: Option<i64> = None;
    let mut attempts_source = "not_recorded".to_string();
    if let Some(value) = regex_attempts(&stdout_tail) {
        attempts_taken = Some(value);
        attempts_source = "kernel.stdout_tail:attempts=N".to_string();
    } else if let Some(retried) = regex_ctor_retried(&stdout_tail) {
        attempts_taken = Some(1 + retried);
        attempts_source =
            "kernel.stdout_tail:===EXEC CTOR=== retried=R -> attempts=1+R".to_string();
    }
    let tactic = is_true_exact(kernel.get("tactic_exception"));
    let adjudicator_rejected = is_true_exact(kernel.get("adjudicator_rejected"));
    let mut failure_classes = Vec::new();
    if tactic || adjudicator_rejected {
        let failure_class = derive_failure_class(
            if adjudicator_rejected {
                "adjudicator rejected"
            } else {
                ""
            },
            if tactic { "TacticException" } else { "" },
            0,
            if adjudicator_rejected { Some(1) } else { None },
        );
        failure_classes.push(failure_class);
    }
    let kernel_status_text = kernel.get("status");
    let mut sources = vec![
        source_obj(&rel, "task", line_of(path, "\"task\":", 0)?),
        source_obj(
            &rel,
            "kernel.status",
            if is_truthy(kernel_status_text) {
                line_of(
                    path,
                    &format!("\"status\": \"{}\"", kernel_status_text.unwrap().py_str()),
                    0,
                )?
            } else {
                line_of(path, "\"kernel\":", 0)?
            },
        ),
        source_obj(
            &rel,
            "kernel.adjudicator_rejected",
            line_of(path, "\"adjudicator_rejected\":", 0)?,
        ),
        source_obj(
            &rel,
            "kernel.tactic_exception",
            line_of(path, "\"tactic_exception\":", 0)?,
        ),
        source_obj(
            &rel,
            "kernel.stdout_tail",
            line_of(path, "\"stdout_tail\":", 0)?,
        ),
    ];
    let budget = extract_recorded_budget(&doc, &kernel);
    if budget.is_some() {
        sources.push(source_obj(
            &rel,
            "attempt_budget",
            line_of(path, "\"attempt_budget\":", 0)?,
        ));
    }
    let mut ledger_rel: Option<String> = None;
    let mut ledger_failure_information = false;
    if let Some(ledger_dir) = ledger_dir {
        let stem = path
            .file_stem()
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_default();
        let ledger_path = ledger_dir.join(format!("{stem}.json"));
        if ledger_path.is_file() {
            ledger_rel = Some(
                ledger_path
                    .strip_prefix(repo)
                    .map(|p| p.to_string_lossy().replace('\\', "/"))
                    .unwrap_or_else(|_| ledger_path.to_string_lossy().replace('\\', "/")),
            );
            let ledger_text = read_text(&ledger_path)?;
            let ledger_doc = py_json::parse(&ledger_text, ParseOptions::relaxed())
                .map_err(|e| format!("{e:?}"))?;
            let ledger_attempts = ledger_doc
                .get("attempts")
                .and_then(J::as_arr)
                .unwrap_or(&[]);
            let failed: Vec<&J> = ledger_attempts
                .iter()
                .filter(|a| {
                    a.as_obj().is_some() && a.get("status").and_then(J::as_str) == Some("failed")
                })
                .collect();
            ledger_failure_information = !failed.is_empty()
                && failed.iter().all(|a| {
                    a.get("failure_information")
                        .map(|f| f.as_obj().is_some())
                        .unwrap_or(false)
                });
            if let Some(budget_field) = ledger_doc.get("attempt_budget") {
                if !budget_field.is_null() {
                    sources.push(source_obj(
                        ledger_rel.as_ref().unwrap(),
                        "attempt_budget",
                        line_of(&ledger_path, "\"attempt_budget\":", 0)?,
                    ));
                }
            }
        }
    }
    let budget_status = if budget.is_some() {
        "recorded"
    } else {
        "budget_not_recorded"
    };
    let budget_note = match budget {
        Some(b) => format!("preregistered attempt_budget={b} recorded"),
        None => "historical budget not recorded".to_string(),
    };
    let ledger_note = match &ledger_rel {
        Some(rel) => format!("; attempt ledger copy {rel}"),
        None => String::new(),
    };
    let notes = format!(
        "Attempts derived from {attempts_source}; {budget_note}{ledger_note}. failure_class derived from committed kernel flags/reason."
    );
    Ok(make_row(
        &format!(
            "{experiment}:kernel/{}",
            path.file_stem()
                .map(|s| s.to_string_lossy())
                .unwrap_or_default()
        ),
        "mutation-kernel-result",
        &task,
        &outcome,
        closed,
        refused,
        attempts_taken,
        attempts_taken.is_some(),
        budget,
        budget_status,
        None,
        failure_classes,
        Some(if ledger_rel.is_some() {
            ledger_failure_information
        } else {
            false
        }),
        sources,
        &notes,
    ))
}

fn regex_builder_budgets(text: &str) -> BTreeSet<i64> {
    let mut out = BTreeSet::new();
    for marker in ["\"max_attempts\":", "\"attempt_budget\":"] {
        let mut start = 0usize;
        while let Some(pos) = text[start..].find(marker) {
            let idx = start + pos + marker.len();
            let rest = &text[idx..];
            let trimmed = rest.trim_start();
            let ws = rest.len() - trimmed.len();
            let _ = ws;
            let digits: String = trimmed.chars().take_while(|c| c.is_ascii_digit()).collect();
            if !digits.is_empty() {
                if let Ok(v) = digits.parse::<i64>() {
                    out.insert(v);
                }
            }
            start = idx;
        }
    }
    out
}

fn reserve3_attempt2_row(repo: &Path) -> Result<J, String> {
    let targets_rel = "research/sealed/reserve3/attempt2/targets.json";
    let targets_path = repo.join(targets_rel);
    let targets_text = read_text(&targets_path)?;
    let targets_doc =
        py_json::parse(&targets_text, ParseOptions::relaxed()).map_err(|e| format!("{e:?}"))?;
    let task = targets_doc
        .get("targets")
        .and_then(J::as_arr)
        .and_then(|a| a.first())
        .and_then(|t| t.get("task"))
        .map(J::py_str)
        .unwrap_or_else(|| "None".to_string());
    let builder_rel = "research/sealed/reserve3/attempt2/build_preregistration.py";
    let builder_path = repo.join(builder_rel);
    let builder_text = read_text(&builder_path)?;
    let budget_values = regex_builder_budgets(&builder_text);
    if budget_values.len() != 1 {
        return Err(format!(
            "{builder_rel}: expected one consistent recorded budget, got {:?}",
            budget_values.iter().collect::<Vec<_>>()
        ));
    }
    let budget = *budget_values.iter().next().unwrap();
    if budget < 1 {
        return Err(format!(
            "{builder_rel}: recorded budget is not positive: {budget}"
        ));
    }
    let receipt_rel = "research/receipts/xcii750-void-attempt1-attempt2-cold-spend.md";
    let receipt_path = repo.join(receipt_rel);
    let receipt_text = read_text(&receipt_path)?;
    let outcome = (|| {
        let pos = receipt_text.find("recorded outcome:")?;
        let rest = &receipt_text[pos + "recorded outcome:".len()..];
        let trimmed = rest.trim_start();
        let inner = trimmed.strip_prefix('`')?;
        let end = inner.find('`')?;
        if end == 0 {
            return None;
        }
        Some(inner[..end].to_string())
    })()
    .ok_or_else(|| format!("{receipt_rel}: recorded outcome line not found"))?;
    let receipt_budget = {
        let needle = "attempt budget ";
        let mut found: Option<i64> = None;
        for (pos, _) in receipt_text.match_indices(needle) {
            let rest = &receipt_text[pos + needle.len()..];
            let digits: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
            if digits.is_empty() {
                continue;
            }
            let after = &rest[digits.len()..];
            if after.starts_with(" is exhausted") {
                if let Ok(value) = digits.parse::<i64>() {
                    found = Some(value);
                    break;
                }
            }
        }
        found.ok_or_else(|| format!("{receipt_rel}: budget exhaustion statement not found"))?
    };
    if receipt_budget != budget {
        return Err(format!(
            "{receipt_rel}: budget {receipt_budget} disagrees with builder budget {budget}"
        ));
    }
    let (emission_attempts, kernel_replays) = {
        let needle = "emission_attempts";
        let mut found: Option<(i64, i64)> = None;
        for (pos, _) in receipt_text.match_indices(needle) {
            let rest = receipt_text[pos + needle.len()..].trim_start();
            let digits1: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
            if digits1.is_empty() {
                continue;
            }
            let after1 = rest[digits1.len()..].trim_start();
            let Some(after1) = after1.strip_prefix(',') else {
                continue;
            };
            let after1 = after1.trim_start();
            let Some(after1) = after1.strip_prefix("kernel_replays_started") else {
                continue;
            };
            let after1 = after1.trim_start();
            let digits2: String = after1.chars().take_while(|c| c.is_ascii_digit()).collect();
            if digits2.is_empty() {
                continue;
            }
            if let (Ok(a), Ok(b)) = (digits1.parse::<i64>(), digits2.parse::<i64>()) {
                found = Some((a, b));
                break;
            }
        }
        found.ok_or_else(|| format!("{receipt_rel}: attempt counters not found"))?
    };
    let kernel_rc = receipt_text.find("kernel rc=").and_then(|pos| {
        let rest = &receipt_text[pos + "kernel rc=".len()..];
        let digits: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
        digits.parse::<i64>().ok()
    });
    let adjudicator_rc = receipt_text
        .find("adjudicator rejected (rc=")
        .and_then(|pos| {
            let rest = &receipt_text[pos + "adjudicator rejected (rc=".len()..];
            let digits: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
            digits.parse::<i64>().ok()
        });
    let failure_class =
        derive_failure_class("", &receipt_text, kernel_rc.unwrap_or(0), adjudicator_rc);
    let sources = vec![
        source_obj(
            targets_rel,
            "targets[0].task",
            line_of(&targets_path, &format!("\"task\": \"{task}\""), 0)?,
        ),
        source_obj(
            builder_rel,
            "attempt.attempt_budget",
            line_of(&builder_path, &format!("\"attempt_budget\": {budget},"), 0)?,
        ),
        source_obj(
            builder_rel,
            "attempt_budget.max_attempts",
            line_of(&builder_path, &format!("\"max_attempts\": {budget},"), 0)?,
        ),
        source_obj(
            receipt_rel,
            "recorded outcome / attempt budget exhausted",
            line_of(&receipt_path, &format!("recorded outcome: `{outcome}`"), 0)?,
        ),
        source_obj(
            receipt_rel,
            "attempt budget is exhausted",
            line_of(
                &receipt_path,
                &format!("attempt budget {receipt_budget} is exhausted"),
                0,
            )?,
        ),
        source_obj(
            receipt_rel,
            "emission_attempts / kernel_replays_started",
            line_of(
                &receipt_path,
                &format!(
                    "emission_attempts {emission_attempts}, kernel_replays_started {kernel_replays}"
                ),
                0,
            )?,
        ),
    ];
    let notes = format!(
        "Non-anchored committed metadata/receipt evidence only; budget={budget} was preregistered, emission_attempts={emission_attempts}, kernel_replays_started={kernel_replays}, outcome={outcome}; no retry after the capped attempt."
    );
    Ok(make_row(
        "reserve3:attempt2",
        "protected-reserve-attempt",
        &task,
        &outcome,
        false,
        false,
        Some(kernel_replays),
        true,
        Some(budget),
        "recorded",
        Some(true),
        vec![failure_class],
        Some(false),
        sources,
        &notes,
    ))
}

fn glob_construction(repo: &Path) -> Vec<PathBuf> {
    let mut paths = Vec::new();
    let base = repo.join("research/dev-corpus");
    let Ok(entries) = fs::read_dir(&base) else {
        return paths;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_dir() {
            continue;
        }
        let records = path.join("construction-records");
        let Ok(files) = fs::read_dir(&records) else {
            continue;
        };
        for file in files.flatten() {
            let p = file.path();
            if p.is_file()
                && p.file_name()
                    .map(|n| n.to_string_lossy().ends_with(".construction.json"))
                    .unwrap_or(false)
            {
                paths.push(p);
            }
        }
    }
    paths.sort();
    paths
}

fn glob_json_dir(dir: &Path) -> Vec<PathBuf> {
    let mut paths = Vec::new();
    let Ok(entries) = fs::read_dir(dir) else {
        return paths;
    };
    for entry in entries.flatten() {
        let p = entry.path();
        if p.is_file() && p.extension().and_then(|e| e.to_str()) == Some("json") {
            paths.push(p);
        }
    }
    paths.sort();
    paths
}

pub fn build_table(repo: &Path) -> Result<J, String> {
    let mut rows: Vec<J> = Vec::new();
    for path in glob_construction(repo) {
        rows.push(construction_row(repo, &path)?);
    }
    for experiment in ["xcii747", "xcii771"] {
        let kernel_dir = repo
            .join("research/experiments")
            .join(experiment)
            .join("kernel");
        let ledger_dir_path = repo
            .join("research/experiments")
            .join(experiment)
            .join("attempt-ledgers");
        let ledger_dir = if ledger_dir_path.is_dir() {
            Some(ledger_dir_path)
        } else {
            None
        };
        for path in glob_json_dir(&kernel_dir) {
            rows.push(mutation_kernel_row(
                repo,
                &path,
                experiment,
                ledger_dir.as_deref(),
            )?);
        }
    }
    rows.push(reserve3_attempt2_row(repo)?);
    rows.sort_by(|a, b| {
        a.get("id")
            .and_then(J::as_str)
            .unwrap_or("")
            .cmp(b.get("id").and_then(J::as_str).unwrap_or(""))
    });
    let recorded_rows = rows
        .iter()
        .filter(|row| row.get("attempts_recorded").and_then(J::as_bool) == Some(true))
        .count();
    let attempts_total: i64 = rows
        .iter()
        .filter(|row| row.get("attempts_taken").map(is_int_j).unwrap_or(false))
        .filter_map(|row| j_int(row.get("attempts_taken")))
        .sum();
    let closes_total: i64 = rows.iter().filter_map(|row| j_int(row.get("closes"))).sum();
    let refusals_total = rows
        .iter()
        .filter(|row| is_true_exact(row.get("refused")))
        .count();
    let capped_total = rows
        .iter()
        .filter(|row| row.get("outcome").and_then(J::as_str) == Some("capped"))
        .count();
    let gt_rows: Vec<&J> = rows
        .iter()
        .filter(|row| is_true_exact(row.get("attempts_gt_closes")))
        .collect();
    let gt_ids: Vec<J> = gt_rows
        .iter()
        .map(|row| row.get("id").cloned().unwrap_or(J::Null))
        .collect();
    let totals = obj(vec![
        ("rows_total", J::Int(rows.len() as i64)),
        ("rows_with_recorded_attempts", J::Int(recorded_rows as i64)),
        (
            "rows_without_recorded_attempts",
            J::Int((rows.len() - recorded_rows) as i64),
        ),
        ("attempts_total", J::Int(attempts_total)),
        ("closes_total", J::Int(closes_total)),
        ("refusals_total", J::Int(refusals_total as i64)),
        ("capped_total", J::Int(capped_total as i64)),
        ("rows_attempts_gt_closes", J::Int(gt_rows.len() as i64)),
        ("rows_attempts_gt_closes_ids", J::Arr(gt_ids)),
        (
            "closes_vs_attempts",
            J::str(format!("{closes_total} closes / {attempts_total} attempts")),
        ),
        (
            "refusals_vs_attempts",
            J::str(format!(
                "{refusals_total} refused / {attempts_total} attempts"
            )),
        ),
    ]);
    Ok(obj(vec![
        ("schema", J::str(TABLE_SCHEMA)),
        ("generated_by", J::str("tools/attempt_budget.py")),
        (
            "policy",
            obj(vec![
                (
                    "protocol",
                    J::str("research/sealed/attempt-budget-protocol.json"),
                ),
                ("unlimited_budget_forbidden", J::Bool(true)),
                (
                    "missing_historical_budget_label",
                    J::str("budget_not_recorded"),
                ),
                ("attempts_include_retries", J::Bool(true)),
            ]),
        ),
        ("rows", J::Arr(rows)),
        ("totals", totals),
    ]))
}

pub fn render_table_json(doc: &J) -> String {
    canonical_json(doc, false)
}

fn fmt_cell(value: Option<&J>) -> String {
    match value {
        None | Some(J::Null) => "—".to_string(),
        Some(J::Bool(true)) => "true".to_string(),
        Some(J::Bool(false)) => "false".to_string(),
        Some(J::Arr(items)) => {
            if items.is_empty() {
                "—".to_string()
            } else {
                items.iter().map(J::py_str).collect::<Vec<_>>().join(",")
            }
        }
        Some(v) => v.py_str(),
    }
}

pub fn render_table_md(doc: &J) -> String {
    let totals = doc.get("totals").unwrap();
    let rows = doc.get("rows").and_then(J::as_arr).unwrap_or(&[]);
    let mut lines: Vec<String> = Vec::new();
    lines.push("# Kernel attempt budget and recorded attempt table (T11.117.10)".to_string());
    lines.push(String::new());
    lines.push("Generated deterministically by `tools/attempt_budget.py table` from committed evidence. Every count, outcome, attempts-taken value and budget below is derived from the cited committed files; historical records without an explicit budget are labelled `budget_not_recorded` rather than given an invented budget.".to_string());
    lines.push(String::new());
    lines.push(format!(
        "- Protocol: `research/sealed/attempt-budget-protocol.json` (schema `tekmerion.kernel-attempt-budget-protocol/v1`)."
    ));
    lines.push("- Reproduce/check: `python3 tools/attempt_budget.py table --check`.".to_string());
    lines.push("- Unlimited per-target trial-and-error is forbidden; every default, automatic retry and manual-switch kernel attempt counts against the preregistered budget.".to_string());
    lines.push(String::new());
    lines.push("## Totals".to_string());
    lines.push(String::new());
    lines.push(format!(
        "- Rows: {} ({} with recorded attempts, {} without recorded attempts).",
        totals.get("rows_total").map(J::py_str).unwrap_or_default(),
        totals
            .get("rows_with_recorded_attempts")
            .map(J::py_str)
            .unwrap_or_default(),
        totals
            .get("rows_without_recorded_attempts")
            .map(J::py_str)
            .unwrap_or_default()
    ));
    lines.push(format!(
        "- Attempts taken: {}; closes: {}; refused rows: {}; capped rows: {}.",
        totals
            .get("attempts_total")
            .map(J::py_str)
            .unwrap_or_default(),
        totals
            .get("closes_total")
            .map(J::py_str)
            .unwrap_or_default(),
        totals
            .get("refusals_total")
            .map(J::py_str)
            .unwrap_or_default(),
        totals
            .get("capped_total")
            .map(J::py_str)
            .unwrap_or_default()
    ));
    lines.push(format!(
        "- Closes vs attempts: {}.",
        totals
            .get("closes_vs_attempts")
            .map(J::py_str)
            .unwrap_or_default()
    ));
    lines.push(format!(
        "- Refusal vs attempt: {}.",
        totals
            .get("refusals_vs_attempts")
            .map(J::py_str)
            .unwrap_or_default()
    ));
    {
        let ids: Vec<String> = totals
            .get("rows_attempts_gt_closes_ids")
            .and_then(J::as_arr)
            .map(|items| items.iter().map(|i| format!("`{}`", i.py_str())).collect())
            .unwrap_or_default();
        let suffix = if ids.is_empty() {
            String::new()
        } else {
            format!(" ({})", ids.join(", "))
        };
        lines.push(format!(
            "- Rows where attempts exceed closes: {}{}.",
            totals
                .get("rows_attempts_gt_closes")
                .map(J::py_str)
                .unwrap_or_default(),
            suffix
        ));
    }
    lines.push(String::new());
    lines.push("## Recorded rows".to_string());
    lines.push(String::new());
    lines.push("| id | kind | task | outcome | closes | attempts | attempt_budget | budget_status | failure_classes | attempts>closes |".to_string());
    lines.push("|---|---|---|---|---:|---:|---:|---|---|---|".to_string());
    for row in rows {
        lines.push(format!(
            "| `{}` | `{}` | `{}` | `{}` | {} | {} | {} | `{}` | {} | {} |",
            row.get("id").map(J::py_str).unwrap_or_default(),
            row.get("kind").map(J::py_str).unwrap_or_default(),
            row.get("task").map(J::py_str).unwrap_or_default(),
            row.get("outcome").map(J::py_str).unwrap_or_default(),
            row.get("closes").map(J::py_str).unwrap_or_default(),
            fmt_cell(row.get("attempts_taken")),
            fmt_cell(row.get("attempt_budget")),
            row.get("budget_status").map(J::py_str).unwrap_or_default(),
            fmt_cell(row.get("failure_classes")),
            fmt_cell(row.get("attempts_gt_closes")),
        ));
    }
    lines.push(String::new());
    lines.push("## Row details and sources".to_string());
    lines.push(String::new());
    for row in rows {
        lines.push(format!(
            "### `{}`",
            row.get("id").map(J::py_str).unwrap_or_default()
        ));
        lines.push(String::new());
        lines.push(format!(
            "- Task: `{}`; kind: `{}`; outcome: `{}`; closes: {}; attempts taken: {}; attempt budget: {} (`{}`); failure classes: {}; attempts>closes: {}.",
            row.get("task").map(J::py_str).unwrap_or_default(),
            row.get("kind").map(J::py_str).unwrap_or_default(),
            row.get("outcome").map(J::py_str).unwrap_or_default(),
            row.get("closes").map(J::py_str).unwrap_or_default(),
            fmt_cell(row.get("attempts_taken")),
            fmt_cell(row.get("attempt_budget")),
            row.get("budget_status").map(J::py_str).unwrap_or_default(),
            fmt_cell(row.get("failure_classes")),
            fmt_cell(row.get("attempts_gt_closes")),
        ));
        lines.push(format!(
            "- Notes: {}",
            row.get("notes").map(J::py_str).unwrap_or_default()
        ));
        lines.push("- Sources:".to_string());
        for source in row.get("sources").and_then(J::as_arr).unwrap_or(&[]) {
            lines.push(format!(
                "  - `{}` field `{}` line {}",
                source.get("path").map(J::py_str).unwrap_or_default(),
                source.get("field").map(J::py_str).unwrap_or_default(),
                source.get("line").map(J::py_str).unwrap_or_default()
            ));
        }
        lines.push(String::new());
    }
    lines.join("\n")
}

fn resolve_path(path: &Path) -> PathBuf {
    if let Ok(canon) = fs::canonicalize(path) {
        return canon;
    }
    let abs = if path.is_absolute() {
        path.to_path_buf()
    } else {
        std::env::current_dir()
            .unwrap_or_else(|_| PathBuf::from("."))
            .join(path)
    };
    PathBuf::from(py_json::normpath(&abs.to_string_lossy()))
}

fn display_path(path: &Path, repo: &Path) -> String {
    let p = resolve_path(path);
    let r = resolve_path(repo);
    match p.strip_prefix(&r) {
        Ok(rel) => rel.to_string_lossy().replace('\\', "/"),
        Err(_) => p.to_string_lossy().replace('\\', "/"),
    }
}

fn repo_root() -> PathBuf {
    let raw = std::env::var_os("TEKMERION_REPO_ROOT")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")));
    fs::canonicalize(&raw).unwrap_or(raw)
}

pub fn run_cli(argv: &[String]) -> i32 {
    let mut command: Option<String> = None;
    let mut protocol: Option<String> = None;
    let mut preregistration: Option<String> = None;
    let mut ledger: Option<String> = None;
    let mut budget_arg: Option<i64> = None;
    let mut target = String::new();
    let mut base_dir = String::new();
    let mut allow_missing_transcript = false;
    let mut no_require_failure_information = false;
    let mut write = false;
    let mut check = false;
    let mut repo_arg = String::new();
    let mut json_arg = String::new();
    let mut md_arg = String::new();
    let mut i = 0usize;
    while i < argv.len() {
        let arg = argv[i].as_str();
        match arg {
            "--protocol" => {
                i += 1;
                if i >= argv.len() {
                    return 2;
                }
                protocol = Some(argv[i].clone());
            }
            "--preregistration" => {
                i += 1;
                if i >= argv.len() {
                    return 2;
                }
                preregistration = Some(argv[i].clone());
            }
            "--ledger" => {
                i += 1;
                if i >= argv.len() {
                    return 2;
                }
                ledger = Some(argv[i].clone());
            }
            "--budget" => {
                i += 1;
                if i >= argv.len() {
                    return 2;
                }
                budget_arg = match argv[i].parse::<i64>() {
                    Ok(v) => Some(v),
                    Err(_) => return 2,
                };
            }
            "--target" => {
                i += 1;
                if i >= argv.len() {
                    return 2;
                }
                target = argv[i].clone();
            }
            "--base-dir" => {
                i += 1;
                if i >= argv.len() {
                    return 2;
                }
                base_dir = argv[i].clone();
            }
            "--allow-missing-transcript" => allow_missing_transcript = true,
            "--no-require-failure-information" => no_require_failure_information = true,
            "--write" => write = true,
            "--check" => check = true,
            "--repo" => {
                i += 1;
                if i >= argv.len() {
                    return 2;
                }
                repo_arg = argv[i].clone();
            }
            "--json" => {
                i += 1;
                if i >= argv.len() {
                    return 2;
                }
                json_arg = argv[i].clone();
            }
            "--md" => {
                i += 1;
                if i >= argv.len() {
                    return 2;
                }
                md_arg = argv[i].clone();
            }
            other if other.starts_with('-') => {
                eprintln!("attempt_budget: unrecognized arguments: {other}");
                return 2;
            }
            other => {
                if command.is_none() {
                    command = Some(match other {
                        "validate-budget" | "validate-ledger" => "check-ledger".to_string(),
                        other => other.to_string(),
                    });
                } else {
                    eprintln!("attempt_budget: unrecognized arguments: {other}");
                    return 2;
                }
            }
        }
        i += 1;
    }
    let target_opt = if target.is_empty() {
        None
    } else {
        Some(target.as_str())
    };
    match command.as_deref() {
        Some("validate-protocol") => {
            let Some(path) = protocol else {
                eprintln!(
                    "attempt_budget: error: the following arguments are required: --protocol"
                );
                return 2;
            };
            let result = validate_protocol(&path);
            println!("{}", canonical_json(&result, true));
            if result.get("ok").and_then(J::as_bool) == Some(true) {
                0
            } else {
                1
            }
        }
        Some("validate-preregistration") => {
            let Some(path) = preregistration else {
                eprintln!("attempt_budget: error: the following arguments are required: --preregistration");
                return 2;
            };
            let result = extract_preregistered_budget(&path, target_opt);
            println!("{}", canonical_json(&result, true));
            if result.get("ok").and_then(J::as_bool) == Some(true) {
                0
            } else {
                1
            }
        }
        Some("check-ledger") => {
            let Some(ledger_path) = ledger else {
                eprintln!("attempt_budget: error: the following arguments are required: --ledger");
                return 2;
            };
            let mut budget = budget_arg;
            let mut prereg_result: Option<J> = None;
            if let Some(prereg_path) = &preregistration {
                if !prereg_path.is_empty() {
                    let result = extract_preregistered_budget(prereg_path, target_opt);
                    if result.get("ok").and_then(J::as_bool) != Some(true) {
                        let out = obj(vec![
                            ("ok", J::Bool(false)),
                            ("budget", J::Null),
                            ("attempts", J::Int(0)),
                            (
                                "problems",
                                result
                                    .get("problems")
                                    .cloned()
                                    .unwrap_or(J::Arr(Vec::new())),
                            ),
                            ("preregistration", result.clone()),
                        ]);
                        println!("{}", canonical_json(&out, true));
                        return 1;
                    }
                    let prereg_budget = j_int(result.get("budget")).unwrap();
                    if let Some(given) = budget {
                        if given != prereg_budget {
                            let out = obj(vec![
                                ("ok", J::Bool(false)),
                                ("budget", J::Int(given)),
                                (
                                    "problems",
                                    J::arr(vec![J::str(format!(
                                        "budget-argument-disagrees-with-preregistration:argument={given}:preregistered={prereg_budget}"
                                    ))]),
                                ),
                            ]);
                            println!("{}", canonical_json(&out, true));
                            return 1;
                        }
                    }
                    budget = Some(prereg_budget);
                    prereg_result = Some(result);
                }
            }
            let Some(budget) = budget else {
                let out = obj(vec![
                    ("ok", J::Bool(false)),
                    ("budget", J::Null),
                    ("problems", J::arr(vec![J::str("attempt_budget:missing")])),
                ]);
                println!("{}", canonical_json(&out, true));
                return 1;
            };
            let path = Path::new(&ledger_path);
            if !path.is_file() {
                let out = obj(vec![
                    ("ok", J::Bool(false)),
                    ("budget", J::Int(budget)),
                    ("attempts", J::Int(0)),
                    (
                        "problems",
                        J::arr(vec![J::str(format!("ledger-missing:{ledger_path}"))]),
                    ),
                ]);
                println!("{}", canonical_json(&out, true));
                return 1;
            }
            let text = match fs::read_to_string(path) {
                Ok(text) => text,
                Err(error) => {
                    let out = obj(vec![
                        ("ok", J::Bool(false)),
                        ("budget", J::Int(budget)),
                        ("attempts", J::Int(0)),
                        (
                            "problems",
                            J::arr(vec![J::str(format!("ledger-unreadable:{error}"))]),
                        ),
                    ]);
                    println!("{}", canonical_json(&out, true));
                    return 1;
                }
            };
            let ledger_doc = match py_json::parse(&text, ParseOptions::relaxed()) {
                Ok(doc) => doc,
                Err(error) => {
                    let out = obj(vec![
                        ("ok", J::Bool(false)),
                        ("budget", J::Int(budget)),
                        ("attempts", J::Int(0)),
                        (
                            "problems",
                            J::arr(vec![J::str(format!("ledger-unreadable:{error:?}"))]),
                        ),
                    ]);
                    println!("{}", canonical_json(&out, true));
                    return 1;
                }
            };
            let mut result = validate_budgeted_ledger(
                &ledger_doc,
                &J::Int(budget),
                &ledger_path,
                if base_dir.is_empty() {
                    None
                } else {
                    Some(base_dir.as_str())
                },
                !allow_missing_transcript,
                !no_require_failure_information,
                target_opt,
            );
            if let Some(prereg) = prereg_result {
                result.insert("preregistration", prereg);
            }
            println!("{}", canonical_json(&result, true));
            if result.get("ok").and_then(J::as_bool) == Some(true) {
                0
            } else {
                1
            }
        }
        Some("table") => {
            if write && check {
                eprintln!(
                    "attempt_budget: error: argument --check: not allowed with argument --write"
                );
                return 2;
            }
            let repo = if repo_arg.is_empty() {
                repo_root()
            } else {
                resolve_path(Path::new(&repo_arg))
            };
            let doc = match build_table(&repo) {
                Ok(doc) => doc,
                Err(error) => {
                    eprintln!("{error}");
                    return 1;
                }
            };
            let json_text = render_table_json(&doc);
            let md_text = render_table_md(&doc);
            let json_path = if json_arg.is_empty() {
                repo.join(TABLE_JSON)
            } else {
                resolve_path(Path::new(&json_arg))
            };
            let md_path = if md_arg.is_empty() {
                repo.join(TABLE_MD)
            } else {
                resolve_path(Path::new(&md_arg))
            };
            let rows_len = doc
                .get("rows")
                .and_then(J::as_arr)
                .map(|a| a.len())
                .unwrap_or(0);
            let totals = doc.get("totals").unwrap();
            if write {
                if let Some(parent) = json_path.parent() {
                    let _ = fs::create_dir_all(parent);
                }
                if let Some(parent) = md_path.parent() {
                    let _ = fs::create_dir_all(parent);
                }
                if let Err(error) = fs::write(&json_path, &json_text) {
                    eprintln!("{error}");
                    return 1;
                }
                if let Err(error) = fs::write(&md_path, &md_text) {
                    eprintln!("{error}");
                    return 1;
                }
                println!(
                    "attempt_budget_table: wrote rows={} attempts={} closes={} json={} md={}",
                    rows_len,
                    totals
                        .get("attempts_total")
                        .map(J::py_str)
                        .unwrap_or_default(),
                    totals
                        .get("closes_total")
                        .map(J::py_str)
                        .unwrap_or_default(),
                    display_path(&json_path, &repo),
                    display_path(&md_path, &repo),
                );
                return 0;
            }
            if check {
                let mut problems: Vec<String> = Vec::new();
                let json_ok = fs::read_to_string(&json_path)
                    .map(|text| text == json_text)
                    .unwrap_or(false);
                if !json_ok {
                    problems.push(display_path(&json_path, &repo));
                }
                let md_ok = fs::read_to_string(&md_path)
                    .map(|text| text == md_text)
                    .unwrap_or(false);
                if !md_ok {
                    problems.push(display_path(&md_path, &repo));
                }
                if !problems.is_empty() {
                    println!(
                        "attempt_budget_table: check=FAILED mismatch={}",
                        problems.join(",")
                    );
                    return 1;
                }
                println!(
                    "attempt_budget_table: check=ok rows={} attempts={} closes={} json={} md={}",
                    rows_len,
                    totals
                        .get("attempts_total")
                        .map(J::py_str)
                        .unwrap_or_default(),
                    totals
                        .get("closes_total")
                        .map(J::py_str)
                        .unwrap_or_default(),
                    display_path(&json_path, &repo),
                    display_path(&md_path, &repo),
                );
                return 0;
            }
            println!("attempt_budget_table: rows={rows_len} use --write or --check");
            0
        }
        _ => {
            eprintln!("attempt_budget: a subcommand is required");
            2
        }
    }
}

#[allow(dead_code)]
fn _unused_subprocess(_: SubprocessOutput) {}

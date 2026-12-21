//! Pre-execution plan contracts and resource attribution helpers
//! (T11.133.6). **Not on the verdict path.**
//!
//! This module contains only deterministic JSON builders over real inputs:
//! resource-contract disclosure, the attribution scope that explains what the
//! cooperative budgets do and do not cover, construction-method lookup from
//! committed coverage/construction records, and per-phase attribution from
//! actually measured checker stage/role timings.

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use crate::tools::coverage;
use crate::tools::json::{self, Json};

pub const EXECUTION_PLAN_SCHEMA: &str = "tekmerion.execution-plan/1";
pub const VERIFICATION_PLAN_SCHEMA: &str = "tekmerion.verification-plan/1";
pub const RESOURCE_ATTRIBUTION_SCHEMA: &str = "tekmerion.resource-attribution/1";

/// Disclose the effective resource contract and its attribution scope.
/// `jobs` and `max_attempts` are the accepted CLI values (which are validated
/// to be `1` before execution); `None` means the default single worker/attempt.
pub fn resource_contract_json(
    timeout_ms: Option<u64>,
    memory_limit_bytes: Option<u64>,
    cpu_limit_ms: Option<u64>,
    jobs: Option<u64>,
    max_attempts: Option<u64>,
) -> Json {
    let mut map = BTreeMap::new();
    map.insert(
        "timeout_ms".into(),
        timeout_ms
            .map(|n| Json::Num(n as f64))
            .unwrap_or(Json::Null),
    );
    map.insert(
        "memory_limit_bytes".into(),
        memory_limit_bytes
            .map(|n| Json::Num(n as f64))
            .unwrap_or(Json::Null),
    );
    map.insert(
        "cpu_limit_ms".into(),
        cpu_limit_ms
            .map(|n| Json::Num(n as f64))
            .unwrap_or(Json::Null),
    );
    // Plain aliases so consumers that name the contract fields without units
    // read the same real values as the *_ms / *_bytes fields.
    map.insert(
        "timeout".into(),
        timeout_ms
            .map(|n| Json::Num(n as f64))
            .unwrap_or(Json::Null),
    );
    map.insert(
        "memory_limit".into(),
        memory_limit_bytes
            .map(|n| Json::Num(n as f64))
            .unwrap_or(Json::Null),
    );
    map.insert("jobs".into(), Json::Num(jobs.unwrap_or(1) as f64));
    map.insert(
        "jobs_requested".into(),
        jobs.map(|n| Json::Num(n as f64)).unwrap_or(Json::Null),
    );
    map.insert(
        "max_attempts".into(),
        Json::Num(max_attempts.unwrap_or(1) as f64),
    );
    map.insert(
        "max_attempts_requested".into(),
        max_attempts
            .map(|n| Json::Num(n as f64))
            .unwrap_or(Json::Null),
    );
    map.insert(
        "failure_outcome".into(),
        Json::Str("resource-exhausted".to_string()),
    );
    map.insert("failure_exit_code".into(), Json::Num(8.0));
    map.insert("recoverable".into(), Json::Bool(true));
    map.insert(
        "mechanism".into(),
        Json::Str(
            "cooperative /proc/self/status VmRSS monitoring at 10 Hz + /proc/self/stat CPU time + \
             stage/role-boundary cancellation; no RLIMIT_AS wrapper"
                .to_string(),
        ),
    );
    map.insert("attribution_scope".into(), attribution_scope_json());
    let mut enforced = BTreeMap::new();
    enforced.insert("timeout".into(), Json::Bool(timeout_ms.is_some()));
    enforced.insert(
        "memory_limit".into(),
        Json::Bool(memory_limit_bytes.is_some()),
    );
    enforced.insert("cpu_limit".into(), Json::Bool(cpu_limit_ms.is_some()));
    enforced.insert("jobs".into(), Json::Num(1.0));
    enforced.insert("max_attempts".into(), Json::Num(1.0));
    enforced.insert(
        "enforced_by".into(),
        Json::Str("verify execution monitor".to_string()),
    );
    enforced.insert(
        "failure_reporting".into(),
        Json::Str(
            "structured completion report: verdict=resource-exhausted, budget flags \
             (time_exceeded/memory_exceeded/cpu_exceeded), exit code 8; recoverable with an \
             explicit rerun or a raised budget"
                .to_string(),
        ),
    );
    map.insert("enforced".into(), Json::Obj(enforced));
    Json::Obj(map)
}

/// The honest attribution scope shared by plans, events and completion reports.
pub fn attribution_scope_json() -> Json {
    Json::object([
        (
            "budget_process",
            Json::Str(
                "current tekmerion verify process (CLI + in-process worker thread)".to_string(),
            ),
        ),
        ("includes_worker_thread", Json::Bool(true)),
        (
            "worker_thread",
            Json::Str("tekmerion-verify-worker (same process/address space)".to_string()),
        ),
        ("includes_subprocesses", Json::Bool(false)),
        (
            "subprocesses_note",
            Json::Str(
                "the native verifier spawns no subprocesses; certificate stages, claim role \
                 validators and bundle checks execute in-process"
                    .to_string(),
            ),
        ),
        ("external_backends", Json::Arr(Vec::new())),
        (
            "external_backends_note",
            Json::Str(
                "native Rust checker/claim/bundle modules are linked in-process; no Python or \
                 external backend is invoked"
                    .to_string(),
            ),
        ),
        (
            "time_accounting",
            Json::Str("wall-clock elapsed of the CLI process".to_string()),
        ),
        (
            "memory_accounting",
            Json::Str(
                "process VmRSS/VmHWM from /proc/self/status; the worker thread shares the \
                 process address space"
                    .to_string(),
            ),
        ),
        (
            "cpu_accounting",
            Json::Str("process utime+stime from /proc/self/stat".to_string()),
        ),
        (
            "limitations",
            Json::Str(
                "cooperative monitoring with stage/role-boundary stops and a fail-closed grace \
                 watchdog; no RLIMIT_AS. Subprocesses (if any were ever introduced by an external \
                 backend) would not be separately attributed by this contract."
                    .to_string(),
            ),
        ),
    ])
}

/// Look up construction-method metadata for a task target from committed
/// coverage/construction records. Non-task targets have no construction method
/// and report `available=false` rather than inventing one.
pub fn construction_method_json(repo_root: &Path, target_kind: &str, target: &str) -> Json {
    if target_kind != "task" {
        return Json::object([
            ("available", Json::Bool(false)),
            ("method", Json::Null),
            ("source", Json::Null),
            (
                "note",
                Json::Str(format!(
                    "no construction-method metadata applies to {target_kind} verification; no new construction is performed"
                )),
            ),
        ]);
    }
    let rows = coverage::load_rows(repo_root).unwrap_or_default();
    let Some(row) = rows.iter().find(|row| row.task == target) else {
        return Json::object([
            ("available", Json::Bool(false)),
            ("method", Json::Null),
            ("source", Json::Null),
            (
                "note",
                Json::Str("task row not found in research/axis-a/coverage.csv".to_string()),
            ),
        ]);
    };
    let record_path = repo_root
        .join("research/axis-a/construction-records")
        .join(format!("{target}.construction.json"));
    let record_method = fs::read(&record_path)
        .ok()
        .and_then(|bytes| json::parse(&bytes).ok())
        .and_then(|value| {
            value
                .get("method")
                .and_then(Json::as_str)
                .map(str::to_string)
        });
    let method = if !row.construction.trim().is_empty() {
        Some(row.construction.clone())
    } else {
        record_method.clone()
    };
    let source = if !row.construction.trim().is_empty() {
        Some("research/axis-a/coverage.csv:construction")
    } else if record_method.is_some() {
        Some("research/axis-a/construction-records/<task>.construction.json:method")
    } else {
        None
    };
    Json::object([
        ("available", Json::Bool(method.is_some())),
        ("method", method.map(Json::Str).unwrap_or(Json::Null)),
        (
            "source",
            source
                .map(|value| Json::Str(value.to_string()))
                .unwrap_or(Json::Null),
        ),
        (
            "construction_record_present",
            Json::Bool(record_path.is_file()),
        ),
        (
            "record_method",
            record_method.map(Json::Str).unwrap_or(Json::Null),
        ),
        ("provenance", Json::Str(row.provenance.clone())),
        ("status", Json::Str(row.status.clone())),
        (
            "note",
            Json::Str(
                "construction method is the committed coverage ledger value (and/or construction \
                 record method); it is not inferred"
                    .to_string(),
            ),
        ),
    ])
}

fn json_number_like(value: Option<&Json>) -> Option<f64> {
    match value? {
        Json::Num(number) if number.is_finite() => Some(*number),
        Json::Str(text) => text
            .trim()
            .parse::<f64>()
            .ok()
            .filter(|number| number.is_finite()),
        _ => None,
    }
}

/// Construction-throughput signal from the committed marginal-cost index.
/// Only rows whose construction receipt carries a measured session footer are
/// reported as available; whole-receipt elapsed time is disclosed as such and
/// is never divided into an invented per-target cost.
pub fn construction_throughput_json(repo_root: &Path, target_kind: &str, target: &str) -> Json {
    const REL: &str = "research/axis-a/marginal-cost.json";
    let Some(doc) = fs::read(repo_root.join(REL))
        .ok()
        .and_then(|bytes| json::parse(&bytes).ok())
    else {
        return Json::object([
            ("available", Json::Bool(false)),
            ("value", Json::Null),
            ("source", Json::Str(REL.to_string())),
            (
                "reason",
                Json::Str(
                    "research/axis-a/marginal-cost.json is absent or unreadable; construction throughput withheld"
                        .to_string(),
                ),
            ),
        ]);
    };
    let rows: Vec<Json> = doc
        .get("accepted_rows")
        .and_then(Json::as_array)
        .map(|items| items.to_vec())
        .unwrap_or_default();
    let measured_rows: Vec<&Json> = rows
        .iter()
        .filter(|row| {
            row.get("construction_receipt_measured")
                .and_then(Json::as_bool)
                == Some(true)
        })
        .collect();
    let mut measured_receipts: Vec<String> = measured_rows
        .iter()
        .filter_map(|row| {
            row.get("construction_receipt")
                .and_then(Json::as_str)
                .map(str::to_string)
        })
        .collect();
    measured_receipts.sort();
    measured_receipts.dedup();
    let mut windows_json = Vec::new();
    if let Some(windows) = doc.get("windows").and_then(Json::as_array) {
        for window in windows {
            let Some(linked) = window.get("construction_linked") else {
                continue;
            };
            if linked.get("status").and_then(Json::as_str)
                != Some("measured-linked-construction-receipts")
            {
                continue;
            }
            windows_json.push(Json::object([
                ("id", window.get("id").cloned().unwrap_or(Json::Null)),
                (
                    "elapsed_s",
                    linked.get("elapsed_s").cloned().unwrap_or(Json::Null),
                ),
                (
                    "kernel_sessions",
                    linked.get("kernel_sessions").cloned().unwrap_or(Json::Null),
                ),
                (
                    "linked_rows",
                    linked.get("linked_rows").cloned().unwrap_or(Json::Null),
                ),
                (
                    "accepted_delta",
                    window.get("accepted_delta").cloned().unwrap_or(Json::Null),
                ),
                (
                    "marginal_elapsed_s_per_additional_accepted_theorem",
                    linked
                        .get("marginal_elapsed_s_per_additional_accepted_theorem")
                        .and_then(|metric| metric.get("value"))
                        .cloned()
                        .unwrap_or(Json::Null),
                ),
                (
                    "source",
                    Json::Str(format!("{REL}#windows[].construction_linked")),
                ),
            ]));
        }
    }
    let aggregate = Json::object([
        ("available", Json::Bool(!measured_rows.is_empty())),
        ("accepted_rows_total", Json::Num(rows.len() as f64)),
        (
            "accepted_rows_with_measured_construction_receipt",
            Json::Num(measured_rows.len() as f64),
        ),
        (
            "measured_construction_receipts",
            Json::Arr(measured_receipts.into_iter().map(Json::Str).collect()),
        ),
        (
            "windows_with_measured_construction_linked_receipt",
            Json::Arr(windows_json),
        ),
        (
            "source",
            Json::Str(format!("{REL}#accepted_rows,windows")),
        ),
        (
            "note",
            Json::Str(
                "counts, elapsed_s and kernel_sessions are copied from the committed marginal-cost index; elapsed_s is whole-receipt capped harness time, not isolated per-target incremental cost"
                    .to_string(),
            ),
        ),
    ]);
    if target_kind != "task" {
        let reason = format!(
            "construction throughput does not apply to {target_kind} verification: no new construction is performed"
        );
        return Json::object([
            ("available", Json::Bool(false)),
            ("value", Json::Null),
            ("source", Json::Str(REL.to_string())),
            (
                "per_target",
                Json::object([
                    ("available", Json::Bool(false)),
                    ("target", Json::Str(target.to_string())),
                    ("reason", Json::Str(reason.clone())),
                ]),
            ),
            ("aggregate", aggregate),
            ("reason", Json::Str(reason)),
        ]);
    }
    let Some(row) = rows
        .iter()
        .find(|row| row.get("task").and_then(Json::as_str) == Some(target))
    else {
        let reason = format!("task row not found in {REL}; construction throughput withheld");
        return Json::object([
            ("available", Json::Bool(false)),
            ("value", Json::Null),
            ("source", Json::Str(REL.to_string())),
            (
                "per_target",
                Json::object([
                    ("available", Json::Bool(false)),
                    ("target", Json::Str(target.to_string())),
                    ("row_present", Json::Bool(false)),
                    ("reason", Json::Str(reason.clone())),
                ]),
            ),
            ("aggregate", aggregate),
            ("reason", Json::Str(reason)),
        ]);
    };
    let measured = row
        .get("construction_receipt_measured")
        .and_then(Json::as_bool)
        == Some(true);
    let elapsed_s = json_number_like(row.get("construction_receipt_elapsed_s"));
    let per_target = match (measured, elapsed_s) {
        (true, Some(elapsed_s)) => Json::object([
            ("available", Json::Bool(true)),
            ("target", Json::Str(target.to_string())),
            ("elapsed_s", Json::Num(elapsed_s)),
            (
                "kernel_sessions",
                row.get("construction_receipt_kernel_sessions")
                    .cloned()
                    .unwrap_or(Json::Null),
            ),
            (
                "window",
                row.get("construction_receipt_window")
                    .cloned()
                    .unwrap_or(Json::Null),
            ),
            (
                "receipt",
                row.get("construction_receipt")
                    .cloned()
                    .unwrap_or(Json::Null),
            ),
            (
                "construction",
                row.get("construction")
                    .cloned()
                    .unwrap_or(Json::Null),
            ),
            (
                "method",
                row.get("construction_record_method")
                    .cloned()
                    .unwrap_or(Json::Null),
            ),
            (
                "scope",
                Json::Str(
                    "whole receipt elapsed time (capped harness sessions) copied from the committed marginal-cost index; one receipt may cover multiple accepted tasks and is not divided per task"
                        .to_string(),
                ),
            ),
        ]),
        _ => {
            let reason = if measured {
                format!(
                    "construction_receipt_elapsed_s is absent or not numeric in {REL} for this task"
                )
            } else {
                format!(
                    "task row exists in {REL} but construction_receipt_measured=false (no measured receipt footer)"
                )
            };
            Json::object([
                ("available", Json::Bool(false)),
                ("target", Json::Str(target.to_string())),
                ("row_present", Json::Bool(true)),
                ("measured", Json::Bool(measured)),
                (
                    "receipt",
                    row.get("construction_receipt")
                        .cloned()
                        .unwrap_or(Json::Null),
                ),
                ("reason", Json::Str(reason)),
            ])
        }
    };
    let available = per_target
        .get("available")
        .and_then(Json::as_bool)
        .unwrap_or(false);
    let reason = if available {
        Json::Null
    } else {
        per_target.get("reason").cloned().unwrap_or_else(|| {
            Json::Str("no measured construction throughput for this task".to_string())
        })
    };
    Json::object([
        ("available", Json::Bool(available)),
        (
            "value",
            if available {
                per_target.clone()
            } else {
                Json::Null
            },
        ),
        (
            "source",
            Json::Str(format!("{REL}#accepted_rows[task={target}]")),
        ),
        ("per_target", per_target),
        ("aggregate", aggregate),
        ("reason", reason),
    ])
}

fn record_mentions_task(record: &Json, task: &str) -> bool {
    for key in ["attempt", "obligation", "context", "task"] {
        if record
            .get(key)
            .and_then(Json::as_str)
            .is_some_and(|value| value.contains(task))
        {
            return true;
        }
    }
    for child in ["before", "observation"] {
        if record
            .get(child)
            .and_then(|value| value.get("task"))
            .and_then(Json::as_str)
            .is_some_and(|value| value == task || value.contains(task))
        {
            return true;
        }
    }
    false
}

/// Committed failure records that literally mention a task target. This is a
/// real committed source for the prior-obstruction-pattern signal; causality
/// is not inferred and non-task targets are not matched.
pub fn committed_failure_records_json(repo_root: &Path, target_kind: &str, target: &str) -> Json {
    if target_kind != "task" {
        return Json::object([
            ("available", Json::Bool(false)),
            ("source", Json::Str("research/failures".to_string())),
            (
                "reason",
                Json::Str(format!(
                    "committed failure records are keyed by task ids; {target_kind} targets are not matched"
                )),
            ),
            ("records", Json::Arr(Vec::new())),
        ]);
    }
    let Ok(records) = crate::tools::failure_explain::load_all(repo_root) else {
        return Json::object([
            ("available", Json::Bool(false)),
            ("source", Json::Str("research/failures".to_string())),
            (
                "reason",
                Json::Str("committed failure store could not be read".to_string()),
            ),
            ("records", Json::Arr(Vec::new())),
        ]);
    };
    let mut matched = Vec::new();
    let mut by_kind: BTreeMap<String, u64> = BTreeMap::new();
    for record in &records {
        if record.record_class == "link" || record.record_class == "negative-knowledge" {
            continue;
        }
        if !record_mentions_task(&record.record, target) {
            continue;
        }
        let kind = record
            .record
            .get("kind")
            .and_then(Json::as_str)
            .or_else(|| {
                record
                    .record
                    .get("outcome")
                    .and_then(|outcome| outcome.get("type"))
                    .and_then(Json::as_str)
            })
            .unwrap_or("");
        if !kind.is_empty() {
            *by_kind.entry(kind.to_string()).or_insert(0) += 1;
        }
        let relative = record
            .path
            .strip_prefix(repo_root)
            .map(|path| path.to_string_lossy().replace('\\', "/"))
            .unwrap_or_else(|_| record.path.to_string_lossy().into_owned());
        matched.push(Json::object([
            ("record_id", Json::Str(record.id.clone())),
            ("record_class", Json::Str(record.record_class.clone())),
            (
                "kind",
                if kind.is_empty() {
                    Json::Null
                } else {
                    Json::Str(kind.to_string())
                },
            ),
            ("source", Json::Str(relative)),
        ]));
    }
    matched.sort_by(|a, b| json::encode(a).cmp(&json::encode(b)));
    let available = !matched.is_empty();
    Json::object([
        ("available", Json::Bool(available)),
        ("target", Json::Str(target.to_string())),
        ("record_count", Json::Num(matched.len() as f64)),
        (
            "by_kind",
            Json::Obj(
                by_kind
                    .into_iter()
                    .map(|(kind, count)| (kind, Json::Num(count as f64)))
                    .collect(),
            ),
        ),
        ("records", Json::Arr(matched)),
        ("source", Json::Str("research/failures".to_string())),
        (
            "reason",
            if available {
                Json::Null
            } else {
                Json::Str("no committed failure record mentions this task id literally".to_string())
            },
        ),
        (
            "note",
            Json::Str(
                "literal task-id mention in committed failure records; the association is recorded, causality is not proved"
                    .to_string(),
            ),
        ),
    ])
}

/// Build the resource-attribution object for a completion report/event from
/// phase entries that carry real elapsed measurements. `phases` maps phase name
/// to measured stage/role entries. When empty, per-phase attribution is
/// explicitly unavailable with a reason.
pub fn attribution_json(
    phases: &BTreeMap<String, Vec<Json>>,
    source: Option<&str>,
    construction_method: Json,
    peak_memory_bytes: Option<u64>,
) -> Json {
    let mut phase_items = Vec::new();
    for (phase, entries) in phases {
        let total: f64 = entries
            .iter()
            .filter_map(|entry| entry.get("elapsed_ms").and_then(Json::as_f64))
            .sum();
        let available = !entries.is_empty();
        phase_items.push(Json::object([
            ("phase", Json::Str(phase.clone())),
            ("available", Json::Bool(available)),
            (
                "elapsed_ms",
                if available {
                    Json::Num((total * 1000.0).round() / 1000.0)
                } else {
                    Json::Null
                },
            ),
            (
                "source",
                source
                    .map(|value| Json::Str(value.to_string()))
                    .unwrap_or(Json::Null),
            ),
            ("entries", Json::Arr(entries.clone())),
        ]));
    }
    let per_phase_available = !phase_items.is_empty();
    Json::object([
        ("schema", Json::Str(RESOURCE_ATTRIBUTION_SCHEMA.to_string())),
        ("per_phase_available", Json::Bool(per_phase_available)),
        ("per_phase", Json::Arr(phase_items)),
        (
            "per_phase_reason",
            if per_phase_available {
                Json::Null
            } else {
                Json::Str(
                    "no per-phase elapsed measurements were recorded for this run/target kind"
                        .to_string(),
                )
            },
        ),
        (
            "per_phase_source",
            source
                .map(|value| Json::Str(value.to_string()))
                .unwrap_or(Json::Null),
        ),
        (
            "peak_memory_bytes",
            peak_memory_bytes
                .map(|n| Json::Num(n as f64))
                .unwrap_or(Json::Null),
        ),
        ("construction_method", construction_method),
        ("attribution_scope", attribution_scope_json()),
    ])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resource_contract_discloses_single_worker_and_scope() {
        let contract = resource_contract_json(Some(5000), Some(1 << 20), None, None, Some(1));
        assert_eq!(
            contract.get("timeout_ms").and_then(Json::as_f64),
            Some(5000.0)
        );
        assert_eq!(
            contract.get("memory_limit_bytes").and_then(Json::as_f64),
            Some(1048576.0)
        );
        assert_eq!(contract.get("jobs").and_then(Json::as_f64), Some(1.0));
        assert_eq!(
            contract.get("max_attempts").and_then(Json::as_f64),
            Some(1.0)
        );
        let scope = contract.get("attribution_scope").expect("scope");
        assert_eq!(
            scope.get("includes_subprocesses").and_then(Json::as_bool),
            Some(false)
        );
    }

    #[test]
    fn attribution_without_measurements_is_explicitly_unavailable() {
        let empty = BTreeMap::new();
        let attribution = attribution_json(
            &empty,
            None,
            Json::object([("available", Json::Bool(false))]),
            None,
        );
        assert_eq!(
            attribution
                .get("per_phase_available")
                .and_then(Json::as_bool),
            Some(false)
        );
        assert!(attribution
            .get("per_phase_reason")
            .and_then(Json::as_str)
            .is_some());
    }
}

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

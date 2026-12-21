//! Mathematical flight recorder completion (T11.133.8).
//!
//! Adds durable selector resolution (`latest`/`previous`), run status, bounded
//! wait polling, event slicing, `runs explain`, an honest critical-path tree and
//! idempotent equivalent-request detection/reuse explanations over the existing
//! run journal and schemas. **Not on the verdict path:** nothing here changes a
//! mathematical verdict or executes a checker; it only reads recorded state and
//! decides whether an equivalent verified request may safely reuse evidence.

use std::collections::{BTreeMap, BTreeSet};
use std::time::{Duration, Instant};

use crate::tools::diagnostics;
use crate::tools::execution_event::{
    Eta, ExecutionEvent, JournalCompleteness, Phase, Progress, Resources, RunMeta, RunPaths,
    RunStore, DEFAULT_STATE_DIR,
};
use crate::tools::json::{self, Json};
use crate::tools::observability::{
    paint_with_theme, replay_events, ErrorClass, StructuredError, Theme,
};
use crate::tools::proc;
use crate::tools::sha256;

pub const RUN_STATUS_SCHEMA: &str = "tekmerion.run-status/1";
pub const RUN_WAIT_SCHEMA: &str = "tekmerion.run-wait/1";
pub const RUN_EVENTS_SCHEMA: &str = "tekmerion.run-events/1";
pub const RUN_EXPLAIN_SCHEMA: &str = "tekmerion.run-explain/1";
pub const CRITICAL_PATH_SCHEMA: &str = "tekmerion.critical-path/1";
pub const EXECUTION_REUSE_SCHEMA: &str = "tekmerion.execution-reuse/1";
pub const REQUEST_FINGERPRINT_SCHEMA: &str = "tekmerion.request-fingerprint/1";
pub const MAX_WAIT_TIMEOUT_MS: u64 = 3_600_000;
pub const MAX_CRITICAL_PATH_NODES: usize = 128;
pub const MAX_TREE_DEPTH: usize = 8;

/// Human-only expansion mode for hierarchical execution/critical-path trees.
/// JSON/NDJSON documents and verdicts are never changed by this setting.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TreeView {
    #[default]
    Expanded,
    Compact,
    Collapsed,
}

impl TreeView {
    pub fn parse(value: &str) -> Option<TreeView> {
        match value.trim().to_ascii_lowercase().as_str() {
            "expanded" | "full" => Some(TreeView::Expanded),
            "compact" => Some(TreeView::Compact),
            "collapsed" | "collapse" => Some(TreeView::Collapsed),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            TreeView::Expanded => "expanded",
            TreeView::Compact => "compact",
            TreeView::Collapsed => "collapsed",
        }
    }

    pub fn description(self) -> &'static str {
        match self {
            TreeView::Expanded => "full bounded tree (default)",
            TreeView::Compact => {
                "collapse established-only subtrees with exact hidden counts"
            }
            TreeView::Collapsed => {
                "collapse all non-salient nodes; active, blocking, error and unknown nodes stay visible"
            }
        }
    }
}

/// Presentation-only options for the critical-path tree renderer.
#[derive(Clone, Debug)]
pub struct TreeRenderOptions {
    pub ascii: bool,
    pub view: TreeView,
    pub max_depth: usize,
    pub theme: Theme,
    pub color: bool,
    /// Explicit line width; `None` detects the terminal width per render.
    pub width: Option<usize>,
}

impl TreeRenderOptions {
    pub fn new(ascii: bool) -> Self {
        TreeRenderOptions {
            ascii,
            view: TreeView::Expanded,
            max_depth: MAX_TREE_DEPTH,
            theme: Theme::Default,
            color: false,
            width: None,
        }
    }

    pub fn with_width(mut self, width: usize) -> Self {
        self.width = Some(width.clamp(20, 240));
        self
    }

    pub fn with_view(mut self, view: TreeView) -> Self {
        self.view = view;
        self
    }

    pub fn with_max_depth(mut self, max_depth: usize) -> Self {
        self.max_depth = max_depth.clamp(1, MAX_TREE_DEPTH);
        self
    }

    pub fn with_theme(mut self, theme: Theme) -> Self {
        self.theme = theme;
        self
    }

    pub fn with_color(mut self, color: bool) -> Self {
        self.color = color;
        self
    }
}

// ---------------------------------------------------------------------------
// Errors and selector resolution
// ---------------------------------------------------------------------------

fn not_found(message: impl Into<String>, selector: &str) -> StructuredError {
    StructuredError::new(ErrorClass::NotFound, message)
        .with_recovery("list runs with `tekmerion runs list`")
        .with_detail(Json::object([
            ("reason_code", Json::Str("not-found".to_string())),
            ("selector", Json::Str(selector.to_string())),
        ]))
}

fn ambiguous(selector: &str, candidates: &[String]) -> StructuredError {
    StructuredError::new(
        ErrorClass::InvalidInput,
        format!(
            "run prefix {selector:?} is ambiguous ({} matching runs)",
            candidates.len()
        ),
    )
    .with_recovery("use a longer prefix, the exact run id, or `latest`/`previous`")
    .with_detail(Json::object([
        ("reason_code", Json::Str("ambiguous-prefix".to_string())),
        ("selector", Json::Str(selector.to_string())),
        (
            "candidates",
            Json::Arr(candidates.iter().cloned().map(Json::Str).collect()),
        ),
    ]))
}

fn internal(message: impl Into<String>) -> StructuredError {
    StructuredError::new(ErrorClass::Internal, message)
}

/// Command-safe ` --state-dir <dir>` suffix for context-derived recovery
/// commands. The default state dir is omitted; unsafe paths are refused so a
/// command is withheld rather than printed in an unusable form.
fn state_dir_recovery_suffix(store: &RunStore) -> Result<String, String> {
    let root = store.root.to_string_lossy();
    let trimmed = root.trim();
    if trimmed.is_empty() || trimmed == DEFAULT_STATE_DIR {
        return Ok(String::new());
    }
    if !diagnostics::is_safe_arg(trimmed) {
        return Err(
            "state directory path contains characters outside the command-safe set; construct the command manually"
                .to_string(),
        );
    }
    Ok(format!(" --state-dir {trimmed}"))
}

fn sorted_runs(store: &RunStore) -> Result<Vec<(RunMeta, RunPaths)>, StructuredError> {
    let mut runs = store.list_runs().map_err(internal)?;
    runs.sort_by(|a, b| {
        a.0.started_unix_ms
            .cmp(&b.0.started_unix_ms)
            .then_with(|| a.0.run_id.cmp(&b.0.run_id))
    });
    Ok(runs)
}

/// A resolved run selector where meta may be missing/corrupt; callers exposing
/// status/inspect/explain/replay report that explicitly instead of hiding it.
#[derive(Clone, Debug)]
pub struct ResolvedRun {
    pub run_id: String,
    pub meta: RunMeta,
    pub meta_status: String,
    pub meta_error: Option<String>,
    pub paths: RunPaths,
}

fn placeholder_meta(run_id: &str) -> RunMeta {
    RunMeta {
        schema: "tekmerion.run-meta/1".to_string(),
        run_id: run_id.to_string(),
        correlation_id: run_id.to_string(),
        operation: "unavailable".to_string(),
        target: "unavailable".to_string(),
        target_kind: "unknown".to_string(),
        input_digest: None,
        spec_digest: "unavailable".to_string(),
        started_unix_ms: 0,
        updated_unix_ms: 0,
        status: "corrupt".to_string(),
        verdict: None,
        exit_code: None,
        pid: 0,
        tool_version: "unknown".to_string(),
        spec: None,
        reused_from: None,
    }
}

/// Resolve a selector over every run directory (including corrupt meta) so
/// status/inspect/explain can report corruption rather than fail opaquely.
pub fn resolve_selector_lenient(
    store: &RunStore,
    selector: &str,
) -> Result<ResolvedRun, StructuredError> {
    let trimmed = selector.trim();
    if trimmed.is_empty() {
        return Err(not_found("run selector is empty", selector));
    }
    let mut entries = store.list_run_entries().map_err(internal)?;
    entries.sort_by(|a, b| {
        let a_key = (
            a.meta.as_ref().map(|m| m.started_unix_ms).unwrap_or(0),
            &a.run_id,
        );
        let b_key = (
            b.meta.as_ref().map(|m| m.started_unix_ms).unwrap_or(0),
            &b.run_id,
        );
        a_key.cmp(&b_key)
    });
    let to_resolved = |entry: &crate::tools::execution_event::RunEntry| -> ResolvedRun {
        match (&entry.meta, &entry.meta_error) {
            (Some(meta), _) => ResolvedRun {
                run_id: meta.run_id.clone(),
                meta: meta.clone(),
                meta_status: "ok".to_string(),
                meta_error: None,
                paths: entry.paths.clone(),
            },
            (None, error) => ResolvedRun {
                run_id: entry.run_id.clone(),
                meta: placeholder_meta(&entry.run_id),
                meta_status: if entry.paths.meta.exists() {
                    "corrupt".to_string()
                } else {
                    "missing".to_string()
                },
                meta_error: error.clone(),
                paths: entry.paths.clone(),
            },
        }
    };
    if trimmed == "latest" || trimmed == "previous" {
        if entries.is_empty() {
            return Err(not_found(
                format!("no runs are recorded in {}", store.root.display()),
                trimmed,
            ));
        }
        if trimmed == "latest" {
            return Ok(to_resolved(entries.last().unwrap()));
        }
        if entries.len() < 2 {
            return Err(not_found(
                "only one run is recorded; `previous` requires at least two runs",
                trimmed,
            ));
        }
        return Ok(to_resolved(&entries[entries.len() - 2]));
    }
    if let Some(found) = entries.iter().find(|entry| entry.run_id == trimmed) {
        return Ok(to_resolved(found));
    }
    let matches: Vec<&crate::tools::execution_event::RunEntry> = entries
        .iter()
        .filter(|entry| entry.run_id.starts_with(trimmed))
        .collect();
    match matches.len() {
        0 => Err(not_found(format!("run {selector:?} not found"), selector)),
        1 => Ok(to_resolved(matches[0])),
        _ => {
            let candidates: Vec<String> =
                matches.iter().map(|entry| entry.run_id.clone()).collect();
            Err(ambiguous(selector, &candidates))
        }
    }
}

/// Resolve a run selector deterministically. `latest` is the newest run by
/// `(started_unix_ms, run_id)` and `previous` is the one before it; a missing or
/// ambiguous selector fails closed instead of guessing.
pub fn resolve_selector(
    store: &RunStore,
    selector: &str,
) -> Result<(RunMeta, RunPaths), StructuredError> {
    let resolved = resolve_selector_lenient(store, selector)?;
    if resolved.meta_status != "ok" {
        let detail = resolved
            .meta_error
            .clone()
            .unwrap_or_else(|| format!("meta.json is {}", resolved.meta_status));
        return Err(internal(format!(
            "corrupt run directory {}: {detail}",
            resolved.paths.dir.display()
        )));
    }
    Ok((resolved.meta, resolved.paths))
}

/// Shared explicit record integrity fields for status/explain/events/wait.
fn insert_journal_fields(
    map: &mut BTreeMap<String, Json>,
    report: &crate::tools::execution_event::JournalReport,
) {
    let authoritative = report.is_authoritative();
    map.insert(
        "journal_status".into(),
        Json::Str(report.status.as_str().to_string()),
    );
    map.insert("journal_complete".into(), Json::Bool(report.is_complete()));
    map.insert("journal_authoritative".into(), Json::Bool(authoritative));
    map.insert("authoritative".into(), Json::Bool(authoritative));
    map.insert("meta_status".into(), Json::Str(report.meta_status.clone()));
    map.insert(
        "meta_error".into(),
        report
            .meta_error
            .clone()
            .map(Json::Str)
            .unwrap_or(Json::Null),
    );
    map.insert(
        "result_error".into(),
        report
            .result_error
            .clone()
            .map(Json::Str)
            .unwrap_or(Json::Null),
    );
    map.insert(
        "journal_issues".into(),
        Json::Arr(report.issues.iter().cloned().map(Json::Str).collect()),
    );
    map.insert(
        "complete_line_count".into(),
        Json::Num(report.complete_line_count as f64),
    );
}

/// Reconstruct a compact execution summary strictly from recorded events and
/// (when authoritative) result.json. Missing data is reported as unavailable.
pub fn reconstruct_summary(
    events: &[ExecutionEvent],
    result: Option<&Json>,
    authoritative: bool,
) -> Json {
    let mut phases: Vec<String> = Vec::new();
    let mut achievements: Vec<Json> = Vec::new();
    let mut obstructions: Vec<Json> = Vec::new();
    let mut peak_rss: Option<u64> = None;
    for event in events {
        if !phases.contains(&event.phase) {
            phases.push(event.phase.clone());
        }
        if let Some(peak) = event.resources.peak_rss_bytes {
            peak_rss = Some(peak_rss.map_or(peak, |current| current.max(peak)));
        }
        if matches!(
            event.event.as_str(),
            "discovery" | "phase.completed" | "obligation.completed"
        ) {
            achievements.push(Json::object([
                ("sequence", Json::Num(event.sequence as f64)),
                ("phase", Json::Str(event.phase.clone())),
                ("event", Json::Str(event.event.clone())),
                (
                    "detail",
                    event.detail.clone().map(Json::Str).unwrap_or(Json::Null),
                ),
                (
                    "obligation_id",
                    event
                        .obligation_id
                        .clone()
                        .map(Json::Str)
                        .unwrap_or(Json::Null),
                ),
            ]));
        }
        if event.error.is_some()
            || matches!(
                event.event.as_str(),
                "diagnostic" | "stall" | "obstruction" | "error"
            )
        {
            obstructions.push(Json::object([
                ("sequence", Json::Num(event.sequence as f64)),
                ("phase", Json::Str(event.phase.clone())),
                ("event", Json::Str(event.event.clone())),
                (
                    "code",
                    event
                        .error
                        .as_ref()
                        .map(|error| Json::Str(error.code.clone()))
                        .unwrap_or(Json::Null),
                ),
                (
                    "detail",
                    event.detail.clone().map(Json::Str).unwrap_or(Json::Null),
                ),
            ]));
        }
    }
    let recorded_verdict = result
        .and_then(|value| value.get("verdict"))
        .cloned()
        .unwrap_or(Json::Null);
    let authoritative_verdict = if authoritative {
        recorded_verdict.clone()
    } else {
        Json::Null
    };
    let mut map = BTreeMap::new();
    map.insert(
        "phases".into(),
        Json::Arr(phases.into_iter().map(Json::Str).collect()),
    );
    map.insert("achievements".into(), Json::Arr(achievements));
    map.insert("obstructions".into(), Json::Arr(obstructions));
    map.insert(
        "peak_rss_from_events_bytes".into(),
        peak_rss
            .map(|value| Json::Num(value as f64))
            .unwrap_or(Json::Null),
    );
    map.insert(
        "last_event_resources".into(),
        events
            .last()
            .map(|event| event.resources.to_json())
            .unwrap_or(Json::Null),
    );
    map.insert(
        "verdict".into(),
        Json::object([
            ("value", authoritative_verdict),
            ("recorded", recorded_verdict),
            ("authoritative", Json::Bool(authoritative)),
            (
                "source",
                Json::Str(
                    if authoritative {
                        "result.json"
                    } else {
                        "unavailable"
                    }
                    .to_string(),
                ),
            ),
        ]),
    );
    map.insert(
        "note".into(),
        Json::Str(
            "reconstructed only from recorded events.ndjson and (when authoritative) result.json; observational event successes never establish a verified verdict"
                .to_string(),
        ),
    );
    Json::Obj(map)
}

fn read_events_required(
    store: &RunStore,
    paths: &RunPaths,
) -> Result<Vec<ExecutionEvent>, StructuredError> {
    store.read_events(paths).map_err(internal)
}

fn read_result_required(
    store: &RunStore,
    paths: &RunPaths,
) -> Result<Option<Json>, StructuredError> {
    store.read_result(paths).map_err(internal)
}

// ---------------------------------------------------------------------------
// Run status
// ---------------------------------------------------------------------------

fn json_u64_or_null(value: Option<u64>) -> Json {
    value.map(|n| Json::Num(n as f64)).unwrap_or(Json::Null)
}

fn result_verdict(result: Option<&Json>) -> (Json, Json, Json) {
    let Some(result) = result else {
        return (Json::Null, Json::Null, Json::Null);
    };
    let verdict = result.get("verdict").cloned().unwrap_or(Json::Null);
    let exit_code = result.get("exit_code").cloned().unwrap_or(Json::Null);
    let outcome_class = result.get("outcome_class").cloned().unwrap_or(Json::Null);
    (verdict, exit_code, outcome_class)
}

fn result_reused_from(result: Option<&Json>, meta_reused_from: Option<&str>) -> Json {
    if let Some(result) = result {
        if let Some(value) = result.get("reused_from").filter(|value| !value.is_null()) {
            return value.clone();
        }
    }
    meta_reused_from
        .map(|id| Json::Str(id.to_string()))
        .unwrap_or(Json::Null)
}

fn last_event_phase(events: &[ExecutionEvent]) -> Option<&ExecutionEvent> {
    events.last()
}

fn event_metrics_resource_peak(events: &[ExecutionEvent]) -> Option<u64> {
    events
        .iter()
        .filter_map(|event| event.resources.peak_rss_bytes)
        .max()
}

/// Build `tekmerion.run-status/1` from recorded meta/events/result.
pub fn run_status_json(
    store: &RunStore,
    selector: &str,
    repo_root: &std::path::Path,
    include_critical_path: bool,
    since: Option<RunEventSince>,
) -> Result<Json, StructuredError> {
    let resolved = resolve_selector_lenient(store, selector)?;
    let meta = resolved.meta;
    let paths = resolved.paths;
    let report = store.journal_report(&paths);
    let all_events = report.events.clone();
    let events: Vec<ExecutionEvent> = all_events
        .iter()
        .filter(|event| since.is_none_or(|filter| event_passes_run_since(event, filter)))
        .cloned()
        .collect();
    let result = store.read_result(&paths).ok().flatten();
    let authoritative = report.is_authoritative();
    let last = last_event_phase(&events);
    let (recorded_verdict, recorded_exit, recorded_outcome) = result_verdict(result.as_ref());
    let (verdict, exit_code, outcome_class) = if authoritative {
        (
            recorded_verdict.clone(),
            recorded_exit.clone(),
            recorded_outcome.clone(),
        )
    } else {
        (Json::Null, Json::Null, Json::Null)
    };
    let journal_sha = store.journal_sha256(&paths).unwrap_or_default();
    let process_alive = if resolved.meta_status == "ok"
        && (meta.status == "running" || meta.status == "paused")
        && proc::process_liveness_supported()
    {
        Some(proc::process_alive(meta.pid))
    } else {
        None
    };
    let mut unavailable = BTreeMap::new();
    if last.is_none() {
        unavailable.insert(
            "phase".to_string(),
            "no execution events have been recorded yet".to_string(),
        );
        unavailable.insert(
            "progress".to_string(),
            "no execution events have been recorded yet".to_string(),
        );
        unavailable.insert(
            "eta".to_string(),
            "no execution events have been recorded yet".to_string(),
        );
        unavailable.insert(
            "resources".to_string(),
            "no execution events have been recorded yet".to_string(),
        );
        unavailable.insert(
            "elapsed_ms".to_string(),
            "no execution events have been recorded yet".to_string(),
        );
    }
    if result.is_none() {
        unavailable.insert(
            "verdict".to_string(),
            format!("result.json is not present yet (status={})", meta.status),
        );
        unavailable.insert(
            "exit_code".to_string(),
            format!("result.json is not present yet (status={})", meta.status),
        );
    } else if !authoritative {
        unavailable.insert(
            "verdict".to_string(),
            format!(
                "journal status is {}; recorded result is not authoritative evidence and is not reported as a verified verdict",
                report.status.as_str()
            ),
        );
        unavailable.insert(
            "exit_code".to_string(),
            format!(
                "journal status is {}; recorded exit_code is not authoritative",
                report.status.as_str()
            ),
        );
    }
    if !authoritative {
        unavailable.insert(
            "authoritative".to_string(),
            format!(
                "journal status is {} (issues: {})",
                report.status.as_str(),
                if report.issues.is_empty() {
                    "none recorded".to_string()
                } else {
                    report.issues.join("; ")
                }
            ),
        );
    }
    if process_alive.is_none() {
        unavailable.insert(
            "process_alive".to_string(),
            if !proc::process_liveness_supported() {
                "process liveness probing is unavailable on this platform".to_string()
            } else {
                "process liveness is only sampled for running/paused runs".to_string()
            },
        );
    }

    let mut map = BTreeMap::new();
    map.insert("schema".into(), Json::Str(RUN_STATUS_SCHEMA.to_string()));
    map.insert("run_id".into(), Json::Str(meta.run_id.clone()));
    map.insert(
        "correlation_id".into(),
        Json::Str(meta.correlation_id.clone()),
    );
    map.insert("operation".into(), Json::Str(meta.operation.clone()));
    map.insert("target".into(), Json::Str(meta.target.clone()));
    map.insert("target_kind".into(), Json::Str(meta.target_kind.clone()));
    map.insert("status".into(), Json::Str(meta.status.clone()));
    insert_journal_fields(&mut map, &report);
    map.insert(
        "phase".into(),
        last.map(|event| Json::Str(event.phase.clone()))
            .unwrap_or(Json::Null),
    );
    map.insert(
        "last_event".into(),
        last.map(|event| Json::Str(event.event.clone()))
            .unwrap_or(Json::Null),
    );
    map.insert(
        "last_event_sequence".into(),
        last.map(|event| Json::Num(event.sequence as f64))
            .unwrap_or(Json::Null),
    );
    map.insert("event_count".into(), Json::Num(all_events.len() as f64));
    map.insert(
        "filtered_event_count".into(),
        Json::Num(events.len() as f64),
    );
    map.insert(
        "since".into(),
        match since {
            Some(RunEventSince::Sequence(min)) => Json::Str(format!("sequence>={min}")),
            Some(RunEventSince::ElapsedMs(min)) => Json::Str(format!("elapsed_ms>={min}")),
            None => Json::Null,
        },
    );
    map.insert(
        "progress".into(),
        last.map(|event| event.progress.to_json())
            .unwrap_or(Json::Null),
    );
    map.insert(
        "eta".into(),
        last.map(|event| event.eta.to_json()).unwrap_or(Json::Null),
    );
    map.insert(
        "resources".into(),
        last.map(|event| event.resources.to_json())
            .unwrap_or(Json::Null),
    );
    map.insert(
        "elapsed_ms".into(),
        last.map(|event| Json::Num(event.elapsed_ms))
            .unwrap_or(Json::Null),
    );
    map.insert("verdict".into(), verdict);
    map.insert("recorded_verdict".into(), recorded_verdict);
    map.insert("exit_code".into(), exit_code);
    map.insert("outcome_class".into(), outcome_class);
    map.insert(
        "reused_from".into(),
        result_reused_from(result.as_ref(), meta.reused_from.as_deref()),
    );
    map.insert("result_present".into(), Json::Bool(result.is_some()));
    map.insert(
        "started_unix_ms".into(),
        Json::Num(meta.started_unix_ms as f64),
    );
    map.insert(
        "updated_unix_ms".into(),
        Json::Num(meta.updated_unix_ms as f64),
    );
    map.insert("spec_digest".into(), Json::Str(meta.spec_digest.clone()));
    map.insert(
        "input_digest".into(),
        meta.input_digest
            .clone()
            .map(Json::Str)
            .unwrap_or(Json::Null),
    );
    map.insert("pid".into(), Json::Num(meta.pid as f64));
    map.insert(
        "process_alive".into(),
        process_alive.map(Json::Bool).unwrap_or(Json::Null),
    );
    map.insert(
        "journal_path".into(),
        Json::Str(paths.events.to_string_lossy().into_owned()),
    );
    map.insert(
        "journal_sha256".into(),
        if journal_sha.is_empty() {
            Json::Null
        } else {
            Json::Str(journal_sha)
        },
    );
    map.insert(
        "reconstructed".into(),
        reconstruct_summary(&all_events, result.as_ref(), authoritative),
    );
    let can_resume = resolved.meta_status == "ok" && meta.status == "paused";
    let (resume_command, resume_reason) = if can_resume {
        match state_dir_recovery_suffix(store) {
            Ok(suffix) if diagnostics::is_safe_arg(&meta.run_id) => {
                let command = format!("tekmerion runs resume {}{suffix}", meta.run_id);
                match diagnostics::validate_recovery_command(&command) {
                    Ok(()) => (Json::Str(command), None),
                    Err(error) => (
                        Json::Null,
                        Some(format!(
                            "resume command failed CLI policy validation ({error}) and was withheld"
                        )),
                    ),
                }
            }
            Ok(_) => (
                Json::Null,
                Some("run id is not command-safe; resume command withheld".to_string()),
            ),
            Err(reason) => (Json::Null, Some(reason)),
        }
    } else {
        (
            Json::Null,
            Some(if resolved.meta_status != "ok" {
                "run metadata is missing or corrupt; resume is not offered".to_string()
            } else {
                "the run is not paused; only paused stage/role-boundary runs can resume".to_string()
            }),
        )
    };
    map.insert(
        "resume".into(),
        Json::object([
            ("supported", Json::Bool(can_resume)),
            ("command", resume_command),
            (
                "no_command_reason",
                resume_reason
                    .map(Json::Str)
                    .unwrap_or(Json::Null),
            ),
            (
                "partial_checkpoint",
                Json::Str(
                    "paused stage/role-boundary checkpoints are supported; mid-stage partial checkpointing is not supported and is never claimed"
                        .to_string(),
                ),
            ),
        ]),
    );
    let (bounded_wait_command, poll_reason) = match state_dir_recovery_suffix(store) {
        Ok(suffix) if diagnostics::is_safe_arg(&meta.run_id) => {
            let command = format!("tekmerion runs wait {} --timeout 5s{suffix}", meta.run_id);
            match diagnostics::validate_recovery_command(&command) {
                Ok(()) => (Json::Str(command), None),
                Err(error) => (
                    Json::Null,
                    Some(format!(
                        "bounded wait command failed CLI policy validation ({error}) and was withheld"
                    )),
                ),
            }
        }
        Ok(_) => (
            Json::Null,
            Some("run id is not command-safe; bounded wait command withheld".to_string()),
        ),
        Err(reason) => (Json::Null, Some(reason)),
    };
    map.insert(
        "poll".into(),
        Json::object([
            ("suggested_interval_ms", Json::Num(100.0)),
            ("bounded_wait_command", bounded_wait_command),
            (
                "no_command_reason",
                poll_reason.map(Json::Str).unwrap_or(Json::Null),
            ),
        ]),
    );
    map.insert(
        "unavailable".into(),
        Json::Obj(
            unavailable
                .into_iter()
                .map(|(key, reason)| (key, Json::Str(reason)))
                .collect(),
        ),
    );
    if include_critical_path {
        let critical = build_critical_path(
            repo_root,
            &meta,
            &paths,
            &all_events,
            if authoritative { result.as_ref() } else { None },
        );
        map.insert("critical_path".into(), critical);
    }
    Ok(Json::Obj(map))
}

// ---------------------------------------------------------------------------
// Bounded wait
// ---------------------------------------------------------------------------

pub fn parse_wait_timeout(value: &str) -> Result<u64, StructuredError> {
    let text = value.trim().to_ascii_lowercase();
    if text.is_empty() {
        return Err(StructuredError::new(
            ErrorClass::InvalidInput,
            "--timeout requires a value (e.g. 500ms or 5s)",
        ));
    }
    let (number, scale) = if let Some(prefix) = text.strip_suffix("ms") {
        (prefix, 1.0f64)
    } else if let Some(prefix) = text.strip_suffix('s') {
        (prefix, 1000.0f64)
    } else {
        (text.as_str(), 1.0f64)
    };
    let parsed: f64 = number.trim().parse().map_err(|_| {
        StructuredError::new(
            ErrorClass::InvalidInput,
            format!("invalid --timeout {value:?}; expected <ms> or <s> (e.g. 500ms, 5s)"),
        )
        .with_recovery("pass --timeout 500ms or --timeout 5s")
    })?;
    if !parsed.is_finite() || parsed < 0.0 {
        return Err(StructuredError::new(
            ErrorClass::InvalidInput,
            format!("invalid --timeout {value:?}: must be non-negative"),
        ));
    }
    let ms = (parsed * scale).round() as u64;
    if ms > MAX_WAIT_TIMEOUT_MS {
        return Err(StructuredError::new(
            ErrorClass::InvalidInput,
            format!(
                "--timeout {value:?} exceeds the bounded wait maximum of {MAX_WAIT_TIMEOUT_MS} ms"
            ),
        )
        .with_recovery(format!(
            "pass a bounded timeout <= {MAX_WAIT_TIMEOUT_MS}ms (wait never blocks indefinitely)"
        )));
    }
    Ok(ms)
}

fn terminal_status(status: &str) -> bool {
    matches!(
        status,
        "completed" | "paused" | "stopped" | "cancelled" | "canceled" | "failed"
    )
}

/// Bounded polling wait. Returns the document and a stable exit code:
/// 0 for a terminal state (completed/paused), 8 for a timeout, 7 for an
/// interrupted wait or a run whose process disappeared while still `running`.
pub fn wait_run(
    store: &RunStore,
    selector: &str,
    timeout_ms: u64,
    poll_ms: u64,
    repo_root: &std::path::Path,
    include_critical_path: bool,
) -> Result<(Json, i32), StructuredError> {
    let started = Instant::now();
    let appearance_budget = timeout_ms.min(2_000);
    let (start_meta, paths) = loop {
        match resolve_selector(store, selector) {
            Ok(found) => break found,
            Err(error)
                if error.class == ErrorClass::NotFound
                    && !matches!(selector.trim(), "latest" | "previous")
                    && (started.elapsed().as_millis() as u64) < appearance_budget =>
            {
                std::thread::sleep(Duration::from_millis(10));
            }
            Err(error) => return Err(error),
        }
    };
    let poll_interval = poll_ms.clamp(10, 500);
    let mut outcome = "timeout".to_string();
    let mut outcome_exit_code = 8i32;
    let mut meta = start_meta.clone();
    loop {
        meta = store.read_meta(&paths).map_err(internal)?;
        let alive = if (meta.status == "running" || meta.status == "paused")
            && proc::process_liveness_supported()
        {
            Some(proc::process_alive(meta.pid))
        } else {
            None
        };
        if terminal_status(&meta.status) {
            outcome = match meta.status.as_str() {
                "completed" => "completed".to_string(),
                "paused" => "paused".to_string(),
                "stopped" | "cancelled" | "canceled" => "stopped".to_string(),
                other => other.to_string(),
            };
            outcome_exit_code = match meta.status.as_str() {
                "completed" | "paused" => 0,
                _ => 7,
            };
            break;
        }
        if proc::interrupt_requested() {
            outcome = "interrupted".to_string();
            outcome_exit_code = 7;
            break;
        }
        if meta.status == "running" && alive == Some(false) {
            outcome = "stale-process".to_string();
            outcome_exit_code = 7;
            break;
        }
        let waited = started.elapsed().as_millis() as u64;
        if waited >= timeout_ms {
            outcome = "timeout".to_string();
            outcome_exit_code = 8;
            break;
        }
        let remaining = timeout_ms.saturating_sub(waited);
        let sleep_for = poll_interval.min(remaining).max(1);
        std::thread::sleep(Duration::from_millis(sleep_for));
    }
    let waited_ms = started.elapsed().as_secs_f64() * 1000.0;
    let report = store.journal_report(&paths);
    let events = report.events.clone();
    let result = store.read_result(&paths).ok().flatten();
    let authoritative = report.is_authoritative();
    let last = events.last();
    let (verdict, exit_code, outcome_class) = if authoritative {
        result_verdict(result.as_ref())
    } else {
        (Json::Null, Json::Null, Json::Null)
    };
    let process_alive = if (meta.status == "running" || meta.status == "paused")
        && proc::process_liveness_supported()
    {
        Some(proc::process_alive(meta.pid))
    } else {
        None
    };
    let mut map = BTreeMap::new();
    map.insert("schema".into(), Json::Str(RUN_WAIT_SCHEMA.to_string()));
    map.insert("run_id".into(), Json::Str(meta.run_id.clone()));
    map.insert("outcome".into(), Json::Str(outcome.clone()));
    map.insert(
        "terminal".into(),
        Json::Bool(terminal_status(&meta.status) || outcome != "timeout"),
    );
    map.insert("timed_out".into(), Json::Bool(outcome == "timeout"));
    map.insert("interrupted".into(), Json::Bool(outcome == "interrupted"));
    map.insert("timeout_ms".into(), Json::Num(timeout_ms as f64));
    map.insert(
        "waited_ms".into(),
        Json::Num((waited_ms * 1000.0).round() / 1000.0),
    );
    map.insert("poll_interval_ms".into(), Json::Num(poll_interval as f64));
    map.insert("status".into(), Json::Str(meta.status.clone()));
    insert_journal_fields(&mut map, &report);
    map.insert(
        "phase".into(),
        last.map(|event| Json::Str(event.phase.clone()))
            .unwrap_or(Json::Null),
    );
    map.insert(
        "last_event".into(),
        last.map(|event| Json::Str(event.event.clone()))
            .unwrap_or(Json::Null),
    );
    map.insert("event_count".into(), Json::Num(events.len() as f64));
    map.insert("verdict".into(), verdict);
    map.insert("exit_code".into(), exit_code);
    map.insert("outcome_class".into(), outcome_class);
    map.insert(
        "reused_from".into(),
        result_reused_from(result.as_ref(), meta.reused_from.as_deref()),
    );
    map.insert("result_present".into(), Json::Bool(result.is_some()));
    map.insert(
        "process_alive".into(),
        process_alive.map(Json::Bool).unwrap_or(Json::Null),
    );
    map.insert(
        "journal_path".into(),
        Json::Str(paths.events.to_string_lossy().into_owned()),
    );
    map.insert(
        "note".into(),
        Json::Str(
            "bounded polling over the state directory; no background process is spawned and wait never blocks beyond --timeout"
                .to_string(),
        ),
    );
    if include_critical_path {
        map.insert(
            "critical_path".into(),
            build_critical_path(
                repo_root,
                &meta,
                &paths,
                &events,
                if authoritative { result.as_ref() } else { None },
            ),
        );
    }
    Ok((Json::Obj(map), outcome_exit_code))
}

// ---------------------------------------------------------------------------
// Run events
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RunEventSince {
    Sequence(u64),
    ElapsedMs(u64),
}

pub fn parse_run_event_since(value: &str) -> Result<RunEventSince, StructuredError> {
    let text = value.trim().to_ascii_lowercase();
    if text.is_empty() {
        return Err(StructuredError::new(
            ErrorClass::InvalidInput,
            "--since requires an event sequence number or elapsed time",
        ));
    }
    let parse_u64 = |part: &str| part.parse::<u64>().ok();
    if let Some(prefix) = text.strip_suffix("ms") {
        if let Some(ms) = parse_u64(prefix) {
            return Ok(RunEventSince::ElapsedMs(ms));
        }
    }
    if let Some(prefix) = text.strip_suffix('s') {
        if let Some(seconds) = parse_u64(prefix) {
            return Ok(RunEventSince::ElapsedMs(seconds.saturating_mul(1000)));
        }
    }
    if let Some(seq) = parse_u64(&text) {
        return Ok(RunEventSince::Sequence(seq));
    }
    Err(StructuredError::new(
        ErrorClass::InvalidInput,
        format!("invalid --since {value:?}: expected a sequence number or <n>ms/<n>s elapsed time"),
    )
    .with_recovery("pass --since <sequence> (e.g. --since 3) or --since 50ms"))
}

fn event_passes_run_since(event: &ExecutionEvent, since: RunEventSince) -> bool {
    match since {
        RunEventSince::Sequence(min) => event.sequence >= min,
        RunEventSince::ElapsedMs(min) => event.elapsed_ms >= min as f64,
    }
}

pub fn run_events_json(
    store: &RunStore,
    selector: &str,
    since: Option<RunEventSince>,
) -> Result<Json, StructuredError> {
    let resolved = resolve_selector_lenient(store, selector)?;
    let meta = resolved.meta;
    let paths = resolved.paths;
    let report = store.journal_report(&paths);
    let events = report.events.clone();
    let total = events.len();
    let filtered: Vec<&ExecutionEvent> = events
        .iter()
        .filter(|event| since.is_none_or(|filter| event_passes_run_since(event, filter)))
        .collect();
    let kept: Vec<Json> = filtered.iter().map(|event| event.to_json()).collect();
    let next_sequence = filtered
        .last()
        .map(|event| event.sequence + 1)
        .or_else(|| match since {
            Some(RunEventSince::Sequence(min)) => Some(min),
            _ => events.last().map(|event| event.sequence + 1),
        })
        .unwrap_or(0);
    let last_event_id = filtered.last().map(|event| event.event_id());
    let journal_sha = store.journal_sha256(&paths).unwrap_or_default();
    let mut map = BTreeMap::new();
    map.insert("schema".into(), Json::Str(RUN_EVENTS_SCHEMA.to_string()));
    map.insert("run_id".into(), Json::Str(meta.run_id.clone()));
    map.insert("status".into(), Json::Str(meta.status.clone()));
    insert_journal_fields(&mut map, &report);
    map.insert(
        "verdict".into(),
        if report.is_authoritative() && resolved.meta_status == "ok" {
            meta.verdict.clone().map(Json::Str).unwrap_or(Json::Null)
        } else {
            Json::Null
        },
    );
    map.insert(
        "journal_path".into(),
        Json::Str(paths.events.to_string_lossy().into_owned()),
    );
    map.insert(
        "journal_sha256".into(),
        if journal_sha.is_empty() {
            Json::Null
        } else {
            Json::Str(journal_sha)
        },
    );
    map.insert("event_count".into(), Json::Num(total as f64));
    map.insert("returned_count".into(), Json::Num(kept.len() as f64));
    map.insert("next_sequence".into(), Json::Num(next_sequence as f64));
    map.insert(
        "last_event_id".into(),
        last_event_id.map(Json::Str).unwrap_or(Json::Null),
    );
    map.insert(
        "since".into(),
        match since {
            Some(RunEventSince::Sequence(min)) => Json::Str(format!("sequence>={min}")),
            Some(RunEventSince::ElapsedMs(min)) => Json::Str(format!("elapsed_ms>={min}")),
            None => Json::Null,
        },
    );
    map.insert("events".into(), Json::Arr(kept));
    Ok(Json::Obj(map))
}

// ---------------------------------------------------------------------------
// Critical path
// ---------------------------------------------------------------------------

fn node_json(
    id: &str,
    label: &str,
    kind: &str,
    state: &str,
    blocking: bool,
    parent: &str,
    source: &str,
    detail: Option<&str>,
    evidence: Option<Json>,
) -> Json {
    Json::object([
        ("id", Json::Str(id.to_string())),
        ("label", Json::Str(label.to_string())),
        ("kind", Json::Str(kind.to_string())),
        ("state", Json::Str(state.to_string())),
        ("blocking", Json::Bool(blocking)),
        ("parent", Json::Str(parent.to_string())),
        ("source", Json::Str(source.to_string())),
        (
            "detail",
            detail
                .map(|text| Json::Str(text.to_string()))
                .unwrap_or(Json::Null),
        ),
        ("evidence", evidence.unwrap_or(Json::Null)),
    ])
}

/// Identify the dependency currently blocking completion from real recorded
/// data (result/recorded dependency events/checker-stage and claim-role events
/// and, for task targets, the coverage ledger row). If no dependency data was
/// recorded the document says so explicitly instead of inventing a path.
pub fn build_critical_path(
    repo_root: &std::path::Path,
    meta: &RunMeta,
    _paths: &RunPaths,
    events: &[ExecutionEvent],
    result: Option<&Json>,
) -> Json {
    let mut nodes: Vec<Json> = Vec::new();
    let mut sources: BTreeSet<String> = BTreeSet::new();
    let root_id = "target";
    let verdict = result
        .and_then(|value| value.get("verdict"))
        .and_then(Json::as_str)
        .or(meta.verdict.as_deref());
    let root_state = if verdict == Some("verified") {
        "established"
    } else if meta.status == "running" {
        "active"
    } else {
        "pending"
    };
    nodes.push(node_json(
        root_id,
        &meta.target,
        &meta.target_kind,
        root_state,
        false,
        "",
        "meta.json + result.json",
        Some(if verdict.is_some() {
            "root target state derives from the recorded verdict"
        } else {
            "no final verdict yet; state derives from run status"
        }),
        None,
    ));

    // Dependencies: prefer the persisted result list; for running/incomplete
    // runs fall back to the dependency.resolved/dependency.changed event.
    let mut dependencies: Option<(Vec<Json>, &'static str)> = None;
    if let Some(result) = result {
        if let Some(deps) = result
            .get("dependencies")
            .or_else(|| result.get("evidence").and_then(|e| e.get("dependencies")))
            .and_then(Json::as_array)
        {
            dependencies = Some((deps.to_vec(), "result.evidence.dependencies"));
        }
    }
    if dependencies.is_none() {
        for event in events.iter().rev() {
            if event.event == "dependency.resolved" || event.event == "dependency.changed" {
                if let Some(deps) = event.metrics.get("dependencies").and_then(Json::as_array) {
                    dependencies = Some((deps.to_vec(), "events.ndjson:dependency.*"));
                    break;
                }
            }
        }
    }
    if let Some((deps, source)) = dependencies {
        sources.insert(source.to_string());
        for (index, dep) in deps.iter().enumerate() {
            let path = dep.get("path").and_then(Json::as_str).unwrap_or("");
            let role = dep
                .get("role")
                .and_then(Json::as_str)
                .unwrap_or("dependency");
            let expected = dep.get("expected_sha256").and_then(Json::as_str);
            let actual = dep.get("actual_sha256").and_then(Json::as_str);
            let exists = dep.get("exists").and_then(Json::as_bool).unwrap_or(false);
            let digest_mismatch = matches!((expected, actual), (Some(e), Some(a)) if e != a);
            let state = if exists && !digest_mismatch {
                "established"
            } else {
                "pending"
            };
            let detail = if !exists {
                "dependency file is missing"
            } else if digest_mismatch {
                "actual digest does not match the recorded expected digest"
            } else {
                "recorded dependency present with matching digest"
            };
            let id = format!("dependency:{index}:{role}:{path}");
            nodes.push(node_json(
                &id,
                &format!("{role}: {path}"),
                "dependency",
                state,
                false,
                root_id,
                source,
                Some(detail),
                Some(dep.clone()),
            ));
        }
    }

    // Checker stages from recorded phase.completed events (certificate runs).
    let mut stage_seen: BTreeSet<String> = BTreeSet::new();
    for event in events {
        if event.event != "phase.completed" {
            continue;
        }
        let Some(stage) = event.metrics.get("stage").and_then(Json::as_str) else {
            continue;
        };
        if !stage_seen.insert(stage.to_string()) {
            continue;
        }
        let outcome = event
            .metrics
            .get("outcome")
            .and_then(Json::as_str)
            .unwrap_or("unknown");
        let state = if outcome == "ok" {
            "established"
        } else {
            "pending"
        };
        sources.insert("events.ndjson:phase.completed(stage)".to_string());
        let detail = event
            .metrics
            .get("stage_detail")
            .and_then(Json::as_str)
            .map(str::to_string)
            .or_else(|| event.detail.clone());
        nodes.push(node_json(
            &format!("stage:{stage}"),
            &format!("checker stage {stage}"),
            "checker-stage",
            state,
            false,
            root_id,
            "events.ndjson:phase.completed(stage)",
            Some(if outcome == "ok" {
                "native checker stage accepted"
            } else if outcome == "refused" {
                "native checker stage refused its input"
            } else {
                "stage outcome is not ok"
            }),
            Some(Json::object([
                ("stage", Json::Str(stage.to_string())),
                ("outcome", Json::Str(outcome.to_string())),
                ("sequence", Json::Num(event.sequence as f64)),
                ("detail", detail.map(Json::Str).unwrap_or(Json::Null)),
            ])),
        ));
    }

    // Claim roles from recorded obligation events.
    let mut role_seen: BTreeSet<String> = BTreeSet::new();
    for event in events {
        if event.event != "obligation.completed" && event.event != "obligation.checked" {
            continue;
        }
        let Some(role) = event.obligation_id.as_deref() else {
            continue;
        };
        if !role_seen.insert(role.to_string()) {
            continue;
        }
        let role_state = event
            .metrics
            .get("role_state")
            .and_then(Json::as_str)
            .unwrap_or("");
        let state = if event.event == "obligation.completed" && role_state == "validated" {
            "established"
        } else {
            "pending"
        };
        sources.insert("events.ndjson:obligation.*".to_string());
        nodes.push(node_json(
            &format!("role:{role}"),
            &format!("claim role {role}"),
            "claim-role",
            state,
            false,
            root_id,
            "events.ndjson:obligation.*",
            Some(if state == "established" {
                "role validated"
            } else {
                "role not validated"
            }),
            Some(Json::object([
                ("role", Json::Str(role.to_string())),
                ("role_state", Json::Str(role_state.to_string())),
                ("sequence", Json::Num(event.sequence as f64)),
                (
                    "detail",
                    event.detail.clone().map(Json::Str).unwrap_or(Json::Null),
                ),
            ])),
        ));
    }

    // Task coverage row: real committed ledger status can be the blocking fact.
    if meta.target_kind == "task" && verdict != Some("verified") {
        if let Ok(rows) = crate::tools::coverage::load_rows(repo_root) {
            if let Some(row) = rows.iter().find(|row| row.task == meta.target) {
                let accepted = row.status.trim() == "official_accepted";
                if !accepted {
                    sources.insert("research/axis-a/coverage.csv".to_string());
                    nodes.push(node_json(
                        &format!("coverage:{}", meta.target),
                        &format!("coverage status: {}", row.status),
                        "coverage-ledger-row",
                        "pending",
                        false,
                        root_id,
                        "research/axis-a/coverage.csv",
                        Some("recorded coverage status is not official_accepted"),
                        Some(row.to_json()),
                    ));
                }
            }
        }
    }

    let total_nodes = nodes.len();
    let truncated = total_nodes > MAX_CRITICAL_PATH_NODES;
    if truncated {
        nodes.truncate(MAX_CRITICAL_PATH_NODES);
    }

    // Determine blocking dependency: first pending non-root node when the run
    // is not verified; none when the recorded verdict is verified.
    let mut blocking_id: Option<String> = None;
    if verdict != Some("verified") {
        for node in nodes.iter().skip(1) {
            if node.get("state").and_then(Json::as_str) == Some("pending") {
                if let Some(id) = node.get("id").and_then(Json::as_str) {
                    blocking_id = Some(id.to_string());
                    break;
                }
            }
        }
    }
    if let Some(blocking) = &blocking_id {
        for node in nodes.iter_mut().skip(1) {
            let is_blocking = node.get("id").and_then(Json::as_str) == Some(blocking.as_str());
            if is_blocking {
                if let Some(map) = node.as_obj_mut() {
                    map.insert("blocking".into(), Json::Bool(true));
                }
            }
        }
    }

    let has_dependency_data = nodes.len() > 1;
    let available = has_dependency_data || verdict == Some("verified");
    let reason = if available {
        None
    } else {
        Some(
            "no dependency list, checker-stage, claim-role or coverage-row data was recorded for this run; no critical path is invented"
                .to_string(),
        )
    };
    let mut map = BTreeMap::new();
    map.insert("schema".into(), Json::Str(CRITICAL_PATH_SCHEMA.to_string()));
    map.insert("available".into(), Json::Bool(available));
    map.insert("reason".into(), reason.map(Json::Str).unwrap_or(Json::Null));
    map.insert("run_id".into(), Json::Str(meta.run_id.clone()));
    map.insert("target".into(), Json::Str(meta.target.clone()));
    map.insert("target_kind".into(), Json::Str(meta.target_kind.clone()));
    map.insert("root_id".into(), Json::Str(root_id.to_string()));
    map.insert(
        "blocking_dependency".into(),
        blocking_id.clone().map(Json::Str).unwrap_or(Json::Null),
    );
    map.insert(
        "blocking_note".into(),
        Json::Str(match (&blocking_id, verdict) {
            (Some(id), _) => format!("{id} is the first recorded pending dependency/stage/role"),
            (None, Some("verified")) => "recorded verdict is verified; no dependency is blocking".to_string(),
            (None, _) => "no recorded pending dependency/stage/role; inspect diagnostics for non-dependency causes".to_string(),
        }),
    );
    map.insert("nodes".into(), Json::Arr(nodes));
    map.insert("node_count".into(), Json::Num(total_nodes as f64));
    map.insert("truncated".into(), Json::Bool(truncated));
    map.insert(
        "sources".into(),
        Json::Arr(sources.into_iter().map(Json::Str).collect()),
    );
    map.insert(
        "unavailable".into(),
        Json::object([(
            "dependencies",
            if has_dependency_data {
                Json::Null
            } else {
                Json::Str("no recorded dependency/stage/role/coverage data in this run".to_string())
            },
        )]),
    );
    map.insert(
        "provenance".into(),
        Json::Str(
            "built only from recorded meta.json, events.ndjson, result.json and (for task targets) research/axis-a/coverage.csv"
                .to_string(),
        ),
    );
    Json::Obj(map)
}

fn tree_width(opts: &TreeRenderOptions) -> usize {
    opts.width
        .unwrap_or_else(|| proc::terminal_width())
        .clamp(20, 240)
}

fn bounded_line_text(line: &str, width: usize) -> String {
    if line.chars().count() <= width {
        line.to_string()
    } else {
        let mut truncated: String = line.chars().take(width.saturating_sub(3)).collect();
        truncated.push_str("...");
        truncated
    }
}

fn push_bounded_line(out: &mut String, line: &str, width: usize) {
    out.push_str(&bounded_line_text(line, width));
    out.push('\n');
}

#[derive(Clone, Copy, Debug, Default)]
struct TreeStateCounts {
    established: usize,
    active: usize,
    pending: usize,
    other: usize,
    blocking: usize,
}

impl TreeStateCounts {
    fn add_state(&mut self, state: &str) {
        match state {
            "established" => self.established += 1,
            "active" => self.active += 1,
            "pending" => self.pending += 1,
            _ => self.other += 1,
        }
    }

    fn add_node(&mut self, node: &Json) {
        self.add_state(tree_node_state(node));
        if tree_node_blocking(node) {
            self.blocking += 1;
        }
    }

    fn merge(&mut self, other: TreeStateCounts) {
        self.established += other.established;
        self.active += other.active;
        self.pending += other.pending;
        self.other += other.other;
        self.blocking += other.blocking;
    }

    fn total(&self) -> usize {
        self.established + self.active + self.pending + self.other
    }
}

fn tree_node_state(node: &Json) -> &str {
    node.get("state")
        .and_then(Json::as_str)
        .unwrap_or("unknown")
}

fn tree_node_blocking(node: &Json) -> bool {
    node.get("blocking")
        .and_then(Json::as_bool)
        .unwrap_or(false)
}

fn tree_node_id(node: &Json) -> &str {
    node.get("id").and_then(Json::as_str).unwrap_or("")
}

fn tree_node_salient(node: &Json) -> bool {
    let state = tree_node_state(node);
    tree_node_blocking(node) || state == "active" || (state != "established" && state != "pending")
}

fn tree_subtree_salient(counts: &TreeStateCounts) -> bool {
    counts.blocking > 0 || counts.active > 0 || counts.other > 0
}

fn tree_compact_hidden(node: &Json, subtree: &TreeStateCounts) -> bool {
    tree_node_state(node) == "established"
        && !tree_node_blocking(node)
        && subtree.blocking == 0
        && subtree.established == subtree.total()
}

fn tree_counts_for(
    index: usize,
    nodes: &[Json],
    children: &BTreeMap<String, Vec<usize>>,
    memo: &mut BTreeMap<usize, TreeStateCounts>,
    stack: &mut Vec<usize>,
) -> TreeStateCounts {
    if let Some(counts) = memo.get(&index) {
        return *counts;
    }
    if stack.contains(&index) {
        let mut counts = TreeStateCounts::default();
        counts.add_node(&nodes[index]);
        return counts;
    }
    stack.push(index);
    let mut counts = TreeStateCounts::default();
    counts.add_node(&nodes[index]);
    let id = tree_node_id(&nodes[index]);
    if let Some(kids) = children.get(id) {
        for kid in kids {
            let sub = tree_counts_for(*kid, nodes, children, memo, stack);
            counts.merge(sub);
        }
    }
    stack.pop();
    memo.insert(index, counts);
    counts
}

fn tree_first_notable(
    index: usize,
    nodes: &[Json],
    children: &BTreeMap<String, Vec<usize>>,
    path: &mut Vec<usize>,
) -> Option<(String, String)> {
    let node = &nodes[index];
    if tree_node_salient(node) {
        let state = tree_node_state(node);
        let state = if tree_node_blocking(node) {
            format!("BLOCKING {state}")
        } else {
            state.to_string()
        };
        return Some((tree_node_id(node).to_string(), state));
    }
    if path.contains(&index) {
        return None;
    }
    path.push(index);
    let id = tree_node_id(node);
    let mut found = None;
    if let Some(kids) = children.get(id) {
        for kid in kids {
            if let Some(hit) = tree_first_notable(*kid, nodes, children, path) {
                found = Some(hit);
                break;
            }
        }
    }
    path.pop();
    found
}

fn tree_connector(last: bool, ascii: bool) -> (&'static str, &'static str) {
    if ascii {
        if last {
            ("`- ", "   ")
        } else {
            ("|- ", "|  ")
        }
    } else if last {
        ("└── ", "    ")
    } else {
        ("├── ", "│   ")
    }
}

fn tree_marker_code(blocking: bool, state: &str) -> &'static str {
    if blocking {
        "31"
    } else {
        match state {
            "established" => "32",
            "pending" => "33",
            "active" => "36",
            _ => "35",
        }
    }
}

fn style_tree_marker(line: &str, marker: &str, code: &str, opts: &TreeRenderOptions) -> String {
    if !opts.color || opts.theme == Theme::Monochrome {
        return line.to_string();
    }
    line.replacen(marker, &paint_with_theme(marker, code, true, opts.theme), 1)
}

#[derive(Clone, Debug)]
enum TreeEntry {
    Node(usize),
    Hidden {
        counts: TreeStateCounts,
        reason: String,
        notable: Option<(String, String)>,
    },
}

struct TreeCtx<'a> {
    opts: &'a TreeRenderOptions,
    nodes: &'a [Json],
    children: &'a BTreeMap<String, Vec<usize>>,
    memo: &'a BTreeMap<usize, TreeStateCounts>,
}

fn tree_collect_entries(ctx: &TreeCtx<'_>, kids: &[usize], depth: usize) -> Vec<TreeEntry> {
    let mut entries = Vec::new();
    let mut hidden: Option<(TreeStateCounts, String, Option<(String, String)>)> = None;
    let flush =
        |entries: &mut Vec<TreeEntry>,
         hidden: &mut Option<(TreeStateCounts, String, Option<(String, String)>)>| {
            if let Some((counts, reason, notable)) = hidden.take() {
                entries.push(TreeEntry::Hidden {
                    counts,
                    reason,
                    notable,
                });
            }
        };
    for index in kids {
        let node = &ctx.nodes[*index];
        let subtree = ctx.memo.get(index).copied().unwrap_or_else(|| {
            let mut counts = TreeStateCounts::default();
            counts.add_node(node);
            counts
        });
        let hidden_reason = if depth > ctx.opts.max_depth {
            Some(format!("beyond --tree-depth {}", ctx.opts.max_depth))
        } else {
            match ctx.opts.view {
                TreeView::Expanded => None,
                TreeView::Compact => {
                    if tree_compact_hidden(node, &subtree) {
                        Some("collapsed by --tree compact".to_string())
                    } else {
                        None
                    }
                }
                TreeView::Collapsed => {
                    if !tree_subtree_salient(&subtree) {
                        Some("collapsed by --tree collapsed".to_string())
                    } else {
                        None
                    }
                }
            }
        };
        if let Some(reason) = hidden_reason {
            let notable = if depth > ctx.opts.max_depth {
                tree_first_notable(*index, ctx.nodes, ctx.children, &mut Vec::new())
            } else {
                None
            };
            match &mut hidden {
                Some((counts, existing_reason, existing_notable)) if *existing_reason == reason => {
                    counts.merge(subtree);
                    if existing_notable.is_none() {
                        *existing_notable = notable;
                    }
                }
                _ => {
                    flush(&mut entries, &mut hidden);
                    hidden = Some((subtree, reason, notable));
                }
            }
        } else {
            flush(&mut entries, &mut hidden);
            entries.push(TreeEntry::Node(*index));
        }
    }
    flush(&mut entries, &mut hidden);
    entries
}

fn tree_hidden_summary(
    ctx: &TreeCtx<'_>,
    indent: &str,
    branch: &str,
    counts: TreeStateCounts,
    reason: &str,
    notable: &Option<(String, String)>,
) -> String {
    let mut text = format!(
        "{indent}{branch}[collapsed] {} hidden node(s) (established={} pending={} active={} other={} blocking={}) [{}]",
        counts.total(),
        counts.established,
        counts.pending,
        counts.active,
        counts.other,
        counts.blocking,
        reason
    );
    if let Some((id, state)) = notable {
        text.push_str(&format!("; notable hidden: {id} [{state}]"));
    }
    let bounded = bounded_line_text(&text, tree_width(ctx.opts));
    style_tree_marker(&bounded, "[collapsed]", "2", ctx.opts)
}

#[allow(clippy::too_many_arguments)]
fn tree_render_entries(
    ctx: &TreeCtx<'_>,
    entries: &[TreeEntry],
    indent: &str,
    depth: usize,
    out: &mut String,
    budget: &mut usize,
) {
    let total = entries.len();
    for (pos, entry) in entries.iter().enumerate() {
        let last = pos + 1 == total;
        let (branch, cont) = tree_connector(last, ctx.opts.ascii);
        if *budget == 0 {
            let mut counts = TreeStateCounts::default();
            let mut notable = None;
            for rest in &entries[pos..] {
                match rest {
                    TreeEntry::Node(index) => {
                        if let Some(value) = ctx.memo.get(index) {
                            counts.merge(*value);
                        }
                        if notable.is_none() {
                            notable = tree_first_notable(
                                *index,
                                ctx.nodes,
                                ctx.children,
                                &mut Vec::new(),
                            );
                        }
                    }
                    TreeEntry::Hidden {
                        counts: hidden_counts,
                        notable: hidden_notable,
                        ..
                    } => {
                        counts.merge(*hidden_counts);
                        if notable.is_none() {
                            notable = hidden_notable.clone();
                        }
                    }
                }
            }
            let line =
                tree_hidden_summary(ctx, indent, branch, counts, "node budget reached", &notable);
            out.push_str(&line);
            out.push('\n');
            break;
        }
        *budget -= 1;
        match entry {
            TreeEntry::Node(index) => {
                let node = &ctx.nodes[*index];
                let state = tree_node_state(node);
                let blocking = tree_node_blocking(node);
                let marker = if blocking {
                    format!("[BLOCKING {state}]")
                } else {
                    format!("[{state}]")
                };
                let label = node.get("label").and_then(Json::as_str).unwrap_or("?");
                let source = node.get("source").and_then(Json::as_str).unwrap_or("");
                let bounded = bounded_line_text(
                    &format!("{indent}{branch}{marker} {label}  (source: {source})"),
                    tree_width(ctx.opts),
                );
                let styled = style_tree_marker(
                    &bounded,
                    &marker,
                    tree_marker_code(blocking, state),
                    ctx.opts,
                );
                out.push_str(&styled);
                out.push('\n');
                let id = tree_node_id(node);
                if !id.is_empty() {
                    if let Some(kids) = ctx.children.get(id) {
                        let child_entries = tree_collect_entries(ctx, kids, depth + 1);
                        if !child_entries.is_empty() {
                            let next_indent = format!("{indent}{cont}");
                            tree_render_entries(
                                ctx,
                                &child_entries,
                                &next_indent,
                                depth + 1,
                                out,
                                budget,
                            );
                        }
                    }
                }
            }
            TreeEntry::Hidden {
                counts,
                reason,
                notable,
            } => {
                let line = tree_hidden_summary(ctx, indent, branch, *counts, reason, notable);
                out.push_str(&line);
                out.push('\n');
            }
        }
    }
}

/// Render the critical-path tree with bounded collapse/theme options.
///
/// The renderer only reads the JSON document: it never changes node states,
/// ordering, counts or the document itself. Collapsed summaries always state
/// exact hidden counts; active, blocking, error and unknown nodes are kept
/// visible (or, past an explicit depth limit, named with their state in the
/// summary) rather than silently hidden. Output is deterministic, line-capped
/// to the detected terminal width and emits zero ANSI bytes unless color is
/// explicitly enabled for a TTY under a styling theme.
pub fn render_critical_path_tree_with(doc: &Json, opts: &TreeRenderOptions) -> String {
    let mut out = String::new();
    if doc.get("schema").and_then(Json::as_str) != Some(CRITICAL_PATH_SCHEMA) {
        return out;
    }
    let available = doc
        .get("available")
        .and_then(Json::as_bool)
        .unwrap_or(false);
    let width = tree_width(opts);
    push_bounded_line(
        &mut out,
        &format!(
            "critical path (target {}):",
            doc.get("target").and_then(Json::as_str).unwrap_or("?")
        ),
        width,
    );
    if !available {
        push_bounded_line(
            &mut out,
            &format!(
                "  unavailable: {}",
                doc.get("reason")
                    .and_then(Json::as_str)
                    .unwrap_or("no recorded dependency data")
            ),
            width,
        );
        return out;
    }
    let nodes = doc
        .get("nodes")
        .and_then(Json::as_array)
        .map(|items| items.to_vec())
        .unwrap_or_default();
    let root_id = doc
        .get("root_id")
        .and_then(Json::as_str)
        .unwrap_or("target");
    let Some(root_index) = nodes.iter().position(|node| tree_node_id(node) == root_id) else {
        out.push_str("  unavailable: recorded root node is missing\n");
        return out;
    };
    let mut children: BTreeMap<String, Vec<usize>> = BTreeMap::new();
    for (index, node) in nodes.iter().enumerate() {
        if index == root_index {
            continue;
        }
        let id = tree_node_id(node);
        if id.is_empty() {
            continue;
        }
        let parent = node
            .get("parent")
            .and_then(Json::as_str)
            .filter(|parent| !parent.is_empty())
            .unwrap_or(root_id)
            .to_string();
        children.entry(parent).or_default().push(index);
    }
    let mut memo = BTreeMap::new();
    let mut stack = Vec::new();
    for index in 0..nodes.len() {
        tree_counts_for(index, &nodes, &children, &mut memo, &mut stack);
    }
    let ctx = TreeCtx {
        opts,
        nodes: &nodes,
        children: &children,
        memo: &memo,
    };
    let root = &nodes[root_index];
    let root_state = tree_node_state(root);
    let root_blocking = tree_node_blocking(root);
    let root_marker = if root_blocking {
        format!("[BLOCKING {root_state}]")
    } else {
        format!("[{root_state}]")
    };
    let root_line = bounded_line_text(
        &format!(
            "{root_marker} {}  (source: {})",
            root.get("label").and_then(Json::as_str).unwrap_or("?"),
            root.get("source").and_then(Json::as_str).unwrap_or("")
        ),
        width,
    );
    let root_line = style_tree_marker(
        &root_line,
        &root_marker,
        tree_marker_code(root_blocking, root_state),
        opts,
    );
    out.push_str(&root_line);
    out.push('\n');
    let mut budget = MAX_CRITICAL_PATH_NODES.saturating_sub(1);
    if let Some(kids) = children.get(root_id) {
        let entries = tree_collect_entries(&ctx, kids, 1);
        tree_render_entries(&ctx, &entries, "", 1, &mut out, &mut budget);
    }
    if let Some(blocking) = doc.get("blocking_dependency").and_then(Json::as_str) {
        push_bounded_line(
            &mut out,
            &format!("  blocking dependency: {blocking}"),
            width,
        );
    } else {
        push_bounded_line(&mut out, "  blocking dependency: none", width);
    }
    if doc.get("truncated").and_then(Json::as_bool) == Some(true) {
        push_bounded_line(
            &mut out,
            "  note: node list truncated to the bounded maximum",
            width,
        );
    }
    out
}

/// Render the critical-path tree with default presentation options (expanded,
/// depth 8, no color). Connectors and markers fall back to ASCII when `ascii` is
/// set; output is bounded, line-capped to the detected terminal width
/// (COLUMNS/ioctl, default 80) and contains no ANSI escape sequences.
pub fn render_critical_path_tree(doc: &Json, ascii: bool) -> String {
    render_critical_path_tree_with(doc, &TreeRenderOptions::new(ascii))
}

// ---------------------------------------------------------------------------
// Run explain
// ---------------------------------------------------------------------------

fn phase_rank(name: &str) -> usize {
    match name {
        "load_semantics" => 0,
        "resolve_dependencies" => 1,
        "construct_certificate" => 2,
        "discharge_obligations" => 3,
        "independent_verification" => 4,
        "commit_evidence" => 5,
        "finalize" => 6,
        "resume" => 7,
        "replay" => 8,
        _ => 9,
    }
}

fn build_phase_timeline(events: &[ExecutionEvent], status: &str) -> Json {
    struct PhaseStats {
        first_seq: u64,
        last_seq: u64,
        first_elapsed: f64,
        last_elapsed: f64,
        event_count: u64,
        completed: bool,
        kinds: BTreeSet<String>,
    }
    let mut phases: BTreeMap<String, PhaseStats> = BTreeMap::new();
    for event in events {
        let entry = phases
            .entry(event.phase.clone())
            .or_insert_with(|| PhaseStats {
                first_seq: event.sequence,
                last_seq: event.sequence,
                first_elapsed: event.elapsed_ms,
                last_elapsed: event.elapsed_ms,
                event_count: 0,
                completed: false,
                kinds: BTreeSet::new(),
            });
        entry.first_seq = entry.first_seq.min(event.sequence);
        entry.last_seq = entry.last_seq.max(event.sequence);
        entry.first_elapsed = entry.first_elapsed.min(event.elapsed_ms);
        entry.last_elapsed = entry.last_elapsed.max(event.elapsed_ms);
        entry.event_count += 1;
        entry.kinds.insert(event.event.clone());
        if event.event == "phase.completed"
            || event.event == "obligation.completed"
            || event.event == "verdict"
        {
            entry.completed = true;
        }
    }
    let last_phase = events.last().map(|event| event.phase.clone());
    let mut names: Vec<String> = phases.keys().cloned().collect();
    names.sort_by(|a, b| phase_rank(a).cmp(&phase_rank(b)).then_with(|| a.cmp(b)));
    let mut items = Vec::new();
    for name in names {
        let stats = &phases[&name];
        let active = status == "running" && last_phase.as_deref() == Some(name.as_str());
        let phase_status = if active {
            "active"
        } else if stats.completed {
            "completed"
        } else {
            "observed"
        };
        items.push(Json::object([
            ("phase", Json::Str(name.clone())),
            ("status", Json::Str(phase_status.to_string())),
            ("first_sequence", Json::Num(stats.first_seq as f64)),
            ("last_sequence", Json::Num(stats.last_seq as f64)),
            ("first_elapsed_ms", Json::Num(stats.first_elapsed)),
            ("last_elapsed_ms", Json::Num(stats.last_elapsed)),
            ("event_count", Json::Num(stats.event_count as f64)),
            (
                "event_kinds",
                Json::Arr(stats.kinds.iter().cloned().map(Json::Str).collect()),
            ),
        ]));
    }
    let available = !items.is_empty();
    Json::object([
        ("available", Json::Bool(available)),
        ("phases", Json::Arr(items)),
        (
            "note",
            Json::Str(if available {
                "phase timeline derives only from recorded execution events; phases with no recorded event are not listed"
                    .to_string()
            } else {
                "no execution events have been recorded for this run yet".to_string()
            }),
        ),
    ])
}

/// Build `tekmerion.run-explain/1` answering why the run reached its outcome
/// from recorded meta/events/result, with explicit unavailability reasons.
pub fn run_explain_json(
    store: &RunStore,
    selector: &str,
    repo_root: &std::path::Path,
    include_critical_path: bool,
    since: Option<RunEventSince>,
) -> Result<Json, StructuredError> {
    let resolved = resolve_selector_lenient(store, selector)?;
    let meta = resolved.meta;
    let paths = resolved.paths;
    let report = store.journal_report(&paths);
    let all_events = report.events.clone();
    let events: Vec<ExecutionEvent> = all_events
        .iter()
        .filter(|event| since.is_none_or(|filter| event_passes_run_since(event, filter)))
        .cloned()
        .collect();
    let result = store.read_result(&paths).ok().flatten();
    let authoritative = report.is_authoritative();
    let effective_result = if authoritative { result.as_ref() } else { None };
    let journal_sha = store.journal_sha256(&paths).unwrap_or_default();
    let timeline = build_phase_timeline(&events, &meta.status);

    let mut discoveries: Vec<Json> = Vec::new();
    let mut obstructions: Vec<Json> = Vec::new();
    for event in &events {
        if event.event == "discovery" {
            discoveries.push(Json::object([
                ("sequence", Json::Num(event.sequence as f64)),
                ("phase", Json::Str(event.phase.clone())),
                (
                    "detail",
                    event.detail.clone().map(Json::Str).unwrap_or(Json::Null),
                ),
                (
                    "metrics",
                    event
                        .to_json()
                        .get("metrics")
                        .cloned()
                        .unwrap_or(Json::Null),
                ),
            ]));
        }
        if event.event == "obstruction"
            || event.event == "diagnostic"
            || event.event == "stall"
            || event.error.is_some()
        {
            obstructions.push(Json::object([
                ("sequence", Json::Num(event.sequence as f64)),
                ("event", Json::Str(event.event.clone())),
                ("phase", Json::Str(event.phase.clone())),
                (
                    "detail",
                    event.detail.clone().map(Json::Str).unwrap_or(Json::Null),
                ),
                (
                    "error",
                    event
                        .error
                        .as_ref()
                        .map(|error| error.to_json())
                        .unwrap_or(Json::Null),
                ),
            ]));
        }
    }

    let mut unavailable = BTreeMap::new();
    let (recorded_verdict, recorded_exit, recorded_outcome) = result_verdict(result.as_ref());
    let (verdict, exit_code, outcome_class) = if authoritative {
        (
            recorded_verdict.clone(),
            recorded_exit.clone(),
            recorded_outcome.clone(),
        )
    } else {
        (Json::Null, Json::Null, Json::Null)
    };
    let reason_code = effective_result
        .and_then(|r| r.get("verdict_reason"))
        .and_then(|r| r.get("code"))
        .cloned()
        .unwrap_or(Json::Null);
    let reason_message = effective_result
        .and_then(|r| r.get("verdict_reason"))
        .and_then(|r| r.get("message"))
        .cloned()
        .unwrap_or(Json::Null);
    let duration_ms = effective_result
        .and_then(|r| r.get("duration_ms"))
        .cloned()
        .unwrap_or(Json::Null);
    let peak_memory_bytes = effective_result
        .and_then(|r| r.get("peak_memory_bytes"))
        .cloned()
        .unwrap_or(Json::Null);
    let result_diagnostic = effective_result
        .and_then(|r| r.get("diagnostic"))
        .cloned()
        .unwrap_or(Json::Null);
    let diagnostic_code = effective_result
        .and_then(|r| r.get("diagnostic_code"))
        .cloned()
        .unwrap_or(Json::Null);
    if result.is_none() {
        unavailable.insert(
            "verdict".to_string(),
            format!("result.json is not present yet (status={})", meta.status),
        );
        unavailable.insert(
            "reason".to_string(),
            "no final verdict reason recorded yet".to_string(),
        );
        unavailable.insert(
            "resources".to_string(),
            "no completion-report budget/peak fields recorded yet; event resource samples are listed separately"
                .to_string(),
        );
        unavailable.insert(
            "guarantees".to_string(),
            "completion-report guarantees are not available until result.json is written"
                .to_string(),
        );
        unavailable.insert(
            "next_actions".to_string(),
            "no completion report yet; use `runs wait`/`runs status` or inspect the event timeline"
                .to_string(),
        );
    } else if !authoritative {
        unavailable.insert(
            "verdict".to_string(),
            format!(
                "journal status is {}; recorded result is not authoritative evidence and is not reported as a verified verdict",
                report.status.as_str()
            ),
        );
        unavailable.insert(
            "reason".to_string(),
            format!("journal status is {}", report.status.as_str()),
        );
        unavailable.insert(
            "guarantees".to_string(),
            format!(
                "journal status is {}; completion-report guarantees are not treated as authoritative",
                report.status.as_str()
            ),
        );
    }
    if discoveries.is_empty() {
        unavailable.insert(
            "discoveries".to_string(),
            "no discovery event was recorded in this journal".to_string(),
        );
    }
    if obstructions.is_empty() {
        unavailable.insert(
            "obstructions".to_string(),
            "no obstruction/diagnostic/stall event was recorded in this journal".to_string(),
        );
    }
    let mut next_actions = effective_result
        .and_then(|r| r.get("next_actions"))
        .and_then(Json::as_array)
        .map(|items| items.to_vec())
        .unwrap_or_default();
    if next_actions.is_empty()
        && resolved.meta_status == "ok"
        && matches!(meta.status.as_str(), "paused" | "running")
    {
        let (action, command, reason) = match meta.status.as_str() {
            "paused" => {
                let (command, reason) = match state_dir_recovery_suffix(store) {
                    Ok(suffix) if diagnostics::is_safe_arg(&meta.run_id) => {
                        let command = format!("tekmerion runs resume {}{suffix}", meta.run_id);
                        match diagnostics::validate_recovery_command(&command) {
                            Ok(()) => (Some(command), None),
                            Err(error) => (
                                None,
                                Some(format!(
                                    "resume command failed CLI policy validation ({error}) and was withheld"
                                )),
                            ),
                        }
                    }
                    Ok(_) => (
                        None,
                        Some("run id is not command-safe; resume command withheld".to_string()),
                    ),
                    Err(reason) => (None, Some(reason)),
                };
                (
                    "resume",
                    command,
                    reason.unwrap_or_else(|| {
                        "the run is paused at a stage/role boundary; resume restores the recorded run"
                            .to_string()
                    }),
                )
            }
            "running" => {
                let (command, reason) = match state_dir_recovery_suffix(store) {
                    Ok(suffix) if diagnostics::is_safe_arg(&meta.run_id) => {
                        let command =
                            format!("tekmerion runs wait {} --timeout 5s{suffix}", meta.run_id);
                        match diagnostics::validate_recovery_command(&command) {
                            Ok(()) => (Some(command), None),
                            Err(error) => (
                                None,
                                Some(format!(
                                    "bounded wait command failed CLI policy validation ({error}) and was withheld"
                                )),
                            ),
                        }
                    }
                    Ok(_) => (
                        None,
                        Some(
                            "run id is not command-safe; bounded wait command withheld".to_string(),
                        ),
                    ),
                    Err(reason) => (None, Some(reason)),
                };
                (
                    "wait_for_completion",
                    command,
                    reason.unwrap_or_else(|| {
                        "the run is still running; poll its bounded status with `runs wait`"
                            .to_string()
                    }),
                )
            }
            _ => unreachable!(),
        };
        next_actions.push(Json::object([
            ("action", Json::Str(action.to_string())),
            ("command", command.map(Json::Str).unwrap_or(Json::Null)),
            ("reason", Json::Str(reason)),
        ]));
        unavailable.remove("next_actions");
    }
    if next_actions.is_empty() && effective_result.is_some() {
        unavailable.insert(
            "next_actions".to_string(),
            "the completion report recorded no next_actions".to_string(),
        );
    }
    let budget = effective_result
        .and_then(|r| r.get("budget"))
        .cloned()
        .unwrap_or(Json::Null);
    let last_resources = events
        .last()
        .map(|event| event.resources.to_json())
        .unwrap_or(Json::Null);
    let mut resources = BTreeMap::new();
    resources.insert("budget".into(), budget);
    resources.insert("peak_memory_bytes".into(), peak_memory_bytes.clone());
    resources.insert(
        "peak_rss_from_events_bytes".into(),
        json_u64_or_null(event_metrics_resource_peak(&events)),
    );
    resources.insert("last_event_resources".into(), last_resources);
    resources.insert(
        "note".into(),
        Json::Str(
            "resource values are recorded measurements; null means unavailable for this run"
                .to_string(),
        ),
    );

    let mut map = BTreeMap::new();
    map.insert("schema".into(), Json::Str(RUN_EXPLAIN_SCHEMA.to_string()));
    map.insert("run_id".into(), Json::Str(meta.run_id.clone()));
    map.insert(
        "correlation_id".into(),
        Json::Str(meta.correlation_id.clone()),
    );
    map.insert("operation".into(), Json::Str(meta.operation.clone()));
    map.insert("target".into(), Json::Str(meta.target.clone()));
    map.insert("target_kind".into(), Json::Str(meta.target_kind.clone()));
    map.insert("status".into(), Json::Str(meta.status.clone()));
    insert_journal_fields(&mut map, &report);
    map.insert("verdict".into(), verdict);
    map.insert("recorded_verdict".into(), recorded_verdict);
    map.insert(
        "reconstructed".into(),
        reconstruct_summary(&all_events, result.as_ref(), authoritative),
    );
    map.insert("verdict_reason_code".into(), reason_code);
    map.insert("verdict_reason_message".into(), reason_message);
    map.insert("exit_code".into(), exit_code);
    map.insert("outcome_class".into(), outcome_class);
    map.insert(
        "reused_from".into(),
        result_reused_from(result.as_ref(), meta.reused_from.as_deref()),
    );
    map.insert("duration_ms".into(), duration_ms);
    map.insert("peak_memory_bytes".into(), peak_memory_bytes);
    map.insert("diagnostic_code".into(), diagnostic_code);
    map.insert("phase_timeline".into(), timeline);
    map.insert(
        "events".into(),
        Json::object([
            ("count", Json::Num(events.len() as f64)),
            ("total_count", Json::Num(all_events.len() as f64)),
            (
                "since",
                match since {
                    Some(RunEventSince::Sequence(min)) => Json::Str(format!("sequence>={min}")),
                    Some(RunEventSince::ElapsedMs(min)) => Json::Str(format!("elapsed_ms>={min}")),
                    None => Json::Null,
                },
            ),
            (
                "first_sequence",
                events
                    .first()
                    .map(|event| Json::Num(event.sequence as f64))
                    .unwrap_or(Json::Null),
            ),
            (
                "last_sequence",
                events
                    .last()
                    .map(|event| Json::Num(event.sequence as f64))
                    .unwrap_or(Json::Null),
            ),
            (
                "last_event",
                events
                    .last()
                    .map(|event| Json::Str(event.event.clone()))
                    .unwrap_or(Json::Null),
            ),
            (
                "journal_path",
                Json::Str(paths.events.to_string_lossy().into_owned()),
            ),
            (
                "journal_sha256",
                if journal_sha.is_empty() {
                    Json::Null
                } else {
                    Json::Str(journal_sha)
                },
            ),
        ]),
    );
    map.insert(
        "obstructions_and_diagnostics".into(),
        Json::object([
            ("events", Json::Arr(obstructions)),
            ("result_diagnostic", result_diagnostic),
            (
                "note",
                Json::Str(
                    "event errors, diagnostic/stall/obstruction events and the completion-report diagnostic are listed as recorded; no cause is inferred beyond them"
                        .to_string(),
                ),
            ),
        ]),
    );
    map.insert("discoveries".into(), Json::object([
        ("events", Json::Arr(discoveries)),
        (
            "note",
            Json::Str(
                "discovery events record established findings reported by the run; absent events are not fabricated"
                    .to_string(),
            ),
        ),
    ]));
    map.insert("resources".into(), Json::Obj(resources));
    map.insert(
        "verdict_and_guarantees".into(),
        Json::object([
            (
                "verdict",
                effective_result
                    .and_then(|r| r.get("verdict"))
                    .cloned()
                    .unwrap_or(Json::Null),
            ),
            (
                "verdict_reason",
                effective_result
                    .and_then(|r| r.get("verdict_reason"))
                    .cloned()
                    .unwrap_or(Json::Null),
            ),
            (
                "guarantees",
                effective_result
                    .and_then(|r| r.get("guarantees"))
                    .cloned()
                    .unwrap_or(Json::Null),
            ),
            (
                "independent_checker",
                effective_result
                    .and_then(|r| r.get("independent_checker"))
                    .cloned()
                    .unwrap_or(Json::Null),
            ),
            (
                "obligations",
                effective_result
                    .and_then(|r| r.get("obligations"))
                    .cloned()
                    .unwrap_or(Json::Null),
            ),
            (
                "evidence",
                effective_result
                    .and_then(|r| r.get("evidence"))
                    .cloned()
                    .unwrap_or(Json::Null),
            ),
            (
                "execution_reuse",
                effective_result
                    .and_then(|r| r.get("execution_reuse"))
                    .cloned()
                    .unwrap_or(Json::Null),
            ),
            (
                "receipt_hash",
                effective_result
                    .and_then(|r| r.get("receipt_hash"))
                    .cloned()
                    .unwrap_or(Json::Null),
            ),
        ]),
    );
    map.insert("next_actions".into(), Json::Arr(next_actions));
    map.insert(
        "unavailable".into(),
        Json::Obj(
            unavailable
                .into_iter()
                .map(|(key, reason)| (key, Json::Str(reason)))
                .collect(),
        ),
    );
    map.insert(
        "journal_path".into(),
        Json::Str(paths.events.to_string_lossy().into_owned()),
    );
    if include_critical_path {
        map.insert(
            "critical_path".into(),
            build_critical_path(repo_root, &meta, &paths, &all_events, effective_result),
        );
    }
    Ok(Json::Obj(map))
}

// ---------------------------------------------------------------------------
// Idempotent equivalent-request detection
// ---------------------------------------------------------------------------

pub struct ReuseRequest<'a> {
    pub operation: &'a str,
    pub target: &'a str,
    pub target_kind: &'a str,
    pub input_digest: &'a str,
    pub spec: &'a Json,
    pub spec_digest: &'a str,
}

pub struct ReusableEvidence {
    pub source_run_id: String,
    pub source_meta: RunMeta,
    pub source_paths: RunPaths,
    pub result: Json,
    pub matched: Json,
    pub checks: Json,
    pub execution_avoided_ms: Option<f64>,
}

pub struct RecomputePlan {
    pub reasons: Vec<String>,
    pub differences: Vec<Json>,
    pub considered_run_id: Option<String>,
    pub equivalent_evidence_available: bool,
}

pub enum ReuseLookup {
    Running {
        run_id: String,
        pid: u32,
        status: String,
        started_unix_ms: u64,
    },
    Reusable(ReusableEvidence),
    Recompute(RecomputePlan),
}

fn validate_reusable_evidence(
    store: &RunStore,
    meta: &RunMeta,
    paths: &RunPaths,
) -> Result<(Json, Json), String> {
    let report = store.journal_report(paths);
    if report.meta_status != "ok" {
        return Err(format!(
            "journal meta is {}: {}",
            report.meta_status,
            report.meta_error.clone().unwrap_or_default()
        ));
    }
    if report.status != JournalCompleteness::Complete {
        return Err(format!(
            "journal completeness is {} ({}); incomplete or corrupt journal is not authoritative evidence",
            report.status.as_str(),
            if report.issues.is_empty() {
                "no further detail".to_string()
            } else {
                report.issues.join("; ")
            }
        ));
    }
    let result = store
        .read_result(paths)
        .map_err(|error| format!("result unreadable: {error}"))?
        .ok_or_else(|| "result.json is missing".to_string())?;
    let schema = result.get("schema").and_then(Json::as_str).unwrap_or("");
    if schema != "tekmerion.completion-report/1" {
        return Err(format!(
            "result schema is {schema:?}, expected tekmerion.completion-report/1"
        ));
    }
    if result.get("verdict").and_then(Json::as_str) != Some("verified") {
        return Err("recorded verdict is not verified".to_string());
    }
    // T11.134.2: a reused verdict may never become the source for another
    // reuse; only an independently checked run can be reused.
    if result
        .get("reused_from")
        .map(|value| !value.is_null())
        .unwrap_or(false)
    {
        return Err("source run is itself a reused verdict (reused_from recorded); only independently checked evidence may be reused".to_string());
    }
    if result.get("outcome_class").and_then(Json::as_str) == Some("REUSED") {
        return Err(
            "source run outcome_class is REUSED; only independently checked evidence may be reused"
                .to_string(),
        );
    }
    if result
        .get("execution_reuse")
        .and_then(|r| r.get("reused"))
        .and_then(Json::as_bool)
        == Some(true)
    {
        return Err("source run execution_reuse.reused=true; reused evidence cannot chain into another reuse".to_string());
    }
    if result.get("target").and_then(Json::as_str) != Some(meta.target.as_str()) {
        return Err("result target does not match meta target".to_string());
    }
    if result.get("target_kind").and_then(Json::as_str) != Some(meta.target_kind.as_str()) {
        return Err("result target_kind does not match meta target_kind".to_string());
    }
    let guarantees = result.get("guarantees");
    let independent = guarantees.and_then(|g| g.get("independent_check"));
    if independent
        .and_then(|c| c.get("performed"))
        .and_then(Json::as_bool)
        != Some(true)
    {
        return Err("independent check is not recorded as performed".to_string());
    }
    let checker_verdict = independent
        .and_then(|c| c.get("verdict"))
        .and_then(Json::as_str)
        .unwrap_or("");
    if checker_verdict.is_empty() || checker_verdict == "not-completed" {
        return Err(format!(
            "independent checker verdict is {checker_verdict:?}"
        ));
    }
    if meta.target_kind == "certificate" {
        let intact = guarantees
            .and_then(|g| g.get("evidence_integrity"))
            .and_then(|e| e.get("certificate_intact"))
            .and_then(Json::as_bool);
        if intact != Some(true) {
            return Err("certificate integrity is not recorded as intact".to_string());
        }
    }
    let persisted = result
        .get("evidence_persistence")
        .and_then(|p| p.get("persisted"))
        .and_then(Json::as_bool)
        == Some(true);
    if !persisted {
        return Err("completion report does not record persisted evidence".to_string());
    }
    let recorded_journal_sha = result
        .get("evidence_persistence")
        .and_then(|p| p.get("journal_sha256"))
        .and_then(Json::as_str)
        .unwrap_or("");
    if recorded_journal_sha.len() != 64 {
        return Err("completion report has no recorded journal sha256".to_string());
    }
    let current_journal_sha = store
        .journal_sha256(paths)
        .map_err(|error| format!("journal unreadable: {error}"))?;
    if current_journal_sha != recorded_journal_sha {
        return Err(format!(
            "journal digest mismatch (recorded {recorded_journal_sha}, current {current_journal_sha})"
        ));
    }
    let events = report.events.clone();
    let replay =
        replay_events(&events).map_err(|error| format!("journal replay failed: {error}"))?;
    let verdict_event = replay.get("verdict_event");
    let replay_verdict = verdict_event
        .and_then(|e| e.get("metrics"))
        .and_then(|m| m.get("verdict"))
        .and_then(|v| v.get("verdict"))
        .and_then(Json::as_str);
    if replay_verdict != Some("verified") {
        return Err(format!(
            "journal replay verdict is {replay_verdict:?}, expected verified"
        ));
    }
    let replay_reason = verdict_event
        .and_then(|e| e.get("metrics"))
        .and_then(|m| m.get("verdict"))
        .and_then(|v| v.get("reason_code"))
        .and_then(Json::as_str);
    let result_reason = result
        .get("verdict_reason")
        .and_then(|r| r.get("code"))
        .and_then(Json::as_str);
    if replay_reason.is_none() || replay_reason != result_reason {
        return Err(format!(
            "journal replay reason {replay_reason:?} does not match result reason {result_reason:?}"
        ));
    }
    let receipt_hash = result
        .get("receipt_hash")
        .and_then(Json::as_str)
        .unwrap_or("");
    if receipt_hash.len() != 64 || !receipt_hash.chars().all(|ch| ch.is_ascii_hexdigit()) {
        return Err("completion report receipt_hash is missing or invalid".to_string());
    }
    let recomputed_hash = compute_receipt_hash_from_json(&result);
    if recomputed_hash != receipt_hash {
        return Err(format!(
            "completion report receipt_hash does not match its canonical content (recorded {receipt_hash}, computed {recomputed_hash})"
        ));
    }
    Ok((result, replay))
}

fn spec_diff(current: &Json, previous: Option<&Json>) -> Vec<Json> {
    let mut differences = Vec::new();
    let current_keys: BTreeSet<String> = current
        .as_obj()
        .map(|map| map.keys().cloned().collect())
        .unwrap_or_default();
    let previous_map = previous.and_then(Json::as_obj);
    let mut keys = current_keys.clone();
    if let Some(previous_map) = previous_map {
        for key in previous_map.keys() {
            if key == "restarted_from" || key == "reused_from" {
                continue;
            }
            keys.insert(key.clone());
        }
    }
    for key in keys {
        let cur = current.get(&key).cloned().unwrap_or(Json::Null);
        let prev = previous_map
            .and_then(|map| map.get(&key))
            .cloned()
            .unwrap_or(Json::Null);
        if json::encode(&cur) != json::encode(&prev) {
            differences.push(Json::object([
                ("component", Json::Str(key)),
                ("current", cur),
                ("previous", prev),
            ]));
        }
    }
    differences
}

/// Look up an equivalent running or verified request. Equivalence requires
/// operation, target identity, input digest, full spec digest (options, policy,
/// semantics version, dependency digest and assumptions digest) and target kind
/// to match. Any difference fails closed to recomputation with an explanation.
pub fn lookup_reuse(store: &RunStore, request: &ReuseRequest<'_>) -> ReuseLookup {
    let runs = match sorted_runs(store) {
        Ok(runs) => runs,
        Err(error) => {
            return ReuseLookup::Recompute(RecomputePlan {
                reasons: vec![format!(
                    "state directory could not be fully read ({}); failing closed to recomputation",
                    error.message
                )],
                differences: Vec::new(),
                considered_run_id: None,
                equivalent_evidence_available: false,
            })
        }
    };
    let request_spec_encoded = json::encode(request.spec);
    let matches_identity = |meta: &RunMeta| {
        meta.operation == request.operation
            && meta.target == request.target
            && meta.target_kind == request.target_kind
            && meta.input_digest.as_deref() == Some(request.input_digest)
            && meta.spec_digest == request.spec_digest
            && meta
                .spec
                .as_ref()
                .is_some_and(|spec| json::encode(spec) == request_spec_encoded)
    };
    // Equivalent running request: never start a duplicate.
    for (meta, _paths) in runs.iter().rev() {
        if meta.status == "running" && matches_identity(meta) && proc::process_alive(meta.pid) {
            return ReuseLookup::Running {
                run_id: meta.run_id.clone(),
                pid: meta.pid,
                status: meta.status.clone(),
                started_unix_ms: meta.started_unix_ms,
            };
        }
    }

    let mut reusable: Vec<ReusableEvidence> = Vec::new();
    let mut integrity_failures: Vec<(String, String)> = Vec::new();
    for (meta, paths) in runs.iter().rev() {
        if !matches_identity(meta) {
            continue;
        }
        if meta.status != "completed" || meta.verdict.as_deref() != Some("verified") {
            continue;
        }
        match validate_reusable_evidence(store, meta, paths) {
            Ok((result, replay)) => {
                let reused_before = result
                    .get("execution_reuse")
                    .and_then(|r| r.get("reused"))
                    .and_then(Json::as_bool)
                    == Some(true);
                let execution_avoided_ms = result.get("duration_ms").and_then(Json::as_f64);
                let matched = Json::object([
                    ("operation", Json::Str(request.operation.to_string())),
                    ("target", Json::Str(request.target.to_string())),
                    ("target_kind", Json::Str(request.target_kind.to_string())),
                    ("input_digest", Json::Str(request.input_digest.to_string())),
                    ("spec_digest", Json::Str(request.spec_digest.to_string())),
                    ("spec", request.spec.clone()),
                ]);
                let checker_verdict = result
                    .get("guarantees")
                    .and_then(|g| g.get("independent_check"))
                    .and_then(|c| c.get("verdict"))
                    .and_then(Json::as_str)
                    .unwrap_or("recorded")
                    .to_string();
                let checks = Json::object([
                    (
                        "schema",
                        Json::Str("tekmerion.completion-report/1".to_string()),
                    ),
                    ("verdict_verified", Json::Bool(true)),
                    ("independent_check_performed", Json::Bool(true)),
                    ("independent_checker_verdict", Json::Str(checker_verdict)),
                    ("evidence_persistence_persisted", Json::Bool(true)),
                    ("journal_sha256_match", Json::Bool(true)),
                    ("journal_replay_consistent", Json::Bool(true)),
                    ("receipt_hash_valid", Json::Bool(true)),
                    ("source_is_prior_reuse", Json::Bool(reused_before)),
                ]);
                let _ = replay;
                reusable.push(ReusableEvidence {
                    source_run_id: meta.run_id.clone(),
                    source_meta: meta.clone(),
                    source_paths: paths.clone(),
                    result,
                    matched,
                    checks,
                    execution_avoided_ms,
                });
            }
            Err(reason) => integrity_failures.push((meta.run_id.clone(), reason)),
        }
    }
    if !reusable.is_empty() {
        // Prefer original (non-reused) evidence, then newest deterministic run.
        reusable.sort_by(|a, b| {
            let a_reused = a
                .result
                .get("execution_reuse")
                .and_then(|r| r.get("reused"))
                .and_then(Json::as_bool)
                == Some(true);
            let b_reused = b
                .result
                .get("execution_reuse")
                .and_then(|r| r.get("reused"))
                .and_then(Json::as_bool)
                == Some(true);
            a_reused
                .cmp(&b_reused)
                .then_with(|| {
                    b.source_meta
                        .started_unix_ms
                        .cmp(&a.source_meta.started_unix_ms)
                })
                .then_with(|| b.source_run_id.cmp(&a.source_run_id))
        });
        return ReuseLookup::Reusable(reusable.remove(0));
    }

    let mut reasons = Vec::new();
    let mut differences = Vec::new();
    let mut considered_run_id = None;
    // A pruned or missing reuse source is detected explicitly so reuse fails
    // closed with a reason instead of silently breaking.
    let present_ids: BTreeSet<String> = runs.iter().map(|(meta, _)| meta.run_id.clone()).collect();
    for (meta, _paths) in runs.iter() {
        if let Some(source) = &meta.reused_from {
            if !present_ids.contains(source) {
                let reason = format!(
                    "reused run {} references source run {source} which is no longer present in the state directory (pruned or removed); failing closed to recomputation",
                    meta.run_id
                );
                if !reasons.contains(&reason) {
                    reasons.push(reason);
                }
                if considered_run_id.is_none() {
                    considered_run_id = Some(source.clone());
                }
            }
        }
    }
    for (run_id, reason) in integrity_failures.iter().take(5) {
        reasons.push(format!(
            "equivalent verified run {run_id} failed evidence integrity checks ({reason}); failing closed to recomputation"
        ));
        if considered_run_id.is_none() {
            considered_run_id = Some(run_id.clone());
        }
    }
    // Find the closest prior run for this operation+target to explain differences.
    let closest = runs.iter().rev().find(|(meta, _)| {
        meta.operation == request.operation
            && meta.target == request.target
            && meta.target_kind == request.target_kind
    });
    if let Some((meta, _paths)) = closest {
        if considered_run_id.is_none() {
            considered_run_id = Some(meta.run_id.clone());
        }
        let mut meta_diffs = Vec::new();
        if meta.input_digest.as_deref() != Some(request.input_digest) {
            meta_diffs.push(Json::object([
                ("component", Json::Str("input_digest".to_string())),
                ("current", Json::Str(request.input_digest.to_string())),
                (
                    "previous",
                    meta.input_digest
                        .clone()
                        .map(Json::Str)
                        .unwrap_or(Json::Null),
                ),
            ]));
        }
        let recorded_spec_differs = meta
            .spec
            .as_ref()
            .is_none_or(|spec| json::encode(spec) != request_spec_encoded);
        if meta.spec_digest != request.spec_digest || recorded_spec_differs {
            let mut spec_changes = spec_diff(request.spec, meta.spec.as_ref());
            if spec_changes.is_empty() {
                spec_changes.push(Json::object([
                    ("component", Json::Str("spec_digest".to_string())),
                    ("current", Json::Str(request.spec_digest.to_string())),
                    ("previous", Json::Str(meta.spec_digest.clone())),
                ]));
            }
            for change in spec_changes {
                let already = meta_diffs.iter().any(|existing| {
                    existing.get("component").and_then(Json::as_str)
                        == change.get("component").and_then(Json::as_str)
                });
                if !already {
                    meta_diffs.push(change);
                }
            }
        }
        if !meta_diffs.is_empty() {
            let components: Vec<String> = meta_diffs
                .iter()
                .filter_map(|diff| diff.get("component").and_then(Json::as_str))
                .map(str::to_string)
                .collect();
            reasons.push(format!(
                "equivalent verified evidence not reused: run {} differs in {}",
                meta.run_id,
                components.join(", ")
            ));
            differences = meta_diffs;
        } else if meta.status != "completed" || meta.verdict.as_deref() != Some("verified") {
            reasons.push(format!(
                "run {} matches the request fingerprint but has status={} verdict={}; only completed verified evidence is reusable",
                meta.run_id,
                meta.status,
                meta.verdict.as_deref().unwrap_or("none")
            ));
            if let Some(difference) = meta_diffs.into_iter().next() {
                differences.push(difference);
            }
        }
    }
    if reasons.is_empty() {
        reasons.push(format!(
            "no equivalent verified evidence recorded in {} for target {}",
            store.root.display(),
            request.target
        ));
    }
    let equivalent_evidence_available = !integrity_failures.is_empty();
    ReuseLookup::Recompute(RecomputePlan {
        reasons,
        differences,
        considered_run_id,
        equivalent_evidence_available,
    })
}

/// Build the additive `execution_reuse` object for a recomputed report.
pub fn recomputed_reuse_json(plan: &RecomputePlan, forced: bool, policy: Json) -> Json {
    let mut reasons = Vec::new();
    if forced {
        reasons.push("explicit --recompute/--force requested".to_string());
    }
    reasons.extend(plan.reasons.iter().cloned());
    let reason = reasons
        .first()
        .cloned()
        .unwrap_or_else(|| "no equivalent verified evidence found".to_string());
    Json::object([
        ("schema", Json::Str(EXECUTION_REUSE_SCHEMA.to_string())),
        ("decision", Json::Str("recomputed".to_string())),
        ("reused", Json::Bool(false)),
        ("recomputed", Json::Bool(true)),
        ("recompute_requested", Json::Bool(forced)),
        ("reason", Json::Str(reason)),
        (
            "reasons",
            Json::Arr(reasons.into_iter().map(Json::Str).collect()),
        ),
        (
            "considered_run_id",
            plan.considered_run_id
                .clone()
                .map(Json::Str)
                .unwrap_or(Json::Null),
        ),
        (
            "equivalent_evidence_available",
            Json::Bool(plan.equivalent_evidence_available),
        ),
        ("source_run_id", Json::Null),
        ("reused_from", Json::Null),
        ("source_receipt_hash", Json::Null),
        ("source_journal_sha256", Json::Null),
        ("matched", Json::Null),
        ("checks", Json::Null),
        ("source_execution_ms", Json::Null),
        ("execution_avoided_ms", Json::Null),
        ("differences", Json::Arr(plan.differences.clone())),
        ("policy", policy),
        (
            "note",
            Json::Str(
                "verified evidence was not reused for the recorded reason(s); the request was recomputed fail-closed"
                    .to_string(),
            ),
        ),
    ])
}

/// Build the additive `execution_reuse` object for a reused report.
pub fn reused_reuse_json(evidence: &ReusableEvidence, policy: Json) -> Json {
    let source_receipt = evidence
        .result
        .get("receipt_hash")
        .cloned()
        .unwrap_or(Json::Null);
    let source_journal = evidence
        .result
        .get("evidence_persistence")
        .and_then(|p| p.get("journal_sha256"))
        .cloned()
        .unwrap_or(Json::Null);
    let reason = format!(
        "equivalent verified evidence from run {} matched operation, target, input digest, spec digest (options/policy/semantics/dependencies/assumptions) and passed integrity checks",
        evidence.source_run_id
    );
    Json::object([
        ("schema", Json::Str(EXECUTION_REUSE_SCHEMA.to_string())),
        ("decision", Json::Str("reused".to_string())),
        ("reused", Json::Bool(true)),
        ("recomputed", Json::Bool(false)),
        ("recompute_requested", Json::Bool(false)),
        ("reason", Json::Str(reason.clone())),
        ("reasons", Json::Arr(vec![Json::Str(reason)])),
        (
            "source_run_id",
            Json::Str(evidence.source_run_id.clone()),
        ),
        ("source_receipt_hash", source_receipt),
        ("source_journal_sha256", source_journal),
        ("matched", evidence.matched.clone()),
        ("checks", evidence.checks.clone()),
        (
            "source_execution_ms",
            evidence
                .execution_avoided_ms
                .map(Json::Num)
                .unwrap_or(Json::Null),
        ),
        (
            "execution_avoided_ms",
            evidence
                .execution_avoided_ms
                .map(Json::Num)
                .unwrap_or(Json::Null),
        ),
        ("considered_run_id", Json::Str(evidence.source_run_id.clone())),
        ("reused_from", Json::Str(evidence.source_run_id.clone())),
        ("differences", Json::Arr(Vec::new())),
        ("policy", policy),
        (
            "note",
            Json::Str(
                "execution was not repeated; the completion report carries the source evidence digests and this explanation"
                    .to_string(),
            ),
        ),
    ])
}

// ---------------------------------------------------------------------------
// Human renderers
// ---------------------------------------------------------------------------

pub fn render_status_human(doc: &Json) -> String {
    render_status_human_opts(doc, false)
}

pub fn render_status_human_opts(doc: &Json, ascii: bool) -> String {
    render_status_human_opts_with(doc, &TreeRenderOptions::new(ascii))
}

pub fn render_status_human_opts_with(doc: &Json, tree: &TreeRenderOptions) -> String {
    let mut out = String::new();
    out.push_str(&format!(
        "run {} status={} phase={} last_event={} events={}\n",
        doc.get("run_id").and_then(Json::as_str).unwrap_or("?"),
        doc.get("status").and_then(Json::as_str).unwrap_or("?"),
        doc.get("phase")
            .map(crate::tools::coverage::json_display)
            .unwrap_or_else(|| "-".to_string()),
        doc.get("last_event")
            .map(crate::tools::coverage::json_display)
            .unwrap_or_else(|| "-".to_string()),
        doc.get("event_count")
            .map(crate::tools::coverage::json_display)
            .unwrap_or_default()
    ));
    out.push_str(&format!(
        "  target={} kind={} verdict={} exit={} result_present={}\n",
        doc.get("target").and_then(Json::as_str).unwrap_or("?"),
        doc.get("target_kind").and_then(Json::as_str).unwrap_or("?"),
        doc.get("verdict")
            .map(crate::tools::coverage::json_display)
            .unwrap_or_else(|| "-".to_string()),
        doc.get("exit_code")
            .map(crate::tools::coverage::json_display)
            .unwrap_or_else(|| "-".to_string()),
        doc.get("result_present")
            .and_then(Json::as_bool)
            .unwrap_or(false)
    ));
    if let Some(id) = doc.get("reused_from").and_then(Json::as_str) {
        out.push_str(&format!("  reused_from: {id}\n"));
    }
    if let Some(progress) = doc.get("progress").filter(|v| !v.is_null()) {
        out.push_str(&format!(
            "  progress: completed={} total={} unit={} source={}\n",
            progress
                .get("completed")
                .map(crate::tools::coverage::json_display)
                .unwrap_or_else(|| "-".to_string()),
            progress
                .get("total")
                .map(crate::tools::coverage::json_display)
                .unwrap_or_else(|| "-".to_string()),
            progress.get("unit").and_then(Json::as_str).unwrap_or("?"),
            progress.get("source").and_then(Json::as_str).unwrap_or("?")
        ));
    }
    if let Some(eta) = doc.get("eta").filter(|v| !v.is_null()) {
        out.push_str(&format!(
            "  eta: point_ms={} confidence={} basis={}\n",
            eta.get("point_ms")
                .map(crate::tools::coverage::json_display)
                .unwrap_or_else(|| "-".to_string()),
            eta.get("confidence").and_then(Json::as_str).unwrap_or("?"),
            eta.get("basis").and_then(Json::as_str).unwrap_or("")
        ));
    }
    if let Some(resources) = doc.get("resources").filter(|v| !v.is_null()) {
        out.push_str(&format!(
            "  resources: rss_bytes={} peak_rss_bytes={} source={}\n",
            resources
                .get("rss_bytes")
                .map(crate::tools::coverage::json_display)
                .unwrap_or_else(|| "null".to_string()),
            resources
                .get("peak_rss_bytes")
                .map(crate::tools::coverage::json_display)
                .unwrap_or_else(|| "null".to_string()),
            resources
                .get("source")
                .and_then(Json::as_str)
                .unwrap_or("?")
        ));
    }
    if let Some(unavailable) = doc.get("unavailable").and_then(Json::as_obj) {
        for (key, reason) in unavailable {
            if let Some(reason) = reason.as_str() {
                out.push_str(&format!("  unavailable {key}: {reason}\n"));
            }
        }
    }
    if let Some(critical) = doc.get("critical_path") {
        out.push_str(&render_critical_path_tree_with(critical, tree));
    }
    out
}

pub fn render_wait_human(doc: &Json) -> String {
    render_wait_human_opts(doc, false)
}

pub fn render_wait_human_opts(doc: &Json, ascii: bool) -> String {
    render_wait_human_opts_with(doc, &TreeRenderOptions::new(ascii))
}

pub fn render_wait_human_opts_with(doc: &Json, tree: &TreeRenderOptions) -> String {
    let mut out = String::new();
    out.push_str(&format!(
        "wait {} outcome={} status={} waited_ms={} timeout_ms={}\n",
        doc.get("run_id").and_then(Json::as_str).unwrap_or("?"),
        doc.get("outcome").and_then(Json::as_str).unwrap_or("?"),
        doc.get("status").and_then(Json::as_str).unwrap_or("?"),
        doc.get("waited_ms")
            .map(crate::tools::coverage::json_display)
            .unwrap_or_default(),
        doc.get("timeout_ms")
            .map(crate::tools::coverage::json_display)
            .unwrap_or_default()
    ));
    out.push_str(&format!(
        "  verdict={} exit={} events={} phase={}\n",
        doc.get("verdict")
            .map(crate::tools::coverage::json_display)
            .unwrap_or_else(|| "-".to_string()),
        doc.get("exit_code")
            .map(crate::tools::coverage::json_display)
            .unwrap_or_else(|| "-".to_string()),
        doc.get("event_count")
            .map(crate::tools::coverage::json_display)
            .unwrap_or_default(),
        doc.get("phase")
            .map(crate::tools::coverage::json_display)
            .unwrap_or_else(|| "-".to_string())
    ));
    if let Some(critical) = doc.get("critical_path") {
        out.push_str(&render_critical_path_tree_with(critical, tree));
    }
    out
}

pub fn render_events_human(doc: &Json) -> String {
    let mut out = String::new();
    out.push_str(&format!(
        "run {} events={} returned={} since={}\n",
        doc.get("run_id").and_then(Json::as_str).unwrap_or("?"),
        doc.get("event_count")
            .map(crate::tools::coverage::json_display)
            .unwrap_or_default(),
        doc.get("returned_count")
            .map(crate::tools::coverage::json_display)
            .unwrap_or_default(),
        doc.get("since")
            .map(crate::tools::coverage::json_display)
            .unwrap_or_else(|| "all".to_string())
    ));
    if let Some(events) = doc.get("events").and_then(Json::as_array) {
        for event in events {
            out.push_str(&format!(
                "  #{} {} phase={} elapsed_ms={} detail={}\n",
                event
                    .get("sequence")
                    .map(crate::tools::coverage::json_display)
                    .unwrap_or_default(),
                event.get("event").and_then(Json::as_str).unwrap_or("?"),
                event.get("phase").and_then(Json::as_str).unwrap_or("?"),
                event
                    .get("elapsed_ms")
                    .map(crate::tools::coverage::json_display)
                    .unwrap_or_default(),
                event.get("detail").and_then(Json::as_str).unwrap_or("-")
            ));
        }
    }
    out
}

pub fn render_explain_human(doc: &Json) -> String {
    render_explain_human_opts(doc, false)
}

pub fn render_explain_human_opts(doc: &Json, ascii: bool) -> String {
    render_explain_human_opts_with(doc, &TreeRenderOptions::new(ascii))
}

pub fn render_explain_human_opts_with(doc: &Json, tree: &TreeRenderOptions) -> String {
    let mut out = String::new();
    out.push_str(&format!(
        "run {} status={} verdict={} exit={}\n",
        doc.get("run_id").and_then(Json::as_str).unwrap_or("?"),
        doc.get("status").and_then(Json::as_str).unwrap_or("?"),
        doc.get("verdict")
            .map(crate::tools::coverage::json_display)
            .unwrap_or_else(|| "-".to_string()),
        doc.get("exit_code")
            .map(crate::tools::coverage::json_display)
            .unwrap_or_else(|| "-".to_string())
    ));
    out.push_str(&format!(
        "  operation={} target={} kind={} outcome_class={}\n",
        doc.get("operation").and_then(Json::as_str).unwrap_or("?"),
        doc.get("target").and_then(Json::as_str).unwrap_or("?"),
        doc.get("target_kind").and_then(Json::as_str).unwrap_or("?"),
        doc.get("outcome_class")
            .map(crate::tools::coverage::json_display)
            .unwrap_or_else(|| "-".to_string())
    ));
    if let Some(id) = doc.get("reused_from").and_then(Json::as_str) {
        out.push_str(&format!("  reused_from: {id}\n"));
    }
    out.push_str(&format!(
        "  reason: {} — {}\n",
        doc.get("verdict_reason_code")
            .map(crate::tools::coverage::json_display)
            .unwrap_or_else(|| "-".to_string()),
        doc.get("verdict_reason_message")
            .map(crate::tools::coverage::json_display)
            .unwrap_or_else(|| "-".to_string())
    ));
    if let Some(code) = doc.get("diagnostic_code").and_then(Json::as_str) {
        out.push_str(&format!("  diagnostic_code: {code}\n"));
    }
    if let Some(timeline) = doc.get("phase_timeline") {
        out.push_str(&format!(
            "phase timeline: available={}\n",
            timeline
                .get("available")
                .and_then(Json::as_bool)
                .unwrap_or(false)
        ));
        if let Some(phases) = timeline.get("phases").and_then(Json::as_array) {
            for phase in phases {
                out.push_str(&format!(
                    "  {} [{}] events={} seq={}..{} elapsed_ms={}..{}\n",
                    phase.get("phase").and_then(Json::as_str).unwrap_or("?"),
                    phase.get("status").and_then(Json::as_str).unwrap_or("?"),
                    phase
                        .get("event_count")
                        .map(crate::tools::coverage::json_display)
                        .unwrap_or_default(),
                    phase
                        .get("first_sequence")
                        .map(crate::tools::coverage::json_display)
                        .unwrap_or_default(),
                    phase
                        .get("last_sequence")
                        .map(crate::tools::coverage::json_display)
                        .unwrap_or_default(),
                    phase
                        .get("first_elapsed_ms")
                        .map(crate::tools::coverage::json_display)
                        .unwrap_or_default(),
                    phase
                        .get("last_elapsed_ms")
                        .map(crate::tools::coverage::json_display)
                        .unwrap_or_default()
                ));
            }
        }
    }
    if let Some(obs) = doc.get("obstructions_and_diagnostics") {
        if let Some(events) = obs.get("events").and_then(Json::as_array) {
            out.push_str(&format!("obstructions/diagnostics: {}\n", events.len()));
            for item in events {
                out.push_str(&format!(
                    "  #{} {} {} {}\n",
                    item.get("sequence")
                        .map(crate::tools::coverage::json_display)
                        .unwrap_or_default(),
                    item.get("event").and_then(Json::as_str).unwrap_or("?"),
                    item.get("phase").and_then(Json::as_str).unwrap_or("?"),
                    item.get("detail").and_then(Json::as_str).unwrap_or("-")
                ));
            }
        }
    }
    if let Some(discoveries) = doc
        .get("discoveries")
        .and_then(|d| d.get("events"))
        .and_then(Json::as_array)
    {
        out.push_str(&format!("discoveries: {}\n", discoveries.len()));
        for item in discoveries {
            out.push_str(&format!(
                "  #{} {} {}\n",
                item.get("sequence")
                    .map(crate::tools::coverage::json_display)
                    .unwrap_or_default(),
                item.get("phase").and_then(Json::as_str).unwrap_or("?"),
                item.get("detail").and_then(Json::as_str).unwrap_or("-")
            ));
        }
    }
    if let Some(resources) = doc.get("resources") {
        out.push_str(&format!(
            "resources: peak_memory_bytes={} peak_rss_from_events_bytes={}\n",
            resources
                .get("peak_memory_bytes")
                .map(crate::tools::coverage::json_display)
                .unwrap_or_else(|| "null".to_string()),
            resources
                .get("peak_rss_from_events_bytes")
                .map(crate::tools::coverage::json_display)
                .unwrap_or_else(|| "null".to_string())
        ));
    }
    if let Some(actions) = doc.get("next_actions").and_then(Json::as_array) {
        if actions.is_empty() {
            out.push_str("next_actions: none recorded\n");
        } else {
            out.push_str("next_actions:\n");
            for action in actions {
                out.push_str(&format!(
                    "  - {}: {} ({})\n",
                    action.get("action").and_then(Json::as_str).unwrap_or("?"),
                    action.get("reason").and_then(Json::as_str).unwrap_or(""),
                    action
                        .get("command")
                        .and_then(Json::as_str)
                        .unwrap_or("no command")
                ));
            }
        }
    }
    if let Some(unavailable) = doc.get("unavailable").and_then(Json::as_obj) {
        for (key, reason) in unavailable {
            if let Some(reason) = reason.as_str() {
                out.push_str(&format!("unavailable {key}: {reason}\n"));
            }
        }
    }
    if let Some(critical) = doc.get("critical_path") {
        out.push_str(&render_critical_path_tree_with(critical, tree));
    }
    out
}

// ---------------------------------------------------------------------------
// Lightweight event constructors used by the reuse path and journal extension
// ---------------------------------------------------------------------------

#[allow(clippy::too_many_arguments)]
pub fn make_event(
    run_id: &str,
    correlation_id: &str,
    sequence: u64,
    event: &str,
    phase: Phase,
    target: Option<String>,
    elapsed_ms: f64,
    detail: Option<String>,
    metrics: BTreeMap<String, Json>,
    error: Option<crate::tools::execution_event::EventError>,
    resources: Resources,
) -> ExecutionEvent {
    ExecutionEvent {
        schema_version: crate::tools::execution_event::EXECUTION_EVENT_SCHEMA_VERSION,
        event: event.to_string(),
        run_id: run_id.to_string(),
        correlation_id: correlation_id.to_string(),
        sequence,
        phase: phase.as_str().to_string(),
        obligation_id: None,
        target,
        elapsed_ms: (elapsed_ms * 1000.0).round() / 1000.0,
        progress: Progress::unavailable("reuse"),
        eta: Eta::unavailable("reuse decision"),
        resources,
        metrics,
        error,
        detail,
    }
}

/// Recompute a completion-report style receipt hash: SHA-256 of canonical JSON
/// with `receipt_hash` removed. Used for the reused report after updating its
/// run identity/journal fields.
pub fn compute_receipt_hash_from_json(report: &Json) -> String {
    let mut map = match report.clone() {
        Json::Obj(map) => map,
        _ => BTreeMap::new(),
    };
    map.remove("receipt_hash");
    let encoded = json::encode(&Json::Obj(map));
    sha256::hex(encoded.as_bytes())
}

//! Typed, schema-versioned execution events and the streaming NDJSON run
//! journal (T11.130.1/T11.130.2).
//!
//! Every field in an event comes from an executed phase or a real measurement.
//! Fields the native Rust process cannot supply are explicit `null` (and carry
//! a reason in `resources.note` / `metrics`): for example, OCaml live heap is
//! not applicable to a Rust CLI process, while process RSS and `VmHWM` are read
//! from `/proc/self/status`.
//!
//! **Not on the verdict path.** The execution event stream is observability:
//! the independent checker's verdict is computed from certificate bytes alone.

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use crate::tools::json::{self, Json};
use crate::tools::sha256;

pub const EXECUTION_EVENT_SCHEMA: &str = "tekmerion.execution-event/1";
pub const EXECUTION_EVENT_SCHEMA_VERSION: u64 = 1;
pub const EXECUTION_EVENT_SCHEMA_PATH: &str = "schemas/tekmerion.execution-event.v1.json";
pub const DEFAULT_STATE_DIR: &str = ".bench/tekmerion-runs";
pub const STATE_DIR_ENV: &str = "TEKMERION_STATE_DIR";
pub const EVENT_QUEUE_CAPACITY: usize = 256;
pub const JOURNAL_FILE: &str = "events.ndjson";
pub const META_FILE: &str = "meta.json";
pub const RESULT_FILE: &str = "result.json";
pub const RENDER_LOG_FILE: &str = "render.log";
pub const LOG_FILE: &str = "process.log";

/// Bounded retention: the state directory is capped by run count and total run
/// artifact bytes. Both limits are configurable per invocation via environment
/// variables (or the `runs prune --retain/--max-bytes` flags). Active (running
/// or paused) runs, the newest run and any run referenced as a reuse source are
/// never pruned; if only protected runs remain, the bound is reported as
/// exceeded rather than destroying them.
pub const RETENTION_RUNS_ENV: &str = "TEKMERION_RUN_RETENTION";
pub const RETENTION_BYTES_ENV: &str = "TEKMERION_RUN_RETENTION_BYTES";
pub const DEFAULT_MAX_RETAINED_RUNS: usize = 128;
pub const DEFAULT_MAX_RETAINED_BYTES: u64 = 256 * 1024 * 1024;

/// Per-journal and per-result byte bounds. A journal append that would exceed
/// the bound fails closed with an explicit error instead of growing without
/// limit; the default (16 MiB) is far above a normal verification journal.
pub const JOURNAL_MAX_BYTES_ENV: &str = "TEKMERION_JOURNAL_MAX_BYTES";
pub const RESULT_MAX_BYTES_ENV: &str = "TEKMERION_RESULT_MAX_BYTES";
pub const DEFAULT_MAX_JOURNAL_BYTES: u64 = 16 * 1024 * 1024;
pub const DEFAULT_MAX_RESULT_BYTES: u64 = 16 * 1024 * 1024;

/// Execution phases used by the live interface. The six proof phases are the
/// ones named by T11.130.1; `finalize`, `replay` and `resume` are lifecycle
/// phases for journal operations and never pretend to be proof work.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Phase {
    LoadSemantics,
    ResolveDependencies,
    ConstructCertificate,
    DischargeObligations,
    IndependentVerification,
    CommitEvidence,
    Finalize,
    Replay,
    Resume,
}

impl Phase {
    pub const ALL_PROOF: [Phase; 6] = [
        Phase::LoadSemantics,
        Phase::ResolveDependencies,
        Phase::ConstructCertificate,
        Phase::DischargeObligations,
        Phase::IndependentVerification,
        Phase::CommitEvidence,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Phase::LoadSemantics => "load_semantics",
            Phase::ResolveDependencies => "resolve_dependencies",
            Phase::ConstructCertificate => "construct_certificate",
            Phase::DischargeObligations => "discharge_obligations",
            Phase::IndependentVerification => "independent_verification",
            Phase::CommitEvidence => "commit_evidence",
            Phase::Finalize => "finalize",
            Phase::Replay => "replay",
            Phase::Resume => "resume",
        }
    }

    pub fn parse(value: &str) -> Option<Phase> {
        match value.trim().to_ascii_lowercase().as_str() {
            "load_semantics" => Some(Phase::LoadSemantics),
            "resolve_dependencies" => Some(Phase::ResolveDependencies),
            "construct_certificate" => Some(Phase::ConstructCertificate),
            "discharge_obligations" => Some(Phase::DischargeObligations),
            "independent_verification" => Some(Phase::IndependentVerification),
            "commit_evidence" => Some(Phase::CommitEvidence),
            "finalize" => Some(Phase::Finalize),
            "replay" => Some(Phase::Replay),
            "resume" => Some(Phase::Resume),
            _ => None,
        }
    }
}

/// Confidence vocabulary shared by the estimator and the event ETA block.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Confidence {
    Learning,
    Low,
    Moderate,
    High,
    Indeterminate,
    Unavailable,
}

impl Confidence {
    pub fn as_str(self) -> &'static str {
        match self {
            Confidence::Learning => "learning",
            Confidence::Low => "low",
            Confidence::Moderate => "moderate",
            Confidence::High => "high",
            Confidence::Indeterminate => "indeterminate",
            Confidence::Unavailable => "unavailable",
        }
    }

    pub fn parse(value: &str) -> Option<Confidence> {
        match value.trim().to_ascii_lowercase().as_str() {
            "learning" => Some(Confidence::Learning),
            "low" => Some(Confidence::Low),
            "moderate" => Some(Confidence::Moderate),
            "high" => Some(Confidence::High),
            "indeterminate" => Some(Confidence::Indeterminate),
            "unavailable" => Some(Confidence::Unavailable),
            _ => None,
        }
    }

    /// Lower rank means less certainty. Used to combine plan estimates.
    pub fn rank(self) -> u8 {
        match self {
            Confidence::Unavailable => 0,
            Confidence::Learning => 1,
            Confidence::Low => 2,
            Confidence::Indeterminate => 2,
            Confidence::Moderate => 3,
            Confidence::High => 4,
        }
    }
}

#[derive(Clone, Debug)]
pub struct Progress {
    pub completed: Option<u64>,
    pub total: Option<u64>,
    pub unit: String,
    pub source: String,
}

impl Progress {
    pub fn unavailable(source: impl Into<String>) -> Self {
        Progress {
            completed: None,
            total: None,
            unit: "unavailable".to_string(),
            source: source.into(),
        }
    }

    pub fn measured(
        completed: u64,
        total: u64,
        unit: impl Into<String>,
        source: impl Into<String>,
    ) -> Self {
        Progress {
            completed: Some(completed),
            total: Some(total),
            unit: unit.into(),
            source: source.into(),
        }
    }

    pub fn to_json(&self) -> Json {
        let mut map = BTreeMap::new();
        map.insert(
            "completed".into(),
            self.completed
                .map(|n| Json::Num(n as f64))
                .unwrap_or(Json::Null),
        );
        map.insert(
            "total".into(),
            self.total
                .map(|n| Json::Num(n as f64))
                .unwrap_or(Json::Null),
        );
        map.insert("unit".into(), Json::Str(self.unit.clone()));
        map.insert("source".into(), Json::Str(self.source.clone()));
        Json::Obj(map)
    }
}

/// Whether completion is determinate from the current plan, indeterminate,
/// or unavailable because the operation exposes no mathematical obligations.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Determinacy {
    Determinate,
    Indeterminate,
    Unavailable,
}

impl Determinacy {
    pub fn as_str(self) -> &'static str {
        match self {
            Determinacy::Determinate => "determinate",
            Determinacy::Indeterminate => "indeterminate",
            Determinacy::Unavailable => "unavailable",
        }
    }

    pub fn parse(value: &str) -> Option<Determinacy> {
        match value.trim().to_ascii_lowercase().as_str() {
            "determinate" => Some(Determinacy::Determinate),
            "indeterminate" => Some(Determinacy::Indeterminate),
            "unavailable" => Some(Determinacy::Unavailable),
            _ => None,
        }
    }
}

/// Truthful mathematical progress for one event. The native engine exposes
/// concrete checker stages and claim roles; task summaries and reuse runs do
/// not execute mathematical obligations and are explicitly unavailable with a
/// reason. No achievement or operation is fabricated.
#[derive(Clone, Debug, PartialEq)]
pub struct MathematicalProgress {
    pub available: bool,
    pub current_operation: Option<String>,
    pub why_needed: Option<String>,
    pub latest_achievement: Option<String>,
    pub determinacy: Determinacy,
    pub unavailable_reason: Option<String>,
    pub progress_stopped: bool,
    pub time_since_meaningful_progress_ms: Option<f64>,
    pub stall_threshold_ms: Option<u64>,
    pub stall_note: Option<String>,
    pub source: String,
}

impl MathematicalProgress {
    pub fn unavailable(
        reason: impl Into<String>,
        source: impl Into<String>,
    ) -> MathematicalProgress {
        MathematicalProgress {
            available: false,
            current_operation: None,
            why_needed: None,
            latest_achievement: None,
            determinacy: Determinacy::Unavailable,
            unavailable_reason: Some(reason.into()),
            progress_stopped: false,
            time_since_meaningful_progress_ms: None,
            stall_threshold_ms: None,
            stall_note: None,
            source: source.into(),
        }
    }

    pub fn to_json(&self) -> Json {
        let mut map = BTreeMap::new();
        map.insert("available".into(), Json::Bool(self.available));
        map.insert(
            "current_operation".into(),
            self.current_operation
                .clone()
                .map(Json::Str)
                .unwrap_or(Json::Null),
        );
        map.insert(
            "why_needed".into(),
            self.why_needed.clone().map(Json::Str).unwrap_or(Json::Null),
        );
        map.insert(
            "latest_achievement".into(),
            self.latest_achievement
                .clone()
                .map(Json::Str)
                .unwrap_or(Json::Null),
        );
        map.insert(
            "determinacy".into(),
            Json::Str(self.determinacy.as_str().to_string()),
        );
        map.insert(
            "unavailable_reason".into(),
            self.unavailable_reason
                .clone()
                .map(Json::Str)
                .unwrap_or(Json::Null),
        );
        map.insert("progress_stopped".into(), Json::Bool(self.progress_stopped));
        map.insert(
            "time_since_meaningful_progress_ms".into(),
            self.time_since_meaningful_progress_ms
                .map(Json::Num)
                .unwrap_or(Json::Null),
        );
        map.insert(
            "stall_threshold_ms".into(),
            self.stall_threshold_ms
                .map(|n| Json::Num(n as f64))
                .unwrap_or(Json::Null),
        );
        map.insert(
            "stall_note".into(),
            self.stall_note.clone().map(Json::Str).unwrap_or(Json::Null),
        );
        map.insert("source".into(), Json::Str(self.source.clone()));
        Json::Obj(map)
    }

    pub fn from_json(value: &Json) -> MathematicalProgress {
        let Some(obj) = value.as_obj() else {
            return MathematicalProgress::unavailable(
                "mathematical progress field is not an object",
                "event.mathematical_progress",
            );
        };
        let text = |key: &str| -> Option<String> {
            obj.get(key).and_then(Json::as_str).map(str::to_string)
        };
        let determinacy = obj
            .get("determinacy")
            .and_then(Json::as_str)
            .and_then(Determinacy::parse)
            .unwrap_or(Determinacy::Unavailable);
        let available = obj
            .get("available")
            .and_then(Json::as_bool)
            .unwrap_or(false);
        MathematicalProgress {
            available,
            current_operation: text("current_operation"),
            why_needed: text("why_needed"),
            latest_achievement: text("latest_achievement"),
            determinacy,
            unavailable_reason: text("unavailable_reason"),
            progress_stopped: obj
                .get("progress_stopped")
                .and_then(Json::as_bool)
                .unwrap_or(false),
            time_since_meaningful_progress_ms: obj
                .get("time_since_meaningful_progress_ms")
                .and_then(Json::as_f64),
            stall_threshold_ms: obj.get("stall_threshold_ms").and_then(Json::as_u64),
            stall_note: text("stall_note"),
            source: text("source").unwrap_or_else(|| "event.mathematical_progress".to_string()),
        }
    }
}

#[derive(Clone, Debug)]
pub struct Eta {
    pub lower_ms: Option<f64>,
    pub upper_ms: Option<f64>,
    pub point_ms: Option<f64>,
    pub confidence: Confidence,
    pub basis: String,
}

impl Eta {
    pub fn unavailable(basis: impl Into<String>) -> Self {
        Eta {
            lower_ms: None,
            upper_ms: None,
            point_ms: None,
            confidence: Confidence::Unavailable,
            basis: basis.into(),
        }
    }

    pub fn to_json(&self) -> Json {
        let mut map = BTreeMap::new();
        map.insert(
            "lower_ms".into(),
            self.lower_ms.map(Json::Num).unwrap_or(Json::Null),
        );
        map.insert(
            "upper_ms".into(),
            self.upper_ms.map(Json::Num).unwrap_or(Json::Null),
        );
        map.insert(
            "point_ms".into(),
            self.point_ms.map(Json::Num).unwrap_or(Json::Null),
        );
        map.insert(
            "confidence".into(),
            Json::Str(self.confidence.as_str().to_string()),
        );
        map.insert("basis".into(), Json::Str(self.basis.clone()));
        Json::Obj(map)
    }
}

#[derive(Clone, Debug)]
pub struct Resources {
    /// Always `None` for the Rust CLI: there is no OCaml engine heap in this
    /// process. The schema keeps the field so the wire protocol can carry it
    /// when an OCaml-engine bridge reports one.
    pub live_heap_bytes: Option<u64>,
    pub rss_bytes: Option<u64>,
    pub peak_rss_bytes: Option<u64>,
    pub vm_size_bytes: Option<u64>,
    /// Age of the `/proc/self/status` sample in milliseconds (0 = fresh; live
    /// sampling is capped at 10 Hz so cached readings are disclosed).
    pub sample_age_ms: Option<u64>,
    pub source: String,
    pub note: String,
}

impl Resources {
    pub fn sample() -> Self {
        let sample = crate::tools::proc::sample_self_memory();
        Self::from_sample(sample, 0)
    }

    pub fn from_sample(sample: crate::tools::proc::MemSample, age_ms: u64) -> Self {
        Resources {
            live_heap_bytes: None,
            rss_bytes: sample.rss_bytes,
            peak_rss_bytes: sample.peak_rss_bytes,
            vm_size_bytes: sample.vm_size_bytes,
            sample_age_ms: Some(age_ms),
            source: if sample.rss_bytes.is_some() {
                "/proc/self/status (VmRSS/VmHWM/VmSize; sampled at <=10 Hz)".to_string()
            } else {
                "unavailable".to_string()
            },
            note: "live_heap_bytes is not applicable to the Rust CLI process (no OCaml heap); \
                   rss_bytes/peak_rss_bytes are real process VmRSS/VmHWM readings, and \
                   sample_age_ms discloses the age of a 10 Hz-capped live sample (0 = fresh)"
                .to_string(),
        }
    }

    pub fn to_json(&self) -> Json {
        let mut map = BTreeMap::new();
        map.insert(
            "live_heap_bytes".into(),
            self.live_heap_bytes
                .map(|n| Json::Num(n as f64))
                .unwrap_or(Json::Null),
        );
        map.insert(
            "rss_bytes".into(),
            self.rss_bytes
                .map(|n| Json::Num(n as f64))
                .unwrap_or(Json::Null),
        );
        map.insert(
            "peak_rss_bytes".into(),
            self.peak_rss_bytes
                .map(|n| Json::Num(n as f64))
                .unwrap_or(Json::Null),
        );
        map.insert(
            "vm_size_bytes".into(),
            self.vm_size_bytes
                .map(|n| Json::Num(n as f64))
                .unwrap_or(Json::Null),
        );
        map.insert(
            "sample_age_ms".into(),
            self.sample_age_ms
                .map(|n| Json::Num(n as f64))
                .unwrap_or(Json::Null),
        );
        map.insert("source".into(), Json::Str(self.source.clone()));
        map.insert("note".into(), Json::Str(self.note.clone()));
        Json::Obj(map)
    }
}

#[derive(Clone, Debug)]
pub struct EventError {
    pub code: String,
    pub message: String,
    pub recovery: Option<String>,
    pub retryable: bool,
}

impl EventError {
    pub fn to_json(&self) -> Json {
        let mut map = BTreeMap::new();
        map.insert("code".into(), Json::Str(self.code.clone()));
        map.insert("message".into(), Json::Str(self.message.clone()));
        map.insert(
            "recovery".into(),
            self.recovery.clone().map(Json::Str).unwrap_or(Json::Null),
        );
        map.insert("retryable".into(), Json::Bool(self.retryable));
        Json::Obj(map)
    }

    pub fn from_json(value: &Json) -> Option<Self> {
        let obj = value.as_obj()?;
        Some(EventError {
            code: obj.get("code")?.as_str()?.to_string(),
            message: obj.get("message")?.as_str()?.to_string(),
            recovery: obj
                .get("recovery")
                .and_then(Json::as_str)
                .map(str::to_string),
            retryable: matches!(obj.get("retryable"), Some(Json::Bool(true))),
        })
    }
}

#[derive(Clone, Debug)]
pub struct ExecutionEvent {
    pub schema_version: u64,
    /// Event kind, e.g. `run.started`, `phase.started`, `phase.completed`,
    /// `progress`, `diagnostic`, `stall`, `verdict`, `run.completed`.
    pub event: String,
    pub run_id: String,
    pub correlation_id: String,
    pub sequence: u64,
    pub phase: String,
    pub obligation_id: Option<String>,
    pub target: Option<String>,
    pub elapsed_ms: f64,
    pub progress: Progress,
    pub eta: Eta,
    pub resources: Resources,
    pub metrics: BTreeMap<String, Json>,
    pub error: Option<EventError>,
    pub detail: Option<String>,
}

/// Stable deterministic event identity: derived only from the run id and the
/// contiguous event sequence, so it is unchanged across repeated polls,
/// restarts, rendering modes and process invocations.
pub fn event_id_for(run_id: &str, sequence: u64) -> String {
    let digest = sha256::hex(format!("{run_id}:{sequence}").as_bytes());
    format!("ev-{}", &digest[..16])
}

impl ExecutionEvent {
    pub fn event_id(&self) -> String {
        event_id_for(&self.run_id, self.sequence)
    }

    /// The event's truthful mathematical progress, stored additively in the
    /// metrics map so the struct layout used by other modules stays stable.
    pub fn mathematical_progress(&self) -> MathematicalProgress {
        match self.metrics.get("mathematical_progress") {
            Some(value) => MathematicalProgress::from_json(value),
            None => {
                MathematicalProgress::unavailable("not recorded for this event", "event.metrics")
            }
        }
    }

    pub fn set_mathematical_progress(&mut self, progress: &MathematicalProgress) {
        self.metrics
            .insert("mathematical_progress".to_string(), progress.to_json());
    }

    pub fn with_mathematical_progress(mut self, progress: &MathematicalProgress) -> Self {
        self.set_mathematical_progress(progress);
        self
    }

    pub fn to_json(&self) -> Json {
        let mut map = BTreeMap::new();
        map.insert(
            "schema".into(),
            Json::Str(EXECUTION_EVENT_SCHEMA.to_string()),
        );
        map.insert(
            "schema_version".into(),
            Json::Num(self.schema_version as f64),
        );
        map.insert("event_id".into(), Json::Str(self.event_id()));
        map.insert("event".into(), Json::Str(self.event.clone()));
        map.insert("run_id".into(), Json::Str(self.run_id.clone()));
        map.insert(
            "correlation_id".into(),
            Json::Str(self.correlation_id.clone()),
        );
        map.insert("sequence".into(), Json::Num(self.sequence as f64));
        map.insert("phase".into(), Json::Str(self.phase.clone()));
        map.insert(
            "obligation_id".into(),
            self.obligation_id
                .clone()
                .map(Json::Str)
                .unwrap_or(Json::Null),
        );
        map.insert(
            "target".into(),
            self.target.clone().map(Json::Str).unwrap_or(Json::Null),
        );
        map.insert("elapsed_ms".into(), Json::Num(self.elapsed_ms));

        let mut progress = BTreeMap::new();
        progress.insert(
            "completed".into(),
            self.progress
                .completed
                .map(|n| Json::Num(n as f64))
                .unwrap_or(Json::Null),
        );
        progress.insert(
            "total".into(),
            self.progress
                .total
                .map(|n| Json::Num(n as f64))
                .unwrap_or(Json::Null),
        );
        progress.insert("unit".into(), Json::Str(self.progress.unit.clone()));
        progress.insert("source".into(), Json::Str(self.progress.source.clone()));
        map.insert("progress".into(), Json::Obj(progress));

        let mut eta = BTreeMap::new();
        eta.insert(
            "lower_ms".into(),
            self.eta.lower_ms.map(Json::Num).unwrap_or(Json::Null),
        );
        eta.insert(
            "upper_ms".into(),
            self.eta.upper_ms.map(Json::Num).unwrap_or(Json::Null),
        );
        eta.insert(
            "point_ms".into(),
            self.eta.point_ms.map(Json::Num).unwrap_or(Json::Null),
        );
        eta.insert(
            "confidence".into(),
            Json::Str(self.eta.confidence.as_str().to_string()),
        );
        eta.insert("basis".into(), Json::Str(self.eta.basis.clone()));
        map.insert("eta".into(), Json::Obj(eta));

        let mut resources = BTreeMap::new();
        resources.insert(
            "live_heap_bytes".into(),
            self.resources
                .live_heap_bytes
                .map(|n| Json::Num(n as f64))
                .unwrap_or(Json::Null),
        );
        resources.insert(
            "rss_bytes".into(),
            self.resources
                .rss_bytes
                .map(|n| Json::Num(n as f64))
                .unwrap_or(Json::Null),
        );
        resources.insert(
            "peak_rss_bytes".into(),
            self.resources
                .peak_rss_bytes
                .map(|n| Json::Num(n as f64))
                .unwrap_or(Json::Null),
        );
        resources.insert(
            "vm_size_bytes".into(),
            self.resources
                .vm_size_bytes
                .map(|n| Json::Num(n as f64))
                .unwrap_or(Json::Null),
        );
        resources.insert(
            "sample_age_ms".into(),
            self.resources
                .sample_age_ms
                .map(|n| Json::Num(n as f64))
                .unwrap_or(Json::Null),
        );
        resources.insert("source".into(), Json::Str(self.resources.source.clone()));
        resources.insert("note".into(), Json::Str(self.resources.note.clone()));
        map.insert("resources".into(), Json::Obj(resources));

        let reused_from = self
            .metrics
            .get("reused_from")
            .and_then(Json::as_str)
            .map(|id| Json::Str(id.to_string()))
            .unwrap_or(Json::Null);
        map.insert("reused_from".into(), reused_from);
        let mut metrics_out = self.metrics.clone();
        let math_progress = match metrics_out.remove("mathematical_progress") {
            Some(value) => MathematicalProgress::from_json(&value),
            None => {
                MathematicalProgress::unavailable("not recorded for this event", "event.metrics")
            }
        };
        map.insert("metrics".into(), Json::Obj(metrics_out));
        map.insert("mathematical_progress".into(), math_progress.to_json());
        map.insert(
            "error".into(),
            self.error
                .as_ref()
                .map(EventError::to_json)
                .unwrap_or(Json::Null),
        );
        map.insert(
            "detail".into(),
            self.detail.clone().map(Json::Str).unwrap_or(Json::Null),
        );
        Json::Obj(map)
    }

    pub fn to_ndjson_line(&self) -> String {
        let mut out = String::with_capacity(512);
        self.write_ndjson_into(&mut out);
        out
    }

    /// Append the canonical compact NDJSON event object (no trailing newline)
    /// directly to `out`. The bytes are identical to
    /// `json::encode(&self.to_json())`; this path exists to avoid building the
    /// intermediate `BTreeMap`/`Json` tree per event while emitting the exact
    /// same sorted keys, values and escaping.
    pub fn write_ndjson_into(&self, out: &mut String) {
        out.push_str("{\"correlation_id\":");
        json::write_quoted(&self.correlation_id, out);
        out.push_str(",\"detail\":");
        write_optional_str(self.detail.as_deref(), out);
        out.push_str(",\"elapsed_ms\":");
        json::write_number(self.elapsed_ms, out);
        out.push_str(",\"error\":");
        match &self.error {
            Some(error) => {
                out.push_str("{\"code\":");
                json::write_quoted(&error.code, out);
                out.push_str(",\"message\":");
                json::write_quoted(&error.message, out);
                out.push_str(",\"recovery\":");
                write_optional_str(error.recovery.as_deref(), out);
                out.push_str(",\"retryable\":");
                write_bool(error.retryable, out);
                out.push('}');
            }
            None => out.push_str("null"),
        }
        out.push_str(",\"eta\":{\"basis\":");
        json::write_quoted(&self.eta.basis, out);
        out.push_str(",\"confidence\":");
        json::write_quoted(self.eta.confidence.as_str(), out);
        out.push_str(",\"lower_ms\":");
        write_optional_f64(self.eta.lower_ms, out);
        out.push_str(",\"point_ms\":");
        write_optional_f64(self.eta.point_ms, out);
        out.push_str(",\"upper_ms\":");
        write_optional_f64(self.eta.upper_ms, out);
        out.push_str("},\"event\":");
        json::write_quoted(&self.event, out);
        out.push_str(",\"event_id\":");
        json::write_quoted(&self.event_id(), out);
        out.push_str(",\"mathematical_progress\":");
        match self.metrics.get("mathematical_progress") {
            Some(value) => write_mathematical_progress(&MathematicalProgress::from_json(value), out),
            None => out.push_str(
                "{\"available\":false,\"current_operation\":null,\"determinacy\":\"unavailable\",\"latest_achievement\":null,\"progress_stopped\":false,\"source\":\"event.metrics\",\"stall_note\":null,\"stall_threshold_ms\":null,\"time_since_meaningful_progress_ms\":null,\"unavailable_reason\":\"not recorded for this event\",\"why_needed\":null}",
            ),
        }
        out.push_str(",\"metrics\":{");
        let mut first = true;
        for (key, value) in &self.metrics {
            if key == "mathematical_progress" {
                continue;
            }
            if !first {
                out.push(',');
            }
            first = false;
            json::write_quoted(key, out);
            out.push(':');
            json::write_into(value, out);
        }
        out.push_str("},\"obligation_id\":");
        write_optional_str(self.obligation_id.as_deref(), out);
        out.push_str(",\"phase\":");
        json::write_quoted(&self.phase, out);
        out.push_str(",\"progress\":{\"completed\":");
        write_optional_u64_as_f64(self.progress.completed, out);
        out.push_str(",\"source\":");
        json::write_quoted(&self.progress.source, out);
        out.push_str(",\"total\":");
        write_optional_u64_as_f64(self.progress.total, out);
        out.push_str(",\"unit\":");
        json::write_quoted(&self.progress.unit, out);
        out.push_str("},\"resources\":{\"live_heap_bytes\":");
        write_optional_u64_as_f64(self.resources.live_heap_bytes, out);
        out.push_str(",\"note\":");
        json::write_quoted(&self.resources.note, out);
        out.push_str(",\"peak_rss_bytes\":");
        write_optional_u64_as_f64(self.resources.peak_rss_bytes, out);
        out.push_str(",\"rss_bytes\":");
        write_optional_u64_as_f64(self.resources.rss_bytes, out);
        out.push_str(",\"sample_age_ms\":");
        write_optional_u64_as_f64(self.resources.sample_age_ms, out);
        out.push_str(",\"source\":");
        json::write_quoted(&self.resources.source, out);
        out.push_str(",\"vm_size_bytes\":");
        write_optional_u64_as_f64(self.resources.vm_size_bytes, out);
        out.push_str("},\"reused_from\":");
        write_optional_str(self.metrics.get("reused_from").and_then(Json::as_str), out);
        out.push_str(",\"run_id\":");
        json::write_quoted(&self.run_id, out);
        out.push_str(",\"schema\":");
        json::write_quoted(EXECUTION_EVENT_SCHEMA, out);
        out.push_str(",\"schema_version\":");
        json::write_number(self.schema_version as f64, out);
        out.push_str(",\"sequence\":");
        json::write_number(self.sequence as f64, out);
        out.push_str(",\"target\":");
        write_optional_str(self.target.as_deref(), out);
        out.push('}');
    }

    pub fn from_json(value: &Json) -> Result<ExecutionEvent, String> {
        let obj = value
            .as_obj()
            .ok_or_else(|| "event is not an object".to_string())?;
        let schema = obj
            .get("schema")
            .and_then(Json::as_str)
            .ok_or_else(|| "event.schema missing".to_string())?;
        if schema != EXECUTION_EVENT_SCHEMA {
            return Err(format!("unexpected event schema {schema:?}"));
        }
        let schema_version = obj
            .get("schema_version")
            .and_then(|value| match value {
                Json::Num(n) => Some(*n as u64),
                _ => None,
            })
            .ok_or_else(|| "event.schema_version missing".to_string())?;
        let number = |key: &str| -> Result<u64, String> {
            match obj.get(key) {
                Some(Json::Num(n)) => Ok(*n as u64),
                _ => Err(format!("event.{key} missing or not numeric")),
            }
        };
        let string = |key: &str| -> Result<String, String> {
            obj.get(key)
                .and_then(Json::as_str)
                .map(str::to_string)
                .ok_or_else(|| format!("event.{key} missing or not a string"))
        };
        let elapsed_ms = match obj.get("elapsed_ms") {
            Some(Json::Num(n)) => *n,
            _ => return Err("event.elapsed_ms missing or not numeric".to_string()),
        };
        let progress_obj = obj
            .get("progress")
            .and_then(Json::as_obj)
            .ok_or_else(|| "event.progress missing".to_string())?;
        let opt_u64 = |map: &BTreeMap<String, Json>, key: &str| -> Option<u64> {
            match map.get(key) {
                Some(Json::Num(n)) => Some(*n as u64),
                _ => None,
            }
        };
        let progress = Progress {
            completed: opt_u64(progress_obj, "completed"),
            total: opt_u64(progress_obj, "total"),
            unit: progress_obj
                .get("unit")
                .and_then(Json::as_str)
                .unwrap_or("unavailable")
                .to_string(),
            source: progress_obj
                .get("source")
                .and_then(Json::as_str)
                .unwrap_or("unavailable")
                .to_string(),
        };
        let eta_obj = obj
            .get("eta")
            .and_then(Json::as_obj)
            .ok_or_else(|| "event.eta missing".to_string())?;
        let opt_f64 = |map: &BTreeMap<String, Json>, key: &str| -> Option<f64> {
            match map.get(key) {
                Some(Json::Num(n)) if n.is_finite() => Some(*n),
                _ => None,
            }
        };
        let confidence = eta_obj
            .get("confidence")
            .and_then(Json::as_str)
            .and_then(Confidence::parse)
            .unwrap_or(Confidence::Unavailable);
        let eta = Eta {
            lower_ms: opt_f64(eta_obj, "lower_ms"),
            upper_ms: opt_f64(eta_obj, "upper_ms"),
            point_ms: opt_f64(eta_obj, "point_ms"),
            confidence,
            basis: eta_obj
                .get("basis")
                .and_then(Json::as_str)
                .unwrap_or("")
                .to_string(),
        };
        let resources_obj = obj
            .get("resources")
            .and_then(Json::as_obj)
            .ok_or_else(|| "event.resources missing".to_string())?;
        let resources = Resources {
            live_heap_bytes: opt_u64(resources_obj, "live_heap_bytes"),
            rss_bytes: opt_u64(resources_obj, "rss_bytes"),
            peak_rss_bytes: opt_u64(resources_obj, "peak_rss_bytes"),
            vm_size_bytes: opt_u64(resources_obj, "vm_size_bytes"),
            sample_age_ms: opt_u64(resources_obj, "sample_age_ms"),
            source: resources_obj
                .get("source")
                .and_then(Json::as_str)
                .unwrap_or("unavailable")
                .to_string(),
            note: resources_obj
                .get("note")
                .and_then(Json::as_str)
                .unwrap_or("")
                .to_string(),
        };
        let mut metrics = obj
            .get("metrics")
            .and_then(Json::as_obj)
            .cloned()
            .unwrap_or_default();
        metrics.remove("mathematical_progress");
        let math_progress = match obj.get("mathematical_progress") {
            Some(value) => MathematicalProgress::from_json(value),
            None => {
                MathematicalProgress::unavailable("not recorded for this event", "event.metrics")
            }
        };
        metrics.insert("mathematical_progress".to_string(), math_progress.to_json());
        let error = obj.get("error").and_then(EventError::from_json);
        let run_id = string("run_id")?;
        let sequence = number("sequence")?;
        if let Some(recorded_id) = obj.get("event_id") {
            let recorded_id = recorded_id
                .as_str()
                .ok_or_else(|| "event.event_id is not a string".to_string())?;
            let expected = event_id_for(&run_id, sequence);
            if recorded_id != expected {
                return Err(format!(
                    "event.event_id mismatch: recorded {recorded_id:?}, expected {expected:?}"
                ));
            }
        }
        Ok(ExecutionEvent {
            schema_version,
            event: string("event")?,
            run_id,
            correlation_id: string("correlation_id")?,
            sequence,
            phase: string("phase")?,
            obligation_id: obj
                .get("obligation_id")
                .and_then(Json::as_str)
                .map(str::to_string),
            target: obj.get("target").and_then(Json::as_str).map(str::to_string),
            elapsed_ms,
            progress,
            eta,
            resources,
            metrics,
            error,
            detail: obj.get("detail").and_then(Json::as_str).map(str::to_string),
        })
    }
}

fn write_bool(value: bool, out: &mut String) {
    out.push_str(if value { "true" } else { "false" });
}

fn write_optional_str(value: Option<&str>, out: &mut String) {
    match value {
        Some(text) => json::write_quoted(text, out),
        None => out.push_str("null"),
    }
}

fn write_optional_u64_as_f64(value: Option<u64>, out: &mut String) {
    match value {
        Some(number) => json::write_number(number as f64, out),
        None => out.push_str("null"),
    }
}

fn write_optional_f64(value: Option<f64>, out: &mut String) {
    match value {
        Some(number) => json::write_number(number, out),
        None => out.push_str("null"),
    }
}

/// Append the canonical encoding of [`MathematicalProgress::to_json`] directly.
fn write_mathematical_progress(progress: &MathematicalProgress, out: &mut String) {
    out.push_str("{\"available\":");
    write_bool(progress.available, out);
    out.push_str(",\"current_operation\":");
    write_optional_str(progress.current_operation.as_deref(), out);
    out.push_str(",\"determinacy\":");
    json::write_quoted(progress.determinacy.as_str(), out);
    out.push_str(",\"latest_achievement\":");
    write_optional_str(progress.latest_achievement.as_deref(), out);
    out.push_str(",\"progress_stopped\":");
    write_bool(progress.progress_stopped, out);
    out.push_str(",\"source\":");
    json::write_quoted(&progress.source, out);
    out.push_str(",\"stall_note\":");
    write_optional_str(progress.stall_note.as_deref(), out);
    out.push_str(",\"stall_threshold_ms\":");
    write_optional_u64_as_f64(progress.stall_threshold_ms, out);
    out.push_str(",\"time_since_meaningful_progress_ms\":");
    write_optional_f64(progress.time_since_meaningful_progress_ms, out);
    out.push_str(",\"unavailable_reason\":");
    write_optional_str(progress.unavailable_reason.as_deref(), out);
    out.push_str(",\"why_needed\":");
    write_optional_str(progress.why_needed.as_deref(), out);
    out.push('}');
}

/// A bounded in-memory queue for subscribers. The journal itself is written
/// streaming to disk and is not retained in memory; the queue drops the oldest
/// event when full and counts the drops so telemetry is bounded.
pub struct BoundedEventQueue {
    capacity: usize,
    events: VecDeque<ExecutionEvent>,
    pub dropped: u64,
    pub enqueued: u64,
}

impl BoundedEventQueue {
    pub fn new(capacity: usize) -> Self {
        let capacity = capacity.max(1);
        BoundedEventQueue {
            capacity,
            events: VecDeque::with_capacity(capacity),
            dropped: 0,
            enqueued: 0,
        }
    }

    pub fn push(&mut self, event: ExecutionEvent) {
        self.enqueued += 1;
        if self.events.len() == self.capacity {
            self.events.pop_front();
            self.dropped += 1;
        }
        self.events.push_back(event);
    }

    pub fn len(&self) -> usize {
        self.events.len()
    }

    pub fn capacity(&self) -> usize {
        self.capacity
    }

    pub fn is_empty(&self) -> bool {
        self.events.is_empty()
    }

    pub fn iter(&self) -> impl Iterator<Item = &ExecutionEvent> {
        self.events.iter()
    }
}

/// A run's identity and spec, persisted as `meta.json`.
#[derive(Clone, Debug)]
pub struct RunMeta {
    pub schema: String,
    pub run_id: String,
    pub correlation_id: String,
    pub operation: String,
    pub target: String,
    pub target_kind: String,
    pub input_digest: Option<String>,
    pub spec_digest: String,
    pub started_unix_ms: u64,
    pub updated_unix_ms: u64,
    pub status: String,
    pub verdict: Option<String>,
    pub exit_code: Option<i32>,
    pub pid: u32,
    pub tool_version: String,
    /// Stable verification spec (timeout/memory/stall/kind/target) used to
    /// decide whether `runs resume` may continue an existing run.
    pub spec: Option<Json>,
    /// Source run id when this run carries reused evidence without executing
    /// the independent checker; None for freshly executed runs.
    pub reused_from: Option<String>,
}

impl RunMeta {
    pub fn to_json(&self) -> Json {
        let mut map = BTreeMap::new();
        map.insert("schema".into(), Json::Str(self.schema.clone()));
        map.insert("run_id".into(), Json::Str(self.run_id.clone()));
        map.insert(
            "correlation_id".into(),
            Json::Str(self.correlation_id.clone()),
        );
        map.insert("operation".into(), Json::Str(self.operation.clone()));
        map.insert("target".into(), Json::Str(self.target.clone()));
        map.insert("target_kind".into(), Json::Str(self.target_kind.clone()));
        map.insert(
            "input_digest".into(),
            self.input_digest
                .clone()
                .map(Json::Str)
                .unwrap_or(Json::Null),
        );
        map.insert("spec_digest".into(), Json::Str(self.spec_digest.clone()));
        map.insert(
            "started_unix_ms".into(),
            Json::Num(self.started_unix_ms as f64),
        );
        map.insert(
            "updated_unix_ms".into(),
            Json::Num(self.updated_unix_ms as f64),
        );
        map.insert("status".into(), Json::Str(self.status.clone()));
        map.insert(
            "verdict".into(),
            self.verdict.clone().map(Json::Str).unwrap_or(Json::Null),
        );
        map.insert(
            "exit_code".into(),
            self.exit_code
                .map(|code| Json::Num(code as f64))
                .unwrap_or(Json::Null),
        );
        map.insert("pid".into(), Json::Num(self.pid as f64));
        map.insert("tool_version".into(), Json::Str(self.tool_version.clone()));
        map.insert("spec".into(), self.spec.clone().unwrap_or(Json::Null));
        map.insert(
            "reused_from".into(),
            self.reused_from
                .clone()
                .map(Json::Str)
                .unwrap_or(Json::Null),
        );
        Json::Obj(map)
    }

    pub fn from_json(value: &Json) -> Result<Self, String> {
        let obj = value
            .as_obj()
            .ok_or_else(|| "meta is not an object".to_string())?;
        let string = |key: &str| -> Result<String, String> {
            obj.get(key)
                .and_then(Json::as_str)
                .map(str::to_string)
                .ok_or_else(|| format!("meta.{key} missing"))
        };
        let opt_str = |key: &str| -> Option<String> {
            obj.get(key).and_then(Json::as_str).map(str::to_string)
        };
        let number = |key: &str| -> u64 {
            match obj.get(key) {
                Some(Json::Num(n)) => *n as u64,
                _ => 0,
            }
        };
        Ok(RunMeta {
            schema: string("schema")?,
            run_id: string("run_id")?,
            correlation_id: string("correlation_id")?,
            operation: string("operation")?,
            target: string("target")?,
            target_kind: string("target_kind")?,
            input_digest: opt_str("input_digest"),
            spec_digest: string("spec_digest")?,
            started_unix_ms: number("started_unix_ms"),
            updated_unix_ms: number("updated_unix_ms"),
            status: string("status")?,
            verdict: opt_str("verdict"),
            exit_code: match obj.get("exit_code") {
                Some(Json::Num(n)) => Some(*n as i32),
                _ => None,
            },
            pid: number("pid") as u32,
            tool_version: string("tool_version")?,
            spec: match obj.get("spec") {
                Some(Json::Null) | None => None,
                Some(value) => Some(value.clone()),
            },
            reused_from: opt_str("reused_from"),
        })
    }
}

/// Journal completeness classification exposed by status/inspect/explain/replay.
/// Only `complete` may be treated as authoritative evidence; every other value
/// is reported explicitly and fails closed for reuse.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum JournalCompleteness {
    Complete,
    Incomplete,
    Truncated,
    MissingResult,
    Corrupt,
}

impl JournalCompleteness {
    pub fn as_str(self) -> &'static str {
        match self {
            JournalCompleteness::Complete => "complete",
            JournalCompleteness::Incomplete => "incomplete",
            JournalCompleteness::Truncated => "truncated",
            JournalCompleteness::MissingResult => "missing-result",
            JournalCompleteness::Corrupt => "corrupt",
        }
    }

    pub fn is_complete(self) -> bool {
        matches!(self, JournalCompleteness::Complete)
    }
}

#[derive(Clone, Debug)]
pub struct JournalReport {
    pub status: JournalCompleteness,
    pub events: Vec<ExecutionEvent>,
    pub complete_line_count: usize,
    pub trailing_bytes: usize,
    pub has_trailing_newline: bool,
    pub meta_status: String,
    pub meta_error: Option<String>,
    pub meta: Option<RunMeta>,
    pub result_present: bool,
    pub result_error: Option<String>,
    pub issues: Vec<String>,
}

impl JournalReport {
    pub fn is_complete(&self) -> bool {
        self.status.is_complete()
    }

    /// Authoritative evidence requires a complete journal, readable meta and a
    /// parseable result. Observational events alone never establish authority.
    pub fn is_authoritative(&self) -> bool {
        self.is_complete()
            && self.meta_status == "ok"
            && self.result_present
            && self.result_error.is_none()
    }

    pub fn summary_json(&self) -> Json {
        Json::object([
            ("status", Json::Str(self.status.as_str().to_string())),
            ("complete", Json::Bool(self.is_complete())),
            ("authoritative", Json::Bool(self.is_authoritative())),
            ("event_count", Json::Num(self.events.len() as f64)),
            (
                "complete_line_count",
                Json::Num(self.complete_line_count as f64),
            ),
            (
                "last_sequence",
                self.events
                    .last()
                    .map(|event| Json::Num(event.sequence as f64))
                    .unwrap_or(Json::Null),
            ),
            ("trailing_bytes", Json::Num(self.trailing_bytes as f64)),
            (
                "has_trailing_newline",
                Json::Bool(self.has_trailing_newline),
            ),
            ("meta_status", Json::Str(self.meta_status.clone())),
            (
                "meta_error",
                self.meta_error.clone().map(Json::Str).unwrap_or(Json::Null),
            ),
            ("result_present", Json::Bool(self.result_present)),
            (
                "result_error",
                self.result_error
                    .clone()
                    .map(Json::Str)
                    .unwrap_or(Json::Null),
            ),
            (
                "issues",
                Json::Arr(self.issues.iter().cloned().map(Json::Str).collect()),
            ),
        ])
    }
}

/// Bounded retention policy for the local run state directory.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RetentionPolicy {
    pub max_runs: usize,
    pub max_total_bytes: u64,
}

impl Default for RetentionPolicy {
    fn default() -> Self {
        RetentionPolicy {
            max_runs: DEFAULT_MAX_RETAINED_RUNS,
            max_total_bytes: DEFAULT_MAX_RETAINED_BYTES,
        }
    }
}

impl RetentionPolicy {
    pub fn from_env() -> Self {
        RetentionPolicy {
            max_runs: std::env::var(RETENTION_RUNS_ENV)
                .ok()
                .and_then(|value| value.trim().parse::<usize>().ok())
                .filter(|value| *value > 0)
                .unwrap_or(DEFAULT_MAX_RETAINED_RUNS),
            max_total_bytes: std::env::var(RETENTION_BYTES_ENV)
                .ok()
                .and_then(|value| parse_size(&value))
                .filter(|value| *value > 0)
                .unwrap_or(DEFAULT_MAX_RETAINED_BYTES),
        }
    }

    pub fn resolve(max_runs: Option<usize>, max_total_bytes: Option<u64>) -> Self {
        let mut policy = Self::from_env();
        if let Some(value) = max_runs {
            policy.max_runs = value.max(1);
        }
        if let Some(value) = max_total_bytes {
            policy.max_total_bytes = value.max(1);
        }
        policy
    }
}

pub fn parse_size(value: &str) -> Option<u64> {
    let text = value.trim();
    if text.is_empty() {
        return None;
    }
    let (digits, multiplier) = match text.chars().last()? {
        'k' | 'K' => (&text[..text.len() - 1], 1024u64),
        'm' | 'M' => (&text[..text.len() - 1], 1024u64 * 1024),
        'g' | 'G' => (&text[..text.len() - 1], 1024u64 * 1024 * 1024),
        _ => (text, 1u64),
    };
    let base: u64 = digits.trim().parse().ok()?;
    base.checked_mul(multiplier)
}

pub fn journal_max_bytes() -> u64 {
    std::env::var(JOURNAL_MAX_BYTES_ENV)
        .ok()
        .and_then(|value| parse_size(&value))
        .filter(|value| *value > 0)
        .unwrap_or(DEFAULT_MAX_JOURNAL_BYTES)
}

pub fn result_max_bytes() -> u64 {
    std::env::var(RESULT_MAX_BYTES_ENV)
        .ok()
        .and_then(|value| parse_size(&value))
        .filter(|value| *value > 0)
        .unwrap_or(DEFAULT_MAX_RESULT_BYTES)
}

pub const RUN_PRUNE_SCHEMA: &str = "tekmerion.run-prune/1";

#[derive(Clone, Debug)]
pub struct PruneResult {
    pub removed: Vec<String>,
    pub removed_bytes: u64,
    pub retained: Vec<String>,
    pub protected: Vec<(String, String)>,
    pub bytes_before: u64,
    pub bytes_after: u64,
    pub runs_before: usize,
    pub runs_after: usize,
    pub within_bounds: bool,
    pub dry_run: bool,
    pub policy: RetentionPolicy,
}

impl PruneResult {
    pub fn to_json(&self) -> Json {
        Json::object([
            ("schema", Json::Str(RUN_PRUNE_SCHEMA.to_string())),
            ("dry_run", Json::Bool(self.dry_run)),
            ("removed", Json::Num(self.removed.len() as f64)),
            ("removed_bytes", Json::Num(self.removed_bytes as f64)),
            (
                "removed_run_ids",
                Json::Arr(self.removed.iter().cloned().map(Json::Str).collect()),
            ),
            (
                "retained",
                Json::Arr(self.retained.iter().cloned().map(Json::Str).collect()),
            ),
            (
                "protected",
                Json::Arr(
                    self.protected
                        .iter()
                        .map(|(id, reason)| {
                            Json::object([
                                ("run_id", Json::Str(id.clone())),
                                ("reason", Json::Str(reason.clone())),
                            ])
                        })
                        .collect(),
                ),
            ),
            ("bytes_before", Json::Num(self.bytes_before as f64)),
            ("bytes_after", Json::Num(self.bytes_after as f64)),
            ("runs_before", Json::Num(self.runs_before as f64)),
            ("runs_after", Json::Num(self.runs_after as f64)),
            ("within_bounds", Json::Bool(self.within_bounds)),
            (
                "policy",
                Json::object([
                    ("max_runs", Json::Num(self.policy.max_runs as f64)),
                    ("max_total_bytes", Json::Num(self.policy.max_total_bytes as f64)),
                ]),
            ),
            (
                "note",
                Json::Str(
                    "active (running/paused) runs, the newest run and runs referenced as reuse sources are never pruned; when only protected runs remain the bound is reported as exceeded instead of destroying them"
                        .to_string(),
                ),
            ),
        ])
    }
}

/// One run directory entry, including directories whose meta is missing or
/// corrupt, so inspection can report the corruption explicitly.
#[derive(Clone, Debug)]
pub struct RunEntry {
    pub run_id: String,
    pub paths: RunPaths,
    pub meta: Option<RunMeta>,
    pub meta_error: Option<String>,
}

/// Paths of one run directory.
#[derive(Clone, Debug)]
pub struct RunPaths {
    pub dir: PathBuf,
    pub meta: PathBuf,
    pub events: PathBuf,
    pub result: PathBuf,
}

impl RunPaths {
    pub fn for_dir(dir: PathBuf) -> Self {
        RunPaths {
            meta: dir.join(META_FILE),
            events: dir.join(JOURNAL_FILE),
            result: dir.join(RESULT_FILE),
            dir,
        }
    }
}

/// The state directory holding all run journals and local profiles.
#[derive(Clone, Debug)]
pub struct RunStore {
    pub root: PathBuf,
}

impl RunStore {
    pub fn new(root: impl Into<PathBuf>) -> Self {
        RunStore { root: root.into() }
    }

    /// Resolve the state directory: explicit argument, then
    /// `TEKMERION_STATE_DIR`, then `.bench/tekmerion-runs`.
    pub fn resolve(explicit: Option<&str>) -> PathBuf {
        if let Some(path) = explicit {
            if !path.is_empty() {
                return PathBuf::from(path);
            }
        }
        if let Ok(value) = std::env::var(STATE_DIR_ENV) {
            if !value.is_empty() {
                return PathBuf::from(value);
            }
        }
        PathBuf::from(DEFAULT_STATE_DIR)
    }

    pub fn runs_dir(&self) -> PathBuf {
        self.root.join("runs")
    }

    pub fn profiles_path(&self) -> PathBuf {
        self.root.join("profiles.json")
    }

    pub fn ensure(&self) -> io::Result<()> {
        fs::create_dir_all(self.runs_dir())
    }

    pub fn run_paths(&self, run_id: &str) -> Result<RunPaths, String> {
        validate_run_id(run_id)?;
        Ok(RunPaths::for_dir(self.runs_dir().join(run_id)))
    }

    pub fn create_run(&self, meta: &RunMeta) -> Result<RunPaths, String> {
        validate_run_id(&meta.run_id)?;
        self.ensure()
            .map_err(|error| format!("cannot create state dir: {error}"))?;
        let paths = self.run_paths(&meta.run_id)?;
        if paths.dir.exists() {
            return Err(format!("run {} already exists", meta.run_id));
        }
        fs::create_dir_all(&paths.dir)
            .map_err(|error| format!("cannot create run dir {}: {error}", paths.dir.display()))?;
        write_json_atomic(&paths.meta, &meta.to_json())?;
        // Start an empty journal immediately so `inspect` always has a file.
        File::create(&paths.events).map_err(|error| {
            format!("cannot create journal {}: {error}", paths.events.display())
        })?;
        if let Ok(dir) = File::open(&paths.dir) {
            let _ = dir.sync_all();
        }
        // Best-effort bounded retention on run creation; failures never prevent
        // journaling the new run (a later explicit `runs prune` reports them).
        let _ = self.prune(&RetentionPolicy::from_env(), false);
        Ok(paths)
    }

    pub fn append_event(&self, paths: &RunPaths, event: &ExecutionEvent) -> Result<(), String> {
        let mut line = String::with_capacity(512);
        event.write_ndjson_into(&mut line);
        line.push('\n');
        let existing = fs::metadata(&paths.events).map(|m| m.len()).unwrap_or(0);
        let bound = journal_max_bytes();
        if existing.saturating_add(line.len() as u64) > bound {
            return Err(format!(
                "journal byte bound exceeded ({} + {} > {} bytes from {}); event sequence {} not appended",
                existing,
                line.len(),
                bound,
                JOURNAL_MAX_BYTES_ENV,
                event.sequence
            ));
        }
        let mut file = OpenOptions::new()
            .create(true)
            .append(true)
            .open(&paths.events)
            .map_err(|error| format!("cannot open journal {}: {error}", paths.events.display()))?;
        // A single append of the complete NDJSON line (with trailing newline),
        // followed by sync_data, makes crashes leave either the previous
        // complete lines or a detectable truncated final line.
        file.write_all(line.as_bytes())
            .map_err(|error| format!("cannot append journal: {error}"))?;
        file.flush()
            .map_err(|error| format!("cannot flush journal: {error}"))?;
        file.sync_data()
            .map_err(|error| format!("cannot sync journal: {error}"))?;
        Ok(())
    }

    pub fn read_events(&self, paths: &RunPaths) -> Result<Vec<ExecutionEvent>, String> {
        let text = fs::read_to_string(&paths.events)
            .map_err(|error| format!("cannot read journal {}: {error}", paths.events.display()))?;
        let mut events = Vec::new();
        for (index, line) in text.lines().enumerate() {
            if line.trim().is_empty() {
                continue;
            }
            let value = json::parse(line.as_bytes())
                .map_err(|error| format!("event line {} is not JSON: {error}", index + 1))?;
            let event = ExecutionEvent::from_json(&value)
                .map_err(|error| format!("event line {} is invalid: {error}", index + 1))?;
            events.push(event);
        }
        Ok(events)
    }

    /// Parse the journal for crash-consistency, reconstructing the available
    /// complete events and classifying truncation, corruption, missing result or
    /// missing/corrupt meta explicitly. Never treats a partial journal as
    /// authoritative evidence.
    pub fn journal_report(&self, paths: &RunPaths) -> JournalReport {
        let mut issues: Vec<String> = Vec::new();
        let meta_path = &paths.meta;
        let (meta_status, meta_error, meta) = if !meta_path.exists() {
            issues.push("meta.json is missing".to_string());
            (
                "missing".to_string(),
                Some(format!("meta.json is missing ({})", meta_path.display())),
                None,
            )
        } else {
            match fs::read(meta_path)
                .map_err(|error| format!("cannot read meta: {error}"))
                .and_then(|bytes| {
                    json::parse(&bytes).map_err(|error| format!("meta.json is not JSON: {error}"))
                })
                .and_then(|value| RunMeta::from_json(&value))
            {
                Ok(meta) => ("ok".to_string(), None, Some(meta)),
                Err(error) => {
                    issues.push(format!("meta.json is corrupt: {error}"));
                    ("corrupt".to_string(), Some(error), None)
                }
            }
        };

        let mut events: Vec<ExecutionEvent> = Vec::new();
        let mut complete_line_count = 0usize;
        let mut trailing_bytes = 0usize;
        let mut has_trailing_newline = false;
        let mut corrupt = false;
        let mut truncated = false;
        match fs::read(&paths.events) {
            Err(error) => {
                corrupt = true;
                issues.push(format!("journal is missing or unreadable: {error}"));
            }
            Ok(data) => {
                has_trailing_newline = data.last() == Some(&b'\n');
                let mut segments: Vec<&[u8]> = data.split(|byte| *byte == b'\n').collect();
                if has_trailing_newline {
                    segments.pop();
                }
                if data.is_empty() {
                    segments.clear();
                }
                let segment_count = segments.len();
                for (index, segment) in segments.into_iter().enumerate() {
                    let terminated = has_trailing_newline || index + 1 < segment_count;
                    if segment.iter().all(|byte| byte.is_ascii_whitespace()) {
                        continue;
                    }
                    let parsed = std::str::from_utf8(segment)
                        .map_err(|error| format!("not UTF-8: {error}"))
                        .and_then(|text| {
                            json::parse(text.as_bytes())
                                .map_err(|error| format!("not JSON: {error}"))
                        })
                        .and_then(|value| ExecutionEvent::from_json(&value));
                    match parsed {
                        Ok(event) => {
                            if !terminated {
                                truncated = true;
                                issues.push(format!(
                                    "final journal line ({index}) has no trailing newline; treated as truncated"
                                ));
                            }
                            if let Some(first) = events.first() {
                                if event.run_id != first.run_id
                                    || event.correlation_id != first.correlation_id
                                {
                                    corrupt = true;
                                    issues.push(format!(
                                        "journal line {} mixes run_id/correlation_id values ({} vs {})",
                                        index + 1,
                                        event.run_id,
                                        first.run_id
                                    ));
                                }
                            }
                            let expected = events.len() as u64;
                            if event.sequence != expected {
                                corrupt = true;
                                issues.push(format!(
                                    "journal line {} sequence {} is not contiguous (expected {})",
                                    index + 1,
                                    event.sequence,
                                    expected
                                ));
                            }
                            if terminated {
                                complete_line_count += 1;
                            }
                            events.push(event);
                        }
                        Err(error) => {
                            if !terminated {
                                truncated = true;
                                trailing_bytes = segment.len();
                                issues.push(format!(
                                    "final journal line is incomplete/truncated ({} byte(s) without newline): {error}",
                                    segment.len()
                                ));
                            } else {
                                corrupt = true;
                                issues.push(format!(
                                    "journal line {} is invalid: {error}",
                                    index + 1
                                ));
                            }
                        }
                    }
                }
            }
        }

        let result_present = paths.result.exists();
        let mut result_error = None;
        if result_present {
            match fs::read(&paths.result)
                .map_err(|error| format!("cannot read result: {error}"))
                .and_then(|bytes| {
                    json::parse(&bytes).map_err(|error| format!("result.json is not JSON: {error}"))
                }) {
                Ok(_) => {}
                Err(error) => {
                    issues.push(format!("result.json is corrupt: {error}"));
                    result_error = Some(error);
                }
            }
        }

        let status = if corrupt || meta_status != "ok" || result_error.is_some() {
            JournalCompleteness::Corrupt
        } else if truncated {
            JournalCompleteness::Truncated
        } else if let Some(meta) = meta.as_ref() {
            let terminal = matches!(
                meta.status.as_str(),
                "completed" | "failed" | "stopped" | "cancelled" | "canceled" | "paused"
            );
            if terminal && !result_present {
                issues.push(format!(
                    "meta.status is {} but result.json is missing",
                    meta.status
                ));
                JournalCompleteness::MissingResult
            } else if meta.status == "completed"
                && !events.iter().any(|event| event.event == "verdict")
            {
                issues.push(
                    "meta.status is completed but the journal has no verdict event".to_string(),
                );
                JournalCompleteness::Incomplete
            } else if meta.status == "running" && !crate::tools::proc::process_alive(meta.pid) {
                issues.push(format!(
                    "meta.status is running but pid {} is not alive and no terminal result was recorded",
                    meta.pid
                ));
                JournalCompleteness::Incomplete
            } else if events.is_empty() {
                issues.push("no execution events have been recorded yet".to_string());
                JournalCompleteness::Incomplete
            } else {
                JournalCompleteness::Complete
            }
        } else {
            JournalCompleteness::Corrupt
        };

        JournalReport {
            status,
            events,
            complete_line_count,
            trailing_bytes,
            has_trailing_newline,
            meta_status,
            meta_error,
            meta,
            result_present,
            result_error,
            issues,
        }
    }

    pub fn journal_sha256(&self, paths: &RunPaths) -> Result<String, String> {
        let bytes = fs::read(&paths.events)
            .map_err(|error| format!("cannot read journal for digest: {error}"))?;
        Ok(sha256::hex(&bytes))
    }

    pub fn write_result(&self, paths: &RunPaths, report: &Json) -> Result<(), String> {
        let encoded_len = json::encode(report).len() as u64 + 1;
        let bound = result_max_bytes();
        if encoded_len > bound {
            return Err(format!(
                "result.json byte bound exceeded ({} > {} bytes from {})",
                encoded_len, bound, RESULT_MAX_BYTES_ENV
            ));
        }
        write_json_atomic(&paths.result, report)
    }

    pub fn read_result(&self, paths: &RunPaths) -> Result<Option<Json>, String> {
        if !paths.result.exists() {
            return Ok(None);
        }
        let bytes = fs::read(&paths.result)
            .map_err(|error| format!("cannot read result {}: {error}", paths.result.display()))?;
        let value =
            json::parse(&bytes).map_err(|error| format!("result.json is not JSON: {error}"))?;
        Ok(Some(value))
    }

    pub fn update_meta(&self, paths: &RunPaths, meta: &RunMeta) -> Result<(), String> {
        write_json_atomic(&paths.meta, &meta.to_json())
    }

    pub fn read_meta(&self, paths: &RunPaths) -> Result<RunMeta, String> {
        let bytes = fs::read(&paths.meta)
            .map_err(|error| format!("cannot read meta {}: {error}", paths.meta.display()))?;
        let value =
            json::parse(&bytes).map_err(|error| format!("meta.json is not JSON: {error}"))?;
        RunMeta::from_json(&value)
    }

    /// Every run directory under `runs/`, sorted by `run_id`, including
    /// directories whose meta is missing or corrupt (with the error recorded).
    pub fn list_run_entries(&self) -> Result<Vec<RunEntry>, String> {
        let dir = self.runs_dir();
        if !dir.exists() {
            return Ok(Vec::new());
        }
        let mut entries: Vec<PathBuf> = fs::read_dir(&dir)
            .map_err(|error| format!("cannot read runs dir {}: {error}", dir.display()))?
            .filter_map(|entry| entry.ok().map(|entry| entry.path()))
            .filter(|path| path.is_dir())
            .collect();
        entries.sort();
        let mut runs = Vec::new();
        for path in entries {
            let run_id = path
                .file_name()
                .and_then(|name| name.to_str())
                .unwrap_or("")
                .to_string();
            let paths = RunPaths::for_dir(path);
            let (meta, meta_error) = match self.read_meta(&paths) {
                Ok(meta) => (Some(meta), None),
                Err(error) => (None, Some(error)),
            };
            runs.push(RunEntry {
                run_id,
                paths,
                meta,
                meta_error,
            });
        }
        runs.sort_by(|a, b| a.run_id.cmp(&b.run_id));
        Ok(runs)
    }

    /// Every readable run directory under `runs/`, sorted by `run_id`. A
    /// directory without a readable `meta.json` is reported as corrupt rather
    /// than silently hidden.
    pub fn list_runs(&self) -> Result<Vec<(RunMeta, RunPaths)>, String> {
        let mut runs = Vec::new();
        for entry in self.list_run_entries()? {
            match (entry.meta, entry.meta_error) {
                (Some(meta), _) => runs.push((meta, entry.paths)),
                (None, Some(error)) => {
                    return Err(format!(
                        "corrupt run directory {}: {error}",
                        entry.paths.dir.display()
                    ))
                }
                (None, None) => {
                    return Err(format!(
                        "corrupt run directory {}: missing meta",
                        entry.paths.dir.display()
                    ))
                }
            }
        }
        runs.sort_by(|a, b| a.0.run_id.cmp(&b.0.run_id));
        Ok(runs)
    }

    pub fn resolve_run(&self, selector: &str) -> Result<(RunMeta, RunPaths), String> {
        let runs = self.list_runs()?;
        if let Some((meta, paths)) = runs.iter().find(|(meta, _)| meta.run_id == selector) {
            return Ok((meta.clone(), paths.clone()));
        }
        let matches: Vec<&(RunMeta, RunPaths)> = runs
            .iter()
            .filter(|(meta, _)| meta.run_id.starts_with(selector))
            .collect();
        match matches.len() {
            0 => Err(format!("run {selector:?} not found")),
            1 => Ok((matches[0].0.clone(), matches[0].1.clone())),
            _ => Err(format!("run prefix {selector:?} is ambiguous")),
        }
    }

    pub fn run_dir_bytes(paths: &RunPaths) -> u64 {
        fn dir_bytes(path: &Path) -> u64 {
            let mut total = 0u64;
            if let Ok(entries) = fs::read_dir(path) {
                for entry in entries.flatten() {
                    let entry_path = entry.path();
                    match fs::symlink_metadata(&entry_path) {
                        Ok(meta) if meta.is_dir() => {
                            total = total.saturating_add(dir_bytes(&entry_path))
                        }
                        Ok(meta) if meta.is_file() => {
                            total = total.saturating_add(meta.len());
                        }
                        _ => {}
                    }
                }
            }
            total
        }
        dir_bytes(&paths.dir)
    }

    /// Deterministically prune old terminal runs until the retention bounds are
    /// met. Protected runs (active, newest, reuse sources, unreadable meta) are
    /// never removed. Returns the full deterministic selection result.
    pub fn prune(&self, policy: &RetentionPolicy, dry_run: bool) -> Result<PruneResult, String> {
        let entries = self.list_run_entries()?;
        let runs_before = entries.len();
        let mut bytes_before = 0u64;
        let mut sizes: BTreeMap<String, u64> = BTreeMap::new();
        for entry in &entries {
            let bytes = Self::run_dir_bytes(&entry.paths);
            sizes.insert(entry.run_id.clone(), bytes);
            bytes_before = bytes_before.saturating_add(bytes);
        }
        // Collect reuse-source references from every readable meta/result.
        let mut referenced_sources: BTreeSet<String> = BTreeSet::new();
        for entry in &entries {
            if let Some(meta) = &entry.meta {
                if let Some(source) = &meta.reused_from {
                    referenced_sources.insert(source.clone());
                }
            }
            if let Ok(Some(result)) = self.read_result(&entry.paths) {
                for key in ["reused_from"] {
                    if let Some(source) = result.get(key).and_then(Json::as_str) {
                        referenced_sources.insert(source.to_string());
                    }
                }
                if let Some(source) = result
                    .get("execution_reuse")
                    .and_then(|reuse| reuse.get("source_run_id"))
                    .and_then(Json::as_str)
                {
                    referenced_sources.insert(source.to_string());
                }
            }
        }
        // Newest readable run by (started_unix_ms, run_id).
        let latest_id = entries
            .iter()
            .filter_map(|entry| {
                entry
                    .meta
                    .as_ref()
                    .map(|meta| (meta.started_unix_ms, entry.run_id.clone()))
            })
            .max()
            .map(|(_, id)| id);

        let mut protected: Vec<(String, String)> = Vec::new();
        let mut candidates: Vec<(u64, String, u64)> = Vec::new();
        for entry in &entries {
            let reason = if entry.meta.is_none() {
                Some("unreadable-meta".to_string())
            } else if Some(&entry.run_id) == latest_id.as_ref() {
                Some("latest".to_string())
            } else if referenced_sources.contains(&entry.run_id) {
                Some("reuse-source".to_string())
            } else {
                let meta = entry.meta.as_ref().unwrap();
                if matches!(meta.status.as_str(), "running" | "paused") {
                    Some("active".to_string())
                } else if matches!(
                    meta.status.as_str(),
                    "completed" | "failed" | "stopped" | "cancelled" | "canceled"
                ) {
                    None
                } else {
                    Some(format!("status-{}", meta.status))
                }
            };
            if let Some(reason) = reason {
                protected.push((entry.run_id.clone(), reason));
            } else {
                let meta = entry.meta.as_ref().unwrap();
                let size = *sizes.get(&entry.run_id).unwrap_or(&0);
                candidates.push((meta.started_unix_ms, entry.run_id.clone(), size));
            }
        }
        candidates.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| a.1.cmp(&b.1)));

        let mut removed: Vec<String> = Vec::new();
        let mut removed_bytes = 0u64;
        let mut runs_after = runs_before;
        let mut bytes_after = bytes_before;
        for (_, run_id, size) in &candidates {
            if runs_after <= policy.max_runs && bytes_after <= policy.max_total_bytes {
                break;
            }
            removed.push(run_id.clone());
            removed_bytes = removed_bytes.saturating_add(*size);
            runs_after = runs_after.saturating_sub(1);
            bytes_after = bytes_after.saturating_sub(*size);
            if !dry_run {
                if let Ok(paths) = self.run_paths(run_id) {
                    fs::remove_dir_all(&paths.dir).map_err(|error| {
                        format!("cannot prune run {}: {error}", paths.dir.display())
                    })?;
                }
            }
        }
        let removed_set: BTreeSet<String> = removed.iter().cloned().collect();
        let retained: Vec<String> = entries
            .iter()
            .map(|entry| entry.run_id.clone())
            .filter(|id| !removed_set.contains(id))
            .collect();
        let within_bounds = runs_after <= policy.max_runs && bytes_after <= policy.max_total_bytes;
        Ok(PruneResult {
            removed,
            removed_bytes,
            retained,
            protected,
            bytes_before,
            bytes_after,
            runs_before,
            runs_after,
            within_bounds,
            dry_run,
            policy: policy.clone(),
        })
    }
}

pub fn validate_run_id(run_id: &str) -> Result<(), String> {
    if run_id.is_empty() || run_id.len() > 128 {
        return Err("run id must be 1..=128 characters".to_string());
    }
    if !run_id
        .chars()
        .all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '-' | '_' | '.'))
    {
        return Err(format!("run id {run_id:?} contains unsafe characters"));
    }
    if run_id == "." || run_id == ".." {
        return Err("run id must not be a path component".to_string());
    }
    Ok(())
}

pub fn now_unix_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_millis() as u64)
        .unwrap_or(0)
}

pub fn derive_run_id(spec_digest: &str, now_ms: u64, pid: u32) -> String {
    let material = format!("{spec_digest}:{now_ms}:{pid}");
    let digest = sha256::hex(material.as_bytes());
    format!("run-{now_ms}-{}", &digest[..12])
}

static TEMP_COUNTER: AtomicU64 = AtomicU64::new(0);

pub fn write_json_atomic(path: &Path, value: &Json) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)
            .map_err(|error| format!("cannot create {}: {error}", parent.display()))?;
    }
    let serial = TEMP_COUNTER.fetch_add(1, Ordering::SeqCst);
    let filename = path
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("json");
    let temp = path.with_file_name(format!(
        ".{filename}.tmp-{}-{}-{serial}",
        std::process::id(),
        now_unix_ms()
    ));
    let encoded = format!("{}\n", json::encode(value));
    {
        let mut file = File::create(&temp)
            .map_err(|error| format!("cannot write {}: {error}", temp.display()))?;
        file.write_all(encoded.as_bytes())
            .map_err(|error| format!("cannot write {}: {error}", temp.display()))?;
        file.flush()
            .map_err(|error| format!("cannot flush {}: {error}", temp.display()))?;
        file.sync_all()
            .map_err(|error| format!("cannot sync {}: {error}", temp.display()))?;
    }
    fs::rename(&temp, path).map_err(|error| {
        let _ = fs::remove_file(&temp);
        format!("cannot rename {}: {error}", path.display())
    })?;
    if let Some(parent) = path.parent() {
        if let Ok(dir) = File::open(parent) {
            let _ = dir.sync_all();
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_event(sequence: u64) -> ExecutionEvent {
        ExecutionEvent {
            schema_version: EXECUTION_EVENT_SCHEMA_VERSION,
            event: "phase.completed".to_string(),
            run_id: "run-test".to_string(),
            correlation_id: "corr-test".to_string(),
            sequence,
            phase: Phase::LoadSemantics.as_str().to_string(),
            obligation_id: None,
            target: Some("tests/fixtures/native/add_comm_8.cert".to_string()),
            elapsed_ms: 1.5,
            progress: Progress::measured(1, 9, "stage", "refcheck-diagnose"),
            eta: Eta::unavailable("no profile samples"),
            resources: Resources::sample(),
            metrics: BTreeMap::new(),
            error: None,
            detail: Some("ok".to_string()),
        }
    }

    #[test]
    fn event_round_trips_and_is_canonical() {
        let event = sample_event(3);
        let json = event.to_json();
        let encoded = json::encode(&json);
        let decoded = json::parse(encoded.as_bytes()).unwrap();
        let back = ExecutionEvent::from_json(&decoded).unwrap();
        assert_eq!(back.sequence, 3);
        assert_eq!(back.phase, "load_semantics");
        assert_eq!(back.resources.live_heap_bytes, None);
        assert!(back.resources.note.contains("not applicable"));
        assert_eq!(encoded, json::encode(&back.to_json()));
    }

    #[test]
    fn event_validates_against_checked_in_schema() {
        let schema_path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("schemas")
            .join("tekmerion.execution-event.v1.json");
        let event = sample_event(1).to_json();
        crate::tools::schema_validate::validate_file(&schema_path, &event)
            .expect("sample event validates against schemas/tekmerion.execution-event.v1.json");
    }

    fn all_variant_events() -> Vec<ExecutionEvent> {
        let minimal = ExecutionEvent {
            schema_version: EXECUTION_EVENT_SCHEMA_VERSION,
            event: "run.started".to_string(),
            run_id: "bench-0".to_string(),
            correlation_id: "corr-0".to_string(),
            sequence: 0,
            phase: Phase::LoadSemantics.as_str().to_string(),
            obligation_id: None,
            target: None,
            elapsed_ms: 0.0,
            progress: Progress::unavailable("no work"),
            eta: Eta::unavailable(""),
            resources: Resources::from_sample(crate::tools::proc::MemSample::default(), 0),
            metrics: BTreeMap::new(),
            error: None,
            detail: None,
        };

        let mut metrics = BTreeMap::new();
        metrics.insert("reused_from".to_string(), Json::Str("run-old".to_string()));
        metrics.insert("count".to_string(), Json::Num(42.0));
        metrics.insert("exact".to_string(), Json::UInt(18446744073709551615));
        metrics.insert(
            "escaped".to_string(),
            Json::Str(
                "quote \" backslash \\ newline\n tab\t control\u{0001} unicode λ".to_string(),
            ),
        );
        metrics.insert(
            "nested".to_string(),
            Json::object([
                ("b", Json::Bool(true)),
                (
                    "a",
                    Json::Arr(vec![
                        Json::Null,
                        Json::Num(1.25),
                        Json::Str("x".to_string()),
                    ]),
                ),
            ]),
        );
        let math_progress = MathematicalProgress {
            available: true,
            current_operation: Some("check lrat".to_string()),
            why_needed: Some("obligation".to_string()),
            latest_achievement: Some("step done".to_string()),
            determinacy: Determinacy::Determinate,
            unavailable_reason: None,
            progress_stopped: true,
            time_since_meaningful_progress_ms: Some(12.5),
            stall_threshold_ms: Some(5000),
            stall_note: Some("note".to_string()),
            source: "engine".to_string(),
        };
        metrics.insert("mathematical_progress".to_string(), math_progress.to_json());

        let populated = ExecutionEvent {
            schema_version: EXECUTION_EVENT_SCHEMA_VERSION,
            event: "obligation.completed".to_string(),
            run_id: "run-α".to_string(),
            correlation_id: "corr-β".to_string(),
            sequence: 7,
            phase: Phase::DischargeObligations.as_str().to_string(),
            obligation_id: Some("step:4".to_string()),
            target: Some("path/with\"quote.cert".to_string()),
            elapsed_ms: 123.456,
            progress: Progress::measured(4, 9, "obligation", "checker"),
            eta: Eta {
                lower_ms: Some(10.0),
                upper_ms: Some(20.0),
                point_ms: Some(15.5),
                confidence: Confidence::High,
                basis: "profile".to_string(),
            },
            resources: Resources {
                live_heap_bytes: Some(1024),
                rss_bytes: Some(2048),
                peak_rss_bytes: Some(4096),
                vm_size_bytes: Some(8192),
                sample_age_ms: Some(0),
                source: "/proc/self/status".to_string(),
                note: "real\nnote\u{0001}".to_string(),
            },
            metrics,
            error: Some(EventError {
                code: "E_TEST".to_string(),
                message: "broken \"thing\"".to_string(),
                recovery: Some("retry".to_string()),
                retryable: true,
            }),
            detail: Some("detail \"/\\ λ".to_string()),
        };

        let mut non_finite = sample_event(9);
        non_finite.elapsed_ms = f64::NAN;
        non_finite.eta.point_ms = Some(f64::INFINITY);
        non_finite.progress.completed = Some(u64::MAX);

        vec![minimal, sample_event(1), populated, non_finite]
    }

    #[test]
    fn direct_ndjson_writer_is_byte_identical_to_json_tree() {
        for event in all_variant_events() {
            let expected = json::encode(&event.to_json());
            let direct = event.to_ndjson_line();
            assert_eq!(direct, expected, "event sequence {}", event.sequence);

            let mut reused = String::from("stale bytes that must be overwritten");
            reused.clear();
            event.write_ndjson_into(&mut reused);
            assert_eq!(reused, expected, "reused buffer write");

            let parsed_exact = json::parse_exact(direct.as_bytes()).expect("valid JSON line");
            assert_eq!(
                json::encode(&parsed_exact),
                expected,
                "exact JSON round-trip preserves every value"
            );
            let parsed = json::parse(direct.as_bytes()).expect("valid JSON line");
            if !event.elapsed_ms.is_finite() {
                assert!(ExecutionEvent::from_json(&parsed).is_err());
                continue;
            }
            let back = ExecutionEvent::from_json(&parsed).expect("direct line round-trips");
            assert_eq!(back.sequence, event.sequence);
            assert_eq!(back.run_id, event.run_id);
            assert_eq!(back.correlation_id, event.correlation_id);
            assert_eq!(back.event, event.event);
            assert_eq!(back.phase, event.phase);
            assert_eq!(back.obligation_id, event.obligation_id);
            assert_eq!(back.target, event.target);
            assert_eq!(back.detail, event.detail);
            assert_eq!(back.progress.unit, event.progress.unit);
            assert_eq!(back.eta.basis, event.eta.basis);
            assert_eq!(back.resources.source, event.resources.source);
            assert_eq!(
                back.error
                    .as_ref()
                    .map(|e| (e.code.as_str(), e.message.as_str(), e.retryable)),
                event
                    .error
                    .as_ref()
                    .map(|e| (e.code.as_str(), e.message.as_str(), e.retryable))
            );
            assert_eq!(
                back.metrics.get("reused_from").and_then(Json::as_str),
                event.metrics.get("reused_from").and_then(Json::as_str)
            );
        }
    }

    #[test]
    fn direct_ndjson_writer_validates_against_schema_for_representative_events() {
        let schema_path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("schemas")
            .join("tekmerion.execution-event.v1.json");
        for event in all_variant_events().into_iter().take(3) {
            let line = event.to_ndjson_line();
            let parsed = json::parse(line.as_bytes()).unwrap();
            crate::tools::schema_validate::validate_file(&schema_path, &parsed).unwrap_or_else(
                |errors| {
                    panic!(
                        "schema validation failed for sequence {}: {errors:?}",
                        event.sequence
                    )
                },
            );
        }
    }

    #[test]
    fn direct_ndjson_writer_reuses_buffer_capacity() {
        let event = sample_event(2);
        let line = event.to_ndjson_line();
        let mut buffer = String::with_capacity(line.len() + 16);
        event.write_ndjson_into(&mut buffer);
        assert_eq!(buffer, line);
        let capacity = buffer.capacity();
        for _ in 0..8 {
            buffer.clear();
            event.write_ndjson_into(&mut buffer);
            assert_eq!(buffer, line);
            assert_eq!(
                buffer.capacity(),
                capacity,
                "capacity is reused without growth"
            );
        }
    }

    #[test]
    fn bounded_queue_drops_oldest_and_counts() {
        let mut queue = BoundedEventQueue::new(4);
        for sequence in 0..10 {
            queue.push(sample_event(sequence));
        }
        assert_eq!(queue.len(), 4);
        assert_eq!(queue.dropped, 6);
        assert_eq!(queue.enqueued, 10);
        let sequences: Vec<u64> = queue.iter().map(|event| event.sequence).collect();
        assert_eq!(sequences, vec![6, 7, 8, 9]);
    }

    #[test]
    fn run_store_round_trips_journal() {
        let dir = std::env::temp_dir().join(format!(
            "tekmerion-event-test-{}-{}",
            std::process::id(),
            now_unix_ms()
        ));
        let store = RunStore::new(&dir);
        let meta = RunMeta {
            schema: "tekmerion.run-meta/1".to_string(),
            run_id: "run-abc".to_string(),
            correlation_id: "corr".to_string(),
            operation: "verify".to_string(),
            target: "x".to_string(),
            target_kind: "certificate".to_string(),
            input_digest: Some("a".repeat(64)),
            spec_digest: "b".repeat(64),
            started_unix_ms: 1,
            updated_unix_ms: 1,
            status: "running".to_string(),
            verdict: None,
            exit_code: None,
            pid: 1,
            tool_version: "test".to_string(),
            spec: None,
            reused_from: None,
        };
        let paths = store.create_run(&meta).expect("create run");
        store.append_event(&paths, &sample_event(0)).unwrap();
        store.append_event(&paths, &sample_event(1)).unwrap();
        let events = store.read_events(&paths).unwrap();
        assert_eq!(events.len(), 2);
        assert_eq!(events[1].sequence, 1);
        let listed = store.list_runs().unwrap();
        assert_eq!(listed.len(), 1);
        let _ = fs::remove_dir_all(&dir);
    }
}

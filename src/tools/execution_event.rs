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

use std::collections::{BTreeMap, VecDeque};
use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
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

impl ExecutionEvent {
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
        json::encode(&self.to_json())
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
        Ok(ExecutionEvent {
            schema_version,
            event: string("event")?,
            run_id: string("run_id")?,
            correlation_id: string("correlation_id")?,
            sequence: number("sequence")?,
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
        Ok(paths)
    }

    pub fn append_event(&self, paths: &RunPaths, event: &ExecutionEvent) -> Result<(), String> {
        let mut file = OpenOptions::new()
            .create(true)
            .append(true)
            .open(&paths.events)
            .map_err(|error| format!("cannot open journal {}: {error}", paths.events.display()))?;
        let line = format!("{}\n", event.to_ndjson_line());
        file.write_all(line.as_bytes())
            .map_err(|error| format!("cannot append journal: {error}"))?;
        file.flush()
            .map_err(|error| format!("cannot flush journal: {error}"))?;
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

    pub fn journal_sha256(&self, paths: &RunPaths) -> Result<String, String> {
        let bytes = fs::read(&paths.events)
            .map_err(|error| format!("cannot read journal for digest: {error}"))?;
        Ok(sha256::hex(&bytes))
    }

    pub fn write_result(&self, paths: &RunPaths, report: &Json) -> Result<(), String> {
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

    /// Every run directory under `runs/`, sorted by `run_id`. A directory
    /// without `meta.json` is listed as `corrupt` rather than silently hidden.
    pub fn list_runs(&self) -> Result<Vec<(RunMeta, RunPaths)>, String> {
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
            let paths = RunPaths::for_dir(path);
            let meta = self.read_meta(&paths).map_err(|error| {
                format!("corrupt run directory {}: {error}", paths.dir.display())
            })?;
            runs.push((meta, paths));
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

pub fn write_json_atomic(path: &Path, value: &Json) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)
            .map_err(|error| format!("cannot create {}: {error}", parent.display()))?;
    }
    let temp = path.with_extension(format!("tmp-{}-{}", std::process::id(), now_unix_ms()));
    let encoded = format!("{}\n", json::encode(value));
    fs::write(&temp, encoded)
        .map_err(|error| format!("cannot write {}: {error}", temp.display()))?;
    fs::rename(&temp, path).map_err(|error| {
        let _ = fs::remove_file(&temp);
        format!("cannot rename {}: {error}", path.display())
    })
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

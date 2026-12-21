//! Renderer-independent observability: verdict semantics, authoritative
//! telemetry, completion reports and presentation layers (T11.130.4/.5/.7/.10).
//!
//! The core verification code returns a `CompletionReport` built from the
//! independent checker's actual result. Renderers only read events/reports;
//! they cannot alter a verdict, and a renderer error or panic is contained by
//! [`SafeRenderer`] without changing the report or exit code.

use std::collections::BTreeMap;
use std::io::{self, Write};

use crate::tools::diagnostics;
use crate::tools::execution_event::{Confidence, ExecutionEvent, MathematicalProgress, Phase};
use crate::tools::json::{self, Json};
use crate::tools::sha256;

pub const REPORT_SCHEMA: &str = "tekmerion.completion-report/1";
pub const REPORT_VERSION: u64 = 1;

/// Explicit completion verdict enum (T11.130.7). `Disproved` is reserved for
/// a validated refutation (e.g. a validated refusal record); a rejected
/// certificate or a missing proof is never mapped here.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Verdict {
    Verified,
    Disproved,
    Unsupported,
    Inconclusive,
    Interrupted,
    ResourceExhausted,
    InternalError,
}

impl Verdict {
    pub fn as_str(self) -> &'static str {
        match self {
            Verdict::Verified => "verified",
            Verdict::Disproved => "disproved",
            Verdict::Unsupported => "unsupported",
            Verdict::Inconclusive => "inconclusive",
            Verdict::Interrupted => "interrupted",
            Verdict::ResourceExhausted => "resource-exhausted",
            Verdict::InternalError => "internal-error",
        }
    }

    /// Stable process exit codes. 0/1/2/3/4/5/70 align with the reference API;
    /// 6/7/8 distinguish inconclusive/interrupted/resource-exhausted.
    pub fn exit_code(self) -> i32 {
        match self {
            Verdict::Verified => 0,
            Verdict::Disproved => 1,
            Verdict::Unsupported => 5,
            Verdict::Inconclusive => 6,
            Verdict::Interrupted => 7,
            Verdict::ResourceExhausted => 8,
            Verdict::InternalError => 70,
        }
    }

    /// A rejected proof/certificate is never a mathematical disproof.
    pub fn is_mathematical_disproof(self) -> bool {
        matches!(self, Verdict::Disproved)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ErrorClass {
    InvalidInput,
    NotFound,
    UnknownOperation,
    Refused,
    Unsupported,
    Inconclusive,
    Interrupted,
    ResourceExhausted,
    Internal,
}

impl ErrorClass {
    pub fn code(self) -> &'static str {
        match self {
            ErrorClass::InvalidInput => "invalid-input",
            ErrorClass::NotFound => "not-found",
            ErrorClass::UnknownOperation => "unknown-operation",
            ErrorClass::Refused => "refused",
            ErrorClass::Unsupported => "unsupported",
            ErrorClass::Inconclusive => "inconclusive",
            ErrorClass::Interrupted => "interrupted",
            ErrorClass::ResourceExhausted => "resource-exhausted",
            ErrorClass::Internal => "internal",
        }
    }

    pub fn exit_code(self) -> i32 {
        match self {
            ErrorClass::InvalidInput => 2,
            ErrorClass::NotFound => 3,
            ErrorClass::UnknownOperation => 4,
            ErrorClass::Refused => 5,
            ErrorClass::Unsupported => 5,
            ErrorClass::Inconclusive => 6,
            ErrorClass::Interrupted => 7,
            ErrorClass::ResourceExhausted => 8,
            ErrorClass::Internal => 70,
        }
    }
}

#[derive(Clone, Debug)]
pub struct StructuredError {
    pub class: ErrorClass,
    pub message: String,
    pub recovery: Option<String>,
    pub retryable: bool,
    pub correlation_id: Option<String>,
    pub detail: Option<Json>,
    /// Optional context-derived recovery command. It is validated against the
    /// supported CLI surface before being exposed as a valid command.
    pub recovery_command: Option<String>,
    /// Optional explicit location context (phase/stage/file/branch/dependency/
    /// target/operation). Missing fields remain null with a stated reason.
    pub location: Option<Json>,
}

impl StructuredError {
    pub fn new(class: ErrorClass, message: impl Into<String>) -> Self {
        StructuredError {
            class,
            message: message.into(),
            recovery: None,
            retryable: false,
            correlation_id: None,
            detail: None,
            recovery_command: None,
            location: None,
        }
    }

    pub fn with_recovery(mut self, recovery: impl Into<String>) -> Self {
        self.recovery = Some(recovery.into());
        self
    }

    pub fn with_recovery_command(mut self, command: impl Into<String>) -> Self {
        self.recovery_command = Some(command.into());
        self
    }

    pub fn with_detail(mut self, detail: Json) -> Self {
        self.detail = Some(detail);
        self
    }

    pub fn with_correlation(mut self, correlation_id: impl Into<String>) -> Self {
        self.correlation_id = Some(correlation_id.into());
        self
    }

    pub fn with_location(mut self, location: Json) -> Self {
        self.location = Some(location);
        self
    }

    /// Self-explaining five-question diagnostic for this error.
    pub fn diagnostic_json(&self) -> Json {
        let outcome = crate::tools::cli_contract::classify_error(self.class);
        let detail = self.detail.as_ref();
        let reason_code = detail
            .and_then(|value| value.get("reason_code"))
            .and_then(Json::as_str)
            .map(str::to_string)
            .unwrap_or_else(|| self.class.code().to_string());
        let failure_kind = detail
            .and_then(|value| value.get("failure_kind"))
            .and_then(Json::as_str);
        let spec = diagnostics::for_error_class(
            self.class.code(),
            Some(reason_code.as_str()),
            failure_kind,
        );
        let location = self
            .location
            .clone()
            .unwrap_or_else(|| structured_error_location(detail));
        let validated_command = self.recovery_command.as_ref().and_then(|command| {
            diagnostics::validate_recovery_command(command)
                .ok()
                .map(|()| command.clone())
        });
        let next_actions = crate::tools::cli_contract::next_actions_for_with_command(
            outcome,
            None,
            validated_command.clone(),
        );
        let no_command_reason = if validated_command.is_some() {
            Json::Null
        } else if self.recovery_command.is_some() {
            Json::Str(
                "the proposed recovery command is not supported by the current CLI surface and was withheld"
                    .to_string(),
            )
        } else {
            Json::Str(
                "no single supported recovery command is available from this error context; see the recovery advice and next_actions"
                    .to_string(),
            )
        };
        let what_remains_valid = Json::object([
            (
                "committed_evidence_preserved",
                Json::Str("true".to_string()),
            ),
            (
                "detail",
                Json::Str(
                    "the CLI is read-only over committed repository evidence; no committed evidence or partial mathematical result is modified or claimed on this error path"
                        .to_string(),
                ),
            ),
            ("checkpoint_saved", Json::Str("unknown".to_string())),
            (
                "checkpoint_note",
                Json::Str("no run checkpoint is recorded on this error path".to_string()),
            ),
        ]);
        let what_next = Json::object([
            (
                "recovery",
                self.recovery.clone().map(Json::Str).unwrap_or(Json::Null),
            ),
            (
                "command",
                validated_command
                    .clone()
                    .map(Json::Str)
                    .unwrap_or(Json::Null),
            ),
            ("command_valid", Json::Bool(validated_command.is_some())),
            ("reason_if_no_command", no_command_reason),
            ("next_actions", Json::Arr(next_actions)),
        ]);
        Json::object([
            ("schema", Json::Str("tekmerion.diagnostic/1".to_string())),
            ("code", Json::Str(spec.code.to_string())),
            ("id", Json::Str(spec.id.to_string())),
            ("category", Json::Str(spec.category.to_string())),
            ("summary", Json::Str(spec.summary.to_string())),
            ("outcome_class", Json::Str(outcome.name().to_string())),
            ("error_class", Json::Str(self.class.code().to_string())),
            ("what_happened", Json::Str(self.message.clone())),
            ("where", location),
            (
                "why",
                Json::object([
                    ("reason_code", Json::Str(reason_code)),
                    ("summary", Json::Str(spec.summary.to_string())),
                    ("obstruction", detail.cloned().unwrap_or(Json::Null)),
                ]),
            ),
            ("what_remains_valid", what_remains_valid),
            ("what_next", what_next),
        ])
    }

    pub fn to_json(&self) -> Json {
        let mut map = BTreeMap::new();
        map.insert(
            "schema".into(),
            Json::Str("tekmerion.cli-error/1".to_string()),
        );
        map.insert("error".into(), Json::Bool(true));
        map.insert("code".into(), Json::Str(self.class.code().to_string()));
        map.insert("exit_code".into(), Json::Num(self.class.exit_code() as f64));
        map.insert("message".into(), Json::Str(self.message.clone()));
        map.insert(
            "recovery".into(),
            self.recovery.clone().map(Json::Str).unwrap_or(Json::Null),
        );
        map.insert(
            "recovery_command".into(),
            self.recovery_command
                .as_ref()
                .filter(|command| diagnostics::validate_recovery_command(command).is_ok())
                .cloned()
                .map(Json::Str)
                .unwrap_or(Json::Null),
        );
        map.insert("retryable".into(), Json::Bool(self.retryable));
        let outcome = crate::tools::cli_contract::classify_error(self.class);
        map.insert(
            "outcome_class".into(),
            Json::Str(outcome.name().to_string()),
        );
        map.insert(
            "outcome_taxonomy".into(),
            Json::Str(crate::tools::cli_contract::OUTCOME_TAXONOMY_SCHEMA.to_string()),
        );
        map.insert(
            "retry_permitted".into(),
            Json::Bool(outcome.retry_permitted()),
        );
        map.insert(
            "allowed_actions".into(),
            Json::Arr(
                outcome
                    .recovery_actions()
                    .iter()
                    .map(|action| Json::Str((*action).to_string()))
                    .collect(),
            ),
        );
        let validated_command = self.recovery_command.as_ref().and_then(|command| {
            diagnostics::validate_recovery_command(command)
                .ok()
                .map(|()| command.clone())
        });
        map.insert(
            "next_actions".into(),
            Json::Arr(crate::tools::cli_contract::next_actions_for_with_command(
                outcome,
                None,
                validated_command,
            )),
        );
        let obstruction = match &self.detail {
            Some(value) => value.clone(),
            None => Json::Null,
        };
        map.insert("obstruction".into(), obstruction);
        map.insert(
            "correlation_id".into(),
            self.correlation_id
                .clone()
                .map(Json::Str)
                .unwrap_or(Json::Null),
        );
        map.insert("detail".into(), self.detail.clone().unwrap_or(Json::Null));
        let diagnostic = self.diagnostic_json();
        let diagnostic_code = diagnostic
            .get("code")
            .and_then(Json::as_str)
            .unwrap_or("TKM-E0109")
            .to_string();
        map.insert("diagnostic_code".into(), Json::Str(diagnostic_code));
        map.insert("diagnostic".into(), diagnostic);
        Json::Obj(map)
    }

    pub fn to_event_error(&self) -> crate::tools::execution_event::EventError {
        crate::tools::execution_event::EventError {
            code: self.class.code().to_string(),
            message: self.message.clone(),
            recovery: self.recovery.clone(),
            retryable: self.retryable,
        }
    }

    pub fn render_human(&self) -> String {
        let diagnostic = self.diagnostic_json();
        let code = diagnostic
            .get("code")
            .and_then(Json::as_str)
            .unwrap_or("TKM-E0109");
        let mut out = format!("error [{}] ({}): {}", self.class.code(), code, self.message);
        let outcome = crate::tools::cli_contract::classify_error(self.class);
        out.push_str(&format!("\noutcome_class: {}", outcome.name()));
        out.push_str(&format!("\ndiagnostic_code: {code}"));
        out.push_str(&format!("\nwhat_happened: {}", self.message));
        if let Some(where_doc) = diagnostic.get("where") {
            out.push_str(&format!("\nwhere: {}", render_location_human(where_doc)));
        }
        if let Some(why) = diagnostic.get("why") {
            let reason_code = why.get("reason_code").and_then(Json::as_str).unwrap_or("-");
            out.push_str(&format!("\nwhy: reason_code={reason_code}"));
            if let Some(detail) = &self.detail {
                out.push_str(&format!(" obstruction={}", json::encode(detail)));
            }
        }
        if let Some(valid) = diagnostic.get("what_remains_valid") {
            out.push_str(&format!(
                "\nwhat_remains_valid: committed_evidence_preserved={} checkpoint_saved={} detail={}",
                valid
                    .get("committed_evidence_preserved")
                    .and_then(Json::as_str)
                    .unwrap_or("unknown"),
                valid
                    .get("checkpoint_saved")
                    .and_then(Json::as_str)
                    .unwrap_or("unknown"),
                valid.get("detail").and_then(Json::as_str).unwrap_or("")
            ));
        }
        if let Some(next) = diagnostic.get("what_next") {
            let command = next.get("command").and_then(Json::as_str);
            if let Some(command) = command {
                out.push_str(&format!("\nwhat_next: command={command}"));
            } else {
                out.push_str(&format!(
                    "\nwhat_next: no supported recovery command ({})",
                    next.get("reason_if_no_command")
                        .and_then(Json::as_str)
                        .unwrap_or("no command available")
                ));
            }
        }
        if let Some(recovery) = &self.recovery {
            out.push_str(&format!("\nrecovery: {recovery}"));
        }
        if let Some(correlation) = &self.correlation_id {
            out.push_str(&format!("\ncorrelation_id: {correlation}"));
        }
        out
    }
}

fn structured_error_location(detail: Option<&Json>) -> Json {
    let value = |field: &str| -> Option<String> {
        detail
            .and_then(|value| value.get(field))
            .and_then(Json::as_str)
            .map(str::to_string)
    };
    let keys = [
        "phase",
        "stage",
        "file",
        "branch",
        "dependency",
        "target",
        "operation",
    ];
    let known: Vec<(String, Option<String>)> = keys
        .iter()
        .map(|key| ((*key).to_string(), value(key)))
        .collect();
    let mut map = BTreeMap::new();
    let mut unknown = BTreeMap::new();
    for (key, value) in known {
        match value {
            Some(value) if !value.trim().is_empty() => {
                map.insert(key, Json::Str(value));
            }
            _ => {
                map.insert(key.clone(), Json::Null);
                unknown.insert(
                    key,
                    Json::Str("not recorded on this error path".to_string()),
                );
            }
        }
    }
    map.insert("unknown_reasons".into(), Json::Obj(unknown));
    Json::Obj(map)
}

fn render_location_human(location: &Json) -> String {
    let mut parts = Vec::new();
    for field in diagnostic_location_fields() {
        let value = location
            .get(field)
            .and_then(Json::as_str)
            .map(str::to_string)
            .unwrap_or_else(|| "unavailable".to_string());
        parts.push(format!("{field}={value}"));
    }
    parts.join(" ")
}

fn diagnostic_location_fields() -> [&'static str; 7] {
    [
        "phase",
        "stage",
        "file",
        "branch",
        "dependency",
        "target",
        "operation",
    ]
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OutputFormat {
    Human,
    Json,
    Ndjson,
}

impl OutputFormat {
    pub fn parse(value: &str) -> Option<OutputFormat> {
        match value.trim().to_ascii_lowercase().as_str() {
            "human" | "text" => Some(OutputFormat::Human),
            "json" => Some(OutputFormat::Json),
            "ndjson" => Some(OutputFormat::Ndjson),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            OutputFormat::Human => "human",
            OutputFormat::Json => "json",
            OutputFormat::Ndjson => "ndjson",
        }
    }
}

/// Presentation level selected explicitly (`--presentation`) or mapped from
/// existing flags. All levels render the same execution events, completion
/// report and run-journal data; presentation never changes verdicts or event
/// semantics.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Presentation {
    Compact,
    Detailed,
    Interactive,
}

impl Presentation {
    pub fn parse(value: &str) -> Option<Presentation> {
        match value.trim().to_ascii_lowercase().as_str() {
            "compact" => Some(Presentation::Compact),
            "detailed" => Some(Presentation::Detailed),
            "interactive" => Some(Presentation::Interactive),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Presentation::Compact => "compact",
            Presentation::Detailed => "detailed",
            Presentation::Interactive => "interactive",
        }
    }

    pub fn description(self) -> &'static str {
        match self {
            Presentation::Compact => "essential phase, progress, semantic mathematics and result",
            Presentation::Detailed => {
                "expanded phases, dependencies, resources, diagnostics and field notes"
            }
            Presentation::Interactive => {
                "TTY-adaptive animated view with capped refresh and clean non-TTY degradation"
            }
        }
    }
}

/// Adaptive presentation tier selected from elapsed execution duration.
/// Deterministic: depends only on the event's recorded elapsed_ms.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AdaptiveTier {
    /// < 150 ms: immediate result, no animation.
    Immediate,
    /// 150 ms - 2 s: compact activity indicator.
    CompactActivity,
    /// 2 s - 30 s: phase/progress/elapsed updates.
    PhaseProgress,
    /// > 30 s: ETA/resources/current mathematical activity (or explicit
    /// unavailable aggregate when no concurrent-worker data exists).
    Extended,
}

impl AdaptiveTier {
    pub fn as_str(self) -> &'static str {
        match self {
            AdaptiveTier::Immediate => "immediate",
            AdaptiveTier::CompactActivity => "compact-activity",
            AdaptiveTier::PhaseProgress => "phase-progress",
            AdaptiveTier::Extended => "extended",
        }
    }
}

/// Deterministic adaptive tier threshold (<150 ms, 150 ms-2 s, 2-30 s, >30 s).
pub fn adaptive_tier(elapsed_ms: f64) -> AdaptiveTier {
    if !elapsed_ms.is_finite() || elapsed_ms < 150.0 {
        AdaptiveTier::Immediate
    } else if elapsed_ms < 2_000.0 {
        AdaptiveTier::CompactActivity
    } else if elapsed_ms < 30_000.0 {
        AdaptiveTier::PhaseProgress
    } else {
        AdaptiveTier::Extended
    }
}

/// Presentation-only styling theme for human output.
///
/// Themes never change verdicts, semantic text, event fields or JSON/NDJSON
/// bytes; they only select ANSI styling when color is enabled. Non-TTY and
/// `NO_COLOR` output emits zero ANSI escape sequences for every theme.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Theme {
    #[default]
    Default,
    Monochrome,
    HighContrast,
}

impl Theme {
    pub fn parse(value: &str) -> Option<Theme> {
        match value.trim().to_ascii_lowercase().as_str() {
            "default" | "standard" => Some(Theme::Default),
            "monochrome" | "mono" | "plain" => Some(Theme::Monochrome),
            "high-contrast" | "high_contrast" | "highcontrast" | "contrast" => {
                Some(Theme::HighContrast)
            }
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Theme::Default => "default",
            Theme::Monochrome => "monochrome",
            Theme::HighContrast => "high-contrast",
        }
    }

    pub fn description(self) -> &'static str {
        match self {
            Theme::Default => "existing ANSI palette when color is enabled",
            Theme::Monochrome => "no ANSI styling; semantic text only",
            Theme::HighContrast => "bold/bright ANSI palette when color is enabled",
        }
    }

    /// Read `TEKMERION_THEME`. Unknown values fail closed so the caller can
    /// return a structured invalid-input error instead of silently guessing.
    pub fn from_env() -> Result<Option<Theme>, String> {
        match std::env::var("TEKMERION_THEME") {
            Ok(value) if !value.trim().is_empty() => {
                Theme::parse(&value).map(Some).ok_or_else(|| {
                    format!(
                    "unknown TEKMERION_THEME {value:?}; expected default|monochrome|high-contrast"
                )
                })
            }
            _ => Ok(None),
        }
    }
}

/// Apply a theme to a piece of styled text. `enabled` is the effective color
/// gate (already false off-TTY, in CI, under NO_COLOR, and for monochrome).
pub fn paint_with_theme(text: &str, default_code: &str, enabled: bool, theme: Theme) -> String {
    if !enabled || text.is_empty() || theme == Theme::Monochrome {
        return text.to_string();
    }
    let code = match theme {
        Theme::Default => default_code,
        Theme::Monochrome => return text.to_string(),
        Theme::HighContrast => match default_code {
            "36" => "1;96",
            "31" => "1;91",
            "33" => "1;93",
            "32" => "1;92",
            "35" => "1;95",
            "2" => "1;37",
            other => other,
        },
    };
    format!("\x1b[{code}m{text}\x1b[0m")
}

#[derive(Clone, Debug)]
pub struct RenderOptions {
    pub format: OutputFormat,
    pub verbose: bool,
    pub quiet: bool,
    pub color: bool,
    pub ascii: bool,
    pub reduced_motion: bool,
    pub tty: bool,
    pub ci: bool,
    pub width: usize,
    pub sparkline: bool,
    pub interactive: bool,
    pub presentation: Presentation,
    pub theme: Theme,
    /// When true (tests/embedded callers) `width` is authoritative and is not
    /// re-read from the live terminal/COLUMNS on every refresh.
    pub fixed_width: bool,
}

impl RenderOptions {
    pub fn detect(
        format: OutputFormat,
        verbose: bool,
        quiet: bool,
        color_override: Option<bool>,
        ascii_override: bool,
        reduced_motion_override: bool,
    ) -> Self {
        Self::detect_for(
            format,
            verbose,
            quiet,
            color_override,
            ascii_override,
            reduced_motion_override,
            Presentation::Compact,
            false,
            false,
        )
    }

    #[allow(clippy::too_many_arguments)]
    pub fn detect_for(
        format: OutputFormat,
        verbose: bool,
        quiet: bool,
        color_override: Option<bool>,
        ascii_override: bool,
        reduced_motion_override: bool,
        presentation: Presentation,
        non_interactive: bool,
        reproducible: bool,
    ) -> Self {
        let tty = crate::tools::proc::stderr_is_terminal();
        let ci = crate::tools::proc::ci_detected();
        let no_color = crate::tools::proc::no_color_env();
        // Zero ANSI escapes off-TTY, in CI and under NO_COLOR regardless of
        // --color or --theme; themes only style an otherwise-enabled TTY.
        let color = match color_override {
            Some(force) => force && tty && !ci && !no_color,
            None => tty && !ci && !no_color,
        };
        let term_dumb = std::env::var("TERM")
            .map(|value| value.trim().eq_ignore_ascii_case("dumb"))
            .unwrap_or(false);
        let ascii = ascii_override
            || term_dumb
            || std::env::var("TEKMERION_ASCII")
                .is_ok_and(|v| v == "1" || v.eq_ignore_ascii_case("true"));
        let mut reduced_motion =
            reduced_motion_override || crate::tools::proc::reduced_motion_env() || ci;
        if non_interactive || reproducible {
            reduced_motion = true;
        }
        let width = crate::tools::proc::terminal_width();
        let interactive = format == OutputFormat::Human
            && presentation == Presentation::Interactive
            && tty
            && !ci
            && !reduced_motion
            && !quiet
            && !non_interactive
            && !reproducible;
        RenderOptions {
            format,
            verbose,
            quiet,
            color,
            ascii,
            reduced_motion,
            tty,
            ci,
            width,
            sparkline: width >= 40 && !reduced_motion,
            interactive,
            presentation,
            theme: Theme::Default,
            fixed_width: false,
        }
    }

    /// Apply a presentation theme. Monochrome suppresses all ANSI styling; no
    /// theme can enable escapes off-TTY, in CI or under NO_COLOR.
    pub fn with_theme(mut self, theme: Theme) -> Self {
        self.theme = theme;
        if theme == Theme::Monochrome {
            self.color = false;
        }
        if !self.tty || self.ci || crate::tools::proc::no_color_env() {
            self.color = false;
        }
        self
    }

    /// Effective content level. Interactive degrades to detailed/compact when
    /// animation is unavailable (non-TTY, CI, reduced motion, quiet, etc.).
    pub fn effective_presentation(&self) -> Presentation {
        match self.format {
            OutputFormat::Human => {
                if self.interactive {
                    Presentation::Interactive
                } else if self.presentation == Presentation::Interactive {
                    if self.verbose {
                        Presentation::Detailed
                    } else {
                        Presentation::Compact
                    }
                } else {
                    self.presentation
                }
            }
            OutputFormat::Json | OutputFormat::Ndjson => self.presentation,
        }
    }

    pub fn mode_name(&self) -> &'static str {
        match self.format {
            OutputFormat::Human => {
                if self.interactive {
                    "human-interactive"
                } else {
                    match self.presentation {
                        Presentation::Compact => "human-compact",
                        Presentation::Detailed => "human-detailed",
                        Presentation::Interactive => "human-interactive-disabled",
                    }
                }
            }
            OutputFormat::Json => "json",
            OutputFormat::Ndjson => "ndjson",
        }
    }
}

/// Authoritative mathematical observability telemetry (T11.130.5). Every
/// metric is either measured from the executed operation or explicit null with
/// a reason in `unavailable`.
#[derive(Clone, Debug)]
pub struct Telemetry {
    pub obligations_required: Option<u64>,
    pub obligations_discharged: Option<u64>,
    pub active_branches: Option<u64>,
    pub impossible_branches_eliminated: Option<u64>,
    pub reusable_lemmas: Option<u64>,
    pub cache_hits: u64,
    pub cache_misses: u64,
    pub cache_hit_rate: Option<f64>,
    pub speculative_transactions_rolled_back: Option<u64>,
    pub state_reclaimed_bytes: Option<u64>,
    pub unresolved_obstructions: Option<u64>,
    pub independent_checker_verdict: Option<String>,
    pub event_queue_capacity: usize,
    pub event_queue_dropped: u64,
    pub journal_events: u64,
    pub unavailable: BTreeMap<String, String>,
}

impl Default for Telemetry {
    fn default() -> Self {
        let mut unavailable = BTreeMap::new();
        unavailable.insert(
            "active_branches".to_string(),
            "native certificate checker does not expose a branch-search state".to_string(),
        );
        unavailable.insert(
            "impossible_branches_eliminated".to_string(),
            "native certificate checker does not expose branch elimination counters".to_string(),
        );
        unavailable.insert(
            "reusable_lemmas".to_string(),
            "native certificate checker does not perform lemma discovery".to_string(),
        );
        unavailable.insert(
            "speculative_transactions_rolled_back".to_string(),
            "native certificate checker is non-transactional".to_string(),
        );
        unavailable.insert(
            "state_reclaimed_bytes".to_string(),
            "no persistent derivation state is retained by the native checker".to_string(),
        );
        unavailable.insert(
            "unresolved_obstructions".to_string(),
            "not computed for this operation".to_string(),
        );
        Telemetry {
            obligations_required: None,
            obligations_discharged: None,
            active_branches: None,
            impossible_branches_eliminated: None,
            reusable_lemmas: None,
            cache_hits: 0,
            cache_misses: 0,
            cache_hit_rate: None,
            speculative_transactions_rolled_back: None,
            state_reclaimed_bytes: None,
            unresolved_obstructions: None,
            independent_checker_verdict: None,
            event_queue_capacity: crate::tools::execution_event::EVENT_QUEUE_CAPACITY,
            event_queue_dropped: 0,
            journal_events: 0,
            unavailable,
        }
    }
}

impl Telemetry {
    pub fn set_available(&mut self, field: &str) {
        self.unavailable.remove(field);
    }

    pub fn set_cache(&mut self, hits: u64, misses: u64) {
        self.cache_hits = hits;
        self.cache_misses = misses;
        let total = hits + misses;
        self.cache_hit_rate = if total > 0 {
            Some(((hits as f64 / total as f64) * 10000.0).round() / 10000.0)
        } else {
            None
        };
    }

    pub fn to_json(&self) -> Json {
        let mut map = BTreeMap::new();
        let opt = |value: Option<u64>| value.map(|n| Json::Num(n as f64)).unwrap_or(Json::Null);
        map.insert(
            "obligations_required".into(),
            opt(self.obligations_required),
        );
        map.insert(
            "obligations_discharged".into(),
            opt(self.obligations_discharged),
        );
        map.insert("active_branches".into(), opt(self.active_branches));
        map.insert(
            "impossible_branches_eliminated".into(),
            opt(self.impossible_branches_eliminated),
        );
        map.insert("reusable_lemmas".into(), opt(self.reusable_lemmas));
        map.insert("cache_hits".into(), Json::Num(self.cache_hits as f64));
        map.insert("cache_misses".into(), Json::Num(self.cache_misses as f64));
        map.insert(
            "cache_hit_rate".into(),
            self.cache_hit_rate.map(Json::Num).unwrap_or(Json::Null),
        );
        map.insert(
            "speculative_transactions_rolled_back".into(),
            opt(self.speculative_transactions_rolled_back),
        );
        map.insert(
            "state_reclaimed_bytes".into(),
            opt(self.state_reclaimed_bytes),
        );
        map.insert(
            "unresolved_obstructions".into(),
            opt(self.unresolved_obstructions),
        );
        map.insert(
            "independent_checker_verdict".into(),
            self.independent_checker_verdict
                .clone()
                .map(Json::Str)
                .unwrap_or(Json::Null),
        );
        map.insert(
            "event_queue_capacity".into(),
            Json::Num(self.event_queue_capacity as f64),
        );
        map.insert(
            "event_queue_dropped".into(),
            Json::Num(self.event_queue_dropped as f64),
        );
        map.insert(
            "journal_events".into(),
            Json::Num(self.journal_events as f64),
        );
        let mut unavailable = BTreeMap::new();
        for (key, reason) in &self.unavailable {
            unavailable.insert(key.clone(), Json::Str(reason.clone()));
        }
        map.insert("unavailable".into(), Json::Obj(unavailable));
        Json::Obj(map)
    }

    pub fn from_json(value: &Json) -> Telemetry {
        let mut telemetry = Telemetry::default();
        let Some(obj) = value.as_obj() else {
            return telemetry;
        };
        let opt_u64 = |key: &str| match obj.get(key) {
            Some(Json::Num(n)) => Some(*n as u64),
            _ => None,
        };
        telemetry.obligations_required = opt_u64("obligations_required");
        telemetry.obligations_discharged = opt_u64("obligations_discharged");
        telemetry.active_branches = opt_u64("active_branches");
        telemetry.impossible_branches_eliminated = opt_u64("impossible_branches_eliminated");
        telemetry.reusable_lemmas = opt_u64("reusable_lemmas");
        telemetry.cache_hits = opt_u64("cache_hits").unwrap_or(0);
        telemetry.cache_misses = opt_u64("cache_misses").unwrap_or(0);
        telemetry.cache_hit_rate = match obj.get("cache_hit_rate") {
            Some(Json::Num(n)) => Some(*n),
            _ => None,
        };
        telemetry.speculative_transactions_rolled_back =
            opt_u64("speculative_transactions_rolled_back");
        telemetry.state_reclaimed_bytes = opt_u64("state_reclaimed_bytes");
        telemetry.unresolved_obstructions = opt_u64("unresolved_obstructions");
        telemetry.independent_checker_verdict = obj
            .get("independent_checker_verdict")
            .and_then(Json::as_str)
            .map(str::to_string);
        telemetry.event_queue_capacity = opt_u64("event_queue_capacity").unwrap_or(0) as usize;
        telemetry.event_queue_dropped = opt_u64("event_queue_dropped").unwrap_or(0);
        telemetry.journal_events = opt_u64("journal_events").unwrap_or(0);
        if let Some(Json::Obj(map)) = obj.get("unavailable") {
            telemetry.unavailable.clear();
            for (key, value) in map {
                if let Some(reason) = value.as_str() {
                    telemetry
                        .unavailable
                        .insert(key.clone(), reason.to_string());
                }
            }
        }
        telemetry
    }

    /// Metrics snapshot embedded in events (`metrics` field).
    pub fn to_event_metrics(&self) -> BTreeMap<String, Json> {
        let Json::Obj(map) = self.to_json() else {
            return BTreeMap::new();
        };
        map
    }
}

#[derive(Clone, Debug)]
pub struct ObligationsReport {
    pub required: Option<u64>,
    pub discharged: Option<u64>,
    pub unresolved: Option<u64>,
    pub unit: String,
    pub note: Option<String>,
}

#[derive(Clone, Debug)]
pub struct CheckerReport {
    pub name: String,
    pub verdict: Option<String>,
    pub detail: Option<String>,
    pub authority: String,
}

#[derive(Clone, Debug)]
pub struct CertificateIntegrity {
    pub file_sha256: Option<String>,
    pub intact: Option<bool>,
    pub blobs: Option<Vec<Json>>,
    pub stages: Option<Vec<Json>>,
    pub note: Option<String>,
}

#[derive(Clone, Debug)]
pub struct EvidencePersistence {
    pub state_dir: String,
    pub journal_path: Option<String>,
    pub journal_sha256: Option<String>,
    pub result_path: Option<String>,
    pub persisted: bool,
    pub note: Option<String>,
}

#[derive(Clone, Debug)]
pub struct CacheReuse {
    pub hit: bool,
    pub hits: u64,
    pub misses: u64,
    pub hit_rate: Option<f64>,
    pub note: String,
}

#[derive(Clone, Debug)]
pub struct BudgetReport {
    pub timeout_ms: Option<u64>,
    pub memory_limit_bytes: Option<u64>,
    pub cpu_limit_ms: Option<u64>,
    pub cpu_time_ms: Option<u64>,
    pub elapsed_ms: f64,
    pub time_exceeded: bool,
    pub memory_exceeded: bool,
    pub cpu_exceeded: bool,
    pub mechanism: String,
}

#[derive(Clone, Debug)]
pub struct RendererReport {
    pub mode: String,
    pub degraded: bool,
    pub detail: Option<String>,
}

#[derive(Clone, Debug)]
pub struct CompletionReport {
    pub run_id: String,
    pub correlation_id: String,
    pub operation: String,
    pub target: String,
    pub target_kind: String,
    pub verdict: Verdict,
    pub reason_code: String,
    pub reason_message: String,
    pub failure_kind: Option<String>,
    pub obligations: ObligationsReport,
    pub independent_checker: CheckerReport,
    pub unresolved_assumptions: Option<Vec<String>>,
    pub defeaters: Option<Vec<String>>,
    pub certificate_integrity: CertificateIntegrity,
    pub evidence_persistence: EvidencePersistence,
    pub duration_ms: f64,
    pub peak_memory_bytes: Option<u64>,
    pub cache_reuse: CacheReuse,
    pub telemetry: Telemetry,
    pub estimate: Option<Json>,
    pub budget: BudgetReport,
    pub renderer: RendererReport,
    pub field_notes: BTreeMap<String, String>,
    pub receipt_hash: String,
    pub dependencies: Option<Vec<Json>>,
    pub include_explanation: bool,
    pub include_artifact_refs: bool,
    /// Real per-phase/construction-method/resource-scope attribution when
    /// measurements exist; explicit null/unavailable otherwise.
    pub resource_attribution: Json,
    /// T11.133.8 additive idempotency explanation (reused vs recomputed and
    /// why). Json::Null for reports constructed directly outside the CLI.
    pub execution_reuse: Json,
    /// T11.134.1 source run id when this report carries reused evidence
    /// without executing the checker; None for freshly executed runs.
    pub reused_from: Option<String>,
    /// Additive final semantic mathematical progress. Derived from real
    /// checker stages/obligations, or explicit unavailable with a reason.
    pub mathematical_progress: MathematicalProgress,
}

impl CompletionReport {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        run_id: impl Into<String>,
        correlation_id: impl Into<String>,
        operation: impl Into<String>,
        target: impl Into<String>,
        target_kind: impl Into<String>,
        verdict: Verdict,
        reason_code: impl Into<String>,
        reason_message: impl Into<String>,
    ) -> Self {
        CompletionReport {
            run_id: run_id.into(),
            correlation_id: correlation_id.into(),
            operation: operation.into(),
            target: target.into(),
            target_kind: target_kind.into(),
            verdict,
            reason_code: reason_code.into(),
            reason_message: reason_message.into(),
            failure_kind: None,
            obligations: ObligationsReport {
                required: None,
                discharged: None,
                unresolved: None,
                unit: "unavailable".to_string(),
                note: Some("not applicable to this operation".to_string()),
            },
            independent_checker: CheckerReport {
                name: "none".to_string(),
                verdict: None,
                detail: None,
                authority: "none".to_string(),
            },
            unresolved_assumptions: None,
            defeaters: None,
            certificate_integrity: CertificateIntegrity {
                file_sha256: None,
                intact: None,
                blobs: None,
                stages: None,
                note: Some("not a certificate operation".to_string()),
            },
            evidence_persistence: EvidencePersistence {
                state_dir: String::new(),
                journal_path: None,
                journal_sha256: None,
                result_path: None,
                persisted: false,
                note: Some("journal not persisted (dry-run or pre-run refusal)".to_string()),
            },
            duration_ms: 0.0,
            peak_memory_bytes: None,
            cache_reuse: CacheReuse {
                hit: false,
                hits: 0,
                misses: 0,
                hit_rate: None,
                note: "no cache lookup was attempted".to_string(),
            },
            telemetry: Telemetry::default(),
            estimate: None,
            budget: BudgetReport {
                timeout_ms: None,
                memory_limit_bytes: None,
                cpu_limit_ms: None,
                cpu_time_ms: None,
                elapsed_ms: 0.0,
                time_exceeded: false,
                memory_exceeded: false,
                cpu_exceeded: false,
                mechanism: "cooperative /proc RSS monitoring; no RLIMIT_AS".to_string(),
            },
            renderer: RendererReport {
                mode: "unassigned".to_string(),
                degraded: false,
                detail: None,
            },
            field_notes: BTreeMap::new(),
            receipt_hash: String::new(),
            dependencies: None,
            include_explanation: false,
            include_artifact_refs: false,
            resource_attribution: Json::Null,
            execution_reuse: Json::Null,
            reused_from: None,
            mathematical_progress: MathematicalProgress::unavailable(
                "not applicable to this operation",
                "completion-report",
            ),
        }
    }

    /// Reconstruct a completion report from its JSON form (used by the
    /// idempotent reuse path so the reused report remains a real
    /// `tekmerion.completion-report/1` document derived from the source
    /// evidence). Unknown/unavailable fields fall back to explicit nulls.
    pub fn from_json(value: &Json) -> Result<Self, String> {
        let obj = value
            .as_obj()
            .ok_or_else(|| "completion report is not an object".to_string())?;
        let get_str = |key: &str| -> Option<String> {
            obj.get(key).and_then(Json::as_str).map(str::to_string)
        };
        let req_str = |key: &str| -> Result<String, String> {
            get_str(key).ok_or_else(|| format!("completion report missing string field {key}"))
        };
        let schema = req_str("schema")?;
        if schema != REPORT_SCHEMA {
            return Err(format!(
                "completion report schema is {schema:?}, expected {REPORT_SCHEMA:?}"
            ));
        }
        let verdict = match get_str("verdict").as_deref() {
            Some("verified") => Verdict::Verified,
            Some("disproved") => Verdict::Disproved,
            Some("unsupported") => Verdict::Unsupported,
            Some("inconclusive") => Verdict::Inconclusive,
            Some("interrupted") => Verdict::Interrupted,
            Some("resource-exhausted") => Verdict::ResourceExhausted,
            Some("internal-error") => Verdict::InternalError,
            other => return Err(format!("unknown completion report verdict {other:?}")),
        };
        let reason = obj.get("verdict_reason");
        let reason_code = reason
            .and_then(|r| r.get("code"))
            .and_then(Json::as_str)
            .unwrap_or("unknown")
            .to_string();
        let reason_message = reason
            .and_then(|r| r.get("message"))
            .and_then(Json::as_str)
            .unwrap_or("unknown")
            .to_string();
        let obligations_json = obj.get("obligations");
        let obligations = ObligationsReport {
            required: obligations_json
                .and_then(|o| o.get("required"))
                .and_then(Json::as_u64),
            discharged: obligations_json
                .and_then(|o| o.get("discharged"))
                .and_then(Json::as_u64),
            unresolved: obligations_json
                .and_then(|o| o.get("unresolved"))
                .and_then(Json::as_u64),
            unit: obligations_json
                .and_then(|o| o.get("unit"))
                .and_then(Json::as_str)
                .unwrap_or("unavailable")
                .to_string(),
            note: obligations_json
                .and_then(|o| o.get("note"))
                .and_then(Json::as_str)
                .map(str::to_string),
        };
        let checker_json = obj.get("independent_checker");
        let independent_checker = CheckerReport {
            name: checker_json
                .and_then(|c| c.get("name"))
                .and_then(Json::as_str)
                .unwrap_or("none")
                .to_string(),
            verdict: checker_json
                .and_then(|c| c.get("verdict"))
                .and_then(Json::as_str)
                .map(str::to_string),
            detail: checker_json
                .and_then(|c| c.get("detail"))
                .and_then(Json::as_str)
                .map(str::to_string),
            authority: checker_json
                .and_then(|c| c.get("authority"))
                .and_then(Json::as_str)
                .unwrap_or("none")
                .to_string(),
        };
        let string_list = |key: &str| -> Option<Vec<String>> {
            match obj.get(key) {
                Some(Json::Arr(items)) => Some(
                    items
                        .iter()
                        .filter_map(Json::as_str)
                        .map(str::to_string)
                        .collect(),
                ),
                _ => None,
            }
        };
        let integrity_json = obj.get("certificate_integrity");
        let certificate_integrity = CertificateIntegrity {
            file_sha256: integrity_json
                .and_then(|i| i.get("file_sha256"))
                .and_then(Json::as_str)
                .map(str::to_string),
            intact: integrity_json
                .and_then(|i| i.get("intact"))
                .and_then(Json::as_bool),
            blobs: integrity_json
                .and_then(|i| i.get("blobs"))
                .and_then(Json::as_array)
                .map(|items| items.to_vec()),
            stages: integrity_json
                .and_then(|i| i.get("stages"))
                .and_then(Json::as_array)
                .map(|items| items.to_vec()),
            note: integrity_json
                .and_then(|i| i.get("note"))
                .and_then(Json::as_str)
                .map(str::to_string),
        };
        let persistence_json = obj.get("evidence_persistence");
        let evidence_persistence = EvidencePersistence {
            state_dir: persistence_json
                .and_then(|p| p.get("state_dir"))
                .and_then(Json::as_str)
                .unwrap_or("")
                .to_string(),
            journal_path: persistence_json
                .and_then(|p| p.get("journal_path"))
                .and_then(Json::as_str)
                .map(str::to_string),
            journal_sha256: persistence_json
                .and_then(|p| p.get("journal_sha256"))
                .and_then(Json::as_str)
                .map(str::to_string),
            result_path: persistence_json
                .and_then(|p| p.get("result_path"))
                .and_then(Json::as_str)
                .map(str::to_string),
            persisted: persistence_json
                .and_then(|p| p.get("persisted"))
                .and_then(Json::as_bool)
                .unwrap_or(false),
            note: persistence_json
                .and_then(|p| p.get("note"))
                .and_then(Json::as_str)
                .map(str::to_string),
        };
        let cache_json = obj.get("cache_reuse");
        let cache_reuse = CacheReuse {
            hit: cache_json
                .and_then(|c| c.get("hit"))
                .and_then(Json::as_bool)
                .unwrap_or(false),
            hits: cache_json
                .and_then(|c| c.get("hits"))
                .and_then(Json::as_u64)
                .unwrap_or(0),
            misses: cache_json
                .and_then(|c| c.get("misses"))
                .and_then(Json::as_u64)
                .unwrap_or(0),
            hit_rate: cache_json
                .and_then(|c| c.get("hit_rate"))
                .and_then(Json::as_f64),
            note: cache_json
                .and_then(|c| c.get("note"))
                .and_then(Json::as_str)
                .unwrap_or("")
                .to_string(),
        };
        let telemetry = obj
            .get("telemetry")
            .map(Telemetry::from_json)
            .unwrap_or_default();
        let estimate = match obj.get("estimator") {
            None | Some(Json::Null) => None,
            Some(value) => Some(value.clone()),
        };
        let budget_json = obj.get("budget");
        let budget = BudgetReport {
            timeout_ms: budget_json
                .and_then(|b| b.get("timeout_ms"))
                .and_then(Json::as_u64),
            memory_limit_bytes: budget_json
                .and_then(|b| b.get("memory_limit_bytes"))
                .and_then(Json::as_u64),
            cpu_limit_ms: budget_json
                .and_then(|b| b.get("cpu_limit_ms"))
                .and_then(Json::as_u64),
            cpu_time_ms: budget_json
                .and_then(|b| b.get("cpu_time_ms"))
                .and_then(Json::as_u64),
            elapsed_ms: budget_json
                .and_then(|b| b.get("elapsed_ms"))
                .and_then(Json::as_f64)
                .unwrap_or(0.0),
            time_exceeded: budget_json
                .and_then(|b| b.get("time_exceeded"))
                .and_then(Json::as_bool)
                .unwrap_or(false),
            memory_exceeded: budget_json
                .and_then(|b| b.get("memory_exceeded"))
                .and_then(Json::as_bool)
                .unwrap_or(false),
            cpu_exceeded: budget_json
                .and_then(|b| b.get("cpu_exceeded"))
                .and_then(Json::as_bool)
                .unwrap_or(false),
            mechanism: budget_json
                .and_then(|b| b.get("mechanism"))
                .and_then(Json::as_str)
                .unwrap_or("")
                .to_string(),
        };
        let renderer_json = obj.get("renderer");
        let renderer = RendererReport {
            mode: renderer_json
                .and_then(|r| r.get("mode"))
                .and_then(Json::as_str)
                .unwrap_or("unassigned")
                .to_string(),
            degraded: renderer_json
                .and_then(|r| r.get("degraded"))
                .and_then(Json::as_bool)
                .unwrap_or(false),
            detail: renderer_json
                .and_then(|r| r.get("detail"))
                .and_then(Json::as_str)
                .map(str::to_string),
        };
        let mut field_notes = BTreeMap::new();
        if let Some(Json::Obj(notes)) = obj.get("field_notes") {
            for (key, value) in notes {
                if let Some(text) = value.as_str() {
                    field_notes.insert(key.clone(), text.to_string());
                }
            }
        }
        Ok(CompletionReport {
            run_id: req_str("run_id")?,
            correlation_id: req_str("correlation_id")?,
            operation: req_str("operation")?,
            target: req_str("target")?,
            target_kind: req_str("target_kind")?,
            verdict,
            reason_code,
            reason_message,
            failure_kind: get_str("failure_kind"),
            obligations,
            independent_checker,
            unresolved_assumptions: string_list("unresolved_assumptions"),
            defeaters: string_list("defeaters"),
            certificate_integrity,
            evidence_persistence,
            duration_ms: obj.get("duration_ms").and_then(Json::as_f64).unwrap_or(0.0),
            peak_memory_bytes: obj.get("peak_memory_bytes").and_then(Json::as_u64),
            cache_reuse,
            telemetry,
            estimate,
            budget,
            renderer,
            field_notes,
            receipt_hash: get_str("receipt_hash").unwrap_or_default(),
            dependencies: obj
                .get("evidence")
                .and_then(|e| e.get("dependencies"))
                .and_then(Json::as_array)
                .map(|items| items.to_vec()),
            include_explanation: obj.get("explanation").is_some(),
            include_artifact_refs: obj.get("artifact_refs").is_some(),
            resource_attribution: obj
                .get("resource_attribution")
                .cloned()
                .unwrap_or(Json::Null),
            execution_reuse: obj.get("execution_reuse").cloned().unwrap_or(Json::Null),
            reused_from: obj
                .get("reused_from")
                .and_then(Json::as_str)
                .filter(|value| !value.trim().is_empty())
                .map(str::to_string),
            mathematical_progress: match obj.get("mathematical_progress") {
                Some(value) => MathematicalProgress::from_json(value),
                None => MathematicalProgress::unavailable(
                    "mathematical progress not recorded in this completion report",
                    "completion-report",
                ),
            },
        })
    }

    fn resource_kind(&self) -> Option<&'static str> {
        if matches!(self.reason_code.as_str(), "resource-exhausted-memory")
            || self.budget.memory_exceeded
            || self.failure_kind.as_deref() == Some("memory-limit")
        {
            return Some("memory");
        }
        if matches!(self.reason_code.as_str(), "resource-exhausted-timeout")
            || self.budget.time_exceeded
            || self.failure_kind.as_deref() == Some("timeout")
        {
            return Some("time");
        }
        if matches!(self.reason_code.as_str(), "resource-exhausted-cpu")
            || self.budget.cpu_exceeded
            || self.failure_kind.as_deref() == Some("cpu-limit")
        {
            return Some("cpu");
        }
        None
    }

    fn state_dir_suffix(&self) -> Result<String, String> {
        let dir = self.evidence_persistence.state_dir.trim();
        if dir.is_empty() || dir == crate::tools::execution_event::DEFAULT_STATE_DIR {
            return Ok(String::new());
        }
        if !diagnostics::is_safe_arg(dir) {
            return Err(
                "state directory path contains characters outside the command-safe set; construct the verify command manually"
                    .to_string(),
            );
        }
        Ok(format!(" --state-dir {dir}"))
    }

    fn resource_recovery_command(&self) -> (Option<String>, Option<String>) {
        let Some(kind) = self.resource_kind() else {
            return (
                None,
                Some(
                    "the exhausted resource is not recorded in the completion report; refusing to guess a budget flag"
                        .to_string(),
                ),
            );
        };
        if !diagnostics::is_safe_arg(&self.target) {
            return (
                None,
                Some(
                    "target contains characters outside the command-safe set; construct the verify command manually"
                        .to_string(),
                ),
            );
        }
        let suffix = match self.state_dir_suffix() {
            Ok(suffix) => suffix,
            Err(reason) => return (None, Some(reason)),
        };
        let (flag, value) = match kind {
            "memory" => {
                let Some(limit) = self.budget.memory_limit_bytes else {
                    return (
                        None,
                        Some(
                            "the configured memory limit is not recorded in the completion report"
                                .to_string(),
                        ),
                    );
                };
                let peak = self.peak_memory_bytes.unwrap_or(0);
                let mut suggested = limit
                    .saturating_mul(2)
                    .max(peak.saturating_mul(2))
                    .max(64 * 1024 * 1024);
                if suggested <= limit {
                    suggested = limit.saturating_add(64 * 1024 * 1024);
                }
                match crate::tools::proc::system_memory().available_bytes {
                    Some(available) if suggested > available => {
                        return (
                            None,
                            Some(format!(
                                "computed recovery memory limit {suggested} bytes exceeds currently available host memory {available} bytes; refusing to recommend an infeasible limit"
                            )),
                        );
                    }
                    Some(_) => {}
                    None => {
                        return (
                            None,
                            Some(
                                "host available memory could not be determined; refusing to recommend a memory limit"
                                    .to_string(),
                            ),
                        );
                    }
                }
                (
                    "--memory-limit",
                    diagnostics::format_memory_limit(suggested),
                )
            }
            "time" => {
                let Some(limit) = self.budget.timeout_ms else {
                    return (
                        None,
                        Some(
                            "the configured time budget is not recorded in the completion report"
                                .to_string(),
                        ),
                    );
                };
                let elapsed = self.duration_ms.max(0.0).ceil() as u64;
                let mut suggested = limit
                    .saturating_mul(2)
                    .max(elapsed.saturating_mul(2))
                    .max(1000);
                if suggested <= limit {
                    suggested = limit.saturating_add(1000);
                }
                ("--timeout", diagnostics::format_duration_ms(suggested))
            }
            "cpu" => {
                let Some(limit) = self.budget.cpu_limit_ms else {
                    return (
                        None,
                        Some(
                            "the configured CPU budget is not recorded in the completion report"
                                .to_string(),
                        ),
                    );
                };
                let elapsed = self.budget.cpu_time_ms.unwrap_or(0);
                let mut suggested = limit
                    .saturating_mul(2)
                    .max(elapsed.saturating_mul(2))
                    .max(1000);
                if suggested <= limit {
                    suggested = limit.saturating_add(1000);
                }
                ("--cpu-limit", diagnostics::format_duration_ms(suggested))
            }
            _ => return (None, Some("unknown exhausted resource".to_string())),
        };
        let command = format!("tekmerion verify {} {flag} {value}{suffix}", self.target);
        match diagnostics::validate_recovery_command(&command) {
            Ok(()) => (Some(command), None),
            Err(error) => (
                None,
                Some(format!(
                    "generated recovery command failed CLI policy validation ({error}) and was withheld"
                )),
            ),
        }
    }

    fn inspect_recovery_command(&self) -> (Option<String>, Option<String>) {
        if self.run_id.is_empty() || !diagnostics::is_safe_arg(&self.run_id) {
            return (
                None,
                Some(
                    "no command-safe run id is recorded; inspect the evidence references manually"
                        .to_string(),
                ),
            );
        }
        let suffix = match self.state_dir_suffix() {
            Ok(suffix) => suffix,
            Err(reason) => return (None, Some(reason)),
        };
        let command = format!("tekmerion runs inspect {}{suffix}", self.run_id);
        match diagnostics::validate_recovery_command(&command) {
            Ok(()) => (Some(command), None),
            Err(error) => (
                None,
                Some(format!(
                    "inspect command failed CLI policy validation ({error}) and was withheld"
                )),
            ),
        }
    }

    /// Context-derived rerun command for a reused report: the reused target
    /// must be recomputed with `--recompute` so the independent checker runs.
    fn rerun_recovery_command(&self) -> (Option<String>, Option<String>) {
        if self.target.is_empty() || !diagnostics::is_safe_arg(&self.target) {
            return (
                None,
                Some(
                    "target contains characters outside the command-safe set; construct the rerun command manually"
                        .to_string(),
                ),
            );
        }
        let suffix = match self.state_dir_suffix() {
            Ok(suffix) => suffix,
            Err(reason) => return (None, Some(reason)),
        };
        let command = format!("tekmerion verify {} --recompute{suffix}", self.target);
        match diagnostics::validate_recovery_command(&command) {
            Ok(()) => (Some(command), None),
            Err(error) => (
                None,
                Some(format!(
                    "rerun command failed CLI policy validation ({error}) and was withheld"
                )),
            ),
        }
    }

    fn recovery_for_outcome(
        &self,
        outcome: crate::tools::cli_contract::OutcomeClass,
    ) -> (Option<String>, Option<String>) {
        use crate::tools::cli_contract::OutcomeClass;
        match outcome {
            OutcomeClass::ResourceExhausted => self.resource_recovery_command(),
            OutcomeClass::Interrupted => {
                if self.run_id.is_empty() {
                    return (None, Some("no run id is recorded for resume".to_string()));
                }
                if !self.evidence_persistence.persisted {
                    return (
                        None,
                        Some("the run journal is not recorded as persisted; resume is not offered".to_string()),
                    );
                }
                if !diagnostics::is_safe_arg(&self.run_id) {
                    return (None, Some("run id is not command-safe".to_string()));
                }
                let suffix = match self.state_dir_suffix() {
                    Ok(suffix) => suffix,
                    Err(reason) => return (None, Some(reason)),
                };
                let command = format!("tekmerion runs resume {}{suffix}", self.run_id);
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
            OutcomeClass::Reused => self.rerun_recovery_command(),
            OutcomeClass::Verified => self.inspect_recovery_command(),
            _ => (
                None,
                Some(
                    "no single supported recovery command is available from the completion report; see next_actions"
                        .to_string(),
                ),
            ),
        }
    }

    pub fn resource_exhaustion_json(&self) -> Json {
        let outcome = self.outcome_class();
        if outcome != crate::tools::cli_contract::OutcomeClass::ResourceExhausted {
            return Json::object([
                ("applicable", Json::Bool(false)),
                (
                    "reason",
                    Json::Str("this outcome is not resource-exhausted".to_string()),
                ),
            ]);
        }
        let kind = self.resource_kind();
        let (configured_limit, configured_unit) = match kind {
            Some("memory") => (
                self.budget
                    .memory_limit_bytes
                    .map(|n| Json::Num(n as f64))
                    .unwrap_or(Json::Null),
                Some("bytes"),
            ),
            Some("time") => (
                self.budget
                    .timeout_ms
                    .map(|n| Json::Num(n as f64))
                    .unwrap_or(Json::Null),
                Some("ms"),
            ),
            Some("cpu") => (
                self.budget
                    .cpu_limit_ms
                    .map(|n| Json::Num(n as f64))
                    .unwrap_or(Json::Null),
                Some("ms"),
            ),
            _ => (Json::Null, None),
        };
        let configured_human = match kind {
            Some("memory") => self
                .budget
                .memory_limit_bytes
                .map(diagnostics::format_memory_limit)
                .map(Json::Str)
                .unwrap_or(Json::Null),
            Some("time") => self
                .budget
                .timeout_ms
                .map(diagnostics::format_duration_ms)
                .map(Json::Str)
                .unwrap_or(Json::Null),
            Some("cpu") => self
                .budget
                .cpu_limit_ms
                .map(diagnostics::format_duration_ms)
                .map(Json::Str)
                .unwrap_or(Json::Null),
            _ => Json::Null,
        };
        let kernel_verdict = self.independent_checker.verdict.clone();
        let kernel_reached = kernel_verdict
            .as_deref()
            .is_some_and(|verdict| verdict != "not-completed");
        let checkpoint_saved = self.evidence_persistence.persisted && !self.run_id.is_empty();
        let (command, no_reason) = self.resource_recovery_command();
        Json::object([
            ("applicable", Json::Bool(true)),
            (
                "resource",
                kind.map(|value| Json::Str(value.to_string()))
                    .unwrap_or(Json::Null),
            ),
            ("configured_limit", configured_limit),
            (
                "configured_limit_unit",
                configured_unit
                    .map(|value| Json::Str(value.to_string()))
                    .unwrap_or(Json::Null),
            ),
            ("configured_limit_human", configured_human),
            (
                "observed_peak_memory_bytes",
                self.peak_memory_bytes
                    .map(|n| Json::Num(n as f64))
                    .unwrap_or(Json::Null),
            ),
            ("elapsed_ms", Json::Num(self.duration_ms)),
            (
                "cpu_time_ms",
                self.budget
                    .cpu_time_ms
                    .map(|n| Json::Num(n as f64))
                    .unwrap_or(Json::Null),
            ),
            ("kernel_verdict_reached", Json::Bool(kernel_reached)),
            (
                "kernel_verdict",
                kernel_verdict.map(Json::Str).unwrap_or(Json::Null),
            ),
            (
                "kernel_verdict_note",
                Json::Str(if kernel_reached {
                    "the independent checker recorded a verdict".to_string()
                } else {
                    "the independent checker did not reach a verdict (recorded as not-completed or unavailable)".to_string()
                }),
            ),
            ("mathematical_result", Json::Str("inconclusive".to_string())),
            ("mathematical_disproof", Json::Bool(false)),
            (
                "checkpoint_saved",
                Json::Str(if checkpoint_saved { "true" } else { "false" }.to_string()),
            ),
            (
                "checkpoint_note",
                Json::Str(if checkpoint_saved {
                    format!(
                        "run journal persisted at {}; result.json is written before exit",
                        self.evidence_persistence
                            .journal_path
                            .clone()
                            .unwrap_or_else(|| "(journal path unavailable)".to_string())
                    )
                } else {
                    "no persisted run checkpoint is recorded".to_string()
                }),
            ),
            (
                "recovery_command",
                command.clone().map(Json::Str).unwrap_or(Json::Null),
            ),
            ("recovery_command_valid", Json::Bool(command.is_some())),
            (
                "no_recovery_command_reason",
                no_reason.clone().map(Json::Str).unwrap_or(Json::Null),
            ),
        ])
    }

    /// Distinct outcome class for this report. A report carrying `reused_from`
    /// is classified REUSED, never simply VERIFIED, because no checker was
    /// executed by this run.
    pub fn outcome_class(&self) -> crate::tools::cli_contract::OutcomeClass {
        if self.reused_from.is_some() {
            crate::tools::cli_contract::OutcomeClass::Reused
        } else {
            crate::tools::cli_contract::classify_verdict(
                self.verdict,
                self.failure_kind.as_deref(),
                &self.reason_code,
            )
        }
    }

    /// Self-explaining five-question diagnostic for this completion report.
    pub fn diagnostic_json(&self) -> Json {
        let outcome = self.outcome_class();
        let spec = diagnostics::for_outcome_class(
            outcome.name(),
            Some(self.reason_code.as_str()),
            self.failure_kind.as_deref(),
        );
        let file_value = match self.target_kind.as_str() {
            "certificate" | "claim" | "evidence-bundle" => Some(self.target.as_str()),
            _ => None,
        };
        let single_dependency = self.dependencies.as_ref().and_then(|deps| {
            if deps.len() == 1 {
                deps[0]
                    .get("path")
                    .and_then(Json::as_str)
                    .or_else(|| deps[0].get("role").and_then(Json::as_str))
            } else {
                None
            }
        });
        let where_doc = diagnostics::location_document(
            &[
                ("phase", None),
                ("stage", None),
                ("file", file_value),
                ("branch", None),
                ("dependency", single_dependency),
                ("target", Some(self.target.as_str())),
                ("operation", Some(self.operation.as_str())),
            ],
            &[
                (
                    "phase",
                    "the completion report does not record a single terminal phase; see the run journal events.ndjson",
                ),
                (
                    "stage",
                    "the completion report records stage outcomes under certificate_integrity/obligations rather than a single stage",
                ),
                (
                    "file",
                    "the target is not a file path for this target kind",
                ),
                (
                    "branch",
                    "no branch field is recorded in the completion report",
                ),
                (
                    "dependency",
                    "no single dependency is recorded (zero or multiple dependencies)",
                ),
            ],
        );
        let checkpoint_saved = self.evidence_persistence.persisted && !self.run_id.is_empty();
        let what_remains_valid = Json::object([
            (
                "committed_evidence_preserved",
                Json::Str("true".to_string()),
            ),
            (
                "detail",
                Json::Str(
                    "the CLI does not modify committed repository evidence; this report records only this run's own measured outcome"
                        .to_string(),
                ),
            ),
            (
                "checkpoint_saved",
                Json::Str(if checkpoint_saved { "true" } else { "unknown" }.to_string()),
            ),
            (
                "checkpoint_note",
                Json::Str(if checkpoint_saved {
                    format!(
                        "run journal persisted at {}; result.json is written before exit",
                        self.evidence_persistence
                            .journal_path
                            .clone()
                            .unwrap_or_else(|| "(journal path unavailable)".to_string())
                    )
                } else {
                    "no persisted run checkpoint is recorded in this report".to_string()
                }),
            ),
            (
                "run_journal_persisted",
                Json::Bool(self.evidence_persistence.persisted),
            ),
            (
                "journal_path",
                self.evidence_persistence
                    .journal_path
                    .clone()
                    .map(Json::Str)
                    .unwrap_or(Json::Null),
            ),
            (
                "result_path",
                self.evidence_persistence
                    .result_path
                    .clone()
                    .map(Json::Str)
                    .unwrap_or(Json::Null),
            ),
        ]);
        let (command, no_reason) = self.recovery_for_outcome(outcome);
        let inspect_command = self.inspect_recovery_command().0;
        let next_actions = crate::tools::cli_contract::next_actions_for_with_context(
            outcome,
            Some(&self.run_id),
            command.clone(),
            inspect_command,
        );
        let recovery_text = if outcome
            == crate::tools::cli_contract::OutcomeClass::ResourceExhausted
        {
            let resource = self.resource_kind().unwrap_or("unknown");
            format!(
                "configured {resource} limit; observed peak memory={}; elapsed_ms={:.3}; kernel verdict not reached; mathematical result inconclusive; checkpoint_saved={};",
                self.peak_memory_bytes
                    .map(|n| n.to_string())
                    .unwrap_or_else(|| "unavailable".to_string()),
                self.duration_ms,
                if checkpoint_saved { "true" } else { "false" }
            )
        } else {
            self.reason_message.clone()
        };
        let what_next = Json::object([
            ("recovery", Json::Str(recovery_text)),
            (
                "command",
                command.clone().map(Json::Str).unwrap_or(Json::Null),
            ),
            ("command_valid", Json::Bool(command.is_some())),
            (
                "reason_if_no_command",
                no_reason.clone().map(Json::Str).unwrap_or(Json::Null),
            ),
            ("next_actions", Json::Arr(next_actions)),
            ("resource_exhaustion", self.resource_exhaustion_json()),
        ]);
        let mut diagnostic = Json::object([
            ("schema", Json::Str("tekmerion.diagnostic/1".to_string())),
            ("code", Json::Str(spec.code.to_string())),
            ("id", Json::Str(spec.id.to_string())),
            ("category", Json::Str(spec.category.to_string())),
            ("summary", Json::Str(spec.summary.to_string())),
            ("outcome_class", Json::Str(outcome.name().to_string())),
            (
                "what_happened",
                Json::Str(format!("{}: {}", self.reason_code, self.reason_message)),
            ),
            ("where", where_doc),
            (
                "why",
                Json::object([
                    ("reason_code", Json::Str(self.reason_code.clone())),
                    ("summary", Json::Str(spec.summary.to_string())),
                    (
                        "failure_kind",
                        self.failure_kind
                            .clone()
                            .map(Json::Str)
                            .unwrap_or(Json::Null),
                    ),
                    ("obstruction", Json::Null),
                ]),
            ),
            ("what_remains_valid", what_remains_valid),
            ("what_next", what_next),
        ]);
        if let (Some(id), Json::Obj(map)) = (&self.reused_from, &mut diagnostic) {
            map.insert("reused_from".to_string(), Json::Str(id.clone()));
        }
        diagnostic
    }

    pub fn to_json_without_hash(&self) -> Json {
        let mut map = BTreeMap::new();
        map.insert("schema".into(), Json::Str(REPORT_SCHEMA.to_string()));
        map.insert("report_version".into(), Json::Num(REPORT_VERSION as f64));
        map.insert("run_id".into(), Json::Str(self.run_id.clone()));
        map.insert(
            "correlation_id".into(),
            Json::Str(self.correlation_id.clone()),
        );
        map.insert("operation".into(), Json::Str(self.operation.clone()));
        map.insert("target".into(), Json::Str(self.target.clone()));
        map.insert("target_kind".into(), Json::Str(self.target_kind.clone()));
        map.insert(
            "verdict".into(),
            Json::Str(self.verdict.as_str().to_string()),
        );
        map.insert(
            "exit_code".into(),
            Json::Num(self.verdict.exit_code() as f64),
        );
        let mut reason = BTreeMap::new();
        reason.insert("code".into(), Json::Str(self.reason_code.clone()));
        reason.insert("message".into(), Json::Str(self.reason_message.clone()));
        map.insert("verdict_reason".into(), Json::Obj(reason));
        map.insert(
            "mathematical_disproof".into(),
            Json::Bool(self.verdict.is_mathematical_disproof()),
        );
        map.insert(
            "failure_kind".into(),
            self.failure_kind
                .clone()
                .map(Json::Str)
                .unwrap_or(Json::Null),
        );

        let mut obligations = BTreeMap::new();
        obligations.insert(
            "required".into(),
            self.obligations
                .required
                .map(|n| Json::Num(n as f64))
                .unwrap_or(Json::Null),
        );
        obligations.insert(
            "discharged".into(),
            self.obligations
                .discharged
                .map(|n| Json::Num(n as f64))
                .unwrap_or(Json::Null),
        );
        obligations.insert(
            "unresolved".into(),
            self.obligations
                .unresolved
                .map(|n| Json::Num(n as f64))
                .unwrap_or(Json::Null),
        );
        obligations.insert("unit".into(), Json::Str(self.obligations.unit.clone()));
        obligations.insert(
            "note".into(),
            self.obligations
                .note
                .clone()
                .map(Json::Str)
                .unwrap_or(Json::Null),
        );
        map.insert("obligations".into(), Json::Obj(obligations));

        let mut checker = BTreeMap::new();
        checker.insert(
            "name".into(),
            Json::Str(self.independent_checker.name.clone()),
        );
        checker.insert(
            "verdict".into(),
            self.independent_checker
                .verdict
                .clone()
                .map(Json::Str)
                .unwrap_or(Json::Null),
        );
        checker.insert(
            "detail".into(),
            self.independent_checker
                .detail
                .clone()
                .map(Json::Str)
                .unwrap_or(Json::Null),
        );
        checker.insert(
            "authority".into(),
            Json::Str(self.independent_checker.authority.clone()),
        );
        map.insert("independent_checker".into(), Json::Obj(checker));

        map.insert(
            "unresolved_assumptions".into(),
            self.unresolved_assumptions
                .as_ref()
                .map(|items| Json::Arr(items.iter().cloned().map(Json::Str).collect()))
                .unwrap_or(Json::Null),
        );
        map.insert(
            "defeaters".into(),
            self.defeaters
                .as_ref()
                .map(|items| Json::Arr(items.iter().cloned().map(Json::Str).collect()))
                .unwrap_or(Json::Null),
        );

        let mut integrity = BTreeMap::new();
        integrity.insert(
            "file_sha256".into(),
            self.certificate_integrity
                .file_sha256
                .clone()
                .map(Json::Str)
                .unwrap_or(Json::Null),
        );
        integrity.insert(
            "intact".into(),
            self.certificate_integrity
                .intact
                .map(Json::Bool)
                .unwrap_or(Json::Null),
        );
        integrity.insert(
            "blobs".into(),
            self.certificate_integrity
                .blobs
                .as_ref()
                .map(|items| Json::Arr(items.clone()))
                .unwrap_or(Json::Null),
        );
        integrity.insert(
            "stages".into(),
            self.certificate_integrity
                .stages
                .as_ref()
                .map(|items| Json::Arr(items.clone()))
                .unwrap_or(Json::Null),
        );
        integrity.insert(
            "note".into(),
            self.certificate_integrity
                .note
                .clone()
                .map(Json::Str)
                .unwrap_or(Json::Null),
        );
        map.insert("certificate_integrity".into(), Json::Obj(integrity));

        let mut persistence = BTreeMap::new();
        persistence.insert(
            "state_dir".into(),
            Json::Str(self.evidence_persistence.state_dir.clone()),
        );
        persistence.insert(
            "journal_path".into(),
            self.evidence_persistence
                .journal_path
                .clone()
                .map(Json::Str)
                .unwrap_or(Json::Null),
        );
        persistence.insert(
            "journal_sha256".into(),
            self.evidence_persistence
                .journal_sha256
                .clone()
                .map(Json::Str)
                .unwrap_or(Json::Null),
        );
        persistence.insert(
            "result_path".into(),
            self.evidence_persistence
                .result_path
                .clone()
                .map(Json::Str)
                .unwrap_or(Json::Null),
        );
        persistence.insert(
            "persisted".into(),
            Json::Bool(self.evidence_persistence.persisted),
        );
        persistence.insert(
            "note".into(),
            self.evidence_persistence
                .note
                .clone()
                .map(Json::Str)
                .unwrap_or(Json::Null),
        );
        map.insert("evidence_persistence".into(), Json::Obj(persistence));

        map.insert("duration_ms".into(), Json::Num(self.duration_ms));
        map.insert(
            "peak_memory_bytes".into(),
            self.peak_memory_bytes
                .map(|n| Json::Num(n as f64))
                .unwrap_or(Json::Null),
        );

        // T11.133.4/.5 additive authoritative response fields. Every value is
        // derived from the executed report; unavailable pieces are explicit
        // null (with reasons in field_notes), never invented.
        let outcome = self.outcome_class();
        if let Some(id) = &self.reused_from {
            map.insert("reused_from".into(), Json::Str(id.clone()));
        }
        map.insert("schema_version".into(), Json::Num(1.0));
        map.insert(
            "outcome_class".into(),
            Json::Str(outcome.name().to_string()),
        );
        map.insert(
            "outcome_taxonomy".into(),
            Json::Str(crate::tools::cli_contract::OUTCOME_TAXONOMY_SCHEMA.to_string()),
        );
        let mut guarantees = BTreeMap::new();
        let checker_performed =
            self.independent_checker.name != "none" && self.independent_checker.verdict.is_some();
        let reused = self.reused_from.is_some();
        let mut independent_check = BTreeMap::new();
        independent_check.insert("performed".into(), Json::Bool(checker_performed && !reused));
        independent_check.insert(
            "performed_this_run".into(),
            Json::Bool(checker_performed && !reused),
        );
        independent_check.insert("source_performed".into(), Json::Bool(checker_performed));
        independent_check.insert(
            "inherited_from".into(),
            self.reused_from
                .clone()
                .map(Json::Str)
                .unwrap_or(Json::Null),
        );
        independent_check.insert(
            "checker".into(),
            Json::Str(self.independent_checker.name.clone()),
        );
        independent_check.insert(
            "verdict".into(),
            self.independent_checker
                .verdict
                .clone()
                .map(Json::Str)
                .unwrap_or(Json::Null),
        );
        independent_check.insert(
            "authority".into(),
            Json::Str(self.independent_checker.authority.clone()),
        );
        independent_check.insert(
            "note".into(),
            Json::Str(if let Some(id) = &self.reused_from {
                format!(
                    "reused evidence from run {id}; no checker executed this run; source checker verdict is carried as labelled reused evidence"
                )
            } else {
                self.independent_checker
                    .detail
                    .clone()
                    .unwrap_or_else(|| "independent checker result recorded for this run".to_string())
            }),
        );
        guarantees.insert("independent_check".into(), Json::Obj(independent_check));
        let assumptions_status = match &self.unresolved_assumptions {
            None => "unavailable",
            Some(items) if items.is_empty() => "none-recorded",
            Some(_) => "present",
        };
        let mut assumptions = BTreeMap::new();
        assumptions.insert("status".into(), Json::Str(assumptions_status.to_string()));
        assumptions.insert(
            "items".into(),
            self.unresolved_assumptions
                .as_ref()
                .map(|items| Json::Arr(items.iter().cloned().map(Json::Str).collect()))
                .unwrap_or(Json::Null),
        );
        assumptions.insert(
            "note".into(),
            self.field_notes
                .get("unresolved_assumptions")
                .cloned()
                .map(Json::Str)
                .unwrap_or(Json::Null),
        );
        guarantees.insert("assumptions".into(), Json::Obj(assumptions));
        let mut defeaters = BTreeMap::new();
        defeaters.insert(
            "count".into(),
            self.defeaters
                .as_ref()
                .map(|items| Json::Num(items.len() as f64))
                .unwrap_or(Json::Null),
        );
        defeaters.insert(
            "items".into(),
            self.defeaters
                .as_ref()
                .map(|items| Json::Arr(items.iter().cloned().map(Json::Str).collect()))
                .unwrap_or(Json::Null),
        );
        defeaters.insert(
            "note".into(),
            self.field_notes
                .get("defeaters")
                .cloned()
                .map(Json::Str)
                .unwrap_or(Json::Null),
        );
        guarantees.insert("unresolved_defeaters".into(), Json::Obj(defeaters));
        let mut evidence_integrity = BTreeMap::new();
        evidence_integrity.insert(
            "certificate_intact".into(),
            self.certificate_integrity
                .intact
                .map(Json::Bool)
                .unwrap_or(Json::Null),
        );
        evidence_integrity.insert(
            "file_sha256".into(),
            self.certificate_integrity
                .file_sha256
                .clone()
                .map(Json::Str)
                .unwrap_or(Json::Null),
        );
        evidence_integrity.insert(
            "evidence_persisted".into(),
            Json::Bool(self.evidence_persistence.persisted),
        );
        evidence_integrity.insert(
            "note".into(),
            self.certificate_integrity
                .note
                .clone()
                .map(Json::Str)
                .unwrap_or(Json::Null),
        );
        guarantees.insert("evidence_integrity".into(), Json::Obj(evidence_integrity));
        map.insert("guarantees".into(), Json::Obj(guarantees));
        let mut evidence = BTreeMap::new();
        let certificate_id = self
            .certificate_integrity
            .file_sha256
            .as_ref()
            .map(|sha| format!("sha256:{sha}"));
        let reusable = match self.certificate_integrity.intact {
            Some(true) => Some(self.verdict == Verdict::Verified && self.reused_from.is_none()),
            Some(false) => Some(false),
            None => None,
        };
        evidence.insert(
            "certificate_id".into(),
            certificate_id.map(Json::Str).unwrap_or(Json::Null),
        );
        evidence.insert(
            "reusable".into(),
            reusable.map(Json::Bool).unwrap_or(Json::Null),
        );
        evidence.insert(
            "dependencies".into(),
            self.dependencies
                .as_ref()
                .map(|items| Json::Arr(items.clone()))
                .unwrap_or(Json::Null),
        );
        map.insert("evidence".into(), Json::Obj(evidence));
        let mut execution = BTreeMap::new();
        execution.insert("elapsed_ms".into(), Json::Num(self.duration_ms));
        execution.insert(
            "peak_rss_bytes".into(),
            self.peak_memory_bytes
                .map(|n| Json::Num(n as f64))
                .unwrap_or(Json::Null),
        );
        execution.insert("cache_hits".into(), Json::Num(self.cache_reuse.hits as f64));
        map.insert("execution".into(), Json::Obj(execution));
        let diagnostic = self.diagnostic_json();
        let diagnostic_command = diagnostic
            .get("what_next")
            .and_then(|next| next.get("command"))
            .and_then(Json::as_str)
            .map(str::to_string);
        let inspect_command = self.inspect_recovery_command().0;
        map.insert(
            "next_actions".into(),
            Json::Arr(crate::tools::cli_contract::next_actions_for_with_context(
                outcome,
                Some(&self.run_id),
                diagnostic_command,
                inspect_command,
            )),
        );
        let diagnostic_code = diagnostic
            .get("code")
            .and_then(Json::as_str)
            .unwrap_or("TKM-O0004")
            .to_string();
        map.insert("diagnostic_code".into(), Json::Str(diagnostic_code));
        map.insert("diagnostic".into(), diagnostic);
        if self.include_explanation {
            let mut explanation = crate::tools::cli_contract::outcome_explanation_json(outcome);
            if let (Some(id), Json::Obj(inner)) = (&self.reused_from, &mut explanation) {
                inner.insert("reused_from".to_string(), Json::Str(id.clone()));
            }
            map.insert("explanation".into(), explanation);
        }
        if self.include_artifact_refs {
            let mut refs = Vec::new();
            if let Some(sha) = &self.certificate_integrity.file_sha256 {
                let mut entry = BTreeMap::new();
                entry.insert("kind".into(), Json::Str("certificate".to_string()));
                entry.insert("path".into(), Json::Str(self.target.clone()));
                entry.insert("sha256".into(), Json::Str(sha.clone()));
                entry.insert("bytes".into(), Json::Null);
                entry.insert(
                    "note".into(),
                    Json::Str("certificate file digest from the checker report".to_string()),
                );
                refs.push(Json::Obj(entry));
            }
            if let Some(path) = &self.evidence_persistence.journal_path {
                let mut entry = BTreeMap::new();
                entry.insert("kind".into(), Json::Str("journal".to_string()));
                entry.insert("path".into(), Json::Str(path.clone()));
                entry.insert(
                    "sha256".into(),
                    self.evidence_persistence
                        .journal_sha256
                        .clone()
                        .map(Json::Str)
                        .unwrap_or(Json::Null),
                );
                entry.insert("bytes".into(), Json::Null);
                entry.insert(
                    "note".into(),
                    Json::Str("canonical execution-event NDJSON journal".to_string()),
                );
                refs.push(Json::Obj(entry));
            }
            if let Some(path) = &self.evidence_persistence.result_path {
                let mut entry = BTreeMap::new();
                entry.insert("kind".into(), Json::Str("result".to_string()));
                entry.insert("path".into(), Json::Str(path.clone()));
                entry.insert("sha256".into(), Json::Null);
                entry.insert("bytes".into(), Json::Null);
                entry.insert("receipt_hash".into(), Json::Str(self.receipt_hash.clone()));
                entry.insert(
                    "note".into(),
                    Json::Str(
                        "persisted completion report (result.json); receipt_hash identifies its canonical content"
                            .to_string(),
                    ),
                );
                refs.push(Json::Obj(entry));
            }
            map.insert("artifact_refs".into(), Json::Arr(refs));
        }

        let mut cache = BTreeMap::new();
        cache.insert("hit".into(), Json::Bool(self.cache_reuse.hit));
        cache.insert("hits".into(), Json::Num(self.cache_reuse.hits as f64));
        cache.insert("misses".into(), Json::Num(self.cache_reuse.misses as f64));
        cache.insert(
            "hit_rate".into(),
            self.cache_reuse
                .hit_rate
                .map(Json::Num)
                .unwrap_or(Json::Null),
        );
        cache.insert("note".into(), Json::Str(self.cache_reuse.note.clone()));
        map.insert("cache_reuse".into(), Json::Obj(cache));

        map.insert("telemetry".into(), self.telemetry.to_json());
        map.insert(
            "estimator".into(),
            self.estimate.clone().unwrap_or(Json::Null),
        );

        let mut budget = BTreeMap::new();
        budget.insert(
            "timeout_ms".into(),
            self.budget
                .timeout_ms
                .map(|n| Json::Num(n as f64))
                .unwrap_or(Json::Null),
        );
        budget.insert(
            "memory_limit_bytes".into(),
            self.budget
                .memory_limit_bytes
                .map(|n| Json::Num(n as f64))
                .unwrap_or(Json::Null),
        );
        budget.insert(
            "cpu_limit_ms".into(),
            self.budget
                .cpu_limit_ms
                .map(|n| Json::Num(n as f64))
                .unwrap_or(Json::Null),
        );
        budget.insert(
            "cpu_time_ms".into(),
            self.budget
                .cpu_time_ms
                .map(|n| Json::Num(n as f64))
                .unwrap_or(Json::Null),
        );
        budget.insert("elapsed_ms".into(), Json::Num(self.budget.elapsed_ms));
        budget.insert(
            "time_exceeded".into(),
            Json::Bool(self.budget.time_exceeded),
        );
        budget.insert(
            "memory_exceeded".into(),
            Json::Bool(self.budget.memory_exceeded),
        );
        budget.insert("cpu_exceeded".into(), Json::Bool(self.budget.cpu_exceeded));
        budget.insert("mechanism".into(), Json::Str(self.budget.mechanism.clone()));
        budget.insert(
            "memory_exceeded".into(),
            Json::Bool(self.budget.memory_exceeded),
        );
        budget.insert("mechanism".into(), Json::Str(self.budget.mechanism.clone()));
        map.insert("budget".into(), Json::Obj(budget));

        let mut renderer = BTreeMap::new();
        renderer.insert("mode".into(), Json::Str(self.renderer.mode.clone()));
        renderer.insert("degraded".into(), Json::Bool(self.renderer.degraded));
        renderer.insert(
            "detail".into(),
            self.renderer
                .detail
                .clone()
                .map(Json::Str)
                .unwrap_or(Json::Null),
        );
        map.insert("renderer".into(), Json::Obj(renderer));

        let mut notes = BTreeMap::new();
        for (key, value) in &self.field_notes {
            notes.insert(key.clone(), Json::Str(value.clone()));
        }
        map.insert("field_notes".into(), Json::Obj(notes));
        map.insert(
            "mathematical_progress".into(),
            self.mathematical_progress.to_json(),
        );
        map.insert(
            "resource_attribution".into(),
            self.resource_attribution.clone(),
        );
        if !self.execution_reuse.is_null() {
            map.insert("execution_reuse".into(), self.execution_reuse.clone());
        }
        Json::Obj(map)
    }

    /// SHA-256 of the canonical JSON report without the `receipt_hash` field.
    pub fn compute_receipt_hash(&self) -> String {
        let encoded = json::encode(&self.to_json_without_hash());
        sha256::hex(encoded.as_bytes())
    }

    pub fn finalize_hash(&mut self) {
        self.receipt_hash = self.compute_receipt_hash();
    }

    pub fn to_json(&self) -> Json {
        let mut map = match self.to_json_without_hash() {
            Json::Obj(map) => map,
            _ => BTreeMap::new(),
        };
        map.insert("receipt_hash".into(), Json::Str(self.receipt_hash.clone()));
        Json::Obj(map)
    }

    pub fn render_human(&self, opts: &RenderOptions) -> String {
        let mut out = String::new();
        let verdict_text = self.verdict.as_str();
        let symbol = verdict_symbol(self.verdict, opts.ascii);
        let detailed = opts.effective_presentation() == Presentation::Detailed || opts.verbose;
        if let Some(id) = &self.reused_from {
            out.push_str(&format!(
                "{symbol} verdict: {verdict_text} (reused evidence from {id}; no checker executed this run)\n"
            ));
        } else {
            out.push_str(&format!("{symbol} verdict: {verdict_text}\n"));
        }
        let outcome = self.outcome_class();
        out.push_str(&format!("  outcome_class: {}\n", outcome.name()));
        if let Some(id) = &self.reused_from {
            out.push_str(&format!("  reused_from: {id}\n"));
        }
        let diagnostic = self.diagnostic_json();
        if let Some(code) = diagnostic.get("code").and_then(Json::as_str) {
            out.push_str(&format!("  diagnostic_code: {code}\n"));
        }
        if detailed {
            if let Some(what) = diagnostic.get("what_happened").and_then(Json::as_str) {
                out.push_str(&format!("  what_happened: {what}\n"));
            }
            if let Some(where_doc) = diagnostic.get("where") {
                out.push_str(&format!("  where: {}\n", render_location_human(where_doc)));
            }
            if let Some(why) = diagnostic.get("why") {
                out.push_str(&format!(
                    "  why: reason_code={} failure_kind={}\n",
                    why.get("reason_code").and_then(Json::as_str).unwrap_or("-"),
                    why.get("failure_kind")
                        .and_then(Json::as_str)
                        .unwrap_or("unavailable")
                ));
            }
            if let Some(valid) = diagnostic.get("what_remains_valid") {
                out.push_str(&format!(
                    "  what_remains_valid: committed_evidence_preserved={} checkpoint_saved={} {}\n",
                    valid
                        .get("committed_evidence_preserved")
                        .and_then(Json::as_str)
                        .unwrap_or("unknown"),
                    valid
                        .get("checkpoint_saved")
                        .and_then(Json::as_str)
                        .unwrap_or("unknown"),
                    valid
                        .get("checkpoint_note")
                        .and_then(Json::as_str)
                        .unwrap_or("")
                ));
            }
            if let Some(next) = diagnostic.get("what_next") {
                if let Some(command) = next.get("command").and_then(Json::as_str) {
                    out.push_str(&format!("  what_next: command={command}\n"));
                } else {
                    out.push_str(&format!(
                        "  what_next: no supported recovery command ({})\n",
                        next.get("reason_if_no_command")
                            .and_then(Json::as_str)
                            .unwrap_or("no command available")
                    ));
                }
                if let Some(detail) = next.get("resource_exhaustion") {
                    if detail.get("applicable").and_then(Json::as_bool) == Some(true) {
                        out.push_str(&format!(
                            "  resource_exhaustion: resource={} configured_limit={} observed_peak_memory_bytes={} elapsed_ms={} kernel_verdict_reached={} mathematical_result={} checkpoint_saved={}\n",
                            detail.get("resource").and_then(Json::as_str).unwrap_or("unknown"),
                            detail.get("configured_limit").map(crate::tools::coverage::json_display).unwrap_or_else(|| "null".to_string()),
                            detail.get("observed_peak_memory_bytes").map(crate::tools::coverage::json_display).unwrap_or_else(|| "null".to_string()),
                            detail.get("elapsed_ms").map(crate::tools::coverage::json_display).unwrap_or_else(|| "null".to_string()),
                            detail.get("kernel_verdict_reached").map(crate::tools::coverage::json_display).unwrap_or_else(|| "null".to_string()),
                            detail.get("mathematical_result").and_then(Json::as_str).unwrap_or("inconclusive"),
                            detail.get("checkpoint_saved").and_then(Json::as_str).unwrap_or("false")
                        ));
                    }
                }
            }
        }
        out.push_str(&format!(
            "  target: {} ({})\n",
            self.target, self.target_kind
        ));
        out.push_str(&format!(
            "  reason: {} — {}\n",
            self.reason_code, self.reason_message
        ));
        if detailed {
            if let Some(kind) = &self.failure_kind {
                out.push_str(&format!("  failure_kind: {kind}\n"));
            }
        }
        out.push_str(&format!(
            "  mathematical_disproof: {}\n",
            if self.verdict.is_mathematical_disproof() {
                "true"
            } else {
                "false"
            }
        ));
        out.push_str(&format!(
            "  duration: {:.3} ms; peak memory: {}\n",
            self.duration_ms,
            format_optional_bytes(self.peak_memory_bytes)
        ));
        out.push_str(&format!(
            "  obligations: required={} discharged={} unresolved={} unit={}\n",
            format_optional_u64(self.obligations.required),
            format_optional_u64(self.obligations.discharged),
            format_optional_u64(self.obligations.unresolved),
            self.obligations.unit
        ));
        if detailed {
            out.push_str(&format!(
                "  independent_checker: {} verdict={} authority={}\n",
                self.independent_checker.name,
                self.independent_checker
                    .verdict
                    .clone()
                    .unwrap_or_else(|| "unavailable".to_string()),
                self.independent_checker.authority
            ));
            if let Some(detail) = &self.independent_checker.detail {
                out.push_str(&format!("    detail: {detail}\n"));
            }
            out.push_str(&format!(
                "  certificate_integrity: file_sha256={} intact={}\n",
                self.certificate_integrity
                    .file_sha256
                    .clone()
                    .unwrap_or_else(|| "unavailable".to_string()),
                self.certificate_integrity
                    .intact
                    .map(|v| v.to_string())
                    .unwrap_or_else(|| "unavailable".to_string())
            ));
        } else {
            out.push_str(&format!(
                "  independent_checker: {} verdict={}\n",
                self.independent_checker.name,
                self.independent_checker
                    .verdict
                    .clone()
                    .unwrap_or_else(|| "unavailable".to_string())
            ));
            out.push_str(&format!(
                "  certificate_integrity: intact={}\n",
                self.certificate_integrity
                    .intact
                    .map(|v| v.to_string())
                    .unwrap_or_else(|| "unavailable".to_string())
            ));
        }
        push_math_progress_human(&mut out, &self.mathematical_progress, detailed);
        if detailed {
            out.push_str(&format!(
                "  unresolved_assumptions: {}\n",
                format_optional_list(self.unresolved_assumptions.as_deref())
            ));
            out.push_str(&format!(
                "  defeaters: {}\n",
                format_optional_list(self.defeaters.as_deref())
            ));
            out.push_str(&format!(
                "  cache_reuse: hit={} hits={} misses={} hit_rate={}\n",
                self.cache_reuse.hit,
                self.cache_reuse.hits,
                self.cache_reuse.misses,
                self.cache_reuse
                    .hit_rate
                    .map(|rate| format!("{:.2}", rate))
                    .unwrap_or_else(|| "unavailable".to_string())
            ));
            out.push_str(&format!(
                "  evidence_persistence: persisted={} journal={} sha256={}\n",
                self.evidence_persistence.persisted,
                self.evidence_persistence
                    .journal_path
                    .clone()
                    .unwrap_or_else(|| "unavailable".to_string()),
                self.evidence_persistence
                    .journal_sha256
                    .clone()
                    .unwrap_or_else(|| "unavailable".to_string())
            ));
        }
        out.push_str(&format!(
            "  telemetry: obligations_discharged={} cache_hits={} cache_misses={} unresolved_obstructions={} checker={}\n",
            format_optional_u64(self.telemetry.obligations_discharged),
            self.telemetry.cache_hits,
            self.telemetry.cache_misses,
            format_optional_u64(self.telemetry.unresolved_obstructions),
            self.telemetry
                .independent_checker_verdict
                .clone()
                .unwrap_or_else(|| "unavailable".to_string())
        ));
        if detailed {
            for (field, reason) in &self.telemetry.unavailable {
                out.push_str(&format!("    unavailable {field}: {reason}\n"));
            }
            out.push_str(&format!(
                "  budget: timeout_ms={} memory_limit_bytes={} cpu_limit_ms={} cpu_time_ms={} elapsed_ms={:.3} time_exceeded={} memory_exceeded={} cpu_exceeded={}\n",
                format_optional_u64(self.budget.timeout_ms),
                format_optional_u64(self.budget.memory_limit_bytes),
                format_optional_u64(self.budget.cpu_limit_ms),
                format_optional_u64(self.budget.cpu_time_ms),
                self.budget.elapsed_ms,
                self.budget.time_exceeded,
                self.budget.memory_exceeded,
                self.budget.cpu_exceeded
            ));
        }
        out.push_str(&format!(
            "  presentation: {} (mode={})\n",
            opts.presentation.as_str(),
            self.renderer.mode
        ));
        out.push_str(&format!(
            "  renderer: mode={} degraded={}\n",
            self.renderer.mode, self.renderer.degraded
        ));
        if detailed {
            if let Some(detail) = &self.renderer.detail {
                out.push_str(&format!("    detail: {detail}\n"));
            }
        }
        out.push_str(&format!("  run_id: {}\n", self.run_id));
        if detailed {
            out.push_str(&format!("  correlation_id: {}\n", self.correlation_id));
        }
        out.push_str(&format!("  receipt_hash: {}\n", self.receipt_hash));
        if detailed {
            let inspect_command = self.inspect_recovery_command().0;
            let next_actions = crate::tools::cli_contract::next_actions_for_with_context(
                outcome,
                Some(&self.run_id),
                diagnostic
                    .get("what_next")
                    .and_then(|next| next.get("command"))
                    .and_then(Json::as_str)
                    .map(str::to_string),
                inspect_command,
            );
            out.push_str(&format!(
                "  next_actions: {}\n",
                format_optional_list(Some(
                    &next_actions
                        .iter()
                        .filter_map(|action| action.get("action").and_then(Json::as_str))
                        .map(str::to_string)
                        .collect::<Vec<_>>()
                ))
            ));
            if let Some(deps) = &self.dependencies {
                out.push_str(&format!("  dependencies ({}):\n", deps.len()));
                for dep in deps.iter().take(32) {
                    out.push_str(&format!(
                        "    {} role={} exists={}\n",
                        dep.get("path").and_then(Json::as_str).unwrap_or("?"),
                        dep.get("role").and_then(Json::as_str).unwrap_or("?"),
                        dep.get("exists")
                            .and_then(Json::as_bool)
                            .map(|v| v.to_string())
                            .unwrap_or_else(|| "?".to_string())
                    ));
                }
                if deps.len() > 32 {
                    out.push_str(&format!(
                        "    omitted {} dependency item(s)\n",
                        deps.len() - 32
                    ));
                }
            } else {
                out.push_str("  dependencies: unavailable (no dependency list recorded)\n");
            }
            out.push_str("  field_notes:\n");
            for (field, note) in &self.field_notes {
                out.push_str(&format!("    {field}: {note}\n"));
            }
        }
        if opts.ascii {
            ascii_transliterate(&out)
        } else {
            out
        }
    }
}

fn ascii_transliterate(text: &str) -> String {
    let mut out = String::new();
    for ch in text.chars() {
        match ch {
            '—' | '–' => out.push('-'),
            '…' => out.push_str("..."),
            '✓' | '✔' => out.push_str("[ok]"),
            '✗' | '✘' => out.push_str("[x]"),
            '⊘' => out.push_str("[-]"),
            '⏹' => out.push_str("[!]"),
            '⛔' => out.push_str("[mem]"),
            '•' => out.push('*'),
            '├' => out.push_str("|-"),
            '└' => out.push_str("`-"),
            '│' => out.push('|'),
            '─' => out.push('-'),
            c if c.is_ascii() => out.push(c),
            _ => out.push('?'),
        }
    }
    out
}

fn verdict_symbol(verdict: Verdict, ascii: bool) -> &'static str {
    match verdict {
        Verdict::Verified => {
            if ascii {
                "[ok]"
            } else {
                "✓"
            }
        }
        Verdict::Disproved => {
            if ascii {
                "[x]"
            } else {
                "✗"
            }
        }
        Verdict::Unsupported => {
            if ascii {
                "[-]"
            } else {
                "⊘"
            }
        }
        Verdict::Inconclusive => {
            if ascii {
                "[?]"
            } else {
                "?"
            }
        }
        Verdict::Interrupted => {
            if ascii {
                "[!]"
            } else {
                "⏹"
            }
        }
        Verdict::ResourceExhausted => {
            if ascii {
                "[mem]"
            } else {
                "⛔"
            }
        }
        Verdict::InternalError => {
            if ascii {
                "[err]"
            } else {
                "✗"
            }
        }
    }
}

fn opt_text(value: &Option<String>) -> &str {
    value.as_deref().unwrap_or("unavailable")
}

fn push_math_progress_human(out: &mut String, mp: &MathematicalProgress, detailed: bool) {
    if mp.available {
        out.push_str(&format!(
            "  mathematical_progress: available=true current_operation={} why_needed={} latest_achievement={} determinacy={}\n",
            opt_text(&mp.current_operation),
            opt_text(&mp.why_needed),
            opt_text(&mp.latest_achievement),
            mp.determinacy.as_str()
        ));
        if detailed {
            out.push_str(&format!(
                "    source={} progress_stopped={} time_since_meaningful_progress_ms={} stall_threshold_ms={}\n",
                mp.source,
                mp.progress_stopped,
                mp.time_since_meaningful_progress_ms
                    .map(|v| format!("{v:.3}"))
                    .unwrap_or_else(|| "unavailable".to_string()),
                mp.stall_threshold_ms
                    .map(|v| v.to_string())
                    .unwrap_or_else(|| "unavailable".to_string())
            ));
            if let Some(note) = &mp.stall_note {
                out.push_str(&format!("    stall_note={note}\n"));
            }
        }
    } else {
        out.push_str(&format!(
            "  mathematical_progress: available=false determinacy={} unavailable_reason={}\n",
            mp.determinacy.as_str(),
            opt_text(&mp.unavailable_reason)
        ));
        if detailed {
            out.push_str(&format!("    source={}\n", mp.source));
        }
    }
}

fn format_optional_u64(value: Option<u64>) -> String {
    value
        .map(|n| n.to_string())
        .unwrap_or_else(|| "unavailable".to_string())
}

fn format_optional_bytes(value: Option<u64>) -> String {
    match value {
        Some(bytes) => format!(
            "{:.3} MiB ({bytes} bytes)",
            bytes as f64 / (1024.0 * 1024.0)
        ),
        None => "unavailable".to_string(),
    }
}

fn format_optional_list(value: Option<&[String]>) -> String {
    match value {
        Some(items) if items.is_empty() => "none".to_string(),
        Some(items) => items.join(", "),
        None => "unavailable".to_string(),
    }
}

// ---------------------------------------------------------------------------
// Adaptive refresh limiter (capped <= 12 Hz)
// ---------------------------------------------------------------------------

/// Caps interactive redraws at most 12 times per second (minimum gap 84 ms).
#[derive(Clone, Debug)]
pub struct RefreshLimiter {
    min_interval_ms: f64,
    last_ms: Option<f64>,
    pub updates: u64,
    pub suppressed: u64,
}

impl RefreshLimiter {
    pub fn new(max_hz: f64) -> Self {
        let hz = if max_hz.is_finite() && max_hz > 0.0 {
            max_hz.min(12.0)
        } else {
            12.0
        };
        RefreshLimiter {
            min_interval_ms: 1000.0 / hz,
            last_ms: None,
            updates: 0,
            suppressed: 0,
        }
    }

    pub fn allow_at(&mut self, now_ms: f64) -> bool {
        match self.last_ms {
            Some(last) if now_ms - last < self.min_interval_ms => {
                self.suppressed += 1;
                false
            }
            _ => {
                self.last_ms = Some(now_ms);
                self.updates += 1;
                true
            }
        }
    }

    pub fn min_interval_ms(&self) -> f64 {
        self.min_interval_ms
    }
}

// ---------------------------------------------------------------------------
// Renderers
// ---------------------------------------------------------------------------

pub trait Renderer: Send {
    fn id(&self) -> &'static str;
    fn on_event(&mut self, event: &ExecutionEvent) -> Result<(), String>;
    fn on_report(&mut self, report: &CompletionReport) -> Result<(), String>;
    fn on_diagnostic(&mut self, level: &str, message: &str) -> Result<(), String>;
    fn on_pause(&mut self, pause: &Json) -> Result<(), String> {
        writeln!(io::stdout(), "{}", json::encode(pause)).map_err(|e| e.to_string())
    }
    /// Emit a complete JSON document (dry-run plan, cached result, ...).
    fn on_json_document(&mut self, document: &Json) -> Result<(), String> {
        writeln!(io::stdout(), "{}", json::encode(document)).map_err(|e| e.to_string())
    }
    fn refresh_attempts(&self) -> (u64, u64) {
        (0, 0)
    }
}

/// Wraps any renderer so an error or panic is contained. A rendering failure
/// is recorded as degradation and never changes the verification result.
pub struct SafeRenderer {
    inner: Box<dyn Renderer>,
    degraded: Option<String>,
}

impl SafeRenderer {
    pub fn new(inner: Box<dyn Renderer>) -> Self {
        SafeRenderer {
            inner,
            degraded: None,
        }
    }

    pub fn id(&self) -> &'static str {
        self.inner.id()
    }

    pub fn degraded(&self) -> Option<&str> {
        self.degraded.as_deref()
    }

    pub fn refresh_attempts(&self) -> (u64, u64) {
        self.inner.refresh_attempts()
    }

    fn guard<F>(&mut self, operation: F)
    where
        F: FnOnce(&mut dyn Renderer) -> Result<(), String>,
    {
        if self.degraded.is_some() {
            return;
        }
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            operation(self.inner.as_mut())
        }));
        match result {
            Ok(Ok(())) => {}
            Ok(Err(error)) => self.degraded = Some(error),
            Err(payload) => {
                let message = if let Some(text) = payload.downcast_ref::<&str>() {
                    (*text).to_string()
                } else if let Some(text) = payload.downcast_ref::<String>() {
                    text.clone()
                } else {
                    "renderer panicked".to_string()
                };
                self.degraded = Some(format!("renderer panic: {message}"));
            }
        }
    }

    pub fn on_event(&mut self, event: &ExecutionEvent) {
        self.guard(|renderer| renderer.on_event(event));
    }

    pub fn on_report(&mut self, report: &CompletionReport) {
        self.guard(|renderer| renderer.on_report(report));
    }

    pub fn on_pause(&mut self, pause: &Json) {
        self.guard(|renderer| renderer.on_pause(pause));
    }

    pub fn on_json_document(&mut self, document: &Json) {
        self.guard(|renderer| renderer.on_json_document(document));
    }

    pub fn on_diagnostic(&mut self, level: &str, message: &str) {
        self.guard(|renderer| renderer.on_diagnostic(level, message));
    }
}

/// Human presentation. Interactive TTY output uses an understated braille
/// spinner refreshed at most 12 Hz; CI/non-TTY output prints one clean line
/// per event. Sparklines use real VmRSS samples carried by events.
pub struct HumanRenderer {
    opts: RenderOptions,
    stdout: Box<dyn Write + Send>,
    stderr: Box<dyn Write + Send>,
    limiter: RefreshLimiter,
    spinner_index: usize,
    line_active: bool,
    rss_samples: Vec<u64>,
    last_detail: Option<String>,
    animation_started: bool,
    last_tier: AdaptiveTier,
    last_phase_seen: Option<String>,
}

impl HumanRenderer {
    pub fn new(opts: RenderOptions) -> Self {
        Self::with_writers(opts, Box::new(io::stdout()), Box::new(io::stderr()))
    }

    pub fn with_writers(
        opts: RenderOptions,
        stdout: Box<dyn Write + Send>,
        stderr: Box<dyn Write + Send>,
    ) -> Self {
        HumanRenderer {
            opts,
            stdout,
            stderr,
            limiter: RefreshLimiter::new(12.0),
            spinner_index: 0,
            line_active: false,
            rss_samples: Vec::new(),
            last_detail: None,
            animation_started: false,
            last_tier: AdaptiveTier::Immediate,
            last_phase_seen: None,
        }
    }

    fn spinner(&mut self) -> &'static str {
        const BRAILLE: [&str; 10] = ["⠋", "⠙", "⠹", "⠸", "⠼", "⠴", "⠦", "⠧", "⠇", "⠏"];
        const ASCII: [&str; 4] = ["|", "/", "-", "\\"];
        if self.opts.ascii {
            let frame = ASCII[self.spinner_index % ASCII.len()];
            self.spinner_index += 1;
            frame
        } else {
            let frame = BRAILLE[self.spinner_index % BRAILLE.len()];
            self.spinner_index += 1;
            frame
        }
    }

    fn push_rss_sample(&mut self, event: &ExecutionEvent) {
        if let Some(rss) = event.resources.rss_bytes {
            self.rss_samples.push(rss);
            if self.rss_samples.len() > 64 {
                let excess = self.rss_samples.len() - 64;
                self.rss_samples.drain(0..excess);
            }
        }
    }

    fn sparkline(&self) -> Option<String> {
        if self.rss_samples.len() < 2 || !self.opts.sparkline {
            return None;
        }
        let min = *self.rss_samples.iter().min()?;
        let max = *self.rss_samples.iter().max()?;
        let blocks_unicode: [char; 8] = ['▁', '▂', '▃', '▄', '▅', '▆', '▇', '█'];
        let blocks_ascii: [char; 4] = ['.', 'o', 'O', '#'];
        let span = max.saturating_sub(min).max(1);
        let mut out = String::new();
        for sample in self.rss_samples.iter().rev().take(32).rev() {
            let normalized = ((sample - min) as f64 / span as f64).clamp(0.0, 1.0);
            if self.opts.ascii {
                let index = ((normalized * (blocks_ascii.len() - 1) as f64).round()) as usize;
                out.push(blocks_ascii[index]);
            } else {
                let index = ((normalized * (blocks_unicode.len() - 1) as f64).round()) as usize;
                out.push(blocks_unicode[index]);
            }
        }
        Some(out)
    }

    fn clear_line(&mut self) -> Result<(), String> {
        if self.line_active {
            write!(self.stderr, "\r\x1b[2K").map_err(|e| e.to_string())?;
            self.line_active = false;
        }
        Ok(())
    }

    fn effective_width(&self) -> usize {
        if self.opts.interactive && self.opts.tty && !self.opts.ci && !self.opts.fixed_width {
            crate::tools::proc::terminal_width().clamp(20, 240)
        } else {
            self.opts.width.clamp(20, 240)
        }
    }

    fn sanitize(&self, text: &str) -> String {
        let flat: String = text
            .chars()
            .map(|ch| match ch {
                '\n' | '\r' | '\t' => ' ',
                other => other,
            })
            .collect();
        if self.opts.ascii {
            ascii_transliterate(&flat)
        } else {
            flat
        }
    }

    fn fit(&self, text: &str) -> String {
        let clean = self.sanitize(text);
        let width = self.effective_width();
        if clean.chars().count() <= width {
            clean
        } else {
            let mut out: String = clean.chars().take(width.saturating_sub(3)).collect();
            out.push_str("...");
            out
        }
    }

    fn progress_bar(&self, event: &ExecutionEvent) -> Option<String> {
        let (done, total) = match (event.progress.completed, event.progress.total) {
            (Some(done), Some(total)) if total > 0 => (done, total),
            _ => return None,
        };
        let width = (self.effective_width() / 6).clamp(4, 16);
        let fraction = (done as f64 / total as f64).clamp(0.0, 1.0);
        let mut bar = String::new();
        if self.opts.ascii {
            let filled = (fraction * width as f64).floor() as usize;
            let remainder = fraction * width as f64 - filled as f64;
            for index in 0..width {
                if index < filled {
                    bar.push('#');
                } else if index == filled && remainder > 0.05 {
                    bar.push('=');
                } else {
                    bar.push('.');
                }
            }
        } else {
            let partials: [char; 8] = [' ', '▏', '▎', '▍', '▌', '▋', '▊', '▉'];
            let units = (fraction * width as f64 * 8.0).round() as usize;
            let full = (units / 8).min(width);
            let remainder = units % 8;
            for _ in 0..full {
                bar.push('█');
            }
            if full < width && remainder > 0 {
                bar.push(partials[remainder]);
            }
            while bar.chars().count() < width {
                bar.push('░');
            }
        }
        Some(format!("[{bar}]"))
    }

    fn math_inline(&self, event: &ExecutionEvent, detailed: bool) -> String {
        let mp = event.mathematical_progress();
        if mp.available {
            if detailed {
                format!(
                    "math[available]: op={} | why={} | latest={} | determinacy={} | source={}",
                    opt_text(&mp.current_operation),
                    opt_text(&mp.why_needed),
                    opt_text(&mp.latest_achievement),
                    mp.determinacy.as_str(),
                    mp.source
                )
            } else {
                format!(
                    "math[available]: op={} | why={} | latest={} | determinacy={}",
                    opt_text(&mp.current_operation),
                    opt_text(&mp.why_needed),
                    opt_text(&mp.latest_achievement),
                    mp.determinacy.as_str()
                )
            }
        } else if detailed {
            format!(
                "math[unavailable]: reason={} | source={}",
                opt_text(&mp.unavailable_reason),
                mp.source
            )
        } else {
            format!(
                "math[unavailable]: reason={}",
                opt_text(&mp.unavailable_reason)
            )
        }
    }

    fn interactive_text(
        &self,
        event: &ExecutionEvent,
        tier: AdaptiveTier,
        detailed: bool,
    ) -> String {
        let progress = match (event.progress.completed, event.progress.total) {
            (Some(done), Some(total)) => format!("[{done}/{total} {}]", event.progress.unit),
            _ => "[progress unavailable]".to_string(),
        };
        let mp = event.mathematical_progress();
        let math = if mp.available {
            format!(
                "math[available]: op={} | latest={} | det={}",
                opt_text(&mp.current_operation),
                opt_text(&mp.latest_achievement),
                mp.determinacy.as_str()
            )
        } else {
            format!("math[unavailable]: {}", opt_text(&mp.unavailable_reason))
        };
        let mut parts = vec![
            format!("phase={}", event.phase),
            format!("progress={progress}"),
            format!("elapsed_ms={:.1}", event.elapsed_ms),
            math,
        ];
        if let Some(bytes) = event.resources.rss_bytes {
            parts.push(format!("resources_rss_bytes={bytes}"));
        } else {
            parts.push("resources_rss_bytes=unavailable".to_string());
        }
        if detailed || tier != AdaptiveTier::Immediate {
            parts.push(format!("tier={}", tier.as_str()));
        }
        if detailed || tier == AdaptiveTier::PhaseProgress {
            if let Some(bar) = self.progress_bar(event) {
                parts.push(format!("bar={bar}"));
            }
        }
        if detailed || tier == AdaptiveTier::Extended {
            let eta = match event.eta.point_ms {
                Some(point) => format!("eta={point:.1}ms"),
                None => "eta=unavailable".to_string(),
            };
            parts.push(eta);
            let workers = match event.metrics.get("worker_count").and_then(Json::as_u64) {
                Some(count) => format!("workers={count}"),
                None => "agg=unavailable".to_string(),
            };
            parts.push(workers);
        }
        if detailed {
            if let Some(why) = &mp.why_needed {
                parts.push(format!("why={why}"));
            }
            if let Some(detail) = &event.detail {
                parts.push(format!("detail={detail}"));
            }
        }
        parts.join(" | ")
    }

    fn progress_text(&self, event: &ExecutionEvent, tier: AdaptiveTier, detailed: bool) -> String {
        if self.opts.interactive {
            return self.interactive_text(event, tier, detailed);
        }
        let progress = match (event.progress.completed, event.progress.total) {
            (Some(done), Some(total)) => format!("[{done}/{total} {}]", event.progress.unit),
            _ => "[progress unavailable]".to_string(),
        };
        let mut parts = vec![format!("phase={} progress={}", event.phase, progress)];
        if detailed || matches!(tier, AdaptiveTier::PhaseProgress | AdaptiveTier::Extended) {
            if let Some(bar) = self.progress_bar(event) {
                parts.push(format!("bar={bar}"));
            }
        }
        if let Some(detail) = &event.detail {
            parts.push(format!("detail={detail}"));
        }
        parts.push(format!("elapsed_ms={:.1}", event.elapsed_ms));
        if let Some(bytes) = event.resources.rss_bytes {
            parts.push(format!("resources_rss_bytes={bytes}"));
        } else {
            parts.push("resources_rss_bytes=unavailable".to_string());
        }
        if detailed || tier != AdaptiveTier::Immediate {
            parts.push(format!("tier={}", tier.as_str()));
        }
        parts.push(self.math_inline(event, detailed));
        parts.join(" | ")
    }

    fn extended_text(
        &self,
        event: &ExecutionEvent,
        tier: AdaptiveTier,
        detailed: bool,
    ) -> Option<String> {
        if !(detailed || tier == AdaptiveTier::Extended) {
            return None;
        }
        let eta = match event.eta.point_ms {
            Some(point) => format!(
                "eta_point_ms={point:.1} eta_confidence={} eta_basis={}",
                event.eta.confidence.as_str(),
                event.eta.basis
            ),
            None => format!("eta=unavailable ({})", event.eta.basis),
        };
        let rss = match event.resources.rss_bytes {
            Some(bytes) => format!("rss={:.1}MiB", bytes as f64 / (1024.0 * 1024.0)),
            None => "rss=unavailable".to_string(),
        };
        let mut parts = vec![eta, rss];
        if let Some(spark) = self.sparkline() {
            parts.push(format!("rss_sparkline={spark}"));
        }
        let workers = match event.metrics.get("worker_count").and_then(Json::as_u64) {
            Some(count) => format!("workers={count}"),
            None => "workers=1 sequential; aggregate=unavailable (no concurrent worker data)"
                .to_string(),
        };
        parts.push(workers);
        Some(parts.join(" | "))
    }

    fn stall_text(&self, event: &ExecutionEvent) -> String {
        let mp = event.mathematical_progress();
        format!(
            "stalled: meaningful_progress_stopped=true | time_since_meaningful_progress_ms={} | stall_threshold_ms={} | latest_achievement={} | note={}",
            mp.time_since_meaningful_progress_ms
                .map(|v| format!("{v:.3}"))
                .unwrap_or_else(|| "unavailable".to_string()),
            mp.stall_threshold_ms
                .map(|v| v.to_string())
                .unwrap_or_else(|| "unavailable".to_string()),
            opt_text(&mp.latest_achievement),
            mp.stall_note
                .clone()
                .or_else(|| event.detail.clone())
                .unwrap_or_else(|| "no detail".to_string())
        )
    }
}

impl Drop for HumanRenderer {
    fn drop(&mut self) {
        if self.line_active {
            let _ = writeln!(self.stderr);
            self.line_active = false;
        }
        let _ = self.stderr.flush();
        let _ = self.stdout.flush();
    }
}

impl Renderer for HumanRenderer {
    fn id(&self) -> &'static str {
        "human"
    }

    fn on_event(&mut self, event: &ExecutionEvent) -> Result<(), String> {
        self.push_rss_sample(event);
        let tier = adaptive_tier(event.elapsed_ms);
        self.last_tier = tier;
        if self.opts.quiet {
            return Ok(());
        }
        if self.opts.format != OutputFormat::Human {
            return Ok(());
        }
        let is_stall = event.event == "stall";
        let is_diagnostic = matches!(event.event.as_str(), "diagnostic" | "error");
        let detailed =
            self.opts.effective_presentation() == Presentation::Detailed || self.opts.verbose;
        if self.opts.interactive {
            if is_stall {
                self.clear_line()?;
                let text = self.fit(&self.stall_text(event));
                writeln!(
                    self.stderr,
                    "{}",
                    paint_with_theme(&text, "31", self.opts.color, self.opts.theme)
                )
                .map_err(|e| e.to_string())?;
                self.stderr.flush().map_err(|e| e.to_string())?;
                self.last_detail = event.detail.clone();
                return Ok(());
            }
            if !self.limiter.allow_at(event.elapsed_ms) {
                return Ok(());
            }
            let text = self.progress_text(event, tier, detailed);
            if is_diagnostic {
                self.clear_line()?;
                writeln!(
                    self.stderr,
                    "{} {}",
                    paint_with_theme("note", "33", self.opts.color, self.opts.theme),
                    self.fit(&text)
                )
                .map_err(|e| e.to_string())?;
            } else if tier == AdaptiveTier::Immediate && !self.animation_started {
                // <150 ms: no animation, one clean static line.
                writeln!(self.stderr, "{}", self.fit(&text)).map_err(|e| e.to_string())?;
            } else {
                self.animation_started = true;
                let spinner = self.spinner();
                let line = format!(
                    "\r\x1b[2K{} {}",
                    paint_with_theme(spinner, "36", self.opts.color, self.opts.theme),
                    self.fit(&text)
                );
                write!(self.stderr, "{line}").map_err(|e| e.to_string())?;
                self.line_active = true;
            }
            self.stderr.flush().map_err(|e| e.to_string())?;
        } else {
            // Clean CI / non-TTY output: one line per selected event, no ESC.
            let text = if is_stall {
                self.stall_text(event)
            } else {
                self.progress_text(event, tier, detailed)
            };
            if is_stall
                || is_diagnostic
                || detailed
                || self.opts.verbose
                || event.event.starts_with("phase.")
                || event.event.starts_with("run.")
                || (tier != AdaptiveTier::Immediate
                    && matches!(
                        self.opts.presentation,
                        Presentation::Interactive | Presentation::Detailed
                    ))
            {
                let (base, math_part) = match text.split_once(" | math[") {
                    Some((base, rest)) => (base.to_string(), format!("math[{rest}")),
                    None => (text.clone(), String::new()),
                };
                if detailed && !is_diagnostic && !is_stall {
                    if self.last_phase_seen.as_deref() != Some(event.phase.as_str()) {
                        writeln!(
                            self.stderr,
                            "{}",
                            self.fit(&format!("phase {}", event.phase))
                        )
                        .map_err(|e| e.to_string())?;
                        self.last_phase_seen = Some(event.phase.clone());
                    }
                    let connector = if self.opts.ascii { "|- " } else { "├─ " };
                    writeln!(
                        self.stderr,
                        "{}",
                        self.fit(&format!("  {}{}", connector, base))
                    )
                    .map_err(|e| e.to_string())?;
                } else {
                    writeln!(self.stderr, "{}", self.fit(&base)).map_err(|e| e.to_string())?;
                }
                if !math_part.is_empty() {
                    writeln!(self.stderr, "{}", self.fit(&format!("  {math_part}")))
                        .map_err(|e| e.to_string())?;
                }
                if !is_stall && !is_diagnostic {
                    if let Some(extra) = self.extended_text(event, tier, detailed) {
                        writeln!(self.stderr, "{}", self.fit(&format!("  {extra}")))
                            .map_err(|e| e.to_string())?;
                    }
                }
            }
            self.stderr.flush().map_err(|e| e.to_string())?;
        }
        self.last_detail = event.detail.clone();
        Ok(())
    }

    fn on_report(&mut self, report: &CompletionReport) -> Result<(), String> {
        self.clear_line()?;
        let rendered = report.render_human(&self.opts);
        write!(self.stdout, "{rendered}").map_err(|e| e.to_string())?;
        self.stdout.flush().map_err(|e| e.to_string())?;
        if !self.opts.quiet && self.opts.interactive {
            let symbol = verdict_symbol(report.verdict, self.opts.ascii);
            writeln!(
                self.stderr,
                "{} completion: {} ({} ms)",
                paint_with_theme(symbol, "36", self.opts.color, self.opts.theme),
                report.verdict.as_str(),
                format!("{:.1}", report.duration_ms)
            )
            .map_err(|e| e.to_string())?;
            self.stderr.flush().map_err(|e| e.to_string())?;
        }
        Ok(())
    }

    fn on_diagnostic(&mut self, level: &str, message: &str) -> Result<(), String> {
        if self.opts.quiet {
            return Ok(());
        }
        self.clear_line()?;
        writeln!(self.stderr, "{}", self.fit(&format!("{level}: {message}")))
            .map_err(|e| e.to_string())?;
        self.stderr.flush().map_err(|e| e.to_string())?;
        Ok(())
    }

    fn on_json_document(&mut self, document: &Json) -> Result<(), String> {
        let schema = document.get("schema").and_then(Json::as_str).unwrap_or("");
        match schema {
            "tekmerion.verification-plan/1" | "tekmerion.execution-plan/1" => {
                let mut out = String::new();
                let plan_mode = document
                    .get("mode")
                    .and_then(Json::as_str)
                    .unwrap_or("dry-run");
                out.push_str(&format!(
                    "verification plan ({}): target {} ({})\n",
                    plan_mode,
                    document.get("target").and_then(Json::as_str).unwrap_or("?"),
                    document
                        .get("target_kind")
                        .and_then(Json::as_str)
                        .unwrap_or("?")
                ));
                if let Some(duration) = document.get("estimated_duration") {
                    out.push_str(&format!(
                    "  estimated_duration: available={} total_ms={} remaining_ms={} confidence={}\n",
                    duration
                        .get("available")
                        .and_then(Json::as_bool)
                        .map(|b| b.to_string())
                        .unwrap_or_else(|| "?".to_string()),
                    json::encode(duration.get("total").unwrap_or(&Json::Null)),
                    json::encode(duration.get("remaining").unwrap_or(&Json::Null)),
                    duration
                        .get("confidence")
                        .and_then(Json::as_str)
                        .unwrap_or("?")
                ));
                }
                if let Some(critical) = document
                    .get("estimated_duration")
                    .and_then(|duration| duration.get("critical_path_eta"))
                {
                    out.push_str(&format!(
                        "  critical_path_eta: available={} point_ms={} lower_ms={} upper_ms={} parallelism={} confidence={}\n",
                        critical
                            .get("available")
                            .and_then(Json::as_bool)
                            .map(|b| b.to_string())
                            .unwrap_or_else(|| "?".to_string()),
                        json::encode(critical.get("point_ms").unwrap_or(&Json::Null)),
                        json::encode(critical.get("lower_ms").unwrap_or(&Json::Null)),
                        json::encode(critical.get("upper_ms").unwrap_or(&Json::Null)),
                        critical
                            .get("parallelism")
                            .and_then(|p| p.get("workers"))
                            .map(|v| json::encode(v))
                            .unwrap_or_else(|| "?".to_string()),
                        critical
                            .get("confidence")
                            .and_then(Json::as_str)
                            .unwrap_or("?")
                    ));
                }
                if let Some(phase_plan) = document.get("multi_phase_estimate") {
                    if !phase_plan.is_null() {
                        out.push_str(&format!(
                            "  multi_phase_estimate: available={} total_point_ms={} total_lower_ms={} total_upper_ms={} steps={} confidence={}\n",
                            phase_plan
                                .get("available")
                                .and_then(Json::as_bool)
                                .map(|b| b.to_string())
                                .unwrap_or_else(|| "?".to_string()),
                            json::encode(phase_plan.get("total_point_ms").unwrap_or(&Json::Null)),
                            json::encode(phase_plan.get("total_lower_ms").unwrap_or(&Json::Null)),
                            json::encode(phase_plan.get("total_upper_ms").unwrap_or(&Json::Null)),
                            json::encode(phase_plan.get("step_count").unwrap_or(&Json::Null)),
                            phase_plan
                                .get("confidence")
                                .and_then(Json::as_str)
                                .unwrap_or("?")
                        ));
                    }
                }
                if let Some(memory) = document.get("expected_peak_memory") {
                    out.push_str(&format!(
                        "  expected_peak_memory: available={} bytes={} confidence={}\n",
                        memory
                            .get("available")
                            .and_then(Json::as_bool)
                            .map(|b| b.to_string())
                            .unwrap_or_else(|| "?".to_string()),
                        json::encode(memory.get("bytes").unwrap_or(&Json::Null)),
                        memory
                            .get("confidence")
                            .and_then(Json::as_str)
                            .unwrap_or("?")
                    ));
                }
                if let Some(dominant) = document.get("dominant_remaining_dependency") {
                    if !dominant.is_null() {
                        out.push_str(&format!(
                            "  dominant_remaining_dependency: available={} kind={} id={}\n",
                            dominant
                                .get("available")
                                .and_then(Json::as_bool)
                                .map(|b| b.to_string())
                                .unwrap_or_else(|| "?".to_string()),
                            dominant
                                .get("kind")
                                .and_then(Json::as_str)
                                .unwrap_or("none"),
                            dominant.get("id").and_then(Json::as_str).unwrap_or("none")
                        ));
                    }
                }
                if let Some(change) = document.get("eta_change") {
                    if !change.is_null() {
                        out.push_str(&format!(
                            "  eta_change: available={} delta_ms={} causes={}\n",
                            change
                                .get("available")
                                .and_then(Json::as_bool)
                                .map(|b| b.to_string())
                                .unwrap_or_else(|| "?".to_string()),
                            json::encode(change.get("delta_ms").unwrap_or(&Json::Null)),
                            json::encode(change.get("cause_codes").unwrap_or(&Json::Null))
                        ));
                    }
                }
                if let Some(contract) = document.get("resource_contract") {
                    out.push_str(&format!(
                    "  resource_contract: timeout_ms={} memory_limit_bytes={} jobs={} max_attempts={}\n",
                    json::encode(contract.get("timeout_ms").unwrap_or(&Json::Null)),
                    json::encode(contract.get("memory_limit_bytes").unwrap_or(&Json::Null)),
                    json::encode(contract.get("jobs").unwrap_or(&Json::Null)),
                    json::encode(contract.get("max_attempts").unwrap_or(&Json::Null))
                ));
                }
                out.push_str(&format!(
                    "  input_digest: {}\n  spec_digest: {}\n",
                    document
                        .get("input_digest")
                        .and_then(Json::as_str)
                        .unwrap_or("?"),
                    document
                        .get("spec_digest")
                        .and_then(Json::as_str)
                        .unwrap_or("?")
                ));
                if let Some(Json::Arr(phases)) = document.get("phases") {
                    out.push_str(&format!("  phases ({}):\n", phases.len()));
                    for phase in phases {
                        out.push_str(&format!(
                            "    {} {}\n",
                            phase.get("phase").and_then(Json::as_str).unwrap_or("?"),
                            phase
                                .get("stage")
                                .or_else(|| phase.get("obligation_id"))
                                .or_else(|| phase.get("path"))
                                .and_then(Json::as_str)
                                .unwrap_or("")
                        ));
                    }
                }
                if let Some(Json::Arr(deps)) = document.get("dependencies") {
                    out.push_str(&format!("  dependencies ({}):\n", deps.len()));
                    for dep in deps {
                        out.push_str(&format!(
                            "    {} role={} exists={} expected={} actual={}\n",
                            dep.get("path").and_then(Json::as_str).unwrap_or("?"),
                            dep.get("role").and_then(Json::as_str).unwrap_or("?"),
                            dep.get("exists")
                                .map(|v| match v {
                                    Json::Bool(b) => b.to_string(),
                                    _ => "?".to_string(),
                                })
                                .unwrap_or_else(|| "?".to_string()),
                            dep.get("expected_sha256")
                                .and_then(Json::as_str)
                                .unwrap_or("-"),
                            dep.get("actual_sha256")
                                .and_then(Json::as_str)
                                .unwrap_or("-")
                        ));
                    }
                }
                if let Some(estimator) = document.get("estimator") {
                    out.push_str(&format!(
                        "  estimator: confidence={} point_ms={} lower_ms={} upper_ms={} basis={}\n",
                        estimator
                            .get("confidence")
                            .and_then(Json::as_str)
                            .unwrap_or("?"),
                        estimator
                            .get("point_ms")
                            .map(|v| json::encode(v))
                            .unwrap_or_else(|| "null".to_string()),
                        estimator
                            .get("lower_ms")
                            .map(|v| json::encode(v))
                            .unwrap_or_else(|| "null".to_string()),
                        estimator
                            .get("upper_ms")
                            .map(|v| json::encode(v))
                            .unwrap_or_else(|| "null".to_string()),
                        estimator.get("basis").and_then(Json::as_str).unwrap_or("?")
                    ));
                }
                if let Some(cache) = document.get("cache") {
                    out.push_str(&format!(
                        "  cache: {}\n",
                        cache
                            .get("explanation")
                            .and_then(Json::as_str)
                            .unwrap_or("?")
                    ));
                }
                out.push_str(&format!(
                    "  note: {}\n",
                    document.get("note").and_then(Json::as_str).unwrap_or("")
                ));
                write!(self.stdout, "{out}").map_err(|e| e.to_string())?;
                self.stdout.flush().map_err(|e| e.to_string())?;
                Ok(())
            }
            "tekmerion.completion-report/1" => {
                let mut lines = String::new();
                lines.push_str(&format!(
                    "verdict: {}\n  target: {} ({})\n  reason: {}\n  duration_ms: {}\n  receipt_hash: {}\n",
                    document.get("verdict").and_then(Json::as_str).unwrap_or("?"),
                    document.get("target").and_then(Json::as_str).unwrap_or("?"),
                    document.get("target_kind").and_then(Json::as_str).unwrap_or("?"),
                    document
                        .get("verdict_reason")
                        .and_then(|r| r.get("message"))
                        .and_then(Json::as_str)
                        .unwrap_or("?"),
                    document.get("duration_ms").and_then(|v| match v { Json::Num(n) => Some(format!("{n:.3}")), _ => None }).unwrap_or_else(|| "unavailable".to_string()),
                    document.get("receipt_hash").and_then(Json::as_str).unwrap_or("?")
                ));
                write!(self.stdout, "{lines}").map_err(|e| e.to_string())?;
                self.stdout.flush().map_err(|e| e.to_string())?;
                Ok(())
            }
            "tekmerion.cli-error/1" => {
                let mut lines = String::new();
                lines.push_str(&format!(
                    "error [{}]{}: {}\n",
                    document
                        .get("code")
                        .and_then(Json::as_str)
                        .unwrap_or("error"),
                    document
                        .get("diagnostic_code")
                        .and_then(Json::as_str)
                        .map(|code| format!(" ({code})"))
                        .unwrap_or_default(),
                    document.get("message").and_then(Json::as_str).unwrap_or("")
                ));
                if let Some(recovery) = document.get("recovery").and_then(Json::as_str) {
                    lines.push_str(&format!("recovery: {recovery}\n"));
                }
                write!(self.stdout, "{lines}").map_err(|e| e.to_string())?;
                self.stdout.flush().map_err(|e| e.to_string())?;
                Ok(())
            }
            _ => {
                writeln!(self.stdout, "{}", json::encode(document)).map_err(|e| e.to_string())?;
                self.stdout.flush().map_err(|e| e.to_string())?;
                Ok(())
            }
        }
    }

    fn on_pause(&mut self, pause: &Json) -> Result<(), String> {
        self.clear_line()?;
        let run_id = pause.get("run_id").and_then(Json::as_str).unwrap_or("?");
        let after = pause
            .get("paused_after")
            .and_then(Json::as_str)
            .unwrap_or("?");
        writeln!(
            self.stdout,
            "paused after {after} (run_id {}); resume with: tekmerion runs resume {}",
            run_id, run_id
        )
        .map_err(|e| e.to_string())?;
        self.stdout.flush().map_err(|e| e.to_string())?;
        Ok(())
    }

    fn refresh_attempts(&self) -> (u64, u64) {
        (self.limiter.updates, self.limiter.suppressed)
    }
}

/// JSON presentation: stdout carries exactly one canonical JSON document; when
/// `--verbose`, event diagnostics go to stderr as NDJSON lines.
pub struct JsonRenderer {
    opts: RenderOptions,
    stdout: Box<dyn Write + Send>,
    stderr: Box<dyn Write + Send>,
}

impl JsonRenderer {
    pub fn new(opts: RenderOptions) -> Self {
        Self::with_writers(opts, Box::new(io::stdout()), Box::new(io::stderr()))
    }

    pub fn with_writers(
        opts: RenderOptions,
        stdout: Box<dyn Write + Send>,
        stderr: Box<dyn Write + Send>,
    ) -> Self {
        JsonRenderer {
            opts,
            stdout,
            stderr,
        }
    }
}

impl Renderer for JsonRenderer {
    fn id(&self) -> &'static str {
        "json"
    }

    fn on_event(&mut self, event: &ExecutionEvent) -> Result<(), String> {
        if self.opts.verbose && !self.opts.quiet {
            writeln!(self.stderr, "{}", event.to_ndjson_line()).map_err(|e| e.to_string())?;
            self.stderr.flush().map_err(|e| e.to_string())?;
        }
        Ok(())
    }

    fn on_report(&mut self, report: &CompletionReport) -> Result<(), String> {
        writeln!(self.stdout, "{}", json::encode(&report.to_json())).map_err(|e| e.to_string())?;
        self.stdout.flush().map_err(|e| e.to_string())?;
        Ok(())
    }

    fn on_diagnostic(&mut self, level: &str, message: &str) -> Result<(), String> {
        if self.opts.quiet {
            return Ok(());
        }
        let mut map = BTreeMap::new();
        map.insert("level".into(), Json::Str(level.to_string()));
        map.insert("message".into(), Json::Str(message.to_string()));
        writeln!(self.stderr, "{}", json::encode(&Json::Obj(map))).map_err(|e| e.to_string())?;
        self.stderr.flush().map_err(|e| e.to_string())?;
        Ok(())
    }

    fn on_pause(&mut self, pause: &Json) -> Result<(), String> {
        writeln!(self.stdout, "{}", json::encode(pause)).map_err(|e| e.to_string())?;
        self.stdout.flush().map_err(|e| e.to_string())?;
        Ok(())
    }

    fn on_json_document(&mut self, document: &Json) -> Result<(), String> {
        writeln!(self.stdout, "{}", json::encode(document)).map_err(|e| e.to_string())?;
        self.stdout.flush().map_err(|e| e.to_string())?;
        Ok(())
    }
}

/// NDJSON presentation: every execution event is one JSON line on stdout,
/// followed by the completion report as the final line. Diagnostics stay on
/// stderr so stderr never contaminates the machine stream.
pub struct NdjsonRenderer {
    opts: RenderOptions,
    stdout: Box<dyn Write + Send>,
    stderr: Box<dyn Write + Send>,
}

impl NdjsonRenderer {
    pub fn new(opts: RenderOptions) -> Self {
        Self::with_writers(opts, Box::new(io::stdout()), Box::new(io::stderr()))
    }

    pub fn with_writers(
        opts: RenderOptions,
        stdout: Box<dyn Write + Send>,
        stderr: Box<dyn Write + Send>,
    ) -> Self {
        NdjsonRenderer {
            opts,
            stdout,
            stderr,
        }
    }
}

impl Renderer for NdjsonRenderer {
    fn id(&self) -> &'static str {
        "ndjson"
    }

    fn on_event(&mut self, event: &ExecutionEvent) -> Result<(), String> {
        writeln!(self.stdout, "{}", event.to_ndjson_line()).map_err(|e| e.to_string())?;
        self.stdout.flush().map_err(|e| e.to_string())?;
        Ok(())
    }

    fn on_report(&mut self, report: &CompletionReport) -> Result<(), String> {
        writeln!(self.stdout, "{}", json::encode(&report.to_json())).map_err(|e| e.to_string())?;
        self.stdout.flush().map_err(|e| e.to_string())?;
        Ok(())
    }

    fn on_diagnostic(&mut self, level: &str, message: &str) -> Result<(), String> {
        if self.opts.quiet {
            return Ok(());
        }
        writeln!(self.stderr, "{level}: {message}").map_err(|e| e.to_string())?;
        self.stderr.flush().map_err(|e| e.to_string())?;
        Ok(())
    }

    fn on_pause(&mut self, pause: &Json) -> Result<(), String> {
        writeln!(self.stdout, "{}", json::encode(pause)).map_err(|e| e.to_string())?;
        self.stdout.flush().map_err(|e| e.to_string())?;
        Ok(())
    }

    fn on_json_document(&mut self, document: &Json) -> Result<(), String> {
        writeln!(self.stdout, "{}", json::encode(document)).map_err(|e| e.to_string())?;
        self.stdout.flush().map_err(|e| e.to_string())?;
        Ok(())
    }
}

pub fn make_renderer(opts: RenderOptions) -> Box<dyn Renderer> {
    match opts.format {
        OutputFormat::Human => Box::new(HumanRenderer::new(opts)),
        OutputFormat::Json => Box::new(JsonRenderer::new(opts)),
        OutputFormat::Ndjson => Box::new(NdjsonRenderer::new(opts)),
    }
}

pub fn make_renderer_with_writers(
    opts: RenderOptions,
    stdout: Box<dyn Write + Send>,
    stderr: Box<dyn Write + Send>,
) -> Box<dyn Renderer> {
    match opts.format {
        OutputFormat::Human => Box::new(HumanRenderer::with_writers(opts, stdout, stderr)),
        OutputFormat::Json => Box::new(JsonRenderer::with_writers(opts, stdout, stderr)),
        OutputFormat::Ndjson => Box::new(NdjsonRenderer::with_writers(opts, stdout, stderr)),
    }
}

/// Reconstruct the reported state deterministically from a recorded event
/// stream: last verdict event, phase completion set, telemetry snapshot,
/// obligation/checker fields and duration. Returns an error when the stream is
/// not strictly ordered by sequence.
pub fn replay_events(events: &[ExecutionEvent]) -> Result<Json, String> {
    let mut expected_sequence = 0u64;
    let mut completed_phases: Vec<String> = Vec::new();
    let mut started_phases: Vec<String> = Vec::new();
    let mut last_verdict_event: Option<&ExecutionEvent> = None;
    let mut last_metrics: Option<Json> = None;
    let mut last_event_kind = String::new();
    let mut total_elapsed_ms = 0.0f64;
    let mut max_peak_rss: Option<u64> = None;
    let mut run_id = String::new();
    let mut correlation_id = String::new();
    let mut target: Option<String> = None;
    let mut stall_count = 0u64;
    for event in events {
        if event.sequence != expected_sequence {
            return Err(format!(
                "non-deterministic or corrupted journal: expected sequence {expected_sequence}, found {}",
                event.sequence
            ));
        }
        expected_sequence += 1;
        if run_id.is_empty() {
            run_id = event.run_id.clone();
            correlation_id = event.correlation_id.clone();
        } else if event.run_id != run_id || event.correlation_id != correlation_id {
            return Err("journal mixes run_id/correlation_id values".to_string());
        }
        if target.is_none() {
            target = event.target.clone();
        }
        total_elapsed_ms = total_elapsed_ms.max(event.elapsed_ms);
        if let Some(peak) = event.resources.peak_rss_bytes {
            max_peak_rss = Some(max_peak_rss.map_or(peak, |current| current.max(peak)));
        }
        match event.event.as_str() {
            "phase.started" => {
                if !started_phases.contains(&event.phase) {
                    started_phases.push(event.phase.clone());
                }
            }
            "phase.completed" => {
                if !completed_phases.contains(&event.phase) {
                    completed_phases.push(event.phase.clone());
                }
            }
            "stall" => stall_count += 1,
            "verdict" => {
                last_verdict_event = Some(event);
                // New events carry the telemetry snapshot at top level; older
                // streams may have nested it under "telemetry".
                last_metrics = match event.metrics.get("telemetry") {
                    Some(value) => Some(value.clone()),
                    None => Some(Telemetry::from_json(&Json::Obj(event.metrics.clone())).to_json()),
                };
            }
            _ => {}
        }
        last_event_kind = event.event.clone();
    }
    let mut map = BTreeMap::new();
    map.insert(
        "schema".into(),
        Json::Str("tekmerion.run-replay/1".to_string()),
    );
    map.insert("run_id".into(), Json::Str(run_id));
    map.insert("correlation_id".into(), Json::Str(correlation_id));
    map.insert("target".into(), target.map(Json::Str).unwrap_or(Json::Null));
    map.insert("event_count".into(), Json::Num(events.len() as f64));
    map.insert("last_event".into(), Json::Str(last_event_kind));
    map.insert(
        "started_phases".into(),
        Json::Arr(started_phases.into_iter().map(Json::Str).collect()),
    );
    map.insert(
        "completed_phases".into(),
        Json::Arr(completed_phases.into_iter().map(Json::Str).collect()),
    );
    map.insert("stall_count".into(), Json::Num(stall_count as f64));
    map.insert("duration_ms".into(), Json::Num(total_elapsed_ms));
    map.insert(
        "peak_memory_bytes".into(),
        max_peak_rss
            .map(|n| Json::Num(n as f64))
            .unwrap_or(Json::Null),
    );
    map.insert(
        "verdict_event".into(),
        last_verdict_event
            .map(|event| event.to_json())
            .unwrap_or(Json::Null),
    );
    map.insert("telemetry".into(), last_metrics.unwrap_or(Json::Null));
    Ok(Json::Obj(map))
}

pub fn confidence_rank(confidence: Confidence) -> u8 {
    confidence.rank()
}

pub fn phase_order(phase: &str) -> Option<Phase> {
    Phase::parse(phase)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{Arc, Mutex};

    #[derive(Clone)]
    struct SharedWriter(Arc<Mutex<Vec<u8>>>);
    impl Write for SharedWriter {
        fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
            self.0.lock().unwrap().extend_from_slice(buf);
            Ok(buf.len())
        }
        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    fn test_report(verdict: Verdict) -> CompletionReport {
        let mut report = CompletionReport::new(
            "run-1",
            "corr-1",
            "verify",
            "fixture",
            "certificate",
            verdict,
            "test",
            "test reason",
        );
        report.finalize_hash();
        report
    }

    #[test]
    fn verdict_mapping_never_calls_rejection_disproof() {
        for verdict in [
            Verdict::Verified,
            Verdict::Unsupported,
            Verdict::Inconclusive,
            Verdict::Interrupted,
            Verdict::ResourceExhausted,
            Verdict::InternalError,
        ] {
            assert!(!verdict.is_mathematical_disproof());
        }
        assert!(Verdict::Disproved.is_mathematical_disproof());
        assert_eq!(Verdict::Verified.exit_code(), 0);
        assert_eq!(Verdict::Disproved.exit_code(), 1);
        assert_eq!(Verdict::Unsupported.exit_code(), 5);
        assert_eq!(Verdict::Inconclusive.exit_code(), 6);
        assert_eq!(Verdict::Interrupted.exit_code(), 7);
        assert_eq!(Verdict::ResourceExhausted.exit_code(), 8);
        assert_eq!(Verdict::InternalError.exit_code(), 70);
    }

    #[test]
    fn refresh_limiter_caps_at_twelve_hz() {
        let mut limiter = RefreshLimiter::new(12.0);
        assert!((limiter.min_interval_ms() - 83.3333).abs() < 0.01);
        let mut allowed = 0;
        for step in 0..1000 {
            if limiter.allow_at(step as f64 * 1.0) {
                allowed += 1;
            }
        }
        // 1000 ms at <=12 Hz allows at most 13 redraws (including t=0).
        assert!(allowed <= 13, "allowed {allowed}");
        assert_eq!(limiter.suppressed as usize, 1000 - allowed as usize);
        // A request at exactly the 84 ms boundary is permitted.
        let mut limiter = RefreshLimiter::new(12.0);
        assert!(limiter.allow_at(0.0));
        assert!(!limiter.allow_at(50.0));
        assert!(limiter.allow_at(84.0));
    }

    #[test]
    fn renderer_error_and_panic_do_not_change_report_or_exit_code() {
        struct FailingRenderer(&'static str);
        impl Renderer for FailingRenderer {
            fn id(&self) -> &'static str {
                "failing"
            }
            fn on_event(&mut self, _event: &ExecutionEvent) -> Result<(), String> {
                if self.0 == "panic" {
                    panic!("intentional renderer panic");
                }
                Err("intentional renderer error".to_string())
            }
            fn on_report(&mut self, _report: &CompletionReport) -> Result<(), String> {
                Err("report write failed".to_string())
            }
            fn on_diagnostic(&mut self, _level: &str, _message: &str) -> Result<(), String> {
                Err("diagnostic write failed".to_string())
            }
        }
        let report = test_report(Verdict::Verified);
        let before = json::encode(&report.to_json());

        let mut safe = SafeRenderer::new(Box::new(FailingRenderer("error")));
        let event = test_event(0);
        safe.on_event(&event);
        assert!(safe.degraded().is_some());
        safe.on_report(&report);
        assert_eq!(before, json::encode(&report.to_json()));

        // Suppress the default panic message for this test only; restore it.
        let previous = std::panic::take_hook();
        std::panic::set_hook(Box::new(|_| {}));
        let mut safe = SafeRenderer::new(Box::new(FailingRenderer("panic")));
        safe.on_event(&event);
        std::panic::set_hook(previous);
        assert!(safe.degraded().unwrap().contains("panic"));
        assert_eq!(report.verdict, Verdict::Verified);
        assert_eq!(report.verdict.exit_code(), 0);
    }

    fn test_event(sequence: u64) -> ExecutionEvent {
        ExecutionEvent {
            schema_version: 1,
            event: "phase.started".to_string(),
            run_id: "run-1".to_string(),
            correlation_id: "corr".to_string(),
            sequence,
            phase: "load_semantics".to_string(),
            obligation_id: None,
            target: Some("fixture".to_string()),
            elapsed_ms: 1.0,
            progress: crate::tools::execution_event::Progress::measured(0, 1, "stage", "test"),
            eta: crate::tools::execution_event::Eta::unavailable("none"),
            resources: crate::tools::execution_event::Resources {
                live_heap_bytes: None,
                rss_bytes: Some(1024),
                peak_rss_bytes: Some(2048),
                vm_size_bytes: Some(4096),
                sample_age_ms: Some(0),
                source: "test".to_string(),
                note: "test".to_string(),
            },
            metrics: BTreeMap::new(),
            error: None,
            detail: None,
        }
    }

    #[test]
    fn human_renderer_is_quiet_on_noninteractive_ci_and_separates_streams() {
        let out = Arc::new(Mutex::new(Vec::new()));
        let err = Arc::new(Mutex::new(Vec::new()));
        let opts = RenderOptions {
            format: OutputFormat::Human,
            verbose: false,
            quiet: false,
            color: false,
            ascii: true,
            reduced_motion: true,
            tty: false,
            ci: true,
            width: 80,
            sparkline: false,
            interactive: false,
            presentation: Presentation::Compact,
            theme: Theme::Default,
            fixed_width: true,
        };
        let mut renderer = HumanRenderer::with_writers(
            opts,
            Box::new(SharedWriter(out.clone())),
            Box::new(SharedWriter(err.clone())),
        );
        let event = test_event(0);
        renderer.on_event(&event).unwrap();
        let report = test_report(Verdict::Verified);
        renderer.on_report(&report).unwrap();
        let stdout = String::from_utf8(out.lock().unwrap().clone()).unwrap();
        let stderr = String::from_utf8(err.lock().unwrap().clone()).unwrap();
        assert!(stdout.contains("verdict: verified"));
        assert!(!stdout.contains("load_semantics"));
        assert!(stderr.contains("load_semantics"));
        assert!(!stderr.contains("\x1b["));
    }

    #[test]
    fn human_renderer_interactive_refresh_is_capped_and_drop_restores_line() {
        let out = Arc::new(Mutex::new(Vec::new()));
        let err = Arc::new(Mutex::new(Vec::new()));
        let opts = RenderOptions {
            format: OutputFormat::Human,
            verbose: false,
            quiet: false,
            color: false,
            ascii: false,
            reduced_motion: false,
            tty: true,
            ci: false,
            width: 100,
            sparkline: true,
            interactive: true,
            presentation: Presentation::Interactive,
            theme: Theme::Default,
            fixed_width: true,
        };
        let mut renderer = HumanRenderer::with_writers(
            opts,
            Box::new(SharedWriter(out.clone())),
            Box::new(SharedWriter(err.clone())),
        );
        for sequence in 0..20 {
            let mut event = test_event(sequence);
            event.resources.rss_bytes = Some(1024 + sequence * 10);
            event.resources.peak_rss_bytes = Some(2048 + sequence * 10);
            renderer.on_event(&event).unwrap();
        }
        let (updates, suppressed) = renderer.refresh_attempts();
        assert!(
            updates <= 2,
            "interactive refreshes must be capped: {updates}"
        );
        assert!(suppressed >= 10, "rapid events must coalesce: {suppressed}");
        drop(renderer);
        let stderr = String::from_utf8(err.lock().unwrap().clone()).unwrap();
        assert!(
            stderr.ends_with('\n'),
            "dropping an active line restores the terminal newline"
        );
    }

    #[test]
    fn replay_reconstructs_state_and_rejects_order_corruption() {
        let mut events = Vec::new();
        let mut first = test_event(0);
        first.event = "run.started".to_string();
        first.elapsed_ms = 0.0;
        events.push(first);
        let mut second = test_event(1);
        second.event = "phase.completed".to_string();
        second.elapsed_ms = 5.0;
        events.push(second);
        let mut third = test_event(2);
        third.event = "verdict".to_string();
        third.elapsed_ms = 9.0;
        let mut telemetry = Telemetry::default();
        telemetry.obligations_discharged = Some(4);
        let mut metrics = BTreeMap::new();
        metrics.insert("telemetry".to_string(), telemetry.to_json());
        third.metrics = metrics;
        events.push(third);
        let replay = replay_events(&events).unwrap();
        let replay_repeat = replay_events(&events).unwrap();
        assert_eq!(json::encode(&replay), json::encode(&replay_repeat));
        assert_eq!(replay.get("event_count").and_then(Json::as_str), None);
        assert_eq!(
            replay
                .get("completed_phases")
                .and_then(Json::as_array)
                .unwrap()
                .len(),
            1
        );
        let mut broken = events.clone();
        broken[2].sequence = 7;
        assert!(replay_events(&broken).is_err());
    }
}

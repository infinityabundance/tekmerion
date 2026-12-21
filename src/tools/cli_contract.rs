//! AI-native CLI contract: outcome taxonomy, token-efficient output controls,
//! deterministic pagination, artifact references and the authoritative
//! completion-report presentation helpers (T11.133.4–.5).
//!
//! **Not on the verdict path.** Nothing here changes a verdict, an exit code or
//! the independent checker result. Presentation controls may reduce or filter
//! what is printed, never what was established.

use std::collections::BTreeMap;
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use crate::tools::execution_event::ExecutionEvent;
use crate::tools::json::{self, Json};
use crate::tools::observability::{
    make_renderer_with_writers, CompletionReport, ErrorClass, OutputFormat, RenderOptions,
    Renderer, StructuredError, Verdict,
};
use crate::tools::sha256;

pub const OUTCOME_TAXONOMY_SCHEMA: &str = "tekmerion.outcome-taxonomy/1";
pub const OUTCOME_TAXONOMY_VERSION: &str = "1.0.0";
pub const OUTCOME_TAXONOMY_SCHEMA_PATH: &str = "schemas/tekmerion.outcome-taxonomy.v1.json";
pub const TRUNCATION_SCHEMA: &str = "tekmerion.truncated-output/1";
pub const SCHEMA_REFERENCE_SCHEMA: &str = "tekmerion.schema-reference/1";

// ---------------------------------------------------------------------------
// Outcome taxonomy
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OutcomeClass {
    Verified,
    Reused,
    Conditional,
    Disproved,
    Inconclusive,
    Unsupported,
    ResourceExhausted,
    Interrupted,
    InvalidEvidence,
    InvalidInput,
    InternalError,
}

impl OutcomeClass {
    pub fn name(self) -> &'static str {
        match self {
            OutcomeClass::Verified => "VERIFIED",
            OutcomeClass::Reused => "REUSED",
            OutcomeClass::Conditional => "CONDITIONAL",
            OutcomeClass::Disproved => "DISPROVED",
            OutcomeClass::Inconclusive => "INCONCLUSIVE",
            OutcomeClass::Unsupported => "UNSUPPORTED",
            OutcomeClass::ResourceExhausted => "RESOURCE_EXHAUSTED",
            OutcomeClass::Interrupted => "INTERRUPTED",
            OutcomeClass::InvalidEvidence => "INVALID_EVIDENCE",
            OutcomeClass::InvalidInput => "INVALID_INPUT",
            OutcomeClass::InternalError => "INTERNAL_ERROR",
        }
    }

    pub fn code(self) -> &'static str {
        match self {
            OutcomeClass::Verified => "verified",
            OutcomeClass::Reused => "reused",
            OutcomeClass::Conditional => "conditional",
            OutcomeClass::Disproved => "disproved",
            OutcomeClass::Inconclusive => "inconclusive",
            OutcomeClass::Unsupported => "unsupported",
            OutcomeClass::ResourceExhausted => "resource-exhausted",
            OutcomeClass::Interrupted => "interrupted",
            OutcomeClass::InvalidEvidence => "invalid-evidence",
            OutcomeClass::InvalidInput => "invalid-input",
            OutcomeClass::InternalError => "internal-error",
        }
    }

    pub fn producible(self) -> bool {
        !matches!(self, OutcomeClass::Conditional)
    }

    pub fn retry_permitted(self) -> bool {
        // A reused verdict is never retryable in place: it must be rerun fresh.
        matches!(
            self,
            OutcomeClass::Inconclusive
                | OutcomeClass::InvalidEvidence
                | OutcomeClass::ResourceExhausted
                | OutcomeClass::Interrupted
                | OutcomeClass::InternalError
        )
    }

    pub fn exit_codes(self) -> &'static [u32] {
        match self {
            OutcomeClass::Verified => &[0],
            OutcomeClass::Reused => &[0],
            OutcomeClass::Conditional => &[],
            OutcomeClass::Disproved => &[1],
            OutcomeClass::InvalidInput => &[2, 3, 4],
            OutcomeClass::Unsupported => &[5],
            OutcomeClass::Inconclusive => &[6],
            OutcomeClass::InvalidEvidence => &[6],
            OutcomeClass::Interrupted => &[7],
            OutcomeClass::ResourceExhausted => &[8],
            OutcomeClass::InternalError => &[70],
        }
    }

    pub fn verdicts(self) -> &'static [&'static str] {
        match self {
            OutcomeClass::Verified => &["verified"],
            OutcomeClass::Reused => &["verified"],
            OutcomeClass::Conditional => &[],
            OutcomeClass::Disproved => &["disproved"],
            OutcomeClass::Inconclusive => &["inconclusive"],
            OutcomeClass::Unsupported => &["unsupported"],
            OutcomeClass::ResourceExhausted => &["resource-exhausted"],
            OutcomeClass::Interrupted => &["interrupted"],
            OutcomeClass::InvalidEvidence => &["inconclusive"],
            OutcomeClass::InvalidInput => &[],
            OutcomeClass::InternalError => &["internal-error"],
        }
    }

    pub fn error_codes(self) -> &'static [&'static str] {
        match self {
            OutcomeClass::Verified
            | OutcomeClass::Reused
            | OutcomeClass::Conditional
            | OutcomeClass::Disproved => &[],
            OutcomeClass::Inconclusive => &["inconclusive"],
            OutcomeClass::Unsupported => &["unsupported", "refused"],
            OutcomeClass::ResourceExhausted => &["resource-exhausted"],
            OutcomeClass::Interrupted => &["interrupted"],
            OutcomeClass::InvalidEvidence => &[],
            OutcomeClass::InvalidInput => &["invalid-input", "not-found", "unknown-operation"],
            OutcomeClass::InternalError => &["internal"],
        }
    }

    pub fn semantics(self) -> &'static str {
        match self {
            OutcomeClass::Verified => {
                "The target was checked by the declared native authority (independent checker or recorded evidence check) and every required obligation was discharged. This does not by itself prove an arbitrary statement; authority is named in per-command output."
            }
            OutcomeClass::Reused => {
                "Evidence was carried forward from a prior independently checked run; no checker executed this run. This class is labelled reused_from and is NOT acceptable for admission, sealed captures, reserve runs or the official census, which always replay through the kernel. retry_permitted is false; exit code 0 matches the carried source verdict without implying a fresh check."
            }
            OutcomeClass::Conditional => {
                "Reserved: a result established only under explicit unverified assumptions or conditions. The current engine does not produce conditional verdicts; it remains reserved and reports producible=false rather than fabricating assumptions."
            }
            OutcomeClass::Disproved => {
                "A validated refutation/refusal record refutes the target transition (claim targets). A rejected certificate is never mapped here."
            }
            OutcomeClass::Inconclusive => {
                "The target could not be established or refused from the available evidence; no mathematical disproof is implied."
            }
            OutcomeClass::Unsupported => {
                "The target or requested operation is outside the supported native surface (for example a missing capability or unported evidence kind); no verdict is issued."
            }
            OutcomeClass::ResourceExhausted => {
                "An explicit timeout, memory limit or CPU limit stopped the run before a result was established; the budget fields record which limit fired."
            }
            OutcomeClass::Interrupted => {
                "The run was interrupted by a signal or paused at a consistent boundary before a result was established."
            }
            OutcomeClass::InvalidEvidence => {
                "The evidence/certificate was rejected, stale, or failed integrity validation. This is an evidence defect, not a mathematical disproof."
            }
            OutcomeClass::InvalidInput => {
                "The request, target or option combination was invalid, unknown or not found; no verification was attempted."
            }
            OutcomeClass::InternalError => {
                "An internal failure prevented an authoritative result; no mathematical conclusion is implied."
            }
        }
    }

    pub fn recovery_actions(self) -> &'static [&'static str] {
        match self {
            OutcomeClass::Verified => &["inspect_evidence", "reuse_certificate"],
            OutcomeClass::Reused => &["rerun_fresh", "inspect_source_run"],
            OutcomeClass::Conditional => &[],
            OutcomeClass::Disproved => &["inspect_refutation"],
            OutcomeClass::Inconclusive => &["add_missing_evidence", "inspect_diagnostics"],
            OutcomeClass::Unsupported => &["check_capabilities"],
            OutcomeClass::ResourceExhausted => {
                &["rerun_with_larger_budget", "inspect_budget_fields"]
            }
            OutcomeClass::Interrupted => &["retry_or_resume"],
            OutcomeClass::InvalidEvidence => &["repair_or_replace_evidence", "rerun"],
            OutcomeClass::InvalidInput => &["fix_input", "inspect_help"],
            OutcomeClass::InternalError => &["retry", "inspect_run"],
        }
    }

    pub fn all() -> &'static [OutcomeClass] {
        &[
            OutcomeClass::Verified,
            OutcomeClass::Reused,
            OutcomeClass::Conditional,
            OutcomeClass::Disproved,
            OutcomeClass::Inconclusive,
            OutcomeClass::Unsupported,
            OutcomeClass::ResourceExhausted,
            OutcomeClass::Interrupted,
            OutcomeClass::InvalidEvidence,
            OutcomeClass::InvalidInput,
            OutcomeClass::InternalError,
        ]
    }
}

pub fn classify_verdict(
    verdict: Verdict,
    failure_kind: Option<&str>,
    reason_code: &str,
) -> OutcomeClass {
    match verdict {
        Verdict::Verified => OutcomeClass::Verified,
        Verdict::Disproved => OutcomeClass::Disproved,
        Verdict::Unsupported => OutcomeClass::Unsupported,
        Verdict::ResourceExhausted => OutcomeClass::ResourceExhausted,
        Verdict::Interrupted => OutcomeClass::Interrupted,
        Verdict::InternalError => OutcomeClass::InternalError,
        Verdict::Inconclusive => {
            let evidence_defect = matches!(
                failure_kind,
                Some("certificate-rejected")
                    | Some("stale-evidence")
                    | Some("bundle-integrity-failure")
            ) || matches!(
                reason_code,
                "certificate-refused" | "stale-evidence" | "bundle-integrity-refused"
            );
            if evidence_defect {
                OutcomeClass::InvalidEvidence
            } else {
                OutcomeClass::Inconclusive
            }
        }
    }
}

pub fn classify_error(class: ErrorClass) -> OutcomeClass {
    match class {
        ErrorClass::InvalidInput | ErrorClass::NotFound | ErrorClass::UnknownOperation => {
            OutcomeClass::InvalidInput
        }
        ErrorClass::Unsupported | ErrorClass::Refused => OutcomeClass::Unsupported,
        ErrorClass::Inconclusive => OutcomeClass::Inconclusive,
        ErrorClass::Interrupted => OutcomeClass::Interrupted,
        ErrorClass::ResourceExhausted => OutcomeClass::ResourceExhausted,
        ErrorClass::Internal => OutcomeClass::InternalError,
    }
}

pub fn outcome_class_json(outcome: OutcomeClass) -> Json {
    let mut map = BTreeMap::new();
    map.insert("name".into(), Json::Str(outcome.name().to_string()));
    map.insert("code".into(), Json::Str(outcome.code().to_string()));
    map.insert("producible".into(), Json::Bool(outcome.producible()));
    map.insert(
        "exit_codes".into(),
        Json::Arr(
            outcome
                .exit_codes()
                .iter()
                .map(|code| Json::Num(*code as f64))
                .collect(),
        ),
    );
    map.insert(
        "verdicts".into(),
        Json::Arr(
            outcome
                .verdicts()
                .iter()
                .map(|v| Json::Str((*v).to_string()))
                .collect(),
        ),
    );
    map.insert(
        "error_codes".into(),
        Json::Arr(
            outcome
                .error_codes()
                .iter()
                .map(|v| Json::Str((*v).to_string()))
                .collect(),
        ),
    );
    map.insert(
        "retry_permitted".into(),
        Json::Bool(outcome.retry_permitted()),
    );
    map.insert(
        "semantics".into(),
        Json::Str(outcome.semantics().to_string()),
    );
    map.insert(
        "recovery_actions".into(),
        Json::Arr(
            outcome
                .recovery_actions()
                .iter()
                .map(|v| Json::Str((*v).to_string()))
                .collect(),
        ),
    );
    Json::Obj(map)
}

pub fn taxonomy_json() -> Json {
    let mut map = BTreeMap::new();
    map.insert(
        "schema".into(),
        Json::Str(OUTCOME_TAXONOMY_SCHEMA.to_string()),
    );
    map.insert(
        "version".into(),
        Json::Str(OUTCOME_TAXONOMY_VERSION.to_string()),
    );
    map.insert(
        "note".into(),
        Json::Str(
            "Canonical outcome classifications. Exit codes are unchanged; outcome_class refines a verdict/error without altering exit code. REUSED marks evidence carried forward from a prior independently checked run without executing the checker; it is never acceptable at admission, sealed-capture, reserve or official-census boundaries. CONDITIONAL is reserved (producible=false) and never fabricated."
                .to_string(),
        ),
    );
    map.insert(
        "classes".into(),
        Json::Arr(
            OutcomeClass::all()
                .iter()
                .map(|c| outcome_class_json(*c))
                .collect(),
        ),
    );
    Json::Obj(map)
}

pub fn outcome_explanation_json(outcome: OutcomeClass) -> Json {
    let mut map = BTreeMap::new();
    map.insert(
        "outcome_class".into(),
        Json::Str(outcome.name().to_string()),
    );
    map.insert("code".into(), Json::Str(outcome.code().to_string()));
    map.insert(
        "semantics".into(),
        Json::Str(outcome.semantics().to_string()),
    );
    map.insert("producible".into(), Json::Bool(outcome.producible()));
    map.insert(
        "retry_permitted".into(),
        Json::Bool(outcome.retry_permitted()),
    );
    map.insert(
        "recovery_actions".into(),
        Json::Arr(
            outcome
                .recovery_actions()
                .iter()
                .map(|v| Json::Str((*v).to_string()))
                .collect(),
        ),
    );
    map.insert(
        "authority_note".into(),
        Json::Str(
            "An exit code alone never implies mathematical correctness; authority and evidence are named in the response."
                .to_string(),
        ),
    );
    if !outcome.producible() {
        map.insert(
            "reserved_note".into(),
            Json::Str(
                "This class is documented and reserved; the current engine does not produce it."
                    .to_string(),
            ),
        );
    }
    Json::Obj(map)
}

pub fn next_actions_for(outcome: OutcomeClass, run_id: Option<&str>) -> Vec<Json> {
    next_actions_for_with_command(outcome, run_id, None)
}

/// Same as [`next_actions_for`], but a context-derived recovery command may be
/// supplied for outcomes that offer one (resource exhaustion, interrupted).
/// When no command is available the command field is null with a reason; no
/// placeholder or unsupported command is fabricated.
pub fn next_actions_for_with_command(
    outcome: OutcomeClass,
    run_id: Option<&str>,
    context_command: Option<String>,
) -> Vec<Json> {
    next_actions_for_with_context(outcome, run_id, context_command, None)
}

/// Same as [`next_actions_for_with_command`], with an optional separate
/// context-derived inspect command (for reports where the primary recovery
/// command is a rerun/resume while the journal is still inspectable). Both
/// commands are validated before exposure; invalid commands become null.
pub fn next_actions_for_with_context(
    outcome: OutcomeClass,
    run_id: Option<&str>,
    context_command: Option<String>,
    inspect_command: Option<String>,
) -> Vec<Json> {
    let mut actions = Vec::new();
    let mut push = |action: &str, command: Option<String>, reason: &str| {
        let mut map = BTreeMap::new();
        map.insert("action".into(), Json::Str(action.to_string()));
        map.insert(
            "command".into(),
            command.map(Json::Str).unwrap_or(Json::Null),
        );
        map.insert("reason".into(), Json::Str(reason.to_string()));
        actions.push(Json::Obj(map));
    };
    let valid_command = |command: String| {
        crate::tools::diagnostics::validate_recovery_command(&command)
            .ok()
            .map(|()| command)
    };
    let fallback_inspect_cmd = run_id
        .filter(|id| crate::tools::diagnostics::is_safe_arg(id))
        .map(|id| format!("tekmerion runs inspect {id}"))
        .and_then(|command| valid_command(command));
    let inspect_cmd = inspect_command
        .and_then(|command| valid_command(command))
        .or(fallback_inspect_cmd);
    let context_command = context_command.and_then(|command| valid_command(command));
    match outcome {
        OutcomeClass::Verified => {
            push(
                "inspect_evidence",
                context_command.or(inspect_cmd),
                "review the recorded journal and evidence references",
            );
            push(
                "reuse_certificate",
                None,
                "a verified certificate may be reused by stable reference",
            );
        }
        OutcomeClass::Reused => {
            push(
                "rerun_fresh",
                context_command,
                "reused evidence is not acceptable at admission/sealed/reserve/census boundaries; rerun the target so the independent checker executes",
            );
            push(
                "inspect_source_run",
                inspect_cmd,
                "inspect the recorded reuse decision and the source run id in reused_from",
            );
        }
        OutcomeClass::Conditional => {}
        OutcomeClass::Disproved => push(
            "inspect_refutation",
            None,
            "inspect the validated refusal record that refutes the claim (tekmerion explain <obstruction-id>)",
        ),
        OutcomeClass::Inconclusive => {
            push(
                "add_missing_evidence",
                None,
                "supply the evidence or capability required to establish the target",
            );
            push(
                "inspect_diagnostics",
                context_command.or(Some(
                    "tekmerion diagnostics --search resource_exhaustion".to_string(),
                )),
                "search committed failure and coverage diagnostics",
            );
        }
        OutcomeClass::Unsupported => push(
            "check_capabilities",
            context_command.or(Some("tekmerion capabilities --format json".to_string())),
            "confirm which native verification kinds and capabilities are available",
        ),
        OutcomeClass::ResourceExhausted => {
            push(
                "rerun_with_larger_budget",
                context_command,
                "rerun with a larger explicit budget after inspecting the budget fields; when a context-derived command is unavailable no command is fabricated",
            );
            push(
                "inspect_run",
                inspect_cmd,
                "inspect the persisted run journal and budget fields",
            );
        }
        OutcomeClass::Interrupted => push(
            "retry_or_resume",
            context_command.or(run_id
                .filter(|id| crate::tools::diagnostics::is_safe_arg(id))
                .map(|id| format!("tekmerion runs resume {id}"))
                .and_then(&valid_command)),
            "resume the recorded run or retry the verification",
        ),
        OutcomeClass::InvalidEvidence => {
            push(
                "repair_or_replace_evidence",
                None,
                "the certificate or evidence failed integrity validation; fix the evidence bytes",
            );
            push(
                "rerun",
                None,
                "re-check the same target after repairing the evidence",
            );
        }
        OutcomeClass::InvalidInput => push(
            "fix_input",
            context_command.or(Some("tekmerion help verify".to_string())),
            "correct the target or option combination; no verification was attempted",
        ),
        OutcomeClass::InternalError => {
            push(
                "inspect_run",
                inspect_cmd,
                "inspect the recorded journal and process log for the internal failure",
            );
            push(
                "retry",
                None,
                "retry only after investigating the internal failure",
            );
        }
    }
    actions
}

// ---------------------------------------------------------------------------
// Output controls
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, Default)]
pub struct OutputControl {
    pub schema_only: bool,
    pub non_interactive: bool,
    pub offline: bool,
    pub reproducible: bool,
    pub summary: bool,
    pub fields: Option<Vec<String>>,
    pub detail_full: bool,
    pub max_output_bytes: Option<usize>,
    pub limit: Option<usize>,
    pub cursor: Option<String>,
    pub since: Option<String>,
    pub artifact_ref: bool,
    pub output: Option<String>,
    pub explain: bool,
    pub jobs: Option<u64>,
    pub max_attempts: Option<u64>,
    /// Internal: pre-execution plans are read-only unless --artifact-ref is
    /// given, so truncation markers must not materialise artifacts in the state
    /// directory.
    pub suppress_artifact_writes: bool,
}

impl OutputControl {
    pub fn needs_contract_renderer(&self) -> bool {
        self.summary
            || self.fields.is_some()
            || self.max_output_bytes.is_some()
            || self.output.is_some()
            || self.since.is_some()
    }

    pub fn has_selection_flags(&self) -> bool {
        self.summary
            || self.fields.is_some()
            || self.artifact_ref
            || self.explain
            || self.limit.is_some()
            || self.cursor.is_some()
            || self.since.is_some()
    }
}

const SUMMARY_COMMANDS: &[&str] = &[
    "verify",
    "check",
    "runs",
    "search",
    "coverage",
    "explain",
    "diagnostics",
    "inspect",
    "status",
    "diff",
    "impact",
    "evidence",
];
const PAGINATION_COMMANDS: &[&str] = &["runs", "search", "coverage", "explain", "diagnostics"];
const SINCE_COMMANDS: &[&str] = &["verify", "check", "runs", "inspect"];
const EXPLAIN_COMMANDS: &[&str] = &["verify", "check"];
const UNROUTED_COMMANDS: &[&str] = &["help", "completion", "completions", "__complete"];

fn unsupported_for_command(
    command: &str,
    flag: &str,
    reason: &str,
    recovery: &str,
) -> StructuredError {
    let detail = Json::object([
        (
            "reason_code",
            Json::Str("unsupported-flag-for-command".to_string()),
        ),
        ("flag", Json::Str(flag.to_string())),
        ("command", Json::Str(command.to_string())),
        ("reason", Json::Str(reason.to_string())),
    ]);
    StructuredError::new(
        ErrorClass::Unsupported,
        format!("option {flag} is not supported for `{command}`: {reason}"),
    )
    .with_recovery(recovery)
    .with_detail(detail)
}

pub fn validate_contract_command(
    command: &str,
    control: &OutputControl,
    format: OutputFormat,
) -> Result<(), StructuredError> {
    if let Some(jobs) = control.jobs {
        if jobs != 1 {
            let detail = Json::object([
                ("reason_code", Json::Str("unsupported-jobs".to_string())),
                ("requested_jobs", Json::Num(jobs as f64)),
                ("supported_jobs", Json::Num(1.0)),
            ]);
            return Err(StructuredError::new(
                ErrorClass::Unsupported,
                format!("--jobs {jobs} is not supported: the verification engine executes one sequential worker"),
            )
            .with_recovery("pass --jobs 1 (sequential execution is the only supported mode)")
            .with_detail(detail));
        }
    }
    if let Some(attempts) = control.max_attempts {
        if attempts != 1 {
            let detail = Json::object([
                (
                    "reason_code",
                    Json::Str("unsupported-max-attempts".to_string()),
                ),
                ("requested_max_attempts", Json::Num(attempts as f64)),
                ("supported_max_attempts", Json::Num(1.0)),
            ]);
            return Err(StructuredError::new(
                ErrorClass::Unsupported,
                format!("--max-attempts {attempts} is not supported: `{command}` performs a single authoritative attempt with no hidden retry loop"),
            )
            .with_recovery("pass --max-attempts 1 and retry explicitly after inspecting the result")
            .with_detail(detail));
        }
    }
    if control.fields.is_some() && format == OutputFormat::Human {
        return Err(StructuredError::new(
            ErrorClass::InvalidInput,
            "--fields applies to JSON/NDJSON responses and cannot be combined with human output",
        )
        .with_recovery("add --format json (or --json/--ndjson) or remove --fields")
        .with_detail(Json::object([(
            "reason_code",
            Json::Str("fields-requires-structured-output".to_string()),
        )])));
    }
    if control.explain && !EXPLAIN_COMMANDS.contains(&command) {
        return Err(unsupported_for_command(
            command,
            "--explain",
            "machine-readable explanation is defined for verify/check completion reports; error responses always carry outcome_class, recovery and next_actions",
            "use --explain with `verify` or `check`",
        ));
    }
    if (control.summary || control.fields.is_some() || control.artifact_ref)
        && !SUMMARY_COMMANDS.contains(&command)
    {
        let flag = if control.fields.is_some() {
            "--fields"
        } else if control.summary {
            "--summary"
        } else {
            "--artifact-ref"
        };
        return Err(unsupported_for_command(
            command,
            flag,
            "this command's output is not a list/report with selectable fields",
            "run `tekmerion capabilities --format json` for the per-command support matrix",
        ));
    }
    if (control.limit.is_some() || control.cursor.is_some())
        && !PAGINATION_COMMANDS.contains(&command)
    {
        let flag = if control.limit.is_some() {
            "--limit"
        } else {
            "--cursor"
        };
        return Err(unsupported_for_command(
            command,
            flag,
            "pagination is defined for collection commands: runs list, search, coverage, explain search, diagnostics",
            "remove --limit/--cursor or use a collection command",
        ));
    }
    if control.since.is_some() && !SINCE_COMMANDS.contains(&command) {
        return Err(unsupported_for_command(
            command,
            "--since",
            "event/time filtering is defined for verify NDJSON events, runs list/inspect/replay and inspect run events",
            "remove --since or use verify/runs/inspect",
        ));
    }
    if UNROUTED_COMMANDS.contains(&command)
        && (control.output.is_some()
            || control.max_output_bytes.is_some()
            || control.detail_full
            || control.has_selection_flags())
    {
        let flag = if control.output.is_some() {
            "--output"
        } else if control.max_output_bytes.is_some() {
            "--max-output-bytes"
        } else if control.detail_full {
            "--detail"
        } else {
            "output-selection options"
        };
        return Err(unsupported_for_command(
            command,
            flag,
            "this command writes its own stream and does not use the structured response envelope",
            "remove the output-control option or use a structured command such as verify/search/status",
        ));
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// --since filters
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SinceFilter {
    Sequence(u64),
    ElapsedMs(u64),
    UnixMs(u64),
}

fn parse_nonneg_u64(text: &str) -> Option<u64> {
    if text.is_empty() || !text.chars().all(|ch| ch.is_ascii_digit()) {
        return None;
    }
    text.parse::<u64>().ok()
}

pub fn parse_since_for(command: &str, value: &str) -> Result<SinceFilter, StructuredError> {
    let text = value.trim().to_ascii_lowercase();
    if text.is_empty() {
        return Err(StructuredError::new(
            ErrorClass::InvalidInput,
            "--since requires a sequence number or time value",
        ));
    }
    if command == "runs" {
        if let Some(prefix) = text.strip_suffix("ms") {
            if let Some(ms) = parse_nonneg_u64(prefix) {
                return Ok(SinceFilter::UnixMs(ms));
            }
        }
        if let Some(ms) = parse_nonneg_u64(&text) {
            return Ok(SinceFilter::UnixMs(ms));
        }
        return Err(StructuredError::new(
            ErrorClass::InvalidInput,
            format!("invalid --since {value:?} for `runs`: expected Unix milliseconds (non-negative integer)"),
        )
        .with_recovery("pass --since <unix-ms> (for example --since 0 to include all runs)"));
    }
    if let Some(prefix) = text.strip_suffix("ms") {
        if let Some(ms) = parse_nonneg_u64(prefix) {
            return Ok(SinceFilter::ElapsedMs(ms));
        }
    }
    if let Some(prefix) = text.strip_suffix('s') {
        if let Some(seconds) = parse_nonneg_u64(prefix) {
            return Ok(SinceFilter::ElapsedMs(seconds.saturating_mul(1000)));
        }
    }
    if let Some(sequence) = parse_nonneg_u64(&text) {
        return Ok(SinceFilter::Sequence(sequence));
    }
    Err(StructuredError::new(
        ErrorClass::InvalidInput,
        format!("invalid --since {value:?}: expected a non-negative event sequence number or <n>ms/<n>s elapsed time"),
    )
    .with_recovery("pass --since <sequence> (e.g. --since 3) or --since 50ms"))
}

pub fn validate_since_value(command: &str, value: Option<&str>) -> Result<(), StructuredError> {
    match value {
        Some(text) => {
            parse_since_for(command, text)?;
            Ok(())
        }
        None => Ok(()),
    }
}

pub fn event_passes_since(event: &ExecutionEvent, since: SinceFilter) -> bool {
    match since {
        SinceFilter::Sequence(min) => event.sequence >= min,
        SinceFilter::ElapsedMs(min) => event.elapsed_ms >= min as f64,
        SinceFilter::UnixMs(min) => (event.elapsed_ms as u64) >= min,
    }
}

pub fn filter_events_doc(doc: &Json, since: SinceFilter) -> Json {
    let mut map = match doc.clone() {
        Json::Obj(map) => map,
        other => return other,
    };
    if let Some(Json::Arr(events)) = map.get("events").cloned() {
        let kept: Vec<Json> = events
            .into_iter()
            .filter(|event| {
                let sequence = event.get("sequence").and_then(Json::as_u64);
                let elapsed = event.get("elapsed_ms").and_then(Json::as_f64);
                match since {
                    SinceFilter::Sequence(min) => sequence.is_some_and(|seq| seq >= min),
                    SinceFilter::ElapsedMs(min) => elapsed.is_some_and(|value| value >= min as f64),
                    SinceFilter::UnixMs(min) => elapsed.is_some_and(|value| value >= min as f64),
                }
            })
            .collect();
        map.insert("events".into(), Json::Arr(kept));
    }
    Json::Obj(map)
}

pub fn filter_runs_doc(doc: &Json, since: SinceFilter) -> Json {
    let mut map = match doc.clone() {
        Json::Obj(map) => map,
        other => return other,
    };
    let threshold = match since {
        SinceFilter::UnixMs(ms) => ms,
        SinceFilter::Sequence(seq) => seq,
        SinceFilter::ElapsedMs(ms) => ms,
    };
    if let Some(Json::Arr(runs)) = map.get("runs").cloned() {
        let kept: Vec<Json> = runs
            .into_iter()
            .filter(|run| {
                run.get("started_unix_ms")
                    .and_then(Json::as_u64)
                    .is_some_and(|started| started >= threshold)
            })
            .collect();
        map.insert("runs".into(), Json::Arr(kept));
    }
    Json::Obj(map)
}

// ---------------------------------------------------------------------------
// Deterministic pagination
// ---------------------------------------------------------------------------

pub fn encode_cursor(offset: usize, context: &str) -> String {
    let hash = sha256::hex(context.as_bytes());
    format!("v1:{offset}:{}", &hash[..16])
}

pub fn decode_cursor(token: &str, context: &str) -> Result<usize, StructuredError> {
    let invalid = |reason: String| {
        StructuredError::new(ErrorClass::InvalidInput, reason)
            .with_recovery("use the next_cursor value returned by a previous page with the same query and filters")
            .with_detail(Json::object([(
                "reason_code",
                Json::Str("invalid-cursor".to_string()),
            )]))
    };
    let mut parts = token.split(':');
    let version = parts.next().unwrap_or("");
    let offset_text = parts.next().unwrap_or("");
    let hash = parts.next().unwrap_or("");
    if version != "v1" || parts.next().is_some() {
        return Err(invalid(format!("invalid --cursor {token:?}")));
    }
    let expected = sha256::hex(context.as_bytes());
    if hash != &expected[..16] {
        return Err(invalid(
            "cursor does not match this command/query/filter context".to_string(),
        ));
    }
    offset_text
        .parse::<usize>()
        .map_err(|_| invalid(format!("invalid cursor offset in {token:?}")))
}

pub fn pagination_context(command: &str, parts: &[&str]) -> String {
    let mut context = String::from(command);
    for part in parts {
        context.push('|');
        context.push_str(part);
    }
    context
}

pub fn paginate_doc(
    doc: &Json,
    array_key: &str,
    default_limit: Option<usize>,
    context: &str,
    control: &OutputControl,
) -> Result<Json, StructuredError> {
    if control.limit.is_none() && control.cursor.is_none() && default_limit.is_none() {
        return Ok(doc.clone());
    }
    let limit = control.limit.or(default_limit).unwrap_or(50).max(1);
    let offset = match &control.cursor {
        Some(token) => decode_cursor(token, context)?,
        None => 0,
    };
    let mut map = match doc.clone() {
        Json::Obj(map) => map,
        _ => return Ok(doc.clone()),
    };
    let items = match map.get(array_key).and_then(Json::as_array) {
        Some(items) => items.to_vec(),
        None => Vec::new(),
    };
    let total = items.len();
    if offset > total {
        return Err(StructuredError::new(
            ErrorClass::InvalidInput,
            format!("cursor offset {offset} exceeds result count {total}"),
        )
        .with_recovery("omit --cursor or use the next_cursor from the previous page")
        .with_detail(Json::object([(
            "reason_code",
            Json::Str("cursor-out-of-range".to_string()),
        )])));
    }
    let end = (offset + limit).min(total);
    let page: Vec<Json> = items[offset..end].to_vec();
    let returned = page.len();
    let next_cursor = if end < total {
        Some(encode_cursor(end, context))
    } else {
        None
    };
    map.insert(array_key.into(), Json::Arr(page));
    if map.get("schema").and_then(Json::as_str) == Some("tekmerion.search/1") {
        map.insert("limit".into(), Json::Num(limit as f64));
        if let Some(Json::Obj(counts)) = map.get_mut("counts") {
            counts.insert("returned".into(), Json::Num(returned as f64));
        }
    } else if map.get("schema").and_then(Json::as_str) == Some("tekmerion.diagnostics-search/1") {
        map.insert("limit".into(), Json::Num(limit as f64));
    }
    let mut pagination = BTreeMap::new();
    pagination.insert("limit".into(), Json::Num(limit as f64));
    pagination.insert("offset".into(), Json::Num(offset as f64));
    pagination.insert("returned".into(), Json::Num(returned as f64));
    pagination.insert("total".into(), Json::Num(total as f64));
    pagination.insert("has_more".into(), Json::Bool(end < total));
    pagination.insert(
        "cursor".into(),
        control.cursor.clone().map(Json::Str).unwrap_or(Json::Null),
    );
    pagination.insert(
        "next_cursor".into(),
        next_cursor.map(Json::Str).unwrap_or(Json::Null),
    );
    map.insert("pagination".into(), Json::Obj(pagination));
    Ok(Json::Obj(map))
}

// ---------------------------------------------------------------------------
// Summary / field selection / explanation / artifact references
// ---------------------------------------------------------------------------

fn pick_keys(doc: &Json, keys: &[&str]) -> Json {
    let mut map = BTreeMap::new();
    for key in keys {
        if let Some(value) = doc.get(key) {
            map.insert((*key).to_string(), value.clone());
        }
    }
    Json::Obj(map)
}

fn slim_array(items: &[Json], cap: usize) -> Json {
    let mut map = BTreeMap::new();
    map.insert("count".into(), Json::Num(items.len() as f64));
    map.insert(
        "omitted".into(),
        Json::Num(items.len().saturating_sub(cap) as f64),
    );
    map.insert(
        "items".into(),
        Json::Arr(items.iter().take(cap).cloned().collect()),
    );
    Json::Obj(map)
}

/// Reduce `items` arrays inside an evidence-impact section object to a cap,
/// preserving the object/array shape and updating `omitted` so summary output
/// stays schema-compatible and bounded. Nested section objects (for example
/// `dependents.*`) are reduced the same way; item payloads are not recursed.
fn slim_section_items(value: &Json, item_cap: usize) -> Json {
    let Json::Obj(map) = value else {
        return value.clone();
    };
    let mut out = map.clone();
    if let Some(Json::Arr(items)) = map.get("items") {
        let removed = items.len().saturating_sub(item_cap);
        out.insert(
            "items".into(),
            Json::Arr(items.iter().take(item_cap).cloned().collect()),
        );
        if removed > 0 {
            let prior = map.get("omitted").and_then(Json::as_u64).unwrap_or(0);
            out.insert("omitted".into(), Json::Num((prior + removed as u64) as f64));
        }
    }
    for (key, child) in map {
        if key == "items" {
            continue;
        }
        if matches!(child, Json::Obj(_)) {
            out.insert(key.clone(), slim_section_items(child, item_cap));
        }
    }
    Json::Obj(out)
}

fn summarize_generic(doc: &Json, array_cap: usize) -> Json {
    let mut map = BTreeMap::new();
    if let Some(Json::Obj(members)) = Some(doc) {
        for (key, value) in members {
            let summarized = match value {
                Json::Arr(items) => slim_array(items, array_cap),
                Json::Str(text) if text.chars().count() > 240 => {
                    let truncated: String = text.chars().take(237).collect();
                    Json::Str(format!("{truncated}..."))
                }
                other => other.clone(),
            };
            map.insert(key.clone(), summarized);
        }
    }
    Json::Obj(map)
}

pub fn summarize_doc(command: &str, doc: &Json) -> Json {
    if command == "verify" || command == "check" {
        if doc.get("schema").and_then(Json::as_str) == Some("tekmerion.completion-report/1") {
            let mut summary = pick_keys(
                doc,
                &[
                    "schema",
                    "schema_version",
                    "run_id",
                    "correlation_id",
                    "operation",
                    "target",
                    "target_kind",
                    "verdict",
                    "outcome_class",
                    "reused_from",
                    "outcome_taxonomy",
                    "diagnostic_code",
                    "exit_code",
                    "verdict_reason",
                    "mathematical_disproof",
                    "failure_kind",
                    "guarantees",
                    "evidence",
                    "execution",
                    "execution_reuse",
                    "mathematical_progress",
                    "next_actions",
                    "explanation",
                    "receipt_hash",
                ],
            );
            return summary;
        }
        return summarize_generic(doc, 3);
    }
    match doc.get("schema").and_then(Json::as_str).unwrap_or("") {
        "tekmerion.search/1" => {
            let mut summary = pick_keys(
                doc,
                &[
                    "schema",
                    "query",
                    "limit",
                    "counts",
                    "pagination",
                    "artifact_refs",
                ],
            );
            let matches = doc
                .get("matches")
                .and_then(Json::as_array)
                .map(|items| {
                    items
                        .iter()
                        .map(|item| pick_keys(item, &["kind", "id", "classification"]))
                        .collect::<Vec<_>>()
                })
                .unwrap_or_default();
            if let Some(map) = summary.as_obj_mut() {
                map.insert("matches".into(), Json::Arr(matches));
            }
            summary
        }
        "tekmerion.coverage-dashboard/1" => pick_keys(
            doc,
            &[
                "schema",
                "baseline",
                "filters",
                "total",
                "matched",
                "progress",
                "summary",
                "by_status",
                "top_ops",
                "top_families",
                "group_by",
                "grouping",
                "groups",
                "opportunities",
                "pagination",
                "artifact_refs",
            ],
        ),
        "tekmerion.evidence-diff/1" => pick_keys(
            doc,
            &[
                "schema",
                "against",
                "resolved_ref",
                "mode",
                "read_only",
                "no_changes",
                "changed_paths",
                "unaffected",
                "invalidated_certificates",
                "invalidated_evidence",
                "new_obligations",
                "recheck_required",
                "estimated_reverification",
                "certificate_size_regressions",
                "memory_regressions",
                "proof_construction_changes",
                "dependency_changes",
                "new_assumptions",
            ],
        ),
        "tekmerion.evidence-impact/1" => {
            let mut summary = pick_keys(
                doc,
                &[
                    "schema",
                    "artifact",
                    "read_only",
                    "label_legend",
                    "optimality_claimed",
                    "authority",
                    "established_dependencies",
                    "predicted_consequences",
                    "dependents",
                    "invalid_if_changed",
                    "obstructions",
                    "additional_relationships",
                    "reusable_evidence",
                    "recheck_required",
                    "assumptions",
                    "unavailable",
                ],
            );
            if let Some(map) = summary.as_obj_mut() {
                for key in [
                    "established_dependencies",
                    "predicted_consequences",
                    "dependents",
                    "invalid_if_changed",
                    "obstructions",
                    "additional_relationships",
                    "reusable_evidence",
                    "recheck_required",
                    "assumptions",
                ] {
                    if let Some(value) = map.get(key).cloned() {
                        map.insert(key.to_string(), slim_section_items(&value, 3));
                    }
                }
            }
            summary
        }
        "tekmerion.evidence-portable/1" => {
            let mut summary = pick_keys(
                doc,
                &[
                    "schema",
                    "kind",
                    "target",
                    "path",
                    "bytes",
                    "sha256",
                    "schema_version",
                    "integrity",
                    "requirements",
                    "assumptions",
                    "provenance",
                    "dependencies",
                    "recheck",
                    "verdict_issued",
                    "optimality_claimed",
                    "authority",
                ],
            );
            if let Some(map) = summary.as_obj_mut() {
                map.insert(
                    "payload".into(),
                    Json::object([
                        (
                            "included",
                            Json::Bool(
                                doc.get("payload")
                                    .and_then(|p| p.get("included"))
                                    .and_then(Json::as_bool)
                                    .unwrap_or(false),
                            ),
                        ),
                        ("encoding", Json::Null),
                        ("data", Json::Null),
                        (
                            "sha256",
                            doc.get("payload")
                                .and_then(|p| p.get("sha256"))
                                .cloned()
                                .unwrap_or(Json::Null),
                        ),
                        (
                            "bytes",
                            doc.get("payload")
                                .and_then(|p| p.get("bytes"))
                                .cloned()
                                .unwrap_or_else(|| {
                                    doc.get("bytes").cloned().unwrap_or(Json::Num(0.0))
                                }),
                        ),
                        (
                            "stable_reference",
                            doc.get("payload")
                                .and_then(|p| p.get("stable_reference"))
                                .cloned()
                                .unwrap_or(Json::Null),
                        ),
                        (
                            "note",
                            Json::Str(
                                "inline payload omitted by --summary; stable reference retained"
                                    .to_string(),
                            ),
                        ),
                    ]),
                );
            }
            summary
        }
        "tekmerion.runs-list/1" => {
            let mut summary = pick_keys(doc, &["schema", "state_dir", "pagination"]);
            let runs = doc
                .get("runs")
                .and_then(Json::as_array)
                .map(|items| {
                    items
                        .iter()
                        .map(|run| {
                            pick_keys(
                                run,
                                &[
                                    "run_id",
                                    "status",
                                    "verdict",
                                    "exit_code",
                                    "target",
                                    "target_kind",
                                    "started_unix_ms",
                                    "updated_unix_ms",
                                    "event_count",
                                    "last_event",
                                ],
                            )
                        })
                        .collect::<Vec<_>>()
                })
                .unwrap_or_default();
            if let Some(map) = summary.as_obj_mut() {
                map.insert("runs".into(), Json::Arr(runs));
            }
            summary
        }
        "tekmerion.run-inspect/1" => {
            let mut summary = pick_keys(
                doc,
                &[
                    "schema",
                    "meta",
                    "journal_path",
                    "journal_sha256",
                    "event_count",
                    "replay_matches_result",
                    "reused_from",
                    "artifact_refs",
                ],
            );
            if let Some(result) = doc.get("result") {
                let slim_result = pick_keys(
                    result,
                    &[
                        "schema",
                        "verdict",
                        "outcome_class",
                        "reused_from",
                        "exit_code",
                        "verdict_reason",
                        "receipt_hash",
                    ],
                );
                if let Some(map) = summary.as_obj_mut() {
                    map.insert("result".into(), slim_result);
                }
            }
            summary
        }
        "tekmerion.run-compare/1" => {
            pick_keys(doc, &["schema", "a", "b", "differences", "same_verdict"])
        }
        "tekmerion.run-status/1" => pick_keys(
            doc,
            &[
                "schema",
                "run_id",
                "status",
                "phase",
                "last_event",
                "event_count",
                "verdict",
                "exit_code",
                "outcome_class",
                "reused_from",
                "result_present",
                "unavailable",
                "pagination",
                "artifact_refs",
            ],
        ),
        "tekmerion.run-wait/1" => pick_keys(
            doc,
            &[
                "schema",
                "run_id",
                "outcome",
                "terminal",
                "timed_out",
                "interrupted",
                "timeout_ms",
                "waited_ms",
                "status",
                "verdict",
                "exit_code",
                "pagination",
                "artifact_refs",
            ],
        ),
        "tekmerion.run-events/1" => {
            let mut summary = pick_keys(
                doc,
                &[
                    "schema",
                    "run_id",
                    "status",
                    "verdict",
                    "event_count",
                    "returned_count",
                    "next_sequence",
                    "last_event_id",
                    "journal_status",
                    "journal_sha256",
                    "since",
                    "pagination",
                    "artifact_refs",
                ],
            );
            if let Some(Json::Arr(events)) = doc.get("events") {
                if let Some(map) = summary.as_obj_mut() {
                    map.insert("events".into(), slim_array(events, 5));
                }
            }
            summary
        }
        "tekmerion.run-explain/1" => pick_keys(
            doc,
            &[
                "schema",
                "run_id",
                "status",
                "verdict",
                "verdict_reason_code",
                "outcome_class",
                "reused_from",
                "diagnostic_code",
                "phase_timeline",
                "resources",
                "verdict_and_guarantees",
                "next_actions",
                "unavailable",
                "critical_path",
                "pagination",
                "artifact_refs",
            ],
        ),
        "tekmerion.critical-path/1" => pick_keys(
            doc,
            &[
                "schema",
                "available",
                "reason",
                "run_id",
                "target",
                "blocking_dependency",
                "blocking_note",
                "node_count",
                "truncated",
                "sources",
                "artifact_refs",
            ],
        ),
        "tekmerion.diagnostics-search/1" => {
            let mut summary = pick_keys(
                doc,
                &["schema", "query", "limit", "pagination", "artifact_refs"],
            );
            let matches = doc
                .get("matches")
                .and_then(Json::as_array)
                .map(|items| {
                    items
                        .iter()
                        .map(|item| {
                            pick_keys(item, &["source", "id", "record_class", "kind", "status"])
                        })
                        .collect::<Vec<_>>()
                })
                .unwrap_or_default();
            if let Some(map) = summary.as_obj_mut() {
                map.insert("matches".into(), Json::Arr(matches));
            }
            summary
        }
        "tekmerion.status/1" => {
            let mut summary = pick_keys(
                doc,
                &[
                    "schema",
                    "tool_version",
                    "environment",
                    "state",
                    "verification",
                    "coverage",
                    "artifact_refs",
                ],
            );
            if let Some(Json::Obj(environment)) = doc.get("environment") {
                let mut slim_env = BTreeMap::new();
                for key in ["os", "arch", "python_invoked", "network"] {
                    if let Some(value) = environment.get(key) {
                        slim_env.insert(key.to_string(), value.clone());
                    }
                }
                if let Some(doctor) = environment.get("doctor") {
                    slim_env.insert(
                        "doctor".into(),
                        pick_keys(doctor, &["schema", "summary", "exit_code"]),
                    );
                }
                if let Some(map) = summary.as_obj_mut() {
                    map.insert("environment".into(), Json::Obj(slim_env));
                }
            }
            summary
        }
        "tekmerion.obstruction-explanation/1" => {
            let mut summary = pick_keys(
                doc,
                &[
                    "schema",
                    "id",
                    "record_class",
                    "subject_id",
                    "source_path",
                    "diagnostic_code",
                    "classification",
                    "location",
                    "known_constraints",
                    "missing_relationship",
                    "affected_obligations",
                    "affected_tasks",
                    "counterexample_established",
                    "counterexample_reason",
                    "existing_evidence_preserved",
                    "evidence_preserved_reason",
                    "confidence",
                    "confidence_source",
                    "provenance",
                    "dependencies",
                    "diagnostic",
                ],
            );
            if let Some(Json::Arr(items)) = doc.get("recovery_strategies") {
                if let Some(map) = summary.as_obj_mut() {
                    map.insert("recovery_strategies".into(), slim_array(items, 3));
                }
            }
            summary
        }
        _ => summarize_generic(doc, 3),
    }
}

const COMPLETION_REPORT_FIELDS: &[&str] = &[
    "schema",
    "report_version",
    "run_id",
    "correlation_id",
    "operation",
    "target",
    "target_kind",
    "verdict",
    "exit_code",
    "verdict_reason",
    "mathematical_disproof",
    "failure_kind",
    "obligations",
    "independent_checker",
    "unresolved_assumptions",
    "defeaters",
    "certificate_integrity",
    "evidence_persistence",
    "duration_ms",
    "peak_memory_bytes",
    "cache_reuse",
    "telemetry",
    "estimator",
    "budget",
    "renderer",
    "field_notes",
    "receipt_hash",
    "schema_version",
    "outcome_class",
    "reused_from",
    "outcome_taxonomy",
    "diagnostic_code",
    "diagnostic",
    "guarantees",
    "evidence",
    "execution",
    "next_actions",
    "explanation",
    "artifact_refs",
    "resource_attribution",
    "execution_reuse",
    "mathematical_progress",
    // pre-execution plan fields accepted for verify --plan/--dry-run
    "schema_version",
    "mode",
    "read_only",
    "executed",
    "estimated_duration",
    "expected_peak_memory",
    "budget_exceed_likelihood",
    "cache_benefit",
    "most_expensive_remaining_dependency",
    "dominant_remaining_dependency",
    "eta_change",
    "multi_phase_estimate",
    "new_constructions",
    "existing_evidence_available",
    "independent_checker_available",
    "per_phase_cost",
    "resource_contract",
    "signals",
    "calibration",
    "protocol_version",
    "input_digest",
    "spec_digest",
    "phases",
    "dependencies",
    "cache",
    "note",
    // error response fields
    "error",
    "code",
    "message",
    "recovery",
    "retryable",
    "retry_permitted",
    "allowed_actions",
    "obstruction",
    "detail",
];

pub fn validate_fields_known(
    command: &str,
    fields: Option<&Vec<String>>,
    allowed: &[&str],
) -> Result<(), StructuredError> {
    let Some(fields) = fields else {
        return Ok(());
    };
    let unknown: Vec<String> = fields
        .iter()
        .filter(|field| !allowed.iter().any(|candidate| candidate == field))
        .cloned()
        .collect();
    if unknown.is_empty() {
        return Ok(());
    }
    let mut sorted_allowed: Vec<&str> = allowed.to_vec();
    sorted_allowed.sort_unstable();
    sorted_allowed.dedup();
    let detail = Json::object([
        ("reason_code", Json::Str("unknown-field".to_string())),
        (
            "unknown_fields",
            Json::Arr(unknown.iter().cloned().map(Json::Str).collect()),
        ),
        (
            "allowed_fields",
            Json::Arr(
                sorted_allowed
                    .iter()
                    .map(|field| Json::Str((*field).to_string()))
                    .collect(),
            ),
        ),
        ("command", Json::Str(command.to_string())),
    ]);
    Err(StructuredError::new(
        ErrorClass::InvalidInput,
        format!(
            "unknown --fields value(s): {}; available fields: {}",
            unknown.join(", "),
            sorted_allowed.join(", ")
        ),
    )
    .with_recovery(format!("available fields: {}", sorted_allowed.join(", ")))
    .with_detail(detail))
}

pub fn validate_verify_fields(control: &OutputControl) -> Result<(), StructuredError> {
    validate_fields_known("verify", control.fields.as_ref(), COMPLETION_REPORT_FIELDS)
}

pub fn select_fields(doc: &Json, fields: &[String]) -> Result<Json, StructuredError> {
    let obj = doc.as_obj().ok_or_else(|| {
        StructuredError::new(
            ErrorClass::InvalidInput,
            "--fields requires a JSON object response",
        )
        .with_recovery("remove --fields or use a command that emits a JSON object")
    })?;
    if fields.is_empty() {
        return Err(StructuredError::new(
            ErrorClass::InvalidInput,
            "--fields requires at least one field name",
        )
        .with_recovery("pass --fields <comma-separated top-level field names>"));
    }
    let allowed: Vec<String> = obj.keys().cloned().collect();
    let unknown: Vec<String> = fields
        .iter()
        .filter(|field| !obj.contains_key((*field).as_str()))
        .cloned()
        .collect();
    if !unknown.is_empty() {
        let detail = Json::object([
            ("reason_code", Json::Str("unknown-field".to_string())),
            (
                "unknown_fields",
                Json::Arr(unknown.iter().cloned().map(Json::Str).collect()),
            ),
            (
                "allowed_fields",
                Json::Arr(allowed.iter().cloned().map(Json::Str).collect()),
            ),
        ]);
        return Err(StructuredError::new(
            ErrorClass::InvalidInput,
            format!(
                "unknown --fields value(s): {}; available top-level fields: {}",
                unknown.join(", "),
                allowed.join(", ")
            ),
        )
        .with_recovery(format!("available fields: {}", allowed.join(", ")))
        .with_detail(detail));
    }
    let mut selected = BTreeMap::new();
    for field in fields {
        if let Some(value) = obj.get(field) {
            selected.insert(field.clone(), value.clone());
        }
    }
    Ok(Json::Obj(selected))
}

fn artifact_ref_entry(
    kind: &str,
    path: &str,
    sha: Option<&str>,
    bytes: Option<u64>,
    note: &str,
) -> Json {
    let mut map = BTreeMap::new();
    map.insert("kind".into(), Json::Str(kind.to_string()));
    map.insert("path".into(), Json::Str(path.to_string()));
    map.insert(
        "sha256".into(),
        sha.map(|value| Json::Str(value.to_string()))
            .unwrap_or(Json::Null),
    );
    map.insert(
        "bytes".into(),
        bytes
            .map(|value| Json::Num(value as f64))
            .unwrap_or(Json::Null),
    );
    map.insert("note".into(), Json::Str(note.to_string()));
    Json::Obj(map)
}

fn write_artifact(
    state_dir: &Path,
    prefix: &str,
    extension: &str,
    bytes: &[u8],
) -> (Option<String>, String, u64) {
    let digest = sha256::hex(bytes);
    let dir = state_dir.join("artifacts");
    let filename = format!("{prefix}-{}.{}", &digest[..16], extension);
    let path = dir.join(&filename);
    let created = fs::create_dir_all(&dir)
        .ok()
        .and_then(|_| fs::write(&path, bytes).ok());
    let path_text = if created.is_some() {
        Some(path.to_string_lossy().into_owned())
    } else {
        None
    };
    (path_text, digest, bytes.len() as u64)
}

fn apply_artifact_refs(
    command: &str,
    map: &mut BTreeMap<String, Json>,
    state_dir: &Path,
) -> Result<(), StructuredError> {
    let mut refs: Vec<Json> = match map.get("artifact_refs") {
        Some(Json::Arr(items)) => items.clone(),
        _ => Vec::new(),
    };
    if command == "coverage" {
        if let Some(Json::Arr(rows)) = map.remove("rows") {
            let bytes = json::encode(&Json::Arr(rows.clone())).into_bytes();
            let (path, digest, size) = write_artifact(state_dir, "coverage-rows", "json", &bytes);
            let mut entry = BTreeMap::new();
            entry.insert("kind".into(), Json::Str("coverage_rows".to_string()));
            entry.insert(
                "path".into(),
                path.clone().map(Json::Str).unwrap_or(Json::Null),
            );
            entry.insert("sha256".into(), Json::Str(digest));
            entry.insert("bytes".into(), Json::Num(size as f64));
            entry.insert("items".into(), Json::Num(rows.len() as f64));
            entry.insert(
                "note".into(),
                Json::Str(
                    "full coverage rows stored as an artifact; use --fields/--limit for bounded inline rows"
                        .to_string(),
                ),
            );
            refs.push(Json::Obj(entry));
        }
    }
    if command == "runs" || command == "inspect" {
        if let Some(Json::Arr(events)) = map.remove("events") {
            let existing_path = map
                .get("journal_path")
                .and_then(Json::as_str)
                .map(str::to_string);
            let existing_sha = map
                .get("journal_sha256")
                .and_then(Json::as_str)
                .map(str::to_string);
            let (path, digest, size) = if let Some(path) = existing_path {
                let digest = existing_sha.unwrap_or_else(|| {
                    sha256::hex(json::encode(&Json::Arr(events.clone())).as_bytes())
                });
                let size = json::encode(&Json::Arr(events.clone())).len() as u64;
                (Some(path), digest, size)
            } else {
                let bytes = json::encode(&Json::Arr(events.clone())).into_bytes();
                write_artifact(state_dir, "events", "ndjson", &bytes)
            };
            let mut entry = BTreeMap::new();
            entry.insert("kind".into(), Json::Str("events".to_string()));
            entry.insert(
                "path".into(),
                path.clone().map(Json::Str).unwrap_or(Json::Null),
            );
            entry.insert("sha256".into(), Json::Str(digest));
            entry.insert("bytes".into(), Json::Num(size as f64));
            entry.insert("items".into(), Json::Num(events.len() as f64));
            entry.insert(
                "note".into(),
                Json::Str(
                    "inline events replaced by a stable journal/artifact reference".to_string(),
                ),
            );
            refs.push(Json::Obj(entry));
        }
    }
    if command == "explain" {
        if let Some(record) = map.remove("record") {
            let bytes = json::encode(&record).into_bytes();
            let (path, digest, size) =
                write_artifact(state_dir, "obstruction-record", "json", &bytes);
            let mut entry = BTreeMap::new();
            entry.insert("kind".into(), Json::Str("obstruction_record".to_string()));
            entry.insert(
                "path".into(),
                path.clone().map(Json::Str).unwrap_or(Json::Null),
            );
            entry.insert("sha256".into(), Json::Str(digest));
            entry.insert("bytes".into(), Json::Num(size as f64));
            entry.insert(
                "note".into(),
                Json::Str(
                    "full committed failure record stored as a content-addressed artifact; inline record omitted"
                        .to_string(),
                ),
            );
            refs.push(Json::Obj(entry));
        }
        for key in ["diagnoses", "links", "negative_knowledge"] {
            if let Some(Json::Arr(items)) = map.get(key) {
                let stripped: Vec<Json> = items
                    .iter()
                    .map(|item| match item {
                        Json::Obj(obj) => {
                            let mut obj = obj.clone();
                            obj.remove("record");
                            Json::Obj(obj)
                        }
                        other => other.clone(),
                    })
                    .collect();
                map.insert(key.to_string(), Json::Arr(stripped));
            }
        }
    }
    if refs.is_empty() {
        let bytes = json::encode(&Json::Obj(map.clone())).into_bytes();
        let (path, digest, size) = write_artifact(state_dir, command, "json", &bytes);
        let mut entry = BTreeMap::new();
        entry.insert("kind".into(), Json::Str("full_response".to_string()));
        entry.insert(
            "path".into(),
            path.clone().map(Json::Str).unwrap_or(Json::Null),
        );
        entry.insert("sha256".into(), Json::Str(digest));
        entry.insert("bytes".into(), Json::Num(size as f64));
        entry.insert(
            "note".into(),
            Json::Str(if path.is_some() {
                "full response stored in the local artifact store; reference is content-addressed"
                    .to_string()
            } else {
                "artifact store unavailable; content-addressed digest retained".to_string()
            }),
        );
        refs.push(Json::Obj(entry));
    }
    map.insert("artifact_refs".into(), Json::Arr(refs));
    Ok(())
}

pub fn transform_doc(
    command: &str,
    doc: &Json,
    control: &OutputControl,
    state_dir: &Path,
) -> Result<Json, StructuredError> {
    let mut current = doc.clone();
    if control.summary {
        current = summarize_doc(command, &current);
    }
    if control.explain && (command == "verify" || command == "check") {
        let has_explanation = current.get("explanation").is_some();
        if !has_explanation {
            let outcome = current
                .get("outcome_class")
                .and_then(Json::as_str)
                .and_then(|name| {
                    OutcomeClass::all()
                        .iter()
                        .copied()
                        .find(|class| class.name() == name)
                })
                .unwrap_or(OutcomeClass::Inconclusive);
            if let Some(map) = current.as_obj_mut() {
                let mut explanation = outcome_explanation_json(outcome);
                if let Some(id) = map.get("reused_from").and_then(Json::as_str) {
                    if let Json::Obj(inner) = &mut explanation {
                        inner.insert("reused_from".to_string(), Json::Str(id.to_string()));
                    }
                }
                map.insert("explanation".into(), explanation);
            }
        }
    }
    if control.artifact_ref {
        if let Json::Obj(map) = current.clone() {
            let mut map = map;
            if !(command == "verify" || command == "check") || !map.contains_key("artifact_refs") {
                apply_artifact_refs(command, &mut map, state_dir)?;
            }
            current = Json::Obj(map);
        }
    }
    if let Some(fields) = &control.fields {
        current = select_fields(&current, fields)?;
    }
    Ok(current)
}

pub fn trims_for_command(command: &str, doc: &Json) -> Json {
    if command == "inspect" || command == "diagnostics" || command == "explain" {
        summarize_generic(doc, 5)
    } else {
        doc.clone()
    }
}

// ---------------------------------------------------------------------------
// Emission, truncation markers and artifact output
// ---------------------------------------------------------------------------

fn marker_bytes(
    format: OutputFormat,
    limit: usize,
    original_len: usize,
    digest: &str,
    artifact_ref: Option<&str>,
) -> Vec<u8> {
    if format == OutputFormat::Human {
        let full = format!(
            "[output truncated: limit_bytes={limit} original_bytes={original_len} original_sha256={digest} artifact_ref={}]\n",
            artifact_ref.unwrap_or("unavailable")
        );
        if full.len() <= limit {
            return full.into_bytes();
        }
        let short = format!(
            "[output truncated: limit_bytes={limit} original_bytes={original_len} original_sha256={digest}]\n"
        );
        if short.len() <= limit {
            return short.into_bytes();
        }
        let minimal = format!("[truncated limit_bytes={limit}]\n");
        if minimal.len() <= limit {
            return minimal.into_bytes();
        }
        return minimal.bytes().take(limit).collect();
    }
    let build = |include_note: bool, include_ref: bool, include_sha: bool| -> Vec<u8> {
        let mut map = BTreeMap::new();
        map.insert("schema".into(), Json::Str(TRUNCATION_SCHEMA.to_string()));
        map.insert("truncated".into(), Json::Bool(true));
        map.insert("limit_bytes".into(), Json::Num(limit as f64));
        map.insert("original_bytes".into(), Json::Num(original_len as f64));
        if include_sha {
            map.insert("original_sha256".into(), Json::Str(digest.to_string()));
        }
        map.insert(
            "artifact_ref".into(),
            if include_ref {
                artifact_ref
                    .map(|value| Json::Str(value.to_string()))
                    .unwrap_or(Json::Null)
            } else {
                Json::Null
            },
        );
        if include_note {
            map.insert(
                "note".into(),
                Json::Str(
                    "stdout payload exceeded --max-output-bytes; full payload is referenced when the artifact store is writable; JSON remains a single valid document"
                        .to_string(),
                ),
            );
        }
        let mut encoded = json::encode(&Json::Obj(map)).into_bytes();
        if format == OutputFormat::Ndjson {
            encoded.push(b'\n');
        }
        encoded
    };
    for (note, reference, sha) in [
        (true, true, true),
        (false, true, true),
        (false, false, true),
        (false, false, false),
    ] {
        let candidate = build(note, reference, sha);
        if candidate.len() <= limit {
            return candidate;
        }
    }
    let minimal = format!(
        "{{\"schema\":\"{TRUNCATION_SCHEMA}\",\"truncated\":true,\"limit_bytes\":{limit}}}"
    );
    minimal.into_bytes()
}

pub fn bound_payload(
    payload: Vec<u8>,
    format: OutputFormat,
    limit: Option<usize>,
    state_dir: &Path,
) -> Vec<u8> {
    bound_payload_with(payload, format, limit, state_dir, true)
}

pub fn bound_payload_with(
    payload: Vec<u8>,
    format: OutputFormat,
    limit: Option<usize>,
    state_dir: &Path,
    allow_artifact: bool,
) -> Vec<u8> {
    let Some(limit) = limit else {
        return payload;
    };
    if payload.len() <= limit {
        return payload;
    }
    let digest = sha256::hex(&payload);
    let extension = match format {
        OutputFormat::Human => "txt",
        OutputFormat::Json => "json",
        OutputFormat::Ndjson => "ndjson",
    };
    let (path, _sha, _bytes) = if allow_artifact {
        write_artifact(state_dir, "output", extension, &payload)
    } else {
        (None, digest.clone(), payload.len() as u64)
    };
    marker_bytes(format, limit, payload.len(), &digest, path.as_deref())
}

pub fn emit_payload(
    payload: Vec<u8>,
    format: OutputFormat,
    control: &OutputControl,
    state_dir: &Path,
) -> Result<(), StructuredError> {
    let bounded = bound_payload_with(
        payload,
        format,
        control.max_output_bytes,
        state_dir,
        !control.suppress_artifact_writes,
    );
    if let Some(output) = &control.output {
        let path = PathBuf::from(output);
        if let Some(parent) = path.parent() {
            if !parent.as_os_str().is_empty() {
                fs::create_dir_all(parent).map_err(|error| {
                    StructuredError::new(
                        ErrorClass::Refused,
                        format!(
                            "cannot create output directory {}: {error}",
                            parent.display()
                        ),
                    )
                    .with_recovery("choose a writable --output path")
                })?;
            }
        }
        fs::write(&path, &bounded).map_err(|error| {
            StructuredError::new(
                ErrorClass::Refused,
                format!("cannot write --output {}: {error}", path.display()),
            )
            .with_recovery("choose a writable --output path")
        })?;
        return Ok(());
    }
    let mut stdout = io::stdout();
    stdout.write_all(&bounded).map_err(|error| {
        StructuredError::new(
            ErrorClass::Internal,
            format!("cannot write stdout: {error}"),
        )
    })?;
    let _ = stdout.flush();
    Ok(())
}

pub fn emit_doc<F>(
    command: &str,
    doc: &Json,
    format: OutputFormat,
    control: &OutputControl,
    state_dir: &Path,
    quiet: bool,
    human: F,
) -> Result<(), StructuredError>
where
    F: FnOnce(&Json) -> String,
{
    if control.fields.is_some() && format == OutputFormat::Human {
        return Err(StructuredError::new(
            ErrorClass::InvalidInput,
            "--fields applies to JSON/NDJSON responses and cannot be combined with human output",
        )
        .with_recovery("add --format json (or --json/--ndjson) or remove --fields"));
    }
    if format == OutputFormat::Human && quiet {
        return Ok(());
    }
    let transformed = transform_doc(command, doc, control, state_dir)?;
    let payload = match format {
        OutputFormat::Human => human(&transformed).into_bytes(),
        OutputFormat::Json | OutputFormat::Ndjson => {
            let mut bytes = json::encode(&transformed).into_bytes();
            bytes.push(b'\n');
            bytes
        }
    };
    emit_payload(payload, format, control, state_dir)
}

pub fn emit_ndjson_rows(
    command: &str,
    doc: &Json,
    array_key: &str,
    control: &OutputControl,
    state_dir: &Path,
) -> Result<(), StructuredError> {
    if control.fields.is_some() && control.fields.as_ref().is_some_and(|f| f.is_empty()) {
        return Err(StructuredError::new(
            ErrorClass::InvalidInput,
            "--fields requires at least one field name",
        ));
    }
    if control.summary {
        let transformed = transform_doc(command, doc, control, state_dir)?;
        let mut payload = json::encode(&transformed).into_bytes();
        payload.push(b'\n');
        return emit_payload(payload, OutputFormat::Ndjson, control, state_dir);
    }
    // `--fields` on an NDJSON row stream selects fields on each emitted row;
    // the document envelope is transformed without top-level field selection
    // so row-only fields (e.g. run_id/status or event sequence/event) work.
    let mut document_control = control.clone();
    document_control.fields = None;
    let transformed = transform_doc(command, doc, &document_control, state_dir)?;
    let rows = transformed
        .get(array_key)
        .and_then(Json::as_array)
        .map(|items| items.to_vec());
    let payload = match rows {
        Some(rows) if !rows.is_empty() => {
            let mut out = Vec::new();
            for row in rows {
                let selected = match &control.fields {
                    Some(fields) => select_fields(&row, fields)?,
                    None => row,
                };
                out.extend_from_slice(json::encode(&selected).as_bytes());
                out.push(b'\n');
            }
            out
        }
        _ => {
            let selected = match &control.fields {
                Some(fields) => select_fields(&transformed, fields)?,
                None => transformed,
            };
            let mut out = json::encode(&selected).into_bytes();
            out.push(b'\n');
            out
        }
    };
    emit_payload(payload, OutputFormat::Ndjson, control, state_dir)
}

pub fn schema_reference(command: &str) -> Json {
    let (output_schema, schema_path, note) = match command {
        "verify" | "check" => (
            "tekmerion.completion-report/1",
            Some("schemas/tekmerion.completion-report.v1.json"),
            "authoritative verification completion report (JSON output); NDJSON also emits tekmerion.execution-event/1 lines before the report",
        ),
        "coverage" => (
            "tekmerion.coverage-dashboard/1",
            Some("schemas/tekmerion.coverage-dashboard.v1.json"),
            "coverage dashboard response",
        ),
        "capabilities" => (
            "tekmerion.capabilities-cli/1",
            Some("schemas/tekmerion.capabilities-cli.v1.json"),
            "capabilities integration manifest",
        ),
        "doctor" => (
            "tekmerion.doctor/1",
            Some("schemas/tekmerion.doctor.v1.json"),
            "doctor environment diagnostics",
        ),
        "config" => (
            "tekmerion.config/1",
            Some("schemas/tekmerion.config.v1.json"),
            "project config document (show output adds runtime fields)",
        ),
        "runs" => (
            "tekmerion.runs-list/1 | tekmerion.run-inspect/1 | tekmerion.run-compare/1 | tekmerion.run-status/1 | tekmerion.run-wait/1 | tekmerion.run-events/1 | tekmerion.run-explain/1 | tekmerion.critical-path/1",
            Some("schemas/tekmerion.execution-event.v1.json"),
            "run journal events are tekmerion.execution-event/1; run commands add their own inline documents; critical-path/status/explain/wait/events have committed schemas",
        ),
        "schema" => (
            "tekmerion.schema-list/1",
            None,
            "inline schema-listing document",
        ),
        "search" => (
            "tekmerion.search/1",
            None,
            "inline deterministic search response",
        ),
        "status" => (
            "tekmerion.status/1",
            None,
            "inline status summary response",
        ),
        "inspect" => (
            "tekmerion.inspect/1 | tekmerion.run-inspect/1",
            None,
            "inline read-only inspection response",
        ),
        "diagnostics" => (
            "tekmerion.diagnostics-search/1",
            None,
            "inline diagnostics search response",
        ),
        "explain" => (
            "tekmerion.obstruction-explanation/1",
            Some("schemas/tekmerion.obstruction-explanation.v1.json"),
            "compact obstruction explanation with five-question diagnostic, honest unknowns and optional --dependencies links",
        ),
        "diff" => (
            "tekmerion.evidence-diff/1 | tekmerion.run-compare/1",
            Some("schemas/tekmerion.evidence-diff.v1.json"),
            "`diff --against <ref>` emits tekmerion.evidence-diff/1; two run ids emit tekmerion.run-compare/1",
        ),
        "impact" => (
            "tekmerion.evidence-impact/1",
            Some("schemas/tekmerion.evidence-impact.v1.json"),
            "read-only dependency/counterfactual impact response labelled established vs predicted",
        ),
        "evidence" => (
            "tekmerion.evidence-portable/1",
            Some("schemas/tekmerion.evidence-portable.v1.json"),
            "portable evidence inspect/export document (integrity, requirements, assumptions, provenance, dependencies, recheck)",
        ),
        "help" => ("tekmerion.help/1", None, "machine-readable help document"),
        "stats" => ("tekmerion.stats/1 (inline)", None, "local run statistics"),
        "deps" => ("tekmerion.deps/1 (inline)", None, "dependency exploration"),
        "bench" => ("tekmerion.bench/1 (inline)", None, "instrumentation benchmark"),
        "completion" | "completions" => {
            ("text/shell script", None, "shell completion script output")
        }
        _ => (
            "unknown",
            None,
            "command has no documented output schema; error responses use tekmerion.cli-error/1",
        ),
    };
    let mut map = BTreeMap::new();
    map.insert(
        "schema".into(),
        Json::Str(SCHEMA_REFERENCE_SCHEMA.to_string()),
    );
    map.insert("command".into(), Json::Str(command.to_string()));
    map.insert("output_schema".into(), Json::Str(output_schema.to_string()));
    map.insert(
        "schema_path".into(),
        schema_path
            .map(|path| Json::Str(path.to_string()))
            .unwrap_or(Json::Null),
    );
    map.insert("available".into(), Json::Bool(schema_path.is_some()));
    map.insert("note".into(), Json::Str(note.to_string()));
    map.insert(
        "outcome_taxonomy".into(),
        Json::Str(OUTCOME_TAXONOMY_SCHEMA.to_string()),
    );
    map.insert(
        "outcome_taxonomy_path".into(),
        Json::Str(OUTCOME_TAXONOMY_SCHEMA_PATH.to_string()),
    );
    Json::Obj(map)
}

pub fn ai_contract_json() -> Json {
    let flags = vec![
        (
            "--json",
            "stable alias of --format json; emits one canonical JSON document where available",
            "all commands",
        ),
        (
            "--ndjson",
            "stable alias of --format ndjson; verify emits execution-event lines followed by the completion report",
            "all commands",
        ),
        (
            "--schema",
            "flag (no value) that prints or references the applicable output schema document/path; on `schema` the existing `--schema <id>` selector is unchanged",
            "all commands except the `schema` selector form",
        ),
        (
            "--non-interactive",
            "guarantees no prompts/animations; no command path requires input and --watch is refused as a combination",
            "all commands",
        ),
        (
            "--dry-run",
            "verify/check only: emit the verification plan without executing the checker (existing semantics)",
            "verify, check",
        ),
        (
            "--plan",
            "verify/check only: emit the read-only pre-execution execution plan (tekmerion.execution-plan/1) with calibrated predictions, signals and resource contract; never executes verification or writes run state",
            "verify, check",
        ),
        (
            "--timeout",
            "verify/check only: cooperative time budget (ms/s); other commands refuse it as unknown option (invalid-input)",
            "verify, check (inherited by runs resume)",
        ),
        (
            "--memory-limit",
            "verify/check only: cooperative VmRSS budget; other commands refuse it as unknown option (invalid-input)",
            "verify, check (inherited by runs resume)",
        ),
        (
            "--jobs",
            "accepts 1 only (single sequential worker); any other value fails closed with unsupported (exit 5)",
            "all commands",
        ),
        (
            "--max-attempts",
            "accepts 1 only (one authoritative attempt, no hidden retries); any other value fails closed with unsupported (exit 5)",
            "all commands",
        ),
        (
            "--explain",
            "adds a machine-readable explanation object to verify/check completion reports; error responses always carry outcome_class, recovery and next_actions",
            "verify, check (and all error responses)",
        ),
        (
            "--recompute / --force",
            "verify/check: explicitly recompute even when equivalent verified evidence exists; the completion report records reused=false and the recomputation reason",
            "verify, check (not applied to explicit runs resume)",
        ),
        (
            "--output",
            "writes the response payload to a file instead of stdout (same bytes, still bounded by --max-output-bytes)",
            "structured commands (not help/completion/__complete)",
        ),
        (
            "--offline",
            "asserts/records offline mode; the CLI performs no network I/O and has no network-dependent operation, so unsupported network behavior is refused rather than silently attempted",
            "all commands",
        ),
        (
            "--reproducible",
            "fixes LC_ALL/LANG/TZ and forces non-interactive ASCII no-color reduced-motion output with deterministic ordering; refuses watch/detach/notify/pause-after and doctor (wall-clock timestamp); measured fields (run_id, duration_ms, peak_memory_bytes) remain real measurements and are not faked",
            "all commands except doctor and incompatible combinations",
        ),
        (
            "--summary",
            "essential findings only (deterministic per-command reduction; evidence-impact sections cap nested item lists while preserving counts/omitted)",
            "verify, check, runs, search, coverage, explain, diagnostics, inspect, status, diff, impact, evidence",
        ),
        (
            "--fields <comma-list>",
            "selects top-level response fields on JSON output and row fields on NDJSON row streams; unknown fields fail closed with invalid-input (exit 2)",
            "verify, check, runs, search, coverage, explain, diagnostics, inspect, status, diff, impact, evidence",
        ),
        (
            "--detail <compact|full>",
            "compact is the default; full enables full diagnostics/verbose field notes in human presentation (verify/check presentation; other structured commands already emit their complete document)",
            "structured commands (presentation effect: verify/check)",
        ),
        (
            "--presentation <compact|detailed|interactive>",
            "verify/check: choose presentation level over the same execution events/report/journal; compact is default (essential phase/progress/mathematical semantics/result), detailed adds phases/dependencies/resources/diagnostics/field notes, interactive is a TTY-adaptive 12 Hz-capped animated view that degrades cleanly to non-animated output in non-TTY/CI/reduced-motion/--non-interactive/--reproducible; presentation never changes verdicts or event semantics",
            "verify, check",
        ),
        (
            "--theme <default|monochrome|high-contrast>",
            "human presentation only: style ANSI color/emphasis without changing verdicts, semantic text, event fields or JSON/NDJSON bytes; precedence explicit --theme > TEKMERION_THEME > default; monochrome suppresses styling; non-TTY, CI and NO_COLOR emit zero ANSI escapes for every theme; unknown values fail closed with invalid-input (exit 2)",
            "all commands (styling applies to interactive verify/check and runs critical-path trees)",
        ),
        (
            "--tree <expanded|compact|collapsed>",
            "human critical-path/execution tree presentation only: expanded is the bounded default tree, compact collapses established-only subtrees, collapsed collapses all non-salient nodes; summaries always state exact hidden counts and keep active, blocking, error and unknown nodes visible (or named in the summary past an explicit depth limit); JSON/NDJSON and verdicts are unchanged",
            "runs explain/status/wait/inspect with --critical-path (accepted globally; no effect on JSON/NDJSON)",
        ),
        (
            "--tree-depth <1..8> / --tree-expand <1..8>",
            "human tree presentation only: maximum rendered depth (root=0; default 8); nodes beyond the bound are summarized with exact hidden counts and any notable hidden node named; out-of-range values fail closed with invalid-input (exit 2)",
            "runs explain/status/wait/inspect with --critical-path (accepted globally; no effect on JSON/NDJSON)",
        ),
        (
            "--max-output-bytes <N>",
            "hard bound (minimum 256 bytes) on emitted stdout/stderr payload; on overflow emits a valid telemetry/truncation marker (tekmerion.truncated-output/1) plus content-addressed artifact reference when writable; never silently cuts JSON into invalid output",
            "structured commands",
        ),
        (
            "--limit <N> / --cursor <token>",
            "stable deterministic pagination over collection responses (runs list, search, coverage rows, explain --search, diagnostics); cursor is bound to command/query/filter context and fails closed on mismatch",
            "runs, search, coverage, explain (--search), diagnostics",
        ),
        (
            "--since <seq-or-time>",
            "event/time filter: verify NDJSON and runs/inspect event streams accept sequence number or elapsed <n>ms/<n>s; runs list accepts Unix milliseconds",
            "verify, check, runs, inspect",
        ),
        (
            "--artifact-ref",
            "emits stable content-addressed references for large artifacts instead of embedding them (completion report evidence refs; coverage rows; run event streams; explain failure record; full response digest) in the local artifact store",
            "verify, check, runs, search, coverage, explain, diagnostics, inspect, status, diff, impact, evidence",
        ),
        (
            "--dependencies",
            "explain only: include committed dependency/capability links for the obstruction or its matched target (record dependencies, committed links, coverage row, task ledger, frontier capability prerequisites), labelled established vs predicted",
            "explain",
        ),
        (
            "--branch-dump <path>",
            "explain only: read a committed branch dump natively (bounded, deterministic) and add structural residual bitval/carry-chain classification plus exact carry-column left-nullspace and row-combination verification; diagnostic only, not on the verdict path",
            "explain",
        ),
    ];
    let flag_items: Vec<Json> = flags
        .iter()
        .map(|(flag, semantics, support)| {
            Json::object([
                ("flag", Json::Str((*flag).to_string())),
                ("semantics", Json::Str((*semantics).to_string())),
                ("support", Json::Str((*support).to_string())),
            ])
        })
        .collect();
    let mut support_matrix = BTreeMap::new();
    for command in [
        "verify",
        "check",
        "runs",
        "search",
        "coverage",
        "explain",
        "diagnostics",
        "inspect",
        "status",
        "doctor",
        "capabilities",
        "schema",
        "config",
        "stats",
        "deps",
        "diff",
        "impact",
        "evidence",
        "bench",
        "help",
        "completion",
        "completions",
    ] {
        let mut flags: Vec<&str> = vec![
            "--json",
            "--ndjson",
            "--format",
            "--schema",
            "--non-interactive",
            "--offline",
            "--reproducible",
            "--jobs",
            "--max-attempts",
            "--detail",
            "--theme",
            "--tree",
            "--tree-depth",
            "--tree-expand",
            "--presentation",
        ];
        if !UNROUTED_COMMANDS.contains(&command) {
            flags.push("--max-output-bytes");
            flags.push("--output");
        }
        if SUMMARY_COMMANDS.contains(&command) {
            flags.push("--summary");
            flags.push("--fields");
            flags.push("--artifact-ref");
        }
        if PAGINATION_COMMANDS.contains(&command) {
            flags.push("--limit");
            flags.push("--cursor");
        }
        if SINCE_COMMANDS.contains(&command) {
            flags.push("--since");
        }
        if EXPLAIN_COMMANDS.contains(&command) {
            flags.push("--explain");
        }
        if command == "verify" || command == "check" {
            flags.push("--dry-run");
            flags.push("--plan");
            flags.push("--timeout");
            flags.push("--memory-limit");
            flags.push("--cpu-limit");
            flags.push("--recompute");
            flags.push("--force");
        }
        if command == "explain" {
            flags.push("--dependencies");
            flags.push("--branch-dump");
        }
        support_matrix.insert(
            command.to_string(),
            Json::Arr(
                flags
                    .into_iter()
                    .map(|f| Json::Str(f.to_string()))
                    .collect(),
            ),
        );
    }
    Json::object([
        ("schema", Json::Str("tekmerion.ai-contract/1".to_string())),
        ("outcome_taxonomy", Json::Str(OUTCOME_TAXONOMY_SCHEMA.to_string())),
        ("outcome_taxonomy_version", Json::Str(OUTCOME_TAXONOMY_VERSION.to_string())),
        ("outcome_taxonomy_path", Json::Str(OUTCOME_TAXONOMY_SCHEMA_PATH.to_string())),
        ("flags", Json::Arr(flag_items)),
        ("support_matrix", Json::Obj(support_matrix)),
        (
            "failure_contract",
            Json::Str(
                "structured failures always carry code, exit_code, retryable, retry_permitted, outcome_class, message, recovery, obstruction (when known), allowed_actions, next_actions, a stable diagnostic_code and a diagnostic answering what happened, where, why, what remains valid and what to do next; there is no ambiguous success boolean"
                    .to_string(),
            ),
        ),
        (
            "conditional",
            Json::Str(
                "CONDITIONAL is documented in the taxonomy with producible=false; the engine does not produce conditional verdicts and never fabricates one"
                    .to_string(),
            ),
        ),
        (
            "reused",
            Json::Str(
                "REUSED labels evidence carried forward from a prior independently checked run without executing the checker: reused_from names the source run, outcome_class is REUSED (never plain VERIFIED), retry_permitted is false, and admission/sealed-capture/reserve/official-census gates refuse it fail-closed"
                    .to_string(),
            ),
        ),
        (
            "artifact_ref_store",
            Json::Str(
                "--artifact-ref writes large responses/rows/events to <state-dir>/artifacts/ and references them by content-addressed path+sha256; completion reports reference the persisted journal/result and certificate digest directly"
                    .to_string(),
            ),
        ),
        (
            "not_supported",
            Json::Arr(vec![
                Json::Str("--jobs > 1 (single sequential worker only)".to_string()),
                Json::Str("--max-attempts > 1 (no hidden retry loop)".to_string()),
                Json::Str("--timeout/--memory-limit outside verify/check (refused as unknown option)".to_string()),
                Json::Str("--limit/--cursor outside collection commands".to_string()),
                Json::Str("network behavior (no network code exists; --offline is an assertion)".to_string()),
            ]),
        ),
    ])
}

// ---------------------------------------------------------------------------
// Verify contract renderer
// ---------------------------------------------------------------------------

struct BufferWriter(Arc<Mutex<Vec<u8>>>);

impl Write for BufferWriter {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        self.0.lock().unwrap().extend_from_slice(buf);
        Ok(buf.len())
    }
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

enum ContractItem {
    Event(ExecutionEvent),
    Report(CompletionReport),
    Doc(Json),
    Pause(Json),
}

/// Buffers a verification run and applies the output contract at flush/Drop.
/// Used only when output controls are active; default presentation keeps the
/// existing renderers untouched.
pub struct ContractRenderer {
    opts: RenderOptions,
    control: OutputControl,
    state_dir: PathBuf,
    items: Vec<ContractItem>,
    diagnostics: Vec<(String, String)>,
    flushed: bool,
}

impl ContractRenderer {
    pub fn new(opts: RenderOptions, control: OutputControl, state_dir: PathBuf) -> Self {
        ContractRenderer {
            opts,
            control,
            state_dir,
            items: Vec::new(),
            diagnostics: Vec::new(),
            flushed: false,
        }
    }

    fn flush(&mut self) {
        if self.flushed {
            return;
        }
        self.flushed = true;
        if self.items.is_empty() && self.diagnostics.is_empty() {
            return;
        }
        let stdout_buf = Arc::new(Mutex::new(Vec::new()));
        let stderr_buf = Arc::new(Mutex::new(Vec::new()));
        {
            let mut renderer = make_renderer_with_writers(
                self.opts.clone(),
                Box::new(BufferWriter(stdout_buf.clone())),
                Box::new(BufferWriter(stderr_buf.clone())),
            );
            for item in &self.items {
                match item {
                    ContractItem::Event(event) => {
                        let _ = renderer.on_event(event);
                    }
                    ContractItem::Report(report) => {
                        let _ = renderer.on_report(report);
                    }
                    ContractItem::Doc(doc) => {
                        let _ = renderer.on_json_document(doc);
                    }
                    ContractItem::Pause(doc) => {
                        let _ = renderer.on_pause(doc);
                    }
                }
            }
            for (level, message) in &self.diagnostics {
                let _ = renderer.on_diagnostic(level, message);
            }
        }
        let raw_stdout = stdout_buf.lock().unwrap().clone();
        let raw_stderr = stderr_buf.lock().unwrap().clone();
        let stdout_payload = match self.opts.format {
            OutputFormat::Human => {
                if self.control.summary {
                    self.human_summary()
                } else {
                    raw_stdout
                }
            }
            OutputFormat::Json => self.transform_json_output(&raw_stdout),
            OutputFormat::Ndjson => self.transform_ndjson_output(&raw_stdout),
        };
        let _ = emit_payload(
            stdout_payload,
            self.opts.format,
            &self.control,
            &self.state_dir,
        );
        if !raw_stderr.is_empty() {
            let stderr_payload = if let Some(limit) = self.control.max_output_bytes {
                if raw_stderr.len() > limit {
                    bound_payload_with(
                        raw_stderr,
                        OutputFormat::Human,
                        Some(limit),
                        &self.state_dir,
                        !self.control.suppress_artifact_writes,
                    )
                } else {
                    raw_stderr
                }
            } else {
                raw_stderr
            };
            let mut stderr = io::stderr();
            let _ = stderr.write_all(&stderr_payload);
            let _ = stderr.flush();
        }
    }

    fn human_summary(&self) -> Vec<u8> {
        let doc = self
            .items
            .iter()
            .rev()
            .find_map(|item| match item {
                ContractItem::Doc(doc) => Some(doc.clone()),
                ContractItem::Report(report) => Some(report.to_json()),
                _ => None,
            })
            .unwrap_or(Json::Null);
        let mut out = String::new();
        if let Some(verdict) = doc.get("verdict").and_then(Json::as_str) {
            out.push_str(&format!("verdict: {verdict}\n"));
            if let Some(class) = doc.get("outcome_class").and_then(Json::as_str) {
                out.push_str(&format!("  outcome_class: {class}\n"));
            }
            if let Some(target) = doc.get("target").and_then(Json::as_str) {
                out.push_str(&format!(
                    "  target: {} ({})\n",
                    target,
                    doc.get("target_kind").and_then(Json::as_str).unwrap_or("?")
                ));
            }
            if let Some(reason) = doc.get("verdict_reason") {
                out.push_str(&format!(
                    "  reason: {} — {}\n",
                    reason.get("code").and_then(Json::as_str).unwrap_or("?"),
                    reason.get("message").and_then(Json::as_str).unwrap_or("")
                ));
            }
            out.push_str(&format!(
                "  mathematical_disproof: {}\n",
                doc.get("mathematical_disproof")
                    .and_then(Json::as_bool)
                    .map(|v| v.to_string())
                    .unwrap_or_else(|| "unavailable".to_string())
            ));
            if let Some(checker) = doc.get("independent_checker") {
                out.push_str(&format!(
                    "  independent_check: {} verdict={}\n",
                    checker.get("name").and_then(Json::as_str).unwrap_or("?"),
                    checker
                        .get("verdict")
                        .and_then(Json::as_str)
                        .unwrap_or("unavailable")
                ));
            }
            if let Some(integrity) = doc.get("certificate_integrity") {
                out.push_str(&format!(
                    "  evidence_integrity: intact={}\n",
                    integrity
                        .get("intact")
                        .map(|v| json::encode(v))
                        .unwrap_or_else(|| "null".to_string())
                ));
            }
            if let Some(actions) = doc.get("next_actions").and_then(Json::as_array) {
                out.push_str(&format!("  next_actions: {}\n", actions.len()));
                for action in actions {
                    out.push_str(&format!(
                        "    - {}: {}\n",
                        action.get("action").and_then(Json::as_str).unwrap_or("?"),
                        action.get("reason").and_then(Json::as_str).unwrap_or("")
                    ));
                }
            }
        } else if let Some(schema) = doc.get("schema").and_then(Json::as_str) {
            out.push_str(&format!("{schema} response\n"));
        }
        out.into_bytes()
    }

    fn transform_json_output(&self, raw: &[u8]) -> Vec<u8> {
        let text = String::from_utf8_lossy(raw);
        let trimmed = text.trim();
        if trimmed.is_empty() {
            return raw.to_vec();
        }
        match json::parse(trimmed.as_bytes()) {
            Ok(doc) => match transform_doc("verify", &doc, &self.control, &self.state_dir) {
                Ok(transformed) => {
                    let mut bytes = json::encode(&transformed).into_bytes();
                    bytes.push(b'\n');
                    bytes
                }
                Err(error) => {
                    let mut bytes = json::encode(&error.to_json()).into_bytes();
                    bytes.push(b'\n');
                    bytes
                }
            },
            Err(_) => raw.to_vec(),
        }
    }

    fn transform_ndjson_output(&self, raw: &[u8]) -> Vec<u8> {
        let text = String::from_utf8_lossy(raw);
        let since = self
            .control
            .since
            .as_deref()
            .and_then(|value| parse_since_for("verify", value).ok());
        let mut out = String::new();
        for line in text.lines() {
            let trimmed = line.trim();
            if trimmed.is_empty() {
                continue;
            }
            let Ok(doc) = json::parse(trimmed.as_bytes()) else {
                out.push_str(line);
                out.push('\n');
                continue;
            };
            let schema = doc.get("schema").and_then(Json::as_str).unwrap_or("");
            if schema == "tekmerion.execution-event/1" {
                if self.control.summary {
                    continue;
                }
                if let Some(filter) = since {
                    let sequence = doc.get("sequence").and_then(Json::as_u64).unwrap_or(0);
                    let elapsed = doc.get("elapsed_ms").and_then(Json::as_f64).unwrap_or(0.0);
                    let pass = match filter {
                        SinceFilter::Sequence(min) => sequence >= min,
                        SinceFilter::ElapsedMs(min) => elapsed >= min as f64,
                        SinceFilter::UnixMs(min) => elapsed >= min as f64,
                    };
                    if !pass {
                        continue;
                    }
                }
                out.push_str(trimmed);
                out.push('\n');
            } else {
                let transformed =
                    match transform_doc("verify", &doc, &self.control, &self.state_dir) {
                        Ok(transformed) => transformed,
                        Err(error) => error.to_json(),
                    };
                out.push_str(&json::encode(&transformed));
                out.push('\n');
            }
        }
        out.into_bytes()
    }
}

impl Drop for ContractRenderer {
    fn drop(&mut self) {
        self.flush();
    }
}

impl Renderer for ContractRenderer {
    fn id(&self) -> &'static str {
        "contract"
    }
    fn on_event(&mut self, event: &ExecutionEvent) -> Result<(), String> {
        self.items.push(ContractItem::Event(event.clone()));
        Ok(())
    }
    fn on_report(&mut self, report: &CompletionReport) -> Result<(), String> {
        self.items.push(ContractItem::Report(report.clone()));
        Ok(())
    }
    fn on_json_document(&mut self, document: &Json) -> Result<(), String> {
        self.items.push(ContractItem::Doc(document.clone()));
        Ok(())
    }
    fn on_pause(&mut self, pause: &Json) -> Result<(), String> {
        self.items.push(ContractItem::Pause(pause.clone()));
        Ok(())
    }
    fn on_diagnostic(&mut self, level: &str, message: &str) -> Result<(), String> {
        self.diagnostics
            .push((level.to_string(), message.to_string()));
        Ok(())
    }
}

//! Stable diagnostic code table, five-question failure diagnostics and
//! recovery-command policy (T11.133.7). **Not on the verdict path.**
//!
//! Codes are static constants (`TKM-Exxxx` for errors/outcomes and
//! `TKM-Oxxxx` for obstruction classes). They are never generated from
//! randomness, clocks or hashes. The table is the single deterministic mapping
//! between error classes, outcome classes, obstruction classes and stable
//! diagnostic codes; capabilities and help expose it verbatim.

use std::collections::BTreeMap;

use crate::tools::json::Json;

pub const DIAGNOSTIC_CODES_SCHEMA: &str = "tekmerion.diagnostic-codes/1";
pub const DIAGNOSTIC_TABLE_VERSION: &str = "1.0.0";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DiagnosticCode {
    pub code: &'static str,
    pub id: &'static str,
    pub category: &'static str,
    pub error_class: Option<&'static str>,
    pub outcome_class: Option<&'static str>,
    pub obstruction_class: Option<&'static str>,
    pub summary: &'static str,
}

/// Deterministic code table, sorted by `code`.
pub const CODES: &[DiagnosticCode] = &[
    // --- outcome classes ---
    DiagnosticCode {
        code: "TKM-O0001",
        id: "outcome.verified",
        category: "outcome",
        error_class: None,
        outcome_class: Some("VERIFIED"),
        obstruction_class: None,
        summary: "Target checked by the declared native authority with every required obligation discharged.",
    },
    DiagnosticCode {
        code: "TKM-O0002",
        id: "outcome.conditional",
        category: "outcome",
        error_class: None,
        outcome_class: Some("CONDITIONAL"),
        obstruction_class: None,
        summary: "Reserved outcome class: documented, producible=false, never fabricated by the engine.",
    },
    DiagnosticCode {
        code: "TKM-O0003",
        id: "outcome.disproved",
        category: "outcome",
        error_class: None,
        outcome_class: Some("DISPROVED"),
        obstruction_class: None,
        summary: "Validated refutation/refusal record; a rejected certificate is never mapped here.",
    },
    DiagnosticCode {
        code: "TKM-O0004",
        id: "outcome.inconclusive",
        category: "outcome",
        error_class: None,
        outcome_class: Some("INCONCLUSIVE"),
        obstruction_class: None,
        summary: "No authoritative result was established; no mathematical disproof is implied.",
    },
    DiagnosticCode {
        code: "TKM-O0005",
        id: "outcome.unsupported",
        category: "outcome",
        error_class: None,
        outcome_class: Some("UNSUPPORTED"),
        obstruction_class: None,
        summary: "Target or operation is outside the supported native surface; no verdict is issued.",
    },
    DiagnosticCode {
        code: "TKM-O0006",
        id: "outcome.resource-exhausted",
        category: "outcome",
        error_class: None,
        outcome_class: Some("RESOURCE_EXHAUSTED"),
        obstruction_class: None,
        summary: "An explicit timeout, memory or CPU budget stopped the run before a result was established.",
    },
    DiagnosticCode {
        code: "TKM-O0007",
        id: "outcome.interrupted",
        category: "outcome",
        error_class: None,
        outcome_class: Some("INTERRUPTED"),
        obstruction_class: None,
        summary: "The run was interrupted by a signal or paused at a consistent boundary.",
    },
    DiagnosticCode {
        code: "TKM-O0008",
        id: "outcome.invalid-evidence",
        category: "outcome",
        error_class: None,
        outcome_class: Some("INVALID_EVIDENCE"),
        obstruction_class: None,
        summary: "Evidence/certificate rejected, stale or failing integrity validation; not a mathematical disproof.",
    },
    DiagnosticCode {
        code: "TKM-O0009",
        id: "outcome.invalid-input",
        category: "outcome",
        error_class: None,
        outcome_class: Some("INVALID_INPUT"),
        obstruction_class: None,
        summary: "Request, target or option combination was invalid, unknown or not found; no verification was attempted.",
    },
    DiagnosticCode {
        code: "TKM-O0010",
        id: "outcome.internal-error",
        category: "outcome",
        error_class: None,
        outcome_class: Some("INTERNAL_ERROR"),
        obstruction_class: None,
        summary: "Internal failure prevented an authoritative result; no mathematical conclusion is implied.",
    },
    DiagnosticCode {
        code: "TKM-O0011",
        id: "outcome.reused",
        category: "outcome",
        error_class: None,
        outcome_class: Some("REUSED"),
        obstruction_class: None,
        summary: "Evidence carried forward from a prior independently checked run; no checker executed this run; not acceptable for admission, sealed captures, reserve runs or the census.",
    },
    // --- error classes ---
    DiagnosticCode {
        code: "TKM-E0101",
        id: "error.invalid-input",
        category: "error",
        error_class: Some("invalid-input"),
        outcome_class: Some("INVALID_INPUT"),
        obstruction_class: None,
        summary: "Invalid, missing or conflicting CLI input; nothing was verified.",
    },
    DiagnosticCode {
        code: "TKM-E0102",
        id: "error.not-found",
        category: "error",
        error_class: Some("not-found"),
        outcome_class: Some("INVALID_INPUT"),
        obstruction_class: None,
        summary: "A requested target, schema, run or obstruction id was not found in committed data.",
    },
    DiagnosticCode {
        code: "TKM-E0103",
        id: "error.unknown-operation",
        category: "error",
        error_class: Some("unknown-operation"),
        outcome_class: Some("INVALID_INPUT"),
        obstruction_class: None,
        summary: "Unknown command or operation; never silently mapped to a supported operation.",
    },
    DiagnosticCode {
        code: "TKM-E0104",
        id: "error.refused",
        category: "error",
        error_class: Some("refused"),
        outcome_class: Some("UNSUPPORTED"),
        obstruction_class: None,
        summary: "The operation was refused by an explicit CLI policy or output constraint.",
    },
    DiagnosticCode {
        code: "TKM-E0105",
        id: "error.unsupported",
        category: "error",
        error_class: Some("unsupported"),
        outcome_class: Some("UNSUPPORTED"),
        obstruction_class: None,
        summary: "Requested option combination or facet is outside the supported native surface.",
    },
    DiagnosticCode {
        code: "TKM-E0106",
        id: "error.inconclusive",
        category: "error",
        error_class: Some("inconclusive"),
        outcome_class: Some("INCONCLUSIVE"),
        obstruction_class: None,
        summary: "The requested question could not be established from available evidence.",
    },
    DiagnosticCode {
        code: "TKM-E0107",
        id: "error.interrupted",
        category: "error",
        error_class: Some("interrupted"),
        outcome_class: Some("INTERRUPTED"),
        obstruction_class: None,
        summary: "Execution was interrupted or paused before a result was established.",
    },
    DiagnosticCode {
        code: "TKM-E0108",
        id: "error.resource-exhausted",
        category: "error",
        error_class: Some("resource-exhausted"),
        outcome_class: Some("RESOURCE_EXHAUSTED"),
        obstruction_class: None,
        summary: "An explicit budget stopped execution before a mathematical result was established.",
    },
    DiagnosticCode {
        code: "TKM-E0109",
        id: "error.internal",
        category: "error",
        error_class: Some("internal"),
        outcome_class: Some("INTERNAL_ERROR"),
        obstruction_class: None,
        summary: "Internal error prevented a result; no mathematical conclusion is implied.",
    },
    // --- specific reason codes ---
    DiagnosticCode {
        code: "TKM-E0401",
        id: "reason.resource-exhausted-timeout",
        category: "error",
        error_class: Some("resource-exhausted"),
        outcome_class: Some("RESOURCE_EXHAUSTED"),
        obstruction_class: Some("resource_exhaustion"),
        summary: "The configured time budget expired before a mathematical result was reached.",
    },
    DiagnosticCode {
        code: "TKM-E0402",
        id: "reason.resource-exhausted-memory",
        category: "error",
        error_class: Some("resource-exhausted"),
        outcome_class: Some("RESOURCE_EXHAUSTED"),
        obstruction_class: Some("resource_exhaustion"),
        summary: "The configured memory limit was exceeded before a mathematical result was reached.",
    },
    DiagnosticCode {
        code: "TKM-E0403",
        id: "reason.resource-exhausted-cpu",
        category: "error",
        error_class: Some("resource-exhausted"),
        outcome_class: Some("RESOURCE_EXHAUSTED"),
        obstruction_class: Some("resource_exhaustion"),
        summary: "The configured CPU-time limit was reached before a mathematical result was reached.",
    },
    DiagnosticCode {
        code: "TKM-E0501",
        id: "reason.certificate-refused",
        category: "error",
        error_class: None,
        outcome_class: Some("INCONCLUSIVE"),
        obstruction_class: None,
        summary: "The independent checker refused the certificate; this is an evidence defect, not a disproof.",
    },
    DiagnosticCode {
        code: "TKM-E0502",
        id: "reason.stale-evidence",
        category: "error",
        error_class: None,
        outcome_class: Some("INVALID_EVIDENCE"),
        obstruction_class: None,
        summary: "Evidence was stale or its recorded digest no longer matched; no mathematical conclusion is implied.",
    },
    DiagnosticCode {
        code: "TKM-E0503",
        id: "reason.bundle-integrity-refused",
        category: "error",
        error_class: None,
        outcome_class: Some("INVALID_EVIDENCE"),
        obstruction_class: None,
        summary: "An evidence bundle failed member integrity validation; no mathematical conclusion is implied.",
    },
    // --- obstruction classes ---
    DiagnosticCode {
        code: "TKM-O1001",
        id: "obstruction.resource_exhaustion",
        category: "obstruction",
        error_class: None,
        outcome_class: Some("RESOURCE_EXHAUSTED"),
        obstruction_class: Some("resource_exhaustion"),
        summary: "Operational resource limit withheld or stopped the work; it neither confirms nor refutes the proposition.",
    },
    DiagnosticCode {
        code: "TKM-O1002",
        id: "obstruction.mathematical_residual",
        category: "obstruction",
        error_class: None,
        outcome_class: Some("INCONCLUSIVE"),
        obstruction_class: Some("mathematical_residual"),
        summary: "A named mathematical residual remains; no disproof or theorem is implied.",
    },
    DiagnosticCode {
        code: "TKM-O1003",
        id: "obstruction.tactic_failure",
        category: "obstruction",
        error_class: None,
        outcome_class: Some("INCONCLUSIVE"),
        obstruction_class: Some("tactic_failure"),
        summary: "A generated proof script or tactic failed; the kernel authority and theorem are not refuted.",
    },
    DiagnosticCode {
        code: "TKM-O1004",
        id: "obstruction.abstraction_gap",
        category: "obstruction",
        error_class: None,
        outcome_class: Some("INCONCLUSIVE"),
        obstruction_class: Some("abstraction_gap"),
        summary: "An analysis/abstraction step was incomplete or mis-selected; not a mathematical refutation.",
    },
    DiagnosticCode {
        code: "TKM-O1005",
        id: "obstruction.semantic_gap",
        category: "obstruction",
        error_class: None,
        outcome_class: Some("UNSUPPORTED"),
        obstruction_class: Some("semantic_gap"),
        summary: "A capability or semantic lifting gap; the target was not refuted.",
    },
    DiagnosticCode {
        code: "TKM-O1006",
        id: "obstruction.assurance_refusal",
        category: "obstruction",
        error_class: None,
        outcome_class: Some("UNSUPPORTED"),
        obstruction_class: Some("assurance_refusal"),
        summary: "A policy or assurance gate refused admission; no mathematical claim follows.",
    },
    DiagnosticCode {
        code: "TKM-O1007",
        id: "obstruction.implementation_defect",
        category: "obstruction",
        error_class: None,
        outcome_class: Some("INCONCLUSIVE"),
        obstruction_class: Some("implementation_defect"),
        summary: "An implementation fault in generated or pipeline code; no mathematical refutation follows.",
    },
    DiagnosticCode {
        code: "TKM-O1008",
        id: "obstruction.representation_mismatch",
        category: "obstruction",
        error_class: None,
        outcome_class: Some("INCONCLUSIVE"),
        obstruction_class: Some("representation_mismatch"),
        summary: "A representation or ordering mismatch blocked the step; not a false theorem.",
    },
    DiagnosticCode {
        code: "TKM-O1099",
        id: "obstruction.unknown",
        category: "obstruction",
        error_class: None,
        outcome_class: Some("INCONCLUSIVE"),
        obstruction_class: None,
        summary: "No committed obstruction class is recorded; the classification is unknown rather than guessed.",
    },
];

/// All codes in deterministic sorted order (by `code`).
pub fn sorted() -> Vec<&'static DiagnosticCode> {
    let mut codes: Vec<&'static DiagnosticCode> = CODES.iter().collect();
    codes.sort_by_key(|spec| spec.code);
    codes
}

pub fn by_code(code: &str) -> Option<&'static DiagnosticCode> {
    CODES.iter().find(|spec| spec.code == code)
}

pub fn by_id(id: &str) -> Option<&'static DiagnosticCode> {
    CODES.iter().find(|spec| spec.id == id)
}

pub fn outcome_code(outcome_name: &str) -> &'static DiagnosticCode {
    let code = match outcome_name {
        "VERIFIED" => "TKM-O0001",
        "CONDITIONAL" => "TKM-O0002",
        "DISPROVED" => "TKM-O0003",
        "INCONCLUSIVE" => "TKM-O0004",
        "UNSUPPORTED" => "TKM-O0005",
        "RESOURCE_EXHAUSTED" => "TKM-O0006",
        "INTERRUPTED" => "TKM-O0007",
        "INVALID_EVIDENCE" => "TKM-O0008",
        "INVALID_INPUT" => "TKM-O0009",
        "INTERNAL_ERROR" => "TKM-O0010",
        "REUSED" => "TKM-O0011",
        _ => "TKM-O0004",
    };
    by_code(code).expect("static outcome diagnostic code")
}

pub fn error_code(class_code: &str) -> &'static DiagnosticCode {
    let code = match class_code {
        "invalid-input" => "TKM-E0101",
        "not-found" => "TKM-E0102",
        "unknown-operation" => "TKM-E0103",
        "refused" => "TKM-E0104",
        "unsupported" => "TKM-E0105",
        "inconclusive" => "TKM-E0106",
        "interrupted" => "TKM-E0107",
        "resource-exhausted" => "TKM-E0108",
        "internal" => "TKM-E0109",
        _ => "TKM-E0109",
    };
    by_code(code).expect("static error diagnostic code")
}

/// Specific reason-code mapping. Only reason/failure kinds that are recorded
/// in committed failure or completion-report data are mapped; unknown tokens
/// fall back to the class code.
pub fn specific_reason_code(
    reason_code: Option<&str>,
    failure_kind: Option<&str>,
) -> Option<&'static DiagnosticCode> {
    for candidate in [reason_code, failure_kind].into_iter().flatten() {
        let normalized = candidate.trim().to_ascii_lowercase().replace('_', "-");
        let code = match normalized.as_str() {
            "resource-exhausted-timeout" | "timeout" => "TKM-E0401",
            "resource-exhausted-memory" | "memory-limit" => "TKM-E0402",
            "resource-exhausted-cpu" | "cpu-limit" => "TKM-E0403",
            "certificate-refused" | "certificate-rejected" => "TKM-E0501",
            "stale-evidence" => "TKM-E0502",
            "bundle-integrity-refused" | "bundle-integrity-failure" => "TKM-E0503",
            _ => continue,
        };
        return by_code(code);
    }
    None
}

pub fn for_error_class(
    class_code: &str,
    reason_code: Option<&str>,
    failure_kind: Option<&str>,
) -> &'static DiagnosticCode {
    if class_code == "resource-exhausted" {
        if let Some(spec) = specific_reason_code(reason_code, failure_kind) {
            if spec.code.starts_with("TKM-E04") {
                return spec;
            }
        }
    }
    if class_code == "inconclusive" {
        if let Some(spec) = specific_reason_code(reason_code, failure_kind) {
            if spec.code.starts_with("TKM-E05") {
                return spec;
            }
        }
    }
    error_code(class_code)
}

pub fn for_outcome_class(
    outcome_name: &str,
    reason_code: Option<&str>,
    failure_kind: Option<&str>,
) -> &'static DiagnosticCode {
    if outcome_name == "RESOURCE_EXHAUSTED" {
        if let Some(spec) = specific_reason_code(reason_code, failure_kind) {
            if spec.code.starts_with("TKM-E04") {
                return spec;
            }
        }
    }
    if outcome_name == "INCONCLUSIVE"
        || outcome_name == "UNSUPPORTED"
        || outcome_name == "INVALID_EVIDENCE"
    {
        if let Some(spec) = specific_reason_code(reason_code, failure_kind) {
            if spec.code.starts_with("TKM-E05") {
                return spec;
            }
        }
    }
    outcome_code(outcome_name)
}

pub fn for_obstruction_class(class: Option<&str>) -> &'static DiagnosticCode {
    let Some(class) = class else {
        return by_code("TKM-O1099").expect("static unknown obstruction code");
    };
    let normalized = class.trim().to_ascii_lowercase().replace('-', "_");
    let code = match normalized.as_str() {
        "resource_exhaustion" | "resource_exhausted" => "TKM-O1001",
        "mathematical_residual" | "residual" | "typed_residual" => "TKM-O1002",
        "tactic_failure" | "backend_exception" => "TKM-O1003",
        "abstraction_gap" => "TKM-O1004",
        "semantic_gap" | "unsupported_semantics" | "unsupported_functionality" => "TKM-O1005",
        "assurance_refusal" | "policy_refusal" => "TKM-O1006",
        "implementation_defect" | "implementation_fault" => "TKM-O1007",
        "representation_mismatch" => "TKM-O1008",
        _ => "TKM-O1099",
    };
    by_code(code).expect("static obstruction diagnostic code")
}

pub fn code_json(spec: &DiagnosticCode) -> Json {
    let mut map = BTreeMap::new();
    map.insert("code".into(), Json::Str(spec.code.to_string()));
    map.insert("id".into(), Json::Str(spec.id.to_string()));
    map.insert("category".into(), Json::Str(spec.category.to_string()));
    map.insert(
        "error_class".into(),
        spec.error_class
            .map(|value| Json::Str(value.to_string()))
            .unwrap_or(Json::Null),
    );
    map.insert(
        "outcome_class".into(),
        spec.outcome_class
            .map(|value| Json::Str(value.to_string()))
            .unwrap_or(Json::Null),
    );
    map.insert(
        "obstruction_class".into(),
        spec.obstruction_class
            .map(|value| Json::Str(value.to_string()))
            .unwrap_or(Json::Null),
    );
    map.insert("summary".into(), Json::Str(spec.summary.to_string()));
    Json::Obj(map)
}

pub fn table_json() -> Json {
    Json::object([
        ("schema", Json::Str(DIAGNOSTIC_CODES_SCHEMA.to_string())),
        ("version", Json::Str(DIAGNOSTIC_TABLE_VERSION.to_string())),
        (
            "note",
            Json::Str(
                "Stable deterministic diagnostic codes. Codes are static constants (never random); they map error, outcome and obstruction classes to a single documented code. Five-question diagnostics accompany structured errors, explain output and completion reports."
                    .to_string(),
            ),
        ),
        ("deterministic", Json::Bool(true)),
        (
            "codes",
            Json::Arr(sorted().into_iter().map(code_json).collect()),
        ),
    ])
}

/// Location document with explicit nulls and per-field unknown reasons.
/// `known` supplies string values for any of the seven location fields;
/// `reasons` supplies a committed-data explanation for null fields.
pub const LOCATION_FIELDS: [&str; 7] = [
    "phase",
    "stage",
    "file",
    "branch",
    "dependency",
    "target",
    "operation",
];

pub fn location_document(known: &[(&str, Option<&str>)], reasons: &[(&str, &str)]) -> Json {
    let mut map = BTreeMap::new();
    let mut unknown = BTreeMap::new();
    for field in LOCATION_FIELDS {
        let value = known
            .iter()
            .find(|(key, _)| *key == field)
            .and_then(|(_, value)| *value)
            .filter(|value| !value.trim().is_empty());
        match value {
            Some(value) => {
                map.insert(field.to_string(), Json::Str(value.to_string()));
            }
            None => {
                map.insert(field.to_string(), Json::Null);
                let reason = reasons
                    .iter()
                    .find(|(key, _)| *key == field)
                    .map(|(_, reason)| *reason)
                    .unwrap_or("not recorded in committed data");
                unknown.insert(field.to_string(), Json::Str(reason.to_string()));
            }
        }
    }
    map.insert("unknown_reasons".into(), Json::Obj(unknown));
    Json::Obj(map)
}

pub fn is_safe_arg(token: &str) -> bool {
    !token.is_empty()
        && token.len() <= 256
        && token.chars().all(|ch| {
            ch.is_ascii_alphanumeric()
                || matches!(ch, '_' | '-' | '.' | '/' | ':' | '@' | '+' | '=' | ',')
        })
}

/// Human-friendly byte size using the suffixes accepted by `--memory-limit`.
pub fn format_memory_limit(bytes: u64) -> String {
    const KIB: u64 = 1024;
    const MIB: u64 = 1024 * 1024;
    const GIB: u64 = 1024 * 1024 * 1024;
    if bytes >= GIB && bytes % GIB == 0 {
        format!("{}G", bytes / GIB)
    } else if bytes >= MIB && bytes % MIB == 0 {
        format!("{}M", bytes / MIB)
    } else if bytes >= KIB && bytes % KIB == 0 {
        format!("{}K", bytes / KIB)
    } else {
        format!("{bytes}B")
    }
}

/// Human-friendly millisecond duration using the suffixes accepted by
/// `--timeout` / `--cpu-limit`.
pub fn format_duration_ms(ms: u64) -> String {
    if ms >= 1000 && ms % 1000 == 0 {
        format!("{}s", ms / 1000)
    } else {
        format!("{ms}ms")
    }
}

const GLOBAL_VALUE_FLAGS: &[&str] = &[
    "--repo",
    "--state-dir",
    "--config",
    "--profile",
    "--format",
    "--fields",
    "--detail",
    "--max-output-bytes",
    "--output",
    "--limit",
    "--cursor",
    "--color",
    "--since",
];

const GLOBAL_SWITCH_FLAGS: &[&str] = &[
    "--json",
    "--ndjson",
    "--schema",
    "--summary",
    "--artifact-ref",
    "--non-interactive",
    "--offline",
    "--reproducible",
    "--quiet",
    "--verbose",
    "--no-color",
    "--ascii",
    "--reduced-motion",
    "--explain",
];

fn is_flag(token: &str) -> bool {
    token.starts_with('-') && token.len() > 1
}

/// Per-command (value flags, switch flags). Global flags are also allowed.
fn command_flags(sub: &str) -> Option<(&'static [&'static str], &'static [&'static str])> {
    match sub {
        "verify" | "check" => Some((
            &[
                "--kind",
                "--memory-limit",
                "--timeout",
                "--cpu-limit",
                "--pause-after",
                "--stall-ms",
                "--run-id",
            ],
            &[
                "--dry-run",
                "--plan",
                "--cache-explain",
                "--notify",
                "--detach",
                "--recompute",
                "--force",
            ],
        )),
        "explain" => Some((&["--search", "--branch-dump"], &["--dependencies"])),
        "diagnostics" => Some((&["--search"], &[])),
        "deps" => Some((&[], &[])),
        "coverage" => Some((
            &[
                "--arch",
                "--family",
                "--op",
                "--status",
                "--solver",
                "--provenance",
                "--construction",
                "--search",
                "--deps",
                "--html",
                "--watch-interval-ms",
                "--watch-iterations",
            ],
            &["--rows", "--leverage", "--no-leverage", "--watch"],
        )),
        "doctor" | "capabilities" | "status" | "stats" | "diff" => Some((&[], &[])),
        "search" => Some((&[], &[])),
        "inspect" => Some((&["--kind"], &["--events", "--replay", "--no-replay"])),
        "schema" => Some((&["--schema"], &["--list"])),
        "config" => Some((&[], &[])),
        "help" => Some((&[], &[])),
        "completion" | "completions" => Some((&[], &[])),
        "bench" => Some((&["--iterations", "--fixture"], &[])),
        _ => None,
    }
}

fn take_value(tokens: &[&str], index: usize, flag: &str) -> Result<usize, String> {
    let Some(value) = tokens.get(index + 1) else {
        return Err(format!("flag {flag} requires a value"));
    };
    if is_flag(value) {
        return Err(format!("flag {flag} requires a value"));
    }
    Ok(index + 2)
}

fn handle_policy_flags(tokens: &[&str], index: usize, flag: &str) -> Result<Option<usize>, String> {
    if flag == "--jobs" || flag == "--max-attempts" {
        let Some(value) = tokens.get(index + 1) else {
            return Err(format!("flag {flag} requires a value"));
        };
        if *value != "1" {
            return Err(format!(
                "{flag} {value} is not supported: only 1 (sequential, single attempt) is allowed"
            ));
        }
        return Ok(Some(index + 2));
    }
    Ok(None)
}

/// Validate a generated recovery command against the supported CLI surface.
/// This is deliberately conservative: unknown subcommands, unsupported flags,
/// `--jobs`/`--max-attempts` values other than 1, and shell metacharacters are
/// refused so no invented command is ever emitted as valid.
pub fn validate_recovery_command(command: &str) -> Result<(), String> {
    let trimmed = command.trim();
    if trimmed.is_empty() {
        return Err("command is empty".to_string());
    }
    if trimmed.chars().any(|ch| {
        matches!(
            ch,
            '\n' | '\r' | ';' | '|' | '&' | '`' | '$' | '<' | '>' | '\'' | '"' | '\\'
        )
    }) {
        return Err("command contains shell metacharacters".to_string());
    }
    let tokens: Vec<&str> = trimmed.split_whitespace().collect();
    if tokens.first().copied() != Some("tekmerion") {
        return Err("command must start with `tekmerion`".to_string());
    }
    let mut index = 1;
    let mut sub: Option<&str> = None;
    while index < tokens.len() {
        let token = tokens[index];
        if let Some(next) = handle_policy_flags(&tokens, index, token)? {
            index = next;
            continue;
        }
        if GLOBAL_VALUE_FLAGS.contains(&token) {
            index = take_value(&tokens, index, token)?;
            continue;
        }
        if GLOBAL_SWITCH_FLAGS.contains(&token) {
            index += 1;
            continue;
        }
        if is_flag(token) {
            return Err(format!("unsupported flag {token} before subcommand"));
        }
        sub = Some(token);
        index += 1;
        break;
    }
    let Some(sub) = sub else {
        return Err("missing subcommand".to_string());
    };

    if sub == "runs" {
        let Some(action) = tokens.get(index).copied() else {
            return Err("`runs` requires a subcommand".to_string());
        };
        if ![
            "list", "inspect", "status", "wait", "events", "explain", "resume", "replay",
            "compare", "stop", "prune",
        ]
        .contains(&action)
        {
            return Err(format!("unknown runs subcommand {action}"));
        }
        let mut positionals = 0usize;
        let mut j = index + 1;
        while j < tokens.len() {
            let token = tokens[j];
            if let Some(next) = handle_policy_flags(&tokens, j, token)? {
                j = next;
                continue;
            }
            if GLOBAL_VALUE_FLAGS.contains(&token) {
                j = take_value(&tokens, j, token)?;
                continue;
            }
            if GLOBAL_SWITCH_FLAGS.contains(&token) {
                j += 1;
                continue;
            }
            if matches!(
                token,
                "--events" | "--include-events" | "--replay" | "--no-replay"
            ) {
                j += 1;
                continue;
            }
            if token == "--critical-path" {
                if !["inspect", "status", "wait", "explain"].contains(&action) {
                    return Err(format!("unsupported flag {token} for `runs {action}`"));
                }
                j += 1;
                continue;
            }
            if token == "--timeout" {
                if action != "wait" {
                    return Err(format!("unsupported flag {token} for `runs {action}`"));
                }
                j = take_value(&tokens, j, token)?;
                continue;
            }
            if matches!(token, "--retain" | "--max-bytes") {
                if action != "prune" {
                    return Err(format!("unsupported flag {token} for `runs {action}`"));
                }
                j = take_value(&tokens, j, token)?;
                continue;
            }
            if token == "--dry-run" {
                if action != "prune" {
                    return Err(format!("unsupported flag {token} for `runs {action}`"));
                }
                j += 1;
                continue;
            }
            if token == "--html" {
                if !["inspect", "replay", "resume", "stop"].contains(&action) {
                    return Err(format!("unsupported flag {token} for `runs {action}`"));
                }
                j = take_value(&tokens, j, token)?;
                continue;
            }
            if is_flag(token) {
                return Err(format!("unsupported flag {token} for `runs {action}`"));
            }
            positionals += 1;
            j += 1;
        }
        match action {
            "list" | "prune" if positionals != 0 => {
                return Err(format!("`runs {action}` takes no positional arguments"));
            }
            "compare" if positionals != 2 => {
                return Err("`runs compare` requires exactly two run ids".to_string());
            }
            "inspect" | "status" | "wait" | "events" | "explain" | "resume" | "replay" | "stop"
                if positionals != 1 =>
            {
                return Err(format!("`runs {action}` requires exactly one run id"));
            }
            _ => {}
        }
        return Ok(());
    }

    let Some((value_flags, switch_flags)) = command_flags(sub) else {
        return Err(format!("unknown subcommand {sub}"));
    };
    let mut positionals = 0usize;
    let mut j = index;
    while j < tokens.len() {
        let token = tokens[j];
        if let Some(next) = handle_policy_flags(&tokens, j, token)? {
            j = next;
            continue;
        }
        if GLOBAL_VALUE_FLAGS.contains(&token) || value_flags.contains(&token) {
            j = take_value(&tokens, j, token)?;
            continue;
        }
        if GLOBAL_SWITCH_FLAGS.contains(&token) || switch_flags.contains(&token) {
            j += 1;
            continue;
        }
        if is_flag(token) {
            return Err(format!("unsupported flag {token} for `{sub}`"));
        }
        positionals += 1;
        j += 1;
    }
    match sub {
        "verify" | "check" if positionals != 1 => {
            return Err(format!("`{sub}` requires exactly one target"));
        }
        "deps" if positionals != 1 => {
            return Err("`deps` requires exactly one target".to_string());
        }
        "search" if positionals != 1 => {
            return Err("`search` requires exactly one query".to_string());
        }
        "explain" if positionals > 1 => {
            return Err("`explain` accepts at most one obstruction id".to_string());
        }
        _ => {}
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn table_codes_and_ids_are_unique_and_sorted() {
        let mut seen_codes = std::collections::BTreeSet::new();
        let mut seen_ids = std::collections::BTreeSet::new();
        for spec in CODES {
            assert!(seen_codes.insert(spec.code), "duplicate code {}", spec.code);
            assert!(seen_ids.insert(spec.id), "duplicate id {}", spec.id);
            assert!(!spec.summary.is_empty());
        }
        let sorted = sorted();
        for pair in sorted.windows(2) {
            assert!(
                pair[0].code < pair[1].code,
                "codes not sorted at {}",
                pair[1].code
            );
        }
    }

    #[test]
    fn every_outcome_and_error_class_maps_to_a_code() {
        for name in [
            "VERIFIED",
            "CONDITIONAL",
            "DISPROVED",
            "INCONCLUSIVE",
            "UNSUPPORTED",
            "RESOURCE_EXHAUSTED",
            "INTERRUPTED",
            "INVALID_EVIDENCE",
            "INVALID_INPUT",
            "INTERNAL_ERROR",
        ] {
            let spec = outcome_code(name);
            assert_eq!(spec.outcome_class, Some(name));
        }
        for class in [
            "invalid-input",
            "not-found",
            "unknown-operation",
            "refused",
            "unsupported",
            "inconclusive",
            "interrupted",
            "resource-exhausted",
            "internal",
        ] {
            let spec = error_code(class);
            assert_eq!(spec.error_class, Some(class));
        }
        assert_eq!(
            for_outcome_class(
                "RESOURCE_EXHAUSTED",
                Some("resource-exhausted-memory"),
                None
            )
            .code,
            "TKM-E0402"
        );
        assert_eq!(
            for_outcome_class(
                "RESOURCE_EXHAUSTED",
                Some("resource-exhausted-timeout"),
                None
            )
            .code,
            "TKM-E0401"
        );
        for kind in [
            "resource_exhaustion",
            "mathematical_residual",
            "tactic_failure",
            "abstraction_gap",
            "semantic_gap",
            "assurance_refusal",
            "implementation_defect",
            "representation_mismatch",
        ] {
            assert_eq!(
                for_obstruction_class(Some(kind)).obstruction_class,
                Some(kind)
            );
        }
        assert_eq!(for_obstruction_class(None).code, "TKM-O1099");
    }

    #[test]
    fn recovery_command_policy_accepts_only_supported_forms() {
        assert!(validate_recovery_command(
            "tekmerion verify tests/fixtures/native/add_comm_8.cert --memory-limit 64M --state-dir /tmp/x"
        )
        .is_ok());
        assert!(
            validate_recovery_command("tekmerion explain 0180002735f9 --dependencies --json")
                .is_ok()
        );
        assert!(
            validate_recovery_command("tekmerion diagnostics --search resource_exhaustion").is_ok()
        );
        assert!(validate_recovery_command("tekmerion runs resume run-123").is_ok());
        assert!(
            validate_recovery_command("tekmerion runs resume run-123 --state-dir /tmp/x").is_ok()
        );
        assert!(validate_recovery_command(
            "tekmerion runs wait run-123 --timeout 5s --state-dir /tmp/x"
        )
        .is_ok());
        assert!(validate_recovery_command("tekmerion runs status run-123 --critical-path").is_ok());
        assert!(validate_recovery_command("tekmerion runs events run-123 --since 4").is_ok());
        assert!(
            validate_recovery_command("tekmerion runs explain run-123 --critical-path").is_ok()
        );
        assert!(validate_recovery_command("tekmerion runs prune --retain 4 --dry-run").is_ok());
        assert!(validate_recovery_command(
            "tekmerion verify tests/fixtures/native/add_comm_8.cert --recompute --state-dir /tmp/x"
        )
        .is_ok());
        assert!(validate_recovery_command(
            "tekmerion check tests/fixtures/native/add_comm_8.cert --force"
        )
        .is_ok());
        assert!(
            validate_recovery_command("tekmerion deps x86.bignum_madd.BIGNUM_MADD_CORRECT").is_ok()
        );
        assert!(validate_recovery_command(
            "tekmerion coverage --search x86.bignum_madd.BIGNUM_MADD_CORRECT --json"
        )
        .is_ok());
        // Unsupported/invented forms fail closed.
        assert!(validate_recovery_command("tekmerion verify x --jobs 2").is_err());
        assert!(
            validate_recovery_command("tekmerion runs resume run-123 --memory-limit 2G").is_err()
        );
        assert!(validate_recovery_command("tekmerion runs status run-123 --timeout 5s").is_err());
        assert!(
            validate_recovery_command("tekmerion runs resume run-123 --critical-path").is_err()
        );
        assert!(validate_recovery_command("tekmerion runs list extra").is_err());
        assert!(validate_recovery_command("tekmerion runs wait").is_err());
        assert!(validate_recovery_command("tekmerion frobnicate --magic").is_err());
        assert!(validate_recovery_command("rm -rf /").is_err());
        assert!(validate_recovery_command("tekmerion verify x; rm y").is_err());
    }
}

//! Native port of `tools/attempt_ledger.py` (T11.131.6c).
//!
//! Kernel attempt ledger (schema `tekmerion.kernel-attempt-ledger/v1`):
//! deterministic JSON ledger creation, attempt recording with bounded
//! failure-message excerpts, finalization and validation. **Not on the verdict
//! path.**

use std::fs;
use std::path::{Path, PathBuf};

use crate::tools::gov_util;
use crate::tools::measurement_regex::{Regex, RegexOptions};
use crate::tools::measurement_util::PValue;
use crate::tools::sealed_common::*;
use crate::tools::sha256;

pub const SCHEMA: &str = "tekmerion.kernel-attempt-ledger/v1";
pub const SWITCH_KINDS: [&str; 3] = ["default", "automatic_retry", "manual_switch"];
pub const STATUSES: [&str; 3] = ["failed", "passing", "unknown"];
pub const OUTCOMES: [&str; 4] = ["incomplete", "checked", "refused", "exhausted"];
pub const FAILURE_CLASSES: [&str; 5] = [
    "structural_signature",
    "tactic_exception",
    "adjudicator_rejection",
    "process_failure",
    "other",
];
pub const MAX_FAILURE_MESSAGE_BYTES: usize = 4096;
pub const MAX_FAILURE_MESSAGE_LINES: usize = 64;
pub const FAILURE_INFORMATION_KEYS: [&str; 5] = [
    "failure_class",
    "message_sha256",
    "message_bytes",
    "message_lines",
    "message_truncated",
];
pub const REASON_STRUCTURAL_MISMATCH: &str = "bytes_loaded-constructor-mismatch";
pub const REASON_ADJUDICATED_CHECKED: &str = "adjudicated-checked";
pub const HAND_CHOICE_KIND: &str = "exec-ctor-manual-switch";

fn default_constructor_for(arch: &str) -> Option<&'static str> {
    match arch {
        "arm" => Some("ARM_MK_EXEC_RULE"),
        "x86" => Some("X86_MK_EXEC_RULE"),
        _ => None,
    }
}

fn valid_constructor(arch: &str, constructor: &str) -> bool {
    match arch {
        "arm" => constructor == "ARM_MK_EXEC_RULE",
        "x86" => constructor == "X86_MK_EXEC_RULE" || constructor == "X86_MK_CORE_EXEC_RULE",
        _ => false,
    }
}

fn automatic_retry_constructor(arch: &str) -> Option<&'static str> {
    match arch {
        "x86" => Some("X86_MK_CORE_EXEC_RULE"),
        _ => None,
    }
}

/// Python `repr()` of a `PValue`.
pub fn pv_repr(value: Option<&PValue>) -> String {
    match value {
        None | Some(PValue::Null) => "None".to_string(),
        Some(PValue::Bool(true)) => "True".to_string(),
        Some(PValue::Bool(false)) => "False".to_string(),
        Some(PValue::Str(text)) => gov_util::py_repr(text),
        Some(PValue::Int(n)) => n.to_string(),
        Some(PValue::UInt(n)) => n.to_string(),
        Some(PValue::Float(n)) => crate::tools::measurement_util::py_float_repr(*n),
        Some(PValue::Arr(items)) => format!(
            "[{}]",
            items
                .iter()
                .map(|v| pv_repr(Some(v)))
                .collect::<Vec<_>>()
                .join(", ")
        ),
        Some(PValue::Obj(members)) => format!(
            "{{{}}}",
            members
                .iter()
                .map(|(k, v)| format!("{}: {}", gov_util::py_repr(k), pv_repr(Some(v))))
                .collect::<Vec<_>>()
                .join(", ")
        ),
    }
}

/// Python `str()` of a `PValue`.
pub fn pv_str(value: Option<&PValue>) -> String {
    match value {
        None | Some(PValue::Null) => "None".to_string(),
        Some(PValue::Bool(true)) => "True".to_string(),
        Some(PValue::Bool(false)) => "False".to_string(),
        Some(PValue::Str(text)) => text.clone(),
        other => pv_repr(other),
    }
}

fn is_int(value: Option<&PValue>) -> bool {
    matches!(value, Some(PValue::Int(_)) | Some(PValue::UInt(_)))
}

fn regex_structural() -> Regex {
    Regex::new_with(
        "can['\u{2019}]?t find .*bytes_loaded",
        RegexOptions {
            ignore_case: true,
            ..RegexOptions::default()
        },
    )
    .expect("structural regex")
}

fn regex_tactic() -> Regex {
    Regex::new_with(
        r"tactic\s*exception|tacticexception",
        RegexOptions {
            ignore_case: true,
            ..RegexOptions::default()
        },
    )
    .expect("tactic regex")
}

fn regex_process() -> Regex {
    Regex::new_with(
        r"processfailed|allocation failure|cap\.sh:.*rc=|cap fired|timeout|timed out|compile fail|link fail|launch error|exec format|segmentation fault|core dumped|out of memory|aborted",
        RegexOptions {
            ignore_case: true,
            ..RegexOptions::default()
        },
    )
    .expect("process regex")
}

fn regex_adjudicator() -> Regex {
    Regex::new_with(
        r"adjudicator[-_ ]?(?:rejected|rejection)|adjudication rejected|adjudicator rc|rejection:",
        RegexOptions {
            ignore_case: true,
            ..RegexOptions::default()
        },
    )
    .expect("adjudicator regex")
}

fn regex_failure_line() -> Regex {
    Regex::new_with(
        r"tacticexception|tactic\s*exception|processfailed|failure|failed|exception|error|refused|reject|cap(?:\.sh)?:|traceback|timeout|out of memory|abort|bytes_loaded|missing|mismatch",
        RegexOptions {
            ignore_case: true,
            ..RegexOptions::default()
        },
    )
    .expect("failure line regex")
}

pub fn is_structural_mismatch(text: &str) -> bool {
    regex_structural().is_match(text)
}

pub fn transcript_reason(text: &str, kernel_rc: i64) -> String {
    if is_structural_mismatch(text) {
        REASON_STRUCTURAL_MISMATCH.to_string()
    } else {
        format!("kernel-exit-{kernel_rc}")
    }
}

pub fn initial_status(text: &str, kernel_rc: i64) -> String {
    if is_structural_mismatch(text) || kernel_rc != 0 {
        "failed".to_string()
    } else {
        "unknown".to_string()
    }
}

pub fn count_message_lines(data: &[u8]) -> usize {
    if data.is_empty() {
        return 0;
    }
    let newlines = data.iter().filter(|&&b| b == b'\n').count();
    newlines + usize::from(!data.ends_with(b"\n"))
}

pub fn bounded_failure_message(raw_text: &str, failure_class: &str) -> (Vec<u8>, bool) {
    let lines = gov_util::splitlines_py(raw_text);
    let mut truncated = false;
    let mut selected: Vec<&str>;
    if failure_class == "structural_signature" {
        let re = regex_structural();
        selected = lines.iter().copied().filter(|l| re.is_match(l)).collect();
        if selected.is_empty() {
            let fr = regex_failure_line();
            selected = lines.iter().copied().filter(|l| fr.is_match(l)).collect();
        }
    } else {
        let fr = regex_failure_line();
        selected = lines.iter().copied().filter(|l| fr.is_match(l)).collect();
    }
    if selected.is_empty() {
        if lines.len() > MAX_FAILURE_MESSAGE_LINES {
            truncated = true;
        }
        let start = lines.len().saturating_sub(MAX_FAILURE_MESSAGE_LINES);
        selected = lines[start..].to_vec();
        if selected.is_empty() {
            return (Vec::new(), false);
        }
    } else if selected.len() > MAX_FAILURE_MESSAGE_LINES {
        selected.truncate(MAX_FAILURE_MESSAGE_LINES);
        truncated = true;
    }
    let mut joined = selected.join("\n");
    joined.push('\n');
    let mut data = joined.into_bytes();
    if data.len() > MAX_FAILURE_MESSAGE_BYTES {
        data.truncate(MAX_FAILURE_MESSAGE_BYTES);
        truncated = true;
    }
    (data, truncated)
}

pub fn classify_failure(
    text: &str,
    reason: &str,
    kernel_rc: i64,
    adjudicator_rc: Option<i64>,
) -> String {
    let haystack = format!("{reason}\n{text}");
    if is_structural_mismatch(text)
        || reason.contains("bytes_loaded")
        || reason.contains("bytes-loaded")
    {
        return "structural_signature".to_string();
    }
    if regex_tactic().is_match(&haystack) {
        return "tactic_exception".to_string();
    }
    if kernel_rc != 0 || regex_process().is_match(&haystack) {
        return "process_failure".to_string();
    }
    if adjudicator_rc.map(|rc| rc != 0).unwrap_or(false) || regex_adjudicator().is_match(&haystack)
    {
        return "adjudicator_rejection".to_string();
    }
    "other".to_string()
}

pub fn build_failure_information(
    text: &str,
    reason: &str,
    kernel_rc: i64,
    adjudicator_rc: Option<i64>,
    failure_class: Option<&str>,
) -> PValue {
    let mut cls = failure_class
        .filter(|c| !c.is_empty())
        .map(|s| s.to_string())
        .unwrap_or_else(|| classify_failure(text, reason, kernel_rc, adjudicator_rc));
    if !FAILURE_CLASSES.contains(&cls.as_str()) {
        cls = "other".to_string();
    }
    let (data, truncated) = bounded_failure_message(text, &cls);
    PValue::obj(vec![
        ("failure_class", PValue::str(cls)),
        ("message_sha256", PValue::str(sha256::hex(&data))),
        ("message_bytes", PValue::int(data.len() as i64)),
        (
            "message_lines",
            PValue::int(count_message_lines(&data) as i64),
        ),
        ("message_truncated", PValue::Bool(truncated)),
    ])
}

fn is_hex64_stripped(text: &str) -> bool {
    let t = text.trim().to_ascii_lowercase();
    t.len() == 64 && t.bytes().all(|b| b.is_ascii_hexdigit())
}

pub fn validate_failure_information(
    info: Option<&PValue>,
    transcript_raw: Option<&[u8]>,
) -> Vec<String> {
    let mut problems = Vec::new();
    let Some(info) = info else {
        return vec!["failure-information-not-an-object".to_string()];
    };
    let Some(members) = info.as_obj() else {
        return vec!["failure-information-not-an-object".to_string()];
    };
    let mut keys: Vec<&str> = members.iter().map(|(k, _)| k.as_str()).collect();
    keys.sort();
    for key in keys {
        if !FAILURE_INFORMATION_KEYS.contains(&key) {
            problems.push(format!(
                "failure-information-unbounded-or-unknown-field:{key}"
            ));
        }
    }
    let failure_class = info.get("failure_class");
    let class_str = failure_class.and_then(PValue::as_str);
    if !matches!(failure_class, Some(PValue::Str(s)) if FAILURE_CLASSES.contains(&s.as_str())) {
        problems.push(format!(
            "failure-information-class:{}",
            pv_repr(failure_class)
        ));
    }
    let message_sha = info.get("message_sha256");
    let sha_ok = matches!(message_sha, Some(PValue::Str(s)) if is_hex64_stripped(s));
    if !sha_ok {
        problems.push("failure-information-message-sha256-malformed".to_string());
    }
    let message_bytes = info.get("message_bytes");
    if !is_int(message_bytes) || message_bytes.and_then(PValue::as_i64).unwrap_or(-1) < 0 {
        problems.push(format!(
            "failure-information-message-bytes:{}",
            pv_repr(message_bytes)
        ));
    } else if message_bytes.and_then(PValue::as_i64).unwrap_or(0) > MAX_FAILURE_MESSAGE_BYTES as i64
    {
        problems.push(format!(
            "failure-information-message-bytes-unbounded:{}>{}",
            message_bytes.and_then(PValue::as_i64).unwrap_or(0),
            MAX_FAILURE_MESSAGE_BYTES
        ));
    }
    let message_lines = info.get("message_lines");
    if !is_int(message_lines) || message_lines.and_then(PValue::as_i64).unwrap_or(-1) < 0 {
        problems.push(format!(
            "failure-information-message-lines:{}",
            pv_repr(message_lines)
        ));
    } else if message_lines.and_then(PValue::as_i64).unwrap_or(0) > MAX_FAILURE_MESSAGE_LINES as i64
    {
        problems.push(format!(
            "failure-information-message-lines-unbounded:{}>{}",
            message_lines.and_then(PValue::as_i64).unwrap_or(0),
            MAX_FAILURE_MESSAGE_LINES
        ));
    }
    let truncated = info.get("message_truncated");
    if !matches!(truncated, Some(PValue::Bool(_))) {
        problems.push("failure-information-message-truncated-not-a-boolean".to_string());
    }
    if let (Some(raw), Some(cls)) = (transcript_raw, class_str) {
        if FAILURE_CLASSES.contains(&cls) {
            let text = String::from_utf8_lossy(raw).into_owned();
            let (data, expected_truncated) = bounded_failure_message(&text, cls);
            let expected_sha = sha256::hex(&data);
            let expected_bytes = data.len();
            let expected_lines = count_message_lines(&data);
            if let Some(PValue::Str(recorded)) = message_sha {
                if recorded.trim().to_ascii_lowercase() != expected_sha {
                    problems.push(format!(
                        "failure-information-message-sha256-mismatch:recorded={recorded}:actual={expected_sha}"
                    ));
                }
            }
            if is_int(message_bytes) {
                let recorded = message_bytes.and_then(PValue::as_i64).unwrap_or(0);
                if recorded != expected_bytes as i64 {
                    problems.push(format!(
                        "failure-information-message-bytes-mismatch:recorded={recorded}:actual={expected_bytes}"
                    ));
                }
            }
            if is_int(message_lines) {
                let recorded = message_lines.and_then(PValue::as_i64).unwrap_or(0);
                if recorded != expected_lines as i64 {
                    problems.push(format!(
                        "failure-information-message-lines-mismatch:recorded={recorded}:actual={expected_lines}"
                    ));
                }
            }
            if let Some(PValue::Bool(recorded)) = truncated {
                if *recorded != expected_truncated {
                    problems.push(format!(
                        "failure-information-message-truncated-mismatch:recorded={}:actual={}",
                        if *recorded { "True" } else { "False" },
                        if expected_truncated { "True" } else { "False" }
                    ));
                }
            }
        }
    }
    problems
}

fn validate_budget_value(value: i64) -> Result<i64, String> {
    if value < 1 {
        return Err(format!("invalid-attempt-budget:{value}"));
    }
    Ok(value)
}

pub struct SwitchFields {
    pub switch_kind: String,
    pub switch_reason: String,
    pub automatic_retry: bool,
    pub manual_switch: bool,
    pub hand_choice: bool,
    pub hand_choice_kind: String,
}

pub fn classify_switch(
    arch: &str,
    default_constructor: &str,
    constructor: &str,
    switch_kind: Option<&str>,
    explicit_constructor: bool,
    hand_choice: Option<bool>,
) -> Result<SwitchFields, String> {
    let Some(expected_default) = default_constructor_for(arch) else {
        return Err(format!("unsupported-arch:{arch}"));
    };
    if default_constructor != expected_default {
        return Err(format!(
            "default-constructor-mismatch:{default_constructor}:expected={expected_default}"
        ));
    }
    if !valid_constructor(arch, constructor) {
        return Err(format!("invalid-constructor-for-{arch}:{constructor}"));
    }
    let mut kind = switch_kind.map(|s| s.to_string());
    if kind.is_none() {
        kind = Some(if constructor != default_constructor {
            if explicit_constructor {
                "manual_switch".to_string()
            } else {
                "automatic_retry".to_string()
            }
        } else {
            "default".to_string()
        });
    }
    let kind = kind.unwrap();
    if !SWITCH_KINDS.contains(&kind.as_str()) {
        return Err(format!("invalid-switch-kind:{kind}"));
    }
    if kind == "automatic_retry" {
        let expected = automatic_retry_constructor(arch);
        if expected.is_none() || expected != Some(constructor) {
            return Err(format!(
                "automatic-retry-constructor:{constructor}:expected={}",
                expected.unwrap_or("None")
            ));
        }
        if constructor == default_constructor {
            return Err("automatic-retry-constructor-is-default".to_string());
        }
        if explicit_constructor {
            return Err("automatic-retry-cannot-be-explicit".to_string());
        }
        if hand_choice == Some(true) {
            return Err("automatic-retry-is-not-a-hand-choice".to_string());
        }
        return Ok(SwitchFields {
            switch_kind: "automatic_retry".to_string(),
            switch_reason: "automatic-retry-after-bytes_loaded-constructor-mismatch".to_string(),
            automatic_retry: true,
            manual_switch: false,
            hand_choice: false,
            hand_choice_kind: String::new(),
        });
    }
    if kind == "manual_switch" {
        if constructor == default_constructor {
            return Err("manual-switch-constructor-is-default".to_string());
        }
        if !explicit_constructor {
            return Err("manual-switch-must-be-explicit".to_string());
        }
        if hand_choice == Some(false) {
            return Err("manual-switch-without-hand-choice".to_string());
        }
        return Ok(SwitchFields {
            switch_kind: "manual_switch".to_string(),
            switch_reason: "manual-explicit-override".to_string(),
            automatic_retry: false,
            manual_switch: true,
            hand_choice: true,
            hand_choice_kind: HAND_CHOICE_KIND.to_string(),
        });
    }
    if constructor != default_constructor {
        return Err(format!(
            "default-constructor-mismatch:{constructor}:expected={default_constructor}"
        ));
    }
    if hand_choice == Some(true) {
        return Err("hand-choice-without-manual-switch".to_string());
    }
    Ok(SwitchFields {
        switch_kind: "default".to_string(),
        switch_reason: if explicit_constructor {
            "explicit-default".to_string()
        } else {
            "default".to_string()
        },
        automatic_retry: false,
        manual_switch: false,
        hand_choice: false,
        hand_choice_kind: String::new(),
    })
}

fn write_ledger(path: &Path, ledger: &PValue) -> Result<(), String> {
    let absolute = gov_util::abspath(path);
    let directory = absolute
        .parent()
        .map(Path::to_path_buf)
        .unwrap_or_else(|| PathBuf::from("."));
    fs::create_dir_all(&directory).map_err(|e| format!("{}: {e}", directory.display()))?;
    let text = json_indent2_sorted(ledger);
    let tmp = directory.join(format!(
        ".attempt-ledger-{}-{}.tmp",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0)
    ));
    fs::write(&tmp, text.as_bytes()).map_err(|e| e.to_string())?;
    match fs::rename(&tmp, path) {
        Ok(()) => Ok(()),
        Err(e) => {
            let _ = fs::remove_file(&tmp);
            Err(e.to_string())
        }
    }
}

fn ledger_error_from_load(path: &Path) -> Result<PValue, String> {
    let bytes = fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let doc = crate::tools::json::parse_exact(&bytes)?;
    let pv = PValue::from_json(&doc);
    if pv.as_obj().is_none() {
        return Err("ledger-not-an-object".to_string());
    }
    Ok(pv)
}

fn load_ledger(path: &Path) -> Result<PValue, String> {
    ledger_error_from_load(path)
}

fn new_ledger(
    task: &str,
    arch: &str,
    default_constructor: &str,
    attempt_budget: Option<i64>,
) -> Result<PValue, String> {
    let Some(expected) = default_constructor_for(arch) else {
        return Err(format!("unsupported-arch:{arch}"));
    };
    if default_constructor != expected {
        return Err(format!(
            "default-constructor-mismatch:{default_constructor}:expected={expected}"
        ));
    }
    let mut members = vec![
        ("schema", PValue::str(SCHEMA)),
        ("task", PValue::str(task)),
        ("arch", PValue::str(arch)),
        ("default_constructor", PValue::str(default_constructor)),
        ("attempts", PValue::arr(Vec::new())),
        ("final_attempt_index", PValue::int(0)),
        ("outcome", PValue::str("incomplete")),
        ("hand_choice_count", PValue::int(0)),
        ("hand_choices", PValue::arr(Vec::new())),
    ];
    if let Some(budget) = attempt_budget {
        let budget = validate_budget_value(budget)?;
        members.push(("attempt_budget", PValue::int(budget)));
    }
    Ok(PValue::obj(members))
}

pub fn init_ledger(
    ledger_path: &Path,
    task: &str,
    arch: &str,
    default_constructor: &str,
    attempt_budget: Option<i64>,
) -> Result<PValue, String> {
    if task.is_empty() {
        return Err("task-missing".to_string());
    }
    if ledger_path.is_file() {
        return Err(format!("ledger-exists:{}", ledger_path.display()));
    }
    let ledger = new_ledger(task, arch, default_constructor, attempt_budget)?;
    write_ledger(ledger_path, &ledger)?;
    Ok(ledger)
}

pub struct RecordArgs<'a> {
    pub ledger_path: &'a Path,
    pub task: &'a str,
    pub arch: &'a str,
    pub default_constructor: &'a str,
    pub constructor: &'a str,
    pub kernel_rc: i64,
    pub transcript_path: &'a str,
    pub switch_kind: Option<&'a str>,
    pub explicit_constructor: bool,
    pub adjudicator_rc: Option<i64>,
    pub reason: Option<&'a str>,
    pub status: Option<&'a str>,
    pub hand_choice: Option<bool>,
    pub attempt_budget: Option<i64>,
}

pub fn record_attempt(args: RecordArgs<'_>) -> Result<PValue, String> {
    if args.task.is_empty() {
        return Err("task-missing".to_string());
    }
    if args.transcript_path.is_empty() {
        return Err("transcript-path-missing".to_string());
    }
    let transcript = Path::new(args.transcript_path);
    if !transcript.is_file() {
        return Err(format!("transcript-missing:{}", args.transcript_path));
    }
    let raw = fs::read(transcript).map_err(|e| format!("{}: {e}", transcript.display()))?;
    let text = String::from_utf8_lossy(&raw).into_owned();
    let switch = classify_switch(
        args.arch,
        args.default_constructor,
        args.constructor,
        args.switch_kind,
        args.explicit_constructor,
        args.hand_choice,
    )?;
    let mut ledger = if args.ledger_path.is_file() {
        let ledger = load_ledger(args.ledger_path)?;
        let schema = ledger.get("schema");
        if schema.and_then(PValue::as_str) != Some(SCHEMA) {
            return Err(format!(
                "ledger-schema-mismatch:{}:expected={SCHEMA}",
                pv_repr(schema)
            ));
        }
        let ledger_task = ledger.get("task");
        if ledger_task.and_then(PValue::as_str) != Some(args.task) {
            return Err(format!(
                "ledger-task-mismatch:{}:{}",
                pv_repr(ledger_task),
                gov_util::py_repr(args.task)
            ));
        }
        let ledger_arch = ledger.get("arch");
        if ledger_arch.and_then(PValue::as_str) != Some(args.arch) {
            return Err(format!(
                "ledger-arch-mismatch:{}:{}",
                pv_repr(ledger_arch),
                gov_util::py_repr(args.arch)
            ));
        }
        let ledger_default = ledger.get("default_constructor");
        if ledger_default.and_then(PValue::as_str) != Some(args.default_constructor) {
            return Err(format!(
                "ledger-default-constructor-mismatch:{}:{}",
                pv_repr(ledger_default),
                gov_util::py_repr(args.default_constructor)
            ));
        }
        ledger
    } else {
        new_ledger(
            args.task,
            args.arch,
            args.default_constructor,
            args.attempt_budget,
        )?
    };
    let mut attempts = match ledger.get("attempts") {
        Some(PValue::Arr(items)) => items.clone(),
        None => Vec::new(),
        _ => return Err("ledger-attempts-not-a-list".to_string()),
    };
    if let Some(budget) = args.attempt_budget {
        let budget = validate_budget_value(budget)?;
        match ledger.get("attempt_budget") {
            None | Some(PValue::Null) => {
                if !attempts.is_empty() {
                    return Err("attempt-budget-missing-on-existing-ledger".to_string());
                }
                ledger.set("attempt_budget", PValue::int(budget));
            }
            Some(existing) => {
                let existing_val = existing
                    .as_i64()
                    .ok_or_else(|| format!("invalid-attempt-budget:{}", pv_repr(Some(existing))))?;
                let existing_val = validate_budget_value(existing_val)?;
                if existing_val != budget {
                    return Err(format!(
                        "attempt-budget-mismatch:ledger={existing_val}:requested={budget}"
                    ));
                }
            }
        }
    }
    if ledger.get("outcome").and_then(PValue::as_str) == Some("exhausted") {
        return Err("attempt-after-budget-exhaustion".to_string());
    }
    if let Some(effective_raw) = ledger.get("attempt_budget") {
        if !effective_raw.is_null() {
            let effective = effective_raw.as_i64().ok_or_else(|| {
                format!("invalid-attempt-budget:{}", pv_repr(Some(effective_raw)))
            })?;
            let effective = validate_budget_value(effective)?;
            if effective < (attempts.len() + 1) as i64 {
                return Err(format!(
                    "attempt-budget-exhausted:attempt={}:budget={effective}",
                    attempts.len() + 1
                ));
            }
        }
    }
    let attempt_index = attempts.len() + 1;
    if switch.automatic_retry {
        if attempt_index < 2 {
            return Err("automatic-retry-without-prior-attempt".to_string());
        }
        let previous = attempts
            .last()
            .and_then(PValue::as_obj)
            .map(|m| PValue::Obj(m.to_vec()))
            .unwrap_or(PValue::Null);
        if previous.get("switch_kind").and_then(PValue::as_str) != Some("default") {
            return Err("automatic-retry-does-not-follow-default-attempt".to_string());
        }
        if previous.get("reason").and_then(PValue::as_str) != Some(REASON_STRUCTURAL_MISMATCH) {
            return Err(format!(
                "automatic-retry-without-structural-mismatch:{}",
                pv_repr(previous.get("reason"))
            ));
        }
        if previous.get("status").and_then(PValue::as_str) != Some("failed") {
            return Err("automatic-retry-after-nonfailed-attempt".to_string());
        }
    }
    if attempt_index > 1 && switch.switch_kind == "default" {
        return Err("retry-attempt-must-be-classified-as-switch".to_string());
    }
    let reason = match args.reason {
        Some(r) if !r.is_empty() => r.to_string(),
        _ => transcript_reason(&text, args.kernel_rc),
    };
    let status = match args.status {
        Some(s) if !s.is_empty() => s.to_string(),
        _ => initial_status(&text, args.kernel_rc),
    };
    if !STATUSES.contains(&status.as_str()) {
        return Err(format!("invalid-status:{status}"));
    }
    let mut attempt = PValue::obj(vec![
        ("attempt_index", PValue::int(attempt_index as i64)),
        ("constructor", PValue::str(args.constructor)),
        ("default_constructor", PValue::str(args.default_constructor)),
        (
            "explicit_constructor",
            PValue::Bool(args.explicit_constructor),
        ),
        ("switch_kind", PValue::str(switch.switch_kind)),
        ("switch_reason", PValue::str(switch.switch_reason)),
        ("automatic_retry", PValue::Bool(switch.automatic_retry)),
        ("manual_switch", PValue::Bool(switch.manual_switch)),
        ("hand_choice", PValue::Bool(switch.hand_choice)),
        ("hand_choice_kind", PValue::str(switch.hand_choice_kind)),
        ("status", PValue::str(status.clone())),
        ("kernel_rc", PValue::int(args.kernel_rc)),
        (
            "adjudicator_rc",
            args.adjudicator_rc.map(PValue::int).unwrap_or(PValue::Null),
        ),
        ("reason", PValue::str(reason.clone())),
        ("transcript", PValue::str(args.transcript_path)),
        ("transcript_sha256", PValue::str(sha256::hex(&raw))),
        ("transcript_bytes", PValue::int(raw.len() as i64)),
        ("transcript_retained", PValue::Bool(true)),
    ]);
    if status == "failed" {
        let info =
            build_failure_information(&text, &reason, args.kernel_rc, args.adjudicator_rc, None);
        attempt.set("failure_information", info);
    }
    attempts.push(attempt);
    let hand_count = attempts
        .iter()
        .filter(|item| item.get("manual_switch").and_then(PValue::as_bool) == Some(true))
        .count();
    let hand_choices: Vec<PValue> = attempts
        .iter()
        .filter(|item| item.get("manual_switch").and_then(PValue::as_bool) == Some(true))
        .map(|item| {
            let kind = item
                .get("hand_choice_kind")
                .and_then(PValue::as_str)
                .filter(|s| !s.is_empty())
                .unwrap_or(HAND_CHOICE_KIND);
            let constructor = pv_str(item.get("constructor"));
            let default_ctor = pv_str(item.get("default_constructor"));
            PValue::obj(vec![
                (
                    "attempt_index",
                    item.get("attempt_index").cloned().unwrap_or(PValue::Null),
                ),
                ("kind", PValue::str(kind)),
                (
                    "choice",
                    PValue::str(format!(
                        "execution constructor {constructor} chosen manually instead of default {default_ctor}"
                    )),
                ),
                (
                    "evidence",
                    PValue::str(item.get("transcript").and_then(PValue::as_str).unwrap_or("")),
                ),
            ])
        })
        .collect();
    ledger.set("attempts", PValue::arr(attempts.clone()));
    ledger.set("final_attempt_index", PValue::int(attempts.len() as i64));
    ledger.set("hand_choice_count", PValue::int(hand_count as i64));
    ledger.set("hand_choices", PValue::arr(hand_choices));
    write_ledger(args.ledger_path, &ledger)?;
    Ok(ledger)
}

fn resolve_transcript_path(ledger_path: &Path, base_dir: Option<&Path>, path: &str) -> PathBuf {
    let p = Path::new(path);
    if p.is_absolute() {
        return p.to_path_buf();
    }
    let root = if let Some(base) = base_dir {
        base.to_path_buf()
    } else {
        let absolute = gov_util::abspath(ledger_path);
        absolute
            .parent()
            .map(Path::to_path_buf)
            .unwrap_or_else(|| PathBuf::from("."))
    };
    root.join(p)
}

pub struct FinalizeArgs<'a> {
    pub ledger_path: &'a Path,
    pub attempt_index: Option<i64>,
    pub outcome: &'a str,
    pub status: Option<&'a str>,
    pub reason: Option<&'a str>,
    pub adjudicator_rc: Option<i64>,
    pub kernel_rc: Option<i64>,
}

pub fn finalize_attempt(args: FinalizeArgs<'_>) -> Result<PValue, String> {
    if !["checked", "refused", "exhausted"].contains(&args.outcome) {
        return Err(format!("invalid-final-outcome:{}", args.outcome));
    }
    let mut ledger = load_ledger(args.ledger_path)?;
    let mut attempts = match ledger.get("attempts") {
        Some(PValue::Arr(items)) if !items.is_empty() => items.clone(),
        _ => return Err("ledger-has-no-attempts".to_string()),
    };
    let target_index = args.attempt_index.unwrap_or(attempts.len() as i64);
    let matches: Vec<usize> = attempts
        .iter()
        .enumerate()
        .filter(|(_, item)| {
            item.get("attempt_index").and_then(PValue::as_i64) == Some(target_index)
        })
        .map(|(i, _)| i)
        .collect();
    if matches.len() != 1 {
        return Err(format!("attempt-index-not-found:{target_index}"));
    }
    let pos = matches[0];
    let mut target = attempts[pos].clone();
    let mut status = args.status.map(|s| s.to_string());
    let mut reason = args.reason.map(|s| s.to_string());
    let mut adjudicator_rc = args.adjudicator_rc;
    let mut kernel_rc = args.kernel_rc;
    if args.outcome == "checked" {
        if status.is_none() {
            status = Some("passing".to_string());
        }
        if reason.is_none() {
            reason = Some(REASON_ADJUDICATED_CHECKED.to_string());
        }
        if adjudicator_rc.is_none() {
            adjudicator_rc = Some(0);
        }
        if kernel_rc.is_none() {
            kernel_rc = target.get("kernel_rc").and_then(PValue::as_i64).or(Some(0));
        }
    } else if args.outcome == "exhausted" {
        if status.is_none() {
            status = Some("failed".to_string());
        }
        if reason.is_none() {
            reason = Some("budget-exhausted".to_string());
        }
        if let Some(kernel) = kernel_rc {
            target.set("kernel_rc", PValue::int(kernel));
        }
    } else {
        if status.is_none() {
            status = Some("failed".to_string());
        }
        if reason.is_none() {
            reason = Some("refused".to_string());
        }
        if let Some(kernel) = kernel_rc {
            target.set("kernel_rc", PValue::int(kernel));
        }
    }
    target.set("status", PValue::str(status.clone().unwrap_or_default()));
    target.set("reason", PValue::str(reason.clone().unwrap_or_default()));
    if let Some(rc) = adjudicator_rc {
        target.set("adjudicator_rc", PValue::int(rc));
    }
    if let Some(rc) = kernel_rc {
        target.set("kernel_rc", PValue::int(rc));
    }
    if (args.outcome == "refused" || args.outcome == "exhausted")
        && target.get("status").and_then(PValue::as_str) == Some("failed")
        && !matches!(target.get("failure_information"), Some(PValue::Obj(_)))
    {
        let transcript_text = target
            .get("transcript")
            .and_then(PValue::as_str)
            .filter(|s| !s.is_empty())
            .and_then(|value| {
                let resolved = resolve_transcript_path(args.ledger_path, None, value);
                if resolved.is_file() {
                    fs::read(&resolved)
                        .ok()
                        .map(|raw| String::from_utf8_lossy(&raw).into_owned())
                } else {
                    None
                }
            })
            .unwrap_or_default();
        let kernel = target
            .get("kernel_rc")
            .filter(|v| is_int(Some(v)))
            .and_then(PValue::as_i64)
            .unwrap_or(0);
        let adjudicator = target
            .get("adjudicator_rc")
            .filter(|v| is_int(Some(v)))
            .and_then(PValue::as_i64);
        let info = build_failure_information(
            &transcript_text,
            target.get("reason").and_then(PValue::as_str).unwrap_or(""),
            kernel,
            adjudicator,
            None,
        );
        target.set("failure_information", info);
    }
    attempts[pos] = target;
    ledger.set("attempts", PValue::arr(attempts));
    ledger.set("final_attempt_index", PValue::int(target_index));
    ledger.set("outcome", PValue::str(args.outcome));
    write_ledger(args.ledger_path, &ledger)?;
    Ok(ledger)
}

pub fn validate_ledger_data(
    ledger: &PValue,
    ledger_path: &Path,
    base_dir: Option<&Path>,
    require_transcripts: bool,
    expected_outcome: Option<&str>,
    require_failure_information: bool,
) -> Vec<String> {
    let mut problems = Vec::new();
    if ledger.as_obj().is_none() {
        return vec!["ledger-not-an-object".to_string()];
    }
    if ledger.get("schema").and_then(PValue::as_str) != Some(SCHEMA) {
        problems.push(format!("schema:{}", pv_repr(ledger.get("schema"))));
    }
    let task = ledger
        .get("task")
        .and_then(PValue::as_str)
        .unwrap_or("")
        .trim()
        .to_string();
    if task.is_empty() {
        problems.push("task-missing".to_string());
    }
    let arch = ledger
        .get("arch")
        .and_then(PValue::as_str)
        .unwrap_or("")
        .trim()
        .to_string();
    if default_constructor_for(&arch).is_none() {
        problems.push(format!("arch:{}", gov_util::py_repr(&arch)));
        return problems;
    }
    let default_constructor = ledger
        .get("default_constructor")
        .and_then(PValue::as_str)
        .unwrap_or("")
        .trim()
        .to_string();
    let expected_default = default_constructor_for(&arch).unwrap();
    if default_constructor != expected_default {
        problems.push(format!(
            "default-constructor:{}:expected={expected_default}",
            gov_util::py_repr(&default_constructor)
        ));
    }
    let attempts = match ledger.get("attempts") {
        Some(PValue::Arr(items)) if !items.is_empty() => items.clone(),
        _ => {
            problems.push("attempts-missing-or-empty".to_string());
            return problems;
        }
    };
    let final_index = ledger.get("final_attempt_index");
    if !is_int(final_index) || final_index.and_then(PValue::as_i64) != Some(attempts.len() as i64) {
        problems.push(format!(
            "final-attempt-index:{}:attempt-count={}",
            pv_repr(final_index),
            attempts.len()
        ));
    }
    let outcome = ledger.get("outcome");
    let outcome_str = outcome.and_then(PValue::as_str);
    if !matches!(outcome, Some(PValue::Str(s)) if OUTCOMES.contains(&s.as_str())) {
        problems.push(format!("outcome:{}", pv_repr(outcome)));
    }
    if let Some(expected) = expected_outcome {
        if outcome_str != Some(expected) {
            problems.push(format!(
                "outcome:{}:expected={}",
                pv_repr(outcome),
                gov_util::py_repr(expected)
            ));
        }
    }
    if let Some(budget) = ledger.get("attempt_budget") {
        if !is_int(Some(budget)) || budget.as_i64().unwrap_or(0) < 1 {
            problems.push(format!("attempt-budget:{}", pv_repr(Some(budget))));
        } else if attempts.len() as i64 > budget.as_i64().unwrap_or(0) {
            problems.push(format!(
                "attempt-budget-overspend:attempts={}:budget={}",
                attempts.len(),
                budget.as_i64().unwrap_or(0)
            ));
        }
    }
    let mut manual_switch_count = 0usize;
    let hand_choices = ledger.get("hand_choices");
    for (i, attempt) in attempts.iter().enumerate() {
        let position = i + 1;
        let label = format!("attempt[{position}]");
        if attempt.as_obj().is_none() {
            problems.push(format!("{label}:not-an-object"));
            continue;
        }
        let index = attempt.get("attempt_index");
        if !is_int(index) || index.and_then(PValue::as_i64) != Some(position as i64) {
            problems.push(format!("{label}:attempt-index:{}", pv_repr(index)));
        }
        let constructor = attempt
            .get("constructor")
            .and_then(PValue::as_str)
            .unwrap_or("")
            .trim()
            .to_string();
        if !valid_constructor(&arch, &constructor) {
            problems.push(format!(
                "{label}:constructor:{}",
                gov_util::py_repr(&constructor)
            ));
        }
        if attempt
            .get("default_constructor")
            .and_then(PValue::as_str)
            .unwrap_or("")
            .trim()
            != default_constructor
        {
            problems.push(format!("{label}:default-constructor-mismatch"));
        }
        let explicit = attempt.get("explicit_constructor");
        if !matches!(explicit, Some(PValue::Bool(_))) {
            problems.push(format!("{label}:explicit-constructor-not-a-boolean"));
        }
        let switch_kind = attempt
            .get("switch_kind")
            .and_then(PValue::as_str)
            .unwrap_or("")
            .trim()
            .to_string();
        if !SWITCH_KINDS.contains(&switch_kind.as_str()) {
            problems.push(format!(
                "{label}:switch-kind:{}",
                gov_util::py_repr(&switch_kind)
            ));
        }
        let automatic = attempt.get("automatic_retry");
        let manual = attempt.get("manual_switch");
        let hand = attempt.get("hand_choice");
        for (name, value) in [
            ("automatic_retry", automatic),
            ("manual_switch", manual),
            ("hand_choice", hand),
        ] {
            if !matches!(value, Some(PValue::Bool(_))) {
                problems.push(format!("{label}:{name}-not-a-boolean"));
            }
        }
        if attempt
            .get("switch_reason")
            .and_then(PValue::as_str)
            .unwrap_or("")
            .trim()
            .is_empty()
        {
            problems.push(format!("{label}:switch-reason-missing"));
        }
        if let Some(PValue::Bool(auto)) = automatic {
            if *auto != (switch_kind == "automatic_retry") {
                problems.push(format!(
                    "{label}:automatic-retry-flag-disagrees-with-switch-kind"
                ));
            }
        }
        if let Some(PValue::Bool(man)) = manual {
            if *man != (switch_kind == "manual_switch") {
                problems.push(format!(
                    "{label}:manual-switch-flag-disagrees-with-switch-kind"
                ));
            }
        }
        if let (Some(PValue::Bool(man)), Some(PValue::Bool(h))) = (manual, hand) {
            if man != h {
                problems.push(format!("{label}:manual-switch-without-hand-choice"));
            }
        }
        let hand_kind = attempt
            .get("hand_choice_kind")
            .and_then(PValue::as_str)
            .unwrap_or("")
            .trim()
            .to_string();
        if manual.and_then(PValue::as_bool) == Some(true) {
            manual_switch_count += 1;
            if hand_kind != HAND_CHOICE_KIND {
                problems.push(format!(
                    "{label}:hand-choice-kind:{}",
                    gov_util::py_repr(&hand_kind)
                ));
            }
            if constructor == default_constructor {
                problems.push(format!("{label}:manual-switch-constructor-is-default"));
            }
            if explicit.and_then(PValue::as_bool) != Some(true) {
                problems.push(format!("{label}:manual-switch-not-explicit"));
            }
        } else if hand.and_then(PValue::as_bool) == Some(true) {
            problems.push(format!("{label}:hand-choice-without-manual-switch"));
        }
        if switch_kind == "default" {
            if constructor != default_constructor {
                problems.push(format!(
                    "{label}:default-switch-constructor:{}",
                    gov_util::py_repr(&constructor)
                ));
            }
            if position > 1 {
                problems.push(format!(
                    "{label}:retry-attempt-must-be-classified-as-switch"
                ));
            }
        }
        if switch_kind == "automatic_retry" {
            let expected = automatic_retry_constructor(&arch);
            if Some(constructor.as_str()) != expected {
                problems.push(format!(
                    "{label}:automatic-retry-constructor:{}:expected={}",
                    gov_util::py_repr(&constructor),
                    expected.unwrap_or("None")
                ));
            }
            if explicit.and_then(PValue::as_bool) != Some(false) {
                problems.push(format!("{label}:automatic-retry-must-not-be-explicit"));
            }
            if position < 2 {
                problems.push(format!("{label}:automatic-retry-without-prior-attempt"));
            } else if let Some(previous) = attempts.get(position - 2) {
                if previous.get("switch_kind").and_then(PValue::as_str) != Some("default") {
                    problems.push(format!(
                        "{label}:automatic-retry-does-not-follow-default-attempt"
                    ));
                }
                if previous.get("reason").and_then(PValue::as_str)
                    != Some(REASON_STRUCTURAL_MISMATCH)
                {
                    problems.push(format!(
                        "{label}:automatic-retry-without-structural-mismatch:{}",
                        pv_repr(previous.get("reason"))
                    ));
                }
                if previous.get("status").and_then(PValue::as_str) != Some("failed") {
                    problems.push(format!("{label}:automatic-retry-after-nonfailed-attempt"));
                }
            }
        }
        let status = attempt
            .get("status")
            .and_then(PValue::as_str)
            .unwrap_or("")
            .trim()
            .to_string();
        if !STATUSES.contains(&status.as_str()) {
            problems.push(format!("{label}:status:{}", gov_util::py_repr(&status)));
        }
        let kernel_rc = attempt.get("kernel_rc");
        if !is_int(kernel_rc) {
            problems.push(format!("{label}:kernel-rc:{}", pv_repr(kernel_rc)));
        } else if kernel_rc.and_then(PValue::as_i64) != Some(0) && status == "passing" {
            problems.push(format!("{label}:passing-attempt-with-nonzero-kernel-rc"));
        }
        let adjudicator_rc = attempt.get("adjudicator_rc");
        if !matches!(adjudicator_rc, None | Some(PValue::Null)) && !is_int(adjudicator_rc) {
            problems.push(format!(
                "{label}:adjudicator-rc:{}",
                pv_repr(adjudicator_rc)
            ));
        }
        let reason = attempt
            .get("reason")
            .and_then(PValue::as_str)
            .unwrap_or("")
            .trim()
            .to_string();
        if reason.is_empty() {
            problems.push(format!("{label}:reason-missing"));
        }
        if position < attempts.len()
            && matches!(outcome_str, Some("checked") | Some("refused"))
            && status == "passing"
        {
            problems.push(format!("{label}:earlier-attempt-marked-passing"));
        }
        let retained = attempt.get("transcript_retained");
        if !matches!(retained, Some(PValue::Bool(_))) {
            problems.push(format!("{label}:transcript-retained-not-a-boolean"));
        }
        let transcript_path = attempt
            .get("transcript")
            .and_then(PValue::as_str)
            .unwrap_or("")
            .trim()
            .to_string();
        let transcript_sha = attempt
            .get("transcript_sha256")
            .and_then(PValue::as_str)
            .unwrap_or("")
            .trim()
            .to_ascii_lowercase();
        let transcript_bytes = attempt.get("transcript_bytes");
        let mut transcript_raw: Option<Vec<u8>> = None;
        if retained.and_then(PValue::as_bool) == Some(false) {
            if require_transcripts {
                problems.push(format!(
                    "{label}:transcript-not-retained:{}",
                    if transcript_path.is_empty() {
                        "-"
                    } else {
                        &transcript_path
                    }
                ));
            }
            if !transcript_sha.is_empty() && !is_hex64_stripped(&transcript_sha) {
                problems.push(format!("{label}:transcript-sha256-malformed"));
            }
        } else {
            if transcript_path.is_empty() {
                problems.push(format!("{label}:transcript-path-missing"));
            }
            if !is_hex64_stripped(&transcript_sha) {
                problems.push(format!("{label}:transcript-sha256-malformed"));
            }
            if !is_int(transcript_bytes)
                || transcript_bytes.and_then(PValue::as_i64).unwrap_or(-1) < 0
            {
                problems.push(format!(
                    "{label}:transcript-bytes:{}",
                    pv_repr(transcript_bytes)
                ));
            }
            if require_transcripts && !transcript_path.is_empty() {
                let resolved = resolve_transcript_path(ledger_path, base_dir, &transcript_path);
                if !resolved.is_file() {
                    problems.push(format!("{label}:transcript-missing:{transcript_path}"));
                } else {
                    match fs::read(&resolved) {
                        Err(error) => {
                            problems.push(format!("{label}:transcript-unreadable:{error}"));
                        }
                        Ok(raw) => {
                            let actual_sha = sha256::hex(&raw);
                            if actual_sha != transcript_sha {
                                problems.push(format!(
                                    "{label}:transcript-sha256-mismatch:recorded={transcript_sha}:actual={actual_sha}"
                                ));
                            }
                            if is_int(transcript_bytes) {
                                let recorded =
                                    transcript_bytes.and_then(PValue::as_i64).unwrap_or(0);
                                if raw.len() as i64 != recorded {
                                    problems.push(format!(
                                        "{label}:transcript-bytes-mismatch:recorded={recorded}:actual={}",
                                        raw.len()
                                    ));
                                }
                            }
                            transcript_raw = Some(raw);
                        }
                    }
                }
            }
        }
        let failure_info = attempt.get("failure_information");
        if failure_info.is_some() && !failure_info.unwrap().is_null() {
            if status == "passing" {
                problems.push(format!("{label}:failure-information-on-passing-attempt"));
            }
            for failure_problem in
                validate_failure_information(failure_info, transcript_raw.as_deref())
            {
                problems.push(format!("{label}:{failure_problem}"));
            }
        } else if require_failure_information && status == "failed" {
            problems.push(format!("{label}:failure-information-missing"));
        }
    }
    let last = attempts
        .last()
        .and_then(PValue::as_obj)
        .map(|m| PValue::Obj(m.to_vec()))
        .unwrap_or(PValue::Null);
    if outcome_str == Some("checked") {
        if last.get("status").and_then(PValue::as_str) != Some("passing") {
            problems.push(format!(
                "final-attempt:not-passing:{}",
                pv_repr(last.get("status"))
            ));
        }
        if last.get("reason").and_then(PValue::as_str) != Some(REASON_ADJUDICATED_CHECKED) {
            problems.push(format!(
                "final-attempt:reason:{}:expected={REASON_ADJUDICATED_CHECKED}",
                pv_repr(last.get("reason"))
            ));
        }
        if last.get("adjudicator_rc").and_then(PValue::as_i64) != Some(0) {
            problems.push(format!(
                "final-attempt:adjudicator-rc:{}:expected=0",
                pv_repr(last.get("adjudicator_rc"))
            ));
        }
        if last.get("kernel_rc").and_then(PValue::as_i64) != Some(0) {
            problems.push(format!(
                "final-attempt:kernel-rc:{}:expected=0",
                pv_repr(last.get("kernel_rc"))
            ));
        }
    } else if matches!(outcome_str, Some("refused") | Some("exhausted")) {
        if last.get("status").and_then(PValue::as_str) != Some("failed") {
            problems.push(format!(
                "final-attempt:not-failed:{}",
                pv_repr(last.get("status"))
            ));
        }
    }
    let declared = ledger.get("hand_choice_count");
    if !is_int(declared) || declared.and_then(PValue::as_i64).unwrap_or(-1) < 0 {
        problems.push(format!("hand-choice-count:{}", pv_repr(declared)));
    } else if declared.and_then(PValue::as_i64) != Some(manual_switch_count as i64) {
        problems.push(format!(
            "hand-choice-count:{}:manual-switches={manual_switch_count}",
            declared.and_then(PValue::as_i64).unwrap_or(0)
        ));
    }
    match hand_choices {
        Some(PValue::Arr(items)) if items.len() == manual_switch_count => {}
        Some(PValue::Arr(items)) => problems.push(format!(
            "hand-choices-array:length={}:manual-switches={manual_switch_count}",
            items.len()
        )),
        _ => problems.push(format!(
            "hand-choices-array:length=None:manual-switches={manual_switch_count}"
        )),
    }
    problems
}

pub fn validate_ledger_file(
    ledger_path: &Path,
    base_dir: Option<&Path>,
    require_transcripts: bool,
    expected_outcome: Option<&str>,
    require_failure_information: bool,
) -> (Option<PValue>, Vec<String>) {
    if !ledger_path.is_file() {
        return (
            None,
            vec![format!("ledger-missing:{}", ledger_path.display())],
        );
    }
    let ledger = match load_ledger(ledger_path) {
        Ok(ledger) => ledger,
        Err(error) => {
            return (None, vec![format!("ledger-unreadable:{error}")]);
        }
    };
    let problems = validate_ledger_data(
        &ledger,
        ledger_path,
        base_dir,
        require_transcripts,
        expected_outcome,
        require_failure_information,
    );
    (Some(ledger), problems)
}

pub fn summary_lines(ledger: &PValue) -> Vec<String> {
    let mut lines = Vec::new();
    let attempts = ledger
        .get("attempts")
        .and_then(PValue::as_arr)
        .map(|items| items.to_vec())
        .unwrap_or_default();
    lines.push(format!(
        "attempts={} final={} outcome={} hand_choice_count={}",
        attempts.len(),
        pv_str(ledger.get("final_attempt_index")),
        pv_str(ledger.get("outcome")),
        pv_str(ledger.get("hand_choice_count")),
    ));
    for attempt in &attempts {
        if attempt.as_obj().is_none() {
            continue;
        }
        let failure_info = attempt.get("failure_information");
        let mut failure_class = "-".to_string();
        let mut message_bytes = "-".to_string();
        let mut message_lines = "-".to_string();
        if let Some(info) = failure_info {
            if info.as_obj().is_some() {
                failure_class = info
                    .get("failure_class")
                    .and_then(PValue::as_str)
                    .filter(|s| !s.is_empty())
                    .unwrap_or("-")
                    .to_string();
                message_bytes = pv_str(info.get("message_bytes"));
                message_lines = pv_str(info.get("message_lines"));
            }
        }
        lines.push(format!(
            "attempt {} constructor={} rc={} adjudicator_rc={} status={} reason={} switch_kind={} automatic_retry={} manual_switch={} hand_choice={} transcript={} sha256={} failure_class={} message_bytes={} message_lines={}",
            pv_str(attempt.get("attempt_index")),
            pv_str(attempt.get("constructor")),
            pv_str(attempt.get("kernel_rc")),
            pv_str(attempt.get("adjudicator_rc")),
            pv_str(attempt.get("status")),
            pv_str(attempt.get("reason")),
            pv_str(attempt.get("switch_kind")),
            pv_str(attempt.get("automatic_retry")),
            pv_str(attempt.get("manual_switch")),
            pv_str(attempt.get("hand_choice")),
            pv_str(attempt.get("transcript")),
            pv_str(attempt.get("transcript_sha256")),
            failure_class,
            message_bytes,
            message_lines,
        ));
    }
    lines
}

// ---------------------------------------------------------------------------
// CLI
// ---------------------------------------------------------------------------

struct ParsedCommand {
    command: String,
    values: std::collections::BTreeMap<String, String>,
    flags: std::collections::BTreeSet<String>,
}

fn parse_cli(argv: &[String]) -> Result<ParsedCommand, String> {
    if argv.is_empty() {
        return Err("the following arguments are required: command".to_string());
    }
    let command = argv[0].clone();
    if !["init", "record", "finalize", "validate", "summary"].contains(&command.as_str()) {
        return Err(format!(
            "argument command: invalid choice: {} (choose from 'finalize', 'init', 'record', 'summary', 'validate')",
            gov_util::py_repr(&command)
        ));
    }
    let mut values = std::collections::BTreeMap::new();
    let mut flags = std::collections::BTreeSet::new();
    let mut i = 1usize;
    while i < argv.len() {
        let token = &argv[i];
        if !token.starts_with("--") {
            return Err(format!("unrecognized arguments: {token}"));
        }
        let body = &token[2..];
        let (name, inline) = match body.split_once('=') {
            Some((n, v)) => (n.to_string(), Some(v.to_string())),
            None => (body.to_string(), None),
        };
        let flag_only = match command.as_str() {
            "init" => false,
            "record" => name == "explicit-constructor",
            "finalize" => {
                name == "allow-missing-transcript" || name == "require-failure-information"
            }
            "validate" => {
                name == "allow-missing-transcript" || name == "require-failure-information"
            }
            "summary" => false,
            _ => false,
        };
        let known: &[&str] = match command.as_str() {
            "init" => &[
                "ledger",
                "task",
                "arch",
                "default-constructor",
                "attempt-budget",
            ],
            "record" => &[
                "ledger",
                "task",
                "arch",
                "default-constructor",
                "constructor",
                "switch-kind",
                "explicit-constructor",
                "kernel-rc",
                "adjudicator-rc",
                "reason",
                "status",
                "transcript",
                "attempt-budget",
            ],
            "finalize" => &[
                "ledger",
                "attempt-index",
                "outcome",
                "status",
                "reason",
                "adjudicator-rc",
                "kernel-rc",
                "allow-missing-transcript",
                "require-failure-information",
            ],
            "validate" => &[
                "ledger",
                "base-dir",
                "allow-missing-transcript",
                "expect-outcome",
                "require-failure-information",
            ],
            "summary" => &["ledger"],
            _ => &[],
        };
        if !known.contains(&name.as_str()) {
            return Err(format!("unrecognized arguments: {token}"));
        }
        if flag_only {
            if inline.is_some() {
                return Err(format!("argument --{name}: ignored explicit argument"));
            }
            flags.insert(name);
            i += 1;
            continue;
        }
        let value = match inline {
            Some(v) => v,
            None => {
                i += 1;
                let Some(v) = argv.get(i) else {
                    return Err(format!("argument --{name}: expected one argument"));
                };
                v.clone()
            }
        };
        if values.insert(name.clone(), value).is_some() {
            return Err(format!("argument --{name}: given more than once"));
        }
        i += 1;
    }
    Ok(ParsedCommand {
        command,
        values,
        flags,
    })
}

fn required<'a>(parsed: &'a ParsedCommand, name: &str) -> Result<&'a str, String> {
    parsed
        .values
        .get(name)
        .map(String::as_str)
        .ok_or_else(|| format!("the following arguments are required: --{name}"))
}

fn optional<'a>(parsed: &'a ParsedCommand, name: &str) -> Option<&'a str> {
    parsed.values.get(name).map(String::as_str)
}

fn parse_opt_i64(parsed: &ParsedCommand, name: &str) -> Result<Option<i64>, String> {
    match parsed.values.get(name) {
        None => Ok(None),
        Some(text) => text.parse::<i64>().map(Some).map_err(|_| {
            format!(
                "argument --{name}: invalid int value: {}",
                gov_util::py_repr(text)
            )
        }),
    }
}

fn parse_choices(
    parsed: &ParsedCommand,
    name: &str,
    choices: &[&str],
    required: bool,
) -> Result<Option<String>, String> {
    match parsed.values.get(name) {
        None if required => Err(format!("the following arguments are required: --{name}")),
        None => Ok(None),
        Some(value) => {
            if choices.contains(&value.as_str()) {
                Ok(Some(value.clone()))
            } else {
                let list = choices
                    .iter()
                    .map(|c| gov_util::py_repr(c))
                    .collect::<Vec<_>>()
                    .join(", ");
                Err(format!(
                    "argument --{name}: invalid choice: {} (choose from {list})",
                    gov_util::py_repr(value)
                ))
            }
        }
    }
}

fn cmd_init(parsed: &ParsedCommand) -> i32 {
    let ledger_path = match required(parsed, "ledger") {
        Ok(v) => PathBuf::from(v),
        Err(e) => {
            eprintln!("attempt_ledger: error: {e}");
            return 2;
        }
    };
    let task = match required(parsed, "task") {
        Ok(v) => v,
        Err(e) => {
            eprintln!("attempt_ledger: error: {e}");
            return 2;
        }
    };
    let arch = match parse_choices(parsed, "arch", &["arm", "x86"], true) {
        Ok(Some(v)) => v,
        Ok(None) => unreachable!(),
        Err(e) => {
            eprintln!("attempt_ledger: error: {e}");
            return 2;
        }
    };
    let default_constructor = match required(parsed, "default-constructor") {
        Ok(v) => v,
        Err(e) => {
            eprintln!("attempt_ledger: error: {e}");
            return 2;
        }
    };
    let budget = match parse_opt_i64(parsed, "attempt-budget") {
        Ok(v) => v,
        Err(e) => {
            eprintln!("attempt_ledger: error: {e}");
            return 2;
        }
    };
    match init_ledger(&ledger_path, task, &arch, default_constructor, budget) {
        Ok(ledger) => {
            println!(
                "attempts=0 final={} outcome={} hand_choice_count={} attempt_budget={}",
                pv_str(ledger.get("final_attempt_index")),
                pv_str(ledger.get("outcome")),
                pv_str(ledger.get("hand_choice_count")),
                ledger
                    .get("attempt_budget")
                    .map(|v| pv_str(Some(v)))
                    .unwrap_or_else(|| "-".to_string()),
            );
            0
        }
        Err(error) => {
            eprintln!("attempt_ledger: REFUSED: {error}");
            1
        }
    }
}

fn cmd_record(parsed: &ParsedCommand) -> i32 {
    let ledger_path = match required(parsed, "ledger") {
        Ok(v) => PathBuf::from(v),
        Err(e) => {
            eprintln!("attempt_ledger: error: {e}");
            return 2;
        }
    };
    let task = match required(parsed, "task") {
        Ok(v) => v,
        Err(e) => {
            eprintln!("attempt_ledger: error: {e}");
            return 2;
        }
    };
    let arch = match parse_choices(parsed, "arch", &["arm", "x86"], true) {
        Ok(Some(v)) => v,
        Ok(None) => unreachable!(),
        Err(e) => {
            eprintln!("attempt_ledger: error: {e}");
            return 2;
        }
    };
    let default_constructor = match required(parsed, "default-constructor") {
        Ok(v) => v,
        Err(e) => {
            eprintln!("attempt_ledger: error: {e}");
            return 2;
        }
    };
    let constructor = match required(parsed, "constructor") {
        Ok(v) => v,
        Err(e) => {
            eprintln!("attempt_ledger: error: {e}");
            return 2;
        }
    };
    let switch_kind = match parse_choices(parsed, "switch-kind", &SWITCH_KINDS, false) {
        Ok(v) => v,
        Err(e) => {
            eprintln!("attempt_ledger: error: {e}");
            return 2;
        }
    };
    let kernel_rc = match parse_opt_i64(parsed, "kernel-rc") {
        Ok(Some(v)) => v,
        Ok(None) => {
            eprintln!("attempt_ledger: error: the following arguments are required: --kernel-rc");
            return 2;
        }
        Err(e) => {
            eprintln!("attempt_ledger: error: {e}");
            return 2;
        }
    };
    let adjudicator_rc = match parse_opt_i64(parsed, "adjudicator-rc") {
        Ok(v) => v,
        Err(e) => {
            eprintln!("attempt_ledger: error: {e}");
            return 2;
        }
    };
    let status = match parse_choices(parsed, "status", &STATUSES, false) {
        Ok(v) => v,
        Err(e) => {
            eprintln!("attempt_ledger: error: {e}");
            return 2;
        }
    };
    let transcript = match required(parsed, "transcript") {
        Ok(v) => v,
        Err(e) => {
            eprintln!("attempt_ledger: error: {e}");
            return 2;
        }
    };
    let budget = match parse_opt_i64(parsed, "attempt-budget") {
        Ok(v) => v,
        Err(e) => {
            eprintln!("attempt_ledger: error: {e}");
            return 2;
        }
    };
    let reason = optional(parsed, "reason").filter(|s| !s.is_empty());
    match record_attempt(RecordArgs {
        ledger_path: &ledger_path,
        task,
        arch: &arch,
        default_constructor,
        constructor,
        kernel_rc,
        transcript_path: transcript,
        switch_kind: switch_kind.as_deref(),
        explicit_constructor: parsed.flags.contains("explicit-constructor"),
        adjudicator_rc,
        reason,
        status: status.as_deref(),
        hand_choice: None,
        attempt_budget: budget,
    }) {
        Ok(ledger) => {
            for line in summary_lines(&ledger) {
                println!("{line}");
            }
            0
        }
        Err(error) => {
            eprintln!("attempt_ledger: REFUSED: {error}");
            1
        }
    }
}

fn cmd_finalize(parsed: &ParsedCommand) -> i32 {
    let ledger_path = match required(parsed, "ledger") {
        Ok(v) => PathBuf::from(v),
        Err(e) => {
            eprintln!("attempt_ledger: error: {e}");
            return 2;
        }
    };
    let attempt_index = match parse_opt_i64(parsed, "attempt-index") {
        Ok(v) => v,
        Err(e) => {
            eprintln!("attempt_ledger: error: {e}");
            return 2;
        }
    };
    let outcome = match parse_choices(
        parsed,
        "outcome",
        &["checked", "refused", "exhausted"],
        true,
    ) {
        Ok(Some(v)) => v,
        Ok(None) => unreachable!(),
        Err(e) => {
            eprintln!("attempt_ledger: error: {e}");
            return 2;
        }
    };
    let status = match parse_choices(parsed, "status", &STATUSES, false) {
        Ok(v) => v,
        Err(e) => {
            eprintln!("attempt_ledger: error: {e}");
            return 2;
        }
    };
    let adjudicator_rc = match parse_opt_i64(parsed, "adjudicator-rc") {
        Ok(v) => v,
        Err(e) => {
            eprintln!("attempt_ledger: error: {e}");
            return 2;
        }
    };
    let kernel_rc = match parse_opt_i64(parsed, "kernel-rc") {
        Ok(v) => v,
        Err(e) => {
            eprintln!("attempt_ledger: error: {e}");
            return 2;
        }
    };
    let reason = optional(parsed, "reason").filter(|s| !s.is_empty());
    let ledger = match finalize_attempt(FinalizeArgs {
        ledger_path: &ledger_path,
        attempt_index,
        outcome: &outcome,
        status: status.as_deref(),
        reason,
        adjudicator_rc,
        kernel_rc,
    }) {
        Ok(ledger) => ledger,
        Err(error) => {
            eprintln!("attempt_ledger: REFUSED: {error}");
            return 1;
        }
    };
    let (_validated, problems) = validate_ledger_file(
        &ledger_path,
        None,
        !parsed.flags.contains("allow-missing-transcript"),
        Some(&outcome),
        parsed.flags.contains("require-failure-information"),
    );
    for problem in &problems {
        eprintln!("attempt_ledger: problem: {problem}");
    }
    for line in summary_lines(&ledger) {
        println!("{line}");
    }
    if problems.is_empty() {
        0
    } else {
        1
    }
}

fn cmd_validate(parsed: &ParsedCommand) -> i32 {
    let ledger_path = match required(parsed, "ledger") {
        Ok(v) => PathBuf::from(v),
        Err(e) => {
            eprintln!("attempt_ledger: error: {e}");
            return 2;
        }
    };
    let base_dir = optional(parsed, "base-dir")
        .filter(|s| !s.is_empty())
        .map(PathBuf::from);
    let expect_outcome = match parse_choices(parsed, "expect-outcome", &OUTCOMES, false) {
        Ok(v) => v,
        Err(e) => {
            eprintln!("attempt_ledger: error: {e}");
            return 2;
        }
    };
    let expect = expect_outcome.as_deref().filter(|s| !s.is_empty());
    let (ledger, problems) = validate_ledger_file(
        &ledger_path,
        base_dir.as_deref(),
        !parsed.flags.contains("allow-missing-transcript"),
        expect,
        parsed.flags.contains("require-failure-information"),
    );
    for problem in &problems {
        eprintln!("attempt_ledger: problem: {problem}");
    }
    if let Some(ledger) = &ledger {
        for line in summary_lines(ledger) {
            println!("{line}");
        }
    }
    if !problems.is_empty() {
        println!("attempt_ledger: FAILED ({} problem(s))", problems.len());
        return 1;
    }
    println!("attempt_ledger: OK");
    0
}

fn cmd_summary(parsed: &ParsedCommand) -> i32 {
    let ledger_path = match required(parsed, "ledger") {
        Ok(v) => PathBuf::from(v),
        Err(e) => {
            eprintln!("attempt_ledger: error: {e}");
            return 2;
        }
    };
    match load_ledger(&ledger_path) {
        Ok(ledger) => {
            for line in summary_lines(&ledger) {
                println!("{line}");
            }
            0
        }
        Err(error) => {
            eprintln!("attempt_ledger: REFUSED: {error}");
            1
        }
    }
}

pub fn run_cli(argv: &[String]) -> i32 {
    if argv.iter().any(|a| a == "--help" || a == "-h") {
        println!("usage: attempt_ledger {{init,record,finalize,validate,summary}} ...");
        return 0;
    }
    let parsed = match parse_cli(argv) {
        Ok(parsed) => parsed,
        Err(error) => {
            eprintln!("attempt_ledger: error: {error}");
            return 2;
        }
    };
    match parsed.command.as_str() {
        "init" => cmd_init(&parsed),
        "record" => cmd_record(&parsed),
        "finalize" => cmd_finalize(&parsed),
        "validate" => cmd_validate(&parsed),
        "summary" => cmd_summary(&parsed),
        _ => 2,
    }
}

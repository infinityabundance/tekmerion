//! `re_adjudicate` — re-adjudicate accepted tasks and write contemporaneously
//! bound observations (T11.131.5 port of `tools/re_adjudicate.py`).
//!
//! All orchestration, refusal, attempt-ledger validation, identity/key binding
//! and record writing is native. The production admission step
//! (`tools/evidence_dimensions.py --admit-observation`) runs the native
//! `evidence_bound::check_bound_observation` recomputation; Python is never
//! invoked. **Not on the verdict path.**

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{SystemTime, UNIX_EPOCH};

use crate::tools::bound_observation::BOUND_OBSERVATION_SCHEMA;
use crate::tools::csv;
use crate::tools::evidence_bound;
use crate::tools::evidence_keys;
use crate::tools::evidence_util;
use crate::tools::gov_util::{self, splitlines_py};
use crate::tools::json::{self, Json};
use crate::tools::reuse_guard;
use crate::tools::sha256;
use crate::tools::subprocess::{self, SubprocessOptions};

pub const SAMPLE: &[&str] = &[
    "arm.bignum_add.BIGNUM_ADD_CORRECT",
    "arm.bignum_madd.BIGNUM_MADD_CORRECT",
    "arm.bignum_mul_4_8_alt.BIGNUM_MUL_4_8_ALT_CORRECT",
    "x86.bignum_add.BIGNUM_ADD_CORRECT",
    "x86.bignum_mul_4_8.BIGNUM_MUL_4_8_CORRECT",
];

const PEAK_RE_PREFIX: &str = "cap.sh: group=";
const ADMITTED_LINE: &str = "sealed: ADMITTED:";
const CHECKED_LINE: &str = "sealed: CHECKED:";

pub(crate) fn root_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

pub(crate) fn tools_dir() -> PathBuf {
    root_dir().join("tools")
}

fn problems_path() -> PathBuf {
    root_dir().join(".bench/problems.json")
}

pub(crate) fn library_dir() -> PathBuf {
    root_dir().join(".bench/xcii34/gen")
}

pub(crate) fn hol_dir() -> PathBuf {
    root_dir().join(".bench/hol-light-stamp3")
}

fn s2n_dir_at(root: &Path) -> PathBuf {
    root.join(".bench/s2n-bignum")
}

fn capture_work() -> PathBuf {
    root_dir().join(".bench/x364/capture")
}

pub(crate) fn capture_path() -> PathBuf {
    tools_dir().join("sealed_capture.sh")
}

fn adjudicator_path() -> PathBuf {
    root_dir().join("target/debug/adjudicate")
}

pub(crate) fn rel(path: &Path) -> String {
    gov_util::relpath(path, &root_dir())
        .to_string_lossy()
        .into_owned()
}

pub(crate) fn sha256_file(path: &Path) -> String {
    sha256::hex_file(path).unwrap_or_default()
}

/// Resolved ISA semantics-model identity for one architecture.
///
/// `sha256` and `bytes` are the exact values bound into the evidence key and
/// the bound observation.  When `live` is true the live locked-tree file was
/// readable and hashed directly; when false the identity comes from the
/// sanctioned T11.137.7 hash-only allowlist through the shared locked-tree
/// derivation (metadata-only lock evidence; no proof-tree content is read or
/// unlocked).
#[derive(Debug, Clone)]
pub struct SemanticsModelIdentity {
    pub rel: String,
    pub path: PathBuf,
    pub sha256: String,
    pub bytes: i64,
    pub live: bool,
    pub derivation: Option<Json>,
}

fn semantics_rel_for(arch: &str) -> Option<&'static str> {
    crate::tools::evidence_metrics::SEMANTICS_FILE
        .iter()
        .find(|(name, _)| *name == arch)
        .map(|(_, rel)| *rel)
}

fn allowlisted_semantics_model(
    root: &Path,
    arch: &str,
    rel: &str,
) -> Option<SemanticsModelIdentity> {
    let locked_rel = format!(".bench/s2n-bignum/{rel}");
    match crate::tools::semantics_model_allowlist::allowance_for_locked_path(
        root,
        arch,
        &locked_rel,
    ) {
        Ok(Some(entry)) => Some(SemanticsModelIdentity {
            rel: rel.to_string(),
            path: s2n_dir_at(root).join(rel),
            sha256: entry.sha256,
            bytes: entry.bytes,
            live: false,
            derivation: None,
        }),
        Ok(None) | Err(_) => None,
    }
}

/// Resolve the ISA semantics-model identity for `arch` under `root`.
///
/// A readable live `<root>/.bench/s2n-bignum/<arch>/proofs/base.ml` is hashed
/// directly, preserving the original behaviour.  Otherwise the locked-tree
/// mechanism shared with admission is used: the committed T11.137.7 hash-only
/// allowlist is validated and cross-checked against the recorded accepted
/// observations under the pinned s2n-bignum commit.  When the proof-tree
/// directory is absent the same allowlist lookup accepts only an exact
/// arch/path entry.  Every failure is reported as the historical
/// `semantics-model-missing:<arch>/proofs/base.ml` refusal.
pub fn resolve_semantics_model(root: &Path, arch: &str) -> Result<SemanticsModelIdentity, String> {
    let rel = semantics_rel_for(arch).ok_or_else(|| format!("unsupported-arch:{arch}"))?;
    let path = s2n_dir_at(root).join(rel);
    if path.is_file() {
        let bytes = fs::metadata(&path)
            .map(|meta| meta.len() as i64)
            .map_err(|_| format!("semantics-model-missing:{rel}"))?;
        let sha256 =
            sha256::hex_file(&path).map_err(|_| format!("semantics-model-missing:{rel}"))?;
        if sha256.len() != 64 {
            return Err(format!("semantics-model-missing:{rel}"));
        }
        return Ok(SemanticsModelIdentity {
            rel: rel.to_string(),
            path,
            sha256,
            bytes,
            live: true,
            derivation: None,
        });
    }
    let proofs_rel = format!(".bench/s2n-bignum/{arch}/proofs");
    if fs::metadata(root.join(&proofs_rel)).is_err() {
        return allowlisted_semantics_model(root, arch, rel)
            .ok_or_else(|| format!("semantics-model-missing:{rel}"));
    }
    match crate::tools::admission_lifecycle::derive_semantics_model(root, arch) {
        Ok(derived) => Ok(SemanticsModelIdentity {
            rel: rel.to_string(),
            path,
            sha256: derived.sha256,
            bytes: derived.bytes,
            live: false,
            derivation: Some(derived.derivation),
        }),
        Err(_) => Err(format!("semantics-model-missing:{rel}")),
    }
}

pub fn has_verdict_line(capture_log: &str) -> bool {
    capture_log.contains(ADMITTED_LINE) || capture_log.contains(CHECKED_LINE)
}

fn helper_module(task: &str) -> Option<&'static str> {
    match task {
        "arm.bignum_mod_n256_4.BIGNUM_MOD_N256_4_CORRECT"
        | "arm.bignum_mod_n384_6.BIGNUM_MOD_N384_6_CORRECT"
        | "x86.bignum_mod_n256_4.BIGNUM_MOD_N256_4_CORRECT"
        | "x86.bignum_mod_n384_6.BIGNUM_MOD_N384_6_CORRECT" => Some("x25_bignum_defs"),
        _ => None,
    }
}

fn js(text: impl Into<String>) -> Json {
    Json::Str(text.into())
}

pub fn free_g() -> (String, Option<i64>) {
    let output = subprocess::run(
        &["free".into(), "-g".into()],
        &SubprocessOptions {
            max_output_bytes: 1024 * 1024,
            new_process_group: false,
            ..SubprocessOptions::default()
        },
    );
    let text = output
        .map(|out| out.stdout_lossy().trim().to_string())
        .unwrap_or_default();
    let mut available = None;
    for line in splitlines_py(&text) {
        if line.starts_with("Mem:") {
            let fields: Vec<&str> = line.split_whitespace().collect();
            if fields.len() >= 7 {
                available = fields[6].parse::<i64>().ok();
            }
        }
    }
    (text, available)
}

pub fn cap_gb(cap: &str) -> Result<i64, String> {
    let value = cap.trim().to_ascii_uppercase();
    if let Some(number) = value.strip_suffix('G') {
        return number
            .parse::<i64>()
            .map_err(|_| format!("invalid literal for int(): {cap:?}"));
    }
    if let Some(number) = value.strip_suffix('M') {
        return number
            .parse::<i64>()
            .map(|n| (n / 1024).max(1))
            .map_err(|_| format!("invalid literal for int(): {cap:?}"));
    }
    value
        .parse::<i64>()
        .map_err(|_| format!("invalid literal for int(): {cap:?}"))
}

pub fn slug(task: &str) -> String {
    task.replace('.', "__")
}

// ---------------------------------------------------------------------------
// Attempt ledger validation (subset used by re_adjudicate)
// ---------------------------------------------------------------------------

const LEDGER_SCHEMA: &str = "tekmerion.kernel-attempt-ledger/v1";
const SWITCH_KINDS: &[&str] = &["default", "automatic_retry", "manual_switch"];
const STATUSES: &[&str] = &["failed", "passing", "unknown"];
const OUTCOMES: &[&str] = &["incomplete", "checked", "refused", "exhausted"];
const FAILURE_CLASSES: &[&str] = &[
    "structural_signature",
    "tactic_exception",
    "adjudicator_rejection",
    "process_failure",
    "other",
];
const MAX_FAILURE_MESSAGE_BYTES: usize = 4096;
const MAX_FAILURE_MESSAGE_LINES: usize = 64;
const FAILURE_INFORMATION_KEYS: &[&str] = &[
    "failure_class",
    "message_sha256",
    "message_bytes",
    "message_lines",
    "message_truncated",
];
const REASON_STRUCTURAL_MISMATCH: &str = "bytes_loaded-constructor-mismatch";
const REASON_ADJUDICATED_CHECKED: &str = "adjudicated-checked";
const HAND_CHOICE_KIND: &str = "exec-ctor-manual-switch";

fn default_constructor(arch: &str) -> Option<&'static str> {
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

fn is_int_json(value: Option<&Json>) -> bool {
    matches!(value, Some(Json::Int(_)) | Some(Json::UInt(_)))
        || matches!(value, Some(Json::Num(n)) if n.is_finite() && n.fract() == 0.0)
}

fn as_i64_json(value: Option<&Json>) -> Option<i64> {
    value.and_then(Json::as_i64)
}

fn str_or_empty(value: Option<&Json>) -> String {
    match value {
        Some(Json::Str(text)) => text.clone(),
        Some(Json::Null) | None => String::new(),
        Some(other) => json::encode(other),
    }
}

fn count_message_lines(data: &[u8]) -> i64 {
    if data.is_empty() {
        return 0;
    }
    let newlines = data.iter().filter(|b| **b == b'\n').count() as i64;
    newlines + if data.ends_with(b"\n") { 0 } else { 1 }
}

fn bounded_failure_message(raw_text: &str, failure_class: &str) -> (Vec<u8>, bool) {
    // Python re_adjudicate.py delegates ledger validation to attempt_ledger.py;
    // share the exact same bounded-excerpt implementation here.
    crate::tools::attempt_ledger::bounded_failure_message(raw_text, failure_class)
}

fn validate_failure_information(info: &Json, transcript_raw: Option<&[u8]>) -> Vec<String> {
    let mut problems = Vec::new();
    let Some(obj) = info.as_obj() else {
        return vec!["failure-information-not-an-object".to_string()];
    };
    for key in obj.keys() {
        if !FAILURE_INFORMATION_KEYS.contains(&key.as_str()) {
            problems.push(format!(
                "failure-information-unbounded-or-unknown-field:{key}"
            ));
        }
    }
    let failure_class = obj.get("failure_class");
    let class_str = failure_class.and_then(Json::as_str);
    if !class_str
        .map(|value| FAILURE_CLASSES.contains(&value))
        .unwrap_or(false)
    {
        problems.push(format!(
            "failure-information-class:{}",
            py_json_repr(failure_class)
        ));
    }
    let message_sha = obj.get("message_sha256");
    let message_sha_str = message_sha.and_then(Json::as_str);
    let sha_ok = message_sha_str
        .map(|value| {
            let lower = value.trim().to_ascii_lowercase();
            lower.len() == 64
                && lower
                    .bytes()
                    .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
        })
        .unwrap_or(false);
    if !sha_ok {
        problems.push("failure-information-message-sha256-malformed".into());
    }
    let message_bytes = obj.get("message_bytes");
    if !is_int_json(message_bytes) || as_i64_json(message_bytes).unwrap_or(-1) < 0 {
        problems.push(format!(
            "failure-information-message-bytes:{}",
            py_json_repr(message_bytes)
        ));
    } else if as_i64_json(message_bytes).unwrap_or(0) > MAX_FAILURE_MESSAGE_BYTES as i64 {
        problems.push(format!(
            "failure-information-message-bytes-unbounded:{}>{}",
            as_i64_json(message_bytes).unwrap_or(0),
            MAX_FAILURE_MESSAGE_BYTES
        ));
    }
    let message_lines = obj.get("message_lines");
    if !is_int_json(message_lines) || as_i64_json(message_lines).unwrap_or(-1) < 0 {
        problems.push(format!(
            "failure-information-message-lines:{}",
            py_json_repr(message_lines)
        ));
    } else if as_i64_json(message_lines).unwrap_or(0) > MAX_FAILURE_MESSAGE_LINES as i64 {
        problems.push(format!(
            "failure-information-message-lines-unbounded:{}>{}",
            as_i64_json(message_lines).unwrap_or(0),
            MAX_FAILURE_MESSAGE_LINES
        ));
    }
    let truncated = obj.get("message_truncated");
    if !matches!(truncated, Some(Json::Bool(_))) {
        problems.push("failure-information-message-truncated-not-a-boolean".into());
    }
    if let (Some(raw), Some(failure_class)) = (transcript_raw, class_str) {
        if FAILURE_CLASSES.contains(&failure_class) {
            let text = String::from_utf8_lossy(raw).into_owned();
            let (data, expected_truncated) = bounded_failure_message(&text, failure_class);
            let expected_sha = sha256::hex(&data);
            let expected_bytes = data.len() as i64;
            let expected_lines = count_message_lines(&data);
            if let Some(recorded) = message_sha_str {
                if recorded.trim().to_ascii_lowercase() != expected_sha {
                    problems.push(format!(
                        "failure-information-message-sha256-mismatch:recorded={recorded}:actual={expected_sha}"
                    ));
                }
            }
            if is_int_json(message_bytes) && as_i64_json(message_bytes) != Some(expected_bytes) {
                problems.push(format!(
                    "failure-information-message-bytes-mismatch:recorded={}:actual={expected_bytes}",
                    as_i64_json(message_bytes).unwrap_or(0)
                ));
            }
            if is_int_json(message_lines) && as_i64_json(message_lines) != Some(expected_lines) {
                problems.push(format!(
                    "failure-information-message-lines-mismatch:recorded={}:actual={expected_lines}",
                    as_i64_json(message_lines).unwrap_or(0)
                ));
            }
            if let Some(Json::Bool(recorded)) = truncated {
                if *recorded != expected_truncated {
                    problems.push(format!(
                        "failure-information-message-truncated-mismatch:recorded={}:actual={expected_truncated}",
                        if *recorded { "True" } else { "False" }
                    ));
                }
            }
        }
    }
    problems
}

fn py_json_repr(value: Option<&Json>) -> String {
    match value {
        None | Some(Json::Null) => "None".to_string(),
        Some(Json::Str(text)) => gov_util::py_repr(text),
        Some(Json::Bool(true)) => "True".into(),
        Some(Json::Bool(false)) => "False".into(),
        Some(Json::Int(n)) => n.to_string(),
        Some(Json::UInt(n)) => n.to_string(),
        Some(Json::Num(n)) => n.to_string(),
        Some(other) => json::encode(other),
    }
}

pub fn validate_ledger_data(
    ledger: &Json,
    ledger_path: &str,
    base_dir: Option<&str>,
    require_transcripts: bool,
    expected_outcome: Option<&str>,
    require_failure_information: bool,
) -> Vec<String> {
    let mut problems = Vec::new();
    let Some(obj) = ledger.as_obj() else {
        return vec!["ledger-not-an-object".to_string()];
    };
    if obj.get("schema").and_then(Json::as_str) != Some(LEDGER_SCHEMA) {
        problems.push(format!("schema:{}", py_json_repr(obj.get("schema"))));
    }
    let task = str_or_empty(obj.get("task"));
    if task.trim().is_empty() {
        problems.push("task-missing".into());
    }
    let arch = str_or_empty(obj.get("arch")).trim().to_string();
    let Some(expected_default) = default_constructor(&arch) else {
        problems.push(format!("arch:{}", gov_util::py_repr(&arch)));
        return problems;
    };
    let default_ctor = str_or_empty(obj.get("default_constructor"))
        .trim()
        .to_string();
    if default_ctor != expected_default {
        problems.push(format!(
            "default-constructor:{}:expected={expected_default}",
            gov_util::py_repr(&default_ctor)
        ));
    }
    let Some(attempts) = obj.get("attempts").and_then(Json::as_array) else {
        problems.push("attempts-missing-or-empty".into());
        return problems;
    };
    if attempts.is_empty() {
        problems.push("attempts-missing-or-empty".into());
        return problems;
    }
    let final_index = obj.get("final_attempt_index");
    if !is_int_json(final_index) || as_i64_json(final_index) != Some(attempts.len() as i64) {
        problems.push(format!(
            "final-attempt-index:{}:attempt-count={}",
            py_json_repr(final_index),
            attempts.len()
        ));
    }
    let outcome = obj.get("outcome").and_then(Json::as_str).unwrap_or("");
    if !OUTCOMES.contains(&outcome) {
        problems.push(format!("outcome:{}", py_json_repr(obj.get("outcome"))));
    }
    if let Some(expected) = expected_outcome {
        if outcome != expected {
            problems.push(format!(
                "outcome:{}:expected={}",
                py_json_repr(obj.get("outcome")),
                gov_util::py_repr(expected)
            ));
        }
    }
    if let Some(budget) = obj.get("attempt_budget") {
        if !is_int_json(Some(budget)) || as_i64_json(Some(budget)).unwrap_or(0) < 1 {
            problems.push(format!("attempt-budget:{}", py_json_repr(Some(budget))));
        } else if attempts.len() as i64 > as_i64_json(Some(budget)).unwrap_or(0) {
            problems.push(format!(
                "attempt-budget-overspend:attempts={}:budget={}",
                attempts.len(),
                as_i64_json(Some(budget)).unwrap_or(0)
            ));
        }
    }
    let mut manual_switch_count = 0i64;
    let hand_choices = obj.get("hand_choices");
    for (idx, attempt) in attempts.iter().enumerate() {
        let position = idx + 1;
        let label = format!("attempt[{position}]");
        let Some(attempt) = attempt.as_obj() else {
            problems.push(format!("{label}:not-an-object"));
            continue;
        };
        let index = attempt.get("attempt_index");
        if !is_int_json(index) || as_i64_json(index) != Some(position as i64) {
            problems.push(format!("{label}:attempt-index:{}", py_json_repr(index)));
        }
        let constructor = str_or_empty(attempt.get("constructor")).trim().to_string();
        if !valid_constructor(&arch, &constructor) {
            problems.push(format!(
                "{label}:constructor:{}",
                gov_util::py_repr(&constructor)
            ));
        }
        if str_or_empty(attempt.get("default_constructor")).trim() != default_ctor {
            problems.push(format!("{label}:default-constructor-mismatch"));
        }
        let explicit = attempt.get("explicit_constructor");
        if !matches!(explicit, Some(Json::Bool(_))) {
            problems.push(format!("{label}:explicit-constructor-not-a-boolean"));
        }
        let switch_kind = str_or_empty(attempt.get("switch_kind")).trim().to_string();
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
            if !matches!(value, Some(Json::Bool(_))) {
                problems.push(format!("{label}:{name}-not-a-boolean"));
            }
        }
        if str_or_empty(attempt.get("switch_reason")).trim().is_empty() {
            problems.push(format!("{label}:switch-reason-missing"));
        }
        if let Some(Json::Bool(value)) = automatic {
            if *value != (switch_kind == "automatic_retry") {
                problems.push(format!(
                    "{label}:automatic-retry-flag-disagrees-with-switch-kind"
                ));
            }
        }
        if let Some(Json::Bool(value)) = manual {
            if *value != (switch_kind == "manual_switch") {
                problems.push(format!(
                    "{label}:manual-switch-flag-disagrees-with-switch-kind"
                ));
            }
        }
        if let (Some(Json::Bool(manual_v)), Some(Json::Bool(hand_v))) = (manual, hand) {
            if manual_v != hand_v {
                problems.push(format!("{label}:manual-switch-without-hand-choice"));
            }
        }
        let hand_kind = str_or_empty(attempt.get("hand_choice_kind"))
            .trim()
            .to_string();
        let manual_true = matches!(manual, Some(Json::Bool(true)));
        let hand_true = matches!(hand, Some(Json::Bool(true)));
        if manual_true {
            manual_switch_count += 1;
            if hand_kind != HAND_CHOICE_KIND {
                problems.push(format!(
                    "{label}:hand-choice-kind:{}",
                    gov_util::py_repr(&hand_kind)
                ));
            }
            if constructor == default_ctor {
                problems.push(format!("{label}:manual-switch-constructor-is-default"));
            }
            if !matches!(explicit, Some(Json::Bool(true))) {
                problems.push(format!("{label}:manual-switch-not-explicit"));
            }
        } else if hand_true {
            problems.push(format!("{label}:hand-choice-without-manual-switch"));
        }
        if switch_kind == "default" {
            if constructor != default_ctor {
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
            if !matches!(explicit, Some(Json::Bool(false))) {
                problems.push(format!("{label}:automatic-retry-must-not-be-explicit"));
            }
            if position < 2 {
                problems.push(format!("{label}:automatic-retry-without-prior-attempt"));
            } else if let Some(previous) = attempts.get(position - 2).and_then(Json::as_obj) {
                if previous.get("switch_kind").and_then(Json::as_str) != Some("default") {
                    problems.push(format!(
                        "{label}:automatic-retry-does-not-follow-default-attempt"
                    ));
                }
                if previous.get("reason").and_then(Json::as_str) != Some(REASON_STRUCTURAL_MISMATCH)
                {
                    problems.push(format!(
                        "{label}:automatic-retry-without-structural-mismatch:{}",
                        py_json_repr(previous.get("reason"))
                    ));
                }
                if previous.get("status").and_then(Json::as_str) != Some("failed") {
                    problems.push(format!("{label}:automatic-retry-after-nonfailed-attempt"));
                }
            }
        }
        let status = str_or_empty(attempt.get("status")).trim().to_string();
        if !STATUSES.contains(&status.as_str()) {
            problems.push(format!("{label}:status:{}", gov_util::py_repr(&status)));
        }
        let kernel_rc = attempt.get("kernel_rc");
        if !is_int_json(kernel_rc) {
            problems.push(format!("{label}:kernel-rc:{}", py_json_repr(kernel_rc)));
        } else if as_i64_json(kernel_rc) != Some(0) && status == "passing" {
            problems.push(format!("{label}:passing-attempt-with-nonzero-kernel-rc"));
        }
        let adjudicator_rc = attempt.get("adjudicator_rc");
        if !matches!(adjudicator_rc, None | Some(Json::Null)) && !is_int_json(adjudicator_rc) {
            problems.push(format!(
                "{label}:adjudicator-rc:{}",
                py_json_repr(adjudicator_rc)
            ));
        }
        let reason = str_or_empty(attempt.get("reason")).trim().to_string();
        if reason.is_empty() {
            problems.push(format!("{label}:reason-missing"));
        }
        if position < attempts.len()
            && (outcome == "checked" || outcome == "refused")
            && status == "passing"
        {
            problems.push(format!("{label}:earlier-attempt-marked-passing"));
        }
        let retained = attempt.get("transcript_retained");
        if !matches!(retained, Some(Json::Bool(_))) {
            problems.push(format!("{label}:transcript-retained-not-a-boolean"));
        }
        let transcript_path = str_or_empty(attempt.get("transcript")).trim().to_string();
        let transcript_sha = str_or_empty(attempt.get("transcript_sha256"))
            .trim()
            .to_ascii_lowercase();
        let transcript_bytes = attempt.get("transcript_bytes");
        let mut transcript_raw: Option<Vec<u8>> = None;
        if matches!(retained, Some(Json::Bool(false))) {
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
            if !transcript_sha.is_empty()
                && !(transcript_sha.len() == 64
                    && transcript_sha
                        .bytes()
                        .all(|b| b.is_ascii_hexdigit() || (b'a'..=b'f').contains(&b)))
            {
                problems.push(format!("{label}:transcript-sha256-malformed"));
            }
        } else {
            if transcript_path.is_empty() {
                problems.push(format!("{label}:transcript-path-missing"));
            }
            let sha_shape = transcript_sha.len() == 64
                && transcript_sha
                    .bytes()
                    .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b));
            if !sha_shape {
                problems.push(format!("{label}:transcript-sha256-malformed"));
            }
            if !is_int_json(transcript_bytes) || as_i64_json(transcript_bytes).unwrap_or(-1) < 0 {
                problems.push(format!(
                    "{label}:transcript-bytes:{}",
                    py_json_repr(transcript_bytes)
                ));
            }
            if require_transcripts && !transcript_path.is_empty() {
                let resolved = if Path::new(&transcript_path).is_absolute() {
                    PathBuf::from(&transcript_path)
                } else {
                    let base = base_dir.map(str::to_string).unwrap_or_else(|| {
                        let abs = gov_util::abspath(Path::new(ledger_path));
                        abs.parent()
                            .map(|p| p.to_string_lossy().into_owned())
                            .unwrap_or_else(|| ".".into())
                    });
                    Path::new(&base).join(&transcript_path)
                };
                if !resolved.is_file() {
                    problems.push(format!("{label}:transcript-missing:{transcript_path}"));
                } else {
                    match fs::read(&resolved) {
                        Err(error) => {
                            problems.push(format!("{label}:transcript-unreadable:{error}"))
                        }
                        Ok(raw) => {
                            let actual_sha = sha256::hex(&raw);
                            if actual_sha != transcript_sha {
                                problems.push(format!(
                                    "{label}:transcript-sha256-mismatch:recorded={transcript_sha}:actual={actual_sha}"
                                ));
                            }
                            if is_int_json(transcript_bytes)
                                && as_i64_json(transcript_bytes) != Some(raw.len() as i64)
                            {
                                problems.push(format!(
                                    "{label}:transcript-bytes-mismatch:recorded={}:actual={}",
                                    as_i64_json(transcript_bytes).unwrap_or(0),
                                    raw.len()
                                ));
                            }
                            transcript_raw = Some(raw);
                        }
                    }
                }
            }
        }
        if let Some(failure_info) = attempt.get("failure_information") {
            if !failure_info.is_null() {
                if status == "passing" {
                    problems.push(format!("{label}:failure-information-on-passing-attempt"));
                }
                for failure_problem in
                    validate_failure_information(failure_info, transcript_raw.as_deref())
                {
                    problems.push(format!("{label}:{failure_problem}"));
                }
            }
        } else if require_failure_information && status == "failed" {
            problems.push(format!("{label}:failure-information-missing"));
        }
    }
    let last = attempts.last().and_then(Json::as_obj);
    if outcome == "checked" {
        let last = last;
        if last.and_then(|a| a.get("status")).and_then(Json::as_str) != Some("passing") {
            problems.push(format!(
                "final-attempt:not-passing:{}",
                py_json_repr(last.and_then(|a| a.get("status")))
            ));
        }
        if last.and_then(|a| a.get("reason")).and_then(Json::as_str)
            != Some(REASON_ADJUDICATED_CHECKED)
        {
            problems.push(format!(
                "final-attempt:reason:{}:expected={REASON_ADJUDICATED_CHECKED}",
                py_json_repr(last.and_then(|a| a.get("reason")))
            ));
        }
        if last
            .and_then(|a| a.get("adjudicator_rc"))
            .and_then(Json::as_i64)
            != Some(0)
        {
            problems.push(format!(
                "final-attempt:adjudicator-rc:{}:expected=0",
                py_json_repr(last.and_then(|a| a.get("adjudicator_rc")))
            ));
        }
        if last.and_then(|a| a.get("kernel_rc")).and_then(Json::as_i64) != Some(0) {
            problems.push(format!(
                "final-attempt:kernel-rc:{}:expected=0",
                py_json_repr(last.and_then(|a| a.get("kernel_rc")))
            ));
        }
    } else if outcome == "refused" || outcome == "exhausted" {
        if last.and_then(|a| a.get("status")).and_then(Json::as_str) != Some("failed") {
            problems.push(format!(
                "final-attempt:not-failed:{}",
                py_json_repr(last.and_then(|a| a.get("status")))
            ));
        }
    }
    let declared = obj.get("hand_choice_count");
    if !is_int_json(declared) || as_i64_json(declared).unwrap_or(-1) < 0 {
        problems.push(format!("hand-choice-count:{}", py_json_repr(declared)));
    } else if as_i64_json(declared) != Some(manual_switch_count) {
        problems.push(format!(
            "hand-choice-count:{}:manual-switches={manual_switch_count}",
            as_i64_json(declared).unwrap_or(0)
        ));
    }
    let hand_list_len = hand_choices
        .and_then(Json::as_array)
        .map(|items| items.len())
        .filter(|_| matches!(hand_choices, Some(Json::Arr(_))));
    if hand_list_len != Some(manual_switch_count as usize) {
        problems.push(format!(
            "hand-choices-array:length={}:manual-switches={manual_switch_count}",
            hand_list_len
                .map(|n| n.to_string())
                .unwrap_or_else(|| "None".into())
        ));
    }
    problems
}

pub fn validate_ledger_file(
    path: &Path,
    base_dir: Option<&str>,
    require_transcripts: bool,
    expected_outcome: Option<&str>,
) -> (Option<Json>, Vec<String>) {
    if !path.is_file() {
        return (None, vec![format!("ledger-missing:{}", path.display())]);
    }
    let bytes = match fs::read(path) {
        Ok(bytes) => bytes,
        Err(error) => return (None, vec![format!("ledger-unreadable:{error}")]),
    };
    let ledger = match json::parse(&bytes) {
        Ok(value) => value,
        Err(error) => return (None, vec![format!("ledger-unreadable:{error}")]),
    };
    if !matches!(ledger, Json::Obj(_)) {
        return (
            None,
            vec!["ledger-unreadable:ledger-not-an-object".to_string()],
        );
    }
    let problems = validate_ledger_data(
        &ledger,
        &path.to_string_lossy(),
        base_dir,
        require_transcripts,
        expected_outcome,
        false,
    );
    (Some(ledger), problems)
}

// ---------------------------------------------------------------------------
// gzip (Python gzip.compress(raw, 9) parity when GNU gzip is available)
// ---------------------------------------------------------------------------

fn gzip_stored(raw: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(raw.len() + 64);
    out.extend_from_slice(&[0x1f, 0x8b, 0x08, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0xff]);
    if raw.is_empty() {
        out.extend_from_slice(&[0x01, 0x00, 0x00, 0xff, 0xff]);
    } else {
        let chunks: Vec<&[u8]> = raw.chunks(65535).collect();
        for (index, chunk) in chunks.iter().enumerate() {
            let last = index + 1 == chunks.len();
            out.push(if last { 0x01 } else { 0x00 });
            let len = chunk.len() as u16;
            out.extend_from_slice(&len.to_le_bytes());
            out.extend_from_slice(&(!len).to_le_bytes());
            out.extend_from_slice(chunk);
        }
    }
    let mut crc = 0xFFFF_FFFFu32;
    for byte in raw {
        crc ^= *byte as u32;
        for _ in 0..8 {
            crc = if crc & 1 != 0 {
                (crc >> 1) ^ 0xEDB8_8320
            } else {
                crc >> 1
            };
        }
    }
    out.extend_from_slice(&(crc ^ 0xFFFF_FFFF).to_le_bytes());
    out.extend_from_slice(&(raw.len() as u32).to_le_bytes());
    out
}

pub fn gzip_compress(raw: &[u8]) -> Vec<u8> {
    // GNU gzip -n -9 produces a zlib-level-9 payload identical to Python's
    // gzip.compress(data, 9); the only header difference is OS (0xff vs 0x03).
    if let Ok(mut child) = Command::new("gzip")
        .arg("-n")
        .arg("-9")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
    {
        if let Some(mut stdin) = child.stdin.take() {
            let _ = stdin.write_all(raw);
        }
        if let Ok(output) = child.wait_with_output() {
            if output.status.success()
                && output.stdout.len() >= 10
                && output.stdout[0] == 0x1f
                && output.stdout[1] == 0x8b
            {
                let mut bytes = output.stdout;
                bytes[9] = 0xff;
                return bytes;
            }
        }
    }
    gzip_stored(raw)
}

// ---------------------------------------------------------------------------
// Inputs and replay resolution
// ---------------------------------------------------------------------------

fn load_json(path: &Path) -> Result<Json, String> {
    let bytes =
        fs::read(path).map_err(|error| format!("cannot read {}: {error}", path.display()))?;
    let value =
        json::parse(&bytes).map_err(|error| format!("cannot parse {}: {error}", path.display()))?;
    reuse_guard::refuse_json(&format!("re_adjudicate {}", path.display()), &value)?;
    Ok(value)
}

fn load_csv_map(
    path: &Path,
    key: &str,
) -> Result<BTreeMap<String, BTreeMap<String, String>>, String> {
    let mut out = BTreeMap::new();
    if !path.is_file() {
        return Ok(out);
    }
    let text = fs::read_to_string(path)
        .map_err(|error| format!("cannot read {}: {error}", path.display()))?;
    reuse_guard::refuse_text(&format!("re_adjudicate csv {}", path.display()), &text)?;
    let rows = csv::parse(&text)?;
    let Some((header, body)) = rows.split_first() else {
        return Ok(out);
    };
    let key_idx = header.iter().position(|col| col == key);
    let Some(key_idx) = key_idx else {
        return Ok(out);
    };
    for row in body {
        let row_key = row.get(key_idx).cloned().unwrap_or_default();
        let mut map = BTreeMap::new();
        for (idx, col) in header.iter().enumerate() {
            map.insert(col.clone(), row.get(idx).cloned().unwrap_or_default());
        }
        out.insert(row_key, map);
    }
    Ok(out)
}

fn is_sha256_json(value: Option<&Json>) -> bool {
    value
        .and_then(Json::as_str)
        .map(|text| {
            text.len() == 64
                && text
                    .bytes()
                    .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
        })
        .unwrap_or(false)
}

fn evidence_ok(row: &Json) -> bool {
    let Some(obj) = row.as_obj() else {
        return false;
    };
    if obj.get("status").and_then(Json::as_str) != Some("PASS") {
        return false;
    }
    let mask_ok = obj
        .get("axiom_mask_ids")
        .and_then(Json::as_array)
        .map(|items| {
            items.len() == 3
                && items
                    .iter()
                    .enumerate()
                    .all(|(idx, item)| item.as_i64() == Some((idx + 1) as i64))
        })
        .unwrap_or(false);
    if !mask_ok {
        return false;
    }
    obj.get("nhyps").and_then(Json::as_i64) == Some(0)
        && obj.get("nfrees").and_then(Json::as_i64) == Some(0)
}

fn non_null(value: Option<&Json>) -> Option<&Json> {
    match value {
        None | Some(Json::Null) => None,
        other => other,
    }
}

fn resolve_replay(raw: &[u8]) -> Result<(BTreeMap<String, Json>, Vec<String>), String> {
    let members = json::top_level_members(raw)?;
    let mut rows_raw: Option<Json> = None;
    let mut extensions: Vec<(String, Json)> = Vec::new();
    for (key, slice) in members {
        let value = json::parse(slice)?;
        reuse_guard::refuse_json("re_adjudicate replay", &value)?;
        if key == "rows" {
            rows_raw = Some(value);
        } else if matches!(value, Json::Obj(_)) {
            extensions.push((key, value));
        }
    }
    let mut rejections: Vec<String> = Vec::new();
    let mut current: BTreeMap<String, Json> = BTreeMap::new();
    if let Some(rows) = rows_raw.as_ref().and_then(Json::as_array) {
        for row in rows {
            let Some(row_obj) = row.as_obj() else {
                rejections.push("base-row-malformed".into());
                continue;
            };
            let Some(task) = row_obj.get("task").and_then(Json::as_str) else {
                rejections.push("base-row-malformed".into());
                continue;
            };
            if current.contains_key(task) {
                rejections.push(format!("base-duplicate:{task}"));
                continue;
            }
            if !is_sha256_json(row_obj.get("answer_sha256")) {
                rejections.push(format!("base-invalid-hash:{task}"));
                continue;
            }
            if !evidence_ok(row) {
                rejections.push(format!("base-invalid-evidence:{task}"));
                continue;
            }
            current.insert(task.to_string(), row.clone());
        }
    }
    let mut events: Vec<(String, String, Option<Json>)> = Vec::new();
    for (name, value) in extensions {
        let Some(value_obj) = value.as_obj() else {
            continue;
        };
        let Some(rows) = value_obj.get("rows").and_then(Json::as_array) else {
            continue;
        };
        let mut seen_in_extension: BTreeSet<String> = BTreeSet::new();
        for row in rows {
            let Some(row_obj) = row.as_obj() else {
                rejections.push(format!("{name}:row-malformed"));
                continue;
            };
            let Some(task) = row_obj.get("task").and_then(Json::as_str) else {
                rejections.push(format!("{name}:row-malformed"));
                continue;
            };
            let new_hash = row_obj.get("answer_sha256");
            if !is_sha256_json(new_hash) {
                rejections.push(format!("{name}:invalid-hash:{task}"));
                continue;
            }
            let Some(existing) = current.get(task) else {
                rejections.push(format!("{name}:unknown-task:{task}"));
                continue;
            };
            if seen_in_extension.contains(task) {
                rejections.push(format!("{name}:conflict:{task}"));
                continue;
            }
            seen_in_extension.insert(task.to_string());
            let previous = non_null(row_obj.get("previous_answer_sha256"));
            let replaced = existing.get("answer_sha256").cloned().unwrap_or(Json::Null);
            if new_hash != Some(&replaced) {
                let Some(prev) = previous else {
                    rejections.push(format!("{name}:missing-previous:{task}"));
                    continue;
                };
                if !is_sha256_json(Some(prev)) {
                    rejections.push(format!("{name}:invalid-previous:{task}"));
                    continue;
                }
                if prev != &replaced {
                    rejections.push(format!("{name}:stale-previous:{task}"));
                    continue;
                }
            } else if let Some(prev) = previous {
                if prev != &replaced {
                    rejections.push(format!("{name}:stale-previous:{task}"));
                    continue;
                }
            }
            if !evidence_ok(row) {
                rejections.push(format!("{name}:invalid-evidence:{task}"));
                continue;
            }
            current.insert(task.to_string(), row.clone());
            events.push((name.clone(), task.to_string(), previous.cloned()));
        }
        if let Some(rebinding) = value_obj.get("identity_rebinding").and_then(Json::as_obj) {
            if let Some(declared) = rebinding.get("tasks").and_then(Json::as_array) {
                for entry in declared {
                    let Some(entry_obj) = entry.as_obj() else {
                        rejections.push(format!("{name}:rebinding-malformed"));
                        continue;
                    };
                    let task = entry_obj.get("task").cloned();
                    let want = entry_obj.get("answer_sha256").cloned();
                    let got = task
                        .as_ref()
                        .and_then(Json::as_str)
                        .and_then(|t| current.get(t))
                        .and_then(|row| row.get("answer_sha256"))
                        .cloned();
                    let task_missing = matches!(task, None | Some(Json::Null));
                    if task_missing || want != got {
                        rejections.push(format!(
                            "{name}:rebinding-row-mismatch:{}",
                            match &task {
                                Some(Json::Str(t)) => t.clone(),
                                _ => "None".into(),
                            }
                        ));
                        continue;
                    }
                    let task_str = task.as_ref().and_then(Json::as_str).unwrap_or("");
                    let declared_previous = non_null(entry_obj.get("previous_answer_sha256"));
                    let event = events.iter().find(|(extension, event_task, _)| {
                        extension == &name && event_task == task_str
                    });
                    let event_ok = match event {
                        None => false,
                        Some((_, _, previous)) => {
                            declared_previous.is_none() || declared_previous == previous.as_ref()
                        }
                    };
                    if !event_ok {
                        rejections.push(format!("{name}:rebinding-row-mismatch:{task_str}"));
                    }
                }
            }
        }
    }
    Ok((current, rejections))
}

struct Inputs {
    coverage: BTreeMap<String, BTreeMap<String, String>>,
    audit: BTreeMap<String, Json>,
    replay: BTreeMap<String, Json>,
    artifacts: BTreeMap<String, BTreeMap<String, String>>,
    expected: BTreeMap<String, BTreeMap<String, String>>,
    emission: BTreeMap<String, BTreeMap<String, String>>,
    frozen: Json,
}

fn load_inputs() -> Result<Inputs, String> {
    let root = root_dir();
    let coverage = load_csv_map(&root.join("research/axis-a/coverage.csv"), "task")?;
    let audit_doc =
        load_json(&root.join("research/receipts/xcii329-accepted-identity-audit.json"))?;
    let mut audit = BTreeMap::new();
    if let Some(tasks) = audit_doc.get("tasks").and_then(Json::as_array) {
        for row in tasks {
            if let Some(task) = row.get_str("task") {
                audit.insert(task.to_string(), row.clone());
            }
        }
    }
    let replay_path = root.join("research/receipts/xcii25-dependency-closed-replay.json");
    let replay_bytes = fs::read(&replay_path)
        .map_err(|error| format!("cannot read {}: {error}", replay_path.display()))?;
    let (replay, rejections) = resolve_replay(&replay_bytes)?;
    if !rejections.is_empty() {
        return Err(format!(
            "re_adjudicate: current-evidence resolver rejected {}",
            rejections
                .iter()
                .take(5)
                .cloned()
                .collect::<Vec<_>>()
                .join(", ")
        ));
    }
    let artifacts = load_csv_map(&root.join("research/axis-a/artifact-bindings.csv"), "task")?;
    let expected = load_csv_map(
        &root.join("research/axis-a/expected-statements.csv"),
        "task",
    )?;
    let emission = load_csv_map(&root.join("research/axis-a/current-emission.csv"), "task")?;
    let frozen = load_json(&root.join("research/sealed/frozen.json"))?;
    Ok(Inputs {
        coverage,
        audit,
        replay,
        artifacts,
        expected,
        emission,
        frozen,
    })
}

// ---------------------------------------------------------------------------
// Helpers: entries, refusal, statement, emitter, admission, evidence
// ---------------------------------------------------------------------------

pub(crate) fn entry(path: &Path, extra: &[(&str, Json)]) -> Result<Json, String> {
    let bytes = fs::metadata(path)
        .map_err(|error| format!("cannot stat {}: {error}", path.display()))?
        .len() as i64;
    let digest = sha256::hex_file(path).map_err(|error| format!("{error}"))?;
    let mut map: BTreeMap<String, Json> = BTreeMap::new();
    map.insert("path".into(), js(rel(path)));
    map.insert("bytes".into(), Json::Int(bytes));
    map.insert("sha256".into(), js(digest));
    map.insert("present".into(), Json::Bool(true));
    for (key, value) in extra {
        map.insert((*key).to_string(), value.clone());
    }
    Ok(Json::Obj(map))
}

fn write_refusal(obs_dir: &Path, payload: &Json) -> Result<PathBuf, String> {
    let path = obs_dir.join("refusal.json");
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)
            .map_err(|error| format!("cannot create {}: {error}", parent.display()))?;
    }
    let text = format!("{}\n", gov_util::encode_pretty_sorted(payload, 1, true));
    fs::write(&path, text).map_err(|error| format!("cannot write {}: {error}", path.display()))?;
    Ok(path)
}

fn read_refusal(obs_dir: &Path) -> Option<Json> {
    let path = obs_dir.join("refusal.json");
    if !path.is_file() {
        return None;
    }
    fs::read(&path)
        .ok()
        .and_then(|bytes| json::parse(&bytes).ok())
}

fn peek_observation(path: &Path) -> Option<Json> {
    if !path.is_file() {
        return None;
    }
    fs::read(path)
        .ok()
        .and_then(|bytes| json::parse(&bytes).ok())
}

fn exec_ctor_from_manifest(workdir: &Path) -> Option<String> {
    let path = workdir.join("manifest.txt");
    if !path.is_file() {
        return None;
    }
    let text = fs::read(&path)
        .map(|bytes| String::from_utf8_lossy(&bytes).into_owned())
        .ok()?;
    for line in splitlines_py(&text) {
        if let Some(rest) = line.strip_prefix("exec_ctor=") {
            return Some(rest.trim().to_string());
        }
    }
    None
}

fn shlex_split(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut current = String::new();
    let mut quote: Option<char> = None;
    let mut started = false;
    let mut chars = text.chars().peekable();
    while let Some(ch) = chars.next() {
        if let Some(q) = quote {
            if ch == q {
                quote = None;
            } else if ch == '\\' && q == '"' {
                if let Some(next) = chars.next() {
                    current.push(next);
                }
            } else {
                current.push(ch);
            }
            started = true;
        } else if ch == '\'' || ch == '"' {
            quote = Some(ch);
            started = true;
        } else if ch == '\\' {
            if let Some(next) = chars.next() {
                current.push(next);
            }
            started = true;
        } else if ch.is_whitespace() {
            if started {
                out.push(std::mem::take(&mut current));
                started = false;
            }
        } else {
            current.push(ch);
            started = true;
        }
    }
    if started {
        out.push(current);
    }
    out
}

fn emit_answer(
    task: &str,
    arch: &str,
    out_path: &Path,
    log_path: &Path,
    emission_row: Option<&BTreeMap<String, String>>,
) -> Result<(i32, Vec<String>), String> {
    let recorded = emission_row
        .and_then(|row| row.get("command"))
        .map(|value| value.trim().to_string())
        .unwrap_or_default();
    let mut command: Option<Vec<String>> = None;
    if !recorded.is_empty() {
        let argv = shlex_split(&recorded);
        let name = argv
            .first()
            .map(|value| {
                Path::new(value)
                    .file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or(value)
                    .to_string()
            })
            .unwrap_or_default();
        if name != "emit" && name != "emit_x86" {
            return Err(format!("unrecognised emitter command: {recorded}"));
        }
        let task_pos = argv.iter().position(|arg| arg == "--task");
        let task_ok = task_pos
            .and_then(|pos| argv.get(pos + 1))
            .map(|value| value == task)
            .unwrap_or(false);
        if !task_ok {
            return Err(format!(
                "recorded command names a different task: {recorded}"
            ));
        }
        let mode_pos = argv.iter().position(|arg| arg == "--mode");
        let mode_ok = mode_pos
            .and_then(|pos| argv.get(pos + 1))
            .map(|value| value == "answer")
            .unwrap_or(false);
        if !mode_ok {
            return Err(format!(
                "recorded command is not an answer emission: {recorded}"
            ));
        }
        command = Some(argv);
    }
    let mut command = command.unwrap_or_else(|| {
        let emitter = if arch == "arm" {
            root_dir().join("target/debug/emit")
        } else {
            root_dir().join("target/debug/emit_x86")
        };
        vec![
            emitter.to_string_lossy().into_owned(),
            "--task".into(),
            task.into(),
            "--mode".into(),
            "answer".into(),
        ]
    });
    if let Some(pos) = command.iter().position(|arg| arg == "--out") {
        if pos + 1 < command.len() {
            command[pos + 1] = out_path.to_string_lossy().into_owned();
        } else {
            command.push(out_path.to_string_lossy().into_owned());
        }
    } else {
        command.push("--out".into());
        command.push(out_path.to_string_lossy().into_owned());
    }
    let mut log = fs::File::create(log_path)
        .map_err(|error| format!("cannot write {}: {error}", log_path.display()))?;
    writeln!(log, "$ {}", command.join(" "))
        .map_err(|error| format!("cannot write {}: {error}", log_path.display()))?;
    let _ = log.flush();
    let stdout_file = log
        .try_clone()
        .map_err(|error| format!("cannot clone log handle: {error}"))?;
    let stderr_file = log
        .try_clone()
        .map_err(|error| format!("cannot clone log handle: {error}"))?;
    let status = Command::new(&command[0])
        .args(&command[1..])
        .current_dir(root_dir())
        .stdout(Stdio::from(stdout_file))
        .stderr(Stdio::from(stderr_file))
        .status()
        .map_err(|error| error.to_string())?;
    Ok((status.code().unwrap_or(-1), command))
}

fn copy_statement(task: &str, out_path: &Path) -> Result<(), String> {
    let text = fs::read_to_string(problems_path())
        .map_err(|error| format!("cannot read {}: {error}", problems_path().display()))?;
    let doc = json::parse(text.as_bytes()).map_err(|error| error.to_string())?;
    let record = doc
        .get(task)
        .and_then(Json::as_obj)
        .ok_or_else(|| format!("no query field for {task}"))?;
    let query = record
        .get("query")
        .and_then(Json::as_str)
        .ok_or_else(|| format!("no query field for {task}"))?;
    fs::write(out_path, query).map_err(|error| error.to_string())
}

fn admit(path: &Path) -> (i32, String) {
    let ctx = evidence_util::EvidenceContext::new(root_dir());
    let path_text = path.to_string_lossy().into_owned();
    let (rc, lines) = evidence_bound::check_bound_observation_lines(&ctx, &path_text);
    let mut out = lines.join("\n");
    if !out.is_empty() {
        out.push('\n');
    }
    (rc, out)
}

pub fn persist_attempt_evidence(
    obs_dir: &Path,
    workdir: &Path,
    require_valid: bool,
    expected_outcome: Option<&str>,
) -> (Option<Json>, Vec<String>) {
    let ledger_path = workdir.join("attempt-ledger.json");
    if !ledger_path.is_file() {
        return (
            None,
            vec![format!("attempt-ledger-missing:{}", ledger_path.display())],
        );
    }
    let (ledger, problems) = validate_ledger_file(
        &ledger_path,
        Some(&workdir.to_string_lossy()),
        require_valid,
        expected_outcome,
    );
    if !problems.is_empty() && require_valid {
        return (None, problems);
    }
    let dest_ledger = obs_dir.join("attempt-ledger.json");
    if let Err(error) = fs::copy(&ledger_path, &dest_ledger) {
        return (None, vec![format!("attempt-ledger-copy-failed:{error}")]);
    }
    let ledger = ledger.unwrap_or(Json::Null);
    let raw_attempts = ledger
        .get("attempts")
        .and_then(Json::as_array)
        .map(|items| items.to_vec())
        .unwrap_or_default();
    let mut attempts_out = Vec::new();
    for attempt in raw_attempts {
        let Some(attempt_obj) = attempt.as_obj() else {
            continue;
        };
        let index = attempt_obj
            .get("attempt_index")
            .cloned()
            .unwrap_or(Json::Null);
        let mut src = str_or_empty(attempt_obj.get("transcript"));
        if !src.is_empty() && !Path::new(&src).is_absolute() {
            src = workdir.join(&src).to_string_lossy().into_owned();
        }
        let transcript_record = if !src.is_empty() && Path::new(&src).is_file() {
            let raw = fs::read(&src).unwrap_or_default();
            let index_text = match &index {
                Json::Int(n) => n.to_string(),
                Json::UInt(n) => n.to_string(),
                Json::Num(n) => n.to_string(),
                Json::Str(s) => s.clone(),
                _ => "None".into(),
            };
            let dst = obs_dir.join(format!("attempt-{index_text}.transcript.gz"));
            let gz = gzip_compress(&raw);
            let _ = fs::write(&dst, gz);
            Some(Json::object([
                ("path", js(rel(&dst))),
                ("encoding", js("gzip")),
                ("bytes", Json::Int(raw.len() as i64)),
                ("sha256", js(sha256::hex(&raw))),
            ]))
        } else {
            None
        };
        let transcript = transcript_record.unwrap_or_else(|| {
            Json::object([
                ("unavailable", Json::Bool(true)),
                (
                    "recorded_sha256",
                    attempt_obj
                        .get("transcript_sha256")
                        .cloned()
                        .unwrap_or(Json::Null),
                ),
            ])
        });
        attempts_out.push(Json::object([
            (
                "attempt_index",
                attempt_obj
                    .get("attempt_index")
                    .cloned()
                    .unwrap_or(Json::Null),
            ),
            (
                "constructor",
                attempt_obj
                    .get("constructor")
                    .cloned()
                    .unwrap_or(Json::Null),
            ),
            (
                "default_constructor",
                attempt_obj
                    .get("default_constructor")
                    .cloned()
                    .unwrap_or(Json::Null),
            ),
            (
                "explicit_constructor",
                attempt_obj
                    .get("explicit_constructor")
                    .cloned()
                    .unwrap_or(Json::Null),
            ),
            (
                "switch_kind",
                attempt_obj
                    .get("switch_kind")
                    .cloned()
                    .unwrap_or(Json::Null),
            ),
            (
                "automatic_retry",
                attempt_obj
                    .get("automatic_retry")
                    .cloned()
                    .unwrap_or(Json::Null),
            ),
            (
                "manual_switch",
                attempt_obj
                    .get("manual_switch")
                    .cloned()
                    .unwrap_or(Json::Null),
            ),
            (
                "hand_choice",
                attempt_obj
                    .get("hand_choice")
                    .cloned()
                    .unwrap_or(Json::Null),
            ),
            (
                "hand_choice_kind",
                attempt_obj
                    .get("hand_choice_kind")
                    .cloned()
                    .unwrap_or(Json::Null),
            ),
            (
                "status",
                attempt_obj.get("status").cloned().unwrap_or(Json::Null),
            ),
            (
                "kernel_rc",
                attempt_obj.get("kernel_rc").cloned().unwrap_or(Json::Null),
            ),
            (
                "adjudicator_rc",
                attempt_obj
                    .get("adjudicator_rc")
                    .cloned()
                    .unwrap_or(Json::Null),
            ),
            (
                "reason",
                attempt_obj.get("reason").cloned().unwrap_or(Json::Null),
            ),
            ("transcript", transcript),
        ]));
    }
    let record = Json::object([
        ("path", js(rel(&dest_ledger))),
        (
            "bytes",
            Json::Int(
                fs::metadata(&dest_ledger)
                    .map(|m| m.len() as i64)
                    .unwrap_or(0),
            ),
        ),
        ("sha256", js(sha256_file(&dest_ledger))),
        (
            "hand_choice_count",
            ledger
                .get("hand_choice_count")
                .cloned()
                .unwrap_or(Json::Null),
        ),
        ("attempts", Json::Arr(attempts_out)),
    ]);
    (Some(record), problems)
}

fn persist_capture_evidence(
    obs_dir: &Path,
    workdir: &Path,
    capture_log_path: &Path,
) -> Option<Json> {
    let mut transcript_record = None;
    let transcript_path = workdir.join("verdict.transcript");
    if transcript_path.is_file() {
        let raw = fs::read(&transcript_path).unwrap_or_default();
        let record_path = obs_dir.join("verdict.transcript.gz");
        let _ = fs::write(&record_path, gzip_compress(&raw));
        transcript_record = Some(Json::object([
            ("path", js(rel(&record_path))),
            ("encoding", js("gzip")),
            ("bytes", Json::Int(raw.len() as i64)),
            ("sha256", js(sha256::hex(&raw))),
        ]));
    }
    let _ = persist_attempt_evidence(obs_dir, workdir, false, None);
    if capture_log_path.is_file() {
        if let Ok(log) = fs::read(capture_log_path) {
            let gz_path = PathBuf::from(format!("{}.gz", capture_log_path.to_string_lossy()));
            let _ = fs::write(&gz_path, gzip_compress(&log));
            let _ = fs::remove_file(capture_log_path);
        }
    }
    transcript_record
}

// ---------------------------------------------------------------------------
// Adjudication event parsing
// ---------------------------------------------------------------------------

fn value_after_prefix<'a>(line: &'a str, key: &str) -> Option<&'a str> {
    let needle = format!("{key}=");
    let mut offset = 0usize;
    while let Some(found) = line[offset..].find(&needle) {
        let start = offset + found;
        let left_ok = start == 0
            || !line[..start]
                .chars()
                .next_back()
                .map(|c| c.is_ascii_alphanumeric() || c == '_')
                .unwrap_or(false);
        if left_ok {
            let after = &line[start + needle.len()..];
            if !after.is_empty() {
                let end = after
                    .char_indices()
                    .find(|(_, c)| c.is_whitespace())
                    .map(|(i, _)| i)
                    .unwrap_or(after.len());
                return Some(&after[..end]);
            }
        }
        offset = start + 1;
    }
    None
}

fn value_hex64(line: &str, key: &str) -> Option<String> {
    let needle = format!("{key}=");
    let mut offset = 0usize;
    while let Some(found) = line[offset..].find(&needle) {
        let start = offset + found;
        let left_ok = start == 0
            || !line[..start]
                .chars()
                .next_back()
                .map(|c| c.is_ascii_alphanumeric() || c == '_')
                .unwrap_or(false);
        if left_ok {
            let after = &line[start + needle.len()..];
            let after_bytes = after.as_bytes();
            if after_bytes.len() >= 64 && after_bytes[..64].iter().all(|b| b.is_ascii_hexdigit()) {
                let boundary = after_bytes.len() == 64
                    || !after_bytes
                        .get(64)
                        .map(|b| b.is_ascii_alphanumeric() || *b == b'_')
                        .unwrap_or(false);
                if boundary {
                    return Some(after[..64].to_string());
                }
            }
        }
        offset = start + 1;
    }
    None
}

fn value_mask(line: &str) -> Option<String> {
    let mut offset = 0usize;
    while let Some(found) = line[offset..].find("mask=[") {
        let start = offset + found;
        let left_ok = start == 0
            || !line[..start]
                .chars()
                .next_back()
                .map(|c| c.is_ascii_alphanumeric() || c == '_')
                .unwrap_or(false);
        if left_ok {
            let after = &line[start + "mask=[".len()..];
            if let Some(end) = after.find(']') {
                let inner = &after[..end];
                if inner
                    .chars()
                    .all(|c| c.is_ascii_digit() || c == ',' || c.is_whitespace())
                {
                    return Some(inner.to_string());
                }
            }
        }
        offset = start + 1;
    }
    None
}

fn last_manifest_value(text: &str, name: &str) -> Option<String> {
    let prefix = format!("{name}=");
    let mut value = None;
    for line in splitlines_py(text) {
        if let Some(rest) = line.strip_prefix(&prefix) {
            value = Some(rest.trim().to_string());
        }
    }
    value
}

fn parse_adjudication_event(text: &str) -> Option<BTreeMap<String, String>> {
    if reuse_guard::is_reused_text(text) {
        return None;
    }
    let checked: Vec<&str> = splitlines_py(text)
        .into_iter()
        .filter_map(|line| line.strip_prefix("CheckedVerdict "))
        .collect();
    if checked.len() != 1 {
        return None;
    }
    let line = checked[0];
    let mut parsed = BTreeMap::new();
    parsed.insert("checked_verdict".to_string(), line.to_string());
    if let Some(value) = value_after_prefix(line, "theorem") {
        parsed.insert("theorem".into(), value.to_string());
    }
    if let Some(value) = value_hex64(line, "conclusion_sha256") {
        parsed.insert("conclusion_sha256".into(), value);
    }
    if let Some(value) = value_hex64(line, "answer_sha256") {
        parsed.insert("answer_sha256".into(), value);
    }
    if let Some(value) = value_hex64(line, "object_sha256") {
        parsed.insert("object_sha256".into(), value);
    }
    if let Some(value) = value_after_prefix(line, "hyp") {
        parsed.insert("hyp".into(), value.to_string());
    }
    if let Some(value) = value_after_prefix(line, "frees") {
        parsed.insert("frees".into(), value.to_string());
    }
    if let Some(value) = value_mask(line) {
        parsed.insert("axiom_mask".into(), value);
    }
    if let Some(value) = value_after_prefix(line, "source") {
        parsed.insert("source".into(), value.to_string());
    }
    let mut banners: Vec<(i64, i64)> = Vec::new();
    for line in splitlines_py(text) {
        let mut parts = line.splitn(2, ": kernel rc=");
        let prefix = parts.next().unwrap_or("");
        if prefix != "sealed: ADMITTED" && prefix != "sealed: CHECKED" {
            continue;
        }
        let Some(rest) = parts.next() else {
            continue;
        };
        let Some((k, a)) = rest.split_once(", adjudicator rc=") else {
            continue;
        };
        if let (Ok(kernel), Ok(adj)) = (k.parse::<i64>(), a.parse::<i64>()) {
            banners.push((kernel, adj));
        }
    }
    if let Some((kernel_exit, adjudicator_exit)) = banners.last() {
        parsed.insert("kernel_exit".into(), kernel_exit.to_string());
        parsed.insert("adjudicator_exit".into(), adjudicator_exit.to_string());
    }
    for name in [
        "task",
        "kernel",
        "adjudicator",
        "answer_fed",
        "statement",
        "object",
        "expected_statement_sha256",
        "expected_object_sha256",
    ] {
        if let Some(value) = last_manifest_value(text, name) {
            parsed.insert(format!("manifest_{name}"), value);
        }
    }
    for name in ["answer_fed", "adjudicator", "statement", "object"] {
        if let Some(value) = parsed.get(&format!("manifest_{name}")).cloned() {
            if let Some(pos) = value.find("sha256=") {
                let after = &value[pos + "sha256=".len()..];
                if after.as_bytes().len() >= 64
                    && after.as_bytes()[..64].iter().all(|b| b.is_ascii_hexdigit())
                {
                    parsed.insert(format!("manifest_{name}_sha256"), after[..64].to_string());
                }
            }
        }
    }
    Some(parsed)
}

#[allow(clippy::too_many_arguments)]
fn adjudication_event_entry(
    rel_path: &str,
    text: &str,
    task: &str,
    certificate_sha: &str,
    statement_sha: &str,
    artifact_sha: &str,
    statement_file_sha: &str,
    adjudicator_sha: &str,
) -> (Json, Vec<String>) {
    if let Err(message) = reuse_guard::refuse_text("re_adjudicate adjudication", text) {
        return (Json::Null, vec![format!("adjudication:{message}")]);
    }
    let mut problems = Vec::new();
    let checked_count = splitlines_py(text)
        .iter()
        .filter(|line| line.starts_with("CheckedVerdict "))
        .count();
    if checked_count > 1 {
        return (
            Json::Null,
            vec![format!(
                "adjudication:ambiguous-checked-verdict-lines:{checked_count}"
            )],
        );
    }
    let banner_count = splitlines_py(text)
        .iter()
        .filter(|line| {
            line.starts_with("sealed: ADMITTED: kernel rc=")
                || line.starts_with("sealed: CHECKED: kernel rc=")
        })
        .count();
    if banner_count > 1 {
        return (
            Json::Null,
            vec![format!(
                "adjudication:ambiguous-sealed-banner:{banner_count}"
            )],
        );
    }
    let Some(parsed) = parse_adjudication_event(text) else {
        return (
            Json::Null,
            vec!["adjudication:no-checked-verdict-line".into()],
        );
    };
    let cert = certificate_sha.trim().to_ascii_lowercase();
    if !(cert.len() == 64 && cert.bytes().all(|b| b.is_ascii_hexdigit())) {
        problems.push(format!(
            "adjudication:certificate-digest-unavailable:{}",
            gov_util::py_repr(&cert)
        ));
    }
    let get = |key: &str| parsed.get(key).cloned().unwrap_or_default();
    let checks: Vec<(&str, String, String)> = vec![
        (
            "answer_sha256",
            get("answer_sha256").to_lowercase(),
            cert.clone(),
        ),
        (
            "answer_fed_sha256",
            get("manifest_answer_fed_sha256").to_lowercase(),
            cert.clone(),
        ),
        (
            "conclusion_sha256",
            get("conclusion_sha256").to_lowercase(),
            statement_sha.to_lowercase(),
        ),
        (
            "object_sha256",
            get("object_sha256").to_lowercase(),
            artifact_sha.to_lowercase(),
        ),
        (
            "expected_statement_sha256",
            get("manifest_expected_statement_sha256").to_lowercase(),
            statement_sha.to_lowercase(),
        ),
        (
            "expected_object_sha256",
            get("manifest_expected_object_sha256").to_lowercase(),
            artifact_sha.to_lowercase(),
        ),
        (
            "statement_file_sha256",
            get("manifest_statement_sha256").to_lowercase(),
            statement_file_sha.to_lowercase(),
        ),
        ("task", get("manifest_task"), task.to_string()),
        ("source", get("source"), task.to_string()),
        (
            "adjudicator_sha256",
            get("manifest_adjudicator_sha256").to_lowercase(),
            adjudicator_sha.to_lowercase(),
        ),
    ];
    for (label, got, want) in checks {
        if got != want {
            problems.push(format!(
                "adjudication:{label}-mismatch:event={}:record={}",
                gov_util::py_repr(&got),
                gov_util::py_repr(&want)
            ));
        }
    }
    if parsed.get("hyp").map(String::as_str) != Some("0")
        || parsed.get("frees").map(String::as_str) != Some("0")
    {
        problems.push(format!(
            "adjudication:not-closed:hyp={}:frees={}",
            py_json_repr(parsed.get("hyp").map(|s| Json::Str(s.clone())).as_ref()),
            py_json_repr(parsed.get("frees").map(|s| Json::Str(s.clone())).as_ref())
        ));
    }
    let mask = parsed
        .get("axiom_mask")
        .map(|s| s.chars().filter(|c| !c.is_whitespace()).collect::<String>())
        .unwrap_or_default();
    if mask != "1,2,3" {
        problems.push(format!(
            "adjudication:axiom-mask:{}",
            gov_util::py_repr(&mask)
        ));
    }
    let kernel_exit = parsed
        .get("kernel_exit")
        .and_then(|s| s.parse::<i64>().ok());
    let adjudicator_exit = parsed
        .get("adjudicator_exit")
        .and_then(|s| s.parse::<i64>().ok());
    if kernel_exit != Some(0) || adjudicator_exit != Some(0) {
        problems.push(format!(
            "adjudication:nonzero-exit:kernel={}:adjudicator={}",
            py_json_repr(kernel_exit.map(Json::Int).as_ref()),
            py_json_repr(adjudicator_exit.map(Json::Int).as_ref())
        ));
    }
    let entry = Json::object([
        ("path", js(rel_path)),
        ("encoding", js("gzip")),
        ("bytes", Json::Int(text.as_bytes().len() as i64)),
        ("sha256", js(evidence_keys::text_sha256(text))),
        ("task", js(task)),
        ("answer_sha256", js(cert)),
        ("conclusion_sha256", js(statement_sha.trim().to_lowercase())),
        ("object_sha256", js(artifact_sha.trim().to_lowercase())),
        (
            "statement_file_sha256",
            js(statement_file_sha.trim().to_lowercase()),
        ),
        (
            "adjudicator_sha256",
            js(adjudicator_sha.trim().to_lowercase()),
        ),
        (
            "kernel_path",
            js(parsed.get("manifest_kernel").cloned().unwrap_or_default()),
        ),
        (
            "adjudicator_exit",
            adjudicator_exit.map(Json::Int).unwrap_or(Json::Null),
        ),
        (
            "kernel_exit",
            kernel_exit.map(Json::Int).unwrap_or(Json::Null),
        ),
        (
            "checked_verdict",
            js(parsed.get("checked_verdict").cloned().unwrap_or_default()),
        ),
    ]);
    (entry, problems)
}

// ---------------------------------------------------------------------------
// Verdict parsing
// ---------------------------------------------------------------------------

pub fn parse_verdict_line(text: &str) -> Option<BTreeMap<String, String>> {
    if reuse_guard::is_reused_text(text) {
        return None;
    }
    let matches: Vec<&str> = splitlines_py(text)
        .into_iter()
        .filter_map(|line| line.strip_prefix("===VERDICT=== "))
        .filter(|rest| !rest.is_empty())
        .collect();
    if matches.len() != 1 {
        return None;
    }
    let mut fields = BTreeMap::new();
    for part in matches[0].split_whitespace() {
        if let Some((key, value)) = part.split_once('=') {
            fields.insert(key.to_string(), value.to_string());
        }
    }
    Some(fields)
}

// ---------------------------------------------------------------------------
// Capture orchestration
// ---------------------------------------------------------------------------

struct CliArgs {
    tasks: Vec<String>,
    tasks_file: Option<String>,
    sample: bool,
    out_dir: PathBuf,
    cap: String,
    timeout: i64,
    limit: Option<usize>,
    force: bool,
    current_artifact: bool,
    admit_only: bool,
}

struct CaptureArgs<'a> {
    cap: &'a str,
    timeout: i64,
    current_artifact: bool,
}

fn refuse_payload(
    task: &str,
    obs_dir: &Path,
    observation_path: &Path,
    reason: &str,
    extra: Vec<(&str, Json)>,
) -> Json {
    println!("  refuse {task}: {reason}");
    let mut map = BTreeMap::new();
    map.insert("task".into(), js(task));
    map.insert("status".into(), js("refused"));
    map.insert("reason".into(), js(reason));
    map.insert(
        "observation".into(),
        if observation_path.exists() {
            js(rel(observation_path))
        } else {
            Json::Null
        },
    );
    for (key, value) in extra {
        map.insert(key.to_string(), value);
    }
    let payload = Json::Obj(map);
    let _ = write_refusal(obs_dir, &payload);
    payload
}

fn csv_get<'a>(
    map: &'a BTreeMap<String, BTreeMap<String, String>>,
    task: &str,
    field: &str,
) -> Option<&'a str> {
    map.get(task)
        .and_then(|row| row.get(field))
        .map(String::as_str)
}

pub(crate) fn load_exec_ctor(
    workdir: &Path,
    capture_log: &str,
    require_ledger: bool,
) -> Result<Json, String> {
    let ledger_path = workdir.join("attempt-ledger.json");
    if ledger_path.is_file() {
        let (ledger, problems) =
            validate_ledger_file(&ledger_path, Some(&workdir.to_string_lossy()), true, None);
        if !problems.is_empty() {
            let mut detail: Vec<String> = problems.iter().take(3).cloned().collect();
            return Err(format!(
                "attempt-ledger-invalid:{}",
                detail.drain(..).collect::<Vec<_>>().join(";")
            ));
        }
        let ledger = ledger.unwrap_or(Json::Null);
        let attempts = ledger
            .get("attempts")
            .and_then(Json::as_array)
            .map(|items| items.to_vec())
            .unwrap_or_default();
        let last = attempts
            .last()
            .and_then(Json::as_obj)
            .cloned()
            .unwrap_or_default();
        let any = |field: &str| -> bool {
            attempts
                .iter()
                .any(|item| matches!(item.get(field), Some(Json::Bool(true))))
        };
        return Ok(Json::object([
            (
                "exec_ctor",
                last.get("constructor").cloned().unwrap_or(Json::Null),
            ),
            (
                "exec_ctor_retried",
                Json::Bool(
                    last.get("automatic_retry")
                        .and_then(Json::as_bool)
                        .unwrap_or(false),
                ),
            ),
            ("exec_ctor_attempts", Json::Int(attempts.len() as i64)),
            (
                "exec_ctor_switch_kind",
                last.get("switch_kind").cloned().unwrap_or(Json::Null),
            ),
            (
                "exec_ctor_automatic_retry",
                Json::Bool(any("automatic_retry")),
            ),
            ("exec_ctor_manual_switch", Json::Bool(any("manual_switch"))),
            ("exec_ctor_hand_choice", Json::Bool(any("hand_choice"))),
            (
                "exec_ctor_hand_choice_count",
                ledger
                    .get("hand_choice_count")
                    .cloned()
                    .unwrap_or(Json::Int(0)),
            ),
            ("attempt_ledger", js(rel(&ledger_path))),
            ("attempt_ledger_sha256", js(sha256_file(&ledger_path))),
        ]));
    }
    if require_ledger {
        return Err(format!("attempt-ledger-missing:{}", ledger_path.display()));
    }
    let mut ctor = exec_ctor_from_manifest(workdir);
    let mut retried = 0i64;
    let mut attempts = 1i64;
    let needle = "===EXEC CTOR=== ctor=";
    let mut offset = 0usize;
    while let Some(found) = capture_log[offset..].find(needle) {
        let start = offset + found + needle.len();
        let rest = &capture_log[start..];
        let mut parts = rest.split_whitespace();
        let ctor_value = parts.next().unwrap_or("");
        let retried_part = parts.next().unwrap_or("");
        if let Some(retried_text) = retried_part.strip_prefix("retried=") {
            if let Ok(value) = retried_text.parse::<i64>() {
                ctor = Some(ctor_value.to_string());
                retried = value;
                attempts = 1 + retried;
            }
        }
        offset = start;
    }
    Ok(Json::object([
        ("exec_ctor", ctor.map(js).unwrap_or(Json::Null)),
        ("exec_ctor_retried", Json::Bool(retried != 0)),
        ("exec_ctor_attempts", Json::Int(attempts)),
    ]))
}

fn find_peaks(capture_log: &str) -> Option<(i64, i64)> {
    let mut last: Option<(i64, i64)> = None;
    for line in splitlines_py(capture_log) {
        if !line.starts_with(PEAK_RE_PREFIX) {
            continue;
        }
        let Some(pos) = line.find("sampled_group_peak_rss_kb=") else {
            continue;
        };
        let after = &line[pos + "sampled_group_peak_rss_kb=".len()..];
        let peak_text: String = after.chars().take_while(|c| c.is_ascii_digit()).collect();
        let Some(mid_pos) = line.find("max_process_vmhwm_kb=") else {
            continue;
        };
        let hwm_text: String = line[mid_pos + "max_process_vmhwm_kb=".len()..]
            .chars()
            .take_while(|c| c.is_ascii_digit())
            .collect();
        if let (Ok(peak), Ok(hwm)) = (peak_text.parse::<i64>(), hwm_text.parse::<i64>()) {
            last = Some((peak, hwm));
        }
    }
    last
}

fn capture_task(task: &str, args: &CaptureArgs<'_>, inputs: &Inputs, out_dir: &Path) -> Json {
    let arch = task.split('.').next().unwrap_or("");
    let obs_dir = out_dir.join(slug(task));
    let _ = fs::create_dir_all(&obs_dir);
    let observation_path = obs_dir.join("observation.json");

    if csv_get(&inputs.coverage, task, "status") != Some("official_accepted") {
        return refuse_payload(
            task,
            &obs_dir,
            &observation_path,
            "not-official-accepted",
            vec![],
        );
    }
    let Some(_artifact_row) = inputs.artifacts.get(task) else {
        return refuse_payload(
            task,
            &obs_dir,
            &observation_path,
            "no-artifact-binding",
            vec![],
        );
    };
    let expected_sha_opt = inputs
        .expected
        .get(task)
        .and_then(|row| row.get("expected_statement_sha256"))
        .map(|s| s.as_str())
        .unwrap_or("");
    if !evidence_keys::is_hex64(Some(expected_sha_opt)) {
        return refuse_payload(
            task,
            &obs_dir,
            &observation_path,
            "no-expected-statement-digest",
            vec![],
        );
    }
    let statement_source = csv_get(&inputs.expected, task, "statement_source").unwrap_or("");
    if !statement_source.starts_with(".bench/problems.json#") {
        return refuse_payload(
            task,
            &obs_dir,
            &observation_path,
            &format!("unsupported-statement-source:{statement_source}"),
            vec![],
        );
    }
    let audit_answer = inputs
        .audit
        .get(task)
        .and_then(|row| row.get("answer_sha256"))
        .and_then(Json::as_str)
        .unwrap_or("");
    if !evidence_keys::is_hex64(Some(audit_answer)) {
        return refuse_payload(
            task,
            &obs_dir,
            &observation_path,
            "no-audited-answer-identity",
            vec![],
        );
    }
    if arch != "arm" && arch != "x86" {
        return refuse_payload(
            task,
            &obs_dir,
            &observation_path,
            &format!("unsupported-arch:{arch}"),
            vec![],
        );
    }
    let Some(replay_row) = inputs.replay.get(task) else {
        return refuse_payload(
            task,
            &obs_dir,
            &observation_path,
            "no-dependency-closed-replay-row",
            vec![],
        );
    };
    if replay_row.get_str("status") != Some("PASS") {
        return refuse_payload(
            task,
            &obs_dir,
            &observation_path,
            "no-dependency-closed-replay-row",
            vec![],
        );
    }
    let mask_ok = replay_row
        .get("axiom_mask_ids")
        .and_then(Json::as_array)
        .map(|items| {
            items.len() == evidence_keys::FOUNDATIONAL_MASK.len()
                && items
                    .iter()
                    .zip(evidence_keys::FOUNDATIONAL_MASK.iter())
                    .all(|(item, expected)| item.as_i64() == Some(*expected))
        })
        .unwrap_or(false);
    if !mask_ok {
        return refuse_payload(
            task,
            &obs_dir,
            &observation_path,
            &format!(
                "replay-mask:{}",
                py_json_repr(replay_row.get("axiom_mask_ids"))
            ),
            vec![],
        );
    }
    if replay_row.get("nhyps").and_then(Json::as_i64) != Some(0)
        || replay_row.get("nfrees").and_then(Json::as_i64) != Some(0)
    {
        return refuse_payload(
            task,
            &obs_dir,
            &observation_path,
            "replay-not-hypothesis-free",
            vec![],
        );
    }
    let object_path_recorded = csv_get(&inputs.artifacts, task, "object_path").unwrap_or("");
    let artifact_path = root_dir().join(object_path_recorded);
    if !artifact_path.is_file() {
        return refuse_payload(
            task,
            &obs_dir,
            &observation_path,
            &format!("artifact-missing:{object_path_recorded}"),
            vec![],
        );
    }
    let artifact_sha = sha256_file(&artifact_path);
    let artifact_sha_recorded = csv_get(&inputs.artifacts, task, "object_sha256")
        .unwrap_or("")
        .trim()
        .to_ascii_lowercase();
    if artifact_sha != artifact_sha_recorded {
        return refuse_payload(
            task,
            &obs_dir,
            &observation_path,
            &format!(
                "artifact-sha256-mismatch:recorded={}:actual={artifact_sha}",
                csv_get(&inputs.artifacts, task, "object_sha256").unwrap_or("")
            ),
            vec![],
        );
    }
    let emitted_path = obs_dir.join("emitted.answer");
    let emission_row = inputs.emission.get(task);
    let (emit_rc, emit_command) = match emit_answer(
        task,
        arch,
        &emitted_path,
        &obs_dir.join("emit.log"),
        emission_row,
    ) {
        Ok(value) => value,
        Err(error) => {
            return refuse_payload(
                task,
                &obs_dir,
                &observation_path,
                &format!("emitter-command-unusable:{error}"),
                vec![],
            )
        }
    };
    if emit_rc != 0 {
        return refuse_payload(
            task,
            &obs_dir,
            &observation_path,
            &format!("emitter-refused:rc={emit_rc}"),
            vec![],
        );
    }
    let answer_sha = sha256_file(&emitted_path);
    let audited = audit_answer.trim().to_ascii_lowercase();
    let mut certificate_origin = "audited";
    let mut certificate_supersedes: Option<Json> = None;
    if answer_sha != audited {
        if !args.current_artifact {
            return refuse_payload(
                task,
                &obs_dir,
                &observation_path,
                &format!("emitted-answer-differs-from-audit:emitted={answer_sha}:audit={audited}"),
                vec![],
            );
        }
        let census_marks = csv_get(&inputs.emission, task, "matches")
            .unwrap_or("")
            .trim()
            .to_string();
        let census_emitted = csv_get(&inputs.emission, task, "emitted_sha256")
            .unwrap_or("")
            .trim()
            .to_ascii_lowercase();
        let census_audit = csv_get(&inputs.emission, task, "audit_sha256")
            .unwrap_or("")
            .trim()
            .to_ascii_lowercase();
        if census_marks != "no" {
            return refuse_payload(
                task,
                &obs_dir,
                &observation_path,
                &format!(
                    "emitted-answer-differs-without-different-emission-census:census-matches={}:emitted={answer_sha}:audit={audited}",
                    gov_util::py_repr(&census_marks)
                ),
                vec![],
            );
        }
        if census_emitted != answer_sha {
            return refuse_payload(
                task,
                &obs_dir,
                &observation_path,
                &format!(
                    "current-emission-disagrees-with-census:live={answer_sha}:census={census_emitted}"
                ),
                vec![],
            );
        }
        if census_audit != audited {
            return refuse_payload(
                task,
                &obs_dir,
                &observation_path,
                &format!("census-audit-disagrees-with-audit:census={census_audit}:audit={audited}"),
                vec![],
            );
        }
        certificate_origin = "current-emission";
        certificate_supersedes = Some(Json::object([
            ("historical_audit_answer_sha256", js(audited.clone())),
            ("current_emission_sha256", js(answer_sha.clone())),
            ("emission_row_matches", js(census_marks)),
            ("claim", js("E11.60.1-current-artifact")),
            (
                "reason",
                js("the audited certificate is not reproduced by the current emitter; the current emission was re-adjudicated against the same approved statement and object, and supersedes only for the current-artifact claim"),
            ),
        ]));
    }
    let replay_answer = replay_row
        .get("answer_sha256")
        .and_then(Json::as_str)
        .unwrap_or("")
        .trim()
        .to_ascii_lowercase();
    if !replay_answer.is_empty() && replay_answer != audited {
        return refuse_payload(
            task,
            &obs_dir,
            &observation_path,
            &format!("replay-answer-differs-from-audit:replay={replay_answer}:audit={audited}"),
            vec![],
        );
    }
    let answer_path = obs_dir.join("answer.fed");
    if let Err(error) = fs::copy(&emitted_path, &answer_path) {
        return refuse_payload(
            task,
            &obs_dir,
            &observation_path,
            &format!("answer-copy-changed-bytes:{error}"),
            vec![],
        );
    }
    if sha256_file(&answer_path) != answer_sha {
        return refuse_payload(
            task,
            &obs_dir,
            &observation_path,
            "answer-copy-changed-bytes",
            vec![],
        );
    }
    let statement_path = obs_dir.join("statement.txt");
    if let Err(error) = copy_statement(task, &statement_path) {
        return refuse_payload(
            task,
            &obs_dir,
            &observation_path,
            &format!("statement-extraction-failed:{error}"),
            vec![],
        );
    }
    let statement_sha = sha256_file(&statement_path);
    let expected_sha = expected_sha_opt.trim().to_ascii_lowercase();

    let (free_text, available_g) = free_g();
    let Some(available_g) = available_g else {
        return refuse_payload(
            task,
            &obs_dir,
            &observation_path,
            "free-g-unreadable",
            vec![],
        );
    };
    let cap_value = match cap_gb(args.cap) {
        Ok(value) => value,
        Err(error) => {
            return refuse_payload(
                task,
                &obs_dir,
                &observation_path,
                &format!("invalid-cap:{error}"),
                vec![],
            )
        }
    };
    if available_g < 3 * cap_value {
        return refuse_payload(
            task,
            &obs_dir,
            &observation_path,
            &format!(
                "insufficient-memory:available={available_g}G:cap={}:need>={}G",
                args.cap,
                3 * cap_value
            ),
            vec![],
        );
    }
    let workdir = capture_work().join(slug(task));
    if workdir.is_dir() {
        let _ = fs::remove_dir_all(&workdir);
    }
    let _ = fs::create_dir_all(&workdir);
    let statement_path_str = statement_path.to_string_lossy().into_owned();
    let answer_path_str = answer_path.to_string_lossy().into_owned();
    let workdir_str = workdir.to_string_lossy().into_owned();
    let mut capture_command = vec![
        capture_path().to_string_lossy().into_owned(),
        "--task".into(),
        task.into(),
        "--arch".into(),
        arch.into(),
        "--statement".into(),
        statement_path_str,
        "--library-dir".into(),
        library_dir().to_string_lossy().into_owned(),
        "--answer".into(),
        answer_path_str,
        "--cap".into(),
        args.cap.into(),
        "--timeout".into(),
        args.timeout.to_string(),
        "--workdir".into(),
        workdir_str,
    ];
    let extra_module = helper_module(task);
    if let Some(module) = extra_module {
        capture_command.push("--extra-module".into());
        capture_command.push(module.into());
    }
    let capture_log_path = obs_dir.join("capture.log");
    println!("  $ {}", capture_command.join(" "));
    let _ = fs::write(
        &capture_log_path,
        format!("$ {}\n", capture_command.join(" ")),
    );
    let log_file = fs::OpenOptions::new()
        .append(true)
        .open(&capture_log_path)
        .ok();
    let capture_rc: Option<i32> = if let Some(log_file) = log_file {
        match (|| -> Result<std::process::ExitStatus, std::io::Error> {
            let stdout = log_file.try_clone()?;
            let stderr = log_file.try_clone()?;
            Command::new(&capture_command[0])
                .args(&capture_command[1..])
                .current_dir(root_dir())
                .stdout(Stdio::from(stdout))
                .stderr(Stdio::from(stderr))
                .status()
        })() {
            Ok(status) => status.code(),
            Err(_) => None,
        }
    } else {
        None
    };
    if capture_rc != Some(0) {
        let tail = fs::read_to_string(&capture_log_path)
            .map(|text| {
                let lines: Vec<&str> = splitlines_py(text.trim());
                lines
                    .iter()
                    .rev()
                    .take(3)
                    .rev()
                    .copied()
                    .collect::<Vec<_>>()
                    .join(" | ")
            })
            .unwrap_or_default();
        let transcript_record = persist_capture_evidence(&obs_dir, &workdir, &capture_log_path);
        let mut extra = Vec::new();
        if let Some(record) = transcript_record {
            extra.push(("refusal_transcript", record));
        }
        let rc_text = capture_rc
            .map(|rc| rc.to_string())
            .unwrap_or_else(|| "None".into());
        return refuse_payload(
            task,
            &obs_dir,
            &observation_path,
            &format!("capture-refused:rc={rc_text}:{tail}"),
            extra,
        );
    }
    let capture_log = fs::read_to_string(&capture_log_path).unwrap_or_default();
    if !has_verdict_line(&capture_log) {
        persist_capture_evidence(&obs_dir, &workdir, &capture_log_path);
        return refuse_payload(
            task,
            &obs_dir,
            &observation_path,
            "capture-log-without-admission-line",
            vec![],
        );
    }
    let ledger_path = workdir.join("attempt-ledger.json");
    if !ledger_path.is_file() {
        persist_capture_evidence(&obs_dir, &workdir, &capture_log_path);
        return refuse_payload(
            task,
            &obs_dir,
            &observation_path,
            "capture-wrote-no-attempt-ledger",
            vec![],
        );
    }
    let (_ledger_doc, ledger_problems) = validate_ledger_file(
        &ledger_path,
        Some(&workdir.to_string_lossy()),
        true,
        Some("checked"),
    );
    if !ledger_problems.is_empty() {
        persist_capture_evidence(&obs_dir, &workdir, &capture_log_path);
        return refuse_payload(
            task,
            &obs_dir,
            &observation_path,
            &format!(
                "attempt-ledger-invalid:{}",
                ledger_problems
                    .iter()
                    .take(3)
                    .cloned()
                    .collect::<Vec<_>>()
                    .join(";")
            ),
            vec![],
        );
    }
    let gz_capture = PathBuf::from(format!("{}.gz", capture_log_path.to_string_lossy()));
    let _ = fs::write(&gz_capture, gzip_compress(capture_log.as_bytes()));
    let _ = fs::remove_file(&capture_log_path);

    let transcript_path = workdir.join("verdict.transcript");
    if !transcript_path.is_file() {
        return refuse_payload(
            task,
            &obs_dir,
            &observation_path,
            "capture-wrote-no-transcript",
            vec![],
        );
    }
    let transcript_raw = fs::read(&transcript_path).unwrap_or_default();
    let transcript_text = String::from_utf8_lossy(&transcript_raw).into_owned();
    if let Err(message) = reuse_guard::refuse_text("re_adjudicate transcript", &transcript_text) {
        return refuse_payload(
            task,
            &obs_dir,
            &observation_path,
            "reused-evidence-refused",
            vec![("detail", js(message))],
        );
    }
    let transcript_sha = sha256::hex(&transcript_raw);
    let transcript_record_path = obs_dir.join("verdict.transcript.gz");
    let _ = fs::write(&transcript_record_path, gzip_compress(&transcript_raw));
    let Some(verdict_line) = parse_verdict_line(&transcript_text) else {
        return refuse_payload(
            task,
            &obs_dir,
            &observation_path,
            "transcript-without-verdict-line",
            vec![],
        );
    };
    let verdict_get = |key: &str| verdict_line.get(key).map(String::as_str).unwrap_or("");
    if verdict_get("status") != "checked" {
        return refuse_payload(
            task,
            &obs_dir,
            &observation_path,
            &format!(
                "verdict-status:{}",
                gov_util::py_repr(verdict_get("status"))
            ),
            vec![],
        );
    }
    if verdict_get("conclusion_sha256").to_lowercase() != expected_sha {
        return refuse_payload(
            task,
            &obs_dir,
            &observation_path,
            &format!(
                "verdict-conclusion-mismatch:transcript={}:expected={expected_sha}",
                verdict_get("conclusion_sha256")
            ),
            vec![],
        );
    }
    if verdict_get("object_sha256").to_lowercase() != artifact_sha {
        return refuse_payload(
            task,
            &obs_dir,
            &observation_path,
            &format!(
                "verdict-object-mismatch:transcript={}:artifact={artifact_sha}",
                verdict_get("object_sha256")
            ),
            vec![],
        );
    }
    if verdict_get("hyp") != "0" || verdict_get("frees") != "0" {
        return refuse_payload(
            task,
            &obs_dir,
            &observation_path,
            &format!(
                "verdict-not-closed:hyp={}:frees={}",
                verdict_get("hyp"),
                verdict_get("frees")
            ),
            vec![],
        );
    }
    if verdict_get("axiom_mask") != "1,2,3" {
        return refuse_payload(
            task,
            &obs_dir,
            &observation_path,
            &format!("verdict-mask:{}", verdict_get("axiom_mask")),
            vec![],
        );
    }
    let expected_theorem = task.rsplit('.').next().unwrap_or("");
    if verdict_get("theorem") != expected_theorem {
        return refuse_payload(
            task,
            &obs_dir,
            &observation_path,
            &format!("verdict-theorem:{}", verdict_get("theorem")),
            vec![],
        );
    }
    let peak = find_peaks(&capture_log).map(|(sampled, hwm)| {
        Json::object([
            ("sampled_group_peak_rss_kb", Json::Int(sampled)),
            ("max_process_vmhwm_kb", Json::Int(hwm)),
        ])
    });
    let run_dir = obs_dir.join("run");
    let _ = fs::create_dir_all(&run_dir);
    for name in [
        "sealed.ml",
        "sealed.mli",
        "setup.stub",
        "manifest.txt",
        "sealed.attempt1.ml",
        "manifest.attempt1.txt",
        "sealed.attempt2.ml",
        "manifest.attempt2.txt",
    ] {
        let source = workdir.join(name);
        if source.is_file() {
            let _ = fs::copy(&source, run_dir.join(name));
        }
    }
    let (attempt_evidence, attempt_problems) =
        persist_attempt_evidence(&obs_dir, &workdir, true, Some("checked"));
    if !attempt_problems.is_empty() {
        return refuse_payload(
            task,
            &obs_dir,
            &observation_path,
            &format!(
                "attempt-evidence-invalid:{}",
                attempt_problems
                    .iter()
                    .take(3)
                    .cloned()
                    .collect::<Vec<_>>()
                    .join(";")
            ),
            vec![],
        );
    }

    let engine_binaries = vec![
        entry(
            &adjudicator_path(),
            &[
                ("name", js("adjudicate")),
                ("role", js("verdict-adjudicator")),
            ],
        )
        .unwrap_or(Json::Null),
        entry(
            &hol_dir().join("_opam/bin/ocamlc"),
            &[("name", js("ocamlc")), ("role", js("unit-typechecker"))],
        )
        .unwrap_or(Json::Null),
        entry(
            &hol_dir().join("_opam/bin/ocamlopt.byte"),
            &[
                ("name", js("ocamlopt.byte")),
                ("role", js("kernel-compiler")),
            ],
        )
        .unwrap_or(Json::Null),
        entry(
            &hol_dir().join("_opam/bin/ocamlfind"),
            &[("name", js("ocamlfind")), ("role", js("linker-driver"))],
        )
        .unwrap_or(Json::Null),
        entry(
            &workdir.join("sealed.exe"),
            &[("name", js("sealed")), ("role", js("kernel-runner"))],
        )
        .unwrap_or(Json::Null),
        entry(
            &tools_dir().join("cap.sh"),
            &[("name", js("cap.sh")), ("role", js("resource-wrapper"))],
        )
        .unwrap_or(Json::Null),
    ];
    let cargo_lock = entry(&root_dir().join("Cargo.lock"), &[]).unwrap_or(Json::Null);
    let dependency_closure = match inputs.frozen.get("dependency_closure") {
        Some(Json::Arr(items)) => Json::Arr(items.clone()),
        _ => Json::Arr(Vec::new()),
    };
    let engine_doc = Json::object([
        ("engine_binaries", Json::Arr(engine_binaries.clone())),
        ("cargo_lock", cargo_lock),
        ("dependency_closure", dependency_closure),
    ]);
    let Some(engine_sha) = evidence_keys::engine_identity_from_doc(&engine_doc) else {
        return refuse_payload(
            task,
            &obs_dir,
            &observation_path,
            "engine-identity-unavailable",
            vec![],
        );
    };
    let mut driver = entry(
        &capture_path(),
        &[
            ("name", js("sealed_capture")),
            ("role", js("capture-driver")),
            ("in_identity", Json::Bool(false)),
        ],
    )
    .unwrap_or_else(|_| Json::object([("present", Json::Bool(false))]));
    if let Some(obj) = driver.as_obj_mut() {
        let digest = obj.get("sha256").cloned().unwrap_or(Json::Null);
        obj.insert("sha256_at_capture".into(), digest);
        obj.insert("sha256_current".into(), js(sha256_file(&capture_path())));
    }
    let emitter_raw = emit_command.first().cloned().unwrap_or_default();
    let emitter_path = if Path::new(&emitter_raw).is_absolute() {
        PathBuf::from(&emitter_raw)
    } else {
        root_dir().join(&emitter_raw)
    };
    let emitter_record = if emitter_path.is_file() {
        let name = emitter_path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("")
            .to_string();
        entry(
            &emitter_path,
            &[("name", js(name)), ("role", js("answer-emitter"))],
        )
        .unwrap_or(Json::Null)
    } else {
        let name = emitter_path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("")
            .to_string();
        Json::object([
            ("path", js(rel(&emitter_path))),
            ("present", Json::Bool(false)),
            ("name", js(name)),
            ("role", js("answer-emitter")),
        ])
    };
    let capture_log_record_path =
        PathBuf::from(format!("{}.gz", capture_log_path.to_string_lossy()));
    let adjudicator_sha = engine_binaries
        .first()
        .and_then(|value| value.get("sha256"))
        .and_then(Json::as_str)
        .unwrap_or("")
        .to_string();
    let (adjudication_entry, adjudication_problems) = adjudication_event_entry(
        &rel(&capture_log_record_path),
        &capture_log,
        task,
        &answer_sha,
        &expected_sha,
        &artifact_sha,
        &statement_sha,
        &adjudicator_sha,
    );
    if !adjudication_problems.is_empty() {
        return refuse_payload(
            task,
            &obs_dir,
            &observation_path,
            &format!(
                "adjudication-event-mismatch:{}",
                adjudication_problems
                    .iter()
                    .take(3)
                    .cloned()
                    .collect::<Vec<_>>()
                    .join("; ")
            ),
            vec![],
        );
    }
    let hol_entry = |path: PathBuf, name: &str| -> Json {
        entry(&path, &[("name", js(name))]).unwrap_or(Json::Null)
    };
    let mut library = vec![
        hol_entry(hol_dir().join("hol_lib.cmxa"), "hol_lib.cmxa"),
        entry(
            &library_dir().join("x25_defs.cmx"),
            &[("name", js("x25_defs.cmx"))],
        )
        .unwrap_or(Json::Null),
        entry(
            &library_dir().join("x25_defs.cmi"),
            &[("name", js("x25_defs.cmi"))],
        )
        .unwrap_or(Json::Null),
        entry(
            &library_dir().join("x25_defs.ml"),
            &[("name", js("x25_defs.ml"))],
        )
        .unwrap_or(Json::Null),
        entry(
            &library_dir().join(format!("x25_prelude_{arch}.cmx")),
            &[("name", js(format!("x25_prelude_{arch}.cmx")))],
        )
        .unwrap_or(Json::Null),
        entry(
            &library_dir().join(format!("x25_prelude_{arch}.cmi")),
            &[("name", js(format!("x25_prelude_{arch}.cmi")))],
        )
        .unwrap_or(Json::Null),
        entry(
            &library_dir().join(format!("x25_prelude_{arch}.ml")),
            &[("name", js(format!("x25_prelude_{arch}.ml")))],
        )
        .unwrap_or(Json::Null),
    ];
    if let Some(module) = extra_module {
        for extension in ["cmx", "cmi", "ml"] {
            let helper_path = library_dir().join(format!("{module}.{extension}"));
            if helper_path.is_file() {
                library.push(
                    entry(
                        &helper_path,
                        &[
                            ("name", js(format!("{module}.{extension}"))),
                            ("role", js("approved-helper-definitions")),
                        ],
                    )
                    .unwrap_or(Json::Null),
                );
            }
        }
    }
    let hol_doc = Json::object([
        ("entry_point", hol_entry(hol_dir().join("hol.sh"), "hol.sh")),
        ("library", Json::Arr(library)),
    ]);
    let kernel_library = vec![
        entry(
            &tools_dir().join("w1_hol_capture.ml"),
            &[
                ("name", js("w1_hol_capture.ml")),
                ("role", js("structured-verdict-producer-source")),
            ],
        )
        .unwrap_or(Json::Null),
        entry(
            &run_dir.join("sealed.ml"),
            &[("name", js("sealed.ml")), ("role", js("run-script"))],
        )
        .unwrap_or(Json::Null),
        entry(
            &run_dir.join("sealed.mli"),
            &[("name", js("sealed.mli")), ("role", js("run-interface"))],
        )
        .unwrap_or(Json::Null),
        entry(
            &run_dir.join("setup.stub"),
            &[("name", js("setup.stub")), ("role", js("object-binding"))],
        )
        .unwrap_or(Json::Null),
    ];
    let kernel_doc = Json::object([
        ("hol", hol_doc),
        ("kernel_library", Json::Arr(kernel_library)),
    ]);
    let Some(kernel_sha) = evidence_keys::kernel_identity_from_doc(&kernel_doc) else {
        return refuse_payload(
            task,
            &obs_dir,
            &observation_path,
            "kernel-identity-unavailable",
            vec![],
        );
    };
    let manifest_target = inputs
        .frozen
        .get("manifest_sha256")
        .and_then(Json::as_str)
        .unwrap_or("")
        .trim()
        .to_ascii_lowercase();
    if engine_sha == manifest_target || kernel_sha == manifest_target {
        return refuse_payload(
            task,
            &obs_dir,
            &observation_path,
            "identity-borrows-target-manifest",
            vec![],
        );
    }
    let semantics = match resolve_semantics_model(&root_dir(), arch) {
        Ok(model) => model,
        Err(reason) => return refuse_payload(task, &obs_dir, &observation_path, &reason, vec![]),
    };
    let semantics_path = semantics.path.clone();
    let semantics_sha = semantics.sha256.clone();
    let targets_path = root_dir().join("research/sealed/targets.json");
    let targets_sha = sha256_file(&targets_path);
    if targets_sha != manifest_target {
        return refuse_payload(
            task,
            &obs_dir,
            &observation_path,
            &format!(
                "target-manifest-sha256-mismatch:actual={targets_sha}:frozen={manifest_target}"
            ),
            vec![],
        );
    }
    let dependency_sha = evidence_keys::foundational_dependency_digest();
    let components = Json::object([
        ("artifact", js(artifact_sha.clone())),
        ("statement", js(expected_sha.clone())),
        ("certificate", js(answer_sha.clone())),
        ("semantics", js(semantics_sha)),
        ("dependencies", js(dependency_sha.clone())),
        ("target_manifest", js(targets_sha)),
        ("engine", js(engine_sha.clone())),
        ("kernel", js(kernel_sha.clone())),
    ]);
    let (proof_key, proof_reason) = evidence_keys::compute_evidence_key(&components, None);
    if !evidence_keys::is_hex64(Some(&proof_key)) {
        return refuse_payload(
            task,
            &obs_dir,
            &observation_path,
            &format!("K_proof-unavailable:{proof_reason}"),
            vec![],
        );
    }
    let mask_json = Json::array(
        evidence_keys::FOUNDATIONAL_MASK
            .iter()
            .map(|v| Json::Int(*v)),
    );
    let observation_fields = Json::object([
        ("task", js(task)),
        ("status", js("checked")),
        ("answer_sha256", js(answer_sha.clone())),
        ("axiom_mask_ids", mask_json.clone()),
        ("nhyps", Json::Int(0)),
        ("nfrees", Json::Int(0)),
        ("arch", js(arch)),
        ("identity", js("sealed-capture-adjudication")),
    ]);
    let Some(observation_sha) = evidence_keys::observation_identity(&observation_fields) else {
        return refuse_payload(
            task,
            &obs_dir,
            &observation_path,
            "observation-digest-unavailable",
            vec![],
        );
    };
    let verdict_core = Json::object([
        ("status", js("checked")),
        ("axiom_mask_ids", mask_json.clone()),
        ("nhyps", Json::Int(0)),
        ("nfrees", Json::Int(0)),
    ]);
    let Some(verdict_sha) = evidence_keys::verdict_identity(&verdict_core) else {
        return refuse_payload(
            task,
            &obs_dir,
            &observation_path,
            "verdict-digest-unavailable",
            vec![],
        );
    };
    let ctor_info = match load_exec_ctor(&workdir, &capture_log, true) {
        Ok(value) => value,
        Err(error) => return refuse_payload(task, &obs_dir, &observation_path, &error, vec![]),
    };
    let emission_path_value = emission_row
        .and_then(|row| row.get("emission_path"))
        .cloned()
        .unwrap_or_default();
    let configuration_source = Json::object([
        ("arch", js(arch)),
        ("emission_path", js(emission_path_value.clone())),
        ("engine", Json::object([("capture_driver", driver.clone())])),
        ("kernel", ctor_info.clone()),
    ]);
    let Some(configuration_sha) = evidence_keys::configuration_identity(&configuration_source)
    else {
        return refuse_payload(
            task,
            &obs_dir,
            &observation_path,
            "configuration-identity-unavailable",
            vec![],
        );
    };
    let construction_components = Json::object([
        ("engine", js(engine_sha.clone())),
        ("configuration", js(configuration_sha.clone())),
    ]);
    let (construction_key, construction_reason) =
        evidence_keys::compute_construction_key(&construction_components, None);
    if !evidence_keys::is_hex64(Some(&construction_key)) {
        return refuse_payload(
            task,
            &obs_dir,
            &observation_path,
            &format!("K_construction-unavailable:{construction_reason}"),
            vec![],
        );
    }
    let observation_components = Json::object([
        ("proof_key", js(proof_key.clone())),
        ("construction_key", js(construction_key.clone())),
        ("observation_sha256", js(observation_sha.clone())),
        ("transcript_sha256", js(transcript_sha.clone())),
        ("verdict", js(verdict_sha.clone())),
    ]);
    let (observation_key, observation_reason) =
        evidence_keys::compute_observation_key(&observation_components, None);
    if !evidence_keys::is_hex64(Some(&observation_key)) {
        return refuse_payload(
            task,
            &obs_dir,
            &observation_path,
            &format!("K_observation-unavailable:{observation_reason}"),
            vec![],
        );
    }
    let _ = free_text;
    let resource = {
        let mut map = BTreeMap::new();
        map.insert("cap".into(), js(args.cap));
        map.insert("timeout_s".into(), Json::Int(args.timeout));
        map.insert(
            "free_g".into(),
            Json::array(
                splitlines_py(&free_text)
                    .into_iter()
                    .map(js)
                    .collect::<Vec<_>>(),
            ),
        );
        map.insert("available_g_before".into(), Json::Int(available_g));
        if let Some(peak) = &peak {
            map.insert("peak".into(), peak.clone());
        }
        Json::Obj(map)
    };
    let statement_entry = entry(
        &statement_path,
        &[
            ("role", js("specification-statement")),
            ("file_sha256", js(statement_sha.clone())),
            ("source", js(statement_source)),
            ("expected_statement_sha256", js(expected_sha.clone())),
        ],
    )
    .unwrap_or(Json::Null);
    let emitted_entry = entry(&emitted_path, &[]).unwrap_or(Json::Null);
    let mut certificate_extra: Vec<(&str, Json)> = vec![
        ("role", js("answer-certificate")),
        ("emitted", emitted_entry),
        ("emission_path", js(emission_path_value.clone())),
        ("audit_answer_sha256", js(audited.clone())),
        ("origin", js(certificate_origin)),
    ];
    if let Some(supersedes) = &certificate_supersedes {
        certificate_extra.push(("supersedes", supersedes.clone()));
    }
    let certificate_entry = entry(&answer_path, &certificate_extra).unwrap_or(Json::Null);
    let artifact_entry =
        entry(&artifact_path, &[("role", js("compiled-object"))]).unwrap_or(Json::Null);
    let semantics_entry = if semantics.live {
        entry(&semantics_path, &[("role", js("isa-semantics-model"))]).unwrap_or(Json::Null)
    } else {
        Json::object([
            ("path", js(rel(&semantics_path))),
            ("bytes", Json::Int(semantics.bytes)),
            ("sha256", js(semantics.sha256.clone())),
            ("present", Json::Bool(true)),
            ("role", js("isa-semantics-model")),
        ])
    };
    let manifest_entry =
        entry(&targets_path, &[("role", js("frozen-target-manifest"))]).unwrap_or(Json::Null);
    let mut kernel_obj: BTreeMap<String, Json> = BTreeMap::new();
    kernel_obj.insert("identity_sha256".into(), js(kernel_sha.clone()));
    kernel_obj.insert("doc".into(), kernel_doc);
    if let Some(ctor_obj) = ctor_info.as_obj() {
        for (key, value) in ctor_obj {
            kernel_obj.insert(key.clone(), value.clone());
        }
    }
    let mut observation_doc = observation_fields.as_obj().cloned().unwrap_or_default();
    observation_doc.insert("sha256".into(), js(observation_sha.clone()));
    let mut document_map: BTreeMap<String, Json> = BTreeMap::new();
    document_map.insert("schema".into(), js(BOUND_OBSERVATION_SCHEMA));
    document_map.insert("task".into(), js(task));
    document_map.insert("arch".into(), js(arch));
    document_map.insert("adjudicated_at_utc".into(), js(utc_now_iso()));
    document_map.insert("command".into(), js(capture_command.join(" ")));
    document_map.insert("workdir".into(), js(rel(&workdir)));
    document_map.insert("resource".into(), resource);
    document_map.insert("artifact".into(), artifact_entry);
    document_map.insert("statement".into(), statement_entry);
    document_map.insert("certificate".into(), certificate_entry);
    document_map.insert("certificate_origin".into(), js(certificate_origin));
    if let Some(supersedes) = &certificate_supersedes {
        document_map.insert("certificate_supersedes".into(), supersedes.clone());
    }
    document_map.insert("semantics".into(), semantics_entry);
    if let Some(derivation) = &semantics.derivation {
        document_map.insert("semantics_derivation".into(), derivation.clone());
    }
    document_map.insert(
        "dependencies".into(),
        Json::object([
            ("axiom_mask_ids", mask_json.clone()),
            ("nhyps", Json::Int(0)),
            ("nfrees", Json::Int(0)),
            ("sha256", js(dependency_sha)),
        ]),
    );
    document_map.insert("target_manifest".into(), manifest_entry);
    document_map.insert(
        "engine".into(),
        Json::object([
            ("identity_sha256", js(engine_sha.clone())),
            ("doc", engine_doc),
            ("capture_driver", driver.clone()),
        ]),
    );
    document_map.insert("kernel".into(), Json::Obj(kernel_obj));
    if let Some(evidence) = attempt_evidence {
        document_map.insert("attempt_ledger".into(), evidence);
    }
    document_map.insert(
        "configuration".into(),
        Json::object([
            ("sha256", js(configuration_sha)),
            ("source", configuration_source),
        ]),
    );
    let mut verdict_line_json = BTreeMap::new();
    for (key, value) in &verdict_line {
        verdict_line_json.insert(key.clone(), js(value));
    }
    document_map.insert(
        "transcript".into(),
        Json::object([
            ("path", js(rel(&transcript_record_path))),
            ("encoding", js("gzip")),
            ("bytes", Json::Int(transcript_raw.len() as i64)),
            ("sha256", js(transcript_sha.clone())),
            ("workdir_path", js(rel(&transcript_path))),
            ("verdict_line", Json::Obj(verdict_line_json)),
        ]),
    );
    document_map.insert("adjudication".into(), adjudication_entry);
    document_map.insert(
        "construction_binaries".into(),
        Json::object([
            (
                "adjudicator",
                engine_binaries.first().cloned().unwrap_or(Json::Null),
            ),
            ("emitter", emitter_record),
            ("capture_driver", driver),
        ]),
    );
    document_map.insert(
        "verdict".into(),
        Json::object([
            ("status", js("checked")),
            ("theorem", js(verdict_get("theorem"))),
            (
                "conclusion_sha256",
                js(verdict_get("conclusion_sha256").to_lowercase()),
            ),
            (
                "object_sha256",
                js(verdict_get("object_sha256").to_lowercase()),
            ),
            ("axiom_mask_ids", mask_json),
            ("nhyps", Json::Int(0)),
            ("nfrees", Json::Int(0)),
            ("adjudicator_exit", Json::Int(0)),
            ("kernel_exit", Json::Int(0)),
            ("sha256", js(verdict_sha)),
        ]),
    );
    document_map.insert("observation".into(), Json::Obj(observation_doc));
    document_map.insert(
        "keys".into(),
        Json::object([
            ("K_proof", js(proof_key.clone())),
            ("K_construction", js(construction_key)),
            ("K_observation", js(observation_key.clone())),
        ]),
    );
    let document = Json::Obj(document_map);
    let text = format!("{}\n", gov_util::encode_pretty_sorted(&document, 1, true));
    if fs::write(&observation_path, text).is_err() {
        return refuse_payload(
            task,
            &obs_dir,
            &observation_path,
            "observation-write-failed",
            vec![],
        );
    }
    let stale = obs_dir.join("refusal.json");
    if stale.is_file() {
        let _ = fs::remove_file(&stale);
    }
    let (admission_rc, admission_out) = admit(&observation_path);
    println!("  {}", admission_out.trim().replace('\n', "\n  "));
    if admission_rc != 0 {
        return refuse_payload(
            task,
            &obs_dir,
            &observation_path,
            &format!("admission-refused:rc={admission_rc}"),
            vec![("admission", js(admission_out.trim()))],
        );
    }
    Json::object([
        ("task", js(task)),
        ("status", js("admitted")),
        ("observation", js(rel(&observation_path))),
        ("certificate_origin", js(certificate_origin)),
        ("transcript_sha256", js(transcript_sha)),
        ("transcript_bytes", Json::Int(transcript_raw.len() as i64)),
        ("K_proof", js(proof_key)),
        ("K_observation", js(observation_key)),
        ("peak", peak.unwrap_or(Json::Null)),
        ("admission", js(admission_out.trim())),
    ])
}

// ---------------------------------------------------------------------------
// UTCTimestamp and CLI
// ---------------------------------------------------------------------------

fn utc_now_iso() -> String {
    let seconds = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);
    let days = seconds.div_euclid(86400);
    let secs_of_day = seconds.rem_euclid(86400);
    let (year, month, day) = civil_from_days(days);
    let hour = secs_of_day / 3600;
    let minute = (secs_of_day % 3600) / 60;
    let second = secs_of_day % 60;
    format!("{year:04}-{month:02}-{day:02}T{hour:02}:{minute:02}:{second:02}+00:00")
}

fn civil_from_days(days_since_epoch: i64) -> (i64, i64, i64) {
    let z = days_since_epoch + 719468;
    let era = if z >= 0 { z } else { z - 146096 } / 146097;
    let doe = (z - era * 146097) as i64;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (if m <= 2 { y + 1 } else { y }, m, d)
}

fn parse_cli(args: &[String]) -> Result<CliArgs, i32> {
    let root = root_dir();
    let mut parsed = CliArgs {
        tasks: Vec::new(),
        tasks_file: None,
        sample: false,
        out_dir: root.join("research/axis-a/observations"),
        cap: "16G".into(),
        timeout: 1800,
        limit: None,
        force: false,
        current_artifact: false,
        admit_only: false,
    };
    let mut i = 0usize;
    while i < args.len() {
        match args[i].as_str() {
            "--sample" => {
                parsed.sample = true;
                i += 1;
            }
            "--force" => {
                parsed.force = true;
                i += 1;
            }
            "--current-artifact" => {
                parsed.current_artifact = true;
                i += 1;
            }
            "--admit-only" => {
                parsed.admit_only = true;
                i += 1;
            }
            "--tasks" => {
                i += 1;
                while i < args.len() && !args[i].starts_with('-') {
                    parsed.tasks.push(args[i].clone());
                    i += 1;
                }
            }
            "--tasks-file" | "--out-dir" | "--cap" | "--timeout" | "--limit" => {
                if i + 1 >= args.len() {
                    eprintln!(
                        "re_adjudicate: error: argument {}: expected one argument",
                        args[i]
                    );
                    return Err(2);
                }
                let value = args[i + 1].clone();
                match args[i].as_str() {
                    "--tasks-file" => parsed.tasks_file = Some(value),
                    "--out-dir" => parsed.out_dir = PathBuf::from(value),
                    "--cap" => parsed.cap = value,
                    "--timeout" => match value.parse() {
                        Ok(v) => parsed.timeout = v,
                        Err(_) => {
                            eprintln!("re_adjudicate: error: invalid int value: {value}");
                            return Err(2);
                        }
                    },
                    _ => match value.parse::<usize>() {
                        Ok(v) => parsed.limit = Some(v),
                        Err(_) => {
                            eprintln!("re_adjudicate: error: invalid int value: {value}");
                            return Err(2);
                        }
                    },
                }
                i += 2;
            }
            "-h" | "--help" => {
                println!("usage: re_adjudicate [--sample] [--tasks TASK ...] [--tasks-file PATH] [--limit N] [--out-dir DIR] [--cap MEM] [--timeout SECS] [--force] [--current-artifact] [--admit-only]");
                return Err(0);
            }
            other => {
                eprintln!("re_adjudicate: error: unrecognized arguments: {other}");
                return Err(2);
            }
        }
    }
    Ok(parsed)
}

pub fn run_cli(args: &[String]) -> i32 {
    let parsed = match parse_cli(args) {
        Ok(value) => value,
        Err(code) => return code,
    };
    let mut tasks = parsed.tasks.clone();
    if let Some(tasks_file) = &parsed.tasks_file {
        if let Ok(text) = fs::read_to_string(tasks_file) {
            for line in splitlines_py(&text) {
                let trimmed = line.trim();
                if !trimmed.is_empty() && !line.trim_start().starts_with('#') {
                    tasks.push(trimmed.to_string());
                }
            }
        }
    }
    if parsed.sample {
        tasks.extend(SAMPLE.iter().map(|s| (*s).to_string()));
    }
    let mut deduped = Vec::new();
    let mut seen = BTreeSet::new();
    for task in tasks {
        if seen.insert(task.clone()) {
            deduped.push(task);
        }
    }
    if let Some(limit) = parsed.limit {
        deduped.truncate(limit);
    }
    let _ = fs::create_dir_all(&parsed.out_dir);
    if parsed.admit_only {
        let mut records: Vec<PathBuf> = fs::read_dir(&parsed.out_dir)
            .map(|read| {
                read.filter_map(|e| e.ok())
                    .map(|e| e.path().join("observation.json"))
                    .filter(|p| p.is_file())
                    .collect()
            })
            .unwrap_or_default();
        records.sort_by(|a, b| a.to_string_lossy().cmp(&b.to_string_lossy()));
        let mut results = Vec::new();
        for path in records {
            let (rc, out) = admit(&path);
            let task = peek_observation(&path)
                .and_then(|doc| doc.get("task").and_then(Json::as_str).map(String::from))
                .unwrap_or_else(|| "?".into());
            results.push((
                task,
                if rc == 0 { "admitted" } else { "refused" }.to_string(),
                rel(&path),
                out.trim().to_string(),
            ));
        }
        let admitted = results
            .iter()
            .filter(|(_, status, _, _)| status == "admitted")
            .count();
        let refused = results.len() - admitted;
        for (task, status, _, _) in &results {
            println!("{:<8} {task}", status);
        }
        println!("observations {}", results.len());
        println!("admitted {admitted} refused {refused}");
        return if refused == 0 { 0 } else { 1 };
    }
    if deduped.is_empty() {
        eprintln!("re_adjudicate: error: give --sample, --tasks or --tasks-file");
        return 2;
    }
    let inputs = match load_inputs() {
        Ok(inputs) => inputs,
        Err(error) => {
            eprintln!("{error}");
            return 2;
        }
    };
    let mut accepted_all: Vec<String> = inputs
        .coverage
        .iter()
        .filter(|(_, row)| row.get("status").map(String::as_str) == Some("official_accepted"))
        .map(|(task, _)| task.clone())
        .collect();
    accepted_all.sort();
    let (free_text, _available) = free_g();
    let index_path = parsed.out_dir.join("index.json");
    let mut results_map: BTreeMap<String, Json> = BTreeMap::new();
    let mut invocation: Vec<Json> = Vec::new();
    if index_path.is_file() {
        if let Ok(bytes) = fs::read(&index_path) {
            if let Ok(previous) = json::parse(&bytes) {
                if let Some(entries) = previous.get("tasks").and_then(Json::as_array) {
                    for entry in entries {
                        if let Some(task) = entry.get_str("task") {
                            results_map.insert(task.to_string(), entry.clone());
                        }
                    }
                }
            }
        }
    }
    let record =
        |results_map: &mut BTreeMap<String, Json>, invocation: &mut Vec<Json>, entry: Json| {
            if let Some(task) = entry.get_str("task") {
                results_map.insert(task.to_string(), entry.clone());
            }
            invocation.push(entry);
        };
    let write_index = |results_map: &BTreeMap<String, Json>,
                       invocation: &Vec<Json>,
                       complete: Option<bool>|
     -> Result<(usize, usize), String> {
        let entries: Vec<Json> = results_map.values().cloned().collect();
        let admitted = entries
            .iter()
            .filter(|entry| entry.get_str("status") == Some("admitted"))
            .count();
        let refused = entries.len() - admitted;
        let done = accepted_all
            .iter()
            .all(|task| results_map.contains_key(task));
        let summary = Json::object([
            ("schema", js("bound-observation-index/v1")),
            ("generated_at_utc", js(utc_now_iso())),
            ("cap", js(parsed.cap.clone())),
            ("timeout_s", Json::Int(parsed.timeout)),
            (
                "free_g_before",
                Json::array(
                    splitlines_py(&free_text)
                        .into_iter()
                        .map(js)
                        .collect::<Vec<_>>(),
                ),
            ),
            ("tasks", Json::Arr(entries)),
            ("processed", Json::Int(results_map.len() as i64)),
            (
                "total_requested",
                Json::Int(if accepted_all.is_empty() {
                    deduped.len() as i64
                } else {
                    accepted_all.len() as i64
                }),
            ),
            ("complete", Json::Bool(complete.unwrap_or(done))),
            ("admitted", Json::Int(admitted as i64)),
            ("refused", Json::Int(refused as i64)),
            ("run_tasks", Json::Int(invocation.len() as i64)),
        ]);
        let text = format!("{}\n", gov_util::encode_pretty_sorted(&summary, 1, true));
        let temporary = PathBuf::from(format!("{}.tmp", index_path.to_string_lossy()));
        fs::write(&temporary, text).map_err(|error| error.to_string())?;
        fs::rename(&temporary, &index_path).map_err(|error| error.to_string())?;
        Ok((admitted, refused))
    };
    println!("=== free -g ===");
    println!("{free_text}");
    let capture_args = CaptureArgs {
        cap: &parsed.cap,
        timeout: parsed.timeout,
        current_artifact: parsed.current_artifact,
    };
    for task in &deduped {
        println!("=== {task}");
        let observation_path = parsed.out_dir.join(slug(task)).join("observation.json");
        if !parsed.force && observation_path.is_file() {
            let (rc, out) = admit(&observation_path);
            let existing = peek_observation(&observation_path).unwrap_or(Json::Null);
            if rc == 0 {
                println!("  admitted (existing record) {task}");
                let get_nested = |section: &str, field: &str| -> Json {
                    existing
                        .get(section)
                        .and_then(|value| value.get(field))
                        .cloned()
                        .unwrap_or(Json::Null)
                };
                record(
                    &mut results_map,
                    &mut invocation,
                    Json::object([
                        ("task", js(task)),
                        ("status", js("admitted")),
                        ("observation", js(rel(&observation_path))),
                        ("transcript_sha256", get_nested("transcript", "sha256")),
                        ("transcript_bytes", get_nested("transcript", "bytes")),
                        ("K_proof", get_nested("keys", "K_proof")),
                        ("K_observation", get_nested("keys", "K_observation")),
                        ("peak", get_nested("resource", "peak")),
                        ("admission", js(out.trim())),
                    ]),
                );
                let _ = write_index(&results_map, &invocation, None);
                continue;
            }
        }
        if !parsed.force {
            if let Some(cached) = read_refusal(&parsed.out_dir.join(slug(task))) {
                let reason = cached.get_str("reason").unwrap_or("").to_string();
                println!("  refused (cached) {task}: {reason}");
                let mut entry = cached;
                if let Some(obj) = entry.as_obj_mut() {
                    obj.insert("cached".into(), Json::Bool(true));
                }
                record(&mut results_map, &mut invocation, entry);
                let _ = write_index(&results_map, &invocation, None);
                continue;
            }
        }
        let entry = capture_task(task, &capture_args, &inputs, &parsed.out_dir);
        record(&mut results_map, &mut invocation, entry);
        let _ = write_index(&results_map, &invocation, None);
    }
    let (admitted, refused) = write_index(&results_map, &invocation, None).unwrap_or((0, 0));
    println!("=== summary");
    for result in &invocation {
        let status = result.get_str("status").unwrap_or("");
        let task = result.get_str("task").unwrap_or("");
        let detail = result.get_str("reason").unwrap_or("");
        let line = format!("{:<8} {task} {detail}", status);
        println!("{}", line.trim_end());
    }
    println!("this_run {}", invocation.len());
    println!(
        "index processed {} admitted {admitted} refused {refused}",
        results_map.len()
    );
    println!("wrote {}", rel(&index_path));
    if refused == 0 {
        0
    } else {
        1
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cap_units_and_verdict_line_parsing() {
        assert_eq!(cap_gb("16G").unwrap(), 16);
        assert_eq!(cap_gb("2048M").unwrap(), 2);
        assert_eq!(cap_gb("3").unwrap(), 3);
        let parsed = parse_verdict_line(
            "===VERDICT=== status=checked theorem=T conclusion_sha256=aa hyp=0\n",
        )
        .unwrap();
        assert_eq!(parsed.get("status").map(String::as_str), Some("checked"));
        assert!(parse_verdict_line("none\n").is_none());
    }

    #[test]
    fn gzip_roundtrips_and_matches_python_when_available() {
        let data = b"hello repeated repeated repeated\n";
        let compressed = gzip_compress(data);
        assert_eq!(&compressed[..2], &[0x1f, 0x8b]);
        let mut child = Command::new("gzip")
            .arg("-dc")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        if let Some(mut stdin) = child.stdin.take() {
            let _ = stdin.write_all(&compressed);
        }
        let out = child.wait_with_output().unwrap();
        assert_eq!(out.stdout, data);
    }

    #[test]
    fn ledger_validation_accepts_a_minimal_checked_ledger() {
        let ledger = Json::object([
            ("schema", js(LEDGER_SCHEMA)),
            ("task", js("x86.fixture.FIXTURE_CORRECT")),
            ("arch", js("x86")),
            ("default_constructor", js("X86_MK_EXEC_RULE")),
            ("final_attempt_index", Json::Int(1)),
            ("outcome", js("checked")),
            ("hand_choice_count", Json::Int(0)),
            ("hand_choices", Json::Arr(Vec::new())),
            (
                "attempts",
                Json::Arr(vec![Json::object([
                    ("attempt_index", Json::Int(1)),
                    ("constructor", js("X86_MK_EXEC_RULE")),
                    ("default_constructor", js("X86_MK_EXEC_RULE")),
                    ("explicit_constructor", Json::Bool(false)),
                    ("switch_kind", js("default")),
                    ("switch_reason", js("default")),
                    ("automatic_retry", Json::Bool(false)),
                    ("manual_switch", Json::Bool(false)),
                    ("hand_choice", Json::Bool(false)),
                    ("hand_choice_kind", js("")),
                    ("status", js("passing")),
                    ("kernel_rc", Json::Int(0)),
                    ("adjudicator_rc", Json::Int(0)),
                    ("reason", js(REASON_ADJUDICATED_CHECKED)),
                    ("transcript", js("")),
                    ("transcript_sha256", js("")),
                    ("transcript_bytes", Json::Int(0)),
                    ("transcript_retained", Json::Bool(false)),
                ])]),
            ),
        ]);
        let problems =
            validate_ledger_data(&ledger, "ledger.json", None, false, Some("checked"), false);
        assert!(problems.is_empty(), "{problems:?}");
    }
}

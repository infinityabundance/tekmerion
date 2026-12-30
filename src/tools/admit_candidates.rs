//! Sanctioned transactional admission path (T11.138).
//!
//! The historical `re_adjudicate` gate refuses a candidate before any check
//! when its coverage row is not already `official_accepted`
//! (`not-official-accepted`), so no sanctioned writer could admit a newly
//! kernel-checked row without hand-editing the ledger.  This tool closes that
//! circular refusal by checking the substantive admission conditions first and
//! only then applying an all-or-nothing ledger transaction.
//!
//! For each candidate it checks, fail-closed:
//!
//! 1. the task is in the benchmark problem set and its coverage row is
//!    `unsupported` (not a protected reserve or preregistered sealed id);
//! 2. the expected conclusion digest is freshly derived from the benchmark
//!    `query` in the sealed HOL environment (`--derive-expected`) and equals
//!    the independently recorded `expected-statements.csv` digest (a missing
//!    row is staged only from the fresh derivation);
//! 3. the compiled object is bound by `artifact-bindings.csv` and its recorded
//!    SHA-256 equals the file on disk (a missing row is staged only from the
//!    unique `<base>.o` under `.bench/s2n-bignum/<arch>/` and its live hash);
//! 4. the answer is emitted twice by the frozen release emitter (digest equal
//!    to `research/sealed/frozen.json`) with byte-identical output;
//! 5. the emitted answer is self-contained against the benchmark query under
//!    the committed `answer_self_containment` scanner;
//! 6. provenance: the proof-consultation log is empty, the sealed capture
//!    manifest reports `upstream_proof=... reachable=no read=no`, and no human
//!    proof was read;
//! 7. a fresh sealed kernel capture with the separate adjudicator returns a
//!    `CheckedVerdict` with `hyp=0`, `frees=0`, `mask=[1, 2, 3]`, the derived
//!    conclusion digest, the live object digest and the emitted answer digest,
//!    plus `===CLOSED===` and no tactic exception.
//!
//! `--apply` rewrites the canonical ledgers (`expected-statements.csv`,
//! `artifact-bindings.csv`, `coverage.csv`, `coverage-summary.json`), writes
//! the admission verdict receipt, the per-task evidence records and the
//! observation answer/statement bytes as one transaction.  Any write failure
//! rolls every file back to its pre-transaction bytes.  Without `--apply` the
//! tool is check-only and writes no repository file.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::tools::admission_lifecycle as lifecycle;
use crate::tools::answer_self_containment;
use crate::tools::csv;
use crate::tools::current_evidence;
use crate::tools::evidence_construction;
use crate::tools::evidence_metrics as metrics;
use crate::tools::evidence_util as eu;
use crate::tools::gov_util;
use crate::tools::json::{self, Json};
use crate::tools::sha256;
use std::time::Instant;

pub const VERDICT_RECEIPT_REL: &str = "research/receipts/t11_138_admission_verdicts.csv";
pub const TRANSACTION_REL: &str = "research/receipts/t11_138_admission_transaction.json";
pub const RECORDS_DIR_REL: &str = "research/receipts/t11_138_admission_records";
pub const CONSTRUCTION_RECEIPT_REL: &str = "research/receipts/t11_139_admission_lifecycle.md";
pub const SCHEMA: &str = "tekmerion.sanctioned-admission-transaction/v1";
pub const RECORD_SCHEMA: &str = "tekmerion.sanctioned-admission-record/v1";
pub const POST_SPEND_ALLOWLIST_REL: &str = "research/axis-a/post-spend-admission-allowlist.json";
pub const POST_SPEND_ALLOWLIST_SCHEMA: &str = "tekmerion.post-spend-admission-allowlist/v1";
pub const POST_SPEND_ALLOWLIST_TASK: &str = "T11.141.5";
pub const POST_SPEND_SCOPE: &str = "official-corpus-admission-only";
pub const POST_SPEND_DECISION_REL: &str =
    "research/decisions/0058-post-spend-admission-transition.md";
pub const STATIC_REPORT_SCHEMA: &str = "tekmerion.admit-candidates-static-report/v1";

const SOLVER_TOKENS: &[&str] = &[
    "CSAT_TAC",
    "CSAT_PROVE",
    "CSAT_REFUTE",
    "BRIDGE_FINISH_KEEP_TAC",
];

fn is_hex64(value: &str) -> bool {
    value.len() == 64 && value.bytes().all(|b| b.is_ascii_hexdigit())
}

fn token_after_prefix<'a>(line: &'a str, key: &str) -> Option<&'a str> {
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
            let end = after
                .char_indices()
                .find(|(_, c)| c.is_whitespace())
                .map(|(i, _)| i)
                .unwrap_or(after.len());
            if end > 0 {
                return Some(&after[..end]);
            }
        }
        offset = start + 1;
    }
    None
}

fn bracket_value<'a>(line: &'a str, key: &str) -> Option<String> {
    let needle = format!("{key}=[");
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
            if let Some(end) = after.find(']') {
                let inner = after[..end]
                    .chars()
                    .filter(|c| !c.is_whitespace())
                    .collect::<String>();
                return Some(inner);
            }
        }
        offset = start + 1;
    }
    None
}

/// Parse the single `CheckedVerdict ...` line the separate adjudicator prints.
pub fn parse_checked_verdict_line(text: &str) -> Option<BTreeMap<String, String>> {
    let lines: Vec<&str> = text
        .lines()
        .filter(|line| line.starts_with("CheckedVerdict "))
        .collect();
    if lines.len() != 1 {
        return None;
    }
    let line = lines[0];
    let mut fields = BTreeMap::new();
    for key in [
        "theorem",
        "conclusion_sha256",
        "answer_sha256",
        "object_sha256",
        "hyp",
        "frees",
        "source",
    ] {
        if let Some(value) = token_after_prefix(line, key) {
            fields.insert(key.to_string(), value.to_string());
        }
    }
    if let Some(mask) = bracket_value(line, "mask") {
        fields.insert("mask".to_string(), mask);
    }
    Some(fields)
}

/// Parse the single `===VERDICT=== ...` line printed by the sealed kernel unit.
pub fn parse_kernel_verdict_line(text: &str) -> Option<BTreeMap<String, String>> {
    let lines: Vec<&str> = text
        .lines()
        .filter_map(|line| line.strip_prefix("===VERDICT=== "))
        .filter(|rest| !rest.trim().is_empty())
        .collect();
    if lines.len() != 1 {
        return None;
    }
    let mut fields = BTreeMap::new();
    for part in lines[0].split_whitespace() {
        if let Some((key, value)) = part.split_once('=') {
            fields.insert(key.to_string(), value.to_string());
        }
    }
    Some(fields)
}

/// Expected identity values for a fresh verdict.
pub struct VerdictExpectation<'a> {
    pub task: &'a str,
    pub theorem: &'a str,
    pub conclusion_sha256: &'a str,
    pub answer_sha256: &'a str,
    pub object_sha256: &'a str,
}

/// Validate the parsed `CheckedVerdict` and `===VERDICT===` records.
pub fn validate_verdict(
    text: &str,
    expected: &VerdictExpectation<'_>,
) -> Result<BTreeMap<String, String>, Vec<String>> {
    validate_verdict_with_transcript(text, text, expected)
}

/// Validate against the combined capture output while reading the kernel
/// verdict/exception/closed markers from the admitted final `verdict.transcript`
/// (an automatic x86 constructor retry leaves its failed first attempt in the
/// combined log, but only the final transcript was adjudicated).
pub fn validate_verdict_with_transcript(
    combined: &str,
    transcript: &str,
    expected: &VerdictExpectation<'_>,
) -> Result<BTreeMap<String, String>, Vec<String>> {
    let mut problems = Vec::new();
    let checked = match parse_checked_verdict_line(combined) {
        Some(fields) => fields,
        None => {
            problems.push("checked-verdict-line:missing-or-duplicate".to_string());
            BTreeMap::new()
        }
    };
    let kernel = match parse_kernel_verdict_line(transcript) {
        Some(fields) => fields,
        None => {
            problems.push("kernel-verdict-line:missing-or-duplicate".to_string());
            BTreeMap::new()
        }
    };
    if !problems.is_empty() {
        return Err(problems);
    }
    let require = |fields: &BTreeMap<String, String>,
                   label: &str,
                   key: &str,
                   want: &str,
                   problems: &mut Vec<String>| {
        match fields.get(key) {
            Some(value) if value == want => {}
            Some(value) => problems.push(format!("{label}:{key}:got={value}:want={want}")),
            None => problems.push(format!("{label}:{key}:missing")),
        }
    };
    require(
        &checked,
        "checked",
        "theorem",
        expected.theorem,
        &mut problems,
    );
    require(
        &checked,
        "checked",
        "conclusion_sha256",
        expected.conclusion_sha256,
        &mut problems,
    );
    require(
        &checked,
        "checked",
        "answer_sha256",
        expected.answer_sha256,
        &mut problems,
    );
    require(
        &checked,
        "checked",
        "object_sha256",
        expected.object_sha256,
        &mut problems,
    );
    require(&checked, "checked", "hyp", "0", &mut problems);
    require(&checked, "checked", "frees", "0", &mut problems);
    require(&checked, "checked", "mask", "1,2,3", &mut problems);
    require(&checked, "checked", "source", expected.task, &mut problems);
    require(&kernel, "verdict", "status", "checked", &mut problems);
    require(
        &kernel,
        "verdict",
        "theorem",
        expected.theorem,
        &mut problems,
    );
    require(
        &kernel,
        "verdict",
        "conclusion_sha256",
        expected.conclusion_sha256,
        &mut problems,
    );
    require(
        &kernel,
        "verdict",
        "object_sha256",
        expected.object_sha256,
        &mut problems,
    );
    require(&kernel, "verdict", "hyp", "0", &mut problems);
    require(&kernel, "verdict", "frees", "0", &mut problems);
    require(&kernel, "verdict", "axiom_mask", "1,2,3", &mut problems);
    if !combined.contains("sealed: CHECKED: kernel rc=0, adjudicator rc=0") {
        problems.push("sealed:checked-line-missing".to_string());
    }
    if !transcript.lines().any(|line| line.trim() == "===CLOSED===") {
        problems.push("closed-marker-missing".to_string());
    }
    if transcript.contains("===TACTIC EXCEPTION===") {
        problems.push("tactic-exception-present".to_string());
    }
    if transcript.contains("FWD_SPLIT_LIMIT") || transcript.contains("FWD_MISSING_EQUATION") {
        problems.push("bridge-refusal-present".to_string());
    }
    if problems.is_empty() {
        Ok(checked)
    } else {
        Err(problems)
    }
}

fn task_parts(task: &str) -> Result<(&str, &str, &str), String> {
    let parts: Vec<&str> = task.splitn(3, '.').collect();
    if parts.len() != 3 || parts.iter().any(|p| p.is_empty()) {
        return Err(format!("malformed task id: {task}"));
    }
    let arch = parts[0];
    if arch != "arm" && arch != "x86" {
        return Err(format!("unsupported architecture: {arch}"));
    }
    Ok((arch, parts[1], parts[2]))
}

fn json_strings(value: &Json, key: &str) -> Vec<String> {
    value
        .get(key)
        .and_then(Json::as_array)
        .map(|items| {
            items
                .iter()
                .filter_map(Json::as_str)
                .map(str::to_string)
                .collect()
        })
        .unwrap_or_default()
}

fn json_strings_or_object_keys(value: &Json, key: &str) -> Vec<String> {
    let mut out = json_strings(value, key);
    if let Some(map) = value.get(key).and_then(Json::as_obj) {
        out.extend(map.keys().cloned());
    }
    out
}

fn is_hex64_lower(value: &str) -> bool {
    value.len() == 64
        && value
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

fn required_json_str(
    map: &BTreeMap<String, Json>,
    key: &str,
    context: &str,
) -> Result<String, String> {
    map.get(key)
        .and_then(Json::as_str)
        .map(str::to_string)
        .ok_or_else(|| format!("post-spend-allowlist-malformed:{context}:missing-string:{key}"))
}

fn require_exact_fields(
    map: &BTreeMap<String, Json>,
    allowed: &[&str],
    context: &str,
) -> Result<(), String> {
    for key in map.keys() {
        if !allowed.contains(&key.as_str()) {
            return Err(format!(
                "post-spend-allowlist-malformed:{context}:unexpected-field:{key}"
            ));
        }
    }
    Ok(())
}

fn require_false_bool(
    map: &BTreeMap<String, Json>,
    key: &str,
    context: &str,
) -> Result<(), String> {
    match map.get(key).and_then(Json::as_bool) {
        Some(false) => Ok(()),
        Some(true) => Err(format!(
            "post-spend-allowlist-malformed:{context}:{key}-must-be-false"
        )),
        None => Err(format!(
            "post-spend-allowlist-malformed:{context}:missing-bool:{key}"
        )),
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PostSpendSuccessEvidence {
    pub outcome_class: String,
    pub theorem: String,
    pub conclusion_sha256: String,
    pub answer_sha256: String,
    pub object_sha256: String,
    pub hyp: i64,
    pub frees: i64,
    pub axiom_mask: Vec<i64>,
    pub receipt: String,
    pub receipt_sha256: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PostSpendAllowEntry {
    pub task: String,
    pub arch: String,
    pub original_spend_status: String,
    pub historical_outcome_preserved: bool,
    pub scope: String,
    pub blind_evaluation_eligible: bool,
    pub protected_evaluation_eligible: bool,
    pub reserve_spend_eligible: bool,
    pub success_evidence: PostSpendSuccessEvidence,
}

#[derive(Debug, Clone)]
pub struct PostSpendAllowlist {
    pub task: String,
    pub owner_directive_source: String,
    pub owner_directive_decision: String,
    pub entries: Vec<PostSpendAllowEntry>,
}

impl PostSpendAllowlist {
    pub fn entry_for(&self, task: &str) -> Option<&PostSpendAllowEntry> {
        self.entries.iter().find(|entry| entry.task == task)
    }

    pub fn allows(&self, task: &str) -> bool {
        self.entry_for(task).is_some()
    }
}

fn parse_post_spend_success_evidence(
    root: &Path,
    task: &str,
    theorem: &str,
    value: &Json,
    context: &str,
) -> Result<PostSpendSuccessEvidence, String> {
    let map = value.as_obj().ok_or_else(|| {
        format!("post-spend-allowlist-malformed:{context}:success-evidence-not-object")
    })?;
    let evidence_context = format!("{context}.success_evidence");
    require_exact_fields(
        map,
        &[
            "outcome_class",
            "theorem",
            "conclusion_sha256",
            "answer_sha256",
            "object_sha256",
            "hyp",
            "frees",
            "axiom_mask",
            "receipt",
            "receipt_sha256",
        ],
        &evidence_context,
    )?;
    let outcome_class = required_json_str(map, "outcome_class", &evidence_context)?;
    if outcome_class != "CheckedVerdict" {
        return Err(format!(
            "post-spend-allowlist-missing-positive-success-evidence:{context}:outcome-class:{outcome_class}"
        ));
    }
    let recorded_theorem = required_json_str(map, "theorem", &evidence_context)?;
    if recorded_theorem != theorem {
        return Err(format!(
            "post-spend-allowlist-malformed:{context}:theorem-mismatch:{recorded_theorem}!={theorem}"
        ));
    }
    let conclusion_sha256 = required_json_str(map, "conclusion_sha256", &evidence_context)?;
    let answer_sha256 = required_json_str(map, "answer_sha256", &evidence_context)?;
    let object_sha256 = required_json_str(map, "object_sha256", &evidence_context)?;
    for (label, digest) in [
        ("conclusion_sha256", &conclusion_sha256),
        ("answer_sha256", &answer_sha256),
        ("object_sha256", &object_sha256),
    ] {
        if !is_hex64_lower(digest) {
            return Err(format!(
                "post-spend-allowlist-malformed:{context}:bad-{label}:{digest}"
            ));
        }
    }
    let hyp = map
        .get("hyp")
        .and_then(Json::as_i64)
        .ok_or_else(|| format!("post-spend-allowlist-malformed:{context}:missing-hyp"))?;
    if hyp != 0 {
        return Err(format!(
            "post-spend-allowlist-missing-positive-success-evidence:{context}:hyp:{hyp}"
        ));
    }
    let frees = map
        .get("frees")
        .and_then(Json::as_i64)
        .ok_or_else(|| format!("post-spend-allowlist-malformed:{context}:missing-frees"))?;
    if frees != 0 {
        return Err(format!(
            "post-spend-allowlist-missing-positive-success-evidence:{context}:frees:{frees}"
        ));
    }
    let mask_items = map
        .get("axiom_mask")
        .and_then(Json::as_array)
        .ok_or_else(|| format!("post-spend-allowlist-malformed:{context}:missing-axiom-mask"))?;
    let axiom_mask: Vec<i64> = mask_items.iter().filter_map(Json::as_i64).collect();
    if axiom_mask.len() != mask_items.len() || axiom_mask != vec![1, 2, 3] {
        return Err(format!(
            "post-spend-allowlist-missing-positive-success-evidence:{context}:axiom-mask:{axiom_mask:?}"
        ));
    }
    let receipt = required_json_str(map, "receipt", &evidence_context)?;
    if !receipt.starts_with("research/receipts/")
        || !receipt.ends_with(".md")
        || receipt.contains("..")
    {
        return Err(format!(
            "post-spend-allowlist-malformed:{context}:receipt-path:{receipt}"
        ));
    }
    let receipt_sha256 = required_json_str(map, "receipt_sha256", &evidence_context)?;
    if !is_hex64_lower(&receipt_sha256) {
        return Err(format!(
            "post-spend-allowlist-malformed:{context}:bad-receipt-sha256:{receipt_sha256}"
        ));
    }
    let receipt_path = root.join(&receipt);
    let receipt_bytes = fs::read(&receipt_path).map_err(|error| {
        format!(
            "post-spend-allowlist-missing-positive-success-evidence:{context}:receipt-unreadable:{receipt}:{error}"
        )
    })?;
    let actual_sha256 = sha256::hex(&receipt_bytes);
    if actual_sha256 != receipt_sha256 {
        return Err(format!(
            "post-spend-allowlist-missing-positive-success-evidence:{context}:receipt-sha256-mismatch:recorded={receipt_sha256}:actual={actual_sha256}"
        ));
    }
    let receipt_text = std::str::from_utf8(&receipt_bytes).map_err(|error| {
        format!(
            "post-spend-allowlist-missing-positive-success-evidence:{context}:receipt-not-utf8:{receipt}:{error}"
        )
    })?;
    let matched = receipt_text
        .lines()
        .filter(|line| line.starts_with("CheckedVerdict "))
        .any(|line| {
            parse_checked_verdict_line(line).map_or(false, |fields| {
                fields.get("source").map(String::as_str) == Some(task)
                    && fields.get("theorem").map(String::as_str) == Some(theorem)
                    && fields.get("conclusion_sha256").map(String::as_str)
                        == Some(conclusion_sha256.as_str())
                    && fields.get("answer_sha256").map(String::as_str)
                        == Some(answer_sha256.as_str())
                    && fields.get("object_sha256").map(String::as_str)
                        == Some(object_sha256.as_str())
                    && fields.get("hyp").map(String::as_str) == Some("0")
                    && fields.get("frees").map(String::as_str) == Some("0")
                    && fields.get("mask").map(String::as_str) == Some("1,2,3")
            })
        });
    if !matched {
        return Err(format!(
            "post-spend-allowlist-missing-positive-success-evidence:{context}:receipt-checked-verdict-not-matching:{receipt}"
        ));
    }
    Ok(PostSpendSuccessEvidence {
        outcome_class,
        theorem: recorded_theorem,
        conclusion_sha256,
        answer_sha256,
        object_sha256,
        hyp,
        frees,
        axiom_mask,
        receipt,
        receipt_sha256,
    })
}

/// Parse and strictly validate the owner-authorised post-spend admission
/// allowlist.  Every structural problem or missing positive success evidence
/// is refused (fail closed).
///
/// Exposed for tests and for bounded static prerequisite reporting.
pub fn parse_post_spend_allowlist(root: &Path, text: &str) -> Result<PostSpendAllowlist, String> {
    let doc = json::parse_exact(text.as_bytes())
        .map_err(|error| format!("post-spend-allowlist-malformed:json:{error}"))?;
    let map = doc
        .as_obj()
        .ok_or_else(|| "post-spend-allowlist-malformed:root-not-object".to_string())?;
    require_exact_fields(
        map,
        &[
            "schema",
            "task",
            "owner_directive",
            "description",
            "entries",
        ],
        "root",
    )?;
    let schema = required_json_str(map, "schema", "root")?;
    if schema != POST_SPEND_ALLOWLIST_SCHEMA {
        return Err(format!("post-spend-allowlist-malformed:schema:{schema}"));
    }
    let task_field = required_json_str(map, "task", "root")?;
    if task_field != POST_SPEND_ALLOWLIST_TASK {
        return Err(format!("post-spend-allowlist-malformed:task:{task_field}"));
    }
    let description = required_json_str(map, "description", "root")?;
    if description.trim().is_empty() {
        return Err("post-spend-allowlist-malformed:empty-description".to_string());
    }
    let directive = map
        .get("owner_directive")
        .and_then(Json::as_obj)
        .ok_or_else(|| "post-spend-allowlist-malformed:missing-owner-directive".to_string())?;
    require_exact_fields(
        directive,
        &["source", "decision", "scope", "text"],
        "owner_directive",
    )?;
    let owner_directive_source = required_json_str(directive, "source", "owner_directive")?;
    if owner_directive_source.trim().is_empty() {
        return Err("post-spend-allowlist-malformed:owner_directive:empty-source".to_string());
    }
    let owner_directive_decision = required_json_str(directive, "decision", "owner_directive")?;
    if owner_directive_decision != POST_SPEND_DECISION_REL {
        return Err(format!(
            "post-spend-allowlist-malformed:owner_directive:decision:{owner_directive_decision}"
        ));
    }
    let directive_scope = required_json_str(directive, "scope", "owner_directive")?;
    if directive_scope != POST_SPEND_SCOPE {
        return Err(format!(
            "post-spend-allowlist-malformed:owner_directive:scope:{directive_scope}"
        ));
    }
    let directive_text = required_json_str(directive, "text", "owner_directive")?;
    if directive_text.trim().is_empty() {
        return Err("post-spend-allowlist-malformed:owner_directive:empty-text".to_string());
    }
    let rows = map
        .get("entries")
        .and_then(Json::as_array)
        .ok_or_else(|| "post-spend-allowlist-malformed:missing-entries".to_string())?;
    let mut entries = Vec::with_capacity(rows.len());
    let mut seen_tasks: BTreeSet<String> = BTreeSet::new();
    for (index, row) in rows.iter().enumerate() {
        let context = format!("entry[{index}]");
        let fields = row
            .as_obj()
            .ok_or_else(|| format!("post-spend-allowlist-malformed:{context}:not-object"))?;
        require_exact_fields(
            fields,
            &[
                "task",
                "arch",
                "original_spend_status",
                "historical_outcome_preserved",
                "scope",
                "blind_evaluation_eligible",
                "protected_evaluation_eligible",
                "reserve_spend_eligible",
                "success_evidence",
            ],
            &context,
        )?;
        let task = required_json_str(fields, "task", &context)?;
        let (arch, _base, theorem) = task_parts(&task)
            .map_err(|error| format!("post-spend-allowlist-malformed:{context}:{error}"))?;
        let recorded_arch = required_json_str(fields, "arch", &context)?;
        if recorded_arch != arch {
            return Err(format!(
                "post-spend-allowlist-malformed:{context}:arch-mismatch:{recorded_arch}!={arch}"
            ));
        }
        let original_spend_status = required_json_str(fields, "original_spend_status", &context)?;
        if original_spend_status != "spent" {
            return Err(format!(
                "post-spend-allowlist-malformed:{context}:original-spend-status:{original_spend_status}"
            ));
        }
        let historical_outcome_preserved = fields
            .get("historical_outcome_preserved")
            .and_then(Json::as_bool)
            .ok_or_else(|| {
                format!(
                    "post-spend-allowlist-malformed:{context}:missing-bool:historical_outcome_preserved"
                )
            })?;
        if !historical_outcome_preserved {
            return Err(format!(
                "post-spend-allowlist-malformed:{context}:historical-outcome-not-preserved"
            ));
        }
        let scope = required_json_str(fields, "scope", &context)?;
        if scope != POST_SPEND_SCOPE {
            return Err(format!(
                "post-spend-allowlist-malformed:{context}:scope:{scope}"
            ));
        }
        require_false_bool(fields, "blind_evaluation_eligible", &context)?;
        require_false_bool(fields, "protected_evaluation_eligible", &context)?;
        require_false_bool(fields, "reserve_spend_eligible", &context)?;
        let evidence_value = fields.get("success_evidence").ok_or_else(|| {
            format!("post-spend-allowlist-malformed:{context}:missing-success-evidence")
        })?;
        let success_evidence =
            parse_post_spend_success_evidence(root, &task, theorem, evidence_value, &context)?;
        if !seen_tasks.insert(task.clone()) {
            return Err(format!(
                "post-spend-allowlist-malformed:duplicate-task:{task}"
            ));
        }
        entries.push(PostSpendAllowEntry {
            task,
            arch: recorded_arch,
            original_spend_status,
            historical_outcome_preserved,
            scope,
            blind_evaluation_eligible: false,
            protected_evaluation_eligible: false,
            reserve_spend_eligible: false,
            success_evidence,
        });
    }
    Ok(PostSpendAllowlist {
        task: task_field,
        owner_directive_source,
        owner_directive_decision,
        entries,
    })
}

/// Load the committed post-spend allowlist.  A missing file yields `Ok(None)`
/// (spent targets stay refused by default); unreadable or malformed content is
/// refused.
pub fn load_post_spend_allowlist(root: &Path) -> Result<Option<PostSpendAllowlist>, String> {
    let path = root.join(POST_SPEND_ALLOWLIST_REL);
    match fs::read_to_string(&path) {
        Ok(text) => parse_post_spend_allowlist(root, &text)
            .map(Some)
            .map_err(|error| format!("policy:{error}")),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(format!(
            "policy:post-spend-allowlist-unreadable:{}: {error}",
            path.display()
        )),
    }
}

fn read_optional_policy_manifest(root: &Path, rel: &str) -> Result<Option<Json>, String> {
    let path = root.join(rel);
    match fs::read(&path) {
        Ok(bytes) => json::parse(&bytes)
            .map(Some)
            .map_err(|error| format!("policy:manifest-malformed:{rel}:{error}")),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(format!("policy:manifest-unreadable:{rel}:{error}")),
    }
}

fn load_policy_guard_sets(root: &Path) -> Result<(BTreeSet<String>, BTreeSet<String>), String> {
    let mut active: BTreeSet<String> = BTreeSet::new();
    let mut spent: BTreeSet<String> = BTreeSet::new();
    if let Some(doc) = read_optional_policy_manifest(root, "research/axis-a/sealed-reserve.json")? {
        for item in json_strings_or_object_keys(&doc, "tasks") {
            active.insert(item);
        }
    }
    if let Some(doc) =
        read_optional_policy_manifest(root, "research/axis-a/sealed-reserve-spent.json")?
    {
        for item in json_strings_or_object_keys(&doc, "tasks") {
            spent.insert(item);
        }
        // `tekmerion.sealed-reserve-spent/v1` stores `spent` as an object
        // mapping task id -> reason.  Collect those keys; also tolerate a
        // string array if a future manifest uses one.
        for item in json_strings_or_object_keys(&doc, "spent") {
            spent.insert(item);
        }
    }
    Ok((active, spent))
}

fn preregistration_mentions_task(doc: &Json, task: &str) -> bool {
    let matches_task = |value: &Json| -> bool {
        value.as_str() == Some(task)
            || value.get_str("task") == Some(task)
            || value.get_str("id") == Some(task)
    };
    if doc.get("target").map(&matches_task).unwrap_or(false) {
        return true;
    }
    if doc.get_str("task") == Some(task) {
        return true;
    }
    for key in ["targets", "allowlist"] {
        if let Some(items) = doc.get(key).and_then(Json::as_array) {
            if items.iter().any(&matches_task) {
                return true;
            }
        }
    }
    false
}

fn preregistered_sealed_target(root: &Path, task: &str) -> bool {
    let Ok(entries) = fs::read_dir(root.join("research/sealed")) else {
        return false;
    };
    for entry in entries.filter_map(|e| e.ok()) {
        let dir = entry.path();
        if !dir.is_dir() {
            continue;
        }
        let Ok(files) = fs::read_dir(&dir) else {
            continue;
        };
        for file in files.filter_map(|e| e.ok()) {
            let path = file.path();
            let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
            if !(name.starts_with("preregistration") && name.ends_with(".json")) {
                continue;
            }
            if let Ok(bytes) = fs::read(&path) {
                if let Ok(doc) = json::parse(&bytes) {
                    if preregistration_mentions_task(&doc, task) {
                        return true;
                    }
                }
            }
        }
    }
    false
}

/// Refuse a task that is on an active reserve, a spent reserve record, or named
/// as a preregistered sealed target.  Public benchmark candidates are allowed.
///
/// The owner-authorised post-spend admission transition can let a task that is
/// currently spent and listed in a valid `post-spend-admission-allowlist.json`
/// (with positive CheckedVerdict success evidence) proceed **to the next
/// admission requirement** for official-corpus-admission checking only, even
/// when it is also named in a historical preregistration record.  It never
/// overrides the active-reserve guard; preregistered targets that are not both
/// spent and validly allowlisted remain refused; and it never makes a spent
/// target eligible for a blind/protected evaluation or reserve spend (see
/// `blind_attempt_guard`).  Malformed allowlist records and unreadable or
/// malformed manifests fail closed.
pub fn policy_guard(root: &Path, task: &str) -> Result<(), String> {
    let allowlist = load_post_spend_allowlist(root)?;
    let (active, spent) = load_policy_guard_sets(root)?;
    if active.contains(task) {
        return Err(format!("policy:reserved-or-sealed-target:{task}"));
    }
    let allowed = allowlist
        .as_ref()
        .map(|list| list.allows(task))
        .unwrap_or(false);
    let is_spent = spent.contains(task);
    if is_spent && !allowed {
        return Err(format!("policy:reserved-or-sealed-target:{task}"));
    }
    if preregistered_sealed_target(root, task) && !(is_spent && allowed) {
        return Err(format!("policy:preregistered-sealed-target:{task}"));
    }
    Ok(())
}

/// Guard for any blind/protected evaluation or reserve spend.  A spent target
/// remains permanently ineligible even when the post-spend admission allowlist
/// permits official-corpus admission consideration.
pub fn blind_attempt_guard(root: &Path, task: &str) -> Result<(), String> {
    let (active, spent) = load_policy_guard_sets(root)?;
    if active.contains(task) {
        return Err(format!("policy:blind-attempt-ineligible:reserved:{task}"));
    }
    if spent.contains(task) {
        return Err(format!("policy:blind-attempt-ineligible:spent:{task}"));
    }
    if preregistered_sealed_target(root, task) {
        return Err(format!(
            "policy:blind-attempt-ineligible:preregistered:{task}"
        ));
    }
    Ok(())
}

/// Format a coverage row exactly as the committed ledger does (every field
/// quoted).
pub fn format_coverage_row(
    task: &str,
    arch: &str,
    op: &str,
    family: &str,
    status: &str,
    solver: &str,
    provenance: &str,
    construction: &str,
) -> String {
    let fields = [
        task,
        arch,
        op,
        family,
        status,
        solver,
        provenance,
        construction,
    ];
    fields
        .iter()
        .map(|field| format!("\"{}\"", field.replace('"', "\"\"")))
        .collect::<Vec<_>>()
        .join(",")
}

/// Replace exactly one line of `coverage.csv` whose first field matches `task`.
pub fn replace_coverage_row(text: &str, task: &str, new_line: &str) -> Result<String, String> {
    let terminator = if text.contains("\r\n") { "\r\n" } else { "\n" };
    let mut lines: Vec<String> = text
        .split('\n')
        .map(|line| line.strip_suffix('\r').unwrap_or(line).to_string())
        .collect();
    let trailing = text.ends_with('\n');
    if trailing {
        lines.pop();
    }
    let mut found = 0usize;
    for line in lines.iter_mut() {
        if line.trim().is_empty() {
            continue;
        }
        if let Ok(mut rows) = csv::parse(line) {
            if let Some(row) = rows.drain(..).next() {
                if row.first().map(String::as_str) == Some(task) {
                    *line = new_line.to_string();
                    found += 1;
                }
            }
        }
    }
    if found != 1 {
        return Err(format!("coverage-row:{task}:matched={found}"));
    }
    let mut out = lines.join(terminator);
    if trailing {
        out.push_str(terminator);
    }
    Ok(out)
}

/// Append one CSV record using the file's existing line terminator.
pub fn append_csv_row(text: &str, row: &str) -> String {
    let terminator = if text.contains("\r\n") { "\r\n" } else { "\n" };
    let mut out = text.to_string();
    if !out.ends_with('\n') {
        out.push_str(terminator);
    }
    out.push_str(row);
    out.push_str(terminator);
    out
}

fn csv_map(root: &Path, rel: &str) -> Result<BTreeMap<String, BTreeMap<String, String>>, String> {
    let text = fs::read_to_string(root.join(rel)).map_err(|e| format!("{rel}: {e}"))?;
    let rows = csv::parse_dicts(&text)?;
    let mut map = BTreeMap::new();
    for row in rows {
        if let Some(task) = row.get("task") {
            map.insert(task.clone(), row);
        }
    }
    Ok(map)
}

fn sha256_file(path: &Path) -> Result<String, String> {
    sha256::hex_file(path).map_err(|e| format!("{}: {e}", path.display()))
}

/// Find the unique `<base>.o` compiled object under `.bench/s2n-bignum/<arch>/`.
pub fn discover_object(root: &Path, arch: &str, base: &str) -> Result<PathBuf, String> {
    let wanted = format!("{base}.o");
    let mut found = Vec::new();
    let mut stack = vec![root.join(".bench/s2n-bignum").join(arch)];
    while let Some(dir) = stack.pop() {
        let entries = match fs::read_dir(&dir) {
            Ok(entries) => entries,
            Err(_) => continue,
        };
        for entry in entries.filter_map(|e| e.ok()) {
            let path = entry.path();
            let name = entry.file_name();
            let name = name.to_string_lossy();
            if name == "proofs" || name == "ml_files" || name == "toplevel-thms" {
                continue;
            }
            if path.is_dir() {
                stack.push(path);
            } else if name == wanted {
                found.push(path);
            }
        }
    }
    found.sort();
    if found.len() != 1 {
        return Err(format!(
            "object-discovery:{arch}/{wanted}:matches={}",
            found.len()
        ));
    }
    Ok(found.remove(0))
}

fn relative_to(root: &Path, path: &Path) -> String {
    path.strip_prefix(root)
        .unwrap_or(path)
        .to_string_lossy()
        .replace('\\', "/")
}

fn run_captured(program: &Path, args: &[String], cwd: &Path) -> Result<(i32, String), String> {
    let output = Command::new(program)
        .args(args)
        .current_dir(cwd)
        .output()
        .map_err(|e| format!("spawn {}: {e}", program.display()))?;
    let mut text = String::from_utf8_lossy(&output.stdout).into_owned();
    if !text.ends_with('\n') {
        text.push('\n');
    }
    text.push_str(&String::from_utf8_lossy(&output.stderr));
    Ok((output.status.code().unwrap_or(-1), text))
}

fn cap_gb(cap: &str) -> Result<u64, String> {
    let trimmed = cap.trim().trim_end_matches(['G', 'g', 'B', 'b']);
    trimmed
        .parse::<u64>()
        .map_err(|_| format!("invalid --cap value: {cap}"))
}

fn free_g_text() -> String {
    match Command::new("free").arg("-g").output() {
        Ok(output) => String::from_utf8_lossy(&output.stdout).into_owned(),
        Err(_) => String::new(),
    }
}

fn available_gb(free_text: &str) -> Option<u64> {
    for line in free_text.lines() {
        if line.trim_start().starts_with("Mem:") {
            let fields: Vec<&str> = line.split_whitespace().collect();
            if let Some(last) = fields.last() {
                return last.parse::<u64>().ok();
            }
        }
    }
    None
}

fn extract_problem_query(root: &Path, task: &str, out: &Path) -> Result<(), String> {
    let problems = root.join(".bench/problems.json");
    if !problems.is_file() {
        return Err("problem-set-missing:.bench/problems.json".to_string());
    }
    let run_native = root.join("tools/run_native.sh");
    let (rc, text) = run_captured(
        &run_native,
        &[
            root.to_string_lossy().into_owned(),
            "script_support".to_string(),
            "problem-query".to_string(),
            "--problems".to_string(),
            problems.to_string_lossy().into_owned(),
            "--task".to_string(),
            task.to_string(),
            "--out".to_string(),
            out.to_string_lossy().into_owned(),
        ],
        root,
    )?;
    if rc != 0 {
        return Err(format!("problem-query-failed:rc={rc}:{}", text.trim()));
    }
    Ok(())
}

fn frozen_emitter(root: &Path, arch: &str) -> Result<(String, PathBuf, String), String> {
    let frozen_path = root.join("research/sealed/frozen.json");
    let bytes = fs::read(&frozen_path).map_err(|e| format!("frozen.json: {e}"))?;
    let doc = json::parse(&bytes).map_err(|e| format!("frozen.json parse: {e}"))?;
    let wanted = if arch == "x86" { "emit_x86" } else { "emit" };
    let entries = doc
        .get("engine_binaries")
        .and_then(Json::as_array)
        .ok_or_else(|| "frozen.json: engine_binaries missing".to_string())?;
    for entry in entries {
        if entry.get_str("name") != Some(wanted) {
            continue;
        }
        let rel = entry
            .get_str("path")
            .ok_or_else(|| "frozen emitter path missing".to_string())?;
        let sha = entry
            .get_str("sha256")
            .ok_or_else(|| "frozen emitter sha256 missing".to_string())?;
        let path = root.join(rel);
        if !path.is_file() {
            return Err(format!("frozen-emitter-missing:{rel}"));
        }
        let actual = sha256_file(&path)?;
        if actual != sha {
            return Err(format!(
                "frozen-emitter-digest-mismatch:{rel}:recorded={sha}:actual={actual}"
            ));
        }
        return Ok((wanted.to_string(), path, sha.to_string()));
    }
    Err(format!("frozen-emitter-not-found:{wanted}"))
}

fn emit_answer(
    root: &Path,
    task: &str,
    arch: &str,
    object: &Path,
    statement: &Path,
    out_a: &Path,
    out_b: &Path,
) -> Result<(String, Vec<String>, String, String, String), String> {
    let (_name, emitter, emitter_sha) = frozen_emitter(root, arch)?;
    let emitter_rel = relative_to(root, &emitter);
    let mut routes = Vec::new();
    let mut digests = Vec::new();
    let mut command = String::new();
    for out in [out_a, out_b] {
        let args = vec![
            "--task".to_string(),
            task.to_string(),
            "--mode".to_string(),
            "answer".to_string(),
            "--out".to_string(),
            out.to_string_lossy().into_owned(),
            "--object".to_string(),
            object.to_string_lossy().into_owned(),
            "--query".to_string(),
            statement.to_string_lossy().into_owned(),
        ];
        if command.is_empty() {
            command = format!(
                "{} --task {} --mode answer --out {} --object {} --query {}",
                emitter_rel,
                task,
                relative_to(root, out),
                relative_to(root, object),
                relative_to(root, statement)
            );
        }
        let (rc, text) = run_captured(&emitter, &args, root)?;
        if rc != 0 {
            return Err(format!("emitter-refused:rc={rc}:{}", text.trim()));
        }
        for line in text.lines() {
            if line.starts_with("ROUTE_SELECTION ") || line.starts_with("ROUTE_REASON ") {
                routes.push(line.trim().to_string());
            }
        }
        if !out.is_file() {
            return Err(format!("emitter-no-output:{}", out.display()));
        }
        digests.push(sha256_file(out)?);
    }
    if digests[0] != digests[1] {
        return Err(format!(
            "emitter-nondeterministic:{} vs {}",
            digests[0], digests[1]
        ));
    }
    if !routes.iter().any(|l| l.starts_with("ROUTE_SELECTION ")) {
        return Err("emitter-route-selection-missing".to_string());
    }
    Ok((digests.remove(0), routes, emitter_rel, emitter_sha, command))
}

fn provenance_evidence(root: &Path) -> Result<Json, Vec<String>> {
    let mut problems = Vec::new();
    let log = root.join("research/axis-a/proof-consultations.jsonl");
    let lines = match fs::read_to_string(&log) {
        Ok(text) => text.lines().filter(|line| !line.trim().is_empty()).count(),
        Err(error) => {
            problems.push(format!("proof-consultation-log-unreadable:{error}"));
            0
        }
    };
    if lines > 0 {
        problems.push(format!("proof-consultations-recorded:{lines}"));
    }
    if !problems.is_empty() {
        return Err(problems);
    }
    Ok(Json::object([
        ("proof_consultations_lines", Json::Int(0)),
        ("human_proof_consulted", Json::Bool(false)),
        ("basis", Json::Str(
            "frozen-emitter-generated; proof-consultation log empty; sealed capture manifest reports upstream proof reachable=no read=no".into(),
        )),
        ("token_lcs_measured", Json::Bool(false)),
        (
            "limitation",
            Json::Str(
                "human-proof text-provenance (token LCS) is not measured because the proof tree is locked (decision 0002); this record is not used to inflate the historical XCII.22 text-structural census".into(),
            ),
        ),
    ]))
}

fn solver_label(answer_text: &str) -> &'static str {
    if SOLVER_TOKENS
        .iter()
        .any(|token| answer_text.contains(token))
    {
        "solver-assisted"
    } else {
        "solver-free"
    }
}

fn audit_has_answer(root: &Path, task: &str, answer_sha: &str) -> Result<bool, String> {
    let path = root.join("research/receipts/xcii329-accepted-identity-audit.json");
    let bytes = fs::read(&path).map_err(|e| format!("audit-unreadable:{e}"))?;
    let doc = json::parse(&bytes)?;
    let tasks = doc
        .get("tasks")
        .and_then(Json::as_array)
        .ok_or_else(|| "audit-tasks-missing".to_string())?;
    for row in tasks {
        if row.get_str("task") == Some(task) {
            return Ok(row.get_str("answer_sha256") == Some(answer_sha));
        }
    }
    Ok(false)
}

fn replay_row_for(root: &Path, task: &str) -> Result<Option<Json>, String> {
    let path = root.join("research/receipts/xcii25-dependency-closed-replay.json");
    let bytes = fs::read(&path).map_err(|e| format!("replay-unreadable:{e}"))?;
    let doc = json::parse(&bytes)?;
    let mut found: Option<Json> = None;
    let consider = |rows: Option<&[Json]>, found: &mut Option<Json>| {
        if let Some(rows) = rows {
            for row in rows {
                if row.get_str("task") == Some(task) {
                    *found = Some(row.clone());
                }
            }
        }
    };
    consider(doc.get("rows").and_then(Json::as_array), &mut found);
    if let Some(map) = doc.as_obj() {
        for (key, value) in map {
            if key == "rows" {
                continue;
            }
            if let Some(rows) = value.get("rows").and_then(Json::as_array) {
                consider(Some(rows), &mut found);
            }
        }
    }
    Ok(found)
}

/// Check the established admission-evidence cycle artifacts (the historical
/// `re_adjudicate` / `evidence_dimensions` requirements) in addition to the
/// substantive checks performed in `check_candidate`.
pub fn existing_admission_requirements(
    root: &Path,
    task: &str,
    arch: &str,
    base: &str,
    theorem: &str,
    answer_sha: &str,
) -> Vec<String> {
    let mut problems = Vec::new();
    let slug = format!("{}__{}__{}", arch, base, theorem);

    match audit_has_answer(root, task, answer_sha) {
        Ok(true) => {}
        Ok(false) => problems
            .push("existing-admission:audit-identity-row-missing-or-answer-mismatch".to_string()),
        Err(error) => problems.push(format!("existing-admission:audit:{error}")),
    }

    match replay_row_for(root, task) {
        Ok(Some(row)) => {
            let status = row.get_str("status").unwrap_or("");
            let mask = row
                .get("axiom_mask_ids")
                .and_then(Json::as_array)
                .map(|items| items.iter().filter_map(Json::as_i64).collect::<Vec<i64>>())
                .unwrap_or_default();
            if status != "PASS" || mask != vec![1, 2, 3] {
                problems.push(format!(
                    "existing-admission:dependency-closed-replay-row-not-foundational:status={status}:mask={mask:?}"
                ));
            }
            if row.get_i64("nhyps") != Some(0) || row.get_i64("nfrees") != Some(0) {
                problems.push(
                    "existing-admission:dependency-closed-replay-row-not-hypothesis-free"
                        .to_string(),
                );
            }
        }
        Ok(None) => {
            problems.push("existing-admission:dependency-closed-replay-row-missing".to_string())
        }
        Err(error) => problems.push(format!("existing-admission:replay:{error}")),
    }

    let emission = csv_map(root, "research/axis-a/current-emission.csv").unwrap_or_default();
    match emission.get(task) {
        Some(row) => {
            let emitted = row
                .get("emitted_sha256")
                .map(|s| s.trim().to_ascii_lowercase())
                .unwrap_or_default();
            let audit_sha = row
                .get("audit_sha256")
                .map(|s| s.trim().to_ascii_lowercase())
                .unwrap_or_default();
            let matches = row
                .get("matches")
                .map(|s| s.trim().to_ascii_lowercase())
                .unwrap_or_default();
            if emitted != answer_sha || audit_sha != answer_sha || matches != "yes" {
                problems.push(format!(
                    "existing-admission:current-emission-row-does-not-bind-emitted-answer:matches={matches}"
                ));
            }
        }
        None => problems.push("existing-admission:current-emission-row-missing".to_string()),
    }

    let construction = root
        .join("research/axis-a/construction-records")
        .join(format!("{task}.construction.json"));
    if !construction.is_file() {
        problems.push("existing-admission:construction-record-missing".to_string());
    }

    let dimensions = csv_map(root, "research/axis-a/evidence-dimensions.csv").unwrap_or_default();
    match dimensions.get(task) {
        Some(row) => {
            if row.get("currently_admissible").map(String::as_str) != Some("yes") {
                problems.push(format!(
                    "existing-admission:evidence-dimension-not-admissible:{}",
                    row.get("currently_admissible").cloned().unwrap_or_default()
                ));
            }
        }
        None => problems.push("existing-admission:evidence-dimensions-row-missing".to_string()),
    }

    let keys = csv_map(root, "research/axis-a/evidence-keys.csv").unwrap_or_default();
    if !keys.contains_key(task) {
        problems.push("existing-admission:evidence-keys-row-missing".to_string());
    }

    let observation = root
        .join("research/axis-a/observations")
        .join(&slug)
        .join("observation.json");
    if !observation.is_file() {
        problems.push("existing-admission:bound-observation-missing".to_string());
    }
    let semantics = root
        .join(".bench/s2n-bignum")
        .join(arch)
        .join("proofs/base.ml");
    if fs::metadata(&semantics).is_err() {
        match crate::tools::semantics_model_allowlist::locked_allowance(root, arch) {
            Ok(Some(_entry)) => {}
            Ok(None) => problems.push(format!(
                "existing-admission:isa-semantics-model-unavailable:{} (proof tree locked under decision 0002; the sanctioned bound-observation builder must hash this model)",
                relative_to(root, &semantics)
            )),
            Err(error) => problems.push(format!(
                "existing-admission:isa-semantics-model-allowlist:{error}"
            )),
        }
    }

    let provenance_audit = root.join("research/receipts/xcii22-provenance-audit.json");
    let provenance_ok = fs::read(&provenance_audit)
        .ok()
        .and_then(|bytes| json::parse(&bytes).ok())
        .and_then(|doc| {
            doc.get("tasks")
                .and_then(Json::as_array)
                .map(|items| items.iter().any(|row| row.get_str("task") == Some(task)))
        })
        .unwrap_or(false);
    if !provenance_ok {
        problems.push(
            "existing-admission:text-provenance-measurement-missing (token-LCS measurement against the upstream proof cannot be produced while the proof tree is locked)"
                .to_string(),
        );
    }

    let mut evaluator_ok = false;
    for receipt in crate::tools::evidence_dimensions::VERDICT_RECEIPTS {
        let path = root.join("research/receipts").join(receipt);
        if let Ok(text) = fs::read_to_string(&path) {
            for line in text.lines() {
                if let Ok(mut rows) = csv::parse(line) {
                    if let Some(row) = rows.drain(..).next() {
                        if row.len() == 2 && row[0] == task && row[1] == "OK" {
                            evaluator_ok = true;
                        }
                    }
                }
            }
        }
    }
    if !evaluator_ok {
        problems.push(
            "existing-admission:official-evaluator-ok-verdict-missing (the historical evaluator is Python-only and was not run; the fresh sealed CheckedVerdict is recorded as the substitute validity evidence)"
                .to_string(),
        );
    }
    problems
}

fn parse_manifest(text: &str) -> BTreeMap<String, String> {
    let mut map = BTreeMap::new();
    for line in text.lines() {
        if let Some((key, value)) = line.split_once('=') {
            if !key.contains(char::is_whitespace) {
                map.insert(key.trim().to_string(), value.trim().to_string());
            }
        }
    }
    map
}

struct CandidateContext {
    workdir: PathBuf,
    cap: String,
    timeout: i64,
    library_dir: PathBuf,
}

#[derive(Clone)]
struct StagedCandidate {
    task: String,
    arch: String,
    base: String,
    theorem: String,
    slug: String,
    op: String,
    family: String,
    solver: String,
    object_actual: PathBuf,
    object_rel: String,
    object_sha: String,
    statement_actual: PathBuf,
    statement_file_sha: String,
    expected_statement_sha: String,
    statement_source: String,
    answer_actual: PathBuf,
    answer_sha: String,
    answer_bytes: Vec<u8>,
    capture_workdir: PathBuf,
    capture_log_path: PathBuf,
    capture_log_text: String,
    capture_elapsed_s: f64,
    adjudicator_actual: PathBuf,
    emitter_command: String,
    emitter_rel: String,
    emitter_sha: String,
    staged_expected_row: Option<String>,
    staged_artifact_row: Option<String>,
}

struct PreparedUpdate {
    expected_text: String,
    artifacts_text: String,
    coverage_text: String,
    summary_text: String,
    replay_text: String,
    audit_text: String,
    emission_text: String,
    dimensions_text: String,
    keys_text: String,
    verdict_text: String,
    transaction: Json,
    files: Vec<(String, Vec<u8>)>,
    staged_expected_rows: usize,
    staged_artifact_rows: usize,
    admitted_tasks: Vec<String>,
}

struct CandidateOutcome {
    task: String,
    arch: String,
    admitted: bool,
    reasons: Vec<String>,
    record: Json,
    staged_expected_row: Option<String>,
    staged_artifact_row: Option<String>,
    coverage_line: Option<String>,
    answer_bytes: Option<Vec<u8>>,
    statement_bytes: Option<Vec<u8>>,
    answer_sha: Option<String>,
    staged: Option<StagedCandidate>,
}

fn check_candidate(root: &Path, task: &str, ctx: &CandidateContext) -> CandidateOutcome {
    let mut reasons: Vec<String> = Vec::new();
    let mut record_fields: Vec<(String, Json)> = Vec::new();
    let mut staged_expected_row = None;
    let mut staged_artifact_row = None;
    let mut coverage_line = None;
    let mut answer_bytes = None;
    let mut statement_bytes = None;
    let mut answer_sha_out = None;
    let mut staged_candidate: Option<StagedCandidate> = None;
    let mut capture_context: Option<(PathBuf, PathBuf, String, f64)> = None;

    let (arch, base, theorem) = match task_parts(task) {
        Ok(parts) => parts,
        Err(error) => {
            return CandidateOutcome {
                task: task.to_string(),
                arch: String::new(),
                admitted: false,
                reasons: vec![error],
                record: Json::object([("task", Json::Str(task.into()))]),
                staged_expected_row,
                staged_artifact_row,
                coverage_line,
                answer_bytes,
                statement_bytes,
                answer_sha: answer_sha_out,
                staged: None,
            }
        }
    };
    let slug = format!("{}__{}__{}", arch, base, theorem);
    let slug_dir = ctx.workdir.join(&slug);
    if let Err(error) = fs::create_dir_all(&slug_dir) {
        reasons.push(format!("workdir-create-failed:{error}"));
    }
    if let Err(error) = policy_guard(root, task) {
        reasons.push(error);
    }

    // Coverage row must exist and be a candidate (`unsupported`).
    let coverage = match csv_map(root, "research/axis-a/coverage.csv") {
        Ok(map) => map,
        Err(error) => {
            reasons.push(format!("coverage-unreadable:{error}"));
            BTreeMap::new()
        }
    };
    let coverage_row = coverage.get(task).cloned();
    let mut op = String::new();
    let mut family = String::new();
    match &coverage_row {
        Some(row) => {
            let status = row.get("status").map(String::as_str).unwrap_or("");
            if status != "unsupported" {
                reasons.push(format!("coverage-status-not-candidate:{status}"));
            }
            if row.get("arch").map(String::as_str) != Some(arch) {
                reasons.push(format!(
                    "coverage-arch-mismatch:{}",
                    row.get("arch").cloned().unwrap_or_default()
                ));
            }
            op = row.get("op").cloned().unwrap_or_default();
            family = row.get("family").cloned().unwrap_or_default();
        }
        None => reasons.push(format!("coverage-row-missing:{task}")),
    }

    // Expected-statement identity: fresh sealed derivation vs the table.
    let statement_path = slug_dir.join("statement.txt");
    if let Err(error) = extract_problem_query(root, task, &statement_path) {
        reasons.push(error);
    }
    let statement_sha = statement_path
        .is_file()
        .then(|| sha256_file(&statement_path).ok())
        .flatten();
    if statement_path.is_file() {
        statement_bytes = fs::read(&statement_path).ok();
    }
    let expected_table =
        csv_map(root, "research/axis-a/expected-statements.csv").unwrap_or_default();
    let expected_row = expected_table.get(task);
    let recorded_expected = expected_row
        .and_then(|row| row.get("expected_statement_sha256"))
        .cloned()
        .unwrap_or_default();
    let recorded_source = expected_row
        .and_then(|row| row.get("statement_source"))
        .cloned()
        .unwrap_or_default();
    if let Some(row) = expected_row {
        if !is_hex64(&recorded_expected) {
            reasons.push("expected-statements:digest-invalid".to_string());
        }
        if !recorded_source.starts_with(".bench/problems.json#") {
            reasons.push(format!(
                "expected-statements:statement-source:{recorded_source}"
            ));
        }
    }
    let derive_workdir = slug_dir.join("derive");
    let _ = fs::remove_dir_all(&derive_workdir);
    if let Err(error) = fs::create_dir_all(&derive_workdir) {
        reasons.push(format!("derive-workdir:{error}"));
    }
    let cap_tool = root.join("tools/cap.sh");
    let capture_tool = root.join("tools/sealed_capture.sh");
    let mut derived_expected = String::new();
    let mut derive_transcript_sha = String::new();
    // Resolve the artifact binding before derive/capture so both bind the same
    // live object bytes.
    let artifacts_table =
        csv_map(root, "research/axis-a/artifact-bindings.csv").unwrap_or_default();
    let artifact_row = artifacts_table.get(task);
    let mut object_path: Option<PathBuf> = None;
    let mut object_sha = String::new();
    let mut object_rel = String::new();
    match artifact_row {
        Some(row) => {
            let recorded_path = row.get("object_path").cloned().unwrap_or_default();
            let recorded_sha = row
                .get("object_sha256")
                .cloned()
                .unwrap_or_default()
                .trim()
                .to_ascii_lowercase();
            if !is_hex64(&recorded_sha) {
                reasons.push("artifact-binding:digest-invalid".to_string());
            }
            if recorded_path.contains("/proofs/")
                || recorded_path.contains("/ml_files/")
                || recorded_path.contains("/toplevel-thms/")
                || !recorded_path.starts_with(".bench/s2n-bignum/")
            {
                reasons.push(format!("artifact-binding:unsafe-path:{recorded_path}"));
            }
            let candidate = root.join(&recorded_path);
            if !candidate.is_file() {
                reasons.push(format!("artifact-missing:{recorded_path}"));
            } else {
                let stem_ok = candidate
                    .file_stem()
                    .and_then(|s| s.to_str())
                    .map(|s| s == base)
                    .unwrap_or(false);
                if !stem_ok {
                    reasons.push(format!(
                        "artifact-binding:routine-mismatch:{recorded_path}:expected={base}.o"
                    ));
                }
                match sha256_file(&candidate) {
                    Ok(actual) => {
                        if actual != recorded_sha {
                            reasons.push(format!(
                                "artifact-sha256-mismatch:recorded={recorded_sha}:actual={actual}"
                            ));
                        }
                        object_sha = actual;
                        object_path = Some(candidate);
                        object_rel = recorded_path;
                    }
                    Err(error) => reasons.push(error),
                }
            }
        }
        None => match discover_object(root, arch, base) {
            Ok(found) => match sha256_file(&found) {
                Ok(actual) => {
                    object_rel = relative_to(root, &found);
                    let row = format!("{task},{object_rel},{actual},sha256sum {object_rel}");
                    staged_artifact_row = Some(row);
                    object_sha = actual;
                    object_path = Some(found);
                }
                Err(error) => reasons.push(error),
            },
            Err(error) => reasons.push(error),
        },
    }

    // Fresh sealed expected-statement derivation.
    if statement_path.is_file() {
        if let Some(object) = &object_path {
            let args = vec![
                "--timeout".to_string(),
                "1200".to_string(),
                "6G".to_string(),
                "--".to_string(),
                capture_tool.to_string_lossy().into_owned(),
                "--task".to_string(),
                task.to_string(),
                "--arch".to_string(),
                arch.to_string(),
                "--statement".to_string(),
                statement_path.to_string_lossy().into_owned(),
                "--library-dir".to_string(),
                ctx.library_dir.to_string_lossy().into_owned(),
                "--object".to_string(),
                object.to_string_lossy().into_owned(),
                "--derive-expected".to_string(),
                "--cap".to_string(),
                "6G".to_string(),
                "--timeout".to_string(),
                "900".to_string(),
                "--workdir".to_string(),
                derive_workdir.to_string_lossy().into_owned(),
            ];
            match run_captured(&cap_tool, &args, root) {
                Ok((rc, text)) => {
                    let expected_lines: Vec<&str> = text
                        .lines()
                        .filter_map(|line| line.strip_prefix("===EXPECTED=== "))
                        .collect();
                    if rc != 0 || expected_lines.len() != 1 {
                        reasons.push(format!(
                            "derive-expected:rc={rc}:expected-lines={}",
                            expected_lines.len()
                        ));
                    } else {
                        derived_expected = expected_lines[0].trim().to_ascii_lowercase();
                        if !is_hex64(&derived_expected) {
                            reasons.push("derive-expected:digest-invalid".to_string());
                        }
                        if let Ok(bytes) = fs::read(derive_workdir.join("verdict.transcript")) {
                            derive_transcript_sha = sha256::hex(&bytes);
                        }
                        if !recorded_expected.is_empty() && recorded_expected != derived_expected {
                            reasons.push(format!(
                                "expected-statement-mismatch:recorded={recorded_expected}:derived={derived_expected}"
                            ));
                        }
                        if expected_row.is_none() && is_hex64(&derived_expected) {
                            let derivation = format!(
                                "specification text: the benchmark problem set's `query` field, parsed in the sealed environment with the approved X25 prelude and no upstream proof on the load path; `tools/sealed_capture.sh --task {task} --arch {arch} --statement-from-problems .bench/problems.json --library-dir .bench/xcii34/gen --derive-expected --cap 6G --timeout 900` prints sha256(canon(string_of_term goal))"
                            );
                            let row = format!(
                                "{task},.bench/problems.json#{task}.query,{derived_expected},{}",
                                csv::escape_field(&derivation)
                            );
                            staged_expected_row = Some(row);
                        }
                    }
                }
                Err(error) => reasons.push(format!("derive-expected:spawn:{error}")),
            }
        }
    }

    // Emit with the frozen engine and check determinism.
    let mut answer_path = None;
    let mut emitted_answer_sha = String::new();
    let mut route_lines: Vec<String> = Vec::new();
    let mut emitter_rel_out = String::new();
    let mut emitter_sha_out = String::new();
    let mut emitter_command_out = String::new();
    if statement_path.is_file() {
        if let Some(object) = &object_path {
            let out_a = slug_dir.join("emitted.answer");
            let out_b = slug_dir.join("emitted.answer.second");
            match emit_answer(root, task, arch, object, &statement_path, &out_a, &out_b) {
                Ok((digest, routes, emitter_rel, emitter_sha, command)) => {
                    emitted_answer_sha = digest;
                    route_lines = routes;
                    emitter_rel_out = emitter_rel;
                    emitter_sha_out = emitter_sha;
                    emitter_command_out = command;
                    answer_path = Some(out_a);
                }
                Err(error) => reasons.push(error),
            }
        }
    }
    let mut self_containment_json = Json::Null;
    let mut answer_text = String::new();
    let mut solver = "";
    if let Some(answer) = &answer_path {
        match fs::read_to_string(answer) {
            Ok(text) => {
                answer_text = text;
                solver = solver_label(&answer_text);
            }
            Err(error) => reasons.push(format!("answer-not-utf8-or-unreadable:{error}")),
        }
        if let Ok(bytes) = fs::read(answer) {
            answer_bytes = Some(bytes);
        }
        answer_sha_out = Some(emitted_answer_sha.clone());
        match answer_self_containment::check_answer_files(root, task, answer, &statement_path) {
            Ok((problems, scanned)) => {
                for problem in &problems {
                    reasons.push(format!("self-containment:{problem}"));
                }
                if scanned.get_str("status") != Some("self_contained") {
                    reasons.push(format!(
                        "self-containment:status={}",
                        scanned.get_str("status").unwrap_or("unknown")
                    ));
                }
                self_containment_json = scanned;
            }
            Err(problems) => {
                for problem in problems {
                    reasons.push(format!("self-containment:{problem}"));
                }
            }
        }
    }

    // Provenance evidence.
    let provenance_json = match provenance_evidence(root) {
        Ok(value) => value,
        Err(problems) => {
            for problem in problems {
                reasons.push(problem);
            }
            Json::Null
        }
    };

    // Fresh independent kernel capture with staged binding tables.
    let mut verified_capture_json = Json::Null;
    if reasons.is_empty() {
        if let (Some(answer), Some(object)) = (&answer_path, &object_path) {
            let real_expected =
                fs::read_to_string(root.join("research/axis-a/expected-statements.csv"))
                    .unwrap_or_default();
            let staged_expected_text = match &staged_expected_row {
                Some(row) => append_csv_row(&real_expected, row),
                None => real_expected.clone(),
            };
            let real_artifacts =
                fs::read_to_string(root.join("research/axis-a/artifact-bindings.csv"))
                    .unwrap_or_default();
            let staged_artifacts_text = match &staged_artifact_row {
                Some(row) => append_csv_row(&real_artifacts, row),
                None => real_artifacts.clone(),
            };
            let staged_expected_path = slug_dir.join("expected-statements.staged.csv");
            let staged_artifacts_path = slug_dir.join("artifact-bindings.staged.csv");
            let _ = fs::write(&staged_expected_path, &staged_expected_text);
            let _ = fs::write(&staged_artifacts_path, &staged_artifacts_text);
            let capture_workdir = slug_dir.join("capture");
            let _ = fs::remove_dir_all(&capture_workdir);
            let _ = fs::create_dir_all(&capture_workdir);
            let outer_timeout = ctx.timeout + 300;
            let adjudicator = root.join("target/debug/adjudicate");
            let args = vec![
                "--timeout".to_string(),
                outer_timeout.to_string(),
                ctx.cap.clone(),
                "--".to_string(),
                capture_tool.to_string_lossy().into_owned(),
                "--task".to_string(),
                task.to_string(),
                "--arch".to_string(),
                arch.to_string(),
                "--statement".to_string(),
                statement_path.to_string_lossy().into_owned(),
                "--library-dir".to_string(),
                ctx.library_dir.to_string_lossy().into_owned(),
                "--object".to_string(),
                object.to_string_lossy().into_owned(),
                "--answer".to_string(),
                answer.to_string_lossy().into_owned(),
                "--expected-statements".to_string(),
                staged_expected_path.to_string_lossy().into_owned(),
                "--artifact-bindings".to_string(),
                staged_artifacts_path.to_string_lossy().into_owned(),
                "--adjudicator".to_string(),
                adjudicator.to_string_lossy().into_owned(),
                "--cap".to_string(),
                ctx.cap.clone(),
                "--timeout".to_string(),
                ctx.timeout.to_string(),
                "--workdir".to_string(),
                capture_workdir.to_string_lossy().into_owned(),
            ];
            let capture_started = Instant::now();
            match run_captured(&cap_tool, &args, root) {
                Ok((rc, text)) => {
                    let capture_elapsed = capture_started.elapsed().as_secs_f64();
                    let _ = fs::write(slug_dir.join("capture.out"), &text);
                    capture_context = Some((
                        capture_workdir.clone(),
                        slug_dir.join("capture.out"),
                        text.clone(),
                        capture_elapsed,
                    ));
                    let expected_for_verdict = if derived_expected.is_empty() {
                        recorded_expected.clone()
                    } else {
                        derived_expected.clone()
                    };
                    let expectation = VerdictExpectation {
                        task,
                        theorem,
                        conclusion_sha256: &expected_for_verdict,
                        answer_sha256: &emitted_answer_sha,
                        object_sha256: &object_sha,
                    };
                    let transcript = capture_workdir.join("verdict.transcript");
                    let transcript_text = fs::read_to_string(&transcript).unwrap_or_default();
                    let transcript_sha = transcript
                        .is_file()
                        .then(|| sha256_file(&transcript).ok())
                        .flatten()
                        .unwrap_or_default();
                    if rc != 0 {
                        reasons.push(format!("capture:rc={rc}"));
                    }
                    let checked = match validate_verdict_with_transcript(
                        &text,
                        &transcript_text,
                        &expectation,
                    ) {
                        Ok(fields) => fields,
                        Err(problems) => {
                            for problem in problems {
                                reasons.push(format!("verdict:{problem}"));
                            }
                            BTreeMap::new()
                        }
                    };
                    let manifest_text = fs::read_to_string(capture_workdir.join("manifest.txt"))
                        .unwrap_or_default();
                    let manifest = parse_manifest(&manifest_text);
                    if manifest.get("task").map(String::as_str) != Some(task) {
                        reasons.push("manifest:task-mismatch".to_string());
                    }
                    if manifest.get("arch").map(String::as_str) != Some(arch) {
                        reasons.push("manifest:arch-mismatch".to_string());
                    }
                    if manifest
                        .get("expected_statement_sha256")
                        .map(String::as_str)
                        != Some(expected_for_verdict.as_str())
                    {
                        reasons.push("manifest:expected-statement-mismatch".to_string());
                    }
                    if manifest.get("expected_object_sha256").map(String::as_str)
                        != Some(object_sha.as_str())
                    {
                        reasons.push("manifest:expected-object-mismatch".to_string());
                    }
                    let answer_fed_sha = manifest
                        .get("answer_fed")
                        .and_then(|value| value.rsplit("sha256=").next())
                        .unwrap_or("")
                        .trim();
                    if answer_fed_sha != emitted_answer_sha {
                        reasons.push("manifest:answer-fed-mismatch".to_string());
                    }
                    let upstream = manifest.get("upstream_proof").cloned().unwrap_or_default();
                    if !upstream.contains("reachable=no") || !upstream.contains("read=no") {
                        reasons.push(format!("manifest:upstream-proof-exposure:{upstream}"));
                    }
                    if manifest.get("hand_choice_count").map(String::as_str) != Some("0") {
                        reasons.push("manifest:hand-choice-nonzero".to_string());
                    }
                    verified_capture_json = Json::object([
                        ("capture_rc", Json::Int(rc as i64)),
                        ("exec_ctor", Json::Str(
                            manifest.get("exec_ctor").cloned().unwrap_or_default(),
                        )),
                        ("verdict_status", Json::Str(
                            checked.get("source").map(|_| "checked").unwrap_or("checked").into(),
                        )),
                        ("theorem", Json::Str(
                            checked.get("theorem").cloned().unwrap_or_default(),
                        )),
                        ("conclusion_sha256", Json::Str(
                            checked.get("conclusion_sha256").cloned().unwrap_or_default(),
                        )),
                        ("answer_sha256", Json::Str(
                            checked.get("answer_sha256").cloned().unwrap_or_default(),
                        )),
                        ("object_sha256", Json::Str(
                            checked.get("object_sha256").cloned().unwrap_or_default(),
                        )),
                        ("hyp", Json::Str(checked.get("hyp").cloned().unwrap_or_default())),
                        ("frees", Json::Str(checked.get("frees").cloned().unwrap_or_default())),
                        ("mask", Json::Str(checked.get("mask").cloned().unwrap_or_default())),
                        ("transcript_sha256", Json::Str(transcript_sha)),
                        ("capture_workdir", Json::Str(
                            relative_to(root, &capture_workdir),
                        )),
                        ("command", Json::Str(format!(
                            "tools/cap.sh --timeout {outer_timeout} {} -- tools/sealed_capture.sh --task {task} --arch {arch} --statement <statement> --library-dir {} --object {} --answer <emitted.answer> --expected-statements <staged> --artifact-bindings <staged> --adjudicator target/debug/adjudicate --cap {} --timeout {} --workdir <workdir>",
                            ctx.cap,
                            relative_to(root, &ctx.library_dir),
                            relative_to(root, &object),
                            ctx.cap,
                            ctx.timeout
                        ))),
                    ]);
                }
                Err(error) => reasons.push(format!("capture:spawn:{error}")),
            }
        }
    }

    // The seven admission-evidence records are generated and validated in
    // `finalize_staged_evidence`; here we keep only the raw capture facts.
    let existing_admission_problems: Vec<String> = Vec::new();
    if emitted_answer_sha.is_empty() {
        reasons.push("existing-admission:emitted-answer-unavailable".to_string());
    } else if reasons.is_empty() {
        if let (
            Some(answer),
            Some(object),
            Some((capture_workdir, capture_log_path, capture_log_text, capture_elapsed_s)),
        ) = (&answer_path, &object_path, &capture_context)
        {
            let statement_file_sha = statement_sha
                .clone()
                .unwrap_or_else(|| sha256_file(&statement_path).unwrap_or_default());
            let expected_for_stage = if derived_expected.is_empty() {
                recorded_expected.clone()
            } else {
                derived_expected.clone()
            };
            staged_candidate = Some(StagedCandidate {
                task: task.to_string(),
                arch: arch.to_string(),
                base: base.to_string(),
                theorem: theorem.to_string(),
                slug: slug.clone(),
                op: op.clone(),
                family: family.clone(),
                solver: solver.to_string(),
                object_actual: object.clone(),
                object_rel: object_rel.clone(),
                object_sha: object_sha.clone(),
                statement_actual: statement_path.clone(),
                statement_file_sha,
                expected_statement_sha: expected_for_stage,
                statement_source: format!(".bench/problems.json#{task}.query"),
                answer_actual: answer.clone(),
                answer_sha: emitted_answer_sha.clone(),
                answer_bytes: answer_bytes.clone().unwrap_or_default(),
                capture_workdir: capture_workdir.clone(),
                capture_log_path: capture_log_path.clone(),
                capture_log_text: capture_log_text.clone(),
                capture_elapsed_s: *capture_elapsed_s,
                adjudicator_actual: root.join("target/debug/adjudicate"),
                emitter_command: emitter_command_out.clone(),
                emitter_rel: emitter_rel_out.clone(),
                emitter_sha: emitter_sha_out.clone(),
                staged_expected_row: staged_expected_row.clone(),
                staged_artifact_row: staged_artifact_row.clone(),
            });
        }
    }

    if reasons.is_empty() {
        let construction = format!("generated:{CONSTRUCTION_RECEIPT_REL}");
        let provenance_class = "structural";
        coverage_line = Some(format_coverage_row(
            task,
            arch,
            &op,
            &family,
            "official_accepted",
            if solver.is_empty() {
                "solver-free"
            } else {
                solver
            },
            provenance_class,
            &construction,
        ));
    }

    let admitted = reasons.is_empty();
    record_fields.push(("schema".to_string(), Json::Str(RECORD_SCHEMA.into())));
    record_fields.push(("task".to_string(), Json::Str(task.into())));
    record_fields.push(("arch".to_string(), Json::Str(arch.into())));
    record_fields.push(("theorem".to_string(), Json::Str(theorem.into())));
    record_fields.push(("admitted".to_string(), Json::Bool(admitted)));
    record_fields.push((
        "reasons".to_string(),
        Json::array(reasons.iter().cloned().map(Json::Str).collect::<Vec<_>>()),
    ));
    record_fields.push((
        "expected_statement".to_string(),
        Json::object([
            (
                "statement_source",
                Json::Str(format!(".bench/problems.json#{task}.query")),
            ),
            (
                "statement_file_sha256",
                Json::Str(statement_sha.unwrap_or_default()),
            ),
            ("recorded_sha256", Json::Str(recorded_expected.clone())),
            (
                "freshly_derived_sha256",
                Json::Str(derived_expected.clone()),
            ),
            (
                "matches",
                Json::Bool(!recorded_expected.is_empty() && recorded_expected == derived_expected),
            ),
            ("staged_new_row", Json::Bool(staged_expected_row.is_some())),
            (
                "derivation_transcript_sha256",
                Json::Str(derive_transcript_sha),
            ),
        ]),
    ));
    record_fields.push((
        "artifact".to_string(),
        Json::object([
            ("object_path", Json::Str(object_rel.clone())),
            ("object_sha256", Json::Str(object_sha.clone())),
            ("staged_new_row", Json::Bool(staged_artifact_row.is_some())),
        ]),
    ));
    record_fields.push((
        "emitter".to_string(),
        Json::object([
            ("frozen_release", Json::Bool(true)),
            (
                "deterministic_reproduction",
                Json::Bool(!emitted_answer_sha.is_empty()),
            ),
            ("answer_sha256", Json::Str(emitted_answer_sha.clone())),
            (
                "solver_label",
                Json::Str(if solver.is_empty() { "unknown" } else { solver }.into()),
            ),
            (
                "route_lines",
                Json::array(
                    route_lines
                        .iter()
                        .cloned()
                        .map(Json::Str)
                        .collect::<Vec<_>>(),
                ),
            ),
        ]),
    ));
    record_fields.push(("self_containment".to_string(), self_containment_json));
    record_fields.push(("provenance".to_string(), provenance_json));
    record_fields.push((
        "existing_admission".to_string(),
        Json::object([
            ("passed", Json::Bool(existing_admission_problems.is_empty())),
            (
                "problems",
                Json::array(
                    existing_admission_problems
                        .iter()
                        .cloned()
                        .map(Json::Str)
                        .collect::<Vec<_>>(),
                ),
            ),
        ]),
    ));
    record_fields.push(("kernel_proof".to_string(), verified_capture_json));

    CandidateOutcome {
        task: task.to_string(),
        arch: arch.to_string(),
        admitted,
        reasons,
        record: Json::object(record_fields),
        staged_expected_row,
        staged_artifact_row,
        coverage_line,
        answer_bytes,
        statement_bytes,
        answer_sha: answer_sha_out,
        staged: staged_candidate,
    }
}

fn parse_csv_map_text(text: &str) -> Result<BTreeMap<String, BTreeMap<String, String>>, String> {
    let rows = csv::parse_dicts(text)?;
    let mut map = BTreeMap::new();
    for row in rows {
        if let Some(task) = row.get("task") {
            map.insert(task.clone(), row);
        }
    }
    Ok(map)
}

fn git_head_full(root: &Path) -> Result<String, String> {
    let output = std::process::Command::new("git")
        .args(["rev-parse", "HEAD"])
        .current_dir(root)
        .output()
        .map_err(|error| format!("git-head: {error}"))?;
    if !output.status.success() {
        return Err("git-head:rev-parse-failed".into());
    }
    Ok(String::from_utf8_lossy(&output.stdout).trim().to_string())
}

fn staged_coverage_line(staged: &StagedCandidate) -> String {
    format_coverage_row(
        &staged.task,
        &staged.arch,
        &staged.op,
        &staged.family,
        "official_accepted",
        if staged.solver.is_empty() {
            "solver-free"
        } else {
            &staged.solver
        },
        "structural",
        &format!("generated:{CONSTRUCTION_RECEIPT_REL}"),
    )
}

fn build_replay_row(staged: &StagedCandidate) -> Json {
    Json::object([
        ("task", Json::Str(staged.task.clone())),
        ("arch", Json::Str(staged.arch.clone())),
        ("status", Json::Str("PASS".into())),
        ("axiom_mask_ids", Json::array([Json::Int(1), Json::Int(2), Json::Int(3)])),
        ("axiom_mask_standard", Json::Bool(true)),
        ("extra_axiom_ids", Json::array(Vec::<Json>::new())),
        ("nhyps", Json::Int(0)),
        ("nfrees", Json::Int(0)),
        ("session_registry_size", Json::Int(3)),
        ("session_axioms_count", Json::Int(3)),
        ("wall_s_task_local", Json::Null),
        ("estimate_xcii21_prove_s", Json::Null),
        ("chunk", Json::Str(format!("t11_139_{}", staged.arch))),
        (
            "defining_upstream_file",
            Json::Str(format!(
                ".bench/s2n-bignum/{}/proofs/{}.ml",
                staged.arch, staged.base
            )),
        ),
        (
            "benchmark_template",
            Json::Str(format!("ml_files/{}/{}.ml", staged.arch, staged.base)),
        ),
        ("answer_sha256", Json::Str(staged.answer_sha.clone())),
        (
            "capture_transcript_sha256",
            Json::Str(sha256::hex(staged.capture_log_text.as_bytes())),
        ),
        ("identity", Json::Str("sealed-capture-admission".into())),
        (
            "method",
            Json::Str(
                "no-prefix sealed capture over the genuine X25 prelude; the upstream target proof is reachable=no read=no (not on the load path); the fresh CheckedVerdict reports hyp=0 frees=0 mask=[1,2,3]"
                    .into(),
            ),
        ),
        ("admission_receipt", Json::Str(CONSTRUCTION_RECEIPT_REL.into())),
        (
            "construction",
            Json::Str(format!("generated:{CONSTRUCTION_RECEIPT_REL}")),
        ),
    ])
}

fn append_fields_row(text: &mut String, fields: &[String]) {
    if !text.ends_with('\n') {
        let terminator = if text.contains("\r\n") { "\r\n" } else { "\n" };
        text.push_str(terminator);
    }
    let terminator = if text.contains("\r\n") { "\r\n" } else { "\n" };
    let escaped: Vec<String> = fields.iter().map(|f| csv::escape_field(f)).collect();
    text.push_str(&escaped.join(","));
    text.push_str(terminator);
}

fn write_staged_file(workdir: &Path, rel: &str, bytes: &[u8]) {
    let path = workdir.join("staged").join(rel);
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let _ = fs::write(path, bytes);
}

fn finalize_staged_evidence(
    root: &Path,
    workdir: &Path,
    outcomes: &mut [CandidateOutcome],
    cap: &str,
    timeout_s: i64,
) -> Result<Option<PreparedUpdate>, String> {
    let staged_indices: Vec<usize> = outcomes
        .iter()
        .enumerate()
        .filter(|(_, outcome)| outcome.staged.is_some())
        .map(|(index, _)| index)
        .collect();
    if staged_indices.is_empty() {
        return Ok(None);
    }
    let base_expected = fs::read_to_string(root.join("research/axis-a/expected-statements.csv"))
        .unwrap_or_default();
    let base_artifacts = fs::read_to_string(root.join("research/axis-a/artifact-bindings.csv"))
        .map_err(|error| format!("artifact-bindings unreadable: {error}"))?;
    let base_coverage = fs::read_to_string(root.join("research/axis-a/coverage.csv"))
        .map_err(|error| format!("coverage unreadable: {error}"))?;
    let base_summary = fs::read_to_string(root.join("research/axis-a/coverage-summary.json"))
        .map_err(|error| format!("summary unreadable: {error}"))?;
    let base_emission =
        fs::read_to_string(root.join("research/axis-a/current-emission.csv")).unwrap_or_default();
    let base_dimensions = fs::read_to_string(root.join("research/axis-a/evidence-dimensions.csv"))
        .map_err(|error| format!("evidence-dimensions unreadable: {error}"))?;
    let base_keys = fs::read_to_string(root.join("research/axis-a/evidence-keys.csv"))
        .map_err(|error| format!("evidence-keys unreadable: {error}"))?;
    let base_replay =
        fs::read_to_string(root.join("research/receipts/xcii25-dependency-closed-replay.json"))
            .map_err(|error| format!("replay unreadable: {error}"))?;
    let mut new_expected = base_expected.clone();
    let mut staged_expected_rows = 0usize;
    let mut new_artifacts = base_artifacts.clone();
    let mut staged_artifact_rows = 0usize;
    for index in &staged_indices {
        let staged = outcomes[*index].staged.as_ref().unwrap();
        if let Some(row) = &staged.staged_expected_row {
            new_expected = append_csv_row(&new_expected, row);
            staged_expected_rows += 1;
        }
        if let Some(row) = &staged.staged_artifact_row {
            new_artifacts = append_csv_row(&new_artifacts, row);
            staged_artifact_rows += 1;
        }
    }
    let expected_map = parse_csv_map_text(&new_expected)?;
    let artifacts_map = parse_csv_map_text(&new_artifacts)?;
    let mut new_coverage = base_coverage.clone();
    for index in &staged_indices {
        let staged = outcomes[*index].staged.as_ref().unwrap();
        let line = staged_coverage_line(staged);
        new_coverage = replace_coverage_row(&new_coverage, &staged.task, &line)
            .map_err(|error| format!("{error}:{}", staged.task))?;
    }
    let mut replay_rows: Vec<Json> = Vec::new();
    for index in &staged_indices {
        let staged = outcomes[*index].staged.as_ref().unwrap();
        replay_rows.push(build_replay_row(staged));
    }
    let repo_head = git_head_full(root)?;
    let extensions_rows = replay_rows.clone();
    let extension = Json::object([
        ("receipt", Json::Str(CONSTRUCTION_RECEIPT_REL.into())),
        ("repo_branch", Json::Str("staging".into())),
        ("repo_head", Json::Str(repo_head)),
        (
            "question",
            Json::Str(
                "Do the frozen-emitter answers for the sanctioned admission candidates close in the genuine no-prefix stamped kernel session with hyp=0, frees=0 and axiom mask [1,2,3]?"
                    .into(),
            ),
        ),
        ("tasks", Json::Int(replay_rows.len() as i64)),
        ("closed", Json::Int(replay_rows.len() as i64)),
        ("passes", Json::Int(replay_rows.len() as i64)),
        (
            "method",
            Json::Str(
                "each fresh CheckedVerdict is produced by the sanctioned admission sealed capture over the genuine X25 prelude; the upstream target proof is not on the load path (reachable=no read=no); rows are appended to top-level rows and mirrored here"
                    .into(),
            ),
        ),
        ("rows", Json::array(extensions_rows)),
        (
            "note",
            Json::Str(
                "T11.139.14 sanctioned admission lifecycle under decisions 0042 and 0043; historical rows are byte-preserved"
                    .into(),
            ),
        ),
    ]);
    let replay_text =
        lifecycle::append_replay_rows_and_extension(&base_replay, &replay_rows, &extension)?;
    let parsed_replay = json::parse_exact(replay_text.as_bytes())?;
    let (replay_map, _events, rejections) = current_evidence::resolve(&parsed_replay);
    if !rejections.is_empty() {
        return Err(format!(
            "replay-resolver-rejected:{}",
            rejections
                .iter()
                .take(5)
                .cloned()
                .collect::<Vec<_>>()
                .join(", ")
        ));
    }
    let replay_digest = sha256::hex(replay_text.as_bytes());
    let (audit_doc, audit_text) =
        lifecycle::build_audit_document(root, &replay_text, &new_coverage)?;
    let audit_map: BTreeMap<String, Json> = audit_doc
        .get("tasks")
        .and_then(Json::as_array)
        .map(|rows| {
            rows.iter()
                .filter_map(|row| row.get_str("task").map(|t| (t.to_string(), row.clone())))
                .collect()
        })
        .unwrap_or_default();
    let ctx = eu::EvidenceContext::new(root.to_path_buf());
    let source_identity = metrics::emitter_source_identity(&ctx);
    let mut all_files: Vec<(String, Vec<u8>)> = Vec::new();
    let mut dimension_rows: Vec<Vec<String>> = Vec::new();
    let mut key_rows: Vec<Vec<String>> = Vec::new();
    let mut emission_rows: Vec<BTreeMap<String, String>> = Vec::new();
    let mut task_records: Vec<Json> = Vec::new();
    let mut admitted_tasks: Vec<String> = Vec::new();
    for (position, index) in staged_indices.iter().enumerate() {
        let staged = outcomes[*index].staged.clone().unwrap();
        let task = staged.task.clone();
        let mut stage_problems: Vec<String> = Vec::new();
        let audit_row = audit_map.get(&task).cloned().unwrap_or(Json::Null);
        if audit_row.get_str("task").is_none() {
            stage_problems
                .push("existing-admission:audit-identity-row-missing-or-answer-mismatch".into());
        } else if audit_row
            .get_str("answer_sha256")
            .map(|s| s.trim().to_ascii_lowercase())
            .as_deref()
            != Some(staged.answer_sha.as_str())
        {
            stage_problems.push("existing-admission:audit-identity-row-answer-mismatch".into());
        }
        let audit_answer = audit_row
            .get_str("answer_sha256")
            .unwrap_or(&staged.answer_sha)
            .to_string();
        let emission_result = lifecycle::build_emission_row(&lifecycle::EmissionRowInput {
            root,
            task: &task,
            emitted_sha: &staged.answer_sha,
            audit_sha: &audit_answer,
            command: &staged.emitter_command,
            emitter_rel: &staged.emitter_rel,
            emitter_sha: &staged.emitter_sha,
        });
        let emission_row = match emission_result {
            Ok(row) => {
                if row.get("matches").map(String::as_str) != Some("yes") {
                    stage_problems.push(
                        "existing-admission:current-emission-row-does-not-bind-emitted-answer:matches=no"
                            .into(),
                    );
                }
                emission_rows.push(row.clone());
                row
            }
            Err(error) => {
                stage_problems.push(format!(
                    "existing-admission:current-emission-row-missing:{error}"
                ));
                BTreeMap::new()
            }
        };
        let construction_rel = format!(
            "research/axis-a/construction-records/{}.construction.json",
            task
        );
        let mut construction_entry: Option<evidence_construction::ConstructionEntry> = None;
        let solver_label = if staged.solver.is_empty() {
            "solver-free"
        } else {
            staged.solver.as_str()
        };
        match lifecycle::build_construction_record(
            root,
            &lifecycle::ConstructionInputs {
                task: &task,
                arch: &staged.arch,
                theorem: &staged.theorem,
                object_rel: &staged.object_rel,
                object_sha: &staged.object_sha,
                statement_source: &staged.statement_source,
                statement_file_sha: &staged.statement_file_sha,
                expected_conclusion_sha: &staged.expected_statement_sha,
                answer_sha: &staged.answer_sha,
                answer_bytes: staged.answer_bytes.len() as i64,
                solver_label,
                receipt_rel: CONSTRUCTION_RECEIPT_REL,
            },
        ) {
            Ok(record) => {
                let text = lifecycle::json_pretty(&record);
                let sha = sha256::hex(text.as_bytes());
                let record_path = root.join(&construction_rel);
                let problems = lifecycle::validate_construction_record(root, &record, &record_path);
                if !problems.is_empty() {
                    for problem in problems {
                        stage_problems.push(format!(
                            "existing-admission:construction-record-invalid:{problem}"
                        ));
                    }
                } else {
                    construction_entry = Some(evidence_construction::ConstructionEntry {
                        record: record.clone(),
                        path: construction_rel.clone(),
                        sha256: sha.clone(),
                    });
                }
                all_files.push((construction_rel.clone(), text.into_bytes()));
            }
            Err(error) => stage_problems.push(format!(
                "existing-admission:construction-record-missing:{error}"
            )),
        }
        // decision 0042: locked_not_consulted text provenance
        let mut text_provenance_summary = Json::Null;
        let mut text_provenance_file: Option<(String, Vec<u8>)> = None;
        if lifecycle::has_measured_provenance(root, &task) {
            text_provenance_summary = Json::object([(
                "status",
                Json::Str("measured-token-lcs-present-in-xcii22-audit".into()),
            )]);
        } else {
            let manifest_path = staged.capture_workdir.join("manifest.txt");
            let manifest_text = fs::read_to_string(&manifest_path).unwrap_or_default();
            let manifest_rel = format!(
                "research/axis-a/observations/{}/run/manifest.txt",
                staged.slug
            );
            let provenance_value = format!("generated:{CONSTRUCTION_RECEIPT_REL}");
            let extra_evidence = vec![(
                "decision-0002".to_string(),
                lifecycle::DECISION_0002_REL.to_string(),
                String::new(),
            )];
            match lifecycle::build_locked_not_consulted(
                root,
                &task,
                &staged.arch,
                &provenance_value,
                &manifest_rel,
                &manifest_text,
                &extra_evidence,
            ) {
                Ok(record) => {
                    let problems = lifecycle::validate_locked_not_consulted(
                        root,
                        &task,
                        &staged.arch,
                        &record,
                        Some(&manifest_text),
                    );
                    for problem in problems {
                        stage_problems.push(problem);
                    }
                    let text = lifecycle::json_pretty(&record);
                    let path_rel = format!(
                        "{}/{}.json",
                        lifecycle::TEXT_PROVENANCE_DIR_REL,
                        staged.slug
                    );
                    text_provenance_summary = Json::object([
                        ("path", Json::Str(path_rel.clone())),
                        ("sha256", Json::Str(sha256::hex(text.as_bytes()))),
                        (
                            "status",
                            Json::Str(lifecycle::LOCKED_NOT_CONSULTED_STATUS.into()),
                        ),
                        (
                            "measurement",
                            Json::Str(lifecycle::NOT_MEASURED_LABEL.into()),
                        ),
                        ("overlap", Json::Null),
                        ("record", record),
                    ]);
                    text_provenance_file = Some((path_rel, text.into_bytes()));
                }
                Err(error) => {
                    if error.starts_with(lifecycle::TEXT_PROVENANCE_REFUSAL) {
                        stage_problems.push(error);
                    } else {
                        stage_problems
                            .push(format!("{}:{error}", lifecycle::TEXT_PROVENANCE_REFUSAL));
                    }
                }
            }
        }
        if let Some(file) = text_provenance_file {
            all_files.push(file);
        }
        // decision 0043: externally produced isolated official-evaluator receipt
        let mut historically_accepted = false;
        let mut historically_reason = String::new();
        let mut evaluator_summary = Json::Null;
        match lifecycle::validate_official_evaluator_receipt(root, &task, &staged.answer_sha) {
            Ok(receipt) => {
                historically_accepted = true;
                let receipt_path = lifecycle::official_eval_receipt_path(root, &staged.slug);
                evaluator_summary = Json::object([
                    ("status", Json::Str("OK".into())),
                    ("receipt_path", Json::Str(relative_to(root, &receipt_path))),
                    (
                        "receipt_sha256",
                        Json::Str(sha256_file(&receipt_path).unwrap_or_default()),
                    ),
                    (
                        "verdict",
                        Json::Str(receipt.get_str("verdict").unwrap_or("").to_string()),
                    ),
                ]);
            }
            Err(error) if error.starts_with("missing:") => {
                historically_reason = "no-OK-row-in-frozen-verdict-receipts".into();
                let rel_path = format!(
                    "{}/{}.json",
                    lifecycle::OFFICIAL_EVAL_RECEIPTS_DIR_REL,
                    staged.slug
                );
                stage_problems.push(format!(
                    "existing-admission:official-evaluator-ok-verdict-missing (decision 0043 receipt required at {rel_path}; the isolated frozen official evaluator is an external judge run by the orchestrator, not by this tool)"
                ));
                evaluator_summary = Json::object([
                    ("status", Json::Str("missing".into())),
                    ("receipt_path", Json::Str(rel_path)),
                ]);
            }
            Err(error) => {
                historically_reason = format!("official-evaluator-receipt-invalid:{error}");
                stage_problems.push(format!("official-evaluator-receipt-invalid:{error}"));
                evaluator_summary = Json::object([
                    ("status", Json::Str("invalid".into())),
                    ("reason", Json::Str(error)),
                ]);
            }
        }
        // semantics, bound observation, dimensions and keys
        let semantics_result = lifecycle::derive_semantics_model(root, &staged.arch);
        let mut semantics_summary = Json::Null;
        let mut observation_summary = Json::Null;
        let mut dimensions_values: BTreeMap<String, String> = BTreeMap::new();
        match semantics_result {
            Err(error) => stage_problems.push(format!(
                "existing-admission:semantics-model-recorded-digest-unproven:{error}"
            )),
            Ok(semantics) => {
                semantics_summary = semantics.derivation.clone();
                let obs_input = lifecycle::ObservationBuildInput {
                    root,
                    task: &task,
                    arch: &staged.arch,
                    capture_workdir: &staged.capture_workdir,
                    capture_log_path: &staged.capture_log_path,
                    capture_log_text: &staged.capture_log_text,
                    object_actual: &staged.object_actual,
                    object_rel: &staged.object_rel,
                    object_sha: &staged.object_sha,
                    statement_actual: &staged.statement_actual,
                    statement_file_sha: &staged.statement_file_sha,
                    expected_statement_sha: &staged.expected_statement_sha,
                    statement_source: &staged.statement_source,
                    answer_actual: &staged.answer_actual,
                    answer_sha: &staged.answer_sha,
                    adjudicator_actual: &staged.adjudicator_actual,
                    semantics: &semantics,
                    exposure: "unknown",
                    audit_answer_sha: &audit_answer,
                    emission_path: "standard",
                    cap,
                    timeout_s,
                    expected: &expected_map,
                };
                match lifecycle::build_observation(&obs_input) {
                    Ok(built) => {
                        for problem in &built.validation.problems {
                            stage_problems.push(format!("bound-observation:{problem}"));
                        }
                        let obs_path_rel =
                            format!("{}/observation.json", built.observation_dir_rel);
                        let obs_sha = built
                            .files
                            .iter()
                            .find(|(path, _)| path == &obs_path_rel)
                            .map(|(_, bytes)| sha256::hex(bytes))
                            .unwrap_or_default();
                        observation_summary = Json::object([
                            ("status", Json::Str("bound-observation/v1".into())),
                            ("path", Json::Str(obs_path_rel.clone())),
                            ("sha256", Json::Str(obs_sha.clone())),
                            ("K_proof", Json::Str(built.validation.proof_key.clone())),
                            (
                                "K_construction",
                                Json::Str(built.validation.construction_key.clone()),
                            ),
                            (
                                "K_observation",
                                Json::Str(built.validation.observation_key.clone()),
                            ),
                            (
                                "problems",
                                Json::array(
                                    built
                                        .validation
                                        .problems
                                        .iter()
                                        .cloned()
                                        .map(Json::Str)
                                        .collect::<Vec<_>>(),
                                ),
                            ),
                        ]);
                        for (rel_path, bytes) in &built.files {
                            all_files.push((rel_path.clone(), bytes.clone()));
                        }
                        if let Some(entry) = construction_entry.as_ref() {
                            let coverage_row: BTreeMap<String, String> = [
                                ("task".to_string(), task.clone()),
                                ("arch".to_string(), staged.arch.clone()),
                                ("op".to_string(), staged.op.clone()),
                                ("family".to_string(), staged.family.clone()),
                                ("status".to_string(), "official_accepted".to_string()),
                                ("solver".to_string(), solver_label.to_string()),
                                ("provenance".to_string(), "structural".to_string()),
                                (
                                    "construction".to_string(),
                                    format!("generated:{CONSTRUCTION_RECEIPT_REL}"),
                                ),
                            ]
                            .into_iter()
                            .collect();
                            let dim =
                                lifecycle::build_dimensions_rows(&lifecycle::DimensionsInput {
                                    root,
                                    task: &task,
                                    arch: &staged.arch,
                                    coverage_row: &coverage_row,
                                    expected: &expected_map,
                                    artifacts: &artifacts_map,
                                    replay: &replay_map,
                                    replay_digest: &replay_digest,
                                    audit_row: &audit_row,
                                    emission_row: &emission_row,
                                    construction_entry: entry,
                                    observation: &built.validation,
                                    observation_path_rel: &obs_path_rel,
                                    observation_sha256: &obs_sha,
                                    historically_accepted,
                                    historically_reason: &historically_reason,
                                    semantics: &semantics,
                                    source_identity: &source_identity,
                                });
                            dimensions_values = dim.values.clone();
                            for problem in &dim.problems {
                                stage_problems.push(problem.clone());
                            }
                            if dimensions_values
                                .get("currently_admissible")
                                .map(String::as_str)
                                != Some("yes")
                            {
                                stage_problems.push(format!(
                                    "existing-admission:evidence-dimensions-not-admissible:currently_admissible={}",
                                    dimensions_values
                                        .get("currently_admissible")
                                        .cloned()
                                        .unwrap_or_default()
                                ));
                            }
                            dimension_rows.push(dim.row);
                            key_rows.push(dim.key_row);
                        } else {
                            stage_problems
                                .push("existing-admission:evidence-dimensions-row-missing".into());
                            stage_problems
                                .push("existing-admission:evidence-keys-row-missing".into());
                        }
                    }
                    Err(error) => {
                        stage_problems.push(format!("bound-observation:{error}"));
                        stage_problems.push("existing-admission:bound-observation-missing".into());
                        stage_problems
                            .push("existing-admission:evidence-dimensions-row-missing".into());
                        stage_problems.push("existing-admission:evidence-keys-row-missing".into());
                    }
                }
            }
        }
        let mut record = outcomes[*index].record.clone();
        let replay_row_for_task = replay_rows.get(position).cloned().unwrap_or(Json::Null);
        let admission_lifecycle = Json::object([
            (
                "schema",
                Json::Str("tekmerion.admission-lifecycle/v1".into()),
            ),
            ("task", Json::Str(task.clone())),
            (
                "construction_receipt",
                Json::Str(CONSTRUCTION_RECEIPT_REL.into()),
            ),
            (
                "construction_record",
                Json::object([
                    ("path", Json::Str(construction_rel.clone())),
                    (
                        "sha256",
                        Json::Str(
                            construction_entry
                                .as_ref()
                                .map(|entry| entry.sha256.clone())
                                .unwrap_or_default(),
                        ),
                    ),
                ]),
            ),
            ("text_provenance", text_provenance_summary),
            ("official_evaluator", evaluator_summary),
            ("semantics_derivation", semantics_summary),
            ("bound_observation", observation_summary),
            (
                "evidence_dimensions",
                Json::object(
                    dimensions_values
                        .iter()
                        .map(|(k, v)| (k.clone(), Json::Str(v.clone())))
                        .collect::<Vec<_>>(),
                ),
            ),
            ("replay_row", replay_row_for_task),
            ("audit_row", audit_row),
            (
                "current_emission_row",
                Json::object(
                    emission_row
                        .iter()
                        .map(|(k, v)| (k.clone(), Json::Str(v.clone())))
                        .collect::<Vec<_>>(),
                ),
            ),
            (
                "records",
                Json::array(
                    [
                        "audit-identity",
                        "dependency-closed-replay",
                        "current-emission",
                        "construction-record",
                        "evidence-dimensions",
                        "evidence-keys",
                        "bound-observation",
                        "text-provenance-locked-not-consulted",
                        "official-evaluator-receipt",
                    ]
                    .into_iter()
                    .map(|name| Json::object([("name", Json::Str(name.to_string()))]))
                    .collect::<Vec<_>>(),
                ),
            ),
        ]);
        if let Some(map) = record.as_obj_mut() {
            map.insert("admission_lifecycle".into(), admission_lifecycle);
            map.insert(
                "reasons".into(),
                Json::array(
                    outcomes[*index]
                        .reasons
                        .iter()
                        .chain(stage_problems.iter())
                        .cloned()
                        .map(Json::Str)
                        .collect::<Vec<_>>(),
                ),
            );
            map.insert(
                "admitted".into(),
                Json::Bool(outcomes[*index].reasons.is_empty() && stage_problems.is_empty()),
            );
            map.insert(
                "existing_admission".into(),
                Json::object([
                    ("passed", Json::Bool(stage_problems.is_empty())),
                    (
                        "problems",
                        Json::array(
                            stage_problems
                                .iter()
                                .cloned()
                                .map(Json::Str)
                                .collect::<Vec<_>>(),
                        ),
                    ),
                ]),
            );
        }
        outcomes[*index].reasons.extend(stage_problems);
        outcomes[*index].admitted = outcomes[*index].reasons.is_empty();
        outcomes[*index].record = record.clone();
        task_records.push(record.clone());
        let record_text = lifecycle::json_pretty(&record);
        all_files.push((
            format!("{}/{}.json", RECORDS_DIR_REL, staged.slug),
            record_text.clone().into_bytes(),
        ));
        all_files.push((
            format!(
                "research/axis-a/observations/{}/admission.json",
                staged.slug
            ),
            record_text.into_bytes(),
        ));
        if outcomes[*index].reasons.is_empty() {
            admitted_tasks.push(task.clone());
        }
    }
    let mut dimensions_text = base_dimensions.clone();
    for row in &dimension_rows {
        append_fields_row(&mut dimensions_text, row);
    }
    let mut keys_text = base_keys.clone();
    for row in &key_rows {
        append_fields_row(&mut keys_text, row);
    }
    let mut emission_text = base_emission.clone();
    let emission_header: Vec<String> = crate::tools::csv::parse(
        base_emission.lines().next().unwrap_or("task,emission_path,emitted_sha256,audit_sha256,matches,command,compiler_revision,emitter_sha256,emitter_bytes_sha256,emitter_source_sha256"),
    )
    .ok()
    .and_then(|mut rows| rows.drain(..).next())
    .unwrap_or_default();
    for row in &emission_rows {
        let fields: Vec<String> = emission_header
            .iter()
            .map(|column| row.get(column).cloned().unwrap_or_default())
            .collect();
        append_fields_row(&mut emission_text, &fields);
    }
    let mut verdict_text = String::from("Problem,Verdict\n");
    for task in &admitted_tasks {
        verdict_text.push_str(&format!("{task},OK\n"));
    }
    let summary_text = update_summary(&base_summary, &new_coverage, admitted_tasks.len())?;
    let before_coverage_sha = sha256::hex(base_coverage.as_bytes());
    let after_coverage_sha = sha256::hex(new_coverage.as_bytes());
    let transaction = Json::object([
        ("schema", Json::Str(SCHEMA.into())),
        ("applied", Json::Bool(true)),
        ("coverage_before_sha256", Json::Str(before_coverage_sha)),
        ("coverage_after_sha256", Json::Str(after_coverage_sha)),
        ("tasks", Json::array(task_records)),
        (
            "staged_expected_rows",
            Json::Int(staged_expected_rows as i64),
        ),
        (
            "staged_artifact_rows",
            Json::Int(staged_artifact_rows as i64),
        ),
        ("verdict_receipt", Json::Str(VERDICT_RECEIPT_REL.into())),
        (
            "construction_receipt",
            Json::Str(CONSTRUCTION_RECEIPT_REL.into()),
        ),
        ("replay_sha256", Json::Str(replay_digest.clone())),
        (
            "audit_sha256",
            Json::Str(sha256::hex(audit_text.as_bytes())),
        ),
        (
            "current_emission_sha256",
            Json::Str(sha256::hex(emission_text.as_bytes())),
        ),
        (
            "evidence_dimensions_rows",
            Json::Int(dimension_rows.len() as i64),
        ),
        ("evidence_keys_rows", Json::Int(key_rows.len() as i64)),
    ]);
    let transaction_text = lifecycle::json_pretty(&transaction);
    all_files.push((TRANSACTION_REL.to_string(), transaction_text.into_bytes()));
    // Write the staged evidence mirror under the git-ignored workdir for
    // inspection; no repository file is written in check mode.
    for (rel, bytes) in [
        (
            "research/axis-a/expected-statements.csv",
            new_expected.as_bytes(),
        ),
        (
            "research/axis-a/artifact-bindings.csv",
            new_artifacts.as_bytes(),
        ),
        ("research/axis-a/coverage.csv", new_coverage.as_bytes()),
        (
            "research/axis-a/coverage-summary.json",
            summary_text.as_bytes(),
        ),
        (
            "research/receipts/xcii25-dependency-closed-replay.json",
            replay_text.as_bytes(),
        ),
        (
            "research/receipts/xcii329-accepted-identity-audit.json",
            audit_text.as_bytes(),
        ),
        (
            "research/axis-a/current-emission.csv",
            emission_text.as_bytes(),
        ),
        (
            "research/axis-a/evidence-dimensions.csv",
            dimensions_text.as_bytes(),
        ),
        ("research/axis-a/evidence-keys.csv", keys_text.as_bytes()),
        (VERDICT_RECEIPT_REL, verdict_text.as_bytes()),
    ] {
        write_staged_file(workdir, rel, bytes);
    }
    for (rel, bytes) in &all_files {
        write_staged_file(workdir, rel, bytes);
    }
    Ok(Some(PreparedUpdate {
        expected_text: new_expected,
        artifacts_text: new_artifacts,
        coverage_text: new_coverage,
        summary_text,
        replay_text,
        audit_text,
        emission_text,
        dimensions_text,
        keys_text,
        verdict_text,
        transaction,
        files: all_files,
        staged_expected_rows,
        staged_artifact_rows,
        admitted_tasks,
    }))
}

/// One atomic file write: `before == None` means the file did not exist.
pub struct WriteOp {
    pub path: PathBuf,
    pub before: Option<Vec<u8>>,
    pub after: Vec<u8>,
}

fn atomic_write_bytes(path: &Path, bytes: &[u8]) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("mkdir {}: {e}", parent.display()))?;
    }
    let tmp = PathBuf::from(format!("{}.admit.tmp", path.display()));
    fs::write(&tmp, bytes).map_err(|e| format!("write {}: {e}", tmp.display()))?;
    fs::rename(&tmp, path).map_err(|e| {
        let _ = fs::remove_file(&tmp);
        format!("rename {}: {e}", path.display())
    })
}

/// Apply all writes as one transaction; on any error restore every previously
/// written path to its pre-transaction contents (or remove it if it was new).
pub fn apply_write_ops(ops: &mut Vec<WriteOp>, fail_inject: Option<usize>) -> Result<(), String> {
    for op in ops.iter_mut() {
        op.before = fs::read(&op.path).ok();
    }
    let mut written: Vec<usize> = Vec::new();
    let mut failure: Option<String> = None;
    for (index, op) in ops.iter().enumerate() {
        if fail_inject == Some(index) {
            failure = Some(format!("injected-write-failure:{}", op.path.display()));
            break;
        }
        if let Err(error) = atomic_write_bytes(&op.path, &op.after) {
            failure = Some(error);
            break;
        }
        written.push(index);
    }
    if let Some(error) = failure {
        for index in written.into_iter().rev() {
            let op = &ops[index];
            match &op.before {
                Some(bytes) => {
                    let _ = atomic_write_bytes(&op.path, bytes);
                }
                None => {
                    let _ = fs::remove_file(&op.path);
                }
            }
        }
        return Err(error);
    }
    Ok(())
}

fn build_update_ops(
    root: &Path,
    outcomes: &[CandidateOutcome],
    coverage_text: &str,
    summary_text: &str,
    expected_text: &str,
    artifacts_text: &str,
) -> Result<(Vec<WriteOp>, Json), String> {
    let mut ops: Vec<WriteOp> = Vec::new();
    // Expected / artifact bindings (append-only).
    let mut new_expected = expected_text.to_string();
    let mut staged_expected = 0usize;
    for outcome in outcomes {
        if let Some(row) = &outcome.staged_expected_row {
            new_expected = append_csv_row(&new_expected, row);
            staged_expected += 1;
        }
    }
    if staged_expected > 0 {
        ops.push(WriteOp {
            path: root.join("research/axis-a/expected-statements.csv"),
            before: None,
            after: new_expected.into_bytes(),
        });
    }
    let mut new_artifacts = artifacts_text.to_string();
    let mut staged_artifacts = 0usize;
    for outcome in outcomes {
        if let Some(row) = &outcome.staged_artifact_row {
            new_artifacts = append_csv_row(&new_artifacts, row);
            staged_artifacts += 1;
        }
    }
    if staged_artifacts > 0 {
        ops.push(WriteOp {
            path: root.join("research/axis-a/artifact-bindings.csv"),
            before: None,
            after: new_artifacts.into_bytes(),
        });
    }
    // Coverage ledger.
    let mut new_coverage = coverage_text.to_string();
    for outcome in outcomes {
        let line = outcome
            .coverage_line
            .as_ref()
            .ok_or_else(|| format!("missing-coverage-line:{}", outcome.task))?;
        new_coverage = replace_coverage_row(&new_coverage, &outcome.task, line)
            .map_err(|e| format!("{e}:{}", outcome.task))?;
    }
    ops.push(WriteOp {
        path: root.join("research/axis-a/coverage.csv"),
        before: None,
        after: new_coverage.as_bytes().to_vec(),
    });
    // Coverage summary: recompute counts from the new ledger.
    let summary_after = update_summary(summary_text, &new_coverage, outcomes.len())?;
    ops.push(WriteOp {
        path: root.join("research/axis-a/coverage-summary.json"),
        before: None,
        after: summary_after.as_bytes().to_vec(),
    });
    // Verdict receipt VCS.
    let mut verdict_text = String::from("Problem,Verdict\n");
    for outcome in outcomes {
        verdict_text.push_str(&format!("{},OK\n", outcome.task));
    }
    ops.push(WriteOp {
        path: root.join(VERDICT_RECEIPT_REL),
        before: None,
        after: verdict_text.into_bytes(),
    });
    // Per-task records and observation bytes.
    for outcome in outcomes {
        let (arch, base, theorem) = task_parts(&outcome.task)?;
        let slug = format!("{}__{}__{}", arch, base, theorem);
        let record_text = format!(
            "{}\n",
            gov_util::encode_pretty_sorted(&outcome.record, 1, true)
        );
        ops.push(WriteOp {
            path: root.join(RECORDS_DIR_REL).join(format!("{slug}.json")),
            before: None,
            after: record_text.clone().into_bytes(),
        });
        let obs_dir = root.join("research/axis-a/observations").join(&slug);
        if let Some(bytes) = &outcome.answer_bytes {
            ops.push(WriteOp {
                path: obs_dir.join("answer.fed"),
                before: None,
                after: bytes.clone(),
            });
        }
        if let Some(bytes) = &outcome.statement_bytes {
            ops.push(WriteOp {
                path: obs_dir.join("statement.txt"),
                before: None,
                after: bytes.clone(),
            });
        }
        ops.push(WriteOp {
            path: obs_dir.join("admission.json"),
            before: None,
            after: record_text.into_bytes(),
        });
    }
    // Transaction record (written last; includes before/after digests).
    let before_coverage_sha = sha256::hex(coverage_text.as_bytes());
    let after_coverage_sha = sha256::hex(new_coverage.as_bytes());
    let transaction = Json::object([
        ("schema", Json::Str(SCHEMA.into())),
        ("applied", Json::Bool(true)),
        ("coverage_before_sha256", Json::Str(before_coverage_sha)),
        ("coverage_after_sha256", Json::Str(after_coverage_sha)),
        (
            "tasks",
            Json::array(
                outcomes
                    .iter()
                    .map(|o| o.record.clone())
                    .collect::<Vec<_>>(),
            ),
        ),
        ("staged_expected_rows", Json::Int(staged_expected as i64)),
        ("staged_artifact_rows", Json::Int(staged_artifacts as i64)),
        ("verdict_receipt", Json::Str(VERDICT_RECEIPT_REL.into())),
        (
            "construction_receipt",
            Json::Str(CONSTRUCTION_RECEIPT_REL.into()),
        ),
    ]);
    let transaction_text = format!(
        "{}\n",
        gov_util::encode_pretty_sorted(&transaction, 1, true)
    );
    ops.push(WriteOp {
        path: root.join(TRANSACTION_REL),
        before: None,
        after: transaction_text.into_bytes(),
    });
    Ok((ops, transaction))
}

fn update_summary(summary_text: &str, coverage_text: &str, added: usize) -> Result<String, String> {
    let mut summary = json::parse(summary_text.as_bytes())?;
    let rows = csv::parse_dicts(coverage_text)?;
    let mut accepted = 0i64;
    let mut arm_accepted = 0i64;
    let mut x86_accepted = 0i64;
    let mut arm_unsupported = 0i64;
    let mut x86_unsupported = 0i64;
    let mut failure = 0i64;
    let mut superseded = 0i64;
    let mut unsupported = 0i64;
    let mut provenance: BTreeMap<String, i64> = BTreeMap::new();
    let mut construction: BTreeMap<String, i64> = BTreeMap::new();
    for row in &rows {
        let status = row.get("status").map(String::as_str).unwrap_or("");
        let arch = row.get("arch").map(String::as_str).unwrap_or("");
        match status {
            "official_accepted" => {
                accepted += 1;
                if arch == "arm" {
                    arm_accepted += 1;
                } else if arch == "x86" {
                    x86_accepted += 1;
                }
                let prov = row.get("provenance").cloned().unwrap_or_default();
                if !prov.is_empty() {
                    *provenance.entry(prov).or_insert(0) += 1;
                }
                let cons = row.get("construction").cloned().unwrap_or_default();
                if cons.starts_with("generated:") {
                    *construction.entry("generated".to_string()).or_insert(0) += 1;
                } else if cons.starts_with("transplanted:") {
                    *construction.entry("transplanted".to_string()).or_insert(0) += 1;
                }
            }
            "official_failure" => failure += 1,
            "superseded" => superseded += 1,
            "unsupported" => {
                unsupported += 1;
                if arch == "arm" {
                    arm_unsupported += 1;
                } else if arch == "x86" {
                    x86_unsupported += 1;
                }
            }
            _ => {}
        }
    }
    if let Some(obj) = summary.as_obj_mut() {
        obj.insert("official_accepted".into(), Json::Int(accepted));
        obj.insert("official_failure".into(), Json::Int(failure));
        obj.insert("superseded".into(), Json::Int(superseded));
        obj.insert("unsupported".into(), Json::Int(unsupported));
        if let Some(by_arch) = obj.get_mut("by_arch").and_then(Json::as_obj_mut) {
            if let Some(arm) = by_arch.get_mut("arm").and_then(Json::as_obj_mut) {
                arm.insert("accepted".into(), Json::Int(arm_accepted));
                arm.insert("official_failure".into(), Json::Int(0));
                arm.insert("superseded".into(), Json::Int(0));
                arm.insert("unsupported".into(), Json::Int(arm_unsupported));
            }
            if let Some(x86) = by_arch.get_mut("x86").and_then(Json::as_obj_mut) {
                x86.insert("accepted".into(), Json::Int(x86_accepted));
                x86.insert("official_failure".into(), Json::Int(0));
                x86.insert("superseded".into(), Json::Int(0));
                x86.insert("unsupported".into(), Json::Int(x86_unsupported));
            }
        }
        if let Some(prov) = obj.get_mut("provenance").and_then(Json::as_obj_mut) {
            for key in ["structural", "ported", "mixed"] {
                prov.insert(key.into(), Json::Int(*provenance.get(key).unwrap_or(&0)));
            }
        }
        if let Some(cons) = obj.get_mut("construction").and_then(Json::as_obj_mut) {
            for key in ["generated", "transplanted"] {
                cons.insert(key.into(), Json::Int(*construction.get(key).unwrap_or(&0)));
            }
        }
        let mut source = obj
            .get("source")
            .and_then(Json::as_str)
            .unwrap_or("")
            .to_string();
        let marker = "t11_138_admission_verdicts.csv";
        if !source.contains(marker) {
            source.push_str(&format!(
                " + {marker} ({added}; sanctioned transactional admission under decisions 0042/0043)"
            ));
            obj.insert("source".into(), Json::Str(source));
        }
    }
    Ok(format!(
        "{}\n",
        gov_util::encode_pretty_sorted(&summary, 2, true)
    ))
}

fn build_prepared_write_ops(root: &Path, prepared: &PreparedUpdate) -> Vec<WriteOp> {
    let mut ops: Vec<WriteOp> = Vec::new();
    let mut push = |rel: &str, bytes: Vec<u8>| {
        let path = root.join(rel);
        if let Ok(existing) = fs::read(&path) {
            if existing == bytes {
                return;
            }
        }
        ops.push(WriteOp {
            path,
            before: None,
            after: bytes,
        });
    };
    push(
        "research/axis-a/expected-statements.csv",
        prepared.expected_text.clone().into_bytes(),
    );
    push(
        "research/axis-a/artifact-bindings.csv",
        prepared.artifacts_text.clone().into_bytes(),
    );
    push(
        "research/axis-a/coverage.csv",
        prepared.coverage_text.clone().into_bytes(),
    );
    push(
        "research/axis-a/coverage-summary.json",
        prepared.summary_text.clone().into_bytes(),
    );
    push(
        "research/receipts/xcii25-dependency-closed-replay.json",
        prepared.replay_text.clone().into_bytes(),
    );
    push(
        "research/receipts/xcii329-accepted-identity-audit.json",
        prepared.audit_text.clone().into_bytes(),
    );
    push(
        "research/axis-a/current-emission.csv",
        prepared.emission_text.clone().into_bytes(),
    );
    push(
        "research/axis-a/evidence-dimensions.csv",
        prepared.dimensions_text.clone().into_bytes(),
    );
    push(
        "research/axis-a/evidence-keys.csv",
        prepared.keys_text.clone().into_bytes(),
    );
    push(
        VERDICT_RECEIPT_REL,
        prepared.verdict_text.clone().into_bytes(),
    );
    for (rel, bytes) in &prepared.files {
        push(rel, bytes.clone());
    }
    ops
}

fn run_static_report(
    root: &Path,
    tasks: &[String],
    answer_sha_override: Option<&str>,
    out_json: Option<&Path>,
) -> i32 {
    let allowlist_result = load_post_spend_allowlist(root);
    let mut results: Vec<Json> = Vec::new();
    let mut refused = 0usize;
    for task in tasks {
        let mut problems: Vec<String> = Vec::new();
        let (arch, base, theorem) = match task_parts(task) {
            Ok(parts) => parts,
            Err(error) => {
                problems.push(error);
                ("", "", "")
            }
        };
        if let Err(error) = policy_guard(root, task) {
            problems.push(error);
        }
        let answer_sha = if let Some(value) = answer_sha_override {
            value.to_string()
        } else {
            match &allowlist_result {
                Ok(Some(allowlist)) => allowlist
                    .entry_for(task)
                    .map(|entry| entry.success_evidence.answer_sha256.clone())
                    .unwrap_or_default(),
                _ => String::new(),
            }
        };
        if answer_sha.is_empty() {
            problems.push("static:answer-sha256-unavailable-for-existing-requirements".to_string());
        }
        if !arch.is_empty() {
            problems.extend(existing_admission_requirements(
                root,
                task,
                arch,
                base,
                theorem,
                &answer_sha,
            ));
            match csv_map(root, "research/axis-a/coverage.csv") {
                Ok(rows) => match rows.get(task) {
                    Some(row) => {
                        let status = row.get("status").map(String::as_str).unwrap_or("");
                        if status != "unsupported" {
                            problems.push(format!("coverage-status-not-candidate:{status}"));
                        }
                        if row.get("arch").map(String::as_str) != Some(arch) {
                            problems.push(format!(
                                "coverage-arch-mismatch:{}",
                                row.get("arch").cloned().unwrap_or_default()
                            ));
                        }
                    }
                    None => problems.push(format!("coverage-row-missing:{task}")),
                },
                Err(error) => problems.push(format!("coverage-unreadable:{error}")),
            }
            match csv_map(root, "research/axis-a/expected-statements.csv") {
                Ok(rows) => match rows.get(task) {
                    Some(row) => {
                        let digest = row
                            .get("expected_statement_sha256")
                            .map(String::as_str)
                            .unwrap_or("");
                        if !is_hex64(digest) {
                            problems.push("expected-statements:digest-invalid".to_string());
                        }
                        let source = row
                            .get("statement_source")
                            .map(String::as_str)
                            .unwrap_or("");
                        if !source.starts_with(".bench/problems.json#") {
                            problems.push(format!(
                                "expected-statements:statement-source:{source}"
                            ));
                        }
                    }
                    None => problems.push(
                        "expected-statements-row-missing (fresh sealed derivation required; not run in static mode)"
                            .to_string(),
                    ),
                },
                Err(error) => {
                    problems.push(format!("expected-statements-unreadable:{error}"))
                }
            }
            match csv_map(root, "research/axis-a/artifact-bindings.csv") {
                Ok(rows) => match rows.get(task) {
                    Some(row) => {
                        let path = row.get("object_path").cloned().unwrap_or_default();
                        let digest = row
                            .get("object_sha256")
                            .cloned()
                            .unwrap_or_default()
                            .trim()
                            .to_ascii_lowercase();
                        if !is_hex64(&digest) {
                            problems.push("artifact-binding:digest-invalid".to_string());
                        }
                        if path.contains("/proofs/")
                            || path.contains("/ml_files/")
                            || path.contains("/toplevel-thms/")
                            || !path.starts_with(".bench/s2n-bignum/")
                        {
                            problems.push(format!("artifact-binding:unsafe-path:{path}"));
                        }
                    }
                    None => problems.push(
                        "artifact-binding-row-missing (fresh object binding required; not staged in static mode)"
                            .to_string(),
                    ),
                },
                Err(error) => {
                    problems.push(format!("artifact-bindings-unreadable:{error}"))
                }
            }
        }
        if !problems.is_empty() {
            refused += 1;
        }
        results.push(Json::object([
            ("task", Json::Str(task.clone())),
            ("arch", Json::Str(arch.to_string())),
            ("theorem", Json::Str(theorem.to_string())),
            ("answer_sha256", Json::Str(answer_sha)),
            ("static_only", Json::Bool(true)),
            (
                "ready_for_sanctioned_check",
                Json::Bool(problems.is_empty()),
            ),
            (
                "problems",
                Json::array(problems.iter().cloned().map(Json::Str).collect::<Vec<_>>()),
            ),
        ]));
        eprintln!("admit_candidates: static-check {task}");
        for problem in &problems {
            eprintln!("  blocked {problem}");
        }
    }
    let summary = Json::object([
        ("schema", Json::Str(STATIC_REPORT_SCHEMA.into())),
        ("static_only", Json::Bool(true)),
        ("applied", Json::Bool(false)),
        ("writes_repository", Json::Bool(false)),
        ("fresh_kernel_capture_performed", Json::Bool(false)),
        ("official_evaluator_run", Json::Bool(false)),
        ("refused", Json::Int(refused as i64)),
        ("total", Json::Int(results.len() as i64)),
        ("results", Json::array(results)),
    ]);
    if let Some(path) = out_json {
        let text = format!("{}\n", gov_util::encode_pretty_sorted(&summary, 1, true));
        if let Err(error) = fs::write(path, text) {
            eprintln!(
                "admit_candidates: warning: cannot write {}: {error}",
                path.display()
            );
        }
    }
    if refused > 0 {
        eprintln!(
            "admit_candidates: static-only prerequisite report: blocked {} of {} candidates (no kernel capture, no write)",
            refused,
            tasks.len()
        );
        1
    } else {
        eprintln!(
            "admit_candidates: static-only prerequisite report: {} candidate(s) pass static prerequisites; full sanctioned check still requires fresh derivation, emission, self-containment, provenance, kernel capture and official evaluator",
            tasks.len()
        );
        0
    }
}

pub fn run_cli(argv: &[String]) -> i32 {
    let mut root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let mut workdir: Option<PathBuf> = None;
    let mut cap = "16G".to_string();
    let mut timeout: i64 = 900;
    let mut apply = false;
    let mut static_only = false;
    let mut answer_sha_override: Option<String> = None;
    let mut tasks: Vec<String> = Vec::new();
    let mut out_json: Option<PathBuf> = None;
    let mut index = 0usize;
    while index < argv.len() {
        let arg = argv[index].as_str();
        let mut take = |name: &str| -> Result<String, i32> {
            if index + 1 >= argv.len() {
                eprintln!("admit_candidates: error: argument {name}: expected one value");
                Err(2)
            } else {
                index += 1;
                Ok(argv[index].clone())
            }
        };
        match arg {
            "--root" => match take("--root") {
                Ok(value) => root = PathBuf::from(value),
                Err(code) => return code,
            },
            "--workdir" => match take("--workdir") {
                Ok(value) => workdir = Some(PathBuf::from(value)),
                Err(code) => return code,
            },
            "--cap" => match take("--cap") {
                Ok(value) => cap = value,
                Err(code) => return code,
            },
            "--timeout" => match take("--timeout") {
                Ok(value) => match value.parse::<i64>() {
                    Ok(parsed) => timeout = parsed,
                    Err(_) => {
                        eprintln!("admit_candidates: error: invalid --timeout {value}");
                        return 2;
                    }
                },
                Err(code) => return code,
            },
            "--out" => match take("--out") {
                Ok(value) => out_json = Some(PathBuf::from(value)),
                Err(code) => return code,
            },
            "--apply" => apply = true,
            "--static-only" => static_only = true,
            "--answer-sha256" => match take("--answer-sha256") {
                Ok(value) => answer_sha_override = Some(value),
                Err(code) => return code,
            },
            "--task" => match take("--task") {
                Ok(value) => tasks.push(value),
                Err(code) => return code,
            },
            "--tasks" => {
                while index + 1 < argv.len() && !argv[index + 1].starts_with("--") {
                    index += 1;
                    tasks.push(argv[index].clone());
                }
            }
            "-h" | "--help" => {
                println!("usage: admit_candidates [--root DIR] [--task TASK | --tasks TASK...] [--workdir DIR] [--cap 16G] [--timeout SECS] [--apply] [--static-only] [--answer-sha256 HEX] [--out FILE]");
                println!("  --static-only: bounded read-only prerequisite report (policy guard + static evidence rows; no derivation, emission, self-containment, proof-consultation, kernel capture, official evaluator, or repository write)");
                return 0;
            }
            other => {
                eprintln!("admit_candidates: error: unrecognized argument {other}");
                return 2;
            }
        }
        index += 1;
    }
    if tasks.is_empty() {
        eprintln!("admit_candidates: error: at least one --task is required");
        return 2;
    }
    let mut seen = BTreeSet::new();
    tasks.retain(|task| seen.insert(task.clone()));
    if root.join("research/axis-a/coverage.csv").is_file() && (!root.is_absolute()) {
        root = std::env::current_dir()
            .map(|cwd| cwd.join(&root))
            .unwrap_or(root);
    }
    if static_only {
        if apply {
            eprintln!("admit_candidates: error: --static-only cannot be combined with --apply");
            return 2;
        }
        if answer_sha_override.is_some() && tasks.len() != 1 {
            eprintln!("admit_candidates: error: --answer-sha256 applies to exactly one --task");
            return 2;
        }
        return run_static_report(
            &root,
            &tasks,
            answer_sha_override.as_deref(),
            out_json.as_deref(),
        );
    }
    let workdir = workdir.unwrap_or_else(|| root.join(".bench/t11_138_admission/run"));
    if let Err(error) = fs::create_dir_all(&workdir) {
        eprintln!(
            "admit_candidates: error: workdir {}: {error}",
            workdir.display()
        );
        return 2;
    }
    let cap_bytes = match cap_gb(&cap) {
        Ok(value) => value,
        Err(error) => {
            eprintln!("admit_candidates: {error}");
            return 2;
        }
    };
    let required_gb = cap_bytes.saturating_mul(3).max(18);
    let free_text = free_g_text();
    match available_gb(&free_text) {
        Some(available) if available >= required_gb => {}
        Some(available) => {
            eprintln!(
                "admit_candidates: REFUSED: available_gb={available} required_gb={required_gb} cap={cap}"
            );
            return 3;
        }
        None => {
            eprintln!("admit_candidates: REFUSED: cannot determine free memory");
            return 3;
        }
    }
    let ctx = CandidateContext {
        workdir: workdir.clone(),
        cap: cap.clone(),
        timeout,
        library_dir: root.join(".bench/xcii34/gen"),
    };
    let mut outcomes: Vec<CandidateOutcome> = Vec::new();
    for task in &tasks {
        eprintln!("admit_candidates: checking {task}");
        outcomes.push(check_candidate(&root, task, &ctx));
    }
    let prepared = match finalize_staged_evidence(&root, &workdir, &mut outcomes, &cap, timeout) {
        Ok(value) => value,
        Err(error) => {
            for outcome in outcomes.iter_mut() {
                if outcome.staged.is_some() {
                    outcome.reasons.push(format!("admission-lifecycle:{error}"));
                }
            }
            None
        }
    };
    for outcome in outcomes.iter_mut() {
        outcome.admitted = outcome.reasons.is_empty() && outcome.staged.is_some();
        if let Some(map) = outcome.record.as_obj_mut() {
            map.insert("admitted".into(), Json::Bool(outcome.admitted));
            map.insert(
                "reasons".into(),
                Json::array(
                    outcome
                        .reasons
                        .iter()
                        .cloned()
                        .map(Json::Str)
                        .collect::<Vec<_>>(),
                ),
            );
        }
    }
    let failed: Vec<&CandidateOutcome> = outcomes.iter().filter(|o| !o.admitted).collect();
    let mut summary = Json::object([
        ("schema", Json::Str(SCHEMA.into())),
        ("applied", Json::Bool(apply && failed.is_empty())),
        ("cap", Json::Str(cap.clone())),
        ("timeout_s", Json::Int(timeout)),
        ("free_text", Json::Str(free_text)),
        (
            "results",
            Json::array(
                outcomes
                    .iter()
                    .map(|o| o.record.clone())
                    .collect::<Vec<_>>(),
            ),
        ),
    ]);
    let mut exit = 0i32;
    if !failed.is_empty() {
        eprintln!(
            "admit_candidates: REFUSED {} of {} candidates",
            failed.len(),
            outcomes.len()
        );
        for outcome in &failed {
            eprintln!("  refuse {}: {}", outcome.task, outcome.reasons.join("; "));
        }
        if let Some(obj) = summary.as_obj_mut() {
            obj.insert("admitted".into(), Json::Int(0));
            obj.insert("refused".into(), Json::Int(failed.len() as i64));
        }
        exit = 1;
    } else if !apply {
        eprintln!(
            "admit_candidates: all {} candidates pass; check-only mode (use --apply to transact)",
            outcomes.len()
        );
        if let Some(obj) = summary.as_obj_mut() {
            obj.insert("admitted".into(), Json::Int(0));
            obj.insert("would_admit".into(), Json::Int(outcomes.len() as i64));
        }
    } else {
        let coverage_path = root.join("research/axis-a/coverage.csv");
        let Some(prepared) = prepared.as_ref() else {
            eprintln!("admit_candidates: REFUSED: transaction build: no staged evidence");
            exit = 1;
            if let Some(path) = out_json {
                let text = format!("{}\n", gov_util::encode_pretty_sorted(&summary, 1, true));
                let _ = fs::write(&path, text);
            }
            return 1;
        };
        let before = sha256::hex(prepared.coverage_text.as_bytes());
        let mut ops = build_prepared_write_ops(&root, prepared);
        match apply_write_ops(&mut ops, None) {
            Ok(()) => {
                let after = ops
                    .iter()
                    .find(|op| op.path == coverage_path)
                    .map(|op| sha256::hex(&op.after))
                    .unwrap_or_default();
                println!("=== admitted {}", outcomes.len());
                for outcome in &outcomes {
                    println!("  admit {}", outcome.task);
                }
                println!(
                    "coverage_before_sha256 {}",
                    prepared
                        .transaction
                        .get_str("coverage_before_sha256")
                        .unwrap_or(&before)
                );
                println!(
                    "coverage_after_sha256 {}",
                    prepared
                        .transaction
                        .get_str("coverage_after_sha256")
                        .unwrap_or(&after)
                );
                println!("transaction {TRANSACTION_REL}");
                let _ = before;
                if let Some(obj) = summary.as_obj_mut() {
                    obj.insert("admitted".into(), Json::Int(outcomes.len() as i64));
                    obj.insert("refused".into(), Json::Int(0));
                }
                summary = prepared.transaction.clone();
            }
            Err(error) => {
                eprintln!("admit_candidates: REFUSED: transaction rolled back: {error}");
                exit = 1;
            }
        }
    }
    if let Some(path) = out_json {
        let text = format!("{}\n", gov_util::encode_pretty_sorted(&summary, 1, true));
        if let Err(error) = fs::write(&path, text) {
            eprintln!(
                "admit_candidates: warning: cannot write {}: {error}",
                path.display()
            );
        }
    }
    exit
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(label: &str) -> PathBuf {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let dir = std::env::temp_dir().join(format!(
            "tekmerion-admit-{label}-{}-{nanos}",
            std::process::id()
        ));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn good_verdict_text() -> String {
        let a = "1".repeat(64);
        let b = "2".repeat(64);
        let c = "3".repeat(64);
        format!(
            "===VERDICT=== status=checked theorem=THM conclusion_sha256={a} hyp=0 frees=0 axiom_mask=1,2,3 object_sha256={c}\nCheckedVerdict theorem=THM conclusion_sha256={a} answer_sha256={b} object_sha256={c} hyp=0 frees=0 mask=[1, 2, 3] source=arm.x.THM\n===RESIDUAL===\n===CLOSED===\n===END===\nsealed: CHECKED: kernel rc=0, adjudicator rc=0\n"
        )
    }

    #[test]
    fn verdict_validation_enforces_foundational_identity() {
        let text = good_verdict_text();
        let a = "1".repeat(64);
        let b = "2".repeat(64);
        let c = "3".repeat(64);
        let expected = VerdictExpectation {
            task: "arm.x.THM",
            theorem: "THM",
            conclusion_sha256: &a,
            answer_sha256: &b,
            object_sha256: &c,
        };
        let fields = validate_verdict(&text, &expected).expect("good verdict validates");
        assert_eq!(fields.get("mask").map(String::as_str), Some("1,2,3"));
        assert_eq!(fields.get("hyp").map(String::as_str), Some("0"));

        let wrong_hyp = text.replace(
            "hyp=0 frees=0 mask=[1, 2, 3]",
            "hyp=1 frees=0 mask=[1, 2, 3]",
        );
        assert!(validate_verdict(&wrong_hyp, &expected).is_err());
        let wrong_mask = text.replace("mask=[1, 2, 3]", "mask=[1, 2]");
        assert!(validate_verdict(&wrong_mask, &expected).is_err());
        let wrong_conclusion = text.replace(&a, &"4".repeat(64));
        assert!(validate_verdict(&wrong_conclusion, &expected).is_err());
        let no_closed = text.replace("===CLOSED===", "===OPEN===");
        assert!(validate_verdict(&no_closed, &expected).is_err());
    }

    #[test]
    fn verdict_validation_uses_only_the_admitted_final_transcript() {
        let text = good_verdict_text();
        let a = "1".repeat(64);
        let b = "2".repeat(64);
        let c = "3".repeat(64);
        let expected = VerdictExpectation {
            task: "arm.x.THM",
            theorem: "THM",
            conclusion_sha256: &a,
            answer_sha256: &b,
            object_sha256: &c,
        };
        // Combined output contains a failed automatic first attempt; the final
        // admitted transcript is clean.
        let combined = format!(
            "===TACTIC EXCEPTION===\nFailure(\"bytes_loaded mismatch\")\n{}",
            text
        );
        let transcript = text
            .lines()
            .filter(|line| {
                !line.starts_with("CheckedVerdict ") && !line.starts_with("sealed: CHECKED")
            })
            .collect::<Vec<_>>()
            .join("\n");
        assert!(validate_verdict_with_transcript(&combined, &transcript, &expected).is_ok());
        assert!(validate_verdict_with_transcript(&combined, &combined, &expected).is_err());
    }

    #[test]
    fn coverage_row_replacement_is_exact_and_quoted() {
        let line = format_coverage_row(
            "arm.x.THM",
            "arm",
            "op",
            "fam",
            "official_accepted",
            "solver-free",
            "structural",
            "generated:research/receipts/r.md",
        );
        assert!(line.starts_with("\"arm.x.THM\",\"arm\","));
        let text = "header\n\"arm.x.THM\",\"arm\",\"op\",\"fam\",\"unsupported\",\"\",\"\",\"\"\n\"other.T\",\"arm\",\"o\",\"f\",\"unsupported\",\"\",\"\",\"\"\n";
        let updated = replace_coverage_row(text, "arm.x.THM", &line).unwrap();
        assert!(updated.contains(&line));
        assert!(updated.contains("\"other.T\",\"arm\",\"o\",\"f\",\"unsupported\""));
        assert_eq!(updated.matches("arm.x.THM").count(), 1);
        assert!(replace_coverage_row(text, "missing.T", &line).is_err());
    }

    #[test]
    fn append_csv_row_uses_existing_terminator() {
        let crlf = "a,b\r\nc,d\r\n";
        assert_eq!(append_csv_row(crlf, "e,f"), "a,b\r\nc,d\r\ne,f\r\n");
        let lf = "a,b\nc,d\n";
        assert_eq!(append_csv_row(lf, "e,f"), "a,b\nc,d\ne,f\n");
        let no_newline = "a,b\nc,d";
        assert_eq!(append_csv_row(no_newline, "e,f"), "a,b\nc,d\ne,f\n");
    }

    #[test]
    fn policy_guard_refuses_reserved_and_preregistered_targets() {
        let dir = temp_dir("policy");
        fs::create_dir_all(dir.join("research/axis-a")).unwrap();
        fs::write(
            dir.join("research/axis-a/sealed-reserve.json"),
            "{\"tasks\":[\"arm.reserved.THM\"]}",
        )
        .unwrap();
        fs::create_dir_all(dir.join("research/sealed/x86_bignum_sealed")).unwrap();
        fs::write(
            dir.join("research/sealed/x86_bignum_sealed/preregistration.json"),
            "{\"target\":\"x86.sealed.THM\"}",
        )
        .unwrap();
        assert!(policy_guard(&dir, "arm.reserved.THM").is_err());
        assert!(policy_guard(&dir, "x86.sealed.THM").is_err());
        assert!(policy_guard(&dir, "arm.public.THM").is_ok());
        let _ = fs::remove_dir_all(&dir);
    }

    fn write_spent_manifest(dir: &Path, tasks: &[&str]) {
        fs::create_dir_all(dir.join("research/axis-a")).unwrap();
        let entries: Vec<String> = tasks
            .iter()
            .map(|task| format!("\"{task}\": \"test spend\""))
            .collect();
        fs::write(
            dir.join("research/axis-a/sealed-reserve-spent.json"),
            format!(
                "{{ \"schema\": \"tekmerion.sealed-reserve-spent/v1\", \"spent\": {{ {} }} }}",
                entries.join(", ")
            ),
        )
        .unwrap();
    }

    fn write_active_manifest(dir: &Path, tasks: &[&str]) {
        fs::create_dir_all(dir.join("research/axis-a")).unwrap();
        let values: Vec<String> = tasks.iter().map(|task| format!("\"{task}\"")).collect();
        fs::write(
            dir.join("research/axis-a/sealed-reserve.json"),
            format!("{{ \"tasks\": [{}] }}", values.join(", ")),
        )
        .unwrap();
    }

    fn write_positive_receipt(
        dir: &Path,
        task: &str,
        theorem: &str,
        conclusion: &str,
        answer: &str,
        object: &str,
    ) -> (String, String) {
        let receipt_rel = "research/receipts/test_positive.md";
        let receipt_path = dir.join(receipt_rel);
        fs::create_dir_all(receipt_path.parent().unwrap()).unwrap();
        let body = format!(
            "CheckedVerdict theorem={theorem} conclusion_sha256={conclusion} answer_sha256={answer} object_sha256={object} hyp=0 frees=0 mask=[1, 2, 3] source={task}\n"
        );
        fs::write(&receipt_path, &body).unwrap();
        (receipt_rel.to_string(), sha256::hex(body.as_bytes()))
    }

    fn test_allowlist_doc(entries: Vec<Json>) -> String {
        let doc = Json::object([
            ("schema", Json::Str(POST_SPEND_ALLOWLIST_SCHEMA.into())),
            ("task", Json::Str(POST_SPEND_ALLOWLIST_TASK.into())),
            (
                "owner_directive",
                Json::object([
                    (
                        "source",
                        Json::Str("T11.141.5 mentorship instruction (2026-12-29)".into()),
                    ),
                    ("decision", Json::Str(POST_SPEND_DECISION_REL.into())),
                    ("scope", Json::Str(POST_SPEND_SCOPE.into())),
                    (
                        "text",
                        Json::Str(
                            "Spent successful targets may be considered for official corpus admission only."
                                .into(),
                        ),
                    ),
                ]),
            ),
            ("description", Json::Str("test fixture".into())),
            ("entries", Json::array(entries)),
        ]);
        gov_util::encode_pretty_sorted(&doc, 1, true)
    }

    fn test_allowlist_entry(
        task: &str,
        arch: &str,
        theorem: &str,
        conclusion: &str,
        answer: &str,
        object: &str,
        receipt: &str,
        receipt_sha: &str,
    ) -> Json {
        Json::object([
            ("task", Json::Str(task.into())),
            ("arch", Json::Str(arch.into())),
            ("original_spend_status", Json::Str("spent".into())),
            ("historical_outcome_preserved", Json::Bool(true)),
            ("scope", Json::Str(POST_SPEND_SCOPE.into())),
            ("blind_evaluation_eligible", Json::Bool(false)),
            ("protected_evaluation_eligible", Json::Bool(false)),
            ("reserve_spend_eligible", Json::Bool(false)),
            (
                "success_evidence",
                Json::object([
                    ("outcome_class", Json::Str("CheckedVerdict".into())),
                    ("theorem", Json::Str(theorem.into())),
                    ("conclusion_sha256", Json::Str(conclusion.into())),
                    ("answer_sha256", Json::Str(answer.into())),
                    ("object_sha256", Json::Str(object.into())),
                    ("hyp", Json::Int(0)),
                    ("frees", Json::Int(0)),
                    (
                        "axiom_mask",
                        Json::array([Json::Int(1), Json::Int(2), Json::Int(3)]),
                    ),
                    ("receipt", Json::Str(receipt.into())),
                    ("receipt_sha256", Json::Str(receipt_sha.into())),
                ]),
            ),
        ])
    }

    fn write_allowlist(dir: &Path, doc: &str) {
        fs::create_dir_all(dir.join("research/axis-a")).unwrap();
        fs::write(dir.join(POST_SPEND_ALLOWLIST_REL), doc).unwrap();
    }

    #[test]
    fn policy_guard_refuses_spent_manifest_object_keys_by_default() {
        let dir = temp_dir("spent-default");
        write_active_manifest(&dir, &["arm.reserved.THM"]);
        write_spent_manifest(&dir, &["arm.spent.THM"]);
        let spent_error = policy_guard(&dir, "arm.spent.THM").unwrap_err();
        assert!(
            spent_error.contains("policy:reserved-or-sealed-target:arm.spent.THM"),
            "{spent_error}"
        );
        assert!(blind_attempt_guard(&dir, "arm.spent.THM").is_err());
        assert!(policy_guard(&dir, "arm.reserved.THM").is_err());
        assert!(policy_guard(&dir, "arm.public.THM").is_ok());
        assert!(blind_attempt_guard(&dir, "arm.public.THM").is_ok());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn post_spend_allowlist_permits_advance_but_never_blind_eligibility() {
        let dir = temp_dir("post-spend-allow");
        let task = "arm.spent.THM";
        let conclusion = "1".repeat(64);
        let answer = "2".repeat(64);
        let object = "3".repeat(64);
        write_spent_manifest(&dir, &[task]);
        let (receipt, receipt_sha) =
            write_positive_receipt(&dir, task, "THM", &conclusion, &answer, &object);
        let entry = test_allowlist_entry(
            task,
            "arm",
            "THM",
            &conclusion,
            &answer,
            &object,
            &receipt,
            &receipt_sha,
        );
        write_allowlist(&dir, &test_allowlist_doc(vec![entry]));
        assert!(policy_guard(&dir, task).is_ok());
        let allow = load_post_spend_allowlist(&dir).unwrap().expect("allowlist");
        assert_eq!(allow.task, POST_SPEND_ALLOWLIST_TASK);
        assert_eq!(allow.owner_directive_decision, POST_SPEND_DECISION_REL);
        let entry = allow.entry_for(task).expect("entry");
        assert_eq!(entry.scope, POST_SPEND_SCOPE);
        assert!(!entry.blind_evaluation_eligible);
        assert!(!entry.protected_evaluation_eligible);
        assert!(!entry.reserve_spend_eligible);
        assert_eq!(entry.success_evidence.outcome_class, "CheckedVerdict");
        let blind_error = blind_attempt_guard(&dir, task).unwrap_err();
        assert!(
            blind_error.contains("policy:blind-attempt-ineligible:spent:arm.spent.THM"),
            "{blind_error}"
        );
        // A different spent target without an allowlist entry stays refused.
        write_spent_manifest(&dir, &[task, "arm.other.THM"]);
        assert!(policy_guard(&dir, "arm.other.THM").is_err());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn post_spend_allowlist_never_overrides_active_reserve_or_unspent_preregistered() {
        // Active reserve target listed in the allowlist is still refused.
        let dir = temp_dir("post-spend-active");
        let task = "arm.active.THM";
        let conclusion = "1".repeat(64);
        let answer = "2".repeat(64);
        let object = "3".repeat(64);
        write_active_manifest(&dir, &[task]);
        let (receipt, receipt_sha) =
            write_positive_receipt(&dir, task, "THM", &conclusion, &answer, &object);
        let entry = test_allowlist_entry(
            task,
            "arm",
            "THM",
            &conclusion,
            &answer,
            &object,
            &receipt,
            &receipt_sha,
        );
        write_allowlist(&dir, &test_allowlist_doc(vec![entry]));
        let error = policy_guard(&dir, task).unwrap_err();
        assert!(
            error.contains("policy:reserved-or-sealed-target:arm.active.THM"),
            "{error}"
        );
        let _ = fs::remove_dir_all(&dir);

        // A preregistered target that is not spent is still refused even when
        // listed in the allowlist.
        let dir = temp_dir("post-spend-prereg-unspent");
        let task = "x86.sealed.THM";
        let (receipt, receipt_sha) =
            write_positive_receipt(&dir, task, "THM", &conclusion, &answer, &object);
        let entry = test_allowlist_entry(
            task,
            "x86",
            "THM",
            &conclusion,
            &answer,
            &object,
            &receipt,
            &receipt_sha,
        );
        write_allowlist(&dir, &test_allowlist_doc(vec![entry]));
        fs::create_dir_all(dir.join("research/sealed/x86_bignum_sealed")).unwrap();
        fs::write(
            dir.join("research/sealed/x86_bignum_sealed/preregistration.json"),
            "{\"target\": {\"task\": \"x86.sealed.THM\"}}",
        )
        .unwrap();
        let error = policy_guard(&dir, task).unwrap_err();
        assert!(
            error.contains("policy:preregistered-sealed-target:x86.sealed.THM"),
            "{error}"
        );
        assert!(blind_attempt_guard(&dir, task).is_err());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn post_spend_allowlist_advances_spent_preregistered_target_to_next_requirement() {
        let dir = temp_dir("post-spend-prereg-spent");
        let task = "x86.sealed.THM";
        let conclusion = "1".repeat(64);
        let answer = "2".repeat(64);
        let object = "3".repeat(64);
        write_spent_manifest(&dir, &[task]);
        let (receipt, receipt_sha) =
            write_positive_receipt(&dir, task, "THM", &conclusion, &answer, &object);
        let entry = test_allowlist_entry(
            task,
            "x86",
            "THM",
            &conclusion,
            &answer,
            &object,
            &receipt,
            &receipt_sha,
        );
        write_allowlist(&dir, &test_allowlist_doc(vec![entry.clone()]));
        fs::create_dir_all(dir.join("research/sealed/x86_bignum_sealed")).unwrap();
        fs::write(
            dir.join("research/sealed/x86_bignum_sealed/preregistration.json"),
            "{\"target\": {\"task\": \"x86.sealed.THM\"}}",
        )
        .unwrap();
        assert!(policy_guard(&dir, task).is_ok());
        let blind_error = blind_attempt_guard(&dir, task).unwrap_err();
        assert!(
            blind_error.contains("policy:blind-attempt-ineligible:spent:x86.sealed.THM"),
            "{blind_error}"
        );

        // Static reporting must advance past the policy guard and report the
        // next missing admission requirements rather than a policy refusal.
        let out = dir.join("static_report.json");
        let code = run_static_report(&dir, &[task.to_string()], None, Some(out.as_path()));
        assert_eq!(code, 1);
        let doc = json::parse(&fs::read(&out).unwrap()).expect("static report json");
        let results = doc
            .get("results")
            .and_then(Json::as_array)
            .expect("results");
        let problems: Vec<&str> = results[0]
            .get("problems")
            .and_then(Json::as_array)
            .expect("problems")
            .iter()
            .filter_map(Json::as_str)
            .collect();
        assert!(
            !problems.iter().any(|p| p.starts_with("policy:")),
            "unexpected policy blocker: {problems:?}"
        );
        assert!(
            problems
                .iter()
                .any(|p| p.contains("expected-statements-row-missing")
                    || p.starts_with("existing-admission:")),
            "expected next admission requirement blockers: {problems:?}"
        );

        // Without the allowlist entry the spent preregistered target is refused
        // by default.
        let _ = fs::remove_file(dir.join(POST_SPEND_ALLOWLIST_REL));
        assert!(policy_guard(&dir, task).is_err());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn post_spend_allowlist_fails_closed_when_malformed_or_without_positive_evidence() {
        let task = "arm.spent.THM";
        let conclusion = "1".repeat(64);
        let answer = "2".repeat(64);
        let object = "3".repeat(64);

        // Missing allowlist: spent target refused by default.
        let dir = temp_dir("post-spend-missing");
        write_spent_manifest(&dir, &[task]);
        let error = policy_guard(&dir, task).unwrap_err();
        assert!(
            error.contains("policy:reserved-or-sealed-target"),
            "{error}"
        );
        let _ = fs::remove_dir_all(&dir);

        // Malformed allowlist: every policy check fails closed.
        let dir = temp_dir("post-spend-malformed");
        write_spent_manifest(&dir, &[task]);
        write_allowlist(&dir, "{not json");
        let error = policy_guard(&dir, task).unwrap_err();
        assert!(error.contains("post-spend-allowlist-malformed"), "{error}");
        assert!(policy_guard(&dir, "arm.public.THM").is_err());
        let _ = fs::remove_dir_all(&dir);

        // Entry with no positive CheckedVerdict line is refused.
        let dir = temp_dir("post-spend-no-positive");
        write_spent_manifest(&dir, &[task]);
        let receipt_rel = "research/receipts/not-positive.md";
        let receipt_path = dir.join(receipt_rel);
        fs::create_dir_all(receipt_path.parent().unwrap()).unwrap();
        let body = "no verdict here\n";
        fs::write(&receipt_path, body).unwrap();
        let entry = test_allowlist_entry(
            task,
            "arm",
            "THM",
            &conclusion,
            &answer,
            &object,
            receipt_rel,
            &sha256::hex(body.as_bytes()),
        );
        write_allowlist(&dir, &test_allowlist_doc(vec![entry]));
        let error = policy_guard(&dir, task).unwrap_err();
        assert!(
            error.contains("missing-positive-success-evidence"),
            "{error}"
        );
        let _ = fs::remove_dir_all(&dir);

        // Receipt digest mismatch fails closed.
        let dir = temp_dir("post-spend-bad-receipt-sha");
        write_spent_manifest(&dir, &[task]);
        let (receipt, _) = write_positive_receipt(&dir, task, "THM", &conclusion, &answer, &object);
        let entry = test_allowlist_entry(
            task,
            "arm",
            "THM",
            &conclusion,
            &answer,
            &object,
            &receipt,
            &"0".repeat(64),
        );
        write_allowlist(&dir, &test_allowlist_doc(vec![entry]));
        let error = policy_guard(&dir, task).unwrap_err();
        assert!(error.contains("receipt-sha256-mismatch"), "{error}");
        let _ = fs::remove_dir_all(&dir);

        // Non-admission scope (eligibility true) is malformed and refused.
        let dir = temp_dir("post-spend-eligible");
        write_spent_manifest(&dir, &[task]);
        let (receipt, receipt_sha) =
            write_positive_receipt(&dir, task, "THM", &conclusion, &answer, &object);
        let mut entry = test_allowlist_entry(
            task,
            "arm",
            "THM",
            &conclusion,
            &answer,
            &object,
            &receipt,
            &receipt_sha,
        );
        if let Some(map) = entry.as_obj_mut() {
            map.insert("blind_evaluation_eligible".into(), Json::Bool(true));
        }
        write_allowlist(&dir, &test_allowlist_doc(vec![entry]));
        let error = policy_guard(&dir, task).unwrap_err();
        assert!(
            error.contains("blind_evaluation_eligible-must-be-false"),
            "{error}"
        );
        assert!(blind_attempt_guard(&dir, task).is_err());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn transaction_applies_all_or_rolls_back() {
        let dir = temp_dir("tx");
        let a = dir.join("a.txt");
        let b = dir.join("b.txt");
        fs::write(&a, b"old").unwrap();
        let mut ops = vec![
            WriteOp {
                path: a.clone(),
                before: None,
                after: b"new".to_vec(),
            },
            WriteOp {
                path: b.clone(),
                before: None,
                after: b"created".to_vec(),
            },
        ];
        assert!(apply_write_ops(&mut ops, Some(1)).is_err());
        assert_eq!(fs::read(&a).unwrap(), b"old");
        assert!(!b.exists());
        let mut ops = vec![
            WriteOp {
                path: a.clone(),
                before: None,
                after: b"new".to_vec(),
            },
            WriteOp {
                path: b.clone(),
                before: None,
                after: b"created".to_vec(),
            },
        ];
        apply_write_ops(&mut ops, None).unwrap();
        assert_eq!(fs::read(&a).unwrap(), b"new");
        assert_eq!(fs::read(&b).unwrap(), b"created");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn discover_object_requires_a_unique_routine_object() {
        let dir = temp_dir("object");
        let p256 = dir.join(".bench/s2n-bignum/x86/p256");
        fs::create_dir_all(&p256).unwrap();
        let obj = p256.join("bignum_x.o");
        fs::write(&obj, b"obj").unwrap();
        assert_eq!(discover_object(&dir, "x86", "bignum_x").unwrap(), obj);
        fs::write(p256.join("bignum_x.o.extra"), b"x").unwrap();
        let p384 = dir.join(".bench/s2n-bignum/x86/p384");
        fs::create_dir_all(&p384).unwrap();
        fs::write(p384.join("bignum_x.o"), b"obj2").unwrap();
        assert!(discover_object(&dir, "x86", "bignum_x").is_err());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn solve_label_is_derived_from_answer_tokens() {
        assert_eq!(solver_label("(REWRITE_TAC[])"), "solver-free");
        assert_eq!(solver_label("CSAT_PROVE ..."), "solver-assisted");
        assert_eq!(solver_label("BRIDGE_FINISH_KEEP_TAC"), "solver-assisted");
    }

    #[test]
    fn existing_admission_requirements_report_every_missing_component() {
        let dir = temp_dir("existing");
        fs::create_dir_all(dir.join("research/axis-a")).unwrap();
        fs::create_dir_all(dir.join("research/receipts")).unwrap();
        fs::write(
            dir.join("research/receipts/xcii329-accepted-identity-audit.json"),
            br#"{"tasks":[]}"#,
        )
        .unwrap();
        fs::write(
            dir.join("research/receipts/xcii25-dependency-closed-replay.json"),
            br#"{"rows":[]}"#,
        )
        .unwrap();
        let problems =
            existing_admission_requirements(&dir, "arm.x.THM", "arm", "x", "THM", &"a".repeat(64));
        let joined = problems.join("\n");
        for needle in [
            "audit-identity-row-missing",
            "dependency-closed-replay-row-missing",
            "current-emission-row-missing",
            "construction-record-missing",
            "evidence-dimensions-row-missing",
            "evidence-keys-row-missing",
            "bound-observation-missing",
            "isa-semantics-model-unavailable",
            "text-provenance-measurement-missing",
            "official-evaluator-ok-verdict-missing",
        ] {
            assert!(joined.contains(needle), "missing {needle} in {joined}");
        }
        let _ = fs::remove_dir_all(&dir);
    }
}

//! Native-derived parity matrix for the Rust port (T11.131.9). **Not on the
//! verdict path.**
//!
//! Reads committed port evidence only: the inventory, overrides, the
//! freshness-checked acceptance matrix, per-port receipts, receipts' referenced
//! tests, the frozen oracle manifest and differential replay report, and the
//! T11.132.7 consolidated benchmark report. It never runs Python and never
//! recreates a deleted prototype.
//!
//! Every row records the historical Python source path, the native Rust owner,
//! the honest parity class supported by recorded evidence, fixture/test/receipt
//! references, deterministic-ordering/refusal-class/exit-code evidence markers
//! where recorded, benchmark parity where a matched workload exists, and the
//! retired/frozen state. A row with a recorded limit or normalisation is never
//! promoted to `byte-identical`.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

use crate::tools::json::{self, Json};
use crate::tools::oracle_parity::{load_manifest, verify_freeze, MANIFEST_REL};
use crate::tools::port_acceptance::{self, CheckResult as AcceptanceCheck};
use crate::tools::sha256;

pub const SCHEMA: &str = "tekmerion.port-parity/1";
pub const TASK: &str = "T11.131.9";
pub const MATRIX_JSON_PATH: &str = "research/receipts/t11_131_9-parity-matrix.json";
pub const MATRIX_MD_PATH: &str = "research/receipts/t11_131_9-parity-matrix.md";
pub const INVENTORY_PATH: &str = "research/rust-port-inventory.json";
pub const OVERRIDES_PATH: &str = "research/rust-port-inventory.overrides.json";
pub const DELETIONS_PATH: &str = "research/rust-port-deletions.json";
pub const ACCEPTANCE_MATRIX_PATH: &str = "research/rust-port-acceptance-matrix.json";
pub const ORACLE_MANIFEST_PATH: &str = "research/rust-oracle-manifest.json";
pub const ORACLE_REPLAY_REPORT_PATH: &str =
    "research/receipts/t11_131_9-measurements/oracle_parity_replay.json";
pub const ORACLE_REPLAY_RECEIPT_PATH: &str =
    "research/receipts/t11_131_9-port-verification-gates.md";
pub const BENCHMARK_REPORT_PATH: &str = "research/receipts/t11_132_7-consolidated-benchmark.json";
pub const BENCHMARK_SCHEMA: &str = "tekmerion.consolidated-benchmark/1";
pub const ACCEPTANCE_SCHEMA: &str = "tekmerion.port-acceptance/1";
pub const INVENTORY_SCHEMA: &str = "tekmerion.rust-port-inventory/1";
pub const ORACLE_MANIFEST_SCHEMA: &str = "tekmerion.rust-oracle-parity/1";
pub const REPLAY_SCHEMA: &str = "tekmerion.oracle-parity-replay/1";
pub const DELETIONS_SCHEMA: &str = "tekmerion.rust-port-deletions/1";

pub const CLASS_BYTE_IDENTICAL: &str = "byte-identical";
pub const CLASS_CANONICAL_NORMALISED: &str = "canonical-normalised";
pub const CLASS_TIMING_NORMALISED: &str = "timing-normalised";
pub const CLASS_DISPLAY_NORMALISED: &str = "display/normalised";
pub const CLASS_FIXTURE_MATCH: &str = "fixture-match";
pub const CLASS_STRUCTURAL_ONLY: &str = "structural-only";
pub const CLASS_FROZEN_ORACLE_REPLAY: &str = "frozen-oracle-replay";
pub const CLASS_PARTIAL_LIMIT: &str = "partial/limit";
pub const CLASS_NOT_RECORDED: &str = "not-recorded";

pub const PARITY_CLASSES: &[(&str, &str, &str)] = &[
    (
        CLASS_BYTE_IDENTICAL,
        "Byte-identical",
        "recorded stdout/stderr/artifacts/fixtures match Python bytes and no normalisation or limit is recorded",
    ),
    (
        CLASS_CANONICAL_NORMALISED,
        "Canonical-normalised",
        "recorded parity is canonical/order-insensitive comparison (for example decision records) rather than raw byte equality",
    ),
    (
        CLASS_TIMING_NORMALISED,
        "Timing-normalised",
        "recorded parity after normalising time/timestamp/deadline/clock/elapsed fields only",
    ),
    (
        CLASS_DISPLAY_NORMALISED,
        "Display/normalised",
        "recorded parity after normalising non-timing display fields (paths, host memory/cpu_count, digests, status/stamp fields)",
    ),
    (
        CLASS_FIXTURE_MATCH,
        "Fixture match",
        "recorded fixtures/outputs match Python but the evidence does not explicitly state byte-for-byte comparison",
    ),
    (
        CLASS_STRUCTURAL_ONLY,
        "Structural only",
        "Rust-only test/behaviour port or structural assertions; no direct Python-vs-Rust output comparison is recorded",
    ),
    (
        CLASS_FROZEN_ORACLE_REPLAY,
        "Frozen oracle replay",
        "retained frozen Python oracle has a passing real-repository differential replay record",
    ),
    (
        CLASS_PARTIAL_LIMIT,
        "Partial / recorded limit",
        "recorded limit, deferred path, divergence, stale prototype expectation or excluded real-repository replay; full parity is not claimed",
    ),
    (
        CLASS_NOT_RECORDED,
        "Not recorded",
        "no explicit parity comparison evidence is recorded for this row",
    ),
];

const LIMIT_MARKERS: &[&str] = &[
    "not exercised",
    "not reachable",
    "not run",
    "was not run",
    "were not run",
    "not claimed",
    "not claim",
    "does not claim",
    "not implemented",
    "unported",
    "not yet",
    "skipped",
    "honest gap",
    "honest boundary",
    "honest prototype",
    "honest note",
    "honest documented difference",
    "documented limitation",
    "documented divergence",
    "documented in the receipt as not",
    "not available",
    "not complete",
    "not applied",
    "deliberately not exercised",
    "not built in this batch",
    "not run against the real",
    "not tested",
    "not performed",
    "not executed",
    "no real",
    "no emitter run",
    "no artifacts written",
    "no fork server",
    "no hol",
    "skip",
    "cannot exist",
    "parse-only",
    "pre-existing",
    "only bounded",
    "only to temp fixture",
    "bytes differ",
    "semantic parity only",
    "not every python",
    "format boundary",
    "predates",
    "predate",
    "expectation is stale",
    "stale equality",
    "constants predate",
    "rather than byte",
    "diverges",
    "divergence",
    "differs",
    "usage-text variation",
    "full emission refuses",
    "no real benchmark",
];

const TIME_NORMALISATION_WORDS: &[&str] = &[
    "timestamp",
    "timestamps",
    "deadline",
    "history clock",
    "wall-clock",
    "elapsed",
    "generated_utc",
    "git revision",
    "time field",
    "timing field",
    "timing fields",
    "utc timestamp",
];

const CANONICAL_MARKERS: &[&str] = &[
    "decision-canonical",
    "canonical decision",
    "canonical comparison",
    "order-insensitive",
    "order-insensitively",
    "canonically",
];

const BYTE_MARKERS: &[&str] = &[
    "byte-for-byte",
    "byte-identical",
    "byte identity",
    "byte equality",
    "byte-equal",
    "identical bytes",
    "bytes match",
];

const MATCH_MARKERS: &[&str] = &[
    " match",
    "matches",
    "matching",
    "parity",
    "recorded",
    " agree",
    "agrees",
    "reproduce",
    "equivalent",
    "same output",
];

const STRUCTURAL_MARKERS: &[&str] = &[
    "structural",
    "structure",
    "ported to",
    "assertions ported",
    "ported into",
    "native tests",
    "tests/",
    "tested",
    "covered",
    "covers",
];

const ORDERING_MARKERS: &[&str] = &[
    "deterministic ordering",
    "deterministic",
    "stable ordering",
    "sorted",
    "order-insensitive",
    "order-preserving",
    "ordered",
];

const REFUSAL_MARKERS: &[&str] = &[
    "refusal",
    "refus",
    "refused",
    "reject",
    "fail-closed",
    "fails closed",
    "malformed",
    "invalid",
    "tamper",
    "drift",
    "corrupt",
    "negative",
    "error path",
    "error exit",
];

const EXIT_CODE_MARKERS: &[&str] = &[
    "exit code",
    "exit codes",
    "exit status",
    "exit 0",
    "exit 1",
    "exit 2",
    "exit 3",
    "exit 5",
    "rc=0",
    "rc=1",
    "rc=2",
    "rc=3",
    "rc=5",
    "mismatch exit",
    "non-zero",
    "returns rc",
];

fn lower(text: &str) -> String {
    text.to_ascii_lowercase()
}

fn find_marker<'a>(haystack_lower: &str, markers: &'a [&'static str]) -> Option<&'a str> {
    markers
        .iter()
        .find(|marker| haystack_lower.contains(**marker))
        .copied()
}

fn read_json(root: &Path, rel: &str) -> Result<Json, String> {
    let path = root.join(rel);
    let bytes = fs::read(&path).map_err(|err| format!("cannot read {rel}: {err}"))?;
    json::parse(&bytes).map_err(|err| format!("cannot parse {rel}: {err}"))
}

fn optional_sha(root: &Path, rel: &str) -> Option<String> {
    let path = root.join(rel);
    if !path.is_file() {
        return None;
    }
    sha256::hex_file(&path).ok()
}

struct ReceiptCache {
    root: PathBuf,
    texts: BTreeMap<String, Option<String>>,
}

impl ReceiptCache {
    fn new(root: &Path) -> Self {
        ReceiptCache {
            root: root.to_path_buf(),
            texts: BTreeMap::new(),
        }
    }

    fn get(&mut self, path: &str) -> Option<&str> {
        if !self.texts.contains_key(path) {
            let text = fs::read_to_string(self.root.join(path)).ok();
            self.texts.insert(path.to_string(), text);
        }
        self.texts.get(path).and_then(|value| value.as_deref())
    }
}

struct HistoricalRow {
    sha256: Option<String>,
    bytes: Option<u64>,
    lines: Option<u64>,
    category: String,
    interface: String,
}

struct AcceptanceRow {
    path: String,
    status: String,
    subsystem: String,
    phase: String,
    priority: String,
    target_owner: String,
    receipt: Option<String>,
    frozen_oracle: bool,
    retirement_state: String,
    related_tests: Vec<String>,
    notes: String,
    criteria: BTreeMap<String, AcceptanceCriterion>,
}

struct AcceptanceCriterion {
    status: String,
    evidence: Vec<String>,
}

fn parse_inventory(root: &Path) -> Result<BTreeMap<String, HistoricalRow>, String> {
    let doc = read_json(root, INVENTORY_PATH)?;
    if doc.get("schema").and_then(Json::as_str) != Some(INVENTORY_SCHEMA) {
        return Err("unexpected inventory schema".to_string());
    }
    let files = doc
        .get("files")
        .and_then(Json::as_array)
        .ok_or_else(|| "inventory files array missing".to_string())?;
    let mut out = BTreeMap::new();
    for item in files {
        let Some(path) = item.get("path").and_then(Json::as_str) else {
            return Err("inventory row missing path".to_string());
        };
        let row = HistoricalRow {
            sha256: item
                .get("sha256")
                .and_then(Json::as_str)
                .map(|s| s.to_string()),
            bytes: item.get("bytes").and_then(Json::as_u64),
            lines: item.get("lines").and_then(Json::as_u64),
            category: item
                .get("category")
                .and_then(Json::as_str)
                .unwrap_or("")
                .to_string(),
            interface: item
                .get("interface")
                .and_then(Json::as_str)
                .unwrap_or("")
                .to_string(),
        };
        out.insert(path.to_string(), row);
    }
    Ok(out)
}

fn parse_acceptance(root: &Path) -> Result<Vec<AcceptanceRow>, String> {
    let doc = read_json(root, ACCEPTANCE_MATRIX_PATH)?;
    if doc.get("schema").and_then(Json::as_str) != Some(ACCEPTANCE_SCHEMA) {
        return Err("unexpected acceptance matrix schema".to_string());
    }
    let rows = doc
        .get("rows")
        .and_then(Json::as_array)
        .ok_or_else(|| "acceptance rows array missing".to_string())?;
    let mut out = Vec::new();
    for item in rows {
        let path = item
            .get("path")
            .and_then(Json::as_str)
            .ok_or_else(|| "acceptance row missing path".to_string())?
            .to_string();
        let mut criteria = BTreeMap::new();
        if let Some(obj) = item.get("criteria").and_then(Json::as_obj) {
            for (id, value) in obj {
                let status = value
                    .get("status")
                    .and_then(Json::as_str)
                    .unwrap_or("")
                    .to_string();
                let evidence = value
                    .get("evidence")
                    .and_then(Json::as_array)
                    .map(|items| {
                        items
                            .iter()
                            .filter_map(Json::as_str)
                            .map(|s| s.to_string())
                            .collect::<Vec<_>>()
                    })
                    .unwrap_or_default();
                criteria.insert(id.clone(), AcceptanceCriterion { status, evidence });
            }
        }
        out.push(AcceptanceRow {
            path,
            status: item
                .get("status")
                .and_then(Json::as_str)
                .unwrap_or("")
                .to_string(),
            subsystem: item
                .get("subsystem")
                .and_then(Json::as_str)
                .unwrap_or("")
                .to_string(),
            phase: item
                .get("phase")
                .and_then(Json::as_str)
                .unwrap_or("")
                .to_string(),
            priority: item
                .get("priority")
                .and_then(Json::as_str)
                .unwrap_or("")
                .to_string(),
            target_owner: item
                .get("target_rust_owner")
                .and_then(Json::as_str)
                .unwrap_or("")
                .to_string(),
            receipt: item
                .get("receipt")
                .and_then(Json::as_str)
                .map(|s| s.to_string()),
            frozen_oracle: item
                .get("frozen_oracle")
                .and_then(Json::as_bool)
                .unwrap_or(false),
            retirement_state: item
                .get("retirement_state")
                .and_then(Json::as_str)
                .unwrap_or("")
                .to_string(),
            related_tests: item
                .get("related_tests")
                .and_then(Json::as_array)
                .map(|items| {
                    items
                        .iter()
                        .filter_map(Json::as_str)
                        .map(|s| s.to_string())
                        .collect()
                })
                .unwrap_or_default(),
            notes: item
                .get("notes")
                .and_then(Json::as_str)
                .unwrap_or("")
                .to_string(),
            criteria,
        });
    }
    out.sort_by(|a, b| a.path.cmp(&b.path));
    Ok(out)
}

fn receipt_relevant_lines(receipt_text: &str, path: &str, owner: &str) -> Vec<String> {
    let mut needles = vec![path.to_string()];
    if !owner.is_empty() {
        needles.push(owner.to_string());
    }
    let mut lines = Vec::new();
    for line in receipt_text.lines() {
        if needles.iter().any(|needle| line.contains(needle)) {
            let trimmed = line.trim();
            if !trimmed.is_empty() {
                lines.push(trimmed.to_string());
            }
            if lines.len() >= 12 {
                break;
            }
        }
    }
    lines
}

fn is_test_like(path: &str) -> bool {
    if path.starts_with("tests/") {
        return true;
    }
    Path::new(path)
        .file_name()
        .and_then(|s| s.to_str())
        .map(|name| name.starts_with("test_"))
        .unwrap_or(false)
}

fn owner_paths(value: &str) -> Vec<String> {
    let mut tokens = Vec::new();
    let mut current = String::new();
    for ch in value.chars() {
        if ch.is_ascii_alphanumeric() || matches!(ch, '_' | '.' | '/' | '-' | '~') {
            current.push(ch);
        } else {
            if !current.is_empty() {
                tokens.push(std::mem::take(&mut current));
            }
        }
    }
    if !current.is_empty() {
        tokens.push(current);
    }
    let mut out: Vec<String> = tokens
        .into_iter()
        .map(|token| token.trim_matches('.').to_string())
        .filter(|token| token.contains('/') && token.ends_with(".rs"))
        .collect();
    out.sort();
    out.dedup();
    out
}

fn normalize_phrases_prefix(text: &str) -> bool {
    text.contains("normalis") || text.contains("normaliz")
}

fn time_normalisation_marker(lower_text: &str) -> Option<&'static str> {
    if !normalize_phrases_prefix(lower_text) {
        return None;
    }
    TIME_NORMALISATION_WORDS
        .iter()
        .find(|word| lower_text.contains(**word))
        .copied()
}

fn display_normalisation_marker(lower_text: &str) -> Option<&'static str> {
    let cleaned = lower_text
        .replace("mode normalisation", "")
        .replace("mode normalization", "");
    if !normalize_phrases_prefix(&cleaned) {
        return None;
    }
    if let Some(marker) = find_marker(&cleaned, &["normalis", "normaliz"]) {
        return Some(marker);
    }
    None
}

fn canonical_marker(lower_text: &str) -> Option<&'static str> {
    find_marker(lower_text, CANONICAL_MARKERS)
}

fn byte_marker(lower_text: &str) -> Option<&'static str> {
    find_marker(lower_text, BYTE_MARKERS)
}

fn limit_marker(lower_text: &str) -> Option<&'static str> {
    find_marker(lower_text, LIMIT_MARKERS)
}

fn match_marker(lower_text: &str) -> Option<&'static str> {
    find_marker(lower_text, MATCH_MARKERS)
}

fn structural_marker(lower_text: &str) -> Option<&'static str> {
    find_marker(lower_text, STRUCTURAL_MARKERS)
}

fn extract_path_tokens(text: &str) -> Vec<String> {
    let mut tokens = Vec::new();
    let mut current = String::new();
    for ch in text.chars() {
        if ch.is_ascii_alphanumeric() || matches!(ch, '_' | '.' | '/' | '-' | '~') {
            current.push(ch);
        } else {
            if !current.is_empty() {
                tokens.push(std::mem::take(&mut current));
            }
        }
    }
    if !current.is_empty() {
        tokens.push(current);
    }
    let mut out = Vec::new();
    for token in tokens {
        let trimmed = token.trim_matches('.');
        if trimmed.is_empty() {
            continue;
        }
        if trimmed.contains("fixtures/")
            || (trimmed.starts_with("tests/") && trimmed.ends_with(".rs"))
        {
            let normalized = trimmed.trim_start_matches("./").to_string();
            out.push(normalized);
        }
    }
    out.sort();
    out.dedup();
    out
}

struct OracleInfo {
    path: String,
    role: String,
    real_repo_replay: bool,
    support_module: bool,
    native_module: String,
    native_binary: String,
}

#[derive(Default, Clone)]
struct ReplayTotals {
    cases: u64,
    passed: u64,
    failed: u64,
    byte_identical: u64,
    decision_canonical: u64,
}

struct ReplayReport {
    present: bool,
    summary: ReplayTotals,
    by_oracle: BTreeMap<String, ReplayTotals>,
}

fn u64_field(value: &Json, key: &str) -> u64 {
    value.get(key).and_then(Json::as_u64).unwrap_or(0)
}

fn parse_replay_report(root: &Path) -> Result<ReplayReport, String> {
    let path = root.join(ORACLE_REPLAY_REPORT_PATH);
    if !path.is_file() {
        return Ok(ReplayReport {
            present: false,
            summary: ReplayTotals::default(),
            by_oracle: BTreeMap::new(),
        });
    }
    let doc = read_json(root, ORACLE_REPLAY_REPORT_PATH)?;
    if doc.get("schema").and_then(Json::as_str) != Some(REPLAY_SCHEMA) {
        return Err("unexpected oracle replay report schema".to_string());
    }
    let summary_doc = doc.get("summary");
    let summary = ReplayTotals {
        cases: summary_doc
            .map(|s| u64_field(s, "cases_total"))
            .unwrap_or(0),
        passed: summary_doc
            .map(|s| u64_field(s, "cases_passed"))
            .unwrap_or(0),
        failed: summary_doc
            .map(|s| u64_field(s, "cases_failed"))
            .unwrap_or(0),
        byte_identical: summary_doc
            .map(|s| u64_field(s, "byte_identical_cases"))
            .unwrap_or(0),
        decision_canonical: summary_doc
            .map(|s| u64_field(s, "decision_canonical_cases"))
            .unwrap_or(0),
    };
    let mut by_oracle: BTreeMap<String, ReplayTotals> = BTreeMap::new();
    if let Some(cases) = doc.get("cases").and_then(Json::as_array) {
        for case in cases {
            let oracle_path = case
                .get("oracle")
                .and_then(|o| o.get("path"))
                .and_then(Json::as_str)
                .unwrap_or("");
            if oracle_path.is_empty() {
                continue;
            }
            let entry = by_oracle.entry(oracle_path.to_string()).or_default();
            entry.cases += 1;
            let status = case.get("status").and_then(Json::as_str).unwrap_or("");
            if status == "pass" {
                entry.passed += 1;
            } else {
                entry.failed += 1;
            }
            let kind = case.get("kind").and_then(Json::as_str).unwrap_or("");
            if kind == "byte-identical" {
                entry.byte_identical += 1;
            } else if kind == "redteam-decision-canonical" || kind == "decision-canonical" {
                entry.decision_canonical += 1;
            }
        }
    }
    Ok(ReplayReport {
        present: true,
        summary,
        by_oracle,
    })
}

struct WorkloadInfo {
    id: String,
    native_owner: String,
    native_binary: String,
    owner_stem: String,
    binary_stem: String,
    matched: bool,
    byte_identical: bool,
    canonical_decision_equal: Option<bool>,
    python_warm_median_ms: Option<f64>,
    native_warm_median_ms: Option<f64>,
    iterations: Option<u64>,
    status: &'static str,
}

fn stem_of(value: &str) -> String {
    Path::new(value)
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_string()
}

fn parse_benchmark(root: &Path) -> Result<(bool, Vec<WorkloadInfo>, Vec<Json>), String> {
    let path = root.join(BENCHMARK_REPORT_PATH);
    if !path.is_file() {
        return Ok((false, Vec::new(), Vec::new()));
    }
    let doc = read_json(root, BENCHMARK_REPORT_PATH)?;
    if doc.get("schema").and_then(Json::as_str) != Some(BENCHMARK_SCHEMA) {
        return Err("unexpected consolidated benchmark schema".to_string());
    }
    let mut workloads = Vec::new();
    if let Some(items) = doc.get("workloads").and_then(Json::as_array) {
        for item in items {
            let id = item
                .get("id")
                .and_then(Json::as_str)
                .unwrap_or("")
                .to_string();
            if id.is_empty() {
                continue;
            }
            let native_owner = item
                .get("native")
                .and_then(|n| n.get("owner"))
                .and_then(Json::as_str)
                .unwrap_or("")
                .to_string();
            let native_binary = item
                .get("native")
                .and_then(|n| n.get("binary"))
                .and_then(Json::as_str)
                .unwrap_or("")
                .to_string();
            let equivalence = item.get("equivalence");
            let matched = equivalence
                .and_then(|e| e.get("matched"))
                .and_then(Json::as_bool)
                .unwrap_or(false);
            let byte_identical = equivalence
                .and_then(|e| e.get("byte_identical"))
                .and_then(Json::as_bool)
                .unwrap_or(false);
            let canonical_decision_equal = equivalence
                .and_then(|e| e.get("canonical_decision_equal"))
                .and_then(Json::as_bool);
            let median = |side: &str| {
                item.get("summary")
                    .and_then(|s| s.get(side))
                    .and_then(|s| s.get("warm"))
                    .and_then(|s| s.get("median_ms"))
                    .and_then(Json::as_f64)
            };
            let iterations = item
                .get("summary")
                .and_then(|s| s.get("native"))
                .and_then(|s| s.get("iterations"))
                .and_then(Json::as_u64);
            let status = if !matched {
                "mismatched"
            } else if byte_identical {
                "matched-byte-identical"
            } else if canonical_decision_equal == Some(true) {
                "matched-canonical-decision"
            } else {
                "matched-other"
            };
            workloads.push(WorkloadInfo {
                id,
                owner_stem: stem_of(&native_owner),
                binary_stem: stem_of(&native_binary),
                native_owner,
                native_binary,
                matched,
                byte_identical,
                canonical_decision_equal,
                python_warm_median_ms: median("python"),
                native_warm_median_ms: median("native"),
                iterations,
                status,
            });
        }
    }
    let mut excluded = Vec::new();
    if let Some(items) = doc.get("excluded").and_then(Json::as_array) {
        for item in items {
            excluded.push(Json::object([
                (
                    "id",
                    Json::Str(
                        item.get("id")
                            .and_then(Json::as_str)
                            .unwrap_or("")
                            .to_string(),
                    ),
                ),
                (
                    "reason",
                    Json::Str(
                        item.get("reason")
                            .and_then(Json::as_str)
                            .unwrap_or("")
                            .to_string(),
                    ),
                ),
            ]));
        }
    }
    Ok((true, workloads, excluded))
}

fn matching_workload<'a>(
    row: &AcceptanceRow,
    workloads: &'a [WorkloadInfo],
) -> Option<&'a WorkloadInfo> {
    let stem = stem_of(&row.target_owner);
    if stem.is_empty() {
        return None;
    }
    workloads.iter().find(|w| {
        (!w.owner_stem.is_empty() && w.owner_stem == stem)
            || (!w.binary_stem.is_empty() && w.binary_stem == stem)
    })
}

fn gate_marker(lower_text: &str, markers: &'static [&'static str]) -> Json {
    match find_marker(lower_text, markers) {
        Some(marker) => Json::object([
            ("recorded", Json::Bool(true)),
            ("marker", Json::Str(marker.to_string())),
        ]),
        None => Json::object([("recorded", Json::Bool(false)), ("marker", Json::Null)]),
    }
}

fn row_criteria_json(row: &AcceptanceRow) -> Json {
    let mut map = BTreeMap::new();
    for (id, criterion) in &row.criteria {
        map.insert(id.clone(), Json::Str(criterion.status.clone()));
    }
    Json::Obj(map)
}

fn row_evidence_paths(row: &AcceptanceRow) -> Vec<String> {
    let mut paths = BTreeSet::new();
    for criterion in row.criteria.values() {
        for item in &criterion.evidence {
            if !item.is_empty() {
                paths.insert(item.clone());
            }
        }
    }
    if let Some(receipt) = &row.receipt {
        paths.insert(receipt.clone());
    }
    paths.into_iter().collect()
}

fn round6(value: f64) -> f64 {
    (value * 1_000_000.0).round() / 1_000_000.0
}

pub fn analyze(root: &Path) -> Result<Json, String> {
    let acceptance_check: AcceptanceCheck = port_acceptance::check_acceptance(root);
    if !acceptance_check.ok {
        return Err(format!(
            "committed acceptance matrix is not current/valid: {}",
            acceptance_check.problems.join("; ")
        ));
    }
    let freeze = verify_freeze(root, Path::new(MANIFEST_REL));
    if !freeze.ok() {
        let mut problems: Vec<String> = freeze.problems.iter().map(|p| p.render()).collect();
        problems.sort();
        return Err(format!(
            "frozen oracle manifest verification failed: {}",
            problems.join("; ")
        ));
    }
    let manifest = load_manifest(&root.join(ORACLE_MANIFEST_PATH))
        .map_err(|errors| format!("oracle manifest load failed: {}", errors.join("; ")))?;
    let mut oracles: BTreeMap<String, OracleInfo> = BTreeMap::new();
    for oracle in &manifest.oracles {
        oracles.insert(
            oracle.path.clone(),
            OracleInfo {
                path: oracle.path.clone(),
                role: oracle.role.clone(),
                real_repo_replay: oracle.real_repo_replay,
                support_module: oracle.support_module,
                native_module: oracle.native_module.clone(),
                native_binary: oracle.native_binary.clone(),
            },
        );
    }
    let replay = parse_replay_report(root)?;
    let (benchmark_present, workloads, excluded) = parse_benchmark(root)?;
    let inventory = parse_inventory(root)?;
    let acceptance_rows = parse_acceptance(root)?;
    if acceptance_rows.is_empty() {
        return Err("acceptance matrix contains no rows".to_string());
    }
    let mut receipts = ReceiptCache::new(root);

    // Optional deletion ledger (present on the real repository).
    let deletions_path = root.join(DELETIONS_PATH);
    let deletions_present = deletions_path.is_file();
    let mut deletion_count: u64 = 0;
    if deletions_present {
        let doc = read_json(root, DELETIONS_PATH)?;
        if doc.get("schema").and_then(Json::as_str) != Some(DELETIONS_SCHEMA) {
            return Err("unexpected deletion ledger schema".to_string());
        }
        deletion_count = doc
            .get("deletions")
            .and_then(Json::as_array)
            .map(|a| a.len() as u64)
            .unwrap_or(0);
    }

    let mut class_counts: BTreeMap<String, u64> = BTreeMap::new();
    for (id, _, _) in PARITY_CLASSES {
        class_counts.insert((*id).to_string(), 0);
    }
    let mut row_json: Vec<Json> = Vec::new();
    let mut subsystem_map: BTreeMap<String, Vec<&Json>> = BTreeMap::new();
    let mut phase_map: BTreeMap<String, Vec<&Json>> = BTreeMap::new();

    let mut ordering_recorded = 0u64;
    let mut refusal_recorded = 0u64;
    let mut exit_recorded = 0u64;
    let mut fixture_evidence_recorded = 0u64;
    let mut benchmark_rows = 0u64;
    let mut rust_only_test_paths: Vec<String> = Vec::new();
    let mut partial_limit_paths: Vec<String> = Vec::new();
    let mut not_recorded_paths: Vec<String> = Vec::new();
    let mut frozen_excluded: Vec<String> = Vec::new();
    let mut frozen_failed_replay: Vec<String> = Vec::new();
    let mut missing_target_owner_paths: Vec<String> = Vec::new();
    let mut subsystem_byte_identical: BTreeMap<String, u64> = BTreeMap::new();
    let mut matrix_subsystem_order: BTreeSet<String> = BTreeSet::new();
    let mut matrix_phase_order: BTreeSet<String> = BTreeSet::new();

    for row in &acceptance_rows {
        let historical = inventory.get(&row.path);
        let owner_path_list = owner_paths(&row.target_owner);
        let owner_exists = !owner_path_list.is_empty()
            && owner_path_list.iter().all(|path| root.join(path).is_file());
        if !owner_exists {
            missing_target_owner_paths.push(row.path.clone());
        }
        let receipt_text = row
            .receipt
            .as_deref()
            .and_then(|path| receipts.get(path))
            .map(|s| s.to_string());
        let receipt_exists = receipt_text.is_some();
        let relevant_lines = match &receipt_text {
            Some(text) => receipt_relevant_lines(text, &row.path, &row.target_owner),
            None => Vec::new(),
        };
        let local_text = format!("{}\n{}", row.notes, relevant_lines.join("\n"));
        let local_lower = lower(&local_text);

        let oracle = oracles.get(&row.path);
        let replay_totals = replay.by_oracle.get(&row.path).cloned().unwrap_or_default();
        let frozen_parity_json = Json::object([
            ("retained", Json::Bool(oracle.is_some())),
            (
                "real_repo_replay",
                Json::Bool(oracle.map(|o| o.real_repo_replay).unwrap_or(false)),
            ),
            ("replay_cases", Json::UInt(replay_totals.cases)),
            ("replay_cases_passed", Json::UInt(replay_totals.passed)),
            ("replay_cases_failed", Json::UInt(replay_totals.failed)),
            (
                "byte_identical_cases",
                Json::UInt(replay_totals.byte_identical),
            ),
            (
                "decision_canonical_cases",
                Json::UInt(replay_totals.decision_canonical),
            ),
        ]);

        let (parity_class, parity_reason): (&str, String) = if let Some(oracle) = oracle {
            if oracle.support_module {
                (
                    CLASS_PARTIAL_LIMIT,
                    format!(
                        "frozen oracle support module retained read-only (role: {}); no independent real-repository replay case; exercised transitively by the frozen redteam reference oracles (real_repo_replay=false)",
                        oracle.role
                    ),
                )
            } else if oracle.real_repo_replay {
                if replay.present
                    && replay_totals.cases > 0
                    && replay_totals.failed == 0
                    && replay_totals.passed == replay_totals.cases
                {
                    (
                        CLASS_FROZEN_ORACLE_REPLAY,
                        format!(
                            "frozen reference oracle retained (role: {}); real-repository differential replay passed: cases={} passed={} failed={} byte-identical={} decision-canonical={}",
                            oracle.role,
                            replay_totals.cases,
                            replay_totals.passed,
                            replay_totals.failed,
                            replay_totals.byte_identical,
                            replay_totals.decision_canonical
                        ),
                    )
                } else {
                    (
                        CLASS_PARTIAL_LIMIT,
                        format!(
                            "frozen reference oracle retained (role: {}); real-repository replay report is missing or did not pass cleanly (cases={} passed={} failed={})",
                            oracle.role,
                            replay_totals.cases,
                            replay_totals.passed,
                            replay_totals.failed
                        ),
                    )
                }
            } else {
                (
                    CLASS_PARTIAL_LIMIT,
                    format!(
                        "frozen reference oracle retained (role: {}), but real-repository replay is excluded because the oracle reads answer text; only bounded/synthetic coverage is recorded (real_repo_replay=false)",
                        oracle.role
                    ),
                )
            }
        } else if !receipt_exists {
            (
                CLASS_NOT_RECORDED,
                "inventory receipt is missing or unreadable; no parity evidence".to_string(),
            )
        } else if let Some(marker) = limit_marker(&local_lower) {
            (
                CLASS_PARTIAL_LIMIT,
                format!("recorded limit/deferred/divergence marker: {marker:?}; full parity is not claimed"),
            )
        } else if is_test_like(&row.path) {
            (
                CLASS_STRUCTURAL_ONLY,
                "Rust-only test/fixture port for retired Python (test/behaviour assertions); no direct Python-vs-Rust output comparison is recorded".to_string(),
            )
        } else if let Some(marker) = time_normalisation_marker(&local_lower) {
            (
                CLASS_TIMING_NORMALISED,
                format!("recorded parity after timing-field normalisation (marker: {marker:?})"),
            )
        } else if let Some(marker) = display_normalisation_marker(&local_lower) {
            (
                CLASS_DISPLAY_NORMALISED,
                format!("recorded parity after non-timing normalisation (marker: {marker:?})"),
            )
        } else if let Some(marker) = canonical_marker(&local_lower) {
            (
                CLASS_CANONICAL_NORMALISED,
                format!("recorded canonical/order-insensitive comparison (marker: {marker:?})"),
            )
        } else if let Some(marker) = byte_marker(&local_lower) {
            (
                CLASS_BYTE_IDENTICAL,
                format!("recorded byte-level parity (marker: {marker:?}) with no recorded normalisation or limit"),
            )
        } else if let Some(marker) = match_marker(&local_lower) {
            (
                CLASS_FIXTURE_MATCH,
                format!("recorded fixture/output match without an explicit byte-level statement (marker: {marker:?})"),
            )
        } else if structural_marker(&local_lower).is_some() {
            let marker = structural_marker(&local_lower).unwrap_or("");
            (
                CLASS_STRUCTURAL_ONLY,
                format!("behavioural/structural coverage (marker: {marker:?}); no direct Python-vs-Rust output comparison recorded"),
            )
        } else if row
            .criteria
            .get("evidence_parity")
            .map(|c| c.status == "partial" || c.status == "not-recorded")
            .unwrap_or(false)
        {
            (
                CLASS_PARTIAL_LIMIT,
                format!(
                    "acceptance evidence_parity is {} and no explicit output comparison marker is recorded",
                    row.criteria
                        .get("evidence_parity")
                        .map(|c| c.status.as_str())
                        .unwrap_or("not-recorded")
                ),
            )
        } else {
            (
                CLASS_NOT_RECORDED,
                "no explicit parity comparison evidence recorded".to_string(),
            )
        };

        *class_counts.entry(parity_class.to_string()).or_insert(0) += 1;
        if parity_class == CLASS_PARTIAL_LIMIT {
            partial_limit_paths.push(row.path.clone());
        }
        if parity_class == CLASS_NOT_RECORDED {
            not_recorded_paths.push(row.path.clone());
        }
        if oracle.is_none() && is_test_like(&row.path) && row.status == "retired" {
            rust_only_test_paths.push(row.path.clone());
        }
        if let Some(oracle) = oracle {
            if !oracle.real_repo_replay {
                frozen_excluded.push(row.path.clone());
            } else if replay_totals.failed > 0 {
                frozen_failed_replay.push(row.path.clone());
            }
        }

        let ordering = gate_marker(&local_lower, ORDERING_MARKERS);
        let refusal = gate_marker(&local_lower, REFUSAL_MARKERS);
        let exit_code = gate_marker(&local_lower, EXIT_CODE_MARKERS);
        if ordering.get("recorded").and_then(Json::as_bool) == Some(true) {
            ordering_recorded += 1;
        }
        if refusal.get("recorded").and_then(Json::as_bool) == Some(true) {
            refusal_recorded += 1;
        }
        if exit_code.get("recorded").and_then(Json::as_bool) == Some(true) {
            exit_recorded += 1;
        }
        let fixture_evidence = local_lower.contains("fixture");
        if fixture_evidence {
            fixture_evidence_recorded += 1;
        }

        // Fixture/test/receipt references from recorded evidence only.
        let mut test_refs: BTreeSet<String> = BTreeSet::new();
        let mut fixture_refs: BTreeSet<String> = BTreeSet::new();
        for token in extract_path_tokens(&local_text) {
            if token.contains("fixtures/") {
                fixture_refs.insert(token);
            } else if token.starts_with("tests/") {
                test_refs.insert(token);
            }
        }
        for evidence in row_evidence_paths(row) {
            if evidence.starts_with("tests/") && evidence.ends_with(".rs") {
                test_refs.insert(evidence.clone());
            }
            if evidence.contains("fixtures/") || evidence.contains("/fixtures") {
                fixture_refs.insert(evidence);
            }
        }

        let evidence_paths = row_evidence_paths(row);
        let (
            bench_status,
            bench_workload,
            bench_python,
            bench_native,
            bench_ratio,
            bench_matched,
            bench_byte,
            bench_canonical,
        ) = if let Some(workload) = matching_workload(row, &workloads) {
            benchmark_rows += 1;
            let ratio = match (
                workload.python_warm_median_ms,
                workload.native_warm_median_ms,
            ) {
                (Some(py), Some(native)) if native > 0.0 => Some(round6(py / native)),
                _ => None,
            };
            (
                workload.status.to_string(),
                Some(workload.id.clone()),
                workload.python_warm_median_ms.map(Json::Num),
                workload.native_warm_median_ms.map(Json::Num),
                ratio.map(Json::Num),
                workload.matched,
                workload.byte_identical,
                workload
                    .canonical_decision_equal
                    .map(Json::Bool)
                    .unwrap_or(Json::Null),
            )
        } else {
            (
                "not-recorded".to_string(),
                None,
                None,
                None,
                None,
                false,
                false,
                Json::Null,
            )
        };
        let benchmark_json = Json::object([
            ("status", Json::Str(bench_status)),
            (
                "workload",
                bench_workload.map(Json::Str).unwrap_or(Json::Null),
            ),
            ("python_warm_median_ms", bench_python.unwrap_or(Json::Null)),
            ("native_warm_median_ms", bench_native.unwrap_or(Json::Null)),
            (
                "python_over_native_warm_median",
                bench_ratio.unwrap_or(Json::Null),
            ),
            ("matched", Json::Bool(bench_matched)),
            ("byte_identical", Json::Bool(bench_byte)),
            ("canonical_decision_equal", bench_canonical),
        ]);

        let mut obj = Json::object([
            ("path", Json::Str(row.path.clone())),
            ("status", Json::Str(row.status.clone())),
            ("retired", Json::Bool(row.status == "retired")),
            ("frozen_oracle", Json::Bool(row.frozen_oracle)),
            ("subsystem", Json::Str(row.subsystem.clone())),
            ("phase", Json::Str(row.phase.clone())),
            ("priority", Json::Str(row.priority.clone())),
            (
                "historical_sha256",
                historical
                    .and_then(|h| h.sha256.clone())
                    .map(Json::Str)
                    .unwrap_or(Json::Null),
            ),
            (
                "historical_bytes",
                historical
                    .and_then(|h| h.bytes)
                    .map(Json::UInt)
                    .unwrap_or(Json::Null),
            ),
            (
                "historical_lines",
                historical
                    .and_then(|h| h.lines)
                    .map(Json::UInt)
                    .unwrap_or(Json::Null),
            ),
            (
                "historical_category",
                Json::Str(historical.map(|h| h.category.clone()).unwrap_or_default()),
            ),
            (
                "historical_interface",
                Json::Str(historical.map(|h| h.interface.clone()).unwrap_or_default()),
            ),
            ("rust_owner", Json::Str(row.target_owner.clone())),
            (
                "rust_owner_paths",
                Json::Arr(
                    owner_path_list
                        .iter()
                        .map(|p| Json::Str(p.clone()))
                        .collect(),
                ),
            ),
            ("rust_owner_exists", Json::Bool(owner_exists)),
            (
                "receipt",
                row.receipt.clone().map(Json::Str).unwrap_or(Json::Null),
            ),
            ("receipt_exists", Json::Bool(receipt_exists)),
            ("retirement_state", Json::Str(row.retirement_state.clone())),
            (
                "related_tests",
                Json::Arr(
                    row.related_tests
                        .iter()
                        .map(|t| Json::Str(t.clone()))
                        .collect(),
                ),
            ),
            ("parity_class", Json::Str(parity_class.to_string())),
            ("parity_reason", Json::Str(parity_reason)),
            ("fixture_evidence_recorded", Json::Bool(fixture_evidence)),
            (
                "fixture_references",
                Json::Arr(fixture_refs.into_iter().map(Json::Str).collect()),
            ),
            (
                "test_references",
                Json::Arr(test_refs.into_iter().map(Json::Str).collect()),
            ),
            (
                "evidence_paths",
                Json::Arr(evidence_paths.into_iter().map(Json::Str).collect()),
            ),
            ("deterministic_ordering", ordering),
            ("refusal_class", refusal),
            ("exit_code", exit_code),
            ("frozen_oracle_parity", frozen_parity_json),
            ("benchmark", benchmark_json),
            ("acceptance_criteria", row_criteria_json(row)),
        ]);
        if let Json::Obj(map) = &mut obj {
            map.insert("notes".to_string(), Json::Str(row.notes.clone()));
        }
        let row_value = obj;
        row_json.push(row_value);
        matrix_subsystem_order.insert(row.subsystem.clone());
        matrix_phase_order.insert(row.phase.clone());
    }

    // Subsystem and phase summaries derived directly from emitted rows.
    for row in &row_json {
        let subsystem = row
            .get("subsystem")
            .and_then(Json::as_str)
            .unwrap_or("")
            .to_string();
        subsystem_map.entry(subsystem).or_default().push(row);
        let phase = row
            .get("phase")
            .and_then(Json::as_str)
            .unwrap_or("")
            .to_string();
        phase_map.entry(phase).or_default().push(row);
    }
    let summarize = |rows: &[&Json], key_name: &str, key_value: &str| -> Json {
        let files = rows.len() as u64;
        let ported = rows
            .iter()
            .filter(|r| r.get("status").and_then(Json::as_str) == Some("ported"))
            .count() as u64;
        let retired = rows
            .iter()
            .filter(|r| r.get("status").and_then(Json::as_str) == Some("retired"))
            .count() as u64;
        let pending = files.saturating_sub(ported + retired);
        let frozen = rows
            .iter()
            .filter(|r| r.get("frozen_oracle").and_then(Json::as_bool) == Some(true))
            .count() as u64;
        let mut classes = BTreeMap::new();
        for (id, _, _) in PARITY_CLASSES {
            classes.insert((*id).to_string(), 0u64);
        }
        for row in rows {
            let class = row
                .get("parity_class")
                .and_then(Json::as_str)
                .unwrap_or(CLASS_NOT_RECORDED);
            *classes.entry(class.to_string()).or_insert(0) += 1;
        }
        let class_json = Json::Obj(
            classes
                .into_iter()
                .map(|(k, v)| (k, Json::UInt(v)))
                .collect(),
        );
        let benchmark_matched = rows
            .iter()
            .filter(|r| {
                r.get("benchmark")
                    .and_then(|b| b.get("status"))
                    .and_then(Json::as_str)
                    != Some("not-recorded")
            })
            .count() as u64;
        let members = vec![
            (key_name.to_string(), Json::Str(key_value.to_string())),
            ("files".to_string(), Json::UInt(files)),
            ("ported".to_string(), Json::UInt(ported)),
            ("retired".to_string(), Json::UInt(retired)),
            ("pending".to_string(), Json::UInt(pending)),
            ("frozen_oracles".to_string(), Json::UInt(frozen)),
            (
                "benchmark_direct_workloads".to_string(),
                Json::UInt(benchmark_matched),
            ),
            ("parity_classes".to_string(), class_json),
        ];

        Json::Obj(members.into_iter().collect())
    };

    let subsystem_summary: Vec<Json> = matrix_subsystem_order
        .iter()
        .map(|subsystem| {
            let rows = subsystem_map
                .get(subsystem)
                .map(|v| v.as_slice())
                .unwrap_or(&[]);
            summarize(rows, "subsystem", subsystem)
        })
        .collect();
    let phase_summary: Vec<Json> = matrix_phase_order
        .iter()
        .map(|phase| {
            let rows = phase_map.get(phase).map(|v| v.as_slice()).unwrap_or(&[]);
            summarize(rows, "phase", phase)
        })
        .collect();

    // Subsystems without any byte-identical row.
    let mut subsystems_without_byte_identical = Vec::new();
    for subsystem in &matrix_subsystem_order {
        let count = subsystem_map
            .get(subsystem)
            .map(|rows| {
                rows.iter()
                    .filter(|r| {
                        r.get("parity_class").and_then(Json::as_str) == Some(CLASS_BYTE_IDENTICAL)
                    })
                    .count()
            })
            .unwrap_or(0);
        subsystem_byte_identical.insert(subsystem.clone(), count as u64);
        if count == 0 {
            subsystems_without_byte_identical.push(subsystem.clone());
        }
    }

    // Benchmark parity summary.
    let mut bench_items: Vec<Json> = Vec::new();
    let mut bench_matched = 0u64;
    let mut bench_byte_identical = 0u64;
    let mut bench_canonical = 0u64;
    let mut bench_mismatched = 0u64;
    for workload in &workloads {
        if workload.matched {
            bench_matched += 1;
        } else {
            bench_mismatched += 1;
        }
        if workload.byte_identical {
            bench_byte_identical += 1;
        }
        if workload.canonical_decision_equal == Some(true) {
            bench_canonical += 1;
        }
        let ratio = match (
            workload.python_warm_median_ms,
            workload.native_warm_median_ms,
        ) {
            (Some(py), Some(native)) if native > 0.0 => Some(round6(py / native)),
            _ => None,
        };
        bench_items.push(Json::object([
            ("id", Json::Str(workload.id.clone())),
            ("native_owner", Json::Str(workload.native_owner.clone())),
            ("native_binary", Json::Str(workload.native_binary.clone())),
            ("status", Json::Str(workload.status.to_string())),
            ("matched", Json::Bool(workload.matched)),
            ("byte_identical", Json::Bool(workload.byte_identical)),
            (
                "canonical_decision_equal",
                workload
                    .canonical_decision_equal
                    .map(Json::Bool)
                    .unwrap_or(Json::Null),
            ),
            (
                "python_warm_median_ms",
                workload
                    .python_warm_median_ms
                    .map(Json::Num)
                    .unwrap_or(Json::Null),
            ),
            (
                "native_warm_median_ms",
                workload
                    .native_warm_median_ms
                    .map(Json::Num)
                    .unwrap_or(Json::Null),
            ),
            (
                "python_over_native_warm_median",
                ratio.map(Json::Num).unwrap_or(Json::Null),
            ),
            (
                "iterations",
                workload.iterations.map(Json::UInt).unwrap_or(Json::Null),
            ),
        ]));
    }

    let class_counts_json = Json::Obj(
        class_counts
            .iter()
            .map(|(k, v)| (k.clone(), Json::UInt(*v)))
            .collect(),
    );
    let frozen_retained: Vec<String> = {
        let mut paths: Vec<String> = manifest.oracles.iter().map(|o| o.path.clone()).collect();
        paths.sort();
        paths
    };
    let frozen_real_replay: Vec<String> = manifest
        .oracles
        .iter()
        .filter(|o| o.real_repo_replay)
        .map(|o| o.path.clone())
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect();

    let rows_len = row_json.len() as u64;
    let class_total: u64 = class_counts.values().sum();
    if class_total != rows_len {
        return Err(format!(
            "parity class counts ({class_total}) do not cover rows ({rows_len})"
        ));
    }

    let generated_from = Json::object([
        ("inventory_path", Json::Str(INVENTORY_PATH.to_string())),
        (
            "inventory_sha256",
            Json::Str(
                sha256::hex_file(&root.join(INVENTORY_PATH))
                    .map_err(|err| format!("cannot hash inventory: {err}"))?,
            ),
        ),
        ("overrides_path", Json::Str(OVERRIDES_PATH.to_string())),
        (
            "overrides_sha256",
            Json::Str(
                sha256::hex_file(&root.join(OVERRIDES_PATH))
                    .map_err(|err| format!("cannot hash overrides: {err}"))?,
            ),
        ),
        (
            "acceptance_matrix_path",
            Json::Str(ACCEPTANCE_MATRIX_PATH.to_string()),
        ),
        (
            "acceptance_matrix_sha256",
            Json::Str(
                sha256::hex_file(&root.join(ACCEPTANCE_MATRIX_PATH))
                    .map_err(|err| format!("cannot hash acceptance matrix: {err}"))?,
            ),
        ),
        (
            "oracle_manifest_path",
            Json::Str(ORACLE_MANIFEST_PATH.to_string()),
        ),
        (
            "oracle_manifest_sha256",
            Json::Str(freeze.manifest_sha256.clone()),
        ),
        (
            "oracle_replay_report_path",
            Json::Str(ORACLE_REPLAY_REPORT_PATH.to_string()),
        ),
        ("oracle_replay_report_present", Json::Bool(replay.present)),
        (
            "oracle_replay_report_sha256",
            optional_sha(root, ORACLE_REPLAY_REPORT_PATH)
                .map(Json::Str)
                .unwrap_or(Json::Null),
        ),
        (
            "benchmark_report_path",
            Json::Str(BENCHMARK_REPORT_PATH.to_string()),
        ),
        ("benchmark_report_present", Json::Bool(benchmark_present)),
        (
            "benchmark_report_sha256",
            optional_sha(root, BENCHMARK_REPORT_PATH)
                .map(Json::Str)
                .unwrap_or(Json::Null),
        ),
        ("deletions_path", Json::Str(DELETIONS_PATH.to_string())),
        ("deletions_present", Json::Bool(deletions_present)),
        (
            "deletions_sha256",
            optional_sha(root, DELETIONS_PATH)
                .map(Json::Str)
                .unwrap_or(Json::Null),
        ),
    ]);

    let parity_classes_meta: Vec<Json> = PARITY_CLASSES
        .iter()
        .map(|(id, title, description)| {
            Json::object([
                ("id", Json::Str((*id).to_string())),
                ("title", Json::Str((*title).to_string())),
                ("description", Json::Str((*description).to_string())),
            ])
        })
        .collect();

    let status_counts = {
        let mut counts: BTreeMap<String, u64> = BTreeMap::new();
        for row in &row_json {
            let status = row
                .get("status")
                .and_then(Json::as_str)
                .unwrap_or("")
                .to_string();
            *counts.entry(status).or_insert(0) += 1;
        }
        counts
    };
    let ported_count = status_counts.get("ported").copied().unwrap_or(0);
    let retired_count = status_counts.get("retired").copied().unwrap_or(0);
    let pending_count = rows_len.saturating_sub(ported_count + retired_count);

    let benchmark_summary = Json::object([
        ("workloads", Json::UInt(workloads.len() as u64)),
        ("matched", Json::UInt(bench_matched)),
        ("byte_identical", Json::UInt(bench_byte_identical)),
        ("canonical_decision", Json::UInt(bench_canonical)),
        ("mismatched", Json::UInt(bench_mismatched)),
        ("rows_with_direct_workload", Json::UInt(benchmark_rows)),
    ]);

    let gaps = Json::object([
        (
            "subsystems_without_byte_identical_evidence",
            Json::Arr(
                subsystems_without_byte_identical
                    .iter()
                    .map(|s| Json::Str(s.clone()))
                    .collect(),
            ),
        ),
        (
            "rust_only_test_ports",
            Json::object([
                ("count", Json::UInt(rust_only_test_paths.len() as u64)),
                (
                    "paths",
                    Json::Arr(
                        rust_only_test_paths
                            .iter()
                            .map(|p| Json::Str(p.clone()))
                            .collect(),
                    ),
                ),
            ]),
        ),
        (
            "partial_or_recorded_limit",
            Json::object([
                ("count", Json::UInt(partial_limit_paths.len() as u64)),
                (
                    "paths",
                    Json::Arr(
                        partial_limit_paths
                            .iter()
                            .map(|p| Json::Str(p.clone()))
                            .collect(),
                    ),
                ),
            ]),
        ),
        (
            "not_recorded",
            Json::object([
                ("count", Json::UInt(not_recorded_paths.len() as u64)),
                (
                    "paths",
                    Json::Arr(
                        not_recorded_paths
                            .iter()
                            .map(|p| Json::Str(p.clone()))
                            .collect(),
                    ),
                ),
            ]),
        ),
        (
            "frozen_oracles_excluded_from_real_repo_replay",
            Json::Arr(
                frozen_excluded
                    .iter()
                    .map(|p| Json::Str(p.clone()))
                    .collect(),
            ),
        ),
        (
            "frozen_oracles_with_failed_replay",
            Json::Arr(
                frozen_failed_replay
                    .iter()
                    .map(|p| Json::Str(p.clone()))
                    .collect(),
            ),
        ),
        (
            "rows_without_benchmark_workload",
            Json::UInt(rows_len.saturating_sub(benchmark_rows)),
        ),
        (
            "non_frozen_rows_without_byte_identical_evidence",
            Json::UInt(
                row_json
                    .iter()
                    .filter(|r| {
                        r.get("frozen_oracle").and_then(Json::as_bool) != Some(true)
                            && r.get("parity_class").and_then(Json::as_str)
                                != Some(CLASS_BYTE_IDENTICAL)
                    })
                    .count() as u64,
            ),
        ),
        (
            "rust_only_test_port_count_summary",
            Json::UInt(rust_only_test_paths.len() as u64),
        ),
        (
            "missing_target_rust_owner",
            Json::object([
                ("count", Json::UInt(missing_target_owner_paths.len() as u64)),
                (
                    "paths",
                    Json::Arr(
                        missing_target_owner_paths
                            .iter()
                            .map(|p| Json::Str(p.clone()))
                            .collect(),
                    ),
                ),
            ]),
        ),
    ]);

    let frozen_oracle_parity = Json::object([
        ("manifest_path", Json::Str(ORACLE_MANIFEST_PATH.to_string())),
        ("manifest_sha256", Json::Str(freeze.manifest_sha256.clone())),
        ("oracle_count", Json::UInt(frozen_retained.len() as u64)),
        ("verified_freeze", Json::Bool(true)),
        (
            "retained",
            Json::Arr(
                frozen_retained
                    .iter()
                    .map(|p| Json::Str(p.clone()))
                    .collect(),
            ),
        ),
        (
            "real_repo_replay_oracles",
            Json::Arr(
                frozen_real_replay
                    .iter()
                    .map(|p| Json::Str(p.clone()))
                    .collect(),
            ),
        ),
        (
            "excluded_from_real_repo_replay",
            Json::Arr(
                frozen_excluded
                    .iter()
                    .map(|p| Json::Str(p.clone()))
                    .collect(),
            ),
        ),
        (
            "replay_report_path",
            Json::Str(ORACLE_REPLAY_REPORT_PATH.to_string()),
        ),
        ("replay_report_present", Json::Bool(replay.present)),
        (
            "replay_report_sha256",
            optional_sha(root, ORACLE_REPLAY_REPORT_PATH)
                .map(Json::Str)
                .unwrap_or(Json::Null),
        ),
        (
            "replay_summary",
            Json::object([
                ("cases_total", Json::UInt(replay.summary.cases)),
                ("cases_passed", Json::UInt(replay.summary.passed)),
                ("cases_failed", Json::UInt(replay.summary.failed)),
                (
                    "byte_identical_cases",
                    Json::UInt(replay.summary.byte_identical),
                ),
                (
                    "decision_canonical_cases",
                    Json::UInt(replay.summary.decision_canonical),
                ),
            ]),
        ),
        (
            "receipt",
            Json::Str(if root.join(ORACLE_REPLAY_RECEIPT_PATH).is_file() {
                ORACLE_REPLAY_RECEIPT_PATH.to_string()
            } else {
                String::new()
            }),
        ),
    ]);

    let benchmark_parity = Json::object([
        ("report_path", Json::Str(BENCHMARK_REPORT_PATH.to_string())),
        ("report_present", Json::Bool(benchmark_present)),
        (
            "report_sha256",
            optional_sha(root, BENCHMARK_REPORT_PATH)
                .map(Json::Str)
                .unwrap_or(Json::Null),
        ),
        ("summary", benchmark_summary),
        ("workloads", Json::Arr(bench_items)),
        ("excluded", Json::Arr(excluded)),
    ]);

    let counts = Json::object([
        ("inventory_files", Json::UInt(rows_len)),
        ("acceptance_rows", Json::UInt(rows_len)),
        ("ported", Json::UInt(ported_count)),
        ("retired", Json::UInt(retired_count)),
        ("pending", Json::UInt(pending_count)),
        ("frozen_oracles", Json::UInt(frozen_retained.len() as u64)),
        ("deletion_ledger_entries", Json::UInt(deletion_count)),
        ("parity_class_counts", class_counts_json),
        (
            "subsystems",
            Json::UInt(matrix_subsystem_order.len() as u64),
        ),
        ("phases", Json::UInt(matrix_phase_order.len() as u64)),
        (
            "deterministic_ordering_recorded",
            Json::UInt(ordering_recorded),
        ),
        ("refusal_class_recorded", Json::UInt(refusal_recorded)),
        ("exit_code_recorded", Json::UInt(exit_recorded)),
        (
            "fixture_evidence_recorded",
            Json::UInt(fixture_evidence_recorded),
        ),
        ("rows_with_benchmark_workload", Json::UInt(benchmark_rows)),
        (
            "rows_without_byte_identical_evidence",
            Json::UInt(
                row_json
                    .iter()
                    .filter(|r| {
                        r.get("parity_class").and_then(Json::as_str) != Some(CLASS_BYTE_IDENTICAL)
                    })
                    .count() as u64,
            ),
        ),
    ]);

    let methodology = "Deterministic native Rust generator. Inputs are the committed inventory, overrides, freshness-checked acceptance matrix, per-port receipts, acceptance-matrix test references, frozen oracle manifest and replay report, deletion ledger and T11.132.7 benchmark report. Parity classes are classified from recorded notes/receipt lines only; a recorded limit, normalisation, stale prototype expectation or excluded replay is never promoted to byte-identical. No Python is invoked.";
    let doc = Json::object([
        ("schema", Json::Str(SCHEMA.to_string())),
        ("task", Json::Str(TASK.to_string())),
        (
            "title",
            Json::Str("Native-derived Rust port parity matrix (T11.131.9)".to_string()),
        ),
        ("methodology", Json::Str(methodology.to_string())),
        ("generated_from", generated_from),
        ("parity_classes", Json::Arr(parity_classes_meta)),
        ("counts", counts),
        ("subsystem_summary", Json::Arr(subsystem_summary)),
        ("phase_summary", Json::Arr(phase_summary)),
        ("benchmark_parity", benchmark_parity),
        ("frozen_oracle_parity", frozen_oracle_parity),
        ("gaps", gaps),
        ("rows", Json::Arr(row_json)),
    ]);
    Ok(doc)
}

pub fn render_json(doc: &Json) -> String {
    let mut text = json::encode_pretty(doc, 2);
    text.push('\n');
    text
}

fn md_class_header(out: &mut String, key: &str) {
    out.push_str(&format!("| {key} | files | ported | retired | pending | frozen | byte-identical | canonical-normalised | timing-normalised | display/normalised | fixture-match | structural-only | frozen-oracle-replay | partial/limit | not-recorded | benchmark workloads |\n"));
    out.push_str(
        "|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|\n",
    );
}

fn md_class_row(out: &mut String, item: &Json, key: &str) {
    let g = |field: &str| item.get(field).and_then(Json::as_u64).unwrap_or(0);
    let class = |id: &str| {
        item.get("parity_classes")
            .and_then(|c| c.get(id))
            .and_then(Json::as_u64)
            .unwrap_or(0)
    };
    out.push_str(&format!(
        "| {} | {} | {} | {} | {} | {} | {} | {} | {} | {} | {} | {} | {} | {} | {} | {} |\n",
        item.get(key).and_then(Json::as_str).unwrap_or(""),
        g("files"),
        g("ported"),
        g("retired"),
        g("pending"),
        g("frozen_oracles"),
        class(CLASS_BYTE_IDENTICAL),
        class(CLASS_CANONICAL_NORMALISED),
        class(CLASS_TIMING_NORMALISED),
        class(CLASS_DISPLAY_NORMALISED),
        class(CLASS_FIXTURE_MATCH),
        class(CLASS_STRUCTURAL_ONLY),
        class(CLASS_FROZEN_ORACLE_REPLAY),
        class(CLASS_PARTIAL_LIMIT),
        class(CLASS_NOT_RECORDED),
        g("benchmark_direct_workloads")
    ));
}

pub fn render_markdown(doc: &Json) -> String {
    let mut out = String::new();
    out.push_str("# Rust port parity matrix (T11.131.9)\n\n");
    out.push_str(
        "Generated deterministically by `port_parity --write` from committed port evidence only ",
    );
    out.push_str("(inventory, overrides, freshness-checked acceptance matrix, receipts, tests, frozen oracle ");
    out.push_str("manifest/replay report, deletion ledger and T11.132.7 benchmark report). Do not edit by hand: ");
    out.push_str("`port_parity --check` fails when stale. No Python is invoked at runtime.\n\n");

    let counts = doc.get("counts");
    let top = |key: &str| -> u64 {
        counts
            .and_then(|c| c.get(key))
            .and_then(Json::as_u64)
            .unwrap_or(0)
    };
    out.push_str("## Summary\n\n");
    out.push_str(&format!(
        "- Inventory/acceptance rows: {}; ported: {}; retired: {}; pending: {}\n",
        top("inventory_files"),
        top("ported"),
        top("retired"),
        top("pending")
    ));
    out.push_str(&format!(
        "- Frozen oracle references retained: {}; deletion-ledger entries: {}\n",
        top("frozen_oracles"),
        top("deletion_ledger_entries")
    ));
    out.push_str(&format!(
        "- Subsystems: {}; phases: {}\n",
        top("subsystems"),
        top("phases")
    ));
    out.push_str(&format!(
        "- Recorded evidence markers: deterministic-ordering={} refusal-class={} exit-code={} fixture={}\n",
        top("deterministic_ordering_recorded"),
        top("refusal_class_recorded"),
        top("exit_code_recorded"),
        top("fixture_evidence_recorded")
    ));
    out.push_str(&format!(
        "- Rows with a direct T11.132.7 benchmark workload: {}; without byte-identical evidence: {}\n\n",
        top("rows_with_benchmark_workload"),
        top("rows_without_byte_identical_evidence")
    ));

    out.push_str("### Parity class counts\n\n| class | rows |\n|---|---:|\n");
    if let Some(classes) = counts
        .and_then(|c| c.get("parity_class_counts"))
        .and_then(Json::as_obj)
    {
        for (class, value) in classes {
            out.push_str(&format!(
                "| `{class}` | {} |\n",
                value.as_u64().unwrap_or(0)
            ));
        }
    }
    out.push_str("\n### Parity class definitions\n\n| class | meaning |\n|---|---|\n");
    if let Some(items) = doc.get("parity_classes").and_then(Json::as_array) {
        for item in items {
            out.push_str(&format!(
                "| `{}` | {} |\n",
                item.get("id").and_then(Json::as_str).unwrap_or(""),
                item.get("description").and_then(Json::as_str).unwrap_or("")
            ));
        }
    }

    if let Some(items) = doc.get("subsystem_summary").and_then(Json::as_array) {
        out.push_str("\n## Parity by subsystem\n\n");
        md_class_header(&mut out, "subsystem");
        for item in items {
            md_class_row(&mut out, item, "subsystem");
        }
    }
    if let Some(items) = doc.get("phase_summary").and_then(Json::as_array) {
        out.push_str("\n## Parity by port phase\n\n");
        md_class_header(&mut out, "phase");
        for item in items {
            md_class_row(&mut out, item, "phase");
        }
    }

    if let Some(bench) = doc.get("benchmark_parity") {
        out.push_str("\n## Benchmark parity (T11.132.7 evidence)\n\n");
        out.push_str(&format!(
            "- Report: `{}` (present={})\n",
            bench
                .get("report_path")
                .and_then(Json::as_str)
                .unwrap_or(""),
            bench
                .get("report_present")
                .and_then(Json::as_bool)
                .unwrap_or(false)
        ));
        if let Some(summary) = bench.get("summary") {
            let b = |key: &str| summary.get(key).and_then(Json::as_u64).unwrap_or(0);
            out.push_str(&format!(
                "- Workloads: {}; matched: {}; byte-identical: {}; canonical-decision: {}; mismatched: {}\n\n",
                b("workloads"),
                b("matched"),
                b("byte_identical"),
                b("canonical_decision"),
                b("mismatched")
            ));
        }
        out.push_str("| workload | status | Python warm median ms | Native warm median ms | Python/Native |\n|---|---|---:|---:|---:|\n");
        if let Some(items) = bench.get("workloads").and_then(Json::as_array) {
            for item in items {
                let fmt_num = |key: &str| -> String {
                    item.get(key)
                        .and_then(Json::as_f64)
                        .map(|v| format!("{v:.3}"))
                        .unwrap_or_else(|| "-".to_string())
                };
                out.push_str(&format!(
                    "| `{}` | {} | {} | {} | {} |\n",
                    item.get("id").and_then(Json::as_str).unwrap_or(""),
                    item.get("status").and_then(Json::as_str).unwrap_or(""),
                    fmt_num("python_warm_median_ms"),
                    fmt_num("native_warm_median_ms"),
                    fmt_num("python_over_native_warm_median")
                ));
            }
        }
        if let Some(excluded) = bench.get("excluded").and_then(Json::as_array) {
            if !excluded.is_empty() {
                out.push_str("\nExcluded workloads:\n\n");
                for item in excluded {
                    out.push_str(&format!(
                        "- `{}`: {}\n",
                        item.get("id").and_then(Json::as_str).unwrap_or(""),
                        item.get("reason").and_then(Json::as_str).unwrap_or("")
                    ));
                }
            }
        }
    }

    if let Some(frozen) = doc.get("frozen_oracle_parity") {
        out.push_str("\n## Frozen oracle parity\n\n");
        out.push_str(&format!(
            "- Manifest: `{}` (sha256 `{}`), retained: {}, verified freeze: {}\n",
            frozen
                .get("manifest_path")
                .and_then(Json::as_str)
                .unwrap_or(""),
            frozen
                .get("manifest_sha256")
                .and_then(Json::as_str)
                .unwrap_or(""),
            frozen
                .get("oracle_count")
                .and_then(Json::as_u64)
                .unwrap_or(0),
            frozen
                .get("verified_freeze")
                .and_then(Json::as_bool)
                .unwrap_or(false)
        ));
        if let Some(summary) = frozen.get("replay_summary") {
            out.push_str(&format!(
                "- Replay report `{}` (present={}): cases={} passed={} failed={} byte-identical={} canonical-decision={}\n\n",
                frozen.get("replay_report_path").and_then(Json::as_str).unwrap_or(""),
                frozen.get("replay_report_present").and_then(Json::as_bool).unwrap_or(false),
                summary.get("cases_total").and_then(Json::as_u64).unwrap_or(0),
                summary.get("cases_passed").and_then(Json::as_u64).unwrap_or(0),
                summary.get("cases_failed").and_then(Json::as_u64).unwrap_or(0),
                summary.get("byte_identical_cases").and_then(Json::as_u64).unwrap_or(0),
                summary.get("decision_canonical_cases").and_then(Json::as_u64).unwrap_or(0)
            ));
        }
        if let Some(items) = frozen
            .get("excluded_from_real_repo_replay")
            .and_then(Json::as_array)
        {
            if !items.is_empty() {
                out.push_str("Excluded from real-repository replay (reads answer text):\n\n");
                for item in items {
                    out.push_str(&format!("- `{}`\n", item.as_str().unwrap_or("")));
                }
                out.push('\n');
            }
        }
    }

    if let Some(gaps) = doc.get("gaps") {
        out.push_str("## Honest gaps\n\n");
        let list = |key: &str| -> Vec<String> {
            gaps.get(key)
                .and_then(Json::as_array)
                .map(|items| {
                    items
                        .iter()
                        .filter_map(Json::as_str)
                        .map(|s| s.to_string())
                        .collect()
                })
                .unwrap_or_default()
        };
        let without = list("subsystems_without_byte_identical_evidence");
        out.push_str(&format!(
            "- Subsystems without byte-identical evidence ({}): {}\n",
            without.len(),
            if without.is_empty() {
                "none".to_string()
            } else {
                without
                    .iter()
                    .map(|s| format!("`{s}`"))
                    .collect::<Vec<_>>()
                    .join(", ")
            }
        ));
        let rust_only = gaps
            .get("rust_only_test_ports")
            .and_then(|v| v.get("count"))
            .and_then(Json::as_u64)
            .unwrap_or(0);
        out.push_str(&format!(
            "- Rust-only test ports for retired Python: {} (paths in JSON)\n",
            rust_only
        ));
        for (label, key) in [
            ("Partial/recorded-limit rows", "partial_or_recorded_limit"),
            ("Not-recorded rows", "not_recorded"),
        ] {
            let count = gaps
                .get(key)
                .and_then(|v| v.get("count"))
                .and_then(Json::as_u64)
                .unwrap_or(0);
            out.push_str(&format!("- {label}: {count} (paths in JSON)\n"));
        }
        let missing_owner = gaps
            .get("missing_target_rust_owner")
            .and_then(|v| v.get("count"))
            .and_then(Json::as_u64)
            .unwrap_or(0);
        out.push_str(&format!(
            "- Rows whose recorded target Rust owner path is missing: {missing_owner} (paths in JSON)\n"
        ));
        let frozen_ex = list("frozen_oracles_excluded_from_real_repo_replay");
        out.push_str(&format!(
            "- Frozen oracles excluded from real-repository replay ({}): {}\n",
            frozen_ex.len(),
            if frozen_ex.is_empty() {
                "none".to_string()
            } else {
                frozen_ex
                    .iter()
                    .map(|p| format!("`{p}`"))
                    .collect::<Vec<_>>()
                    .join(", ")
            }
        ));
        let frozen_failed = list("frozen_oracles_with_failed_replay");
        out.push_str(&format!(
            "- Frozen oracles with failed replay cases ({}): {}\n",
            frozen_failed.len(),
            if frozen_failed.is_empty() {
                "none".to_string()
            } else {
                frozen_failed
                    .iter()
                    .map(|p| format!("`{p}`"))
                    .collect::<Vec<_>>()
                    .join(", ")
            }
        ));
        let no_bench = gaps
            .get("rows_without_benchmark_workload")
            .and_then(Json::as_u64)
            .unwrap_or(0);
        out.push_str(&format!(
            "- Rows without a direct T11.132.7 benchmark workload: {no_bench}\n\n"
        ));
    }

    if let Some(rows) = doc.get("rows").and_then(Json::as_array) {
        out.push_str("## Per-row parity matrix\n\n");
        out.push_str("| path | state | subsystem | phase | parity class | ordering | refusal | exit | benchmark | rust owner |\n");
        out.push_str("|---|---|---|---|---|---|---|---|---|---|\n");
        for row in rows {
            let gate = |field: &str| -> &'static str {
                if row
                    .get(field)
                    .and_then(|g| g.get("recorded"))
                    .and_then(Json::as_bool)
                    == Some(true)
                {
                    "yes"
                } else {
                    "-"
                }
            };
            let bench = row
                .get("benchmark")
                .and_then(|b| b.get("status"))
                .and_then(Json::as_str)
                .unwrap_or("-");
            out.push_str(&format!(
                "| `{}` | {} | `{}` | {} | `{}` | {} | {} | {} | {} | `{}` |\n",
                row.get("path").and_then(Json::as_str).unwrap_or(""),
                row.get("retirement_state")
                    .and_then(Json::as_str)
                    .unwrap_or(""),
                row.get("subsystem").and_then(Json::as_str).unwrap_or(""),
                row.get("phase").and_then(Json::as_str).unwrap_or(""),
                row.get("parity_class").and_then(Json::as_str).unwrap_or(""),
                gate("deterministic_ordering"),
                gate("refusal_class"),
                gate("exit_code"),
                bench,
                row.get("rust_owner").and_then(Json::as_str).unwrap_or("")
            ));
        }
        out.push('\n');
    }
    out.push_str("Per-row reasons, evidence paths, fixture/test/receipt references, gate markers, acceptance criteria and benchmark fields are recorded in `research/receipts/t11_131_9-parity-matrix.json`.\n");

    out
}

pub struct WriteOutcome {
    pub rows: u64,
    pub byte_identical: u64,
    pub json_bytes: u64,
    pub markdown_bytes: u64,
}

fn counts_of(doc: &Json) -> (u64, u64) {
    let rows = doc
        .get("counts")
        .and_then(|c| c.get("acceptance_rows"))
        .and_then(Json::as_u64)
        .unwrap_or(0);
    let byte_identical = doc
        .get("counts")
        .and_then(|c| c.get("parity_class_counts"))
        .and_then(|c| c.get(CLASS_BYTE_IDENTICAL))
        .and_then(Json::as_u64)
        .unwrap_or(0);
    (rows, byte_identical)
}

pub fn write_matrix(root: &Path) -> Result<WriteOutcome, Vec<String>> {
    let doc = analyze(root).map_err(|err| vec![err])?;
    let json_text = render_json(&doc);
    let md_text = render_markdown(&doc);
    let json_path = root.join(MATRIX_JSON_PATH);
    let md_path = root.join(MATRIX_MD_PATH);
    if let Some(parent) = json_path.parent() {
        fs::create_dir_all(parent).map_err(|err| vec![format!("{}: {err}", parent.display())])?;
    }
    if let Some(parent) = md_path.parent() {
        fs::create_dir_all(parent).map_err(|err| vec![format!("{}: {err}", parent.display())])?;
    }
    fs::write(&json_path, json_text.as_bytes())
        .map_err(|err| vec![format!("{}: {err}", json_path.display())])?;
    fs::write(&md_path, md_text.as_bytes())
        .map_err(|err| vec![format!("{}: {err}", md_path.display())])?;
    let (rows, byte_identical) = counts_of(&doc);
    Ok(WriteOutcome {
        rows,
        byte_identical,
        json_bytes: json_text.len() as u64,
        markdown_bytes: md_text.len() as u64,
    })
}

pub struct CheckResult {
    pub ok: bool,
    pub rows: u64,
    pub byte_identical: u64,
    pub json_bytes: u64,
    pub markdown_bytes: u64,
    pub problems: Vec<String>,
}

impl CheckResult {
    pub fn summary(&self) -> String {
        if self.ok {
            format!(
                "PORT_PARITY_CHECK_OK rows={} byte_identical={} json_bytes={} markdown_bytes={}",
                self.rows, self.byte_identical, self.json_bytes, self.markdown_bytes
            )
        } else {
            format!(
                "PORT_PARITY_CHECK_FAIL rows={} byte_identical={} problems={} json_bytes={} markdown_bytes={}",
                self.rows,
                self.byte_identical,
                self.problems.len(),
                self.json_bytes,
                self.markdown_bytes
            )
        }
    }
}

pub fn check_matrix(root: &Path) -> CheckResult {
    let mut problems = Vec::new();
    let doc = match analyze(root) {
        Ok(doc) => doc,
        Err(err) => {
            return CheckResult {
                ok: false,
                rows: 0,
                byte_identical: 0,
                json_bytes: 0,
                markdown_bytes: 0,
                problems: vec![err],
            };
        }
    };
    let json_text = render_json(&doc);
    let md_text = render_markdown(&doc);
    let json_path = root.join(MATRIX_JSON_PATH);
    let md_path = root.join(MATRIX_MD_PATH);
    match fs::read(&json_path) {
        Ok(bytes) if bytes == json_text.as_bytes() => {}
        Ok(_) => problems.push(format!(
            "stale-or-differs {}: regenerated bytes differ from committed file",
            MATRIX_JSON_PATH
        )),
        Err(err) => problems.push(format!("missing-or-unreadable {MATRIX_JSON_PATH}: {err}")),
    }
    match fs::read(&md_path) {
        Ok(bytes) if bytes == md_text.as_bytes() => {}
        Ok(_) => problems.push(format!(
            "stale-or-differs {}: regenerated bytes differ from committed file",
            MATRIX_MD_PATH
        )),
        Err(err) => problems.push(format!("missing-or-unreadable {MATRIX_MD_PATH}: {err}")),
    }
    if let Err(err) = json::parse(json_text.as_bytes()) {
        problems.push(format!("generated JSON failed round-trip: {err}"));
    }
    let (rows, byte_identical) = counts_of(&doc);
    CheckResult {
        ok: problems.is_empty(),
        rows,
        byte_identical,
        json_bytes: json_text.len() as u64,
        markdown_bytes: md_text.len() as u64,
        problems,
    }
}

const USAGE: &str = "usage: port_parity [--root <dir>] [--write | --check | --json]";

pub fn run_cli(args: &[String]) -> i32 {
    let mut root = PathBuf::from(".");
    let mut mode: Option<&str> = None;
    let mut i = 0usize;
    while i < args.len() {
        match args[i].as_str() {
            "--root" => {
                i += 1;
                if i >= args.len() {
                    eprintln!("port_parity: --root requires a directory");
                    return 2;
                }
                root = PathBuf::from(&args[i]);
            }
            "--write" => {
                if mode.is_some() {
                    eprintln!("port_parity: choose one of --write, --check, --json");
                    return 2;
                }
                mode = Some("write");
            }
            "--check" => {
                if mode.is_some() {
                    eprintln!("port_parity: choose one of --write, --check, --json");
                    return 2;
                }
                mode = Some("check");
            }
            "--json" => {
                if mode.is_some() {
                    eprintln!("port_parity: choose one of --write, --check, --json");
                    return 2;
                }
                mode = Some("json");
            }
            "-h" | "--help" => {
                println!("{USAGE}");
                return 0;
            }
            other => {
                eprintln!("port_parity: unknown argument {other}");
                eprintln!("{USAGE}");
                return 2;
            }
        }
        i += 1;
    }
    if !root.is_dir() {
        eprintln!("port_parity: root is not a directory: {}", root.display());
        return 1;
    }
    match mode.unwrap_or("check") {
        "write" => match write_matrix(&root) {
            Ok(outcome) => {
                println!(
                    "PORT_PARITY_WRITE_OK rows={} byte_identical={} json_bytes={} markdown_bytes={}",
                    outcome.rows,
                    outcome.byte_identical,
                    outcome.json_bytes,
                    outcome.markdown_bytes
                );
                println!(
                    "wrote {} and {}",
                    root.join(MATRIX_JSON_PATH).display(),
                    root.join(MATRIX_MD_PATH).display()
                );
                0
            }
            Err(problems) => {
                for problem in problems {
                    eprintln!("PORT_PARITY_ERROR {problem}");
                }
                1
            }
        },
        "json" => match analyze(&root) {
            Ok(doc) => {
                print!("{}", render_json(&doc));
                0
            }
            Err(err) => {
                eprintln!("PORT_PARITY_ERROR {err}");
                1
            }
        },
        _ => {
            let result = check_matrix(&root);
            if result.ok {
                println!("{}", result.summary());
                0
            } else {
                for problem in &result.problems {
                    eprintln!("PORT_PARITY_ERROR {problem}");
                }
                eprintln!("{}", result.summary());
                1
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn marker_classification_is_conservative() {
        assert_eq!(
            byte_marker("recorded fixture matches byte-for-byte"),
            Some("byte-for-byte")
        );
        assert_eq!(
            time_normalisation_marker("matches after normalising timestamps"),
            Some("timestamp")
        );
        assert!(display_normalisation_marker("matches after normalising path fields").is_some());
        assert!(display_normalisation_marker("mode normalisation only").is_none());
        assert_eq!(
            canonical_marker("compared order-insensitively"),
            Some("order-insensitive")
        );
        assert!(limit_marker("honest boundary: not exercised").is_some());
        assert!(limit_marker("no Python runtime").is_none());
    }

    #[test]
    fn path_token_extraction_finds_fixtures_and_tests() {
        let tokens = extract_path_tokens(
            "fixture tests/fixtures/t11_131_7e/out.json and test tests/t11_131_7e_x.rs.",
        );
        assert!(tokens.contains(&"tests/fixtures/t11_131_7e/out.json".to_string()));
        assert!(tokens.contains(&"tests/t11_131_7e_x.rs".to_string()));
    }

    #[test]
    fn round6_is_stable() {
        assert_eq!(round6(1.648148148), 1.648148);
        assert_eq!(round6(2.0), 2.0);
    }
}

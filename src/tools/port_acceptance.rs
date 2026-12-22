//! Migration acceptance and retirement model (T11.132.4). **Not on the
//! verdict path.**
//!
//! Reads the committed Rust port inventory, overrides, receipts, the frozen
//! oracle manifest and the Rust tests, then emits a deterministic per-module
//! acceptance matrix with the six acceptance criteria:
//!
//! 1. behavioural parity (meaningful assertions),
//! 2. adversarial parity (malformed, boundary and negative cases),
//! 3. evidence parity (authoritative outputs and verdicts),
//! 4. runtime independence (no silent Python or environment dependency),
//! 5. measured improvement (distribution, overhead, maintainability),
//! 6. retirement state.
//!
//! Criteria are marked `met`, `partial` or `not-recorded` from recorded
//! evidence only. Nothing is inferred from "it should work"; when a receipt
//! notes a limit, a deferred path or a missing test, the affected criterion is
//! at most `partial`. Frozen reference oracles are retained permanently and
//! are never listed as ready for retirement.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

use crate::tools::json::{self, Json};
use crate::tools::oracle_parity::{load_manifest, verify_freeze, MANIFEST_REL};
use crate::tools::python_runtime_gate;
use crate::tools::sha256;

pub const SCHEMA: &str = "tekmerion.port-acceptance/1";
pub const TASK: &str = "T11.132.4";
pub const MATRIX_JSON_PATH: &str = "research/rust-port-acceptance-matrix.json";
pub const MATRIX_MD_PATH: &str = "research/rust-port-acceptance-matrix.md";
pub const INVENTORY_PATH: &str = "research/rust-port-inventory.json";
pub const OVERRIDES_PATH: &str = "research/rust-port-inventory.overrides.json";
pub const DELETIONS_PATH: &str = "research/rust-port-deletions.json";
pub const BENCHMARK_REPORT_PATH: &str = "research/receipts/t11_132_7-consolidated-benchmark.json";

pub const STATUS_MET: &str = "met";
pub const STATUS_PARTIAL: &str = "partial";
pub const STATUS_NOT_RECORDED: &str = "not-recorded";

pub const RETIRE_READY: &str = "ready-for-retirement-after-acceptance";
pub const RETIRE_FROZEN: &str = "frozen-oracle-retained";
pub const RETIRE_RETIRED: &str = "retired-in-deletion-ledger";
pub const RETIRE_PENDING_TEST: &str = "blocked-pending-python-test";
pub const RETIRE_PENDING_RELATED: &str = "blocked-pending-python-tests";
pub const RETIRE_ACCEPTANCE_GAP: &str = "blocked-pending-acceptance";

pub const CRITERIA: &[(&str, &str, &str)] = &[
    (
        "behavioural_parity",
        "Behavioural parity",
        "meaningful assertions on the ported module's normal behaviour",
    ),
    (
        "adversarial_parity",
        "Adversarial parity",
        "malformed, boundary and negative cases exercised against the native module",
    ),
    (
        "evidence_parity",
        "Evidence parity",
        "authoritative outputs and verdicts compared with recorded evidence",
    ),
    (
        "runtime_independence",
        "Runtime independence",
        "no silent Python invocation or environment dependency in the native runtime",
    ),
    (
        "measured_improvement",
        "Measured improvement",
        "measured distribution/overhead/maintainability improvement",
    ),
    (
        "retirement_state",
        "Retirement state",
        "the superseded implementation has a recorded retirement state",
    ),
];

const LIMIT_MARKERS: &[&str] = &[
    "not reachable",
    "not exercised",
    "not run in bounded",
    "was not run",
    "were not run",
    "not claim",
    "does not claim",
    "not implemented",
    "unported",
    "not yet",
    "skipped",
    "honest gap",
    "honest boundary",
    "honest prototype",
    "not available",
    "not complete",
    "not applied",
    "deliberately not exercised",
    "not built in this batch",
    "not run against the real",
    "not tested",
    "no real sweep",
    "no kernel/proof",
    "normalized",
    "normalised",
    "next step",
    "only to temp fixture",
];

const PARITY_MARKERS: &[&str] = &[
    "match",
    "parity",
    "byte-identical",
    "byte-for-byte",
    "covers",
    "fixture",
    "tested",
    "tests",
    "agree",
    "verified",
    "deterministic",
];

const OUTPUT_MARKERS: &[&str] = &[
    "byte-identical",
    "byte-for-byte",
    "match",
    "parity",
    "sha256",
    "verdict",
    "canonical",
    "agreement",
    "replay",
    "digest",
    "recorded fixture",
    "stdout",
    "outputs",
];

const NEGATIVE_MARKERS: &[&str] = &[
    "refus",
    "malformed",
    "negative",
    "boundary",
    "tamper",
    "mismatch",
    "adversarial",
    "reject",
    "missing-input",
    "missing input",
    "invalid",
    "error path",
    "error exit",
    "bad-arg",
    "bad arg",
    "usage",
    "fail-closed",
    "fails closed",
    "corrupt",
    "oversize",
    "forbidden",
    "denied",
    "stale",
    "drift",
    "wrong",
    "tampered",
];

#[derive(Clone, Debug)]
struct InventoryRow {
    path: String,
    status: String,
    subsystem: String,
    phase: String,
    priority: String,
    target_owner: String,
    receipt: Option<String>,
    notes: String,
    related_tests: Vec<String>,
}

#[derive(Clone, Debug)]
struct OverrideRow {
    status: String,
    receipt: Option<String>,
    notes: String,
}

#[derive(Clone, Debug)]
struct OracleRow {
    role: String,
    real_repo_replay: bool,
    support_module: bool,
}

struct TestSource {
    rel: String,
    text: String,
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

struct CriterionResult {
    status: &'static str,
    reason: String,
    evidence: Vec<String>,
}

impl CriterionResult {
    fn new(status: &'static str, reason: impl Into<String>, evidence: Vec<String>) -> Self {
        let mut evidence = evidence;
        evidence.sort();
        evidence.dedup();
        CriterionResult {
            status,
            reason: reason.into(),
            evidence,
        }
    }

    fn to_json(&self) -> Json {
        Json::object([
            ("status", Json::Str(self.status.to_string())),
            ("reason", Json::Str(self.reason.clone())),
            (
                "evidence",
                Json::Arr(self.evidence.iter().map(|p| Json::Str(p.clone())).collect()),
            ),
        ])
    }
}

struct RowResult {
    row: InventoryRow,
    frozen_oracle: bool,
    retirement_state: &'static str,
    criteria: BTreeMap<String, CriterionResult>,
}

fn read_json(root: &Path, rel: &str) -> Result<Json, String> {
    let path = root.join(rel);
    let bytes = fs::read(&path).map_err(|err| format!("cannot read {rel}: {err}"))?;
    json::parse(&bytes).map_err(|err| format!("cannot parse {rel}: {err}"))
}

fn parse_inventory(root: &Path) -> Result<Vec<InventoryRow>, String> {
    let doc = read_json(root, INVENTORY_PATH)?;
    let schema = doc
        .get("schema")
        .and_then(Json::as_str)
        .ok_or_else(|| "inventory missing schema".to_string())?;
    if schema != "tekmerion.rust-port-inventory/1" {
        return Err(format!("unexpected inventory schema {schema:?}"));
    }
    let files = doc
        .get("files")
        .and_then(Json::as_array)
        .ok_or_else(|| "inventory files array missing".to_string())?;
    let mut rows: BTreeMap<String, InventoryRow> = BTreeMap::new();
    for (index, item) in files.iter().enumerate() {
        let path = item
            .get("path")
            .and_then(Json::as_str)
            .ok_or_else(|| format!("inventory file[{index}] missing path"))?
            .to_string();
        let status = item
            .get("status")
            .and_then(Json::as_str)
            .ok_or_else(|| format!("inventory {path} missing status"))?
            .to_string();
        let str_or = |key: &str| -> String {
            item.get(key)
                .and_then(Json::as_str)
                .unwrap_or("")
                .to_string()
        };
        let receipt = item
            .get("receipt")
            .and_then(Json::as_str)
            .map(|s| s.to_string());
        let related_tests = item
            .get("related_tests")
            .and_then(Json::as_array)
            .map(|items| {
                items
                    .iter()
                    .filter_map(Json::as_str)
                    .map(|s| s.to_string())
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default();
        let row = InventoryRow {
            path: path.clone(),
            status,
            subsystem: str_or("subsystem"),
            phase: str_or("phase"),
            priority: str_or("priority"),
            target_owner: str_or("target_rust_owner"),
            receipt,
            notes: str_or("notes"),
            related_tests,
        };
        if rows.insert(path.clone(), row).is_some() {
            return Err(format!("duplicate inventory path {path}"));
        }
    }
    Ok(rows.into_values().collect())
}

fn parse_overrides(root: &Path) -> Result<BTreeMap<String, OverrideRow>, String> {
    let doc = read_json(root, OVERRIDES_PATH)?;
    let schema = doc
        .get("schema")
        .and_then(Json::as_str)
        .ok_or_else(|| "overrides missing schema".to_string())?;
    if schema != "tekmerion.rust-port-overrides/1" {
        return Err(format!("unexpected overrides schema {schema:?}"));
    }
    let files = doc
        .get("files")
        .and_then(Json::as_obj)
        .ok_or_else(|| "overrides files object missing".to_string())?;
    let mut out = BTreeMap::new();
    for (path, value) in files {
        let status = value
            .get("status")
            .and_then(Json::as_str)
            .ok_or_else(|| format!("override {path} missing status"))?
            .to_string();
        let receipt = value
            .get("receipt")
            .and_then(Json::as_str)
            .map(|s| s.to_string());
        let notes = value
            .get("notes")
            .and_then(Json::as_str)
            .unwrap_or("")
            .to_string();
        out.insert(
            path.clone(),
            OverrideRow {
                status,
                receipt,
                notes,
            },
        );
    }
    Ok(out)
}

fn load_test_sources(root: &Path) -> Vec<TestSource> {
    fn walk(dir: &Path, rel: &str, out: &mut Vec<TestSource>) {
        let Ok(read) = fs::read_dir(dir) else {
            return;
        };
        let mut entries: Vec<PathBuf> = read.flatten().map(|entry| entry.path()).collect();
        entries.sort();
        for entry in entries {
            let name = entry.file_name().and_then(|s| s.to_str()).unwrap_or("");
            if entry.is_dir() {
                if name == "fixtures" || name == "target" {
                    continue;
                }
                let child = if rel.is_empty() {
                    name.to_string()
                } else {
                    format!("{rel}/{name}")
                };
                walk(&entry, &child, out);
            } else if entry.extension().and_then(|s| s.to_str()) == Some("rs") {
                if let Ok(text) = fs::read_to_string(&entry) {
                    let rel_path = if rel.is_empty() {
                        format!("tests/{name}")
                    } else {
                        format!("tests/{rel}/{name}")
                    };
                    out.push(TestSource {
                        rel: rel_path,
                        text,
                    });
                }
            }
        }
    }
    let mut out = Vec::new();
    walk(&root.join("tests"), "", &mut out);
    out.sort_by(|a, b| a.rel.cmp(&b.rel));
    out
}

fn find_marker(lower_text: &str, markers: &[&'static str]) -> Option<&'static str> {
    markers
        .iter()
        .find(|marker| lower_text.contains(**marker))
        .copied()
}

fn receipt_mentions(receipt_text: &str, row: &InventoryRow) -> Vec<String> {
    let mut needles: Vec<&str> = vec![row.path.as_str()];
    if !row.target_owner.is_empty() {
        needles.push(row.target_owner.as_str());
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

fn test_needles(row: &InventoryRow) -> Vec<String> {
    let mut needles = Vec::new();
    if !row.target_owner.is_empty() {
        needles.push(row.target_owner.clone());
        let p = Path::new(&row.target_owner);
        if let Some(stem) = p.file_stem().and_then(|s| s.to_str()) {
            if row.target_owner.starts_with("src/tools/") {
                needles.push(format!("tools::{stem}"));
            }
            if row.target_owner.starts_with("src/bin/") {
                needles.push(format!("CARGO_BIN_EXE_{stem}"));
                needles.push(format!("target/debug/{stem}"));
            }
        }
    }
    needles.sort();
    needles.dedup();
    needles
}

fn matching_tests(row: &InventoryRow, tests: &[TestSource], owner_exists: bool) -> Vec<usize> {
    let needles = test_needles(row);
    let mut matched = Vec::new();
    for (index, test) in tests.iter().enumerate() {
        let self_match =
            row.target_owner.starts_with("tests/") && owner_exists && test.rel == row.target_owner;
        if self_match || needles.iter().any(|needle| test.text.contains(needle)) {
            matched.push(index);
        }
    }
    matched
}

fn source_for_runtime(root: &Path, owner: &str) -> Option<String> {
    let path = root.join(owner);
    let mut text = fs::read_to_string(&path).ok()?;
    // Ignore embedded unit tests when looking for production external commands.
    if let Some(pos) = text.find("\n#[cfg(test)]") {
        text.truncate(pos);
    }
    Some(text)
}

fn runtime_commands(source: &str) -> (bool, Vec<String>) {
    let mut external = BTreeSet::new();
    let mut python_spawn = false;
    let needle = "Command::new(\"";
    let mut rest = source;
    while let Some(pos) = rest.find(needle) {
        let after = &rest[pos + needle.len()..];
        let Some(end) = after.find('"') else {
            break;
        };
        let command = &after[..end];
        let lower = command.to_ascii_lowercase();
        if lower == "python" || lower.starts_with("python3") || lower == "py" {
            python_spawn = true;
        } else if !command.is_empty() {
            external.insert(command.to_string());
        }
        rest = &after[end + 1..];
    }
    (python_spawn, external.into_iter().collect())
}

fn measurement_dir_for(receipt: &str) -> Option<String> {
    let stem = Path::new(receipt).file_stem()?.to_str()?;
    let prefix = stem.split('-').next()?;
    Some(format!("research/receipts/{prefix}-measurements"))
}

fn dir_has_files(path: &Path) -> bool {
    fs::read_dir(path)
        .map(|mut entries| entries.next().is_some())
        .unwrap_or(false)
}

struct BenchmarkWorkload {
    id: String,
    binary_stem: String,
    owner_stem: String,
    matched: bool,
    equivalence_byte_identical: bool,
    native_median_ms: Option<f64>,
    python_median_ms: Option<f64>,
    native_iterations: Option<u64>,
}

fn parse_benchmark(root: &Path) -> Vec<BenchmarkWorkload> {
    let Ok(doc) = read_json(root, BENCHMARK_REPORT_PATH) else {
        return Vec::new();
    };
    let Some(workloads) = doc.get("workloads").and_then(Json::as_array) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for item in workloads {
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
            .unwrap_or("");
        let native_binary = item
            .get("native")
            .and_then(|n| n.get("binary"))
            .and_then(Json::as_str)
            .unwrap_or("");
        let stem_of = |value: &str| {
            Path::new(value)
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or("")
                .to_string()
        };
        let equivalence = item.get("equivalence");
        let matched = equivalence
            .and_then(|e| e.get("matched"))
            .and_then(Json::as_bool)
            .unwrap_or(false);
        let byte_identical = equivalence
            .and_then(|e| e.get("byte_identical"))
            .and_then(Json::as_bool)
            .unwrap_or(false);
        let median = |side: &str| {
            item.get("summary")
                .and_then(|s| s.get(side))
                .and_then(|s| s.get("median_ms"))
                .and_then(Json::as_f64)
        };
        let iterations = item
            .get("summary")
            .and_then(|s| s.get("native"))
            .and_then(|s| s.get("iterations"))
            .and_then(Json::as_u64);
        out.push(BenchmarkWorkload {
            id,
            binary_stem: stem_of(native_binary),
            owner_stem: stem_of(native_owner),
            matched,
            equivalence_byte_identical: byte_identical,
            native_median_ms: median("native"),
            python_median_ms: median("python"),
            native_iterations: iterations,
        });
    }
    out
}

fn matching_benchmark<'a>(
    row: &InventoryRow,
    workloads: &'a [BenchmarkWorkload],
) -> Option<&'a BenchmarkWorkload> {
    let stem = Path::new(&row.target_owner)
        .file_stem()
        .and_then(|s| s.to_str())?;
    workloads.iter().find(|w| {
        (!w.owner_stem.is_empty() && w.owner_stem == stem)
            || (!w.binary_stem.is_empty() && w.binary_stem == stem)
    })
}

fn build_row_result(
    root: &Path,
    row: &InventoryRow,
    inventory_by_path: &BTreeMap<String, InventoryRow>,
    oracles: &BTreeMap<String, OracleRow>,
    receipts: &mut ReceiptCache,
    tests: &[TestSource],
    workloads: &[BenchmarkWorkload],
    gate_exceptions: usize,
) -> Result<RowResult, String> {
    let frozen = oracles.get(&row.path).cloned();
    let is_ported = row.status == "ported";
    let is_retired = row.status == "retired";
    let is_completed = is_ported || is_retired;
    let pending = !is_completed;
    let owner_path = if row.target_owner.is_empty() {
        None
    } else {
        Some(root.join(&row.target_owner))
    };
    let owner_exists = owner_path.as_ref().is_some_and(|path| path.is_file());
    let receipt_text = row
        .receipt
        .as_deref()
        .and_then(|path| receipts.get(path))
        .map(|s| s.to_string());
    let receipt_exists = receipt_text.is_some();
    let relevant_lines = match (&receipt_text, is_completed) {
        (Some(text), true) => receipt_mentions(text, row),
        _ => Vec::new(),
    };
    let relevant_text = relevant_lines.join("\n");
    let local_text = format!("{}\n{}", row.notes, relevant_text);
    let local_lower = local_text.to_lowercase();
    let notes_lower = row.notes.to_lowercase();
    let limit_marker = find_marker(&local_lower, LIMIT_MARKERS);
    let notes_limit_marker = find_marker(&notes_lower, LIMIT_MARKERS);
    let parity_marker = find_marker(&local_lower, PARITY_MARKERS);
    let output_marker = find_marker(&local_lower, OUTPUT_MARKERS);
    let negative_marker = find_marker(&local_lower, NEGATIVE_MARKERS);
    let matched_tests = matching_tests(row, tests, owner_exists);
    let matched_test_paths: Vec<String> = matched_tests
        .iter()
        .map(|index| tests[*index].rel.clone())
        .collect();
    let test_negative = matched_tests
        .iter()
        .any(|index| find_marker(&tests[*index].text.to_lowercase(), NEGATIVE_MARKERS).is_some());

    let mut evidence_base: Vec<String> = Vec::new();
    if let Some(receipt) = &row.receipt {
        if receipt_exists {
            evidence_base.push(receipt.clone());
        }
    }
    if owner_exists {
        evidence_base.push(row.target_owner.clone());
    }
    for test in &matched_test_paths {
        evidence_base.push(test.clone());
    }

    // 1. Behavioural parity.
    let behavioural = if pending {
        CriterionResult::new(
            STATUS_NOT_RECORDED,
            format!(
                "inventory status {}: Python test/fixture is not yet ported to Rust",
                row.status
            ),
            Vec::new(),
        )
    } else if !owner_exists {
        CriterionResult::new(
            STATUS_NOT_RECORDED,
            format!("target Rust owner {} is missing", row.target_owner),
            evidence_base.clone(),
        )
    } else if !receipt_exists {
        CriterionResult::new(
            STATUS_NOT_RECORDED,
            "inventory receipt is missing or unreadable; no behavioural parity record",
            evidence_base.clone(),
        )
    } else if let Some(marker) = limit_marker {
        CriterionResult::new(
            STATUS_PARTIAL,
            format!(
                "port notes/receipt record a parity limit (marker: {marker:?}); full behavioural parity is not claimed"
            ),
            evidence_base.clone(),
        )
    } else if !relevant_lines.is_empty() && parity_marker.is_some() && !matched_tests.is_empty() {
        CriterionResult::new(
            STATUS_MET,
            format!(
                "port receipt names this module and records parity evidence (marker: {:?}); {} native test file(s) reference the owner",
                parity_marker.unwrap_or(""),
                matched_tests.len()
            ),
            evidence_base.clone(),
        )
    } else if !relevant_lines.is_empty() && parity_marker.is_some() {
        CriterionResult::new(
            STATUS_PARTIAL,
            "port receipt records parity/behaviour evidence, but no direct native test reference was located",
            evidence_base.clone(),
        )
    } else if !relevant_lines.is_empty() {
        CriterionResult::new(
            STATUS_PARTIAL,
            "receipt names this module/target but no explicit parity assertion marker was found",
            evidence_base.clone(),
        )
    } else {
        CriterionResult::new(
            STATUS_PARTIAL,
            "receipt exists but does not name this module or its native target explicitly",
            evidence_base.clone(),
        )
    };

    // 2. Adversarial parity.
    let adversarial = if pending {
        CriterionResult::new(
            STATUS_NOT_RECORDED,
            "pending port: no native adversarial parity record",
            Vec::new(),
        )
    } else if negative_marker.is_none() && !test_negative {
        CriterionResult::new(
            STATUS_NOT_RECORDED,
            "no refusal/negative/malformed/boundary evidence found in notes, receipt row or referenced tests",
            evidence_base.clone(),
        )
    } else if let Some(marker) = limit_marker {
        CriterionResult::new(
            STATUS_PARTIAL,
            format!(
                "negative/refusal evidence exists, but notes/receipt also record a limit (marker: {marker:?})"
            ),
            evidence_base.clone(),
        )
    } else if negative_marker.is_some() && !matched_tests.is_empty() {
        CriterionResult::new(
            STATUS_MET,
            format!(
                "notes/receipt record negative/refusal coverage (marker: {:?}) and {} native test file(s) reference the owner",
                negative_marker.unwrap_or(""),
                matched_tests.len()
            ),
            evidence_base.clone(),
        )
    } else if negative_marker.is_some() {
        CriterionResult::new(
            STATUS_PARTIAL,
            format!(
                "negative/refusal coverage recorded in notes/receipt (marker: {:?}) but no direct native test reference was located",
                negative_marker.unwrap_or("")
            ),
            evidence_base.clone(),
        )
    } else {
        CriterionResult::new(
            STATUS_PARTIAL,
            "native tests contain negative/refusal assertions, but the receipt row does not explicitly record adversarial parity",
            evidence_base.clone(),
        )
    };

    // 3. Evidence parity.
    let mut evidence_parity_evidence = evidence_base.clone();
    let evidence_parity = if pending {
        CriterionResult::new(
            STATUS_NOT_RECORDED,
            "pending port: no authoritative output/verdict parity record",
            Vec::new(),
        )
    } else if let Some(oracle) = &frozen {
        if oracle.support_module {
            evidence_parity_evidence.push(MANIFEST_REL.to_string());
            CriterionResult::new(
                STATUS_PARTIAL,
                format!(
                    "frozen oracle support module retained read-only as a frozen-oracle-permanent dependency (role: {}); no independent differential replay case; exercised transitively by the frozen redteam reference oracles",
                    oracle.role
                ),
                evidence_parity_evidence,
            )
        } else if oracle.real_repo_replay {
            evidence_parity_evidence.push(MANIFEST_REL.to_string());
            evidence_parity_evidence
                .push("research/receipts/t11_132_1_oracle_parity.md".to_string());
            if let Some(marker) = notes_limit_marker {
                CriterionResult::new(
                    STATUS_PARTIAL,
                    format!(
                        "frozen oracle has recorded replay parity, but port notes also record a limit (marker: {marker:?})"
                    ),
                    evidence_parity_evidence,
                )
            } else {
                CriterionResult::new(
                    STATUS_MET,
                    format!(
                        "frozen reference oracle recorded byte-identical/canonical replay parity (role: {})",
                        oracle.role
                    ),
                    evidence_parity_evidence,
                )
            }
        } else {
            evidence_parity_evidence.push(MANIFEST_REL.to_string());
            CriterionResult::new(
                STATUS_PARTIAL,
                "frozen oracle retained, but real-repository replay is excluded because the oracle reads answer text; only bounded/synthetic coverage is recorded",
                evidence_parity_evidence,
            )
        }
    } else if !owner_exists {
        CriterionResult::new(
            STATUS_NOT_RECORDED,
            "target Rust owner missing; no authoritative output parity evidence",
            evidence_parity_evidence,
        )
    } else if let Some(marker) = limit_marker {
        CriterionResult::new(
            STATUS_PARTIAL,
            format!(
                "recorded output evidence exists, but notes/receipt record a limit (marker: {marker:?}); full evidence parity is not claimed"
            ),
            evidence_parity_evidence,
        )
    } else if receipt_exists && !relevant_lines.is_empty() && output_marker.is_some() {
        CriterionResult::new(
            STATUS_MET,
            format!(
                "port receipt records authoritative output/verdict parity (marker: {:?})",
                output_marker.unwrap_or("")
            ),
            evidence_parity_evidence,
        )
    } else if receipt_exists && !relevant_lines.is_empty() {
        CriterionResult::new(
            STATUS_PARTIAL,
            "receipt names the module but records no explicit authoritative output/verdict comparison marker",
            evidence_parity_evidence,
        )
    } else {
        CriterionResult::new(
            STATUS_PARTIAL,
            "receipt exists but does not name this module or its native target explicitly",
            evidence_parity_evidence,
        )
    };

    // 4. Runtime independence.
    let mut runtime_evidence = evidence_base.clone();
    let runtime_independence = if pending {
        CriterionResult::new(
            STATUS_NOT_RECORDED,
            "pending port: no native runtime to assess",
            Vec::new(),
        )
    } else if !owner_exists {
        CriterionResult::new(
            STATUS_NOT_RECORDED,
            format!("target Rust owner {} is missing", row.target_owner),
            runtime_evidence,
        )
    } else {
        let mut sources = Vec::new();
        if let Some(text) = source_for_runtime(root, &row.target_owner) {
            sources.push(text);
        }
        // For a binary owner, also inspect the companion module with the same stem.
        if row.target_owner.starts_with("src/bin/") {
            if let Some(stem) = Path::new(&row.target_owner)
                .file_stem()
                .and_then(|s| s.to_str())
            {
                let companion = format!("src/tools/{stem}.rs");
                if companion != row.target_owner {
                    if let Some(text) = source_for_runtime(root, &companion) {
                        runtime_evidence.push(companion);
                        sources.push(text);
                    }
                }
            }
        }
        let mut python_spawn = false;
        let mut external: BTreeSet<String> = BTreeSet::new();
        for source in &sources {
            let (py, cmds) = runtime_commands(source);
            python_spawn |= py;
            for command in cmds {
                external.insert(command);
            }
        }
        if python_spawn {
            CriterionResult::new(
                STATUS_PARTIAL,
                "native target source contains a literal Python process invocation",
                runtime_evidence,
            )
        } else if !external.is_empty() {
            let list: Vec<String> = external.iter().map(|c| format!("`{c}`")).collect();
            CriterionResult::new(
                STATUS_PARTIAL,
                format!(
                    "native target invokes no Python; external command dependency recorded: {}",
                    list.join(", ")
                ),
                runtime_evidence,
            )
        } else {
            CriterionResult::new(
                STATUS_MET,
                "native Rust target present; production source contains no literal Python invocation or external command dependency",
                runtime_evidence,
            )
        }
    };

    // 5. Measured improvement.
    let mut measured_evidence = evidence_base.clone();
    let measured_improvement = if pending {
        CriterionResult::new(
            STATUS_NOT_RECORDED,
            "pending port: no measured improvement",
            Vec::new(),
        )
    } else if let Some(workload) = matching_benchmark(row, workloads) {
        measured_evidence.push(format!(
            "{}#workload:{}",
            BENCHMARK_REPORT_PATH, workload.id
        ));
        let timing = match (workload.native_median_ms, workload.python_median_ms) {
            (Some(native), Some(python)) => {
                format!("median native {native:.3} ms vs Python {python:.3} ms")
            }
            _ => "timing summary unavailable".to_string(),
        };
        let equivalence_note = if workload.equivalence_byte_identical {
            "byte-identical outputs"
        } else {
            "matched canonical decision records with documented raw differences"
        };
        if workload.matched {
            CriterionResult::new(
                STATUS_MET,
                format!(
                    "T11.132.7 matched benchmark workload `{}` ({equivalence_note}; {}; iterations={})",
                    workload.id,
                    timing,
                    workload
                        .native_iterations
                        .map(|n| n.to_string())
                        .unwrap_or_else(|| "?".to_string())
                ),
                measured_evidence,
            )
        } else {
            CriterionResult::new(
                STATUS_PARTIAL,
                format!(
                    "T11.132.7 workload `{}` measured ({timing}) but output equivalence did not match",
                    workload.id
                ),
                measured_evidence,
            )
        }
    } else if let Some(receipt) = &row.receipt {
        let dir = measurement_dir_for(receipt);
        if let Some(dir) = dir {
            if dir_has_files(&root.join(&dir)) {
                measured_evidence.push(dir.clone());
                CriterionResult::new(
                    STATUS_PARTIAL,
                    format!(
                        "port measurement directory {dir} exists, but no matched comparative Python/native benchmark is recorded for this module; the native target removes the Python runtime requirement (criterion 4)"
                    ),
                    measured_evidence,
                )
            } else {
                CriterionResult::new(
                    STATUS_NOT_RECORDED,
                    "no matched comparative benchmark and no populated port measurement directory recorded",
                    measured_evidence,
                )
            }
        } else {
            CriterionResult::new(
                STATUS_NOT_RECORDED,
                "no matched comparative benchmark recorded; see T11.132.7 representative workloads",
                measured_evidence,
            )
        }
    } else {
        CriterionResult::new(
            STATUS_NOT_RECORDED,
            "no matched comparative benchmark recorded",
            Vec::new(),
        )
    };

    // 6. Retirement state.
    let pending_related: Vec<String> = if is_completed {
        row.related_tests
            .iter()
            .filter(|test| {
                inventory_by_path
                    .get(*test)
                    .map(|related| related.status != "ported" && related.status != "retired")
                    .unwrap_or(false)
            })
            .cloned()
            .collect()
    } else {
        Vec::new()
    };
    let mut readiness_gaps: Vec<String> = Vec::new();
    if !matches!(behavioural.status, STATUS_MET) {
        readiness_gaps.push(format!("behavioural_parity={}", behavioural.status));
    }
    if !matches!(adversarial.status, STATUS_MET) {
        readiness_gaps.push(format!("adversarial_parity={}", adversarial.status));
    }
    if !matches!(evidence_parity.status, STATUS_MET) {
        readiness_gaps.push(format!("evidence_parity={}", evidence_parity.status));
    }
    if !matches!(runtime_independence.status, STATUS_MET) {
        readiness_gaps.push(format!(
            "runtime_independence={}",
            runtime_independence.status
        ));
    }
    if matches!(measured_improvement.status, STATUS_NOT_RECORDED) {
        readiness_gaps.push("measured_improvement=not-recorded".to_string());
    }
    let ready =
        is_ported && frozen.is_none() && pending_related.is_empty() && readiness_gaps.is_empty();

    let retirement_state = if frozen.is_some() {
        RETIRE_FROZEN
    } else if is_retired {
        RETIRE_RETIRED
    } else if pending {
        RETIRE_PENDING_TEST
    } else if !pending_related.is_empty() {
        RETIRE_PENDING_RELATED
    } else if ready {
        RETIRE_READY
    } else {
        RETIRE_ACCEPTANCE_GAP
    };

    let mut retirement_evidence = Vec::new();
    let retirement = match retirement_state {
        RETIRE_FROZEN => {
            retirement_evidence.push(MANIFEST_REL.to_string());
            CriterionResult::new(
                STATUS_MET,
                "frozen-oracle-permanent: retained read-only as a reference oracle by T11.132.1/T11.132.3; not eligible for deletion while retained",
                retirement_evidence,
            )
        }
        RETIRE_RETIRED => {
            retirement_evidence.push(DELETIONS_PATH.to_string());
            if let Some(receipt) = &row.receipt {
                retirement_evidence.push(receipt.clone());
            }
            CriterionResult::new(
                STATUS_MET,
                "retired: the non-frozen Python source was deleted after its native port and is recorded in the content-addressed deletion ledger research/rust-port-deletions.json",
                retirement_evidence,
            )
        }
        RETIRE_READY => CriterionResult::new(
            STATUS_MET,
            format!(
                "six-part acceptance recorded (measured_improvement={}); Python source may be retired after the orchestrator runs the retirement gate and confirms no live callers",
                measured_improvement.status
            ),
            retirement_evidence,
        ),
        RETIRE_PENDING_TEST => CriterionResult::new(
            STATUS_NOT_RECORDED,
            format!(
                "inventory status {}: Python test/fixture is pending port; retirement cannot be considered",
                row.status
            ),
            retirement_evidence,
        ),
        RETIRE_PENDING_RELATED => {
            for test in &pending_related {
                retirement_evidence.push(test.clone());
            }
            CriterionResult::new(
                STATUS_PARTIAL,
                format!(
                    "retirement blocked by pending Python test(s): {}",
                    pending_related.join(", ")
                ),
                retirement_evidence,
            )
        }
        _ => {
            if let Some(receipt) = &row.receipt {
                retirement_evidence.push(receipt.clone());
            }
            CriterionResult::new(
                STATUS_PARTIAL,
                format!(
                    "retirement blocked by acceptance gaps: {}",
                    readiness_gaps.join(", ")
                ),
                retirement_evidence,
            )
        }
    };

    let mut criteria = BTreeMap::new();
    criteria.insert("behavioural_parity".to_string(), behavioural);
    criteria.insert("adversarial_parity".to_string(), adversarial);
    criteria.insert("evidence_parity".to_string(), evidence_parity);
    criteria.insert("runtime_independence".to_string(), runtime_independence);
    criteria.insert("measured_improvement".to_string(), measured_improvement);
    criteria.insert("retirement_state".to_string(), retirement);
    let _ = gate_exceptions;

    Ok(RowResult {
        row: row.clone(),
        frozen_oracle: frozen.is_some(),
        retirement_state,
        criteria,
    })
}

fn criterion_counts(rows: &[RowResult], filter: impl Fn(&RowResult) -> bool) -> Json {
    let mut out = BTreeMap::new();
    for (id, _, _) in CRITERIA {
        let mut met = 0u64;
        let mut partial = 0u64;
        let mut not_recorded = 0u64;
        for row in rows.iter().filter(|row| filter(row)) {
            match row
                .criteria
                .get(*id)
                .map(|c| c.status)
                .unwrap_or(STATUS_NOT_RECORDED)
            {
                STATUS_MET => met += 1,
                STATUS_PARTIAL => partial += 1,
                _ => not_recorded += 1,
            }
        }
        out.insert(
            (*id).to_string(),
            Json::object([
                ("met", Json::UInt(met)),
                ("partial", Json::UInt(partial)),
                ("not_recorded", Json::UInt(not_recorded)),
            ]),
        );
    }
    Json::Obj(out)
}

fn pending_kind(path: &str) -> &'static str {
    let name = Path::new(path)
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("");
    if path.contains("fixture") || name.contains("synthetic") {
        "fixture"
    } else if name.starts_with("test_") || path.contains("/test_") {
        "test"
    } else {
        "support"
    }
}

pub fn analyze(root: &Path) -> Result<Json, String> {
    let rows = parse_inventory(root)?;
    if rows.is_empty() {
        return Err("inventory contains no files".to_string());
    }
    let overrides = parse_overrides(root)?;
    let inventory_by_path: BTreeMap<String, InventoryRow> = rows
        .iter()
        .map(|row| (row.path.clone(), row.clone()))
        .collect();
    for (path, override_row) in &overrides {
        let Some(row) = inventory_by_path.get(path) else {
            return Err(format!(
                "override names a path missing from the inventory: {path}"
            ));
        };
        if row.status != override_row.status {
            return Err(format!(
                "override status {} disagrees with inventory status {} for {path}",
                override_row.status, row.status
            ));
        }
        if row.receipt != override_row.receipt {
            return Err(format!(
                "override receipt {:?} disagrees with inventory receipt {:?} for {path}",
                override_row.receipt, row.receipt
            ));
        }
        if !override_row.notes.is_empty() && row.notes != override_row.notes {
            // Inventory notes may be enriched; the override note must be a substring.
            if !row.notes.contains(&override_row.notes) {
                return Err(format!(
                    "override notes for {path} are not reflected in the inventory"
                ));
            }
        }
    }
    let manifest_path = root.join(MANIFEST_REL);
    let freeze = verify_freeze(root, Path::new(MANIFEST_REL));
    if !freeze.ok() {
        let mut problems: Vec<String> = freeze.problems.iter().map(|p| p.render()).collect();
        problems.sort();
        return Err(format!(
            "frozen oracle manifest verification failed: {}",
            problems.join("; ")
        ));
    }
    let manifest = load_manifest(&manifest_path)
        .map_err(|errors| format!("manifest load failed: {}", errors.join("; ")))?;
    let mut oracle_map = BTreeMap::new();
    let mut oracle_paths = Vec::new();
    for oracle in &manifest.oracles {
        oracle_paths.push(oracle.path.clone());
        oracle_map.insert(
            oracle.path.clone(),
            OracleRow {
                role: oracle.role.clone(),
                real_repo_replay: oracle.real_repo_replay,
                support_module: oracle.support_module,
            },
        );
    }
    oracle_paths.sort();
    oracle_paths.dedup();

    let mut receipts = ReceiptCache::new(root);
    let tests = load_test_sources(root);
    let workloads = parse_benchmark(root);
    let gate = python_runtime_gate::check(root);

    let mut results = Vec::new();
    for row in &rows {
        results.push(build_row_result(
            root,
            row,
            &inventory_by_path,
            &oracle_map,
            &mut receipts,
            &tests,
            &workloads,
            gate.exceptions.len(),
        )?);
    }

    // Inventory status counts.
    let mut status_counts: BTreeMap<String, u64> = BTreeMap::new();
    for row in &rows {
        *status_counts.entry(row.status.clone()).or_insert(0) += 1;
    }
    let ported_count = status_counts.get("ported").copied().unwrap_or(0);
    let retired_count = status_counts.get("retired").copied().unwrap_or(0);
    let pending_count = rows.len() as u64 - ported_count - retired_count;

    // Criteria counts: all, ported, retired, pending (pending excludes completed retired rows).
    let criteria_all = criterion_counts(&results, |_| true);
    let criteria_ported = criterion_counts(&results, |row| row.row.status == "ported");
    let criteria_retired = criterion_counts(&results, |row| row.row.status == "retired");
    let criteria_pending = criterion_counts(&results, |row| {
        row.row.status != "ported" && row.row.status != "retired"
    });

    // Retirement state counts.
    let mut retirement_counts: BTreeMap<&str, u64> = BTreeMap::new();
    for state in [
        RETIRE_READY,
        RETIRE_FROZEN,
        RETIRE_RETIRED,
        RETIRE_PENDING_TEST,
        RETIRE_PENDING_RELATED,
        RETIRE_ACCEPTANCE_GAP,
    ] {
        retirement_counts.insert(state, 0);
    }
    for row in &results {
        *retirement_counts.entry(row.retirement_state).or_insert(0) += 1;
    }
    let retirement_counts_json = Json::Obj(
        retirement_counts
            .iter()
            .map(|(k, v)| ((*k).to_string(), Json::UInt(*v)))
            .collect(),
    );

    let ready_paths: Vec<String> = results
        .iter()
        .filter(|row| row.retirement_state == RETIRE_READY)
        .map(|row| row.row.path.clone())
        .collect();
    let frozen_retained: Vec<String> = oracle_paths.clone();

    // Pending Python tests/fixtures.
    let pending_blockers: Vec<Json> = results
        .iter()
        .filter(|row| row.row.status != "ported" && row.row.status != "retired")
        .map(|row| {
            let mut obj = Json::object([
                ("path", Json::Str(row.row.path.clone())),
                ("status", Json::Str(row.row.status.clone())),
                ("phase", Json::Str(row.row.phase.clone())),
                ("subsystem", Json::Str(row.row.subsystem.clone())),
                ("kind", Json::Str(pending_kind(&row.row.path).to_string())),
                ("notes", Json::Str(row.row.notes.clone())),
            ]);
            if let Some(receipt) = &row.row.receipt {
                if let Json::Obj(map) = &mut obj {
                    map.insert("receipt".to_string(), Json::Str(receipt.clone()));
                }
            }
            obj
        })
        .collect();

    // Python-spawning Rust tests: literal Command::new("python...") in tests.
    let mut python_spawning: Vec<Json> = Vec::new();
    for test in &tests {
        let mut lines = Vec::new();
        let mut snippets = Vec::new();
        for (index, line) in test.text.lines().enumerate() {
            let lower = line.to_ascii_lowercase();
            if lower.contains("command::new(\"python") {
                lines.push(Json::UInt((index + 1) as u64));
                let trimmed = line.trim();
                if snippets.len() < 4 {
                    snippets.push(Json::Str(trimmed.to_string()));
                }
            }
        }
        if !lines.is_empty() {
            python_spawning.push(Json::object([
                ("path", Json::Str(test.rel.clone())),
                ("lines", Json::Arr(lines)),
                ("snippets", Json::Arr(snippets)),
            ]));
        }
    }

    // Inline Python exceptions reported by the live runtime gate.
    let inline_exceptions: Vec<Json> = gate
        .exceptions
        .iter()
        .map(|(path, line, reason)| {
            Json::object([
                ("path", Json::Str(path.clone())),
                ("line", Json::UInt(*line as u64)),
                ("reason", Json::Str(reason.clone())),
            ])
        })
        .collect();

    // Modules blocked by pending related Python tests.
    let mut blocked_related: Vec<Json> = Vec::new();
    for row in &results {
        if row.row.status != "ported" {
            continue;
        }
        let pending_related: Vec<String> = row
            .row
            .related_tests
            .iter()
            .filter(|test| {
                inventory_by_path
                    .get(*test)
                    .map(|related| related.status != "ported" && related.status != "retired")
                    .unwrap_or(false)
            })
            .cloned()
            .collect();
        if !pending_related.is_empty() {
            blocked_related.push(Json::object([
                ("path", Json::Str(row.row.path.clone())),
                (
                    "pending_related_tests",
                    Json::Arr(pending_related.into_iter().map(Json::Str).collect()),
                ),
            ]));
        }
    }

    // Modules blocked by acceptance gaps (not ready and not frozen/pending).
    let mut acceptance_gap_modules: Vec<Json> = Vec::new();
    let mut acceptance_gap_count = 0u64;
    for row in &results {
        if row.retirement_state != RETIRE_ACCEPTANCE_GAP {
            continue;
        }
        acceptance_gap_count += 1;
        let mut gaps = Vec::new();
        for (id, _, _) in CRITERIA {
            let status = row
                .criteria
                .get(*id)
                .map(|c| c.status)
                .unwrap_or(STATUS_NOT_RECORDED);
            if status != STATUS_MET && *id != "retirement_state" && *id != "measured_improvement" {
                gaps.push(format!("{id}={status}"));
            }
        }
        if row.criteria.get("measured_improvement").map(|c| c.status) == Some(STATUS_NOT_RECORDED) {
            gaps.push("measured_improvement=not-recorded".to_string());
        }
        acceptance_gap_modules.push(Json::object([
            ("path", Json::Str(row.row.path.clone())),
            (
                "acceptance_gaps",
                Json::Arr(gaps.into_iter().map(Json::Str).collect()),
            ),
        ]));
    }

    // Phase/batch summary.
    let mut phases: BTreeMap<String, Vec<&RowResult>> = BTreeMap::new();
    for row in &results {
        phases
            .entry(if row.row.phase.is_empty() {
                "unassigned".to_string()
            } else {
                row.row.phase.clone()
            })
            .or_default()
            .push(row);
    }
    let phase_summary: Vec<Json> = phases
        .iter()
        .map(|(phase, rows)| {
            let ported = rows.iter().filter(|r| r.row.status == "ported").count() as u64;
            let retired = rows.iter().filter(|r| r.row.status == "retired").count() as u64;
            let pending = rows.len() as u64 - ported - retired;
            let ready = rows
                .iter()
                .filter(|r| r.retirement_state == RETIRE_READY)
                .count() as u64;
            let frozen = rows.iter().filter(|r| r.frozen_oracle).count() as u64;
            let blocked = rows
                .iter()
                .filter(|r| {
                    matches!(
                        r.retirement_state,
                        RETIRE_PENDING_TEST | RETIRE_PENDING_RELATED | RETIRE_ACCEPTANCE_GAP
                    )
                })
                .count() as u64;
            Json::object([
                ("phase", Json::Str(phase.clone())),
                ("files", Json::UInt(rows.len() as u64)),
                ("ported", Json::UInt(ported)),
                ("retired", Json::UInt(retired)),
                ("pending", Json::UInt(pending)),
                ("ready_for_retirement", Json::UInt(ready)),
                ("frozen_oracles", Json::UInt(frozen)),
                ("blocked", Json::UInt(blocked)),
            ])
        })
        .collect();

    // Rows JSON.
    let row_json: Vec<Json> = results
        .iter()
        .map(|row| {
            let mut criteria_obj = BTreeMap::new();
            for (id, _, _) in CRITERIA {
                if let Some(criterion) = row.criteria.get(*id) {
                    criteria_obj.insert((*id).to_string(), criterion.to_json());
                }
            }
            let mut obj = Json::object([
                ("path", Json::Str(row.row.path.clone())),
                ("status", Json::Str(row.row.status.clone())),
                ("subsystem", Json::Str(row.row.subsystem.clone())),
                ("phase", Json::Str(row.row.phase.clone())),
                ("priority", Json::Str(row.row.priority.clone())),
                ("target_rust_owner", Json::Str(row.row.target_owner.clone())),
                ("frozen_oracle", Json::Bool(row.frozen_oracle)),
                (
                    "retirement_state",
                    Json::Str(row.retirement_state.to_string()),
                ),
                ("criteria", Json::Obj(criteria_obj)),
            ]);
            if let Json::Obj(map) = &mut obj {
                map.insert(
                    "receipt".to_string(),
                    row.row.receipt.clone().map(Json::Str).unwrap_or(Json::Null),
                );
                map.insert(
                    "related_tests".to_string(),
                    Json::Arr(
                        row.row
                            .related_tests
                            .iter()
                            .map(|t| Json::Str(t.clone()))
                            .collect(),
                    ),
                );
                map.insert("notes".to_string(), Json::Str(row.row.notes.clone()));
            }
            obj
        })
        .collect();

    let retrieval_policy = "No Python file is deleted until all acceptance criteria are met, blockers clear, and the orchestrator records a retirement decision. Frozen oracle files listed in research/rust-oracle-manifest.json are retained permanently as read-only reference oracles and are never production verdict authority. A module with acceptance gaps or pending Python tests remains blocked; pending Python tests, Python-spawning Rust tests, and inline Python exceptions are recorded as blockers.";

    let inventory_sha = sha256::hex_file(&root.join(INVENTORY_PATH))
        .map_err(|err| format!("cannot hash inventory: {err}"))?;
    let overrides_sha = sha256::hex_file(&root.join(OVERRIDES_PATH))
        .map_err(|err| format!("cannot hash overrides: {err}"))?;
    let manifest_sha = freeze.manifest_sha256.clone();

    let criteria_meta: Vec<Json> = CRITERIA
        .iter()
        .map(|(id, title, description)| {
            Json::object([
                ("id", Json::Str((*id).to_string())),
                ("title", Json::Str((*title).to_string())),
                ("description", Json::Str((*description).to_string())),
            ])
        })
        .collect();

    let status_counts_json = Json::Obj(
        status_counts
            .iter()
            .map(|(k, v)| (k.clone(), Json::UInt(*v)))
            .collect(),
    );

    let counts = Json::object([
        ("inventory_files", Json::UInt(rows.len() as u64)),
        ("inventory_status", status_counts_json),
        ("ported", Json::UInt(ported_count)),
        ("retired", Json::UInt(retired_count)),
        ("pending", Json::UInt(pending_count)),
        ("acceptance_rows", Json::UInt(results.len() as u64)),
        ("frozen_oracles", Json::UInt(frozen_retained.len() as u64)),
        ("ready_for_retirement", Json::UInt(ready_paths.len() as u64)),
        ("acceptance_gap_modules", Json::UInt(acceptance_gap_count)),
        (
            "criteria",
            Json::Obj(
                [
                    ("all", criteria_all),
                    ("ported", criteria_ported),
                    ("retired", criteria_retired),
                    ("pending", criteria_pending),
                ]
                .into_iter()
                .map(|(k, v)| (k.to_string(), v))
                .collect(),
            ),
        ),
        ("retirement_states", retirement_counts_json),
    ]);

    let retirement_plan = Json::object([
        ("policy", Json::Str(retrieval_policy.to_string())),
        (
            "frozen_oracle_manifest",
            Json::object([
                ("path", Json::Str(MANIFEST_REL.to_string())),
                ("sha256", Json::Str(manifest_sha.clone())),
                (
                    "retention_policy",
                    Json::Str(manifest.retention_policy.clone()),
                ),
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
            ]),
        ),
        (
            "ready_for_retirement_after_acceptance",
            Json::Arr(ready_paths.iter().map(|p| Json::Str(p.clone())).collect()),
        ),
        (
            "frozen_oracles_retained_permanently",
            Json::Arr(
                frozen_retained
                    .iter()
                    .map(|p| Json::Str(p.clone()))
                    .collect(),
            ),
        ),
        (
            "blockers",
            Json::object([
                ("pending_python_tests", Json::Arr(pending_blockers.clone())),
                (
                    "python_spawning_rust_tests",
                    Json::Arr(python_spawning.clone()),
                ),
                (
                    "inline_python_exceptions",
                    Json::Arr(inline_exceptions.clone()),
                ),
                (
                    "modules_blocked_by_pending_related_tests",
                    Json::Arr(blocked_related.clone()),
                ),
                (
                    "modules_blocked_by_acceptance_gaps",
                    Json::Arr(acceptance_gap_modules.clone()),
                ),
            ]),
        ),
        (
            "python_runtime_gate",
            Json::object([
                ("ok", Json::Bool(gate.ok())),
                ("summary", Json::Str(gate.summary())),
                ("scanned_files", Json::UInt(gate.scanned_files as u64)),
                ("scanned_lines", Json::UInt(gate.scanned_lines as u64)),
                ("exception_lines", Json::UInt(gate.exceptions.len() as u64)),
            ]),
        ),
    ]);

    let doc = Json::object([
        ("schema", Json::Str(SCHEMA.to_string())),
        ("task", Json::Str(TASK.to_string())),
        (
            "title",
            Json::Str("Rust migration acceptance and retirement matrix".to_string()),
        ),
        (
            "generated_from",
            Json::object([
                ("inventory_path", Json::Str(INVENTORY_PATH.to_string())),
                ("inventory_sha256", Json::Str(inventory_sha)),
                ("overrides_path", Json::Str(OVERRIDES_PATH.to_string())),
                ("overrides_sha256", Json::Str(overrides_sha)),
                ("oracle_manifest_path", Json::Str(MANIFEST_REL.to_string())),
                ("oracle_manifest_sha256", Json::Str(manifest_sha)),
                (
                    "benchmark_report_path",
                    Json::Str(BENCHMARK_REPORT_PATH.to_string()),
                ),
                (
                    "benchmark_report_present",
                    Json::Bool(!workloads.is_empty()),
                ),
            ]),
        ),
        ("criteria", Json::Arr(criteria_meta)),
        ("counts", counts),
        ("phase_summary", Json::Arr(phase_summary)),
        ("retirement_plan", retirement_plan),
        ("rows", Json::Arr(row_json)),
    ]);
    Ok(doc)
}

pub fn render_json(doc: &Json) -> String {
    let mut text = json::encode_pretty(doc, 2);
    text.push('\n');
    text
}

pub fn render_markdown(doc: &Json) -> String {
    let mut out = String::new();
    out.push_str("# Rust migration acceptance and retirement matrix (T11.132.4)\n\n");
    out.push_str("Generated deterministically by `port_acceptance --write` from the committed ");
    out.push_str(
        "`research/rust-port-inventory.json`, `research/rust-port-inventory.overrides.json`, ",
    );
    out.push_str("receipts, native tests, `research/rust-oracle-manifest.json` and any recorded ");
    out.push_str(
        "benchmark report. Do not edit by hand: `port_acceptance --check` fails when stale. ",
    );
    out.push_str("Criteria are `met`, `partial` or `not-recorded` from recorded evidence only; a ");
    out.push_str("receipt note of a limit or deferred path is never promoted to full parity.\n\n");

    let counts = doc.get("counts");
    let num = |section: &str, key: &str| -> u64 {
        counts
            .and_then(|c| c.get(section))
            .and_then(|s| s.get(key))
            .and_then(Json::as_u64)
            .unwrap_or(0)
    };
    let top_num = |key: &str| -> u64 {
        counts
            .and_then(|c| c.get(key))
            .and_then(Json::as_u64)
            .unwrap_or(0)
    };
    out.push_str("## Summary\n\n");
    out.push_str(&format!(
        "- Inventory files: {}\n",
        top_num("inventory_files")
    ));
    out.push_str(&format!(
        "- Ported: {}; retired: {}; pending: {}; acceptance rows: {}\n",
        top_num("ported"),
        top_num("retired"),
        top_num("pending"),
        top_num("acceptance_rows")
    ));
    out.push_str(&format!(
        "- Frozen reference oracles retained permanently: {}\n",
        top_num("frozen_oracles")
    ));
    out.push_str(&format!(
        "- Ready for retirement after acceptance: {}\n",
        top_num("ready_for_retirement")
    ));
    out.push_str(&format!(
        "- Modules blocked by acceptance gaps: {}\n",
        top_num("acceptance_gap_modules")
    ));
    out.push_str(&format!(
        "- Status counts in inventory: {} ported, {} retired, {} pending (derived)\n\n",
        num("inventory_status", "ported"),
        num("inventory_status", "retired"),
        num("inventory_status", "pending")
    ));

    out.push_str("### Criteria status counts\n\n");
    out.push_str("| criterion | all met | all partial | all not-recorded | ported met | ported partial | ported not-recorded |\n");
    out.push_str("|---|---:|---:|---:|---:|---:|---:|\n");
    if let Some(criteria) = counts.and_then(|c| c.get("criteria")) {
        for (id, _, _) in CRITERIA {
            let all = criteria.get("all").and_then(|a| a.get(*id));
            let ported = criteria.get("ported").and_then(|a| a.get(*id));
            let metric = |section: Option<&Json>, key: &str| -> u64 {
                section
                    .and_then(|s| s.get(key))
                    .and_then(Json::as_u64)
                    .unwrap_or(0)
            };
            out.push_str(&format!(
                "| `{id}` | {} | {} | {} | {} | {} | {} |\n",
                metric(all, "met"),
                metric(all, "partial"),
                metric(all, "not_recorded"),
                metric(ported, "met"),
                metric(ported, "partial"),
                metric(ported, "not_recorded")
            ));
        }
    }

    out.push_str("\n### Retirement states\n\n| state | modules |\n|---|---:|\n");
    if let Some(states) = counts
        .and_then(|c| c.get("retirement_states"))
        .and_then(Json::as_obj)
    {
        for (state, value) in states {
            out.push_str(&format!(
                "| `{state}` | {} |\n",
                value.as_u64().unwrap_or(0)
            ));
        }
    }

    out.push_str("\n## Retirement plan\n\n");
    if let Some(plan) = doc.get("retirement_plan") {
        if let Some(policy) = plan.get("policy").and_then(Json::as_str) {
            out.push_str(&format!("{policy}\n\n"));
        }
        if let Some(manifest) = plan.get("frozen_oracle_manifest") {
            out.push_str("### Frozen oracle manifest\n\n");
            out.push_str(&format!(
                "- Path: `{}`\n- SHA-256: `{}`\n- Retained permanently: {} oracle file(s)\n\n",
                manifest.get("path").and_then(Json::as_str).unwrap_or(""),
                manifest.get("sha256").and_then(Json::as_str).unwrap_or(""),
                manifest
                    .get("oracle_count")
                    .and_then(Json::as_u64)
                    .unwrap_or(0)
            ));
            if let Some(retained) = manifest.get("retained").and_then(Json::as_array) {
                out.push_str("| frozen oracle retained |\n|---|\n");
                for path in retained {
                    out.push_str(&format!("| `{}` |\n", path.as_str().unwrap_or("")));
                }
                out.push('\n');
            }
        }
        if let Some(ready) = plan
            .get("ready_for_retirement_after_acceptance")
            .and_then(Json::as_array)
        {
            out.push_str("### Ready for retirement after acceptance\n\n");
            if ready.is_empty() {
                out.push_str("No module currently has all six acceptance criteria recorded.\n\n");
            } else {
                for path in ready {
                    out.push_str(&format!("- `{}`\n", path.as_str().unwrap_or("")));
                }
                out.push('\n');
            }
        }
        if let Some(blockers) = plan.get("blockers") {
            let pending = blockers
                .get("pending_python_tests")
                .and_then(Json::as_array)
                .map(|a| a.len())
                .unwrap_or(0);
            let py_rust = blockers
                .get("python_spawning_rust_tests")
                .and_then(Json::as_array)
                .map(|a| a.len())
                .unwrap_or(0);
            let inline = blockers
                .get("inline_python_exceptions")
                .and_then(Json::as_array)
                .map(|a| a.len())
                .unwrap_or(0);
            let related = blockers
                .get("modules_blocked_by_pending_related_tests")
                .and_then(Json::as_array)
                .map(|a| a.len())
                .unwrap_or(0);
            let gaps = blockers
                .get("modules_blocked_by_acceptance_gaps")
                .and_then(Json::as_array)
                .map(|a| a.len())
                .unwrap_or(0);
            out.push_str("### Remaining blockers\n\n");
            out.push_str(&format!(
                "- Pending Python tests/fixtures: {pending}\n- Python-spawning Rust tests: {py_rust}\n- Inline Python exception lines in active shell/CI surfaces: {inline}\n- Modules blocked by pending related Python tests: {related}\n- Modules blocked by acceptance gaps: {gaps}\n\n"
            ));
            if let Some(items) = blockers
                .get("python_spawning_rust_tests")
                .and_then(Json::as_array)
            {
                if !items.is_empty() {
                    out.push_str(
                        "#### Python-spawning Rust tests\n\n| test file | line(s) |\n|---|---|\n",
                    );
                    for item in items {
                        let lines: Vec<String> = item
                            .get("lines")
                            .and_then(Json::as_array)
                            .map(|a| {
                                a.iter()
                                    .filter_map(Json::as_u64)
                                    .map(|n| n.to_string())
                                    .collect()
                            })
                            .unwrap_or_default();
                        out.push_str(&format!(
                            "| `{}` | {} |\n",
                            item.get("path").and_then(Json::as_str).unwrap_or(""),
                            lines.join(", ")
                        ));
                    }
                    out.push('\n');
                }
            }
            if let Some(items) = blockers
                .get("inline_python_exceptions")
                .and_then(Json::as_array)
            {
                if !items.is_empty() {
                    out.push_str("#### Inline Python exception lines\n\n| surface | line | reason |\n|---|---:|---|\n");
                    for item in items {
                        out.push_str(&format!(
                            "| `{}` | {} | {} |\n",
                            item.get("path").and_then(Json::as_str).unwrap_or(""),
                            item.get("line").and_then(Json::as_u64).unwrap_or(0),
                            item.get("reason").and_then(Json::as_str).unwrap_or("")
                        ));
                    }
                    out.push('\n');
                }
            }
            if let Some(items) = blockers
                .get("pending_python_tests")
                .and_then(Json::as_array)
            {
                if !items.is_empty() {
                    out.push_str("#### Pending Python tests and fixtures\n\n| path | status | phase | kind |\n|---|---|---|---|\n");
                    for item in items {
                        out.push_str(&format!(
                            "| `{}` | {} | {} | {} |\n",
                            item.get("path").and_then(Json::as_str).unwrap_or(""),
                            item.get("status").and_then(Json::as_str).unwrap_or(""),
                            item.get("phase").and_then(Json::as_str).unwrap_or(""),
                            item.get("kind").and_then(Json::as_str).unwrap_or("")
                        ));
                    }
                    out.push('\n');
                }
            }
        }
    }

    if let Some(phases) = doc.get("phase_summary").and_then(Json::as_array) {
        out.push_str("## Batch / phase summary\n\n| phase | files | ported | retired | pending | ready | frozen oracles | blocked |\n|---|---:|---:|---:|---:|---:|---:|---:|\n");
        for phase in phases {
            let g = |key: &str| phase.get(key).and_then(Json::as_u64).unwrap_or(0);
            out.push_str(&format!(
                "| {} | {} | {} | {} | {} | {} | {} | {} |\n",
                phase.get("phase").and_then(Json::as_str).unwrap_or(""),
                g("files"),
                g("ported"),
                g("retired"),
                g("pending"),
                g("ready_for_retirement"),
                g("frozen_oracles"),
                g("blocked")
            ));
        }
        out.push('\n');
    }

    if let Some(rows) = doc.get("rows").and_then(Json::as_array) {
        out.push_str("## Per-module acceptance rows\n\n");
        out.push_str("| path | status | subsystem | phase | behavioural | adversarial | evidence | runtime | measured | retirement | state |\n");
        out.push_str("|---|---|---|---|---|---|---|---|---|---|---|\n");
        for row in rows {
            let criteria = row.get("criteria");
            let c = |id: &str| -> String {
                criteria
                    .and_then(|c| c.get(id))
                    .and_then(|c| c.get("status"))
                    .and_then(Json::as_str)
                    .unwrap_or(STATUS_NOT_RECORDED)
                    .to_string()
            };
            out.push_str(&format!(
                "| `{}` | {} | `{}` | {} | {} | {} | {} | {} | {} | {} | `{}` |\n",
                row.get("path").and_then(Json::as_str).unwrap_or(""),
                row.get("status").and_then(Json::as_str).unwrap_or(""),
                row.get("subsystem").and_then(Json::as_str).unwrap_or(""),
                row.get("phase").and_then(Json::as_str).unwrap_or(""),
                c("behavioural_parity"),
                c("adversarial_parity"),
                c("evidence_parity"),
                c("runtime_independence"),
                c("measured_improvement"),
                c("retirement_state"),
                row.get("retirement_state")
                    .and_then(Json::as_str)
                    .unwrap_or("")
            ));
        }
        out.push('\n');
    }

    out.push_str("Reasons and evidence paths for every criterion are recorded in `research/rust-port-acceptance-matrix.json`.\n");
    out
}

pub struct WriteOutcome {
    pub rows: u64,
    pub ported: u64,
    pub retired: u64,
    pub pending: u64,
    pub json_bytes: u64,
    pub markdown_bytes: u64,
}

fn counts_of(doc: &Json) -> (u64, u64, u64, u64) {
    let counts = doc.get("counts");
    let get = |key: &str| {
        counts
            .and_then(|c| c.get(key))
            .and_then(Json::as_u64)
            .unwrap_or(0)
    };
    (
        get("acceptance_rows"),
        get("ported"),
        get("retired"),
        get("pending"),
    )
}

pub fn write_acceptance(root: &Path) -> Result<WriteOutcome, Vec<String>> {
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
    let (rows, ported, retired, pending) = counts_of(&doc);
    Ok(WriteOutcome {
        rows,
        ported,
        retired,
        pending,
        json_bytes: json_text.len() as u64,
        markdown_bytes: md_text.len() as u64,
    })
}

pub struct CheckResult {
    pub ok: bool,
    pub rows: u64,
    pub ported: u64,
    pub retired: u64,
    pub pending: u64,
    pub json_bytes: u64,
    pub markdown_bytes: u64,
    pub problems: Vec<String>,
}

impl CheckResult {
    pub fn summary(&self) -> String {
        if self.ok {
            format!(
                "PORT_ACCEPTANCE_CHECK_OK rows={} ported={} retired={} pending={} json_bytes={} markdown_bytes={}",
                self.rows,
                self.ported,
                self.retired,
                self.pending,
                self.json_bytes,
                self.markdown_bytes
            )
        } else {
            format!(
                "PORT_ACCEPTANCE_CHECK_FAIL rows={} ported={} retired={} pending={} problems={} json_bytes={} markdown_bytes={}",
                self.rows,
                self.ported,
                self.retired,
                self.pending,
                self.problems.len(),
                self.json_bytes,
                self.markdown_bytes
            )
        }
    }
}

pub fn check_acceptance(root: &Path) -> CheckResult {
    let mut problems = Vec::new();
    let doc = match analyze(root) {
        Ok(doc) => doc,
        Err(err) => {
            return CheckResult {
                ok: false,
                rows: 0,
                ported: 0,
                retired: 0,
                pending: 0,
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
    let (rows, ported, retired, pending) = counts_of(&doc);
    CheckResult {
        ok: problems.is_empty(),
        rows,
        ported,
        retired,
        pending,
        json_bytes: json_text.len() as u64,
        markdown_bytes: md_text.len() as u64,
        problems,
    }
}

const USAGE: &str = "usage: port_acceptance [--root <dir>] [--write | --check | --json]";

pub fn run_cli(args: &[String]) -> i32 {
    let mut root = PathBuf::from(".");
    let mut mode: Option<&str> = None;
    let mut i = 0usize;
    while i < args.len() {
        match args[i].as_str() {
            "--root" => {
                i += 1;
                if i >= args.len() {
                    eprintln!("port_acceptance: --root requires a directory");
                    return 2;
                }
                root = PathBuf::from(&args[i]);
            }
            "--write" => {
                if mode.is_some() {
                    eprintln!("port_acceptance: choose one of --write, --check, --json");
                    return 2;
                }
                mode = Some("write");
            }
            "--check" => {
                if mode.is_some() {
                    eprintln!("port_acceptance: choose one of --write, --check, --json");
                    return 2;
                }
                mode = Some("check");
            }
            "--json" => {
                if mode.is_some() {
                    eprintln!("port_acceptance: choose one of --write, --check, --json");
                    return 2;
                }
                mode = Some("json");
            }
            "-h" | "--help" => {
                println!("{USAGE}");
                return 0;
            }
            other => {
                eprintln!("port_acceptance: unknown argument {other}");
                eprintln!("{USAGE}");
                return 2;
            }
        }
        i += 1;
    }
    if !root.is_dir() {
        eprintln!(
            "port_acceptance: root is not a directory: {}",
            root.display()
        );
        return 1;
    }
    match mode.unwrap_or("check") {
        "write" => match write_acceptance(&root) {
            Ok(outcome) => {
                println!(
                    "PORT_ACCEPTANCE_WRITE_OK rows={} ported={} retired={} pending={} json_bytes={} markdown_bytes={}",
                    outcome.rows,
                    outcome.ported,
                    outcome.retired,
                    outcome.pending,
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
                    eprintln!("PORT_ACCEPTANCE_ERROR {problem}");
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
                eprintln!("PORT_ACCEPTANCE_ERROR {err}");
                1
            }
        },
        _ => {
            let result = check_acceptance(&root);
            if result.ok {
                println!("{}", result.summary());
                0
            } else {
                for problem in &result.problems {
                    eprintln!("PORT_ACCEPTANCE_ERROR {problem}");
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
    fn runtime_command_detection_flags_python_and_external_tools() {
        let (python, external) =
            runtime_commands("let c = Command::new(\"python3\"); let g = Command::new(\"git\");");
        assert!(python);
        assert_eq!(external, vec!["git".to_string()]);

        let (python, external) =
            runtime_commands("let c = Command::new(\"llvm-objdump\"); // python3 only in help");
        assert!(!python);
        assert_eq!(external, vec!["llvm-objdump".to_string()]);
    }

    #[test]
    fn marker_detection_is_case_insensitive_substring_based() {
        let lower = "honest boundary: not exercised";
        assert_eq!(find_marker(lower, LIMIT_MARKERS), Some("not exercised"));
        assert_eq!(
            find_marker("refusal tested", NEGATIVE_MARKERS),
            Some("refus")
        );
    }

    #[test]
    fn pending_kind_classifies_tests_and_fixtures() {
        assert_eq!(pending_kind("tests/test_foo.py"), "test");
        assert_eq!(
            pending_kind("tests/fixtures/sealed/synthetic_compiler.py"),
            "fixture"
        );
        assert_eq!(pending_kind("tools/helper_support.py"), "support");
    }
}

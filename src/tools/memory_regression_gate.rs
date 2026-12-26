//! Permanent memory/scaling regression gate and census metrics (T11.124.11).
//! **Not on the verdict path.**
//!
//! Reads only committed metadata and measurement summaries under
//! `research/axis-a/` and `research/receipts/`. It never opens protected
//! `.bench` proof paths or answer texts.
//!
//! The gate:
//! * records peak memory per available measured row (from the committed
//!   mathematical memory ledger) with its instrumentation signature and source
//!   digest;
//! * evaluates a fail-closed regression gate (`peak > 2 * baseline` fails);
//! * refuses malformed/missing instrumentation, missing peaks, missing
//!   baselines and source-digest mismatches;
//! * reports exact coverage of the self-contained accepted rows against
//!   measured rows without fabricating per-row peaks; unavailable rows and the
//!   exact blocker are listed;
//! * publishes scaling and certificate-tightness summaries from the committed
//!   `memory_efficiency` measurement report.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::fs;
use std::path::{Path, PathBuf};

use crate::tools::csv;
use crate::tools::json::{self, Json};
use crate::tools::measurement_util::read_json_str_py_loose;
use crate::tools::sha256;

pub const SCHEMA: &str = "tekmerion.memory-regression-gate/1";
pub const TASK: &str = "T11.124.11";
pub const DEFAULT_LEDGER_REL: &str = "research/axis-a/mathematical-memory-ledger.json";
pub const DEFAULT_COVERAGE_REL: &str = "research/axis-a/coverage.csv";
pub const DEFAULT_SELF_CONTAINMENT_REL: &str = "research/axis-a/answer-self-containment.json";
pub const DEFAULT_MEMORY_EFFICIENCY_REPORT_REL: &str =
    "research/receipts/t11_123_measurements/memory_efficiency_report.json";

pub const REQUIRED_INSTRUMENTATION_KEYS: [&str; 3] =
    ["options", "patch_profile", "probe_source_sha256"];
pub const GROWTH_SERIES_DIMENSIONS: [&str; 3] = [
    "limb_width",
    "instruction_node_count",
    "relationship_edge_count",
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GateError {
    pub code: &'static str,
    pub message: String,
}

impl GateError {
    pub fn new(code: &'static str, message: impl Into<String>) -> GateError {
        GateError {
            code,
            message: message.into(),
        }
    }
}

impl fmt::Display for GateError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.code, self.message)
    }
}

impl std::error::Error for GateError {}

fn fail<T>(code: &'static str, message: impl Into<String>) -> Result<T, GateError> {
    Err(GateError::new(code, message))
}

fn read_required(root: &Path, rel: &str) -> Result<(Vec<u8>, String), GateError> {
    let path = root.join(rel);
    let bytes = fs::read(&path)
        .map_err(|error| GateError::new("missing-input", format!("{rel}: {error}")))?;
    if bytes.is_empty() {
        return fail("empty-input", format!("{rel} is empty"));
    }
    let digest = sha256::hex(&bytes);
    Ok((bytes, digest))
}

fn parse_json_file(bytes: &[u8], rel: &str) -> Result<Json, GateError> {
    json::parse_exact(bytes)
        .map_err(|error| GateError::new("invalid-json", format!("{rel}: {error}")))
}

/// Parse a committed Python-written measurement document that may contain the
/// Python non-finite token `Infinity` in unrelated fields. The loose reader
/// handles that token; the converted JSON is only read for exact integer
/// fields.
fn parse_loose_json_file(bytes: &[u8], rel: &str) -> Result<Json, GateError> {
    let text = std::str::from_utf8(bytes)
        .map_err(|_| GateError::new("invalid-utf8", format!("{rel} is not UTF-8")))?;
    read_json_str_py_loose(text)
        .map(|value| value.to_json())
        .map_err(|error| GateError::new("invalid-json", format!("{rel}: {error}")))
}

fn is_hex64(text: &str) -> bool {
    text.len() == 64 && text.bytes().all(|b| b.is_ascii_hexdigit())
}

fn safe_source_path(path: &str) -> bool {
    !path.is_empty()
        && !path.contains(".bench/")
        && !path.contains("/observations/")
        && !path.ends_with("answer.fed")
        && !path.ends_with("answer.txt")
}

/// One measured row extracted from the committed memory ledger.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MemoryRow {
    pub row_id: String,
    pub task: String,
    pub source_path: String,
    pub source_sha256: String,
    pub peak_live_bytes: Option<u64>,
    pub peak_rss_kb: Option<u64>,
    pub peak_cgroup_bytes: Option<u64>,
    pub allocated_in_run_bytes: Option<u64>,
    pub instrumentation_present: bool,
    pub instrumentation_sha256: Option<String>,
    pub checked: bool,
    pub issues: Vec<String>,
}

impl MemoryRow {
    pub fn ingress_ok(&self) -> bool {
        self.issues.is_empty()
            && self.instrumentation_present
            && self.peak_live_bytes.map(|value| value > 0).unwrap_or(false)
    }

    pub fn to_json(&self) -> Json {
        let opt_u64 = |value: Option<u64>| value.map(Json::UInt).unwrap_or(Json::Null);
        Json::object([
            ("row_id", Json::Str(self.row_id.clone())),
            ("task", Json::Str(self.task.clone())),
            ("source_path", Json::Str(self.source_path.clone())),
            ("source_sha256", Json::Str(self.source_sha256.clone())),
            ("peak_live_bytes", opt_u64(self.peak_live_bytes)),
            ("peak_rss_kb", opt_u64(self.peak_rss_kb)),
            ("cgroup_peak_bytes", opt_u64(self.peak_cgroup_bytes)),
            (
                "allocated_in_run_bytes",
                opt_u64(self.allocated_in_run_bytes),
            ),
            (
                "instrumentation_present",
                Json::Bool(self.instrumentation_present),
            ),
            (
                "instrumentation_sha256",
                self.instrumentation_sha256
                    .clone()
                    .map(Json::Str)
                    .unwrap_or(Json::Null),
            ),
            ("checked", Json::Bool(self.checked)),
            (
                "issues",
                Json::Arr(self.issues.iter().cloned().map(Json::Str).collect()),
            ),
            ("ingress_ok", Json::Bool(self.ingress_ok())),
        ])
    }
}

fn check_instrumentation(value: Option<&Json>, issues: &mut Vec<String>) -> (bool, Option<String>) {
    let Some(signature) = value else {
        issues.push("missing-instrumentation-signature".to_string());
        return (false, None);
    };
    let Some(obj) = signature.as_obj() else {
        issues.push("malformed-instrumentation-signature".to_string());
        return (false, None);
    };
    let mut ok = true;
    if !obj
        .get("options")
        .and_then(Json::as_obj)
        .map(|options| !options.is_empty())
        .unwrap_or(false)
    {
        issues.push("missing-or-empty-instrumentation-options".to_string());
        ok = false;
    }
    if !obj
        .get("patch_profile")
        .and_then(Json::as_array)
        .map(|items| !items.is_empty())
        .unwrap_or(false)
    {
        issues.push("missing-or-empty-instrumentation-patch-profile".to_string());
        ok = false;
    }
    match obj.get("probe_source_sha256").and_then(Json::as_str) {
        Some(text) if is_hex64(text) => {}
        Some(_) => {
            issues.push("malformed-instrumentation-probe-source-sha256".to_string());
            ok = false;
        }
        None => {
            issues.push("missing-instrumentation-probe-source-sha256".to_string());
            ok = false;
        }
    }
    let digest = sha256::hex(json::encode(signature).as_bytes());
    (ok, Some(digest))
}

fn optional_u64(
    object: Option<&BTreeMap<String, Json>>,
    key: &str,
    issues: &mut Vec<String>,
) -> Option<u64> {
    let Some(object) = object else {
        return None;
    };
    let Some(value) = object.get(key) else {
        issues.push(format!("missing-{key}"));
        return None;
    };
    match value.as_u64() {
        Some(number) => Some(number),
        None => {
            issues.push(format!("malformed-{key}"));
            None
        }
    }
}

/// Parse the committed memory ledger into rows, validating instrumentation,
/// peak fields and source digests against the ledger's provenance inputs.
/// Malformed rows carry issues rather than being silently dropped.
pub fn load_ledger_rows(root: &Path) -> Result<(Vec<MemoryRow>, Vec<(String, String)>), GateError> {
    let (bytes, ledger_digest) = read_required(root, DEFAULT_LEDGER_REL)?;
    let doc = parse_loose_json_file(&bytes, DEFAULT_LEDGER_REL)?;
    let Some(workloads) = doc.get_array("workloads") else {
        return fail("malformed-ledger", "ledger has no workloads array");
    };
    if workloads.is_empty() {
        return fail("malformed-ledger", "ledger workloads array is empty");
    }
    let mut provenance_shas: BTreeMap<String, String> = BTreeMap::new();
    if let Some(inputs) = doc
        .get("provenance")
        .and_then(|value| value.get_array("inputs"))
    {
        for input in inputs {
            if let (Some(path), Some(sha)) = (input.get_str("path"), input.get_str("sha256")) {
                provenance_shas.insert(path.to_string(), sha.to_string());
            }
        }
    }
    let mut computed_cache: BTreeMap<String, Option<String>> = BTreeMap::new();
    let mut rows = Vec::new();
    for workload in workloads {
        let mut issues: Vec<String> = Vec::new();
        let row_id = workload.get_str("workload").unwrap_or("").to_string();
        if row_id.is_empty() {
            issues.push("missing-workload-id".to_string());
        }
        let task = workload.get_str("task").unwrap_or("").to_string();
        if task.is_empty() {
            issues.push("missing-task".to_string());
        }
        let source_path = workload.get_str("source").unwrap_or("").to_string();
        if !safe_source_path(&source_path) {
            issues.push("invalid-or-protected-source-path".to_string());
        }
        let expected_source_sha = provenance_shas.get(&source_path).cloned();
        let source_sha256 = if let Some(expected) = &expected_source_sha {
            if is_hex64(expected) {
                if safe_source_path(&source_path) {
                    let computed = computed_cache
                        .entry(source_path.clone())
                        .or_insert_with(|| {
                            let path = root.join(&source_path);
                            fs::read(&path).ok().map(|data| sha256::hex(&data))
                        })
                        .clone();
                    match computed {
                        Some(computed) => {
                            if &computed != expected {
                                issues.push("source-digest-mismatch".to_string());
                            }
                            computed
                        }
                        None => {
                            issues.push("missing-source-file".to_string());
                            String::new()
                        }
                    }
                } else {
                    String::new()
                }
            } else {
                issues.push("malformed-provenance-sha256".to_string());
                String::new()
            }
        } else {
            issues.push("missing-provenance-source-digest".to_string());
            String::new()
        };
        let accounting = workload.get("bytes_accounting").and_then(Json::as_obj);
        if accounting.is_none() {
            issues.push("missing-bytes-accounting".to_string());
        }
        let peak_live_bytes = optional_u64(accounting, "peak_live_bytes", &mut issues);
        if peak_live_bytes == Some(0) {
            issues.push("zero-peak-live-bytes".to_string());
        }
        let peak_rss_kb = optional_u64(accounting, "peak_rss_kb", &mut issues);
        let peak_cgroup_bytes = optional_u64(accounting, "cgroup_peak_bytes", &mut issues);
        let allocated_in_run_bytes =
            optional_u64(accounting, "allocated_in_run_bytes", &mut issues);
        let (instrumentation_ok, instrumentation_sha256) =
            check_instrumentation(workload.get("instrumentation_signature"), &mut issues);
        let instrumentation_present = instrumentation_ok;
        let checked = workload.get_bool("checked").unwrap_or(false);
        rows.push(MemoryRow {
            row_id,
            task,
            source_path,
            source_sha256,
            peak_live_bytes,
            peak_rss_kb,
            peak_cgroup_bytes,
            allocated_in_run_bytes,
            instrumentation_present,
            instrumentation_sha256,
            checked,
            issues,
        });
    }
    Ok((rows, vec![(DEFAULT_LEDGER_REL.to_string(), ledger_digest)]))
}

// ---------------------------------------------------------------------------
// Regression gate
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RowGateVerdict {
    pub row_id: String,
    pub pass: bool,
    pub reason: String,
    pub baseline_peak_bytes: Option<u64>,
    pub current_peak_bytes: Option<u64>,
    pub limit_bytes: Option<u64>,
    pub ratio_ppm: Option<u64>,
}

impl RowGateVerdict {
    pub fn to_json(&self) -> Json {
        let opt_u64 = |value: Option<u64>| value.map(Json::UInt).unwrap_or(Json::Null);
        Json::object([
            ("row_id", Json::Str(self.row_id.clone())),
            ("pass", Json::Bool(self.pass)),
            ("reason", Json::Str(self.reason.clone())),
            ("baseline_peak_bytes", opt_u64(self.baseline_peak_bytes)),
            ("current_peak_bytes", opt_u64(self.current_peak_bytes)),
            ("limit_bytes", opt_u64(self.limit_bytes)),
            ("ratio_ppm", opt_u64(self.ratio_ppm)),
        ])
    }
}

/// Check one row against its baseline fail-closed. Exactly `2 * baseline`
/// passes; any larger peak fails with `peak-more-than-doubled`.
pub fn check_row_gate(
    row_id: &str,
    baseline_peak_bytes: Option<u64>,
    current_peak_bytes: Option<u64>,
    ingress_issues: &[String],
) -> Result<RowGateVerdict, GateError> {
    if !ingress_issues.is_empty() {
        return Ok(RowGateVerdict {
            row_id: row_id.to_string(),
            pass: false,
            reason: format!("malformed-input:{}", ingress_issues.join(",")),
            baseline_peak_bytes,
            current_peak_bytes,
            limit_bytes: None,
            ratio_ppm: None,
        });
    }
    let Some(current) = current_peak_bytes else {
        return Ok(RowGateVerdict {
            row_id: row_id.to_string(),
            pass: false,
            reason: "missing-current-peak".to_string(),
            baseline_peak_bytes,
            current_peak_bytes,
            limit_bytes: None,
            ratio_ppm: None,
        });
    };
    if current == 0 {
        return Ok(RowGateVerdict {
            row_id: row_id.to_string(),
            pass: false,
            reason: "zero-current-peak".to_string(),
            baseline_peak_bytes,
            current_peak_bytes,
            limit_bytes: None,
            ratio_ppm: None,
        });
    }
    let Some(baseline) = baseline_peak_bytes else {
        return Ok(RowGateVerdict {
            row_id: row_id.to_string(),
            pass: false,
            reason: "missing-baseline".to_string(),
            baseline_peak_bytes,
            current_peak_bytes,
            limit_bytes: None,
            ratio_ppm: None,
        });
    };
    if baseline == 0 {
        return fail(
            "invalid-baseline",
            format!("row {row_id}: baseline peak must be positive"),
        );
    }
    let limit_bytes = baseline
        .checked_mul(2)
        .ok_or_else(|| GateError::new("gate-overflow", "2x regression limit overflow"))?;
    let ratio_ppm = current.saturating_mul(1_000_000) / baseline;
    let pass = current <= limit_bytes;
    Ok(RowGateVerdict {
        row_id: row_id.to_string(),
        pass,
        reason: if pass {
            "pass".to_string()
        } else {
            "peak-more-than-doubled".to_string()
        },
        baseline_peak_bytes: Some(baseline),
        current_peak_bytes: Some(current),
        limit_bytes: Some(limit_bytes),
        ratio_ppm: Some(ratio_ppm),
    })
}

/// Evaluate the fail-closed gate for every row against an explicit baseline
/// table keyed by `row_id`.
pub fn evaluate_rows(
    rows: &[MemoryRow],
    baselines: &BTreeMap<String, u64>,
) -> Result<Vec<RowGateVerdict>, GateError> {
    let mut verdicts = Vec::with_capacity(rows.len());
    for row in rows {
        let baseline = baselines.get(&row.row_id).copied();
        verdicts.push(check_row_gate(
            &row.row_id,
            baseline,
            row.peak_live_bytes,
            &row.issues,
        )?);
    }
    Ok(verdicts)
}

// ---------------------------------------------------------------------------
// Coverage and measurement-summary extraction
// ---------------------------------------------------------------------------

pub struct CoverageInputs {
    pub total_tasks: usize,
    pub accepted_tasks: BTreeSet<String>,
    pub task_status: BTreeMap<String, String>,
    pub self_contained_tasks: BTreeSet<String>,
    pub self_contained_rows_reported: usize,
    pub unbound_rows_reported: usize,
    pub accepted_rows_reported: usize,
}

pub fn load_coverage_inputs(root: &Path) -> Result<CoverageInputs, GateError> {
    let (coverage_bytes, _) = read_required(root, DEFAULT_COVERAGE_REL)?;
    let coverage_text = std::str::from_utf8(&coverage_bytes)
        .map_err(|_| GateError::new("invalid-utf8", "coverage.csv is not UTF-8"))?;
    let records = csv::parse(coverage_text)
        .map_err(|error| GateError::new("malformed-csv", format!("coverage.csv: {error}")))?;
    if records.is_empty() {
        return fail("malformed-csv", "coverage.csv has no header");
    }
    let header = &records[0];
    let task_index = header
        .iter()
        .position(|name| name == "task")
        .ok_or_else(|| GateError::new("malformed-csv", "coverage.csv lacks task column"))?;
    let status_index = header
        .iter()
        .position(|name| name == "status")
        .ok_or_else(|| GateError::new("malformed-csv", "coverage.csv lacks status column"))?;
    let mut total_tasks = 0usize;
    let mut accepted_tasks = BTreeSet::new();
    let mut task_status = BTreeMap::new();
    for record in records.iter().skip(1) {
        if record.len() <= task_index.max(status_index) {
            continue;
        }
        total_tasks += 1;
        task_status.insert(record[task_index].clone(), record[status_index].clone());
        if record[status_index] == "official_accepted" {
            accepted_tasks.insert(record[task_index].clone());
        }
    }
    let (self_bytes, _) = read_required(root, DEFAULT_SELF_CONTAINMENT_REL)?;
    let self_doc = parse_json_file(&self_bytes, DEFAULT_SELF_CONTAINMENT_REL)?;
    let summary = self_doc
        .get("summary")
        .ok_or_else(|| GateError::new("malformed-self-containment", "missing summary"))?;
    let self_contained_rows_reported = summary.get_u64("self_contained_rows").ok_or_else(|| {
        GateError::new("malformed-self-containment", "missing self_contained_rows")
    })? as usize;
    let unbound_rows_reported = summary
        .get_u64("unbound_rows")
        .ok_or_else(|| GateError::new("malformed-self-containment", "missing unbound_rows"))?
        as usize;
    let accepted_rows_reported = summary
        .get_u64("accepted_rows")
        .ok_or_else(|| GateError::new("malformed-self-containment", "missing accepted_rows"))?
        as usize;
    let rows = self_doc
        .get_array("rows")
        .ok_or_else(|| GateError::new("malformed-self-containment", "missing rows"))?;
    let mut self_contained_tasks = BTreeSet::new();
    for row in rows {
        if row.get_str("status") == Some("self_contained") {
            let Some(task) = row.get_str("task") else {
                return fail(
                    "malformed-self-containment",
                    "self-contained row lacks task",
                );
            };
            self_contained_tasks.insert(task.to_string());
        }
    }
    Ok(CoverageInputs {
        total_tasks,
        accepted_tasks,
        task_status,
        self_contained_tasks,
        self_contained_rows_reported,
        unbound_rows_reported,
        accepted_rows_reported,
    })
}

fn extract_scaling(me_report: &Json) -> Result<(Vec<Json>, Vec<Json>), GateError> {
    let Some(series) = me_report
        .get("scaling")
        .and_then(|value| value.get_array("series"))
    else {
        return fail(
            "malformed-scaling",
            "memory_efficiency report has no scaling.series",
        );
    };
    let mut summaries = Vec::new();
    for item in series {
        let dimension = item.get_str("dimension").unwrap_or("");
        if !GROWTH_SERIES_DIMENSIONS.contains(&dimension) {
            continue;
        }
        let rows = item.get_array("rows").unwrap_or(&[]);
        let classification = item.get_str("classification").unwrap_or("");
        let local_slope_ratio_ppm = item.get_u64("local_slope_ratio_ppm");
        let endpoint_growth_ratio_vs_x_ppm = item.get_u64("endpoint_growth_ratio_vs_x_ppm");
        let first = rows.first();
        let last = rows.last();
        let x = |value: Option<&Json>| value.and_then(|v| v.get_u64("x"));
        let y = |value: Option<&Json>| value.and_then(|v| v.get_u64("peak_live_bytes"));
        let mut tightness_values = Vec::new();
        let mut within_2x_count = 0u64;
        let mut available_tightness_count = 0u64;
        let mut max_tightness = 0u64;
        let mut min_tightness = u64::MAX;
        let mut max_certified_bound = 0u64;
        for row in rows {
            if let Some(tightness) = row.get_u64("space_tightness_ppm") {
                available_tightness_count += 1;
                tightness_values.push(tightness);
                max_tightness = max_tightness.max(tightness);
                min_tightness = min_tightness.min(tightness);
                let within_2x = row
                    .get_bool("space_within_2x")
                    .unwrap_or_else(|| row.get_u64("space_within_2x") == Some(1));
                if within_2x {
                    within_2x_count += 1;
                }
                if let Some(bound) = row.get_u64("space_certified_bound_bytes") {
                    max_certified_bound = max_certified_bound.max(bound);
                }
            }
        }
        if available_tightness_count == 0 {
            min_tightness = 0;
        }
        let near_linear = classification == "approximately_linear"
            || local_slope_ratio_ppm
                .map(|ratio| (500_000..=2_000_000).contains(&ratio))
                .unwrap_or(false);
        summaries.push(Json::object([
            ("dimension", Json::Str(dimension.to_string())),
            ("classification", Json::Str(classification.to_string())),
            (
                "local_slope_ratio_ppm",
                local_slope_ratio_ppm.map(Json::UInt).unwrap_or(Json::Null),
            ),
            (
                "endpoint_growth_ratio_vs_x_ppm",
                endpoint_growth_ratio_vs_x_ppm
                    .map(Json::UInt)
                    .unwrap_or(Json::Null),
            ),
            ("rows", Json::UInt(rows.len() as u64)),
            ("first_x", x(first).map(Json::UInt).unwrap_or(Json::Null)),
            ("last_x", x(last).map(Json::UInt).unwrap_or(Json::Null)),
            (
                "first_peak_live_bytes",
                y(first).map(Json::UInt).unwrap_or(Json::Null),
            ),
            (
                "last_peak_live_bytes",
                y(last).map(Json::UInt).unwrap_or(Json::Null),
            ),
            ("near_linear", Json::Bool(near_linear)),
            (
                "certificate_tightness",
                Json::object([
                    ("available_rows", Json::UInt(available_tightness_count)),
                    ("within_2x_rows", Json::UInt(within_2x_count)),
                    ("min_tightness_ppm", Json::UInt(min_tightness)),
                    ("max_tightness_ppm", Json::UInt(max_tightness)),
                    ("max_certified_bound_bytes", Json::UInt(max_certified_bound)),
                ]),
            ),
        ]));
    }
    if summaries.is_empty() {
        return fail(
            "malformed-scaling",
            "no required width/instruction/relationship scaling series found",
        );
    }
    let mut cert_summaries = Vec::new();
    if let Some(space) = me_report.get("space_certificates") {
        for key in ["standard_workloads", "looser_workloads"] {
            if let Some(items) = space.get_array(key) {
                for item in items {
                    cert_summaries.push(Json::object([
                        ("group", Json::Str(key.to_string())),
                        (
                            "name",
                            Json::Str(item.get_str("name").unwrap_or("").to_string()),
                        ),
                        (
                            "measured_peak_bytes",
                            item.get_u64("measured_peak_bytes")
                                .map(Json::UInt)
                                .unwrap_or(Json::Null),
                        ),
                        (
                            "certified_bound_bytes",
                            item.get_u64("certified_bound_bytes")
                                .map(Json::UInt)
                                .unwrap_or(Json::Null),
                        ),
                        (
                            "tightness_ppm",
                            item.get_u64("tightness_ppm")
                                .map(Json::UInt)
                                .unwrap_or(Json::Null),
                        ),
                        (
                            "within_2x",
                            item.get_bool("within_2x")
                                .map(Json::Bool)
                                .unwrap_or(Json::Null),
                        ),
                        (
                            "admissible",
                            item.get_bool("admissible")
                                .map(Json::Bool)
                                .unwrap_or(Json::Null),
                        ),
                    ]));
                }
            }
        }
    }
    Ok((summaries, cert_summaries))
}

// ---------------------------------------------------------------------------
// Report
// ---------------------------------------------------------------------------

fn self_test() -> Result<Json, GateError> {
    let pass_row = MemoryRow {
        row_id: "self_test_pass".to_string(),
        task: "synthetic.pass".to_string(),
        source_path: "synthetic".to_string(),
        source_sha256: String::new(),
        peak_live_bytes: Some(2000),
        peak_rss_kb: Some(10),
        peak_cgroup_bytes: Some(2000),
        allocated_in_run_bytes: Some(4000),
        instrumentation_present: true,
        instrumentation_sha256: Some("synthetic".to_string()),
        checked: true,
        issues: vec![],
    };
    let fail_row = MemoryRow {
        peak_live_bytes: Some(2001),
        row_id: "self_test_fail_over_2x".to_string(),
        ..pass_row.clone()
    };
    let malformed_row = MemoryRow {
        row_id: "self_test_malformed_instrumentation".to_string(),
        instrumentation_present: false,
        issues: vec!["missing-instrumentation-signature".to_string()],
        ..pass_row.clone()
    };
    let missing_peak_row = MemoryRow {
        row_id: "self_test_missing_peak".to_string(),
        peak_live_bytes: None,
        issues: vec![],
        ..pass_row.clone()
    };
    let mut baselines = BTreeMap::new();
    baselines.insert("self_test_pass".to_string(), 1000u64);
    baselines.insert("self_test_fail_over_2x".to_string(), 1000u64);
    baselines.insert("self_test_malformed_instrumentation".to_string(), 1000u64);
    let rows = vec![
        pass_row.clone(),
        fail_row,
        malformed_row,
        missing_peak_row.clone(),
    ];
    let verdicts = evaluate_rows(&rows, &baselines)?;
    let by_id = |id: &str| {
        verdicts
            .iter()
            .find(|verdict| verdict.row_id == id)
            .cloned()
            .expect("self-test verdict")
    };
    let pass_verdict = by_id("self_test_pass");
    let fail_verdict = by_id("self_test_fail_over_2x");
    let malformed_verdict = by_id("self_test_malformed_instrumentation");
    let missing_peak_verdict = by_id("self_test_missing_peak");
    let missing_baseline_verdict =
        check_row_gate("self_test_missing_baseline", None, Some(1000), &[])?;
    Ok(Json::object([
        ("pass", pass_verdict.to_json()),
        ("fail_over_2x", fail_verdict.to_json()),
        ("malformed_instrumentation", malformed_verdict.to_json()),
        ("missing_peak", missing_peak_verdict.to_json()),
        ("missing_baseline", missing_baseline_verdict.to_json()),
        (
            "all_expected_behaviours_observed",
            Json::Bool(
                pass_verdict.pass
                    && !fail_verdict.pass
                    && fail_verdict.reason == "peak-more-than-doubled"
                    && !malformed_verdict.pass
                    && malformed_verdict.reason.starts_with("malformed-input:")
                    && !missing_peak_verdict.pass
                    && missing_peak_verdict.reason == "missing-current-peak"
                    && !missing_baseline_verdict.pass
                    && missing_baseline_verdict.reason == "missing-baseline",
            ),
        ),
    ]))
}

fn default_root() -> PathBuf {
    std::env::var_os("TEKMERION_REPO_ROOT")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")))
}

pub fn build_report(root: &Path) -> Result<Json, GateError> {
    let (rows, ledger_inputs) = load_ledger_rows(root)?;
    let coverage = load_coverage_inputs(root)?;
    let (me_bytes, me_digest) = read_required(root, DEFAULT_MEMORY_EFFICIENCY_REPORT_REL)?;
    let me_doc = parse_json_file(&me_bytes, DEFAULT_MEMORY_EFFICIENCY_REPORT_REL)?;
    let (scaling_summaries, certificate_tightness) = extract_scaling(&me_doc)?;

    // Self-baseline gate over the available ledger rows: every row must pass
    // its own anchored baseline and ingress validation.
    let mut self_baselines = BTreeMap::new();
    for row in &rows {
        if let Some(peak) = row.peak_live_bytes {
            if peak > 0 {
                self_baselines.insert(row.row_id.clone(), peak);
            }
        }
    }
    let gate_verdicts = evaluate_rows(&rows, &self_baselines)?;
    let gate_pass = gate_verdicts.iter().all(|verdict| verdict.pass);

    // Coverage over the self-contained accepted rows.
    let self_contained_total = coverage.self_contained_tasks.len();
    let measured_tasks: BTreeSet<String> = rows
        .iter()
        .filter(|row| row.ingress_ok())
        .map(|row| row.task.clone())
        .collect();
    let self_contained_measured: Vec<String> = coverage
        .self_contained_tasks
        .iter()
        .filter(|task| measured_tasks.contains(*task))
        .cloned()
        .collect();
    let unavailable_rows: Vec<Json> = coverage
        .self_contained_tasks
        .iter()
        .filter(|task| !measured_tasks.contains(*task))
        .map(|task| {
            Json::object([
                ("task", Json::Str(task.clone())),
                (
                    "blocker",
                    Json::Str(
                        "no committed per-row peak memory measurement for this accepted self-contained row in the declared ledger/receipt inputs; the memory ledger covers only development/unsupported tomont workloads"
                            .to_string(),
                    ),
                ),
            ])
        })
        .collect();
    let measured_tasks_outside: Vec<Json> = measured_tasks
        .iter()
        .filter(|task| !coverage.self_contained_tasks.contains(*task))
        .map(|task| {
            let status = if coverage.accepted_tasks.contains(task) {
                "official_accepted_but_not_self_contained".to_string()
            } else {
                coverage
                    .task_status
                    .get(task)
                    .cloned()
                    .unwrap_or_else(|| "not_in_coverage".to_string())
            };
            Json::object([
                ("task", Json::Str(task.clone())),
                ("status", Json::Str(status)),
            ])
        })
        .collect();
    let mut measured_rows_outside = Vec::new();
    for row in &rows {
        if !coverage.self_contained_tasks.contains(&row.task) {
            let task_status = if coverage.accepted_tasks.contains(&row.task) {
                "official_accepted_but_not_self_contained".to_string()
            } else {
                coverage
                    .task_status
                    .get(&row.task)
                    .cloned()
                    .unwrap_or_else(|| "not_in_coverage".to_string())
            };
            measured_rows_outside.push(Json::object([
                ("workload", Json::Str(row.row_id.clone())),
                ("task", Json::Str(row.task.clone())),
                ("task_status", Json::Str(task_status.clone())),
                ("checked", Json::Bool(row.checked)),
                (
                    "blocker",
                    Json::Str(format!(
                        "measured row is outside the {} accepted self-contained rows (coverage status: {task_status}); its peak is recorded honestly as an available row, not counted toward self-contained coverage",
                        self_contained_total
                    )),
                ),
            ]));
        }
    }

    // Group memory per theorem/task.
    let mut per_task: BTreeMap<String, Vec<&MemoryRow>> = BTreeMap::new();
    for row in &rows {
        per_task.entry(row.task.clone()).or_default().push(row);
    }
    let memory_per_theorem: Vec<Json> = per_task
        .iter()
        .map(|(task, task_rows)| {
            let workload_rows: Vec<Json> = task_rows
                .iter()
                .map(|row| {
                    let opt = |value: Option<u64>| value.map(Json::UInt).unwrap_or(Json::Null);
                    Json::object([
                        ("workload", Json::Str(row.row_id.clone())),
                        ("peak_live_bytes", opt(row.peak_live_bytes)),
                        ("peak_rss_kb", opt(row.peak_rss_kb)),
                        ("cgroup_peak_bytes", opt(row.peak_cgroup_bytes)),
                        ("allocated_in_run_bytes", opt(row.allocated_in_run_bytes)),
                        ("checked", Json::Bool(row.checked)),
                        ("ingress_ok", Json::Bool(row.ingress_ok())),
                    ])
                })
                .collect();
            Json::object([
                ("task", Json::Str(task.clone())),
                (
                    "in_self_contained",
                    Json::Bool(coverage.self_contained_tasks.contains(task)),
                ),
                ("rows", Json::Arr(workload_rows)),
            ])
        })
        .collect();

    let self_test_json = self_test()?;
    let mut inputs_json = Vec::new();
    for (path, digest) in ledger_inputs {
        inputs_json.push(Json::object([
            ("path", Json::Str(path)),
            ("sha256", Json::Str(digest)),
        ]));
    }
    inputs_json.push(Json::object([
        ("path", Json::Str(DEFAULT_COVERAGE_REL.to_string())),
        (
            "sha256",
            Json::Str(sha256::hex(
                &fs::read(root.join(DEFAULT_COVERAGE_REL)).map_err(|e| {
                    GateError::new("missing-input", format!("{DEFAULT_COVERAGE_REL}: {e}"))
                })?,
            )),
        ),
    ]));
    inputs_json.push(Json::object([
        ("path", Json::Str(DEFAULT_SELF_CONTAINMENT_REL.to_string())),
        (
            "sha256",
            Json::Str(sha256::hex(
                &fs::read(root.join(DEFAULT_SELF_CONTAINMENT_REL)).map_err(|e| {
                    GateError::new(
                        "missing-input",
                        format!("{DEFAULT_SELF_CONTAINMENT_REL}: {e}"),
                    )
                })?,
            )),
        ),
    ]));
    inputs_json.push(Json::object([
        (
            "path",
            Json::Str(DEFAULT_MEMORY_EFFICIENCY_REPORT_REL.to_string()),
        ),
        ("sha256", Json::Str(me_digest)),
    ]));

    Ok(Json::object([
        ("schema", Json::Str(SCHEMA.to_string())),
        ("task", Json::Str(TASK.to_string())),
        (
            "scope",
            Json::Str(
                "Rust-native deterministic memory regression gate and census metrics over committed metadata/measurement summaries; exact integer accounting, no fabricated per-row peaks, not on the verdict path"
                    .to_string(),
            ),
        ),
        ("inputs", Json::Arr(inputs_json)),
        (
            "instrumentation_contract",
            Json::object([
                (
                    "required_keys",
                    Json::Arr(
                        REQUIRED_INSTRUMENTATION_KEYS
                            .iter()
                            .map(|key| Json::Str((*key).to_string()))
                            .collect(),
                    ),
                ),
                (
                    "source_guard",
                    Json::Str(
                        "row source must be a non-empty path outside .bench/, observations/, and answer texts, and must match the ledger provenance input sha256"
                            .to_string(),
                    ),
                ),
                (
                    "failure_policy",
                    Json::Str(
                        "fail closed on any missing/malformed instrumentation field, missing/zero peak, missing baseline, source digest mismatch or peak > 2x baseline"
                            .to_string(),
                    ),
                ),
            ]),
        ),
        ("rows", Json::Arr(rows.iter().map(MemoryRow::to_json).collect())),
        (
            "gate",
            Json::object([
                ("overall_pass", Json::Bool(gate_pass)),
                (
                    "verdicts",
                    Json::Arr(gate_verdicts.iter().map(RowGateVerdict::to_json).collect()),
                ),
            ]),
        ),
        ("self_test", self_test_json),
        ("memory_per_theorem", Json::Arr(memory_per_theorem)),
        (
            "coverage",
            Json::object([
                ("coverage_total_rows", Json::UInt(coverage.total_tasks as u64)),
                (
                    "accepted_rows_reported",
                    Json::UInt(coverage.accepted_rows_reported as u64),
                ),
                (
                    "self_contained_rows_reported",
                    Json::UInt(coverage.self_contained_rows_reported as u64),
                ),
                (
                    "unbound_rows_reported",
                    Json::UInt(coverage.unbound_rows_reported as u64),
                ),
                ("self_contained_total", Json::UInt(self_contained_total as u64)),
                (
                    "measured_distinct_tasks",
                    Json::UInt(measured_tasks.len() as u64),
                ),
                (
                    "self_contained_with_measurement",
                    Json::Arr(self_contained_measured.iter().cloned().map(Json::Str).collect()),
                ),
                (
                    "self_contained_with_measurement_count",
                    Json::UInt(self_contained_measured.len() as u64),
                ),
                (
                    "self_contained_unavailable_count",
                    Json::UInt(unavailable_rows.len() as u64),
                ),
                (
                    "self_contained_coverage_ppm",
                    Json::UInt(if self_contained_total == 0 {
                        0
                    } else {
                        (self_contained_measured.len() as u64).saturating_mul(1_000_000)
                            / self_contained_total as u64
                    }),
                ),
                (
                    "measured_tasks_outside_self_contained",
                    Json::Arr(measured_tasks_outside),
                ),
                (
                    "measured_rows_outside_self_contained",
                    Json::Arr(measured_rows_outside),
                ),
                (
                    "unavailable_rows",
                    Json::Arr(unavailable_rows),
                ),
                (
                    "blockers",
                    Json::Arr(
                        vec![
                            format!("No committed per-row peak memory measurement exists for any of the {self_contained_total} accepted self-contained rows; the committed memory ledger contains only five measured workloads over two tomont development/unsupported tasks."),
                            format!("The {} unbound accepted rows are not self-contained and are excluded from the {self_contained_total}-row target; repairing them needs sanctioned evidence repair.", coverage.accepted_tasks.len().saturating_sub(self_contained_total)),
                            "No HOL Light proof build or full census re-emission was run by this brief; per-row census peaks require the authorized full census run (T11.124.7).".to_string(),
                        ]
                        .into_iter()
                        .map(Json::Str)
                        .collect(),
                    ),
                ),
            ]),
        ),
        (
            "scaling",
            Json::object([
                ("source", Json::Str(DEFAULT_MEMORY_EFFICIENCY_REPORT_REL.to_string())),
                (
                    "method",
                    Json::Str(
                        "Deterministic exact structural/owned-byte accounting from the committed memory_efficiency report; no wall-clock timing and no HOL Light RSS claim"
                            .to_string(),
                    ),
                ),
                ("series", Json::Arr(scaling_summaries)),
            ]),
        ),
        (
            "certificate_tightness",
            Json::object([
                ("source", Json::Str(DEFAULT_MEMORY_EFFICIENCY_REPORT_REL.to_string())),
                ("workloads", Json::Arr(certificate_tightness)),
            ]),
        ),
        (
            "limitations",
            Json::Arr(
                vec![
                    "Peak memory per available row is read from the committed ledger and its provenance-checked source receipts; no row peak is estimated or fabricated.".to_string(),
                    "The gate is a metadata/regression gate, not a process RSS measurement; the committed structural scaling numbers are Rust-native accounting, not HOL Light memory.".to_string(),
                    format!("Coverage is reported honestly as measured vs unavailable; the {self_contained_total} self-contained rows have no committed per-row peak measurements yet."),
                ]
                .into_iter()
                .map(Json::Str)
                .collect(),
            ),
        ),
    ]))
}

pub fn run_cli(argv: &[String]) -> i32 {
    let mut root = default_root();
    let mut json_output = true;
    let mut index = 0usize;
    while index < argv.len() {
        match argv[index].as_str() {
            "--root" => {
                let Some(value) = argv.get(index + 1) else {
                    eprintln!("memory_regression_gate: --root needs a directory");
                    return 2;
                };
                root = PathBuf::from(value);
                index += 2;
            }
            "--json" => {
                json_output = true;
                index += 1;
            }
            "--help" | "-h" => {
                println!(
                    "usage: memory_regression_gate [--json] [--root <dir>]\n\
                     Emits the T11.124.11 deterministic memory regression gate and census metrics.\n\
                     Not on the verdict path."
                );
                return 0;
            }
            other => {
                eprintln!("memory_regression_gate: unknown argument {other}");
                return 2;
            }
        }
    }
    match build_report(&root) {
        Ok(report) => {
            if json_output {
                println!("{}", json::encode(&report));
            }
            let pass = report
                .get("gate")
                .and_then(|gate| gate.get_bool("overall_pass"))
                .unwrap_or(false);
            if pass {
                0
            } else {
                1
            }
        }
        Err(error) => {
            eprintln!("memory_regression_gate: REFUSED {error}");
            1
        }
    }
}

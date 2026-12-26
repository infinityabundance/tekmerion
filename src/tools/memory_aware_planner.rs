//! Mathematical information-density metrics and memory-aware derivation planner
//! (T11.124.12). **Not on the verdict path.**
//!
//! Deterministic derived metrics are computed from committed facts:
//! `research/axis-a/mathematical-memory-ledger.json`,
//! `research/axis-a/answer-self-containment.json`,
//! `research/axis-a/coverage.csv` and the committed
//! `research/receipts/t11_125_measurements/certificate_ir_measurements.json`.
//! Every metric numerator/denominator is exact integer data from those files;
//! ratios are reported in integer parts-per-million (ppm) or as exact integer
//! pairs. Missing inputs fail closed.
//!
//! The planner ranks supplied candidate derivations by
//!
//! ```text
//!     J(d) = alpha*T(d) + beta*M_peak(d) + gamma*A(d) + delta*S(d)
//! ```
//!
//! with declared integer weights, and refuses fail-closed when candidates do
//! not share the identical `assurance` contract or when a required metric is
//! missing. Every metric carries an explicit `measured` / `predicted`
//! provenance tag; the planner never upgrades a prediction to a measurement.

use std::collections::BTreeSet;
use std::fmt;
use std::fs;
use std::path::{Path, PathBuf};

use crate::tools::csv;
use crate::tools::json::{self, Json};
use crate::tools::measurement_util::read_json_str_py_loose;
use crate::tools::sha256;

pub const SCHEMA: &str = "tekmerion.memory-aware-planner/1";
pub const TASK: &str = "T11.124.12";
pub const DEFAULT_LEDGER_REL: &str = "research/axis-a/mathematical-memory-ledger.json";
pub const DEFAULT_SELF_CONTAINMENT_REL: &str = "research/axis-a/answer-self-containment.json";
pub const DEFAULT_COVERAGE_REL: &str = "research/axis-a/coverage.csv";
pub const DEFAULT_IR_MEASUREMENTS_REL: &str =
    "research/receipts/t11_125_measurements/certificate_ir_measurements.json";

const PPM: u128 = 1_000_000;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlannerError {
    pub code: &'static str,
    pub message: String,
}

impl PlannerError {
    pub fn new(code: &'static str, message: impl Into<String>) -> PlannerError {
        PlannerError {
            code,
            message: message.into(),
        }
    }
}

impl fmt::Display for PlannerError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.code, self.message)
    }
}

impl std::error::Error for PlannerError {}

fn fail<T>(code: &'static str, message: impl Into<String>) -> Result<T, PlannerError> {
    Err(PlannerError::new(code, message))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MetricProvenance {
    Measured,
    Predicted,
}

impl MetricProvenance {
    pub fn token(self) -> &'static str {
        match self {
            MetricProvenance::Measured => "measured",
            MetricProvenance::Predicted => "predicted",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Weights {
    pub alpha: u64,
    pub beta: u64,
    pub gamma: u64,
    pub delta: u64,
}

impl Weights {
    pub fn to_json(self) -> Json {
        Json::object([
            ("alpha", Json::UInt(self.alpha)),
            ("beta", Json::UInt(self.beta)),
            ("gamma", Json::UInt(self.gamma)),
            ("delta", Json::UInt(self.delta)),
        ])
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct CandidateMetrics {
    /// `T(d)`: intermediate terms / derivation work.
    pub t_intermediate_terms: Option<u64>,
    /// `M_peak(d)`: peak memory bytes.
    pub m_peak_memory_bytes: Option<u64>,
    /// `A(d)`: adjudication/assurance cost.
    pub a_assurance_cost: Option<u64>,
    /// `S(d)`: retained structural bytes.
    pub s_retained_structural_bytes: Option<u64>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MetricProvenanceSet {
    pub t: MetricProvenance,
    pub m_peak: MetricProvenance,
    pub a: MetricProvenance,
    pub s: MetricProvenance,
}

impl MetricProvenanceSet {
    pub fn all(provenance: MetricProvenance) -> MetricProvenanceSet {
        MetricProvenanceSet {
            t: provenance,
            m_peak: provenance,
            a: provenance,
            s: provenance,
        }
    }

    pub fn to_json(&self) -> Json {
        Json::object([
            ("t", Json::Str(self.t.token().to_string())),
            ("m_peak", Json::Str(self.m_peak.token().to_string())),
            ("a", Json::Str(self.a.token().to_string())),
            ("s", Json::Str(self.s.token().to_string())),
        ])
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlannerCandidate {
    pub id: String,
    pub assurance: String,
    pub metrics: CandidateMetrics,
    pub provenance: MetricProvenanceSet,
    pub source: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PlannerRefusal {
    EmptyCandidates,
    InvalidCandidateId,
    DuplicateCandidateId {
        id: String,
    },
    MissingAssurance {
        candidate: String,
    },
    NonIdenticalAssurance {
        expected: String,
        found: String,
        candidate: String,
    },
    MissingMetric {
        candidate: String,
        metric: &'static str,
    },
    ScoreOverflow {
        candidate: String,
    },
}

impl fmt::Display for PlannerRefusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            PlannerRefusal::EmptyCandidates => write!(f, "no candidate derivations supplied"),
            PlannerRefusal::InvalidCandidateId => write!(f, "candidate id is empty"),
            PlannerRefusal::DuplicateCandidateId { id } => {
                write!(f, "duplicate candidate id `{id}`")
            }
            PlannerRefusal::MissingAssurance { candidate } => {
                write!(f, "candidate `{candidate}` has an empty assurance contract")
            }
            PlannerRefusal::NonIdenticalAssurance {
                expected,
                found,
                candidate,
            } => write!(
                f,
                "candidate `{candidate}` assurance `{found}` differs from required `{expected}`"
            ),
            PlannerRefusal::MissingMetric { candidate, metric } => {
                write!(f, "candidate `{candidate}` is missing metric `{metric}`")
            }
            PlannerRefusal::ScoreOverflow { candidate } => {
                write!(
                    f,
                    "candidate `{candidate}` score overflowed exact integer range"
                )
            }
        }
    }
}

impl std::error::Error for PlannerRefusal {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RankedCandidate {
    pub rank: usize,
    pub id: String,
    pub assurance: String,
    pub score: u128,
    pub score_terms: [u128; 4],
    pub metrics: CandidateMetrics,
    pub provenance: MetricProvenanceSet,
    pub source: String,
}

impl RankedCandidate {
    pub fn to_json(&self) -> Json {
        Json::object([
            ("rank", Json::UInt(self.rank as u64)),
            ("id", Json::Str(self.id.clone())),
            ("assurance", Json::Str(self.assurance.clone())),
            ("score", Json::Str(self.score.to_string())),
            (
                "score_terms",
                Json::object([
                    ("alpha_t", Json::Str(self.score_terms[0].to_string())),
                    ("beta_m_peak", Json::Str(self.score_terms[1].to_string())),
                    ("gamma_a", Json::Str(self.score_terms[2].to_string())),
                    ("delta_s", Json::Str(self.score_terms[3].to_string())),
                ]),
            ),
            (
                "metrics",
                Json::object([
                    (
                        "t_intermediate_terms",
                        self.metrics
                            .t_intermediate_terms
                            .map(Json::UInt)
                            .unwrap_or(Json::Null),
                    ),
                    (
                        "m_peak_memory_bytes",
                        self.metrics
                            .m_peak_memory_bytes
                            .map(Json::UInt)
                            .unwrap_or(Json::Null),
                    ),
                    (
                        "a_assurance_cost",
                        self.metrics
                            .a_assurance_cost
                            .map(Json::UInt)
                            .unwrap_or(Json::Null),
                    ),
                    (
                        "s_retained_structural_bytes",
                        self.metrics
                            .s_retained_structural_bytes
                            .map(Json::UInt)
                            .unwrap_or(Json::Null),
                    ),
                ]),
            ),
            ("provenance", self.provenance.to_json()),
            ("source", Json::Str(self.source.clone())),
        ])
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlanReport {
    pub weights: Weights,
    pub assurance: String,
    pub ranking: Vec<RankedCandidate>,
    pub all_measured: bool,
    pub mixed_provenance: bool,
}

impl PlanReport {
    pub fn best_id(&self) -> Option<&str> {
        self.ranking.first().map(|candidate| candidate.id.as_str())
    }

    pub fn to_json(&self) -> Json {
        Json::object([
            ("weights", self.weights.to_json()),
            ("assurance", Json::Str(self.assurance.clone())),
            ("all_measured", Json::Bool(self.all_measured)),
            ("mixed_provenance", Json::Bool(self.mixed_provenance)),
            (
                "ranking",
                Json::Arr(self.ranking.iter().map(RankedCandidate::to_json).collect()),
            ),
        ])
    }
}

/// Rank candidate derivations by `J(d)`, refusing missing metrics and any
/// assurance mismatch. Ordering is by ascending exact integer score, with
/// lexicographic candidate id as the deterministic tie-break.
pub fn plan_candidates(
    weights: &Weights,
    candidates: &[PlannerCandidate],
) -> Result<PlanReport, PlannerRefusal> {
    if candidates.is_empty() {
        return Err(PlannerRefusal::EmptyCandidates);
    }
    let mut seen = BTreeSet::new();
    for candidate in candidates {
        if candidate.id.trim().is_empty() {
            return Err(PlannerRefusal::InvalidCandidateId);
        }
        if !seen.insert(candidate.id.clone()) {
            return Err(PlannerRefusal::DuplicateCandidateId {
                id: candidate.id.clone(),
            });
        }
        if candidate.assurance.trim().is_empty() {
            return Err(PlannerRefusal::MissingAssurance {
                candidate: candidate.id.clone(),
            });
        }
    }
    let required_assurance = candidates[0].assurance.clone();
    let mut scored: Vec<RankedCandidate> = Vec::with_capacity(candidates.len());
    for candidate in candidates {
        if candidate.assurance != required_assurance {
            return Err(PlannerRefusal::NonIdenticalAssurance {
                expected: required_assurance,
                found: candidate.assurance.clone(),
                candidate: candidate.id.clone(),
            });
        }
        let require = |value: Option<u64>, metric: &'static str| {
            value.ok_or_else(|| PlannerRefusal::MissingMetric {
                candidate: candidate.id.clone(),
                metric,
            })
        };
        let t = require(
            candidate.metrics.t_intermediate_terms,
            "t_intermediate_terms",
        )?;
        let m = require(candidate.metrics.m_peak_memory_bytes, "m_peak_memory_bytes")?;
        let a = require(candidate.metrics.a_assurance_cost, "a_assurance_cost")?;
        let s = require(
            candidate.metrics.s_retained_structural_bytes,
            "s_retained_structural_bytes",
        )?;
        let mul = |weight: u64, metric: u64| -> Result<u128, PlannerRefusal> {
            (weight as u128).checked_mul(metric as u128).ok_or_else(|| {
                PlannerRefusal::ScoreOverflow {
                    candidate: candidate.id.clone(),
                }
            })
        };
        let terms = [
            mul(weights.alpha, t)?,
            mul(weights.beta, m)?,
            mul(weights.gamma, a)?,
            mul(weights.delta, s)?,
        ];
        let mut score = 0u128;
        for term in terms {
            score = score
                .checked_add(term)
                .ok_or_else(|| PlannerRefusal::ScoreOverflow {
                    candidate: candidate.id.clone(),
                })?;
        }
        scored.push(RankedCandidate {
            rank: 0,
            id: candidate.id.clone(),
            assurance: candidate.assurance.clone(),
            score,
            score_terms: terms,
            metrics: candidate.metrics.clone(),
            provenance: candidate.provenance.clone(),
            source: candidate.source.clone(),
        });
    }
    scored.sort_by(|left, right| {
        left.score
            .cmp(&right.score)
            .then_with(|| left.id.cmp(&right.id))
    });
    for (index, item) in scored.iter_mut().enumerate() {
        item.rank = index + 1;
    }
    let all_measured = scored.iter().all(|candidate| {
        candidate.provenance.t == MetricProvenance::Measured
            && candidate.provenance.m_peak == MetricProvenance::Measured
            && candidate.provenance.a == MetricProvenance::Measured
            && candidate.provenance.s == MetricProvenance::Measured
    });
    let any_predicted = scored.iter().any(|candidate| {
        candidate.provenance.t == MetricProvenance::Predicted
            || candidate.provenance.m_peak == MetricProvenance::Predicted
            || candidate.provenance.a == MetricProvenance::Predicted
            || candidate.provenance.s == MetricProvenance::Predicted
    });
    let mixed_provenance = any_predicted && !all_measured;
    Ok(PlanReport {
        weights: *weights,
        assurance: required_assurance,
        ranking: scored,
        all_measured,
        mixed_provenance,
    })
}

// ---------------------------------------------------------------------------
// Committed-input loading and density metrics
// ---------------------------------------------------------------------------

fn read_required(root: &Path, rel: &str) -> Result<(Vec<u8>, String), PlannerError> {
    let path = root.join(rel);
    let bytes = fs::read(&path)
        .map_err(|error| PlannerError::new("missing-input", format!("{rel}: {error}")))?;
    if bytes.is_empty() {
        return fail("empty-input", format!("{rel} is empty"));
    }
    let digest = sha256::hex(&bytes);
    Ok((bytes, digest))
}

fn parse_json(bytes: &[u8], rel: &str) -> Result<Json, PlannerError> {
    json::parse_exact(bytes)
        .map_err(|error| PlannerError::new("invalid-json", format!("{rel}: {error}")))
}

/// Parse a committed Python-written measurement document that may contain the
/// Python non-finite token `Infinity` in unrelated fields.
fn parse_loose_json(bytes: &[u8], rel: &str) -> Result<Json, PlannerError> {
    let text = std::str::from_utf8(bytes)
        .map_err(|_| PlannerError::new("invalid-utf8", format!("{rel} is not UTF-8")))?;
    read_json_str_py_loose(text)
        .map(|value| value.to_json())
        .map_err(|error| PlannerError::new("invalid-json", format!("{rel}: {error}")))
}

fn ppm_ratio(numerator: u128, denominator: u128) -> u64 {
    if denominator == 0 {
        return 0;
    }
    let value = numerator.saturating_mul(PPM) / denominator;
    value.min(u64::MAX as u128) as u64
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorkloadDensity {
    pub workload: String,
    pub task: String,
    pub checked: bool,
    pub source: String,
    pub peak_live_bytes: Option<u64>,
    pub peak_rss_kb: Option<u64>,
    pub peak_cgroup_bytes: Option<u64>,
    pub allocated_in_run_bytes: Option<u64>,
    pub peak_unique_nodes: Option<u64>,
    pub peak_unique_node_bytes: Option<u64>,
    pub peak_total_nodes: Option<u64>,
    pub max_relationships: Option<u64>,
    pub bytes_per_unique_node_ppm: Option<u64>,
    pub allocated_bytes_per_retained_node_ppm: Option<u64>,
    pub memory_per_established_relationship_ppm: Option<u64>,
    pub structural_sharing_ratio_ppm: Option<u64>,
    pub intermediate_terms_per_final_certificate_ppm: Option<u64>,
    pub tracked_objects: Option<u64>,
    pub retained_at_end_count: Option<u64>,
    pub reclaimed_before_end_count: Option<u64>,
    pub unnecessary_retained_objects: Option<u64>,
    pub repeated_normalisation_work: Option<u64>,
    pub peak_memory_per_completed_proof: Option<u64>,
}

impl WorkloadDensity {
    pub fn to_json(&self) -> Json {
        let opt = |value: Option<u64>| value.map(Json::UInt).unwrap_or(Json::Null);
        Json::object([
            ("workload", Json::Str(self.workload.clone())),
            ("task", Json::Str(self.task.clone())),
            ("checked", Json::Bool(self.checked)),
            ("source", Json::Str(self.source.clone())),
            ("peak_live_bytes", opt(self.peak_live_bytes)),
            ("peak_rss_kb", opt(self.peak_rss_kb)),
            ("peak_cgroup_bytes", opt(self.peak_cgroup_bytes)),
            ("allocated_in_run_bytes", opt(self.allocated_in_run_bytes)),
            ("peak_unique_nodes", opt(self.peak_unique_nodes)),
            ("peak_unique_node_bytes", opt(self.peak_unique_node_bytes)),
            ("peak_total_nodes", opt(self.peak_total_nodes)),
            ("max_relationships", opt(self.max_relationships)),
            (
                "bytes_per_unique_node_ppm",
                opt(self.bytes_per_unique_node_ppm),
            ),
            (
                "allocated_bytes_per_retained_node_ppm",
                opt(self.allocated_bytes_per_retained_node_ppm),
            ),
            (
                "memory_per_established_relationship_ppm",
                opt(self.memory_per_established_relationship_ppm),
            ),
            (
                "structural_sharing_ratio_ppm",
                opt(self.structural_sharing_ratio_ppm),
            ),
            (
                "intermediate_terms_per_final_certificate_ppm",
                self.intermediate_terms_per_final_certificate_ppm
                    .map(Json::UInt)
                    .unwrap_or(Json::Null),
            ),
            ("tracked_objects", opt(self.tracked_objects)),
            ("retained_at_end_count", opt(self.retained_at_end_count)),
            (
                "reclaimed_before_end_count",
                opt(self.reclaimed_before_end_count),
            ),
            (
                "unnecessary_retained_objects",
                opt(self.unnecessary_retained_objects),
            ),
            (
                "repeated_normalisation_work",
                opt(self.repeated_normalisation_work),
            ),
            (
                "peak_memory_per_completed_proof",
                opt(self.peak_memory_per_completed_proof),
            ),
        ])
    }
}

fn get_u64_field(value: Option<&Json>, key: &str) -> Option<u64> {
    value.and_then(|v| v.get_u64(key))
}

/// Extract deterministic information-density metrics for every ledger
/// workload. Every ratio is integer ppm over actual ledger fields; unavailable
/// certificate terms remain null rather than being estimated.
pub fn extract_density(ledger: &Json) -> Result<Vec<WorkloadDensity>, PlannerError> {
    let Some(workloads) = ledger.get_array("workloads") else {
        return fail("malformed-ledger", "ledger has no workloads array");
    };
    if workloads.is_empty() {
        return fail("malformed-ledger", "ledger workloads array is empty");
    }
    let mut out = Vec::with_capacity(workloads.len());
    for workload in workloads {
        let workload_id = workload.get_str("workload").unwrap_or("").to_string();
        let task = workload.get_str("task").unwrap_or("").to_string();
        if workload_id.is_empty() || task.is_empty() {
            return fail("malformed-ledger", "workload entry lacks workload/task");
        }
        let source = workload.get_str("source").unwrap_or("").to_string();
        let checked = workload.get_bool("checked").unwrap_or(false);
        let accounting = workload.get("bytes_accounting");
        let bytes = accounting;
        let peak_live_bytes = get_u64_field(bytes, "peak_live_bytes");
        let peak_rss_kb = get_u64_field(bytes, "peak_rss_kb");
        let peak_cgroup_bytes = get_u64_field(bytes, "cgroup_peak_bytes");
        let allocated_in_run_bytes = get_u64_field(bytes, "allocated_in_run_bytes");
        let hooks = workload.get("scaling_hooks");
        let max_relationships = get_u64_field(hooks, "max_relationships");
        let peak_total_nodes = get_u64_field(hooks, "peak_total_nodes");
        let peak_unique_nodes = get_u64_field(hooks, "peak_unique_nodes");

        // Peak unique-node bytes at the peak unique-node accounting marker.
        let mut max_unique_nodes = 0u64;
        let mut peak_unique_node_bytes = None;
        if let Some(accounting_rows) = workload.get_array("accounting") {
            for row in accounting_rows {
                if let Some(nodes) = row.get_u64("unique_nodes") {
                    if nodes > max_unique_nodes {
                        max_unique_nodes = nodes;
                        peak_unique_node_bytes = row.get_u64("unique_node_bytes");
                    }
                }
            }
        }
        let bytes_per_unique_node_ppm = peak_unique_node_bytes
            .map(|bytes| ppm_ratio(bytes as u128, max_unique_nodes.max(1) as u128));
        let allocated_bytes_per_retained_node_ppm =
            match (allocated_in_run_bytes, peak_unique_nodes) {
                (Some(allocated), Some(nodes)) if nodes > 0 => {
                    Some(ppm_ratio(allocated as u128, nodes as u128))
                }
                _ => None,
            };
        let memory_per_established_relationship_ppm = match (peak_live_bytes, max_relationships) {
            (Some(peak), Some(relationships)) if relationships > 0 => {
                Some(ppm_ratio(peak as u128, relationships as u128))
            }
            _ => None,
        };
        let structural_sharing_ratio_ppm = match (peak_total_nodes, peak_unique_nodes) {
            (Some(total), Some(unique)) if unique > 0 => {
                Some(ppm_ratio(total as u128, unique as u128))
            }
            _ => None,
        };

        let object_ledger = workload.get("object_ledger");
        let tracked_objects = get_u64_field(object_ledger, "tracked_object_count");
        let retained_at_end_count = get_u64_field(object_ledger, "retained_at_end_count");
        let reclaimed_before_end_count = get_u64_field(object_ledger, "reclaimed_before_end_count");
        let unnecessary_retained_objects = retained_at_end_count;

        // Repeated normalisation work: repeated occurrences of the decoded
        // normalisation labels minus their distinct label count.
        let mut norm_occurrences = 0u64;
        let mut norm_labels = BTreeSet::new();
        if let Some(accounting_rows) = workload.get_array("accounting") {
            for row in accounting_rows {
                if let Some(label) = row.get_str("label") {
                    if label.starts_with("bridge:decoded:norm") {
                        norm_occurrences += 1;
                        norm_labels.insert(label.to_string());
                    }
                }
            }
        }
        let repeated_normalisation_work =
            Some(norm_occurrences.saturating_sub(norm_labels.len() as u64));

        let peak_memory_per_completed_proof = if checked { peak_live_bytes } else { None };

        out.push(WorkloadDensity {
            workload: workload_id,
            task,
            checked,
            source,
            peak_live_bytes,
            peak_rss_kb,
            peak_cgroup_bytes,
            allocated_in_run_bytes,
            peak_unique_nodes,
            peak_unique_node_bytes,
            peak_total_nodes,
            max_relationships,
            bytes_per_unique_node_ppm,
            allocated_bytes_per_retained_node_ppm,
            memory_per_established_relationship_ppm,
            structural_sharing_ratio_ppm,
            intermediate_terms_per_final_certificate_ppm: None,
            tracked_objects,
            retained_at_end_count,
            reclaimed_before_end_count,
            unnecessary_retained_objects,
            repeated_normalisation_work,
            peak_memory_per_completed_proof,
        });
    }
    Ok(out)
}

/// Extract certificate-IR density metrics from committed measurement facts.
pub fn extract_certificate_ir_density(ir_measurement: &Json) -> Result<Json, PlannerError> {
    let validation = ir_measurement
        .get("validation")
        .ok_or_else(|| PlannerError::new("malformed-ir-measurements", "missing validation"))?;
    let sharing = ir_measurement
        .get("sharing")
        .ok_or_else(|| PlannerError::new("malformed-ir-measurements", "missing sharing"))?;
    let replay = ir_measurement.get("streaming_replay").ok_or_else(|| {
        PlannerError::new("malformed-ir-measurements", "missing streaming_replay")
    })?;
    let nodes = validation.get_u64("nodes").unwrap_or(0);
    let roots = validation.get_u64("roots").unwrap_or(0);
    let canonical_bytes = validation.get_u64("canonical_bytes").unwrap_or(0);
    let compact_bytes = sharing.get_u64("compact_bytes").unwrap_or(0);
    let expanded_bytes = sharing.get_u64("expanded_bytes").unwrap_or(0);
    let dependency_edges = sharing.get_u64("dependency_edges").unwrap_or(0);
    let reachable_nodes = sharing.get_u64("reachable_nodes").unwrap_or(0);
    let total_allocated_bytes = replay.get_u64("total_allocated_bytes").unwrap_or(0);
    let retained_nodes = replay.get_u64("retained_nodes").unwrap_or(0);
    let intermediate_nodes = nodes.saturating_sub(roots);
    Ok(Json::object([
        ("source", Json::Str(DEFAULT_IR_MEASUREMENTS_REL.to_string())),
        ("nodes", Json::UInt(nodes)),
        ("roots", Json::UInt(roots)),
        ("intermediate_nodes", Json::UInt(intermediate_nodes)),
        (
            "intermediate_terms_per_final_certificate_ppm",
            Json::UInt(ppm_ratio(intermediate_nodes as u128, roots.max(1) as u128)),
        ),
        (
            "bytes_per_unique_node_ppm",
            Json::UInt(ppm_ratio(
                canonical_bytes as u128,
                reachable_nodes.max(1) as u128,
            )),
        ),
        (
            "allocated_bytes_per_retained_node_ppm",
            Json::UInt(ppm_ratio(
                total_allocated_bytes as u128,
                retained_nodes.max(1) as u128,
            )),
        ),
        (
            "structural_sharing_ratio_ppm",
            Json::UInt(ppm_ratio(
                expanded_bytes as u128,
                compact_bytes.max(1) as u128,
            )),
        ),
        (
            "memory_per_established_relationship_ppm",
            Json::UInt(ppm_ratio(
                compact_bytes as u128,
                dependency_edges.max(1) as u128,
            )),
        ),
        (
            "sharing_reduction_ppm",
            Json::UInt(sharing.get_u64("sharing_ratio_ppm").unwrap_or(0)),
        ),
    ]))
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AdjudicatedCoverage {
    pub total_rows: usize,
    pub accepted_rows: usize,
    pub self_contained_rows: usize,
    pub unbound_rows: usize,
    pub distinct_unbound_identifiers: usize,
    pub strict_coverage_ppm: u64,
}

impl AdjudicatedCoverage {
    pub fn to_json(&self) -> Json {
        Json::object([
            ("total_rows", Json::UInt(self.total_rows as u64)),
            ("accepted_rows", Json::UInt(self.accepted_rows as u64)),
            (
                "self_contained_rows",
                Json::UInt(self.self_contained_rows as u64),
            ),
            ("unbound_rows", Json::UInt(self.unbound_rows as u64)),
            (
                "distinct_unbound_identifiers",
                Json::UInt(self.distinct_unbound_identifiers as u64),
            ),
            ("strict_coverage_ppm", Json::UInt(self.strict_coverage_ppm)),
        ])
    }
}

pub fn load_adjudicated_coverage(root: &Path) -> Result<AdjudicatedCoverage, PlannerError> {
    let (coverage_bytes, _) = read_required(root, DEFAULT_COVERAGE_REL)?;
    let coverage_text = std::str::from_utf8(&coverage_bytes)
        .map_err(|_| PlannerError::new("invalid-utf8", "coverage.csv is not UTF-8"))?;
    let records = csv::parse(coverage_text)
        .map_err(|error| PlannerError::new("malformed-csv", format!("coverage.csv: {error}")))?;
    let total_rows = records.len().saturating_sub(1);
    let (self_bytes, _) = read_required(root, DEFAULT_SELF_CONTAINMENT_REL)?;
    let self_doc = parse_json(self_bytes.as_slice(), DEFAULT_SELF_CONTAINMENT_REL)?;
    let summary = self_doc
        .get("summary")
        .ok_or_else(|| PlannerError::new("malformed-self-containment", "missing summary"))?;
    let accepted_rows = summary.get_u64("accepted_rows").unwrap_or(0) as usize;
    let self_contained_rows = summary.get_u64("self_contained_rows").unwrap_or(0) as usize;
    let unbound_rows = summary.get_u64("unbound_rows").unwrap_or(0) as usize;
    let distinct_unbound_identifiers =
        summary.get_u64("distinct_unbound_identifiers").unwrap_or(0) as usize;
    let strict_coverage_ppm = ppm_ratio(self_contained_rows as u128, total_rows.max(1) as u128);
    Ok(AdjudicatedCoverage {
        total_rows,
        accepted_rows,
        self_contained_rows,
        unbound_rows,
        distinct_unbound_identifiers,
        strict_coverage_ppm,
    })
}

// ---------------------------------------------------------------------------
// Report with measured, predicted and refusal demonstrations
// ---------------------------------------------------------------------------

fn candidate_from_workload(
    density: &WorkloadDensity,
    assurance: &str,
    id: &str,
) -> Result<PlannerCandidate, PlannerError> {
    let Some(t) = density.peak_total_nodes else {
        return fail(
            "missing-metric",
            format!("{}: missing peak_total_nodes", density.workload),
        );
    };
    let Some(m) = density.peak_live_bytes else {
        return fail(
            "missing-metric",
            format!("{}: missing peak_live_bytes", density.workload),
        );
    };
    let structural = density
        .peak_total_nodes
        .unwrap_or(0)
        .saturating_sub(density.peak_unique_nodes.unwrap_or(0));
    Ok(PlannerCandidate {
        id: id.to_string(),
        assurance: assurance.to_string(),
        metrics: CandidateMetrics {
            t_intermediate_terms: Some(t),
            m_peak_memory_bytes: Some(m),
            a_assurance_cost: Some(0),
            s_retained_structural_bytes: Some(structural),
        },
        provenance: MetricProvenanceSet::all(MetricProvenance::Measured),
        source: format!("mathematical-memory-ledger:{}", density.workload),
    })
}

fn refusal_json(refusal: &PlannerRefusal) -> Json {
    let code = match refusal {
        PlannerRefusal::EmptyCandidates => "empty-candidates",
        PlannerRefusal::InvalidCandidateId => "invalid-candidate-id",
        PlannerRefusal::DuplicateCandidateId { .. } => "duplicate-candidate-id",
        PlannerRefusal::MissingAssurance { .. } => "missing-assurance",
        PlannerRefusal::NonIdenticalAssurance { .. } => "non-identical-assurance",
        PlannerRefusal::MissingMetric { .. } => "missing-metric",
        PlannerRefusal::ScoreOverflow { .. } => "score-overflow",
    };
    Json::object([
        ("refused", Json::Bool(true)),
        ("code", Json::Str(code.to_string())),
        ("detail", Json::Str(refusal.to_string())),
    ])
}

pub fn build_report(root: &Path) -> Result<Json, PlannerError> {
    let (ledger_bytes, ledger_digest) = read_required(root, DEFAULT_LEDGER_REL)?;
    let ledger = parse_loose_json(&ledger_bytes, DEFAULT_LEDGER_REL)?;
    let (self_bytes, self_digest) = read_required(root, DEFAULT_SELF_CONTAINMENT_REL)?;
    let self_doc = parse_json(&self_bytes, DEFAULT_SELF_CONTAINMENT_REL)?;
    let (coverage_bytes, coverage_digest) = read_required(root, DEFAULT_COVERAGE_REL)?;
    let _ = coverage_bytes;
    let (ir_bytes, ir_digest) = read_required(root, DEFAULT_IR_MEASUREMENTS_REL)?;
    let ir_doc = parse_json(&ir_bytes, DEFAULT_IR_MEASUREMENTS_REL)?;

    let density = extract_density(&ledger)?;
    let ir_density = extract_certificate_ir_density(&ir_doc)?;
    let coverage = load_adjudicated_coverage(root)?;
    let weights = Weights {
        alpha: 1,
        beta: 1,
        gamma: 1,
        delta: 1,
    };

    // 1. Measured ranking over the two completed, checked ledger runs of the
    // same development task (identical assurance contract).
    let checked: Vec<&WorkloadDensity> = density
        .iter()
        .filter(|item| {
            item.checked && item.task == "arm.bignum_tomont_real_p384.P_TOMONT_REAL_P384_CORRECT"
        })
        .collect();
    if checked.len() < 2 {
        return fail(
            "missing-candidate-evidence",
            "expected at least two checked ledger runs for the development p384 task",
        );
    }
    let assurance_checked = "development-kernel-checked:P_TOMONT_REAL_P384_CORRECT";
    let mut checked_candidates = Vec::new();
    for (index, item) in checked.iter().enumerate() {
        checked_candidates.push(candidate_from_workload(
            item,
            assurance_checked,
            &format!("measured:{index}:{}", item.workload),
        )?);
    }
    let measured_plan = plan_candidates(&weights, &checked_candidates)
        .map_err(|refusal| PlannerError::new("planner-refusal", refusal.to_string()))?;
    let measured_plan_json = measured_plan.to_json();

    // 2. Predicted vs measured demonstration with an explicitly declared demo
    // assurance (not a kernel-checked acceptance claim).
    let baseline = checked
        .iter()
        .find(|item| item.workload == "dev_real_p384")
        .copied()
        .unwrap_or(checked[0]);
    let replay = ir_doc.get("streaming_replay").ok_or_else(|| {
        PlannerError::new("malformed-ir-measurements", "missing streaming_replay")
    })?;
    let ir_peak = replay.get_u64("peak_live_bytes").unwrap_or(0);
    let ir_retained = replay.get_u64("retained_bytes").unwrap_or(0);
    if ir_peak == 0 || ir_retained == 0 {
        return fail(
            "malformed-ir-measurements",
            "streaming replay peak/retained bytes must be positive",
        );
    }
    let measured_candidate = candidate_from_workload(
        baseline,
        "declared-demo-identical-assurance",
        "demo_measured_baseline",
    )?;
    let baseline_peak = measured_candidate.metrics.m_peak_memory_bytes.unwrap_or(0);
    let baseline_s = measured_candidate
        .metrics
        .s_retained_structural_bytes
        .unwrap_or(0);
    let predicted_peak =
        ((baseline_peak as u128).saturating_mul(ir_peak as u128) / ir_retained as u128) as u64;
    let predicted_s =
        ((baseline_s as u128).saturating_mul(ir_peak as u128) / ir_retained as u128) as u64;
    let predicted_candidate = PlannerCandidate {
        id: "demo_predicted_streaming_replay".to_string(),
        assurance: "declared-demo-identical-assurance".to_string(),
        metrics: CandidateMetrics {
            t_intermediate_terms: measured_candidate.metrics.t_intermediate_terms,
            m_peak_memory_bytes: Some(predicted_peak),
            a_assurance_cost: Some(0),
            s_retained_structural_bytes: Some(predicted_s),
        },
        provenance: MetricProvenanceSet {
            t: MetricProvenance::Measured,
            m_peak: MetricProvenance::Predicted,
            a: MetricProvenance::Predicted,
            s: MetricProvenance::Predicted,
        },
        source: format!(
            "prediction:ledger:{} x certificate-ir streaming peak/retained ({}/{}); not a checked verdict",
            baseline.workload, ir_peak, ir_retained
        ),
    };
    let predicted_plan =
        plan_candidates(&weights, &[measured_candidate.clone(), predicted_candidate])
            .map_err(|refusal| PlannerError::new("planner-refusal", refusal.to_string()))?;

    // 3. Tie-break demonstration.
    let tie_metrics = CandidateMetrics {
        t_intermediate_terms: Some(10),
        m_peak_memory_bytes: Some(1000),
        a_assurance_cost: Some(0),
        s_retained_structural_bytes: Some(5),
    };
    let tie_candidates = vec![
        PlannerCandidate {
            id: "plan_b".to_string(),
            assurance: "declared-tie-break-assurance".to_string(),
            metrics: tie_metrics.clone(),
            provenance: MetricProvenanceSet::all(MetricProvenance::Measured),
            source: "synthetic-tie-break".to_string(),
        },
        PlannerCandidate {
            id: "plan_a".to_string(),
            assurance: "declared-tie-break-assurance".to_string(),
            metrics: tie_metrics,
            provenance: MetricProvenanceSet::all(MetricProvenance::Measured),
            source: "synthetic-tie-break".to_string(),
        },
    ];
    let tie_plan = plan_candidates(&weights, &tie_candidates)
        .map_err(|refusal| PlannerError::new("planner-refusal", refusal.to_string()))?;

    // 4. Refusal demonstrations.
    let mut mismatched = measured_candidate.clone();
    mismatched.id = "demo_assurance_mismatch".to_string();
    mismatched.assurance = "different-assurance".to_string();
    let assurance_refusal = plan_candidates(&weights, &[measured_candidate.clone(), mismatched])
        .expect_err("assurance mismatch must refuse");
    let mut missing = measured_candidate.clone();
    missing.id = "demo_missing_metric".to_string();
    missing.metrics.m_peak_memory_bytes = None;
    let missing_refusal = plan_candidates(&weights, &[measured_candidate.clone(), missing])
        .expect_err("missing metric must refuse");
    let empty_refusal = plan_candidates(&weights, &[]).expect_err("empty candidates must refuse");

    let mut inputs = Vec::new();
    for (path, digest) in [
        (DEFAULT_LEDGER_REL, ledger_digest),
        (DEFAULT_SELF_CONTAINMENT_REL, self_digest),
        (DEFAULT_COVERAGE_REL, coverage_digest),
        (DEFAULT_IR_MEASUREMENTS_REL, ir_digest),
    ] {
        inputs.push(Json::object([
            ("path", Json::Str(path.to_string())),
            ("sha256", Json::Str(digest)),
        ]));
    }
    let _ = self_doc;

    Ok(Json::object([
        ("schema", Json::Str(SCHEMA.to_string())),
        ("task", Json::Str(TASK.to_string())),
        (
            "scope",
            Json::Str(
                "Rust-native deterministic information-density metrics and memory-aware planner prototype over committed ledger/coverage/certificate-IR facts; exact integers and ppm; measured and predicted inputs are tagged; not on the verdict path"
                    .to_string(),
            ),
        ),
        ("inputs", Json::Arr(inputs)),
        (
            "metric_definitions",
            Json::object([
                (
                    "bytes_per_unique_node_ppm",
                    Json::Str("unique_node_bytes at the peak unique-node marker * 1e6 / unique_nodes at that marker".to_string()),
                ),
                (
                    "allocated_bytes_per_retained_node_ppm",
                    Json::Str("allocated_in_run_bytes * 1e6 / peak_unique_nodes".to_string()),
                ),
                (
                    "memory_per_established_relationship_ppm",
                    Json::Str("peak_live_bytes * 1e6 / max_relationships (ledger scaling hook)".to_string()),
                ),
                (
                    "intermediate_terms_per_final_certificate_ppm",
                    Json::Str("(checked certificate nodes - roots) * 1e6 / roots on the committed certificate-IR measurement; unavailable (null) for ledger workloads that record no final certificate count".to_string()),
                ),
                (
                    "structural_sharing_ratio_ppm",
                    Json::Str("peak_total_nodes * 1e6 / peak_unique_nodes (ledger); expanded_bytes * 1e6 / compact_bytes (certificate IR)".to_string()),
                ),
                (
                    "unnecessary_retained_objects",
                    Json::Str("tracked top-N object-probe count retained at end (ledger object_ledger.retained_at_end_count); 0 is the observed value, not a kernel liveness proof".to_string()),
                ),
                (
                    "repeated_normalisation_work",
                    Json::Str("occurrences of bridge:decoded:norm* labels minus distinct such labels in the ledger accounting stream".to_string()),
                ),
                (
                    "peak_memory_per_completed_proof",
                    Json::Str("peak_live_bytes only when ledger workload has checked=true; null otherwise (no fabricated peak)".to_string()),
                ),
                (
                    "adjudicated_coverage",
                    Json::Str("self_contained_rows * 1e6 / coverage.csv total rows; accepted and unbound rows reported separately".to_string()),
                ),
                (
                    "planner_objective",
                    Json::Str("J(d) = alpha*T(d) + beta*M_peak(d) + gamma*A(d) + delta*S(d), identical assurance required; exact integer score, ascending, lexicographic id tie-break".to_string()),
                ),
            ]),
        ),
        (
            "density",
            Json::object([
                ("workloads", Json::Arr(density.iter().map(WorkloadDensity::to_json).collect())),
                ("certificate_ir", ir_density),
                ("adjudicated_coverage", coverage.to_json()),
                (
                    "ledger_intermediate_terms_blocker",
                    Json::Str(
                        "The committed memory ledger records term/node counts but no final certificate count, so intermediate_terms_per_final_certificate is null for ledger workloads; the certificate-IR measurement supplies the measured value."
                            .to_string(),
                    ),
                ),
            ]),
        ),
        (
            "planner",
            Json::object([
                ("declared_weights", weights.to_json()),
                ("measured_checked_plan", measured_plan_json),
                (
                    "predicted_vs_measured_demo",
                    Json::object([
                        ("assurance_note", Json::Str("declared demonstration assurance only; the predicted candidate is NOT a kernel-checked plan".to_string())),
                        ("plan", predicted_plan.to_json()),
                    ]),
                ),
                ("tie_break_demo", tie_plan.to_json()),
                (
                    "refusal_demos",
                    Json::object([
                        ("non_identical_assurance", refusal_json(&assurance_refusal)),
                        ("missing_metric", refusal_json(&missing_refusal)),
                        ("empty_candidates", refusal_json(&empty_refusal)),
                    ]),
                ),
            ]),
        ),
        (
            "limitations",
            Json::Arr(
                vec![
                    "All ledger density ratios are derived from committed structural/instrumentation facts and are not process RSS or HOL kernel memory claims.".to_string(),
                    "The predicted candidate uses a documented structural ratio from the certificate-IR streaming replay and is labelled predicted; it is not a completed verdict and does not share the kernel-checked assurance contract.".to_string(),
                    "The planner prototype ranks supplied candidates; it is not wired into DSFB discovery or the production emitter.".to_string(),
                    format!(
                        "Only {}/{} accepted coverage is strict self-contained; per-row memory peaks for those {} remain unavailable as recorded in T11.124.11 metrics.",
                        coverage.self_contained_rows, coverage.total_rows, coverage.self_contained_rows
                    ),
                ]
                .into_iter()
                .map(Json::Str)
                .collect(),
            ),
        ),
    ]))
}

pub fn run_cli(argv: &[String]) -> i32 {
    let mut root = std::env::var_os("TEKMERION_REPO_ROOT")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")));
    let mut index = 0usize;
    while index < argv.len() {
        match argv[index].as_str() {
            "--root" => {
                let Some(value) = argv.get(index + 1) else {
                    eprintln!("memory_aware_planner: --root needs a directory");
                    return 2;
                };
                root = PathBuf::from(value);
                index += 2;
            }
            "--json" => {
                index += 1;
            }
            "--help" | "-h" => {
                println!(
                    "usage: memory_aware_planner [--json] [--root <dir>]\n\
                     Emits deterministic T11.124.12 density metrics and planner measurements.\n\
                     Not on the verdict path."
                );
                return 0;
            }
            other => {
                eprintln!("memory_aware_planner: unknown argument {other}");
                return 2;
            }
        }
    }
    match build_report(&root) {
        Ok(report) => {
            println!("{}", json::encode(&report));
            0
        }
        Err(error) => {
            eprintln!("memory_aware_planner: REFUSED {error}");
            1
        }
    }
}

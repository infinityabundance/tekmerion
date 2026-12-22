//! Permanent computational amplification metrics (T11.127.11).
//!
//! **Not on the verdict path.** Deterministic structural accounting for:
//!
//! * representation amplification at declared boundaries
//!   `A_i = memory_after / memory_before` (exact integer ppm from byte counts);
//! * structural sharing (total/unique nodes and bytes);
//! * allocation (allocated bytes vs peak live bytes);
//! * replay (checker/certificate work and retention amplification);
//! * failure retention (post-failure live minus pre-attempt live);
//! * discovery (candidate work per useful relationship);
//! * certificate amplification (intermediate proof representation vs final
//!   evidence).
//!
//! Numbers are derived from committed `memory_efficiency`/memory-ledger/DSFB
//! benchmark data or a small declared structural fixture. All byte counts are
//! structural accounting under the documented models, **not** process RSS; the
//! report says so explicitly. A gate rejects metric regressions.

use std::collections::BTreeMap;
use std::fmt;
use std::fs;
use std::path::Path;

use crate::tools::json::Json;
use crate::tools::measurement_util::read_json_str_py_loose;

pub const SCHEMA: &str = "tekmerion.amplification-metrics/1";
pub const TASK: &str = "T11.127.11";

pub const REPRESENTATION_REPORT_REL: &str =
    "research/receipts/t11_123_measurements/memory_efficiency_report.json";
pub const MEMORY_LEDGER_REL: &str = "research/axis-a/mathematical-memory-ledger.json";
pub const DSFB_BENCHMARK_REL: &str = "research/receipts/xcii734-incremental-dsfb-benchmark.json";

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MetricError {
    Io { path: String, detail: String },
    Malformed { path: String, detail: String },
    MissingField { path: String, field: String },
    InvalidDenominator { metric: String },
}

impl fmt::Display for MetricError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            MetricError::Io { path, detail } => write!(f, "cannot read {path}: {detail}"),
            MetricError::Malformed { path, detail } => {
                write!(f, "malformed JSON in {path}: {detail}")
            }
            MetricError::MissingField { path, field } => {
                write!(f, "missing field {field:?} in {path}")
            }
            MetricError::InvalidDenominator { metric } => {
                write!(f, "zero denominator for metric {metric:?}")
            }
        }
    }
}

impl std::error::Error for MetricError {}

fn err<T>(error: MetricError) -> Result<T, MetricError> {
    Err(error)
}

fn read_json(root: &Path, relative: &str) -> Result<Json, MetricError> {
    let path = root.join(relative);
    let bytes = fs::read(&path).map_err(|error| MetricError::Io {
        path: relative.to_string(),
        detail: error.to_string(),
    })?;
    let text = std::str::from_utf8(&bytes).map_err(|error| MetricError::Malformed {
        path: relative.to_string(),
        detail: error.to_string(),
    })?;
    let parsed = read_json_str_py_loose(text).map_err(|error| MetricError::Malformed {
        path: relative.to_string(),
        detail: error,
    })?;
    Ok(parsed.to_json())
}

fn get_u64<'a>(doc: &'a Json, path: &str, key: &str) -> Result<u64, MetricError> {
    doc.get(key)
        .and_then(Json::as_u64)
        .ok_or_else(|| MetricError::MissingField {
            path: path.to_string(),
            field: key.to_string(),
        })
}

fn get_str<'a>(doc: &'a Json, path: &str, key: &str) -> Result<&'a str, MetricError> {
    doc.get(key)
        .and_then(Json::as_str)
        .ok_or_else(|| MetricError::MissingField {
            path: path.to_string(),
            field: key.to_string(),
        })
}

fn ratio_ppm(after: u64, before: u64, metric: &str) -> Result<u64, MetricError> {
    if before == 0 {
        return err(MetricError::InvalidDenominator {
            metric: metric.to_string(),
        });
    }
    Ok(((after as u128) * 1_000_000 / (before as u128)).min(u64::MAX as u128) as u64)
}

fn reduction_ppm(before: u64, after: u64) -> u64 {
    if before == 0 {
        return 0;
    }
    before.saturating_sub(after).saturating_mul(1_000_000) / before
}

/// One declared representation boundary amplification
/// `A_i = memory_after / memory_before` as exact integer ppm.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BoundaryAmplification {
    pub name: String,
    pub before_representation: String,
    pub after_representation: String,
    pub before_bytes: u64,
    pub after_bytes: u64,
    pub amplification_ppm: u64,
    pub reduction_ppm: u64,
}

impl BoundaryAmplification {
    pub fn derive(
        name: &str,
        before_representation: &str,
        after_representation: &str,
        before_bytes: u64,
        after_bytes: u64,
    ) -> Result<Self, MetricError> {
        let amplification_ppm = ratio_ppm(after_bytes, before_bytes, name)?;
        Ok(BoundaryAmplification {
            name: name.to_string(),
            before_representation: before_representation.to_string(),
            after_representation: after_representation.to_string(),
            before_bytes,
            after_bytes,
            amplification_ppm,
            reduction_ppm: reduction_ppm(before_bytes, after_bytes),
        })
    }

    pub fn to_json(&self) -> Json {
        Json::object([
            ("name", Json::Str(self.name.clone())),
            (
                "before_representation",
                Json::Str(self.before_representation.clone()),
            ),
            (
                "after_representation",
                Json::Str(self.after_representation.clone()),
            ),
            ("before_bytes", Json::UInt(self.before_bytes)),
            ("after_bytes", Json::UInt(self.after_bytes)),
            ("amplification_ppm", Json::UInt(self.amplification_ppm)),
            ("reduction_ppm", Json::UInt(self.reduction_ppm)),
        ])
    }
}

/// A compact snapshot of the permanent metrics used by the regression gate.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AmplificationSnapshot {
    pub label: String,
    pub structural_sharing_ratio_ppm: u64,
    pub allocation_amplification_ppm: u64,
    pub peak_live_bytes: u64,
    pub replay_amplification_ppm: u64,
    pub representation_max_amplification_ppm: u64,
    pub failure_retention_bytes: u64,
    pub discovery_work_per_useful_ppm: u64,
    pub certificate_amplification_ppm: u64,
}

impl AmplificationSnapshot {
    pub fn to_json(&self) -> Json {
        Json::object([
            ("label", Json::Str(self.label.clone())),
            (
                "structural_sharing_ratio_ppm",
                Json::UInt(self.structural_sharing_ratio_ppm),
            ),
            (
                "allocation_amplification_ppm",
                Json::UInt(self.allocation_amplification_ppm),
            ),
            ("peak_live_bytes", Json::UInt(self.peak_live_bytes)),
            (
                "replay_amplification_ppm",
                Json::UInt(self.replay_amplification_ppm),
            ),
            (
                "representation_max_amplification_ppm",
                Json::UInt(self.representation_max_amplification_ppm),
            ),
            (
                "failure_retention_bytes",
                Json::UInt(self.failure_retention_bytes),
            ),
            (
                "discovery_work_per_useful_ppm",
                Json::UInt(self.discovery_work_per_useful_ppm),
            ),
            (
                "certificate_amplification_ppm",
                Json::UInt(self.certificate_amplification_ppm),
            ),
        ])
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AmplificationGateLimits {
    pub structural_sharing_ratio_ppm_max: u64,
    pub allocation_amplification_ppm_max: u64,
    pub replay_amplification_ppm_max: u64,
    pub representation_max_amplification_ppm_max: u64,
    pub failure_retention_bytes_max: u64,
    pub discovery_work_per_useful_ppm_max: u64,
    pub certificate_amplification_ppm_max: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AmplificationGateVerdict {
    pub pass: bool,
    pub reasons: Vec<String>,
    pub baseline: AmplificationSnapshot,
    pub candidate: AmplificationSnapshot,
}

impl AmplificationGateVerdict {
    pub fn to_json(&self) -> Json {
        Json::object([
            ("pass", Json::Bool(self.pass)),
            (
                "reasons",
                Json::Arr(self.reasons.iter().map(|r| Json::Str(r.clone())).collect()),
            ),
            ("baseline", self.baseline.to_json()),
            ("candidate", self.candidate.to_json()),
        ])
    }
}

/// Check that a candidate snapshot neither regresses against the baseline nor
/// exceeds explicit absolute limits. Both checks are deterministic and the
/// verdict is rejected on any regression or limit breach.
pub fn check_amplification_gate(
    baseline: &AmplificationSnapshot,
    candidate: &AmplificationSnapshot,
    limits: &AmplificationGateLimits,
) -> AmplificationGateVerdict {
    let mut reasons = Vec::new();
    let mut check = |name: &str, baseline_value: u64, candidate_value: u64, limit: u64| {
        if candidate_value > baseline_value {
            reasons.push(format!(
                "regression:{name}:candidate={candidate_value}>baseline={baseline_value}"
            ));
        }
        if candidate_value > limit {
            reasons.push(format!(
                "limit:{name}:candidate={candidate_value}>limit={limit}"
            ));
        }
    };
    check(
        "structural_sharing_ratio_ppm",
        baseline.structural_sharing_ratio_ppm,
        candidate.structural_sharing_ratio_ppm,
        limits.structural_sharing_ratio_ppm_max,
    );
    check(
        "allocation_amplification_ppm",
        baseline.allocation_amplification_ppm,
        candidate.allocation_amplification_ppm,
        limits.allocation_amplification_ppm_max,
    );
    check(
        "peak_live_bytes",
        baseline.peak_live_bytes,
        candidate.peak_live_bytes,
        u64::MAX,
    );
    check(
        "replay_amplification_ppm",
        baseline.replay_amplification_ppm,
        candidate.replay_amplification_ppm,
        limits.replay_amplification_ppm_max,
    );
    check(
        "representation_max_amplification_ppm",
        baseline.representation_max_amplification_ppm,
        candidate.representation_max_amplification_ppm,
        limits.representation_max_amplification_ppm_max,
    );
    check(
        "failure_retention_bytes",
        baseline.failure_retention_bytes,
        candidate.failure_retention_bytes,
        limits.failure_retention_bytes_max,
    );
    check(
        "discovery_work_per_useful_ppm",
        baseline.discovery_work_per_useful_ppm,
        candidate.discovery_work_per_useful_ppm,
        limits.discovery_work_per_useful_ppm_max,
    );
    check(
        "certificate_amplification_ppm",
        baseline.certificate_amplification_ppm,
        candidate.certificate_amplification_ppm,
        limits.certificate_amplification_ppm_max,
    );
    AmplificationGateVerdict {
        pass: reasons.is_empty(),
        reasons,
        baseline: baseline.clone(),
        candidate: candidate.clone(),
    }
}

fn declared_representation_fixture() -> Result<Vec<BoundaryAmplification>, MetricError> {
    let rows = [
        (
            "kernel_term_ast_to_compact_ir",
            "kernel_term_ast",
            "compact_certificate_ir",
            4096u64,
            1536u64,
        ),
        (
            "compact_ir_to_canonical_json",
            "compact_certificate_ir",
            "canonical_json_bytes",
            1536,
            2048,
        ),
        (
            "canonical_json_to_evidence_digest",
            "canonical_json_bytes",
            "evidence_sha256_digest",
            2048,
            64,
        ),
    ];
    rows.iter()
        .map(|(name, before_rep, after_rep, before, after)| {
            BoundaryAmplification::derive(name, before_rep, after_rep, *before, *after)
        })
        .collect()
}

fn parse_committed_boundaries(
    root: &Path,
) -> Result<(Vec<BoundaryAmplification>, Vec<Json>), MetricError> {
    let ledger = read_json(root, MEMORY_LEDGER_REL)?;
    let workloads = ledger
        .get_array("workloads")
        .ok_or_else(|| MetricError::MissingField {
            path: MEMORY_LEDGER_REL.to_string(),
            field: "workloads".to_string(),
        })?;
    let mut boundaries = Vec::new();
    let mut summaries = Vec::new();
    for workload in workloads {
        let workload_name = get_str(workload, MEMORY_LEDGER_REL, "workload")?;
        let amplification =
            workload
                .get("amplification")
                .ok_or_else(|| MetricError::MissingField {
                    path: MEMORY_LEDGER_REL.to_string(),
                    field: "amplification".to_string(),
                })?;
        let list = amplification
            .get_array("top_allocation_boundaries")
            .ok_or_else(|| MetricError::MissingField {
                path: MEMORY_LEDGER_REL.to_string(),
                field: "amplification.top_allocation_boundaries".to_string(),
            })?;
        let mut min_ppm = u64::MAX;
        let mut max_ppm = 0u64;
        let mut sum_ppm = 0u128;
        let mut count = 0u64;
        for (index, item) in list.iter().enumerate() {
            let phase = item.get_str("phase").unwrap_or("");
            let from_label = item.get_str("from_label").unwrap_or("");
            let to_label = item.get_str("to_label").unwrap_or("");
            let before = get_u64(item, MEMORY_LEDGER_REL, "live_before_bytes")?;
            let after = get_u64(item, MEMORY_LEDGER_REL, "live_after_bytes")?;
            let name = format!(
                "{workload_name}:{}:{from_label}->{to_label}",
                item.get_seq().unwrap_or(index as u64)
            );
            let boundary = BoundaryAmplification::derive(
                &name,
                &format!("{phase}:{from_label}"),
                &format!("{phase}:{to_label}"),
                before,
                after,
            )?;
            min_ppm = min_ppm.min(boundary.amplification_ppm);
            max_ppm = max_ppm.max(boundary.amplification_ppm);
            sum_ppm += boundary.amplification_ppm as u128;
            count += 1;
            boundaries.push(boundary);
        }
        if count > 0 {
            summaries.push(Json::object([
                ("workload", Json::Str(workload_name.to_string())),
                ("boundaries", Json::UInt(count)),
                ("min_amplification_ppm", Json::UInt(min_ppm)),
                ("max_amplification_ppm", Json::UInt(max_ppm)),
                (
                    "mean_amplification_ppm",
                    Json::UInt((sum_ppm / count as u128) as u64),
                ),
            ]));
        }
    }
    Ok((boundaries, summaries))
}

trait JsonSeqExt {
    fn get_seq(&self) -> Option<u64>;
}

impl JsonSeqExt for Json {
    fn get_seq(&self) -> Option<u64> {
        self.get("from_seq").and_then(Json::as_u64)
    }
}

fn failure_retention_fixture() -> Result<(u64, u64, u64), MetricError> {
    use crate::tools::memory_efficiency::liveness::{analyze_liveness, DepGraph, DepNode};
    // Node 0: established pre-attempt state (size 100).
    // Nodes 1,2: speculative failed-attempt states (size 32 each, no
    // consumer: last use is their own production step, so they are reclaimed
    // at the failure boundary).
    // Node 3: restored established state (size 100) depending only on node 0.
    let graph = DepGraph::new(
        vec![
            DepNode {
                deps: vec![],
                size: 100,
            },
            DepNode {
                deps: vec![0],
                size: 32,
            },
            DepNode {
                deps: vec![1],
                size: 32,
            },
            DepNode {
                deps: vec![0],
                size: 100,
            },
        ],
        vec![3],
    )
    .map_err(|error| MetricError::Malformed {
        path: "failure-retention-fixture".to_string(),
        detail: error.message,
    })?;
    let liveness =
        analyze_liveness(&graph, &[0, 1, 2, 3]).map_err(|error| MetricError::Malformed {
            path: "failure-retention-fixture".to_string(),
            detail: error.message,
        })?;
    // Pre-attempt live state after establishing node 0; post-failure state
    // immediately after the failed speculative steps (node 2) before the
    // restoration step produces node 3. Speculative nodes are reclaimed at
    // their last use, so only the established pre-attempt state remains.
    let pre_attempt = liveness.live_bytes_after_step[0];
    let post_failure = liveness.live_bytes_after_step[2];
    let retention = post_failure.saturating_sub(pre_attempt);
    Ok((pre_attempt, post_failure, retention))
}

/// Build the deterministic amplification report with committed data and a
/// small declared structural fixture.
pub fn build_report(root: &Path) -> Result<Json, MetricError> {
    let report = read_json(root, REPRESENTATION_REPORT_REL)?;

    // Structural / sharing metrics from the committed memory-efficiency report.
    let shared_fixture = report
        .get("dag_sharing")
        .and_then(|d| d.get("shared_fixture"))
        .ok_or_else(|| MetricError::MissingField {
            path: REPRESENTATION_REPORT_REL.to_string(),
            field: "dag_sharing.shared_fixture".to_string(),
        })?;
    let expanded_nodes = get_u64(shared_fixture, REPRESENTATION_REPORT_REL, "expanded_nodes")?;
    let unique_nodes = get_u64(shared_fixture, REPRESENTATION_REPORT_REL, "unique_nodes")?;
    let expanded_bytes = get_u64(shared_fixture, REPRESENTATION_REPORT_REL, "expanded_bytes")?;
    let stored_bytes = get_u64(shared_fixture, REPRESENTATION_REPORT_REL, "stored_bytes")?;
    let sharing_ratio_ppm = get_u64(
        shared_fixture,
        REPRESENTATION_REPORT_REL,
        "sharing_ratio_ppm",
    )?;
    let total_allocated_bytes = get_u64(
        shared_fixture,
        REPRESENTATION_REPORT_REL,
        "total_allocated_bytes",
    )?;
    let peak_live_bytes = get_u64(shared_fixture, REPRESENTATION_REPORT_REL, "peak_live_bytes")?;
    let peak_reduction_ppm = get_u64(
        shared_fixture,
        REPRESENTATION_REPORT_REL,
        "peak_reduction_ppm",
    )?;
    let allocation_amplification_ppm = ratio_ppm(
        total_allocated_bytes,
        peak_live_bytes,
        "allocation_amplification",
    )?;

    // Liveness workload example (unbalanced_branches).
    let liveness_workloads = report
        .get("liveness")
        .and_then(|l| l.get_array("workloads"))
        .ok_or_else(|| MetricError::MissingField {
            path: REPRESENTATION_REPORT_REL.to_string(),
            field: "liveness.workloads".to_string(),
        })?;
    let unbalanced = liveness_workloads
        .iter()
        .find(|w| w.get_str("name") == Some("unbalanced_branches"))
        .or_else(|| liveness_workloads.first())
        .ok_or_else(|| MetricError::MissingField {
            path: REPRESENTATION_REPORT_REL.to_string(),
            field: "liveness.workloads[0]".to_string(),
        })?;
    let unbalanced_name = get_str(unbalanced, REPRESENTATION_REPORT_REL, "name")?;
    let unbalanced_peak = get_u64(unbalanced, REPRESENTATION_REPORT_REL, "peak_live_bytes")?;
    let unbalanced_declaration = get_u64(
        unbalanced,
        REPRESENTATION_REPORT_REL,
        "declaration_peak_bytes",
    )?;
    let unbalanced_allocated = get_u64(
        unbalanced,
        REPRESENTATION_REPORT_REL,
        "total_allocated_bytes",
    )?;
    let unbalanced_reduction =
        get_u64(unbalanced, REPRESENTATION_REPORT_REL, "peak_reduction_ppm")?;

    // Replay / certificate amplification from compact arithmetic replay.
    let compact_replay = report
        .get("proof_replay")
        .and_then(|p| p.get("compact_arithmetic_replay"))
        .ok_or_else(|| MetricError::MissingField {
            path: REPRESENTATION_REPORT_REL.to_string(),
            field: "proof_replay.compact_arithmetic_replay".to_string(),
        })?;
    let boundary_records = get_u64(
        compact_replay,
        REPRESENTATION_REPORT_REL,
        "boundary_records",
    )?;
    let local_steps = get_u64(compact_replay, REPRESENTATION_REPORT_REL, "local_steps")?;
    let links = get_u64(compact_replay, REPRESENTATION_REPORT_REL, "links")?;
    let full_records_bytes = get_u64(
        compact_replay,
        REPRESENTATION_REPORT_REL,
        "full_records_bytes_model",
    )?;
    let serialized_bytes = get_u64(
        compact_replay,
        REPRESENTATION_REPORT_REL,
        "serialized_bytes",
    )?;
    let streaming_retained_bytes = get_u64(
        compact_replay,
        REPRESENTATION_REPORT_REL,
        "streaming_retained_bytes_model",
    )?;
    let replay_sharing_ratio_ppm =
        get_u64(compact_replay, REPRESENTATION_REPORT_REL, "reduction_ppm")?;
    let replay_amplification_ppm =
        ratio_ppm(full_records_bytes, serialized_bytes, "replay_amplification")?;
    let replay_retention_amplification_ppm = ratio_ppm(
        serialized_bytes,
        streaming_retained_bytes,
        "replay_retention_amplification",
    )?;
    let replay_ops = boundary_records
        .saturating_add(local_steps)
        .saturating_add(links);

    // Representation amplification from committed ledger boundaries plus the
    // small declared fixture.
    let (committed_boundaries, boundary_summaries) = parse_committed_boundaries(root)?;
    let declared_boundaries = declared_representation_fixture()?;
    let max_committed_pps = committed_boundaries
        .iter()
        .map(|b| b.amplification_ppm)
        .max()
        .unwrap_or(0);
    let max_declared_pps = declared_boundaries
        .iter()
        .map(|b| b.amplification_ppm)
        .max()
        .unwrap_or(0);
    let representation_max_amplification_ppm = max_committed_pps.max(max_declared_pps);

    // Failure retention structural fixture.
    let (pre_attempt_live, post_failure_live, failure_retention_bytes) =
        failure_retention_fixture()?;

    // Discovery metrics from committed DSFB benchmark.
    let benchmark = read_json(root, DSFB_BENCHMARK_REL)?;
    let systems = benchmark
        .get_array("systems")
        .ok_or_else(|| MetricError::MissingField {
            path: DSFB_BENCHMARK_REL.to_string(),
            field: "systems".to_string(),
        })?;
    let mut discovery_rows = Vec::new();
    let mut total_evaluations = 0u64;
    let mut total_useful = 0u64;
    for (index, system) in systems.iter().enumerate() {
        let system_path = system.get_str("system").unwrap_or("<unknown-system>");
        let accepted = system
            .get_array("accepted")
            .map(|items| items.len() as u64)
            .unwrap_or(0);
        let rejected = get_u64(system, DSFB_BENCHMARK_REL, "rejected_irrelevant")?;
        let evaluations = accepted.saturating_add(rejected);
        let work_per_useful_ppm = if accepted == 0 {
            0
        } else {
            ratio_ppm(evaluations, accepted, "discovery_work_per_useful")?
        };
        total_evaluations = total_evaluations.saturating_add(evaluations);
        total_useful = total_useful.saturating_add(accepted);
        discovery_rows.push(Json::object([
            ("system", Json::Str(system_path.to_string())),
            ("index", Json::UInt(index as u64)),
            ("useful_relationships", Json::UInt(accepted)),
            ("rejected_irrelevant", Json::UInt(rejected)),
            ("candidate_evaluations", Json::UInt(evaluations)),
            ("work_per_useful_ppm", Json::UInt(work_per_useful_ppm)),
        ]));
    }
    let discovery_work_per_useful_ppm = if total_useful == 0 {
        0
    } else {
        ratio_ppm(
            total_evaluations,
            total_useful,
            "discovery_work_per_useful_total",
        )?
    };

    // Certificate amplification: intermediate full proof-record model bytes
    // over final serialized certificate evidence bytes.
    let certificate_amplification_ppm = ratio_ppm(
        full_records_bytes,
        serialized_bytes,
        "certificate_amplification",
    )?;

    let snapshot = AmplificationSnapshot {
        label: "committed_structural_accounting".to_string(),
        structural_sharing_ratio_ppm: sharing_ratio_ppm,
        allocation_amplification_ppm,
        peak_live_bytes,
        replay_amplification_ppm,
        representation_max_amplification_ppm,
        failure_retention_bytes,
        discovery_work_per_useful_ppm,
        certificate_amplification_ppm,
    };
    let limits = AmplificationGateLimits {
        structural_sharing_ratio_ppm_max: u64::MAX,
        allocation_amplification_ppm_max: 10_000_000,
        replay_amplification_ppm_max: 10_000_000,
        representation_max_amplification_ppm_max: 60_000_000,
        failure_retention_bytes_max: 0,
        discovery_work_per_useful_ppm_max: 100_000_000,
        certificate_amplification_ppm_max: 10_000_000,
    };
    let gate_pass = check_amplification_gate(&snapshot, &snapshot, &limits);
    let mut regressed = snapshot.clone();
    regressed.label = "synthetic_regression".to_string();
    regressed.replay_amplification_ppm = snapshot.replay_amplification_ppm.saturating_add(1);
    let gate_regression = check_amplification_gate(&snapshot, &regressed, &limits);

    let committed_boundary_json: Vec<Json> = committed_boundaries
        .iter()
        .map(BoundaryAmplification::to_json)
        .collect();
    let declared_boundary_json: Vec<Json> = declared_boundaries
        .iter()
        .map(BoundaryAmplification::to_json)
        .collect();

    Ok(Json::object([
        ("schema", Json::Str(SCHEMA.to_string())),
        ("task", Json::Str(TASK.to_string())),
        (
            "authority",
            Json::Str(
                "native Rust deterministic structural accounting from committed memory-efficiency/ledger/DSFB data and a small declared fixture; structural bytes are not process RSS and this is not on the verdict path"
                    .to_string(),
            ),
        ),
        (
            "metric_definitions",
            Json::object([
                (
                    "representation_amplification",
                    Json::Str("A_i = memory_after_bytes / memory_before_bytes at a declared boundary, reported as exact integer ppm".to_string()),
                ),
                (
                    "allocation_amplification",
                    Json::Str("total allocated bytes / peak live bytes".to_string()),
                ),
                (
                    "replay_amplification",
                    Json::Str("full proof-record model bytes / serialized certificate bytes (visible replay/certificate work)".to_string()),
                ),
                (
                    "replay_retention_amplification",
                    Json::Str("serialized certificate bytes / streaming retained bytes model".to_string()),
                ),
                (
                    "failure_retention",
                    Json::Str("post-failure live bytes minus pre-attempt live bytes in the declared structural fixture".to_string()),
                ),
                (
                    "discovery_work_per_useful",
                    Json::Str("candidate evaluations per accepted useful relationship (exact ppm)".to_string()),
                ),
                (
                    "certificate_amplification",
                    Json::Str("intermediate full proof-record model bytes / final serialized evidence bytes".to_string()),
                ),
            ]),
        ),
        (
            "structural_sharing",
            Json::object([
                ("source", Json::Str(REPRESENTATION_REPORT_REL.to_string())),
                ("fixture", Json::Str("dag_sharing.shared_fixture".to_string())),
                ("expanded_nodes", Json::UInt(expanded_nodes)),
                ("unique_nodes", Json::UInt(unique_nodes)),
                ("expanded_bytes", Json::UInt(expanded_bytes)),
                ("stored_bytes", Json::UInt(stored_bytes)),
                (
                    "stored_bytes_per_expanded_bytes_ppm",
                    Json::UInt(ratio_ppm(stored_bytes, expanded_bytes, "stored_per_expanded")?),
                ),
                ("sharing_ratio_ppm", Json::UInt(sharing_ratio_ppm)),
            ]),
        ),
        (
            "allocation_and_liveness",
            Json::object([
                ("total_allocated_bytes", Json::UInt(total_allocated_bytes)),
                ("peak_live_bytes", Json::UInt(peak_live_bytes)),
                (
                    "allocation_amplification_ppm",
                    Json::UInt(allocation_amplification_ppm),
                ),
                ("peak_reduction_ppm", Json::UInt(peak_reduction_ppm)),
                (
                    "unbalanced_workload",
                    Json::object([
                        ("name", Json::Str(unbalanced_name.to_string())),
                        ("peak_live_bytes", Json::UInt(unbalanced_peak)),
                        (
                            "declaration_peak_bytes",
                            Json::UInt(unbalanced_declaration),
                        ),
                        ("total_allocated_bytes", Json::UInt(unbalanced_allocated)),
                        (
                            "peak_reduction_ppm",
                            Json::UInt(unbalanced_reduction),
                        ),
                    ]),
                ),
            ]),
        ),
        (
            "replay_and_certificate",
            Json::object([
                ("source", Json::Str(REPRESENTATION_REPORT_REL.to_string())),
                ("replay_ops", Json::UInt(replay_ops)),
                ("boundary_records", Json::UInt(boundary_records)),
                ("local_steps", Json::UInt(local_steps)),
                ("links", Json::UInt(links)),
                ("full_records_bytes_model", Json::UInt(full_records_bytes)),
                ("serialized_bytes", Json::UInt(serialized_bytes)),
                (
                    "streaming_retained_bytes_model",
                    Json::UInt(streaming_retained_bytes),
                ),
                ("replay_amplification_ppm", Json::UInt(replay_amplification_ppm)),
                (
                    "replay_retention_amplification_ppm",
                    Json::UInt(replay_retention_amplification_ppm),
                ),
                (
                    "replay_compaction_reduction_ppm",
                    Json::UInt(replay_sharing_ratio_ppm),
                ),
                (
                    "certificate_amplification_ppm",
                    Json::UInt(certificate_amplification_ppm),
                ),
            ]),
        ),
        (
            "representation_amplification",
            Json::object([
                (
                    "declared_fixture_boundaries",
                    Json::Arr(declared_boundary_json),
                ),
                (
                    "declared_fixture_max_ppm",
                    Json::UInt(max_declared_pps),
                ),
                (
                    "committed_workload_summaries",
                    Json::Arr(boundary_summaries),
                ),
                (
                    "committed_boundary_count",
                    Json::UInt(committed_boundaries.len() as u64),
                ),
                (
                    "committed_boundaries",
                    Json::Arr(committed_boundary_json),
                ),
                (
                    "committed_max_ppm",
                    Json::UInt(max_committed_pps),
                ),
            ]),
        ),
        (
            "failure_retention",
            Json::object([
                ("pre_attempt_live_bytes", Json::UInt(pre_attempt_live)),
                ("post_failure_live_bytes", Json::UInt(post_failure_live)),
                ("failure_retention_bytes", Json::UInt(failure_retention_bytes)),
                (
                    "note",
                    Json::Str(
                        "declared structural fixture; speculative failed-attempt nodes are reclaimed at their last use"
                            .to_string(),
                    ),
                ),
            ]),
        ),
        (
            "discovery",
            Json::object([
                ("source", Json::Str(DSFB_BENCHMARK_REL.to_string())),
                ("systems", Json::Arr(discovery_rows)),
                ("total_candidate_evaluations", Json::UInt(total_evaluations)),
                ("total_useful_relationships", Json::UInt(total_useful)),
                (
                    "work_per_useful_ppm",
                    Json::UInt(discovery_work_per_useful_ppm),
                ),
            ]),
        ),
        (
            "gate",
            Json::object([
                ("baseline", snapshot.to_json()),
                (
                    "limits",
                    Json::object([
                        (
                            "allocation_amplification_ppm_max",
                            Json::UInt(limits.allocation_amplification_ppm_max),
                        ),
                        (
                            "replay_amplification_ppm_max",
                            Json::UInt(limits.replay_amplification_ppm_max),
                        ),
                        (
                            "representation_max_amplification_ppm_max",
                            Json::UInt(limits.representation_max_amplification_ppm_max),
                        ),
                        (
                            "failure_retention_bytes_max",
                            Json::UInt(limits.failure_retention_bytes_max),
                        ),
                        (
                            "discovery_work_per_useful_ppm_max",
                            Json::UInt(limits.discovery_work_per_useful_ppm_max),
                        ),
                        (
                            "certificate_amplification_ppm_max",
                            Json::UInt(limits.certificate_amplification_ppm_max),
                        ),
                    ]),
                ),
                ("self_candidate_pass", Json::Bool(gate_pass.pass)),
                ("self_candidate_verdict", gate_pass.to_json()),
                ("regression_rejected", Json::Bool(!gate_regression.pass)),
                ("regression_verdict", gate_regression.to_json()),
            ]),
        ),
        (
            "limitations",
            Json::Arr(vec![
                Json::Str(
                    "All byte and operation values are structural accounting under declared models, not process RSS or kernel allocation measurements."
                        .to_string(),
                ),
                Json::Str(
                    "Representation boundaries come from the committed mathematical-memory-ledger top_allocation_boundaries (8 per workload) and a small declared fixture; they are not a claim of exhaustive boundary coverage."
                        .to_string(),
                ),
                Json::Str(
                    "Failure retention is measured on a declared synthetic structural graph; no live HOL/proof process was measured."
                        .to_string(),
                ),
                Json::Str(
                    "The discovery metric reads committed DSFB benchmark candidate-evaluation counts; useful relationship counts are recorded accepted counts."
                        .to_string(),
                ),
            ]),
        ),
    ]))
}

/// Convenience helper: canonical metric summary as a map for tests.
pub fn snapshot_map(snapshot: &AmplificationSnapshot) -> BTreeMap<&'static str, u64> {
    BTreeMap::from([
        (
            "structural_sharing_ratio_ppm",
            snapshot.structural_sharing_ratio_ppm,
        ),
        (
            "allocation_amplification_ppm",
            snapshot.allocation_amplification_ppm,
        ),
        ("peak_live_bytes", snapshot.peak_live_bytes),
        (
            "replay_amplification_ppm",
            snapshot.replay_amplification_ppm,
        ),
        (
            "representation_max_amplification_ppm",
            snapshot.representation_max_amplification_ppm,
        ),
        ("failure_retention_bytes", snapshot.failure_retention_bytes),
        (
            "discovery_work_per_useful_ppm",
            snapshot.discovery_work_per_useful_ppm,
        ),
        (
            "certificate_amplification_ppm",
            snapshot.certificate_amplification_ppm,
        ),
    ])
}

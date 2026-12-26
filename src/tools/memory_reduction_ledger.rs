//! Multiplier-integration ledger, anchored completed-run memory ladder and
//! 898/898 coverage tracking (T11.124.13). **Not on the verdict path.**
//!
//! Deterministically maps the mathematical-memory multipliers (snapshots,
//! certified canonicalisation, generalisation, hash-consing, liveness,
//! incremental computation, residual-directed discovery/DSFB, dependency-
//! directed invalidation and memory-aware planning) to tracked tasks, evidence
//! paths, receipts or named blockers; validates that every referenced input
//! exists (fail-closed on missing inputs); anchors the 2x/5x/10x/25x/50x/100x
//! ladder **only** to completed kernel-checked measured runs found in committed
//! receipts; and reports the exact committed 898/898 acceptance and strict
//! self-contained coverage figures without fabrication.

use std::fmt;
use std::fs;
use std::path::{Path, PathBuf};

use crate::tools::json::{self, Json};
use crate::tools::measurement_util::{read_json_str_py_loose, PValue};
use crate::tools::memory_efficiency::liveness::{build_peak_ladder, AnchoredBaseline};
use crate::tools::sha256;

pub const SCHEMA: &str = "tekmerion.memory-reduction-ledger/1";
pub const TASK: &str = "T11.124.13";
pub const DEFAULT_COVERAGE_SUMMARY_REL: &str = "research/axis-a/coverage-summary.json";
pub const DEFAULT_SELF_CONTAINMENT_REL: &str = "research/axis-a/answer-self-containment.json";
pub const PRIORITY_POLICY: &str = "Production verified kernel-checked memory reductions outrank standalone prototypes: one completed 10x reduction beats ten prototypes; standalone prototypes are reported separately and are never used to anchor the production memory ladder or count toward 898/898.";
pub const PRIMARY_ANCHOR_REL: &str = "research/receipts/t11_123_1-measurements/dev_real_p384.json";
pub const PEAK_METRIC_PATH: &str = "parsed.rss_summary.max_peak_bytes";

/// Completed measured runs that may anchor the ladder. Every one must parse,
/// have `checked = true`, a verdict line with `status=checked`, and a positive
/// recorded peak. No baseline is invented.
pub const COMPLETED_RUN_SOURCES: [(&str, &str); 9] = [
    (
        "t11_123_1 dev_real_p384 completed run (documented ~0.39 GB private witness bar)",
        "research/receipts/t11_123_1-measurements/dev_real_p384.json",
    ),
    (
        "t11_123_9 dev_real_p384_final completed run",
        "research/receipts/t11_123_9-measurements/dev_real_p384_final.json",
    ),
    (
        "t11_124_1 dev_real_p384 completed run",
        "research/receipts/t11_124_1-measurements/dev_real_p384.json",
    ),
    (
        "t11_124_3 dev_real_p384_old_matched completed run",
        "research/receipts/t11_124_3-measurements/dev_real_p384_old_matched.json",
    ),
    (
        "t11_124_3 dev_real_p384_current completed run",
        "research/receipts/t11_124_3-measurements/dev_real_p384_current.json",
    ),
    (
        "t11_126_3 dev_real_p384 completed run",
        "research/receipts/t11_126_3-measurements/dev_real_p384.json",
    ),
    (
        "t11_126_5 dev_real_p384_old_linscan_matched completed run",
        "research/receipts/t11_126_5-measurements/dev_real_p384_old_linscan_matched.json",
    ),
    (
        "t11_126_10 dev_real_p384_summary completed run",
        "research/receipts/t11_126_10-measurements/dev_real_p384_summary.json",
    ),
    (
        "t11_126_11 dev_real_p384_final_summary completed run",
        "research/receipts/t11_126_11-measurements/dev_real_p384_final_summary.json",
    ),
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LedgerError {
    pub code: &'static str,
    pub message: String,
}

impl LedgerError {
    pub fn new(code: &'static str, message: impl Into<String>) -> LedgerError {
        LedgerError {
            code,
            message: message.into(),
        }
    }
}

impl fmt::Display for LedgerError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.code, self.message)
    }
}

impl std::error::Error for LedgerError {}

fn fail<T>(code: &'static str, message: impl Into<String>) -> Result<T, LedgerError> {
    Err(LedgerError::new(code, message))
}

fn require_path(root: &Path, rel: &str) -> Result<(), LedgerError> {
    let path = root.join(rel);
    if !path.is_file() {
        return fail(
            "missing-input",
            format!("referenced path is missing: {rel}"),
        );
    }
    Ok(())
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MechanismEntry {
    pub mechanism: &'static str,
    pub description: &'static str,
    pub implementation: &'static [&'static str],
    pub tasks: &'static [&'static str],
    pub evidence: &'static [&'static str],
    pub status: &'static str,
    pub blocker: Option<&'static str>,
}

impl MechanismEntry {
    pub fn to_json(&self) -> Json {
        let list = |items: &[&str]| {
            Json::Arr(
                items
                    .iter()
                    .map(|item| Json::Str((*item).to_string()))
                    .collect(),
            )
        };
        Json::object([
            ("mechanism", Json::Str(self.mechanism.to_string())),
            ("description", Json::Str(self.description.to_string())),
            ("implementation", list(self.implementation)),
            ("tasks", list(self.tasks)),
            ("evidence", list(self.evidence)),
            ("status", Json::Str(self.status.to_string())),
            (
                "blocker",
                self.blocker
                    .map(|text| Json::Str(text.to_string()))
                    .unwrap_or(Json::Null),
            ),
        ])
    }
}

/// Nine multiplier mechanisms mapped to tasks, evidence and named blockers.
pub const MECHANISMS: [MechanismEntry; 9] = [
    MechanismEntry {
        mechanism: "snapshots",
        description: "full mathematical state snapshots with trust fence and deterministic replay/restore",
        implementation: &[
            "src/tools/math_state_snapshot.rs",
            "src/bin/math_state_snapshot.rs",
        ],
        tasks: &["T11.121.8", "T11.119.9", "T11.120.9"],
        evidence: &[
            "research/receipts/xcii757-math-state-snapshots-with-trust-fence.md",
            "research/decisions/0017-full-mathematical-state-snapshots-with-trust-fence.md",
        ],
        status: "native-prototype",
        blocker: Some("Prototype restore/cold ratio is approximately 0.99 and there is no HOL kernel-state serialization; production integration remains open."),
    },
    MechanismEntry {
        mechanism: "certified_canonicalisation",
        description: "proof-preserving canonical equivalence recognition and canonicalisation hooks",
        implementation: &["src/tools/canonical_equivalence.rs"],
        tasks: &["T11.118.11", "T11.118.12"],
        evidence: &[
            "research/receipts/t11_118_canonicalisation_wiring_and_worker_scaling.md",
            "tests/t11_118_11_canonical_equivalence.rs",
        ],
        status: "native-prototype",
        blocker: Some("Canonical identity is an indexing/reuse device, not a semantic equivalence proof; not wired into production emitter admission."),
    },
    MechanismEntry {
        mechanism: "generalisation",
        description: "instance/structural/parametric/compositional certificate reuse and weighted-carry telescope",
        implementation: &[
            "src/tools/certificate_generalisation.rs",
            "tests/t11_125_certificate_generalisation.rs",
        ],
        tasks: &["T11.124.8", "T11.125.2"],
        evidence: &[
            "research/receipts/t11_125_quotient_calculus_and_certificate_ir.md",
            "research/receipts/t11_124_certificates_gates_planner_integration.md",
        ],
        status: "native-prototype-with-selected-production-evidence",
        blocker: Some("Generalisation is measured on fitted/synthetic families; no 898-task certified generalisation is established and bounded-certificate bridge wiring is blocked by active T11.135.1 OCaml WIP."),
    },
    MechanismEntry {
        mechanism: "hash_consing",
        description: "canonical persistent DAG hash-consing, maximal sharing, snapshots and compaction",
        implementation: &[
            "src/tools/memory_efficiency/dag.rs",
            "src/tools/mathematical_transaction.rs",
        ],
        tasks: &["T11.123.3", "T11.126.4"],
        evidence: &[
            "research/receipts/t11_123_memory_foundations.md",
            "research/receipts/t11_126_4-mathematical-transactions.md",
            "tests/t11_123_memory_efficiency.rs",
        ],
        status: "implemented-native-prototype-measured",
        blocker: Some("Measured on native structural fixtures and transactions; not integrated into the emitted HOL Light proof/term pipeline."),
    },
    MechanismEntry {
        mechanism: "liveness_analysis",
        description: "dependency-aware last-use liveness, streaming replay and bounded live state",
        implementation: &["src/tools/memory_efficiency/liveness.rs"],
        tasks: &["T11.123.4", "T11.124.9"],
        evidence: &[
            "research/receipts/t11_123_memory_foundations.md",
            "research/receipts/t11_125_quotient_calculus_and_certificate_ir.md",
            "tests/t11_123_memory_efficiency.rs",
        ],
        status: "implemented-native-prototype-measured",
        blocker: Some("Structural live-state replay is measured natively; emitted HOL Light/OCaml script order and certificate replay production integration remain open (T11.124.9)."),
    },
    MechanismEntry {
        mechanism: "incremental_computation",
        description: "persistent maps, bounded caches, scoped arenas, transaction snapshots and rollback",
        implementation: &[
            "src/tools/mathematical_transaction.rs",
            "src/tools/failure_memory.rs",
        ],
        tasks: &["T11.126.4", "T11.126.5"],
        evidence: &[
            "research/receipts/t11_126_4-mathematical-transactions.md",
        ],
        status: "native-prototype",
        blocker: Some("Transaction/cache prototypes are not wired into the production bridge or emitter; no production memory reduction measured."),
    },
    MechanismEntry {
        mechanism: "residual_directed_discovery_dsfb",
        description: "residual/obstruction-indexed discovery (DSFB) and incremental DSFB benchmarks",
        implementation: &[
            "src/tools/incremental_dsfb_bench.rs",
            "src/tools/dev_dsfb_discovery_discovery.rs",
        ],
        tasks: &["T11.118.16", "T11.126.8"],
        evidence: &[
            "research/receipts/xcii734-incremental-dsfb.md",
            "research/receipts/xcii744-dsfb-discovery.md",
        ],
        status: "native-prototype",
        blocker: Some("DSFB discovery is a prototype with fixtures; production integration with the bounded-certificate bridge and memory-aware planning is not wired."),
    },
    MechanismEntry {
        mechanism: "dependency_directed_invalidation",
        description: "dependency closure and forward dependent-closure invalidation over certificate IR",
        implementation: &[
            "src/tools/certificate_ir.rs",
            "tests/t11_125_certificate_ir.rs",
        ],
        tasks: &["T11.125.3", "T11.125.6"],
        evidence: &[
            "research/receipts/t11_125_quotient_calculus_and_certificate_ir.md",
        ],
        status: "native-prototype",
        blocker: Some("Dependent-closure invalidation exists only as a standalone certificate-IR hook; production snapshot/canonicalisation/DSFB wiring is open."),
    },
    MechanismEntry {
        mechanism: "memory_aware_planning",
        description: "memory-aware derivation planning J(d)=alpha*T+beta*M_peak+gamma*A+delta*S with identical assurance",
        implementation: &[
            "src/tools/memory_aware_planner.rs",
            "src/tools/certificate_ir.rs",
        ],
        tasks: &["T11.124.12", "T11.123.11"],
        evidence: &[
            "research/receipts/t11_124_certificates_gates_planner_integration.md",
            "research/receipts/t11_125_quotient_calculus_and_certificate_ir.md",
        ],
        status: "native-prototype",
        blocker: Some("Planner ranks supplied candidates using committed metrics; it is not wired into DSFB discovery or the production emitter, and predicted metrics are labelled as predictions."),
    },
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompletedRun {
    pub name: String,
    pub source_path: String,
    pub source_sha256: String,
    pub peak_bytes: u64,
    pub checked: bool,
    pub verdict_line: String,
    pub task: String,
}

impl CompletedRun {
    pub fn to_json(&self) -> Json {
        Json::object([
            ("name", Json::Str(self.name.clone())),
            ("source_path", Json::Str(self.source_path.clone())),
            ("source_sha256", Json::Str(self.source_sha256.clone())),
            ("peak_bytes", Json::UInt(self.peak_bytes)),
            ("checked", Json::Bool(self.checked)),
            ("verdict_line", Json::Str(self.verdict_line.clone())),
            ("task", Json::Str(self.task.clone())),
        ])
    }
}

fn pv_path<'a>(value: &'a PValue, path: &[&str]) -> Option<&'a PValue> {
    let mut current = value;
    for key in path {
        current = current.get(key)?;
    }
    Some(current)
}

fn read_completed_run(root: &Path, name: &str, rel: &str) -> Result<CompletedRun, LedgerError> {
    let path = root.join(rel);
    let bytes = fs::read(&path)
        .map_err(|error| LedgerError::new("missing-input", format!("{rel}: {error}")))?;
    let text = std::str::from_utf8(&bytes)
        .map_err(|_| LedgerError::new("invalid-utf8", format!("{rel} is not UTF-8")))?;
    let parsed = read_json_str_py_loose(text)
        .map_err(|error| LedgerError::new("invalid-json", format!("{rel}: {error}")))?;
    let checked = pv_path(&parsed, &["parsed", "checked"])
        .or_else(|| parsed.get("checked"))
        .and_then(PValue::as_bool)
        .unwrap_or(false);
    let verdict_line = pv_path(&parsed, &["parsed", "verdict_line"])
        .or_else(|| parsed.get("verdict_line"))
        .and_then(PValue::as_str)
        .unwrap_or("")
        .to_string();
    let peak_bytes = pv_path(&parsed, &["parsed", "rss_summary", "max_peak_bytes"])
        .or_else(|| pv_path(&parsed, &["rss_summary", "max_peak_bytes"]))
        .and_then(PValue::as_u64)
        .unwrap_or(0);
    let task = pv_path(&parsed, &["meta", "task"])
        .or_else(|| parsed.get("task"))
        .and_then(PValue::as_str)
        .unwrap_or("")
        .to_string();
    if !checked || !verdict_line.contains("status=checked") {
        return fail(
            "incomplete-run",
            format!("{rel} is not a completed kernel-checked run (checked={checked})"),
        );
    }
    if peak_bytes == 0 {
        return fail(
            "missing-peak",
            format!("{rel} has no positive recorded rss_summary.max_peak_bytes"),
        );
    }
    Ok(CompletedRun {
        name: name.to_string(),
        source_path: rel.to_string(),
        source_sha256: sha256::hex(&bytes),
        peak_bytes,
        checked,
        verdict_line,
        task,
    })
}

pub fn load_completed_runs(root: &Path) -> Result<Vec<CompletedRun>, LedgerError> {
    let mut out = Vec::new();
    for (name, rel) in COMPLETED_RUN_SOURCES {
        out.push(read_completed_run(root, name, rel)?);
    }
    Ok(out)
}

fn ppm_ratio(numerator: u128, denominator: u128) -> u64 {
    if denominator == 0 {
        return 0;
    }
    ((numerator.saturating_mul(1_000_000)) / denominator).min(u64::MAX as u128) as u64
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CoverageTracking {
    pub total: u64,
    pub accepted: u64,
    pub unsupported: u64,
    pub official_failure: u64,
    pub superseded: u64,
    pub scanned_rows: u64,
    pub self_contained_rows: u64,
    pub unbound_rows: u64,
    pub distinct_unbound_identifiers: u64,
}

impl CoverageTracking {
    pub fn to_json(&self) -> Json {
        Json::object([
            ("total", Json::UInt(self.total)),
            ("accepted", Json::UInt(self.accepted)),
            ("unsupported", Json::UInt(self.unsupported)),
            ("official_failure", Json::UInt(self.official_failure)),
            ("superseded", Json::UInt(self.superseded)),
            ("scanned_rows", Json::UInt(self.scanned_rows)),
            ("self_contained_rows", Json::UInt(self.self_contained_rows)),
            ("unbound_rows", Json::UInt(self.unbound_rows)),
            (
                "distinct_unbound_identifiers",
                Json::UInt(self.distinct_unbound_identifiers),
            ),
            (
                "accepted_coverage_ppm",
                Json::UInt(ppm_ratio(self.accepted as u128, self.total as u128)),
            ),
            (
                "strict_self_contained_coverage_ppm",
                Json::UInt(ppm_ratio(
                    self.self_contained_rows as u128,
                    self.total as u128,
                )),
            ),
            (
                "objective_898_of_898_met",
                Json::Bool(self.self_contained_rows == self.total && self.total == 898),
            ),
            (
                "remaining_unaccepted",
                Json::UInt(self.total.saturating_sub(self.accepted)),
            ),
            (
                "remaining_to_strict_self_contained_898",
                Json::UInt(self.total.saturating_sub(self.self_contained_rows)),
            ),
        ])
    }
}

pub fn load_coverage_tracking(root: &Path) -> Result<CoverageTracking, LedgerError> {
    let coverage_path = root.join(DEFAULT_COVERAGE_SUMMARY_REL);
    let coverage_bytes = fs::read(&coverage_path).map_err(|error| {
        LedgerError::new(
            "missing-input",
            format!("{DEFAULT_COVERAGE_SUMMARY_REL}: {error}"),
        )
    })?;
    let coverage = json::parse_exact(&coverage_bytes).map_err(|error| {
        LedgerError::new(
            "invalid-json",
            format!("{DEFAULT_COVERAGE_SUMMARY_REL}: {error}"),
        )
    })?;
    let total = coverage.get_u64("total").unwrap_or(0);
    let accepted = coverage.get_u64("official_accepted").unwrap_or(0);
    let unsupported = coverage.get_u64("unsupported").unwrap_or(0);
    let official_failure = coverage.get_u64("official_failure").unwrap_or(0);
    let superseded = coverage.get_u64("superseded").unwrap_or(0);
    if total == 0 {
        return fail(
            "malformed-coverage",
            "coverage-summary total must be positive",
        );
    }
    let self_path = root.join(DEFAULT_SELF_CONTAINMENT_REL);
    let self_bytes = fs::read(&self_path).map_err(|error| {
        LedgerError::new(
            "missing-input",
            format!("{DEFAULT_SELF_CONTAINMENT_REL}: {error}"),
        )
    })?;
    let self_doc = json::parse_exact(&self_bytes).map_err(|error| {
        LedgerError::new(
            "invalid-json",
            format!("{DEFAULT_SELF_CONTAINMENT_REL}: {error}"),
        )
    })?;
    let summary = self_doc
        .get("summary")
        .ok_or_else(|| LedgerError::new("malformed-self-containment", "missing summary"))?;
    let scanned_rows = summary.get_u64("accepted_rows").unwrap_or(0);
    let self_contained_rows = summary.get_u64("self_contained_rows").unwrap_or(0);
    let unbound_rows = summary.get_u64("unbound_rows").unwrap_or(0);
    let distinct_unbound_identifiers = summary.get_u64("distinct_unbound_identifiers").unwrap_or(0);
    Ok(CoverageTracking {
        total,
        accepted,
        unsupported,
        official_failure,
        superseded,
        scanned_rows,
        self_contained_rows,
        unbound_rows,
        distinct_unbound_identifiers,
    })
}

pub fn build_report(root: &Path) -> Result<Json, LedgerError> {
    // Fail closed on any missing referenced implementation/evidence path.
    for entry in &MECHANISMS {
        for path in entry.implementation.iter().chain(entry.evidence.iter()) {
            require_path(root, path)?;
        }
    }
    let mechanisms = Json::Arr(MECHANISMS.iter().map(MechanismEntry::to_json).collect());

    let completed_runs = load_completed_runs(root)?;
    let primary = completed_runs
        .iter()
        .find(|run| run.source_path == PRIMARY_ANCHOR_REL)
        .or_else(|| completed_runs.iter().min_by_key(|run| run.peak_bytes))
        .ok_or_else(|| LedgerError::new("missing-anchor", "no completed measured run available"))?;
    let anchor = AnchoredBaseline {
        name: primary.name.clone(),
        source_path: primary.source_path.clone(),
        source_sha256: primary.source_sha256.clone(),
        metric_path: PEAK_METRIC_PATH.to_string(),
        baseline_bytes: primary.peak_bytes,
    };
    let ladder = build_peak_ladder(&anchor)
        .map_err(|error| LedgerError::new("ladder-refused", error.message))?;
    let ladder_json = Json::object([
        ("anchor", Json::object([
            ("name", Json::Str(ladder.anchor.name.clone())),
            ("source_path", Json::Str(ladder.anchor.source_path.clone())),
            ("source_sha256", Json::Str(ladder.anchor.source_sha256.clone())),
            ("metric_path", Json::Str(ladder.anchor.metric_path.clone())),
            ("baseline_bytes", Json::UInt(ladder.anchor.baseline_bytes)),
        ])),
        (
            "rungs",
            Json::Arr(
                ladder
                    .rungs
                    .iter()
                    .map(|rung| {
                        Json::object([
                            ("multiplier", Json::UInt(rung.multiplier)),
                            ("bytes", Json::UInt(rung.bytes)),
                        ])
                    })
                    .collect(),
            ),
        ),
        (
            "anchor_policy",
            Json::Str(
                "Only completed measured runs with checked=true and verdict status=checked are anchored; the documented ~0.39 GB private witness run is the primary bar. No baseline is invented and incomplete/resource-limited runs are never anchored."
                    .to_string(),
            ),
        ),
    ]);

    let coverage = load_coverage_tracking(root)?;
    let completed_json = Json::Arr(completed_runs.iter().map(CompletedRun::to_json).collect());

    Ok(Json::object([
        ("schema", Json::Str(SCHEMA.to_string())),
        ("task", Json::Str(TASK.to_string())),
        (
            "scope",
            Json::Str(
                "Rust-native deterministic integration ledger mapping memory multipliers to tasks, evidence and named blockers, anchored only to completed kernel-checked measured runs, with committed 898/898 acceptance/strict coverage tracking; not on the verdict path"
                    .to_string(),
            ),
        ),
        ("priority_policy", Json::Str(PRIORITY_POLICY.to_string())),
        ("mechanisms", mechanisms),
        (
            "anchored_memory_ladder",
            Json::object([
                ("primary_ladder", ladder_json),
                ("completed_measured_runs", completed_json),
                (
                    "sub_gigabyte_target_bytes",
                    Json::UInt(1_000_000_000),
                ),
                (
                    "primary_anchor_sub_gigabyte",
                    Json::Bool(primary.peak_bytes < 1_000_000_000),
                ),
            ]),
        ),
        (
            "coverage_898_tracking",
            Json::object([
                ("objective", Json::Str("898/898 kernel-checked accepted task coverage; strict self-contained coverage is reported separately".to_string())),
                ("current", coverage.to_json()),
                (
                    "note",
                    Json::Str(
                        "Figures are read from committed research/axis-a/coverage-summary.json and answer-self-containment.json; no accepted/strict count was fabricated or incremented by this ledger."
                            .to_string(),
                    ),
                ),
            ]),
        ),
        (
            "production_priority",
            Json::object([
                ("statement", Json::Str(PRIORITY_POLICY.to_string())),
                (
                    "rule",
                    Json::Str(
                        "A mechanism/multiplier contributes production progress only when a completed kernel-checked run demonstrates and anchors the reduction; prototypes remain labelled prototype and are not counted as production verified reductions."
                            .to_string(),
                    ),
                ),
                (
                    "current_production_verified_reductions",
                    Json::Arr(
                        [
                            "No multiplier in this ledger is claimed as a new production-verified kernel-checked memory reduction in this brief.",
                            "The documented T11.123.9 development tomont_p384 bounded-path reduction is recorded elsewhere in its receipt and is not re-measured here.",
                        ]
                        .iter()
                        .map(|text| Json::Str((*text).to_string()))
                        .collect(),
                    ),
                ),
            ]),
        ),
        (
            "limitations",
            Json::Arr(
                vec![
                    "The ledger maps mechanisms and validates referenced paths; it does not integrate them into the production emitter or HOL verdict path.".to_string(),
                    "The anchored ladder is a set of arithmetic multiples of recorded completed-run peaks, not a claim that lower rungs were achieved.".to_string(),
                    format!(
                        "898/898 remains open: current committed figures are {}/{} accepted and {}/{} strict self-contained.",
                        coverage.accepted, coverage.total, coverage.self_contained_rows, coverage.total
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
                    eprintln!("memory_reduction_ledger: --root needs a directory");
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
                    "usage: memory_reduction_ledger [--json] [--root <dir>]\n\
                     Emits the T11.124.13 integration ledger, anchored ladder and 898/898 tracking.\n\
                     Not on the verdict path."
                );
                return 0;
            }
            other => {
                eprintln!("memory_reduction_ledger: unknown argument {other}");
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
            eprintln!("memory_reduction_ledger: REFUSED {error}");
            1
        }
    }
}

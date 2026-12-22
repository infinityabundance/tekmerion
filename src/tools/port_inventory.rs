//! Python-to-Rust porting inventory and progress tracker (T11.131.0).
//!
//! Deterministically scans the repository for `.py` files (excluding `.git`,
//! `.bench`, `target` and caches), classifies each one from explicit rules and
//! the optional tracked overrides file, and renders a compact JSON ledger plus a
//! human-readable Markdown tracker. `--check` is fail-closed: it refuses an
//! unclassified Python file, an unknown override, missing/invalid overrides, a
//! stale inventory, or a tracked evidence/ledger exceeding 8 MiB.
//!
//! **Not on the verdict path.** No Python is executed or imported.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;

use crate::tools::fsutil::{self, ScanOptions};
use crate::tools::json::{self, Json};
use crate::tools::sha256;

pub const INVENTORY_SCHEMA: &str = "tekmerion.rust-port-inventory/1";
pub const OVERRIDES_SCHEMA: &str = "tekmerion.rust-port-overrides/1";
pub const DELETIONS_SCHEMA: &str = "tekmerion.rust-port-deletions/1";
pub const ORACLE_MANIFEST_SCHEMA: &str = "tekmerion.rust-oracle-parity/1";
pub const RULES_VERSION: u64 = 1;
pub const INVENTORY_JSON_PATH: &str = "research/rust-port-inventory.json";
pub const INVENTORY_MD_PATH: &str = "research/rust-port-inventory.md";
pub const OVERRIDES_PATH: &str = "research/rust-port-inventory.overrides.json";
pub const DELETIONS_JSON_PATH: &str = "research/rust-port-deletions.json";
pub const DELETIONS_MD_PATH: &str = "research/rust-port-deletions.md";
pub const ORACLE_MANIFEST_PATH: &str = "research/rust-oracle-manifest.json";
pub const RETIRED_REASON_DEFAULT: &str = "retired-after-native-port";
pub const MAX_EVIDENCE_BYTES: usize = 8 * 1024 * 1024;
pub const MAX_CALLER_SCAN_BYTES: u64 = 2 * 1024 * 1024;
pub const MAX_CALLERS_LISTED: usize = 20;

pub const STATUS_PENDING: &str = "pending";
pub const STATUS_PORTED: &str = "ported";
pub const STATUS_BLOCKING: &str = "blocking";
pub const STATUS_RETIRED: &str = "retired";
pub const VALID_STATUSES: &[&str] = &[
    STATUS_PENDING,
    STATUS_PORTED,
    STATUS_BLOCKING,
    STATUS_RETIRED,
];

pub const VALID_PRIORITIES: &[&str] = &["P0", "P1", "P2"];

pub const NO_NEW_PYTHON_RULE: &str = "No new Python files: every new .py is unclassified \
and fails `port_inventory --check`; Python was prototyping only and production tooling is Rust.";

pub struct MigrationPhase {
    pub phase: &'static str,
    pub priority: &'static str,
    pub title: &'static str,
    pub subsystems: &'static [&'static str],
}

pub const MIGRATION_ORDER: &[MigrationPhase] = &[
    MigrationPhase {
        phase: "T11.131.2",
        priority: "P0",
        title: "Port the reference API and CLI surface to Rust",
        subsystems: &["reference-api"],
    },
    MigrationPhase {
        phase: "T11.131.3",
        priority: "P0",
        title: "Port measurement, memory ledger and gate tooling",
        subsystems: &["measurement"],
    },
    MigrationPhase {
        phase: "T11.131.4",
        priority: "P0",
        title: "Port evidence store, transaction and benchmark tooling",
        subsystems: &["evidence-benchmark"],
    },
    MigrationPhase {
        phase: "T11.131.5",
        priority: "P0",
        title: "Port TODO/commit/receipt and governance tooling",
        subsystems: &["governance"],
    },
    MigrationPhase {
        phase: "T11.131.6",
        priority: "P0",
        title: "Port corpus, mutation, red-team and sealed-evaluation tooling",
        subsystems: &["corpus-mutation-sealed"],
    },
    MigrationPhase {
        phase: "T11.131.7",
        priority: "P1",
        title: "Port remaining arithmetic/proof/experiment scripts and dev prototypes",
        subsystems: &[
            "arithmetic-proof-experiments",
            "dev-prototypes",
            "research-artifacts",
            "discovery",
        ],
    },
    MigrationPhase {
        phase: "T11.131.8",
        priority: "P0",
        title: "Port Python tests and remove Python runtime/tooling",
        subsystems: &["tests"],
    },
];

// Explicit built-in tool classifications (T11.131.2–T11.131.8). An unknown
// stem under tools/ is intentionally unclassified so `--check` fails closed.
const TOOLS_REFERENCE_API: &[&str] = &[
    "tekmerion_api",
    "claim_assessment",
    "claim_range_check",
    "evidence_dimensions",
    "supersession",
    "coverage_lattice",
    "dependency_closure",
    "bound_observation_from_capture",
];

const TOOLS_MEASUREMENT: &[&str] = &[
    "memory_ledger",
    "tomont_memory_diagnosis",
    "rss_sampler",
    "mem_policy",
    "lifecycle_perf_receipt",
    "performance_ambitions_report",
    "marginal_cost",
    "research_dashboard",
    "doctrine_progress",
    "coverage_frontier",
    "coverage_frontier_metamorphic",
    "ots_status",
];

const TOOLS_EVIDENCE_BENCHMARK: &[&str] = &[
    "evidence_store",
    "mathematical_transaction",
    "failed_construction_benchmark",
];

const TOOLS_GOVERNANCE: &[&str] = &[
    "todo_split",
    "todo_index",
    "todo_lint",
    "receipt_lint",
    "commit_subject_check",
    "commit_attribution",
    "hf_mirror_map",
    "hf_direct_sync",
    "library_trust_guard",
    "preserve_binaries",
    "re_adjudicate",
    "strict_endpoint",
];

const TOOLS_CORPUS_SEALED: &[&str] = &[
    "dev_corpus_cmul",
    "dev_corpus_cmul_real",
    "dev_corpus_mod",
    "dev_corpus_mont",
    "dev_corpus_tomont",
    "dev_corpus_tomont_real",
    "template_provenance",
    "redteam_corpus",
    "redteam_pipeline",
    "mutation_harness",
    "sampled_mutation",
    "sealed_bench",
    "sealed_clean_batch",
    "sealed_clean_capture",
    "sealed_clean_fork_selftest",
    "sealed_clean_image",
    "sealed_clean_parallel_selftest",
    "sealed_perf_gate",
    "sealed_preflight",
    "sealed_refusal_census",
    "sealed_spend_gate",
    "reserve_populations",
    "reserve_scope",
    "reserve_v4_metadata",
    "attempt_ledger",
    "answer_self_containment",
    "answer_version",
    "clean_provenance_status",
    "self_containment_replay",
    "self_containment_status",
    "frozen_artifact",
    "emission_census",
    "variant_manifest",
    "variant_target_manifest",
    "classify_sealed_targets",
    "select_sealed_targets",
    "extract_sealed_queries",
    "make_sealed_manifest",
    "freeze_sealed_engine",
    "profile_sealed_check",
    "validate_barrier_manifest",
    "arm_registry_coverage",
];

const TOOLS_ARITHMETIC_PROOF: &[&str] = &[
    "acceleration_policy",
    "arith_boundary",
    "attempt_budget",
    "bounded_parallel_bench",
    "carry_mask_replay",
    "concrete_counterexample",
    "conservation_digests",
    "current_evidence",
    "engine_prediction",
    "failure_memory",
    "go_addmulvvw_dims_check",
    "go_addmulvvw_freeze_gate",
    "hand_choices",
    "incremental_dsfb_bench",
    "instruction_sim_cache",
    "lemma_cache",
    "linear_bound_cert",
    "math_state_snapshot",
    "modular_arith",
    "mont_calculus_metrics",
    "n25519_reduce_replay",
    "pending_repair_ledger",
    "product_lattice",
    "product_lattice_fixtures",
    "proof_access",
    "proof_dag_build",
    "rate_confidence_report",
    "rate_stats",
    "scalar_calculus_metrics",
    "sealed_report",
    "session_budget",
    "sparse_linear_bench",
    "tiered_exact_arith_bench",
];

const BLOCKING_PATHS: &[&str] = &[
    "tools/tekmerion_api.py",
    "tools/claim_assessment.py",
    "tools/evidence_dimensions.py",
    "tools/supersession.py",
    "dev/failure_store/store.py",
];

const BLOCKING_NOTE: &str =
    "T11.131.2 reference API dependency; blocks Python runtime removal until Rust parity passes";

/// Generated or receipt artefacts excluded from caller scanning so the
/// inventory is a fixed point when it references itself.
const CALLER_SCAN_EXCLUDES: &[&str] = &[
    INVENTORY_JSON_PATH,
    INVENTORY_MD_PATH,
    OVERRIDES_PATH,
    DELETIONS_JSON_PATH,
    DELETIONS_MD_PATH,
    ORACLE_MANIFEST_PATH,
    "research/receipts/t11_131_0_1-rust-port-inventory-foundation.md",
    "research/receipts/t11_131_0_1-measurements/",
    "research/receipts/t11_131_2a-reference-api-core.md",
    "research/receipts/t11_131_2a-measurements/",
    "research/receipts/t11_131_2b-evidence-dimensions.md",
    "research/receipts/t11_131_2b-measurements/",
    "tests/t11_131_2b_evidence_dimensions.rs",
    "tests/fixtures/t11_131_2b/",
    "research/receipts/t11_131_5-rust-governance-tools.md",
    "research/receipts/t11_131_5-measurements/",
    "src/tools/port_inventory.rs",
    "src/bin/port_inventory.rs",
    "tests/t11_131_0_1_inventory_foundation.rs",
    "tests/t11_131_5_governance_tools.rs",
    "tests/fixtures/t11_131_5/",
    "research/receipts/t11_131_3-rust-measurement-tools.md",
    "research/receipts/t11_131_3-measurements/",
    "tests/t11_131_3_measurement_tools.rs",
    "tests/fixtures/t11_131_3/",
    "research/receipts/t11_131_4-rust-evidence-benchmark-tools.md",
    "research/receipts/t11_131_4-measurements/",
    "tests/t11_131_4_evidence_benchmark_tools.rs",
    "tests/fixtures/t11_131_4/",
    "research/receipts/t11_131_6a-rust-corpus-sealed-tools.md",
    "research/receipts/t11_131_6a-measurements/",
    "tests/t11_131_6a_corpus_sealed_tools.rs",
    "tests/dev_corpus_mont_test_constructor.rs",
    "tests/fixtures/t11_131_6a/",
    "research/receipts/t11_131_6b-rust-mutation-sealed-tools.md",
    "research/receipts/t11_131_6b-measurements/",
    "tests/t11_131_6b_mutation_sealed_tools.rs",
    "tests/fixtures/t11_131_6b/",
    "research/receipts/t11_131_6c-rust-remaining-corpus-sealed-tools.md",
    "research/receipts/t11_131_6c-measurements/",
    "tests/t11_131_6c_remaining_tools.rs",
    "tests/fixtures/t11_131_6c/",
    "research/receipts/t11_131_7a-rust-arithmetic-experiment-tools.md",
    "research/receipts/t11_131_7a-measurements/",
    "tests/t11_131_7a_arithmetic_experiment_tools.rs",
    "tests/fixtures/t11_131_7a/",
    "research/receipts/t11_131_7b-rust-cache-benchmark-report-tools.md",
    "research/receipts/t11_131_7b-measurements/",
    "tests/t11_131_7b_report_benchmark_tools.rs",
    "tests/fixtures/t11_131_7b/",
    "research/receipts/t11_131_7c-rust-arithmetic-lattice-policy-tools.md",
    "research/receipts/t11_131_7c-measurements/",
    "tests/t11_131_7c_arithmetic_lattice_policy_tools.rs",
    "tests/fixtures/t11_131_7c/",
    "research/receipts/t11_131_7d-rust-cache-prediction-snapshot-report-tools.md",
    "research/receipts/t11_131_7d-measurements/",
    "tests/t11_131_7d_cache_prediction_snapshot_report_tools.rs",
    "tests/fixtures/t11_131_7d/",
    "research/receipts/t11_131_7e-rust-boundary-access-dev-prototypes.md",
    "research/receipts/t11_131_7e-measurements/",
    "tests/t11_131_7e_boundary_access_dev_prototypes.rs",
    "tests/fixtures/t11_131_7e/",
    "research/receipts/t11_131_7f-rust-experiments-batch.md",
    "research/receipts/t11_131_7f-measurements/",
    "tests/t11_131_7f_experiments_batch.rs",
    "tests/t11_131_7f_support/",
    "tests/fixtures/t11_131_7f/",
    "tests/experiment_test_experiment_identity.rs",
    "tests/experiment_xcii533_test_freeze_refusal.rs",
    "tests/experiment_xcii533_test_generator_defaults.rs",
    "tests/experiment_xcii533_test_residuals.rs",
    "tests/experiment_xcii534_test_freeze_refusal.rs",
    "tests/experiment_xcii557_test_pooled_analysis.rs",
    "research/receipts/t11_131_7g-rust-experiments-batch2.md",
    "research/receipts/t11_131_7g-measurements/",
    "tests/t11_131_7g_experiments_batch2.rs",
    "tests/t11_131_7g_support/",
    "tests/fixtures/t11_131_7g/",
    "research/receipts/t11_131_7h-rust-experiments-batch3.md",
    "research/receipts/t11_131_7h-measurements/",
    "tests/t11_131_7h_experiments_batch3.rs",
    "tests/t11_131_7h_support/",
    "tests/fixtures/t11_131_7h/",
    "research/receipts/t11_131_7i-rust-specs-receipts-discovery-tools.md",
    "research/receipts/t11_131_7i-measurements/",
    "tests/t11_131_7i_specs_receipts_discovery_tools.rs",
    "tests/fixtures/t11_131_7i/",
    "research/receipts/t11_131_8a-hooks-migration-test-port.md",
    "research/receipts/t11_131_8a-measurements/",
    "tests/t11_131_8a_python_test_batch.rs",
    "tests/t11_131_8a_python_runtime_gate.rs",
    "tests/t11_131_8a_support/",
    "tests/t11_131_8a_batch/",
    "research/receipts/t11_131_8_python_runtime_removal.md",
    "research/receipts/t11_131_8_python_runtime_removal-measurements/",
    "research/receipts/t11_131_8_python_retirement.md",
    "research/receipts/t11_131_8_python_retirement-measurements/",
    "research/receipts/t11_131_6d-rust-dev-corpus-generators.md",
    "research/receipts/t11_131_6d-measurements/",
    "tests/t11_131_6d_dev_corpus_generators.rs",
    "tests/fixtures/t11_131_6d/",
    "research/receipts/t11_131_6e-rust-mutation-redteam-reserve-template.md",
    "research/receipts/t11_131_6e-measurements/",
    "tests/t11_131_6e_mutation_redteam_reserve.rs",
    "tests/fixtures/t11_131_6e/",
    "research/receipts/t11_131_6f-rust-template-provenance-sealed-reports.md",
    "research/receipts/t11_131_6f-measurements/",
    "tests/t11_131_6f_template_provenance_sealed_reports.rs",
    "tests/fixtures/t11_131_6f/",
    "research/receipts/t11_131_6g-rust-sealed-clean-redteam.md",
    "research/receipts/t11_131_6g-measurements/",
    "tests/t11_131_6g_sealed_clean_redteam.rs",
    "tests/fixtures/t11_131_6g/",
];

const CALLER_SCAN_EXTENSIONS: &[&str] = &[
    ".sh", ".rs", ".md", ".py", ".toml", ".yml", ".yaml", ".json", ".txt", ".mk", ".cfg", ".ini",
    ".service", ".awk", ".sed",
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InventoryProblem {
    pub code: &'static str,
    pub path: Option<String>,
    pub message: String,
}

impl InventoryProblem {
    pub fn new(code: &'static str, path: Option<String>, message: impl Into<String>) -> Self {
        InventoryProblem {
            code,
            path,
            message: message.into(),
        }
    }

    pub fn render(&self) -> String {
        match &self.path {
            Some(path) => format!("{} {}: {}", self.code, path, self.message),
            None => format!("{}: {}", self.code, self.message),
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct FileOverride {
    pub subsystem: Option<String>,
    pub category: Option<String>,
    pub target_owner: Option<String>,
    pub phase: Option<String>,
    pub priority: Option<String>,
    pub status: Option<String>,
    pub notes: Option<String>,
    pub receipt: Option<String>,
}

#[derive(Debug, Clone, Default)]
pub struct Overrides {
    pub rules_version: Option<u64>,
    pub no_new_python: Option<bool>,
    pub files: BTreeMap<String, FileOverride>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LedgerContext {
    pub task: String,
    pub phase: String,
    pub branch: String,
    pub base_commit: String,
    pub receipt: String,
    pub reason: String,
    pub policy: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RetainedOracle {
    pub path: String,
    pub sha256: String,
    pub bytes: u64,
    pub retention: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OracleRetention {
    pub path: String,
    pub schema: String,
    pub retention_policy: String,
    pub oracle_count: usize,
    pub retained: Vec<RetainedOracle>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LedgerCounts {
    pub retired_files: u64,
    pub retired_bytes: u64,
    pub retired_lines: u64,
    pub frozen_oracles_retained: u64,
    pub by_subsystem: BTreeMap<String, u64>,
    pub by_phase: BTreeMap<String, u64>,
    pub by_category: BTreeMap<String, u64>,
    pub by_priority: BTreeMap<String, u64>,
    pub by_reason: BTreeMap<String, u64>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeletionEntry {
    pub path: String,
    pub bytes: u64,
    pub lines: u64,
    pub sha256: String,
    pub status: String,
    pub subsystem: String,
    pub category: String,
    pub phase: String,
    pub priority: String,
    pub target_owner: String,
    pub receipt: String,
    pub notes: String,
    pub interface: String,
    pub related_tests: Vec<String>,
    pub callers: Vec<String>,
    pub callers_total: usize,
    pub callers_truncated: bool,
    pub reason: String,
    pub retired_task: String,
    pub retired_base_commit: String,
    pub retired_receipt: String,
}

#[derive(Debug, Clone)]
pub struct DeletionLedger {
    pub task: String,
    pub title: String,
    pub retirement: LedgerContext,
    pub oracle_retention: OracleRetention,
    pub counts: LedgerCounts,
    pub content_digest: String,
    pub entries: Vec<DeletionEntry>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Classification {
    pub subsystem: String,
    pub category: String,
    pub target_owner: String,
    pub phase: String,
    pub priority: String,
    pub status: String,
    pub interface: String,
    pub notes: String,
    pub receipt: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InventoryEntry {
    pub path: String,
    pub bytes: u64,
    pub lines: u64,
    pub sha256: String,
    pub subsystem: String,
    pub category: String,
    pub target_owner: String,
    pub phase: String,
    pub priority: String,
    pub status: String,
    pub interface: String,
    pub callers_total: usize,
    pub callers: Vec<String>,
    pub callers_truncated: bool,
    pub related_tests: Vec<String>,
    pub notes: String,
    pub receipt: Option<String>,
}

#[derive(Debug, Clone)]
pub struct Inventory {
    pub entries: Vec<InventoryEntry>,
    pub total_bytes: u64,
    pub total_lines: u64,
    pub status_counts: BTreeMap<String, u64>,
    pub subsystem_counts: BTreeMap<String, u64>,
    pub phase_counts: BTreeMap<String, u64>,
    pub priority_counts: BTreeMap<String, u64>,
    pub category_counts: BTreeMap<String, u64>,
}

impl Inventory {
    pub fn total_files(&self) -> usize {
        self.entries.len()
    }

    pub fn to_json(&self) -> Json {
        let mut root = BTreeMap::new();
        root.insert("schema".into(), Json::Str(INVENTORY_SCHEMA.to_string()));
        root.insert("rules_version".into(), Json::UInt(RULES_VERSION));
        root.insert("no_new_python".into(), Json::Bool(true));
        root.insert(
            "no_new_python_rule".into(),
            Json::Str(NO_NEW_PYTHON_RULE.to_string()),
        );
        root.insert("total_files".into(), Json::UInt(self.total_files() as u64));
        root.insert("total_bytes".into(), Json::UInt(self.total_bytes));
        root.insert("total_lines".into(), Json::UInt(self.total_lines));
        root.insert("status_counts".into(), counts_to_json(&self.status_counts));
        root.insert(
            "subsystem_counts".into(),
            counts_to_json(&self.subsystem_counts),
        );
        root.insert("phase_counts".into(), counts_to_json(&self.phase_counts));
        root.insert(
            "priority_counts".into(),
            counts_to_json(&self.priority_counts),
        );
        root.insert(
            "category_counts".into(),
            counts_to_json(&self.category_counts),
        );
        root.insert(
            "migration_order".into(),
            Json::Arr(
                MIGRATION_ORDER
                    .iter()
                    .map(|phase| {
                        let count: u64 = self
                            .entries
                            .iter()
                            .filter(|entry| entry.phase == phase.phase)
                            .count() as u64;
                        Json::object([
                            ("phase", Json::Str(phase.phase.to_string())),
                            ("priority", Json::Str(phase.priority.to_string())),
                            ("title", Json::Str(phase.title.to_string())),
                            (
                                "subsystems",
                                Json::array(
                                    phase
                                        .subsystems
                                        .iter()
                                        .map(|name| Json::Str((*name).to_string())),
                                ),
                            ),
                            ("file_count", Json::UInt(count)),
                        ])
                    })
                    .collect(),
            ),
        );
        root.insert(
            "files".into(),
            Json::Arr(self.entries.iter().map(entry_to_json).collect()),
        );
        Json::Obj(root)
    }

    pub fn render_json(&self) -> String {
        let mut text = json::encode_pretty(&self.to_json(), 2);
        text.push('\n');
        text
    }

    pub fn render_markdown(&self) -> String {
        let mut out = String::new();
        out.push_str("# Rust port inventory and progress tracker (T11.131.0)\n\n");
        out.push_str("Generated deterministically by `port_inventory --write` from `src/tools/port_inventory.rs` ");
        out.push_str("and `research/rust-port-inventory.overrides.json`. Do not edit by hand: ");
        out.push_str(
            "`port_inventory --check` fails when this tracker is stale, when any `.py` file is ",
        );
        out.push_str("unclassified, or when an override names a missing file.\n\n");
        out.push_str("## No-new-Python rule\n\n");
        out.push_str(NO_NEW_PYTHON_RULE);
        out.push_str(
            "\n\nPython was prototyping only. New scripts, tests, hooks and tooling must be Rust; ",
        );
        out.push_str("Python files are removed only after callers migrate (T11.131.8).\n\n");
        out.push_str("## Summary\n\n");
        out.push_str(&format!("- Schema: `{INVENTORY_SCHEMA}`\n"));
        out.push_str(&format!("- Rules version: {RULES_VERSION}\n"));
        out.push_str(&format!("- Python files: {}\n", self.total_files()));
        out.push_str(&format!("- Total bytes: {}\n", self.total_bytes));
        out.push_str(&format!("- Total lines: {}\n", self.total_lines));
        out.push_str("- Status counts:\n");
        for (status, count) in summary_counts(&self.status_counts, VALID_STATUSES) {
            out.push_str(&format!("  - `{status}`: {count}\n"));
        }
        out.push_str("\n### Subsystem counts\n\n");
        out.push_str("| subsystem | files |\n|---|---:|\n");
        for (name, count) in &self.subsystem_counts {
            out.push_str(&format!("| `{name}` | {count} |\n"));
        }
        out.push_str("\n### Priority and phase counts\n\n");
        out.push_str("| priority | files |\n|---|---:|\n");
        for (name, count) in &self.priority_counts {
            out.push_str(&format!("| `{name}` | {count} |\n"));
        }
        out.push_str("\n| phase | files |\n|---|---:|\n");
        for (name, count) in &self.phase_counts {
            out.push_str(&format!("| `{name}` | {count} |\n"));
        }
        out.push_str("\n### Category area counts\n\n");
        out.push_str("| category | files |\n|---|---:|\n");
        for (name, count) in &self.category_counts {
            out.push_str(&format!("| `{name}` | {count} |\n"));
        }
        out.push_str("\n## Migration order\n\n");
        for (index, phase) in MIGRATION_ORDER.iter().enumerate() {
            let count = self
                .entries
                .iter()
                .filter(|entry| entry.phase == phase.phase)
                .count();
            out.push_str(&format!(
                "{}. **{} ({}): {}** — {count} file(s); subsystems: {}.\n",
                index + 1,
                phase.phase,
                phase.priority,
                phase.title,
                phase
                    .subsystems
                    .iter()
                    .map(|name| format!("`{name}`"))
                    .collect::<Vec<_>>()
                    .join(", ")
            ));
        }
        out.push_str("\nEvery file is ported in phase order; a file is deleted only after its callers and tests migrate and a dependency scan proves no live Python caller remains (T11.131.8).\n\n");
        out.push_str("## Files\n\n");
        out.push_str("| path | lines | bytes | subsystem | phase | priority | status | caller count | target Rust owner |\n");
        out.push_str("|---|---:|---:|---|---|---|---|---:|---|\n");
        for entry in &self.entries {
            out.push_str(&format!(
                "| `{}` | {} | {} | `{}` | {} | {} | {} | {} | `{}` |\n",
                entry.path,
                entry.lines,
                entry.bytes,
                entry.subsystem,
                entry.phase,
                entry.priority,
                entry.status,
                entry.callers_total,
                entry.target_owner
            ));
        }
        out.push_str("\nCaller references, related tests, notes, receipts and hashes are recorded per file in `research/rust-port-inventory.json`.\n");
        out
    }
}

fn counts_to_json(counts: &BTreeMap<String, u64>) -> Json {
    let mut map = BTreeMap::new();
    for (key, value) in counts {
        map.insert(key.clone(), Json::UInt(*value));
    }
    Json::Obj(map)
}

fn summary_counts<'a>(
    counts: &'a BTreeMap<String, u64>,
    required: &'a [&'a str],
) -> Vec<(&'a str, u64)> {
    let mut out = Vec::new();
    let mut seen = BTreeSet::new();
    for key in required {
        out.push((*key, *counts.get(*key).unwrap_or(&0)));
        seen.insert(*key);
    }
    for (key, count) in counts {
        if !seen.contains(key.as_str()) {
            out.push((key.as_str(), *count));
        }
    }
    out
}

fn entry_to_json(entry: &InventoryEntry) -> Json {
    Json::object([
        ("path", Json::Str(entry.path.clone())),
        ("bytes", Json::UInt(entry.bytes)),
        ("lines", Json::UInt(entry.lines)),
        ("sha256", Json::Str(entry.sha256.clone())),
        ("subsystem", Json::Str(entry.subsystem.clone())),
        ("category", Json::Str(entry.category.clone())),
        ("target_rust_owner", Json::Str(entry.target_owner.clone())),
        ("phase", Json::Str(entry.phase.clone())),
        ("priority", Json::Str(entry.priority.clone())),
        ("status", Json::Str(entry.status.clone())),
        ("interface", Json::Str(entry.interface.clone())),
        ("callers_total", Json::UInt(entry.callers_total as u64)),
        (
            "callers",
            Json::array(entry.callers.iter().map(|caller| Json::Str(caller.clone()))),
        ),
        ("callers_truncated", Json::Bool(entry.callers_truncated)),
        (
            "related_tests",
            Json::array(
                entry
                    .related_tests
                    .iter()
                    .map(|test| Json::Str(test.clone())),
            ),
        ),
        ("notes", Json::Str(entry.notes.clone())),
        (
            "receipt",
            entry.receipt.clone().map(Json::Str).unwrap_or(Json::Null),
        ),
    ])
}

/// Load and validate the optional tracked overrides file under `root`.
pub fn load_overrides(root: &Path) -> Result<Overrides, Vec<InventoryProblem>> {
    let path = root.join(OVERRIDES_PATH);
    if !path.exists() {
        return Ok(Overrides::default());
    }
    let bytes = fs::read(&path).map_err(|error| {
        vec![InventoryProblem::new(
            "overrides-unreadable",
            Some(OVERRIDES_PATH.to_string()),
            error.to_string(),
        )]
    })?;
    let value = json::parse(&bytes).map_err(|error| {
        vec![InventoryProblem::new(
            "overrides-invalid-json",
            Some(OVERRIDES_PATH.to_string()),
            error,
        )]
    })?;
    parse_overrides(&value)
}

pub fn parse_overrides(value: &Json) -> Result<Overrides, Vec<InventoryProblem>> {
    let mut problems = Vec::new();
    let mut overrides = Overrides::default();
    let Some(obj) = value.as_obj() else {
        return Err(vec![InventoryProblem::new(
            "overrides-invalid",
            Some(OVERRIDES_PATH.to_string()),
            "overrides document must be a JSON object",
        )]);
    };
    for (key, item) in obj {
        match key.as_str() {
            "schema" => {
                if item.as_str() != Some(OVERRIDES_SCHEMA) {
                    problems.push(InventoryProblem::new(
                        "overrides-schema",
                        Some(OVERRIDES_PATH.to_string()),
                        format!("expected schema {OVERRIDES_SCHEMA:?}"),
                    ));
                }
            }
            "rules_version" => match item.as_u64() {
                Some(version) if version == RULES_VERSION => {
                    overrides.rules_version = Some(version)
                }
                Some(version) => problems.push(InventoryProblem::new(
                    "overrides-rules-version",
                    Some(OVERRIDES_PATH.to_string()),
                    format!("rules_version {version} does not match built-in {RULES_VERSION}"),
                )),
                None => problems.push(InventoryProblem::new(
                    "overrides-rules-version",
                    Some(OVERRIDES_PATH.to_string()),
                    "rules_version must be a non-negative integer",
                )),
            },
            "no_new_python" => match item.as_bool() {
                Some(true) => overrides.no_new_python = Some(true),
                _ => problems.push(InventoryProblem::new(
                    "overrides-no-new-python",
                    Some(OVERRIDES_PATH.to_string()),
                    "no_new_python must be true; no new Python is permitted",
                )),
            },
            "files" => {
                let Some(files) = item.as_obj() else {
                    problems.push(InventoryProblem::new(
                        "overrides-files",
                        Some(OVERRIDES_PATH.to_string()),
                        "files must be an object",
                    ));
                    continue;
                };
                for (path, raw) in files {
                    match parse_file_override(path, raw) {
                        Ok(file_override) => {
                            overrides.files.insert(path.clone(), file_override);
                        }
                        Err(mut file_problems) => problems.append(&mut file_problems),
                    }
                }
            }
            other => problems.push(InventoryProblem::new(
                "overrides-unknown-key",
                Some(OVERRIDES_PATH.to_string()),
                format!("unknown top-level key {other:?}"),
            )),
        }
    }
    if problems.is_empty() {
        Ok(overrides)
    } else {
        Err(problems)
    }
}

fn parse_file_override(path: &str, raw: &Json) -> Result<FileOverride, Vec<InventoryProblem>> {
    let mut problems = Vec::new();
    let mut out = FileOverride::default();
    let Some(obj) = raw.as_obj() else {
        return Err(vec![InventoryProblem::new(
            "overrides-invalid-entry",
            Some(path.to_string()),
            "override entry must be an object",
        )]);
    };
    for (key, item) in obj {
        let slot = match key.as_str() {
            "subsystem" => &mut out.subsystem,
            "category" => &mut out.category,
            "target_owner" => &mut out.target_owner,
            "phase" => &mut out.phase,
            "priority" => &mut out.priority,
            "status" => &mut out.status,
            "notes" => &mut out.notes,
            "receipt" => &mut out.receipt,
            other => {
                problems.push(InventoryProblem::new(
                    "overrides-unknown-key",
                    Some(path.to_string()),
                    format!("unknown override key {other:?}"),
                ));
                continue;
            }
        };
        if item.is_null() {
            continue;
        }
        match item.as_str() {
            Some(text) if !text.trim().is_empty() => *slot = Some(text.to_string()),
            _ => problems.push(InventoryProblem::new(
                "overrides-invalid-field",
                Some(path.to_string()),
                format!("{key} must be a non-empty string or null"),
            )),
        }
    }
    if let Some(status) = &out.status {
        if !VALID_STATUSES.contains(&status.as_str()) {
            problems.push(InventoryProblem::new(
                "overrides-invalid-status",
                Some(path.to_string()),
                format!("status {status:?} is not one of pending/ported/blocking/retired"),
            ));
        }
        if status == STATUS_PORTED
            && out
                .receipt
                .as_deref()
                .map(str::trim)
                .unwrap_or("")
                .is_empty()
        {
            problems.push(InventoryProblem::new(
                "ported-needs-receipt",
                Some(path.to_string()),
                "status \"ported\" requires a non-empty receipt",
            ));
        }
    }
    if let Some(priority) = &out.priority {
        if !VALID_PRIORITIES.contains(&priority.as_str()) {
            problems.push(InventoryProblem::new(
                "overrides-invalid-priority",
                Some(path.to_string()),
                format!("priority {priority:?} is not one of P0/P1/P2"),
            ));
        }
    }
    if problems.is_empty() {
        Ok(out)
    } else {
        Err(problems)
    }
}

fn is_lower_hex64(text: &str) -> bool {
    text.len() == 64
        && text
            .bytes()
            .all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'))
}

fn is_valid_rel_py_path(path: &str) -> bool {
    !path.is_empty()
        && path.ends_with(".py")
        && !path.starts_with('/')
        && !path
            .split('/')
            .any(|part| part.is_empty() || part == "." || part == "..")
}

fn parse_required_string(
    obj: &BTreeMap<String, Json>,
    key: &str,
    path: Option<&str>,
    code: &'static str,
    problems: &mut Vec<InventoryProblem>,
) -> Option<String> {
    match obj.get(key).and_then(Json::as_str) {
        Some(text) if !text.trim().is_empty() => Some(text.to_string()),
        _ => {
            problems.push(InventoryProblem::new(
                code,
                path.map(str::to_string),
                format!("{key} must be a non-empty string"),
            ));
            None
        }
    }
}

fn parse_string_u64_map(
    value: Option<&Json>,
    label: &str,
    problems: &mut Vec<InventoryProblem>,
) -> BTreeMap<String, u64> {
    let mut out = BTreeMap::new();
    let Some(obj) = value.and_then(Json::as_obj) else {
        problems.push(InventoryProblem::new(
            "deletion-ledger-counts",
            Some(DELETIONS_JSON_PATH.to_string()),
            format!("{label} must be an object of non-negative integers"),
        ));
        return out;
    };
    for (key, item) in obj {
        match item.as_u64() {
            Some(count) => {
                out.insert(key.clone(), count);
            }
            None => problems.push(InventoryProblem::new(
                "deletion-ledger-counts",
                Some(DELETIONS_JSON_PATH.to_string()),
                format!("{label}.{key} must be a non-negative integer"),
            )),
        }
    }
    out
}

fn parse_string_array(
    value: Option<&Json>,
    label: &str,
    path: Option<&str>,
    problems: &mut Vec<InventoryProblem>,
) -> Vec<String> {
    let Some(items) = value.and_then(Json::as_array) else {
        problems.push(InventoryProblem::new(
            "deletion-ledger-invalid-entry",
            path.map(str::to_string),
            format!("{label} must be an array of strings"),
        ));
        return Vec::new();
    };
    let mut out = Vec::new();
    for item in items {
        match item.as_str() {
            Some(text) => out.push(text.to_string()),
            None => problems.push(InventoryProblem::new(
                "deletion-ledger-invalid-entry",
                path.map(str::to_string),
                format!("{label} must contain only strings"),
            )),
        }
    }
    out
}

fn deletion_content_digest(entries: &[DeletionEntry]) -> String {
    let mut canonical = String::new();
    for entry in entries {
        canonical.push_str(&format!(
            "{}\t{}\t{}\t{}\n",
            entry.path, entry.sha256, entry.bytes, entry.lines
        ));
    }
    sha256::hex(canonical.as_bytes())
}

/// Load and validate the optional content-addressed deletion ledger under `root`.
pub fn load_deletion_ledger(root: &Path) -> Result<Option<DeletionLedger>, Vec<InventoryProblem>> {
    let path = root.join(DELETIONS_JSON_PATH);
    if !path.exists() {
        return Ok(None);
    }
    let bytes = fs::read(&path).map_err(|error| {
        vec![InventoryProblem::new(
            "deletion-ledger-unreadable",
            Some(DELETIONS_JSON_PATH.to_string()),
            error.to_string(),
        )]
    })?;
    let value = json::parse(&bytes).map_err(|error| {
        vec![InventoryProblem::new(
            "deletion-ledger-invalid-json",
            Some(DELETIONS_JSON_PATH.to_string()),
            error,
        )]
    })?;
    parse_deletion_ledger(&value).map(Some)
}

pub fn parse_deletion_ledger(value: &Json) -> Result<DeletionLedger, Vec<InventoryProblem>> {
    let mut problems = Vec::new();
    let Some(root) = value.as_obj() else {
        return Err(vec![InventoryProblem::new(
            "deletion-ledger-invalid",
            Some(DELETIONS_JSON_PATH.to_string()),
            "deletion ledger document must be a JSON object",
        )]);
    };
    for key in root.keys() {
        if !matches!(
            key.as_str(),
            "schema"
                | "task"
                | "title"
                | "generated_from"
                | "retirement"
                | "oracle_retention"
                | "counts"
                | "content_digest"
                | "deletions"
        ) {
            problems.push(InventoryProblem::new(
                "deletion-ledger-unknown-key",
                Some(DELETIONS_JSON_PATH.to_string()),
                format!("unknown top-level key {key:?}"),
            ));
        }
    }
    if root.get("schema").and_then(Json::as_str) != Some(DELETIONS_SCHEMA) {
        problems.push(InventoryProblem::new(
            "deletion-ledger-schema",
            Some(DELETIONS_JSON_PATH.to_string()),
            format!("expected schema {DELETIONS_SCHEMA:?}"),
        ));
    }
    let task = parse_required_string(
        root,
        "task",
        Some(DELETIONS_JSON_PATH),
        "deletion-ledger-task",
        &mut problems,
    )
    .unwrap_or_default();
    let title = parse_required_string(
        root,
        "title",
        Some(DELETIONS_JSON_PATH),
        "deletion-ledger-title",
        &mut problems,
    )
    .unwrap_or_default();

    if let Some(generated) = root.get("generated_from") {
        match generated.as_obj() {
            None => problems.push(InventoryProblem::new(
                "deletion-ledger-generated-from",
                Some(DELETIONS_JSON_PATH.to_string()),
                "generated_from must be an object",
            )),
            Some(obj) => {
                for key in obj.keys() {
                    if !matches!(
                        key.as_str(),
                        "inventory_path"
                            | "inventory_schema"
                            | "overrides_path"
                            | "overrides_schema"
                            | "oracle_manifest_path"
                            | "oracle_manifest_schema"
                            | "base_commit"
                    ) {
                        problems.push(InventoryProblem::new(
                            "deletion-ledger-generated-from",
                            Some(DELETIONS_JSON_PATH.to_string()),
                            format!("unknown generated_from key {key:?}"),
                        ));
                    }
                }
                let expected = [
                    ("inventory_path", INVENTORY_JSON_PATH),
                    ("inventory_schema", INVENTORY_SCHEMA),
                    ("overrides_path", OVERRIDES_PATH),
                    ("overrides_schema", OVERRIDES_SCHEMA),
                    ("oracle_manifest_path", ORACLE_MANIFEST_PATH),
                    ("oracle_manifest_schema", ORACLE_MANIFEST_SCHEMA),
                ];
                for (key, want) in expected {
                    if obj.get(key).and_then(Json::as_str) != Some(want) {
                        problems.push(InventoryProblem::new(
                            "deletion-ledger-generated-from",
                            Some(DELETIONS_JSON_PATH.to_string()),
                            format!("generated_from.{key} must be {want:?}"),
                        ));
                    }
                }
                parse_required_string(
                    obj,
                    "base_commit",
                    Some(DELETIONS_JSON_PATH),
                    "deletion-ledger-generated-from",
                    &mut problems,
                );
            }
        }
    } else {
        problems.push(InventoryProblem::new(
            "deletion-ledger-generated-from",
            Some(DELETIONS_JSON_PATH.to_string()),
            "generated_from is required",
        ));
    }

    let retirement = match root.get("retirement").and_then(Json::as_obj) {
        None => {
            problems.push(InventoryProblem::new(
                "deletion-ledger-retirement",
                Some(DELETIONS_JSON_PATH.to_string()),
                "retirement must be an object",
            ));
            LedgerContext {
                task: String::new(),
                phase: String::new(),
                branch: String::new(),
                base_commit: String::new(),
                receipt: String::new(),
                reason: String::new(),
                policy: String::new(),
            }
        }
        Some(obj) => {
            for key in obj.keys() {
                if !matches!(
                    key.as_str(),
                    "task" | "phase" | "branch" | "base_commit" | "receipt" | "reason" | "policy"
                ) {
                    problems.push(InventoryProblem::new(
                        "deletion-ledger-retirement",
                        Some(DELETIONS_JSON_PATH.to_string()),
                        format!("unknown retirement key {key:?}"),
                    ));
                }
            }
            LedgerContext {
                task: parse_required_string(
                    obj,
                    "task",
                    Some(DELETIONS_JSON_PATH),
                    "deletion-ledger-retirement",
                    &mut problems,
                )
                .unwrap_or_default(),
                phase: parse_required_string(
                    obj,
                    "phase",
                    Some(DELETIONS_JSON_PATH),
                    "deletion-ledger-retirement",
                    &mut problems,
                )
                .unwrap_or_default(),
                branch: parse_required_string(
                    obj,
                    "branch",
                    Some(DELETIONS_JSON_PATH),
                    "deletion-ledger-retirement",
                    &mut problems,
                )
                .unwrap_or_default(),
                base_commit: parse_required_string(
                    obj,
                    "base_commit",
                    Some(DELETIONS_JSON_PATH),
                    "deletion-ledger-retirement",
                    &mut problems,
                )
                .unwrap_or_default(),
                receipt: parse_required_string(
                    obj,
                    "receipt",
                    Some(DELETIONS_JSON_PATH),
                    "deletion-ledger-retirement",
                    &mut problems,
                )
                .unwrap_or_default(),
                reason: parse_required_string(
                    obj,
                    "reason",
                    Some(DELETIONS_JSON_PATH),
                    "deletion-ledger-retirement",
                    &mut problems,
                )
                .unwrap_or_default(),
                policy: parse_required_string(
                    obj,
                    "policy",
                    Some(DELETIONS_JSON_PATH),
                    "deletion-ledger-retirement",
                    &mut problems,
                )
                .unwrap_or_default(),
            }
        }
    };

    let oracle_retention = match root.get("oracle_retention").and_then(Json::as_obj) {
        None => {
            problems.push(InventoryProblem::new(
                "deletion-ledger-oracle-retention",
                Some(DELETIONS_JSON_PATH.to_string()),
                "oracle_retention must be an object",
            ));
            OracleRetention {
                path: String::new(),
                schema: String::new(),
                retention_policy: String::new(),
                oracle_count: 0,
                retained: Vec::new(),
            }
        }
        Some(obj) => {
            for key in obj.keys() {
                if !matches!(
                    key.as_str(),
                    "path" | "schema" | "retention_policy" | "oracle_count" | "retained"
                ) {
                    problems.push(InventoryProblem::new(
                        "deletion-ledger-oracle-retention",
                        Some(DELETIONS_JSON_PATH.to_string()),
                        format!("unknown oracle_retention key {key:?}"),
                    ));
                }
            }
            let path = parse_required_string(
                obj,
                "path",
                Some(DELETIONS_JSON_PATH),
                "deletion-ledger-oracle-retention",
                &mut problems,
            )
            .unwrap_or_default();
            let schema = parse_required_string(
                obj,
                "schema",
                Some(DELETIONS_JSON_PATH),
                "deletion-ledger-oracle-retention",
                &mut problems,
            )
            .unwrap_or_default();
            let retention_policy = parse_required_string(
                obj,
                "retention_policy",
                Some(DELETIONS_JSON_PATH),
                "deletion-ledger-oracle-retention",
                &mut problems,
            )
            .unwrap_or_default();
            let oracle_count = match obj.get("oracle_count").and_then(Json::as_u64) {
                Some(value) => value as usize,
                None => {
                    problems.push(InventoryProblem::new(
                        "deletion-ledger-oracle-retention",
                        Some(DELETIONS_JSON_PATH.to_string()),
                        "oracle_count must be a non-negative integer",
                    ));
                    0
                }
            };
            let mut retained = Vec::new();
            let mut seen = BTreeSet::new();
            if let Some(items) = obj.get("retained").and_then(Json::as_array) {
                for (index, item) in items.iter().enumerate() {
                    let Some(entry) = item.as_obj() else {
                        problems.push(InventoryProblem::new(
                            "deletion-ledger-oracle-retention",
                            Some(DELETIONS_JSON_PATH.to_string()),
                            format!("oracle_retention.retained[{index}] must be an object"),
                        ));
                        continue;
                    };
                    for key in entry.keys() {
                        if !matches!(key.as_str(), "path" | "sha256" | "bytes" | "retention") {
                            problems.push(InventoryProblem::new(
                                "deletion-ledger-oracle-retention",
                                Some(DELETIONS_JSON_PATH.to_string()),
                                format!("unknown retained oracle key {key:?}"),
                            ));
                        }
                    }
                    let oracle_path = parse_required_string(
                        entry,
                        "path",
                        Some(DELETIONS_JSON_PATH),
                        "deletion-ledger-oracle-retention",
                        &mut problems,
                    )
                    .unwrap_or_default();
                    let oracle_sha = parse_required_string(
                        entry,
                        "sha256",
                        Some(DELETIONS_JSON_PATH),
                        "deletion-ledger-oracle-retention",
                        &mut problems,
                    )
                    .unwrap_or_default();
                    if !is_lower_hex64(&oracle_sha) {
                        problems.push(InventoryProblem::new(
                            "deletion-ledger-oracle-retention",
                            Some(DELETIONS_JSON_PATH.to_string()),
                            format!(
                                "retained oracle {oracle_path:?} sha256 must be 64 lowercase hex"
                            ),
                        ));
                    }
                    let bytes = match entry.get("bytes").and_then(Json::as_u64) {
                        Some(value) => value,
                        None => {
                            problems.push(InventoryProblem::new(
                                "deletion-ledger-oracle-retention",
                                Some(DELETIONS_JSON_PATH.to_string()),
                                format!("retained oracle {oracle_path:?} bytes must be a non-negative integer"),
                            ));
                            0
                        }
                    };
                    let retention = parse_required_string(
                        entry,
                        "retention",
                        Some(DELETIONS_JSON_PATH),
                        "deletion-ledger-oracle-retention",
                        &mut problems,
                    )
                    .unwrap_or_default();
                    if !oracle_path.is_empty() && !seen.insert(oracle_path.clone()) {
                        problems.push(InventoryProblem::new(
                            "deletion-ledger-duplicate-path",
                            Some(oracle_path.clone()),
                            "duplicate retained oracle path",
                        ));
                    }
                    if is_valid_rel_py_path(&oracle_path) {
                        retained.push(RetainedOracle {
                            path: oracle_path,
                            sha256: oracle_sha,
                            bytes,
                            retention,
                        });
                    } else {
                        problems.push(InventoryProblem::new(
                            "deletion-ledger-oracle-retention",
                            Some(DELETIONS_JSON_PATH.to_string()),
                            format!(
                                "retained oracle path {oracle_path:?} must be a relative .py path"
                            ),
                        ));
                    }
                }
            } else {
                problems.push(InventoryProblem::new(
                    "deletion-ledger-oracle-retention",
                    Some(DELETIONS_JSON_PATH.to_string()),
                    "oracle_retention.retained must be an array",
                ));
            }
            retained.sort_by(|left, right| left.path.cmp(&right.path));
            if oracle_count != retained.len() {
                problems.push(InventoryProblem::new(
                    "deletion-ledger-oracle-retention",
                    Some(DELETIONS_JSON_PATH.to_string()),
                    format!(
                        "oracle_count {oracle_count} disagrees with retained length {}",
                        retained.len()
                    ),
                ));
            }
            OracleRetention {
                path,
                schema,
                retention_policy,
                oracle_count,
                retained,
            }
        }
    };

    let mut entries = Vec::new();
    let mut paths_seen = BTreeSet::new();
    if let Some(items) = root.get("deletions").and_then(Json::as_array) {
        for (index, item) in items.iter().enumerate() {
            let Some(obj) = item.as_obj() else {
                problems.push(InventoryProblem::new(
                    "deletion-ledger-invalid-entry",
                    Some(DELETIONS_JSON_PATH.to_string()),
                    format!("deletions[{index}] must be an object"),
                ));
                continue;
            };
            let path = match obj.get("path").and_then(Json::as_str) {
                Some(value) if is_valid_rel_py_path(value) => value.to_string(),
                Some(value) => {
                    problems.push(InventoryProblem::new(
                        "deletion-ledger-invalid-path",
                        Some(value.to_string()),
                        "deletion entry path must be a relative .py path",
                    ));
                    continue;
                }
                None => {
                    problems.push(InventoryProblem::new(
                        "deletion-ledger-invalid-entry",
                        Some(DELETIONS_JSON_PATH.to_string()),
                        format!("deletions[{index}] is missing path"),
                    ));
                    continue;
                }
            };
            let mut entry_problems = Vec::new();
            for key in obj.keys() {
                if !matches!(
                    key.as_str(),
                    "path"
                        | "bytes"
                        | "lines"
                        | "sha256"
                        | "status"
                        | "subsystem"
                        | "category"
                        | "phase"
                        | "priority"
                        | "target_rust_owner"
                        | "receipt"
                        | "notes"
                        | "interface"
                        | "related_tests"
                        | "callers"
                        | "callers_total"
                        | "callers_truncated"
                        | "reason"
                        | "retired_in"
                ) {
                    entry_problems.push(InventoryProblem::new(
                        "deletion-ledger-unknown-key",
                        Some(path.clone()),
                        format!("unknown deletion entry key {key:?}"),
                    ));
                }
            }
            let status = parse_required_string(
                obj,
                "status",
                Some(&path),
                "deletion-ledger-invalid-status",
                &mut entry_problems,
            )
            .unwrap_or_default();
            if status != STATUS_RETIRED {
                entry_problems.push(InventoryProblem::new(
                    "deletion-ledger-invalid-status",
                    Some(path.clone()),
                    format!("deletion ledger status must be {STATUS_RETIRED:?} (found {status:?})"),
                ));
            }
            let bytes = match obj.get("bytes").and_then(Json::as_u64) {
                Some(value) => value,
                None => {
                    entry_problems.push(InventoryProblem::new(
                        "deletion-ledger-invalid-field",
                        Some(path.clone()),
                        "bytes must be a non-negative integer",
                    ));
                    0
                }
            };
            let lines = match obj.get("lines").and_then(Json::as_u64) {
                Some(value) => value,
                None => {
                    entry_problems.push(InventoryProblem::new(
                        "deletion-ledger-invalid-field",
                        Some(path.clone()),
                        "lines must be a non-negative integer",
                    ));
                    0
                }
            };
            let sha256_value = parse_required_string(
                obj,
                "sha256",
                Some(&path),
                "deletion-ledger-invalid-field",
                &mut entry_problems,
            )
            .unwrap_or_default();
            if !is_lower_hex64(&sha256_value) {
                entry_problems.push(InventoryProblem::new(
                    "deletion-ledger-invalid-field",
                    Some(path.clone()),
                    "sha256 must be 64 lowercase hex characters",
                ));
            }
            let subsystem = parse_required_string(
                obj,
                "subsystem",
                Some(&path),
                "deletion-ledger-invalid-field",
                &mut entry_problems,
            )
            .unwrap_or_default();
            let category = parse_required_string(
                obj,
                "category",
                Some(&path),
                "deletion-ledger-invalid-field",
                &mut entry_problems,
            )
            .unwrap_or_default();
            let phase = parse_required_string(
                obj,
                "phase",
                Some(&path),
                "deletion-ledger-invalid-field",
                &mut entry_problems,
            )
            .unwrap_or_default();
            let priority = parse_required_string(
                obj,
                "priority",
                Some(&path),
                "deletion-ledger-invalid-field",
                &mut entry_problems,
            )
            .unwrap_or_default();
            if !priority.is_empty() && !VALID_PRIORITIES.contains(&priority.as_str()) {
                entry_problems.push(InventoryProblem::new(
                    "deletion-ledger-invalid-field",
                    Some(path.clone()),
                    format!("priority {priority:?} is not one of P0/P1/P2"),
                ));
            }
            let target_owner = parse_required_string(
                obj,
                "target_rust_owner",
                Some(&path),
                "deletion-ledger-invalid-field",
                &mut entry_problems,
            )
            .unwrap_or_default();
            let receipt = parse_required_string(
                obj,
                "receipt",
                Some(&path),
                "deletion-ledger-invalid-field",
                &mut entry_problems,
            )
            .unwrap_or_default();
            let notes = parse_required_string(
                obj,
                "notes",
                Some(&path),
                "deletion-ledger-invalid-field",
                &mut entry_problems,
            )
            .unwrap_or_default();
            let interface = obj
                .get("interface")
                .map(|value| match value.as_str() {
                    Some(text) if !text.trim().is_empty() => text.to_string(),
                    _ => {
                        entry_problems.push(InventoryProblem::new(
                            "deletion-ledger-invalid-field",
                            Some(path.clone()),
                            "interface must be a non-empty string",
                        ));
                        String::new()
                    }
                })
                .unwrap_or_else(|| "unknown".to_string());
            let related_tests = match obj.get("related_tests") {
                Some(value) => parse_string_array(
                    Some(value),
                    "related_tests",
                    Some(&path),
                    &mut entry_problems,
                ),
                None => Vec::new(),
            };
            let callers = match obj.get("callers") {
                Some(value) => {
                    parse_string_array(Some(value), "callers", Some(&path), &mut entry_problems)
                }
                None => Vec::new(),
            };
            let callers_total = match obj.get("callers_total") {
                Some(value) => match value.as_u64() {
                    Some(total) => total as usize,
                    None => {
                        entry_problems.push(InventoryProblem::new(
                            "deletion-ledger-invalid-field",
                            Some(path.clone()),
                            "callers_total must be a non-negative integer",
                        ));
                        callers.len()
                    }
                },
                None => callers.len(),
            };
            let callers_truncated = match obj.get("callers_truncated") {
                Some(value) => match value.as_bool() {
                    Some(flag) => flag,
                    None => {
                        entry_problems.push(InventoryProblem::new(
                            "deletion-ledger-invalid-field",
                            Some(path.clone()),
                            "callers_truncated must be a boolean",
                        ));
                        false
                    }
                },
                None => false,
            };
            let reason = match obj.get("reason") {
                Some(value) => match value.as_str() {
                    Some(text) if !text.trim().is_empty() => text.to_string(),
                    _ => {
                        entry_problems.push(InventoryProblem::new(
                            "deletion-ledger-invalid-field",
                            Some(path.clone()),
                            "reason must be a non-empty string",
                        ));
                        RETIRED_REASON_DEFAULT.to_string()
                    }
                },
                None => RETIRED_REASON_DEFAULT.to_string(),
            };
            let mut retired_task = String::new();
            let mut retired_base_commit = String::new();
            let mut retired_receipt = String::new();
            match obj.get("retired_in").and_then(Json::as_obj) {
                None => entry_problems.push(InventoryProblem::new(
                    "deletion-ledger-invalid-entry",
                    Some(path.clone()),
                    "retired_in must be an object",
                )),
                Some(retired) => {
                    for key in retired.keys() {
                        if !matches!(key.as_str(), "task" | "base_commit" | "receipt") {
                            entry_problems.push(InventoryProblem::new(
                                "deletion-ledger-unknown-key",
                                Some(path.clone()),
                                format!("unknown retired_in key {key:?}"),
                            ));
                        }
                    }
                    retired_task = parse_required_string(
                        retired,
                        "task",
                        Some(&path),
                        "deletion-ledger-invalid-field",
                        &mut entry_problems,
                    )
                    .unwrap_or_default();
                    retired_base_commit = parse_required_string(
                        retired,
                        "base_commit",
                        Some(&path),
                        "deletion-ledger-invalid-field",
                        &mut entry_problems,
                    )
                    .unwrap_or_default();
                    retired_receipt = parse_required_string(
                        retired,
                        "receipt",
                        Some(&path),
                        "deletion-ledger-invalid-field",
                        &mut entry_problems,
                    )
                    .unwrap_or_default();
                }
            }
            if !paths_seen.insert(path.clone()) {
                problems.push(InventoryProblem::new(
                    "deletion-ledger-duplicate-path",
                    Some(path.clone()),
                    "duplicate deletion ledger path",
                ));
            }
            problems.extend(entry_problems);
            entries.push(DeletionEntry {
                path,
                bytes,
                lines,
                sha256: sha256_value,
                status,
                subsystem,
                category,
                phase,
                priority,
                target_owner,
                receipt,
                notes,
                interface,
                related_tests,
                callers,
                callers_total,
                callers_truncated,
                reason,
                retired_task,
                retired_base_commit,
                retired_receipt,
            });
        }
    } else {
        problems.push(InventoryProblem::new(
            "deletion-ledger-invalid",
            Some(DELETIONS_JSON_PATH.to_string()),
            "deletions must be an array",
        ));
    }
    entries.sort_by(|left, right| left.path.cmp(&right.path));

    let counts_value = root.get("counts");
    let counts_obj = counts_value.and_then(Json::as_obj);
    if counts_obj.is_none() {
        problems.push(InventoryProblem::new(
            "deletion-ledger-counts",
            Some(DELETIONS_JSON_PATH.to_string()),
            "counts must be an object",
        ));
    }
    let declared_counts = LedgerCounts {
        retired_files: counts_obj
            .and_then(|obj| obj.get("retired_files"))
            .and_then(Json::as_u64)
            .unwrap_or_else(|| {
                if counts_obj.is_some() {
                    problems.push(InventoryProblem::new(
                        "deletion-ledger-counts",
                        Some(DELETIONS_JSON_PATH.to_string()),
                        "counts.retired_files must be a non-negative integer",
                    ));
                }
                0
            }),
        retired_bytes: counts_obj
            .and_then(|obj| obj.get("retired_bytes"))
            .and_then(Json::as_u64)
            .unwrap_or_else(|| {
                if counts_obj.is_some() {
                    problems.push(InventoryProblem::new(
                        "deletion-ledger-counts",
                        Some(DELETIONS_JSON_PATH.to_string()),
                        "counts.retired_bytes must be a non-negative integer",
                    ));
                }
                0
            }),
        retired_lines: counts_obj
            .and_then(|obj| obj.get("retired_lines"))
            .and_then(Json::as_u64)
            .unwrap_or_else(|| {
                if counts_obj.is_some() {
                    problems.push(InventoryProblem::new(
                        "deletion-ledger-counts",
                        Some(DELETIONS_JSON_PATH.to_string()),
                        "counts.retired_lines must be a non-negative integer",
                    ));
                }
                0
            }),
        frozen_oracles_retained: counts_obj
            .and_then(|obj| obj.get("frozen_oracles_retained"))
            .and_then(Json::as_u64)
            .unwrap_or_else(|| {
                if counts_obj.is_some() {
                    problems.push(InventoryProblem::new(
                        "deletion-ledger-counts",
                        Some(DELETIONS_JSON_PATH.to_string()),
                        "counts.frozen_oracles_retained must be a non-negative integer",
                    ));
                }
                0
            }),
        by_subsystem: parse_string_u64_map(
            counts_obj.and_then(|obj| obj.get("by_subsystem")),
            "counts.by_subsystem",
            &mut problems,
        ),
        by_phase: parse_string_u64_map(
            counts_obj.and_then(|obj| obj.get("by_phase")),
            "counts.by_phase",
            &mut problems,
        ),
        by_category: parse_string_u64_map(
            counts_obj.and_then(|obj| obj.get("by_category")),
            "counts.by_category",
            &mut problems,
        ),
        by_priority: parse_string_u64_map(
            counts_obj.and_then(|obj| obj.get("by_priority")),
            "counts.by_priority",
            &mut problems,
        ),
        by_reason: parse_string_u64_map(
            counts_obj.and_then(|obj| obj.get("by_reason")),
            "counts.by_reason",
            &mut problems,
        ),
    };
    let mut computed = LedgerCounts {
        retired_files: entries.len() as u64,
        retired_bytes: 0,
        retired_lines: 0,
        frozen_oracles_retained: oracle_retention.retained.len() as u64,
        ..LedgerCounts::default()
    };
    for entry in &entries {
        computed.retired_bytes = computed.retired_bytes.saturating_add(entry.bytes);
        computed.retired_lines = computed.retired_lines.saturating_add(entry.lines);
        *computed
            .by_subsystem
            .entry(entry.subsystem.clone())
            .or_insert(0) += 1;
        *computed.by_phase.entry(entry.phase.clone()).or_insert(0) += 1;
        *computed
            .by_category
            .entry(entry.category.clone())
            .or_insert(0) += 1;
        *computed
            .by_priority
            .entry(entry.priority.clone())
            .or_insert(0) += 1;
        *computed.by_reason.entry(entry.reason.clone()).or_insert(0) += 1;
    }
    let mut compare_count = |label: &str, declared: u64, actual: u64| {
        if declared != actual {
            problems.push(InventoryProblem::new(
                "deletion-ledger-counts-mismatch",
                Some(DELETIONS_JSON_PATH.to_string()),
                format!("{label} declared {declared} but computed {actual}"),
            ));
        }
    };
    if counts_obj.is_some() {
        compare_count(
            "counts.retired_files",
            declared_counts.retired_files,
            computed.retired_files,
        );
        compare_count(
            "counts.retired_bytes",
            declared_counts.retired_bytes,
            computed.retired_bytes,
        );
        compare_count(
            "counts.retired_lines",
            declared_counts.retired_lines,
            computed.retired_lines,
        );
        compare_count(
            "counts.frozen_oracles_retained",
            declared_counts.frozen_oracles_retained,
            computed.frozen_oracles_retained,
        );
        for (label, declared, actual) in [
            (
                "counts.by_subsystem",
                &declared_counts.by_subsystem,
                &computed.by_subsystem,
            ),
            (
                "counts.by_phase",
                &declared_counts.by_phase,
                &computed.by_phase,
            ),
            (
                "counts.by_category",
                &declared_counts.by_category,
                &computed.by_category,
            ),
            (
                "counts.by_priority",
                &declared_counts.by_priority,
                &computed.by_priority,
            ),
            (
                "counts.by_reason",
                &declared_counts.by_reason,
                &computed.by_reason,
            ),
        ] {
            if declared != actual {
                problems.push(InventoryProblem::new(
                    "deletion-ledger-counts-mismatch",
                    Some(DELETIONS_JSON_PATH.to_string()),
                    format!("{label} disagrees with the deletion entries"),
                ));
            }
        }
    }

    let mut content_digest = String::new();
    match root.get("content_digest").and_then(Json::as_obj) {
        None => problems.push(InventoryProblem::new(
            "deletion-ledger-content-digest",
            Some(DELETIONS_JSON_PATH.to_string()),
            "content_digest must be an object",
        )),
        Some(obj) => {
            for key in obj.keys() {
                if !matches!(key.as_str(), "algorithm" | "description" | "value") {
                    problems.push(InventoryProblem::new(
                        "deletion-ledger-content-digest",
                        Some(DELETIONS_JSON_PATH.to_string()),
                        format!("unknown content_digest key {key:?}"),
                    ));
                }
            }
            if obj.get("algorithm").and_then(Json::as_str) != Some("sha256") {
                problems.push(InventoryProblem::new(
                    "deletion-ledger-content-digest",
                    Some(DELETIONS_JSON_PATH.to_string()),
                    "content_digest.algorithm must be \"sha256\"",
                ));
            }
            if obj
                .get("description")
                .and_then(Json::as_str)
                .map(|text| text.trim().is_empty())
                .unwrap_or(true)
            {
                problems.push(InventoryProblem::new(
                    "deletion-ledger-content-digest",
                    Some(DELETIONS_JSON_PATH.to_string()),
                    "content_digest.description must be a non-empty string",
                ));
            }
            content_digest = obj
                .get("value")
                .and_then(Json::as_str)
                .unwrap_or("")
                .to_string();
            let actual = deletion_content_digest(&entries);
            if content_digest != actual {
                problems.push(InventoryProblem::new(
                    "deletion-ledger-digest-mismatch",
                    Some(DELETIONS_JSON_PATH.to_string()),
                    format!("content_digest.value does not match the canonical deletion entries (expected {actual})"),
                ));
            }
        }
    }

    if problems.is_empty() {
        Ok(DeletionLedger {
            task,
            title,
            retirement,
            oracle_retention,
            counts: declared_counts,
            content_digest,
            entries,
        })
    } else {
        Err(problems)
    }
}

fn contains(pool: &[&str], needle: &str) -> bool {
    pool.contains(&needle)
}

fn classify_tool(stem: &str) -> Option<Classification> {
    let (subsystem, phase, priority, target) = if contains(TOOLS_REFERENCE_API, stem) {
        let target = match stem {
            "tekmerion_api" => "src/bin/tekmerion_api.rs (+ src/tools/reference_api.rs)",
            "claim_assessment" => "src/tools/claim_assessment.rs",
            "claim_range_check" => "src/tools/claim_range_check.rs",
            "evidence_dimensions" => "src/tools/evidence_dimensions.rs",
            "supersession" => "src/tools/supersession.rs",
            "coverage_lattice" => "src/tools/coverage_lattice.rs",
            "dependency_closure" => "src/tools/dependency_closure.rs",
            "bound_observation_from_capture" => "src/tools/bound_observation.rs",
            _ => "",
        };
        ("reference-api", "T11.131.2", "P0", target.to_string())
    } else if contains(TOOLS_MEASUREMENT, stem) {
        (
            "measurement",
            "T11.131.3",
            "P0",
            format!("src/bin/{stem}.rs"),
        )
    } else if contains(TOOLS_EVIDENCE_BENCHMARK, stem) {
        (
            "evidence-benchmark",
            "T11.131.4",
            "P0",
            format!("src/bin/{stem}.rs"),
        )
    } else if contains(TOOLS_GOVERNANCE, stem) {
        (
            "governance",
            "T11.131.5",
            "P0",
            format!("src/bin/{stem}.rs"),
        )
    } else if contains(TOOLS_CORPUS_SEALED, stem) {
        (
            "corpus-mutation-sealed",
            "T11.131.6",
            "P0",
            format!("src/bin/{stem}.rs"),
        )
    } else if contains(TOOLS_ARITHMETIC_PROOF, stem) {
        (
            "arithmetic-proof-experiments",
            "T11.131.7",
            "P1",
            format!("src/bin/{stem}.rs"),
        )
    } else {
        return None;
    };
    Some(Classification {
        subsystem: subsystem.to_string(),
        category: "tools".to_string(),
        target_owner: target,
        phase: phase.to_string(),
        priority: priority.to_string(),
        status: STATUS_PENDING.to_string(),
        interface: if substring_matches_tool_test(stem) {
            "test".to_string()
        } else {
            "unknown".to_string()
        },
        notes: String::new(),
        receipt: None,
    })
}

fn substring_matches_tool_test(stem: &str) -> bool {
    stem.starts_with("test_")
}

fn parent_dir_segments(rel_dir: &str) -> String {
    if rel_dir.is_empty() {
        return String::new();
    }
    rel_dir.replace('/', "_")
}

fn classify_builtin(path: &str) -> Option<Classification> {
    let stem = Path::new(path)
        .file_stem()
        .and_then(|stem| stem.to_str())
        .unwrap_or("");
    if !path.ends_with(".py") {
        return None;
    }
    // tools/<stem>.py
    if let Some(rest) = path.strip_prefix("tools/") {
        if !rest.contains('/') {
            if stem.starts_with("test_") {
                return Some(Classification {
                    subsystem: "tests".to_string(),
                    category: "tools".to_string(),
                    target_owner: format!("tests/{stem}.rs"),
                    phase: "T11.131.8".to_string(),
                    priority: "P0".to_string(),
                    status: STATUS_PENDING.to_string(),
                    interface: "test".to_string(),
                    notes: "Python test for a tools/ script; port to Rust tests".to_string(),
                    receipt: None,
                });
            }
            let mut classification = classify_tool(stem)?;
            classification.interface = "cli".to_string();
            return Some(classification);
        }
    }
    // dev/...
    if let Some(rest) = path.strip_prefix("dev/") {
        if rest == "failure_store/store.py" {
            return Some(Classification {
                subsystem: "reference-api".to_string(),
                category: "dev".to_string(),
                target_owner: "src/tools/failure_store.rs".to_string(),
                phase: "T11.131.2".to_string(),
                priority: "P0".to_string(),
                status: STATUS_BLOCKING.to_string(),
                interface: "library".to_string(),
                notes: BLOCKING_NOTE.to_string(),
                receipt: None,
            });
        }
        if rest.contains('/') {
            let group = rest.split('/').next().unwrap_or("");
            let file_stem = Path::new(rest)
                .file_stem()
                .and_then(|value| value.to_str())
                .unwrap_or("");
            let known_group = matches!(
                group,
                "assurance_lifecycle"
                    | "dsfb_discovery"
                    | "e2e_demo"
                    | "invariant_placement"
                    | "research_scheduler"
                    | "todo_tracker"
            );
            if !known_group {
                return None;
            }
            if file_stem.starts_with("test_") || rest.contains("/tests/") {
                let rel = rest.trim_end_matches(".py").replace('/', "_");
                return Some(Classification {
                    subsystem: "tests".to_string(),
                    category: "dev".to_string(),
                    target_owner: format!("tests/dev_{rel}.rs"),
                    phase: "T11.131.8".to_string(),
                    priority: "P0".to_string(),
                    status: STATUS_PENDING.to_string(),
                    interface: "test".to_string(),
                    notes: "Python test under dev/; port to Rust tests".to_string(),
                    receipt: None,
                });
            }
            let target = if group == "todo_tracker" && file_stem == "tracker" {
                "src/bin/todo_tracker.rs".to_string()
            } else {
                format!("src/tools/dev_{group}_{file_stem}.rs")
            };
            return Some(Classification {
                subsystem: "dev-prototypes".to_string(),
                category: "dev".to_string(),
                target_owner: target,
                phase: "T11.131.7".to_string(),
                priority: "P1".to_string(),
                status: STATUS_PENDING.to_string(),
                interface: "library".to_string(),
                notes: format!("dev prototype group {group}"),
                receipt: None,
            });
        }
        if rest.starts_with("test_") {
            return Some(Classification {
                subsystem: "tests".to_string(),
                category: "dev".to_string(),
                target_owner: format!("tests/dev_{stem}.rs"),
                phase: "T11.131.8".to_string(),
                priority: "P0".to_string(),
                status: STATUS_PENDING.to_string(),
                interface: "test".to_string(),
                notes: "Python test under dev/; port to Rust tests".to_string(),
                receipt: None,
            });
        }
        if rest == "agent_workflow_demo.py" {
            return Some(Classification {
                subsystem: "dev-prototypes".to_string(),
                category: "dev".to_string(),
                target_owner: format!("src/bin/dev_{stem}.rs"),
                phase: "T11.131.7".to_string(),
                priority: "P1".to_string(),
                status: STATUS_PENDING.to_string(),
                interface: "cli".to_string(),
                notes: "dev demo prototype".to_string(),
                receipt: None,
            });
        }
        return None;
    }
    // tests/...
    if let Some(rest) = path.strip_prefix("tests/") {
        if rest.contains('/') {
            if rest.starts_with("fixtures/") {
                let rel = rest.trim_end_matches(".py").replace('/', "_");
                return Some(Classification {
                    subsystem: "tests".to_string(),
                    category: "tests".to_string(),
                    target_owner: format!("tests/fixtures/{rel}.rs"),
                    phase: "T11.131.8".to_string(),
                    priority: "P0".to_string(),
                    status: STATUS_PENDING.to_string(),
                    interface: "fixture".to_string(),
                    notes: "Python test fixture; port to a Rust test fixture without Python"
                        .to_string(),
                    receipt: None,
                });
            }
            return None;
        }
        if rest == "bound_observation_fixture.py" {
            return Some(Classification {
                subsystem: "tests".to_string(),
                category: "tests".to_string(),
                target_owner: "tests/bound_observation_fixture.rs".to_string(),
                phase: "T11.131.8".to_string(),
                priority: "P0".to_string(),
                status: STATUS_PENDING.to_string(),
                interface: "fixture".to_string(),
                notes: "Python test support fixture; port to Rust".to_string(),
                receipt: None,
            });
        }
        if rest.starts_with("test_") {
            return Some(Classification {
                subsystem: "tests".to_string(),
                category: "tests".to_string(),
                target_owner: format!("tests/{stem}.rs"),
                phase: "T11.131.8".to_string(),
                priority: "P0".to_string(),
                status: STATUS_PENDING.to_string(),
                interface: "test".to_string(),
                notes: "Python test suite; port to Rust test or retire when superseded".to_string(),
                receipt: None,
            });
        }
        return None;
    }
    // research/dev-corpus/...
    if let Some(rest) = path.strip_prefix("research/dev-corpus/") {
        let rel = rest.trim_end_matches(".py").replace('/', "_");
        let is_test = stem.starts_with("test_");
        return Some(Classification {
            subsystem: "corpus-mutation-sealed".to_string(),
            category: "research/dev-corpus".to_string(),
            target_owner: if is_test {
                format!("tests/dev_corpus_{rel}.rs")
            } else {
                format!("src/bin/dev_corpus_{rel}.rs")
            },
            phase: "T11.131.6".to_string(),
            priority: "P0".to_string(),
            status: STATUS_PENDING.to_string(),
            interface: if is_test { "test" } else { "cli" }.to_string(),
            notes: "development corpus generator/test".to_string(),
            receipt: None,
        });
    }
    // research/experiments/...
    if let Some(rest) = path.strip_prefix("research/experiments/") {
        let rel_dir = Path::new(rest)
            .parent()
            .map(|p| parent_dir_segments(p.to_string_lossy().as_ref()))
            .unwrap_or_default();
        let prefix = if rel_dir.is_empty() {
            String::new()
        } else {
            format!("{rel_dir}_")
        };
        let is_test = stem.starts_with("test_");
        return Some(Classification {
            subsystem: "arithmetic-proof-experiments".to_string(),
            category: "research/experiments".to_string(),
            target_owner: if is_test {
                format!("tests/experiment_{prefix}{stem}.rs")
            } else {
                format!("src/bin/experiment_{prefix}{stem}.rs")
            },
            phase: "T11.131.7".to_string(),
            priority: "P1".to_string(),
            status: STATUS_PENDING.to_string(),
            interface: if is_test { "test" } else { "cli" }.to_string(),
            notes: "research experiment script/test".to_string(),
            receipt: None,
        });
    }
    // research/sealed/...
    if let Some(rest) = path.strip_prefix("research/sealed/") {
        let rel = rest.trim_end_matches(".py").replace('/', "_");
        return Some(Classification {
            subsystem: "corpus-mutation-sealed".to_string(),
            category: "research/sealed".to_string(),
            target_owner: format!("src/bin/sealed_{rel}.rs"),
            phase: "T11.131.6".to_string(),
            priority: "P0".to_string(),
            status: STATUS_PENDING.to_string(),
            interface: if stem.starts_with("test_") {
                "test".to_string()
            } else {
                "cli".to_string()
            },
            notes: "sealed-evaluation population script".to_string(),
            receipt: None,
        });
    }
    // research/specs/...
    if let Some(rest) = path.strip_prefix("research/specs/") {
        let rel = rest.trim_end_matches(".py").replace('/', "_");
        return Some(Classification {
            subsystem: "arithmetic-proof-experiments".to_string(),
            category: "research/specs".to_string(),
            target_owner: format!("src/bin/spec_{rel}.rs"),
            phase: "T11.131.7".to_string(),
            priority: "P1".to_string(),
            status: STATUS_PENDING.to_string(),
            interface: if stem.starts_with("test_") {
                "test".to_string()
            } else {
                "cli".to_string()
            },
            notes: "specification helper/reference script".to_string(),
            receipt: None,
        });
    }
    // research/receipts/...
    if path.starts_with("research/receipts/") && path.ends_with(".py") {
        return Some(Classification {
            subsystem: "research-artifacts".to_string(),
            category: "research/receipts".to_string(),
            target_owner: format!("src/bin/receipts_{stem}.rs"),
            phase: "T11.131.7".to_string(),
            priority: "P1".to_string(),
            status: STATUS_PENDING.to_string(),
            interface: "cli".to_string(),
            notes: "receipt measurement helper script".to_string(),
            receipt: None,
        });
    }
    // tekmerion-discovery-001/...
    if path == "tekmerion-discovery-001/build_manifest.py" {
        return Some(Classification {
            subsystem: "discovery".to_string(),
            category: "discovery".to_string(),
            target_owner: "src/bin/discovery_build_manifest.rs".to_string(),
            phase: "T11.131.7".to_string(),
            priority: "P1".to_string(),
            status: STATUS_PENDING.to_string(),
            interface: "cli".to_string(),
            notes: "discovery package manifest builder".to_string(),
            receipt: None,
        });
    }
    None
}

fn detect_interface(path: &str, content: &str, default_interface: &str) -> String {
    let stem = Path::new(path)
        .file_stem()
        .and_then(|stem| stem.to_str())
        .unwrap_or("");
    if default_interface == "test" || stem.starts_with("test_") || path.contains("/tests/") {
        return "test".to_string();
    }
    if default_interface == "fixture" || path.contains("fixture") {
        return "fixture".to_string();
    }
    if content.contains("argparse")
        || content.contains("if __name__ == \"__main__\"")
        || content.contains("if __name__ == '__main__'")
        || content.contains("sys.argv")
    {
        return "cli".to_string();
    }
    "library".to_string()
}

fn build_related_tests(path: &str, stem: &str, all_paths: &BTreeSet<String>) -> Vec<String> {
    let mut out = BTreeSet::new();
    let candidates = [
        format!("tests/test_{stem}.py"),
        format!("tools/test_{stem}.py"),
        format!("dev/test_{stem}.py"),
    ];
    for candidate in candidates {
        if candidate != path && all_paths.contains(&candidate) {
            out.insert(candidate);
        }
    }
    if let Some(parent) = Path::new(path).parent() {
        if let Some(parent_str) = parent.to_str() {
            let sibling = if parent_str.is_empty() {
                format!("test_{stem}.py")
            } else {
                format!("{parent_str}/test_{stem}.py")
            };
            if sibling != path && all_paths.contains(&sibling) {
                out.insert(sibling);
            }
        }
    }
    if path.starts_with("tests/test_") {
        // A test file is its own test; record the module under test if present.
        let under_test = stem.trim_start_matches("test_");
        for candidate in [
            format!("tools/{under_test}.py"),
            format!("dev/{under_test}.py"),
        ] {
            if candidate != path && all_paths.contains(&candidate) {
                out.insert(candidate);
            }
        }
    }
    out.into_iter().collect()
}

fn is_caller_scan_excluded(path: &str) -> bool {
    CALLER_SCAN_EXCLUDES.iter().any(|excluded| {
        if excluded.ends_with('/') {
            path.starts_with(excluded)
        } else {
            path == *excluded
        }
    })
}

fn caller_scan_extensions() -> Vec<String> {
    CALLER_SCAN_EXTENSIONS
        .iter()
        .map(|ext| (*ext).to_string())
        .collect()
}

fn scan_callers(
    root: &Path,
    python_paths: &[String],
) -> Result<BTreeMap<String, Vec<String>>, String> {
    let basenames: Vec<(String, String)> = python_paths
        .iter()
        .map(|path| {
            (
                path.clone(),
                Path::new(path)
                    .file_name()
                    .and_then(|name| name.to_str())
                    .unwrap_or(path)
                    .to_string(),
            )
        })
        .collect();
    let options = ScanOptions {
        extensions: Some(caller_scan_extensions()),
        ..ScanOptions::default()
    };
    let text_files = fsutil::scan_files_sorted(root, &options)?;
    let mut found: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for candidate in text_files {
        if is_caller_scan_excluded(&candidate) {
            continue;
        }
        let full = root.join(&candidate);
        let metadata = match fs::metadata(&full) {
            Ok(metadata) => metadata,
            Err(_) => continue,
        };
        if metadata.len() > MAX_CALLER_SCAN_BYTES {
            continue;
        }
        let bytes = match fs::read(&full) {
            Ok(bytes) => bytes,
            Err(_) => continue,
        };
        let text = String::from_utf8_lossy(&bytes);
        if !text.contains(".py") {
            continue;
        }
        for line in text.lines() {
            if !line.contains(".py") {
                continue;
            }
            for (py_path, basename) in &basenames {
                if candidate == *py_path {
                    continue;
                }
                if line.contains(py_path.as_str()) || line.contains(basename.as_str()) {
                    found
                        .entry(py_path.clone())
                        .or_default()
                        .insert(candidate.clone());
                }
            }
        }
    }
    Ok(found
        .into_iter()
        .map(|(path, callers)| (path, callers.into_iter().collect()))
        .collect())
}

#[derive(Debug, Clone)]
struct ScannedFile {
    path: String,
    bytes: u64,
    lines: u64,
    sha256: String,
}

fn scan_python(root: &Path) -> Result<Vec<ScannedFile>, String> {
    let mut options = ScanOptions::default();
    options.extensions = Some(vec![".py".to_string()]);
    let paths = fsutil::scan_files_sorted(root, &options)?;
    let mut files = Vec::with_capacity(paths.len());
    for path in paths {
        let full = root.join(&path);
        let bytes =
            fs::read(&full).map_err(|error| format!("cannot read {}: {error}", full.display()))?;
        let lines = match std::str::from_utf8(&bytes) {
            Ok(text) => text.lines().count() as u64,
            Err(_) => bytes.iter().filter(|&&byte| byte == b'\n').count() as u64,
        };
        files.push(ScannedFile {
            path,
            bytes: bytes.len() as u64,
            lines,
            sha256: sha256::hex(&bytes),
        });
    }
    Ok(files)
}

fn classify_file(path: &str, overrides: &Overrides) -> Option<Classification> {
    let builtin = classify_builtin(path);
    let Some(over) = overrides.files.get(path) else {
        return builtin;
    };
    let base = builtin.unwrap_or(Classification {
        subsystem: String::new(),
        category: "override".to_string(),
        target_owner: String::new(),
        phase: String::new(),
        priority: String::new(),
        status: STATUS_PENDING.to_string(),
        interface: "unknown".to_string(),
        notes: String::new(),
        receipt: None,
    });
    let result = Classification {
        subsystem: over.subsystem.clone().unwrap_or(base.subsystem),
        category: over.category.clone().unwrap_or(base.category),
        target_owner: over.target_owner.clone().unwrap_or(base.target_owner),
        phase: over.phase.clone().unwrap_or(base.phase),
        priority: over.priority.clone().unwrap_or(base.priority),
        status: over.status.clone().unwrap_or(base.status),
        interface: base.interface,
        notes: over.notes.clone().unwrap_or(base.notes),
        receipt: over.receipt.clone().or(base.receipt),
    };
    if result.subsystem.is_empty()
        || result.target_owner.is_empty()
        || result.phase.is_empty()
        || result.priority.is_empty()
    {
        return None;
    }
    Some(result)
}

fn load_oracle_manifest(
    root: &Path,
) -> Result<Option<BTreeMap<String, (String, u64)>>, Vec<InventoryProblem>> {
    let path = root.join(ORACLE_MANIFEST_PATH);
    if !path.exists() {
        return Ok(None);
    }
    let bytes = fs::read(&path).map_err(|error| {
        vec![InventoryProblem::new(
            "oracle-manifest-unreadable",
            Some(ORACLE_MANIFEST_PATH.to_string()),
            error.to_string(),
        )]
    })?;
    let value = json::parse(&bytes).map_err(|error| {
        vec![InventoryProblem::new(
            "oracle-manifest-invalid-json",
            Some(ORACLE_MANIFEST_PATH.to_string()),
            error,
        )]
    })?;
    if value.get("schema").and_then(Json::as_str) != Some(ORACLE_MANIFEST_SCHEMA) {
        return Err(vec![InventoryProblem::new(
            "oracle-manifest-schema",
            Some(ORACLE_MANIFEST_PATH.to_string()),
            format!("expected schema {ORACLE_MANIFEST_SCHEMA:?}"),
        )]);
    }
    let Some(items) = value.get("oracles").and_then(Json::as_array) else {
        return Err(vec![InventoryProblem::new(
            "oracle-manifest-invalid",
            Some(ORACLE_MANIFEST_PATH.to_string()),
            "oracles must be an array",
        )]);
    };
    let mut out = BTreeMap::new();
    let mut problems = Vec::new();
    for (index, item) in items.iter().enumerate() {
        let Some(path) = item.get("path").and_then(Json::as_str) else {
            problems.push(InventoryProblem::new(
                "oracle-manifest-invalid",
                Some(ORACLE_MANIFEST_PATH.to_string()),
                format!("oracles[{index}] is missing path"),
            ));
            continue;
        };
        let Some(sha256_value) = item.get("sha256").and_then(Json::as_str) else {
            problems.push(InventoryProblem::new(
                "oracle-manifest-invalid",
                Some(path.to_string()),
                "frozen oracle is missing sha256",
            ));
            continue;
        };
        let bytes_value = item.get("bytes").and_then(Json::as_u64).unwrap_or(0);
        if out
            .insert(path.to_string(), (sha256_value.to_string(), bytes_value))
            .is_some()
        {
            problems.push(InventoryProblem::new(
                "oracle-manifest-duplicate-path",
                Some(path.to_string()),
                "duplicate frozen oracle path",
            ));
        }
    }
    if problems.is_empty() {
        Ok(Some(out))
    } else {
        Err(problems)
    }
}

/// Analyze the repository tree and return the complete inventory or every
/// fail-closed problem found.
pub fn analyze(root: &Path, overrides: &Overrides) -> Result<Inventory, Vec<InventoryProblem>> {
    let ledger = load_deletion_ledger(root)?;
    let files = scan_python(root).map_err(|error| {
        vec![InventoryProblem::new(
            "scan-failed",
            None,
            format!("cannot scan Python files: {error}"),
        )]
    })?;
    let all_paths: BTreeSet<String> = files.iter().map(|file| file.path.clone()).collect();
    let mut problems = Vec::new();
    let oracle_manifest = load_oracle_manifest(root)?;
    let mut oracle_paths: BTreeSet<String> = BTreeSet::new();
    if let Some(oracles) = &oracle_manifest {
        oracle_paths.extend(oracles.keys().cloned());
    }
    let ledger_by_path: BTreeMap<&str, &DeletionEntry> = ledger
        .as_ref()
        .map(|value| {
            value
                .entries
                .iter()
                .map(|entry| (entry.path.as_str(), entry))
                .collect()
        })
        .unwrap_or_default();

    if let Some(ledger) = &ledger {
        if ledger.oracle_retention.path != ORACLE_MANIFEST_PATH
            || ledger.oracle_retention.schema != ORACLE_MANIFEST_SCHEMA
        {
            problems.push(InventoryProblem::new(
                "deletion-ledger-oracle-retention",
                Some(DELETIONS_JSON_PATH.to_string()),
                "oracle_retention must name the frozen oracle manifest and schema",
            ));
        }
        if ledger.oracle_retention.retention_policy != "frozen-oracle-permanent" {
            problems.push(InventoryProblem::new(
                "deletion-ledger-oracle-retention",
                Some(DELETIONS_JSON_PATH.to_string()),
                "oracle_retention.retention_policy must be frozen-oracle-permanent",
            ));
        }
        match &oracle_manifest {
            None => problems.push(InventoryProblem::new(
                "deletion-ledger-oracle-manifest-missing",
                Some(ORACLE_MANIFEST_PATH.to_string()),
                "deletion ledger records retained frozen oracles but the manifest is missing",
            )),
            Some(oracles) => {
                if ledger.oracle_retention.retained.len() != oracles.len()
                    || ledger.counts.frozen_oracles_retained != oracles.len() as u64
                {
                    problems.push(InventoryProblem::new(
                        "deletion-ledger-oracle-mismatch",
                        Some(DELETIONS_JSON_PATH.to_string()),
                        format!(
                            "retained frozen oracle count {} disagrees with manifest count {}",
                            ledger.oracle_retention.retained.len(),
                            oracles.len()
                        ),
                    ));
                }
                for retained in &ledger.oracle_retention.retained {
                    match oracles.get(&retained.path) {
                        None => problems.push(InventoryProblem::new(
                            "deletion-ledger-oracle-mismatch",
                            Some(retained.path.clone()),
                            "retained oracle is missing from the frozen oracle manifest",
                        )),
                        Some((sha256_value, bytes_value)) => {
                            if retained.sha256 != *sha256_value || retained.bytes != *bytes_value {
                                problems.push(InventoryProblem::new(
                                    "deletion-ledger-oracle-mismatch",
                                    Some(retained.path.clone()),
                                    "retained oracle digest/size disagrees with the frozen oracle manifest",
                                ));
                            }
                            let path = root.join(&retained.path);
                            match fs::read(&path) {
                                Ok(bytes) => {
                                    let actual_sha = sha256::hex(&bytes);
                                    if actual_sha != retained.sha256
                                        || bytes.len() as u64 != retained.bytes
                                    {
                                        problems.push(InventoryProblem::new(
                                            "deletion-ledger-frozen-oracle-digest",
                                            Some(retained.path.clone()),
                                            "frozen oracle on disk changed or is missing",
                                        ));
                                    }
                                }
                                Err(error) => problems.push(InventoryProblem::new(
                                    "deletion-ledger-frozen-oracle-missing",
                                    Some(retained.path.clone()),
                                    error.to_string(),
                                )),
                            }
                        }
                    }
                }
                for path in oracles.keys() {
                    if !ledger
                        .oracle_retention
                        .retained
                        .iter()
                        .any(|retained| &retained.path == path)
                    {
                        problems.push(InventoryProblem::new(
                            "deletion-ledger-oracle-mismatch",
                            Some(path.clone()),
                            "frozen oracle manifest entry is absent from the deletion ledger retention list",
                        ));
                    }
                }
            }
        }
        for entry in &ledger.entries {
            if oracle_paths.contains(&entry.path) {
                problems.push(InventoryProblem::new(
                    "deletion-ledger-frozen-oracle",
                    Some(entry.path.clone()),
                    "deletion ledger must not list a frozen oracle as deleted",
                ));
            }
        }
    }

    for (override_path, over) in &overrides.files {
        let on_disk = all_paths.contains(override_path);
        let in_ledger = ledger_by_path.contains_key(override_path.as_str());
        if !on_disk && !in_ledger {
            if over.status.as_deref() == Some(STATUS_RETIRED) {
                problems.push(InventoryProblem::new(
                    "retired-not-in-deletion-ledger",
                    Some(override_path.clone()),
                    "override marks a missing path retired but the deletion ledger does not record it",
                ));
            } else {
                problems.push(InventoryProblem::new(
                    "unknown-override",
                    Some(override_path.clone()),
                    "override names a path that is not a scanned Python file or deletion ledger entry",
                ));
            }
        }
        if on_disk && over.status.as_deref() == Some(STATUS_RETIRED) {
            problems.push(InventoryProblem::new(
                "retired-path-exists",
                Some(override_path.clone()),
                "override marks an on-disk Python file retired",
            ));
        }
        if let Some(entry) = ledger_by_path.get(override_path.as_str()) {
            match over.status.as_deref() {
                Some(STATUS_RETIRED) => {}
                Some(other) => problems.push(InventoryProblem::new(
                    "deletion-ledger-status-conflict",
                    Some(override_path.clone()),
                    format!(
                        "override status {other:?} conflicts with deletion ledger status retired"
                    ),
                )),
                None => problems.push(InventoryProblem::new(
                    "deletion-ledger-status-conflict",
                    Some(override_path.clone()),
                    "deletion ledger entry requires override status retired",
                )),
            }
            let mut conflict = |label: &str,
                                override_value: Option<&String>,
                                ledger_value: &str| {
                if let Some(value) = override_value {
                    if value != ledger_value {
                        problems.push(InventoryProblem::new(
                            "deletion-ledger-conflicting-override",
                            Some(override_path.clone()),
                            format!("override {label} conflicts with the deletion ledger entry"),
                        ));
                    }
                }
            };
            conflict("receipt", over.receipt.as_ref(), &entry.receipt);
            conflict("notes", over.notes.as_ref(), &entry.notes);
            conflict(
                "target_owner",
                over.target_owner.as_ref(),
                &entry.target_owner,
            );
            conflict("subsystem", over.subsystem.as_ref(), &entry.subsystem);
            conflict("category", over.category.as_ref(), &entry.category);
            conflict("phase", over.phase.as_ref(), &entry.phase);
            conflict("priority", over.priority.as_ref(), &entry.priority);
        }
    }
    if let Some(ledger) = &ledger {
        for entry in &ledger.entries {
            if all_paths.contains(&entry.path) {
                problems.push(InventoryProblem::new(
                    "deletion-ledger-path-exists",
                    Some(entry.path.clone()),
                    "deletion ledger marks a path deleted but it exists on disk",
                ));
            }
            if !overrides.files.contains_key(&entry.path) {
                problems.push(InventoryProblem::new(
                    "deletion-ledger-unknown-path",
                    Some(entry.path.clone()),
                    "deletion ledger entry has no matching override classification row",
                ));
            }
        }
    }

    let mut historical_paths = all_paths.clone();
    if let Some(ledger) = &ledger {
        for entry in &ledger.entries {
            historical_paths.insert(entry.path.clone());
        }
    }
    let mut classified = Vec::with_capacity(files.len());
    for file in &files {
        match classify_file(&file.path, overrides) {
            Some(mut classification) => {
                let content = fs::read_to_string(root.join(&file.path)).unwrap_or_default();
                classification.interface =
                    detect_interface(&file.path, &content, &classification.interface);
                let stem = Path::new(&file.path)
                    .file_stem()
                    .and_then(|value| value.to_str())
                    .unwrap_or("");
                let related_tests = build_related_tests(&file.path, stem, &historical_paths);
                let mut notes = classification.notes.clone();
                if classification.status == STATUS_BLOCKING && notes.is_empty() {
                    notes = BLOCKING_NOTE.to_string();
                }
                let explicitly_pending = overrides
                    .files
                    .get(&file.path)
                    .and_then(|over| over.status.as_deref())
                    == Some(STATUS_PENDING);
                if classification.status == STATUS_PENDING
                    && BLOCKING_PATHS.contains(&file.path.as_str())
                    && !explicitly_pending
                {
                    classification.status = STATUS_BLOCKING.to_string();
                    if notes.is_empty() {
                        notes = BLOCKING_NOTE.to_string();
                    }
                }
                classification.notes = notes;
                classified.push((file.clone(), classification, related_tests));
            }
            None => problems.push(InventoryProblem::new(
                "unclassified-python",
                Some(file.path.clone()),
                "Python file is not matched by built-in rules or overrides",
            )),
        }
    }
    if !problems.is_empty() {
        return Err(problems);
    }
    let caller_map =
        scan_callers(root, &all_paths.iter().cloned().collect::<Vec<_>>()).map_err(|error| {
            vec![InventoryProblem::new(
                "caller-scan-failed",
                None,
                format!("cannot scan callers: {error}"),
            )]
        })?;
    let mut entries = Vec::with_capacity(classified.len());
    for (file, classification, related_tests) in classified {
        let all_callers = caller_map.get(&file.path).cloned().unwrap_or_default();
        let callers_total = all_callers.len();
        let callers: Vec<String> = all_callers.into_iter().take(MAX_CALLERS_LISTED).collect();
        entries.push(InventoryEntry {
            path: file.path,
            bytes: file.bytes,
            lines: file.lines,
            sha256: file.sha256,
            subsystem: classification.subsystem,
            category: classification.category,
            target_owner: classification.target_owner,
            phase: classification.phase,
            priority: classification.priority,
            status: classification.status,
            interface: classification.interface,
            callers_total,
            callers_truncated: callers_total > MAX_CALLERS_LISTED,
            callers,
            related_tests,
            notes: classification.notes,
            receipt: classification.receipt,
        });
    }
    if let Some(ledger) = &ledger {
        for entry in &ledger.entries {
            entries.push(InventoryEntry {
                path: entry.path.clone(),
                bytes: entry.bytes,
                lines: entry.lines,
                sha256: entry.sha256.clone(),
                subsystem: entry.subsystem.clone(),
                category: entry.category.clone(),
                target_owner: entry.target_owner.clone(),
                phase: entry.phase.clone(),
                priority: entry.priority.clone(),
                status: STATUS_RETIRED.to_string(),
                interface: entry.interface.clone(),
                callers_total: entry.callers_total,
                callers: entry.callers.clone(),
                callers_truncated: entry.callers_truncated,
                related_tests: entry.related_tests.clone(),
                notes: entry.notes.clone(),
                receipt: Some(entry.receipt.clone()),
            });
        }
    }
    entries.sort_by(|left, right| left.path.cmp(&right.path));
    let mut status_counts = BTreeMap::new();
    let mut subsystem_counts = BTreeMap::new();
    let mut phase_counts = BTreeMap::new();
    let mut priority_counts = BTreeMap::new();
    let mut category_counts = BTreeMap::new();
    let mut total_bytes = 0u64;
    let mut total_lines = 0u64;
    for entry in &entries {
        total_bytes = total_bytes.saturating_add(entry.bytes);
        total_lines = total_lines.saturating_add(entry.lines);
        *status_counts.entry(entry.status.clone()).or_insert(0) += 1;
        *subsystem_counts.entry(entry.subsystem.clone()).or_insert(0) += 1;
        *phase_counts.entry(entry.phase.clone()).or_insert(0) += 1;
        *priority_counts.entry(entry.priority.clone()).or_insert(0) += 1;
        *category_counts.entry(entry.category.clone()).or_insert(0) += 1;
    }
    Ok(Inventory {
        entries,
        total_bytes,
        total_lines,
        status_counts,
        subsystem_counts,
        phase_counts,
        priority_counts,
        category_counts,
    })
}

pub fn render_deletions_markdown(ledger: &DeletionLedger) -> String {
    let mut out = String::new();
    out.push_str("# Rust port deletion ledger (T11.131.8)\n\n");
    out.push_str("Generated deterministically by `port_inventory --write` from `research/rust-port-deletions.json`. ");
    out.push_str("Do not edit by hand: `port_inventory --check` fails when this ledger or this summary is stale, ");
    out.push_str("when a deleted path exists on disk, or when a frozen oracle digest disagrees with the manifest.\n\n");
    out.push_str("## Policy\n\n");
    out.push_str(&ledger.retirement.policy);
    out.push_str("\n\n");
    out.push_str(&format!("- Task: `{}`\n", ledger.task));
    out.push_str(&format!("- Title: {}\n", ledger.title));
    out.push_str(&format!(
        "- Retirement task: `{}`\n",
        ledger.retirement.task
    ));
    out.push_str(&format!(
        "- Retirement phase: `{}`\n",
        ledger.retirement.phase
    ));
    out.push_str(&format!("- Branch: `{}`\n", ledger.retirement.branch));
    out.push_str(&format!(
        "- Base commit: `{}`\n",
        ledger.retirement.base_commit
    ));
    out.push_str(&format!("- Receipt: `{}`\n", ledger.retirement.receipt));
    out.push_str(&format!("- Reason: `{}`\n", ledger.retirement.reason));
    out.push_str(&format!(
        "- Content digest (`sha256` over sorted `<path>\\t<sha256>\\t<bytes>\\t<lines>\\n` rows): `{}`\n\n",
        ledger.content_digest
    ));
    out.push_str("## Summary\n\n");
    out.push_str(&format!("- Schema: `{DELETIONS_SCHEMA}`\n"));
    out.push_str(&format!(
        "- Retired files: {}\n",
        ledger.counts.retired_files
    ));
    out.push_str(&format!(
        "- Retired bytes: {}\n",
        ledger.counts.retired_bytes
    ));
    out.push_str(&format!(
        "- Retired lines: {}\n",
        ledger.counts.retired_lines
    ));
    out.push_str(&format!(
        "- Frozen reference oracles retained permanently (not deleted): {}\n",
        ledger.counts.frozen_oracles_retained
    ));
    let map_table = |title: &str, map: &BTreeMap<String, u64>, out: &mut String| {
        out.push_str(&format!(
            "\n### {title}\n\n| key | retired files |\n|---|---:|\n"
        ));
        for (key, count) in map {
            out.push_str(&format!("| `{key}` | {count} |\n"));
        }
    };
    map_table("Counts by subsystem", &ledger.counts.by_subsystem, &mut out);
    map_table("Counts by phase", &ledger.counts.by_phase, &mut out);
    map_table("Counts by category", &ledger.counts.by_category, &mut out);
    map_table("Counts by priority", &ledger.counts.by_priority, &mut out);
    map_table("Counts by reason", &ledger.counts.by_reason, &mut out);

    out.push_str("\n## Frozen reference oracles retained permanently (not deleted)\n\n");
    out.push_str(&format!(
        "Manifest: `{}` (schema `{}`), retention policy `{}`. `port_inventory --check` validates every listed digest against the manifest and the on-disk oracle bytes.\n\n",
        ledger.oracle_retention.path,
        ledger.oracle_retention.schema,
        ledger.oracle_retention.retention_policy
    ));
    out.push_str("| frozen oracle path | bytes | sha256 | retention |\n|---|---:|---|---|\n");
    for oracle in &ledger.oracle_retention.retained {
        out.push_str(&format!(
            "| `{}` | {} | `{}` | {} |\n",
            oracle.path, oracle.bytes, oracle.sha256, oracle.retention
        ));
    }
    out.push_str("\n## Retired Python files (exact list)\n\n");
    out.push_str("| path | bytes | lines | sha256 | subsystem | category | phase | priority | target Rust owner | receipt | reason |\n");
    out.push_str("|---|---:|---:|---|---|---|---|---|---|---|---|\n");
    for entry in &ledger.entries {
        out.push_str(&format!(
            "| `{}` | {} | {} | `{}` | `{}` | `{}` | {} | {} | `{}` | `{}` | {} |\n",
            entry.path,
            entry.bytes,
            entry.lines,
            entry.sha256,
            entry.subsystem,
            entry.category,
            entry.phase,
            entry.priority,
            entry.target_owner,
            entry.receipt,
            entry.reason
        ));
    }
    out.push_str("\nEvery retired row is content-addressed by its pre-deletion sha256. Frozen reference oracles are never listed as deletions.\n");
    out
}

#[derive(Debug, Clone)]
pub struct WriteOutcome {
    pub total_files: usize,
    pub total_bytes: u64,
    pub total_lines: u64,
    pub json_bytes: usize,
    pub markdown_bytes: usize,
}

/// Write `research/rust-port-inventory.json` and `.md` atomically. Fails
/// closed on classification/override errors or an oversized ledger.
pub fn write_inventory(root: &Path) -> Result<WriteOutcome, Vec<InventoryProblem>> {
    let overrides = load_overrides(root)?;
    let inventory = analyze(root, &overrides)?;
    let deletion_ledger = load_deletion_ledger(root)?;
    let json_text = inventory.render_json();
    let md_text = inventory.render_markdown();
    if json_text.len() > MAX_EVIDENCE_BYTES {
        return Err(vec![InventoryProblem::new(
            "inventory-too-large",
            Some(INVENTORY_JSON_PATH.to_string()),
            format!(
                "{} bytes exceeds {} byte evidence limit",
                json_text.len(),
                MAX_EVIDENCE_BYTES
            ),
        )]);
    }
    if md_text.len() > MAX_EVIDENCE_BYTES {
        return Err(vec![InventoryProblem::new(
            "inventory-too-large",
            Some(INVENTORY_MD_PATH.to_string()),
            format!(
                "{} bytes exceeds {} byte evidence limit",
                md_text.len(),
                MAX_EVIDENCE_BYTES
            ),
        )]);
    }
    let deletions_md = deletion_ledger.as_ref().map(render_deletions_markdown);
    if let Some(text) = &deletions_md {
        if text.len() > MAX_EVIDENCE_BYTES {
            return Err(vec![InventoryProblem::new(
                "deletion-ledger-too-large",
                Some(DELETIONS_MD_PATH.to_string()),
                format!(
                    "{} bytes exceeds {} byte evidence limit",
                    text.len(),
                    MAX_EVIDENCE_BYTES
                ),
            )]);
        }
    }
    let json_path = root.join(INVENTORY_JSON_PATH);
    let md_path = root.join(INVENTORY_MD_PATH);
    if let Err(error) = fsutil::write_string_atomic(&json_path, &json_text) {
        return Err(vec![InventoryProblem::new(
            "inventory-write-failed",
            Some(INVENTORY_JSON_PATH.to_string()),
            error,
        )]);
    }
    if let Err(error) = fsutil::write_string_atomic(&md_path, &md_text) {
        return Err(vec![InventoryProblem::new(
            "inventory-write-failed",
            Some(INVENTORY_MD_PATH.to_string()),
            error,
        )]);
    }
    if let Some(text) = &deletions_md {
        if let Err(error) = fsutil::write_string_atomic(&root.join(DELETIONS_MD_PATH), text) {
            return Err(vec![InventoryProblem::new(
                "deletion-ledger-write-failed",
                Some(DELETIONS_MD_PATH.to_string()),
                error,
            )]);
        }
    }
    Ok(WriteOutcome {
        total_files: inventory.total_files(),
        total_bytes: inventory.total_bytes,
        total_lines: inventory.total_lines,
        json_bytes: json_text.len(),
        markdown_bytes: md_text.len(),
    })
}

#[derive(Debug, Clone)]
pub struct CheckResult {
    pub ok: bool,
    pub problems: Vec<InventoryProblem>,
    pub total_files: usize,
    pub total_bytes: u64,
    pub total_lines: u64,
    pub json_bytes: usize,
    pub markdown_bytes: usize,
}

impl CheckResult {
    pub fn summary(&self) -> String {
        if self.ok {
            format!(
                "PORT_INVENTORY_CHECK_OK files={} bytes={} lines={} json_bytes={} markdown_bytes={}",
                self.total_files,
                self.total_bytes,
                self.total_lines,
                self.json_bytes,
                self.markdown_bytes
            )
        } else {
            let codes: BTreeSet<&str> = self.problems.iter().map(|p| p.code).collect();
            format!(
                "PORT_INVENTORY_CHECK_FAIL problems={} codes={}",
                self.problems.len(),
                codes.into_iter().collect::<Vec<_>>().join(",")
            )
        }
    }
}

fn stale_detail(old: &[u8], new: &[u8]) -> String {
    if let (Ok(old_json), Ok(new_json)) = (json::parse(old), json::parse(new)) {
        let old_paths = json_file_hashes(&old_json);
        let new_paths = json_file_hashes(&new_json);
        if let (Some(old_paths), Some(new_paths)) = (old_paths, new_paths) {
            let added: Vec<&String> = new_paths
                .keys()
                .filter(|key| !old_paths.contains_key(*key))
                .collect();
            let removed: Vec<&String> = old_paths
                .keys()
                .filter(|key| !new_paths.contains_key(*key))
                .collect();
            let modified: Vec<&String> = new_paths
                .iter()
                .filter(|(key, hash)| {
                    old_paths
                        .get(*key)
                        .is_some_and(|old_hash| old_hash != *hash)
                })
                .map(|(key, _)| key)
                .collect();
            return format!(
                "ledger is stale: added={:?} removed={:?} modified={:?}",
                added, removed, modified
            );
        }
    }
    format!(
        "ledger is stale ({} bytes on disk, {} bytes expected)",
        old.len(),
        new.len()
    )
}

fn json_file_hashes(value: &Json) -> Option<BTreeMap<String, String>> {
    let files = value.get("files")?.as_array()?;
    let mut out = BTreeMap::new();
    for file in files {
        let path = file.get_str("path")?.to_string();
        let hash = file.get_str("sha256").unwrap_or("").to_string();
        out.insert(path, hash);
    }
    Some(out)
}

/// Fail-closed check: unclassified files, invalid/unknown overrides, stale
/// JSON/Markdown ledger, or an oversized ledger all produce failure.
pub fn check_inventory(root: &Path) -> CheckResult {
    let mut problems = Vec::new();
    let overrides = match load_overrides(root) {
        Ok(overrides) => overrides,
        Err(mut issues) => {
            problems.append(&mut issues);
            Overrides::default()
        }
    };
    let inventory = match analyze(root, &overrides) {
        Ok(inventory) => Some(inventory),
        Err(mut issues) => {
            problems.append(&mut issues);
            None
        }
    };
    let mut total_files = 0;
    let mut total_bytes = 0;
    let mut total_lines = 0;
    let mut json_bytes = 0;
    let mut markdown_bytes = 0;
    if let Some(inventory) = &inventory {
        total_files = inventory.total_files();
        total_bytes = inventory.total_bytes;
        total_lines = inventory.total_lines;
        let expected_json = inventory.render_json();
        let expected_md = inventory.render_markdown();
        json_bytes = expected_json.len();
        markdown_bytes = expected_md.len();
        if json_bytes > MAX_EVIDENCE_BYTES {
            problems.push(InventoryProblem::new(
                "inventory-too-large",
                Some(INVENTORY_JSON_PATH.to_string()),
                format!("{json_bytes} bytes exceeds {MAX_EVIDENCE_BYTES} byte evidence limit"),
            ));
        }
        if markdown_bytes > MAX_EVIDENCE_BYTES {
            problems.push(InventoryProblem::new(
                "inventory-too-large",
                Some(INVENTORY_MD_PATH.to_string()),
                format!("{markdown_bytes} bytes exceeds {MAX_EVIDENCE_BYTES} byte evidence limit"),
            ));
        }
        let json_path = root.join(INVENTORY_JSON_PATH);
        match fs::read(&json_path) {
            Ok(on_disk) => {
                if on_disk.len() > MAX_EVIDENCE_BYTES {
                    problems.push(InventoryProblem::new(
                        "ledger-too-large",
                        Some(INVENTORY_JSON_PATH.to_string()),
                        format!(
                            "{} bytes on disk exceeds {MAX_EVIDENCE_BYTES} byte evidence limit",
                            on_disk.len()
                        ),
                    ));
                }
                if on_disk != expected_json.as_bytes() {
                    problems.push(InventoryProblem::new(
                        "inventory-json-stale",
                        Some(INVENTORY_JSON_PATH.to_string()),
                        stale_detail(&on_disk, expected_json.as_bytes()),
                    ));
                }
            }
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                problems.push(InventoryProblem::new(
                    "inventory-json-missing",
                    Some(INVENTORY_JSON_PATH.to_string()),
                    "run `port_inventory --write` to generate the ledger",
                ));
            }
            Err(error) => problems.push(InventoryProblem::new(
                "inventory-json-unreadable",
                Some(INVENTORY_JSON_PATH.to_string()),
                error.to_string(),
            )),
        }
        let md_path = root.join(INVENTORY_MD_PATH);
        match fs::read(&md_path) {
            Ok(on_disk) => {
                if on_disk.len() > MAX_EVIDENCE_BYTES {
                    problems.push(InventoryProblem::new(
                        "ledger-too-large",
                        Some(INVENTORY_MD_PATH.to_string()),
                        format!(
                            "{} bytes on disk exceeds {MAX_EVIDENCE_BYTES} byte evidence limit",
                            on_disk.len()
                        ),
                    ));
                }
                if on_disk != expected_md.as_bytes() {
                    problems.push(InventoryProblem::new(
                        "inventory-md-stale",
                        Some(INVENTORY_MD_PATH.to_string()),
                        "Markdown tracker differs from the generated output",
                    ));
                }
            }
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                problems.push(InventoryProblem::new(
                    "inventory-md-missing",
                    Some(INVENTORY_MD_PATH.to_string()),
                    "run `port_inventory --write` to generate the tracker",
                ));
            }
            Err(error) => problems.push(InventoryProblem::new(
                "inventory-md-unreadable",
                Some(INVENTORY_MD_PATH.to_string()),
                error.to_string(),
            )),
        }
        match load_deletion_ledger(root) {
            Ok(Some(ledger)) => {
                let expected_deletions = render_deletions_markdown(&ledger);
                if expected_deletions.len() > MAX_EVIDENCE_BYTES {
                    problems.push(InventoryProblem::new(
                        "deletion-ledger-too-large",
                        Some(DELETIONS_MD_PATH.to_string()),
                        format!(
                            "{} bytes exceeds {MAX_EVIDENCE_BYTES} byte evidence limit",
                            expected_deletions.len()
                        ),
                    ));
                }
                let path = root.join(DELETIONS_MD_PATH);
                match fs::read(&path) {
                    Ok(on_disk) => {
                        if on_disk.len() > MAX_EVIDENCE_BYTES {
                            problems.push(InventoryProblem::new(
                                "deletion-ledger-too-large",
                                Some(DELETIONS_MD_PATH.to_string()),
                                format!(
                                    "{} bytes on disk exceeds {MAX_EVIDENCE_BYTES} byte evidence limit",
                                    on_disk.len()
                                ),
                            ));
                        }
                        if on_disk != expected_deletions.as_bytes() {
                            problems.push(InventoryProblem::new(
                                "deletion-ledger-md-stale",
                                Some(DELETIONS_MD_PATH.to_string()),
                                "deletion ledger Markdown summary differs from the generated output",
                            ));
                        }
                    }
                    Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                        problems.push(InventoryProblem::new(
                            "deletion-ledger-md-missing",
                            Some(DELETIONS_MD_PATH.to_string()),
                            "run `port_inventory --write` to generate the deletion ledger summary",
                        ));
                    }
                    Err(error) => problems.push(InventoryProblem::new(
                        "deletion-ledger-md-unreadable",
                        Some(DELETIONS_MD_PATH.to_string()),
                        error.to_string(),
                    )),
                }
            }
            Ok(None) => {}
            Err(mut issues) => problems.append(&mut issues),
        }
    }
    CheckResult {
        ok: problems.is_empty(),
        problems,
        total_files,
        total_bytes,
        total_lines,
        json_bytes,
        markdown_bytes,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn fixture(name: &str) -> std::path::PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!(
            "tekmerion-port-inventory-{name}-{}-{nanos}",
            std::process::id()
        ));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn write_file(root: &Path, rel: &str, text: &str) {
        let path = root.join(rel);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }

    fn sample_repo(name: &str) -> std::path::PathBuf {
        let root = fixture(name);
        write_file(
            &root,
            "tools/tekmerion_api.py",
            "#!/usr/bin/env python3\nimport argparse\nif __name__ == \"__main__\":\n    pass\n",
        );
        write_file(&root, "tools/todo_lint.py", "def lint():\n    return 1\n");
        write_file(&root, "tests/test_todo_lint.py", "import todo_lint\n");
        write_file(
            &root,
            "dev/failure_store/store.py",
            "class Store:\n    pass\n",
        );
        write_file(
            &root,
            "research/experiments/xcii533/run_sweep.py",
            "print('sweep')\n",
        );
        write_file(&root, ".bench/ignored.py", "print('ignored')\n");
        write_file(&root, "target/also_ignored.py", "print('ignored')\n");
        write_file(&root, ".git/ignored.py", "print('ignored')\n");
        write_file(&root, "tools/run_lint.sh", "python3 tools/todo_lint.py\n");
        root
    }

    #[test]
    fn classifies_known_paths_and_rejects_unknown_root_python() {
        let api = classify_builtin("tools/tekmerion_api.py").unwrap();
        assert_eq!(api.subsystem, "reference-api");
        assert_eq!(api.phase, "T11.131.2");
        assert_eq!(api.priority, "P0");
        let lint = classify_builtin("tools/receipt_lint.py").unwrap();
        assert_eq!(lint.subsystem, "governance");
        assert_eq!(lint.phase, "T11.131.5");
        let test = classify_builtin("tests/test_todo_lint.py").unwrap();
        assert_eq!(test.subsystem, "tests");
        assert_eq!(test.target_owner, "tests/test_todo_lint.rs");
        let store = classify_builtin("dev/failure_store/store.py").unwrap();
        assert_eq!(store.subsystem, "reference-api");
        assert_eq!(store.status, STATUS_BLOCKING);
        let sealed = classify_builtin("research/sealed/reserve2/apply_spend.py").unwrap();
        assert_eq!(sealed.phase, "T11.131.6");
        assert!(classify_builtin("weird_unclassified.py").is_none());
        assert!(classify_builtin("tools/not_a_real_tool.py").is_none());
    }

    #[test]
    fn scans_excludes_and_analyzes_fixture_deterministically() {
        let root = sample_repo("analyze");
        let overrides = Overrides::default();
        let inventory = analyze(&root, &overrides).unwrap();
        assert_eq!(inventory.total_files(), 5);
        let paths: Vec<&str> = inventory
            .entries
            .iter()
            .map(|entry| entry.path.as_str())
            .collect();
        assert_eq!(
            paths,
            vec![
                "dev/failure_store/store.py",
                "research/experiments/xcii533/run_sweep.py",
                "tests/test_todo_lint.py",
                "tools/tekmerion_api.py",
                "tools/todo_lint.py",
            ]
        );
        assert!(!paths
            .iter()
            .any(|path| path.contains(".bench") || path.contains("target")));
        let again = analyze(&root, &overrides).unwrap();
        assert_eq!(inventory.render_json(), again.render_json());
        assert_eq!(inventory.render_markdown(), again.render_markdown());
        let api = inventory
            .entries
            .iter()
            .find(|entry| entry.path == "tools/tekmerion_api.py")
            .unwrap();
        assert_eq!(api.interface, "cli");
        assert_eq!(api.status, STATUS_BLOCKING);
        let lint = inventory
            .entries
            .iter()
            .find(|entry| entry.path == "tools/todo_lint.py")
            .unwrap();
        assert_eq!(lint.callers_total, 1);
        assert_eq!(lint.callers, vec!["tools/run_lint.sh"]);
        assert_eq!(lint.related_tests, vec!["tests/test_todo_lint.py"]);
        let sweep = inventory
            .entries
            .iter()
            .find(|entry| entry.path == "research/experiments/xcii533/run_sweep.py")
            .unwrap();
        assert_eq!(
            sweep.target_owner,
            "src/bin/experiment_xcii533_run_sweep.rs"
        );
        assert!(inventory
            .render_json()
            .contains("\"schema\": \"tekmerion.rust-port-inventory/1\""));
        assert!(inventory.render_markdown().contains("## Migration order"));
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn check_passes_after_write_and_fails_on_stale_or_new_file() {
        let root = sample_repo("check");
        let outcome = write_inventory(&root).unwrap();
        assert_eq!(outcome.total_files, 5);
        assert!(outcome.json_bytes < MAX_EVIDENCE_BYTES);
        let first = check_inventory(&root);
        assert!(first.ok, "{:?}", first.problems);
        assert!(first.summary().starts_with("PORT_INVENTORY_CHECK_OK"));

        // Modify an existing file -> stale ledger.
        write_file(&root, "tools/todo_lint.py", "def lint():\n    return 2\n");
        let stale = check_inventory(&root);
        assert!(!stale.ok);
        assert!(stale
            .problems
            .iter()
            .any(|problem| problem.code == "inventory-json-stale"));
        assert!(check_inventory(&root)
            .summary()
            .contains("PORT_INVENTORY_CHECK_FAIL"));
        // Restoring makes it pass again.
        write_file(&root, "tools/todo_lint.py", "def lint():\n    return 1\n");
        assert!(check_inventory(&root).ok);

        // New unclassified .py -> fails with unclassified-python (and stale if ledger existed).
        write_file(&root, "new_script.py", "print('new')\n");
        let new_file = check_inventory(&root);
        assert!(!new_file.ok);
        assert!(new_file
            .problems
            .iter()
            .any(|problem| problem.code == "unclassified-python"
                && problem.path.as_deref() == Some("new_script.py")));
        // Writing must refuse while an unclassified file exists.
        let refused = write_inventory(&root).unwrap_err();
        assert!(refused
            .iter()
            .any(|problem| problem.code == "unclassified-python"));
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn new_classified_python_is_still_refused_as_stale() {
        let root = sample_repo("stale-new");
        write_inventory(&root).unwrap();
        write_file(
            &root,
            "tools/ots_status.py",
            "print('new but classified')\n",
        );
        let check = check_inventory(&root);
        assert!(!check.ok);
        assert!(check
            .problems
            .iter()
            .any(|problem| problem.code == "inventory-json-stale"));
        assert!(check
            .problems
            .iter()
            .any(|problem| problem.message.contains("tools/ots_status.py")));
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn overrides_refine_classification_and_validate_unknown_paths_and_ported_receipts() {
        let root = sample_repo("overrides");
        let overrides_path = root.join(OVERRIDES_PATH);
        fs::create_dir_all(overrides_path.parent().unwrap()).unwrap();
        fs::write(
            &overrides_path,
            br#"{
              "schema": "tekmerion.rust-port-overrides/1",
              "rules_version": 1,
              "no_new_python": true,
              "files": {
                "tools/todo_lint.py": {
                  "subsystem": "governance",
                  "target_owner": "src/bin/governance_lint.rs",
                  "status": "ported",
                  "receipt": "research/receipts/example.md"
                }
              }
            }"#,
        )
        .unwrap();
        let overrides = load_overrides(&root).unwrap();
        let inventory = analyze(&root, &overrides).unwrap();
        let lint = inventory
            .entries
            .iter()
            .find(|entry| entry.path == "tools/todo_lint.py")
            .unwrap();
        assert_eq!(lint.status, STATUS_PORTED);
        assert_eq!(lint.target_owner, "src/bin/governance_lint.rs");
        assert_eq!(
            lint.receipt.as_deref(),
            Some("research/receipts/example.md")
        );

        // A ported status without a receipt is refused.
        fs::write(
            &overrides_path,
            br#"{"schema":"tekmerion.rust-port-overrides/1","files":{"tools/todo_lint.py":{"status":"ported"}}}"#,
        )
        .unwrap();
        let problems = load_overrides(&root).unwrap_err();
        assert!(problems
            .iter()
            .any(|problem| problem.code == "ported-needs-receipt"));

        // An override for a non-Python/missing path is refused.
        fs::write(
            &overrides_path,
            br#"{"schema":"tekmerion.rust-port-overrides/1","files":{"tools/missing.py":{"status":"retired"}}}"#,
        )
        .unwrap();
        let overrides = load_overrides(&root).unwrap();
        let problems = analyze(&root, &overrides).unwrap_err();
        assert!(problems
            .iter()
            .any(|problem| problem.code == "retired-not-in-deletion-ledger"));
        let _ = fs::remove_dir_all(&root);
    }

    fn retired_todo_lint_entry(bytes: u64, lines: u64, sha: &str) -> DeletionEntry {
        DeletionEntry {
            path: "tools/todo_lint.py".to_string(),
            bytes,
            lines,
            sha256: sha.to_string(),
            status: STATUS_RETIRED.to_string(),
            subsystem: "governance".to_string(),
            category: "governance".to_string(),
            phase: "T11.131.5".to_string(),
            priority: "P0".to_string(),
            target_owner: "src/bin/todo_lint.rs".to_string(),
            receipt: "research/receipts/example.md".to_string(),
            notes: "retired test fixture".to_string(),
            interface: "cli".to_string(),
            related_tests: vec!["tests/test_todo_lint.py".to_string()],
            callers: vec!["tools/run_lint.sh".to_string()],
            callers_total: 1,
            callers_truncated: false,
            reason: RETIRED_REASON_DEFAULT.to_string(),
            retired_task: "T11.131.8".to_string(),
            retired_base_commit: "test-commit".to_string(),
            retired_receipt: "research/receipts/example.md".to_string(),
        }
    }

    fn count_map_json(map: &BTreeMap<String, u64>) -> Json {
        counts_to_json(map)
    }

    fn write_deletion_ledger_fixture(root: &Path, entries: &[DeletionEntry]) {
        let mut sorted = entries.to_vec();
        sorted.sort_by(|left, right| left.path.cmp(&right.path));
        let mut by_subsystem = BTreeMap::new();
        let mut by_phase = BTreeMap::new();
        let mut by_category = BTreeMap::new();
        let mut by_priority = BTreeMap::new();
        let mut by_reason = BTreeMap::new();
        let mut retired_bytes = 0u64;
        let mut retired_lines = 0u64;
        for entry in &sorted {
            retired_bytes += entry.bytes;
            retired_lines += entry.lines;
            *by_subsystem.entry(entry.subsystem.clone()).or_insert(0) += 1;
            *by_phase.entry(entry.phase.clone()).or_insert(0) += 1;
            *by_category.entry(entry.category.clone()).or_insert(0) += 1;
            *by_priority.entry(entry.priority.clone()).or_insert(0) += 1;
            *by_reason.entry(entry.reason.clone()).or_insert(0) += 1;
        }
        let digest = deletion_content_digest(&sorted);
        let deletions: Vec<Json> = sorted
            .iter()
            .map(|entry| {
                Json::object([
                    ("path", Json::Str(entry.path.clone())),
                    ("bytes", Json::UInt(entry.bytes)),
                    ("lines", Json::UInt(entry.lines)),
                    ("sha256", Json::Str(entry.sha256.clone())),
                    ("status", Json::Str(entry.status.clone())),
                    ("subsystem", Json::Str(entry.subsystem.clone())),
                    ("category", Json::Str(entry.category.clone())),
                    ("phase", Json::Str(entry.phase.clone())),
                    ("priority", Json::Str(entry.priority.clone())),
                    ("target_rust_owner", Json::Str(entry.target_owner.clone())),
                    ("receipt", Json::Str(entry.receipt.clone())),
                    ("notes", Json::Str(entry.notes.clone())),
                    ("interface", Json::Str(entry.interface.clone())),
                    (
                        "related_tests",
                        Json::array(
                            entry
                                .related_tests
                                .iter()
                                .map(|item| Json::Str(item.clone())),
                        ),
                    ),
                    (
                        "callers",
                        Json::array(entry.callers.iter().map(|item| Json::Str(item.clone()))),
                    ),
                    ("callers_total", Json::UInt(entry.callers_total as u64)),
                    ("callers_truncated", Json::Bool(entry.callers_truncated)),
                    ("reason", Json::Str(entry.reason.clone())),
                    (
                        "retired_in",
                        Json::object([
                            ("task", Json::Str(entry.retired_task.clone())),
                            ("base_commit", Json::Str(entry.retired_base_commit.clone())),
                            ("receipt", Json::Str(entry.retired_receipt.clone())),
                        ]),
                    ),
                ])
            })
            .collect();
        let document = Json::object([
            ("schema", Json::Str(DELETIONS_SCHEMA.to_string())),
            ("task", Json::Str("T11.131.8".to_string())),
            ("title", Json::Str("test deletion ledger".to_string())),
            (
                "generated_from",
                Json::object([
                    ("inventory_path", Json::Str(INVENTORY_JSON_PATH.to_string())),
                    ("inventory_schema", Json::Str(INVENTORY_SCHEMA.to_string())),
                    ("overrides_path", Json::Str(OVERRIDES_PATH.to_string())),
                    ("overrides_schema", Json::Str(OVERRIDES_SCHEMA.to_string())),
                    (
                        "oracle_manifest_path",
                        Json::Str(ORACLE_MANIFEST_PATH.to_string()),
                    ),
                    (
                        "oracle_manifest_schema",
                        Json::Str(ORACLE_MANIFEST_SCHEMA.to_string()),
                    ),
                    ("base_commit", Json::Str("test-commit".to_string())),
                ]),
            ),
            (
                "retirement",
                Json::object([
                    ("task", Json::Str("T11.131.8".to_string())),
                    ("phase", Json::Str("test".to_string())),
                    ("branch", Json::Str("staging".to_string())),
                    ("base_commit", Json::Str("test-commit".to_string())),
                    (
                        "receipt",
                        Json::Str("research/receipts/t11_131_8_python_retirement.md".to_string()),
                    ),
                    ("reason", Json::Str(RETIRED_REASON_DEFAULT.to_string())),
                    ("policy", Json::Str("test policy".to_string())),
                ]),
            ),
            (
                "oracle_retention",
                Json::object([
                    ("path", Json::Str(ORACLE_MANIFEST_PATH.to_string())),
                    ("schema", Json::Str(ORACLE_MANIFEST_SCHEMA.to_string())),
                    (
                        "retention_policy",
                        Json::Str("frozen-oracle-permanent".to_string()),
                    ),
                    ("oracle_count", Json::UInt(0)),
                    ("retained", Json::array(Vec::new())),
                ]),
            ),
            (
                "counts",
                Json::object([
                    ("retired_files", Json::UInt(sorted.len() as u64)),
                    ("retired_bytes", Json::UInt(retired_bytes)),
                    ("retired_lines", Json::UInt(retired_lines)),
                    ("frozen_oracles_retained", Json::UInt(0)),
                    ("by_subsystem", count_map_json(&by_subsystem)),
                    ("by_phase", count_map_json(&by_phase)),
                    ("by_category", count_map_json(&by_category)),
                    ("by_priority", count_map_json(&by_priority)),
                    ("by_reason", count_map_json(&by_reason)),
                ]),
            ),
            (
                "content_digest",
                Json::object([
                    ("algorithm", Json::Str("sha256".to_string())),
                    ("description", Json::Str("test digest".to_string())),
                    ("value", Json::Str(digest)),
                ]),
            ),
            ("deletions", Json::Arr(deletions)),
        ]);
        let path = root.join(DELETIONS_JSON_PATH);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, format!("{}\n", json::encode_pretty(&document, 2))).unwrap();
    }

    fn write_empty_oracle_manifest(root: &Path) {
        write_file(
            root,
            ORACLE_MANIFEST_PATH,
            "{\"schema\":\"tekmerion.rust-oracle-parity/1\",\"oracles\":[]}\n",
        );
    }

    #[test]
    fn retired_status_requires_deletion_ledger_and_invalid_status_priority_are_refused() {
        let root = sample_repo("statuses");
        let overrides_path = root.join(OVERRIDES_PATH);
        fs::create_dir_all(overrides_path.parent().unwrap()).unwrap();
        fs::write(
            &overrides_path,
            br#"{"schema":"tekmerion.rust-port-overrides/1","files":{"tools/todo_lint.py":{"status":"retired","priority":"P2"}}}"#,
        )
        .unwrap();
        let overrides = load_overrides(&root).unwrap();
        let problems = analyze(&root, &overrides).unwrap_err();
        assert!(problems
            .iter()
            .any(|problem| problem.code == "retired-path-exists"));
        fs::write(
            &overrides_path,
            br#"{"schema":"tekmerion.rust-port-overrides/1","files":{"tools/todo_lint.py":{"status":"done","priority":"PX"}}}"#,
        )
        .unwrap();
        let problems = load_overrides(&root).unwrap_err();
        assert!(problems
            .iter()
            .any(|problem| problem.code == "overrides-invalid-status"));
        assert!(problems
            .iter()
            .any(|problem| problem.code == "overrides-invalid-priority"));
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn retired_with_deletion_ledger_is_accepted_and_reconstruction_is_refused() {
        let root = sample_repo("retired-ledger");
        let content = "def lint():\n    return 1\n";
        write_file(&root, "tools/todo_lint.py", content);
        let bytes = content.len() as u64;
        let lines = content.lines().count() as u64;
        let sha = sha256::hex(content.as_bytes());
        let entry = retired_todo_lint_entry(bytes, lines, &sha);
        fs::create_dir_all(root.join(OVERRIDES_PATH).parent().unwrap()).unwrap();
        fs::write(
            root.join(OVERRIDES_PATH),
            br#"{"schema":"tekmerion.rust-port-overrides/1","no_new_python":true,"rules_version":1,"files":{"tools/todo_lint.py":{"status":"retired","receipt":"research/receipts/example.md","notes":"retired test fixture"}}}"#,
        )
        .unwrap();
        write_empty_oracle_manifest(&root);
        write_deletion_ledger_fixture(&root, &[entry.clone()]);
        fs::remove_file(root.join("tools/todo_lint.py")).unwrap();

        let outcome = write_inventory(&root).unwrap();
        assert_eq!(outcome.total_files, 5);
        let check = check_inventory(&root);
        assert!(check.ok, "{:?}", check.problems);
        let inventory = json::parse(&fs::read(root.join(INVENTORY_JSON_PATH)).unwrap()).unwrap();
        let files = inventory.get_array("files").unwrap();
        let lint = files
            .iter()
            .find(|file| file.get_str("path") == Some("tools/todo_lint.py"))
            .unwrap();
        assert_eq!(lint.get_str("status"), Some(STATUS_RETIRED));
        assert_eq!(lint.get_u64("bytes"), Some(bytes));
        assert_eq!(lint.get_u64("lines"), Some(lines));
        assert_eq!(lint.get_str("sha256"), Some(sha.as_str()));
        assert_eq!(
            lint.get_str("target_rust_owner"),
            Some("src/bin/todo_lint.rs")
        );
        assert_eq!(
            lint.get_str("receipt"),
            Some("research/receipts/example.md")
        );
        assert_eq!(lint.get_str("notes"), Some("retired test fixture"));
        assert_eq!(inventory.get_u64("total_files"), Some(files.len() as u64));

        // Re-creating a deleted path is refused.
        write_file(&root, "tools/todo_lint.py", content);
        let recreated = check_inventory(&root);
        assert!(!recreated.ok);
        assert!(recreated
            .problems
            .iter()
            .any(|problem| problem.code == "deletion-ledger-path-exists"));
        fs::remove_file(root.join("tools/todo_lint.py")).unwrap();
        assert!(check_inventory(&root).ok);
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn deletion_ledger_rejects_duplicate_conflicting_and_unknown_entries() {
        let root = sample_repo("retired-conflicts");
        let content = "def lint():\n    return 1\n";
        let bytes = content.len() as u64;
        let lines = content.lines().count() as u64;
        let sha = sha256::hex(content.as_bytes());
        let entry = retired_todo_lint_entry(bytes, lines, &sha);
        let overrides_path = root.join(OVERRIDES_PATH);
        fs::create_dir_all(overrides_path.parent().unwrap()).unwrap();
        write_empty_oracle_manifest(&root);
        fs::remove_file(root.join("tools/todo_lint.py")).unwrap();

        // Duplicate paths in the ledger are refused.
        write_deletion_ledger_fixture(&root, &[entry.clone(), entry.clone()]);
        fs::write(
            &overrides_path,
            br#"{"schema":"tekmerion.rust-port-overrides/1","files":{"tools/todo_lint.py":{"status":"retired","receipt":"research/receipts/example.md","notes":"retired test fixture"}}}"#,
        )
        .unwrap();
        let overrides = load_overrides(&root).unwrap();
        let problems = analyze(&root, &overrides).unwrap_err();
        assert!(problems
            .iter()
            .any(|problem| problem.code == "deletion-ledger-duplicate-path"));

        // A conflicting override status is refused.
        write_deletion_ledger_fixture(&root, &[entry.clone()]);
        fs::write(
            &overrides_path,
            br#"{"schema":"tekmerion.rust-port-overrides/1","files":{"tools/todo_lint.py":{"status":"ported","receipt":"research/receipts/example.md","notes":"retired test fixture"}}}"#,
        )
        .unwrap();
        let overrides = load_overrides(&root).unwrap();
        let problems = analyze(&root, &overrides).unwrap_err();
        assert!(problems
            .iter()
            .any(|problem| problem.code == "deletion-ledger-status-conflict"));

        // A conflicting override note is refused.
        fs::write(
            &overrides_path,
            br#"{"schema":"tekmerion.rust-port-overrides/1","files":{"tools/todo_lint.py":{"status":"retired","receipt":"research/receipts/example.md","notes":"different notes"}}}"#,
        )
        .unwrap();
        let overrides = load_overrides(&root).unwrap();
        let problems = analyze(&root, &overrides).unwrap_err();
        assert!(problems
            .iter()
            .any(|problem| problem.code == "deletion-ledger-conflicting-override"));

        // A ledger entry with no override classification row is refused.
        fs::write(
            &overrides_path,
            br#"{"schema":"tekmerion.rust-port-overrides/1","files":{}}"#,
        )
        .unwrap();
        let overrides = load_overrides(&root).unwrap();
        let problems = analyze(&root, &overrides).unwrap_err();
        assert!(problems
            .iter()
            .any(|problem| problem.code == "deletion-ledger-unknown-path"));
        let _ = fs::remove_dir_all(&root);
    }
}

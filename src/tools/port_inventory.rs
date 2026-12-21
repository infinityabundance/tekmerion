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
pub const RULES_VERSION: u64 = 1;
pub const INVENTORY_JSON_PATH: &str = "research/rust-port-inventory.json";
pub const INVENTORY_MD_PATH: &str = "research/rust-port-inventory.md";
pub const OVERRIDES_PATH: &str = "research/rust-port-inventory.overrides.json";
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

/// Analyze the repository tree and return the complete inventory or every
/// fail-closed problem found.
pub fn analyze(root: &Path, overrides: &Overrides) -> Result<Inventory, Vec<InventoryProblem>> {
    let files = scan_python(root).map_err(|error| {
        vec![InventoryProblem::new(
            "scan-failed",
            None,
            format!("cannot scan Python files: {error}"),
        )]
    })?;
    let all_paths: BTreeSet<String> = files.iter().map(|file| file.path.clone()).collect();
    let mut problems = Vec::new();
    for override_path in overrides.files.keys() {
        if !all_paths.contains(override_path) {
            problems.push(InventoryProblem::new(
                "unknown-override",
                Some(override_path.clone()),
                "override names a path that is not a scanned Python file",
            ));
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
                let related_tests = build_related_tests(&file.path, stem, &all_paths);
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
            .any(|problem| problem.code == "unknown-override"));
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn retired_status_is_accepted_and_invalid_status_priority_are_refused() {
        let root = sample_repo("statuses");
        let overrides_path = root.join(OVERRIDES_PATH);
        fs::create_dir_all(overrides_path.parent().unwrap()).unwrap();
        fs::write(
            &overrides_path,
            br#"{"schema":"tekmerion.rust-port-overrides/1","files":{"tools/todo_lint.py":{"status":"retired","priority":"P2"}}}"#,
        )
        .unwrap();
        let overrides = load_overrides(&root).unwrap();
        let inventory = analyze(&root, &overrides).unwrap();
        let lint = inventory
            .entries
            .iter()
            .find(|entry| entry.path == "tools/todo_lint.py")
            .unwrap();
        assert_eq!(lint.status, STATUS_RETIRED);
        assert_eq!(lint.priority, "P2");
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
}

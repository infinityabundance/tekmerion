//! T11.123 Radical Mathematical Memory Efficiency Programme — Rust-native core.
//!
//! **Not on the verdict path.** A Rust-native prototype implementing and
//! measuring the mechanisms for T11.123.3 (canonical persistent DAG),
//! T11.123.4 (liveness / bounded live state), T11.123.10 (modeled space
//! certificates), T11.123.11 (pebbling scheduler in the Rust DAG planning
//! path), T11.123.15 (deterministic memory-scaling benchmark) and T11.123.16
//! (constructor bounds, anchors and regression gates).
//!
//! It does not modify or replace the HOL Light emitter, the stock HOL Light
//! kernel, or the native bit-vector verdict path. Emitted-proof integration
//! remains blocked/partial as recorded in the programme status section and the
//! T11.123.17 ledger.

pub mod arithmetic;
pub mod bench;
pub mod dag;
pub mod liveness;
pub mod replay;
pub mod shared_kernel;
pub mod symbolic;

use std::fs;
use std::path::{Path, PathBuf};

use crate::tools::json::{self, Json};
use crate::tools::sha256;

pub use bench::{
    build_limb_dag, build_linear_system_graph, build_shared_dag, build_unbalanced_canonical_dag,
    render_markdown, run_benchmark, summarize_dag, DagSummary, REPORT_SCHEMA, REPORT_TASK,
};
pub use dag::{
    replicate_into_weak_interner, CanonicalDag, CompactionReport, DagAccounting, DagStats,
    EquivalenceClaim, EquivalenceWitness, MemError, MemResult, NodeData, NodeDesc, NodeId,
    NodeKind, PersistentState, RewriteRule, TransformationCert, DEFAULT_INTERN_TABLE_ENTRIES,
};
pub use liveness::{
    admit_space_certificate, analyze_liveness, build_peak_ladder, check_constructor_gate,
    check_regression_gate, derive_declared_space_certificate, derive_space_certificate,
    exact_min_peak_order, greedy_ready_order, load_recorded_baselines, plan_dag_evaluation,
    replay_streaming, schedule_order, sethi_ullman_order, AnchoredBaseline, BoundedRetentionCache,
    CandidatePeak, ConstructorBounds, ConstructorGateVerdict, DagEvaluationPlan, DepGraph, DepNode,
    LadderRung, LivenessReport, PeakLadder, PhaseArena, RegressionBaseline, RegressionGateVerdict,
    ReplayReport, SchedulePlan, SpaceCertificate, PEAK_LADDER_MULTIPLIERS,
};

pub const DEFAULT_REPORT_REL: &str =
    "research/receipts/t11_123_measurements/memory_efficiency_report.json";
pub const DEFAULT_MARKDOWN_REL: &str =
    "research/receipts/t11_123_measurements/memory_efficiency_report.md";

/// Verify the report's self-digest over the canonical JSON excluding the
/// `report_digest_sha256` member.
pub fn verify_report_digest(report: &Json) -> bool {
    let Some(expected) = report.get("report_digest_sha256").and_then(Json::as_str) else {
        return false;
    };
    let Some(map) = report.as_obj() else {
        return false;
    };
    let mut clone = map.clone();
    clone.remove("report_digest_sha256");
    let digest = sha256::hex(json::encode(&Json::Obj(clone)).as_bytes());
    digest == expected
}

fn default_root() -> PathBuf {
    std::env::var_os("TEKMERION_REPO_ROOT")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")))
}

fn usage() -> String {
    "usage: memory_efficiency [--json] [--root <dir>] [--out <path>] [--markdown <path>] [--verify-determinism]\n\
     --json                 emit deterministic JSON to stdout (default when no output path is given)\n\
     --root <dir>           repository root used only to read recorded baseline receipts\n\
     --out <path>           write deterministic JSON report to <path>\n\
     --markdown <path>      write deterministic Markdown report to <path>\n\
     --verify-determinism   run the benchmark twice and require byte-identical JSON\n"
        .to_string()
}

pub fn run_cli(argv: &[String]) -> i32 {
    let mut root = default_root();
    let mut out_path: Option<PathBuf> = None;
    let mut markdown_path: Option<PathBuf> = None;
    let mut verify_determinism = false;
    let mut json_stdout = false;
    let mut index = 0usize;
    while index < argv.len() {
        match argv[index].as_str() {
            "--help" | "-h" => {
                print!("{}", usage());
                return 0;
            }
            "--json" => {
                json_stdout = true;
                index += 1;
            }
            "--root" => {
                let Some(value) = argv.get(index + 1) else {
                    eprintln!("memory_efficiency: --root requires a directory");
                    return 2;
                };
                root = PathBuf::from(value);
                index += 2;
            }
            "--out" => {
                let Some(value) = argv.get(index + 1) else {
                    eprintln!("memory_efficiency: --out requires a path");
                    return 2;
                };
                out_path = Some(PathBuf::from(value));
                index += 2;
            }
            "--markdown" => {
                let Some(value) = argv.get(index + 1) else {
                    eprintln!("memory_efficiency: --markdown requires a path");
                    return 2;
                };
                markdown_path = Some(PathBuf::from(value));
                index += 2;
            }
            "--verify-determinism" => {
                verify_determinism = true;
                index += 1;
            }
            other => {
                eprintln!("memory_efficiency: unknown argument {other}\n{}", usage());
                return 2;
            }
        }
    }

    let first = match run_benchmark(Some(&root)) {
        Ok(report) => report,
        Err(error) => {
            eprintln!("memory_efficiency: benchmark refused: {error}");
            return 1;
        }
    };
    if !verify_report_digest(&first) {
        eprintln!("memory_efficiency: internal report digest verification failed");
        return 1;
    }
    let encoded = json::encode(&first);

    if verify_determinism {
        let second = match run_benchmark(Some(&root)) {
            Ok(report) => report,
            Err(error) => {
                eprintln!("memory_efficiency: determinism rerun refused: {error}");
                return 1;
            }
        };
        let second_encoded = json::encode(&second);
        if second_encoded != encoded {
            eprintln!("memory_efficiency: determinism check FAILED (JSON bytes differ)");
            return 1;
        }
        if !verify_report_digest(&second) {
            eprintln!("memory_efficiency: determinism rerun digest verification failed");
            return 1;
        }
        eprintln!(
            "memory_efficiency: determinism ok digest={}",
            first
                .get("report_digest_sha256")
                .and_then(Json::as_str)
                .unwrap_or("?")
        );
    }

    if let Some(path) = &out_path {
        if let Err(error) = write_report_file(path, &format!("{encoded}\n")) {
            eprintln!(
                "memory_efficiency: cannot write {}: {error}",
                path.display()
            );
            return 1;
        }
        println!(
            "memory_efficiency: wrote {} digest={}",
            path.display(),
            first
                .get("report_digest_sha256")
                .and_then(Json::as_str)
                .unwrap_or("?")
        );
    }
    if let Some(path) = &markdown_path {
        let markdown = render_markdown(&first);
        if let Err(error) = write_report_file(path, &markdown) {
            eprintln!(
                "memory_efficiency: cannot write {}: {error}",
                path.display()
            );
            return 1;
        }
        println!(
            "memory_efficiency: wrote {} ({} bytes)",
            path.display(),
            markdown.len()
        );
    }
    if out_path.is_none() && markdown_path.is_none() || json_stdout {
        println!("{encoded}");
    }
    0
}

fn write_report_file(path: &Path, content: &str) -> std::io::Result<()> {
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent)?;
        }
    }
    fs::write(path, content)
}

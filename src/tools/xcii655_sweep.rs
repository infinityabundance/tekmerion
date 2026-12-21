//! Native port of `research/experiments/xcii655/run_sweep.py`.

use std::path::Path;

use crate::tools::xcii6_sweep::{self as sweep, CmaddSweepConfig};

pub const CONFIG: CmaddSweepConfig = CmaddSweepConfig {
    bench_rel: ".bench/xcii655",
    log_dir_rel: ".bench/xcii655/logs",
    default_generator_manifest: "research/experiments/xcii655/generator-manifest.json",
    default_results: ".bench/xcii655/results.jsonl",
    default_variant_manifest: "research/experiments/xcii655/variant-manifest.json",
    default_ledger: ".bench/xcii655/sessions.jsonl",
    task: "x86.bignum_cmadd.BIGNUM_CMADD_CORRECT",
    cap: "12G",
    timeout: "900",
    abs_paths: false,
};

pub fn run_cli(argv: &[String], root: &Path) -> i32 {
    sweep::run_cmadd_sweep(&CONFIG, &crate::tools::xcii655_generate::CONFIG, argv, root)
}

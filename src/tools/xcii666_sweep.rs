//! Native port of `research/experiments/xcii666/run_sweep.py`.

use std::path::Path;

use crate::tools::xcii6_sweep::{self as sweep, CmaddSweepConfig};

pub const CONFIG: CmaddSweepConfig = CmaddSweepConfig {
    bench_rel: ".bench/xcii666",
    log_dir_rel: ".bench/xcii666/logs",
    default_generator_manifest: "research/experiments/xcii666/generator-manifest.json",
    default_results: ".bench/xcii666/results.jsonl",
    default_variant_manifest: "research/experiments/xcii666/variant-manifest.json",
    default_ledger: ".bench/xcii666/sessions.jsonl",
    task: "x86.bignum_cmadd.BIGNUM_CMADD_CORRECT",
    cap: "12G",
    timeout: "900",
    abs_paths: true,
};

pub fn run_cli(argv: &[String], root: &Path) -> i32 {
    sweep::run_cmadd_sweep(
        &CONFIG,
        &crate::tools::xcii666_generate::CONFIG,
        argv,
        root,
    )
}

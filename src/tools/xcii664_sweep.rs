//! Native port of `research/experiments/xcii664/run_sweep.py`.

use std::path::Path;

use crate::tools::xcii6_sweep::{self as sweep, CmaddSweepConfig};

pub const CONFIG: CmaddSweepConfig = CmaddSweepConfig {
    bench_rel: ".bench/xcii664",
    log_dir_rel: ".bench/xcii664/logs",
    default_generator_manifest: "research/experiments/xcii664/generator-manifest.json",
    default_results: ".bench/xcii664/results.jsonl",
    default_variant_manifest: "research/experiments/xcii664/variant-manifest.json",
    default_ledger: ".bench/xcii664/sessions.jsonl",
    task: "x86.bignum_cmadd.BIGNUM_CMADD_CORRECT",
    cap: "12G",
    timeout: "900",
    abs_paths: true,
};

pub fn run_cli(argv: &[String], root: &Path) -> i32 {
    sweep::run_cmadd_sweep(
        &CONFIG,
        &crate::tools::xcii664_generate::CONFIG,
        argv,
        root,
    )
}

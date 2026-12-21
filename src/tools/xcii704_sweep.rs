//! Native port of `research/experiments/xcii704/run_sweep.py`.

use std::path::Path;

use crate::tools::xcii704_generate;
use crate::tools::xcii_widened_sweep::{self as sweep, WidenedSweepConfig};

pub const CONFIG: WidenedSweepConfig = WidenedSweepConfig {
    experiment: "XCII.704",
    tag: "xcii704",
    operators: &["register_permutation"],
    adaptation_fields: true,
    generator: &xcii704_generate::CONFIG,
    default_generator_manifest: "research/experiments/xcii704/generator-manifest.json",
    default_results: ".bench/xcii704/results.jsonl",
    default_variant_manifest: "research/experiments/xcii704/variant-manifest.json",
    default_ledger: ".bench/xcii704/sessions.jsonl",
    bench_rel: ".bench/xcii704",
    log_dir_rel: ".bench/xcii704/logs",
    new_style: true,
};

pub fn run_cli(argv: &[String], root: &Path) -> i32 {
    sweep::run_cli(&CONFIG, argv, root)
}

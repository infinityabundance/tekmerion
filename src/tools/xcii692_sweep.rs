//! Native port of `research/experiments/xcii692/run_sweep.py`.

use std::path::Path;

use crate::tools::xcii692_generate;
use crate::tools::xcii_widened_sweep::{self as sweep, WidenedSweepConfig};

pub const CONFIG: WidenedSweepConfig = WidenedSweepConfig {
    experiment: "XCII.692",
    tag: "xcii692",
    operators: &["register_permutation"],
    adaptation_fields: true,
    generator: &xcii692_generate::CONFIG,
    default_generator_manifest: "research/experiments/xcii692/generator-manifest.json",
    default_results: ".bench/xcii692/results.jsonl",
    default_variant_manifest: "research/experiments/xcii692/variant-manifest.json",
    default_ledger: ".bench/xcii692/sessions.jsonl",
    bench_rel: ".bench/xcii692",
    log_dir_rel: ".bench/xcii692/logs",
    new_style: false,
};

pub fn run_cli(argv: &[String], root: &Path) -> i32 {
    sweep::run_cli(&CONFIG, argv, root)
}

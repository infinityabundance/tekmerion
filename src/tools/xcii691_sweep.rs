//! Native port of `research/experiments/xcii691/run_sweep.py`.

use std::path::Path;

use crate::tools::xcii691_generate;
use crate::tools::xcii_widened_sweep::{self as sweep, WidenedSweepConfig};

pub const CONFIG: WidenedSweepConfig = WidenedSweepConfig {
    experiment: "XCII.691",
    tag: "xcii691",
    operators: &["register_permutation", "instruction_substitution"],
    adaptation_fields: false,
    generator: &xcii691_generate::CONFIG,
    default_generator_manifest: "research/experiments/xcii691/generator-manifest.json",
    default_results: ".bench/xcii691/results.jsonl",
    default_variant_manifest: "research/experiments/xcii691/variant-manifest.json",
    default_ledger: ".bench/xcii691/sessions.jsonl",
    bench_rel: ".bench/xcii691",
    log_dir_rel: ".bench/xcii691/logs",
    new_style: false,
};

pub fn run_cli(argv: &[String], root: &Path) -> i32 {
    sweep::run_cli(&CONFIG, argv, root)
}

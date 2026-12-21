//! Native Rust port of `research/experiments/xcii548/freeze_run.py`
//! (T11.131.7f).

use std::path::Path;

use crate::tools::experiment_freeze as common;
use crate::tools::experiment_identity::{self as identity, IdentitySpec};
use crate::tools::py_json::J;

pub const DELIVERABLE: &str = "T11.93.1";
pub const EXPERIMENT: &str = "XCII.548";
pub const EMITTER: &str = "target/debug/emit_x86";
pub const PASS_CLOSE: &str = "src/tools/arith_derive/pass_close.rs";
pub const GENERATOR: &str = "research/experiments/xcii464/generate_variants.py";
pub const POPULATION: &str = "research/experiments/xcii548/generator-manifest.json";
pub const MANIFEST: &str = "research/experiments/xcii548/variant-manifest.json";
pub const FREEZE: &str = "research/experiments/xcii548/sweep-freeze.json";

pub fn spec() -> IdentitySpec {
    IdentitySpec {
        deliverable: DELIVERABLE.to_string(),
        experiment: EXPERIMENT.to_string(),
        emitter_path: EMITTER.to_string(),
        pass_close_path: PASS_CLOSE.to_string(),
        generator_path: GENERATOR.to_string(),
        population_path: POPULATION.to_string(),
        manifest_path: MANIFEST.to_string(),
        hol_entry_files: vec![
            ".bench/hol-light-stamp3/hol.sh".to_string(),
            ".bench/hol-light-stamp3/hol_lib.cmxa".to_string(),
        ],
        library_files: vec![
            ".bench/xcii34/gen/x25_prelude_x86.cmx".to_string(),
            ".bench/xcii34/gen/x25_prelude_x86.ml".to_string(),
            ".bench/xcii34/gen/x25_defs.cmx".to_string(),
            ".bench/xcii34/gen/x25_defs.ml".to_string(),
        ],
        seeds: vec![
            ("register_permutation".to_string(), J::int(5334)),
            ("schedule_reordering".to_string(), J::int(5335)),
            ("instruction_substitution".to_string(), J::int(5336)),
        ],
        budgets: vec![
            ("cap".to_string(), "3G".to_string()),
            ("timeout".to_string(), "900".to_string()),
        ],
    }
}

pub fn compute_identity(repo: &Path) -> Result<J, String> {
    common::compute_identity(&spec(), repo)
}

pub fn compute_freeze(repo: &Path) -> Result<J, String> {
    common::compute_freeze(&spec(), repo)
}

pub fn write_freeze(path: &Path, repo: &Path) -> Result<J, String> {
    common::write_freeze(&spec(), path, repo)
}

pub fn check_freeze(path: &Path, repo: &Path, live: Option<&J>) -> Result<J, String> {
    identity::require_clean_src(repo).map_err(|e| e.0)?;
    let frozen = common::load_freeze(path)?;
    common::check_single_identity(&frozen, path, &spec(), repo, live, true)?;
    Ok(frozen)
}

pub fn migrate(legacy_path: &Path, path: &Path, repo: &Path) -> Result<J, String> {
    common::migrate(&spec(), legacy_path, path, repo)
}

pub fn run_cli(argv: &[String], root: &Path) -> i32 {
    common::run_standard_freeze_cli(&spec(), FREEZE, argv, root)
}

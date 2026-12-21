//! Native Rust port of `research/experiments/xcii555/freeze_run.py`
//! (T11.131.7f).

use std::path::Path;

use crate::tools::experiment_freeze as common;
use crate::tools::experiment_identity::{self as identity, IdentitySpec};
use crate::tools::py_json::J;

pub const DELIVERABLE: &str = "T11.95.4";
pub const EXPERIMENT: &str = "XCII.555";
pub const EMITTER: &str = "target/release/emit";
pub const PASS_CLOSE: &str = "src/tools/arith_derive/pass_close.rs";
pub const GENERATOR: &str = "research/experiments/xcii555/make_permuted.py";
pub const POPULATION: &str = "research/experiments/xcii555/population.json";
pub const MANIFEST: &str = "research/experiments/xcii555/variant-manifest.json";
pub const FREEZE: &str = "research/experiments/xcii555/sweep-freeze.json";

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
            ".bench/xcii34/gen/x25_prelude_arm.cmx".to_string(),
            ".bench/xcii34/gen/x25_prelude_arm.ml".to_string(),
            ".bench/xcii34/gen/x25_defs.cmx".to_string(),
            ".bench/xcii34/gen/x25_defs.ml".to_string(),
            ".bench/xcii34/gen/x25_prelude_x86.cmx".to_string(),
            ".bench/xcii34/gen/x25_prelude_x86.ml".to_string(),
        ],
        seeds: Vec::new(),
        budgets: vec![
            ("cap".to_string(), "3G".to_string()),
            ("timeout".to_string(), "600".to_string()),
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
    common::check_single_identity(&frozen, path, &spec(), repo, live, false)?;
    Ok(frozen)
}

pub fn run_cli(argv: &[String], root: &Path) -> i32 {
    let mut write = false;
    let mut check = false;
    let mut file: Option<String> = None;
    let mut i = 0usize;
    while i < argv.len() {
        let arg = &argv[i];
        let (name, inline) = match arg.split_once('=') {
            Some((name, value)) if name.starts_with("--") => {
                (name.to_string(), Some(value.to_string()))
            }
            _ => (arg.clone(), None),
        };
        match name.as_str() {
            "--write" => write = true,
            "--check" => check = true,
            "--file" => {
                let value = match inline {
                    Some(value) => value,
                    None => {
                        i += 1;
                        if i >= argv.len() {
                            eprintln!(
                                "freeze_run.py: error: argument --file: expected one argument"
                            );
                            return 2;
                        }
                        argv[i].clone()
                    }
                };
                file = Some(value);
            }
            "-h" | "--help" => {
                println!("usage: freeze_run.py [-h] (--write | --check) [--file FILE]");
                return 0;
            }
            other => {
                eprintln!("freeze_run.py: error: unrecognized arguments: {other}");
                return 2;
            }
        }
        i += 1;
    }
    if write == check {
        eprintln!("freeze_run.py: error: one of the arguments --write --check is required");
        return 2;
    }
    let path = common::default_path(root, FREEZE, file.as_deref());
    if write {
        match write_freeze(&path, root) {
            Ok(data) => {
                let id = data.get("experiment_id").and_then(J::as_str).unwrap_or("");
                let payload = J::obj(vec![("experiment_id", J::str(id))]);
                println!("wrote freeze: {}", payload.dumps_default(true));
                0
            }
            Err(error) => {
                eprintln!("{error}");
                1
            }
        }
    } else {
        match check_freeze(&path, root, None) {
            Ok(frozen) => {
                let id = frozen
                    .get("experiment_id")
                    .and_then(J::as_str)
                    .unwrap_or("");
                println!("freeze matches experiment_id={id}");
                0
            }
            Err(error) => {
                eprintln!("freeze check FAILED: {error}");
                1
            }
        }
    }
}

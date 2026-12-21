//! Shared helpers for the T11.131.7g native experiment batch-2 tests.
#![allow(dead_code)]

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::atomic::{AtomicU64, Ordering};

static COUNTER: AtomicU64 = AtomicU64::new(0);

pub fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

pub fn fixtures() -> PathBuf {
    repo_root().join("tests/fixtures/t11_131_7g")
}

pub fn fixture_text(rel: &str) -> String {
    fs::read_to_string(fixtures().join(rel))
        .unwrap_or_else(|error| panic!("fixture {rel}: {error}"))
}

pub fn fixture_bytes(rel: &str) -> Vec<u8> {
    fs::read(fixtures().join(rel)).unwrap_or_else(|error| panic!("fixture {rel}: {error}"))
}

pub fn temp_dir(tag: &str) -> PathBuf {
    let path = std::env::temp_dir().join(format!(
        "tekmerion-t11-131-7g-{tag}-{}-{}",
        std::process::id(),
        COUNTER.fetch_add(1, Ordering::SeqCst)
    ));
    let _ = fs::remove_dir_all(&path);
    fs::create_dir_all(&path).unwrap();
    path
}

pub fn bin(name: &str) -> &'static str {
    match name {
        "experiment_xcii655_generate_cmadd_variants" => {
            env!("CARGO_BIN_EXE_experiment_xcii655_generate_cmadd_variants")
        }
        "experiment_xcii664_generate_cmadd_variants" => {
            env!("CARGO_BIN_EXE_experiment_xcii664_generate_cmadd_variants")
        }
        "experiment_xcii666_generate_cmadd_variants" => {
            env!("CARGO_BIN_EXE_experiment_xcii666_generate_cmadd_variants")
        }
        "experiment_xcii669_generate_madd_variants" => {
            env!("CARGO_BIN_EXE_experiment_xcii669_generate_madd_variants")
        }
        "experiment_xcii672_generate_madd_variants" => {
            env!("CARGO_BIN_EXE_experiment_xcii672_generate_madd_variants")
        }
        "experiment_xcii655_run_sweep" => env!("CARGO_BIN_EXE_experiment_xcii655_run_sweep"),
        "experiment_xcii664_run_sweep" => env!("CARGO_BIN_EXE_experiment_xcii664_run_sweep"),
        "experiment_xcii666_run_sweep" => env!("CARGO_BIN_EXE_experiment_xcii666_run_sweep"),
        "experiment_xcii669_run_sweep" => env!("CARGO_BIN_EXE_experiment_xcii669_run_sweep"),
        "experiment_xcii672_run_sweep" => env!("CARGO_BIN_EXE_experiment_xcii672_run_sweep"),
        "experiment_xcii672_run_part_b" => env!("CARGO_BIN_EXE_experiment_xcii672_run_part_b"),
        "experiment_xcii684_recheck_reserve_scope" => {
            env!("CARGO_BIN_EXE_experiment_xcii684_recheck_reserve_scope")
        }
        other => panic!("unknown binary {other}"),
    }
}

pub fn run_bin(name: &str, args: &[&str], cwd: &Path, envs: &[(&str, &str)]) -> Output {
    let mut command = Command::new(bin(name));
    command.args(args).current_dir(cwd);
    for key in [
        "TEKMERION_REPO_ROOT",
        "TEKMERION_SEED_REGISTER",
        "TEKMERION_SEED_REORDER",
        "TEKMERION_SEED_SUBSTITUTION",
        "TEKMERION_OUT_ROOT",
        "TEKMERION_MANIFEST",
        "TEKMERION_CAP_LEDGER",
    ] {
        command.env_remove(key);
    }
    for (key, value) in envs {
        command.env(key, value);
    }
    command
        .output()
        .unwrap_or_else(|error| panic!("running {name}: {error}"))
}

pub fn stdout(output: &Output) -> String {
    String::from_utf8_lossy(&output.stdout).into_owned()
}

pub fn stderr(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

pub fn rc(output: &Output) -> i32 {
    output.status.code().unwrap_or(-1)
}

pub fn normalize_root(text: &str, root: &Path) -> String {
    text.replace(&root.to_string_lossy() as &str, "<ROOT>")
}

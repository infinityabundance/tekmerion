//! Shared helpers for the T11.131.7h native experiment batch-3 tests.
#![allow(dead_code)]

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::atomic::{AtomicU64, Ordering};

use tekmerion::tools::py_json::J;

static COUNTER: AtomicU64 = AtomicU64::new(0);

pub fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

pub fn fixtures() -> PathBuf {
    repo_root().join("tests/fixtures/t11_131_7h")
}

pub fn fixture_text(rel: &str) -> String {
    fs::read_to_string(fixtures().join(rel))
        .unwrap_or_else(|error| panic!("fixture {rel}: {error}"))
}

pub fn fixture_json(rel: &str) -> J {
    tekmerion::tools::py_json::parse(
        &fixture_text(rel),
        tekmerion::tools::py_json::ParseOptions::relaxed(),
    )
    .unwrap_or_else(|error| panic!("fixture json {rel}: {error:?}"))
}

pub fn temp_dir(tag: &str) -> PathBuf {
    let path = std::env::temp_dir().join(format!(
        "tekmerion-t11-131-7h-{tag}-{}-{}",
        std::process::id(),
        COUNTER.fetch_add(1, Ordering::SeqCst)
    ));
    let _ = fs::remove_dir_all(&path);
    fs::create_dir_all(&path).unwrap();
    path
}

pub fn bin(name: &str) -> &'static str {
    match name {
        "experiment_xcii691_generate_cmadd_variants" => {
            env!("CARGO_BIN_EXE_experiment_xcii691_generate_cmadd_variants")
        }
        "experiment_xcii692_generate_cmadd_variants" => {
            env!("CARGO_BIN_EXE_experiment_xcii692_generate_cmadd_variants")
        }
        "experiment_xcii704_generate_cmadd_variants" => {
            env!("CARGO_BIN_EXE_experiment_xcii704_generate_cmadd_variants")
        }
        "experiment_xcii691_run_sweep" => env!("CARGO_BIN_EXE_experiment_xcii691_run_sweep"),
        "experiment_xcii692_run_sweep" => env!("CARGO_BIN_EXE_experiment_xcii692_run_sweep"),
        "experiment_xcii704_run_sweep" => env!("CARGO_BIN_EXE_experiment_xcii704_run_sweep"),
        "experiment_xcii694_classify_montmul_rows" => {
            env!("CARGO_BIN_EXE_experiment_xcii694_classify_montmul_rows")
        }
        "experiment_xcii712_classify_montmul_rows" => {
            env!("CARGO_BIN_EXE_experiment_xcii712_classify_montmul_rows")
        }
        "experiment_xcii695_optimisation" => env!("CARGO_BIN_EXE_experiment_xcii695_optimisation"),
        "experiment_xcii695_scaling" => env!("CARGO_BIN_EXE_experiment_xcii695_scaling"),
        "experiment_xcii708_report" => env!("CARGO_BIN_EXE_experiment_xcii708_report"),
        "experiment_xcii710_gen_event_trace" => {
            env!("CARGO_BIN_EXE_experiment_xcii710_gen_event_trace")
        }
        "experiment_xcii710_upstream_baseline" => {
            env!("CARGO_BIN_EXE_experiment_xcii710_upstream_baseline")
        }
        "experiment_xcii713_report" => env!("CARGO_BIN_EXE_experiment_xcii713_report"),
        "experiment_xcii703_reemit_variants" => {
            env!("CARGO_BIN_EXE_experiment_xcii703_reemit_variants")
        }
        "experiment_xcii703_run_sweep" => env!("CARGO_BIN_EXE_experiment_xcii703_run_sweep"),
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

/// Recursively sort JSON object members so semantic parity ignores insertion
/// order while preserving array order.
pub fn canonical(value: &J) -> J {
    match value {
        J::Obj(members) => {
            let mut out: Vec<(String, J)> = members
                .iter()
                .map(|(k, v)| (k.clone(), canonical(v)))
                .collect();
            out.sort_by(|a, b| a.0.cmp(&b.0));
            J::Obj(out)
        }
        J::Arr(items) => J::Arr(items.iter().map(canonical).collect()),
        other => other.clone(),
    }
}

pub fn assert_json_eq(actual: &J, expected: &J, label: &str) {
    let a = canonical(actual);
    let b = canonical(expected);
    if a != b {
        let a_text = a.dumps_pretty(2, true, true);
        let b_text = b.dumps_pretty(2, true, true);
        panic!("{label} mismatch\nactual:\n{a_text}\nexpected:\n{b_text}");
    }
}

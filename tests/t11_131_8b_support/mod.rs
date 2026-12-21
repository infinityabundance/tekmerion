//! Shared helpers for the T11.131.8b native Rust test-batch ports.
//! No test in this batch invokes a Python interpreter.

#![allow(dead_code)]

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::atomic::{AtomicU64, Ordering};

use tekmerion::tools::json::{self, Json};
use tekmerion::tools::py_json::{self, ParseOptions, J};
use tekmerion::tools::sha256;

static COUNTER: AtomicU64 = AtomicU64::new(0);

pub fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

pub fn bin_path(name: &str) -> PathBuf {
    PathBuf::from(match name {
        "arith_boundary" => env!("CARGO_BIN_EXE_arith_boundary"),
        "rate_confidence_report" => env!("CARGO_BIN_EXE_rate_confidence_report"),
        "emission_census" => env!("CARGO_BIN_EXE_emission_census"),
        "evidence_dimensions" => env!("CARGO_BIN_EXE_evidence_dimensions"),
        "current_evidence" => env!("CARGO_BIN_EXE_current_evidence"),
        "reserve_populations" => env!("CARGO_BIN_EXE_reserve_populations"),
        "select_sealed_targets" => env!("CARGO_BIN_EXE_select_sealed_targets"),
        "proof_access" => env!("CARGO_BIN_EXE_proof_access"),
        "concrete_counterexample" => env!("CARGO_BIN_EXE_concrete_counterexample"),
        "sealed_clean_batch" => env!("CARGO_BIN_EXE_sealed_clean_batch"),
        "sealed_clean_capture" => env!("CARGO_BIN_EXE_sealed_clean_capture"),
        "attempt_budget" => env!("CARGO_BIN_EXE_attempt_budget"),
        "attempt_ledger" => env!("CARGO_BIN_EXE_attempt_ledger"),
        "experiment_xcii710_gen_event_trace" => {
            env!("CARGO_BIN_EXE_experiment_xcii710_gen_event_trace")
        }
        "experiment_xcii710_upstream_baseline" => {
            env!("CARGO_BIN_EXE_experiment_xcii710_upstream_baseline")
        }
        "dev_corpus_ct_loop_gen_loop_select" => {
            env!("CARGO_BIN_EXE_dev_corpus_ct_loop_gen_loop_select")
        }
        "dev_corpus_mont_gen_mont_help_widths" => {
            env!("CARGO_BIN_EXE_dev_corpus_mont_gen_mont_help_widths")
        }
        "port_inventory" => env!("CARGO_BIN_EXE_port_inventory"),
        "python_runtime_gate" => env!("CARGO_BIN_EXE_python_runtime_gate"),
        "receipt_lint" => env!("CARGO_BIN_EXE_receipt_lint"),
        other => panic!("unknown test binary {other}"),
    })
}

pub struct TempDir {
    path: PathBuf,
}

impl TempDir {
    pub fn new(tag: &str) -> TempDir {
        let id = COUNTER.fetch_add(1, Ordering::SeqCst);
        let path = std::env::temp_dir().join(format!(
            "tekmerion-t11-131-8b-{tag}-{}-{id}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).unwrap_or_else(|e| panic!("create {}: {e}", path.display()));
        TempDir { path }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.path);
    }
}

pub struct Run {
    pub code: i32,
    pub stdout: String,
    pub stderr: String,
}

impl Run {
    pub fn combined(&self) -> String {
        format!("{}{}", self.stdout, self.stderr)
    }
}

pub fn output_to_run(output: Output) -> Run {
    Run {
        code: output.status.code().unwrap_or(-1),
        stdout: String::from_utf8_lossy(&output.stdout).into_owned(),
        stderr: String::from_utf8_lossy(&output.stderr).into_owned(),
    }
}

pub fn run_bin(name: &str, args: &[String]) -> Run {
    run_bin_in(name, args, &repo_root(), &[])
}

pub fn run_bin_in(name: &str, args: &[String], cwd: &Path, envs: &[(&str, &str)]) -> Run {
    let mut command = Command::new(bin_path(name));
    command.args(args).current_dir(cwd);
    for (key, value) in envs {
        command.env(key, value);
    }
    output_to_run(
        command
            .output()
            .unwrap_or_else(|error| panic!("running {name}: {error}")),
    )
}

pub fn run_args(args: &[String], cwd: &Path, envs: &[(&str, &str)]) -> Run {
    let mut command = Command::new(&args[0]);
    command.args(&args[1..]).current_dir(cwd);
    for (key, value) in envs {
        command.env(key, value);
    }
    output_to_run(
        command
            .output()
            .unwrap_or_else(|error| panic!("running {}: {error}", args[0])),
    )
}

pub fn run_os(args: &[&str], cwd: &Path, envs: &[(&str, &str)]) -> Run {
    let owned: Vec<String> = args.iter().map(|s| s.to_string()).collect();
    run_args(&owned, cwd, envs)
}

pub fn write_file(root: &Path, rel: &str, content: impl AsRef<[u8]>) -> PathBuf {
    let path = root.join(rel);
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).unwrap();
    }
    fs::write(&path, content).unwrap_or_else(|e| panic!("write {}: {e}", path.display()));
    path
}

pub fn write_text(root: &Path, rel: &str, content: &str) -> PathBuf {
    write_file(root, rel, content.as_bytes())
}

pub fn sha256_file(path: &Path) -> String {
    sha256::hex(&fs::read(path).unwrap_or_else(|e| panic!("read {}: {e}", path.display())))
}

pub fn copy_file(source: &Path, destination: &Path) {
    if let Some(parent) = destination.parent() {
        fs::create_dir_all(parent).unwrap();
    }
    fs::copy(source, destination).unwrap_or_else(|e| {
        panic!(
            "copy {} -> {}: {e}",
            source.display(),
            destination.display()
        )
    });
}

pub fn parse_json_text(text: &str) -> Json {
    json::parse_exact(text.as_bytes()).unwrap_or_else(|e| panic!("parse json: {e}"))
}

pub fn parse_j(text: &str) -> J {
    py_json::parse(text, ParseOptions::relaxed()).unwrap_or_else(|e| panic!("parse py_json: {e:?}"))
}

pub fn parse_j_file(path: &Path) -> J {
    parse_j(&fs::read_to_string(path).unwrap_or_else(|e| panic!("read {}: {e}", path.display())))
}

pub fn parse_json_file(path: &Path) -> Json {
    parse_json_text(
        &fs::read_to_string(path).unwrap_or_else(|e| panic!("read {}: {e}", path.display())),
    )
}

/// Follow a chain of object keys, panicking with the full path on absence.
pub fn j_path<'a>(value: &'a J, path: &[&str]) -> &'a J {
    let mut current = value;
    for key in path {
        current = current
            .get(key)
            .unwrap_or_else(|| panic!("missing json path {}", path.join(".")));
    }
    current
}

pub fn j_str<'a>(value: &'a J, path: &[&str]) -> &'a str {
    j_path(value, path)
        .as_str()
        .unwrap_or_else(|| panic!("json path {} is not a string", path.join(".")))
}

pub fn j_i64(value: &J, path: &[&str]) -> i64 {
    j_path(value, path)
        .as_i64()
        .unwrap_or_else(|| panic!("json path {} is not an integer", path.join(".")))
}

pub fn j_f64(value: &J, path: &[&str]) -> f64 {
    j_path(value, path)
        .as_f64()
        .unwrap_or_else(|| panic!("json path {} is not a number", path.join(".")))
}

pub fn j_bool(value: &J, path: &[&str]) -> bool {
    j_path(value, path)
        .as_bool()
        .unwrap_or_else(|| panic!("json path {} is not a boolean", path.join(".")))
}

pub fn j_str_array(value: &J, path: &[&str]) -> Vec<String> {
    j_path(value, path)
        .as_arr()
        .unwrap_or_else(|| panic!("json path {} is not an array", path.join(".")))
        .iter()
        .map(|item| item.as_str().unwrap_or("").to_string())
        .collect()
}

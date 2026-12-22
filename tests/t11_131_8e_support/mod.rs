//! Shared helpers for the T11.131.8e native Rust test-batch ports.
//! No test in this batch invokes a Python interpreter.

#![allow(dead_code)]

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::atomic::{AtomicU64, Ordering};

use tekmerion::tools::json::{self, Json};
use tekmerion::tools::measurement_util::PValue;
use tekmerion::tools::py_json::{self, ParseOptions, J};
use tekmerion::tools::sha256;

static COUNTER: AtomicU64 = AtomicU64::new(0);

pub fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

pub fn bin_path(name: &str) -> PathBuf {
    PathBuf::from(match name {
        "dev_dsfb_discovery_demo" => env!("CARGO_BIN_EXE_dev_dsfb_discovery_demo"),
        "failure_store" => env!("CARGO_BIN_EXE_failure_store"),
        "incremental_dsfb_bench" => env!("CARGO_BIN_EXE_incremental_dsfb_bench"),
        "instruction_sim_cache" => env!("CARGO_BIN_EXE_instruction_sim_cache"),
        "lemma_cache" => env!("CARGO_BIN_EXE_lemma_cache"),
        "lifecycle_perf_receipt" => env!("CARGO_BIN_EXE_lifecycle_perf_receipt"),
        "linear_bound_cert" => env!("CARGO_BIN_EXE_linear_bound_cert"),
        "marginal_cost" => env!("CARGO_BIN_EXE_marginal_cost"),
        "mathematical_transaction" => env!("CARGO_BIN_EXE_mathematical_transaction"),
        "math_state_snapshot" => env!("CARGO_BIN_EXE_math_state_snapshot"),
        "research_scheduler" => env!("CARGO_BIN_EXE_research_scheduler"),
        "tekmerion_api" => env!("CARGO_BIN_EXE_tekmerion_api"),
        "todo_tracker" => env!("CARGO_BIN_EXE_todo_tracker"),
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
            "tekmerion-t11-131-8e-{tag}-{}-{id}",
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

pub fn rustc_executable() -> String {
    if Command::new("rustc")
        .arg("--version")
        .output()
        .map(|output| output.status.success())
        .unwrap_or(false)
    {
        return "rustc".to_string();
    }
    let fallback =
        PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".cargo/bin/rustc");
    fallback.to_string_lossy().into_owned()
}

pub fn compile_rust(source: &Path, output: &Path, test_mode: bool) -> Run {
    let rustc = rustc_executable();
    let mut command = Command::new(rustc);
    command.arg("--edition=2021").current_dir(repo_root());
    if test_mode {
        command.arg("--test");
    }
    command.arg("-O").arg(source).arg("-o").arg(output);
    let result = command
        .output()
        .unwrap_or_else(|error| panic!("spawning rustc: {error}"));
    output_to_run(result)
}

pub fn assert_rustc_ok(result: &Run, label: &str) {
    assert!(
        result.code == 0,
        "rustc {label} failed\nstdout:\n{}\nstderr:\n{}",
        result.stdout,
        result.stderr
    );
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

pub fn copy_dir(source: &Path, destination: &Path) {
    fs::create_dir_all(destination).unwrap();
    for entry in fs::read_dir(source).unwrap_or_else(|e| panic!("read {}: {e}", source.display())) {
        let entry = entry.unwrap();
        let target = destination.join(entry.file_name());
        if entry.path().is_dir() {
            copy_dir(&entry.path(), &target);
        } else {
            fs::copy(entry.path(), &target).unwrap();
        }
    }
}

pub fn parse_json_text(text: &str) -> Json {
    json::parse_exact(text.as_bytes()).unwrap_or_else(|e| panic!("parse json: {e}"))
}

pub fn parse_json_file(path: &Path) -> Json {
    parse_json_text(
        &fs::read_to_string(path).unwrap_or_else(|e| panic!("read {}: {e}", path.display())),
    )
}

pub fn parse_j(text: &str) -> J {
    py_json::parse(text, ParseOptions::relaxed()).unwrap_or_else(|e| panic!("parse py_json: {e:?}"))
}

pub trait JExt {
    fn get_str(&self, key: &str) -> Option<&str>;
}

impl JExt for J {
    fn get_str(&self, key: &str) -> Option<&str> {
        self.get(key).and_then(J::as_str)
    }
}

pub fn parse_j_file(path: &Path) -> J {
    parse_j(&fs::read_to_string(path).unwrap_or_else(|e| panic!("read {}: {e}", path.display())))
}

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

pub fn j_arr<'a>(value: &'a J, path: &[&str]) -> &'a [J] {
    j_path(value, path)
        .as_arr()
        .unwrap_or_else(|| panic!("json path {} is not an array", path.join(".")))
}

pub fn j_str_array(value: &J, path: &[&str]) -> Vec<String> {
    j_arr(value, path)
        .iter()
        .map(|item| item.as_str().unwrap_or("").to_string())
        .collect()
}

pub fn pv_path<'a>(value: &'a PValue, path: &[&str]) -> &'a PValue {
    let mut current = value;
    for key in path {
        current = current
            .get(key)
            .unwrap_or_else(|| panic!("missing PValue path {}", path.join(".")));
    }
    current
}

pub fn pv_str<'a>(value: &'a PValue, path: &[&str]) -> &'a str {
    pv_path(value, path)
        .as_str()
        .unwrap_or_else(|| panic!("PValue path {} is not a string", path.join(".")))
}

pub fn pv_i64(value: &PValue, path: &[&str]) -> i64 {
    pv_path(value, path)
        .as_i64()
        .unwrap_or_else(|| panic!("PValue path {} is not an integer", path.join(".")))
}

pub fn pv_f64(value: &PValue, path: &[&str]) -> f64 {
    pv_path(value, path)
        .as_f64()
        .unwrap_or_else(|| panic!("PValue path {} is not a number", path.join(".")))
}

pub fn pv_bool(value: &PValue, path: &[&str]) -> bool {
    pv_path(value, path)
        .as_bool()
        .unwrap_or_else(|| panic!("PValue path {} is not a boolean", path.join(".")))
}

pub fn pv_arr<'a>(value: &'a PValue, path: &[&str]) -> &'a [PValue] {
    pv_path(value, path)
        .as_arr()
        .unwrap_or_else(|| panic!("PValue path {} is not an array", path.join(".")))
}

pub fn git(cwd: &Path, args: &[&str], envs: &[(&str, &str)]) -> String {
    let run = run_os(
        &std::iter::once("git")
            .chain(args.iter().copied())
            .collect::<Vec<_>>(),
        cwd,
        envs,
    );
    assert!(
        run.code == 0,
        "git {args:?} failed rc={}\nstdout:\n{}\nstderr:\n{}",
        run.code,
        run.stdout,
        run.stderr
    );
    run.stdout.trim().to_string()
}

pub fn fixed_git_env<'a>(name: &'a str, email: &'a str) -> Vec<(&'a str, &'a str)> {
    vec![
        ("GIT_AUTHOR_NAME", name),
        ("GIT_AUTHOR_EMAIL", email),
        ("GIT_AUTHOR_DATE", "1700000000 +0000"),
        ("GIT_COMMITTER_NAME", name),
        ("GIT_COMMITTER_EMAIL", email),
        ("GIT_COMMITTER_DATE", "1700000000 +0000"),
    ]
}

pub fn init_git_repo(path: &Path) {
    fs::create_dir_all(path).unwrap();
    let env = fixed_git_env("Test Author", "test@example.invalid");
    git(path, &["init", "-q", "-b", "main"], &env);
    git(path, &["config", "core.autocrlf", "false"], &env);
    git(path, &["config", "user.name", "Test Author"], &env);
    git(path, &["config", "user.email", "test@example.invalid"], &env);
    git(path, &["config", "commit.gpgsign", "false"], &env);
    let hooks = path.join(".git/no-hooks");
    fs::create_dir_all(&hooks).unwrap();
    git(
        path,
        &["config", "core.hooksPath", hooks.to_str().unwrap()],
        &env,
    );
}

pub fn commit_all(path: &Path, message: &str) -> String {
    let env = fixed_git_env("Test Author", "test@example.invalid");
    git(path, &["add", "-A"], &env);
    let _ = run_os(&["git", "commit", "-q", "-m", message], path, &env);
    git(path, &["rev-parse", "HEAD"], &env)
}

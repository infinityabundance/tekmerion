//! Shared helpers for the T11.131.8a native Rust test-batch ports.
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
        "todo_index" => env!("CARGO_BIN_EXE_todo_index"),
        "todo_lint" => env!("CARGO_BIN_EXE_todo_lint"),
        "port_inventory" => env!("CARGO_BIN_EXE_port_inventory"),
        "python_runtime_gate" => env!("CARGO_BIN_EXE_python_runtime_gate"),
        "script_support" => env!("CARGO_BIN_EXE_script_support"),
        "commit_attribution" => env!("CARGO_BIN_EXE_commit_attribution"),
        "commit_subject_check" => env!("CARGO_BIN_EXE_commit_subject_check"),
        "claim_range_check" => env!("CARGO_BIN_EXE_claim_range_check"),
        "supersession" => env!("CARGO_BIN_EXE_supersession"),
        "claim_assessment" => env!("CARGO_BIN_EXE_claim_assessment"),
        "tekmerion_api" => env!("CARGO_BIN_EXE_tekmerion_api"),
        "evidence_dimensions" => env!("CARGO_BIN_EXE_evidence_dimensions"),
        "extract_sealed_queries" => env!("CARGO_BIN_EXE_extract_sealed_queries"),
        "sealed_bench" => env!("CARGO_BIN_EXE_sealed_bench"),
        "session_budget" => env!("CARGO_BIN_EXE_session_budget"),
        "experiment_xcii708_report" => env!("CARGO_BIN_EXE_experiment_xcii708_report"),
        "experiment_xcii713_report" => env!("CARGO_BIN_EXE_experiment_xcii713_report"),
        "clean_provenance_status" => env!("CARGO_BIN_EXE_clean_provenance_status"),
        "answer_self_containment" => env!("CARGO_BIN_EXE_answer_self_containment"),
        "ots_status" => env!("CARGO_BIN_EXE_ots_status"),
        "doctrine_progress" => env!("CARGO_BIN_EXE_doctrine_progress"),
        "research_dashboard" => env!("CARGO_BIN_EXE_research_dashboard"),
        "rate_confidence_report" => env!("CARGO_BIN_EXE_rate_confidence_report"),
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
            "tekmerion-t11-131-8a-{tag}-{}-{id}",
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

pub fn run_os(args: &[&str], cwd: &Path, envs: &[(&str, &str)]) -> Run {
    let mut command = Command::new(args[0]);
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
    json::parse(text.as_bytes()).unwrap_or_else(|e| panic!("parse json: {e}"))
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
    git(path, &["config", "user.name", "Test Author"], &env);
    git(
        path,
        &["config", "user.email", "test@example.invalid"],
        &env,
    );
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

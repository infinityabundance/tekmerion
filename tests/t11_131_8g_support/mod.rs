//! Shared helpers for the T11.131.8g native Rust test-batch ports.
//! No test in this batch invokes a Python interpreter.

#![allow(dead_code)]

use std::collections::HashMap;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;

use tekmerion::tools::json::{self, Json};
use tekmerion::tools::measurement_util::PValue;
use tekmerion::tools::py_json::{self, ParseOptions, J};
use tekmerion::tools::sha256;

static COUNTER: AtomicU64 = AtomicU64::new(0);

/// Serializes tests that spawn `tools/cap.sh` (or tools it wraps). The
/// tool's single heavy-session lock is repository-wide; when the test suite is
/// itself run under `tools/cap.sh` nested invocations reuse the outer lock,
/// but direct `cargo test` runs need the tests to queue.
pub static HEAVY_SESSION_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

pub fn acquire_heavy_session() -> std::sync::MutexGuard<'static, ()> {
    HEAVY_SESSION_LOCK
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

pub fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

pub fn bin_path(name: &str) -> PathBuf {
    PathBuf::from(match name {
        "adjudicate" => env!("CARGO_BIN_EXE_adjudicate"),
        "attempt_budget" => env!("CARGO_BIN_EXE_attempt_budget"),
        "attempt_ledger" => env!("CARGO_BIN_EXE_attempt_ledger"),
        "cegis" => env!("CARGO_BIN_EXE_cegis"),
        "dev_corpus_mont_gen_mont_help_image" => {
            env!("CARGO_BIN_EXE_dev_corpus_mont_gen_mont_help_image")
        }
        "library_trust_guard" => env!("CARGO_BIN_EXE_library_trust_guard"),
        "mem_policy" => env!("CARGO_BIN_EXE_mem_policy"),
        "memory_ledger" => env!("CARGO_BIN_EXE_memory_ledger"),
        "modular_arith" => env!("CARGO_BIN_EXE_modular_arith"),
        "mutation_harness" => env!("CARGO_BIN_EXE_mutation_harness"),
        "obligations" => env!("CARGO_BIN_EXE_obligations"),
        "pending_repair_ledger" => env!("CARGO_BIN_EXE_pending_repair_ledger"),
        "product_lattice" => env!("CARGO_BIN_EXE_product_lattice"),
        "product_lattice_fixtures" => env!("CARGO_BIN_EXE_product_lattice_fixtures"),
        "rate_stats" => env!("CARGO_BIN_EXE_rate_stats"),
        "refcheck" => env!("CARGO_BIN_EXE_refcheck"),
        "research_dashboard" => env!("CARGO_BIN_EXE_research_dashboard"),
        "reserve_populations" => env!("CARGO_BIN_EXE_reserve_populations"),
        "reserve_scope" => env!("CARGO_BIN_EXE_reserve_scope"),
        "rss_sampler" => env!("CARGO_BIN_EXE_rss_sampler"),
        "sampled_mutation" => env!("CARGO_BIN_EXE_sampled_mutation"),
        "script_support" => env!("CARGO_BIN_EXE_script_support"),
        "sealed_bench" => env!("CARGO_BIN_EXE_sealed_bench"),
        "sealed_clean_capture" => env!("CARGO_BIN_EXE_sealed_clean_capture"),
        "sealed_clean_image" => env!("CARGO_BIN_EXE_sealed_clean_image"),
        "sealed_capture_binding" => env!("CARGO_BIN_EXE_sealed_capture_binding"),
        "sealed_perf_gate" => env!("CARGO_BIN_EXE_sealed_perf_gate"),
        "sealed_preflight" => env!("CARGO_BIN_EXE_sealed_preflight"),
        "sealed_reserve3_apply_spend" => env!("CARGO_BIN_EXE_sealed_reserve3_apply_spend"),
        "sealed_reserve3_attempt2_apply_spend_attempt2" => {
            env!("CARGO_BIN_EXE_sealed_reserve3_attempt2_apply_spend_attempt2")
        }
        "sealed_reserve3_select_reserve3" => {
            env!("CARGO_BIN_EXE_sealed_reserve3_select_reserve3")
        }
        "sealed_spend_gate" => env!("CARGO_BIN_EXE_sealed_spend_gate"),
        "tekmerion_api" => env!("CARGO_BIN_EXE_tekmerion_api"),
        "template_provenance" => env!("CARGO_BIN_EXE_template_provenance"),
        "variant_target_manifest" => env!("CARGO_BIN_EXE_variant_target_manifest"),
        "xcii678_classify_reserve" => env!("CARGO_BIN_EXE_xcii678_classify_reserve"),
        other => panic!("unknown test binary {other}"),
    })
}

pub fn bin_dir() -> PathBuf {
    bin_path("sealed_capture_binding")
        .parent()
        .expect("binary directory")
        .to_path_buf()
}

pub struct TempDir {
    path: PathBuf,
}

impl TempDir {
    pub fn new(tag: &str) -> TempDir {
        let id = COUNTER.fetch_add(1, Ordering::SeqCst);
        let path = std::env::temp_dir().join(format!(
            "tekmerion-t11-131-8f-{tag}-{}-{id}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).unwrap_or_else(|e| panic!("create {}: {e}", path.display()));
        TempDir { path }
    }

    pub fn new_in_repo(tag: &str) -> TempDir {
        let id = COUNTER.fetch_add(1, Ordering::SeqCst);
        let path = repo_root()
            .join("target")
            .join(format!("t11-131-8f-{tag}-{}-{id}", std::process::id()));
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

pub fn run_bin_strings(name: &str, args: &[&str], cwd: &Path, envs: &[(&str, &str)]) -> Run {
    let owned: Vec<String> = args.iter().map(|s| (*s).to_string()).collect();
    run_bin_in(name, &owned, cwd, envs)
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

pub fn run_bin_env(name: &str, args: &[String], cwd: &Path, envs: &[(String, String)]) -> Run {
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

pub fn run_os_env(args: &[String], cwd: &Path, envs: &[(String, String)]) -> Run {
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

pub fn write_executable(path: &Path, content: &str) {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).unwrap();
    }
    fs::write(path, content).unwrap();
    fs::set_permissions(path, fs::Permissions::from_mode(0o755)).unwrap();
}

pub fn sha256_file(path: &Path) -> String {
    sha256::hex(&fs::read(path).unwrap_or_else(|e| panic!("read {}: {e}", path.display())))
}

pub fn sha256_text(text: &str) -> String {
    sha256::hex(text.as_bytes())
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
    fn get_bool(&self, key: &str) -> Option<bool>;
    fn get_obj(&self, key: &str) -> Option<&[(String, J)]>;
}

impl JExt for J {
    fn get_str(&self, key: &str) -> Option<&str> {
        self.get(key).and_then(J::as_str)
    }
    fn get_bool(&self, key: &str) -> Option<bool> {
        self.get(key).and_then(J::as_bool)
    }
    fn get_obj(&self, key: &str) -> Option<&[(String, J)]> {
        self.get(key).and_then(J::as_obj)
    }
}

pub fn parse_j_file(path: &Path) -> J {
    parse_j(&fs::read_to_string(path).unwrap_or_else(|e| panic!("read {}: {e}", path.display())))
}

pub fn parse_pv_text(text: &str) -> PValue {
    // Prefer the strict UTF-8-correct parser; fall back to the loose parser
    // only for Python non-standard numeric tokens (Infinity/NaN).
    match tekmerion::tools::measurement_util::read_json_str_py(text) {
        Ok(value) => value,
        Err(_) => tekmerion::tools::measurement_util::read_json_str_py_loose(text)
            .unwrap_or_else(|e| panic!("parse pvalue: {e}")),
    }
}

pub fn parse_pv_file(path: &Path) -> PValue {
    parse_pv_text(
        &fs::read_to_string(path).unwrap_or_else(|e| panic!("read {}: {e}", path.display())),
    )
}

pub fn pv_from_j(value: &J) -> PValue {
    PValue::from_json(
        &json::parse_exact(value.dumps_canonical(true).as_bytes()).expect("reparse json"),
    )
}

pub fn pv_remove_key(value: &mut PValue, key: &str) {
    if let PValue::Obj(members) = value {
        members.retain(|(name, _)| name != key);
    }
}

pub fn shell_quote(text: &str) -> String {
    format!("'{}'", text.replace('\'', "'\\''"))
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

pub fn pv_exists(value: &PValue, path: &[&str]) -> bool {
    let mut current = value;
    for key in path {
        match current.get(key) {
            Some(next) => current = next,
            None => return false,
        }
    }
    true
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

pub fn which(name: &str) -> Option<PathBuf> {
    let path = std::env::var_os("PATH")?;
    for dir in std::env::split_paths(&path) {
        let candidate = dir.join(name);
        if candidate.is_file() {
            return Some(candidate);
        }
    }
    None
}

struct BuildState {
    dir: PathBuf,
    active: usize,
    compiled: HashMap<String, PathBuf>,
}

static BUILD_STATE: Mutex<Option<BuildState>> = Mutex::new(None);

pub struct SharedBuildGuard {
    _private: (),
}

impl Drop for SharedBuildGuard {
    fn drop(&mut self) {
        let mut slot = BUILD_STATE
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        if let Some(state) = slot.as_mut() {
            state.active = state.active.saturating_sub(1);
            if state.active == 0 {
                let dir = state.dir.clone();
                *slot = None;
                let _ = fs::remove_dir_all(dir);
            }
        }
    }
}

/// Compile one standalone Rust tool source once per active test group into a
/// shared temporary directory; the directory is removed when the last guard
/// drops. No Python interpreter is involved.
pub fn shared_rustc_binary(
    key: &str,
    source_rel: &str,
    test_mode: bool,
) -> (SharedBuildGuard, PathBuf) {
    let mut slot = BUILD_STATE
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    if slot.is_none() {
        let id = COUNTER.fetch_add(1, Ordering::SeqCst);
        let dir = std::env::temp_dir().join(format!(
            "tekmerion-t11-131-8g-build-{}-{id}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        *slot = Some(BuildState {
            dir,
            active: 0,
            compiled: HashMap::new(),
        });
    }
    let state = slot.as_mut().unwrap();
    state.active += 1;
    if let Some(path) = state.compiled.get(key) {
        return (SharedBuildGuard { _private: () }, path.clone());
    }
    let dir = state.dir.clone();
    let output = dir.join(key);
    let source = repo_root().join(source_rel);
    let result = compile_rust(&source, &output, test_mode);
    assert_rustc_ok(&result, key);
    state.compiled.insert(key.to_string(), output.clone());
    (SharedBuildGuard { _private: () }, output)
}

pub fn strings(items: &[&str]) -> Vec<String> {
    items.iter().map(|s| (*s).to_string()).collect()
}

pub fn pv_strings(value: &PValue, path: &[&str]) -> Vec<String> {
    pv_arr(value, path)
        .iter()
        .map(|v| v.as_str().unwrap_or("").to_string())
        .collect()
}

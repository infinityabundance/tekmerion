//! Shared helpers for the T11.131.8d native Rust test-batch ports.
//! No test in this batch invokes a Python interpreter.

#![allow(dead_code)]

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::atomic::{AtomicU64, Ordering};

use tekmerion::tools::current_evidence;
use tekmerion::tools::evidence_adjudication as adj;
use tekmerion::tools::evidence_bound as bound;
use tekmerion::tools::evidence_keys;
use tekmerion::tools::evidence_util as eu;
use tekmerion::tools::gov_util;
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
        "acceleration_policy" => env!("CARGO_BIN_EXE_acceleration_policy"),
        "answer_version" => env!("CARGO_BIN_EXE_answer_version"),
        "attempt_budget" => env!("CARGO_BIN_EXE_attempt_budget"),
        "attempt_ledger" => env!("CARGO_BIN_EXE_attempt_ledger"),
        "bound_observation" => env!("CARGO_BIN_EXE_bound_observation"),
        "coverage_frontier" => env!("CARGO_BIN_EXE_coverage_frontier"),
        "coverage_frontier_metamorphic" => env!("CARGO_BIN_EXE_coverage_frontier_metamorphic"),
        "dependency_closure" => env!("CARGO_BIN_EXE_dependency_closure"),
        "dev_dsfb_discovery_demo" => env!("CARGO_BIN_EXE_dev_dsfb_discovery_demo"),
        "engine_prediction" => env!("CARGO_BIN_EXE_engine_prediction"),
        "evidence_store" => env!("CARGO_BIN_EXE_evidence_store"),
        "experiment_xcii548_validate_manifest" => {
            env!("CARGO_BIN_EXE_experiment_xcii548_validate_manifest")
        }
        "failed_construction_benchmark" => {
            env!("CARGO_BIN_EXE_failed_construction_benchmark")
        }
        "hf_direct_sync" => env!("CARGO_BIN_EXE_hf_direct_sync"),
        "library_trust_guard" => env!("CARGO_BIN_EXE_library_trust_guard"),
        "proof_access" => env!("CARGO_BIN_EXE_proof_access"),
        "sealed_bench" => env!("CARGO_BIN_EXE_sealed_bench"),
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
            "tekmerion-t11-131-8d-{tag}-{}-{id}",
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

/// Run a command while removing selected inherited environment variables.
pub fn run_os_clean(args: &[&str], cwd: &Path, envs: &[(&str, &str)], remove_envs: &[&str]) -> Run {
    let mut command = Command::new(args[0]);
    command.args(&args[1..]).current_dir(cwd);
    for key in remove_envs {
        command.env_remove(key);
    }
    for (key, value) in envs {
        command.env(key, value);
    }
    output_to_run(
        command
            .output()
            .unwrap_or_else(|error| panic!("running {}: {error}", args[0])),
    )
}

pub fn write_executable(path: &Path, content: impl AsRef<[u8]>) -> PathBuf {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).unwrap();
    }
    fs::write(path, content.as_ref()).unwrap_or_else(|e| panic!("write {}: {e}", path.display()));
    fs::set_permissions(path, fs::Permissions::from_mode(0o755)).unwrap();
    path.to_path_buf()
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

pub fn compile_rust(source: &Path, output: &Path, test_mode: bool) {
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
    assert!(
        result.status.success(),
        "rustc {:?} failed\nstdout:\n{}\nstderr:\n{}",
        source,
        String::from_utf8_lossy(&result.stdout),
        String::from_utf8_lossy(&result.stderr)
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

/// Convenience accessor matching the `PValue`/`Json` helpers for `py_json::J`.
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

// ---------------------------------------------------------------------------
// Bounded native bound-observation fixture (T11.118.2 / T11.131.8c)
// ---------------------------------------------------------------------------

pub struct BoundFixture {
    pub root: PathBuf,
    pub record: Json,
    pub record_path: PathBuf,
    pub artifact_path: PathBuf,
}

fn json_int_mask() -> Json {
    Json::array(vec![Json::Int(1), Json::Int(2), Json::Int(3)])
}

fn fixture_file(root: &Path, rel: &str, data: &[u8]) -> (PathBuf, String, i64) {
    let path = root.join(rel);
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).unwrap();
    }
    fs::write(&path, data).unwrap_or_else(|e| panic!("write {}: {e}", path.display()));
    (path, sha256::hex(data), data.len() as i64)
}

fn entry_json(path: &Path, bytes: i64, sha: &str) -> Json {
    Json::object([
        ("path", Json::Str(path.to_string_lossy().into_owned())),
        ("bytes", Json::Int(bytes)),
        ("sha256", Json::Str(sha.to_string())),
        ("present", Json::Bool(true)),
    ])
}

/// Build a complete, self-contained `bound-observation/v1` record in a bounded
/// temporary directory using only native Rust library functions.
///
/// `repo_root` supplies the committed expected-statements table and target
/// manifest metadata. `artifact_bytes` overrides the synthetic artifact body
/// (used by the e2e demo port so the bundle object bytes match the record).
pub fn build_bound_fixture(
    repo_root: &Path,
    root: &Path,
    task: &str,
    artifact_bytes: Option<&[u8]>,
    observations_root: Option<&Path>,
) -> BoundFixture {
    fs::create_dir_all(root).unwrap();
    let arch = task.split('.').next().unwrap_or("").to_string();
    let theorem = task.rsplit('.').next().unwrap_or("").to_string();
    assert!(arch == "arm" || arch == "x86", "unsupported arch in {task}");

    let expected_map = eu::load_csv_map(
        &repo_root.join("research/axis-a/expected-statements.csv"),
        "task",
    );
    let statement_term = expected_map
        .get(task)
        .and_then(|row| row.get("expected_statement_sha256"))
        .map(|value| value.trim().to_ascii_lowercase())
        .unwrap_or_else(|| panic!("fixture: no expected statement digest for {task}"));
    assert_eq!(statement_term.len(), 64, "expected statement digest length");

    let (sem_path, sem_sha, sem_bytes) = fixture_file(
        root,
        &format!("{arch}/proofs/base.ml"),
        b"semantics-fixture",
    );
    let (obj_path, obj_sha, obj_bytes) = fixture_file(
        root,
        "object.o",
        artifact_bytes.unwrap_or(b"compiled-object-fixture"),
    );
    let answer_bytes = b"(fun g -> g)\n";
    let query_bytes = b"`!x. x = x`\n";
    let (stmt_path, stmt_file_sha, stmt_bytes) = fixture_file(root, "statement.txt", query_bytes);
    let (cert_path, cert_sha, cert_bytes) = fixture_file(root, "answer.fed", answer_bytes);
    let (emit_path, emit_sha, emit_bytes) = fixture_file(root, "emitted.answer", answer_bytes);
    let (adj_path, adj_sha, adj_bytes) = fixture_file(root, "adjudicate", b"adjudicator-fixture");
    let (runner_path, runner_sha, runner_bytes) =
        fixture_file(root, "sealed.exe", b"runner-fixture");
    let (hol_path, hol_sha, hol_bytes) = fixture_file(root, "hol.sh", b"hol-fixture");
    let (lib_path, lib_sha, lib_bytes) = fixture_file(root, "hol_lib.cmxa", b"lib-fixture");
    let (kscript_path, kscript_sha, kscript_bytes) =
        fixture_file(root, "sealed.ml", b"script-fixture");
    let (cargo_path, cargo_sha, cargo_bytes) = fixture_file(root, "Cargo.lock", b"lock-fixture");
    let targets_bytes = fs::read(repo_root.join("research/sealed/targets.json"))
        .expect("read committed targets.json");
    let (targets_path, targets_sha, targets_len) =
        fixture_file(root, "targets.json", &targets_bytes);

    let closure = Json::array(vec![Json::object([
        ("name", Json::Str("tekmerion".into())),
        ("version", Json::Str("0.4.1".into())),
    ])]);
    let engine_doc = Json::object([
        (
            "engine_binaries",
            Json::array(vec![
                Json::object([
                    ("name", Json::Str("adjudicate".into())),
                    ("path", Json::Str(adj_path.to_string_lossy().into_owned())),
                    ("bytes", Json::Int(adj_bytes)),
                    ("sha256", Json::Str(adj_sha.clone())),
                    ("present", Json::Bool(true)),
                    ("role", Json::Str("verdict-adjudicator".into())),
                ]),
                Json::object([
                    ("name", Json::Str("sealed".into())),
                    (
                        "path",
                        Json::Str(runner_path.to_string_lossy().into_owned()),
                    ),
                    ("bytes", Json::Int(runner_bytes)),
                    ("sha256", Json::Str(runner_sha.clone())),
                    ("present", Json::Bool(true)),
                ]),
            ]),
        ),
        (
            "cargo_lock",
            Json::object([
                ("path", Json::Str(cargo_path.to_string_lossy().into_owned())),
                ("bytes", Json::Int(cargo_bytes)),
                ("sha256", Json::Str(cargo_sha.clone())),
                ("present", Json::Bool(true)),
            ]),
        ),
        ("dependency_closure", closure),
    ]);
    let engine_sha =
        current_evidence::engine_identity_from_doc(&engine_doc).expect("engine identity");
    let kernel_doc = Json::object([
        (
            "hol",
            Json::object([
                (
                    "entry_point",
                    Json::object([
                        ("path", Json::Str(hol_path.to_string_lossy().into_owned())),
                        ("bytes", Json::Int(hol_bytes)),
                        ("sha256", Json::Str(hol_sha.clone())),
                        ("present", Json::Bool(true)),
                    ]),
                ),
                (
                    "library",
                    Json::array(vec![Json::object([
                        ("path", Json::Str(lib_path.to_string_lossy().into_owned())),
                        ("bytes", Json::Int(lib_bytes)),
                        ("sha256", Json::Str(lib_sha.clone())),
                        ("present", Json::Bool(true)),
                    ])]),
                ),
            ]),
        ),
        (
            "kernel_library",
            Json::array(vec![Json::object([
                (
                    "path",
                    Json::Str(kscript_path.to_string_lossy().into_owned()),
                ),
                ("bytes", Json::Int(kscript_bytes)),
                ("sha256", Json::Str(kscript_sha.clone())),
                ("present", Json::Bool(true)),
            ])]),
        ),
    ]);
    let kernel_sha =
        current_evidence::kernel_identity_from_doc(&kernel_doc).expect("kernel identity");

    let verdict_text = format!(
        "===VERDICT=== status=checked theorem={theorem} conclusion_sha256={statement_term} hyp=0 frees=0 axiom_mask=1,2,3 object_sha256={obj_sha}\n===RESIDUAL===\n===CLOSED===\n===END===\n"
    );
    let raw_transcript = verdict_text.as_bytes();
    let transcript_path = root.join("verdict.transcript.gz");
    fs::write(
        &transcript_path,
        eu::gzip_compress9(raw_transcript).expect("gzip transcript"),
    )
    .unwrap();

    let root_text = root.to_string_lossy().into_owned();
    let capture_text = format!(
        "===SEALED MANIFEST===\ntask={task}\nkernel={root_text}/hol\nadjudicator={} sha256={adj_sha}\nanswer={} sha256={cert_sha}\nanswer_fed={root_text}/fed/answer.fed sha256={cert_sha}\nstatement={} sha256={stmt_file_sha}\nobject={} sha256={obj_sha}\nexpected_statement_sha256={statement_term}\nexpected_object_sha256={obj_sha}\n===END MANIFEST===\n===EXEC CTOR=== ctor=ARM_MK_EXEC_RULE retried=0\nCheckedVerdict theorem={theorem} conclusion_sha256={statement_term} answer_sha256={cert_sha} object_sha256={obj_sha} hyp=0 frees=0 mask=[1, 2, 3] source={task}\nsealed: CHECKED: kernel rc=0, adjudicator rc=0\n",
        adj_path.display(),
        cert_path.display(),
        stmt_path.display(),
        obj_path.display(),
    );
    let capture_path = root.join("capture.log.gz");
    fs::write(
        &capture_path,
        eu::gzip_compress9(capture_text.as_bytes()).expect("gzip capture"),
    )
    .unwrap();

    let verdict_base = Json::object([
        ("status", Json::Str("checked".into())),
        ("theorem", Json::Str(theorem.clone())),
        ("conclusion_sha256", Json::Str(statement_term.clone())),
        ("object_sha256", Json::Str(obj_sha.clone())),
        ("axiom_mask_ids", json_int_mask()),
        ("nhyps", Json::Int(0)),
        ("nfrees", Json::Int(0)),
        ("adjudicator_exit", Json::Int(0)),
        ("kernel_exit", Json::Int(0)),
    ]);
    let verdict_sha = current_evidence::verdict_identity(&verdict_base).expect("verdict id");
    let verdict = Json::object([
        ("status", Json::Str("checked".into())),
        ("theorem", Json::Str(theorem.clone())),
        ("conclusion_sha256", Json::Str(statement_term.clone())),
        ("object_sha256", Json::Str(obj_sha.clone())),
        ("axiom_mask_ids", json_int_mask()),
        ("nhyps", Json::Int(0)),
        ("nfrees", Json::Int(0)),
        ("adjudicator_exit", Json::Int(0)),
        ("kernel_exit", Json::Int(0)),
        ("sha256", Json::Str(verdict_sha)),
    ]);
    let observation_base = Json::object([
        ("task", Json::Str(task.into())),
        ("status", Json::Str("checked".into())),
        ("answer_sha256", Json::Str(cert_sha.clone())),
        ("axiom_mask_ids", json_int_mask()),
        ("nhyps", Json::Int(0)),
        ("nfrees", Json::Int(0)),
        ("arch", Json::Str(arch.clone())),
        (
            "identity",
            Json::Str(bound::SEALED_OBSERVATION_IDENTITY.into()),
        ),
    ]);
    let observation_sha =
        current_evidence::observation_identity(&observation_base).expect("observation id");
    let observation = Json::object([
        ("task", Json::Str(task.into())),
        ("status", Json::Str("checked".into())),
        ("answer_sha256", Json::Str(cert_sha.clone())),
        ("axiom_mask_ids", json_int_mask()),
        ("nhyps", Json::Int(0)),
        ("nfrees", Json::Int(0)),
        ("arch", Json::Str(arch.clone())),
        (
            "identity",
            Json::Str(bound::SEALED_OBSERVATION_IDENTITY.into()),
        ),
        ("sha256", Json::Str(observation_sha)),
    ]);

    let mut artifact_obj = entry_json(&obj_path, obj_bytes, &obj_sha);
    if let Json::Obj(map) = &mut artifact_obj {
        map.insert("role".to_string(), Json::Str("compiled-object".into()));
    }
    let mut statement_obj = entry_json(&stmt_path, stmt_bytes, &stmt_file_sha);
    if let Json::Obj(map) = &mut statement_obj {
        map.insert("file_sha256".to_string(), Json::Str(stmt_file_sha.clone()));
        map.insert(
            "expected_statement_sha256".to_string(),
            Json::Str(statement_term.clone()),
        );
        map.insert("source".to_string(), Json::Str("spec".into()));
    }
    let mut certificate_obj = entry_json(&cert_path, cert_bytes, &cert_sha);
    if let Json::Obj(map) = &mut certificate_obj {
        map.insert(
            "emitted".to_string(),
            entry_json(&emit_path, emit_bytes, &emit_sha),
        );
        map.insert("emission_path".to_string(), Json::Str("standard".into()));
        map.insert(
            "audit_answer_sha256".to_string(),
            Json::Str(cert_sha.clone()),
        );
        map.insert("origin".to_string(), Json::Str("audited".into()));
    }
    let semantics_obj = entry_json(&sem_path, sem_bytes, &sem_sha);
    let target_obj = entry_json(&targets_path, targets_len, &targets_sha);
    let dep_sha = bound::dependency_closure_digest(&json_int_mask(), &Json::Int(0), &Json::Int(0));
    let dependencies_obj = Json::object([
        ("axiom_mask_ids", json_int_mask()),
        ("nhyps", Json::Int(0)),
        ("nfrees", Json::Int(0)),
        ("sha256", Json::Str(dep_sha)),
    ]);
    let capture_driver = Json::object([
        ("name", Json::Str("sealed_capture".into())),
        ("role", Json::Str("capture-driver".into())),
        ("in_identity", Json::Bool(false)),
        ("path", Json::Str("tools/sealed_capture.sh".into())),
        ("bytes", Json::Int(1)),
        ("sha256", Json::Str("b".repeat(64))),
        ("present", Json::Bool(true)),
        ("sha256_at_capture", Json::Str("b".repeat(64))),
    ]);
    let engine_obj = Json::object([
        ("identity_sha256", Json::Str(engine_sha)),
        ("doc", engine_doc),
        ("capture_driver", capture_driver),
    ]);
    let kernel_obj = Json::object([
        ("identity_sha256", Json::Str(kernel_sha)),
        ("doc", kernel_doc),
        ("exec_ctor", Json::Str("ARM_MK_EXEC_RULE".into())),
        ("exec_ctor_retried", Json::Bool(false)),
        ("exec_ctor_attempts", Json::Int(1)),
    ]);
    let transcript_obj = Json::object([
        (
            "path",
            Json::Str(transcript_path.to_string_lossy().into_owned()),
        ),
        ("encoding", Json::Str("gzip".into())),
        ("bytes", Json::Int(raw_transcript.len() as i64)),
        ("sha256", Json::Str(sha256::hex(raw_transcript))),
        (
            "verdict_line",
            adj::parse_verdict_line(&verdict_text).unwrap_or(Json::Null),
        ),
    ]);

    let mut record = Json::object([
        ("schema", Json::Str(bound::BOUND_OBSERVATION_SCHEMA.into())),
        ("task", Json::Str(task.into())),
        ("arch", Json::Str(arch)),
        ("exposure", Json::Str("clean-object".into())),
        (
            "exposure_record",
            Json::Str("research/axis-a/construction-exposure.json".into()),
        ),
        ("artifact", artifact_obj),
        ("statement", statement_obj),
        ("certificate", certificate_obj),
        ("semantics", semantics_obj),
        ("dependencies", dependencies_obj),
        ("target_manifest", target_obj),
        ("engine", engine_obj),
        ("kernel", kernel_obj),
        ("transcript", transcript_obj),
        ("verdict", verdict),
        ("observation", observation),
    ]);
    let config_sha =
        evidence_keys::configuration_identity(&record).expect("configuration identity");
    if let Json::Obj(map) = &mut record {
        map.insert(
            "configuration".to_string(),
            Json::object([("sha256", Json::Str(config_sha))]),
        );
    }
    let (entry_value, entry_problems) = adj::adjudication_event_entry(
        &capture_path.to_string_lossy(),
        &capture_text,
        task,
        &cert_sha,
        &statement_term,
        &obj_sha,
        &stmt_file_sha,
        &adj_sha,
    );
    assert!(
        entry_problems.is_empty(),
        "fixture adjudication event problems: {entry_problems:?}"
    );
    if let Json::Obj(map) = &mut record {
        map.insert(
            "adjudication".to_string(),
            entry_value.unwrap_or(Json::Null),
        );
    }
    let ctx = eu::EvidenceContext::new(repo_root.to_path_buf());
    let first = bound::recompute_bound_observation(&ctx, &record, false, None);
    assert!(
        first.problems.is_empty(),
        "fixture first recompute problems: {:?}",
        first.problems
    );
    let mut keys = Json::object(Vec::<(String, Json)>::new());
    if let Json::Obj(map) = &mut keys {
        for name in ["K_proof", "K_construction", "K_observation"] {
            map.insert(
                name.to_string(),
                first.recomputed.get(name).cloned().unwrap_or(Json::Null),
            );
        }
    }
    if let Json::Obj(map) = &mut record {
        map.insert("keys".to_string(), keys);
    }
    let second = bound::recompute_bound_observation(&ctx, &record, true, None);
    assert!(
        second.problems.is_empty(),
        "fixture second recompute problems: {:?}",
        second.problems
    );

    let record_path = match observations_root {
        Some(obs_root) => {
            let target_dir = obs_root.join(task.replace('.', "__"));
            fs::create_dir_all(&target_dir).unwrap();
            target_dir.join("observation.json")
        }
        None => root.join("observation.json"),
    };
    let pretty = format!("{}\n", gov_util::encode_pretty_sorted(&record, 1, true));
    fs::write(&record_path, pretty).unwrap_or_else(|e| panic!("write fixture: {e}"));
    BoundFixture {
        root: root.to_path_buf(),
        record,
        record_path,
        artifact_path: obj_path,
    }
}

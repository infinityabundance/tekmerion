//! T11.132.5 clean-environment Python-independence tests.
//!
//! Representative native production paths are executed with an environment
//! whose PATH points at an empty temporary directory that contains no
//! `python3` executable. No test spawns Python, no network is used, and no
//! repository state is mutated outside temporary directories. The build
//! toolchain itself (cargo/rustc) is a build-time boundary, not a runtime
//! requirement of these production paths.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::atomic::{AtomicU64, Ordering};

use tekmerion::tools::json::{self, Json};
use tekmerion::tools::schema_validate;

static COUNTER: AtomicU64 = AtomicU64::new(0);

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

struct RestrictedEnv {
    _tmp: PathBuf,
    bin: PathBuf,
    home: PathBuf,
}

impl RestrictedEnv {
    fn new(label: &str) -> RestrictedEnv {
        let base = std::env::temp_dir().join(format!(
            "tekmerion-t11-132-5-{label}-{}-{}",
            std::process::id(),
            COUNTER.fetch_add(1, Ordering::SeqCst)
        ));
        let _ = fs::remove_dir_all(&base);
        let bin = base.join("bin");
        let home = base.join("home");
        fs::create_dir_all(&bin).unwrap();
        fs::create_dir_all(&home).unwrap();
        let entries: Vec<String> = fs::read_dir(&bin)
            .unwrap()
            .flatten()
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .collect();
        assert!(
            !entries
                .iter()
                .any(|name| name.to_lowercase().contains("python")),
            "restricted bin directory must not contain Python: {entries:?}"
        );
        RestrictedEnv {
            _tmp: base,
            bin,
            home,
        }
    }

    fn run(&self, program: impl AsRef<Path>, args: &[String], cwd: &Path) -> Output {
        Command::new(program.as_ref())
            .args(args)
            .current_dir(cwd)
            .env_clear()
            .env("PATH", &self.bin)
            .env("HOME", &self.home)
            .env("TMPDIR", &self.home)
            .env("LANG", "C")
            .env("LC_ALL", "C")
            .env("TZ", "UTC")
            .output()
            .unwrap_or_else(|err| panic!("failed to run {}: {err}", program.as_ref().display()))
    }
}

impl Drop for RestrictedEnv {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self._tmp);
    }
}

fn parse_stdout_json(output: &Output, label: &str) -> Json {
    json::parse(&output.stdout).unwrap_or_else(|err| {
        panic!(
            "{label}: stdout is not JSON ({err}): {}",
            String::from_utf8_lossy(&output.stdout)
        )
    })
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

fn write_file(root: &Path, rel: &str, content: &str) {
    let path = root.join(rel);
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).unwrap();
    }
    fs::write(path, content).unwrap();
}

#[test]
fn native_production_paths_run_without_python_on_path() {
    let env = RestrictedEnv::new("cli");
    let root = repo_root();
    let state = env.home.join("state");
    let tekmerion = env!("CARGO_BIN_EXE_tekmerion");
    let oracle_parity = env!("CARGO_BIN_EXE_oracle_parity");
    let python_gate = env!("CARGO_BIN_EXE_python_runtime_gate");
    let repo_arg = root.to_string_lossy().into_owned();
    let state_arg = state.to_string_lossy().into_owned();

    // --version
    let version = env.run(tekmerion, &["--version".to_string()], &root);
    assert!(version.status.success(), "{}", text(&version.stderr));
    let version_out = text(&version.stdout);
    assert!(version_out.contains("tekmerion"), "{version_out}");
    assert!(version_out.contains("no Python runtime"), "{version_out}");

    // verify a committed native certificate fixture, offline, JSON report.
    let fixture = root.join("tests/fixtures/native/add_comm_8.cert");
    assert!(fixture.is_file());
    let verify = env.run(
        tekmerion,
        &[
            "verify".to_string(),
            fixture.to_string_lossy().into_owned(),
            "--offline".to_string(),
            "--format".to_string(),
            "json".to_string(),
            "--repo".to_string(),
            repo_arg.clone(),
            "--state-dir".to_string(),
            state_arg.clone(),
        ],
        &root,
    );
    assert!(
        verify.status.success(),
        "verify failed without python: rc={:?} stderr={}",
        verify.status.code(),
        text(&verify.stderr)
    );
    let verify_doc = parse_stdout_json(&verify, "verify");
    assert_eq!(
        verify_doc.get("schema").and_then(Json::as_str),
        Some("tekmerion.completion-report/1")
    );
    assert_eq!(
        verify_doc.get("verdict").and_then(Json::as_str),
        Some("verified")
    );
    let verify_schema = root.join("schemas/tekmerion.completion-report.v1.json");
    schema_validate::validate_file(&verify_schema, &verify_doc).unwrap_or_else(|errors| {
        panic!("verify JSON failed schema validation: {errors:?}");
    });

    // doctor: honestly reports missing optional tools but does not fail due to
    // Python (no fail checks, exit code 0 or 1, python_invoked=false).
    let doctor = env.run(
        tekmerion,
        &[
            "doctor".to_string(),
            "--format".to_string(),
            "json".to_string(),
            "--repo".to_string(),
            repo_arg.clone(),
            "--state-dir".to_string(),
            state_arg.clone(),
        ],
        &root,
    );
    let doctor_rc = doctor.status.code().expect("doctor exit code");
    assert!(
        doctor_rc == 0 || doctor_rc == 1,
        "doctor must not fail (exit 2) without Python: rc={doctor_rc} stderr={}",
        text(&doctor.stderr)
    );
    let doctor_doc = parse_stdout_json(&doctor, "doctor");
    assert_eq!(
        doctor_doc.get("schema").and_then(Json::as_str),
        Some("tekmerion.doctor/1")
    );
    assert_eq!(
        doctor_doc.get("python_invoked").and_then(Json::as_bool),
        Some(false)
    );
    let summary = doctor_doc.get("summary").expect("doctor summary");
    let fail = summary.get("fail").and_then(Json::as_u64).unwrap();
    let exit_code = summary.get("exit_code").and_then(Json::as_u64).unwrap();
    assert_eq!(
        fail,
        0,
        "doctor reported failures: {}",
        json::encode(&doctor_doc)
    );
    assert_eq!(exit_code, doctor_rc as u64);
    let checks = doctor_doc
        .get("checks")
        .and_then(Json::as_array)
        .expect("doctor checks");
    let runtime = checks
        .iter()
        .find(|c| c.get("name").and_then(Json::as_str) == Some("runtime"))
        .expect("runtime check");
    assert_eq!(runtime.get("status").and_then(Json::as_str), Some("ok"));
    assert!(
        runtime
            .get("detail")
            .and_then(Json::as_str)
            .unwrap_or("")
            .contains("Python is not invoked or required"),
        "unexpected runtime detail: {}",
        json::encode(runtime)
    );
    for check in checks {
        assert_ne!(
            check.get("status").and_then(Json::as_str),
            Some("fail"),
            "doctor check failed: {}",
            json::encode(check)
        );
        let detail = check.get("detail").and_then(Json::as_str).unwrap_or("");
        assert!(
            !detail.contains("python3: not found") && !detail.contains("No module named"),
            "doctor detail reports a Python runtime failure: {detail}"
        );
    }

    // capabilities
    let capabilities = env.run(
        tekmerion,
        &[
            "capabilities".to_string(),
            "--format".to_string(),
            "json".to_string(),
        ],
        &root,
    );
    assert!(
        capabilities.status.success(),
        "{}",
        text(&capabilities.stderr)
    );
    let cap_doc = parse_stdout_json(&capabilities, "capabilities");
    assert!(cap_doc.get("operations").and_then(Json::as_array).is_some());
    assert!(cap_doc.get("interface").is_some());

    // schema
    let schema = env.run(
        tekmerion,
        &[
            "schema".to_string(),
            "--list".to_string(),
            "--json".to_string(),
        ],
        &root,
    );
    assert!(schema.status.success(), "{}", text(&schema.stderr));
    let schema_doc = parse_stdout_json(&schema, "schema");
    assert_eq!(
        schema_doc.get("schema").and_then(Json::as_str),
        Some("tekmerion.schema-list/1")
    );
    assert!(
        schema_doc.get("count").and_then(Json::as_u64).unwrap_or(0) >= 40,
        "expected committed schemas"
    );

    // frozen oracle freeze guard (does not invoke Python)
    let freeze = env.run(
        oracle_parity,
        &[
            "--verify-freeze".to_string(),
            "--root".to_string(),
            repo_arg.clone(),
        ],
        &root,
    );
    assert!(freeze.status.success(), "{}", text(&freeze.stderr));
    let freeze_out = text(&freeze.stdout);
    assert!(
        freeze_out.contains("ORACLE_PARITY_FREEZE_OK"),
        "{freeze_out}"
    );
    // 12 frozen reference oracles + 17 frozen support modules restored in
    // T11.131.9 as their minimal transitive import/invocation closure.
    assert!(freeze_out.contains("oracles=29"), "{freeze_out}");

    // no-new-Python gate itself runs without Python and remains green
    let gate = env.run(
        python_gate,
        &[
            "--root".to_string(),
            repo_arg.clone(),
            "--list-exceptions".to_string(),
        ],
        &root,
    );
    assert!(
        gate.status.success(),
        "python_runtime_gate failed: rc={:?} stdout={} stderr={}",
        gate.status.code(),
        text(&gate.stdout),
        text(&gate.stderr)
    );
    assert!(text(&gate.stdout).contains("PYTHON_RUNTIME_GATE_OK"));
}

#[test]
fn python_runtime_gate_refuses_new_python_callers_and_keeps_exceptions() {
    let env = RestrictedEnv::new("gate");
    let base = env.home.join("fixture");
    fs::create_dir_all(&base).unwrap();
    write_file(&base, "tools/foo.py", "print('fixture')\n");
    write_file(&base, "src/bin/foo.rs", "fn main() {}\n");
    write_file(
        &base,
        "tools/run.sh",
        "#!/bin/sh\npython3 tools/foo.py\npython3 -m unittest tests.test_x\npython3 - <<'PY'\nprint('x')\nPY\n",
    );
    write_file(
        &base,
        "tools/sealed_jail_selftest.sh",
        "#!/bin/sh\npython3 - \"$repo\" \"$manifest\" <<'PY'\nprint('exempt')\nPY\n",
    );
    let gate_bin = env!("CARGO_BIN_EXE_python_runtime_gate");
    let root_arg = base.to_string_lossy().into_owned();
    let output = env.run(
        gate_bin,
        &[
            "--root".to_string(),
            root_arg,
            "--list-exceptions".to_string(),
        ],
        &env.home,
    );
    assert_eq!(output.status.code(), Some(1), "gate must fail closed");
    let stderr = text(&output.stderr);
    assert!(
        stderr.contains("python-invocation-native-available"),
        "{stderr}"
    );
    assert!(stderr.contains("python-test-invocation"), "{stderr}");
    assert!(stderr.contains("python-runtime-invocation"), "{stderr}");
    assert!(stderr.contains("python-file-unexpected"), "{stderr}");
    assert!(stderr.contains("PYTHON_RUNTIME_GATE_FAIL"), "{stderr}");
    assert!(
        stderr.contains("exceptions=0"),
        "repository allowlist must be empty: {stderr}"
    );
    assert!(
        stderr.contains("sealed_jail_selftest.sh"),
        "a previously allowlisted script is now refused: {stderr}"
    );
    let stdout = text(&output.stdout);
    assert!(
        !stdout.contains("PYTHON_RUNTIME_GATE_EXCEPTION"),
        "no repository legacy exception should be reported: {stdout}"
    );
}

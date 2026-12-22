//! T11.131.6g parity/integration tests for the native Rust ports of the
//! sealed-clean, perf-gate, preflight and red-team Python tools.
//!
//! These tests execute only native Rust binaries/modules against committed
//! Python-recorded fixtures. They never invoke Python.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};

use tekmerion::tools::py_json::{self, J, ParseOptions};
use tekmerion::tools::sealed_clean_batch as batch;
use tekmerion::tools::sealed_clean_capture as scc;
use tekmerion::tools::sealed_perf_gate as gate;
use tekmerion::tools::sha256;

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn fixture_root() -> PathBuf {
    repo_root().join("tests/fixtures/t11_131_6g")
}

fn read_json(path: &Path) -> J {
    let text = fs::read_to_string(path).unwrap_or_else(|e| panic!("read {}: {e}", path.display()));
    py_json::parse(&text, ParseOptions::relaxed())
        .unwrap_or_else(|e| panic!("parse {}: {e:?}", path.display()))
}

fn jstr(value: &J, key: &str) -> String {
    value
        .get(key)
        .and_then(J::as_str)
        .unwrap_or_else(|| panic!("missing string field {key}"))
        .to_string()
}

fn jint(value: &J, key: &str) -> i64 {
    value
        .get(key)
        .and_then(J::as_i64)
        .unwrap_or_else(|| panic!("missing int field {key}"))
}

fn expected_rec(value: &J) -> (i64, String, String) {
    (
        jint(value, "rc"),
        jstr(value, "stdout"),
        jstr(value, "stderr"),
    )
}

fn bin_path(name: &str) -> PathBuf {
    match name {
        "sealed_capture_binding" => PathBuf::from(env!("CARGO_BIN_EXE_sealed_capture_binding")),
        "sealed_clean_image" => PathBuf::from(env!("CARGO_BIN_EXE_sealed_clean_image")),
        "sealed_clean_capture" => PathBuf::from(env!("CARGO_BIN_EXE_sealed_clean_capture")),
        "sealed_clean_batch" => PathBuf::from(env!("CARGO_BIN_EXE_sealed_clean_batch")),
        "sealed_clean_fork_selftest" => {
            PathBuf::from(env!("CARGO_BIN_EXE_sealed_clean_fork_selftest"))
        }
        "sealed_clean_parallel_selftest" => {
            PathBuf::from(env!("CARGO_BIN_EXE_sealed_clean_parallel_selftest"))
        }
        "sealed_perf_gate" => PathBuf::from(env!("CARGO_BIN_EXE_sealed_perf_gate")),
        "sealed_preflight" => PathBuf::from(env!("CARGO_BIN_EXE_sealed_preflight")),
        "redteam_corpus" => PathBuf::from(env!("CARGO_BIN_EXE_redteam_corpus")),
        "redteam_pipeline" => PathBuf::from(env!("CARGO_BIN_EXE_redteam_pipeline")),
        other => panic!("unknown bin {other}"),
    }
}

fn bin_dir() -> PathBuf {
    bin_path("redteam_corpus")
        .parent()
        .unwrap()
        .to_path_buf()
}

fn run_argv(name: &str, args: &[String], cwd: &Path) -> (i64, Vec<u8>, Vec<u8>) {
    let output = Command::new(bin_path(name))
        .args(args)
        .current_dir(cwd)
        .env("TEKMERION_BIN_DIR", bin_dir())
        .output()
        .unwrap_or_else(|e| panic!("run {name}: {e}"));
    (
        output.status.code().unwrap_or(-1) as i64,
        output.stdout,
        output.stderr,
    )
}

fn normalize(text: &str, roots: &[PathBuf]) -> String {
    let mut list: Vec<String> = roots
        .iter()
        .map(|path| path.to_string_lossy().to_string())
        .filter(|path| !path.is_empty())
        .collect();
    list.sort_by_key(|path| std::cmp::Reverse(path.len()));
    list.dedup();
    let mut out = text.to_string();
    for root in list {
        out = out.replace(&root, "<ROOT>");
    }
    out
}

fn assert_rec(
    label: &str,
    actual: &(i64, Vec<u8>, Vec<u8>),
    expected: &J,
    roots: &[PathBuf],
) {
    let (want_rc, want_out, want_err) = expected_rec(expected);
    assert_eq!(actual.0, want_rc, "{label}: rc (stderr={})", String::from_utf8_lossy(&actual.2));
    let out = normalize(&String::from_utf8_lossy(&actual.1), roots);
    let err = normalize(&String::from_utf8_lossy(&actual.2), roots);
    assert_eq!(out, want_out, "{label}: stdout");
    assert_eq!(err, want_err, "{label}: stderr");
}

static COUNTER: AtomicUsize = AtomicUsize::new(0);

struct TempDir {
    path: PathBuf,
}

impl TempDir {
    fn new(label: &str) -> TempDir {
        let index = COUNTER.fetch_add(1, Ordering::SeqCst);
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let path = std::env::temp_dir().join(format!(
            "tekmerion-t111316g-{label}-{}-{index}-{nanos}",
            std::process::id()
        ));
        fs::create_dir_all(&path).unwrap();
        TempDir { path }
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.path);
    }
}

fn copy_dir(source: &Path, target: &Path) {
    fs::create_dir_all(target).unwrap();
    for entry in fs::read_dir(source).unwrap() {
        let entry = entry.unwrap();
        let src = entry.path();
        let dst = target.join(entry.file_name());
        if src.is_dir() {
            copy_dir(&src, &dst);
        } else {
            fs::copy(&src, &dst).unwrap();
        }
    }
}

#[test]
fn capture_binding_cli_parity() {
    let root = repo_root();
    let expected = read_json(&fixture_root().join("binding/expected.json"));
    let cases = expected.get("cases").and_then(J::as_obj).unwrap();
    let n_cases = cases.len();
    for (name, case) in cases {
        let argv: Vec<String> = case
            .get("argv")
            .and_then(J::as_arr)
            .unwrap()
            .iter()
            .map(|value| value.as_str().unwrap().to_string())
            .collect();
        let actual = run_argv("sealed_capture_binding", &argv, &root);
        assert_rec(name, &actual, case, &[]);
    }
    println!("CHECK capture_binding_cases: exact=true n={n_cases}");
}

#[test]
fn sealed_clean_image_audit_and_build_parity() {
    let root = repo_root();
    let fixture = fixture_root().join("image");
    let expected = read_json(&fixture.join("expected.json"));
    let td = TempDir::new("image");

    // clean audit (with and without meta)
    let clean = td.path.join("clean");
    copy_dir(&fixture.join("clean_image"), &clean);
    fs::copy(fixture.join("clean_meta.ml"), clean.join("meta.ml")).unwrap();
    let image = clean.join("image");
    let meta = clean.join("meta.ml");

    let actual = run_argv(
        "sealed_clean_image",
        &[
            "audit".to_string(),
            "--image".to_string(),
            image.to_string_lossy().to_string(),
        ],
        &root,
    );
    assert_rec(
        "audit_clean",
        &actual,
        expected.get("audit_clean").unwrap(),
        &[td.path.clone()],
    );
    let actual = run_argv(
        "sealed_clean_image",
        &[
            "audit".to_string(),
            "--image".to_string(),
            image.to_string_lossy().to_string(),
            "--meta".to_string(),
            meta.to_string_lossy().to_string(),
        ],
        &root,
    );
    assert_rec(
        "audit_clean_meta",
        &actual,
        expected.get("audit_clean_meta").unwrap(),
        &[td.path.clone()],
    );

    for case in ["extra", "digest", "token", "proto", "meta_mismatch"] {
        let tampered = td.path.join(format!("tamper_{case}"));
        copy_dir(&clean, &tampered);
        let tim = tampered.join("image");
        let tmeta = tampered.join("meta.ml");
        let mut args = vec![
            "audit".to_string(),
            "--image".to_string(),
            tim.to_string_lossy().to_string(),
        ];
        match case {
            "extra" => {
                fs::write(tim.join("lib/mont_help.ml"), "let x=1;;\n").unwrap();
            }
            "digest" => {
                fs::write(tim.join("lib/x25_prelude_arm.ml"), "let x=2;;\n").unwrap();
            }
            "token" => {
                fs::write(
                    tim.join("lib/evil.ml"),
                    "let s = \"Marshal.from_string\";;\n",
                )
                .unwrap();
            }
            "proto" => {
                let text = fs::read_to_string(tim.join("manifest.json")).unwrap();
                let original = py_json::parse(&text, ParseOptions::relaxed()).unwrap();
                let mut doc = J::Obj(Vec::new());
                for (key, value) in original.as_obj().unwrap() {
                    doc.insert(key, value.clone());
                }
                doc.insert("protocol", J::str("bad"));
                fs::write(
                    tim.join("manifest.json"),
                    format!("{}\n", doc.dumps_pretty(2, true, true)),
                )
                .unwrap();
            }
            "meta_mismatch" => {
                let text = fs::read_to_string(&tmeta).unwrap().replace(
                    "expected_manifest_sha256 = \"",
                    "expected_manifest_sha256 = \"0",
                );
                fs::write(&tmeta, text).unwrap();
                args.push("--meta".to_string());
                args.push(tmeta.to_string_lossy().to_string());
            }
            _ => unreachable!(),
        }
        let actual = run_argv("sealed_clean_image", &args, &root);
        assert_rec(
            &format!("tamper_{case}"),
            &actual,
            expected.get(&format!("tamper_{case}")).unwrap(),
            &[td.path.clone()],
        );
    }

    // synthetic build parity
    let gen = td.path.join("gen");
    fs::create_dir_all(&gen).unwrap();
    fs::write(gen.join("x25_prelude_arm.ml"), "let demo = 1;;\n").unwrap();
    fs::write(gen.join("x25_defs.ml"), "let defs = 2;;\n").unwrap();
    let out_dir = td.path.join("buildout");
    let meta_out = out_dir.join("build/sealed_clean_meta.ml");
    let actual = run_argv(
        "sealed_clean_image",
        &[
            "build".to_string(),
            "--arch".to_string(),
            "arm".to_string(),
            "--out".to_string(),
            out_dir.to_string_lossy().to_string(),
            "--meta-out".to_string(),
            meta_out.to_string_lossy().to_string(),
            "--allowlist".to_string(),
            fixture
                .join("build_allowlist.json")
                .to_string_lossy()
                .to_string(),
            "--approved-lib-dir".to_string(),
            gen.to_string_lossy().to_string(),
            "--hol-light-dir".to_string(),
            td.path.join("nonexistent").to_string_lossy().to_string(),
        ],
        &root,
    );
    assert_rec(
        "build",
        &actual,
        expected.get("build").unwrap(),
        &[td.path.clone()],
    );
    let manifest_sha = sha256::hex_file(&out_dir.join("image/manifest.json")).unwrap();
    let meta_sha = sha256::hex_file(&meta_out).unwrap();
    assert_eq!(manifest_sha, jstr(&expected, "build_manifest_sha256"));
    assert_eq!(meta_sha, jstr(&expected, "build_meta_sha256"));
    let actual = run_argv(
        "sealed_clean_image",
        &[
            "audit".to_string(),
            "--image".to_string(),
            out_dir.join("image").to_string_lossy().to_string(),
            "--meta".to_string(),
            meta_out.to_string_lossy().to_string(),
        ],
        &root,
    );
    assert_rec(
        "build_audit",
        &actual,
        expected.get("build_audit").unwrap(),
        &[td.path.clone()],
    );
    println!("CHECK sealed_clean_image_parity: exact=true audit_cases=7 build_manifest_sha256={manifest_sha} build_meta_sha256={meta_sha}");
}

fn capture_args(
    root: &Path,
    task: &str,
    obj_path: &Path,
    statement: &Path,
    extra: &[&str],
) -> Vec<String> {
    let mut args: Vec<String> = vec![
        "--task".into(),
        task.into(),
        "--arch".into(),
        "arm".into(),
        "--statement".into(),
        statement.to_string_lossy().to_string(),
        "--answer".into(),
        root.join("answer.txt").to_string_lossy().to_string(),
        "--object".into(),
        obj_path.to_string_lossy().to_string(),
        "--image-dir".into(),
        root.join("image").to_string_lossy().to_string(),
        "--workdir".into(),
        root.join("work").to_string_lossy().to_string(),
        "--expected-statements".into(),
        root.join("expected.csv").to_string_lossy().to_string(),
        "--artifact-bindings".into(),
        root.join("artifacts.csv").to_string_lossy().to_string(),
        "--sealed-manifest".into(),
        root.join("sealed-manifest.json").to_string_lossy().to_string(),
        "--server-socket".into(),
        root.join("server.sock").to_string_lossy().to_string(),
    ];
    for value in extra {
        args.push((*value).to_string());
    }
    args
}

#[test]
fn sealed_clean_capture_refusal_and_plugin_source_parity() {
    let repo = repo_root();
    let fixture = fixture_root().join("capture");
    let inputs = fixture.join("inputs");
    let expected = read_json(&fixture.join("expected.json"));
    let td = TempDir::new("capture");
    let root = td.path.join("cap");
    fs::create_dir_all(root.join("image")).unwrap();
    for name in ["statement.txt", "answer.txt", "object.o", "other.o", "bad.o"] {
        fs::copy(inputs.join(name), root.join(name)).unwrap();
    }
    fs::copy(
        inputs.join("image_manifest.json"),
        root.join("image/manifest.json"),
    )
    .unwrap();
    fs::copy(
        inputs.join("sealed_manifest.json"),
        root.join("sealed-manifest.json"),
    )
    .unwrap();
    let task = "arm.bignum_add.BIGNUM_ADD_CORRECT";
    let statement = root.join("statement.txt");
    let object = root.join("object.o");
    fs::write(
        root.join("expected.csv"),
        format!(
            "task,expected_statement_sha256\n{task},{}\n",
            sha256::hex_file(&statement).unwrap()
        ),
    )
    .unwrap();
    fs::write(
        root.join("artifacts.csv"),
        format!(
            "task,object_path,object_sha256\n{task},{},{}\n",
            object.display(),
            sha256::hex_file(&object).unwrap()
        ),
    )
    .unwrap();

    let cases: Vec<(&str, Vec<String>)> = vec![
        (
            "extra_mont_help",
            capture_args(&root, task, &object, &statement, &["--extra-module", "mont_help"]),
        ),
        (
            "extra_dev_moduli",
            capture_args(&root, task, &object, &statement, &["--extra-module", "dev_moduli"]),
        ),
        (
            "bad_task",
            capture_args(&root, "bad task id!", &object, &statement, &[]),
        ),
        (
            "missing_statement",
            capture_args(&root, task, &object, &root.join("nope.txt"), &[]),
        ),
        (
            "forbidden_object",
            capture_args(&root, task, Path::new("/etc/passwd"), &statement, &[]),
        ),
        (
            "malformed_object",
            capture_args(&root, task, &root.join("bad.o"), &statement, &[]),
        ),
        (
            "digest_mismatch",
            capture_args(&root, task, &root.join("other.o"), &statement, &[]),
        ),
    ];
    let roots = vec![root.clone(), td.path.clone()];
    let n_capture_cases = cases.len();
    for (name, argv) in cases {
        let actual = run_argv("sealed_clean_capture", &argv, &repo);
        assert_rec(name, &actual, expected.get(name).unwrap(), &roots);
    }

    // generated plugin source parity
    let plugin_expected = read_json(&fixture.join("plugin_source.expected.json"));
    let kwargs = plugin_expected.get("kwargs").unwrap();
    let extra_modules: Vec<String> = kwargs
        .get("extra_modules")
        .and_then(J::as_arr)
        .unwrap()
        .iter()
        .map(|value| value.as_str().unwrap().to_string())
        .collect();
    let text = scc::generate_plugin_source(
        &jstr(kwargs, "arch"),
        &jstr(kwargs, "theorem"),
        &jstr(kwargs, "statement_text"),
        &jstr(kwargs, "answer_text"),
        &jstr(kwargs, "mc_name"),
        &jstr(kwargs, "trim_name"),
        &jstr(kwargs, "exec_name"),
        &jstr(kwargs, "exec_ctor"),
        &jstr(kwargs, "object_abs"),
        &jstr(kwargs, "setup_stub"),
        &extra_modules,
        kwargs.get("derive_inline").and_then(J::as_bool).unwrap(),
    )
    .unwrap();
    let expected_plugin = fs::read_to_string(fixture.join("plugin_source.expected.ml")).unwrap();
    assert_eq!(text, expected_plugin, "plugin source");
    assert_eq!(sha256::hex(text.as_bytes()), jstr(&plugin_expected, "sha256"));
    println!("CHECK sealed_clean_capture_parity: exact=true refusal_cases={n_capture_cases} plugin_source_sha256={}", sha256::hex(text.as_bytes()));
}

#[test]
fn sealed_clean_batch_plan_and_functions_parity() {
    let repo = repo_root();
    let fixture = fixture_root().join("batch");
    let expected = read_json(&fixture.join("expected.json"));
    let td = TempDir::new("batch");
    let image = td.path.join("image");
    fs::create_dir_all(&image).unwrap();
    fs::copy(
        fixture.join("image/manifest.json"),
        image.join("manifest.json"),
    )
    .unwrap();
    let spec = td.path.join("spec.json");
    let bad_spec = td.path.join("bad_spec.json");
    fs::copy(fixture.join("spec.json"), &spec).unwrap();
    fs::copy(fixture.join("bad_spec.json"), &bad_spec).unwrap();
    let roots = vec![td.path.clone()];
    let cases: Vec<(&str, Vec<String>)> = vec![
        (
            "plan_ok",
            vec![
                "--spec".into(),
                spec.to_string_lossy().to_string(),
                "--image-dir".into(),
                image.to_string_lossy().to_string(),
                "--workdir".into(),
                td.path.join("w").to_string_lossy().to_string(),
                "--plan-only".into(),
                "--available-gb".into(),
                "70".into(),
                "--available-cores".into(),
                "8".into(),
            ],
        ),
        (
            "plan_low",
            vec![
                "--spec".into(),
                spec.to_string_lossy().to_string(),
                "--image-dir".into(),
                image.to_string_lossy().to_string(),
                "--workdir".into(),
                td.path.join("w2").to_string_lossy().to_string(),
                "--plan-only".into(),
                "--available-gb".into(),
                "40".into(),
            ],
        ),
        (
            "dup_id",
            vec![
                "--spec".into(),
                bad_spec.to_string_lossy().to_string(),
                "--image-dir".into(),
                image.to_string_lossy().to_string(),
                "--workdir".into(),
                td.path.join("w3").to_string_lossy().to_string(),
                "--plan-only".into(),
                "--available-gb".into(),
                "70".into(),
            ],
        ),
    ];
    let n_plan_cases = cases.len();
    for (name, argv) in cases {
        let actual = run_argv("sealed_clean_batch", &argv, &repo);
        assert_rec(name, &actual, expected.get(name).unwrap(), &roots);
    }

    let functions = read_json(&fixture.join("functions_expected.json"));
    let n_worker_plan = functions.get("worker_plan").and_then(J::as_arr).unwrap().len();
    for entry in functions.get("worker_plan").and_then(J::as_arr).unwrap() {
        let inputs: Vec<i64> = entry
            .get("inputs")
            .and_then(J::as_arr)
            .unwrap()
            .iter()
            .map(|value| value.as_i64().unwrap())
            .collect();
        let result = entry.get("result").unwrap();
        let actual = scc::compute_worker_plan(
            inputs[0], inputs[1], inputs[2], inputs[3], inputs[4], 64,
        );
        if result.get("ok").and_then(J::as_bool) == Some(true) {
            let value = actual.unwrap_or_else(|e| panic!("worker_plan {:?}: {e}", inputs));
            assert_eq!(
                value.dumps_canonical(true),
                result.get("value").unwrap().dumps_canonical(true),
                "worker_plan {inputs:?}"
            );
        } else {
            let error = actual.expect_err("expected refusal");
            assert_eq!(
                format!("ValueError:{error}"),
                jstr(result, "error"),
                "worker_plan {inputs:?}"
            );
        }
    }
    let n_descriptors = functions.get("descriptors").and_then(J::as_arr).unwrap().len();
    for entry in functions.get("descriptors").and_then(J::as_arr).unwrap() {
        let name = jstr(entry, "name");
        let mut descriptors: Vec<batch::Descriptor> = Vec::new();
        for desc in entry.get("descriptors").and_then(J::as_arr).unwrap() {
            let mut map = BTreeMap::new();
            for (key, value) in desc.as_obj().unwrap() {
                map.insert(key.clone(), value.as_str().unwrap().to_string());
            }
            descriptors.push(map);
        }
        let result = entry.get("result").unwrap();
        let actual = batch::validate_descriptors(&descriptors);
        if result.get("ok").and_then(J::as_bool) == Some(true) {
            assert!(actual.is_ok(), "descriptors {name}: {actual:?}");
        } else {
            assert_eq!(
                format!("ValueError:{}", actual.expect_err("expected refusal")),
                jstr(result, "error"),
                "descriptors {name}"
            );
        }
    }
    println!("CHECK sealed_clean_batch_parity: exact=true plan_cases={n_plan_cases} worker_plan_cases={n_worker_plan} descriptor_cases={n_descriptors}");
}

fn git_fixture(root: &Path, args: &[&str]) -> String {
    let output = Command::new("git")
        .args(["-C", &root.to_string_lossy()])
        .args([
            "-c",
            "user.email=test@example.invalid",
            "-c",
            "user.name=Test",
            "-c",
            "commit.gpgsign=false",
            "-c",
            "core.hooksPath=/dev/null",
        ])
        .args(args)
        .env("GIT_AUTHOR_DATE", "2020-01-01T00:00:00Z")
        .env("GIT_COMMITTER_DATE", "2020-01-01T00:00:00Z")
        .output()
        .unwrap_or_else(|e| panic!("git {args:?}: {e}"));
    assert!(
        output.status.success(),
        "git {args:?} failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8_lossy(&output.stdout).trim().to_string()
}

#[test]
fn sealed_preflight_parity() {
    let repo = repo_root();
    let fixture = fixture_root().join("preflight");
    let expected = read_json(&fixture.join("expected.json"));
    let expected_commit = jstr(&expected, "commit");
    let cases = expected.get("cases").and_then(J::as_obj).unwrap();
    let n_cases = cases.len();
    for (name, case) in cases {
        let td = TempDir::new("preflight");
        let root = td.path.join(name);
        copy_dir(&fixture.join("trees").join(name), &root);
        git_fixture(&root, &["init", "-q"]);
        git_fixture(&root, &["add", "README"]);
        git_fixture(&root, &["commit", "--no-verify", "-q", "-m", "init"]);
        let commit = git_fixture(&root, &["rev-parse", "HEAD"]);
        assert_eq!(commit, expected_commit, "preflight fixture commit");
        git_fixture(&root, &["branch", "staging"]);
        git_fixture(&root, &["tag", "sealed-test"]);
        let stamp = if name == "ok" {
            Some(root.join("stamp.json"))
        } else {
            None
        };
        let mut args: Vec<String> = vec![
            "--preregistration".into(),
            root.join("preregistration.json").to_string_lossy().to_string(),
            "--manifest".into(),
            root.join("harness-manifest.json").to_string_lossy().to_string(),
            "--guards".into(),
            root.join("guard-manifest.json").to_string_lossy().to_string(),
            "--freeze".into(),
            root.join("frozen.json").to_string_lossy().to_string(),
            "--repo-root".into(),
            root.to_string_lossy().to_string(),
            "--receipts".into(),
            root.join("research/receipts").to_string_lossy().to_string(),
            "--jail-selftest".into(),
            "/bin/true".into(),
            "--no-cap-selftest".into(),
        ];
        if let Some(stamp_path) = &stamp {
            args.push("--stamp".into());
            args.push(stamp_path.to_string_lossy().to_string());
        }
        let actual = run_argv("sealed_preflight", &args, &repo);
        let roots = vec![root.clone()];
        assert_rec(name, &actual, case, &roots);
        if let Some(stamp_path) = &stamp {
            let stamp_text = fs::read_to_string(stamp_path).unwrap();
            let normalized = normalize(&stamp_text, &roots);
            let stamp_doc = py_json::parse(&normalized, ParseOptions::relaxed()).unwrap();
            let expected_stamp = case.get("stamp_normalized").unwrap();
            assert_eq!(
                stamp_doc.dumps_canonical(true),
                expected_stamp.dumps_canonical(true),
                "preflight stamp normalized"
            );
        }
    }
    println!("CHECK sealed_preflight_parity: exact=true cases={n_cases} commit={expected_commit} stamp_exact=true");
}

#[test]
fn selftest_missing_server_refusals_parity() {
    let repo = repo_root();
    let fixture = fixture_root().join("selftests");
    let expected = read_json(&fixture.join("expected.json"));
    let td = TempDir::new("selftest");
    let missing = td.path.join("no-image");
    let roots = vec![td.path.clone()];
    for (bin, case, work) in [
        (
            "sealed_clean_fork_selftest",
            "fork_selftest_missing_server",
            "work-fork",
        ),
        (
            "sealed_clean_parallel_selftest",
            "parallel_selftest_missing_server",
            "work-parallel",
        ),
    ] {
        let args = vec![
            "--image-dir".to_string(),
            missing.to_string_lossy().to_string(),
            "--workdir".to_string(),
            td.path.join(work).to_string_lossy().to_string(),
        ];
        let actual = run_argv(bin, &args, &repo);
        assert_rec(case, &actual, expected.get(case).unwrap(), &roots);
    }
    println!("CHECK selftest_missing_server_refusals: exact=true n=2");
}

#[test]
fn sealed_perf_gate_candidate_refusals_and_functions_parity() {
    let repo = repo_root();
    let fixture = fixture_root().join("perf_gate");
    let expected = read_json(&fixture.join("expected.json"));
    let candidates = expected.get("candidates").and_then(J::as_obj).unwrap();
    let n_candidates = candidates.len();
    for (name, case) in candidates {
        let td = TempDir::new("perf");
        let candidate = fixture.join("candidates").join(format!("{name}.json"));
        let workdir = td.path.join("w");
        let out = td.path.join("report.json");
        let args = vec![
            "--root".to_string(),
            repo.to_string_lossy().to_string(),
            "run".to_string(),
            "--candidate".to_string(),
            candidate.to_string_lossy().to_string(),
            "--workdir".to_string(),
            workdir.to_string_lossy().to_string(),
            "--out".to_string(),
            out.to_string_lossy().to_string(),
        ];
        let actual = run_argv("sealed_perf_gate", &args, &repo);
        assert_rec(name, &actual, case, &[td.path.clone()]);
    }

    let functions = read_json(&fixture.join("functions_expected.json"));
    for (key, value) in functions.get("sign_test").and_then(J::as_obj).unwrap() {
        let mut parts = key.split(',');
        let positive: i64 = parts.next().unwrap().parse().unwrap();
        let negative: i64 = parts.next().unwrap().parse().unwrap();
        let (p, n) = gate::sign_test_p_value(positive, negative);
        assert_eq!(n, jint(value, "n"), "sign_test n {key}");
        let want_p = value.get("p").and_then(J::as_f64).unwrap();
        assert!((p - want_p).abs() < 1e-12, "sign_test p {key}: {p} vs {want_p}");
    }
    for (key, value) in functions.get("median").and_then(J::as_obj).unwrap() {
        let values: Vec<f64> = key.split(',').map(|v| v.parse().unwrap()).collect();
        let actual = gate::median_of(&values).unwrap();
        let want = value.as_f64().unwrap();
        assert!((actual - want).abs() < 1e-12, "median {key}: {actual} vs {want}");
    }
    for (label, want) in functions.get("field_errors").and_then(J::as_obj).unwrap() {
        let expected_error = want
            .as_str()
            .unwrap_or("")
            .strip_prefix("GateError:")
            .unwrap_or_else(|| want.as_str().unwrap())
            .to_string();
        let actual = match label.as_str() {
            "field_pass_invalid" => gate::field("bogus", "", J::Null, "", J::Obj(Vec::new())),
            "field_no_claim_empty_reason" => gate::field("no-claim", "", J::Null, "", J::Obj(Vec::new())),
            "field_no_claim_with_claim" => gate::field(
                "no-claim",
                "not significant",
                J::obj([("speedup", J::Float(1.1))]),
                "",
                J::Obj(Vec::new()),
            ),
            other => panic!("unknown field error case {other}"),
        };
        assert_eq!(actual.unwrap_err(), expected_error, "field error {label}");
    }
    let expected_decisions = functions.get("decide").and_then(J::as_obj).unwrap();
    for (label, entry) in expected_decisions {
        let mut fields: Vec<(String, J)> = Vec::new();
        let removed = match label.as_str() {
            "missing_one" => Some("peak_memory_measured"),
            _ => None,
        };
        for name in gate::REQUIRED_FIELDS {
            if removed == Some(name) {
                continue;
            }
            let value = if name == "certificate_validity_independently_checked"
                && label == "failed_one"
            {
                gate::field("fail", "tampered", J::Null, "", J::Obj(Vec::new())).unwrap()
            } else if name == "improvement_statistically_supported"
                && label == "no_claim_ok"
            {
                gate::field("no-claim", "not significant", J::Null, "", J::Obj(Vec::new())).unwrap()
            } else if name == "peak_memory_measured" && label == "no_claim_wrong_field" {
                gate::field("no-claim", "not significant", J::Null, "", J::Obj(Vec::new())).unwrap()
            } else {
                gate::field("pass", "", J::Null, "", J::Obj(Vec::new())).unwrap()
            };
            fields.push((name.to_string(), value));
        }
        let extras = if label == "extra_failed" {
            vec![J::obj([("name", J::str("x")), ("ok", J::Bool(false))])]
        } else {
            Vec::new()
        };
        let decision = gate::decide(&fields, &extras);
        let want = entry.get("decision").unwrap();
        assert_eq!(
            decision.dumps_canonical(true),
            want.dumps_canonical(true),
            "decide {label}"
        );
    }
    let cert = fs::read_to_string(repo.join("research/fixtures/native-arith/montmul_n4.cert")).unwrap();
    let tampered = gate::tamper_resealed_certificate(&cert).unwrap();
    assert_eq!(
        sha256::hex(tampered.as_bytes()),
        jstr(&functions, "tamper_cert_sha256")
    );
    println!("CHECK sealed_perf_gate_parity: exact=true candidate_refusals={n_candidates} decide_cases={} tamper_cert_sha256={}", expected_decisions.len(), sha256::hex(tampered.as_bytes()));
}

fn compare_redteam_fixture(bin: &str, fixture_name: &str, exceptions: &[(&str, &str)]) {
    let repo = repo_root();
    let fixture = fixture_root().join("redteam").join(fixture_name);
    let expected = read_json(&fixture);
    let args = vec!["--json".to_string()];
    let actual = run_argv(bin, &args, &repo);
    assert_eq!(actual.0, 0, "{bin} --json rc; stderr={}", String::from_utf8_lossy(&actual.2));
    assert!(actual.2.is_empty(), "{bin} --json stderr not empty");
    let actual_doc = py_json::parse(
        &String::from_utf8_lossy(&actual.1),
        ParseOptions::relaxed(),
    )
    .unwrap();
    for key in [
        "schema",
        "task",
        "title",
        "scope",
        "network",
        "deterministic",
        "repository_state_modified",
        "all_refused",
        "all_categories_covered",
        "category_order",
        "counts",
    ] {
        assert_eq!(
            actual_doc.get(key).map(|v| v.dumps_canonical(true)),
            expected.get(key).map(|v| v.dumps_canonical(true)),
            "{bin} top field {key}"
        );
    }
    assert_eq!(actual_doc.get("all_refused").and_then(J::as_bool), Some(true));
    let expected_attacks = expected.get("attacks").and_then(J::as_arr).unwrap();
    let actual_attacks = actual_doc.get("attacks").and_then(J::as_arr).unwrap();
    assert_eq!(actual_attacks.len(), expected_attacks.len(), "{bin} attack count");
    let mut excerpt_exact = 0usize;
    let mut excerpt_documented = 0usize;
    let mut outcome_exact = 0usize;
    for (want, got) in expected_attacks.iter().zip(actual_attacks.iter()) {
        let id = jstr(want, "id");
        for key in [
            "id",
            "category",
            "target",
            "attack",
            "expected_refusal",
            "refused",
            "actual_rc",
            "actual_outcome",
        ] {
            assert_eq!(
                got.get(key).map(|v| v.dumps_canonical(true)),
                want.get(key).map(|v| v.dumps_canonical(true)),
                "{bin} attacker {id} field {key}"
            );
        }
        let want_excerpt = jstr(want, "evidence_excerpt");
        let got_excerpt = jstr(got, "evidence_excerpt");
        assert_eq!(
            jstr(got, "evidence_sha256"),
            sha256::hex(got_excerpt.as_bytes()),
            "{bin} {id} evidence_sha256"
        );
        if let Some((_, token)) = exceptions.iter().find(|(name, _)| *name == id) {
            assert_ne!(got_excerpt, want_excerpt, "{bin} {id} documented excerpt difference");
            assert!(
                got_excerpt.contains(token),
                "{bin} {id} excerpt missing {token}: {got_excerpt}"
            );
            excerpt_documented += 1;
        } else {
            assert_eq!(got_excerpt, want_excerpt, "{bin} {id} evidence_excerpt");
            excerpt_exact += 1;
        }
        if got.get("actual_outcome").map(|v| v.dumps_canonical(true))
            == want.get("actual_outcome").map(|v| v.dumps_canonical(true))
        {
            outcome_exact += 1;
        }
        let want_command = jstr(want, "command");
        let got_command = jstr(got, "command");
        assert_ne!(got_command, want_command, "{bin} {id} command should be native");
        assert!(
            !got_command.contains("python3"),
            "{bin} {id} command names Python: {got_command}"
        );
    }

    // deterministic across repeated runs
    let again = run_argv(bin, &args, &repo);
    assert_eq!(again.0, 0);
    assert_eq!(again.1, actual.1, "{bin} repeated run stdout differs");
    println!(
        "CHECK {bin}_parity: counts_exact=true attacks={} outcome_exact={outcome_exact} excerpt_exact={excerpt_exact} excerpt_documented={excerpt_documented} deterministic_rerun=true committed_reports_unchanged=true",
        actual_attacks.len()
    );
}

#[test]
fn redteam_corpus_and_pipeline_parity() {
    let repo = repo_root();
    let reports = [
        "research/axis-a/redteam-permanent-corpus.json",
        "research/axis-a/redteam-permanent-corpus.md",
        "research/axis-a/redteam-pipeline.json",
        "research/axis-a/redteam-pipeline.md",
    ];
    let before: Vec<String> = reports
        .iter()
        .map(|rel| sha256::hex_file(&repo.join(rel)).unwrap())
        .collect();

    compare_redteam_fixture(
        "redteam_corpus",
        "redteam_corpus.python.json",
        &[("rx-cap-memory-exhaustion", "MemoryError")],
    );
    compare_redteam_fixture(
        "redteam_pipeline",
        "redteam_pipeline.python.json",
        &[("ch-malicious-extra-argument", "unrecognized arguments")],
    );

    for bin in ["redteam_corpus", "redteam_pipeline"] {
        let conflict = run_argv(
            bin,
            &["--write".to_string(), "--check".to_string()],
            &repo,
        );
        assert_eq!(conflict.0, 2, "{bin} --write --check rc");
        assert!(
            String::from_utf8_lossy(&conflict.2).contains("mutually exclusive"),
            "{bin} --write --check stderr"
        );
        let unknown = run_argv(bin, &["--bogus-option".to_string()], &repo);
        assert_eq!(unknown.0, 2, "{bin} unknown arg rc");
    }

    let after: Vec<String> = reports
        .iter()
        .map(|rel| sha256::hex_file(&repo.join(rel)).unwrap())
        .collect();
    assert_eq!(before, after, "committed red-team reports must not change");
}

#[test]
fn fixtures_are_small_and_python_free() {
    let root = fixture_root();
    let mut files = 0usize;
    let mut total = 0u64;
    let mut max_bytes = 0u64;
    let summary_path = root.join("fixture_summary.json");
    fn walk(
        dir: &Path,
        files: &mut usize,
        total: &mut u64,
        max_bytes: &mut u64,
        skip: &Path,
    ) {
        for entry in fs::read_dir(dir).unwrap() {
            let entry = entry.unwrap();
            let path = entry.path();
            if path.is_dir() {
                walk(&path, files, total, max_bytes, skip);
            } else if path.is_file() {
                if path == skip {
                    continue;
                }
                let meta = fs::metadata(&path).unwrap();
                *files += 1;
                *total += meta.len();
                *max_bytes = (*max_bytes).max(meta.len());
                let name = path.file_name().unwrap().to_string_lossy();
                assert!(!name.ends_with(".py") && !name.ends_with(".pyc"), "python fixture {name}");
                assert!(meta.len() < 8_388_608, "fixture too large: {}", path.display());
            }
        }
    }
    walk(&root, &mut files, &mut total, &mut max_bytes, &summary_path);
    assert!(files > 0);
    let summary = read_json(&root.join("fixture_summary.json"));
    assert_eq!(jint(&summary, "files") as usize, files);
    assert_eq!(jint(&summary, "total_bytes") as u64, total);
    assert_eq!(jint(&summary, "max_bytes") as u64, max_bytes);
    assert_eq!(jint(&summary, "over_limit"), 0);
    assert_eq!(jint(&summary, "py_files"), 0);
    println!("CHECK fixtures_summary: files={files} total_bytes={total} max_bytes={max_bytes} limit_bytes=8388608 over_limit=0 py_files=0");
}

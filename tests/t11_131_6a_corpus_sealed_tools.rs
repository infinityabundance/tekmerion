//! T11.131.6a integration tests: native Rust ports of the corpus, sealed
//! evaluation, template and variant tooling. Fixtures under
//! `tests/fixtures/t11_131_6a/` were recorded from the Python prototypes while
//! they still existed; these tests invoke only native Rust code/binaries and
//! run without a Python runtime. No real spent/void/network/proof action is
//! performed: write-mode sealed tests operate on temporary copies of compact
//! committed fixtures.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::atomic::{AtomicU64, Ordering};

use tekmerion::tools::json;
use tekmerion::tools::measurement_util::PValue;
use tekmerion::tools::sha256;

static COUNTER: AtomicU64 = AtomicU64::new(0);

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn fixtures() -> PathBuf {
    repo_root().join("tests/fixtures/t11_131_6a")
}

fn temp_dir(tag: &str) -> PathBuf {
    let path = std::env::temp_dir().join(format!(
        "tekmerion-t11-131-6a-{tag}-{}-{}",
        std::process::id(),
        COUNTER.fetch_add(1, Ordering::SeqCst)
    ));
    let _ = fs::remove_dir_all(&path);
    fs::create_dir_all(&path).unwrap();
    path
}

fn copy_dir(source: &Path, destination: &Path) {
    fs::create_dir_all(destination).unwrap();
    for entry in fs::read_dir(source).unwrap_or_else(|e| panic!("read {}: {e}", source.display())) {
        let entry = entry.unwrap();
        let target = destination.join(entry.file_name());
        if entry.path().is_dir() {
            copy_dir(&entry.path(), &target);
        } else {
            fs::copy(entry.path(), &target).unwrap();
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                let mode = fs::metadata(&target).unwrap().permissions().mode();
                if mode & 0o111 != 0 {
                    let mut permissions = fs::metadata(&target).unwrap().permissions();
                    permissions.set_mode(mode | 0o755);
                    fs::set_permissions(&target, permissions).unwrap();
                }
            }
        }
    }
}

fn run_bin(bin: &str, args: &[&str], env_root: Option<&Path>) -> Output {
    let mut command = Command::new(bin);
    command.args(args).current_dir(repo_root());
    if let Some(root) = env_root {
        command.env("TEKMERION_REPO_ROOT", root);
    } else {
        command.env_remove("TEKMERION_REPO_ROOT");
    }
    command
        .output()
        .unwrap_or_else(|error| panic!("running {bin}: {error}"))
}

fn stdout(output: &Output) -> String {
    String::from_utf8_lossy(&output.stdout).into_owned()
}

fn stderr(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

fn fixture_text(rel: &str) -> String {
    let path = fixtures().join(rel);
    fs::read_to_string(&path).unwrap_or_else(|e| panic!("fixture {}: {e}", path.display()))
}

fn fixture_bytes(rel: &str) -> Vec<u8> {
    let path = fixtures().join(rel);
    fs::read(&path).unwrap_or_else(|e| panic!("fixture {}: {e}", path.display()))
}

fn fixture_pv(rel: &str) -> PValue {
    let bytes = fixture_bytes(rel);
    let doc = json::parse_exact(&bytes).unwrap_or_else(|e| panic!("fixture JSON {rel}: {e}"));
    PValue::from_json(&doc)
}

fn pv_at<'a>(value: &'a PValue, dotted: &str) -> Option<&'a PValue> {
    let mut current = value;
    for part in dotted.split('.') {
        current = current.get(part)?;
    }
    Some(current)
}

fn collect_rel_files(dir: &Path, base: &Path, out: &mut Vec<String>) {
    for entry in fs::read_dir(dir).unwrap_or_else(|e| panic!("read {}: {e}", dir.display())) {
        let entry = entry.unwrap();
        let path = entry.path();
        if path.is_dir() {
            collect_rel_files(&path, base, out);
        } else {
            let rel = path.strip_prefix(base).unwrap();
            out.push(rel.to_string_lossy().replace('\\', "/"));
        }
    }
}

fn attempt2_fixture_path(fixture_dir: &Path, fixture_path: &str) -> PathBuf {
    let (_, suffix) = fixture_path
        .split_once("attempt2_prereg/")
        .unwrap_or_else(|| panic!("fixture_path is not under attempt2_prereg: {fixture_path}"));
    fixture_dir.join(suffix)
}

fn validate_attempt2_pinned_inputs(
    fixture_dir: &Path,
    manifest: &PValue,
) -> Result<Vec<String>, String> {
    let mut root_files: Vec<String> = Vec::new();
    let live = manifest
        .get("hashed_live_inputs")
        .and_then(PValue::as_arr)
        .ok_or_else(|| "manifest lacks hashed_live_inputs".to_string())?;
    for entry in live {
        let path = entry.get_str("path").unwrap_or("");
        let expected = entry.get_str("sha256").unwrap_or("");
        let fixture_path = entry.get_str("fixture_path").unwrap_or("");
        if path.is_empty() || expected.len() != 64 || fixture_path.is_empty() {
            return Err(format!("malformed hashed_live_inputs entry for {path:?}"));
        }
        let actual_path = attempt2_fixture_path(fixture_dir, fixture_path);
        let bytes = fs::read(&actual_path)
            .map_err(|e| format!("pinned live input {}: {e}", actual_path.display()))?;
        let actual = sha256::hex(&bytes);
        if actual != expected {
            return Err(format!(
                "pinned live input drift {path}: expected={expected} actual={actual}"
            ));
        }
        root_files.push(path.to_string());
    }
    let committed = manifest
        .get("hashed_committed_inputs")
        .and_then(PValue::as_arr)
        .ok_or_else(|| "manifest lacks hashed_committed_inputs".to_string())?;
    for entry in committed {
        let path = entry.get_str("path").unwrap_or("");
        let expected = entry.get_str("sha256").unwrap_or("");
        if path.is_empty() || expected.len() != 64 {
            return Err(format!(
                "malformed hashed_committed_inputs entry for {path:?}"
            ));
        }
        let actual_path = fixture_dir.join("root").join(path);
        let bytes = fs::read(&actual_path)
            .map_err(|e| format!("pinned committed input {}: {e}", actual_path.display()))?;
        let actual = sha256::hex(&bytes);
        if actual != expected {
            return Err(format!(
                "pinned committed input drift {path}: expected={expected} actual={actual}"
            ));
        }
        root_files.push(path.to_string());
    }
    let sources = manifest
        .get("recorded_source_inputs")
        .and_then(PValue::as_arr)
        .ok_or_else(|| "manifest lacks recorded_source_inputs".to_string())?;
    for entry in sources {
        let path = entry.get_str("path").unwrap_or("");
        let expected = entry.get_str("sha256").unwrap_or("");
        let fixture_path = entry.get_str("fixture_path").unwrap_or("");
        if path.is_empty() || expected.len() != 64 || fixture_path.is_empty() {
            return Err(format!(
                "malformed recorded_source_inputs entry for {path:?}"
            ));
        }
        let actual_path = attempt2_fixture_path(fixture_dir, fixture_path);
        let bytes = fs::read(&actual_path)
            .map_err(|e| format!("pinned source input {}: {e}", actual_path.display()))?;
        let actual = sha256::hex(&bytes);
        if actual != expected {
            return Err(format!(
                "pinned source input drift {path}: expected={expected} actual={actual}"
            ));
        }
        if let Some((_, suffix)) = fixture_path.split_once("attempt2_prereg/root/") {
            root_files.push(suffix.to_string());
        }
    }
    root_files.sort();
    let mut actual_files = Vec::new();
    collect_rel_files(
        &fixture_dir.join("root"),
        &fixture_dir.join("root"),
        &mut actual_files,
    );
    actual_files.sort();
    if root_files != actual_files {
        return Err(format!(
            "pinned manifest root file set differs from fixture: manifest={root_files:?} fixture={actual_files:?}"
        ));
    }
    Ok(root_files)
}

fn attempt2_expected_text(fixture_root: &Path) -> String {
    let raw_expected = fixture_text("sealed/attempt2_prereg/expected.json");
    let root_marker = "\"harness_repo_root\": \"";
    let recorded_root_start = raw_expected
        .find(root_marker)
        .map(|i| i + root_marker.len())
        .expect("expected.json has harness_repo_root");
    let recorded_root_end = recorded_root_start
        + raw_expected[recorded_root_start..]
            .find('"')
            .expect("harness_repo_root value is closed");
    let recorded_root = &raw_expected[recorded_root_start..recorded_root_end];
    let recorded_workspace = recorded_root
        .strip_suffix("/tests/fixtures/t11_131_6a/sealed/attempt2_prereg/root")
        .expect("recorded harness_repo_root points at the fixture root");
    raw_expected
        .replace(recorded_root, &fixture_root.to_string_lossy())
        .replace(recorded_workspace, &fixture_root.to_string_lossy())
}

fn assert_bytes_eq(actual: &Path, expected: &Path) {
    let got = fs::read(actual).unwrap_or_else(|e| panic!("read {}: {e}", actual.display()));
    let want = fs::read(expected).unwrap_or_else(|e| panic!("read {}: {e}", expected.display()));
    assert_eq!(
        sha256::hex(&got),
        sha256::hex(&want),
        "file bytes differ: {} vs {}",
        actual.display(),
        expected.display()
    );
    assert_eq!(got, want, "{} != {}", actual.display(), expected.display());
}

// ---------------------------------------------------------------------------
// Dev corpus generators
// ---------------------------------------------------------------------------

#[test]
fn dev_corpus_loop_select_widths_check_and_refusals() {
    let tmp = temp_dir("loop-select");
    let out_dir = tmp.join("out");
    let output = run_bin(
        env!("CARGO_BIN_EXE_dev_corpus_ct_loop_gen_loop_select"),
        &["--width", "7", "--out-dir", out_dir.to_str().unwrap()],
        None,
    );
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    assert_bytes_eq(
        &out_dir.join("bignum_loop_select_dev_n7.S"),
        &fixtures().join("dev_corpus/loop_select/bignum_loop_select_dev_n7.S"),
    );
    assert_bytes_eq(
        &out_dir.join("query_loop_select_n7.txt"),
        &fixtures().join("dev_corpus/loop_select/query_loop_select_n7.txt"),
    );

    let check = run_bin(
        env!("CARGO_BIN_EXE_dev_corpus_ct_loop_gen_loop_select"),
        &[
            "--width",
            "7",
            "--out-dir",
            out_dir.to_str().unwrap(),
            "--check",
        ],
        None,
    );
    assert_eq!(check.status.code(), Some(0), "{}", stderr(&check));
    assert!(stdout(&check).contains("check: bignum_loop_select_dev_n7.S"));

    // Drift is refused by --check.
    fs::write(out_dir.join("query_loop_select_n7.txt"), "drift\n").unwrap();
    let drift = run_bin(
        env!("CARGO_BIN_EXE_dev_corpus_ct_loop_gen_loop_select"),
        &[
            "--width",
            "7",
            "--out-dir",
            out_dir.to_str().unwrap(),
            "--check",
        ],
        None,
    );
    assert_eq!(drift.status.code(), Some(1));

    let bad_width = run_bin(
        env!("CARGO_BIN_EXE_dev_corpus_ct_loop_gen_loop_select"),
        &["--width", "0"],
        None,
    );
    assert_eq!(bad_width.status.code(), Some(1));
    let bad_arg = run_bin(
        env!("CARGO_BIN_EXE_dev_corpus_ct_loop_gen_loop_select"),
        &["--novel"],
        None,
    );
    assert_eq!(bad_arg.status.code(), Some(2));
    let _ = fs::remove_dir_all(&tmp);
}

#[test]
fn dev_corpus_mont_help_widths_generate_check_and_drift() {
    let tmp = temp_dir("help-widths");
    let out = tmp.join("mont_help_widths.ml");
    let generate = run_bin(
        env!("CARGO_BIN_EXE_dev_corpus_mont_gen_mont_help_widths"),
        &["--out", out.to_str().unwrap()],
        None,
    );
    assert_eq!(generate.status.code(), Some(0), "{}", stderr(&generate));
    assert_bytes_eq(
        &out,
        &fixtures().join("dev_corpus/mont_help_widths/mont_help_widths.ml"),
    );
    let check = run_bin(
        env!("CARGO_BIN_EXE_dev_corpus_mont_gen_mont_help_widths"),
        &[
            "--out",
            fixtures()
                .join("dev_corpus/mont_help_widths/mont_help_widths.ml")
                .to_str()
                .unwrap(),
            "--check",
        ],
        None,
    );
    assert_eq!(check.status.code(), Some(0), "{}", stderr(&check));
    assert!(stdout(&check).contains("gen_mont_help_widths: OK"));
    fs::write(&out, "drift\n").unwrap();
    let drift = run_bin(
        env!("CARGO_BIN_EXE_dev_corpus_mont_gen_mont_help_widths"),
        &["--out", out.to_str().unwrap(), "--check"],
        None,
    );
    assert_eq!(drift.status.code(), Some(1));
    assert!(stderr(&drift).contains("DRIFT"));
    let missing = run_bin(
        env!("CARGO_BIN_EXE_dev_corpus_mont_gen_mont_help_widths"),
        &["--out", tmp.join("missing.ml").to_str().unwrap(), "--check"],
        None,
    );
    assert_eq!(missing.status.code(), Some(1));
    assert!(stderr(&missing).contains("MISSING"));
    let _ = fs::remove_dir_all(&tmp);
}

#[test]
fn dev_corpus_mont_help_image_modes_and_refusals() {
    let tmp = temp_dir("help-image");
    let gen_out = tmp.join("gen.ml");
    let gen = run_bin(
        env!("CARGO_BIN_EXE_dev_corpus_mont_gen_mont_help_image"),
        &["gen", "--out", gen_out.to_str().unwrap()],
        None,
    );
    assert_eq!(gen.status.code(), Some(0), "{}", stderr(&gen));
    assert_bytes_eq(
        &gen_out,
        &fixtures().join("dev_corpus/mont_help_image/gen.ml"),
    );

    let check_out = tmp.join("check.ml");
    let check = run_bin(
        env!("CARGO_BIN_EXE_dev_corpus_mont_gen_mont_help_image"),
        &["check", "--out", check_out.to_str().unwrap()],
        None,
    );
    assert_eq!(check.status.code(), Some(0), "{}", stderr(&check));
    assert_bytes_eq(
        &check_out,
        &fixtures().join("dev_corpus/mont_help_image/check.ml"),
    );

    let loader_out = tmp.join("loader.ml");
    let sha = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";
    let loader = run_bin(
        env!("CARGO_BIN_EXE_dev_corpus_mont_gen_mont_help_image"),
        &[
            "loader",
            "--out",
            loader_out.to_str().unwrap(),
            "--image",
            "/tmp/img.bin",
            "--sha256",
            sha,
        ],
        None,
    );
    assert_eq!(loader.status.code(), Some(0), "{}", stderr(&loader));
    assert_bytes_eq(
        &loader_out,
        &fixtures().join("dev_corpus/mont_help_image/loader.ml"),
    );

    // --check accepts identical expected file.
    let check_mode = run_bin(
        env!("CARGO_BIN_EXE_dev_corpus_mont_gen_mont_help_image"),
        &[
            "gen",
            "--out",
            gen_out.to_str().unwrap(),
            "--check",
            "--expected",
            fixtures()
                .join("dev_corpus/mont_help_image/gen.ml")
                .to_str()
                .unwrap(),
        ],
        None,
    );
    assert_eq!(check_mode.status.code(), Some(0), "{}", stderr(&check_mode));

    // Bad loader inputs are refused.
    let bad_sha = run_bin(
        env!("CARGO_BIN_EXE_dev_corpus_mont_gen_mont_help_image"),
        &[
            "loader",
            "--out",
            loader_out.to_str().unwrap(),
            "--image",
            "/tmp/img.bin",
            "--sha256",
            "nothex",
        ],
        None,
    );
    assert_eq!(bad_sha.status.code(), Some(1));
    let relative_image = run_bin(
        env!("CARGO_BIN_EXE_dev_corpus_mont_gen_mont_help_image"),
        &[
            "loader",
            "--out",
            loader_out.to_str().unwrap(),
            "--image",
            "img.bin",
            "--sha256",
            sha,
        ],
        None,
    );
    assert_eq!(relative_image.status.code(), Some(1));
    let bad_mode = run_bin(
        env!("CARGO_BIN_EXE_dev_corpus_mont_gen_mont_help_image"),
        &["other", "--out", gen_out.to_str().unwrap()],
        None,
    );
    assert_eq!(bad_mode.status.code(), Some(2));
    let _ = fs::remove_dir_all(&tmp);
}

// ---------------------------------------------------------------------------
// tools/answer_self_containment.py
// ---------------------------------------------------------------------------

#[test]
fn answer_self_containment_check_write_and_refusal() {
    let tmp = temp_dir("answer-self-containment");
    let root = tmp.join("root");
    copy_dir(&fixtures().join("answer_self_containment/root"), &root);
    let check = run_bin(
        env!("CARGO_BIN_EXE_answer_self_containment"),
        &["--root", root.to_str().unwrap(), "--check"],
        None,
    );
    assert_eq!(check.status.code(), Some(0), "{}", stderr(&check));
    assert_eq!(
        stdout(&check),
        fixture_text("answer_self_containment/check_stdout.txt")
    );

    // Default mode reports unbound identifiers and exits non-zero.
    let default = run_bin(
        env!("CARGO_BIN_EXE_answer_self_containment"),
        &["--root", root.to_str().unwrap()],
        None,
    );
    assert_eq!(default.status.code(), Some(1));
    assert!(stdout(&default).contains("unbound MYSTERY"));
    assert!(stdout(&default).contains("distinct_unbound=3"));

    // --write regenerates the report files byte-identically.
    fs::remove_file(root.join("research/axis-a/answer-self-containment.json")).unwrap();
    fs::remove_file(root.join("research/axis-a/answer-self-containment.md")).unwrap();
    let write = run_bin(
        env!("CARGO_BIN_EXE_answer_self_containment"),
        &["--root", root.to_str().unwrap(), "--write"],
        None,
    );
    assert_eq!(write.status.code(), Some(0), "{}", stderr(&write));
    assert_eq!(
        stdout(&write).trim_end(),
        fixture_text("answer_self_containment/write_stdout.txt").trim_end()
    );
    assert_bytes_eq(
        &root.join("research/axis-a/answer-self-containment.json"),
        &fixtures().join("answer_self_containment/expected.json"),
    );
    assert_bytes_eq(
        &root.join("research/axis-a/answer-self-containment.md"),
        &fixtures().join("answer_self_containment/expected.md"),
    );

    // Missing root is refused.
    let missing = run_bin(
        env!("CARGO_BIN_EXE_answer_self_containment"),
        &["--root", tmp.join("missing").to_str().unwrap()],
        None,
    );
    assert_ne!(missing.status.code(), Some(0));
    let _ = fs::remove_dir_all(&tmp);
}

// ---------------------------------------------------------------------------
// tools/answer_version.py
// ---------------------------------------------------------------------------

#[test]
fn answer_version_dry_run_write_and_duplicate_refusal() {
    let dir = fixtures().join("answer_version");
    let old_cert = dir.join("old.cert");
    let new_answer = dir.join("new.answer");
    let variants = dir.join("variants.json");
    let transcript = dir.join("transcript.txt");
    let adjudication = dir.join("adjudication.json");
    let old_digest = "2c73beaa77f0f95a4b785cd7e2e75ec31532ea091f7548d1c684d2171aa8687b";
    let object = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
    let tmp = temp_dir("answer-version");
    let out = tmp.join("out.json");

    let base_args = |extra: &[&str]| -> Vec<String> {
        let mut args: Vec<String> = vec![
            "--task".into(),
            "arm.foo.THEOREM_CORRECT".into(),
            "--old-digest".into(),
            old_digest.into(),
            "--old-certificate".into(),
            old_cert.to_string_lossy().into_owned(),
            "--new-answer".into(),
            new_answer.to_string_lossy().into_owned(),
            "--expected-object".into(),
            object.into(),
            "--experiment-id".into(),
            "exp1".into(),
            "--variants".into(),
            variants.to_string_lossy().into_owned(),
            "--out".into(),
            out.to_string_lossy().into_owned(),
        ];
        args.extend(extra.iter().map(|s| s.to_string()));
        args
    };
    let run = |extra: &[&str]| -> Output {
        let args = base_args(extra);
        Command::new(env!("CARGO_BIN_EXE_answer_version"))
            .args(&args)
            .current_dir(repo_root())
            .output()
            .expect("run answer_version")
    };

    let dry = run(&["--transcript", transcript.to_str().unwrap(), "--dry-run"]);
    assert_eq!(dry.status.code(), Some(0), "{}", stderr(&dry));
    assert_eq!(
        stdout(&dry),
        fixture_text("answer_version/dry_run_stdout.txt")
    );
    assert_eq!(
        stderr(&dry),
        fixture_text("answer_version/dry_run_stderr.txt")
    );
    assert!(!out.exists());

    let write = run(&["--adjudication-record", adjudication.to_str().unwrap()]);
    assert_eq!(write.status.code(), Some(0), "{}", stderr(&write));
    assert_bytes_eq(&out, &dir.join("out.json"));
    assert!(stdout(&write).contains("answer_version: wrote "));

    let duplicate = run(&["--adjudication-record", adjudication.to_str().unwrap()]);
    assert_eq!(duplicate.status.code(), Some(2));
    assert_eq!(
        stderr(&duplicate),
        fixture_text("answer_version/duplicate_stderr.txt")
    );

    // Invalid digest is refused without writing.
    let bad_args = vec![
        "--task",
        "arm.foo.THEOREM_CORRECT",
        "--old-digest",
        "short",
        "--old-certificate",
        old_cert.to_str().unwrap(),
        "--new-answer",
        new_answer.to_str().unwrap(),
        "--expected-object",
        object,
        "--experiment-id",
        "exp1",
        "--variants",
        variants.to_str().unwrap(),
        "--adjudication-record",
        adjudication.to_str().unwrap(),
        "--out",
        out.to_str().unwrap(),
    ];
    let bad = Command::new(env!("CARGO_BIN_EXE_answer_version"))
        .args(&bad_args)
        .current_dir(repo_root())
        .output()
        .expect("run answer_version");
    assert_eq!(bad.status.code(), Some(2));
    assert!(stderr(&bad).contains("REFUSED"));
    let no_evidence = run(&[]);
    assert_eq!(no_evidence.status.code(), Some(2));
    assert!(stderr(&no_evidence).contains("no adjudication evidence"));
    let _ = fs::remove_dir_all(&tmp);
}

// ---------------------------------------------------------------------------
// tools/validate_barrier_manifest.py
// ---------------------------------------------------------------------------

#[test]
fn validate_barrier_manifest_matches_recorded_cases() {
    let dir = fixtures().join("barrier_manifest");
    for case in ["valid", "overlap", "unknown", "relative", "empty", "type"] {
        for nul in [false, true] {
            let tag = if nul {
                format!("{case}_nul")
            } else {
                case.to_string()
            };
            let manifest = dir.join(format!("{case}.json"));
            let mut args: Vec<&str> = Vec::new();
            if nul {
                args.push("--nul");
            }
            let manifest_str = manifest.to_string_lossy().into_owned();
            args.push(&manifest_str);
            let output = run_bin(env!("CARGO_BIN_EXE_validate_barrier_manifest"), &args, None);
            let expected_rc: i32 = fixture_text(&format!("barrier_manifest/{tag}.out.rc"))
                .trim()
                .parse()
                .unwrap();
            assert_eq!(output.status.code(), Some(expected_rc), "case {tag}");
            let got_out = output.stdout;
            let got_err = output.stderr;
            let want_out = fixture_bytes(&format!("barrier_manifest/{tag}.out"));
            let want_err = fixture_bytes(&format!("barrier_manifest/{tag}.out.err"));
            assert_eq!(got_out, want_out, "stdout case {tag}");
            assert_eq!(got_err, want_err, "stderr case {tag}");
        }
    }
    let usage = run_bin(env!("CARGO_BIN_EXE_validate_barrier_manifest"), &[], None);
    assert_eq!(usage.status.code(), Some(2));
    assert!(stderr(&usage).contains("usage:"));
}

// ---------------------------------------------------------------------------
// tools/arm_registry_coverage.py
// ---------------------------------------------------------------------------

#[test]
fn arm_registry_coverage_json_markdown_and_stdout_parity() {
    let tmp = temp_dir("arm-registry");
    let json_out = tmp.join("coverage.json");
    let md_out = tmp.join("coverage.md");
    let output = run_bin(
        env!("CARGO_BIN_EXE_arm_registry_coverage"),
        &[
            "--json",
            json_out.to_str().unwrap(),
            "--md",
            md_out.to_str().unwrap(),
        ],
        None,
    );
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    assert_bytes_eq(
        &json_out,
        &fixtures().join("arm_registry_coverage/expected.json"),
    );
    assert_bytes_eq(
        &md_out,
        &fixtures().join("arm_registry_coverage/expected.md"),
    );
    let normalized = stdout(&output)
        .replace(json_out.to_str().unwrap(), "PATH.json")
        .replace(md_out.to_str().unwrap(), "PATH.md");
    assert_eq!(
        normalized,
        fixture_text("arm_registry_coverage/expected_stdout_norm.txt")
    );
    let bad = run_bin(
        env!("CARGO_BIN_EXE_arm_registry_coverage"),
        &["--novel"],
        None,
    );
    assert_eq!(bad.status.code(), Some(2));
    let _ = fs::remove_dir_all(&tmp);
}

// ---------------------------------------------------------------------------
// tools/emission_census.py
// ---------------------------------------------------------------------------

#[test]
fn emission_census_fixture_write_and_refusals() {
    let tmp = temp_dir("emission-census");
    let root = tmp.join("root");
    copy_dir(&fixtures().join("emission_census/root"), &root);
    let out = root.join("existing/census.csv");
    let args_owned = vec![
        "--task".to_string(),
        "arm.demo.T1_CORRECT".to_string(),
        "--task".to_string(),
        "x86.demo.T2_CORRECT".to_string(),
        "--compiler-revision".to_string(),
        "testrev".to_string(),
        "--audit".to_string(),
        root.join("audit.json").to_string_lossy().into_owned(),
        "--out".to_string(),
        out.to_string_lossy().into_owned(),
        "--spent-manifest".to_string(),
        root.join("spent.json").to_string_lossy().into_owned(),
        "--observations".to_string(),
        root.join("observations").to_string_lossy().into_owned(),
        "--artifact-bindings".to_string(),
        root.join("bindings.csv").to_string_lossy().into_owned(),
        "--problems".to_string(),
        root.join("problems.json").to_string_lossy().into_owned(),
        "--sealed-queries".to_string(),
        root.join("sealed_queries").to_string_lossy().into_owned(),
    ];
    let args: Vec<&str> = args_owned.iter().map(String::as_str).collect();
    let output = run_bin(env!("CARGO_BIN_EXE_emission_census"), &args, Some(&root));
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    assert_bytes_eq(
        &out,
        &fixtures().join("emission_census/expected_census.csv"),
    );
    assert!(stdout(&output).contains("compiler_revision testrev"));

    let no_tasks = run_bin(env!("CARGO_BIN_EXE_emission_census"), &[], Some(&root));
    assert_eq!(no_tasks.status.code(), Some(2));
    let unknown = run_bin(
        env!("CARGO_BIN_EXE_emission_census"),
        &[
            "--task",
            "arm.unknown.UNKNOWN_CORRECT",
            "--compiler-revision",
            "testrev",
            "--audit",
            root.join("audit.json").to_str().unwrap(),
            "--out",
            out.to_str().unwrap(),
        ],
        Some(&root),
    );
    assert_eq!(unknown.status.code(), Some(1));
    assert!(stderr(&unknown).contains("audit has no row"));
    let _ = fs::remove_dir_all(&tmp);
}

// ---------------------------------------------------------------------------
// Sealed selectors
// ---------------------------------------------------------------------------

#[test]
fn select_reserve1_dry_run_parity_and_argument_refusal() {
    let output = run_bin(
        env!("CARGO_BIN_EXE_sealed_reserve1_select_reserve1"),
        &["--dry-run"],
        None,
    );
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    assert_eq!(
        stdout(&output),
        fixture_text("sealed/expected/select_reserve1/stdout.txt")
    );
    let bad = run_bin(
        env!("CARGO_BIN_EXE_sealed_reserve1_select_reserve1"),
        &["--novel"],
        None,
    );
    assert_eq!(bad.status.code(), Some(2));
}

#[test]
fn select_reserve2_fixture_success_and_real_refusal() {
    let tmp = temp_dir("select-reserve2");
    let fixture_root = fixtures().join("sealed/reserve2_select/root");
    let out = tmp.join("targets.json");
    let output = run_bin(
        env!("CARGO_BIN_EXE_sealed_reserve2_select_reserve2"),
        &["--write-targets", "--out", out.to_str().unwrap()],
        Some(&fixture_root),
    );
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    assert_bytes_eq(
        &out,
        &fixtures().join("sealed/reserve2_select/expected.json"),
    );
    assert!(stdout(&output).contains("targets_count 0"));
    assert!(stdout(&output)
        .contains("b4fa44495fe88e6ee0fb2517f8e755b32abb3411d19583e872713b6ec669a186"));

    // On the committed active reserve the preregistered in-scope ids are no
    // longer active: the selector refuses rather than silently accepting.
    let real = run_bin(
        env!("CARGO_BIN_EXE_sealed_reserve2_select_reserve2"),
        &[],
        None,
    );
    assert_eq!(real.status.code(), Some(1));
    assert!(stderr(&real).contains("selected task not in active reserve"));
    let _ = fs::remove_dir_all(&tmp);
}

// ---------------------------------------------------------------------------
// Sealed preregistration builders
// ---------------------------------------------------------------------------

#[test]
fn build_preregistration_reserve2_reserve3_hash_parity_and_refusal() {
    let r2 = run_bin(
        env!("CARGO_BIN_EXE_sealed_reserve2_build_preregistration"),
        &[],
        None,
    );
    assert_eq!(r2.status.code(), Some(0), "{}", stderr(&r2));
    assert_eq!(
        stdout(&r2),
        "preregistration_sha256 8fc35860a9f1e42775b56017592e8e75447bb905ed415ea3e7dd69a6bee97226\n"
    );
    let r3 = run_bin(
        env!("CARGO_BIN_EXE_sealed_reserve3_build_preregistration"),
        &[],
        None,
    );
    assert_eq!(r3.status.code(), Some(0), "{}", stderr(&r3));
    // The preregistration builders bind the live active/spent reserve state
    // and the live release engine binaries. T11.136.25/T11.139.40 moved the
    // active reserve (32→31) and spent map (8→9), and the T11.139.29
    // certificate-substitution refreeze rebuilt the release engine binaries,
    // so the live reserve2/reserve3 preregistration digests are 8fc35860… and
    // 8b0eed8b… respectively; historical receipts keep their original
    // digests.
    assert_eq!(
        stdout(&r3),
        "preregistration_sha256 8b0eed8bd59e1b9a5893f0144fbdffb8ac38716b3ef604c4c9afcee4bc919e89\n"
    );

    let tmp = temp_dir("prereg-missing");
    let missing = run_bin(
        env!("CARGO_BIN_EXE_sealed_reserve3_build_preregistration"),
        &[],
        Some(&tmp),
    );
    assert_eq!(missing.status.code(), Some(1));
    assert!(!stderr(&missing).is_empty());
    let bad_arg = run_bin(
        env!("CARGO_BIN_EXE_sealed_reserve3_build_preregistration"),
        &["--novel"],
        None,
    );
    assert_eq!(bad_arg.status.code(), Some(2));
    let _ = fs::remove_dir_all(&tmp);
}

#[test]
fn attempt2_build_preregistration_fixture_parity_and_real_refusal() {
    // Historical source digests are read from the fixture's committed
    // manifest, never from live repository source files; no Python file is
    // added and nothing is executed.
    let tmp = temp_dir("attempt2-prereg");
    let fixture_root = tmp.join("root");
    copy_dir(
        &fixtures().join("sealed/attempt2_prereg/root"),
        &fixture_root,
    );
    let source_manifest =
        fixture_root.join("research/sealed/reserve3/attempt2/preregistration-source-digests.json");
    let manifest_text = fs::read_to_string(&source_manifest).unwrap();
    for (payload, rel) in [
        (
            "sealed_clean_capture.py.dat",
            "tools/sealed_clean_capture.py",
        ),
        ("library_trust_guard.py.dat", "tools/library_trust_guard.py"),
    ] {
        let digest = sha256::hex(&fixture_bytes(&format!(
            "sealed/attempt2_prereg/tool_payloads/{payload}"
        )));
        assert!(
            manifest_text.contains(&digest),
            "manifest must record historical payload digest {digest} for {payload}"
        );
        assert!(manifest_text.contains(rel), "manifest must record {rel}");
    }
    // Later source edits cannot move the historical preregistration: arbitrary
    // live source paths are present but deliberately differ from the manifest.
    fs::create_dir_all(fixture_root.join("src/tools")).unwrap();
    for rel in [
        "src/tools/library_trust_guard.rs",
        "src/tools/sealed_clean_capture.rs",
    ] {
        fs::write(
            fixture_root.join(rel),
            b"// later edit must not move the historical preregistration\n",
        )
        .unwrap();
    }
    let output = run_bin(
        env!("CARGO_BIN_EXE_sealed_reserve3_attempt2_build_preregistration"),
        &["--write"],
        Some(&fixture_root),
    );
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    // The document records the absolute harness_repo_root and rooted command
    // strings; the fixture expected document was recorded from Python on the
    // committed fixture path, so re-root the recorded workspace and root
    // before byte-comparing the temp-root write.
    let raw_expected = fixture_text("sealed/attempt2_prereg/expected.json");
    let root_marker = "\"harness_repo_root\": \"";
    let recorded_root_start = raw_expected
        .find(root_marker)
        .map(|i| i + root_marker.len())
        .expect("expected.json has harness_repo_root");
    let recorded_root_end = recorded_root_start
        + raw_expected[recorded_root_start..]
            .find('"')
            .expect("harness_repo_root value is closed");
    let recorded_root = &raw_expected[recorded_root_start..recorded_root_end];
    let recorded_workspace = recorded_root
        .strip_suffix("/tests/fixtures/t11_131_6a/sealed/attempt2_prereg/root")
        .expect("recorded harness_repo_root points at the fixture root");
    let expected_text = raw_expected
        .replace(recorded_root, &fixture_root.to_string_lossy())
        .replace(recorded_workspace, &fixture_root.to_string_lossy());
    let generated_path =
        fixture_root.join("research/sealed/reserve3/attempt2/preregistration.json");
    let generated = fs::read_to_string(&generated_path).unwrap();
    assert_eq!(generated, expected_text, "attempt2 preregistration bytes");
    let expected_hash = sha256::hex(expected_text.as_bytes());
    assert_eq!(
        stdout(&output),
        format!(
            "wrote research/sealed/reserve3/attempt2/preregistration.json\npreregistration_sha256 {expected_hash}\n"
        )
    );

    // The committed live state has a freeze-attestation emitter digest that
    // disagrees with the current frozen.json: both prototypes refuse.
    let real = run_bin(
        env!("CARGO_BIN_EXE_sealed_reserve3_attempt2_build_preregistration"),
        &[],
        None,
    );
    assert_eq!(real.status.code(), Some(1));
    assert!(stderr(&real).contains("arm emitter disagrees with frozen.json"));

    // Removing the historical digest manifest fails closed instead of falling
    // back to hashing live source files.
    fs::remove_file(&source_manifest).unwrap();
    let missing_manifest = run_bin(
        env!("CARGO_BIN_EXE_sealed_reserve3_attempt2_build_preregistration"),
        &["--write"],
        Some(&fixture_root),
    );
    assert_eq!(missing_manifest.status.code(), Some(1));
    assert!(
        stderr(&missing_manifest).contains("preregistration-source-digests.json"),
        "{}",
        stderr(&missing_manifest)
    );
    let _ = fs::remove_dir_all(&tmp);
}

#[test]
fn attempt2_pinned_inputs_manifest_matches_fixture_and_historical_document() {
    let manifest = fixture_pv("sealed/attempt2_prereg/pinned-inputs.json");
    assert_eq!(
        manifest.get_str("schema"),
        Some("tekmerion.attempt2-prereg-pinned-inputs/v1")
    );
    assert_eq!(manifest.get_str("task"), Some("T11.136.6"));
    assert_eq!(
        manifest.get("builder").and_then(|b| b.get_str("source")),
        Some("src/tools/sealed_prereg.rs")
    );
    let provenance = manifest.get("provenance").expect("provenance");
    let expected_bytes = fixture_bytes("sealed/attempt2_prereg/expected.json");
    assert_eq!(
        provenance.get_str("expected_sha256"),
        Some(sha256::hex(&expected_bytes).as_str())
    );
    let anchored_path = repo_root().join("research/sealed/reserve3/attempt2/preregistration.json");
    let anchored_bytes = fs::read(&anchored_path).unwrap();
    assert_eq!(
        provenance.get_str("anchored_sha256"),
        Some(sha256::hex(&anchored_bytes).as_str())
    );
    let anchored_ots_path =
        repo_root().join("research/sealed/reserve3/attempt2/preregistration.json.ots");
    let anchored_ots_bytes = fs::read(&anchored_ots_path).unwrap();
    assert_eq!(
        provenance.get_str("anchored_ots_sha256"),
        Some(sha256::hex(&anchored_ots_bytes).as_str())
    );
    let fixture_dir = fixtures().join("sealed/attempt2_prereg");
    let files = validate_attempt2_pinned_inputs(&fixture_dir, &manifest)
        .unwrap_or_else(|e| panic!("pinned inputs manifest mismatch: {e}"));
    assert_eq!(
        files.len(),
        33,
        "every committed fixture root file is pinned"
    );

    let expected = fixture_pv("sealed/attempt2_prereg/expected.json");
    let anchored_doc = PValue::from_json(
        &json::parse_exact(&anchored_bytes).expect("anchored preregistration JSON"),
    );
    let live = manifest
        .get("hashed_live_inputs")
        .and_then(PValue::as_arr)
        .unwrap();
    for entry in live {
        let sha = entry.get_str("sha256").unwrap();
        let fields = entry
            .get("document_fields")
            .and_then(PValue::as_arr)
            .unwrap();
        for field in fields {
            let field = field.as_str().unwrap();
            assert_eq!(
                pv_at(&expected, field).and_then(PValue::as_str),
                Some(sha),
                "expected document field {field} must equal pinned sha of {}",
                entry.get_str("name").unwrap_or("")
            );
        }
        if let Some(anchored_sha) = entry.get_str("anchored_sha256") {
            for field in fields {
                let field = field.as_str().unwrap();
                assert_eq!(
                    pv_at(&anchored_doc, field).and_then(PValue::as_str),
                    Some(anchored_sha),
                    "anchored document field {field} must equal anchored_sha256"
                );
            }
        }
    }
    let committed = manifest
        .get("hashed_committed_inputs")
        .and_then(PValue::as_arr)
        .unwrap();
    for entry in committed {
        let sha = entry.get_str("sha256").unwrap();
        let fields = entry
            .get("document_fields")
            .and_then(PValue::as_arr)
            .unwrap();
        for field in fields {
            let field = field.as_str().unwrap();
            assert_eq!(
                pv_at(&expected, field).and_then(PValue::as_str),
                Some(sha),
                "expected document field {field} must equal pinned sha of {}",
                entry.get_str("path").unwrap_or("")
            );
        }
    }
    let source_manifest = fixture_pv(
        "sealed/attempt2_prereg/root/research/sealed/reserve3/attempt2/preregistration-source-digests.json",
    );
    let recorded = manifest
        .get("recorded_source_inputs")
        .and_then(PValue::as_arr)
        .unwrap();
    for entry in recorded {
        let key = entry.get_str("manifest_key").unwrap();
        let sha = entry.get_str("sha256").unwrap();
        let field = entry.get_str("document_field").unwrap();
        assert_eq!(
            source_manifest
                .get("files")
                .and_then(|f| f.get(key))
                .and_then(|v| v.get_str("sha256")),
            Some(sha),
            "source digest manifest key {key}"
        );
        assert_eq!(
            pv_at(&expected, &format!("{field}.sha256")).and_then(PValue::as_str),
            Some(sha),
            "historical expected document field {field}"
        );
    }

    // Explicit .bench audit: only .bench/problems.json is hashed; the other
    // .bench strings are documentation/command fields in the generated document.
    let expected_text = String::from_utf8(expected_bytes.clone()).unwrap();
    let bench_refs = manifest
        .get("unhashed_bench_references")
        .expect("unhashed_bench_references");
    assert_eq!(
        bench_refs.get_i64("total_occurrences_in_expected_document"),
        Some(expected_text.matches(".bench").count() as i64)
    );
    assert_eq!(expected_text.matches(".bench").count(), 13);
    let refs = bench_refs
        .get("references")
        .and_then(PValue::as_arr)
        .unwrap();
    for reference in refs {
        let location = reference.get_str("location").unwrap();
        let fragment = reference.get_str("fragment").unwrap();
        assert_eq!(reference.get_bool("hashed"), Some(false));
        let found = if location.starts_with("exact_commands.") {
            pv_at(&expected, location)
                .and_then(PValue::as_str)
                .map(|s| s.contains(fragment))
                .unwrap_or(false)
        } else if location == "targets[0].object" {
            expected
                .get("targets")
                .and_then(PValue::as_arr)
                .and_then(|rows| rows.first())
                .and_then(|row| row.get_str("object"))
                == Some(fragment)
        } else {
            pv_at(&expected, location).and_then(PValue::as_str) == Some(fragment)
        };
        assert!(
            found,
            "unhashed .bench reference {location} must contain {fragment}"
        );
    }
    let problems_sha = manifest
        .get("hashed_live_inputs")
        .and_then(PValue::as_arr)
        .and_then(|rows| rows.iter().find(|r| r.get_str("name") == Some("problems")))
        .and_then(|r| r.get_str("sha256"))
        .unwrap();
    let recorded_problems = pv_at(&expected, "digests.problems_sha256")
        .and_then(PValue::as_str)
        .unwrap();
    assert_eq!(recorded_problems, problems_sha);
    assert_ne!(recorded_problems, ".bench/problems.json");

    // The committed fixture still generates the historical expected document
    // byte-for-byte (after re-rooting the recorded absolute workspace path).
    let tmp = temp_dir("attempt2-pinned");
    let fixture_root = tmp.join("root");
    copy_dir(&fixture_dir.join("root"), &fixture_root);
    let output = run_bin(
        env!("CARGO_BIN_EXE_sealed_reserve3_attempt2_build_preregistration"),
        &["--write"],
        Some(&fixture_root),
    );
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    let generated = fs::read_to_string(
        fixture_root.join("research/sealed/reserve3/attempt2/preregistration.json"),
    )
    .unwrap();
    assert_eq!(generated, attempt2_expected_text(&fixture_root));
    let _ = fs::remove_dir_all(&tmp);
}

#[test]
fn attempt2_pinned_input_tamper_detected_and_source_edits_do_not_move_expected() {
    let manifest = fixture_pv("sealed/attempt2_prereg/pinned-inputs.json");
    let fixture_dir = fixtures().join("sealed/attempt2_prereg");
    let builder = env!("CARGO_BIN_EXE_sealed_reserve3_attempt2_build_preregistration");

    let cases: [(&str, &str, bool); 6] = [
        (".bench/problems.json", "tampered problems\n", false),
        ("target/release/emit", "tampered emit\n", true),
        ("target/release/emit_x86", "tampered emit_x86\n", true),
        ("target/release/guard", "tampered guard\n", false),
        ("target/release/adjudicate", "tampered adjudicate\n", false),
        (
            "research/sealed/sealed-clean/meta.arm.ml",
            "tampered meta\n",
            false,
        ),
    ];
    for (rel, new_text, expect_refusal) in cases {
        let tmp = temp_dir("attempt2-tamper");
        let temp_fixture = tmp.join("attempt2_prereg");
        copy_dir(&fixture_dir, &temp_fixture);
        let target = temp_fixture.join("root").join(rel);
        fs::write(&target, new_text.as_bytes()).unwrap();
        let drift = validate_attempt2_pinned_inputs(&temp_fixture, &manifest).expect_err(&format!(
            "tampering {rel} must be detected as pinned-input drift"
        ));
        assert!(drift.contains("drift"), "{rel}: {drift}");
        let root = temp_fixture.join("root");
        let output = run_bin(builder, &["--write"], Some(&root));
        if expect_refusal {
            assert_eq!(output.status.code(), Some(1), "{rel}: {}", stderr(&output));
            assert!(
                stderr(&output).contains("disagrees with frozen.json"),
                "{}",
                stderr(&output)
            );
        } else {
            assert_eq!(output.status.code(), Some(0), "{rel}: {}", stderr(&output));
            let generated = fs::read_to_string(
                root.join("research/sealed/reserve3/attempt2/preregistration.json"),
            )
            .unwrap();
            let expected = attempt2_expected_text(&root);
            assert_ne!(
                generated, expected,
                "tampering {rel} must change the document"
            );
            let new_sha = sha256::hex(new_text.as_bytes());
            assert!(
                generated.contains(&new_sha),
                "tampering {rel} must expose new sha {new_sha}"
            );
        }
        let _ = fs::remove_dir_all(&tmp);
    }

    // Later edits to source files (both fixture root tools sources and arbitrary
    // live src/tools paths) must not move the historical expected document; the
    // builder reads only the recorded historical source-digest manifest.
    let tmp = temp_dir("attempt2-source");
    let temp_fixture = tmp.join("attempt2_prereg");
    copy_dir(&fixture_dir, &temp_fixture);
    let root = temp_fixture.join("root");
    for rel in [
        "tools/sealed_clean_cold_main.ml",
        "tools/sealed_jail.sh",
        "tools/w1_hol_capture.ml",
    ] {
        fs::write(
            root.join(rel),
            b"// later edit must not move the historical preregistration\n",
        )
        .unwrap();
    }
    fs::create_dir_all(root.join("src/tools")).unwrap();
    for rel in [
        "src/tools/library_trust_guard.rs",
        "src/tools/sealed_clean_capture.rs",
    ] {
        fs::write(
            root.join(rel),
            b"// later edit must not move the historical preregistration\n",
        )
        .unwrap();
    }
    let drift = validate_attempt2_pinned_inputs(&temp_fixture, &manifest)
        .expect_err("source edits must be detected as pinned-source drift");
    assert!(drift.contains("pinned source input drift"), "{drift}");
    let output = run_bin(builder, &["--write"], Some(&root));
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    let generated =
        fs::read_to_string(root.join("research/sealed/reserve3/attempt2/preregistration.json"))
            .unwrap();
    assert_eq!(generated, attempt2_expected_text(&root));
    let _ = fs::remove_dir_all(&tmp);
}

// ---------------------------------------------------------------------------
// Sealed manifest builders
// ---------------------------------------------------------------------------

#[test]
fn sealed_manifest_builders_parity_and_refusals() {
    let targets = run_bin(
        env!("CARGO_BIN_EXE_sealed_reserve3_build_targets"),
        &[],
        None,
    );
    assert_eq!(targets.status.code(), Some(0), "{}", stderr(&targets));
    assert_eq!(
        stdout(&targets),
        fixture_text("sealed/expected/manifests/build_targets.txt")
    );

    let manifests = run_bin(
        env!("CARGO_BIN_EXE_sealed_reserve3_build_manifests"),
        &[
            "--freeze-commit",
            "51675cfb03ef28d45825d73363c6eae39f44be3e",
        ],
        None,
    );
    assert_eq!(manifests.status.code(), Some(0), "{}", stderr(&manifests));
    assert_eq!(
        stdout(&manifests),
        fixture_text("sealed/expected/manifests/reserve3_build_manifests.txt")
    );

    let attempt2 = run_bin(
        env!("CARGO_BIN_EXE_sealed_reserve3_attempt2_build_manifests"),
        &[
            "--freeze-commit",
            "2ce4f8db7933adf61b8c1176d6f5b3849c5fe8d1",
        ],
        None,
    );
    assert_eq!(attempt2.status.code(), Some(0), "{}", stderr(&attempt2));
    assert_eq!(
        stdout(&attempt2),
        fixture_text("sealed/expected/manifests/attempt2_build_manifests.txt")
    );

    let missing_commit = run_bin(
        env!("CARGO_BIN_EXE_sealed_reserve3_build_manifests"),
        &[],
        None,
    );
    assert_eq!(missing_commit.status.code(), Some(2));
    let bad_attempt2 = run_bin(
        env!("CARGO_BIN_EXE_sealed_reserve3_attempt2_build_manifests"),
        &["--freeze-commit", "not-a-sha"],
        None,
    );
    assert_eq!(bad_attempt2.status.code(), Some(1));
}

#[test]
fn population2_build_artifacts_fixture_parity_and_refusal() {
    let tmp = temp_dir("population2-artifacts");
    let root = tmp.join("root");
    copy_dir(&fixtures().join("sealed/population2_artifacts/root"), &root);
    let output = run_bin(
        env!("CARGO_BIN_EXE_sealed_population2_build_artifacts"),
        &["both"],
        Some(&root),
    );
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    assert_bytes_eq(
        &root.join("research/sealed/population2/queries.json"),
        &fixtures().join("sealed/population2_artifacts/expected_queries.json"),
    );
    assert_bytes_eq(
        &root.join("research/sealed/population2/harness-manifest.json"),
        &fixtures().join("sealed/population2_artifacts/expected_manifest.json"),
    );

    // Tampering the target object digest makes the manifest builder refuse and
    // leaves the manifest unwritten.
    let tampered = tmp.join("tampered");
    copy_dir(&root, &tampered);
    fs::remove_file(tampered.join("research/sealed/population2/harness-manifest.json")).unwrap();
    let targets_path = tampered.join("research/sealed/population2/targets.json");
    let text = fs::read_to_string(&targets_path).unwrap();
    let object_bytes =
        fs::read(tampered.join(".bench/s2n-bignum/arm/generic/bignum_demo.o")).unwrap();
    let broken = text.replace(
        &sha256::hex(&object_bytes),
        "0000000000000000000000000000000000000000000000000000000000000000",
    );
    fs::write(&targets_path, broken).unwrap();
    let refused = run_bin(
        env!("CARGO_BIN_EXE_sealed_population2_build_artifacts"),
        &["manifest"],
        Some(&tampered),
    );
    assert_eq!(refused.status.code(), Some(2));
    assert!(stderr(&refused).contains("REFUSE"));
    assert!(!tampered
        .join("research/sealed/population2/harness-manifest.json")
        .exists());

    let bad_action = run_bin(
        env!("CARGO_BIN_EXE_sealed_population2_build_artifacts"),
        &["bad"],
        Some(&root),
    );
    assert_eq!(bad_action.status.code(), Some(2));
    let _ = fs::remove_dir_all(&tmp);
}

#[test]
fn make_exposure_taxonomy_fixture_parity_and_usage_refusal() {
    let tmp = temp_dir("exposure-taxonomy");
    let root = tmp.join("root");
    copy_dir(&fixtures().join("sealed/exposure/root"), &root);
    let output = run_bin(
        env!("CARGO_BIN_EXE_sealed_population3_make_exposure_taxonomy"),
        &[],
        Some(&root),
    );
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    assert_bytes_eq(
        &root.join("research/sealed/population3/exposure-taxonomy.json"),
        &fixtures().join("sealed/exposure/expected.json"),
    );
    assert!(stdout(&output).contains("sealed classes: {'census-only': 1"));
    let bad = run_bin(
        env!("CARGO_BIN_EXE_sealed_population3_make_exposure_taxonomy"),
        &["--novel"],
        Some(&root),
    );
    assert_eq!(bad.status.code(), Some(2));
    let _ = fs::remove_dir_all(&tmp);
}

// ---------------------------------------------------------------------------
// Sealed spend / void / run-result tools (temp fixture copies only)
// ---------------------------------------------------------------------------

#[test]
fn reserve2_apply_spend_fixture_parity_and_refusal() {
    let tmp = temp_dir("reserve2-spend");
    let root = tmp.join("root");
    copy_dir(&fixtures().join("sealed/r2_spend"), &root);
    let output = run_bin(
        env!("CARGO_BIN_EXE_sealed_reserve2_apply_spend"),
        &[],
        Some(&root),
    );
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    assert_eq!(
        stdout(&output),
        fixture_text("sealed/expected/r2_spend/stdout.txt")
    );
    assert_bytes_eq(
        &root.join("research/axis-a/sealed-reserve.json"),
        &fixtures().join("sealed/expected/r2_spend/sealed-reserve.json"),
    );
    assert_bytes_eq(
        &root.join("research/axis-a/sealed-reserve-spent.json"),
        &fixtures().join("sealed/expected/r2_spend/sealed-reserve-spent.json"),
    );

    // Re-running on the already-spent state refuses (active sha changed).
    let again = run_bin(
        env!("CARGO_BIN_EXE_sealed_reserve2_apply_spend"),
        &[],
        Some(&root),
    );
    assert_eq!(again.status.code(), Some(1));
    assert!(stderr(&again).contains("active reserve sha changed unexpectedly"));
    let _ = fs::remove_dir_all(&tmp);
}

fn prepare_r3_pre_spend(root: &Path) {
    copy_dir(&fixtures().join("sealed/r3_fixture"), root);
    fs::copy(
        root.join("research/axis-a/sealed-reserve-v3.json"),
        root.join("research/axis-a/sealed-reserve.json"),
    )
    .unwrap();
    fs::copy(
        root.join("research/axis-a/sealed-reserve-spent-pre-reserve3.json"),
        root.join("research/axis-a/sealed-reserve-spent.json"),
    )
    .unwrap();
}

#[test]
fn reserve3_apply_spend_check_only_and_write_fixture_parity() {
    let tmp = temp_dir("reserve3-spend");
    let check_root = tmp.join("check");
    prepare_r3_pre_spend(&check_root);
    let before_active = fs::read(check_root.join("research/axis-a/sealed-reserve.json")).unwrap();
    let check = run_bin(
        env!("CARGO_BIN_EXE_sealed_reserve3_apply_spend"),
        &["--check-only"],
        Some(&check_root),
    );
    assert_eq!(check.status.code(), Some(0), "{}", stderr(&check));
    assert!(stdout(&check).contains("wrote false"));
    assert_eq!(
        fs::read(check_root.join("research/axis-a/sealed-reserve.json")).unwrap(),
        before_active,
        "--check-only must not write reserve state"
    );

    let root = tmp.join("write");
    prepare_r3_pre_spend(&root);
    let write = run_bin(
        env!("CARGO_BIN_EXE_sealed_reserve3_apply_spend"),
        &[],
        Some(&root),
    );
    assert_eq!(write.status.code(), Some(0), "{}", stderr(&write));
    assert_eq!(
        stdout(&write),
        fixture_text("sealed/expected/r3_spend/stdout.txt")
    );
    assert_bytes_eq(
        &root.join("research/axis-a/sealed-reserve.json"),
        &fixtures().join("sealed/expected/r3_spend/sealed-reserve.json"),
    );
    assert_bytes_eq(
        &root.join("research/axis-a/sealed-reserve-spent.json"),
        &fixtures().join("sealed/expected/r3_spend/sealed-reserve-spent.json"),
    );
    assert_bytes_eq(
        &root.join("research/axis-a/sealed-reserve-spent-pre-reserve3.json"),
        &fixtures().join("sealed/expected/r3_spend/sealed-reserve-spent-pre-reserve3.json"),
    );
    let _ = fs::remove_dir_all(&tmp);
}

#[test]
fn attempt2_apply_spend_fixture_parity_and_check_only() {
    let tmp = temp_dir("attempt2-spend");
    let check_root = tmp.join("check");
    copy_dir(&fixtures().join("sealed/attempt2_spend/root"), &check_root);
    let check = run_bin(
        env!("CARGO_BIN_EXE_sealed_reserve3_attempt2_apply_spend_attempt2"),
        &["--check-only"],
        Some(&check_root),
    );
    assert_eq!(check.status.code(), Some(0), "{}", stderr(&check));
    assert!(stdout(&check).contains("wrote false"));
    assert!(!check_root
        .join("research/axis-a/sealed-reserve-spent-pre-reserve3-attempt2.json")
        .exists());

    let root = tmp.join("write");
    copy_dir(&fixtures().join("sealed/attempt2_spend/root"), &root);
    let write = run_bin(
        env!("CARGO_BIN_EXE_sealed_reserve3_attempt2_apply_spend_attempt2"),
        &[],
        Some(&root),
    );
    assert_eq!(write.status.code(), Some(0), "{}", stderr(&write));
    assert_eq!(
        stdout(&write),
        fixture_text("sealed/attempt2_spend/expected/stdout.txt")
    );
    assert_bytes_eq(
        &root.join("research/axis-a/sealed-reserve.json"),
        &fixtures().join("sealed/attempt2_spend/expected/sealed-reserve.json"),
    );
    assert_bytes_eq(
        &root.join("research/axis-a/sealed-reserve-spent.json"),
        &fixtures().join("sealed/attempt2_spend/expected/sealed-reserve-spent.json"),
    );
    assert_bytes_eq(
        &root.join("research/axis-a/sealed-reserve-spent-pre-reserve3-attempt2.json"),
        &fixtures()
            .join("sealed/attempt2_spend/expected/sealed-reserve-spent-pre-reserve3-attempt2.json"),
    );
    let _ = fs::remove_dir_all(&tmp);
}

#[test]
fn void_attempt1_write_apply_and_missing_ots_refusal() {
    let tmp = temp_dir("void-attempt1");
    let root = tmp.join("root");
    copy_dir(&fixtures().join("sealed/r3_fixture"), &root);
    for rel in [
        "research/axis-a/sealed-reserve-v4.json",
        "research/axis-a/sealed-reserve-spent-reserve3-attempt1.json",
        "research/sealed/reserve3/void-attempt1.json",
    ] {
        let _ = fs::remove_file(root.join(rel));
    }

    // Applying before the void record exists is refused.
    let missing_record = run_bin(
        env!("CARGO_BIN_EXE_sealed_reserve3_attempt2_void_attempt1"),
        &["--apply"],
        Some(&root),
    );
    assert_eq!(missing_record.status.code(), Some(1));
    assert!(stderr(&missing_record).contains("void-attempt1.json"));

    let write = run_bin(
        env!("CARGO_BIN_EXE_sealed_reserve3_attempt2_void_attempt1"),
        &["--write-record"],
        Some(&root),
    );
    assert_eq!(write.status.code(), Some(0), "{}", stderr(&write));
    assert_bytes_eq(
        &root.join("research/sealed/reserve3/void-attempt1.json"),
        &fixtures().join("sealed/expected/void/void-attempt1.json"),
    );
    assert_bytes_eq(
        &root.join("research/axis-a/sealed-reserve-v4.json"),
        &fixtures().join("sealed/expected/void/sealed-reserve-v4.json"),
    );
    assert_bytes_eq(
        &root.join("research/axis-a/sealed-reserve-spent-reserve3-attempt1.json"),
        &fixtures().join("sealed/expected/void/sealed-reserve-spent-reserve3-attempt1.json"),
    );

    // Missing OTS on --apply is refused after the record exists.
    let missing_ots = tmp.join("missing.ots");
    let refused = run_bin(
        env!("CARGO_BIN_EXE_sealed_reserve3_attempt2_void_attempt1"),
        &[
            "--apply",
            "--void-ots",
            missing_ots.to_str().unwrap(),
            "--archive-ots",
            root.join("research/axis-a/sealed-reserve-v4.json.ots")
                .to_str()
                .unwrap(),
        ],
        Some(&root),
    );
    assert_eq!(refused.status.code(), Some(1));
    assert!(stderr(&refused).contains("void OTS proof missing"));

    let apply = run_bin(
        env!("CARGO_BIN_EXE_sealed_reserve3_attempt2_void_attempt1"),
        &["--apply"],
        Some(&root),
    );
    assert_eq!(apply.status.code(), Some(0), "{}", stderr(&apply));
    assert_bytes_eq(
        &root.join("research/axis-a/sealed-reserve.json"),
        &fixtures().join("sealed/expected/void/sealed-reserve.json"),
    );
    assert_bytes_eq(
        &root.join("research/axis-a/sealed-reserve-spent.json"),
        &fixtures().join("sealed/expected/void/sealed-reserve-spent.json"),
    );

    let no_mode = run_bin(
        env!("CARGO_BIN_EXE_sealed_reserve3_attempt2_void_attempt1"),
        &[],
        Some(&root),
    );
    assert_eq!(no_mode.status.code(), Some(2));
    let _ = fs::remove_dir_all(&tmp);
}

#[test]
fn build_run_result_fixture_parity_and_refusal() {
    let tmp = temp_dir("run-result");
    let root = tmp.join("root");
    copy_dir(&fixtures().join("sealed/run_result/root"), &root);
    let output = run_bin(
        env!("CARGO_BIN_EXE_sealed_reserve3_attempt2_build_run_result"),
        &[],
        Some(&root),
    );
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    assert_bytes_eq(
        &root.join("research/sealed/reserve3/attempt2/run-result.json"),
        &fixtures().join("sealed/run_result/expected.json"),
    );
    let expected_hash = fixture_text("sealed/run_result/python_out.txt");
    assert_eq!(
        stdout(&output),
        format!(
            "wrote research/sealed/reserve3/attempt2/run-result.json\n{}",
            expected_hash
        )
    );

    // Missing transcript refuses instead of inventing an outcome.
    let broken = tmp.join("broken");
    copy_dir(&root, &broken);
    fs::remove_file(broken.join(".bench/t1111185/cold/run/verdict.transcript")).unwrap();
    let refused = run_bin(
        env!("CARGO_BIN_EXE_sealed_reserve3_attempt2_build_run_result"),
        &[],
        Some(&broken),
    );
    assert_eq!(refused.status.code(), Some(1));
    assert!(!stderr(&refused).is_empty());
    let _ = fs::remove_dir_all(&tmp);
}

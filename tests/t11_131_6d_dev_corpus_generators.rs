//! T11.131.6d integration tests: native Rust ports of the six dev-corpus
//! generators. Fixtures under `tests/fixtures/t11_131_6d/` were recorded from
//! the Python prototypes before the port. These tests invoke only native Rust
//! binaries (and the clang/llvm-objdump toolchain those generators require);
//! no Python runtime is used. All outputs go to temporary directories.
//!
//! The only volatile field in a recorded manifest is `assembler_command`,
//! which embeds the `--out` directory path; both the fixture and the live
//! output normalise that path to `<OUT>`. The `wrote <out>/manifest.json`
//! stdout line is normalised the same way. Timing is not part of the output.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::atomic::{AtomicU64, Ordering};

static COUNTER: AtomicU64 = AtomicU64::new(0);

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn fixtures() -> PathBuf {
    repo_root().join("tests/fixtures/t11_131_6d")
}

fn temp_dir(tag: &str) -> PathBuf {
    let path = std::env::temp_dir().join(format!(
        "tekmerion-t11-131-6d-{tag}-{}-{}",
        std::process::id(),
        COUNTER.fetch_add(1, Ordering::SeqCst)
    ));
    let _ = fs::remove_dir_all(&path);
    fs::create_dir_all(&path).unwrap();
    path
}

fn stdout(output: &Output) -> String {
    String::from_utf8_lossy(&output.stdout).into_owned()
}

fn stderr(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

fn run_bin(bin: &str, args: &[String], cwd: &Path) -> Output {
    Command::new(bin)
        .args(args)
        .current_dir(cwd)
        .output()
        .unwrap_or_else(|e| panic!("running {bin}: {e}"))
}

fn normalize(text: &str, out_dir: &Path) -> String {
    let mut result = text.replace(&out_dir.to_string_lossy().into_owned(), "<OUT>");
    if let Ok(canon) = fs::canonicalize(out_dir) {
        result = result.replace(&canon.to_string_lossy().into_owned(), "<OUT>");
    }
    result
}

fn collect_files(root: &Path) -> Vec<String> {
    fn walk(root: &Path, rel: &Path, out: &mut Vec<String>) {
        for entry in fs::read_dir(root.join(rel)).unwrap() {
            let entry = entry.unwrap();
            let child = rel.join(entry.file_name());
            if entry.file_type().unwrap().is_dir() {
                walk(root, &child, out);
            } else {
                out.push(child.to_string_lossy().replace('\\', "/"));
            }
        }
    }
    let mut out = Vec::new();
    if root.is_dir() {
        walk(root, Path::new(""), &mut out);
    }
    out.sort();
    out
}

fn assert_parity_tree(actual: &Path, expected: &Path, out_dir: &Path) {
    let actual_files = collect_files(actual);
    let expected_files = collect_files(expected);
    assert_eq!(
        actual_files,
        expected_files,
        "file set differs for {}",
        actual.display()
    );
    for rel in &actual_files {
        let got = fs::read(actual.join(rel)).unwrap();
        let want = fs::read(expected.join(rel)).unwrap();
        if rel == "manifest.json" {
            let got_text = normalize(&String::from_utf8(got).unwrap(), out_dir);
            let want_text = String::from_utf8(want).unwrap();
            assert_eq!(got_text, want_text, "manifest differs: {rel}");
        } else {
            assert_eq!(got, want, "bytes differ: {rel}");
        }
    }
}

fn fixture_text(rel: &str) -> String {
    fs::read_to_string(fixtures().join(rel)).unwrap_or_else(|e| panic!("fixture {rel}: {e}"))
}

fn assert_stdout_eq(output: &Output, fixture: &str, out_dir: &Path) {
    let actual = normalize(&stdout(output), out_dir);
    let expected = fixture_text(fixture);
    assert_eq!(actual, expected, "stdout differs from {fixture}");
}

fn assert_success(output: &Output, label: &str) {
    assert_eq!(
        output.status.code(),
        Some(0),
        "{label}: rc={:?} stderr={}",
        output.status.code(),
        stderr(output)
    );
    assert_eq!(stderr(output), "", "{label}: unexpected stderr");
}

#[test]
fn cmul_parity_and_refusals() {
    let bin = env!("CARGO_BIN_EXE_dev_corpus_cmul");
    let root = temp_dir("cmul");
    let out = root.join("out");
    let work = root.join("work");
    let args = vec![
        "--out".to_string(),
        out.to_string_lossy().into_owned(),
        "--assemble".to_string(),
        "--selfcheck".to_string(),
        "--trials".to_string(),
        "1".to_string(),
        "--x86-workdir".to_string(),
        work.to_string_lossy().into_owned(),
    ];
    let output = run_bin(bin, &args, &root);
    assert_success(&output, "cmul generation");
    assert_stdout_eq(&output, "stdout/cmul.out", &out);
    assert_parity_tree(&out, &fixtures().join("py/cmul"), &out);

    let refuse = run_bin(
        bin,
        &[
            "--out".to_string(),
            root.join("refuse").to_string_lossy().into_owned(),
        ],
        &root,
    );
    assert_eq!(refuse.status.code(), Some(1));
    assert_eq!(
        stderr(&refuse),
        fixture_text("refusals/dev_corpus_cmul.err")
    );
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn cmul_real_parity_and_refusals() {
    let bin = env!("CARGO_BIN_EXE_dev_corpus_cmul_real");
    let root = temp_dir("cmul-real");
    let out = root.join("out");
    let work = root.join("work");
    let args = vec![
        "--out".to_string(),
        out.to_string_lossy().into_owned(),
        "--assemble".to_string(),
        "--selfcheck".to_string(),
        "--trials".to_string(),
        "1".to_string(),
        "--x86-workdir".to_string(),
        work.to_string_lossy().into_owned(),
    ];
    let output = run_bin(bin, &args, &root);
    assert_success(&output, "cmul_real generation");
    assert_stdout_eq(&output, "stdout/cmul-real.out", &out);
    assert_parity_tree(&out, &fixtures().join("py/cmul-real"), &out);

    let refuse = run_bin(
        bin,
        &[
            "--out".to_string(),
            root.join("refuse").to_string_lossy().into_owned(),
        ],
        &root,
    );
    assert_eq!(refuse.status.code(), Some(1));
    assert_eq!(
        stderr(&refuse),
        fixture_text("refusals/dev_corpus_cmul_real.err")
    );
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn tomont_parity_and_refusals() {
    let bin = env!("CARGO_BIN_EXE_dev_corpus_tomont");
    let root = temp_dir("tomont");
    let out = root.join("out");
    let work = root.join("work");
    let args = vec![
        "--out".to_string(),
        out.to_string_lossy().into_owned(),
        "--assemble".to_string(),
        "--selfcheck".to_string(),
        "--trials".to_string(),
        "1".to_string(),
        "--x86-workdir".to_string(),
        work.to_string_lossy().into_owned(),
    ];
    let output = run_bin(bin, &args, &root);
    assert_success(&output, "tomont generation");
    assert_stdout_eq(&output, "stdout/tomont.out", &out);
    assert_parity_tree(&out, &fixtures().join("py/tomont"), &out);

    let refuse = run_bin(
        bin,
        &[
            "--out".to_string(),
            root.join("refuse").to_string_lossy().into_owned(),
        ],
        &root,
    );
    assert_eq!(refuse.status.code(), Some(1));
    assert_eq!(
        stderr(&refuse),
        fixture_text("refusals/dev_corpus_tomont.err")
    );
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn tomont_real_parity_and_refusals() {
    let bin = env!("CARGO_BIN_EXE_dev_corpus_tomont_real");
    let root = temp_dir("tomont-real");
    let out = root.join("out");
    let work = root.join("work");
    let args = vec![
        "--out".to_string(),
        out.to_string_lossy().into_owned(),
        "--assemble".to_string(),
        "--selfcheck".to_string(),
        "--trials".to_string(),
        "1".to_string(),
        "--x86-workdir".to_string(),
        work.to_string_lossy().into_owned(),
    ];
    let output = run_bin(bin, &args, &root);
    assert_success(&output, "tomont_real generation");
    assert_stdout_eq(&output, "stdout/tomont-real.out", &out);
    assert_parity_tree(&out, &fixtures().join("py/tomont-real"), &out);

    let refuse = run_bin(
        bin,
        &[
            "--out".to_string(),
            root.join("refuse").to_string_lossy().into_owned(),
        ],
        &root,
    );
    assert_eq!(refuse.status.code(), Some(1));
    assert_eq!(
        stderr(&refuse),
        fixture_text("refusals/dev_corpus_tomont_real.err")
    );
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn mod_parity_and_refusals() {
    let bin = env!("CARGO_BIN_EXE_dev_corpus_mod");
    let root = temp_dir("mod");
    let out = root.join("out");
    let work = root.join("work");
    let args = vec![
        "--out".to_string(),
        out.to_string_lossy().into_owned(),
        "--selfcheck".to_string(),
        "--trials".to_string(),
        "2".to_string(),
        "--workdir".to_string(),
        work.to_string_lossy().into_owned(),
    ];
    let output = run_bin(bin, &args, &root);
    assert_success(&output, "mod generation");
    assert_stdout_eq(&output, "stdout/mod.out", &out);
    assert_parity_tree(&out, &fixtures().join("py/mod"), &out);

    let refuse = run_bin(
        bin,
        &[
            "--out".to_string(),
            root.join("refuse").to_string_lossy().into_owned(),
            "--no-assemble".to_string(),
        ],
        &root,
    );
    assert_eq!(refuse.status.code(), Some(1));
    assert_eq!(stderr(&refuse), fixture_text("refusals/dev_corpus_mod.err"));
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn mont_parity_selfchecks_and_refusals() {
    let bin = env!("CARGO_BIN_EXE_dev_corpus_mont");
    let root = temp_dir("mont");

    // Full generation + demont selfcheck.
    let out = root.join("out");
    let work = root.join("work_demont");
    let args = vec![
        "--out".to_string(),
        out.to_string_lossy().into_owned(),
        "--assemble".to_string(),
        "--selfcheck".to_string(),
        "--trials".to_string(),
        "1".to_string(),
        "--x86-workdir".to_string(),
        work.to_string_lossy().into_owned(),
    ];
    let output = run_bin(bin, &args, &root);
    assert_success(&output, "mont generation");
    assert_stdout_eq(&output, "stdout/mont.out", &out);
    assert_parity_tree(&out, &fixtures().join("py/mont"), &out);

    // Each numeric selfcheck mode.
    for (mode, fixture, work_name) in [
        (
            "--selfcheck-montmul",
            "stdout/mont_selfcheck-montmul.out",
            "work_montmul",
        ),
        (
            "--selfcheck-madd",
            "stdout/mont_selfcheck-madd.out",
            "work_madd",
        ),
        (
            "--x86-selfcheck",
            "stdout/mont_x86-selfcheck.out",
            "work_x86",
        ),
    ] {
        let mode_out = root.join(mode.trim_start_matches("--"));
        let work = root.join(work_name);
        let args = vec![
            "--out".to_string(),
            mode_out.to_string_lossy().into_owned(),
            "--assemble".to_string(),
            mode.to_string(),
            "--trials".to_string(),
            "1".to_string(),
            "--x86-workdir".to_string(),
            work.to_string_lossy().into_owned(),
        ];
        let output = run_bin(bin, &args, &root);
        assert_success(&output, &format!("mont {mode}"));
        assert_stdout_eq(&output, fixture, &mode_out);
        assert_parity_tree(&mode_out, &fixtures().join("py/mont"), &mode_out);
    }

    // Missing assembled demont object is refused by --selfcheck.
    let missing_out = root.join("missing_out");
    let output = run_bin(
        bin,
        &[
            "--out".to_string(),
            missing_out.to_string_lossy().into_owned(),
            "--selfcheck".to_string(),
            "--trials".to_string(),
            "1".to_string(),
        ],
        &root,
    );
    assert_eq!(output.status.code(), Some(1));
    let expected = fixture_text("refusals/dev_corpus_mont_selfcheck_missing.err");
    let actual = normalize(&stderr(&output), &missing_out);
    assert_eq!(actual, expected);
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn cli_unknown_argument_and_help_exit_codes() {
    for bin in [
        env!("CARGO_BIN_EXE_dev_corpus_cmul"),
        env!("CARGO_BIN_EXE_dev_corpus_cmul_real"),
        env!("CARGO_BIN_EXE_dev_corpus_mod"),
        env!("CARGO_BIN_EXE_dev_corpus_mont"),
        env!("CARGO_BIN_EXE_dev_corpus_tomont"),
        env!("CARGO_BIN_EXE_dev_corpus_tomont_real"),
    ] {
        let output = Command::new(bin)
            .arg("--definitely-unknown-option")
            .output()
            .unwrap();
        assert_eq!(output.status.code(), Some(2), "{bin}");
        assert!(!stderr(&output).trim().is_empty(), "{bin}");
        let output = Command::new(bin).arg("--help").output().unwrap();
        assert_eq!(output.status.code(), Some(0), "{bin}");
        assert!(!stdout(&output).trim().is_empty(), "{bin}");
    }
}

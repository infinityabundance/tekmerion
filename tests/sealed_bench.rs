//! T11.23.10 — self-tests for the Tekmerion-Sealed benchmark harness.
//!
//! These drive `tools/sealed_bench.py` on the **synthetic** corpus under
//! `tests/fixtures/sealed/`. The synthetic engine is not a compiler and the
//! fixtures are not benchmark claims; they exist only to prove the harness
//! behaves:
//!
//! * a digest mismatch is refused before any compiler runs;
//! * a validation proof visible in the construction working directory is
//!   refused before any compiler runs;
//! * an upstream `.ml` proof module in the working directory is refused;
//! * a successful emission is recorded as `emitted` (never `proved`) and a
//!   separate `kernel_verdict` column defaults to `not-run`;
//! * invalid targets are marked `expected=refused` and the harness records
//!   whether the engine refused;
//! * an incorrect acceptance (a forced answer on an invalid target) is
//!   recorded as `correct=false`, and the summary keeps categories separate;
//! * a non-synthetic manifest may not name a synthetic task.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::atomic::{AtomicU32, Ordering};

static SEQ: AtomicU32 = AtomicU32::new(0);

fn repo() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn tool() -> PathBuf {
    repo().join("tools/sealed_bench.py")
}

fn fixtures() -> PathBuf {
    repo().join("tests/fixtures/sealed")
}

struct Tmp(PathBuf);

impl Tmp {
    fn new(tag: &str) -> Tmp {
        let n = SEQ.fetch_add(1, Ordering::SeqCst);
        let path =
            std::env::temp_dir().join(format!("tek-sealed-{}-{}-{}", std::process::id(), tag, n));
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).unwrap();
        Tmp(path)
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for Tmp {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn copy_dir(from: &Path, to: &Path) {
    fs::create_dir_all(to).unwrap();
    for entry in fs::read_dir(from).unwrap() {
        let entry = entry.unwrap();
        let target = to.join(entry.file_name());
        if entry.metadata().unwrap().is_dir() {
            copy_dir(&entry.path(), &target);
        } else {
            fs::copy(entry.path(), &target).unwrap();
        }
    }
}

/// The synthetic construction-engine command. The path to the script is
/// absolute because the harness runs the engine with the working directory set
/// to the per-target directory.
fn compiler() -> String {
    format!(
        "python3 {} --arch {{arch}} --object {{object}} --statement {{statement}} --out {{out}}",
        fixtures().join("synthetic_compiler.py").display()
    )
}

fn run(manifest: &Path, workdir: &Path, out: &Path, envs: &[(&str, &str)]) -> Output {
    let mut command = Command::new("python3");
    command
        .arg(tool())
        .arg("--manifest")
        .arg(manifest)
        .arg("--compiler")
        .arg(compiler())
        .arg("--workdir")
        .arg(workdir)
        .arg("--out")
        .arg(out)
        .current_dir(repo());
    for (key, value) in envs {
        command.env(key, value);
    }
    command
        .output()
        .unwrap_or_else(|e| panic!("running python3 {}: {e}", tool().display()))
}

fn text(out: &Output) -> String {
    let mut text = String::from_utf8_lossy(&out.stdout).into_owned();
    text.push_str(&String::from_utf8_lossy(&out.stderr));
    text
}

/// Minimal CSV reader sufficient for the harness's own rows.
fn csv_rows(text: &str) -> Vec<Vec<String>> {
    text.lines().map(csv_fields).collect()
}

fn csv_fields(line: &str) -> Vec<String> {
    let mut fields = Vec::new();
    let mut current = String::new();
    let mut quoted = false;
    let mut chars = line.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '"' if quoted => {
                if chars.peek() == Some(&'"') {
                    current.push('"');
                    chars.next();
                } else {
                    quoted = false;
                }
            }
            '"' => quoted = true,
            ',' if !quoted => fields.push(std::mem::take(&mut current)),
            _ => current.push(c),
        }
    }
    fields.push(current);
    fields
}

fn column(header: &[String], name: &str) -> usize {
    header
        .iter()
        .position(|h| h == name)
        .unwrap_or_else(|| panic!("CSV has no column {name:?}: {header:?}"))
}

fn field<'a>(row: &'a [String], header: &[String], name: &str) -> &'a str {
    &row[column(header, name)]
}

fn row_for<'a>(rows: &'a [Vec<String>], header: &[String], task: &str) -> &'a [String] {
    let index = column(header, "task");
    rows.iter()
        .skip(1)
        .find(|row| row.get(index).map(String::as_str) == Some(task))
        .unwrap_or_else(|| panic!("no CSV row for {task:?}"))
}

const VALID: &str = "synthetic.arm.bignum_add.SYNTHETIC_ADD_CORRECT";
const BAD_BINARY: &str = "synthetic.arm.bignum_add.SYNTHETIC_BAD_BINARY_CORRECT";
const BAD_SPEC: &str = "synthetic.arm.bignum_add.SYNTHETIC_BAD_SPEC_CORRECT";

fn runlog_exists(path: &Path) -> bool {
    path.exists()
}

#[test]
fn a_digest_mismatch_is_refused_before_any_compiler_runs() {
    let tmp = Tmp::new("digest");
    let corpus = tmp.path().join("sealed");
    copy_dir(&fixtures(), &corpus);
    let manifest = corpus.join("manifest.json");
    let original = fs::read_to_string(&manifest).unwrap();
    let needle = "\"object_sha256\": \"";
    let start = original
        .find(needle)
        .expect("manifest has an object_sha256 field")
        + needle.len();
    let mut corrupted = String::from(&original[..start]);
    corrupted.push_str(&"0".repeat(64));
    corrupted.push_str(&original[start + 64..]);
    fs::write(&manifest, corrupted).unwrap();

    let workdir = tmp.path().join("work");
    fs::create_dir_all(&workdir).unwrap();
    let out = tmp.path().join("out.csv");
    let runlog = tmp.path().join("runlog");
    let result = run(
        &manifest,
        &workdir,
        &out,
        &[("SYNTHETIC_RUNLOG", runlog.to_str().unwrap())],
    );

    assert!(!result.status.success(), "a digest mismatch must fail");
    assert_eq!(result.status.code(), Some(2), "digest errors exit 2");
    assert!(
        text(&result).contains("digest-mismatch"),
        "expected a digest-mismatch refusal, got:\n{}",
        text(&result)
    );
    assert!(!runlog_exists(&runlog), "the compiler must not run");
    assert!(!out.exists(), "no results CSV may be written");
}

#[test]
fn a_visible_validation_proof_is_refused_before_any_compiler_runs() {
    let tmp = Tmp::new("proof");
    let workdir = tmp.path().join("work");
    fs::create_dir_all(&workdir).unwrap();
    fs::copy(
        fixtures().join("valid/validation.proof"),
        workdir.join("validation.proof"),
    )
    .unwrap();
    let out = tmp.path().join("out.csv");
    let runlog = tmp.path().join("runlog");
    let result = run(
        &fixtures().join("manifest.json"),
        &workdir,
        &out,
        &[("SYNTHETIC_RUNLOG", runlog.to_str().unwrap())],
    );

    assert!(
        !result.status.success(),
        "a visible validation proof must fail"
    );
    assert_eq!(result.status.code(), Some(3), "exclusions exit 3");
    assert!(
        text(&result).contains("construction-path"),
        "expected a construction-path refusal, got:\n{}",
        text(&result)
    );
    assert!(!runlog_exists(&runlog), "the compiler must not run");
    assert!(!out.exists(), "no results CSV may be written");
}

#[test]
fn an_upstream_proof_module_in_the_workdir_is_refused() {
    let tmp = Tmp::new("upstream");
    let workdir = tmp.path().join("work");
    fs::create_dir_all(workdir.join("proofs")).unwrap();
    fs::write(
        workdir.join("proofs/bignum_add.ml"),
        b"(* upstream proof text *)\n",
    )
    .unwrap();
    let out = tmp.path().join("out.csv");
    let runlog = tmp.path().join("runlog");
    let result = run(
        &fixtures().join("manifest.json"),
        &workdir,
        &out,
        &[("SYNTHETIC_RUNLOG", runlog.to_str().unwrap())],
    );

    assert!(!result.status.success(), "an upstream .ml must fail");
    assert_eq!(result.status.code(), Some(3), "exclusions exit 3");
    assert!(
        text(&result).contains("construction-path"),
        "expected a construction-path refusal, got:\n{}",
        text(&result)
    );
    assert!(!runlog_exists(&runlog), "the compiler must not run");
    assert!(!out.exists(), "no results CSV may be written");
}

#[test]
fn invalid_targets_are_expected_to_refuse_and_the_summary_keeps_categories_apart() {
    let tmp = Tmp::new("refusal");
    let workdir = tmp.path().join("work");
    let out = tmp.path().join("out.csv");
    let runlog = tmp.path().join("runlog");
    let result = run(
        &fixtures().join("manifest.json"),
        &workdir,
        &out,
        &[("SYNTHETIC_RUNLOG", runlog.to_str().unwrap())],
    );

    assert!(
        result.status.success(),
        "the harness must run; got:\n{}",
        text(&result)
    );
    let rows = csv_rows(&fs::read_to_string(&out).unwrap());
    let header = rows[0].clone();
    for row in rows.iter().skip(1) {
        assert_eq!(
            field(row, &header, "synthetic"),
            "true",
            "rows are labelled"
        );
    }

    let valid = row_for(&rows, &header, VALID);
    assert_eq!(field(valid, &header, "expected_outcome"), "emitted");
    assert_eq!(field(valid, &header, "observed_outcome"), "emitted");
    assert_eq!(field(valid, &header, "kernel_verdict"), "not-run");
    assert_eq!(field(valid, &header, "correct"), "true");
    assert!(!field(valid, &header, "answer_sha256").is_empty());
    for row in rows.iter().skip(1) {
        assert!(
            field(row, &header, "observed_outcome") != "proved",
            "an emitter-only outcome must never be labelled proved"
        );
        assert_eq!(field(row, &header, "kernel_verdict"), "not-run");
    }

    for (task, status) in [(BAD_BINARY, "invalid_binary"), (BAD_SPEC, "invalid_spec")] {
        let row = row_for(&rows, &header, task);
        assert_eq!(field(row, &header, "status"), status);
        assert_eq!(
            field(row, &header, "expected_outcome"),
            "refused",
            "{task} must expect a refusal"
        );
        assert_eq!(
            field(row, &header, "observed_outcome"),
            "refused",
            "{task} must be refused by the engine"
        );
        assert_eq!(field(row, &header, "correct"), "true");
        assert_eq!(field(row, &header, "exit_code"), "1");
    }

    let summary = text(&result);
    assert!(summary.contains("SEALED_SUMMARY synthetic=true tasks=3"));
    assert!(summary.contains(
        "SEALED_CATEGORY synthetic=true status=valid expected=emitted observed=emitted count=1"
    ));
    assert!(!summary.contains("expected=proved"));
    assert!(!summary.contains("observed=proved"));
    assert!(summary.contains("SEALED_KERNEL_VERDICT synthetic=true kernel_verdict=not-run count=3"));
    assert!(summary.contains(
        "SEALED_CATEGORY synthetic=true status=invalid_binary expected=refused observed=refused count=1"
    ));
    assert!(summary.contains(
        "SEALED_CATEGORY synthetic=true status=invalid_spec expected=refused observed=refused count=1"
    ));
    // The summary never emits a single merged accuracy.
    assert!(
        !summary.contains("SEALED_CORRECT synthetic=true correct="),
        "categories must not be merged:\n{summary}"
    );
}

#[test]
fn an_incorrect_acceptance_on_an_invalid_target_is_recorded_as_incorrect() {
    let tmp = Tmp::new("forced");
    let workdir = tmp.path().join("work");
    let out = tmp.path().join("out.csv");
    let result = run(
        &fixtures().join("manifest.json"),
        &workdir,
        &out,
        &[("SYNTHETIC_FORCE_PROVE", "1")],
    );

    assert!(result.status.success(), "the harness must run");
    let rows = csv_rows(&fs::read_to_string(&out).unwrap());
    let header = rows[0].clone();
    let valid = row_for(&rows, &header, VALID);
    assert_eq!(field(valid, &header, "observed_outcome"), "emitted");
    assert_eq!(field(valid, &header, "kernel_verdict"), "not-run");
    assert_eq!(field(valid, &header, "correct"), "true");

    for task in [BAD_BINARY, BAD_SPEC] {
        let row = row_for(&rows, &header, task);
        assert_eq!(
            field(row, &header, "observed_outcome"),
            "emitted",
            "the forced engine accepts"
        );
        assert_eq!(field(row, &header, "kernel_verdict"), "not-run");
        assert_eq!(
            field(row, &header, "correct"),
            "false",
            "an acceptance on an invalid target is an incorrect acceptance"
        );
    }
}

#[test]
fn a_non_synthetic_manifest_may_not_name_a_synthetic_task() {
    let tmp = Tmp::new("mixing");
    let corpus = tmp.path().join("sealed");
    copy_dir(&fixtures(), &corpus);
    let manifest = corpus.join("manifest.json");
    let manifest_text = fs::read_to_string(&manifest).unwrap().replacen(
        "\"synthetic\": true",
        "\"synthetic\": false",
        1,
    );
    fs::write(&manifest, manifest_text).unwrap();

    let workdir = tmp.path().join("work");
    let out = tmp.path().join("out.csv");
    let runlog = tmp.path().join("runlog");
    let result = run(
        &manifest,
        &workdir,
        &out,
        &[("SYNTHETIC_RUNLOG", runlog.to_str().unwrap())],
    );

    assert!(!result.status.success(), "mixed labelling must fail");
    assert_eq!(result.status.code(), Some(2), "labelling errors exit 2");
    assert!(
        text(&result).contains("synthetic"),
        "expected a synthetic-labelling refusal, got:\n{}",
        text(&result)
    );
    assert!(!runlog_exists(&runlog), "the compiler must not run");
    assert!(!out.exists(), "no results CSV may be written");
}

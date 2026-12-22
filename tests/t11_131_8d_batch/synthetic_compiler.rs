//! Ported `tests/fixtures/sealed/synthetic_compiler.py` (T11.131.8d).
//!
//! The synthetic constructor fixture is ported to a native Rust function that
//! preserves its six behavioural branches on the committed synthetic corpus and
//! bounded temporary files. It is not a compiler and proves no theorem; no
//! Python runtime is used.

use std::fs;
use std::path::Path;

use tekmerion::tools::sha256;

use crate::support::*;

struct SyntheticResult {
    code: i32,
    stdout: String,
    stderr: String,
    answer: Option<String>,
    runlog_line: Option<String>,
}

#[allow(clippy::too_many_arguments)]
fn run_synthetic_compiler(
    arch: &str,
    object_path: &Path,
    statement_path: &Path,
    out_path: &Path,
    force_prove: bool,
    runlog_path: Option<&Path>,
) -> SyntheticResult {
    let obj = fs::read(object_path).unwrap_or_default();
    let statement = fs::read(statement_path).unwrap_or_default();
    let runlog_line = runlog_path.map(|path| {
        let name = object_path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        let line = format!("RUN {arch} {name}\n");
        let mut existing = fs::read_to_string(path).unwrap_or_default();
        existing.push_str(&line);
        fs::write(path, existing).unwrap();
        line
    });
    let answer = if force_prove {
        Some(format!(
            "synthetic-forced-answer arch={} sha256={}\n",
            arch,
            sha256::hex(&obj)
        ))
    } else if !obj.starts_with(b"SEALED-SYNTHETIC-OBJECT v1\n") {
        return SyntheticResult {
            code: 1,
            stdout: String::new(),
            stderr: "refused: synthetic object header missing\n".into(),
            answer: None,
            runlog_line,
        };
    } else if !contains(&obj, b"op=add") || !contains(&obj, b"limbs=4") {
        return SyntheticResult {
            code: 1,
            stdout: String::new(),
            stderr: "refused: synthetic object is not a 4-limb add\n".into(),
            answer: None,
            runlog_line,
        };
    } else if !contains(&statement, b"statement=synthetic-add-4limb") {
        return SyntheticResult {
            code: 1,
            stdout: String::new(),
            stderr: "refused: specification does not state a 4-limb add\n".into(),
            answer: None,
            runlog_line,
        };
    } else if !contains(&statement, b"conclusion=correct") {
        return SyntheticResult {
            code: 1,
            stdout: String::new(),
            stderr: "refused: specification conclusion is not the canonical residue\n".into(),
            answer: None,
            runlog_line,
        };
    } else {
        Some(format!(
            "synthetic-answer arch={} sha256={}\n",
            arch,
            sha256::hex(&obj)
        ))
    };
    if let Some(text) = &answer {
        let parent = out_path.parent().unwrap_or_else(|| Path::new("."));
        fs::create_dir_all(parent).unwrap();
        fs::write(out_path, text).unwrap();
    }
    SyntheticResult {
        code: 0,
        stdout: String::new(),
        stderr: String::new(),
        answer,
        runlog_line,
    }
}

fn contains(haystack: &[u8], needle: &[u8]) -> bool {
    haystack.windows(needle.len()).any(|w| w == needle)
}

fn sealed_fixture(rel: &str) -> std::path::PathBuf {
    repo_root().join("tests/fixtures/sealed").join(rel)
}

#[test]
fn valid_fixture_emits_synthetic_answer_and_records_runlog() {
    let tmp = TempDir::new("synth-valid");
    let out = tmp.path().join("answer.txt");
    let runlog = tmp.path().join("runlog");
    let object = sealed_fixture("valid/object.bin");
    let statement = sealed_fixture("valid/statement.spec");
    let result = run_synthetic_compiler("arm", &object, &statement, &out, false, Some(&runlog));
    assert_eq!(result.code, 0, "{}", result.stderr);
    let digest = sha256_file(&object);
    let expected = format!("synthetic-answer arch=arm sha256={digest}\n");
    assert_eq!(result.answer.as_deref(), Some(expected.as_str()));
    assert_eq!(fs::read_to_string(&out).unwrap(), expected);
    assert_eq!(fs::read_to_string(&runlog).unwrap(), "RUN arm object.bin\n");
}

#[test]
fn force_prove_accepts_invalid_target_with_forced_answer() {
    let tmp = TempDir::new("synth-force");
    let out = tmp.path().join("answer.txt");
    let object = sealed_fixture("invalid_binary/object.bin");
    let statement = sealed_fixture("invalid_binary/statement.spec");
    let result = run_synthetic_compiler("x86", &object, &statement, &out, true, None);
    assert_eq!(result.code, 0, "{}", result.stderr);
    let expected = format!(
        "synthetic-forced-answer arch=x86 sha256={}\n",
        sha256_file(&object)
    );
    assert_eq!(fs::read_to_string(&out).unwrap(), expected);
}

#[test]
fn missing_object_header_is_refused() {
    let tmp = TempDir::new("synth-header");
    let object = write_text(tmp.path(), "bad.bin", "not a synthetic object\n");
    let statement = sealed_fixture("valid/statement.spec");
    let out = tmp.path().join("answer.txt");
    let runlog = tmp.path().join("runlog");
    let result = run_synthetic_compiler("arm", &object, &statement, &out, false, Some(&runlog));
    assert_eq!(result.code, 1);
    assert!(result.stderr.contains("synthetic object header missing"));
    assert!(!out.exists(), "refused target must not write an answer");
    assert_eq!(fs::read_to_string(&runlog).unwrap(), "RUN arm bad.bin\n");
}

#[test]
fn non_four_limb_add_object_is_refused() {
    let tmp = TempDir::new("synth-limbs");
    let object = sealed_fixture("invalid_binary/object.bin");
    let statement = sealed_fixture("invalid_binary/statement.spec");
    let out = tmp.path().join("answer.txt");
    let result = run_synthetic_compiler("arm", &object, &statement, &out, false, None);
    assert_eq!(result.code, 1);
    assert!(result.stderr.contains("not a 4-limb add"));
    assert!(!out.exists());
}

#[test]
fn invalid_statement_markers_are_refused() {
    let tmp = TempDir::new("synth-spec");
    let object = sealed_fixture("valid/object.bin");
    let out = tmp.path().join("answer.txt");
    let invalid_spec = sealed_fixture("invalid_spec/statement.spec");
    let result = run_synthetic_compiler("arm", &object, &invalid_spec, &out, false, None);
    assert_eq!(result.code, 1);
    assert!(result.stderr.contains("does not state a 4-limb add"));
    assert!(!out.exists());

    let bad_conclusion = write_text(
        tmp.path(),
        "conclusion.spec",
        "SEALED-SYNTHETIC-SPEC v1\nstatement=synthetic-add-4limb\nconclusion=wrong\n",
    );
    let result = run_synthetic_compiler("arm", &object, &bad_conclusion, &out, false, None);
    assert_eq!(result.code, 1);
    assert!(result
        .stderr
        .contains("conclusion is not the canonical residue"));
    assert!(!out.exists());
}

#[test]
fn runlog_is_optional_and_multiple_runs_append_in_order() {
    let tmp = TempDir::new("synth-runlog");
    let out = tmp.path().join("answer.txt");
    let object = sealed_fixture("valid/object.bin");
    let statement = sealed_fixture("valid/statement.spec");
    let result = run_synthetic_compiler("arm", &object, &statement, &out, false, None);
    assert_eq!(result.code, 0);
    assert!(result.runlog_line.is_none());

    let runlog = tmp.path().join("runlog");
    run_synthetic_compiler("arm", &object, &statement, &out, false, Some(&runlog));
    run_synthetic_compiler("x86", &object, &statement, &out, false, Some(&runlog));
    assert_eq!(
        fs::read_to_string(&runlog).unwrap(),
        "RUN arm object.bin\nRUN x86 object.bin\n"
    );
}

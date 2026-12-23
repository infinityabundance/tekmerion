//! T11.136.7 tests: fixture refresh requires a written reason per file,
//! refuses protected/.py paths and missing reasons, and never refreshes
//! silently.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};

use tekmerion::tools::fixture_refresh as fr;
use tekmerion::tools::json::{self, Json};

static COUNTER: AtomicU64 = AtomicU64::new(0);

struct TempDir(PathBuf);
impl TempDir {
    fn new(tag: &str) -> TempDir {
        let path = std::env::temp_dir().join(format!(
            "tekmerion-t11-136-7-{tag}-{}-{}",
            std::process::id(),
            COUNTER.fetch_add(1, Ordering::SeqCst)
        ));
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).unwrap();
        TempDir(path)
    }
    fn path(&self) -> &Path {
        &self.0
    }
}
impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn entry_json(target: &str, source: Option<&str>, content: Option<&str>, reason: &str) -> Json {
    let mut pairs: Vec<(&str, Json)> = vec![
        ("target", Json::Str(target.to_string())),
        ("reason", Json::Str(reason.to_string())),
    ];
    if let Some(source) = source {
        pairs.push(("source", Json::Str(source.to_string())));
    }
    if let Some(content) = content {
        pairs.push(("content", Json::Str(content.to_string())));
    }
    Json::object(pairs)
}

fn manifest_bytes(entries: Vec<Json>) -> Vec<u8> {
    let doc = Json::object([
        ("schema", Json::Str(fr::SCHEMA.to_string())),
        ("task", Json::Str(fr::TASK.to_string())),
        ("refreshes", Json::Arr(entries)),
    ]);
    json::encode(&doc).into_bytes()
}

fn run(args: &[&str], cwd: &Path) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_fixture_refresh"))
        .args(args)
        .current_dir(cwd)
        .output()
        .expect("run fixture_refresh")
}

fn make_fixture(tag: &str) -> (TempDir, PathBuf) {
    let tmp = TempDir::new(tag);
    let target_dir = tmp.path().join("tests/fixtures/t11_136_7_demo");
    let source_dir = tmp.path().join("tests/fixtures/t11_136_7_sources");
    fs::create_dir_all(&target_dir).unwrap();
    fs::create_dir_all(&source_dir).unwrap();
    let target = target_dir.join("output.txt");
    fs::write(&target, b"old bytes\n").unwrap();
    fs::write(source_dir.join("output.txt"), b"new bytes\n").unwrap();
    (tmp, target)
}

#[test]
fn committed_manifest_records_five_reasons_and_checks_clean() {
    let root = repo_root();
    let manifest_path = root.join(fr::DEFAULT_MANIFEST_REL);
    let bytes = fs::read(&manifest_path).expect("committed manifest");
    let entries = fr::parse_manifest(&bytes).expect("valid committed manifest");
    assert_eq!(entries.len(), 12);
    let mut targets: Vec<String> = entries.iter().map(|entry| entry.target.clone()).collect();
    targets.sort();
    assert_eq!(
        targets,
        vec![
            "tests/fixtures/t11_131_2a/failure_store_verify.txt",
            "tests/fixtures/t11_131_2b/generation_ed.csv",
            "tests/fixtures/t11_131_3/memory_ledger/adjudicate.stdout",
            "tests/fixtures/t11_131_3/memory_ledger/build.stdout",
            "tests/fixtures/t11_131_3/memory_ledger/check.stdout",
            "tests/fixtures/t11_131_3/memory_ledger/ledger.expected.json",
            "tests/fixtures/t11_131_3/memory_ledger/ledger.expected.md",
            "tests/fixtures/t11_131_3/performance_ambitions_report/out.json",
            "tests/fixtures/t11_131_3/performance_ambitions_report/out.md",
            "tests/fixtures/t11_131_4/benchmark/expected_script_sha256.txt",
            "tests/fixtures/t11_131_6a/sealed/attempt2_prereg/expected.json",
            "tests/fixtures/t11_131_7h/xcii708_report.json",
        ]
    );
    let original_five = [
        "tests/fixtures/t11_131_2a/failure_store_verify.txt",
        "tests/fixtures/t11_131_2b/generation_ed.csv",
        "tests/fixtures/t11_131_4/benchmark/expected_script_sha256.txt",
        "tests/fixtures/t11_131_6a/sealed/attempt2_prereg/expected.json",
        "tests/fixtures/t11_131_7h/xcii708_report.json",
    ];
    for entry in &entries {
        assert!(!entry.reason.trim().is_empty(), "{}", entry.target);
        if original_five.contains(&entry.target.as_str()) {
            assert!(
                entry
                    .reason
                    .contains("246e1c006ed785c844abd6b7935b4fbef1a7ac67"),
                "reason must cite the full-suite repair commit: {}",
                entry.target
            );
        }
        assert!(entry.source.is_some() ^ entry.content.is_some());
    }
    let out = run(&["--root", root.to_str().unwrap(), "--check"], &root);
    assert_eq!(
        out.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(
        stdout.contains("fixture_refresh: OK entries=12"),
        "{stdout}"
    );
    assert!(stdout.contains("target=tests/fixtures/t11_131_2a/failure_store_verify.txt"));
    assert!(
        stdout.contains("target=tests/fixtures/t11_131_6a/sealed/attempt2_prereg/expected.json")
    );
}

#[test]
fn apply_and_check_from_source_and_content() {
    let (tmp, target) = make_fixture("apply");
    let root = tmp.path();
    let manifest = manifest_bytes(vec![
        entry_json(
            "tests/fixtures/t11_136_7_demo/output.txt",
            Some("tests/fixtures/t11_136_7_sources/output.txt"),
            None,
            "refresh demo output from recorded source",
        ),
        entry_json(
            "tests/fixtures/t11_136_7_demo/inline.txt",
            None,
            Some("inline fixture bytes\n"),
            "add inline fixture bytes with a written reason",
        ),
    ]);
    let manifest_path = root.join("manifest.json");
    fs::write(&manifest_path, &manifest).unwrap();

    // No mode is refused and writes nothing.
    let silent = run(
        &[
            "--root",
            root.to_str().unwrap(),
            "--manifest",
            "manifest.json",
        ],
        root,
    );
    assert_eq!(silent.status.code(), Some(2));
    assert_eq!(fs::read(&target).unwrap(), b"old bytes\n");

    let apply = run(
        &[
            "--root",
            root.to_str().unwrap(),
            "--manifest",
            "manifest.json",
            "--apply",
        ],
        root,
    );
    assert_eq!(
        apply.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&apply.stderr)
    );
    let stdout = String::from_utf8_lossy(&apply.stdout);
    assert!(
        stdout.contains("fixture_refresh: updated target=tests/fixtures/t11_136_7_demo/output.txt")
    );
    assert!(stdout.contains("fixture_refresh: reason=refresh demo output from recorded source"));
    assert!(stdout.contains("fixture_refresh: applied entries=2 updated=2 unchanged=0"));
    assert_eq!(fs::read(&target).unwrap(), b"new bytes\n");
    assert_eq!(
        fs::read(root.join("tests/fixtures/t11_136_7_demo/inline.txt")).unwrap(),
        b"inline fixture bytes\n"
    );

    let check = run(
        &[
            "--root",
            root.to_str().unwrap(),
            "--manifest",
            "manifest.json",
            "--check",
        ],
        root,
    );
    assert_eq!(
        check.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&check.stderr)
    );
    let stdout = String::from_utf8_lossy(&check.stdout);
    assert!(stdout.contains("fixture_refresh: OK entries=2"));

    // Re-applying is idempotent and reported unchanged, not silent.
    let again = run(
        &[
            "--root",
            root.to_str().unwrap(),
            "--manifest",
            "manifest.json",
            "--apply",
        ],
        root,
    );
    assert_eq!(again.status.code(), Some(0));
    assert!(String::from_utf8_lossy(&again.stdout)
        .contains("fixture_refresh: applied entries=2 updated=0 unchanged=2"));

    // Drift is detected by --check and not repaired by it.
    fs::write(&target, b"drifted\n").unwrap();
    let drift = run(
        &[
            "--root",
            root.to_str().unwrap(),
            "--manifest",
            "manifest.json",
            "--check",
        ],
        root,
    );
    assert_eq!(drift.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&drift.stdout)
        .contains("fixture_refresh: DRIFT target=tests/fixtures/t11_136_7_demo/output.txt"));
    assert_eq!(fs::read(&target).unwrap(), b"drifted\n");
}

#[test]
fn parse_manifest_refuses_missing_reason_bad_paths_and_ambiguity() {
    let target = "tests/fixtures/t11_136_7_demo/output.txt";
    let source = "tests/fixtures/t11_136_7_sources/output.txt";
    let cases: Vec<(&str, Vec<Json>)> = vec![
        (
            "missing reason",
            vec![entry_json(target, Some(source), None, "")],
        ),
        (
            "whitespace reason",
            vec![entry_json(target, Some(source), None, "   \t\n")],
        ),
        (
            "missing source and content",
            vec![entry_json(target, None, None, "reason")],
        ),
        (
            "both source and content",
            vec![entry_json(target, Some(source), Some("inline"), "reason")],
        ),
        (
            "protected bench target",
            vec![entry_json(
                "tests/fixtures/.bench/not-allowed.txt",
                None,
                Some("x"),
                "reason",
            )],
        ),
        (
            "absolute target",
            vec![entry_json(
                "/tmp/not-allowed.txt",
                None,
                Some("x"),
                "reason",
            )],
        ),
        (
            "parent traversal target",
            vec![entry_json(
                "tests/fixtures/../outside.txt",
                None,
                Some("x"),
                "reason",
            )],
        ),
        (
            "python target",
            vec![entry_json(
                "tests/fixtures/t11_136_7_demo/script.py",
                None,
                Some("x"),
                "reason",
            )],
        ),
        (
            "python source",
            vec![entry_json(
                target,
                Some("tests/fixtures/t11_136_7_sources/tool.py"),
                None,
                "reason",
            )],
        ),
        (
            "answer text target",
            vec![entry_json(
                "tests/fixtures/t11_136_7_demo/answer.fed",
                None,
                Some("x"),
                "reason",
            )],
        ),
        (
            "protected consultation log target",
            vec![entry_json(
                "tests/fixtures/research/axis-a/proof-consultations.jsonl",
                None,
                Some("x"),
                "reason",
            )],
        ),
        (
            "target outside fixtures",
            vec![entry_json(
                "research/not-a-fixture.txt",
                None,
                Some("x"),
                "reason",
            )],
        ),
        (
            "duplicate target",
            vec![
                entry_json(target, Some(source), None, "first reason"),
                entry_json(target, Some(source), None, "second reason"),
            ],
        ),
    ];
    for (name, entries) in cases {
        let bytes = manifest_bytes(entries);
        let error = fr::parse_manifest(&bytes).expect_err(name);
        assert!(!error.is_empty(), "{name}");
    }
    // Empty array, wrong schema and malformed JSON are refused directly too.
    assert!(fr::parse_manifest(&manifest_bytes(vec![])).is_err());
    assert!(fr::parse_manifest(b"{not json").is_err());
    let wrong_schema = Json::object([
        ("schema", Json::Str("bad/1".to_string())),
        (
            "refreshes",
            Json::Arr(vec![entry_json(target, Some(source), None, "reason")]),
        ),
    ]);
    assert!(fr::parse_manifest(json::encode(&wrong_schema).as_bytes()).is_err());
}

#[test]
fn plan_refuses_protected_paths_and_bad_manifest_before_any_write() {
    let (tmp, target) = make_fixture("refuse");
    let root = tmp.path();
    // First entry is valid, second has no reason: plan/apply must not write
    // the first target.
    let manifest = manifest_bytes(vec![
        entry_json(
            "tests/fixtures/t11_136_7_demo/output.txt",
            Some("tests/fixtures/t11_136_7_sources/output.txt"),
            None,
            "valid first entry",
        ),
        entry_json(
            "tests/fixtures/t11_136_7_demo/inline.txt",
            None,
            Some("x"),
            "",
        ),
    ]);
    assert!(fr::apply_refresh(root, &manifest).is_err());
    assert_eq!(fs::read(&target).unwrap(), b"old bytes\n");

    // The plan rejects a protected .bench source even if the target is valid.
    let protected_source = manifest_bytes(vec![entry_json(
        "tests/fixtures/t11_136_7_demo/output.txt",
        Some(".bench/s2n-bignum/arm/proofs/x.txt"),
        None,
        "reason",
    )]);
    assert!(fr::parse_manifest(&protected_source).is_err());

    // A missing source file fails during planning and leaves the target alone.
    let missing_source = manifest_bytes(vec![entry_json(
        "tests/fixtures/t11_136_7_demo/output.txt",
        Some("tests/fixtures/t11_136_7_sources/missing.txt"),
        None,
        "reason",
    )]);
    let err = fr::apply_refresh(root, &missing_source).unwrap_err();
    assert!(err.contains("source file is missing"), "{err}");
    assert_eq!(fs::read(&target).unwrap(), b"old bytes\n");
}

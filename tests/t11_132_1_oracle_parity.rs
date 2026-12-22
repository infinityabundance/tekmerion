//! T11.132.1-T11.132.3 tests: frozen Python oracle manifest/freeze guard and
//! the pure canonicalization/comparison helpers used by the differential replay
//! harness.
//!
//! These tests never spawn Python. They run the native `oracle_parity` binary
//! and library helpers, and exercise negative fixtures in temporary directories.

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};

use tekmerion::tools::json::{self, Json};
use tekmerion::tools::oracle_parity::{
    canonical_decision_record, compare_redteam_documents, parse_manifest_text, verify_freeze,
    Manifest, DECISION_FIELDS, MANIFEST_REL, MANIFEST_SCHEMA, REQUIRED_ORACLES,
    RETENTION_PERMANENT,
};
use tekmerion::tools::py_json::J;
use tekmerion::tools::sha256;

static COUNTER: AtomicU64 = AtomicU64::new(0);

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

struct TempDir {
    path: PathBuf,
}

impl TempDir {
    fn new(label: &str) -> TempDir {
        let path = std::env::temp_dir().join(format!(
            "tekmerion-t11-132-1-{label}-{}-{}",
            std::process::id(),
            COUNTER.fetch_add(1, Ordering::SeqCst)
        ));
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).unwrap();
        TempDir { path }
    }

    fn path(&self) -> &Path {
        &self.path
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.path);
    }
}

fn write_bytes(root: &Path, rel: &str, data: &[u8]) {
    let path = root.join(rel);
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).unwrap();
    }
    fs::write(&path, data).unwrap();
}

fn write_text(root: &Path, rel: &str, text: &str) {
    write_bytes(root, rel, text.as_bytes());
}

fn run_oracle_cli(args: &[String]) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_oracle_parity"))
        .args(args)
        .output()
        .expect("run oracle_parity")
}

fn minimal_oracle_entry(
    path: &str,
    bytes: &[u8],
    extra: Option<(&str, J)>,
) -> Vec<(&'static str, J)> {
    let mut members: Vec<(&'static str, J)> = vec![
        ("path", J::str(path)),
        ("sha256", J::str(sha256::hex(bytes))),
        ("bytes", J::int(bytes.len() as i64)),
        ("role", J::str("test oracle")),
        (
            "native_counterpart",
            J::obj(vec![
                ("module", J::str("src/tools/foo.rs")),
                ("binary", J::str("src/bin/foo.rs")),
            ]),
        ),
        ("retention", J::str(RETENTION_PERMANENT)),
        ("real_repo_replay", J::bool(true)),
        ("notes", J::str("synthetic freeze-guard fixture")),
    ];
    if let Some((key, value)) = extra {
        if let Some(existing) = members.iter_mut().find(|(name, _)| *name == key) {
            existing.1 = value;
        } else {
            members.push((Box::leak(key.to_string().into_boxed_str()), value));
        }
    }
    members
}

fn manifest_text(entries: Vec<J>) -> String {
    let doc = J::obj(vec![
        ("schema", J::str(MANIFEST_SCHEMA)),
        ("task", J::str("T11.132.1-test")),
        ("title", J::str("synthetic oracle manifest")),
        ("retention_policy", J::str("test-only frozen oracle policy")),
        ("oracles", J::Arr(entries)),
    ]);
    format!("{}\n", doc.dumps_pretty(2, false, false))
}

struct Fixture {
    _tmp: TempDir,
    root: PathBuf,
}

fn fixture() -> Fixture {
    let tmp = TempDir::new("fixture");
    let root = tmp.path().to_path_buf();
    write_text(&root, "tools/foo.py", "print('oracle')\n");
    write_text(&root, "src/tools/foo.rs", "pub fn run() {}\n");
    write_text(&root, "src/bin/foo.rs", "fn main() {}\n");
    let bytes = fs::read(root.join("tools/foo.py")).unwrap();
    let entry = J::obj(minimal_oracle_entry("tools/foo.py", &bytes, None));
    write_text(&root, "manifest.json", &manifest_text(vec![entry]));
    Fixture { _tmp: tmp, root }
}

fn write_manifest(root: &Path, entries: Vec<J>) {
    write_text(root, "manifest.json", &manifest_text(entries));
}

fn minimal_oracle_j(root: &Path, path: &str) -> J {
    let bytes = fs::read(root.join(path)).unwrap();
    J::obj(minimal_oracle_entry(path, &bytes, None))
}

fn attack(id: &str, outcome: &str, command: &str, excerpt: &str, extra: Option<(&str, J)>) -> J {
    let mut members: Vec<(String, J)> = vec![
        ("id".into(), J::str(id)),
        ("category".into(), J::str("resource_exhaustion")),
        ("target".into(), J::str("tools/example.py")),
        ("attack".into(), J::str("synthetic attack")),
        ("expected_refusal".into(), J::str("refused")),
        ("actual_rc".into(), J::int(1)),
        ("actual_outcome".into(), J::str(outcome)),
        ("refused".into(), J::bool(true)),
        ("command".into(), J::str(command)),
        ("evidence_excerpt".into(), J::str(excerpt)),
        (
            "evidence_sha256".into(),
            J::str(sha256::hex(excerpt.as_bytes())),
        ),
    ];
    if let Some((key, value)) = extra {
        if let Some(existing) = members.iter_mut().find(|(name, _)| name == key) {
            existing.1 = value;
        } else {
            members.push((key.to_string(), value));
        }
    }
    J::Obj(members)
}

fn report(attacks: Vec<J>, all_refused: bool) -> J {
    J::obj(vec![
        ("schema", J::str("tekmerion.test-redteam/v1")),
        ("network", J::bool(false)),
        ("deterministic", J::bool(true)),
        ("all_refused", J::bool(all_refused)),
        (
            "counts",
            J::obj(vec![("total", J::int(attacks.len() as i64))]),
        ),
        ("attacks", J::Arr(attacks)),
    ])
}

// ---------------------------------------------------------------------------
// Real repository manifest + freeze guard
// ---------------------------------------------------------------------------

#[test]
fn manifest_schema_and_real_repository_freeze_guard() {
    let root = repo_root();
    let manifest_path = root.join(MANIFEST_REL);
    let text = fs::read_to_string(&manifest_path).expect("manifest exists");
    let manifest: Manifest = tekmerion::tools::oracle_parity::parse_manifest_text(&text)
        .unwrap_or_else(|errs| panic!("manifest parse failed: {errs:?}"));
    assert_eq!(manifest.schema, MANIFEST_SCHEMA);
    assert_eq!(manifest.task, "T11.132.1");
    assert!(!manifest.retention_policy.is_empty());
    assert!(manifest.oracles.len() >= REQUIRED_ORACLES.len());
    let paths: BTreeSet<&str> = manifest.oracles.iter().map(|e| e.path.as_str()).collect();
    assert_eq!(paths.len(), manifest.oracles.len(), "duplicate oracle path");
    for required in REQUIRED_ORACLES {
        assert!(paths.contains(required), "manifest missing {required}");
    }
    for entry in &manifest.oracles {
        assert_eq!(entry.retention, RETENTION_PERMANENT, "{}", entry.path);
        assert_eq!(entry.sha256.len(), 64, "{}", entry.path);
        assert!(entry.bytes > 0, "{}", entry.path);
        assert!(root.join(&entry.path).is_file(), "{}", entry.path);
        assert!(
            root.join(&entry.native_module).is_file(),
            "{} native module",
            entry.path
        );
        assert!(
            root.join(&entry.native_binary).is_file(),
            "{} native binary",
            entry.path
        );
    }
    // The real-repo harness must not be allowed to run answer-reading oracles
    // against the real repository.
    for path in [
        "tools/answer_self_containment.py",
        "tools/self_containment_replay.py",
        "tools/proof_access.py",
    ] {
        let entry = manifest.find(path).unwrap();
        assert!(
            !entry.real_repo_replay,
            "{path} must not replay on real repo"
        );
    }

    let report = verify_freeze(&root, Path::new(MANIFEST_REL));
    assert!(
        report.ok(),
        "real repository freeze failed: {:?}",
        report.problems
    );
    assert_eq!(report.oracle_count, manifest.oracles.len());
    assert_eq!(report.entries.len(), manifest.oracles.len());

    let args = vec![
        "--verify-freeze".to_string(),
        "--root".to_string(),
        root.to_string_lossy().into_owned(),
        "--manifest".to_string(),
        MANIFEST_REL.to_string(),
    ];
    let output = run_oracle_cli(&args);
    assert!(
        output.status.success(),
        "stderr={}",
        String::from_utf8_lossy(&output.stderr)
    );
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("ORACLE_PARITY_FREEZE_OK"), "{stdout}");
    assert!(
        stdout.contains(&format!("oracles={}", manifest.oracles.len())),
        "{stdout}"
    );
    assert!(stdout.contains(&format!("manifest_sha256={}", report.manifest_sha256)));
}

// ---------------------------------------------------------------------------
// Tampered / missing / malformed freeze-guard fixtures
// ---------------------------------------------------------------------------

#[test]
fn freeze_guard_accepts_clean_fixture_and_refuses_tampering() {
    let f = fixture();
    let clean = verify_freeze(&f.root, Path::new("manifest.json"));
    assert!(clean.ok(), "{:?}", clean.problems);
    assert_eq!(clean.oracle_count, 1);
    assert_eq!(clean.entries.len(), 1);

    // CLI success on the clean fixture.
    let cli_args = vec![
        "--verify-freeze".to_string(),
        "--root".to_string(),
        f.root.to_string_lossy().into_owned(),
        "--manifest".to_string(),
        "manifest.json".to_string(),
    ];
    let clean_output = run_oracle_cli(&cli_args);
    assert!(
        clean_output.status.success(),
        "{}",
        String::from_utf8_lossy(&clean_output.stderr)
    );
    assert!(String::from_utf8_lossy(&clean_output.stdout).contains("ORACLE_PARITY_FREEZE_OK"));

    // Tamper the oracle bytes (changes size and SHA-256).
    write_text(
        &f.root,
        "tools/foo.py",
        "print('tampered oracle content')\n",
    );
    let tampered = verify_freeze(&f.root, Path::new("manifest.json"));
    assert!(!tampered.ok());
    let codes: Vec<&str> = tampered.problems.iter().map(|p| p.code.as_str()).collect();
    assert!(codes.contains(&"oracle-bytes-mismatch"), "{codes:?}");
    assert!(codes.contains(&"oracle-sha256-mismatch"), "{codes:?}");
    let cli_tampered = run_oracle_cli(&cli_args);
    assert_eq!(cli_tampered.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&cli_tampered.stderr)
        .contains("ORACLE_PARITY_FREEZE_ERROR oracle-sha256-mismatch"));

    // Same byte count but different content is still refused by SHA-256.
    let original = "print('oracle')\n";
    let same_len_tamper = "print('oraclf')\n";
    assert_eq!(original.len(), same_len_tamper.len());
    write_text(&f.root, "tools/foo.py", same_len_tamper);
    let same_len = verify_freeze(&f.root, Path::new("manifest.json"));
    assert!(!same_len.ok());
    assert!(same_len
        .problems
        .iter()
        .any(|p| p.code == "oracle-sha256-mismatch"));

    // Restore the oracle, then test missing oracle and missing native counterpart.
    write_text(&f.root, "tools/foo.py", original);
    assert!(verify_freeze(&f.root, Path::new("manifest.json")).ok());
    fs::remove_file(f.root.join("tools/foo.py")).unwrap();
    let missing = verify_freeze(&f.root, Path::new("manifest.json"));
    assert!(missing.problems.iter().any(|p| p.code == "oracle-missing"));
    write_text(&f.root, "tools/foo.py", original);
    fs::remove_file(f.root.join("src/tools/foo.rs")).unwrap();
    let missing_native = verify_freeze(&f.root, Path::new("manifest.json"));
    assert!(missing_native
        .problems
        .iter()
        .any(|p| p.code == "native-module-missing"));
}

#[test]
fn freeze_guard_refuses_malformed_manifest_shapes() {
    let f = fixture();
    // Malformed JSON.
    write_text(&f.root, "manifest.json", "{ not valid json");
    let malformed = verify_freeze(&f.root, Path::new("manifest.json"));
    assert!(!malformed.ok());
    assert!(malformed
        .problems
        .iter()
        .any(|p| p.code == "manifest-malformed"));
    let cli_malformed = run_oracle_cli(&[
        "--verify-freeze".to_string(),
        "--root".to_string(),
        f.root.to_string_lossy().into_owned(),
        "--manifest".to_string(),
        "manifest.json".to_string(),
    ]);
    assert!(!cli_malformed.status.success());

    // Wrong schema.
    let bad_schema = J::obj(vec![
        ("schema", J::str("tekmerion.rust-oracle-parity/999")),
        ("task", J::str("T11.132.1-test")),
        ("title", J::str("bad")),
        ("retention_policy", J::str("bad")),
        (
            "oracles",
            J::Arr(vec![minimal_oracle_j(&f.root, "tools/foo.py")]),
        ),
    ]);
    write_text(
        &f.root,
        "manifest.json",
        &format!("{}\n", bad_schema.dumps_pretty(2, false, false)),
    );
    let schema_report = verify_freeze(&f.root, Path::new("manifest.json"));
    assert!(!schema_report.ok());

    // Declared byte count mismatch (tampered manifest field).
    let bytes = fs::read(f.root.join("tools/foo.py")).unwrap();
    let entry = J::obj(minimal_oracle_entry(
        "tools/foo.py",
        &bytes,
        Some(("bytes", J::int(bytes.len() as i64 + 1))),
    ));
    write_manifest(&f.root, vec![entry]);
    let bytes_report = verify_freeze(&f.root, Path::new("manifest.json"));
    assert!(bytes_report
        .problems
        .iter()
        .any(|p| p.code == "oracle-bytes-mismatch"));

    // Duplicate oracle path.
    let duplicate = minimal_oracle_j(&f.root, "tools/foo.py");
    let duplicate_text = manifest_text(vec![duplicate.clone(), duplicate]);
    assert!(
        tekmerion::tools::oracle_parity::parse_manifest_text(&duplicate_text)
            .err()
            .unwrap()
            .iter()
            .any(|e| e.contains("manifest-duplicate-path")),
        "duplicate path must be refused"
    );

    // Unknown retention and unknown key are malformed.
    let bad_retention = J::obj(minimal_oracle_entry(
        "tools/foo.py",
        &bytes,
        Some(("retention", J::str("delete-me-after-parity"))),
    ));
    assert!(
        tekmerion::tools::oracle_parity::parse_manifest_text(&manifest_text(vec![bad_retention]))
            .is_err()
    );
    let bad_key = J::obj(minimal_oracle_entry(
        "tools/foo.py",
        &bytes,
        Some(("retention_override", J::bool(true))),
    ));
    assert!(
        tekmerion::tools::oracle_parity::parse_manifest_text(&manifest_text(vec![bad_key]))
            .is_err()
    );

    // Unsafe oracle path.
    let bad_path = J::obj(minimal_oracle_entry("../tools/escape.py", &bytes, None));
    assert!(
        tekmerion::tools::oracle_parity::parse_manifest_text(&manifest_text(vec![bad_path]))
            .is_err()
    );
}

/// T11.131.9: the frozen support modules restored as the minimal transitive
/// import/invocation closure of the frozen redteam oracles must stay retained,
/// hash-verified, absent from the deletion ledger, ported in the inventory,
/// marked frozen-oracle-retained in the acceptance matrix, and allowlisted by
/// the no-new-Python gate.
#[test]
fn frozen_support_modules_are_retained_verified_and_not_deleted() {
    let root = repo_root();
    let text = fs::read_to_string(root.join(MANIFEST_REL)).expect("manifest exists");
    let manifest: Manifest =
        parse_manifest_text(&text).unwrap_or_else(|errs| panic!("manifest parse failed: {errs:?}"));
    let support: Vec<_> = manifest
        .oracles
        .iter()
        .filter(|entry| entry.support_module)
        .collect();
    assert!(
        !support.is_empty(),
        "expected restored frozen support modules in the manifest"
    );
    for entry in &support {
        assert!(!entry.real_repo_replay, "{}", entry.path);
        assert_eq!(entry.retention, RETENTION_PERMANENT, "{}", entry.path);
        let bytes =
            fs::read(root.join(&entry.path)).unwrap_or_else(|e| panic!("{}: {e}", entry.path));
        assert_eq!(sha256::hex(&bytes), entry.sha256, "{}", entry.path);
        assert_eq!(bytes.len() as u64, entry.bytes, "{}", entry.path);
        assert!(root.join(&entry.native_module).is_file(), "{}", entry.path);
        assert!(root.join(&entry.native_binary).is_file(), "{}", entry.path);
    }
    let report = verify_freeze(&root, Path::new(MANIFEST_REL));
    assert!(
        report.ok(),
        "real repository freeze failed: {:?}",
        report.problems
    );

    let deletions_doc =
        json::parse(&fs::read(root.join("research/rust-port-deletions.json")).unwrap())
            .expect("parse deletion ledger");
    let deletion_paths: BTreeSet<String> = deletions_doc
        .get("deletions")
        .and_then(Json::as_array)
        .unwrap()
        .iter()
        .filter_map(|entry| entry.get("path").and_then(Json::as_str))
        .map(str::to_string)
        .collect();
    for entry in &manifest.oracles {
        assert!(
            !deletion_paths.contains(&entry.path),
            "frozen manifest entry is listed as deleted: {}",
            entry.path
        );
    }

    let inventory = json::parse(&fs::read(root.join("research/rust-port-inventory.json")).unwrap())
        .expect("parse inventory");
    let inv_rows = inventory.get("files").and_then(Json::as_array).unwrap();
    let acceptance =
        json::parse(&fs::read(root.join("research/rust-port-acceptance-matrix.json")).unwrap())
            .expect("parse acceptance matrix");
    let acc_rows = acceptance.get("rows").and_then(Json::as_array).unwrap();
    for entry in &support {
        let row = inv_rows
            .iter()
            .find(|row| row.get("path").and_then(Json::as_str) == Some(entry.path.as_str()))
            .unwrap_or_else(|| panic!("missing inventory row for {}", entry.path));
        assert_eq!(row.get("status").and_then(Json::as_str), Some("ported"));
        let acc_row = acc_rows
            .iter()
            .find(|row| row.get("path").and_then(Json::as_str) == Some(entry.path.as_str()))
            .unwrap_or_else(|| panic!("missing acceptance row for {}", entry.path));
        assert_eq!(
            acc_row.get("frozen_oracle").and_then(Json::as_bool),
            Some(true),
            "{}",
            entry.path
        );
        assert_eq!(
            acc_row.get("retirement_state").and_then(Json::as_str),
            Some("frozen-oracle-retained"),
            "{}",
            entry.path
        );
    }

    let gate = Command::new(env!("CARGO_BIN_EXE_python_runtime_gate"))
        .args(["--root", root.to_str().unwrap(), "--list-exceptions"])
        .output()
        .expect("run python_runtime_gate");
    assert!(
        gate.status.success(),
        "python_runtime_gate failed: {}",
        String::from_utf8_lossy(&gate.stderr)
    );
    assert!(
        String::from_utf8_lossy(&gate.stdout).contains("PYTHON_RUNTIME_GATE_OK"),
        "{}",
        String::from_utf8_lossy(&gate.stdout)
    );
    assert!(
        String::from_utf8_lossy(&gate.stdout).contains("exceptions=0"),
        "{}",
        String::from_utf8_lossy(&gate.stdout)
    );
}

// ---------------------------------------------------------------------------
// Pure canonicalization / comparison helpers
// ---------------------------------------------------------------------------

#[test]
fn canonical_decision_record_is_order_insensitive_and_field_sensitive() {
    let mut a_members = Vec::new();
    for field in DECISION_FIELDS {
        let value = match *field {
            "actual_rc" | "refused" => {
                if *field == "actual_rc" {
                    J::int(1)
                } else {
                    J::bool(true)
                }
            }
            _ => J::str(format!("value-{field}")),
        };
        a_members.push(((*field).to_string(), value));
    }
    let a = J::Obj(a_members.clone());
    let mut b_members = a_members.clone();
    b_members.reverse();
    let b = J::Obj(b_members);
    assert_eq!(
        canonical_decision_record(&a),
        canonical_decision_record(&b),
        "canonical decision record must sort keys"
    );
    let mut c_members = a_members;
    if let Some((_, value)) = c_members.iter_mut().find(|(k, _)| k == "actual_outcome") {
        *value = J::str("different-outcome");
    }
    let c = J::Obj(c_members);
    assert_ne!(
        canonical_decision_record(&a),
        canonical_decision_record(&c),
        "decision field change must change canonical bytes"
    );
    let missing = J::Obj(vec![("id".to_string(), J::str("only-id"))]);
    assert!(canonical_decision_record(&missing).is_none());
}

#[test]
fn redteam_comparator_allows_only_documented_raw_differences() {
    let py_excerpt_mem = "cap.sh: ... Traceback (most recent call last): MemoryError cap.sh: ...";
    let rs_excerpt_mem = "cap.sh: ... MemoryError: unable to allocate 268435456 bytes cap.sh: ...";
    let common_excerpt = "sealed: refused: token";
    let py_attacks = vec![
        attack(
            "rx-cap-memory-exhaustion",
            "rc=1 refused",
            "python3 tools/cap.sh ...",
            py_excerpt_mem,
            None,
        ),
        attack(
            "other-attack",
            "rc=4 refused",
            "python3 tools/example.py --x",
            common_excerpt,
            None,
        ),
    ];
    let rs_attacks = vec![
        attack(
            "rx-cap-memory-exhaustion",
            "rc=1 refused",
            "target/debug/example --alloc-probe ...",
            rs_excerpt_mem,
            None,
        ),
        attack(
            "other-attack",
            "rc=4 refused",
            "target/debug/example --x",
            common_excerpt,
            None,
        ),
    ];
    let py_report = report(py_attacks, true);
    let rs_report = report(rs_attacks, true);
    let cmp = compare_redteam_documents(&py_report, &rs_report, "redteam_corpus");
    assert!(cmp.mismatches.is_empty(), "{:?}", cmp.mismatches);
    assert!(cmp.canonical_equal);
    assert!(cmp.attack_order_equal);
    assert!(cmp.top_level_equal);
    assert!(cmp.counts_equal);
    assert_eq!(cmp.attacks_total, 2);
    assert_eq!(cmp.attacks_refused, 2);
    assert_eq!(cmp.command_diffs, 2);
    assert_eq!(cmp.excerpt_exact, 1);
    assert_eq!(cmp.excerpt_documented, 1);
    assert_eq!(cmp.evidence_sha_diffs, 1);
    assert_eq!(cmp.python_decision_sha256, cmp.native_decision_sha256);
    assert!(cmp
        .diffs
        .iter()
        .any(|d| d.attack_id == "rx-cap-memory-exhaustion"
            && d.field == "evidence_excerpt"
            && d.classification == "documented-exception"));
    assert!(cmp.diffs.iter().any(|d| d.attack_id == "other-attack"
        && d.field == "command"
        && d.classification == "documented-command-surface"));
    assert!(cmp
        .diffs
        .iter()
        .filter(|d| d.field != "command")
        .all(|d| d.attack_id == "rx-cap-memory-exhaustion"
            && (d.classification == "documented-exception"
                || d.classification == "documented-exception-sha256")));

    // Any NEW evidence_excerpt difference fails closed.
    let new_excerpt_rs = vec![
        attack(
            "rx-cap-memory-exhaustion",
            "rc=1 refused",
            "target/debug/example --alloc-probe ...",
            rs_excerpt_mem,
            None,
        ),
        attack(
            "other-attack",
            "rc=4 refused",
            "target/debug/example --x",
            "UNEXPECTED NEW EXCERPT",
            None,
        ),
    ];
    let new_cmp =
        compare_redteam_documents(&py_report, &report(new_excerpt_rs, true), "redteam_corpus");
    assert!(!new_cmp.mismatches.is_empty());
    assert!(new_cmp
        .mismatches
        .iter()
        .any(|m| m.contains("unexpected evidence_excerpt difference")));

    // A documented-exception id with non-matching text is still unexpected.
    let bad_documented_rs = vec![
        attack(
            "rx-cap-memory-exhaustion",
            "rc=1 refused",
            "target/debug/example --alloc-probe ...",
            "some other MemoryError prose without the old traceback marker",
            None,
        ),
        attack(
            "other-attack",
            "rc=4 refused",
            "target/debug/example --x",
            common_excerpt,
            None,
        ),
    ];
    let bad_cmp = compare_redteam_documents(
        &py_report,
        &report(bad_documented_rs, true),
        "redteam_corpus",
    );
    assert!(!bad_cmp.mismatches.is_empty());

    // A decision-field change fails canonical equality.
    let decision_diff_rs = vec![
        attack(
            "rx-cap-memory-exhaustion",
            "rc=1 DIFFERENT",
            "target/debug/example --alloc-probe ...",
            rs_excerpt_mem,
            None,
        ),
        attack(
            "other-attack",
            "rc=4 refused",
            "target/debug/example --x",
            common_excerpt,
            None,
        ),
    ];
    let decision_cmp = compare_redteam_documents(
        &py_report,
        &report(decision_diff_rs, true),
        "redteam_corpus",
    );
    assert!(!decision_cmp.canonical_equal);
    assert_ne!(
        decision_cmp.python_decision_sha256,
        decision_cmp.native_decision_sha256
    );
    assert!(decision_cmp
        .mismatches
        .iter()
        .any(|m| m.contains("decision record differs")));

    // Order difference fails.
    let reversed_rs = vec![
        attack(
            "other-attack",
            "rc=4 refused",
            "target/debug/example --x",
            common_excerpt,
            None,
        ),
        attack(
            "rx-cap-memory-exhaustion",
            "rc=1 refused",
            "target/debug/example --alloc-probe ...",
            rs_excerpt_mem,
            None,
        ),
    ];
    let order_cmp =
        compare_redteam_documents(&py_report, &report(reversed_rs, true), "redteam_corpus");
    assert!(!order_cmp.attack_order_equal);
    assert!(!order_cmp.mismatches.is_empty());

    // Count difference fails.
    let one_rs = vec![attack(
        "rx-cap-memory-exhaustion",
        "rc=1 refused",
        "target/debug/example --alloc-probe ...",
        rs_excerpt_mem,
        None,
    )];
    let count_cmp = compare_redteam_documents(&py_report, &report(one_rs, true), "redteam_corpus");
    assert!(!count_cmp.mismatches.is_empty());
}

#[test]
fn redteam_comparator_fails_closed_on_new_fields_and_bad_native_commands() {
    let excerpt = "refused";
    let py = report(
        vec![attack(
            "a1",
            "rc=2 refused",
            "python3 tools/x.py",
            excerpt,
            None,
        )],
        true,
    );
    // Native command must not invoke Python.
    let rs_python_cmd = report(
        vec![attack(
            "a1",
            "rc=2 refused",
            "python3 target/debug/x",
            excerpt,
            None,
        )],
        true,
    );
    let cmp = compare_redteam_documents(&py, &rs_python_cmd, "suite");
    assert!(cmp
        .mismatches
        .iter()
        .any(|m| m.contains("native command invokes python3")));

    // New attack field is a mismatch.
    let rs_extra_field = report(
        vec![attack(
            "a1",
            "rc=2 refused",
            "target/debug/x",
            excerpt,
            Some(("new_field", J::str("new"))),
        )],
        true,
    );
    let cmp_extra = compare_redteam_documents(&py, &rs_extra_field, "suite");
    assert!(cmp_extra
        .mismatches
        .iter()
        .any(|m| m.contains("field set differs")));

    // Evidence SHA mismatch is a mismatch.
    let rs_bad_sha = report(
        vec![attack(
            "a1",
            "rc=2 refused",
            "target/debug/x",
            excerpt,
            Some(("evidence_sha256", J::str("0".repeat(64)))),
        )],
        true,
    );
    let cmp_sha = compare_redteam_documents(&py, &rs_bad_sha, "suite");
    assert!(cmp_sha
        .mismatches
        .iter()
        .any(|m| m.contains("does not hash its evidence_excerpt")));

    // Top-level counts mismatch is recorded.
    let rs_counts = {
        let rs_report = report(
            vec![attack(
                "a1",
                "rc=2 refused",
                "target/debug/x",
                excerpt,
                None,
            )],
            true,
        );
        let mut rs_members = rs_report.as_obj().unwrap().to_vec();
        if let Some((_, counts)) = rs_members.iter_mut().find(|(k, _)| k == "counts") {
            *counts = J::obj(vec![("total", J::int(99))]);
        }
        J::Obj(rs_members)
    };
    let cmp_counts = compare_redteam_documents(&py, &rs_counts, "suite");
    assert!(!cmp_counts.counts_equal);
    assert!(cmp_counts
        .mismatches
        .iter()
        .any(|m| m.contains("top-level field counts differs")));
}

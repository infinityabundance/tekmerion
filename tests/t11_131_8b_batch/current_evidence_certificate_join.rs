//! Ported `test_current_evidence_certificate_join` (T11.131.8b).
//!
//! Exercises the native current-evidence audit certificate join on bounded temp
//! evidence bundles and the committed x86.bignum_madd bundle. No Python runtime.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use tekmerion::tools::current_evidence as ce;
use tekmerion::tools::evidence_util;
use tekmerion::tools::json::{self, Json};

use crate::support::*;

const TASK: &str = "x86.bignum_madd.BIGNUM_MADD_CORRECT";

fn write_bundle(
    root: &Path,
    name: &str,
    task: &str,
    answer_bytes: &[u8],
    manifest_digest: Option<&str>,
    file_digest: Option<&str>,
) -> PathBuf {
    let bundle = root.join(name);
    fs::create_dir_all(&bundle).unwrap();
    let actual = tekmerion::tools::sha256::hex(answer_bytes);
    fs::write(bundle.join("answer.answer"), answer_bytes).unwrap();
    let digest = manifest_digest.unwrap_or(&actual);
    let manifest = Json::object([
        (
            "schema",
            Json::Str("tekmerion.evidence-bundle/1".to_string()),
        ),
        ("task", Json::Str(task.to_string())),
        (
            "digests",
            Json::object([("answer_sha256", Json::Str(digest.to_string()))]),
        ),
        (
            "files",
            Json::array([Json::object([
                ("name", Json::Str("answer.answer".to_string())),
                (
                    "sha256",
                    Json::Str(file_digest.unwrap_or(digest).to_string()),
                ),
                ("bytes", Json::Int(answer_bytes.len() as i64)),
            ])]),
        ),
    ]);
    let manifest_path = bundle.join("MANIFEST.json");
    fs::write(&manifest_path, json::encode(&manifest)).unwrap();
    manifest_path
}

fn current_row(answer: &str) -> BTreeMap<String, Json> {
    let mut map = BTreeMap::new();
    map.insert("task".to_string(), Json::Str(TASK.to_string()));
    map.insert("answer_sha256".to_string(), Json::Str(answer.to_string()));
    map
}

fn audit_tasks(certificates: &BTreeMap<String, Json>, answer: &str) -> Json {
    let mut current = BTreeMap::new();
    current.insert(TASK.to_string(), Json::Obj(current_row(answer)));
    ce::audit(
        &current,
        &[TASK.to_string()],
        "",
        "",
        "",
        "",
        Some(certificates),
    )
}

#[test]
fn test_certificate_join_valid_bundle_supplies_certificate_without_touching_replay_identity() {
    let replay_answer = "1".repeat(64);
    let tmp = TempDir::new("cert-join-valid");
    let evidence = tmp.path().join("evidence");
    write_bundle(&evidence, "bundle", TASK, b"certificate bytes", None, None);
    let certificates = ce::load_evidence_certificates(&evidence).unwrap();
    let entry = certificates.get(TASK).unwrap();
    let expected = tekmerion::tools::sha256::hex(b"certificate bytes");
    assert_eq!(entry.get_str("answer_sha256"), Some(expected.as_str()));
    let doc = audit_tasks(&certificates, &replay_answer);
    let row = &doc.get_array("tasks").unwrap()[0];
    assert_eq!(row.get_str("answer_sha256"), Some(replay_answer.as_str()));
    assert_eq!(
        row.get_str("certificate_answer_sha256"),
        Some(expected.as_str())
    );
    assert_ne!(
        row.get_str("certificate_answer_sha256"),
        Some(replay_answer.as_str())
    );
    assert_eq!(
        row.get_bool("certificate_matches_answer_sha256"),
        Some(false)
    );
    assert_eq!(row.get_str("certificate_source"), entry.get_str("source"));
}

#[test]
fn test_certificate_join_equal_certificate_is_marked_matching() {
    let digest = tekmerion::tools::sha256::hex(b"same bytes");
    let tmp = TempDir::new("cert-join-equal");
    let evidence = tmp.path().join("evidence");
    write_bundle(&evidence, "same", TASK, b"same bytes", None, None);
    let certificates = ce::load_evidence_certificates(&evidence).unwrap();
    let doc = audit_tasks(&certificates, &digest);
    let row = &doc.get_array("tasks").unwrap()[0];
    assert_eq!(row.get_str("answer_sha256"), Some(digest.as_str()));
    assert_eq!(
        row.get_str("certificate_answer_sha256"),
        Some(digest.as_str())
    );
    assert_eq!(
        row.get_bool("certificate_matches_answer_sha256"),
        Some(true)
    );
}

#[test]
fn test_certificate_join_tampered_answer_is_refused() {
    let tmp = TempDir::new("cert-join-tampered");
    let evidence = tmp.path().join("evidence");
    let other = tekmerion::tools::sha256::hex(b"other bytes");
    write_bundle(
        &evidence,
        "tampered",
        TASK,
        b"actual bytes",
        Some(&other),
        Some(&other),
    );
    let error = ce::load_evidence_certificates(&evidence).unwrap_err();
    assert!(error.contains("answer.answer"), "{error}");
}

#[test]
fn test_certificate_join_files_entry_must_bind_manifest_digest() {
    let tmp = TempDir::new("cert-join-role");
    let evidence = tmp.path().join("evidence");
    let bad = "3".repeat(64);
    write_bundle(
        &evidence,
        "role-mismatch",
        TASK,
        b"certificate bytes",
        None,
        Some(&bad),
    );
    let error = ce::load_evidence_certificates(&evidence).unwrap_err();
    assert!(error.contains("files[answer.answer]"), "{error}");
}

#[test]
fn test_certificate_join_real_x86_madd_audit_names_both_identities_and_census_stays_honest() {
    let root = repo_root();
    let certificates = ce::load_evidence_certificates(&root.join("research/evidence")).unwrap();
    assert!(certificates.contains_key(TASK));
    let replay =
        ce::load(&root.join("research/receipts/xcii25-dependency-closed-replay.json")).unwrap();
    let (current, _events, rejections) = ce::resolve(&replay);
    assert_eq!(rejections, Vec::<String>::new());
    let doc = ce::audit(
        &current,
        &[TASK.to_string()],
        "",
        "",
        "",
        "",
        Some(&certificates),
    );
    let row = &doc.get_array("tasks").unwrap()[0];
    let current_answer = current
        .get(TASK)
        .and_then(|r| r.get_str("answer_sha256"))
        .unwrap();
    assert_eq!(row.get_str("answer_sha256"), Some(current_answer));
    let manifest = parse_json_file(&root.join("research/evidence/x86.bignum_madd/MANIFEST.json"));
    let sealed_answer = manifest
        .get("digests")
        .and_then(|d| d.get_str("answer_sha256"))
        .unwrap();
    assert_eq!(
        row.get_str("certificate_answer_sha256"),
        Some(sealed_answer)
    );
    assert_eq!(
        row.get_bool("certificate_matches_answer_sha256"),
        Some(false)
    );
    assert_eq!(
        row.get_str("certificate_source"),
        Some("research/evidence/x86.bignum_madd/MANIFEST.json")
    );
    let census =
        evidence_util::csv_rows(&root.join("research/axis-a/current-emission.csv")).unwrap();
    let census_row = census
        .iter()
        .find(|row| row.get("task").map(String::as_str) == Some(TASK))
        .expect("census row");
    assert_eq!(census_row.get("matches").map(String::as_str), Some("no"));
    assert_eq!(
        census_row.get("emitted_sha256").map(String::as_str),
        Some(sealed_answer)
    );
    assert_eq!(
        census_row.get("audit_sha256").map(String::as_str),
        Some(current_answer)
    );
}

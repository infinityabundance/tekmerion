//! XCII.110 / T11.18.3 — the withholding validator is hardened.
//!
//! Three tests drive the shipped checker (`tools/evidence_dimensions.py
//! --check-withholding`) on synthetic fixtures:
//!
//! * `a_missing_required_field_is_refused` — a record without `run_id`;
//! * `a_wrong_receipt_digest_is_refused` — a record whose `receipt_sha256`
//!   does not match the receipt file;
//! * `a_complete_synthetic_record_is_accepted` — a complete record whose
//!   receipt digest is recomputed and matches.
//!
//! The positive fixture is synthetic: a made-up task id, a made-up receipt and
//! synthetic withheld-artifact digests.  It is **not** a claim of independent
//! construction for any accepted task.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

fn repo() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn checker() -> PathBuf {
    repo().join("tools/evidence_dimensions.py")
}

fn run(path: &Path) -> std::process::Output {
    Command::new("python3")
        .arg(checker())
        .arg("--check-withholding")
        .arg(path)
        .current_dir(repo())
        .output()
        .unwrap_or_else(|e| panic!("running python3 {}: {e}", checker().display()))
}

fn stdout(out: &std::process::Output) -> String {
    let mut text = String::from_utf8_lossy(&out.stdout).into_owned();
    text.push_str(&String::from_utf8_lossy(&out.stderr));
    text
}

fn hex_of(c: char) -> String {
    std::iter::repeat(c).take(64).collect()
}

const TASK: &str = "arm.example.SYNTHETIC_CORRECT";
const RECEIPT_TEXT: &str = "synthetic withholding receipt; not a real run\n";

#[derive(Clone, Copy)]
enum Digest {
    Correct,
    Wrong,
}

/// A complete record, with one field optionally omitted.
fn record(receipt: &Path, receipt_sha: &str, omit: Option<&str>) -> String {
    let mut fields: Vec<(&str, String)> = vec![
        ("task", format!("\"{TASK}\"")),
        ("protocol", "\"target-proof-withholding\"".to_string()),
        ("protocol_version", "1".to_string()),
        ("verified", "true".to_string()),
        ("verifier", "\"synthetic-verifier\"".to_string()),
        ("run_id", "\"synthetic-run-0\"".to_string()),
        ("sealed_at", "\"2026-12-05T00:00:00Z\"".to_string()),
        ("receipt", format!("{:?}", receipt.display().to_string())),
        ("receipt_sha256", format!("\"{receipt_sha}\"")),
        (
            "withheld",
            format!(
                "[{{\"artifact\":\"human_target_proof\",\"sha256\":\"{}\"}},\
                 {{\"artifact\":\"preproved_equivalent_theorem\",\"sha256\":\"{}\"}}]",
                hex_of('a'),
                hex_of('b')
            ),
        ),
    ];
    fields.retain(|(name, _)| Some(*name) != omit);
    fields
        .iter()
        .map(|(name, value)| format!("\"{name}\":{value}"))
        .collect::<Vec<_>>()
        .join(",")
}

/// Write a one-record protocol document and return its path.  The receipt lives
/// beside it, so a relative receipt path also exercises the resolver.
fn fixture(name: &str, omit: Option<&str>, digest: Digest) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "tekmerion-withholding-{}-{name}",
        std::process::id()
    ));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap_or_else(|e| panic!("{}: {e}", dir.display()));
    let receipt = dir.join("synthetic-receipt.md");
    fs::write(&receipt, RECEIPT_TEXT).unwrap_or_else(|e| panic!("{}: {e}", receipt.display()));
    let sha = match digest {
        Digest::Correct => tekmerion::tools::sha256::hex(&fs::read(&receipt).unwrap()),
        Digest::Wrong => hex_of('0'),
    };
    let body = record(&receipt, &sha, omit);
    let document = format!(
        "{{\n  \"protocol\": \"target-proof-withholding\",\n  \"version\": 1,\n  \
         \"withheld_artifacts\": [\"human_target_proof\", \"preproved_equivalent_theorem\"],\n  \
         \"records\": {{\n    \"{TASK}\": {{{body}}}\n  }}\n}}\n"
    );
    let path = dir.join("withholding.json");
    fs::write(&path, document).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    path
}

#[test]
fn a_missing_required_field_is_refused() {
    let path = fixture("missing", Some("run_id"), Digest::Correct);
    let out = run(&path);
    assert!(
        !out.status.success(),
        "a record missing run_id must be refused; stdout:\n{}",
        stdout(&out)
    );
    assert!(
        stdout(&out).contains("missing-field:run_id"),
        "expected missing-field:run_id, got:\n{}",
        stdout(&out)
    );
}

#[test]
fn a_wrong_receipt_digest_is_refused() {
    let path = fixture("wrong-digest", None, Digest::Wrong);
    let out = run(&path);
    assert!(
        !out.status.success(),
        "a receipt digest that does not match the receipt must be refused; stdout:\n{}",
        stdout(&out)
    );
    assert!(
        stdout(&out).contains("receipt-sha256-mismatch"),
        "expected receipt-sha256-mismatch, got:\n{}",
        stdout(&out)
    );
}

#[test]
fn a_complete_synthetic_record_is_accepted() {
    let path = fixture("complete", None, Digest::Correct);
    let out = run(&path);
    assert!(
        out.status.success(),
        "a complete record with a matching receipt digest must be accepted; stdout:\n{}",
        stdout(&out)
    );
    assert!(
        stdout(&out).contains("accepted 1"),
        "expected one accepted record, got:\n{}",
        stdout(&out)
    );
}

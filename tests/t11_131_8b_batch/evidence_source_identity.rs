//! Ported `test_evidence_source_identity` (T11.131.8b).
//!
//! Exercises the native emitter source identity and current-emission dimension
//! on bounded synthetic trees plus the real repository source identity. No
//! Python runtime.

use std::collections::BTreeMap;
use std::path::Path;

use tekmerion::tools::emission_census;
use tekmerion::tools::evidence_metrics;
use tekmerion::tools::evidence_util::{self, EvidenceContext};

use crate::support::*;

fn write(root: &Path, rel: &str, data: &str) {
    write_text(root, rel, data);
}

fn synthetic_tree(root: &Path) {
    write(root, "Cargo.toml", "[package]\nname = \"emit\"\n");
    write(root, "Cargo.lock", "version = 3\n");
    write(root, "src/lib.rs", "pub fn emitted() -> u8 { 1 }\n");
    write(root, "src/bin/emit.rs", "fn main() {}\n");
}

fn row_map(
    task: &str,
    digest: &str,
    emitter_sha: &str,
    source_identity: Option<&str>,
) -> BTreeMap<String, String> {
    let mut row = BTreeMap::new();
    row.insert("task".to_string(), task.to_string());
    row.insert("emission_path".to_string(), "standard".to_string());
    row.insert("emitted_sha256".to_string(), digest.to_string());
    row.insert("audit_sha256".to_string(), digest.to_string());
    row.insert("matches".to_string(), "yes".to_string());
    row.insert("emitter_sha256".to_string(), emitter_sha.to_string());
    row.insert("emitter_bytes_sha256".to_string(), emitter_sha.to_string());
    if let Some(source) = source_identity {
        row.insert("emitter_source_sha256".to_string(), source.to_string());
    }
    row
}

fn emission_with(
    task: &str,
    row: BTreeMap<String, String>,
) -> BTreeMap<String, BTreeMap<String, String>> {
    let mut emission = BTreeMap::new();
    emission.insert(task.to_string(), row);
    emission
}

#[test]
fn test_evidence_source_identity_is_well_formed() {
    let tmp = TempDir::new("source-identity");
    synthetic_tree(tmp.path());
    let ctx = EvidenceContext::new(tmp.path().to_path_buf());
    let identity = evidence_metrics::emitter_source_identity(&ctx);
    assert!(evidence_util::is_hex64(Some(&identity)));
}

#[test]
fn test_evidence_source_identity_a_source_digest_change_moves_the_identity() {
    let tmp = TempDir::new("source-identity-change");
    synthetic_tree(tmp.path());
    let ctx = EvidenceContext::new(tmp.path().to_path_buf());
    let before = evidence_metrics::emitter_source_identity(&ctx);
    write(tmp.path(), "src/lib.rs", "pub fn emitted() -> u8 { 2 }\n");
    let after = evidence_metrics::emitter_source_identity(&ctx);
    assert_ne!(before, after);
}

#[test]
fn test_evidence_source_identity_b_rebuild_with_unchanged_source_does_not_move_identity() {
    let tmp = TempDir::new("source-identity-rebuild");
    synthetic_tree(tmp.path());
    let ctx = EvidenceContext::new(tmp.path().to_path_buf());
    let before = evidence_metrics::emitter_source_identity(&ctx);
    // Rebuild: rewrite the same source (new mtime) and add a binary outside src/.
    write(tmp.path(), "src/lib.rs", "pub fn emitted() -> u8 { 1 }\n");
    write(tmp.path(), "target/debug/emit", "ELF-but-a-different-build");
    let after = evidence_metrics::emitter_source_identity(&ctx);
    assert_eq!(before, after);
}

#[test]
fn test_evidence_source_identity_c_matching_source_identity_and_match_is_yes() {
    let digest = "a".repeat(64);
    let ctx = EvidenceContext::default_root();
    let current = evidence_metrics::emitter_source_identity(&ctx);
    let task = "arm.synthetic.SYNTHETIC_CORRECT";
    let row = row_map(task, &digest, &"b".repeat(64), Some(&current));
    let emission = emission_with(task, row);
    for rebuilt_binary in [None, Some("b".repeat(64)), Some("d".repeat(64))] {
        let mut cache = BTreeMap::new();
        if let Some(binary) = rebuilt_binary {
            cache.insert("arm".to_string(), Some(binary));
        }
        let (value, reason) = evidence_metrics::current_emission_dimension(
            &ctx, task, None, &emission, &cache, None, None,
        );
        assert_eq!(value, "yes", "{reason}");
        assert_eq!(reason, "");
    }
}

#[test]
fn test_evidence_source_identity_d_stale_source_identity_is_unknown() {
    let digest = "a".repeat(64);
    let stale = "c".repeat(64);
    let ctx = EvidenceContext::default_root();
    let current = evidence_metrics::emitter_source_identity(&ctx);
    let task = "arm.synthetic.SYNTHETIC_CORRECT";
    let row = row_map(task, &digest, &"b".repeat(64), Some(&stale));
    let emission = emission_with(task, row);
    let cache = BTreeMap::new();
    let (value, reason) = evidence_metrics::current_emission_dimension(
        &ctx, task, None, &emission, &cache, None, None,
    );
    assert_eq!(value, "unknown");
    assert!(reason.starts_with("stale-emitter-source:"), "{reason}");
    assert!(reason.contains(&format!("recorded={stale}")), "{reason}");
    assert!(reason.contains(&format!("current={current}")), "{reason}");
}

#[test]
fn test_evidence_source_identity_legacy_row_without_source_identity_keeps_binary_binding() {
    let digest = "a".repeat(64);
    let ctx = EvidenceContext::default_root();
    let task = "arm.synthetic.SYNTHETIC_CORRECT";
    let row = row_map(task, &digest, &"b".repeat(64), None);
    let emission = emission_with(task, row);
    let mut cache = BTreeMap::new();
    cache.insert("arm".to_string(), Some("d".repeat(64)));
    let (value, reason) = evidence_metrics::current_emission_dimension(
        &ctx, task, None, &emission, &cache, None, None,
    );
    assert_eq!(value, "unknown");
    assert!(reason.starts_with("stale-emitter-digest:"), "{reason}");
}

#[test]
fn test_evidence_source_identity_census_appends_source_column_last() {
    assert_eq!(
        emission_census::COLUMNS[emission_census::COLUMNS.len() - 1],
        "emitter_source_sha256"
    );
    assert_eq!(
        &emission_census::COLUMNS[..9],
        &[
            "task",
            "emission_path",
            "emitted_sha256",
            "audit_sha256",
            "matches",
            "command",
            "compiler_revision",
            "emitter_sha256",
            "emitter_bytes_sha256",
        ]
    );
}

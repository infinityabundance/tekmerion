//! T11.137.7: locked base.ml semantics-model allowlist, derivation cross-check
//! and allow-by-hash admission requirement tests.  Native Rust only.

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

use tekmerion::tools::admission_lifecycle as life;
use tekmerion::tools::admit_candidates;
use tekmerion::tools::semantics_model_allowlist as allow;

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn temp_root(label: &str) -> PathBuf {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let dir = std::env::temp_dir().join(format!(
        "tekmerion-t11-137-7-{label}-{}-{nanos}",
        std::process::id()
    ));
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn write(path: &Path, bytes: &[u8]) {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).unwrap();
    }
    fs::write(path, bytes).unwrap();
}

fn lock_dir(dir: &Path) {
    fs::set_permissions(dir, fs::Permissions::from_mode(0o000)).unwrap();
}

fn unlock_dir(dir: &Path) {
    let _ = fs::set_permissions(dir, fs::Permissions::from_mode(0o755));
}

const ARM_SHA: &str = "4e08e32c6aa3afe27c89a500a9ef5b0d4e357d5d44ad525c9a82abaebaa0a5d0";
const X86_SHA: &str = "0883b22b2e92e4a72e03eb8203a2e4e78616e41e91df9b38d2938e324a1e9527";

fn allowlist_text(arm_sha: &str, x86_sha: &str) -> String {
    format!(
        r#"{{
  "schema": "tekmerion.isa-semantics-model-allowlist/v1",
  "task": "T11.137.7",
  "description": "test fixture",
  "entries": [
    {{
      "arch": "arm",
      "path": "arm/proofs/base.ml",
      "sha256": "{arm_sha}",
      "bytes": 3174,
      "classification": "shared_machine_semantics_loader_no_proofs",
      "hash_match_source": ".bench/dropin/arm/proofs/base.ml",
      "recorded_observation_source": "research/axis-a/observations/arm__demo__THM/observation.json",
      "recorded_observation_sha256": "62b760090a38f9c7f0771df9024873248faf451b2d2b15cc8ef71e6cc7921cdc"
    }},
    {{
      "arch": "x86",
      "path": "x86/proofs/base.ml",
      "sha256": "{x86_sha}",
      "bytes": 2515,
      "classification": "shared_machine_semantics_loader_no_proofs",
      "hash_match_source": ".bench/dropin/x86/proofs/base.ml",
      "recorded_observation_source": "research/axis-a/observations/x86__demo__THM/observation.json",
      "recorded_observation_sha256": "52f91be65b4b2d06b6c1b6000669279839cc7b9d1f7e6e5f71f16a5469e8dafb"
    }}
  ]
}}"#
    )
}

fn derive_fixture(root: &Path, allowlist: Option<&str>) {
    write(
        &root.join(".bench/s2n-bignum/.git/HEAD"),
        b"5e0fc782ae6d587c2ae40faf2c2c4d0b637e6240\n",
    );
    write(
        &root.join("research/receipts/xcii25-dependency-closed-replay.json"),
        br#"{"session":{"s2n_bignum_head":"5e0fc782 Merge branch 'awslabs:main' into main","rerun_session":{"s2n_bignum_head":"5e0fc782"}},"rows":[]}"#,
    );
    write(
        &root.join("research/axis-a/coverage.csv"),
        b"task,arch,status\narm.demo.THM,arm,official_accepted\n",
    );
    write(
        &root.join("research/axis-a/observations/arm__demo__THM/observation.json"),
        format!(
            "{{\"task\":\"arm.demo.THM\",\"semantics\":{{\"path\":\".bench/s2n-bignum/arm/proofs/base.ml\",\"sha256\":\"{ARM_SHA}\",\"bytes\":3174}}}}"
        )
        .as_bytes(),
    );
    if let Some(text) = allowlist {
        write(&root.join(allow::REL), text.as_bytes());
    }
    let proofs = root.join(".bench/s2n-bignum/arm/proofs");
    write(&proofs.join("base.ml"), b"locked fixture semantics\n");
    lock_dir(&proofs);
}

#[test]
fn committed_allowlist_matches_readable_digest_matching_copies() {
    let root = repo_root();
    let committed = fs::read_to_string(root.join(allow::REL)).expect("read committed allowlist");
    let parsed = allow::parse(&committed).expect("committed allowlist validates");
    assert_eq!(parsed.task, allow::TASK);
    let arm = parsed.entry_for("arm").expect("arm entry");
    let x86 = parsed.entry_for("x86").expect("x86 entry");
    assert_eq!(arm.sha256, ARM_SHA);
    assert_eq!(arm.bytes, 3174);
    assert_eq!(x86.sha256, X86_SHA);
    assert_eq!(x86.bytes, 2515);
    for entry in [arm, x86] {
        assert_eq!(entry.classification, allow::CLASSIFICATION);
        let copy = root.join(&entry.hash_match_source);
        let bytes = fs::read(&copy).expect("readable dropin base.ml copy");
        assert_eq!(bytes.len() as i64, entry.bytes, "{} bytes", entry.path);
        assert_eq!(
            tekmerion::tools::sha256::hex(&bytes),
            entry.sha256,
            "{} digest",
            entry.path
        );
    }
}

#[test]
fn allowlist_lookup_is_locked_only_and_fail_closed() {
    let root = temp_root("lookup");
    write(
        &root.join(allow::REL),
        allowlist_text(ARM_SHA, X86_SHA).as_bytes(),
    );
    // Missing live locked path counts as unreadable (locked).
    assert!(allow::locked_allowance(&root, "arm").unwrap().is_some());
    assert!(
        allow::allowance_for_locked_path(&root, "arm", ".bench/s2n-bignum/arm/proofs/base.ml")
            .unwrap()
            .is_some()
    );
    assert!(
        allow::allowance_for_locked_path(&root, "arm", ".bench/s2n-bignum/x86/proofs/base.ml")
            .unwrap()
            .is_none()
    );
    assert!(allow::locked_allowance(&root, "mips").unwrap().is_none());
    // A readable live path disables the allowance.
    let live = root.join(".bench/s2n-bignum/arm/proofs/base.ml");
    write(&live, b"readable");
    assert!(allow::locked_allowance(&root, "arm").unwrap().is_none());
    assert!(
        allow::allowance_for_locked_path(&root, "arm", ".bench/s2n-bignum/arm/proofs/base.ml")
            .unwrap()
            .is_none()
    );
    // Malformed allowlist is refused fail-closed.
    write(&root.join(allow::REL), b"{bad");
    assert!(allow::locked_allowance(&root, "x86")
        .unwrap_err()
        .contains("malformed"));
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn derivation_cross_check_fails_closed_on_mismatch_and_reports_fields() {
    let root = temp_root("derive-mismatch");
    derive_fixture(&root, Some(&allowlist_text(&"a".repeat(64), X86_SHA)));
    let error = life::derive_semantics_model(&root, "arm")
        .expect_err("mismatched allowlist digest must refuse");
    assert!(
        error.contains("semantics-model-allowlist-mismatch"),
        "{error}"
    );
    unlock_dir(&root.join(".bench/s2n-bignum/arm/proofs"));
    let _ = fs::remove_dir_all(&root);

    let root = temp_root("derive-missing");
    derive_fixture(&root, None);
    let error =
        life::derive_semantics_model(&root, "arm").expect_err("missing allowlist must refuse");
    assert!(
        error.contains("semantics-model-allowlist-mismatch"),
        "{error}"
    );
    unlock_dir(&root.join(".bench/s2n-bignum/arm/proofs"));
    let _ = fs::remove_dir_all(&root);

    let root = temp_root("derive-ok");
    derive_fixture(&root, Some(&allowlist_text(ARM_SHA, X86_SHA)));
    let derived = life::derive_semantics_model(&root, "arm").expect("matching allowlist");
    let derivation = &derived.derivation;
    assert_eq!(derivation.get_str("allowlist_path"), Some(allow::REL));
    assert_eq!(derivation.get_str("allowlist_entry_sha256"), Some(ARM_SHA));
    assert_eq!(
        derivation.get_str("allowlist_classification"),
        Some(allow::CLASSIFICATION)
    );
    assert!(derivation
        .get_str("allowlist_entry_path")
        .map(|p| p == "arm/proofs/base.ml")
        .unwrap_or(false));
    assert!(derivation
        .get_str("allowlist_file_sha256")
        .map(|s| s.len() == 64)
        .unwrap_or(false));
    unlock_dir(&root.join(".bench/s2n-bignum/arm/proofs"));
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn existing_admission_requirements_allows_locked_base_ml_by_hash() {
    // Without an allowlist the locked semantics model blocker remains.
    let root = temp_root("admit-blocked");
    write(
        &root.join("research/receipts/xcii329-accepted-identity-audit.json"),
        br#"{"tasks":[]}"#,
    );
    write(
        &root.join("research/receipts/xcii25-dependency-closed-replay.json"),
        br#"{"rows":[]}"#,
    );
    let problems = admit_candidates::existing_admission_requirements(
        &root,
        "arm.x.THM",
        "arm",
        "x",
        "THM",
        &"a".repeat(64),
    )
    .join("\n");
    assert!(
        problems.contains("isa-semantics-model-unavailable"),
        "{problems}"
    );

    // With a matching committed allowlist the locked base.ml allowance is
    // accepted by hash (metadata-only; base.ml content is never read).
    write(
        &root.join(allow::REL),
        allowlist_text(ARM_SHA, X86_SHA).as_bytes(),
    );
    let problems = admit_candidates::existing_admission_requirements(
        &root,
        "arm.x.THM",
        "arm",
        "x",
        "THM",
        &"a".repeat(64),
    )
    .join("\n");
    assert!(
        !problems.contains("isa-semantics-model-unavailable"),
        "{problems}"
    );

    // A malformed allowlist fails closed.
    write(&root.join(allow::REL), b"not json");
    let problems = admit_candidates::existing_admission_requirements(
        &root,
        "arm.x.THM",
        "arm",
        "x",
        "THM",
        &"a".repeat(64),
    )
    .join("\n");
    assert!(
        problems.contains("isa-semantics-model-allowlist"),
        "{problems}"
    );
    let _ = fs::remove_dir_all(&root);
}

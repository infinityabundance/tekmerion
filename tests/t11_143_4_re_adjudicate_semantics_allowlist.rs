//! T11.143.4: `re_adjudicate` semantics-model identity resolves through the
//! shared T11.137.7 hash-only allowlist / locked-tree derivation, fail-closed
//! and without reading or unlocking the locked proof tree.  Native Rust only.

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

use tekmerion::tools::re_adjudicate as radj;
use tekmerion::tools::semantics_model_allowlist as allow;

const ARM_SHA: &str = "4e08e32c6aa3afe27c89a500a9ef5b0d4e357d5d44ad525c9a82abaebaa0a5d0";
const X86_SHA: &str = "0883b22b2e92e4a72e03eb8203a2e4e78616e41e91df9b38d2938e324a1e9527";
const DEMO_OBS_SHA: &str = "62b760090a38f9c7f0771df9024873248faf451b2d2b15cc8ef71e6cc7921cdc";

fn temp_root(label: &str) -> PathBuf {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let dir = std::env::temp_dir().join(format!(
        "tekmerion-t11-143-4-{label}-{}-{nanos}",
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

fn entry(arch: &str, sha: &str, bytes: i64) -> String {
    format!(
        r#"    {{
      "arch": "{arch}",
      "path": "{arch}/proofs/base.ml",
      "sha256": "{sha}",
      "bytes": {bytes},
      "classification": "shared_machine_semantics_loader_no_proofs",
      "hash_match_source": ".bench/dropin/{arch}/proofs/base.ml",
      "recorded_observation_source": "research/axis-a/observations/{arch}__demo__THM/observation.json",
      "recorded_observation_sha256": "{DEMO_OBS_SHA}"
    }}"#
    )
}

fn allowlist_text(entries: &[String]) -> String {
    format!(
        r#"{{
  "schema": "tekmerion.isa-semantics-model-allowlist/v1",
  "task": "T11.137.7",
  "description": "T11.143.4 re_adjudicate semantics fixture",
  "entries": [
{}
  ]
}}"#,
        entries.join(",\n")
    )
}

fn locked_fixture(root: &Path, obs_sha: &str, obs_bytes: i64, allowlist: Option<&str>) {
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
            "{{\"task\":\"arm.demo.THM\",\"semantics\":{{\"path\":\".bench/s2n-bignum/arm/proofs/base.ml\",\"sha256\":\"{obs_sha}\",\"bytes\":{obs_bytes}}}}}"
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

fn cleanup_locked(root: &Path) {
    unlock_dir(&root.join(".bench/s2n-bignum/arm/proofs"));
    let _ = fs::remove_dir_all(root);
}

#[test]
fn allowlisted_locked_semantics_model_passes_without_reading_proof_tree() {
    let root = temp_root("allowed");
    let allowlist = allowlist_text(&[entry("arm", ARM_SHA, 3174)]);
    locked_fixture(&root, ARM_SHA, 3174, Some(&allowlist));

    let model = radj::resolve_semantics_model(&root, "arm").expect("allowlisted model passes");
    assert_eq!(model.rel, "arm/proofs/base.ml");
    assert_eq!(model.sha256, ARM_SHA);
    assert_eq!(model.bytes, 3174);
    assert!(!model.live);
    let derivation = model.derivation.expect("shared locked-tree derivation");
    assert_eq!(derivation.get_str("allowlist_path"), Some(allow::REL));
    assert_eq!(derivation.get_str("allowlist_entry_sha256"), Some(ARM_SHA));

    // The proof directory is still mode 000 and base.ml metadata is still
    // refused; the identity digest came from the allowlist/derivation, not
    // from the inaccessible proof content.
    let proofs = root.join(".bench/s2n-bignum/arm/proofs");
    assert_eq!(
        fs::metadata(&proofs).unwrap().permissions().mode() & 0o777,
        0
    );
    assert!(fs::metadata(proofs.join("base.ml")).is_err());
    cleanup_locked(&root);
}

#[test]
fn unlisted_arch_and_mismatched_digest_are_refused() {
    // Unlisted: allowlist carries x86 only; the arm request must be refused.
    let root = temp_root("unlisted");
    let x86_only = allowlist_text(&[entry("x86", X86_SHA, 2515)]);
    locked_fixture(&root, ARM_SHA, 3174, Some(&x86_only));
    let error = radj::resolve_semantics_model(&root, "arm").expect_err("unlisted arch refused");
    assert_eq!(error, "semantics-model-missing:arm/proofs/base.ml");
    cleanup_locked(&root);

    // Mismatched digest: the recorded accepted observation disagrees with the
    // allowlist entry digest, so the shared derivation refuses.
    let root = temp_root("mismatch");
    let wrong = allowlist_text(&[entry("arm", &"a".repeat(64), 3174)]);
    locked_fixture(&root, ARM_SHA, 3174, Some(&wrong));
    let error = radj::resolve_semantics_model(&root, "arm").expect_err("mismatched digest refused");
    assert_eq!(error, "semantics-model-missing:arm/proofs/base.ml");
    cleanup_locked(&root);
}

#[test]
fn missing_or_malformed_allowlist_fails_closed() {
    let root = temp_root("allowlist-fail-closed");
    locked_fixture(&root, ARM_SHA, 3174, None);
    let error = radj::resolve_semantics_model(&root, "arm").expect_err("missing allowlist refused");
    assert_eq!(error, "semantics-model-missing:arm/proofs/base.ml");

    write(&root.join(allow::REL), b"{not json");
    let error =
        radj::resolve_semantics_model(&root, "arm").expect_err("malformed allowlist refused");
    assert_eq!(error, "semantics-model-missing:arm/proofs/base.ml");

    let bad_digest = allowlist_text(&[entry("arm", "zz08e32c", 3174)]);
    write(&root.join(allow::REL), bad_digest.as_bytes());
    let error =
        radj::resolve_semantics_model(&root, "arm").expect_err("malformed digest entry refused");
    assert_eq!(error, "semantics-model-missing:arm/proofs/base.ml");
    cleanup_locked(&root);
}

#[test]
fn readable_live_semantics_model_keeps_direct_hash_behaviour() {
    let root = temp_root("live");
    let content = b"readable fixture semantics\n";
    let path = root.join(".bench/s2n-bignum/arm/proofs/base.ml");
    write(&path, content);
    // A malformed allowlist must not be consulted when the direct path is
    // readable: the original direct-hash behaviour is preserved.
    write(&root.join(allow::REL), b"{not json");

    let model = radj::resolve_semantics_model(&root, "arm").expect("live model resolves");
    assert!(model.live);
    assert_eq!(model.sha256, tekmerion::tools::sha256::hex(content));
    assert_eq!(model.bytes, content.len() as i64);
    assert!(model.derivation.is_none());
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn absent_proof_tree_accepts_only_exact_allowlist_entry() {
    let root = temp_root("absent-tree");
    write(
        &root.join(allow::REL),
        allowlist_text(&[entry("arm", ARM_SHA, 3174)]).as_bytes(),
    );
    let model =
        radj::resolve_semantics_model(&root, "arm").expect("absent tree with exact entry passes");
    assert_eq!(model.rel, "arm/proofs/base.ml");
    assert_eq!(model.sha256, ARM_SHA);
    assert_eq!(model.bytes, 3174);
    assert!(!model.live);

    // No entry for the requested arch => fail closed.
    let error = radj::resolve_semantics_model(&root, "x86").expect_err("unlisted x86 refused");
    assert_eq!(error, "semantics-model-missing:x86/proofs/base.ml");

    // Malformed allowlist => fail closed.
    write(&root.join(allow::REL), b"{bad");
    let error =
        radj::resolve_semantics_model(&root, "arm").expect_err("malformed allowlist refused");
    assert_eq!(error, "semantics-model-missing:arm/proofs/base.ml");
    let _ = fs::remove_dir_all(&root);
}

//! T11.136.4 tests: recovered OTS-stamped snapshots match their anchors while
//! the current changed targets are explicitly distinguished.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};

use tekmerion::tools::measurement_util::PValue;
use tekmerion::tools::ots_status;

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
            "tekmerion-t11-136-4-{label}-{}-{}",
            std::process::id(),
            COUNTER.fetch_add(1, Ordering::SeqCst)
        ));
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).unwrap();
        TempDir { path }
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.path);
    }
}

fn copy_relative(root: &Path, target_root: &Path, rel: &str) {
    let source = root.join(rel);
    let destination = target_root.join(rel);
    fs::create_dir_all(destination.parent().unwrap()).unwrap();
    fs::copy(&source, &destination).unwrap_or_else(|e| panic!("copy {rel}: {e}"));
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mut permissions = fs::metadata(&destination).unwrap().permissions();
        permissions.set_mode(0o644);
        fs::set_permissions(&destination, permissions).unwrap();
    }
}

#[test]
fn committed_ots_snapshots_match_anchors_and_distinguish_changed_targets() {
    let root = repo_root();
    let report = ots_status::verify_snapshots(&root, None).expect("verify snapshots");
    assert_eq!(
        report.get_str("schema"),
        Some(ots_status::SNAPSHOT_VERIFY_SCHEMA)
    );
    assert_eq!(report.get_bool("ok"), Some(true));
    assert_eq!(
        report.get("counts").and_then(|c| c.get_i64("snapshots")),
        Some(2)
    );
    let rows = report.get("snapshots").and_then(PValue::as_arr).unwrap();
    assert_eq!(rows.len(), 2);
    let first = &rows[0];
    assert_eq!(
        first.get_str("anchor"),
        Some("research/axis-a/sealed-reserve.json.ots")
    );
    assert_eq!(
        first.get_str("anchored_file_digest"),
        Some("21a43ca7e431bc27a5ab4499d23bec6754bff626b21369b52e3bb0376f4ede61")
    );
    assert_eq!(
        first.get_str("snapshot_sha256"),
        Some("21a43ca7e431bc27a5ab4499d23bec6754bff626b21369b52e3bb0376f4ede61")
    );
    assert_eq!(
        first.get_str("current_target_sha256"),
        Some("8341623d7775259a99ed3fffd15dac8536a1dd7e8af5926b7df7fbdeec4295ba")
    );
    assert_eq!(first.get_bool("snapshot_matches_anchor"), Some(true));
    assert_eq!(first.get_bool("current_target_matches_anchor"), Some(false));
    assert_eq!(first.get_bool("explicitly_distinguished"), Some(true));
    assert_eq!(
        first.get_str("source_commit"),
        Some("04e4555b93753e11b235977291c438145967c5d4")
    );

    let second = &rows[1];
    assert_eq!(
        second.get_str("anchor"),
        Some("research/sealed/reserve-populations-v4-eligibility.json.ots")
    );
    assert_eq!(
        second.get_str("anchored_file_digest"),
        Some("5522c803da6527130a4c66ab45e113ef4361611dc71f1c86ba75c44a5a9a1ec9")
    );
    assert_eq!(
        second.get_str("snapshot_sha256"),
        Some("5522c803da6527130a4c66ab45e113ef4361611dc71f1c86ba75c44a5a9a1ec9")
    );
    assert_eq!(
        second.get_str("current_target_sha256"),
        Some("e57c3c556cfc55846ff01d0f353abe0498b5f3211f746bdcb871fc15aefa19ed")
    );
    assert_eq!(second.get_bool("snapshot_matches_anchor"), Some(true));
    assert_eq!(
        second.get_bool("current_target_matches_anchor"),
        Some(false)
    );
    assert_eq!(second.get_bool("explicitly_distinguished"), Some(true));
    assert_eq!(
        second.get_str("source_commit"),
        Some("9ff36714fa263a1e18a9f8e13f3ae847037a9db9")
    );

    // The committed status still reports exactly these two anchors as target
    // mismatches: snapshots are distinguished from the live changed targets.
    let status =
        ots_status::build_status(&root, &root.join("research/ots-upgrades")).expect("status");
    let mismatches: Vec<&str> = status
        .get("summary")
        .and_then(|s| s.get_arr("target_digest_mismatch_paths"))
        .unwrap()
        .iter()
        .filter_map(PValue::as_str)
        .collect();
    assert_eq!(
        mismatches,
        vec![
            "research/axis-a/sealed-reserve.json.ots",
            "research/sealed/reserve-populations-v4-eligibility.json.ots"
        ]
    );

    // CLI mode agrees with the library check and fails closed on the clean repo.
    let output = Command::new(env!("CARGO_BIN_EXE_ots_status"))
        .args(["--root", ".", "--verify-snapshots"])
        .current_dir(&root)
        .output()
        .expect("run ots_status --verify-snapshots");
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let parsed = tekmerion::tools::measurement_util::read_json_str_py(&String::from_utf8_lossy(
        &output.stdout,
    ))
    .expect("cli json");
    assert_eq!(parsed.get_bool("ok"), Some(true));
}

#[test]
fn snapshot_verification_fails_closed_on_tampered_snapshot_or_manifest() {
    let root = repo_root();
    let temp = TempDir::new("tamper");
    for rel in [
        "research/sealed/ots-snapshots/manifest.json",
        "research/sealed/ots-snapshots/sealed-reserve-stamped-04e4555b.json",
        "research/sealed/ots-snapshots/reserve-populations-v4-eligibility-stamped-9ff36714.json",
        "research/axis-a/sealed-reserve.json.ots",
        "research/sealed/reserve-populations-v4-eligibility.json.ots",
        "research/axis-a/sealed-reserve.json",
        "research/sealed/reserve-populations-v4-eligibility.json",
    ] {
        copy_relative(&root, &temp.path, rel);
    }
    ots_status::verify_snapshots(&temp.path, None).expect("copied snapshots verify");

    let snapshot = temp
        .path
        .join("research/sealed/ots-snapshots/sealed-reserve-stamped-04e4555b.json");
    let original = fs::read(&snapshot).unwrap();
    let mut tampered = original.clone();
    tampered.extend_from_slice(b"\n");
    fs::write(&snapshot, &tampered).unwrap();
    let error = ots_status::verify_snapshots(&temp.path, None).expect_err("tampered snapshot");
    assert!(error.contains("snapshot sha256"), "{error}");
    fs::write(&snapshot, &original).unwrap();

    let manifest = temp
        .path
        .join("research/sealed/ots-snapshots/manifest.json");
    let original_manifest = fs::read_to_string(&manifest).unwrap();
    let tampered_manifest = original_manifest.replace(
        "\"current_target_matches_anchor\": false",
        "\"current_target_matches_anchor\": true",
    );
    assert_ne!(original_manifest, tampered_manifest);
    fs::write(&manifest, &tampered_manifest).unwrap();
    let error = ots_status::verify_snapshots(&temp.path, None).expect_err("tampered manifest");
    assert!(error.contains("current_target_matches_anchor"), "{error}");
    fs::write(&manifest, &original_manifest).unwrap();

    let tampered_current = original_manifest.replace(
        "8341623d7775259a99ed3fffd15dac8536a1dd7e8af5926b7df7fbdeec4295ba",
        "00",
    );
    fs::write(&manifest, &tampered_current).unwrap();
    let error = ots_status::verify_snapshots(&temp.path, None).expect_err("manifest digest drift");
    assert!(error.contains("current target sha256"), "{error}");
}

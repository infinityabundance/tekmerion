//! Ported `test_dev_jail` (T11.131.8b).
//!
//! Runs the repository's shell isolation wrapper `tools/dev_jail.sh` with a
//! POSIX-shell probe and the native target selector. The probe never reads
//! proof content: it only checks that the proof roots are unreadable/empty
//! inside the namespace and that host modes and the exposure log are unchanged.
//! No Python runtime.

use std::collections::BTreeMap;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;

use crate::support::*;

const FROZEN_SHA256: &str = "4437f90f50a3da63f2cbb14eda5271525b4227666126eb151303b62ed0908605";
const PROOF_ROOTS: [&str; 3] = [
    ".bench/s2n-bignum/arm/proofs",
    ".bench/s2n-bignum/x86/proofs",
    ".bench/ml_files",
];

fn wrapper_path() -> std::path::PathBuf {
    repo_root().join("tools/dev_jail.sh")
}

fn host_modes() -> BTreeMap<String, String> {
    let mut modes = BTreeMap::new();
    for rel in PROOF_ROOTS {
        let path = repo_root().join(rel);
        match fs::symlink_metadata(&path) {
            Ok(meta) => {
                let bits = meta.permissions().mode() & 0o7777;
                modes.insert(rel.to_string(), format!("{bits:04o}"));
            }
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => panic!("lstat {rel}: {error}"),
        }
    }
    modes
}

fn exposure_text() -> String {
    let path = repo_root().join("research/axis-a/proof-consultations.jsonl");
    fs::read_to_string(&path).unwrap_or_default()
}

/// Returns true when the isolation backend is available; otherwise emits a
/// clear skip notice (matching the prototype's skipTest) and returns false.
fn require_backend() -> bool {
    let completed = run_args(
        &[
            wrapper_path().to_string_lossy().into_owned(),
            "--check".to_string(),
        ],
        &repo_root(),
        &[],
    );
    if completed.code != 0 {
        eprintln!(
            "SKIP dev_jail isolation backend unavailable on this host: {} {}",
            completed.stdout.trim(),
            completed.stderr.trim()
        );
        return false;
    }
    assert!(completed.stdout.contains("dev_jail: backend="));
    assert!(!completed.stdout.contains("backend=none"));
    true
}

#[test]
fn test_dev_jail_check_reports_a_working_backend() {
    assert!(require_backend());
}

#[test]
fn test_dev_jail_command_inside_jail_sees_proof_roots_empty_and_host_stays_locked() {
    if !require_backend() {
        return;
    }
    let before_modes = host_modes();
    let before_log = exposure_text();
    let script = r#"
for rel in "$@"; do
  if [ ! -e "$rel" ]; then
    echo "ROOT $rel absent"
    continue
  fi
  if entries=$(ls -A "$rel" 2>/dev/null); then
    if [ -z "$entries" ]; then
      echo "ROOT $rel empty"
    else
      echo "ROOT $rel entries"
    fi
  else
    echo "ROOT $rel unreadable"
  fi
done
if cat ".bench/s2n-bignum/arm/proofs/base.ml" >/dev/null 2>&1; then
  echo "OPEN_OK"
else
  echo "OPEN_BLOCKED"
fi
"#;
    let mut args = vec![
        wrapper_path().to_string_lossy().into_owned(),
        "--without-proofs".to_string(),
        "--".to_string(),
        "/bin/sh".to_string(),
        "-c".to_string(),
        script.to_string(),
        "sh".to_string(),
    ];
    args.extend(PROOF_ROOTS.iter().map(|s| s.to_string()));
    let completed = run_args(&args, &repo_root(), &[]);
    assert_eq!(
        completed.code, 0,
        "wrapper failed: {}\n{}",
        completed.stdout, completed.stderr
    );
    assert!(
        completed.stdout.contains("OPEN_BLOCKED"),
        "{}",
        completed.stdout
    );
    assert!(
        !completed.stdout.contains("OPEN_OK"),
        "{}",
        completed.stdout
    );
    assert!(
        !completed.stdout.contains("entries:"),
        "{}",
        completed.stdout
    );
    assert!(
        completed
            .stdout
            .contains(".bench/s2n-bignum/arm/proofs unreadable"),
        "{}",
        completed.stdout
    );
    assert!(
        completed.stdout.contains(".bench/ml_files unreadable"),
        "{}",
        completed.stdout
    );
    assert_eq!(host_modes(), before_modes, "host proof-root modes changed");
    for (rel, mode) in &before_modes {
        assert_eq!(mode, "0000", "{rel} was not locked on the host");
    }
    assert_eq!(exposure_text(), before_log, "exposure log changed");
}

#[test]
fn test_dev_jail_selector_in_jail_reproduces_the_frozen_manifest_without_unlock() {
    if !require_backend() {
        return;
    }
    let before_log = exposure_text();
    let tmp = TempDir::new("dev-jail-selector");
    let out = tmp.path().join("targets.json");
    let completed = run_args(
        &[
            wrapper_path().to_string_lossy().into_owned(),
            "--without-proofs".to_string(),
            "--".to_string(),
            bin_path("select_sealed_targets")
                .to_string_lossy()
                .into_owned(),
            "--out".to_string(),
            out.to_string_lossy().into_owned(),
        ],
        &repo_root(),
        &[],
    );
    assert_eq!(
        completed.code, 0,
        "selector in jail failed: {}\n{}",
        completed.stdout, completed.stderr
    );
    let digest = sha256_file(Path::new(&out));
    assert_eq!(digest, FROZEN_SHA256);
    assert_eq!(exposure_text(), before_log, "exposure log changed");
    let manifest = parse_json_file(&repo_root().join("research/sealed/targets.json"));
    assert_eq!(manifest.get_array("targets").unwrap().len(), 12);
}

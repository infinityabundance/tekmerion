//! Ported `tests/test_proof_access.py` (T11.131.8c).
//!
//! Exercises the native default-deny proof-access CLI over a bounded
//! temporary fixture repository. Locked fixture trees are restored before
//! cleanup. No Python interpreter, real `.bench` proof tree or answer text is
//! touched.

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

use tekmerion::tools::py_json::J;

use crate::support::*;

fn restore_modes(root: &Path) {
    let _ = fs::set_permissions(root, fs::Permissions::from_mode(0o755));
    fn walk(dir: &Path) {
        let _ = fs::set_permissions(dir, fs::Permissions::from_mode(0o755));
        let Ok(entries) = fs::read_dir(dir) else {
            return;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            let Ok(metadata) = fs::symlink_metadata(&path) else {
                continue;
            };
            if metadata.file_type().is_dir() {
                walk(&path);
            } else {
                let _ = fs::set_permissions(&path, fs::Permissions::from_mode(0o644));
            }
        }
    }
    walk(root);
}

struct Fixture {
    tmp: TempDir,
    repo: PathBuf,
    proofs: PathBuf,
    proof_file: PathBuf,
    ml_root: PathBuf,
    ml_file: PathBuf,
    log: PathBuf,
    state: PathBuf,
}

impl Fixture {
    fn new() -> Fixture {
        let tmp = TempDir::new("proof-access");
        let repo = tmp.path().join("repo");
        let proofs = repo.join(".bench/s2n-bignum/arm/proofs");
        fs::create_dir_all(&proofs).unwrap();
        let proof_file = write_text(&proofs, "fixture_proof.ml", "TEMP_FIXTURE_SECRET\n");
        write_text(&proofs, "base.ml", "TEMP_BASE_SECRET\n");
        let ml_root = repo.join(".bench/ml_files");
        let ml_files = ml_root.join("arm");
        fs::create_dir_all(&ml_files).unwrap();
        let ml_file = write_text(&ml_files, "fixture.ml", "TEMP_ML_FILES_SECRET\n");
        let log = repo.join("research/axis-a/proof-consultations.jsonl");
        fs::create_dir_all(log.parent().unwrap()).unwrap();
        let state = repo.join(".bench/proof-access-state.json");
        Fixture {
            tmp,
            repo,
            proofs,
            proof_file,
            ml_root,
            ml_file,
            log,
            state,
        }
    }

    fn run_tool(&self, extra: &[String]) -> Run {
        let mut args = vec![
            "--repo".to_string(),
            self.repo.to_string_lossy().into_owned(),
            "--state".to_string(),
            self.state.to_string_lossy().into_owned(),
            "--log".to_string(),
            self.log.to_string_lossy().into_owned(),
        ];
        args.extend(extra.iter().cloned());
        run_bin("proof_access", &args)
    }

    fn read_log(&self) -> Vec<J> {
        if !self.log.exists() {
            return Vec::new();
        }
        fs::read_to_string(&self.log)
            .unwrap()
            .lines()
            .filter(|line| !line.trim().is_empty())
            .map(parse_j)
            .collect()
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        restore_modes(&self.repo);
        let _ = &self.tmp;
        let _ = &self.ml_root;
    }
}

fn s(value: &str) -> String {
    value.to_string()
}

fn assert_locked_open_denied(path: &Path) {
    let open_error = fs::File::open(path).expect_err("locked file must not open");
    assert_eq!(
        open_error.kind(),
        std::io::ErrorKind::PermissionDenied,
        "open {}: {open_error}",
        path.display()
    );
    let stat_error = fs::metadata(path).expect_err("locked file stat must fail");
    assert_eq!(
        stat_error.kind(),
        std::io::ErrorKind::PermissionDenied,
        "stat {}: {stat_error}",
        path.display()
    );
}

fn status_doc(run: &Run) -> J {
    parse_j(&run.stdout)
}

#[test]
fn test_lock_is_default_denied_and_status_works() {
    let fx = Fixture::new();
    let first = fx.run_tool(&[s("lock")]);
    assert_eq!(first.code, 0, "{}", first.stderr);
    let second = fx.run_tool(&[s("lock")]);
    assert_eq!(second.code, 0, "{}", second.stderr);
    assert_locked_open_denied(&fx.proof_file);
    assert_locked_open_denied(&fx.ml_file);
    let status = fx.run_tool(&[s("status")]);
    assert_eq!(status.code, 0, "{}", status.stderr);
    let document = status_doc(&status);
    assert!(j_bool(&document, &["locked"]));
    assert!(!j_bool(&document, &["content_read"]));
    assert_eq!(j_i64(&document, &["counts", "files"]), 3);
    assert_eq!(j_i64(&document, &["counts", "dirs"]), 3);
    for root in j_arr(&document, &["roots"]) {
        assert_eq!(root.get("locked").and_then(J::as_bool), Some(true));
        assert_eq!(root.get("mode").and_then(J::as_str), Some("0000"));
        assert_eq!(
            root.get("counts_source").and_then(J::as_str),
            Some("state-manifest-hint")
        );
    }
    assert!(!j_bool(&document, &["state_manifest_used_for_locked"]));
}

#[test]
fn test_status_without_state_manifest_uses_actual_metadata() {
    let fx = Fixture::new();
    assert_eq!(fx.run_tool(&[s("lock")]).code, 0);
    assert!(fx.state.exists());
    fs::remove_file(&fx.state).unwrap();
    let status = fx.run_tool(&[s("status")]);
    assert_eq!(status.code, 0, "{}", status.stderr);
    let document = status_doc(&status);
    assert!(j_bool(&document, &["locked"]));
    assert!(!j_bool(&document, &["state_manifest_used_for_locked"]));
    assert!(j_path(&document, &["counts", "files"]).is_null());
    assert!(j_path(&document, &["counts", "dirs"]).is_null());
    for root in j_arr(&document, &["roots"]) {
        assert_eq!(root.get("locked").and_then(J::as_bool), Some(true));
        assert_eq!(root.get("mode").and_then(J::as_str), Some("0000"));
        assert!(root.get("files").map(J::is_null).unwrap_or(false));
        assert!(root.get("dirs").map(J::is_null).unwrap_or(false));
        assert_eq!(
            root.get("counts_source").and_then(J::as_str),
            Some("unknown-locked")
        );
    }

    let empty = TempDir::new("proof-access-empty");
    let empty_repo = empty.path().join("empty");
    fs::create_dir_all(&empty_repo).unwrap();
    let empty_state = empty_repo.join(".bench/proof-access-state.json");
    let completed = run_bin(
        "proof_access",
        &[
            "--repo".to_string(),
            empty_repo.to_string_lossy().into_owned(),
            "--state".to_string(),
            empty_state.to_string_lossy().into_owned(),
            "status".to_string(),
        ],
    );
    assert_eq!(completed.code, 0, "{}", completed.stderr);
    let empty_doc = status_doc(&completed);
    assert!(j_bool(&empty_doc, &["locked"]));
    assert_eq!(j_arr(&empty_doc, &["roots"]).len(), 0);
}

#[test]
fn test_status_does_not_trust_manifest_when_actual_mode_changes() {
    let fx = Fixture::new();
    assert_eq!(fx.run_tool(&[s("lock")]).code, 0);
    assert!(fx.state.is_file());
    let locked = status_doc(&fx.run_tool(&[s("status")]));
    assert!(j_bool(&locked, &["locked"]));
    fs::set_permissions(&fx.proofs, fs::Permissions::from_mode(0o755)).unwrap();
    let changed = fx.run_tool(&[s("status")]);
    assert_ne!(changed.code, 0, "{}", changed.combined());
    let document = status_doc(&changed);
    assert!(!j_bool(&document, &["locked"]));
    let proof_root = j_arr(&document, &["roots"])
        .iter()
        .find(|root| root.get_str("path") == Some(".bench/s2n-bignum/arm/proofs"))
        .expect("proofs root entry");
    assert_eq!(proof_root.get("locked").and_then(J::as_bool), Some(false));
    assert_eq!(proof_root.get("mode").and_then(J::as_str), Some("0755"));
    assert_eq!(
        proof_root.get("counts_source").and_then(J::as_str),
        Some("metadata-walk")
    );
    assert_eq!(
        proof_root.get("entries_all_locked").and_then(J::as_bool),
        Some(false)
    );
    fs::set_permissions(&fx.proofs, fs::Permissions::from_mode(0o000)).unwrap();
    let restored = status_doc(&fx.run_tool(&[s("status")]));
    assert!(j_bool(&restored, &["locked"]));
}

#[test]
fn test_unlock_run_logs_record_then_relocks() {
    let fx = Fixture::new();
    assert_eq!(fx.run_tool(&[s("lock")]).code, 0);
    let command = vec![s("/bin/cat"), fx.proof_file.to_string_lossy().into_owned()];
    let mut args = vec![
        s("unlock-run"),
        s("--reason"),
        s("unit test temp fixture access"),
        s("--operator"),
        s("tester"),
        s("--"),
    ];
    args.extend(command.iter().cloned());
    let completed = fx.run_tool(&args);
    assert_eq!(completed.code, 0, "{}", completed.stderr);
    assert!(
        completed.stdout.contains("TEMP_FIXTURE_SECRET"),
        "{}",
        completed.stdout
    );
    let records = fx.read_log();
    assert_eq!(records.len(), 1);
    let record = &records[0];
    assert!(j_bool(record, &["human_proof_access"]));
    assert_eq!(j_str(record, &["reason"]), "unit test temp fixture access");
    assert_eq!(j_str(record, &["operator"]), "tester");
    assert!(j_str(record, &["timestamp_utc"]).ends_with('Z'));
    assert!(record.get("git_head").is_some());
    let expected_root = fs::canonicalize(&fx.repo)
        .unwrap()
        .to_string_lossy()
        .into_owned();
    assert_eq!(j_str(record, &["root"]), expected_root);
    let opened = j_str_array(record, &["paths_opened"]);
    assert!(opened.iter().any(|p| p == ".bench/s2n-bignum/arm/proofs"));
    assert!(opened.iter().any(|p| p == ".bench/ml_files"));
    assert_eq!(j_str_array(record, &["command"]), command);
    let log_text = fs::read_to_string(&fx.log).unwrap();
    assert!(!log_text.contains("TEMP_FIXTURE_SECRET"));
    assert!(!log_text.contains("TEMP_ML_FILES_SECRET"));
    assert_locked_open_denied(&fx.proof_file);
    assert_locked_open_denied(&fx.ml_file);
    let status = status_doc(&fx.run_tool(&[s("status")]));
    assert!(j_bool(&status, &["locked"]));
}

#[test]
fn test_unlock_run_missing_reason_refuses_without_unlock_or_record() {
    let fx = Fixture::new();
    assert_eq!(fx.run_tool(&[s("lock")]).code, 0);
    let command = vec![s("/bin/echo"), s("should not see fixture")];
    let mut missing_reason = vec![s("unlock-run"), s("--operator"), s("tester"), s("--")];
    missing_reason.extend(command.iter().cloned());
    let missing = fx.run_tool(&missing_reason);
    assert_ne!(missing.code, 0, "{}", missing.combined());
    assert!(missing.stderr.contains("--reason"), "{}", missing.stderr);
    assert!(fx.read_log().is_empty());
    assert_locked_open_denied(&fx.proof_file);
    assert!(!missing.stdout.contains("should not see fixture"));
    let mut missing_operator = vec![s("unlock-run"), s("--reason"), s("no operator"), s("--")];
    missing_operator.extend(command.iter().cloned());
    let missing_op_run = fx.run_tool(&missing_operator);
    assert_ne!(missing_op_run.code, 0, "{}", missing_op_run.combined());
    assert!(fx.read_log().is_empty());
    assert_locked_open_denied(&fx.proof_file);
}

#[test]
fn test_failure_command_still_relocks_and_logs() {
    let fx = Fixture::new();
    assert_eq!(fx.run_tool(&[s("lock")]).code, 0);
    let failed = fx.run_tool(&[
        s("unlock-run"),
        s("--reason"),
        s("failure path test"),
        s("--operator"),
        s("tester"),
        s("--"),
        s("/bin/sh"),
        s("-c"),
        s("exit 7"),
    ]);
    assert_eq!(failed.code, 7, "{}", failed.combined());
    assert_eq!(fx.read_log().len(), 1);
    assert_locked_open_denied(&fx.proof_file);
    let status = status_doc(&fx.run_tool(&[s("status")]));
    assert!(j_bool(&status, &["locked"]));
}

#[test]
fn test_unwritable_record_fails_closed() {
    let fx = Fixture::new();
    assert_eq!(fx.run_tool(&[s("lock")]).code, 0);
    let missing_log = fx
        .repo
        .join("research/axis-a/does-not-exist/consultations.jsonl");
    let completed = run_bin(
        "proof_access",
        &[
            s("--repo"),
            fx.repo.to_string_lossy().into_owned(),
            s("--state"),
            fx.state.to_string_lossy().into_owned(),
            s("--log"),
            missing_log.to_string_lossy().into_owned(),
            s("unlock-run"),
            s("--reason"),
            s("unwritable log test"),
            s("--operator"),
            s("tester"),
            s("--"),
            s("/bin/echo"),
            s("must not run"),
        ],
    );
    assert_ne!(completed.code, 0, "{}", completed.combined());
    assert!(!completed.stdout.contains("must not run"));
    assert_locked_open_denied(&fx.proof_file);
}

#[test]
fn test_persistent_unlock_logs_and_relock_restores_lock() {
    let fx = Fixture::new();
    assert_eq!(fx.run_tool(&[s("lock")]).code, 0);
    let unlocked = fx.run_tool(&[
        s("unlock"),
        s("--reason"),
        s("persistent unlock test"),
        s("--operator"),
        s("tester"),
    ]);
    assert_eq!(unlocked.code, 0, "{}", unlocked.stderr);
    let records = fx.read_log();
    assert_eq!(records.len(), 1);
    assert!(j_bool(&records[0], &["human_proof_access"]));
    let status = status_doc(&fx.run_tool(&[s("status")]));
    assert!(!j_bool(&status, &["locked"]));
    assert_eq!(
        j_arr(&status, &["roots"])[0]
            .get("mode")
            .and_then(J::as_str),
        Some("0755")
    );
    let relocked = fx.run_tool(&[s("relock")]);
    assert_eq!(relocked.code, 0, "{}", relocked.stderr);
    assert_locked_open_denied(&fx.proof_file);
    assert!(j_bool(
        &status_doc(&fx.run_tool(&[s("status")])),
        &["locked"]
    ));
}

//! XCII.230 — the frozen sealed selection is invariant to later records.
//!
//! XCII.227's strata pre-registration and XCII.228's engine freeze name all 12
//! sealed targets.  A naive re-derivation of the "touched" op set would fold
//! those names back in and collapse the eligible pool.  The selector now reads
//! the *recorded* `touched_ops` from `research/sealed/targets.json` in
//! `--recheck` mode, so a later receipt cannot move the selection.
//!
//! These tests pin that behaviour:
//!
//! 1. the frozen manifest is still `4437f90f…`;
//! 2. a synthetic receipt that names a sealed target's task and op is reported
//!    as *ignored contamination*, and the selection is unchanged (this makes the
//!    test non-vacuous: the probe really would contaminate a naive rule);
//! 3. `--recheck` writes nothing, and generation still reproduces the committed
//!    manifest byte for byte (so the fix did not reselect).

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Mutex, MutexGuard};

use sha2::{Digest, Sha256};

const FROZEN_HASH: &str = "4437f90f50a3da63f2cbb14eda5271525b4227666126eb151303b62ed0908605";

fn repo() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn manifest_path() -> PathBuf {
    repo().join("research/sealed/targets.json")
}

fn manifest_bytes() -> Vec<u8> {
    fs::read(manifest_path()).expect("read research/sealed/targets.json")
}

fn sha256(bytes: &[u8]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(bytes);
    hasher
        .finalize()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

fn temp_dir(tag: &str) -> PathBuf {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .expect("clock")
        .as_nanos();
    let dir = std::env::temp_dir().join(format!(
        "tekmerion-xcii230-{}-{tag}-{nanos}",
        std::process::id()
    ));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("create temp dir");
    dir
}

fn script() -> PathBuf {
    repo().join("tools/select_sealed_targets.py")
}

static PROOF_ACCESS_LOCK: Mutex<()> = Mutex::new(());

fn proof_access() -> PathBuf {
    repo().join("tools/proof_access.py")
}

/// Serializes proof access in this test binary and restores the default-deny
/// lock on drop, including when a test panics while unlocked.
struct ProofAccessGuard {
    _guard: MutexGuard<'static, ()>,
}

impl ProofAccessGuard {
    fn acquire() -> ProofAccessGuard {
        ProofAccessGuard {
            _guard: PROOF_ACCESS_LOCK.lock().unwrap_or_else(|e| e.into_inner()),
        }
    }
}

impl Drop for ProofAccessGuard {
    fn drop(&mut self) {
        let _ = Command::new("python3")
            .arg(proof_access())
            .arg("relock")
            .current_dir(repo())
            .output();
    }
}

fn assert_locked() {
    let status = Command::new("python3")
        .arg(proof_access())
        .arg("status")
        .current_dir(repo())
        .output()
        .unwrap_or_else(|e| panic!("running proof_access status: {e}"));
    assert!(status.status.success(), "proof_access status failed");
    assert!(
        String::from_utf8_lossy(&status.stdout).contains("\"locked\": true"),
        "the proof tree must be locked; status: {}",
        String::from_utf8_lossy(&status.stdout)
    );
}

/// Run generation through the sanctioned logged `unlock-run` path with a
/// temporary exposure log (the selector hashes the default-deny locked proof
/// specs).  The tree is re-locked before this returns.
fn generate_unlocked(log: &Path, out: &Path) -> std::process::Output {
    Command::new("python3")
        .arg(proof_access())
        .arg("--log")
        .arg(log)
        .arg("unlock-run")
        .arg("--reason")
        .arg("unit test: selector generation reproduces the frozen manifest")
        .arg("--operator")
        .arg("test-suite")
        .arg("--")
        .arg("python3")
        .arg(script())
        .arg("--out")
        .arg(out)
        .current_dir(repo())
        .output()
        .unwrap_or_else(|e| panic!("running proof_access unlock-run: {e}"))
}

#[test]
fn the_frozen_manifest_hash_is_still_4437f90f() {
    assert_eq!(
        sha256(&manifest_bytes()),
        FROZEN_HASH,
        "the frozen selection must not be reselected"
    );
}

#[test]
fn a_later_receipt_does_not_change_the_selection() {
    let dir = temp_dir("invariance");
    let probe = dir.join("xcii230-invariance-probe.md");
    fs::write(
        &probe,
        "# XCII.230 invariance probe\n\n\
         This synthetic later record names a sealed target exactly:\n\n\
         `arm.bignum_montifier.BIGNUM_MONTIFIER_CORRECT` (op `montifier`).\n\n\
         It must not be treated as prior-work evidence.\n",
    )
    .expect("write probe receipt");

    let before = manifest_bytes();

    let output = Command::new("python3")
        .arg(script())
        .arg("--recheck")
        .arg("--receipts")
        .arg(&dir)
        .current_dir(repo())
        .output()
        .unwrap_or_else(|e| panic!("run {}: {e}", script().display()));
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);

    assert!(
        output.status.success(),
        "--recheck must ignore a later receipt: stdout:\n{stdout}\nstderr:\n{stderr}"
    );
    assert!(
        stdout.contains("selection unchanged"),
        "recheck did not report the selection unchanged:\n{stdout}"
    );
    // Non-vacuity: the probe is a real contamination that the recorded set
    // neutralises.  A naive rule would add `montifier` to the touched set.
    assert!(
        stdout.contains("would add 1 touched op(s), ignored: montifier"),
        "the probe was not recognized as contaminating evidence:\n{stdout}"
    );

    assert_eq!(
        manifest_bytes(),
        before,
        "--recheck must not write the manifest"
    );
    assert_eq!(
        sha256(&manifest_bytes()),
        FROZEN_HASH,
        "the frozen selection changed after the probe receipt"
    );

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn recheck_passes_and_generation_reproduces_the_frozen_manifest() {
    let check = Command::new("python3")
        .arg(script())
        .arg("--recheck")
        .current_dir(repo())
        .output()
        .unwrap_or_else(|e| panic!("run {}: {e}", script().display()));
    assert!(
        check.status.success(),
        "plain --recheck failed: {}\n{}",
        String::from_utf8_lossy(&check.stdout),
        String::from_utf8_lossy(&check.stderr)
    );
    assert!(
        String::from_utf8_lossy(&check.stdout).contains("selection unchanged"),
        "plain --recheck did not report the selection unchanged"
    );

    let _guard = ProofAccessGuard::acquire();
    let dir = temp_dir("regenerate");
    let regenerated = dir.join("targets.json");
    let log = dir.join("proof-consultations.jsonl");
    let gen = generate_unlocked(&log, &regenerated);
    assert!(
        gen.status.success(),
        "generation failed: {}\n{}",
        String::from_utf8_lossy(&gen.stdout),
        String::from_utf8_lossy(&gen.stderr)
    );
    let log_text = fs::read_to_string(&log).expect("read temporary exposure log");
    let records: Vec<&str> = log_text.lines().filter(|l| !l.trim().is_empty()).collect();
    assert_eq!(records.len(), 1, "one exposure record is required");
    assert!(records[0].contains("\"human_proof_access\":true"));
    assert!(records[0].contains("\"operator\":\"test-suite\""));
    assert_locked();

    let produced = fs::read(&regenerated).expect("read regenerated manifest");
    assert_eq!(
        produced,
        manifest_bytes(),
        "generation must still reproduce the committed manifest byte for byte"
    );
    assert_eq!(
        sha256(&manifest_bytes()),
        FROZEN_HASH,
        "the frozen selection must remain 4437f90f…"
    );

    let _ = fs::remove_dir_all(&dir);
}

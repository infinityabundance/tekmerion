//! XCII.111 / T11.19.2 — the `adjudicate` wrapper admits only a checked verdict.
//!
//! These tests drive the real `adjudicate` binary (Cargo exposes it as
//! `CARGO_BIN_EXE_adjudicate`) on a synthetic transcript.  They prove the
//! wrapper's contract, not the kernel: a zero exit is not enough, the expected
//! statement digest must match, and the axiom mask must be exactly `[1,2,3]`.

use std::fs;
use std::path::PathBuf;
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

const CONCLUSION: &str = "9d9ec47e4885b1d3a26c56ebcdb18f56d6779833a21e8d053c848328d5c85c36";
const OBJECT: &str = "69c1adeec1824d01f50298217c074efc6084dbb8d50bacabdb7d399ebfb1a1a1";
const THEOREM: &str = "BIGNUM_ADD_CORRECT";

fn scratch() -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("clock")
        .as_nanos();
    let dir = std::env::temp_dir().join(format!("tekmerion-adjudicate-{nanos}"));
    fs::create_dir_all(&dir).expect("create scratch dir");
    dir
}

fn verdict_line(conclusion: &str, mask: &str, hyp: usize, frees: usize) -> String {
    format!(
        "some kernel prose\n\
         ===VERDICT=== status=checked theorem={THEOREM} conclusion_sha256={conclusion} \
         hyp={hyp} frees={frees} axiom_mask={mask} object_sha256={OBJECT}\n\
         ===END===\n"
    )
}

struct Fixture {
    dir: PathBuf,
    transcript: PathBuf,
    answer: PathBuf,
}

impl Fixture {
    fn new(transcript: &str) -> Fixture {
        let dir = scratch();
        let transcript_path = dir.join("transcript.txt");
        let answer_path = dir.join("answer.txt");
        fs::write(&transcript_path, transcript).expect("write transcript");
        fs::write(&answer_path, b"(MY_TAC)\n").expect("write answer");
        Fixture {
            dir,
            transcript: transcript_path,
            answer: answer_path,
        }
    }

    fn command(&self, conclusion: &str) -> Command {
        let mut command = Command::new(env!("CARGO_BIN_EXE_adjudicate"));
        command
            .arg("--theorem")
            .arg(THEOREM)
            .arg("--conclusion-sha256")
            .arg(conclusion)
            .arg("--object-sha256")
            .arg(OBJECT)
            .arg("--answer")
            .arg(&self.answer)
            .arg("--transcript")
            .arg(&self.transcript);
        command
    }

    fn run(&self, conclusion: &str, exit_code: i32) -> std::process::Output {
        self.command(conclusion)
            .arg("--exit-code")
            .arg(exit_code.to_string())
            .output()
            .expect("run adjudicate")
    }

    fn run_with_answer_digest(
        &self,
        conclusion: &str,
        exit_code: i32,
        answer_digest: &str,
    ) -> std::process::Output {
        self.command(conclusion)
            .arg("--exit-code")
            .arg(exit_code.to_string())
            .arg("--answer-digest")
            .arg(answer_digest)
            .output()
            .expect("run adjudicate")
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.dir);
    }
}

#[test]
fn a_matching_checked_verdict_is_admitted() {
    let fixture = Fixture::new(&verdict_line(CONCLUSION, "1,2,3", 0, 0));
    let output = fixture.run(CONCLUSION, 0);
    assert!(
        output.status.success(),
        "expected success, stderr={}",
        String::from_utf8_lossy(&output.stderr)
    );
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("CheckedVerdict"), "stdout={stdout}");
    assert!(stdout.contains("mask=[1, 2, 3]"), "stdout={stdout}");
}

#[test]
fn a_wrong_expected_statement_digest_is_refused() {
    let fixture = Fixture::new(&verdict_line(CONCLUSION, "1,2,3", 0, 0));
    let output = fixture.run(
        "0000000000000000000000000000000000000000000000000000000000000000",
        0,
    );
    assert_eq!(output.status.code(), Some(1));
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("ConclusionMismatch"), "stderr={stderr}");
    assert!(!String::from_utf8_lossy(&output.stdout).contains("CheckedVerdict"));
}

#[test]
fn a_zero_kernel_exit_without_a_verdict_is_refused() {
    let fixture = Fixture::new("kernel said No subgoals\n");
    let output = fixture.run(CONCLUSION, 0);
    assert_eq!(output.status.code(), Some(1));
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("MissingVerdict"), "stderr={stderr}");
}

#[test]
fn a_nonzero_kernel_exit_is_refused_even_with_a_verdict() {
    let fixture = Fixture::new(&verdict_line(CONCLUSION, "1,2,3", 0, 0));
    let output = fixture.run(CONCLUSION, 1);
    assert_eq!(output.status.code(), Some(1));
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("ProcessFailed"), "stderr={stderr}");
}

#[test]
fn a_non_foundational_axiom_mask_is_refused() {
    let fixture = Fixture::new(&verdict_line(CONCLUSION, "1,2,3,4", 0, 0));
    let output = fixture.run(CONCLUSION, 0);
    assert_eq!(output.status.code(), Some(1));
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("NonFoundationalAxiomMask"),
        "stderr={stderr}"
    );
}

/// T11.20.2: an omitted `--exit-code` is a usage error, not a zero exit.  The
/// adjudicator must refuse to run rather than defaulting to success.
#[test]
fn omitting_the_exit_code_is_refused() {
    let fixture = Fixture::new(&verdict_line(CONCLUSION, "1,2,3", 0, 0));
    let output = fixture
        .command(CONCLUSION)
        .output()
        .expect("run adjudicate without --exit-code");
    assert_eq!(
        output.status.code(),
        Some(2),
        "a usage error, not an admission"
    );
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("--exit-code is required"),
        "stderr={stderr}"
    );
    assert!(!String::from_utf8_lossy(&output.stdout).contains("CheckedVerdict"));
}

/// T11.20.2: the answer digest recorded when the answer was fed to the kernel is
/// the acceptance identity.  A recorded digest that differs from the answer file
/// is refused, even when every other field is valid.
#[test]
fn a_recorded_answer_digest_that_differs_from_the_file_is_refused() {
    let fixture = Fixture::new(&verdict_line(CONCLUSION, "1,2,3", 0, 0));
    let wrong = "0".repeat(64);
    let output = fixture.run_with_answer_digest(CONCLUSION, 0, &wrong);
    assert_eq!(output.status.code(), Some(1));
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("AnswerDigestMismatch"), "stderr={stderr}");
    assert!(!String::from_utf8_lossy(&output.stdout).contains("CheckedVerdict"));
}

/// T11.20.2, positive half: the digest of the file that was fed is accepted and
/// printed in the verdict line.
#[test]
fn a_matching_recorded_answer_digest_is_admitted() {
    let fixture = Fixture::new(&verdict_line(CONCLUSION, "1,2,3", 0, 0));
    let digest = sha256_hex(&fs::read(&fixture.answer).expect("answer"));
    let output = fixture.run_with_answer_digest(CONCLUSION, 0, &digest);
    assert!(
        output.status.success(),
        "stderr={}",
        String::from_utf8_lossy(&output.stderr)
    );
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        stdout.contains(&format!("answer_sha256={digest}")),
        "stdout={stdout}"
    );
}

/// Local SHA-256 helper so the test does not depend on the library's private one.
fn sha256_hex(bytes: &[u8]) -> String {
    use sha2::{Digest, Sha256};
    let mut hasher = Sha256::new();
    hasher.update(bytes);
    let digest = hasher.finalize();
    let mut out = String::with_capacity(64);
    for byte in digest {
        out.push_str(&format!("{byte:02x}"));
    }
    out
}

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

    fn run(&self, conclusion: &str, exit_code: i32) -> std::process::Output {
        Command::new(env!("CARGO_BIN_EXE_adjudicate"))
            .arg("--theorem")
            .arg(THEOREM)
            .arg("--conclusion-sha256")
            .arg(conclusion)
            .arg("--object-sha256")
            .arg(OBJECT)
            .arg("--answer")
            .arg(&self.answer)
            .arg("--transcript")
            .arg(&self.transcript)
            .arg("--exit-code")
            .arg(exit_code.to_string())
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

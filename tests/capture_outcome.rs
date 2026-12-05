//! XCII.163 / T11.30.1–T11.30.3 — the capture harness is a strict adjudicator.
//!
//! The first five tests drive the real `capture_outcome` binary (Cargo exposes it
//! as `CARGO_BIN_EXE_capture_outcome`) on synthetic transcripts.  They prove the
//! entailment rules, not the kernel: a non-zero exit and a tactic exception can
//! never be a residual, an empty-goal print is not a close, a close needs an
//! admitted adjudication, and the context key binds all six components.
//!
//! The last test drives the parser in `tekmerion::tools::emit`, so an emitted
//! `ACCSIM_TAC` call is validated exactly like an `ACCSTEPS_TAC` call.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

use tekmerion::tools::emit;

const KEY: &str = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";

fn scratch(tag: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("clock")
        .as_nanos();
    let dir = std::env::temp_dir().join(format!("tekmerion-capture-{tag}-{nanos}"));
    fs::create_dir_all(&dir).expect("create scratch dir");
    dir
}

struct Fixture {
    dir: PathBuf,
    transcript: PathBuf,
}

impl Fixture {
    fn new(tag: &str, transcript: &str) -> Fixture {
        let dir = scratch(tag);
        let transcript_path = dir.join("transcript.txt");
        fs::write(&transcript_path, transcript).expect("write transcript");
        Fixture {
            dir,
            transcript: transcript_path,
        }
    }

    fn command(&self) -> Command {
        let mut command = Command::new(env!("CARGO_BIN_EXE_capture_outcome"));
        command
            .arg("classify")
            .arg("--transcript")
            .arg(&self.transcript)
            .arg("--key")
            .arg(KEY);
        command
    }

    fn run(&self, exit_code: i32) -> std::process::Output {
        self.command()
            .arg("--exit-code")
            .arg(exit_code.to_string())
            .output()
            .expect("run capture_outcome")
    }

    fn run_adjudicated(
        &self,
        exit_code: i32,
        adjudicate_exit: i32,
        adjudicator_log: &str,
    ) -> std::process::Output {
        let log = self.dir.join("adjudicator.log");
        fs::write(&log, adjudicator_log).expect("write adjudicator log");
        self.command()
            .arg("--exit-code")
            .arg(exit_code.to_string())
            .arg("--adjudicate-exit")
            .arg(adjudicate_exit.to_string())
            .arg("--adjudicator-log")
            .arg(&log)
            .output()
            .expect("run capture_outcome")
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.dir);
    }
}

fn stdout_text(output: &std::process::Output) -> String {
    String::from_utf8_lossy(&output.stdout).to_string()
}

#[test]
fn a_nonzero_capture_exit_is_process_failed_not_residual() {
    let fixture = Fixture::new(
        "nonzero",
        "===RESIDUAL===\n2 subgoals (2 total)\n===END===\n",
    );
    let output = fixture.run(3);
    assert!(
        !output.status.success(),
        "a non-zero capture must not succeed"
    );
    assert_eq!(output.status.code(), Some(22));
    let stdout = stdout_text(&output);
    assert!(
        stdout.contains("\"outcome\":\"ProcessFailed\""),
        "stdout={stdout}"
    );
    assert!(
        !stdout.contains("\"subgoals\""),
        "a process failure must not carry a residual count: {stdout}"
    );
}

#[test]
fn a_tactic_exception_is_tactic_failed() {
    let fixture = Fixture::new(
        "exception",
        "===TACTIC EXCEPTION===\nFailure(\"mk_comb: bad term\")\n\
         ===RESIDUAL===\n1 subgoal\n===END===\n",
    );
    let output = fixture.run(0);
    assert_eq!(output.status.code(), Some(21));
    let stdout = stdout_text(&output);
    assert!(
        stdout.contains("\"outcome\":\"TacticFailed\""),
        "stdout={stdout}"
    );
    assert!(
        !stdout.contains("\"subgoals\""),
        "a tactic failure must not carry a residual count: {stdout}"
    );
    assert!(
        stdout.contains("mk_comb"),
        "the exception reason must be preserved: {stdout}"
    );
}

#[test]
fn an_empty_goal_print_alone_is_residual_not_closed() {
    let fixture = Fixture::new("empty-goal", "===RESIDUAL===\n===CLOSED===\n===END===\n");
    let output = fixture.run(0);
    assert_eq!(
        output.status.code(),
        Some(20),
        "an unadjudicated empty print is a residual, not a close"
    );
    let stdout = stdout_text(&output);
    assert!(
        stdout.contains("\"outcome\":\"Residual\""),
        "stdout={stdout}"
    );
    assert!(stdout.contains("\"subgoals\":0"), "stdout={stdout}");
    assert!(
        stdout.contains("\"verified_close\":false"),
        "stdout={stdout}"
    );
    assert!(!stdout.contains("\"outcome\":\"Closed\""));
}

#[test]
fn a_closed_outcome_requires_adjudication() {
    let fixture = Fixture::new(
        "closed",
        "===RESIDUAL===\n===CLOSED===\n\
         ===VERDICT=== status=checked theorem=BIGNUM_ADD_CORRECT\n===END===\n",
    );

    // A structured verdict with no adjudication is unobservable, never Closed.
    let unadjudicated = fixture.run(0);
    assert_ne!(unadjudicated.status.code(), Some(0));
    let stdout = stdout_text(&unadjudicated);
    assert!(
        stdout.contains("\"outcome\":\"Unobservable\""),
        "stdout={stdout}"
    );
    assert!(!stdout.contains("\"outcome\":\"Closed\""));

    // A failed adjudication is also not a close.
    let refused = fixture.run_adjudicated(0, 1, "Rejection: ConclusionMismatch");
    assert_ne!(refused.status.code(), Some(0));
    assert!(stdout_text(&refused).contains("\"outcome\":\"Unobservable\""));
    assert!(!stdout_text(&refused).contains("\"outcome\":\"Closed\""));

    // Only an admitted adjudication for the same theorem closes.
    let admitted = fixture.run_adjudicated(
        0,
        0,
        "CheckedVerdict theorem=BIGNUM_ADD_CORRECT hyp=0 frees=0 mask=[1, 2, 3]",
    );
    assert_eq!(
        admitted.status.code(),
        Some(0),
        "stdout={}",
        stdout_text(&admitted)
    );
    let stdout = stdout_text(&admitted);
    assert!(stdout.contains("\"outcome\":\"Closed\""), "stdout={stdout}");
    assert!(
        stdout.contains("\"theorem\":\"BIGNUM_ADD_CORRECT\""),
        "stdout={stdout}"
    );
    assert!(stdout.contains("\"adjudicated\":true"), "stdout={stdout}");
}

const COMPONENTS: [&str; 6] = [
    "binary",
    "specification",
    "candidate",
    "library",
    "kernel",
    "compiler",
];

fn context_key(dir: &Path) -> String {
    let mut command = Command::new(env!("CARGO_BIN_EXE_capture_outcome"));
    command.arg("context-key");
    for name in COMPONENTS {
        command.arg(format!("--{name}")).arg(dir.join(name));
    }
    let output = command.output().expect("run context-key");
    assert!(
        output.status.success(),
        "context-key failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let stdout = stdout_text(&output);
    let value = stdout
        .trim()
        .strip_prefix("K=")
        .unwrap_or_else(|| panic!("unexpected output {stdout:?}"));
    assert_eq!(value.len(), 64, "not a SHA-256 hex digest: {value:?}");
    value.to_string()
}

#[test]
fn the_context_key_binds_all_six_components() {
    let baseline = scratch("context-base");
    let bodies: [&[u8]; 6] = [
        b"binary",
        b"spec",
        b"candidate",
        b"library",
        b"kernel",
        b"c",
    ];
    // Give each component its own content so a change is unambiguous.
    for (name, body) in COMPONENTS.iter().zip(bodies.iter()) {
        fs::write(baseline.join(name), body).expect("write baseline component");
    }
    let base_key = context_key(&baseline);

    for (index, name) in COMPONENTS.iter().enumerate() {
        let changed = scratch(&format!("context-{name}"));
        for (other, body) in COMPONENTS.iter().zip(bodies.iter()) {
            let body: &[u8] = if other == name {
                b"different-content"
            } else {
                body
            };
            fs::write(changed.join(other), body).expect("write changed component");
        }
        let changed_key = context_key(&changed);
        assert_ne!(
            changed_key, base_key,
            "changing `{name}` (index {index}) did not change the context key"
        );
        let _ = fs::remove_dir_all(&changed);
    }
    let _ = fs::remove_dir_all(&baseline);
}

#[test]
fn an_accsim_call_is_validated_like_accsteps() {
    // Both families share the upstream `anums snums` signature.
    let accsteps =
        emit::emitted_accumulate_calls("ARM_ACCSTEPS_TAC EXEC [3;5;6;7] (1--8)").expect("accsteps");
    let accsim =
        emit::emitted_accumulate_calls("ARM_ACCSIM_TAC EXEC [3;5;6;7] (1--8)").expect("accsim");
    assert_eq!(accsteps, accsim, "the same call must parse identically");
    assert_eq!(accsim.len(), 1);
    assert_eq!(accsim[0].interval, (1, 8));
    assert_eq!(accsim[0].steps, vec![3, 5, 6, 7]);

    // The range form is a real upstream overload, with its own interval.
    let range =
        emit::emitted_accumulate_calls("ARM_ACCSTEPS_TAC EXEC (1--13) (14--22)").expect("range");
    assert_eq!(range.len(), 1);
    assert_eq!(range[0].interval, (14, 22));
    assert_eq!(range[0].steps.first(), Some(&1));
    assert_eq!(range[0].steps.last(), Some(&13));

    // Malformed ACCSIM syntax must be refused exactly like malformed ACCSTEPS.
    for malformed in [
        "ARM_ACCSIM_TAC EXEC [3;5",
        "ARM_ACCSIM_TAC EXEC [3;`x`] (1--8)",
        "ARM_ACCSIM_TAC EXEC [3;5] ",
        "ARM_ACCSIM_TAC EXEC [3;5] (0--8)",
        "ARM_ACCSIM_TAC EXEC [3;5] (9--8)",
        "ARM_ACCSIM_TAC <exec> [3] (1--8)",
    ] {
        assert!(
            emit::emitted_accumulate_calls(malformed).is_err(),
            "malformed ACCSIM call was accepted: {malformed:?}"
        );
    }

    // A mixed tactic yields both calls in source order.
    let mixed = "ARM_ACCSTEPS_TAC EXEC [1] (1--4) THEN ARM_ACCSIM_TAC EXEC [2;3] (1--4)";
    let calls = emit::emitted_accumulate_calls(mixed).expect("mixed");
    assert_eq!(calls.len(), 2);
    assert_eq!(calls[0].steps, vec![1]);
    assert_eq!(calls[1].steps, vec![2, 3]);
}

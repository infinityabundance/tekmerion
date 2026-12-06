//! XCII.166 / T11.31.1–T11.31.3 — capture exactness and the two identities.
//!
//! The first tests drive the real `capture_outcome` binary (Cargo exposes it as
//! `CARGO_BIN_EXE_capture_outcome`) on synthetic transcripts.  They prove the
//! entailment rules: a non-zero exit and a tactic exception can never be a
//! residual, an empty-goal print is not a close, a close needs an admitted
//! adjudication, only the final residual block is read, and a theorem name must
//! match as an exact field.
//!
//! The identity tests drive `context-key` and prove that the problem identity is
//! stable across refinement attempts while the attempt identity is not, and that
//! the logical environment is hashed in load order (reordering two lemma files
//! changes the key).
//!
//! The last test drives the parser in `tekmerion::tools::emit`, so an emitted
//! `ACCSIM_TAC` call is validated exactly like an `ACCSTEPS_TAC` call.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

use sha2::{Digest, Sha256};
use tekmerion::tools::emit;

const PROBLEM: &str = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";
const ATTEMPT: &str = "fedcba9876543210fedcba9876543210fedcba9876543210fedcba9876543210";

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
            .arg("--problem")
            .arg(PROBLEM)
            .arg("--attempt")
            .arg(ATTEMPT);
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

#[test]
fn an_earlier_goal_count_is_not_reported() {
    // An earlier `5 subgoals` before the block must not win over the final `1`.
    let fixture = Fixture::new(
        "earlier-count",
        "5 subgoals (5 total)\n\
         0 [`earlier output`]\n\
         ===RESIDUAL===\n\
         1 subgoal (1 total)\n\
         0 [`final goal`]\n\
         ===END===\n",
    );
    let output = fixture.run(0);
    assert_eq!(output.status.code(), Some(20));
    let stdout = stdout_text(&output);
    assert!(
        stdout.contains("\"outcome\":\"Residual\""),
        "stdout={stdout}"
    );
    assert!(
        stdout.contains("\"subgoals\":1"),
        "only the final block may be reported: {stdout}"
    );
    assert!(!stdout.contains("\"subgoals\":5"), "stdout={stdout}");
}

#[test]
fn a_duplicate_residual_block_is_rejected() {
    let fixture = Fixture::new(
        "duplicate-residual",
        "===RESIDUAL===\n1 subgoal (1 total)\n===END===\n\
         ===RESIDUAL===\n2 subgoals (2 total)\n===END===\n",
    );
    let output = fixture.run(0);
    assert_eq!(output.status.code(), Some(23));
    let stdout = stdout_text(&output);
    assert!(
        stdout.contains("\"outcome\":\"Unobservable\""),
        "stdout={stdout}"
    );
    assert!(
        !stdout.contains("\"subgoals\""),
        "a duplicated record must not yield a count: {stdout}"
    );
}

#[test]
fn a_theorem_name_must_match_exactly() {
    let fixture = Fixture::new(
        "exact-theorem",
        "===RESIDUAL===\n===CLOSED===\n\
         ===VERDICT=== status=checked theorem=BIGNUM_ADD_CORRECT\n===END===\n",
    );
    // A superstring of the theorem name must not be admitted.
    let superstring = fixture.run_adjudicated(
        0,
        0,
        "CheckedVerdict theorem=BIGNUM_ADD_CORRECT_EXTRA hyp=0",
    );
    assert_eq!(superstring.status.code(), Some(23));
    assert!(
        stdout_text(&superstring).contains("\"outcome\":\"Unobservable\""),
        "stdout={}",
        stdout_text(&superstring)
    );
    assert!(!stdout_text(&superstring).contains("\"outcome\":\"Closed\""));
    // The exact field still closes.
    let exact = fixture.run_adjudicated(
        0,
        0,
        "CheckedVerdict theorem=BIGNUM_ADD_CORRECT hyp=0 frees=0",
    );
    assert_eq!(exact.status.code(), Some(0));
    assert!(stdout_text(&exact).contains("\"outcome\":\"Closed\""));
}

const COMPONENTS: [&str; 6] = [
    "binary",
    "specification",
    "candidate",
    "library",
    "kernel",
    "execution",
];

struct Identities {
    problem: String,
    attempt: String,
}

fn identities(dir: &Path) -> Identities {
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
    let field = |prefix: &str| -> String {
        let value = stdout
            .lines()
            .find_map(|line| line.strip_prefix(prefix))
            .unwrap_or_else(|| panic!("no {prefix:?} line in {stdout:?}"));
        assert_eq!(value.len(), 64, "not a SHA-256 hex digest: {value:?}");
        value.to_string()
    };
    Identities {
        problem: field("P="),
        attempt: field("A="),
    }
}

fn write_components(dir: &Path, bodies: [&[u8]; 6]) {
    for (name, body) in COMPONENTS.iter().zip(bodies.iter()) {
        fs::write(dir.join(name), body).expect("write component");
    }
}

#[test]
fn changing_only_the_candidate_changes_the_attempt_not_the_problem() {
    let baseline = scratch("identity-base");
    write_components(
        &baseline,
        [
            b"binary",
            b"spec",
            b"candidate",
            b"library",
            b"kernel",
            b"exec",
        ],
    );
    let base = identities(&baseline);

    // A refinement attempt changes only the candidate: P is stable, A moves.
    let refined = scratch("identity-candidate");
    write_components(
        &refined,
        [
            b"binary",
            b"spec",
            b"candidate-2",
            b"library",
            b"kernel",
            b"exec",
        ],
    );
    let attempt = identities(&refined);
    assert_eq!(
        attempt.problem, base.problem,
        "P must not depend on the candidate"
    );
    assert_ne!(
        attempt.attempt, base.attempt,
        "A must depend on the candidate"
    );

    // A different binary changes both identities.
    let other_binary = scratch("identity-binary");
    write_components(
        &other_binary,
        [
            b"binary-2",
            b"spec",
            b"candidate",
            b"library",
            b"kernel",
            b"exec",
        ],
    );
    let binary = identities(&other_binary);
    assert_ne!(binary.problem, base.problem, "P must depend on the binary");
    assert_ne!(
        binary.attempt, base.attempt,
        "A carries P, so it must move too"
    );

    for dir in [&baseline, &refined, &other_binary] {
        let _ = fs::remove_dir_all(dir);
    }
}

#[test]
fn reordering_two_lemma_files_changes_the_key() {
    let dir = scratch("identity-lemmas");
    write_components(
        &dir,
        [
            b"binary",
            b"spec",
            b"candidate",
            b"unused",
            b"kernel",
            b"exec",
        ],
    );
    let lemma_a = dir.join("lemma_a.ml");
    let lemma_b = dir.join("lemma_b.ml");
    fs::write(&lemma_a, b"let a = 1;;\n").expect("write lemma_a");
    fs::write(&lemma_b, b"let b = 2;;\n").expect("write lemma_b");
    let hash = |path: &Path| {
        let bytes = fs::read(path).expect("read lemma");
        let mut hasher = Sha256::new();
        hasher.update(&bytes);
        format!("{:x}", hasher.finalize())
    };
    // The manifest records hashes in load order; it is deliberately not sorted.
    let ordered = format!(
        "{}  {}\n{}  {}\n",
        hash(&lemma_a),
        lemma_a.display(),
        hash(&lemma_b),
        lemma_b.display()
    );
    let reordered = format!(
        "{}  {}\n{}  {}\n",
        hash(&lemma_b),
        lemma_b.display(),
        hash(&lemma_a),
        lemma_a.display()
    );
    fs::write(dir.join("library"), ordered).expect("write ordered library");
    let first = identities(&dir);
    fs::write(dir.join("library"), reordered).expect("write reordered library");
    let second = identities(&dir);
    assert_ne!(
        first.problem, second.problem,
        "reordering lemma files must change the problem identity"
    );
    assert_ne!(
        first.attempt, second.attempt,
        "the attempt identity carries P, so it must change too"
    );
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn the_problem_identity_binds_its_own_components() {
    let baseline = scratch("problem-base");
    write_components(
        &baseline,
        [
            b"binary",
            b"spec",
            b"candidate",
            b"library",
            b"kernel",
            b"exec",
        ],
    );
    let base = identities(&baseline);

    // Each problem component moves P (and therefore A); each attempt component
    // moves A only.
    for name in COMPONENTS {
        let changed_dir = scratch(&format!("problem-{name}"));
        let is_problem = matches!(name, "binary" | "specification" | "library" | "kernel");
        for other in COMPONENTS {
            let body: &[u8] = if other == name {
                b"different-content"
            } else {
                match other {
                    "binary" => b"binary",
                    "specification" => b"spec",
                    "candidate" => b"candidate",
                    "library" => b"library",
                    "kernel" => b"kernel",
                    _ => b"exec",
                }
            };
            fs::write(changed_dir.join(other), body).expect("write changed component");
        }
        let changed = identities(&changed_dir);
        if is_problem {
            assert_ne!(
                changed.problem, base.problem,
                "changing `{name}` must change the problem identity"
            );
            assert_ne!(changed.attempt, base.attempt);
        } else {
            assert_eq!(
                changed.problem, base.problem,
                "changing `{name}` must not change the problem identity"
            );
            assert_ne!(
                changed.attempt, base.attempt,
                "changing `{name}` must change the attempt identity"
            );
        }
        let _ = fs::remove_dir_all(&changed_dir);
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

// ---------------------------------------------------------------------------
// T11.33: observation honesty
// ---------------------------------------------------------------------------

/// A residual block carrying one conclusion per entry.  The parser splits a
/// new goal at each line that begins with a backtick.
fn residual_block(goals: &[&str]) -> String {
    let mut text = format!(
        "===RESIDUAL===\n{} subgoals ({} total)\n\n",
        goals.len(),
        goals.len()
    );
    for goal in goals {
        text.push_str(goal);
        text.push('\n');
    }
    text.push_str("===END===\n");
    text
}

#[test]
fn an_extraction_failure_is_unobservable_not_a_zero_residual() {
    let fixture = Fixture::new(
        "extraction-failure",
        "===RESIDUAL===\n\
         ===EXTRACTION FAILURE===\n\
         Failure(\"hd: empty goal stack\")\n\
         ===END===\n",
    );
    let output = fixture.run(0);
    assert_eq!(
        output.status.code(),
        Some(23),
        "an extraction failure must exit 23, never as a residual"
    );
    let stdout = stdout_text(&output);
    assert!(
        stdout.contains("\"outcome\":\"Unobservable\""),
        "stdout={stdout}"
    );
    assert!(
        stdout.contains("hd: empty goal stack"),
        "the exception text must be preserved: {stdout}"
    );
    assert!(
        !stdout.contains("\"subgoals\""),
        "an extraction failure must carry no residual count: {stdout}"
    );
}

#[test]
fn the_capture_driver_propagates_an_extraction_failure() {
    let script =
        fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("tools/capture_emitted.sh"))
            .expect("read tools/capture_emitted.sh");
    assert!(
        script.contains("===EXTRACTION FAILURE==="),
        "the driver must report an extraction failure"
    );
    assert!(
        !script.contains("with _ -> ()"),
        "the silent `with _ -> ()` swallow must be gone"
    );
}

#[test]
fn a_missing_expected_manifest_component_is_open_with_its_path_and_is_an_error() {
    let dir = scratch("manifest-missing");
    let missing = dir.join("absent-libzarith.a");
    let output_path = dir.join("execution.manifest");
    let output = Command::new(env!("CARGO_BIN_EXE_capture_outcome"))
        .arg("manifest")
        .arg("--kind")
        .arg("execution")
        .arg("--output")
        .arg(&output_path)
        .arg("--hash")
        .arg(&missing)
        .output()
        .expect("run capture_outcome manifest");
    assert_eq!(
        output.status.code(),
        Some(5),
        "a missing expected component is an error, not a skip"
    );
    let text = fs::read_to_string(&output_path).expect("read the manifest");
    assert!(text.contains("closure=open"), "manifest={text}");
    assert!(
        text.contains(&format!("missing={}", missing.display())),
        "the missing path must be recorded: {text}"
    );
    assert!(!text.contains("closure=complete"), "manifest={text}");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_fully_hashed_manifest_is_recorded_complete() {
    let dir = scratch("manifest-complete");
    let component = Path::new(env!("CARGO_MANIFEST_DIR")).join("Cargo.toml");
    let output_path = dir.join("library.manifest");
    let output = Command::new(env!("CARGO_BIN_EXE_capture_outcome"))
        .arg("manifest")
        .arg("--kind")
        .arg("library")
        .arg("--output")
        .arg(&output_path)
        .arg("--hash")
        .arg(&component)
        .output()
        .expect("run capture_outcome manifest");
    assert_eq!(output.status.code(), Some(0));
    let text = fs::read_to_string(&output_path).expect("read the manifest");
    assert!(
        text.contains("manifest=library closure=complete"),
        "manifest={text}"
    );
    assert!(!text.contains("missing="), "manifest={text}");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_declared_unhashed_component_is_recorded_open_without_being_an_error() {
    let dir = scratch("manifest-open");
    let output_path = dir.join("execution.manifest");
    let output = Command::new(env!("CARGO_BIN_EXE_capture_outcome"))
        .arg("manifest")
        .arg("--kind")
        .arg("execution")
        .arg("--output")
        .arg(&output_path)
        .arg("--unhashed")
        .arg("system-libc")
        .output()
        .expect("run capture_outcome manifest");
    assert_eq!(output.status.code(), Some(4));
    let text = fs::read_to_string(&output_path).expect("read the manifest");
    assert!(text.contains("closure=open"), "manifest={text}");
    assert!(text.contains("unhashed=system-libc"), "manifest={text}");
    let _ = fs::remove_dir_all(&dir);
}

const ENTRY_GOAL: &str = "`read PC s = word pc /\\ bignum_from_memory (z,0) s = lowdigits x 0`";
const BODY_GOAL: &str = "`val (read X3 s) = 0 <=> bigdigit x j = 0 /\\ highdigits x (j + 1) = 0`";

#[test]
fn the_same_goal_at_a_different_stack_position_has_the_same_role() {
    let transcript = residual_block(&[
        ENTRY_GOAL, ENTRY_GOAL, BODY_GOAL, ENTRY_GOAL, ENTRY_GOAL, BODY_GOAL,
    ]);
    let fixture = Fixture::new("role-position", &transcript);
    let output = Command::new(env!("CARGO_BIN_EXE_capture_outcome"))
        .arg("role")
        .arg("--transcript")
        .arg(&fixture.transcript)
        .output()
        .expect("run capture_outcome role");
    assert!(output.status.success(), "role failed: {output:?}");
    let stdout = stdout_text(&output);
    let mut roles = std::collections::BTreeMap::new();
    for line in stdout.lines() {
        let index = line
            .split_whitespace()
            .find_map(|f| f.strip_prefix("index="))
            .and_then(|v| v.parse::<usize>().ok())
            .expect("an index on every GOAL line");
        let role = line
            .split_whitespace()
            .find_map(|f| f.strip_prefix("role="))
            .expect("a role on every GOAL line")
            .to_string();
        roles.insert(index, role);
    }
    assert_eq!(roles.len(), 6, "stdout={stdout}");
    assert_eq!(roles[&2], roles[&5], "position must not change the role");
    assert_eq!(roles[&2], "transition-preserves-invariant");
    assert_ne!(roles[&0], roles[&2], "different goals must not collide");
}

#[test]
fn an_observation_records_the_role_the_context_and_both_identities() {
    let dir = scratch("observation");
    let snapshot = dir.join("snapshot.txt");
    fs::write(&snapshot, "`goal`").expect("write snapshot");
    let output = Command::new(env!("CARGO_BIN_EXE_capture_outcome"))
        .arg("observation")
        .arg("--problem")
        .arg(PROBLEM)
        .arg("--attempt")
        .arg(ATTEMPT)
        .arg("--region")
        .arg("region=0x40..0x44@0x40")
        .arg("--induction")
        .arg("initialisation")
        .arg("--invariant")
        .arg("invariant=val(read X3 s)=0")
        .arg("--transition")
        .arg("transition=0x40:str")
        .arg("--subgoals")
        .arg("1")
        .arg("--snapshot")
        .arg(&snapshot)
        .output()
        .expect("run capture_outcome observation");
    assert!(output.status.success(), "observation failed: {output:?}");
    let stdout = stdout_text(&output);
    assert!(
        stdout.contains(&format!("\"problem\":\"{PROBLEM}\"")),
        "stdout={stdout}"
    );
    assert!(
        stdout.contains(&format!("\"attempt\":\"{ATTEMPT}\"")),
        "stdout={stdout}"
    );
    assert!(
        stdout.contains("\"role\":\"entry-establishes-invariant\""),
        "stdout={stdout}"
    );
    assert!(stdout.contains("\"obligation\":{"), "stdout={stdout}");
    assert!(
        stdout.contains("induction-rule:initialisation"),
        "stdout={stdout}"
    );
    let _ = fs::remove_dir_all(&dir);
}

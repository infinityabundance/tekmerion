//! T11.130 acceptance tests: native Rust CLI experience and execution
//! observability. Exercises real repository fixtures/data and the compiled
//! `tekmerion` binary. No Python is invoked.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

use tekmerion::tools::execution_event::ExecutionEvent;
use tekmerion::tools::json::{self, Json};
use tekmerion::tools::observability::{CompletionReport, Renderer, SafeRenderer, Verdict};
use tekmerion::tools::refcheck;
use tekmerion::tools::schema_validate;
use tekmerion::tools::verify::{execute_verification, RunOutcome, VerifyOptions};

static COUNTER: AtomicU64 = AtomicU64::new(0);

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn bin() -> &'static str {
    env!("CARGO_BIN_EXE_tekmerion")
}

fn temp_dir(label: &str) -> PathBuf {
    let serial = COUNTER.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!(
        "tekmerion-t11-130-{label}-{}-{}-{}",
        std::process::id(),
        tekmerion::tools::proc::now_unix_ms(),
        serial
    ));
    fs::create_dir_all(&dir).expect("create temp dir");
    dir
}

struct Output {
    code: i32,
    stdout: String,
    stderr: String,
}

fn run(args: &[&str], env: &[(&str, &str)]) -> Output {
    let mut command = Command::new(bin());
    command.current_dir(repo_root()).args(args);
    for (key, value) in env {
        command.env(key, value);
    }
    let output = command.output().expect("run tekmerion");
    Output {
        code: output.status.code().unwrap_or(-1),
        stdout: String::from_utf8_lossy(&output.stdout).into_owned(),
        stderr: String::from_utf8_lossy(&output.stderr).into_owned(),
    }
}

fn parse_json_line(text: &str) -> Json {
    json::parse(text.trim().as_bytes()).unwrap_or_else(|error| {
        panic!("expected JSON line: {error}\n{text}");
    })
}

fn validate_schema(relative: &str, value: &Json) {
    let path = repo_root().join(relative);
    schema_validate::validate_file(&path, value)
        .unwrap_or_else(|errors| panic!("{relative} validation failed: {errors:?}"));
}

fn verify_cert_cmd(state: &Path, extra: &[&str]) -> Output {
    let mut args = vec![
        "verify",
        "tests/fixtures/native/add_comm_8.cert",
        "--state-dir",
        state.to_str().unwrap(),
    ];
    args.extend_from_slice(extra);
    run(&args, &[])
}

#[test]
fn t11_130_2_event_stream_schema_and_stream_separation() {
    let state = temp_dir("stream");
    let output = verify_cert_cmd(&state, &["--format", "ndjson"]);
    assert_eq!(output.code, 0, "stderr: {}", output.stderr);
    let lines: Vec<&str> = output
        .stdout
        .lines()
        .filter(|l| !l.trim().is_empty())
        .collect();
    assert!(
        lines.len() >= 5,
        "expected events + report, got {}",
        lines.len()
    );
    let mut events = Vec::new();
    for (index, line) in lines.iter().enumerate() {
        let value = parse_json_line(line);
        let schema = value.get("schema").and_then(Json::as_str).unwrap_or("");
        if index == lines.len() - 1 {
            assert_eq!(schema, "tekmerion.completion-report/1");
            validate_schema("schemas/tekmerion.completion-report.v1.json", &value);
        } else {
            assert_eq!(schema, "tekmerion.execution-event/1");
            validate_schema("schemas/tekmerion.execution-event.v1.json", &value);
            let event = ExecutionEvent::from_json(&value).expect("typed event parse");
            assert_eq!(event.sequence, index as u64, "deterministic ordering");
            assert!(event.resources.live_heap_bytes.is_none());
            assert!(event.resources.note.contains("not applicable"));
            assert!(event.progress.source.len() > 0);
            events.push(event);
        }
    }
    assert!(
        events
            .iter()
            .any(|event| event.event == "phase.completed"
                && event.phase == "independent_verification")
    );
    assert!(events.iter().all(|event| event.run_id == events[0].run_id));
    assert!(events
        .iter()
        .all(|event| event.correlation_id == events[0].correlation_id));

    // JSON format: exactly one canonical JSON document on stdout; diagnostics
    // remain on stderr.
    let state2 = temp_dir("stream-json");
    let json_output = verify_cert_cmd(&state2, &["--format", "json"]);
    assert_eq!(json_output.code, 0);
    let doc = parse_json_line(&json_output.stdout);
    assert_eq!(
        doc.get("schema").and_then(Json::as_str),
        Some("tekmerion.completion-report/1")
    );
    validate_schema("schemas/tekmerion.completion-report.v1.json", &doc);
    assert_eq!(json_output.stdout.lines().count(), 1);
    assert!(json_output.stderr.contains("run_id="));

    // Quiet JSON: no stderr diagnostics, stdout still one complete report.
    let quiet_output = verify_cert_cmd(&state2, &["--format", "json", "--quiet"]);
    assert_eq!(quiet_output.code, 0);
    assert!(
        quiet_output.stderr.trim().is_empty(),
        "stderr: {}",
        quiet_output.stderr
    );
    let doc = parse_json_line(&quiet_output.stdout);
    validate_schema("schemas/tekmerion.completion-report.v1.json", &doc);
    let _ = fs::remove_dir_all(&state);
    let _ = fs::remove_dir_all(&state2);
}

#[test]
fn t11_130_7_explicit_verdicts_and_rejection_is_not_disproof() {
    let state = temp_dir("verdicts");
    let valid = verify_cert_cmd(&state, &["--format", "json", "--quiet"]);
    assert_eq!(valid.code, 0);
    let doc = parse_json_line(&valid.stdout);
    assert_eq!(doc.get("verdict").and_then(Json::as_str), Some("verified"));
    assert_eq!(
        doc.get("mathematical_disproof").and_then(|v| match v {
            Json::Bool(b) => Some(*b),
            _ => None,
        }),
        Some(false)
    );
    assert_eq!(
        doc.get("independent_checker")
            .and_then(|c| c.get("verdict"))
            .and_then(Json::as_str),
        Some("accepted")
    );
    assert_eq!(
        doc.get("obligations")
            .and_then(|o| o.get("discharged"))
            .map(|v| match v {
                Json::Num(n) => *n as u64,
                _ => 0,
            }),
        Some(9)
    );

    // A truncated certificate is refused by the checker; it must be
    // inconclusive/certificate-rejected, never "disproved"/mathematical disproof.
    let temp = temp_dir("corrupt");
    let source = fs::read(repo_root().join("tests/fixtures/native/add_comm_8.cert")).unwrap();
    let corrupt_path = temp.join("truncated.cert");
    fs::write(&corrupt_path, &source[..source.len() / 2]).unwrap();
    let corrupt = run(
        &[
            "verify",
            corrupt_path.to_str().unwrap(),
            "--state-dir",
            state.to_str().unwrap(),
            "--format",
            "json",
            "--quiet",
        ],
        &[],
    );
    assert_eq!(corrupt.code, 6, "stderr: {}", corrupt.stderr);
    let doc = parse_json_line(&corrupt.stdout);
    validate_schema("schemas/tekmerion.completion-report.v1.json", &doc);
    assert_eq!(
        doc.get("verdict").and_then(Json::as_str),
        Some("inconclusive")
    );
    assert_eq!(
        doc.get("mathematical_disproof").and_then(|v| match v {
            Json::Bool(b) => Some(*b),
            _ => None,
        }),
        Some(false)
    );
    assert_eq!(
        doc.get("failure_kind").and_then(Json::as_str),
        Some("certificate-rejected")
    );
    assert!(doc
        .get("verdict_reason")
        .and_then(|r| r.get("message"))
        .and_then(Json::as_str)
        .unwrap()
        .contains("not a mathematical disproof"));

    // Unknown task id is structured not-found.
    let missing = run(
        &[
            "verify",
            "no.such.TASK",
            "--state-dir",
            state.to_str().unwrap(),
            "--format",
            "json",
        ],
        &[],
    );
    assert_eq!(missing.code, 3);
    let err = parse_json_line(&missing.stdout);
    assert_eq!(err.get("code").and_then(Json::as_str), Some("not-found"));
    assert!(err.get("recovery").and_then(Json::as_str).is_some());

    // Unknown option suggests the correct spelling and exits 2.
    let typo = run(
        &[
            "verify",
            "tests/fixtures/native/add_comm_8.cert",
            "--formt",
            "json",
        ],
        &[],
    );
    assert_eq!(typo.code, 2);
    assert!(
        typo.stderr.contains("did you mean `--format`"),
        "stderr: {}",
        typo.stderr
    );
    let unknown_cmd = run(&["verfy"], &[]);
    assert_eq!(unknown_cmd.code, 4);
    assert!(
        unknown_cmd.stderr.contains("did you mean `verify`"),
        "stderr: {}",
        unknown_cmd.stderr
    );
    let _ = fs::remove_dir_all(&temp);
    let _ = fs::remove_dir_all(&state);
}

#[test]
fn t11_130_9_claim_and_task_targets_are_native() {
    let state = temp_dir("claims");
    let variant = run(
        &[
            "verify",
            "research/assessments/claims/variant-a-generalises.claim.json",
            "--state-dir",
            state.to_str().unwrap(),
            "--format",
            "json",
            "--quiet",
        ],
        &[],
    );
    assert_eq!(variant.code, 6, "stderr: {}", variant.stderr);
    let doc = parse_json_line(&variant.stdout);
    validate_schema("schemas/tekmerion.completion-report.v1.json", &doc);
    assert_eq!(
        doc.get("verdict").and_then(Json::as_str),
        Some("inconclusive")
    );
    assert_eq!(
        doc.get("verdict_reason")
            .and_then(|r| r.get("code"))
            .and_then(Json::as_str),
        Some("claim-unresolved")
    );
    assert_eq!(
        doc.get("independent_checker")
            .and_then(|c| c.get("name"))
            .and_then(Json::as_str),
        Some("native-claim-assessment (rust)")
    );
    let checker_authority = doc
        .get("independent_checker")
        .and_then(|c| c.get("authority"))
        .and_then(Json::as_str)
        .unwrap();
    assert!(checker_authority.contains("no Python invoked"));

    let checked = run(
        &[
            "verify",
            "research/assessments/claims/x86-bignum-madd-checked.claim.json",
            "--state-dir",
            state.to_str().unwrap(),
            "--format",
            "json",
            "--quiet",
        ],
        &[],
    );
    assert_eq!(checked.code, 6);
    let doc = parse_json_line(&checked.stdout);
    assert_eq!(
        doc.get("verdict").and_then(Json::as_str),
        Some("inconclusive")
    );
    assert_eq!(
        doc.get("verdict_reason")
            .and_then(|r| r.get("code"))
            .and_then(Json::as_str),
        Some("stale-evidence")
    );

    let task = run(
        &[
            "verify",
            "arm.bignum_add.BIGNUM_ADD_CORRECT",
            "--state-dir",
            state.to_str().unwrap(),
            "--format",
            "json",
            "--quiet",
        ],
        &[],
    );
    assert_eq!(task.code, 0);
    let doc = parse_json_line(&task.stdout);
    validate_schema("schemas/tekmerion.completion-report.v1.json", &doc);
    assert_eq!(doc.get("verdict").and_then(Json::as_str), Some("verified"));
    assert_eq!(doc.get("target_kind").and_then(Json::as_str), Some("task"));
    assert!(doc
        .get("independent_checker")
        .and_then(|c| c.get("name"))
        .and_then(Json::as_str)
        .unwrap()
        .contains("recorded-coverage-ledger"));
    let _ = fs::remove_dir_all(&state);
}

#[test]
fn t11_130_6_pause_resume_replay_and_safe_restart() {
    let state = temp_dir("resume");
    let temp = temp_dir("resume-cert");
    let cert_bytes = fs::read(repo_root().join("tests/fixtures/native/add_comm_8.cert")).unwrap();
    let cert_path = temp.join("work.cert");
    fs::write(&cert_path, &cert_bytes).unwrap();

    let paused = run(
        &[
            "verify",
            cert_path.to_str().unwrap(),
            "--state-dir",
            state.to_str().unwrap(),
            "--pause-after",
            "parse",
            "--format",
            "json",
            "--quiet",
        ],
        &[],
    );
    assert_eq!(paused.code, 0, "stderr: {}", paused.stderr);
    let pause_doc = parse_json_line(&paused.stdout);
    assert_eq!(
        pause_doc.get("schema").and_then(Json::as_str),
        Some("tekmerion.run-pause/1")
    );
    assert_eq!(
        pause_doc.get("status").and_then(Json::as_str),
        Some("paused")
    );
    let run_id = pause_doc
        .get("run_id")
        .and_then(Json::as_str)
        .unwrap()
        .to_string();

    let inspected = run(
        &[
            "runs",
            "inspect",
            &run_id,
            "--state-dir",
            state.to_str().unwrap(),
            "--format",
            "json",
        ],
        &[],
    );
    assert_eq!(inspected.code, 0);
    let inspect_doc = parse_json_line(&inspected.stdout);
    assert_eq!(
        inspect_doc
            .get("meta")
            .and_then(|m| m.get("status"))
            .and_then(Json::as_str),
        Some("paused")
    );

    let resumed = run(
        &[
            "runs",
            "resume",
            &run_id,
            "--state-dir",
            state.to_str().unwrap(),
            "--format",
            "json",
            "--quiet",
        ],
        &[],
    );
    assert_eq!(resumed.code, 0, "stderr: {}", resumed.stderr);
    let doc = parse_json_line(&resumed.stdout);
    assert_eq!(doc.get("verdict").and_then(Json::as_str), Some("verified"));
    assert_eq!(
        doc.get("run_id").and_then(Json::as_str),
        Some(run_id.as_str())
    );

    // Deterministic replay reconstructs the reported state and is stable.
    let replay1 = run(
        &[
            "runs",
            "replay",
            &run_id,
            "--state-dir",
            state.to_str().unwrap(),
            "--format",
            "json",
        ],
        &[],
    );
    let replay2 = run(
        &[
            "runs",
            "replay",
            &run_id,
            "--state-dir",
            state.to_str().unwrap(),
            "--format",
            "json",
        ],
        &[],
    );
    assert_eq!(replay1.code, 0);
    assert_eq!(replay1.stdout, replay2.stdout, "replay is deterministic");
    let doc = parse_json_line(&replay1.stdout);
    assert_eq!(
        doc.get("comparison")
            .and_then(|c| c.get("match"))
            .and_then(|v| match v {
                Json::Bool(b) => Some(*b),
                _ => None,
            }),
        Some(true)
    );
    let inspect = run(
        &[
            "runs",
            "inspect",
            &run_id,
            "--state-dir",
            state.to_str().unwrap(),
            "--format",
            "json",
        ],
        &[],
    );
    let inspect_doc = parse_json_line(&inspect.stdout);
    assert_eq!(
        inspect_doc
            .get("replay_matches_result")
            .and_then(|r| r.get("match"))
            .and_then(|v| match v {
                Json::Bool(b) => Some(*b),
                _ => None,
            }),
        Some(true)
    );
    let compare = run(
        &[
            "runs",
            "compare",
            &run_id,
            "does-not-exist",
            "--state-dir",
            state.to_str().unwrap(),
            "--format",
            "json",
        ],
        &[],
    );
    assert_eq!(compare.code, 3);

    // Claim pause/resume reuses a validated role from the journal.
    let claim_paused = run(
        &[
            "verify",
            "research/assessments/claims/variant-a-generalises.claim.json",
            "--state-dir",
            state.to_str().unwrap(),
            "--pause-after",
            "variant_a_transfer",
            "--format",
            "json",
            "--quiet",
        ],
        &[],
    );
    assert_eq!(claim_paused.code, 0);
    let claim_pause_doc = parse_json_line(&claim_paused.stdout);
    let claim_run_id = claim_pause_doc
        .get("run_id")
        .and_then(Json::as_str)
        .unwrap()
        .to_string();
    let claim_resumed = run(
        &[
            "runs",
            "resume",
            &claim_run_id,
            "--state-dir",
            state.to_str().unwrap(),
            "--format",
            "json",
            "--quiet",
        ],
        &[],
    );
    assert_eq!(claim_resumed.code, 6);
    let claim_doc = parse_json_line(&claim_resumed.stdout);
    assert_eq!(
        claim_doc.get("verdict").and_then(Json::as_str),
        Some("inconclusive")
    );
    assert_eq!(
        claim_doc
            .get("cache_reuse")
            .and_then(|c| c.get("hits"))
            .map(|v| match v {
                Json::Num(n) => *n as u64,
                _ => 0,
            }),
        Some(1)
    );
    assert_eq!(
        claim_doc
            .get("cache_reuse")
            .and_then(|c| c.get("misses"))
            .map(|v| match v {
                Json::Num(n) => *n as u64,
                _ => 0,
            }),
        Some(1)
    );
    let claim_inspect = run(
        &[
            "runs",
            "inspect",
            &claim_run_id,
            "--state-dir",
            state.to_str().unwrap(),
            "--format",
            "json",
        ],
        &[],
    );
    let claim_inspect_doc = parse_json_line(&claim_inspect.stdout);
    assert_eq!(
        claim_inspect_doc
            .get("replay_matches_result")
            .and_then(|r| r.get("match"))
            .and_then(|v| match v {
                Json::Bool(b) => Some(*b),
                _ => None,
            }),
        Some(true)
    );
    let compare = run(
        &[
            "runs",
            "compare",
            &run_id,
            &claim_run_id,
            "--state-dir",
            state.to_str().unwrap(),
            "--format",
            "json",
        ],
        &[],
    );
    assert_eq!(compare.code, 0);
    let compare_doc = parse_json_line(&compare.stdout);
    assert_eq!(
        compare_doc.get("schema").and_then(Json::as_str),
        Some("tekmerion.run-compare/1")
    );
    assert_eq!(
        compare_doc.get("same_verdict").and_then(|v| match v {
            Json::Bool(b) => Some(*b),
            _ => None,
        }),
        Some(false)
    );
    assert_eq!(
        compare_doc
            .get("differences")
            .and_then(Json::as_array)
            .unwrap()
            .is_empty(),
        false
    );

    // Change the input digest after a pause: resume must restart safely with
    // a new run id rather than silently continuing the old run.
    let paused2 = run(
        &[
            "verify",
            cert_path.to_str().unwrap(),
            "--state-dir",
            state.to_str().unwrap(),
            "--pause-after",
            "parse",
            "--format",
            "json",
            "--quiet",
        ],
        &[],
    );
    let pause2 = parse_json_line(&paused2.stdout);
    let old_id = pause2
        .get("run_id")
        .and_then(Json::as_str)
        .unwrap()
        .to_string();
    let mut changed = cert_bytes.clone();
    changed.extend_from_slice(b"\n ");
    fs::write(&cert_path, &changed).unwrap();
    let restarted = run(
        &[
            "runs",
            "resume",
            &old_id,
            "--state-dir",
            state.to_str().unwrap(),
            "--format",
            "json",
            "--quiet",
        ],
        &[],
    );
    let restarted_doc = parse_json_line(&restarted.stdout);
    let new_id = restarted_doc
        .get("run_id")
        .and_then(Json::as_str)
        .unwrap_or("");
    assert_ne!(
        new_id, old_id,
        "digest mismatch must restart in a new run id"
    );
    assert!(!new_id.is_empty());
    let _ = fs::remove_dir_all(&state);
    let _ = fs::remove_dir_all(&temp);
}

#[test]
fn t11_130_6_budgets_stall_signal_and_detach() {
    let state = temp_dir("budgets");
    // timeout -> resource-exhausted, fail-closed, no disproof.
    let timeout = run(
        &[
            "verify",
            "tests/fixtures/native/add_comm_8.cert",
            "--state-dir",
            state.to_str().unwrap(),
            "--timeout",
            "30ms",
            "--format",
            "json",
            "--quiet",
        ],
        &[("TEKMERION_TEST_PHASE_DELAY_MS", "150")],
    );
    assert_eq!(timeout.code, 8, "stderr: {}", timeout.stderr);
    let doc = parse_json_line(&timeout.stdout);
    assert_eq!(
        doc.get("verdict").and_then(Json::as_str),
        Some("resource-exhausted")
    );
    assert_eq!(
        doc.get("budget")
            .and_then(|b| b.get("time_exceeded"))
            .and_then(|v| match v {
                Json::Bool(b) => Some(*b),
                _ => None,
            }),
        Some(true)
    );
    assert_eq!(
        doc.get("mathematical_disproof").and_then(|v| match v {
            Json::Bool(b) => Some(*b),
            _ => None,
        }),
        Some(false)
    );

    // memory budget preflight -> resource-exhausted, explicit mechanism note.
    let memory = run(
        &[
            "verify",
            "tests/fixtures/native/add_comm_8.cert",
            "--state-dir",
            state.to_str().unwrap(),
            "--memory-limit",
            "1K",
            "--format",
            "json",
            "--quiet",
        ],
        &[],
    );
    assert_eq!(memory.code, 8, "stderr: {}", memory.stderr);
    let doc = parse_json_line(&memory.stdout);
    assert_eq!(
        doc.get("verdict").and_then(Json::as_str),
        Some("resource-exhausted")
    );
    assert_eq!(
        doc.get("budget")
            .and_then(|b| b.get("memory_exceeded"))
            .and_then(|v| match v {
                Json::Bool(b) => Some(*b),
                _ => None,
            }),
        Some(true)
    );
    assert!(doc
        .get("budget")
        .and_then(|b| b.get("mechanism"))
        .and_then(Json::as_str)
        .unwrap()
        .contains("no RLIMIT_AS"));

    // CPU time budget preflight (0 ms) -> resource-exhausted, fail-closed.
    let cpu = run(
        &[
            "verify",
            "tests/fixtures/native/add_comm_8.cert",
            "--state-dir",
            state.to_str().unwrap(),
            "--cpu-limit",
            "0ms",
            "--format",
            "json",
            "--quiet",
        ],
        &[],
    );
    assert_eq!(cpu.code, 8, "stderr: {}", cpu.stderr);
    let doc = parse_json_line(&cpu.stdout);
    assert_eq!(
        doc.get("verdict").and_then(Json::as_str),
        Some("resource-exhausted")
    );
    assert_eq!(
        doc.get("verdict_reason")
            .and_then(|r| r.get("code"))
            .and_then(Json::as_str),
        Some("resource-exhausted-cpu")
    );
    assert_eq!(
        doc.get("budget")
            .and_then(|b| b.get("cpu_exceeded"))
            .and_then(|v| match v {
                Json::Bool(b) => Some(*b),
                _ => None,
            }),
        Some(true)
    );

    // stall detection emits a diagnostic event but does not change the verdict.
    let stall = run(
        &[
            "verify",
            "tests/fixtures/native/add_comm_8.cert",
            "--state-dir",
            state.to_str().unwrap(),
            "--stall-ms",
            "15",
            "--format",
            "json",
            "--quiet",
        ],
        &[("TEKMERION_TEST_PHASE_DELAY_MS", "40")],
    );
    assert_eq!(stall.code, 0, "stderr: {}", stall.stderr);
    let doc = parse_json_line(&stall.stdout);
    assert_eq!(doc.get("verdict").and_then(Json::as_str), Some("verified"));
    let run_id = doc
        .get("run_id")
        .and_then(Json::as_str)
        .unwrap()
        .to_string();
    let inspect = run(
        &[
            "runs",
            "inspect",
            &run_id,
            "--state-dir",
            state.to_str().unwrap(),
            "--format",
            "json",
        ],
        &[],
    );
    let inspect_doc = parse_json_line(&inspect.stdout);
    let stalls = inspect_doc
        .get("replay")
        .and_then(|r| r.get("stall_count"))
        .and_then(|v| match v {
            Json::Num(n) => Some(*n as u64),
            _ => None,
        })
        .unwrap_or(0);
    assert!(stalls >= 1, "expected a stall event, got {stalls}");

    // SIGINT -> interrupted exit 7 at a consistent boundary, journal recorded.
    let int_state = temp_dir("interrupt");
    let child = Command::new(bin())
        .current_dir(repo_root())
        .args([
            "verify",
            "tests/fixtures/native/add_comm_8.cert",
            "--state-dir",
            int_state.to_str().unwrap(),
            "--format",
            "json",
            "--quiet",
        ])
        .env("TEKMERION_TEST_PHASE_DELAY_MS", "350")
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn verify");
    // Wait until the worker has created its run directory.
    let runs_dir = int_state.join("runs");
    for _ in 0..100 {
        if runs_dir.is_dir()
            && fs::read_dir(&runs_dir)
                .map(|mut entries| entries.next().is_some())
                .unwrap_or(false)
        {
            break;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    std::thread::sleep(Duration::from_millis(60));
    let pid = child.id() as i32;
    // SAFETY: sending SIGINT to our own child process.
    unsafe {
        libc::kill(pid, libc::SIGINT);
    }
    let output = child.wait_with_output().expect("wait interrupted verify");
    assert_eq!(
        output.status.code(),
        Some(7),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let doc = parse_json_line(&String::from_utf8_lossy(&output.stdout));
    assert_eq!(
        doc.get("verdict").and_then(Json::as_str),
        Some("interrupted")
    );
    assert_eq!(
        doc.get("mathematical_disproof").and_then(|v| match v {
            Json::Bool(b) => Some(*b),
            _ => None,
        }),
        Some(false)
    );
    let stderr_text = String::from_utf8_lossy(&output.stderr);
    assert!(
        !stderr_text.contains("\x1b[2K"),
        "no raw terminal clear sequence on non-TTY"
    );
    assert!(stderr_text.is_empty() || stderr_text.ends_with('\n'));
    let run_id = doc
        .get("run_id")
        .and_then(Json::as_str)
        .unwrap()
        .to_string();
    let inspect = run(
        &[
            "runs",
            "inspect",
            &run_id,
            "--state-dir",
            int_state.to_str().unwrap(),
            "--format",
            "json",
        ],
        &[],
    );
    let inspect_doc = parse_json_line(&inspect.stdout);
    assert_eq!(
        inspect_doc
            .get("meta")
            .and_then(|m| m.get("status"))
            .and_then(Json::as_str),
        Some("completed")
    );
    assert_eq!(
        inspect_doc
            .get("replay_matches_result")
            .and_then(|r| r.get("match"))
            .and_then(|v| match v {
                Json::Bool(b) => Some(*b),
                _ => None,
            }),
        Some(true)
    );

    // Detached execution returns run_id; inspect reattaches and shows completion.
    let detach_state = temp_dir("detach");
    let detach = run(
        &[
            "verify",
            "tests/fixtures/native/add_comm_8.cert",
            "--state-dir",
            detach_state.to_str().unwrap(),
            "--detach",
            "--format",
            "json",
        ],
        &[],
    );
    assert_eq!(detach.code, 0, "stderr: {}", detach.stderr);
    let detach_doc = parse_json_line(&detach.stdout);
    assert_eq!(
        detach_doc.get("schema").and_then(Json::as_str),
        Some("tekmerion.detach/1")
    );
    let detach_id = detach_doc
        .get("run_id")
        .and_then(Json::as_str)
        .unwrap()
        .to_string();
    let mut completed = false;
    for _ in 0..100 {
        let inspect = run(
            &[
                "runs",
                "inspect",
                &detach_id,
                "--state-dir",
                detach_state.to_str().unwrap(),
                "--format",
                "json",
            ],
            &[],
        );
        if inspect.code == 0 {
            let doc = parse_json_line(&inspect.stdout);
            if doc
                .get("meta")
                .and_then(|m| m.get("status"))
                .and_then(Json::as_str)
                == Some("completed")
            {
                assert_eq!(
                    doc.get("result")
                        .and_then(|r| r.get("verdict"))
                        .and_then(Json::as_str),
                    Some("verified")
                );
                completed = true;
                break;
            }
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    assert!(completed, "detached run did not complete");
    let stop = run(
        &[
            "runs",
            "stop",
            detach_id.as_str(),
            "--state-dir",
            detach_state.to_str().unwrap(),
            "--format",
            "json",
        ],
        &[],
    );
    assert_eq!(stop.code, 0);
    let _ = fs::remove_dir_all(&state);
    let _ = fs::remove_dir_all(&int_state);
    let _ = fs::remove_dir_all(&detach_state);
}

struct SilentRenderer;

impl Renderer for SilentRenderer {
    fn id(&self) -> &'static str {
        "silent"
    }
    fn on_event(
        &mut self,
        _event: &tekmerion::tools::execution_event::ExecutionEvent,
    ) -> Result<(), String> {
        Ok(())
    }
    fn on_report(&mut self, _report: &CompletionReport) -> Result<(), String> {
        Ok(())
    }
    fn on_diagnostic(&mut self, _level: &str, _message: &str) -> Result<(), String> {
        Ok(())
    }
}

struct FailingRenderer {
    panic_on_event: bool,
}

impl Renderer for FailingRenderer {
    fn id(&self) -> &'static str {
        "failing"
    }
    fn on_event(
        &mut self,
        _event: &tekmerion::tools::execution_event::ExecutionEvent,
    ) -> Result<(), String> {
        if self.panic_on_event {
            panic!("intentional renderer panic");
        }
        Err("intentional renderer failure".to_string())
    }
    fn on_report(&mut self, _report: &CompletionReport) -> Result<(), String> {
        Err("intentional report render failure".to_string())
    }
    fn on_diagnostic(&mut self, _level: &str, _message: &str) -> Result<(), String> {
        Err("intentional diagnostic failure".to_string())
    }
}

fn semantic_projection(report: &CompletionReport) -> Json {
    let full = report.to_json();
    let mut map = std::collections::BTreeMap::new();
    for key in [
        "verdict",
        "exit_code",
        "verdict_reason",
        "mathematical_disproof",
        "failure_kind",
        "obligations",
        "independent_checker",
        "cache_reuse",
    ] {
        if let Some(value) = full.get(key) {
            map.insert(key.to_string(), value.clone());
        }
    }
    // Certificate integrity is compared on identity/outcomes, not wall-clock
    // stage timings (those are real measurements and vary per run).
    if let Some(integrity) = full.get("certificate_integrity") {
        let mut item = match integrity.clone() {
            Json::Obj(map) => map,
            _ => std::collections::BTreeMap::new(),
        };
        if let Some(Json::Arr(stages)) = item.get("stages").cloned() {
            let stripped: Vec<Json> = stages
                .into_iter()
                .map(|stage| {
                    let mut stage_map = match stage {
                        Json::Obj(map) => map,
                        _ => std::collections::BTreeMap::new(),
                    };
                    stage_map.remove("elapsed_ms");
                    Json::Obj(stage_map)
                })
                .collect();
            item.insert("stages".into(), Json::Arr(stripped));
        }
        map.insert("certificate_integrity".into(), Json::Obj(item));
    }
    Json::Obj(map)
}

#[test]
fn t11_130_10_11_renderer_failure_and_instrumentation_do_not_change_verdict() {
    let fixture = repo_root().join("tests/fixtures/native/add_comm_8.cert");
    let uninstrumented = refcheck::diagnose(&fixture);
    assert!(uninstrumented.accepted());

    let state_plain = temp_dir("sem-plain");
    let state_fail = temp_dir("sem-fail");
    let state_panic = temp_dir("sem-panic");

    let opts_plain = {
        let mut opts = VerifyOptions::new(repo_root(), &state_plain);
        opts.format = tekmerion::tools::observability::OutputFormat::Json;
        opts.quiet = true;
        opts
    };
    let outcome_plain = execute_verification(
        opts_plain,
        "tests/fixtures/native/add_comm_8.cert",
        SafeRenderer::new(Box::new(SilentRenderer)),
    )
    .expect("plain verification");
    let report_plain = match outcome_plain {
        RunOutcome::Completed(report) => report,
        RunOutcome::Paused(_) => panic!("unexpected pause"),
    };
    assert_eq!(report_plain.verdict, Verdict::Verified);
    assert_eq!(
        report_plain.independent_checker.verdict.as_deref(),
        Some("accepted")
    );
    let projection_plain = semantic_projection(&report_plain);

    let opts_fail = {
        let mut opts = VerifyOptions::new(repo_root(), &state_fail);
        opts.format = tekmerion::tools::observability::OutputFormat::Json;
        opts.quiet = true;
        opts
    };
    let outcome_fail = execute_verification(
        opts_fail,
        "tests/fixtures/native/add_comm_8.cert",
        SafeRenderer::new(Box::new(FailingRenderer {
            panic_on_event: false,
        })),
    )
    .expect("failing renderer verification");
    let report_fail = match outcome_fail {
        RunOutcome::Completed(report) => report,
        RunOutcome::Paused(_) => panic!("unexpected pause"),
    };
    assert_eq!(report_fail.verdict, Verdict::Verified);
    assert!(report_fail.renderer.degraded);
    assert_eq!(
        json::encode(&projection_plain),
        json::encode(&semantic_projection(&report_fail)),
        "renderer failure must not change the semantic result"
    );

    // Panic in a renderer is also contained.
    let previous_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(|_| {}));
    let opts_panic = {
        let mut opts = VerifyOptions::new(repo_root(), &state_panic);
        opts.format = tekmerion::tools::observability::OutputFormat::Json;
        opts.quiet = true;
        opts
    };
    let outcome_panic = execute_verification(
        opts_panic,
        "tests/fixtures/native/add_comm_8.cert",
        SafeRenderer::new(Box::new(FailingRenderer {
            panic_on_event: true,
        })),
    );
    std::panic::set_hook(previous_hook);
    let report_panic = match outcome_panic.expect("panic renderer verification") {
        RunOutcome::Completed(report) => report,
        RunOutcome::Paused(_) => panic!("unexpected pause"),
    };
    assert_eq!(report_panic.verdict, Verdict::Verified);
    assert!(report_panic.renderer.degraded);
    assert_eq!(
        json::encode(&projection_plain),
        json::encode(&semantic_projection(&report_panic))
    );
    let _ = fs::remove_dir_all(&state_plain);
    let _ = fs::remove_dir_all(&state_fail);
    let _ = fs::remove_dir_all(&state_panic);
}

#[test]
fn t11_130_5_11_telemetry_is_authoritative_bounded_and_journal_is_clean() {
    let state = temp_dir("telemetry");
    let output = verify_cert_cmd(&state, &["--format", "json", "--quiet"]);
    assert_eq!(output.code, 0);
    let doc = parse_json_line(&output.stdout);
    let telemetry = doc.get("telemetry").unwrap();
    for key in [
        "active_branches",
        "impossible_branches_eliminated",
        "reusable_lemmas",
        "speculative_transactions_rolled_back",
        "state_reclaimed_bytes",
        "unresolved_obstructions",
    ] {
        assert_eq!(
            telemetry.get(key),
            Some(&Json::Null),
            "{key} must be explicit null"
        );
        assert!(
            telemetry
                .get("unavailable")
                .and_then(|u| u.get(key))
                .and_then(Json::as_str)
                .is_some(),
            "{key} must have an unavailable reason"
        );
    }
    assert_eq!(
        telemetry
            .get("obligations_discharged")
            .and_then(|v| match v {
                Json::Num(n) => Some(*n as u64),
                _ => None,
            }),
        Some(9)
    );
    assert_eq!(
        telemetry.get("event_queue_capacity").and_then(|v| match v {
            Json::Num(n) => Some(*n as u64),
            _ => None,
        }),
        Some(256)
    );
    assert_eq!(
        telemetry.get("event_queue_dropped").and_then(|v| match v {
            Json::Num(n) => Some(*n as u64),
            _ => None,
        }),
        Some(0)
    );
    assert_eq!(
        telemetry
            .get("independent_checker_verdict")
            .and_then(Json::as_str),
        Some("accepted")
    );
    assert!(doc.get("estimator").is_some());
    let receipt_hash = doc.get("receipt_hash").and_then(Json::as_str).unwrap();
    assert_eq!(receipt_hash.len(), 64);
    let journal_path = doc
        .get("evidence_persistence")
        .and_then(|e| e.get("journal_path"))
        .and_then(Json::as_str)
        .unwrap();
    let journal = fs::read_to_string(journal_path).unwrap();
    let lines: Vec<&str> = journal.lines().filter(|l| !l.trim().is_empty()).collect();
    let journal_events = telemetry
        .get("journal_events")
        .and_then(|v| match v {
            Json::Num(n) => Some(*n as u64),
            _ => None,
        })
        .unwrap();
    assert_eq!(lines.len() as u64, journal_events);
    for line in &lines {
        let value = parse_json_line(line);
        validate_schema("schemas/tekmerion.execution-event.v1.json", &value);
    }
    let run_dir = Path::new(journal_path).parent().unwrap();
    let mut entries: Vec<String> = fs::read_dir(run_dir)
        .unwrap()
        .filter_map(|entry| {
            entry
                .ok()
                .map(|e| e.file_name().to_string_lossy().into_owned())
        })
        .collect();
    entries.sort();
    assert_eq!(
        entries,
        vec!["events.ndjson", "meta.json", "result.json"],
        "no abandoned/temp state files"
    );
    // Only the one expected run directory exists.
    let runs_dir = state.join("runs");
    assert_eq!(fs::read_dir(&runs_dir).unwrap().count(), 1);

    // Profile state is bounded.
    let profiles_path = state.join("profiles.json");
    let profiles = json::parse(&fs::read(&profiles_path).unwrap()).unwrap();
    validate_schema("schemas/tekmerion.run-profile.v1.json", &profiles);
    let _ = fs::remove_dir_all(&state);
}

#[test]
fn t11_130_4_11_ci_no_color_ascii_and_refresh_cap() {
    let state = temp_dir("ui");
    let output = run(
        &[
            "verify",
            "tests/fixtures/native/add_comm_8.cert",
            "--state-dir",
            state.to_str().unwrap(),
            "--format",
            "human",
            "--ascii",
        ],
        &[("CI", "1"), ("NO_COLOR", "1")],
    );
    assert_eq!(output.code, 0, "stderr: {}", output.stderr);
    assert!(output.stdout.contains("[ok] verdict: verified"));
    assert!(!output.stdout.contains('\u{2713}'));
    assert!(!output.stderr.contains("\x1b["));
    assert!(!output.stderr.contains('\u{280b}'));
    assert!(output.stderr.lines().all(|line| !line.is_empty()));
    // Every stderr progress line comes from an actual event/phase.
    assert!(output.stderr.contains("load_semantics") || output.stderr.contains("phase.completed"));

    // Refresh limiter is capped at <= 12 Hz (unit-verified here as well).
    let mut limiter = tekmerion::tools::observability::RefreshLimiter::new(12.0);
    let mut allowed = 0;
    for tick in 0..1000 {
        if limiter.allow_at(tick as f64) {
            allowed += 1;
        }
    }
    assert!(allowed <= 13);
    let too_fast = tekmerion::tools::observability::RefreshLimiter::new(100.0);
    assert!(
        (too_fast.min_interval_ms() - (1000.0 / 12.0)).abs() < 0.01,
        "cap must clamp to 12 Hz"
    );
    let _ = fs::remove_dir_all(&state);
}

#[test]
fn t11_130_8_9_coverage_explain_doctor_capabilities_completion_config_stats() {
    let state = temp_dir("misc");
    let coverage = run(
        &[
            "coverage",
            "--state-dir",
            state.to_str().unwrap(),
            "--format",
            "json",
            "--rows",
            "--no-leverage",
        ],
        &[],
    );
    assert_eq!(coverage.code, 0, "stderr: {}", coverage.stderr);
    let doc = parse_json_line(&coverage.stdout);
    validate_schema("schemas/tekmerion.coverage-dashboard.v1.json", &doc);
    assert_eq!(
        doc.get("total").and_then(|v| match v {
            Json::Num(n) => Some(*n as u64),
            _ => None,
        }),
        Some(898)
    );
    assert_eq!(
        doc.get("progress")
            .and_then(|p| p.get("baseline_matches_current"))
            .and_then(|v| match v {
                Json::Bool(b) => Some(*b),
                _ => None,
            }),
        Some(true)
    );
    assert_eq!(
        doc.get("facets_unavailable")
            .and_then(Json::as_array)
            .unwrap()
            .len(),
        3
    );

    let filtered = run(
        &[
            "coverage",
            "--arch",
            "x86",
            "--status",
            "official_accepted",
            "--format",
            "json",
        ],
        &[],
    );
    assert_eq!(filtered.code, 0);
    let doc = parse_json_line(&filtered.stdout);
    // Live official coverage authority: the committed summary JSON.
    let summary = json::parse(
        &fs::read(repo_root().join("research/axis-a/coverage-summary.json"))
            .expect("coverage-summary.json"),
    )
    .expect("coverage-summary.json parses");
    let expected_x86 = summary
        .get("by_arch")
        .and_then(|by_arch| by_arch.get("x86"))
        .and_then(|x86| x86.get("accepted"))
        .and_then(|v| match v {
            Json::Num(n) => Some(*n as u64),
            _ => None,
        })
        .expect("coverage-summary.json by_arch.x86.accepted");
    assert_eq!(
        doc.get("matched").and_then(|v| match v {
            Json::Num(n) => Some(*n as u64),
            _ => None,
        }),
        Some(expected_x86)
    );

    let unsupported_facet = run(
        &["coverage", "--obstruction-class", "x", "--format", "json"],
        &[],
    );
    assert_eq!(unsupported_facet.code, 5);
    let err = parse_json_line(&unsupported_facet.stdout);
    assert_eq!(err.get("code").and_then(Json::as_str), Some("unsupported"));

    let watch_state = Instant::now();
    let watch = run(
        &[
            "coverage",
            "--watch",
            "--watch-iterations",
            "2",
            "--watch-interval-ms",
            "84",
            "--no-leverage",
            "--format",
            "json",
        ],
        &[],
    );
    assert_eq!(watch.code, 0);
    assert_eq!(
        watch
            .stdout
            .lines()
            .filter(|l| !l.trim().is_empty())
            .count(),
        2
    );
    assert!(watch_state.elapsed() >= Duration::from_millis(70)); // interval clamped >= 84ms

    let html_path = state.join("coverage.html");
    let html = run(
        &[
            "coverage",
            "--html",
            html_path.to_str().unwrap(),
            "--format",
            "json",
        ],
        &[],
    );
    assert_eq!(html.code, 0);
    let html_text = fs::read_to_string(&html_path).unwrap();
    assert!(html_text.contains("<!DOCTYPE html>"));
    assert!(html_text.contains("arm.bignum_add.BIGNUM_ADD_CORRECT"));
    assert!(!html_text.contains("http://"));
    assert!(!html_text.contains("https://"));

    let explain = run(&["explain", "0180002735f9", "--format", "json"], &[]);
    assert_eq!(explain.code, 0);
    let doc = parse_json_line(&explain.stdout);
    assert_eq!(
        doc.get("record_class").and_then(Json::as_str),
        Some("diagnosis")
    );
    assert_eq!(
        doc.get("integrity")
            .and_then(|i| i.get("content_address_matches_id"))
            .and_then(|v| match v {
                Json::Bool(b) => Some(*b),
                _ => None,
            }),
        Some(true)
    );
    let missing = run(&["explain", "definitely-unknown", "--format", "json"], &[]);
    assert_eq!(missing.code, 3);
    assert_eq!(
        parse_json_line(&missing.stdout)
            .get("code")
            .and_then(Json::as_str),
        Some("not-found")
    );

    let doctor = run(
        &[
            "doctor",
            "--state-dir",
            state.to_str().unwrap(),
            "--format",
            "json",
        ],
        &[],
    );
    let doc = parse_json_line(&doctor.stdout);
    validate_schema("schemas/tekmerion.doctor.v1.json", &doc);
    assert_eq!(
        doc.get("python_invoked").and_then(|v| match v {
            Json::Bool(b) => Some(*b),
            _ => None,
        }),
        Some(false)
    );
    let summary = doc.get("summary").expect("doctor summary");
    let fail = summary
        .get("fail")
        .and_then(Json::as_u64)
        .expect("doctor summary.fail");
    let warn = summary
        .get("warn")
        .and_then(Json::as_u64)
        .expect("doctor summary.warn");
    let exit_code = summary
        .get("exit_code")
        .and_then(Json::as_u64)
        .expect("doctor summary.exit_code");
    assert_eq!(
        doctor.code as u64, exit_code,
        "doctor process exit must equal summary.exit_code; stderr: {}",
        doctor.stderr
    );
    assert_eq!(fail, 0, "doctor must report no failing checks");
    // Doctor exit semantics: 0 = all ok, 1 = warnings only (e.g. host memory
    // below the AGENTS.md 3x-16G policy gate), 2 = at least one fail. The host
    // memory check stays `warn` below policy; this assertion does not lower it.
    assert!(
        exit_code == 0 || exit_code == 1,
        "doctor may exit 0 (no warnings) or 1 (warnings only), got {exit_code}"
    );
    if exit_code == 0 {
        assert_eq!(warn, 0, "exit 0 must not hide warning checks");
    } else {
        assert!(warn > 0, "exit 1 must be explained by warn checks");
    }

    let capabilities = run(&["capabilities", "--format", "json"], &[]);
    assert_eq!(capabilities.code, 0);
    let doc = parse_json_line(&capabilities.stdout);
    validate_schema("schemas/tekmerion.capabilities-result.v1.json", &doc);
    for item in doc.get("schemas").and_then(Json::as_array).unwrap() {
        assert_eq!(
            item.get("present").and_then(|v| match v {
                Json::Bool(b) => Some(*b),
                _ => None,
            }),
            Some(true)
        );
        assert_eq!(
            item.get("matches_canonical").and_then(|v| match v {
                Json::Bool(b) => Some(*b),
                _ => None,
            }),
            Some(true)
        );
    }

    for shell in ["bash", "zsh", "fish"] {
        let completion = run(&["completion", shell], &[]);
        assert_eq!(completion.code, 0);
        assert!(completion.stdout.contains("tekmerion"));
        assert!(completion.stdout.contains("verify"));
    }

    let stats = run(
        &[
            "stats",
            "--state-dir",
            state.to_str().unwrap(),
            "--format",
            "json",
        ],
        &[],
    );
    assert_eq!(stats.code, 0);
    let _ = parse_json_line(&stats.stdout);
    let _ = fs::remove_dir_all(&state);
}

#[test]
fn t11_130_3_profiles_estimator_and_calibration_cli() {
    let state = temp_dir("estimator");
    // First run is cold: estimator unavailable and bounds null.
    let first = verify_cert_cmd(&state, &["--format", "json", "--quiet"]);
    assert_eq!(first.code, 0);
    let doc = parse_json_line(&first.stdout);
    let estimator = doc.get("estimator").unwrap();
    validate_schema("schemas/tekmerion.runtime-estimate.v1.json", estimator);
    assert_eq!(
        estimator.get("confidence").and_then(Json::as_str),
        Some("unavailable")
    );
    assert_eq!(estimator.get("lower_ms"), Some(&Json::Null));
    assert_eq!(estimator.get("upper_ms"), Some(&Json::Null));

    // Second run learns from the persisted profile.
    let second = verify_cert_cmd(&state, &["--format", "json", "--cache-explain"]);
    assert_eq!(second.code, 0);
    let doc = parse_json_line(&second.stdout);
    let estimator = doc.get("estimator").unwrap();
    validate_schema("schemas/tekmerion.runtime-estimate.v1.json", estimator);
    assert_eq!(
        estimator.get("sample_count").and_then(|v| match v {
            Json::Num(n) => Some(*n as u64),
            _ => None,
        }),
        Some(1)
    );
    assert_eq!(
        estimator.get("confidence").and_then(Json::as_str),
        Some("learning")
    );
    assert!(estimator
        .get("lower_ms")
        .and_then(|v| match v {
            Json::Num(n) => Some(*n),
            _ => None,
        })
        .is_some());
    assert!(estimator
        .get("upper_ms")
        .and_then(|v| match v {
            Json::Num(n) => Some(*n),
            _ => None,
        })
        .is_some());
    assert!(second.stderr.contains("cache explanation"));

    // Dry-run plan shows the estimate and creates no run directory.
    let before_runs = fs::read_dir(state.join("runs")).unwrap().count();
    let plan = verify_cert_cmd(&state, &["--dry-run", "--format", "json"]);
    assert_eq!(plan.code, 0);
    let plan_doc = parse_json_line(&plan.stdout);
    assert_eq!(
        plan_doc.get("schema").and_then(Json::as_str),
        Some("tekmerion.verification-plan/1")
    );
    assert_eq!(
        plan_doc.get("dry_run").and_then(|v| match v {
            Json::Bool(b) => Some(*b),
            _ => None,
        }),
        Some(true)
    );
    assert_eq!(
        fs::read_dir(state.join("runs")).unwrap().count(),
        before_runs
    );
    let _ = fs::remove_dir_all(&state);
}

#[test]
fn t11_130_4_config_profile_and_env_diagnostics() {
    let state = temp_dir("config-state");
    let config_dir = temp_dir("config-file");
    let config_path = config_dir.join("config.json");
    fs::write(
        &config_path,
        format!(
            r#"{{"schema":"tekmerion.config/1","default_profile":"quiet-json","profiles":{{"quiet-json":{{"format":"json","quiet":true,"timeout_ms":5000,"state_dir":"{}"}}}}}}"#,
            state.to_str().unwrap().replace('\\', "/")
        ),
    )
    .unwrap();
    let output = run(
        &[
            "verify",
            "tests/fixtures/native/add_comm_8.cert",
            "--config",
            config_path.to_str().unwrap(),
            "--format",
            "json",
            "--quiet",
            "--repo",
            repo_root().to_str().unwrap(),
        ],
        &[],
    );
    assert_eq!(output.code, 0, "stderr: {}", output.stderr);
    let doc = parse_json_line(&output.stdout);
    assert_eq!(doc.get("verdict").and_then(Json::as_str), Some("verified"));
    let show = run(
        &[
            "config",
            "show",
            "--config",
            config_path.to_str().unwrap(),
            "--format",
            "json",
        ],
        &[],
    );
    assert_eq!(show.code, 0);
    let doc = parse_json_line(&show.stdout);
    assert_eq!(
        doc.get("selected_profile").and_then(Json::as_str),
        Some("quiet-json")
    );
    assert!(doc
        .get("environment")
        .and_then(|e| e.get("TEKMERION_STATE_DIR"))
        .is_some());
    let _ = fs::remove_dir_all(&state);
    let _ = fs::remove_dir_all(&config_dir);
}

#[test]
fn t11_130_11_overhead_benchmark_reports_real_numbers() {
    let state = temp_dir("bench");
    let output = run(
        &[
            "bench",
            "--iterations",
            "3",
            "--state-dir",
            state.to_str().unwrap(),
            "--format",
            "json",
        ],
        &[],
    );
    assert_eq!(output.code, 0, "stderr: {}", output.stderr);
    let doc = parse_json_line(&output.stdout);
    assert_eq!(
        doc.get("schema").and_then(Json::as_str),
        Some("tekmerion.benchmark/1")
    );
    let plain = doc
        .get("uninstrumented")
        .and_then(|s| s.get("mean_ms"))
        .and_then(|v| match v {
            Json::Num(n) => Some(*n),
            _ => None,
        })
        .unwrap();
    let inst = doc
        .get("instrumented")
        .and_then(|s| s.get("mean_ms"))
        .and_then(|v| match v {
            Json::Num(n) => Some(*n),
            _ => None,
        })
        .unwrap();
    assert!(plain > 0.0 && inst > 0.0);
    let overhead = doc
        .get("overhead_mean_percent")
        .and_then(|v| match v {
            Json::Num(n) => Some(*n),
            _ => None,
        })
        .unwrap();
    let expected = ((inst - plain) / plain) * 100.0;
    assert!(
        (overhead - expected).abs() < 0.2,
        "overhead {overhead} vs {expected}"
    );
    let meets = doc
        .get("meets_target")
        .and_then(|v| match v {
            Json::Bool(b) => Some(*b),
            _ => None,
        })
        .unwrap();
    assert_eq!(meets, overhead < 1.0);
    let _ = fs::remove_dir_all(&state);
}

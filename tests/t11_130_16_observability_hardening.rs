//! T11.130.16 acceptance tests: cooperative preemption inside long native
//! stages with bounded latency and explicit interrupted outcomes, semantic
//! equivalence when not cancelled, honest pause/resume with no partial
//! certificate verdict/stage cache (decision 0032), and cross-platform
//! process-control fallback contracts. Native Rust only; no Python, no
//! network, no repository mutation.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use tekmerion::native::{
    bitblast, bitblast_controlled, check, check_controlled, check_lrat_controlled, Blob, BlobKind,
    Certificate, Cnf, Controlled, Rule, Step,
};
use tekmerion::tools::json::{self, Json};
use tekmerion::tools::proc;
use tekmerion::tools::refcheck::{self, Outcome, Stage};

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
        "tekmerion-t11-130-16-{label}-{}-{}-{}",
        std::process::id(),
        proc::now_unix_ms(),
        serial
    ));
    fs::create_dir_all(&dir).expect("create temp dir");
    dir
}

/// Build a valid certificate whose LRAT refutation contains `repeat` extra
/// valid RUP additions before the final empty clause, so the LRAT parse+replay
/// stage does real work while all verdict semantics stay identical.
fn large_certificate_text(repeat: usize) -> String {
    let source = fs::read_to_string(repo_root().join("tests/fixtures/native/add_comm_8.cert"))
        .expect("read fixture");
    let cert = Certificate::parse(&source).expect("fixture parses");
    let step = cert.steps()[0].clone();
    let (cnf_digest, lrat_digest) = match step.rule() {
        Rule::Bitblast { cnf, lrat } => (*cnf, *lrat),
        other => panic!("expected bitblast step, got {other:?}"),
    };
    let cnf_blob = cert.blob(cnf_digest, BlobKind::Cnf).expect("cnf blob");
    let lrat_blob = cert.blob(lrat_digest, BlobKind::Lrat).expect("lrat blob");
    let cnf = Cnf::parse_dimacs(cnf_blob.bytes()).expect("cnf parses");
    let lrat_text = std::str::from_utf8(lrat_blob.bytes()).expect("lrat utf8");
    let mut lines: Vec<String> = lrat_text.lines().map(str::to_string).collect();
    let mut max_id = cnf.clauses().len() as u64;
    for line in &lines {
        if let Some(first) = line.split(' ').next() {
            if let Ok(id) = first.parse::<u64>() {
                max_id = max_id.max(id);
            }
        }
    }
    let empty_index = lines
        .iter()
        .rposition(|line| {
            let mut fields = line.split(' ');
            matches!(
                (fields.next(), fields.next()),
                (Some(id), Some("0"))
                    if !id.is_empty() && id.bytes().all(|byte| byte.is_ascii_digit())
            )
        })
        .expect("fixture has an empty clause");
    let clause_lits = cnf.clauses()[0]
        .iter()
        .map(|lit| lit.to_string())
        .collect::<Vec<_>>()
        .join(" ");
    let mut added = Vec::with_capacity(repeat);
    for offset in 1..=repeat {
        let id = max_id + offset as u64;
        added.push(format!("{id} {clause_lits} 0 1 0"));
    }
    let new_empty_id = max_id + repeat as u64 + 1;
    let empty_fields: Vec<&str> = lines[empty_index].split(' ').collect();
    let new_empty = format!("{new_empty_id} {}", empty_fields[1..].join(" "));
    lines.splice(
        empty_index..=empty_index,
        added.into_iter().chain(std::iter::once(new_empty)),
    );
    let mut new_lrat = lines.join("\n");
    new_lrat.push('\n');
    let new_blob = Blob::new(BlobKind::Lrat, new_lrat.into_bytes());
    let new_step = Step::bitblast(
        step.id(),
        cnf_digest,
        new_blob.digest(),
        step.conclusion().clone(),
    );
    let new_cert = Certificate::new(
        cert.theorem_id(),
        vec![new_step],
        vec![cnf_blob.clone(), new_blob],
    )
    .expect("rebuilt certificate is valid");
    new_cert.render()
}

fn write_large_certificate(dir: &Path, repeat: usize) -> (PathBuf, usize) {
    let text = large_certificate_text(repeat);
    let bytes = text.len();
    let path = dir.join("large_valid.cert");
    fs::write(&path, text).expect("write large certificate");
    (path, bytes)
}

fn stage_view(report: &refcheck::Report) -> Vec<(Stage, String, String, Option<u32>)> {
    report
        .stages
        .iter()
        .map(|result| {
            (
                result.stage,
                format!("{:?}", result.outcome),
                result.detail.clone(),
                result.step_id,
            )
        })
        .collect()
}

#[test]
fn controlled_native_entry_points_interrupt_without_verdict_and_match_pure_paths() {
    let source = fs::read_to_string(repo_root().join("tests/fixtures/native/add_comm_8.cert"))
        .expect("read fixture");
    let cert = Certificate::parse(&source).expect("fixture parses");
    let step = cert.steps()[0].clone();
    let (cnf_digest, lrat_digest) = match step.rule() {
        Rule::Bitblast { cnf, lrat } => (*cnf, *lrat),
        other => panic!("expected bitblast step, got {other:?}"),
    };
    let cnf_blob = cert.blob(cnf_digest, BlobKind::Cnf).expect("cnf blob");
    let lrat_blob = cert.blob(lrat_digest, BlobKind::Lrat).expect("lrat blob");
    let cnf = Cnf::parse_dimacs(cnf_blob.bytes()).expect("cnf parses");
    let lrat_text = std::str::from_utf8(lrat_blob.bytes()).expect("lrat utf8");

    // Non-cancelled controlled operations are semantically identical to the
    // pure verdict-path functions.
    let pure_lrat = tekmerion::native::check_lrat(&cnf, lrat_text).expect("pure lrat accepts");
    match check_lrat_controlled(&cnf, lrat_text, &|| false) {
        Controlled::Complete(Ok(stats)) => assert_eq!(stats, pure_lrat),
        other => panic!("non-cancelled controlled LRAT check changed: {other:?}"),
    }
    match check_lrat_controlled(&cnf, lrat_text, &|| true) {
        Controlled::Interrupted { checkpoint, .. } => assert_eq!(checkpoint, "lrat.replay"),
        other => panic!("cancelled controlled LRAT check did not interrupt: {other:?}"),
    }

    let pure_cnf = Cnf::parse_dimacs(cnf_blob.bytes()).expect("pure cnf parses");
    match Cnf::parse_dimacs_controlled(cnf_blob.bytes(), &|| false) {
        Controlled::Complete(Ok(parsed)) => assert_eq!(parsed, pure_cnf),
        other => panic!("non-cancelled controlled CNF parse changed: {other:?}"),
    }
    match Cnf::parse_dimacs_controlled(cnf_blob.bytes(), &|| true) {
        Controlled::Interrupted { checkpoint, .. } => {
            assert_eq!(checkpoint, "cnf.parse_lines")
        }
        other => panic!("cancelled controlled CNF parse did not interrupt: {other:?}"),
    }

    let pure_bitblast = bitblast(step.conclusion()).expect("pure bitblast");
    match bitblast_controlled(step.conclusion(), &|| false) {
        Controlled::Complete(Ok(encoded)) => assert_eq!(encoded, pure_bitblast),
        other => panic!("non-cancelled controlled bitblast changed: {other:?}"),
    }
    match bitblast_controlled(step.conclusion(), &|| true) {
        Controlled::Interrupted { checkpoint, .. } => assert_eq!(checkpoint, "encoding.bitblast"),
        other => panic!("cancelled controlled bitblast did not interrupt: {other:?}"),
    }

    let pure_check = check(&cert).expect("pure check accepts");
    match check_controlled(&cert, &|| false) {
        Controlled::Complete(Ok(theorem)) => {
            assert_eq!(theorem.digest(), pure_check.digest());
            assert_eq!(theorem.render(), pure_check.render());
        }
        other => panic!("non-cancelled controlled check changed: {other:?}"),
    }
    match check_controlled(&cert, &|| true) {
        Controlled::Interrupted { checkpoint, .. } => assert_eq!(checkpoint, "check.steps"),
        other => panic!("cancelled controlled check did not interrupt: {other:?}"),
    }
}

#[test]
fn within_stage_preemption_is_bounded_and_never_yields_a_verdict() {
    let dir = temp_dir("within-stage");
    let (path, bytes) = write_large_certificate(&dir, 120_000);
    assert!(bytes > 1_000_000, "fixture must be large enough: {bytes}");

    let plain = refcheck::diagnose(&path);
    assert!(
        plain.accepted(),
        "large fixture must be accepted by the pure path: {}",
        plain.verdict()
    );

    // Controlled path with a never-firing probe must be semantically identical.
    let non_cancelled = refcheck::diagnose_with_control_and_cancel(&path, |_| true, || false);
    assert!(non_cancelled.accepted());
    assert_eq!(stage_view(&plain), stage_view(&non_cancelled));

    // Arm cancellation only after the encoding stage completed, so the cancel
    // probe fires inside the long LRAT parse+replay stage.
    let armed = Arc::new(AtomicBool::new(false));
    let armed_at = Arc::new(Mutex::new(None::<Instant>));
    let fired_at = Arc::new(Mutex::new(None::<Instant>));
    let observer_armed = armed.clone();
    let observer_at = armed_at.clone();
    let probe_armed = armed.clone();
    let probe_at = armed_at.clone();
    let probe_fired = fired_at.clone();
    let report = refcheck::diagnose_with_control_and_cancel(
        &path,
        move |result| {
            if result.stage == Stage::Encoding && result.outcome.is_ok() {
                if let Ok(mut slot) = observer_at.lock() {
                    *slot = Some(Instant::now());
                }
                observer_armed.store(true, Ordering::SeqCst);
            }
            true
        },
        move || {
            if !probe_armed.load(Ordering::SeqCst) {
                return false;
            }
            if let Ok(guard) = probe_fired.lock() {
                if guard.is_some() {
                    return true;
                }
            }
            let ready = probe_at
                .lock()
                .ok()
                .and_then(|guard| *guard)
                .is_some_and(|started| started.elapsed() >= Duration::from_millis(5));
            if ready {
                if let Ok(mut slot) = probe_fired.lock() {
                    *slot = Some(Instant::now());
                }
                return true;
            }
            false
        },
    );
    let returned_at = Instant::now();
    let latency = fired_at
        .lock()
        .ok()
        .and_then(|guard| *guard)
        .map(|fired| returned_at.saturating_duration_since(fired))
        .expect("cancel probe fired");

    assert!(
        !report.accepted(),
        "an interrupted report must never be accepted"
    );
    match report.outcome(Stage::LratGrammar) {
        Outcome::Interrupted(detail) => {
            assert!(
                detail.contains("lrat.replay") || detail.contains("lrat."),
                "detail must name the checkpoint: {detail}"
            );
            assert!(
                detail.contains("no logical verdict"),
                "detail must not imply a verdict: {detail}"
            );
        }
        other => panic!("expected lrat_grammar interrupted, got {other:?}"),
    }
    assert!(matches!(
        report.outcome(Stage::LratAccept),
        Outcome::NotAttempted
    ));
    assert!(matches!(report.outcome(Stage::Root), Outcome::NotAttempted));
    assert!(matches!(
        report.outcome(Stage::Result),
        Outcome::NotAttempted
    ));
    assert_eq!(report.verdict(), "INTERRUPTED AT lrat_grammar");
    assert!(report
        .stages
        .iter()
        .all(|result| !matches!(result.outcome, Outcome::Refused(_))));
    assert!(
        latency < Duration::from_millis(500),
        "preemption latency must be bounded, got {latency:?}"
    );
    println!(
        "T11.130.16 preemption: stage=lrat_grammar bytes={bytes} latency_ms={:.3} verdict={}",
        latency.as_secs_f64() * 1000.0,
        report.verdict()
    );
    let _ = fs::remove_dir_all(&dir);
}

fn run_bin(
    args: &[&str],
    env: &[(&str, &str)],
    timeout: Duration,
) -> (Option<i32>, Vec<u8>, Vec<u8>) {
    let mut command = Command::new(bin());
    command
        .current_dir(repo_root())
        .args(args)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    for key in [
        "CI",
        "GITHUB_ACTIONS",
        "GITLAB_CI",
        "BUILDKITE",
        "TEAMCITY_VERSION",
        "NO_COLOR",
        "TEKMERION_ASCII",
        "TEKMERION_REDUCED_MOTION",
        "TEKMERION_THEME",
        "TEKMERION_CONFIG",
        "TEKMERION_PROFILE",
        "TEKMERION_STATE_DIR",
        "TEKMERION_TEST_PHASE_DELAY_MS",
        "TEKMERION_CANCEL_GRACE_MS",
    ] {
        command.env_remove(key);
    }
    for (key, value) in env {
        command.env(key, value);
    }
    let mut child = command.spawn().expect("spawn tekmerion");
    let started = Instant::now();
    loop {
        match child.try_wait().expect("try_wait") {
            Some(_) => break,
            None if started.elapsed() >= timeout => {
                let _ = child.kill();
                let output = child.wait_with_output().expect("collect timed-out child");
                return (
                    None,
                    output.stdout,
                    format!("test harness timed out after {timeout:?}").into_bytes(),
                );
            }
            None => std::thread::sleep(Duration::from_millis(10)),
        }
    }
    let output = child.wait_with_output().expect("collect child");
    (output.status.code(), output.stdout, output.stderr)
}

#[test]
fn cli_timeout_preempts_long_certificate_and_pause_resume_reuses_no_partial_state() {
    let dir = temp_dir("cli-timeout");
    // The native LRAT replay stage is fast (~116 ms for 120k added RUP steps on
    // the reference host), which makes a 120 ms budget borderline. Use enough
    // steps that the stage reliably outlasts the budget while remaining well
    // inside the bounded wall-time assertion.
    let (path, bytes) = write_large_certificate(&dir, 600_000);
    let state = dir.join("state-timeout");
    let started = Instant::now();
    let (code, stdout, stderr) = run_bin(
        &[
            "verify",
            path.to_str().unwrap(),
            "--state-dir",
            state.to_str().unwrap(),
            "--recompute",
            "--timeout",
            "120ms",
            "--format",
            "json",
            "--quiet",
        ],
        &[("TEKMERION_CANCEL_GRACE_MS", "3000")],
        Duration::from_secs(30),
    );
    let elapsed = started.elapsed();
    assert_eq!(
        code,
        Some(8),
        "timeout must exit 8 (resource-exhausted); stderr={}",
        String::from_utf8_lossy(&stderr)
    );
    let text = String::from_utf8_lossy(&stdout);
    let doc = json::parse(text.trim().as_bytes()).expect("valid JSON report");
    assert_eq!(
        doc.get("verdict").and_then(Json::as_str),
        Some("resource-exhausted")
    );
    assert_eq!(
        doc.get("mathematical_disproof").and_then(Json::as_bool),
        Some(false)
    );
    assert_ne!(doc.get("verdict").and_then(Json::as_str), Some("verified"));
    assert!(
        elapsed < Duration::from_secs(10),
        "timeout must bound wall time on {bytes}-byte certificate, took {elapsed:?}"
    );
    println!(
        "T11.130.16 cli-timeout: bytes={bytes} exit={code:?} elapsed_ms={:.3} verdict={}",
        elapsed.as_secs_f64() * 1000.0,
        doc.get("verdict").and_then(Json::as_str).unwrap_or("?")
    );

    // Pause/resume remains journal-based; certificate stages re-execute from
    // read and no partial verdict/stage state is cached (decision 0032).
    let pause_state = dir.join("state-pause");
    let fixture = "tests/fixtures/native/add_comm_8.cert";
    let (paused_code, paused_out, paused_err) = run_bin(
        &[
            "verify",
            fixture,
            "--state-dir",
            pause_state.to_str().unwrap(),
            "--recompute",
            "--pause-after",
            "parse",
            "--format",
            "json",
            "--quiet",
        ],
        &[],
        Duration::from_secs(20),
    );
    assert_eq!(
        paused_code,
        Some(0),
        "pause must exit 0; stderr={}",
        String::from_utf8_lossy(&paused_err)
    );
    let pause_doc =
        json::parse(String::from_utf8_lossy(&paused_out).trim().as_bytes()).expect("pause JSON");
    assert_eq!(
        pause_doc.get("schema").and_then(Json::as_str),
        Some("tekmerion.run-pause/1")
    );
    let note = pause_doc
        .get("note")
        .and_then(Json::as_str)
        .unwrap_or_default();
    assert!(
        note.contains("no partial verdict") && note.contains("unverified stage state"),
        "pause note must disclose no partial cache: {note}"
    );
    let run_id = pause_doc
        .get("run_id")
        .and_then(Json::as_str)
        .expect("pause run id")
        .to_string();
    let (resume_code, resume_out, resume_err) = run_bin(
        &[
            "runs",
            "resume",
            &run_id,
            "--state-dir",
            pause_state.to_str().unwrap(),
            "--format",
            "json",
            "--quiet",
        ],
        &[],
        Duration::from_secs(20),
    );
    assert_eq!(
        resume_code,
        Some(0),
        "resume must exit 0; stderr={}",
        String::from_utf8_lossy(&resume_err)
    );
    let resume_doc =
        json::parse(String::from_utf8_lossy(&resume_out).trim().as_bytes()).expect("resume JSON");
    assert_eq!(
        resume_doc.get("verdict").and_then(Json::as_str),
        Some("verified")
    );
    let cache = resume_doc.get("cache_reuse").expect("cache_reuse section");
    assert_eq!(cache.get("hit").and_then(Json::as_bool), Some(false));
    assert_eq!(cache.get("hits").and_then(Json::as_u64), Some(0));
    assert_eq!(cache.get("misses").and_then(Json::as_u64), Some(0));
    let cache_note = cache.get("note").and_then(Json::as_str).unwrap_or_default();
    assert!(
        cache_note.contains("reuse no partial verdict")
            && cache_note.contains("no unverified tree/stage cache")
            && cache_note.contains("decision 0032"),
        "cache note must state the no-partial-cache policy: {cache_note}"
    );
    // No partial certificate cache/checkpoint artifact was written.
    let run_dir = pause_state.join("runs").join(&run_id);
    if let Ok(entries) = fs::read_dir(&run_dir) {
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().to_ascii_lowercase();
            assert!(
                !name.contains("cache")
                    && !name.contains("checkpoint")
                    && !name.contains("partial"),
                "unexpected partial/cache artifact: {name}"
            );
        }
    }
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn cross_platform_process_control_contracts_are_cfg_gated_and_fail_closed() {
    assert_eq!(proc::process_control_supported(), cfg!(unix));
    assert_eq!(proc::process_liveness_supported(), cfg!(unix));
    assert!(!proc::signal_process_group(0, 15));
    assert!(!proc::signal_process_group(-1, 15));
    assert!(!proc::process_alive(0));
    let width = proc::terminal_width();
    assert!((20..=240).contains(&width));
    proc::clear_interrupt();
    assert!(!proc::interrupt_requested());
    proc::request_interrupt_for_test();
    assert!(proc::interrupt_requested());
    proc::clear_interrupt();
    #[cfg(unix)]
    {
        assert!(proc::install_signal_handlers());
        assert!(proc::process_alive(std::process::id()));
    }
    #[cfg(not(unix))]
    {
        assert!(!proc::install_signal_handlers());
        // Conservative unknown-as-alive fallback for non-zero pid.
        assert!(proc::process_alive(1));
    }
}

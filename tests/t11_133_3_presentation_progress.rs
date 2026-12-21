//! T11.133.3 acceptance tests: three presentation levels over one execution
//! state, truthful semantic mathematical progress, adaptive animation
//! vocabulary and environment/PTY containment. Native Rust only; no Python,
//! no network. PTY tests use libc `posix_openpt` (already a dependency).

use std::collections::BTreeMap;
use std::ffi::CStr;
use std::fs::{self, File, OpenOptions};
use std::io::{Read, Write};
use std::os::fd::{FromRawFd, IntoRawFd};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use tekmerion::tools::execution_event::{
    Determinacy, Eta, ExecutionEvent, MathematicalProgress, Progress, Resources,
};
use tekmerion::tools::json::{self, Json};
use tekmerion::tools::observability::{
    adaptive_tier, AdaptiveTier, CompletionReport, HumanRenderer, OutputFormat, Presentation,
    RenderOptions, Renderer, SafeRenderer, Verdict,
};
use tekmerion::tools::schema_validate;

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
        "tekmerion-t11-133-3-{label}-{}-{}-{}",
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
    stdout_bytes: Vec<u8>,
    stderr_bytes: Vec<u8>,
}

fn run_env(args: &[&str], env: &[(&str, &str)]) -> Output {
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
        stdout_bytes: output.stdout,
        stderr_bytes: output.stderr,
    }
}

fn run(args: &[&str]) -> Output {
    run_env(args, &[])
}

fn parse_json(text: &str) -> Json {
    json::parse(text.trim().as_bytes())
        .unwrap_or_else(|error| panic!("expected JSON: {error}\n{text}"))
}

fn validate_schema(relative: &str, value: &Json) {
    let path = repo_root().join(relative);
    schema_validate::validate_file(&path, value).unwrap_or_else(|errors| {
        panic!(
            "{relative} validation failed: {errors:?}\n{}",
            json::encode(value)
        )
    });
}

fn string_field<'a>(value: &'a Json, key: &str) -> Option<&'a str> {
    value.get(key).and_then(Json::as_str)
}

fn bool_field(value: &Json, key: &str) -> Option<bool> {
    value.get(key).and_then(Json::as_bool)
}

fn u64_field(value: &Json, key: &str) -> Option<u64> {
    value.get(key).and_then(Json::as_u64)
}

fn verify_args<'a>(state: &'a str, target: &'a str) -> Vec<String> {
    vec![
        "verify".to_string(),
        target.to_string(),
        "--state-dir".to_string(),
        state.to_string(),
    ]
}

fn run_verify_cert(state: &Path, extra: &[&str], env: &[(&str, &str)]) -> Output {
    let state_text = state.to_str().unwrap();
    let mut args = vec![
        "verify",
        "tests/fixtures/native/add_comm_8.cert",
        "--state-dir",
        state_text,
    ];
    args.extend_from_slice(extra);
    run_env(&args, env)
}

fn strip_ansi(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while index < bytes.len() {
        if bytes[index] == 0x1b && index + 1 < bytes.len() && bytes[index + 1] == b'[' {
            index += 2;
            while index < bytes.len() {
                let byte = bytes[index];
                index += 1;
                if (0x40..=0x7e).contains(&byte) {
                    break;
                }
            }
        } else {
            out.push(bytes[index]);
            index += 1;
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn contains_braille(text: &str) -> bool {
    text.chars()
        .any(|ch| ('\u{2800}'..='\u{28ff}').contains(&ch))
}

struct Capture(Arc<Mutex<Vec<u8>>>);

impl Write for Capture {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        self.0.lock().unwrap().extend_from_slice(buf);
        Ok(buf.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

fn fixture_math(operation: &str, why: &str, latest: Option<&str>) -> MathematicalProgress {
    MathematicalProgress {
        available: true,
        current_operation: Some(operation.to_string()),
        why_needed: Some(why.to_string()),
        latest_achievement: latest.map(str::to_string),
        determinacy: Determinacy::Determinate,
        unavailable_reason: None,
        progress_stopped: false,
        time_since_meaningful_progress_ms: None,
        stall_threshold_ms: None,
        stall_note: None,
        source: "fixture-stage-result".to_string(),
    }
}

fn fixed_event(
    sequence: u64,
    event: &str,
    phase: &str,
    completed: Option<u64>,
    total: Option<u64>,
    elapsed_ms: f64,
    rss: Option<u64>,
    math: MathematicalProgress,
) -> ExecutionEvent {
    let progress = match (completed, total) {
        (Some(done), Some(total)) => Progress::measured(done, total, "stage", "fixture"),
        _ => Progress::unavailable("fixture"),
    };
    let mut item = ExecutionEvent {
        schema_version: 1,
        event: event.to_string(),
        run_id: "run-fixture".to_string(),
        correlation_id: "corr-fixture".to_string(),
        sequence,
        phase: phase.to_string(),
        obligation_id: Some(format!("stage:{sequence}")),
        target: Some("fixture.cert".to_string()),
        elapsed_ms,
        progress,
        eta: Eta::unavailable("fixture-no-profile"),
        resources: Resources {
            live_heap_bytes: None,
            rss_bytes: rss,
            peak_rss_bytes: rss,
            vm_size_bytes: rss.map(|value| value + 1024),
            sample_age_ms: Some(0),
            source: "fixture".to_string(),
            note: "fixture".to_string(),
        },
        metrics: BTreeMap::new(),
        error: None,
        detail: Some(format!("fixture detail {sequence}")),
    };
    item.set_mathematical_progress(&math);
    item
}

fn fixed_report() -> CompletionReport {
    let mut report = CompletionReport::new(
        "run-fixture",
        "corr-fixture",
        "verify",
        "fixture.cert",
        "certificate",
        Verdict::Verified,
        "certificate-accepted",
        "all native checker stages accepted the certificate",
    );
    report.obligations.required = Some(2);
    report.obligations.discharged = Some(1);
    report.obligations.unresolved = Some(1);
    report.obligations.unit = "checker-stage".to_string();
    report.duration_ms = 123.456;
    report.peak_memory_bytes = Some(2 * 1024 * 1024);
    report.independent_checker.name = "native-lrat-checker (fixture)".to_string();
    report.independent_checker.verdict = Some("accepted".to_string());
    report.independent_checker.authority = "fixture checker".to_string();
    report.certificate_integrity.intact = Some(true);
    report.telemetry.obligations_discharged = Some(1);
    report
        .telemetry
        .independent_checker_verdict
        .replace("accepted".to_string());
    report.dependencies = Some(vec![Json::object([
        ("path", Json::Str("fixture.cert".to_string())),
        ("role", Json::Str("target".to_string())),
        ("exists", Json::Bool(true)),
    ])]);
    report
        .field_notes
        .insert("fixture".to_string(), "fixture note".to_string());
    report.mathematical_progress = fixture_math(
        "record authoritative verification outcome",
        "emit the authoritative result",
        Some("checker stage result accepted"),
    );
    report.finalize_hash();
    report
}

fn options(
    presentation: Presentation,
    interactive: bool,
    ascii: bool,
    width: usize,
) -> RenderOptions {
    RenderOptions {
        format: OutputFormat::Human,
        verbose: false,
        quiet: false,
        color: false,
        ascii,
        reduced_motion: !interactive,
        tty: interactive,
        ci: !interactive,
        width,
        sparkline: width >= 40 && interactive,
        interactive,
        presentation,
        theme: tekmerion::tools::observability::Theme::Default,
        fixed_width: true,
    }
}

fn render_with(
    opts: RenderOptions,
    events: &[ExecutionEvent],
    report: &CompletionReport,
) -> (String, String, u64, u64) {
    let out = Arc::new(Mutex::new(Vec::new()));
    let err = Arc::new(Mutex::new(Vec::new()));
    let mut renderer = HumanRenderer::with_writers(
        opts,
        Box::new(Capture(out.clone())),
        Box::new(Capture(err.clone())),
    );
    for event in events {
        renderer.on_event(event).expect("event render");
    }
    renderer.on_report(report).expect("report render");
    let attempts = renderer.refresh_attempts();
    drop(renderer);
    let stdout = String::from_utf8_lossy(&out.lock().unwrap()).into_owned();
    let stderr = String::from_utf8_lossy(&err.lock().unwrap()).into_owned();
    (stdout, stderr, attempts.0, attempts.1)
}

fn report_semantic_lines(stdout: &str) -> Vec<String> {
    let prefixes = [
        "verdict:",
        "  outcome_class:",
        "  target:",
        "  reason:",
        "  mathematical_disproof:",
        "  duration:",
        "  obligations:",
        "  mathematical_progress:",
        "  telemetry:",
        "  renderer:",
    ];
    stdout
        .lines()
        .filter(|line| {
            let trimmed = line.trim_start();
            line.contains("verdict:")
                || prefixes.iter().any(|prefix| {
                    line.starts_with(prefix) || trimmed.starts_with(prefix.trim_start())
                })
        })
        .map(str::to_string)
        .collect()
}

#[test]
fn t11_133_3_three_presentation_levels_share_semantic_state_and_compact_is_default() {
    let state = temp_dir("levels");
    let state_text = state.to_str().unwrap().to_string();

    let compact = run(&[
        "verify",
        "tests/fixtures/native/add_comm_8.cert",
        "--state-dir",
        &state_text,
        "--recompute",
        "--format",
        "human",
        "--quiet",
    ]);
    assert_eq!(compact.code, 0, "stderr: {}", compact.stderr);
    assert!(compact.stdout.contains("presentation: compact"));
    assert!(compact.stdout.contains("mode=human-compact"));
    assert!(compact.stdout.contains("verdict: verified"));
    assert!(!compact.stdout.contains("field_notes:"));
    assert!(!compact.stdout_bytes.contains(&0x1b));
    assert!(!compact.stderr_bytes.contains(&0x1b));

    let detailed = run(&[
        "verify",
        "tests/fixtures/native/add_comm_8.cert",
        "--state-dir",
        &state_text,
        "--recompute",
        "--presentation",
        "detailed",
        "--format",
        "human",
        "--quiet",
    ]);
    assert_eq!(detailed.code, 0, "stderr: {}", detailed.stderr);
    assert!(detailed.stdout.contains("presentation: detailed"));
    assert!(detailed.stdout.contains("mode=human-detailed"));
    assert!(detailed.stdout.contains("field_notes:"));
    assert!(detailed.stdout.contains("dependencies ("));
    assert!(detailed.stdout.contains("verdict: verified"));
    assert!(
        detailed.stdout.len() > compact.stdout.len(),
        "detailed presentation must add information"
    );
    assert!(!detailed.stdout_bytes.contains(&0x1b));
    assert!(!detailed.stderr_bytes.contains(&0x1b));

    // Same report/event fixture rendered by all three levels: compact,
    // detailed and interactive report identical semantic state.
    let report = fixed_report();
    let events = vec![
        fixed_event(
            0,
            "phase.completed",
            "load_semantics",
            Some(1),
            Some(2),
            31000.0,
            Some(1024 * 1024),
            fixture_math(
                "read certificate bytes (stage read, outcome=ok)",
                "the checker must read the exact certificate bytes",
                Some("checker stage read accepted"),
            ),
        ),
        fixed_event(
            1,
            "phase.completed",
            "resolve_dependencies",
            Some(2),
            Some(2),
            31125.0,
            Some(2 * 1024 * 1024),
            fixture_math(
                "verify blob digests and lengths",
                "declared payload identities must match recomputed digests",
                Some("checker stage digests accepted"),
            ),
        ),
    ];
    let compact_view = render_with(
        options(Presentation::Compact, false, false, 240),
        &events,
        &report,
    );
    let detailed_view = render_with(
        options(Presentation::Detailed, false, false, 240),
        &events,
        &report,
    );
    let interactive_view = render_with(
        options(Presentation::Interactive, true, false, 240),
        &events,
        &report,
    );
    let compact_semantic = report_semantic_lines(&compact_view.0);
    let detailed_semantic = report_semantic_lines(&detailed_view.0);
    let interactive_semantic = report_semantic_lines(&interactive_view.0);
    assert!(!compact_semantic.is_empty());
    assert_eq!(compact_semantic, detailed_semantic);
    assert_eq!(compact_semantic, interactive_semantic);
    for (_, stderr, _, _) in [&compact_view, &detailed_view, &interactive_view] {
        let clean = strip_ansi(stderr);
        for token in [
            "phase=load_semantics",
            "phase=resolve_dependencies",
            "progress=[1/2 stage]",
            "progress=[2/2 stage]",
            "resources_rss_bytes=1048576",
            "resources_rss_bytes=2097152",
            "math[available]: op=read certificate bytes",
            "math[available]: op=verify blob digests",
            "latest=checker stage read accepted",
        ] {
            assert!(
                clean.contains(token),
                "view missing semantic token {token}: {clean}"
            );
        }
        assert!(
            clean.contains("determinacy=determinate") || clean.contains("det=determinate"),
            "view missing determinacy: {clean}"
        );
    }
    assert!(detailed_view.1.contains("phase load_semantics"));
    assert!(detailed_view.1.contains("├─ ") || detailed_view.1.contains("|- "));
    assert!(detailed_view.0.contains("field_notes:"));
    assert!(!compact_view.0.contains("field_notes:"));
    assert!(interactive_view.1.contains('\u{1b}'));
    assert!(interactive_view.1.contains("completion: verified"));
    assert!(contains_braille(&interactive_view.1));
    assert!(!compact_view.1.contains('\u{1b}'));
    assert!(!detailed_view.1.contains('\u{1b}'));
    for view in [&compact_view, &detailed_view, &interactive_view] {
        assert!(
            report_semantic_lines(&view.0)
                .iter()
                .any(|line| line.contains("verdict: verified")),
            "every view must report the same verdict"
        );
        assert!(view
            .0
            .contains("obligations: required=2 discharged=1 unresolved=1"));
        assert!(view.0.contains("peak memory: 2.000 MiB (2097152 bytes)"));
    }
    let _ = fs::remove_dir_all(&state);
}

#[test]
fn t11_133_3_semantic_mathematical_progress_is_real_honest_and_stall_aware() {
    let state = temp_dir("math-progress");
    let state_text = state.to_str().unwrap().to_string();

    // Certificate: real checker stages with determinate completion.
    let cert = run(&[
        "verify",
        "tests/fixtures/native/add_comm_8.cert",
        "--state-dir",
        &state_text,
        "--recompute",
        "--format",
        "ndjson",
        "--quiet",
    ]);
    assert_eq!(cert.code, 0, "stderr: {}", cert.stderr);
    let lines: Vec<&str> = cert
        .stdout
        .lines()
        .filter(|line| !line.trim().is_empty())
        .collect();
    assert!(lines.len() >= 5);
    let mut saw_operation = false;
    let mut saw_achievement = false;
    let mut saw_determinate = false;
    let mut last_event_math_keys: Option<Vec<String>> = None;
    for (index, line) in lines.iter().enumerate() {
        let doc = parse_json(line);
        if index + 1 == lines.len() {
            assert_eq!(
                string_field(&doc, "schema"),
                Some("tekmerion.completion-report/1")
            );
            validate_schema("schemas/tekmerion.completion-report.v1.json", &doc);
            let math = doc
                .get("mathematical_progress")
                .expect("completion report mathematical_progress");
            let mut keys: Vec<String> = math.as_obj().unwrap().keys().cloned().collect();
            keys.sort();
            if let Some(expected) = &last_event_math_keys {
                assert_eq!(
                    &keys, expected,
                    "JSON report and NDJSON events expose the same fields"
                );
            }
            assert_eq!(bool_field(math, "available"), Some(true));
            assert!(string_field(math, "latest_achievement")
                .is_some_and(|text| text.contains("verified")));
        } else {
            assert_eq!(
                string_field(&doc, "schema"),
                Some("tekmerion.execution-event/1")
            );
            validate_schema("schemas/tekmerion.execution-event.v1.json", &doc);
            let math = doc
                .get("mathematical_progress")
                .expect("event mathematical_progress");
            let mut keys: Vec<String> = math.as_obj().unwrap().keys().cloned().collect();
            keys.sort();
            last_event_math_keys = Some(keys);
            if bool_field(math, "available") == Some(true) {
                if let Some(operation) = string_field(math, "current_operation") {
                    if operation.contains("read certificate bytes")
                        || operation.contains("parse certificate structure")
                        || operation.contains("parse and replay LRAT proof")
                    {
                        saw_operation = true;
                    }
                }
                assert!(string_field(math, "why_needed").is_some());
                if let Some(latest) = string_field(math, "latest_achievement") {
                    if latest.contains("checker stage") || latest.contains("verdict verified") {
                        saw_achievement = true;
                    }
                }
                if string_field(math, "determinacy") == Some("determinate") {
                    saw_determinate = true;
                }
            }
        }
    }
    assert!(saw_operation, "expected real checker stage operations");
    assert!(saw_achievement, "expected real accepted-stage achievements");
    assert!(saw_determinate, "expected finite checker stage determinacy");

    // Refused certificate: current operation records the refusal; no accepted
    // achievement is fabricated for the refused stage.
    let temp = temp_dir("refused");
    let source = fs::read(repo_root().join("tests/fixtures/native/add_comm_8.cert")).unwrap();
    let corrupt = temp.join("truncated.cert");
    fs::write(&corrupt, &source[..source.len() / 2]).unwrap();
    let refused = run(&[
        "verify",
        corrupt.to_str().unwrap(),
        "--state-dir",
        state.to_str().unwrap(),
        "--recompute",
        "--format",
        "ndjson",
        "--quiet",
    ]);
    assert_eq!(refused.code, 6, "stderr: {}", refused.stderr);
    let events: Vec<Json> = refused
        .stdout
        .lines()
        .filter(|line| !line.trim().is_empty())
        .take_while(|line| {
            string_field(&parse_json(line), "schema") == Some("tekmerion.execution-event/1")
        })
        .map(parse_json)
        .collect();
    let refused_event = events
        .iter()
        .find(|event| {
            string_field(event, "event") == Some("phase.completed")
                && event
                    .get("metrics")
                    .and_then(|metrics| string_field(metrics, "outcome"))
                    == Some("refused")
        })
        .expect("refused stage event");
    let refused_math = refused_event
        .get("mathematical_progress")
        .expect("refused event math progress");
    assert!(string_field(refused_math, "current_operation")
        .is_some_and(|operation| operation.contains("outcome=refused")));
    assert!(!string_field(refused_math, "latest_achievement")
        .unwrap_or("")
        .contains("parse certificate structure accepted"));
    let _ = fs::remove_dir_all(&temp);

    // Task target: no mathematical proof obligations, explicit unavailable.
    let task = run(&[
        "verify",
        "arm.bignum_add.BIGNUM_ADD_CORRECT",
        "--state-dir",
        &state_text,
        "--recompute",
        "--format",
        "ndjson",
        "--quiet",
    ]);
    assert_eq!(task.code, 0, "stderr: {}", task.stderr);
    let task_lines: Vec<&str> = task
        .stdout
        .lines()
        .filter(|line| !line.trim().is_empty())
        .collect();
    for (index, line) in task_lines.iter().enumerate() {
        let doc = parse_json(line);
        if index + 1 == task_lines.len() {
            let math = doc.get("mathematical_progress").unwrap();
            assert_eq!(bool_field(math, "available"), Some(false));
            assert_eq!(string_field(math, "determinacy"), Some("unavailable"));
            assert!(string_field(math, "unavailable_reason")
                .is_some_and(|reason| reason.contains("no proof obligations")));
        } else {
            validate_schema("schemas/tekmerion.execution-event.v1.json", &doc);
            let math = doc.get("mathematical_progress").unwrap();
            assert_eq!(bool_field(math, "available"), Some(false));
            assert_eq!(string_field(math, "determinacy"), Some("unavailable"));
            assert!(math.get("current_operation") == Some(&Json::Null));
            assert!(math.get("latest_achievement") == Some(&Json::Null));
            assert!(string_field(math, "unavailable_reason")
                .is_some_and(|reason| reason.contains("no proof obligations")));
        }
    }

    // Stall transition: meaningful progress stopped is recorded with the
    // configured threshold and real elapsed-since-progress.
    let stall = run_verify_cert(
        &state,
        &[
            "--recompute",
            "--stall-ms",
            "15",
            "--format",
            "ndjson",
            "--quiet",
        ],
        &[("TEKMERION_TEST_PHASE_DELAY_MS", "40")],
    );
    assert_eq!(stall.code, 0, "stderr: {}", stall.stderr);
    let stall_events: Vec<Json> = stall
        .stdout
        .lines()
        .filter(|line| !line.trim().is_empty())
        .map(parse_json)
        .take_while(|doc| string_field(doc, "schema") == Some("tekmerion.execution-event/1"))
        .collect();
    let stall_event = stall_events
        .iter()
        .find(|event| string_field(event, "event") == Some("stall"))
        .expect("stall event emitted");
    let stall_math = stall_event.get("mathematical_progress").unwrap();
    assert_eq!(bool_field(stall_math, "progress_stopped"), Some(true));
    assert_eq!(u64_field(stall_math, "stall_threshold_ms"), Some(15));
    assert!(stall_math
        .get("time_since_meaningful_progress_ms")
        .and_then(Json::as_f64)
        .is_some_and(|value| value >= 0.0));
    assert!(string_field(stall_math, "latest_achievement").is_some());

    // Reuse path: no new mathematical operation is executed -> explicit
    // unavailable in both events and completion report.
    let reuse_state = temp_dir("reuse");
    let reuse_path = reuse_state.to_str().unwrap().to_string();
    let first = run(&[
        "verify",
        "tests/fixtures/native/add_comm_8.cert",
        "--state-dir",
        &reuse_path,
        "--recompute",
        "--json",
        "--quiet",
    ]);
    assert_eq!(first.code, 0, "stderr: {}", first.stderr);
    let second = run(&[
        "verify",
        "tests/fixtures/native/add_comm_8.cert",
        "--state-dir",
        &reuse_path,
        "--json",
        "--quiet",
    ]);
    assert_eq!(second.code, 0, "stderr: {}", second.stderr);
    let second_doc = parse_json(&second.stdout);
    validate_schema("schemas/tekmerion.completion-report.v1.json", &second_doc);
    assert_eq!(
        string_field(second_doc.get("execution_reuse").unwrap(), "decision"),
        Some("reused")
    );
    let second_math = second_doc.get("mathematical_progress").unwrap();
    assert_eq!(bool_field(second_math, "available"), Some(false));
    assert!(string_field(second_math, "unavailable_reason")
        .is_some_and(|reason| reason.contains("reused verified evidence")));
    let journal_path = second_doc
        .get("evidence_persistence")
        .and_then(|p| p.get("journal_path"))
        .and_then(Json::as_str)
        .unwrap();
    for line in fs::read_to_string(journal_path)
        .unwrap()
        .lines()
        .filter(|line| !line.trim().is_empty())
    {
        let doc = parse_json(line);
        validate_schema("schemas/tekmerion.execution-event.v1.json", &doc);
        let math = doc.get("mathematical_progress").unwrap();
        assert_eq!(bool_field(math, "available"), Some(false));
        assert!(string_field(math, "unavailable_reason")
            .is_some_and(|reason| reason.contains("reused verified evidence")));
    }
    let _ = fs::remove_dir_all(&reuse_state);
    let _ = fs::remove_dir_all(&state);
}

#[test]
fn t11_133_3_animation_vocabulary_and_adaptive_tiers_are_deterministic() {
    assert_eq!(adaptive_tier(0.0), AdaptiveTier::Immediate);
    assert_eq!(adaptive_tier(149.999), AdaptiveTier::Immediate);
    assert_eq!(adaptive_tier(150.0), AdaptiveTier::CompactActivity);
    assert_eq!(adaptive_tier(1_999.999), AdaptiveTier::CompactActivity);
    assert_eq!(adaptive_tier(2_000.0), AdaptiveTier::PhaseProgress);
    assert_eq!(adaptive_tier(29_999.999), AdaptiveTier::PhaseProgress);
    assert_eq!(adaptive_tier(30_000.0), AdaptiveTier::Extended);
    assert_eq!(adaptive_tier(1_000_000.0), AdaptiveTier::Extended);

    let report = fixed_report();
    let math = fixture_math(
        "replay proof",
        "the proof replay must accept every LRAT step",
        Some("encoding accepted"),
    );
    let events = vec![
        fixed_event(
            0,
            "phase.started",
            "load_semantics",
            Some(1),
            Some(3),
            100.0,
            Some(1024 * 1024),
            math.clone(),
        ),
        fixed_event(
            1,
            "phase.completed",
            "load_semantics",
            Some(2),
            Some(3),
            500.0,
            Some(2 * 1024 * 1024),
            math.clone(),
        ),
        fixed_event(
            2,
            "phase.completed",
            "discharge_obligations",
            Some(2),
            Some(3),
            2_500.0,
            Some(3 * 1024 * 1024),
            math.clone(),
        ),
        fixed_event(
            3,
            "phase.completed",
            "independent_verification",
            Some(3),
            Some(3),
            31_000.0,
            Some(4 * 1024 * 1024),
            math.clone(),
        ),
    ];

    // Interactive Unicode presentation: immediate tier has no animation;
    // 150 ms-2 s shows compact activity; 2-30 s phase/progress/elapsed;
    // >30 s ETA/resources/current mathematical activity.
    let (_, interactive, updates, suppressed) = render_with(
        options(Presentation::Interactive, true, false, 240),
        &events,
        &report,
    );
    assert!(
        updates <= 8,
        "interactive refresh must be capped: {updates}"
    );
    let _ = suppressed;
    let segments: Vec<&str> = interactive.split(|ch| ch == '\n' || ch == '\r').collect();
    let immediate_line = segments
        .iter()
        .find(|line| line.contains("elapsed_ms=100.0"))
        .expect("immediate line");
    assert!(!immediate_line.contains('\u{1b}'));
    assert!(!contains_braille(immediate_line));
    assert!(!immediate_line.contains("tier="));
    let compact_line = segments
        .iter()
        .find(|line| line.contains("elapsed_ms=500.0"))
        .expect("compact activity line");
    assert!(compact_line.contains('\u{1b}'));
    assert!(contains_braille(compact_line));
    assert!(compact_line.contains("tier=compact-activity"));
    assert!(compact_line.contains("math[available]: op=replay proof"));
    let progress_line = segments
        .iter()
        .find(|line| line.contains("elapsed_ms=2500.0"))
        .expect("progress line");
    assert!(progress_line.contains("tier=phase-progress"));
    assert!(progress_line.contains("bar=["));
    assert!(progress_line.contains("█"));
    assert!(
        progress_line.contains("▍") || progress_line.contains("▌") || progress_line.contains("▋")
    );
    let extended_line = segments
        .iter()
        .find(|line| line.contains("elapsed_ms=31000.0"))
        .expect("extended line");
    assert!(extended_line.contains("tier=extended"));
    assert!(extended_line.contains("eta=unavailable"));
    assert!(extended_line.contains("resources_rss_bytes=4194304"));
    assert!(
        extended_line.contains("agg=unavailable")
            || extended_line.contains("aggregate=unavailable")
    );
    assert!(extended_line.contains("latest=encoding accepted"));
    // Spinner frames change between refreshes while mathematical progress is
    // unchanged: the spinner never implies mathematical progress.
    let extract_math = |line: &str| -> String {
        let start = line.find("math[available]").expect("math marker");
        let tail = &line[start..];
        let end = [
            " | bar=",
            " | resources_rss_bytes=",
            " | tier=",
            " | eta=",
            " | rss=",
        ]
        .iter()
        .filter_map(|marker| tail.find(marker))
        .min()
        .unwrap_or(tail.len());
        tail[..end].to_string()
    };
    assert_eq!(extract_math(compact_line), extract_math(progress_line));
    assert_eq!(extract_math(compact_line), extract_math(extended_line));
    assert_ne!(
        compact_line
            .chars()
            .find(|ch| ('\u{2800}'..='\u{28ff}').contains(ch)),
        progress_line
            .chars()
            .find(|ch| ('\u{2800}'..='\u{28ff}').contains(ch))
    );

    // ASCII fallback: no braille/unicode, ASCII spinner and progress bar.
    let (_, ascii_interactive, _, _) = render_with(
        options(Presentation::Interactive, true, true, 240),
        &events,
        &report,
    );
    assert!(!contains_braille(&ascii_interactive));
    assert!(
        ascii_interactive.is_ascii(),
        "ascii mode must emit ASCII only"
    );
    assert!(ascii_interactive.contains("tier=compact-activity"));
    assert!(ascii_interactive.contains("bar=["));
    assert!(ascii_interactive.contains('#') || ascii_interactive.contains('='));

    // Detailed non-interactive: hierarchical phase tree, determinate bar,
    // sparkline and no escape leakage.
    let mut detailed_opts = options(Presentation::Detailed, false, false, 240);
    detailed_opts.sparkline = true;
    detailed_opts.reduced_motion = false;
    let (detailed_stdout, detailed_stderr, _, _) = render_with(detailed_opts, &events, &report);
    assert!(!detailed_stderr.contains('\u{1b}'));
    assert!(detailed_stderr.contains("phase load_semantics"));
    assert!(detailed_stderr.contains("├─ "));
    assert!(detailed_stderr.contains("rss_sparkline="));
    assert!(detailed_stderr.contains("bar=["));
    assert!(detailed_stdout.contains("field_notes:"));
    let (ascii_stdout, ascii_stderr, _, _) = render_with(
        options(Presentation::Detailed, false, true, 240),
        &events,
        &report,
    );
    assert!(ascii_stdout.is_ascii());
    assert!(ascii_stderr.is_ascii());
    assert!(ascii_stderr.contains("phase load_semantics"));
    assert!(ascii_stderr.contains("|- "));

    // Stall transition: no spinner, explicit meaningful-progress-stopped.
    let mut stall_math = fixture_math(
        "replay proof",
        "the proof replay must accept every LRAT step",
        Some("encoding accepted"),
    );
    stall_math.progress_stopped = true;
    stall_math.time_since_meaningful_progress_ms = Some(1200.0);
    stall_math.stall_threshold_ms = Some(1000);
    stall_math.stall_note = Some("no execution event for 1200 ms".to_string());
    let stall_event = fixed_event(
        4,
        "stall",
        "discharge_obligations",
        None,
        None,
        1_500.0,
        Some(5 * 1024 * 1024),
        stall_math,
    );
    let (_, interactive_stall, _, _) = render_with(
        options(Presentation::Interactive, true, false, 240),
        &events[..2],
        &report,
    );
    let (_, stall_stderr, _, _) = render_with(
        options(Presentation::Interactive, true, false, 240),
        &[stall_event.clone()],
        &report,
    );
    let _ = interactive_stall;
    let stall_line = stall_stderr
        .split('\n')
        .find(|line| line.contains("stalled:"))
        .expect("stall transition");
    assert!(stall_line.contains("meaningful_progress_stopped=true"));
    assert!(stall_line.contains("stall_threshold_ms=1000"));
    assert!(!contains_braille(stall_line));
    assert!(!stall_line.contains("bar=["));

    // Completion transition is explicit on the interactive stream.
    let (_, completion_stderr, _, _) = render_with(
        options(Presentation::Interactive, true, false, 240),
        &events[..1],
        &report,
    );
    assert!(completion_stderr.contains("completion: verified"));
    assert!(completion_stderr.ends_with('\n'));

    // Narrow width: non-interactive event lines are bounded to the width.
    let narrow_events = vec![fixed_event(
        0,
        "phase.completed",
        "independent_verification",
        Some(1),
        Some(2),
        500.0,
        Some(1024),
        math.clone(),
    )];
    let (_, narrow_stderr, _, _) = render_with(
        options(Presentation::Detailed, false, false, 40),
        &narrow_events,
        &report,
    );
    for line in narrow_stderr.lines() {
        assert!(
            line.chars().count() <= 40,
            "line exceeds width 40: {line:?}"
        );
    }
    assert!(narrow_stderr.contains("..."));

    // Structural snapshots: repeated renders are byte-identical (deterministic
    // injected elapsed timestamps, no wall-clock dependency).
    for presentation in [
        Presentation::Compact,
        Presentation::Detailed,
        Presentation::Interactive,
    ] {
        let first = render_with(
            options(
                presentation,
                presentation == Presentation::Interactive,
                false,
                160,
            ),
            &events,
            &report,
        );
        let second = render_with(
            options(
                presentation,
                presentation == Presentation::Interactive,
                false,
                160,
            ),
            &events,
            &report,
        );
        assert_eq!(
            first.0, second.0,
            "{presentation:?} stdout snapshot changed"
        );
        assert_eq!(
            first.1, second.1,
            "{presentation:?} stderr snapshot changed"
        );
    }
}

#[test]
fn t11_133_3_environment_matrix_compositions_and_failed_closed_conflicts() {
    let state = temp_dir("env-matrix");
    let state_text = state.to_str().unwrap().to_string();
    let base = [
        "verify",
        "tests/fixtures/native/add_comm_8.cert",
        "--state-dir",
        state_text.as_str(),
        "--recompute",
    ];
    let mut args = base.to_vec();
    args.extend_from_slice(&["--format", "human", "--quiet"]);
    let compact = run(&args);
    assert_eq!(compact.code, 0, "stderr: {}", compact.stderr);
    assert!(compact.stdout.contains("presentation: compact"));

    let mut detailed_args = args.clone();
    detailed_args.extend_from_slice(&["--presentation", "detailed"]);
    let detailed = run(&detailed_args);
    assert_eq!(detailed.code, 0, "stderr: {}", detailed.stderr);
    assert!(detailed.stdout.contains("presentation: detailed"));
    assert!(detailed.stdout.len() > compact.stdout.len());

    // Interactive degrades cleanly (no escape, no animation) in non-TTY, CI,
    // reduced-motion, --non-interactive, --reproducible and --quiet.
    let cases: Vec<(Vec<&str>, Vec<(&str, &str)>)> = vec![
        (vec!["--presentation", "interactive"], vec![]),
        (vec!["--presentation", "interactive"], vec![("CI", "1")]),
        (
            vec!["--presentation", "interactive", "--reduced-motion"],
            vec![],
        ),
        (
            vec!["--presentation", "interactive", "--non-interactive"],
            vec![],
        ),
        (
            vec!["--presentation", "interactive", "--reproducible"],
            vec![],
        ),
        (
            vec!["--presentation", "interactive", "--ascii"],
            vec![("NO_COLOR", "1")],
        ),
    ];
    for (extra, env) in &cases {
        let mut case_args = base.to_vec();
        case_args.extend_from_slice(&["--format", "human", "--quiet"]);
        case_args.extend_from_slice(extra);
        let output = run_env(&case_args, env);
        assert_eq!(output.code, 0, "stderr: {}", output.stderr);
        assert!(
            !output.stdout_bytes.contains(&0x1b),
            "stdout escape leakage for {extra:?}"
        );
        assert!(
            !output.stderr_bytes.contains(&0x1b),
            "stderr escape leakage for {extra:?}"
        );
        assert!(
            !contains_braille(&output.stderr),
            "braille leakage in non-TTY for {extra:?}"
        );
        assert!(output.stdout.contains("mode=human-interactive-disabled"));
        assert!(output.stdout.contains("verdict: verified"));
    }
    // Quiet interactive: report only, no animation, empty stderr.
    let mut quiet_args = base.to_vec();
    quiet_args.extend_from_slice(&[
        "--format",
        "human",
        "--quiet",
        "--presentation",
        "interactive",
    ]);
    let quiet = run(&quiet_args);
    assert_eq!(quiet.code, 0, "stderr: {}", quiet.stderr);
    assert!(quiet.stderr.trim().is_empty());
    assert!(!quiet.stdout_bytes.contains(&0x1b));

    // Environment matrix: CI + NO_COLOR + ASCII + reduced-motion + narrow
    // COLUMNS + TERM=dumb; zero ESC, ASCII-only, bounded event lines.
    let matrix_env = [
        ("CI", "1"),
        ("NO_COLOR", "1"),
        ("TEKMERION_ASCII", "1"),
        ("TEKMERION_REDUCED_MOTION", "1"),
        ("COLUMNS", "20"),
        ("TERM", "xterm"),
    ];
    let mut matrix_args = base.to_vec();
    matrix_args.extend_from_slice(&["--format", "human", "--quiet", "--presentation", "detailed"]);
    let matrix = run_env(&matrix_args, &matrix_env);
    assert_eq!(matrix.code, 0, "stderr: {}", matrix.stderr);
    assert!(!matrix.stdout_bytes.contains(&0x1b));
    assert!(!matrix.stderr_bytes.contains(&0x1b));
    assert!(
        matrix.stderr.is_ascii(),
        "ascii stderr expected: {}",
        matrix.stderr
    );
    assert!(matrix.stdout.is_ascii(), "ascii stdout expected");
    for line in matrix.stderr.lines() {
        assert!(
            line.chars().count() <= 20,
            "narrow COLUMNS line exceeds 20: {line:?}"
        );
    }
    let dumb = run_env(
        &{
            let mut a = base.to_vec();
            a.extend_from_slice(&["--format", "human", "--quiet", "--presentation", "detailed"]);
            a
        },
        &[("TERM", "dumb"), ("CI", "1")],
    );
    assert_eq!(dumb.code, 0, "stderr: {}", dumb.stderr);
    assert!(!dumb.stdout_bytes.contains(&0x1b));
    assert!(dumb.stdout.is_ascii());
    let _ = fs::remove_dir_all(&state);

    // Backend presentation composes with JSON/NDJSON and summary/fields
    // without changing semantics; conflicts fail closed.
    let json_state = temp_dir("json-compose");
    let json_state_text = json_state.to_str().unwrap().to_string();
    let compact_json = run(&[
        "verify",
        "tests/fixtures/native/add_comm_8.cert",
        "--state-dir",
        &json_state_text,
        "--recompute",
        "--json",
        "--quiet",
        "--presentation",
        "compact",
    ]);
    let detailed_json = run(&[
        "verify",
        "tests/fixtures/native/add_comm_8.cert",
        "--state-dir",
        &json_state_text,
        "--recompute",
        "--json",
        "--quiet",
        "--presentation",
        "detailed",
    ]);
    let ndjson_json = run(&[
        "verify",
        "tests/fixtures/native/add_comm_8.cert",
        "--state-dir",
        &json_state_text,
        "--recompute",
        "--ndjson",
        "--quiet",
        "--presentation",
        "detailed",
    ]);
    assert_eq!(compact_json.code, 0, "stderr: {}", compact_json.stderr);
    assert_eq!(detailed_json.code, 0, "stderr: {}", detailed_json.stderr);
    assert_eq!(ndjson_json.code, 0, "stderr: {}", ndjson_json.stderr);
    let compact_doc = parse_json(&compact_json.stdout);
    let detailed_doc = parse_json(&detailed_json.stdout);
    validate_schema("schemas/tekmerion.completion-report.v1.json", &compact_doc);
    validate_schema("schemas/tekmerion.completion-report.v1.json", &detailed_doc);
    for key in [
        "verdict",
        "outcome_class",
        "target",
        "target_kind",
        "mathematical_disproof",
        "obligations",
        "independent_checker",
        "guarantees",
        "mathematical_progress",
        "telemetry",
    ] {
        assert_eq!(
            compact_doc.get(key),
            detailed_doc.get(key),
            "presentation changed semantic field {key}"
        );
    }
    let ndjson_lines: Vec<&str> = ndjson_json
        .stdout
        .lines()
        .filter(|line| !line.trim().is_empty())
        .collect();
    for (index, line) in ndjson_lines.iter().enumerate() {
        let doc = parse_json(line);
        if index + 1 == ndjson_lines.len() {
            assert_eq!(
                string_field(&doc, "schema"),
                Some("tekmerion.completion-report/1")
            );
        } else {
            assert_eq!(
                string_field(&doc, "schema"),
                Some("tekmerion.execution-event/1")
            );
            assert!(doc.get("mathematical_progress").is_some());
        }
        validate_schema(
            if index + 1 == ndjson_lines.len() {
                "schemas/tekmerion.completion-report.v1.json"
            } else {
                "schemas/tekmerion.execution-event.v1.json"
            },
            &doc,
        );
    }
    let summary_compact = run(&[
        "verify",
        "tests/fixtures/native/add_comm_8.cert",
        "--state-dir",
        &json_state_text,
        "--recompute",
        "--json",
        "--quiet",
        "--summary",
        "--presentation",
        "compact",
    ]);
    let summary_detailed = run(&[
        "verify",
        "tests/fixtures/native/add_comm_8.cert",
        "--state-dir",
        &json_state_text,
        "--recompute",
        "--json",
        "--quiet",
        "--summary",
        "--presentation",
        "detailed",
    ]);
    assert_eq!(
        summary_compact.code, 0,
        "stderr: {}",
        summary_compact.stderr
    );
    assert_eq!(
        summary_detailed.code, 0,
        "stderr: {}",
        summary_detailed.stderr
    );
    assert_eq!(
        string_field(&parse_json(&summary_compact.stdout), "verdict"),
        string_field(&parse_json(&summary_detailed.stdout), "verdict")
    );
    let fields = run(&[
        "verify",
        "tests/fixtures/native/add_comm_8.cert",
        "--state-dir",
        &json_state_text,
        "--recompute",
        "--json",
        "--quiet",
        "--fields",
        "verdict,mathematical_progress",
        "--presentation",
        "detailed",
    ]);
    assert_eq!(fields.code, 0, "stderr: {}", fields.stderr);
    let fields_doc = parse_json(&fields.stdout);
    assert_eq!(string_field(&fields_doc, "verdict"), Some("verified"));
    assert!(fields_doc
        .get("mathematical_progress")
        .is_some_and(|math| bool_field(math, "available") == Some(true)));

    // Conflicting/unsupported combinations fail closed with structured errors.
    let conflicts: Vec<(Vec<&str>, i32)> = vec![
        (
            vec![
                "verify",
                "tests/fixtures/native/add_comm_8.cert",
                "--presentation",
                "interactive",
                "--json",
            ],
            2,
        ),
        (
            vec![
                "verify",
                "tests/fixtures/native/add_comm_8.cert",
                "--json",
                "--presentation",
                "compact",
                "--verbose",
            ],
            2,
        ),
        (
            vec![
                "verify",
                "tests/fixtures/native/add_comm_8.cert",
                "--json",
                "--presentation",
                "compact",
                "--detail",
                "full",
            ],
            2,
        ),
        (
            vec![
                "verify",
                "tests/fixtures/native/add_comm_8.cert",
                "--presentation",
                "interactive",
                "--summary",
            ],
            2,
        ),
        (
            vec![
                "verify",
                "tests/fixtures/native/add_comm_8.cert",
                "--presentation",
                "bogus",
            ],
            2,
        ),
        (
            vec![
                "verify",
                "tests/fixtures/native/add_comm_8.cert",
                "--presentation",
                "compact",
                "--presentation",
                "detailed",
            ],
            2,
        ),
        (vec!["coverage", "--presentation", "compact", "--json"], 2),
    ];
    for (argv, expected_code) in conflicts {
        let output = run(&argv);
        assert_eq!(
            output.code, expected_code,
            "expected exit {expected_code} for {argv:?}; stderr={} stdout={}",
            output.stderr, output.stdout
        );
        assert!(
            output.stderr.contains("presentation")
                || output.stdout.contains("presentation")
                || output.stdout.contains("invalid-input"),
            "expected presentation error detail for {argv:?}"
        );
    }
    let _ = fs::remove_dir_all(&json_state);
}

#[test]
fn t11_133_3_broken_pipe_and_slow_consumer_are_safe() {
    let state = temp_dir("broken");
    let state_text = state.to_str().unwrap().to_string();
    let args = [
        "verify",
        "tests/fixtures/native/add_comm_8.cert",
        "--state-dir",
        state_text.as_str(),
        "--recompute",
        "--format",
        "json",
        "--quiet",
    ];

    // /dev/full: stdout writes fail with ENOSPC; the verdict/exit code must
    // still be the authoritative result and no panic must occur.
    if Path::new("/dev/full").exists() {
        for format in ["json", "human"] {
            let full = OpenOptions::new()
                .write(true)
                .open("/dev/full")
                .expect("/dev/full");
            let mut child = Command::new(bin())
                .current_dir(repo_root())
                .args([
                    "verify",
                    "tests/fixtures/native/add_comm_8.cert",
                    "--state-dir",
                    state_text.as_str(),
                    "--recompute",
                    "--format",
                    format,
                    "--quiet",
                ])
                .stdout(Stdio::from(full))
                .stderr(Stdio::piped())
                .spawn()
                .expect("spawn /dev/full child");
            let output = child.wait_with_output().expect("wait /dev/full child");
            assert_eq!(
                output.status.code(),
                Some(0),
                "write failure must not panic or change verdict; stderr={}",
                String::from_utf8_lossy(&output.stderr)
            );
            let stderr = String::from_utf8_lossy(&output.stderr);
            assert!(!stderr.contains("panicked at"));
        }
    }

    // Closed pipe stdout: EPIPE must not abort the process or panic.
    let mut fds = [0i32; 2];
    // SAFETY: pipe(2) fills a two-element array; both fds are closed below.
    let pipe_rc = unsafe { libc::pipe(fds.as_mut_ptr()) };
    assert_eq!(pipe_rc, 0, "pipe failed");
    // Close the read end before the child writes: every write gets EPIPE.
    // SAFETY: fds[0] is an open pipe read fd.
    unsafe {
        libc::close(fds[0]);
    }
    let write_fd = fds[1];
    let mut child = Command::new(bin())
        .current_dir(repo_root())
        .args(&args)
        .stdout(Stdio::from(unsafe { File::from_raw_fd(write_fd) }))
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn closed-pipe child");
    let output = child.wait_with_output().expect("wait closed-pipe child");
    assert_eq!(
        output.status.code(),
        Some(0),
        "broken pipe must not kill/panic the verifier; stderr={}",
        String::from_utf8_lossy(&output.stderr)
    );
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(!stderr.contains("panicked at"));

    // In-process slow/failing consumer: renderer writes return Err and are
    // contained by SafeRenderer without mutating the report.
    struct FailingWriter {
        fail_after: usize,
        written: Arc<Mutex<usize>>,
    }
    impl Write for FailingWriter {
        fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
            let mut written = self.written.lock().unwrap();
            if *written >= self.fail_after {
                return Err(std::io::Error::new(
                    std::io::ErrorKind::BrokenPipe,
                    "fixture slow consumer refused write",
                ));
            }
            let remaining = self.fail_after - *written;
            let take = buf.len().min(remaining);
            *written += take;
            Ok(take)
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }
    let report = fixed_report();
    let before = json::encode(&report.to_json());
    let written = Arc::new(Mutex::new(0usize));
    let mut renderer = HumanRenderer::with_writers(
        options(Presentation::Compact, false, true, 80),
        Box::new(Capture(Arc::new(Mutex::new(Vec::new())))),
        Box::new(FailingWriter {
            fail_after: 0,
            written: written.clone(),
        }),
    );
    let event = fixed_event(
        0,
        "phase.completed",
        "load_semantics",
        Some(1),
        Some(2),
        10.0,
        Some(1024),
        fixture_math(
            "read certificate bytes",
            "must read bytes",
            Some("stage read accepted"),
        ),
    );
    assert!(renderer.on_event(&event).is_err());
    let mut safe = SafeRenderer::new(Box::new(HumanRenderer::with_writers(
        options(Presentation::Compact, false, true, 80),
        Box::new(Capture(Arc::new(Mutex::new(Vec::new())))),
        Box::new(FailingWriter {
            fail_after: 0,
            written,
        }),
    )));
    safe.on_event(&event);
    assert!(safe.degraded().is_some());
    safe.on_report(&report);
    assert_eq!(before, json::encode(&report.to_json()));
    assert_eq!(report.verdict, Verdict::Verified);
    assert_eq!(report.verdict.exit_code(), 0);
    let _ = fs::remove_dir_all(&state);
}

// ---------------------------------------------------------------------------
// PTY harness (libc only) for real TTY interactive behavior and cleanup
// ---------------------------------------------------------------------------

struct PtySession {
    master: File,
    child: Child,
    pid: i32,
}

struct PtyRun {
    code: Option<i32>,
    output: Vec<u8>,
    timed_out: bool,
}

fn spawn_pty(args: &[&str], env: &[(&str, &str)], columns: u16) -> Result<PtySession, String> {
    // SAFETY: posix_openpt returns a fresh master fd or -1.
    let master_fd = unsafe { libc::posix_openpt(libc::O_RDWR | libc::O_NOCTTY | libc::O_CLOEXEC) };
    if master_fd < 0 {
        return Err("posix_openpt failed".to_string());
    }
    // SAFETY: valid master fd; grantpt/unlockpt return 0 on success.
    if unsafe { libc::grantpt(master_fd) } != 0 || unsafe { libc::unlockpt(master_fd) } != 0 {
        unsafe { libc::close(master_fd) };
        return Err("grantpt/unlockpt failed".to_string());
    }
    // SAFETY: ptsname returns a static string valid until the next call; we
    // copy it immediately and serialize PTY tests with a single test function.
    let slave_path = unsafe {
        let ptr = libc::ptsname(master_fd);
        if ptr.is_null() {
            libc::close(master_fd);
            return Err("ptsname failed".to_string());
        }
        CStr::from_ptr(ptr).to_string_lossy().into_owned()
    };
    let master = unsafe { File::from_raw_fd(master_fd) };
    // Set CLOEXEC on master so the child does not inherit it.
    // SAFETY: fcntl on a valid fd.
    unsafe {
        let flags = libc::fcntl(master_fd, libc::F_GETFD);
        if flags >= 0 {
            libc::fcntl(master_fd, libc::F_SETFD, flags | libc::FD_CLOEXEC);
        }
    }
    let slave = OpenOptions::new()
        .read(true)
        .write(true)
        .open(&slave_path)
        .map_err(|error| format!("open {}: {error}", slave_path))?;
    let slave_raw = slave.into_raw_fd();
    // Window size on the slave before spawn.
    let winsize = libc::winsize {
        ws_row: 24,
        ws_col: columns.max(1),
        ws_xpixel: 0,
        ws_ypixel: 0,
    };
    // SAFETY: TIOCSWINSZ fills the kernel window size struct.
    unsafe {
        libc::ioctl(slave_raw, libc::TIOCSWINSZ, &winsize);
    }
    let stdin = unsafe { File::from_raw_fd(libc::dup(slave_raw)) };
    let stdout = unsafe { File::from_raw_fd(libc::dup(slave_raw)) };
    let stderr = unsafe { File::from_raw_fd(libc::dup(slave_raw)) };
    unsafe { libc::close(slave_raw) };
    let mut command = Command::new(bin());
    command.current_dir(repo_root()).args(args);
    command
        .stdin(Stdio::from(stdin))
        .stdout(Stdio::from(stdout))
        .stderr(Stdio::from(stderr));
    command.env_remove("CI");
    command.env_remove("GITHUB_ACTIONS");
    command.env_remove("GITLAB_CI");
    command.env_remove("BUILDKITE");
    command.env_remove("TEAMCITY_VERSION");
    command.env_remove("NO_COLOR");
    command.env_remove("TEKMERION_ASCII");
    command.env_remove("TEKMERION_REDUCED_MOTION");
    command.env_remove("COLUMNS");
    command.env("TERM", "xterm-256color");
    for (key, value) in env {
        command.env(key, value);
    }
    let child = command
        .spawn()
        .map_err(|error| format!("spawn pty child: {error}"))?;
    let pid = child.id() as i32;
    drop(command);
    // Set master non-blocking for bounded polling.
    // SAFETY: fcntl on valid master fd.
    unsafe {
        let flags = libc::fcntl(master_fd, libc::F_GETFL);
        if flags >= 0 {
            libc::fcntl(master_fd, libc::F_SETFL, flags | libc::O_NONBLOCK);
        }
    }
    Ok(PtySession { master, child, pid })
}

fn poll_pty_output(
    session: &mut PtySession,
    buf: &mut Vec<u8>,
    deadline: Instant,
) -> Option<Option<i32>> {
    use std::os::fd::AsRawFd;
    let master_fd = session.master.as_raw_fd();
    let mut read_buf = [0u8; 4096];
    loop {
        let mut poll_fd = libc::pollfd {
            fd: master_fd,
            events: libc::POLLIN,
            revents: 0,
        };
        // SAFETY: poll with one valid pollfd.
        let rc = unsafe { libc::poll(&mut poll_fd, 1, 20) };
        if rc > 0 && (poll_fd.revents & libc::POLLIN) != 0 {
            // SAFETY: read into a fixed stack buffer from a valid fd.
            let count = unsafe {
                libc::read(
                    master_fd,
                    read_buf.as_mut_ptr() as *mut libc::c_void,
                    read_buf.len(),
                )
            };
            if count > 0 {
                buf.extend_from_slice(&read_buf[..count as usize]);
            } else if count == 0 {
                match session.child.try_wait().ok().flatten() {
                    Some(status) => return Some(status.code()),
                    None => {}
                }
            }
        }
        match session.child.try_wait().ok().flatten() {
            Some(status) => {
                loop {
                    // SAFETY: read remaining bytes from the valid master fd.
                    let count = unsafe {
                        libc::read(
                            master_fd,
                            read_buf.as_mut_ptr() as *mut libc::c_void,
                            read_buf.len(),
                        )
                    };
                    if count > 0 {
                        buf.extend_from_slice(&read_buf[..count as usize]);
                    } else {
                        break;
                    }
                }
                return Some(status.code());
            }
            None => {}
        }
        if Instant::now() >= deadline {
            return None;
        }
    }
}

fn collect_pty(session: &mut PtySession, timeout_ms: u64) -> PtyRun {
    let deadline = Instant::now() + Duration::from_millis(timeout_ms);
    let mut output = Vec::new();
    match poll_pty_output(session, &mut output, deadline) {
        Some(code) => PtyRun {
            code,
            output,
            timed_out: false,
        },
        None => {
            // SAFETY: pid is our own child.
            unsafe {
                libc::kill(session.pid, libc::SIGKILL);
            }
            let _ = session.child.wait();
            PtyRun {
                code: None,
                output,
                timed_out: true,
            }
        }
    }
}

fn pty_run(args: &[&str], env: &[(&str, &str)], columns: u16, timeout_ms: u64) -> PtyRun {
    let mut session = spawn_pty(args, env, columns).expect("spawn pty");
    collect_pty(&mut session, timeout_ms)
}

#[test]
fn t11_133_3_pty_interactive_animation_narrow_resize_and_signal_cleanup() {
    let state = temp_dir("pty");
    let state_text = state.to_str().unwrap().to_string();
    let args_owned = verify_args(&state_text, "tests/fixtures/native/add_comm_8.cert");
    let mut args: Vec<&str> = args_owned.iter().map(String::as_str).collect();
    args.extend_from_slice(&[
        "--recompute",
        "--presentation",
        "interactive",
        "--format",
        "human",
    ]);

    // Real TTY: animation uses ESC + braille spinner, refresh capped, report
    // and completion transition are produced, terminal line is restored with
    // a newline, and no alternate-screen full-screen UI is entered.
    let run_interactive = pty_run(&args, &[("TEKMERION_TEST_PHASE_DELAY_MS", "30")], 120, 5000);
    assert!(!run_interactive.timed_out, "interactive PTY run timed out");
    assert_eq!(
        run_interactive.code,
        Some(0),
        "pty output: {}",
        String::from_utf8_lossy(&run_interactive.output)
    );
    let text = String::from_utf8_lossy(&run_interactive.output).into_owned();
    assert!(text.contains('\u{1b}'), "interactive TTY must animate");
    assert!(contains_braille(&text), "expected braille spinner: {text}");
    assert!(text.contains("verdict: verified"));
    assert!(text.contains("completion: verified"));
    assert!(text.ends_with('\n'), "terminal line must be restored");
    assert!(!text.contains("\u{1b}[?1049"), "no alternate screen UI");
    assert!(!text.contains("panicked at"));

    // ASCII interactive: ASCII spinner only, no braille.
    let mut ascii_args = args.clone();
    ascii_args.push("--ascii");
    let run_ascii = pty_run(
        &ascii_args,
        &[("TEKMERION_TEST_PHASE_DELAY_MS", "20")],
        120,
        5000,
    );
    assert!(!run_ascii.timed_out);
    assert_eq!(
        run_ascii.code,
        Some(0),
        "pty output: {}",
        String::from_utf8_lossy(&run_ascii.output)
    );
    let ascii_text = String::from_utf8_lossy(&run_ascii.output).into_owned();
    assert!(ascii_text.contains('\u{1b}'));
    assert!(!contains_braille(&ascii_text), "ASCII mode emitted braille");
    assert!(ascii_text.contains("verdict: verified"));

    // Narrow PTY (30 columns via TIOCSWINSZ ioctl, COLUMNS unset): event lines
    // are truncated with an ellipsis and the renderer does not panic.
    let run_narrow = pty_run(&args, &[("TEKMERION_TEST_PHASE_DELAY_MS", "20")], 30, 5000);
    assert!(!run_narrow.timed_out);
    assert_eq!(
        run_narrow.code,
        Some(0),
        "pty output: {}",
        String::from_utf8_lossy(&run_narrow.output)
    );
    let narrow_text = String::from_utf8_lossy(&run_narrow.output).into_owned();
    assert!(
        narrow_text.contains("..."),
        "narrow terminal should truncate long lines: {narrow_text}"
    );

    // Catchable termination: send SIGINT during the run; the verifier must
    // return interrupted (exit 7), restore the terminal line with a newline
    // and leave no child behind.
    let sig_state = temp_dir("pty-signal");
    let sig_state_text = sig_state.to_str().unwrap().to_string();
    let sig_owned = verify_args(&sig_state_text, "tests/fixtures/native/add_comm_8.cert");
    let mut sig_args: Vec<&str> = sig_owned.iter().map(String::as_str).collect();
    sig_args.extend_from_slice(&[
        "--recompute",
        "--presentation",
        "interactive",
        "--format",
        "human",
    ]);
    let mut session = spawn_pty(&sig_args, &[("TEKMERION_TEST_PHASE_DELAY_MS", "120")], 120)
        .expect("spawn signal PTY");
    let runs_dir = sig_state.join("runs");
    let wait_start = Instant::now();
    while wait_start.elapsed() < Duration::from_secs(3) {
        let has_run = fs::read_dir(&runs_dir)
            .map(|mut entries| entries.next().is_some())
            .unwrap_or(false);
        if has_run {
            break;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    std::thread::sleep(Duration::from_millis(80));
    // SAFETY: sending SIGINT to our own child process.
    unsafe {
        libc::kill(session.pid, libc::SIGINT);
    }
    let interrupted = collect_pty(&mut session, 5000);
    assert!(!interrupted.timed_out, "interrupted PTY run did not exit");
    assert_eq!(
        interrupted.code,
        Some(7),
        "pty output: {}",
        String::from_utf8_lossy(&interrupted.output)
    );
    let interrupted_text = String::from_utf8_lossy(&interrupted.output).into_owned();
    assert!(interrupted_text.contains("interrupted"));
    assert!(interrupted_text.ends_with('\n'));
    let _ = fs::remove_dir_all(&sig_state);
    let _ = fs::remove_dir_all(&state);
}

#[test]
fn t11_133_3_concurrent_subprocess_output_is_bounded_deterministic_and_replayable() {
    let mut children = Vec::new();
    let mut states = Vec::new();
    for index in 0..4 {
        let state = temp_dir(&format!("concurrent-{index}"));
        let state_text = state.to_str().unwrap().to_string();
        let child = Command::new(bin())
            .current_dir(repo_root())
            .args([
                "verify",
                "tests/fixtures/native/add_comm_8.cert",
                "--state-dir",
                &state_text,
                "--recompute",
                "--format",
                "ndjson",
                "--quiet",
                "--presentation",
                "detailed",
            ])
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .expect("spawn concurrent verify");
        children.push(child);
        states.push(state);
    }
    let mut signatures = Vec::new();
    let mut captured_events: Option<Vec<Json>> = None;
    let mut captured_journal: Option<String> = None;
    for child in children {
        let output = child.wait_with_output().expect("wait concurrent verify");
        assert_eq!(
            output.status.code(),
            Some(0),
            "stderr: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        assert!(output.stdout.len() < 256 * 1024, "output must stay bounded");
        assert!(!output.stdout.contains(&0x1b));
        assert!(!output.stderr.contains(&0x1b));
        let text = String::from_utf8_lossy(&output.stdout);
        let lines: Vec<&str> = text
            .lines()
            .filter(|line| !line.trim().is_empty())
            .collect();
        assert!(lines.len() >= 5);
        let mut events = Vec::new();
        let mut report = None;
        for (index, line) in lines.iter().enumerate() {
            let doc = parse_json(line);
            if index + 1 == lines.len() {
                assert_eq!(
                    string_field(&doc, "schema"),
                    Some("tekmerion.completion-report/1")
                );
                report = Some(doc);
            } else {
                assert_eq!(
                    string_field(&doc, "schema"),
                    Some("tekmerion.execution-event/1")
                );
                assert_eq!(u64_field(&doc, "sequence"), Some(index as u64));
                validate_schema("schemas/tekmerion.execution-event.v1.json", &doc);
                assert!(doc.get("mathematical_progress").is_some());
                events.push(doc);
            }
        }
        let report = report.expect("completion report");
        validate_schema("schemas/tekmerion.completion-report.v1.json", &report);
        let event_kinds: Vec<String> = events
            .iter()
            .filter_map(|event| string_field(event, "event").map(str::to_string))
            .collect();
        let phases: Vec<String> = events
            .iter()
            .filter_map(|event| string_field(event, "phase").map(str::to_string))
            .collect();
        signatures.push((
            string_field(&report, "verdict").map(str::to_string),
            u64_field(report.get("obligations").unwrap(), "required"),
            u64_field(report.get("obligations").unwrap(), "discharged"),
            event_kinds,
            phases,
        ));
        if captured_events.is_none() {
            captured_events = Some(events);
            captured_journal = report
                .get("evidence_persistence")
                .and_then(|p| p.get("journal_path"))
                .and_then(Json::as_str)
                .map(str::to_string);
        }
    }
    for signature in &signatures {
        assert_eq!(signature, &signatures[0], "concurrent outputs diverge");
    }
    let events_json = captured_events.expect("captured events");
    // Deterministic replay from the recorded journal matches and includes the
    // additive semantic progress fields.
    let journal_path = captured_journal.expect("journal path");
    let journal_text = fs::read_to_string(&journal_path).expect("journal readable");
    let journal_events: Vec<tekmerion::tools::execution_event::ExecutionEvent> = journal_text
        .lines()
        .filter(|line| !line.trim().is_empty())
        .map(|line| {
            tekmerion::tools::execution_event::ExecutionEvent::from_json(&parse_json(line))
                .expect("typed event parse")
        })
        .collect();
    let replay_a = tekmerion::tools::observability::replay_events(&journal_events).unwrap();
    let replay_b = tekmerion::tools::observability::replay_events(&journal_events).unwrap();
    assert_eq!(json::encode(&replay_a), json::encode(&replay_b));
    assert_eq!(
        replay_a.get("event_count").and_then(Json::as_u64),
        Some(events_json.len() as u64)
    );
    assert_eq!(
        replay_a
            .get("completed_phases")
            .and_then(Json::as_array)
            .map(|items| !items.is_empty()),
        Some(true)
    );
    for state in states {
        let _ = fs::remove_dir_all(state);
    }
}

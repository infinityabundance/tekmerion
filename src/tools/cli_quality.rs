//! Frontier CLI quality benchmark, empirical scorecard and measurement
//! harness (T11.133.10). **Not on the verdict path.**
//!
//! Everything here runs offline against the compiled `tekmerion` binary using
//! temporary state directories. It never mutates the repository, invokes
//! Python, or uses a network. Timing values are real host measurements with
//! recorded iteration counts; no value is fabricated.

use std::collections::BTreeMap;
use std::ffi::CStr;
use std::fs::{self, File, OpenOptions};
use std::io::{Read, Write};
use std::os::fd::{AsRawFd, FromRawFd, IntoRawFd};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use crate::tools::diagnostics;
use crate::tools::estimator::{evaluate_heldout, ProfileStore};
use crate::tools::execution_event::{
    BoundedEventQueue, Determinacy, Eta, ExecutionEvent, MathematicalProgress, Progress, Resources,
    EVENT_QUEUE_CAPACITY, EXECUTION_EVENT_SCHEMA_VERSION,
};
use crate::tools::json::{self, Json};
use crate::tools::observability::{
    CompletionReport, HumanRenderer, OutputFormat, Presentation, RefreshLimiter, RenderOptions,
    Renderer, SafeRenderer, Verdict,
};
use crate::tools::proc;
use crate::tools::refcheck;
use crate::tools::schema_validate;
use crate::tools::sha256;
use crate::tools::verify::{execute_verification, RunOutcome, VerifyOptions, TOOL_VERSION};

pub const QUALITY_SCHEMA: &str = "tekmerion.cli-quality/1";
pub const QUALITY_SCHEMA_PATH: &str = "schemas/tekmerion.cli-quality.v1.json";
pub const SCORECARD_SCHEMA: &str = "tekmerion.cli-scorecard/1";
pub const SCORECARD_SCHEMA_PATH: &str = "schemas/tekmerion.cli-scorecard.v1.json";

pub const STARTUP_TARGET_MS: f64 = 20.0;
pub const FIRST_FEEDBACK_TARGET_MS: f64 = 100.0;
pub const REFRESH_MIN_HZ: f64 = 8.0;
pub const REFRESH_MAX_HZ: f64 = 12.0;
pub const OVERHEAD_TARGET_PERCENT: f64 = 1.0;
pub const MIN_CALIBRATION_HOLDOUT_SAMPLES: u64 = 10;
pub const CERT_FIXTURE: &str = "tests/fixtures/native/add_comm_8.cert";
pub const BENCH_FIXTURE: &str = "tests/fixtures/native/sub_add_64.cert";
pub const TASK_FIXTURE: &str = "arm.bignum_add.BIGNUM_ADD_CORRECT";

static TEMP_COUNTER: AtomicU64 = AtomicU64::new(0);
static PTY_ALLOC_LOCK: Mutex<()> = Mutex::new(());

#[derive(Clone, Debug)]
pub struct QualityOptions {
    pub repo_root: PathBuf,
    pub tekmerion_bin: PathBuf,
    pub startup_iterations: u32,
    pub feedback_iterations: u32,
    pub overhead_iterations: u32,
    pub eta_runs: u32,
    pub command_timeout_ms: u64,
}

impl QualityOptions {
    pub fn new(repo_root: impl Into<PathBuf>, tekmerion_bin: impl Into<PathBuf>) -> Self {
        QualityOptions {
            repo_root: repo_root.into(),
            tekmerion_bin: tekmerion_bin.into(),
            startup_iterations: 15,
            feedback_iterations: 5,
            overhead_iterations: 7,
            eta_runs: 6,
            command_timeout_ms: 20_000,
        }
    }

    pub fn fast(repo_root: impl Into<PathBuf>, tekmerion_bin: impl Into<PathBuf>) -> Self {
        QualityOptions {
            repo_root: repo_root.into(),
            tekmerion_bin: tekmerion_bin.into(),
            startup_iterations: 5,
            feedback_iterations: 3,
            overhead_iterations: 3,
            eta_runs: 3,
            command_timeout_ms: 20_000,
        }
    }
}

// ---------------------------------------------------------------------------
// Small JSON / measurement helpers
// ---------------------------------------------------------------------------

fn js(text: &str) -> Json {
    Json::Str(text.to_string())
}

fn jb(value: bool) -> Json {
    Json::Bool(value)
}

fn jn(value: f64) -> Json {
    Json::Num(value)
}

fn opt_str(value: Option<&str>) -> Json {
    value.map(js).unwrap_or(Json::Null)
}

fn opt_f64(value: Option<f64>) -> Json {
    value.map(jn).unwrap_or(Json::Null)
}

fn opt_u64(value: Option<u64>) -> Json {
    value.map(|v| jn(v as f64)).unwrap_or(Json::Null)
}

fn round3(value: f64) -> f64 {
    (value * 1000.0).round() / 1000.0
}

fn round4(value: f64) -> f64 {
    (value * 10000.0).round() / 10000.0
}

fn round2(value: f64) -> f64 {
    (value * 100.0).round() / 100.0
}

fn check(id: &str, passed: bool, detail: &str) -> Json {
    Json::object([
        ("id", js(id)),
        ("passed", jb(passed)),
        ("detail", js(detail)),
    ])
}

fn checks_json(checks: &[Json]) -> (Json, u64, u64, bool) {
    let total = checks.len() as u64;
    let passed = checks
        .iter()
        .filter(|item| item.get("passed").and_then(Json::as_bool) == Some(true))
        .count() as u64;
    let arr = Json::Arr(checks.to_vec());
    let all = total > 0 && passed == total;
    (arr, passed, total, all)
}

fn check_passed(section: &Json, id: &str) -> Option<bool> {
    section
        .get("checks")
        .and_then(Json::as_array)?
        .iter()
        .find(|item| item.get("id").and_then(Json::as_str) == Some(id))?
        .get("passed")
        .and_then(Json::as_bool)
}

fn checks_ratio(section: &Json) -> Option<f64> {
    let checks = section.get("checks").and_then(Json::as_array)?;
    if checks.is_empty() {
        return None;
    }
    let passed = checks
        .iter()
        .filter(|item| item.get("passed").and_then(Json::as_bool) == Some(true))
        .count();
    Some(passed as f64 / checks.len() as f64)
}

fn summarize_samples(values: &[f64]) -> (f64, f64, f64, f64, f64) {
    if values.is_empty() {
        return (0.0, 0.0, 0.0, 0.0, 0.0);
    }
    let mut sorted = values.to_vec();
    sorted.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let n = sorted.len();
    let mean = sorted.iter().sum::<f64>() / n as f64;
    let median = if n % 2 == 1 {
        sorted[n / 2]
    } else {
        (sorted[n / 2 - 1] + sorted[n / 2]) / 2.0
    };
    let p95_idx = (((n - 1) as f64) * 0.95).round() as usize;
    let p95 = sorted[p95_idx.min(n - 1)];
    (mean, median, sorted[0], sorted[n - 1], p95)
}

fn stats_json(values: &[f64]) -> Json {
    let (mean, median, min, max, p95) = summarize_samples(values);
    Json::object([
        ("iterations", jn(values.len() as f64)),
        ("mean_ms", jn(round3(mean))),
        ("median_ms", jn(round3(median))),
        ("min_ms", jn(round3(min))),
        ("max_ms", jn(round3(max))),
        ("p95_ms", jn(round3(p95))),
    ])
}

fn strings(items: &[&str]) -> Vec<String> {
    items.iter().map(|item| (*item).to_string()).collect()
}

struct WorkDir {
    root: PathBuf,
}

impl WorkDir {
    fn new(label: &str) -> Result<Self, String> {
        let serial = TEMP_COUNTER.fetch_add(1, Ordering::Relaxed);
        let root = std::env::temp_dir().join(format!(
            "tekmerion-cli-quality-{label}-{}-{}-{}",
            std::process::id(),
            crate::tools::execution_event::now_unix_ms(),
            serial
        ));
        fs::create_dir_all(&root)
            .map_err(|error| format!("cannot create temp dir {}: {error}", root.display()))?;
        Ok(WorkDir { root })
    }

    fn path(&self, name: &str) -> PathBuf {
        self.root.join(name)
    }
}

impl Drop for WorkDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
}

fn configure_child(command: &mut Command, env: &[(&str, &str)]) {
    let repo = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    command.current_dir(repo);
    for key in [
        "CI",
        "NO_COLOR",
        "TEKMERION_ASCII",
        "TEKMERION_REDUCED_MOTION",
        "COLUMNS",
        "TERM",
        "TEKMERION_STATE_DIR",
        "TEKMERION_CONFIG",
        "TEKMERION_PROFILE",
        "TEKMERION_TEST_PHASE_DELAY_MS",
        "TEKMERION_FAULT",
        "GITHUB_ACTIONS",
        "GITLAB_CI",
        "BUILDKITE",
        "TEAMCITY_VERSION",
    ] {
        command.env_remove(key);
    }
    command.env("TERM", "xterm-256color");
    for (key, value) in env {
        command.env(key, value);
    }
}

fn configure_child_in(command: &mut Command, cwd: &Path, env: &[(&str, &str)]) {
    configure_child(command, env);
    command.current_dir(cwd);
}

struct ChildOutput {
    code: Option<i32>,
    stdout: Vec<u8>,
    stderr: Vec<u8>,
    timed_out: bool,
    elapsed_ms: f64,
}

impl ChildOutput {
    fn stdout_text(&self) -> String {
        String::from_utf8_lossy(&self.stdout).into_owned()
    }

    fn stderr_text(&self) -> String {
        String::from_utf8_lossy(&self.stderr).into_owned()
    }
}

fn run_bounded(
    repo: &Path,
    bin: &Path,
    args: &[String],
    env: &[(&str, &str)],
    timeout_ms: u64,
) -> Result<ChildOutput, String> {
    let mut command = Command::new(bin);
    configure_child_in(&mut command, repo, env);
    command
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let start = Instant::now();
    let mut child = command
        .spawn()
        .map_err(|error| format!("spawn {} {:?}: {error}", bin.display(), args))?;
    let mut stdout = child.stdout.take().ok_or("missing stdout pipe")?;
    let mut stderr = child.stderr.take().ok_or("missing stderr pipe")?;
    let out_handle = thread::spawn(move || {
        let mut buffer = Vec::new();
        let _ = stdout.read_to_end(&mut buffer);
        buffer
    });
    let err_handle = thread::spawn(move || {
        let mut buffer = Vec::new();
        let _ = stderr.read_to_end(&mut buffer);
        buffer
    });
    let deadline = Instant::now() + Duration::from_millis(timeout_ms.max(1));
    let mut timed_out = false;
    let status = loop {
        match child
            .try_wait()
            .map_err(|error| format!("wait for {}: {error}", bin.display()))?
        {
            Some(status) => break Some(status),
            None => {
                if Instant::now() >= deadline {
                    let _ = child.kill();
                    let _ = child.wait();
                    timed_out = true;
                    break None;
                }
                thread::sleep(Duration::from_millis(2));
            }
        }
    };
    let stdout = out_handle.join().unwrap_or_default();
    let stderr = err_handle.join().unwrap_or_default();
    Ok(ChildOutput {
        code: status.and_then(|s| s.code()),
        stdout,
        stderr,
        timed_out,
        elapsed_ms: start.elapsed().as_secs_f64() * 1000.0,
    })
}

fn parse_json_text(text: &str) -> Result<Json, String> {
    json::parse(text.trim().as_bytes())
}

fn parse_ndjson(text: &str) -> Result<Vec<Json>, String> {
    let mut docs = Vec::new();
    for (index, line) in text.lines().filter(|l| !l.trim().is_empty()).enumerate() {
        let doc = parse_json_text(line)
            .map_err(|error| format!("NDJSON line {} is invalid JSON: {error}", index + 1))?;
        docs.push(doc);
    }
    Ok(docs)
}

fn validate_schema(repo: &Path, relative: &str, doc: &Json) -> Vec<String> {
    schema_validate::validate_file(&repo.join(relative), doc)
        .err()
        .unwrap_or_default()
}

fn sha256_file(path: &Path) -> Result<String, String> {
    let bytes =
        fs::read(path).map_err(|error| format!("cannot read {}: {error}", path.display()))?;
    Ok(sha256::hex(&bytes))
}

fn dir_size_and_files(root: &Path) -> (u64, Vec<(String, u64)>) {
    let mut total = 0u64;
    let mut files = Vec::new();
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        let Ok(entries) = fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            let Ok(meta) = fs::symlink_metadata(&path) else {
                continue;
            };
            if meta.is_dir() {
                stack.push(path);
            } else if meta.is_file() {
                let size = meta.len();
                total += size;
                let relative = path
                    .strip_prefix(root)
                    .map(|p| p.to_string_lossy().into_owned())
                    .unwrap_or_else(|_| path.to_string_lossy().into_owned());
                files.push((relative, size));
            }
        }
    }
    files.sort_by(|a, b| a.0.cmp(&b.0));
    (total, files)
}

fn target_profile(bin: &Path) -> &'static str {
    let text = bin.to_string_lossy();
    if text.contains("/release/") {
        "release"
    } else if text.contains("/debug/") {
        "debug"
    } else if cfg!(debug_assertions) {
        "debug"
    } else {
        "release"
    }
}

// ---------------------------------------------------------------------------
// Synthetic fixtures for in-process renderer checks
// ---------------------------------------------------------------------------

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

fn fixture_event(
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
        schema_version: EXECUTION_EVENT_SCHEMA_VERSION,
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

fn fixture_report() -> CompletionReport {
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
        ("path", js("fixture.cert")),
        ("role", js("target")),
        ("exists", jb(true)),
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

fn render_options(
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
        theme: crate::tools::observability::Theme::Default,
        fixed_width: true,
    }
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

fn render_with(
    opts: RenderOptions,
    events: &[ExecutionEvent],
    report: &CompletionReport,
) -> Result<(String, String, u64, u64), String> {
    let out = Arc::new(Mutex::new(Vec::new()));
    let err = Arc::new(Mutex::new(Vec::new()));
    let mut renderer = HumanRenderer::with_writers(
        opts,
        Box::new(Capture(out.clone())),
        Box::new(Capture(err.clone())),
    );
    for event in events {
        renderer.on_event(event)?;
    }
    renderer.on_report(report)?;
    let attempts = renderer.refresh_attempts();
    drop(renderer);
    let stdout = String::from_utf8_lossy(&out.lock().unwrap()).into_owned();
    let stderr = String::from_utf8_lossy(&err.lock().unwrap()).into_owned();
    Ok((stdout, stderr, attempts.0, attempts.1))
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

fn contains_braille(text: &str) -> bool {
    text.chars()
        .any(|ch| ('\u{2800}'..='\u{28ff}').contains(&ch))
}

fn escape_count(bytes: &[u8]) -> u64 {
    bytes.iter().filter(|byte| **byte == 0x1b).count() as u64
}

fn non_ascii_count(text: &str) -> u64 {
    text.chars().filter(|ch| (*ch as u32) > 127).count() as u64
}

fn max_line_chars(text: &str) -> usize {
    text.lines()
        .map(|line| line.chars().count())
        .max()
        .unwrap_or(0)
}

// ---------------------------------------------------------------------------
// Environment, startup, first feedback, refresh, overhead, telemetry
// ---------------------------------------------------------------------------

pub fn measure_environment(repo: &Path, bin: &Path) -> Result<Json, String> {
    let meta = fs::metadata(bin)
        .map_err(|error| format!("cannot stat binary {}: {error}", bin.display()))?;
    let available_memory_bytes = proc::system_memory().available_bytes;
    let parallelism = thread::available_parallelism()
        .ok()
        .map(|value| value.get());
    let binary_sha = sha256_file(bin)?;
    let repo_note = repo.to_string_lossy().into_owned();
    Ok(Json::object([
        ("os", js(std::env::consts::OS)),
        ("arch", js(std::env::consts::ARCH)),
        ("target_profile", js(target_profile(bin))),
        ("tool_version", js(TOOL_VERSION)),
        ("binary_bytes", jn(meta.len() as f64)),
        ("binary_sha256", js(&binary_sha)),
        ("binary_path", js(&bin.to_string_lossy())),
        ("repo_root", js(&repo_note)),
        ("available_memory_bytes", opt_u64(available_memory_bytes)),
        (
            "available_parallelism",
            opt_u64(parallelism.map(|value| value as u64)),
        ),
    ]))
}

pub fn measure_startup_checks(repo: &Path, bin: &Path, iterations: u32) -> Result<Json, String> {
    let iterations = iterations.max(1);
    // Warm up the binary and the page cache without recording samples.
    for _ in 0..2 {
        let status = Command::new(bin)
            .current_dir(repo)
            .arg("--version")
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .map_err(|error| format!("startup --version warmup failed: {error}"))?;
        if !status.success() {
            return Err(format!("startup --version warmup exited with {status}"));
        }
    }
    let version_output = run_bounded(repo, bin, &strings(&["--version"]), &[], 5000)?
        .stdout_text()
        .trim()
        .to_string();
    let mut samples = Vec::new();
    for _ in 0..iterations {
        let start = Instant::now();
        let status = Command::new(bin)
            .current_dir(repo)
            .arg("--version")
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .map_err(|error| format!("startup --version failed: {error}"))?;
        let elapsed_ms = start.elapsed().as_secs_f64() * 1000.0;
        if !status.success() {
            return Err(format!("startup --version exited with {status}"));
        }
        samples.push(elapsed_ms);
    }
    let (mean, median, min, max, p95) = summarize_samples(&samples);
    let meets_target = median < STARTUP_TARGET_MS;
    let checks = vec![
        check(
            "version_command_ok",
            version_output.contains("tekmerion") && !version_output.is_empty(),
            &format!("version output: {version_output}"),
        ),
        check(
            "startup_median_measured",
            samples.len() == iterations as usize && median.is_finite() && median >= 0.0,
            &format!("median_ms={:.3} iterations={}", median, samples.len()),
        ),
        check(
            "startup_target_20ms",
            meets_target,
            &format!(
                "median_ms={:.3} target_ms={:.3} comparison=median_ms < target_ms",
                median, STARTUP_TARGET_MS
            ),
        ),
    ];
    let (checks_arr, passed, total, all_passed) = checks_json(&checks);
    Ok(Json::object([
        ("command", js("tekmerion --version")),
        ("iterations", jn(iterations as f64)),
        ("warmup_iterations", jn(2.0)),
        (
            "samples_ms",
            Json::Arr(samples.iter().map(|v| jn(round3(*v))).collect()),
        ),
        ("mean_ms", jn(round3(mean))),
        ("median_ms", jn(round3(median))),
        ("min_ms", jn(round3(min))),
        ("max_ms", jn(round3(max))),
        ("p95_ms", jn(round3(p95))),
        ("target_ms", jn(STARTUP_TARGET_MS)),
        ("comparison", js("median_ms < target_ms")),
        ("meets_target", jb(meets_target)),
        ("version_output", js(&version_output)),
        ("target_profile", js(target_profile(bin))),
        ("checks", checks_arr),
        ("checks_passed", jn(passed as f64)),
        ("checks_total", jn(total as f64)),
        ("all_passed", jb(all_passed)),
    ]))
}

pub fn measure_first_feedback_checks(
    repo: &Path,
    bin: &Path,
    iterations: u32,
) -> Result<Json, String> {
    let iterations = iterations.max(1);
    let work = WorkDir::new("first-feedback")?;
    let delay_ms = 40u64;
    let mut samples = Vec::new();
    let mut first_text = String::new();
    let mut all_had_activity = true;
    for index in 0..iterations {
        let state = work.path(&format!("state-{index}"));
        fs::create_dir_all(&state).map_err(|error| error.to_string())?;
        let delay = delay_ms.to_string();
        let mut args = vec![
            "verify".to_string(),
            CERT_FIXTURE.to_string(),
            "--state-dir".to_string(),
            state.to_string_lossy().into_owned(),
            "--recompute".to_string(),
            "--format".to_string(),
            "human".to_string(),
            "--presentation".to_string(),
            "compact".to_string(),
        ];
        let mut command = Command::new(bin);
        configure_child_in(
            &mut command,
            repo,
            &[("TEKMERION_TEST_PHASE_DELAY_MS", &delay)],
        );
        command
            .args(&args)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        let start = Instant::now();
        let mut child = command
            .spawn()
            .map_err(|error| format!("spawn first-feedback child: {error}"))?;
        let mut stderr = child.stderr.take().ok_or("missing stderr")?;
        let (tx, rx) = mpsc::channel();
        let handle = thread::spawn(move || {
            let mut buf = [0u8; 4096];
            let count = stderr.read(&mut buf).unwrap_or(0);
            let _ = tx.send((count, buf));
        });
        let (count, buf) = match rx.recv_timeout(Duration::from_millis(5000)) {
            Ok(value) => value,
            Err(_) => {
                let _ = child.kill();
                let _ = child.wait();
                let _ = handle.join();
                return Err("first activity feedback timed out waiting for stderr".to_string());
            }
        };
        let elapsed_ms = start.elapsed().as_secs_f64() * 1000.0;
        let _ = child.kill();
        let _ = child.wait();
        let _ = handle.join();
        if count == 0 {
            return Err("first-feedback child produced no stderr activity".to_string());
        }
        let chunk = String::from_utf8_lossy(&buf[..count]).into_owned();
        let line = chunk.lines().next().unwrap_or("").trim().to_string();
        let activity = line.contains("phase=")
            || line.contains("progress=")
            || line.contains("math[")
            || line.contains("run_id=");
        all_had_activity &= activity;
        if index == 0 {
            first_text = line.chars().take(220).collect();
        }
        samples.push(elapsed_ms);
        args.clear();
    }
    let (mean, median, min, max, p95) = summarize_samples(&samples);
    let observed_activity = all_had_activity && !first_text.is_empty();
    let meets_target = median < FIRST_FEEDBACK_TARGET_MS && observed_activity;
    let checks = vec![
        check(
            "activity_feedback_observed",
            observed_activity,
            &format!("first_stderr_line={first_text:?}"),
        ),
        check(
            "first_feedback_median_measured",
            samples.len() == iterations as usize && median.is_finite() && median >= 0.0,
            &format!("median_ms={:.3} iterations={}", median, samples.len()),
        ),
        check(
            "first_feedback_target_100ms",
            meets_target,
            &format!(
                "median_ms={:.3} target_ms={:.3} comparison=median_ms < target_ms && activity observed",
                median, FIRST_FEEDBACK_TARGET_MS
            ),
        ),
    ];
    let (checks_arr, passed, total, all_passed) = checks_json(&checks);
    Ok(Json::object([
        (
            "command",
            js("tekmerion verify tests/fixtures/native/add_comm_8.cert --recompute --format human --presentation compact"),
        ),
        ("fixture", js(CERT_FIXTURE)),
        ("injected_delay_ms", jn(delay_ms as f64)),
        ("iterations", jn(iterations as f64)),
        ("samples_ms", Json::Arr(samples.iter().map(|v| jn(round3(*v))).collect())),
        ("mean_ms", jn(round3(mean))),
        ("median_ms", jn(round3(median))),
        ("min_ms", jn(round3(min))),
        ("max_ms", jn(round3(max))),
        ("p95_ms", jn(round3(p95))),
        ("target_ms", jn(FIRST_FEEDBACK_TARGET_MS)),
        ("comparison", js("median_ms < target_ms && observed activity")),
        ("first_feedback_text", js(&first_text)),
        ("observed_activity", jb(observed_activity)),
        ("meets_target", jb(meets_target)),
        ("checks", checks_arr),
        ("checks_passed", jn(passed as f64)),
        ("checks_total", jn(total as f64)),
        ("all_passed", jb(all_passed)),
    ]))
}

pub fn measure_refresh_checks() -> Result<Json, String> {
    let window_ms = 1000.0;
    let mut limiter = RefreshLimiter::new(REFRESH_MAX_HZ);
    let mut allowed = 0u64;
    for tick in 0..=window_ms as u64 {
        if limiter.allow_at(tick as f64) {
            allowed += 1;
        }
    }
    let limiter_hz = allowed as f64 * 1000.0 / window_ms;
    let limiter_ok = limiter_hz >= REFRESH_MIN_HZ && limiter_hz <= REFRESH_MAX_HZ + 1e-6;

    let math = fixture_math(
        "refresh fixture",
        "measure interactive refresh cadence",
        Some("fixture progress"),
    );
    let mut events = Vec::new();
    for step in 0..=200u64 {
        events.push(fixture_event(
            step,
            "phase.completed",
            "load_semantics",
            Some(step.min(9)),
            Some(9),
            step as f64 * 10.0,
            Some(1024 * 1024 + step * 1024),
            math.clone(),
        ));
    }
    let opts = render_options(Presentation::Interactive, true, false, 120);
    let (_, _, updates, suppressed) = render_with(opts, &events, &fixture_report())?;
    let render_span_ms = 2000.0;
    let renderer_hz = updates as f64 / (render_span_ms / 1000.0);
    let renderer_ok = renderer_hz >= REFRESH_MIN_HZ && renderer_hz <= REFRESH_MAX_HZ + 1e-6;
    let max_hz = limiter_hz.max(renderer_hz);
    let cap_enforced = max_hz <= REFRESH_MAX_HZ + 1e-6;
    let meets_target = limiter_ok && renderer_ok;
    let checks = vec![
        check(
            "refresh_cap_at_most_12hz",
            cap_enforced,
            &format!(
                "limiter_hz={:.3} renderer_hz={:.3} cap_hz={:.3}",
                limiter_hz, renderer_hz, REFRESH_MAX_HZ
            ),
        ),
        check(
            "refresh_in_8_to_12hz_band",
            meets_target,
            &format!(
                "limiter_hz={:.3} renderer_hz={:.3} target=[{:.1},{:.1}]",
                limiter_hz, renderer_hz, REFRESH_MIN_HZ, REFRESH_MAX_HZ
            ),
        ),
    ];
    let (checks_arr, passed, total, all_passed) = checks_json(&checks);
    Ok(Json::object([
        (
            "mechanism",
            js("RefreshLimiter::new(12.0) and HumanRenderer interactive refresh_attempts over deterministic elapsed_ms events"),
        ),
        (
            "limiter",
            Json::object([
                ("window_ms", jn(window_ms)),
                ("min_interval_ms", jn(round3(limiter.min_interval_ms()))),
                ("updates", jn(allowed as f64)),
                ("suppressed", jn(limiter.suppressed as f64)),
                ("observed_hz", jn(round3(limiter_hz))),
                ("meets_target", jb(limiter_ok)),
            ]),
        ),
        (
            "renderer",
            Json::object([
                ("events", jn(events.len() as f64)),
                ("span_ms", jn(render_span_ms)),
                ("updates", jn(updates as f64)),
                ("suppressed", jn(suppressed as f64)),
                ("observed_hz", jn(round3(renderer_hz))),
                ("meets_target", jb(renderer_ok)),
            ]),
        ),
        ("observed_hz", jn(round3(renderer_hz))),
        ("limiter_observed_hz", jn(round3(limiter_hz))),
        ("min_target_hz", jn(REFRESH_MIN_HZ)),
        ("max_target_hz", jn(REFRESH_MAX_HZ)),
        ("cap_hz", jn(REFRESH_MAX_HZ)),
        ("cap_enforced", jb(cap_enforced)),
        ("meets_target", jb(meets_target)),
        ("checks", checks_arr),
        ("checks_passed", jn(passed as f64)),
        ("checks_total", jn(total as f64)),
        ("all_passed", jb(all_passed)),
    ]))
}

pub fn measure_overhead_checks(repo: &Path, bin: &Path, iterations: u32) -> Result<Json, String> {
    let iterations = iterations.max(1);
    let work = WorkDir::new("overhead")?;
    let state = work.path("state");
    fs::create_dir_all(&state).map_err(|error| error.to_string())?;
    let args = vec![
        "bench".to_string(),
        "--iterations".to_string(),
        iterations.to_string(),
        "--format".to_string(),
        "json".to_string(),
        "--state-dir".to_string(),
        state.to_string_lossy().into_owned(),
    ];
    let output = run_bounded(repo, bin, &args, &[], 60_000)?;
    if output.timed_out {
        return Err("bench command timed out".to_string());
    }
    if output.code != Some(0) {
        return Err(format!(
            "bench command exited with {:?}: {}",
            output.code,
            output.stderr_text()
        ));
    }
    let doc = parse_json_text(&output.stdout_text())?;
    let mean = doc.get("overhead_mean_percent").and_then(Json::as_f64);
    let median = doc.get("overhead_median_percent").and_then(Json::as_f64);
    let measured_iterations = doc
        .get("iterations")
        .and_then(Json::as_u64)
        .unwrap_or(iterations as u64);
    let meets_target = mean
        .map(|value| value < OVERHEAD_TARGET_PERCENT)
        .unwrap_or(false);
    let available = mean.is_some() && doc.get("instrumented").is_some();
    let checks = vec![
        check(
            "overhead_measured",
            available && measured_iterations >= 1,
            &format!(
                "iterations={} mean_percent={:?} median_percent={:?}",
                measured_iterations, mean, median
            ),
        ),
        check(
            "overhead_target_below_1_percent",
            meets_target,
            &format!(
                "overhead_mean_percent={:?} target_percent={:.3}",
                mean, OVERHEAD_TARGET_PERCENT
            ),
        ),
    ];
    let (checks_arr, passed, total, all_passed) = checks_json(&checks);
    Ok(Json::object([
        (
            "command",
            js("tekmerion bench --format json --state-dir <temp>"),
        ),
        ("fixture", js(BENCH_FIXTURE)),
        ("available", jb(available)),
        ("iterations", jn(measured_iterations as f64)),
        ("overhead_mean_percent", opt_f64(mean)),
        ("overhead_median_percent", opt_f64(median)),
        ("target_percent", jn(OVERHEAD_TARGET_PERCENT)),
        ("comparison", js("overhead_mean_percent < target_percent")),
        ("meets_target", jb(meets_target)),
        ("benchmark", doc),
        ("checks", checks_arr),
        ("checks_passed", jn(passed as f64)),
        ("checks_total", jn(total as f64)),
        ("all_passed", jb(all_passed)),
    ]))
}

pub fn measure_telemetry_memory_checks(repo: &Path, bin: &Path) -> Result<Json, String> {
    let work = WorkDir::new("telemetry")?;
    let state = work.path("state");
    fs::create_dir_all(&state).map_err(|error| error.to_string())?;
    let args = vec![
        "verify".to_string(),
        CERT_FIXTURE.to_string(),
        "--state-dir".to_string(),
        state.to_string_lossy().into_owned(),
        "--recompute".to_string(),
        "--format".to_string(),
        "json".to_string(),
        "--quiet".to_string(),
    ];
    let output = run_bounded(repo, bin, &args, &[], 20_000)?;
    if output.timed_out || output.code != Some(0) {
        return Err(format!(
            "representative verify failed: code={:?} stderr={}",
            output.code,
            output.stderr_text()
        ));
    }
    let report = parse_json_text(&output.stdout_text())?;
    let telemetry = report.get("telemetry").cloned().unwrap_or(Json::Null);
    let queue_capacity = telemetry.get("event_queue_capacity").and_then(Json::as_u64);
    let queue_dropped = telemetry.get("event_queue_dropped").and_then(Json::as_u64);
    let journal_events = telemetry.get("journal_events").and_then(Json::as_u64);
    let journal_path = report
        .get("evidence_persistence")
        .and_then(|p| p.get("journal_path"))
        .and_then(Json::as_str)
        .unwrap_or("");
    let journal_bytes = if journal_path.is_empty() {
        0
    } else {
        fs::metadata(journal_path).map(|m| m.len()).unwrap_or(0)
    };
    let journal_lines = if journal_path.is_empty() {
        0
    } else {
        fs::read_to_string(journal_path)
            .map(|text| text.lines().filter(|l| !l.trim().is_empty()).count() as u64)
            .unwrap_or(0)
    };
    let (state_dir_bytes, files) = dir_size_and_files(&state);
    let profiles_path = state.join("profiles.json");
    let profiles_bytes = fs::metadata(&profiles_path).map(|m| m.len()).unwrap_or(0);
    let profiles_schema_valid = if profiles_path.exists() {
        fs::read(&profiles_path)
            .ok()
            .and_then(|bytes| json::parse(&bytes).ok())
            .map(|doc| {
                validate_schema(repo, "schemas/tekmerion.run-profile.v1.json", &doc).is_empty()
            })
            .unwrap_or(false)
    } else {
        false
    };

    let mut queue = BoundedEventQueue::new(EVENT_QUEUE_CAPACITY);
    let math = MathematicalProgress::unavailable("queue fixture", "queue fixture");
    let synthetic_total = EVENT_QUEUE_CAPACITY + 50;
    for sequence in 0..synthetic_total as u64 {
        queue.push(fixture_event(
            sequence,
            "progress",
            "load_semantics",
            Some(1),
            Some(9),
            sequence as f64,
            Some(1024),
            math.clone(),
        ));
    }
    let synthetic_retained = queue.len();
    let synthetic_dropped = queue.dropped;
    let expected_dropped = (synthetic_total - EVENT_QUEUE_CAPACITY) as u64;
    let synthetic_bounded =
        synthetic_retained == EVENT_QUEUE_CAPACITY && synthetic_dropped == expected_dropped;

    let journal_bounded =
        journal_bytes < 1_048_576 && journal_lines == journal_events.unwrap_or(journal_lines);
    let state_bounded = state_dir_bytes < 4_194_304;
    let queue_bounded = queue_capacity
        .map(|capacity| capacity <= EVENT_QUEUE_CAPACITY as u64 && capacity > 0)
        .unwrap_or(false)
        && queue_dropped == Some(0);
    let bounded = synthetic_bounded && journal_bounded && state_bounded && queue_bounded;
    let checks = vec![
        check(
            "bounded_event_queue_overflow",
            synthetic_bounded,
            &format!(
                "capacity={} pushed={} retained={} dropped={}",
                EVENT_QUEUE_CAPACITY, synthetic_total, synthetic_retained, synthetic_dropped
            ),
        ),
        check(
            "representative_run_queue_bounded",
            queue_bounded,
            &format!(
                "event_queue_capacity={:?} event_queue_dropped={:?}",
                queue_capacity, queue_dropped
            ),
        ),
        check(
            "journal_and_state_bounded",
            journal_bounded && state_bounded,
            &format!(
                "journal_bytes={} journal_lines={} state_dir_bytes={} profiles_bytes={}",
                journal_bytes, journal_lines, state_dir_bytes, profiles_bytes
            ),
        ),
        check(
            "profiles_schema_valid",
            profiles_schema_valid,
            &format!(
                "profiles_path={} bytes={}",
                profiles_path.display(),
                profiles_bytes
            ),
        ),
    ];
    let (checks_arr, passed, total, all_passed) = checks_json(&checks);
    let files_json = Json::Arr(
        files
            .iter()
            .map(|(path, bytes)| Json::object([("path", js(path)), ("bytes", jn(*bytes as f64))]))
            .collect(),
    );
    Ok(Json::object([
        ("bounded", jb(bounded)),
        (
            "limits",
            Json::object([
                ("event_queue_capacity", jn(EVENT_QUEUE_CAPACITY as f64)),
                ("journal_bytes_max", jn(1_048_576.0)),
                ("state_dir_bytes_max", jn(4_194_304.0)),
            ]),
        ),
        (
            "synthetic_queue",
            Json::object([
                ("pushes", jn(synthetic_total as f64)),
                ("capacity", jn(EVENT_QUEUE_CAPACITY as f64)),
                ("retained", jn(synthetic_retained as f64)),
                ("dropped", jn(synthetic_dropped as f64)),
                ("expected_dropped", jn(expected_dropped as f64)),
                ("bounded", jb(synthetic_bounded)),
            ]),
        ),
        (
            "representative_run",
            Json::object([
                ("fixture", js(CERT_FIXTURE)),
                ("event_queue_capacity", opt_u64(queue_capacity)),
                ("event_queue_dropped", opt_u64(queue_dropped)),
                ("journal_events", opt_u64(journal_events)),
                ("journal_lines", jn(journal_lines as f64)),
                ("journal_bytes", jn(journal_bytes as f64)),
                ("profiles_bytes", jn(profiles_bytes as f64)),
                ("profiles_schema_valid", jb(profiles_schema_valid)),
            ]),
        ),
        ("state_dir_bytes", jn(state_dir_bytes as f64)),
        ("files", files_json),
        ("checks", checks_arr),
        ("checks_passed", jn(passed as f64)),
        ("checks_total", jn(total as f64)),
        ("all_passed", jb(all_passed)),
    ]))
}

// ---------------------------------------------------------------------------
// Libc PTY harness (bounded, no new dependency)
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
    elapsed_ms: f64,
}

fn spawn_pty(
    repo: &Path,
    bin: &Path,
    args: &[String],
    env: &[(&str, &str)],
    columns: u16,
) -> Result<PtySession, String> {
    let _guard = PTY_ALLOC_LOCK
        .lock()
        .map_err(|_| "PTY allocation lock poisoned".to_string())?;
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
    // SAFETY: ptsname returns a static string valid until the next call; the
    // allocation mutex is held while copying it and opening the slave.
    let slave_path = unsafe {
        let ptr = libc::ptsname(master_fd);
        if ptr.is_null() {
            libc::close(master_fd);
            return Err("ptsname failed".to_string());
        }
        CStr::from_ptr(ptr).to_string_lossy().into_owned()
    };
    let master = unsafe { File::from_raw_fd(master_fd) };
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
    let mut command = Command::new(bin);
    configure_child_in(&mut command, repo, env);
    command
        .args(args)
        .stdin(Stdio::from(stdin))
        .stdout(Stdio::from(stdout))
        .stderr(Stdio::from(stderr));
    let child = command
        .spawn()
        .map_err(|error| format!("spawn pty child: {error}"))?;
    let pid = child.id() as i32;
    drop(command);
    drop(_guard);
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
    let start = Instant::now();
    let deadline = start + Duration::from_millis(timeout_ms.max(1));
    let mut output = Vec::new();
    match poll_pty_output(session, &mut output, deadline) {
        Some(code) => PtyRun {
            code,
            output,
            timed_out: false,
            elapsed_ms: start.elapsed().as_secs_f64() * 1000.0,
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
                elapsed_ms: start.elapsed().as_secs_f64() * 1000.0,
            }
        }
    }
}

fn pty_run(
    repo: &Path,
    bin: &Path,
    args: &[String],
    env: &[(&str, &str)],
    columns: u16,
    timeout_ms: u64,
) -> Result<PtyRun, String> {
    let mut session = spawn_pty(repo, bin, args, env, columns)?;
    Ok(collect_pty(&mut session, timeout_ms))
}

fn pty_signal_case(
    repo: &Path,
    bin: &Path,
    work: &WorkDir,
    name: &str,
    signal: i32,
) -> Result<Json, String> {
    let state = work.path(&format!("{name}-state"));
    fs::create_dir_all(&state).map_err(|error| error.to_string())?;
    let args = vec![
        "verify".to_string(),
        CERT_FIXTURE.to_string(),
        "--state-dir".to_string(),
        state.to_string_lossy().into_owned(),
        "--recompute".to_string(),
        "--presentation".to_string(),
        "interactive".to_string(),
        "--format".to_string(),
        "human".to_string(),
    ];
    let mut session = spawn_pty(
        repo,
        bin,
        &args,
        &[("TEKMERION_TEST_PHASE_DELAY_MS", "150")],
        120,
    )?;
    let runs_dir = state.join("runs");
    let wait_start = Instant::now();
    while wait_start.elapsed() < Duration::from_secs(3) {
        if fs::read_dir(&runs_dir)
            .map(|mut entries| entries.next().is_some())
            .unwrap_or(false)
        {
            break;
        }
        thread::sleep(Duration::from_millis(10));
    }
    thread::sleep(Duration::from_millis(60));
    // SAFETY: sending a signal to our own child process.
    unsafe {
        libc::kill(session.pid, signal);
    }
    let pid = session.pid;
    let run = collect_pty(&mut session, 5000);
    let text = String::from_utf8_lossy(&run.output).into_owned();
    let no_orphan = !Path::new("/proc").join(pid.to_string()).exists();
    let checks = vec![
        check(
            "signal_exit_7_interrupted",
            !run.timed_out && run.code == Some(7),
            &format!("code={:?} timed_out={}", run.code, run.timed_out),
        ),
        check(
            "signal_output_reports_interrupted",
            text.contains("interrupted"),
            &format!("contains interrupted={}", text.contains("interrupted")),
        ),
        check(
            "terminal_line_restored_on_signal",
            text.ends_with('\n'),
            &format!("ends_with_newline={}", text.ends_with('\n')),
        ),
        check(
            "no_panic_and_no_alternate_screen_on_signal",
            !text.contains("panicked at") && !text.contains("\u{1b}[?1049"),
            &format!(
                "panic={} alternate_screen={}",
                text.contains("panicked at"),
                text.contains("\u{1b}[?1049")
            ),
        ),
        check(
            "no_orphan_after_signal",
            no_orphan,
            &format!("pid={pid} process_gone={no_orphan}"),
        ),
    ];
    let (checks_arr, passed, total, all_passed) = checks_json(&checks);
    Ok(Json::object([
        ("signal", js(name)),
        (
            "exit_code",
            run.code.map(|c| jn(c as f64)).unwrap_or(Json::Null),
        ),
        ("timed_out", jb(run.timed_out)),
        ("elapsed_ms", jn(round3(run.elapsed_ms))),
        ("output_bytes", jn(run.output.len() as f64)),
        ("terminal_line_restored", jb(text.ends_with('\n'))),
        ("no_orphan", jb(no_orphan)),
        ("checks", checks_arr),
        ("checks_passed", jn(passed as f64)),
        ("checks_total", jn(total as f64)),
        ("all_passed", jb(all_passed)),
    ]))
}

pub fn measure_terminal_restoration_checks(repo: &Path, bin: &Path) -> Result<Json, String> {
    let work = WorkDir::new("terminal")?;
    let state = work.path("normal-state");
    fs::create_dir_all(&state).map_err(|error| error.to_string())?;
    let args = vec![
        "verify".to_string(),
        CERT_FIXTURE.to_string(),
        "--state-dir".to_string(),
        state.to_string_lossy().into_owned(),
        "--recompute".to_string(),
        "--presentation".to_string(),
        "interactive".to_string(),
        "--format".to_string(),
        "human".to_string(),
    ];
    let run = pty_run(
        repo,
        bin,
        &args,
        &[("TEKMERION_TEST_PHASE_DELAY_MS", "25")],
        120,
        5000,
    )?;
    let text = String::from_utf8_lossy(&run.output).into_owned();
    let normal_checks = vec![
        check(
            "pty_interactive_completed",
            !run.timed_out && run.code == Some(0),
            &format!("code={:?} timed_out={}", run.code, run.timed_out),
        ),
        check(
            "pty_interactive_animated_and_reported",
            text.contains('\u{1b}')
                && contains_braille(&text)
                && text.contains("verdict: verified")
                && text.contains("completion: verified"),
            &format!(
                "esc={} braille={} verdict={} completion={}",
                text.contains('\u{1b}'),
                contains_braille(&text),
                text.contains("verdict: verified"),
                text.contains("completion: verified")
            ),
        ),
        check(
            "pty_terminal_line_restored",
            text.ends_with('\n'),
            &format!("ends_with_newline={}", text.ends_with('\n')),
        ),
        check(
            "pty_no_alternate_screen_or_panic",
            !text.contains("\u{1b}[?1049") && !text.contains("panicked at"),
            &format!(
                "alternate_screen={} panic={}",
                text.contains("\u{1b}[?1049"),
                text.contains("panicked at")
            ),
        ),
        check(
            "pty_output_bounded",
            run.output.len() < 1_048_576,
            &format!("output_bytes={}", run.output.len()),
        ),
    ];
    let (normal_arr, normal_passed, normal_total, normal_all) = checks_json(&normal_checks);
    let sigint = pty_signal_case(repo, bin, &work, "SIGINT", libc::SIGINT)?;
    let sigterm = pty_signal_case(repo, bin, &work, "SIGTERM", libc::SIGTERM)?;
    let sigint_ok = sigint.get("all_passed").and_then(Json::as_bool) == Some(true);
    let sigterm_ok = sigterm.get("all_passed").and_then(Json::as_bool) == Some(true);
    let all_passed = normal_all && sigint_ok && sigterm_ok;
    let mut all_checks = normal_checks;
    for item in ["sigint", "sigterm"] {
        all_checks.push(check(
            &format!("{item}_cancellation_and_cleanup"),
            if item == "sigint" {
                sigint_ok
            } else {
                sigterm_ok
            },
            &format!("{item} signal case all checks passed"),
        ));
    }
    let (checks_arr, passed, total, _) = checks_json(&all_checks);
    Ok(Json::object([
        (
            "normal",
            Json::object([
                ("command", js("tekmerion verify tests/fixtures/native/add_comm_8.cert --recompute --presentation interactive --format human")),
                ("exit_code", run.code.map(|c| jn(c as f64)).unwrap_or(Json::Null)),
                ("timed_out", jb(run.timed_out)),
                ("elapsed_ms", jn(round3(run.elapsed_ms))),
                ("output_bytes", jn(run.output.len() as f64)),
                ("esc_bytes", jn(escape_count(&run.output) as f64)),
                ("braille", jb(contains_braille(&text))),
                ("terminal_line_restored", jb(text.ends_with('\n'))),
                ("checks", normal_arr),
                ("checks_passed", jn(normal_passed as f64)),
                ("checks_total", jn(normal_total as f64)),
                ("all_passed", jb(normal_all)),
            ]),
        ),
        ("sigint", sigint),
        ("sigterm", sigterm),
        ("checks", checks_arr),
        ("checks_passed", jn(passed as f64)),
        ("checks_total", jn(total as f64)),
        ("all_passed", jb(all_passed)),
    ]))
}

// ---------------------------------------------------------------------------
// Machine readability, presentation, environment matrix
// ---------------------------------------------------------------------------

pub fn measure_machine_readable_checks(repo: &Path, bin: &Path) -> Result<Json, String> {
    let work = WorkDir::new("machine-readable")?;
    let state = work.path("state");
    fs::create_dir_all(&state).map_err(|error| error.to_string())?;
    let state_text = state.to_string_lossy().into_owned();
    let mut commands = Vec::new();
    let mut parse_ok_count = 0u64;
    let mut schema_checked_count = 0u64;
    let mut schema_valid_count = 0u64;
    let mut parse_only_reasons = Vec::new();
    let mut failures = Vec::new();

    struct Case {
        name: &'static str,
        args: Vec<String>,
        schemas: Vec<&'static str>,
        ndjson: bool,
        parse_only_reason: Option<&'static str>,
    }
    let cases = vec![
        Case {
            name: "verify-json",
            args: strings(&[
                "verify",
                CERT_FIXTURE,
                "--state-dir",
                &state_text,
                "--recompute",
                "--format",
                "json",
                "--quiet",
            ]),
            schemas: vec!["schemas/tekmerion.completion-report.v1.json"],
            ndjson: false,
            parse_only_reason: None,
        },
        Case {
            name: "verify-ndjson",
            args: strings(&[
                "verify",
                CERT_FIXTURE,
                "--state-dir",
                &state_text,
                "--recompute",
                "--format",
                "ndjson",
                "--quiet",
            ]),
            schemas: vec![
                "schemas/tekmerion.execution-event.v1.json",
                "schemas/tekmerion.completion-report.v1.json",
            ],
            ndjson: true,
            parse_only_reason: None,
        },
        Case {
            name: "verify-plan",
            args: strings(&[
                "verify",
                CERT_FIXTURE,
                "--state-dir",
                &state_text,
                "--plan",
                "--format",
                "json",
                "--quiet",
            ]),
            schemas: vec!["schemas/tekmerion.execution-plan.v1.json"],
            ndjson: false,
            parse_only_reason: None,
        },
        Case {
            name: "verify-dry-run",
            args: strings(&[
                "verify",
                CERT_FIXTURE,
                "--state-dir",
                &state_text,
                "--dry-run",
                "--format",
                "json",
                "--quiet",
            ]),
            schemas: vec!["schemas/tekmerion.verification-plan.v1.json"],
            ndjson: false,
            parse_only_reason: None,
        },
        Case {
            name: "capabilities",
            args: strings(&["capabilities", "--format", "json"]),
            schemas: vec![
                "schemas/tekmerion.capabilities-cli.v1.json",
                "schemas/tekmerion.capabilities-result.v1.json",
            ],
            ndjson: false,
            parse_only_reason: None,
        },
        Case {
            name: "schema-list",
            args: strings(&["schema", "--format", "json"]),
            schemas: vec![],
            ndjson: false,
            parse_only_reason: Some("inline tekmerion.schema-list/1 has no committed schema file"),
        },
        Case {
            name: "doctor",
            args: strings(&["doctor", "--format", "json"]),
            schemas: vec!["schemas/tekmerion.doctor.v1.json"],
            ndjson: false,
            parse_only_reason: None,
        },
        Case {
            name: "coverage",
            args: strings(&["coverage", "--format", "json"]),
            schemas: vec!["schemas/tekmerion.coverage-dashboard.v1.json"],
            ndjson: false,
            parse_only_reason: None,
        },
        Case {
            name: "explain",
            args: strings(&["explain", "0180002735f9", "--format", "json"]),
            schemas: vec!["schemas/tekmerion.obstruction-explanation.v1.json"],
            ndjson: false,
            parse_only_reason: None,
        },
        Case {
            name: "evidence-inspect",
            args: strings(&[
                "evidence",
                "inspect",
                CERT_FIXTURE,
                "--format",
                "json",
            ]),
            schemas: vec!["schemas/tekmerion.evidence-portable.v1.json"],
            ndjson: false,
            parse_only_reason: None,
        },
        Case {
            name: "impact",
            args: strings(&["impact", "bound_derivation", "--format", "json"]),
            schemas: vec!["schemas/tekmerion.evidence-impact.v1.json"],
            ndjson: false,
            parse_only_reason: None,
        },
        Case {
            name: "diff",
            args: strings(&["diff", "--against", "HEAD", "--format", "json"]),
            schemas: vec!["schemas/tekmerion.evidence-diff.v1.json"],
            ndjson: false,
            parse_only_reason: None,
        },
        Case {
            name: "config-show",
            args: strings(&["config", "show", "--format", "json"]),
            schemas: vec![],
            ndjson: false,
            parse_only_reason: Some(
                "config show adds effective_profile/environment/state_dir/repo_root beyond the input config schema",
            ),
        },
        Case {
            name: "status",
            args: strings(&["status", "--format", "json", "--state-dir", &state_text]),
            schemas: vec![],
            ndjson: false,
            parse_only_reason: Some("inline tekmerion.status/1 has no committed schema file"),
        },
        Case {
            name: "stats",
            args: strings(&["stats", "--format", "json", "--state-dir", &state_text]),
            schemas: vec![],
            ndjson: false,
            parse_only_reason: Some("inline historical stats document has no committed schema file"),
        },
        Case {
            name: "runs-list",
            args: strings(&[
                "runs",
                "list",
                "--state-dir",
                &state_text,
                "--format",
                "json",
            ]),
            schemas: vec![],
            ndjson: false,
            parse_only_reason: Some("inline tekmerion.runs-list/1 has no committed schema file"),
        },
        Case {
            name: "help-verify",
            args: strings(&["help", "verify", "--json"]),
            schemas: vec![],
            ndjson: false,
            parse_only_reason: Some("inline tekmerion.help/1 has no committed schema file"),
        },
        Case {
            name: "search",
            args: strings(&["search", "add_comm", "--format", "json"]),
            schemas: vec![],
            ndjson: false,
            parse_only_reason: Some("inline tekmerion.search/1 has no committed schema file"),
        },
        Case {
            name: "deps",
            args: strings(&[
                "deps",
                "arm.bignum_add.BIGNUM_ADD_CORRECT",
                "--format",
                "json",
            ]),
            schemas: vec![],
            ndjson: false,
            parse_only_reason: Some("inline dependency exploration has no committed schema file"),
        },
        Case {
            name: "diagnostics",
            args: strings(&[
                "diagnostics",
                "--search",
                "certificate",
                "--format",
                "json",
            ]),
            schemas: vec![],
            ndjson: false,
            parse_only_reason: Some("inline diagnostics search has no committed schema file"),
        },
        Case {
            name: "bench",
            args: strings(&[
                "bench",
                "--iterations",
                "1",
                "--format",
                "json",
                "--state-dir",
                &state_text,
            ]),
            schemas: vec![],
            ndjson: false,
            parse_only_reason: Some("inline tekmerion.benchmark/1 has no committed schema file"),
        },
        Case {
            name: "error-unknown-command",
            args: strings(&["frobnicate", "--format", "json"]),
            schemas: vec!["schemas/tekmerion.cli-error.v1.json"],
            ndjson: false,
            parse_only_reason: None,
        },
        Case {
            name: "error-not-found",
            args: strings(&[
                "verify",
                "tests/fixtures/native/does_not_exist.cert",
                "--state-dir",
                &state_text,
                "--format",
                "json",
            ]),
            schemas: vec!["schemas/tekmerion.cli-error.v1.json"],
            ndjson: false,
            parse_only_reason: None,
        },
    ];

    for case in cases {
        let output = run_bounded(repo, bin, &case.args, &[], 20_000)?;
        let timed_out = output.timed_out;
        let mut parse_ok = false;
        let mut schema_checked = false;
        let mut schema_valid = true;
        let mut errors = Vec::new();
        let mut schemas_checked = Vec::new();
        let mut line_count = 0u64;
        if timed_out {
            errors.push("command timed out".to_string());
        } else if case.ndjson {
            match parse_ndjson(&output.stdout_text()) {
                Ok(docs) => {
                    line_count = docs.len() as u64;
                    if docs.is_empty() {
                        errors.push("NDJSON output was empty".to_string());
                    } else {
                        parse_ok = true;
                        schema_checked = true;
                        for doc in &docs {
                            let schema_name =
                                doc.get("schema").and_then(Json::as_str).unwrap_or("");
                            let schema_path = match schema_name {
                                "tekmerion.execution-event/1" => {
                                    "schemas/tekmerion.execution-event.v1.json"
                                }
                                "tekmerion.completion-report/1" => {
                                    "schemas/tekmerion.completion-report.v1.json"
                                }
                                _ => {
                                    schema_valid = false;
                                    errors.push(format!(
                                        "unknown NDJSON line schema {schema_name:?}"
                                    ));
                                    continue;
                                }
                            };
                            schemas_checked.push(schema_path.to_string());
                            let failures = validate_schema(repo, schema_path, doc);
                            if !failures.is_empty() {
                                schema_valid = false;
                                errors.extend(failures);
                            }
                        }
                    }
                }
                Err(error) => errors.push(error),
            }
        } else {
            match parse_json_text(&output.stdout_text()) {
                Ok(doc) => {
                    parse_ok = true;
                    if !case.schemas.is_empty() {
                        schema_checked = true;
                        for schema_path in &case.schemas {
                            schemas_checked.push((*schema_path).to_string());
                            let failures = validate_schema(repo, schema_path, &doc);
                            if !failures.is_empty() {
                                schema_valid = false;
                                errors.extend(failures);
                            }
                        }
                    }
                }
                Err(error) => errors.push(format!(
                    "stdout JSON parse failed: {error}; stderr={}",
                    output.stderr_text().chars().take(200).collect::<String>()
                )),
            }
        }
        if parse_ok {
            parse_ok_count += 1;
        }
        if schema_checked {
            schema_checked_count += 1;
            if schema_valid && parse_ok {
                schema_valid_count += 1;
            }
        }
        if let Some(reason) = case.parse_only_reason {
            parse_only_reasons.push(Json::object([
                ("command", js(case.name)),
                ("reason", js(reason)),
            ]));
        }
        if !parse_ok || (schema_checked && !schema_valid) {
            failures.push(Json::object([
                ("command", js(case.name)),
                ("errors", Json::Arr(errors.iter().map(|e| js(e)).collect())),
            ]));
        }
        commands.push(Json::object([
            ("command", js(case.name)),
            ("exit_code", opt_u64(output.code.map(|code| code as u64))),
            ("parse_ok", jb(parse_ok)),
            ("schema_checked", jb(schema_checked)),
            ("schema_valid", jb(schema_valid && parse_ok)),
            (
                "schemas",
                Json::Arr(schemas_checked.iter().map(|s| js(s)).collect()),
            ),
            ("line_count", jn(line_count as f64)),
            ("errors", Json::Arr(errors.iter().map(|e| js(e)).collect())),
        ]));
    }

    let total = commands.len() as u64;
    let parse_rate = if total > 0 {
        parse_ok_count as f64 / total as f64
    } else {
        0.0
    };
    let schema_rate = if schema_checked_count > 0 {
        schema_valid_count as f64 / schema_checked_count as f64
    } else {
        0.0
    };
    let all_parse_valid = parse_ok_count == total && total > 0;
    let all_schema_valid = schema_checked_count > 0 && schema_valid_count == schema_checked_count;
    let checks = vec![
        check(
            "all_supported_commands_parse_json",
            all_parse_valid,
            &format!("{parse_ok_count}/{total} parsed; rate={:.4}", parse_rate),
        ),
        check(
            "all_schema_mapped_commands_validate",
            all_schema_valid,
            &format!(
                "{schema_valid_count}/{schema_checked_count} schema mappings valid; rate={:.4}",
                schema_rate
            ),
        ),
    ];
    let (checks_arr, passed, checks_total, all_passed) = checks_json(&checks);
    Ok(Json::object([
        ("total_commands", jn(total as f64)),
        ("parse_ok_count", jn(parse_ok_count as f64)),
        ("parse_validity_rate", jn(round4(parse_rate))),
        ("schema_checked_count", jn(schema_checked_count as f64)),
        ("schema_valid_count", jn(schema_valid_count as f64)),
        ("schema_validity_rate", jn(round4(schema_rate))),
        ("all_parse_valid", jb(all_parse_valid)),
        ("all_schema_valid", jb(all_schema_valid)),
        (
            "validity_100_percent",
            jb(all_parse_valid && all_schema_valid),
        ),
        ("parse_only_reasons", Json::Arr(parse_only_reasons)),
        ("failures", Json::Arr(failures)),
        ("commands", Json::Arr(commands)),
        ("checks", checks_arr),
        ("checks_passed", jn(passed as f64)),
        ("checks_total", jn(checks_total as f64)),
        ("all_passed", jb(all_passed)),
    ]))
}

pub fn measure_presentation_checks() -> Result<Json, String> {
    let report = fixture_report();
    let math = fixture_math(
        "replay proof",
        "the proof replay must accept every LRAT step",
        Some("encoding accepted"),
    );
    let events = vec![
        fixture_event(
            0,
            "phase.started",
            "load_semantics",
            Some(0),
            Some(3),
            100.0,
            Some(1024 * 1024),
            math.clone(),
        ),
        fixture_event(
            1,
            "phase.completed",
            "load_semantics",
            Some(1),
            Some(3),
            500.0,
            Some(2 * 1024 * 1024),
            math.clone(),
        ),
        fixture_event(
            2,
            "phase.completed",
            "independent_verification",
            Some(3),
            Some(3),
            2_500.0,
            Some(3 * 1024 * 1024),
            math.clone(),
        ),
    ];
    let compact = render_with(
        render_options(Presentation::Compact, false, false, 240),
        &events,
        &report,
    )?;
    let detailed = render_with(
        render_options(Presentation::Detailed, false, false, 240),
        &events,
        &report,
    )?;
    let interactive = render_with(
        render_options(Presentation::Interactive, true, false, 240),
        &events,
        &report,
    )?;
    let ascii = render_with(
        render_options(Presentation::Interactive, true, true, 240),
        &events,
        &report,
    )?;
    let compact_semantic = report_semantic_lines(&compact.0);
    let detailed_semantic = report_semantic_lines(&detailed.0);
    let interactive_semantic = report_semantic_lines(&interactive.0);
    let semantic_lines_equal = !compact_semantic.is_empty()
        && compact_semantic == detailed_semantic
        && compact_semantic == interactive_semantic;
    let detailed_adds_information =
        detailed.0.len() > compact.0.len() && detailed.0.contains("field_notes:");
    let interactive_esc_and_braille =
        interactive.1.contains('\u{1b}') && contains_braille(&interactive.1);
    let compact_no_escape = !compact.0.contains('\u{1b}')
        && !compact.1.contains('\u{1b}')
        && !detailed.1.contains('\u{1b}');
    let ascii_only = ascii.0.is_ascii()
        && ascii.1.is_ascii()
        && !contains_braille(&ascii.1)
        && ascii.1.contains("tier=compact-activity");
    let adaptive_tiers_visible = interactive.1.contains("tier=compact-activity")
        && interactive.1.contains("tier=phase-progress")
        && interactive.1.contains("bar=[");
    let completion_transition = interactive.1.contains("completion: verified");

    let narrow_event = fixture_event(
        0,
        "phase.completed",
        "independent_verification",
        Some(1),
        Some(2),
        500.0,
        Some(1024),
        math.clone(),
    );
    let narrow = render_with(
        render_options(Presentation::Detailed, false, false, 40),
        &[narrow_event],
        &report,
    )?;
    let narrow_width_bounded =
        narrow.1.lines().all(|line| line.chars().count() <= 40) && narrow.1.contains("...");

    let mut snapshots_equal = true;
    for presentation in [
        Presentation::Compact,
        Presentation::Detailed,
        Presentation::Interactive,
    ] {
        let interactive_flag = presentation == Presentation::Interactive;
        let first = render_with(
            render_options(presentation, interactive_flag, false, 160),
            &events,
            &report,
        )?;
        let second = render_with(
            render_options(presentation, interactive_flag, false, 160),
            &events,
            &report,
        )?;
        snapshots_equal &= first.0 == second.0 && first.1 == second.1;
    }

    let math_substring = |line: &str| -> String {
        let Some(start) = line.find("math[available]") else {
            return String::new();
        };
        let tail = &line[start..];
        let end = [" | bar=", " | resources_rss_bytes=", " | tier=", " | eta="]
            .iter()
            .filter_map(|marker| tail.find(marker))
            .min()
            .unwrap_or(tail.len());
        tail[..end].to_string()
    };
    let math_lines: Vec<String> = interactive
        .1
        .split('\n')
        .filter(|line| line.contains("math[available]"))
        .map(math_substring)
        .filter(|value| !value.is_empty())
        .collect();
    let spinner_does_not_advance_math =
        !math_lines.is_empty() && math_lines.iter().all(|value| value == &math_lines[0]);

    let mut stall_math = math.clone();
    stall_math.progress_stopped = true;
    stall_math.time_since_meaningful_progress_ms = Some(1200.0);
    stall_math.stall_threshold_ms = Some(1000);
    stall_math.stall_note = Some("no execution event for 1200 ms".to_string());
    let stall_event = fixture_event(
        4,
        "stall",
        "discharge_obligations",
        None,
        None,
        1_500.0,
        Some(5 * 1024 * 1024),
        stall_math,
    );
    let stall_view = render_with(
        render_options(Presentation::Interactive, true, false, 200),
        &[stall_event],
        &report,
    )?;
    let stall_line = stall_view
        .1
        .split('\n')
        .find(|line| line.contains("stalled:"))
        .unwrap_or("");
    let stall_no_animation = stall_line.contains("meaningful_progress_stopped=true")
        && !contains_braille(stall_line)
        && !stall_line.contains("bar=[");

    let checks = vec![
        check(
            "presentation_semantic_lines_equal",
            semantic_lines_equal,
            "compact/detailed/interactive report the same semantic completion-report lines",
        ),
        check(
            "detailed_adds_information",
            detailed_adds_information,
            "detailed presentation adds field notes without changing semantics",
        ),
        check(
            "interactive_esc_and_braille",
            interactive_esc_and_braille,
            "interactive TTY presentation emits ESC animation and a braille spinner",
        ),
        check(
            "compact_and_detailed_no_escape",
            compact_no_escape,
            "non-interactive compact/detailed output contains no ESC bytes",
        ),
        check(
            "ascii_fallback_ascii_only",
            ascii_only,
            "ASCII interactive mode emits ASCII-only output with an ASCII spinner",
        ),
        check(
            "adaptive_tiers_visible",
            adaptive_tiers_visible,
            "deterministic adaptive tiers and determinate progress bar are rendered",
        ),
        check(
            "completion_transition_present",
            completion_transition,
            "interactive completion transition is emitted on the event stream",
        ),
        check(
            "narrow_width_bounded",
            narrow_width_bounded,
            "narrow width truncates event lines with an ellipsis and never exceeds the width",
        ),
        check(
            "deterministic_snapshots",
            snapshots_equal,
            "repeated renders with fixed events/report are byte-identical",
        ),
        check(
            "spinner_does_not_advance_math",
            spinner_does_not_advance_math,
            "spinner frames change while the mathematical progress text is unchanged",
        ),
        check(
            "stall_no_animation",
            stall_no_animation,
            "stall transition has no spinner/bar and states meaningful_progress_stopped=true",
        ),
    ];
    let (checks_arr, passed, total, all_passed) = checks_json(&checks);
    Ok(Json::object([
        ("checks", checks_arr),
        ("checks_passed", jn(passed as f64)),
        ("checks_total", jn(total as f64)),
        ("all_passed", jb(all_passed)),
        ("semantic_lines_equal", jb(semantic_lines_equal)),
        ("detailed_adds_information", jb(detailed_adds_information)),
        (
            "interactive_esc_and_braille",
            jb(interactive_esc_and_braille),
        ),
        ("compact_no_escape", jb(compact_no_escape)),
        ("ascii_only", jb(ascii_only)),
        ("adaptive_tiers_visible", jb(adaptive_tiers_visible)),
        ("completion_transition", jb(completion_transition)),
        ("narrow_width_bounded", jb(narrow_width_bounded)),
        ("deterministic_snapshots", jb(snapshots_equal)),
        (
            "spinner_does_not_advance_math",
            jb(spinner_does_not_advance_math),
        ),
        ("stall_no_animation", jb(stall_no_animation)),
        (
            "renderer_refresh_attempts_compact",
            Json::object([
                ("updates", jn(compact.2 as f64)),
                ("suppressed", jn(compact.3 as f64)),
            ]),
        ),
        (
            "renderer_refresh_attempts_interactive",
            Json::object([
                ("updates", jn(interactive.2 as f64)),
                ("suppressed", jn(interactive.3 as f64)),
            ]),
        ),
    ]))
}

pub fn measure_non_tty_environment_checks(repo: &Path, bin: &Path) -> Result<Json, String> {
    let work = WorkDir::new("env-matrix")?;
    let state = work.path("state");
    fs::create_dir_all(&state).map_err(|error| error.to_string())?;
    let state_text = state.to_string_lossy().into_owned();
    struct Case {
        name: &'static str,
        extras: Vec<&'static str>,
        env: Vec<(&'static str, &'static str)>,
        expected_ascii: bool,
        narrow: bool,
        quiet: bool,
        expect_interactive_disabled: bool,
    }
    let cases = vec![
        Case {
            name: "interactive-non-tty",
            extras: vec!["--presentation", "interactive", "--format", "human"],
            env: vec![],
            expected_ascii: false,
            narrow: false,
            quiet: false,
            expect_interactive_disabled: true,
        },
        Case {
            name: "interactive-ci",
            extras: vec!["--presentation", "interactive", "--format", "human"],
            env: vec![("CI", "1")],
            expected_ascii: false,
            narrow: false,
            quiet: false,
            expect_interactive_disabled: true,
        },
        Case {
            name: "interactive-no-color",
            extras: vec!["--presentation", "interactive", "--format", "human"],
            env: vec![("NO_COLOR", "1")],
            expected_ascii: false,
            narrow: false,
            quiet: false,
            expect_interactive_disabled: true,
        },
        Case {
            name: "interactive-ascii-flag",
            extras: vec![
                "--presentation",
                "interactive",
                "--format",
                "human",
                "--ascii",
            ],
            env: vec![("NO_COLOR", "1")],
            expected_ascii: true,
            narrow: false,
            quiet: false,
            expect_interactive_disabled: true,
        },
        Case {
            name: "interactive-ascii-env",
            extras: vec!["--presentation", "interactive", "--format", "human"],
            env: vec![("TEKMERION_ASCII", "1")],
            expected_ascii: true,
            narrow: false,
            quiet: false,
            expect_interactive_disabled: true,
        },
        Case {
            name: "interactive-reduced-motion-flag",
            extras: vec![
                "--presentation",
                "interactive",
                "--format",
                "human",
                "--reduced-motion",
            ],
            env: vec![],
            expected_ascii: false,
            narrow: false,
            quiet: false,
            expect_interactive_disabled: true,
        },
        Case {
            name: "interactive-reduced-motion-env",
            extras: vec!["--presentation", "interactive", "--format", "human"],
            env: vec![("TEKMERION_REDUCED_MOTION", "1")],
            expected_ascii: false,
            narrow: false,
            quiet: false,
            expect_interactive_disabled: true,
        },
        Case {
            name: "interactive-non-interactive",
            extras: vec![
                "--presentation",
                "interactive",
                "--format",
                "human",
                "--non-interactive",
            ],
            env: vec![],
            expected_ascii: false,
            narrow: false,
            quiet: false,
            expect_interactive_disabled: true,
        },
        Case {
            name: "interactive-reproducible",
            extras: vec![
                "--presentation",
                "interactive",
                "--format",
                "human",
                "--reproducible",
            ],
            env: vec![],
            expected_ascii: true,
            narrow: false,
            quiet: false,
            expect_interactive_disabled: true,
        },
        Case {
            name: "interactive-term-dumb",
            extras: vec!["--presentation", "interactive", "--format", "human"],
            env: vec![("TERM", "dumb"), ("CI", "1")],
            expected_ascii: true,
            narrow: false,
            quiet: false,
            expect_interactive_disabled: true,
        },
        Case {
            name: "detailed-narrow-ci",
            extras: vec!["--presentation", "detailed", "--format", "human"],
            env: vec![
                ("CI", "1"),
                ("NO_COLOR", "1"),
                ("TEKMERION_ASCII", "1"),
                ("COLUMNS", "20"),
            ],
            expected_ascii: true,
            narrow: true,
            quiet: false,
            expect_interactive_disabled: false,
        },
        Case {
            name: "interactive-quiet",
            extras: vec![
                "--presentation",
                "interactive",
                "--format",
                "human",
                "--quiet",
            ],
            env: vec![],
            expected_ascii: false,
            narrow: false,
            quiet: true,
            expect_interactive_disabled: false,
        },
    ];
    let mut results = Vec::new();
    let mut all_exit_zero = true;
    let mut total_esc = 0u64;
    let mut any_braille = false;
    let mut ascii_ok = true;
    let mut interactive_ok = true;
    let mut narrow_ok = true;
    let mut quiet_ok = true;
    let mut passed_cases = 0u64;
    for case in &cases {
        let mut args = vec![
            "verify".to_string(),
            CERT_FIXTURE.to_string(),
            "--state-dir".to_string(),
            state_text.clone(),
            "--recompute".to_string(),
        ];
        args.extend(case.extras.iter().map(|item| (*item).to_string()));
        let output = run_bounded(repo, bin, &args, &case.env, 20_000)?;
        let stdout = output.stdout_text();
        let stderr = output.stderr_text();
        let esc_stdout = escape_count(&output.stdout);
        let esc_stderr = escape_count(&output.stderr);
        let braille = contains_braille(&stdout) || contains_braille(&stderr);
        let ascii = stdout.is_ascii() && stderr.is_ascii();
        let max_stderr_line_chars = max_line_chars(&stderr);
        let stderr_empty = stderr.trim().is_empty();
        let case_ascii_ok = !case.expected_ascii || ascii;
        let case_narrow_ok = !case.narrow || max_stderr_line_chars <= 20;
        let case_quiet_ok = !case.quiet || stderr_empty;
        let case_interactive_ok =
            !case.expect_interactive_disabled || stdout.contains("mode=human-interactive-disabled");
        let case_passed = !output.timed_out
            && output.code == Some(0)
            && esc_stdout == 0
            && esc_stderr == 0
            && !braille
            && case_ascii_ok
            && case_narrow_ok
            && case_quiet_ok
            && case_interactive_ok;
        if case_passed {
            passed_cases += 1;
        }
        all_exit_zero &= output.code == Some(0) && !output.timed_out;
        total_esc += esc_stdout + esc_stderr;
        any_braille |= braille;
        ascii_ok &= case_ascii_ok;
        interactive_ok &= case_interactive_ok;
        narrow_ok &= case_narrow_ok;
        quiet_ok &= case_quiet_ok;
        results.push(Json::object([
            ("name", js(case.name)),
            ("exit_code", opt_u64(output.code.map(|code| code as u64))),
            ("timed_out", jb(output.timed_out)),
            ("esc_stdout", jn(esc_stdout as f64)),
            ("esc_stderr", jn(esc_stderr as f64)),
            ("braille", jb(braille)),
            ("stdout_ascii", jb(stdout.is_ascii())),
            ("stderr_ascii", jb(stderr.is_ascii())),
            ("nonascii_stdout", jn(non_ascii_count(&stdout) as f64)),
            ("nonascii_stderr", jn(non_ascii_count(&stderr) as f64)),
            ("max_stderr_line_chars", jn(max_stderr_line_chars as f64)),
            ("stderr_empty", jb(stderr_empty)),
            ("expected_ascii", jb(case.expected_ascii)),
            ("interactive_degraded", jb(case_interactive_ok)),
            ("passed", jb(case_passed)),
        ]));
    }
    let total_cases = cases.len() as u64;
    let all_cases_passed = passed_cases == total_cases;
    let checks = vec![
        check(
            "all_cases_exit_zero",
            all_exit_zero,
            &format!("cases={total_cases} exit_zero={all_exit_zero}"),
        ),
        check(
            "zero_escape_bytes_non_tty",
            total_esc == 0,
            &format!("total_esc_bytes={total_esc}"),
        ),
        check(
            "no_braille_non_tty",
            !any_braille,
            &format!("braille_any={any_braille}"),
        ),
        check(
            "ascii_cases_ascii_only",
            ascii_ok,
            "all --ascii/NO_COLOR/TERM=dumb/reproducible cases are ASCII-only",
        ),
        check(
            "interactive_degrades_without_animation",
            interactive_ok,
            "all non-TTY interactive cases report mode=human-interactive-disabled",
        ),
        check(
            "narrow_width_bounded",
            narrow_ok,
            "narrow COLUMNS=20 detailed lines are bounded to 20 characters",
        ),
        check(
            "quiet_stderr_empty",
            quiet_ok,
            "interactive --quiet emits no stderr animation/progress",
        ),
        check(
            "all_environment_cases_passed",
            all_cases_passed,
            &format!("{passed_cases}/{total_cases} cases passed"),
        ),
    ];
    let (checks_arr, passed, total, all_passed) = checks_json(&checks);
    Ok(Json::object([
        ("cases_total", jn(total_cases as f64)),
        ("cases_passed", jn(passed_cases as f64)),
        ("total_escape_bytes", jn(total_esc as f64)),
        ("zero_escape_bytes", jb(total_esc == 0)),
        ("braille_any", jb(any_braille)),
        ("ascii_cases_ok", jb(ascii_ok)),
        ("interactive_degraded_ok", jb(interactive_ok)),
        ("narrow_ok", jb(narrow_ok)),
        ("quiet_ok", jb(quiet_ok)),
        ("cases", Json::Arr(results)),
        ("checks", checks_arr),
        ("checks_passed", jn(passed as f64)),
        ("checks_total", jn(total as f64)),
        ("all_passed", jb(all_passed)),
    ]))
}

// ---------------------------------------------------------------------------
// Semantic equivalence, observability, estimation, cancellation, replay,
// containment, pipe safety, diagnostics and agent contract
// ---------------------------------------------------------------------------

fn semantic_projection(report: &Json) -> Json {
    let mut map = BTreeMap::new();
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
        if let Some(value) = report.get(key) {
            map.insert(key.to_string(), value.clone());
        }
    }
    if let Some(integrity) = report.get("certificate_integrity") {
        let mut item = match integrity.clone() {
            Json::Obj(map) => map,
            _ => BTreeMap::new(),
        };
        if let Some(Json::Arr(stages)) = item.get("stages").cloned() {
            let stripped: Vec<Json> = stages
                .into_iter()
                .map(|stage| {
                    let mut stage_map = match stage {
                        Json::Obj(map) => map,
                        _ => BTreeMap::new(),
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

pub fn measure_semantic_equivalence_checks(repo: &Path, bin: &Path) -> Result<Json, String> {
    let work = WorkDir::new("semantic")?;
    let cli_state = work.path("cli-state");
    fs::create_dir_all(&cli_state).map_err(|error| error.to_string())?;
    let cli_args = vec![
        "verify".to_string(),
        CERT_FIXTURE.to_string(),
        "--state-dir".to_string(),
        cli_state.to_string_lossy().into_owned(),
        "--recompute".to_string(),
        "--format".to_string(),
        "json".to_string(),
        "--quiet".to_string(),
    ];
    let cli_output = run_bounded(repo, bin, &cli_args, &[], 20_000)?;
    if cli_output.timed_out || cli_output.code != Some(0) {
        return Err(format!(
            "semantic-equivalence CLI verify failed: code={:?} stderr={}",
            cli_output.code,
            cli_output.stderr_text()
        ));
    }
    let cli_doc = parse_json_text(&cli_output.stdout_text())?;
    let cli_schema_valid = validate_schema(
        repo,
        "schemas/tekmerion.completion-report.v1.json",
        &cli_doc,
    )
    .is_empty();

    let fixture = repo.join(CERT_FIXTURE);
    let direct = refcheck::diagnose(&fixture);
    let direct_accepted = direct.accepted();
    let direct_verdict = direct.verdict();

    struct SilentRenderer;
    impl Renderer for SilentRenderer {
        fn id(&self) -> &'static str {
            "silent"
        }
        fn on_event(&mut self, _event: &ExecutionEvent) -> Result<(), String> {
            Ok(())
        }
        fn on_report(&mut self, _report: &CompletionReport) -> Result<(), String> {
            Ok(())
        }
        fn on_diagnostic(&mut self, _level: &str, _message: &str) -> Result<(), String> {
            Ok(())
        }
    }
    let silent_state = work.path("silent-state");
    fs::create_dir_all(&silent_state).map_err(|error| error.to_string())?;
    let mut opts = VerifyOptions::new(repo, &silent_state);
    opts.format = OutputFormat::Json;
    opts.quiet = true;
    opts.recompute = true;
    let silent_doc = match execute_verification(
        opts,
        CERT_FIXTURE,
        SafeRenderer::new(Box::new(SilentRenderer)),
    )
    .map_err(|error| format!("silent execute_verification failed: {}", error.message))?
    {
        RunOutcome::Completed(report) => report.to_json(),
        RunOutcome::Paused(_) => return Err("unexpected pause in silent verification".to_string()),
    };
    let projection_cli = semantic_projection(&cli_doc);
    let projection_silent = semantic_projection(&silent_doc);
    let projection_equal = json::encode(&projection_cli) == json::encode(&projection_silent);
    let cli_verdict = cli_doc.get("verdict").and_then(Json::as_str).unwrap_or("");
    let direct_matches = direct_accepted && cli_verdict == "verified";
    let checks = vec![
        check(
            "cli_completion_report_schema_valid",
            cli_schema_valid,
            "CLI verify JSON validates against tekmerion.completion-report/1",
        ),
        check(
            "direct_uninstrumented_checker_matches_cli_verdict",
            direct_matches,
            &format!(
                "direct_accepted={} direct_verdict={} cli_verdict={}",
                direct_accepted, direct_verdict, cli_verdict
            ),
        ),
        check(
            "silent_instrumentation_projection_equals_cli",
            projection_equal,
            "semantic projection matches with silent renderer/instrumentation-off execution",
        ),
    ];
    let (checks_arr, passed, total, all_passed) = checks_json(&checks);
    Ok(Json::object([
        ("cli_verdict", js(cli_verdict)),
        ("cli_exit_code", cli_doc.get("exit_code").cloned().unwrap_or(Json::Null)),
        ("direct_verdict", js(&direct_verdict)),
        ("direct_accepted", jb(direct_accepted)),
        ("equivalent", jb(projection_equal && direct_matches)),
        ("direct_matches", jb(direct_matches)),
        ("projection_equal", jb(projection_equal)),
        (
            "projection_keys",
            Json::Arr(
                projection_cli
                    .as_obj()
                    .map(|map| map.keys().map(|k| js(k)).collect())
                    .unwrap_or_default(),
            ),
        ),
        (
            "instrumentation_disabled_meaning",
            js("direct refcheck::diagnose is the uninstrumented control; execute_verification with a silent renderer compares the same completion-report semantic projection; journal/telemetry construction still occurs in execute_verification"),
        ),
        ("checks", checks_arr),
        ("checks_passed", jn(passed as f64)),
        ("checks_total", jn(total as f64)),
        ("all_passed", jb(all_passed)),
    ]))
}

pub fn measure_mathematical_observability_checks(
    repo: &Path,
    bin: &Path,
    progress_truthfulness: bool,
) -> Result<Json, String> {
    let work = WorkDir::new("math-observability")?;
    let state = work.path("state");
    fs::create_dir_all(&state).map_err(|error| error.to_string())?;
    let state_text = state.to_string_lossy().into_owned();
    let ndjson_args = vec![
        "verify".to_string(),
        CERT_FIXTURE.to_string(),
        "--state-dir".to_string(),
        state_text.clone(),
        "--recompute".to_string(),
        "--format".to_string(),
        "ndjson".to_string(),
        "--quiet".to_string(),
    ];
    let output = run_bounded(repo, bin, &ndjson_args, &[], 20_000)?;
    if output.timed_out || output.code != Some(0) {
        return Err(format!(
            "mathematical observability verify failed: code={:?} stderr={}",
            output.code,
            output.stderr_text()
        ));
    }
    let docs = parse_ndjson(&output.stdout_text())?;
    if docs.len() < 2 {
        return Err("expected NDJSON events plus completion report".to_string());
    }
    let report = docs.last().cloned().unwrap_or(Json::Null);
    let events: Vec<&Json> = docs.iter().take(docs.len() - 1).collect();
    let all_docs_have_math = docs
        .iter()
        .all(|doc| doc.get("mathematical_progress").is_some());
    let event_math_keys: Option<Vec<String>> = events
        .iter()
        .filter_map(|event| event.get("mathematical_progress"))
        .filter_map(|math| math.as_obj())
        .map(|map| {
            let mut keys: Vec<String> = map.keys().cloned().collect();
            keys.sort();
            keys
        })
        .next();
    let report_math_keys: Option<Vec<String>> = report
        .get("mathematical_progress")
        .and_then(Json::as_obj)
        .map(|map| {
            let mut keys: Vec<String> = map.keys().cloned().collect();
            keys.sort();
            keys
        });
    let fields_match = event_math_keys.is_some() && event_math_keys == report_math_keys;

    let mut saw_operation = false;
    let mut saw_achievement = false;
    let mut saw_determinate = false;
    let mut sample_operation = String::new();
    let mut sample_achievement = String::new();
    for event in &events {
        let Some(math) = event.get("mathematical_progress") else {
            continue;
        };
        if math.get("available").and_then(Json::as_bool) != Some(true) {
            continue;
        }
        if let Some(operation) = math.get("current_operation").and_then(Json::as_str) {
            if operation.contains("read certificate bytes")
                || operation.contains("parse certificate structure")
                || operation.contains("parse and replay LRAT proof")
            {
                saw_operation = true;
                if sample_operation.is_empty() {
                    sample_operation = operation.to_string();
                }
            }
        }
        if math.get("why_needed").and_then(Json::as_str).is_some() {
            // recorded
        }
        if let Some(latest) = math.get("latest_achievement").and_then(Json::as_str) {
            if latest.contains("checker stage") || latest.contains("verdict verified") {
                saw_achievement = true;
                if sample_achievement.is_empty() {
                    sample_achievement = latest.to_string();
                }
            }
        }
        if math.get("determinacy").and_then(Json::as_str) == Some("determinate") {
            saw_determinate = true;
        }
    }
    let report_math = report
        .get("mathematical_progress")
        .cloned()
        .unwrap_or(Json::Null);
    let report_final_achievement = report_math.get("available").and_then(Json::as_bool)
        == Some(true)
        && report_math
            .get("latest_achievement")
            .and_then(Json::as_str)
            .is_some_and(|text| text.contains("verified"));

    // Stall fault injection.
    let stall_state = work.path("stall-state");
    fs::create_dir_all(&stall_state).map_err(|error| error.to_string())?;
    let stall_args = vec![
        "verify".to_string(),
        CERT_FIXTURE.to_string(),
        "--state-dir".to_string(),
        stall_state.to_string_lossy().into_owned(),
        "--recompute".to_string(),
        "--stall-ms".to_string(),
        "15".to_string(),
        "--format".to_string(),
        "ndjson".to_string(),
        "--quiet".to_string(),
    ];
    let stall_output = run_bounded(
        repo,
        bin,
        &stall_args,
        &[("TEKMERION_TEST_PHASE_DELAY_MS", "40")],
        20_000,
    )?;
    let stall_docs = parse_ndjson(&stall_output.stdout_text())?;
    let stall_event = stall_docs
        .iter()
        .find(|doc| doc.get("event").and_then(Json::as_str) == Some("stall"));
    let stall_ok = stall_event
        .and_then(|doc| doc.get("mathematical_progress"))
        .map(|math| {
            math.get("progress_stopped").and_then(Json::as_bool) == Some(true)
                && math.get("stall_threshold_ms").and_then(Json::as_u64) == Some(15)
                && math
                    .get("time_since_meaningful_progress_ms")
                    .and_then(Json::as_f64)
                    .is_some_and(|value| value >= 0.0)
                && math
                    .get("latest_achievement")
                    .and_then(Json::as_str)
                    .is_some()
        })
        .unwrap_or(false);

    // Reuse path reports explicit unavailable.
    let reuse_state = work.path("reuse-state");
    fs::create_dir_all(&reuse_state).map_err(|error| error.to_string())?;
    let reuse_text = reuse_state.to_string_lossy().into_owned();
    let first_args = vec![
        "verify".to_string(),
        CERT_FIXTURE.to_string(),
        "--state-dir".to_string(),
        reuse_text.clone(),
        "--recompute".to_string(),
        "--format".to_string(),
        "json".to_string(),
        "--quiet".to_string(),
    ];
    let first = run_bounded(repo, bin, &first_args, &[], 20_000)?;
    if first.timed_out || first.code != Some(0) {
        return Err(format!("reuse first verify failed: {:?}", first.code));
    }
    let second_args = vec![
        "verify".to_string(),
        CERT_FIXTURE.to_string(),
        "--state-dir".to_string(),
        reuse_text,
        "--format".to_string(),
        "json".to_string(),
        "--quiet".to_string(),
    ];
    let second = run_bounded(repo, bin, &second_args, &[], 20_000)?;
    let reuse_doc = parse_json_text(&second.stdout_text())?;
    let reuse_decision = reuse_doc
        .get("execution_reuse")
        .and_then(|r| r.get("decision"))
        .and_then(Json::as_str)
        .unwrap_or("");
    let reuse_math = reuse_doc
        .get("mathematical_progress")
        .cloned()
        .unwrap_or(Json::Null);
    let reuse_unavailable = reuse_decision == "reused"
        && reuse_math.get("available").and_then(Json::as_bool) == Some(false)
        && reuse_math
            .get("unavailable_reason")
            .and_then(Json::as_str)
            .is_some_and(|reason| reason.contains("reused verified evidence"));
    let reuse_journal_unavailable = reuse_doc
        .get("evidence_persistence")
        .and_then(|p| p.get("journal_path"))
        .and_then(Json::as_str)
        .map(|path| {
            fs::read_to_string(path)
                .map(|text| {
                    parse_ndjson(&text)
                        .map(|docs| {
                            !docs.is_empty()
                                && docs.iter().all(|doc| {
                                    doc.get("mathematical_progress")
                                        .map(|math| {
                                            math.get("available").and_then(Json::as_bool)
                                                == Some(false)
                                                && math
                                                    .get("unavailable_reason")
                                                    .and_then(Json::as_str)
                                                    .is_some_and(|reason| {
                                                        reason.contains("reused verified evidence")
                                                    })
                                        })
                                        .unwrap_or(false)
                                })
                        })
                        .unwrap_or(false)
                })
                .unwrap_or(false)
        })
        .unwrap_or(false);

    // Task metadata summary reports explicit unavailable.
    let task_state = work.path("task-state");
    fs::create_dir_all(&task_state).map_err(|error| error.to_string())?;
    let task_args = vec![
        "verify".to_string(),
        TASK_FIXTURE.to_string(),
        "--state-dir".to_string(),
        task_state.to_string_lossy().into_owned(),
        "--recompute".to_string(),
        "--format".to_string(),
        "json".to_string(),
        "--quiet".to_string(),
    ];
    let task_output = run_bounded(repo, bin, &task_args, &[], 20_000)?;
    let task_doc = parse_json_text(&task_output.stdout_text())?;
    let task_math = task_doc
        .get("mathematical_progress")
        .cloned()
        .unwrap_or(Json::Null);
    let task_unavailable = task_math.get("available").and_then(Json::as_bool) == Some(false)
        && task_math.get("determinacy").and_then(Json::as_str) == Some("unavailable")
        && task_math
            .get("unavailable_reason")
            .and_then(Json::as_str)
            .is_some_and(|reason| reason.contains("no proof obligations"));

    let checks = vec![
        check(
            "all_documents_have_mathematical_progress",
            all_docs_have_math,
            "every NDJSON event and the completion report carry mathematical_progress",
        ),
        check(
            "event_and_report_math_fields_match",
            fields_match,
            "event and report mathematical_progress objects expose the same field names",
        ),
        check(
            "real_stage_operation_reported",
            saw_operation,
            &format!("sample_operation={sample_operation:?}"),
        ),
        check(
            "real_stage_achievement_reported",
            saw_achievement,
            &format!("sample_achievement={sample_achievement:?}"),
        ),
        check(
            "determinacy_reported",
            saw_determinate,
            "at least one certificate event reports determinacy=determinate",
        ),
        check(
            "report_final_achievement",
            report_final_achievement,
            "completion report exposes the final verified achievement",
        ),
        check(
            "stall_fault_injection_sets_progress_stopped",
            stall_ok,
            "delay/stall fault injection emits stall with progress_stopped and threshold",
        ),
        check(
            "spinner_and_stall_never_advance_math",
            progress_truthfulness,
            "spinner-only frames do not advance math; stall has no spinner/bar",
        ),
        check(
            "reuse_unavailable_with_reason",
            reuse_unavailable,
            &format!("execution_reuse.decision={reuse_decision:?}"),
        ),
        check(
            "reuse_journal_unavailable_with_reason",
            reuse_journal_unavailable,
            "reused run journal events report mathematical_progress unavailable with reason",
        ),
        check(
            "task_target_unavailable_with_reason",
            task_unavailable,
            "task metadata summary reports no proof obligations",
        ),
    ];
    let (checks_arr, passed, total, all_passed) = checks_json(&checks);
    Ok(Json::object([
        (
            "all_documents_have_mathematical_progress",
            jb(all_docs_have_math),
        ),
        ("event_and_report_math_fields_match", jb(fields_match)),
        ("real_stage_operation_reported", jb(saw_operation)),
        ("real_stage_achievement_reported", jb(saw_achievement)),
        ("determinacy_reported", jb(saw_determinate)),
        ("report_final_achievement", jb(report_final_achievement)),
        ("stall_fault_injection_sets_progress_stopped", jb(stall_ok)),
        ("reuse_unavailable_with_reason", jb(reuse_unavailable)),
        (
            "reuse_journal_unavailable_with_reason",
            jb(reuse_journal_unavailable),
        ),
        ("task_target_unavailable_with_reason", jb(task_unavailable)),
        ("sample_operation", js(&sample_operation)),
        ("sample_achievement", js(&sample_achievement)),
        ("reuse_decision", js(reuse_decision)),
        (
            "stall_result",
            opt_u64(stall_output.code.map(|code| code as u64)),
        ),
        ("checks", checks_arr),
        ("checks_passed", jn(passed as f64)),
        ("checks_total", jn(total as f64)),
        ("all_passed", jb(all_passed)),
    ]))
}

pub fn measure_eta_calibration_checks(repo: &Path, bin: &Path, runs: u32) -> Result<Json, String> {
    let runs = runs.max(2);
    let work = WorkDir::new("eta")?;
    let state = work.path("state");
    fs::create_dir_all(&state).map_err(|error| error.to_string())?;
    let state_text = state.to_string_lossy().into_owned();
    let delays = [0u64, 4, 8];
    for index in 0..runs {
        let delay = delays[(index as usize) % delays.len()].to_string();
        let args = vec![
            "verify".to_string(),
            CERT_FIXTURE.to_string(),
            "--state-dir".to_string(),
            state_text.clone(),
            "--recompute".to_string(),
            "--format".to_string(),
            "json".to_string(),
            "--quiet".to_string(),
        ];
        let output = run_bounded(
            repo,
            bin,
            &args,
            &[("TEKMERION_TEST_PHASE_DELAY_MS", &delay)],
            20_000,
        )?;
        if output.timed_out || output.code != Some(0) {
            return Err(format!(
                "eta calibration verify run {} failed: code={:?} stderr={}",
                index,
                output.code,
                output.stderr_text()
            ));
        }
    }
    let profiles_path = state.join("profiles.json");
    let store = ProfileStore::load(&profiles_path)?;
    let evaluation = evaluate_heldout(&store);
    let again = evaluate_heldout(&store);
    let deterministic = json::encode(&evaluation) == json::encode(&again);
    let holdout_samples = evaluation
        .get("holdout_samples")
        .and_then(Json::as_u64)
        .unwrap_or(0);
    let total_samples = evaluation
        .get("total_samples")
        .and_then(Json::as_u64)
        .unwrap_or(0);
    let duration = evaluation.get("duration").cloned().unwrap_or(Json::Null);
    let duration_available = duration.get("available").and_then(Json::as_bool) == Some(true);
    let mae = duration.get("mae_ms").and_then(Json::as_f64);
    let relative = duration
        .get("mean_abs_relative_error")
        .and_then(Json::as_f64);
    let coverage = duration.get("interval_coverage").and_then(Json::as_f64);
    let resource = evaluation
        .get("resource_exhaustion")
        .cloned()
        .unwrap_or(Json::Null);
    let brier = resource.get("brier_score").and_then(Json::as_f64);
    let note = evaluation
        .get("note")
        .and_then(Json::as_str)
        .unwrap_or("")
        .to_string();
    let sample_count_sufficient = holdout_samples >= MIN_CALIBRATION_HOLDOUT_SAMPLES;
    let limitation = if holdout_samples < MIN_CALIBRATION_HOLDOUT_SAMPLES {
        format!(
            "held-out sample count is {} (<10); metrics are measured on a small deterministic holdout and are not a claim of calibrated certainty",
            holdout_samples
        )
    } else {
        format!("held-out sample count is {} (>=10)", holdout_samples)
    };
    let checks = vec![
        check(
            "holdout_executions_available",
            total_samples >= 2 && holdout_samples > 0,
            &format!(
                "total_samples={} holdout_samples={} runs={}",
                total_samples, holdout_samples, runs
            ),
        ),
        check(
            "evaluation_metrics_measured",
            duration_available && mae.is_some() && relative.is_some() && coverage.is_some(),
            &format!(
                "duration_available={} mae_ms={:?} mean_abs_relative_error={:?} interval_coverage={:?}",
                duration_available, mae, relative, coverage
            ),
        ),
        check(
            "evaluation_deterministic",
            deterministic,
            "evaluate_heldout output is byte-identical across two calls",
        ),
        check(
            "sample_count_limitation_disclosed",
            note.contains("held-out sample count") || holdout_samples >= 10,
            &format!("note={note:?}"),
        ),
    ];
    let (checks_arr, passed, total, all_passed) = checks_json(&checks);
    Ok(Json::object([
        (
            "source",
            js("evaluate_heldout on a ProfileStore populated by real tekmerion verify executions"),
        ),
        ("profiles_path", js(&profiles_path.to_string_lossy())),
        ("runs", jn(runs as f64)),
        (
            "profiles",
            evaluation.get("profiles").cloned().unwrap_or(Json::Null),
        ),
        ("total_samples", jn(total_samples as f64)),
        (
            "train_samples",
            evaluation
                .get("train_samples")
                .cloned()
                .unwrap_or(Json::Null),
        ),
        ("holdout_samples", jn(holdout_samples as f64)),
        (
            "minimum_holdout_samples",
            jn(MIN_CALIBRATION_HOLDOUT_SAMPLES as f64),
        ),
        ("sample_count_sufficient", jb(sample_count_sufficient)),
        ("limitation", js(&limitation)),
        ("evaluation_note", js(&note)),
        ("duration_available", jb(duration_available)),
        ("duration_mae_ms", opt_f64(mae)),
        ("duration_mean_abs_relative_error", opt_f64(relative)),
        ("interval_coverage", opt_f64(coverage)),
        (
            "interval_evaluated",
            duration
                .get("interval_evaluated")
                .cloned()
                .unwrap_or(Json::Null),
        ),
        ("resource_exhausted_brier_score", opt_f64(brier)),
        (
            "resource_exhausted_evaluated",
            resource.get("evaluated").cloned().unwrap_or(Json::Null),
        ),
        ("evaluation", evaluation),
        ("checks", checks_arr),
        ("checks_passed", jn(passed as f64)),
        ("checks_total", jn(total as f64)),
        ("all_passed", jb(all_passed)),
    ]))
}

fn run_signal_case(
    repo: &Path,
    bin: &Path,
    args: &[String],
    env: &[(&str, &str)],
    state_dir: &Path,
    signal: i32,
    timeout_ms: u64,
) -> Result<ChildOutput, String> {
    let mut command = Command::new(bin);
    configure_child_in(&mut command, repo, env);
    command
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let start = Instant::now();
    let mut child = command
        .spawn()
        .map_err(|error| format!("spawn signal child: {error}"))?;
    let pid = child.id() as i32;
    let mut stdout = child.stdout.take().ok_or("missing stdout")?;
    let mut stderr = child.stderr.take().ok_or("missing stderr")?;
    let out_handle = thread::spawn(move || {
        let mut buffer = Vec::new();
        let _ = stdout.read_to_end(&mut buffer);
        buffer
    });
    let err_handle = thread::spawn(move || {
        let mut buffer = Vec::new();
        let _ = stderr.read_to_end(&mut buffer);
        buffer
    });
    let runs_dir = state_dir.join("runs");
    let wait_start = Instant::now();
    while wait_start.elapsed() < Duration::from_secs(3) {
        if fs::read_dir(&runs_dir)
            .map(|mut entries| entries.next().is_some())
            .unwrap_or(false)
        {
            break;
        }
        thread::sleep(Duration::from_millis(5));
    }
    thread::sleep(Duration::from_millis(60));
    // SAFETY: sending a signal to our own child process.
    unsafe {
        libc::kill(pid, signal);
    }
    let deadline = Instant::now() + Duration::from_millis(timeout_ms.max(1));
    let mut timed_out = false;
    let status = loop {
        match child
            .try_wait()
            .map_err(|error| format!("wait signal child: {error}"))?
        {
            Some(status) => break Some(status),
            None => {
                if Instant::now() >= deadline {
                    let _ = child.kill();
                    let _ = child.wait();
                    timed_out = true;
                    break None;
                }
                thread::sleep(Duration::from_millis(5));
            }
        }
    };
    let stdout = out_handle.join().unwrap_or_default();
    let stderr = err_handle.join().unwrap_or_default();
    Ok(ChildOutput {
        code: status.and_then(|s| s.code()),
        stdout,
        stderr,
        timed_out,
        elapsed_ms: start.elapsed().as_secs_f64() * 1000.0,
    })
}

pub fn measure_cancellation_checks(repo: &Path, bin: &Path) -> Result<Json, String> {
    let work = WorkDir::new("cancellation")?;
    struct CaseResult {
        name: &'static str,
        mechanism: &'static str,
        exit_code: Option<i32>,
        timed_out: bool,
        elapsed_ms: f64,
        expected_exit: i32,
        checks: Vec<Json>,
        passed: bool,
    }
    let mut cases = Vec::new();

    // Timeout budget at a stage boundary.
    let timeout_state = work.path("timeout");
    fs::create_dir_all(&timeout_state).map_err(|error| error.to_string())?;
    let timeout_args = vec![
        "verify".to_string(),
        CERT_FIXTURE.to_string(),
        "--state-dir".to_string(),
        timeout_state.to_string_lossy().into_owned(),
        "--recompute".to_string(),
        "--timeout".to_string(),
        "30ms".to_string(),
        "--format".to_string(),
        "json".to_string(),
        "--quiet".to_string(),
    ];
    let timeout_output = run_bounded(
        repo,
        bin,
        &timeout_args,
        &[("TEKMERION_TEST_PHASE_DELAY_MS", "120")],
        10_000,
    )?;
    let timeout_doc = parse_json_text(&timeout_output.stdout_text()).unwrap_or(Json::Null);
    let timeout_checks = vec![
        check(
            "timeout_exit_resource_exhausted",
            timeout_output.code == Some(8),
            &format!("exit_code={:?}", timeout_output.code),
        ),
        check(
            "timeout_verdict_resource_exhausted",
            timeout_doc.get("verdict").and_then(Json::as_str) == Some("resource-exhausted"),
            &format!(
                "verdict={:?}",
                timeout_doc.get("verdict").and_then(Json::as_str)
            ),
        ),
        check(
            "timeout_not_mathematical_disproof",
            timeout_doc
                .get("mathematical_disproof")
                .and_then(Json::as_bool)
                == Some(false),
            "mathematical_disproof must be false on budget exhaustion",
        ),
    ];
    let timeout_passed = timeout_checks
        .iter()
        .all(|item| item.get("passed").and_then(Json::as_bool) == Some(true));
    cases.push(CaseResult {
        name: "timeout-budget",
        mechanism: "--timeout 30ms with injected stage delay",
        exit_code: timeout_output.code,
        timed_out: timeout_output.timed_out,
        elapsed_ms: timeout_output.elapsed_ms,
        expected_exit: 8,
        checks: timeout_checks,
        passed: timeout_passed,
    });

    // SIGINT and SIGTERM at a stage boundary.
    for (name, signal) in [("sigint", libc::SIGINT), ("sigterm", libc::SIGTERM)] {
        let state = work.path(name);
        fs::create_dir_all(&state).map_err(|error| error.to_string())?;
        let args = vec![
            "verify".to_string(),
            CERT_FIXTURE.to_string(),
            "--state-dir".to_string(),
            state.to_string_lossy().into_owned(),
            "--recompute".to_string(),
            "--format".to_string(),
            "json".to_string(),
            "--quiet".to_string(),
        ];
        let output = run_signal_case(
            repo,
            bin,
            &args,
            &[("TEKMERION_TEST_PHASE_DELAY_MS", "150")],
            &state,
            signal,
            5000,
        )?;
        let doc = parse_json_text(&output.stdout_text()).unwrap_or(Json::Null);
        let journal_present = fs::read_dir(state.join("runs"))
            .map(|mut entries| entries.next().is_some())
            .unwrap_or(false);
        let checks = vec![
            check(
                "signal_exit_interrupted",
                !output.timed_out && output.code == Some(7),
                &format!("exit_code={:?} timed_out={}", output.code, output.timed_out),
            ),
            check(
                "signal_verdict_interrupted",
                doc.get("verdict").and_then(Json::as_str) == Some("interrupted"),
                &format!("verdict={:?}", doc.get("verdict").and_then(Json::as_str)),
            ),
            check(
                "signal_not_mathematical_disproof",
                doc.get("mathematical_disproof").and_then(Json::as_bool) == Some(false),
                "mathematical_disproof must be false on interruption",
            ),
            check(
                "signal_journal_recorded",
                journal_present,
                "run journal directory recorded before exit",
            ),
        ];
        let passed = checks
            .iter()
            .all(|item| item.get("passed").and_then(Json::as_bool) == Some(true));
        cases.push(CaseResult {
            name: if name == "sigint" {
                "sigint"
            } else {
                "sigterm"
            },
            mechanism: "libc::kill at a consistent stage boundary",
            exit_code: output.code,
            timed_out: output.timed_out,
            elapsed_ms: output.elapsed_ms,
            expected_exit: 7,
            checks,
            passed,
        });
    }

    // Pause at a supported boundary.
    let pause_state = work.path("pause");
    fs::create_dir_all(&pause_state).map_err(|error| error.to_string())?;
    let pause_args = vec![
        "verify".to_string(),
        CERT_FIXTURE.to_string(),
        "--state-dir".to_string(),
        pause_state.to_string_lossy().into_owned(),
        "--recompute".to_string(),
        "--pause-after".to_string(),
        "load_semantics".to_string(),
        "--format".to_string(),
        "json".to_string(),
        "--quiet".to_string(),
    ];
    let pause_output = run_bounded(repo, bin, &pause_args, &[], 10_000)?;
    let pause_doc = parse_json_text(&pause_output.stdout_text()).unwrap_or(Json::Null);
    let pause_checks = vec![
        check(
            "pause_exit_zero",
            !pause_output.timed_out && pause_output.code == Some(0),
            &format!("exit_code={:?}", pause_output.code),
        ),
        check(
            "pause_schema_paused",
            pause_doc.get("schema").and_then(Json::as_str) == Some("tekmerion.run-pause/1"),
            &format!(
                "schema={:?}",
                pause_doc.get("schema").and_then(Json::as_str)
            ),
        ),
        check(
            "pause_resumable",
            pause_doc
                .get("resume_command")
                .and_then(Json::as_str)
                .is_some_and(|command| command.contains("runs resume")),
            "pause document carries a supported resume command",
        ),
    ];
    let pause_passed = pause_checks
        .iter()
        .all(|item| item.get("passed").and_then(Json::as_bool) == Some(true));
    cases.push(CaseResult {
        name: "pause-boundary",
        mechanism: "--pause-after load_semantics",
        exit_code: pause_output.code,
        timed_out: pause_output.timed_out,
        elapsed_ms: pause_output.elapsed_ms,
        expected_exit: 0,
        checks: pause_checks,
        passed: pause_passed,
    });

    let mut all_checks = Vec::new();
    let mut cases_json = Vec::new();
    let mut all_passed = true;
    for case in &cases {
        all_passed &= case.passed;
        let case_checks_arr = Json::Arr(case.checks.clone());
        cases_json.push(Json::object([
            ("name", js(case.name)),
            ("mechanism", js(case.mechanism)),
            ("exit_code", opt_u64(case.exit_code.map(|code| code as u64))),
            ("expected_exit", jn(case.expected_exit as f64)),
            ("timed_out", jb(case.timed_out)),
            ("elapsed_ms", jn(round3(case.elapsed_ms))),
            ("passed", jb(case.passed)),
            ("checks", case_checks_arr),
        ]));
        for item in &case.checks {
            let id = format!(
                "{}_{}",
                case.name,
                item.get("id").and_then(Json::as_str).unwrap_or("check")
            );
            let passed = item.get("passed").and_then(Json::as_bool) == Some(true);
            let detail = item.get("detail").and_then(Json::as_str).unwrap_or("");
            all_checks.push(check(&id, passed, detail));
        }
    }
    let (checks_arr, passed, total, checks_all) = checks_json(&all_checks);
    Ok(Json::object([
        ("cases", Json::Arr(cases_json)),
        ("cases_total", jn(cases.len() as f64)),
        (
            "cases_passed",
            jn(cases.iter().filter(|case| case.passed).count() as f64),
        ),
        ("checks", checks_arr),
        ("checks_passed", jn(passed as f64)),
        ("checks_total", jn(total as f64)),
        ("all_passed", jb(all_passed && checks_all)),
    ]))
}

pub fn measure_replay_checks(repo: &Path, bin: &Path) -> Result<Json, String> {
    let work = WorkDir::new("replay")?;
    let state = work.path("state");
    fs::create_dir_all(&state).map_err(|error| error.to_string())?;
    let args = vec![
        "verify".to_string(),
        CERT_FIXTURE.to_string(),
        "--state-dir".to_string(),
        state.to_string_lossy().into_owned(),
        "--recompute".to_string(),
        "--format".to_string(),
        "json".to_string(),
        "--quiet".to_string(),
    ];
    let output = run_bounded(repo, bin, &args, &[], 20_000)?;
    if output.timed_out || output.code != Some(0) {
        return Err(format!(
            "replay verify failed: code={:?} stderr={}",
            output.code,
            output.stderr_text()
        ));
    }
    let report = parse_json_text(&output.stdout_text())?;
    let journal_path = report
        .get("evidence_persistence")
        .and_then(|p| p.get("journal_path"))
        .and_then(Json::as_str)
        .unwrap_or("")
        .to_string();
    let journal_present = !journal_path.is_empty() && Path::new(&journal_path).is_file();
    let mut schema_valid = journal_present;
    let mut events = Vec::new();
    let mut parse_error = String::new();
    if journal_present {
        match fs::read_to_string(&journal_path) {
            Ok(text) => match parse_ndjson(&text) {
                Ok(docs) => {
                    for doc in &docs {
                        if !validate_schema(repo, "schemas/tekmerion.execution-event.v1.json", doc)
                            .is_empty()
                        {
                            schema_valid = false;
                        }
                        match ExecutionEvent::from_json(doc) {
                            Ok(event) => events.push(event),
                            Err(error) => {
                                schema_valid = false;
                                parse_error = error;
                            }
                        }
                    }
                }
                Err(error) => {
                    schema_valid = false;
                    parse_error = error;
                }
            },
            Err(error) => {
                schema_valid = false;
                parse_error = error.to_string();
            }
        }
    }
    let replay_a = crate::tools::observability::replay_events(&events);
    let replay_b = crate::tools::observability::replay_events(&events);
    let (replay_doc, replay_ok, replay_error) = match (replay_a, replay_b) {
        (Ok(a), Ok(b)) => {
            let same = json::encode(&a) == json::encode(&b);
            (a, same, None)
        }
        (Err(error), _) | (_, Err(error)) => (Json::Null, false, Some(error)),
    };
    let event_count_matches =
        replay_doc.get("event_count").and_then(Json::as_u64) == Some(events.len() as u64);
    let completed_phases = replay_doc
        .get("completed_phases")
        .and_then(Json::as_array)
        .map(|items| !items.is_empty())
        .unwrap_or(false);
    let checks = vec![
        check(
            "journal_present_and_events_parsed",
            journal_present && !events.is_empty() && parse_error.is_empty(),
            &format!(
                "journal_present={} events={} parse_error={:?}",
                journal_present,
                events.len(),
                parse_error
            ),
        ),
        check(
            "journal_events_schema_valid",
            schema_valid,
            "every recorded journal event validates against tekmerion.execution-event/1",
        ),
        check(
            "deterministic_replay",
            replay_ok && replay_error.is_none(),
            &format!("replay_error={:?}", replay_error),
        ),
        check(
            "replay_event_count_matches",
            event_count_matches,
            &format!(
                "event_count={:?} journal_events={}",
                replay_doc.get("event_count").and_then(Json::as_u64),
                events.len()
            ),
        ),
        check(
            "replay_has_completed_phases",
            completed_phases,
            "replay reconstruction records completed phases",
        ),
    ];
    let (checks_arr, passed, total, all_passed) = checks_json(&checks);
    Ok(Json::object([
        ("deterministic", jb(replay_ok)),
        ("journal_present", jb(journal_present)),
        ("journal_events", jn(events.len() as f64)),
        ("journal_schema_valid", jb(schema_valid)),
        ("event_count_matches", jb(event_count_matches)),
        ("completed_phases_present", jb(completed_phases)),
        ("replay", replay_doc),
        ("checks", checks_arr),
        ("checks_passed", jn(passed as f64)),
        ("checks_total", jn(total as f64)),
        ("all_passed", jb(all_passed)),
    ]))
}

struct FailingRenderer {
    panic_on_event: bool,
}

impl Renderer for FailingRenderer {
    fn id(&self) -> &'static str {
        "failing"
    }

    fn on_event(&mut self, _event: &ExecutionEvent) -> Result<(), String> {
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

struct SilentRenderer;

impl Renderer for SilentRenderer {
    fn id(&self) -> &'static str {
        "silent"
    }

    fn on_event(&mut self, _event: &ExecutionEvent) -> Result<(), String> {
        Ok(())
    }

    fn on_report(&mut self, _report: &CompletionReport) -> Result<(), String> {
        Ok(())
    }

    fn on_diagnostic(&mut self, _level: &str, _message: &str) -> Result<(), String> {
        Ok(())
    }
}

fn run_with_renderer(
    repo: &Path,
    state: &Path,
    renderer: Box<dyn Renderer>,
) -> Result<Json, String> {
    fs::create_dir_all(state).map_err(|error| error.to_string())?;
    let mut opts = VerifyOptions::new(repo, state);
    opts.format = OutputFormat::Json;
    opts.quiet = true;
    opts.recompute = true;
    match execute_verification(opts, CERT_FIXTURE, SafeRenderer::new(renderer))
        .map_err(|error| error.message)?
    {
        RunOutcome::Completed(report) => Ok(report.to_json()),
        RunOutcome::Paused(_) => Err("unexpected pause".to_string()),
    }
}

pub fn measure_renderer_containment_checks(repo: &Path) -> Result<Json, String> {
    let work = WorkDir::new("containment")?;
    let silent_doc = run_with_renderer(repo, &work.path("silent"), Box::new(SilentRenderer))?;
    let error_doc = run_with_renderer(
        repo,
        &work.path("error"),
        Box::new(FailingRenderer {
            panic_on_event: false,
        }),
    )?;
    let previous_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(|_| {}));
    let panic_result = run_with_renderer(
        repo,
        &work.path("panic"),
        Box::new(FailingRenderer {
            panic_on_event: true,
        }),
    );
    std::panic::set_hook(previous_hook);
    let panic_doc = panic_result?;
    let projection_silent = semantic_projection(&silent_doc);
    let projection_error = semantic_projection(&error_doc);
    let projection_panic = semantic_projection(&panic_doc);
    let error_equal = json::encode(&projection_silent) == json::encode(&projection_error);
    let panic_equal = json::encode(&projection_silent) == json::encode(&projection_panic);
    let error_degraded = error_doc
        .get("renderer")
        .and_then(|r| r.get("degraded"))
        .and_then(Json::as_bool)
        == Some(true);
    let panic_degraded = panic_doc
        .get("renderer")
        .and_then(|r| r.get("degraded"))
        .and_then(Json::as_bool)
        == Some(true);
    let verdict_preserved = ["silent", "error", "panic"].iter().all(|name| {
        let doc = match *name {
            "silent" => &silent_doc,
            "error" => &error_doc,
            _ => &panic_doc,
        };
        doc.get("verdict").and_then(Json::as_str) == Some("verified")
            && doc.get("exit_code").and_then(Json::as_u64) == Some(0)
    });
    let checks = vec![
        check(
            "error_renderer_degraded",
            error_degraded,
            "SafeRenderer records degraded=true on a failing renderer",
        ),
        check(
            "error_renderer_projection_equal",
            error_equal,
            "failing renderer does not change semantic completion-report projection",
        ),
        check(
            "panic_renderer_degraded",
            panic_degraded,
            "SafeRenderer catches renderer panics and records degraded=true",
        ),
        check(
            "panic_renderer_projection_equal",
            panic_equal,
            "renderer panic does not change semantic completion-report projection",
        ),
        check(
            "verdict_preserved",
            verdict_preserved,
            "verdict remains verified/exit 0 for all renderer modes",
        ),
    ];
    let (checks_arr, passed, total, all_passed) = checks_json(&checks);
    Ok(Json::object([
        ("error_renderer_degraded", jb(error_degraded)),
        ("panic_renderer_degraded", jb(panic_degraded)),
        ("error_projection_equal", jb(error_equal)),
        ("panic_projection_equal", jb(panic_equal)),
        ("verdict_preserved", jb(verdict_preserved)),
        ("checks", checks_arr),
        ("checks_passed", jn(passed as f64)),
        ("checks_total", jn(total as f64)),
        ("all_passed", jb(all_passed)),
    ]))
}

pub fn measure_pipe_safety_checks(repo: &Path, bin: &Path) -> Result<Json, String> {
    let work = WorkDir::new("pipe")?;
    let state = work.path("state");
    fs::create_dir_all(&state).map_err(|error| error.to_string())?;
    let state_text = state.to_string_lossy().into_owned();
    let mut checks = Vec::new();

    // Closed pipe stdout: EPIPE must not abort or panic.
    let mut fds = [0i32; 2];
    // SAFETY: pipe(2) fills a two-element array; fds[1] is moved into Stdio.
    let pipe_rc = unsafe { libc::pipe(fds.as_mut_ptr()) };
    if pipe_rc != 0 {
        return Err("pipe() failed".to_string());
    }
    // SAFETY: close the read end so writes receive EPIPE.
    unsafe {
        libc::close(fds[0]);
    }
    let mut command = Command::new(bin);
    configure_child_in(&mut command, repo, &[]);
    command
        .args([
            "verify",
            CERT_FIXTURE,
            "--state-dir",
            &state_text,
            "--recompute",
            "--format",
            "json",
            "--quiet",
        ])
        .stdin(Stdio::null())
        .stdout(Stdio::from(unsafe { File::from_raw_fd(fds[1]) }))
        .stderr(Stdio::piped());
    let child = command
        .spawn()
        .map_err(|error| format!("spawn closed-pipe child: {error}"))?;
    let output = child
        .wait_with_output()
        .map_err(|error| format!("wait closed-pipe child: {error}"))?;
    let stderr = String::from_utf8_lossy(&output.stderr).into_owned();
    checks.push(check(
        "closed_pipe_exit_zero",
        output.status.code() == Some(0),
        &format!("exit_code={:?}", output.status.code()),
    ));
    checks.push(check(
        "closed_pipe_no_panic",
        !stderr.contains("panicked at"),
        "closed pipe stdout does not panic",
    ));

    // /dev/full stdout: ENOSPC does not change the verdict or panic.
    if Path::new("/dev/full").exists() {
        let full = OpenOptions::new()
            .write(true)
            .open("/dev/full")
            .map_err(|error| format!("open /dev/full: {error}"))?;
        let mut command = Command::new(bin);
        configure_child_in(&mut command, repo, &[]);
        command
            .args([
                "verify",
                CERT_FIXTURE,
                "--state-dir",
                &state_text,
                "--recompute",
                "--format",
                "json",
                "--quiet",
            ])
            .stdin(Stdio::null())
            .stdout(Stdio::from(full))
            .stderr(Stdio::piped());
        let child = command
            .spawn()
            .map_err(|error| format!("spawn /dev/full child: {error}"))?;
        let output = child
            .wait_with_output()
            .map_err(|error| format!("wait /dev/full child: {error}"))?;
        let stderr = String::from_utf8_lossy(&output.stderr).into_owned();
        checks.push(check(
            "dev_full_exit_zero",
            output.status.code() == Some(0),
            &format!("exit_code={:?}", output.status.code()),
        ));
        checks.push(check(
            "dev_full_no_panic",
            !stderr.contains("panicked at"),
            "write failure on stdout does not panic",
        ));
    }

    // Slow/failing consumer: renderer writes return Err and are contained.
    struct FailingWriter;
    impl Write for FailingWriter {
        fn write(&mut self, _buf: &[u8]) -> std::io::Result<usize> {
            Err(std::io::Error::new(
                std::io::ErrorKind::BrokenPipe,
                "fixture slow consumer refused write",
            ))
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }
    let report = fixture_report();
    let before = json::encode(&report.to_json());
    let event = fixture_event(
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
    let mut safe = SafeRenderer::new(Box::new(HumanRenderer::with_writers(
        render_options(Presentation::Compact, false, true, 80),
        Box::new(Capture(Arc::new(Mutex::new(Vec::new())))),
        Box::new(FailingWriter),
    )));
    safe.on_event(&event);
    let degraded = safe.degraded().is_some();
    safe.on_report(&report);
    let unchanged = before == json::encode(&report.to_json());
    checks.push(check(
        "slow_consumer_renderer_contained",
        degraded && unchanged && report.verdict == Verdict::Verified,
        &format!(
            "degraded={} report_unchanged={} verdict={}",
            degraded,
            unchanged,
            report.verdict.as_str()
        ),
    ));

    let (checks_arr, passed, total, all_passed) = checks_json(&checks);
    Ok(Json::object([
        ("checks", checks_arr),
        ("checks_passed", jn(passed as f64)),
        ("checks_total", jn(total as f64)),
        ("all_passed", jb(all_passed)),
    ]))
}

pub fn measure_diagnostics_checks(repo: &Path, bin: &Path) -> Result<Json, String> {
    let work = WorkDir::new("diagnostics")?;
    let state = work.path("state");
    fs::create_dir_all(&state).map_err(|error| error.to_string())?;
    let state_text = state.to_string_lossy().into_owned();
    let diagnostic_keys = [
        "schema",
        "code",
        "id",
        "category",
        "summary",
        "outcome_class",
        "error_class",
        "what_happened",
        "where",
        "why",
        "what_remains_valid",
        "what_next",
    ];
    let cases: Vec<(&str, Vec<String>, i32, &str)> = vec![
        (
            "not-found",
            strings(&[
                "verify",
                "tests/fixtures/native/does_not_exist.cert",
                "--state-dir",
                &state_text,
                "--format",
                "json",
            ]),
            3,
            "not-found",
        ),
        (
            "unknown-command",
            strings(&["frobnicate", "--format", "json"]),
            4,
            "unknown-operation",
        ),
        (
            "unknown-command-suggestion",
            strings(&["verif", "--format", "json"]),
            4,
            "unknown-operation",
        ),
        (
            "unsupported-jobs",
            strings(&[
                "verify",
                CERT_FIXTURE,
                "--state-dir",
                &state_text,
                "--jobs",
                "2",
                "--format",
                "json",
            ]),
            5,
            "unsupported",
        ),
        (
            "invalid-presentation",
            strings(&[
                "verify",
                CERT_FIXTURE,
                "--presentation",
                "bogus",
                "--format",
                "json",
            ]),
            2,
            "invalid-input",
        ),
    ];
    let mut cases_json = Vec::new();
    let mut checks = Vec::new();
    for (name, args, expected_exit, expected_code) in cases {
        let output = run_bounded(repo, bin, &args, &[], 20_000)?;
        let doc = parse_json_text(&output.stdout_text()).unwrap_or(Json::Null);
        let schema_valid =
            validate_schema(repo, "schemas/tekmerion.cli-error.v1.json", &doc).is_empty();
        let exit_ok = output.code == Some(expected_exit);
        let code_ok = doc.get("code").and_then(Json::as_str) == Some(expected_code);
        let diagnostic = doc.get("diagnostic").cloned().unwrap_or(Json::Null);
        let diagnostic_complete = diagnostic_keys
            .iter()
            .all(|key| diagnostic.get(key).is_some());
        let recovery = doc.get("recovery").and_then(Json::as_str);
        let recovery_command = doc.get("recovery_command").and_then(Json::as_str);
        let recovery_command_valid = recovery_command
            .map(|command| diagnostics::validate_recovery_command(command).is_ok())
            .unwrap_or(true);
        let next_actions_present = doc
            .get("next_actions")
            .and_then(Json::as_array)
            .is_some_and(|items| !items.is_empty());
        let suggestion_ok = if name == "unknown-command-suggestion" {
            recovery.is_some_and(|text| text.contains("verify"))
        } else {
            true
        };
        let passed = !output.timed_out
            && schema_valid
            && exit_ok
            && code_ok
            && diagnostic_complete
            && recovery_command_valid
            && next_actions_present
            && suggestion_ok;
        let detail = format!(
            "exit_code={:?} expected_exit={} code={:?} schema_valid={} diagnostic_complete={} recovery_command_valid={} next_actions={} suggestion_ok={}",
            output.code,
            expected_exit,
            doc.get("code").and_then(Json::as_str),
            schema_valid,
            diagnostic_complete,
            recovery_command_valid,
            next_actions_present,
            suggestion_ok
        );
        checks.push(check(
            &format!("case_{}", name.replace('-', "_")),
            passed,
            &detail,
        ));
        cases_json.push(Json::object([
            ("name", js(name)),
            ("expected_exit", jn(expected_exit as f64)),
            ("exit_code", opt_u64(output.code.map(|code| code as u64))),
            ("expected_error_code", js(expected_code)),
            (
                "error_code",
                opt_str(doc.get("code").and_then(Json::as_str)),
            ),
            ("schema_valid", jb(schema_valid)),
            ("diagnostic_complete", jb(diagnostic_complete)),
            ("recovery_command", opt_str(recovery_command)),
            ("recovery_command_valid", jb(recovery_command_valid)),
            ("next_actions_present", jb(next_actions_present)),
            ("suggestion_ok", jb(suggestion_ok)),
            ("passed", jb(passed)),
        ]));
    }
    let (checks_arr, passed, total, all_passed) = checks_json(&checks);
    Ok(Json::object([
        ("cases", Json::Arr(cases_json)),
        ("cases_total", jn(total as f64)),
        ("cases_passed", jn(passed as f64)),
        (
            "five_question_diagnostic_keys",
            Json::Arr(diagnostic_keys.iter().map(|k| js(k)).collect()),
        ),
        ("checks", checks_arr),
        ("checks_passed", jn(passed as f64)),
        ("checks_total", jn(total as f64)),
        ("all_passed", jb(all_passed)),
    ]))
}

pub fn measure_agent_contract_checks(repo: &Path, bin: &Path) -> Result<Json, String> {
    let work = WorkDir::new("agent-contract")?;
    let state = work.path("state");
    fs::create_dir_all(&state).map_err(|error| error.to_string())?;
    let state_text = state.to_string_lossy().into_owned();
    let mut checks = Vec::new();
    let mut details = Vec::new();

    // Capabilities: schema, inventory, authority and deterministic repeat.
    let caps_args = strings(&["capabilities", "--format", "json"]);
    let caps_one = run_bounded(repo, bin, &caps_args, &[], 20_000)?;
    let caps_two = run_bounded(repo, bin, &caps_args, &[], 20_000)?;
    let caps_doc = parse_json_text(&caps_one.stdout_text()).unwrap_or(Json::Null);
    let caps_schema_ok = validate_schema(
        repo,
        "schemas/tekmerion.capabilities-cli.v1.json",
        &caps_doc,
    )
    .is_empty()
        && validate_schema(
            repo,
            "schemas/tekmerion.capabilities-result.v1.json",
            &caps_doc,
        )
        .is_empty();
    let caps_inventory_ok = caps_doc
        .get("schemas")
        .and_then(Json::as_array)
        .map(|items| {
            items.iter().all(|item| {
                item.get("present").and_then(Json::as_bool) == Some(true)
                    && item.get("matches_canonical").and_then(Json::as_bool) == Some(true)
            }) && items.iter().any(|item| {
                item.get("id").and_then(Json::as_str) == Some(QUALITY_SCHEMA)
                    && item.get("present").and_then(Json::as_bool) == Some(true)
                    && item.get("matches_canonical").and_then(Json::as_bool) == Some(true)
            })
        })
        .unwrap_or(false);
    let caps_authority_ok = caps_doc
        .get("authority")
        .and_then(|a| a.get("python_invoked"))
        .and_then(Json::as_bool)
        == Some(false)
        && caps_doc
            .get("authority")
            .and_then(|a| a.get("network"))
            .and_then(Json::as_bool)
            == Some(false)
        && caps_doc.get("trust_boundary").is_some()
        && caps_doc.get("ai_contract").is_some()
        && caps_doc.get("outcome_taxonomy").is_some();
    let caps_deterministic = caps_one.stdout == caps_two.stdout && caps_one.code == Some(0);
    checks.push(check(
        "capabilities_schema_and_inventory_valid",
        caps_schema_ok && caps_inventory_ok,
        &format!(
            "schema_ok={} inventory_ok={} quality_schema_present={}",
            caps_schema_ok, caps_inventory_ok, caps_inventory_ok
        ),
    ));
    checks.push(check(
        "capabilities_authority_and_determinism",
        caps_authority_ok && caps_deterministic,
        &format!(
            "authority_ok={} deterministic={}",
            caps_authority_ok, caps_deterministic
        ),
    ));
    details.push(Json::object([
        ("name", js("capabilities")),
        ("schema_valid", jb(caps_schema_ok)),
        ("inventory_complete", jb(caps_inventory_ok)),
        ("authority_truthful", jb(caps_authority_ok)),
        ("deterministic", jb(caps_deterministic)),
    ]));

    // Machine-readable help for command and general help.
    let help_general = run_bounded(repo, bin, &strings(&["help", "--json"]), &[], 20_000)?;
    let help_general_doc = parse_json_text(&help_general.stdout_text()).unwrap_or(Json::Null);
    let commands = help_general_doc
        .get("commands")
        .and_then(Json::as_array)
        .map(|items| items.to_vec())
        .unwrap_or_default();
    let required_commands = [
        "verify",
        "check",
        "explain",
        "inspect",
        "status",
        "coverage",
        "runs",
        "diff",
        "doctor",
        "completion",
        "capabilities",
        "search",
        "schema",
        "help",
        "bench",
        "impact",
        "evidence",
    ];
    let help_commands_ok = required_commands.iter().all(|name| {
        commands
            .iter()
            .any(|item| item.get("name").and_then(Json::as_str) == Some(*name))
    });
    let help_verify = run_bounded(
        repo,
        bin,
        &strings(&["help", "verify", "--json"]),
        &[],
        20_000,
    )?;
    let help_verify_doc = parse_json_text(&help_verify.stdout_text()).unwrap_or(Json::Null);
    let help_verify_ok = help_verify_doc
        .get("options")
        .and_then(Json::as_array)
        .is_some()
        && help_verify_doc
            .get("notes")
            .and_then(Json::as_array)
            .is_some()
        && help_verify_doc
            .get("related_commands")
            .and_then(Json::as_array)
            .is_some()
        && help_verify_doc.get("exit_codes").is_some()
        && help_verify_doc
            .get("options")
            .and_then(Json::as_array)
            .map(|items| {
                items
                    .iter()
                    .filter_map(Json::as_str)
                    .any(|text| text.contains("--presentation"))
            })
            .unwrap_or(false);
    checks.push(check(
        "machine_readable_help_complete",
        help_commands_ok && help_verify_ok,
        &format!(
            "commands_present={} verify_options_notes_related_exit_codes={}",
            help_commands_ok, help_verify_ok
        ),
    ));
    details.push(Json::object([
        ("name", js("help-json")),
        ("commands_ok", jb(help_commands_ok)),
        ("verify_help_ok", jb(help_verify_ok)),
    ]));

    // Completion scripts for three shells.
    let mut completion_ok = true;
    let mut completion_bytes = BTreeMap::new();
    for shell in ["bash", "zsh", "fish"] {
        let output = run_bounded(repo, bin, &strings(&["completion", shell]), &[], 20_000)?;
        let text = output.stdout_text();
        let ok = output.code == Some(0)
            && !text.trim().is_empty()
            && text.contains("verify")
            && text.contains("coverage");
        completion_ok &= ok;
        completion_bytes.insert(shell.to_string(), text.len() as u64);
    }
    checks.push(check(
        "shell_completion_scripts_available",
        completion_ok,
        &format!("shells=bash,zsh,fish ok={completion_ok}"),
    ));
    details.push(Json::object([
        ("name", js("completion")),
        ("ok", jb(completion_ok)),
        (
            "bytes",
            Json::Obj(
                completion_bytes
                    .iter()
                    .map(|(shell, bytes)| (shell.clone(), jn(*bytes as f64)))
                    .collect(),
            ),
        ),
    ]));

    // Schema list includes committed quality schemas and validates JSON.
    let schema_list_args = strings(&["schema", "--format", "json"]);
    let schema_output = run_bounded(repo, bin, &schema_list_args, &[], 20_000)?;
    let schema_doc = parse_json_text(&schema_output.stdout_text()).unwrap_or(Json::Null);
    let schema_items = schema_doc
        .get("schemas")
        .and_then(Json::as_array)
        .map(|items| items.to_vec())
        .unwrap_or_default();
    let schema_list_ok = schema_items.len() >= 22
        && [
            "tekmerion.cli-quality.v1.json",
            "tekmerion.cli-scorecard.v1.json",
        ]
        .iter()
        .all(|filename| {
            schema_items.iter().any(|item| {
                item.get("filename").and_then(Json::as_str) == Some(*filename)
                    && item.get("valid_json").and_then(Json::as_bool) == Some(true)
            })
        });
    checks.push(check(
        "schema_list_includes_quality_schemas",
        schema_list_ok,
        &format!(
            "schema_count={} quality_schemas_valid={}",
            schema_items.len(),
            schema_list_ok
        ),
    ));
    details.push(Json::object([
        ("name", js("schema-list")),
        ("schema_count", jn(schema_items.len() as f64)),
        ("quality_schemas_present", jb(schema_list_ok)),
    ]));

    // Verify schema reference flag.
    let schema_ref = run_bounded(
        repo,
        bin,
        &strings(&["verify", "--schema", "--json"]),
        &[],
        20_000,
    )?;
    let schema_ref_doc = parse_json_text(&schema_ref.stdout_text()).unwrap_or(Json::Null);
    let schema_ref_ok = schema_ref.code == Some(0)
        && schema_ref_doc.get("available").and_then(Json::as_bool) == Some(true)
        && schema_ref_doc.get("command").and_then(Json::as_str) == Some("verify");
    checks.push(check(
        "verify_schema_reference_available",
        schema_ref_ok,
        &format!(
            "exit_code={:?} available={:?} command={:?}",
            schema_ref.code,
            schema_ref_doc.get("available").and_then(Json::as_bool),
            schema_ref_doc.get("command").and_then(Json::as_str)
        ),
    ));
    details.push(Json::object([
        ("name", js("verify-schema")),
        ("available", jb(schema_ref_ok)),
    ]));

    // Summary/fields semantic projection and bounded output control.
    let full_args = vec![
        "verify".to_string(),
        CERT_FIXTURE.to_string(),
        "--state-dir".to_string(),
        state_text.clone(),
        "--recompute".to_string(),
        "--format".to_string(),
        "json".to_string(),
        "--quiet".to_string(),
    ];
    let full = run_bounded(repo, bin, &full_args, &[], 20_000)?;
    let full_doc = parse_json_text(&full.stdout_text()).unwrap_or(Json::Null);
    let summary_args = vec![
        "verify".to_string(),
        CERT_FIXTURE.to_string(),
        "--state-dir".to_string(),
        state_text.clone(),
        "--recompute".to_string(),
        "--format".to_string(),
        "json".to_string(),
        "--quiet".to_string(),
        "--summary".to_string(),
    ];
    let summary = run_bounded(repo, bin, &summary_args, &[], 20_000)?;
    let summary_doc = parse_json_text(&summary.stdout_text()).unwrap_or(Json::Null);
    let fields_args = vec![
        "verify".to_string(),
        CERT_FIXTURE.to_string(),
        "--state-dir".to_string(),
        state_text.clone(),
        "--recompute".to_string(),
        "--format".to_string(),
        "json".to_string(),
        "--quiet".to_string(),
        "--fields".to_string(),
        "verdict,obligations,mathematical_progress".to_string(),
    ];
    let fields = run_bounded(repo, bin, &fields_args, &[], 20_000)?;
    let fields_doc = parse_json_text(&fields.stdout_text()).unwrap_or(Json::Null);
    let summary_fields_ok = full.code == Some(0)
        && summary.code == Some(0)
        && fields.code == Some(0)
        && full_doc.get("verdict") == summary_doc.get("verdict")
        && full_doc.get("verdict") == fields_doc.get("verdict")
        && fields_doc.get("obligations").is_some()
        && fields_doc.get("mathematical_progress").is_some();
    checks.push(check(
        "summary_and_fields_preserve_semantics",
        summary_fields_ok,
        &format!(
            "full_verdict={:?} summary_verdict={:?} fields_verdict={:?}",
            full_doc.get("verdict").and_then(Json::as_str),
            summary_doc.get("verdict").and_then(Json::as_str),
            fields_doc.get("verdict").and_then(Json::as_str)
        ),
    ));
    details.push(Json::object([
        ("name", js("summary-fields")),
        ("ok", jb(summary_fields_ok)),
        ("summary_bytes", jn(summary.stdout.len() as f64)),
        ("fields_bytes", jn(fields.stdout.len() as f64)),
    ]));

    let bounded_args = vec![
        "verify".to_string(),
        CERT_FIXTURE.to_string(),
        "--state-dir".to_string(),
        state_text,
        "--recompute".to_string(),
        "--format".to_string(),
        "json".to_string(),
        "--quiet".to_string(),
        "--max-output-bytes".to_string(),
        "512".to_string(),
    ];
    let bounded = run_bounded(repo, bin, &bounded_args, &[], 20_000)?;
    let bounded_doc = parse_json_text(&bounded.stdout_text()).unwrap_or(Json::Null);
    let bounded_ok = bounded.code == Some(0)
        && bounded.stdout.len() <= 2048
        && (bounded_doc.get("schema").and_then(Json::as_str)
            == Some("tekmerion.truncated-output/1")
            || bounded_doc.get("truncated").and_then(Json::as_bool) == Some(true));
    checks.push(check(
        "bounded_output_control",
        bounded_ok,
        &format!(
            "exit_code={:?} stdout_bytes={} schema={:?}",
            bounded.code,
            bounded.stdout.len(),
            bounded_doc.get("schema").and_then(Json::as_str)
        ),
    ));
    details.push(Json::object([
        ("name", js("max-output-bytes")),
        ("ok", jb(bounded_ok)),
        ("stdout_bytes", jn(bounded.stdout.len() as f64)),
    ]));

    let (checks_arr, passed, total, all_passed) = checks_json(&checks);
    Ok(Json::object([
        ("checks", checks_arr),
        ("checks_passed", jn(passed as f64)),
        ("checks_total", jn(total as f64)),
        ("all_passed", jb(all_passed)),
        ("details", Json::Arr(details)),
    ]))
}

// ---------------------------------------------------------------------------
// Top-level measurement
// ---------------------------------------------------------------------------

pub fn measure(options: &QualityOptions) -> Result<Json, String> {
    let repo = &options.repo_root;
    let bin = &options.tekmerion_bin;
    if !repo.is_dir() {
        return Err(format!(
            "repository path is not a directory: {}",
            repo.display()
        ));
    }
    if !bin.is_file() {
        return Err(format!("tekmerion binary not found: {}", bin.display()));
    }
    let environment = measure_environment(repo, bin)?;
    let startup = measure_startup_checks(repo, bin, options.startup_iterations)?;
    let first_feedback = measure_first_feedback_checks(repo, bin, options.feedback_iterations)?;
    let refresh = measure_refresh_checks()?;
    let overhead = measure_overhead_checks(repo, bin, options.overhead_iterations)?;
    let telemetry = measure_telemetry_memory_checks(repo, bin)?;
    let terminal = measure_terminal_restoration_checks(repo, bin)?;
    let machine = measure_machine_readable_checks(repo, bin)?;
    let presentation = measure_presentation_checks()?;
    let non_tty = measure_non_tty_environment_checks(repo, bin)?;
    let semantic = measure_semantic_equivalence_checks(repo, bin)?;
    let progress_truthfulness = check_passed(&presentation, "spinner_does_not_advance_math")
        .unwrap_or(false)
        && check_passed(&presentation, "stall_no_animation").unwrap_or(false);
    let math_obs = measure_mathematical_observability_checks(repo, bin, progress_truthfulness)?;
    let eta = measure_eta_calibration_checks(repo, bin, options.eta_runs)?;
    let cancellation = measure_cancellation_checks(repo, bin)?;
    let replay = measure_replay_checks(repo, bin)?;
    let containment = measure_renderer_containment_checks(repo)?;
    let pipe = measure_pipe_safety_checks(repo, bin)?;
    let diagnostics = measure_diagnostics_checks(repo, bin)?;
    let agent = measure_agent_contract_checks(repo, bin)?;
    let limitations = build_limitations(&environment, &eta, &overhead);
    let targets = Json::object([
        (
            "startup_ms",
            Json::object([
                ("target", jn(STARTUP_TARGET_MS)),
                ("comparison", js("median_ms < target_ms")),
            ]),
        ),
        (
            "first_feedback_ms",
            Json::object([
                ("target", jn(FIRST_FEEDBACK_TARGET_MS)),
                (
                    "comparison",
                    js("median_ms < target_ms && observed activity"),
                ),
            ]),
        ),
        (
            "refresh_hz",
            Json::object([
                ("min", jn(REFRESH_MIN_HZ)),
                ("max", jn(REFRESH_MAX_HZ)),
                ("cap", jn(REFRESH_MAX_HZ)),
                ("comparison", js("min <= observed_hz <= max; cap enforced")),
            ]),
        ),
        (
            "instrumentation_overhead_percent",
            Json::object([
                ("target", jn(OVERHEAD_TARGET_PERCENT)),
                ("comparison", js("overhead_mean_percent < target_percent")),
            ]),
        ),
        (
            "eta_calibration",
            Json::object([
                (
                    "minimum_holdout_samples",
                    jn(MIN_CALIBRATION_HOLDOUT_SAMPLES as f64),
                ),
                ("comparison", js("sample_count_limitation_disclosed")),
            ]),
        ),
    ]);
    let notes = vec![
        "All measurements were produced offline against the compiled tekmerion binary on this host; temporary state directories under the system temp dir are used and removed.".to_string(),
        "Timing values are host-dependent and report their iteration count; debug/release profile is recorded in environment.target_profile.".to_string(),
        "Machine-readable validity validates every selected command's stdout against a committed schema where one exists and records parse-only reasons otherwise.".to_string(),
        "Semantic equivalence compares CLI JSON against direct uninstrumented refcheck::diagnose and against execute_verification with a silent renderer; journal/telemetry construction still occurs in execute_verification.".to_string(),
        "No Python runtime, network, new dependency or repository mutation is used by the harness.".to_string(),
    ];
    let mut map = BTreeMap::new();
    map.insert("schema".into(), js(QUALITY_SCHEMA));
    map.insert(
        "generated_unix_ms".into(),
        jn(crate::tools::execution_event::now_unix_ms() as f64),
    );
    map.insert("environment".into(), environment);
    map.insert("targets".into(), targets);
    map.insert("startup".into(), startup);
    map.insert("first_feedback".into(), first_feedback);
    map.insert("refresh".into(), refresh);
    map.insert("instrumentation_overhead".into(), overhead);
    map.insert("bounded_telemetry_memory".into(), telemetry);
    map.insert("terminal_restoration".into(), terminal);
    map.insert("machine_readable".into(), machine);
    map.insert("presentation".into(), presentation);
    map.insert("non_tty_environment".into(), non_tty);
    map.insert("semantic_equivalence".into(), semantic);
    map.insert("mathematical_observability".into(), math_obs);
    map.insert("eta_calibration".into(), eta);
    map.insert("cancellation".into(), cancellation);
    map.insert("replay".into(), replay);
    map.insert("renderer_containment".into(), containment);
    map.insert("pipe_safety".into(), pipe);
    map.insert("diagnostics".into(), diagnostics);
    map.insert("agent_contract".into(), agent);
    map.insert(
        "limitations".into(),
        Json::Arr(limitations.into_iter().map(Json::Str).collect()),
    );
    map.insert(
        "notes".into(),
        Json::Arr(notes.into_iter().map(Json::Str).collect()),
    );
    Ok(Json::Obj(map))
}

fn build_limitations(environment: &Json, eta: &Json, _overhead: &Json) -> Vec<String> {
    let mut limitations = Vec::new();
    let profile = environment
        .get("target_profile")
        .and_then(Json::as_str)
        .unwrap_or("unknown");
    if profile != "release" {
        limitations.push(format!(
            "target_profile={profile}: startup/first-feedback/overhead were measured on the {profile} binary; the release-profile target is not verified by this run"
        ));
    }
    if let Some(text) = eta.get("limitation").and_then(Json::as_str) {
        if eta.get("sample_count_sufficient").and_then(Json::as_bool) == Some(false) {
            limitations.push(text.to_string());
        }
    }
    limitations.push(
        "Visual refinement is assessed from automated terminal rendering checks; no human aesthetic/design review, screenshot comparison or cross-terminal matrix was performed.".to_string(),
    );
    limitations.push(
        "Accessibility is assessed from non-TTY escape/ASCII/narrow/reduced-motion/CI/NO_COLOR checks; no screen-reader live-region, contrast or cross-platform terminal audit was performed.".to_string(),
    );
    limitations.push(
        "Operational resilience is measured on one Linux host with timeout/signals/pause/stall hooks; no multi-OS, filesystem-failure, daemon, or long-duration soak test was performed.".to_string(),
    );
    limitations.push(
        "The `fault-injection` Cargo feature build is not exercised here; deterministic test hooks (TEKMERION_TEST_PHASE_DELAY_MS, --stall-ms, --timeout, SIGINT/SIGTERM, --pause-after) are used.".to_string(),
    );
    limitations.push(
        "Agent usability is measured from schema/help/completion/discovery and token-control checks; no external agent end-to-end task benchmark was run.".to_string(),
    );
    limitations
}

// ---------------------------------------------------------------------------
// Scorecard
// ---------------------------------------------------------------------------

struct Dimension {
    id: &'static str,
    name: &'static str,
    weight: f64,
    score: f64,
    formula: String,
    components: Vec<Json>,
    evidence: Vec<String>,
    gaps: Vec<String>,
    caps: Vec<Json>,
}

impl Dimension {
    fn new(id: &'static str, name: &'static str, weight: f64) -> Dimension {
        Dimension {
            id,
            name,
            weight,
            score: 0.0,
            formula: String::new(),
            components: Vec::new(),
            evidence: Vec::new(),
            gaps: Vec::new(),
            caps: Vec::new(),
        }
    }

    fn apply_cap(&mut self, cap: f64, reason: &str) {
        if self.score > cap {
            self.score = cap;
            let item = Json::object([
                ("dimension", js(self.id)),
                ("cap", jn(cap)),
                ("applied", jb(true)),
                ("reason", js(reason)),
            ]);
            self.caps.push(item);
        }
    }

    fn to_json(&self) -> Json {
        Json::object([
            ("id", js(self.id)),
            ("name", js(self.name)),
            ("weight_percent", jn(self.weight)),
            ("score", jn(round2(self.score))),
            (
                "weighted_points",
                jn(round2(self.score * self.weight / 100.0)),
            ),
            ("formula", js(&self.formula)),
            ("components", Json::Arr(self.components.clone())),
            (
                "evidence",
                Json::Arr(self.evidence.iter().map(|item| js(item)).collect()),
            ),
            (
                "gaps",
                Json::Arr(self.gaps.iter().map(|item| js(item)).collect()),
            ),
        ])
    }
}

fn component(id: &str, score: f64, evidence_path: &str, detail: &str) -> Json {
    Json::object([
        ("id", js(id)),
        ("score", jn(round2(score.clamp(0.0, 100.0)))),
        ("evidence_path", js(evidence_path)),
        ("detail", js(detail)),
    ])
}

fn latency_score(actual: Option<f64>, target: f64) -> f64 {
    match actual {
        Some(value) if value.is_finite() && value >= 0.0 => {
            if value <= target {
                100.0
            } else if value <= 0.0 {
                100.0
            } else {
                (target / value * 100.0).clamp(0.0, 100.0)
            }
        }
        _ => 0.0,
    }
}

fn lower_is_better_score(actual: Option<f64>, target: f64) -> f64 {
    match actual {
        Some(value) if value.is_finite() && value >= 0.0 => {
            if value < target {
                100.0
            } else if value <= 0.0 {
                100.0
            } else {
                (target / value * 100.0).clamp(0.0, 100.0)
            }
        }
        _ => 0.0,
    }
}

fn average(values: &[f64]) -> f64 {
    if values.is_empty() {
        0.0
    } else {
        values.iter().sum::<f64>() / values.len() as f64
    }
}

pub fn scorecard(measurement: &Json) -> Json {
    let measurement_digest = sha256::hex(json::encode(measurement).as_bytes());
    let environment = measurement
        .get("environment")
        .cloned()
        .unwrap_or(Json::Null);
    let target_profile = environment
        .get("target_profile")
        .and_then(Json::as_str)
        .unwrap_or("unknown")
        .to_string();
    let mut all_caps = Vec::new();
    let mut dimensions: Vec<Dimension> = Vec::new();

    // 1. Visual refinement (10%).
    {
        let mut dim = Dimension::new("visual_refinement", "Visual refinement", 10.0);
        let presentation = measurement
            .get("presentation")
            .cloned()
            .unwrap_or(Json::Null);
        let ratio = checks_ratio(&presentation).unwrap_or(0.0);
        let raw = ratio * 100.0;
        let passed = presentation
            .get("checks_passed")
            .and_then(Json::as_u64)
            .unwrap_or(0);
        let total = presentation
            .get("checks_total")
            .and_then(Json::as_u64)
            .unwrap_or(0);
        dim.score = raw;
        dim.formula = "score = 100 * (passed checks / total checks) from measurement.presentation.checks; capped at 90 because no human visual/design review or cross-terminal matrix was performed".to_string();
        dim.components.push(component(
            "presentation_checks",
            raw,
            "presentation.checks",
            &format!("{passed}/{total} terminal rendering checks passed"),
        ));
        dim.evidence.push(
            "research/receipts/t11_133_10-measurements/cli-quality.json#presentation".to_string(),
        );
        dim.gaps.push("No human aesthetic/design review, screenshot baseline or cross-terminal (Windows/macOS/tmux) visual matrix.".to_string());
        dim.apply_cap(
            90.0,
            "automated terminal-rendering evidence only; human visual/aesthetic review not measured",
        );
        all_caps.extend(dim.caps.clone());
        dimensions.push(dim);
    }

    // 2. Mathematical observability (20%).
    {
        let mut dim = Dimension::new(
            "mathematical_observability",
            "Mathematical observability",
            20.0,
        );
        let math = measurement
            .get("mathematical_observability")
            .cloned()
            .unwrap_or(Json::Null);
        let math_ratio = checks_ratio(&math).unwrap_or(0.0) * 100.0;
        let machine = measurement
            .get("machine_readable")
            .cloned()
            .unwrap_or(Json::Null);
        let parse_rate = machine
            .get("parse_validity_rate")
            .and_then(Json::as_f64)
            .unwrap_or(0.0);
        let schema_rate = machine
            .get("schema_validity_rate")
            .and_then(Json::as_f64)
            .unwrap_or(0.0);
        let machine_score = average(&[parse_rate * 100.0, schema_rate * 100.0]);
        let semantic = measurement
            .get("semantic_equivalence")
            .cloned()
            .unwrap_or(Json::Null);
        let semantic_ok = semantic.get("equivalent").and_then(Json::as_bool) == Some(true)
            && semantic.get("direct_matches").and_then(Json::as_bool) == Some(true);
        let semantic_score = if semantic_ok { 100.0 } else { 0.0 };
        dim.score = average(&[math_ratio, machine_score, semantic_score]);
        dim.formula = "score = average(100 * math_observability checks ratio, 50*(parse_validity_rate+schema_validity_rate)*100, 100 if semantic equivalence + direct uninstrumented verdict match else 0)".to_string();
        dim.components.push(component(
            "mathematical_progress_checks",
            math_ratio,
            "mathematical_observability.checks",
            &format!(
                "{}/{} checks passed",
                math.get("checks_passed")
                    .and_then(Json::as_u64)
                    .unwrap_or(0),
                math.get("checks_total").and_then(Json::as_u64).unwrap_or(0)
            ),
        ));
        dim.components.push(component(
            "machine_readable_validity",
            machine_score,
            "machine_readable.parse_validity_rate/schema_validity_rate",
            &format!(
                "parse_rate={:.4} schema_rate={:.4}",
                parse_rate, schema_rate
            ),
        ));
        dim.components.push(component(
            "instrumentation_semantic_equivalence",
            semantic_score,
            "semantic_equivalence.equivalent/direct_matches",
            &format!("equivalent={} direct_matches={}", semantic_ok, semantic_ok),
        ));
        dim.evidence.push(
            "research/receipts/t11_133_10-measurements/cli-quality.json#mathematical_observability"
                .to_string(),
        );
        dim.evidence.push(
            "research/receipts/t11_133_10-measurements/cli-quality.json#semantic_equivalence"
                .to_string(),
        );
        dim.gaps.push("No live proof-transcript view; reused/task runs are explicitly unavailable with a reason.".to_string());
        dimensions.push(dim);
    }

    // 3. Predictive intelligence (15%).
    {
        let mut dim = Dimension::new("predictive_intelligence", "Predictive intelligence", 15.0);
        let eta = measurement
            .get("eta_calibration")
            .cloned()
            .unwrap_or(Json::Null);
        let holdout = eta
            .get("holdout_samples")
            .and_then(Json::as_u64)
            .unwrap_or(0);
        let coverage = eta.get("interval_coverage").and_then(Json::as_f64);
        let relative = eta
            .get("duration_mean_abs_relative_error")
            .and_then(Json::as_f64);
        let brier = eta
            .get("resource_exhausted_brier_score")
            .and_then(Json::as_f64);
        let coverage_score = coverage
            .map(|value| value.clamp(0.0, 1.0) * 100.0)
            .unwrap_or(0.0);
        let relative_score = relative
            .map(|value| ((1.0 - value).clamp(0.0, 1.0) * 100.0))
            .unwrap_or(0.0);
        let brier_score = brier
            .map(|value| ((1.0 - value).clamp(0.0, 1.0) * 100.0))
            .unwrap_or(0.0);
        let base = average(&[coverage_score, relative_score, brier_score]);
        dim.score = base;
        if holdout < MIN_CALIBRATION_HOLDOUT_SAMPLES {
            dim.apply_cap(
                70.0,
                "held-out sample count is <10; calibration metrics are on a small deterministic holdout and are not a claim of calibrated certainty",
            );
        }
        dim.formula = "score = average(interval_coverage*100, (1-mean_abs_relative_error)*100, (1-brier_score)*100) from measurement.eta_calibration; capped at 70 when holdout_samples < 10".to_string();
        dim.components.push(component(
            "interval_coverage",
            coverage_score,
            "eta_calibration.interval_coverage",
            &format!(
                "interval_coverage={:?} holdout_samples={}",
                coverage, holdout
            ),
        ));
        dim.components.push(component(
            "duration_relative_error",
            relative_score,
            "eta_calibration.duration_mean_abs_relative_error",
            &format!("mean_abs_relative_error={:?}", relative),
        ));
        dim.components.push(component(
            "resource_exhaustion_brier",
            brier_score,
            "eta_calibration.resource_exhausted_brier_score",
            &format!("brier_score={:?}", brier),
        ));
        dim.evidence.push(
            "research/receipts/t11_133_10-measurements/cli-quality.json#eta_calibration"
                .to_string(),
        );
        dim.evidence.push("command: tekmerion verify repeated into temp state dir; evaluate_heldout(ProfileStore)".to_string());
        dim.gaps.push(format!(
            "Held-out sample count is {} (<{}); collect a larger real execution history before treating calibration as settled.",
            holdout, MIN_CALIBRATION_HOLDOUT_SAMPLES
        ));
        all_caps.extend(dim.caps.clone());
        dimensions.push(dim);
    }

    // 4. Responsiveness (10%).
    {
        let mut dim = Dimension::new("responsiveness", "Responsiveness", 10.0);
        let startup = measurement.get("startup").cloned().unwrap_or(Json::Null);
        let feedback = measurement
            .get("first_feedback")
            .cloned()
            .unwrap_or(Json::Null);
        let refresh = measurement.get("refresh").cloned().unwrap_or(Json::Null);
        let overhead = measurement
            .get("instrumentation_overhead")
            .cloned()
            .unwrap_or(Json::Null);
        let startup_median = startup.get("median_ms").and_then(Json::as_f64);
        let feedback_median = feedback.get("median_ms").and_then(Json::as_f64);
        let overhead_mean = overhead.get("overhead_mean_percent").and_then(Json::as_f64);
        let startup_score = latency_score(startup_median, STARTUP_TARGET_MS);
        let feedback_score = latency_score(feedback_median, FIRST_FEEDBACK_TARGET_MS);
        let refresh_ok = refresh.get("meets_target").and_then(Json::as_bool) == Some(true);
        let refresh_hz = refresh
            .get("observed_hz")
            .and_then(Json::as_f64)
            .unwrap_or(0.0);
        let refresh_score = if refresh_ok {
            100.0
        } else if refresh_hz <= 0.0 {
            0.0
        } else if refresh_hz < REFRESH_MIN_HZ {
            (refresh_hz / REFRESH_MIN_HZ * 100.0).clamp(0.0, 100.0)
        } else {
            (REFRESH_MAX_HZ / refresh_hz * 100.0).clamp(0.0, 100.0)
        };
        let overhead_score = if overhead.get("available").and_then(Json::as_bool) == Some(true) {
            lower_is_better_score(overhead_mean, OVERHEAD_TARGET_PERCENT)
        } else {
            0.0
        };
        dim.score = average(&[startup_score, feedback_score, refresh_score, overhead_score]);
        if target_profile != "release" {
            dim.apply_cap(
                90.0,
                "release-profile target not measured; responsiveness is based on the debug binary",
            );
        }
        dim.formula = "score = average(startup_score, first_feedback_score, refresh_score, overhead_score) where latency/overhead scores = 100 if <=/< target else clamp(target/actual*100); capped at 90 when target_profile != release".to_string();
        dim.components.push(component(
            "startup_ms",
            startup_score,
            "startup.median_ms",
            &format!(
                "median_ms={:?} target_ms={:.1} meets_target={:?}",
                startup_median,
                STARTUP_TARGET_MS,
                startup.get("meets_target").and_then(Json::as_bool)
            ),
        ));
        dim.components.push(component(
            "first_feedback_ms",
            feedback_score,
            "first_feedback.median_ms",
            &format!(
                "median_ms={:?} target_ms={:.1} meets_target={:?}",
                feedback_median,
                FIRST_FEEDBACK_TARGET_MS,
                feedback.get("meets_target").and_then(Json::as_bool)
            ),
        ));
        dim.components.push(component(
            "refresh_hz",
            refresh_score,
            "refresh.meets_target/observed_hz",
            &format!(
                "observed_hz={:.3} target=[{:.1},{:.1}] meets_target={}",
                refresh_hz, REFRESH_MIN_HZ, REFRESH_MAX_HZ, refresh_ok
            ),
        ));
        dim.components.push(component(
            "instrumentation_overhead_percent",
            overhead_score,
            "instrumentation_overhead.overhead_mean_percent",
            &format!(
                "mean_percent={:?} target_percent={:.1} meets_target={:?}",
                overhead_mean,
                OVERHEAD_TARGET_PERCENT,
                overhead.get("meets_target").and_then(Json::as_bool)
            ),
        ));
        dim.evidence
            .push("research/receipts/t11_133_10-measurements/cli-quality.json#startup".to_string());
        dim.evidence.push(
            "research/receipts/t11_133_10-measurements/cli-quality.json#first_feedback".to_string(),
        );
        dim.evidence
            .push("research/receipts/t11_133_10-measurements/cli-quality.json#refresh".to_string());
        dim.evidence.push(
            "research/receipts/t11_133_10-measurements/cli-quality.json#instrumentation_overhead"
                .to_string(),
        );
        dim.gaps.push("Host-dependent latency measured on one host; reference-hardware and release-profile targets need periodic reruns.".to_string());
        all_caps.extend(dim.caps.clone());
        dimensions.push(dim);
    }

    // 5. Diagnostics and recovery (15%).
    {
        let mut dim = Dimension::new("diagnostics_and_recovery", "Diagnostics and recovery", 15.0);
        let diag = measurement
            .get("diagnostics")
            .cloned()
            .unwrap_or(Json::Null);
        let ratio = checks_ratio(&diag).unwrap_or(0.0) * 100.0;
        dim.score = ratio;
        dim.apply_cap(
            95.0,
            "representative error classes sampled; not an exhaustive command x error-class matrix",
        );
        dim.formula = "score = 100 * (passed checks / total checks) from measurement.diagnostics.checks; capped at 95 because representative error classes are sampled rather than exhaustive".to_string();
        dim.components.push(component(
            "diagnostic_checks",
            ratio,
            "diagnostics.checks",
            &format!(
                "{}/{} representative error cases passed",
                diag.get("checks_passed")
                    .and_then(Json::as_u64)
                    .unwrap_or(0),
                diag.get("checks_total").and_then(Json::as_u64).unwrap_or(0)
            ),
        ));
        dim.evidence.push(
            "research/receipts/t11_133_10-measurements/cli-quality.json#diagnostics".to_string(),
        );
        dim.gaps.push("Error diagnostics are sampled across not-found/unknown/unsupported/invalid-input; exhaustiveness over every command/flag combination is not claimed.".to_string());
        all_caps.extend(dim.caps.clone());
        dimensions.push(dim);
    }

    // 6. Agent usability (15%).
    {
        let mut dim = Dimension::new("agent_usability", "Agent usability", 15.0);
        let machine = measurement
            .get("machine_readable")
            .cloned()
            .unwrap_or(Json::Null);
        let parse_rate = machine
            .get("parse_validity_rate")
            .and_then(Json::as_f64)
            .unwrap_or(0.0);
        let schema_rate = machine
            .get("schema_validity_rate")
            .and_then(Json::as_f64)
            .unwrap_or(0.0);
        let machine_score = average(&[parse_rate * 100.0, schema_rate * 100.0]);
        let agent = measurement
            .get("agent_contract")
            .cloned()
            .unwrap_or(Json::Null);
        let agent_score = checks_ratio(&agent).unwrap_or(0.0) * 100.0;
        let non_tty = measurement
            .get("non_tty_environment")
            .cloned()
            .unwrap_or(Json::Null);
        let zero_escape = non_tty.get("zero_escape_bytes").and_then(Json::as_bool) == Some(true);
        let zero_escape_score = if zero_escape { 100.0 } else { 0.0 };
        dim.score = 0.4 * machine_score + 0.4 * agent_score + 0.2 * zero_escape_score;
        dim.apply_cap(
            95.0,
            "no external agent end-to-end task benchmark; usability measured via contract/schema/discovery/token-control checks",
        );
        dim.formula = "score = 0.4*machine_readability_score + 0.4*agent_contract_checks_ratio*100 + 0.2*(100 if non_tty zero_escape_bytes else 0); capped at 95 because no external agent end-to-end task benchmark was run".to_string();
        dim.components.push(component(
            "machine_readability",
            machine_score,
            "machine_readable.parse_validity_rate/schema_validity_rate",
            &format!(
                "parse_rate={:.4} schema_rate={:.4}",
                parse_rate, schema_rate
            ),
        ));
        dim.components.push(component(
            "agent_contract_checks",
            agent_score,
            "agent_contract.checks",
            &format!(
                "{}/{} checks passed",
                agent
                    .get("checks_passed")
                    .and_then(Json::as_u64)
                    .unwrap_or(0),
                agent
                    .get("checks_total")
                    .and_then(Json::as_u64)
                    .unwrap_or(0)
            ),
        ));
        dim.components.push(component(
            "non_tty_zero_escape",
            zero_escape_score,
            "non_tty_environment.zero_escape_bytes",
            &format!("zero_escape_bytes={zero_escape}"),
        ));
        dim.evidence.push(
            "research/receipts/t11_133_10-measurements/cli-quality.json#machine_readable"
                .to_string(),
        );
        dim.evidence.push(
            "research/receipts/t11_133_10-measurements/cli-quality.json#agent_contract".to_string(),
        );
        dim.evidence.push(
            "research/receipts/t11_133_10-measurements/cli-quality.json#non_tty_environment"
                .to_string(),
        );
        dim.gaps.push("No external agent end-to-end task benchmark (time-to-correct-verdict, retries, token cost over real tasks).".to_string());
        all_caps.extend(dim.caps.clone());
        dimensions.push(dim);
    }

    // 7. Operational resilience (10%).
    {
        let mut dim = Dimension::new("operational_resilience", "Operational resilience", 10.0);
        let terminal = measurement
            .get("terminal_restoration")
            .cloned()
            .unwrap_or(Json::Null);
        let cancellation = measurement
            .get("cancellation")
            .cloned()
            .unwrap_or(Json::Null);
        let telemetry = measurement
            .get("bounded_telemetry_memory")
            .cloned()
            .unwrap_or(Json::Null);
        let replay = measurement.get("replay").cloned().unwrap_or(Json::Null);
        let containment = measurement
            .get("renderer_containment")
            .cloned()
            .unwrap_or(Json::Null);
        let terminal_ratio = checks_ratio(&terminal).unwrap_or(0.0) * 100.0;
        let cancellation_ratio = checks_ratio(&cancellation).unwrap_or(0.0) * 100.0;
        let telemetry_bounded = telemetry.get("bounded").and_then(Json::as_bool) == Some(true);
        let replay_ok = replay.get("deterministic").and_then(Json::as_bool) == Some(true)
            && replay.get("all_passed").and_then(Json::as_bool) == Some(true);
        let containment_ratio = checks_ratio(&containment).unwrap_or(0.0) * 100.0;
        let components = [
            terminal_ratio,
            cancellation_ratio,
            if telemetry_bounded { 100.0 } else { 0.0 },
            if replay_ok { 100.0 } else { 0.0 },
            containment_ratio,
        ];
        dim.score = average(&components);
        dim.apply_cap(
            95.0,
            "single-host Linux resilience checks; no multi-OS, filesystem-failure, daemon or long-soak matrix",
        );
        dim.formula = "score = average(terminal_restoration checks ratio*100, cancellation checks ratio*100, 100 if telemetry bounded, 100 if deterministic replay, renderer containment checks ratio*100); capped at 95 for single-host scope".to_string();
        dim.components.push(component(
            "terminal_restoration",
            terminal_ratio,
            "terminal_restoration.checks",
            &format!(
                "checks_passed={:?} checks_total={:?}",
                terminal.get("checks_passed").and_then(Json::as_u64),
                terminal.get("checks_total").and_then(Json::as_u64)
            ),
        ));
        dim.components.push(component(
            "cancellation_safety",
            cancellation_ratio,
            "cancellation.checks",
            &format!(
                "cases_passed={:?} cases_total={:?}",
                cancellation.get("cases_passed").and_then(Json::as_u64),
                cancellation.get("cases_total").and_then(Json::as_u64)
            ),
        ));
        dim.components.push(component(
            "bounded_telemetry_memory",
            if telemetry_bounded { 100.0 } else { 0.0 },
            "bounded_telemetry_memory.bounded",
            &format!("bounded={telemetry_bounded}"),
        ));
        dim.components.push(component(
            "deterministic_replay",
            if replay_ok { 100.0 } else { 0.0 },
            "replay.deterministic/all_passed",
            &format!(
                "deterministic={}",
                replay
                    .get("deterministic")
                    .and_then(Json::as_bool)
                    .unwrap_or(false)
            ),
        ));
        dim.components.push(component(
            "renderer_containment",
            containment_ratio,
            "renderer_containment.checks",
            &format!(
                "checks_passed={:?} checks_total={:?}",
                containment.get("checks_passed").and_then(Json::as_u64),
                containment.get("checks_total").and_then(Json::as_u64)
            ),
        ));
        dim.evidence.push(
            "research/receipts/t11_133_10-measurements/cli-quality.json#terminal_restoration"
                .to_string(),
        );
        dim.evidence.push(
            "research/receipts/t11_133_10-measurements/cli-quality.json#cancellation".to_string(),
        );
        dim.evidence.push(
            "research/receipts/t11_133_10-measurements/cli-quality.json#bounded_telemetry_memory"
                .to_string(),
        );
        dim.evidence
            .push("research/receipts/t11_133_10-measurements/cli-quality.json#replay".to_string());
        dim.evidence.push(
            "research/receipts/t11_133_10-measurements/cli-quality.json#renderer_containment"
                .to_string(),
        );
        dim.gaps.push("Single-host Linux checks only; no multi-OS, filesystem-failure, daemon or multi-hour soak test.".to_string());
        all_caps.extend(dim.caps.clone());
        dimensions.push(dim);
    }

    // 8. Accessibility (5%).
    {
        let mut dim = Dimension::new("accessibility", "Accessibility", 5.0);
        let env = measurement
            .get("non_tty_environment")
            .cloned()
            .unwrap_or(Json::Null);
        let env_ratio = checks_ratio(&env).unwrap_or(0.0) * 100.0;
        let presentation = measurement
            .get("presentation")
            .cloned()
            .unwrap_or(Json::Null);
        let ascii_ok = check_passed(&presentation, "ascii_fallback_ascii_only").unwrap_or(false);
        let ascii_score = if ascii_ok { 100.0 } else { 0.0 };
        dim.score = average(&[env_ratio, ascii_score]);
        dim.apply_cap(
            90.0,
            "no screen-reader/live-region, contrast or cross-terminal accessibility audit",
        );
        dim.formula = "score = average(non_tty_environment checks ratio*100, 100 if presentation ascii_fallback_ascii_only else 0); capped at 90 because no screen-reader/contrast/cross-terminal audit was performed".to_string();
        dim.components.push(component(
            "environment_matrix",
            env_ratio,
            "non_tty_environment.checks",
            &format!(
                "cases_passed={:?} cases_total={:?} zero_escape_bytes={:?}",
                env.get("cases_passed").and_then(Json::as_u64),
                env.get("cases_total").and_then(Json::as_u64),
                env.get("zero_escape_bytes").and_then(Json::as_bool)
            ),
        ));
        dim.components.push(component(
            "ascii_fallback",
            ascii_score,
            "presentation.checks#ascii_fallback_ascii_only",
            &format!("ascii_fallback_ascii_only={ascii_ok}"),
        ));
        dim.evidence.push(
            "research/receipts/t11_133_10-measurements/cli-quality.json#non_tty_environment"
                .to_string(),
        );
        dim.evidence.push(
            "research/receipts/t11_133_10-measurements/cli-quality.json#presentation".to_string(),
        );
        dim.gaps.push("No screen-reader live-region/announcement audit, color-contrast measurement or cross-platform terminal accessibility matrix.".to_string());
        all_caps.extend(dim.caps.clone());
        dimensions.push(dim);
    }

    let overall = round2(
        dimensions
            .iter()
            .map(|dim| dim.score * dim.weight / 100.0)
            .sum::<f64>(),
    );
    let interpretation = if overall >= 95.0 {
        "exceptional (rubric threshold >=95; still bounded by documented gaps and not a claim of perfection)"
    } else if overall >= 90.0 {
        "frontier candidate (rubric threshold >=90; documented gaps remain)"
    } else if overall >= 80.0 {
        "excellent (rubric threshold >=80; documented gaps remain)"
    } else {
        "below excellent threshold (<80); measured gaps dominate"
    };
    let weights = Json::Obj(
        dimensions
            .iter()
            .map(|dim| (dim.id.to_string(), jn(dim.weight)))
            .collect(),
    );
    let dimension_json: Vec<Json> = dimensions.iter().map(Dimension::to_json).collect();

    let startup_median = measurement
        .get("startup")
        .and_then(|s| s.get("median_ms"))
        .and_then(Json::as_f64);
    let feedback_median = measurement
        .get("first_feedback")
        .and_then(|s| s.get("median_ms"))
        .and_then(Json::as_f64);
    let overhead_mean = measurement
        .get("instrumentation_overhead")
        .and_then(|s| s.get("overhead_mean_percent"))
        .and_then(Json::as_f64);
    let refresh_hz = measurement
        .get("refresh")
        .and_then(|s| s.get("observed_hz"))
        .and_then(Json::as_f64);
    let holdout = measurement
        .get("eta_calibration")
        .and_then(|s| s.get("holdout_samples"))
        .and_then(Json::as_u64)
        .unwrap_or(0);
    let eta_coverage = measurement
        .get("eta_calibration")
        .and_then(|s| s.get("interval_coverage"))
        .and_then(Json::as_f64);
    let eta_relative = measurement
        .get("eta_calibration")
        .and_then(|s| s.get("duration_mean_abs_relative_error"))
        .and_then(Json::as_f64);
    let eta_brier = measurement
        .get("eta_calibration")
        .and_then(|s| s.get("resource_exhausted_brier_score"))
        .and_then(Json::as_f64);
    let visual_score = dimensions
        .iter()
        .find(|d| d.id == "visual_refinement")
        .map(|d| d.score)
        .unwrap_or(0.0);
    let presentation_passed = measurement
        .get("presentation")
        .and_then(|s| s.get("checks_passed"))
        .and_then(Json::as_u64)
        .unwrap_or(0);
    let presentation_total = measurement
        .get("presentation")
        .and_then(|s| s.get("checks_total"))
        .and_then(Json::as_u64)
        .unwrap_or(0);
    let diagnostics_passed = measurement
        .get("diagnostics")
        .and_then(|s| s.get("checks_passed"))
        .and_then(Json::as_u64)
        .unwrap_or(0);
    let diagnostics_total = measurement
        .get("diagnostics")
        .and_then(|s| s.get("checks_total"))
        .and_then(Json::as_u64)
        .unwrap_or(0);
    let machine_parse_rate = measurement
        .get("machine_readable")
        .and_then(|s| s.get("parse_validity_rate"))
        .and_then(Json::as_f64)
        .unwrap_or(0.0);
    let machine_schema_rate = measurement
        .get("machine_readable")
        .and_then(|s| s.get("schema_validity_rate"))
        .and_then(Json::as_f64)
        .unwrap_or(0.0);
    let math_passed = measurement
        .get("mathematical_observability")
        .and_then(|s| s.get("checks_passed"))
        .and_then(Json::as_u64)
        .unwrap_or(0);
    let math_total = measurement
        .get("mathematical_observability")
        .and_then(|s| s.get("checks_total"))
        .and_then(Json::as_u64)
        .unwrap_or(0);
    let non_tty_passed = measurement
        .get("non_tty_environment")
        .and_then(|s| s.get("cases_passed"))
        .and_then(Json::as_u64)
        .unwrap_or(0);
    let non_tty_total = measurement
        .get("non_tty_environment")
        .and_then(|s| s.get("cases_total"))
        .and_then(Json::as_u64)
        .unwrap_or(0);
    let pipe_ok = measurement
        .get("pipe_safety")
        .and_then(|s| s.get("all_passed"))
        .and_then(Json::as_bool)
        .unwrap_or(false);
    let cancellation_cases_passed = measurement
        .get("cancellation")
        .and_then(|s| s.get("cases_passed"))
        .and_then(Json::as_u64)
        .unwrap_or(0);
    let cancellation_cases_total = measurement
        .get("cancellation")
        .and_then(|s| s.get("cases_total"))
        .and_then(Json::as_u64)
        .unwrap_or(0);

    let fmt_opt = |value: Option<f64>, unit: &str| -> String {
        value
            .map(|v| format!("{:.3}{unit}", v))
            .unwrap_or_else(|| format!("unavailable{unit}"))
    };
    let five_qualities = Json::object([
        (
            "beautiful_uv",
            Json::object([
                (
                    "assessment",
                    js(&format!(
                        "Terminal presentation is functional and evidence-based: {presentation_passed}/{presentation_total} automated rendering checks pass (adaptive tiers, Unicode/ASCII fallback, bounded width, deterministic snapshots, clean non-TTY degradation); visual_refinement score {:.2}/100 (capped for missing human review).",
                        visual_score
                    )),
                ),
                (
                    "evidence",
                    Json::Arr(vec![
                        js("measurement.presentation"),
                        js("measurement.non_tty_environment"),
                        js("schemas/tekmerion.cli-quality.v1.json"),
                    ]),
                ),
                (
                    "remaining",
                    Json::Arr(vec![
                        js("Human visual/aesthetic design review and screenshot baselines."),
                        js("Cross-terminal matrix (Windows Terminal, macOS Terminal, tmux/screen)."),
                    ]),
                ),
            ]),
        ),
        (
            "fast_ripgrep",
            Json::object([
                (
                    "assessment",
                    js(&format!(
                        "Measured on this host: startup median {} (target {:.1} ms), first activity feedback median {} (target {:.1} ms), interactive refresh {} (cap 12 Hz, target 8-12 Hz), instrumentation overhead mean {} (target <1%). Release-profile target is {}.",
                        fmt_opt(startup_median, " ms"),
                        STARTUP_TARGET_MS,
                        fmt_opt(feedback_median, " ms"),
                        FIRST_FEEDBACK_TARGET_MS,
                        fmt_opt(refresh_hz, " Hz"),
                        fmt_opt(overhead_mean, "%"),
                        if target_profile == "release" { "measured" } else { "not verified (debug binary measured)" }
                    )),
                ),
                (
                    "evidence",
                    Json::Arr(vec![
                        js("measurement.startup"),
                        js("measurement.first_feedback"),
                        js("measurement.refresh"),
                        js("measurement.instrumentation_overhead"),
                    ]),
                ),
                (
                    "remaining",
                    Json::Arr(vec![
                        js("Reference-hardware and release-profile benchmark rerun."),
                        js("Sustained large-workload latency beyond the committed certificate fixture."),
                    ]),
                ),
            ]),
        ),
        (
            "explanatory_rustc",
            Json::object([
                (
                    "assessment",
                    js(&format!(
                        "{diagnostics_passed}/{diagnostics_total} representative error cases emit schema-valid structured errors with a five-question diagnostic, exit codes, recovery advice and validated recovery commands; semantic mathematical progress explains current operation, why needed and latest achievement."
                    )),
                ),
                (
                    "evidence",
                    Json::Arr(vec![
                        js("measurement.diagnostics"),
                        js("measurement.mathematical_observability"),
                        js("schemas/tekmerion.cli-error.v1.json"),
                        js("schemas/tekmerion.diagnostic.v1.json"),
                    ]),
                ),
                (
                    "remaining",
                    Json::Arr(vec![
                        js("Exhaustive command x error-class diagnostic matrix."),
                        js("Obstruction explanation quality judged by humans rather than schema/structural checks."),
                    ]),
                ),
            ]),
        ),
        (
            "composable_unix",
            Json::object([
                (
                    "assessment",
                    js(&format!(
                        "Machine-readable output parse rate {:.4} and schema validity rate {:.4}; stdout carries the result while stderr/journal carry events; NDJSON streaming and stable exit codes are validated; closed-pipe//dev/full safety and slow-consumer containment pass={pipe_ok}; non-TTY escape bytes are zero across {} cases.",
                        machine_parse_rate,
                        machine_schema_rate,
                        non_tty_total
                    )),
                ),
                (
                    "evidence",
                    Json::Arr(vec![
                        js("measurement.machine_readable"),
                        js("measurement.pipe_safety"),
                        js("measurement.non_tty_environment"),
                        js("measurement.terminal_restoration"),
                    ]),
                ),
                (
                    "remaining",
                    Json::Arr(vec![
                        js("No stdin-driven streaming/pipeline input mode; targets are path/id arguments."),
                        js("No long-running daemon protocol for external consumers."),
                    ]),
                ),
            ]),
        ),
        (
            "mathematically_self_explaining",
            Json::object([
                (
                    "assessment",
                    js(&format!(
                        "{math_passed}/{math_total} mathematical observability checks pass: every event/report carries mathematical_progress with real stage operations and achievements, determinate/reused/task unavailable states are honest, stall fault injection marks progress_stopped, and spinners never advance mathematical progress. ETA calibration holdout samples={holdout}, interval_coverage={:?}, mean_abs_relative_error={:?}, brier={:?}.",
                        eta_coverage, eta_relative, eta_brier
                    )),
                ),
                (
                    "evidence",
                    Json::Arr(vec![
                        js("measurement.mathematical_observability"),
                        js("measurement.presentation"),
                        js("measurement.eta_calibration"),
                        js("schemas/tekmerion.execution-event.v1.json"),
                        js("schemas/tekmerion.completion-report.v1.json"),
                    ]),
                ),
                (
                    "remaining",
                    Json::Arr(vec![
                        js("Reused-evidence and task-metadata runs execute no proof obligations and deliberately report mathematical_progress unavailable with a reason."),
                        js("No live full proof-transcript view on the progress stream."),
                        js(&format!("ETA calibration holdout sample count is {} (<10); larger real history needed.", holdout)),
                    ]),
                ),
            ]),
        ),
    ]);

    let mut gaps = Vec::new();
    if let Some(items) = measurement.get("limitations").and_then(Json::as_array) {
        for item in items {
            if let Some(text) = item.as_str() {
                gaps.push(text.to_string());
            }
        }
    }
    if gaps.is_empty() {
        gaps.push(
            "No limitations were recorded; this is unexpected and should be investigated."
                .to_string(),
        );
    }

    let source = Json::object([
        ("measurement_schema", js(QUALITY_SCHEMA)),
        ("measurement_sha256", js(&measurement_digest)),
        ("target_profile", js(&target_profile)),
        (
            "generated_unix_ms",
            measurement
                .get("generated_unix_ms")
                .cloned()
                .unwrap_or_else(|| jn(0.0)),
        ),
    ]);
    let thresholds = Json::object([
        ("excellent", jn(80.0)),
        ("frontier_candidate", jn(90.0)),
        ("exceptional", jn(95.0)),
    ]);
    let interpretation_rubric = "Rubric thresholds: 80+ excellent, 90+ frontier candidate, 95+ exceptional. These are interpretation thresholds for the weighted evidence score, not a claim of perfection; documented gaps and caps remain binding.".to_string();
    let honesty = "Every score is computed from the measured tekmerion.cli-quality/1 document and cites its evidence paths. Caps are applied when the review surface is not fully measured (visual review, release profile, <10 calibration samples, sampled diagnostics, single-host resilience, agent task benchmark, accessibility audit). Unmet targets lower the corresponding component score; no measured value is hand-typed into this scorecard.".to_string();
    Json::object([
        ("schema", js(SCORECARD_SCHEMA)),
        ("source", source),
        ("weights", weights),
        ("dimensions", Json::Arr(dimension_json)),
        ("overall_score", jn(overall)),
        ("interpretation", js(interpretation)),
        ("interpretation_rubric", js(&interpretation_rubric)),
        ("thresholds", thresholds),
        ("caps_applied", Json::Arr(all_caps)),
        ("five_qualities", five_qualities),
        (
            "gaps_not_yet_measured",
            Json::Arr(gaps.into_iter().map(Json::Str).collect()),
        ),
        ("honesty", js(&honesty)),
    ])
}

// ---------------------------------------------------------------------------
// Markdown rendering
// ---------------------------------------------------------------------------

fn md_value(doc: &Json, path: &[&str]) -> String {
    let mut current = doc;
    for key in path {
        match current.get(key) {
            Some(next) => current = next,
            None => return "unavailable".to_string(),
        }
    }
    match current {
        Json::Null => "null".to_string(),
        Json::Bool(value) => value.to_string(),
        Json::Str(value) => value.clone(),
        Json::Num(value) => {
            if value.fract() == 0.0 {
                format!("{}", *value as i64)
            } else {
                format!("{:.3}", value)
            }
        }
        Json::Int(value) => value.to_string(),
        Json::UInt(value) => value.to_string(),
        Json::Arr(items) => format!("[{} items]", items.len()),
        Json::Obj(map) => format!("[{} keys]", map.len()),
    }
}

pub fn render_measurements_markdown(doc: &Json) -> String {
    let mut out = String::new();
    out.push_str("# Tekmerion CLI quality measurements\n\n");
    out.push_str(&format!(
        "- Schema: `{}`\n- Generated (unix ms): {}\n- Target profile: `{}`\n- Tool version: `{}`\n- Host: {} / {}\n- Binary sha256: `{}`\n- Available memory bytes: {}\n\n",
        md_value(doc, &["schema"]),
        md_value(doc, &["generated_unix_ms"]),
        md_value(doc, &["environment", "target_profile"]),
        md_value(doc, &["environment", "tool_version"]),
        md_value(doc, &["environment", "os"]),
        md_value(doc, &["environment", "arch"]),
        md_value(doc, &["environment", "binary_sha256"]),
        md_value(doc, &["environment", "available_memory_bytes"]),
    ));
    out.push_str("## Targets vs actuals\n\n");
    out.push_str("| Metric | Actual | Target | Meets |\n|---|---|---|---|\n");
    out.push_str(&format!(
        "| startup median | {} ms | {} ms | {} |\n",
        md_value(doc, &["startup", "median_ms"]),
        md_value(doc, &["targets", "startup_ms", "target"]),
        md_value(doc, &["startup", "meets_target"]),
    ));
    out.push_str(&format!(
        "| first feedback median | {} ms | {} ms | {} |\n",
        md_value(doc, &["first_feedback", "median_ms"]),
        md_value(doc, &["targets", "first_feedback_ms", "target"]),
        md_value(doc, &["first_feedback", "meets_target"]),
    ));
    out.push_str(&format!(
        "| interactive refresh | {} Hz (limiter {} Hz) | {} - {} Hz, cap {} | {} |\n",
        md_value(doc, &["refresh", "observed_hz"]),
        md_value(doc, &["refresh", "limiter_observed_hz"]),
        md_value(doc, &["targets", "refresh_hz", "min"]),
        md_value(doc, &["targets", "refresh_hz", "max"]),
        md_value(doc, &["targets", "refresh_hz", "cap"]),
        md_value(doc, &["refresh", "meets_target"]),
    ));
    out.push_str(&format!(
        "| instrumentation overhead mean | {} % | < {} % | {} |\n",
        md_value(doc, &["instrumentation_overhead", "overhead_mean_percent"]),
        md_value(
            doc,
            &["targets", "instrumentation_overhead_percent", "target"]
        ),
        md_value(doc, &["instrumentation_overhead", "meets_target"]),
    ));
    out.push_str(&format!(
        "| machine-readable parse rate | {} | 1.0 | {} |\n",
        md_value(doc, &["machine_readable", "parse_validity_rate"]),
        md_value(doc, &["machine_readable", "all_parse_valid"]),
    ));
    out.push_str(&format!(
        "| schema validity rate | {} | 1.0 | {} |\n",
        md_value(doc, &["machine_readable", "schema_validity_rate"]),
        md_value(doc, &["machine_readable", "all_schema_valid"]),
    ));
    out.push_str(&format!(
        "| semantic equivalence | equivalent={} direct_matches={} | true | {} |\n",
        md_value(doc, &["semantic_equivalence", "equivalent"]),
        md_value(doc, &["semantic_equivalence", "direct_matches"]),
        md_value(doc, &["semantic_equivalence", "all_passed"]),
    ));
    out.push_str(&format!(
        "| telemetry bounded | bounded={} queue={} dropped={} state_bytes={} | bounded | {} |\n",
        md_value(doc, &["bounded_telemetry_memory", "bounded"]),
        md_value(
            doc,
            &[
                "bounded_telemetry_memory",
                "representative_run",
                "event_queue_capacity"
            ]
        ),
        md_value(
            doc,
            &[
                "bounded_telemetry_memory",
                "representative_run",
                "event_queue_dropped"
            ]
        ),
        md_value(doc, &["bounded_telemetry_memory", "state_dir_bytes"]),
        md_value(doc, &["bounded_telemetry_memory", "all_passed"]),
    ));
    out.push_str(&format!(
        "| terminal restoration (PTY) | checks {}/{} | all pass | {} |\n",
        md_value(doc, &["terminal_restoration", "checks_passed"]),
        md_value(doc, &["terminal_restoration", "checks_total"]),
        md_value(doc, &["terminal_restoration", "all_passed"]),
    ));
    out.push_str(&format!(
        "| cancellation safety | cases {}/{} | all pass | {} |\n",
        md_value(doc, &["cancellation", "cases_passed"]),
        md_value(doc, &["cancellation", "cases_total"]),
        md_value(doc, &["cancellation", "all_passed"]),
    ));
    out.push_str(&format!(
        "| presentation checks | {}/{} | all pass | {} |\n",
        md_value(doc, &["presentation", "checks_passed"]),
        md_value(doc, &["presentation", "checks_total"]),
        md_value(doc, &["presentation", "all_passed"]),
    ));
    out.push_str(&format!(
        "| mathematical observability checks | {}/{} | all pass | {} |\n",
        md_value(doc, &["mathematical_observability", "checks_passed"]),
        md_value(doc, &["mathematical_observability", "checks_total"]),
        md_value(doc, &["mathematical_observability", "all_passed"]),
    ));
    out.push_str(&format!(
        "| diagnostics cases | {}/{} | all pass | {} |\n",
        md_value(doc, &["diagnostics", "cases_passed"]),
        md_value(doc, &["diagnostics", "cases_total"]),
        md_value(doc, &["diagnostics", "all_passed"]),
    ));
    out.push_str(&format!(
        "| agent contract checks | {}/{} | all pass | {} |\n",
        md_value(doc, &["agent_contract", "checks_passed"]),
        md_value(doc, &["agent_contract", "checks_total"]),
        md_value(doc, &["agent_contract", "all_passed"]),
    ));
    out.push_str(&format!(
        "| non-TTY environment cases | {}/{} (esc bytes={}) | all pass, zero ESC | {} |\n",
        md_value(doc, &["non_tty_environment", "cases_passed"]),
        md_value(doc, &["non_tty_environment", "cases_total"]),
        md_value(doc, &["non_tty_environment", "total_escape_bytes"]),
        md_value(doc, &["non_tty_environment", "all_passed"]),
    ));
    out.push_str(&format!(
        "| deterministic replay | deterministic={} events={} | true | {} |\n",
        md_value(doc, &["replay", "deterministic"]),
        md_value(doc, &["replay", "journal_events"]),
        md_value(doc, &["replay", "all_passed"]),
    ));
    out.push_str(&format!(
        "| renderer failure containment | checks {}/{} | all pass | {} |\n",
        md_value(doc, &["renderer_containment", "checks_passed"]),
        md_value(doc, &["renderer_containment", "checks_total"]),
        md_value(doc, &["renderer_containment", "all_passed"]),
    ));
    out.push_str(&format!(
        "| pipe safety | checks {}/{} | all pass | {} |\n",
        md_value(doc, &["pipe_safety", "checks_passed"]),
        md_value(doc, &["pipe_safety", "checks_total"]),
        md_value(doc, &["pipe_safety", "all_passed"]),
    ));
    out.push_str(&format!(
        "| ETA calibration | holdout={} coverage={} rel_err={} brier={} | measured; <10 disclosed | sufficient={} |\n",
        md_value(doc, &["eta_calibration", "holdout_samples"]),
        md_value(doc, &["eta_calibration", "interval_coverage"]),
        md_value(doc, &["eta_calibration", "duration_mean_abs_relative_error"]),
        md_value(doc, &["eta_calibration", "resource_exhausted_brier_score"]),
        md_value(doc, &["eta_calibration", "sample_count_sufficient"]),
    ));

    out.push_str("\n## Detailed checks\n\n");
    for section in [
        "startup",
        "first_feedback",
        "refresh",
        "instrumentation_overhead",
        "bounded_telemetry_memory",
        "terminal_restoration",
        "machine_readable",
        "presentation",
        "non_tty_environment",
        "semantic_equivalence",
        "mathematical_observability",
        "eta_calibration",
        "cancellation",
        "replay",
        "renderer_containment",
        "pipe_safety",
        "diagnostics",
        "agent_contract",
    ] {
        if let Some(section_doc) = doc.get(section) {
            out.push_str(&format!(
                "### {section}\n\n- checks: {}/{}\n- all_passed: {}\n\n",
                md_value(section_doc, &["checks_passed"]),
                md_value(section_doc, &["checks_total"]),
                md_value(section_doc, &["all_passed"]),
            ));
            if let Some(items) = section_doc.get("checks").and_then(Json::as_array) {
                for item in items {
                    out.push_str(&format!(
                        "- `{}`: {} — {}\n",
                        item.get("id").and_then(Json::as_str).unwrap_or("?"),
                        item.get("passed")
                            .and_then(Json::as_bool)
                            .map(|b| b.to_string())
                            .unwrap_or_else(|| "?".to_string()),
                        item.get("detail").and_then(Json::as_str).unwrap_or("")
                    ));
                }
                out.push('\n');
            }
        }
    }

    out.push_str("## Environment matrix\n\n");
    out.push_str("| Case | Exit | ESC out/err | Braille | stdout ASCII | max stderr chars | Passed |\n|---|---|---|---|---|---|---|\n");
    if let Some(cases) = doc
        .get("non_tty_environment")
        .and_then(|s| s.get("cases"))
        .and_then(Json::as_array)
    {
        for case in cases {
            out.push_str(&format!(
                "| {} | {} | {}/{} | {} | {} | {} | {} |\n",
                case.get("name").and_then(Json::as_str).unwrap_or("?"),
                case.get("exit_code")
                    .map(|v| md_value(&Json::object([("v", v.clone())]), &["v"]))
                    .unwrap_or_else(|| "?".to_string()),
                case.get("esc_stdout")
                    .map(|v| md_value(&Json::object([("v", v.clone())]), &["v"]))
                    .unwrap_or_else(|| "?".to_string()),
                case.get("esc_stderr")
                    .map(|v| md_value(&Json::object([("v", v.clone())]), &["v"]))
                    .unwrap_or_else(|| "?".to_string()),
                case.get("braille")
                    .and_then(Json::as_bool)
                    .map(|b| b.to_string())
                    .unwrap_or_else(|| "?".to_string()),
                case.get("stdout_ascii")
                    .and_then(Json::as_bool)
                    .map(|b| b.to_string())
                    .unwrap_or_else(|| "?".to_string()),
                case.get("max_stderr_line_chars")
                    .map(|v| md_value(&Json::object([("v", v.clone())]), &["v"]))
                    .unwrap_or_else(|| "?".to_string()),
                case.get("passed")
                    .and_then(Json::as_bool)
                    .map(|b| b.to_string())
                    .unwrap_or_else(|| "?".to_string()),
            ));
        }
    }

    out.push_str("\n## ETA calibration\n\n");
    out.push_str(&format!(
        "- source: {}\n- runs: {}\n- profiles: {}\n- total samples: {}\n- train samples: {}\n- holdout samples: {}\n- minimum holdout target: {}\n- sample_count_sufficient: {}\n- duration MAE: {}\n- relative error: {}\n- interval coverage: {}\n- resource-exhaustion Brier: {}\n- limitation: {}\n\n",
        md_value(doc, &["eta_calibration", "source"]),
        md_value(doc, &["eta_calibration", "runs"]),
        md_value(doc, &["eta_calibration", "profiles"]),
        md_value(doc, &["eta_calibration", "total_samples"]),
        md_value(doc, &["eta_calibration", "train_samples"]),
        md_value(doc, &["eta_calibration", "holdout_samples"]),
        md_value(doc, &["eta_calibration", "minimum_holdout_samples"]),
        md_value(doc, &["eta_calibration", "sample_count_sufficient"]),
        md_value(doc, &["eta_calibration", "duration_mae_ms"]),
        md_value(doc, &["eta_calibration", "duration_mean_abs_relative_error"]),
        md_value(doc, &["eta_calibration", "interval_coverage"]),
        md_value(doc, &["eta_calibration", "resource_exhausted_brier_score"]),
        md_value(doc, &["eta_calibration", "limitation"]),
    ));

    out.push_str("## Limitations\n\n");
    if let Some(items) = doc.get("limitations").and_then(Json::as_array) {
        for item in items {
            out.push_str(&format!("- {}\n", item.as_str().unwrap_or("")));
        }
    }
    out.push_str("\n## Notes\n\n");
    if let Some(items) = doc.get("notes").and_then(Json::as_array) {
        for item in items {
            out.push_str(&format!("- {}\n", item.as_str().unwrap_or("")));
        }
    }
    out.push('\n');
    out
}

pub fn render_scorecard_markdown(scorecard: &Json) -> String {
    let mut out = String::new();
    out.push_str("# Tekmerion CLI frontier scorecard\n\n");
    out.push_str(&format!(
        "- Schema: `{}`\n- Overall score: **{} / 100**\n- Interpretation: {}\n- Measurement schema: `{}`\n- Measurement sha256: `{}`\n- Target profile: `{}`\n- Thresholds: excellent >= {}, frontier candidate >= {}, exceptional >= {}\n\n",
        md_value(scorecard, &["schema"]),
        md_value(scorecard, &["overall_score"]),
        md_value(scorecard, &["interpretation"]),
        md_value(scorecard, &["source", "measurement_schema"]),
        md_value(scorecard, &["source", "measurement_sha256"]),
        md_value(scorecard, &["source", "target_profile"]),
        md_value(scorecard, &["thresholds", "excellent"]),
        md_value(scorecard, &["thresholds", "frontier_candidate"]),
        md_value(scorecard, &["thresholds", "exceptional"]),
    ));
    out.push_str(&format!(
        "{}\n\n",
        md_value(scorecard, &["interpretation_rubric"])
    ));
    out.push_str("## Dimensions\n\n");
    out.push_str("| Dimension | Weight % | Score | Weighted points |\n|---|---:|---:|---:|\n");
    if let Some(dims) = scorecard.get("dimensions").and_then(Json::as_array) {
        for dim in dims {
            out.push_str(&format!(
                "| {} | {} | {} | {} |\n",
                md_value(dim, &["name"]),
                md_value(dim, &["weight_percent"]),
                md_value(dim, &["score"]),
                md_value(dim, &["weighted_points"]),
            ));
        }
    }
    out.push('\n');
    if let Some(dims) = scorecard.get("dimensions").and_then(Json::as_array) {
        for dim in dims {
            out.push_str(&format!(
                "### {} ({}%)\n\n- Score: **{} / 100** (weighted points {})\n- Formula: {}\n",
                md_value(dim, &["name"]),
                md_value(dim, &["weight_percent"]),
                md_value(dim, &["score"]),
                md_value(dim, &["weighted_points"]),
                md_value(dim, &["formula"]),
            ));
            if let Some(comps) = dim.get("components").and_then(Json::as_array) {
                out.push_str("- Components:\n");
                for comp in comps {
                    out.push_str(&format!(
                        "  - `{}`: {} — {} ({})\n",
                        md_value(comp, &["id"]),
                        md_value(comp, &["score"]),
                        md_value(comp, &["detail"]),
                        md_value(comp, &["evidence_path"]),
                    ));
                }
            }
            if let Some(evidence) = dim.get("evidence").and_then(Json::as_array) {
                out.push_str("- Evidence:\n");
                for item in evidence {
                    out.push_str(&format!("  - `{}`\n", item.as_str().unwrap_or("")));
                }
            }
            if let Some(gaps) = dim.get("gaps").and_then(Json::as_array) {
                out.push_str("- Gaps:\n");
                for item in gaps {
                    out.push_str(&format!("  - {}\n", item.as_str().unwrap_or("")));
                }
            }
            out.push('\n');
        }
    }
    out.push_str("## Caps applied\n\n");
    if let Some(caps) = scorecard.get("caps_applied").and_then(Json::as_array) {
        if caps.is_empty() {
            out.push_str("- none\n");
        } else {
            for item in caps {
                out.push_str(&format!(
                    "- `{}` capped at {}: {}\n",
                    md_value(item, &["dimension"]),
                    md_value(item, &["cap"]),
                    md_value(item, &["reason"]),
                ));
            }
        }
    }
    out.push_str("\n## Five qualities\n\n");
    for (key, title) in [
        ("beautiful_uv", "Beautiful (uv-like)"),
        ("fast_ripgrep", "Fast (ripgrep-like)"),
        ("explanatory_rustc", "Explanatory (rustc-like)"),
        ("composable_unix", "Composable Unix"),
        (
            "mathematically_self_explaining",
            "Mathematically self-explaining",
        ),
    ] {
        if let Some(quality) = scorecard.get("five_qualities").and_then(|q| q.get(key)) {
            out.push_str(&format!(
                "### {title}\n\n{}\n\n",
                md_value(quality, &["assessment"])
            ));
            if let Some(items) = quality.get("evidence").and_then(Json::as_array) {
                out.push_str("- Evidence:\n");
                for item in items {
                    out.push_str(&format!("  - `{}`\n", item.as_str().unwrap_or("")));
                }
            }
            if let Some(items) = quality.get("remaining").and_then(Json::as_array) {
                out.push_str("- Remaining:\n");
                for item in items {
                    out.push_str(&format!("  - {}\n", item.as_str().unwrap_or("")));
                }
            }
            out.push('\n');
        }
    }
    out.push_str("## Gaps not yet measured\n\n");
    if let Some(items) = scorecard
        .get("gaps_not_yet_measured")
        .and_then(Json::as_array)
    {
        for item in items {
            out.push_str(&format!("- {}\n", item.as_str().unwrap_or("")));
        }
    }
    out.push_str(&format!(
        "\n## Honesty\n\n{}\n",
        md_value(scorecard, &["honesty"])
    ));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scorecard_computes_weights_and_respects_perturbation() {
        let measurement = Json::object([
            ("schema", js(QUALITY_SCHEMA)),
            ("generated_unix_ms", jn(1.0)),
            (
                "environment",
                Json::object([("target_profile", js("debug"))]),
            ),
            (
                "startup",
                Json::object([("median_ms", jn(5.0)), ("meets_target", jb(true))]),
            ),
            (
                "first_feedback",
                Json::object([("median_ms", jn(10.0)), ("meets_target", jb(true))]),
            ),
            (
                "refresh",
                Json::object([("observed_hz", jn(11.5)), ("meets_target", jb(true))]),
            ),
            (
                "instrumentation_overhead",
                Json::object([
                    ("available", jb(true)),
                    ("overhead_mean_percent", jn(0.5)),
                    ("meets_target", jb(true)),
                ]),
            ),
            (
                "presentation",
                Json::object([
                    ("checks", Json::Arr(vec![check("a", true, "ok")])),
                    ("checks_passed", jn(1.0)),
                    ("checks_total", jn(1.0)),
                ]),
            ),
            (
                "mathematical_observability",
                Json::object([
                    ("checks", Json::Arr(vec![check("a", true, "ok")])),
                    ("checks_passed", jn(1.0)),
                    ("checks_total", jn(1.0)),
                ]),
            ),
            (
                "machine_readable",
                Json::object([
                    ("parse_validity_rate", jn(1.0)),
                    ("schema_validity_rate", jn(1.0)),
                ]),
            ),
            (
                "semantic_equivalence",
                Json::object([("equivalent", jb(true)), ("direct_matches", jb(true))]),
            ),
            (
                "eta_calibration",
                Json::object([
                    ("holdout_samples", jn(3.0)),
                    ("interval_coverage", jn(1.0)),
                    ("duration_mean_abs_relative_error", jn(0.1)),
                    ("resource_exhausted_brier_score", jn(0.05)),
                ]),
            ),
            (
                "diagnostics",
                Json::object([
                    ("checks", Json::Arr(vec![check("a", true, "ok")])),
                    ("checks_passed", jn(1.0)),
                    ("checks_total", jn(1.0)),
                ]),
            ),
            (
                "agent_contract",
                Json::object([
                    ("checks", Json::Arr(vec![check("a", true, "ok")])),
                    ("checks_passed", jn(1.0)),
                    ("checks_total", jn(1.0)),
                ]),
            ),
            (
                "non_tty_environment",
                Json::object([
                    ("checks", Json::Arr(vec![check("a", true, "ok")])),
                    ("zero_escape_bytes", jb(true)),
                    ("cases_passed", jn(1.0)),
                    ("cases_total", jn(1.0)),
                ]),
            ),
            (
                "terminal_restoration",
                Json::object([("checks", Json::Arr(vec![check("a", true, "ok")]))]),
            ),
            (
                "cancellation",
                Json::object([
                    ("checks", Json::Arr(vec![check("a", true, "ok")])),
                    ("cases_passed", jn(1.0)),
                    ("cases_total", jn(1.0)),
                ]),
            ),
            (
                "bounded_telemetry_memory",
                Json::object([("bounded", jb(true))]),
            ),
            (
                "replay",
                Json::object([("deterministic", jb(true)), ("all_passed", jb(true))]),
            ),
            (
                "renderer_containment",
                Json::object([("checks", Json::Arr(vec![check("a", true, "ok")]))]),
            ),
            ("pipe_safety", Json::object([("all_passed", jb(true))])),
            ("limitations", Json::Arr(vec![js("fixture limitation")])),
        ]);
        let doc = scorecard(&measurement);
        let weights = doc.get("weights").and_then(Json::as_obj).unwrap();
        let sum: f64 = weights.values().filter_map(Json::as_f64).sum();
        assert!((sum - 100.0).abs() < 1e-6, "weights sum {sum}");
        let dims = doc.get("dimensions").and_then(Json::as_array).unwrap();
        assert_eq!(dims.len(), 8);
        let overall = doc.get("overall_score").and_then(Json::as_f64).unwrap();
        assert!((0.0..=100.0).contains(&overall));
        let mut worse = measurement.clone();
        if let Some(Json::Obj(map)) = worse.get_mut("startup") {
            map.insert("median_ms".into(), jn(400.0));
        }
        let worse_doc = scorecard(&worse);
        let before_resp = doc
            .get("dimensions")
            .and_then(Json::as_array)
            .unwrap()
            .iter()
            .find(|d| d.get("id").and_then(Json::as_str) == Some("responsiveness"))
            .and_then(|d| d.get("score"))
            .and_then(Json::as_f64)
            .unwrap();
        let after_resp = worse_doc
            .get("dimensions")
            .and_then(Json::as_array)
            .unwrap()
            .iter()
            .find(|d| d.get("id").and_then(Json::as_str) == Some("responsiveness"))
            .and_then(|d| d.get("score"))
            .and_then(Json::as_f64)
            .unwrap();
        assert!(after_resp < before_resp, "unmet target must lower score");
        let worse_overall = worse_doc
            .get("overall_score")
            .and_then(Json::as_f64)
            .unwrap();
        assert!(worse_overall <= overall);
    }
}

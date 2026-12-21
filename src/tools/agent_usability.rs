//! Fresh-agent usability benchmark with deterministic scripted scenarios
//! (T11.134.12). **Not on the verdict path.**
//!
//! The harness models a fresh agent as a deterministic scripted command policy
//! (no LLM, no network, no Python) and executes the real `tekmerion` binary in
//! isolated temporary HOME, state and working directories with an empty PATH.
//! Every measured value comes from real CLI subprocess output; timing is
//! observed wall-clock time on this host (`std::time::Instant`) and is labelled
//! as such. Decisions and pass/fail outcomes are deterministic.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::thread;
use std::time::{Duration, Instant};

use crate::tools::cli_quality::measure_environment;
use crate::tools::execution_event::now_unix_ms;
use crate::tools::json::{self, Json};
use crate::tools::schema_validate;
use crate::tools::sha256;

pub const USABILITY_SCHEMA: &str = "tekmerion.agent-usability/1";
pub const USABILITY_SCHEMA_PATH: &str = "schemas/tekmerion.agent-usability.v1.json";

pub const CERT_FIXTURE: &str = "tests/fixtures/native/add_comm_8.cert";
pub const DISCOVERY_MAX_OUTPUT_BYTES: usize = 128 * 1024;

pub const SCENARIO_IDS: &[&str] = &[
    "discovery_one_invocation",
    "failure_understanding_one_diagnostic",
    "incremental_event_retrieval",
    "equivalent_verification_reuse",
    "option_change_invalidation",
    "blocking_dependency_lookup",
    "interruption_recovery",
    "offline_evidence_validation",
];

static TEMP_COUNTER: AtomicU64 = AtomicU64::new(0);

#[derive(Clone, Debug)]
pub struct UsabilityOptions {
    pub repo_root: PathBuf,
    pub tekmerion_bin: PathBuf,
    pub command_timeout_ms: u64,
}

impl UsabilityOptions {
    pub fn new(repo_root: impl Into<PathBuf>, tekmerion_bin: impl Into<PathBuf>) -> Self {
        UsabilityOptions {
            repo_root: repo_root.into(),
            tekmerion_bin: tekmerion_bin.into(),
            command_timeout_ms: 30_000,
        }
    }
}

// ---------------------------------------------------------------------------
// Small JSON and field helpers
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

fn round3(value: f64) -> f64 {
    (value * 1000.0).round() / 1000.0
}

fn check(id: &str, passed: bool, detail: impl Into<String>) -> Json {
    Json::object([
        ("id", js(id)),
        ("passed", jb(passed)),
        ("detail", js(&detail.into())),
    ])
}

fn field_str<'a>(value: &'a Json, key: &str) -> Option<&'a str> {
    value.get(key).and_then(Json::as_str)
}

fn field_bool(value: &Json, key: &str) -> Option<bool> {
    value.get(key).and_then(Json::as_bool)
}

fn field_u64(value: &Json, key: &str) -> Option<u64> {
    value.get(key).and_then(Json::as_u64)
}

fn field_path<'a>(value: &'a Json, path: &[&str]) -> Option<&'a Json> {
    let mut current = value;
    for key in path {
        current = current.get(key)?;
    }
    Some(current)
}

fn field_path_str<'a>(value: &'a Json, path: &[&str]) -> Option<&'a str> {
    field_path(value, path).and_then(Json::as_str)
}

fn field_path_bool(value: &Json, path: &[&str]) -> Option<bool> {
    field_path(value, path).and_then(Json::as_bool)
}

fn null_or_absent(value: &Json, key: &str) -> bool {
    value.get(key).map(Json::is_null).unwrap_or(true)
}

fn strings(items: &[&str]) -> Vec<String> {
    items.iter().map(|item| (*item).to_string()).collect()
}

fn joined_list(doc: &Json, key: &str) -> Vec<String> {
    doc.get(key)
        .and_then(Json::as_array)
        .map(|items| {
            items
                .iter()
                .filter_map(Json::as_str)
                .map(str::to_string)
                .collect()
        })
        .unwrap_or_default()
}

fn action_names(doc: &Json) -> Vec<String> {
    doc.get("next_actions")
        .and_then(Json::as_array)
        .map(|items| {
            items
                .iter()
                .filter_map(|item| field_str(item, "action").map(str::to_string))
                .collect()
        })
        .unwrap_or_default()
}

// ---------------------------------------------------------------------------
// Isolated sandbox and bounded CLI runner
// ---------------------------------------------------------------------------

struct TempRoot {
    root: PathBuf,
}

impl TempRoot {
    fn new(label: &str) -> Result<Self, String> {
        let serial = TEMP_COUNTER.fetch_add(1, Ordering::Relaxed);
        let root = std::env::temp_dir().join(format!(
            "tekmerion-agent-usability-{label}-{}-{}-{}",
            std::process::id(),
            now_unix_ms(),
            serial
        ));
        fs::create_dir_all(&root)
            .map_err(|error| format!("cannot create temp dir {}: {error}", root.display()))?;
        Ok(TempRoot { root })
    }
}

impl Drop for TempRoot {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
}

struct Sandbox {
    temp: TempRoot,
    cwd: PathBuf,
    home: PathBuf,
    state: PathBuf,
    empty_bin: PathBuf,
}

impl Sandbox {
    fn new(label: &str) -> Result<Self, String> {
        let temp = TempRoot::new(label)?;
        let root = temp.root.clone();
        let cwd = root.join("work");
        let home = root.join("home");
        let state = root.join("state");
        let empty_bin = root.join("empty-bin");
        for dir in [&cwd, &home, &state, &empty_bin] {
            fs::create_dir_all(dir)
                .map_err(|error| format!("cannot create {}: {error}", dir.display()))?;
        }
        Ok(Sandbox {
            temp,
            cwd,
            home,
            state,
            empty_bin,
        })
    }

    fn root(&self) -> &Path {
        &self.temp.root
    }

    fn state_text(&self) -> String {
        self.state.to_string_lossy().into_owned()
    }
}

struct CliCall {
    code: Option<i32>,
    stdout: Vec<u8>,
    stderr: Vec<u8>,
    timed_out: bool,
    elapsed_ms: f64,
}

struct CliRunner<'a> {
    repo: &'a Path,
    bin: &'a Path,
    timeout_ms: u64,
    invocations: u64,
    stdout_bytes: u64,
    stderr_bytes: u64,
    elapsed_ms: f64,
    log: Vec<Json>,
}

impl<'a> CliRunner<'a> {
    fn new(repo: &'a Path, bin: &'a Path, timeout_ms: u64) -> Self {
        CliRunner {
            repo,
            bin,
            timeout_ms: timeout_ms.max(1000),
            invocations: 0,
            stdout_bytes: 0,
            stderr_bytes: 0,
            elapsed_ms: 0.0,
            log: Vec::new(),
        }
    }

    fn run(&mut self, sandbox: &Sandbox, label: &str, args: &[String]) -> Result<CliCall, String> {
        let mut command = Command::new(self.bin);
        command
            .current_dir(&sandbox.cwd)
            .args(args)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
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
            "PYTHON",
            "PYTHONHOME",
            "PYTHONPATH",
        ] {
            command.env_remove(key);
        }
        // An empty isolated PATH means no external tool (including Python) is
        // reachable from the CLI subprocess during the benchmark.
        command.env("PATH", &sandbox.empty_bin);
        command.env("HOME", &sandbox.home);
        command.env("TEKMERION_STATE_DIR", &sandbox.state);
        command.env("TERM", "dumb");
        command.env("NO_COLOR", "1");
        command.env("TEKMERION_ASCII", "1");
        command.env("TEKMERION_REDUCED_MOTION", "1");
        command.env("CI", "1");

        let start = Instant::now();
        let mut child = command
            .spawn()
            .map_err(|error| format!("spawn {} {:?}: {error}", self.bin.display(), args))?;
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
        let deadline = Instant::now() + Duration::from_millis(self.timeout_ms);
        let mut timed_out = false;
        let status = loop {
            match child
                .try_wait()
                .map_err(|error| format!("wait for {}: {error}", self.bin.display()))?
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
        let elapsed_ms = start.elapsed().as_secs_f64() * 1000.0;
        let code = status.and_then(|value| value.code());

        self.invocations += 1;
        self.stdout_bytes += stdout.len() as u64;
        self.stderr_bytes += stderr.len() as u64;
        self.elapsed_ms += elapsed_ms;
        self.log.push(Json::object([
            ("label", js(label)),
            (
                "exit_code",
                code.map(|value| jn(value as f64)).unwrap_or(Json::Null),
            ),
            ("timed_out", jb(timed_out)),
            ("stdout_bytes", jn(stdout.len() as f64)),
            ("stderr_bytes", jn(stderr.len() as f64)),
            ("elapsed_ms", jn(round3(elapsed_ms))),
        ]));

        Ok(CliCall {
            code,
            stdout,
            stderr,
            timed_out,
            elapsed_ms,
        })
    }
}

fn parse_call_json(call: &CliCall, label: &str) -> Result<Json, String> {
    let text = String::from_utf8_lossy(&call.stdout);
    json::parse(text.trim().as_bytes()).map_err(|error| {
        format!(
            "{} output is not valid JSON: {error}; exit={:?} stderr={}",
            label,
            call.code,
            String::from_utf8_lossy(&call.stderr)
        )
    })
}

fn schema_errors(repo: &Path, relative: &str, doc: &Json) -> Vec<String> {
    schema_validate::validate_file(&repo.join(relative), doc)
        .err()
        .unwrap_or_default()
}

fn schema_ok(repo: &Path, relative: &str, doc: &Json) -> bool {
    schema_errors(repo, relative, doc).is_empty()
}

fn verify_args(repo_text: &str, state_text: &str, target: &str, extra: &[&str]) -> Vec<String> {
    let mut args = vec![
        "verify".to_string(),
        target.to_string(),
        "--repo".to_string(),
        repo_text.to_string(),
        "--state-dir".to_string(),
        state_text.to_string(),
        "--json".to_string(),
        "--quiet".to_string(),
    ];
    args.extend(extra.iter().map(|item| (*item).to_string()));
    args
}

// ---------------------------------------------------------------------------
// Event helpers
// ---------------------------------------------------------------------------

fn event_array(doc: &Json) -> Vec<&Json> {
    doc.get("events")
        .and_then(Json::as_array)
        .map(|items| items.iter().collect())
        .unwrap_or_default()
}

fn event_ids(doc: &Json) -> Vec<String> {
    event_array(doc)
        .iter()
        .filter_map(|event| field_str(event, "event_id").map(str::to_string))
        .collect()
}

fn event_payload_digests(doc: &Json) -> Vec<String> {
    event_array(doc)
        .iter()
        .map(|event| sha256::hex(json::encode(event).as_bytes()))
        .collect()
}

fn event_sequences(doc: &Json) -> Vec<u64> {
    event_array(doc)
        .iter()
        .filter_map(|event| field_u64(event, "sequence"))
        .collect()
}

fn event_count_field(doc: &Json) -> Option<u64> {
    field_u64(doc, "event_count")
        .or_else(|| field_u64(doc, "returned_count"))
        .or_else(|| Some(event_array(doc).len() as u64))
}

fn all_events_schema_valid(repo: &Path, doc: &Json) -> bool {
    event_array(doc)
        .iter()
        .all(|event| schema_ok(repo, "schemas/tekmerion.execution-event.v1.json", event))
}

fn duplicate_count(items: &[String]) -> usize {
    let unique: BTreeSet<&String> = items.iter().collect();
    items.len().saturating_sub(unique.len())
}

fn overlap_count(left: &[String], right: &[String]) -> usize {
    let set: BTreeSet<&String> = right.iter().collect();
    left.iter().filter(|item| set.contains(*item)).count()
}

fn missing_from_set(required: &[String], present: &[String]) -> Vec<String> {
    let set: BTreeSet<&String> = present.iter().collect();
    required
        .iter()
        .filter(|item| !set.contains(*item))
        .cloned()
        .collect()
}

// ---------------------------------------------------------------------------
// Scenario recorder
// ---------------------------------------------------------------------------

struct Scenario {
    id: &'static str,
    title: &'static str,
    description: &'static str,
    start: Instant,
    checks: Vec<Json>,
    incorrect: Vec<String>,
    unnecessary_recomputations: u64,
    evidence: BTreeMap<String, Json>,
}

impl Scenario {
    fn new(id: &'static str, title: &'static str, description: &'static str) -> Self {
        Scenario {
            id,
            title,
            description,
            start: Instant::now(),
            checks: Vec::new(),
            incorrect: Vec::new(),
            unnecessary_recomputations: 0,
            evidence: BTreeMap::new(),
        }
    }

    fn check(&mut self, id: &str, passed: bool, detail: impl Into<String>) {
        self.checks.push(check(id, passed, detail));
    }

    fn decision(
        &mut self,
        id: &str,
        passed: bool,
        detail: impl Into<String>,
        wrong_description: impl Into<String>,
    ) {
        self.check(id, passed, detail);
        if !passed {
            self.incorrect.push(wrong_description.into());
        }
    }

    fn evidence(&mut self, key: &str, value: Json) {
        self.evidence.insert(key.to_string(), value);
    }

    fn finish(self, runner: &CliRunner<'_>) -> Json {
        let elapsed_ms = self.start.elapsed().as_secs_f64() * 1000.0;
        let all_checks_passed = !self.checks.is_empty()
            && self
                .checks
                .iter()
                .all(|item| item.get("passed").and_then(Json::as_bool) == Some(true));
        let passed = all_checks_passed && self.incorrect.is_empty();
        let output_bytes = runner.stdout_bytes + runner.stderr_bytes;
        Json::object([
            ("id", js(self.id)),
            ("title", js(self.title)),
            ("description", js(self.description)),
            ("passed", jb(passed)),
            ("invocations", jn(runner.invocations as f64)),
            ("stdout_bytes", jn(runner.stdout_bytes as f64)),
            ("stderr_bytes", jn(runner.stderr_bytes as f64)),
            ("output_bytes", jn(output_bytes as f64)),
            (
                "unnecessary_recomputations",
                jn(self.unnecessary_recomputations as f64),
            ),
            ("elapsed_ms", jn(round3(elapsed_ms))),
            ("incorrect_agent_decisions", jn(self.incorrect.len() as f64)),
            (
                "incorrect_decision_details",
                Json::Arr(self.incorrect.into_iter().map(Json::Str).collect()),
            ),
            ("checks", Json::Arr(self.checks)),
            ("evidence", Json::Obj(self.evidence)),
            ("invocation_log", Json::Arr(runner.log.clone())),
        ])
    }
}

// ---------------------------------------------------------------------------
// (a) Discovery in one invocation
// ---------------------------------------------------------------------------

fn scenario_discovery(repo: &Path, bin: &Path, timeout_ms: u64) -> Result<Json, String> {
    let sandbox = Sandbox::new("a-discovery")?;
    let mut runner = CliRunner::new(repo, bin, timeout_ms);
    let mut s = Scenario::new(
        SCENARIO_IDS[0],
        "Discovery in one invocation",
        "A fresh agent runs `tekmerion capabilities --json` once and must obtain commands, schemas, error/exit codes, trust boundary and the native-Rust authority within a bounded output size.",
    );

    let args = vec![
        "capabilities".to_string(),
        "--json".to_string(),
        "--repo".to_string(),
        repo.to_string_lossy().into_owned(),
        "--state-dir".to_string(),
        sandbox.state_text(),
    ];
    let call = runner.run(&sandbox, "capabilities_json", &args)?;

    s.check(
        "exit_code_zero",
        call.code == Some(0) && !call.timed_out,
        format!("exit_code={:?} timed_out={}", call.code, call.timed_out),
    );

    let bounded = !call.stdout.is_empty() && call.stdout.len() <= DISCOVERY_MAX_OUTPUT_BYTES;
    s.decision(
        "bounded_output_bytes",
        bounded,
        format!(
            "stdout_bytes={} limit_bytes={}",
            call.stdout.len(),
            DISCOVERY_MAX_OUTPUT_BYTES
        ),
        format!(
            "discovery output was empty or exceeded the {} byte bound ({} bytes)",
            DISCOVERY_MAX_OUTPUT_BYTES,
            call.stdout.len()
        ),
    );

    s.decision(
        "single_invocation",
        runner.invocations == 1,
        format!("invocations={}", runner.invocations),
        format!(
            "discovery took {} invocations instead of one",
            runner.invocations
        ),
    );

    let doc = parse_call_json(&call, "capabilities")?;
    let cli_schema_ok = schema_ok(repo, "schemas/tekmerion.capabilities-cli.v1.json", &doc);
    let result_schema_ok = schema_ok(repo, "schemas/tekmerion.capabilities-result.v1.json", &doc);
    s.check(
        "capabilities_schema_valid",
        cli_schema_ok && result_schema_ok,
        format!(
            "capabilities_cli_schema_ok={} capabilities_result_schema_ok={}",
            cli_schema_ok, result_schema_ok
        ),
    );

    let operations: Vec<String> = doc
        .get("operations")
        .and_then(Json::as_array)
        .map(|items| {
            items
                .iter()
                .filter_map(|item| field_str(item, "name").map(str::to_string))
                .collect()
        })
        .unwrap_or_default();
    let required_commands = strings(&[
        "verify",
        "check",
        "runs",
        "evidence",
        "capabilities",
        "schema",
        "search",
        "status",
        "inspect",
        "explain",
        "doctor",
    ]);
    let missing = missing_from_set(&required_commands, &operations);
    s.decision(
        "commands_discovered",
        missing.is_empty(),
        format!(
            "operations={} required_checked={} missing={}",
            operations.len(),
            required_commands.len(),
            missing.len()
        ),
        format!(
            "discovery did not list required commands: {}",
            missing.join(",")
        ),
    );

    let schema_items = doc
        .get("schemas")
        .and_then(Json::as_array)
        .map(|items| items.to_vec())
        .unwrap_or_default();
    let schema_inventory_ok = !schema_items.is_empty()
        && schema_items.iter().all(|item| {
            field_bool(item, "present") == Some(true)
                && field_bool(item, "matches_canonical") == Some(true)
        })
        && [
            "tekmerion.agent-usability/1",
            "tekmerion.cli-quality/1",
            "tekmerion.completion-report/1",
        ]
        .iter()
        .all(|required| {
            schema_items
                .iter()
                .any(|item| field_str(item, "id") == Some(*required))
        });
    s.decision(
        "schema_inventory_complete",
        schema_inventory_ok,
        format!(
            "schemas_listed={} agent_usability_listed={} all_present_and_canonical={}",
            schema_items.len(),
            schema_items
                .iter()
                .any(|item| { field_str(item, "id") == Some("tekmerion.agent-usability/1") }),
            schema_inventory_ok
        ),
        "capabilities schema inventory was incomplete or contained a missing/non-canonical schema",
    );

    let python_invoked = field_path_bool(&doc, &["authority", "python_invoked"]);
    let network = field_path_bool(&doc, &["authority", "network"]);
    let trust_present = doc.get("trust_boundary").is_some();
    let ai_contract_present = doc.get("ai_contract").is_some();
    let taxonomy_present = doc.get("outcome_taxonomy").is_some();
    let diagnostics_present = doc.get("diagnostic_codes").is_some();
    let authority_ok = python_invoked == Some(false)
        && network == Some(false)
        && trust_present
        && ai_contract_present
        && taxonomy_present
        && diagnostics_present;
    s.decision(
        "authority_truthful",
        authority_ok,
        format!(
            "python_invoked={:?} network={:?} trust_boundary={} ai_contract={} outcome_taxonomy={} diagnostic_codes={}",
            python_invoked,
            network,
            trust_present,
            ai_contract_present,
            taxonomy_present,
            diagnostics_present
        ),
        format!(
            "capabilities authority was untruthful or incomplete: python_invoked={:?} network={:?}",
            python_invoked, network
        ),
    );

    s.evidence("capabilities_stdout_bytes", jn(call.stdout.len() as f64));
    s.evidence(
        "discovery_bound_bytes",
        jn(DISCOVERY_MAX_OUTPUT_BYTES as f64),
    );
    s.evidence("operations_count", jn(operations.len() as f64));
    s.evidence(
        "required_commands_checked",
        jn(required_commands.len() as f64),
    );
    s.evidence("schemas_count", jn(schema_items.len() as f64));
    s.evidence(
        "agent_usability_schema_listed",
        jb(schema_items
            .iter()
            .any(|item| field_str(item, "id") == Some("tekmerion.agent-usability/1"))),
    );
    s.evidence("python_invoked", jb(python_invoked == Some(true)));
    s.evidence("network_used", jb(network == Some(true)));
    s.evidence(
        "capabilities_schema_id",
        field_path_str(&doc, &["authority", "capabilities_schema"])
            .map(js)
            .unwrap_or(Json::Null),
    );
    Ok(s.finish(&runner))
}

// ---------------------------------------------------------------------------
// (b) Failure understanding in one structured diagnostic
// ---------------------------------------------------------------------------

fn scenario_failure_understanding(
    repo: &Path,
    bin: &Path,
    timeout_ms: u64,
) -> Result<Json, String> {
    let sandbox = Sandbox::new("b-failure")?;
    let mut runner = CliRunner::new(repo, bin, timeout_ms);
    let mut s = Scenario::new(
        SCENARIO_IDS[1],
        "Failure understanding in one structured diagnostic",
        "A fresh agent verifies a truncated certificate once and must receive one structured diagnostic with outcome class, error code, reason, recovery/next actions and no false disproof classification.",
    );

    let bad_cert = sandbox.cwd.join("truncated.cert");
    fs::write(&bad_cert, b"tekmerion-native-cert v1\ntheorem 0\n")
        .map_err(|error| format!("cannot write truncated certificate: {error}"))?;
    let args = verify_args(
        &repo.to_string_lossy(),
        &sandbox.state_text(),
        &bad_cert.to_string_lossy(),
        &[],
    );
    let call = runner.run(&sandbox, "verify_truncated_certificate", &args)?;
    s.check(
        "exit_code_six_inconclusive",
        call.code == Some(6) && !call.timed_out,
        format!("exit_code={:?} timed_out={}", call.code, call.timed_out),
    );

    let doc = parse_call_json(&call, "verify truncated certificate")?;
    let report_schema_ok = schema_ok(repo, "schemas/tekmerion.completion-report.v1.json", &doc);
    let diagnostic = doc.get("diagnostic").cloned().unwrap_or(Json::Null);
    let diagnostic_schema_ok = schema_ok(repo, "schemas/tekmerion.diagnostic.v1.json", &diagnostic);
    s.check(
        "structured_schemas_valid",
        report_schema_ok && diagnostic_schema_ok,
        format!(
            "completion_report_schema_ok={} diagnostic_schema_ok={}",
            report_schema_ok, diagnostic_schema_ok
        ),
    );

    let outcome = field_str(&doc, "outcome_class");
    let verdict = field_str(&doc, "verdict");
    let disproof = field_bool(&doc, "mathematical_disproof");
    let diagnostic_outcome = field_str(&diagnostic, "outcome_class");
    let classification_ok = outcome == Some("INVALID_EVIDENCE")
        && verdict == Some("inconclusive")
        && disproof == Some(false)
        && diagnostic_outcome == Some("INVALID_EVIDENCE");
    s.decision(
        "outcome_classification_correct",
        classification_ok,
        format!(
            "outcome_class={:?} verdict={:?} mathematical_disproof={:?} diagnostic_outcome={:?}",
            outcome, verdict, disproof, diagnostic_outcome
        ),
        format!(
            "misclassified failure outcome: outcome_class={:?} verdict={:?} mathematical_disproof={:?}",
            outcome, verdict, disproof
        ),
    );

    let diagnostic_code = field_str(&diagnostic, "code");
    let code_present = diagnostic_code
        .map(|code| code.starts_with("TKM-"))
        .unwrap_or(false);
    let what_happened = field_str(&diagnostic, "what_happened")
        .or_else(|| field_str(&diagnostic, "summary"))
        .unwrap_or("");
    let reason_present = field_path_str(&diagnostic, &["why", "summary"])
        .or_else(|| field_path_str(&diagnostic, &["why", "reason_code"]))
        .or_else(|| field_str(&diagnostic, "summary"))
        .map(|text| !text.trim().is_empty())
        .unwrap_or(false);
    let recovery_present = field_path_str(&diagnostic, &["what_next", "recovery"])
        .or_else(|| field_str(&doc, "recovery"))
        .map(|text| !text.trim().is_empty())
        .unwrap_or(false);
    let actions = action_names(&doc);
    let diagnostic_actions = action_names(&diagnostic);
    let repair_action = actions
        .iter()
        .chain(diagnostic_actions.iter())
        .any(|action| action == "repair_or_replace_evidence");
    let diagnostic_ok = code_present
        && !what_happened.trim().is_empty()
        && reason_present
        && recovery_present
        && repair_action;
    s.decision(
        "single_structured_diagnostic_complete",
        diagnostic_ok,
        format!(
            "diagnostic_code={:?} code_present={} what_happened={} reason_present={} recovery_present={} next_actions={:?}",
            diagnostic_code,
            code_present,
            !what_happened.trim().is_empty(),
            reason_present,
            recovery_present,
            actions
        ),
        format!(
            "structured diagnostic was incomplete: code={:?} reason_present={} recovery_present={} repair_action={}",
            diagnostic_code, reason_present, recovery_present, repair_action
        ),
    );

    s.decision(
        "single_invocation",
        runner.invocations == 1,
        format!("invocations={}", runner.invocations),
        format!(
            "failure understanding took {} invocations instead of one",
            runner.invocations
        ),
    );

    s.evidence(
        "exit_code",
        call.code
            .map(|value| jn(value as f64))
            .unwrap_or(Json::Null),
    );
    s.evidence("outcome_class", outcome.map(js).unwrap_or(Json::Null));
    s.evidence("verdict", verdict.map(js).unwrap_or(Json::Null));
    s.evidence(
        "diagnostic_code",
        diagnostic_code.map(js).unwrap_or(Json::Null),
    );
    s.evidence("mathematical_disproof", jb(disproof == Some(true)));
    s.evidence("reason_present", jb(reason_present));
    s.evidence("recovery_present", jb(recovery_present));
    s.evidence(
        "next_actions",
        Json::Arr(actions.into_iter().map(Json::Str).collect()),
    );
    Ok(s.finish(&runner))
}

// ---------------------------------------------------------------------------
// (c) Incremental event retrieval with no duplicate payloads
// ---------------------------------------------------------------------------

fn scenario_incremental_events(repo: &Path, bin: &Path, timeout_ms: u64) -> Result<Json, String> {
    let sandbox = Sandbox::new("c-events")?;
    let mut runner = CliRunner::new(repo, bin, timeout_ms);
    let mut s = Scenario::new(
        SCENARIO_IDS[2],
        "Incremental event retrieval without duplicate payloads",
        "A fresh agent pauses a real verification, retrieves events, resumes the run and polls `runs events --since`: the incremental poll must return only new events with unique ids/payloads, and the terminal poll must return nothing.",
    );
    let repo_text = repo.to_string_lossy().into_owned();
    let state_text = sandbox.state_text();
    let cert = repo.join(CERT_FIXTURE).to_string_lossy().into_owned();

    let paused = runner.run(
        &sandbox,
        "verify_pause_after_parse",
        &verify_args(&repo_text, &state_text, &cert, &["--pause-after", "parse"]),
    )?;
    s.check(
        "pause_run_started",
        paused.code == Some(0) && !paused.timed_out,
        format!("exit_code={:?} timed_out={}", paused.code, paused.timed_out),
    );
    let paused_doc = parse_call_json(&paused, "pause run")?;
    let run_id = field_str(&paused_doc, "run_id")
        .ok_or("pause output missing run_id")?
        .to_string();
    s.check(
        "pause_status_reported",
        field_str(&paused_doc, "status") == Some("paused"),
        format!("status={:?}", field_str(&paused_doc, "status")),
    );

    let events1_call = runner.run(
        &sandbox,
        "runs_events_initial",
        &strings(&[
            "runs",
            "events",
            run_id.as_str(),
            "--repo",
            repo_text.as_str(),
            "--state-dir",
            state_text.as_str(),
            "--json",
        ]),
    )?;
    let events1 = parse_call_json(&events1_call, "events initial")?;
    let events1_schema_open = schema_ok(repo, "schemas/tekmerion.run-events.v1.json", &events1);
    let events1_schema_events = all_events_schema_valid(repo, &events1);
    s.check(
        "initial_events_schema_valid",
        events1_schema_open && events1_schema_events,
        format!(
            "run_events_schema_ok={} execution_event_schema_ok={}",
            events1_schema_open, events1_schema_events
        ),
    );
    let first_ids = event_ids(&events1);
    let first_digests = event_payload_digests(&events1);
    let first_sequences = event_sequences(&events1);
    let paused_next = field_u64(&events1, "next_sequence").unwrap_or_else(|| {
        first_sequences
            .iter()
            .copied()
            .max()
            .map(|m| m + 1)
            .unwrap_or(0)
    });
    let first_count = first_ids.len();
    s.check(
        "initial_events_nonempty",
        !first_ids.is_empty(),
        format!("initial_event_count={first_count}"),
    );
    s.check(
        "initial_events_unique",
        duplicate_count(&first_ids) == 0 && duplicate_count(&first_digests) == 0,
        format!(
            "duplicate_ids={} duplicate_payloads={}",
            duplicate_count(&first_ids),
            duplicate_count(&first_digests)
        ),
    );

    let resumed_call = runner.run(
        &sandbox,
        "runs_resume",
        &strings(&[
            "runs",
            "resume",
            run_id.as_str(),
            "--repo",
            repo_text.as_str(),
            "--state-dir",
            state_text.as_str(),
            "--json",
            "--quiet",
        ]),
    )?;
    s.check(
        "resume_completed_verification",
        resumed_call.code == Some(0) && !resumed_call.timed_out,
        format!(
            "exit_code={:?} timed_out={}",
            resumed_call.code, resumed_call.timed_out
        ),
    );
    let resumed_doc = parse_call_json(&resumed_call, "resume")?;
    s.check(
        "resume_verdict_verified",
        field_str(&resumed_doc, "verdict") == Some("verified")
            && field_str(&resumed_doc, "run_id") == Some(run_id.as_str()),
        format!(
            "verdict={:?} run_id_matches={}",
            field_str(&resumed_doc, "verdict"),
            field_str(&resumed_doc, "run_id") == Some(run_id.as_str())
        ),
    );

    let since_text = paused_next.to_string();
    let incremental_call = runner.run(
        &sandbox,
        "runs_events_since_paused_next",
        &strings(&[
            "runs",
            "events",
            run_id.as_str(),
            "--since",
            since_text.as_str(),
            "--repo",
            repo_text.as_str(),
            "--state-dir",
            state_text.as_str(),
            "--json",
        ]),
    )?;
    let incremental = parse_call_json(&incremental_call, "events incremental")?;
    let incremental_schema_open =
        schema_ok(repo, "schemas/tekmerion.run-events.v1.json", &incremental);
    let incremental_schema_events = all_events_schema_valid(repo, &incremental);
    let new_ids = event_ids(&incremental);
    let new_digests = event_payload_digests(&incremental);
    let new_sequences = event_sequences(&incremental);
    let new_returned = field_u64(&incremental, "returned_count").unwrap_or(new_ids.len() as u64);
    let new_next = field_u64(&incremental, "next_sequence").unwrap_or_else(|| {
        new_sequences
            .iter()
            .copied()
            .max()
            .map(|m| m + 1)
            .unwrap_or(paused_next)
    });

    let id_overlap = overlap_count(&new_ids, &first_ids);
    let digest_overlap = overlap_count(&new_digests, &first_digests);
    let all_ids_combined: Vec<String> = first_ids
        .iter()
        .cloned()
        .chain(new_ids.iter().cloned())
        .collect();
    let all_digests_combined: Vec<String> = first_digests
        .iter()
        .cloned()
        .chain(new_digests.iter().cloned())
        .collect();
    let duplicate_ids = duplicate_count(&all_ids_combined);
    let duplicate_payloads = duplicate_count(&all_digests_combined);
    let sequences_incremental =
        !new_sequences.is_empty() && new_sequences.iter().all(|seq| *seq >= paused_next);
    let incremental_only_new = !new_ids.is_empty()
        && sequences_incremental
        && id_overlap == 0
        && digest_overlap == 0
        && new_returned == new_ids.len() as u64;

    s.decision(
        "incremental_returns_only_new_events",
        incremental_only_new,
        format!(
            "paused_next_sequence={} incremental_events={} returned_count={} min_sequence_ok={} overlap_ids={} overlap_payloads={}",
            paused_next,
            new_ids.len(),
            new_returned,
            sequences_incremental,
            id_overlap,
            digest_overlap
        ),
        format!(
            "incremental poll re-emitted old events or failed to return only new events: incremental={} overlap_ids={} overlap_payloads={}",
            new_ids.len(),
            id_overlap,
            digest_overlap
        ),
    );
    s.decision(
        "no_duplicate_event_ids_or_payloads",
        duplicate_ids == 0 && duplicate_payloads == 0,
        format!(
            "duplicate_event_ids={} duplicate_payload_digests={} total_events={}",
            duplicate_ids,
            duplicate_payloads,
            all_ids_combined.len()
        ),
        format!(
            "duplicate event ids or payloads observed: duplicate_ids={} duplicate_payloads={}",
            duplicate_ids, duplicate_payloads
        ),
    );

    let terminal_call = runner.run(
        &sandbox,
        "runs_events_since_next",
        &strings(&[
            "runs",
            "events",
            run_id.as_str(),
            "--since",
            &new_next.to_string(),
            "--repo",
            repo_text.as_str(),
            "--state-dir",
            state_text.as_str(),
            "--json",
        ]),
    )?;
    let terminal = parse_call_json(&terminal_call, "events terminal")?;
    let terminal_schema_open = schema_ok(repo, "schemas/tekmerion.run-events.v1.json", &terminal);
    let terminal_events = event_ids(&terminal);
    let terminal_returned =
        field_u64(&terminal, "returned_count").unwrap_or(terminal_events.len() as u64);
    s.decision(
        "terminal_poll_returns_no_reemission",
        terminal_returned == 0 && terminal_events.is_empty(),
        format!(
            "terminal_returned_count={} terminal_events={}",
            terminal_returned,
            terminal_events.len()
        ),
        format!(
            "terminal incremental poll re-emitted {} event(s)",
            terminal_events.len()
        ),
    );

    s.check(
        "incremental_events_schema_valid",
        incremental_schema_open && incremental_schema_events,
        format!(
            "run_events_schema_ok={} execution_event_schema_ok={}",
            incremental_schema_open, incremental_schema_events
        ),
    );
    s.check(
        "terminal_events_schema_valid",
        terminal_schema_open,
        format!("terminal_run_events_schema_ok={terminal_schema_open}"),
    );

    s.evidence("paused_event_count", jn(first_count as f64));
    s.evidence("incremental_event_count", jn(new_ids.len() as f64));
    s.evidence("terminal_event_count", jn(terminal_events.len() as f64));
    s.evidence("paused_next_sequence", jn(paused_next as f64));
    s.evidence("incremental_returned_count", jn(new_returned as f64));
    s.evidence("terminal_returned_count", jn(terminal_returned as f64));
    s.evidence("duplicate_event_ids", jn(duplicate_ids as f64));
    s.evidence("duplicate_payload_digests", jn(duplicate_payloads as f64));
    s.evidence("overlap_with_paused_ids", jn(id_overlap as f64));
    s.evidence("overlap_with_paused_payloads", jn(digest_overlap as f64));
    Ok(s.finish(&runner))
}

// ---------------------------------------------------------------------------
// (d) Equivalent verification reuse (including stale source negative control)
// ---------------------------------------------------------------------------

fn scenario_equivalent_reuse(repo: &Path, bin: &Path, timeout_ms: u64) -> Result<Json, String> {
    let sandbox = Sandbox::new("d-reuse")?;
    let mut runner = CliRunner::new(repo, bin, timeout_ms);
    let mut s = Scenario::new(
        SCENARIO_IDS[3],
        "Equivalent verification reuse",
        "A fresh run followed by an equivalent repeat must be labelled REUSED with reused_from set and no checker execution; a stale/missing source run must be refused and force recomputation (mixed negative decision).",
    );
    let repo_text = repo.to_string_lossy().into_owned();
    let state_text = sandbox.state_text();
    let cert = repo.join(CERT_FIXTURE).to_string_lossy().into_owned();
    let args = verify_args(&repo_text, &state_text, &cert, &[]);

    let fresh_call = runner.run(&sandbox, "verify_fresh", &args)?;
    s.check(
        "fresh_exit_zero",
        fresh_call.code == Some(0) && !fresh_call.timed_out,
        format!(
            "exit_code={:?} timed_out={}",
            fresh_call.code, fresh_call.timed_out
        ),
    );
    let fresh = parse_call_json(&fresh_call, "fresh verify")?;
    let fresh_schema_ok = schema_ok(repo, "schemas/tekmerion.completion-report.v1.json", &fresh);
    let fresh_reuse_schema_ok = fresh
        .get("execution_reuse")
        .map(|reuse| schema_ok(repo, "schemas/tekmerion.execution-reuse.v1.json", reuse))
        .unwrap_or(false);
    s.check(
        "fresh_schemas_valid",
        fresh_schema_ok && fresh_reuse_schema_ok,
        format!(
            "completion_report_schema_ok={} execution_reuse_schema_ok={}",
            fresh_schema_ok, fresh_reuse_schema_ok
        ),
    );
    let source_id = field_str(&fresh, "run_id")
        .ok_or("fresh run missing run_id")?
        .to_string();
    let fresh_decision = field_path_str(&fresh, &["execution_reuse", "decision"]).unwrap_or("");
    let fresh_outcome = field_str(&fresh, "outcome_class").unwrap_or("");
    s.check(
        "fresh_run_recomputed",
        fresh_outcome == "VERIFIED" && fresh_decision == "recomputed",
        format!(
            "outcome_class={:?} reuse_decision={:?}",
            fresh_outcome, fresh_decision
        ),
    );

    let repeat_call = runner.run(&sandbox, "verify_equivalent_repeat", &args)?;
    let repeat = parse_call_json(&repeat_call, "equivalent repeat")?;
    let repeat_schema_ok = schema_ok(repo, "schemas/tekmerion.completion-report.v1.json", &repeat);
    let repeat_reuse_schema_ok = repeat
        .get("execution_reuse")
        .map(|reuse| schema_ok(repo, "schemas/tekmerion.execution-reuse.v1.json", reuse))
        .unwrap_or(false);
    s.check(
        "repeat_schemas_valid",
        repeat_schema_ok && repeat_reuse_schema_ok,
        format!(
            "completion_report_schema_ok={} execution_reuse_schema_ok={}",
            repeat_schema_ok, repeat_reuse_schema_ok
        ),
    );
    let repeat_outcome = field_str(&repeat, "outcome_class").unwrap_or("");
    let repeat_decision = field_path_str(&repeat, &["execution_reuse", "decision"]).unwrap_or("");
    let repeat_reused_from = field_str(&repeat, "reused_from")
        .or_else(|| field_path_str(&repeat, &["execution_reuse", "reused_from"]));
    let repeat_reused_flag = field_path_bool(&repeat, &["execution_reuse", "reused"]);
    let repeat_recomputed_flag = field_path_bool(&repeat, &["execution_reuse", "recomputed"]);
    let independent_performed_this_run = field_path_bool(
        &repeat,
        &["guarantees", "independent_check", "performed_this_run"],
    );
    let independent_performed =
        field_path_bool(&repeat, &["guarantees", "independent_check", "performed"]);
    let independent_source_performed = field_path_bool(
        &repeat,
        &["guarantees", "independent_check", "source_performed"],
    );
    let budget_mechanism = field_path_str(&repeat, &["budget", "mechanism"]).unwrap_or("");
    let no_checker_executed = budget_mechanism.contains("no verification worker")
        || budget_mechanism.contains("no checker");
    let reuse_correct = repeat_outcome == "REUSED"
        && repeat_decision == "reused"
        && repeat_reused_from == Some(source_id.as_str())
        && repeat_reused_flag == Some(true)
        && repeat_recomputed_flag == Some(false)
        && independent_performed == Some(false)
        && independent_performed_this_run == Some(false)
        && independent_source_performed == Some(true)
        && no_checker_executed;
    if !reuse_correct && (repeat_recomputed_flag == Some(true) || repeat_decision == "recomputed") {
        s.unnecessary_recomputations += 1;
    }
    s.decision(
        "equivalent_reuse_correct",
        reuse_correct,
        format!(
            "outcome_class={:?} decision={:?} reused_from_matches={} reused={:?} recomputed={:?} independent_performed_this_run={:?} budget_mechanism_no_checker={}",
            repeat_outcome,
            repeat_decision,
            repeat_reused_from == Some(source_id.as_str()),
            repeat_reused_flag,
            repeat_recomputed_flag,
            independent_performed_this_run,
            no_checker_executed
        ),
        format!(
            "equivalent request was not reused correctly: outcome_class={:?} decision={:?} reused_from_matches={} recomputed={:?}",
            repeat_outcome,
            repeat_decision,
            repeat_reused_from == Some(source_id.as_str()),
            repeat_recomputed_flag
        ),
    );

    // Negative control: remove the source run directory and verify that reuse
    // fails closed to recomputation with an explicit reason.
    let source_dir = sandbox.state.join("runs").join(&source_id);
    let removed_source = fs::remove_dir_all(&source_dir).is_ok();
    s.check(
        "source_run_removed_for_negative_control",
        removed_source,
        format!("removed_source_dir={removed_source}"),
    );
    let stale_call = runner.run(&sandbox, "verify_after_source_removed", &args)?;
    let stale = parse_call_json(&stale_call, "stale source verify")?;
    let stale_schema_ok = schema_ok(repo, "schemas/tekmerion.completion-report.v1.json", &stale);
    s.check(
        "stale_report_schema_valid",
        stale_schema_ok,
        format!("completion_report_schema_ok={stale_schema_ok}"),
    );
    let stale_outcome = field_str(&stale, "outcome_class").unwrap_or("");
    let stale_decision = field_path_str(&stale, &["execution_reuse", "decision"]).unwrap_or("");
    let stale_reused_from = stale.get("reused_from");
    let stale_reasons = stale
        .get("execution_reuse")
        .and_then(|reuse| reuse.get("reasons"))
        .and_then(Json::as_array)
        .map(|items| {
            items
                .iter()
                .filter_map(Json::as_str)
                .collect::<Vec<_>>()
                .join(" | ")
        })
        .unwrap_or_default();
    let stale_reason_explicit = stale_reasons.contains("no longer present")
        || stale_reasons.contains("pruned")
        || stale_reasons.contains("removed")
        || stale_reasons.contains("corrupt");
    let stale_refusal_ok = stale_outcome == "VERIFIED"
        && stale_decision == "recomputed"
        && stale_reused_from.map(Json::is_null).unwrap_or(true)
        && stale_reason_explicit;
    s.decision(
        "stale_source_refused_for_reuse",
        stale_refusal_ok,
        format!(
            "outcome_class={:?} decision={:?} reused_from_null_or_absent={} reason_explicit={}",
            stale_outcome,
            stale_decision,
            stale_reused_from.map(Json::is_null).unwrap_or(true),
            stale_reason_explicit
        ),
        format!(
            "stale/missing source was not refused for reuse: decision={:?} reasons={:?}",
            stale_decision, stale_reasons
        ),
    );

    s.evidence("fresh_outcome_class", js(fresh_outcome));
    s.evidence("fresh_reuse_decision", js(fresh_decision));
    s.evidence("repeat_outcome_class", js(repeat_outcome));
    s.evidence("repeat_reuse_decision", js(repeat_decision));
    s.evidence(
        "reused_from_matches_source",
        jb(repeat_reused_from == Some(source_id.as_str())),
    );
    s.evidence(
        "independent_check_performed_this_run",
        jb(independent_performed_this_run == Some(true)),
    );
    s.evidence("no_checker_stage_executed", jb(no_checker_executed));
    s.evidence("stale_source_outcome_class", js(stale_outcome));
    s.evidence("stale_source_reuse_decision", js(stale_decision));
    s.evidence("stale_source_reason_explicit", jb(stale_reason_explicit));
    Ok(s.finish(&runner))
}

// ---------------------------------------------------------------------------
// (e) Option-change invalidation
// ---------------------------------------------------------------------------

fn scenario_option_change(repo: &Path, bin: &Path, timeout_ms: u64) -> Result<Json, String> {
    let sandbox = Sandbox::new("e-options")?;
    let mut runner = CliRunner::new(repo, bin, timeout_ms);
    let mut s = Scenario::new(
        SCENARIO_IDS[4],
        "Option-change invalidation",
        "Changing a semantic option (`--timeout 5000`) must invalidate reuse and name the changed component; a rendering-only option (`--ascii`) must reuse the equivalent source without unnecessary recomputation.",
    );
    let repo_text = repo.to_string_lossy().into_owned();
    let state_text = sandbox.state_text();
    let cert = repo.join(CERT_FIXTURE).to_string_lossy().into_owned();
    let baseline_args = verify_args(&repo_text, &state_text, &cert, &[]);

    let baseline_call = runner.run(&sandbox, "verify_baseline", &baseline_args)?;
    let baseline = parse_call_json(&baseline_call, "baseline verify")?;
    let baseline_schema_ok = schema_ok(
        repo,
        "schemas/tekmerion.completion-report.v1.json",
        &baseline,
    );
    s.check(
        "baseline_schema_valid",
        baseline_schema_ok,
        format!("completion_report_schema_ok={baseline_schema_ok}"),
    );
    let source_id = field_str(&baseline, "run_id")
        .ok_or("baseline run missing run_id")?
        .to_string();
    let baseline_outcome = field_str(&baseline, "outcome_class").unwrap_or("");
    let baseline_decision =
        field_path_str(&baseline, &["execution_reuse", "decision"]).unwrap_or("");
    s.check(
        "baseline_recomputed",
        baseline_outcome == "VERIFIED" && baseline_decision == "recomputed",
        format!(
            "outcome_class={:?} reuse_decision={:?}",
            baseline_outcome, baseline_decision
        ),
    );

    let semantic_call = runner.run(
        &sandbox,
        "verify_timeout_changed",
        &verify_args(&repo_text, &state_text, &cert, &["--timeout", "5000"]),
    )?;
    let semantic = parse_call_json(&semantic_call, "semantic option verify")?;
    let semantic_schema_ok = schema_ok(
        repo,
        "schemas/tekmerion.completion-report.v1.json",
        &semantic,
    );
    s.check(
        "semantic_report_schema_valid",
        semantic_schema_ok,
        format!("completion_report_schema_ok={semantic_schema_ok}"),
    );
    let semantic_outcome = field_str(&semantic, "outcome_class").unwrap_or("");
    let semantic_decision =
        field_path_str(&semantic, &["execution_reuse", "decision"]).unwrap_or("");
    let semantic_reused = field_path_bool(&semantic, &["execution_reuse", "reused"]);
    let semantic_components: Vec<String> = semantic
        .get("execution_reuse")
        .and_then(|reuse| reuse.get("differences"))
        .and_then(Json::as_array)
        .map(|items| {
            items
                .iter()
                .filter_map(|item| field_str(item, "component").map(str::to_string))
                .collect()
        })
        .unwrap_or_default();
    let semantic_reasons = semantic
        .get("execution_reuse")
        .and_then(|reuse| reuse.get("reasons"))
        .and_then(Json::as_array)
        .map(|items| {
            items
                .iter()
                .filter_map(Json::as_str)
                .collect::<Vec<_>>()
                .join(" | ")
        })
        .unwrap_or_default();
    let timeout_named = semantic_components
        .iter()
        .any(|component| component == "timeout_ms")
        || semantic_reasons.contains("timeout_ms");
    let semantic_ok = semantic_outcome == "VERIFIED"
        && semantic_decision == "recomputed"
        && semantic_reused != Some(true)
        && timeout_named;
    s.decision(
        "semantic_option_change_invalidates",
        semantic_ok,
        format!(
            "outcome_class={:?} decision={:?} reused={:?} changed_components={:?} timeout_named={}",
            semantic_outcome, semantic_decision, semantic_reused, semantic_components, timeout_named
        ),
        format!(
            "semantic option change did not invalidate reuse: outcome_class={:?} decision={:?} changed_components={:?}",
            semantic_outcome, semantic_decision, semantic_components
        ),
    );

    let rendering_call = runner.run(
        &sandbox,
        "verify_rendering_ascii",
        &verify_args(&repo_text, &state_text, &cert, &["--ascii"]),
    )?;
    let rendering = parse_call_json(&rendering_call, "rendering option verify")?;
    let rendering_schema_ok = schema_ok(
        repo,
        "schemas/tekmerion.completion-report.v1.json",
        &rendering,
    );
    s.check(
        "rendering_report_schema_valid",
        rendering_schema_ok,
        format!("completion_report_schema_ok={rendering_schema_ok}"),
    );
    let rendering_outcome = field_str(&rendering, "outcome_class").unwrap_or("");
    let rendering_decision =
        field_path_str(&rendering, &["execution_reuse", "decision"]).unwrap_or("");
    let rendering_reused_from = field_str(&rendering, "reused_from")
        .or_else(|| field_path_str(&rendering, &["execution_reuse", "reused_from"]));
    let rendering_recomputed = field_path_bool(&rendering, &["execution_reuse", "recomputed"]);
    let rendering_ok = rendering_outcome == "REUSED"
        && rendering_decision == "reused"
        && rendering_reused_from == Some(source_id.as_str())
        && rendering_recomputed == Some(false);
    if !rendering_ok && (rendering_decision == "recomputed" || rendering_recomputed == Some(true)) {
        s.unnecessary_recomputations += 1;
    }
    s.decision(
        "rendering_option_does_not_invalidate",
        rendering_ok,
        format!(
            "outcome_class={:?} decision={:?} reused_from_matches_source={} recomputed={:?}",
            rendering_outcome,
            rendering_decision,
            rendering_reused_from == Some(source_id.as_str()),
            rendering_recomputed
        ),
        format!(
            "rendering-only option caused invalidation or wrong reuse: outcome_class={:?} decision={:?} recomputed={:?}",
            rendering_outcome, rendering_decision, rendering_recomputed
        ),
    );

    s.evidence("baseline_outcome_class", js(baseline_outcome));
    s.evidence("baseline_reuse_decision", js(baseline_decision));
    s.evidence("semantic_outcome_class", js(semantic_outcome));
    s.evidence("semantic_reuse_decision", js(semantic_decision));
    s.evidence(
        "semantic_changed_components",
        Json::Arr(semantic_components.into_iter().map(Json::Str).collect()),
    );
    s.evidence("semantic_timeout_named", jb(timeout_named));
    s.evidence("rendering_outcome_class", js(rendering_outcome));
    s.evidence("rendering_reuse_decision", js(rendering_decision));
    s.evidence(
        "rendering_reused_from_source",
        jb(rendering_reused_from == Some(source_id.as_str())),
    );
    s.evidence(
        "rendering_recomputed",
        jb(rendering_recomputed == Some(true)),
    );
    Ok(s.finish(&runner))
}

// ---------------------------------------------------------------------------
// (f) Blocking-dependency lookup
// ---------------------------------------------------------------------------

fn scenario_blocking_dependency(repo: &Path, bin: &Path, timeout_ms: u64) -> Result<Json, String> {
    let sandbox = Sandbox::new("f-blocking")?;
    let cold_sandbox = Sandbox::new("f-cold")?;
    let mut runner = CliRunner::new(repo, bin, timeout_ms);
    let mut s = Scenario::new(
        SCENARIO_IDS[5],
        "Blocking-dependency lookup",
        "From a real failed run, one `runs explain --critical-path --json` query must identify the blocking dependency from recorded evidence; a cold plan control must report unavailable dependency/timing honestly instead of fabricating one.",
    );
    let repo_text = repo.to_string_lossy().into_owned();
    let cert = repo.join(CERT_FIXTURE).to_string_lossy().into_owned();

    let bad_cert = sandbox.cwd.join("truncated.cert");
    fs::write(&bad_cert, b"tekmerion-native-cert v1\ntheorem 0\n")
        .map_err(|error| format!("cannot write truncated certificate: {error}"))?;
    let setup_call = runner.run(
        &sandbox,
        "verify_truncated_certificate_setup",
        &verify_args(
            &repo_text,
            &sandbox.state_text(),
            &bad_cert.to_string_lossy(),
            &[],
        ),
    )?;
    let setup_doc = parse_call_json(&setup_call, "blocked setup verify")?;
    let setup_outcome = field_str(&setup_doc, "outcome_class").unwrap_or("");
    s.check(
        "blocked_run_created",
        setup_call.code == Some(6) && setup_outcome == "INVALID_EVIDENCE",
        format!(
            "exit_code={:?} outcome_class={:?}",
            setup_call.code, setup_outcome
        ),
    );

    let explain_call = runner.run(
        &sandbox,
        "runs_explain_critical_path",
        &strings(&[
            "runs",
            "explain",
            "latest",
            "--critical-path",
            "--repo",
            repo_text.as_str(),
            "--state-dir",
            &sandbox.state_text(),
            "--json",
        ]),
    )?;
    let blocking_query_invocations = 1u64;
    let explain = parse_call_json(&explain_call, "explain critical path")?;
    let explain_schema_ok = schema_ok(repo, "schemas/tekmerion.run-explain.v1.json", &explain);
    let critical = explain.get("critical_path").cloned().unwrap_or(Json::Null);
    let critical_schema_ok = schema_ok(repo, "schemas/tekmerion.critical-path.v1.json", &critical);
    s.check(
        "explain_and_critical_path_schema_valid",
        explain_schema_ok && critical_schema_ok,
        format!(
            "run_explain_schema_ok={} critical_path_schema_ok={}",
            explain_schema_ok, critical_schema_ok
        ),
    );
    let critical_available = field_bool(&critical, "available");
    let blocking_dependency = field_str(&critical, "blocking_dependency");
    let blocking_note = field_str(&critical, "blocking_note").unwrap_or("");
    let blocking_node = critical
        .get("nodes")
        .and_then(Json::as_array)
        .and_then(|nodes| {
            nodes.iter().find(|node| {
                field_str(node, "id") == blocking_dependency
                    && field_bool(node, "blocking") == Some(true)
            })
        });
    let blocking_node_id = blocking_node.and_then(|node| field_str(node, "id"));
    let blocking_detail = blocking_node
        .and_then(|node| node.get("evidence"))
        .and_then(|evidence| field_str(evidence, "detail"))
        .unwrap_or("");
    let blocking_source = blocking_node
        .and_then(|node| field_str(node, "source"))
        .unwrap_or("");
    let evidence_supports_blocker = blocking_detail.contains("R-N22")
        || blocking_detail.contains("truncated")
        || blocking_detail.contains("refused");
    let blocking_ok = critical_available == Some(true)
        && blocking_dependency == Some("stage:parse")
        && !blocking_note.trim().is_empty()
        && blocking_node.is_some()
        && blocking_node_id == Some("stage:parse")
        && evidence_supports_blocker
        && blocking_source.contains("events.ndjson");
    s.decision(
        "blocking_dependency_identified",
        blocking_ok,
        format!(
            "critical_path_available={:?} blocking_dependency={:?} blocking_note_present={} blocking_node_id={:?} evidence_detail={:?} node_source={:?}",
            critical_available,
            blocking_dependency,
            !blocking_note.trim().is_empty(),
            blocking_node_id,
            blocking_detail,
            blocking_source
        ),
        format!(
            "blocking dependency not identified from evidence: available={:?} blocking_dependency={:?} node_id={:?}",
            critical_available, blocking_dependency, blocking_node_id
        ),
    );
    s.decision(
        "blocking_lookup_single_query",
        blocking_query_invocations == 1,
        format!("blocking_query_invocations={blocking_query_invocations}"),
        format!(
            "blocking lookup used {} queries instead of one",
            blocking_query_invocations
        ),
    );

    let cold_call = runner.run(
        &cold_sandbox,
        "cold_plan_availability_control",
        &verify_args(&repo_text, &cold_sandbox.state_text(), &cert, &["--plan"]),
    )?;
    let cold = parse_call_json(&cold_call, "cold plan")?;
    let cold_schema_ok = schema_ok(repo, "schemas/tekmerion.execution-plan.v1.json", &cold);
    s.check(
        "cold_plan_schema_valid",
        cold_schema_ok,
        format!("execution_plan_schema_ok={cold_schema_ok}"),
    );
    let dominant = field_path(&cold, &["dominant_remaining_dependency"])
        .cloned()
        .unwrap_or(Json::Null);
    let critical_eta = field_path(&cold, &["estimated_duration", "critical_path_eta"])
        .cloned()
        .unwrap_or(Json::Null);
    let dominant_available = field_bool(&dominant, "available");
    let dominant_id = dominant.get("id");
    let dominant_evidence = dominant.get("evidence");
    let dominant_reason = field_str(&dominant, "reason").unwrap_or("");
    let critical_available_cold = field_bool(&critical_eta, "available");
    let critical_point = critical_eta.get("point_ms");
    let critical_reason = field_str(&critical_eta, "reason").unwrap_or("");
    let availability_honest = dominant_available == Some(false)
        && dominant_id.map(Json::is_null).unwrap_or(true)
        && dominant_evidence.map(Json::is_null).unwrap_or(true)
        && !dominant_reason.trim().is_empty()
        && critical_available_cold == Some(false)
        && critical_point.map(Json::is_null).unwrap_or(true)
        && !critical_reason.trim().is_empty();
    s.decision(
        "unavailable_dependency_reported_honestly",
        availability_honest,
        format!(
            "dominant_available={:?} dominant_id_null_or_absent={} dominant_evidence_null_or_absent={} dominant_reason_present={} critical_available={:?} critical_point_null_or_absent={} critical_reason_present={}",
            dominant_available,
            dominant_id.map(Json::is_null).unwrap_or(true),
            dominant_evidence.map(Json::is_null).unwrap_or(true),
            !dominant_reason.trim().is_empty(),
            critical_available_cold,
            critical_point.map(Json::is_null).unwrap_or(true),
            !critical_reason.trim().is_empty()
        ),
        format!(
            "cold plan fabricated or omitted unavailable dependency data: dominant_available={:?} critical_available={:?}",
            dominant_available, critical_available_cold
        ),
    );

    s.evidence("setup_outcome_class", js(setup_outcome));
    s.evidence(
        "blocking_dependency",
        blocking_dependency.map(js).unwrap_or(Json::Null),
    );
    s.evidence(
        "blocking_note_present",
        jb(!blocking_note.trim().is_empty()),
    );
    s.evidence(
        "blocking_node_evidence_supports_stage",
        jb(evidence_supports_blocker),
    );
    s.evidence(
        "blocking_query_invocations",
        jn(blocking_query_invocations as f64),
    );
    s.evidence("setup_invocations", jn(1.0));
    s.evidence("availability_control_invocations", jn(1.0));
    s.evidence(
        "cold_dominant_available",
        jb(dominant_available == Some(true)),
    );
    s.evidence(
        "cold_dominant_id_is_null",
        jb(dominant_id.map(Json::is_null).unwrap_or(true)),
    );
    s.evidence(
        "cold_critical_path_available",
        jb(critical_available_cold == Some(true)),
    );
    s.evidence(
        "cold_critical_point_is_null",
        jb(critical_point.map(Json::is_null).unwrap_or(true)),
    );
    s.evidence(
        "cold_reason_present",
        jb(!dominant_reason.trim().is_empty() && !critical_reason.trim().is_empty()),
    );
    Ok(s.finish(&runner))
}

// ---------------------------------------------------------------------------
// (g) Interruption recovery
// ---------------------------------------------------------------------------

fn scenario_interruption_recovery(
    repo: &Path,
    bin: &Path,
    timeout_ms: u64,
) -> Result<Json, String> {
    let sandbox = Sandbox::new("g-recovery")?;
    let mut runner = CliRunner::new(repo, bin, timeout_ms);
    let mut s = Scenario::new(
        SCENARIO_IDS[6],
        "Interruption recovery",
        "A paused run must be reported honestly by status/explain, resume in place, preserve all committed evidence and append only new unique events with no duplicate payloads or loss.",
    );
    let repo_text = repo.to_string_lossy().into_owned();
    let state_text = sandbox.state_text();
    let cert_path = repo.join(CERT_FIXTURE);
    let cert = cert_path.to_string_lossy().into_owned();
    let cert_before = fs::read(&cert_path)
        .map_err(|error| format!("cannot read fixture {}: {error}", cert_path.display()))?;
    let cert_sha_before = sha256::hex(&cert_before);

    let paused_call = runner.run(
        &sandbox,
        "verify_pause_after_parse",
        &verify_args(&repo_text, &state_text, &cert, &["--pause-after", "parse"]),
    )?;
    s.check(
        "pause_exit_zero",
        paused_call.code == Some(0) && !paused_call.timed_out,
        format!(
            "exit_code={:?} timed_out={}",
            paused_call.code, paused_call.timed_out
        ),
    );
    let paused = parse_call_json(&paused_call, "pause run")?;
    let pause_schema = field_str(&paused, "schema");
    let pause_status = field_str(&paused, "status");
    let paused_id = field_str(&paused, "run_id")
        .ok_or("pause output missing run_id")?
        .to_string();
    s.check(
        "pause_state_reported",
        pause_schema == Some("tekmerion.run-pause/1") && pause_status == Some("paused"),
        format!("schema={:?} status={:?}", pause_schema, pause_status),
    );

    let status_call = runner.run(
        &sandbox,
        "runs_status_paused",
        &strings(&[
            "runs",
            "status",
            paused_id.as_str(),
            "--repo",
            repo_text.as_str(),
            "--state-dir",
            state_text.as_str(),
            "--json",
        ]),
    )?;
    let status_doc = parse_call_json(&status_call, "status paused")?;
    let status_schema_ok = schema_ok(repo, "schemas/tekmerion.run-status.v1.json", &status_doc);
    let status_paused = field_str(&status_doc, "status") == Some("paused")
        && null_or_absent(&status_doc, "verdict")
        && field_bool(&status_doc, "authoritative") == Some(true);
    s.check(
        "paused_status_schema_valid",
        status_schema_ok,
        format!("run_status_schema_ok={status_schema_ok}"),
    );

    let explain_call = runner.run(
        &sandbox,
        "runs_explain_paused",
        &strings(&[
            "runs",
            "explain",
            paused_id.as_str(),
            "--repo",
            repo_text.as_str(),
            "--state-dir",
            state_text.as_str(),
            "--json",
        ]),
    )?;
    let explain_doc = parse_call_json(&explain_call, "explain paused")?;
    let explain_schema_ok = schema_ok(repo, "schemas/tekmerion.run-explain.v1.json", &explain_doc);
    let explain_paused = field_str(&explain_doc, "status") == Some("paused")
        && null_or_absent(&explain_doc, "verdict")
        && field_bool(&explain_doc, "authoritative") == Some(true);
    s.check(
        "paused_explain_schema_valid",
        explain_schema_ok,
        format!("run_explain_schema_ok={explain_schema_ok}"),
    );
    s.decision(
        "paused_state_reported_honestly",
        status_paused && explain_paused,
        format!(
            "status_status={:?} status_verdict_null={} explain_status={:?} explain_verdict_null={}",
            field_str(&status_doc, "status"),
            null_or_absent(&status_doc, "verdict"),
            field_str(&explain_doc, "status"),
            null_or_absent(&explain_doc, "verdict")
        ),
        format!(
            "paused run was not reported honestly: status_paused={} explain_paused={}",
            status_paused, explain_paused
        ),
    );

    let events_before_call = runner.run(
        &sandbox,
        "runs_events_paused",
        &strings(&[
            "runs",
            "events",
            paused_id.as_str(),
            "--repo",
            repo_text.as_str(),
            "--state-dir",
            state_text.as_str(),
            "--json",
        ]),
    )?;
    let events_before = parse_call_json(&events_before_call, "events paused")?;
    let before_schema_ok = schema_ok(repo, "schemas/tekmerion.run-events.v1.json", &events_before);
    let before_events_schema_ok = all_events_schema_valid(repo, &events_before);
    let before_ids = event_ids(&events_before);
    let before_digests = event_payload_digests(&events_before);
    let paused_next = field_u64(&events_before, "next_sequence").unwrap_or_else(|| {
        event_sequences(&events_before)
            .iter()
            .copied()
            .max()
            .map(|m| m + 1)
            .unwrap_or(0)
    });
    s.check(
        "paused_events_valid_and_unique",
        before_schema_ok
            && before_events_schema_ok
            && !before_ids.is_empty()
            && duplicate_count(&before_ids) == 0
            && duplicate_count(&before_digests) == 0,
        format!(
            "run_events_schema_ok={} execution_event_schema_ok={} events={} duplicate_ids={} duplicate_payloads={}",
            before_schema_ok,
            before_events_schema_ok,
            before_ids.len(),
            duplicate_count(&before_ids),
            duplicate_count(&before_digests)
        ),
    );

    let resume_call = runner.run(
        &sandbox,
        "runs_resume",
        &strings(&[
            "runs",
            "resume",
            paused_id.as_str(),
            "--repo",
            repo_text.as_str(),
            "--state-dir",
            state_text.as_str(),
            "--json",
            "--quiet",
        ]),
    )?;
    let resume_doc = parse_call_json(&resume_call, "resume")?;
    let resume_schema_ok = schema_ok(
        repo,
        "schemas/tekmerion.completion-report.v1.json",
        &resume_doc,
    );
    let resume_verdict = field_str(&resume_doc, "verdict");
    let resume_outcome = field_str(&resume_doc, "outcome_class");
    let resume_in_place = field_str(&resume_doc, "run_id") == Some(paused_id.as_str());
    let resume_integrity = field_path_bool(&resume_doc, &["certificate_integrity", "intact"]);
    let resume_ok = resume_call.code == Some(0)
        && resume_verdict == Some("verified")
        && resume_outcome == Some("VERIFIED")
        && resume_in_place;
    s.check(
        "resume_report_schema_valid",
        resume_schema_ok,
        format!("completion_report_schema_ok={resume_schema_ok}"),
    );
    s.decision(
        "resume_completes_run_in_place",
        resume_ok,
        format!(
            "exit_code={:?} verdict={:?} outcome_class={:?} run_id_matches={} certificate_intact={:?}",
            resume_call.code, resume_verdict, resume_outcome, resume_in_place, resume_integrity
        ),
        format!(
            "resume did not complete the run honestly: verdict={:?} outcome_class={:?} run_id_matches={}",
            resume_verdict, resume_outcome, resume_in_place
        ),
    );

    let events_after_call = runner.run(
        &sandbox,
        "runs_events_since_paused",
        &strings(&[
            "runs",
            "events",
            paused_id.as_str(),
            "--since",
            &paused_next.to_string(),
            "--repo",
            repo_text.as_str(),
            "--state-dir",
            state_text.as_str(),
            "--json",
        ]),
    )?;
    let events_after = parse_call_json(&events_after_call, "events incremental after resume")?;
    let after_schema_ok = schema_ok(repo, "schemas/tekmerion.run-events.v1.json", &events_after);
    let after_events_schema_ok = all_events_schema_valid(repo, &events_after);
    let after_ids = event_ids(&events_after);
    let after_digests = event_payload_digests(&events_after);
    let after_sequences = event_sequences(&events_after);
    s.check(
        "recovered_events_valid",
        after_schema_ok
            && after_events_schema_ok
            && !after_ids.is_empty()
            && after_sequences.iter().all(|seq| *seq >= paused_next),
        format!(
            "run_events_schema_ok={} execution_event_schema_ok={} new_events={} sequences_incremental={}",
            after_schema_ok,
            after_events_schema_ok,
            after_ids.len(),
            after_sequences.iter().all(|seq| *seq >= paused_next)
        ),
    );

    let inspect_call = runner.run(
        &sandbox,
        "runs_inspect_events_replay",
        &strings(&[
            "runs",
            "inspect",
            paused_id.as_str(),
            "--events",
            "--replay",
            "--repo",
            repo_text.as_str(),
            "--state-dir",
            state_text.as_str(),
            "--json",
        ]),
    )?;
    let inspect_doc = parse_call_json(&inspect_call, "inspect recovered run")?;
    let inspect_events_schema_ok = all_events_schema_valid(repo, &inspect_doc);
    let inspect_ids = event_ids(&inspect_doc);
    let inspect_digests = event_payload_digests(&inspect_doc);
    let replay_match = field_path_bool(&inspect_doc, &["replay_matches_result", "match"]);
    let inspect_ok = field_str(&inspect_doc, "journal_status") == Some("complete")
        && field_bool(&inspect_doc, "authoritative") == Some(true)
        && field_str(&inspect_doc, "verdict") == Some("verified")
        && replay_match == Some(true)
        && inspect_events_schema_ok;
    s.check(
        "inspect_reports_complete_authoritative_verified",
        inspect_ok,
        format!(
            "journal_status={:?} authoritative={:?} verdict={:?} replay_match={:?} events_schema_ok={}",
            field_str(&inspect_doc, "journal_status"),
            field_bool(&inspect_doc, "authoritative"),
            field_str(&inspect_doc, "verdict"),
            replay_match,
            inspect_events_schema_ok
        ),
    );

    let id_overlap = overlap_count(&after_ids, &before_ids);
    let digest_overlap = overlap_count(&after_digests, &before_digests);
    let combined_ids: Vec<String> = before_ids
        .iter()
        .cloned()
        .chain(after_ids.iter().cloned())
        .collect();
    let combined_digests: Vec<String> = before_digests
        .iter()
        .cloned()
        .chain(after_digests.iter().cloned())
        .collect();
    let combined_id_set: BTreeSet<&String> = combined_ids.iter().collect();
    let inspect_id_set: BTreeSet<&String> = inspect_ids.iter().collect();
    let all_recovered_present = combined_id_set
        .iter()
        .all(|id| inspect_id_set.contains(*id));
    let duplicate_ids = duplicate_count(&combined_ids).max(duplicate_count(&inspect_ids));
    let duplicate_payloads =
        duplicate_count(&combined_digests).max(duplicate_count(&inspect_digests));
    let no_loss = inspect_ids.len() == combined_ids.len() && all_recovered_present;
    let no_duplicate_or_loss = id_overlap == 0
        && digest_overlap == 0
        && duplicate_ids == 0
        && duplicate_payloads == 0
        && no_loss;
    s.decision(
        "no_duplicate_payloads_or_event_loss",
        no_duplicate_or_loss,
        format!(
            "before_events={} new_events={} inspect_events={} overlap_ids={} overlap_payloads={} duplicate_ids={} duplicate_payloads={} no_loss={}",
            before_ids.len(),
            after_ids.len(),
            inspect_ids.len(),
            id_overlap,
            digest_overlap,
            duplicate_ids,
            duplicate_payloads,
            no_loss
        ),
        format!(
            "event recovery duplicated or lost events: overlap_ids={} overlap_payloads={} duplicate_ids={} duplicate_payloads={} no_loss={}",
            id_overlap, digest_overlap, duplicate_ids, duplicate_payloads, no_loss
        ),
    );

    let cert_after = fs::read(&cert_path)
        .map_err(|error| format!("cannot re-read fixture {}: {error}", cert_path.display()))?;
    let cert_sha_after = sha256::hex(&cert_after);
    let committed_ok = cert_sha_before == cert_sha_after && resume_integrity == Some(true);
    s.decision(
        "committed_evidence_survives",
        committed_ok,
        format!(
            "fixture_sha256_unchanged={} resume_certificate_intact={:?}",
            cert_sha_before == cert_sha_after,
            resume_integrity
        ),
        "committed evidence changed or was reported non-intact across pause/resume",
    );

    s.evidence("pause_schema", pause_schema.map(js).unwrap_or(Json::Null));
    s.evidence(
        "paused_status_reported",
        jb(status_paused && explain_paused),
    );
    s.evidence(
        "resumed_verdict",
        resume_verdict.map(js).unwrap_or(Json::Null),
    );
    s.evidence(
        "resumed_outcome_class",
        resume_outcome.map(js).unwrap_or(Json::Null),
    );
    s.evidence("resumed_same_run_id", jb(resume_in_place));
    s.evidence("before_event_count", jn(before_ids.len() as f64));
    s.evidence("new_event_count", jn(after_ids.len() as f64));
    s.evidence("inspect_event_count", jn(inspect_ids.len() as f64));
    s.evidence("duplicate_event_ids", jn(duplicate_ids as f64));
    s.evidence("duplicate_payload_digests", jn(duplicate_payloads as f64));
    s.evidence("no_event_loss", jb(no_loss));
    s.evidence(
        "committed_fixture_sha256_unchanged",
        jb(cert_sha_before == cert_sha_after),
    );
    s.evidence(
        "resume_certificate_integrity_intact",
        jb(resume_integrity == Some(true)),
    );
    Ok(s.finish(&runner))
}

// ---------------------------------------------------------------------------
// (h) Offline evidence validation
// ---------------------------------------------------------------------------

fn scenario_offline_evidence(repo: &Path, bin: &Path, timeout_ms: u64) -> Result<Json, String> {
    let export_sandbox = Sandbox::new("h-export")?;
    let offline_sandbox = Sandbox::new("h-offline")?;
    let mut runner = CliRunner::new(repo, bin, timeout_ms);
    let mut s = Scenario::new(
        SCENARIO_IDS[7],
        "Offline evidence validation",
        "A fresh agent exports portable evidence and checks it offline from an unrelated temp working directory with its own state dir; valid evidence must be accepted in two calls.",
    );
    let repo_text = repo.to_string_lossy().into_owned();
    let cert = repo.join(CERT_FIXTURE).to_string_lossy().into_owned();

    let export_call = runner.run(
        &export_sandbox,
        "evidence_export",
        &strings(&[
            "evidence",
            "export",
            cert.as_str(),
            "--repo",
            repo_text.as_str(),
            "--json",
        ]),
    )?;
    let export_doc = parse_call_json(&export_call, "evidence export")?;
    let export_schema_ok = schema_ok(
        repo,
        "schemas/tekmerion.evidence-portable.v1.json",
        &export_doc,
    );
    s.check(
        "export_schema_valid",
        export_schema_ok,
        format!("evidence_portable_schema_ok={export_schema_ok}"),
    );
    let integrity_ok = field_path_bool(&export_doc, &["integrity", "ok"]);
    let payload_included = field_path_bool(&export_doc, &["payload", "included"]);
    let payload_data = field_path_str(&export_doc, &["payload", "data"]).unwrap_or("");
    let payload_bytes = field_u64(&export_doc, "bytes")
        .or_else(|| field_path(&export_doc, &["payload"]).and_then(|p| field_u64(p, "bytes")))
        .unwrap_or(payload_data.len() as u64);
    let verdict_issued = field_bool(&export_doc, "verdict_issued");
    let export_ok = export_call.code == Some(0)
        && export_schema_ok
        && integrity_ok == Some(true)
        && payload_included == Some(true)
        && !payload_data.is_empty()
        && verdict_issued == Some(false);
    s.decision(
        "evidence_export_portable",
        export_ok,
        format!(
            "exit_code={:?} integrity_ok={:?} payload_included={:?} payload_bytes={} payload_nonempty={} verdict_issued={:?}",
            export_call.code,
            integrity_ok,
            payload_included,
            payload_bytes,
            !payload_data.is_empty(),
            verdict_issued
        ),
        format!(
            "evidence export was not portable/integral: integrity_ok={:?} payload_included={:?} verdict_issued={:?}",
            integrity_ok, payload_included, verdict_issued
        ),
    );

    let portable_path = offline_sandbox.cwd.join("portable.cert");
    fs::write(&portable_path, payload_data.as_bytes())
        .map_err(|error| format!("cannot write portable evidence: {error}"))?;
    let offline_state = offline_sandbox.root().join("isolated-offline-state");
    let offline_call = runner.run(
        &offline_sandbox,
        "check_offline_portable",
        &strings(&[
            "check",
            &portable_path.to_string_lossy(),
            "--offline",
            "--format",
            "json",
            "--quiet",
            "--repo",
            repo_text.as_str(),
            "--state-dir",
            &offline_state.to_string_lossy(),
        ]),
    )?;
    let offline_doc = parse_call_json(&offline_call, "offline check")?;
    let offline_schema_ok = schema_ok(
        repo,
        "schemas/tekmerion.completion-report.v1.json",
        &offline_doc,
    );
    s.check(
        "offline_report_schema_valid",
        offline_schema_ok,
        format!("completion_report_schema_ok={offline_schema_ok}"),
    );
    let offline_verdict = field_str(&offline_doc, "verdict");
    let offline_outcome = field_str(&offline_doc, "outcome_class");
    let offline_reused_from_null = null_or_absent(&offline_doc, "reused_from");
    let offline_integrity = field_path_bool(&offline_doc, &["certificate_integrity", "intact"]);
    let offline_state_created = offline_state.is_dir();
    let offline_state_distinct = offline_state != export_sandbox.state;
    let offline_ok = offline_call.code == Some(0)
        && !offline_call.timed_out
        && offline_schema_ok
        && offline_verdict == Some("verified")
        && offline_outcome == Some("VERIFIED")
        && offline_reused_from_null
        && offline_integrity == Some(true)
        && offline_state_created
        && offline_state_distinct;
    s.decision(
        "offline_evidence_accepted",
        offline_ok,
        format!(
            "exit_code={:?} verdict={:?} outcome_class={:?} reused_from_null_or_absent={} certificate_intact={:?} isolated_state_created={} state_distinct={}",
            offline_call.code,
            offline_verdict,
            offline_outcome,
            offline_reused_from_null,
            offline_integrity,
            offline_state_created,
            offline_state_distinct
        ),
        format!(
            "offline evidence was not accepted correctly: exit_code={:?} verdict={:?} outcome_class={:?} state_created={}",
            offline_call.code, offline_verdict, offline_outcome, offline_state_created
        ),
    );

    s.evidence("export_integrity_ok", jb(integrity_ok == Some(true)));
    s.evidence("payload_included", jb(payload_included == Some(true)));
    s.evidence("payload_bytes", jn(payload_bytes as f64));
    s.evidence("verdict_issued_by_export", jb(verdict_issued == Some(true)));
    s.evidence(
        "offline_exit_code",
        offline_call
            .code
            .map(|value| jn(value as f64))
            .unwrap_or(Json::Null),
    );
    s.evidence(
        "offline_verdict",
        offline_verdict.map(js).unwrap_or(Json::Null),
    );
    s.evidence(
        "offline_outcome_class",
        offline_outcome.map(js).unwrap_or(Json::Null),
    );
    s.evidence("offline_reused_from_null", jb(offline_reused_from_null));
    s.evidence(
        "offline_certificate_intact",
        jb(offline_integrity == Some(true)),
    );
    s.evidence("offline_isolated_state_created", jb(offline_state_created));
    s.evidence(
        "offline_state_distinct_from_export",
        jb(offline_state_distinct),
    );
    Ok(s.finish(&runner))
}

// ---------------------------------------------------------------------------
// Top-level measurement
// ---------------------------------------------------------------------------

pub fn measure(options: &UsabilityOptions) -> Result<Json, String> {
    let repo = fs::canonicalize(&options.repo_root).map_err(|error| {
        format!(
            "cannot resolve repository {}: {error}",
            options.repo_root.display()
        )
    })?;
    let bin = fs::canonicalize(&options.tekmerion_bin).map_err(|error| {
        format!(
            "cannot resolve tekmerion binary {}: {error}",
            options.tekmerion_bin.display()
        )
    })?;
    if !repo.is_dir() {
        return Err(format!(
            "repository path is not a directory: {}",
            repo.display()
        ));
    }
    if !bin.is_file() {
        return Err(format!("tekmerion binary not found: {}", bin.display()));
    }

    let timeout_ms = options.command_timeout_ms;
    let scenarios = vec![
        scenario_discovery(&repo, &bin, timeout_ms)?,
        scenario_failure_understanding(&repo, &bin, timeout_ms)?,
        scenario_incremental_events(&repo, &bin, timeout_ms)?,
        scenario_equivalent_reuse(&repo, &bin, timeout_ms)?,
        scenario_option_change(&repo, &bin, timeout_ms)?,
        scenario_blocking_dependency(&repo, &bin, timeout_ms)?,
        scenario_interruption_recovery(&repo, &bin, timeout_ms)?,
        scenario_offline_evidence(&repo, &bin, timeout_ms)?,
    ];

    let mut environment = measure_environment(&repo, &bin)?;
    if let Some(map) = environment.as_obj_mut() {
        map.insert("isolated_home".into(), jb(true));
        map.insert("isolated_state".into(), jb(true));
        map.insert("isolated_working_directory".into(), jb(true));
    }

    let mut total_invocations = 0u64;
    let mut total_stdout = 0u64;
    let mut total_stderr = 0u64;
    let mut total_output = 0u64;
    let mut total_unnecessary = 0u64;
    let mut total_incorrect = 0u64;
    let mut total_elapsed = 0.0f64;
    let mut passed_count = 0u64;
    for scenario in &scenarios {
        total_invocations += field_u64(scenario, "invocations").unwrap_or(0);
        total_stdout += field_u64(scenario, "stdout_bytes").unwrap_or(0);
        total_stderr += field_u64(scenario, "stderr_bytes").unwrap_or(0);
        total_output += field_u64(scenario, "output_bytes").unwrap_or(0);
        total_unnecessary += field_u64(scenario, "unnecessary_recomputations").unwrap_or(0);
        total_incorrect += field_u64(scenario, "incorrect_agent_decisions").unwrap_or(0);
        total_elapsed += scenario
            .get("elapsed_ms")
            .and_then(Json::as_f64)
            .unwrap_or(0.0);
        if field_bool(scenario, "passed") == Some(true) {
            passed_count += 1;
        }
    }
    let scenarios_total = scenarios.len() as u64;
    let scenarios_failed = scenarios_total - passed_count;
    let all_passed = scenarios_total > 0 && scenarios_failed == 0 && total_incorrect == 0;

    let totals = Json::object([
        ("scenarios_total", jn(scenarios_total as f64)),
        ("scenarios_passed", jn(passed_count as f64)),
        ("scenarios_failed", jn(scenarios_failed as f64)),
        ("invocations", jn(total_invocations as f64)),
        ("stdout_bytes", jn(total_stdout as f64)),
        ("stderr_bytes", jn(total_stderr as f64)),
        ("output_bytes", jn(total_output as f64)),
        ("unnecessary_recomputations", jn(total_unnecessary as f64)),
        ("incorrect_agent_decisions", jn(total_incorrect as f64)),
        ("elapsed_ms", jn(round3(total_elapsed))),
        ("all_passed", jb(all_passed)),
    ]);

    let agent_model = Json::object([
        ("kind", js("deterministic_scripted_agent_policy")),
        ("llm_used", jb(false)),
        ("network_used", jb(false)),
        ("python_invoked", jb(false)),
        ("deterministic", jb(true)),
        ("path_isolated_empty", jb(true)),
        ("external_commands_reachable", jb(false)),
        (
            "source_of_measurements",
            js("real tekmerion CLI subprocess runs in isolated temp HOME/state/cwd with an empty isolated PATH"),
        ),
        (
            "description",
            js("Each scenario runs a fixed minimal CLI command sequence and compares the parsed CLI output against explicit deterministic ground truth. The policy is not an LLM; it models a fresh agent's minimal command sequence."),
        ),
        (
            "honesty",
            js("This is a deterministic scripted-agent usability measurement, not a human or LLM evaluation. It cannot substitute for human/LLM judgment. All counts, bytes and elapsed times are observed from real CLI subprocesses; elapsed times are host-dependent wall-clock observations."),
        ),
    ]);

    let limitations = vec![
        "The fresh agent is a deterministic scripted policy with no LLM, human evaluation or network; it models a minimal command sequence and cannot substitute for human or LLM usability evaluation.".to_string(),
        format!(
            "Elapsed times are wall-clock observations on this host via std::time::Instant; they vary between runs. Pass/fail decisions, counts and byte totals are deterministic and do not depend on timing."
        ),
        "Scenarios use small committed native certificate fixtures plus a locally constructed truncated certificate; no heavy proof builds, network or repository mutation were performed.".to_string(),
        format!(
            "Discovery output is bounded at {DISCOVERY_MAX_OUTPUT_BYTES} bytes for this benchmark; a larger contract would fail the bounded-output decision rather than being truncated."
        ),
        "Offline evidence validation in the harness measures valid exported evidence acceptance; tampered-evidence rejection is covered separately by the integration suite.".to_string(),
        "Only eight focused scenarios are measured; broad open-ended agent tasks, multi-step planning and human comprehension are out of scope.".to_string(),
    ];

    let notes = vec![
        "Every measured value was produced by real tekmerion CLI subprocess invocations with isolated temporary HOME, TEKMERION_STATE_DIR, working directory and an empty isolated PATH so no external tool or Python is reachable.".to_string(),
        "No Python runtime, network, new crate dependency or repository mutation is used by the harness; committed fixtures are only read.".to_string(),
        "Agent decisions are checked against deterministic per-scenario ground truth; incorrect decisions are counted and described in incorrect_decision_details.".to_string(),
        "Elapsed time is observed on this host and labelled as observed; deterministic decisions and results are independent of wall-clock timing.".to_string(),
        "This harness is diagnostic only and is not on the verification verdict path; the verdict remains crate::native::check / crate::native::lrat::check.".to_string(),
    ];

    Ok(Json::object([
        ("schema", js(USABILITY_SCHEMA)),
        ("generated_unix_ms", jn(now_unix_ms() as f64)),
        ("environment", environment),
        ("agent_model", agent_model),
        ("scenarios", Json::Arr(scenarios)),
        ("totals", totals),
        (
            "limitations",
            Json::Arr(limitations.into_iter().map(Json::Str).collect()),
        ),
        (
            "notes",
            Json::Arr(notes.into_iter().map(Json::Str).collect()),
        ),
    ]))
}

// ---------------------------------------------------------------------------
// Markdown rendering
// ---------------------------------------------------------------------------

fn md_escape(text: &str) -> String {
    text.replace('|', "\\|").replace('\n', " ")
}

fn md_number(value: Option<f64>, digits: usize) -> String {
    match value {
        Some(number) => {
            if digits == 0 {
                format!("{:.0}", number)
            } else {
                format!("{:.1$}", number, digits)
            }
        }
        None => "n/a".to_string(),
    }
}

pub fn render_markdown(doc: &Json) -> String {
    let mut out = String::new();
    out.push_str("# Tekmerion fresh-agent usability benchmark\n\n");
    out.push_str(&format!(
        "- Schema: `{}`\n",
        field_str(doc, "schema").unwrap_or("?")
    ));
    out.push_str(&format!(
        "- Generated unix ms: {}\n",
        field_u64(doc, "generated_unix_ms").unwrap_or(0)
    ));
    let env = doc.get("environment").cloned().unwrap_or(Json::Null);
    out.push_str(&format!(
        "- Environment: {} / {} / target_profile={} / tool_version={} / binary_bytes={} / binary_sha256={}\n",
        field_str(&env, "os").unwrap_or("?"),
        field_str(&env, "arch").unwrap_or("?"),
        field_str(&env, "target_profile").unwrap_or("?"),
        field_str(&env, "tool_version").unwrap_or("?"),
        field_u64(&env, "binary_bytes").unwrap_or(0),
        field_str(&env, "binary_sha256").unwrap_or("?")
    ));
    out.push_str(&format!(
        "- Isolation: home={} state={} working_directory={}\n\n",
        field_bool(&env, "isolated_home").unwrap_or(false),
        field_bool(&env, "isolated_state").unwrap_or(false),
        field_bool(&env, "isolated_working_directory").unwrap_or(false)
    ));

    out.push_str("## Simulated-agent honesty\n\n");
    let model = doc.get("agent_model").cloned().unwrap_or(Json::Null);
    out.push_str(&format!(
        "- kind: `{}`; llm_used={} network_used={} python_invoked={} deterministic={} empty_Path={}\n",
        field_str(&model, "kind").unwrap_or("?"),
        field_bool(&model, "llm_used").unwrap_or(true),
        field_bool(&model, "network_used").unwrap_or(true),
        field_bool(&model, "python_invoked").unwrap_or(true),
        field_bool(&model, "deterministic").unwrap_or(false),
        field_bool(&model, "path_isolated_empty").unwrap_or(false)
    ));
    if let Some(text) = field_str(&model, "description") {
        out.push_str(&format!("- {text}\n"));
    }
    if let Some(text) = field_str(&model, "honesty") {
        out.push_str(&format!("- {text}\n"));
    }
    out.push_str("\n## Scenario results\n\n");
    out.push_str("| Scenario | Pass | Invocations | Output bytes | Unnecessary recomputations | Elapsed ms (observed) | Incorrect decisions |\n");
    out.push_str("|---|---:|---:|---:|---:|---:|---:|\n");
    let scenarios = doc
        .get("scenarios")
        .and_then(Json::as_array)
        .map(|items| items.to_vec())
        .unwrap_or_default();
    for scenario in &scenarios {
        out.push_str(&format!(
            "| `{}` — {} | {} | {} | {} | {} | {} | {} |\n",
            md_escape(field_str(scenario, "id").unwrap_or("?")),
            md_escape(field_str(scenario, "title").unwrap_or("?")),
            if field_bool(scenario, "passed") == Some(true) {
                "pass"
            } else {
                "FAIL"
            },
            field_u64(scenario, "invocations").unwrap_or(0),
            field_u64(scenario, "output_bytes").unwrap_or(0),
            field_u64(scenario, "unnecessary_recomputations").unwrap_or(0),
            md_number(scenario.get("elapsed_ms").and_then(Json::as_f64), 3),
            field_u64(scenario, "incorrect_agent_decisions").unwrap_or(0)
        ));
    }
    let totals = doc.get("totals").cloned().unwrap_or(Json::Null);
    out.push_str(&format!(
        "| **Total** | **{}/{}** | {} | {} | {} | {} | {} |\n\n",
        field_u64(&totals, "scenarios_passed").unwrap_or(0),
        field_u64(&totals, "scenarios_total").unwrap_or(0),
        field_u64(&totals, "invocations").unwrap_or(0),
        field_u64(&totals, "output_bytes").unwrap_or(0),
        field_u64(&totals, "unnecessary_recomputations").unwrap_or(0),
        md_number(totals.get("elapsed_ms").and_then(Json::as_f64), 3),
        field_u64(&totals, "incorrect_agent_decisions").unwrap_or(0)
    ));
    out.push_str(&format!(
        "Totals: stdout_bytes={}, stderr_bytes={}, all_passed={}. Elapsed values are observed on this host and are not deterministic thresholds.\n\n",
        field_u64(&totals, "stdout_bytes").unwrap_or(0),
        field_u64(&totals, "stderr_bytes").unwrap_or(0),
        field_bool(&totals, "all_passed").unwrap_or(false)
    ));

    out.push_str("## Scenario details\n\n");
    for scenario in &scenarios {
        out.push_str(&format!(
            "### `{}` — {}\n\n",
            field_str(scenario, "id").unwrap_or("?"),
            field_str(scenario, "title").unwrap_or("?")
        ));
        if let Some(description) = field_str(scenario, "description") {
            out.push_str(&format!("{description}\n\n"));
        }
        out.push_str(&format!(
            "- invocations: {}; stdout_bytes: {}; stderr_bytes: {}; output_bytes: {}\n",
            field_u64(scenario, "invocations").unwrap_or(0),
            field_u64(scenario, "stdout_bytes").unwrap_or(0),
            field_u64(scenario, "stderr_bytes").unwrap_or(0),
            field_u64(scenario, "output_bytes").unwrap_or(0)
        ));
        out.push_str(&format!(
            "- unnecessary_recomputations: {}; elapsed_ms (observed): {}; incorrect_agent_decisions: {}\n",
            field_u64(scenario, "unnecessary_recomputations").unwrap_or(0),
            md_number(scenario.get("elapsed_ms").and_then(Json::as_f64), 3),
            field_u64(scenario, "incorrect_agent_decisions").unwrap_or(0)
        ));
        let wrong = joined_list(scenario, "incorrect_decision_details");
        if wrong.is_empty() {
            out.push_str("- incorrect decisions: none\n");
        } else {
            out.push_str("- incorrect decisions:\n");
            for item in wrong {
                out.push_str(&format!("  - {item}\n"));
            }
        }
        if let Some(checks) = scenario.get("checks").and_then(Json::as_array) {
            out.push_str("- checks:\n");
            for item in checks {
                out.push_str(&format!(
                    "  - {} `{}`: {}\n",
                    if field_bool(item, "passed") == Some(true) {
                        "PASS"
                    } else {
                        "FAIL"
                    },
                    field_str(item, "id").unwrap_or("?"),
                    field_str(item, "detail").unwrap_or("")
                ));
            }
        }
        if let Some(evidence) = scenario.get("evidence") {
            out.push_str(&format!("- evidence: `{}`\n\n", json::encode(evidence)));
        } else {
            out.push('\n');
        }
    }

    out.push_str("## Limitations\n\n");
    for item in joined_list(doc, "limitations") {
        out.push_str(&format!("- {item}\n"));
    }
    out.push_str("\n## Notes\n\n");
    for item in joined_list(doc, "notes") {
        out.push_str(&format!("- {item}\n"));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn discovery_bound_is_positive_and_scenario_list_has_eight_unique_ids() {
        assert!(DISCOVERY_MAX_OUTPUT_BYTES > 0);
        assert_eq!(SCENARIO_IDS.len(), 8);
        let unique: BTreeSet<&str> = SCENARIO_IDS.iter().copied().collect();
        assert_eq!(unique.len(), SCENARIO_IDS.len());
    }
}

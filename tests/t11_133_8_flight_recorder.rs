//! T11.133.8 acceptance tests: mathematical flight recorder completion,
//! idempotent equivalent-request detection/reuse explanation, bounded async
//! run status/wait/events, and the honest critical-path tree. Native Rust only;
//! no Python invoked, no network.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use tekmerion::tools::json::{self, Json};
use tekmerion::tools::schema_validate;
use tekmerion::tools::sha256;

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
        "tekmerion-t11-133-8-{label}-{}-{}-{}",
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
    }
}

fn run(args: &[&str]) -> Output {
    run_env(args, &[])
}

fn parse_json(text: &str) -> Json {
    json::parse(text.trim().as_bytes())
        .unwrap_or_else(|error| panic!("expected JSON: {error}\n{text}"))
}

fn parse_lines(text: &str) -> Vec<Json> {
    text.lines()
        .filter(|line| !line.trim().is_empty())
        .map(parse_json)
        .collect()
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

fn verify_cert(state: &Path, extra: &[&str]) -> Output {
    let mut args = vec![
        "verify",
        "tests/fixtures/native/add_comm_8.cert",
        "--state-dir",
        state.to_str().unwrap(),
        "--json",
        "--quiet",
    ];
    args.extend_from_slice(extra);
    run(&args)
}

fn validate_journal(journal_path: &str) -> Vec<Json> {
    let text = fs::read_to_string(journal_path).unwrap_or_else(|error| {
        panic!("journal unreadable {journal_path}: {error}");
    });
    let mut events = Vec::new();
    for (index, line) in text
        .lines()
        .filter(|line| !line.trim().is_empty())
        .enumerate()
    {
        let value = parse_json(line);
        validate_schema("schemas/tekmerion.execution-event.v1.json", &value);
        assert_eq!(
            u64_field(&value, "sequence"),
            Some(index as u64),
            "event sequence must be contiguous from 0"
        );
        events.push(value);
    }
    events
}

fn run_dirs(state: &Path) -> Vec<PathBuf> {
    let dir = state.join("runs");
    let mut entries: Vec<PathBuf> = fs::read_dir(&dir)
        .map(|entries| {
            entries
                .filter_map(|entry| entry.ok().map(|entry| entry.path()))
                .filter(|path| path.is_dir())
                .collect()
        })
        .unwrap_or_default();
    entries.sort();
    entries
}

fn only_run_dir(state: &Path) -> PathBuf {
    let dirs = run_dirs(state);
    assert_eq!(dirs.len(), 1, "expected one run directory, got {dirs:?}");
    dirs[0].clone()
}

fn write_synthetic_run(state: &Path, run_id: &str, status: &str, pid: u32) -> PathBuf {
    let dir = state.join("runs").join(run_id);
    fs::create_dir_all(&dir).unwrap();
    let meta = Json::object([
        ("schema", Json::Str("tekmerion.run-meta/1".to_string())),
        ("run_id", Json::Str(run_id.to_string())),
        ("correlation_id", Json::Str(format!("corr-{run_id}"))),
        ("operation", Json::Str("verify".to_string())),
        ("target", Json::Str("synthetic.cert".to_string())),
        ("target_kind", Json::Str("certificate".to_string())),
        ("input_digest", Json::Null),
        ("spec_digest", Json::Str("0".repeat(64))),
        ("started_unix_ms", Json::Num(1.0)),
        ("updated_unix_ms", Json::Num(1.0)),
        ("status", Json::Str(status.to_string())),
        ("verdict", Json::Null),
        ("exit_code", Json::Null),
        ("pid", Json::Num(pid as f64)),
        ("tool_version", Json::Str("synthetic-test".to_string())),
        ("spec", Json::Null),
    ]);
    fs::write(dir.join("meta.json"), format!("{}\n", json::encode(&meta))).unwrap();
    fs::write(dir.join("events.ndjson"), "").unwrap();
    dir
}

fn write_claim_repo(repo: &Path, extra_role: bool) -> PathBuf {
    let evidence_dir = repo.join("evidence");
    fs::create_dir_all(&evidence_dir).unwrap();
    let evidence_path = evidence_dir.join("closed.json");
    let evidence = br#"{"task":"demo.THEOREM","status":"closed"}"#;
    fs::write(&evidence_path, evidence).unwrap();
    let sha = sha256::hex(evidence);
    let mut roles = vec![Json::object([
        ("role", Json::Str("closure".to_string())),
        ("kind", Json::Str("dependency_closure".to_string())),
        ("path", Json::Str("evidence/closed.json".to_string())),
        ("sha256", Json::Str(sha.clone())),
    ])];
    if extra_role {
        roles.push(Json::object([
            ("role", Json::Str("closure_extra".to_string())),
            ("kind", Json::Str("dependency_closure".to_string())),
            ("path", Json::Str("evidence/closed.json".to_string())),
            ("sha256", Json::Str(sha)),
        ]));
    }
    let claim = Json::object([
        ("schema", Json::Str("tekmerion.claim/1".to_string())),
        ("id", Json::Str("demo".to_string())),
        (
            "statement",
            Json::Str("synthetic claim for assumption fingerprinting".to_string()),
        ),
        (
            "target",
            Json::object([
                ("kind", Json::Str("theorem".to_string())),
                ("name", Json::Str("THEOREM".to_string())),
                ("task", Json::Str("demo.THEOREM".to_string())),
            ]),
        ),
        ("transition", Json::Str("checked".to_string())),
        ("chain", Json::Arr(Vec::new())),
        ("required", Json::Arr(roles)),
    ]);
    let claim_path = repo.join("claim.json");
    fs::write(&claim_path, format!("{}\n", json::encode(&claim))).unwrap();
    claim_path
}

fn write_bundle(dir: &Path, content: &[u8]) -> PathBuf {
    fs::create_dir_all(dir).unwrap();
    fs::write(dir.join("a.txt"), content).unwrap();
    let manifest = Json::object([
        (
            "schema",
            Json::Str("tekmerion.evidence-bundle/1".to_string()),
        ),
        ("task", Json::Str("demo.T".to_string())),
        (
            "files",
            Json::Arr(vec![Json::object([
                ("name", Json::Str("a.txt".to_string())),
                ("sha256", Json::Str(sha256::hex(content))),
                ("bytes", Json::Num(content.len() as f64)),
            ])]),
        ),
        (
            "verdict",
            Json::object([
                ("status", Json::Str("checked".to_string())),
                ("admitted", Json::Bool(false)),
            ]),
        ),
    ]);
    let manifest_path = dir.join("MANIFEST.json");
    fs::write(&manifest_path, format!("{}\n", json::encode(&manifest))).unwrap();
    manifest_path
}

fn execution_reuse(report: &Json) -> &Json {
    report
        .get("execution_reuse")
        .expect("completion report execution_reuse")
}

fn difference_components(reuse: &Json) -> Vec<String> {
    reuse
        .get("differences")
        .and_then(Json::as_array)
        .map(|items| {
            items
                .iter()
                .filter_map(|item| string_field(item, "component").map(str::to_string))
                .collect()
        })
        .unwrap_or_default()
}

fn reasons_text(reuse: &Json) -> String {
    reuse
        .get("reasons")
        .and_then(Json::as_array)
        .map(|items| {
            items
                .iter()
                .filter_map(Json::as_str)
                .collect::<Vec<_>>()
                .join(" | ")
        })
        .unwrap_or_default()
}

#[test]
fn t11_133_8_flight_recorder_commands_selectors_and_contract_composition() {
    let state = temp_dir("commands");
    let state_text = state.to_str().unwrap().to_string();

    let first = verify_cert(&state, &[]);
    assert_eq!(first.code, 0, "stderr: {}", first.stderr);
    let first_doc = parse_json(&first.stdout);
    validate_schema("schemas/tekmerion.completion-report.v1.json", &first_doc);
    validate_schema(
        "schemas/tekmerion.execution-reuse.v1.json",
        execution_reuse(&first_doc),
    );
    let run1 = string_field(&first_doc, "run_id").unwrap().to_string();
    assert_eq!(
        string_field(execution_reuse(&first_doc), "decision"),
        Some("recomputed")
    );
    assert_eq!(
        bool_field(execution_reuse(&first_doc), "reused"),
        Some(false)
    );
    let journal1 = first_doc
        .get("evidence_persistence")
        .and_then(|p| p.get("journal_path"))
        .and_then(Json::as_str)
        .unwrap();
    let events1 = validate_journal(journal1);
    assert!(events1
        .iter()
        .any(|event| string_field(event, "event") == Some("dependency.resolved")));
    assert!(events1
        .iter()
        .any(|event| string_field(event, "event") == Some("discovery")));
    assert!(events1
        .iter()
        .any(|event| string_field(event, "event") == Some("verdict")));
    for event in &events1 {
        assert!(event.get("resources").is_some());
        assert!(event
            .get("resources")
            .and_then(|r| r.get("source"))
            .and_then(Json::as_str)
            .is_some_and(|source| !source.is_empty()));
    }

    std::thread::sleep(Duration::from_millis(3));
    let second = verify_cert(&state, &[]);
    assert_eq!(second.code, 0, "stderr: {}", second.stderr);
    let second_doc = parse_json(&second.stdout);
    validate_schema("schemas/tekmerion.completion-report.v1.json", &second_doc);
    let reuse = execution_reuse(&second_doc);
    validate_schema("schemas/tekmerion.execution-reuse.v1.json", reuse);
    let run2 = string_field(&second_doc, "run_id").unwrap().to_string();
    assert_ne!(run1, run2);
    assert_eq!(string_field(reuse, "decision"), Some("reused"));
    assert_eq!(bool_field(reuse, "reused"), Some(true));
    assert_eq!(string_field(reuse, "source_run_id"), Some(run1.as_str()));
    assert!(reuse
        .get("execution_avoided_ms")
        .and_then(Json::as_f64)
        .is_some_and(|ms| ms >= 0.0));
    let matched_input = reuse
        .get("matched")
        .and_then(|m| m.get("input_digest"))
        .and_then(Json::as_str)
        .expect("matched input_digest");
    assert_eq!(matched_input.len(), 64);
    assert_eq!(
        reuse
            .get("checks")
            .and_then(|c| c.get("journal_sha256_match"))
            .and_then(Json::as_bool),
        Some(true)
    );
    let journal2 = second_doc
        .get("evidence_persistence")
        .and_then(|p| p.get("journal_path"))
        .and_then(Json::as_str)
        .unwrap();
    let events2 = validate_journal(journal2);
    assert_eq!(events2.len(), 4);
    assert!(events2
        .iter()
        .any(|event| string_field(event, "event") == Some("evidence.reused")));
    assert!(events2
        .iter()
        .any(|event| string_field(event, "event") == Some("verdict")));

    // Deterministic latest/previous selectors and fail-closed resolution.
    let list = run(&["runs", "list", "--state-dir", &state_text, "--json"]);
    assert_eq!(list.code, 0, "stderr: {}", list.stderr);
    assert_eq!(
        parse_json(&list.stdout)
            .get("runs")
            .and_then(Json::as_array)
            .map(|items| items.len()),
        Some(2)
    );
    let inspect_latest = run(&[
        "runs",
        "inspect",
        "latest",
        "--state-dir",
        &state_text,
        "--json",
    ]);
    assert_eq!(inspect_latest.code, 0, "stderr: {}", inspect_latest.stderr);
    let inspect_doc = parse_json(&inspect_latest.stdout);
    assert_eq!(
        string_field(&inspect_doc, "schema"),
        Some("tekmerion.run-inspect/1")
    );
    assert_eq!(
        inspect_doc
            .get("meta")
            .and_then(|m| m.get("run_id"))
            .and_then(Json::as_str),
        Some(run2.as_str())
    );
    let inspect_previous = run(&[
        "runs",
        "inspect",
        "previous",
        "--state-dir",
        &state_text,
        "--json",
    ]);
    assert_eq!(inspect_previous.code, 0);
    assert_eq!(
        parse_json(&inspect_previous.stdout)
            .get("meta")
            .and_then(|m| m.get("run_id"))
            .and_then(Json::as_str),
        Some(run1.as_str())
    );
    let compare = run(&[
        "runs",
        "compare",
        "previous",
        "latest",
        "--state-dir",
        &state_text,
        "--json",
    ]);
    assert_eq!(compare.code, 0, "stderr: {}", compare.stderr);
    let compare_doc = parse_json(&compare.stdout);
    assert_eq!(
        string_field(&compare_doc, "schema"),
        Some("tekmerion.run-compare/1")
    );
    assert_eq!(
        compare_doc
            .get("a")
            .and_then(|a| a.get("run_id"))
            .and_then(Json::as_str),
        Some(run1.as_str())
    );
    assert_eq!(
        compare_doc
            .get("b")
            .and_then(|b| b.get("run_id"))
            .and_then(Json::as_str),
        Some(run2.as_str())
    );

    // Ambiguous prefix fails closed with invalid-input (exit 2), never guesses.
    let ambiguous = run(&[
        "runs",
        "inspect",
        "run-",
        "--state-dir",
        &state_text,
        "--json",
    ]);
    assert_eq!(ambiguous.code, 2);
    let ambiguous_doc = parse_json(&ambiguous.stdout);
    assert_eq!(string_field(&ambiguous_doc, "code"), Some("invalid-input"));
    assert_eq!(
        ambiguous_doc
            .get("detail")
            .and_then(|d| string_field(d, "reason_code")),
        Some("ambiguous-prefix")
    );
    let missing = run(&[
        "runs",
        "status",
        "does-not-exist",
        "--state-dir",
        &state_text,
        "--json",
    ]);
    assert_eq!(missing.code, 3);
    assert_eq!(
        string_field(&parse_json(&missing.stdout), "code"),
        Some("not-found")
    );

    // status: durable state, explicit unavailable reasons and resume honesty.
    let status = run(&[
        "runs",
        "status",
        "latest",
        "--state-dir",
        &state_text,
        "--json",
    ]);
    assert_eq!(status.code, 0, "stderr: {}", status.stderr);
    let status_doc = parse_json(&status.stdout);
    validate_schema("schemas/tekmerion.run-status.v1.json", &status_doc);
    assert_eq!(string_field(&status_doc, "run_id"), Some(run2.as_str()));
    assert_eq!(string_field(&status_doc, "status"), Some("completed"));
    assert_eq!(string_field(&status_doc, "verdict"), Some("verified"));
    assert_eq!(bool_field(&status_doc, "result_present"), Some(true));
    assert!(string_field(&status_doc, "journal_sha256").is_some());
    assert!(status_doc
        .get("resume")
        .and_then(|r| r.get("partial_checkpoint"))
        .and_then(Json::as_str)
        .is_some_and(|note| note.contains("not supported")));
    assert!(status_doc
        .get("unavailable")
        .and_then(|u| u.get("process_alive"))
        .and_then(Json::as_str)
        .is_some());

    // --since composes with status (event view) and events (sequence/elapsed).
    let status_since = run(&[
        "runs",
        "status",
        "latest",
        "--since",
        "2",
        "--state-dir",
        &state_text,
        "--json",
    ]);
    assert_eq!(status_since.code, 0, "stderr: {}", status_since.stderr);
    let status_since_doc = parse_json(&status_since.stdout);
    validate_schema("schemas/tekmerion.run-status.v1.json", &status_since_doc);
    assert_eq!(
        u64_field(&status_since_doc, "filtered_event_count"),
        Some(2)
    );

    let events = run(&[
        "runs",
        "events",
        "latest",
        "--state-dir",
        &state_text,
        "--json",
    ]);
    assert_eq!(events.code, 0, "stderr: {}", events.stderr);
    let events_doc = parse_json(&events.stdout);
    validate_schema("schemas/tekmerion.run-events.v1.json", &events_doc);
    assert_eq!(u64_field(&events_doc, "event_count"), Some(4));
    assert_eq!(
        events_doc
            .get("events")
            .and_then(Json::as_array)
            .map(|items| items.len()),
        Some(4)
    );
    let events_since = run(&[
        "runs",
        "events",
        "latest",
        "--since",
        "2",
        "--state-dir",
        &state_text,
        "--json",
    ]);
    assert_eq!(events_since.code, 0, "stderr: {}", events_since.stderr);
    let events_since_doc = parse_json(&events_since.stdout);
    validate_schema("schemas/tekmerion.run-events.v1.json", &events_since_doc);
    assert_eq!(u64_field(&events_since_doc, "returned_count"), Some(2));
    for event in events_since_doc
        .get("events")
        .and_then(Json::as_array)
        .unwrap()
    {
        assert!(u64_field(event, "sequence").unwrap() >= 2);
    }
    let events_elapsed = run(&[
        "runs",
        "events",
        "latest",
        "--since",
        "1s",
        "--state-dir",
        &state_text,
        "--json",
    ]);
    assert_eq!(events_elapsed.code, 0, "stderr: {}", events_elapsed.stderr);
    let events_elapsed_doc = parse_json(&events_elapsed.stdout);
    validate_schema("schemas/tekmerion.run-events.v1.json", &events_elapsed_doc);
    assert_eq!(u64_field(&events_elapsed_doc, "returned_count"), Some(0));

    // events pagination and artifact-ref composition.
    let page1 = run(&[
        "runs",
        "events",
        "latest",
        "--limit",
        "2",
        "--state-dir",
        &state_text,
        "--json",
    ]);
    assert_eq!(page1.code, 0, "stderr: {}", page1.stderr);
    let page1_doc = parse_json(&page1.stdout);
    let pagination = page1_doc.get("pagination").expect("pagination");
    assert_eq!(u64_field(pagination, "returned"), Some(2));
    assert_eq!(u64_field(pagination, "total"), Some(4));
    let cursor = string_field(pagination, "next_cursor")
        .expect("next_cursor")
        .to_string();
    let page2 = run(&[
        "runs",
        "events",
        "latest",
        "--limit",
        "2",
        "--cursor",
        &cursor,
        "--state-dir",
        &state_text,
        "--json",
    ]);
    assert_eq!(page2.code, 0, "stderr: {}", page2.stderr);
    let page2_doc = parse_json(&page2.stdout);
    let seqs: Vec<u64> = page2_doc
        .get("events")
        .and_then(Json::as_array)
        .unwrap()
        .iter()
        .filter_map(|event| u64_field(event, "sequence"))
        .collect();
    assert_eq!(seqs, vec![2, 3]);

    let events_artifact = run(&[
        "runs",
        "events",
        "latest",
        "--artifact-ref",
        "--state-dir",
        &state_text,
        "--json",
    ]);
    assert_eq!(
        events_artifact.code, 0,
        "stderr: {}",
        events_artifact.stderr
    );
    let events_artifact_doc = parse_json(&events_artifact.stdout);
    validate_schema("schemas/tekmerion.run-events.v1.json", &events_artifact_doc);
    assert!(events_artifact_doc.get("events").is_none());
    let refs = events_artifact_doc
        .get("artifact_refs")
        .and_then(Json::as_array)
        .expect("artifact_refs");
    assert!(refs
        .iter()
        .any(|item| string_field(item, "kind") == Some("events")));

    // explain: phase timeline, obstructions, resources, verdict/guarantees,
    // next actions, reuse explanation and critical path.
    let explain = run(&[
        "runs",
        "explain",
        "latest",
        "--critical-path",
        "--state-dir",
        &state_text,
        "--json",
    ]);
    assert_eq!(explain.code, 0, "stderr: {}", explain.stderr);
    let explain_doc = parse_json(&explain.stdout);
    validate_schema("schemas/tekmerion.run-explain.v1.json", &explain_doc);
    assert_eq!(string_field(&explain_doc, "verdict"), Some("verified"));
    assert_eq!(
        explain_doc
            .get("phase_timeline")
            .and_then(|p| p.get("available"))
            .and_then(Json::as_bool),
        Some(true)
    );
    let phases = explain_doc
        .get("phase_timeline")
        .and_then(|p| p.get("phases"))
        .and_then(Json::as_array)
        .expect("phases");
    assert!(!phases.is_empty());
    assert_eq!(
        explain_doc
            .get("verdict_and_guarantees")
            .and_then(|v| v.get("execution_reuse"))
            .and_then(|r| r.get("decision"))
            .and_then(Json::as_str),
        Some("reused")
    );
    assert!(explain_doc
        .get("next_actions")
        .and_then(Json::as_array)
        .is_some_and(|items| !items.is_empty()));
    let critical = explain_doc.get("critical_path").expect("critical_path");
    validate_schema("schemas/tekmerion.critical-path.v1.json", critical);
    assert_eq!(bool_field(critical, "available"), Some(true));
    assert_eq!(critical.get("blocking_dependency"), Some(&Json::Null));
    let nodes = critical
        .get("nodes")
        .and_then(Json::as_array)
        .expect("nodes");
    assert!(nodes.len() >= 2);
    assert!(nodes.iter().any(|node| {
        string_field(node, "state") == Some("established")
            && string_field(node, "source").is_some_and(|source| !source.is_empty())
    }));

    // --summary / --fields / --max-output-bytes / --ndjson compose.
    let summary = run(&[
        "runs",
        "explain",
        "latest",
        "--summary",
        "--state-dir",
        &state_text,
        "--json",
    ]);
    assert_eq!(summary.code, 0, "stderr: {}", summary.stderr);
    assert!(summary.stdout.len() < explain.stdout.len());
    let summary_doc = parse_json(&summary.stdout);
    assert_eq!(
        string_field(&summary_doc, "schema"),
        Some("tekmerion.run-explain/1")
    );
    let fields = run(&[
        "runs",
        "explain",
        "latest",
        "--fields",
        "run_id,verdict",
        "--state-dir",
        &state_text,
        "--json",
    ]);
    assert_eq!(fields.code, 0, "stderr: {}", fields.stderr);
    let fields_doc = parse_json(&fields.stdout);
    assert_eq!(fields_doc.as_obj().unwrap().len(), 2);
    let bounded = run(&[
        "runs",
        "explain",
        "latest",
        "--max-output-bytes",
        "400",
        "--state-dir",
        &state_text,
        "--json",
    ]);
    assert_eq!(bounded.code, 0, "stderr: {}", bounded.stderr);
    assert!(bounded.stdout_bytes.len() <= 400);
    assert_eq!(
        string_field(&parse_json(&bounded.stdout), "schema"),
        Some("tekmerion.truncated-output/1")
    );
    let ndjson = run(&[
        "runs",
        "status",
        "latest",
        "--state-dir",
        &state_text,
        "--ndjson",
    ]);
    assert_eq!(ndjson.code, 0, "stderr: {}", ndjson.stderr);
    let ndjson_lines = parse_lines(&ndjson.stdout);
    assert_eq!(ndjson_lines.len(), 1);
    assert_eq!(
        string_field(&ndjson_lines[0], "schema"),
        Some("tekmerion.run-status/1")
    );
    let events_ndjson = run(&[
        "runs",
        "events",
        "latest",
        "--state-dir",
        &state_text,
        "--ndjson",
    ]);
    assert_eq!(events_ndjson.code, 0, "stderr: {}", events_ndjson.stderr);
    let event_lines = parse_lines(&events_ndjson.stdout);
    assert_eq!(event_lines.len(), 4);
    for line in &event_lines {
        validate_schema("schemas/tekmerion.execution-event.v1.json", line);
    }

    // wait on a completed run returns immediately with a structured outcome.
    let wait = run(&[
        "runs",
        "wait",
        "latest",
        "--timeout",
        "2s",
        "--state-dir",
        &state_text,
        "--json",
    ]);
    assert_eq!(wait.code, 0, "stderr: {}", wait.stderr);
    let wait_doc = parse_json(&wait.stdout);
    validate_schema("schemas/tekmerion.run-wait.v1.json", &wait_doc);
    assert_eq!(string_field(&wait_doc, "outcome"), Some("completed"));
    assert_eq!(bool_field(&wait_doc, "terminal"), Some(true));
    assert_eq!(bool_field(&wait_doc, "timed_out"), Some(false));

    // Unsupported single-document pagination and invalid arguments fail closed.
    let status_limit = run(&[
        "runs",
        "status",
        "latest",
        "--limit",
        "2",
        "--state-dir",
        &state_text,
        "--json",
    ]);
    assert_eq!(status_limit.code, 5);
    let wait_missing_timeout = run(&[
        "runs",
        "wait",
        "latest",
        "--state-dir",
        &state_text,
        "--json",
    ]);
    assert_eq!(wait_missing_timeout.code, 2);
    let wait_bad_timeout = run(&[
        "runs",
        "wait",
        "latest",
        "--timeout",
        "9999999s",
        "--state-dir",
        &state_text,
        "--json",
    ]);
    assert_eq!(wait_bad_timeout.code, 2);
    let events_bad_since = run(&[
        "runs",
        "events",
        "latest",
        "--since",
        "not-a-filter",
        "--state-dir",
        &state_text,
        "--json",
    ]);
    assert_eq!(events_bad_since.code, 2);

    // `previous` requires at least two runs: fails closed with not-found.
    let one_state = temp_dir("one-run");
    let one = verify_cert(&one_state, &[]);
    assert_eq!(one.code, 0);
    let one_text = one_state.to_str().unwrap().to_string();
    let previous_missing = run(&[
        "runs",
        "inspect",
        "previous",
        "--state-dir",
        &one_text,
        "--json",
    ]);
    assert_eq!(previous_missing.code, 3);
    assert_eq!(
        string_field(&parse_json(&previous_missing.stdout), "code"),
        Some("not-found")
    );

    let _ = fs::remove_dir_all(&state);
    let _ = fs::remove_dir_all(&one_state);
}

#[test]
fn t11_133_8_explain_and_critical_path_identify_blocker_and_degrade_honestly() {
    let state = temp_dir("blocked");
    let work = temp_dir("bad-cert");
    let bad_cert = work.join("truncated.cert");
    fs::write(&bad_cert, b"tekmerion-native-cert v1\ntheorem 0\n").unwrap();
    let verify = run(&[
        "verify",
        bad_cert.to_str().unwrap(),
        "--state-dir",
        state.to_str().unwrap(),
        "--json",
        "--quiet",
    ]);
    assert_eq!(verify.code, 6, "stderr: {}", verify.stderr);
    let report = parse_json(&verify.stdout);
    validate_schema("schemas/tekmerion.completion-report.v1.json", &report);
    assert_eq!(string_field(&report, "verdict"), Some("inconclusive"));
    assert_eq!(
        string_field(execution_reuse(&report), "decision"),
        Some("recomputed")
    );
    assert_eq!(
        report
            .get("certificate_integrity")
            .and_then(|c| c.get("intact"))
            .and_then(Json::as_bool),
        Some(false)
    );
    let state_text = state.to_str().unwrap().to_string();

    let events = run(&[
        "runs",
        "events",
        "latest",
        "--state-dir",
        &state_text,
        "--json",
    ]);
    assert_eq!(events.code, 0, "stderr: {}", events.stderr);
    let events_doc = parse_json(&events.stdout);
    validate_schema("schemas/tekmerion.run-events.v1.json", &events_doc);
    let event_items = events_doc.get("events").and_then(Json::as_array).unwrap();
    assert!(event_items
        .iter()
        .any(|event| string_field(event, "event") == Some("obstruction")));
    assert!(event_items.iter().any(|event| {
        string_field(event, "event") == Some("phase.completed")
            && event
                .get("metrics")
                .and_then(|m| m.get("stage"))
                .and_then(Json::as_str)
                == Some("parse")
    }));

    let explain = run(&[
        "runs",
        "explain",
        "latest",
        "--critical-path",
        "--state-dir",
        &state_text,
        "--json",
    ]);
    assert_eq!(explain.code, 0, "stderr: {}", explain.stderr);
    let explain_doc = parse_json(&explain.stdout);
    validate_schema("schemas/tekmerion.run-explain.v1.json", &explain_doc);
    assert_eq!(string_field(&explain_doc, "verdict"), Some("inconclusive"));
    assert_eq!(
        string_field(&explain_doc, "outcome_class"),
        Some("INVALID_EVIDENCE")
    );
    assert!(
        string_field(&explain_doc, "diagnostic_code").is_some_and(|code| code.starts_with("TKM-"))
    );
    assert_eq!(
        explain_doc
            .get("obstructions_and_diagnostics")
            .and_then(|o| o.get("events"))
            .and_then(Json::as_array)
            .map(|items| !items.is_empty()),
        Some(true)
    );
    assert!(explain_doc
        .get("next_actions")
        .and_then(Json::as_array)
        .is_some_and(|items| !items.is_empty()));
    assert!(explain_doc
        .get("unavailable")
        .and_then(|u| u.get("discoveries"))
        .and_then(Json::as_str)
        .is_some());

    let critical = explain_doc.get("critical_path").expect("critical_path");
    validate_schema("schemas/tekmerion.critical-path.v1.json", critical);
    assert_eq!(bool_field(critical, "available"), Some(true));
    assert_eq!(
        string_field(critical, "blocking_dependency"),
        Some("stage:parse")
    );
    let nodes = critical
        .get("nodes")
        .and_then(Json::as_array)
        .expect("nodes");
    let blocking_node = nodes
        .iter()
        .find(|node| string_field(node, "id") == Some("stage:parse"))
        .expect("parse stage node");
    assert_eq!(bool_field(blocking_node, "blocking"), Some(true));
    assert_eq!(string_field(blocking_node, "state"), Some("pending"));
    assert_eq!(
        string_field(blocking_node, "source"),
        Some("events.ndjson:phase.completed(stage)")
    );
    assert!(nodes.iter().any(|node| {
        string_field(node, "id") == Some("stage:read")
            && string_field(node, "state") == Some("established")
            && bool_field(node, "blocking") == Some(false)
    }));

    // Human Unicode tree marks the blocking dependency.
    let human = run_env(
        &[
            "runs",
            "explain",
            "latest",
            "--critical-path",
            "--state-dir",
            &state_text,
            "--format",
            "human",
        ],
        &[],
    );
    assert_eq!(human.code, 0, "stderr: {}", human.stderr);
    assert!(human.stdout.contains("critical path"));
    assert!(human.stdout.contains("[BLOCKING pending]"));
    assert!(human.stdout.contains("├") || human.stdout.contains("└"));
    assert!(human.stdout.contains("blocking dependency: stage:parse"));
    assert!(!human.stdout.contains('\u{1b}'));

    // ASCII fallback and reduced-motion/reproducible fallback.
    let ascii = run(&[
        "runs",
        "explain",
        "latest",
        "--critical-path",
        "--state-dir",
        &state_text,
        "--format",
        "human",
        "--ascii",
    ]);
    assert_eq!(ascii.code, 0, "stderr: {}", ascii.stderr);
    assert!(ascii.stdout.contains("|- ") || ascii.stdout.contains("`- "));
    assert!(!ascii.stdout.contains('├'));
    assert!(!ascii.stdout.contains('└'));
    assert!(!ascii.stdout.contains('│'));
    let reproducible = run(&[
        "runs",
        "explain",
        "latest",
        "--critical-path",
        "--state-dir",
        &state_text,
        "--format",
        "human",
        "--reproducible",
    ]);
    assert_eq!(reproducible.code, 0, "stderr: {}", reproducible.stderr);
    assert!(reproducible.stdout.contains("|- ") || reproducible.stdout.contains("`- "));
    assert!(!reproducible.stdout.contains('\u{1b}'));

    // Narrow terminal: tree lines are bounded to the detected width and no ANSI
    // escape sequences or terminal clears are emitted on a non-TTY.
    let narrow = run_env(
        &[
            "runs",
            "explain",
            "latest",
            "--critical-path",
            "--state-dir",
            &state_text,
            "--format",
            "human",
        ],
        &[("COLUMNS", "32"), ("NO_COLOR", "1")],
    );
    assert_eq!(narrow.code, 0, "stderr: {}", narrow.stderr);
    assert!(!narrow.stdout.contains('\u{1b}'));
    for line in narrow.stdout.lines() {
        if line.starts_with("critical path")
            || line.contains("[established]")
            || line.contains("[pending]")
            || line.contains("[BLOCKING")
            || line.trim_start().starts_with("blocking dependency:")
        {
            assert!(
                line.chars().count() <= 32,
                "narrow terminal line exceeded 32 chars: {line:?}"
            );
        }
    }

    // Unavailable critical path is reported honestly on a synthetic run with no
    // recorded dependency/stage/role data.
    let synthetic_state = temp_dir("synthetic");
    write_synthetic_run(&synthetic_state, "run-synthetic", "completed", 0);
    let synthetic_text = synthetic_state.to_str().unwrap().to_string();
    let syn_explain = run(&[
        "runs",
        "explain",
        "run-synthetic",
        "--critical-path",
        "--state-dir",
        &synthetic_text,
        "--json",
    ]);
    assert_eq!(syn_explain.code, 0, "stderr: {}", syn_explain.stderr);
    let syn_doc = parse_json(&syn_explain.stdout);
    validate_schema("schemas/tekmerion.run-explain.v1.json", &syn_doc);
    assert_eq!(
        syn_doc
            .get("phase_timeline")
            .and_then(|p| p.get("available"))
            .and_then(Json::as_bool),
        Some(false)
    );
    assert_eq!(syn_doc.get("verdict"), Some(&Json::Null));
    assert!(syn_doc
        .get("unavailable")
        .and_then(|u| u.get("verdict"))
        .and_then(Json::as_str)
        .is_some());
    let syn_critical = syn_doc.get("critical_path").expect("critical_path");
    validate_schema("schemas/tekmerion.critical-path.v1.json", syn_critical);
    assert_eq!(bool_field(syn_critical, "available"), Some(false));
    assert!(string_field(syn_critical, "reason")
        .is_some_and(|reason| reason.contains("no critical path is invented")));
    assert_eq!(syn_critical.get("blocking_dependency"), Some(&Json::Null));

    let syn_status = run(&[
        "runs",
        "status",
        "run-synthetic",
        "--critical-path",
        "--state-dir",
        &synthetic_text,
        "--json",
    ]);
    assert_eq!(syn_status.code, 0, "stderr: {}", syn_status.stderr);
    let syn_status_doc = parse_json(&syn_status.stdout);
    validate_schema("schemas/tekmerion.run-status.v1.json", &syn_status_doc);
    assert_eq!(bool_field(&syn_status_doc, "result_present"), Some(false));
    assert_eq!(
        syn_status_doc
            .get("critical_path")
            .and_then(|c| c.get("available"))
            .and_then(Json::as_bool),
        Some(false)
    );
    let syn_human = run(&[
        "runs",
        "explain",
        "run-synthetic",
        "--critical-path",
        "--state-dir",
        &synthetic_text,
        "--format",
        "human",
    ]);
    assert_eq!(syn_human.code, 0);
    assert!(syn_human.stdout.contains("unavailable"));

    let _ = fs::remove_dir_all(&state);
    let _ = fs::remove_dir_all(&work);
    let _ = fs::remove_dir_all(&synthetic_state);
}

#[test]
fn t11_133_8_idempotent_reuse_and_recompute_explanations() {
    // Equivalent verified request reuses evidence with an explicit explanation.
    let reuse_state = temp_dir("reuse");
    let first = verify_cert(&reuse_state, &[]);
    assert_eq!(first.code, 0, "stderr: {}", first.stderr);
    let first_doc = parse_json(&first.stdout);
    let source_id = string_field(&first_doc, "run_id").unwrap().to_string();
    let first_reuse = execution_reuse(&first_doc);
    assert_eq!(string_field(first_reuse, "decision"), Some("recomputed"));
    assert_eq!(bool_field(first_reuse, "reused"), Some(false));
    assert!(reasons_text(first_reuse).contains("no equivalent verified evidence"));
    let second = verify_cert(&reuse_state, &[]);
    assert_eq!(second.code, 0, "stderr: {}", second.stderr);
    let second_doc = parse_json(&second.stdout);
    validate_schema("schemas/tekmerion.completion-report.v1.json", &second_doc);
    let reuse = execution_reuse(&second_doc);
    validate_schema("schemas/tekmerion.execution-reuse.v1.json", reuse);
    assert_eq!(string_field(reuse, "decision"), Some("reused"));
    assert_eq!(bool_field(reuse, "reused"), Some(true));
    assert_eq!(
        string_field(reuse, "source_run_id"),
        Some(source_id.as_str())
    );
    assert!(string_field(reuse, "source_receipt_hash").is_some());
    assert!(string_field(reuse, "source_journal_sha256").is_some());
    assert_eq!(
        reuse
            .get("matched")
            .and_then(|m| m.get("target"))
            .and_then(Json::as_str),
        Some("tests/fixtures/native/add_comm_8.cert")
    );
    assert!(reuse
        .get("matched")
        .and_then(|m| m.get("spec"))
        .and_then(|s| s.get("assumptions"))
        .is_some());
    assert_eq!(
        reuse
            .get("checks")
            .and_then(|c| c.get("receipt_hash_valid"))
            .and_then(Json::as_bool),
        Some(true)
    );
    let second_id = string_field(&second_doc, "run_id").unwrap().to_string();
    let inspect = run(&[
        "runs",
        "inspect",
        &second_id,
        "--state-dir",
        reuse_state.to_str().unwrap(),
        "--json",
    ]);
    assert_eq!(inspect.code, 0);
    let inspect_doc = parse_json(&inspect.stdout);
    assert_eq!(
        inspect_doc
            .get("result")
            .and_then(|r| r.get("execution_reuse"))
            .and_then(|r| r.get("decision"))
            .and_then(Json::as_str),
        Some("reused")
    );

    // Explicit --recompute forces recomputation even when evidence exists.
    let forced = verify_cert(&reuse_state, &["--recompute"]);
    assert_eq!(forced.code, 0, "stderr: {}", forced.stderr);
    let forced_doc = parse_json(&forced.stdout);
    let forced_reuse = execution_reuse(&forced_doc);
    assert_eq!(string_field(forced_reuse, "decision"), Some("recomputed"));
    assert_eq!(bool_field(forced_reuse, "recompute_requested"), Some(true));
    assert!(reasons_text(forced_reuse).contains("recompute"));
    let forced_via_alias = verify_cert(&reuse_state, &["--force"]);
    assert_eq!(forced_via_alias.code, 0);
    assert_eq!(
        string_field(
            execution_reuse(&parse_json(&forced_via_alias.stdout)),
            "decision"
        ),
        Some("recomputed")
    );

    // Changed input forces recompute and names the differing component.
    let input_state = temp_dir("changed-input");
    let work = temp_dir("input-work");
    let cert_path = work.join("target.cert");
    fs::copy(
        repo_root().join("tests/fixtures/native/add_comm_8.cert"),
        &cert_path,
    )
    .unwrap();
    let cert_text = cert_path.to_str().unwrap().to_string();
    let input_state_text = input_state.to_str().unwrap().to_string();
    let before = run(&[
        "verify",
        &cert_text,
        "--state-dir",
        &input_state_text,
        "--json",
        "--quiet",
    ]);
    assert_eq!(before.code, 0, "stderr: {}", before.stderr);
    fs::copy(
        repo_root().join("tests/fixtures/native/sub_add_64.cert"),
        &cert_path,
    )
    .unwrap();
    let after = run(&[
        "verify",
        &cert_text,
        "--state-dir",
        &input_state_text,
        "--json",
        "--quiet",
    ]);
    assert_eq!(after.code, 0, "stderr: {}", after.stderr);
    let after_doc = parse_json(&after.stdout);
    assert_eq!(string_field(&after_doc, "verdict"), Some("verified"));
    let input_reuse = execution_reuse(&after_doc);
    assert_eq!(string_field(input_reuse, "decision"), Some("recomputed"));
    assert!(difference_components(input_reuse)
        .iter()
        .any(|component| component == "input_digest"));
    assert!(reasons_text(input_reuse).contains("input_digest"));

    // Changed option (timeout) forces recompute with option explanation.
    let option_state = temp_dir("changed-option");
    let option_first = verify_cert(&option_state, &[]);
    assert_eq!(option_first.code, 0);
    let option_second = verify_cert(&option_state, &["--timeout", "10s"]);
    assert_eq!(option_second.code, 0, "stderr: {}", option_second.stderr);
    let option_doc = parse_json(&option_second.stdout);
    let option_reuse = execution_reuse(&option_doc);
    assert_eq!(string_field(option_reuse, "decision"), Some("recomputed"));
    assert!(difference_components(option_reuse)
        .iter()
        .any(|component| component == "timeout_ms"));
    assert!(reasons_text(option_reuse).contains("timeout_ms"));

    // Changed assumption/claim roles force recompute and name assumptions.
    let claim_root = temp_dir("claim-root");
    let claim_repo = claim_root.join("repo");
    let claim_state = claim_root.join("state");
    fs::create_dir_all(&claim_repo).unwrap();
    fs::create_dir_all(&claim_state).unwrap();
    let claim_path = write_claim_repo(&claim_repo, false);
    let claim_path_text = claim_path.to_str().unwrap().to_string();
    let repo_text = claim_repo.to_str().unwrap().to_string();
    let claim_state_text = claim_state.to_str().unwrap().to_string();
    let claim_first = run(&[
        "verify",
        &claim_path_text,
        "--repo",
        &repo_text,
        "--state-dir",
        &claim_state_text,
        "--json",
        "--quiet",
    ]);
    assert_eq!(claim_first.code, 0, "stderr: {}", claim_first.stderr);
    assert_eq!(
        string_field(&parse_json(&claim_first.stdout), "verdict"),
        Some("verified")
    );
    write_claim_repo(&claim_repo, true);
    let claim_second = run(&[
        "verify",
        &claim_path_text,
        "--repo",
        &repo_text,
        "--state-dir",
        &claim_state_text,
        "--json",
        "--quiet",
    ]);
    assert_eq!(claim_second.code, 0, "stderr: {}", claim_second.stderr);
    let claim_doc = parse_json(&claim_second.stdout);
    assert_eq!(string_field(&claim_doc, "verdict"), Some("verified"));
    let claim_reuse = execution_reuse(&claim_doc);
    assert_eq!(string_field(claim_reuse, "decision"), Some("recomputed"));
    assert!(difference_components(claim_reuse)
        .iter()
        .any(|component| component == "assumptions"));
    assert!(reasons_text(claim_reuse).contains("assumptions"));

    // Changed dependency (evidence-bundle member digest) forces recompute.
    let bundle_root = temp_dir("bundle-root");
    let bundle_dir = bundle_root.join("bundle");
    let bundle_state = bundle_root.join("state");
    fs::create_dir_all(&bundle_state).unwrap();
    let manifest_path = write_bundle(&bundle_dir, b"hello");
    let manifest_text = manifest_path.to_str().unwrap().to_string();
    let bundle_state_text = bundle_state.to_str().unwrap().to_string();
    let bundle_first = run(&[
        "verify",
        &manifest_text,
        "--state-dir",
        &bundle_state_text,
        "--json",
        "--quiet",
    ]);
    assert_eq!(bundle_first.code, 0, "stderr: {}", bundle_first.stderr);
    assert_eq!(
        string_field(&parse_json(&bundle_first.stdout), "verdict"),
        Some("verified")
    );
    fs::write(bundle_dir.join("a.txt"), b"changed member bytes").unwrap();
    let bundle_second = run(&[
        "verify",
        &manifest_text,
        "--state-dir",
        &bundle_state_text,
        "--json",
        "--quiet",
    ]);
    assert_eq!(bundle_second.code, 6, "stderr: {}", bundle_second.stderr);
    let bundle_doc = parse_json(&bundle_second.stdout);
    let bundle_reuse = execution_reuse(&bundle_doc);
    assert_eq!(string_field(bundle_reuse, "decision"), Some("recomputed"));
    assert!(difference_components(bundle_reuse)
        .iter()
        .any(|component| component == "dependencies"));
    assert!(reasons_text(bundle_reuse).contains("dependencies"));

    let _ = fs::remove_dir_all(&reuse_state);
    let _ = fs::remove_dir_all(&input_state);
    let _ = fs::remove_dir_all(&work);
    let _ = fs::remove_dir_all(&option_state);
    let _ = fs::remove_dir_all(&claim_root);
    let _ = fs::remove_dir_all(&bundle_root);
}

#[test]
fn t11_133_8_running_duplicate_corrupt_evidence_and_policy_mismatch_fail_closed() {
    // Equivalent running request is refused with the existing run id; no
    // duplicate run directory is created.
    let running_state = temp_dir("running");
    let running_text = running_state.to_str().unwrap().to_string();
    let child = Command::new(bin())
        .current_dir(repo_root())
        .args([
            "verify",
            "tests/fixtures/native/add_comm_8.cert",
            "--state-dir",
            &running_text,
            "--json",
            "--quiet",
        ])
        .env("TEKMERION_TEST_PHASE_DELAY_MS", "150")
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn delayed verify");
    let mut running_run_id: Option<String> = None;
    for _ in 0..200 {
        if let Ok(entries) = fs::read_dir(running_state.join("runs")) {
            for entry in entries.flatten() {
                let meta_path = entry.path().join("meta.json");
                if let Ok(bytes) = fs::read(&meta_path) {
                    if let Ok(meta) = json::parse(&bytes) {
                        if string_field(&meta, "status") == Some("running") {
                            running_run_id = string_field(&meta, "run_id").map(str::to_string);
                        }
                    }
                }
            }
        }
        if running_run_id.is_some() {
            break;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    let running_id = running_run_id.expect("running run meta appeared");
    let duplicate = run(&[
        "verify",
        "tests/fixtures/native/add_comm_8.cert",
        "--state-dir",
        &running_text,
        "--json",
        "--quiet",
    ]);
    assert_eq!(duplicate.code, 5, "stderr: {}", duplicate.stderr);
    let duplicate_doc = parse_json(&duplicate.stdout);
    assert_eq!(string_field(&duplicate_doc, "code"), Some("refused"));
    let detail = duplicate_doc.get("detail").expect("detail");
    assert_eq!(
        string_field(detail, "reason_code"),
        Some("equivalent-run-in-progress")
    );
    assert_eq!(
        string_field(detail, "existing_run_id"),
        Some(running_id.as_str())
    );
    assert_eq!(run_dirs(&running_state).len(), 1);
    let output = child.wait_with_output().expect("wait delayed verify");
    assert_eq!(
        output.status.code(),
        Some(0),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(run_dirs(&running_state).len(), 1);

    // Corrupt result evidence is not reused; recomputation is explained and a
    // later clean run becomes reusable again.
    let corrupt_state = temp_dir("corrupt-result");

    let first = verify_cert(&corrupt_state, &[]);
    assert_eq!(first.code, 0, "stderr: {}", first.stderr);
    let first_doc = parse_json(&first.stdout);
    let first_id = string_field(&first_doc, "run_id").unwrap().to_string();
    let run_dir = only_run_dir(&corrupt_state);
    fs::write(run_dir.join("result.json"), "{}\n").unwrap();
    let second = verify_cert(&corrupt_state, &[]);
    assert_eq!(second.code, 0, "stderr: {}", second.stderr);
    let second_doc = parse_json(&second.stdout);
    let second_id = string_field(&second_doc, "run_id").unwrap().to_string();
    assert_ne!(first_id, second_id);
    let second_reuse = execution_reuse(&second_doc);
    assert_eq!(string_field(second_reuse, "decision"), Some("recomputed"));
    assert_eq!(
        string_field(second_reuse, "considered_run_id"),
        Some(first_id.as_str())
    );
    let second_reasons = reasons_text(second_reuse);
    assert!(
        second_reasons.contains("integrity") || second_reasons.contains("schema"),
        "reasons: {second_reasons}"
    );
    let third = verify_cert(&corrupt_state, &[]);
    assert_eq!(third.code, 0, "stderr: {}", third.stderr);
    let third_doc = parse_json(&third.stdout);
    let third_reuse = execution_reuse(&third_doc);
    assert_eq!(string_field(third_reuse, "decision"), Some("reused"));
    assert_eq!(
        string_field(third_reuse, "source_run_id"),
        Some(second_id.as_str())
    );

    // Corrupt journal digest is not reused either.
    let journal_state = temp_dir("corrupt-journal");
    let journal_first = verify_cert(&journal_state, &[]);
    assert_eq!(journal_first.code, 0);

    let journal_dir = only_run_dir(&journal_state);
    let mut events_text = fs::read_to_string(journal_dir.join("events.ndjson")).unwrap();
    events_text.push_str("{\"not\":\"a valid event\"}\n");
    fs::write(journal_dir.join("events.ndjson"), events_text).unwrap();
    let journal_second = verify_cert(&journal_state, &[]);
    assert_eq!(journal_second.code, 0, "stderr: {}", journal_second.stderr);
    let journal_second_doc = parse_json(&journal_second.stdout);
    let journal_reuse = execution_reuse(&journal_second_doc);
    assert_eq!(string_field(journal_reuse, "decision"), Some("recomputed"));
    let journal_reasons = reasons_text(journal_reuse);
    assert!(
        journal_reasons.contains("journal") || journal_reasons.contains("integrity"),
        "reasons: {journal_reasons}"
    );

    // Policy mismatch (recorded spec policy differs) is never reused even when
    // the recorded spec_digest was left unchanged; the difference is named.
    let policy_state = temp_dir("policy");

    let policy_first = verify_cert(&policy_state, &[]);
    assert_eq!(policy_first.code, 0);
    let policy_dir = only_run_dir(&policy_state);
    let meta_path = policy_dir.join("meta.json");
    let mut meta = parse_json(&fs::read_to_string(&meta_path).unwrap());
    if let Some(policy) = meta
        .get_mut("spec")
        .and_then(|spec| spec.get_mut("policy"))
        .and_then(Json::as_obj_mut)
    {
        policy.insert(
            "verification_policy".to_string(),
            Json::Str("weaker-policy".to_string()),
        );
    } else {
        panic!("synthetic policy missing in meta spec");
    }
    fs::write(&meta_path, format!("{}\n", json::encode(&meta))).unwrap();
    let policy_second = verify_cert(&policy_state, &[]);
    assert_eq!(policy_second.code, 0, "stderr: {}", policy_second.stderr);
    let policy_doc = parse_json(&policy_second.stdout);
    let policy_reuse = execution_reuse(&policy_doc);
    assert_eq!(string_field(policy_reuse, "decision"), Some("recomputed"));
    assert!(
        difference_components(policy_reuse)
            .iter()
            .any(|component| component == "policy"),
        "differences: {}",
        json::encode(policy_reuse.get("differences").unwrap_or(&Json::Null))
    );
    assert!(reasons_text(policy_reuse).contains("policy"));

    let _ = fs::remove_dir_all(&running_state);
    let _ = fs::remove_dir_all(&corrupt_state);
    let _ = fs::remove_dir_all(&journal_state);
    let _ = fs::remove_dir_all(&policy_state);
}

#[test]
fn t11_133_8_wait_timeout_interrupted_and_detach_reconnect_are_bounded() {
    // Detached execution returns a durable run id; wait reconnects over the
    // state directory and returns a structured completion outcome.
    let detach_state = temp_dir("detach");
    let detach_text = detach_state.to_str().unwrap().to_string();
    let detach = run(&[
        "verify",
        "tests/fixtures/native/add_comm_8.cert",
        "--state-dir",
        &detach_text,
        "--detach",
        "--format",
        "json",
    ]);
    assert_eq!(detach.code, 0, "stderr: {}", detach.stderr);
    let detach_doc = parse_json(&detach.stdout);
    assert_eq!(
        string_field(&detach_doc, "schema"),
        Some("tekmerion.detach/1")
    );
    let detach_id = string_field(&detach_doc, "run_id")
        .expect("detach run id")
        .to_string();
    let wait = run(&[
        "runs",
        "wait",
        &detach_id,
        "--timeout",
        "10s",
        "--state-dir",
        &detach_text,
        "--json",
    ]);
    assert_eq!(wait.code, 0, "stderr: {}", wait.stderr);
    let wait_doc = parse_json(&wait.stdout);
    validate_schema("schemas/tekmerion.run-wait.v1.json", &wait_doc);
    assert_eq!(string_field(&wait_doc, "run_id"), Some(detach_id.as_str()));
    assert_eq!(string_field(&wait_doc, "outcome"), Some("completed"));
    assert_eq!(bool_field(&wait_doc, "terminal"), Some(true));
    assert_eq!(string_field(&wait_doc, "verdict"), Some("verified"));
    let status = run(&[
        "runs",
        "status",
        &detach_id,
        "--state-dir",
        &detach_text,
        "--json",
    ]);
    assert_eq!(status.code, 0, "stderr: {}", status.stderr);
    let status_doc = parse_json(&status.stdout);
    validate_schema("schemas/tekmerion.run-status.v1.json", &status_doc);
    assert_eq!(string_field(&status_doc, "status"), Some("completed"));
    assert_eq!(string_field(&status_doc, "verdict"), Some("verified"));

    // Synthetic running run with a live PID (the test process): wait must honor
    // the bounded timeout and return a structured timeout outcome (exit 8).
    let synthetic_state = temp_dir("wait-running");
    let synthetic_text = synthetic_state.to_str().unwrap().to_string();
    let run_id = "run-wait-synthetic";
    write_synthetic_run(&synthetic_state, run_id, "running", std::process::id());
    let started = std::time::Instant::now();
    let timed = run(&[
        "runs",
        "wait",
        run_id,
        "--timeout",
        "150ms",
        "--state-dir",
        &synthetic_text,
        "--json",
    ]);
    let elapsed_ms = started.elapsed().as_millis() as u64;
    assert_eq!(timed.code, 8, "stderr: {}", timed.stderr);
    assert!(elapsed_ms < 3000, "wait was not bounded: {elapsed_ms}ms");
    let timed_doc = parse_json(&timed.stdout);
    validate_schema("schemas/tekmerion.run-wait.v1.json", &timed_doc);
    assert_eq!(string_field(&timed_doc, "outcome"), Some("timeout"));
    assert_eq!(bool_field(&timed_doc, "timed_out"), Some(true));
    assert_eq!(bool_field(&timed_doc, "interrupted"), Some(false));
    assert_eq!(bool_field(&timed_doc, "terminal"), Some(false));
    assert_eq!(u64_field(&timed_doc, "timeout_ms"), Some(150));
    assert!(timed_doc
        .get("waited_ms")
        .and_then(Json::as_f64)
        .is_some_and(|ms| ms >= 100.0));
    assert_eq!(bool_field(&timed_doc, "process_alive"), Some(true));

    // Interrupted wait: SIGINT is reported as a structured interrupted outcome
    // with exit 7 rather than hanging until the timeout.
    let wait_child = Command::new(bin())
        .current_dir(repo_root())
        .args([
            "runs",
            "wait",
            run_id,
            "--timeout",
            "10s",
            "--state-dir",
            &synthetic_text,
            "--json",
        ])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn runs wait");
    std::thread::sleep(Duration::from_millis(120));
    unsafe {
        libc::kill(wait_child.id() as i32, libc::SIGINT);
    }
    let interrupted_output = wait_child.wait_with_output().expect("wait interrupted");
    assert_eq!(
        interrupted_output.status.code(),
        Some(7),
        "stderr: {}",
        String::from_utf8_lossy(&interrupted_output.stderr)
    );
    let interrupted_doc = parse_json(&String::from_utf8_lossy(&interrupted_output.stdout));
    validate_schema("schemas/tekmerion.run-wait.v1.json", &interrupted_doc);
    assert_eq!(
        string_field(&interrupted_doc, "outcome"),
        Some("interrupted")
    );
    assert_eq!(bool_field(&interrupted_doc, "interrupted"), Some(true));
    assert_eq!(bool_field(&interrupted_doc, "timed_out"), Some(false));

    // Wait refuses unsupported collection flags clearly.
    let wait_since = run(&[
        "runs",
        "wait",
        run_id,
        "--timeout",
        "10ms",
        "--since",
        "1",
        "--state-dir",
        &synthetic_text,
        "--json",
    ]);
    assert_eq!(wait_since.code, 5);

    let _ = fs::remove_dir_all(&detach_state);
    let _ = fs::remove_dir_all(&synthetic_state);
}

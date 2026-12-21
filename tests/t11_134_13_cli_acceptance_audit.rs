//! T11.134.13 acceptance audit tests: token-efficient field selection,
//! contextual recovery commands, flight-recorder/reuse/critical-path
//! composition and the `--since`/`--no-replay` stream semantics. Native Rust
//! only; no Python invoked, no network, no repository mutation.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};

use tekmerion::tools::diagnostics;
use tekmerion::tools::json::{self, Json};
use tekmerion::tools::reuse_guard;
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
        "tekmerion-t11-134-13-{label}-{}-{}-{}",
        std::process::id(),
        tekmerion::tools::execution_event::now_unix_ms(),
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

fn run(args: &[&str]) -> Output {
    let output = Command::new(bin())
        .current_dir(repo_root())
        .args(args)
        .output()
        .expect("run tekmerion");
    Output {
        code: output.status.code().unwrap_or(-1),
        stdout: String::from_utf8_lossy(&output.stdout).into_owned(),
        stderr: String::from_utf8_lossy(&output.stderr).into_owned(),
        stdout_bytes: output.stdout,
    }
}

fn run_generated_command(command: &str) -> Output {
    let tokens: Vec<&str> = command.split_whitespace().collect();
    assert_eq!(
        tokens.first().copied(),
        Some("tekmerion"),
        "command: {command}"
    );
    run(&tokens[1..])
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

fn str_field<'a>(value: &'a Json, key: &str) -> Option<&'a str> {
    value.get(key).and_then(Json::as_str)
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

fn find_action<'a>(doc: &'a Json, action: &str) -> Option<&'a Json> {
    doc.get("next_actions")
        .and_then(Json::as_array)
        .and_then(|items| {
            items
                .iter()
                .find(|item| str_field(item, "action") == Some(action))
        })
}

fn assert_valid_command(field: &Json, context: &str) -> String {
    let command =
        str_field(field, "command").unwrap_or_else(|| panic!("{context}: missing command"));
    diagnostics::validate_recovery_command(command)
        .unwrap_or_else(|error| panic!("{context}: invalid command {command:?}: {error}"));
    command.to_string()
}

#[test]
fn t11_134_13_token_efficient_selection_bounds_and_contract_audit() {
    let state = temp_dir("controls");
    let fresh = verify_cert(&state, &["--recompute"]);
    assert_eq!(fresh.code, 0, "stderr: {}", fresh.stderr);
    let fresh_doc = parse_json(&fresh.stdout);
    let run_id = str_field(&fresh_doc, "run_id").expect("run_id").to_string();
    let state_text = state.to_str().unwrap().to_string();

    // Run-events summary preserves the incremental-polling fields.
    let events_full = run(&[
        "runs",
        "events",
        &run_id,
        "--state-dir",
        &state_text,
        "--json",
    ]);
    assert_eq!(events_full.code, 0, "stderr: {}", events_full.stderr);
    let events_full_doc = parse_json(&events_full.stdout);
    let events_summary = run(&[
        "runs",
        "events",
        &run_id,
        "--summary",
        "--state-dir",
        &state_text,
        "--json",
    ]);
    assert_eq!(events_summary.code, 0, "stderr: {}", events_summary.stderr);
    assert!(
        events_summary.stdout_bytes.len() < events_full.stdout_bytes.len(),
        "events --summary must reduce the payload"
    );
    let events_summary_doc = parse_json(&events_summary.stdout);
    assert_eq!(
        u64_field(&events_summary_doc, "next_sequence"),
        u64_field(&events_full_doc, "next_sequence")
    );
    assert_eq!(
        str_field(&events_summary_doc, "last_event_id"),
        str_field(&events_full_doc, "last_event_id")
    );
    assert!(str_field(&events_summary_doc, "journal_status").is_some());

    // NDJSON row field selection works for row fields and fails closed on an
    // unknown row field.
    let event_rows = run(&[
        "runs",
        "events",
        &run_id,
        "--state-dir",
        &state_text,
        "--ndjson",
        "--fields",
        "sequence,event",
    ]);
    assert_eq!(event_rows.code, 0, "stderr: {}", event_rows.stderr);
    let event_lines = parse_lines(&event_rows.stdout);
    assert_eq!(event_lines.len(), 14);
    for line in &event_lines {
        let obj = line.as_obj().expect("row object");
        assert_eq!(obj.len(), 2);
        assert!(line.get("sequence").is_some());
        assert!(line.get("event").is_some());
    }
    let run_rows = run(&[
        "runs",
        "list",
        "--state-dir",
        &state_text,
        "--ndjson",
        "--fields",
        "run_id,status",
    ]);
    assert_eq!(run_rows.code, 0, "stderr: {}", run_rows.stderr);
    let list_lines = parse_lines(&run_rows.stdout);
    assert_eq!(list_lines.len(), 1);
    assert_eq!(list_lines[0].as_obj().unwrap().len(), 2);
    assert_eq!(str_field(&list_lines[0], "run_id"), Some(run_id.as_str()));
    let bad_row_fields = run(&[
        "runs",
        "events",
        &run_id,
        "--state-dir",
        &state_text,
        "--ndjson",
        "--fields",
        "not_a_row_field",
    ]);
    assert_eq!(bad_row_fields.code, 2);
    let bad_doc = parse_json(&bad_row_fields.stdout);
    assert_eq!(str_field(&bad_doc, "code"), Some("invalid-input"));
    assert_eq!(
        bad_doc
            .get("detail")
            .and_then(|detail| str_field(detail, "reason_code")),
        Some("unknown-field")
    );

    // Impact summary is a meaningful reduction, remains schema-valid, keeps
    // count/omitted semantics and preserves arrays.
    let impact_full = run(&["impact", "bound_derivation", "--json"]);
    assert_eq!(impact_full.code, 0, "stderr: {}", impact_full.stderr);
    let impact_full_doc = parse_json(&impact_full.stdout);
    validate_schema(
        "schemas/tekmerion.evidence-impact.v1.json",
        &impact_full_doc,
    );
    let impact_summary = run(&["impact", "bound_derivation", "--json", "--summary"]);
    assert_eq!(impact_summary.code, 0, "stderr: {}", impact_summary.stderr);
    let impact_summary_doc = parse_json(&impact_summary.stdout);
    validate_schema(
        "schemas/tekmerion.evidence-impact.v1.json",
        &impact_summary_doc,
    );
    assert!(
        impact_summary.stdout_bytes.len() * 2 < impact_full.stdout_bytes.len(),
        "impact --summary too large: full={} summary={}",
        impact_full.stdout_bytes.len(),
        impact_summary.stdout_bytes.len()
    );
    for key in [
        "established_dependencies",
        "obstructions",
        "recheck_required",
        "additional_relationships",
    ] {
        let items = impact_summary_doc
            .get(key)
            .and_then(|section| section.get("items"))
            .and_then(Json::as_array)
            .unwrap_or_else(|| panic!("{key}.items must remain an array"));
        assert!(items.len() <= 3, "{key} not capped: {}", items.len());
        let count = impact_summary_doc
            .get(key)
            .and_then(|section| u64_field(section, "count"))
            .unwrap_or(0);
        let omitted = impact_summary_doc
            .get(key)
            .and_then(|section| u64_field(section, "omitted"))
            .unwrap_or(0);
        assert_eq!(
            items.len() as u64 + omitted,
            count,
            "{key}: items+omitted must equal count"
        );
    }
    let bounded = run(&[
        "impact",
        "bound_derivation",
        "--json",
        "--max-output-bytes",
        "512",
        "--state-dir",
        &state_text,
    ]);
    assert_eq!(bounded.code, 0, "stderr: {}", bounded.stderr);
    assert!(bounded.stdout_bytes.len() <= 512);
    let marker = parse_json(&bounded.stdout);
    assert_eq!(
        str_field(&marker, "schema"),
        Some("tekmerion.truncated-output/1")
    );
    assert!(str_field(&marker, "artifact_ref").is_some());

    // --artifact-ref result reference carries a stable receipt hash.
    let artifact = verify_cert(&state, &["--recompute", "--artifact-ref"]);
    assert_eq!(artifact.code, 0, "stderr: {}", artifact.stderr);
    let artifact_doc = parse_json(&artifact.stdout);
    let receipt_hash = str_field(&artifact_doc, "receipt_hash")
        .expect("receipt_hash")
        .to_string();
    let result_ref = artifact_doc
        .get("artifact_refs")
        .and_then(Json::as_array)
        .expect("artifact_refs")
        .iter()
        .find(|entry| str_field(entry, "kind") == Some("result"))
        .expect("result artifact ref");
    assert_eq!(
        str_field(result_ref, "receipt_hash"),
        Some(receipt_hash.as_str())
    );

    // --since only applies to the NDJSON event stream and fails closed
    // elsewhere instead of being silently ignored.
    let since_json = verify_cert(&state, &["--recompute", "--since", "5"]);
    assert_eq!(since_json.code, 2);
    let since_json_doc = parse_json(&since_json.stdout);
    assert_eq!(
        since_json_doc
            .get("detail")
            .and_then(|detail| str_field(detail, "reason_code")),
        Some("since-requires-ndjson")
    );
    let since_ndjson = run(&[
        "verify",
        "tests/fixtures/native/add_comm_8.cert",
        "--state-dir",
        &state_text,
        "--quiet",
        "--recompute",
        "--ndjson",
        "--since",
        "5",
    ]);
    assert_eq!(since_ndjson.code, 0, "stderr: {}", since_ndjson.stderr);
    for line in parse_lines(&since_ndjson.stdout) {
        if str_field(&line, "schema") == Some("tekmerion.execution-event/1") {
            assert!(u64_field(&line, "sequence").unwrap() >= 5);
        } else {
            assert_eq!(
                str_field(&line, "schema"),
                Some("tekmerion.completion-report/1")
            );
        }
    }

    // The AI contract matrix advertises the real public command support.
    let capabilities = run(&["capabilities", "--json"]);
    assert_eq!(capabilities.code, 0, "stderr: {}", capabilities.stderr);
    let caps = parse_json(&capabilities.stdout);
    let matrix = caps
        .get("ai_contract")
        .and_then(|c| c.get("support_matrix"))
        .expect("support_matrix");
    for command in ["verify", "runs", "diff", "impact", "evidence"] {
        assert!(matrix.get(command).is_some(), "matrix missing {command}");
    }
    let summary_flag = caps
        .get("ai_contract")
        .and_then(|c| c.get("flags"))
        .and_then(Json::as_array)
        .unwrap()
        .iter()
        .find(|entry| str_field(entry, "flag") == Some("--summary"))
        .expect("--summary flag");
    assert!(str_field(summary_flag, "support")
        .is_some_and(|support| support.contains("impact") && support.contains("evidence")));

    let _ = fs::remove_dir_all(&state);
}

#[test]
fn t11_134_13_contextual_recovery_commands_are_valid_and_executable() {
    let state = temp_dir("recovery");
    let state_text = state.to_str().unwrap().to_string();
    let fresh = verify_cert(&state, &[]);
    assert_eq!(fresh.code, 0, "stderr: {}", fresh.stderr);
    let fresh_doc = parse_json(&fresh.stdout);
    let fresh_id = str_field(&fresh_doc, "run_id").unwrap().to_string();

    let reused = verify_cert(&state, &[]);
    assert_eq!(reused.code, 0, "stderr: {}", reused.stderr);
    let reused_doc = parse_json(&reused.stdout);
    assert_eq!(str_field(&reused_doc, "outcome_class"), Some("REUSED"));
    assert_eq!(
        str_field(&reused_doc, "reused_from"),
        Some(fresh_id.as_str())
    );
    let rerun_action = find_action(&reused_doc, "rerun_fresh").expect("rerun_fresh action");
    let rerun_command = assert_valid_command(rerun_action, "reused rerun_fresh");
    assert!(rerun_command.contains("--recompute"));
    assert!(rerun_command.contains("--state-dir"));
    assert!(rerun_command.contains(&state_text));
    assert!(
        !rerun_command.contains("runs inspect"),
        "rerun_fresh must not point at inspect: {rerun_command}"
    );
    let inspect_action = find_action(&reused_doc, "inspect_source_run").expect("inspect action");
    let inspect_command = assert_valid_command(inspect_action, "reused inspect_source_run");
    assert!(inspect_command.contains(&state_text));
    let what_next_command = reused_doc
        .get("diagnostic")
        .and_then(|diagnostic| diagnostic.get("what_next"))
        .and_then(|what_next| str_field(what_next, "command"))
        .expect("what_next command");
    assert_eq!(what_next_command, rerun_command);

    // The generated rerun command actually recomputes a fresh VERIFIED report
    // (it carries no output-format flag, so its default output is human).
    let rerun = run_generated_command(&rerun_command);
    assert_eq!(rerun.code, 0, "stderr: {}", rerun.stderr);
    assert!(
        rerun.stdout.contains("verdict: verified"),
        "{}",
        rerun.stdout
    );
    assert!(
        rerun.stdout.contains("outcome_class: VERIFIED"),
        "{}",
        rerun.stdout
    );
    assert!(!rerun.stdout.contains("reused_from:"));

    // Resource-exhausted report: contextual budget command + valid inspect.
    let exhausted = verify_cert(&state, &["--memory-limit", "1K"]);
    assert_eq!(exhausted.code, 8, "stderr: {}", exhausted.stderr);
    let exhausted_doc = parse_json(&exhausted.stdout);
    assert_eq!(
        str_field(&exhausted_doc, "outcome_class"),
        Some("RESOURCE_EXHAUSTED")
    );
    let budget_action =
        find_action(&exhausted_doc, "rerun_with_larger_budget").expect("budget action");
    let budget_command = assert_valid_command(budget_action, "resource rerun_with_larger_budget");
    assert!(budget_command.starts_with("tekmerion verify "));
    assert!(budget_command.contains("--memory-limit "));
    assert!(budget_command.contains(&state_text));
    let inspect_action = find_action(&exhausted_doc, "inspect_run").expect("inspect_run action");
    let inspect_command = assert_valid_command(inspect_action, "resource inspect_run");
    assert!(inspect_command.contains(&state_text));

    // Invalid-evidence report: repair advice with no fabricated command, and
    // the error path still carries context-derived recovery next_actions.
    let truncated = state.join("truncated.cert");
    fs::write(&truncated, b"tekmerion-native-cert v1\ntheorem 0\n").unwrap();
    let invalid = run(&[
        "verify",
        truncated.to_str().unwrap(),
        "--state-dir",
        &state_text,
        "--json",
        "--quiet",
    ]);
    assert_eq!(invalid.code, 6, "stderr: {}", invalid.stderr);
    let invalid_doc = parse_json(&invalid.stdout);
    assert_eq!(
        str_field(&invalid_doc, "outcome_class"),
        Some("INVALID_EVIDENCE")
    );
    assert!(find_action(&invalid_doc, "repair_or_replace_evidence").is_some());
    assert!(find_action(&invalid_doc, "rerun").is_some());

    let explain_missing = run(&["explain", "--json"]);
    assert_eq!(explain_missing.code, 2);
    let explain_doc = parse_json(&explain_missing.stdout);
    let recovery_command = str_field(&explain_doc, "recovery_command").expect("recovery_command");
    diagnostics::validate_recovery_command(recovery_command).unwrap();
    let fix_action = find_action(&explain_doc, "fix_input").expect("fix_input");
    assert_eq!(
        str_field(fix_action, "command"),
        Some(recovery_command),
        "next_actions must use the context-derived command"
    );
    let bogus = run(&["verify", "--bogus", "--json"]);
    assert_eq!(bogus.code, 2);
    let bogus_doc = parse_json(&bogus.stdout);
    let bogus_fix = find_action(&bogus_doc, "fix_input").expect("fix_input");
    assert_eq!(
        str_field(bogus_fix, "command"),
        Some("tekmerion help verify")
    );

    let _ = fs::remove_dir_all(&state);
}

#[test]
fn t11_134_13_paused_and_unsafe_state_recovery_commands() {
    let state = temp_dir("paused");
    let state_text = state.to_str().unwrap().to_string();
    let paused = verify_cert(&state, &["--pause-after", "parse"]);
    assert_eq!(paused.code, 0, "stderr: {}", paused.stderr);
    let paused_doc = parse_json(&paused.stdout);
    let run_id = str_field(&paused_doc, "run_id").unwrap().to_string();

    let status = run(&[
        "runs",
        "status",
        &run_id,
        "--state-dir",
        &state_text,
        "--json",
    ]);
    assert_eq!(status.code, 0, "stderr: {}", status.stderr);
    let status_doc = parse_json(&status.stdout);
    validate_schema("schemas/tekmerion.run-status.v1.json", &status_doc);
    let resume = status_doc.get("resume").expect("resume object");
    let resume_command = assert_valid_command(resume, "paused status resume");
    assert!(resume_command.contains(&run_id));
    assert!(resume_command.contains(&state_text));
    let poll = status_doc.get("poll").expect("poll object");
    let wait_command = str_field(poll, "bounded_wait_command").expect("bounded_wait_command");
    diagnostics::validate_recovery_command(wait_command).unwrap();
    assert!(wait_command.contains(&run_id));
    assert!(wait_command.contains(&state_text));

    let explain = run(&[
        "runs",
        "explain",
        &run_id,
        "--state-dir",
        &state_text,
        "--json",
    ]);
    assert_eq!(explain.code, 0, "stderr: {}", explain.stderr);
    let explain_doc = parse_json(&explain.stdout);
    validate_schema("schemas/tekmerion.run-explain.v1.json", &explain_doc);
    let resume_action = find_action(&explain_doc, "resume").expect("paused resume action");
    assert_eq!(
        str_field(resume_action, "command"),
        Some(resume_command.as_str())
    );
    assert!(explain_doc
        .get("unavailable")
        .and_then(|unavailable| unavailable.get("next_actions"))
        .is_none());

    // The status-derived resume command works in context (default human output).
    let resumed = run_generated_command(&resume_command);
    assert_eq!(resumed.code, 0, "stderr: {}", resumed.stderr);
    assert!(
        resumed.stdout.contains("verdict: verified"),
        "{}",
        resumed.stdout
    );
    assert!(resumed.stdout.contains(&run_id), "{}", resumed.stdout);

    // An unsafe state-dir path withholds commands with an explicit reason and
    // still validates against the relaxed nullable schema.
    let unsafe_state = temp_dir("unsafe state path");
    let unsafe_text = unsafe_state.to_str().unwrap().to_string();
    let unsafe_paused = verify_cert(&unsafe_state, &["--pause-after", "parse"]);
    assert_eq!(unsafe_paused.code, 0, "stderr: {}", unsafe_paused.stderr);
    let unsafe_doc = parse_json(&unsafe_paused.stdout);
    let unsafe_id = str_field(&unsafe_doc, "run_id").unwrap().to_string();
    let unsafe_status = run(&[
        "runs",
        "status",
        &unsafe_id,
        "--state-dir",
        &unsafe_text,
        "--json",
    ]);
    assert_eq!(unsafe_status.code, 0, "stderr: {}", unsafe_status.stderr);
    let unsafe_status_doc = parse_json(&unsafe_status.stdout);
    validate_schema("schemas/tekmerion.run-status.v1.json", &unsafe_status_doc);
    let unsafe_resume = unsafe_status_doc.get("resume").unwrap();
    assert!(unsafe_resume
        .get("command")
        .map(Json::is_null)
        .unwrap_or(false));
    assert!(str_field(unsafe_resume, "no_command_reason").is_some());
    let unsafe_poll = unsafe_status_doc.get("poll").unwrap();
    assert!(unsafe_poll
        .get("bounded_wait_command")
        .map(Json::is_null)
        .unwrap_or(false));
    assert!(str_field(unsafe_poll, "no_command_reason").is_some());
    let unsafe_explain = run(&[
        "runs",
        "explain",
        &unsafe_id,
        "--state-dir",
        &unsafe_text,
        "--json",
    ]);
    assert_eq!(unsafe_explain.code, 0, "stderr: {}", unsafe_explain.stderr);
    let unsafe_explain_doc = parse_json(&unsafe_explain.stdout);
    validate_schema("schemas/tekmerion.run-explain.v1.json", &unsafe_explain_doc);
    let unsafe_action = find_action(&unsafe_explain_doc, "resume").expect("resume action");
    assert!(unsafe_action
        .get("command")
        .map(Json::is_null)
        .unwrap_or(false));
    assert!(str_field(unsafe_action, "reason").is_some());

    let _ = fs::remove_dir_all(&state);
    let _ = fs::remove_dir_all(&unsafe_state);
}

#[test]
fn t11_134_13_since_no_replay_and_reuse_guard_audit() {
    let state = temp_dir("streams");
    let state_text = state.to_str().unwrap().to_string();
    let fresh = verify_cert(&state, &["--recompute"]);
    assert_eq!(fresh.code, 0, "stderr: {}", fresh.stderr);
    let fresh_doc = parse_json(&fresh.stdout);
    let run_id = str_field(&fresh_doc, "run_id").unwrap().to_string();

    // runs inspect includes replay by default, --replay keeps it and --no-replay removes it.
    let inspect = run(&[
        "runs",
        "inspect",
        &run_id,
        "--events",
        "--state-dir",
        &state_text,
        "--json",
    ]);
    assert_eq!(inspect.code, 0, "stderr: {}", inspect.stderr);
    let inspect_doc = parse_json(&inspect.stdout);
    assert!(inspect_doc.get("replay").is_some());
    let with_replay = run(&[
        "runs",
        "inspect",
        &run_id,
        "--events",
        "--replay",
        "--state-dir",
        &state_text,
        "--json",
    ]);
    assert_eq!(with_replay.code, 0, "stderr: {}", with_replay.stderr);
    let with_replay_doc = parse_json(&with_replay.stdout);
    assert!(with_replay_doc.get("replay").is_some());
    assert_eq!(
        with_replay_doc
            .get("replay_matches_result")
            .and_then(|value| value.get("match"))
            .and_then(Json::as_bool),
        Some(true)
    );
    let no_replay = run(&[
        "runs",
        "inspect",
        &run_id,
        "--events",
        "--replay",
        "--no-replay",
        "--state-dir",
        &state_text,
        "--json",
    ]);
    assert_eq!(no_replay.code, 0, "stderr: {}", no_replay.stderr);
    assert!(parse_json(&no_replay.stdout).get("replay").is_none());

    // --since on runs inspect uses sequence numbers (not Unix-ms) and accepts
    // elapsed ms/s forms; top-level inspect agrees.
    let full_events = inspect_doc.get("events").and_then(Json::as_array).unwrap();
    let expected_sequences: Vec<u64> = full_events
        .iter()
        .filter_map(|event| u64_field(event, "sequence"))
        .filter(|sequence| *sequence >= 5)
        .collect();
    assert!(expected_sequences.len() >= 2);
    let since = run(&[
        "runs",
        "inspect",
        &run_id,
        "--events",
        "--since",
        "5",
        "--state-dir",
        &state_text,
        "--json",
    ]);
    assert_eq!(since.code, 0, "stderr: {}", since.stderr);
    let since_doc = parse_json(&since.stdout);
    let sequences: Vec<u64> = since_doc
        .get("events")
        .and_then(Json::as_array)
        .unwrap()
        .iter()
        .filter_map(|event| u64_field(event, "sequence"))
        .collect();
    assert_eq!(sequences, expected_sequences);
    let since_zero_ms = run(&[
        "runs",
        "inspect",
        &run_id,
        "--events",
        "--since",
        "0ms",
        "--state-dir",
        &state_text,
        "--json",
    ]);
    assert_eq!(since_zero_ms.code, 0, "stderr: {}", since_zero_ms.stderr);
    assert_eq!(
        parse_json(&since_zero_ms.stdout)
            .get("events")
            .and_then(Json::as_array)
            .map(|items| items.len()),
        Some(full_events.len())
    );
    let top_inspect = run(&[
        "inspect",
        &run_id,
        "--events",
        "--since",
        "5",
        "--state-dir",
        &state_text,
        "--json",
    ]);
    assert_eq!(top_inspect.code, 0, "stderr: {}", top_inspect.stderr);
    let top_sequences: Vec<u64> = parse_json(&top_inspect.stdout)
        .get("events")
        .and_then(Json::as_array)
        .unwrap()
        .iter()
        .filter_map(|event| u64_field(event, "sequence"))
        .collect();
    assert_eq!(top_sequences, expected_sequences);
    let since_without_events = run(&[
        "runs",
        "inspect",
        &run_id,
        "--since",
        "5",
        "--state-dir",
        &state_text,
        "--json",
    ]);
    assert_eq!(since_without_events.code, 5);

    // No duplicate event identities or payloads in the recorded stream.
    let mut ids = std::collections::BTreeSet::new();
    let mut payloads = std::collections::BTreeSet::new();
    for event in full_events {
        let id = str_field(event, "event_id").expect("event_id").to_string();
        assert!(ids.insert(id), "duplicate event_id");
        assert!(
            payloads.insert(json::encode(event)),
            "duplicate event payload"
        );
    }

    // Reuse guard refuses a reused report and accepts a fresh one.
    let reused = verify_cert(&state, &[]);
    assert_eq!(reused.code, 0, "stderr: {}", reused.stderr);
    let reused_doc = parse_json(&reused.stdout);
    assert_eq!(str_field(&reused_doc, "outcome_class"), Some("REUSED"));
    assert!(reuse_guard::is_reused_json(&reused_doc));
    assert!(!reuse_guard::is_reused_json(&fresh_doc));
    let refusal = reuse_guard::refuse_json("audit-gate", &reused_doc).expect_err("must refuse");
    assert!(refusal.contains("reused-evidence-refused"), "{refusal}");
    assert!(reuse_guard::refuse_json("audit-gate", &fresh_doc).is_ok());

    let _ = fs::remove_dir_all(&state);
}

#[test]
fn t11_134_13_composition_cross_links_and_offline_evidence() {
    let state = temp_dir("composition");
    let state_text = state.to_str().unwrap().to_string();
    let fresh = verify_cert(&state, &["--recompute"]);
    assert_eq!(fresh.code, 0, "stderr: {}", fresh.stderr);
    let fresh_doc = parse_json(&fresh.stdout);
    let fresh_id = str_field(&fresh_doc, "run_id").unwrap().to_string();

    // Reuse: REUSED label, reuse events with stable ids, critical path and
    // compare/replay cross-links.
    let reused = verify_cert(&state, &[]);
    assert_eq!(reused.code, 0, "stderr: {}", reused.stderr);
    let reused_doc = parse_json(&reused.stdout);
    let reused_id = str_field(&reused_doc, "run_id").unwrap().to_string();
    assert_eq!(
        str_field(&reused_doc, "reused_from"),
        Some(fresh_id.as_str())
    );
    let reused_events = run(&[
        "runs",
        "events",
        &reused_id,
        "--state-dir",
        &state_text,
        "--json",
    ]);
    assert_eq!(reused_events.code, 0, "stderr: {}", reused_events.stderr);
    let reused_events_doc = parse_json(&reused_events.stdout);
    validate_schema("schemas/tekmerion.run-events.v1.json", &reused_events_doc);
    let reused_event_items = reused_events_doc
        .get("events")
        .and_then(Json::as_array)
        .unwrap();
    assert_eq!(reused_event_items.len(), 4);
    let mut ids = std::collections::BTreeSet::new();
    let mut payloads = std::collections::BTreeSet::new();
    for event in reused_event_items {
        validate_schema("schemas/tekmerion.execution-event.v1.json", event);
        assert!(ids.insert(str_field(event, "event_id").unwrap().to_string()));
        assert!(payloads.insert(json::encode(event)));
        assert_eq!(str_field(event, "reused_from"), Some(fresh_id.as_str()));
    }
    let since_next = run(&[
        "runs",
        "events",
        &reused_id,
        "--since",
        &u64_field(&reused_events_doc, "next_sequence")
            .unwrap()
            .to_string(),
        "--state-dir",
        &state_text,
        "--json",
    ]);
    assert_eq!(since_next.code, 0, "stderr: {}", since_next.stderr);
    assert_eq!(
        u64_field(&parse_json(&since_next.stdout), "returned_count"),
        Some(0)
    );

    let reused_explain = run(&[
        "runs",
        "explain",
        &reused_id,
        "--critical-path",
        "--state-dir",
        &state_text,
        "--json",
    ]);
    assert_eq!(reused_explain.code, 0, "stderr: {}", reused_explain.stderr);
    let reused_explain_doc = parse_json(&reused_explain.stdout);
    validate_schema("schemas/tekmerion.run-explain.v1.json", &reused_explain_doc);
    assert_eq!(
        str_field(&reused_explain_doc, "outcome_class"),
        Some("REUSED")
    );
    let critical = reused_explain_doc
        .get("critical_path")
        .expect("critical_path");
    validate_schema("schemas/tekmerion.critical-path.v1.json", critical);
    let rerun = find_action(&reused_explain_doc, "rerun_fresh").expect("rerun_fresh");
    assert!(assert_valid_command(rerun, "explain reused rerun_fresh").contains("--recompute"));

    let compare = run(&[
        "runs",
        "compare",
        &fresh_id,
        &reused_id,
        "--state-dir",
        &state_text,
        "--json",
    ]);
    assert_eq!(compare.code, 0, "stderr: {}", compare.stderr);
    let compare_doc = parse_json(&compare.stdout);
    assert_eq!(
        str_field(&compare_doc, "schema"),
        Some("tekmerion.run-compare/1")
    );
    assert_eq!(
        compare_doc.get("same_verdict").and_then(Json::as_bool),
        Some(true)
    );
    let replay = run(&[
        "runs",
        "replay",
        &fresh_id,
        "--state-dir",
        &state_text,
        "--json",
    ]);
    assert_eq!(replay.code, 0, "stderr: {}", replay.stderr);
    let replay_doc = parse_json(&replay.stdout);
    assert_eq!(
        replay_doc
            .get("comparison")
            .and_then(|comparison| comparison.get("match"))
            .and_then(Json::as_bool),
        Some(true)
    );

    // Option-change invalidation names the changed component.
    let changed = verify_cert(&state, &["--timeout", "5000"]);
    assert_eq!(changed.code, 0, "stderr: {}", changed.stderr);
    let changed_doc = parse_json(&changed.stdout);
    assert_eq!(
        str_field(changed_doc.get("execution_reuse").unwrap(), "decision"),
        Some("recomputed")
    );
    assert!(changed_doc
        .get("execution_reuse")
        .and_then(|reuse| reuse.get("differences"))
        .and_then(Json::as_array)
        .is_some_and(|diffs| diffs
            .iter()
            .any(|diff| str_field(diff, "component") == Some("timeout_ms"))));

    // Evidence export -> exact payload offline check in a private state dir.
    let export = run(&[
        "evidence",
        "export",
        "tests/fixtures/native/add_comm_8.cert",
        "--json",
    ]);
    assert_eq!(export.code, 0, "stderr: {}", export.stderr);
    let export_doc = parse_json(&export.stdout);
    validate_schema("schemas/tekmerion.evidence-portable.v1.json", &export_doc);
    let payload = export_doc.get("payload").expect("payload");
    assert_eq!(payload.get("included").and_then(Json::as_bool), Some(true));
    let data = str_field(payload, "data")
        .expect("inline payload")
        .to_string();
    let copy = state.join("portable.cert");
    fs::write(&copy, data.as_bytes()).unwrap();
    let offline = run(&[
        "check",
        copy.to_str().unwrap(),
        "--offline",
        "--repo",
        repo_root().to_str().unwrap(),
        "--state-dir",
        state.join("offline-state").to_str().unwrap(),
        "--json",
        "--quiet",
    ]);
    assert_eq!(offline.code, 0, "stderr: {}", offline.stderr);
    let offline_doc = parse_json(&offline.stdout);
    assert_eq!(str_field(&offline_doc, "verdict"), Some("verified"));

    // Refused certificate -> critical-path blocking dependency.
    let bad_cert = state.join("truncated.cert");
    fs::write(&bad_cert, b"tekmerion-native-cert v1\ntheorem 0\n").unwrap();
    let refused = run(&[
        "verify",
        bad_cert.to_str().unwrap(),
        "--state-dir",
        &state_text,
        "--json",
        "--quiet",
    ]);
    assert_eq!(refused.code, 6, "stderr: {}", refused.stderr);
    let refused_doc = parse_json(&refused.stdout);
    let refused_id = str_field(&refused_doc, "run_id").unwrap().to_string();
    let refused_explain = run(&[
        "runs",
        "explain",
        &refused_id,
        "--critical-path",
        "--state-dir",
        &state_text,
        "--json",
    ]);
    assert_eq!(
        refused_explain.code, 0,
        "stderr: {}",
        refused_explain.stderr
    );
    let refused_explain_doc = parse_json(&refused_explain.stdout);
    assert_eq!(
        str_field(
            refused_explain_doc.get("critical_path").unwrap(),
            "blocking_dependency"
        ),
        Some("stage:parse")
    );

    let _ = fs::remove_dir_all(&state);
}

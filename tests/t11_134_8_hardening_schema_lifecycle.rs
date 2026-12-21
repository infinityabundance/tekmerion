//! T11.134.8–.10 acceptance tests: crash-consistent flight-recorder hardening,
//! bounded retention, event identity/incremental retrieval, schema compatibility
//! conformance and the end-to-end execution lifecycle. Native Rust only; no
//! Python invoked, no network.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};

use tekmerion::tools::execution_event::{
    Eta, ExecutionEvent, Progress, Resources, RunStore, EXECUTION_EVENT_SCHEMA_VERSION,
};
use tekmerion::tools::flight_recorder::{lookup_reuse, ReuseLookup, ReuseRequest};
use tekmerion::tools::json::{self, Json};
use tekmerion::tools::schema_conformance;
use tekmerion::tools::schema_validate;
use tekmerion::tools::sha256;

static COUNTER: AtomicU64 = AtomicU64::new(0);

const CERT: &str = "tests/fixtures/native/add_comm_8.cert";
const OTHER_CERT: &str = "tests/fixtures/native/sub_add_64.cert";

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn bin() -> &'static str {
    env!("CARGO_BIN_EXE_tekmerion")
}

fn temp_dir(label: &str) -> PathBuf {
    let serial = COUNTER.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!(
        "tekmerion-t11-134-{label}-{}-{}-{}",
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

fn run_in(cwd: &Path, args: &[&str], env: &[(&str, &str)]) -> Output {
    let mut command = Command::new(bin());
    command.current_dir(cwd).args(args);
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

fn run(args: &[&str], env: &[(&str, &str)]) -> Output {
    run_in(&repo_root(), args, env)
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

fn str_field<'a>(value: &'a Json, key: &str) -> Option<&'a str> {
    value.get(key).and_then(Json::as_str)
}

fn bool_field(value: &Json, key: &str) -> Option<bool> {
    value.get(key).and_then(Json::as_bool)
}

fn u64_field(value: &Json, key: &str) -> Option<u64> {
    value.get(key).and_then(Json::as_u64)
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

fn run_dir(state: &Path, run_id: &str) -> PathBuf {
    let dir = state.join("runs").join(run_id);
    assert!(dir.is_dir(), "missing run dir {}", dir.display());
    dir
}

fn verify_cert(state: &Path, extra: &[&str], env: &[(&str, &str)]) -> Output {
    let state_text = state.to_str().unwrap();
    let mut args = vec![
        "verify",
        CERT,
        "--state-dir",
        state_text,
        "--json",
        "--quiet",
    ];
    args.extend_from_slice(extra);
    run(&args, env)
}

fn event_ids_from_events_doc(doc: &Json) -> Vec<String> {
    doc.get("events")
        .and_then(Json::as_array)
        .map(|events| {
            events
                .iter()
                .filter_map(|event| str_field(event, "event_id").map(str::to_string))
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

// ---------------------------------------------------------------------------
// T11.134.8 — bounded retention
// ---------------------------------------------------------------------------

#[test]
fn t11_134_8_retention_is_bounded_configurable_and_protects_active_latest_and_sources() {
    // Create four completed runs and verify explicit deterministic pruning.
    let state = temp_dir("retention");
    let state_text = state.to_str().unwrap().to_string();
    let mut ids: Vec<String> = Vec::new();
    for _ in 0..4 {
        let out = verify_cert(&state, &["--recompute"], &[]);
        assert_eq!(out.code, 0, "stderr: {}", out.stderr);
        let doc = parse_json(&out.stdout);
        ids.push(str_field(&doc, "run_id").unwrap().to_string());
    }
    assert_eq!(run_dirs(&state).len(), 4);

    let dry = run(
        &[
            "runs",
            "prune",
            "--retain",
            "2",
            "--dry-run",
            "--state-dir",
            &state_text,
            "--json",
        ],
        &[],
    );
    assert_eq!(dry.code, 0, "stderr: {}", dry.stderr);
    let dry_doc = parse_json(&dry.stdout);
    validate_schema("schemas/tekmerion.run-prune.v1.json", &dry_doc);
    assert_eq!(bool_field(&dry_doc, "dry_run"), Some(true));
    assert_eq!(u64_field(&dry_doc, "runs_before"), Some(4));
    assert_eq!(u64_field(&dry_doc, "removed"), Some(2));
    assert_eq!(u64_field(&dry_doc, "runs_after"), Some(2));
    assert_eq!(bool_field(&dry_doc, "within_bounds"), Some(true));
    assert_eq!(run_dirs(&state).len(), 4, "dry-run must not delete runs");
    let removed_ids: Vec<String> = dry_doc
        .get("removed_run_ids")
        .and_then(Json::as_array)
        .map(|items| {
            items
                .iter()
                .filter_map(Json::as_str)
                .map(str::to_string)
                .collect()
        })
        .unwrap_or_default();
    assert_eq!(removed_ids.len(), 2);
    assert!(removed_ids.contains(&ids[0]));
    assert!(removed_ids.contains(&ids[1]));

    let pruned = run(
        &[
            "runs",
            "prune",
            "--retain",
            "2",
            "--state-dir",
            &state_text,
            "--json",
        ],
        &[],
    );
    assert_eq!(pruned.code, 0, "stderr: {}", pruned.stderr);
    let pruned_doc = parse_json(&pruned.stdout);
    validate_schema("schemas/tekmerion.run-prune.v1.json", &pruned_doc);
    assert_eq!(bool_field(&pruned_doc, "dry_run"), Some(false));
    assert_eq!(u64_field(&pruned_doc, "removed"), Some(2));
    assert_eq!(run_dirs(&state).len(), 2);
    assert!(run_dir(&state, &ids[3]).is_dir(), "newest run is protected");
    assert!(run_dir(&state, &ids[2]).is_dir());

    // Automatic bounded retention via TEKMERION_RUN_RETENTION on run creation.
    let env_state = temp_dir("retention-env");
    for _ in 0..4 {
        let out = verify_cert(
            &env_state,
            &["--recompute"],
            &[("TEKMERION_RUN_RETENTION", "2")],
        );
        assert_eq!(out.code, 0, "stderr: {}", out.stderr);
    }
    assert!(
        run_dirs(&env_state).len() <= 2,
        "retention env bound was not applied: {:?}",
        run_dirs(&env_state)
    );

    // Active (paused) and the newest run are protected; when only protected runs
    // remain the bound is reported as exceeded instead of destroying them.
    let protect_state = temp_dir("retention-protect");
    let protect_text = protect_state.to_str().unwrap().to_string();
    let paused = run(
        &[
            "verify",
            CERT,
            "--state-dir",
            &protect_text,
            "--pause-after",
            "parse",
            "--json",
            "--quiet",
        ],
        &[],
    );
    assert_eq!(paused.code, 0, "stderr: {}", paused.stderr);
    let paused_doc = parse_json(&paused.stdout);
    let paused_id = str_field(&paused_doc, "run_id").unwrap().to_string();
    let completed = verify_cert(&protect_state, &["--recompute"], &[]);
    assert_eq!(completed.code, 0, "stderr: {}", completed.stderr);
    let completed_id = str_field(&parse_json(&completed.stdout), "run_id")
        .unwrap()
        .to_string();
    let protect = run(
        &[
            "runs",
            "prune",
            "--retain",
            "1",
            "--state-dir",
            &protect_text,
            "--json",
        ],
        &[],
    );
    assert_eq!(protect.code, 0, "stderr: {}", protect.stderr);
    let protect_doc = parse_json(&protect.stdout);
    validate_schema("schemas/tekmerion.run-prune.v1.json", &protect_doc);
    assert_eq!(u64_field(&protect_doc, "removed"), Some(0));
    assert_eq!(bool_field(&protect_doc, "within_bounds"), Some(false));
    let protected = protect_doc
        .get("protected")
        .and_then(Json::as_array)
        .unwrap();
    assert!(protected.iter().any(|item| {
        str_field(item, "run_id") == Some(paused_id.as_str())
            && str_field(item, "reason") == Some("active")
    }));
    assert!(protected.iter().any(|item| {
        str_field(item, "run_id") == Some(completed_id.as_str())
            && str_field(item, "reason") == Some("latest")
    }));
    assert!(run_dir(&protect_state, &paused_id).is_dir());
    assert!(run_dir(&protect_state, &completed_id).is_dir());

    // Reuse sources are protected while referenced; deleting a source manually
    // makes subsequent reuse fail closed with an explicit reason.
    let source_state = temp_dir("retention-source");
    let source_text = source_state.to_str().unwrap().to_string();
    let first = verify_cert(&source_state, &[], &[]);
    assert_eq!(first.code, 0, "stderr: {}", first.stderr);
    let source_id = str_field(&parse_json(&first.stdout), "run_id")
        .unwrap()
        .to_string();
    let second = verify_cert(&source_state, &[], &[]);
    assert_eq!(second.code, 0, "stderr: {}", second.stderr);
    let second_doc = parse_json(&second.stdout);
    let reuse = second_doc.get("execution_reuse").unwrap();
    assert_eq!(str_field(reuse, "decision"), Some("reused"));
    assert_eq!(str_field(reuse, "source_run_id"), Some(source_id.as_str()));
    let prune_source = run(
        &[
            "runs",
            "prune",
            "--retain",
            "1",
            "--dry-run",
            "--state-dir",
            &source_text,
            "--json",
        ],
        &[],
    );
    assert_eq!(prune_source.code, 0, "stderr: {}", prune_source.stderr);
    let prune_source_doc = parse_json(&prune_source.stdout);
    assert_eq!(u64_field(&prune_source_doc, "removed"), Some(0));
    assert!(prune_source_doc
        .get("protected")
        .and_then(Json::as_array)
        .unwrap()
        .iter()
        .any(|item| {
            str_field(item, "run_id") == Some(source_id.as_str())
                && str_field(item, "reason") == Some("reuse-source")
        }));
    // Simulate an external/forced deletion of the source run.
    fs::remove_dir_all(run_dir(&source_state, &source_id)).unwrap();
    let third = verify_cert(&source_state, &[], &[]);
    assert_eq!(third.code, 0, "stderr: {}", third.stderr);
    let third_doc = parse_json(&third.stdout);
    let third_reuse = third_doc.get("execution_reuse").unwrap();
    assert_eq!(str_field(third_reuse, "decision"), Some("recomputed"));
    let reasons = reasons_text(third_reuse);
    assert!(
        reasons.contains("no longer present") || reasons.contains("pruned"),
        "missing-source reuse reason not explicit: {reasons}"
    );

    let _ = fs::remove_dir_all(&state);
    let _ = fs::remove_dir_all(&env_state);
    let _ = fs::remove_dir_all(&protect_state);
    let _ = fs::remove_dir_all(&source_state);
}

// ---------------------------------------------------------------------------
// T11.134.8 — crash consistency, truncation, partial meta, missing result
// ---------------------------------------------------------------------------

#[test]
fn t11_134_8_journal_truncation_partial_meta_missing_result_and_bounds_fail_closed() {
    // 1. Truncated final journal line.
    let state = temp_dir("truncated");
    let state_text = state.to_str().unwrap().to_string();
    let first = verify_cert(&state, &[], &[]);
    assert_eq!(first.code, 0, "stderr: {}", first.stderr);
    let run_id = str_field(&parse_json(&first.stdout), "run_id")
        .unwrap()
        .to_string();
    let dir = run_dir(&state, &run_id);
    let journal_path = dir.join("events.ndjson");
    let original_journal = fs::read_to_string(&journal_path).unwrap();
    let original_events = original_journal.lines().count();
    let mut truncated = original_journal.clone();
    truncated.push_str("{\"schema\":\"tekmerion.execution-event/1\",\"event\":\"run");
    fs::write(&journal_path, truncated).unwrap();

    let status = run(
        &[
            "runs",
            "status",
            &run_id,
            "--state-dir",
            &state_text,
            "--json",
        ],
        &[],
    );
    assert_eq!(status.code, 0, "stderr: {}", status.stderr);
    let status_doc = parse_json(&status.stdout);
    validate_schema("schemas/tekmerion.run-status.v1.json", &status_doc);
    assert_eq!(str_field(&status_doc, "journal_status"), Some("truncated"));
    assert_eq!(bool_field(&status_doc, "authoritative"), Some(false));
    assert_eq!(status_doc.get("verdict"), Some(&Json::Null));
    assert_eq!(str_field(&status_doc, "recorded_verdict"), Some("verified"));
    assert_eq!(
        u64_field(&status_doc, "complete_line_count"),
        Some(original_events as u64)
    );
    assert!(status_doc
        .get("unavailable")
        .and_then(|u| u.get("verdict"))
        .and_then(Json::as_str)
        .is_some_and(|reason| reason.contains("truncated")));

    let inspect = run(
        &[
            "runs",
            "inspect",
            &run_id,
            "--events",
            "--replay",
            "--state-dir",
            &state_text,
            "--json",
        ],
        &[],
    );
    assert_eq!(inspect.code, 0, "stderr: {}", inspect.stderr);
    let inspect_doc = parse_json(&inspect.stdout);
    assert_eq!(str_field(&inspect_doc, "journal_status"), Some("truncated"));
    assert_eq!(bool_field(&inspect_doc, "authoritative"), Some(false));
    assert_eq!(inspect_doc.get("verdict"), Some(&Json::Null));
    assert_eq!(
        inspect_doc
            .get("replay_matches_result")
            .and_then(|v| v.get("match"))
            .and_then(Json::as_bool),
        Some(false)
    );
    assert_eq!(
        inspect_doc
            .get("events")
            .and_then(Json::as_array)
            .map(|events| events.len()),
        Some(original_events)
    );
    assert!(inspect_doc
        .get("reconstructed")
        .and_then(|r| r.get("phases"))
        .and_then(Json::as_array)
        .is_some_and(|phases| !phases.is_empty()));

    let explain = run(
        &[
            "runs",
            "explain",
            &run_id,
            "--state-dir",
            &state_text,
            "--json",
        ],
        &[],
    );
    assert_eq!(explain.code, 0, "stderr: {}", explain.stderr);
    let explain_doc = parse_json(&explain.stdout);
    validate_schema("schemas/tekmerion.run-explain.v1.json", &explain_doc);
    assert_eq!(str_field(&explain_doc, "journal_status"), Some("truncated"));
    assert_eq!(explain_doc.get("verdict"), Some(&Json::Null));
    assert!(explain_doc
        .get("unavailable")
        .and_then(|u| u.get("verdict"))
        .and_then(Json::as_str)
        .is_some_and(|reason| reason.contains("truncated")));

    let replay = run(
        &[
            "runs",
            "replay",
            &run_id,
            "--state-dir",
            &state_text,
            "--json",
        ],
        &[],
    );
    assert_eq!(replay.code, 0, "stderr: {}", replay.stderr);
    let replay_doc = parse_json(&replay.stdout);
    assert_eq!(str_field(&replay_doc, "journal_status"), Some("truncated"));
    assert_eq!(bool_field(&replay_doc, "authoritative"), Some(false));
    assert_eq!(
        replay_doc
            .get("comparison")
            .and_then(|c| c.get("match"))
            .and_then(Json::as_bool),
        Some(false)
    );

    // Reuse fails closed on truncated journal and recomputes.
    let after_truncated = verify_cert(&state, &[], &[]);
    assert_eq!(
        after_truncated.code, 0,
        "stderr: {}",
        after_truncated.stderr
    );
    let after_doc = parse_json(&after_truncated.stdout);
    let reuse = after_doc.get("execution_reuse").unwrap();
    assert_eq!(str_field(reuse, "decision"), Some("recomputed"));
    let reasons = reasons_text(reuse);
    assert!(
        reasons.contains("truncated") || reasons.contains("integrity"),
        "truncated journal reuse reasons: {reasons}"
    );

    // 2. Missing result.json on a completed run.
    let missing_state = temp_dir("missing-result");
    let missing_text = missing_state.to_str().unwrap().to_string();
    let missing_first = verify_cert(&missing_state, &[], &[]);
    assert_eq!(missing_first.code, 0, "stderr: {}", missing_first.stderr);
    let missing_id = str_field(&parse_json(&missing_first.stdout), "run_id")
        .unwrap()
        .to_string();
    fs::remove_file(run_dir(&missing_state, &missing_id).join("result.json")).unwrap();
    let missing_status = run(
        &[
            "runs",
            "status",
            &missing_id,
            "--state-dir",
            &missing_text,
            "--json",
        ],
        &[],
    );
    assert_eq!(missing_status.code, 0, "stderr: {}", missing_status.stderr);
    let missing_status_doc = parse_json(&missing_status.stdout);
    validate_schema("schemas/tekmerion.run-status.v1.json", &missing_status_doc);
    assert_eq!(
        str_field(&missing_status_doc, "journal_status"),
        Some("missing-result")
    );
    assert_eq!(
        bool_field(&missing_status_doc, "authoritative"),
        Some(false)
    );
    assert_eq!(missing_status_doc.get("verdict"), Some(&Json::Null));
    assert_eq!(
        bool_field(&missing_status_doc, "result_present"),
        Some(false)
    );
    let missing_reuse = verify_cert(&missing_state, &[], &[]);
    assert_eq!(missing_reuse.code, 0, "stderr: {}", missing_reuse.stderr);
    let missing_reuse_doc = parse_json(&missing_reuse.stdout);
    let reuse = missing_reuse_doc.get("execution_reuse").unwrap();
    assert_eq!(str_field(reuse, "decision"), Some("recomputed"));
    assert!(
        reasons_text(reuse).contains("missing-result") || reasons_text(reuse).contains("integrity"),
        "missing-result reuse reasons: {}",
        reasons_text(reuse)
    );

    // 3. Partial/corrupt meta.json is detected; status/inspect/explain still
    // reconstruct available events with explicit corruption, never a verdict.
    let meta_state = temp_dir("partial-meta");
    let meta_text = meta_state.to_str().unwrap().to_string();
    let meta_first = verify_cert(&meta_state, &[], &[]);
    assert_eq!(meta_first.code, 0, "stderr: {}", meta_first.stderr);
    let meta_id = str_field(&parse_json(&meta_first.stdout), "run_id")
        .unwrap()
        .to_string();
    let meta_path = run_dir(&meta_state, &meta_id).join("meta.json");
    let meta_bytes = fs::read(&meta_path).unwrap();
    fs::write(&meta_path, &meta_bytes[..meta_bytes.len() / 2]).unwrap();

    let meta_status = run(
        &[
            "runs",
            "status",
            &meta_id,
            "--state-dir",
            &meta_text,
            "--json",
        ],
        &[],
    );
    assert_eq!(meta_status.code, 0, "stderr: {}", meta_status.stderr);
    let meta_status_doc = parse_json(&meta_status.stdout);
    validate_schema("schemas/tekmerion.run-status.v1.json", &meta_status_doc);
    assert_eq!(str_field(&meta_status_doc, "meta_status"), Some("corrupt"));
    assert_eq!(
        str_field(&meta_status_doc, "journal_status"),
        Some("corrupt")
    );
    assert_eq!(bool_field(&meta_status_doc, "authoritative"), Some(false));
    assert_eq!(meta_status_doc.get("verdict"), Some(&Json::Null));

    let meta_inspect = run(
        &[
            "runs",
            "inspect",
            &meta_id,
            "--events",
            "--replay",
            "--state-dir",
            &meta_text,
            "--json",
        ],
        &[],
    );
    assert_eq!(meta_inspect.code, 0, "stderr: {}", meta_inspect.stderr);
    let meta_inspect_doc = parse_json(&meta_inspect.stdout);
    assert_eq!(str_field(&meta_inspect_doc, "meta_status"), Some("corrupt"));
    assert_eq!(bool_field(&meta_inspect_doc, "authoritative"), Some(false));
    assert_eq!(meta_inspect_doc.get("verdict"), Some(&Json::Null));
    assert!(str_field(&meta_inspect_doc, "meta_error").is_some());

    let meta_explain = run(
        &[
            "runs",
            "explain",
            &meta_id,
            "--state-dir",
            &meta_text,
            "--json",
        ],
        &[],
    );
    assert_eq!(meta_explain.code, 0, "stderr: {}", meta_explain.stderr);
    let meta_explain_doc = parse_json(&meta_explain.stdout);
    validate_schema("schemas/tekmerion.run-explain.v1.json", &meta_explain_doc);
    assert_eq!(str_field(&meta_explain_doc, "meta_status"), Some("corrupt"));
    assert_eq!(meta_explain_doc.get("verdict"), Some(&Json::Null));

    // Reuse fails closed when the corrupt directory makes the state unreadable.
    let meta_reuse = verify_cert(&meta_state, &[], &[]);
    assert_eq!(meta_reuse.code, 0, "stderr: {}", meta_reuse.stderr);
    let meta_reuse_doc = parse_json(&meta_reuse.stdout);
    let reuse = meta_reuse_doc.get("execution_reuse").unwrap();
    assert_eq!(str_field(reuse, "decision"), Some("recomputed"));
    let reasons = reasons_text(reuse);
    assert!(
        reasons.contains("could not be fully read")
            || reasons.contains("corrupt")
            || reasons.contains("integrity"),
        "corrupt-meta reuse reasons: {reasons}"
    );

    // 4. Bounded journal size: appends beyond the bound fail closed explicitly,
    // the checker verdict still comes from the result, but the journal is
    // incomplete and is not authoritative evidence.
    let bound_state = temp_dir("journal-bound");
    let bound_text = bound_state.to_str().unwrap().to_string();
    let bound = verify_cert(&bound_state, &[], &[("TEKMERION_JOURNAL_MAX_BYTES", "400")]);
    assert_eq!(bound.code, 0, "stderr: {}", bound.stderr);
    let bound_doc = parse_json(&bound.stdout);
    let bound_id = str_field(&bound_doc, "run_id").unwrap().to_string();
    assert_eq!(str_field(&bound_doc, "verdict"), Some("verified"));
    let bound_status = run(
        &[
            "runs",
            "status",
            &bound_id,
            "--state-dir",
            &bound_text,
            "--json",
        ],
        &[],
    );
    assert_eq!(bound_status.code, 0, "stderr: {}", bound_status.stderr);
    let bound_status_doc = parse_json(&bound_status.stdout);
    validate_schema("schemas/tekmerion.run-status.v1.json", &bound_status_doc);
    assert_eq!(
        str_field(&bound_status_doc, "journal_status"),
        Some("incomplete")
    );
    assert_eq!(bool_field(&bound_status_doc, "authoritative"), Some(false));
    assert_eq!(bound_status_doc.get("verdict"), Some(&Json::Null));

    let _ = fs::remove_dir_all(&state);
    let _ = fs::remove_dir_all(&missing_state);
    let _ = fs::remove_dir_all(&meta_state);
    let _ = fs::remove_dir_all(&bound_state);
}

// ---------------------------------------------------------------------------
// T11.134.8 — stable event identity, incremental retrieval, reconstruction
// ---------------------------------------------------------------------------

#[test]
fn t11_134_8_event_identities_incremental_retrieval_and_reconstruction() {
    let state = temp_dir("events");
    let state_text = state.to_str().unwrap().to_string();
    let first = verify_cert(&state, &[], &[]);
    assert_eq!(first.code, 0, "stderr: {}", first.stderr);
    let run_id = str_field(&parse_json(&first.stdout), "run_id")
        .unwrap()
        .to_string();
    let dir = run_dir(&state, &run_id);
    let journal = fs::read_to_string(dir.join("events.ndjson")).unwrap();
    let mut journal_ids: Vec<String> = Vec::new();
    for (index, line) in journal.lines().enumerate() {
        let event = parse_json(line);
        validate_schema("schemas/tekmerion.execution-event.v1.json", &event);
        let event_id = str_field(&event, "event_id")
            .unwrap_or_else(|| panic!("event {index} missing event_id"))
            .to_string();
        assert!(event_id.starts_with("ev-") && event_id.len() == 19);
        assert_eq!(u64_field(&event, "sequence"), Some(index as u64));
        journal_ids.push(event_id);
    }
    let unique: BTreeSet<String> = journal_ids.iter().cloned().collect();
    assert_eq!(unique.len(), journal_ids.len());

    let poll1 = run(
        &[
            "runs",
            "events",
            &run_id,
            "--state-dir",
            &state_text,
            "--json",
        ],
        &[],
    );
    assert_eq!(poll1.code, 0, "stderr: {}", poll1.stderr);
    let poll1_doc = parse_json(&poll1.stdout);
    validate_schema("schemas/tekmerion.run-events.v1.json", &poll1_doc);
    assert_eq!(str_field(&poll1_doc, "journal_status"), Some("complete"));
    assert_eq!(bool_field(&poll1_doc, "authoritative"), Some(true));
    let poll1_ids = event_ids_from_events_doc(&poll1_doc);
    assert_eq!(poll1_ids, journal_ids);
    let next_sequence = u64_field(&poll1_doc, "next_sequence").unwrap();
    assert_eq!(next_sequence, journal_ids.len() as u64);
    assert_eq!(
        str_field(&poll1_doc, "last_event_id"),
        journal_ids.last().map(String::as_str)
    );

    let poll2 = run(
        &[
            "runs",
            "events",
            &run_id,
            "--state-dir",
            &state_text,
            "--json",
        ],
        &[],
    );
    assert_eq!(poll2.code, 0, "stderr: {}", poll2.stderr);
    let poll2_doc = parse_json(&poll2.stdout);
    assert_eq!(event_ids_from_events_doc(&poll2_doc), poll1_ids);
    assert_eq!(poll2.stdout, poll1.stdout, "repeated poll is deterministic");

    // Incremental retrieval with next_sequence returns no duplicate payloads.
    let since_next = run(
        &[
            "runs",
            "events",
            &run_id,
            "--since",
            &next_sequence.to_string(),
            "--state-dir",
            &state_text,
            "--json",
        ],
        &[],
    );
    assert_eq!(since_next.code, 0, "stderr: {}", since_next.stderr);
    let since_next_doc = parse_json(&since_next.stdout);
    assert_eq!(u64_field(&since_next_doc, "returned_count"), Some(0));
    assert_eq!(
        since_next_doc
            .get("events")
            .and_then(Json::as_array)
            .map(|items| items.len()),
        Some(0)
    );
    let since_one = run(
        &[
            "runs",
            "events",
            &run_id,
            "--since",
            "1",
            "--state-dir",
            &state_text,
            "--json",
        ],
        &[],
    );
    assert_eq!(since_one.code, 0, "stderr: {}", since_one.stderr);
    let since_one_doc = parse_json(&since_one.stdout);
    let since_one_ids = event_ids_from_events_doc(&since_one_doc);
    assert_eq!(since_one_ids.len(), journal_ids.len() - 1);
    assert_eq!(&since_one_ids[..], &journal_ids[1..]);
    let since_set: BTreeSet<String> = since_one_ids.iter().cloned().collect();
    assert_eq!(since_set.len(), since_one_ids.len());

    // Reconstructable summaries.
    let status = run(
        &[
            "runs",
            "status",
            &run_id,
            "--state-dir",
            &state_text,
            "--json",
        ],
        &[],
    );
    assert_eq!(status.code, 0, "stderr: {}", status.stderr);
    let status_doc = parse_json(&status.stdout);
    validate_schema("schemas/tekmerion.run-status.v1.json", &status_doc);
    assert_eq!(str_field(&status_doc, "journal_status"), Some("complete"));
    assert_eq!(bool_field(&status_doc, "authoritative"), Some(true));
    assert_eq!(str_field(&status_doc, "verdict"), Some("verified"));
    let reconstructed = status_doc.get("reconstructed").expect("reconstructed");
    assert!(reconstructed
        .get("phases")
        .and_then(Json::as_array)
        .is_some_and(|phases| !phases.is_empty()));
    assert!(reconstructed
        .get("achievements")
        .and_then(Json::as_array)
        .is_some_and(|items| !items.is_empty()));
    assert_eq!(
        reconstructed
            .get("verdict")
            .and_then(|v| v.get("authoritative"))
            .and_then(Json::as_bool),
        Some(true)
    );

    let explain = run(
        &[
            "runs",
            "explain",
            &run_id,
            "--state-dir",
            &state_text,
            "--json",
        ],
        &[],
    );
    assert_eq!(explain.code, 0, "stderr: {}", explain.stderr);
    let explain_doc = parse_json(&explain.stdout);
    validate_schema("schemas/tekmerion.run-explain.v1.json", &explain_doc);
    assert_eq!(str_field(&explain_doc, "journal_status"), Some("complete"));
    assert_eq!(bool_field(&explain_doc, "authoritative"), Some(true));
    assert_eq!(str_field(&explain_doc, "verdict"), Some("verified"));
    assert_eq!(
        explain_doc
            .get("phase_timeline")
            .and_then(|p| p.get("available"))
            .and_then(Json::as_bool),
        Some(true)
    );
    assert!(explain_doc.get("reconstructed").is_some());

    let inspect = run(
        &[
            "runs",
            "inspect",
            &run_id,
            "--events",
            "--replay",
            "--state-dir",
            &state_text,
            "--json",
        ],
        &[],
    );
    assert_eq!(inspect.code, 0, "stderr: {}", inspect.stderr);
    let inspect_doc = parse_json(&inspect.stdout);
    assert_eq!(str_field(&inspect_doc, "journal_status"), Some("complete"));
    assert_eq!(bool_field(&inspect_doc, "authoritative"), Some(true));
    assert_eq!(str_field(&inspect_doc, "verdict"), Some("verified"));
    assert!(inspect_doc.get("reconstructed").is_some());
    assert_eq!(
        inspect_doc
            .get("replay_matches_result")
            .and_then(|v| v.get("match"))
            .and_then(Json::as_bool),
        Some(true)
    );

    let _ = fs::remove_dir_all(&state);
}

// ---------------------------------------------------------------------------
// T11.134.8 — event success never substitutes for authoritative evidence
// ---------------------------------------------------------------------------

#[test]
fn t11_134_8_forged_event_success_without_result_or_evidence_is_not_verified() {
    let state = temp_dir("forged-event");
    let run_id = "run-forged-event";
    let dir = state.join("runs").join(run_id);
    fs::create_dir_all(&dir).unwrap();
    let spec = Json::object([("forged", Json::Bool(true))]);
    let spec_digest = sha256::hex(json::encode(&spec).as_bytes());
    let input_digest = "f".repeat(64);
    let meta = Json::object([
        ("schema", Json::Str("tekmerion.run-meta/1".to_string())),
        ("run_id", Json::Str(run_id.to_string())),
        ("correlation_id", Json::Str("corr-forged".to_string())),
        ("operation", Json::Str("verify".to_string())),
        ("target", Json::Str("forged.cert".to_string())),
        ("target_kind", Json::Str("certificate".to_string())),
        ("input_digest", Json::Str(input_digest.clone())),
        ("spec_digest", Json::Str(spec_digest.clone())),
        ("started_unix_ms", Json::Num(1.0)),
        ("updated_unix_ms", Json::Num(1.0)),
        ("status", Json::Str("completed".to_string())),
        ("verdict", Json::Str("verified".to_string())),
        ("exit_code", Json::Num(0.0)),
        ("pid", Json::Num(1.0)),
        ("tool_version", Json::Str("forged-test".to_string())),
        ("spec", spec.clone()),
        ("reused_from", Json::Null),
    ]);
    fs::write(dir.join("meta.json"), format!("{}\n", json::encode(&meta))).unwrap();
    let mut metrics = BTreeMap::new();
    metrics.insert(
        "verdict".to_string(),
        Json::object([
            ("verdict", Json::Str("verified".to_string())),
            ("reason_code", Json::Str("verified".to_string())),
        ]),
    );
    let event = ExecutionEvent {
        schema_version: EXECUTION_EVENT_SCHEMA_VERSION,
        event: "verdict".to_string(),
        run_id: run_id.to_string(),
        correlation_id: "corr-forged".to_string(),
        sequence: 0,
        phase: "finalize".to_string(),
        obligation_id: None,
        target: Some("forged.cert".to_string()),
        elapsed_ms: 1.0,
        progress: Progress::unavailable("forged event"),
        eta: Eta::unavailable("forged event"),
        resources: Resources::sample(),
        metrics,
        error: None,
        detail: Some("forged success event".to_string()),
    };
    let event_json = event.to_json();
    validate_schema("schemas/tekmerion.execution-event.v1.json", &event_json);
    fs::write(
        dir.join("events.ndjson"),
        format!("{}\n", json::encode(&event_json)),
    )
    .unwrap();

    let state_text = state.to_str().unwrap().to_string();
    let status = run(
        &[
            "runs",
            "status",
            run_id,
            "--state-dir",
            &state_text,
            "--json",
        ],
        &[],
    );
    assert_eq!(status.code, 0, "stderr: {}", status.stderr);
    let status_doc = parse_json(&status.stdout);
    validate_schema("schemas/tekmerion.run-status.v1.json", &status_doc);
    assert_eq!(
        str_field(&status_doc, "journal_status"),
        Some("missing-result")
    );
    assert_eq!(bool_field(&status_doc, "authoritative"), Some(false));
    assert_eq!(status_doc.get("verdict"), Some(&Json::Null));
    assert_ne!(str_field(&status_doc, "verdict"), Some("verified"));
    assert_eq!(bool_field(&status_doc, "result_present"), Some(false));

    let explain = run(
        &[
            "runs",
            "explain",
            run_id,
            "--state-dir",
            &state_text,
            "--json",
        ],
        &[],
    );
    assert_eq!(explain.code, 0, "stderr: {}", explain.stderr);
    let explain_doc = parse_json(&explain.stdout);
    validate_schema("schemas/tekmerion.run-explain.v1.json", &explain_doc);
    assert_eq!(explain_doc.get("verdict"), Some(&Json::Null));
    assert_eq!(
        str_field(&explain_doc, "journal_status"),
        Some("missing-result")
    );

    let inspect = run(
        &[
            "runs",
            "inspect",
            run_id,
            "--events",
            "--replay",
            "--state-dir",
            &state_text,
            "--json",
        ],
        &[],
    );
    assert_eq!(inspect.code, 0, "stderr: {}", inspect.stderr);
    let inspect_doc = parse_json(&inspect.stdout);
    assert_eq!(inspect_doc.get("verdict"), Some(&Json::Null));
    assert_eq!(bool_field(&inspect_doc, "authoritative"), Some(false));
    assert_eq!(inspect_doc.get("result"), Some(&Json::Null));

    let replay = run(
        &[
            "runs",
            "replay",
            run_id,
            "--state-dir",
            &state_text,
            "--json",
        ],
        &[],
    );
    assert_eq!(replay.code, 0, "stderr: {}", replay.stderr);
    let replay_doc = parse_json(&replay.stdout);
    assert_eq!(bool_field(&replay_doc, "authoritative"), Some(false));
    assert_eq!(
        replay_doc
            .get("comparison")
            .and_then(|c| c.get("match"))
            .and_then(Json::as_bool),
        Some(false)
    );

    // Library-level reuse lookup must refuse the forged event-only run.
    let store = RunStore::new(&state);
    let request = ReuseRequest {
        operation: "verify",
        target: "forged.cert",
        target_kind: "certificate",
        input_digest: &input_digest,
        spec: &spec,
        spec_digest: &spec_digest,
    };
    match lookup_reuse(&store, &request) {
        ReuseLookup::Reusable(_) => panic!("forged event-only run must never be reusable"),
        ReuseLookup::Running { .. } => panic!("forged run is not running"),
        ReuseLookup::Recompute(plan) => {
            let reasons = plan.reasons.join(" | ");
            assert!(
                reasons.contains("missing-result")
                    || reasons.contains("journal completeness")
                    || reasons.contains("result.json is missing"),
                "unexpected recompute reasons: {reasons}"
            );
        }
    }

    let _ = fs::remove_dir_all(&state);
}

// ---------------------------------------------------------------------------
// T11.134.9 — schema compatibility policy conformance
// ---------------------------------------------------------------------------

#[test]
fn t11_134_9_schema_conformance_repo_passes_and_detects_invalid_contracts() {
    let repo = repo_root();
    let doc = schema_conformance::run_conformance(&repo, None);
    assert_eq!(
        doc.get("ok").and_then(Json::as_bool),
        Some(true),
        "{}",
        json::encode(&doc)
    );
    assert_eq!(doc.get("breaking_changes").and_then(Json::as_u64), Some(0));
    let count = doc.get("schema_count").and_then(Json::as_u64).unwrap_or(0);
    assert!(count >= 44, "expected all committed schemas, got {count}");
    let schemas = doc.get("schemas").and_then(Json::as_array).unwrap();
    assert!(schemas.iter().any(|item| {
        str_field(item, "filename") == Some("tekmerion.run-prune.v1.json")
            && str_field(item, "id") == Some("tekmerion.run-prune/1")
    }));
    for (filename, id) in [
        ("tekmerion.help.v1.json", "tekmerion.help/1"),
        ("tekmerion.search.v1.json", "tekmerion.search/1"),
        ("tekmerion.status.v1.json", "tekmerion.status/1"),
        ("tekmerion.inspect.v1.json", "tekmerion.inspect/1"),
        ("tekmerion.schema-list.v1.json", "tekmerion.schema-list/1"),
    ] {
        assert!(
            schemas
                .iter()
                .any(|item| str_field(item, "filename") == Some(filename)
                    && str_field(item, "id") == Some(id)),
            "missing committed schema {filename} / {id}"
        );
    }
    let engine = schemas
        .iter()
        .find(|item| str_field(item, "filename") == Some("tekmerion.engine-prediction.v1.json"))
        .expect("engine-prediction schema present");
    assert_eq!(bool_field(engine, "legacy_id_form"), Some(true));
    assert_eq!(
        str_field(engine, "id"),
        Some("tekmerion.engine-prediction.v1")
    );
    // The previous duplicate-key parse error is fixed, not hidden.
    let schema_list = run(&["schema", "--json"], &[]);
    assert_eq!(schema_list.code, 0, "stderr: {}", schema_list.stderr);
    let list_doc = parse_json(&schema_list.stdout);
    let engine_entry = list_doc
        .get("schemas")
        .and_then(Json::as_array)
        .unwrap()
        .iter()
        .find(|item| str_field(item, "filename") == Some("tekmerion.engine-prediction.v1.json"))
        .unwrap();
    assert_eq!(bool_field(engine_entry, "valid_json"), Some(true));
    assert_eq!(engine_entry.get("parse_error"), Some(&Json::Null));

    // Missing $id.
    let bad_missing = temp_dir("schema-missing-id");
    fs::create_dir_all(bad_missing.join("schemas")).unwrap();
    fs::write(
        bad_missing.join("schemas/tekmerion.bad.v1.json"),
        "{\"$schema\":\"https://json-schema.org/draft/2020-12/schema\",\"type\":\"object\"}\n",
    )
    .unwrap();
    let err = schema_conformance::load_schemas(&bad_missing).expect_err("missing $id must fail");
    assert!(err.iter().any(|message| message.contains("$id")), "{err:?}");

    // Duplicate $id across files.
    let bad_dup = temp_dir("schema-dup-id");
    fs::create_dir_all(bad_dup.join("schemas")).unwrap();
    let dup_body = "{\"$id\":\"tekmerion.dup/1\",\"$schema\":\"https://json-schema.org/draft/2020-12/schema\",\"type\":\"object\",\"properties\":{}}\n";
    fs::write(bad_dup.join("schemas/tekmerion.dup-a.v1.json"), dup_body).unwrap();
    fs::write(bad_dup.join("schemas/tekmerion.dup-b.v1.json"), dup_body).unwrap();
    let err = schema_conformance::load_schemas(&bad_dup).expect_err("duplicate $id must fail");
    assert!(
        err.iter().any(|message| message.contains("duplicate $id")),
        "{err:?}"
    );

    // Malformed id / version mismatch.
    let bad_version = temp_dir("schema-version");
    fs::create_dir_all(bad_version.join("schemas")).unwrap();
    fs::write(
        bad_version.join("schemas/tekmerion.mismatch.v1.json"),
        "{\"$id\":\"tekmerion.mismatch/2\",\"$schema\":\"https://json-schema.org/draft/2020-12/schema\",\"type\":\"object\",\"properties\":{}}\n",
    )
    .unwrap();
    let err =
        schema_conformance::load_schemas(&bad_version).expect_err("version mismatch must fail");
    assert!(
        err.iter()
            .any(|message| message.contains("does not match filename version")),
        "{err:?}"
    );

    // Duplicate JSON keys (strict parser) fail.
    let bad_dup_key = temp_dir("schema-dup-key");
    fs::create_dir_all(bad_dup_key.join("schemas")).unwrap();
    fs::write(
        bad_dup_key.join("schemas/tekmerion.keys.v1.json"),
        "{\"$id\":\"tekmerion.keys/1\",\"$id\":\"tekmerion.keys/1\",\"$schema\":\"x\",\"type\":\"object\"}\n",
    )
    .unwrap();
    let err = schema_conformance::load_schemas(&bad_dup_key).expect_err("duplicate key must fail");
    assert!(
        err.iter()
            .any(|message| message.contains("duplicate object key")),
        "{err:?}"
    );

    // Missing required capability schema fails consistency.
    let empty_repo = temp_dir("schema-missing-capability");
    fs::create_dir_all(empty_repo.join("schemas")).unwrap();
    let errors = schema_conformance::capabilities_consistency(&empty_repo, &[]);
    assert!(!errors.is_empty());
    assert!(
        errors
            .iter()
            .any(|message| message.contains("not present") || message.contains("does not exist")),
        "{errors:?}"
    );
}

#[test]
fn t11_134_9_schema_evolution_allows_additive_and_flags_breaking() {
    let old = parse_json(
        r#"{
          "schema":"tekmerion.demo/1",
          "$id":"tekmerion.demo/1",
          "$schema":"https://json-schema.org/draft/2020-12/schema",
          "type":"object",
          "additionalProperties":false,
          "required":["schema","kind"],
          "properties":{
            "schema":{"const":"tekmerion.demo/1","type":"string"},
            "kind":{"type":"string","enum":["a","b"]},
            "value":{"type":"integer"}
          }
        }"#,
    );
    let additive = parse_json(
        r#"{
          "schema":"tekmerion.demo/1",
          "$id":"tekmerion.demo/1",
          "$schema":"https://json-schema.org/draft/2020-12/schema",
          "type":"object",
          "additionalProperties":false,
          "required":["schema","kind"],
          "properties":{
            "schema":{"const":"tekmerion.demo/1","type":"string"},
            "kind":{"type":"string","enum":["a","b","c"]},
            "value":{"type":"integer"},
            "optional_note":{"type":["string","null"]}
          }
        }"#,
    );
    let changes = schema_conformance::check_evolution(&old, &additive);
    assert!(
        changes.iter().all(|change| !change.is_breaking()),
        "additive optional field/enum value must be allowed: {changes:?}"
    );
    assert!(changes
        .iter()
        .any(|change| change.severity == "additive" && change.detail.contains("optional_note")));
    assert!(changes
        .iter()
        .any(|change| change.severity == "additive" && change.detail.contains("enum value")));

    let enum_removed = parse_json(
        r#"{
          "$id":"tekmerion.demo/1","$schema":"https://json-schema.org/draft/2020-12/schema",
          "type":"object","required":["schema","kind"],
          "properties":{
            "schema":{"const":"tekmerion.demo/1","type":"string"},
            "kind":{"type":"string","enum":["a"]},
            "value":{"type":"integer"}
          }
        }"#,
    );
    let changes = schema_conformance::check_evolution(&old, &enum_removed);
    assert!(changes.iter().any(|change| change.is_breaking()
        && change.detail.contains("enum value")
        && change.detail.contains("\"b\"")));

    let required_removed = parse_json(
        r#"{
          "$id":"tekmerion.demo/1","$schema":"https://json-schema.org/draft/2020-12/schema",
          "type":"object","required":["schema"],
          "properties":{
            "schema":{"const":"tekmerion.demo/1","type":"string"},
            "kind":{"type":"string","enum":["a","b"]},
            "value":{"type":"integer"}
          }
        }"#,
    );
    let changes = schema_conformance::check_evolution(&old, &required_removed);
    assert!(
        changes
            .iter()
            .any(|change| change.is_breaking()
                && change.detail.contains("required property \"kind\""))
    );

    let new_required = parse_json(
        r#"{
          "$id":"tekmerion.demo/1","$schema":"https://json-schema.org/draft/2020-12/schema",
          "type":"object","required":["schema","kind","extra"],
          "properties":{
            "schema":{"const":"tekmerion.demo/1","type":"string"},
            "kind":{"type":"string","enum":["a","b"]},
            "value":{"type":"integer"},
            "extra":{"type":"string"}
          }
        }"#,
    );
    let changes = schema_conformance::check_evolution(&old, &new_required);
    assert!(changes
        .iter()
        .any(|change| change.is_breaking()
            && change.detail.contains("new required property \"extra\"")));

    let property_removed = parse_json(
        r#"{
          "$id":"tekmerion.demo/1","$schema":"https://json-schema.org/draft/2020-12/schema",
          "type":"object","required":["schema","kind"],
          "properties":{
            "schema":{"const":"tekmerion.demo/1","type":"string"},
            "kind":{"type":"string","enum":["a","b"]}
          }
        }"#,
    );
    let changes = schema_conformance::check_evolution(&old, &property_removed);
    assert!(changes
        .iter()
        .any(|change| change.is_breaking() && change.detail.contains("property \"value\"")));

    let type_changed = parse_json(
        r#"{
          "$id":"tekmerion.demo/1","$schema":"https://json-schema.org/draft/2020-12/schema",
          "type":"object","required":["schema","kind"],
          "properties":{
            "schema":{"const":"tekmerion.demo/1","type":"string"},
            "kind":{"type":"string","enum":["a","b"]},
            "value":{"type":"string"}
          }
        }"#,
    );
    let changes = schema_conformance::check_evolution(&old, &type_changed);
    assert!(changes
        .iter()
        .any(|change| change.is_breaking() && change.detail.contains("type changed")));

    let id_changed = parse_json(
        r#"{
          "$id":"tekmerion.demo/2","$schema":"https://json-schema.org/draft/2020-12/schema",
          "type":"object","required":["schema","kind"],
          "properties":{
            "schema":{"const":"tekmerion.demo/1","type":"string"},
            "kind":{"type":"string","enum":["a","b"]},
            "value":{"type":"integer"}
          }
        }"#,
    );
    let changes = schema_conformance::check_evolution(&old, &id_changed);
    assert!(changes
        .iter()
        .any(|change| change.is_breaking() && change.detail.contains("$id")));
}

// ---------------------------------------------------------------------------
// T11.134.10 — bounded end-to-end execution lifecycle
// ---------------------------------------------------------------------------

#[test]
fn t11_134_10_end_to_end_execution_lifecycle() {
    let state = temp_dir("lifecycle");
    let state_text = state.to_str().unwrap().to_string();
    let cert_bytes_before = fs::read(repo_root().join(CERT)).unwrap();

    // 1. Discover: capabilities, search, schema.
    let caps = run(&["capabilities", "--json"], &[]);
    assert_eq!(caps.code, 0, "stderr: {}", caps.stderr);
    let caps_doc = parse_json(&caps.stdout);
    validate_schema("schemas/tekmerion.capabilities-cli.v1.json", &caps_doc);
    validate_schema("schemas/tekmerion.capabilities-result.v1.json", &caps_doc);
    let search = run(&["search", "bignum", "--json"], &[]);
    assert_eq!(search.code, 0, "stderr: {}", search.stderr);
    let search_doc = parse_json(&search.stdout);
    assert_eq!(str_field(&search_doc, "schema"), Some("tekmerion.search/1"));
    let schema_doc = run(&["schema", "tekmerion.execution-event/1", "--json"], &[]);
    assert_eq!(schema_doc.code, 0, "stderr: {}", schema_doc.stderr);
    assert_eq!(
        str_field(&parse_json(&schema_doc.stdout), "$id"),
        Some("tekmerion.execution-event/1")
    );

    // 2. Plan: read-only, no run created.
    let plan = run(
        &[
            "verify",
            CERT,
            "--state-dir",
            &state_text,
            "--plan",
            "--json",
            "--quiet",
        ],
        &[],
    );
    assert_eq!(plan.code, 0, "stderr: {}", plan.stderr);
    let plan_doc = parse_json(&plan.stdout);
    validate_schema("schemas/tekmerion.execution-plan.v1.json", &plan_doc);
    assert_eq!(bool_field(&plan_doc, "read_only"), Some(true));
    assert_eq!(bool_field(&plan_doc, "executed"), Some(false));
    assert_eq!(run_dirs(&state).len(), 0, "plan must not create a run");

    // 3. Fresh execution recorded in the journal.
    let fresh = verify_cert(&state, &[], &[]);
    assert_eq!(fresh.code, 0, "stderr: {}", fresh.stderr);
    let fresh_doc = parse_json(&fresh.stdout);
    validate_schema("schemas/tekmerion.completion-report.v1.json", &fresh_doc);
    validate_schema(
        "schemas/tekmerion.execution-reuse.v1.json",
        fresh_doc.get("execution_reuse").unwrap(),
    );
    assert_eq!(str_field(&fresh_doc, "verdict"), Some("verified"));
    assert_eq!(str_field(&fresh_doc, "outcome_class"), Some("VERIFIED"));
    assert!(fresh_doc
        .get("reused_from")
        .map(Json::is_null)
        .unwrap_or(true));
    assert_eq!(
        str_field(fresh_doc.get("execution_reuse").unwrap(), "decision"),
        Some("recomputed")
    );
    let fresh_id = str_field(&fresh_doc, "run_id").unwrap().to_string();
    assert_eq!(run_dirs(&state).len(), 1);

    // 4. Incremental events and bounded wait.
    let events1 = run(
        &[
            "runs",
            "events",
            &fresh_id,
            "--state-dir",
            &state_text,
            "--json",
        ],
        &[],
    );
    assert_eq!(events1.code, 0, "stderr: {}", events1.stderr);
    let events1_doc = parse_json(&events1.stdout);
    validate_schema("schemas/tekmerion.run-events.v1.json", &events1_doc);
    let first_ids = event_ids_from_events_doc(&events1_doc);
    assert!(!first_ids.is_empty());
    assert_eq!(
        first_ids.iter().cloned().collect::<BTreeSet<_>>().len(),
        first_ids.len(),
        "no duplicate event identities"
    );
    for event in events1_doc.get("events").and_then(Json::as_array).unwrap() {
        validate_schema("schemas/tekmerion.execution-event.v1.json", event);
    }
    let next_sequence = u64_field(&events1_doc, "next_sequence").unwrap();
    let events_incremental = run(
        &[
            "runs",
            "events",
            &fresh_id,
            "--since",
            &next_sequence.to_string(),
            "--state-dir",
            &state_text,
            "--json",
        ],
        &[],
    );
    assert_eq!(
        events_incremental.code, 0,
        "stderr: {}",
        events_incremental.stderr
    );
    let events_incremental_doc = parse_json(&events_incremental.stdout);
    assert_eq!(
        u64_field(&events_incremental_doc, "returned_count"),
        Some(0)
    );
    let wait = run(
        &[
            "runs",
            "wait",
            &fresh_id,
            "--timeout",
            "5s",
            "--state-dir",
            &state_text,
            "--json",
        ],
        &[],
    );
    assert_eq!(wait.code, 0, "stderr: {}", wait.stderr);
    let wait_doc = parse_json(&wait.stdout);
    validate_schema("schemas/tekmerion.run-wait.v1.json", &wait_doc);
    assert_eq!(str_field(&wait_doc, "outcome"), Some("completed"));
    assert_eq!(bool_field(&wait_doc, "terminal"), Some(true));
    assert_eq!(str_field(&wait_doc, "verdict"), Some("verified"));
    assert_eq!(str_field(&wait_doc, "journal_status"), Some("complete"));

    // 5. Inspect / explain.
    let inspect = run(
        &[
            "runs",
            "inspect",
            &fresh_id,
            "--events",
            "--replay",
            "--critical-path",
            "--state-dir",
            &state_text,
            "--json",
        ],
        &[],
    );
    assert_eq!(inspect.code, 0, "stderr: {}", inspect.stderr);
    let inspect_doc = parse_json(&inspect.stdout);
    assert_eq!(
        str_field(&inspect_doc, "schema"),
        Some("tekmerion.run-inspect/1")
    );
    assert_eq!(str_field(&inspect_doc, "journal_status"), Some("complete"));
    assert_eq!(bool_field(&inspect_doc, "authoritative"), Some(true));
    assert_eq!(str_field(&inspect_doc, "verdict"), Some("verified"));
    assert_eq!(
        inspect_doc
            .get("replay_matches_result")
            .and_then(|v| v.get("match"))
            .and_then(Json::as_bool),
        Some(true)
    );
    validate_schema(
        "schemas/tekmerion.critical-path.v1.json",
        inspect_doc.get("critical_path").unwrap(),
    );
    let explain = run(
        &[
            "runs",
            "explain",
            &fresh_id,
            "--critical-path",
            "--state-dir",
            &state_text,
            "--json",
        ],
        &[],
    );
    assert_eq!(explain.code, 0, "stderr: {}", explain.stderr);
    let explain_doc = parse_json(&explain.stdout);
    validate_schema("schemas/tekmerion.run-explain.v1.json", &explain_doc);
    assert_eq!(str_field(&explain_doc, "verdict"), Some("verified"));
    assert_eq!(str_field(&explain_doc, "journal_status"), Some("complete"));
    assert_eq!(bool_field(&explain_doc, "authoritative"), Some(true));
    assert_eq!(
        explain_doc
            .get("phase_timeline")
            .and_then(|p| p.get("available"))
            .and_then(Json::as_bool),
        Some(true)
    );

    // 6. Equivalent reuse -> REUSED with reused_from and complete journal.
    let reused = verify_cert(&state, &[], &[]);
    assert_eq!(reused.code, 0, "stderr: {}", reused.stderr);
    let reused_doc = parse_json(&reused.stdout);
    validate_schema("schemas/tekmerion.completion-report.v1.json", &reused_doc);
    validate_schema(
        "schemas/tekmerion.execution-reuse.v1.json",
        reused_doc.get("execution_reuse").unwrap(),
    );
    assert_eq!(str_field(&reused_doc, "outcome_class"), Some("REUSED"));
    assert_eq!(
        str_field(&reused_doc, "reused_from"),
        Some(fresh_id.as_str())
    );
    let reused_id = str_field(&reused_doc, "run_id").unwrap().to_string();
    assert_ne!(reused_id, fresh_id);
    let reuse_obj = reused_doc.get("execution_reuse").unwrap();
    assert_eq!(str_field(reuse_obj, "decision"), Some("reused"));
    assert_eq!(
        str_field(reuse_obj, "source_run_id"),
        Some(fresh_id.as_str())
    );
    let reused_events = run(
        &[
            "runs",
            "events",
            &reused_id,
            "--state-dir",
            &state_text,
            "--json",
        ],
        &[],
    );
    assert_eq!(reused_events.code, 0, "stderr: {}", reused_events.stderr);
    let reused_events_doc = parse_json(&reused_events.stdout);
    validate_schema("schemas/tekmerion.run-events.v1.json", &reused_events_doc);
    assert_eq!(
        str_field(&reused_events_doc, "journal_status"),
        Some("complete")
    );
    let reused_ids = event_ids_from_events_doc(&reused_events_doc);
    assert_eq!(
        reused_ids.iter().cloned().collect::<BTreeSet<_>>().len(),
        reused_ids.len()
    );

    // 7. Invalidation: changed option forces recomputation with a named diff.
    let option_changed = verify_cert(&state, &["--timeout", "5000"], &[]);
    assert_eq!(option_changed.code, 0, "stderr: {}", option_changed.stderr);
    let option_doc = parse_json(&option_changed.stdout);
    validate_schema("schemas/tekmerion.completion-report.v1.json", &option_doc);
    let option_reuse = option_doc.get("execution_reuse").unwrap();
    assert_eq!(str_field(option_reuse, "decision"), Some("recomputed"));
    assert_eq!(str_field(&option_doc, "outcome_class"), Some("VERIFIED"));
    assert!(option_doc
        .get("reused_from")
        .map(Json::is_null)
        .unwrap_or(true));
    assert_eq!(
        option_doc
            .get("run_id")
            .and_then(Json::as_str)
            .is_some_and(|id| id != fresh_id && id != reused_id),
        true
    );
    // Changed input target is recomputed, never silently reused.
    let other_input = run(
        &[
            "verify",
            OTHER_CERT,
            "--state-dir",
            &state_text,
            "--json",
            "--quiet",
        ],
        &[],
    );
    assert_eq!(other_input.code, 0, "stderr: {}", other_input.stderr);
    let other_doc = parse_json(&other_input.stdout);
    validate_schema("schemas/tekmerion.completion-report.v1.json", &other_doc);
    assert_eq!(str_field(&other_doc, "verdict"), Some("verified"));
    assert_eq!(
        str_field(other_doc.get("execution_reuse").unwrap(), "decision"),
        Some("recomputed")
    );

    // 8. Pause/resume with incremental retrieval and no duplicate payloads.
    let resume_state = temp_dir("lifecycle-resume");
    let resume_text = resume_state.to_str().unwrap().to_string();
    let paused = run(
        &[
            "verify",
            CERT,
            "--state-dir",
            &resume_text,
            "--pause-after",
            "parse",
            "--json",
            "--quiet",
        ],
        &[],
    );
    assert_eq!(paused.code, 0, "stderr: {}", paused.stderr);
    let paused_doc = parse_json(&paused.stdout);
    assert_eq!(
        str_field(&paused_doc, "schema"),
        Some("tekmerion.run-pause/1")
    );
    assert_eq!(str_field(&paused_doc, "status"), Some("paused"));
    let paused_id = str_field(&paused_doc, "run_id").unwrap().to_string();
    let paused_events = run(
        &[
            "runs",
            "events",
            &paused_id,
            "--state-dir",
            &resume_text,
            "--json",
        ],
        &[],
    );
    assert_eq!(paused_events.code, 0, "stderr: {}", paused_events.stderr);
    let paused_events_doc = parse_json(&paused_events.stdout);
    validate_schema("schemas/tekmerion.run-events.v1.json", &paused_events_doc);
    assert_eq!(
        str_field(&paused_events_doc, "journal_status"),
        Some("complete")
    );
    let paused_ids = event_ids_from_events_doc(&paused_events_doc);
    let paused_next = u64_field(&paused_events_doc, "next_sequence").unwrap();
    let paused_status = run(
        &[
            "runs",
            "status",
            &paused_id,
            "--state-dir",
            &resume_text,
            "--json",
        ],
        &[],
    );
    assert_eq!(paused_status.code, 0, "stderr: {}", paused_status.stderr);
    let paused_status_doc = parse_json(&paused_status.stdout);
    validate_schema("schemas/tekmerion.run-status.v1.json", &paused_status_doc);
    assert_eq!(str_field(&paused_status_doc, "status"), Some("paused"));
    assert_eq!(paused_status_doc.get("verdict"), Some(&Json::Null));

    let resumed = run(
        &[
            "runs",
            "resume",
            &paused_id,
            "--state-dir",
            &resume_text,
            "--json",
            "--quiet",
        ],
        &[],
    );
    assert_eq!(resumed.code, 0, "stderr: {}", resumed.stderr);
    let resumed_doc = parse_json(&resumed.stdout);
    validate_schema("schemas/tekmerion.completion-report.v1.json", &resumed_doc);
    assert_eq!(str_field(&resumed_doc, "verdict"), Some("verified"));
    assert_eq!(str_field(&resumed_doc, "run_id"), Some(paused_id.as_str()));

    let new_events = run(
        &[
            "runs",
            "events",
            &paused_id,
            "--since",
            &paused_next.to_string(),
            "--state-dir",
            &resume_text,
            "--json",
        ],
        &[],
    );
    assert_eq!(new_events.code, 0, "stderr: {}", new_events.stderr);
    let new_events_doc = parse_json(&new_events.stdout);
    validate_schema("schemas/tekmerion.run-events.v1.json", &new_events_doc);
    let new_ids = event_ids_from_events_doc(&new_events_doc);
    assert!(!new_ids.is_empty(), "resume appends new events");
    let paused_set: BTreeSet<String> = paused_ids.iter().cloned().collect();
    assert!(
        new_ids.iter().all(|id| !paused_set.contains(id)),
        "incremental retrieval returned duplicate payloads: {new_ids:?}"
    );
    assert_eq!(
        new_ids.iter().cloned().collect::<BTreeSet<_>>().len(),
        new_ids.len()
    );
    let resumed_inspect = run(
        &[
            "runs",
            "inspect",
            &paused_id,
            "--events",
            "--replay",
            "--state-dir",
            &resume_text,
            "--json",
        ],
        &[],
    );
    assert_eq!(
        resumed_inspect.code, 0,
        "stderr: {}",
        resumed_inspect.stderr
    );
    let resumed_inspect_doc = parse_json(&resumed_inspect.stdout);
    assert_eq!(
        str_field(&resumed_inspect_doc, "journal_status"),
        Some("complete")
    );
    assert_eq!(
        bool_field(&resumed_inspect_doc, "authoritative"),
        Some(true)
    );
    let all_resumed_ids = event_ids_from_events_doc(&resumed_inspect_doc);
    assert_eq!(
        all_resumed_ids
            .iter()
            .cloned()
            .collect::<BTreeSet<_>>()
            .len(),
        all_resumed_ids.len()
    );

    // 9. Timeout/cancel semantics stay bounded and fail-closed.
    let timeout_state = temp_dir("lifecycle-timeout");
    let timeout_text = timeout_state.to_str().unwrap().to_string();
    let timed = verify_cert(
        &timeout_state,
        &["--timeout", "30ms"],
        &[("TEKMERION_TEST_PHASE_DELAY_MS", "150")],
    );
    assert_eq!(timed.code, 8, "stderr: {}", timed.stderr);
    let timed_doc = parse_json(&timed.stdout);
    validate_schema("schemas/tekmerion.completion-report.v1.json", &timed_doc);
    assert_eq!(str_field(&timed_doc, "verdict"), Some("resource-exhausted"));
    let timed_id = str_field(&timed_doc, "run_id").unwrap().to_string();
    let timed_status = run(
        &[
            "runs",
            "status",
            &timed_id,
            "--state-dir",
            &timeout_text,
            "--json",
        ],
        &[],
    );
    assert_eq!(timed_status.code, 0, "stderr: {}", timed_status.stderr);
    let timed_status_doc = parse_json(&timed_status.stdout);
    validate_schema("schemas/tekmerion.run-status.v1.json", &timed_status_doc);
    assert_eq!(
        str_field(&timed_status_doc, "verdict"),
        Some("resource-exhausted")
    );
    assert_eq!(bool_field(&timed_status_doc, "authoritative"), Some(true));

    // 10. Evidence export/inspect and offline check independent of run state.
    let export = run(&["evidence", "export", CERT, "--json"], &[]);
    assert_eq!(export.code, 0, "stderr: {}", export.stderr);
    let export_doc = parse_json(&export.stdout);
    validate_schema("schemas/tekmerion.evidence-portable.v1.json", &export_doc);
    assert_eq!(
        bool_field(export_doc.get("integrity").unwrap(), "ok"),
        Some(true)
    );
    assert_eq!(bool_field(&export_doc, "verdict_issued"), Some(false));
    let payload = export_doc.get("payload").unwrap();
    assert_eq!(bool_field(payload, "included"), Some(true));
    let payload_data = str_field(payload, "data").expect("portable payload");
    let inspect_evidence = run(&["evidence", "inspect", CERT, "--json"], &[]);
    assert_eq!(
        inspect_evidence.code, 0,
        "stderr: {}",
        inspect_evidence.stderr
    );
    let inspect_evidence_doc = parse_json(&inspect_evidence.stdout);
    validate_schema(
        "schemas/tekmerion.evidence-portable.v1.json",
        &inspect_evidence_doc,
    );
    assert_eq!(
        bool_field(inspect_evidence_doc.get("payload").unwrap(), "included"),
        Some(false)
    );
    assert_eq!(
        str_field(
            inspect_evidence_doc.get("payload").unwrap(),
            "stable_reference"
        ),
        str_field(payload, "stable_reference")
    );
    let offline_dir = temp_dir("lifecycle-offline");
    let copy = offline_dir.join("portable.cert");
    fs::write(&copy, payload_data.as_bytes()).unwrap();
    let offline_state = offline_dir.join("isolated-state");
    let offline_check = run_in(
        &offline_dir,
        &[
            "check",
            copy.to_str().unwrap(),
            "--offline",
            "--format",
            "json",
            "--quiet",
            "--state-dir",
            offline_state.to_str().unwrap(),
        ],
        &[],
    );
    assert_eq!(offline_check.code, 0, "stderr: {}", offline_check.stderr);
    let offline_doc = parse_json(&offline_check.stdout);
    validate_schema("schemas/tekmerion.completion-report.v1.json", &offline_doc);
    assert_eq!(str_field(&offline_doc, "verdict"), Some("verified"));
    assert_eq!(str_field(&offline_doc, "outcome_class"), Some("VERIFIED"));
    assert!(offline_doc
        .get("reused_from")
        .map(Json::is_null)
        .unwrap_or(true));
    assert!(
        offline_state.is_dir(),
        "offline check used its own state dir"
    );

    // The committed certificate fixture was never mutated by the lifecycle.
    assert_eq!(
        fs::read(repo_root().join(CERT)).unwrap(),
        cert_bytes_before,
        "committed evidence must survive the lifecycle unchanged"
    );

    let _ = fs::remove_dir_all(&state);
    let _ = fs::remove_dir_all(&resume_state);
    let _ = fs::remove_dir_all(&timeout_state);
    let _ = fs::remove_dir_all(&offline_dir);
}

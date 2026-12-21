//! T11.133.4–.5 acceptance tests: AI-native structured CLI contract,
//! token-efficient output controls, deterministic pagination, artifact
//! references, zero-ambiguity outcome taxonomy and the authoritative
//! completion-report extension. Native Rust only; no Python invoked.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};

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
        "tekmerion-t11-133-4-{label}-{}-{}-{}",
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
        stdout_bytes: output.stdout,
    }
}

fn parse_json(text: &str) -> Json {
    json::parse(text.trim().as_bytes())
        .unwrap_or_else(|error| panic!("expected JSON: {error}\n{text}"))
}

fn validate_schema(relative: &str, value: &Json) {
    let path = repo_root().join(relative);
    schema_validate::validate_file(&path, value)
        .unwrap_or_else(|errors| panic!("{relative} validation failed: {errors:?}"));
}

fn string_field<'a>(value: &'a Json, key: &str) -> Option<&'a str> {
    value.get(key).and_then(Json::as_str)
}

fn u64_field(value: &Json, key: &str) -> Option<u64> {
    value.get(key).and_then(Json::as_u64)
}

fn bool_field(value: &Json, key: &str) -> Option<bool> {
    value.get(key).and_then(Json::as_bool)
}

fn has_key_recursive(value: &Json, key: &str) -> bool {
    match value {
        Json::Obj(map) => {
            map.contains_key(key) || map.values().any(|item| has_key_recursive(item, key))
        }
        Json::Arr(items) => items.iter().any(|item| has_key_recursive(item, key)),
        _ => false,
    }
}

fn verify_ok(state: &Path, extra: &[&str]) -> Output {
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
fn t11_133_4_json_ndjson_aliases_and_no_ambiguous_success() {
    // `--json` is an exact alias of `--format json` for deterministic
    // read-only commands.
    let capabilities = run(&["capabilities", "--format", "json"], &[]);
    let capabilities_alias = run(&["capabilities", "--json"], &[]);
    assert_eq!(capabilities.code, 0, "stderr: {}", capabilities.stderr);
    assert_eq!(capabilities_alias.code, 0);
    assert_eq!(capabilities.stdout, capabilities_alias.stdout);

    let schema_list = run(&["schema", "--format", "json"], &[]);
    let schema_alias = run(&["schema", "--json"], &[]);
    assert_eq!(schema_list.code, 0);
    assert_eq!(schema_list.stdout, schema_alias.stdout);

    let search = run(&["search", "bignum", "--format", "json"], &[]);
    let search_json = run(&["search", "bignum", "--json"], &[]);
    assert_eq!(search.code, 0, "stderr: {}", search.stderr);
    assert_eq!(search.stdout, search_json.stdout);

    // `--ndjson` is an alias of `--format ndjson`; for verify it emits event
    // lines followed by the completion report as the final line.
    let state = temp_dir("ndjson");
    let ndjson = verify_ok(&state, &["--ndjson", "--quiet"]);
    assert_eq!(ndjson.code, 0, "stderr: {}", ndjson.stderr);
    let lines: Vec<&str> = ndjson
        .stdout
        .lines()
        .filter(|line| !line.trim().is_empty())
        .collect();
    assert!(
        lines.len() >= 4,
        "expected events + report: {}",
        lines.len()
    );
    for (index, line) in lines.iter().enumerate() {
        let doc = parse_json(line);
        let schema = string_field(&doc, "schema").unwrap_or("");
        if index + 1 == lines.len() {
            assert_eq!(schema, "tekmerion.completion-report/1");
            validate_schema("schemas/tekmerion.completion-report.v1.json", &doc);
            assert_eq!(string_field(&doc, "verdict"), Some("verified"));
            assert!(!has_key_recursive(&doc, "success"));
        } else {
            assert_eq!(schema, "tekmerion.execution-event/1");
            validate_schema("schemas/tekmerion.execution-event.v1.json", &doc);
        }
    }

    // `--json` emits exactly one canonical JSON document on stdout.
    let json_out = verify_ok(&state, &["--json", "--quiet"]);
    assert_eq!(json_out.code, 0);
    let doc = parse_json(&json_out.stdout);
    assert_eq!(
        string_field(&doc, "schema"),
        Some("tekmerion.completion-report/1")
    );
    assert_eq!(json_out.stdout.lines().count(), 1);
    assert!(!has_key_recursive(&doc, "success"));
    // No ambiguous success boolean on error responses either.
    let error = run(
        &[
            "verify",
            "no.such.TASK",
            "--state-dir",
            state.to_str().unwrap(),
            "--json",
        ],
        &[],
    );
    assert_eq!(error.code, 3);
    let err = parse_json(&error.stdout);
    assert_eq!(string_field(&err, "code"), Some("not-found"));
    assert!(!has_key_recursive(&err, "success"));
    // Conflicting format aliases fail closed.
    let conflict = run(&["capabilities", "--json", "--format", "human"], &[]);
    assert_eq!(conflict.code, 2);
    assert_eq!(
        string_field(&parse_json(&conflict.stdout), "code"),
        Some("invalid-input")
    );
    let both = run(&["capabilities", "--json", "--ndjson"], &[]);
    assert_eq!(both.code, 2);
    let _ = fs::remove_dir_all(&state);
}

#[test]
fn t11_133_4_token_efficient_output_controls() {
    let state = temp_dir("controls");
    let full = verify_ok(&state, &["--json", "--quiet"]);
    assert_eq!(full.code, 0, "stderr: {}", full.stderr);
    let full_doc = parse_json(&full.stdout);

    // --summary: essential findings only, deterministic, smaller payload.
    // --recompute keeps the control comparison on freshly executed reports; a
    // reused report is labelled outcome_class=REUSED, distinct from VERIFIED.
    let summary = verify_ok(&state, &["--json", "--quiet", "--summary", "--recompute"]);
    assert_eq!(summary.code, 0, "stderr: {}", summary.stderr);
    assert!(summary.stdout.len() < full.stdout.len());
    let summary_doc = parse_json(&summary.stdout);
    for key in [
        "schema",
        "schema_version",
        "verdict",
        "outcome_class",
        "exit_code",
        "guarantees",
        "evidence",
        "execution",
        "next_actions",
    ] {
        assert!(summary_doc.get(key).is_some(), "summary missing {key}");
    }
    assert!(summary_doc.get("budget").is_none());
    assert!(summary_doc.get("field_notes").is_none());
    assert_eq!(
        string_field(&summary_doc, "verdict"),
        string_field(&full_doc, "verdict")
    );
    assert_eq!(
        string_field(&summary_doc, "outcome_class"),
        string_field(&full_doc, "outcome_class")
    );
    assert!(!has_key_recursive(&summary_doc, "success"));

    // --fields: valid top-level selection; unknown field fails closed.
    let fields = verify_ok(
        &state,
        &[
            "--json",
            "--quiet",
            "--recompute",
            "--fields",
            "verdict,outcome_class,evidence",
        ],
    );
    assert_eq!(fields.code, 0, "stderr: {}", fields.stderr);
    let fields_doc = parse_json(&fields.stdout);
    let obj = fields_doc.as_obj().expect("object");
    assert_eq!(obj.len(), 3);
    assert_eq!(string_field(&fields_doc, "verdict"), Some("verified"));
    assert_eq!(string_field(&fields_doc, "outcome_class"), Some("VERIFIED"));
    assert!(fields_doc.get("evidence").is_some());

    let unknown = verify_ok(
        &state,
        &["--json", "--quiet", "--fields", "verdict,not_a_field"],
    );
    assert_eq!(unknown.code, 2);
    let err = parse_json(&unknown.stdout);
    assert_eq!(string_field(&err, "code"), Some("invalid-input"));
    assert_eq!(string_field(&err, "outcome_class"), Some("INVALID_INPUT"));
    assert_eq!(
        err.get("detail")
            .and_then(|d| string_field(d, "reason_code")),
        Some("unknown-field")
    );
    assert!(!has_key_recursive(&err, "success"));

    // --fields with human format is refused, never silently ignored.
    let human_fields = verify_ok(&state, &["--format", "human", "--fields", "verdict"]);
    assert_eq!(human_fields.code, 2);

    // --detail full: human presentation includes full diagnostics/field notes.
    let compact_human = verify_ok(&state, &["--format", "human", "--quiet"]);
    let full_human = verify_ok(&state, &["--format", "human", "--detail", "full"]);
    assert_eq!(compact_human.code, 0);
    assert_eq!(full_human.code, 0, "stderr: {}", full_human.stderr);
    assert!(full_human.stdout.contains("verdict: verified"));
    assert!(full_human.stdout.contains("field_notes:"));
    assert!(full_human.stdout.len() > compact_human.stdout.len());

    // --max-output-bytes: hard bound with valid JSON truncation marker and
    // content-addressed artifact reference; never invalid JSON.
    let search_state = temp_dir("bound");
    let full_search = run(
        &[
            "search",
            "arm",
            "--json",
            "--state-dir",
            search_state.to_str().unwrap(),
        ],
        &[],
    );
    assert_eq!(full_search.code, 0, "stderr: {}", full_search.stderr);
    let bounded = run(
        &[
            "search",
            "arm",
            "--json",
            "--max-output-bytes",
            "512",
            "--state-dir",
            search_state.to_str().unwrap(),
        ],
        &[],
    );
    assert_eq!(bounded.code, 0, "stderr: {}", bounded.stderr);
    assert!(
        bounded.stdout_bytes.len() <= 512,
        "payload exceeded bound: {}",
        bounded.stdout_bytes.len()
    );
    let marker = parse_json(&bounded.stdout);
    assert_eq!(
        string_field(&marker, "schema"),
        Some("tekmerion.truncated-output/1")
    );
    assert_eq!(bool_field(&marker, "truncated"), Some(true));
    assert_eq!(u64_field(&marker, "limit_bytes"), Some(512));
    assert_eq!(
        u64_field(&marker, "original_bytes"),
        Some(full_search.stdout_bytes.len() as u64)
    );
    assert_eq!(
        string_field(&marker, "original_sha256"),
        Some(sha256::hex(&full_search.stdout_bytes).as_str())
    );
    let artifact = string_field(&marker, "artifact_ref").expect("artifact ref");
    let artifact_path = PathBuf::from(artifact);
    assert!(artifact_path.is_file(), "artifact missing: {artifact}");
    assert_eq!(fs::read(&artifact_path).unwrap(), full_search.stdout_bytes);

    // Bound applies to verify JSON too and stays valid JSON.
    let bounded_verify = verify_ok(
        &state,
        &[
            "--json",
            "--quiet",
            "--max-output-bytes",
            "400",
            "--state-dir",
            state.to_str().unwrap(),
        ],
    );
    assert_eq!(bounded_verify.code, 0, "stderr: {}", bounded_verify.stderr);
    assert!(bounded_verify.stdout_bytes.len() <= 400);
    let marker = parse_json(&bounded_verify.stdout);
    assert_eq!(
        string_field(&marker, "schema"),
        Some("tekmerion.truncated-output/1")
    );

    // --output: payload goes to the file, stdout stays empty.
    let out_dir = temp_dir("output-file");
    let out_path = out_dir.join("nested").join("result.json");
    let out_arg = out_path.to_str().unwrap();
    let to_file = run(
        &[
            "search",
            "bignum",
            "--json",
            "--output",
            out_arg,
            "--state-dir",
            state.to_str().unwrap(),
        ],
        &[],
    );
    assert_eq!(to_file.code, 0, "stderr: {}", to_file.stderr);
    assert!(to_file.stdout.trim().is_empty());
    let expected = run(
        &[
            "search",
            "bignum",
            "--json",
            "--state-dir",
            state.to_str().unwrap(),
        ],
        &[],
    );
    assert_eq!(fs::read_to_string(&out_path).unwrap(), expected.stdout);
    let _ = fs::remove_dir_all(&state);
    let _ = fs::remove_dir_all(&search_state);
    let _ = fs::remove_dir_all(&out_dir);
}

#[test]
fn t11_133_4_deterministic_pagination_and_since_filters() {
    // search pagination
    let first = run(&["search", "arm", "--limit", "3", "--json"], &[]);
    let first_again = run(&["search", "arm", "--limit", "3", "--json"], &[]);
    assert_eq!(first.code, 0, "stderr: {}", first.stderr);
    assert_eq!(
        first.stdout, first_again.stdout,
        "page 1 must be deterministic"
    );
    let doc1 = parse_json(&first.stdout);
    let matches1 = doc1
        .get("matches")
        .and_then(Json::as_array)
        .expect("matches");
    assert_eq!(matches1.len(), 3);
    let page = doc1.get("pagination").expect("pagination");
    assert_eq!(u64_field(page, "limit"), Some(3));
    assert_eq!(u64_field(page, "offset"), Some(0));
    assert_eq!(u64_field(page, "returned"), Some(3));
    assert_eq!(bool_field(page, "has_more"), Some(true));
    let cursor1 = string_field(page, "next_cursor")
        .expect("next cursor")
        .to_string();
    let ids1: Vec<String> = matches1
        .iter()
        .filter_map(|m| string_field(m, "id"))
        .map(str::to_string)
        .collect();

    let second = run(
        &[
            "search", "arm", "--limit", "3", "--cursor", &cursor1, "--json",
        ],
        &[],
    );
    assert_eq!(second.code, 0, "stderr: {}", second.stderr);
    let doc2 = parse_json(&second.stdout);
    let matches2 = doc2
        .get("matches")
        .and_then(Json::as_array)
        .expect("matches");
    assert_eq!(matches2.len(), 3);
    let page2 = doc2.get("pagination").expect("pagination2");
    assert_eq!(u64_field(page2, "offset"), Some(3));
    assert_eq!(u64_field(page2, "limit"), Some(3));
    for item in matches2 {
        let id = string_field(item, "id").unwrap_or("");
        assert!(!ids1.iter().any(|seen| seen == id), "duplicate {id}");
    }
    // A cursor is bound to its query/filter context and fails closed.
    let bad_cursor = run(
        &[
            "search", "bignum", "--limit", "3", "--cursor", &cursor1, "--json",
        ],
        &[],
    );
    assert_eq!(bad_cursor.code, 2);
    let err = parse_json(&bad_cursor.stdout);
    assert_eq!(string_field(&err, "code"), Some("invalid-input"));
    assert_eq!(
        err.get("detail")
            .and_then(|d| string_field(d, "reason_code")),
        Some("invalid-cursor")
    );

    // coverage rows pagination validates against the updated dashboard schema.
    let cov1 = run(&["coverage", "--rows", "--limit", "2", "--json"], &[]);
    assert_eq!(cov1.code, 0, "stderr: {}", cov1.stderr);
    let cov_doc1 = parse_json(&cov1.stdout);
    validate_schema("schemas/tekmerion.coverage-dashboard.v1.json", &cov_doc1);
    let cov_page1 = cov_doc1.get("pagination").expect("cov pagination");
    assert_eq!(u64_field(cov_page1, "returned"), Some(2));
    assert_eq!(u64_field(cov_page1, "total"), Some(898));
    let cov_cursor = string_field(cov_page1, "next_cursor")
        .expect("cov next cursor")
        .to_string();
    let cov2 = run(
        &[
            "coverage",
            "--rows",
            "--limit",
            "2",
            "--cursor",
            &cov_cursor,
            "--json",
        ],
        &[],
    );
    assert_eq!(cov2.code, 0, "stderr: {}", cov2.stderr);
    let rows1 = cov_doc1.get("rows").and_then(Json::as_array).unwrap();
    let cov_doc2 = parse_json(&cov2.stdout);
    let rows2 = cov_doc2.get("rows").and_then(Json::as_array).unwrap();
    assert_eq!(rows1.len(), 2);
    assert_eq!(rows2.len(), 2);
    assert_ne!(json::encode(&rows1[0]), json::encode(&rows2[0]));

    // runs list pagination over two real runs.
    let state = temp_dir("pagination-runs");
    let v1 = verify_ok(&state, &["--json", "--quiet"]);
    let v2 = verify_ok(&state, &["--json", "--quiet"]);
    assert_eq!(v1.code, 0);
    assert_eq!(v2.code, 0);
    let runs1 = run(
        &[
            "runs",
            "list",
            "--limit",
            "1",
            "--json",
            "--state-dir",
            state.to_str().unwrap(),
        ],
        &[],
    );
    assert_eq!(runs1.code, 0, "stderr: {}", runs1.stderr);
    let runs_doc1 = parse_json(&runs1.stdout);
    let rp1 = runs_doc1.get("pagination").expect("runs pagination");
    assert_eq!(u64_field(rp1, "returned"), Some(1));
    assert_eq!(u64_field(rp1, "total"), Some(2));
    let run_cursor = string_field(rp1, "next_cursor")
        .expect("runs cursor")
        .to_string();
    let runs2 = run(
        &[
            "runs",
            "list",
            "--limit",
            "1",
            "--cursor",
            &run_cursor,
            "--json",
            "--state-dir",
            state.to_str().unwrap(),
        ],
        &[],
    );
    assert_eq!(runs2.code, 0, "stderr: {}", runs2.stderr);
    let runs_doc2 = parse_json(&runs2.stdout);
    let id1 = runs_doc1
        .get("runs")
        .and_then(Json::as_array)
        .and_then(|items| items.first())
        .and_then(|run| string_field(run, "run_id"))
        .unwrap()
        .to_string();
    let id2 = runs_doc2
        .get("runs")
        .and_then(Json::as_array)
        .and_then(|items| items.first())
        .and_then(|run| string_field(run, "run_id"))
        .unwrap()
        .to_string();
    assert_ne!(id1, id2);

    // diagnostics pagination
    let diag = run(
        &[
            "diagnostics",
            "--search",
            "resource",
            "--limit",
            "1",
            "--json",
        ],
        &[],
    );
    assert_eq!(diag.code, 0, "stderr: {}", diag.stderr);
    let diag_doc = parse_json(&diag.stdout);
    let dp = diag_doc.get("pagination").expect("diagnostics pagination");
    assert_eq!(u64_field(dp, "returned"), Some(1));
    assert!(u64_field(dp, "total").unwrap_or(0) >= 1);

    // --since filters NDJSON events by sequence and keeps the final report.
    let full_nd = verify_ok(&state, &["--ndjson", "--quiet"]);
    let since_nd = verify_ok(&state, &["--ndjson", "--quiet", "--since", "5"]);
    assert_eq!(since_nd.code, 0, "stderr: {}", since_nd.stderr);
    let full_lines: Vec<&str> = full_nd
        .stdout
        .lines()
        .filter(|line| !line.trim().is_empty())
        .collect();
    let since_lines: Vec<&str> = since_nd
        .stdout
        .lines()
        .filter(|line| !line.trim().is_empty())
        .collect();
    assert!(since_lines.len() < full_lines.len());
    for line in &since_lines {
        let doc = parse_json(line);
        if string_field(&doc, "schema") == Some("tekmerion.execution-event/1") {
            assert!(u64_field(&doc, "sequence").unwrap() >= 5);
        } else {
            assert_eq!(
                string_field(&doc, "schema"),
                Some("tekmerion.completion-report/1")
            );
        }
    }

    // runs inspect --events --since filters recorded event sequences.
    let inspect_full = run(
        &[
            "runs",
            "inspect",
            &id1,
            "--events",
            "--state-dir",
            state.to_str().unwrap(),
            "--json",
        ],
        &[],
    );
    assert_eq!(inspect_full.code, 0, "stderr: {}", inspect_full.stderr);
    let events_full = parse_json(&inspect_full.stdout)
        .get("events")
        .and_then(Json::as_array)
        .unwrap()
        .len();
    let inspect_since = run(
        &[
            "runs",
            "inspect",
            &id1,
            "--events",
            "--since",
            "5",
            "--state-dir",
            state.to_str().unwrap(),
            "--json",
        ],
        &[],
    );
    assert_eq!(inspect_since.code, 0, "stderr: {}", inspect_since.stderr);
    let doc = parse_json(&inspect_since.stdout);
    let events = doc.get("events").and_then(Json::as_array).unwrap();
    assert!(events.len() < events_full);
    for event in events {
        assert!(u64_field(event, "sequence").unwrap() >= 5);
    }

    // runs list --since is Unix-millisecond time filtering.
    let all_runs = run(
        &[
            "runs",
            "list",
            "--since",
            "0",
            "--json",
            "--state-dir",
            state.to_str().unwrap(),
        ],
        &[],
    );
    assert_eq!(
        all_runs.stdout.lines().count(),
        1,
        "runs list JSON is one document"
    );
    let all_doc = parse_json(&all_runs.stdout);
    // Two runs from the pagination checks plus two from the NDJSON/--since
    // checks above.
    assert_eq!(
        all_doc
            .get("runs")
            .and_then(Json::as_array)
            .map(|r| r.len()),
        Some(4)
    );
    let future = run(
        &[
            "runs",
            "list",
            "--since",
            "9999999999999",
            "--json",
            "--state-dir",
            state.to_str().unwrap(),
        ],
        &[],
    );
    assert_eq!(future.code, 0, "stderr: {}", future.stderr);
    let future_doc = parse_json(&future.stdout);
    assert_eq!(
        future_doc
            .get("runs")
            .and_then(Json::as_array)
            .map(|r| r.len()),
        Some(0)
    );
    let _ = fs::remove_dir_all(&state);
}

#[test]
fn t11_133_4_artifact_ref_offline_reproducible_schema_and_refusals() {
    let state = temp_dir("flags");

    // --schema prints an applicable schema reference without executing.
    let schema_ref = run(&["verify", "--schema", "--json"], &[]);
    assert_eq!(schema_ref.code, 0, "stderr: {}", schema_ref.stderr);
    let doc = parse_json(&schema_ref.stdout);
    assert_eq!(
        string_field(&doc, "schema"),
        Some("tekmerion.schema-reference/1")
    );
    assert_eq!(string_field(&doc, "command"), Some("verify"));
    assert_eq!(
        string_field(&doc, "output_schema"),
        Some("tekmerion.completion-report/1")
    );
    assert_eq!(
        string_field(&doc, "schema_path"),
        Some("schemas/tekmerion.completion-report.v1.json")
    );
    assert_eq!(bool_field(&doc, "available"), Some(true));
    // The `schema` command keeps its existing selector form.
    let selector = run(
        &[
            "schema",
            "--schema",
            "tekmerion.outcome-taxonomy/1",
            "--json",
        ],
        &[],
    );
    assert_eq!(selector.code, 0);
    assert_eq!(
        string_field(&parse_json(&selector.stdout), "$id"),
        Some("tekmerion.outcome-taxonomy/1")
    );
    // A value on --schema for non-schema commands fails closed.
    let bad_schema = run(&["verify", "--schema", "tekmerion.doctor/1", "--json"], &[]);
    assert_eq!(bad_schema.code, 2);
    assert_eq!(
        string_field(&parse_json(&bad_schema.stdout), "code"),
        Some("invalid-input")
    );

    // --non-interactive and --offline are accepted and recorded in the report.
    let ni = verify_ok(
        &state,
        &["--json", "--quiet", "--non-interactive", "--offline"],
    );
    assert_eq!(ni.code, 0, "stderr: {}", ni.stderr);
    let ni_doc = parse_json(&ni.stdout);
    validate_schema("schemas/tekmerion.completion-report.v1.json", &ni_doc);
    let notes = ni_doc.get("field_notes").expect("field_notes");
    assert!(string_field(notes, "non_interactive").is_some());
    assert!(string_field(notes, "offline").is_some());
    assert!(!has_key_recursive(&ni_doc, "success"));

    // --non-interactive cannot be combined with an interactive watch loop.
    let watch_ni = run(&["coverage", "--watch", "--non-interactive", "--json"], &[]);
    assert_eq!(watch_ni.code, 5);
    let err = parse_json(&watch_ni.stdout);
    assert_eq!(string_field(&err, "code"), Some("unsupported"));
    assert_eq!(
        err.get("detail")
            .and_then(|d| string_field(d, "reason_code")),
        Some("unsupported-flag-combination")
    );

    // --reproducible: deterministic read-only output repeated byte-identically;
    // verify records the control honestly without faking measurements.
    let rep_a = run(&["search", "bignum", "--json", "--reproducible"], &[]);
    let rep_b = run(&["search", "bignum", "--json", "--reproducible"], &[]);
    assert_eq!(rep_a.code, 0, "stderr: {}", rep_a.stderr);
    assert_eq!(rep_a.stdout, rep_b.stdout);
    let rep_verify = verify_ok(&state, &["--json", "--quiet", "--reproducible"]);
    assert_eq!(rep_verify.code, 0, "stderr: {}", rep_verify.stderr);
    let rep_doc = parse_json(&rep_verify.stdout);
    validate_schema("schemas/tekmerion.completion-report.v1.json", &rep_doc);
    let rep_notes = rep_doc.get("field_notes").expect("field_notes");
    assert!(string_field(rep_notes, "reproducible").is_some());
    // Deterministically refused combinations.
    let rep_watch = run(&["coverage", "--watch", "--reproducible", "--json"], &[]);
    assert_eq!(rep_watch.code, 5);
    let rep_doctor = run(&["doctor", "--reproducible", "--json"], &[]);
    assert_eq!(rep_doctor.code, 5);
    assert_eq!(
        string_field(&parse_json(&rep_doctor.stdout), "code"),
        Some("unsupported")
    );

    // --artifact-ref: stable references instead of embedded large payloads.
    let artifact_verify = verify_ok(&state, &["--json", "--quiet", "--artifact-ref"]);
    assert_eq!(
        artifact_verify.code, 0,
        "stderr: {}",
        artifact_verify.stderr
    );
    let av_doc = parse_json(&artifact_verify.stdout);
    validate_schema("schemas/tekmerion.completion-report.v1.json", &av_doc);
    let refs = av_doc
        .get("artifact_refs")
        .and_then(Json::as_array)
        .expect("artifact_refs");
    let kinds: Vec<&str> = refs
        .iter()
        .filter_map(|item| string_field(item, "kind"))
        .collect();
    assert!(kinds.contains(&"certificate"));
    assert!(kinds.contains(&"journal"));
    assert!(kinds.contains(&"result"));

    let run_id = string_field(&av_doc, "run_id").unwrap().to_string();
    let inspect = run(
        &[
            "runs",
            "inspect",
            &run_id,
            "--events",
            "--artifact-ref",
            "--json",
            "--state-dir",
            state.to_str().unwrap(),
        ],
        &[],
    );
    assert_eq!(inspect.code, 0, "stderr: {}", inspect.stderr);
    let insp_doc = parse_json(&inspect.stdout);
    assert!(
        insp_doc.get("events").is_none(),
        "events must be referenced, not embedded"
    );
    let insp_refs = insp_doc
        .get("artifact_refs")
        .and_then(Json::as_array)
        .expect("inspect artifact_refs");
    assert!(insp_refs
        .iter()
        .any(|item| string_field(item, "kind") == Some("events")));

    let cov_artifact = run(
        &[
            "coverage",
            "--rows",
            "--limit",
            "2",
            "--artifact-ref",
            "--json",
            "--state-dir",
            state.to_str().unwrap(),
        ],
        &[],
    );
    assert_eq!(cov_artifact.code, 0, "stderr: {}", cov_artifact.stderr);
    let cov_doc = parse_json(&cov_artifact.stdout);
    validate_schema("schemas/tekmerion.coverage-dashboard.v1.json", &cov_doc);
    assert!(cov_doc.get("rows").is_none());
    let cov_refs = cov_doc
        .get("artifact_refs")
        .and_then(Json::as_array)
        .expect("coverage artifact_refs");
    let cov_ref = cov_refs
        .iter()
        .find(|item| string_field(item, "kind") == Some("coverage_rows"))
        .expect("coverage_rows ref");
    let cov_ref_path = string_field(cov_ref, "path").expect("coverage artifact path");
    assert!(PathBuf::from(cov_ref_path).is_file());

    // Unsupported flag / combination refusals fail closed with stable codes.
    let jobs = verify_ok(&state, &["--json", "--quiet", "--jobs", "2"]);
    assert_eq!(jobs.code, 5);
    let jobs_doc = parse_json(&jobs.stdout);
    assert_eq!(string_field(&jobs_doc, "code"), Some("unsupported"));
    assert_eq!(
        jobs_doc
            .get("detail")
            .and_then(|d| string_field(d, "reason_code")),
        Some("unsupported-jobs")
    );
    let attempts = verify_ok(&state, &["--json", "--quiet", "--max-attempts", "2"]);
    assert_eq!(attempts.code, 5);
    assert_eq!(
        attempts
            .stdout
            .lines()
            .next()
            .map(|line| string_field(&parse_json(line), "code").map(str::to_string)),
        Some(Some("unsupported".to_string()))
    );
    // The supported single-job/single-attempt values are accepted.
    let single = verify_ok(
        &state,
        &["--json", "--quiet", "--jobs", "1", "--max-attempts", "1"],
    );
    assert_eq!(single.code, 0, "stderr: {}", single.stderr);
    let limited_verify = verify_ok(&state, &["--json", "--quiet", "--limit", "2"]);
    assert_eq!(limited_verify.code, 5);
    let summary_doctor = run(&["doctor", "--summary", "--json"], &[]);
    assert_eq!(summary_doctor.code, 5);
    let explain_search = run(&["search", "arm", "--explain", "--json"], &[]);
    assert_eq!(explain_search.code, 5);
    let timeout_status = run(&["status", "--timeout", "5s", "--json"], &[]);
    assert_eq!(timeout_status.code, 2);
    let memory_status = run(&["status", "--memory-limit", "1G", "--json"], &[]);
    assert_eq!(memory_status.code, 2);
    let dry_run_search = run(&["search", "arm", "--dry-run", "--json"], &[]);
    assert_eq!(dry_run_search.code, 2);
    // --limit 0 fails closed at parse time.
    let zero_limit = run(&["search", "arm", "--limit", "0", "--json"], &[]);
    assert_eq!(zero_limit.code, 2);
    assert_eq!(
        string_field(&parse_json(&zero_limit.stdout), "code"),
        Some("invalid-input")
    );
    // --max-output-bytes below the minimum valid-marker size fails closed.
    let tiny_bound = run(
        &["search", "arm", "--json", "--max-output-bytes", "64"],
        &[],
    );
    assert_eq!(tiny_bound.code, 2);
    let _ = fs::remove_dir_all(&state);
}

#[test]
fn t11_133_4_outcome_taxonomy_and_authoritative_completion_report() {
    // Taxonomy is exposed in capabilities and validates against its schema.
    let capabilities = run(&["capabilities", "--json"], &[]);
    assert_eq!(capabilities.code, 0, "stderr: {}", capabilities.stderr);
    let cap_doc = parse_json(&capabilities.stdout);
    validate_schema("schemas/tekmerion.capabilities-cli.v1.json", &cap_doc);
    validate_schema("schemas/tekmerion.capabilities-result.v1.json", &cap_doc);
    let taxonomy = cap_doc
        .get("outcome_taxonomy")
        .expect("outcome_taxonomy in capabilities");
    validate_schema("schemas/tekmerion.outcome-taxonomy.v1.json", taxonomy);
    let classes = taxonomy
        .get("classes")
        .and_then(Json::as_array)
        .expect("classes");
    assert_eq!(classes.len(), 11);
    for name in [
        "VERIFIED",
        "REUSED",
        "CONDITIONAL",
        "DISPROVED",
        "INCONCLUSIVE",
        "UNSUPPORTED",
        "RESOURCE_EXHAUSTED",
        "INTERRUPTED",
        "INVALID_EVIDENCE",
        "INVALID_INPUT",
        "INTERNAL_ERROR",
    ] {
        assert!(classes
            .iter()
            .any(|class| string_field(class, "name") == Some(name)));
    }
    let conditional = classes
        .iter()
        .find(|class| string_field(class, "name") == Some("CONDITIONAL"))
        .unwrap();
    assert_eq!(bool_field(conditional, "producible"), Some(false));
    assert_eq!(string_field(conditional, "code"), Some("conditional"));
    let verified = classes
        .iter()
        .find(|class| string_field(class, "name") == Some("VERIFIED"))
        .unwrap();
    assert_eq!(bool_field(verified, "producible"), Some(true));
    assert_eq!(
        verified
            .get("verdicts")
            .and_then(Json::as_array)
            .map(|items| items.iter().filter_map(Json::as_str).collect::<Vec<_>>()),
        Some(vec!["verified"])
    );
    let invalid_evidence = classes
        .iter()
        .find(|class| string_field(class, "name") == Some("INVALID_EVIDENCE"))
        .unwrap();
    assert!(invalid_evidence
        .get("verdicts")
        .and_then(Json::as_array)
        .unwrap()
        .iter()
        .any(|v| v.as_str() == Some("inconclusive")));
    assert!(invalid_evidence
        .get("recovery_actions")
        .and_then(Json::as_array)
        .map(|items| !items.is_empty())
        .unwrap_or(false));
    let ai_contract = cap_doc.get("ai_contract").expect("ai_contract");
    assert!(string_field(ai_contract, "failure_contract").is_some());
    let matrix = ai_contract
        .get("support_matrix")
        .and_then(Json::as_object_or_obj)
        .expect("support_matrix");
    assert!(matrix.contains_key("verify"));
    assert!(!ai_contract
        .get("flags")
        .and_then(Json::as_array)
        .unwrap()
        .is_empty());

    // Verified completion report: additive fields populated from real data.
    let state = temp_dir("report");
    let verified = verify_ok(&state, &["--json", "--quiet"]);
    assert_eq!(verified.code, 0, "stderr: {}", verified.stderr);
    let report = parse_json(&verified.stdout);
    validate_schema("schemas/tekmerion.completion-report.v1.json", &report);
    assert_eq!(u64_field(&report, "schema_version"), Some(1));
    assert_eq!(string_field(&report, "outcome_class"), Some("VERIFIED"));
    assert_eq!(
        string_field(&report, "outcome_taxonomy"),
        Some("tekmerion.outcome-taxonomy/1")
    );
    assert_eq!(string_field(&report, "verdict"), Some("verified"));
    assert_eq!(bool_field(&report, "mathematical_disproof"), Some(false));
    assert!(!has_key_recursive(&report, "success"));
    let guarantees = report.get("guarantees").expect("guarantees");
    let independent = guarantees
        .get("independent_check")
        .expect("independent_check");
    assert_eq!(bool_field(independent, "performed"), Some(true));
    assert_eq!(string_field(independent, "verdict"), Some("accepted"));
    assert!(string_field(independent, "authority").is_some());
    let assumptions = guarantees.get("assumptions").expect("assumptions");
    assert_eq!(string_field(assumptions, "status"), Some("unavailable"));
    assert_eq!(assumptions.get("items").map(Json::is_null), Some(true));
    let defeaters = guarantees
        .get("unresolved_defeaters")
        .expect("unresolved_defeaters");
    assert_eq!(defeaters.get("count").map(Json::is_null), Some(true));
    assert_eq!(defeaters.get("items").map(Json::is_null), Some(true));
    let integrity = guarantees
        .get("evidence_integrity")
        .expect("evidence_integrity");
    assert_eq!(bool_field(integrity, "certificate_intact"), Some(true));
    assert_eq!(bool_field(integrity, "evidence_persisted"), Some(true));
    let evidence = report.get("evidence").expect("evidence");
    assert!(string_field(evidence, "certificate_id")
        .unwrap_or("")
        .starts_with("sha256:"));
    assert_eq!(bool_field(evidence, "reusable"), Some(true));
    assert!(evidence
        .get("dependencies")
        .and_then(Json::as_array)
        .is_some());
    let execution = report.get("execution").expect("execution");
    assert!(execution.get("elapsed_ms").and_then(Json::as_f64).is_some());
    assert!(execution.get("peak_rss_bytes").is_some());
    assert_eq!(u64_field(execution, "cache_hits"), Some(0));
    let actions = report
        .get("next_actions")
        .and_then(Json::as_array)
        .expect("next_actions");
    assert!(!actions.is_empty());
    assert!(report.get("explanation").is_none());
    assert!(report.get("artifact_refs").is_none());
    // Receipt / verdict path unchanged: the independent checker accepted the
    // committed fixture and obligations discharged are real.
    assert_eq!(
        report
            .get("obligations")
            .and_then(|o| u64_field(o, "discharged")),
        Some(9)
    );

    // --explain adds the machine-readable explanation object.
    let explained = verify_ok(&state, &["--json", "--quiet", "--recompute", "--explain"]);
    assert_eq!(explained.code, 0, "stderr: {}", explained.stderr);
    let explained_doc = parse_json(&explained.stdout);
    validate_schema(
        "schemas/tekmerion.completion-report.v1.json",
        &explained_doc,
    );
    let explanation = explained_doc.get("explanation").expect("explanation");
    assert_eq!(string_field(explanation, "outcome_class"), Some("VERIFIED"));
    assert_eq!(bool_field(explanation, "producible"), Some(true));
    assert!(string_field(explanation, "semantics").is_some_and(|text| !text.is_empty()));

    // Inconclusive certificate rejection -> INVALID_EVIDENCE (not disproof).
    let bad_cert = state.join("truncated.cert");
    fs::write(&bad_cert, b"tekmerion-native-cert v1\ntheorem 0\n").unwrap();
    let rejected = run(
        &[
            "verify",
            bad_cert.to_str().unwrap(),
            "--state-dir",
            state.to_str().unwrap(),
            "--json",
            "--quiet",
        ],
        &[],
    );
    assert_eq!(rejected.code, 6, "stderr: {}", rejected.stderr);
    let rejected_doc = parse_json(&rejected.stdout);
    validate_schema("schemas/tekmerion.completion-report.v1.json", &rejected_doc);
    assert_eq!(string_field(&rejected_doc, "verdict"), Some("inconclusive"));
    assert_eq!(
        string_field(&rejected_doc, "outcome_class"),
        Some("INVALID_EVIDENCE")
    );
    assert_eq!(
        bool_field(&rejected_doc, "mathematical_disproof"),
        Some(false)
    );
    assert!(rejected_doc
        .get("next_actions")
        .and_then(Json::as_array)
        .unwrap()
        .iter()
        .any(|action| string_field(action, "action") == Some("repair_or_replace_evidence")));

    // Resource-exhausted completion report (real budget preflight).
    let exhausted = verify_ok(&state, &["--json", "--quiet", "--memory-limit", "1K"]);
    assert_eq!(exhausted.code, 8, "stderr: {}", exhausted.stderr);
    let exhausted_doc = parse_json(&exhausted.stdout);
    validate_schema(
        "schemas/tekmerion.completion-report.v1.json",
        &exhausted_doc,
    );
    assert_eq!(
        string_field(&exhausted_doc, "verdict"),
        Some("resource-exhausted")
    );
    assert_eq!(
        string_field(&exhausted_doc, "outcome_class"),
        Some("RESOURCE_EXHAUSTED")
    );
    assert!(exhausted_doc
        .get("next_actions")
        .and_then(Json::as_array)
        .unwrap()
        .iter()
        .any(|action| string_field(action, "action") == Some("rerun_with_larger_budget")));

    // Disproved report from a real validated refusal claim in a temp repo.
    let claim_repo = temp_dir("claim-repo");
    let refusal = br#"{"status":"refused","task":"x.TASK","reason":"test refusal"}"#;
    fs::write(claim_repo.join("refusal.json"), refusal).unwrap();
    let digest = sha256::hex(refusal);
    let claim = format!(
        r#"{{"schema":"tekmerion.claim/1","id":"r","statement":"prose","target":{{"kind":"theorem","name":"TASK","task":"x.TASK"}},"transition":"refuted","required":[{{"role":"refusal","kind":"refusal","path":"refusal.json","sha256":"{digest}"}}]}}"#
    );
    fs::write(claim_repo.join("claim.json"), claim).unwrap();
    let disproved = run(
        &[
            "verify",
            "claim.json",
            "--repo",
            claim_repo.to_str().unwrap(),
            "--state-dir",
            state.to_str().unwrap(),
            "--json",
            "--quiet",
        ],
        &[],
    );
    assert_eq!(disproved.code, 1, "stderr: {}", disproved.stderr);
    let disproved_doc = parse_json(&disproved.stdout);
    validate_schema(
        "schemas/tekmerion.completion-report.v1.json",
        &disproved_doc,
    );
    assert_eq!(string_field(&disproved_doc, "verdict"), Some("disproved"));
    assert_eq!(
        string_field(&disproved_doc, "outcome_class"),
        Some("DISPROVED")
    );
    assert_eq!(
        bool_field(&disproved_doc, "mathematical_disproof"),
        Some(true)
    );
    assert!(disproved_doc
        .get("next_actions")
        .and_then(Json::as_array)
        .unwrap()
        .iter()
        .any(|action| string_field(action, "action") == Some("inspect_refutation")));

    // Error response mapping: not-found -> INVALID_INPUT with precise fields.
    let missing = run(
        &[
            "verify",
            "no.such.TASK",
            "--state-dir",
            state.to_str().unwrap(),
            "--json",
        ],
        &[],
    );
    assert_eq!(missing.code, 3);
    let err = parse_json(&missing.stdout);
    assert_eq!(string_field(&err, "code"), Some("not-found"));
    assert_eq!(u64_field(&err, "exit_code"), Some(3));
    assert_eq!(string_field(&err, "outcome_class"), Some("INVALID_INPUT"));
    assert_eq!(bool_field(&err, "retryable"), Some(false));
    assert_eq!(bool_field(&err, "retry_permitted"), Some(false));
    assert!(err.get("recovery").and_then(Json::as_str).is_some());
    assert!(err.get("obstruction").is_some());
    assert!(err
        .get("allowed_actions")
        .and_then(Json::as_array)
        .map(|items| items.iter().any(|a| a.as_str() == Some("fix_input")))
        .unwrap_or(false));
    assert!(err
        .get("next_actions")
        .and_then(Json::as_array)
        .is_some_and(|items| !items.is_empty()));
    assert!(!has_key_recursive(&err, "success"));

    let _ = fs::remove_dir_all(&state);
    let _ = fs::remove_dir_all(&claim_repo);
}

// Tiny local helper so this file compiles against Json's existing API without
// adding an accessor to the library.
trait JsonObjectLookup {
    fn as_object_or_obj(&self) -> Option<&std::collections::BTreeMap<String, Json>>;
}

impl JsonObjectLookup for Json {
    fn as_object_or_obj(&self) -> Option<&std::collections::BTreeMap<String, Json>> {
        self.as_obj()
    }
}

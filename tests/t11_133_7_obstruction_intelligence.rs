//! T11.133.7 acceptance tests: self-explaining failures (five questions +
//! stable diagnostic codes) and mathematical obstruction intelligence in the
//! native Rust CLI. Native Rust only; no Python invoked, no network.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};

use tekmerion::tools::diagnostics;
use tekmerion::tools::json::{self, Json};
use tekmerion::tools::observability::{CompletionReport, ErrorClass, StructuredError, Verdict};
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
        "tekmerion-t11-133-7-{label}-{}-{}-{}",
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

fn run_tokens(tokens: &[&str]) -> Output {
    let mut command = Command::new(bin());
    command.current_dir(repo_root()).args(tokens);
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

fn bool_field(value: &Json, key: &str) -> Option<bool> {
    value.get(key).and_then(Json::as_bool)
}

fn u64_field(value: &Json, key: &str) -> Option<u64> {
    value.get(key).and_then(Json::as_u64)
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

fn assert_five_questions(diagnostic: &Json) {
    validate_schema("schemas/tekmerion.diagnostic.v1.json", diagnostic);
    assert_eq!(
        string_field(diagnostic, "schema"),
        Some("tekmerion.diagnostic/1")
    );
    let what = diagnostic.get("what_happened").expect("what_happened");
    assert!(what.as_str().is_some_and(|text| !text.is_empty()));
    let where_doc = diagnostic.get("where").expect("where");
    for field in diagnostics::LOCATION_FIELDS {
        assert!(where_doc.get(field).is_some(), "where missing {field}");
    }
    assert!(where_doc.get("unknown_reasons").is_some());
    let why = diagnostic.get("why").expect("why");
    assert!(why
        .get("reason_code")
        .and_then(Json::as_str)
        .is_some_and(|text| !text.is_empty()));
    let valid = diagnostic
        .get("what_remains_valid")
        .expect("what_remains_valid");
    let preserved = string_field(valid, "committed_evidence_preserved").expect("preserved status");
    assert!(matches!(preserved, "true" | "false" | "unknown"));
    let next = diagnostic.get("what_next").expect("what_next");
    if bool_field(next, "command_valid") == Some(true) {
        let command = string_field(next, "command").expect("valid command");
        diagnostics::validate_recovery_command(command)
            .unwrap_or_else(|error| panic!("offered invalid command {command}: {error}"));
    } else {
        assert!(
            string_field(next, "reason_if_no_command").is_some_and(|text| !text.is_empty()),
            "no command must state why"
        );
    }
}

#[test]
fn t11_133_7_diagnostic_table_and_structured_errors_are_self_explaining() {
    // Stable deterministic table: unique codes/ids, sorted, mapped to every
    // error and outcome class and to every committed obstruction class.
    let mut seen_codes = std::collections::BTreeSet::new();
    let mut seen_ids = std::collections::BTreeSet::new();
    for spec in diagnostics::CODES {
        assert!(seen_codes.insert(spec.code), "duplicate code {}", spec.code);
        assert!(seen_ids.insert(spec.id), "duplicate id {}", spec.id);
        assert_eq!(diagnostics::by_code(spec.code).map(|s| s.id), Some(spec.id));
        assert_eq!(diagnostics::by_id(spec.id).map(|s| s.code), Some(spec.code));
    }
    let sorted_codes = diagnostics::sorted();
    assert_eq!(sorted_codes.len(), diagnostics::CODES.len());
    for pair in sorted_codes.windows(2) {
        assert!(
            pair[0].code < pair[1].code,
            "table not sorted at {}",
            pair[1].code
        );
    }
    for class in [
        "invalid-input",
        "not-found",
        "unknown-operation",
        "refused",
        "unsupported",
        "inconclusive",
        "interrupted",
        "resource-exhausted",
        "internal",
    ] {
        assert_eq!(diagnostics::error_code(class).error_class, Some(class));
    }
    for name in [
        "VERIFIED",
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
        assert_eq!(diagnostics::outcome_code(name).outcome_class, Some(name));
    }
    for kind in [
        "resource_exhaustion",
        "mathematical_residual",
        "tactic_failure",
        "abstraction_gap",
        "semantic_gap",
        "assurance_refusal",
        "implementation_defect",
        "representation_mismatch",
    ] {
        assert_eq!(
            diagnostics::for_obstruction_class(Some(kind)).obstruction_class,
            Some(kind)
        );
    }
    assert_eq!(
        diagnostics::for_error_class(
            "resource-exhausted",
            Some("resource-exhausted-memory"),
            None
        )
        .code,
        "TKM-E0402"
    );
    assert_eq!(
        diagnostics::for_outcome_class(
            "RESOURCE_EXHAUSTED",
            Some("resource-exhausted-timeout"),
            None
        )
        .code,
        "TKM-E0401"
    );
    assert_eq!(
        diagnostics::for_outcome_class("RESOURCE_EXHAUSTED", Some("resource-exhausted-cpu"), None)
            .code,
        "TKM-E0403"
    );
    assert_eq!(
        diagnostics::for_obstruction_class(Some("resource_exhaustion")).code,
        "TKM-O1001"
    );
    assert_eq!(diagnostics::for_obstruction_class(None).code, "TKM-O1099");

    let table_first = json::encode(&diagnostics::table_json());
    let table_second = json::encode(&diagnostics::table_json());
    assert_eq!(
        table_first, table_second,
        "code table must be deterministic"
    );
    let table = diagnostics::table_json();
    validate_schema("schemas/tekmerion.diagnostic-codes.v1.json", &table);
    assert!(table
        .get("codes")
        .and_then(Json::as_array)
        .is_some_and(|items| items.len() == diagnostics::CODES.len()));

    // Capabilities exposes the table, the new schemas and the updated contract.
    let capabilities = run(&["capabilities", "--json"]);
    assert_eq!(capabilities.code, 0, "stderr: {}", capabilities.stderr);
    let cap_doc = parse_json(&capabilities.stdout);
    validate_schema("schemas/tekmerion.capabilities-cli.v1.json", &cap_doc);
    validate_schema("schemas/tekmerion.capabilities-result.v1.json", &cap_doc);
    let cap_table = cap_doc.get("diagnostic_codes").expect("diagnostic_codes");
    validate_schema("schemas/tekmerion.diagnostic-codes.v1.json", cap_table);
    assert_eq!(json::encode(cap_table), table_first);
    for id in [
        "tekmerion.cli-error/1",
        "tekmerion.diagnostic/1",
        "tekmerion.diagnostic-codes/1",
        "tekmerion.obstruction-explanation/1",
    ] {
        let entry = cap_doc
            .get("schemas")
            .and_then(Json::as_array)
            .unwrap()
            .iter()
            .find(|item| string_field(item, "id") == Some(id))
            .unwrap_or_else(|| panic!("capabilities missing schema {id}"));
        assert_eq!(bool_field(entry, "present"), Some(true));
        assert_eq!(bool_field(entry, "matches_canonical"), Some(true));
    }
    let contract = cap_doc.get("ai_contract").expect("ai_contract");
    assert!(
        string_field(contract, "failure_contract").is_some_and(|text| text
            .contains("diagnostic_code")
            && text.contains("what remains valid"))
    );
    let support = contract
        .get("support_matrix")
        .and_then(|m| m.get("explain"))
        .and_then(Json::as_array)
        .expect("explain support");
    assert!(support
        .iter()
        .any(|flag| flag.as_str() == Some("--dependencies")));

    // Help exposes --dependencies for explain.
    let help = run(&["help", "explain", "--json"]);
    assert_eq!(help.code, 0, "stderr: {}", help.stderr);
    let help_doc = parse_json(&help.stdout);
    assert!(help_doc
        .get("options")
        .and_then(Json::as_array)
        .unwrap()
        .iter()
        .any(|option| option
            .as_str()
            .is_some_and(|text| text.starts_with("--dependencies"))));
    assert!(help_doc
        .get("notes")
        .and_then(Json::as_array)
        .unwrap()
        .iter()
        .any(|note| note
            .as_str()
            .is_some_and(|text| text.contains("established") && text.contains("predicted"))));

    // Structured error (JSON): stable code, five questions, schema valid, no
    // ambiguous success field.
    let bad_option = run(&["verify", "--bogus", "--json"]);
    assert_eq!(bad_option.code, 2);
    let err = parse_json(&bad_option.stdout);
    validate_schema("schemas/tekmerion.cli-error.v1.json", &err);
    assert_eq!(string_field(&err, "code"), Some("invalid-input"));
    assert_eq!(string_field(&err, "diagnostic_code"), Some("TKM-E0101"));
    assert!(!has_key_recursive(&err, "success"));
    assert_five_questions(err.get("diagnostic").expect("diagnostic"));
    let diagnostic = err.get("diagnostic").unwrap();
    assert_eq!(string_field(diagnostic, "code"), Some("TKM-E0101"));
    assert_eq!(
        string_field(diagnostic, "what_happened"),
        string_field(&err, "message")
    );
    assert_eq!(
        string_field(diagnostic, "outcome_class"),
        Some("INVALID_INPUT")
    );
    assert_eq!(
        diagnostic
            .get("where")
            .and_then(|w| w.get("phase"))
            .and_then(Json::as_str),
        Some("argument-parsing")
    );
    let next = diagnostic.get("what_next").unwrap();
    assert_eq!(bool_field(next, "command_valid"), Some(true));
    assert_eq!(string_field(next, "command"), Some("tekmerion help verify"));
    assert!(string_field(next, "reason_if_no_command").is_none());

    // Symbol lookup error: stable code and helpful search command.
    let missing_schema = run(&["schema", "definitely.not.a/schema", "--json"]);
    assert_eq!(missing_schema.code, 3);
    let err = parse_json(&missing_schema.stdout);
    validate_schema("schemas/tekmerion.cli-error.v1.json", &err);
    assert_eq!(string_field(&err, "diagnostic_code"), Some("TKM-E0102"));
    assert_five_questions(err.get("diagnostic").unwrap());
    assert!(!has_key_recursive(&err, "success"));

    // Human rendering answers the five questions.
    let human = run(&["verify", "--bogus"]);
    assert_eq!(human.code, 2);
    for needle in [
        "diagnostic_code: TKM-E0101",
        "what_happened:",
        "where:",
        "why:",
        "what_remains_valid:",
        "what_next:",
    ] {
        assert!(
            human.stderr.contains(needle),
            "human error missing {needle:?}:\n{}",
            human.stderr
        );
    }
    assert!(!human.stderr.contains("success"));
    assert!(human.stdout.trim().is_empty());
}

#[test]
fn t11_133_7_explain_obstruction_intelligence_is_honest_bounded_and_schema_valid() {
    // Real diagnosis record: established classification, known constraint came
    // from the linked subject event, unknown counterexample stays unknown.
    let diagnosis_out = run(&["explain", "0180002735f9", "--json"]);
    assert_eq!(diagnosis_out.code, 0, "stderr: {}", diagnosis_out.stderr);
    let doc = parse_json(&diagnosis_out.stdout);
    validate_schema("schemas/tekmerion.obstruction-explanation.v1.json", &doc);
    assert_five_questions(doc.get("diagnostic").expect("diagnostic"));
    assert_eq!(
        string_field(&doc, "schema"),
        Some("tekmerion.obstruction-explanation/1")
    );
    assert_eq!(string_field(&doc, "id").map(str::len), Some(64));
    assert_eq!(string_field(&doc, "record_class"), Some("diagnosis"));
    assert_eq!(
        bool_field(doc.get("integrity").unwrap(), "content_address_matches_id"),
        Some(true)
    );
    let classification = doc.get("classification").expect("classification");
    assert_eq!(
        string_field(classification, "obstruction_class"),
        Some("resource_exhaustion")
    );
    assert_eq!(
        string_field(classification, "obstruction_label"),
        Some("established")
    );
    assert_eq!(
        string_field(classification, "diagnostic_code"),
        Some("TKM-O1001")
    );
    assert_eq!(string_field(&doc, "diagnostic_code"), Some("TKM-O1001"));
    let location = doc.get("location").expect("location");
    assert!(string_field(location, "file").is_some());
    assert_eq!(
        string_field(location, "target"),
        Some("x86.bignum_madd.BIGNUM_MADD_CORRECT")
    );
    assert!(location
        .get("unknown_reasons")
        .and_then(|r| r.get("branch"))
        .and_then(Json::as_str)
        .is_some());
    let constraints = doc.get("known_constraints").expect("known_constraints");
    assert_eq!(bool_field(constraints, "available"), Some(true));
    assert_eq!(u64_field(constraints, "count"), Some(1));
    assert_eq!(
        string_field(&doc, "counterexample_established"),
        Some("unknown")
    );
    assert!(string_field(&doc, "counterexample_reason").is_some_and(|text| !text.is_empty()));
    assert!(string_field(&doc, "counterexample_source").is_none());
    assert_eq!(
        string_field(&doc, "existing_evidence_preserved"),
        Some("true")
    );
    assert!(string_field(&doc, "evidence_preserved_reason").is_some_and(|text| !text.is_empty()));
    assert_eq!(string_field(&doc, "confidence"), Some("high"));
    assert_eq!(
        string_field(&doc, "confidence_source"),
        Some("record.confidence")
    );
    let affected_tasks = doc.get("affected_tasks").expect("affected_tasks");
    assert_eq!(bool_field(affected_tasks, "available"), Some(true));
    assert_eq!(u64_field(affected_tasks, "count"), Some(1));
    assert_eq!(
        affected_tasks
            .get("items")
            .and_then(Json::as_array)
            .and_then(|items| items.first())
            .and_then(|item| string_field(item, "task")),
        Some("x86.bignum_madd.BIGNUM_MADD_CORRECT")
    );
    assert_eq!(bool_field(&doc, "optimality_claimed"), Some(false));
    let labels = doc.get("labels").expect("labels");
    assert!(string_field(labels, "established").is_some());
    assert!(string_field(labels, "predicted").is_some());
    assert_eq!(bool_field(labels, "optimality_claimed"), Some(false));
    let strategies = doc
        .get("recovery_strategies")
        .and_then(Json::as_array)
        .expect("strategies");
    assert!(!strategies.is_empty());
    for strategy in strategies {
        assert_eq!(string_field(strategy, "label"), Some("predicted"));
        if bool_field(strategy, "command_valid") == Some(true) {
            let command = string_field(strategy, "command").unwrap();
            diagnostics::validate_recovery_command(command)
                .unwrap_or_else(|error| panic!("invalid strategy command {command}: {error}"));
        } else {
            assert!(string_field(strategy, "no_command_reason").is_some());
        }
    }
    let primary = string_field(&doc, "primary_recovery_command").expect("primary command");
    diagnostics::validate_recovery_command(primary).expect("primary command valid");
    assert_eq!(string_field(&doc, "no_recovery_command_reason"), None);
    assert_eq!(
        bool_field(doc.get("dependencies").unwrap(), "included"),
        Some(false)
    );
    assert!(string_field(doc.get("dependencies").unwrap(), "reason").is_some());

    // Deterministic output.
    let second = run(&["explain", "0180002735f9", "--json"]);
    assert_eq!(second.code, 0);
    assert_eq!(diagnosis_out.stdout, second.stdout);

    // Real event record with a named residual and no committed constraint:
    // missing_relationship is established, known_constraints is honestly
    // unavailable, counterexample stays unknown.
    let residual_out = run(&["explain", "90ad1a7542b", "--json"]);
    assert_eq!(residual_out.code, 0, "stderr: {}", residual_out.stderr);
    let residual = parse_json(&residual_out.stdout);
    validate_schema(
        "schemas/tekmerion.obstruction-explanation.v1.json",
        &residual,
    );
    assert_five_questions(residual.get("diagnostic").unwrap());
    assert_eq!(
        string_field(residual.get("classification").unwrap(), "obstruction_class"),
        Some("mathematical_residual")
    );
    assert_eq!(
        string_field(residual.get("classification").unwrap(), "obstruction_label"),
        Some("established")
    );
    assert_eq!(
        string_field(&residual, "diagnostic_code"),
        Some("TKM-O1002")
    );
    let constraints = residual.get("known_constraints").unwrap();
    assert_eq!(bool_field(constraints, "available"), Some(false));
    assert_eq!(u64_field(constraints, "count"), Some(0));
    assert!(string_field(constraints, "reason").is_some_and(|text| !text.is_empty()));
    let missing = residual.get("missing_relationship").unwrap();
    assert_eq!(bool_field(missing, "recorded"), Some(true));
    assert!(string_field(missing, "value").is_some_and(|value| value.contains("modular-reduction")));
    assert_eq!(
        string_field(&residual, "counterexample_established"),
        Some("unknown")
    );
    assert_eq!(
        bool_field(residual.get("affected_tasks").unwrap(), "available"),
        Some(true)
    );

    // Real event with a correcting diagnosis kind: the class comes from the
    // committed diagnosis (labelled established) rather than from inference.
    let event_out = run(&["explain", "5020694644", "--json"]);
    assert_eq!(event_out.code, 0, "stderr: {}", event_out.stderr);
    let event_doc = parse_json(&event_out.stdout);
    validate_schema(
        "schemas/tekmerion.obstruction-explanation.v1.json",
        &event_doc,
    );
    assert_eq!(
        string_field(
            event_doc.get("classification").unwrap(),
            "obstruction_class"
        ),
        Some("abstraction_gap")
    );
    assert_eq!(
        string_field(
            event_doc.get("classification").unwrap(),
            "obstruction_label"
        ),
        Some("established")
    );
    assert_eq!(
        string_field(&event_doc, "diagnostic_code"),
        Some("TKM-O1004")
    );

    // --dependencies: real committed links and target ledger; labelled and
    // bounded; honest unavailability for capability links.
    let deps_out = run(&["explain", "b893cbf384f", "--dependencies", "--json"]);
    assert_eq!(deps_out.code, 0, "stderr: {}", deps_out.stderr);
    let deps_doc = parse_json(&deps_out.stdout);
    validate_schema(
        "schemas/tekmerion.obstruction-explanation.v1.json",
        &deps_doc,
    );
    assert_five_questions(deps_doc.get("diagnostic").unwrap());
    let dependencies = deps_doc.get("dependencies").expect("dependencies");
    assert_eq!(bool_field(dependencies, "included"), Some(true));
    assert!(u64_field(dependencies.get("record_dependencies").unwrap(), "count").unwrap_or(0) >= 1);
    let links = dependencies.get("committed_links").unwrap();
    assert!(u64_field(links, "count").unwrap_or(0) >= 1);
    for item in links.get("items").and_then(Json::as_array).unwrap() {
        let status = string_field(item, "status").unwrap_or("");
        let label = string_field(item, "label").unwrap_or("");
        if status == "established" {
            assert_eq!(label, "established");
        } else {
            assert_eq!(label, "predicted");
        }
    }
    let ledger = dependencies.get("target_ledger").expect("target ledger");
    assert_eq!(bool_field(ledger, "available"), Some(true));
    assert_eq!(
        string_field(ledger, "task"),
        Some("x86.bignum_madd.BIGNUM_MADD_CORRECT")
    );
    assert!(u64_field(dependencies.get("target_coverage").unwrap(), "count").unwrap_or(0) >= 1);
    let capability_links = dependencies.get("capability_links").unwrap();
    assert_eq!(string_field(capability_links, "label"), Some("predicted"));
    if bool_field(capability_links, "available") == Some(false) {
        assert!(string_field(capability_links, "reason").is_some_and(|text| !text.is_empty()));
    } else {
        for item in capability_links
            .get("items")
            .and_then(Json::as_array)
            .unwrap()
        {
            assert_eq!(string_field(item, "label"), Some("predicted"));
        }
    }

    // A link record with no matched task must report target ledger unavailable
    // with a reason rather than inventing one.
    let link_out = run(&["explain", "613ae51a76", "--dependencies", "--json"]);
    assert_eq!(link_out.code, 0, "stderr: {}", link_out.stderr);
    let link_doc = parse_json(&link_out.stdout);
    validate_schema(
        "schemas/tekmerion.obstruction-explanation.v1.json",
        &link_doc,
    );
    assert_eq!(
        string_field(link_doc.get("classification").unwrap(), "obstruction_label"),
        Some("unknown")
    );
    assert_eq!(
        string_field(&link_doc, "diagnostic_code"),
        Some("TKM-O1099")
    );
    let link_deps = link_doc.get("dependencies").unwrap();
    let link_ledger = link_deps.get("target_ledger").unwrap();
    assert_eq!(bool_field(link_ledger, "available"), Some(false));
    assert!(string_field(link_ledger, "reason").is_some_and(|text| !text.is_empty()));

    // Bounded output controls: --summary, --fields, --max-output-bytes.
    let summary = run(&["explain", "0180002735f9", "--json", "--summary"]);
    assert_eq!(summary.code, 0, "stderr: {}", summary.stderr);
    let summary_doc = parse_json(&summary.stdout);
    assert!(summary.stdout.len() < diagnosis_out.stdout.len());
    assert_eq!(
        string_field(&summary_doc, "schema"),
        Some("tekmerion.obstruction-explanation/1")
    );
    assert_eq!(
        string_field(&summary_doc, "diagnostic_code"),
        Some("TKM-O1001")
    );
    assert!(summary_doc.get("record").is_none());

    let fields = run(&[
        "explain",
        "0180002735f9",
        "--json",
        "--fields",
        "id,classification,diagnostic_code",
    ]);
    assert_eq!(fields.code, 0, "stderr: {}", fields.stderr);
    let fields_doc = parse_json(&fields.stdout);
    assert_eq!(fields_doc.as_obj().expect("object").len(), 3);
    assert!(fields_doc.get("classification").is_some());
    assert!(fields_doc.get("recovery_strategies").is_none());

    let bounded = run(&[
        "explain",
        "0180002735f9",
        "--json",
        "--max-output-bytes",
        "512",
    ]);
    assert_eq!(bounded.code, 0, "stderr: {}", bounded.stderr);
    assert!(
        bounded.stdout_bytes.len() <= 512,
        "bounded explain exceeded limit: {}",
        bounded.stdout_bytes.len()
    );
    let marker = parse_json(&bounded.stdout);
    assert_eq!(
        string_field(&marker, "schema"),
        Some("tekmerion.truncated-output/1")
    );

    // --artifact-ref replaces large inline record data with a content-addressed
    // reference; the document remains schema-valid.
    let state = temp_dir("explain-artifact");
    let artifact = run(&[
        "explain",
        "0180002735f9",
        "--json",
        "--artifact-ref",
        "--state-dir",
        state.to_str().unwrap(),
    ]);
    assert_eq!(artifact.code, 0, "stderr: {}", artifact.stderr);
    let artifact_doc = parse_json(&artifact.stdout);
    validate_schema(
        "schemas/tekmerion.obstruction-explanation.v1.json",
        &artifact_doc,
    );
    assert!(artifact_doc.get("record").is_none());
    let refs = artifact_doc
        .get("artifact_refs")
        .and_then(Json::as_array)
        .expect("artifact_refs");
    let record_ref = refs
        .iter()
        .find(|item| string_field(item, "kind") == Some("obstruction_record"))
        .expect("record artifact ref");
    assert_eq!(string_field(record_ref, "sha256").map(str::len), Some(64));
    if let Some(path) = string_field(record_ref, "path") {
        assert!(Path::new(path).is_file(), "artifact file missing: {path}");
    }

    // Single obstruction explanation refuses pagination (bounded contract).
    let limit = run(&["explain", "0180002735f9", "--json", "--limit", "2"]);
    assert_eq!(limit.code, 5);
    let limit_err = parse_json(&limit.stdout);
    validate_schema("schemas/tekmerion.cli-error.v1.json", &limit_err);
    assert_five_questions(limit_err.get("diagnostic").unwrap());

    // Human rendering answers the five questions and is honest about unknowns.
    let human = run(&["explain", "0180002735f9", "--format", "human"]);
    assert_eq!(human.code, 0, "stderr: {}", human.stderr);
    for needle in [
        "diagnostic_code: TKM-O1001",
        "classification: obstruction_class=resource_exhaustion",
        "counterexample_established: unknown",
        "existing_evidence_preserved: true",
        "what_happened:",
        "where:",
        "why:",
        "what_remains_valid:",
        "what_next:",
        "dependencies: not included",
    ] {
        assert!(
            human.stdout.contains(needle),
            "human explain missing {needle:?}:\n{}",
            human.stdout
        );
    }

    // Unknown id fails closed as not-found with a helpful search command.
    let unknown = run(&["explain", "definitely-unknown", "--json"]);
    assert_eq!(unknown.code, 3);
    let err = parse_json(&unknown.stdout);
    validate_schema("schemas/tekmerion.cli-error.v1.json", &err);
    assert_eq!(string_field(&err, "code"), Some("not-found"));
    assert_eq!(string_field(&err, "diagnostic_code"), Some("TKM-E0102"));
    assert_five_questions(err.get("diagnostic").unwrap());
    let next = err.get("diagnostic").unwrap().get("what_next").unwrap();
    assert_eq!(bool_field(next, "command_valid"), Some(true));
    assert_eq!(
        string_field(next, "command"),
        Some("tekmerion diagnostics --search definitely-unknown")
    );
    assert!(!has_key_recursive(&err, "success"));

    // Ambiguous prefix fails closed without guessing.
    let ambiguous = run(&["explain", "0", "--json"]);
    assert_eq!(ambiguous.code, 2);
    let err = parse_json(&ambiguous.stdout);
    validate_schema("schemas/tekmerion.cli-error.v1.json", &err);
    assert_eq!(string_field(&err, "code"), Some("invalid-input"));
    assert_eq!(string_field(&err, "diagnostic_code"), Some("TKM-E0101"));
    let detail = err.get("detail").expect("detail");
    assert_eq!(
        string_field(detail, "reason_code"),
        Some("ambiguous-prefix")
    );
    assert!(detail
        .get("candidates")
        .and_then(Json::as_array)
        .is_some_and(|items| items.len() >= 2));
    let next = err.get("diagnostic").unwrap().get("what_next").unwrap();
    assert_eq!(bool_field(next, "command_valid"), Some(false));
    assert_eq!(next.get("command"), Some(&Json::Null));
    assert!(string_field(next, "reason_if_no_command").is_some_and(|text| !text.is_empty()));
    assert!(!has_key_recursive(&err, "success"));

    let _ = fs::remove_dir_all(&state);
}

#[test]
fn t11_133_7_resource_exhaustion_diagnostic_and_valid_recovery_command() {
    let state = temp_dir("resource");
    let cert = "tests/fixtures/native/add_comm_8.cert";
    let exhausted = run(&[
        "verify",
        cert,
        "--state-dir",
        state.to_str().unwrap(),
        "--memory-limit",
        "1K",
        "--json",
        "--quiet",
    ]);
    assert_eq!(exhausted.code, 8, "stderr: {}", exhausted.stderr);
    let report = parse_json(&exhausted.stdout);
    validate_schema("schemas/tekmerion.completion-report.v1.json", &report);
    validate_schema(
        "schemas/tekmerion.diagnostic.v1.json",
        report.get("diagnostic").unwrap(),
    );
    assert_eq!(string_field(&report, "verdict"), Some("resource-exhausted"));
    assert_eq!(
        string_field(&report, "outcome_class"),
        Some("RESOURCE_EXHAUSTED")
    );
    assert_eq!(string_field(&report, "diagnostic_code"), Some("TKM-E0402"));
    assert!(!has_key_recursive(&report, "success"));
    let diagnostic = report.get("diagnostic").unwrap();
    assert_five_questions(diagnostic);
    let details = diagnostic
        .get("what_next")
        .and_then(|next| next.get("resource_exhaustion"))
        .expect("resource_exhaustion");
    assert_eq!(bool_field(details, "applicable"), Some(true));
    assert_eq!(string_field(details, "resource"), Some("memory"));
    assert_eq!(u64_field(details, "configured_limit"), Some(1024));
    assert_eq!(string_field(details, "configured_limit_human"), Some("1K"));
    assert!(details
        .get("observed_peak_memory_bytes")
        .and_then(Json::as_u64)
        .is_some_and(|peak| peak > 0));
    assert!(details
        .get("elapsed_ms")
        .and_then(Json::as_f64)
        .is_some_and(|elapsed| elapsed >= 0.0));
    assert_eq!(bool_field(details, "kernel_verdict_reached"), Some(false));
    assert_eq!(
        string_field(details, "kernel_verdict"),
        Some("not-completed")
    );
    assert_eq!(
        string_field(details, "mathematical_result"),
        Some("inconclusive")
    );
    assert_eq!(bool_field(details, "mathematical_disproof"), Some(false));
    assert_eq!(string_field(details, "checkpoint_saved"), Some("true"));
    assert!(
        string_field(details, "checkpoint_note").is_some_and(|note| note.contains("events.ndjson"))
    );
    assert_eq!(bool_field(details, "recovery_command_valid"), Some(true));
    let recovery_command = string_field(details, "recovery_command").expect("recovery command");
    diagnostics::validate_recovery_command(recovery_command)
        .unwrap_or_else(|error| panic!("invalid recovery command: {error}"));
    assert!(recovery_command.starts_with("tekmerion verify "));
    assert!(recovery_command.contains("--memory-limit "));
    assert!(recovery_command.contains(cert));
    assert!(!recovery_command.contains("runs resume"));
    assert_eq!(
        string_field(diagnostic.get("what_next").unwrap(), "command"),
        Some(recovery_command)
    );
    let next_actions = report
        .get("next_actions")
        .and_then(Json::as_array)
        .expect("next_actions");
    assert!(next_actions
        .iter()
        .any(
            |action| string_field(action, "action") == Some("rerun_with_larger_budget")
                && string_field(action, "command") == Some(recovery_command)
        ));

    // The offered recovery command is actually supported and succeeds.
    let tokens: Vec<&str> = recovery_command.split_whitespace().collect();
    assert_eq!(tokens.first().copied(), Some("tekmerion"));
    let recovered = run_tokens(&tokens[1..]);
    assert_eq!(
        recovered.code, 0,
        "recovery command failed; stderr: {}\nstdout: {}",
        recovered.stderr, recovered.stdout
    );
    assert!(
        recovered.stdout.contains("verdict: verified"),
        "recovery command did not verify: {}",
        recovered.stdout
    );

    // Timeout diagnostic uses the timeout budget and a time recovery command.
    let timeout_state = temp_dir("timeout");
    let timeout = run_env(
        &[
            "verify",
            cert,
            "--state-dir",
            timeout_state.to_str().unwrap(),
            "--timeout",
            "5ms",
            "--memory-limit",
            "1G",
            "--json",
            "--quiet",
        ],
        &[("TEKMERION_TEST_PHASE_DELAY_MS", "50")],
    );
    assert_eq!(timeout.code, 8, "stderr: {}", timeout.stderr);
    let timeout_report = parse_json(&timeout.stdout);
    validate_schema(
        "schemas/tekmerion.completion-report.v1.json",
        &timeout_report,
    );
    assert_eq!(
        string_field(&timeout_report, "diagnostic_code"),
        Some("TKM-E0401")
    );
    let timeout_diag = timeout_report.get("diagnostic").unwrap();
    assert_five_questions(timeout_diag);
    let timeout_details = timeout_diag
        .get("what_next")
        .and_then(|next| next.get("resource_exhaustion"))
        .unwrap();
    assert_eq!(string_field(timeout_details, "resource"), Some("time"));
    assert_eq!(u64_field(timeout_details, "configured_limit"), Some(5));
    assert_eq!(
        bool_field(timeout_details, "kernel_verdict_reached"),
        Some(false)
    );
    let timeout_command =
        string_field(timeout_details, "recovery_command").expect("timeout command");
    diagnostics::validate_recovery_command(timeout_command).expect("valid timeout command");
    assert!(timeout_command.contains("--timeout "));

    // Only when a checkpoint is actually recorded as saved is it reported true;
    // absent limit/context yields no recovery command with a stated reason.
    let mut bare = CompletionReport::new(
        "run-bare",
        "corr-bare",
        "verify",
        "target.cert",
        "certificate",
        Verdict::ResourceExhausted,
        "resource-exhausted-memory",
        "memory budget exceeded",
    );
    bare.budget.memory_exceeded = true;
    bare.budget.memory_limit_bytes = None;
    bare.peak_memory_bytes = Some(1024);
    bare.duration_ms = 1.0;
    bare.evidence_persistence.persisted = false;
    let bare_diagnostic = bare.diagnostic_json();
    validate_schema("schemas/tekmerion.diagnostic.v1.json", &bare_diagnostic);
    assert_five_questions(&bare_diagnostic);
    let bare_details = bare_diagnostic
        .get("what_next")
        .and_then(|next| next.get("resource_exhaustion"))
        .unwrap();
    assert_eq!(
        string_field(bare_details, "checkpoint_saved"),
        Some("false")
    );
    assert_eq!(
        bool_field(bare_details, "recovery_command_valid"),
        Some(false)
    );
    assert_eq!(bare_details.get("recovery_command"), Some(&Json::Null));
    assert!(string_field(bare_details, "no_recovery_command_reason")
        .is_some_and(|reason| !reason.is_empty()));
    let bare_valid = bare_diagnostic.get("what_remains_valid").unwrap();
    assert_eq!(
        string_field(bare_valid, "checkpoint_saved"),
        Some("unknown")
    );
    assert_eq!(
        bool_field(bare_diagnostic.get("what_next").unwrap(), "command_valid"),
        Some(false)
    );

    // Invalid/invented recovery commands are withheld by policy and never
    // exposed as valid, including unsupported flags on `runs resume`.
    assert!(diagnostics::validate_recovery_command(
        "tekmerion runs resume run-123 --memory-limit 2G"
    )
    .is_err());
    assert!(diagnostics::validate_recovery_command("tekmerion verify x --jobs 2").is_err());
    assert!(diagnostics::validate_recovery_command(
        "tekmerion verify x --timeout 1s --max-attempts 3"
    )
    .is_err());
    let withheld = StructuredError::new(ErrorClass::InvalidInput, "probe")
        .with_recovery_command("tekmerion verify x --jobs 2");
    let withheld_json = withheld.to_json();
    validate_schema("schemas/tekmerion.cli-error.v1.json", &withheld_json);
    let withheld_diag = withheld_json.get("diagnostic").unwrap();
    validate_schema("schemas/tekmerion.diagnostic.v1.json", withheld_diag);
    assert_eq!(withheld_json.get("recovery_command"), Some(&Json::Null));
    let withheld_next = withheld_diag.get("what_next").unwrap();
    assert_eq!(withheld_next.get("command"), Some(&Json::Null));
    assert_eq!(bool_field(withheld_next, "command_valid"), Some(false));
    assert!(string_field(withheld_next, "reason_if_no_command")
        .is_some_and(|reason| reason.contains("withheld")));
    assert!(!has_key_recursive(&withheld_json, "success"));

    let _ = fs::remove_dir_all(&state);
    let _ = fs::remove_dir_all(&timeout_state);
}

#[test]
fn t11_133_7_verify_verdict_path_and_schemas_remain_compatible() {
    let state = temp_dir("verify");
    let verified = run(&[
        "verify",
        "tests/fixtures/native/add_comm_8.cert",
        "--state-dir",
        state.to_str().unwrap(),
        "--json",
        "--quiet",
    ]);
    assert_eq!(verified.code, 0, "stderr: {}", verified.stderr);
    let report = parse_json(&verified.stdout);
    validate_schema("schemas/tekmerion.completion-report.v1.json", &report);
    validate_schema(
        "schemas/tekmerion.diagnostic.v1.json",
        report.get("diagnostic").unwrap(),
    );
    assert_eq!(string_field(&report, "verdict"), Some("verified"));
    assert_eq!(string_field(&report, "outcome_class"), Some("VERIFIED"));
    assert_eq!(string_field(&report, "diagnostic_code"), Some("TKM-O0001"));
    assert_eq!(bool_field(&report, "mathematical_disproof"), Some(false));
    assert_five_questions(report.get("diagnostic").unwrap());
    assert!(string_field(&report, "receipt_hash").is_some());
    assert!(!has_key_recursive(&report, "success"));
    let next = report.get("diagnostic").unwrap().get("what_next").unwrap();
    assert_eq!(bool_field(next, "command_valid"), Some(true));
    assert!(string_field(next, "command")
        .is_some_and(|command| command.starts_with("tekmerion runs inspect ")));

    // Not-found target stays a structured error with the five questions and
    // no ambiguous success field.
    let missing = run(&[
        "verify",
        "no.such.TASK",
        "--state-dir",
        state.to_str().unwrap(),
        "--json",
    ]);
    assert_eq!(missing.code, 3);
    let err = parse_json(&missing.stdout);
    validate_schema("schemas/tekmerion.cli-error.v1.json", &err);
    validate_schema(
        "schemas/tekmerion.diagnostic.v1.json",
        err.get("diagnostic").unwrap(),
    );
    assert_eq!(string_field(&err, "code"), Some("not-found"));
    assert_eq!(string_field(&err, "diagnostic_code"), Some("TKM-E0102"));
    assert_five_questions(err.get("diagnostic").unwrap());
    assert!(!has_key_recursive(&err, "success"));

    // All new schema documents are committed and listed by `schema`.
    let list = run(&["schema", "--json"]);
    assert_eq!(list.code, 0, "stderr: {}", list.stderr);
    let list_doc = parse_json(&list.stdout);
    let filenames: Vec<&str> = list_doc
        .get("schemas")
        .and_then(Json::as_array)
        .unwrap()
        .iter()
        .filter_map(|item| string_field(item, "filename"))
        .collect();
    for filename in [
        "tekmerion.cli-error.v1.json",
        "tekmerion.diagnostic.v1.json",
        "tekmerion.diagnostic-codes.v1.json",
        "tekmerion.obstruction-explanation.v1.json",
    ] {
        assert!(
            filenames.contains(&filename),
            "schema list missing {filename}"
        );
    }
    let cli_error_schema = run(&["schema", "tekmerion.cli-error/1", "--json"]);
    assert_eq!(
        cli_error_schema.code, 0,
        "stderr: {}",
        cli_error_schema.stderr
    );
    assert_eq!(
        string_field(&parse_json(&cli_error_schema.stdout), "$id"),
        Some("tekmerion.cli-error/1")
    );

    let _ = fs::remove_dir_all(&state);
}

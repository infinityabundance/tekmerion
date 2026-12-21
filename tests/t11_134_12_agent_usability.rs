//! T11.134.12 acceptance tests: fresh-agent usability benchmark with eight
//! deterministic scripted scenarios over real CLI invocations. Native Rust
//! only; no Python invoked, no network, no repository mutation.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};

use tekmerion::tools::agent_usability::{
    measure, render_markdown, UsabilityOptions, DISCOVERY_MAX_OUTPUT_BYTES, SCENARIO_IDS,
    USABILITY_SCHEMA, USABILITY_SCHEMA_PATH,
};
use tekmerion::tools::json::{self, Json};
use tekmerion::tools::schema_validate;

static COUNTER: AtomicU64 = AtomicU64::new(0);

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn bin() -> &'static str {
    env!("CARGO_BIN_EXE_tekmerion")
}

fn bench_bin() -> &'static str {
    env!("CARGO_BIN_EXE_agent_usability_bench")
}

fn temp_dir(label: &str) -> PathBuf {
    let serial = COUNTER.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!(
        "tekmerion-t11-134-12-{label}-{}-{}-{}",
        std::process::id(),
        tekmerion::tools::execution_event::now_unix_ms(),
        serial
    ));
    fs::create_dir_all(&dir).expect("create temp dir");
    dir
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

fn scenario<'a>(doc: &'a Json, id: &str) -> &'a Json {
    doc.get("scenarios")
        .and_then(Json::as_array)
        .expect("scenarios")
        .iter()
        .find(|item| str_field(item, "id") == Some(id))
        .unwrap_or_else(|| panic!("missing scenario {id}"))
}

fn evidence_bool(s: &Json, key: &str) -> bool {
    s.get("evidence")
        .and_then(|evidence| bool_field(evidence, key))
        .unwrap_or(false)
}

fn evidence_u64(s: &Json, key: &str) -> u64 {
    s.get("evidence")
        .and_then(|evidence| u64_field(evidence, key))
        .unwrap_or(u64::MAX)
}

fn evidence_str<'a>(s: &'a Json, key: &str) -> Option<&'a str> {
    s.get("evidence")
        .and_then(|evidence| str_field(evidence, key))
}

fn scenario_check_passed(s: &Json, id: &str) -> bool {
    s.get("checks")
        .and_then(Json::as_array)
        .map(|checks| {
            checks.iter().any(|item| {
                str_field(item, "id") == Some(id) && bool_field(item, "passed") == Some(true)
            })
        })
        .unwrap_or(false)
}

fn normalized_decisions(doc: &Json) -> Json {
    let scenarios = doc
        .get("scenarios")
        .and_then(Json::as_array)
        .expect("scenarios")
        .iter()
        .map(|item| {
            let checks = item
                .get("checks")
                .and_then(Json::as_array)
                .expect("checks")
                .iter()
                .map(|check| {
                    Json::object([
                        ("id", check.get("id").cloned().unwrap_or(Json::Null)),
                        ("passed", check.get("passed").cloned().unwrap_or(Json::Null)),
                    ])
                })
                .collect();
            Json::object([
                ("id", item.get("id").cloned().unwrap_or(Json::Null)),
                ("passed", item.get("passed").cloned().unwrap_or(Json::Null)),
                (
                    "invocations",
                    item.get("invocations").cloned().unwrap_or(Json::Null),
                ),
                (
                    "unnecessary_recomputations",
                    item.get("unnecessary_recomputations")
                        .cloned()
                        .unwrap_or(Json::Null),
                ),
                (
                    "incorrect_agent_decisions",
                    item.get("incorrect_agent_decisions")
                        .cloned()
                        .unwrap_or(Json::Null),
                ),
                (
                    "incorrect_decision_details",
                    item.get("incorrect_decision_details")
                        .cloned()
                        .unwrap_or(Json::Null),
                ),
                (
                    "evidence",
                    item.get("evidence").cloned().unwrap_or(Json::Null),
                ),
                ("checks", Json::Arr(checks)),
            ])
        })
        .collect();
    let totals = doc.get("totals").cloned().unwrap_or(Json::Null);
    let stable_totals = Json::object([
        (
            "scenarios_total",
            totals.get("scenarios_total").cloned().unwrap_or(Json::Null),
        ),
        (
            "scenarios_passed",
            totals
                .get("scenarios_passed")
                .cloned()
                .unwrap_or(Json::Null),
        ),
        (
            "scenarios_failed",
            totals
                .get("scenarios_failed")
                .cloned()
                .unwrap_or(Json::Null),
        ),
        (
            "invocations",
            totals.get("invocations").cloned().unwrap_or(Json::Null),
        ),
        (
            "unnecessary_recomputations",
            totals
                .get("unnecessary_recomputations")
                .cloned()
                .unwrap_or(Json::Null),
        ),
        (
            "incorrect_agent_decisions",
            totals
                .get("incorrect_agent_decisions")
                .cloned()
                .unwrap_or(Json::Null),
        ),
        (
            "all_passed",
            totals.get("all_passed").cloned().unwrap_or(Json::Null),
        ),
    ]);
    Json::object([
        ("scenarios", Json::Arr(scenarios)),
        ("totals", stable_totals),
    ])
}

fn cleanup(dir: &Path) {
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn t11_134_12_agent_usability_all_eight_scenarios_and_deterministic_decisions() {
    let options = UsabilityOptions::new(repo_root(), bin());
    let first = measure(&options).expect("usability measurement");
    assert_eq!(
        str_field(&first, "schema"),
        Some(USABILITY_SCHEMA),
        "schema constant mismatch"
    );
    validate_schema(USABILITY_SCHEMA_PATH, &first);

    // Simulated-agent honesty and isolation are explicit in the result.
    let model = first.get("agent_model").expect("agent_model");
    assert_eq!(
        str_field(model, "kind"),
        Some("deterministic_scripted_agent_policy")
    );
    assert_eq!(bool_field(model, "llm_used"), Some(false));
    assert_eq!(bool_field(model, "network_used"), Some(false));
    assert_eq!(bool_field(model, "python_invoked"), Some(false));
    assert_eq!(bool_field(model, "deterministic"), Some(true));
    assert_eq!(bool_field(model, "path_isolated_empty"), Some(true));
    assert_eq!(
        bool_field(model, "external_commands_reachable"),
        Some(false)
    );
    let env = first.get("environment").expect("environment");
    assert_eq!(bool_field(env, "isolated_home"), Some(true));
    assert_eq!(bool_field(env, "isolated_state"), Some(true));
    assert_eq!(bool_field(env, "isolated_working_directory"), Some(true));

    let scenarios = first
        .get("scenarios")
        .and_then(Json::as_array)
        .expect("scenarios");
    assert_eq!(scenarios.len(), 8);
    let ids: Vec<&str> = scenarios
        .iter()
        .filter_map(|item| str_field(item, "id"))
        .collect();
    assert_eq!(ids, SCENARIO_IDS);
    for item in scenarios {
        assert_eq!(
            bool_field(item, "passed"),
            Some(true),
            "scenario failed: {}\n{}",
            str_field(item, "id").unwrap_or("?"),
            json::encode(item)
        );
        assert_eq!(bool_field(item, "passed"), Some(true));
        assert_eq!(u64_field(item, "incorrect_agent_decisions"), Some(0));
        assert!(item
            .get("incorrect_decision_details")
            .and_then(Json::as_array)
            .is_some_and(|items| items.is_empty()));
        let checks = item.get("checks").and_then(Json::as_array).expect("checks");
        assert!(!checks.is_empty());
        for check in checks {
            assert_eq!(
                bool_field(check, "passed"),
                Some(true),
                "check failed in {}: {}",
                str_field(item, "id").unwrap_or("?"),
                json::encode(check)
            );
        }
        let log = item
            .get("invocation_log")
            .and_then(Json::as_array)
            .expect("invocation_log");
        assert_eq!(
            log.len() as u64,
            u64_field(item, "invocations").unwrap_or(0),
            "invocation_log must match invocations for {}",
            str_field(item, "id").unwrap_or("?")
        );
        assert_eq!(
            u64_field(item, "output_bytes"),
            Some(
                u64_field(item, "stdout_bytes").unwrap_or(0)
                    + u64_field(item, "stderr_bytes").unwrap_or(0)
            )
        );
    }

    // (a) Discovery in one invocation with bounded output.
    let discovery = scenario(&first, "discovery_one_invocation");
    assert_eq!(u64_field(discovery, "invocations"), Some(1));
    assert!(
        u64_field(discovery, "output_bytes").unwrap_or(u64::MAX)
            <= DISCOVERY_MAX_OUTPUT_BYTES as u64
    );
    assert!(evidence_u64(discovery, "operations_count") >= 21);
    assert_eq!(evidence_u64(discovery, "required_commands_checked"), 11);
    assert!(evidence_u64(discovery, "schemas_count") >= 36);
    assert!(evidence_bool(discovery, "agent_usability_schema_listed"));
    assert!(!evidence_bool(discovery, "python_invoked"));
    assert!(!evidence_bool(discovery, "network_used"));
    assert!(scenario_check_passed(discovery, "commands_discovered"));
    assert!(scenario_check_passed(
        discovery,
        "schema_inventory_complete"
    ));

    // (b) Failure understanding in one structured diagnostic.
    let failure = scenario(&first, "failure_understanding_one_diagnostic");
    assert_eq!(u64_field(failure, "invocations"), Some(1));
    assert_eq!(
        evidence_str(failure, "outcome_class"),
        Some("INVALID_EVIDENCE")
    );
    assert_eq!(evidence_str(failure, "verdict"), Some("inconclusive"));
    assert_eq!(evidence_u64(failure, "exit_code"), 6);
    assert!(!evidence_bool(failure, "mathematical_disproof"));
    assert!(evidence_str(failure, "diagnostic_code").is_some_and(|code| code.starts_with("TKM-")));
    assert!(evidence_bool(failure, "reason_present"));
    assert!(evidence_bool(failure, "recovery_present"));
    let failure_actions = failure
        .get("evidence")
        .and_then(|evidence| evidence.get("next_actions"))
        .and_then(Json::as_array)
        .expect("failure next_actions");
    assert!(failure_actions
        .iter()
        .filter_map(Json::as_str)
        .any(|action| action == "repair_or_replace_evidence"));

    // (c) Incremental event retrieval: only new events, no duplicate payloads.
    let events = scenario(&first, "incremental_event_retrieval");
    assert_eq!(u64_field(events, "invocations"), Some(5));
    assert!(evidence_u64(events, "paused_event_count") > 0);
    assert!(evidence_u64(events, "incremental_event_count") > 0);
    assert_eq!(evidence_u64(events, "terminal_event_count"), 0);
    assert_eq!(evidence_u64(events, "terminal_returned_count"), 0);
    assert_eq!(
        evidence_u64(events, "incremental_returned_count"),
        evidence_u64(events, "incremental_event_count")
    );
    assert_eq!(evidence_u64(events, "duplicate_event_ids"), 0);
    assert_eq!(evidence_u64(events, "duplicate_payload_digests"), 0);
    assert_eq!(evidence_u64(events, "overlap_with_paused_ids"), 0);
    assert_eq!(evidence_u64(events, "overlap_with_paused_payloads"), 0);

    // (d) Equivalent verification reuse plus stale-source negative control.
    let reuse = scenario(&first, "equivalent_verification_reuse");
    assert_eq!(u64_field(reuse, "invocations"), Some(3));
    assert_eq!(u64_field(reuse, "unnecessary_recomputations"), Some(0));
    assert_eq!(evidence_str(reuse, "fresh_outcome_class"), Some("VERIFIED"));
    assert_eq!(
        evidence_str(reuse, "fresh_reuse_decision"),
        Some("recomputed")
    );
    assert_eq!(evidence_str(reuse, "repeat_outcome_class"), Some("REUSED"));
    assert_eq!(evidence_str(reuse, "repeat_reuse_decision"), Some("reused"));
    assert!(evidence_bool(reuse, "reused_from_matches_source"));
    assert!(!evidence_bool(
        reuse,
        "independent_check_performed_this_run"
    ));
    assert!(evidence_bool(reuse, "no_checker_stage_executed"));
    assert_eq!(
        evidence_str(reuse, "stale_source_outcome_class"),
        Some("VERIFIED")
    );
    assert_eq!(
        evidence_str(reuse, "stale_source_reuse_decision"),
        Some("recomputed")
    );
    assert!(evidence_bool(reuse, "stale_source_reason_explicit"));

    // (e) Option-change invalidation and rendering-only reuse.
    let options_s = scenario(&first, "option_change_invalidation");
    assert_eq!(u64_field(options_s, "invocations"), Some(3));
    assert_eq!(u64_field(options_s, "unnecessary_recomputations"), Some(0));
    assert_eq!(
        evidence_str(options_s, "semantic_outcome_class"),
        Some("VERIFIED")
    );
    assert_eq!(
        evidence_str(options_s, "semantic_reuse_decision"),
        Some("recomputed")
    );
    assert!(evidence_bool(options_s, "semantic_timeout_named"));
    let changed_components = options_s
        .get("evidence")
        .and_then(|evidence| evidence.get("semantic_changed_components"))
        .and_then(Json::as_array)
        .expect("semantic_changed_components");
    assert!(changed_components
        .iter()
        .filter_map(Json::as_str)
        .any(|component| component == "timeout_ms"));
    assert_eq!(
        evidence_str(options_s, "rendering_outcome_class"),
        Some("REUSED")
    );
    assert_eq!(
        evidence_str(options_s, "rendering_reuse_decision"),
        Some("reused")
    );
    assert!(evidence_bool(options_s, "rendering_reused_from_source"));
    assert!(!evidence_bool(options_s, "rendering_recomputed"));

    // (f) Blocking-dependency lookup and honest unavailable control.
    let blocking = scenario(&first, "blocking_dependency_lookup");
    assert_eq!(u64_field(blocking, "invocations"), Some(3));
    assert_eq!(evidence_u64(blocking, "blocking_query_invocations"), 1);
    assert_eq!(evidence_u64(blocking, "setup_invocations"), 1);
    assert_eq!(
        evidence_u64(blocking, "availability_control_invocations"),
        1
    );
    assert_eq!(
        evidence_str(blocking, "setup_outcome_class"),
        Some("INVALID_EVIDENCE")
    );
    assert_eq!(
        evidence_str(blocking, "blocking_dependency"),
        Some("stage:parse")
    );
    assert!(evidence_bool(blocking, "blocking_note_present"));
    assert!(evidence_bool(
        blocking,
        "blocking_node_evidence_supports_stage"
    ));
    assert!(!evidence_bool(blocking, "cold_dominant_available"));
    assert!(evidence_bool(blocking, "cold_dominant_id_is_null"));
    assert!(!evidence_bool(blocking, "cold_critical_path_available"));
    assert!(evidence_bool(blocking, "cold_critical_point_is_null"));
    assert!(evidence_bool(blocking, "cold_reason_present"));

    // (g) Interruption recovery: paused status, resume, no duplicates/loss.
    let recovery = scenario(&first, "interruption_recovery");
    assert_eq!(u64_field(recovery, "invocations"), Some(7));
    assert_eq!(
        evidence_str(recovery, "pause_schema"),
        Some("tekmerion.run-pause/1")
    );
    assert!(evidence_bool(recovery, "paused_status_reported"));
    assert_eq!(evidence_str(recovery, "resumed_verdict"), Some("verified"));
    assert_eq!(
        evidence_str(recovery, "resumed_outcome_class"),
        Some("VERIFIED")
    );
    assert!(evidence_bool(recovery, "resumed_same_run_id"));
    assert_eq!(evidence_u64(recovery, "before_event_count"), 4);
    assert_eq!(evidence_u64(recovery, "new_event_count"), 14);
    assert_eq!(evidence_u64(recovery, "inspect_event_count"), 18);
    assert_eq!(evidence_u64(recovery, "duplicate_event_ids"), 0);
    assert_eq!(evidence_u64(recovery, "duplicate_payload_digests"), 0);
    assert!(evidence_bool(recovery, "no_event_loss"));
    assert!(evidence_bool(
        recovery,
        "committed_fixture_sha256_unchanged"
    ));
    assert!(evidence_bool(
        recovery,
        "resume_certificate_integrity_intact"
    ));

    // (h) Offline evidence validation in unrelated temp workdir/state dir.
    let offline = scenario(&first, "offline_evidence_validation");
    assert_eq!(u64_field(offline, "invocations"), Some(2));
    assert!(evidence_bool(offline, "export_integrity_ok"));
    assert!(evidence_bool(offline, "payload_included"));
    assert!(evidence_u64(offline, "payload_bytes") > 0);
    assert!(!evidence_bool(offline, "verdict_issued_by_export"));
    assert_eq!(evidence_u64(offline, "offline_exit_code"), 0);
    assert_eq!(evidence_str(offline, "offline_verdict"), Some("verified"));
    assert_eq!(
        evidence_str(offline, "offline_outcome_class"),
        Some("VERIFIED")
    );
    assert!(evidence_bool(offline, "offline_reused_from_null"));
    assert!(evidence_bool(offline, "offline_certificate_intact"));
    assert!(evidence_bool(offline, "offline_isolated_state_created"));
    assert!(evidence_bool(offline, "offline_state_distinct_from_export"));

    // Totals are consistent with the scenario list.
    let totals = first.get("totals").expect("totals");
    assert_eq!(u64_field(totals, "scenarios_total"), Some(8));
    assert_eq!(u64_field(totals, "scenarios_passed"), Some(8));
    assert_eq!(u64_field(totals, "scenarios_failed"), Some(0));
    assert_eq!(bool_field(totals, "all_passed"), Some(true));
    assert_eq!(u64_field(totals, "incorrect_agent_decisions"), Some(0));
    assert_eq!(u64_field(totals, "unnecessary_recomputations"), Some(0));
    assert_eq!(u64_field(totals, "invocations"), Some(25));
    let summed_invocations: u64 = scenarios
        .iter()
        .map(|item| u64_field(item, "invocations").unwrap_or(0))
        .sum();
    let summed_output: u64 = scenarios
        .iter()
        .map(|item| u64_field(item, "output_bytes").unwrap_or(0))
        .sum();
    assert_eq!(u64_field(totals, "invocations"), Some(summed_invocations));
    assert_eq!(u64_field(totals, "output_bytes"), Some(summed_output));

    let markdown = render_markdown(&first);
    assert!(markdown.contains("Simulated-agent honesty"));
    assert!(markdown.contains("deterministic_scripted_agent_policy"));
    assert!(markdown.contains("not a human or LLM evaluation"));
    assert!(markdown.contains("Scenario results"));
    assert!(markdown.contains("Limitations"));
    for id in SCENARIO_IDS {
        assert!(markdown.contains(id), "markdown missing scenario {id}");
    }

    // Decisions/check results/evidence are deterministic across repeated runs;
    // elapsed time and generated_unix_ms are deliberately excluded.
    let second = measure(&options).expect("second usability measurement");
    validate_schema(USABILITY_SCHEMA_PATH, &second);
    assert_eq!(
        json::encode(&normalized_decisions(&first)),
        json::encode(&normalized_decisions(&second)),
        "deterministic decisions/evidence differ between runs"
    );
}

struct CliOutcome {
    code: i32,
    stdout: String,
    stderr: String,
}

fn run_cli_isolated(
    cwd: &Path,
    home: &Path,
    state: &Path,
    empty_bin: &Path,
    args: &[&str],
) -> CliOutcome {
    let mut command = Command::new(bin());
    command.current_dir(cwd).args(args);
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
        "PYTHON",
        "PYTHONHOME",
        "PYTHONPATH",
    ] {
        command.env_remove(key);
    }
    command.env("PATH", empty_bin);
    command.env("HOME", home);
    command.env("TEKMERION_STATE_DIR", state);
    command.env("NO_COLOR", "1");
    command.env("TEKMERION_ASCII", "1");
    command.env("TEKMERION_REDUCED_MOTION", "1");
    command.env("TERM", "dumb");
    command.env("CI", "1");
    let output = command.output().expect("run tekmerion");
    CliOutcome {
        code: output.status.code().unwrap_or(-1),
        stdout: String::from_utf8_lossy(&output.stdout).into_owned(),
        stderr: String::from_utf8_lossy(&output.stderr).into_owned(),
    }
}

fn tamper_first_cnf_blob(data: &str) -> String {
    let mut lines: Vec<String> = data.split_inclusive('\n').map(str::to_string).collect();
    for line in lines.iter_mut() {
        if line.starts_with("blob cnf ") {
            let stripped = line.trim_end_matches('\n').to_string();
            let last = stripped.chars().last().unwrap_or('0');
            let replacement = if last == '1' { '0' } else { '1' };
            let mut prefix = stripped[..stripped.len() - last.len_utf8()].to_string();
            prefix.push(replacement);
            if line.ends_with('\n') {
                prefix.push('\n');
            }
            *line = prefix;
            break;
        }
    }
    lines.concat()
}

#[test]
fn t11_134_12_agent_usability_binary_writes_artifacts_and_offline_tamper_is_rejected() {
    let out_dir = temp_dir("binary");
    let output = Command::new(bench_bin())
        .current_dir(repo_root())
        .args([
            "--repo",
            repo_root().to_str().unwrap(),
            "--bin",
            bin(),
            "--measurements-dir",
            out_dir.to_str().unwrap(),
        ])
        .output()
        .expect("run agent_usability_bench");
    assert!(
        output.status.success(),
        "bench binary failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let stdout = String::from_utf8_lossy(&output.stdout);
    let summary = parse_json(&stdout);
    assert_eq!(str_field(&summary, "schema"), Some(USABILITY_SCHEMA));
    assert_eq!(bool_field(&summary, "all_passed"), Some(true));
    assert_eq!(u64_field(&summary, "scenarios_passed"), Some(8));
    assert_eq!(u64_field(&summary, "scenarios_total"), Some(8));
    let json_path = out_dir.join("agent-usability.json");
    let md_path = out_dir.join("agent-usability.md");
    assert!(json_path.is_file());
    assert!(md_path.is_file());
    let json_doc = parse_json(&fs::read_to_string(&json_path).expect("read json"));
    validate_schema(USABILITY_SCHEMA_PATH, &json_doc);
    let markdown = fs::read_to_string(&md_path).expect("read markdown");
    assert!(markdown.contains("Simulated-agent honesty"));
    assert!(markdown.contains("Scenario results"));
    assert!(markdown.contains("offline_evidence_validation"));
    cleanup(&out_dir);

    // No Python/external command invocation in the harness sources and result.
    let harness_src = fs::read_to_string(repo_root().join("src/tools/agent_usability.rs"))
        .expect("read harness source");
    let bench_src = fs::read_to_string(repo_root().join("src/bin/agent_usability_bench.rs"))
        .expect("read bench binary source");
    for source in [&harness_src, &bench_src] {
        assert!(!source.contains("python3"));
        assert!(!source.contains("Command::new(\"python"));
        assert!(!source.contains(".py"));
    }
    let model = json_doc.get("agent_model").expect("agent_model");
    assert_eq!(bool_field(model, "python_invoked"), Some(false));
    assert_eq!(bool_field(model, "llm_used"), Some(false));
    assert_eq!(bool_field(model, "network_used"), Some(false));
    assert_eq!(
        bool_field(model, "external_commands_reachable"),
        Some(false)
    );

    // Negative decision: tampered portable evidence is refused offline with a
    // structured INVALID_EVIDENCE diagnostic, not accepted or mislabelled as a
    // mathematical disproof.
    let work = temp_dir("tamper");
    let export_cwd = work.join("export");
    let offline_cwd = work.join("offline");
    let home = work.join("home");
    let export_state = work.join("export-state");
    let offline_state = work.join("offline-state");
    let empty_bin = work.join("empty-bin");
    for dir in [
        &export_cwd,
        &offline_cwd,
        &home,
        &export_state,
        &offline_state,
        &empty_bin,
    ] {
        fs::create_dir_all(dir).expect("create tamper temp dir");
    }
    let cert = repo_root().join("tests/fixtures/native/add_comm_8.cert");
    let export = run_cli_isolated(
        &export_cwd,
        &home,
        &export_state,
        &empty_bin,
        &[
            "evidence",
            "export",
            cert.to_str().unwrap(),
            "--repo",
            repo_root().to_str().unwrap(),
            "--json",
        ],
    );
    assert_eq!(export.code, 0, "stderr: {}", export.stderr);
    let export_doc = parse_json(&export.stdout);
    validate_schema("schemas/tekmerion.evidence-portable.v1.json", &export_doc);
    let payload = export_doc
        .get("payload")
        .and_then(|p| str_field(p, "data"))
        .expect("portable payload data");
    let valid_path = offline_cwd.join("portable.cert");
    let tampered_path = offline_cwd.join("tampered.cert");
    fs::write(&valid_path, payload.as_bytes()).expect("write valid portable");
    let tampered = tamper_first_cnf_blob(payload);
    assert_ne!(tampered, payload);
    fs::write(&tampered_path, tampered.as_bytes()).expect("write tampered portable");

    let valid = run_cli_isolated(
        &offline_cwd,
        &home,
        &offline_state,
        &empty_bin,
        &[
            "check",
            valid_path.to_str().unwrap(),
            "--offline",
            "--format",
            "json",
            "--quiet",
            "--repo",
            repo_root().to_str().unwrap(),
            "--state-dir",
            offline_state.to_str().unwrap(),
        ],
    );
    assert_eq!(valid.code, 0, "stderr: {}", valid.stderr);
    let valid_doc = parse_json(&valid.stdout);
    validate_schema("schemas/tekmerion.completion-report.v1.json", &valid_doc);
    assert_eq!(str_field(&valid_doc, "verdict"), Some("verified"));
    assert_eq!(str_field(&valid_doc, "outcome_class"), Some("VERIFIED"));

    let rejected = run_cli_isolated(
        &offline_cwd,
        &home,
        &offline_state,
        &empty_bin,
        &[
            "check",
            tampered_path.to_str().unwrap(),
            "--offline",
            "--format",
            "json",
            "--quiet",
            "--repo",
            repo_root().to_str().unwrap(),
            "--state-dir",
            offline_state.to_str().unwrap(),
        ],
    );
    assert_eq!(rejected.code, 6, "stderr: {}", rejected.stderr);
    let rejected_doc = parse_json(&rejected.stdout);
    validate_schema("schemas/tekmerion.completion-report.v1.json", &rejected_doc);
    assert_eq!(str_field(&rejected_doc, "verdict"), Some("inconclusive"));
    assert_eq!(
        str_field(&rejected_doc, "outcome_class"),
        Some("INVALID_EVIDENCE")
    );
    assert_eq!(
        bool_field(&rejected_doc, "mathematical_disproof"),
        Some(false)
    );
    assert!(
        str_field(&rejected_doc, "diagnostic_code").is_some_and(|code| code.starts_with("TKM-"))
    );
    let actions: Vec<&str> = rejected_doc
        .get("next_actions")
        .and_then(Json::as_array)
        .expect("next_actions")
        .iter()
        .filter_map(|item| str_field(item, "action"))
        .collect();
    assert!(actions.contains(&"repair_or_replace_evidence"));
    cleanup(&work);
}

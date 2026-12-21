//! T11.133.10 acceptance/regression gates: frontier CLI quality benchmark,
//! empirical scorecard, machine-readable validity, environment matrix,
//! PTY/cancellation, fault/replay/renderer containment, bounded telemetry and
//! ETA calibration honesty. Native Rust only; no Python, no network, no
//! repository mutation.

use std::path::PathBuf;

use tekmerion::tools::cli_quality::{
    measure, measure_agent_contract_checks, measure_cancellation_checks,
    measure_diagnostics_checks, measure_eta_calibration_checks, measure_machine_readable_checks,
    measure_mathematical_observability_checks, measure_non_tty_environment_checks,
    measure_pipe_safety_checks, measure_presentation_checks, measure_renderer_containment_checks,
    measure_replay_checks, measure_telemetry_memory_checks, measure_terminal_restoration_checks,
    render_measurements_markdown, render_scorecard_markdown, scorecard, QualityOptions,
    QUALITY_SCHEMA, QUALITY_SCHEMA_PATH, SCORECARD_SCHEMA, SCORECARD_SCHEMA_PATH,
};
use tekmerion::tools::json::{self, Json};
use tekmerion::tools::schema_validate;

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn bin() -> &'static str {
    env!("CARGO_BIN_EXE_tekmerion")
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

fn f64_field(value: &Json, key: &str) -> Option<f64> {
    value.get(key).and_then(Json::as_f64)
}

fn u64_field(value: &Json, key: &str) -> Option<u64> {
    value.get(key).and_then(Json::as_u64)
}

fn bool_field(value: &Json, key: &str) -> Option<bool> {
    value.get(key).and_then(Json::as_bool)
}

fn get_bool(doc: &Json, section: &str, key: &str) -> bool {
    doc.get(section)
        .and_then(|s| s.get(key))
        .and_then(Json::as_bool)
        .unwrap_or(false)
}

fn set_number(value: &mut Json, section: &str, key: &str, number: f64) {
    if let Some(Json::Obj(map)) = value.get_mut(section) {
        map.insert(key.to_string(), Json::Num(number));
    }
}

fn dimension_score(doc: &Json, id: &str) -> f64 {
    doc.get("dimensions")
        .and_then(Json::as_array)
        .expect("dimensions")
        .iter()
        .find(|item| item.get("id").and_then(Json::as_str) == Some(id))
        .and_then(|item| item.get("score"))
        .and_then(Json::as_f64)
        .expect("dimension score")
}

#[test]
fn t11_133_10_benchmark_measurement_schema_and_scorecard_reproducible() {
    let options = QualityOptions::fast(repo_root(), bin());
    let measurement = measure(&options).expect("measurement");
    assert_eq!(
        measurement.get("schema").and_then(Json::as_str),
        Some(QUALITY_SCHEMA)
    );
    validate_schema(QUALITY_SCHEMA_PATH, &measurement);

    // In-process invariants and bounded/target consistency (host-dependent
    // timings use generous bounds; exact actuals live in the measurement).
    assert!(get_bool(
        &measurement,
        "machine_readable",
        "all_parse_valid"
    ));
    assert!(get_bool(
        &measurement,
        "machine_readable",
        "all_schema_valid"
    ));
    assert!(get_bool(
        &measurement,
        "machine_readable",
        "validity_100_percent"
    ));
    assert!(get_bool(&measurement, "semantic_equivalence", "equivalent"));
    assert!(get_bool(
        &measurement,
        "semantic_equivalence",
        "direct_matches"
    ));
    assert!(get_bool(
        &measurement,
        "mathematical_observability",
        "all_passed"
    ));
    assert!(get_bool(&measurement, "terminal_restoration", "all_passed"));
    assert!(get_bool(&measurement, "cancellation", "all_passed"));
    assert!(get_bool(&measurement, "replay", "deterministic"));
    assert!(get_bool(&measurement, "replay", "all_passed"));
    assert!(get_bool(&measurement, "renderer_containment", "all_passed"));
    assert!(get_bool(&measurement, "pipe_safety", "all_passed"));
    assert!(get_bool(
        &measurement,
        "bounded_telemetry_memory",
        "bounded"
    ));
    assert!(get_bool(
        &measurement,
        "bounded_telemetry_memory",
        "all_passed"
    ));
    assert!(get_bool(&measurement, "presentation", "all_passed"));
    assert!(get_bool(&measurement, "non_tty_environment", "all_passed"));
    assert!(get_bool(
        &measurement,
        "non_tty_environment",
        "zero_escape_bytes"
    ));
    assert!(get_bool(&measurement, "refresh", "cap_enforced"));
    assert!(get_bool(&measurement, "refresh", "meets_target"));
    assert!(get_bool(&measurement, "diagnostics", "all_passed"));
    assert!(get_bool(&measurement, "agent_contract", "all_passed"));

    let startup = measurement.get("startup").expect("startup");
    let startup_median = f64_field(startup, "median_ms").expect("startup median");
    assert!(startup_median >= 0.0 && startup_median < 1000.0);
    assert!(u64_field(startup, "iterations").unwrap_or(0) >= 1);
    assert_eq!(
        bool_field(startup, "meets_target"),
        Some(startup_median < f64_field(startup, "target_ms").unwrap())
    );

    let feedback = measurement.get("first_feedback").expect("first_feedback");
    let feedback_median = f64_field(feedback, "median_ms").expect("feedback median");
    assert!(feedback_median >= 0.0 && feedback_median < 1000.0);
    assert!(bool_field(feedback, "observed_activity").unwrap_or(false));
    assert!(bool_field(feedback, "meets_target").unwrap_or(false));

    let overhead = measurement
        .get("instrumentation_overhead")
        .expect("overhead");
    assert!(bool_field(overhead, "available").unwrap_or(false));
    let overhead_mean = f64_field(overhead, "overhead_mean_percent").expect("overhead mean");
    let overhead_target = f64_field(overhead, "target_percent").expect("overhead target");
    assert!(overhead_mean.is_finite());
    assert_eq!(
        bool_field(overhead, "meets_target"),
        Some(overhead_mean < overhead_target)
    );
    assert!(u64_field(overhead, "iterations").unwrap_or(0) >= 1);
    assert!(overhead.get("benchmark").is_some());

    let eta = measurement.get("eta_calibration").expect("eta");
    let holdout = u64_field(eta, "holdout_samples").unwrap_or(0);
    assert!(holdout >= 1, "expected at least one held-out sample");
    assert_eq!(
        bool_field(eta, "sample_count_sufficient"),
        Some(holdout >= 10)
    );
    if holdout < 10 {
        let limitation = eta.get("limitation").and_then(Json::as_str).unwrap_or("");
        assert!(
            limitation.contains("<10"),
            "small-holdout limitation must be disclosed: {limitation}"
        );
    }

    // Scorecard is derived from this measurement, valid, reproducible, and
    // responds to degraded measurements rather than being hardcoded.
    let first = scorecard(&measurement);
    let second = scorecard(&measurement);
    assert_eq!(json::encode(&first), json::encode(&second));
    assert_eq!(
        first.get("schema").and_then(Json::as_str),
        Some(SCORECARD_SCHEMA)
    );
    validate_schema(SCORECARD_SCHEMA_PATH, &first);
    let weights = first
        .get("weights")
        .and_then(Json::as_obj)
        .expect("weights");
    let weight_sum: f64 = weights.values().filter_map(Json::as_f64).sum();
    assert!(
        (weight_sum - 100.0).abs() < 1e-6,
        "weights sum {weight_sum}"
    );
    assert_eq!(weights.len(), 8);
    let dimensions = first
        .get("dimensions")
        .and_then(Json::as_array)
        .expect("dimensions");
    assert_eq!(dimensions.len(), 8);
    for dim in dimensions {
        let score = dim.get("score").and_then(Json::as_f64).unwrap_or(-1.0);
        assert!(
            (0.0..=100.0).contains(&score),
            "score out of range: {dim:?}"
        );
        assert!(dim
            .get("formula")
            .and_then(Json::as_str)
            .is_some_and(|f| !f.is_empty()));
        assert!(!dim
            .get("evidence")
            .and_then(Json::as_array)
            .unwrap_or(&vec![])
            .is_empty());
    }
    let overall = first
        .get("overall_score")
        .and_then(Json::as_f64)
        .expect("overall");
    assert!((0.0..=100.0).contains(&overall));
    let interpretation = first
        .get("interpretation")
        .and_then(Json::as_str)
        .unwrap_or("");
    if overall >= 90.0 {
        assert!(
            interpretation.contains("frontier candidate") || interpretation.contains("exceptional")
        );
    }
    for key in [
        "beautiful_uv",
        "fast_ripgrep",
        "explanatory_rustc",
        "composable_unix",
        "mathematically_self_explaining",
    ] {
        let quality = first
            .get("five_qualities")
            .and_then(|q| q.get(key))
            .unwrap_or_else(|| panic!("missing five-quality {key}"));
        assert!(quality
            .get("assessment")
            .and_then(Json::as_str)
            .is_some_and(|text| !text.is_empty()));
        assert!(quality.get("evidence").and_then(Json::as_array).is_some());
        assert!(quality.get("remaining").and_then(Json::as_array).is_some());
    }
    assert!(!first
        .get("gaps_not_yet_measured")
        .and_then(Json::as_array)
        .unwrap_or(&vec![])
        .is_empty());

    let before_responsiveness = dimension_score(&first, "responsiveness");
    let mut degraded = measurement.clone();
    set_number(&mut degraded, "startup", "median_ms", 400.0);
    set_number(&mut degraded, "first_feedback", "median_ms", 400.0);
    if let Some(Json::Obj(map)) = degraded.get_mut("refresh") {
        map.insert("meets_target".into(), Json::Bool(false));
        map.insert("observed_hz".into(), Json::Num(48.0));
    }
    let degraded_scorecard = scorecard(&degraded);
    validate_schema(SCORECARD_SCHEMA_PATH, &degraded_scorecard);
    let after_responsiveness = dimension_score(&degraded_scorecard, "responsiveness");
    assert!(
        after_responsiveness < before_responsiveness,
        "unmet responsiveness targets must reduce the score"
    );
    assert!(
        degraded_scorecard
            .get("overall_score")
            .and_then(Json::as_f64)
            .unwrap_or(101.0)
            <= overall
    );

    let before_agent = dimension_score(&first, "agent_usability");
    let mut broken = measurement.clone();
    if let Some(Json::Obj(map)) = broken.get_mut("machine_readable") {
        map.insert("parse_validity_rate".into(), Json::Num(0.5));
        map.insert("schema_validity_rate".into(), Json::Num(0.5));
        map.insert("all_parse_valid".into(), Json::Bool(false));
    }
    let broken_scorecard = scorecard(&broken);
    let after_agent = dimension_score(&broken_scorecard, "agent_usability");
    assert!(
        after_agent < before_agent,
        "broken machine-readable validity must reduce agent usability"
    );

    let measurements_md = render_measurements_markdown(&measurement);
    assert!(measurements_md.contains("Targets vs actuals"));
    assert!(measurements_md.contains("ETA calibration"));
    let scorecard_md = render_scorecard_markdown(&first);
    assert!(scorecard_md.contains("Dimensions"));
    assert!(scorecard_md.contains("Five qualities"));
    assert!(scorecard_md.contains("Gaps not yet measured"));
}

#[test]
fn t11_133_10_presentation_and_non_tty_environment_are_truthful() {
    let presentation = measure_presentation_checks().expect("presentation checks");
    assert!(
        bool_field(&presentation, "all_passed").unwrap_or(false),
        "presentation checks failed: {}",
        json::encode(&presentation)
    );
    for id in [
        "presentation_semantic_lines_equal",
        "detailed_adds_information",
        "interactive_esc_and_braille",
        "compact_and_detailed_no_escape",
        "ascii_fallback_ascii_only",
        "adaptive_tiers_visible",
        "completion_transition_present",
        "narrow_width_bounded",
        "deterministic_snapshots",
        "spinner_does_not_advance_math",
        "stall_no_animation",
    ] {
        let passed = presentation
            .get("checks")
            .and_then(Json::as_array)
            .and_then(|items| {
                items
                    .iter()
                    .find(|item| item.get("id").and_then(Json::as_str) == Some(id))
            })
            .and_then(|item| item.get("passed"))
            .and_then(Json::as_bool);
        assert_eq!(passed, Some(true), "check {id} must pass");
    }

    let env = measure_non_tty_environment_checks(&repo_root(), std::path::Path::new(bin()))
        .expect("environment matrix");
    assert!(
        bool_field(&env, "all_passed").unwrap_or(false),
        "environment matrix failed: {}",
        json::encode(&env)
    );
    assert_eq!(u64_field(&env, "total_escape_bytes"), Some(0));
    assert!(bool_field(&env, "zero_escape_bytes").unwrap_or(false));
    assert!(!bool_field(&env, "braille_any").unwrap_or(true));
    assert!(bool_field(&env, "ascii_cases_ok").unwrap_or(false));
    assert!(bool_field(&env, "interactive_degraded_ok").unwrap_or(false));
    assert!(bool_field(&env, "narrow_ok").unwrap_or(false));
    assert!(bool_field(&env, "quiet_ok").unwrap_or(false));
    assert_eq!(
        u64_field(&env, "cases_passed"),
        u64_field(&env, "cases_total")
    );
    let cases = env.get("cases").and_then(Json::as_array).expect("cases");
    assert!(cases.len() >= 10);
    for case in cases {
        assert_eq!(u64_field(case, "esc_stdout"), Some(0), "{case:?}");
        assert_eq!(u64_field(case, "esc_stderr"), Some(0), "{case:?}");
        assert_eq!(bool_field(case, "braille"), Some(false), "{case:?}");
        assert_eq!(bool_field(case, "passed"), Some(true), "{case:?}");
    }

    let pipe =
        measure_pipe_safety_checks(&repo_root(), std::path::Path::new(bin())).expect("pipe safety");
    assert!(
        bool_field(&pipe, "all_passed").unwrap_or(false),
        "pipe safety failed: {}",
        json::encode(&pipe)
    );
}

#[test]
fn t11_133_10_pty_terminal_restoration_and_cancellation_safety() {
    let pty = measure_terminal_restoration_checks(&repo_root(), std::path::Path::new(bin()))
        .expect("terminal restoration");
    assert!(
        bool_field(&pty, "all_passed").unwrap_or(false),
        "terminal restoration failed: {}",
        json::encode(&pty)
    );
    assert_eq!(
        u64_field(&pty, "checks_passed"),
        u64_field(&pty, "checks_total")
    );
    assert!(bool_field(
        &pty.get("normal").cloned().unwrap_or(Json::Null),
        "terminal_line_restored"
    )
    .unwrap_or(false));
    for signal in ["sigint", "sigterm"] {
        let case = pty.get(signal).cloned().unwrap_or(Json::Null);
        assert_eq!(u64_field(&case, "exit_code"), Some(7), "{signal}: {case:?}");
        assert_eq!(bool_field(&case, "no_orphan"), Some(true), "{signal}");
        assert_eq!(
            bool_field(&case, "terminal_line_restored"),
            Some(true),
            "{signal}"
        );
        assert_eq!(bool_field(&case, "all_passed"), Some(true), "{signal}");
    }

    let cancellation = measure_cancellation_checks(&repo_root(), std::path::Path::new(bin()))
        .expect("cancellation");
    assert!(
        bool_field(&cancellation, "all_passed").unwrap_or(false),
        "cancellation failed: {}",
        json::encode(&cancellation)
    );
    assert_eq!(
        u64_field(&cancellation, "cases_passed"),
        u64_field(&cancellation, "cases_total")
    );
    let cases = cancellation
        .get("cases")
        .and_then(Json::as_array)
        .expect("cases");
    let names: Vec<&str> = cases
        .iter()
        .filter_map(|case| case.get("name").and_then(Json::as_str))
        .collect();
    for expected in ["timeout-budget", "sigint", "sigterm", "pause-boundary"] {
        assert!(
            names.contains(&expected),
            "missing cancellation case {expected}"
        );
    }
    let timeout = cases
        .iter()
        .find(|case| case.get("name").and_then(Json::as_str) == Some("timeout-budget"))
        .expect("timeout case");
    assert_eq!(u64_field(timeout, "exit_code"), Some(8));
    assert_eq!(u64_field(timeout, "expected_exit"), Some(8));
    for case in cases {
        assert_eq!(bool_field(case, "passed"), Some(true), "{case:?}");
    }
}

#[test]
fn t11_133_10_fault_stall_replay_and_renderer_containment() {
    let presentation = measure_presentation_checks().expect("presentation");
    let progress_truthfulness = presentation
        .get("spinner_does_not_advance_math")
        .and_then(Json::as_bool)
        == Some(true)
        && presentation
            .get("stall_no_animation")
            .and_then(Json::as_bool)
            == Some(true);
    assert!(progress_truthfulness);

    let math = measure_mathematical_observability_checks(
        &repo_root(),
        std::path::Path::new(bin()),
        progress_truthfulness,
    )
    .expect("mathematical observability");
    assert!(
        bool_field(&math, "all_passed").unwrap_or(false),
        "mathematical observability failed: {}",
        json::encode(&math)
    );
    assert!(bool_field(&math, "stall_fault_injection_sets_progress_stopped").unwrap_or(false));
    assert!(bool_field(&math, "reuse_unavailable_with_reason").unwrap_or(false));
    assert!(bool_field(&math, "task_target_unavailable_with_reason").unwrap_or(false));

    let replay = measure_replay_checks(&repo_root(), std::path::Path::new(bin())).expect("replay");
    assert!(
        bool_field(&replay, "all_passed").unwrap_or(false),
        "replay failed: {}",
        json::encode(&replay)
    );
    assert!(bool_field(&replay, "deterministic").unwrap_or(false));
    assert!(bool_field(&replay, "journal_schema_valid").unwrap_or(false));
    assert!(bool_field(&replay, "event_count_matches").unwrap_or(false));
    assert!(u64_field(&replay, "journal_events").unwrap_or(0) > 0);

    let containment =
        measure_renderer_containment_checks(&repo_root()).expect("renderer containment");
    assert!(
        bool_field(&containment, "all_passed").unwrap_or(false),
        "renderer containment failed: {}",
        json::encode(&containment)
    );
    assert!(bool_field(&containment, "error_renderer_degraded").unwrap_or(false));
    assert!(bool_field(&containment, "panic_renderer_degraded").unwrap_or(false));
    assert!(bool_field(&containment, "error_projection_equal").unwrap_or(false));
    assert!(bool_field(&containment, "panic_projection_equal").unwrap_or(false));
    assert!(bool_field(&containment, "verdict_preserved").unwrap_or(false));
}

#[test]
fn t11_133_10_telemetry_bounds_and_eta_calibration_honesty() {
    let telemetry = measure_telemetry_memory_checks(&repo_root(), std::path::Path::new(bin()))
        .expect("telemetry memory");
    assert!(
        bool_field(&telemetry, "all_passed").unwrap_or(false),
        "telemetry checks failed: {}",
        json::encode(&telemetry)
    );
    assert!(bool_field(&telemetry, "bounded").unwrap_or(false));
    let synthetic = telemetry
        .get("synthetic_queue")
        .cloned()
        .unwrap_or(Json::Null);
    assert_eq!(bool_field(&synthetic, "bounded"), Some(true));
    assert_eq!(
        u64_field(&synthetic, "retained"),
        u64_field(&synthetic, "capacity")
    );
    assert_eq!(
        u64_field(&synthetic, "dropped"),
        u64_field(&synthetic, "expected_dropped")
    );
    let representative = telemetry
        .get("representative_run")
        .cloned()
        .unwrap_or(Json::Null);
    assert_eq!(u64_field(&representative, "event_queue_dropped"), Some(0));
    let state_bytes = u64_field(&telemetry, "state_dir_bytes").unwrap_or(u64::MAX);
    assert!(state_bytes < 4_194_304, "state dir size {state_bytes}");
    let journal_bytes = u64_field(&representative, "journal_bytes").unwrap_or(u64::MAX);
    assert!(journal_bytes > 0 && journal_bytes < 1_048_576);

    let eta = measure_eta_calibration_checks(&repo_root(), std::path::Path::new(bin()), 3)
        .expect("eta calibration");
    assert!(
        bool_field(&eta, "all_passed").unwrap_or(false),
        "eta calibration checks failed: {}",
        json::encode(&eta)
    );
    let holdout = u64_field(&eta, "holdout_samples").unwrap_or(0);
    let total = u64_field(&eta, "total_samples").unwrap_or(0);
    assert!(total >= 3, "expected real verify samples, got {total}");
    assert!(holdout >= 1, "expected held-out sample, got {holdout}");
    assert_eq!(
        bool_field(&eta, "sample_count_sufficient"),
        Some(holdout >= 10)
    );
    assert!(u64_field(&eta, "runs").unwrap_or(0) >= 3);
    assert!(bool_field(&eta, "duration_available").unwrap_or(false));
    assert!(f64_field(&eta, "duration_mae_ms").is_some());
    assert!(f64_field(&eta, "interval_coverage").is_some());
    assert!(f64_field(&eta, "resource_exhausted_brier_score").is_some());
    if holdout < 10 {
        let limitation = eta.get("limitation").and_then(Json::as_str).unwrap_or("");
        assert!(
            limitation.contains("<10"),
            "small holdout limitation must be explicit: {limitation}"
        );
    }
    let evaluation = eta.get("evaluation").expect("evaluation");
    assert_eq!(
        evaluation.get("schema").and_then(Json::as_str),
        Some("tekmerion.calibration-eval/1")
    );
    assert_eq!(u64_field(evaluation, "holdout_samples"), Some(holdout));
    assert!(
        bool_field(&eta, "evaluation_deterministic")
            .or_else(|| {
                eta.get("checks")
                    .and_then(Json::as_array)
                    .and_then(|items| {
                        items
                            .iter()
                            .find(|item| {
                                item.get("id").and_then(Json::as_str)
                                    == Some("evaluation_deterministic")
                            })
                            .and_then(|item| item.get("passed"))
                            .and_then(Json::as_bool)
                    })
            })
            .unwrap_or(false),
        "held-out evaluation must be deterministic"
    );
}

#[test]
fn t11_133_10_machine_readable_agent_contract_and_diagnostics() {
    let machine = measure_machine_readable_checks(&repo_root(), std::path::Path::new(bin()))
        .expect("machine readable");
    assert!(
        bool_field(&machine, "all_passed").unwrap_or(false),
        "machine-readable validity failed: {}",
        json::encode(&machine)
    );
    assert_eq!(bool_field(&machine, "validity_100_percent"), Some(true));
    assert_eq!(f64_field(&machine, "parse_validity_rate"), Some(1.0));
    assert_eq!(f64_field(&machine, "schema_validity_rate"), Some(1.0));
    assert!(u64_field(&machine, "total_commands").unwrap_or(0) >= 20);
    assert!(u64_field(&machine, "schema_checked_count").unwrap_or(0) >= 10);
    assert!(machine
        .get("failures")
        .and_then(Json::as_array)
        .map(|items| items.is_empty())
        .unwrap_or(false));
    let commands = machine
        .get("commands")
        .and_then(Json::as_array)
        .expect("commands");
    for command in commands {
        assert_eq!(bool_field(command, "parse_ok"), Some(true), "{command:?}");
        if bool_field(command, "schema_checked").unwrap_or(false) {
            assert_eq!(
                bool_field(command, "schema_valid"),
                Some(true),
                "{command:?}"
            );
        }
    }
    // Every parse-only command carries an explicit reason.
    let parse_only = machine
        .get("parse_only_reasons")
        .and_then(Json::as_array)
        .map(|items| items.to_vec())
        .unwrap_or_default();
    for reason in &parse_only {
        assert!(reason
            .get("reason")
            .and_then(Json::as_str)
            .is_some_and(|text| !text.is_empty()));
    }

    let agent = measure_agent_contract_checks(&repo_root(), std::path::Path::new(bin()))
        .expect("agent contract");
    assert!(
        bool_field(&agent, "all_passed").unwrap_or(false),
        "agent contract failed: {}",
        json::encode(&agent)
    );
    assert_eq!(
        u64_field(&agent, "checks_passed"),
        u64_field(&agent, "checks_total")
    );

    let diagnostics =
        measure_diagnostics_checks(&repo_root(), std::path::Path::new(bin())).expect("diagnostics");
    assert!(
        bool_field(&diagnostics, "all_passed").unwrap_or(false),
        "diagnostics failed: {}",
        json::encode(&diagnostics)
    );
    assert_eq!(
        u64_field(&diagnostics, "cases_passed"),
        u64_field(&diagnostics, "cases_total")
    );
    let cases = diagnostics
        .get("cases")
        .and_then(Json::as_array)
        .expect("cases");
    for case in cases {
        assert_eq!(bool_field(case, "schema_valid"), Some(true), "{case:?}");
        assert_eq!(
            bool_field(case, "diagnostic_complete"),
            Some(true),
            "{case:?}"
        );
        assert_eq!(
            bool_field(case, "recovery_command_valid"),
            Some(true),
            "{case:?}"
        );
        assert_eq!(bool_field(case, "passed"), Some(true), "{case:?}");
    }
}

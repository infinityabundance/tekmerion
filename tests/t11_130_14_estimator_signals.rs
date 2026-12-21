//! T11.130.14 acceptance tests: runtime-estimation signal inputs,
//! multi-phase dry-run/plan estimation and honest availability. Native Rust
//! only; no Python invoked and no state artifacts written by dry-run.

use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};

use tekmerion::tools::estimator::{ProfileStore, Sample};
use tekmerion::tools::execution_event::Confidence;
use tekmerion::tools::json::{self, Json};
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
        "tekmerion-t11-130-14-{label}-{}-{}-{}",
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

fn run_with_env(args: &[&str], env: &[(&str, &str)]) -> Output {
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
    }
}

fn run(args: &[&str]) -> Output {
    run_with_env(args, &[])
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

fn number_field(value: &Json, key: &str) -> Option<f64> {
    value.get(key).and_then(Json::as_f64)
}

fn u64_field(value: &Json, key: &str) -> Option<u64> {
    value.get(key).and_then(Json::as_u64)
}

fn copy_committed_fixture(state: &PathBuf) {
    let source = repo_root()
        .join("research/receipts/t11_134_11-measurements/fixture-profiles-committed-evidence.json");
    fs::copy(source, state.join("profiles.json")).expect("copy committed profiles fixture");
}

fn sample(
    duration_ms: f64,
    input_bytes: u64,
    success: bool,
    recorded_unix_ms: u64,
    phases: &[(&str, f64)],
) -> Sample {
    let mut phase_durations_ms = BTreeMap::new();
    for (phase, ms) in phases {
        phase_durations_ms.insert((*phase).to_string(), *ms);
    }
    Sample {
        duration_ms,
        input_bytes,
        success,
        error_code: None,
        recorded_unix_ms,
        predicted_ms: None,
        peak_memory_bytes: Some(4_000_000),
        phase_durations_ms,
        dependency_durations_ms: BTreeMap::new(),
        cache_hits: Some(0),
        cache_misses: Some(0),
    }
}

#[test]
fn t11_130_14_dry_run_multi_phase_estimates_signals_and_cold_start_are_honest() {
    let state = temp_dir("warm");
    copy_committed_fixture(&state);
    let state_text = state.to_str().unwrap().to_string();
    let cert = "tests/fixtures/native/add_comm_8.cert";

    let first = run(&[
        "verify",
        cert,
        "--state-dir",
        &state_text,
        "--dry-run",
        "--format",
        "json",
        "--quiet",
    ]);
    assert_eq!(first.code, 0, "stderr: {}", first.stderr);
    let doc = parse_json(&first.stdout);
    assert_eq!(
        string_field(&doc, "schema"),
        Some("tekmerion.verification-plan/1")
    );
    assert_eq!(string_field(&doc, "mode"), Some("dry-run"));
    assert_eq!(bool_field(&doc, "read_only"), Some(true));
    assert_eq!(bool_field(&doc, "executed"), Some(false));
    validate_schema("schemas/tekmerion.verification-plan.v1.json", &doc);

    // Multi-stage plan: duration, memory, cache, phase costs, calibration and
    // the phase-summed plan estimate are all present with explicit bases.
    let duration = doc.get("estimated_duration").unwrap();
    assert_eq!(bool_field(duration, "available"), Some(true));
    let critical = duration.get("critical_path_eta").unwrap();
    assert_eq!(bool_field(critical, "available"), Some(true));
    assert!(number_field(critical, "point_ms").is_some());
    assert_eq!(critical.get("reason"), Some(&Json::Null));
    assert!(!string_field(critical, "basis").unwrap_or("").is_empty());

    let multi = doc.get("multi_phase_estimate").unwrap();
    assert_eq!(
        string_field(multi, "schema"),
        Some("tekmerion.plan-estimate/1")
    );
    assert_eq!(bool_field(multi, "available"), Some(true));
    let step_count = u64_field(multi, "step_count").unwrap();
    assert!(step_count >= 2, "multi-stage phases: {step_count}");
    let total_point = number_field(multi, "total_point_ms").expect("total point");
    let total_lower = number_field(multi, "total_lower_ms").expect("total lower");
    let total_upper = number_field(multi, "total_upper_ms").expect("total upper");
    assert!(total_lower <= total_point && total_point <= total_upper);
    let steps = multi.get("steps").and_then(Json::as_array).unwrap();
    assert_eq!(steps.len() as u64, step_count);
    for step in steps {
        assert!(string_field(step, "operation")
            .unwrap_or("")
            .starts_with("verify:phase:"));
        assert!(number_field(step, "point_ms").is_some());
        assert!(string_field(step, "basis")
            .unwrap_or("")
            .contains("phase_history"));
        assert!(string_field(step, "basis")
            .unwrap_or("")
            .contains("calibration"));
    }
    assert!(string_field(multi, "note").unwrap_or("").contains("sum of"));

    let per_phase = doc.get("per_phase_cost").unwrap();
    assert_eq!(bool_field(per_phase, "available"), Some(true));
    let phases = per_phase.get("phases").and_then(Json::as_array).unwrap();
    assert!(!phases.is_empty());
    let shares: f64 = phases
        .iter()
        .filter_map(|phase| number_field(phase, "share"))
        .sum();
    assert!((shares - 1.0).abs() < 0.01, "shares sum {shares}");

    let memory = doc.get("expected_peak_memory").unwrap();
    assert_eq!(bool_field(memory, "available"), Some(true));
    assert!(number_field(memory, "bytes").is_some());

    let cache_benefit = doc.get("cache_benefit").unwrap();
    assert_eq!(bool_field(cache_benefit, "available"), Some(true));
    assert_eq!(number_field(cache_benefit, "expected_hit_rate"), Some(0.0));

    let calibration = doc.get("calibration").unwrap();
    assert_eq!(bool_field(calibration, "available"), Some(true));
    let heldout = calibration.get("heldout_evaluation").unwrap();
    assert_eq!(
        string_field(heldout, "schema"),
        Some("tekmerion.calibration-eval/1")
    );
    let outcomes = heldout.get("holdout_outcomes").unwrap();
    assert!(u64_field(outcomes, "interrupted").unwrap_or(0) > 0);
    assert!(u64_field(outcomes, "resource_exhausted").unwrap_or(0) > 0);
    assert_eq!(
        bool_field(heldout.get("split").unwrap(), "deterministic"),
        Some(true)
    );

    // Signals: dependency/critical path, cache policy and profile obstruction
    // are real; construction is not applicable to certificate verification;
    // contention and search-space evolution stay explicitly unavailable.
    let signals = doc.get("signals").unwrap();
    let graph = signals.get("dependency_graph").unwrap();
    assert_eq!(bool_field(graph, "available"), Some(true));
    assert!(u64_field(graph, "nodes").unwrap_or(0) >= 1);
    assert_eq!(
        bool_field(graph, "critical_path_durations_available"),
        Some(true)
    );
    assert!(!graph
        .get("critical_path_segment_ids")
        .and_then(Json::as_array)
        .unwrap_or(&[])
        .is_empty());

    let throughput = signals.get("construction_throughput").unwrap();
    assert_eq!(bool_field(throughput, "available"), Some(false));
    assert_eq!(throughput.get("value"), Some(&Json::Null));
    assert!(string_field(throughput, "reason")
        .unwrap_or("")
        .contains("does not apply"));
    let aggregate = throughput.get("aggregate").unwrap();
    assert_eq!(bool_field(aggregate, "available"), Some(true));
    assert!(u64_field(aggregate, "accepted_rows_total").unwrap_or(0) > 0);
    assert!(
        u64_field(
            aggregate,
            "accepted_rows_with_measured_construction_receipt"
        )
        .unwrap_or(0)
            > 0
    );

    let cache_signal = signals.get("cache_availability").unwrap();
    assert_eq!(bool_field(cache_signal, "available"), Some(true));
    assert!(matches!(
        string_field(cache_signal, "source"),
        Some("engine_cache_policy" | "profile_cache_observations")
    ));
    assert_eq!(
        bool_field(cache_signal, "existing_evidence_available"),
        Some(true)
    );

    let contention = signals.get("resource_contention").unwrap();
    assert_eq!(bool_field(contention, "available"), Some(false));
    assert_eq!(bool_field(contention, "deterministic_plan"), Some(true));
    assert_eq!(bool_field(contention, "live_sampled"), Some(false));
    assert!(string_field(contention, "reason").is_some());

    let search = signals.get("search_space_evolution").unwrap();
    assert_eq!(bool_field(search, "available"), Some(false));
    assert_eq!(bool_field(search, "engine_exposes_state"), Some(false));
    assert!(string_field(search, "reason").is_some());

    let prior = signals.get("prior_obstruction_pattern").unwrap();
    assert_eq!(bool_field(prior, "available"), Some(true));
    assert_eq!(bool_field(prior, "profile_available"), Some(true));
    assert!(
        prior
            .get("error_counts")
            .and_then(|counts| counts.get("resource-exhausted-timeout"))
            .and_then(Json::as_u64)
            .unwrap_or(0)
            > 0
    );
    assert_eq!(
        bool_field(prior.get("committed_failure_records").unwrap(), "available"),
        Some(false)
    );

    // Determinism: identical output across repeats.
    let second = run(&[
        "verify",
        cert,
        "--state-dir",
        &state_text,
        "--dry-run",
        "--format",
        "json",
        "--quiet",
    ]);
    assert_eq!(first.stdout, second.stdout);

    // check is an exact alias for the dry-run plan.
    let via_check = run(&[
        "check",
        cert,
        "--state-dir",
        &state_text,
        "--dry-run",
        "--json",
        "--quiet",
    ]);
    assert_eq!(via_check.code, 0, "stderr: {}", via_check.stderr);
    assert_eq!(first.stdout.trim(), via_check.stdout.trim());

    // Fields selection accepts the additive multi-phase field.
    let fields = run(&[
        "verify",
        cert,
        "--state-dir",
        &state_text,
        "--dry-run",
        "--json",
        "--fields",
        "target,multi_phase_estimate,estimated_duration,per_phase_cost,calibration",
        "--quiet",
    ]);
    assert_eq!(fields.code, 0, "stderr: {}", fields.stderr);
    let fields_doc = parse_json(&fields.stdout);
    assert!(fields_doc.get("multi_phase_estimate").is_some());

    // Human rendering includes the multi-phase estimate without ANSI escapes.
    let human = run(&[
        "verify",
        cert,
        "--state-dir",
        &state_text,
        "--dry-run",
        "--format",
        "human",
        "--quiet",
    ]);
    assert_eq!(human.code, 0, "stderr: {}", human.stderr);
    assert!(human.stdout.contains("multi_phase_estimate:"));
    assert!(!human.stdout.contains('\u{1b}'));

    // Dry-run wrote nothing new: only the pre-existing fixture profile remains.
    let names: Vec<String> = fs::read_dir(&state)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    assert_eq!(names, vec!["profiles.json".to_string()]);

    // Cold start: every estimate is null/unavailable with a reason.
    let cold = temp_dir("cold");
    let cold_text = cold.to_str().unwrap().to_string();
    let cold_out = run(&[
        "verify",
        cert,
        "--state-dir",
        &cold_text,
        "--dry-run",
        "--json",
        "--quiet",
    ]);
    assert_eq!(cold_out.code, 0, "stderr: {}", cold_out.stderr);
    let cold_doc = parse_json(&cold_out.stdout);
    validate_schema("schemas/tekmerion.verification-plan.v1.json", &cold_doc);
    let cold_duration = cold_doc.get("estimated_duration").unwrap();
    assert_eq!(bool_field(cold_duration, "available"), Some(false));
    assert_eq!(cold_duration.get("total"), Some(&Json::Null));
    let cold_critical = cold_duration.get("critical_path_eta").unwrap();
    assert_eq!(bool_field(cold_critical, "available"), Some(false));
    assert_eq!(cold_critical.get("point_ms"), Some(&Json::Null));
    assert!(string_field(cold_critical, "reason").is_some());
    let cold_multi = cold_doc.get("multi_phase_estimate").unwrap();
    assert_eq!(bool_field(cold_multi, "available"), Some(false));
    assert_eq!(cold_multi.get("total_point_ms"), Some(&Json::Null));
    assert_eq!(cold_multi.get("total_lower_ms"), Some(&Json::Null));
    for step in cold_multi.get("steps").and_then(Json::as_array).unwrap() {
        assert_eq!(step.get("point_ms"), Some(&Json::Null));
    }
    assert_eq!(
        bool_field(cold_doc.get("per_phase_cost").unwrap(), "available"),
        Some(false)
    );
    assert_eq!(
        bool_field(cold_doc.get("expected_peak_memory").unwrap(), "available"),
        Some(false)
    );
    assert_eq!(
        bool_field(cold_doc.get("calibration").unwrap(), "available"),
        Some(false)
    );
    assert_eq!(
        bool_field(
            cold_doc
                .get("signals")
                .unwrap()
                .get("prior_obstruction_pattern")
                .unwrap(),
            "available"
        ),
        Some(false)
    );
    assert_eq!(
        fs::read_dir(&cold).unwrap().count(),
        0,
        "dry-run must not create state on cold start"
    );

    let _ = fs::remove_dir_all(&state);
    let _ = fs::remove_dir_all(&cold);
}

#[test]
fn t11_130_14_task_construction_throughput_and_committed_failure_records() {
    let marginal_path = repo_root().join("research/axis-a/marginal-cost.json");
    let marginal =
        json::parse(&fs::read(&marginal_path).expect("read marginal-cost.json")).expect("parse");
    let rows = marginal
        .get("accepted_rows")
        .and_then(Json::as_array)
        .expect("accepted_rows");
    let measured_row = rows
        .iter()
        .find(|row| {
            row.get("construction_receipt_measured")
                .and_then(Json::as_bool)
                == Some(true)
        })
        .expect("at least one measured construction row");
    let measured_task = string_field(measured_row, "task").unwrap().to_string();
    let expected_elapsed: f64 = string_field(measured_row, "construction_receipt_elapsed_s")
        .unwrap()
        .parse()
        .unwrap();
    let expected_sessions =
        u64_field(measured_row, "construction_receipt_kernel_sessions").unwrap();

    let state = temp_dir("task-measured");
    let state_text = state.to_str().unwrap().to_string();
    let measured = run(&[
        "verify",
        &measured_task,
        "--state-dir",
        &state_text,
        "--plan",
        "--json",
        "--quiet",
    ]);
    assert_eq!(measured.code, 0, "stderr: {}", measured.stderr);
    let measured_doc = parse_json(&measured.stdout);
    validate_schema("schemas/tekmerion.execution-plan.v1.json", &measured_doc);
    assert_eq!(string_field(&measured_doc, "target_kind"), Some("task"));
    let throughput = measured_doc
        .get("signals")
        .unwrap()
        .get("construction_throughput")
        .unwrap();
    assert_eq!(bool_field(throughput, "available"), Some(true));
    let value = throughput.get("value").unwrap();
    assert_eq!(number_field(value, "elapsed_s"), Some(expected_elapsed));
    assert_eq!(u64_field(value, "kernel_sessions"), Some(expected_sessions));
    assert_eq!(
        string_field(value, "receipt"),
        string_field(measured_row, "construction_receipt")
    );
    assert!(string_field(value, "scope")
        .unwrap_or("")
        .contains("whole receipt"));
    assert!(string_field(throughput, "source")
        .unwrap_or("")
        .contains("marginal-cost.json"));

    // An unmeasured task row is explicitly unavailable, not zero-filled.
    let unmeasured_row = rows
        .iter()
        .find(|row| {
            row.get("construction_receipt_measured")
                .and_then(Json::as_bool)
                != Some(true)
        })
        .expect("unmeasured row");
    let unmeasured_task = string_field(unmeasured_row, "task").unwrap().to_string();
    let state2 = temp_dir("task-unmeasured");
    let state2_text = state2.to_str().unwrap().to_string();
    let unmeasured = run(&[
        "verify",
        &unmeasured_task,
        "--state-dir",
        &state2_text,
        "--plan",
        "--json",
        "--quiet",
    ]);
    assert_eq!(unmeasured.code, 0, "stderr: {}", unmeasured.stderr);
    let unmeasured_doc = parse_json(&unmeasured.stdout);
    let unmeasured_throughput = unmeasured_doc
        .get("signals")
        .unwrap()
        .get("construction_throughput")
        .unwrap();
    assert_eq!(bool_field(unmeasured_throughput, "available"), Some(false));
    assert_eq!(unmeasured_throughput.get("value"), Some(&Json::Null));
    assert_eq!(
        bool_field(
            unmeasured_throughput.get("per_target").unwrap(),
            "row_present"
        ),
        Some(true)
    );
    assert_eq!(
        bool_field(unmeasured_throughput.get("per_target").unwrap(), "measured"),
        Some(false)
    );
    assert!(string_field(unmeasured_throughput, "reason")
        .unwrap_or("")
        .contains("construction_receipt_measured=false"));

    // A task with committed observation records: the committed source is used
    // even when no local profile exists; the association note is explicit.
    let cmadd = "x86.bignum_cmadd.BIGNUM_CMADD_CORRECT";
    let state3 = temp_dir("task-obstruction");
    let state3_text = state3.to_str().unwrap().to_string();
    let obstruction = run(&[
        "verify",
        cmadd,
        "--state-dir",
        &state3_text,
        "--plan",
        "--json",
        "--quiet",
    ]);
    assert_eq!(obstruction.code, 0, "stderr: {}", obstruction.stderr);
    let obstruction_doc = parse_json(&obstruction.stdout);
    let prior = obstruction_doc
        .get("signals")
        .unwrap()
        .get("prior_obstruction_pattern")
        .unwrap();
    assert_eq!(bool_field(prior, "available"), Some(true));
    assert_eq!(bool_field(prior, "profile_available"), Some(false));
    let committed = prior.get("committed_failure_records").unwrap();
    assert_eq!(bool_field(committed, "available"), Some(true));
    assert!(u64_field(committed, "record_count").unwrap_or(0) > 0);
    assert_eq!(string_field(committed, "source"), Some("research/failures"));
    assert!(string_field(committed, "note")
        .unwrap_or("")
        .contains("causality is not proved"));

    // Plan remains read-only.
    assert_eq!(fs::read_dir(&state).unwrap().count(), 0);
    assert_eq!(fs::read_dir(&state2).unwrap().count(), 0);
    assert_eq!(fs::read_dir(&state3).unwrap().count(), 0);

    let _ = fs::remove_dir_all(&state);
    let _ = fs::remove_dir_all(&state2);
    let _ = fs::remove_dir_all(&state3);
}

#[test]
fn t11_130_14_estimate_phase_plan_sums_bounds_and_withholds_partial_totals() {
    let mut store = ProfileStore::default();
    for index in 0..3 {
        store.record_outcome(
            "verify",
            "certificate",
            sample(
                15.0 + index as f64,
                1024,
                true,
                index as u64 + 1,
                &[
                    ("load_semantics", 10.0 + index as f64),
                    ("resolve_dependencies", 4.0 + 0.5 * index as f64),
                ],
            ),
        );
    }
    let costs = store.predict_phase_costs(
        "verify",
        "certificate",
        1024,
        &["load_semantics", "resolve_dependencies"],
    );
    let plan = store.estimate_phase_plan("verify", "certificate", 1024, &costs);
    let json = plan.to_json();
    assert_eq!(
        string_field(&json, "schema"),
        Some("tekmerion.plan-estimate/1")
    );
    assert_eq!(bool_field(&json, "available"), Some(true));
    assert_eq!(u64_field(&json, "step_count"), Some(2));
    // Medians: 11 + 4.5 = 15.5; calibration factor 1.0 for this synthetic store.
    assert_eq!(number_field(&json, "total_point_ms"), Some(15.5));
    let lower = number_field(&json, "total_lower_ms").unwrap();
    let upper = number_field(&json, "total_upper_ms").unwrap();
    assert!(lower <= 15.5 && 15.5 <= upper);
    assert_eq!(string_field(&json, "confidence"), Some("low"));
    let steps = json.get("steps").and_then(Json::as_array).unwrap();
    assert_eq!(steps.len(), 2);
    assert!(string_field(&steps[0], "operation")
        .unwrap_or("")
        .contains("verify:phase:load_semantics"));
    assert!(string_field(&steps[0], "basis")
        .unwrap_or("")
        .contains("calibration:1.000"));

    // Partial history: any missing phase withholds the total.
    let partial = store.predict_phase_costs(
        "verify",
        "certificate",
        1024,
        &["load_semantics", "independent_verification"],
    );
    let partial_plan = store.estimate_phase_plan("verify", "certificate", 1024, &partial);
    let partial_json = partial_plan.to_json();
    assert_eq!(bool_field(&partial_json, "available"), Some(false));
    assert_eq!(partial_json.get("total_point_ms"), Some(&Json::Null));
    assert_eq!(partial_json.get("total_lower_ms"), Some(&Json::Null));
    assert_eq!(partial_json.get("total_upper_ms"), Some(&Json::Null));
    assert!(string_field(&partial_json, "note")
        .unwrap_or("")
        .contains("total withheld"));
    let partial_steps = partial_json.get("steps").and_then(Json::as_array).unwrap();
    assert_eq!(partial_steps.len(), 2);
    assert!(partial_steps[0]
        .get("point_ms")
        .and_then(Json::as_f64)
        .is_some());
    assert_eq!(partial_steps[1].get("point_ms"), Some(&Json::Null));
    assert_eq!(
        string_field(&partial_steps[1], "confidence"),
        Some("unavailable")
    );

    // Empty phase list is unavailable, not a zero-duration total.
    let empty = store.estimate_phase_plan("verify", "certificate", 1024, &[]);
    let empty_json = empty.to_json();
    assert_eq!(bool_field(&empty_json, "available"), Some(false));
    assert_eq!(empty_json.get("total_point_ms"), Some(&Json::Null));
    assert_eq!(u64_field(&empty_json, "step_count"), Some(0));

    // Determinism of the shared summation.
    let first = json::encode(&plan.to_json());
    let second = json::encode(
        &store
            .estimate_phase_plan("verify", "certificate", 1024, &costs)
            .to_json(),
    );
    assert_eq!(first, second);

    // The existing profile-keyed estimate_plan API still withholds partial
    // totals and now exposes the additive total_point_ms field.
    let profile_plan =
        store.estimate_plan(&[("verify", "certificate", 1024), ("step", "missing", 1)]);
    assert!(profile_plan.total_lower_ms.is_none());
    assert_eq!(profile_plan.confidence, Confidence::Unavailable);
    let profile_json = profile_plan.to_json();
    assert_eq!(bool_field(&profile_json, "available"), Some(false));
}

#[test]
fn t11_130_14_dry_run_writes_no_artifacts_and_uses_no_python() {
    let state = temp_dir("no-write");
    let state_text = state.to_str().unwrap().to_string();
    let cert = "tests/fixtures/native/add_comm_8.cert";

    // Bounded output goes through the contract renderer; dry-run must not
    // persist a truncation artifact unless --artifact-ref is given.
    let bounded = run(&[
        "verify",
        cert,
        "--state-dir",
        &state_text,
        "--dry-run",
        "--json",
        "--max-output-bytes",
        "300",
        "--quiet",
    ]);
    assert_eq!(bounded.code, 0, "stderr: {}", bounded.stderr);
    let bounded_doc = parse_json(&bounded.stdout);
    assert_ne!(
        string_field(&bounded_doc, "schema"),
        Some("tekmerion.verification-plan/1")
    );
    assert_eq!(
        fs::read_dir(&state).unwrap().count(),
        0,
        "bounded dry-run output must not create state artifacts without --artifact-ref"
    );

    // Native-only: with an empty PATH the plan still succeeds (no external
    // Python/subprocess helper is invoked).
    let native = run_with_env(
        &[
            "verify",
            cert,
            "--state-dir",
            &state_text,
            "--dry-run",
            "--json",
            "--quiet",
        ],
        &[("PATH", "/nonexistent")],
    );
    assert_eq!(native.code, 0, "stderr: {}", native.stderr);
    let native_doc = parse_json(&native.stdout);
    validate_schema("schemas/tekmerion.verification-plan.v1.json", &native_doc);
    assert_eq!(
        fs::read_dir(&state).unwrap().count(),
        0,
        "dry-run stays read-only"
    );

    let _ = fs::remove_dir_all(&state);
}

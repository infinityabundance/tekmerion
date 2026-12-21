//! T11.133.6 acceptance tests: read-only pre-execution plan
//! (`verify <target> --plan --json`), calibrated predictive execution
//! intelligence over real profile history, held-out evaluation, and resource
//! contract/attribution. Native Rust only; no Python invoked.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};

use tekmerion::tools::estimator::{evaluate_heldout, ProfileStore, Sample};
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
        "tekmerion-t11-133-6-{label}-{}-{}-{}",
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

fn number_field(value: &Json, key: &str) -> Option<f64> {
    value.get(key).and_then(Json::as_f64)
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

fn rich_sample(
    duration_ms: f64,
    input_bytes: u64,
    success: bool,
    error_code: Option<&str>,
    peak_memory_bytes: Option<u64>,
    phases: &[(&str, f64)],
    recorded_unix_ms: u64,
    cache_hits: Option<u64>,
    cache_misses: Option<u64>,
) -> Sample {
    let mut phase_durations_ms = BTreeMap::new();
    for (phase, ms) in phases {
        phase_durations_ms.insert((*phase).to_string(), *ms);
    }
    Sample {
        duration_ms,
        input_bytes,
        success,
        error_code: error_code.map(str::to_string),
        recorded_unix_ms,
        predicted_ms: None,
        peak_memory_bytes,
        phase_durations_ms,
        dependency_durations_ms: BTreeMap::new(),
        cache_hits,
        cache_misses,
    }
}

#[test]
fn t11_133_6_plan_is_read_only_deterministic_schema_valid_and_refuses_unsupported() {
    let state = temp_dir("plan-state");
    let state_text = state.to_str().unwrap().to_string();
    let cert = "tests/fixtures/native/add_comm_8.cert";

    let first = run(
        &[
            "verify",
            cert,
            "--state-dir",
            &state_text,
            "--plan",
            "--json",
            "--quiet",
        ],
        &[],
    );
    assert_eq!(first.code, 0, "stderr: {}", first.stderr);
    let doc = parse_json(&first.stdout);
    validate_schema("schemas/tekmerion.execution-plan.v1.json", &doc);
    assert_eq!(
        string_field(&doc, "schema"),
        Some("tekmerion.execution-plan/1")
    );
    assert_eq!(string_field(&doc, "mode"), Some("plan"));
    assert_eq!(bool_field(&doc, "dry_run"), Some(true));
    assert_eq!(bool_field(&doc, "read_only"), Some(true));
    assert_eq!(bool_field(&doc, "executed"), Some(false));
    assert_eq!(string_field(&doc, "target_kind"), Some("certificate"));
    // The plan is not a verdict and contains no completion-report verdict.
    assert!(doc.get("verdict").is_none());
    assert!(!has_key_recursive(&doc, "receipt_hash"));

    // Cold profile: predictions are explicitly unavailable/null, never invented.
    let duration = doc.get("estimated_duration").expect("estimated_duration");
    assert_eq!(bool_field(duration, "available"), Some(false));
    assert_eq!(duration.get("total"), Some(&Json::Null));
    assert_eq!(duration.get("remaining"), Some(&Json::Null));
    assert_eq!(string_field(duration, "confidence"), Some("unavailable"));
    let memory = doc
        .get("expected_peak_memory")
        .expect("expected_peak_memory");
    assert_eq!(bool_field(memory, "available"), Some(false));
    assert_eq!(memory.get("bytes"), Some(&Json::Null));
    assert_eq!(string_field(memory, "confidence"), Some("unavailable"));
    let budgets = doc
        .get("budget_exceed_likelihood")
        .expect("budget_exceed_likelihood");
    assert_eq!(bool_field(budgets, "available"), Some(false));
    assert_eq!(budgets.get("probability"), Some(&Json::Null));

    let deps = doc.get("dependencies").expect("dependencies");
    assert_eq!(bool_field(deps, "available"), Some(true));
    assert_eq!(u64_field(deps, "total"), Some(1));
    assert_eq!(u64_field(deps, "expensive_remaining"), Some(0));
    assert_eq!(u64_field(&doc, "new_constructions"), Some(0));
    assert_eq!(bool_field(&doc, "existing_evidence_available"), Some(true));
    assert_eq!(
        bool_field(&doc, "independent_checker_available"),
        Some(true)
    );
    assert_eq!(
        doc.get("most_expensive_remaining_dependency"),
        Some(&Json::Null)
    );
    let cache_benefit = doc.get("cache_benefit").expect("cache_benefit");
    assert_eq!(bool_field(cache_benefit, "available"), Some(true));
    assert_eq!(number_field(cache_benefit, "expected_hit_rate"), Some(0.0));

    let per_phase = doc.get("per_phase_cost").expect("per_phase_cost");
    assert_eq!(bool_field(per_phase, "available"), Some(false));
    let phases = per_phase
        .get("phases")
        .and_then(Json::as_array)
        .expect("phase costs");
    assert!(!phases.is_empty());
    for phase in phases {
        assert_eq!(bool_field(phase, "available"), Some(false));
        assert_eq!(phase.get("ms"), Some(&Json::Null));
        assert!(string_field(phase, "note").is_some());
    }

    let contract = doc.get("resource_contract").expect("resource_contract");
    assert_eq!(contract.get("timeout_ms"), Some(&Json::Null));
    assert_eq!(contract.get("memory_limit_bytes"), Some(&Json::Null));
    assert_eq!(u64_field(contract, "jobs"), Some(1));
    assert_eq!(u64_field(contract, "max_attempts"), Some(1));
    let scope = contract.get("attribution_scope").expect("scope");
    assert_eq!(bool_field(scope, "includes_worker_thread"), Some(true));
    assert_eq!(bool_field(scope, "includes_subprocesses"), Some(false));
    assert_eq!(
        scope
            .get("external_backends")
            .and_then(Json::as_array)
            .map(|a| a.len()),
        Some(0)
    );

    let signals = doc.get("signals").expect("signals");
    assert_eq!(
        signals
            .get("resource_contention")
            .and_then(|v| bool_field(v, "available")),
        Some(false)
    );
    assert_eq!(
        signals
            .get("search_space_evolution")
            .and_then(|v| bool_field(v, "available")),
        Some(false)
    );
    assert_eq!(
        signals
            .get("construction_throughput")
            .and_then(|v| bool_field(v, "available")),
        Some(false)
    );
    assert_eq!(
        signals
            .get("prior_obstruction_pattern")
            .and_then(|v| bool_field(v, "available")),
        Some(false)
    );

    // Read-only: no run journal, no profile file, no state mutation.
    assert_eq!(
        fs::read_dir(&state).expect("read state").count(),
        0,
        "plan must not mutate the state directory"
    );

    // Deterministic given inputs/profiles.
    let second = run(
        &[
            "verify",
            cert,
            "--state-dir",
            &state_text,
            "--plan",
            "--json",
            "--quiet",
        ],
        &[],
    );
    assert_eq!(second.code, 0, "stderr: {}", second.stderr);
    assert_eq!(first.stdout, second.stdout);

    // check is an exact alias and uses the same plan schema.
    let via_check = run(
        &[
            "check",
            cert,
            "--state-dir",
            &state_text,
            "--plan",
            "--json",
            "--quiet",
        ],
        &[],
    );
    assert_eq!(via_check.code, 0, "stderr: {}", via_check.stderr);
    assert_eq!(first.stdout, via_check.stdout);

    // --dry-run keeps its existing schema contract and remains read-only.
    let dry = run(
        &[
            "verify",
            cert,
            "--state-dir",
            &state_text,
            "--dry-run",
            "--format",
            "json",
            "--quiet",
        ],
        &[],
    );
    assert_eq!(dry.code, 0, "stderr: {}", dry.stderr);
    let dry_doc = parse_json(&dry.stdout);
    assert_eq!(
        string_field(&dry_doc, "schema"),
        Some("tekmerion.verification-plan/1")
    );
    assert_eq!(bool_field(&dry_doc, "dry_run"), Some(true));
    validate_schema("schemas/tekmerion.verification-plan.v1.json", &dry_doc);
    let dry_second = run(
        &[
            "verify",
            cert,
            "--state-dir",
            &state_text,
            "--dry-run",
            "--format",
            "json",
            "--quiet",
        ],
        &[],
    );
    assert_eq!(dry.stdout, dry_second.stdout);

    // Output controls work on the plan (fields/summary/bounded output).
    let fields = run(
        &[
            "verify",
            cert,
            "--state-dir",
            &state_text,
            "--plan",
            "--json",
            "--fields",
            "target,estimated_duration,resource_contract",
            "--quiet",
        ],
        &[],
    );
    assert_eq!(fields.code, 0, "stderr: {}", fields.stderr);
    let fields_doc = parse_json(&fields.stdout);
    assert!(fields_doc.get("target").is_some());
    assert!(fields_doc.get("estimated_duration").is_some());
    assert!(fields_doc.get("resource_contract").is_some());
    assert!(fields_doc.get("signals").is_none());

    let summary = run(
        &[
            "verify",
            cert,
            "--state-dir",
            &state_text,
            "--plan",
            "--json",
            "--summary",
            "--quiet",
        ],
        &[],
    );
    assert_eq!(summary.code, 0, "stderr: {}", summary.stderr);
    let _ = parse_json(&summary.stdout);

    let bounded = run(
        &[
            "verify",
            cert,
            "--state-dir",
            &state_text,
            "--plan",
            "--json",
            "--max-output-bytes",
            "300",
            "--quiet",
        ],
        &[],
    );
    assert_eq!(bounded.code, 0, "stderr: {}", bounded.stderr);
    let bounded_doc = parse_json(&bounded.stdout);
    assert_ne!(
        string_field(&bounded_doc, "schema"),
        Some("tekmerion.execution-plan/1")
    );

    // Unsupported commands/flags are refused; nothing executes.
    let search_plan = run(&["search", "arm", "--plan", "--json"], &[]);
    assert_eq!(search_plan.code, 2);
    assert_eq!(
        string_field(&parse_json(&search_plan.stdout), "code"),
        Some("invalid-input")
    );
    let status_plan = run(&["status", "--plan", "--json"], &[]);
    assert_eq!(status_plan.code, 2);
    for flag_args in [
        vec!["--plan", "--detach"],
        vec!["--plan", "--pause-after", "parse"],
        vec!["--plan", "--notify"],
        vec!["--plan", "--jobs", "2"],
        vec!["--plan", "--max-attempts", "2"],
    ] {
        let mut args = vec![
            "verify",
            cert,
            "--state-dir",
            &state_text,
            "--json",
            "--quiet",
        ];
        args.extend(flag_args.iter().copied());
        let refused = run(&args, &[]);
        assert_eq!(
            refused.code, 5,
            "expected refusal for {flag_args:?}: {}",
            refused.stdout
        );
        let err = parse_json(&refused.stdout);
        assert_eq!(string_field(&err, "code"), Some("unsupported"));
    }
    let missing = run(
        &[
            "verify",
            "no.such.TASK",
            "--state-dir",
            &state_text,
            "--plan",
            "--json",
        ],
        &[],
    );
    assert_eq!(missing.code, 3);
    assert_eq!(
        fs::read_dir(&state).expect("read state").count(),
        0,
        "refusals and plans never create run state"
    );

    let _ = fs::remove_dir_all(&state);
}

#[test]
fn t11_133_6_plan_predicts_from_profiles_and_reports_expensive_remaining_dependency() {
    let state = temp_dir("plan-predict");
    let state_text = state.to_str().unwrap().to_string();
    let cert = "tests/fixtures/native/add_comm_8.cert";
    let input_bytes = fs::metadata(repo_root().join(cert)).unwrap().len();

    let mut store = ProfileStore::default();
    let phases = [
        ("load_semantics", 1.2),
        ("resolve_dependencies", 0.4),
        ("construct_certificate", 0.4),
        ("discharge_obligations", 1.0),
        ("independent_verification", 1.0),
    ];
    for (index, duration) in [4.0, 4.2, 4.4].into_iter().enumerate() {
        store.record_outcome(
            "verify",
            "certificate",
            rich_sample(
                duration,
                input_bytes,
                true,
                None,
                Some(8_000_000 + index as u64 * 100_000),
                &phases,
                index as u64 + 1,
                Some(1),
                Some(0),
            ),
        );
    }
    store.record_outcome(
        "verify",
        "certificate",
        rich_sample(
            100.0,
            input_bytes,
            false,
            Some("interrupted"),
            Some(6_000_000),
            &phases,
            4,
            Some(0),
            Some(0),
        ),
    );
    store.record_outcome(
        "verify",
        "certificate",
        rich_sample(
            50.0,
            input_bytes,
            false,
            Some("resource-exhausted-timeout"),
            Some(5_000_000),
            &phases,
            5,
            Some(0),
            Some(0),
        ),
    );
    store.record_outcome(
        "verify",
        "certificate",
        rich_sample(
            30.0,
            input_bytes,
            false,
            Some("resource-exhausted-memory"),
            Some(9_000_000),
            &phases,
            6,
            Some(0),
            Some(0),
        ),
    );
    let profiles_path = state.join("profiles.json");
    store.save(&profiles_path).expect("save profiles");
    let profiles_before = fs::read(&profiles_path).unwrap();

    let output = run(
        &[
            "verify",
            cert,
            "--state-dir",
            &state_text,
            "--plan",
            "--json",
            "--timeout",
            "5ms",
            "--memory-limit",
            "7000000",
            "--jobs",
            "1",
            "--max-attempts",
            "1",
            "--quiet",
        ],
        &[],
    );
    assert_eq!(output.code, 0, "stderr: {}", output.stderr);
    let doc = parse_json(&output.stdout);
    validate_schema("schemas/tekmerion.execution-plan.v1.json", &doc);

    let duration = doc.get("estimated_duration").unwrap();
    assert_eq!(bool_field(duration, "available"), Some(true));
    let total = number_field(duration, "total").expect("total duration");
    let remaining = number_field(duration, "remaining").expect("remaining duration");
    assert!(
        (total - 4.2).abs() < 0.2,
        "median successful duration {total}"
    );
    assert!((remaining - total).abs() < 1e-9);
    assert_eq!(string_field(duration, "confidence"), Some("low"));
    assert_eq!(u64_field(duration, "history_samples"), Some(6));
    assert_eq!(u64_field(duration, "successes"), Some(3));
    assert_eq!(u64_field(duration, "failures"), Some(3));
    assert_eq!(u64_field(duration, "interrupted"), Some(1));
    assert_eq!(u64_field(duration, "resource_exhausted"), Some(2));

    let memory = doc.get("expected_peak_memory").unwrap();
    assert_eq!(bool_field(memory, "available"), Some(true));
    let bytes = u64_field(memory, "bytes").expect("memory bytes");
    assert!(
        (7_800_000..=8_200_000).contains(&bytes),
        "median peak {bytes}"
    );
    assert_eq!(string_field(memory, "confidence"), Some("low"));

    let likelihood = doc.get("budget_exceed_likelihood").unwrap();
    assert_eq!(bool_field(likelihood, "available"), Some(true));
    let probability = number_field(likelihood, "probability").expect("probability");
    assert!((0.0..=1.0).contains(&probability));
    assert!(probability > 0.0);
    let timeout_risk = likelihood.get("timeout").unwrap();
    assert_eq!(bool_field(timeout_risk, "configured"), Some(true));
    assert_eq!(u64_field(timeout_risk, "configured_value"), Some(5));
    assert_eq!(bool_field(timeout_risk, "available"), Some(true));
    let memory_risk = likelihood.get("memory").unwrap();
    assert_eq!(u64_field(memory_risk, "configured_value"), Some(7_000_000));
    assert_eq!(bool_field(memory_risk, "available"), Some(true));
    let configured = likelihood.get("configured_budgets").unwrap();
    assert_eq!(u64_field(configured, "timeout_ms"), Some(5));
    assert_eq!(u64_field(configured, "memory_limit_bytes"), Some(7_000_000));

    let cache = doc.get("cache_benefit").unwrap();
    assert_eq!(bool_field(cache, "available"), Some(true));
    assert_eq!(number_field(cache, "expected_hit_rate"), Some(1.0));
    assert!(number_field(cache, "expected_saved_ms").is_some());

    let per_phase = doc.get("per_phase_cost").unwrap();
    assert_eq!(bool_field(per_phase, "available"), Some(true));
    let phases = per_phase
        .get("phases")
        .and_then(Json::as_array)
        .expect("phases");
    assert_eq!(phases.len(), 5);
    let shares: f64 = phases
        .iter()
        .filter_map(|phase| number_field(phase, "share"))
        .sum();
    assert!((shares - 1.0).abs() < 0.01, "shares sum {shares}");
    let load = phases
        .iter()
        .find(|phase| string_field(phase, "phase") == Some("load_semantics"))
        .unwrap();
    assert_eq!(number_field(load, "ms"), Some(1.2));

    let calibration = doc.get("calibration").unwrap();
    assert_eq!(bool_field(calibration, "available"), Some(true));
    let heldout = calibration.get("heldout_evaluation").unwrap();
    assert_eq!(
        string_field(heldout, "schema"),
        Some("tekmerion.calibration-eval/1")
    );
    assert_eq!(u64_field(heldout, "total_samples"), Some(6));
    assert_eq!(u64_field(heldout, "holdout_samples"), Some(2));
    assert_eq!(
        heldout
            .get("holdout_outcomes")
            .and_then(|v| u64_field(v, "resource_exhausted")),
        Some(1)
    );
    assert_eq!(
        heldout
            .get("holdout_outcomes")
            .and_then(|v| u64_field(v, "success")),
        Some(1)
    );
    assert!(heldout
        .get("duration")
        .and_then(|v| u64_field(v, "evaluated"))
        .is_some_and(|n| n > 0));

    let signals = doc.get("signals").unwrap();
    let prior = signals.get("prior_obstruction_pattern").unwrap();
    assert_eq!(bool_field(prior, "available"), Some(true));
    assert_eq!(
        prior
            .get("error_counts")
            .and_then(|v| u64_field(v, "resource-exhausted-timeout")),
        Some(1)
    );

    let contract = doc.get("resource_contract").unwrap();
    assert_eq!(u64_field(contract, "timeout_ms"), Some(5));
    assert_eq!(u64_field(contract, "memory_limit_bytes"), Some(7_000_000));
    assert_eq!(u64_field(contract, "jobs"), Some(1));
    assert_eq!(u64_field(contract, "max_attempts"), Some(1));

    // Planning never rewrites the profile store or creates run state.
    assert_eq!(fs::read(&profiles_path).unwrap(), profiles_before);
    assert!(!state.join("runs").exists());

    // Claim target with a missing role: dependencies/new_constructions and
    // the most expensive remaining dependency are derived from real files.
    let claim_repo = temp_dir("claim-repo");
    let claim_file = claim_repo.join("missing-dependency.claim.json");
    fs::write(
        &claim_file,
        r#"{
          "schema": "tekmerion.claim/1",
          "id": "missing-role-claim",
          "statement": "A claim whose required role file is absent.",
          "target": {"kind": "theorem", "name": "BIGNUM_MADD_CORRECT", "task": "x86.bignum_madd.BIGNUM_MADD_CORRECT"},
          "transition": "checked",
          "chain": ["missing_role"],
          "required": [
            {
              "role": "missing_role",
              "kind": "checked_verdict",
              "path": "missing/evidence.md",
              "sha256": "0000000000000000000000000000000000000000000000000000000000000000",
              "target": "BIGNUM_MADD_CORRECT",
              "transition": "checked"
            }
          ]
        }"#,
    )
    .unwrap();
    let claim_plan = run(
        &[
            "verify",
            claim_file.to_str().unwrap(),
            "--repo",
            claim_repo.to_str().unwrap(),
            "--state-dir",
            &state_text,
            "--plan",
            "--json",
            "--quiet",
        ],
        &[],
    );
    assert_eq!(claim_plan.code, 0, "stderr: {}", claim_plan.stderr);
    let claim_doc = parse_json(&claim_plan.stdout);
    validate_schema("schemas/tekmerion.execution-plan.v1.json", &claim_doc);
    assert_eq!(string_field(&claim_doc, "target_kind"), Some("claim"));
    let claim_deps = claim_doc.get("dependencies").unwrap();
    assert_eq!(u64_field(claim_deps, "total"), Some(2));
    assert_eq!(u64_field(claim_deps, "available_count"), Some(1));
    assert_eq!(u64_field(claim_deps, "expensive_remaining"), Some(1));
    assert_eq!(u64_field(&claim_doc, "new_constructions"), Some(1));
    assert_eq!(
        bool_field(&claim_doc, "existing_evidence_available"),
        Some(false)
    );
    let expensive = claim_doc
        .get("most_expensive_remaining_dependency")
        .expect("most expensive");
    assert_eq!(string_field(expensive, "path"), Some("missing/evidence.md"));
    assert_eq!(string_field(expensive, "role"), Some("missing_role"));
    assert!(string_field(expensive, "reason")
        .unwrap_or("")
        .contains("missing"));
    let claim_signals = claim_doc.get("signals").unwrap();
    assert_eq!(
        claim_signals
            .get("dependency_graph")
            .and_then(|v| u64_field(v, "edges")),
        Some(0)
    );

    // Task target: construction method comes from the committed coverage row.
    let task_plan = run(
        &[
            "verify",
            "arm.bignum_add.BIGNUM_ADD_CORRECT",
            "--state-dir",
            &state_text,
            "--plan",
            "--json",
            "--quiet",
        ],
        &[],
    );
    assert_eq!(task_plan.code, 0, "stderr: {}", task_plan.stderr);
    let task_doc = parse_json(&task_plan.stdout);
    validate_schema("schemas/tekmerion.execution-plan.v1.json", &task_doc);
    let method = task_doc
        .get("signals")
        .and_then(|s| s.get("construction_method"))
        .unwrap();
    assert_eq!(bool_field(method, "available"), Some(true));
    assert!(string_field(method, "method").is_some());
    assert!(string_field(method, "source")
        .unwrap_or("")
        .contains("coverage.csv"));

    let _ = fs::remove_dir_all(&state);
    let _ = fs::remove_dir_all(&claim_repo);
}

#[test]
fn t11_133_6_estimator_predictions_and_heldout_evaluation_are_deterministic() {
    // Cold store: every prediction is explicitly unavailable and no fabricated
    // percentage/ETA is produced.
    let cold = ProfileStore::default();
    let cold_prediction = cold.predict_plan(
        "verify",
        "certificate",
        1024,
        &["load_semantics", "discharge_obligations"],
        Some(100),
        Some(1_000_000),
        None,
    );
    assert_eq!(cold_prediction.estimate.point_ms, None);
    assert!(cold_prediction.remaining_ms.is_none());
    assert!(!cold_prediction.peak_memory.available);
    assert!(!cold_prediction.budget_exceed.available);
    assert!(cold_prediction
        .phase_costs
        .iter()
        .all(|cost| !cost.available));
    assert!(cold_prediction
        .phase_costs
        .iter()
        .all(|cost| cost.ms.is_none()));

    let mut store = ProfileStore::default();
    for index in 0..9u64 {
        let success = index % 3 != 2;
        let code = if success {
            None
        } else if index == 5 {
            Some("resource-exhausted-timeout")
        } else if index == 8 {
            Some("interrupted")
        } else {
            Some("claim-unresolved")
        };
        store.record_outcome(
            "verify",
            "certificate",
            rich_sample(
                100.0 + index as f64,
                1024,
                success,
                code,
                Some(4_000_000 + index * 1000),
                &[("load_semantics", 40.0 + index as f64)],
                index + 1,
                Some(0),
                Some(1),
            ),
        );
    }
    let prediction = store.predict_plan(
        "verify",
        "certificate",
        1024,
        &["load_semantics", "discharge_obligations"],
        Some(90),
        Some(4_000_000),
        None,
    );
    assert!(prediction.estimate.point_ms.is_some());
    assert_eq!(
        prediction.remaining_ms, prediction.estimate.point_ms,
        "pre-execution remaining equals total"
    );
    assert_eq!(prediction.estimate.history_samples, 9);
    assert_eq!(prediction.estimate.interrupted, 1);
    assert_eq!(prediction.estimate.resource_exhausted, 1);
    assert!(prediction.peak_memory.available);
    assert!(prediction.peak_memory.bytes.is_some());
    assert!(prediction.budget_exceed.available);
    let likelihood = prediction.budget_exceed.probability.unwrap();
    assert!((0.0..=1.0).contains(&likelihood));
    assert!(prediction.phase_costs[0].available);
    assert!(prediction.phase_costs[0].ms.is_some());
    assert!(!prediction.phase_costs[1].available);
    assert!(prediction.cache_benefit.available);

    let first = evaluate_heldout(&store);
    let second = evaluate_heldout(&store);
    assert_eq!(json::encode(&first), json::encode(&second));
    assert_eq!(
        string_field(&first, "schema"),
        Some("tekmerion.calibration-eval/1")
    );
    assert_eq!(u64_field(&first, "total_samples"), Some(9));
    assert_eq!(u64_field(&first, "holdout_samples"), Some(3));
    assert_eq!(u64_field(&first, "train_samples"), Some(6));
    let holdout_outcomes = first.get("holdout_outcomes").unwrap();
    assert_eq!(u64_field(holdout_outcomes, "interrupted"), Some(1));
    assert_eq!(u64_field(holdout_outcomes, "resource_exhausted"), Some(1));
    assert_eq!(
        first
            .get("duration")
            .and_then(|d| u64_field(d, "evaluated")),
        Some(3)
    );
    assert!(first
        .get("duration")
        .and_then(|d| number_field(d, "mae_ms"))
        .is_some());
    assert!(first
        .get("duration")
        .and_then(|d| number_field(d, "interval_coverage"))
        .is_some());
    assert_eq!(
        first
            .get("peak_memory")
            .and_then(|m| u64_field(m, "evaluated")),
        Some(3)
    );
    assert_eq!(
        first
            .get("resource_exhaustion")
            .and_then(|r| u64_field(r, "evaluated")),
        Some(3)
    );
    let note = string_field(&first, "note").unwrap_or("");
    assert!(note.contains("small deterministic holdout"), "note: {note}");
}

#[test]
fn t11_133_6_resource_contracts_attribution_and_resource_exhausted_are_structured() {
    let state = temp_dir("attr");
    let state_text = state.to_str().unwrap().to_string();
    let cert = "tests/fixtures/native/add_comm_8.cert";

    // Successful verification: report/events carry real per-phase attribution
    // and the declared resource scope; no values are invented.
    let ok = run(
        &[
            "verify",
            cert,
            "--state-dir",
            &state_text,
            "--format",
            "json",
            "--quiet",
            "--jobs",
            "1",
            "--max-attempts",
            "1",
        ],
        &[],
    );
    assert_eq!(ok.code, 0, "stderr: {}", ok.stderr);
    let report = parse_json(&ok.stdout);
    validate_schema("schemas/tekmerion.completion-report.v1.json", &report);
    assert_eq!(string_field(&report, "verdict"), Some("verified"));
    let notes = report.get("field_notes").unwrap();
    assert!(string_field(notes, "jobs").is_some());
    assert!(string_field(notes, "max_attempts").is_some());
    let attribution = report.get("resource_attribution").expect("attribution");
    assert_eq!(bool_field(attribution, "per_phase_available"), Some(true));
    let phase_items = attribution
        .get("per_phase")
        .and_then(Json::as_array)
        .expect("per_phase");
    assert!(!phase_items.is_empty());
    for phase in phase_items {
        assert_eq!(bool_field(phase, "available"), Some(true));
        assert!(number_field(phase, "elapsed_ms").is_some());
        assert!(!phase
            .get("entries")
            .and_then(Json::as_array)
            .unwrap_or(&vec![])
            .is_empty());
    }
    let scope = attribution.get("attribution_scope").unwrap();
    assert_eq!(bool_field(scope, "includes_subprocesses"), Some(false));
    assert_eq!(
        scope
            .get("external_backends")
            .and_then(Json::as_array)
            .map(|a| a.len()),
        Some(0)
    );
    let construction = attribution.get("construction_method").unwrap();
    assert_eq!(bool_field(construction, "available"), Some(false));
    assert_eq!(construction.get("method"), Some(&Json::Null));

    // Execution events carry the same attribution in the verdict event metrics.
    let ndjson = run(
        &[
            "verify",
            cert,
            "--state-dir",
            &state_text,
            "--format",
            "ndjson",
            "--quiet",
            "--non-interactive",
        ],
        &[],
    );
    assert_eq!(ndjson.code, 0, "stderr: {}", ndjson.stderr);
    let mut event_attribution_seen = false;
    for line in ndjson.stdout.lines().filter(|line| !line.trim().is_empty()) {
        let doc = parse_json(line);
        if string_field(&doc, "schema") == Some("tekmerion.execution-event/1") {
            validate_schema("schemas/tekmerion.execution-event.v1.json", &doc);
            if doc
                .get("metrics")
                .and_then(|m| m.get("resource_attribution"))
                .is_some()
            {
                event_attribution_seen = true;
            }
        }
    }
    assert!(
        event_attribution_seen,
        "verdict event must carry resource_attribution"
    );

    // Task target: construction-method attribution is the committed coverage value.
    let task = run(
        &[
            "verify",
            "arm.bignum_add.BIGNUM_ADD_CORRECT",
            "--state-dir",
            &state_text,
            "--format",
            "json",
            "--quiet",
        ],
        &[],
    );
    assert_eq!(task.code, 0, "stderr: {}", task.stderr);
    let task_report = parse_json(&task.stdout);
    validate_schema("schemas/tekmerion.completion-report.v1.json", &task_report);
    let task_attr = task_report.get("resource_attribution").unwrap();
    let task_method = task_attr.get("construction_method").unwrap();
    assert_eq!(bool_field(task_method, "available"), Some(true));
    assert!(string_field(task_method, "method").is_some());
    assert_eq!(
        bool_field(task_attr, "per_phase_available"),
        Some(true),
        "task phase steps record real measured elapsed time"
    );

    // Resource-exhausted timeout: exit 8, structured outcome/budget, profile
    // records the interrupted/resource-exhausted attempt for future prediction.
    let timeout_state = temp_dir("timeout");
    let timeout_state_text = timeout_state.to_str().unwrap().to_string();
    let timeout = run(
        &[
            "verify",
            cert,
            "--state-dir",
            &timeout_state_text,
            "--timeout",
            "5ms",
            "--memory-limit",
            "1073741824",
            "--jobs",
            "1",
            "--max-attempts",
            "1",
            "--format",
            "json",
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
        string_field(&timeout_report, "verdict"),
        Some("resource-exhausted")
    );
    assert_eq!(
        string_field(&timeout_report, "outcome_class"),
        Some("RESOURCE_EXHAUSTED")
    );
    let budget = timeout_report.get("budget").unwrap();
    assert_eq!(u64_field(budget, "timeout_ms"), Some(5));
    assert_eq!(u64_field(budget, "memory_limit_bytes"), Some(1_073_741_824));
    assert_eq!(bool_field(budget, "time_exceeded"), Some(true));
    assert_eq!(bool_field(budget, "memory_exceeded"), Some(false));
    let timeout_attr = timeout_report.get("resource_attribution").unwrap();
    assert_eq!(
        bool_field(
            timeout_attr.get("attribution_scope").unwrap(),
            "includes_subprocesses"
        ),
        Some(false)
    );

    let profiles_path = timeout_state.join("profiles.json");
    let profiles_doc = parse_json(&fs::read_to_string(&profiles_path).unwrap());
    validate_schema("schemas/tekmerion.run-profile.v1.json", &profiles_doc);
    let samples = profiles_doc
        .get("profiles")
        .and_then(|p| p.get("verify|certificate"))
        .and_then(|p| p.get("samples"))
        .and_then(Json::as_array)
        .expect("profile samples");
    assert!(samples.iter().any(|sample| {
        string_field(sample, "error_code") == Some("resource-exhausted-timeout")
            && bool_field(sample, "success") == Some(false)
    }));
    // The recorded resource-exhausted sample feeds the next plan prediction.
    let plan = run(
        &[
            "verify",
            cert,
            "--state-dir",
            &timeout_state_text,
            "--plan",
            "--json",
            "--timeout",
            "5ms",
            "--memory-limit",
            "1073741824",
            "--quiet",
        ],
        &[],
    );
    assert_eq!(plan.code, 0, "stderr: {}", plan.stderr);
    let plan_doc = parse_json(&plan.stdout);
    validate_schema("schemas/tekmerion.execution-plan.v1.json", &plan_doc);
    let duration = plan_doc.get("estimated_duration").unwrap();
    assert_eq!(bool_field(duration, "available"), Some(true));
    assert_eq!(u64_field(duration, "resource_exhausted"), Some(1));
    let likelihood = plan_doc.get("budget_exceed_likelihood").unwrap();
    assert_eq!(bool_field(likelihood, "available"), Some(true));
    assert!(number_field(likelihood, "probability").unwrap() > 0.0);
    assert_eq!(
        u64_field(likelihood.get("timeout").unwrap(), "configured_value"),
        Some(5)
    );

    // Memory preflight exhaustion is also a structured recoverable outcome.
    let mem_state = temp_dir("mem");
    let mem = run(
        &[
            "verify",
            cert,
            "--state-dir",
            mem_state.to_str().unwrap(),
            "--memory-limit",
            "1",
            "--format",
            "json",
            "--quiet",
        ],
        &[],
    );
    assert_eq!(mem.code, 8, "stderr: {}", mem.stderr);
    let mem_report = parse_json(&mem.stdout);
    validate_schema("schemas/tekmerion.completion-report.v1.json", &mem_report);
    assert_eq!(
        string_field(&mem_report, "verdict"),
        Some("resource-exhausted")
    );
    assert_eq!(
        string_field(&mem_report, "outcome_class"),
        Some("RESOURCE_EXHAUSTED")
    );
    let mem_budget = mem_report.get("budget").unwrap();
    assert_eq!(bool_field(mem_budget, "memory_exceeded"), Some(true));
    assert!(mem_report.get("resource_attribution").is_some());

    let _ = fs::remove_dir_all(&state);
    let _ = fs::remove_dir_all(&timeout_state);
    let _ = fs::remove_dir_all(&mem_state);
}

#[allow(dead_code)]
fn _path_type_check(_: &Path) {}

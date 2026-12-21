//! T11.134.11 acceptance tests: critical-path-aware ETA, peak-memory
//! forecasting, deterministic dominant-dependency selection, ETA-change
//! explanation and held-out calibration including interrupted and
//! resource-exhausted outcomes. Native Rust only; no Python invoked.

use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};

use tekmerion::tools::estimator::{
    evaluate_heldout, explain_eta_change, EtaSnapshot, PathSegmentSpec, ProfileStore,
    RemainingDependency, Sample,
};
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
        "tekmerion-t11-134-11-{label}-{}-{}-{}",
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

fn run(args: &[&str]) -> Output {
    let mut command = Command::new(bin());
    command.current_dir(repo_root()).args(args);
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

#[allow(clippy::too_many_arguments)]
fn sample(
    duration_ms: f64,
    input_bytes: u64,
    success: bool,
    error_code: Option<&str>,
    recorded_unix_ms: u64,
    peak_memory_bytes: Option<u64>,
    phases: &[(&str, f64)],
    dependencies: &[(&str, f64)],
    cache_hits: Option<u64>,
    cache_misses: Option<u64>,
) -> Sample {
    let mut phase_durations_ms = BTreeMap::new();
    for (phase, ms) in phases {
        phase_durations_ms.insert((*phase).to_string(), *ms);
    }
    let mut dependency_durations_ms = BTreeMap::new();
    for (dependency, ms) in dependencies {
        dependency_durations_ms.insert((*dependency).to_string(), *ms);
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
        dependency_durations_ms,
        cache_hits,
        cache_misses,
    }
}

fn phase_spec(id: &str) -> PathSegmentSpec {
    PathSegmentSpec {
        id: id.to_string(),
        phase: Some(id.to_string()),
        dependency: None,
    }
}

fn dependency_spec(id: &str, phase: &str) -> PathSegmentSpec {
    PathSegmentSpec {
        id: id.to_string(),
        phase: Some(phase.to_string()),
        dependency: Some(id.to_string()),
    }
}

fn base_snapshot() -> EtaSnapshot {
    let mut phase_medians_ms = BTreeMap::new();
    phase_medians_ms.insert("load_semantics".to_string(), 10.0);
    let mut critical_path_segment_ms = BTreeMap::new();
    critical_path_segment_ms.insert("load_semantics".to_string(), 10.0);
    let mut outcome_mix = BTreeMap::new();
    outcome_mix.insert("success".to_string(), 2u64);
    EtaSnapshot {
        source: "test_base".to_string(),
        point_ms: Some(100.0),
        lower_ms: Some(80.0),
        upper_ms: Some(120.0),
        confidence: Confidence::Low,
        sample_count: 2,
        history_samples: 2,
        successes: 2,
        failures: 0,
        interrupted: 0,
        resource_exhausted: 0,
        calibration_factor: Some(1.0),
        calibration_observations: Some(0),
        parallelism: 1,
        permitted_jobs: 1,
        critical_path_available: true,
        critical_path_ids: vec!["load_semantics".to_string()],
        phase_medians_ms,
        critical_path_segment_ms,
        cache_hit_rate: Some(0.0),
        cache_observations: 1,
        timeout_ms: Some(1000),
        memory_limit_bytes: Some(1_000_000),
        cpu_limit_ms: None,
        peak_memory_bytes: Some(4_000_000),
        peak_memory_upper_bytes: Some(5_000_000),
        resource_exhausted_rate: Some(0.0),
        budget_exceed_probability: Some(0.0),
        outcome_mix,
    }
}

fn cause_codes(doc: &Json) -> Vec<String> {
    doc.get("cause_codes")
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

#[test]
fn t11_134_11_critical_path_combines_phase_and_dependency_history_parallelism_and_uncertainty() {
    // Cold start: no invented ETA or partial interval.
    let cold = ProfileStore::default();
    let cold_path = cold.predict_critical_path(
        "verify",
        "certificate",
        1024,
        &[
            phase_spec("load_semantics"),
            phase_spec("discharge_obligations"),
        ],
        1,
        1,
    );
    assert!(!cold_path.available);
    assert!(cold_path.point_ms.is_none());
    assert!(cold_path.lower_ms.is_none());
    assert!(cold_path.upper_ms.is_none());
    assert_eq!(cold_path.parallelism, 1);
    assert_eq!(cold_path.permitted_jobs, 1);
    assert!(cold_path
        .reason
        .as_deref()
        .unwrap_or("")
        .contains("no historical profile"));
    assert!(cold_path.segments.iter().all(|segment| !segment.available));
    let empty_path = cold.predict_critical_path("verify", "certificate", 1024, &[], 1, 1);
    assert!(!empty_path.available);
    assert!(empty_path
        .reason
        .as_deref()
        .unwrap_or("")
        .contains("no critical-path phases"));

    let mut store = ProfileStore::default();
    let load = [10.0, 11.0, 12.0, 13.0, 14.0];
    let resolve = [4.0, 4.5, 5.0, 5.5, 6.0];
    for index in 0..5 {
        store.record_outcome(
            "verify",
            "certificate",
            sample(
                20.0 + index as f64,
                1024,
                true,
                None,
                index as u64 + 1,
                Some(4_000_000 + index as u64 * 10_000),
                &[
                    ("load_semantics", load[index]),
                    ("resolve_dependencies", resolve[index]),
                ],
                &[],
                Some(0),
                Some(0),
            ),
        );
    }
    let path = store.predict_critical_path(
        "verify",
        "certificate",
        1024,
        &[
            phase_spec("load_semantics"),
            phase_spec("resolve_dependencies"),
        ],
        1,
        1,
    );
    assert!(path.available, "reason: {:?}", path.reason);
    // Medians: 12 + 5 = 17. 10th quantiles: 10.4 + 4.2 = 14.6;
    // 90th quantiles: 13.6 + 5.8 = 19.4.
    assert_eq!(path.point_ms, Some(17.0));
    assert_eq!(path.lower_ms, Some(14.6));
    assert_eq!(path.upper_ms, Some(19.4));
    assert_eq!(path.serial_sum_ms, Some(17.0));
    assert_eq!(path.confidence, Confidence::Low);
    assert_eq!(path.segments.len(), 2);
    assert!(path
        .segments
        .iter()
        .all(|segment| segment.available && segment.sample_count == 5));
    assert!(path
        .segments
        .iter()
        .all(|segment| segment.source == "profile:phase_durations_ms"));
    assert!(path.method.contains("serial critical-path"));
    assert!(path.uncertainty_method.contains("10th/90th"));
    assert_eq!(path.quantile_low, 0.1);
    assert_eq!(path.quantile_high, 0.9);
    let json = path.to_json();
    let parallelism = json.get("parallelism").expect("parallelism");
    assert_eq!(u64_field(parallelism, "workers"), Some(1));
    assert_eq!(u64_field(parallelism, "permitted_jobs"), Some(1));
    assert_eq!(bool_field(parallelism, "bounded"), Some(true));
    assert!(string_field(parallelism, "basis")
        .unwrap_or("")
        .contains("single-worker"));

    // Requesting a larger permitted job count does not invent concurrency
    // speedup for a serial dependency chain.
    let wider = store.predict_critical_path(
        "verify",
        "certificate",
        1024,
        &[
            phase_spec("load_semantics"),
            phase_spec("resolve_dependencies"),
        ],
        1,
        4,
    );
    assert_eq!(wider.point_ms, path.point_ms);
    assert_eq!(wider.lower_ms, path.lower_ms);
    assert_eq!(wider.upper_ms, path.upper_ms);
    assert_eq!(wider.permitted_jobs, 4);
    assert!(wider.parallelism_basis.contains("no concurrency speedup"));

    // Single-sample segments use the explicit bounded widening rule.
    let mut single = ProfileStore::default();
    single.record_outcome(
        "verify",
        "claim",
        sample(
            30.0,
            1024,
            true,
            None,
            1,
            Some(4_000_000),
            &[("discharge_obligations", 30.0)],
            &[("role_a", 10.0), ("role_b", 20.0)],
            Some(0),
            Some(0),
        ),
    );
    assert!(single.has_dependency_history("verify", "claim", &["role_a", "role_b"]));
    assert!(!single.has_dependency_history("verify", "claim", &["role_a", "missing"]));
    let dependency_path = single.predict_critical_path(
        "verify",
        "claim",
        1024,
        &[
            dependency_spec("role_a", "discharge_obligations"),
            dependency_spec("role_b", "discharge_obligations"),
        ],
        1,
        1,
    );
    assert!(dependency_path.available);
    assert_eq!(dependency_path.point_ms, Some(30.0));
    assert_eq!(dependency_path.lower_ms, Some(15.0));
    assert_eq!(dependency_path.upper_ms, Some(60.0));
    assert_eq!(dependency_path.confidence, Confidence::Learning);
    assert!(dependency_path
        .segments
        .iter()
        .all(|segment| segment.source == "profile:dependency_durations_ms"));

    // Missing one path segment makes the whole path unavailable with reasons.
    let missing = store.predict_critical_path(
        "verify",
        "certificate",
        1024,
        &[phase_spec("load_semantics"), phase_spec("not_recorded")],
        1,
        1,
    );
    assert!(!missing.available);
    assert!(missing.point_ms.is_none());
    assert!(missing
        .reason
        .as_deref()
        .unwrap_or("")
        .contains("not_recorded"));
    assert_eq!(missing.segments.len(), 2);
    assert!(missing.segments[0].available);
    assert!(!missing.segments[1].available);
}

#[test]
fn t11_134_11_dominant_remaining_dependency_is_deterministic_with_evidence() {
    let mut store = ProfileStore::default();
    for index in 0..3 {
        store.record_outcome(
            "verify",
            "claim",
            sample(
                30.0 + index as f64,
                1024,
                true,
                None,
                index as u64 + 1,
                Some(4_000_000),
                &[("discharge_obligations", 30.0)],
                &[
                    ("dep_a", 10.0 + index as f64),
                    ("dep_b", 10.0 + index as f64),
                    ("dep_c", 20.0 + index as f64),
                ],
                Some(0),
                Some(0),
            ),
        );
    }
    let critical = store.predict_critical_path(
        "verify",
        "claim",
        1024,
        &[dependency_spec("dep_a", "discharge_obligations")],
        1,
        1,
    );
    // Equal durations (dep_a/dep_b), dep_c is the largest duration and wins.
    let remaining = vec![
        RemainingDependency {
            path: "z.bin".to_string(),
            role: "dep_a".to_string(),
            exists: false,
            bytes: Some(100),
            reason: "dependency is missing".to_string(),
        },
        RemainingDependency {
            path: "a.bin".to_string(),
            role: "dep_c".to_string(),
            exists: true,
            bytes: Some(50),
            reason: "dependency digest does not match its expected digest".to_string(),
        },
        RemainingDependency {
            path: "b.bin".to_string(),
            role: "dep_b".to_string(),
            exists: false,
            bytes: Some(100),
            reason: "dependency is missing".to_string(),
        },
    ];
    let dominant =
        store.dominant_remaining_dependency_json("verify", "claim", 1024, &remaining, &critical);
    assert_eq!(bool_field(&dominant, "available"), Some(true));
    assert_eq!(
        string_field(&dominant, "kind"),
        Some("remaining-dependency")
    );
    assert_eq!(string_field(&dominant, "path"), Some("a.bin"));
    assert_eq!(string_field(&dominant, "role"), Some("dep_c"));
    assert_eq!(u64_field(&dominant, "candidate_count"), Some(3));
    let evidence = dominant.get("evidence").expect("evidence");
    assert_eq!(number_field(evidence, "estimated_duration_ms"), Some(21.0));
    assert_eq!(
        string_field(evidence, "duration_source"),
        Some("profile:dependency_durations_ms")
    );
    assert_eq!(u64_field(evidence, "duration_sample_count"), Some(3));
    assert!(string_field(&dominant, "selection_rule")
        .unwrap_or("")
        .contains("estimated dependency duration desc"));
    assert!(string_field(&dominant, "tie_break")
        .unwrap_or("")
        .contains("path asc"));
    let first = json::encode(&dominant);
    let second = json::encode(
        &store.dominant_remaining_dependency_json("verify", "claim", 1024, &remaining, &critical),
    );
    assert_eq!(first, second);

    // Equal duration and bytes: tie breaks by path ascending, then role.
    let tied = vec![
        RemainingDependency {
            path: "b.bin".to_string(),
            role: "z".to_string(),
            exists: false,
            bytes: Some(100),
            reason: "dependency is missing".to_string(),
        },
        RemainingDependency {
            path: "a.bin".to_string(),
            role: "y".to_string(),
            exists: false,
            bytes: Some(100),
            reason: "dependency is missing".to_string(),
        },
    ];
    let tied_dominant =
        store.dominant_remaining_dependency_json("verify", "claim", 1024, &tied, &critical);
    assert_eq!(string_field(&tied_dominant, "path"), Some("a.bin"));
    assert_eq!(string_field(&tied_dominant, "role"), Some("y"));

    // No remaining dependency: fall back to the largest critical-path segment,
    // deterministic by id when points tie.
    let mut phase_store = ProfileStore::default();
    for index in 0..3 {
        phase_store.record_outcome(
            "verify",
            "certificate",
            sample(
                30.0,
                1024,
                true,
                None,
                index as u64 + 1,
                Some(4_000_000),
                &[("b_phase", 20.0), ("a_phase", 20.0)],
                &[],
                Some(0),
                Some(0),
            ),
        );
    }
    let path = phase_store.predict_critical_path(
        "verify",
        "certificate",
        1024,
        &[phase_spec("b_phase"), phase_spec("a_phase")],
        1,
        1,
    );
    let fallback =
        phase_store.dominant_remaining_dependency_json("verify", "certificate", 1024, &[], &path);
    assert_eq!(bool_field(&fallback, "available"), Some(true));
    assert_eq!(
        string_field(&fallback, "kind"),
        Some("critical-path-segment")
    );
    assert_eq!(string_field(&fallback, "id"), Some("a_phase"));
    let fallback_evidence = fallback.get("evidence").expect("fallback evidence");
    assert_eq!(number_field(fallback_evidence, "point_ms"), Some(20.0));
    assert_eq!(u64_field(fallback_evidence, "sample_count"), Some(3));

    // No remaining dependency and no history: unavailable with a reason.
    let empty = ProfileStore::default();
    let cold_path = empty.predict_critical_path("verify", "certificate", 1024, &[], 1, 1);
    let unavailable =
        empty.dominant_remaining_dependency_json("verify", "certificate", 1024, &[], &cold_path);
    assert_eq!(bool_field(&unavailable, "available"), Some(false));
    assert!(string_field(&unavailable, "reason").is_some());
    assert_eq!(unavailable.get("evidence"), Some(&Json::Null));
}

#[test]
fn t11_134_11_peak_memory_forecast_bounds_context_and_budget_likelihood() {
    let cold = ProfileStore::default();
    let unavailable = cold.predict_memory("verify", "certificate", 1024);
    assert!(!unavailable.available);
    assert!(unavailable.bytes.is_none());
    assert_eq!(unavailable.method, "none");
    assert!(!unavailable.context_available);
    assert!(unavailable.context_reason.contains("not per-phase"));
    let cold_json = unavailable.to_json();
    assert_eq!(bool_field(&cold_json, "available"), Some(false));
    assert_eq!(
        bool_field(cold_json.get("context").unwrap(), "available"),
        Some(false)
    );
    let cold_budget =
        cold.predict_budget_likelihood("verify", "certificate", Some(100), Some(1000), None);
    assert!(!cold_budget.available);
    assert!(cold_budget.probability.is_none());

    let mut store = ProfileStore::default();
    for (index, peak) in [1_000u64, 2_000, 3_000].into_iter().enumerate() {
        store.record_outcome(
            "verify",
            "certificate",
            sample(
                10.0 + index as f64,
                1024,
                true,
                None,
                index as u64 + 1,
                Some(peak),
                &[("load_semantics", 5.0 + index as f64)],
                &[],
                Some(0),
                Some(0),
            ),
        );
    }
    let memory = store.predict_memory("verify", "certificate", 1024);
    assert!(memory.available);
    assert_eq!(memory.bytes, Some(2_000));
    assert_eq!(memory.lower_bytes, Some(1_200));
    assert_eq!(memory.upper_bytes, Some(2_800));
    assert_eq!(memory.confidence, Confidence::Low);
    assert_eq!(memory.sample_count, 3);
    assert!(memory.method.contains("empirical median"));
    assert!(memory.method.contains("10th/90th"));
    assert!(!memory.context_available);
    assert!(memory.context_reason.contains("not per-phase"));
    let memory_json = memory.to_json();
    let context = memory_json.get("context").expect("context");
    assert_eq!(bool_field(context, "available"), Some(false));
    assert_eq!(bool_field(context, "phase_memory_available"), Some(false));
    assert_eq!(
        bool_field(context, "critical_path_memory_available"),
        Some(false)
    );
    assert!(string_field(context, "reason").is_some());
    assert_eq!(
        number_field(memory_json.get("quantiles").unwrap(), "low"),
        Some(0.1)
    );

    // Combined budget likelihood: 1 of 3 samples exceeds 2500 bytes.
    let budget =
        store.predict_budget_likelihood("verify", "certificate", Some(10), Some(2_500), None);
    assert!(budget.available);
    assert_eq!(
        budget.memory.exceed_likelihood,
        Some(0.3333),
        "one of three peaks exceeds 2500 bytes"
    );
    assert_eq!(budget.timeout.exceed_likelihood, Some(0.6667));
    assert!(budget.probability.unwrap() > 0.0);
    assert!(budget.method.contains("independent union"));

    // A profile with duration but no peak-memory sample stays unavailable.
    let mut no_peak = ProfileStore::default();
    no_peak.record_outcome(
        "verify",
        "certificate",
        sample(
            10.0,
            1024,
            true,
            None,
            1,
            None,
            &[("load_semantics", 5.0)],
            &[],
            None,
            None,
        ),
    );
    let missing = no_peak.predict_memory("verify", "certificate", 1024);
    assert!(!missing.available);
    assert!(missing.bytes.is_none());
    assert!(missing
        .note
        .as_deref()
        .unwrap_or("")
        .contains("peak_memory_bytes"));
}

#[test]
fn t11_134_11_eta_change_explains_each_supported_cause_and_unavailable_case() {
    let prior = base_snapshot();
    let no_prior = explain_eta_change(None, &prior);
    assert_eq!(bool_field(&no_prior, "available"), Some(false));
    assert!(string_field(&no_prior, "reason")
        .unwrap_or("")
        .contains("no prior estimate"));
    assert_eq!(no_prior.get("delta_ms"), Some(&Json::Null));
    assert_eq!(no_prior.get("delta_percent"), Some(&Json::Null));
    assert!(cause_codes(&no_prior).is_empty());

    let mut missing_point = base_snapshot();
    missing_point.point_ms = None;
    let no_point = explain_eta_change(Some(&prior), &missing_point);
    assert_eq!(bool_field(&no_point, "available"), Some(false));
    assert!(string_field(&no_point, "reason")
        .unwrap_or("")
        .contains("point is unavailable"));

    let unchanged = explain_eta_change(Some(&prior), &prior);
    assert_eq!(bool_field(&unchanged, "available"), Some(true));
    assert_eq!(bool_field(&unchanged, "unchanged"), Some(true));
    assert_eq!(number_field(&unchanged, "delta_ms"), Some(0.0));
    assert!(cause_codes(&unchanged).is_empty());

    struct Case {
        name: &'static str,
        mutate: fn(&mut EtaSnapshot),
    }
    let cases = vec![
        Case {
            name: "critical_path_changed",
            mutate: |snapshot| {
                snapshot.critical_path_ids = vec!["other_phase".to_string()];
            },
        },
        Case {
            name: "historical_phase_durations_changed",
            mutate: |snapshot| {
                snapshot
                    .phase_medians_ms
                    .insert("load_semantics".to_string(), 25.0);
                snapshot
                    .critical_path_segment_ms
                    .insert("load_semantics".to_string(), 25.0);
                snapshot.point_ms = Some(150.0);
            },
        },
        Case {
            name: "sample_count_changed",
            mutate: |snapshot| {
                snapshot.history_samples = 3;
                snapshot.sample_count = 3;
            },
        },
        Case {
            name: "parallelism_changed",
            mutate: |snapshot| {
                snapshot.parallelism = 2;
                snapshot.permitted_jobs = 2;
            },
        },
        Case {
            name: "cache_reuse_changed",
            mutate: |snapshot| {
                snapshot.cache_hit_rate = Some(0.5);
                snapshot.cache_observations = 2;
            },
        },
        Case {
            name: "resource_budget_changed",
            mutate: |snapshot| {
                snapshot.timeout_ms = Some(2000);
                snapshot.memory_limit_bytes = Some(2_000_000);
            },
        },
        Case {
            name: "memory_pressure_changed",
            mutate: |snapshot| {
                snapshot.peak_memory_bytes = Some(8_000_000);
                snapshot.resource_exhausted_rate = Some(0.5);
                snapshot.budget_exceed_probability = Some(0.25);
            },
        },
        Case {
            name: "calibration_changed",
            mutate: |snapshot| {
                snapshot.calibration_factor = Some(1.5);
                snapshot.calibration_observations = Some(2);
            },
        },
        Case {
            name: "outcome_mix_changed",
            mutate: |snapshot| {
                snapshot.resource_exhausted = 1;
                snapshot.failures = 1;
                snapshot.successes = 1;
                snapshot
                    .outcome_mix
                    .insert("resource_exhausted".to_string(), 1);
                snapshot.outcome_mix.insert("failure".to_string(), 1);
            },
        },
    ];
    for case in cases {
        let mut current = base_snapshot();
        (case.mutate)(&mut current);
        let doc = explain_eta_change(Some(&prior), &current);
        assert_eq!(bool_field(&doc, "available"), Some(true), "{}", case.name);
        let codes = cause_codes(&doc);
        assert!(
            codes.iter().any(|code| code == case.name),
            "expected cause {} in {:?}",
            case.name,
            codes
        );
        assert!(number_field(&doc, "delta_ms").is_some());
        assert!(doc.get("prior").is_some());
        assert!(doc.get("current").is_some());
        assert!(string_field(&doc, "method").is_some());
        let causes = doc.get("causes").and_then(Json::as_array).unwrap();
        for cause in causes {
            assert!(string_field(cause, "code").is_some());
            assert!(string_field(cause, "description").is_some());
            assert!(cause.get("prior").is_some());
            assert!(cause.get("current").is_some());
        }
        let again = explain_eta_change(Some(&prior), &current);
        assert_eq!(json::encode(&doc), json::encode(&again));
    }

    // A numeric point change with a matching explanation reports delta_percent.
    let mut changed = base_snapshot();
    changed.point_ms = Some(150.0);
    let doc = explain_eta_change(Some(&prior), &changed);
    assert_eq!(number_field(&doc, "delta_ms"), Some(50.0));
    assert_eq!(number_field(&doc, "delta_percent"), Some(50.0));
}

#[test]
fn t11_134_11_heldout_calibration_reports_all_outcomes_and_stays_deterministic() {
    let mut store = ProfileStore::default();
    let mut durations = [0.0f64; 12];
    for index in 0..12u64 {
        durations[index as usize] = 50.0 + index as f64;
        let outcome = match index {
            2 => "success",
            5 => "failure",
            8 => "interrupted",
            11 => "resource_exhausted",
            _ => {
                if index % 2 == 0 {
                    "success"
                } else {
                    "failure"
                }
            }
        };
        let (success, code) = match outcome {
            "success" => (true, None),
            "failure" => (false, Some("claim-unresolved")),
            "interrupted" => (false, Some("interrupted")),
            "resource_exhausted" => (false, Some("resource-exhausted-timeout")),
            _ => unreachable!(),
        };
        store.record_outcome(
            "verify",
            "certificate",
            sample(
                durations[index as usize],
                1024,
                success,
                code,
                index + 1,
                Some(4_000_000 + index * 10_000),
                &[("load_semantics", 10.0 + index as f64)],
                &[],
                Some(0),
                Some(1),
            ),
        );
    }
    let first = evaluate_heldout(&store);
    let second = evaluate_heldout(&store);
    assert_eq!(json::encode(&first), json::encode(&second));

    assert_eq!(u64_field(&first, "total_samples"), Some(12));
    assert_eq!(u64_field(&first, "holdout_samples"), Some(4));
    assert_eq!(u64_field(&first, "train_samples"), Some(8));
    let split = first.get("split").expect("split");
    assert_eq!(bool_field(split, "deterministic"), Some(true));
    assert_eq!(bool_field(split, "wall_clock_used"), Some(false));
    assert_eq!(bool_field(split, "randomness_used"), Some(false));
    assert_eq!(
        split
            .get("outcomes_included")
            .and_then(Json::as_array)
            .map(|items| items.len()),
        Some(4)
    );
    let holdout_outcomes = first.get("holdout_outcomes").unwrap();
    for class in ["success", "failure", "interrupted", "resource_exhausted"] {
        assert_eq!(
            u64_field(holdout_outcomes, class),
            Some(1),
            "holdout outcome {class}"
        );
    }
    let duration = first.get("duration").unwrap();
    assert_eq!(u64_field(duration, "evaluated"), Some(4));
    let duration_by = duration.get("by_outcome").unwrap().as_obj().unwrap();
    for class in ["success", "failure", "interrupted", "resource_exhausted"] {
        let metrics = duration_by
            .get(class)
            .unwrap_or_else(|| panic!("duration by_outcome missing {class}"));
        assert_eq!(u64_field(metrics, "evaluated"), Some(1));
        assert!(number_field(metrics, "mae_ms").is_some());
        assert!(number_field(metrics, "mean_abs_relative_error").is_some());
        assert_eq!(u64_field(metrics, "interval_evaluated"), Some(1));
        assert!(metrics.get("interval_coverage").is_some());
        assert_ne!(metrics.get("interval_coverage"), Some(&Json::Null));
    }
    let memory = first.get("peak_memory").unwrap();
    assert_eq!(u64_field(memory, "evaluated"), Some(4));
    assert!(number_field(memory, "interval_coverage").is_some());
    let memory_by = memory.get("by_outcome").unwrap().as_obj().unwrap();
    for class in ["success", "failure", "interrupted", "resource_exhausted"] {
        let metrics = memory_by
            .get(class)
            .unwrap_or_else(|| panic!("peak_memory by_outcome missing {class}"));
        assert_eq!(u64_field(metrics, "evaluated"), Some(1));
        assert!(number_field(metrics, "mae_bytes").is_some());
        assert!(number_field(metrics, "mean_abs_relative_error").is_some());
        assert_eq!(u64_field(metrics, "interval_evaluated"), Some(1));
        assert_ne!(metrics.get("interval_coverage"), Some(&Json::Null));
    }
    let exhaustion = first.get("resource_exhaustion").unwrap();
    assert_eq!(u64_field(exhaustion, "evaluated"), Some(4));
    assert_eq!(u64_field(exhaustion, "actual_resource_exhausted"), Some(1));
    assert!(number_field(exhaustion, "brier_score").is_some());
    let exhaustion_by = exhaustion.get("by_outcome").unwrap().as_obj().unwrap();
    for class in ["success", "failure", "interrupted", "resource_exhausted"] {
        let metrics = exhaustion_by
            .get(class)
            .unwrap_or_else(|| panic!("resource_exhaustion by_outcome missing {class}"));
        assert_eq!(u64_field(metrics, "evaluated"), Some(1));
        assert!(number_field(metrics, "brier_score").is_some());
        assert!(number_field(metrics, "mean_predicted_probability").is_some());
        let expected_actual = if class == "resource_exhausted" { 1 } else { 0 };
        assert_eq!(
            u64_field(metrics, "actual_resource_exhausted"),
            Some(expected_actual)
        );
    }
    let limitation = string_field(&first, "small_sample_limitation").unwrap_or("");
    assert!(limitation.contains("<10"));
    assert!(string_field(&first, "note")
        .unwrap_or("")
        .contains("small deterministic holdout"));

    let empty = evaluate_heldout(&ProfileStore::default());
    assert_eq!(u64_field(&empty, "holdout_samples"), Some(0));
    assert_eq!(empty.get("small_sample_limitation"), Some(&Json::Null));
    assert!(string_field(&empty, "note")
        .unwrap_or("")
        .contains("no held-out samples"));
}

#[test]
fn t11_134_11_committed_evidence_fixture_is_schema_valid_and_calibrates_all_outcomes() {
    let fixture_path = repo_root()
        .join("research/receipts/t11_134_11-measurements/fixture-profiles-committed-evidence.json");
    let text = fs::read_to_string(&fixture_path).expect("read committed-evidence fixture");
    let doc = parse_json(&text);
    validate_schema("schemas/tekmerion.run-profile.v1.json", &doc);
    let store = ProfileStore::from_json(&doc).expect("parse committed-evidence fixture");
    let first = evaluate_heldout(&store);
    let second = evaluate_heldout(&store);
    assert_eq!(json::encode(&first), json::encode(&second));
    assert_eq!(u64_field(&first, "total_samples"), Some(14));
    assert_eq!(u64_field(&first, "holdout_samples"), Some(4));
    let holdout = first.get("holdout_outcomes").unwrap();
    for class in ["success", "failure", "interrupted", "resource_exhausted"] {
        assert_eq!(
            u64_field(holdout, class),
            Some(1),
            "committed-evidence holdout outcome {class}"
        );
    }
    let duration_by = first
        .get("duration")
        .and_then(|d| d.get("by_outcome"))
        .and_then(Json::as_obj)
        .expect("duration by_outcome");
    for class in ["success", "failure", "interrupted", "resource_exhausted"] {
        assert!(duration_by.contains_key(class), "missing {class}");
    }
    assert_eq!(
        bool_field(first.get("split").unwrap(), "deterministic"),
        Some(true)
    );
}

#[test]
fn t11_134_11_cli_plan_exposes_critical_path_eta_dominance_eta_change_and_validates_schemas() {
    let state = temp_dir("plan-warm");
    let state_text = state.to_str().unwrap().to_string();
    let cert = "tests/fixtures/native/add_comm_8.cert";
    let input_bytes = fs::metadata(repo_root().join(cert)).unwrap().len();
    let phases = [
        ("load_semantics", 1.2),
        ("resolve_dependencies", 0.4),
        ("construct_certificate", 0.4),
        ("discharge_obligations", 1.0),
        ("independent_verification", 1.0),
    ];
    let mut store = ProfileStore::default();
    for (index, duration) in [4.0, 4.2, 4.4].into_iter().enumerate() {
        store.record_outcome(
            "verify",
            "certificate",
            sample(
                duration,
                input_bytes,
                true,
                None,
                index as u64 + 1,
                Some(8_000_000 + index as u64 * 100_000),
                &phases,
                &[],
                Some(1),
                Some(0),
            ),
        );
    }
    store.record_outcome(
        "verify",
        "certificate",
        sample(
            100.0,
            input_bytes,
            false,
            Some("interrupted"),
            4,
            Some(6_000_000),
            &phases,
            &[],
            Some(0),
            Some(0),
        ),
    );
    store.record_outcome(
        "verify",
        "certificate",
        sample(
            50.0,
            input_bytes,
            false,
            Some("resource-exhausted-timeout"),
            5,
            Some(5_000_000),
            &phases,
            &[],
            Some(0),
            Some(0),
        ),
    );
    store.record_outcome(
        "verify",
        "certificate",
        sample(
            30.0,
            input_bytes,
            false,
            Some("resource-exhausted-memory"),
            6,
            Some(9_000_000),
            &phases,
            &[],
            Some(0),
            Some(0),
        ),
    );
    let profiles_path = state.join("profiles.json");
    store.save(&profiles_path).expect("save profiles");
    let profiles_doc = parse_json(&fs::read_to_string(&profiles_path).unwrap());
    validate_schema("schemas/tekmerion.run-profile.v1.json", &profiles_doc);

    let args = [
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
        "--quiet",
    ];
    let first = run(&args);
    assert_eq!(first.code, 0, "stderr: {}", first.stderr);
    let second = run(&args);
    assert_eq!(first.stdout, second.stdout, "plan must be deterministic");
    let doc = parse_json(&first.stdout);
    validate_schema("schemas/tekmerion.execution-plan.v1.json", &doc);

    let duration = doc.get("estimated_duration").unwrap();
    let critical = duration
        .get("critical_path_eta")
        .expect("critical_path_eta");
    assert_eq!(bool_field(critical, "available"), Some(true));
    assert_eq!(number_field(critical, "point_ms"), Some(4.0));
    assert!(number_field(critical, "lower_ms").is_some());
    assert!(number_field(critical, "upper_ms").is_some());
    assert!(string_field(critical, "method")
        .unwrap_or("")
        .contains("serial critical-path"));
    let critical_parallelism = critical.get("parallelism").unwrap();
    assert_eq!(u64_field(critical_parallelism, "workers"), Some(1));
    assert_eq!(u64_field(critical_parallelism, "permitted_jobs"), Some(1));
    assert_eq!(
        critical
            .get("segments")
            .and_then(Json::as_array)
            .map(|items| items.len()),
        Some(5)
    );
    let duration_parallelism = duration.get("parallelism").unwrap();
    assert_eq!(u64_field(duration_parallelism, "workers"), Some(1));
    assert!(string_field(duration, "method")
        .unwrap_or("")
        .contains("critical_path_eta"));

    let memory = doc.get("expected_peak_memory").unwrap();
    assert_eq!(bool_field(memory, "available"), Some(true));
    let memory_context = memory.get("context").unwrap();
    assert_eq!(bool_field(memory_context, "available"), Some(false));
    assert!(string_field(memory_context, "reason").is_some());
    let memory_budget = memory.get("budget").unwrap();
    assert_eq!(u64_field(memory_budget, "limit_bytes"), Some(7_000_000));
    assert_eq!(
        bool_field(memory_budget, "combined_budget_exceed_available"),
        Some(true)
    );
    assert!(number_field(memory_budget, "combined_budget_exceed_probability").is_some());
    assert!(number_field(memory_budget, "exceed_likelihood").is_some());

    let dominant = doc
        .get("dominant_remaining_dependency")
        .expect("dominant_remaining_dependency");
    assert_eq!(bool_field(dominant, "available"), Some(true));
    assert_eq!(
        string_field(dominant, "kind"),
        Some("critical-path-segment")
    );
    assert_eq!(string_field(dominant, "id"), Some("load_semantics"));
    assert!(dominant.get("evidence").is_some());
    assert!(string_field(dominant, "selection_rule").is_some());
    assert!(string_field(dominant, "tie_break").is_some());

    let eta_change = doc.get("eta_change").expect("eta_change");
    assert_eq!(bool_field(eta_change, "available"), Some(true));
    assert_eq!(
        string_field(eta_change.get("prior").unwrap(), "source"),
        Some("profile_history_excluding_latest_sample")
    );
    assert_eq!(
        string_field(eta_change.get("current").unwrap(), "source"),
        Some("current_profile_history")
    );
    let codes = cause_codes(eta_change);
    assert!(codes.iter().any(|code| code == "sample_count_changed"));
    assert!(codes.iter().any(|code| code == "outcome_mix_changed"));
    assert!(number_field(eta_change, "delta_ms").is_some());
    assert!(string_field(eta_change, "method").is_some());

    let signals = doc.get("signals").unwrap();
    let graph = signals.get("dependency_graph").unwrap();
    assert_eq!(
        bool_field(graph, "critical_path_durations_available"),
        Some(true)
    );
    let signal_parallelism = signals.get("parallelism").unwrap();
    assert_eq!(u64_field(signal_parallelism, "workers"), Some(1));
    assert_eq!(u64_field(&signal_parallelism, "permitted_jobs"), Some(1));

    // Fields selection accepts the new additive plan fields.
    let fields = run(&[
        "verify",
        cert,
        "--state-dir",
        &state_text,
        "--plan",
        "--json",
        "--fields",
        "target,estimated_duration,dominant_remaining_dependency,eta_change",
        "--quiet",
    ]);
    assert_eq!(fields.code, 0, "stderr: {}", fields.stderr);
    let fields_doc = parse_json(&fields.stdout);
    assert!(fields_doc.get("estimated_duration").is_some());
    assert!(fields_doc.get("dominant_remaining_dependency").is_some());
    assert!(fields_doc.get("eta_change").is_some());

    // Human rendering includes the additive sections without ANSI escapes.
    let human = run(&[
        "verify",
        cert,
        "--state-dir",
        &state_text,
        "--plan",
        "--format",
        "human",
        "--quiet",
    ]);
    assert_eq!(human.code, 0, "stderr: {}", human.stderr);
    assert!(human.stdout.contains("critical_path_eta:"));
    assert!(human.stdout.contains("dominant_remaining_dependency:"));
    assert!(human.stdout.contains("eta_change:"));
    assert!(!human.stdout.contains('\u{1b}'));

    // Dry-run preserves the verification-plan schema with additive fields.
    let dry = run(&[
        "verify",
        cert,
        "--state-dir",
        &state_text,
        "--dry-run",
        "--format",
        "json",
        "--quiet",
    ]);
    assert_eq!(dry.code, 0, "stderr: {}", dry.stderr);
    let dry_doc = parse_json(&dry.stdout);
    assert_eq!(
        string_field(&dry_doc, "schema"),
        Some("tekmerion.verification-plan/1")
    );
    validate_schema("schemas/tekmerion.verification-plan.v1.json", &dry_doc);
    assert!(dry_doc.get("dominant_remaining_dependency").is_some());
    assert!(dry_doc.get("eta_change").is_some());

    // Cold state: critical path, dominant dependency and ETA change are
    // explicitly unavailable with reasons and no invented values.
    let cold_state = temp_dir("plan-cold");
    let cold_text = cold_state.to_str().unwrap().to_string();
    let cold = run(&[
        "verify",
        cert,
        "--state-dir",
        &cold_text,
        "--plan",
        "--json",
        "--quiet",
    ]);
    assert_eq!(cold.code, 0, "stderr: {}", cold.stderr);
    let cold_doc = parse_json(&cold.stdout);
    validate_schema("schemas/tekmerion.execution-plan.v1.json", &cold_doc);
    let cold_critical = cold_doc
        .get("estimated_duration")
        .and_then(|duration| duration.get("critical_path_eta"))
        .unwrap();
    assert_eq!(bool_field(cold_critical, "available"), Some(false));
    assert_eq!(cold_critical.get("point_ms"), Some(&Json::Null));
    assert!(string_field(cold_critical, "reason").is_some());
    let cold_dominant = cold_doc.get("dominant_remaining_dependency").unwrap();
    assert_eq!(bool_field(cold_dominant, "available"), Some(false));
    assert!(string_field(cold_dominant, "reason").is_some());
    let cold_change = cold_doc.get("eta_change").unwrap();
    assert_eq!(bool_field(cold_change, "available"), Some(false));
    assert!(string_field(cold_change, "reason").is_some());
    assert_eq!(cold_change.get("delta_ms"), Some(&Json::Null));
    assert!(cause_codes(cold_change).is_empty());

    let _ = fs::remove_dir_all(&state);
    let _ = fs::remove_dir_all(&cold_state);
}

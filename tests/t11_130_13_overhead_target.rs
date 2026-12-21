//! T11.130.13 tests: single-pass canonical NDJSON event writer, byte parity
//! with the JSON-tree encoder, schema validity, semantic transparency of the
//! instrumentation path, real `/proc` resource sampling, and honest benchmark
//! reporting. Native Rust only; no Python, no network, no repository mutation.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use tekmerion::tools::cli_support::benchmark_overhead;
use tekmerion::tools::execution_event::{
    Eta, ExecutionEvent, Phase, Progress, Resources, EXECUTION_EVENT_SCHEMA,
    EXECUTION_EVENT_SCHEMA_PATH, EXECUTION_EVENT_SCHEMA_VERSION,
};
use tekmerion::tools::json::{self, Json};
use tekmerion::tools::proc::{MemSample, ResourceSampler};
use tekmerion::tools::refcheck::{self, Stage};
use tekmerion::tools::schema_validate;

static COUNTER: AtomicU64 = AtomicU64::new(0);

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn temp_dir(label: &str) -> PathBuf {
    let serial = COUNTER.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!(
        "tekmerion-t11-130-13-{label}-{}-{}-{}",
        std::process::id(),
        tekmerion::tools::proc::now_unix_ms(),
        serial
    ));
    fs::create_dir_all(&dir).expect("create temp dir");
    dir
}

fn validate_schema(relative: &str, value: &Json) {
    let path = repo_root().join(relative);
    schema_validate::validate_file(&path, value)
        .unwrap_or_else(|errors| panic!("{relative} validation failed: {errors:?}"));
}

fn phase_for_stage(stage: Stage) -> Phase {
    match stage {
        Stage::Read | Stage::Parse => Phase::LoadSemantics,
        Stage::Digests => Phase::ResolveDependencies,
        Stage::Cnf | Stage::Encoding => Phase::ConstructCertificate,
        Stage::LratGrammar | Stage::LratAccept => Phase::DischargeObligations,
        Stage::Root | Stage::Result => Phase::IndependentVerification,
    }
}

fn semantic_stage_view(report: &refcheck::Report) -> Vec<(Stage, String, String, Option<u32>)> {
    report
        .stages
        .iter()
        .map(|result| {
            (
                result.stage,
                format!("{:?}", result.outcome),
                result.detail.clone(),
                result.step_id,
            )
        })
        .collect()
}

#[test]
fn direct_writer_is_byte_identical_on_real_instrumentation_and_preserves_semantics() {
    let fixture = repo_root().join("tests/fixtures/native/sub_add_64.cert");
    let plain = refcheck::diagnose(&fixture);
    assert!(
        plain.accepted(),
        "fixture must be accepted: {}",
        plain.verdict()
    );

    let run_id = "run-t11-130-13".to_string();
    let correlation_id = "corr-t11-130-13".to_string();
    let target = fixture.to_string_lossy().into_owned();
    let mut sequence = 0u64;
    let mut sampler = ResourceSampler::new();
    let mut buffer = String::with_capacity(512);
    let mut encoded_lines = Vec::new();

    let instrumented = refcheck::diagnose_with_control(&fixture, |stage_result| {
        let event = ExecutionEvent {
            schema_version: EXECUTION_EVENT_SCHEMA_VERSION,
            event: "phase.completed".to_string(),
            run_id: run_id.clone(),
            correlation_id: correlation_id.clone(),
            sequence,
            phase: phase_for_stage(stage_result.stage).as_str().to_string(),
            obligation_id: stage_result.step_id.map(|id| format!("step:{id}")),
            target: Some(target.clone()),
            elapsed_ms: stage_result.millis(),
            progress: Progress::measured(
                sequence + 1,
                Stage::ALL.len() as u64,
                "stage",
                "refcheck-diagnose",
            ),
            eta: Eta::unavailable("test"),
            resources: {
                let (sample, age) = sampler.sample();
                Resources::from_sample(sample, age)
            },
            metrics: BTreeMap::new(),
            error: None,
            detail: Some(stage_result.detail.clone()),
        };
        sequence += 1;

        // Byte parity with the JSON-tree encoder on every real event.
        let expected = json::encode(&event.to_json());
        buffer.clear();
        event.write_ndjson_into(&mut buffer);
        assert_eq!(
            buffer, expected,
            "byte parity for sequence {}",
            event.sequence
        );
        assert_eq!(event.to_ndjson_line(), expected);

        let parsed = json::parse(buffer.as_bytes()).expect("valid JSON line");
        validate_schema(EXECUTION_EVENT_SCHEMA_PATH, &parsed);
        assert_eq!(
            parsed.get("schema").and_then(Json::as_str),
            Some(EXECUTION_EVENT_SCHEMA)
        );
        let decoded = ExecutionEvent::from_json(&parsed).expect("typed parse");
        assert_eq!(decoded.sequence, event.sequence);
        assert_eq!(decoded.phase, event.phase);
        assert_eq!(json::encode(&decoded.to_json()), expected);
        encoded_lines.push(buffer.clone());
        true
    });

    assert!(instrumented.accepted());
    assert_eq!(sequence, Stage::ALL.len() as u64);
    assert_eq!(encoded_lines.len(), Stage::ALL.len());
    assert_eq!(instrumented.verdict(), plain.verdict());
    assert_eq!(instrumented.file_len, plain.file_len);
    assert_eq!(instrumented.file_digest, plain.file_digest);
    assert_eq!(instrumented.proposition, plain.proposition);
    assert_eq!(instrumented.proposition_digest, plain.proposition_digest);
    assert_eq!(
        semantic_stage_view(&instrumented),
        semantic_stage_view(&plain),
        "instrumentation must not change stage outcomes or details"
    );

    // Every line is one complete NDJSON record with a contiguous sequence.
    for (index, line) in encoded_lines.iter().enumerate() {
        assert!(
            !line.contains('\n'),
            "event object has no embedded raw newline"
        );
        let parsed = json::parse(line.as_bytes()).unwrap();
        assert_eq!(
            parsed.get("sequence").and_then(Json::as_u64),
            Some(index as u64)
        );
    }
}

#[test]
fn benchmark_report_is_truthful_about_workload_target_and_statistics() {
    let repo = repo_root();
    let fixture = repo.join("tests/fixtures/native/sub_add_64.cert");
    let expected_bytes = fs::metadata(&fixture).expect("fixture metadata").len();
    let fixture_sha = tekmerion::tools::sha256::hex(&fs::read(&fixture).unwrap());
    let state = temp_dir("bench");
    let doc = benchmark_overhead(&fixture, 3, &state).expect("benchmark runs");

    assert_eq!(
        doc.get("schema").and_then(Json::as_str),
        Some("tekmerion.benchmark/1")
    );
    assert_eq!(
        doc.get("fixture_bytes").and_then(Json::as_u64),
        Some(expected_bytes)
    );
    assert_eq!(
        doc.get("fixture_sha256").and_then(Json::as_str),
        Some(fixture_sha.as_str())
    );
    assert_eq!(doc.get("iterations").and_then(Json::as_u64), Some(3));
    let workload = doc.get("workload").and_then(Json::as_str).unwrap_or("");
    assert!(workload.contains("sub_add_64"), "workload: {workload}");
    let instrumentation = doc
        .get("instrumentation")
        .and_then(Json::as_str)
        .unwrap_or("");
    assert!(
        instrumentation.contains("/proc/self/status") && instrumentation.contains("NDJSON"),
        "instrumentation: {instrumentation}"
    );

    for section in ["uninstrumented", "instrumented"] {
        let stats = doc
            .get(section)
            .unwrap_or_else(|| panic!("missing {section}"));
        let min = stats.get("min_ms").and_then(Json::as_f64).unwrap();
        let median = stats.get("median_ms").and_then(Json::as_f64).unwrap();
        let max = stats.get("max_ms").and_then(Json::as_f64).unwrap();
        let mean = stats.get("mean_ms").and_then(Json::as_f64).unwrap();
        assert!(
            min > 0.0 && min <= median && median <= max,
            "{section}: {stats:?}"
        );
        assert!(mean >= min && mean <= max, "{section}: {stats:?}");
    }

    let plain_mean = doc
        .get("uninstrumented")
        .and_then(|s| s.get("mean_ms"))
        .and_then(Json::as_f64)
        .unwrap();
    let inst_mean = doc
        .get("instrumented")
        .and_then(|s| s.get("mean_ms"))
        .and_then(Json::as_f64)
        .unwrap();
    let overhead = doc
        .get("overhead_mean_percent")
        .and_then(Json::as_f64)
        .unwrap();
    let expected = ((inst_mean - plain_mean) / plain_mean) * 100.0;
    assert!(
        (overhead - expected).abs() < 0.05,
        "reported overhead {overhead} vs recomputed {expected}"
    );
    let target = doc
        .get("target_percent")
        .and_then(Json::as_f64)
        .expect("target_percent");
    assert_eq!(target, 1.0);
    let meets = doc
        .get("meets_target")
        .and_then(Json::as_bool)
        .expect("meets_target");
    assert_eq!(
        meets,
        overhead < target,
        "meets_target must be exactly overhead_mean_percent < target_percent"
    );
    let _ = fs::remove_dir_all(&state);
}

#[test]
fn real_proc_resource_sampling_and_unavailable_are_preserved() {
    let sample = tekmerion::tools::proc::sample_self_memory();
    let resources = Resources::from_sample(sample, 0);
    let sampled = Resources::sample();
    let proc_present = Path::new("/proc/self/status").exists();
    assert_eq!(resources.live_heap_bytes, None);
    assert_eq!(resources.sample_age_ms, Some(0));
    if proc_present {
        assert!(sample.rss_bytes.is_some(), "VmRSS readable");
        assert!(sample.peak_rss_bytes.is_some(), "VmHWM readable");
        assert!(sample.vm_size_bytes.is_some(), "VmSize readable");
        assert!(sample.rss_bytes.unwrap() > 0);
        assert!(sample.vm_size_bytes.unwrap() > 0);
        assert!(sampled.rss_bytes.is_some_and(|rss| rss > 0));
        assert!(resources.source.contains("/proc/self/status"));
        assert!(resources.note.contains("not applicable"));
        assert_eq!(resources.rss_bytes, sample.rss_bytes);
        assert_eq!(resources.peak_rss_bytes, sample.peak_rss_bytes);
        assert_eq!(resources.vm_size_bytes, sample.vm_size_bytes);
    }

    let mut sampler = ResourceSampler::new();
    let (first, first_age) = sampler.sample();
    assert_eq!(first_age, 0, "first sample is fresh");
    let (second, second_age) = sampler.sample();
    assert!(
        second_age < 100,
        "cached sample age is disclosed ({second_age} ms)"
    );
    if second_age > 0 {
        assert_eq!(first.rss_bytes, second.rss_bytes);
        assert_eq!(first.peak_rss_bytes, second.peak_rss_bytes);
    }

    // A missing sample is reported as null/unavailable, never fabricated zero.
    let unavailable = Resources::from_sample(MemSample::default(), 0);
    let event = ExecutionEvent {
        schema_version: EXECUTION_EVENT_SCHEMA_VERSION,
        event: "phase.completed".to_string(),
        run_id: "run-unavailable".to_string(),
        correlation_id: "corr-unavailable".to_string(),
        sequence: 0,
        phase: Phase::LoadSemantics.as_str().to_string(),
        obligation_id: None,
        target: None,
        elapsed_ms: 0.5,
        progress: Progress::unavailable("none"),
        eta: Eta::unavailable("none"),
        resources: unavailable,
        metrics: BTreeMap::new(),
        error: None,
        detail: None,
    };
    let line = event.to_ndjson_line();
    assert_eq!(line, json::encode(&event.to_json()));
    let parsed = json::parse(line.as_bytes()).unwrap();
    validate_schema(EXECUTION_EVENT_SCHEMA_PATH, &parsed);
    let resources_json = parsed.get("resources").expect("resources");
    assert_eq!(resources_json.get("rss_bytes").and_then(Json::as_u64), None);
    assert_eq!(
        resources_json.get("source").and_then(Json::as_str),
        Some("unavailable")
    );
    let decoded = ExecutionEvent::from_json(&parsed).unwrap();
    assert_eq!(decoded.resources.rss_bytes, None);
    assert_eq!(decoded.resources.source, "unavailable");
}

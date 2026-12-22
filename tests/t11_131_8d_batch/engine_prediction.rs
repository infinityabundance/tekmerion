//! Ported `tests/test_engine_prediction.py` (T11.131.8d).
//!
//! Exercises the native `engine_prediction` library and CLI on bounded
//! temporary fixtures and validates the committed calibration log/report.
//! No Python runtime, no network, no proof/kernel run.

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use tekmerion::tools::engine_prediction as ep;
use tekmerion::tools::py_json::J;

use crate::support::*;

fn prediction_fields(pid: &str) -> ep::PredictionInput {
    ep::PredictionInput {
        prediction_id: pid.to_string(),
        target: "exp-test".to_string(),
        scope: "temporary fixture".to_string(),
        created_utc: "2026-12-19T10:00:00Z".to_string(),
        expected_outcome: "close".to_string(),
        rationale: "fixture rationale".to_string(),
        author: "tester".to_string(),
        model: "unit-test".to_string(),
        mode: "prospective".to_string(),
        backfill_source: None,
        expected_failing_step: None,
        expected_goal: None,
        probability: None,
        identity: None,
    }
}

fn outcome_input(pid: &str, evidence: &str) -> ep::OutcomeInput {
    ep::OutcomeInput {
        prediction_id: pid.to_string(),
        observed_utc: "2026-12-19T10:00:05Z".to_string(),
        actual_outcome: "close".to_string(),
        evidence: evidence.to_string(),
        actual_failing_step: None,
        actual_goal: None,
        notes: None,
        evidence_sha256: None,
    }
}

fn error_message<T: std::fmt::Debug>(result: Result<T, ep::EpError>) -> String {
    match result {
        Ok(value) => panic!("expected refusal, got {value:?}"),
        Err(ep::EpError::Refused(message)) | Err(ep::EpError::Io(message)) => message,
    }
}

fn prediction_body(pid: &str) -> J {
    ep::build_prediction_record(&prediction_fields(pid)).expect("default prediction body")
}

fn outcome_body(pid: &str, evidence: J) -> J {
    J::obj(vec![
        ("kind", J::str("outcome")),
        ("prediction_id", J::str(pid)),
        ("observed_utc", J::str("2026-12-19T10:00:05Z")),
        ("actual_outcome", J::str("close")),
        ("actual_failing_step", J::Null),
        ("actual_goal", J::Null),
        ("evidence", evidence),
        ("notes", J::Null),
    ])
}

fn chain(records: Vec<J>) -> J {
    let mut chained: Vec<J> = Vec::new();
    let mut prev: Option<String> = None;
    for body in records {
        let rec = ep::finalize_record(body, prev.as_deref());
        prev = rec
            .get("record_sha256")
            .and_then(J::as_str)
            .map(|s| s.to_string());
        chained.push(rec);
    }
    let count = chained.len() as i64;
    J::obj(vec![
        ("schema", J::str(ep::SCHEMA)),
        ("task", J::str(ep::TASK)),
        ("append_only", J::Bool(true)),
        ("record_count", J::int(count)),
        (
            "head_sha256",
            prev.map(J::Str).unwrap_or(J::Null),
        ),
        ("records", J::Arr(chained)),
    ])
}

fn set_record_field(doc: &mut J, index: usize, key: &str, value: J) {
    let records = doc
        .get_mut("records")
        .and_then(J::as_arr_mut)
        .expect("records array");
    records[index].insert(key, value);
}

fn strip_chain(record: &J) -> J {
    let mut clone = record.clone();
    if let J::Obj(members) = &mut clone {
        members.retain(|(key, _)| key != "prev_sha256" && key != "record_sha256");
    }
    clone
}

fn records_clone(doc: &J) -> Vec<J> {
    doc.get("records")
        .and_then(J::as_arr)
        .expect("records")
        .to_vec()
}

fn run_cli(args: &[&str], root: &Path) -> Run {
    let mut full = vec![
        "--root".to_string(),
        root.to_string_lossy().into_owned(),
    ];
    full.extend(args.iter().map(|s| (*s).to_string()));
    run_bin_in("engine_prediction", &full, &repo_root(), &[])
}

fn approx(actual: f64, expected: f64) {
    assert!(
        (actual - expected).abs() < 1e-9,
        "expected {expected}, got {actual}"
    );
}

#[test]
fn schema_file_matches_tool_constants() {
    let schema_path = repo_root().join("schemas/tekmerion.engine-prediction.v1.json");
    let schema = parse_j_file(&schema_path);
    assert_eq!(j_str(&schema, &["$id"]), "tekmerion.engine-prediction.v1");
    assert_eq!(
        j_str(&schema, &["properties", "schema", "const"]),
        ep::SCHEMA
    );
    assert_eq!(
        j_str(&schema, &["properties", "task", "const"]),
        ep::TASK
    );
    let one_of = j_arr(
        &schema,
        &["properties", "records", "items", "oneOf"],
    );
    let ref_text = j_path(&one_of[0], &["$ref"])
        .as_str()
        .expect("$ref string");
    let last = ref_text.rsplit('/').next().unwrap_or("");
    assert_eq!(last, "prediction");
    let pred_required: Vec<String> = j_arr(&schema, &["$defs", "prediction", "required"])
        .iter()
        .map(|v| v.as_str().expect("required string").to_string())
        .collect();
    let out_required: Vec<String> = j_arr(&schema, &["$defs", "outcome", "required"])
        .iter()
        .map(|v| v.as_str().expect("required string").to_string())
        .collect();
    let expected_pred: Vec<String> = ep::PREDICTION_FIELDS
        .iter()
        .map(|s| (*s).to_string())
        .collect();
    let expected_out: Vec<String> = ep::OUTCOME_FIELDS.iter().map(|s| (*s).to_string()).collect();
    let mut pred_set = pred_required;
    pred_set.sort();
    let mut expected_pred_set = expected_pred;
    expected_pred_set.sort();
    assert_eq!(pred_set, expected_pred_set);
    let mut out_set = out_required;
    out_set.sort();
    let mut expected_out_set = expected_out;
    expected_out_set.sort();
    assert_eq!(out_set, expected_out_set);
    let size = fs::metadata(&schema_path).unwrap().len() as usize;
    assert!(size < ep::MAX_BLOB_BYTES);
}

#[test]
fn append_validate_and_evidence_binding() {
    let tmp = TempDir::new("ep-append");
    let root = tmp.path();
    let log = root.join("log.json");
    let ev = root.join("evidence.txt");
    fs::write(&ev, "actual command output\n").unwrap();
    let mut input = prediction_fields("p1");
    input.expected_outcome = "close".to_string();
    input.expected_goal = Some("PLAN_GATE_ALL_OK".to_string());
    input.probability = Some(0.9);
    let (rec, _doc) = ep::append_prediction(&log, &input, root).expect("append p1");
    assert_eq!(j_str(&rec, &["kind"]), "prediction");
    assert_eq!(j_path(&rec, &["expected_close"]).as_bool(), Some(true));
    let mut out_input = outcome_input("p1", "evidence.txt");
    out_input.observed_utc = "2026-12-19T10:00:05Z".to_string();
    out_input.actual_outcome = "close".to_string();
    out_input.actual_goal = Some("PLAN_GATE_ALL_OK".to_string());
    let (out, doc) = ep::append_outcome(&log, &out_input, root).expect("append outcome p1");
    assert_eq!(j_str(&out, &["evidence", "path"]), "evidence.txt");
    assert_eq!(
        j_str(&out, &["evidence", "sha256"]),
        ep::sha256_bytes(&fs::read(&ev).unwrap())
    );
    assert_eq!(
        j_i64(&out, &["evidence", "bytes"]),
        fs::metadata(&ev).unwrap().len() as i64
    );
    assert_eq!(ep::validate_log_document(&doc, root, true), Vec::<String>::new());
    assert_eq!(
        j_str(&doc, &["head_sha256"]),
        j_str(&out, &["record_sha256"])
    );
    assert_eq!(j_i64(&doc, &["record_count"]), 2);
    let mut second = prediction_fields("p2");
    second.created_utc = "2026-12-19T10:01:00Z".to_string();
    let (rec2, doc2) = ep::append_prediction(&log, &second, root).expect("append p2");
    let records = j_arr(&doc2, &["records"]);
    assert_eq!(
        j_str(&records[1], &["record_sha256"]),
        j_str(&rec2, &["prev_sha256"])
    );
    assert_eq!(ep::validate_log_document(&doc2, root, true), Vec::<String>::new());
}

#[test]
fn duplicate_prediction_id_and_duplicate_outcome_refused() {
    let tmp = TempDir::new("ep-dup");
    let root = tmp.path();
    let log = root.join("log.json");
    fs::write(root.join("ev.txt"), "e\n").unwrap();
    ep::append_prediction(&log, &prediction_fields("dup"), root).expect("first prediction");
    let err = error_message(ep::append_prediction(
        &log,
        &prediction_fields("dup"),
        root,
    ));
    assert!(err.contains("duplicate-prediction-id"), "{err}");
    ep::append_outcome(&log, &outcome_input("dup", "ev.txt"), root).expect("first outcome");
    let mut second_outcome = outcome_input("dup", "ev.txt");
    second_outcome.observed_utc = "2026-12-19T10:00:06Z".to_string();
    let err2 = error_message(ep::append_outcome(&log, &second_outcome, root));
    assert!(err2.contains("duplicate-outcome"), "{err2}");
}

#[test]
fn timestamp_without_timezone_and_non_utc_refused() {
    let tmp = TempDir::new("ep-ts");
    let root = tmp.path();
    let log = root.join("log.json");
    for bad in [
        "2026-12-19T10:00:00",
        "2026-12-19T10:00:00+02:00",
        "2026-12-19 10:00:00Z",
    ] {
        let mut input = prediction_fields("bad-ts");
        input.created_utc = bad.to_string();
        let err = error_message(ep::append_prediction(&log, &input, root));
        assert!(err.contains("timestamp"), "{bad}: {err}");
    }
    assert!(!log.exists());
}

#[test]
fn prospective_outcome_before_prediction_timestamp_refused() {
    let tmp = TempDir::new("ep-order-ts");
    let root = tmp.path();
    let log = root.join("log.json");
    fs::write(root.join("ev.txt"), "e\n").unwrap();
    let mut input = prediction_fields("p1");
    input.created_utc = "2026-12-19T10:00:10Z".to_string();
    ep::append_prediction(&log, &input, root).expect("prediction");
    for observed in ["2026-12-19T10:00:09Z", "2026-12-19T10:00:10Z"] {
        let mut outcome = outcome_input("p1", "ev.txt");
        outcome.observed_utc = observed.to_string();
        let err = error_message(ep::append_outcome(&log, &outcome, root));
        assert!(
            err.contains("prospective-outcome-not-after-prediction"),
            "{observed}: {err}"
        );
    }
}

#[test]
fn outcome_before_prediction_log_order_refused() {
    let tmp = TempDir::new("ep-log-order");
    let root = tmp.path();
    fs::write(root.join("ev.txt"), "e\n").unwrap();
    let ev = J::obj(vec![
        ("path", J::str("ev.txt")),
        ("sha256", J::str(ep::sha256_file(&root.join("ev.txt")).unwrap())),
        ("bytes", J::int(2)),
    ]);
    let doc = chain(vec![outcome_body("late", ev), prediction_body("late")]);
    let problems = ep::validate_log_document(&doc, root, true);
    assert!(
        problems.iter().any(|p| p.contains("outcome-before-prediction")),
        "{problems:?}"
    );
}

#[test]
fn evidence_digest_mismatch_missing_and_uncommitted_refused() {
    let tmp = TempDir::new("ep-evidence");
    let root = tmp.path();
    let outside = root
        .parent()
        .unwrap_or_else(|| Path::new("/tmp"))
        .join("outside-engine-prediction-evidence.txt");
    let log = root.join("log.json");
    let ev = root.join("ev.txt");
    fs::write(&ev, "original\n").unwrap();
    ep::append_prediction(&log, &prediction_fields("p1"), root).expect("prediction");
    let mut bad_digest = outcome_input("p1", "ev.txt");
    bad_digest.observed_utc = "2026-12-19T10:00:05Z".to_string();
    bad_digest.evidence_sha256 = Some("0".repeat(64));
    let err = error_message(ep::append_outcome(&log, &bad_digest, root));
    assert!(err.contains("evidence-sha256-mismatch"), "{err}");
    let outside_text = outside.to_string_lossy().into_owned();
    for bad_path in [
        "missing.txt".to_string(),
        "../outside.txt".to_string(),
        outside_text,
        ".bench/ml_files/secret.ml".to_string(),
        ".bench/s2n-bignum/arm/proofs/x.ml".to_string(),
    ] {
        let mut outcome = outcome_input("p1", &bad_path);
        outcome.observed_utc = "2026-12-19T10:00:05Z".to_string();
        let result = ep::append_outcome(&log, &outcome, root);
        assert!(result.is_err(), "path should be refused: {bad_path}");
    }
    ep::append_outcome(&log, &outcome_input("p1", "ev.txt"), root).expect("valid outcome");
    fs::write(&ev, "tampered bytes\n").unwrap();
    let message = error_message(ep::validate_log_file(&log, root, true));
    assert!(message.contains("evidence.sha256-mismatch"), "{message}");
    assert!(message.contains("evidence.bytes-mismatch"), "{message}");
}

#[test]
fn probability_validation_and_retrospective_rules() {
    let tmp = TempDir::new("ep-prob");
    let root = tmp.path();
    let log = root.join("log.json");
    for bad in [-0.01f64, 1.01f64, f64::NAN] {
        let mut input = prediction_fields("p-bad");
        input.probability = Some(bad);
        let err = error_message(ep::append_prediction(&log, &input, root));
        assert!(err.contains("probability"), "{bad}: {err}");
    }
    // Boolean probabilities are refused by the document validator (the typed
    // Rust builder takes Option<f64>, so this boundary is checked directly).
    let mut bool_prediction = prediction_body("p-bad-bool");
    bool_prediction.insert("probability", J::Bool(true));
    let doc = chain(vec![bool_prediction]);
    let problems = ep::validate_log_document(&doc, root, true);
    assert!(
        problems.iter().any(|p| p.contains("probability")),
        "{problems:?}"
    );
    let mut retro = prediction_fields("p-retro");
    retro.mode = "retrospective".to_string();
    let err = error_message(ep::append_prediction(&log, &retro, root));
    assert!(err.contains("retrospective-requires-nonempty-source"), "{err}");
    let mut pro = prediction_fields("p-pro");
    pro.mode = "prospective".to_string();
    pro.backfill_source = Some("receipt line 1".to_string());
    let err = error_message(ep::append_prediction(&log, &pro, root));
    assert!(err.contains("prospective-must-be-null"), "{err}");
    let mut secret = prediction_fields("p-secret");
    secret.rationale = "api_key=abc123".to_string();
    let err = error_message(ep::append_prediction(&log, &secret, root));
    assert!(err.contains("secret-material-refused"), "{err}");
}

#[test]
fn scoring_accuracy_brier_log_loss_bins_and_step_goal_match() {
    let tmp = TempDir::new("ep-score");
    let root = tmp.path();
    let log = root.join("log.json");
    fs::write(root.join("ev.txt"), "evidence\n").unwrap();
    let cases: Vec<(
        &str,
        &str,
        &str,
        Option<&str>,
        Option<&str>,
        Option<&str>,
        Option<&str>,
        Option<f64>,
        &str,
        &str,
    )> = vec![
        (
            "p1",
            "close",
            "close",
            None,
            None,
            Some("goal-z"),
            Some("goal-z"),
            Some(0.9),
            "2026-12-19T10:00:00Z",
            "2026-12-19T10:00:01Z",
        ),
        (
            "p2",
            "refused",
            "close",
            Some("route-mismatch"),
            Some("route-mismatch"),
            None,
            None,
            Some(0.2),
            "2026-12-19T10:00:02Z",
            "2026-12-19T10:00:03Z",
        ),
        (
            "p3",
            "close",
            "close",
            None,
            None,
            Some("goal-a"),
            Some("goal-b"),
            Some(0.6),
            "2026-12-19T10:00:04Z",
            "2026-12-19T10:00:05Z",
        ),
        (
            "p4",
            "refuse",
            "refuse",
            Some("step-exact"),
            Some("step-exact"),
            None,
            None,
            None,
            "2026-12-19T10:00:06Z",
            "2026-12-19T10:00:07Z",
        ),
    ];
    for (pid, exp, act, se, sa, ge, ga, prob, created, observed) in cases {
        let mut prediction = prediction_fields(pid);
        prediction.expected_outcome = exp.to_string();
        prediction.expected_failing_step = se.map(str::to_string);
        prediction.expected_goal = ge.map(str::to_string);
        prediction.probability = prob;
        prediction.created_utc = created.to_string();
        ep::append_prediction(&log, &prediction, root).expect("prediction");
        let mut outcome = outcome_input(pid, "ev.txt");
        outcome.observed_utc = observed.to_string();
        outcome.actual_outcome = act.to_string();
        outcome.actual_failing_step = sa.map(str::to_string);
        outcome.actual_goal = ga.map(str::to_string);
        ep::append_outcome(&log, &outcome, root).expect("outcome");
    }
    let doc = ep::validate_log_file(&log, root, true).expect("valid log");
    let report = ep::build_report(&doc, &log, root).expect("report");
    let primary = j_path(&report, &["primary_prospective"]);
    assert_eq!(j_i64(primary, &["outcome_accuracy", "k"]), 3);
    assert_eq!(j_i64(primary, &["outcome_accuracy", "n"]), 4);
    approx(
        j_f64(primary, &["outcome_accuracy", "wilson", "estimate"]),
        0.75,
    );
    assert_eq!(j_i64(primary, &["close_refusal_accuracy", "k"]), 3);
    assert_eq!(j_i64(primary, &["close_refusal_accuracy", "n"]), 4);
    let conf = j_path(primary, &["close_refusal_accuracy", "confusion"]);
    assert_eq!(j_i64(conf, &["expected_close", "actual_close"]), 2);
    assert_eq!(j_i64(conf, &["expected_refuse", "actual_close"]), 1);
    assert_eq!(j_i64(conf, &["expected_refuse", "actual_refuse"]), 1);
    assert_eq!(
        j_i64(primary, &["exact_failing_step_match_rate", "k"]),
        2
    );
    assert_eq!(
        j_i64(primary, &["exact_failing_step_match_rate", "n"]),
        2
    );
    approx(
        j_f64(
            primary,
            &["exact_failing_step_match_rate", "wilson", "estimate"],
        ),
        1.0,
    );
    assert_eq!(j_i64(primary, &["exact_goal_match_rate", "k"]), 1);
    assert_eq!(j_i64(primary, &["exact_goal_match_rate", "n"]), 2);
    approx(
        j_f64(primary, &["exact_goal_match_rate", "wilson", "estimate"]),
        0.5,
    );
    let prob = j_path(primary, &["probability_calibration"]);
    assert_eq!(j_path(prob, &["defined"]).as_bool(), Some(true));
    assert_eq!(j_i64(prob, &["n"]), 3);
    assert_eq!(j_i64(prob, &["count_correct"]), 2);
    let expected_brier = ((0.9f64 - 1.0).powi(2)
        + (0.2f64 - 0.0).powi(2)
        + (0.6f64 - 1.0).powi(2))
        / 3.0;
    approx(j_f64(prob, &["brier"]), expected_brier);
    let expected_ll = -(0.9f64.ln() + (1.0f64 - 0.2).ln() + 0.6f64.ln()) / 3.0;
    approx(j_f64(prob, &["log_loss"]), expected_ll);
    approx(j_f64(prob, &["log_loss_epsilon"]), ep::LOG_LOSS_EPSILON);
    let mut bins: BTreeMap<i64, &J> = BTreeMap::new();
    for item in j_arr(prob, &["reliability_bins"]) {
        let low = j_path(item, &["low"]).as_f64().expect("bin low");
        bins.insert((low * 10.0).round() as i64, item);
    }
    let bin8 = bins[&8];
    assert_eq!(j_i64(bin8, &["count"]), 1);
    approx(j_f64(bin8, &["mean_probability"]), 0.9);
    approx(j_f64(bin8, &["empirical_accuracy"]), 1.0);
    approx(j_f64(bin8, &["calibration_gap"]), 0.1);
    let bin2 = bins[&2];
    assert_eq!(j_i64(bin2, &["count"]), 1);
    approx(j_f64(bin2, &["empirical_accuracy"]), 0.0);
    approx(j_f64(bin2, &["calibration_gap"]), -0.2);
    let bin6 = bins[&6];
    assert_eq!(j_i64(bin6, &["count"]), 1);
    approx(j_f64(bin6, &["calibration_gap"]), 0.4);
    let bin0 = bins[&0];
    assert_eq!(j_i64(bin0, &["count"]), 0);
    assert!(matches!(j_path(bin0, &["mean_probability"]), J::Null));
}

#[test]
fn n_zero_is_explicitly_undefined() {
    let tmp = TempDir::new("ep-n0");
    let root = tmp.path();
    let log = root.join("log.json");
    let doc = ep::new_log_document();
    ep::write_log_document(&log, &doc).expect("write empty log");
    let loaded = ep::validate_log_file(&log, root, true).expect("validate empty");
    let report = ep::build_report(&loaded, &log, root).expect("report");
    let primary = j_path(&report, &["primary_prospective"]);
    assert_eq!(j_i64(&report, &["counts", "scored_prospective"]), 0);
    for key in [
        "outcome_accuracy",
        "close_refusal_accuracy",
        "exact_failing_step_match_rate",
        "exact_goal_match_rate",
    ] {
        let entry = j_path(primary, &[key]);
        assert_eq!(j_i64(entry, &["n"]), 0, "{key}");
        assert_eq!(
            j_path(entry, &["wilson", "defined"]).as_bool(),
            Some(false),
            "{key}"
        );
        assert_eq!(
            j_str(entry, &["wilson", "reason"]),
            "no_trials",
            "{key}"
        );
        assert!(matches!(j_path(entry, &["wilson", "estimate"]), J::Null));
        assert!(matches!(j_path(entry, &["wilson", "low"]), J::Null));
        assert!(matches!(j_path(entry, &["wilson", "high"]), J::Null));
    }
    let prob = j_path(primary, &["probability_calibration"]);
    assert_eq!(j_path(prob, &["defined"]).as_bool(), Some(false));
    assert_eq!(
        j_str(prob, &["reason"]),
        "no_probabilistic_predictions"
    );
    assert!(matches!(j_path(prob, &["brier"]), J::Null));
    assert!(matches!(j_path(prob, &["log_loss"]), J::Null));
    assert!(j_arr(prob, &["reliability_bins"]).is_empty());
    assert_eq!(
        j_path(
            &report,
            &[
                "retrospective_excluded",
                "summary",
                "outcome_accuracy",
                "wilson",
                "defined"
            ]
        )
        .as_bool(),
        Some(false)
    );
}

#[test]
fn retrospective_predictions_excluded_from_primary() {
    let tmp = TempDir::new("ep-retro");
    let root = tmp.path();
    let log = root.join("log.json");
    fs::write(root.join("ev.txt"), "e\n").unwrap();
    let mut pro = prediction_fields("pro");
    pro.expected_outcome = "close".to_string();
    pro.created_utc = "2026-12-19T10:00:00Z".to_string();
    pro.probability = Some(0.8);
    ep::append_prediction(&log, &pro, root).expect("pro prediction");
    let mut pro_out = outcome_input("pro", "ev.txt");
    pro_out.observed_utc = "2026-12-19T10:00:01Z".to_string();
    pro_out.actual_outcome = "close".to_string();
    ep::append_outcome(&log, &pro_out, root).expect("pro outcome");
    let mut retro = prediction_fields("retro");
    retro.expected_outcome = "refuse".to_string();
    retro.created_utc = "2026-12-19T11:00:00Z".to_string();
    retro.mode = "retrospective".to_string();
    retro.backfill_source =
        Some("recorded after observing the run in receipt fixture".to_string());
    retro.probability = Some(0.9);
    ep::append_prediction(&log, &retro, root).expect("retro prediction");
    let mut retro_out = outcome_input("retro", "ev.txt");
    retro_out.observed_utc = "2026-12-19T10:30:00Z".to_string();
    retro_out.actual_outcome = "close".to_string();
    ep::append_outcome(&log, &retro_out, root).expect("retro outcome");
    let doc = ep::validate_log_file(&log, root, true).expect("valid");
    let report = ep::build_report(&doc, &log, root).expect("report");
    assert_eq!(j_i64(&report, &["counts", "scored_prospective"]), 1);
    assert_eq!(j_i64(&report, &["counts", "scored_retrospective"]), 1);
    let primary = j_path(&report, &["primary_prospective"]);
    assert_eq!(j_i64(primary, &["outcome_accuracy", "n"]), 1);
    assert_eq!(j_i64(primary, &["outcome_accuracy", "k"]), 1);
    assert_eq!(j_i64(primary, &["probability_calibration", "n"]), 1);
    approx(j_f64(primary, &["probability_calibration", "brier"]), 0.04);
    let retro_section = j_path(&report, &["retrospective_excluded"]);
    assert_eq!(
        j_path(retro_section, &["excluded_from_primary"]).as_bool(),
        Some(true)
    );
    assert_eq!(
        j_i64(retro_section, &["summary", "outcome_accuracy", "n"]),
        1
    );
    assert_eq!(
        j_i64(retro_section, &["summary", "outcome_accuracy", "k"]),
        0
    );
    let row = j_arr(&report, &["predictions"])
        .iter()
        .find(|row| j_str(row, &["prediction_id"]) == "retro")
        .expect("retro row");
    assert_eq!(j_str(row, &["mode"]), "retrospective");
    assert_eq!(j_path(row, &["outcome_match"]).as_bool(), Some(false));
}

#[test]
fn tampering_and_backfill_without_detection_refused() {
    let tmp = TempDir::new("ep-tamper");
    let root = tmp.path();
    let log = root.join("log.json");
    fs::write(root.join("ev.txt"), "e\n").unwrap();
    let mut p1 = prediction_fields("p1");
    p1.created_utc = "2026-12-19T10:00:00Z".to_string();
    ep::append_prediction(&log, &p1, root).expect("prediction");
    ep::append_outcome(&log, &outcome_input("p1", "ev.txt"), root).expect("outcome");
    let doc = ep::load_log_document(&log, false).expect("load log");

    // 1. Modify a prediction/timestamp without recomputing the hash chain.
    let mut tampered = doc.clone();
    set_record_field(
        &mut tampered,
        0,
        "created_utc",
        J::str("2026-12-19T10:00:04Z"),
    );
    let problems = ep::validate_log_document(&tampered, root, true);
    assert!(
        problems.iter().any(|p| p.contains("record_sha256-mismatch")),
        "{problems:?}"
    );

    // 2. Recompute the first hash only: the next record's prev_sha256 breaks.
    let mut tampered2 = doc.clone();
    set_record_field(
        &mut tampered2,
        0,
        "created_utc",
        J::str("2026-12-19T10:00:04Z"),
    );
    let recomputed = ep::compute_record_sha256(&records_clone(&tampered2)[0]);
    set_record_field(&mut tampered2, 0, "record_sha256", J::str(recomputed));
    let problems2 = ep::validate_log_document(&tampered2, root, true);
    assert!(
        problems2.iter().any(|p| p.contains("prev_sha256-mismatch")),
        "{problems2:?}"
    );
    let mut tampered_head = doc.clone();
    tampered_head.insert("head_sha256", J::str("0".repeat(64)));
    let problems_head = ep::validate_log_document(&tampered_head, root, true);
    assert!(
        problems_head
            .iter()
            .any(|p| p.contains("head_sha256-mismatch")),
        "{problems_head:?}"
    );

    // 3. Recompute the whole chain after moving created_utc past observed_utc.
    let mut backfilled = doc.clone();
    set_record_field(
        &mut backfilled,
        0,
        "created_utc",
        J::str("2026-12-19T10:00:06Z"),
    );
    let rehashed = chain(
        records_clone(&backfilled)
            .iter()
            .map(strip_chain)
            .collect(),
    );
    let problems3 = ep::validate_log_document(&rehashed, root, true);
    assert!(
        problems3
            .iter()
            .any(|p| p.contains("prospective-outcome-not-after-prediction")),
        "{problems3:?}"
    );

    // 4. Relabel prospective as retrospective without a backfill source.
    let mut relabelled = doc.clone();
    set_record_field(&mut relabelled, 0, "mode", J::str("retrospective"));
    set_record_field(&mut relabelled, 0, "backfill_source", J::Null);
    let problems4 = ep::validate_log_document(&relabelled, root, true);
    assert!(
        problems4
            .iter()
            .any(|p| p.contains("retrospective-requires-nonempty-source")),
        "{problems4:?}"
    );

    // 5. Reorder records (outcome first) and rehash: order rule refuses.
    let original_records = records_clone(&doc);
    let reordered = chain(
        vec![
            strip_chain(&original_records[1]),
            strip_chain(&original_records[0]),
        ],
    );
    let problems5 = ep::validate_log_document(&reordered, root, true);
    assert!(
        problems5
            .iter()
            .any(|p| p.contains("outcome-before-prediction")),
        "{problems5:?}"
    );

    // 6. Appending after tampering refuses and leaves the tampered file.
    let bad_bytes = fs::read(&log).unwrap();
    let mut modified = doc.clone();
    set_record_field(&mut modified, 0, "rationale", J::str("rewritten"));
    ep::write_log_document(&log, &modified).expect("write modified");
    let mut p2 = prediction_fields("p2");
    p2.created_utc = "2026-12-19T10:01:00Z".to_string();
    let err = error_message(ep::append_prediction(&log, &p2, root));
    assert!(err.contains("existing-log-invalid"), "{err}");
    assert_ne!(fs::read(&log).unwrap(), bad_bytes);
}

#[test]
fn cli_workflow_write_check_and_refusals() {
    let tmp = TempDir::new("ep-cli");
    let root = tmp.path();
    fs::create_dir_all(root.join("evidence")).unwrap();
    let ev = root.join("evidence/out.txt");
    fs::write(&ev, "command output line\n").unwrap();

    let r = run_cli(
        &[
            "predict",
            "--log",
            "log.json",
            "--prediction-id",
            "cli-p1",
            "--target",
            "exp-cli",
            "--scope",
            "cli fixture",
            "--created-utc",
            "2026-12-19T10:00:00Z",
            "--expected-outcome",
            "close",
            "--expected-goal",
            "OK",
            "--probability",
            "0.75",
            "--rationale",
            "expected fixture close",
            "--author",
            "tester",
            "--model",
            "unit-test",
        ],
        root,
    );
    assert_eq!(r.code, 0, "{}", r.stderr);
    assert!(r.stdout.contains("appended prediction id=cli-p1"), "{}", r.stdout);

    let r_dup = run_cli(
        &[
            "predict",
            "--log",
            "log.json",
            "--prediction-id",
            "cli-p1",
            "--target",
            "exp-cli",
            "--scope",
            "cli fixture",
            "--created-utc",
            "2026-12-19T10:00:01Z",
            "--expected-outcome",
            "close",
            "--rationale",
            "duplicate",
            "--author",
            "tester",
            "--model",
            "unit-test",
        ],
        root,
    );
    assert_eq!(r_dup.code, 1);
    assert!(r_dup.stderr.contains("duplicate-prediction-id"), "{}", r_dup.stderr);

    let zero_digest = "0".repeat(64);
    let r_bad = run_cli(
        &[
            "outcome",
            "--log",
            "log.json",
            "--prediction-id",
            "cli-p1",
            "--observed-utc",
            "2026-12-19T10:00:05Z",
            "--actual-outcome",
            "close",
            "--actual-goal",
            "OK",
            "--evidence",
            "evidence/out.txt",
            "--evidence-sha256",
            &zero_digest,
        ],
        root,
    );
    assert_eq!(r_bad.code, 1);
    assert!(r_bad.stderr.contains("evidence-sha256-mismatch"), "{}", r_bad.stderr);

    let r_out = run_cli(
        &[
            "outcome",
            "--log",
            "log.json",
            "--prediction-id",
            "cli-p1",
            "--observed-utc",
            "2026-12-19T10:00:05Z",
            "--actual-outcome",
            "close",
            "--actual-goal",
            "OK",
            "--evidence",
            "evidence/out.txt",
        ],
        root,
    );
    assert_eq!(r_out.code, 0, "{}", r_out.stderr);
    assert!(
        r_out
            .stdout
            .contains("appended outcome prediction_id=cli-p1"),
        "{}",
        r_out.stdout
    );

    let r_val = run_cli(&["validate", "--log", "log.json"], root);
    assert_eq!(r_val.code, 0, "{}", r_val.stderr);
    assert!(
        r_val
            .stdout
            .contains("engine_prediction: OK records=2 predictions=1 outcomes=1"),
        "{}",
        r_val.stdout
    );

    let r_write = run_cli(&["report", "--log", "log.json", "--write"], root);
    assert_eq!(r_write.code, 0, "{}", r_write.stderr);
    assert!(r_write.stdout.contains("engine_prediction: wrote"), "{}", r_write.stdout);
    let report_json = root.join(ep::DEFAULT_JSON_REL);
    let report_md = root.join(ep::DEFAULT_MD_REL);
    assert!(report_json.is_file());
    assert!(report_md.is_file());
    let first_json = fs::read(&report_json).unwrap();
    let first_md = fs::read(&report_md).unwrap();
    let r_write2 = run_cli(&["score", "--log", "log.json", "--write"], root);
    assert_eq!(r_write2.code, 0, "{}", r_write2.stderr);
    assert_eq!(fs::read(&report_json).unwrap(), first_json);
    assert_eq!(fs::read(&report_md).unwrap(), first_md);
    let r_check = run_cli(&["report", "--log", "log.json", "--check"], root);
    assert_eq!(r_check.code, 0, "{}", r_check.stderr);
    assert!(r_check.stdout.contains("engine_prediction: OK"), "{}", r_check.stdout);
    assert!(r_check.stdout.contains("outcome_correct=1/1"), "{}", r_check.stdout);

    let md_text = fs::read_to_string(&report_md).unwrap();
    fs::write(&report_md, format!("{md_text}tamper\n")).unwrap();
    let r_bad_check = run_cli(&["report", "--log", "log.json", "--check"], root);
    assert_eq!(r_bad_check.code, 1);
    assert!(r_bad_check.stderr.contains("mismatch-md"), "{}", r_bad_check.stderr);

    fs::write(&ev, "changed bytes\n").unwrap();
    let r_bad_val = run_cli(&["validate", "--log", "log.json"], root);
    assert_eq!(r_bad_val.code, 1);
    assert!(r_bad_val.stderr.contains("evidence.sha256-mismatch"), "{}", r_bad_val.stderr);
}

#[test]
fn committed_log_and_reports_if_present() {
    let root = repo_root();
    let committed_log = root.join(ep::DEFAULT_LOG_REL);
    let committed_json = root.join(ep::DEFAULT_JSON_REL);
    let committed_md = root.join(ep::DEFAULT_MD_REL);
    if !committed_log.is_file() {
        eprintln!("skip: committed prediction log not present");
        return;
    }
    let doc = ep::validate_log_file(&committed_log, &root, true).expect("committed log valid");
    assert_eq!(j_str(&doc, &["task"]), ep::TASK);
    let report = ep::build_report(&doc, &committed_log, &root).expect("committed report");
    assert_eq!(j_str(&report, &["schema"]), ep::CALIBRATION_SCHEMA);
    assert_eq!(
        j_path(&report, &["primary_excludes_retrospective"]).as_bool(),
        Some(true)
    );
    if committed_json.is_file() {
        assert_eq!(
            fs::read_to_string(&committed_json).unwrap(),
            ep::pretty_json(&report)
        );
    }
    if committed_md.is_file() {
        assert_eq!(
            fs::read_to_string(&committed_md).unwrap(),
            ep::render_markdown(&report)
        );
    }
    for path in [&committed_log, &committed_json, &committed_md] {
        if path.is_file() {
            assert!((fs::metadata(path).unwrap().len() as usize) < ep::MAX_BLOB_BYTES);
        }
    }
}

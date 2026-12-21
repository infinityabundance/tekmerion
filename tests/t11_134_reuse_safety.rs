//! T11.134.1–.4/.7 acceptance tests: reused verdict labelling, fail-closed
//! gate refusal, checker/freeze/kernel binding fingerprints, identity
//! separation (rendering preferences never invalidate mathematical evidence)
//! and adversarial reuse-safety cases. Native Rust only; no Python invoked,
//! no network.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};

use tekmerion::tools::json::{self, Json};
use tekmerion::tools::measurement_util::PValue;
use tekmerion::tools::reuse_guard;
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
    stdout_bytes: Vec<u8>,
}

fn run(args: &[&str]) -> Output {
    let mut command = Command::new(bin());
    command.current_dir(repo_root()).args(args);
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

fn verify_cert(state: &Path, extra: &[&str]) -> Output {
    let mut args = vec![
        "verify",
        "tests/fixtures/native/add_comm_8.cert",
        "--state-dir",
        state.to_str().unwrap(),
        "--json",
        "--quiet",
    ];
    args.extend_from_slice(extra);
    run(&args)
}

fn verify_cert_in_repo(state: &Path, cert: &Path, repo: &Path, extra: &[&str]) -> Output {
    let mut args = vec![
        "verify",
        cert.to_str().unwrap(),
        "--repo",
        repo.to_str().unwrap(),
        "--state-dir",
        state.to_str().unwrap(),
        "--json",
        "--quiet",
    ];
    args.extend_from_slice(extra);
    run(&args)
}

fn copy_tree_file(src: &Path, dst: &Path) {
    if let Some(parent) = dst.parent() {
        fs::create_dir_all(parent).unwrap();
    }
    fs::copy(src, dst).unwrap();
}

fn write_json(path: &Path, value: &Json) {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).unwrap();
    }
    fs::write(path, format!("{}\n", json::encode(value))).unwrap();
}

#[test]
fn t11_134_reused_report_is_labelled_reused_everywhere_and_validates() {
    let state = temp_dir("label");
    let first = verify_cert(&state, &[]);
    assert_eq!(first.code, 0, "stderr: {}", first.stderr);
    let first_doc = parse_json(&first.stdout);
    validate_schema("schemas/tekmerion.completion-report.v1.json", &first_doc);
    validate_schema(
        "schemas/tekmerion.execution-reuse.v1.json",
        first_doc.get("execution_reuse").unwrap(),
    );
    let source_id = str_field(&first_doc, "run_id").unwrap().to_string();
    assert_eq!(str_field(&first_doc, "outcome_class"), Some("VERIFIED"));
    assert!(first_doc
        .get("reused_from")
        .map(Json::is_null)
        .unwrap_or(true));
    assert_eq!(
        str_field(first_doc.get("execution_reuse").unwrap(), "reused_from"),
        None
    );
    assert!(first_doc
        .get("execution_reuse")
        .unwrap()
        .get("reused_from")
        .map(Json::is_null)
        .unwrap_or(false));

    // Second equivalent request must be labelled REUSED, never plain VERIFIED.
    let second = verify_cert(&state, &["--explain"]);
    assert_eq!(second.code, 0, "stderr: {}", second.stderr);
    let second_doc = parse_json(&second.stdout);
    validate_schema("schemas/tekmerion.completion-report.v1.json", &second_doc);
    let reuse = second_doc.get("execution_reuse").expect("execution_reuse");
    validate_schema("schemas/tekmerion.execution-reuse.v1.json", reuse);
    assert_eq!(str_field(&second_doc, "verdict"), Some("verified"));
    assert_eq!(str_field(&second_doc, "outcome_class"), Some("REUSED"));
    assert_eq!(
        str_field(&second_doc, "reused_from"),
        Some(source_id.as_str())
    );
    assert_eq!(str_field(reuse, "decision"), Some("reused"));
    assert_eq!(str_field(reuse, "reused_from"), Some(source_id.as_str()));
    assert_eq!(str_field(reuse, "source_run_id"), Some(source_id.as_str()));
    let guarantees = second_doc.get("guarantees").unwrap();
    let independent = guarantees.get("independent_check").unwrap();
    assert_eq!(
        independent.get("performed").and_then(Json::as_bool),
        Some(false)
    );
    assert_eq!(
        independent
            .get("performed_this_run")
            .and_then(Json::as_bool),
        Some(false)
    );
    assert_eq!(
        independent.get("source_performed").and_then(Json::as_bool),
        Some(true)
    );
    assert_eq!(
        str_field(independent, "inherited_from"),
        Some(source_id.as_str())
    );
    assert_eq!(
        second_doc
            .get("evidence")
            .and_then(|e| e.get("reusable"))
            .and_then(Json::as_bool),
        Some(false)
    );
    let diagnostic = second_doc.get("diagnostic").expect("diagnostic");
    validate_schema("schemas/tekmerion.diagnostic.v1.json", diagnostic);
    assert_eq!(str_field(diagnostic, "outcome_class"), Some("REUSED"));
    assert_eq!(str_field(diagnostic, "code"), Some("TKM-O0011"));
    assert_eq!(
        str_field(diagnostic, "reused_from"),
        Some(source_id.as_str())
    );
    let explanation = second_doc.get("explanation").expect("explanation");
    assert_eq!(str_field(explanation, "outcome_class"), Some("REUSED"));
    assert_eq!(
        str_field(explanation, "reused_from"),
        Some(source_id.as_str())
    );
    let actions = second_doc
        .get("next_actions")
        .and_then(Json::as_array)
        .unwrap();
    assert!(actions
        .iter()
        .any(|item| str_field(item, "action") == Some("rerun_fresh")));

    // Durable meta/result/journal carry reused_from and validate.
    let run_id = str_field(&second_doc, "run_id").unwrap();
    let run_dir = state.join("runs").join(run_id);
    let meta = parse_json(&fs::read_to_string(run_dir.join("meta.json")).unwrap());
    assert_eq!(str_field(&meta, "reused_from"), Some(source_id.as_str()));
    let result = parse_json(&fs::read_to_string(run_dir.join("result.json")).unwrap());
    assert_eq!(str_field(&result, "outcome_class"), Some("REUSED"));
    assert_eq!(str_field(&result, "reused_from"), Some(source_id.as_str()));
    let journal = fs::read_to_string(run_dir.join("events.ndjson")).unwrap();
    let mut event_count = 0;
    for line in journal.lines().filter(|line| !line.trim().is_empty()) {
        let event = parse_json(line);
        validate_schema("schemas/tekmerion.execution-event.v1.json", &event);
        assert_eq!(str_field(&event, "reused_from"), Some(source_id.as_str()));
        event_count += 1;
    }
    assert_eq!(event_count, 4);

    // Human output labels reuse explicitly.
    let human = run(&[
        "verify",
        "tests/fixtures/native/add_comm_8.cert",
        "--state-dir",
        state.to_str().unwrap(),
        "--format",
        "human",
        "--quiet",
    ]);
    assert_eq!(human.code, 0, "stderr: {}", human.stderr);
    assert!(human.stdout.contains("outcome_class: REUSED"));
    assert!(human.stdout.contains(&format!("reused_from: {source_id}")));
    assert!(human.stdout.contains("no checker executed this run"));

    // NDJSON carries reused_from on every event and the completion report.
    let ndjson = run(&[
        "verify",
        "tests/fixtures/native/add_comm_8.cert",
        "--state-dir",
        state.to_str().unwrap(),
        "--ndjson",
        "--quiet",
    ]);
    assert_eq!(ndjson.code, 0, "stderr: {}", ndjson.stderr);
    let lines: Vec<Json> = ndjson
        .stdout
        .lines()
        .filter(|line| !line.trim().is_empty())
        .map(parse_json)
        .collect();
    assert!(lines.iter().any(|line| str_field(line, "schema")
        == Some("tekmerion.completion-report/1")
        && str_field(line, "outcome_class") == Some("REUSED")
        && str_field(line, "reused_from") == Some(source_id.as_str())));
    for event in lines
        .iter()
        .filter(|line| str_field(line, "schema") == Some("tekmerion.execution-event/1"))
    {
        assert_eq!(str_field(event, "reused_from"), Some(source_id.as_str()));
    }

    // Inspect / explain / status surface the reuse marker.
    let inspect = run(&[
        "runs",
        "inspect",
        "latest",
        "--state-dir",
        state.to_str().unwrap(),
        "--json",
    ]);
    assert_eq!(inspect.code, 0);
    let inspect_doc = parse_json(&inspect.stdout);
    assert_eq!(
        str_field(&inspect_doc, "reused_from"),
        Some(source_id.as_str())
    );
    assert_eq!(
        str_field(inspect_doc.get("meta").unwrap(), "reused_from"),
        Some(source_id.as_str())
    );
    assert_eq!(
        str_field(inspect_doc.get("result").unwrap(), "outcome_class"),
        Some("REUSED")
    );
    let explain = run(&[
        "runs",
        "explain",
        "latest",
        "--state-dir",
        state.to_str().unwrap(),
        "--json",
    ]);
    assert_eq!(explain.code, 0);
    let explain_doc = parse_json(&explain.stdout);
    validate_schema("schemas/tekmerion.run-explain.v1.json", &explain_doc);
    assert_eq!(str_field(&explain_doc, "outcome_class"), Some("REUSED"));
    assert_eq!(
        str_field(&explain_doc, "reused_from"),
        Some(source_id.as_str())
    );
    let status = run(&[
        "runs",
        "status",
        "latest",
        "--state-dir",
        state.to_str().unwrap(),
        "--json",
    ]);
    assert_eq!(status.code, 0);
    let status_doc = parse_json(&status.stdout);
    validate_schema("schemas/tekmerion.run-status.v1.json", &status_doc);
    assert_eq!(str_field(&status_doc, "outcome_class"), Some("REUSED"));
    assert_eq!(
        str_field(&status_doc, "reused_from"),
        Some(source_id.as_str())
    );
    let _ = fs::remove_dir_all(&state);
}

#[test]
fn t11_134_gate_boundaries_refuse_reused_evidence_fail_closed() {
    // Conservative detection: fresh passes, reused markers refuse, normal
    // prose mentioning field names does not false-positive.
    let fresh = Json::object([
        ("verdict", Json::Str("verified".to_string())),
        ("outcome_class", Json::Str("VERIFIED".to_string())),
        ("reused_from", Json::Null),
    ]);
    assert!(reuse_guard::refuse_json("test", &fresh).is_ok());
    assert!(reuse_guard::refuse_text("test", "outcome_class: VERIFIED\nreused_from: null").is_ok());
    assert!(reuse_guard::refuse_text("test", "This explains reused_from only.").is_ok());
    assert!(reuse_guard::refuse_text("test", "outcome_class: REUSED").is_err());
    assert!(reuse_guard::refuse_text("test", "reused_from: run-1").is_err());
    assert!(reuse_guard::refuse_json(
        "test",
        &Json::object([("reused_from", Json::Str("run-1".to_string()))])
    )
    .is_err());
    assert!(reuse_guard::refuse_json(
        "test",
        &Json::object([(
            "execution_reuse",
            Json::object([("reused", Json::Bool(true))])
        )])
    )
    .is_err());

    // Admission: claim_assessment checked verdict / role.
    let dir = temp_dir("gate-claim");
    let target = Json::object([
        ("kind", Json::Str("theorem".to_string())),
        ("name", Json::Str("TEST_THM".to_string())),
        ("task", Json::Str("test.TEST_THM".to_string())),
    ]);
    let fresh_text = format!(
        "CheckedVerdict theorem=TEST_THM conclusion_sha256={} answer_sha256={} object_sha256={} hyp=0 frees=0 mask=[1, 2, 3] source=test.TEST_THM\n",
        "0".repeat(64),
        "1".repeat(64),
        "2".repeat(64)
    );
    let reused_text = format!("{fresh_text}outcome_class: REUSED\nreused_from: run-123\n");
    let fresh_path = dir.join("fresh.txt");
    fs::write(&fresh_path, &fresh_text).unwrap();
    let fresh_role = Json::object([
        ("role", Json::Str("verdict".to_string())),
        ("kind", Json::Str("checked_verdict".to_string())),
        ("path", Json::Str(fresh_path.to_string_lossy().into_owned())),
        ("sha256", Json::Str(sha256::hex(fresh_text.as_bytes()))),
        ("target", Json::Str("TEST_THM".to_string())),
        ("transition", Json::Str("checked".to_string())),
    ]);
    let fresh_result =
        tekmerion::tools::claim_assessment::validate_required_role(&fresh_role, &target, &dir);
    assert_eq!(
        fresh_result.state, "validated",
        "detail: {}",
        fresh_result.detail
    );
    let reused_path = dir.join("reused.txt");
    fs::write(&reused_path, &reused_text).unwrap();
    let reused_role = Json::object([
        ("role", Json::Str("verdict".to_string())),
        ("kind", Json::Str("checked_verdict".to_string())),
        (
            "path",
            Json::Str(reused_path.to_string_lossy().into_owned()),
        ),
        ("sha256", Json::Str(sha256::hex(reused_text.as_bytes()))),
        ("target", Json::Str("TEST_THM".to_string())),
        ("transition", Json::Str("checked".to_string())),
    ]);
    let reused_result =
        tekmerion::tools::claim_assessment::validate_required_role(&reused_role, &target, &dir);
    assert_eq!(reused_result.state, "invalid");
    assert!(reused_result.detail.contains("reused-evidence-refused"));

    // Admission: evidence_adjudication event entry.
    let fresh_adj = tekmerion::tools::evidence_adjudication::adjudication_event_entry(
        "rel",
        &fresh_text,
        "test.TEST_THM",
        &"1".repeat(64),
        &"0".repeat(64),
        &"2".repeat(64),
        &"3".repeat(64),
        &"4".repeat(64),
    );
    assert!(!fresh_adj
        .1
        .iter()
        .any(|problem| problem.contains("reused-evidence-refused")));
    let reused_adj = tekmerion::tools::evidence_adjudication::adjudication_event_entry(
        "rel",
        &reused_text,
        "test.TEST_THM",
        &"1".repeat(64),
        &"0".repeat(64),
        &"2".repeat(64),
        &"3".repeat(64),
        &"4".repeat(64),
    );
    assert!(reused_adj
        .1
        .iter()
        .any(|problem| problem.contains("reused-evidence-refused")));

    // Admission: evidence_dimensions CSV reader.
    let fresh_csv = dir.join("fresh.csv");
    fs::write(&fresh_csv, "task,verdict\nt,verified\n").unwrap();
    assert!(tekmerion::tools::evidence_dimensions::read_csv_rows(&fresh_csv).is_ok());
    let reused_csv = dir.join("reused.csv");
    fs::write(&reused_csv, "task,verdict\nt,\"outcome_class: REUSED\"\n").unwrap();
    let csv_error = tekmerion::tools::evidence_dimensions::read_csv_rows(&reused_csv)
        .expect_err("reused csv must be refused");
    assert!(csv_error.contains("reused-evidence-refused"));

    // Admission: re_adjudicate verdict parsing refuses reused transcripts.
    let fresh_verdict = "===VERDICT=== status=checked theorem=T object_sha256=00\n";
    assert!(tekmerion::tools::re_adjudicate::parse_verdict_line(fresh_verdict).is_some());
    let reused_verdict = format!("{fresh_verdict}outcome_class: REUSED\n");
    assert!(tekmerion::tools::re_adjudicate::parse_verdict_line(&reused_verdict).is_none());

    // Sealed captures: sealed_bench kernel verdicts.
    let fresh_kv = dir.join("fresh-kv.json");
    write_json(
        &fresh_kv,
        &Json::object([("t", Json::Str("checked".to_string()))]),
    );
    assert!(tekmerion::tools::sealed_bench::load_kernel_verdicts(&fresh_kv).is_ok());
    let reused_kv = dir.join("reused-kv.json");
    write_json(
        &reused_kv,
        &Json::object([
            ("t", Json::Str("checked".to_string())),
            ("reused_from", Json::Str("run-1".to_string())),
        ]),
    );
    let kv_err = tekmerion::tools::sealed_bench::load_kernel_verdicts(&reused_kv)
        .expect_err("reused kernel verdicts must be refused");
    assert!(kv_err.message.contains("reused-evidence-refused"));

    // Sealed captures: capture binding manifest/transcript.
    let fresh_manifest = dir.join("fresh-manifest.json");
    write_json(
        &fresh_manifest,
        &Json::object([(
            "tasks",
            Json::Arr(vec![Json::object([
                ("task", Json::Str("t".to_string())),
                ("object_sha256", Json::Str("a".repeat(64))),
                ("statement_sha256", Json::Str("b".repeat(64))),
                ("object_path", Json::Str("obj".to_string())),
            ])]),
        )]),
    );
    assert!(tekmerion::tools::sealed_capture_binding::lookup(
        "t",
        fresh_manifest.to_str().unwrap(),
        None
    )
    .is_ok());
    let reused_manifest = dir.join("reused-manifest.json");
    write_json(
        &reused_manifest,
        &Json::object([
            (
                "tasks",
                Json::Arr(vec![Json::object([
                    ("task", Json::Str("t".to_string())),
                    ("object_sha256", Json::Str("a".repeat(64))),
                    ("statement_sha256", Json::Str("b".repeat(64))),
                ])]),
            ),
            ("reused_from", Json::Str("run-1".to_string())),
        ]),
    );
    let lookup_err = tekmerion::tools::sealed_capture_binding::lookup(
        "t",
        reused_manifest.to_str().unwrap(),
        None,
    )
    .expect_err("reused manifest must be refused");
    assert!(lookup_err.1.contains("reused-evidence-refused"));
    let fresh_transcript = dir.join("fresh-transcript.txt");
    fs::write(&fresh_transcript, "===EXPECTED=== aaaa\n").unwrap();
    let fresh_extract =
        tekmerion::tools::sealed_capture_binding::extract(fresh_transcript.to_str().unwrap());
    assert!(fresh_extract.is_err());
    assert!(!fresh_extract
        .unwrap_err()
        .1
        .contains("reused-evidence-refused"));
    let reused_transcript = dir.join("reused-transcript.txt");
    fs::write(
        &reused_transcript,
        "===EXPECTED=== aaaa\nreused_from: run-1\n",
    )
    .unwrap();
    let extract_err =
        tekmerion::tools::sealed_capture_binding::extract(reused_transcript.to_str().unwrap())
            .expect_err("reused transcript must be refused");
    assert!(extract_err.1.contains("reused-evidence-refused"));

    // Sealed captures: sealed_report population3 plan reader.
    let report_root = temp_dir("gate-report");
    let plan_path = report_root.join("research/sealed/population3-plan.json");
    write_json(&plan_path, &Json::object(Vec::<(String, Json)>::new()));
    assert!(tekmerion::tools::sealed_report::load_population3_plan(&report_root).is_ok());
    write_json(
        &plan_path,
        &Json::object([("reused_from", Json::Str("run-1".to_string()))]),
    );
    let plan_err = tekmerion::tools::sealed_report::load_population3_plan(&report_root)
        .expect_err("reused plan must be refused");
    assert!(plan_err.contains("reused-evidence-refused"));

    // Sealed captures / reserve: spend gate preregistration budget.
    let fresh_prereg = dir.join("fresh-prereg.json");
    write_json(
        &fresh_prereg,
        &Json::object([("targets", Json::Arr(Vec::new()))]),
    );
    let fresh_budget =
        tekmerion::tools::sealed_spend_gate::check_preregistration_attempt_budget(&fresh_prereg);
    let fresh_problems: Vec<String> = fresh_budget
        .get("problems")
        .and_then(PValue::as_arr)
        .map(|items| {
            items
                .iter()
                .filter_map(|v| v.as_str().map(str::to_string))
                .collect()
        })
        .unwrap_or_default();
    assert!(!fresh_problems
        .iter()
        .any(|p| p.contains("reused-evidence-refused")));
    let reused_prereg = dir.join("reused-prereg.json");
    write_json(
        &reused_prereg,
        &Json::object([
            ("targets", Json::Arr(Vec::new())),
            ("reused_from", Json::Str("run-1".to_string())),
        ]),
    );
    let reused_budget =
        tekmerion::tools::sealed_spend_gate::check_preregistration_attempt_budget(&reused_prereg);
    let reused_problems: Vec<String> = reused_budget
        .get("problems")
        .and_then(PValue::as_arr)
        .map(|items| {
            items
                .iter()
                .filter_map(|v| v.as_str().map(str::to_string))
                .collect()
        })
        .unwrap_or_default();
    assert!(reused_problems
        .iter()
        .any(|p| p.contains("reused-evidence-refused")));

    // Reserve: reserve_scope witness documents and candidates.
    let fresh_witness_doc = dir.join("fresh-witnesses.json");
    write_json(
        &fresh_witness_doc,
        &Json::object([
            (
                "schema",
                Json::Str("tekmerion.reserve-shape-witnesses/v1".to_string()),
            ),
            ("classes", Json::object(Vec::<(String, Json)>::new())),
        ]),
    );
    assert!(
        tekmerion::tools::reserve_scope::load_witnesses(&dir, Some(&fresh_witness_doc)).is_ok()
    );
    let reused_witness_doc = dir.join("reused-witnesses.json");
    write_json(
        &reused_witness_doc,
        &Json::object([
            (
                "schema",
                Json::Str("tekmerion.reserve-shape-witnesses/v1".to_string()),
            ),
            ("classes", Json::object(Vec::<(String, Json)>::new())),
            ("reused_from", Json::Str("run-1".to_string())),
        ]),
    );
    let witness_err =
        tekmerion::tools::reserve_scope::load_witnesses(&dir, Some(&reused_witness_doc))
            .expect_err("reused witness document must be refused");
    assert!(witness_err.contains("reused-evidence-refused"));
    let reused_pv = PValue::obj(vec![("reused_from", PValue::str("run-1"))]);
    let (ok, reason) = tekmerion::tools::reserve_scope::validate_witness(&reused_pv, &dir);
    assert!(!ok);
    assert!(reason.contains("reused-evidence-refused"));
    let (fresh_ok, fresh_reason) = tekmerion::tools::reserve_scope::validate_witness(
        &PValue::obj(vec![("task", PValue::str("t"))]),
        &dir,
    );
    assert!(!fresh_ok);
    assert!(!fresh_reason.contains("reused-evidence-refused"));

    // Reserve: reserve_populations JSON reader.
    let fresh_reserve = dir.join("fresh-reserve.json");
    write_json(
        &fresh_reserve,
        &Json::object([(
            "schema",
            Json::Str("tekmerion.reserve-populations/v1".to_string()),
        )]),
    );
    let fresh_reserve_result =
        tekmerion::tools::reserve_populations::load_reserve(&dir, Some(&fresh_reserve));
    if let Err(error) = fresh_reserve_result {
        assert!(!format!("{error}").contains("reused-evidence-refused"));
    }
    let reused_reserve = dir.join("reused-reserve.json");
    write_json(
        &reused_reserve,
        &Json::object([
            (
                "schema",
                Json::Str("tekmerion.reserve-populations/v1".to_string()),
            ),
            ("reused_from", Json::Str("run-1".to_string())),
        ]),
    );
    let reserve_err =
        tekmerion::tools::reserve_populations::load_reserve(&dir, Some(&reused_reserve))
            .expect_err("reused reserve snapshot must be refused");
    assert!(format!("{reserve_err}").contains("reused-evidence-refused"));

    // Official census: emission_census audit + observation hints.
    let fresh_audit = dir.join("fresh-audit.json");
    write_json(
        &fresh_audit,
        &Json::object([("tasks", Json::Arr(Vec::new()))]),
    );
    assert!(tekmerion::tools::emission_census::load_audit_answers(&fresh_audit).is_ok());
    let reused_audit = dir.join("reused-audit.json");
    write_json(
        &reused_audit,
        &Json::object([
            ("tasks", Json::Arr(Vec::new())),
            ("reused_from", Json::Str("run-1".to_string())),
        ]),
    );
    let audit_err = tekmerion::tools::emission_census::load_audit_answers(&reused_audit)
        .expect_err("reused audit must be refused");
    assert!(audit_err.contains("reused-evidence-refused"));
    let obs_root = temp_dir("gate-obs");
    let fresh_obs = obs_root.join("fresh");
    write_json(
        &fresh_obs.join("obs1").join("observation.json"),
        &Json::object([
            ("task", Json::Str("t".to_string())),
            (
                "observation",
                Json::object([("answer_sha256", Json::Str("a".repeat(64)))]),
            ),
        ]),
    );
    assert!(
        tekmerion::tools::emission_census::load_observation_hints(&fresh_obs)
            .map(|hints| hints.len() == 1)
            .unwrap_or(false)
    );
    let reused_obs = obs_root.join("reused");
    write_json(
        &reused_obs.join("obs1").join("observation.json"),
        &Json::object([
            ("task", Json::Str("t".to_string())),
            (
                "observation",
                Json::object([("answer_sha256", Json::Str("a".repeat(64)))]),
            ),
            ("reused_from", Json::Str("run-1".to_string())),
        ]),
    );
    let obs_err = tekmerion::tools::emission_census::load_observation_hints(&reused_obs)
        .expect_err("reused observation must be refused");
    assert!(obs_err.contains("reused-evidence-refused"));

    // Official census: sealed_refusal_census manifest ingestion.
    let reused_manifest_census = dir.join("reused-census.json");
    write_json(
        &reused_manifest_census,
        &Json::object([
            ("protocol", Json::Str("tekmerion-sealed".to_string())),
            (
                "tasks",
                Json::Arr(vec![Json::object([
                    ("task", Json::Str("t".to_string())),
                    ("arch", Json::Str("arm".to_string())),
                    ("object_path", Json::Str("o".to_string())),
                    ("object_sha256", Json::Str("a".repeat(64))),
                    ("statement_path", Json::Str("s".to_string())),
                    ("statement_sha256", Json::Str("b".repeat(64))),
                ])]),
            ),
            ("reused_from", Json::Str("run-1".to_string())),
        ]),
    );
    let census_code = tekmerion::tools::sealed_refusal_census::run_cli(&[
        "--manifest".to_string(),
        reused_manifest_census.to_string_lossy().into_owned(),
        "--out-json".to_string(),
        dir.join("census.json").to_string_lossy().into_owned(),
        "--out-md".to_string(),
        dir.join("census.md").to_string_lossy().into_owned(),
    ]);
    assert_eq!(census_code, 2);

    // Census / sealed status: self_containment_status strict report.
    let status_root = temp_dir("gate-status");
    let status_path = status_root.join("research/axis-a/self-containment-admission-status.json");
    write_json(
        &status_path,
        &Json::object([
            (
                "schema",
                Json::Str("tekmerion.self-containment-admission-status.v1".to_string()),
            ),
            ("rows", Json::Arr(Vec::new())),
        ]),
    );
    let fresh_status =
        tekmerion::tools::self_containment_status::strict_gate_problem("t", &status_root);
    assert!(!fresh_status.contains("reused-evidence-refused"));
    write_json(
        &status_path,
        &Json::object([
            (
                "schema",
                Json::Str("tekmerion.self-containment-admission-status.v1".to_string()),
            ),
            ("rows", Json::Arr(Vec::new())),
            ("reused_from", Json::Str("run-1".to_string())),
        ]),
    );
    let reused_status =
        tekmerion::tools::self_containment_status::strict_gate_problem("t", &status_root);
    assert!(reused_status.contains("reused-evidence-refused"));

    // Sealed replay: observation ingestion.
    let (fresh_problems, _) = tekmerion::tools::self_containment_replay::verify_observation(
        &tekmerion::tools::self_containment_replay::ReplayPaths::from_root(&status_root),
        "task.T",
        &PValue::obj(vec![("schema", PValue::str("bound-observation/v1"))]),
        "",
        "",
        "",
        "",
    );
    assert!(!fresh_problems
        .iter()
        .any(|problem| problem.contains("reused-evidence-refused")));
    let (reused_problems, _) = tekmerion::tools::self_containment_replay::verify_observation(
        &tekmerion::tools::self_containment_replay::ReplayPaths::from_root(&status_root),
        "task.T",
        &reused_pv,
        "",
        "",
        "",
        "",
    );
    assert!(reused_problems
        .iter()
        .any(|problem| problem.contains("reused-evidence-refused")));

    let _ = fs::remove_dir_all(&dir);
    let _ = fs::remove_dir_all(&report_root);
    let _ = fs::remove_dir_all(&obs_root);
    let _ = fs::remove_dir_all(&status_root);
}

#[test]
fn t11_134_fingerprint_binds_checker_freeze_and_kernel_identity() {
    let state = temp_dir("bindings");
    let first = verify_cert(&state, &[]);
    assert_eq!(first.code, 0, "stderr: {}", first.stderr);
    let first_doc = parse_json(&first.stdout);
    let run_id = str_field(&first_doc, "run_id").unwrap();
    let journal =
        fs::read_to_string(state.join("runs").join(run_id).join("events.ndjson")).unwrap();
    let started = journal
        .lines()
        .filter(|line| !line.trim().is_empty())
        .map(parse_json)
        .find(|event| str_field(event, "event") == Some("run.started"))
        .expect("run.started");
    let spec = started
        .get("metrics")
        .and_then(|m| m.get("spec"))
        .expect("spec");
    let semantics = spec.get("semantics").expect("semantics");
    let policy = spec.get("policy").expect("policy");
    assert_eq!(
        semantics.get("reuse_eligible").and_then(Json::as_bool),
        Some(true)
    );

    // Checker binary sha256 is the actual executable bytes.
    let bin_bytes = fs::read(bin()).expect("read checker binary");
    let expected_bin_sha = sha256::hex(&bin_bytes);
    assert_eq!(
        str_field(semantics, "checker_binary_sha256"),
        Some(expected_bin_sha.as_str())
    );
    assert_eq!(
        str_field(policy, "checker_binary_sha256"),
        Some(expected_bin_sha.as_str())
    );

    // Image freeze digest bindings match the committed sealed-clean manifests.
    let arm_manifest = parse_json(
        &fs::read_to_string(repo_root().join("research/sealed/sealed-clean/manifest.arm.json"))
            .unwrap(),
    );
    let x86_manifest = parse_json(
        &fs::read_to_string(repo_root().join("research/sealed/sealed-clean/manifest.x86.json"))
            .unwrap(),
    );
    let arm = str_field(&arm_manifest, "freeze_digest")
        .unwrap()
        .to_string();
    let x86 = str_field(&x86_manifest, "freeze_digest")
        .unwrap()
        .to_string();
    let combined = sha256::hex(format!("arm:{arm}\nx86:{x86}\n").as_bytes());
    let freeze = semantics.get("image_freeze_digest").unwrap();
    assert_eq!(str_field(freeze, "arm"), Some(arm.as_str()));
    assert_eq!(str_field(freeze, "x86"), Some(x86.as_str()));
    assert_eq!(str_field(freeze, "combined"), Some(combined.as_str()));
    assert_eq!(
        str_field(policy, "image_freeze_digest_combined"),
        Some(combined.as_str())
    );

    // Kernel-state fingerprint is the canonical {hol, kernel_library,
    // manifest_sha256} subset of research/sealed/frozen.json.
    let frozen =
        parse_json(&fs::read_to_string(repo_root().join("research/sealed/frozen.json")).unwrap());
    let canonical = Json::object([
        ("hol", frozen.get("hol").cloned().unwrap()),
        (
            "kernel_library",
            frozen.get("kernel_library").cloned().unwrap(),
        ),
        (
            "manifest_sha256",
            frozen.get("manifest_sha256").cloned().unwrap(),
        ),
    ]);
    let expected_kernel = sha256::hex(json::encode(&canonical).as_bytes());
    let kernel = semantics.get("kernel_state_fingerprint").unwrap();
    assert_eq!(str_field(kernel, "digest"), Some(expected_kernel.as_str()));
    assert_eq!(
        str_field(kernel, "source_path"),
        Some("research/sealed/frozen.json")
    );
    assert_eq!(
        str_field(policy, "kernel_state_fingerprint_digest"),
        Some(expected_kernel.as_str())
    );
    let _ = fs::remove_dir_all(&state);
}

#[test]
fn t11_134_missing_or_changed_identity_disables_or_invalidates_reuse() {
    // Missing freeze/kernel identity in a temp repo disables reuse fail-closed.
    let missing_repo = temp_dir("missing-repo");
    let missing_state = temp_dir("missing-state");
    let cert = missing_repo.join("c.cert");
    copy_tree_file(
        &repo_root().join("tests/fixtures/native/add_comm_8.cert"),
        &cert,
    );
    let first = verify_cert_in_repo(&missing_state, &cert, &missing_repo, &[]);
    assert_eq!(first.code, 0, "stderr: {}", first.stderr);
    let second = verify_cert_in_repo(&missing_state, &cert, &missing_repo, &[]);
    assert_eq!(second.code, 0, "stderr: {}", second.stderr);
    for output in [&first, &second] {
        let doc = parse_json(&output.stdout);
        assert_eq!(str_field(&doc, "outcome_class"), Some("VERIFIED"));
        let reuse = doc.get("execution_reuse").unwrap();
        assert_eq!(str_field(reuse, "decision"), Some("recomputed"));
        let reasons = json::encode(reuse.get("reasons").unwrap());
        assert!(reasons.contains("reuse disabled fail-closed"), "{reasons}");
        assert!(reasons.contains("image freeze identity unavailable"));
        assert!(reasons.contains("kernel state identity unavailable"));
        assert!(doc.get("reused_from").map(Json::is_null).unwrap_or(true));
    }
    let first_doc = parse_json(&first.stdout);
    let first_id = str_field(&first_doc, "run_id").unwrap();
    let meta = parse_json(
        &fs::read_to_string(missing_state.join("runs").join(first_id).join("meta.json")).unwrap(),
    );
    let semantics = meta
        .get("spec")
        .and_then(|s| s.get("semantics"))
        .expect("spec semantics");
    assert_eq!(
        semantics.get("reuse_eligible").and_then(Json::as_bool),
        Some(false)
    );
    assert_eq!(
        semantics
            .get("image_freeze_digest")
            .and_then(|f| f.get("available"))
            .and_then(Json::as_bool),
        Some(false)
    );
    assert_eq!(
        semantics
            .get("kernel_state_fingerprint")
            .and_then(|f| f.get("available"))
            .and_then(Json::as_bool),
        Some(false)
    );

    // Complete identity in a temp repo: reuse works, then modifying the
    // freeze digest or kernel state invalidates reuse.
    let repo = temp_dir("bound-repo");
    let state = temp_dir("bound-state");
    let cert = repo.join("c.cert");
    copy_tree_file(
        &repo_root().join("tests/fixtures/native/add_comm_8.cert"),
        &cert,
    );
    copy_tree_file(
        &repo_root().join("research/sealed/sealed-clean/manifest.arm.json"),
        &repo.join("research/sealed/sealed-clean/manifest.arm.json"),
    );
    copy_tree_file(
        &repo_root().join("research/sealed/sealed-clean/manifest.x86.json"),
        &repo.join("research/sealed/sealed-clean/manifest.x86.json"),
    );
    copy_tree_file(
        &repo_root().join("research/sealed/frozen.json"),
        &repo.join("research/sealed/frozen.json"),
    );
    let fresh = verify_cert_in_repo(&state, &cert, &repo, &[]);
    assert_eq!(fresh.code, 0, "stderr: {}", fresh.stderr);
    let fresh_doc = parse_json(&fresh.stdout);
    let source_id = str_field(&fresh_doc, "run_id").unwrap().to_string();
    let reused = verify_cert_in_repo(&state, &cert, &repo, &[]);
    assert_eq!(reused.code, 0, "stderr: {}", reused.stderr);
    let reused_doc = parse_json(&reused.stdout);
    assert_eq!(str_field(&reused_doc, "outcome_class"), Some("REUSED"));
    assert_eq!(
        str_field(&reused_doc, "reused_from"),
        Some(source_id.as_str())
    );

    // Modify the arm freeze digest -> recompute with a semantics difference.
    let arm_path = repo.join("research/sealed/sealed-clean/manifest.arm.json");
    let arm_text = fs::read_to_string(&arm_path).unwrap();
    let arm_doc = parse_json(&arm_text);
    let old_arm = str_field(&arm_doc, "freeze_digest").unwrap().to_string();
    let new_freeze = "f".repeat(64);
    fs::write(&arm_path, arm_text.replace(&old_arm, &new_freeze)).unwrap();
    let after_freeze = verify_cert_in_repo(&state, &cert, &repo, &[]);
    assert_eq!(after_freeze.code, 0, "stderr: {}", after_freeze.stderr);
    let freeze_doc = parse_json(&after_freeze.stdout);
    assert_eq!(str_field(&freeze_doc, "outcome_class"), Some("VERIFIED"));
    let freeze_reuse = freeze_doc.get("execution_reuse").unwrap();
    assert_eq!(str_field(freeze_reuse, "decision"), Some("recomputed"));
    let diff_components: Vec<String> = freeze_reuse
        .get("differences")
        .and_then(Json::as_array)
        .map(|items| {
            items
                .iter()
                .filter_map(|item| str_field(item, "component").map(str::to_string))
                .collect()
        })
        .unwrap_or_default();
    assert!(diff_components.iter().any(|c| c == "semantics"));
    let freeze_source_id = str_field(&freeze_doc, "run_id").unwrap().to_string();

    // Modify kernel state (frozen.json hol) -> recompute again.
    let frozen_path = repo.join("research/sealed/frozen.json");
    let mut frozen = parse_json(&fs::read_to_string(&frozen_path).unwrap());
    if let Some(Json::Obj(hol)) = frozen.get_mut("hol") {
        hol.insert("reuse_test_modified".to_string(), Json::Bool(true));
    } else {
        panic!("frozen.json hol missing");
    }
    write_json(&frozen_path, &frozen);
    let after_kernel = verify_cert_in_repo(&state, &cert, &repo, &[]);
    assert_eq!(after_kernel.code, 0, "stderr: {}", after_kernel.stderr);
    let kernel_doc = parse_json(&after_kernel.stdout);
    assert_eq!(str_field(&kernel_doc, "outcome_class"), Some("VERIFIED"));
    let kernel_reuse = kernel_doc.get("execution_reuse").unwrap();
    assert_eq!(str_field(kernel_reuse, "decision"), Some("recomputed"));
    assert!(json::encode(kernel_reuse.get("differences").unwrap()).contains("semantics"));
    let _ = freeze_source_id;

    // A changed recorded checker identity also invalidates reuse: tamper the
    // meta spec checker sha of a fresh run and observe recomputation.
    let tamper_state = temp_dir("tamper-checker");
    let tamper_first = verify_cert(&tamper_state, &[]);
    assert_eq!(tamper_first.code, 0);
    let tamper_doc = parse_json(&tamper_first.stdout);
    let tamper_id = str_field(&tamper_doc, "run_id").unwrap();
    let meta_path = tamper_state.join("runs").join(tamper_id).join("meta.json");
    let mut meta = parse_json(&fs::read_to_string(&meta_path).unwrap());
    if let Some(semantics) = meta
        .get_mut("spec")
        .and_then(|spec| spec.get_mut("semantics"))
        .and_then(Json::as_obj_mut)
    {
        semantics.insert(
            "checker_binary_sha256".to_string(),
            Json::Str("0".repeat(64)),
        );
    } else {
        panic!("meta spec semantics missing");
    }
    write_json(&meta_path, &meta);
    let tamper_second = verify_cert(&tamper_state, &[]);
    assert_eq!(tamper_second.code, 0, "stderr: {}", tamper_second.stderr);
    let tamper_second_doc = parse_json(&tamper_second.stdout);
    let tamper_reuse = tamper_second_doc.get("execution_reuse").unwrap();
    assert_eq!(str_field(tamper_reuse, "decision"), Some("recomputed"));
    assert!(json::encode(tamper_reuse.get("differences").unwrap()).contains("semantics"));

    let _ = fs::remove_dir_all(&missing_repo);
    let _ = fs::remove_dir_all(&missing_state);
    let _ = fs::remove_dir_all(&repo);
    let _ = fs::remove_dir_all(&state);
    let _ = fs::remove_dir_all(&tamper_state);
}

#[test]
fn t11_134_rendering_preferences_do_not_invalidate_but_semantics_do() {
    let state = temp_dir("render");
    let first = verify_cert(&state, &[]);
    assert_eq!(first.code, 0, "stderr: {}", first.stderr);
    let first_doc = parse_json(&first.stdout);
    let source_id = str_field(&first_doc, "run_id").unwrap().to_string();

    let json_flag_sets: Vec<Vec<&str>> = vec![
        vec!["--presentation", "compact"],
        vec!["--presentation", "detailed"],
        vec!["--format", "json"],
        vec!["--color", "never"],
        vec!["--ascii"],
        vec!["--reduced-motion"],
        vec!["--verbose"],
        vec!["--quiet"],
        vec!["--summary"],
        vec!["--fields", "verdict,outcome_class,reused_from"],
        vec!["--max-output-bytes", "200000"],
        vec!["--artifact-ref"],
        vec!["--explain"],
    ];
    for flags in json_flag_sets {
        let output = verify_cert(&state, &flags);
        assert_eq!(output.code, 0, "flags {flags:?} stderr: {}", output.stderr);
        let doc = parse_json(&output.stdout);
        if flags == vec!["--fields", "verdict,outcome_class,reused_from"] {
            assert_eq!(str_field(&doc, "outcome_class"), Some("REUSED"));
            assert_eq!(str_field(&doc, "reused_from"), Some(source_id.as_str()));
        } else {
            let reuse = doc.get("execution_reuse").unwrap_or_else(|| {
                panic!("flags {flags:?} missing execution_reuse: {}", output.stdout)
            });
            assert_eq!(
                str_field(reuse, "decision"),
                Some("reused"),
                "flags {flags:?}"
            );
            assert_eq!(
                str_field(reuse, "source_run_id"),
                Some(source_id.as_str()),
                "flags {flags:?}"
            );
            if flags.as_slice() != ["--summary"] {
                assert_eq!(str_field(&doc, "outcome_class"), Some("REUSED"));
                assert_eq!(str_field(&doc, "reused_from"), Some(source_id.as_str()));
            } else {
                assert_eq!(str_field(&doc, "outcome_class"), Some("REUSED"));
            }
        }
    }
    // Human rendering preferences also keep reuse and show the label.
    for flags in [
        vec!["--format", "human", "--color", "never"],
        vec!["--format", "human", "--ascii"],
        vec!["--format", "human", "--reduced-motion"],
        vec!["--format", "human", "--verbose"],
        vec!["--format", "human", "--presentation", "detailed"],
    ] {
        let mut args = vec![
            "verify",
            "tests/fixtures/native/add_comm_8.cert",
            "--state-dir",
            state.to_str().unwrap(),
            "--quiet",
        ];
        args.extend_from_slice(&flags);
        let output = run(&args);
        assert_eq!(output.code, 0, "flags {flags:?} stderr: {}", output.stderr);
        assert!(
            output.stdout.contains("outcome_class: REUSED"),
            "flags {flags:?}: {}",
            output.stdout
        );
        assert!(
            output.stdout.contains(&format!("reused_from: {source_id}")),
            "flags {flags:?}"
        );
    }

    // Changed resource budget still forces recomputation (existing contract).
    let timeout = verify_cert(&state, &["--timeout", "5000"]);
    assert_eq!(timeout.code, 0, "stderr: {}", timeout.stderr);
    let timeout_doc = parse_json(&timeout.stdout);
    let timeout_reuse = timeout_doc.get("execution_reuse").unwrap();
    assert_eq!(str_field(timeout_reuse, "decision"), Some("recomputed"));
    assert!(json::encode(timeout_reuse.get("differences").unwrap()).contains("timeout_ms"));

    // Changed input forces recomputation.
    let input_dir = temp_dir("input");
    let cert = input_dir.join("target.cert");
    copy_tree_file(
        &repo_root().join("tests/fixtures/native/add_comm_8.cert"),
        &cert,
    );
    let input_state = temp_dir("input-state");
    let first_input = run(&[
        "verify",
        cert.to_str().unwrap(),
        "--state-dir",
        input_state.to_str().unwrap(),
        "--json",
        "--quiet",
    ]);
    assert_eq!(first_input.code, 0, "stderr: {}", first_input.stderr);
    let mut bytes = fs::read(&cert).unwrap();
    bytes.push(b'\n');
    fs::write(&cert, &bytes).unwrap();
    let second_input = run(&[
        "verify",
        cert.to_str().unwrap(),
        "--state-dir",
        input_state.to_str().unwrap(),
        "--json",
        "--quiet",
    ]);
    let second_input_doc = parse_json(&second_input.stdout);
    let input_reuse = second_input_doc.get("execution_reuse").unwrap();
    assert_eq!(str_field(input_reuse, "decision"), Some("recomputed"));
    assert!(json::encode(input_reuse.get("differences").unwrap()).contains("input_digest"));

    // A failed/inconclusive run is never reused.
    let failed_state = temp_dir("failed");
    let bad_cert = failed_state.join("bad.cert");
    fs::write(&bad_cert, b"tekmerion-native-cert v1\ntheorem 0\n").unwrap();
    for _ in 0..2 {
        let output = run(&[
            "verify",
            bad_cert.to_str().unwrap(),
            "--state-dir",
            failed_state.to_str().unwrap(),
            "--json",
            "--quiet",
        ]);
        assert_eq!(output.code, 6, "stderr: {}", output.stderr);
        let doc = parse_json(&output.stdout);
        assert_eq!(str_field(&doc, "outcome_class"), Some("INVALID_EVIDENCE"));
        let reuse = doc.get("execution_reuse").unwrap();
        assert_eq!(str_field(reuse, "decision"), Some("recomputed"));
        assert!(doc.get("reused_from").map(Json::is_null).unwrap_or(true));
    }

    // Tampered source receipt forces recomputation (fail-closed integrity).
    let tamper_state = temp_dir("receipt");
    let first_tamper = verify_cert(&tamper_state, &[]);
    assert_eq!(first_tamper.code, 0);
    let tamper_doc = parse_json(&first_tamper.stdout);
    let tamper_id = str_field(&tamper_doc, "run_id").unwrap();
    let result_path = tamper_state
        .join("runs")
        .join(tamper_id)
        .join("result.json");
    let result_text = fs::read_to_string(&result_path).unwrap();
    let mut result = parse_json(&result_text);
    let original_hash = str_field(&result, "receipt_hash").unwrap().to_string();
    let changed_hash = if original_hash.starts_with('0') {
        "1".repeat(64)
    } else {
        "0".repeat(64)
    };
    if let Json::Obj(map) = &mut result {
        map.insert("receipt_hash".to_string(), Json::Str(changed_hash));
    }
    write_json(&result_path, &result);
    let second_tamper = verify_cert(&tamper_state, &[]);
    assert_eq!(second_tamper.code, 0, "stderr: {}", second_tamper.stderr);
    let second_tamper_doc = parse_json(&second_tamper.stdout);
    let tamper_reuse = second_tamper_doc.get("execution_reuse").unwrap();
    assert_eq!(str_field(tamper_reuse, "decision"), Some("recomputed"));
    assert!(json::encode(tamper_reuse.get("reasons").unwrap()).contains("integrity"));

    let _ = fs::remove_dir_all(&state);
    let _ = fs::remove_dir_all(&input_state);
    let _ = fs::remove_dir_all(&input_dir);
    let _ = fs::remove_dir_all(&failed_state);
    let _ = fs::remove_dir_all(&tamper_state);
}

// Keep BTreeMap imported for helper construction without warnings.
#[allow(dead_code)]
fn _unused(_: BTreeMap<String, String>) {}

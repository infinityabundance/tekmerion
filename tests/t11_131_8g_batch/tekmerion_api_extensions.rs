//! Native port of `tests/test_tekmerion_api_extensions.py` (29 tests).
//!
//! Drives the native `tekmerion_api` reference CLI for the five operations
//! added in API 1.2.0 (`proof.check`, `proof.adjudicate`,
//! `certificate.synthesize`, `obstruction.analyze`, `verification.diagnostics`).
//! Fixtures are committed small text/certificate files; malformed-input and
//! subprocess-failure paths use bounded temporary repositories and shell
//! scripts. No Python runtime, no network.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::os::unix::fs::symlink;
use std::path::Path;
use std::process::Command;

use tekmerion::tools::json::{self, Json};
use tekmerion::tools::reference_api;
use tekmerion::tools::schema_validate;

use crate::support::*;

const CERT_FIXTURE: &str = "tests/fixtures/native/add_comm_8.cert";
const ANSWER_FIXTURE: &str = "tests/fixtures/api/adjudicate.answer.txt";
const TRANSCRIPT_FIXTURE: &str = "tests/fixtures/api/adjudicate.transcript.txt";
const VARIANT_CLAIM: &str = "research/assessments/claims/variant-a-generalises.claim.json";
const X86_CLAIM: &str = "research/assessments/claims/x86-bignum-madd-checked.claim.json";
const X86_TASK: &str = "x86.bignum_madd.BIGNUM_MADD_CORRECT";

const CONCLUSION: &str = "1111111111111111111111111111111111111111111111111111111111111111";
const OBJECT: &str = "2222222222222222222222222222222222222222222222222222222222222222";
const THEOREM: &str = "BIGNUM_ADD_CORRECT";

const BINARY_ENV_KEYS: [&str; 4] = [
    "TEKMERION_REFCHECK",
    "TEKMERION_ADJUDICATE",
    "TEKMERION_CEGIS",
    "TEKMERION_OBLIGATIONS",
];

fn run_api_owned_in(repo: &Path, args: &[String], env_extra: &[(&str, &str)]) -> Run {
    let mut command = Command::new(bin_path("tekmerion_api"));
    command.current_dir(repo_root());
    command.arg("--repo").arg(repo);
    command.args(args);
    for key in BINARY_ENV_KEYS {
        command.env_remove(key);
    }
    for (key, value) in env_extra {
        command.env(key, value);
    }
    output_to_run(command.output().expect("spawn tekmerion_api"))
}

fn run_api_owned_in_with_str_env(
    repo: &Path,
    args: &[String],
    env_extra: &[(&str, String)],
) -> Run {
    let pairs: Vec<(&str, &str)> = env_extra
        .iter()
        .map(|(key, value)| (*key, value.as_str()))
        .collect();
    run_api_owned_in(repo, args, &pairs)
}

fn run_api_owned_in_str(repo: &Path, args: &[&str], env_extra: &[(&str, &str)]) -> Run {
    let owned: Vec<String> = args.iter().map(|s| (*s).to_string()).collect();
    run_api_owned_in(repo, &owned, env_extra)
}

fn run_api_in(repo: &Path, args: &[&str], env_extra: &[(&str, &str)]) -> Run {
    run_api_owned_in_str(repo, args, env_extra)
}

fn run_api_owned(args: &[String]) -> Run {
    run_api_owned_in(&repo_root(), args, &[])
}

fn run_api(args: &[&str]) -> Run {
    run_api_in(&repo_root(), args, &[])
}

fn parse_response(proc: &Run) -> Json {
    assert!(
        !proc.stdout.contains("Traceback") && !proc.stderr.contains("Traceback"),
        "traceback leaked: stdout={} stderr={}",
        proc.stdout,
        proc.stderr
    );
    let body = parse_json_text(proc.stdout.trim());
    assert!(matches!(body, Json::Obj(_)), "response is not an object");
    body
}

fn at<'a>(value: &'a Json, path: &[&str]) -> &'a Json {
    let mut current = value;
    for key in path {
        current = current
            .get(key)
            .unwrap_or_else(|| panic!("missing JSON path {}", path.join(".")));
    }
    current
}

fn s_at<'a>(value: &'a Json, path: &[&str]) -> &'a str {
    at(value, path)
        .as_str()
        .unwrap_or_else(|| panic!("JSON path {} is not a string", path.join(".")))
}

fn b_at(value: &Json, path: &[&str]) -> bool {
    at(value, path)
        .as_bool()
        .unwrap_or_else(|| panic!("JSON path {} is not a bool", path.join(".")))
}

fn i_at(value: &Json, path: &[&str]) -> i64 {
    at(value, path)
        .as_i64()
        .unwrap_or_else(|| panic!("JSON path {} is not an integer", path.join(".")))
}

fn a_at<'a>(value: &'a Json, path: &[&str]) -> &'a [Json] {
    at(value, path)
        .as_array()
        .unwrap_or_else(|| panic!("JSON path {} is not an array", path.join(".")))
}

fn str_array(value: &Json, path: &[&str]) -> Vec<String> {
    a_at(value, path)
        .iter()
        .map(|item| item.as_str().unwrap_or("").to_string())
        .collect()
}

fn obj_keys(value: &Json) -> BTreeSet<String> {
    match value {
        Json::Obj(map) => map.keys().cloned().collect(),
        other => panic!("expected JSON object, got {other:?}"),
    }
}

fn is_hex64_lower(text: &str) -> bool {
    text.len() == 64 && text.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

fn assert_envelope(proc: &Run) -> Json {
    let body = parse_response(proc);
    assert_eq!(s_at(&body, &["schema"]), "tekmerion.api-response/1");
    assert_eq!(s_at(&body, &["api_version"]), reference_api::API_VERSION);
    for key in [
        "operation",
        "ok",
        "status",
        "result",
        "error",
        "trust_boundary",
    ] {
        assert!(body.get(key).is_some(), "missing envelope key {key}");
    }
    assert!(
        body.get("ok").and_then(Json::as_bool).is_some(),
        "ok not bool"
    );
    let ok = b_at(&body, &["ok"]);
    let status = s_at(&body, &["status"]);
    assert!(
        ["ok", "not-established", "refused", "error"].contains(&status),
        "unexpected status {status}"
    );
    let schema = reference_api::embedded_schema("api-response").expect("api-response schema");
    let problems = schema_validate::validate(&schema, &body);
    assert!(problems.is_empty(), "schema violations: {problems:?}");
    let trust = at(&body, &["trust_boundary"]);
    assert!(!b_at(trust, &["production_service"]));
    assert!(!b_at(trust, &["network"]));
    assert!(!b_at(trust, &["mutates_repository"]));
    assert!(!b_at(trust, &["suggestions_are_evidence"]));
    assert!(!b_at(trust, &["live_reasoning_service"]));
    let error = at(&body, &["error"]);
    if error.is_null() {
        assert!(ok);
    } else {
        let code = s_at(error, &["code"]);
        assert!(
            [
                "unknown-operation",
                "invalid-input",
                "not-found",
                "refused",
                "internal"
            ]
            .contains(&code),
            "unexpected error code {code}"
        );
        assert!(!ok);
        assert!(!b_at(error, &["retryable"]));
    }
    body
}

fn assert_clean_error(proc: &Run, exit_code: i32, error_code: &str) -> Json {
    assert_eq!(proc.code, exit_code, "{}{}", proc.stdout, proc.stderr);
    let body = assert_envelope(proc);
    assert_eq!(s_at(&body, &["error", "code"]), error_code);
    assert!(!b_at(&body, &["ok"]));
    assert!(!proc.combined().contains("Traceback"));
    body
}

fn validate_result(result: &Json, schema_key: &str) {
    let schema = reference_api::embedded_schema(schema_key)
        .unwrap_or_else(|| panic!("missing schema {schema_key}"));
    let problems = schema_validate::validate(&schema, result);
    assert!(problems.is_empty(), "{schema_key}: {problems:?}");
}

fn make_executable(path: &Path, content: &str) {
    write_executable(path, content);
}

fn base_args() -> Vec<String> {
    vec![
        "proof.adjudicate".to_string(),
        "--answer".to_string(),
        ANSWER_FIXTURE.to_string(),
        "--transcript".to_string(),
        TRANSCRIPT_FIXTURE.to_string(),
        "--exit-code".to_string(),
        "0".to_string(),
        "--theorem".to_string(),
        THEOREM.to_string(),
        "--conclusion-sha256".to_string(),
        CONCLUSION.to_string(),
        "--object-sha256".to_string(),
        OBJECT.to_string(),
    ]
}

fn replace_flag(args: &mut [String], flag: &str, value: &str) {
    let index = args
        .iter()
        .position(|arg| arg == flag)
        .unwrap_or_else(|| panic!("missing flag {flag}"))
        + 1;
    args[index] = value.to_string();
}

#[test]
fn capabilities_lists_all_fourteen_operations_and_new_schemas() {
    let proc = run_api(&["capabilities", "--json"]);
    assert_eq!(proc.code, 0, "{}", proc.stderr);
    let body = assert_envelope(&proc);
    assert_eq!(s_at(&body, &["api_version"]), "1.2.0");
    let result = at(&body, &["result"]);
    let ops = a_at(result, &["operations"]);
    let names: Vec<String> = ops
        .iter()
        .map(|row| s_at(row, &["name"]).to_string())
        .collect();
    let mut expected: Vec<String> = reference_api::OPERATIONS
        .iter()
        .map(|(name, _, _)| (*name).to_string())
        .collect();
    expected.sort();
    assert_eq!(names, expected);
    assert_eq!(names.len(), 14);
    for required in [
        "proof.check",
        "proof.adjudicate",
        "certificate.synthesize",
        "obstruction.analyze",
        "verification.diagnostics",
    ] {
        assert!(names.iter().any(|name| name == required), "{required}");
    }
    for row in ops {
        assert!(!b_at(row, &["mutating"]), "{}", s_at(row, &["name"]));
        assert!(b_at(row, &["idempotent"]), "{}", s_at(row, &["name"]));
    }
    let authority = at(result, &["authority"]);
    for required in [
        "proof_check",
        "adjudicate",
        "certificate_synthesis",
        "obligations",
    ] {
        assert!(
            authority.get(required).is_some(),
            "missing authority {required}"
        );
    }
    let mut rows: BTreeMap<String, &Json> = BTreeMap::new();
    for row in a_at(result, &["schemas"]) {
        rows.insert(s_at(row, &["key"]).to_string(), row);
    }
    let schema_keys: BTreeSet<String> = reference_api::SCHEMA_FILES
        .iter()
        .map(|(key, _, _)| (*key).to_string())
        .collect();
    let row_keys: BTreeSet<String> = rows.keys().cloned().collect();
    assert_eq!(row_keys, schema_keys);
    for required in [
        "proof-check-result",
        "proof-adjudicate-result",
        "certificate-synthesis-result",
        "obstruction-analysis-result",
        "verification-diagnostics-result",
    ] {
        let row = rows
            .get(required)
            .unwrap_or_else(|| panic!("missing schema row {required}"));
        assert!(b_at(row, &["present"]), "{required}");
        assert!(b_at(row, &["matches_canonical"]), "{required}");
    }
    for (key, row) in &rows {
        assert!(b_at(row, &["present"]), "{key}");
        assert!(b_at(row, &["matches_canonical"]), "{key}");
    }
}

#[test]
fn schema_files_match_embedded_schemas() {
    for (key, relative, _embedded_text) in reference_api::SCHEMA_FILES {
        let path = repo_root().join(relative);
        assert!(path.is_file(), "{relative}");
        let parsed = parse_json_file(&path);
        let embedded = reference_api::embedded_schema(key).expect("embedded schema");
        assert_eq!(parsed, embedded, "{relative}");
    }
}

#[test]
fn unknown_operation_lists_new_operations() {
    let proc = run_api(&["does.not.exist"]);
    assert_eq!(proc.code, 4, "{}{}", proc.stdout, proc.stderr);
    let body = assert_envelope(&proc);
    assert_eq!(s_at(&body, &["error", "code"]), "unknown-operation");
    let known = str_array(at(&body, &["error"]), &["detail", "known_operations"]);
    for required in [
        "proof.check",
        "proof.adjudicate",
        "certificate.synthesize",
        "obstruction.analyze",
        "verification.diagnostics",
    ] {
        assert!(known.iter().any(|name| name == required), "{required}");
    }
}

#[test]
fn real_fixture_certificate_is_accepted_and_stages_parsed() {
    let proc = run_api(&["proof.check", "--cert", CERT_FIXTURE]);
    assert_eq!(proc.code, 0, "{}", proc.stderr);
    let body = assert_envelope(&proc);
    let result = at(&body, &["result"]);
    validate_result(result, "proof-check-result");
    assert!(b_at(result, &["accepted"]));
    assert_eq!(s_at(result, &["verdict"]), "ACCEPTED");
    assert_eq!(i_at(result, &["returncode"]), 0);
    assert_eq!(s_at(result, &["certificate", "path"]), CERT_FIXTURE);
    let cert_path = repo_root().join(CERT_FIXTURE);
    let cert_bytes = fs::read(&cert_path).unwrap();
    assert_eq!(
        s_at(result, &["certificate", "sha256"]),
        tekmerion::tools::sha256::hex(&cert_bytes)
    );
    assert_eq!(
        i_at(result, &["certificate", "size"]),
        fs::metadata(&cert_path).unwrap().len() as i64
    );
    assert_eq!(s_at(result, &["tool", "name"]), "refcheck");
    assert_eq!(s_at(result, &["tool", "path"]), "target/debug/refcheck");
    let stages = a_at(result, &["stages"]);
    assert!(stages.len() >= 9);
    let expected_keys: BTreeSet<String> = ["stage", "step", "measure", "outcome", "detail", "ms"]
        .iter()
        .map(|s| (*s).to_string())
        .collect();
    let mut by_stage: BTreeMap<String, &Json> = BTreeMap::new();
    for row in stages {
        assert_eq!(obj_keys(row), expected_keys);
        by_stage.insert(s_at(row, &["stage"]).to_string(), row);
    }
    assert_eq!(
        s_at(
            by_stage
                .get("read")
                .unwrap_or_else(|| panic!("missing stage read")),
            &["outcome"]
        ),
        "ok"
    );
    assert_eq!(
        s_at(
            by_stage
                .get("lrat_accept")
                .unwrap_or_else(|| panic!("missing stage lrat_accept")),
            &["outcome"]
        ),
        "ok"
    );
    assert_eq!(
        s_at(
            by_stage
                .get("lrat_grammar")
                .unwrap_or_else(|| panic!("missing stage lrat_grammar")),
            &["measure"]
        ),
        "parse+replay"
    );
    let blobs = a_at(result, &["blobs"]);
    assert_eq!(blobs.len(), 2);
    assert!(blobs.iter().all(|blob| b_at(blob, &["ok"])));
    assert_eq!(i_at(result, &["annotated_deletions"]), 25);
    assert!(!b_at(result, &["truncated"]));
    assert!(s_at(result, &["stdout"]).contains("verdict: ACCEPTED"));
}

#[test]
fn corrupted_certificate_is_structured_not_established() {
    let tmp = TempDir::new("api-ext-corrupt");
    let source = fs::read(repo_root().join(CERT_FIXTURE)).unwrap();
    fs::write(
        tmp.path().join("truncated.cert"),
        &source[..source.len() / 2],
    )
    .unwrap();
    let refcheck = bin_path("refcheck").to_string_lossy().into_owned();
    let proc = run_api_in(
        tmp.path(),
        &["proof.check", "--cert", "truncated.cert"],
        &[("TEKMERION_REFCHECK", refcheck.as_str())],
    );
    assert_eq!(proc.code, 1, "{}{}", proc.stdout, proc.stderr);
    let body = assert_envelope(&proc);
    assert_eq!(s_at(&body, &["status"]), "not-established");
    let result = at(&body, &["result"]);
    assert!(!b_at(result, &["accepted"]));
    assert_eq!(i_at(result, &["returncode"]), 1);
    assert!(s_at(result, &["verdict"]).starts_with("REFUSED"));
    let mut outcomes: BTreeMap<String, String> = BTreeMap::new();
    for row in a_at(result, &["stages"]) {
        outcomes.insert(
            s_at(row, &["stage"]).to_string(),
            s_at(row, &["outcome"]).to_string(),
        );
    }
    assert_eq!(outcomes.get("parse").map(String::as_str), Some("refused"));
    assert_eq!(
        outcomes.get("digests").map(String::as_str),
        Some("not attempted")
    );
}

#[test]
fn missing_certificate_is_not_found() {
    let proc = run_api(&["proof.check", "--cert", "tests/fixtures/native/absent.cert"]);
    let body = assert_clean_error(&proc, 3, "not-found");
    assert!(at(&body, &["result"]).is_null());
}

#[test]
fn path_refusals() {
    let absolute_path = repo_root().join(CERT_FIXTURE);
    let absolute_str = absolute_path.to_string_lossy().into_owned();
    let absolute = run_api(&["proof.check", "--cert", absolute_str.as_str()]);
    let body = assert_clean_error(&absolute, 5, "refused");
    assert_eq!(s_at(&body, &["error", "detail", "reason"]), "absolute-path");

    let traversal = run_api(&["proof.check", "--cert", "../../etc/passwd"]);
    let body = assert_clean_error(&traversal, 5, "refused");
    assert_eq!(
        s_at(&body, &["error", "detail", "reason"]),
        "parent-traversal"
    );

    let tmp = TempDir::new("api-ext-symlink");
    let outside = repo_root().join(CERT_FIXTURE);
    symlink(&outside, tmp.path().join("escape.cert")).unwrap();
    let refcheck = bin_path("refcheck").to_string_lossy().into_owned();
    let escaped = run_api_in(
        tmp.path(),
        &["proof.check", "--cert", "escape.cert"],
        &[("TEKMERION_REFCHECK", refcheck.as_str())],
    );
    let body = assert_clean_error(&escaped, 5, "refused");
    assert_eq!(
        s_at(&body, &["error", "detail", "reason"]),
        "outside-repository"
    );

    fs::create_dir_all(tmp.path().join("subdir")).unwrap();
    let directory = run_api_in(
        tmp.path(),
        &["proof.check", "--cert", "subdir"],
        &[("TEKMERION_REFCHECK", refcheck.as_str())],
    );
    assert_clean_error(&directory, 2, "invalid-input");
}

#[test]
fn missing_binary_is_clean_not_found() {
    let proc = run_api_proof_check_tmp();
    let body = assert_clean_error(&proc, 3, "not-found");
    assert!(at(&body, &["result"]).is_null());
}

fn run_api_proof_check_tmp() -> Run {
    let tmp = TempDir::new("api-ext-nobin");
    copy_file(
        &repo_root().join(CERT_FIXTURE),
        &tmp.path().join("copy.cert"),
    );
    let run = run_api_in(tmp.path(), &["proof.check", "--cert", "copy.cert"], &[]);
    // Return before the temporary directory is dropped; the Run owns its
    // captured output and no further filesystem access is needed.
    run
}

#[test]
fn subprocess_failure_and_malformed_output_are_clean() {
    let tmp = TempDir::new("api-ext-refcheck-rc");
    copy_file(
        &repo_root().join(CERT_FIXTURE),
        &tmp.path().join("copy.cert"),
    );
    let rc2 = tmp.path().join("fail2.sh");
    make_executable(&rc2, "#!/bin/sh\necho boom >&2\nexit 2\n");
    let rc2_str = rc2.to_string_lossy().into_owned();
    let proc = run_api_in(
        tmp.path(),
        &["proof.check", "--cert", "copy.cert"],
        &[("TEKMERION_REFCHECK", rc2_str.as_str())],
    );
    let body = assert_clean_error(&proc, 2, "invalid-input");
    assert!(!json::encode(at(&body, &["error"])).contains("internal"));

    let rc9 = tmp.path().join("fail9.sh");
    make_executable(&rc9, "#!/bin/sh\nexit 9\n");
    let rc9_str = rc9.to_string_lossy().into_owned();
    let proc = run_api_in(
        tmp.path(),
        &["proof.check", "--cert", "copy.cert"],
        &[("TEKMERION_REFCHECK", rc9_str.as_str())],
    );
    assert_clean_error(&proc, 5, "refused");

    let garbage = tmp.path().join("garbage.sh");
    make_executable(&garbage, "#!/bin/sh\necho not-a-table\n");
    let garbage_str = garbage.to_string_lossy().into_owned();
    let proc = run_api_in(
        tmp.path(),
        &["proof.check", "--cert", "copy.cert"],
        &[("TEKMERION_REFCHECK", garbage_str.as_str())],
    );
    assert_clean_error(&proc, 5, "refused");
}

#[test]
fn fixture_verdict_is_admitted() {
    let answer_rel = ANSWER_FIXTURE;
    let answer_sha = sha256_file(&repo_root().join(answer_rel));
    let mut args = base_args();
    args.push("--answer-digest".to_string());
    args.push(answer_sha.clone());
    args.push("--source".to_string());
    args.push("x86.bignum_add.BIGNUM_ADD_CORRECT".to_string());
    let proc = run_api_owned(&args);
    assert_eq!(proc.code, 0, "{}", proc.stderr);
    let body = assert_envelope(&proc);
    let result = at(&body, &["result"]);
    validate_result(result, "proof-adjudicate-result");
    assert!(b_at(result, &["admitted"]));
    assert_eq!(i_at(result, &["returncode"]), 0);
    assert!(at(result, &["rejection"]).is_null());
    let verdict = at(result, &["verdict"]);
    assert_eq!(s_at(verdict, &["theorem"]), THEOREM);
    assert_eq!(s_at(verdict, &["conclusion_sha256"]), CONCLUSION);
    assert_eq!(s_at(verdict, &["object_sha256"]), OBJECT);
    assert_eq!(s_at(verdict, &["answer_sha256"]), answer_sha);
    assert_eq!(i_at(verdict, &["hyp"]), 0);
    assert_eq!(i_at(verdict, &["frees"]), 0);
    let mask: Vec<i64> = a_at(verdict, &["mask"])
        .iter()
        .map(|v| v.as_i64().expect("mask integer"))
        .collect();
    assert_eq!(mask, vec![1, 2, 3]);
    assert_eq!(
        s_at(verdict, &["source"]),
        "x86.bignum_add.BIGNUM_ADD_CORRECT"
    );
    let inputs = at(result, &["inputs"]);
    assert_eq!(s_at(inputs, &["answer", "path"]), ANSWER_FIXTURE);
    assert_eq!(s_at(inputs, &["answer", "sha256"]), answer_sha);
    assert_eq!(s_at(inputs, &["transcript", "path"]), TRANSCRIPT_FIXTURE);
    assert_eq!(
        s_at(inputs, &["transcript", "sha256"]),
        sha256_file(&repo_root().join(TRANSCRIPT_FIXTURE))
    );
    assert_eq!(s_at(inputs, &["answer_digest"]), answer_sha);
    assert_eq!(s_at(result, &["tool", "name"]), "adjudicate");
    assert_eq!(s_at(result, &["tool", "path"]), "target/debug/adjudicate");
    assert!(!b_at(result, &["truncated"]));
}

#[test]
fn rejections_are_structured_not_established() {
    let cases: Vec<(&str, String, bool, &str)> = vec![
        ("--exit-code", "1".to_string(), false, "ProcessFailed"),
        (
            "--theorem",
            "BIGNUM_SUB_CORRECT".to_string(),
            false,
            "TheoremMismatch",
        ),
        (
            "--conclusion-sha256",
            "3".repeat(64),
            false,
            "ConclusionMismatch",
        ),
        ("--object-sha256", "4".repeat(64), false, "ObjectMismatch"),
        (
            "--answer-digest",
            "0".repeat(64),
            true,
            "AnswerDigestMismatch",
        ),
    ];
    for (flag, value, append, expected) in cases {
        let mut args = base_args();
        if append {
            args.push(flag.to_string());
            args.push(value);
        } else {
            replace_flag(&mut args, flag, &value);
        }
        let proc = run_api_owned(&args);
        assert_eq!(proc.code, 1, "{}{}", proc.stdout, proc.stderr);
        let body = assert_envelope(&proc);
        assert_eq!(s_at(&body, &["status"]), "not-established");
        let result = at(&body, &["result"]);
        assert!(!b_at(result, &["admitted"]), "{expected}");
        assert!(at(result, &["verdict"]).is_null(), "{expected}");
        assert!(
            s_at(result, &["rejection"]).contains(expected),
            "{expected}: {}",
            s_at(result, &["rejection"])
        );
    }
}

#[test]
fn transcript_variants_rejected_in_temp_repo() {
    let tmp = TempDir::new("api-ext-adj");
    fs::write(tmp.path().join("answer.txt"), b"fixture answer bytes\n").unwrap();
    let variants: Vec<(&str, String, &str)> = vec![
        (
            "nonfoundational.txt",
            format!(
                "===CLOSED===\n===VERDICT=== status=checked theorem={THEOREM} conclusion_sha256={CONCLUSION} hyp=0 frees=0 axiom_mask=1,2 object_sha256={OBJECT}\n"
            ),
            "NonFoundationalAxiomMask",
        ),
        (
            "hypothesis.txt",
            format!(
                "===CLOSED===\n===VERDICT=== status=checked theorem={THEOREM} conclusion_sha256={CONCLUSION} hyp=1 frees=0 axiom_mask=1,2,3 object_sha256={OBJECT}\n"
            ),
            "UndischargedHypotheses",
        ),
        (
            "exception.txt",
            format!(
                "===TACTIC EXCEPTION===\n===VERDICT=== status=checked theorem={THEOREM} conclusion_sha256={CONCLUSION} hyp=0 frees=0 axiom_mask=1,2,3 object_sha256={OBJECT}\n"
            ),
            "TacticException",
        ),
        (
            "noverdict.txt",
            "===CLOSED===\nNo subgoals!\n".to_string(),
            "MissingVerdict",
        ),
    ];
    let adjudicate_env = bin_path("adjudicate").to_string_lossy().into_owned();
    let env_extra = vec![("TEKMERION_ADJUDICATE", adjudicate_env)];
    for (name, text, expected) in variants {
        fs::write(tmp.path().join(name), text).unwrap();
        let args = vec![
            "proof.adjudicate".to_string(),
            "--answer".to_string(),
            "answer.txt".to_string(),
            "--transcript".to_string(),
            name.to_string(),
            "--exit-code".to_string(),
            "0".to_string(),
            "--theorem".to_string(),
            THEOREM.to_string(),
            "--conclusion-sha256".to_string(),
            CONCLUSION.to_string(),
            "--object-sha256".to_string(),
            OBJECT.to_string(),
        ];
        let proc = run_api_owned_in_with_str_env(tmp.path(), &args, &env_extra);
        assert_eq!(proc.code, 1, "{name}: {}{}", proc.stdout, proc.stderr);
        let body = assert_envelope(&proc);
        let result = at(&body, &["result"]);
        assert!(!b_at(result, &["admitted"]), "{name}");
        assert!(at(result, &["verdict"]).is_null(), "{name}");
        assert!(
            s_at(result, &["rejection"]).contains(expected),
            "{name}: {}",
            s_at(result, &["rejection"])
        );
    }
}

#[test]
fn malformed_arguments_and_paths_are_refused() {
    let base = base_args();
    // Missing required flag (mirrors Python: remove only the flag token).
    let missing: Vec<String> = base
        .iter()
        .filter(|arg| arg.as_str() != "--theorem")
        .cloned()
        .collect();
    let proc = run_api_owned(&missing);
    assert_clean_error(&proc, 2, "invalid-input");
    // Duplicate/non-integer/out-of-range exit code.
    for bad_exit in ["abc", "1.0", "999999999999999999999"] {
        let mut args = base.clone();
        replace_flag(&mut args, "--exit-code", bad_exit);
        let proc = run_api_owned(&args);
        assert_clean_error(&proc, 2, "invalid-input");
    }
    // Bad hex shapes.
    let mut args = base.clone();
    replace_flag(&mut args, "--conclusion-sha256", "not-hex");
    assert_clean_error(&run_api_owned(&args), 2, "invalid-input");
    let mut args = base.clone();
    replace_flag(&mut args, "--object-sha256", &"a".repeat(63));
    assert_clean_error(&run_api_owned(&args), 2, "invalid-input");
    // Bad theorem text and source task shape.
    let mut args = base.clone();
    replace_flag(&mut args, "--theorem", "BAD THEOREM!");
    assert_clean_error(&run_api_owned(&args), 2, "invalid-input");
    let mut args = base.clone();
    args.push("--source".to_string());
    args.push("not-a-task".to_string());
    assert_clean_error(&run_api_owned(&args), 2, "invalid-input");
    let mut args = base.clone();
    args.push("--source".to_string());
    args.push("../bad".to_string());
    assert_clean_error(&run_api_owned(&args), 5, "refused");
    // Stdin transcript sentinel is refused.
    let mut args = base.clone();
    replace_flag(&mut args, "--transcript", "-");
    assert_clean_error(&run_api_owned(&args), 2, "invalid-input");
    // Absolute and parent traversal paths.
    let mut args = base.clone();
    let absolute_answer = repo_root()
        .join(ANSWER_FIXTURE)
        .to_string_lossy()
        .into_owned();
    replace_flag(&mut args, "--answer", &absolute_answer);
    assert_clean_error(&run_api_owned(&args), 5, "refused");
    let mut args = base.clone();
    replace_flag(&mut args, "--transcript", "../etc/passwd");
    assert_clean_error(&run_api_owned(&args), 5, "refused");
    // Missing file.
    let mut args = base;
    replace_flag(&mut args, "--answer", "tests/fixtures/api/absent.txt");
    assert_clean_error(&run_api_owned(&args), 3, "not-found");
}

#[test]
fn missing_binary_and_subprocess_failure_are_clean() {
    let tmp = TempDir::new("api-ext-adjnobin");
    copy_file(
        &repo_root().join(ANSWER_FIXTURE),
        &tmp.path().join("answer.txt"),
    );
    copy_file(
        &repo_root().join(TRANSCRIPT_FIXTURE),
        &tmp.path().join("transcript.txt"),
    );
    let args = vec![
        "proof.adjudicate".to_string(),
        "--answer".to_string(),
        "answer.txt".to_string(),
        "--transcript".to_string(),
        "transcript.txt".to_string(),
        "--exit-code".to_string(),
        "0".to_string(),
        "--theorem".to_string(),
        THEOREM.to_string(),
        "--conclusion-sha256".to_string(),
        CONCLUSION.to_string(),
        "--object-sha256".to_string(),
        OBJECT.to_string(),
    ];
    let proc = run_api_owned_in(tmp.path(), &args, &[]);
    assert_clean_error(&proc, 3, "not-found");

    let script2 = tmp.path().join("fail2.sh");
    make_executable(&script2, "#!/bin/sh\nexit 2\n");
    let script2_str = script2.to_string_lossy().into_owned();
    let proc = run_api_owned_in(
        tmp.path(),
        &args,
        &[("TEKMERION_ADJUDICATE", script2_str.as_str())],
    );
    assert_clean_error(&proc, 2, "invalid-input");

    let script0 = tmp.path().join("garbage.sh");
    make_executable(&script0, "#!/bin/sh\necho garbage\n");
    let script0_str = script0.to_string_lossy().into_owned();
    let proc = run_api_owned_in(
        tmp.path(),
        &args,
        &[("TEKMERION_ADJUDICATE", script0_str.as_str())],
    );
    assert_clean_error(&proc, 5, "refused");
}

#[test]
fn real_cegis_pilot_is_structured_and_deterministic() {
    let first = run_api(&["certificate.synthesize"]);
    assert_eq!(first.code, 0, "{}", first.stderr);
    let body = assert_envelope(&first);
    let result = at(&body, &["result"]);
    validate_result(result, "certificate-synthesis-result");
    assert_eq!(s_at(result, &["capability"]), "exact-certificate-synthesis");
    assert!(s_at(result, &["scope"]).contains("not arbitrary theorem proving"));
    assert_eq!(s_at(result, &["tool", "name"]), "cegis");
    assert_eq!(s_at(result, &["tool", "path"]), "target/debug/cegis");
    let goals = a_at(result, &["goals"]);
    let names: Vec<String> = goals
        .iter()
        .map(|goal| s_at(goal, &["name"]).to_string())
        .collect();
    assert_eq!(
        names,
        vec!["congr_left", "congr_right", "assoc", "alt_once"]
    );
    let mut goal_map: BTreeMap<String, &Json> = BTreeMap::new();
    for goal in goals {
        assert!(b_at(goal, &["proved"]), "{}", s_at(goal, &["name"]));
        assert!(b_at(goal, &["checker_accept"]), "{}", s_at(goal, &["name"]));
        assert!(
            is_hex64_lower(s_at(goal, &["certificate_digest"])),
            "{}: {}",
            s_at(goal, &["name"]),
            s_at(goal, &["certificate_digest"])
        );
        goal_map.insert(s_at(goal, &["name"]).to_string(), goal);
    }
    assert_eq!(
        str_array(goal_map.get("congr_left").unwrap(), &["lemmas_used"]),
        vec!["comm8".to_string()]
    );
    assert_eq!(
        str_array(goal_map.get("congr_right").unwrap(), &["lemmas_used"]),
        vec!["comm8".to_string()]
    );
    assert!(str_array(goal_map.get("assoc").unwrap(), &["lemmas_used"]).is_empty());
    assert_eq!(
        str_array(goal_map.get("alt_once").unwrap(), &["lemmas_used"]),
        vec!["comm8_alt".to_string()]
    );
    let mut reuse: BTreeMap<String, &Json> = BTreeMap::new();
    for row in a_at(result, &["reuse"]) {
        reuse.insert(s_at(row, &["lemma"]).to_string(), row);
    }
    let comm8 = reuse
        .get("comm8")
        .unwrap_or_else(|| panic!("missing reuse comm8"));
    assert_eq!(i_at(comm8, &["times_used"]), 2);
    assert_eq!(
        str_array(comm8, &["goals"]),
        vec!["congr_left".to_string(), "congr_right".to_string()]
    );
    let comm8_alt = reuse
        .get("comm8_alt")
        .unwrap_or_else(|| panic!("missing reuse comm8_alt"));
    assert_eq!(i_at(comm8_alt, &["times_used"]), 1);
    assert_eq!(i_at(result, &["solver_calls"]), 6);
    assert_eq!(i_at(result, &["budget"]), 64);
    assert!(!b_at(result, &["exhausted"]));
    assert_eq!(i_at(result, &["reused"]), 1);
    assert_eq!(i_at(result, &["returncode"]), 0);
    assert!(!b_at(result, &["truncated"]));

    let second = run_api(&["certificate.synthesize"]);
    assert_eq!(second.code, 0, "{}", second.stderr);
    assert_eq!(first.stdout, second.stdout);
}

#[test]
fn certificate_synthesis_missing_binary_is_clean_not_found() {
    let tmp = TempDir::new("api-ext-cegisnobin");
    let proc = run_api_in(tmp.path(), &["certificate.synthesize"], &[]);
    let body = assert_clean_error(&proc, 3, "not-found");
    assert!(at(&body, &["result"]).is_null());
}

#[test]
fn subprocess_failure_missing_cadical_and_garbage_are_clean() {
    let tmp = TempDir::new("api-ext-cegisfail");
    let fail = tmp.path().join("fail.sh");
    make_executable(&fail, "#!/bin/sh\necho boom >&2\nexit 1\n");
    let fail_str = fail.to_string_lossy().into_owned();
    let proc = run_api_in(
        tmp.path(),
        &["certificate.synthesize"],
        &[("TEKMERION_CEGIS", fail_str.as_str())],
    );
    assert_clean_error(&proc, 5, "refused");

    let nocadical = tmp.path().join("nocadical.sh");
    make_executable(
        &nocadical,
        "#!/bin/sh\necho 'cegis: cadical not found' >&2\nexit 1\n",
    );
    let nocadical_str = nocadical.to_string_lossy().into_owned();
    let proc = run_api_in(
        tmp.path(),
        &["certificate.synthesize"],
        &[("TEKMERION_CEGIS", nocadical_str.as_str())],
    );
    assert_clean_error(&proc, 3, "not-found");

    let garbage = tmp.path().join("garbage.sh");
    make_executable(&garbage, "#!/bin/sh\necho 'not the pilot format'\nexit 0\n");
    let garbage_str = garbage.to_string_lossy().into_owned();
    let proc = run_api_in(
        tmp.path(),
        &["certificate.synthesize"],
        &[("TEKMERION_CEGIS", garbage_str.as_str())],
    );
    assert_clean_error(&proc, 5, "refused");
}

#[test]
fn certificate_synthesis_extra_argument_is_refused() {
    let proc = run_api(&["certificate.synthesize", "--task", X86_TASK]);
    assert_clean_error(&proc, 2, "invalid-input");
}

#[test]
fn claim_analysis_exposes_typed_residual_and_suggestions() {
    let first = run_api(&["obstruction.analyze", "--claim", VARIANT_CLAIM]);
    assert_eq!(first.code, 0, "{}", first.stderr);
    let body = assert_envelope(&first);
    let result = at(&body, &["result"]);
    validate_result(result, "obstruction-analysis-result");
    assert_eq!(s_at(result, &["mode"]), "claim");
    assert_eq!(s_at(result, &["status"]), "obstructed");
    assert_eq!(s_at(result, &["subject", "claim", "status"]), "UNRESOLVED");
    let obstructions = a_at(result, &["obstructions"]);
    let classes: Vec<String> = obstructions
        .iter()
        .map(|item| s_at(item, &["class"]).to_string())
        .collect();
    assert!(classes.iter().any(|class| class == "MissingEvidence"));
    assert!(classes.iter().any(|class| class == "MissingMechanism"));
    let expected_keys: BTreeSet<String> = ["class", "detail", "source", "suggestion"]
        .iter()
        .map(|s| (*s).to_string())
        .collect();
    for item in obstructions {
        assert_eq!(obj_keys(item), expected_keys);
        assert!(!s_at(item, &["detail"]).is_empty());
        assert!(s_at(item, &["source"]).starts_with("claim:"));
        let suggestion = at(item, &["suggestion"]);
        if !suggestion.is_null() {
            assert_eq!(s_at(suggestion, &["label"]), "suggestion");
            assert_eq!(s_at(suggestion, &["status"]), "suggestion");
            assert!(!b_at(suggestion, &["is_evidence"]));
            assert!(!b_at(suggestion, &["admitted"]));
            assert!(!b_at(suggestion, &["checked"]));
        }
    }
    let suggestions = a_at(result, &["suggestions"]);
    assert!(!suggestions.is_empty());
    for item in suggestions {
        assert_eq!(s_at(item, &["label"]), "suggestion");
        assert!(!b_at(item, &["is_evidence"]));
        assert!(!b_at(item, &["admitted"]));
        assert!(!b_at(item, &["checked"]));
    }
    assert_eq!(
        i_at(result, &["promotion", "suggestions_total"]),
        suggestions.len() as i64
    );
    assert_eq!(i_at(result, &["promotion", "suggestions_admitted"]), 0);
    assert_eq!(i_at(result, &["promotion", "suggestions_checked"]), 0);
    assert!(!b_at(result, &["promotion", "evidence_from_suggestions"]));
    let negative = a_at(result, &["negative_knowledge"]);
    assert!(!negative.is_empty());
    for entry in negative {
        assert!(entry.get("authority").is_some(), "missing authority");
        assert!(entry.get("may_exclude").is_some(), "missing may_exclude");
    }
    assert!(!a_at(result, &["limits"]).is_empty());
    assert!(!a_at(result, &["notes"]).is_empty());

    let second = run_api(&["obstruction.analyze", "--claim", VARIANT_CLAIM]);
    assert_eq!(first.stdout, second.stdout);
}

#[test]
fn stale_x86_claim_is_obstructed() {
    let proc = run_api(&["obstruction.analyze", "--claim", X86_CLAIM]);
    assert_eq!(proc.code, 0, "{}", proc.stderr);
    let body = assert_envelope(&proc);
    let result = at(&body, &["result"]);
    assert_eq!(s_at(result, &["mode"]), "claim");
    assert_eq!(s_at(result, &["status"]), "obstructed");
    assert_eq!(s_at(result, &["subject", "claim", "status"]), "STALE");
    let classes: Vec<String> = a_at(result, &["obstructions"])
        .iter()
        .map(|item| s_at(item, &["class"]).to_string())
        .collect();
    assert!(classes.iter().any(|class| class == "MissingEvidence"));
}

#[test]
fn task_analysis_aggregates_claims_events_negative_and_obligations() {
    let proc = run_api(&["obstruction.analyze", "--task", X86_TASK]);
    assert_eq!(proc.code, 0, "{}", proc.stderr);
    let body = assert_envelope(&proc);
    let result = at(&body, &["result"]);
    validate_result(result, "obstruction-analysis-result");
    assert_eq!(s_at(result, &["mode"]), "task");
    assert_eq!(s_at(result, &["status"]), "obstructed");
    assert_eq!(s_at(result, &["subject", "task"]), X86_TASK);
    let claim_ids: Vec<String> = a_at(result, &["subject", "claims"])
        .iter()
        .map(|row| s_at(row, &["id"]).to_string())
        .collect();
    assert!(claim_ids.iter().any(|id| id == "variant-a-generalises"));
    assert!(claim_ids.iter().any(|id| id == "x86-bignum-madd-checked"));
    let sources: Vec<String> = a_at(result, &["obstructions"])
        .iter()
        .map(|item| s_at(item, &["source"]).to_string())
        .collect();
    assert!(sources.iter().any(|source| source.starts_with("claim:")));
    assert!(sources
        .iter()
        .any(|source| source.starts_with("failure_store.event:")));
    assert!(sources
        .iter()
        .any(|source| source.starts_with("failure_store.negative:")));
    let context = at(result, &["subject", "obligation_context"]);
    assert!(b_at(context, &["available"]));
    assert_eq!(s_at(context, &["registry"]), "research/obligations.json");
    let actionable = at(context, &["actionable_count"])
        .as_i64()
        .unwrap_or_else(|| panic!("actionable_count is not an integer"));
    assert!(actionable > 0);
    assert!(!a_at(result, &["negative_knowledge"]).is_empty());
    for item in a_at(result, &["suggestions"]) {
        assert_eq!(s_at(item, &["label"]), "suggestion");
        assert!(!b_at(item, &["is_evidence"]));
    }
    assert!(!b_at(result, &["promotion", "evidence_from_suggestions"]));
    let notes = str_array(result, &["notes"]);
    assert!(notes.iter().any(|note| note.contains("not ESTABLISHED")));
    assert!(notes.iter().any(|note| note.contains("superseded")));
}

#[test]
fn unknown_task_is_uncovered() {
    let proc = run_api(&[
        "obstruction.analyze",
        "--task",
        "x86.no_such_task.NO_SUCH_THEOREM",
    ]);
    assert_eq!(proc.code, 0, "{}", proc.stderr);
    let body = assert_envelope(&proc);
    let result = at(&body, &["result"]);
    assert_eq!(s_at(result, &["mode"]), "task");
    assert_eq!(s_at(result, &["status"]), "uncovered");
    assert!(a_at(result, &["subject", "claims"]).is_empty());
    assert!(a_at(result, &["obstructions"]).is_empty());
    assert!(b_at(
        result,
        &["subject", "obligation_context", "available"]
    ));
}

#[test]
fn refusals_and_malformed_inputs() {
    let both = run_api(&[
        "obstruction.analyze",
        "--claim",
        VARIANT_CLAIM,
        "--task",
        X86_TASK,
    ]);
    assert_clean_error(&both, 2, "invalid-input");
    let neither = run_api(&["obstruction.analyze"]);
    assert_clean_error(&neither, 2, "invalid-input");
    let missing = run_api(&[
        "obstruction.analyze",
        "--claim",
        "research/assessments/claims/absent.claim.json",
    ]);
    assert_clean_error(&missing, 3, "not-found");
    let absolute_claim = repo_root()
        .join(VARIANT_CLAIM)
        .to_string_lossy()
        .into_owned();
    let absolute = run_api(&["obstruction.analyze", "--claim", absolute_claim.as_str()]);
    let body = assert_clean_error(&absolute, 5, "refused");
    assert_eq!(s_at(&body, &["error", "detail", "reason"]), "absolute-path");
    let traversal = run_api(&["obstruction.analyze", "--task", "../etc/passwd"]);
    assert_clean_error(&traversal, 5, "refused");
    let bad_task = run_api(&["obstruction.analyze", "--task", "not-a-task"]);
    assert_clean_error(&bad_task, 2, "invalid-input");

    let tmp = TempDir::new("api-ext-obsbad");
    let claims = tmp.path().join("research/assessments/claims");
    fs::create_dir_all(&claims).unwrap();
    fs::write(claims.join("bad.claim.json"), "{not json").unwrap();
    let proc = run_api_in(
        tmp.path(),
        &[
            "obstruction.analyze",
            "--claim",
            "research/assessments/claims/bad.claim.json",
        ],
        &[],
    );
    assert_clean_error(&proc, 2, "invalid-input");
}

#[test]
fn real_diagnostics_are_consistent_and_deterministic() {
    let first = run_api(&["verification.diagnostics"]);
    assert_eq!(first.code, 0, "{}", first.stderr);
    let body = assert_envelope(&first);
    let result = at(&body, &["result"]);
    validate_result(result, "verification-diagnostics-result");
    assert_eq!(s_at(result, &["status"]), "consistent");
    for (name, value) in match at(result, &["checks"]) {
        Json::Obj(map) => map,
        other => panic!("checks is not an object: {other:?}"),
    } {
        assert_eq!(value.as_bool(), Some(true), "check {name}");
    }
    let obligations = at(result, &["obligations"]);
    assert_eq!(
        s_at(obligations, &["registry"]),
        "research/obligations.json"
    );
    assert_eq!(s_at(obligations, &["tool", "name"]), "obligations");
    assert_eq!(i_at(obligations, &["returncode"]), 0);
    assert_eq!(i_at(obligations, &["dashboard_returncode"]), 0);
    let summary = at(obligations, &["summary"]);
    let expected_keys: BTreeSet<String> = ["counts", "actionable", "blocked_by", "satisfied"]
        .iter()
        .map(|s| (*s).to_string())
        .collect();
    assert_eq!(obj_keys(summary), expected_keys);
    let summary_actionable = a_at(summary, &["actionable"]);
    assert!(!summary_actionable.is_empty());
    assert_eq!(
        summary_actionable.len(),
        a_at(obligations, &["dashboard", "actionable"]).len()
    );
    assert_eq!(
        at(summary, &["counts"]),
        at(obligations, &["dashboard", "counts"])
    );
    let coverage = at(result, &["coverage"]);
    assert_eq!(s_at(coverage, &["status"]), "consistent");
    for (name, value) in match at(coverage, &["consistency"]) {
        Json::Obj(map) => map,
        other => panic!("consistency is not an object: {other:?}"),
    } {
        assert_eq!(value.as_bool(), Some(true), "consistency {name}");
    }
    assert!(!a_at(result, &["limits"]).is_empty());

    let second = run_api(&["verification.diagnostics"]);
    assert_eq!(second.code, 0, "{}", second.stderr);
    assert_eq!(first.stdout, second.stdout);
}

#[test]
fn verification_diagnostics_missing_binary_is_clean_not_found() {
    let tmp = TempDir::new("api-ext-diagbin");
    let proc = run_api_in(tmp.path(), &["verification.diagnostics"], &[]);
    let body = assert_clean_error(&proc, 3, "not-found");
    assert!(at(&body, &["result"]).is_null());
}

#[test]
fn verification_diagnostics_subprocess_failure_and_malformed_output_are_clean() {
    let tmp = TempDir::new("api-ext-diagfail");
    let fail = tmp.path().join("fail.sh");
    make_executable(&fail, "#!/bin/sh\nexit 1\n");
    let fail_str = fail.to_string_lossy().into_owned();
    let proc = run_api_in(
        tmp.path(),
        &["verification.diagnostics"],
        &[("TEKMERION_OBLIGATIONS", fail_str.as_str())],
    );
    assert_clean_error(&proc, 5, "refused");

    let garbage = tmp.path().join("garbage.sh");
    make_executable(&garbage, "#!/bin/sh\necho not-json\nexit 0\n");
    let garbage_str = garbage.to_string_lossy().into_owned();
    let proc = run_api_in(
        tmp.path(),
        &["verification.diagnostics"],
        &[("TEKMERION_OBLIGATIONS", garbage_str.as_str())],
    );
    assert_clean_error(&proc, 5, "refused");

    let shape = tmp.path().join("shape.sh");
    make_executable(&shape, "#!/bin/sh\necho '{}'\nexit 0\n");
    let shape_str = shape.to_string_lossy().into_owned();
    let proc = run_api_in(
        tmp.path(),
        &["verification.diagnostics"],
        &[("TEKMERION_OBLIGATIONS", shape_str.as_str())],
    );
    assert_clean_error(&proc, 5, "refused");
}

#[test]
fn verification_diagnostics_extra_argument_is_refused() {
    let proc = run_api(&["verification.diagnostics", "--cert", CERT_FIXTURE]);
    assert_clean_error(&proc, 2, "invalid-input");
}

#[test]
fn new_operations_emit_canonical_json_and_valid_schemas() {
    let adjudicate_args = base_args();
    let invocations: Vec<(Vec<String>, &str)> = vec![
        (
            vec![
                "proof.check".to_string(),
                "--cert".to_string(),
                CERT_FIXTURE.to_string(),
            ],
            "proof-check-result",
        ),
        (adjudicate_args, "proof-adjudicate-result"),
        (
            vec!["certificate.synthesize".to_string()],
            "certificate-synthesis-result",
        ),
        (
            vec![
                "obstruction.analyze".to_string(),
                "--claim".to_string(),
                VARIANT_CLAIM.to_string(),
            ],
            "obstruction-analysis-result",
        ),
        (
            vec!["verification.diagnostics".to_string()],
            "verification-diagnostics-result",
        ),
    ];
    for (args, schema_key) in invocations {
        let proc = run_api_owned(&args);
        assert_eq!(proc.code, 0, "{}{}", proc.stdout, proc.stderr);
        let body = assert_envelope(&proc);
        assert_eq!(proc.stdout.trim(), json::encode(&body));
        validate_result(at(&body, &["result"]), schema_key);
    }
}

#[test]
fn new_operations_do_not_mutate_repository_files() {
    let tracked = [
        "src/bin/tekmerion_api.rs",
        "src/tools/reference_api.rs",
        "research/obligations.json",
        "research/axis-a/coverage-summary.json",
        VARIANT_CLAIM,
        X86_CLAIM,
        CERT_FIXTURE,
        ANSWER_FIXTURE,
        TRANSCRIPT_FIXTURE,
    ];
    let before: BTreeMap<String, String> = tracked
        .iter()
        .map(|relative| {
            (
                (*relative).to_string(),
                sha256_file(&repo_root().join(relative)),
            )
        })
        .collect();
    let mut root_entries_before: Vec<String> = fs::read_dir(repo_root())
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    root_entries_before.sort();
    let adjudicate_args = base_args();
    let invocations: Vec<Vec<String>> = vec![
        vec![
            "proof.check".to_string(),
            "--cert".to_string(),
            CERT_FIXTURE.to_string(),
        ],
        adjudicate_args,
        vec!["certificate.synthesize".to_string()],
        vec![
            "obstruction.analyze".to_string(),
            "--claim".to_string(),
            VARIANT_CLAIM.to_string(),
        ],
        vec![
            "obstruction.analyze".to_string(),
            "--task".to_string(),
            X86_TASK.to_string(),
        ],
        vec!["verification.diagnostics".to_string()],
    ];
    for args in invocations {
        let proc = run_api_owned(&args);
        assert!(
            proc.code == 0 || proc.code == 1,
            "{}{}",
            proc.stdout,
            proc.stderr
        );
    }
    let after: BTreeMap<String, String> = tracked
        .iter()
        .map(|relative| {
            (
                (*relative).to_string(),
                sha256_file(&repo_root().join(relative)),
            )
        })
        .collect();
    assert_eq!(before, after);
    let mut root_entries_after: Vec<String> = fs::read_dir(repo_root())
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    root_entries_after.sort();
    assert_eq!(root_entries_before, root_entries_after);
}

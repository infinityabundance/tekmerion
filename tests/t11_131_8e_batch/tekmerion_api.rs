//! Ported `dev/test_tekmerion_api.py` (T11.131.8e).
//!
//! Drives the native `tekmerion_api` reference CLI over the committed claims,
//! failure store, withholding protocol and coverage summary; malformed inputs
//! use bounded temporary repositories. No Python runtime, no network.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::process::Command;

use tekmerion::tools::json::{self, Json};
use tekmerion::tools::reference_api;
use tekmerion::tools::schema_validate;

use crate::support::*;

const X86_CLAIM: &str = "research/assessments/claims/x86-bignum-madd-checked.claim.json";
const VARIANT_CLAIM: &str = "research/assessments/claims/variant-a-generalises.claim.json";
const VARIANT_EVENT: &str = "317fe20b63c467839e3ca8013d21d1434dcc20007fc45c9d770c58c7b06ac5b6";
const REFUSAL_EVENT: &str = "05e23172d22c97c7dd80b77ca32215b71aea42b096b0d861392385db9a87edbc";
const SUPERSEDED_BASE: &str =
    "research/axis-a/observations/x86__bignum_madd__BIGNUM_MADD_CORRECT";

fn run_api_in(repo: &Path, args: &[&str]) -> Run {
    let mut command = Command::new(bin_path("tekmerion_api"));
    command.current_dir(repo_root());
    command.arg("--repo").arg(repo);
    command.args(args);
    for key in [
        "TEKMERION_REFCHECK",
        "TEKMERION_ADJUDICATE",
        "TEKMERION_CEGIS",
        "TEKMERION_OBLIGATIONS",
    ] {
        command.env_remove(key);
    }
    output_to_run(command.output().expect("spawn tekmerion_api"))
}

fn run_api(args: &[&str]) -> Run {
    run_api_in(&repo_root(), args)
}

fn parse_response(proc: &Run) -> Json {
    assert!(
        !proc.stdout.contains("Traceback") && !proc.stderr.contains("Traceback"),
        "traceback leaked: stdout={} stderr={}",
        proc.stdout,
        proc.stderr
    );
    let text = proc.stdout.trim();
    let body = parse_json_text(text);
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

fn is_hex64_lower(text: &str) -> bool {
    text.len() == 64 && text.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

fn assert_envelope(proc: &Run) -> Json {
    let body = parse_response(proc);
    assert_eq!(s_at(&body, &["schema"]), "tekmerion.api-response/1");
    assert_eq!(s_at(&body, &["api_version"]), reference_api::API_VERSION);
    for key in ["operation", "ok", "status", "result", "error"] {
        assert!(body.get(key).is_some(), "missing envelope key {key}");
    }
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
        assert!(error.get("message").and_then(Json::as_str).is_some());
        assert!(!b_at(error, &["retryable"]));
        assert!(!ok);
    }
    body
}

fn response(proc: &Run) -> Json {
    parse_response(proc)
}

fn temp_repo(tag: &str) -> TempDir {
    TempDir::new(tag)
}

#[test]
fn capabilities_lists_every_operation() {
    let proc = run_api(&["capabilities", "--json"]);
    assert_eq!(proc.code, 0, "{}", proc.stderr);
    let body = assert_envelope(&proc);
    assert_eq!(s_at(&body, &["operation"]), "capabilities");
    let result = at(&body, &["result"]);
    let rows = a_at(result, &["operations"]);
    let names: Vec<String> = rows
        .iter()
        .map(|row| s_at(row, &["name"]).to_string())
        .collect();
    let mut sorted: Vec<String> = reference_api::OPERATIONS
        .iter()
        .map(|(name, _, _)| (*name).to_string())
        .collect();
    sorted.sort();
    assert_eq!(names, sorted);
    assert_eq!(
        names,
        vec![
            "capabilities",
            "certificate.synthesize",
            "claim.assess",
            "coverage.summary",
            "evidence.status",
            "failure.graph",
            "failure.list",
            "failure.negative",
            "failure.show",
            "obstruction.analyze",
            "proof.adjudicate",
            "proof.check",
            "verification.diagnostics",
            "withholding.status",
        ]
    );
    for row in rows {
        assert!(!b_at(row, &["mutating"]));
        assert!(b_at(row, &["idempotent"]));
    }
    let error_codes: Vec<String> = a_at(result, &["error_codes"])
        .iter()
        .map(|item| item.as_str().unwrap_or("").to_string())
        .collect();
    assert_eq!(
        error_codes,
        vec![
            "internal",
            "invalid-input",
            "not-found",
            "refused",
            "unknown-operation",
        ]
    );
    assert_eq!(s_at(result, &["exit_codes", "70"]), "internal");
    assert!(at(result, &["authority"]).get("claim_assessment").is_some());
}

#[test]
fn schema_files_match_the_embedded_schemas() {
    for (key, relative, _) in reference_api::SCHEMA_FILES {
        let path = repo_root().join(relative);
        assert!(path.is_file(), "missing schema file {relative}");
        let file_json = parse_json_file(&path);
        let embedded = reference_api::embedded_schema(key).expect("embedded schema");
        assert_eq!(file_json, embedded, "{relative}");
    }
}

#[test]
fn capability_schema_rows_are_present_and_canonical() {
    let body = response(&run_api(&["capabilities"]));
    let result = at(&body, &["result"]);
    let rows = a_at(result, &["schemas"]);
    let mut keys: BTreeSet<String> = BTreeSet::new();
    for row in rows {
        let key = s_at(row, &["key"]).to_string();
        assert!(b_at(row, &["present"]), "{key}");
        assert!(b_at(row, &["matches_canonical"]), "{key}");
        assert!(is_hex64_lower(s_at(row, &["sha256"])), "{key}");
        keys.insert(key);
    }
    let expected: BTreeSet<String> = reference_api::SCHEMA_FILES
        .iter()
        .map(|(key, _, _)| (*key).to_string())
        .collect();
    assert_eq!(keys, expected);
}

#[test]
fn x86_checked_claim_is_stale_at_current_tree() {
    let proc = run_api(&["claim.assess", "--claim", X86_CLAIM]);
    assert_eq!(proc.code, 1, "{}", proc.stderr);
    let body = assert_envelope(&proc);
    assert_eq!(s_at(&body, &["status"]), "not-established");
    let result = at(&body, &["result"]);
    assert_eq!(s_at(result, &["status"]), "STALE");
    let roles: Vec<&str> = a_at(result, &["validated_roles"])
        .iter()
        .filter_map(Json::as_str)
        .collect();
    assert_eq!(roles, vec!["evidence_bundle"]);
    assert!(!b_at(result, &["assessment", "statement_is_authority"]));
    let residual = a_at(result, &["residual"]);
    assert!(!residual.is_empty());
    assert_eq!(s_at(&residual[0], &["class"]), "MissingEvidence");
    assert_eq!(s_at(&residual[0], &["kind"]), "construction_record");
    assert_eq!(s_at(&residual[0], &["reason"]), "digest_mismatch");
    let suggestions = a_at(result, &["suggestions"]);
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
    assert!(is_hex64_lower(s_at(result, &["claim", "sha256"])));
    assert_eq!(s_at(result, &["claim", "path"]), X86_CLAIM);
}

#[test]
fn variant_a_stays_unresolved_without_kernel_evidence() {
    let proc = run_api(&["claim.assess", "--claim", VARIANT_CLAIM]);
    assert_eq!(proc.code, 1, "{}", proc.stderr);
    let body = assert_envelope(&proc);
    assert_eq!(s_at(&body, &["status"]), "not-established");
    let result = at(&body, &["result"]);
    assert_eq!(s_at(result, &["status"]), "UNRESOLVED");
    let roles: Vec<&str> = a_at(result, &["validated_roles"])
        .iter()
        .filter_map(Json::as_str)
        .collect();
    assert_eq!(roles, vec!["variant_a_transfer"]);
    assert!(!roles.contains(&"variant_a_kernel_verdict"));

    let required = a_at(result, &["assessment", "required"]);
    let kernel = required
        .iter()
        .find(|row| s_at(row, &["role"]) == "variant_a_kernel_verdict")
        .expect("variant_a_kernel_verdict required row");
    assert_ne!(s_at(kernel, &["state"]), "validated");
    assert!(s_at(kernel, &["detail"]).contains("no-checked-verdict"));

    let residual = a_at(result, &["residual"]);
    let classes: BTreeSet<&str> = residual
        .iter()
        .filter_map(|row| row.as_obj())
        .filter_map(|obj| obj.get("class").and_then(Json::as_str))
        .collect();
    assert!(classes.contains("MissingEvidence"));
    assert!(classes.contains("MissingMechanism"));
    let missing = residual
        .iter()
        .find(|row| s_at(row, &["class"]) == "MissingEvidence")
        .expect("MissingEvidence residual");
    assert_eq!(s_at(missing, &["role"]), "variant_a_kernel_verdict");
    assert_eq!(s_at(missing, &["reason"]), "no-checked-verdict");
    let mechanism = residual
        .iter()
        .find(|row| s_at(row, &["class"]) == "MissingMechanism")
        .expect("MissingMechanism residual");
    assert_eq!(s_at(mechanism, &["transition"]), "generalises");
    assert!(!b_at(result, &["assessment", "mechanism", "supported"]));

    let suggestions = a_at(result, &["suggestions"]);
    assert!(!suggestions.is_empty());
    for item in suggestions {
        assert_eq!(s_at(item, &["label"]), "suggestion");
        assert_eq!(s_at(item, &["status"]), "suggestion");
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
}

#[test]
fn missing_claim_file_is_not_found() {
    let proc = run_api(&[
        "claim.assess",
        "--claim",
        "research/assessments/claims/absent.claim.json",
    ]);
    assert_eq!(proc.code, 3, "{}", proc.stderr);
    let body = assert_envelope(&proc);
    assert_eq!(s_at(&body, &["error", "code"]), "not-found");
    assert!(at(&body, &["result"]).is_null());
}

#[test]
fn malformed_claim_json_is_invalid_input() {
    let tmp = temp_repo("api-bad");
    write_text(
        tmp.path(),
        "research/assessments/claims/bad.claim.json",
        "{not json",
    );
    let proc = run_api_in(
        tmp.path(),
        &[
            "claim.assess",
            "--claim",
            "research/assessments/claims/bad.claim.json",
        ],
    );
    assert_eq!(proc.code, 2, "{}", proc.stderr);
    let body = assert_envelope(&proc);
    assert_eq!(s_at(&body, &["error", "code"]), "invalid-input");
}

#[test]
fn absolute_and_parent_paths_are_refused() {
    let absolute_path = repo_root().join(X86_CLAIM);
    let absolute = run_api(&[
        "claim.assess",
        "--claim",
        absolute_path.to_str().unwrap(),
    ]);
    assert_eq!(absolute.code, 5, "{}", absolute.stderr);
    let body = assert_envelope(&absolute);
    assert_eq!(s_at(&body, &["error", "code"]), "refused");
    assert_eq!(s_at(&body, &["error", "detail", "reason"]), "absolute-path");

    let traversal = run_api(&["claim.assess", "--claim", "../../etc/passwd"]);
    assert_eq!(traversal.code, 5, "{}", traversal.stderr);
    let body = assert_envelope(&traversal);
    assert_eq!(s_at(&body, &["error", "code"]), "refused");
    assert_eq!(
        s_at(&body, &["error", "detail", "reason"]),
        "parent-traversal"
    );
}

#[test]
fn output_is_canonical_json() {
    let proc = run_api(&["claim.assess", "--claim", X86_CLAIM]);
    let body = response(&proc);
    assert_eq!(proc.stdout.trim(), json::encode(&body));
    assert_eq!(parse_json_text(proc.stdout.trim()), body);
}

#[test]
fn x86_task_aggregates_checked_evidence_and_unresolved_claim() {
    let proc = run_api(&[
        "evidence.status",
        "--task",
        "x86.bignum_madd.BIGNUM_MADD_CORRECT",
    ]);
    assert_eq!(proc.code, 0, "{}", proc.stderr);
    let body = assert_envelope(&proc);
    let result = at(&body, &["result"]);
    assert_eq!(
        s_at(result, &["task"]),
        "x86.bignum_madd.BIGNUM_MADD_CORRECT"
    );
    assert_eq!(s_at(result, &["status"]), "unresolved");
    assert_eq!(s_at(result, &["coverage", "status"]), "official_accepted");
    assert_eq!(s_at(result, &["coverage", "arch"]), "x86");
    assert_eq!(
        s_at(result, &["evidence_bundle", "verdict_status"]),
        "checked"
    );
    assert!(!b_at(result, &["evidence_bundle", "admitted"]));

    let mut claims: BTreeMap<String, String> = BTreeMap::new();
    for row in a_at(result, &["claims"]) {
        claims.insert(
            s_at(row, &["id"]).to_string(),
            s_at(row, &["status"]).to_string(),
        );
    }
    assert_eq!(
        claims.get("x86-bignum-madd-checked").map(String::as_str),
        Some("STALE")
    );
    assert_eq!(
        claims.get("variant-a-generalises").map(String::as_str),
        Some("UNRESOLVED")
    );
    assert!(a_at(result, &["established_claims"]).is_empty());
    let unresolved: Vec<&str> = a_at(result, &["unresolved_claims"])
        .iter()
        .filter_map(Json::as_str)
        .collect();
    assert_eq!(
        unresolved,
        vec!["variant-a-generalises", "x86-bignum-madd-checked"]
    );
    let failure_ids: BTreeSet<&str> = a_at(result, &["failures"])
        .iter()
        .filter_map(|row| row.get("id").and_then(Json::as_str))
        .collect();
    assert!(failure_ids.contains(VARIANT_EVENT));
    assert!(!a_at(result, &["notes"]).is_empty());
}

#[test]
fn unknown_task_is_uncovered_not_a_crash() {
    let proc = run_api(&[
        "evidence.status",
        "--task",
        "x86.no_such_task.NO_SUCH_THEOREM",
    ]);
    assert_eq!(proc.code, 0, "{}", proc.stderr);
    let body = assert_envelope(&proc);
    let result = at(&body, &["result"]);
    assert_eq!(s_at(result, &["status"]), "uncovered");
    assert!(at(result, &["coverage"]).is_null());
    assert!(a_at(result, &["claims"]).is_empty());
}

#[test]
fn task_validation_rejects_path_shapes() {
    let proc = run_api(&["evidence.status", "--task", "../etc/passwd"]);
    assert_eq!(proc.code, 5, "{}", proc.stderr);
    let body = assert_envelope(&proc);
    assert_eq!(s_at(&body, &["error", "code"]), "refused");

    let proc = run_api(&["evidence.status", "--task", "not-a-task"]);
    assert_eq!(proc.code, 2, "{}", proc.stderr);
    let body = assert_envelope(&proc);
    assert_eq!(s_at(&body, &["error", "code"]), "invalid-input");
}

#[test]
fn reads_are_idempotent() {
    let first = run_api(&[
        "evidence.status",
        "--task",
        "x86.bignum_madd.BIGNUM_MADD_CORRECT",
    ]);
    let second = run_api(&[
        "evidence.status",
        "--task",
        "x86.bignum_madd.BIGNUM_MADD_CORRECT",
    ]);
    assert_eq!(first.stdout, second.stdout);
    assert_eq!(first.code, second.code);
}

#[test]
fn superseded_refusal_is_not_current() {
    let proc = run_api(&[
        "evidence.status",
        "--task",
        "x86.bignum_madd.BIGNUM_MADD_CORRECT",
    ]);
    assert_eq!(proc.code, 0, "{}", proc.stderr);
    let body = assert_envelope(&proc);
    let result = at(&body, &["result"]);

    let refusal = format!("{SUPERSEDED_BASE}/refusal.json");
    let observation = format!("{SUPERSEDED_BASE}/observation.json");
    let bound = format!("{SUPERSEDED_BASE}/bound-observation.json");

    let superseded: BTreeMap<String, &Json> = a_at(result, &["superseded"])
        .iter()
        .map(|row| (s_at(row, &["path"]).to_string(), row))
        .collect();
    let refusal_row = superseded
        .get(&refusal)
        .unwrap_or_else(|| panic!("missing superseded refusal {refusal}"));
    let reasons: Vec<&str> = a_at(refusal_row, &["reasons"])
        .iter()
        .filter_map(Json::as_str)
        .collect();
    assert!(reasons.join(" ").contains("the observation path now admits"));

    let current: BTreeSet<String> = a_at(result, &["current_effective"])
        .iter()
        .map(|row| s_at(row, &["path"]).to_string())
        .collect();
    assert!(current.contains(&observation));
    assert!(current.contains(&bound));
    assert!(!current.contains(&refusal));

    let failures: BTreeMap<String, &Json> = a_at(result, &["failures"])
        .iter()
        .map(|row| (s_at(row, &["id"]).to_string(), row))
        .collect();
    let failure = failures
        .get(REFUSAL_EVENT)
        .unwrap_or_else(|| panic!("missing refusal event {REFUSAL_EVENT}"));
    assert_eq!(s_at(failure, &["effective_status"]), "superseded");
    assert!(!a_at(failure, &["superseded_by"]).is_empty());
}

#[test]
fn list_is_deterministic_and_complete() {
    let proc = run_api(&["failure.list"]);
    assert_eq!(proc.code, 0, "{}", proc.stderr);
    let body = assert_envelope(&proc);
    let result = at(&body, &["result"]);
    assert_eq!(s_at(result, &["view"]), "list");
    let ids: Vec<&str> = a_at(result, &["events"])
        .iter()
        .map(|row| s_at(row, &["id"]))
        .collect();
    let mut sorted = ids.clone();
    sorted.sort();
    assert_eq!(ids, sorted);
    let committed = parse_json_file(&repo_root().join("research/failures/index.json"));
    let counts = at(&committed, &["counts"]);
    assert_eq!(ids.len() as i64, i_at(counts, &["events"]));
    assert_eq!(i_at(result, &["counts", "events"]), i_at(counts, &["events"]));
    assert_eq!(
        i_at(result, &["counts", "diagnoses"]),
        i_at(counts, &["diagnoses"])
    );
    assert_eq!(
        i_at(result, &["counts", "links"]),
        i_at(counts, &["links"])
    );
    assert_eq!(
        i_at(result, &["counts", "negative_knowledge"]),
        i_at(counts, &["negative_knowledge"])
    );
    assert_eq!(
        i_at(result, &["counts", "logical_refutations"]),
        i_at(counts, &["logical_refutations"])
    );
    let variant = a_at(result, &["events"])
        .iter()
        .find(|row| s_at(row, &["id"]) == VARIANT_EVENT)
        .expect("variant event present");
    assert_eq!(s_at(variant, &["outcome_type"]), "backend_exception");
    assert_eq!(s_at(variant, &["epistemic_category"]), "implementation-fault");
    assert!(!b_at(variant, &["logical_invalidity"]));

    let again = run_api(&["failure.list"]);
    assert_eq!(proc.stdout, again.stdout);
}

#[test]
fn show_full_id_and_unique_prefix() {
    for selector in [VARIANT_EVENT, "317fe20b63c4"] {
        let proc = run_api(&["failure.show", "--id", selector]);
        assert_eq!(proc.code, 0, "{}", proc.stderr);
        let body = assert_envelope(&proc);
        let result = at(&body, &["result"]);
        assert_eq!(s_at(result, &["view"]), "show");
        assert_eq!(s_at(result, &["id"]), VARIANT_EVENT);
        assert_eq!(s_at(result, &["event", "id"]), VARIANT_EVENT);
        assert_eq!(
            s_at(result, &["event", "outcome", "type"]),
            "backend_exception"
        );
        assert!(!b_at(result, &["event", "epistemic", "logical_invalidity"]));
        assert_eq!(i_at(result, &["counts", "diagnoses"]), 2);
        assert_eq!(i_at(result, &["counts", "links"]), 2);
        assert_eq!(i_at(result, &["counts", "negative_knowledge"]), 1);
        let actions = a_at(result, &["next_actions"]);
        assert!(!actions.is_empty());
        for action in actions {
            assert_eq!(s_at(action, &["label"]), "suggestion");
            assert!(!b_at(action, &["admitted"]));
            assert!(!b_at(action, &["checked"]));
            assert!(!b_at(action, &["is_evidence"]));
        }
    }
}

#[test]
fn show_positional_id_matches_flag_form() {
    let flagged = run_api(&["failure.show", "--id", "317fe20b63c4"]);
    let positional = run_api(&["failure.show", "317fe20b63c4"]);
    assert_eq!(flagged.code, 0, "{}", flagged.stderr);
    assert_eq!(positional.code, 0, "{}", positional.stderr);
    assert_eq!(flagged.stdout, positional.stdout);
}

#[test]
fn show_missing_and_ambiguous_ids() {
    let missing = run_api(&["failure.show", "--id", "ffffffffffff"]);
    assert_eq!(missing.code, 3, "{}", missing.stderr);
    let body = assert_envelope(&missing);
    assert_eq!(s_at(&body, &["error", "code"]), "not-found");

    let ambiguous = run_api(&["failure.show", "--id", "0"]);
    assert_eq!(ambiguous.code, 2, "{}", ambiguous.stderr);
    let body = assert_envelope(&ambiguous);
    assert_eq!(s_at(&body, &["error", "code"]), "invalid-input");
    assert!(a_at(&body, &["error", "detail", "matches"]).len() > 1);
}

#[test]
fn graph() {
    let proc = run_api(&["failure.graph"]);
    assert_eq!(proc.code, 0, "{}", proc.stderr);
    let body = assert_envelope(&proc);
    let result = at(&body, &["result"]);
    assert_eq!(s_at(result, &["view"]), "graph");
    let edges = a_at(result, &["edges"]);
    let keys: Vec<(String, String, String)> = edges
        .iter()
        .map(|edge| {
            (
                s_at(edge, &["from"]).to_string(),
                s_at(edge, &["kind"]).to_string(),
                s_at(edge, &["to"]).to_string(),
            )
        })
        .collect();
    let mut sorted = keys.clone();
    sorted.sort();
    assert_eq!(keys, sorted);
    let committed = parse_json_file(&repo_root().join("research/failures/index.json"));
    let counts = at(&committed, &["counts"]);
    assert_eq!(
        i_at(result, &["counts", "links"]),
        i_at(counts, &["links"])
    );
    assert_eq!(
        i_at(result, &["counts", "links_established"]),
        i_at(counts, &["links_established"])
    );
    assert_eq!(
        i_at(result, &["counts", "links_hypothesis"]),
        i_at(counts, &["links_hypothesis"])
    );
    for edge in edges {
        let status = s_at(edge, &["status"]);
        assert!(status == "hypothesis" || status == "established");
        assert!(edge.get("meaning").and_then(Json::as_str).is_some());
    }
}

#[test]
fn negative_knowledge_never_excludes() {
    let proc = run_api(&["failure.negative"]);
    assert_eq!(proc.code, 0, "{}", proc.stderr);
    let body = assert_envelope(&proc);
    let result = at(&body, &["result"]);
    assert_eq!(s_at(result, &["view"]), "negative");
    let rows = a_at(result, &["negative_knowledge"]);
    assert_eq!(rows.len(), 3);
    assert_eq!(
        i_at(result, &["counts", "certified_impossibilities"]),
        0
    );
    assert_eq!(
        i_at(result, &["counts", "empirical_strategy_failures"]),
        3
    );
    for row in rows {
        assert_eq!(s_at(row, &["authority"]), "empirical_strategy_failure");
        assert!(!b_at(row, &["may_exclude"]));
        assert!(at(row, &["excluding_entry"]).is_null());
    }
}

#[test]
fn withholding_defined_with_pilot_records() {
    let proc = run_api(&["withholding.status"]);
    assert_eq!(proc.code, 0, "{}", proc.stderr);
    let body = assert_envelope(&proc);
    let result = at(&body, &["result"]);
    assert_eq!(s_at(result, &["protocol"]), "target-proof-withholding");
    assert_eq!(s_at(result, &["declared_status"]), "defined-with-pilot-records");
    assert_eq!(i_at(result, &["record_count"]), 12);
    assert_eq!(i_at(result, &["accepted"]), 12);
    assert!(b_at(result, &["validator", "ok"]));
    assert_eq!(i_at(result, &["validator", "exit"]), 0);
    assert!(s_at(result, &["interpretation"]).contains("accepted"));
}

#[test]
fn coverage_summary() {
    let proc = run_api(&["coverage.summary"]);
    assert_eq!(proc.code, 0, "{}", proc.stderr);
    let body = assert_envelope(&proc);
    let result = at(&body, &["result"]);
    assert_eq!(s_at(result, &["status"]), "consistent");
    let census = parse_json_file(&repo_root().join("research/axis-a/coverage-summary.json"));
    assert_eq!(
        i_at(result, &["summary", "total"]),
        i_at(&census, &["total"])
    );
    assert_eq!(
        i_at(result, &["summary", "official_accepted"]),
        i_at(&census, &["official_accepted"])
    );
    assert_eq!(
        i_at(result, &["summary", "unsupported"]),
        i_at(&census, &["unsupported"])
    );
    assert!(i_at(result, &["summary", "total"]) > 0);
    let by_arch = at(result, &["summary", "by_arch"])
        .as_obj()
        .expect("by_arch object");
    let arch_keys: BTreeSet<&str> = by_arch.keys().map(String::as_str).collect();
    assert_eq!(arch_keys, BTreeSet::from(["arm", "x86"]));
    let consistency = at(result, &["consistency"])
        .as_obj()
        .expect("consistency object");
    for (check, ok) in consistency {
        assert_eq!(ok.as_bool(), Some(true), "{check}");
    }
    assert!(is_hex64_lower(s_at(result, &["sha256"])));
}

#[test]
fn unknown_operation() {
    let proc = run_api(&["does.not.exist"]);
    assert_eq!(proc.code, 4, "{}", proc.stderr);
    let body = assert_envelope(&proc);
    assert_eq!(s_at(&body, &["operation"]), "does.not.exist");
    assert_eq!(s_at(&body, &["error", "code"]), "unknown-operation");
    assert!(at(&body, &["error", "detail"]).get("known_operations").is_some());
}

#[test]
fn missing_operation_and_arguments() {
    let proc = run_api(&[]);
    assert_eq!(proc.code, 2, "{}", proc.stderr);
    let body = assert_envelope(&proc);
    assert_eq!(s_at(&body, &["error", "code"]), "invalid-input");

    let proc = run_api(&["evidence.status"]);
    assert_eq!(proc.code, 2, "{}", proc.stderr);
    assert_eq!(
        s_at(&response(&proc), &["error", "code"]),
        "invalid-input"
    );

    let proc = run_api(&["claim.assess"]);
    assert_eq!(proc.code, 2, "{}", proc.stderr);
    assert_eq!(
        s_at(&response(&proc), &["error", "code"]),
        "invalid-input"
    );
}

#[test]
fn unknown_option_and_duplicate_argument() {
    let proc = run_api(&["capabilities", "--wat"]);
    assert_eq!(proc.code, 2, "{}", proc.stderr);
    assert_eq!(
        s_at(&response(&proc), &["error", "code"]),
        "invalid-input"
    );

    let proc = run_api(&[
        "claim.assess",
        "--claim",
        X86_CLAIM,
        "--claim",
        VARIANT_CLAIM,
    ]);
    assert_eq!(proc.code, 2, "{}", proc.stderr);
    assert_eq!(
        s_at(&response(&proc), &["error", "code"]),
        "invalid-input"
    );
}

#[test]
fn no_traceback_leakage_across_error_classes() {
    let tmp = temp_repo("api-trace");
    write_text(
        tmp.path(),
        "research/assessments/claims/bad.claim.json",
        "[1, 2,",
    );
    let default_repo = repo_root();
    let cases: Vec<(bool, Vec<&str>)> = vec![
        (false, vec!["does.not.exist"]),
        (false, vec!["evidence.status"]),
        (
            false,
            vec!["claim.assess", "--claim", "research/assessments/claims/nope.json"],
        ),
        (
            true,
            vec![
                "claim.assess",
                "--claim",
                "research/assessments/claims/bad.claim.json",
            ],
        ),
        (false, vec!["claim.assess", "--claim", "/etc/passwd"]),
        (false, vec!["failure.show", "--id", "0"]),
    ];
    for (use_tmp, args) in cases {
        let repo: &Path = if use_tmp {
            tmp.path()
        } else {
            default_repo.as_path()
        };
        let proc = run_api_in(repo, &args);
        let combined = proc.combined();
        assert!(!combined.contains("Traceback"), "{args:?}");
        assert!(!combined.contains("File \""), "{args:?}");
        let body = response(&proc);
        assert_eq!(body.get("ok").and_then(Json::as_bool), Some(false));
        assert!(!at(&body, &["error"]).is_null());
    }
}

#[test]
fn every_success_response_satisfies_its_schema() {
    let invocations: Vec<(&str, Vec<&str>, &str)> = vec![
        ("capabilities", vec!["capabilities"], "capabilities-result"),
        (
            "claim.assess",
            vec!["claim.assess", "--claim", X86_CLAIM],
            "claim-assessment-result",
        ),
        (
            "evidence.status",
            vec![
                "evidence.status",
                "--task",
                "x86.bignum_madd.BIGNUM_MADD_CORRECT",
            ],
            "evidence-status-result",
        ),
        ("failure.list", vec!["failure.list"], "failure-result"),
        (
            "failure.show",
            vec!["failure.show", "--id", VARIANT_EVENT],
            "failure-result",
        ),
        ("failure.graph", vec!["failure.graph"], "failure-result"),
        ("failure.negative", vec!["failure.negative"], "failure-result"),
        (
            "withholding.status",
            vec!["withholding.status"],
            "withholding-status-result",
        ),
        (
            "coverage.summary",
            vec!["coverage.summary"],
            "coverage-summary-result",
        ),
        (
            "proof.check",
            vec!["proof.check", "--cert", "tests/fixtures/native/add_comm_8.cert"],
            "proof-check-result",
        ),
        (
            "proof.adjudicate",
            vec![
                "proof.adjudicate",
                "--answer",
                "tests/fixtures/api/adjudicate.answer.txt",
                "--transcript",
                "tests/fixtures/api/adjudicate.transcript.txt",
                "--exit-code",
                "0",
                "--theorem",
                "BIGNUM_ADD_CORRECT",
                "--conclusion-sha256",
                "1111111111111111111111111111111111111111111111111111111111111111",
                "--object-sha256",
                "2222222222222222222222222222222222222222222222222222222222222222",
            ],
            "proof-adjudicate-result",
        ),
        (
            "certificate.synthesize",
            vec!["certificate.synthesize"],
            "certificate-synthesis-result",
        ),
        (
            "obstruction.analyze",
            vec!["obstruction.analyze", "--claim", VARIANT_CLAIM],
            "obstruction-analysis-result",
        ),
        (
            "verification.diagnostics",
            vec!["verification.diagnostics"],
            "verification-diagnostics-result",
        ),
    ];
    for (operation, args, schema_key) in invocations {
        let proc = run_api(&args);
        assert!(
            proc.code == 0 || proc.code == 1,
            "{operation}: rc={} stdout={} stderr={}",
            proc.code,
            proc.stdout,
            proc.stderr
        );
        let body = assert_envelope(&proc);
        let result = at(&body, &["result"]);
        let schema = reference_api::embedded_schema(schema_key)
            .unwrap_or_else(|| panic!("missing schema {schema_key}"));
        let problems = schema_validate::validate(&schema, result);
        assert!(problems.is_empty(), "{operation}: {problems:?}");
    }
}

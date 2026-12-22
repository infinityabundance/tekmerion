//! T11.128.8 tests: executable refinement obligation harness, native checker
//! authority mapping, malformed/integer/dependency/resource cases, deterministic
//! verdict serialization and tamper/truncation refusals.

use std::path::PathBuf;
use std::process::Command;

use tekmerion::native::bounded::Budget;
use tekmerion::native::{check, Certificate};
use tekmerion::tools::checker_refinement as refine;
use tekmerion::tools::json::{self, Json};
use tekmerion::tools::schema_validate;

const ADD_COMM_CERT: &str = include_str!("fixtures/native/add_comm_8.cert");

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn validate_verdict(verdict: &Json) {
    schema_validate::validate_file(
        &repo_root().join("schemas/tekmerion.checker-refinement-verdict.v1.json"),
        verdict,
    )
    .expect("verdict schema");
}

#[test]
fn report_validates_and_all_obligations_pass() {
    let report = refine::build_report().expect("report");
    schema_validate::validate_file(
        &repo_root().join("schemas/tekmerion.checker-refinement.v1.json"),
        &report,
    )
    .expect("refinement report schema");
    assert_eq!(report.get_str("schema"), Some(refine::SCHEMA));
    assert_eq!(report.get_str("task"), Some(refine::TASK));
    assert_eq!(
        report.get_str("refinement_statement"),
        Some(refine::REFINEMENT_STATEMENT)
    );
    let summary = report.get("summary").expect("summary");
    assert_eq!(summary.get_bool("all_passed"), Some(true));
    assert_eq!(summary.get_u64("accept_cases"), Some(4));
    assert_eq!(
        summary.get_u64("accept_paths_validated_by_native_checker"),
        Some(4)
    );
    assert_eq!(summary.get_u64("reject_cases"), Some(25));
    assert_eq!(summary.get_u64("reject_paths_never_accepted"), Some(25));
    assert_eq!(summary.get_bool("deterministic_verdicts"), Some(true));

    let matrix = report
        .get("obligation_matrix")
        .and_then(Json::as_array)
        .expect("matrix");
    assert_eq!(
        matrix.len() as u64,
        report.get_u64("obligation_count").unwrap()
    );
    for entry in matrix {
        assert_eq!(
            entry.get_bool("passed"),
            Some(true),
            "{}",
            json::encode(entry)
        );
        if entry.get_bool("expected_accepted") == Some(true) {
            assert_eq!(entry.get_bool("accepted"), Some(true));
            assert!(entry.get_str("theorem_digest").is_some());
        } else {
            assert_eq!(entry.get_bool("accepted"), Some(false));
            assert_eq!(entry.get_str("theorem_digest"), None);
        }
    }
    let categories: Vec<String> = report
        .get("categories")
        .and_then(Json::as_array)
        .unwrap()
        .iter()
        .filter_map(|entry| entry.get_str("category").map(str::to_string))
        .collect();
    for category in [
        "malformed_input",
        "integer_promotion",
        "dependency_validation",
        "resource_exhaustion",
    ] {
        assert!(
            categories.iter().any(|c| c == category),
            "missing {category}"
        );
    }

    let serialization = report.get("verdict_serialization").expect("serialization");
    assert_eq!(serialization.get_bool("all_passed"), Some(true));
    assert_eq!(
        serialization.get_u64("case_count"),
        serialization.get_u64("passed_count")
    );
    assert!(serialization.get_u64("case_count").unwrap_or(0) >= 10);

    let blocker = report.get("formal_proof_blocker").expect("blocker");
    assert_eq!(blocker.get_str("status"), Some("open"));
    assert_eq!(blocker.get_bool("formal_proof_produced"), Some(false));

    let second = refine::build_report().expect("report again");
    assert_eq!(json::encode(&report), json::encode(&second));
    let output = Command::new(env!("CARGO_BIN_EXE_t11_128"))
        .args(["checker-refinement", "--json"])
        .current_dir(repo_root())
        .output()
        .expect("cli");
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let parsed = json::parse_exact(&output.stdout).expect("cli json");
    schema_validate::validate_file(
        &repo_root().join("schemas/tekmerion.checker-refinement.v1.json"),
        &parsed,
    )
    .expect("cli schema");
    assert_eq!(json::encode(&report), json::encode(&parsed));
}

#[test]
fn accept_path_maps_to_decoded_certificate_validated_by_native_checker() {
    let budget = refine::generous_budget();
    let verdict = refine::accept(ADD_COMM_CERT.as_bytes(), &budget);
    assert!(verdict.accepted);
    assert_eq!(verdict.outcome, "accepted");
    let theorem = verdict.theorem.as_ref().expect("theorem");
    let decoded = verdict.decoded.as_ref().expect("decoded stats");
    let cert = Certificate::parse(ADD_COMM_CERT).expect("parse fixture");
    let authoritative = check(&cert).expect("native check accepts fixture");
    assert_eq!(theorem.theorem_digest, authoritative.digest().hex());
    assert_eq!(theorem.proposition, authoritative.render());
    assert_eq!(
        decoded.certificate_sha256,
        tekmerion::tools::sha256::hex(cert.render().as_bytes())
    );
    assert_eq!(decoded.step_count, cert.steps().len() as u64);
    assert_eq!(decoded.blob_count, cert.blobs().len() as u64);

    // Deterministic serialization and fail-closed parse.
    let serialized = verdict.serialize();
    assert_eq!(serialized, verdict.serialize());
    let parsed = refine::parse_verdict(serialized.as_bytes()).expect("parse verdict");
    assert_eq!(parsed, verdict);
    validate_verdict(&verdict.to_json());
}

#[test]
fn reject_paths_never_accept_and_budget_exhaustion_serializes() {
    let budget = Budget {
        max_steps: 0,
        max_blob_bytes: 0,
        max_lrat_lines: 0,
    };
    let verdict = refine::accept(ADD_COMM_CERT.as_bytes(), &budget);
    assert!(!verdict.accepted);
    assert_eq!(verdict.outcome, "budget_exhausted");
    assert!(verdict.theorem.is_none());
    assert_eq!(
        verdict.exhaustion.as_ref().map(|e| e.resource.as_str()),
        Some("steps")
    );
    let serialized = verdict.serialize();
    let parsed = refine::parse_verdict(serialized.as_bytes()).expect("parse budget verdict");
    assert_eq!(parsed, verdict);
    validate_verdict(&verdict.to_json());

    for input in [
        b"not a certificate".as_slice(),
        b"tekmerion-native-cert v1\ntheorem 0\n".as_slice(),
        &[0xff, 0xfe][..],
    ] {
        let verdict = refine::accept(input, &refine::generous_budget());
        assert!(!verdict.accepted);
        assert!(verdict.theorem.is_none());
        assert_ne!(verdict.outcome, "accepted");
        validate_verdict(&verdict.to_json());
    }
}

#[test]
fn verdict_tamper_and_truncation_are_refused() {
    let accepted = refine::accept(ADD_COMM_CERT.as_bytes(), &refine::generous_budget());
    let refused = refine::accept(b"bad".as_slice(), &refine::generous_budget());
    let accepted_json = accepted.serialize();
    let refused_json = refused.serialize();

    // Flip accepted true on a refused verdict.
    let mut value = json::parse_exact(refused_json.as_bytes()).unwrap();
    value
        .as_obj_mut()
        .unwrap()
        .insert("accepted".to_string(), Json::Bool(true));
    assert!(refine::parse_verdict(json::encode(&value).as_bytes()).is_err());

    // Remove theorem evidence from an accepted verdict.
    let mut value = json::parse_exact(accepted_json.as_bytes()).unwrap();
    value
        .as_obj_mut()
        .unwrap()
        .insert("theorem".to_string(), Json::Null);
    assert!(refine::parse_verdict(json::encode(&value).as_bytes()).is_err());

    // Truncation and trailing bytes.
    let mut truncated = accepted_json.as_bytes().to_vec();
    truncated.pop();
    assert!(refine::parse_verdict(&truncated).is_err());
    let mut trailing = accepted_json.as_bytes().to_vec();
    trailing.push(b'\n');
    assert!(refine::parse_verdict(&trailing).is_err());

    // Unknown field.
    let mut value = json::parse_exact(accepted_json.as_bytes()).unwrap();
    value
        .as_obj_mut()
        .unwrap()
        .insert("extra".to_string(), Json::Bool(true));
    assert!(refine::parse_verdict(json::encode(&value).as_bytes()).is_err());
}

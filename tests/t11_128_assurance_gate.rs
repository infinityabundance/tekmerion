//! T11.128.5 tests: nine-condition assurance gate, real HMAC-SHA-256 vectors,
//! adversarial refusal codes per condition, declared test-fixture boundary,
//! policy version/revocation handling, exhaustive finite-state model and CLI.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::process::Command;

use tekmerion::tools::assurance_algebra::Evidence;
use tekmerion::tools::assurance_gate as gate;
use tekmerion::tools::json::{self, Json};
use tekmerion::tools::schema_validate;

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn schema_path() -> PathBuf {
    repo_root().join("schemas/tekmerion.assurance-gate.v1.json")
}

fn validate_report(report: &Json) {
    schema_validate::validate_file(&schema_path(), report).expect("assurance gate schema");
}

fn obj_mut(value: &mut Json) -> &mut BTreeMap<String, Json> {
    value.as_obj_mut().expect("object")
}

fn failure_codes(verdict: &Json) -> Vec<String> {
    verdict
        .get("failure_codes")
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

fn assert_refused_with(claim: &Json, policy: &Json, expected: &str) {
    let verdict = gate::evaluate_claim(claim, policy);
    assert_eq!(
        verdict.get_str("verdict"),
        Some("refused"),
        "expected refusal for {expected}: {}",
        json::encode(&verdict)
    );
    assert_eq!(verdict.get_bool("unconditional_assurance"), Some(false));
    let codes = failure_codes(&verdict);
    assert!(
        codes.iter().any(|code| code == expected),
        "expected code {expected}, got {codes:?}"
    );
}

#[test]
fn report_validates_and_exhaustive_model_holds() {
    let report = gate::build_report().expect("report");
    validate_report(&report);
    assert_eq!(report.get_str("schema"), Some(gate::SCHEMA));
    assert_eq!(report.get_str("task"), Some(gate::TASK));
    assert_eq!(
        report
            .get("conditions")
            .and_then(Json::as_array)
            .map(|a| a.len()),
        Some(9)
    );
    assert_eq!(report.get_bool("valid_fixture_assured"), Some(true));
    let valid = report.get("valid_fixture_verdict").expect("valid verdict");
    assert_eq!(valid.get_str("verdict"), Some("assured"));
    assert_eq!(valid.get_bool("unconditional_assurance"), Some(true));
    assert!(failure_codes(valid).is_empty());
    let conditions = valid.get("conditions").expect("conditions");
    for (name, _) in gate::CONDITIONS {
        assert_eq!(conditions.get_bool(name), Some(true), "{name}");
    }
    let summary = report.get("adversarial_summary").expect("summary");
    assert_eq!(summary.get_bool("all_refused_as_expected"), Some(true));
    let cases = report
        .get("adversarial_cases")
        .and_then(Json::as_array)
        .unwrap();
    assert_eq!(
        cases.len() as u64,
        report.get_u64("adversarial_case_count").unwrap()
    );
    assert_eq!(cases.len(), 19);
    for case in cases {
        assert_eq!(
            case.get_bool("refused_as_expected"),
            Some(true),
            "{}",
            json::encode(case)
        );
        assert_eq!(case.get_bool("unconditional_assurance"), Some(false));
        assert!(case.get_bool("contains_expected_code") == Some(true));
    }
    let model = report.get("exhaustive_finite_state_model").expect("model");
    assert_eq!(model.get_u64("states_enumerated"), Some(512));
    assert_eq!(model.get_u64("assured_states"), Some(1));
    assert_eq!(model.get_u64("transitions_checked"), Some(9216));
    assert_eq!(model.get_u64("violations"), Some(0));
    assert_eq!(model.get_bool("all_invariants_hold"), Some(true));

    let second = gate::build_report().expect("report again");
    assert_eq!(json::encode(&report), json::encode(&second));
    let output = Command::new(env!("CARGO_BIN_EXE_t11_128"))
        .args(["assurance-gate", "--json"])
        .current_dir(repo_root())
        .output()
        .expect("cli");
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let parsed = json::parse_exact(&output.stdout).expect("cli json");
    validate_report(&parsed);
    assert_eq!(json::encode(&report), json::encode(&parsed));
}

#[test]
fn hmac_sha256_matches_published_rfc4231_vectors() {
    // RFC 4231, Test Case 1: key = 0x0b repeated 20 times, data = "Hi There".
    let case1 = gate::hmac_sha256_hex(&[0x0b; 20], b"Hi There");
    assert_eq!(
        case1,
        "b0344c61d8db38535ca8afceaf0bf12b881dc200c9833da726e9376c2e32cff7"
    );
    // RFC 4231, Test Case 2: key = "Jefe", data = "what do ya want for nothing?".
    let case2 = gate::hmac_sha256_hex(b"Jefe", b"what do ya want for nothing?");
    assert_eq!(
        case2,
        "5bdcc146bf60754e6a042426089575c75a003f089d2739839dec58b964ec3843"
    );
    // Test Case 3: key = 0xaa x 20, data = 0xdd x 50.
    let case3 = gate::hmac_sha256_hex(&[0xaa; 20], &[0xdd; 50]);
    assert_eq!(
        case3,
        "773ea91e36800e46854db8ebd09181a72959098b3ef8c122d9635514ced565fe"
    );
    // A long key (> block size) hashes first; Test Case 6 key = 0xaa x 131,
    // data = "Test Using Larger Than Block-Size Key - Hash Key First".
    let case6 = gate::hmac_sha256_hex(
        &[0xaa; 131],
        b"Test Using Larger Than Block-Size Key - Hash Key First",
    );
    assert_eq!(
        case6,
        "60e431591ee0b67f0d8a26aacbf5b77f8e0bc6213728c5140546040f0ee37f54"
    );
}

#[test]
fn valid_fixture_is_assured_and_unsigned_or_unauthorised_is_refused() {
    let policy = gate::fixture_policy();
    let claim = gate::fixture_claim().expect("claim");
    let valid = gate::evaluate_claim(&claim, &policy);
    assert_eq!(valid.get_str("verdict"), Some("assured"));
    assert_eq!(valid.get_bool("unconditional_assurance"), Some(true));

    let mut unsigned = claim.clone();
    obj_mut(&mut unsigned).remove("signature");
    assert_refused_with(&unsigned, &policy, "Unsigned");

    let mut bad_mac = claim.clone();
    if let Some(signature) = obj_mut(&mut bad_mac).get_mut("signature") {
        obj_mut(signature).insert("mac_hex".to_string(), Json::Str("0".repeat(64)));
    }
    assert_refused_with(&bad_mac, &policy, "InvalidSignature");

    let mut unknown = claim.clone();
    if let Some(signature) = obj_mut(&mut unknown).get_mut("signature") {
        obj_mut(signature).insert("key_id".to_string(), Json::Str("unknown".to_string()));
    }
    assert_refused_with(&unknown, &policy, "UnknownSigner");

    // External PKI policy refuses even a valid test-fixture MAC.
    let mut external_policy = policy.clone();
    obj_mut(&mut external_policy).insert(
        "attestation_mode".to_string(),
        Json::Str("external_pki_required".to_string()),
    );
    obj_mut(&mut external_policy).remove("attestation_fixture");
    let mut external_claim = claim.clone();
    obj_mut(&mut external_claim).insert(
        "policy_digest".to_string(),
        Json::Str(gate::policy_digest(&external_policy)),
    );
    assert_refused_with(&external_claim, &external_policy, "ExternalPkiUnavailable");

    // Tampered fixture key digest makes the policy invalid fail-closed.
    let mut bad_policy = policy.clone();
    if let Some(keys) = obj_mut(&mut bad_policy)
        .get_mut("attestation_fixture")
        .and_then(|fixture| obj_mut(fixture).get_mut("keys"))
        .and_then(Json::as_array_mut)
    {
        if let Some(key) = keys.first_mut() {
            obj_mut(key).insert("key_digest".to_string(), Json::Str("0".repeat(64)));
        }
    }
    let verdict = gate::evaluate_claim(&claim, &bad_policy);
    assert_eq!(verdict.get_str("verdict"), Some("refused"));
    assert!(failure_codes(&verdict)
        .iter()
        .any(|code| code == "InvalidPolicy"));
    assert_eq!(verdict.get_bool("unconditional_assurance"), Some(false));
}

#[test]
fn each_missing_or_stale_condition_refuses_with_expected_code() {
    let policy = gate::fixture_policy();
    let claim = gate::fixture_claim().expect("claim");

    // Artifact digest.
    let mut bad_artifact = claim.clone();
    if let Some(artifact) = obj_mut(&mut bad_artifact).get_mut("artifact") {
        obj_mut(artifact).insert("claimed_digest".to_string(), Json::Str("0".repeat(64)));
    }
    gate::sign_claim(&mut bad_artifact, &policy).expect("resign");
    assert_refused_with(&bad_artifact, &policy, "ArtifactDigest");

    // Proof replay.
    let mut bad_proof = claim.clone();
    if let Some(evidence) = obj_mut(&mut bad_proof).get_mut("evidence") {
        if let Some(proof) = obj_mut(evidence).get_mut("proof") {
            obj_mut(proof).insert("steps".to_string(), Json::Arr(Vec::new()));
        }
    }
    gate::sign_claim(&mut bad_proof, &policy).expect("resign");
    assert_refused_with(&bad_proof, &policy, "ProofReplay");

    // Semantic correspondence.
    let mut bad_semantic = claim.clone();
    obj_mut(&mut bad_semantic).insert(
        "claimed_semantic_digest".to_string(),
        Json::Str("0".repeat(64)),
    );
    gate::sign_claim(&mut bad_semantic, &policy).expect("resign");
    assert_refused_with(&bad_semantic, &policy, "SemanticCorrespondence");

    // Assumption closure conditional.
    let mut bad_assumptions = claim.clone();
    if let Some(closure) = obj_mut(&mut bad_assumptions).get_mut("assumption_closure") {
        if let Some(entries) = obj_mut(closure)
            .get_mut("assumptions")
            .and_then(Json::as_array_mut)
        {
            if let Some(first) = entries.first_mut() {
                obj_mut(first).insert("status".to_string(), Json::Str("open".to_string()));
            }
        }
    }
    gate::sign_claim(&mut bad_assumptions, &policy).expect("resign");
    assert_refused_with(&bad_assumptions, &policy, "AssumptionClosure");

    // Defeater closure active.
    let mut bad_defeaters = claim.clone();
    if let Some(entries) = obj_mut(&mut bad_defeaters)
        .get_mut("defeaters")
        .and_then(Json::as_array_mut)
    {
        if let Some(first) = entries.first_mut() {
            obj_mut(first).insert("status".to_string(), Json::Str("active".to_string()));
        }
    }
    gate::sign_claim(&mut bad_defeaters, &policy).expect("resign");
    assert_refused_with(&bad_defeaters, &policy, "DefeaterClosure");

    // Dependency applicability.
    let mut bad_dependencies = claim.clone();
    if let Some(entries) = obj_mut(&mut bad_dependencies)
        .get_mut("dependencies")
        .and_then(Json::as_array_mut)
    {
        if let Some(first) = entries.first_mut() {
            obj_mut(first).insert("current_digest".to_string(), Json::Str("0".repeat(64)));
        }
    }
    gate::sign_claim(&mut bad_dependencies, &policy).expect("resign");
    assert_refused_with(&bad_dependencies, &policy, "DependencyApplicability");

    // Policy version and policy digest.
    let mut bad_version = claim.clone();
    obj_mut(&mut bad_version).insert("policy_version".to_string(), Json::UInt(2));
    gate::sign_claim(&mut bad_version, &policy).expect("resign");
    assert_refused_with(&bad_version, &policy, "PolicyVersion");

    let mut bad_policy_digest = claim.clone();
    obj_mut(&mut bad_policy_digest).insert("policy_digest".to_string(), Json::Str("0".repeat(64)));
    gate::sign_claim(&mut bad_policy_digest, &policy).expect("resign");
    assert_refused_with(&bad_policy_digest, &policy, "PolicyCompliance");

    // Freshness: expired, not-yet-valid, stale.
    let mut expired = claim.clone();
    obj_mut(&mut expired).insert("expires_at".to_string(), Json::UInt(100));
    gate::sign_claim(&mut expired, &policy).expect("resign");
    assert_refused_with(&expired, &policy, "Expired");

    let mut not_yet = claim.clone();
    obj_mut(&mut not_yet).insert("issued_at".to_string(), Json::UInt(110));
    obj_mut(&mut not_yet).insert("expires_at".to_string(), Json::UInt(150));
    gate::sign_claim(&mut not_yet, &policy).expect("resign");
    assert_refused_with(&not_yet, &policy, "NotYetValid");

    let mut stale = claim.clone();
    obj_mut(&mut stale).insert("issued_at".to_string(), Json::UInt(0));
    obj_mut(&mut stale).insert("expires_at".to_string(), Json::UInt(200));
    gate::sign_claim(&mut stale, &policy).expect("resign");
    assert_refused_with(&stale, &policy, "Stale");

    // Revocation by evidence digest.
    let evidence_value = claim.get("evidence").expect("evidence");
    let evidence = Evidence::from_json(evidence_value).expect("evidence parse");
    let evidence_digest = evidence.digest();
    let mut revoked_policy = policy.clone();
    obj_mut(&mut revoked_policy).insert(
        "revoked_evidence_digests".to_string(),
        Json::Arr(vec![Json::Str(evidence_digest)]),
    );
    let mut revoked_claim = claim.clone();
    obj_mut(&mut revoked_claim).insert(
        "policy_digest".to_string(),
        Json::Str(gate::policy_digest(&revoked_policy)),
    );
    gate::sign_claim(&mut revoked_claim, &revoked_policy).expect("resign");
    assert_refused_with(&revoked_claim, &revoked_policy, "Revoked");

    // Revoked signer.
    let mut revoked_signer_policy = policy.clone();
    obj_mut(&mut revoked_signer_policy).insert(
        "revoked_signer_ids".to_string(),
        Json::Arr(vec![Json::Str("gate-test-signer-1".to_string())]),
    );
    let mut revoked_signer_claim = claim.clone();
    obj_mut(&mut revoked_signer_claim).insert(
        "policy_digest".to_string(),
        Json::Str(gate::policy_digest(&revoked_signer_policy)),
    );
    gate::sign_claim(&mut revoked_signer_claim, &revoked_signer_policy).expect("resign");
    assert_refused_with(
        &revoked_signer_claim,
        &revoked_signer_policy,
        "RevokedSigner",
    );

    // Unauthorised signer.
    let mut unauth_policy = policy.clone();
    if let Some(keys) = obj_mut(&mut unauth_policy)
        .get_mut("attestation_fixture")
        .and_then(|fixture| obj_mut(fixture).get_mut("keys"))
        .and_then(Json::as_array_mut)
    {
        if let Some(key) = keys.first_mut() {
            obj_mut(key).insert("authorised".to_string(), Json::Bool(false));
        }
    }
    let mut unauth_claim = claim.clone();
    obj_mut(&mut unauth_claim).insert(
        "policy_digest".to_string(),
        Json::Str(gate::policy_digest(&unauth_policy)),
    );
    gate::sign_claim(&mut unauth_claim, &unauth_policy).expect("resign");
    assert_refused_with(&unauth_claim, &unauth_policy, "UnauthorizedSigner");
}

#[test]
fn condition_predicate_is_unconditional_only_when_all_nine_hold() {
    let model = gate::exhaustive_condition_model();
    assert_eq!(model.get_bool("all_invariants_hold"), Some(true));
    assert_eq!(model.get_u64("states_enumerated"), Some(512));
    assert_eq!(model.get_u64("transitions_checked"), Some(9216));
    assert_eq!(model.get_u64("violations"), Some(0));
    for mask in 0..512usize {
        let mut bits = [false; 9];
        for (index, bit) in bits.iter_mut().enumerate() {
            *bit = ((mask >> index) & 1) == 1;
        }
        let expected = mask == 511;
        assert_eq!(gate::verdict_from_condition_bits(&bits), expected);
        if mask != 511 {
            let zero = bits.iter().position(|bit| !*bit).expect("zero bit");
            let mut cleared = bits;
            cleared[zero] = false;
            assert!(!gate::verdict_from_condition_bits(&cleared));
        }
    }
}

//! T11.128.7 tests: continuous cryptographic assurance simulation with
//! certificate_ir dependency closure, authenticated digest-chained
//! invalidation records, unaffected-proof preservation, replacement
//! attestations, tamper refusals, policy gate, schema and CLI determinism.

use std::path::PathBuf;
use std::process::Command;

use tekmerion::tools::assurance_continuity as cont;
use tekmerion::tools::json::{self, Json};
use tekmerion::tools::schema_validate;

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn schema_path() -> PathBuf {
    repo_root().join("schemas/tekmerion.assurance-continuity.v1.json")
}

fn validate_report(report: &Json) {
    schema_validate::validate_file(&schema_path(), report).expect("assurance continuity schema");
}

fn string_array(value: Option<&Json>) -> Vec<String> {
    value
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
fn report_validates_counts_and_all_invariants() {
    let report = cont::build_report().expect("report");
    validate_report(&report);
    assert_eq!(report.get_str("schema"), Some(cont::SCHEMA));
    assert_eq!(report.get_str("task"), Some(cont::TASK));
    let counts = report.get("counts").expect("counts");
    assert_eq!(counts.get_u64("claims"), Some(6));
    assert_eq!(counts.get_u64("first_change_affected"), Some(3));
    assert_eq!(counts.get_u64("first_change_unaffected"), Some(3));
    assert_eq!(counts.get_u64("second_change_affected"), Some(2));
    assert_eq!(counts.get_u64("second_change_unaffected"), Some(4));
    assert_eq!(counts.get_u64("invalidation_records"), Some(2));
    assert_eq!(counts.get_u64("replacement_attestations"), Some(5));
    assert_eq!(counts.get_u64("policy_gate_accepted"), Some(5));
    assert_eq!(counts.get_u64("unaffected_preserved_checks"), Some(7));
    assert_eq!(counts.get_u64("tamper_cases_refused"), Some(9));

    let invariants = report.get("invariants").expect("invariants");
    for name in [
        "dependency_closure_matches_expected_first",
        "dependency_closure_matches_expected_second",
        "unaffected_proofs_preserved_first",
        "unaffected_proofs_preserved_second",
        "all_replacements_gated",
        "failed_reverification_issued_no_attestation",
        "all_tamper_cases_refused",
    ] {
        assert_eq!(invariants.get_bool(name), Some(true), "{name}");
    }

    let chain = report.get("chain").expect("chain");
    assert_eq!(chain.get_u64("record_count"), Some(2));
    assert_eq!(
        chain.get_bool("record2_previous_matches_record1"),
        Some(true)
    );
    assert_eq!(chain.get_bool("both_records_verified"), Some(true));

    let failed = report
        .get("failed_reverification")
        .expect("failed reverify");
    assert_eq!(failed.get_bool("replacement_issued"), Some(false));
    assert_eq!(failed.get_str("error_code"), Some("ProofReplay"));

    let second = cont::build_report().expect("report again");
    assert_eq!(json::encode(&report), json::encode(&second));
    let output = Command::new(env!("CARGO_BIN_EXE_t11_128"))
        .args(["assurance-continuity", "--json"])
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
fn dependency_closure_propagates_while_unaffected_proofs_are_preserved() {
    let report = cont::build_report().expect("report");
    let changes = report
        .get("dependency_changes")
        .and_then(Json::as_array)
        .expect("changes");
    assert_eq!(changes.len(), 2);

    let first = &changes[0];
    assert_eq!(first.get_str("changed_dependency"), Some("dep_a"));
    let first_record = first.get("record").expect("record1");
    assert_eq!(
        string_array(first_record.get("affected_claims")),
        vec!["claim_b", "claim_c", "claim_f"]
    );
    assert_eq!(
        string_array(first_record.get("unaffected_claims")),
        vec!["claim_d", "claim_e", "claim_u"]
    );
    assert_eq!(
        first_record.get_bool("closure_matches_expected"),
        Some(true)
    );
    assert_eq!(first_record.get_bool("unaffected_preserved"), Some(true));
    let first_replacements = first_record
        .get("replacement_attestations")
        .and_then(Json::as_array)
        .expect("replacements1");
    assert_eq!(first_replacements.len(), 3);
    for replacement in first_replacements {
        assert_eq!(replacement.get_str("policy_gate_verdict"), Some("accepted"));
        assert_eq!(replacement.get_u64("generation"), Some(2));
    }
    let first_record_digest = first_record
        .get_str("record_digest")
        .expect("record digest")
        .to_string();
    assert_eq!(first_record_digest.len(), 64);

    let second = &changes[1];
    assert_eq!(second.get_str("changed_dependency"), Some("dep_e"));
    let second_record = second.get("record").expect("record2");
    assert_eq!(
        string_array(second_record.get("affected_claims")),
        vec!["claim_d", "claim_e"]
    );
    assert_eq!(
        string_array(second_record.get("unaffected_claims")),
        vec!["claim_b", "claim_c", "claim_f", "claim_u"]
    );
    assert_eq!(
        second_record.get_bool("closure_matches_expected"),
        Some(true)
    );
    assert_eq!(second_record.get_bool("unaffected_preserved"), Some(true));
    assert_eq!(
        second_record.get_str("previous_record_digest"),
        Some(first_record_digest.as_str())
    );
    let second_replacements = second_record
        .get("replacement_attestations")
        .and_then(Json::as_array)
        .expect("replacements2");
    assert_eq!(second_replacements.len(), 2);
    for replacement in second_replacements {
        assert_eq!(replacement.get_str("policy_gate_verdict"), Some("accepted"));
        assert_eq!(replacement.get_u64("generation"), Some(2));
    }

    // Verify claim-level propagation and preservation.
    let initial = report
        .get("initial_claims")
        .and_then(Json::as_array)
        .expect("initial");
    let final_claims = report
        .get("final_claims")
        .and_then(Json::as_array)
        .expect("final");
    let index = |items: &[Json], id: &str| -> usize {
        items
            .iter()
            .position(|item| item.get_str("id") == Some(id))
            .unwrap_or_else(|| panic!("missing claim {id}"))
    };
    for affected in ["claim_b", "claim_c", "claim_f", "claim_d", "claim_e"] {
        let before = &initial[index(initial, affected)];
        let after = &final_claims[index(final_claims, affected)];
        assert_eq!(after.get_str("status"), Some("reverified"));
        assert_eq!(after.get_u64("generation"), Some(2));
        assert_ne!(
            before.get_str("evidence_digest"),
            after.get_str("evidence_digest")
        );
        assert_ne!(
            before.get_str("attestation_digest"),
            after.get_str("attestation_digest")
        );
    }
    let u_before = &initial[index(initial, "claim_u")];
    let u_after = &final_claims[index(final_claims, "claim_u")];
    assert_eq!(u_after.get_str("status"), Some("valid"));
    assert_eq!(u_after.get_u64("generation"), Some(1));
    assert_eq!(
        u_before.get_str("evidence_digest"),
        u_after.get_str("evidence_digest")
    );
    assert_eq!(
        u_before.get_str("attestation_digest"),
        u_after.get_str("attestation_digest")
    );
}

#[test]
fn tamper_and_policy_gate_refusals_match_expected_codes() {
    let report = cont::build_report().expect("report");
    let cases = report
        .get("tamper_refusals")
        .and_then(Json::as_array)
        .expect("tamper cases");
    assert_eq!(cases.len(), 9);
    let expected = [
        ("invalidation-record-digest-tamper", "RecordDigestMismatch"),
        ("invalidation-record-signature-tamper", "InvalidSignature"),
        ("invalidation-chain-tamper", "ChainMismatch"),
        ("attestation-digest-tamper", "AttestationDigestMismatch"),
        ("attestation-signature-tamper", "InvalidSignature"),
        ("stale-attestation", "StaleAttestation"),
        ("unreverified-replacement", "NotReverified"),
        ("revoked-signer", "RevokedSigner"),
        ("unauthorised-signer", "UnauthorizedSigner"),
    ];
    for (name, code) in expected {
        let case = cases
            .iter()
            .find(|case| case.get_str("name") == Some(name))
            .unwrap_or_else(|| panic!("missing tamper case {name}"));
        assert_eq!(case.get_str("expected_code"), Some(code), "{name}");
        assert_eq!(case.get_str("actual_code"), Some(code), "{name}");
        assert_eq!(case.get_bool("refused_as_expected"), Some(true), "{name}");
    }
    assert_eq!(
        report.get_u64("tamper_case_count"),
        Some(cases.len() as u64)
    );
}

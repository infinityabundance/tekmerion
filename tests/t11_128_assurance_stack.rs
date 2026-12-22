//! T11.128.6 tests: ten policy-participating mechanisms with distinct failure
//! codes, real local checks (Merkle inclusion, native replay, digest/signature
//! checks), adversarial refusals, and fail-closed live-external blockers.

use std::path::PathBuf;
use std::process::Command;

use tekmerion::tools::assurance_stack as stack;
use tekmerion::tools::json::{self, Json};
use tekmerion::tools::schema_validate;

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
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
fn report_valid_valid_stack_and_external_blockers() {
    let report = stack::build_report().expect("report");
    schema_validate::validate_file(
        &repo_root().join("schemas/tekmerion.assurance-stack.v1.json"),
        &report,
    )
    .expect("assurance stack schema");
    assert_eq!(report.get_str("schema"), Some(stack::SCHEMA));
    assert_eq!(report.get_str("task"), Some(stack::TASK));
    assert_eq!(report.get_u64("mechanism_count"), Some(10));
    assert_eq!(report.get_u64("p0_count"), Some(5));
    assert_eq!(report.get_u64("p1_count"), Some(5));
    assert_eq!(report.get_bool("valid_stack_accepted"), Some(true));
    let valid = report.get("valid_verdict").expect("valid verdict");
    assert_eq!(valid.get_bool("accepted"), Some(true));
    assert!(string_array(valid.get("failure_codes")).is_empty());
    let participants = valid
        .get("participants")
        .and_then(Json::as_array)
        .expect("participants");
    assert_eq!(participants.len(), 10);
    for participant in participants {
        assert_eq!(participant.get_str("outcome"), Some("accepted"));
    }

    let uniqueness = report.get("failure_code_uniqueness").expect("uniqueness");
    assert_eq!(uniqueness.get_bool("all_distinct"), Some(true));
    assert!(uniqueness.get_u64("total_codes").unwrap_or(0) > 40);

    let adversarial = report
        .get("adversarial_summary")
        .expect("adversarial summary");
    assert_eq!(adversarial.get_bool("all_refused_as_expected"), Some(true));
    assert_eq!(
        report.get_u64("adversarial_case_count"),
        adversarial.get_u64("cases")
    );
    let cases = report
        .get("adversarial_cases")
        .and_then(Json::as_array)
        .expect("cases");
    let mut mechanisms = std::collections::BTreeSet::new();
    for case in cases {
        assert_eq!(
            case.get_bool("refused_as_expected"),
            Some(true),
            "{}",
            json::encode(case)
        );
        assert_eq!(case.get_bool("accepted"), Some(false));
        mechanisms.insert(case.get_str("mechanism").unwrap_or("").to_string());
    }
    assert_eq!(
        mechanisms.len(),
        10,
        "every mechanism has an adversarial refusal"
    );

    assert_eq!(report.get_bool("external_mode_refused"), Some(true));
    assert_eq!(report.get_u64("external_blocker_count"), Some(5));
    let blockers: Vec<String> = report
        .get("external_blockers")
        .and_then(Json::as_array)
        .expect("external blockers")
        .iter()
        .filter_map(|item| item.get_str("blocker_code").map(str::to_string))
        .collect();
    assert_eq!(
        blockers,
        vec![
            "ExternalSlsaBuilderUnavailable",
            "ExternalSigstoreUnavailable",
            "ExternalTransparencyLogUnavailable",
            "ExternalTufRepositoryUnavailable",
            "ExternalRfc3161TsaUnavailable",
        ]
    );

    let second = stack::build_report().expect("report again");
    assert_eq!(json::encode(&report), json::encode(&second));
    let output = Command::new(env!("CARGO_BIN_EXE_t11_128"))
        .args(["assurance-stack", "--json"])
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
        &repo_root().join("schemas/tekmerion.assurance-stack.v1.json"),
        &parsed,
    )
    .expect("cli schema");
    assert_eq!(json::encode(&report), json::encode(&parsed));
}

#[test]
fn merkle_tree_inclusion_proofs_verify_and_tamper_is_refused() {
    let leaves: Vec<String> = ["a", "b", "c", "d", "e"]
        .iter()
        .map(|text| stack::merkle_leaf_hash(text.as_bytes()))
        .collect();
    let tree = stack::MerkleTree::build(&leaves).expect("merkle tree");
    let root = tree.root().to_string();
    for index in 0..leaves.len() {
        let proof = tree.proof_entries(index).expect("proof");
        assert!(
            stack::merkle_verify(&root, &leaves[index], leaves.len(), index, &proof),
            "valid inclusion proof for index {index}"
        );
        let mut tampered = proof.clone();
        if let Some(entry) = tampered.first_mut() {
            entry.0 = if entry.0 == "0".repeat(64) {
                "1".repeat(64)
            } else {
                "0".repeat(64)
            };
        }
        assert!(
            !stack::merkle_verify(&root, &leaves[index], leaves.len(), index, &tampered),
            "tampered inclusion proof for index {index}"
        );
    }
    assert!(!stack::merkle_verify(
        &root,
        &leaves[0],
        leaves.len(),
        leaves.len(),
        &[]
    ));
    assert!(stack::MerkleTree::build(&[]).is_err());
}

#[test]
fn live_external_mode_fails_closed_and_unknown_policy_is_refused() {
    let policy = stack::fixture_policy();
    let inputs = stack::fixture_inputs(&policy).expect("inputs");
    let mut live_policy = policy.clone();
    if let Some(map) = live_policy.as_obj_mut() {
        map.insert(
            "mode".to_string(),
            Json::Str(stack::MODE_LIVE_EXTERNAL_REQUIRED.to_string()),
        );
    }
    let verdict = stack::evaluate_stack(&live_policy, &inputs).expect("live verdict");
    assert_eq!(verdict.get_bool("accepted"), Some(false));
    let participants = verdict
        .get("participants")
        .and_then(Json::as_array)
        .expect("participants");
    let mut blocked = 0u64;
    for participant in participants {
        let outcome = participant.get_str("outcome").unwrap();
        if outcome == "blocked" {
            blocked += 1;
            assert!(participant
                .get_str("failure_code")
                .unwrap()
                .starts_with("External"));
            assert!(participant.get_str("external_blocker").is_some());
        }
    }
    assert_eq!(blocked, 5);

    let mut bad_policy = policy;
    bad_policy
        .as_obj_mut()
        .unwrap()
        .insert("mode".to_string(), Json::Str("unknown-mode".to_string()));
    assert_eq!(
        stack::evaluate_stack(&bad_policy, &inputs)
            .expect_err("bad mode")
            .code,
        "StackPolicyInvalid"
    );
}

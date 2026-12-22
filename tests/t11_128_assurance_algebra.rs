//! T11.128.1 tests: formal assurance algebra operations, digest contracts,
//! roundtrip/corruption recovery, negative refusals, exhaustive finite-model
//! checks, schema and CLI determinism.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::process::Command;

use tekmerion::tools::assurance_algebra as alg;
use tekmerion::tools::assurance_algebra::{
    ApplicabilityOutcome, ChangeKind, DependencyChange, Evidence, EvidenceBindings, Formula,
    Foundation, ProofPayload, ProofStep, ReconstructRequest, Statement,
};
use tekmerion::tools::json::{self, Json};
use tekmerion::tools::schema_validate;

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn schema_path() -> PathBuf {
    repo_root().join("schemas/tekmerion.assurance-algebra.v1.json")
}

fn p() -> Formula {
    Formula::atom("p")
}

fn q() -> Formula {
    Formula::atom("q")
}

fn imp(left: Formula, right: Formula) -> Formula {
    Formula::imp(left, right)
}

fn nd_evidence(
    theorem_id: &str,
    assumptions: Vec<Formula>,
    conclusion: Formula,
    steps: Vec<ProofStep>,
) -> Evidence {
    Evidence {
        statement: Statement::new(theorem_id, assumptions, conclusion).expect("statement"),
        foundation: Foundation::NaturalDeduction,
        proof: ProofPayload::NaturalDeduction(steps),
        bindings: EvidenceBindings::default(),
        lineage: Vec::new(),
    }
}

fn composed_fixture() -> Evidence {
    let implication = imp(p(), q());
    let imp_evidence = nd_evidence(
        "test.implication",
        vec![implication.clone()],
        implication.clone(),
        vec![ProofStep::Assume(implication)],
    );
    let arg_evidence = nd_evidence(
        "test.antecedent",
        vec![p()],
        p(),
        vec![ProofStep::Assume(p())],
    );
    alg::compose_mp(&imp_evidence, &arg_evidence).expect("compose")
}

fn validate_report(report: &Json) {
    schema_validate::validate_file(&schema_path(), report).expect("assurance algebra schema");
}

#[test]
fn report_validates_deterministically_and_models_hold() {
    let report = alg::build_report().expect("report");
    validate_report(&report);
    let second = alg::build_report().expect("report again");
    assert_eq!(json::encode(&report), json::encode(&second));
    assert_eq!(report.get_str("schema"), Some(alg::SCHEMA));
    assert_eq!(report.get_str("task"), Some(alg::TASK));
    assert_eq!(
        report
            .get("operations")
            .and_then(Json::as_array)
            .map(|a| a.len()),
        Some(8)
    );
    let invariants = report.get("invariant_checks").expect("invariants");
    assert_eq!(invariants.get_bool("all_passed"), Some(true));
    assert_eq!(invariants.get_u64("passed"), invariants.get_u64("total"));
    let invalid = report.get("invalid_refusal").expect("invalid refusal");
    assert_eq!(invalid.get_u64("invalid_promoted_to_valid"), Some(0));
    let model = report.get("exhaustive_finite_model").expect("model");
    assert_eq!(model.get_u64("universe_formula_count"), Some(16));
    assert_eq!(
        model
            .get("rule_soundness")
            .and_then(|value| value.get_bool("all_sound")),
        Some(true)
    );
    let checker = model.get("checker_agreement").expect("checker agreement");
    assert_eq!(checker.get_bool("all_accepted_sound"), Some(true));
    assert!(checker.get_u64("proofs_enumerated").unwrap_or(0) > 1000);
    assert!(checker.get_u64("rejected").unwrap_or(0) > 0);
    let truth = model
        .get("truth_table_agreement")
        .expect("truth table agreement");
    assert_eq!(truth.get_bool("all_certificates_valid"), Some(true));
    assert_eq!(truth.get_u64("statements_checked"), Some(256));
    assert_eq!(truth.get_u64("disagreements"), Some(0));

    let output = Command::new(env!("CARGO_BIN_EXE_t11_128"))
        .args(["assurance-algebra", "--json"])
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
fn reuse_compose_and_digest_preservation() {
    let composed = composed_fixture();
    let check = alg::check_evidence(&composed).expect("composed valid");
    assert!(check.semantic_model_checked);
    assert_eq!(composed.statement.conclusion, q());
    let reused = alg::reuse(&composed).expect("reuse");
    assert_eq!(reused.digest(), composed.digest());
    assert_eq!(reused.statement.digest(), composed.statement.digest());
    assert_eq!(reused.proof_digest(), composed.proof_digest());
    assert!(composed
        .lineage
        .iter()
        .any(|entry| entry.starts_with("compose") || entry.len() == 64));

    // Type and antecedent mismatch are refused fail-closed.
    let not_imp = nd_evidence("test.p", vec![p()], p(), vec![ProofStep::Assume(p())]);
    let arg = nd_evidence("test.p2", vec![p()], p(), vec![ProofStep::Assume(p())]);
    let error = alg::compose_mp(&not_imp, &arg).unwrap_err();
    assert_eq!(error.code, "compose-type-mismatch");
    let wrong_imp = nd_evidence(
        "test.wrong",
        vec![imp(q(), p())],
        imp(q(), p()),
        vec![ProofStep::Assume(imp(q(), p()))],
    );
    let error = alg::compose_mp(&wrong_imp, &arg).unwrap_err();
    assert_eq!(error.code, "compose-antecedent-mismatch");

    // Foundation mismatch is refused.
    let fv = alg::migrate(&arg, Foundation::FiniteValuation, None).expect("migrate");
    let error = alg::compose_mp(&fv, &arg).unwrap_err();
    assert_eq!(error.code, "foundation-mismatch");

    // Conflicting bindings are refused.
    let mut left = nd_evidence(
        "test.binding.left",
        vec![imp(p(), q())],
        imp(p(), q()),
        vec![ProofStep::Assume(imp(p(), q()))],
    );
    left.bindings
        .semantic
        .insert("dep".to_string(), "a".repeat(64));
    let mut right = nd_evidence(
        "test.binding.right",
        vec![p()],
        p(),
        vec![ProofStep::Assume(p())],
    );
    right
        .bindings
        .semantic
        .insert("dep".to_string(), "b".repeat(64));
    let error = alg::compose_mp(&left, &right).unwrap_err();
    assert_eq!(error.code, "binding-conflict");
}

#[test]
fn compression_roundtrip_and_corruption_refusal() {
    let evidence = composed_fixture();
    let compressed = alg::compress(&evidence).expect("compress");
    assert_eq!(compressed.evidence_digest, evidence.digest());
    assert_eq!(compressed.statement_digest, evidence.statement.digest());
    assert_eq!(compressed.proof_digest, evidence.proof_digest());
    let restored = alg::decompress(&compressed).expect("decompress");
    assert_eq!(restored.digest(), evidence.digest());
    assert_eq!(restored.statement.digest(), evidence.statement.digest());
    assert_eq!(restored.proof_digest(), evidence.proof_digest());
    assert_eq!(restored.canonical_json(), evidence.canonical_json());

    let mut corrupted = compressed.clone();
    corrupted.compressed_bytes[0] ^= 0xff;
    let error = alg::decompress(&corrupted).unwrap_err();
    assert!(matches!(
        error.code,
        "corruption-detect" | "invalid-compression"
    ));

    // Corrupt without updating the digest: digest check catches it.
    let mut digest_corrupt = compressed.clone();
    digest_corrupt.evidence_digest = "0".repeat(64);
    let error = alg::decompress(&digest_corrupt).unwrap_err();
    assert_eq!(error.code, "corruption-detect");

    // Invalid evidence cannot be compressed.
    let invalid = nd_evidence("test.invalid", vec![p()], q(), vec![ProofStep::Assume(p())]);
    assert_eq!(alg::compress(&invalid).unwrap_err().code, "invalid-proof");
}

#[test]
fn applicability_change_semantics_and_refusals() {
    let mut evidence = nd_evidence(
        "test.applicability",
        vec![p()],
        p(),
        vec![ProofStep::Assume(p())],
    );
    let old_sem = "1".repeat(64);
    let new_sem = "2".repeat(64);
    let old_sub = "3".repeat(64);
    let new_sub = "4".repeat(64);
    let old_att = "5".repeat(64);
    let new_att = "6".repeat(64);
    evidence
        .bindings
        .semantic
        .insert("dep.statement".to_string(), old_sem.clone());
    evidence
        .bindings
        .subject
        .insert("dep.bytes".to_string(), old_sub.clone());
    evidence
        .bindings
        .attestation
        .insert("dep.checker".to_string(), old_att.clone());
    let check = alg::check_evidence(&evidence).expect("valid");
    let change = |id: &str, kind: ChangeKind, old: &str, new: &str| DependencyChange {
        dependency_id: id.to_string(),
        kind,
        old_digest: old.to_string(),
        new_digest: new.to_string(),
    };

    let same: ApplicabilityOutcome = alg::applicability_after_change(
        &evidence,
        &change("dep.statement", ChangeKind::Semantic, &old_sem, &old_sem),
    )
    .expect("same");
    assert!(same.applicable);
    assert_eq!(same.status, "unaffected");
    assert_eq!(same.evidence_digest, check.evidence_digest);

    let semantic: ApplicabilityOutcome = alg::applicability_after_change(
        &evidence,
        &change("dep.statement", ChangeKind::Semantic, &old_sem, &new_sem),
    )
    .expect("semantic");
    assert!(!semantic.applicable);
    assert_eq!(semantic.severity, "semantics_changed");
    assert!(semantic.preserved);
    assert_eq!(semantic.statement_digest, check.statement_digest);

    let subject: ApplicabilityOutcome = alg::applicability_after_change(
        &evidence,
        &change("dep.bytes", ChangeKind::Subject, &old_sub, &new_sub),
    )
    .expect("subject");
    assert!(!subject.applicable);
    assert_eq!(subject.severity, "subject_changed");

    let attestation: ApplicabilityOutcome = alg::applicability_after_change(
        &evidence,
        &change("dep.checker", ChangeKind::Attestation, &old_att, &new_att),
    )
    .expect("attestation");
    assert!(!attestation.applicable);
    assert_eq!(attestation.severity, "attestation_stale");

    let unrelated: ApplicabilityOutcome = alg::applicability_after_change(
        &evidence,
        &change("dep.other", ChangeKind::Semantic, &old_sem, &new_sem),
    )
    .expect("unrelated");
    assert!(unrelated.applicable);
    assert_eq!(unrelated.status, "unaffected");

    let error = alg::applicability_after_change(
        &evidence,
        &change("dep.statement", ChangeKind::Semantic, &new_sem, &old_sem),
    )
    .unwrap_err();
    assert_eq!(error.code, "change-base-mismatch");

    let bad_change = DependencyChange {
        dependency_id: "dep.statement".to_string(),
        kind: ChangeKind::Semantic,
        old_digest: "not-hex".to_string(),
        new_digest: new_sem.clone(),
    };
    assert_eq!(
        alg::applicability_after_change(&evidence, &bad_change)
            .unwrap_err()
            .code,
        "invalid-change"
    );
}

#[test]
fn migration_preserves_statement_and_refuses_unsupported_or_bad_translation() {
    let evidence = composed_fixture();
    let migrated = alg::migrate(&evidence, Foundation::FiniteValuation, None).expect("migrate");
    assert_eq!(migrated.foundation, Foundation::FiniteValuation);
    assert_eq!(migrated.statement.digest(), evidence.statement.digest());
    assert_eq!(migrated.statement.theorem_id, evidence.statement.theorem_id);
    let check = alg::check_evidence(&migrated).expect("migrated valid");
    assert!(check.semantic_model_checked);
    assert!(check.valuation_rows > 0);
    assert!(migrated
        .lineage
        .iter()
        .any(|entry| entry.starts_with("migrated_from:natural_deduction:")));
    assert_eq!(
        alg::migrate(&evidence, Foundation::NaturalDeduction, None)
            .unwrap_err()
            .code,
        "migration-noop"
    );
    let translation = match &evidence.proof {
        ProofPayload::NaturalDeduction(steps) => ProofPayload::NaturalDeduction(steps.clone()),
        _ => panic!("expected ND"),
    };
    let back = alg::migrate(&migrated, Foundation::NaturalDeduction, Some(&translation))
        .expect("migrate back");
    assert_eq!(back.statement.digest(), evidence.statement.digest());
    assert!(alg::check_evidence(&back).is_ok());
    assert_eq!(
        alg::migrate(&migrated, Foundation::NaturalDeduction, None)
            .unwrap_err()
            .code,
        "migration-translation-required"
    );
    let bad_translation =
        ProofPayload::NaturalDeduction(vec![ProofStep::Assume(Formula::atom("r"))]);
    assert_eq!(
        alg::migrate(
            &migrated,
            Foundation::NaturalDeduction,
            Some(&bad_translation)
        )
        .unwrap_err()
        .code,
        "target-foundation-rejected"
    );
}

#[test]
fn recovery_roundtrip_rejects_corruption_and_mismatch() {
    let evidence = composed_fixture();
    let bundle = alg::make_recovery_bundle(&evidence, &["a", "b", "c"]).expect("bundle");
    let mut corrupted = bundle.clone();
    corrupted.copies[1].bytes[0] ^= 0x55;
    let recovered = alg::recover_evidence(&corrupted).expect("recover");
    assert_eq!(recovered.recovered_digest, evidence.digest());
    assert_eq!(recovered.evidence.digest(), evidence.digest());
    assert_eq!(recovered.valid_copies, 2);
    assert_eq!(recovered.corrupted_copies, 1);
    assert!(recovered.corruption_detected);

    let mut all_bad = bundle.clone();
    for copy in &mut all_bad.copies {
        copy.bytes[0] ^= 0x77;
    }
    assert_eq!(
        alg::recover_evidence(&all_bad).unwrap_err().code,
        "recovery-failed"
    );

    let mut wrong_expected = bundle.clone();
    wrong_expected.expected_evidence_digest = "f".repeat(64);
    assert_eq!(
        alg::recover_evidence(&wrong_expected).unwrap_err().code,
        "recovery-failed"
    );
}

#[test]
fn weakening_assumptions_enforces_use_and_counterexample_checks() {
    let unused = nd_evidence(
        "test.weaken",
        vec![p(), q()],
        p(),
        vec![ProofStep::Assume(p())],
    );
    let weakened = alg::weaken_assumptions(&unused, &[q()]).expect("weaken");
    assert_eq!(weakened.statement.assumptions, vec![p()]);
    assert_eq!(weakened.statement.theorem_id, "test.weaken");
    assert_eq!(weakened.statement.conclusion, p());
    assert_ne!(weakened.statement.digest(), unused.statement.digest());
    assert!(weakened
        .lineage
        .iter()
        .any(|entry| entry.starts_with("weakened_from:")));
    assert!(alg::check_evidence(&weakened).is_ok());

    assert_eq!(
        alg::weaken_assumptions(&unused, &[p()]).unwrap_err().code,
        "assumption-used"
    );
    assert_eq!(
        alg::weaken_assumptions(&unused, &[Formula::atom("z")])
            .unwrap_err()
            .code,
        "unknown-assumption"
    );

    let fv_statement = Statement::new("test.weaken.fv", vec![p(), q()], p()).unwrap();
    let fv_evidence = Evidence {
        statement: fv_statement.clone(),
        foundation: Foundation::FiniteValuation,
        proof: ProofPayload::FiniteValuation(
            alg::generate_truth_table(&fv_statement).expect("certificate"),
        ),
        bindings: EvidenceBindings::default(),
        lineage: Vec::new(),
    };
    assert!(alg::check_evidence(&fv_evidence).is_ok());
    assert_eq!(
        alg::weaken_assumptions(&fv_evidence, &[p()])
            .unwrap_err()
            .code,
        "counterexample"
    );
}

#[test]
fn reconstruction_is_independent_and_requires_expected_digest_and_witness() {
    let evidence = composed_fixture();
    let witness = match &evidence.proof {
        ProofPayload::NaturalDeduction(steps) => {
            Some(ProofPayload::NaturalDeduction(steps.clone()))
        }
        _ => None,
    };
    let reconstructed = alg::independently_reconstruct(&ReconstructRequest {
        statement: evidence.statement.clone(),
        expected_statement_digest: evidence.statement.digest(),
        foundation: Foundation::NaturalDeduction,
        witness: witness.clone(),
    })
    .expect("reconstruct");
    assert_eq!(
        reconstructed.statement.digest(),
        evidence.statement.digest()
    );
    assert_ne!(reconstructed.digest(), evidence.digest());
    assert!(alg::check_evidence(&reconstructed).is_ok());

    assert_eq!(
        alg::independently_reconstruct(&ReconstructRequest {
            statement: evidence.statement.clone(),
            expected_statement_digest: "0".repeat(64),
            foundation: Foundation::NaturalDeduction,
            witness: witness.clone(),
        })
        .unwrap_err()
        .code,
        "statement-digest-mismatch"
    );
    assert_eq!(
        alg::independently_reconstruct(&ReconstructRequest {
            statement: evidence.statement.clone(),
            expected_statement_digest: evidence.statement.digest(),
            foundation: Foundation::NaturalDeduction,
            witness: None,
        })
        .unwrap_err()
        .code,
        "witness-required"
    );
    let bad_witness = Some(ProofPayload::NaturalDeduction(vec![ProofStep::Assume(
        Formula::atom("r"),
    )]));
    assert_eq!(
        alg::independently_reconstruct(&ReconstructRequest {
            statement: evidence.statement.clone(),
            expected_statement_digest: evidence.statement.digest(),
            foundation: Foundation::NaturalDeduction,
            witness: bad_witness,
        })
        .unwrap_err()
        .code,
        "invalid-proof"
    );

    let fv_reconstructed = alg::independently_reconstruct(&ReconstructRequest {
        statement: evidence.statement.clone(),
        expected_statement_digest: evidence.statement.digest(),
        foundation: Foundation::FiniteValuation,
        witness: None,
    })
    .expect("fv reconstruct");
    assert_eq!(fv_reconstructed.foundation, Foundation::FiniteValuation);
    assert!(alg::check_evidence(&fv_reconstructed).is_ok());
}

#[test]
fn evidence_and_bindings_roundtrip_strictly() {
    let mut evidence = composed_fixture();
    evidence
        .bindings
        .semantic
        .insert("dep".to_string(), "a".repeat(64));
    let encoded = evidence.canonical_json();
    let parsed_json = json::parse_exact(encoded.as_bytes()).expect("json");
    let parsed = Evidence::from_json(&parsed_json).expect("parse");
    assert_eq!(parsed, evidence);
    assert_eq!(parsed.canonical_json(), encoded);

    let mut bad = parsed_json.clone();
    if let Some(bindings) = bad.as_obj_mut().and_then(|obj| obj.get_mut("bindings")) {
        if let Some(semantic) = bindings
            .as_obj_mut()
            .and_then(|obj| obj.get_mut("semantic"))
        {
            semantic
                .as_obj_mut()
                .expect("semantic")
                .insert("dep".to_string(), Json::Str("short".to_string()));
        }
    }
    let bad_evidence = Evidence::from_json(&bad).expect("parse structure");
    assert_eq!(
        alg::check_evidence(&bad_evidence).unwrap_err().code,
        "invalid-binding"
    );
    // Missing fields are refused.
    assert!(Evidence::from_json(&Json::object([("schema", Json::Str("x".into()))])).is_err());
    let _ = BTreeMap::<String, String>::new();
}

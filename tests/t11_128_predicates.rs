//! T11.128.4 tests: nine Tekmerion in-toto predicate types, fixed namespace
//! control, per-type required digest fields, canonical schemas and refusal cases.

use std::path::PathBuf;
use std::process::Command;

use tekmerion::tools::evidence_projection as ep;
use tekmerion::tools::in_toto_predicates as pred;
use tekmerion::tools::json::{self, Json};
use tekmerion::tools::schema_validate;

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

#[test]
fn report_schema_and_cli_are_deterministic() {
    let report = pred::build_report().expect("report");
    schema_validate::validate_file(
        &repo_root().join("schemas/tekmerion.in-toto-predicates.v1.json"),
        &report,
    )
    .expect("predicates report schema");
    assert_eq!(report.get_str("schema"), Some(pred::SCHEMA));
    assert_eq!(report.get_str("task"), Some(pred::TASK));
    assert_eq!(
        report.get_str("namespace_base"),
        Some(pred::PREDICATE_NAMESPACE_BASE)
    );
    assert_eq!(
        report.get_u64("predicate_type_count"),
        Some(pred::PREDICATE_TYPES.len() as u64)
    );
    assert_eq!(
        report
            .get("validation_summary")
            .and_then(|s| s.get_bool("all_valid")),
        Some(true)
    );
    let refusal = report.get("refusal_summary").expect("refusal summary");
    assert_eq!(refusal.get_bool("all_refused_as_expected"), Some(true));

    let second = pred::build_report().expect("report again");
    assert_eq!(json::encode(&report), json::encode(&second));
    let output = Command::new(env!("CARGO_BIN_EXE_t11_128"))
        .args(["in-toto-predicates", "--json"])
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
        &repo_root().join("schemas/tekmerion.in-toto-predicates.v1.json"),
        &parsed,
    )
    .expect("cli report schema");
    assert_eq!(json::encode(&report), json::encode(&parsed));
}

#[test]
fn nine_predicate_types_validate_against_their_schemas() {
    let expected = [
        "formal-proof/v1",
        "checker-soundness/v1",
        "assumption-closure/v1",
        "defeater-status/v1",
        "semantic-equivalence/v1",
        "resource-bound/v1",
        "evidence-applicability/v1",
        "assurance-closure/v1",
        "evidence-invalidation/v1",
    ];
    assert_eq!(pred::PREDICATE_TYPES.len(), expected.len());
    for (spec, local) in pred::PREDICATE_TYPES.iter().zip(expected) {
        assert_eq!(spec.local_name, local);
        assert_eq!(
            spec.predicate_type,
            format!("{}{}", pred::PREDICATE_NAMESPACE_BASE, local)
        );
        assert!(!spec.required_digests.is_empty());
        for field in spec.required_digests {
            assert!(
                pred::ALL_DIGEST_FIELDS.contains(field),
                "{field} not in declared digest fields"
            );
        }
        let doc = pred::fixture_document(spec);
        let parsed_spec = pred::validate_document(&doc).expect("valid predicate document");
        assert_eq!(parsed_spec.predicate_type, spec.predicate_type);
        schema_validate::validate_file(&repo_root().join(spec.schema_file), &doc)
            .unwrap_or_else(|errors| panic!("{}: {errors:?}", spec.schema_file));
        let predicate = doc.get("predicate").and_then(Json::as_obj).unwrap();
        assert_eq!(predicate.len(), spec.required_digests.len());
    }
    // The evidence-projection statement uses a predicate type in this namespace.
    assert_eq!(
        ep::PREDICATE_TYPE,
        format!(
            "{}{}",
            pred::PREDICATE_NAMESPACE_BASE,
            ep::PREDICATE_LOCAL_NAME
        )
    );
    assert!(pred::find_spec(ep::PREDICATE_TYPE).is_some());
}

#[test]
fn namespace_control_and_strict_field_validation_refuse_fail_closed() {
    let formal = pred::find_spec("https://tekmerion.dev/predicates/formal-proof/v1").unwrap();
    let base = pred::fixture_document(formal);

    let cases = [
        (
            "https://tekmerion.dev/predicates/unknown/v1",
            "PredicateTypeUnknown",
        ),
        (
            "http://tekmerion.dev/predicates/formal-proof/v1",
            "PredicateNamespaceInvalid",
        ),
        (
            "https://evil.example/predicates/formal-proof/v1",
            "PredicateNamespaceInvalid",
        ),
        (
            "https://tekmerion.dev/predicates/formal-proof/v1/extra",
            "PredicateTypeUnknown",
        ),
        (
            "https://tekmerion.dev/predicates/Formal-Proof/v1",
            "PredicateTypeUnknown",
        ),
        (
            "https://tekmerion.dev/predicates/formal-proof/v2",
            "PredicateTypeUnknown",
        ),
    ];
    for (uri, expected) in cases {
        let mut doc = base.clone();
        doc.as_obj_mut()
            .unwrap()
            .insert("predicateType".to_string(), Json::Str(uri.to_string()));
        let error = pred::validate_document(&doc).expect_err(uri);
        assert_eq!(error.code, expected, "uri {uri}");
        assert!(pred::parse_predicate_type(uri).is_err());
    }

    // Missing required digest.
    let mut doc = base.clone();
    doc.as_obj_mut()
        .unwrap()
        .get_mut("predicate")
        .and_then(Json::as_obj_mut)
        .unwrap()
        .remove("theorem_digest");
    assert_eq!(
        pred::validate_document(&doc)
            .expect_err("missing digest")
            .code,
        "PredicateDigestMissing"
    );

    // Invalid digest value and uppercase digest.
    for value in ["zz".to_string(), "A".repeat(64)] {
        let mut doc = base.clone();
        doc.as_obj_mut()
            .unwrap()
            .get_mut("predicate")
            .and_then(Json::as_obj_mut)
            .unwrap()
            .insert("theorem_digest".to_string(), Json::Str(value));
        assert_eq!(
            pred::validate_document(&doc).expect_err("bad digest").code,
            "PredicateDigestInvalid"
        );
    }

    // Unknown predicate field.
    let mut doc = base.clone();
    doc.as_obj_mut()
        .unwrap()
        .get_mut("predicate")
        .and_then(Json::as_obj_mut)
        .unwrap()
        .insert("extra_digest".to_string(), Json::Str("a".repeat(64)));
    assert_eq!(
        pred::validate_document(&doc).expect_err("extra field").code,
        "PredicateFieldUnknown"
    );

    // Wrong document schema.
    let mut doc = base;
    doc.as_obj_mut().unwrap().insert(
        "schema".to_string(),
        Json::Str("tekmerion.in-toto-predicate/2".to_string()),
    );
    assert_eq!(
        pred::validate_document(&doc).expect_err("schema").code,
        "PredicateDocumentSchema"
    );
}

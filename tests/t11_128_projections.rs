//! T11.128.3 tests: canonical evidence model, deterministic DSSE/in-toto/SARIF
//! projections, lossless round-trips, DSSE PAE/base64url, HMAC fixture signing
//! and tamper/malformed/unknown-field refusals.

use std::path::PathBuf;
use std::process::Command;

use tekmerion::tools::evidence_projection as ep;
use tekmerion::tools::json::{self, Json};
use tekmerion::tools::schema_validate;

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn schema(name: &str) -> PathBuf {
    repo_root().join("schemas").join(name)
}

fn validate_schema(name: &str, doc: &Json) {
    schema_validate::validate_file(&schema(name), doc).unwrap_or_else(|errors| {
        panic!("{name} schema failures: {errors:?}");
    });
}

#[test]
fn report_and_all_documents_validate_and_cli_matches() {
    let report = ep::build_report().expect("report");
    validate_schema("tekmerion.evidence-projections.v1.json", &report);
    assert_eq!(report.get_str("schema"), Some(ep::SCHEMA));
    assert_eq!(report.get_str("task"), Some(ep::TASK));
    assert_eq!(
        report
            .get("roundtrip_summary")
            .and_then(|s| s.get_bool("all_lossless_deterministic")),
        Some(true)
    );
    let refusal = report.get("refusal_summary").expect("refusal summary");
    assert_eq!(refusal.get_bool("all_refused"), Some(true));
    assert_eq!(refusal.get_u64("cases"), refusal.get_u64("refused"));

    let model = ep::fixture_model();
    model.validate().expect("fixture model valid");
    let model_json = model.to_json();
    validate_schema("tekmerion.canonical-evidence.v1.json", &model_json);
    let statement = model.to_in_toto_statement();
    validate_schema("tekmerion.in-toto-statement.v1.json", &statement);
    let sarif = model.to_sarif();
    validate_schema("tekmerion.sarif-log.v1.json", &sarif);
    let key = ep::fixture_key();
    let envelope = model
        .sign_dsse(&key.key_id, &key.key_bytes)
        .expect("signed envelope");
    validate_schema("tekmerion.dsse-envelope.v1.json", &envelope);

    let second = ep::build_report().expect("report again");
    assert_eq!(json::encode(&report), json::encode(&second));
    let output = Command::new(env!("CARGO_BIN_EXE_t11_128"))
        .args(["evidence-projections", "--json"])
        .current_dir(repo_root())
        .output()
        .expect("cli");
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let parsed = json::parse_exact(&output.stdout).expect("cli json");
    validate_schema("tekmerion.evidence-projections.v1.json", &parsed);
    assert_eq!(json::encode(&report), json::encode(&parsed));
}

#[test]
fn canonical_model_digest_and_projection_roundtrips_are_lossless_and_deterministic() {
    let model = ep::fixture_model();
    let canonical = model.canonical_json();
    assert_eq!(model.canonical_json(), canonical);
    assert_eq!(
        model.digest(),
        tekmerion::tools::sha256::hex(canonical.as_bytes())
    );
    assert_eq!(
        ep::CanonicalEvidence::from_json(&model.to_json()).expect("model parse"),
        model
    );

    // in-toto statement round-trip and deterministic bytes.
    let statement = model.to_in_toto_statement();
    assert_eq!(statement.get_str("_type"), Some(ep::INTOTO_STATEMENT_TYPE));
    assert_eq!(statement.get_str("predicateType"), Some(ep::PREDICATE_TYPE));
    assert_eq!(
        ep::CanonicalEvidence::from_in_toto_statement(&statement).expect("statement parse"),
        model
    );
    let again = model.to_in_toto_statement();
    assert_eq!(json::encode(&statement), json::encode(&again));

    // DSSE envelope carries exact canonical statement bytes and verifies.
    let key = ep::fixture_key();
    let keys = vec![key.clone()];
    let envelope = model.sign_dsse(&key.key_id, &key.key_bytes).expect("sign");
    let envelope_again = model
        .sign_dsse(&key.key_id, &key.key_bytes)
        .expect("sign again");
    assert_eq!(json::encode(&envelope), json::encode(&envelope_again));
    let payload = ep::verify_dsse_payload(&envelope, &keys).expect("verify");
    assert_eq!(payload, json::encode(&statement).into_bytes());
    assert_eq!(
        ep::CanonicalEvidence::from_dsse(&envelope, &keys).expect("dsse parse"),
        model
    );

    // SARIF log round-trip and deterministic bytes.
    let sarif = model.to_sarif();
    let sarif_again = model.to_sarif();
    assert_eq!(json::encode(&sarif), json::encode(&sarif_again));
    assert_eq!(sarif.get_str("version"), Some(ep::SARIF_VERSION));
    assert_eq!(
        ep::CanonicalEvidence::from_sarif(&sarif).expect("sarif parse"),
        model
    );
    let results = sarif
        .get("runs")
        .and_then(Json::as_array)
        .and_then(|runs| runs.first())
        .and_then(|run| run.get("results"))
        .and_then(Json::as_array)
        .expect("sarif results");
    assert!(!results.is_empty());
    for result in results {
        assert!(result.get_str("ruleId").is_some());
        assert!(result.get_str("level").is_some());
        assert!(result.get("message").is_some());
        assert!(result.get("locations").is_some());
        assert!(result.get("properties").is_some());
    }
}

#[test]
fn dsse_pae_base64url_and_signature_tamper_refusals() {
    // DSSE PAE exact bytes.
    assert_eq!(
        ep::dsse_pae("application/vnd.in-toto+json", b"hello"),
        b"DSSEv1 28 application/vnd.in-toto+json 5 hello".to_vec()
    );
    // base64url canonical vectors and strict decode.
    assert_eq!(ep::base64url_encode(b"foobar"), "Zm9vYmFy");
    assert_eq!(ep::base64url_encode(&[0xfb, 0xff]), "-_8");
    assert_eq!(ep::base64url_decode("Zm9vYmFy").expect("decode"), b"foobar");
    assert_eq!(
        ep::base64url_decode("-_8").expect("decode"),
        vec![0xfb, 0xff]
    );
    assert!(ep::base64url_decode("Zg==").is_err());
    assert!(ep::base64url_decode("!!!").is_err());

    let model = ep::fixture_model();
    let key = ep::fixture_key();
    let keys = vec![key.clone()];
    let envelope = model.sign_dsse(&key.key_id, &key.key_bytes).expect("sign");

    // Tampered payload, tampered signature, unsigned, unknown key, wrong
    // payloadType and malformed base64 are all refused.
    let mut tampered = envelope.clone();
    let payload = tampered.get_str("payload").unwrap_or("").to_string();
    let mut chars: Vec<char> = payload.chars().collect();
    if let Some(first) = chars.first_mut() {
        *first = if *first == 'A' { 'B' } else { 'A' };
    }
    let altered: String = chars.into_iter().collect();
    tampered
        .as_obj_mut()
        .unwrap()
        .insert("payload".to_string(), Json::Str(altered));
    let error = ep::verify_dsse_payload(&tampered, &keys).expect_err("payload tamper");
    assert_eq!(error.code, "DsseInvalidSignature");

    let mut tampered = envelope.clone();
    let zero_sig = ep::base64url_encode(&[0u8; 32]);
    tampered
        .as_obj_mut()
        .unwrap()
        .get_mut("signatures")
        .and_then(Json::as_array_mut)
        .and_then(|items| items.first_mut())
        .and_then(Json::as_obj_mut)
        .unwrap()
        .insert("sig".to_string(), Json::Str(zero_sig));
    assert_eq!(
        ep::verify_dsse_payload(&tampered, &keys)
            .expect_err("sig tamper")
            .code,
        "DsseInvalidSignature"
    );

    let mut unsigned = envelope.clone();
    unsigned.as_obj_mut().unwrap().remove("signatures");
    assert_eq!(
        ep::verify_dsse_payload(&unsigned, &keys)
            .expect_err("unsigned")
            .code,
        "DsseUnsigned"
    );

    let mut unknown_key = envelope.clone();
    unknown_key
        .as_obj_mut()
        .unwrap()
        .get_mut("signatures")
        .and_then(Json::as_array_mut)
        .and_then(|items| items.first_mut())
        .and_then(Json::as_obj_mut)
        .unwrap()
        .insert("keyid".to_string(), Json::Str("unknown".to_string()));
    assert_eq!(
        ep::verify_dsse_payload(&unknown_key, &keys)
            .expect_err("unknown key")
            .code,
        "DsseUnknownKey"
    );

    let mut wrong_type = envelope.clone();
    wrong_type.as_obj_mut().unwrap().insert(
        "payloadType".to_string(),
        Json::Str("application/json".to_string()),
    );
    assert_eq!(
        ep::verify_dsse_payload(&wrong_type, &keys)
            .expect_err("payload type")
            .code,
        "DssePayloadType"
    );

    let mut malformed = envelope.clone();
    malformed
        .as_obj_mut()
        .unwrap()
        .insert("payload".to_string(), Json::Str("!!!".to_string()));
    assert_eq!(
        ep::verify_dsse_payload(&malformed, &keys)
            .expect_err("malformed payload")
            .code,
        "DsseMalformed"
    );

    let mut extra = envelope;
    extra
        .as_obj_mut()
        .unwrap()
        .insert("extra".to_string(), Json::Bool(true));
    assert_eq!(
        ep::verify_dsse_payload(&extra, &keys)
            .expect_err("unknown field")
            .code,
        "UnknownField"
    );
}

#[test]
fn malformed_statement_and_sarif_and_unknown_fields_are_refused() {
    let model = ep::fixture_model();

    let mut statement = model.to_in_toto_statement();
    statement
        .as_obj_mut()
        .unwrap()
        .insert("_type".to_string(), Json::Str("wrong".to_string()));
    assert_eq!(
        ep::CanonicalEvidence::from_in_toto_statement(&statement)
            .expect_err("bad statement type")
            .code,
        "InTotoStatementType"
    );

    let mut statement = model.to_in_toto_statement();
    statement
        .as_obj_mut()
        .unwrap()
        .insert("extra".to_string(), Json::Bool(true));
    assert_eq!(
        ep::CanonicalEvidence::from_in_toto_statement(&statement)
            .expect_err("unknown statement field")
            .code,
        "UnknownField"
    );

    let mut sarif = model.to_sarif();
    sarif
        .as_obj_mut()
        .unwrap()
        .insert("version".to_string(), Json::Str("2.0.0".to_string()));
    assert_eq!(
        ep::CanonicalEvidence::from_sarif(&sarif)
            .expect_err("bad sarif version")
            .code,
        "SarifVersion"
    );

    let mut sarif = model.to_sarif();
    sarif
        .as_obj_mut()
        .unwrap()
        .insert("extra".to_string(), Json::Bool(true));
    assert_eq!(
        ep::CanonicalEvidence::from_sarif(&sarif)
            .expect_err("unknown sarif field")
            .code,
        "UnknownField"
    );

    let mut model_json = model.to_json();
    model_json
        .as_obj_mut()
        .unwrap()
        .insert("extra".to_string(), Json::Bool(true));
    assert_eq!(
        ep::CanonicalEvidence::from_json(&model_json)
            .expect_err("unknown model field")
            .code,
        "UnknownField"
    );
}

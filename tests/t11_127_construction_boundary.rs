//! T11.127.3 tests: declared construction boundary, frozen primitives,
//! discovery logs, recorded forward-Montgomery bridge violation and
//! fail-closed refusals.

use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;
use std::process::Command;

use tekmerion::tools::construction_boundary as cb;
use tekmerion::tools::json::{self, Json};
use tekmerion::tools::schema_validate;

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn schema_path() -> PathBuf {
    repo_root().join("schemas/tekmerion.construction-boundary.v1.json")
}

fn default_doc() -> Json {
    cb::default_declaration()
}

fn obj_mut(doc: &mut Json) -> &mut BTreeMap<String, Json> {
    doc.as_obj_mut().expect("object")
}

fn array_mut<'a>(doc: &'a mut Json, key: &str) -> &'a mut Vec<Json> {
    doc.as_obj_mut()
        .expect("object")
        .get_mut(key)
        .expect("array field")
        .as_array_mut()
        .expect("array")
}

fn validate_ok(doc: &Json) -> cb::BoundarySummary {
    cb::validate_document_schema(doc, &schema_path()).expect("schema");
    cb::validate_declaration(doc).expect("boundary declaration")
}

#[test]
fn committed_declaration_matches_default_and_validates() {
    let doc = default_doc();
    let summary = validate_ok(&doc);
    assert_eq!(summary.primitive_count, cb::FROZEN_PRIMITIVES.len());
    assert_eq!(summary.frozen_primitive_count, cb::FROZEN_PRIMITIVES.len());
    assert_eq!(summary.discovered_capability_count, 1);
    assert_eq!(summary.recorded_violation_count, 2);
    assert!(cb::summary_line(&summary).starts_with("construction_boundary: OK"));
    let log = doc.get_array("capabilities").unwrap()[0]
        .get("discovery_log")
        .unwrap();
    assert_eq!(
        log.get_str("origin_kind"),
        Some("generalised_from_constructed_examples")
    );
    assert!(log.get_str("origin").unwrap_or("").contains("constructed"));
    assert!(log
        .get_str("kernel_theorem_status")
        .unwrap_or("")
        .contains("HOL replay"));

    let committed_path = repo_root().join("research/construction-boundary.json");
    let committed_text = fs::read_to_string(&committed_path).expect("committed declaration");
    let committed = json::parse(committed_text.as_bytes()).expect("json");
    validate_ok(&committed);
    assert_eq!(json::encode(&doc), json::encode(&committed));
    cb::validate_bridge_resolution(&repo_root(), &committed).expect("bridge resolution");
    let bridge_text = fs::read_to_string(repo_root().join("tools/bridge_fwd_mont.ml"))
        .expect("read bridge source");
    assert!(
        !bridge_text.contains("FWD_WC_TEL_2"),
        "stale token in bridge"
    );
    assert!(
        !bridge_text.contains("FWD_WC_TEL_3"),
        "stale token in bridge"
    );

    let summary_from_file = cb::validate_declaration_file(&committed_path).expect("file");
    assert_eq!(summary_from_file, summary);

    let out = Command::new(env!("CARGO_BIN_EXE_t11_127"))
        .args(["construction-boundary", "--check"])
        .current_dir(&repo_root())
        .output()
        .expect("run cli");
    assert!(out.status.success());
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(
        stdout.contains("construction_boundary: OK primitives=11"),
        "{stdout}"
    );
    assert!(stdout.contains("recorded_violations=2"), "{stdout}");

    let json_out = Command::new(env!("CARGO_BIN_EXE_t11_127"))
        .args(["construction-boundary", "--json"])
        .current_dir(&repo_root())
        .output()
        .expect("run cli json");
    assert!(json_out.status.success());
    let parsed = json::parse(&json_out.stdout).expect("cli json");
    schema_validate::validate_file(&schema_path(), &parsed).expect("cli document schema");
    assert_eq!(json::encode(&doc), json::encode(&parsed));
}

#[test]
fn refuses_missing_unknown_and_domain_specific_primitives() {
    // Missing frozen primitive.
    let mut doc = default_doc();
    {
        let primitives = array_mut(&mut doc, "primitives");
        let index = primitives
            .iter()
            .position(|item| item.get_str("id") == Some("kernel"))
            .unwrap();
        primitives.remove(index);
    }
    let error = cb::validate_declaration(&doc).unwrap_err();
    assert!(
        matches!(error, cb::BoundaryError::UndeclaredFrozenPrimitive { .. }),
        "{error}"
    );

    // Unknown primitive.
    let mut doc = default_doc();
    {
        let primitives = array_mut(&mut doc, "primitives");
        primitives.push(Json::object([
            ("id", Json::Str("mystery_algorithm".to_string())),
            ("category", Json::Str("general_algorithm".to_string())),
            ("written_once", Json::Bool(true)),
            ("domain_content", Json::Bool(false)),
            ("rationale", Json::Str("not frozen".to_string())),
        ]));
    }
    let error = cb::validate_declaration(&doc).unwrap_err();
    assert!(
        matches!(error, cb::BoundaryError::UnknownPrimitive { .. }),
        "{error}"
    );

    // Explicit disallowed id.
    let mut doc = default_doc();
    {
        let primitives = array_mut(&mut doc, "primitives");
        primitives.push(Json::object([
            ("id", Json::Str("fwd_wc_tel_2".to_string())),
            ("category", Json::Str("general_algorithm".to_string())),
            ("written_once", Json::Bool(true)),
            ("domain_content", Json::Bool(false)),
            ("rationale", Json::Str("chain helper".to_string())),
        ]));
    }
    let error = cb::validate_declaration(&doc).unwrap_err();
    assert!(
        matches!(error, cb::BoundaryError::DomainSpecificPrimitive { .. }),
        "{error}"
    );

    // Domain-specific token in primitive id.
    let mut doc = default_doc();
    {
        let primitives = array_mut(&mut doc, "primitives");
        primitives.push(Json::object([
            ("id", Json::Str("montgomery_carry_strategy".to_string())),
            ("category", Json::Str("general_algorithm".to_string())),
            ("written_once", Json::Bool(true)),
            ("domain_content", Json::Bool(false)),
            ("rationale", Json::Str("domain helper".to_string())),
        ]));
    }
    let error = cb::validate_declaration(&doc).unwrap_err();
    assert!(
        matches!(error, cb::BoundaryError::DomainSpecificPrimitive { .. }),
        "{error}"
    );

    // Domain content flag true.
    let mut doc = default_doc();
    {
        let primitives = array_mut(&mut doc, "primitives");
        primitives[0]
            .as_obj_mut()
            .unwrap()
            .insert("domain_content".to_string(), Json::Bool(true));
    }
    let error = cb::validate_declaration(&doc).unwrap_err();
    assert!(
        matches!(error, cb::BoundaryError::WrongValue { .. }),
        "{error}"
    );

    // written_once false.
    let mut doc = default_doc();
    {
        let primitives = array_mut(&mut doc, "primitives");
        primitives[0]
            .as_obj_mut()
            .unwrap()
            .insert("written_once".to_string(), Json::Bool(false));
    }
    let error = cb::validate_declaration(&doc).unwrap_err();
    assert!(
        matches!(error, cb::BoundaryError::WrongValue { .. }),
        "{error}"
    );

    // Disallowed category.
    let mut doc = default_doc();
    {
        let primitives = array_mut(&mut doc, "primitives");
        primitives[0].as_obj_mut().unwrap().insert(
            "category".to_string(),
            Json::Str("family_specific_strategy".to_string()),
        );
    }
    let error = cb::validate_declaration(&doc).unwrap_err();
    assert!(matches!(
        error,
        cb::BoundaryError::DisallowedCategory { .. }
    ));
}

#[test]
fn refuses_bad_discovery_logs_and_cycles() {
    // Missing discovery log.
    let mut doc = default_doc();
    {
        let capabilities = array_mut(&mut doc, "capabilities");
        capabilities[0]
            .as_obj_mut()
            .unwrap()
            .remove("discovery_log");
    }
    let error = cb::validate_declaration(&doc).unwrap_err();
    assert!(matches!(
        error,
        cb::BoundaryError::MissingDiscoveryLog { .. }
    ));

    // Capability not at discovered level.
    let mut doc = default_doc();
    {
        let capabilities = array_mut(&mut doc, "capabilities");
        capabilities[0].as_obj_mut().unwrap().insert(
            "construction_level".to_string(),
            Json::Str("declared_primitive".to_string()),
        );
    }
    let error = cb::validate_declaration(&doc).unwrap_err();
    assert!(
        matches!(error, cb::BoundaryError::WrongValue { .. }),
        "{error}"
    );

    // human_proof_leakage true.
    let mut doc = default_doc();
    {
        let capabilities = array_mut(&mut doc, "capabilities");
        let log = capabilities[0]
            .as_obj_mut()
            .unwrap()
            .get_mut("discovery_log")
            .unwrap()
            .as_obj_mut()
            .unwrap();
        log.insert("human_proof_leakage".to_string(), Json::Bool(true));
    }
    let error = cb::validate_declaration(&doc).unwrap_err();
    assert!(matches!(
        error,
        cb::BoundaryError::DiscoveryLogInvalid { .. }
    ));

    // missing origin_kind in the discovery log.
    let mut doc = default_doc();
    {
        let capabilities = array_mut(&mut doc, "capabilities");
        let log = capabilities[0]
            .as_obj_mut()
            .unwrap()
            .get_mut("discovery_log")
            .unwrap()
            .as_obj_mut()
            .unwrap();
        log.remove("origin_kind");
    }
    assert!(cb::validate_declaration(&doc).is_err());

    // Evidence receipt outside research/receipts.
    let mut doc = default_doc();
    {
        let capabilities = array_mut(&mut doc, "capabilities");
        let log = capabilities[0]
            .as_obj_mut()
            .unwrap()
            .get_mut("discovery_log")
            .unwrap()
            .as_obj_mut()
            .unwrap();
        log.insert(
            "evidence_receipt".to_string(),
            Json::Str("elsewhere/receipt.md".to_string()),
        );
    }
    let error = cb::validate_declaration(&doc).unwrap_err();
    assert!(matches!(
        error,
        cb::BoundaryError::DiscoveryLogInvalid { .. }
    ));

    // Unknown construction-step primitive.
    let mut doc = default_doc();
    {
        let capabilities = array_mut(&mut doc, "capabilities");
        let log = capabilities[0]
            .as_obj_mut()
            .unwrap()
            .get_mut("discovery_log")
            .unwrap()
            .as_obj_mut()
            .unwrap();
        let steps = log
            .get_mut("construction_steps")
            .unwrap()
            .as_array_mut()
            .unwrap();
        steps[0].as_obj_mut().unwrap().insert(
            "primitive".to_string(),
            Json::Str("unknown_primitive".to_string()),
        );
    }
    let error = cb::validate_declaration(&doc).unwrap_err();
    assert!(matches!(
        error,
        cb::BoundaryError::UnknownDiscoveryStepPrimitive { .. }
    ));

    // Cyclic/self reference.
    let mut doc = default_doc();
    {
        let capabilities = array_mut(&mut doc, "capabilities");
        let log = capabilities[0]
            .as_obj_mut()
            .unwrap()
            .get_mut("discovery_log")
            .unwrap()
            .as_obj_mut()
            .unwrap();
        let steps = log
            .get_mut("construction_steps")
            .unwrap()
            .as_array_mut()
            .unwrap();
        steps[0].as_obj_mut().unwrap().insert(
            "primitive".to_string(),
            Json::Str("weighted_carry_telescope".to_string()),
        );
    }
    let error = cb::validate_declaration(&doc).unwrap_err();
    assert!(matches!(error, cb::BoundaryError::DiscoveryCycle { .. }));

    // Missing construction level.
    let mut doc = default_doc();
    {
        let levels = array_mut(&mut doc, "construction_levels");
        levels.retain(|item| item.get_str("level") != Some("discovered"));
    }
    let error = cb::validate_declaration(&doc).unwrap_err();
    assert!(matches!(
        error,
        cb::BoundaryError::MissingConstructionLevel { .. }
    ));
}

#[test]
fn refuses_unrecorded_or_planless_bridge_violations_and_schema_drift() {
    // Wrong status.
    let mut doc = default_doc();
    {
        let violations = array_mut(&mut doc, "recorded_boundary_violations");
        violations[0]
            .as_obj_mut()
            .unwrap()
            .insert("status".to_string(), Json::Str("accepted".to_string()));
    }
    let error = cb::validate_declaration(&doc).unwrap_err();
    assert!(matches!(
        error,
        cb::BoundaryError::RecordedViolationInvalid { .. }
    ));

    // Empty removal plan.
    let mut doc = default_doc();
    {
        let violations = array_mut(&mut doc, "recorded_boundary_violations");
        violations[0]
            .as_obj_mut()
            .unwrap()
            .insert("removal_plan".to_string(), Json::Str("".to_string()));
    }
    let error = cb::validate_declaration(&doc).unwrap_err();
    assert!(matches!(
        error,
        cb::BoundaryError::RecordedViolationInvalid { .. }
    ));

    // Missing bridge path violation.
    let mut doc = default_doc();
    {
        let violations = array_mut(&mut doc, "recorded_boundary_violations");
        violations[0]
            .as_obj_mut()
            .unwrap()
            .insert("path".to_string(), Json::Str("some/other.ml".to_string()));
        violations[1]
            .as_obj_mut()
            .unwrap()
            .insert("path".to_string(), Json::Str("some/other.ml".to_string()));
    }
    let error = cb::validate_declaration(&doc).unwrap_err();
    assert!(matches!(
        error,
        cb::BoundaryError::MissingRequiredViolation { .. }
    ));

    // Schema drift: wrong task is rejected by both schema and checker.
    let mut doc = default_doc();
    obj_mut(&mut doc).insert("task".to_string(), Json::Str("T11.999.9".to_string()));
    assert!(cb::validate_document_schema(&doc, &schema_path()).is_err());
    assert!(cb::validate_declaration(&doc).is_err());

    // Schema validation catches a missing required top-level field.
    let mut doc = default_doc();
    obj_mut(&mut doc).remove("scope");
    assert!(cb::validate_document_schema(&doc, &schema_path()).is_err());

    // Schema const violation is caught by schema validate.
    let mut doc = default_doc();
    obj_mut(&mut doc).insert("schema".to_string(), Json::Str("bad/1".to_string()));
    assert!(cb::validate_document_schema(&doc, &schema_path()).is_err());
}

#[test]
fn resolved_bridge_entries_pass_and_stale_or_present_tokens_fail() {
    let root = repo_root();
    let doc = default_doc();
    cb::validate_declaration(&doc).expect("default declaration");
    cb::validate_bridge_resolution(&root, &doc).expect("resolved bridge tokens absent");

    // A resolved entry missing its resolution evidence fails declaration validation.
    let mut missing_resolution = default_doc();
    {
        let violations = array_mut(&mut missing_resolution, "recorded_boundary_violations");
        violations[0].as_obj_mut().unwrap().remove("resolution");
    }
    let error = cb::validate_declaration(&missing_resolution).unwrap_err();
    assert!(
        matches!(error, cb::BoundaryError::RecordedViolationInvalid { .. }),
        "{error}"
    );

    // Reverting a resolved entry to a pending status while the bridge already
    // lacks the tokens is a stale pending violation and fails closed.
    let mut stale_pending = default_doc();
    {
        let violations = array_mut(&mut stale_pending, "recorded_boundary_violations");
        violations[0].as_obj_mut().unwrap().insert(
            "status".to_string(),
            Json::Str("recorded_wrong_side_of_boundary".to_string()),
        );
    }
    cb::validate_declaration(&stale_pending).expect("pending shape is syntactically valid");
    let error = cb::validate_bridge_resolution(&root, &stale_pending).unwrap_err();
    assert!(
        matches!(error, cb::BoundaryError::StalePendingViolation { .. }),
        "{error}"
    );

    // A bridge source that still contains a tracked token fails a resolved entry.
    let tmp = std::env::temp_dir().join(format!(
        "tekmerion-construction-boundary-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir_all(tmp.join("tools")).unwrap();
    fs::write(
        tmp.join("tools/bridge_fwd_mont.ml"),
        "let FWD_WC_TEL_2 = prove (True)",
    )
    .unwrap();
    let error = cb::validate_bridge_resolution(&tmp, &doc).unwrap_err();
    assert!(
        matches!(error, cb::BoundaryError::StaleResolvedViolation { .. }),
        "{error}"
    );
    let _ = fs::remove_dir_all(&tmp);
}

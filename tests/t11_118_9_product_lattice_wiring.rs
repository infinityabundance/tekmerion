//! T11.118.9 tests: product-lattice recognition adapter wiring into the shared
//! Montgomery construction path and typed v4 contract derivation.
//!
//! All fixtures are committed dev-corpus inputs; no proof tree, HOL build,
//! reserve spend or Python invocation occurs.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use tekmerion::tools::arith_derive::{
    derive_v4_mont_contract, parse_product_lattice_recognition, recognize_decoded_instructions,
    validate_v4_mont_derivation, DecodedInstruction, LatticeKind, MontBounds, MontCorrection,
    MontEqualityForm, MontGuard, MontOperation, MontOutputContract, ProductLatticeRecognition,
    V4MontRefusal,
};
use tekmerion::tools::product_lattice_wiring as wiring;
use tekmerion::tools::py_json::{self, J};
use tekmerion::tools::sha256;
use tekmerion::tools::v4_mont_contract as v4;

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn fixture_root() -> PathBuf {
    repo_root().join("research/dev-corpus/product-lattice")
}

fn jint(value: &J, key: &str) -> i64 {
    value
        .get(key)
        .and_then(J::as_i64)
        .unwrap_or_else(|| panic!("missing integer field {key}"))
}

fn find_row<'a>(rows: &'a [J], path: &str) -> &'a J {
    rows.iter()
        .find(|row| row.get("path").and_then(J::as_str) == Some(path))
        .unwrap_or_else(|| panic!("missing report row {path}"))
}

#[test]
fn wiring_report_lowers_every_recognized_fixture_and_preserves_refusals() {
    let root = repo_root();
    let report = wiring::build_report(&root, Path::new(wiring::DEFAULT_FIXTURE_ROOT))
        .expect("wiring report");
    assert_eq!(
        report.get("schema").and_then(J::as_str),
        Some(wiring::SCHEMA)
    );
    assert_eq!(report.get("task").and_then(J::as_str), Some(wiring::TASK));
    assert_eq!(report.get("rule").and_then(J::as_str), Some(wiring::RULE));
    let counts = report.get("counts").unwrap();
    assert_eq!(jint(counts, "fixtures"), 23);
    assert_eq!(jint(counts, "recognized"), 9);
    assert_eq!(jint(counts, "refused"), 14);
    assert_eq!(jint(counts, "wired"), 9);
    let operations = counts.get("operations").unwrap();
    assert_eq!(jint(operations, "montmul"), 7);
    assert_eq!(jint(operations, "montsqr"), 2);
    assert_eq!(operations.as_obj().unwrap().len(), 2);

    let rows = report.get("rows").and_then(J::as_arr).unwrap();
    assert_eq!(rows.len(), 23);
    for row in rows {
        match row.get("status").and_then(J::as_str).unwrap() {
            "recognized" => {
                let wiring_row = row.get("wiring").expect("wiring object");
                assert_eq!(
                    wiring_row.get("status").and_then(J::as_str),
                    Some("wired"),
                    "recognised row must wire into the shared core"
                );
                let operation = wiring_row.get("operation").and_then(J::as_str).unwrap();
                assert!(matches!(operation, "montmul" | "montsqr"));
                assert_eq!(
                    wiring_row.get("contract_guard").and_then(J::as_str),
                    Some("guarded")
                );
                assert_eq!(
                    wiring_row.get("contract_equality").and_then(J::as_str),
                    Some("canonical")
                );
                assert_eq!(
                    wiring_row.get("contract_correction").and_then(J::as_str),
                    Some("conditional-subtract")
                );
                let obligations = wiring_row.get("obligations").and_then(J::as_arr).unwrap();
                let tokens: Vec<&str> = obligations.iter().filter_map(J::as_str).collect();
                assert_eq!(tokens, vec!["guarded", "canonical", "bounds", "correction"]);
                assert!(wiring_row.get("local_ir").and_then(J::as_str).is_some());
                assert!(wiring_row.get("quotient_ir").and_then(J::as_str).is_some());
                assert_eq!(jint(wiring_row, "correction_branches"), 2);
                assert_eq!(
                    wiring_row
                        .get("local_relation_present")
                        .and_then(J::as_bool),
                    Some(true)
                );
            }
            "refused" => {
                let adapter = row.get("adapter_refusal").expect("adapter refusal");
                let code = adapter.get("code").and_then(J::as_str).unwrap();
                assert!(!code.is_empty());
                assert!(
                    row.get("recognizer_refusal").is_some(),
                    "recogniser refusal must be preserved, not relabelled"
                );
            }
            other => panic!("unexpected row status {other}"),
        }
    }

    // Fixture manifest digests match the bytes on disk.
    let fixtures = report.get("fixtures").and_then(J::as_arr).unwrap();
    assert_eq!(fixtures.len(), 23);
    for fixture in fixtures {
        let rel = fixture.get("path").and_then(J::as_str).unwrap();
        let bytes = fs::read(root.join(rel)).unwrap();
        assert_eq!(jint(fixture, "bytes") as usize, bytes.len());
        assert_eq!(
            fixture.get("sha256").and_then(J::as_str),
            Some(sha256::hex(&bytes).as_str())
        );
    }

    // Deterministic output.
    let again = wiring::build_report(&root, Path::new(wiring::DEFAULT_FIXTURE_ROOT))
        .expect("wiring report repeat");
    assert_eq!(report.dumps_canonical(true), again.dumps_canonical(true));
}

#[test]
fn adapter_maps_shape_only_and_refuses_mismatch_or_malformed_reports() {
    let root = repo_root();
    let rectangular = fixture_root().join("schoolbook_arm_n3.S");
    let rec = tekmerion::tools::arith_derive::recognize_product_lattice_file(&rectangular)
        .expect("rectangular fixture recognized");
    assert_eq!(rec.kind, LatticeKind::Rectangular);
    assert_eq!(rec.mont_operation(), MontOperation::MontMul);
    assert_eq!(rec.sizes.len(), 2);
    assert_eq!(rec.total_width(), 6);
    assert_eq!(
        rec.operation_checked(MontOperation::MontMul).unwrap(),
        MontOperation::MontMul
    );
    let mismatch = rec.operation_checked(MontOperation::MontSqr).unwrap_err();
    assert_eq!(mismatch.code, "LatticeOperationMismatch");

    let construction = rec.build_construction(None).expect("shared construction");
    assert_eq!(construction.operation, MontOperation::MontMul);
    assert_eq!(
        construction.contract,
        MontOperation::MontMul.preset_contract()
    );
    assert!(construction.local_relation.is_some());
    assert!(construction.local_ir().unwrap().is_some());
    assert!(construction.quotient_ir().is_ok());
    let cases = construction.correction_cases().unwrap().unwrap();
    assert_ne!(cases.keep, cases.subtract);
    // Generic positional roles only: no fixture routine, modulus or register
    // literal appears in the lowered roles.
    let roles = rec.mont_core_roles(construction.operation, construction.contract);
    assert!(roles
        .product
        .as_ref()
        .unwrap()
        .left
        .render()
        .starts_with("lattice_"));
    assert!(roles
        .product
        .as_ref()
        .unwrap()
        .right
        .as_ref()
        .unwrap()
        .render()
        .starts_with("lattice_"));
    assert!(roles.reduction.value.render().starts_with("lattice_"));

    let square = fixture_root().join("square_arm_n3.S");
    let sq = tekmerion::tools::arith_derive::recognize_product_lattice_file(&square)
        .expect("square fixture recognized");
    assert_eq!(sq.kind, LatticeKind::Square);
    assert_eq!(sq.mont_operation(), MontOperation::MontSqr);
    assert_eq!(sq.sizes.len(), 1);
    assert_eq!(
        sq.build_construction_for(
            MontOperation::MontMul,
            MontOperation::MontMul.preset_contract()
        )
        .unwrap_err()
        .code,
        "LatticeOperationMismatch"
    );
    let sq_construction = sq.build_construction(None).unwrap();
    assert_eq!(sq_construction.operation, MontOperation::MontSqr);
    assert!(sq_construction.local_relation.is_some());
    // The square arithmetic stage has one operand; the adapter role is unary.
    assert!(sq_construction
        .local_ir()
        .unwrap()
        .unwrap()
        .render()
        .contains("lattice_left"));

    // Synthetic valid recognition with a custom independent contract.
    let synthetic = J::obj([
        ("status", J::str("recognized")),
        ("arch", J::str("synthetic")),
        (
            "lattice",
            J::obj([
                ("kind", J::str("rectangular")),
                ("sizes", J::Arr(vec![J::int(2), J::int(2)])),
                ("term_count", J::int(4)),
                ("weighted_term_count", J::int(4)),
                ("product_event_count", J::int(4)),
                ("addends", J::Arr(vec![])),
            ]),
        ),
        ("schedule", J::obj([("class", J::str("schoolbook"))])),
        (
            "structure_signature",
            J::obj([("sha256", J::str("00".repeat(32)))]),
        ),
        ("instructions_decoded", J::int(12)),
    ]);
    let parsed = parse_product_lattice_recognition(&synthetic).expect("synthetic recognition");
    assert_eq!(parsed.total_width(), 4);
    let custom = MontOutputContract::new(
        MontGuard::Guarded,
        MontEqualityForm::Canonical,
        MontBounds::new(true, Some(2), true),
        MontCorrection::ConditionalSelect,
    );
    let built = parsed
        .build_construction_for(MontOperation::MontMul, custom)
        .expect("custom contract construction");
    assert_eq!(built.contract, custom);
    assert_eq!(built.operation, MontOperation::MontMul);

    // Malformed report and unknown kind / shape refusals.
    assert_eq!(
        parse_product_lattice_recognition(&J::obj([("status", J::str("recognized"))]))
            .unwrap_err()
            .code,
        "LatticeReportMalformed"
    );
    let mut wrong_kind = synthetic.clone();
    wrong_kind
        .get_mut("lattice")
        .unwrap()
        .insert("kind", J::str("hypercube"));
    assert_eq!(
        parse_product_lattice_recognition(&wrong_kind)
            .unwrap_err()
            .code,
        "UnsupportedLatticeKind"
    );
    let mut square_two_sizes = synthetic.clone();
    square_two_sizes
        .get_mut("lattice")
        .unwrap()
        .insert("kind", J::str("square"));
    assert_eq!(
        parse_product_lattice_recognition(&square_two_sizes)
            .unwrap_err()
            .code,
        "LatticeReportMalformed"
    );
    let mut bad_size = synthetic;
    bad_size
        .get_mut("lattice")
        .unwrap()
        .insert("sizes", J::Arr(vec![J::int(0), J::int(2)]));
    assert_eq!(
        parse_product_lattice_recognition(&bad_size)
            .unwrap_err()
            .code,
        "LatticeReportMalformed"
    );

    // Recogniser refusal code is preserved verbatim by the adapter.
    let refusal = J::obj([
        ("status", J::str("refused")),
        (
            "refusal",
            J::obj([
                ("code", J::str("FixtureSpecificRefusal")),
                ("detail", J::obj([("reason", J::str("kept"))])),
            ]),
        ),
    ]);
    let err = parse_product_lattice_recognition(&refusal).unwrap_err();
    assert_eq!(err.code, "FixtureSpecificRefusal");
    let real_refused = wiring::build_report(&root, Path::new(wiring::DEFAULT_FIXTURE_ROOT))
        .unwrap()
        .get("rows")
        .and_then(J::as_arr)
        .unwrap()
        .iter()
        .find(|row| row.get("status").and_then(J::as_str) == Some("refused"))
        .unwrap()
        .clone();
    let rel = real_refused.get("path").and_then(J::as_str).unwrap();
    let expected_code = real_refused
        .get("adapter_refusal")
        .and_then(|v| v.get("code"))
        .and_then(J::as_str)
        .unwrap();
    let actual = tekmerion::tools::arith_derive::recognize_product_lattice_file(&root.join(rel))
        .unwrap_err();
    assert_eq!(actual.code, expected_code);
    assert!(finding_refusal_exists(
        &report_json(&root),
        rel,
        &expected_code
    ));
    let _ = find_row(
        wiring::build_report(&root, Path::new(wiring::DEFAULT_FIXTURE_ROOT))
            .unwrap()
            .get("rows")
            .and_then(J::as_arr)
            .unwrap(),
        rel,
    );
}

fn report_json(root: &Path) -> J {
    wiring::build_report(root, Path::new(wiring::DEFAULT_FIXTURE_ROOT)).unwrap()
}

fn finding_refusal_exists(report: &J, rel: &str, code: &str) -> bool {
    report
        .get("rows")
        .and_then(J::as_arr)
        .unwrap()
        .iter()
        .find(|row| row.get("path").and_then(J::as_str) == Some(rel))
        .and_then(|row| row.get("recognizer_refusal"))
        .and_then(|refusal| refusal.get("code"))
        .and_then(J::as_str)
        == Some(code)
}

#[test]
fn v4_typed_report_derives_supported_contracts_and_refuses_uncovered_class() {
    let root = repo_root();
    let report = v4::build_report(&root).expect("v4 report");
    assert_eq!(report.get("schema").and_then(J::as_str), Some(v4::SCHEMA));
    assert_eq!(report.get("task").and_then(J::as_str), Some(v4::TASK));
    let counts = report.get("counts").unwrap();
    assert_eq!(jint(counts, "total"), 33);
    assert_eq!(jint(counts, "v4_supported"), 5);
    assert_eq!(jint(counts, "derived_validated"), 3);
    assert_eq!(jint(counts, "refused"), 2);
    let obligations = counts.get("obligations").unwrap();
    assert_eq!(jint(obligations, "bounds"), 3);
    assert_eq!(jint(obligations, "canonical"), 3);
    assert_eq!(jint(obligations, "unguarded"), 3);

    let rows = report.get("rows").and_then(J::as_arr).unwrap();
    assert_eq!(rows.len(), 33);
    let by_task = |task: &str| {
        rows.iter()
            .find(|row| row.get("task").and_then(J::as_str) == Some(task))
            .unwrap_or_else(|| panic!("missing task {task}"))
    };
    let arm_tomont = by_task("arm.bignum_tomont_p384.BIGNUM_TOMONT_P384_CORRECT");
    assert_eq!(
        arm_tomont.get("status").and_then(J::as_str),
        Some("derived_validated")
    );
    assert_eq!(
        arm_tomont.get("operation").and_then(J::as_str),
        Some("tomont")
    );
    assert_eq!(
        arm_tomont.get("matches_preset").and_then(J::as_bool),
        Some(true)
    );
    assert_eq!(jint(arm_tomont, "limb_count"), 6);
    let contract = arm_tomont.get("contract").unwrap();
    assert_eq!(contract.get("guard").and_then(J::as_str), Some("unguarded"));
    assert_eq!(
        contract.get("equality").and_then(J::as_str),
        Some("canonical")
    );
    assert_eq!(contract.get("correction").and_then(J::as_str), Some("none"));
    assert_eq!(contract.get("intermediate_below_multiple"), Some(&J::Null));
    let arm_cmul = by_task("x86.bignum_cmul_p384.BIGNUM_CMUL_P384_CORRECT");
    assert_eq!(arm_cmul.get("status").and_then(J::as_str), Some("refused"));
    assert_eq!(
        arm_cmul
            .get("refusal")
            .and_then(|r| r.get("code"))
            .and_then(J::as_str),
        Some("V4NoMontgomeryOperation")
    );
    let unsupported = by_task("arm.bignum_modinv.BIGNUM_MODINV_CORRECT");
    assert_eq!(
        unsupported.get("status").and_then(J::as_str),
        Some("not_v4_supported")
    );

    // Source digest matches the committed v4 target contracts.
    let source = report.get("source").unwrap();
    let raw = fs::read(root.join("research/axis-a/reserve-target-contracts-v4.json")).unwrap();
    assert_eq!(
        source.get("sha256").and_then(J::as_str),
        Some(sha256::hex(&raw).as_str())
    );
    assert_eq!(jint(source, "bytes") as usize, raw.len());

    // Deterministic report.
    let again = v4::build_report(&root).unwrap();
    assert_eq!(report.dumps_canonical(true), again.dumps_canonical(true));
}

#[test]
fn v4_derivation_rules_fail_closed_and_validate_shared_contract() {
    let forward = derive_v4_mont_contract(
        "forward_montgomery_conversion",
        "unguarded",
        6,
        "forward_multiply_mod_reduction",
    )
    .expect("forward derivation");
    assert_eq!(forward.operation, MontOperation::ToMont);
    assert_eq!(forward.contract, MontOperation::ToMont.preset_contract());
    assert_eq!(
        forward.obligations,
        MontOperation::ToMont.preset_contract().obligations()
    );
    assert!(validate_v4_mont_derivation(&forward).is_ok());

    let guarded = derive_v4_mont_contract(
        "fixed_width_x86_demont_inverse_mod",
        "a_lt_p",
        4,
        "montgomery_reduction",
    )
    .expect("guarded demont");
    assert_eq!(guarded.operation, MontOperation::DeMont);
    assert_eq!(guarded.contract.guard, MontGuard::Guarded);
    assert_eq!(guarded.contract.correction, MontCorrection::None);
    assert!(guarded.matches_preset);

    let unguarded = derive_v4_mont_contract(
        "fixed_width_x86_demont_inverse_mod",
        "unguarded",
        4,
        "montgomery_reduction",
    )
    .expect("unguarded demont");
    assert_eq!(unguarded.operation, MontOperation::DeAMont);
    assert_eq!(unguarded.contract.guard, MontGuard::Unguarded);
    assert_eq!(
        unguarded.contract.correction,
        MontCorrection::ConditionalSelect
    );
    assert_eq!(
        unguarded.contract.bounds.intermediate_below_multiple,
        Some(2)
    );
    assert!(validate_v4_mont_derivation(&unguarded).is_ok());

    assert_eq!(
        derive_v4_mont_contract(
            "constant_multiply_mod",
            "a_lt_p",
            6,
            "full_modular_reduction"
        ),
        Err(V4MontRefusal::NoMontgomeryOperation {
            operation_class: "constant_multiply_mod".to_string()
        })
    );
    assert!(matches!(
        derive_v4_mont_contract("unknown_class", "unguarded", 6, "x"),
        Err(V4MontRefusal::UnknownClass { .. })
    ));
    assert!(matches!(
        derive_v4_mont_contract(
            "forward_montgomery_conversion",
            "unguarded",
            0,
            "forward_multiply_mod_reduction"
        ),
        Err(V4MontRefusal::InvalidLimbCount { limb_count: 0 })
    ));
    assert!(matches!(
        derive_v4_mont_contract(
            "forward_montgomery_conversion",
            "unguarded",
            6,
            "montgomery_reduction"
        ),
        Err(V4MontRefusal::UnsupportedReductionRequirement { .. })
    ));
    assert!(matches!(
        derive_v4_mont_contract(
            "fixed_width_x86_demont_inverse_mod",
            "other_guard",
            4,
            "montgomery_reduction"
        ),
        Err(V4MontRefusal::UnsupportedGuardShape { .. })
    ));
}

fn decoded_fixture_instructions(rel: &str) -> Vec<DecodedInstruction> {
    let text = fs::read_to_string(repo_root().join(rel)).expect("fixture source");
    let mut out = Vec::new();
    for raw in text.lines() {
        let line = raw.split("//").next().unwrap_or("").trim();
        if line.is_empty() || line.starts_with('.') || line.ends_with(':') {
            continue;
        }
        if !line
            .chars()
            .next()
            .map(|c| c.is_ascii_alphabetic())
            .unwrap_or(false)
        {
            continue;
        }
        let mut parts = line.splitn(2, char::is_whitespace);
        let mnemonic = parts.next().unwrap().to_lowercase();
        let operands = parts
            .next()
            .map(tekmerion::tools::disasm::split_operands)
            .unwrap_or_default();
        out.push(DecodedInstruction { mnemonic, operands });
    }
    out
}

#[test]
fn decoded_adapter_recognizes_pure_product_and_lowers_through_shared_contract() {
    let rectangular =
        decoded_fixture_instructions("research/dev-corpus/product-lattice/schoolbook_arm_n3.S");
    let rec = recognize_decoded_instructions("arm64", &rectangular)
        .expect("decoded rectangular lattice recognized");
    assert_eq!(rec.kind, LatticeKind::Rectangular);
    assert_eq!(rec.sizes, vec![3, 3]);
    assert_eq!(rec.mont_operation(), MontOperation::MontMul);
    for operation in [MontOperation::MontMul, MontOperation::AMontMul] {
        let construction = rec
            .build_construction_for(operation, operation.preset_contract())
            .expect("shared construction");
        assert_eq!(construction.operation, operation);
        assert!(construction.local_relation.is_some());
        assert!(construction.local_ir().unwrap().is_some());
        assert!(construction.quotient_ir().is_ok());
        assert!(construction.correction_cases().unwrap().is_some());
    }
    assert_eq!(
        rec.build_construction_for(
            MontOperation::MontSqr,
            MontOperation::MontSqr.preset_contract()
        )
        .unwrap_err()
        .code,
        "LatticeOperationMismatch"
    );

    let square =
        decoded_fixture_instructions("research/dev-corpus/product-lattice/square_arm_n3.S");
    let sq = recognize_decoded_instructions("arm64", &square)
        .expect("decoded square lattice recognized");
    assert_eq!(sq.kind, LatticeKind::Square);
    assert_eq!(sq.sizes, vec![3]);
    assert_eq!(sq.mont_operation(), MontOperation::MontSqr);
    for operation in [MontOperation::MontSqr, MontOperation::AMontSqr] {
        let construction = sq
            .build_construction_for(operation, operation.preset_contract())
            .expect("shared square construction");
        assert_eq!(construction.operation, operation);
        assert!(construction.local_relation.is_some());
    }

    // The decoded-plan constructor carries an emitter plan shape through the
    // same adapter without a source text or routine literal.
    for operation in [
        MontOperation::MontMul,
        MontOperation::AMontMul,
        MontOperation::MontSqr,
        MontOperation::AMontSqr,
    ] {
        let plan = ProductLatticeRecognition::from_decoded_plan("arm64", operation, 4)
            .expect("decoded plan recognition");
        let construction = plan
            .build_construction_for(operation, operation.preset_contract())
            .expect("decoded plan lowers");
        assert_eq!(construction.operation, operation);
        assert!(construction.local_relation.is_some());
        assert!(construction.local_ir().unwrap().is_some());
        assert!(construction.quotient_ir().is_ok());
    }
    assert_eq!(
        ProductLatticeRecognition::from_decoded_plan("arm64", MontOperation::ToMont, 4)
            .unwrap_err()
            .code,
        "UnsupportedLatticeOperation"
    );
    assert_eq!(
        ProductLatticeRecognition::from_decoded_plan("arm64", MontOperation::MontMul, 0)
            .unwrap_err()
            .code,
        "LatticeReportMalformed"
    );
}

#[test]
fn v4_emission_and_eligibility_validate_against_shared_mont_output_contract() {
    let root = repo_root();
    let report = v4::build_report(&root).expect("v4 report");
    let report_rows = report.get("rows").and_then(J::as_arr).unwrap();
    let raw = fs::read_to_string(root.join("research/axis-a/reserve-target-contracts-v4.json"))
        .expect("v4 contracts");
    let contracts = py_json::parse(&raw, py_json::ParseOptions::relaxed()).expect("parse");
    let mut checked = 0usize;
    for row in contracts.get("rows").and_then(J::as_arr).unwrap() {
        if row.get("v4_supported").and_then(J::as_bool) != Some(true) {
            continue;
        }
        checked += 1;
        let task = row.get("task").and_then(J::as_str).unwrap();
        let class = row.get("operation_class").and_then(J::as_str).unwrap();
        let pre = row.get("preconditions").unwrap();
        let guard = pre.get("guard_shape").and_then(J::as_str).unwrap();
        let limbs = pre.get("limb_count").and_then(J::as_i64).unwrap() as u64;
        let reduction = pre
            .get("reduction_requirement")
            .and_then(J::as_str)
            .unwrap();
        let report_row = report_rows
            .iter()
            .find(|r| r.get("task").and_then(J::as_str) == Some(task))
            .expect("report row");
        let validated = tekmerion::tools::reserve_scope::validate_v4_contract_fields(
            class, guard, limbs, reduction,
        )
        .expect("v4 contract valid under shared MontOutputContract");
        if class == "constant_multiply_mod" {
            assert!(validated.is_none(), "{task}");
            assert_eq!(
                derive_v4_mont_contract(class, guard, limbs, reduction),
                Err(V4MontRefusal::NoMontgomeryOperation {
                    operation_class: class.to_string()
                })
            );
            assert_eq!(
                report_row.get("status").and_then(J::as_str),
                Some("refused")
            );
            assert_eq!(
                report_row
                    .get("refusal")
                    .and_then(|r| r.get("code"))
                    .and_then(J::as_str),
                Some("V4NoMontgomeryOperation")
            );
        } else {
            let derivation = validated.expect("shared derivation");
            assert_eq!(derivation.operation_class, class);
            assert_eq!(derivation.guard_shape, guard);
            assert_eq!(derivation.limb_count, limbs);
            assert_eq!(derivation.reduction_requirement, reduction);
            assert_eq!(derivation.obligations, derivation.contract.obligations());
            assert_eq!(
                report_row.get("status").and_then(J::as_str),
                Some("derived_validated")
            );
            assert_eq!(
                report_row.get("operation").and_then(J::as_str),
                Some(derivation.operation.token())
            );
            let contract = report_row.get("contract").unwrap();
            assert_eq!(
                contract.get("guard").and_then(J::as_str),
                Some(derivation.contract.guard.token())
            );
            assert_eq!(
                contract.get("equality").and_then(J::as_str),
                Some(derivation.contract.equality.token())
            );
            assert_eq!(
                contract.get("correction").and_then(J::as_str),
                Some(derivation.contract.correction.token())
            );
        }
    }
    assert_eq!(checked, 5);

    // Eligibility loader accepts the committed emission and refuses drift.
    tekmerion::tools::reserve_scope::load_target_contracts_v4(&root, None)
        .expect("committed v4 target contracts validated");
    let emitted_contracts = tekmerion::tools::reserve_v4_metadata::build_contracts_document(&root)
        .expect("v4 contract emission");
    let emitted_text = format!("{}\n", emitted_contracts.dumps_pretty(2, true, true));
    assert_eq!(
        emitted_text, raw,
        "frozen v4 contract emission bytes changed"
    );
    let tampered = raw.replacen(
        "\"reduction_requirement\": \"forward_multiply_mod_reduction\"",
        "\"reduction_requirement\": \"montgomery_reduction\"",
        1,
    );
    assert_ne!(tampered, raw);
    let tmp = std::env::temp_dir().join(format!("tek-v4-tampered-{}.json", std::process::id()));
    fs::write(&tmp, tampered).expect("write tampered");
    let err = tekmerion::tools::reserve_scope::load_target_contracts_v4(&root, Some(&tmp))
        .expect_err("tampered v4 contract must diverge and refuse");
    let _ = fs::remove_file(&tmp);
    assert!(
        err.contains("diverges from shared MontOutputContract"),
        "unexpected refusal: {err}"
    );
}

#[test]
fn production_emitter_mont_route_uses_lattice_adapter_and_contract() {
    let root = repo_root();
    for (binary, arch, task, theorem) in [
        (
            env!("CARGO_BIN_EXE_emit"),
            "arm",
            "arm.bignum_montmul_p256_alt.BIGNUM_MONTMUL_P256_ALT_CORRECT",
            "BIGNUM_MONTMUL_P256_ALT_CORRECT",
        ),
        (
            env!("CARGO_BIN_EXE_emit_x86"),
            "x86",
            "x86.bignum_montmul_p256_alt.BIGNUM_MONTMUL_P256_ALT_CORRECT",
            "BIGNUM_MONTMUL_P256_ALT_CORRECT",
        ),
    ] {
        let dir = root.join("tests/fixtures/t11_118_9").join(arch);
        let query = dir.join("query_montmul_p256_alt.txt");
        let object = dir.join("bignum_montmul_p256_alt.o");
        let base = vec![
            "--task".to_string(),
            task.to_string(),
            "--query".to_string(),
            query.to_string_lossy().to_string(),
            "--object".to_string(),
            object.to_string_lossy().to_string(),
            "--theorem".to_string(),
            theorem.to_string(),
            "--dev-object-root".to_string(),
            dir.to_string_lossy().to_string(),
            "--plan-only".to_string(),
        ];
        let plain = Command::new(binary)
            .args(&base)
            .current_dir(&root)
            .output()
            .expect("run emitter");
        assert!(
            plain.status.success(),
            "{arch} plan-only failed: {}",
            String::from_utf8_lossy(&plain.stderr)
        );
        let plain_stdout = String::from_utf8_lossy(&plain.stdout).to_string();
        let mut with_flag = base.clone();
        with_flag.push("--lattice-preflight".to_string());
        let checked = Command::new(binary)
            .args(&with_flag)
            .current_dir(&root)
            .output()
            .expect("run emitter with lattice preflight");
        assert!(
            checked.status.success(),
            "{arch} lattice preflight failed: {}",
            String::from_utf8_lossy(&checked.stderr)
        );
        let checked_stdout = String::from_utf8_lossy(&checked.stdout).to_string();
        let filtered: Vec<&str> = checked_stdout
            .lines()
            .filter(|line| !line.starts_with("LATTICE_PREFLIGHT "))
            .collect();
        assert_eq!(
            filtered.join("\n"),
            plain_stdout.trim_end(),
            "{arch}: --lattice-preflight must be additive"
        );
        let line = checked_stdout
            .lines()
            .find(|line| line.starts_with("LATTICE_PREFLIGHT "))
            .unwrap_or_else(|| panic!("{arch}: missing LATTICE_PREFLIGHT line"));
        assert!(line.contains(&format!("arch={arch}")), "{line}");
        assert!(line.contains(&format!("task={task}")), "{line}");
        assert!(line.contains("op=montmul"), "{line}");
        assert!(
            line.contains("basis=decoded-plan") || line.contains("basis=source-lattice"),
            "{line}"
        );
        assert!(line.contains("contract_guard=guarded"), "{line}");
        assert!(line.contains("contract_equality=canonical"), "{line}");
        assert!(
            line.contains("contract_correction=conditional-subtract"),
            "{line}"
        );
        assert!(
            line.contains("obligations=guarded,canonical,bounds,correction"),
            "{line}"
        );
        assert!(line.contains("local_ir=true"), "{line}");
        assert!(line.contains("quotient_ir=true"), "{line}");
        assert!(line.contains("correction_branches=2"), "{line}");
    }
}

#[allow(dead_code)]
fn _keep_refs() {
    let _ = ProductLatticeRecognition {
        arch: String::new(),
        kind: LatticeKind::Rectangular,
        sizes: vec![1, 1],
        term_count: 1,
        weighted_term_count: 1,
        product_event_count: 1,
        addend_count: 0,
        schedule_class: String::new(),
        signature_sha256: String::new(),
        instructions_decoded: 0,
    };
    let _ = py_json::guard_path_reason;
}

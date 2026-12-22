//! T11.124.8 tests: arithmetic family-stage ledger, generic linear-carry
//! transfer across ADD/SUB/CMUL widths and bases, negative refusals, CLI and
//! schema conformance. Native Rust only; no HOL/OCaml, no protected paths.

use std::process::Command;

use tekmerion::tools::certificate_families as cf;
use tekmerion::tools::json::{self, Json};
use tekmerion::tools::schema_validate;

fn repo_root() -> std::path::PathBuf {
    std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn validate_report(report: &Json) {
    schema_validate::validate_file(
        &repo_root().join("schemas/tekmerion.certificate-family-ledger.v1.json"),
        report,
    )
    .expect("report matches schema");
}

#[test]
fn generic_transfer_certifies_add_sub_and_cmul_across_widths_and_bases() {
    for family in cf::TransferFamily::all() {
        for width in 2..=9usize {
            for (base, supplied_coefficient) in [(10i64, 1i64), (16, 3), (256, 3)] {
                let coefficient = match family {
                    cf::TransferFamily::WeightedScalar => supplied_coefficient,
                    cf::TransferFamily::AddCarry | cf::TransferFamily::SubBorrow => 1,
                };
                let fixture =
                    cf::build_fixture(family, width, base, coefficient).expect("build fixture");
                fixture.validate().expect("fixture validates");
                let measurement = cf::certify_linear_telescope(&fixture).expect("generic transfer");
                assert_eq!(measurement.width, width);
                assert_eq!(measurement.facts, width);
                assert_eq!(measurement.atoms, 4 * width + 1);
                assert_eq!(measurement.lambda.len(), width);
                assert!(
                    measurement.integral_certificate,
                    "expected integral certificate for {family:?} width {width}"
                );
                assert_eq!(measurement.denominator, "1");
                assert!(measurement.concrete_verified);
                assert!(measurement.eliminations > 0);
                assert!(measurement.certificate_canonical_bytes > 0);
                assert!(measurement.concrete_certificate_canonical_bytes > 0);
                assert_eq!(
                    measurement.rank_facts, measurement.rank_with_target,
                    "target must be in fact span"
                );
            }
        }
    }
}

#[test]
fn negative_transfers_are_refused_fail_closed() {
    let checks = cf::negative_refusal_checks();
    assert_eq!(checks.len(), 4);
    for check in &checks {
        assert!(check.refused, "{} was not refused", check.id);
    }
    let codes: Vec<&str> = checks.iter().map(|c| c.refusal_code.as_str()).collect();
    assert!(codes.contains(&"out-of-span"));
    assert!(codes.contains(&"budget-exceeded"));
    assert!(codes.contains(&"concrete-refused"));
    assert!(codes.contains(&"invalid-fixture"));

    let fixture = cf::build_fixture(cf::TransferFamily::AddCarry, 4, 16, 1).unwrap();
    let mut tampered = fixture.clone();
    tampered.r[2] += 1;
    assert!(matches!(
        cf::certify_linear_telescope(&tampered),
        Err(cf::TransferRefusal::ConcreteRefused(_))
    ));
    let mut bad_base = fixture.clone();
    bad_base.base = 1;
    assert!(matches!(
        cf::certify_linear_telescope(&bad_base),
        Err(cf::TransferRefusal::InvalidFixture { .. })
    ));
    let mut bad_width = fixture.clone();
    bad_width.width = 0;
    bad_width.a.clear();
    bad_width.b.clear();
    bad_width.r.clear();
    bad_width.carries.clear();
    assert!(matches!(
        cf::certify_linear_telescope(&bad_width),
        Err(cf::TransferRefusal::InvalidFixture { .. })
    ));
}

#[test]
fn family_stage_ledger_covers_all_ten_families_with_separate_constructions() {
    let report = cf::build_report().expect("report");
    let families = report.get_array("families").expect("families array");
    assert_eq!(families.len(), 10);
    let names: Vec<&str> = families
        .iter()
        .map(|entry| entry.get_str("family").expect("family name"))
        .collect();
    for expected in [
        "add_carry_conservation",
        "sub_borrow_conservation",
        "cmul_weighted_scalar",
        "cmadd_madd_product_accumulation",
        "mul_sqr_product_lattice_identities",
        "tomont_conversion",
        "demont_reduction_output",
        "montmul_cancellation",
        "montsqr_symmetric_products",
        "modular_quotient_remainder",
    ] {
        assert!(names.contains(&expected), "missing family {expected}");
    }
    for entry in families {
        assert!(!entry.get_str("linear_mechanism").unwrap_or("").is_empty());
        assert!(!entry
            .get_str("separate_construction")
            .unwrap_or("")
            .is_empty());
        assert!(entry
            .get_str("wiring")
            .unwrap_or("")
            .contains("not wired into the HOL verdict path"));
        assert!(entry
            .get("nonlinear_stage")
            .and_then(|v| v.get_bool("required"))
            .is_some());
        assert_eq!(
            entry
                .get("inequality_stage")
                .and_then(|v| v.get_bool("required")),
            Some(true)
        );
        assert_eq!(
            entry
                .get("machine_correspondence_stage")
                .and_then(|v| v.get_bool("required")),
            Some(true)
        );
    }
    // ADD/SUB/CMUL are explicitly empty in the nonlinear stage.
    let add = families
        .iter()
        .find(|entry| entry.get_str("family") == Some("add_carry_conservation"))
        .unwrap();
    assert_eq!(
        add.get("nonlinear_stage")
            .and_then(|v| v.get_bool("required")),
        Some(false)
    );
    let totals = report.get("totals").expect("totals");
    assert_eq!(totals.get_u64("families"), Some(10));
    assert_eq!(totals.get_u64("transferred_families"), Some(3));
    assert_eq!(totals.get_u64("transfer_instances"), Some(24));
    assert_eq!(totals.get_bool("negative_checks_refused"), Some(true));
    assert_eq!(report.get_u64("measurement_widths").is_none(), true);
    assert_eq!(
        report
            .get_array("measurement_widths")
            .map(|items| items.len()),
        Some(8)
    );
    validate_report(&report);
}

#[test]
fn report_is_deterministic_and_cli_checks_and_validates_schema() {
    let first = cf::build_report().expect("report");
    let second = cf::build_report().expect("report again");
    assert_eq!(json::encode(&first), json::encode(&second));
    validate_report(&first);

    let bin = env!("CARGO_BIN_EXE_certificate_families");
    let json_out = Command::new(bin).arg("--json").output().expect("run");
    assert!(json_out.status.success());
    let parsed = json::parse(&json_out.stdout).expect("parse");
    validate_report(&parsed);
    let json_again = Command::new(bin).arg("--json").output().expect("run again");
    assert_eq!(json_out.stdout, json_again.stdout);
    let check = Command::new(bin).arg("--check").output().expect("check");
    assert!(check.status.success());
    let stdout = String::from_utf8_lossy(&check.stdout);
    assert!(
        stdout.contains("certificate_families: OK instances=24 negative_checks_refused=true"),
        "{stdout}"
    );
}

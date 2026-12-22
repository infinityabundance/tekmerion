//! T11.125.2 — four reuse levels and weighted-carry telescope verification
//! across widths 2..9, including transfer to the compact arithmetic family.

use std::collections::BTreeMap;

use tekmerion::tools::big_math::BigInt;
use tekmerion::tools::certificate_generalisation::*;
use tekmerion::tools::json;

fn bi(value: i64) -> BigInt {
    BigInt::from_i64(value)
}

fn make_telescope(base: i64, coefficient: i64, width: usize) -> WeightedCarryTelescopeCertificate {
    let mut a = Vec::new();
    let mut b = Vec::new();
    let mut carries = Vec::new();
    carries.push(bi(0));
    for i in 0..width {
        let idx = i as i64;
        a.push(bi(idx + 1));
        b.push(bi(idx + 2));
        carries.push(bi(idx + 1));
    }
    WeightedCarryTelescopeCertificate::derive_from_carries(
        &bi(base),
        &bi(coefficient),
        &a,
        &b,
        &carries,
    )
    .expect("telescope")
}

#[test]
fn weighted_carry_telescoping_identity_holds_for_widths_two_to_nine() {
    for width in 2..=9 {
        let cert = make_telescope(10, 3, width);
        cert.check().expect("concrete telescope check");
        assert_eq!(cert.width, width);
        assert_eq!(cert.a.len(), width);
        assert_eq!(cert.b.len(), width);
        assert_eq!(cert.r.len(), width);
        assert_eq!(cert.carries.len(), width + 1);
        assert_eq!(
            cert.lhs,
            cert.coefficient
                .mul(&cert.weighted_a)
                .add(&cert.weighted_b)
                .add(&cert.carries[0])
        );
        assert_eq!(
            cert.rhs,
            cert.weighted_r
                .add(&cert.carries[width].mul(&bi(10).pow_u64(width as u64)))
        );
        assert_eq!(cert.lhs, cert.rhs);
        for limb in 0..width {
            assert_eq!(
                cert.coefficient
                    .mul(&cert.a[limb])
                    .add(&cert.b[limb])
                    .add(&cert.carries[limb]),
                cert.r[limb].add(&cert.carries[limb + 1].mul(&bi(10)))
            );
        }
    }
}

#[test]
fn concrete_telescope_refuses_wrong_local_equation_and_inexact_division() {
    let cert = make_telescope(10, 3, 4);
    let mut tampered = cert.clone();
    tampered.r[1] = tampered.r[1].add(&bi(1));
    assert!(matches!(
        tampered.check(),
        Err(GeneralisationRefusal::LocalEquationMismatch { limb: 1, .. })
    ));
    let mut tampered = cert.clone();
    tampered.weighted_a = tampered.weighted_a.add(&bi(1));
    assert!(matches!(
        tampered.check(),
        Err(GeneralisationRefusal::FieldMismatch { .. })
    ));
    let mut tampered = cert.clone();
    tampered.carries[2] = tampered.carries[2].add(&bi(1));
    assert!(tampered.check().is_err());
    // Inexact carry division is refused by typed refusal.
    let a = vec![bi(1), bi(2)];
    let b = vec![bi(1), bi(1)];
    let r = vec![bi(0), bi(0)];
    let error =
        WeightedCarryTelescopeCertificate::derive_from_data(&bi(10), &bi(1), &a, &b, &r, &bi(0))
            .unwrap_err();
    assert!(matches!(
        error,
        GeneralisationRefusal::NonExactDivision { .. }
    ));
}

#[test]
fn symbolic_linear_certificate_establishes_general_identity_once() {
    for width in [1usize, 2, 3, 4, 5, 6, 7, 8, 9, 12, 17] {
        let cert = TelescopingLinearCertificate::derive(&bi(7), &bi(5), width)
            .expect("symbolic telescope");
        cert.check().expect("symbolic check");
        assert_eq!(cert.width, width);
        assert_eq!(cert.intermediate_carries_cancelled, width.saturating_sub(1));
        // Only boundary carries k0 and k_width remain in the target.
        assert!(cert.target.contains_key("k0"));
        assert!(cert.target.contains_key(&format!("k{width}")));
        for index in 1..width {
            assert!(!cert.target.contains_key(&format!("k{index}")));
        }
        let mut tampered = cert.clone();
        tampered.target.insert("k1".to_string(), bi(1));
        assert!(tampered.check().is_err());
        let mut tampered = cert.clone();
        tampered.weights[0] = bi(2);
        assert!(matches!(
            tampered.check(),
            Err(GeneralisationRefusal::FieldMismatch { .. })
        ));
    }
    assert_eq!(
        TelescopingLinearCertificate::derive(&bi(1), &bi(1), 2),
        Err(GeneralisationRefusal::InvalidBase { base: bi(1) })
    );
    assert_eq!(
        TelescopingLinearCertificate::derive(&bi(10), &bi(1), 0),
        Err(GeneralisationRefusal::EmptyWidth)
    );
}

#[test]
fn structural_register_and_schedule_transfer_preserves_target() {
    let mut renaming = BTreeMap::new();
    renaming.insert("a".to_string(), "u".to_string());
    renaming.insert("b".to_string(), "v".to_string());
    renaming.insert("r".to_string(), "w".to_string());
    renaming.insert("k".to_string(), "c".to_string());
    for width in 2..=9 {
        let schedule: Vec<usize> = (0..width).rev().collect();
        let cert =
            StructuralTransferCertificate::derive(&bi(10), &bi(3), width, &renaming, &schedule)
                .expect("structural transfer");
        cert.check().expect("structural check");
        assert_eq!(cert.schedule, schedule);
        assert!(cert
            .transferred
            .target
            .keys()
            .all(|key| !key.starts_with('a') && !key.starts_with('b')));
        assert!(cert.transferred.target.contains_key("c0"));
        assert!(cert.transferred.target.contains_key(&format!("c{width}")));
    }
    // Colliding replacement prefixes are refused.
    let mut bad = BTreeMap::new();
    bad.insert("a".to_string(), "u".to_string());
    bad.insert("b".to_string(), "u".to_string());
    assert!(matches!(
        StructuralTransferCertificate::derive(&bi(10), &bi(1), 3, &bad, &[0, 1, 2]),
        Err(GeneralisationRefusal::InvalidRenaming { .. })
    ));
    // Non-permutation schedules are refused.
    assert!(matches!(
        StructuralTransferCertificate::derive(&bi(10), &bi(1), 3, &BTreeMap::new(), &[0, 0, 1]),
        Err(GeneralisationRefusal::InvalidSchedule { .. })
    ));
    assert!(matches!(
        StructuralTransferCertificate::derive(&bi(10), &bi(1), 3, &BTreeMap::new(), &[0, 1, 3]),
        Err(GeneralisationRefusal::InvalidSchedule { .. })
    ));
}

#[test]
fn parametric_instantiations_cover_widths_constants_and_admissible_moduli() {
    for width in 2..=9 {
        for (base, coefficient, modulus, policy) in [
            (10i64, 3i64, 17i64, ModulusPolicy::Odd),
            (8, 1, 255, ModulusPolicy::Odd),
            (16, -2, 65537, ModulusPolicy::AnyPositive),
            (7, 0, 100, ModulusPolicy::AnyPositive),
        ] {
            let cert = ParametricTelescopeCertificate::derive(
                &bi(base),
                &bi(coefficient),
                width,
                &bi(modulus),
                policy,
            )
            .expect("parametric instantiation");
            cert.check().expect("parametric check");
            assert_eq!(cert.symbolic.width, width);
            assert_eq!(cert.concrete.width, width);
            assert_eq!(cert.concrete.check(), Ok(()));
        }
    }
    assert!(matches!(
        ParametricTelescopeCertificate::derive(&bi(10), &bi(1), 3, &bi(18), ModulusPolicy::Odd),
        Err(GeneralisationRefusal::InadmissibleModulus { .. })
    ));
    assert!(matches!(
        ParametricTelescopeCertificate::derive(&bi(10), &bi(1), 3, &bi(0), ModulusPolicy::Odd),
        Err(GeneralisationRefusal::InadmissibleModulus { .. })
    ));
    let cert = ParametricTelescopeCertificate::derive(
        &bi(10),
        &bi(1),
        3,
        &bi(18),
        ModulusPolicy::AnyPositive,
    )
    .expect("even modulus admissible");
    cert.check().expect("check");
    let mut tampered = cert.clone();
    tampered.modulus = bi(0);
    assert!(matches!(
        tampered.check(),
        Err(GeneralisationRefusal::InadmissibleModulus { .. })
    ));
    let odd_cert =
        ParametricTelescopeCertificate::derive(&bi(10), &bi(1), 3, &bi(17), ModulusPolicy::Odd)
            .expect("odd modulus admissible");
    let mut tampered_odd = odd_cert.clone();
    tampered_odd.modulus = bi(20);
    assert!(matches!(
        tampered_odd.check(),
        Err(GeneralisationRefusal::InadmissibleModulus { .. })
    ));
}

#[test]
fn compositional_telescope_combines_independent_segments_and_refuses_bad_shared_carry() {
    for width in 2..=9 {
        let split = (width / 2).max(1);
        let first = make_telescope(10, 3, split);
        let second = {
            let mut a = Vec::new();
            let mut b = Vec::new();
            let mut carries = Vec::new();
            carries.push(bi((split + 1) as i64));
            for i in 0..(width - split) {
                let idx = (split + i) as i64;
                a.push(bi(idx + 1));
                b.push(bi(idx + 2));
                carries.push(bi(idx + 1));
            }
            // Align the first segment terminal carry to the second initial.
            // make_telescope(width=split) has terminal carry = split (0-indexed).
            // Adjust second initial to split.
            carries[0] = bi(split as i64);
            WeightedCarryTelescopeCertificate::derive_from_carries(
                &bi(10),
                &bi(3),
                &a,
                &b,
                &carries,
            )
            .expect("second")
        };
        assert_eq!(
            first.carries.last().unwrap(),
            second.carries.first().unwrap()
        );
        let composed = ComposedTelescopeCertificate::compose(first, second).expect("compose");
        composed.check().expect("composed check");
        assert_eq!(composed.split, split);
        assert_eq!(composed.composed.width, width);
        assert_eq!(composed.composition_power, bi(10).pow_u64(split as u64));
        assert_eq!(composed.composed.lhs, composed.composed.rhs);
        let mut tampered = composed.clone();
        tampered.composition_power = tampered.composition_power.add(&bi(1));
        assert!(tampered.check().is_err());
    }
    let first = make_telescope(10, 3, 2);
    let wrong_second = make_telescope(10, 3, 2);
    // make_telescope(2) starts at carry 0, while first ends at carry 2.
    assert!(matches!(
        ComposedTelescopeCertificate::compose(first, wrong_second),
        Err(GeneralisationRefusal::CompositionMismatch { .. })
    ));
    let other_base = {
        let a = vec![bi(1)];
        let b = vec![bi(2)];
        let carries = vec![bi(0), bi(1)];
        WeightedCarryTelescopeCertificate::derive_from_carries(&bi(11), &bi(3), &a, &b, &carries)
            .expect("base 11")
    };
    let second = make_telescope(10, 3, 1);
    assert!(matches!(
        ComposedTelescopeCertificate::compose(other_base, second),
        Err(GeneralisationRefusal::CompositionMismatch { .. })
    ));
}

#[test]
fn transfer_to_compact_certificate_family_is_generic_and_measured() {
    for width in 2..=9 {
        let measurement = transfer_compact_certificate(width).expect("compact transfer");
        assert!(measurement.all_verified);
        assert_eq!(measurement.width, width);
        assert_eq!(measurement.chains, width);
        assert_eq!(measurement.compact_local_steps, width * width);
        assert_eq!(measurement.telescope_checks, width);
        assert_eq!(measurement.total_weighted_terms, width * (3 * width + 2));
        assert!(measurement.compact_local_steps > 0);
    }
    assert!(transfer_compact_certificate(0).is_err());
}

#[test]
fn reuse_level_ledger_and_measurement_report_are_deterministic() {
    let first = build_measurement_report().expect("measurement");
    let second = build_measurement_report().expect("measurement again");
    assert_eq!(json::encode(&first), json::encode(&second));
    let widths = first
        .get("widths_checked")
        .and_then(json::Json::as_array)
        .expect("widths")
        .len();
    assert_eq!(widths, 8);
    let levels = first
        .get("reuse_levels")
        .and_then(json::Json::as_array)
        .expect("levels");
    assert_eq!(levels.len(), 4);
    let names: Vec<&str> = levels
        .iter()
        .map(|entry| entry.get_str("level").expect("level name"))
        .collect();
    assert_eq!(
        names,
        vec!["instance", "structural", "parametric", "compositional"]
    );
    let results = first
        .get("results")
        .and_then(json::Json::as_array)
        .expect("results");
    assert_eq!(results.len(), 8);
    for (index, entry) in results.iter().enumerate() {
        let width = entry.get_u64("width").expect("width") as usize;
        assert_eq!(width, index + 2);
        assert_eq!(entry.get_u64("local_equations").unwrap() as usize, width);
        assert_eq!(entry.get_u64("carries").unwrap() as usize, width + 1);
        assert_eq!(
            entry.get_u64("intermediate_carries_cancelled").unwrap() as usize,
            width - 1
        );
        assert!(entry.get_u64("symbolic_canonical_bytes").unwrap() > 0);
        assert!(entry.get_u64("concrete_canonical_bytes").unwrap() > 0);
        for key in [
            "instance_verified",
            "structural_verified",
            "parametric_verified",
            "compositional_verified",
        ] {
            assert_eq!(entry.get_bool(key), Some(true), "{key} at width {width}");
        }
        assert_eq!(entry.get_bool("compact_transfer_chains").is_none(), true);
    }
    let totals = first.get("totals").expect("totals");
    assert_eq!(totals.get_u64("width_count"), Some(8));
    assert_eq!(totals.get_u64("telescope_checks"), Some(8));
}

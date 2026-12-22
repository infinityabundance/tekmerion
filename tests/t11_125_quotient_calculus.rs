//! T11.125.1 — shared certified quotient calculus tests, including a generic
//! transfer to the committed modular-arithmetic Barrett fixture.

use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;

use tekmerion::tools::big_math::BigInt;
use tekmerion::tools::json::{self, Json};
use tekmerion::tools::modular_arith as ma;
use tekmerion::tools::quotient_calculus::{
    BarrettCertificate, ConditionalCorrectionCertificate, CongruenceCertificate,
    CongruencePreservationCertificate, DivisionCertificate, HighWordProductCertificate,
    QuotientRefusal, RadixSplitCertificate, TruncationCertificate,
};

fn repo() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn bi(value: i64) -> BigInt {
    BigInt::from_i64(value)
}

fn big(text: &str) -> BigInt {
    BigInt::from_decimal(text).expect("decimal big integer")
}

fn j_big(value: &Json) -> BigInt {
    big(value.as_str().expect("bigint string"))
}

#[test]
fn division_floor_ceiling_identities_hold_and_refuse_tampering() {
    let cases = [
        (7, 3),
        (6, 3),
        (0, 5),
        (-1, 3),
        (-6, 3),
        (-7, 3),
        (15, 4),
        (-15, 4),
    ];
    for (x, p) in cases {
        let x = bi(x);
        let p = bi(p);
        let cert = DivisionCertificate::derive(&x, &p).expect("division certificate");
        cert.check().expect("division certificate check");
        assert_eq!(cert.floor_quotient.mul(&p).add(&cert.floor_remainder), x);
        assert!(cert.floor_remainder.sign() >= 0 && cert.floor_remainder < p);
        assert_eq!(cert.ceil_quotient.mul(&p).add(&cert.ceil_remainder), x);
        assert!(cert.ceil_remainder.sign() <= 0 && cert.ceil_remainder > p.neg());
        assert_eq!(cert.ceil_quotient, cert.x.neg().floor_div(&p).neg());
        let mut tampered = cert.clone();
        tampered.ceil_quotient = tampered.ceil_quotient.add(&bi(1));
        assert!(matches!(
            tampered.check(),
            Err(QuotientRefusal::FieldMismatch { .. })
        ));
    }
    assert_eq!(
        DivisionCertificate::derive(&bi(7), &bi(0)),
        Err(QuotientRefusal::NonPositiveDivisor { divisor: bi(0) })
    );
    assert_eq!(
        DivisionCertificate::derive(&bi(7), &bi(-3)),
        Err(QuotientRefusal::NonPositiveDivisor { divisor: bi(-3) })
    );
}

#[test]
fn truncation_signed_remainder_relationships_hold_and_refuse_tampering() {
    let cases = [(7, 3), (-6, 3), (-7, 3), (0, 5), (-15, 4)];
    for (x, p) in cases {
        let x = bi(x);
        let p = bi(p);
        let cert = TruncationCertificate::derive(&x, &p).expect("truncation");
        cert.check().expect("truncation check");
        assert!(cert.trunc_quotient.mul(&p).add(&cert.trunc_remainder) == x);
        assert!(cert.trunc_remainder.abs() < p);
        if !cert.trunc_remainder.is_zero() {
            assert_eq!(cert.trunc_remainder.sign(), x.sign());
        }
        let expected_wrap = cert.floor_remainder.sub(&cert.trunc_remainder);
        assert!(expected_wrap == bi(0) || expected_wrap == p);
        if x.sign() < 0 && !cert.floor_remainder.is_zero() {
            assert_eq!(expected_wrap, p);
            assert_eq!(cert.trunc_quotient, cert.floor_quotient.add(&bi(1)));
            assert_eq!(cert.trunc_quotient, cert.ceil_quotient);
            assert_eq!(cert.trunc_remainder, cert.floor_remainder.sub(&p));
        }
        let mut tampered = cert.clone();
        tampered.trunc_remainder = tampered.trunc_remainder.add(&p);
        assert!(tampered.check().is_err());
    }
}

#[test]
fn radix_and_high_word_product_identities_hold_and_refuse_invalid_inputs() {
    for (x, base) in [(2703i64, 8i64), (0, 10), (15, 16), (-17, 8)] {
        let split = RadixSplitCertificate::derive(&bi(x), &bi(base)).expect("split");
        split.check().expect("split check");
        assert_eq!(split.high.mul(&split.base).add(&split.low), split.value);
        assert!(split.low.sign() >= 0 && split.low < split.base);
        let mut tampered = split.clone();
        tampered.low = tampered.low.add(&bi(1));
        assert!(tampered.check().is_err());
    }
    let product =
        HighWordProductCertificate::derive(&bi(12345), &bi(6789), &bi(1000)).expect("product");
    product.check().expect("product check");
    assert_eq!(product.product, bi(12345 * 6789));
    assert_eq!(
        product.high.mul(&product.base).add(&product.low),
        product.product
    );
    assert_eq!(product.expanded_check(), product.product);
    let mut tampered = product.clone();
    tampered.high = tampered.high.add(&bi(1));
    assert!(matches!(
        tampered.check(),
        Err(QuotientRefusal::FieldMismatch { .. })
    ));
    assert_eq!(
        HighWordProductCertificate::derive(&bi(1), &bi(1), &bi(1)),
        Err(QuotientRefusal::InvalidBase { base: bi(1) })
    );
    assert_eq!(
        HighWordProductCertificate::derive(&bi(-1), &bi(1), &bi(10)),
        Err(QuotientRefusal::NegativeInput {
            role: "left",
            value: bi(-1)
        })
    );
}

trait ProductExpansion {
    fn expanded_check(&self) -> BigInt;
}

impl ProductExpansion for HighWordProductCertificate {
    fn expanded_check(&self) -> BigInt {
        let base = self.base.mul(&self.base);
        self.left_high
            .mul(&self.right_high)
            .mul(&base)
            .add(&self.cross_terms.mul(&self.base))
            .add(&self.low_product)
    }
}

#[test]
fn congruence_witness_and_preservation_and_symbolic_bridge() {
    let cert = CongruenceCertificate::derive(&bi(41), &bi(5), &bi(12)).expect("congruence");
    cert.check().expect("congruence check");
    assert_eq!(cert.quotient, bi(3));
    assert_eq!(
        CongruenceCertificate::derive(&bi(41), &bi(6), &bi(12)),
        Err(QuotientRefusal::NotCongruent {
            lhs: bi(41),
            rhs: bi(6),
            modulus: bi(12),
            remainder: bi(11)
        })
    );
    let preserved =
        CongruencePreservationCertificate::derive(&bi(41), &bi(5), &bi(12), &bi(-2), &bi(7))
            .expect("preservation");
    preserved.check().expect("preservation check");
    assert_eq!(preserved.result_lhs, bi(-75));
    assert_eq!(preserved.result_rhs, bi(-3));
    assert_eq!(preserved.result_quotient, bi(-6));
    let mut tampered = preserved.clone();
    tampered.result_quotient = bi(-5);
    assert!(tampered.check().is_err());

    // Reuse the existing symbolic ModularCongruence relation.
    let symbolic = tekmerion::tools::quotient_calculus::symbolic_modular_congruence(
        "lhs",
        "rhs",
        "q",
        &bi(12),
    )
    .expect("symbolic congruence");
    let equation = symbolic.to_linear_equation().expect("lowering");
    assert!(!equation.is_zero());
    assert_eq!(
        symbolic.render(),
        "lhs ≡ rhs (mod 12) [witness: lhs = rhs + 12*q]"
    );
}

#[test]
fn conditional_correction_records_each_step_and_refuses_tampering() {
    let cert = ConditionalCorrectionCertificate::derive(&bi(45), &bi(17)).expect("correction");
    cert.check().expect("correction check");
    assert_eq!(cert.count(), 2);
    assert_eq!(cert.result, bi(11));
    assert_eq!(cert.steps.len(), 2);
    assert_eq!(cert.steps[0].before, bi(45));
    assert_eq!(cert.steps[0].after, bi(28));
    assert_eq!(cert.steps[1].after, bi(11));
    let keep = ConditionalCorrectionCertificate::derive(&bi(5), &bi(17)).expect("keep");
    keep.check().expect("keep check");
    assert_eq!(keep.count(), 0);
    assert_eq!(keep.result, bi(5));
    let mut tampered = cert.clone();
    tampered.steps[1].after = bi(12);
    assert!(matches!(
        tampered.check(),
        Err(QuotientRefusal::CorrectionStepMismatch { .. })
    ));
    let mut truncated = cert.clone();
    truncated.steps.pop();
    truncated.result = bi(28);
    assert!(truncated.check().is_err());
    assert_eq!(
        ConditionalCorrectionCertificate::derive(&bi(-1), &bi(17)),
        Err(QuotientRefusal::NegativeInput {
            role: "raw",
            value: bi(-1)
        })
    );
}

fn check_barrett_invariants(cert: &BarrettCertificate) {
    cert.check().expect("barrett check");
    let k = bi(cert.scale as i64);
    assert!(cert.true_quotient.sub(&k) <= cert.q_hat);
    assert!(cert.q_hat <= cert.true_quotient);
    assert_eq!(cert.quotient_error, cert.true_quotient.sub(&cert.q_hat));
    assert!(cert.quotient_error.sign() >= 0 && cert.quotient_error <= k);
    let r0 = cert.x.sub(&cert.q_hat.mul(&cert.modulus));
    assert_eq!(r0, cert.r0);
    assert!(r0.sign() >= 0);
    assert!(r0 < cert.modulus.mul(&bi(cert.scale as i64 + 1)));
    assert!(cert.correction.count() <= cert.scale);
    assert_eq!(
        cert.q_hat.add(&bi(cert.correction.count() as i64)),
        cert.true_quotient
    );
    assert_eq!(
        cert.true_quotient
            .mul(&cert.modulus)
            .add(&cert.true_remainder),
        cert.x
    );
}

#[test]
fn barrett_reciprocal_certificate_bounds_and_refusals() {
    let cert = BarrettCertificate::derive(&bi(8), 2, &bi(17), &bi(2703)).expect("barrett");
    check_barrett_invariants(&cert);
    assert_eq!(cert.reciprocal, bi(240));
    assert_eq!(cert.q_hat, bi(158));
    assert_eq!(cert.true_quotient, bi(159));
    assert_eq!(cert.true_remainder, bi(0));
    assert_eq!(cert.quotient_error, bi(1));
    assert_eq!(cert.r0, bi(17));
    assert_eq!(cert.correction.count(), 1);
    let mut tampered = cert.clone();
    tampered.q_hat = tampered.q_hat.add(&bi(1));
    assert!(tampered.check().is_err());
    let mut tampered = cert.clone();
    tampered.reciprocal = tampered.reciprocal.add(&bi(1));
    assert!(matches!(
        tampered.check(),
        Err(QuotientRefusal::FieldMismatch { .. })
    ));
    assert_eq!(
        BarrettCertificate::derive(&bi(8), 0, &bi(17), &bi(2703)),
        Err(QuotientRefusal::InvalidScale { scale: 0 })
    );
    assert_eq!(
        BarrettCertificate::derive(&bi(1), 2, &bi(17), &bi(2703)),
        Err(QuotientRefusal::InvalidBase { base: bi(1) })
    );
    assert_eq!(
        BarrettCertificate::derive(&bi(8), 2, &bi(17), &bi(-1)),
        Err(QuotientRefusal::NegativeInput {
            role: "x",
            value: bi(-1)
        })
    );
    assert_eq!(
        BarrettCertificate::derive(&bi(8), 2, &bi(17), &bi(17).pow_u64(4)),
        Err(QuotientRefusal::InputOutOfRange {
            role: "x",
            value: bi(17).pow_u64(4),
            minimum: bi(0),
            maximum_exclusive: bi(8).pow_u64(4)
        })
    );
    // Exercise boundary and random-like inputs across scales/bases.
    let params = [
        (8i64, 2u32, 17i64),
        (10, 2, 97),
        (16, 1, 15),
        (4, 3, 60),
        (256, 1, 255),
    ];
    for (base, k, modulus) in params {
        let base_big = bi(base);
        let modulus_big = bi(modulus);
        let bound = base_big.pow_u64(2 * k as u64);
        let xs = [
            bi(0),
            bi(1),
            modulus_big.sub(&bi(1)),
            modulus_big.clone(),
            modulus_big.mul(&bi(2)).sub(&bi(1)),
            bound.sub(&bi(1)),
            bound.div_rem_floor(&bi(2)).0.add(&bi(7)),
        ];
        for x in xs {
            if x.sign() < 0 || x >= bound {
                continue;
            }
            let cert = BarrettCertificate::derive(&base_big, k, &modulus_big, &x)
                .expect("barrett boundary");
            check_barrett_invariants(&cert);
        }
    }
}

#[test]
fn generic_transfer_to_committed_modular_arith_barrett_fixture() {
    let fixture_path = repo().join("tests/fixtures/t11_131_7c/modular_arith/cases.json");
    let bytes = fs::read(&fixture_path).expect("read committed modular fixture");
    let doc = json::parse(&bytes).expect("parse fixture");
    let moduli_obj = doc.get("moduli").and_then(Json::as_obj).expect("moduli");
    let moduli: BTreeMap<String, BigInt> = moduli_obj
        .iter()
        .map(|(name, value)| (name.clone(), j_big(value)))
        .collect();
    let cases = doc.get("cases").and_then(Json::as_array).expect("cases");
    let mut checked = 0usize;
    for entry in cases {
        let op = entry.get("op").and_then(Json::as_str).unwrap_or("");
        if op != "reduce_barrett" {
            continue;
        }
        if entry.get("expect").and_then(Json::as_str) != Some("ok") {
            continue;
        }
        let modulus_name = entry
            .get("modulus")
            .and_then(Json::as_str)
            .expect("modulus name");
        let p = moduli.get(modulus_name).expect("known modulus").clone();
        let x = j_big(entry.get("input").expect("input"));
        let base_value = entry.get("base").expect("base");
        let base = if let Some(text) = base_value.as_str() {
            big(text)
        } else {
            bi(base_value.as_i64().expect("numeric base"))
        };
        let n = entry
            .get("n")
            .and_then(Json::as_i64)
            .map(|value| value as u64)
            .unwrap_or_else(|| ma::barrett_digit_count(&p, &base).expect("digit count"));
        let existing = ma::reduce_barrett(&x, &p, &base, Some(n)).expect("existing barrett");
        let reduction = existing.get("reduction").expect("reduction");
        let existing_q = big(reduction
            .get("quotient")
            .and_then(|value| value.as_str())
            .expect("quotient"));
        let existing_r = big(reduction
            .get("final_remainder")
            .and_then(|value| value.as_str())
            .expect("remainder"));
        let ours = BarrettCertificate::derive(&base, n as u32, &p, &x).expect("our barrett");
        check_barrett_invariants(&ours);
        assert_eq!(ours.true_quotient, existing_q, "quotient transfer");
        assert_eq!(ours.true_remainder, existing_r, "remainder transfer");
        checked += 1;
    }
    assert!(checked >= 1, "expected at least one barrett fixture case");
}
